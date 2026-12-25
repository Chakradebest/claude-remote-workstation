//! Terminals that outlive their connection. When the network changes, the app connects to the
//! same one again and first gets what it missed.

use crate::server::problem;
use nix::libc;
use nix::pty::{Winsize, openpty};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use workstation_link::channel::{Frame, Secure};
use workstation_link::message::{Reply, TerminalSize};

const MAX_SESSIONS: usize = 6;
const REMEMBERED: usize = 128 * 1024;
const FORGOTTEN: Duration = Duration::from_secs(30 * 60);

pub struct Session {
    id: String,
    process: Pid,
    input: Mutex<File>,
    output: Mutex<Output>,
}
struct Output {
    past: VecDeque<u8>,
    listener: Option<SyncSender<Vec<u8>>>,
    /// Goes up with each connection, so an old one can't end a newer one.
    turn: u64,
    left: Instant,
    ended: bool,
}
#[derive(Default, Clone)]
pub struct Sessions(Arc<Mutex<HashMap<String, Arc<Session>>>>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
fn size(rows: u16, cols: u16) -> Winsize {
    Winsize { ws_row: rows.clamp(2, 500), ws_col: cols.clamp(10, 1000), ws_xpixel: 0, ws_ypixel: 0 }
}

impl Sessions {
    pub fn open(&self, id: Option<String>, rows: u16, cols: u16) -> Result<Arc<Session>, Reply> {
        let mut all = lock(&self.0);
        if let Some(id) = id {
            let session = all.get(&id).cloned().ok_or_else(|| problem("terminal-ended", ""))?;
            session.resize(rows, cols);
            return Ok(session);
        }
        if all.len() >= MAX_SESSIONS {
            return Err(problem("too-many-terminals", ""));
        }
        let session = self.start(rows, cols).map_err(|e| problem("failed", e))?;
        all.insert(session.id.clone(), session.clone());
        Ok(session)
    }

    fn start(&self, rows: u16, cols: u16) -> io::Result<Arc<Session>> {
        let pty = openpty(&size(rows, cols), None)?;
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
        let mut command = Command::new(shell);
        command.arg("-l").current_dir(crate::files::home()).env("TERM", "xterm-256color").env("COLORTERM", "truecolor");
        // These belong to the service, not to what the user runs.
        for name in ["STATE_DIRECTORY", "RUNTIME_DIRECTORY", "INVOCATION_ID", "JOURNAL_STREAM", "SYSTEMD_EXEC_PID", "MEMORY_PRESSURE_WATCH", "MEMORY_PRESSURE_WRITE"] {
            command.env_remove(name);
        }
        command.stdin(Stdio::from(pty.slave.try_clone()?)).stdout(Stdio::from(pty.slave.try_clone()?)).stderr(Stdio::from(pty.slave));
        // The shell must not keep the other end open.
        let flags = unsafe { libc::fcntl(pty.master.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
        if flags < 0 {
            return Err(io::Error::last_os_error());
        }
        // Safety: only async-signal-safe calls between fork and exec.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn()?;
        drop(command);
        let mut reader = File::from(pty.master);
        let mut random = [0; 16];
        File::open("/dev/urandom")?.read_exact(&mut random)?;
        let session = Arc::new(Session {
            id: workstation_link::hex(&random),
            process: Pid::from_raw(child.id() as i32),
            input: Mutex::new(reader.try_clone()?),
            output: Mutex::new(Output { past: VecDeque::new(), listener: None, turn: 0, left: Instant::now(), ended: false }),
        });
        let (sessions, reading) = (self.clone(), session.clone());
        std::thread::spawn(move || {
            let mut buffer = [0; 16 * 1024];
            while let Ok(length @ 1..) = reader.read(&mut buffer) {
                let listener = {
                    let mut output = lock(&reading.output);
                    output.past.extend(&buffer[..length]);
                    let extra = output.past.len().saturating_sub(REMEMBERED);
                    output.past.drain(..extra);
                    output.listener.clone()
                };
                // Waits for a slow connection. The lock is free meanwhile.
                if let Some(listener) = listener {
                    let _ = listener.send(buffer[..length].to_vec());
                }
            }
            let _ = child.wait();
            lock(&sessions.0).remove(&reading.id);
            let mut output = lock(&reading.output);
            output.ended = true;
            output.listener = None;
        });
        Ok(session)
    }

    pub fn end(&self, id: &str) {
        if let Some(session) = lock(&self.0).get(id) {
            session.stop();
        }
    }
    pub fn end_forgotten(&self) {
        for session in lock(&self.0).values() {
            let output = lock(&session.output);
            if output.listener.is_none() && output.left.elapsed() > FORGOTTEN {
                session.stop();
            }
        }
    }
}

impl Session {
    fn stop(&self) {
        let _ = killpg(self.process, Signal::SIGHUP);
    }
    fn resize(&self, rows: u16, cols: u16) {
        let size = size(rows, cols);
        unsafe { libc::ioctl(lock(&self.input).as_raw_fd(), libc::TIOCSWINSZ as _, &size) };
    }
    fn attach(&self) -> (u64, Vec<u8>, Receiver<Vec<u8>>) {
        let (sender, receiver) = sync_channel(32);
        let mut output = lock(&self.output);
        output.turn += 1;
        if !output.ended {
            output.listener = Some(sender);
        }
        (output.turn, output.past.iter().copied().collect(), receiver)
    }
    fn detach(&self, turn: u64) {
        let mut output = lock(&self.output);
        if output.turn == turn {
            output.listener = None;
            output.left = Instant::now();
        }
    }
}

pub fn connect(link: Secure, session: Arc<Session>, allowed: impl Fn() -> bool) -> io::Result<()> {
    let Secure { mut sender, mut receiver, .. } = link;
    let (turn, past, output) = session.attach();
    sender.json(&Reply::Session { session: session.id.clone() })?;
    // The app sends its size every few seconds, also when nothing is typed.
    receiver.set_timeout(Some(Duration::from_secs(20)))?;
    let sending = std::thread::spawn(move || {
        let mut result = if past.is_empty() { Ok(()) } else { sender.data(&past) };
        while result.is_ok() {
            match output.recv() {
                Ok(bytes) => result = sender.data(&bytes),
                Err(_) => {
                    result = sender.json(&Reply::Done);
                    break;
                }
            }
        }
        sender.close();
        result
    });
    let result = loop {
        let frame = match receiver.frame() {
            Ok(frame) => frame,
            Err(e) => break Err(e),
        };
        if !allowed() {
            session.stop();
            break Ok(());
        }
        match frame {
            Frame::Data(bytes) => {
                if let Err(e) = lock(&session.input).write_all(&bytes) {
                    break Err(e);
                }
            }
            Frame::Json(bytes) => {
                if let Ok(TerminalSize { rows, cols }) = serde_json::from_slice(&bytes) {
                    session.resize(rows, cols);
                }
            }
        }
    };
    session.detach(turn);
    let _ = sending.join();
    result
}
