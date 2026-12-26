//! Looks at a website the way a browser does: one page, its certificate and its headers.
//! Uses the system's own openssl, so its certificates and rules apply.

use crate::assess::{Assessment, Target, parse_target};
use crate::jobs::Job;
use crate::run;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(12);

#[derive(Debug, Default)]
pub struct Page {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}
impl Page {
    pub fn parse(text: &str) -> Option<Self> {
        let head = text[text.find("HTTP/1.")?..].split("\r\n\r\n").next()?;
        let mut lines = head.lines();
        let status = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;
        Some(Self { status, headers: lines.filter_map(|line| line.split_once(':')).map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string())).collect() })
    }
    fn get(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(other, _)| other == name).map(|(_, value)| value.as_str())
    }
}

fn request(host: &str) -> String {
    format!("GET / HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Multitool/{} (authorized check)\r\nAccept: text/html\r\nConnection: close\r\n\r\n", crate::VERSION)
}
fn plain(host: &str) -> Option<Page> {
    let address = (host, 80).to_socket_addrs().ok()?.next()?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(6)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(6))).ok()?;
    stream.write_all(request(host).as_bytes()).ok()?;
    let mut bytes = Vec::new();
    let _ = stream.take(64 * 1024).read_to_end(&mut bytes);
    Page::parse(&String::from_utf8_lossy(&bytes))
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    Some(text[from..].split(end).next()?.trim())
}

struct Findings(Vec<Value>);
impl Findings {
    fn add(&mut self, risk: &str, title: &str, why: &str, fix: &str, evidence: String) {
        self.0.push(json!({ "risk": risk, "title": title, "why": why, "fix": fix, "evidence": evidence }));
    }
}

pub fn judge_headers(page: &Page) -> Vec<Value> {
    let mut found = Findings(Vec::new());
    let missing = |name: &str| format!("The answer has no {name} header");
    let age = page.get("strict-transport-security").and_then(|text| text.to_ascii_lowercase().split(';').find_map(|part| part.trim().strip_prefix("max-age=")?.trim_matches('"').parse::<u64>().ok()));
    match age {
        None => found.add("medium", "Browsers aren't told to always use HTTPS", "On an open network, someone could keep a visitor on the unencrypted version.", "Send Strict-Transport-Security: max-age=31536000 once every part of the site works with HTTPS.", missing("Strict-Transport-Security")),
        Some(age) if age < 15_552_000 => found.add("low", "The HTTPS rule lasts too short", "After it ends, a visitor is unprotected again.", "Raise max-age to at least 15552000, which is 180 days.", format!("max-age={age}")),
        Some(_) => {}
    }
    let policy = page.get("content-security-policy");
    match policy {
        None => found.add("medium", "No Content Security Policy", "If someone manages to insert a script into a page, nothing stops it from running.", "Add a Content-Security-Policy. Start with Content-Security-Policy-Report-Only to see what it would block.", missing("Content-Security-Policy")),
        Some(text) if text.contains("'unsafe-inline'") && !text.contains("'nonce-") && !text.contains("'sha256-") => found.add("low", "The Content Security Policy allows inline scripts or styles", "'unsafe-inline' removes much of the protection.", "Use nonces or hashes instead.", text.chars().take(300).collect()),
        Some(_) => {}
    }
    if page.get("x-frame-options").is_none() && !policy.is_some_and(|text| text.contains("frame-ancestors")) {
        found.add("low", "Other sites can show this one inside theirs", "A visitor could be tricked into clicking something hidden.", "Send X-Frame-Options: DENY, or frame-ancestors in the Content Security Policy.", missing("X-Frame-Options"));
    }
    if !page.get("x-content-type-options").is_some_and(|text| text.eq_ignore_ascii_case("nosniff")) {
        found.add("low", "Browsers may guess file types", "An uploaded file could be run as a script.", "Send X-Content-Type-Options: nosniff.", missing("X-Content-Type-Options"));
    }
    if page.get("referrer-policy").is_none() {
        found.add("info", "No referrer policy", "Addresses of your pages may be passed on to other sites. Modern browsers already limit this.", "Send Referrer-Policy: strict-origin-when-cross-origin.", missing("Referrer-Policy"));
    }
    for (_, cookie) in page.headers.iter().filter(|(name, _)| name == "set-cookie") {
        let lower = cookie.to_ascii_lowercase();
        let has = |word: &str| lower.split(';').skip(1).any(|part| part.trim().split('=').next() == Some(word));
        let lacks: Vec<&str> = [("secure", "Secure"), ("httponly", "HttpOnly"), ("samesite", "SameSite")].iter().filter(|(word, _)| !has(word)).map(|(_, name)| *name).collect();
        if !lacks.is_empty() {
            // The value could be someone's session, so only the name is kept.
            let name = cookie.split('=').next().unwrap_or_default();
            found.add(if lacks.contains(&"Secure") { "medium" } else { "low" }, &format!("The cookie “{name}” isn't fully protected"), "Cookies can be read by scripts, sent unencrypted or sent along by other sites.", "Add the missing attributes, unless a script of the site needs to read the cookie.", format!("Missing: {}", lacks.join(", ")));
        }
    }
    for name in ["server", "x-powered-by", "x-aspnet-version"] {
        if let Some(value) = page.get(name).filter(|value| value.contains(|c: char| c.is_ascii_digit())) {
            found.add("info", "The software version is shown", "It helps others look for known weaknesses. Updates matter far more.", "Hide the version in the server's settings, and keep it updated.", format!("{name}: {value}"));
        }
    }
    found.0
}

