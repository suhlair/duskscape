// Small tools the hub's pieces share: the checks that were regular expressions in hub\*.js (each written out by hand, with
// the expression it stands for beside it), MD5 and base64 (as Node's own), running PowerShell and other programs hidden, opening
// things, and the clock.
use crate::json::J;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

// ---- text checks ----
pub fn word(c: char) -> bool { c.is_ascii_alphanumeric() || c == '_' }                      // \w
pub fn is_id(s: &str) -> bool { !s.is_empty() && s.chars().all(|c| word(c) || c == '-') }   // /^[\w-]+$/
pub fn obj(fields: Vec<(&str, J)>) -> J { J::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) }
pub fn one_of(v: &J, ok: &[&str]) -> bool { v.is_str() && ok.contains(&v.str()) }
pub fn is_id80(s: &str) -> bool { is_id(s) && s.len() <= 80 }                               // /^[\w-]{1,80}$/
pub fn digits(s: &str) -> bool { !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) }   // /^\d+$/
pub fn is_color(v: &J) -> bool { let s = v.str(); v.is_str() && s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit()) } // /^#[0-9a-f]{6}$/i
pub fn prog_name(s: &str) -> bool { (1..=60).contains(&s.chars().count()) && s.chars().all(|c| !c.is_control() && !"\\/:*?\"<>|".contains(c)) } // a program's file name: whatever Windows allows in one (only ever compared with what is running, never run)
pub fn ends_ci(s: &str, end: &str) -> bool { s.len() >= end.len() && s.is_char_boundary(s.len() - end.len()) && s[s.len() - end.len()..].eq_ignore_ascii_case(end) }
pub fn starts_ci(s: &str, start: &str) -> bool { s.len() >= start.len() && s.is_char_boundary(start.len()) && s[..start.len()].eq_ignore_ascii_case(start) }
pub fn has_ctrl(s: &str) -> bool { s.chars().any(|c| (c as u32) < 0x20) }                   // /[\u0000-\u001f]/
// JavaScript counts a string in UTF-16 units: its length, and its first n (s.slice(0, n))
pub fn js_len(s: &str) -> usize { s.encode_utf16().count() }
pub fn js_slice(s: &str, n: usize) -> String { let mut used = 0; s.chars().take_while(|c| { used += c.len_utf16(); used <= n }).collect() }
pub fn js_trim(s: &str) -> &str { s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}') }
pub fn js_round(v: f64) -> f64 { (v + 0.5).floor() }                                        // Math.round (halves go up)
// a Chinese or Japanese letter that stands as a word of its own in lyrics (written without spaces); not the small kana, which belong to the letter before them
pub fn alone(c: char) -> bool {
    let k = if ('\u{30a1}'..='\u{30f6}').contains(&c) { c as u32 - 0x60 } else { c as u32 }; // (katakana: the same places as hiragana)
    match k { 0x3041 | 0x3043 | 0x3045 | 0x3047 | 0x3049 | 0x3063 | 0x3083 | 0x3085 | 0x3087 | 0x308e | 0x3095 | 0x3096 => false,
        0x3042..=0x3094 | 0x30f7..=0x30fa | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0xff66 | 0xff71..=0xff9d | 0x20000..=0x3ffff => true, _ => false }
}
// "+text" used as a place in a list: Some(n) for a whole number 0 or over ("" counts as 0, as in JavaScript)
pub fn js_index(s: &str) -> Option<usize> {
    let t = js_trim(s);
    if t.is_empty() { return Some(0); }
    if !t.bytes().all(|c| c.is_ascii_digit() || b".eE+-".contains(&c)) { return None; }
    t.parse::<f64>().ok().filter(|n| *n >= 0.0 && n.fract() == 0.0 && *n < 1e15).map(|n| n as usize)
}
// /^(shell:|ms-settings:|[\w.+-]+:\/\/)/ : a launcher link, not a file
pub fn is_link(r: &str) -> bool {
    if r.starts_with("shell:") || r.starts_with("ms-settings:") { return true; }
    let n = r.chars().take_while(|c| word(*c) || ".+-".contains(*c)).count(); // (all one byte each)
    n > 0 && r[n..].starts_with("://")
}
// a path on a drive ("C:\..."): a network path (\\server\...) is refused, as opening it would send this PC's login to that server
pub fn on_drive(p: &str) -> bool { let b = p.as_bytes(); b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/') }
// %NAME% -> that environment variable ('' if there is none): s.replace(/%(\w+)%/g, ...)
pub fn expand(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(a) = rest.find('%') {
        let after = &rest[a + 1..];
        let n = after.chars().take_while(|c| word(*c)).count();
        if n > 0 && after[n..].starts_with('%') { out.push_str(&rest[..a]); out.push_str(&std::env::var(&after[..n]).unwrap_or_default()); rest = &after[n + 1..]; }
        else { out.push_str(&rest[..a + 1]); rest = after; }
    }
    out + rest
}
// decodeURIComponent: %XX back into letters (UTF-8); None where JavaScript would refuse it
pub fn decode(s: &str) -> Option<String> {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while i < b.len() {
        if b[i] == b'%' { out.push(u8::from_str_radix(std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?, 16).ok()?); i += 3; } else { out.push(b[i]); i += 1; }
    }
    String::from_utf8(out).ok()
}

// ---- paths, as text (what Node's path.join / basename / dirname gave: the windows see these) ----
pub fn join(parts: &[&str]) -> String {
    let mut out = String::new();
    for p in parts.iter().filter(|p| !p.is_empty()) {
        let p = p.replace('/', "\\");
        if out.is_empty() { out = p; } else { out = format!("{}\\{}", out.trim_end_matches('\\'), p.trim_start_matches('\\')); }
    }
    if out.len() > 3 { out.truncate(out.trim_end_matches('\\').len().max(3)); }
    out
}
pub fn basename(p: &str) -> &str { let p = p.trim_end_matches(['\\', '/']); p.rsplit(['\\', '/']).next().unwrap_or(p) }
pub fn dirname(p: &str) -> &str { let t = p.trim_end_matches(['\\', '/']); match t.rfind(['\\', '/']) { Some(i) if i > 2 => &t[..i], Some(i) => &t[..i + 1], None => "." } }
pub fn exists(p: &str) -> bool { !p.is_empty() && std::fs::metadata(p).is_ok() }
pub fn is_dir(p: &str) -> bool { std::fs::metadata(p).is_ok_and(|m| m.is_dir()) }
// a text file someone may have edited by hand: without Notepad's mark in front (BOM), and a letter that is not UTF-8 becomes "\u{fffd}" instead of losing the whole file
pub fn read_text(p: &str) -> Option<String> { let t = String::from_utf8_lossy(&std::fs::read(p).ok()?).into_owned(); Some(t.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(t)) }
// a file of yours: "" when there is none, None when it is there but can't be read right now (a virus scan or a sync program has it): never shown, or backed up, as empty
pub fn read_mine(p: &str) -> Option<String> { match std::fs::metadata(p) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()), _ => read_text(p) } }
// a file someone picked, read only if it is no bigger than `most` bytes (the size is asked first: a 10 GB file picked by mistake is never loaded)
pub fn read_max(p: &str, most: u64) -> Option<Vec<u8>> { std::fs::metadata(p).ok().filter(|m| m.len() <= most)?; std::fs::read(p).ok() }
// ...only opened, to be passed on as it is read; and just its first bytes, which say what kind of file it is
pub fn open_max(p: &str, most: u64) -> Option<std::fs::File> { std::fs::File::open(p).ok().filter(|f| f.metadata().is_ok_and(|m| m.is_file() && m.len() <= most)) }
pub fn top(p: &str) -> Vec<u8> { let mut b = vec![]; if let Ok(f) = std::fs::File::open(p) { let _ = f.take(64).read_to_end(&mut b); } b }
pub fn is_file(p: &str) -> bool { std::fs::metadata(p).is_ok_and(|m| m.is_file()) }
// Writes beside the file and renames over it, so a crash mid-write never leaves half a file; false if it did not work
pub fn write_safe(path: &str, bytes: impl AsRef<[u8]>) -> bool { write_safe_with(path, bytes, true) }
// the same without sync_all, for small frequent saves made while the hub lock is held (a power cut may lose the last save, never half a file)
pub fn write_safe_fast(path: &str, bytes: impl AsRef<[u8]>) -> bool { write_safe_with(path, bytes, false) }
// A save that also refreshes the "good copy" beside it, at most once a minute per file (and that one all the way to the disk: a power cut must never empty both): after a crash the fallback is a minute old, not a whole session old
pub fn write_kept(path: &str, good: &str, bytes: impl AsRef<[u8]>) -> bool {
    static AT: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
    let ok = write_safe_fast(path, &bytes);
    if ok {
        let mut at = AT.lock().unwrap_or_else(|e| e.into_inner());
        match at.iter_mut().find(|a| a.0 == path) {
            Some(a) if a.1.elapsed().as_secs() < 60 => {}
            Some(a) => { a.1 = std::time::Instant::now(); write_safe(good, &bytes); }
            None => { at.push((path.to_string(), std::time::Instant::now())); write_safe(good, &bytes); }
        }
    }
    ok
}
// at start: the good copy made the same as the file just read, all the way to the disk too, and only when they differ
pub fn keep_good(path: &str, good: &str) { if let Ok(b) = std::fs::read(path) { if std::fs::read(good).ok().as_ref() != Some(&b) { write_safe(good, &b); } } }
fn write_safe_with(path: &str, bytes: impl AsRef<[u8]>, sync: bool) -> bool { write_safe_by(path, sync, |f| f.write_all(bytes.as_ref()).is_ok()) }
// ...by something that writes it a piece at a time (false: it could not, and the file stays as it was)
pub fn write_safe_by(path: &str, sync: bool, write: impl FnOnce(&mut std::fs::File) -> bool) -> bool {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);   // a name of its own, so two saves at once can't share a temp file
    let tmp = format!("{path}.tmp{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let wrote = std::fs::File::create(&tmp).is_ok_and(|mut f| write(&mut f) && (!sync || f.sync_all().is_ok()));
    // a virus scanner or indexer may hold the file for a moment: one more try, with a "read-only" mark (a copy from a backup drive has one) taken off first
    let ok = wrote && (std::fs::rename(&tmp, path).is_ok() || {
        if let Ok(m) = std::fs::metadata(path) { let mut p = m.permissions(); if p.readonly() { p.set_readonly(false); let _ = std::fs::set_permissions(path, p); } }
        std::thread::sleep(std::time::Duration::from_millis(50)); std::fs::rename(&tmp, path).is_ok()
    });
    if !ok { let _ = std::fs::remove_file(&tmp); }
    ok
}
// the names in a folder, in the order Windows gives them (as Node's readdir)
pub fn names(dir: &str) -> Option<Vec<String>> { Some(std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()) }

