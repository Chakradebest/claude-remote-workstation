//! Reports as one HTML file that opens anywhere and prints well, and a check of this computer.

use crate::jobs::Kind;
use crate::store::{Record, Store};
use crate::{assess::Assessment, bluetooth, hardware, net, run};
use serde_json::Value;
use std::path::PathBuf;

fn safe(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn date(seconds: u64) -> String {
    let (days, rest) = ((seconds / 86400) as i64, seconds % 86400);
    // Days since 1970 to a calendar date, after Howard Hinnant.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{}-{month:02}-{day:02} {:02}:{:02} UTC", yoe + era * 400 + i64::from(month <= 2), rest / 3600, rest % 3600 / 60)
}
pub fn title(kind: Kind) -> &'static str {
    match kind {
        Kind::Wifi => "Wi-Fi survey", Kind::Bluetooth => "Bluetooth inventory", Kind::Network => "Connection check", Kind::Inventory => "Network inventory", Kind::Website => "Website check",
    }
}
fn text(value: &Value) -> String {
    match value {
        Value::String(text) => safe(text),
        Value::Null => String::new(),
        Value::Bool(yes) => if *yes { "yes" } else { "no" }.into(),
        Value::Array(items) => items.iter().map(|item| if item.is_object() { item["name"].as_str().map(|name| format!("{} ({})", safe(name), item["port"])).unwrap_or_default() } else { text(item) }).collect::<Vec<_>>().join(", "),
        other => safe(&other.to_string()),
    }
}
fn table(rows: &Value, columns: &[(&str, &str)]) -> String {
    let rows = rows.as_array().map(Vec::as_slice).unwrap_or_default();
    if rows.is_empty() {
        return "<p>None.</p>".into();
    }
    let head: String = columns.iter().map(|(_, name)| format!("<th>{name}</th>")).collect();
    let body: String = rows.iter().map(|row| format!("<tr>{}</tr>", columns.iter().map(|(key, _)| format!("<td>{}</td>", text(&row[*key]))).collect::<String>())).collect();
    format!("<table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table>")
}
fn findings(data: &Value) -> String {
    let all = data["findings"].as_array().map(Vec::as_slice).unwrap_or_default();
    if all.is_empty() {
        return "<p>No findings. This covers only what was checked, and doesn't prove that a system is secure.</p>".into();
    }
    all.iter().map(|f| format!("<article class=\"{0}\"><h4><b>{0}</b> {1}</h4><p>{2}</p><p><strong>What to do:</strong> {3}</p><p class=\"small\">Seen: {4}</p></article>", text(&f["risk"]), text(&f["title"]), text(&f["why"]), text(&f["fix"]), text(&f["evidence"]))).collect()
}
fn section(record: &Record) -> String {
    let data = &record.data;
    let body = match record.kind {
        Kind::Wifi => format!("{}{}", table(&data["advice"], &[("title", "Notice"), ("text", "What it means")]), table(&data["networks"], &[("name", "Name"), ("signal", "Signal %"), ("channel", "Channel"), ("security", "Protection"), ("address", "Address")])),
        Kind::Bluetooth => table(&data["devices"], &[("name", "Name"), ("kind", "Type"), ("signal", "Signal dBm"), ("paired", "Paired"), ("address", "Address")]),
        Kind::Network => table(&data["steps"], &[("name", "Step"), ("state", "Result"), ("detail", "Measured"), ("advice", "What to do")]),
        Kind::Inventory => format!("{}<h3>Devices</h3>{}", findings(data), table(&data["devices"], &[("address", "Address"), ("mac", "Hardware address"), ("services", "Services")])),
        Kind::Website => format!("<p>Certificate from {}, valid until {}. Check: {}. {}, {}.</p>{}", text(&data["certificate"]["issuer"]), text(&data["certificate"]["until"]), text(&data["certificate"]["check"]), text(&data["certificate"]["version"]), text(&data["certificate"]["cipher"]), findings(data)),
    };
    format!("<section><h2>{}{}</h2><p class=\"small\">{} on {}. Checksum {}: {}</p>{body}</section>", title(record.kind), if record.target.is_empty() { String::new() } else { format!(": {}", safe(&record.target)) }, date(record.at), safe(&record.host),
        if record.is_intact() { "matches" } else { "<strong>doesn't match, the result was changed</strong>" }, record.sha256)
}

