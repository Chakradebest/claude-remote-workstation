//! Serves the interface to this computer's own browser. Every request needs a key that only
//! this user can read, so other websites, users and computers get nothing.

use crate::assess::{self, Assessment};
use crate::jobs::{Jobs, Order};
use crate::store::{self, Store};
use crate::{apps, bluetooth, control, hardware, market, net, own, report, run, shell, wallpaper};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PORT: u16 = 47810;
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
/// Made by `npm run multitool:ui`.
const FILES: &[(&str, &str, &[u8])] = &[
    ("/", "text/html; charset=utf-8", include_bytes!("../dist/index.html")),
    ("/app.js", "text/javascript; charset=utf-8", include_bytes!("../dist/app.js")),
    ("/app.css", "text/css; charset=utf-8", include_bytes!("../dist/app.css")),
    ("/app.svg", "image/svg+xml", include_bytes!("../ui/icon.svg")),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    /// In the user's browser. Ends itself after the window is closed.
    Window,
    /// Only the server.
    Quiet,
    /// As the desktop itself.
    Desktop,
}

struct Tool {
    way: Way,
    key: String,
    port: u16,
    store: Arc<Store>,
    jobs: Jobs,
    /// When the interface last asked for something, by the computer's running time.
    seen: AtomicU64,
    devices: Mutex<Option<(Vec<PathBuf>, Value)>>,
}

fn uptime() -> u64 {
    hardware::read("/proc/uptime").split('.').next().and_then(|text| text.parse().ok()).unwrap_or(0)
}
fn key_file() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("multitool.key")
}
fn show(address: &str) {
    println!("{address}");
    // Its own window without the browser's bars, if the browser offers one.
    for (program, arguments) in [("firefox", vec!["--new-window", address]), ("xdg-open", vec![address])] {
        if run::has(program) && Command::new(program).args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok() {
            return;
        }
    }
    println!("Open this address in a browser on this computer.");
}

pub fn open(way: Way) -> io::Result<()> {
    let port = std::env::var("MULTITOOL_PORT").ok().and_then(|text| text.parse().ok()).unwrap_or(PORT);
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        // Already open: show that one.
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
            let key = fs::read_to_string(key_file()).map_err(|_| io::Error::other(format!("Port {port} is used by another program.")))?;
            show(&format!("http://127.0.0.1:{port}/open?key={key}"));
            return Ok(());
        }
        Err(e) => return Err(e),
    };
    let key = store::hex(&store::random::<32>());
    let _ = fs::remove_file(key_file());
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(key_file())?.write_all(key.as_bytes())?;
    let tool = Arc::new(Tool { way, key, port, store: Arc::new(Store::usual()?), jobs: Jobs::default(), seen: AtomicU64::new(uptime()), devices: Mutex::new(None) });
    tool.store.log("opened");
    let address = format!("http://127.0.0.1:{port}/open?key={}", tool.key);
    match way {
        Way::Window => show(&address),
        Way::Quiet => println!("{address}"),
        Way::Desktop => drop(std::thread::spawn(move || shell::keep_open(&address))),
    }

    let watched = tool.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(20));
        // The window was closed. Nothing keeps running in the background.
        if way == Way::Window && uptime() - watched.seen.load(Ordering::SeqCst) > 300 && !watched.jobs.is_running() {
            let _ = fs::remove_file(key_file());
            std::process::exit(0);
        }
    });
    for stream in listener.incoming().flatten() {
        let tool = tool.clone();
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
            let _ = tool.answer(stream);
        });
    }
    Ok(())
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}
impl Request {
    fn read(stream: &TcpStream) -> io::Result<Self> {
        let mut reader = BufReader::new(stream.take(1024 * 1024));
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let mut words = line.split_whitespace();
        let (method, path) = (words.next().unwrap_or_default().to_string(), words.next().unwrap_or_default().to_string());
        let mut headers = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 || line.trim().is_empty() || headers.len() > 100 {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
            }
        }
        let mut request = Self { method, path, headers, body: Vec::new() };
        let length = request.header("content-length").parse::<usize>().unwrap_or(0);
        if length > 256 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        request.body = vec![0; length];
        reader.read_exact(&mut request.body)?;
        Ok(request)
    }
    fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(other, _)| other == name).map(|(_, value)| value.as_str()).unwrap_or_default()
    }
}

fn respond(mut stream: &TcpStream, status: &str, kind: &str, extra: &str, body: &[u8]) -> io::Result<()> {
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}{}\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: {POLICY}\r\nConnection: close\r\n{extra}\r\n", body.len(), if extra.contains("Cache-Control") { "" } else { "\r\nCache-Control: no-store" });
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}
fn unescape(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let hex = (first == b'%').then(|| after.get(..2).and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok())).flatten();
        bytes.push(hex.unwrap_or(first));
        rest = if hex.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
