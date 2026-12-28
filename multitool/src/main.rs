//! The Multitool: a small server on this computer only, and its interface in the browser.

mod apps;
mod assess;
mod bluetooth;
mod control;
mod hardware;
mod inventory;
mod jobs;
mod market;
mod net;
mod own;
mod report;
mod run;
mod server;
mod shell;
mod store;
mod wallpaper;
mod website;
mod wifi;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        None => server::open(server::Way::Window),
        Some("serve") => server::open(server::Way::Quiet),
        // Used by the Multitool session.
        Some("shell") => server::open(server::Way::Desktop),
        Some("home") => shell::home().map_err(|e| std::io::Error::other(e.to_string())),
        // Everything it can see without asking anyone, for a file or another computer.
        Some("check") => report::self_check(),
        Some("--version") => {
            println!("{VERSION}");
            Ok(())
        }
        _ => {
            println!("multitool {VERSION}\n\n  (nothing)  open the Multitool\n  check      print what works on this computer\n  serve      start without opening the browser");
            Ok(())
        }
    };
    if let Err(problem) = result {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}
