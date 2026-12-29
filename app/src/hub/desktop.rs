// ---- "Bring my old desktop to Home": what is on the Windows desktop becomes tiles. Nothing real is moved, copied or deleted.
use super::util::*;
use super::{games, search, st, system, Hub};
use crate::json::J;
use std::os::windows::fs::MetadataExt;

// one thing on the desktop, as the kind of tile it becomes
#[derive(Debug, PartialEq)]
pub enum Thing { App { name: String, app_id: String }, Game { name: String, run: String }, File { name: String, path: String } }

// apps: the Start menu's (name, AppID); url: what a .url file points to, or ""
fn thing_of(path: &str, is_folder: bool, url: &str, apps: &[(String, String)]) -> Thing {
    let mut name = basename(path);
    let ext = [".lnk", ".url", ".exe"].into_iter().find(|e| !is_folder && ends_ci(name, e));
    if let Some(e) = ext { name = &name[..name.len() - e.len()]; }
    if !is_folder { name = name.strip_suffix(" - Shortcut").unwrap_or(name); }
    if matches!(ext, Some(".lnk" | ".exe")) {
        let low = name.to_lowercase();
        if let Some(a) = apps.iter().find(|a| a.0.to_lowercase() == low) { return Thing::App { name: a.0.clone(), app_id: a.1.clone() }; }
    }
    if ext == Some(".url") {
        if games::steam_link(url).is_some() { return Thing::Game { name: name.into(), run: url.into() }; }
        // another launcher's link (com.epicgames.launcher://...): the .url file itself is what opens it
        if url.split_once("://").is_some_and(|(s, _)| !["http", "https", "file"].iter().any(|w| s.eq_ignore_ascii_case(w))) { return Thing::Game { name: name.into(), run: path.into() }; }
    }
    Thing::File { name: name.into(), path: path.into() }
}

// yours and the shared desktop: (path, thing), folders first, then by name
fn things() -> Vec<(String, Thing)> {
    system::wait_for_apps(90);   // (else every app would pass for a plain file)
    let apps = st().start_apps.clone();
    let public = std::env::var("PUBLIC").map(|p| join(&[&p, "Desktop"])).unwrap_or_default();
    let mut all: Vec<((bool, String), String, Thing)> = vec![];
    for dir in [system::my_folder("Desktop"), public] {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let low = e.file_name().to_string_lossy().to_lowercase();
            let Ok(m) = e.metadata() else { continue };
            if m.file_attributes() & (0x2 | 0x4) != 0 || low == "duskscape..lnk" || low == "perch..lnk" { continue; }   // (hidden or system, or duskscape.'s own)
            let path = e.path().to_string_lossy().into_owned();
            let is_folder = m.file_attributes() & 0x10 != 0;   // (a linked folder too)
            let url = if ends_ci(&path, ".url") { read_max(&path, 64 << 10).and_then(|b| { let t = String::from_utf8_lossy(&b); let found = t.lines().find_map(|l| l.strip_prefix("URL=").map(|u| u.trim().to_string())); found }).unwrap_or_default() } else { String::new() };
            let thing = thing_of(&path, is_folder, &url, &apps);
            let name = match &thing { Thing::App { name, .. } | Thing::Game { name, .. } | Thing::File { name, .. } => name.to_lowercase() };
            all.push(((!is_folder, name), path, thing));
        }
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all.into_iter().take(300).map(|a| (a.1, a.2)).collect()
}

// how many of each there are to bring: {"apps":n,"games":n,"files":n}
pub fn count() -> J {
    let all = things();
    let n = |is: fn(&Thing) -> bool| J::Num(all.iter().filter(|t| is(&t.1)).count() as f64);
    obj(vec![("apps", n(|t| matches!(t, Thing::App { .. }))), ("games", n(|t| matches!(t, Thing::Game { .. }))), ("files", n(|t| matches!(t, Thing::File { .. })))])
}

// the icon first (made with the hub let go), then the tile; asked again under the lock, in case another request added it meanwhile
fn add(list: &str, icon_of: &str, item: J, there: impl Fn(&Hub) -> bool) -> bool {
    if there(&st()) { return false; }
    search::icon_for(icon_of, item.get("id").str());
    let mut h = st();
    if there(&h) { return false; }
    let mut l = h.settings.get(list).arr().to_vec(); l.push(item); h.settings.put(list, J::Arr(l));
    true
}

