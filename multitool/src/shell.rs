//! Being the desktop: keeps the Multitool's own window open behind all others.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, Ordering};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask};

/// The name by which the window manager knows the window: see desktop/rc.xml.
const CLASS: &str = "multitool";

fn profile() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    // Firefox as a snap may only use its own folder.
    if fs::canonicalize("/snap/firefox/current").is_ok() { home.join("snap/firefox/common/multitool") } else { home.join(".local/share/multitool/window") }
}

/// A plain window without tabs, address bar, history or reports. Only for the Multitool: the
/// user's own Firefox isn't changed.
fn prepare(profile: &PathBuf) -> io::Result<()> {
    fs::create_dir_all(profile.join("chrome"))?;
    fs::write(profile.join("user.js"), [
        ("toolkit.legacyUserProfileCustomizations.stylesheets", "true"), ("browser.shell.checkDefaultBrowser", "false"), ("browser.aboutwelcome.enabled", "false"), ("browser.startup.page", "0"),
        ("browser.startup.homepage_override.mstone", "\"ignore\""), ("startup.homepage_welcome_url", "\"\""), ("browser.sessionstore.resume_from_crash", "false"), ("browser.tabs.inTitlebar", "0"), ("browser.tabs.warnOnClose", "false"),
        ("datareporting.policy.dataSubmissionEnabled", "false"), ("datareporting.healthreport.uploadEnabled", "false"), ("toolkit.telemetry.enabled", "false"), ("app.normandy.enabled", "false"), ("termsofuse.bypassNotification", "true"),
        ("places.history.enabled", "false"), ("signon.rememberSignons", "false"), ("browser.formfill.enable", "false"), ("browser.translations.enable", "false"), ("extensions.pocket.enabled", "false"),
        ("network.captive-portal-service.enabled", "false"), ("network.connectivity-service.enabled", "false"), ("browser.cache.disk.enable", "false"), ("dom.ipc.processCount", "1"), ("dom.ipc.processCount.webIsolated", "1"), ("fission.autostart", "false"), ("media.rdd-process.enabled", "false"), ("media.utility-process.enabled", "false"), ("network.process.enabled", "false"),
        ("browser.sessionhistory.max_entries", "2"), ("browser.sessionhistory.max_total_viewers", "0"), ("javascript.options.mem.gc_frequency", "30"), ("layers.acceleration.disabled", "false"), ("browser.newtab.preload", "false"), ("browser.newtabpage.enabled", "false"),
        ("browser.safebrowsing.malware.enabled", "false"), ("browser.safebrowsing.phishing.enabled", "false"), ("browser.ml.enable", "false"), ("browser.discovery.enabled", "false"), ("app.update.auto", "false"), ("extensions.getAddons.cache.enabled", "false"), ("general.smoothScroll", "true"), ("nglayout.initialpaint.delay", "0"), ("content.notify.interval", "100000"), ("dom.ipc.processPrelaunch.enabled", "false"), ("accessibility.typeaheadfind", "false"),
    ].iter().map(|(key, value)| format!("user_pref(\"{key}\", {value});\n")).collect::<String>())?;
    fs::write(profile.join("chrome/userChrome.css"), "#navigator-toolbox, #sidebar-main, #statuspanel { display: none !important; }\n")
}

/// Set when the home screen has asked for its first content.
pub static READY: AtomicBool = AtomicBool::new(false);
const BACK: [u8; 3] = [0xf1, 0xf3, 0xf7];