pub fn html(assessment: Option<&Assessment>, records: &[Record], now: u64) -> String {
    let name = assessment.map_or_else(|| records.first().map_or("Report".into(), |r| title(r.kind).to_string()), |a| a.name.clone());
    let count = |risk: &str| records.iter().flat_map(|r| r.data["findings"].as_array().into_iter().flatten()).filter(|f| f["risk"] == risk).count();
    let scope = assessment.map(|a| format!("<section><h2>Scope</h2><table><tbody>{}</tbody></table></section>", [
        ("Owner", safe(&a.owner)), ("Authorization", safe(&a.authorization)), ("Approved targets", safe(&a.targets.join(", "))), ("Allowed checks", safe(&a.methods.join(", "))),
        ("Time", format!("{} to {}", date(a.starts), date(a.ends))), ("Limit", format!("{} connections per second", a.rate)), ("Emergency contact", safe(&a.contact)), ("Stop conditions", safe(&a.stop_conditions)),
    ].iter().map(|(key, value)| format!("<tr><th>{key}</th><td>{value}</td></tr>")).collect::<String>())).unwrap_or_default();
    let summary = if assessment.is_some() || count("high") + count("medium") + count("low") + count("info") > 0 { format!("<p>Findings: {} high, {} medium, {} low, {} for information.</p>", count("high"), count("medium"), count("low"), count("info")) } else { String::new() };
    format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>{0}</title><style>body{{font:15px/1.5 system-ui,sans-serif;max-width:60rem;margin:2rem auto;padding:0 1rem;color:#16181d}}h1{{margin-bottom:0}}h2{{margin-top:2.5rem}}table{{border-collapse:collapse;width:100%;font-size:14px}}th,td{{text-align:left;vertical-align:top;padding:6px 10px 6px 0;border-bottom:1px solid #d5d8de;overflow-wrap:anywhere}}article{{border:1px solid #c4c8d0;border-radius:8px;padding:2px 16px;margin:12px 0;break-inside:avoid}}article b{{text-transform:capitalize;padding:1px 8px;border-radius:4px;background:#e6e8ec;margin-right:6px}}.high b{{background:#a3201b;color:#fff}}.medium b{{background:#6e4600;color:#fff}}.small{{font-size:12px;color:#4e545f;overflow-wrap:anywhere}}</style></head><body><h1>{0}</h1><p class=\"small\">Made with Multitool {1}, {2}</p>{summary}{scope}{3}</body></html>", safe(&name), crate::VERSION, date(now), records.iter().map(section).collect::<String>())
}

/// Puts the report where the user finds it, and returns that place.
pub fn save(store: &Store, assessment: Option<&Assessment>, records: &[Record]) -> Result<String, String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME isn't set")?);
    let folder = home.join("Multitool reports");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let name = assessment.map_or_else(|| records.first().map_or("Report", |r| title(r.kind)).to_string(), |a| a.name.clone());
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '-' }).take(60).collect();
    let path = folder.join(format!("{} {}.html", clean.trim(), date(crate::store::now()).replace(':', ".")));
    std::fs::write(&path, html(assessment, records, crate::store::now())).map_err(|e| e.to_string())?;
    store.log("made a report");
    Ok(path.display().to_string())
}

/// For a file that can be sent to someone who helps. Names and addresses are left out.
pub fn self_check() -> std::io::Result<()> {
    let system = hardware::system();
    println!("Multitool {} self-check\n\n{}\n{}, kernel {}, {}\n{}, {} cores, {:.1} GB memory\n{}", crate::VERSION, system.model, system.os, system.kernel, system.architecture, system.cpu, system.cores, system.memory as f64 / 1e9, system.disk);
    println!("\nWhat it can do");
    for ability in hardware::abilities() {
        println!("  {:8} {}: {}", ability.state, ability.name, ability.detail);
    }
    println!("\nDevices");
    for device in hardware::devices().iter().filter(|device| device.kind != "Internal") {
        println!("  {:?} {} {} [{}] {} driver {}", device.state, device.bus, device.kind, device.id, device.name, if device.driver.is_empty() { "none" } else { &device.driver });
    }
    println!("\nInterfaces");
    for port in net::interfaces() {
        println!("  {} {} driver {} up {} speed {:?} addresses {}", port.kind, port.name, port.driver, port.up, port.speed, port.addresses.len());
    }
    println!("\nSensors\n  {:?}", hardware::health().temperatures);
    println!("\nBluetooth\n  {}", { let mut adapter = bluetooth::adapter(); adapter["name"] = Value::Null; adapter });
    println!("\nPrograms");
    for program in ["nmcli", "bluetoothctl", "ping", "ip", "iw", "openssl", "firefox", "vlc", "ffmpeg", "mpv", "adb", "python3"] {
        println!("  {program}: {}", if run::has(program) { "yes" } else { "no" });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01 00:00 UTC");
        assert_eq!(date(1_798_317_000), "2026-12-26 20:30 UTC");
        assert_eq!(date(951_782_400), "2000-02-29 00:00 UTC");
    }
    #[test]
    fn a_name_from_a_network_cannot_become_part_of_the_page() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        store.keep(Kind::Wifi, "<b>", None, &json!({ "networks": [{ "name": "<script>alert(1)</script>", "signal": 5 }], "advice": [] })).unwrap();
        store.keep(Kind::Inventory, "10.0.0.1", None, &json!({ "devices": [], "findings": [{ "risk": "high", "title": "T", "why": "W", "fix": "F", "evidence": "\"><img>" }] })).unwrap();
        let page = html(Some(&crate::assess::tests::sample()), &store.records(), 0);
        assert!(!page.contains("<script>") && !page.contains("<img>") && page.contains("&lt;script&gt;") && page.contains("1 high") && page.contains("Emergency contact"));
    }
}
