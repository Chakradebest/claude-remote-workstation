//! Runs the real agent and talks to it as the app does. AGENT_BIN names another copy of it.

use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};
use workstation_link::channel::{Frame, Secure};
use workstation_link::client::{self, Own};
use workstation_link::identity::Identity;
use workstation_link::message::*;

static NEXT_PORT: AtomicU16 = AtomicU16::new(41800);

struct Device {
    dir: tempfile::TempDir,
    process: Child,
    address: SocketAddr,
    key: [u8; 32],
}
impl Drop for Device {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn program() -> String {
    std::env::var("AGENT_BIN").unwrap_or_else(|_| env!("CARGO_BIN_EXE_workstation-agent").into())
}
fn command(dir: &Path, port: u16) -> Command {
    let mut command = Command::new(program());
    command.env("STATE_DIRECTORY", dir.join("state")).env("RUNTIME_DIRECTORY", dir.join("run"))
        .env("HOME", dir.join("home")).env("SHELL", "/bin/bash").env("WORKSTATION_AGENT_PORT", port.to_string());
    command
}
fn start(dir: &Path, port: u16) -> Child {
    let child = command(dir, port).arg("run").stdout(Stdio::null()).spawn().unwrap();
    until("the agent", || TcpStream::connect(("127.0.0.1", port)).ok());
    child
}
fn until<T>(what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Some(value) = check() {
            return value;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    panic!("Timed out: {what}");
}

impl Device {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("home")).unwrap();
        let port = NEXT_PORT.fetch_add(1, Ordering::SeqCst);
        let process = start(dir.path(), port);
        let key: [u8; 32] = fs::read(dir.path().join("state/key")).unwrap()[32..].try_into().unwrap();
        Self { dir, process, address: ([127, 0, 0, 1], port).into(), key }
    }
    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }
    fn code(&self) -> (String, Child) {
        let mut shown = command(self.dir.path(), self.address.port()).arg("pair").stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let mut text = String::new();
        let mut byte = [0];
        let out = shown.stdout.as_mut().unwrap();
        while !text.contains("Keep this window") {
            assert_eq!(out.read(&mut byte).unwrap(), 1, "{text}");
            text.push(byte[0] as char);
        }
        let line = text.split("Pairing code:").nth(1).unwrap().lines().next().unwrap();
        (line.chars().filter(char::is_ascii_digit).collect(), shown)
    }
    fn open(&self, app: &Identity) -> io::Result<(Secure, Welcome)> {
        client::open(&self.address, &own(app), &self.key, Duration::from_secs(3))
    }
    fn paired(&self) -> Identity {
        let app = Identity::new().unwrap();
        let (code, mut window) = self.code();
        let mut link = self.open(&app).unwrap().0;
        assert!(matches!(client::pair(&mut link, &own(&app), &code).unwrap(), Reply::Done));
        assert!(window.wait().unwrap().success());
        app
    }
}
fn own(identity: &Identity) -> Own<'_> {
    Own { identity, name: "ROG", version: "0.2.0" }
}
fn code_of(reply: &Reply) -> &str {
    match reply {
        Reply::Problem { code, .. } => code,
        Reply::Done => "done",
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_stranger_gets_nothing_but_the_chance_to_pair() {
    let device = Device::new();
    let app = Identity::new().unwrap();
    for request in [Request::Stats, Request::Info, Request::List { path: ".".into() }, Request::Reboot, Request::Unpair, Request::History,
        Request::Terminal { session: None, rows: 24, cols: 80 }, Request::Get { path: "x".into(), offset: 0 }] {
        let (mut link, welcome) = device.open(&app).unwrap();
        assert!(!welcome.paired);
        assert_eq!(code_of(&client::request(&mut link, &request).unwrap()), "not-paired");
        assert!(link.receive::<Reply>().is_err(), "the connection must end");
    }
    // Pairing works only while a code is shown at the device.
    let mut link = device.open(&app).unwrap().0;
    assert_eq!(code_of(&client::pair(&mut link, &own(&app), "000000").unwrap()), "no-code");
}

#[test]
fn pairing_needs_the_code_and_allows_three_tries() {
    let device = Device::new();
    let app = Identity::new().unwrap();
    let (code, mut window) = device.code();
    let wrong = if code == "111111" { "222222" } else { "111111" };
    for _ in 0..3 {
        let mut link = device.open(&app).unwrap().0;
        assert_eq!(code_of(&client::pair(&mut link, &own(&app), wrong).unwrap()), "wrong-code");
    }
    let mut link = device.open(&app).unwrap().0;
    assert_eq!(code_of(&client::pair(&mut link, &own(&app), &code).unwrap()), "no-code", "the right code comes too late");
    assert!(!window.wait().unwrap().success());
    assert!(!device.open(&app).unwrap().1.paired);

    let app = device.paired();
    assert!(device.open(&app).unwrap().1.paired);
}

#[test]
fn breaking_off_a_try_uses_it_up() {
    let device = Device::new();
    let app = Identity::new().unwrap();
    let (code, mut window) = device.code();
    for _ in 0..3 {
        let mut link = device.open(&app).unwrap().0;
        assert!(matches!(client::request(&mut link, &Request::Pair).unwrap(), Reply::Done));
    }
    let mut link = device.open(&app).unwrap().0;
    assert_eq!(code_of(&client::pair(&mut link, &own(&app), &code).unwrap()), "no-code");
    let _ = window.wait();
}

#[test]
fn another_device_at_the_same_address_is_noticed() {
    let device = Device::new();
    let app = device.paired();
    let result = client::open(&device.address, &own(&app), &[9; 32], Duration::from_secs(3));
    assert_eq!(result.err().unwrap().kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn pairing_survives_a_restart_and_ends_when_removed() {
    let mut device = Device::new();
    let app = device.paired();
    let mut link = device.open(&app).unwrap().0;
    assert_eq!(code_of(&client::request(&mut link, &Request::RestartAgent).unwrap()), "done");
    assert!(device.process.wait().unwrap().success(), "it ends, and the service starts it again");
    device.process = start(device.dir.path(), device.address.port());
    let (mut link, welcome) = device.open(&app).unwrap();
    assert!(welcome.paired);

    // Removed at the device: an open connection loses access too.
    assert!(command(device.dir.path(), 0).arg("forget").stdout(Stdio::null()).status().unwrap().success());
    assert_eq!(code_of(&client::request(&mut link, &Request::Stats).unwrap()), "not-paired");

    let app = device.paired();
    let mut link = device.open(&app).unwrap().0;
    assert_eq!(code_of(&client::request(&mut link, &Request::Unpair).unwrap()), "done");
    assert!(!device.open(&app).unwrap().1.paired);
}

#[test]
fn tells_how_the_computer_is_doing() {
    let device = Device::new();
    let app = device.paired();
    let mut link = device.open(&app).unwrap().0;
    let Reply::Stats(stats) = client::request(&mut link, &Request::Stats).unwrap() else { panic!() };
    assert!(stats.memory_used > 0 && stats.memory_used < stats.memory_total && stats.disk_total > 0);
    println!("agent memory: {} KB", stats.agent_memory / 1024);
    assert!(stats.agent_memory < 20 * 1024 * 1024);
    let Reply::Info(info) = client::request(&mut link, &Request::Info).unwrap() else { panic!() };
    assert!(!info.os.is_empty() && !info.cpu.is_empty() && info.home.ends_with("home"), "{info:?}");
    let Reply::History { lines } = client::request(&mut link, &Request::History).unwrap() else { panic!() };
    assert!(lines[0].contains("ROG: paired with this device"));
}

fn hash(bytes: &[u8]) -> String {
    workstation_link::hex(&Sha256::digest(bytes))
}
/// Not repeating, so a piece in the wrong place is noticed.
fn sample(length: u32) -> Vec<u8> {
    (0..length / 4).flat_map(|n| n.wrapping_mul(2654435761).to_le_bytes()).collect()
}

#[test]
fn files_go_both_ways_unchanged() {
    let device = Device::new();
    let app = device.paired();
    let mut link = device.open(&app).unwrap().0;
    let here = tempfile::tempdir().unwrap();
    for (name, bytes) in [("empty", vec![]), ("ünï & spaces.bin", sample(5_000_000))] {
        fs::write(here.path().join(name), &bytes).unwrap();
        let mut last = 0;
        let reply = client::upload(&mut link, &here.path().join(name), name, false, &mut |at, _| { last = at; true }).unwrap();
        assert_eq!((code_of(&reply), last), ("done", bytes.len() as u64));
        assert_eq!(fs::read(device.home().join(name)).unwrap(), bytes);
        let Reply::List { entries, .. } = client::request(&mut link, &Request::List { path: ".".into() }).unwrap() else { panic!() };
        let entry = entries.iter().find(|entry| entry.name == name).unwrap();
        for expected in [name.replace(".bin", " (2).bin").replace("empty", "empty (2)"), name.replace(".bin", " (3).bin").replace("empty", "empty (3)")] {
            let got = client::download(&mut link, name, name, entry.size, entry.modified, here.path(), &mut |_, _| true).unwrap().unwrap();
            assert_eq!(got, here.path().join(expected));
            assert_eq!(fs::read(got).unwrap(), bytes);
        }
    }
    // Nothing is replaced unless asked.
    let small = here.path().join("small");
    fs::write(&small, "new").unwrap();
    assert_eq!(code_of(&client::upload(&mut link, &small, "empty", false, &mut |_, _| true).unwrap()), "exists");
    assert_eq!(code_of(&client::upload(&mut link, &small, "empty", true, &mut |_, _| true).unwrap()), "done");
    assert_eq!(fs::read(device.home().join("empty")).unwrap(), b"new");
    assert!(!fs::read_dir(device.home()).unwrap().flatten().any(|f| f.file_name().to_string_lossy().ends_with(".part")));
}

#[test]
fn a_broken_transfer_continues() {
    let device = Device::new();
    let app = device.paired();
    let here = tempfile::tempdir().unwrap();
    let bytes = sample(20_000_000);
    let file = here.path().join("big");
    fs::write(&file, &bytes).unwrap();

    let mut link = device.open(&app).unwrap().0;
    assert!(client::upload(&mut link, &file, "big", false, &mut |at, _| at < 8_000_000).is_err());
    drop(link);
    assert!(!device.home().join("big").exists(), "half a file must not have the real name");
    let (mut first, mut reply) = (None, None);
    until("the device to let go", || {
        let mut link = device.open(&app).unwrap().0;
        let answer = client::upload(&mut link, &file, "big", false, &mut |at, _| { first.get_or_insert(at); true }).unwrap();
        let done = code_of(&answer) != "busy";
        reply = Some(answer);
        done.then_some(())
    });
    assert_eq!(code_of(&reply.unwrap()), "done");
    assert!(first.unwrap() > 1_000_000, "it started over: {first:?}");
    assert_eq!(hash(&fs::read(device.home().join("big")).unwrap()), hash(&bytes));

    let modified = fs::metadata(device.home().join("big")).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let mut link = device.open(&app).unwrap().0;
    let there = tempfile::tempdir().unwrap();
    let size = bytes.len() as u64;
    assert!(client::download(&mut link, "big", "big", size, modified, there.path(), &mut |at, _| at < 8_000_000).is_err());
    let mut link = device.open(&app).unwrap().0;
    let mut first = None;
    let got = client::download(&mut link, "big", "big", size, modified, there.path(), &mut |at, _| { first.get_or_insert(at); true }).unwrap().unwrap();
    assert!(first.unwrap() > 8_000_000);
    assert_eq!(hash(&fs::read(got).unwrap()), hash(&bytes));
    assert_eq!(code_of(&client::download(&mut link, "big", "big", size, modified + 1, there.path(), &mut |_, _| true).unwrap().unwrap_err()), "changed");
}

#[test]
fn files_outside_the_home_folder_stay_out_of_reach() {
    let device = Device::new();
    let app = device.paired();
    std::os::unix::fs::symlink("/etc", device.home().join("link")).unwrap();
    let ask = |request: Request| {
        let mut link = device.open(&app).unwrap().0;
        code_of(&client::request(&mut link, &request).unwrap()).to_string()
    };
    for path in ["/etc", "..", "link", "/"] {
        assert_eq!(ask(Request::List { path: path.into() }), "outside-home", "{path}");
    }
    for path in ["/etc/passwd", "link/passwd", "../state/key"] {
        assert_eq!(ask(Request::Get { path: path.into(), offset: 0 }), "outside-home", "{path}");
    }
    for path in ["../x", "link/x", "/tmp/x"] {
        assert_eq!(ask(Request::MakeFolder { path: path.into() }), "outside-home", "{path}");
        assert_eq!(ask(Request::Put { path: path.into(), size: 1, sha256: "a".repeat(64), replace: true }), "outside-home", "{path}");
    }
    assert_eq!(ask(Request::MakeFolder { path: "a/..".into() }), "bad-name");
    assert_eq!(ask(Request::Get { path: "nothing".into(), offset: 0 }), "not-found");
    assert_eq!(ask(Request::MakeFolder { path: "new".into() }), "done");
    assert_eq!(ask(Request::MakeFolder { path: "new".into() }), "exists");
    assert_eq!(ask(Request::Get { path: "new".into(), offset: 0 }), "not-a-file");
}

fn terminal(device: &Device, app: &Identity, session: Option<String>) -> Result<(Secure, String), Reply> {
    let mut link = device.open(app).unwrap().0;
    match client::request(&mut link, &Request::Terminal { session, rows: 30, cols: 100 }).unwrap() {
        Reply::Session { session } => Ok((link, session)),
        other => Err(other),
    }
}
fn read_until(link: &mut Secure, wanted: &str) -> String {
    let mut text = String::new();
    while !text.contains(wanted) {
        match link.receiver.frame() {
            Ok(Frame::Data(bytes)) => text += &String::from_utf8_lossy(&bytes),
            other => panic!("{other:?} after: {text}"),
        }
    }
    text
}

#[test]
fn a_terminal_works_and_survives_a_lost_connection() {
    let device = Device::new();
    let app = device.paired();
    let (mut link, id) = terminal(&device, &app, None).unwrap();
    link.sender.data(b"stty size; tty; pwd; echo secret=$STATE_DIRECTORY.; X=kept\n").unwrap();
    let text = read_until(&mut link, "secret=.");
    assert!(text.contains("30 100") && text.contains("/dev/pts/") && text.contains("/home"), "{text}");
    link.sender.json(&TerminalSize { rows: 40, cols: 120 }).unwrap();
    link.sender.data(b"sleep 0.2; stty size; (sleep 1; echo mis''sed) &\n").unwrap();
    read_until(&mut link, "40 120");
    drop(link);
    std::thread::sleep(Duration::from_millis(1500));

    let (mut link, again) = terminal(&device, &app, Some(id.clone())).unwrap();
    assert_eq!(again, id);
    read_until(&mut link, "missed");
    link.sender.data(b"echo still $X\n").unwrap();
    read_until(&mut link, "still kept");

    // Ctrl+C reaches the program, so this really is a terminal.
    link.sender.data(b"sleep 60\n").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    link.sender.data(b"\x03echo free $((40+2))\n").unwrap();
    read_until(&mut link, "free 42");
    link.sender.data(b"exit\n").unwrap();
    loop {
        match link.receiver.frame().unwrap() {
            Frame::Json(bytes) => {
                assert!(matches!(serde_json::from_slice(&bytes).unwrap(), Reply::Done));
                break;
            }
            Frame::Data(_) => {}
        }
    }
    assert_eq!(code_of(&terminal(&device, &app, Some(id)).err().unwrap()), "terminal-ended");
}

#[test]
fn removing_the_pairing_ends_its_terminal() {
    let device = Device::new();
    let app = device.paired();
    let (mut link, id) = terminal(&device, &app, None).unwrap();
    link.sender.data(b"echo re''ady\n").unwrap();
    read_until(&mut link, "ready");
    command(device.dir.path(), 0).arg("forget").stdout(Stdio::null()).status().unwrap();
    link.sender.data(b"touch should-not-exist\n").unwrap();
    until("the end", || link.receiver.frame().is_err().then_some(()));
    assert!(!device.home().join("should-not-exist").exists());
    let app = device.paired();
    until("the session to go", || (terminal(&device, &app, Some(id.clone())).err().map(|r| code_of(&r).to_string())? == "terminal-ended").then_some(()));
}

#[test]
fn nonsense_and_crowds_do_no_harm() {
    let device = Device::new();
    let app = device.paired();
    let crowd: Vec<_> = (0..60).filter_map(|n| {
        let mut stream = TcpStream::connect(device.address).ok()?;
        let _ = stream.write_all(&vec![n; 700]);
        Some(stream)
    }).collect();
    std::thread::sleep(Duration::from_millis(200));
    drop(crowd);
    until("room again", || device.open(&app).ok().filter(|(_, welcome)| welcome.paired));
}