pub fn check(job: &Job, _assessment: &Assessment, target: &str) -> Result<Value, String> {
    let Target::Host(host) = parse_target(target)? else {
        return Err("Enter the website's name for this check, such as example.com.".into());
    };
    if !run::has("openssl") {
        return Err("openssl isn't installed, which this check uses.".into());
    }
    let mut found = Findings(Vec::new());
    job.progress(5, "Finding its address");
    let addresses: Vec<String> = (host.as_str(), 443).to_socket_addrs().map_err(|_| format!("“{host}” wasn't found. Check the name and the internet connection."))?.map(|a| a.ip().to_string()).collect();

    job.check()?;
    job.progress(20, "Opening it without encryption");
    let http = plain(&host);
    let redirect = http.as_ref().and_then(|page| page.get("location")).map(String::from);
    if let Some(page) = &http
        && !((300..400).contains(&page.status) && redirect.as_deref().is_some_and(|to| to.starts_with("https://")))
    {
        found.add("high", "The unencrypted version doesn't lead to HTTPS", "Visitors who type only the name can be read and changed on the way.", "Redirect every http:// address to https:// with status 301.", format!("http://{host}/ answered with status {}", page.status));
    }

    job.check()?;
    job.progress(40, "Checking the certificate");
    let place = format!("{host}:443");
    // The name goes in as its own argument, and only letters, digits, dots and dashes got this far.
    let connect = ["s_client", "-connect", &place, "-servername", &host, "-verify_hostname", &host, "-ign_eof"];
    let out = run::run("openssl", &connect, request(&host).as_bytes(), LIMIT, Some(&job.stop))?;
    let Some(certificate) = between(&out.text, "-----BEGIN CERTIFICATE-----", "-----END CERTIFICATE-----") else {
        found.add("high", "HTTPS doesn't work", "Everything sent to the site can be read on the way.", "Set up a certificate. Let's Encrypt gives them out for free.", out.errors.lines().rfind(|line| !line.trim().is_empty()).unwrap_or("No certificate was sent").chars().take(200).collect());
        return Ok(json!({ "host": host, "addresses": addresses, "redirect": redirect, "findings": found.0 }));
    };
    let verified = between(&out.text, "Verify return code: ", "\n").unwrap_or("unknown").to_string();
    let version = between(&out.text, "New, ", ",").unwrap_or("unknown").to_string();
    let cipher = between(&out.text, "Cipher is ", "\n").unwrap_or("unknown").to_string();
    let pem = format!("-----BEGIN CERTIFICATE-----\n{certificate}\n-----END CERTIFICATE-----\n");
    let detail = |arguments: &[&str]| run::run("openssl", &[&["x509", "-noout"], arguments].concat(), pem.as_bytes(), LIMIT, None).ok();
    let facts = detail(&["-subject", "-issuer", "-startdate", "-enddate"]).map(|out| out.text).unwrap_or_default();
    let fact = |name: &str| facts.lines().find_map(|line| line.strip_prefix(name)).unwrap_or_default().to_string();
    let expires = |seconds: &str| detail(&["-checkend", seconds]).is_some_and(|out| !out.ok);
    if !verified.starts_with('0') {
        found.add("high", "Browsers don't trust the certificate", "Visitors see a warning, or can't be sure they reached the real site.", "Install a valid certificate for exactly this name, with its full chain. If this computer's clock is wrong, set it and check again.", verified.clone());
    } else if expires("1814400") {
        found.add("medium", "The certificate ends within three weeks", "When it ends, visitors see a warning.", "Renew it, and check that automatic renewal works.", format!("Valid until {}", fact("notAfter=")));
    }

    job.check()?;
    job.progress(65, "Trying outdated encryption");
    let mut old = Vec::new();
    for (option, name) in [("-tls1", "TLS 1.0"), ("-tls1_1", "TLS 1.1")] {
        // Lubuntu itself refuses these, unless asked with this level.
        let out = run::run("openssl", &["s_client", "-connect", &place, "-servername", &host, option, "-cipher", "ALL:@SECLEVEL=0"], b"", LIMIT, Some(&job.stop))?;
        if out.text.contains("BEGIN CERTIFICATE") && between(&out.text, "Cipher is ", "\n").is_some_and(|cipher| cipher != "(NONE)") {
            old.push(name);
        }
    }
    if !old.is_empty() {
        found.add("medium", "Outdated encryption is still accepted", "TLS 1.0 and 1.1 have known weaknesses. No current browser needs them.", "Allow only TLS 1.2 and 1.3 in the server's settings.", format!("Accepted: {}", old.join(", ")));
    }

    job.check()?;
    job.progress(90, "Reading the headers");
    let page = Page::parse(&out.text);
    match &page {
        Some(page) if page.status < 400 => found.0.extend(judge_headers(page)),
        Some(page) => found.add("info", "The page itself answered with an error", "The headers of other pages may differ, so they weren't judged.", "Check a page that works.", format!("Status {}", page.status)),
        None => found.add("info", "The page couldn't be read", "The certificate was checked, but not the headers.", "Try again later.", String::new()),
    }
    let rank = |finding: &Value| ["high", "medium", "low", "info"].iter().position(|risk| finding["risk"] == *risk);
    found.0.sort_by_key(rank);
    Ok(json!({
        "host": host, "addresses": addresses, "redirect": redirect, "status": page.map(|page| page.status),
        "certificate": { "subject": fact("subject="), "issuer": fact("issuer="), "from": fact("notBefore="), "until": fact("notAfter="), "check": verified, "version": version, "cipher": cipher },
        "findings": found.0,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(text: &str) -> Vec<String> {
        judge_headers(&Page::parse(text).unwrap()).iter().map(|f| format!("{}: {}", f["risk"].as_str().unwrap(), f["title"].as_str().unwrap())).collect()
    }
    #[test]
    fn a_careful_site_has_no_findings() {
        let good = "noise\nHTTP/1.1 200 OK\r\nStrict-Transport-Security: max-age=31536000; includeSubDomains\r\nContent-Security-Policy: default-src 'self'; frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: same-origin\r\nServer: nginx\r\nSet-Cookie: a=b; Secure; HttpOnly; SameSite=Lax\r\n\r\nbody";
        assert_eq!(titles(good), Vec::<String>::new());
    }
    #[test]
    fn a_careless_one_has_and_cookies_stay_private() {
        let page = Page::parse("HTTP/1.1 200 OK\r\nServer: Apache/2.4.1\r\nSet-Cookie: session=TOPSECRET; Path=/\r\n\r\n").unwrap();
        let found = judge_headers(&page);
        assert_eq!(found.len(), 7, "{found:#?}");
        assert!(!serde_json::to_string(&found).unwrap().contains("TOPSECRET"));
    }
    #[test]
    fn reads_what_openssl_prints() {
        let text = "Verify return code: 0 (ok)\nNew, TLSv1.3, Cipher is TLS_AES_256_GCM_SHA384\n";
        assert_eq!((between(text, "New, ", ","), between(text, "Cipher is ", "\n")), (Some("TLSv1.3"), Some("TLS_AES_256_GCM_SHA384")));
    }
}
