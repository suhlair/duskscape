// ---- Every request duskscape.'s windows can make, in the old hub's order (hub\routes\*.js: the first line that fits answers).
// Rules worth keeping: nothing typed ever becomes a command (a window sends an id or a list position; what to run is
// looked up in the hub's own lists), anything that deletes or shuts down was asked twice by the window, and things are
// opened through reveal(), or they appear behind duskscape.
use super::util::*;
use super::*;

fn file(path: &str, ctype: &str) -> Resp { match std::fs::File::open(path) { Ok(f) => Resp { long: Long::File(f), ..send(200, ctype, "") }, Err(_) => send(404, "text/plain", "") } }
// a picture that will not change: the taskbar may keep it (so it doesn't flicker)
fn kept(path: &str, cache: &'static str) -> Resp { match std::fs::read(path) { Ok(b) => Resp { cache, ..send(200, "image/png", b) }, Err(_) => send(404, "text/plain", "") } }
// What a kept program icon is filed under: its path, size and date, so a program that was updated or changed gets its new icon
fn icon_key(path: &str) -> String {
    let (len, at) = std::fs::metadata(path).map_or((0, 0), |m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())));
    md5_10(format!("3|{}|{len}|{at}", path.to_lowercase()).as_bytes())   // (2, 3: made again once, without the grey box Windows puts round a small icon, icon-lib.ps1)
}
fn text_of(body: &[u8]) -> String { String::from_utf8_lossy(body).into_owned() }
// the theme file being looked at before it is used (its text, its screenshot, what /theme/check said of it; dropped, its file goes too): /theme/check, /theme/use
static PENDING: std::sync::Mutex<Option<Waiting>> = std::sync::Mutex::new(None);
pub const WAITING: &str = ".theme-waiting";
struct Waiting { file: String, shot: Vec<u8>, what: String }   // (its text is a file in data\, under a name made here: up to 64 MB of RAM for as long as the question was open)
impl Drop for Waiting { fn drop(&mut self) { let _ = std::fs::remove_file(&self.file); } }
fn pages(settings: &J) -> J {
    J::Arr([["home", "Home"], ["media", "Music"], ["games", "Games"], ["custom", "Settings"], ["tweaks", "Tweaks"], ["system", "System"]].iter().filter(|p| p[0] != "tweaks" || settings.get("extras").has_str("tweaks")).map(|p| settings::strs(p)).collect())
}
// "<a>/<b>/..." after `start`, when the address begins with it
fn after<'a>(url: &'a str, start: &str) -> Option<Vec<&'a str>> { url.strip_prefix(start).map(|r| r.split('/').collect()) }
// Written under another name and renamed when whole, so nobody is served half a picture; a second ask for the same icon waits for the first.
fn make_icon(of: &str, png: &str) {
    if !of.starts_with("shell:") && !exists(of) { return; }   // (a pinned program that is gone: asked for every 30 s, it kept the search helper running)
    static MAKING: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let first = { let mut m = MAKING.lock().unwrap_or_else(|e| e.into_inner()); if m.iter().any(|x| x == png) { false } else { m.push(png.to_string()); true } };
    if !first { for _ in 0..1150 { std::thread::sleep(Duration::from_millis(40)); if !MAKING.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|x| x == png) { break; } } return; }
    let tmp = format!("{}.tmp.png", png.trim_end_matches(".png"));
    // the search helper makes it, one program for them all; no answer at all (a slow PC, it had 20 seconds): one of its own
    let r = search::ask(&[("cmd", J::s("icon")), ("path", J::s(of)), ("out", J::s(&tmp)), ("size", J::Num(128.0)), ("preview", J::Bool(false))]);
    let ok = r.get("ok").truthy() || !r.get("error").truthy() && ps(&["-File", &script("make-icons.ps1"), "-One", of, "-Out", &tmp], &[], 45000).0;   // (a slow PC with one or two processors needs over 15 seconds for the first few at once: cut off, they all began again)
    if !ok || std::fs::rename(&tmp, png).is_err() { let _ = std::fs::remove_file(&tmp); }   // a failed or timed-out run may leave half a picture: never keep it
    MAKING.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x != png);
}
// the pictures `items` use, read from data\decor into a file being saved (at most 20, and `room` bytes in all); true: some were left out
fn embed_pics(items: &J, pics: &mut J, room: &mut usize) -> bool {
    let mut left = false;
    for f in items.arr().iter().filter(|d| d.get("t").str() == "pic").map(|d| d.get("file").str()) {
        if pics.has(f) || pics.obj().len() >= 20 { left |= !pics.has(f); continue; }
        match std::fs::read(join(&[&data("decor"), f])).ok().filter(|b| b.len() <= look::THEME_WALL_MAX && b.len() <= *room && look::decor_bytes_ok(f, b)) {
            Some(b) => { *room -= b.len(); pics.put(f, obj(vec![("type", J::s(look::ext_type(f))), ("data", J::file(&join(&[&data("decor"), f])))])); }
            None => left = true } }
    left
}
// a file's pictures saved in data\decor under names made from their bytes, as an upload is (its name for each, and the new one); then its items pointed at them
fn save_pics(pics: &[(String, Vec<u8>)]) -> Option<Vec<(String, String)>> {
    let dir = data("decor"); let _ = std::fs::create_dir_all(&dir);
    pics.iter().map(|(name, buf)| { let n = format!("{}.{}", md5_10(buf), name.rsplit('.').next().unwrap_or("png")); write_safe(&join(&[&dir, &n]), buf).then_some((name.clone(), n)) }).collect()
}
fn point_at(items: &J, renamed: &[(String, String)]) -> J {
    J::Arr(items.arr().iter().map(|i| match renamed.iter().find(|r| i.get("t").str() == "pic" && r.0 == i.get("file").str()) { Some(r) => i.clone().set("file", J::Str(r.1.clone())), None => i.clone() }).collect())
}
// the look kept from before the first theme ("Put my old look back"), if there is one
fn old_look() -> Option<J> { std::fs::read(data("theme-undo.json")).ok().and_then(|b| J::strict(&text_of(&b))) }
// Your presets: looks you saved under a name, kept until you delete them (data\presets: ID.json {name, look, brought: the pictures in it that came with a theme}, ID.img the background picture, ID.jpg how it looks)
fn preset_file(id: &str, ext: &str) -> String { join(&[&data("presets"), &format!("{id}.{ext}")]) }
fn presets() -> Vec<(String, J)> {   // (oldest first: an id is the time it was saved)
    let mut ids: Vec<String> = names(&data("presets")).unwrap_or_default().iter().filter_map(|f| f.strip_suffix(".json")).filter(|i| is_id80(i)).map(|i| i.to_string()).collect(); ids.sort();
    ids.into_iter().filter_map(|i| { let p = std::fs::read(preset_file(&i, "json")).ok().and_then(|b| J::strict(&text_of(&b)))?; p.get("look").is_obj().then_some((i, p)) }).collect()
}
// A preset's own copy of its background video or GIF (data\presets\ID.mp4...): yours in Downloads can be moved or deleted, and the look must still come back whole.
// On the same drive it is a second name for the same bytes (a hard link): no more disk used, there at once, and it stays when the first name goes.
fn preset_video(id: &str) -> Option<String> { names(&data("presets")).unwrap_or_default().into_iter().find(|f| f.strip_prefix(id).is_some_and(|e| e.starts_with('.') && settings::is_video(e))).map(|f| join(&[&data("presets"), &f])) }
fn keep_video(id: &str, v: &str) -> bool {
    let low = v.to_lowercase(); if v.is_empty() || preset_video(id).is_some() { return true; }
    if !settings::is_video(&low) || !exists(v) { return false; }
    let to = preset_file(id, low.rsplit('.').next().unwrap_or("mp4"));
    let part = format!("{to}.part"); // (another drive: a real copy, under its own name only once it is whole)
    std::fs::hard_link(v, &to).is_ok() || std::fs::copy(v, &part).is_ok() && std::fs::rename(&part, &to).is_ok() || { let _ = std::fs::remove_file(&part); false }
}
// the copies whose preset is gone; one still on screen, or in the look kept for "Put my old look back", or in another preset, waits
fn sweep_videos() {
    let all = presets(); let mut used: Vec<String> = all.iter().map(|p| p.1.get("look").get("wallVideo").str().to_string()).collect();
    { let h = st(); for k in ["wallVideo", "wallVideo2"] { used.push(h.settings.get(k).str().to_string()); } } if let Some(o) = old_look() { used.push(o.get("wallVideo").str().to_string()); }
    let files = names(&data("presets")).unwrap_or_default(); if files.iter().filter(|f| f.ends_with(".json")).count() != all.len() { return; }   // (one could not be read just now: it may need any of them)
    for f in &files { let p = join(&[&data("presets"), f]); if settings::is_video(f) && !used.contains(&p) && !all.iter().any(|a| f.starts_with(&format!("{}.", a.0))) { let _ = std::fs::remove_file(p); } }
}
fn preset_list() -> Resp { json(obj(vec![("presets", J::Arr(presets().iter().map(|(i, p)| obj(vec![("id", J::s(i)), ("name", p.get("name").clone())])).collect()))]).js()) }
// a kept look back on screen ("Put my old look back", a preset); false: its picture could not be put back, nothing changed
const OWN_LOOKS: [&str; 9] = ["visualizer", "vinyl", "nocover", "barsbare", "barsmid", "barsspin", "barsvinyl", "ringglow", "nowplaying"]; // switches a theme may not touch, but your own kept look has them as they were
fn put_look(l: &J, img: &str) -> bool {
    if exists(img) { if std::fs::copy(img, data("wallpaper.img")).is_err() { return false; } } else if l.get("wallpaper").truthy() { return false; }
    let mut h = st();
    for k in look::look_keys().filter(|k| l.has(k)) { let v = l.get(k); let v = if k == "beta" { let mut b = look::swap_looks(h.settings.get(k), v).arr().to_vec(); b.retain(|x| !OWN_LOOKS.contains(&x.str())); b.extend(v.arr().iter().filter(|x| OWN_LOOKS.contains(&x.str())).cloned()); J::Arr(b) } else { v.clone() }; h.settings.put(k, v); }   // (the sound bars and the record come back too: a theme's rings switched them off, `settle`)
    if !l.has("wallLive") { h.settings.put("wallLive", J::s("")); } // (kept before there were live wallpapers: it had none)
    h.settings.put("wallpaperV", J::Num(now_ms() as f64)); true
}
// Keeps the look as it is now. One already kept stays: trying several themes in a row must not lose the look from before them all.
fn keep_look() -> bool {
    if let Some(mut old) = old_look() {   // (kept by an older duskscape.: a setting it did not know is still yours, so it joins)
        let s = st().settings.clone(); let n = old.obj().len();
        for k in look::look_keys() { if !old.has(k) { old.put(k, if k == "wallLive" { J::s("") } else { s.get(k).clone() }); } }
        return old.obj().len() == n || write_safe(&data("theme-undo.json"), old.js());
    }
    let s = st().settings.clone(); let mut keep = J::Obj(vec![]);
    for k in look::look_keys() { keep.put(k, s.get(k).clone()); }
    let _ = std::fs::remove_file(data("theme-undo.img"));
    if s.get("wallpaper").truthy() && std::fs::copy(data("wallpaper.img"), data("theme-undo.img")).is_err() { return false; }   // (no copy of your picture: no theme, or it would be overwritten with nothing kept)
    write_safe(&data("theme-pics.json"), "[]") && write_safe(&data("theme-undo.json"), keep.js())
}
fn forget_look() {
    let _ = std::fs::remove_file(data("theme-undo.json")); if exists(&data("theme-undo.json")) { return; }   // (locked just now: the kept look stays whole, with its picture)
    for f in ["theme-undo.img", "theme-pics.json"] { let _ = std::fs::remove_file(data(f)); }
}
// The pictures on screen that are yours, to go with a new theme's things: not the ones an earlier theme brought (theme-pics.json: the
// files themes saved; none: kept by an older duskscape., then only the kept look's), nor one the new theme has itself. Each gets an id
// no other thing has (one the theme also uses made it vanish) and stands alone, not in a widget.
fn own_pics(theme: &J, screen: &J, kept: &J, brought: Option<&J>) -> Vec<J> {
    let has = |l: &J, f: &str| l.arr().iter().any(|d| d.get("file").str() == f);
    let mut ids: Vec<String> = theme.arr().iter().map(|d| d.get("id").str().to_string()).collect();
    screen.arr().iter().filter(|d| { let f = d.get("file").str(); d.get("t").str() == "pic" && !has(theme, f) && (has(kept, f) || brought.is_some_and(|b| !b.has_str(f))) }).map(|d| {
        let id = (1..).map(|n| format!("d{n}")).find(|i| !ids.contains(i)).unwrap_or_default(); ids.push(id.clone());
        J::Obj(d.obj().iter().filter(|f| f.0 != "g").cloned().collect()).set("id", J::Str(id))
    }).collect()
}
// the settings as they are, for a request that changed nothing (no save, so no window reloads)
fn unchanged() -> Resp { let h = st(); json(settings::whole(&h).js()) }
// music and sound: duskscape.'s own (media.rs)
fn media(cmd: &str) -> Option<String> { let r = crate::media::cmd(cmd); super::SONG_AT.store(0, std::sync::atomic::Ordering::Relaxed); r }   // (so the next /media read is fresh)

