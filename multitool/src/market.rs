//! Applications that can be added: the Flathub library, and small ones from Ubuntu itself.
//! Installing happens in a terminal window, where the user sees it and types the password.

use crate::{apps, run};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

const FLATHUB: &str = "/usr/share/multitool-os/flathub";
/// Package, name, what it is, icon. These need far less space than the same from Flathub.
const UBUNTU: &[(&str, &str, &str, &str)] = &[
    ("localsend", "LocalSend", "Sends files to phones and computers nearby. From its makers", "localsend"),
    ("vlc", "VLC", "Plays nearly every video and sound", "vlc"),
    ("mpv", "mpv", "A light video player, good for older computers", "mpv"),
    ("audacity", "Audacity", "Records and edits sound", "audacity"),
    ("gimp", "GIMP", "Edits photos and pictures", "gimp"),
    ("inkscape", "Inkscape", "Draws logos and illustrations", "org.inkscape.Inkscape"),
    ("kolourpaint", "KolourPaint", "Simple drawing, like Paint", "kolourpaint"),
    ("keepassxc", "KeePassXC", "Keeps passwords in one locked file", "keepassxc"),
    ("filezilla", "FileZilla", "Moves files to and from servers", "filezilla"),
    ("qbittorrent", "qBittorrent", "Downloads torrents", "qbittorrent"),
    ("remmina", "Remmina", "Shows the screen of another computer", "org.remmina.Remmina"),
    ("geany", "Geany", "A small editor for writing code", "geany"),
    ("blueman", "Blueman", "Pairs Bluetooth headphones and keyboards", "blueman"),
    ("gcompris-qt", "GCompris", "Learning games for children", "gcompris-qt"),
    ("supertux", "SuperTux", "A jump and run game with a penguin", "supertux2"),
    ("scummvm", "ScummVM", "Plays classic adventure games", "scummvm"),
];

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}
fn pictures() -> PathBuf {
    home().join(".cache/multitool/flathub")
}
/// Names such as org.localsend.localsend_app, and nothing a shell could read otherwise.
fn is_id(id: &str) -> bool {
    id.len() < 200 && id.split('.').count() > 2 && id.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')) && !id.starts_with('-')
}
fn flatpaks() -> Vec<String> {
    let mut all: Vec<String> = [home().join(".local/share/flatpak/app"), "/var/lib/flatpak/app".into()].iter().flat_map(crate::hardware::folders)
        .filter(|path| path.join("current").exists()).map(|path| crate::hardware::name(&path)).collect();
    all.sort();
    all.dedup();
    all
}
fn packages() -> Vec<String> {
    let mut arguments = vec!["-W", "-f", "${Package} ${db:Status-Status}\\n"];
    arguments.extend(UBUNTU.iter().map(|item| item.0));
    // It also reports the ones that aren't there, as an error.
    run::run("dpkg-query", &arguments, b"", Duration::from_secs(10), None).map(|out| out.text.lines().filter_map(|line| line.strip_suffix(" installed")).map(str::to_string).collect()).unwrap_or_default()
}

pub fn state() -> Value {
    let here = packages();
    let known = apps::list();
    let free = run::text("df", &["--output=avail", "-B1", &home().to_string_lossy()]).unwrap_or_default().lines().last().and_then(|line| line.trim().parse::<u64>().ok());
    json!({
        "ready": Path::new(FLATHUB).is_file(), "free": free,
        "flathub": flatpaks().iter().map(|id| json!({ "id": id, "name": known.iter().find(|app| app.id == *id).map_or(id.as_str(), |app| app.name.as_str()) })).collect::<Vec<_>>(),
        "ubuntu": UBUNTU.iter().map(|(id, name, about, _)| json!({ "id": id, "name": name, "about": about, "installed": here.iter().any(|item| item == id) })).collect::<Vec<_>>(),
    })
}

/// Passes one question to Flathub on, and its answer back.
pub fn ask(question: &Value) -> Result<Value, String> {
    let out = run::run("python3", &["-I", FLATHUB, &pictures().to_string_lossy()], question.to_string().as_bytes(), Duration::from_secs(60), None)?;
    let answer: Value = serde_json::from_str(&out.text).map_err(|_| "Flathub can't be reached. Check the internet connection.".to_string())?;
    match answer["error"].as_str() { Some(text) => Err(text.into()), None => Ok(answer) }
}

#[derive(Deserialize)]
pub struct Act {
    from: String,
    id: String,
    action: String,
}
pub fn act(act: &Act) -> Result<(), String> {
    let good = match act.from.as_str() { "flathub" => is_id(&act.id), "ubuntu" => UBUNTU.iter().any(|item| item.0 == act.id), _ => false };
    if !good {
        return Err("This application isn't known here.".into());
    }
    match (act.action.as_str(), act.from.as_str()) {
        ("open", "flathub") => apps::start(&act.id),
        ("open", _) => {
            let files = run::text("dpkg", &["-L", &act.id]).unwrap_or_default();
            let ids = files.lines().filter_map(|line| line.strip_prefix("/usr/share/applications/")?.strip_suffix(".desktop"));
            let known = apps::list();
            let id = ids.into_iter().find(|id| known.iter().any(|app| app.id == *id)).ok_or("It is installed, but has no window of its own.")?.to_string();
            apps::start(&id)
        }
        ("install" | "remove", from) => apps::in_terminal(&format!("{} {from} {}", act.action, act.id)),
        _ => Err("Unknown action.".into()),
    }
}

/// The picture of what is offered, such as "flathub/org.localsend.localsend_app".
pub fn picture(path: &str) -> Option<(&'static str, Vec<u8>)> {
    match path.split_once('/')? {
        ("flathub", id) if is_id(id) => std::fs::read(pictures().join(format!("{id}.png"))).ok().map(|bytes| ("image/png", bytes)).or_else(|| apps::icon(id)),
        ("ubuntu", id) => apps::picture(UBUNTU.iter().find(|item| item.0 == id)?.3),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_real_names_reach_the_terminal() {
        assert!(is_id("org.localsend.localsend_app") && is_id("com.github.tchx84.Flatseal"));
        for bad in ["vlc", "a.b", "a..b.c", "org.x.y; reboot", "org.x.$(id)", "../a.b.c", "-a.b.c", "org.x.y z", ""] {
            assert!(!is_id(bad), "{bad}");
        }
        let act = |from: &str, id: &str, action: &str| act(&Act { from: from.into(), id: id.into(), action: action.into() });
        assert!(act("ubuntu", "openbox", "remove").is_err() && act("other", "vlc", "install").is_err() && act("ubuntu", "vlc", "purge").is_err());
    }
}
