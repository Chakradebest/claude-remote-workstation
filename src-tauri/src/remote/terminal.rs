//! Terminals in the app's window. When the connection moves from cable to Wi-Fi or breaks,
//! the terminal connects to the same session on the device again.

use super::{Remote, lock};
use crate::error::{Result, error};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::ipc::{Channel, InvokeResponseBody};
use workstation_link::channel::{Frame, Sender};
use workstation_link::client;
use workstation_link::message::{Reply, Request, TerminalSize};

/// What the window hears besides the text itself.
#[derive(Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
enum News {
    /// Everything since the start, or the last part of it, follows.
    Ready,
    Waiting,
    Ended { code: String },
}
struct Open {
    device_id: String,
    size: Mutex<TerminalSize>,
    sender: Mutex<Option<Sender>>,
    session: Mutex<Option<String>>,
    stop: AtomicBool,
}
#[derive(Default)]
pub struct Terminals {
    next: AtomicU64,
    all: Mutex<HashMap<u64, Arc<Open>>>,
}

impl Terminals {
    fn get(&self, id: u64) -> Result<Arc<Open>> {
        lock(&self.all).get(&id).cloned().ok_or_else(|| error("terminal-ended", ""))
    }
    pub fn write(&self, id: u64, bytes: &[u8]) -> Result<()> {
        let open = self.get(id)?;
        let mut sender = lock(&open.sender);
        // Typing during a break is dropped, not saved up: it could do harm later.
        let sender = sender.as_mut().ok_or_else(|| error("not-connected", ""))?;
        sender.data(bytes).map_err(|e| error("connection-lost", e))
    }
    pub fn resize(&self, id: u64, size: TerminalSize) -> Result<()> {
        let open = self.get(id)?;
        *lock(&open.size) = size;
        if let Some(sender) = lock(&open.sender).as_mut() {
            let _ = sender.json(&size);
        }
        Ok(())
    }
    fn close(open: &Open) {
        open.stop.store(true, Ordering::SeqCst);
        if let Some(sender) = lock(&open.sender).take() {
            sender.close();
        }
    }
    pub fn end_all_of(&self, device_id: &str) {
        for open in lock(&self.all).values().filter(|open| open.device_id == device_id) {
            Self::close(open);
        }
    }
}

impl Remote {
    pub fn open_terminal(self: &Arc<Self>, device_id: &str, size: TerminalSize, window: Channel<InvokeResponseBody>) -> Result<u64> {
        if !self.is_connected(device_id) {
            return Err(error("not-connected", ""));
        }
        let id = self.terminals.next.fetch_add(1, Ordering::SeqCst);
        let open = Arc::new(Open { device_id: device_id.into(), size: Mutex::new(size), sender: Mutex::new(None), session: Mutex::new(None), stop: AtomicBool::new(false) });
        lock(&self.terminals.all).insert(id, open.clone());
        let beating = open.clone();
        std::thread::spawn(move || {
            // Shows the device that this side is still there.
            while !beating.stop.load(Ordering::SeqCst) {
                super::pause(&beating.stop, Duration::from_secs(5));
                let size = *lock(&beating.size);
                if let Some(sender) = lock(&beating.sender).as_mut() {
                    let _ = sender.json(&size);
                }
            }
        });
        let remote = self.clone();
        std::thread::spawn(move || {
            let code = remote.run_terminal(&open, &window);
            open.stop.store(true, Ordering::SeqCst);
            lock(&remote.terminals.all).remove(&id);
            tell(&window, &News::Ended { code });
        });
        Ok(id)
    }

    /// Ends the session on the device too, with everything that runs in it.
    pub fn close_terminal(&self, id: u64) {
        let Ok(open) = self.terminals.get(id) else { return };
        Terminals::close(&open);
        let session = lock(&open.session).clone();
        if let Some(session) = session
            && let Ok(mut link) = self.open(&open.device_id)
        {
            let _ = client::request(&mut link, &Request::EndTerminal { session });
        }
    }

    /// Returns why it ended. Empty means it was closed or the shell finished.
    fn run_terminal(&self, open: &Open, window: &Channel<InvokeResponseBody>) -> String {
        let mut lost = Instant::now();
        while !open.stop.load(Ordering::SeqCst) {
            if let Ok(mut link) = self.open(&open.device_id) {
                let size = *lock(&open.size);
                let session = lock(&open.session).clone();
                match client::request(&mut link, &Request::Terminal { session, rows: size.rows, cols: size.cols }) {
                    Ok(Reply::Session { session }) => {
                        *lock(&open.session) = Some(session);
                        tell(window, &News::Ready);
                        let used = link.receiver.set_timeout(Some(Duration::from_secs(1))).is_ok();
                        *lock(&open.sender) = used.then_some(link.sender);
                        if open.stop.load(Ordering::SeqCst) {
                            break;
                        }
                        let ended = self.show(open, &mut link.receiver, window);
                        lock(&open.sender).take();
                        if ended {
                            return String::new();
                        }
                        lost = Instant::now();
                        tell(window, &News::Waiting);
                    }
                    Ok(Reply::Problem { code, .. }) => return code,
                    Ok(_) => return "failed".into(),
                    Err(_) => {}
                }
            } else if !self.is_paired(&open.device_id) {
                return "not-paired".into();
            }
            // The device keeps the session for half an hour.
            if lost.elapsed() > Duration::from_secs(29 * 60) {
                return "connection-lost".into();
            }
            super::pause(&open.stop, Duration::from_millis(700));
        }
        String::new()
    }

    /// True when the shell has finished, false when the connection broke.
    fn show(&self, open: &Open, receiver: &mut workstation_link::channel::Receiver, window: &Channel<InvokeResponseBody>) -> bool {
        let _ = receiver.set_timeout(None);
        // Reading waits without a limit, so that no packet is cut in two. This ends it when
        // the device's main connection notices that the way is gone.
        let over = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !over.load(Ordering::SeqCst) {
                    if !self.is_connected(&open.device_id) || open.stop.load(Ordering::SeqCst) {
                        if let Some(sender) = lock(&open.sender).take() {
                            sender.close();
                        }
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
            });
            let ended = loop {
                match receiver.frame() {
                    Ok(Frame::Data(bytes)) => {
                        if window.send(InvokeResponseBody::Raw(bytes)).is_err() {
                            break true;
                        }
                    }
                    Ok(Frame::Json(_)) => break true,
                    Err(_) => break false,
                }
            };
            over.store(true, Ordering::SeqCst);
            ended
        })
    }
}

fn tell(window: &Channel<InvokeResponseBody>, news: &News) {
    let _ = window.send(InvokeResponseBody::Json(serde_json::to_string(news).unwrap_or_default()));
}
