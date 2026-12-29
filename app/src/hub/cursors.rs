// ---- Settings > General > Mouse cursor: Windows' own cursor setting (HKCU\Control Panel\Cursors, this user only) pointed at
// other files: cursors\ (the PACKS that come with duskscape.) or data\cursors (copied from a folder you chose). What was there before
// is kept in data\cursors.json until it is put back; removing duskscape. puts it back too (ninstall.rs). ----
use super::util::{join, names, read_max, reg_number, reg_text, write_safe};
use crate::json::J;

const KEY: &str = "Control Panel\\Cursors";
pub const PACKS: [(&str, &str); 4] = [("blade", "Cyberpunk"), ("minimal", "Minimal dark"), ("pixel", "Pixel art"), ("glass", "Glass")]; // (their folders in cursors\, and what Settings calls them)
// Windows' name for each, our file, and what packs call it (letters and digits only). In the order an install.inf lists them
const ROLES: [(&str, &str, &[&str]); 17] = [
    ("Arrow", "arrow.cur", &["arrow", "normal", "normalselect", "pointer", "default", "cursor"]), ("Help", "help.cur", &["help", "helpselect"]),
    ("AppStarting", "working.ani", &["appstarting", "working", "work", "workinginbackground"]), ("Wait", "busy.ani", &["wait", "busy", "loading"]),
    ("Crosshair", "cross.cur", &["cross", "crosshair", "precision", "precisionselect"]), ("IBeam", "text.cur", &["ibeam", "text", "textselect", "beam"]),
    ("NWPen", "pen.cur", &["nwpen", "pen", "handwriting"]), ("No", "no.cur", &["no", "unavailable", "unavailiable", "notallowed"]),
    ("SizeNS", "size-ns.cur", &["sizens", "vert", "vertical", "verticalresize", "ns"]), ("SizeWE", "size-we.cur", &["sizewe", "horz", "horizontal", "horizontalresize", "ew", "we"]),
    ("SizeNWSE", "size-nwse.cur", &["sizenwse", "dgn1", "diagonal1", "diagonalresize1", "nwse"]), ("SizeNESW", "size-nesw.cur", &["sizenesw", "dgn2", "diagonal2", "diagonalresize2", "nesw"]),
    ("SizeAll", "move.cur", &["sizeall", "move"]), ("UpArrow", "up.cur", &["uparrow", "up", "alternate", "alternateselect"]),
    ("Hand", "link.cur", &["hand", "link", "linkselect"]), ("Pin", "pin.cur", &["pin", "location", "locationselect"]), ("Person", "person.cur", &["person", "personselect"])];

#[link(name = "advapi32", kind = "raw-dylib")] extern "system" {
    fn RegSetKeyValueW(root: isize, key: *const u16, name: *const u16, kind: u32, data: *const u8, bytes: u32) -> i32;
    fn RegDeleteKeyValueW(root: isize, key: *const u16, name: *const u16) -> i32;
}
#[link(name = "user32")] extern "system" { fn SystemParametersInfoW(action: u32, n: u32, out: *mut i32, flags: u32) -> i32; }
const ME: isize = 0x8000_0001u32 as i32 as isize;
fn put(key: &str, name: &str, v: &str) -> bool { let t = crate::wide(v); unsafe { RegSetKeyValueW(ME, crate::wide(key).as_ptr(), crate::wide(name).as_ptr(), 1, t.as_ptr() as _, (t.len() * 2) as u32) == 0 } }
fn put_number(key: &str, name: &str, n: u32) -> bool { unsafe { RegSetKeyValueW(ME, crate::wide(key).as_ptr(), crate::wide(name).as_ptr(), 4, &n as *const u32 as _, 4) == 0 } }
fn back(key: &str, name: &str, v: &J) -> bool { if v.is_str() { put(key, name, v.str()) } else { matches!(unsafe { RegDeleteKeyValueW(ME, crate::wide(key).as_ptr(), crate::wide(name).as_ptr()) }, 0 | 2) } } // (2: not there, as it was)
fn reload(key: &str) { if key == KEY { unsafe { SystemParametersInfoW(0x57, 0, std::ptr::null_mut(), 0); } } } // SPI_SETCURSORS: Windows reads them again at once