// every desktop thing not on Home yet becomes a tile; how many were added. What is there already is left as it is (hidden stays hidden)
pub fn import() -> usize {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let tile = |id: &str, name: String, key: &str, value: String| obj(vec![("id", J::s(id)), ("name", J::Str(name)), (key, J::Str(value))]);
    let mut added: Vec<J> = vec![];
    for (path, thing) in things() {
        let (list, id, new) = match thing {
            Thing::App { name, app_id } => {
                let (id, low) = (format!("p-{}", md5_10(app_id.as_bytes())), name.to_lowercase());
                let new = add("pinned", &format!("shell:AppsFolder\\{app_id}"), tile(&id, name, "appId", app_id),
                    |h| h.settings.get("pinned").arr().iter().any(|p| p.get("id").str() == id) || h.cfg.get("apps").arr().iter().any(|a| a.get("name").str().to_lowercase() == low));
                ("pinned", id, new)
            }
            Thing::Game { name, run } => {
                let (id, name) = match games::steam_link(&run) {
                    Some(appid) => (format!("g-steam-{appid}"), games::steam_games().into_iter().find(|g| g.appid == appid).map_or(name, |g| g.name)),
                    None => (format!("g-{}", md5_10(run.to_lowercase().as_bytes())), name),
                };
                let low = run.to_lowercase();
                let new = add("games", &path, tile(&id, js_slice(&name, 60), "run", run),
                    |h| h.cfg.get("games").arr().iter().chain(h.settings.get("games").arr()).any(|g| g.get("id").str() == id || g.get("run").str().to_lowercase() == low));
                ("games", id, new)
            }
            Thing::File { name, path } => {
                let id = format!("f-{}", md5_10(path.to_lowercase().as_bytes()));
                let new = add("files", &path, tile(&id, js_slice(&name, 80), "run", path.clone()), |h| h.settings.get("files").arr().iter().any(|f| f.get("id").str() == id));
                ("files", id, new)
            }
        };
        if new { added.push(J::Str(format!("{list}/{id}"))); }
    }
    // (kept for Undo, with what an earlier time added that is still there)
    if !added.is_empty() { let mut all: Vec<J> = to_undo(&st().settings).into_iter().map(|(l, id)| J::Str(format!("{l}/{id}"))).collect(); all.extend(added.iter().cloned()); write_safe(&super::data(UNDO), J::Arr(all).js()); }
    added.len()
}
const UNDO: &str = "desktop-undo.json";
// what import() added that is still in these settings: (list, id)
pub fn to_undo(s: &J) -> Vec<(String, String)> {
    if !super::rooted() { return vec![]; }
    let kept = read_max(&super::data(UNDO), 1 << 20).and_then(|b| J::strict(&String::from_utf8_lossy(&b))).unwrap_or(J::Null);
    still_there(&kept, s)
}
fn still_there(kept: &J, s: &J) -> Vec<(String, String)> {
    kept.arr().iter().filter_map(|x| x.str().split_once('/')).filter(|(l, id)| ["pinned", "games", "files"].contains(l) && s.get(l).arr().iter().any(|t| t.get("id").str() == *id)).map(|(l, id)| (l.to_string(), id.to_string())).collect()
}
// taken off by hand: if you add it again yourself, it is yours and Undo leaves it
pub fn not_brought(list: &str, id: &str) {
    if !std::path::Path::new(&super::data(UNDO)).is_file() { return; }
    let all = to_undo(&st().settings).into_iter().filter(|(l, i)| (l.as_str(), i.as_str()) != (list, id)).map(|(l, i)| J::Str(format!("{l}/{i}"))).collect();
    write_safe(&super::data(UNDO), J::Arr(all).js());
}
// Undo: only what import() added goes, whatever you added or had yourself stays; how many
pub fn undo() -> usize {
    let all = to_undo(&st().settings);
    for (list, id) in &all { super::routes::take_out(list, id); }
    let _ = std::fs::remove_file(super::data(UNDO));
    all.len()
}
// one file or folder picked by hand (Settings > Home > Files); one that is there already is only shown again
pub fn add_file(path: &str) -> bool {
    if !on_drive(path) || !exists(path) { return false; }
    let Thing::File { name, path } = thing_of(path, is_dir(path), "", &[]) else { return false };
    let (id, name) = (format!("f-{}", md5_10(path.to_lowercase().as_bytes())), if name.is_empty() { path.clone() } else { name });
    let tile = obj(vec![("id", J::s(&id)), ("name", J::Str(js_slice(&name, 80))), ("run", J::s(&path))]);
    if !add("files", &path, tile, |h| h.settings.get("files").arr().iter().any(|f| f.get("id").str() == id)) { let mut h = st(); let l = super::settings::list_of(h.settings.get("hidden"), |x| x.str() != id); h.settings.put("hidden", l); }
    not_brought("files", &id); // (asked for by you now: Undo leaves it)
    true
}

