//! The applications on this computer, as the system's own menu lists them. The interface
//! starts one by its ID, and can't name a program itself.

use crate::hardware::{folders, name};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::SystemTime;

/// Installs what the home screen offers. Part of the Multitool OS package.
const GET_APP: &str = "/usr/share/multitool-os/get-app";
/// What can be added, and how to tell that it is already here.
const OFFERS: &[(&str, &[&str])] = &[("brave", &["brave-browser", "com.brave.Browser", "brave_brave"]), ("routerdeck", &["routerdeck", "RouterDeck"])];


#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub about: String,
    pub group: &'static str,
    #[serde(skip)]
    command: Vec<String>,
    #[serde(skip)]
    terminal: bool,
    #[serde(skip)]
    icon: String,
}

fn places() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    // The user's own come first and win over the system's.
    vec![home.join(".local/share/applications"), "/usr/local/share/applications".into(), "/usr/share/applications".into(), home.join(".local/share/flatpak/exports/share/applications"), "/var/lib/flatpak/exports/share/applications".into(), "/var/lib/snapd/desktop/applications".into()]
}

/// Splits a command line as the desktop entry rules say, and leaves out placeholders for files.
fn split(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => word.extend(letters.next()),
            '%' => match letters.next() {
                Some('%') => word.push('%'),
                _ => continue,
            },
            c if c.is_whitespace() && !quoted => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    words
}

fn parse(id: &str, text: &str) -> Option<App> {
    let main = text.split("\n[").next()?;
    let get = |key: &str| main.lines().find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('=')).map(str::trim);
    let yes = |key: &str| get(key) == Some("true");
    let lists = |key: &str| get(key).is_some_and(|list| list.split(';').any(|item| item == "LXQt"));
    if get("Type") != Some("Application") || yes("NoDisplay") || yes("Hidden") || lists("NotShowIn") || (get("OnlyShowIn").is_some() && !lists("OnlyShowIn")) {
        return None;
    }
    if get("TryExec").is_some_and(|program| !Path::new(program).is_file() && !crate::run::has(program)) {
        return None;
    }
    let categories = get("Categories").unwrap_or_default();
    let has = |names: &[&str]| categories.split(';').any(|category| names.contains(&category));
    let group = if has(&["Settings", "DesktopSettings", "HardwareSettings"]) { "Settings" } else if has(&["Network", "WebBrowser", "Email"]) { "Internet" } else if has(&["AudioVideo", "Audio", "Video", "Graphics"]) { "Media" }
        else if has(&["Office"]) { "Office" } else if has(&["Development"]) { "Development" } else if has(&["Game"]) { "Games" } else { "Tools" };
    let command = split(get("Exec")?);
    (!command.is_empty()).then(|| App { id: id.into(), name: get("Name").unwrap_or(id).into(), about: get("Comment").or_else(|| get("GenericName")).unwrap_or_default().into(), group, command, terminal: yes("Terminal"), icon: get("Icon").unwrap_or_default().into() })
}

/// Reading the list again for every icon is slow on an old processor, so it happens only when
/// one of the folders has changed.
type Seen = (Vec<Option<SystemTime>>, Vec<App>);
static LAST: Mutex<Option<Seen>> = Mutex::new(None);

pub fn list() -> Vec<App> {
    let now: Vec<_> = places().iter().map(|folder| fs::metadata(folder).and_then(|data| data.modified()).ok()).collect();
    let mut last = LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, apps)) = last.as_ref().filter(|(before, _)| *before == now) {
        return apps.clone();
    }
    let apps = read_all();
    *last = Some((now, apps.clone()));
    apps
}

/// Applications that could be added here.
pub fn offers() -> Vec<&'static str> {
    if !Path::new(GET_APP).is_file() {
        return Vec::new();
    }
    let here = list();
    OFFERS.iter().filter(|(_, ids)| !here.iter().any(|app| ids.iter().any(|id| app.id.starts_with(id)))).map(|(name, _)| *name).collect()
}

fn read_all() -> Vec<App> {
    let mut seen = std::collections::HashSet::new();
    let mut all: Vec<App> = places().iter().flat_map(folders).filter_map(|path| {
        let id = name(&path).strip_suffix(".desktop")?.to_string();
        // A hidden entry of the user also hides the system's with the same name.
        if !seen.insert(id.clone()) || id.starts_with("multitool") {
            return None;
        }
        parse(&id, &fs::read_to_string(path).ok()?)
    }).collect();
    all.sort_by_key(|app| app.name.to_lowercase());
    all
}

