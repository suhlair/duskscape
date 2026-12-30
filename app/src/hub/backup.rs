// ---- backup: everything that makes this duskscape. yours, as one .duskscapebackup file (Settings > General) ----
// Inside: every setting (settings.json: colours, tiles, order, hidden, pins, Edit-look styles, widgets...), your own list
// of apps, games, folders and menus (config\apps.json), the notes, the to-do list, the game covers you chose, your
// tiles' icons, the wallpaper, duskscape.'s own playtime count (data\playtime.json), and what Edit look added as files: the pictures in use
// (data\decor) and your fonts (data\fonts). Not inside: your presets (data\presets), a background video or slideshow (only where it is), pictures nothing uses, caches (other icons, Steam's
// art), the now-playing cover, logs, the tweaks' undo list, and nothing of Spotify's.
// (Was hub\backup.js in the old Node hub; see the tag before-onehub.)
use super::util::*;
use super::{config_file, data, games, look, settings, system, Hub};
use crate::json::J;

pub const BACKUP_MAX: usize = 96 << 20;
const COVER_MAX: usize = 15 << 20;   // (what POST /cover/... takes)
const WALL_MAX: usize = 30 << 20;    // (what POST /wallpaper takes)
const ICON_MAX: usize = 2 << 20;
const PICS_MAX: usize = 5000;        // covers, or icons
// what a cover or an icon must be: make_from leaves out (and counts) what clean would refuse, so one damaged picture can't make the whole backup useless
fn cover_ok(b: &[u8]) -> bool { b.len() <= COVER_MAX && games::pic_type(b).is_some() }
fn icon_ok(b: &[u8]) -> bool { b.len() <= ICON_MAX && games::pic_type(b) == Some("image/png") }
// Edit look's files, held to what an upload is held to (routes.rs): 60 pictures of 8 MB, 30 fonts of 10 MB, and this much together
const DECOR_TOTAL: usize = 40 << 20;

// What make_from needs out of the hub, copied under the lock so the slow file reads and encoding run without it.
pub struct Snap { settings: J, cfg: J, played: J, tiles: Vec<String> }
pub fn snap(h: &Hub) -> Snap {
    let s = &h.settings;
    let tiles = h.items.iter().chain(s.get("pinned").arr()).chain(s.get("games").arr()).chain(s.get("folders").arr()).chain(s.get("files").arr()).map(|i| i.get("id").str().to_string()).collect();
    Snap { settings: s.clone(), cfg: h.cfg.clone(), played: h.games.played.clone(), tiles }
}
// None: your notes or to-dos can't be read right now (a backup without them would look whole)
pub fn make_from(h: &Snap) -> Option<J> {
    // the pictures in a folder, by id (the file's name without ".png"), as base64 (J::File: looked at one by one here, read again as the backup is written)
    let s = &h.settings;
    let tiles = &h.tiles;
    // the wallpaper, Edit look's pictures and fonts first (they have their own caps); covers and icons get what is left
    let mut room = DECOR_TOTAL;   // (files over the caps are left out, as clean() would refuse them, and counted)
    let left_out = std::cell::Cell::new(0usize);
    let mut files = |dir: String, names: Vec<String>, ok: &dyn Fn(&str, &[u8]) -> bool, max: usize, n: usize| {
        let mut out = J::Obj(vec![]);
        for f in names { match std::fs::read(join(&[&dir, &f])) {
            Ok(buf) if out.obj().len() < n && buf.len() <= max.min(room) && ok(&f, &buf) => { room -= buf.len(); out.put(&f, J::file(&join(&[&dir, &f]))); }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}   // (gone from this PC too)
            _ => left_out.set(left_out.get() + 1) } }
        out
    };
    let (pics, fonts) = (files(data("decor"), look::pics_used(s), &look::decor_bytes_ok, 8 << 20, 60), files(data("fonts"), s.get("fonts").arr().iter().map(|f| f.get("file").str().to_string()).collect(), &look::font_bytes_ok, 10 << 20, 30));
    let mut used = (DECOR_TOTAL - room) / 3 * 4;   // (base64 is a third bigger than the files)
    // the wallpaper, and the other monitors' own picture ("Their own picture")
    let mut wall_of = |key: &str, file: &str| if s.get(key).truthy() { std::fs::metadata(data(file)).ok().map(|m| m.len() as usize).filter(|n| *n <= WALL_MAX && used + n.div_ceil(3) * 4 <= BACKUP_MAX - (8 << 20) && look::picture_sig(s.get(key).str()).is_some_and(|sig| top(&data(file)).starts_with(sig))).map(|n| { used += n.div_ceil(3) * 4; obj(vec![("type", s.get(key).clone()), ("data", J::file(&data(file)))]) }) } else { None };
    let (wall, wall2) = (wall_of("wallpaper", "wallpaper.img"), wall_of("wallpaper2", "wallpaper2.img"));
    let own = |k: &str| ["videos", "presets"].iter().any(|d| s.get(k).str().starts_with(&format!("{}\\", data(d))));   // (a theme's background video is duskscape.'s own file and never goes in: counted, or nobody would know)
    left_out.set(left_out.get() + [s.get("wallpaper").truthy() && wall.is_none(), s.get("wallpaper2").truthy() && wall2.is_none(), own("wallVideo"), own("wallVideo2")].into_iter().filter(|x| *x).count());
    let room_left = std::cell::Cell::new(BACKUP_MAX.saturating_sub((8 << 20) + used));   // (pictures that would push the file past what a restore takes are left out, and counted)
    let pictures = |dir: String, keep: &dyn Fn(&str) -> bool, ok: &dyn Fn(&[u8]) -> bool| {
        let mut out = J::Obj(vec![]);
        for f in names(&dir).unwrap_or_default() { let id = f.strip_suffix(".png").unwrap_or(&f); if keep(id) { match std::fs::read(join(&[&dir, &f])) { Ok(b) => { if !is_id80(id) || !ok(&b) || out.obj().len() >= PICS_MAX { left_out.set(left_out.get() + 1); continue; } let n = b.len().div_ceil(3) * 4; if n > room_left.get() { left_out.set(left_out.get() + 1); continue; } room_left.set(room_left.get() - n); out.put(id, J::file(&join(&[&dir, &f]))) } Err(_) => continue } } }
        out
    };
    let mut b = obj(vec![("duskscapeBackup", J::Num(1.0)), ("made", J::Str(iso_now())), ("settings", s.clone()), ("apps", h.cfg.clone()), ("notes", J::Str(read_mine(&data("notes.txt"))?)),
        ("todo", system::read_todo()?), ("covers", pictures(data("covers"), &is_id, &cover_ok)), ("icons", pictures(data("icons"), &|id| tiles.iter().any(|t| t == id), &icon_ok)), ("playtime", h.played.clone())]);
    for (k, v) in [("decor", pics), ("fonts", fonts)] { if !v.obj().is_empty() { b.put(k, v); } }   // (a backup without them is just as good)
    if let Some(w) = wall { b.put("wallpaper", w); }
    if let Some(w) = wall2 { b.put("wallpaper2", w); }
    if left_out.get() > 0 { b.put("leftOut", J::Num(left_out.get() as f64)); }   // (how many pictures, fonts, covers or icons did not fit or are damaged, and a theme's video; the last field: "Back up everything" reads it off the end of the file)
    Some(b)
}