/// Covers the screen with the logo at once, until the home screen is there. Firefox takes a
/// while on an old computer, and an empty desktop looks like something went wrong.
fn splash() -> Result<(), Box<dyn std::error::Error>> {
    use x11rb::protocol::xproto::{CreateGCAux, CreateWindowAux, ImageFormat, Rectangle, WindowClass};
    let picture = crate::own::read("splash").filter(|(kind, _)| *kind == "image/png").map(|(_, bytes)| bytes).or_else(|| fs::read("/usr/share/multitool-os/splash.png").ok()).ok_or("no picture")?;
    let mut decoder = png::Decoder::new(io::Cursor::new(picture));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut pixels)?;
    let (screen, number) = x11rb::connect(None)?;
    let root = &screen.setup().roots[number];
    if info.color_type != png::ColorType::Rgba || root.root_depth != 24 || info.width > 1000 || info.height > 700 {
        return Err("another kind of picture or screen".into());
    }
    let (width, height) = (info.width as usize, info.height as usize);
    let shown: Vec<u8> = pixels.chunks_exact(4).flat_map(|p| {
        let mix = |i: usize| ((u32::from(p[i]) * u32::from(p[3]) + u32::from(BACK[i]) * (255 - u32::from(p[3]))) / 255) as u8;
        [mix(2), mix(1), mix(0), 0]
    }).collect();
    let (pixmap, paint, window) = (screen.generate_id()?, screen.generate_id()?, screen.generate_id()?);
    let (wide, high) = (root.width_in_pixels, root.height_in_pixels);
    screen.create_pixmap(24, pixmap, root.root, wide, high)?;
    screen.create_gc(paint, pixmap, &CreateGCAux::new().foreground(u32::from_be_bytes([0, BACK[0], BACK[1], BACK[2]])))?;
    screen.poly_fill_rectangle(pixmap, paint, &[Rectangle { x: 0, y: 0, width: wide, height: high }])?;
    let (left, top) = ((i32::from(wide) - width as i32) / 2, (i32::from(high) - height as i32) / 2);
    for (row, part) in shown.chunks(width * 4 * 32).enumerate() {
        screen.put_image(ImageFormat::Z_PIXMAP, pixmap, paint, width as u16, (part.len() / width / 4) as u16, left as i16, (top + row as i32 * 32) as i16, 0, 24, part)?;
    }
    // Not managed by the window manager, so nothing comes before it.
    screen.create_window(24, window, root.root, 0, 0, wide, high, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new().override_redirect(1).background_pixmap(pixmap))?;
    screen.map_window(window)?;
    screen.flush()?;
    let began = Instant::now();
    while !READY.load(Ordering::SeqCst) && began.elapsed() < Duration::from_secs(40) {
        std::thread::sleep(Duration::from_millis(60));
        // Windows that open meanwhile stay behind it.
        screen.configure_window(window, &x11rb::protocol::xproto::ConfigureWindowAux::new().stack_mode(x11rb::protocol::xproto::StackMode::ABOVE))?;
        screen.flush()?;
    }
    // One moment for the first drawing.
    std::thread::sleep(Duration::from_millis(350));
    screen.destroy_window(window)?;
    screen.flush()?;
    println!("home screen ready after {} ms", began.elapsed().as_millis());
    Ok(())
}

/// Opens the window, and again if it was closed or crashed.
pub fn keep_open(address: &str) {
    std::thread::spawn(|| {
        if let Err(e) = splash() {
            eprintln!("the starting picture: {e}");
        }
        // The session starts its other parts after this.
        if let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR") {
            let _ = fs::write(PathBuf::from(folder).join("multitool-ready"), "");
        }
    });
    let profile = profile();
    if let Err(e) = prepare(&profile) {
        eprintln!("the window's settings: {e}");
    }
    let mut failures = 0;
    while failures < 5 {
        let began = Instant::now();
        let window = Command::new("firefox").args(["--new-instance", "--class", CLASS, "--name", CLASS, "--profile"]).arg(&profile).arg(address).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        match window {
            Ok(mut window) => drop(window.wait()),
            Err(e) => eprintln!("firefox: {e}"),
        }
        failures = if began.elapsed() < Duration::from_secs(20) { failures + 1 } else { 0 };
        std::thread::sleep(Duration::from_secs(1));
    }
    eprintln!("The window closed again and again. Use the menu, or log out and choose Lubuntu.");
}

/// Puts all other windows into the bar, so that the Multitool shows.
pub fn home() -> Result<(), Box<dyn std::error::Error>> {
    let (screen, number) = x11rb::connect(None)?;
    let root = screen.setup().roots[number].root;
    let atom = |name: &str| -> Result<u32, Box<dyn std::error::Error>> { Ok(screen.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let (list, change, kind, normal, dialog, active) = (atom("_NET_CLIENT_LIST")?, atom("WM_CHANGE_STATE")?, atom("_NET_WM_WINDOW_TYPE")?, atom("_NET_WM_WINDOW_TYPE_NORMAL")?, atom("_NET_WM_WINDOW_TYPE_DIALOG")?, atom("_NET_ACTIVE_WINDOW")?);
    let windows = screen.get_property(false, root, list, AtomEnum::WINDOW, 0, 1024)?.reply()?;
    for window in windows.value32().into_iter().flatten() {
        let class = screen.get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?.reply()?.value;
        let own = class.split(|b| *b == 0).any(|part| part == CLASS.as_bytes());
        let kinds: Vec<u32> = screen.get_property(false, window, kind, AtomEnum::ATOM, 0, 16)?.reply()?.value32().into_iter().flatten().collect();
        // The bar and the background have other kinds.
        let ordinary = kinds.is_empty() || kinds.contains(&normal) || kinds.contains(&dialog);
        let message = if own { ClientMessageEvent::new(32, window, active, [2, 0, 0, 0, 0]) } else if ordinary { ClientMessageEvent::new(32, window, change, [3, 0, 0, 0, 0]) } else { continue };
        screen.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, message)?;
    }
    screen.flush()?;
    // Waits until the messages have really arrived.
    screen.get_input_focus()?.reply()?;
    Ok(())
}