pub fn start(id: &str) -> Result<(), String> {
    if let Some(name) = id.strip_prefix("get-").and_then(|name| offers().into_iter().find(|offer| *offer == name)) {
        return in_terminal(name);
    }
    let app = list().into_iter().find(|app| app.id == id).ok_or("This application isn't installed any more.")?;
    let mut words = app.command;
    if app.terminal {
        words = ["qterminal".to_string(), "-e".to_string()].into_iter().chain(words).collect();
    }
    spawn(&words[0], &words[1..]).map_err(|e| format!("{} didn't start. {e}", app.name))
}

/// Installs or removes in a window of its own. Only for words that were checked before.
pub fn in_terminal(words: &str) -> Result<(), String> {
    if !Path::new(GET_APP).is_file() {
        return Err("This works in HackOS only.".into());
    }
    spawn("qterminal", &["-e".into(), format!("{GET_APP} {words}")]).map_err(|e| e.to_string())
}

pub fn spawn(program: &str, arguments: &[String]) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let home = std::env::var_os("HOME").unwrap_or_else(|| "/".into());
    let mut child = Command::new(program).args(arguments).current_dir(home).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The icon's picture and type.
pub fn icon(id: &str) -> Option<(&'static str, Vec<u8>)> {
    picture(&list().into_iter().find(|app| app.id == id)?.icon)
}
pub fn picture(icon: &str) -> Option<(&'static str, Vec<u8>)> {
    let path = if icon.starts_with('/') { PathBuf::from(icon) } else { find_icon(icon)? };
    let kind = match path.extension()?.to_str()? { "svg" => "image/svg+xml", "png" => "image/png", _ => return None };
    fs::read(path).ok().filter(|bytes| bytes.len() < 1024 * 1024).map(|bytes| (kind, bytes))
}

fn find_icon(icon: &str) -> Option<PathBuf> {
    if icon.is_empty() || icon.contains('/') {
        return None;
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/icons");
    let flatpak = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/flatpak/exports/share/icons");
    let sizes = ["scalable", "64x64", "64", "48x48", "48", "128x128", "256x256", "512x512", "1024x1024", "32x32", "32"];
    for theme in ["Papirus", "breeze", "hicolor", "Humanity", "Adwaita", "gnome"] {
        for root in [home.clone(), "/usr/share/icons".into(), flatpak.clone(), "/var/lib/flatpak/exports/share/icons".into()] {
            for size in sizes {
                for file in [format!("{icon}.svg"), format!("{icon}.png")] {
                    // Themes differ in what comes first: the size or the kind.
                    for path in [root.join(theme).join(size).join("apps").join(&file), root.join(theme).join("apps").join(size).join(&file)] {
                        if path.is_file() {
                            return Some(path);
                        }
                    }
                }
            }
        }
    }
    ["png", "svg"].iter().map(|end| PathBuf::from("/usr/share/pixmaps").join(format!("{icon}.{end}"))).find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_commands() {
        assert_eq!(split("firefox %u"), ["firefox"]);
        assert_eq!(split(r#"env A=b "/opt/My App/run" --title "a \"b\" \$c" %F 100%%"#), ["env", "A=b", "/opt/My App/run", "--title", "a \"b\" $c", "100%"]);
    }
    #[test]
    fn follows_the_menu_rules() {
        let good = "[Desktop Entry]\nType=Application\nName=VLC\nName[nl]=Ander\nComment=Plays\nExec=vlc %U\nIcon=vlc\nCategories=AudioVideo;Player;\n[Desktop Action x]\nName=Other\nExec=rm\n";
        let app = parse("vlc", good).unwrap();
        assert_eq!((app.name.as_str(), app.group, app.command.as_slice()), ("VLC", "Media", &["vlc".to_string()][..]));
        for hidden in ["NoDisplay=true", "Hidden=true", "OnlyShowIn=GNOME;", "NotShowIn=KDE;LXQt;", "TryExec=/no/such/program"] {
            assert!(parse("x", &good.replace("Icon=vlc", hidden)).is_none(), "{hidden}");
        }
        assert!(parse("x", &good.replace("Icon=vlc", "OnlyShowIn=LXQt;")).is_some());
    }
}