fn same(one: &str, two: &str) -> bool {
    one.len() == two.len() && one.bytes().zip(two.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

type Answer = Result<Value, (&'static str, Value)>;
fn wrong(text: impl ToString) -> (&'static str, Value) {
    ("400 Bad Request", json!({ "error": text.to_string() }))
}

impl Tool {
    fn answer(&self, stream: TcpStream) -> io::Result<()> {
        let request = Request::read(&stream)?;
        let own = format!("127.0.0.1:{}", self.port);
        // Another name for this address would mean that a website is behind the request.
        if request.header("host") != own {
            return respond(&stream, "403 Forbidden", "text/plain", "", b"Only from this computer.");
        }
        if let Some(key) = request.path.strip_prefix("/open?key=") {
            let good = same(key, &self.key);
            let extra = if good { format!("Location: /\r\nSet-Cookie: multitool={}; Path=/; HttpOnly; SameSite=Strict\r\n", self.key) } else { String::new() };
            return respond(&stream, if good { "303 See Other" } else { "403 Forbidden" }, "text/plain", &extra, b"");
        }
        let cookie = request.header("cookie").split(';').find_map(|part| part.trim().strip_prefix("multitool=")).unwrap_or_default();
        let origin = request.header("origin");
        if !same(cookie, &self.key) || !(origin.is_empty() || origin == format!("http://{own}")) {
            return respond(&stream, "403 Forbidden", "text/plain; charset=utf-8", "", "Open HackOS from the menu.".as_bytes());
        }
        self.seen.store(uptime(), Ordering::SeqCst);
        if request.method == "GET"
            && let Some((_, kind, bytes)) = FILES.iter().find(|(path, ..)| *path == request.path)
        {
            return respond(&stream, "200 OK", kind, "", bytes);
        }
        // Pictures from this computer's own folders. As images, they can't run anything.
        let picture = match request.path.trim_start_matches('/').split_once('/') {
            Some(("icon", id)) => {
                let id = unescape(id);
                Some(own::for_app(&id).or_else(|| apps::icon(&id)))
            },
            Some(("shelf", id)) => Some(market::picture(&unescape(id))),
            Some(("own", name)) => Some(own::read(name)),
            Some(("wallpaper", name)) => Some(wallpaper::read(&unescape(name))),
            _ => None,
        };
        if let Some(picture) = picture.filter(|_| request.method == "GET") {
            return match picture {
                Some((kind, bytes)) => respond(&stream, "200 OK", kind, "Cache-Control: private, max-age=86400\r\n", &bytes),
                None => respond(&stream, "404 Not Found", "text/plain", "", b""),
            };
        }
        let (status, body) = match self.api(&request) {
            Ok(body) => ("200 OK", body),
            Err(problem) => problem,
        };
        respond(&stream, status, "application/json", "", &serde_json::to_vec(&body)?)
    }

    fn api(&self, request: &Request) -> Answer {
        fn body<T: for<'a> Deserialize<'a>>(request: &Request) -> Result<T, (&'static str, Value)> {
            if request.header("content-type") != "application/json" {
                return Err(wrong("Expected JSON."));
            }
            serde_json::from_slice(&request.body).map_err(wrong)
        }
        let parts: Vec<&str> = request.path.trim_start_matches("/api/").split('/').collect();
        match (request.method.as_str(), parts.as_slice()) {
            ("GET", ["overview"]) => Ok(json!({ "version": crate::VERSION, "desktop": self.way == Way::Desktop, "system": hardware::system(), "now": store::now(),
                "tools": { "wifi": run::has("nmcli"), "bluetooth": run::has("bluetoothctl"), "network": run::has("ip") && run::has("ping"), "website": run::has("openssl") } })),
            ("GET", ["health"]) => Ok(json!(hardware::health())),
            ("GET", ["hardware"]) => Ok(json!({ "devices": self.devices(), "abilities": hardware::abilities() })),
            ("GET", ["network"]) => Ok(json!({ "interfaces": net::interfaces(), "gateways": net::gateways(), "nameServers": net::name_servers(), "repair": net::repair() })),
            ("GET", ["bluetooth"]) => Ok(bluetooth::adapter()),
            ("GET", ["apps"]) => {
                shell::READY.store(true, Ordering::SeqCst);
                Ok(json!({ "apps": apps::list(), "offers": apps::offers() }))
            }
            ("POST", ["apps", "start"]) => {
                #[derive(Deserialize)]
                struct Start {
                    id: String,
                }
                apps::start(&body::<Start>(request)?.id).map(|()| Value::Null).map_err(wrong)
            }
            ("GET", ["market"]) => Ok(market::state()),
            ("POST", ["market", "ask"]) => market::ask(&body::<Value>(request)?).map_err(wrong),
            ("POST", ["market", "act"]) => market::act(&body(request)?).map(|()| Value::Null).map_err(wrong),
            // The page where a hotel's or school's network asks for a sign-in.
            ("POST", ["signin"]) => apps::spawn("xdg-open", &["http://connectivity-check.ubuntu.com/".into()]).map(|()| Value::Null).map_err(wrong),
            ("GET", ["look"]) => Ok(own::look()),
            ("POST", ["look"]) => own::set_look(&body::<Value>(request)?).map(|()| Value::Null).map_err(wrong),
            ("POST", ["updates"]) => apps::in_terminal("updates").map(|()| Value::Null).map_err(wrong),
            ("POST", ["copy"]) => apps::in_terminal("copy").map(|()| Value::Null).map_err(wrong),
            ("GET", ["wallpapers"]) => Ok(json!(wallpaper::list())),
            ("POST", ["names"]) => {
                #[derive(Deserialize)]
                struct Names {
                    public: bool,
                }
                control::name_servers(body::<Names>(request)?.public).map(|()| Value::Null).map_err(wrong)
            }
            ("GET", ["control"]) => Ok(control::state()),
            ("POST", ["control"]) => control::change(body(request)?).map(|()| Value::Null).map_err(wrong),
            ("GET", ["wifi", "saved"]) => Ok(json!(control::saved())),
            // Asked for one at a time, and kept neither here nor in the log.
            ("POST", ["wifi", "saved", id, "password"]) => {
                self.store.log("showed a saved Wi-Fi password");
                control::password(id).map(|password| json!({ "password": password })).map_err(wrong)
            }
            ("POST", ["wifi", "saved", id, "delete"]) => {
                control::forget(id).map_err(wrong)?;
                self.store.log("deleted a saved Wi-Fi network");
                Ok(Value::Null)
            }
            ("GET", ["wifi", "join"]) => Ok(control::join_state()),
            ("POST", ["wifi", "join"]) => control::start_join(body(request)?).map(|()| Value::Null).map_err(wrong),
            ("GET", ["job"]) => Ok(json!(self.jobs.current().map(|job| job.view()))),
            ("POST", ["job"]) => self.jobs.start(&self.store, body::<Order>(request)?).map(|view| json!(view)).map_err(wrong),
            ("POST", ["job", "stop"]) => {
                if let Some(job) = self.jobs.current() {
                    job.stop.store(true, Ordering::SeqCst);
                }
                Ok(Value::Null)
            }
            ("GET", ["records"]) => Ok(json!(self.store.records().iter().map(|r| json!({ "id": r.id, "kind": r.kind, "target": r.target, "assessment": r.assessment, "at": r.at, "intact": r.is_intact(),
                "findings": r.data["findings"].as_array().map(Vec::len) })).collect::<Vec<_>>())),
            ("GET", ["records", id]) => self.store.record(id).map(|r| json!(r)).ok_or_else(|| wrong("This result doesn't exist any more.")),
            ("POST", ["records", id, "delete"]) => self.store.delete_record(id).map(|()| Value::Null).map_err(wrong),
            ("GET", ["assessments"]) => Ok(json!(self.store.assessments())),
            ("POST", ["assessments"]) => {
                let mut new: Assessment = body(request)?;
                new.targets = new.targets.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
                let errors = assess::check(&new);
                if !errors.is_empty() {
                    return Err(("400 Bad Request", json!({ "error": "Some parts are missing.", "fields": errors.into_iter().rev().collect::<std::collections::HashMap<_, _>>() })));
                }
                // An agreed scope isn't changed afterwards. A new one is made instead.
                (new.id, new.created, new.closed) = (store::new_id(), store::now(), false);
                self.store.save_assessment(&new).map_err(wrong)?;
                self.store.log(&format!("made the assessment {}", new.name));
                Ok(json!(new))
            }
            ("POST", ["assessments", id, "close"]) => {
                let mut assessment = self.store.assessment(id).ok_or_else(|| wrong("This assessment doesn't exist any more."))?;
                assessment.closed = true;
                self.store.save_assessment(&assessment).map_err(wrong)?;
                self.store.log(&format!("closed the assessment {}", assessment.name));
                Ok(json!(assessment))
            }
            ("POST", ["report"]) => {
                #[derive(Deserialize)]
                struct Wanted {
                    assessment: Option<String>,
                    record: Option<String>,
                }
                let wanted: Wanted = body(request)?;
                let assessment = wanted.assessment.as_deref().and_then(|id| self.store.assessment(id));
                let records: Vec<_> = self.store.records().into_iter().filter(|r| match &wanted.record { Some(id) => r.id == *id, None => wanted.assessment.is_some() && r.assessment == wanted.assessment }).collect();
                if records.is_empty() {
                    return Err(wrong("There are no results to report yet."));
                }
                report::save(&self.store, assessment.as_ref(), &records).map(|path| json!({ "path": path })).map_err(wrong)
            }
            ("GET", ["log"]) => Ok(json!(self.store.history())),
            _ => Err(("404 Not Found", json!({ "error": "Not found" }))),
        }
    }

    /// Reading all driver lists takes a moment on this processor, so it happens again only
    /// when something was plugged in or out.
    fn devices(&self) -> Value {
        let now: Vec<PathBuf> = ["/sys/bus/usb/devices", "/sys/bus/pci/devices", "/sys/class/net", "/sys/class/bluetooth", "/sys/class/video4linux"].iter().flat_map(hardware::folders).collect();
        let mut last = self.devices.lock().unwrap();
        if last.as_ref().is_none_or(|(before, _)| *before != now) {
            *last = Some((now, json!(hardware::devices())));
        }
        last.as_ref().map(|(_, devices)| devices.clone()).unwrap_or_default()
    }
}