fn note(root: &str) -> String { join(&[root, "data", "cursors.json"]) }
fn kept(root: &str) -> Option<J> { J::strict(&String::from_utf8_lossy(&read_max(&note(root), 1 << 20)?)).filter(|j| j.is_obj()) }
// the same, but one that is there and can't be read just now (a virus scan) is an error: taken for "none", the way back would be lost
fn noted(root: &str) -> Result<J, String> { if read_max(&note(root), 1 << 20).is_none() && super::util::exists(&note(root)) { return Err("the note about your old one can't be read right now, try again".into()); } Ok(kept(root).unwrap_or(J::Null)) }
// one of the two folders' files? (`at`: where duskscape. was when they were put on, if its folder has moved since)
fn ours(v: &str, root: &str, at: &str) -> bool { let v = v.to_lowercase(); [root, at].iter().filter(|r| !r.is_empty()).any(|r| PACKS.iter().map(|p| vec!["cursors", p.0, ""]).chain([vec!["data", "cursors", ""]]).any(|d| v.starts_with(&(r.trim_end_matches('\\').to_string() + "\\" + &d.join("\\")).to_lowercase()))) }

static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); // one change at a time (each request has its own thread)
pub fn now(root: &str) -> String { now_in(KEY, root) }
pub fn off(root: &str) -> Result<(), String> { let _one = ONE.lock(); off_in(KEY, root) }
pub fn pack(root: &str, id: &str) -> Result<(), String> {
    if !PACKS.iter().any(|p| p.0 == id) { return Err("there is no such pack".into()); }
    let _one = ONE.lock();
    let files: Vec<(usize, String)> = ROLES.iter().enumerate().map(|(i, r)| (i, join(&[root, "cursors", id, r.1]))).collect();
    if files.iter().any(|f| !super::util::exists(&f.1)) { return Err("its files are missing".into()); }
    on_in(KEY, root, id, &files)
}
pub fn own(root: &str, from: &str) -> Result<(), String> { let _one = ONE.lock(); own_in(KEY, root, from) }

