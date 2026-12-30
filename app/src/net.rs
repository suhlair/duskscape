// Asking the hub (http://127.0.0.1:4777) for something, from the native windows. Each request runs on its own short
// thread and the answer comes back to the window thread as Msg::Net(to, what, body), so a window never waits.
// POSTs carry the hub's own Origin: the hub refuses POSTs from anywhere else.
use std::io::{BufRead, BufReader, Read, Seek, Write};

// The hub's port. DUSKSCAPE_HUB_PORT names another one: a "--hub-only" hub on a copy of the data, for the snapshot checks.
pub fn port() -> u16 { static PORT: std::sync::OnceLock<u16> = std::sync::OnceLock::new(); *PORT.get_or_init(|| std::env::var("DUSKSCAPE_HUB_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(4777)) }

pub fn fetch(path: &str, post: bool) -> Option<Vec<u8>> { send(path, post, "") }
pub fn send(path: &str, post: bool, body: &str) -> Option<Vec<u8>> { request(if post { "POST" } else { "GET" }, path, "", body.as_bytes(), patience(path)) }
fn patience(path: &str) -> u64 {
    // (the walk through C: for "View storage" can take a minute or more the first time; a tweak waits on Windows' admin prompt and app removals one by one: 20s said "Couldn't confirm" for changes that were made; adding a game makes its icon first, and so does bringing the old desktop over; Windows may ask about a file too big for the Recycle Bin)
    if path.starts_with("/setup") || path == "/desktop/import" || path.starts_with("/scanitem/") { 600 } else if path.starts_with("/storage") || path.starts_with("/backup") || path.starts_with("/bin/empty") || path.starts_with("/temp/clear") || path.starts_with("/game/add") || path.starts_with("/preset/") || path == "/desktop" { 150 } else if path.starts_with("/scan/") || path.starts_with("/tweaks/") { 3600 } else { 20 }
}

// A POST while duskscape. is closing: 2 seconds at most (Windows gives a program about 5 when it shuts down)
pub fn send_last(path: &str, body: &str) { let _ = request("POST", path, "", body.as_bytes(), 2); }

// A POST with bytes in it, and their type (the wallpaper picture)
pub fn send_bin(path: &str, ctype: &str, body: &[u8]) -> Option<Vec<u8>> { request("POST", path, ctype, body, 30) }
// ...and one with a whole file in it, sent as it is read: a theme or a backup is up to 96 MB, never held here
// (read through once to nowhere first: one still in OneDrive or on a slow drive comes in then, and not while the hub waits for it)
pub fn send_file(path: &str, ctype: &str, mut file: std::fs::File) -> Option<Vec<u8>> { let n = std::io::copy(&mut file, &mut std::io::sink()).ok()?; file.rewind().ok()?; whole(ask_for("POST", path, ctype, &mut file, n, patience(path).max(30))?) }
// An answer written to a file as it comes, for the same reason; false if it did not all come (an older file then stays as it was)
pub fn save(path: &str, post: bool, body: &[u8], to: &str) -> bool {
    let Some((mut from, n)) = ask_for(if post { "POST" } else { "GET" }, path, "", &mut &body[..], body.len() as u64, patience(path)) else { return false };
    crate::hub::util::write_safe_by(to, true, |f| std::io::copy(&mut from.by_ref().take(n), f).is_ok_and(|m| m == n))
}

// One request: connect, write, read to the end; the body of a 200 answer, else None. An empty ctype sends no Content-Type.
fn request(method: &str, path: &str, ctype: &str, body: &[u8], secs: u64) -> Option<Vec<u8>> { whole(ask_for(method, path, ctype, &mut &body[..], body.len() as u64, secs)?) }
// (room for exactly what comes: a buffer that grew as it read, and a copy without the head, took three times a picture's size)
fn whole((from, n): (BufReader<std::net::TcpStream>, u64)) -> Option<Vec<u8>> { let mut b = Vec::new(); b.try_reserve_exact(n as usize).ok()?; from.take(n).read_to_end(&mut b).ok()?; (b.len() as u64 == n).then_some(b) }
// The question sent and the answer's head read: the connection with the body still to come, and how long that is
fn ask_for(method: &str, path: &str, ctype: &str, body: &mut dyn Read, len: u64, secs: u64) -> Option<(BufReader<std::net::TcpStream>, u64)> {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port())).ok()?;
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(secs))); let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(secs)));
    let ct = if ctype.is_empty() { String::new() } else { format!("Content-Type: {ctype}\r\n") };
    let head = format!("{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{0}\r\nOrigin: http://127.0.0.1:{0}\r\n{ct}Content-Length: {len}\r\nConnection: close\r\n\r\n", port());
    s.write_all(head.as_bytes()).ok()?; std::io::copy(body, &mut s).ok().filter(|n| *n == len)?;
    let (mut from, mut line, mut n) = (BufReader::new(s), String::new(), None);
    from.read_line(&mut line).ok()?;
    if !line.starts_with("HTTP/1.1 200") && !line.starts_with("HTTP/1.0 200") { return None; }
    loop { line.clear(); if from.read_line(&mut line).ok()? == 0 { return None; } if line == "\r\n" { break; } if let Some((_, v)) = line.split_once(':').filter(|l| l.0.eq_ignore_ascii_case("content-length")) { n = v.trim().parse().ok(); } }
    Some((from, n?))
}

// to: which window wants it (its monitor number), what: a short name the window understands.
pub fn ask(proxy: &tao::event_loop::EventLoopProxy<crate::Msg>, to: usize, what: &str, path: String, post: bool, wait_ms: u64) {
    let (proxy, what) = (proxy.clone(), what.to_string());
    std::thread::spawn(move || {
        if wait_ms > 0 { std::thread::sleep(std::time::Duration::from_millis(wait_ms)); }
        let body = fetch(&path, post);
        let _ = proxy.send_event(crate::Msg::Net(to, what, body.unwrap_or_default()));
    });
}

// For a part of an address: everything but letters, digits and -_.~ written as %XX (UTF-8), as encodeURIComponent does.
pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
