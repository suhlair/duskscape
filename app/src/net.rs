// Asking the hub (http://127.0.0.1:4777) for something, from the native windows. Each request runs on its own short
// thread and the answer comes back to the window thread as Msg::Net(to, what, body), so a window never waits.
// POSTs carry the hub's own Origin: the hub refuses POSTs from anywhere else.
use std::io::{Read, Write};

// The hub's port. DUSKSCAPE_HUB_PORT names another one: a "--hub-only" hub on a copy of the data, for the snapshot checks.
pub fn port() -> u16 { static PORT: std::sync::OnceLock<u16> = std::sync::OnceLock::new(); *PORT.get_or_init(|| std::env::var("DUSKSCAPE_HUB_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(4777)) }

pub fn fetch(path: &str, post: bool) -> Option<Vec<u8>> { send(path, post, "") }
pub fn send(path: &str, post: bool, body: &str) -> Option<Vec<u8>> {
    // (the walk through C: for "View storage" can take a minute or more the first time; a tweak waits on Windows' admin prompt and app removals one by one: 20s said "Couldn't confirm" for changes that were made; adding a game makes its icon first, and so does bringing the old desktop over; Windows may ask about a file too big for the Recycle Bin)
    let secs = if path.starts_with("/setup") || path == "/desktop/import" || path.starts_with("/scanitem/") { 600 } else if path.starts_with("/storage") || path.starts_with("/backup") || path.starts_with("/bin/empty") || path.starts_with("/temp/clear") || path.starts_with("/game/add") || path.starts_with("/preset/") || path == "/desktop" { 150 } else if path.starts_with("/scan/") || path.starts_with("/tweaks/") { 3600 } else { 20 };
    request(if post { "POST" } else { "GET" }, path, "", body.as_bytes(), secs)
}

// A POST while duskscape. is closing: 2 seconds at most (Windows gives a program about 5 when it shuts down)
pub fn send_last(path: &str, body: &str) { let _ = request("POST", path, "", body.as_bytes(), 2); }

// A POST with bytes in it, and their type (the wallpaper picture)
pub fn send_bin(path: &str, ctype: &str, body: &[u8]) -> Option<Vec<u8>> { request("POST", path, ctype, body, 30) }

// One request: connect, write, read to the end; the body of a 200 answer, else None. An empty ctype sends no Content-Type.
fn request(method: &str, path: &str, ctype: &str, body: &[u8], secs: u64) -> Option<Vec<u8>> {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port())).ok()?;
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(secs))); let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(secs)));
    let ct = if ctype.is_empty() { String::new() } else { format!("Content-Type: {ctype}\r\n") };
    let head = format!("{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{0}\r\nOrigin: http://127.0.0.1:{0}\r\n{ct}Content-Length: {1}\r\nConnection: close\r\n\r\n", port(), body.len());
    s.write_all(head.as_bytes()).ok()?; s.write_all(body).ok()?;
    let mut all = Vec::new();
    s.read_to_end(&mut all).ok()?;
    let at = all.windows(4).position(|w| w == b"\r\n\r\n")?;
    if !all.starts_with(b"HTTP/1.1 200") && !all.starts_with(b"HTTP/1.0 200") { return None; }
    Some(all[at + 4..].to_vec())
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
