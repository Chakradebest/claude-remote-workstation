//! The Multitool: a small server on this computer only, and its interface in the browser.

mod assess;
mod bluetooth;
mod hardware;
mod inventory;
mod jobs;
mod net;
mod report;
mod run;
mod server;
mod store;
mod website;
mod wifi;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        None => server::open(true),
        Some("serve") => server::open(false),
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
