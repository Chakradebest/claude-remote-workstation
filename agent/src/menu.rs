//! What someone at the device itself can do, in a terminal window.

use crate::store::Store;
use std::io::{self, BufRead, Write};
use std::process::Command;
use std::time::Duration;

fn ready(store: &Store) -> io::Result<()> {
    if store.is_ready() {
        return Ok(());
    }
    Err(io::Error::other("The agent isn't running for this user.\nRestart the computer, or run the setup again."))
}

pub fn pair(store: &Store) -> io::Result<()> {
    ready(store)?;
    let code = store.offer_code()?;
    println!("\n  Pairing code:   {} {}\n", &code[..3], &code[3..]);
    println!("  On your main computer, open Claude Remote Workstation,");
    println!("  choose Connect device, pick \"{}\" and type this code.", crate::system::host_name());
    println!("\n  The code works for 5 minutes. Keep this window open.");
    loop {
        std::thread::sleep(Duration::from_millis(500));
        if let Some(name) = store.result() {
            println!("\n  Paired with {name}. You can close this window.");
            return Ok(());
        }
        if !store.is_offering() {
            store.stop_offering();
            return Err(io::Error::other("\n  The code has ended, after 5 minutes or 3 wrong tries. Start again for a new one."));
        }
    }
}

pub fn status(store: &Store) -> io::Result<()> {
    ready(store)?;
    println!("The agent is running on {}.", crate::system::host_name());
    let peers = store.peers();
    if peers.is_empty() {
        println!("No computer is paired.");
    }
    for peer in peers {
        println!("Paired with {} (key {})", peer.name, &peer.id[..16]);
    }
    Ok(())
}

pub fn forget(store: &Store) -> io::Result<()> {
    ready(store)?;
    store.remove_all()?;
    println!("All paired computers were removed. They can't connect any more.");
    Ok(())
}

pub fn menu(store: &Store) -> io::Result<()> {
    loop {
        println!("\n  Workstation Agent\n\n  1  Show a pairing code\n  2  Status\n  3  Remove all paired computers\n  4  Uninstall the agent\n  5  Close\n");
        print!("  Type a number and press Enter: ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().lock().read_line(&mut line)? == 0 {
            return Ok(());
        }
        let result = match line.trim() {
            "1" => pair(store),
            "2" => status(store),
            "3" => forget(store),
            "4" => {
                Command::new("pkexec").args(["dpkg", "--purge", "workstation-agent"]).status()?;
                println!("\n  Press Enter to close.");
                io::stdin().lock().read_line(&mut line)?;
                return Ok(());
            }
            "5" | "" => return Ok(()),
            _ => Ok(()),
        };
        if let Err(problem) = result {
            println!("{problem}");
        }
    }
}