// What clean() answers: everything in a backup file, checked, ready for apply().
pub struct Clean { settings: J, mine: J, apps: J, notes: String, todo: J, covers: Vec<(String, Vec<u8>)>, icons: Vec<(String, Vec<u8>)>, decor: Vec<(String, Vec<u8>)>, font_files: Vec<(String, Vec<u8>)>, fonts: Vec<J>, wallpaper: Option<(String, Vec<u8>)>, wallpaper2: Option<(String, Vec<u8>)>, playtime: J, pub skipped: usize }
// b: the parsed file. Answers everything in it, checked; or a plain-English reason and nothing is changed. The settings
// themselves go through the same list POST /settings uses (settings::apply); the lists only other routes may write
// (tiles, pins) are checked here the way those routes check them. Anything that would be opened must be on this PC:
// what is not is left out and counted (skipped), so a file can't add a path the hub would not have taken from its own pickers.
pub fn clean(b: &J, start_apps: &[(String, String)]) -> Result<Clean, String> {
    if !b.is_obj() || !b.marked("Backup") { return Err("it is not a duskscape. backup (it needs \"duskscapeBackup\": 1)".into()); }
    let only = |o: &J, known: &[&str], what: &str| match o.obj().iter().find(|f| !known.contains(&f.0.as_str())) { Some((extra, _)) => Err(format!("\"{extra}\" is not something {what} holds")), None => Ok(()) };
    only(b, &["duskscapeBackup", "perchBackup", "made", "settings", "apps", "notes", "todo", "covers", "icons", "decor", "fonts", "wallpaper", "wallpaper2", "playtime", "leftOut"], "a backup")?;
    let an_obj = |v: &J, k: &str| if v.is_obj() { Ok(()) } else { Err(format!("\"{k}\" must be an object")) };
    let list = |o: &J, key: &str, k: &str| -> Result<Vec<J>, String> { if !o.has(key) { Ok(vec![]) } else if o.get(key).is_arr() && o.get(key).arr().len() <= 5000 { Ok(o.get(key).arr().to_vec()) } else { Err(format!("\"{k}\" must be a list (5000 at most)")) } };
    let text = |v: &J, max: usize| v.is_str() && js_len(v.str()) <= max && !has_ctrl(v.str());
    let id = |v: &J| v.is_str() && is_id80(v.str());
    let mut skipped = 0;
    // one thing in a list: only these fields, each of the right kind
    let field = |f: &str, v: &J| match f {
        "id" | "do" => id(v), "name" | "run" | "appId" | "exe" | "icon" => text(v, 600), "sub" => text(v, 200),
        "args" => v.is_arr() && v.arr().len() <= 20 && v.arr().iter().all(|x| text(x, 600)), "explorer" => matches!(v, J::Bool(_)), _ => false,
    };
    let things = |o: &J, key: &str, k: &str, may: &[&str], must: &[&str]| -> Result<Vec<J>, String> {
        let l = list(o, key, k)?;
        for i in &l {
            an_obj(i, k)?; only(i, may, &format!("\"{k}\""))?;
            if let Some(f) = must.iter().find(|f| !i.has(f)) { return Err(format!("everything in \"{k}\" needs \"{f}\"")); }
            if let Some((f, _)) = i.obj().iter().find(|(f, v)| !field(f, v)) { return Err(format!("\"{k}\" has a \"{f}\" that can't be used")); }
        }
        Ok(l)
    };
    let s = b.get("settings");
    an_obj(s, "settings")?;
    let mut here = |ok: bool| { if !ok { skipped += 1; } ok };
    let str_of = |i: &J, k: &str| i.get(k).str().to_string();
    // Start-menu tiles: only apps Windows lists on this PC, under the id POST /pin gives them
    let pinned_in = things(s, "pinned", "settings.pinned", &["id", "name", "appId"], &["name", "appId"])?;
    if start_apps.is_empty() && !pinned_in.is_empty() { return Err("The Start-menu list isn't read yet: try again in a moment.".into()); }   // (else every pinned app would be dropped)
    let pinned: Vec<J> = pinned_in.into_iter().filter(|p| here(start_apps.iter().any(|a| a.1 == p.get("appId").str())))
        .map(|p| obj(vec![("id", J::Str(format!("p-{}", md5_10(p.get("appId").str().as_bytes())))), ("name", p.get("name").clone()), ("appId", p.get("appId").clone())])).collect();
    // your folders: a folder that is there (POST /folder/add); your games: a file that is there, or a Steam game (POST /game/add, the setup)
    let folders: Vec<J> = things(s, "folders", "settings.folders", &["id", "name", "run"], &["name", "run"])?.into_iter().filter(|f| here(on_drive(f.get("run").str()) && is_dir(f.get("run").str())))
        .map(|f| obj(vec![("id", J::Str(format!("u-{}", md5_10(f.get("run").str().as_bytes())))), ("name", f.get("name").clone()), ("run", f.get("run").clone())])).collect();
    let games: Vec<J> = things(s, "games", "settings.games", &["id", "name", "run"], &["id", "name", "run"])?.into_iter().filter(|g| { let r = str_of(g, "run"); here(games::steam_link(&r).is_some() || (on_drive(&r) && exists(&r))) })
        .map(|g| obj(vec![("id", g.get("id").clone()), ("name", J::Str(js_slice(g.get("name").str(), 60))), ("run", g.get("run").clone())])).collect();
    // desktop files and folders (POST /desktop/import): still there
    let files: Vec<J> = things(s, "files", "settings.files", &["id", "name", "run"], &["name", "run"])?.into_iter().filter(|f| here(on_drive(f.get("run").str()) && exists(f.get("run").str())))
        .map(|f| obj(vec![("id", J::Str(format!("f-{}", md5_10(f.get("run").str().to_lowercase().as_bytes())))), ("name", f.get("name").clone()), ("run", f.get("run").clone())])).collect();
    // programs pinned to duskscape.'s taskbar: an .exe that is there (POST /barpin/add)
    let bar_pins: Vec<J> = things(s, "barPins", "settings.barPins", &["name", "exe"], &["exe"])?.into_iter().filter(|p| { let e = str_of(p, "exe"); here(on_drive(&e) && ends_ci(&e, ".exe") && exists(&e)) })
        .map(|p| { let e = p.get("exe").str(); obj(vec![("name", J::s(&basename(e)[..basename(e).len() - 4])), ("exe", J::s(e))]) }).collect();
    let mut mine = obj(vec![("pinned", J::Arr(pinned)), ("folders", J::Arr(folders)), ("games", J::Arr(games)), ("files", J::Arr(files)), ("barPins", J::Arr(bar_pins)), ("setupDone", J::Bool(*s.get("setupDone") != J::Bool(false)))]);
    for k in ["barHidden", "barOrder"] {   // (only ever compared with Windows' own pins)
        let l = list(s, k, &format!("settings.{k}"))?;
        if l.iter().any(|x| !text(x, 600)) { return Err(format!("\"settings.{k}\" must be a list of shortcut paths")); }
        mine.put(k, J::Arr(l.iter().map(|x| J::Str(x.str().to_lowercase())).collect()));
    }
    // config\apps.json: the same shape, and only what is on this PC (or a link, as the hub has it)
    let a = b.get("apps");
    an_obj(a, "apps")?; only(a, &["apps", "games", "folders", "tools", "menus"], "\"apps\"")?;
    // (a restored link is only one of the kinds apps.default.json uses: not file:// or any other word://)
    // (...or one your own tiles already have, such as an Epic game's)
    let now = read_text(&config_file()).and_then(|t| J::strict(&t)).unwrap_or(J::Null);   // the tiles you have now: only their own args may come back
    let yours = |run: &str| ["apps", "games", "folders", "tools"].iter().any(|k| now.get(k).arr().iter().any(|i| i.get("run").str() == run));
    let mut on_pc = |run: &str| here(if is_link(run) { yours(run) || ["steam://", "shell:", "ms-settings:"].iter().any(|p| run.starts_with(p)) } else { on_drive(&expand(run)) && settings::there(&expand(run)) });   // (on_drive: a \\server\share path would make exists() contact that server)
    let mut apps = J::Obj(vec![]);
    for k in ["apps", "games", "folders", "tools"] { let l = things(a, k, &format!("apps.{k}"), &["id", "name", "run", "args", "icon", "sub", "explorer"], &["id", "name", "run"])?; apps.put(k, J::Arr(l.into_iter().filter(|i| on_pc(i.get("run").str())).map(|i| keep_args(&now, i)).collect())); }
    let mut menus = J::Obj(vec![]);
    if a.has("menus") {
        an_obj(a.get("menus"), "apps.menus")?;
        for (k, _) in a.get("menus").obj() {
            if !(1..=30).contains(&k.len()) || !k.chars().all(word) { return Err("\"apps.menus\" has a name that can't be used".into()); }
            let l = things(a.get("menus"), k, &format!("apps.menus.{k}"), &["name", "do", "run"], &["name"])?;
            menus.put(k, J::Arr(l.into_iter().filter(|m| !m.has("run") || on_pc(m.get("run").str())).collect()));
        }
    }
    apps.put("menus", menus);
    if b.has("notes") && (!b.get("notes").is_str() || b.get("notes").str().len() > 200000) { return Err("\"notes\" must be text (200,000 letters at most)".into()); }
    let todo = if b.has("todo") { system::clean_todo(b.get("todo")).ok_or("\"todo\" must be a list")? } else { J::Arr(vec![]) };
    let pictures = |key: &str, ok: &dyn Fn(&[u8]) -> bool| -> Result<Vec<(String, Vec<u8>)>, String> {
        if b.has(key) { an_obj(b.get(key), key)?; }
        b.get(key).obj().iter().enumerate().map(|(n, (name, pic))| {
            if n >= PICS_MAX || !is_id80(name) || !pic.is_str() { return Err(format!("\"{key}\" must be pictures by id (5000 at most)")); }
            let buf = unb64(pic.str());
            if !ok(&buf) { return Err(format!("\"{key}\" has something that is not a picture, or is too big")); }
            Ok((name.clone(), buf))
        }).collect()
    };
    let (covers, icons) = (pictures("covers", &cover_ok)?, pictures("icons", &icon_ok)?);
    // Edit look's files: each one checked as an upload is; one that is not right is left out and counted, never a reason to refuse the file
    let mut room = DECOR_TOTAL;
    let mut files = |key: &str, ok: &dyn Fn(&str, &[u8]) -> bool, max: usize, n: usize| -> Vec<(String, Vec<u8>)> {
        let mut out = vec![];
        if !b.get(key).is_obj() { if b.has(key) { skipped += 1; } return out; }
        for (name, v) in b.get(key).obj() {
            let buf = if v.is_str() { unb64(v.str()) } else { vec![] };
            if out.len() < n && !buf.is_empty() && buf.len() <= max.min(room) && ok(name, &buf) { room -= buf.len(); out.push((name.clone(), buf)); } else { skipped += 1; }
        }
        out
    };
    let decor = files("decor", &look::decor_bytes_ok, 8 << 20, 60);
    let mut font_files = files("fonts", &look::font_bytes_ok, 10 << 20, 30);
    // settings.fonts names them (the family name duskscape.exe read); only the ones whose file came with the backup stay
    let fonts: Vec<J> = s.get("fonts").arr().iter().filter(|f| f.get("file").is_str() && look::font_name(f.get("name").str()) && f.get("name").is_str() && font_files.iter().any(|x| x.0 == f.get("file").str())).take(30)
        .map(|f| obj(vec![("file", f.get("file").clone()), ("name", f.get("name").clone())])).collect();
    font_files.retain(|x| fonts.iter().any(|f| f.get("file").str() == x.0));
    let w = b.get("wallpaper");
    let wallpaper = if *w == J::Null || (w.is_str() && w.str().is_empty()) { None } else { Some(look::clean_wallpaper(w, WALL_MAX)?) };
    let w = b.get("wallpaper2");
    let wallpaper2 = if *w == J::Null || (w.is_str() && w.str().is_empty()) { None } else { Some(look::clean_wallpaper(w, WALL_MAX)?) };
    // the background's video and slideshow paths: only on a drive of this PC, as the tiles above (a \\server\share one would make Windows contact that server), and only what is there
    let mut set = s.clone();
    for k in ["wallVideo", "slideDir", "wallVideo2", "slideDir2"] { let p = set.get(k).str(); if !p.is_empty() && !(on_drive(p) && exists(p)) { set.put(k, J::s("")); skipped += 1; } }
    Ok(Clean { settings: set, mine, apps, notes: b.get("notes").str().to_string(), todo, covers, icons, decor, font_files, fonts, wallpaper, wallpaper2, playtime: games::clean_played(b.get("playtime")), skipped })   // (playtime: only its own three numbers per game)
}
// a tile's args (what it is run with) are kept only if a tile with the same run and the same args is in `now` (config\apps.json) already
fn keep_args(now: &J, tile: J) -> J {
    if !tile.has("args") { return tile; }
    let same = ["apps", "games", "folders", "tools"].iter().flat_map(|k| now.get(k).arr().iter()).any(|t| t.get("run") == tile.get("run") && t.get("args") == tile.get("args"));
    if same { tile } else { J::Obj(tile.obj().iter().filter(|f| f.0 != "args").cloned().collect()) }
}
// c: what clean() answered. The caller has saved what you have now first (data\backup-before-restore.duskscapebackup: restore that
// to undo, written with no lock held); then everything is replaced. None (and nothing touched) if config\apps.json can not be written; else whether every file was.
pub fn apply(h: &mut Hub, c: Clean) -> Option<bool> {
    let mut wrote = true;
    if !write_safe(&config_file(), c.apps.pretty(2)) { return None; }   // (first: if it fails nothing else has changed)
    // Edit look's files first, added and never removed (what you have stays): the settings below only keep a picture that is there and a font that is listed
    if !c.decor.is_empty() { let _ = std::fs::create_dir_all(data("decor")); }
    for (f, buf) in &c.decor { let p = join(&[&data("decor"), f]); if !exists(&p) { wrote &= write_safe(&p, buf); } }
    if !c.fonts.is_empty() {
        let mut fonts: Vec<J> = h.settings.get("fonts").arr().iter().filter(|f| !c.fonts.iter().any(|n| n.get("file") == f.get("file"))).chain(c.fonts.iter()).take(30).cloned().collect();   // (by file, as POST /fonts/add does: Regular and Bold have one name)
        fonts.retain(|f| c.font_files.iter().any(|x| x.0 == f.get("file").str()) || exists(&join(&[&data("fonts"), f.get("file").str()])));
        let _ = std::fs::create_dir_all(data("fonts"));
        for (f, buf) in &c.font_files { if fonts.iter().any(|x| x.get("file").str() == f) { wrote &= write_safe(&join(&[&data("fonts"), f]), buf); } }
        h.settings.put("fonts", J::Arr(fonts));
    }
    wrote &= write_safe(&data("notes.txt"), &c.notes) & write_safe(&data("todo.json"), c.todo.js());   // (files first, then settings: a failure above leaves the settings as they were)
    // the backup's covers are added to the ones you have, never in place of them: a backup may have left some out (leftOut), and a cover of another game hurts nothing
    let _ = std::fs::create_dir_all(data("covers"));
    if !c.covers.iter().fold(true, |ok, (id, buf)| write_safe(&join(&[&data("covers"), id]), buf) & ok) { wrote = false; }
    settings::apply(h, &c.settings.clone().set("reset", J::Bool(true)));   // from the defaults, so nothing of the old settings stays
    for k in ["shotMerged", "profilesMade", "leagueGame"] { h.settings.put(k, J::Bool(c.settings.get(k).truthy())); }   // (an old backup's one-time upgrades are still to do: settings::load does them at the next start)
    for (k, v) in c.mine.obj() { h.settings.put(k, v.clone()); }
    for (k, v) in c.apps.obj() { h.cfg.put(k, v.clone()); }
    h.items = settings::list_items(&h.cfg);
    for (id, buf) in &c.icons { wrote &= write_safe(&super::icon(id), buf); }
    h.games.played = c.playtime; games::save_played(&h.games.played);
    if let Some((_, buf)) = &c.wallpaper { wrote &= write_safe(&data("wallpaper.img"), buf); }
    h.settings.put("wallpaper", J::Str(c.wallpaper.map(|w| w.0).unwrap_or_default())); h.settings.put("wallpaperV", J::Num(now_ms() as f64));
    if let Some((_, buf)) = &c.wallpaper2 { wrote &= write_safe(&data("wallpaper2.img"), buf); }
    h.settings.put("wallpaper2", J::Str(c.wallpaper2.map(|w| w.0).unwrap_or_default())); h.settings.put("wallpaper2V", J::Num(now_ms() as f64));
    settings::settle(&mut h.settings); h.save_settings();   // (also tells duskscape.'s windows to look again)
    Some(wrote)   // (false: a file of it could not be written; the rest is restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    // the checks the old Node hub's cleanBackup had, kept here
    #[test]
    fn backup_files() {
        let (exe, tmp) = (std::env::current_exe().unwrap().to_string_lossy().replace('\\', "\\\\"), std::env::temp_dir().to_string_lossy().trim_end_matches('\\').replace('\\', "\\\\"));
        let apps = [("Test".to_string(), "Test.App_1234!App".to_string())];
        let good = format!(r##"{{"duskscapeBackup":1,"made":"x","settings":{{"accent":"#3b82f6","pinned":[{{"id":"p-x","name":"Test","appId":"Test.App_1234!App"}}],"folders":[{{"id":"u-x","name":"Temp","run":"{tmp}"}}],
            "games":[{{"id":"g-cs2","name":"CS2","run":"steam://rungameid/730"}}],"files":[{{"id":"f-x","name":"A file","run":"{exe}"}}],"barPins":[{{"name":"x","exe":"{exe}"}}],"barHidden":["C:\\A.LNK"],"barOrder":[]}},
            "apps":{{"apps":[{{"id":"me1","name":"Me","run":"{exe}","args":["--version"]}}],"games":[{{"id":"g1","name":"G","run":"steam://rungameid/1"}}],"folders":[],"tools":[],"menus":{{"taskbar":[{{"name":"Show duskscape.","do":"front"}},{{"name":"-"}},{{"name":"Me","run":"{exe}"}}]}}}},
            "notes":"hello","todo":[{{"t":"a","d":true}}],"covers":{{"g-cs2":"{PNG}"}},"icons":{{"me1":"{PNG}"}},"wallpaper":{{"type":"image/png","data":"{PNG}"}},"playtime":{{"g-a":{{"minutes":5,"lastPlayed":1,"firstTracked":1,"x":1}}}}}}"##);
        let whole = J::strict(&good).expect("the made-up backup is JSON");
        let c = clean(&whole, &apps).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(c.skipped, 0);
        let far = clean(&J::strict(&good.replacen(r#""barOrder":[]"#, r#""barOrder":[],"slideDir":"\\\\far\\share","wallVideo":"C:\\v.mp4""#, 1)).expect("JSON"), &apps).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((far.settings.get("slideDir").str(), far.settings.get("wallVideo").str(), far.skipped), ("", "", 2));   // a path on another computer, or a video that is not here, is left out
        assert_eq!(c.mine.get("pinned").js(), format!(r#"[{{"id":"p-{}","name":"Test","appId":"Test.App_1234!App"}}]"#, md5_10(b"Test.App_1234!App")));   // the id is the hub's own, not the file's
        assert_eq!((c.mine.get("barHidden").js().as_str(), c.mine.get("barPins").arr().len(), c.mine.get("setupDone")), (r#"["c:\\a.lnk"]"#, 1, &J::Bool(true)));
        assert_eq!((c.notes.as_str(), c.todo.js().as_str(), c.covers.len(), c.icons.len(), c.wallpaper.is_some()), ("hello", r#"[{"t":"a","d":true}]"#, 1, 1, true));
        assert_eq!(c.playtime.js(), r#"{"g-a":{"minutes":5,"lastPlayed":1,"firstTracked":1}}"#);
        // ---- bad files are refused, with the reason ----
        let bad = |from: &str, to: &str, why: &str| { assert!(good.contains(from), "{from}"); match clean(&J::strict(&good.replacen(from, to, 1)).expect(to), &apps) { Err(e) => assert!(e.contains(why), "{e}"), Ok(_) => panic!("taken: {to}") } };
        assert!(clean(&J::parse("[]"), &apps).is_err_and(|e| e.contains("not a duskscape. backup")) && clean(&J::parse(r#"{"duskscapeTheme":1}"#), &apps).is_err_and(|e| e.contains("not a duskscape. backup")));
        bad(r#""duskscapeBackup":1"#, r#""duskscapeBackup":2"#, "not a duskscape. backup");
        assert!(clean(&J::parse(&good.replace("duskscapeBackup", "perchBackup")), &apps).is_ok());   // (saved while duskscape. was called perch.)
        bad(r#""made":"x""#, r#""files":{"C:\\Windows\\x.dll":""}"#, "\"files\" is not something a backup holds");
        bad(r#""name":"Test","appId""#, r#""name":"Test","run":"calc.exe","appId""#, "\"run\" is not something \"settings.pinned\" holds");
        bad(r#""id":"g-cs2","name""#, r#""id":"..\\..\\evil","name""#, "settings.games");
        bad(r#""barOrder":[]"#, r#""barOrder":[7]"#, "barOrder");
        bad(r#""id":"me1","name":"Me""#, r#""id":"me1","onclick":"x","name":"Me""#, "\"onclick\" is not something \"apps.apps\" holds");
        bad(r#""id":"me1","name":"Me""#, r#""id":"../x","name":"Me""#, "apps.apps");
        bad(r#""args":["--version"]"#, r#""args":["a",5]"#, "\"args\"");
        bad(r#""name":"G","run":"steam://rungameid/1""#, r#""name":"G""#, "needs \"run\"");
        bad(r#""tools":[]"#, r#""tools":[],"other":[]"#, "\"other\"");
        bad(r#""menus":{"taskbar""#, r#""menus":{"a b""#, "menus");
        bad(r#""do":"front""#, r#""do":"rm -rf""#, "\"do\"");
        bad(r#""notes":"hello""#, r#""notes":{"a":1}"#, "notes"); bad(r#""todo":[{"t":"a","d":true}]"#, r#""todo":"x""#, "todo");
        bad(r#""covers":{"g-cs2""#, r#""covers":{"..\\..\\evil""#, "covers");
        bad(&format!(r#""g-cs2":"{PNG}""#), &format!(r#""g-cs2":"{}""#, b64(b"<svg/>")), "covers");
        bad(&format!(r#""me1":"{PNG}""#), &format!(r#""me1":"{}""#, b64(b"MZ not a picture")), "icons");
        bad(r#""wallpaper":{"type":"image/png""#, r#""wallpaper":{"type":"text/html""#, "wallpaper");
        bad(&format!(r#""type":"image/png","data":"{PNG}""#), &format!(r#""type":"image/png","data":"{}""#, b64(b"<svg/>")), "not a PNG");
        // ---- things that would be opened but are not on this PC are left out (and counted), never written ----
        let out = |from: &str, to: &str| { assert!(good.contains(from), "{from}"); clean(&J::strict(&good.replacen(from, to, 1)).expect(to), &apps).unwrap_or_else(|e| panic!("{e}")) };
        let r = out(r#""pinned":["#, r#""pinned":[{"name":"Evil","appId":"..\\..\\Windows\\System32\\calc.exe"},"#);
        assert_eq!((r.skipped, r.mine.get("pinned").arr().len()), (1, 1));
        let r = out(r#""folders":["#, &format!(r#""folders":[{{"name":"A file","run":"{exe}"}},{{"name":"Nowhere","run":"C:\\not-here"}},"#));
        assert_eq!((r.skipped, r.mine.get("folders").arr().len()), (2, 1));
        let r = out(r#""files":["#, r#""files":[{"name":"Gone","run":"C:\\not-here"},{"name":"Net","run":"\\\\server\\share"},"#);
        assert_eq!((r.skipped, r.mine.get("files").arr().len()), (2, 1));
        let r = out(r#""games":[{"id":"g-cs2""#, r#""games":[{"id":"g-x","name":"x","run":"cmd /c calc"},{"id":"g-y","name":"y","run":"file://server/share/x.exe"},{"id":"g-cs2""#);
        assert_eq!((r.skipped, r.mine.get("games").arr().len()), (2, 1));
        let r = out(r#""barPins":["#, &format!(r#""barPins":[{{"exe":"{tmp}"}},{{"exe":"C:\\not-here\\x.exe"}},"#));
        assert_eq!((r.skipped, r.mine.get("barPins").arr().len()), (2, 1));
        let r = out(r#""tools":[]"#, r#""tools":[{"id":"t-x","name":"x","run":"C:\\not-here\\x.bat"}]"#);
        assert_eq!((r.skipped, r.apps.get("tools").arr().len()), (1, 0));
        let r = out(r#""tools":[]"#, r#""tools":[{"id":"t-a","name":"a","run":"file://host/x.exe"},{"id":"t-b","name":"b","run":"steam://rungameid/5"}]"#);   // a web-style link is left out, a Steam link stays
        assert_eq!((r.skipped, r.apps.get("tools").arr().len()), (1, 1));
        let r = out(r#""tools":[]"#, r#""tools":[{"id":"t-u","name":"u","run":"\\\\localhost\\C$\\Windows\\System32\\cmd.exe"}]"#);   // a network path to a program is dropped, not looked at
        assert_eq!((r.skipped, r.apps.get("tools").arr().len()), (1, 0));
        let r = out(r#""folders":["#, r#""folders":[{"name":"Net","run":"\\\\server\\share"},"#);   // a network path is never looked at
        assert_eq!((r.skipped, r.mine.get("folders").arr().len()), (1, 1));
        let r = out(r#"{"name":"-"}"#, r#"{"name":"-"},{"name":"x","run":"%WINDIR%\\not-here.exe"}"#);
        assert_eq!((r.skipped, r.apps.get("menus").get("taskbar").arr().len()), (1, 3));
    }
    // whatever a backup is made from, it can be restored: damaged pictures are left out, long names and long lists go in
    #[test]
    fn a_backup_made_here_can_be_restored() {
        let (_one, d) = crate::hub::test_root();
        for f in ["covers", "icons"] { std::fs::create_dir_all(d.join("data").join(f)).unwrap(); }
        let put = |f: &str, b: &[u8]| std::fs::write(d.join("data").join(f), b).unwrap();
        put("covers/g-ok", &unb64(PNG)); put("covers/g-empty", b""); put("icons/a0.png", &unb64(PNG)); put("icons/a1.png", b"not a picture"); put("wallpaper.img", b"");
        let apps: Vec<J> = (0..600).map(|i| obj(vec![("id", J::Str(format!("a{i}"))), ("name", J::Str("n".repeat(200))), ("run", J::s("steam://rungameid/1"))])).collect();
        let snap = Snap { settings: settings::fresh().set("wallpaper", J::s("image/png")), tiles: vec!["a0".into(), "a1".into()], played: J::Null,
            cfg: obj(vec![("apps", J::Arr(apps)), ("games", J::Arr(vec![])), ("folders", J::Arr(vec![])), ("tools", J::Arr(vec![])), ("menus", J::Obj(vec![]))]) };
        let b = make_from(&snap).unwrap();
        let c = clean(&J::strict(&b.js()).unwrap(), &[]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c.covers.len(), c.icons.len(), c.wallpaper.is_none(), c.apps.get("apps").arr().len(), b.get("leftOut").num()), (1, 1, true, 600, 3.0));   // (left out: an empty cover, a damaged icon, an empty wallpaper)
        let _ = std::fs::remove_dir_all(&d);
    }
    // only the pictures in use go in (each once), and what does not fit is counted
    #[test]
    fn a_backup_holds_the_pictures_in_use() {
        let (_one, d) = crate::hub::test_root();
        std::fs::create_dir_all(d.join("data").join("decor")).unwrap();
        let name = |i: usize| format!("{i:010x}.png");
        for i in 0..70 { std::fs::write(d.join("data").join("decor").join(name(i)), unb64(PNG)).unwrap(); }
        let pic = |i: usize| obj(vec![("t", J::s("pic")), ("file", J::Str(name(i)))]);
        let make = |s: J| make_from(&Snap { settings: s, cfg: J::Obj(vec![]), played: J::Null, tiles: vec![] }).unwrap();
        let b = make(obj(vec![("decor", J::Arr(vec![pic(68), pic(68)])), ("wallLayers", J::Arr(vec![J::Str(name(69))])), ("myWidgets", J::Arr(vec![obj(vec![("items", J::Arr(vec![pic(67), pic(99)]))])]))]));   // (99: its file is gone)
        assert_eq!((b.get("decor").obj().iter().map(|f| f.0.clone()).collect::<Vec<_>>(), b.has("leftOut")), (vec![name(68), name(67), name(69)], false));
        let b = make(obj(vec![("decor", J::Arr((0..65).map(pic).collect())), ("wallVideo", J::Str(data("videos\\0123456789.mp4")))]));   // (5 too many, and a theme's own video)
        assert_eq!((b.get("decor").obj().len(), b.get("leftOut").num()), (60, 6.0)); assert!(b.js().ends_with("\"leftOut\":6}"));   // (menus.rs reads it off the end)
        let _ = std::fs::remove_dir_all(&d);
    }
    // every setting comes back from a backup, on a PC that has none of it: one that is new and forgotten in apply() fails here
    #[test]
    fn a_restore_puts_every_setting_back() {
        let (_one, d) = crate::hub::test_root();
        let dir = d.join("data");
        for f in ["data/decor", "data/fonts", "config"] { std::fs::create_dir_all(d.join(f)).unwrap(); }
        let font = [&[0u8, 1, 0, 0][..], &[0u8; 20][..]].concat();
        let mine = [("decor/0123456789.png", unb64(PNG)), ("fonts/0123456789.ttf", font), ("wallpaper.img", unb64(PNG)), ("wallpaper2.img", unb64(PNG))];
        for (f, b) in &mine { std::fs::write(dir.join(f), b).unwrap(); }
        std::fs::write(d.join("v.mp4"), b"x").unwrap();
        let (exe, tmp) = (std::env::current_exe().unwrap().to_string_lossy().into_owned(), d.to_string_lossy().into_owned());
        let (q, id) = (|s: &str| J::s(s).js(), |s: &str| md5_10(s.as_bytes()));
        let s = J::strict(&format!(r##"{{"accent":"#112233","bg":"#445566","hidden":["a"],"order":["b"],"pageKeys":{{"home":"f1"}},"searchKey":"alt+space","pinned":[{{"id":"p-{}","name":"Test","appId":"T!A"}}],"folders":[{{"id":"u-{}","name":"F","run":{tmp}}}],"files":[{{"id":"f-{}","name":"v.mp4","run":{video}}}],"hiddenSections":["games"],"blankParts":["clock"],
            "clock24":true,"animations":"subtle","animSpeed":"1.35","name":"Me","tileSize":"l","layout":"blank","style":"neon","neonPair":"gold","nav":"","queueStyle":"round","wallpaper":"image/png","wallpaperV":1,"wallpaper2":"image/png","wallpaper2V":1,"wallVideo2":{video},"slideDir2":{tmp},"wallOther":"own","wallVideo":{video},"wallFps":"60","wallSize":"half",
            "wallFit":"fit","wallDim":20,"homeLight":60,"wallAscii":"still","wallAsciiSize":14,"wallAsciiVivid":150,"wallVivid":130,"wallAsciiMusic":false,"wallSpeed":"1.35","wallBattery":"pause","wallLayers":["0123456789.png"],"wallMotion":"drift","barLook":"blur","barSide":"left","barSize":"xs","barTint":"#101820","barSearch":"clear","barSee":50,"slideDir":{tmp},"slideMins":"15","wallBeat":"glow","wallDust":"snow","wallInk":"","wallInkCols":"cover","wallLive":"mist","wallLiveCols":"cover","wallLiveBeat":true,"wallRings":"bars","wallRingShape":"bands","wallRingIdle":"drift","extras":["taskbar"],"beta":["big"],
            "gamesView":"icons","monitor":1,"styles":{{"hero":{{"radius":5}}}},"games":[{{"id":"g-x","name":"X","run":"steam://rungameid/1"}}],"setupDone":true,"barPins":[{{"name":{},"exe":{}}}],"barHidden":["c:\\a.lnk"],"barOrder":["c:\\b.lnk"],"barOff":["music"],"barAuto":["games"],"gameClose":["a"],
            "gameProfiles":{{"x.exe":{{"name":"X","bar":"none","winkey":"on","close":["b"],"closeGlobal":false}}}},"widgets":["todo"],"statLines":["disk"],"weatherCity":"Lisbon","weatherUnit":"f","coverDetail":0.3,"coverBright":0.8,"homeGames":"covers","kbMode":"glow","kbBright":50,"decor":[{{"id":"a","t":"pic","page":"","x":1,"y":2,"w":30,"h":40,"file":"0123456789.png"}}],
            "myWidgets":[{{"name":"W","items":[{{"id":"a","t":"cal","page":"","x":1,"y":2,"w":30,"h":40}}]}}],"fonts":[{{"file":"0123456789.ttf","name":"Mine"}}],"fontAll":"Mine","favLayouts":["stage"],"favStyles":["solid"],"shuffle":"timed","shuffleMins":60,"updateCheck":false,"updateSkip":"1.2.3"}}"##,
            id("T!A"), id(&tmp), id(&d.join("v.mp4").to_string_lossy().to_lowercase()), q(basename(&exe).trim_end_matches(".exe")), q(&exe), tmp = q(&tmp), video = q(&d.join("v.mp4").to_string_lossy()))).expect("JSON").set("leagueGame", J::Bool(true));
        for (k, v) in settings::fresh().obj() { assert!(s.has(k) && (s.get(k) != v || k == "wallInk"), "{k}: give it a value here that is not its default"); }   // (the ink and a live wallpaper are never both on)
        let text = make_from(&Snap { settings: s.clone(), cfg: J::Obj(vec![]), played: J::Null, tiles: vec![] }).unwrap().js();   // (the files are read as it is written)
        for (f, _) in &mine { std::fs::remove_file(dir.join(f)).unwrap(); }
        let c = clean(&J::strict(&text).unwrap(), &[("Test".into(), "T!A".into())]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(c.skipped, 0);
        let mut h = crate::hub::new_hub(J::Obj(vec![]));
        assert_eq!(apply(&mut h, c), Some(true));
        for (k, v) in s.obj() { if k != "wallpaperV" && k != "wallpaper2V" { assert_eq!(h.settings.get(k).js(), v.js(), "{k}"); } }   // (those two: when the picture was put there)
        assert_eq!(h.settings.get("profilesMade"), &J::Bool(false));   // (not in this backup: that upgrade is still to do)
        for (f, b) in &mine { assert_eq!(&std::fs::read(dir.join(f)).unwrap(), b, "{f}"); }
        let _ = std::fs::remove_dir_all(&d);
    }
    // a restored tile keeps its args only when the tile you have now already has the same run and args
    #[test]
    fn restored_args() {
        let now = J::parse(r#"{"apps":[{"id":"a","name":"A","run":"a.exe","args":["-x"]}]}"#);
        let tile = |run: &str, args: &str| J::parse(&format!(r#"{{"id":"a","name":"A","run":"{run}","args":{args}}}"#));
        assert!(keep_args(&now, tile("a.exe", r#"["-x"]"#)).has("args"));
        assert!(!keep_args(&now, tile("a.exe", r#"["-y"]"#)).has("args"));
        assert!(!keep_args(&now, tile("b.exe", r#"["-x"]"#)).has("args"));
    }
    // Edit look's own files travel inside: each is checked as an upload is, a bad one is left out (counted), an older file without them still restores
    #[test]
    fn edit_look_files() {
        let font = b64(&[&[0u8, 1, 0, 0][..], &[0u8; 20][..]].concat());
        let with = |extra: &str| J::strict(&format!(r##"{{"duskscapeBackup":1,"settings":{{"fonts":[{{"file":"0123456789.ttf","name":"Mine"}},{{"file":"abcdef0123.otf","name":"Gone"}},{{"file":"..\\x.ttf","name":"Bad"}}]}},"apps":{{}}{extra}}}"##)).expect(extra);
        let c = clean(&with(&format!(r#","decor":{{"abcdef0123.png":"{PNG}","abcdef0124.jpg":"{PNG}","..\\evil.png":"{PNG}","abcdef0125.png":"{}"}},"fonts":{{"0123456789.ttf":"{font}","abcdef0123.otf":"{font}","abcdef0126.ttf":"{}"}}"#, b64(b"<svg/>"), b64(b"MZ"))), &[]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c.decor.iter().map(|d| d.0.as_str()).collect::<Vec<_>>(), c.decor[0].1.len()), (vec!["abcdef0123.png"], 70));   // the jpg name on PNG bytes, a path and an svg are left out
        assert_eq!((c.font_files.len(), c.fonts.len(), c.fonts[0].js()), (1, 1, r#"{"file":"0123456789.ttf","name":"Mine"}"#.to_string()));   // an otf name on TrueType bytes, a non-font and a font the list does not name are left out
        assert_eq!(c.skipped, 5);
        // too many, too big, or the wrong shape: skipped, never fatal
        let many: Vec<String> = (0..70).map(|i| format!(r#""{i:010x}.png":"{PNG}""#)).collect();
        assert_eq!(clean(&with(&format!(r#","decor":{{{}}}"#, many.join(","))), &[]).unwrap_or_else(|e| panic!("{e}")).decor.len(), 60);
        assert_eq!(clean(&with(r#","decor":[1],"fonts":"x""#), &[]).unwrap_or_else(|e| panic!("{e}")).skipped, 2);
        // a backup from before (no such keys) is as good as ever
        let old = clean(&with(""), &[]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((old.decor.len(), old.font_files.len(), old.fonts.len(), old.skipped), (0, 0, 0, 0));
    }
}