// Spotify's queue (extra 'queue'), read by spotify.rs: what = read | peek | restart | like | play <title>. A request stuck
// too long answers {state: 'error'}. title: the song a click asked for, for the click log.
fn spotify(what: &str, title: Option<&str>, ms: u64) -> J {
    let j = crate::spotify::ask(what.to_string(), Duration::from_millis(ms)).recv_timeout(Duration::from_millis(ms)).ok().and_then(|t| J::strict(&t)).unwrap_or_else(|| obj(vec![("state", J::s("error"))]));
    if let Some(want) = title.filter(|_| j.get("seen").truthy()) { spot_log(want, &j); }
    J::Obj(j.obj().iter().filter(|f| f.0 != "where" && f.0 != "seen").cloned().collect())
}
// A short record of each queue click (data\spotify-log.txt, the last 200), so a click that misses can be explained afterwards.
fn spot_log(want: &str, j: &J) {
    let (f, t) = (data("spotify-log.txt"), clock(now_ms() / 1000, true));
    let old = std::fs::read_to_string(&f).unwrap_or_default();
    let mut lines: Vec<&str> = old.split('\n').map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty()).collect();
    let line = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}  wanted [{want}]  found at {}  -> {}  | Spotify's next: {}", t[0], t[1], t[3], t[4], t[5], t[6], j.get("where").js(), j.get("state").str(), j.get("seen").arr().iter().map(|s| s.str()).collect::<Vec<_>>().join(" / "));
    lines = lines.split_off(lines.len().saturating_sub(199)); lines.push(&line);
    let _ = std::fs::write(&f, lines.join("\n") + "\n");
}
// Sound outputs or microphones as [{id,name,active}]; with an id, make that one the default first. A device id looks
// like {0.0.0.00000000}.{guid}: anything else from the page is refused (/^\{[\d.]+\}\.\{[\da-f-]+\}$/i).
fn audio(set: &str, capture: bool) -> String {
    let ok = set.strip_prefix('{').and_then(|r| r.strip_suffix('}')).and_then(|r| r.split_once("}.{")).is_some_and(|(a, b)| !a.is_empty() && a.bytes().all(|c| c.is_ascii_digit() || c == b'.') && !b.is_empty() && b.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-'));
    if !set.is_empty() && !ok { return "[]".into(); }
    let r = crate::jobs::devices(capture, Some(set).filter(|s| !s.is_empty()));
    if !set.is_empty() { crate::media::VOLS_STALE.store(true, std::sync::atomic::Ordering::Relaxed); super::SONG_AT.store(0, std::sync::atomic::Ordering::Relaxed); } // (another device: the next /media read must not answer with the old one's volume)
    r
}
// a game by its tile id: (run, name). A Home game, or one the Games page listed
fn game_of(h: &Hub, id: &str) -> Option<(String, String)> {
    if let Some(g) = h.cfg.get("games").arr().iter().chain(h.settings.get("games").arr()).find(|g| g.get("id").str() == id) { return Some((g.get("run").str().into(), g.get("name").str().into())); }
    let appid = id.strip_prefix("g-steam-").filter(|n| digits(n))?;
    h.games.library.iter().find(|g| g.appid == appid).map(|g| (format!("steam://rungameid/{appid}"), g.name.clone()))
}
// a game joins your games (and Home), unless it is there already; its icon first
fn add_game(p: &str, name: &str) -> Resp {
    let id = format!("g-{}", md5_10(p.to_lowercase().as_bytes()));
    // there already: only shown again if its tile was hidden (by that tile's own id: it may be there under another one)
    let there = |h: &mut Hub| -> Option<bool> {
        let had = h.cfg.get("games").arr().iter().chain(h.settings.get("games").arr()).find(|g| g.get("id").str() == id || g.get("run").str().to_lowercase() == p.to_lowercase())?.get("id").str().to_string();
        let hid = h.settings.get("hidden").has_str(&had);
        if hid { let l = settings::list_of(h.settings.get("hidden"), |x| x.str() != had); h.settings.put("hidden", l); }
        Some(hid)
    };
    let done = |hid: bool| if hid { settings::send_settings() } else { unchanged() };
    let was = there(&mut st()); if let Some(hid) = was { return done(hid); }
    {
        search::icon_for(p, &id);
        let mut h = st();
        if let Some(hid) = there(&mut h) { drop(h); return done(hid); }   // (again under the lock: a second quick request may have added it meanwhile)
        let mut games = h.settings.get("games").arr().to_vec(); games.push(obj(vec![("id", J::Str(id.clone())), ("name", J::Str(js_slice(name, 60))), ("run", J::s(p))]));
        h.settings.put("games", J::Arr(games));
    }
    settings::send_settings()
}
// taking one of your own things off a list in the settings, by its id
fn take_off(list: &str, id: &str) -> Resp {
    if list == "games" && is_id80(id) { let _ = std::fs::remove_file(join(&[&data("covers"), id])); }   // (by hand only: a Steam game keeps the cover you chose on the Games page when Undo takes its tile off Home)
    take_out(list, id); super::desktop::not_brought(list, id); settings::send_settings()
}
pub fn take_out(list: &str, id: &str) {
    { let mut h = st(); let l = settings::list_of(h.settings.get(list), |x| x.get("id").str() != id); h.settings.put(list, l);
      for k in ["hidden", "order"] { let v = settings::list_of(h.settings.get(k), |x| x.str() != id); h.settings.put(k, v); } }   // (adding the same thing again gives the same id: it must not come back hidden)
    if list == "games" && is_id80(id) { let _ = std::fs::remove_file(icon(id)); }
    if list == "files" && is_id80(id) { let _ = std::fs::remove_file(icon(id)); }   // (the icon only: the file on your PC is never touched)
}

pub fn handle(req: &mut Req) -> Resp {
    let (url, get, post) = (req.url.as_str(), req.get, req.post);
    let path = url.split('?').next().unwrap_or("");
    // what a POST carries, if it is not over `limit` bytes
    macro_rules! body { ($limit:expr) => {{ if req.body.len() > $limit { return hang_up(); } &req.body[..] }} }
    let empty = || json("{}");
    let unknown = || send(404, "text/plain", "unknown");
    let none = || send(404, "text/plain", "");

    // ---- the Home screen, Settings' lists, icons and covers (was routes\pages.js) ----
    // the Home screen's tiles (groups, ordered, shown) and the page names
    if get && url == "/home.json" {
        let h = st(); let (s, cfg) = (&h.settings, &h.cfg);
        let list = |a: &str, b: &str| {
            let mut l: Vec<&J> = cfg.get(a).arr().iter().chain(s.get(b).arr()).collect();
            l.sort_by_key(|x| s.get("order").arr().iter().position(|o| x.get("id").is_str() && o.str() == x.get("id").str()).unwrap_or(1_000_000));
            l.into_iter().filter(|x| !s.get("hidden").has_str(x.get("id").str())).map(|x| obj(vec![("id", x.get("id").clone()), ("name", x.get("name").clone()), ("run", J::s(x.get("run").str()))])).collect::<Vec<J>>()
        };
        return json(obj(vec![("apps", J::Arr(list("apps", "pinned"))), ("games", J::Arr(list("games", "games"))), ("folders", J::Arr(list("folders", "folders").into_iter().take(1).collect())), ("files", J::Arr(list("", "files"))), ("pages", pages(s))]).js());
    }
    // Settings (app\src\nsettings.rs): every tile, shown or not, built in or yours (mine: it can be removed), the pages (for
    // "Taskbar slides away on"), the tools, and whether duskscape. starts with Windows. The order and what is hidden it reads
    // from the settings themselves.
    if get && url == "/prefs.json" {
        let h = st(); let (s, cfg) = (&h.settings, &h.cfg);
        let list = |a: &str, b: &str, exe: bool| J::Arr(cfg.get(a).arr().iter().map(|x| (x, false)).chain(s.get(b).arr().iter().map(|x| (x, true))).map(|(x, mine)| {
            let mut o = obj(vec![("id", x.get("id").clone()), ("name", x.get("name").clone()), ("mine", J::Bool(mine))]);
            // exe: for "Add a game" under Game profiles, where the tile is the game's own program (a Steam or launcher link does not say)
            if exe { o.put("exe", J::Str(if ends_ci(x.get("run").str(), ".exe") { basename(x.get("run").str()).to_lowercase() } else { String::new() })); }
            o
        }).collect());
        return json(obj(vec![("apps", list("apps", "pinned", false)), ("games", list("games", "games", true)), ("folders", list("folders", "folders", false)), ("files", list("", "files", false)), ("tools", cfg.get("tools").clone()),
            ("startup", J::Bool(crate::ninstall::starts())), ("pages", pages(s))]).js());
    }
    if let Some(id) = url.strip_prefix("/icons/").and_then(|r| r.strip_suffix(".png")).filter(|id| get && is_id(id)) { return file(&icon(id), "image/png"); }
    // a game's cover: the picture you chose, else Steam's own art, else the Epic launcher's (with ?v=... after it to skip the cache)
    if let Some((id, _)) = url.strip_prefix("/cover/").and_then(|r| r.split_once(".jpg")).filter(|(id, tail)| get && is_id(id) && (tail.is_empty() || tail.strip_prefix("?v=").is_some_and(digits))) {
        let Some((run, name)) = game_of(&st(), id) else { return none() };
        let own = join(&[&data("covers"), id]); if let Some(t) = games::pic_type(&top(&own)) { return file(&own, t); }
        if let Some(appid) = games::steam_link(&run) { return match games::steam_cover(&games::steam_path(), appid) { Some(f) => file(&f, "image/jpeg"), None => none() }; }
        return match games::epic_splash(&name) { Some(f) => file(&f, "image/bmp"), None => none() };
    }
    // Games page: right-click a game > Choose cover picture (the picture is the request body) / Use the usual picture
    if let Some((id, remove)) = url.strip_prefix("/cover/").map(|r| r.strip_suffix("/remove").map_or((r, false), |id| (id, true))).filter(|(id, _)| post && is_id(id)) {
        if game_of(&st(), id).is_none() { return unknown(); }
        let f = join(&[&data("covers"), id]);
        if remove { let _ = std::fs::remove_file(&f); return if exists(&f) { send(500, "text/plain", "could not remove") } else { empty() }; }
        let b = body!(15 << 20);
        if games::pic_type(b).is_none() { return send(400, "text/plain", "not a picture"); }
        let _ = std::fs::create_dir_all(data("covers"));
        if !write_safe(&f, b) { return send(500, "text/plain", "could not save"); }
        return empty();
    }

    // ---- Games page: every installed Steam game, with when it was last played (Steam's own record, no internet) (was routes\games.js) ----
    if get && url == "/library" {
        let list = games::steam_games();
        let base = { let mut h = st(); h.games.library = list.clone(); h.games.steam_base.clone() };
        // Roblox keeps no "last played", but writes a log file every time it runs
        let logs = join(&[&std::env::var("LOCALAPPDATA").unwrap_or_default(), "Roblox", "logs"]);
        let mut roblox = 0i64;
        for f in names(&logs).unwrap_or_default() { match std::fs::metadata(join(&[&logs, &f])).and_then(|m| m.modified()) { Ok(t) => roblox = roblox.max(t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)), Err(_) => break } }
        let custom = J::Arr(names(&data("covers")).unwrap_or_default().iter().map(|n| J::s(n)).collect());   // games with a cover you chose (they can go back to the usual one)
        // playtime (games.rs), with the switch on: Steam's own minutes for its games, duskscape.'s count for the others (by tile id)
        let on = games::play_on(&st().settings);
        let sp = if on { games::steam_play(&base) } else { Default::default() };
        let h = st();
        let mine = J::Obj(if on { h.games.played.obj().iter().map(|(id, p)| (id.clone(), obj(vec![("mins", p.get("minutes").clone()), ("last", p.get("lastPlayed").clone()), ("time", J::Str(games::play_text(p.get("minutes").num()))), ("since", J::Str(games::play_since(p.get("firstTracked").num())))]))).collect() } else { vec![] });
        let steam = J::Arr(list.iter().map(|g| {
            let p = sp.get(&g.appid).cloned().unwrap_or([0.0; 3]);
            let mut o = obj(vec![("appid", J::s(&g.appid)), ("name", J::s(&g.name)), ("last", J::Num(g.last.max(p[1]))), ("size", J::Num(g.size))]);
            if on { o.put("mins", J::Num(p[0])); o.put("time", J::Str(games::play_text(p[0]))); }
            o
        }).collect());
        return json(obj(vec![("steam", steam), ("roblox", J::Num(roblox as f64)), ("custom", custom), ("played", mine)]).js());
    }
    if let Some(appid) = url.strip_prefix("/library/play/").filter(|n| post && digits(n)) {
        if !st().games.library.iter().any(|g| g.appid == appid) { return unknown(); }   // only games the page was shown
        let run = format!("steam://rungameid/{appid}");
        reveal(move || launch(&run, &[], false));
        return send(200, "text/plain", "ok");
    }
    if let Some(appid) = url.strip_prefix("/library/where/").filter(|n| post && digits(n)) {
        let dir = st().games.library.iter().find(|g| g.appid == appid).map(|g| g.dir.clone());
        let Some(dir) = dir.filter(|d| exists(d)) else { return send(404, "text/plain", "missing") };   // (perhaps on a sleeping drive: not with the hub's lock held)
        reveal(move || launch(&dir, &[], true));
        return send(200, "text/plain", "ok");
    }

    // ---- settings (was routes\settings.js; what may be saved: settings.rs) ----
    if post && url == "/settings" {
        let Some(s) = J::strict(&text_of(body!(4 << 20))).filter(|s| *s != J::Null) else { return send(400, "text/plain", "bad") };   // (4 MB: Edit look sends all your widgets at once, 30 of 100 things)
        settings::apply(&mut st(), &s);
        return settings::send_settings();
    }
    // you came back to duskscape.: Shuffle favourites' next pick, if one is due (saved, and every window looks again)
    if post && url == "/shuffle" { let mut h = st(); if settings::reshuffle(&mut h.settings, true) { h.save_settings(); } return send(200, "text/plain", "ok"); }
    if post && url == "/wallpaper" {                           // the picture you chose is copied into the data folder
        let Some(sig) = look::picture_sig(&req.ctype) else { return send(415, "text/plain", "not a picture") };
        let buf = body!(30 << 20);
        if !buf.starts_with(sig) { return send(415, "text/plain", "not a picture"); }   // (empty, or not what it says it is)
        if !write_safe(&data("wallpaper.img"), buf) { return send(500, "text/plain", "could not save"); }
        { let mut h = st(); h.settings.put("wallpaper", J::s(&req.ctype)); h.settings.put("wallpaperV", J::Num(now_ms() as f64)); }
        return settings::send_settings();
    }
    if get && path == "/wallpaper" { let t = st().settings.get("wallpaper").str().to_string(); return if t.is_empty() { none() } else { file(&data("wallpaper.img"), &t) }; }
    if post && url == "/wallpaper2" {                          // other monitors' own picture (Settings > Background > Other monitors: their own picture)
        let Some(sig) = look::picture_sig(&req.ctype) else { return send(415, "text/plain", "not a picture") };
        let buf = body!(30 << 20);
        if !buf.starts_with(sig) { return send(415, "text/plain", "not a picture"); }
        if !write_safe(&data("wallpaper2.img"), buf) { return send(500, "text/plain", "could not save"); }
        { let mut h = st(); h.settings.put("wallpaper2", J::s(&req.ctype)); h.settings.put("wallpaper2V", J::Num(now_ms() as f64)); h.settings.put("wallOther", J::s("own")); }
        return settings::send_settings();
    }
    if get && path == "/wallpaper2" { let t = st().settings.get("wallpaper2").str().to_string(); return if t.is_empty() { none() } else { file(&data("wallpaper2.img"), &t) }; }
    if let Some((i, key)) = url.strip_prefix("/slide?i=").map(|i| (i, "slideDir")).or_else(|| url.strip_prefix("/slide2?i=").map(|i| (i, "slideDir2"))).filter(|_| get).and_then(|(i, k)| i.parse::<usize>().ok().map(|i| (i, k))) {   // the slideshow: picture i (wrapping round) of the folder you chose, by name; a window sends only the number
        let dir = st().settings.get(key).str().to_string(); // (slideDir: the main screen's folder; slideDir2: the other monitors' own)
        if dir.is_empty() { return none(); }
        let mut pics: Vec<(String, &str)> = std::fs::read_dir(&dir).into_iter().flatten().flatten().take(5000).filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let t = if n.ends_with(".png") { "image/png" } else if n.ends_with(".jpg") || n.ends_with(".jpeg") { "image/jpeg" } else if n.ends_with(".webp") { "image/webp" } else if settings::is_video(&n) { "" } else { return None };
            e.file_type().ok().filter(|f| f.is_file())?; Some((e.path().to_string_lossy().into_owned(), t)) }).collect();
        if pics.is_empty() { return none(); }
        pics.sort();
        let (p, t) = &pics[i % pics.len()];
        if t.is_empty() { return send(200, "text/plain", format!("{}{p}", crate::nwall::SLIDE_VIDEO)); }   // (a video or GIF: its path, for duskscape.'s own player: nwall.rs)
        return if std::fs::metadata(p).is_ok_and(|m| m.len() <= 30 << 20) { file(p, t) } else { none() };   // (a huge one is skipped, not read)
    }
    if let Some(n) = url.strip_prefix("/pin/").filter(|_| post) {                        // add a Start-menu app as a tile
        let Some((name, app_id)) = js_index(n).and_then(|i| st().start_apps.get(i).cloned()) else { return unknown() };
        let id = format!("p-{}", md5_10(app_id.as_bytes()));
        if st().settings.get("pinned").arr().iter().any(|p| p.get("id").str() == id) { return unchanged(); }
        make_icon(&format!("shell:AppsFolder\\{app_id}"), &icon(&id));
        { let mut h = st(); if h.settings.get("pinned").arr().iter().any(|p| p.get("id").str() == id) { drop(h); return unchanged(); }   // (again under the lock: a second quick request may have added it meanwhile)
          let mut l = h.settings.get("pinned").arr().to_vec(); l.push(obj(vec![("id", J::Str(id)), ("name", J::Str(name)), ("appId", J::Str(app_id))])); h.settings.put("pinned", J::Arr(l)); }
        return settings::send_settings();
    }
    if let Some(id) = url.strip_prefix("/unpin/").filter(|_| post) { return take_off("pinned", id); }
    if post && url == "/folder/add" {                          // opens the normal Windows "pick a folder" box
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form -Property @{TopMost=$true; ShowInTaskbar=$false; Opacity=0}; $f.Show();$d = New-Object Windows.Forms.FolderBrowserDialog; $d.Description = 'Pick a folder to add to the hub';if ($d.ShowDialog($f) -eq 'OK') { [Console]::OutputEncoding = [Text.Encoding]::UTF8; $d.SelectedPath }; $f.Close()";
        if std::mem::replace(&mut st().picking, true) { return send(409, "text/plain", "already open"); }   // no stacked dialogs
        reveal_first();   // or the box opens hidden behind duskscape.
        let out = ps(&["-Command", script], &[], 600000).1;
        st().picking = false;
        let dir = js_trim(&out);
        let added = {
            let mut h = st();
            if !dir.is_empty() && is_dir(dir) && !h.settings.get("folders").arr().iter().any(|f| f.get("run").str() == dir) {
                let mut l = h.settings.get("folders").arr().to_vec(); l.push(obj(vec![("id", J::Str(format!("u-{}", md5_10(dir.as_bytes())))), ("name", J::s(if basename(dir).is_empty() { dir } else { basename(dir) })), ("run", J::s(dir))]));
                h.settings.put("folders", J::Arr(l)); true
            } else { false }
        };
        return if added { settings::send_settings() } else { unchanged() };   // (picker cancelled, or the folder is there already: nothing to save)
    }
    if let Some(id) = url.strip_prefix("/folder/remove/").filter(|_| post) { return take_off("folders", id); }
    // "Bring my old desktop to Home" (desktop.rs); /file/remove takes the tile off, never the real file
    if get && url == "/desktop" { return json(super::desktop::count().js()); }
    if post && url == "/desktop/import" {
        let added = super::desktop::import();
        let r = settings::send_settings();
        return match J::strict(&text_of(&r.body)) { Some(s) => json(s.set("imported", J::Num(added as f64)).js()), None => r };
    }
    if post && url == "/desktop/undo" {
        let n = super::desktop::undo();
        let r = settings::send_settings();
        return match J::strict(&text_of(&r.body)) { Some(s) => json(s.set("undone", J::Num(n as f64)).js()), None => r };
    }
    if post && url == "/file/add" {
        let p = J::strict(&text_of(body!(5000))).map(|j| j.get("p").str().to_string()).unwrap_or_default();
        return if super::desktop::add_file(&p) { settings::send_settings() } else { unknown() };
    }
    if let Some(id) = url.strip_prefix("/file/remove/").filter(|_| post) { return take_off("files", id); }
    // a Home tile's "Open file location": the file or folder itself, else its Start-menu shortcut
    if let Some(id) = url.strip_prefix("/where/").filter(|id| post && is_id(id)) {
        let found = { let h = st(); let s = &h.settings;
            let pin = s.get("pinned").arr().iter().find(|x| x.get("id").str() == id).map(|p| (format!("shell:AppsFolder\\{}", p.get("appId").str()), p.get("name").str().to_string()));
            pin.or_else(|| ["games", "files", "folders"].iter().flat_map(|l| s.get(l).arr()).chain(h.items.iter()).find(|x| x.get("id").str() == id).map(|x| (x.get("run").str().to_string(), x.get("name").str().to_string()))) };
        let Some((run, name)) = found else { return unknown() };
        let Some(place) = super::games::where_of(&run).or_else(|| super::desktop::start_menu_link(&name)).or_else(|| run.starts_with("shell:AppsFolder\\").then(|| "shell:AppsFolder".to_string())) else { return unknown() };   // (a Store app has no file of its own: the folder of all apps)   // (looked for with the hub let go)
        let folder = super::games::steam_link(&run).is_some() || place == "shell:AppsFolder";   // (a Steam game's place is its own folder: opened, not selected)
        reveal(move || explorer(&if folder { place } else { format!("/select,{place}") }));
        return empty();
    }
    if post && url == "/update/get" { super::update::start(); return send(200, "text/plain", "ok"); }   // "Update now" (update.rs)
    if post && url == "/update/open" { reveal(|| launch(system::LATEST_PAGE, &[], false)); return send(200, "text/plain", "ok"); }   // the new version's page, in your browser
    if post && url == "/startup/off" { let _ = std::fs::remove_file(startup_lnk()); return json(crate::ninstall::starts().to_string()); }
    if post && url == "/startup/on" {   // duskscape. starts with Windows: a shortcut to duskscape.exe itself in your Startup folder
        if crate::ninstall::make_link(&startup_lnk(), std::path::Path::new(root())) { crate::ninstall::startup_mark_gone(); }   // (Task Manager's "disabled" outlives the shortcut: Windows would skip the new one)
        return json(crate::ninstall::starts().to_string());
    }

    // ---- music, stats, power (was routes\music.js) ----
    if get && url == "/lyrics" { return match super::lyrics::playing(&song_now()) { Some(j) => json(j.js()), None => none() }; } // (extra "lyrics"; only ever the song playing now)
    if get && url == "/media" { return json(song_now().js()); }   // a read under 400ms old is shared
    if let Some(cmd) = url.strip_prefix("/media/").filter(|c| post && ["toggle", "next", "prev", "mute"].contains(c)) { media(cmd); if cmd == "next" || cmd == "prev" { super::chase_song(); } return empty(); }
    // Home's "Add to Liked Songs": the heart in Spotify's own now-playing bar is pressed (like() in app\src\spotify.rs)
    if post && url == "/media/like" { return json(spotify("like", None, 15000).js()); }
    // a plain number only: /^\/media\/(seek|vol)\/(\d+(?:\.\d+)?)$/
    if let Some((cmd, n)) = url.strip_prefix("/media/").and_then(|r| r.split_once('/')).filter(|(cmd, n)| post && ["seek", "vol", "pcvol"].contains(cmd) && n.split_once('.').map_or(digits(n), |(a, b)| digits(a) && digits(b))) { media(&format!("{cmd} {n}")); return empty(); }
    // Spotify queue (extra): "Next up" is read from the open Spotify window. The page only ever sends a title it was shown.
    if get && url == "/queue?peek" { let j = spotify("peek", None, 15000); if j.get("state").str() == "ok" { st().queue = J::Arr(j.get("songs").arr().to_vec()); } return json(j.js()); }   // background refresh: never opens Spotify's Queue panel
    if url.strip_prefix("/queue/cover/").is_some_and(|r| get && digits(r.split('?').next().unwrap_or(""))) {
        // ?k=<title + artist>, read the way a web address is: "+" is a space, %XX a letter, "#" ends it
        let k = url.split_once('?').map_or("", |q| q.1).split('#').next().unwrap_or("").split('&').find_map(|p| p.strip_prefix("k=")).map(|v| { let v = v.replace('+', " "); decode(&v).unwrap_or(v) }).unwrap_or_default();
        let song = { let h = st(); let q = h.queue.arr(); q.iter().find(|x| format!("{}{}", x.get("title").str(), x.get("artist").str()) == k).filter(|_| h.settings.get("extras").has_str("qcovers")).cloned() };   // by name only: the list on screen may be older than the hub's, and a place in it would give another song's cover
        return match song.and_then(|s| system::queue_cover(s.get("title").str(), s.get("artist").str())) { Some(img) => send(200, "image/jpeg", img), None => none() };
    }
    if get && url == "/queue" { let j = spotify("read", None, 15000); if j.get("state").str() == "ok" { st().queue = J::Arr(j.get("songs").arr().to_vec()); } return json(j.js()); }
    if url.strip_prefix("/queue/play/").is_some_and(|n| post && digits(n)) {
        // The page sends the TITLE it showed, not just a position: the list on screen can be older than the hub's latest read
        // (after a skip), and a position alone then pointed at a different song. The reader only presses a Play button
        // that is really in Spotify's queue with exactly that title, so nothing else can be started this way.
        let bj = J::strict(&text_of(body!(2000))).unwrap_or(J::Null);
        let title = { let t = bj.get("title"); if t.is_str() { t.str().to_string() } else if t.truthy() { t.js() } else { String::new() } };
        let nth = { let n = bj.get("nth"); if n.is_num() { n.num().trunc().clamp(0.0, 50.0) as u32 } else { 0 } };   // which of the rows with this title was clicked (0 = the first)
        if title.is_empty() || js_len(&title) > 300 { return send(400, "text/plain", "bad"); }
        let ask = format!("play {nth} {}", title.split(['\r', '\n']).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" "));
        let j = spotify(&ask, Some(&title), 8000);
        if j.get("state").str() != "played" { return json(j.js()); }
        // Spotify can accept the press and do nothing (it was redrawing): if the song has not changed 1.2s later, press again once
        // (titles compared loosely: Windows and Spotify's queue can differ in case or a trailing "- Remastered")
        std::thread::sleep(Duration::from_millis(1200));
        let (a, b) = (get_song().get("title").str().to_lowercase(), title.to_lowercase());
        return json(if !a.is_empty() && (a.starts_with(&b) || b.starts_with(&a)) { j } else { spotify(&ask, Some(&title), 8000) }.js());
    }
    if post && url == "/queue/restart" { return json(spotify("restart", None, 15000).js()); }
    if get && url == "/bin" { forget("bin"); return json(remembered("bin")); }   // counted afresh: Explorer fills and empties it too
    if post && url == "/bin/empty" { let r = crate::jobs::recycle_bin(true); forget("bin"); return json(r); }
    if get && path == "/art" { return file(&data("nowplaying.img"), "image/jpeg"); }
    if get && url == "/stats" { return json(system::stats().js()); }
    // the background's right-click menu (nhome\menus.rs, DESK)
    if let Some(what) = url.strip_prefix("/desk/").filter(|_| post) {
        let desk = system::my_folder("Desktop");
        match what {
            "folder" => { let Some(f) = new_folder(&desk) else { return send(500, "text/plain", "could not make a folder") }; reveal(move || explorer(&format!("/select,{f}"))); }
            "display" => reveal(|| explorer("ms-settings:display")),
            "personalize" => reveal(|| explorer("ms-settings:personalization")),
            "terminal" => reveal(move || { // Windows Terminal where it is installed, else PowerShell; both start in the Desktop folder
                let wt = format!("{}\\Microsoft\\WindowsApps\\wt.exe", std::env::var("LOCALAPPDATA").unwrap_or_default());
                if std::fs::symlink_metadata(&wt).is_ok() { launch(&wt, &["-d".into(), desk], false) }
                else { launch("powershell.exe", &["-NoExit".into(), "-Command".into(), "Set-Location ([Environment]::GetFolderPath('Desktop'))".into()], false) }
            }),
            _ => return unknown(),
        }
        return empty();
    }
    if let Some(what) = url.strip_prefix("/power/").filter(|_| post) { return if system::power(what) { empty() } else { unknown() }; }

    // ---- optional extras (was routes\extras.js) ----
    if get && url == "/settings" { return json(settings::whole(&st()).js()); }
    if post && url == "/live" {   // the main screen right now, for the see-through taskbar (duskscape. says it again every 5s: only a change is passed on)
        let v = J::strict(&text_of(body!(500))).unwrap_or(J::Null);
        // as the old hub's /^[a-z]{1,12}$/.test(v.page) and /^\w{0,40}$/.test(v.art) took them (a missing one stays missing)
        let as_text = |x: &J, there: bool| match x { J::Str(s) => Some(s.clone()), J::Num(_) | J::Bool(_) => Some(x.js()), J::Null => Some(if there { "null" } else { "undefined" }.to_string()), _ => None };
        let checks: [(&str, fn(&str) -> bool); 2] = [("page", |t| (1..=12).contains(&t.len()) && t.bytes().all(|c| c.is_ascii_lowercase())), ("art", |t| t.len() <= 40 && t.chars().all(word))];
        let mut live = J::Obj(vec![]);
        for (k, ok) in checks { if !as_text(v.get(k), v.has(k)).is_some_and(|t| ok(&t)) { live.put(k, J::s("")); } else if v.has(k) { live.put(k, v.get(k).clone()); } }
        live.put("song", J::Num(if v.get("song").truthy() { 1.0 } else { 0.0 }));
        let changed = { let mut h = st(); let c = h.live_view != live; h.live_view = live; c };
        if changed { tell("look"); }
        return empty();
    }
    // the album-cover colour (worked out by duskscape.exe on every song change, follow_cover in main.rs)
    if let Some(c) = url.strip_prefix("/artcolor/").filter(|c| post && (*c == "off" || (c.len() == 6 && c.bytes().all(|x| x.is_ascii_digit() || (b'a'..=b'f').contains(&x))))) {
        let v = if c == "off" { String::new() } else { format!("#{c}") };
        let changed = { let mut h = st(); let ch = h.live_accent != v; h.live_accent = v; ch };
        if changed { tell("look"); }   // only when it changed: "look" makes duskscape.exe check the colour again
        return empty();
    }
    if get && url == "/mic?fresh" { forget("mic"); return json(remembered("mic")); }
    if get && url == "/mic" { return json(remembered("mic")); }
    if let Some(id) = url.strip_prefix("/mic/").filter(|_| post) { let r = audio(id, true); forget("mic"); return json(r); }
    if post && url == "/media/micmute" { media("micmute"); return empty(); }

    // ---- right-click menus (apps.json "menus"). The pages get the names; choosing one sends back only its position. (was routes\menus.js) ----
    if get && url == "/menus" {
        let only = |m: &J| J::Obj(m.obj().iter().filter(|f| f.0 == "name").chain(m.obj().iter().filter(|f| f.0 == "do")).cloned().collect());
        return json(J::Obj(st().cfg.get("menus").obj().iter().map(|(k, list)| (k.clone(), J::Arr(list.arr().iter().map(only).collect()))).collect()).js());
    }
    if let Some(p) = after(url, "/menu/").filter(|p| post && p.len() == 2 && !p[0].is_empty() && p[0].chars().all(word) && digits(p[1])) {
        let run = st().cfg.get("menus").get(p[0]).at(p[1].parse().unwrap_or(usize::MAX)).get("run").str().to_string();
        if run.is_empty() { return unknown(); }
        let run = if is_link(&run) { run } else { expand(&run) };
        if !settings::there(&run) { return send(410, "text/plain", "missing"); }
        reveal(move || launch(&run, &[], false));
        return empty();
    }

    // ---- duskscape.'s own taskbar (extra) (was routes\taskbar.js) ----
    if get && url == "/taskpins" { system::load_task_pins(); return json(J::Arr(st().pins.task.iter().map(|p| obj(vec![("name", p.name.clone()), ("exe", p.exe.clone())])).collect()).js()); }
    let pin_at = |n: &str| js_index(n).and_then(|i| st().pins.task.get(i).cloned());   // by position in our own list
    if let Some(n) = url.strip_prefix("/pinicon/").filter(|n| get && digits(n)) {
        let Some(pin) = pin_at(n) else { return none() };
        let png = icon(&format!("t-{}", icon_key(&pin.lnk)));
        if !exists(&png) { make_icon(&pin.lnk, &png); }
        return kept(&png, "max-age=86400");
    }
    if let Some(exe) = url.strip_prefix("/barpin/add?p=").filter(|_| post) {       // "Pin to taskbar" on a running program, by its .exe
        let same = |p: &str| basename(p).to_lowercase() == basename(exe).to_lowercase();
        if !on_drive(exe) || !ends_ci(exe, ".exe") || !exists(exe) { return unknown(); }
        let mut h = st();
        let hidden = h.pins.win.iter().find(|p| !p.exe.str().is_empty() && same(p.exe.str()) && h.settings.get("barHidden").has_str(&p.lnk.to_lowercase())).map(|p| p.lnk.to_lowercase());
        if let Some(lnk) = hidden { let l = settings::list_of(h.settings.get("barHidden"), |l| l.str() != lnk); h.settings.put("barHidden", l); }       // it was a Windows pin you had unpinned: bring it back
        else if !h.settings.get("barPins").arr().iter().any(|p| same(p.get("exe").str()) && exists(p.get("exe").str())) { let mut l = h.settings.get("barPins").arr().to_vec(); l.retain(|p| !same(p.get("exe").str()));   // (a pin of that name whose file is gone makes way)
            l.push(obj(vec![("name", J::s(&basename(exe)[..basename(exe).len() - 4])), ("exe", J::s(exe))])); h.settings.put("barPins", J::Arr(l)); }
        h.save_settings(); return empty();
    }
    // an icon dragged to a new place on duskscape.'s bar: /^\/barpin\/move\?from=(\d+)&to=(\d+)$/
    if let Some((from, to)) = url.strip_prefix("/barpin/move?from=").and_then(|r| r.split_once("&to=")).filter(|(a, b)| post && digits(a) && digits(b)) {
        let mut h = st();
        let (Some(from), Some(to)) = (from.parse::<usize>().ok().filter(|n| *n < h.pins.task.len()), to.parse::<usize>().ok().filter(|n| *n < h.pins.task.len())) else { return unknown() };
        let pin = h.pins.task.remove(from); h.pins.task.insert(to, pin);
        let order = J::Arr(h.pins.task.iter().map(|p| J::Str(p.lnk.to_lowercase())).collect()); h.settings.put("barOrder", order);
        h.save_settings(); return empty();
    }
    if let Some(n) = url.strip_prefix("/barpin/remove/").filter(|_| post) {
        let Some(pin) = pin_at(n) else { return unknown() };
        let mut h = st();
        if pin.own { let l = settings::list_of(h.settings.get("barPins"), |p| *p.get("exe") != pin.exe); h.settings.put("barPins", l); }
        else { let mut l = h.settings.get("barHidden").arr().to_vec(); l.push(J::Str(pin.lnk.to_lowercase())); h.settings.put("barHidden", J::Arr(l)); }
        h.save_settings(); return empty();
    }
    if let Some(n) = url.strip_prefix("/taskpin/").filter(|_| post) {
        let Some(pin) = pin_at(n) else { return unknown() };
        if pin.own && !exists(&pin.lnk) { return unknown(); }   // (its program is gone: Explorer would open your Documents folder instead)
        reveal(move || launch(&pin.lnk, &[], true));
        return empty();
    }
    if let Some(exe) = url.strip_prefix("/exeicon?p=").filter(|_| get) {          // icon of a running program, by its .exe; made once then kept in icons\
        if !on_drive(exe) || !ends_ci(exe, ".exe") || !exists(exe) { return none(); }
        // A Store app (Settings, Calculator...): the logo from its package (AppxManifest.xml's Square44x44Logo, the plain
        // "unplated" one Windows' own taskbar shows), not the old-style icon inside its .exe. The smallest one 64px or over.
        let logo = (|| {
            let dir = dirname(exe);
            let m = std::fs::read_to_string(join(&[dir, "AppxManifest.xml"])).ok()?;
            let rel = m.split_once("Square44x44Logo=\"")?.1.split_once('"').filter(|r| !r.0.is_empty())?.0.replace('/', "\\");
            let (folder, file) = (join(&[dir, dirname(&rel)]), basename(&rel));
            let base = file.rfind('.').filter(|i| *i > 0).map_or(file, |i| &file[..i]).to_lowercase();
            let mut sizes: Vec<(String, u32)> = names(&folder)?.into_iter().filter_map(|f| {
                let low = f.to_lowercase();
                let size = low.strip_prefix(&format!("{base}.targetsize-")).and(low.strip_suffix("_altform-unplated.png")).and_then(|r| r.rsplit_once(".targetsize-")).map(|r| r.1).filter(|n| digits(n))?.parse().ok()?;
                Some((f, size))
            }).collect();
            sizes.sort_by_key(|s| s.1);
            let pick = sizes.iter().find(|s| s.1 >= 64).or(sizes.last())?;
            Some(join(&[&folder, &pick.0]))
        })();   // not a Store app (no manifest), or no such pictures: the .exe's icon
        let png = icon(&format!("{}{}", if logo.is_some() { "s-" } else { "x-" }, icon_key(exe)));
        if !exists(&png) { match logo { Some(l) => { let _ = std::fs::copy(l, &png); } None => make_icon(exe, &png) } }
        return kept(&png, "max-age=86400");
    }
    if get && url == "/notes" { return match read_mine(&data("notes.txt")) { Some(t) => send(200, "text/plain; charset=utf-8", format!("\u{feff}{t}").into_bytes()), None => send(500, "text/plain", "could not read") }; }   // (the mark in front: really read, so an empty answer is not taken for empty notes)
    if post && url == "/notes" { if !write_safe(&data("notes.txt"), body!(200000)) { return send(500, "text/plain", "could not save"); } return empty(); }
    if get && url == "/procs" { return json(system::open_windows().js()); }
    if get && url == "/drives" { return json(system::drives().js()); }
    // /storage, with ?d=X (a drive's letter; none: C) and/or fresh
    if let Some(rest) = url.strip_prefix("/storage").filter(|r| get && (r.is_empty() || r.starts_with('?'))) {
        let (d, fresh) = match rest.as_bytes() {
            b"" => (b'C', false), b"?fresh" => (b'C', true),
            [b'?', b'd', b'=', d, more @ ..] if d.is_ascii_uppercase() && (more.is_empty() || more == b"&fresh") => (*d, !more.is_empty()),
            _ => return unknown(),
        };
        return json(system::storage(d as char, fresh));
    }
    if post && url == "/storage/open" {   // show that folder (or the file, selected) in File Explorer
        let Some((full, is_file)) = system::storage_path(&J::strict(&text_of(body!(4000))).unwrap_or(J::Null)).filter(|p| exists(&p.0)) else { return unknown() };   // (gone since the list was made: Explorer would open your Documents folder instead)
        reveal(move || explorer(&if is_file { format!("/select,{full}") } else { full }));
        return empty();
    }
    if let Some(u) = url.strip_prefix("/weather?u=").filter(|u| get && (*u == "c" || *u == "f")) { return json(system::weather(u).map_or("{\"error\":true}".into(), |j| j.js())); }
    if get && url == "/todo" { return match system::read_todo() { Some(t) => json(t.js()), None => send(500, "text/plain", "could not read") }; }
    if post && url == "/todo" {
        let Some(t) = J::strict(&text_of(body!(50000))).and_then(|j| system::clean_todo(&j)) else { return send(400, "text/plain", "bad") };
        if !write_safe(&data("todo.json"), t.js()) { return send(500, "text/plain", "could not save"); } return empty();
    }
    if get && url == "/memory" { return json(system::memory_use().js()); }
    if let Some(n) = url.strip_prefix("/kill/").filter(|_| post) {
        let Some(pid) = js_index(n) else { return unknown() };
        let name = st().proc_list.arr().iter().find(|x| x.get("Id").is_num() && x.get("Id").num() == pid as f64).map(|x| x.get("ProcessName").str().to_lowercase()); // only something from the list we just showed
        let Some(name) = name else { return unknown() };
        // ...and still that program: once it has ended, Windows may give its number to another one, which must not be killed
        let now = crate::exe_of(pid as u32).map(|e| e.rsplit('\\').next().unwrap_or("").to_lowercase().trim_end_matches(".exe").to_string());
        let mut ended = true;
        if now.as_deref() == Some(name.as_str()) { unsafe { let p = crate::OpenProcess(1, 0, pid as u32); ended = p != 0 && crate::TerminateProcess(p, 1) != 0; if p != 0 { crate::CloseHandle(p); } } }
        if !ended { return unknown(); }   // (a program running as administrator can't be ended from here: say so, keep the row)
        let left: Vec<J> = st().proc_list.arr().iter().filter(|x| x.get("Id").num() != pid as f64).cloned().collect();
        st().proc_list = J::Arr(left); // (ended, or not the same program any more: off the list either way)
        return empty();
    }
    if let Some(n) = url.strip_prefix("/memkill/").filter(|_| post) {   // End task in "What's using memory": every process of that program, by its place in the list last shown, and only if the name sent with it (?n=) is still the one there: the list re-sorts every 5s
        let (n, want) = n.split_once("?n=").unwrap_or((n, "\u{0}")); let Some(name) = js_index(n).and_then(|i| st().mem_list.get(i).cloned()).filter(|n| want == n.as_str() && system::can_end(n)) else { return unknown() };
        let (exe, me) = (format!("{name}.exe"), std::process::id());
        let mut ended = 0;
        for (pid, e) in crate::processes() { if e == exe && pid != me { unsafe { let p = crate::OpenProcess(1, 0, pid); if p != 0 { if crate::TerminateProcess(p, 1) != 0 { ended += 1; } crate::CloseHandle(p); } } } }
        if ended == 0 { return unknown(); }   // (none could be ended: one running as administrator, say. The window says so)
        return empty();
    }
    if get && url == "/temp" { return json(system::old_temp(false).js()); }
    if post && url == "/temp/clear" { return json(system::old_temp(true).js()); }

    // ---- search results: the page only ever sends "search number / result number / what to do" (was routes\search.js) ----
    if post && url == "/search/warm" { search::start_finder(); return empty(); }
    if let Some(q) = url.strip_prefix("/search?q=").filter(|_| get) { return json(search::search(&js_slice(q, 80)).js()); }
    let found = |sid: &str, i: &str| search::lookup(&st().searches, sid, i);
    if let Some(p) = after(url, "/result/").filter(|p| post && p.len() == 3 && digits(p[0]) && digits(p[1]) && ["open", "admin", "where"].contains(&p[2])) {
        let Some(item) = found(p[0], p[1]).filter(|x| (p[2] != "admin" || x.admin) && (p[2] != "where" || x.where_.as_ref().is_some_and(|w| exists(w))) && (p[2] == "where" || settings::there(&x.target))) else { return unknown() };   // (gone since the search: said, not a folder of yours opened instead)
        match p[2] {
            "open" => reveal(move || explorer(&item.target)),
            "where" => reveal(move || explorer(&format!("/select,{}", item.where_.unwrap_or_default()))),
            // Windows shows its own "allow this app to make changes?" box; the target goes in by environment variable, not as typed text
            _ => reveal(move || { ps(&["-Command", "Start-Process -FilePath $env:DUSKSCAPE_TARGET -Verb RunAs"], &[("DUSKSCAPE_TARGET", &item.target)], 0); }),
        }
        return empty();
    }
    if let Some(p) = after(url, "/resulticon/").filter(|p| get && (p.len() == 2 || (p.len() == 3 && p[2] == "big")) && digits(p[0]) && digits(p[1])) {
        let big = p.len() == 3;
        let Some(item) = found(p[0], p[1]).filter(|x| x.group != "setting") else { return none() };
        let png = icon(&format!("c-{}", md5_10(format!("{}{big}", item.target.to_lowercase()).as_bytes())));
        // big = a real preview where Windows has one (pictures, videos, PDFs), for the detail panel
        if !exists(&png) { search::ask(&[("cmd", J::s("icon")), ("path", J::s(&item.target)), ("out", J::s(&png)), ("size", J::Num(if big { 256.0 } else { 64.0 })), ("preview", J::Bool(big))]); }
        return kept(&png, "max-age=3600");
    }

    // ---- per-app volume (was routes\volume.js) ----
    if get && url == "/appvol" { if let Some(m) = media("apps").and_then(|t| J::strict(&t)) { st().app_vols = m.get("apps").clone(); } return json(J::Arr(st().app_vols.arr().to_vec()).js()); }
    let app_name = |n: &str| n.parse::<usize>().ok().map(|i| st().app_vols.at(i).get("name").str().to_string()).filter(|n| !n.is_empty());   // by position in the list we last sent
    if let Some(p) = after(url, "/appvol/").filter(|p| post && p.len() == 2 && digits(p[0]) && digits(p[1]) && p[1].len() <= 3) {
        let Some(name) = app_name(p[0]) else { return unknown() };
        media(&format!("appvol {} {name}", p[1])); return empty();
    }
    if let Some(n) = url.strip_prefix("/appmute/").filter(|n| post && digits(n)) {
        let Some(name) = app_name(n) else { return unknown() };
        media(&format!("appmute {name}")); return empty();
    }

    // ---- PC tweaks (extra). The page sends only ids; scripts\tweaks.ps1 owns what each id does and keeps the undo record. (was routes\tweaks.js) ----
    if get && url == "/tweaks" { return json(remembered("tweaks")); }
    if get && url == "/tweaks/check" { return json(system::run_tweaks(&["-Check"])); }
    if get && url == "/tweaks/apps" { return json(system::run_tweaks(&["-Apps"])); }
    if get && url == "/tweaks/advice" { return json(system::run_tweaks(&["-Hardware"])); }
    if get && url == "/tweaks/startup" { return json(remembered("startup")); }
    if let Some(p) = after(url, "/tweaks/").filter(|p| post && (1..=2000).contains(&p.last().map_or(0, |x| x.len()))) {
        // /^\/tweaks\/startup\/(on|off)\/([0-9a-f,]{1,2000})$/ and /^\/tweaks\/(apply|undo|remove)\/([\w.,-]{1,2000})$/
        if p.len() == 3 && p[0] == "startup" && (p[1] == "on" || p[1] == "off") && p[2].bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c) || c == b',') {
            let r = system::run_tweaks(&[if p[1] == "on" { "-StartupOn" } else { "-StartupOff" }, p[2]]); forget("startup"); return json(r);
        }
        if p.len() == 2 && ["apply", "undo", "remove"].contains(&p[0]) && p[1].chars().all(|c| word(c) || ".,-".contains(c)) {
            let r = system::run_tweaks(&[match p[0] { "apply" => "-Apply", "undo" => "-Undo", _ => "-Remove" }, p[1]]); forget("tweaks"); return json(r);
        }
    }

    // ---- themes: the look as one .duskscapetheme file you can share (the format: "Make your own theme.txt") (was routes\themes.js) ----
    if post && url == "/theme/export" {                       // the file's text; duskscape.exe saves it where the person chose
        let s = &settings::shown(&st().settings);   // (a copy, so the wallpaper is read without holding the hub; with Shuffle favourites the look on screen, as in the file's picture)
        let mut t = obj(vec![("duskscapeTheme", J::Num(1.0)), ("name", J::s("My duskscape. look"))]);
        for k in ["accent", "bg"].into_iter().chain(look::THEME_PICK.iter().map(|p| p.0)).chain(["clock24", "coverBright", "wallDim", "barTint"]) { if *s.get(k) != J::Null && !(k == "wallAscii" && !s.get(k).truthy()) && !(k.starts_with("wallLive") && !s.get("wallLive").truthy()) && !(k == "wallFps" && !look::THEME_PICK.iter().any(|p| p.0 == k && p.1.contains(&s.get(k).str()))) { t.put(k, s.get(k).clone()); } } // (a frame rate of your own stays out of the file: another copy may not take it)
        if s.get("wallAscii").truthy() { t.put("wallAsciiSize", s.get("wallAsciiSize").clone()); if crate::nascii::vivid(s) != 100.0 { t.put("wallAsciiVivid", s.get("wallAsciiVivid").clone()); } }   // (only while the letters are on, as wallAscii: an older duskscape. refuses a file with them)
        if s.get("wallLive").truthy() { t.put("wallLiveBeat", s.get("wallLiveBeat").clone()); }
        if s.get("wallVivid").num() != 100.0 { t.put("wallVivid", s.get("wallVivid").clone()); }   // (only when moved, as barSee)
        if s.get("barSee").num() != 100.0 { t.put("barSee", s.get("barSee").clone()); }   // (only when moved: an older duskscape. refuses a file with it)
        t.put("hiddenSections", settings::list_of(s.get("hiddenSections"), |x| look::THEME_SECTIONS.contains(&x.str()) && (x.str() != "corner" || s.get("layout").str() == "picture")));   // (the corner is layout Picture's: without it an older duskscape. can still take the file)
        t.put("looks", settings::list_of(s.get("beta"), |b| look::THEME_LOOKS.contains(&b.str())));
        if s.get("layout").str() == "blank" { t.put("blankParts", settings::list_of(s.get("blankParts"), |x| settings::BLANK_PARTS.contains(&x.str()))); }   // (layout Empty: the parts added back. Only then: an older duskscape. refuses a file with it)
        t.put("styles", if s.get("styles").truthy() { s.get("styles").clone() } else { J::Obj(vec![]) });
        // Edit look's pictures and the background video or GIF go inside the file, each checked as an import would (the whole file stays under 64 MB)
        let mut room: usize = 38 << 20; let mut pics = J::Obj(vec![]); let mut left = !s.get("slideDir").str().is_empty();   // (a slideshow never goes in; room: with an 8 MB wallpaper, about 61 MB as base64)
        let decor = look::clean_decor(s.get("decor"), s.get("fonts"));
        left |= embed_pics(&decor, &mut pics, &mut room);
        t.put("decor", J::Arr(decor.arr().iter().filter(|d| d.get("t").str() != "pic" || pics.has(d.get("file").str())).cloned().collect()));
        let mut layers = vec![];   // (the parallax layers' pictures go the same way)
        for f in s.get("wallLayers").arr().iter().map(|f| f.str()).filter(|f| look::decor_file(f)) {
            if !pics.has(f) { match std::fs::read(join(&[&data("decor"), f])).ok().filter(|b| pics.obj().len() < 20 && b.len() <= look::THEME_WALL_MAX && b.len() <= room && look::decor_bytes_ok(f, b)) {
                Some(b) => { room -= b.len(); pics.put(f, obj(vec![("type", J::s(look::ext_type(f))), ("data", J::file(&join(&[&data("decor"), f])))])); }
                None => { left = true; continue } } }
            layers.push(J::s(f)); }
        if !layers.is_empty() { t.put("wallLayers", J::Arr(layers)); }
        if pics.obj().len() > 0 { t.put("pictures", pics); }
        let v = s.get("wallVideo").str();
        if !v.is_empty() { let ty = look::ext_type(&v.to_lowercase());
            if std::fs::metadata(v).is_ok_and(|m| (m.len() as usize) <= look::THEME_VIDEO_MAX.min(room)) && matches!(ty, "video/mp4" | "image/gif") && look::media_ok(ty, &top(v)) { t.put("video", obj(vec![("type", J::s(ty)), ("data", J::file(v))])); } else { left = true; } }
        let size = if s.get("wallpaper").truthy() { std::fs::metadata(data("wallpaper.img")).map_or(0, |m| m.len()) } else { 0 };
        match size as usize {
            1..=look::THEME_WALL_MAX => t.put("wallpaper", obj(vec![("type", s.get("wallpaper").clone()), ("data", J::file(&data("wallpaper.img")))])),
            0 => if !s.get("wallpaper").truthy() && s.get("slideDir").str().is_empty() && (v.is_empty() || t.has("video")) { t.put("wallpaper", J::s("")); }   // (no picture is part of the look: said, or whoever loads it would keep their own under it. Not when yours was only left out)
            _ => t.put("wallpaperNote", J::s("The wallpaper was left out: it is over 8 MB. Choose it again in Settings after loading this theme.")),
        }
        if left && !t.has("wallpaperNote") { t.put("wallpaperNote", J::s("Some pictures, the video or the slideshow were left out: a slideshow never goes in, the rest was too big (a video 30 MB at most, a picture 8 MB, 20 pictures), or not an MP4 or GIF.")); }
        let shot = body!(2 << 20); if shot.starts_with(&[0xff, 0xd8, 0xff]) { t.put("shot", obj(vec![("type", J::s("image/jpeg")), ("data", J::Str(b64(shot)))])); }   // (how it looks, for whoever opens it: duskscape.exe made it)
        return long(t, 2);
    }
    // what a file's text is: JSON (Notepad may start it with a BOM), or the reason it is not
    let parsed = |b: &[u8]| J::strict(String::from_utf8_lossy(b).trim_start_matches('\u{feff}')).ok_or_else(|| "it is not valid JSON (it could not be read)".to_string());
    let bad = |why: String| json(obj(vec![("bad", J::Str(why))]).js());
    let not_kept = || bad("your look now could not be kept (its wallpaper file is missing or in use, or the disk is full)".into());
    let no_room = || bad("the theme could not be saved (is the disk full?). Open it again to try once more".into());
    // A theme is first only looked at (/theme/check: its name, author, what it brings, its screenshot at /theme/shot), then used
    // (/theme/use) or let go (/theme/cancel). The first one used keeps the look from before it, for "Put my old look back" (/theme/undo;
    // a GET: is there one?). /theme/reset: duskscape.'s own look, as on a first start.
    // (/theme/open: the same, from "duskscape.exe --open-theme FILE", a double-click on a theme file: the main screen is told to show it)
    // (/theme/ready/ID: the same for a theme that comes with duskscape., gallery\themes\ID; its picture is the screenshot.jpg beside it, /theme/ready/ID.jpg)
    let ready = |id: &str, f: &str| join(&[root(), "gallery", "themes", id, f]);
    if let Some(id) = path.strip_prefix("/theme/ready/").and_then(|r| r.strip_suffix(".jpg")).filter(|id| get && is_id80(id)) { return file(&ready(id, "screenshot.jpg"), "image/jpeg"); }
    let ours = path.strip_prefix("/theme/ready/").filter(|id| post && is_id80(id));
    if post && (url == "/theme/check" || url == "/theme/open" || ours.is_some()) {
        if ours.is_some_and(|id| !exists(&ready(id, "theme.duskscapetheme"))) { return bad("its file is not in duskscape.'s folder".into()); }
        let _ = body!(look::THEME_FILE_MAX); let b = match ours { Some(id) => std::fs::read(ready(id, "theme.duskscapetheme")).unwrap_or_default(), None => std::mem::take(&mut req.body) };
        let fonts = st().settings.get("fonts").clone();
        static N: AtomicUsize = AtomicUsize::new(0);
        let mut wait = Waiting { file: data(&format!("{}{WAITING}", N.fetch_add(1, Relaxed))), shot: vec![], what: String::new() };
        let t = parsed(&b); if t.is_ok() && !write_safe_fast(&wait.file, &b) { return no_room(); } drop(b);   // (the text goes before its pictures and video are taken out: each is as big again)
        let (t, wall, media) = match t.and_then(|t| look::clean_theme(&t, &fonts).map(|r| (t, r.1, r.2))) { Ok(r) => r, Err(why) => return bad(why) };   // (a double-clicked file that is refused: "duskscape.exe --open-theme" says why, main.rs)
        let shot = if let Some(id) = ours { std::fs::read(ready(id, "screenshot.jpg")).unwrap_or_default() } else if t.has("shot") { unb64(t.get("shot").get("data").str()) } else { vec![] };
        let txt = |k: &str| J::Str(js_slice(t.get(k).str(), 60));
        let what = obj(vec![("name", txt("name")), ("author", txt("author")), ("wallpaper", J::Bool(matches!(wall, look::Wall::Picture(..)))), ("video", J::Str(media.video.as_ref().map_or("", |v| if v.0 == "image/gif" { "gif" } else { "video" }).into())), ("pictures", J::Num(media.pics.len() as f64)), ("shot", J::Bool(!shot.is_empty()))]);
        (wait.shot, wait.what) = (shot, what.js()); *PENDING.lock().unwrap() = Some(wait);
        if url == "/theme/open" { tell("theme"); }
        return json(what.js());
    }
    // Settings > Themes > "Open theme files with duskscape.": a double-click on a .duskscapetheme starts "duskscape.exe --open-theme FILE".
    // Written for this Windows user only (HKCU\Software\Classes, no admin), and taken out again when switched off.
    if path == "/theme/assoc" || url == "/theme/assoc/on" || url == "/theme/assoc/off" {
        let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let (cls, kind) = ("HKCU\\Software\\Classes\\duskscape.theme", "HKCU\\Software\\Classes\\.duskscapetheme");
        if post && url == "/theme/assoc/on" && !exe.is_empty() {
            let cmd = format!("\"{exe}\" --open-theme \"%1\"");
            for (key, val) in [(kind, "duskscape.theme"), (cls, "duskscape. theme"), (&format!("{cls}\\DefaultIcon") as &str, &format!("\"{exe}\",0") as &str), (&format!("{cls}\\shell\\open\\command"), &cmd)] { run("reg", &["add", key, "/ve", "/d", val, "/f"], &[], 5000); }
        }
        if post && url == "/theme/assoc/off" { for key in [kind, cls] { run("reg", &["delete", key, "/f"], &[], 5000); } }
        let out = reg_text("Software\\Classes\\duskscape.theme\\shell\\open\\command", "").unwrap_or_default();
        return json(obj(vec![("on", J::Bool(!exe.is_empty() && out.contains(&exe)))]).js());
    }
    // Settings > General > Mouse cursor (cursors.rs): which is on; the one that comes with duskscape., a folder of yours, or back to the one before
    if get && path == "/cursors" { return json(obj(vec![("on", J::Str(cursors::now(root())))]).js()); }
    if post && url.starts_with("/cursors/") {
        let r = match &url[9..] { "off" => cursors::off(root()), id if cursors::PACKS.iter().any(|p| p.0 == id) => cursors::pack(root(), id), "own" => { let p = J::strict(&text_of(body!(5000))).map(|j| j.get("p").str().to_string()).unwrap_or_default(); if on_drive(&p) { cursors::own(root(), &p) } else { Err("that folder is not on this PC".into()) } } _ => return none() };
        return json(obj(vec![("on", J::Str(cursors::now(root()))), ("bad", J::Str(r.err().unwrap_or_default()))]).js());
    }
    if get && path == "/theme/pending" { return match PENDING.lock().unwrap().as_ref() { Some(p) => json(p.what.clone()), None => bad("no theme is waiting".into()) }; }
    if get && path == "/theme/shot" { let p = PENDING.lock().unwrap(); return match p.as_ref().filter(|p| !p.shot.is_empty()) { Some(p) => send(200, look::ext_type(if p.shot.starts_with(&[0x89]) { "x.png" } else { "x.jpg" }), p.shot.clone()), None => none() }; }
    if post && url == "/theme/cancel" { *PENDING.lock().unwrap() = None; return json("{}"); }
    if get && path == "/theme/undo" {   // (days: how long ago it was kept, so the page can say a kept look is an old one)
        let days = std::fs::metadata(data("theme-undo.json")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(0, |a| a.as_secs() / 86400);
        return json(obj(vec![("on", J::Bool(old_look().is_some())), ("days", J::Num(days as f64))]).js());
    }
    // "Forget it": the look you have now is yours to keep, so the next theme tried keeps THIS one (only the kept copy goes, nothing on screen changes)
    if post && url == "/theme/forget" { forget_look(); return json(obj(vec![("on", J::Bool(old_look().is_some()))]).js()); }
    if post && url == "/theme/reset" {
        if !keep_look() { return not_kept(); }
        { let mut h = st(); let d = look::default_look(&h.settings); for (k, v) in d.obj() { h.settings.put(k, v.clone()); } }
        return settings::send_settings();
    }
    if post && url == "/theme/undo" {
        let Some(old) = old_look() else { return bad("there is no earlier look to go back to".into()) };
        if !put_look(&old, &data("theme-undo.img")) { return bad("your picture could not be put back, so nothing was changed (the kept look is still there: try again)".into()); }
        forget_look();
        return settings::send_settings();
    }
    // ---- your presets: the look saved beside the ready-made themes, so a reset or another theme can't lose it ----
    if get && path == "/presets" { return preset_list(); }
    if post && url == "/preset/save" {   // (its picture follows, "/preset/ID/shot": it takes seconds to make, and the look is safe before that)
        let all = presets(); if all.len() >= 24 { return bad("you have 24 presets: delete one first".into()); }
        let s = settings::shown(&st().settings); let mut l = J::Obj(vec![]); // (as on screen: with Shuffle favourites the style and layout of the moment, kept)
        for k in look::look_keys() { l.put(k, s.get(k).clone()); } l.put("shuffle", J::s(""));
        let v = s.get("wallVideo").str().to_string(); if !v.is_empty() && !exists(&v) { return bad("your background video was moved or deleted: choose it again, or remove it, first".into()); }
        let _ = std::fs::create_dir_all(data("presets"));
        let id = (now_ms()..).map(|n| n.to_string()).find(|i| !exists(&preset_file(i, "json"))).unwrap_or_default();
        let n = all.iter().filter_map(|(_, p)| p.get("name").str().strip_prefix("My look ")?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
        let gone = |why: &str| { for e in ["img", "jpg"] { let _ = std::fs::remove_file(preset_file(&id, e)); } if let Some(v) = preset_video(&id) { let _ = std::fs::remove_file(v); } bad(why.into()) };
        let brought = std::fs::read(data("theme-pics.json")).ok().and_then(|b| J::strict(&text_of(&b))).unwrap_or(J::Arr(vec![]));   // which pictures a theme brought: not yours, also after "use"
        if s.get("wallpaper").truthy() && std::fs::copy(data("wallpaper.img"), preset_file(&id, "img")).is_err() { return gone("your background picture could not be copied (is the disk full?)"); }
        if !keep_video(&id, &v) { return gone("your background video could not be copied (is the disk full?)"); }
        if !write_safe(&preset_file(&id, "json"), obj(vec![("name", J::Str(format!("My look {n}"))), ("look", l), ("brought", brought)]).js()) { return gone("it could not be saved (is the disk full?)"); }   // (last: a preset is there whole or not at all)
        return preset_list();
    }
    if let Some((id, what)) = path.strip_prefix("/preset/").and_then(|r| r.split_once(['/', '.'])).filter(|r| is_id80(r.0)) {
        if get && what == "jpg" { return file(&preset_file(id, "jpg"), "image/jpeg"); }
        if post && what == "shot" { let b = body!(2 << 20); if exists(&preset_file(id, "json")) && b.starts_with(&[0xff, 0xd8, 0xff]) && !write_safe(&preset_file(id, "jpg"), b) { return bad("its picture could not be saved".into()); } return preset_list(); } // a small JPEG of how it looks
        if post && what == "name" { // {"name":"..."}: only its name changes
            let q = J::strict(&text_of(body!(2000))).unwrap_or(J::Null); let Some(n) = look::short_name(q.get("name")) else { return bad("a preset needs a name".into()) };
            let Some((_, p)) = presets().into_iter().find(|p| p.0 == id) else { return bad("that preset is gone".into()) };
            if !write_safe(&preset_file(id, "json"), p.set("name", J::Str(n)).js()) { return bad("the name could not be saved (is the disk full?)".into()); } return preset_list();
        }
        if post && what == "delete" { let _ = std::fs::remove_file(preset_file(id, "json")); if !exists(&preset_file(id, "json")) { for e in ["img", "jpg"] { let _ = std::fs::remove_file(preset_file(id, e)); } sweep_videos(); } return preset_list(); }
        if post && what == "use" {
            let Some((_, p)) = presets().into_iter().find(|p| p.0 == id) else { return bad("that preset is gone".into()) };
            let mut l = p.get("look").clone(); let v = l.get("wallVideo").str().to_string();
            if !v.is_empty() { if exists(&v) { keep_video(id, &v); } else if let Some(own) = preset_video(id) { l.put("wallVideo", J::Str(own)); } else { return bad(format!("its background video is gone: {v} was moved or deleted")); } }   // (saved before presets kept a copy: it gets one now)
            if !keep_look() { return not_kept(); }
            if !l.has("wallAscii") { l.put("wallAscii", J::s("")); }   // (saved before there were letters: it had none)
            if !put_look(&l, &preset_file(id, "img")) { return bad("its background picture could not be put back, so nothing was changed".into()); }
            // the preset's theme pictures count as brought again (no list: a look kept by an older duskscape., left alone)
            if let Some(was) = std::fs::read(data("theme-pics.json")).ok().and_then(|b| J::strict(&text_of(&b))) {
                let more = p.get("brought").arr().iter().filter(|f| !was.has_str(f.str())).cloned();
                let _ = write_safe(&data("theme-pics.json"), J::Arr(was.arr().iter().cloned().chain(more).collect()).js());
            }
            return settings::send_settings();
        }
    }
    if post && url == "/widget/export" {   // the things with these ids as a .duskscapewidget file's text, their pictures inside; duskscape.exe saves it where the person chose
        let q = J::strict(&text_of(body!(20000))).unwrap_or(J::Null);
        let s = &st().settings.clone();
        let decor = J::Arr(look::clean_decor(s.get("decor"), s.get("fonts")).arr().iter().filter(|d| q.get("ids").has_str(d.get("id").str())).cloned().collect());
        let (mut pics, mut room) = (J::Obj(vec![]), 38 << 20);
        let left = embed_pics(&decor, &mut pics, &mut room);
        if left || decor.arr().is_empty() { return bad("its pictures are too big, or some are missing".into()); }
        let mut t = obj(vec![("duskscapeWidget", J::Num(1.0)), ("name", q.get("name").clone()), ("items", decor)]);
        if !pics.obj().is_empty() { t.put("pictures", pics); }
        return long(t, 2);
    }
    if post && url == "/widget/add" {   // a .duskscapewidget file's text: checked by look::clean_widget, then kept with your own widgets
        let _ = body!(look::THEME_FILE_MAX); let b = std::mem::take(&mut req.body);
        let fonts = st().settings.get("fonts").clone();
        let j = parsed(&b); drop(b);
        let (w, pics) = match j.and_then(|t| look::clean_widget(&t, &fonts)) { Ok(r) => r, Err(why) => return bad(why) };
        if st().settings.get("myWidgets").arr().len() >= 30 { return bad("you have 30 widgets: remove one first".into()); }
        let Some(renamed) = save_pics(&pics) else { return send(500, "text/plain", "could not save") };
        { let mut h = st(); let items = point_at(w.get("items"), &renamed); let l = J::Arr(h.settings.get("myWidgets").arr().iter().cloned().chain(std::iter::once(w.set("items", items))).collect()); h.settings.put("myWidgets", l); }
        return settings::send_settings();
    }
    if post && url == "/theme/use" {   // the theme being looked at: checked again by look::clean_theme, then only the look is saved
        let Some(b) = PENDING.lock().unwrap().take().and_then(|p| std::fs::read(&p.file).ok()) else { return bad("that theme is no longer waiting: open it again".into()) };
        let fonts = st().settings.get("fonts").clone();
        let t = parsed(&b); drop(b);
        let (mut set, wall, media) = match t.and_then(|t| look::clean_theme(&t, &fonts)) { Ok(r) => r, Err(why) => return bad(why) };
        if !keep_look() { return not_kept(); }
        // Edit look's pictures: saved in data\decor under names made from their bytes (as an upload is), the theme's items pointed at them
        let Some(renamed) = save_pics(&media.pics) else { return no_room() };
        if set.has("decor") { let d = point_at(set.get("decor"), &renamed); set.put("decor", d); }
        if set.has("wallLayers") { let l = J::Arr(set.get("wallLayers").arr().iter().filter_map(|f| renamed.iter().find(|r| r.0 == f.str()).map(|r| J::Str(r.1.clone()))).collect()); set.put("wallLayers", l); }
        // the background video or GIF: data\videos, named from its bytes; older theme videos not in use are let go
        let video = match &media.video { Some((ty, buf)) => {
            let vdir = data("videos"); let _ = std::fs::create_dir_all(&vdir);
            let n = join(&[&vdir, &format!("{}.{}", md5_10(buf), look::type_ext(ty))]);
            if !std::fs::metadata(&n).is_ok_and(|m| m.len() == buf.len() as u64) && !write_safe(&n, buf) { return no_room(); }   // (there already: it may be playing now, and a file in use can't be replaced)
            let now = st().settings.get("wallVideo").str().to_string(); let old = old_look().map_or(String::new(), |o| o.get("wallVideo").str().to_string());
            for f in names(&vdir).unwrap_or_default() { let p = join(&[&vdir, &f]); if p != n && p != now && p != old && !presets().iter().any(|q| q.1.get("look").get("wallVideo").str() == p) { let _ = std::fs::remove_file(p); } }
            Some(n) }, None => None };
        if let look::Wall::Picture(_, buf) = &wall { if !write_safe(&data("wallpaper.img"), buf) { return no_room(); } }   // the file first, no lock held; the setting that points at it after (and after the theme's other files: one of those failing must not leave its picture over yours)
        let kept = old_look().map_or(J::Null, |o| o.get("decor").clone());
        let brought = std::fs::read(data("theme-pics.json")).ok().and_then(|b| J::strict(&text_of(&b)));
        let screen = st().settings.get("decor").clone();   // (a picture of yours that the theme has too, your own look opened again say, stays yours)
        if let Some(b) = &brought { let l = J::Arr(b.arr().iter().cloned().chain(renamed.iter().filter(|r| !b.has_str(&r.1) && !screen.arr().iter().any(|d| d.get("t").str() == "pic" && d.get("file").str() == r.1)).map(|r| J::Str(r.1.clone()))).collect()); if !write_safe(&data("theme-pics.json"), l.js()) { return no_room(); } }
        {
            let mut h = st();
            // a theme that brings its own background (a picture, or none): your video, slideshow and layers would play over it, so they go ("Put my old look back" has them)
            if video.is_some() || !matches!(wall, look::Wall::Keep) { h.settings.put("slideDir", J::s("")); h.settings.put("wallLayers", J::Arr(vec![])); if video.is_none() { h.settings.put("wallVideo", J::s("")); } }
            if !set.has("wallFit") && h.settings.get("wallFit").str() == "pixel" && (video.is_some() || !matches!(wall, look::Wall::Keep)) { h.settings.put("wallFit", J::s("fill")); } // (a pixel art theme's hard edges are not for the next theme's photo)
            if !set.has("wallVivid") && (video.is_some() || !matches!(wall, look::Wall::Keep) || !set.get("wallRings").str().is_empty() || !set.get("wallInk").str().is_empty() || !set.get("wallLive").str().is_empty()) { h.settings.put("wallVivid", J::Num(100.0)); } // (nor the last background's vibrancy)
            if !set.has("wallAscii") && (video.is_some() || !matches!(wall, look::Wall::Keep) || !set.get("wallRings").str().is_empty() || !set.get("wallInk").str().is_empty() || !set.get("wallLive").str().is_empty()) { h.settings.put("wallAscii", J::s("")); } // (a theme with a background of its own is not drawn in letters unless it says so)
            if !set.has("wallInk") && (video.is_some() || !matches!(wall, look::Wall::Keep) || matches!(set.get("wallRings").str(), "silk" | "chrome") || !set.get("wallLive").str().is_empty()) { h.settings.put("wallInk", J::s("")); } // (your moving ink too)
            if !set.has("wallLive") && (video.is_some() || !matches!(wall, look::Wall::Keep) || matches!(set.get("wallRings").str(), "silk" | "chrome") || !set.get("wallInk").str().is_empty()) { h.settings.put("wallLive", J::s("")); } // (and your live wallpaper)
            if let Some(v) = video { h.settings.put("wallVideo", J::Str(v)); }
            for (k, v) in set.obj() {
                match k.as_str() {
                    "wallRings" if v.str().is_empty() && h.settings.get(k).str() == "bars" => {}   // (the circle of bars goes on any background: a theme without rings leaves it on)
                    "looks" => { let l = look::swap_looks(h.settings.get("beta"), v); h.settings.put("beta", l); }
                    "decor" => { let mine = own_pics(v, h.settings.get("decor"), &kept, brought.as_ref()); let d = look::clean_decor(&J::Arr(v.arr().iter().cloned().chain(mine).collect()), &fonts); h.settings.put("decor", d); }   // (your own pictures stay)
                    _ => h.settings.put(k, v.clone()),
                }
            }
            match wall {
                look::Wall::Keep => {}
                look::Wall::Remove => h.settings.put("wallpaper", J::s("")),
                look::Wall::Picture(t, _) => { h.settings.put("wallpaper", J::Str(t)); h.settings.put("wallpaperV", J::Num(now_ms() as f64)); }
            }
            if set.has("style") || set.has("layout") { h.settings.put("shuffle", J::s("")); }   // (Shuffle favourites would keep drawing its own pick over the theme's; "Put my old look back" turns it on again)
        }
        return settings::send_settings();
    }

    // ---- Edit look's own files: pictures you added (data\decor) and your fonts (data\fonts) (was routes\decor.js) ----
    // duskscape.exe sends the file's bytes (it showed Windows' file picker); each is checked by its first bytes and size, and
    // saved under a name made here, so nothing typed ever becomes a path.
    if post && url == "/decor/picture" {
        let Some(sig) = look::picture_sig(&req.ctype) else { return send(415, "text/plain", "not a picture") };
        let buf = body!(8 << 20);
        if !buf.starts_with(sig) { return send(415, "text/plain", "not a picture"); }
        let dir = data("decor");
        let _ = std::fs::create_dir_all(&dir);
        let mut old = names(&dir).unwrap_or_default();
        old.retain(|f| !f.contains(".tmp"));   // (a save in progress is not a picture)
        if old.len() >= 60 { let kept = old_look().unwrap_or(J::Null); let now = st().settings.clone(); let fresh = |f: &str| std::fs::metadata(join(&[&dir, f])).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() < 60); let saved: Vec<String> = presets().iter().flat_map(|p| look::pics_used(p.1.get("look"))).collect(); for f in look::pics_unused(&old, &now, &kept, fresh).into_iter().filter(|f| !saved.contains(f)) { let _ = std::fs::remove_file(join(&[&dir, &f])); } old = names(&dir).unwrap_or_default(); old.retain(|f| !f.contains(".tmp")); }   // (pictures of things since deleted)
        if old.len() >= 60 { return send(413, "text/plain", "too many pictures"); }
        let name = format!("{}.{}", md5_10(buf), look::type_ext(&req.ctype));
        if !write_safe(&join(&[&dir, &name]), buf) { return send(500, "text/plain", "could not save"); }
        return json(obj(vec![("file", J::Str(name))]).js());
    }
    if let Some(f) = url.strip_prefix("/decor/").filter(|_| get) {
        if !look::decor_file(f) { return none(); }
        return file(&join(&[&data("decor"), f]), look::ext_type(f));
    }
    if let Some(name) = url.strip_prefix("/fonts/add?name=").filter(|_| post) {            // a .ttf or .otf, with the family name duskscape.exe read from it
        let name = name.to_string();
        if !look::font_name(&name) { return send(400, "text/plain", "bad name"); }
        let buf = body!(10 << 20);
        let Some(ext) = look::font_ext(buf) else { return send(415, "text/plain", "not a font") };
        let file = format!("{}.{ext}", md5_10(buf));
        if st().settings.get("fonts").arr().iter().filter(|f| f.get("file").str() != file).count() >= 30 { return send(413, "text/plain", "too many fonts"); }
        let _ = std::fs::create_dir_all(data("fonts"));
        if !write_safe(&join(&[&data("fonts"), &file]), buf) { return send(500, "text/plain", "could not save"); }   // the file first, no lock held; the list entry after
        {
            let mut h = st();
            // (by its file, not its name: Regular and Bold are two files of one name, and both stay)
            let mut fonts: Vec<J> = h.settings.get("fonts").arr().iter().filter(|f| f.get("file").str() != file).cloned().collect();
            fonts.push(obj(vec![("file", J::Str(file)), ("name", J::Str(name))]));
            h.settings.put("fonts", J::Arr(fonts));
        }
        return settings::send_settings();
    }
    if let Some(f) = url.strip_prefix("/fonts/remove/").filter(|_| post) {
        {
            let mut h = st();
            let Some(font) = h.settings.get("fonts").arr().iter().find(|o| o.get("file").is_str() && o.get("file").str() == f).cloned() else { return unknown() };
            let l = settings::list_of(h.settings.get("fonts"), |o| *o != font); let more = l.arr().iter().any(|o| o.get("name") == font.get("name")); h.settings.put("fonts", l);
            if !more && h.settings.get("fontAll") == font.get("name") { h.settings.put("fontAll", J::s("")); }   // (more: another file of that font, its Bold say, is still here)
            let _ = std::fs::remove_file(join(&[&data("fonts"), f]));
        }
        return settings::send_settings();
    }
    if let Some(f) = url.strip_prefix("/fonts/").filter(|_| get) {
        if !st().settings.get("fonts").arr().iter().any(|o| o.get("file").is_str() && o.get("file").str() == f) { return none(); }
        return file(&join(&[&data("fonts"), f]), "application/octet-stream");
    }

    // ---- backup: everything that is yours as one .duskscapebackup file, and putting one back (backup.rs) (was routes\backup.js) ----
    if get && url == "/backup" { let snap = backup::snap(&st()); return match backup::make_from(&snap) { Some(b) => long(b, 0), None => send(500, "text/plain", "could not read") }; }   // (the lock is let go before the slow reads)   // the file's text; duskscape.exe saves it where the person chose
    if post && url == "/backup/restore" {   // a backup file's text: every part checked, what you have now kept aside, then replaced
        let _ = body!(backup::BACKUP_MAX); let b = std::mem::take(&mut req.body);
        let apps = st().start_apps.clone();
        let j = parsed(&b); drop(b);   // (the text goes before the pictures are taken out of it)
        return match j.and_then(|j| backup::clean(&j, &apps)) {
            Ok(c) => { let skipped = c.skipped; let snap = backup::snap(&st()); let (keep, prev) = (data("backup-before-restore.duskscapebackup"), data("backup-before-restore.prev.duskscapebackup")); if exists(&keep) { let _ = std::fs::remove_file(&prev); let _ = std::fs::rename(&keep, &prev); } if !backup::make_from(&snap).is_some_and(|b| write_safe_by(&keep, true, |f| b.write_to(f, 0).is_ok())) { return bad("a copy of what you have now could not be saved first, so nothing was changed (is the disk full?)".into()); }
                let Some(whole) = backup::apply(&mut st(), c) else { return bad("its tiles could not be written, so nothing was changed (is the disk full?)".into()) };
                json(obj(vec![("ok", J::Bool(true)), ("partial", J::Bool(!whole)), ("skipped", J::Num(skipped as f64))]).js()) }
            Err(why) => bad(why),
        };
    }

    // ---- cleanup scans (was routes\scans.js) ----
    if get && url == "/scan/roots" { return json(J::Arr(system::scan_roots().iter().map(|r| obj(vec![("name", J::s(&r.0))])).collect()).js()); }
    if post && url == "/scan/cancel" { system::scan_cancel(); return empty(); }
    if get && url == "/scan/progress" { return json(format!("{{\"files\":{}}}", WALKED.load(Relaxed))); }
    if let Some(p) = after(url, "/scan/").filter(|p| post && p.len() == 2 && (p[0] == "big" || p[0] == "dupes") && (p[1] == "pc" || digits(p[1]))) {
        let pc = p[1] == "pc";
        let Some((root_name, root)) = (if pc { Some(("Whole PC".to_string(), String::new())) } else { p[1].parse::<usize>().ok().and_then(|i| system::scan_roots().into_iter().nth(i)) }).filter(|_| !pc || p[0] == "dupes") else { return unknown() };
        WALKED.store(0, Relaxed);
        let scan = system::scan_start();   // taken before the drives are listed, so a cancel at that moment still counts
        // (path, bytes, the group of same files it is in and how many they are)
        let files: Vec<(String, u64, Option<(usize, usize)>)> = if p[0] == "big" { system::biggest(&root, scan).into_iter().map(|f| (f.0, f.1, None)).collect() } else {
            let drives = if pc { system::local_drives() } else { vec![] };
            if pc && drives.is_empty() { return unknown(); }   // (the drives could not be listed: nothing was scanned, which is not "no duplicates")
            let groups = if pc { system::duplicates(&drives, 1 << 20, true, scan) } else { system::duplicates(&[root.clone()], 4096, false, scan) };   // whole PC: files over 1 MB only
            groups.into_iter().enumerate().flat_map(|(n, g)| { let count = g.1.len(); g.1.into_iter().map(move |f| (f, g.0, Some((n, count)))) }).collect()
        };
        if system::SCAN.load(Relaxed) != scan { return json(obj(vec![("id", J::Num(scan as f64)), ("items", J::Arr(vec![]))]).js()); }   // cancelled, or a newer scan has begun: this list is nobody's
        let items = J::Arr(files.iter().enumerate().map(|(i, f)| {
            let dir = dirname(&f.0);
            let folder = if root.is_empty() { dir.to_string() } else { let rest = dir.get(root.trim_end_matches('\\').len()..).unwrap_or("").trim_start_matches('\\'); if rest.is_empty() { root_name.clone() } else { rest.to_string() } };
            let mut o = obj(vec![("i", J::Num(i as f64)), ("name", J::s(basename(&f.0))), ("folder", J::Str(folder)), ("path", J::s(&f.0)), ("bytes", J::Num(f.1 as f64))]);
            if let Some((group, count)) = f.2 { o.put("group", J::Num(group as f64)); o.put("count", J::Num(count as f64)); }
            o
        }).collect());
        let paths: Vec<(String, Option<usize>)> = files.iter().map(|f| (f.0.clone(), f.2.map(|g| g.0))).collect();
        { let mut h = st(); if system::SCAN.load(Relaxed) == scan { h.scan = (scan, paths); } }   // only the newest scan, and only the one on screen: a whole-PC list can be tens of MB
        return json(obj(vec![("id", J::Num(scan as f64)), ("items", items)]).js());   // (built with the hub let go)
    }
    if let Some(p) = after(url, "/scanitem/").filter(|p| post && p.len() == 3 && digits(p[0]) && digits(p[1]) && (p[2] == "where" || p[2] == "recycle")) {
        // (the file, and the other copies in its group)
        let picked = { let h = st(); Some(&h.scan).filter(|s| Some(s.0) == p[0].parse().ok()).and_then(|s| {
            let i = p[1].parse::<usize>().ok()?; let (f, group) = s.1.get(i)?;
            Some((f.clone(), group.map(|g| s.1.iter().enumerate().filter(|x| x.0 != i && x.1.1 == Some(g)).map(|x| x.1.0.clone()).collect::<Vec<_>>())))
        }) };
        let Some((f, copies)) = picked else { return unknown() };
        if !exists(&f) { return if p[2] == "recycle" { json("{\"gone\":true,\"missing\":true}") } else { unknown() }; }   // (deleted in Explorer since the scan: its row can go)
        if p[2] == "where" { reveal(move || explorer(&format!("/select,{f}"))); return empty(); }
        // to the Recycle Bin, so it can be put back (a file too big for it: Windows asks first). The page asks twice before calling this.
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());   // (one at a time: two quick clicks must not each count the other's file as the copy that stays)
        if copies.is_some_and(|c| !c.iter().any(|x| exists(x))) { return json("{\"last\":true}"); }   // the other copies were deleted elsewhere: this one stays
        let no = crate::jobs::recycle(&f);
        return json(format!("{{\"gone\":{},\"cancelled\":{no}}}", !exists(&f)));
    }

    // ---- first-run setup (was routes\setup.js) ----
    if get && url == "/setup" { return json(system::detect().js()); }
    if post && url == "/setup" {
        let Some(pick) = J::strict(&text_of(body!(100000))).filter(|p| *p != J::Null) else { return send(400, "text/plain", "bad") };
        let want = |k: &str| settings::idx_list(pick.get(k));
        if st().detected.is_none() && ["apps", "games", "folders"].iter().any(|k| !pick.get(k).arr().is_empty()) { return send(409, "text/plain", "open the setup first"); }   // (nothing picked, "Skip for now" while it still looks: that counts as done)
        // a second Finish while icons are still being made would add everything twice
        static SETUP_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        struct Running; impl Drop for Running { fn drop(&mut self) { SETUP_RUNNING.store(false, Relaxed); } }
        if SETUP_RUNNING.swap(true, Relaxed) { return send(409, "text/plain", "setup is already running"); }
        let _running = Running;
        // every choice is a position in the list we detected. Its icon first (search.ps1 makes it), then the tile.
        let has = |list: &str, key: &str, v: &str| st().settings.get(list).arr().iter().any(|x| x.get(key).str() == v);
        let add = |list: &str, item: J| { let mut h = st(); let mut l = h.settings.get(list).arr().to_vec(); l.push(item); h.settings.put(list, J::Arr(l)); };
        let same = |k: &str, n: usize, name: &str| pick.get(k).arr().get(n).is_some_and(|x| x.str() == name); // (the list may have changed since the page read it: the name it saw must still be at that position)
        // ticked and there already: shown again if its tile was hidden (by that tile's own id, as add_game does)
        let back = |had: &str| { let mut h = st(); if h.settings.get("hidden").has_str(had) { let l = settings::list_of(h.settings.get("hidden"), |x| x.str() != had); h.settings.put("hidden", l); } };
        let there = |list: &str, same: &dyn Fn(&J) -> bool| -> Option<String> { let h = st(); let had = h.cfg.get(list).arr().iter().chain(h.settings.get(list).arr()).find(|x| same(x)).map(|x| x.get("id").str().to_string()); had };
        for (n, i) in want("apps").into_iter().enumerate() {
            let Some((name, app_id)) = st().detected.as_ref().and_then(|d| d.apps.get(i).cloned()) else { continue };
            if !same("an", n, &name) { continue; }
            let id = format!("p-{}", md5_10(app_id.as_bytes()));
            if has("pinned", "id", &id) { back(&id); } else { search::icon_for(&format!("shell:AppsFolder\\{app_id}"), &id); add("pinned", obj(vec![("id", J::Str(id)), ("name", J::Str(name)), ("appId", J::Str(app_id))])); }
        }
        for (n, i) in want("games").into_iter().enumerate() {
            let Some(g) = st().detected.as_ref().and_then(|d| d.games.get(i).cloned()) else { continue };
            if !same("gn", n, &g.name) { continue; }
            if let Some(had) = there("games", &|x| x.get("id").str() == g.id || x.get("run").str().to_lowercase() == g.run.to_lowercase()) { back(&had); continue; }
            search::icon_for(g.icon_from.as_deref().unwrap_or(""), &g.id); add("games", obj(vec![("id", J::Str(g.id)), ("name", J::Str(g.name)), ("run", J::Str(g.run))]));
        }
        for (n, i) in want("folders").into_iter().enumerate() {
            let Some((name, run)) = st().detected.as_ref().and_then(|d| d.folders.get(i).cloned()) else { continue };
            if !same("fn", n, &name) { continue; }
            if let Some(had) = there("folders", &|x| expand(x.get("run").str()).to_lowercase() == run.to_lowercase()) { back(&had); continue; }
            add("folders", obj(vec![("id", J::Str(format!("u-{}", md5_10(run.as_bytes())))), ("name", J::Str(name)), ("run", J::Str(run))]));
        }
        if pick.get("desktop").truthy() { super::desktop::import(); }   // (after your picks: what is on Home already is skipped)
        { let mut h = st(); if is_color(pick.get("accent")) { h.settings.put("accent", pick.get("accent").clone()); } if let J::Bool(_) = pick.get("updates") { h.settings.put("updateCheck", pick.get("updates").clone()); }
          if let J::Bool(on) = pick.get("bar") { let mut l = settings::list_of(h.settings.get("extras"), |x| x.str() != "taskbar").arr().to_vec(); if *on { l.push(J::s("taskbar")); } h.settings.put("extras", J::Arr(l)); }   // duskscape.'s own taskbar
          h.settings.put("setupDone", J::Bool(true)); }
        if let J::Bool(_) = pick.get("bar") { forget_look(); }   // (the first run: the look from before its picks is duskscape.'s own, not one to go back to weeks later)
        return settings::send_settings();
    }
    // Games page > "Add a game": the file picked in duskscape.'s own window, { p: path }, joins your games (and Home).
    // Its name: the program's description, else the file's name.
    if post && url == "/game/add" {
        let p = J::strict(&text_of(body!(5000))).map(|j| j.get("p").str().to_string()).unwrap_or_default();
        if ![".exe", ".lnk", ".url"].iter().any(|e| ends_ci(&p, e)) || !on_drive(&p) || !exists(&p) { return json("{\"none\":true}"); }
        let said = if ends_ci(&p, ".exe") { ps(&["-Command", "[Console]::OutputEncoding = [Text.Encoding]::UTF8; (Get-Item -LiteralPath $env:DUSKSCAPE_GAME).VersionInfo.FileDescription"], &[("DUSKSCAPE_GAME", &p)], 15000).1 } else { String::new() };
        let file = basename(&p);
        let name = [js_trim(&said), file.rfind('.').map_or(file, |i| &file[..i]), "Game"].into_iter().find(|n| !n.is_empty()).unwrap_or("Game").to_string();
        return add_game(&p, &name);
    }
    if let Some(id) = url.strip_prefix("/game/remove/").filter(|_| post) { return take_off("games", id); }

    // ---- doing things (was routes\actions.js) ----
    if get && url == "/audio?fresh" { forget("audio"); return json(remembered("audio")); }   // the taskbar's menu: what is true right now
    if get && url == "/audio" { return json(remembered("audio")); }
    if let Some(id) = url.strip_prefix("/audio/").filter(|_| post) { let r = audio(id, false); forget("audio"); return json(r); }
    if let Some(id) = url.strip_prefix("/go/").filter(|_| post) {
        // only listed things can run: (what, its arguments, straight to Explorer)
        let item = { let h = st(); let s = &h.settings; let by_id = |l: &str| s.get(l).arr().iter().find(|x| x.get("id").str() == id).cloned();
            if let Some(pin) = by_id("pinned") { Some((format!("shell:AppsFolder\\{}", pin.get("appId").str()), vec![], false)) }
            else if let Some(mine) = by_id("folders").or_else(|| by_id("games")).or_else(|| by_id("files")) { Some((mine.get("run").str().to_string(), vec![], true)) }
            else { h.items.iter().find(|i| i.get("id").str() == id).map(|i| (i.get("run").str().to_string(), i.get("args").arr().iter().map(|a| a.str().to_string()).collect::<Vec<_>>(), i.get("explorer").truthy())) } };
        let Some((run, args, to_explorer)) = item else { return unknown() };
        if !settings::there(&run) { return send(410, "text/plain", "missing"); }
        reveal(move || launch(&run, &args, to_explorer));
        return send(200, "text/plain", "ok");
    }
    if get && url == "/apps" { system::wait_for_apps(15); return json(J::Arr(st().start_apps.iter().map(|a| J::s(&a.0)).collect()).js()); }
    if let Some(n) = url.strip_prefix("/app/").filter(|_| post) {
        let Some(app_id) = js_index(n).and_then(|i| st().start_apps.get(i).map(|a| a.1.clone())) else { return unknown() };   // by position in our own list, never a typed-in command
        reveal(move || explorer(&format!("shell:AppsFolder\\{app_id}")));
        return send(200, "text/plain", "ok");
    }
    // Closing on purpose: the keyboard's lights and Windows' taskbar go back, then duskscape. ends (and is not started again).
    if post && url == "/quit" { quit(); return send(200, "text/plain", "bye"); }
    none()
}