fn now_in(key: &str, root: &str) -> String { kept(root).filter(|k| reg_text(key, "Arrow").is_some_and(|v| ours(&v, root, k.get("at").str()))).map_or(String::new(), |k| k.get("on").str().to_string()) }
fn on_in(key: &str, root: &str, id: &str, files: &[(usize, String)]) -> Result<(), String> {
    let was = noted(root)?; let at = was.get("at").str().to_string();
    let mine = reg_text(key, "Arrow").is_some_and(|v| ours(&v, root, &at));
    // what to go back to: what is there now, but never one of ours (the one from before it then)
    let mut old = J::Obj(vec![]);
    for (n, ..) in ROLES { old.put(n, match reg_text(key, n) { Some(v) if ours(&v, root, &at) => was.get("old").get(n).clone(), Some(v) => J::Str(v), None => J::Null }); }
    let (name, source) = if mine { (was.get("name").clone(), was.get("source").clone()) } else { (reg_text(key, "").map_or(J::Null, J::Str), J::Num(reg_number(key, "Scheme Source") as f64)) };
    let j = J::Obj(vec![("on".into(), J::s(id)), ("at".into(), J::s(root)), ("name".into(), name), ("source".into(), source), ("old".into(), old.clone())]);
    if !write_safe(&note(root), j.js()) { return Err("the one you have could not be noted down (is the disk full?)".into()); } // (first: no way back, no change)
    let mut ok = true;
    for (i, (n, ..)) in ROLES.iter().enumerate() { ok &= match files.iter().find(|f| f.0 == i) { Some(f) => put(key, n, &f.1), None => back(key, n, old.get(n)) }; } // (not in the pack: as before)
    ok &= put(key, "", "duskscape.") && put_number(key, "Scheme Source", 1);
    reload(key);
    if ok { Ok(()) } else { Err("Windows did not take it".into()) }
}
fn off_in(key: &str, root: &str) -> Result<(), String> {
    let k = noted(root)?; // (no note, as with data\ deleted: ours still go, to Windows' built-in ones)
    let at = k.get("at").str(); let ours = |n: &str| reg_text(key, n).is_some_and(|v| ours(&v, root, at));
    let mine = ours("Arrow"); let mut ok = true;
    for (n, ..) in ROLES { if ours(n) { ok &= back(key, n, k.get("old").get(n)); } } // (one changed in Windows since stays)
    if mine { ok &= back(key, "", k.get("name")) && put_number(key, "Scheme Source", k.get("source").num() as u32); }
    reload(key);
    if !ok { return Err("Windows did not take it".into()); } // (the note stays: try again)
    let _ = std::fs::remove_file(note(root)); Ok(())
}
fn is_cursor(b: &[u8]) -> bool { b.starts_with(&[0, 0, 2, 0]) && b.len() > 22 || b.starts_with(b"RIFF") && b.get(8..12) == Some(b"ACON") }
// a pack: its install.inf says which file is which, or else their names do
fn own_in(key: &str, root: &str, from: &str) -> Result<(), String> {
    let all = names(from).ok_or("that folder can't be read")?;
    let mut picked = all.iter().filter(|n| n.to_lowercase().ends_with(".inf")).find_map(|n| { let p = inf_files(&text(&read_max(&join(&[from, n]), 1 << 20)?)); (!p.is_empty()).then_some(p) }).unwrap_or_default();
    picked.retain(|(_, f)| all.iter().any(|n| n.eq_ignore_ascii_case(f)));
    if picked.is_empty() { for n in &all {
        let Some((stem, ext)) = n.rsplit_once('.') else { continue }; if !ext.eq_ignore_ascii_case("cur") && !ext.eq_ignore_ascii_case("ani") { continue; }
        let word: String = stem.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        if let Some(i) = ROLES.iter().position(|r| r.2.contains(&word.as_str())) { if !picked.iter().any(|p| p.0 == i) { picked.push((i, n.clone())); } }
    } }
    let files: Vec<(usize, Vec<u8>)> = picked.iter().filter_map(|(i, n)| Some((*i, read_max(&join(&[from, n]), 16 << 20).filter(|b| is_cursor(b))?))).collect();
    if !files.iter().any(|f| f.0 == 0) { return Err("no cursors found there. Pick the folder with the .cur and .ani files".into()); }
    let dir = join(&[root, "data", "cursors"]); let _ = std::fs::create_dir_all(&dir);
    let mut put = vec![];
    for (i, b) in files { let p = join(&[&dir, &format!("{}.{}", ROLES[i].0, if b.starts_with(b"RIFF") { "ani" } else { "cur" })]); if !write_safe(&p, b) { return Err("they could not be copied (is the disk full?)".into()); } put.push((i, p)); }
    on_in(key, root, "own", &put)?;
    for n in names(&dir).unwrap_or_default() { let p = join(&[&dir, &n]); if !put.iter().any(|f| f.1 == p) { let _ = std::fs::remove_file(p); } } // (the pack before this one's)
    Ok(())
}
fn text(b: &[u8]) -> String { if b.starts_with(&[0xFF, 0xFE]) { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(b).trim_start_matches('\u{feff}').to_string() } }
// the line of an install.inf that lists the files, in Windows' order: HKCU,"Control Panel\Cursors\Schemes","Name",,"%10%\%DIR%\%pointer%,%10%\...", with the %names% from its [Strings]
fn inf_files(t: &str) -> Vec<(usize, String)> {
    let word = |w: &str| t.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case(w)).map(|(_, v)| v.split(';').next().unwrap_or("").trim().trim_matches('"').to_string());
    let Some(list) = t.lines().find(|l| l.to_lowercase().contains("cursors\\schemes") && l.contains(",,")).and_then(|l| l.split_once(",,")).map(|l| l.1.trim().trim_matches('"')) else { return vec![] };
    list.split(',').take(ROLES.len()).enumerate().filter_map(|(i, p)| {
        let f = p.trim().trim_matches('"').rsplit('\\').next()?.to_string();
        let f = match f.strip_prefix('%').and_then(|f| f.strip_suffix('%')) { Some(w) => word(w)?, None => f };
        (!f.is_empty() && !f.contains(['\\', '/', ':'])).then_some((i, f))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    // (a key and a folder of its own: the PC's cursors are not touched)
    #[test]
    fn cursors_go_on_and_come_back() {
        let root = std::env::temp_dir().join(format!("duskscape-cursors-{}", std::process::id())); let _ = std::fs::remove_dir_all(&root);
        let r = root.to_string_lossy().into_owned(); let key = format!("Software\\duskscape-cursors-{}", std::process::id());
        let pack = root.join("pack"); std::fs::create_dir_all(&pack).unwrap(); std::fs::create_dir_all(root.join("data")).unwrap();
        put(&key, "", "Windows Default"); put(&key, "Arrow", "C:\\w\\aero_arrow.cur"); put(&key, "Hand", "C:\\w\\aero_link.cur"); put_number(&key, "Scheme Source", 2);
        let all = || ROLES.iter().map(|x| reg_text(&key, x.0)).chain([reg_text(&key, ""), Some(reg_number(&key, "Scheme Source").to_string())]).collect::<Vec<_>>(); let before = all();
        let cur = [&[0u8, 0, 2, 0][..], &[1; 40]].concat(); let f = |n: &str, b: &[u8]| std::fs::write(pack.join(n), b).unwrap();
        let from = pack.to_string_lossy().into_owned();
        assert!(own_in(&key, &r, &from).is_err() && all() == before && now_in(&key, &r).is_empty()); // an empty folder changes nothing
        f("Normal Select.cur", b"not a cursor"); assert!(own_in(&key, &r, &from).is_err() && all() == before);
        f("Normal Select.cur", &cur); f("Busy.ani", b"RIFF\0\0\0\0ACONrest"); f("readme.txt", b"x");
        own_in(&key, &r, &from).unwrap(); assert_eq!(now_in(&key, &r), "own");
        assert!(reg_text(&key, "Arrow").unwrap().ends_with("data\\cursors\\Arrow.cur") && reg_text(&key, "Wait").unwrap().ends_with("Wait.ani")); assert_eq!(reg_text(&key, "Hand").unwrap(), "C:\\w\\aero_link.cur");
        // the one that comes with duskscape. over it: still knows the way back to Windows' own
        on_in(&key, &r, "blade", &[(0, join(&[&r, "cursors", "blade", "arrow.cur"])), (14, join(&[&r, "cursors", "blade", "link.cur"]))]).unwrap(); assert_eq!(now_in(&key, &r), "blade"); assert_eq!(reg_text(&key, "Wait"), None);
        off_in(&key, &r).unwrap(); assert_eq!(all(), before); assert!(now_in(&key, &r).is_empty() && off_in(&key, &r).is_ok());
        // changed in Windows meanwhile: that stays
        own_in(&key, &r, &from).unwrap(); put(&key, "Arrow", "C:\\mine.cur"); assert!(now_in(&key, &r).is_empty()); off_in(&key, &r).unwrap(); assert_eq!(reg_text(&key, "Arrow").unwrap(), "C:\\mine.cur"); assert_eq!(reg_text(&key, "Wait"), None);
        // the note is gone (data\ deleted): Off still takes ours away
        put(&key, "Hand", "C:\\w\\aero_link.cur"); own_in(&key, &r, &from).unwrap(); std::fs::remove_file(note(&r)).unwrap(); off_in(&key, &r).unwrap(); assert_eq!((reg_text(&key, "Arrow"), reg_text(&key, "Hand").as_deref()), (None, Some("C:\\w\\aero_link.cur")));
        crate::ninstall::reg_gone(&key); let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn an_install_inf_says_which_file_is_which() {
        let t = "[Scheme.Reg]\r\nHKCU,\"Control Panel\\Cursors\\Schemes\",\"%SCHEME_NAME%\",,\"%10%\\%CUR_DIR%\\%pointer%,%10%\\%CUR_DIR%\\%help%,%10%\\%CUR_DIR%\\work 1.ani\"\r\n[Strings]\r\nCUR_DIR = \"Cursors\\Neon\"\r\npointer = \"Neon A.cur\"\r\nhelp\t\t= \"Neon B.cur\"\r\n";
        assert_eq!(inf_files(t), vec![(0, "Neon A.cur".to_string()), (1, "Neon B.cur".into()), (2, "work 1.ani".into())]); assert!(inf_files("nothing").is_empty());
    }
    #[test]
    fn every_pack_file_is_there() { for p in PACKS { for r in ROLES { assert!(is_cursor(&std::fs::read(format!("{}/../cursors/{}/{}", env!("CARGO_MANIFEST_DIR"), p.0, r.1)).unwrap()), "{} {}", p.0, r.1); } } }
}
