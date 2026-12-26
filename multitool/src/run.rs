//! Starts the system's own tools, without a shell and with a time limit.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct Output {
    pub ok: bool,
    pub text: String,
    pub errors: String,
}

pub fn has(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).chain(["/usr/sbin".into(), "/sbin".into()]).any(|folder| folder.join(program).is_file()))
}

pub fn run(program: &str, arguments: &[&str], input: &[u8], limit: Duration, stop: Option<&AtomicBool>) -> Result<Output, String> {
    let mut child = Command::new(program)
        .args(arguments)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { format!("{program} isn't installed") } else { format!("{program}: {e}") })?;
    let mut stdin = child.stdin.take().expect("piped");
    let input = input.to_vec();
    std::thread::spawn(move || std::io::Write::write_all(&mut stdin, &input));
    let read = |mut from: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = (&mut from).take(4 * 1024 * 1024).read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let out = read(Box::new(child.stdout.take().expect("piped")));
    let err = read(Box::new(child.stderr.take().expect("piped")));
    let end = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break Some(status);
        }
        if Instant::now() > end || stop.is_some_and(|stop| stop.load(Ordering::SeqCst)) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ok(Output { ok: status.is_some_and(|status| status.success()), text: out.join().unwrap_or_default(), errors: err.join().unwrap_or_default() })
}

/// The text of a quick command, or nothing.
pub fn text(program: &str, arguments: &[&str]) -> Option<String> {
    run(program, arguments, b"", Duration::from_secs(8), None).ok().filter(|out| out.ok).map(|out| out.text)
}