// "New folder", then "New folder (2)"... as Windows names them; never one that is already there
fn new_folder(dir: &str) -> Option<String> {
    for n in 1..1000 {
        let f = if n == 1 { format!("{dir}\\New folder") } else { format!("{dir}\\New folder ({n})") };
        match std::fs::create_dir(&f) { Ok(()) => return Some(f), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(_) => return None }
    }
    None
}
#[cfg(test)]
#[test]
fn a_changed_program_gets_a_new_icon() {
    let f = std::env::temp_dir().join(format!("duskscape-iconkey-{}", std::process::id()));
    let p = f.to_str().unwrap();
    std::fs::write(&f, "a").unwrap(); let one = icon_key(p);
    std::fs::write(&f, "ab").unwrap(); let two = icon_key(p);
    let _ = std::fs::remove_file(&f);
    assert_ne!(one, two);
}
#[test]
fn new_folder_never_reuses_one() {
    let d = std::env::temp_dir().join(format!("duskscape-nf-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
    let d = d.to_string_lossy().to_string();
    assert!(new_folder(&d).unwrap().ends_with("\\New folder") && new_folder(&d).unwrap().ends_with("\\New folder (2)"));
    assert!(new_folder(&format!("{d}\\gone")).is_none());
    std::fs::remove_dir_all(&d).unwrap();
}