// ---- MD5 (names for icons and pictures: the first 10 letters, as the old hub made them) and base64 ----
pub fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 16] = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
    let mut h = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    let k: [u32; 64] = std::array::from_fn(|i| ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32);
    let (whole, rest) = data.split_at(data.len() / 64 * 64);   // (only the end is copied, to be filled up: a video is 30 MB)
    let mut end = rest.to_vec();
    end.push(0x80);
    while end.len() % 64 != 56 { end.push(0); }
    end.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    for chunk in whole.chunks(64).chain(end.chunks(64)) {
        let m: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]));
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 { 0 => ((b & c) | (!b & d), i), 1 => ((d & b) | (!d & c), (5 * i + 1) % 16), 2 => (b ^ c ^ d, (3 * i + 5) % 16), _ => (c ^ (b | !d), (7 * i) % 16) };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(f.rotate_left(S[i / 16 * 4 + i % 4])));
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d]) { *x = x.wrapping_add(y); }
    }
    let mut out = [0u8; 16];
    for (i, x) in h.iter().enumerate() { out[i * 4..i * 4 + 4].copy_from_slice(&x.to_le_bytes()); }
    out
}
pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
pub fn md5_10(data: &[u8]) -> String { hex(&md5(data))[..10].to_string() }
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn b64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() / 3 * 4 + 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { out.push(if i <= c.len() { B64[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    out
}
// as Node's Buffer.from(text, 'base64'): stops at "=", skips what is not base64, takes the "-_" spelling too
pub fn unb64(s: &str) -> Vec<u8> {
    let (mut out, mut n, mut bits) = (Vec::with_capacity(s.len() / 4 * 3), 0u32, 0);
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, b'=' => break, _ => continue };
        n = n << 6 | v as u32; bits += 6;
        if bits >= 8 { bits -= 8; out.push((n >> bits) as u8); }
    }
    out
}

// ---- the clock ----
pub fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }
#[link(name = "kernel32")]
extern "system" {
    fn FileTimeToSystemTime(ft: *const u64, st: *mut [u16; 8]) -> i32;
    fn SystemTimeToTzSpecificLocalTime(tz: *const u8, utc: *const [u16; 8], local: *mut [u16; 8]) -> i32;
}
// seconds since 1970 as [year, month 1-12, weekday, day, hour, minute, second, ms]: this PC's own time, or UTC
pub fn clock(secs: u64, local: bool) -> [u16; 8] {
    let (ft, mut utc, mut here) = (secs * 10_000_000 + 116_444_736_000_000_000, [0u16; 8], [0u16; 8]);
    unsafe { FileTimeToSystemTime(&ft, &mut utc); if !local || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here) == 0 { here = utc; } }
    here
}
// new Date().toISOString()
pub fn iso_now() -> String { let ms = now_ms(); let t = clock(ms / 1000, false); format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", t[0], t[1], t[3], t[4], t[5], t[6], ms % 1000) }

// ---- other programs ----
const NO_WINDOW: u32 = 0x0800_0000; // (Node's windowsHide)
const DETACHED: u32 = 0x0000_0008 | 0x0000_0200; // its own life, as Node's "detached"
// Runs a program hidden and waits for it: (it ended well, what it printed). Past `timeout_ms` (0 = none) it is ended.
pub fn run(prog: &str, args: &[&str], env: &[(&str, &str)], timeout_ms: u64) -> (bool, String) { run_opt(prog, args, env, timeout_ms).unwrap_or((false, String::new())) }
// as run, but None when the program could not be started at all
pub fn run_opt(prog: &str, args: &[&str], env: &[(&str, &str)], timeout_ms: u64) -> Option<(bool, String)> {
    let mut cmd = Command::new(prog);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW);
    for (k, v) in env { cmd.env(k, v); }
    let Ok(mut child) = cmd.spawn() else { return None };
    let mut pipe = child.stdout.take();
    let reader = std::thread::spawn(move || { let mut v = Vec::new(); if let Some(p) = pipe.as_mut() { let _ = p.read_to_end(&mut v); } v });
    let started = std::time::Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if timeout_ms > 0 && started.elapsed().as_millis() as u64 > timeout_ms => { let _ = child.kill(); let _ = child.wait(); return Some((false, String::new())); }   // (a program it started may hold the pipe open: don't wait for the reader)
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(12)),
            Err(_) => break false,
        }
    };
    Some((ok, String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned()))
}
// One text value of this Windows user's registry (HKEY_CURRENT_USER; name "": the key's own value), or None. Not through reg.exe: it answers in an old letter coding, so a folder with an accent came back wrong
#[link(name = "advapi32", kind = "raw-dylib")] extern "system" { pub fn RegGetValueW(root: isize, key: *const u16, name: *const u16, kinds: u32, kind: *mut u32, out: *mut u16, bytes: *mut u32) -> i32; }
// Windows 10? Only for what can't be tried first (a Settings page Windows 10 lacks opens Settings' front page and says nothing). Asked of ntdll: the older calls answer by the exe's manifest
#[link(name = "ntdll")] extern "system" { fn RtlGetVersion(v: *mut u32) -> i32; }
pub fn windows_10() -> bool { let mut v = [0u32; 69]; v[0] = 276; unsafe { RtlGetVersion(v.as_mut_ptr()) >= 0 && v[1] == 10 && v[3] < 22000 } }   // (OSVERSIONINFOW, 276 bytes: its size, major, minor, build)
// a number under HKEY_CURRENT_USER (0 if it isn't there)
pub fn reg_number(key: &str, name: &str) -> u32 {
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>(); let (key, name, mut n, mut bytes) = (w(key), w(name), [0u16; 2], 4u32);
    if unsafe { RegGetValueW(0x8000_0001u32 as i32 as isize, key.as_ptr(), name.as_ptr(), 0x10, std::ptr::null_mut(), n.as_mut_ptr(), &mut bytes) } == 0 { n[0] as u32 | (n[1] as u32) << 16 } else { 0 }   // (0x10: numbers only)
}
pub fn reg_text(key: &str, name: &str) -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name, mut buf, mut bytes) = (wide(key), wide(name), vec![0u16; 32768], 65536u32);
    let ok = unsafe { RegGetValueW(0x8000_0001u32 as i32 as isize, key.as_ptr(), name.as_ptr(), 2, std::ptr::null_mut(), buf.as_mut_ptr(), &mut bytes) } == 0;   // (2: text only)
    ok.then(|| String::from_utf16_lossy(&buf[..(bytes as usize / 2).saturating_sub(1)]))   // (without the 0 at its end)
}
// PowerShell, as hub\system.js started it
pub fn ps(args: &[&str], env: &[(&str, &str)], timeout_ms: u64) -> (bool, String) {
    let mut all = vec!["-NoProfile", "-ExecutionPolicy", "Bypass"]; all.extend_from_slice(args);
    run("powershell", &all, env, timeout_ms)
}
// Starts a program and lets it go (nothing of it is read or waited for)
pub fn spawn(prog: &str, args: &[&str]) {
    let _ = Command::new(prog).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED).spawn();
}
// (Explorer splits what it is given at commas: a path with one goes in quotes)
pub fn explorer(arg: &str) {
    let (first, path) = arg.strip_prefix("/select,").map_or(("", arg), |p| ("/select,", p));
    if !path.contains(',') || path.contains('"') { return spawn("explorer.exe", &[arg]); }
    let _ = Command::new("explorer.exe").raw_arg(format!("{first}{}", q(path))).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED).spawn();
}
// in quotes, with a trailing backslash doubled so it can't swallow the closing quote ("C:\Games\" -> "C:\Games\\")
pub(crate) fn q(s: &str) -> String { let n = s.len() - s.trim_end_matches('\\').len(); format!("\"{s}{}\"", "\\".repeat(n)) }
// "start" opens anything the way a double-click would: programs, shortcuts, folders.
// Links (and folders you added yourself) go straight to Explorer, because "&" means something else to cmd.
pub fn launch(run: &str, args: &[String], explorer_too: bool) {
    if explorer_too || is_link(run) { return explorer(run); }
    if !run.contains('"') && !args.iter().any(|a| a.contains('"')) {
        // quoted by hand: Rust leaves a path without spaces bare, and then "&" in "Tom&Jerry.exe" would split the command
        let mut c = Command::new("cmd"); c.args(["/c", "start", ""]).raw_arg(q(run));
        for a in args { c.raw_arg(q(a)); }
        let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED).spawn();
        return;
    }
    let mut all = vec!["/c", "start", "", run]; all.extend(args.iter().map(|a| a.as_str()));
    spawn("cmd", &all);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn write_safe_writes_overwrites_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!("duskscape-ws-{}-{}", std::process::id(), now_ms())); std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.txt").to_string_lossy().into_owned();
        assert!(write_safe(&p, "one")); assert_eq!(std::fs::read_to_string(&p).unwrap(), "one");
        assert!(write_safe(&p, "two!")); assert_eq!(std::fs::read_to_string(&p).unwrap(), "two!");
        let read_only = |p: &str| { let mut m = std::fs::metadata(p).unwrap().permissions(); m.set_readonly(true); std::fs::set_permissions(p, m).unwrap(); };
        read_only(&p); assert!(write_safe(&p, "three")); assert_eq!(std::fs::read_to_string(&p).unwrap(), "three");   // (a read-only file used to keep its old text)
        assert_eq!(names(&dir.to_string_lossy()).unwrap(), vec!["a.txt".to_string()]);   // (no .tmp left)
        let g = dir.join("good.txt").to_string_lossy().into_owned(); std::fs::write(&g, "old").unwrap(); read_only(&g);
        assert!(write_kept(&p, &g, "four")); assert_eq!(std::fs::read_to_string(&g).unwrap(), "four");   // (...and so did the good copy)
        assert!(write_safe(&p, "five")); keep_good(&p, &g); assert_eq!(std::fs::read_to_string(&g).unwrap(), "five");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn quoting_keeps_the_closing_quote() { assert_eq!(q("C:\\a\\"), "\"C:\\a\\\\\""); assert_eq!(q("x"), "\"x\""); }
    #[test]
    fn a_registry_text() { assert!(reg_text("Control Panel\\International", "LocaleName").is_some_and(|l| l.len() > 1 && !l.contains('\0'))); assert_eq!(reg_text("Control Panel\\International", "no such value"), None); }
    #[test]
    fn hashes_and_base64_as_node() {
        assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex(&md5(&[b'a'; 100])), "36a92cc94a9e0fa21f625f8bfb007adf");
        assert_eq!([b64(b""), b64(b"a"), b64(b"ab"), b64(b"abc"), b64(b"abcd")], ["", "YQ==", "YWI=", "YWJj", "YWJjZA=="]);
        assert_eq!(unb64("YWJjZA=="), b"abcd"); assert_eq!(unb64("YW Jj\nZA"), b"abcd"); assert_eq!(unb64("-_8="), [0xfb, 0xff]);
    }
    #[test]
    fn text_checks() {
        assert!(is_link("steam://rungameid/730") && is_link("shell:AppsFolder\\x") && is_link("ms-settings:display") && is_link("com.epicgames.launcher://apps/x"));
        assert!(!is_link("C:\\Games\\x.exe") && !is_link("://x") && !is_link("a b://x"));
        std::env::set_var("DUSKSCAPE_TEST_VAR", "V");
        assert_eq!(expand("%DUSKSCAPE_TEST_VAR%\\a%b%DUSKSCAPE_TEST_VAR%%"), "V\\aDUSKSCAPE_TEST_VAR%%"); assert_eq!(expand("a%%DUSKSCAPE_TEST_VAR%"), "a%V"); assert_eq!(expand("100%"), "100%"); assert_eq!(expand("%NO_SUCH_VAR_HERE%x"), "x");
        assert_eq!(decode("/a%20b%C3%A9"), Some("/a bé".into())); assert_eq!(decode("%"), None); assert_eq!(decode("%ff"), None);
        assert_eq!([js_index("3"), js_index(""), js_index("x"), js_index("1.5"), js_index("-1"), js_index("2.0")], [Some(3), Some(0), None, None, None, Some(2)]);
        assert_eq!(join(&["C:\\a\\", "b/c", "d.txt"]), "C:\\a\\b\\c\\d.txt"); assert_eq!(basename("C:\\a\\b.exe"), "b.exe"); assert_eq!(dirname("C:\\a\\b.exe"), "C:\\a"); assert_eq!(dirname("C:\\a"), "C:\\");
        assert!(on_drive("C:\\x") && !on_drive("\\\\pc\\share") && !on_drive("C:x") && !on_drive("x\\y"));
        assert_eq!(js_slice("a😀b", 2), "a"); assert_eq!(js_slice("abc", 2), "ab"); assert_eq!(js_round(-2.5), -2.0); assert_eq!(js_round(2.5), 3.0);
        let t = clock(1765670400, false); assert_eq!((t[0], t[1], t[3]), (2025, 12, 14));
    }
}
