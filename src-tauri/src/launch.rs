//! Starts programs the user has set up. Nothing goes through a shell, so no part
//! of a shortcut is ever read as a command.

use crate::error::{Result, error};
use crate::storage::{Saved, SavedDevice};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Finds a program by its full path, or by its name in PATH.
pub fn find(program: &str) -> Option<PathBuf> {
    if program.trim().is_empty() {
        return None;
    }
    let path = Path::new(program);
    // "tools\app.exe" would depend on where this app happened to start.
    if path.components().count() > 1 && !path.is_absolute() {
        return None;
    }
    which::which(program).ok()
}

/// Letters that a host name or IP address can have. A leading dash would be read as an option.
pub fn is_address(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphanumeric() || c == ':')
        && text.len() <= 253
        && text.chars().all(|c| c.is_ascii_alphanumeric() || "-.:%".contains(c))
}

pub fn fill_in(args: &[String], device: Option<&SavedDevice>) -> Result<Vec<String>> {
    args.iter()
        .map(|arg| {
            if !arg.contains("{host}") {
                return Ok(arg.clone());
            }
            let address = device.map(|d| d.address.as_str()).unwrap_or_default();
            if address.is_empty() {
                return Err(error("no-address", ""));
            }
            if !is_address(address) {
                return Err(error("bad-address", address));
            }
            Ok(arg.replace("{host}", address))
        })
        .collect()
}

pub fn shortcut(saved: &Saved, id: &str) -> Result<()> {
    let shortcut = saved.shortcuts.iter().find(|s| s.id == id).ok_or_else(|| error("not-saved", ""))?;
    let device = saved.devices.iter().find(|d| Some(&d.id) == shortcut.device_id.as_ref());
    let args = fill_in(&shortcut.args, device)?;
    start(&shortcut.program, &args)
}

pub fn project(saved: &Saved, id: &str, in_editor: bool) -> Result<()> {
    let project = saved.projects.iter().find(|p| p.id == id).ok_or_else(|| error("not-saved", ""))?;
    let folder = Path::new(&project.folder);
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(error("folder-missing", &project.folder));
    }
    let program = match in_editor {
        true if saved.settings.editor.trim().is_empty() => return Err(error("no-editor", "")),
        true => saved.settings.editor.as_str(),
        false if cfg!(windows) => "explorer",
        false => "xdg-open",
    };
    start(program, std::slice::from_ref(&project.folder))
}

fn start(program: &str, args: &[String]) -> Result<()> {
    let path = find(program).ok_or_else(|| error("program-missing", program))?;
    let mut command = Command::new(&path);
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x10;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // "code" is a script. It needs no window of its own; ssh and other console programs do.
        let script = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
        command.creation_flags(if script { CREATE_NO_WINDOW } else { CREATE_NEW_CONSOLE });
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own group, so closing this app doesn't close what it started.
        command.process_group(0).stdin(std::process::Stdio::null());
    }
    let mut child = command.spawn().map_err(|e| error("start-failed", e))?;
    // Collects the exit status, so finished programs don't linger in the process list.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{SavedProject, SavedSettings, SavedShortcut};

    fn device(address: &str) -> SavedDevice {
        SavedDevice { id: "d".into(), address: address.into(), port: 22 }
    }
    fn saved(program: &str, args: &[&str], folder: &str, editor: &str) -> Saved {
        Saved {
            settings: SavedSettings { editor: editor.into() },
            devices: vec![device("box.local")],
            projects: vec![SavedProject { id: "p".into(), folder: folder.into() }],
            shortcuts: vec![SavedShortcut {
                id: "s".into(),
                program: program.into(),
                args: args.iter().map(|a| a.to_string()).collect(),
                device_id: Some("d".into()),
            }],
        }
    }

    #[test]
    fn missing_things_have_their_own_codes() {
        let all = saved("no-such-program-here", &[], "/no/such/folder", "");
        assert_eq!(shortcut(&all, "s").unwrap_err().code, "program-missing");
        assert_eq!(shortcut(&all, "other").unwrap_err().code, "not-saved");
        assert_eq!(project(&all, "p", true).unwrap_err().code, "folder-missing");
        let here = std::env::temp_dir();
        let all = saved("", &[], here.to_str().unwrap(), "");
        assert_eq!(project(&all, "p", true).unwrap_err().code, "no-editor");
    }

    #[test]
    fn relative_paths_are_not_searched() {
        assert_eq!(find("tools/app"), None);
        assert_eq!(find("  "), None);
        assert!(find("cargo").is_some());
    }

    #[test]
    fn the_address_is_filled_in_only_when_safe() {
        let args = vec!["/v:{host}".to_string(), "plain".to_string()];
        assert_eq!(fill_in(&args, Some(&device("box.local"))).unwrap(), ["/v:box.local", "plain"]);
        assert_eq!(fill_in(&args, Some(&device(""))).unwrap_err().code, "no-address");
        assert_eq!(fill_in(&args, None).unwrap_err().code, "no-address");
        for bad in ["-oProxyCommand=calc", "a b", "a;b", "a&b", "$(x)", "a\"b"] {
            assert_eq!(fill_in(&args, Some(&device(bad))).unwrap_err().code, "bad-address", "{bad}");
        }
        assert!(is_address("fe80::1%3") && is_address("192.168.1.20"));
    }

    /// Starts a real program and looks at what it received.
    #[test]
    fn starts_a_program_with_exact_arguments() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.txt");
        let script = "import sys,json,os;t=sys.argv[1]+'.part';open(t,'w').write(json.dumps(sys.argv[2:]));os.replace(t,sys.argv[1])";
        let python = if cfg!(windows) { "python" } else { "python3" };
        let args = ["-c", script, out.to_str().unwrap(), "two words", "a&b", "%PATH%", "ssh://{host}"];
        shortcut(&saved(python, &args, "", ""), "s").unwrap();
        let received = (0..100)
            .find_map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(50));
                std::fs::read_to_string(&out).ok()
            })
            .expect("the program should have written its arguments");
        assert_eq!(received, r#"["two words", "a&b", "%PATH%", "ssh://box.local"]"#);
    }
}
