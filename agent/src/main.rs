//! The agent on a Chromebook or other Linux computer. A paired computer can see how it is
//! doing, move files, and open a terminal as the user the agent runs as. Never as root.

mod files;
mod menu;
mod server;
mod store;
mod system;
mod terminal;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let store = store::Store::from_environment();
    let command = std::env::args().nth(1).unwrap_or_default();
    let result = match command.as_str() {
        "run" => server::run(store),
        "pair" => menu::pair(&store),
        "status" => menu::status(&store),
        "forget" => menu::forget(&store),
        "menu" => menu::menu(&store),
        "--version" => {
            println!("{VERSION}");
            Ok(())
        }
        _ => {
            println!("workstation-agent {VERSION}\n\n  pair     show a code to pair with your main computer\n  status   show whether it runs and what is paired\n  forget   remove all paired computers\n  menu     choose from a list\n  run      used by the background service");
            Ok(())
        }
    };
    if let Err(problem) = result {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}