// the Start-menu shortcut called {name}.lnk, yours or everyone's: where "Open file location" goes for an app that is no file
pub fn start_menu_link(name: &str) -> Option<String> {
    fn look(dir: &str, file: &str, depth: u32) -> Option<String> {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let full = e.path().to_string_lossy().into_owned();
            if e.file_type().is_ok_and(|t| t.is_dir()) { if depth < 4 { if let Some(f) = look(&full, file, depth + 1) { return Some(f); } } }
            else if e.file_name().to_string_lossy().to_lowercase() == file { return Some(full); }
        }
        None
    }
    let file = format!("{name}.lnk").to_lowercase();
    ["APPDATA", "ProgramData"].iter().filter_map(|v| std::env::var(v).ok()).find_map(|base| look(&join(&[&base, "Microsoft\\Windows\\Start Menu\\Programs"]), &file, 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_takes_only_what_was_brought_over() {
        let s = J::parse(r#"{"pinned":[{"id":"p-mine"},{"id":"p-new"}],"games":[{"id":"g-mine"}],"files":[{"id":"f-new"}]}"#);
        let kept = J::parse(r#"["pinned/p-new","games/g-gone","files/f-new","styles/x","nothing"]"#);
        assert_eq!(still_there(&kept, &s), [("pinned", "p-new"), ("files", "f-new")].map(|(a, b)| (a.to_string(), b.to_string())));
        assert!(still_there(&J::Null, &s).is_empty());
    }
    #[test]
    fn what_each_desktop_thing_becomes() {
        let apps = [("Spotify".to_string(), "Spotify!App".to_string())];
        let of = |p: &str, folder: bool, url: &str| thing_of(p, folder, url, &apps);
        let file = |name: &str, p: &str| Thing::File { name: name.into(), path: p.into() };
        let game = |name: &str, run: &str| Thing::Game { name: name.into(), run: run.into() };
        let app = Thing::App { name: "Spotify".into(), app_id: "Spotify!App".into() };
        for p in ["C:\\d\\spotify.lnk", "C:\\d\\Spotify - Shortcut.LNK", "C:\\d\\SPOTIFY.exe"] { assert_eq!(of(p, false, ""), app, "{p}"); }
        assert_eq!(of("C:\\d\\Spotify", true, ""), file("Spotify", "C:\\d\\Spotify"));   // a folder is never an app
        assert_eq!(of("C:\\d\\Stuff.exe", true, ""), file("Stuff.exe", "C:\\d\\Stuff.exe"));   // and keeps its full name
        assert_eq!(of("C:\\d\\spotify.txt", false, ""), file("spotify.txt", "C:\\d\\spotify.txt"));
        assert_eq!(of("C:\\d\\Tool - Shortcut.lnk", false, ""), file("Tool", "C:\\d\\Tool - Shortcut.lnk"));
        assert_eq!(of("C:\\d\\CS2.url", false, "steam://rungameid/730"), game("CS2", "steam://rungameid/730"));
        assert_eq!(of("C:\\d\\Fort.url", false, "com.epicgames.launcher://apps/x"), game("Fort", "C:\\d\\Fort.url"));
        for url in ["", "http://a.b", "HTTPS://a.b", "file://c/x"] { assert_eq!(of("C:\\d\\Site.url", false, url), file("Site", "C:\\d\\Site.url"), "{url}"); }
    }
}
