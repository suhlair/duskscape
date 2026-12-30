// ---- Edit look: the parts of the screen that can be restyled, what may be changed on each, the things you added, and
// theme files (.duskscapetheme). Everything here only checks plain values: what gets saved is never free text. (Was hub\look.js.)
use super::util::*;
use crate::json::J;

// The groups Edit look knows (app\src\neditor.rs PARTS: keep in step; "logo" and "dotsbar" are drawn no more, kept so older themes load)
const PARTS: [&str; 52] = ["top", "logo", "dots", "mini", "clocksmall", "hero", "bigclock", "bigdate", "songtitle", "songartist", "musicbtn", "picker", "heading", "apptile", "gametile", "folderbtn",
    "card", "cardnum", "dock", "menu", "cornerbtn", "bar", "baricon", "barlogo",
    "music", "cover", "progress", "songtime", "volume", "volicon", "upnext", "pickicon", "picklabel", "pickname", "pickarrow", "topbtn", "dotsbar", "divider", "widget", "tileicon", "tilename", "tilebar",
    "cardlabel", "cardnote", "cardbar", "cardbtn", "libpill", "libhero", "poster", "postername", "postersmall", "libcount"];
pub const FONTS: [&str; 28] = [crate::gfx::PIXEL_FONT, "Segoe UI", "Segoe UI Variable Display", "Bahnschrift", "Arial", "Calibri", "Cambria", "Candara", "Consolas", "Cascadia Code", "Comic Sans MS", "Constantia",
    "Corbel", "Courier New", "Franklin Gothic Medium", "Gabriola", "Georgia", "Impact", "Ink Free", "Lucida Console", "Palatino Linotype", "Segoe Print", "Segoe Script",
    "Sitka Text", "Tahoma", "Times New Roman", "Trebuchet MS", "Verdana"];
// A font Edit look may name: one of Windows' own above, or one of yours (Edit look > Font > "Add a font…": settings.fonts)
pub fn font_ok(f: &J, yours: &J) -> bool { f.is_str() && (FONTS.contains(&f.str()) || yours.arr().iter().any(|o| o.get("name").is_str() && o.get("name").str() == f.str())) }
fn quoted(ok: &[&str]) -> String { ok.iter().map(|v| J::s(v).js()).collect::<Vec<_>>().join(", ") }

// ---- things you added in Edit look (settings.decor): text, shapes, lines, icons, pictures ----
// Plain values only, each in a range; anything else is dropped. Pictures are files in data\decor (routes.rs).
const DECOR_KINDS: [&str; 16] = ["text", "rect", "ellipse", "line", "icon", "pic", "clock", "date", "song", "app", "btn", "stat", "weather", "cal", "todo", "viz"];   // (clock, date, song: words that keep themselves up to date; app: opens one of your apps; btn: play/pause, previous, next; stat: one PC reading; viz: the sound's visualizer)
const DECOR_PAGES: [&str; 8] = ["", "home", "media", "games", "system", "custom", "tweaks", "mon"];   // '' = every page; mon = your other monitors
fn short_id(v: &J) -> bool { v.is_str() && (1..=12).contains(&v.str().len()) && v.str().bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) }   // /^[a-z0-9]{1,12}$/
// /^[a-f0-9]{10}\.(png|jpg|webp)$/
fn hub_file(f: &str, exts: &[&str]) -> bool { f.split_once('.').is_some_and(|(n, e)| n.len() == 10 && n.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) && exts.contains(&e)) }
pub fn decor_file(f: &str) -> bool { hub_file(f, &["png", "jpg", "webp", "gif"]) }
// a picture's type from its file's ending, and back
pub fn ext_type(f: &str) -> &'static str { match f.rsplit('.').next() { Some("png") => "image/png", Some("jpg") => "image/jpeg", Some("gif") => "image/gif", Some("mp4") => "video/mp4", _ => "image/webp" } }
pub fn type_ext(t: &str) -> &'static str { match t { "image/png" => "png", "image/jpeg" => "jpg", "image/gif" => "gif", "video/mp4" => "mp4", _ => "webp" } }
// the checks an upload gets (routes.rs), for a file inside a backup: a name the hub makes, and the first bytes of that very type
pub fn decor_bytes_ok(f: &str, buf: &[u8]) -> bool { decor_file(f) && media_ok(ext_type(f), buf) }
// really that kind of file, by its first bytes (an MP4 says "ftyp" from its 5th byte)
pub fn media_ok(t: &str, buf: &[u8]) -> bool { if t == "video/mp4" { buf.len() > 8 && &buf[4..8] == b"ftyp" } else { picture_sig(t).is_some_and(|s| buf.starts_with(s)) } }
// a picture's type from its own bytes: one saved from the web often has the wrong ending
pub fn picture_type(buf: &[u8]) -> Option<&'static str> { ["image/png", "image/jpeg", "image/webp", "image/gif"].into_iter().find(|t| media_ok(t, buf)) }
// /^[a-f0-9]{10}\.(ttf|otf)$/
pub fn font_file(f: &str) -> bool { hub_file(f, &["ttf", "otf"]) }
// a font's kind by its first bytes: TrueType (or 'true'), 'OTTO'
pub fn font_ext(buf: &[u8]) -> Option<&'static str> { match if buf.len() > 12 { u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) } else { 0 } { 0x00010000 | 0x74727565 => Some("ttf"), 0x4f54544f => Some("otf"), _ => None } }
pub fn font_bytes_ok(f: &str, buf: &[u8]) -> bool { font_file(f) && font_ext(buf) == f.rsplit('.').next() }
// /^[\w .'&()+-]{1,60}$/, and not one of Windows' own
pub fn font_name(name: &str) -> bool { (1..=60).contains(&name.chars().count()) && name.chars().all(|c| word(c) || " .'&()+-".contains(c)) && !FONTS.contains(&name) }
pub fn clean_decor(input: &J, fonts: &J) -> J {
    let (mut out, mut ids): (Vec<J>, Vec<&str>) = (vec![], vec![]);
    for s in input.arr() {
        if out.len() >= 100 { break; }
        let (id, t) = (s.get("id"), s.get("t"));
        if !one_of(t, &DECOR_KINDS) || !short_id(id) || ids.contains(&id.str()) { continue; }
        let t = t.str();
        if t == "pic" && (!s.get("file").is_str() || !decor_file(s.get("file").str())) { continue; }
        let mut c = J::Obj(vec![("id".into(), id.clone()), ("t".into(), J::s(t)), ("page".into(), J::s(if one_of(s.get("page"), &DECOR_PAGES) { s.get("page").str() } else { "" }))]);
        let num = |c: &mut J, k: &str, lo: f64, hi: f64, usual: Option<f64>| { if let Some(v) = Some(s.get(k).num()).filter(|_| s.get(k).is_num()).or(usual) { c.put(k, J::Num(js_round(v.max(lo).min(hi)))); } };
        num(&mut c, "x", -4000.0, 8000.0, Some(100.0)); num(&mut c, "y", -4000.0, 8000.0, Some(100.0)); num(&mut c, "w", 4.0, 8000.0, Some(120.0)); num(&mut c, "h", 4.0, 8000.0, Some(80.0));
        num(&mut c, "rot", -180.0, 180.0, None); num(&mut c, "opacity", 10.0, 100.0, None); num(&mut c, "borderW", 0.0, 40.0, None); num(&mut c, "radius", 0.0, 400.0, None); num(&mut c, "size", 8.0, 400.0, None);
        for k in ["bg", "color", "border"] { if is_color(s.get(k)) { c.put(k, J::Str(s.get(k).str().to_lowercase())); } }
        if *s.get("under") == J::Bool(true) { c.put("under", J::Bool(true)); }
        if short_id(s.get("g")) { c.put("g", s.get("g").clone()); }   // (the widget it is a part of: those move as one)
        if t == "stat" {
            if !one_of(s.get("what"), &["cpu", "ram", "gpu", "net", "disk", "battery"]) { continue; }
            c.put("what", s.get("what").clone()); c.put("show", J::s(if one_of(s.get("show"), &["ring", "bar", "number", "graph"]) { s.get("show").str() } else { "ring" }));
        }
        if matches!(t, "text" | "clock" | "date" | "song" | "stat") {
            if t == "text" { c.put("text", J::Str(if s.get("text").is_str() { js_slice(&s.get("text").str().chars().map(|ch| if (ch as u32) < 0x20 { ' ' } else { ch }).collect::<String>(), 200) } else { String::new() })); }
            if font_ok(s.get("font"), fonts) { c.put("font", s.get("font").clone()); }
            if let J::Bool(_) = s.get("bold") { c.put("bold", s.get("bold").clone()); }
            if let (true, J::Bool(_)) = (t != "stat", s.get("fit")) { c.put("fit", s.get("fit").clone()); }   // (its box is as big as its words, or keeps the size it was given: ndecor.rs)
        }
        if t == "icon" { let g = s.get("glyph"); if !g.is_num() || g.num().fract() != 0.0 || g.num() < 57344.0 || g.num() > 63743.0 { continue; } c.put("glyph", g.clone()); }   // (the icon font's private-use letters only)
        if t == "line" { num(&mut c, "arrow", 0.0, 2.0, None); }
        if t == "pic" { c.put("file", s.get("file").clone()); }
        if t == "app" { if !s.get("app").is_str() || !is_id80(s.get("app").str()) { continue; } c.put("app", s.get("app").clone()); }   // (an id: the hub looks the app up in its own list, never runs what is saved here)
        if t == "btn" { if !one_of(s.get("act"), &["toggle", "prev", "next"]) { continue; } c.put("act", s.get("act").clone()); }
        ids.push(id.str()); out.push(c);
    }
    J::Arr(out)
}
// the picture files (data\decor) these settings use: the things you added, the background's layers, your own widgets; each once
pub fn pics_used(s: &J) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    let things = s.get("decor").arr().iter().chain(s.get("myWidgets").arr().iter().flat_map(|w| w.get("items").arr())).map(|d| d.get("file"));
    for f in things.chain(s.get("wallLayers").arr()) { if !f.str().is_empty() && !l.iter().any(|x| x == f.str()) { l.push(f.str().to_string()); } }
    l
}
// of the pictures in data\decor, the ones that may be deleted: not in use, not in the look kept from before a theme, not `fresh` (just added: the thing that shows it may not be saved yet)
pub fn pics_unused(files: &[String], settings: &J, kept: &J, fresh: impl Fn(&str) -> bool) -> Vec<String> {
    let used = [pics_used(settings), pics_used(kept)].concat();
    files.iter().filter(|f| !used.contains(f) && !fresh(f)).cloned().collect()
}
// Your own widgets (Edit look > Save as widget): a name, and its things as clean_decor keeps them
fn widget_name(v: &J) -> String { short_name(v).unwrap_or("My widget".into()) }
// a name typed for a widget or a preset: one line, at most 40 letters; None: nothing in it
pub fn short_name(v: &J) -> Option<String> { let n = js_slice(&v.str().chars().filter(|c| *c as u32 >= 0x20).collect::<String>(), 40); let n = n.trim(); (!n.is_empty()).then(|| n.to_string()) }
pub fn clean_widgets(input: &J, fonts: &J) -> J {
    J::Arr(input.arr().iter().map(|w| J::Obj(vec![("name".into(), J::Str(widget_name(w.get("name")))), ("items".into(), clean_decor(w.get("items"), fonts))])).filter(|w| !w.get("items").arr().is_empty()).take(30).collect())
}
// A .duskscapewidget file: the widget (as clean_widgets has it) and its pictures; or a plain-English reason. Data only, as a theme: nothing in it can run, open or go online.
pub fn clean_widget(t: &J, fonts: &J) -> Result<(J, Vec<(String, Vec<u8>)>), String> {
    if !t.is_obj() || !t.marked("Widget") { return Err("it is not a duskscape. widget (it needs \"duskscapeWidget\": 1)".into()); }
    if let Some((extra, _)) = t.obj().iter().find(|f| !["duskscapeWidget", "perchWidget", "name", "author", "items", "pictures"].contains(&f.0.as_str())) { return Err(format!("\"{extra}\" is not something a widget can hold")); }
    let pics = pictures(t)?;
    let items: Vec<J> = clean_decor(t.get("items"), fonts).arr().iter().filter(|i| i.get("t").str() != "pic" || pics.iter().any(|p| p.0 == i.get("file").str())).cloned().collect();
    if items.is_empty() { return Err("there is nothing in it that duskscape. can show".into()); }
    Ok((J::Obj(vec![("name".into(), J::Str(widget_name(t.get("name")))), ("items".into(), J::Arr(items))]), pics))
}
// the pictures inside a theme or widget file, by the name its items use (a name like the hub makes: 10 letters 0-9 a-f, then its kind)
fn pictures(t: &J) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut pics = vec![];
    if t.has("pictures") {
        if !t.get("pictures").is_obj() || t.get("pictures").obj().len() > 20 { return Err("\"pictures\" must be an object of at most 20 pictures".into()); }
        for (name, f) in t.get("pictures").obj() {
            if !decor_file(name) { return Err(format!("\"{name}\" is not a picture name duskscape. can use")); }
            let (_, buf) = embedded(f, name, &[ext_type(name)], THEME_WALL_MAX)?;
            pics.push((name.clone(), buf));
        }
    }
    Ok(pics)
}
// Keeps only known parts and sane values. A style belongs either to a group (a PARTS id) or to one single thing: "el:" +
// a path made by the editor, which may only contain the few characters a plain path needs: /^[#.\w\- >:()\[\]="]{1,300}$/
fn part_ok(key: &str) -> bool {
    match key.strip_prefix("el:") { Some(p) => (1..=300).contains(&p.chars().count()) && p.chars().all(|c| word(c) || "#.- >:()[]=\"".contains(c)), None => PARTS.contains(&key) }
}
pub fn clean_styles(input: &J, fonts: &J) -> J {
    let mut out = J::Obj(vec![]);
    for (id, s) in input.obj().iter().take(500) {
        if !part_ok(id) || !(s.is_obj() || s.is_arr()) { continue; }
        let mut c = J::Obj(vec![]);
        // numbers out of range are pulled back into it (a theme file may say 999), anything not a number is dropped
        let num = |c: &mut J, k: &str, lo: f64, hi: f64, round: bool| if s.get(k).is_num() { let v = s.get(k).num().max(lo).min(hi); c.put(k, J::Num(if round { js_round(v) } else { v })); };
        num(&mut c, "opacity", 10.0, 100.0, false);
        if *s.get("hide") == J::Num(1.0) || *s.get("hide") == J::Bool(true) { c.put("hide", J::Num(1.0)); }   // Edit look > Hide this
        for k in ["bg", "color", "border"] { if is_color(s.get(k)) { c.put(k, s.get(k).clone()); } }
        num(&mut c, "borderW", 0.0, 8.0, false); num(&mut c, "radius", 0.0, 60.0, false); num(&mut c, "zoom", 50.0, 250.0, false); num(&mut c, "size", 8.0, 160.0, false);
        for k in ["x", "y"] { num(&mut c, k, -4000.0, 4000.0, true); }     // dragged position
        for k in ["w", "h"] { num(&mut c, k, 10.0, 4000.0, true); }        // dragged size
        if font_ok(s.get("font"), fonts) { c.put("font", s.get("font").clone()); }
        if let J::Bool(_) = s.get("bold") { c.put("bold", s.get("bold").clone()); }
        if !c.obj().is_empty() { out.put(id, c); }
    }
    out
}

// ---- themes: a .duskscapetheme file is the look only, checked here before any of it is saved ----
// Only these keys, only these values. A theme can never reach extras, apps, folders, pins, paths or anything but the look.
// (style and layout still list the retired ones, so an older theme imports; clean_theme turns them into Mix / Cover)
pub const THEME_PICK: [(&str, &[&str]); 26] = [("neonPair", &["capri", "blue", "purple", "orange", "gold", "cover"]), ("style", &["classic", "lively", "quiet", "ambient", "console", "widgets", "mix", "solid", "neon"]), ("layout", &["centre", "side", "minimal", "dock", "split", "glance", "stage", "headline", "focus", "edge", "picture", "blank"]), ("tileSize", &["s", "m", "l"]),
    ("nav", &["", "dots"]), ("queueStyle", &["line", "left", "volume", "round"]), ("coverDetail", &["soft", "medium", "sharp"]), ("gamesView", &["covers", "icons"]), ("homeGames", &["", "covers", "icons"]),   // ("": never picked, follows gamesView; themes exported from such a PC carry it)
    ("wallMotion", &["", "drift", "mouse"]), ("wallBeat", &["", "glow", "zoom", "both"]), ("wallDust", &["", "dust", "snow", "bokeh", "stars", "rain"]), ("wallAscii", &["", "still", "flicker"]), ("wallInk", &["", "water", "bubble", "edge"]), ("wallInkCols", &["silver", "cover", "change"]), ("wallLive", &["", "tide", "veil", "lantern", "dune", "mist", "orbit", "halo", "strand", "ribbon", "molten", "petal", "nacre"]), ("wallLiveCols", &["own", "cover"]), ("wallRings", &["", "silk", "chrome", "bars"]), ("wallRingShape", &["bands", "lines"]), ("wallRingIdle", &["settle", "drift"]), ("wallFps", &["15", "24", "30", "60", "max"]), ("wallSize", &["full", "half", "quarter"]), ("wallFit", &["fill", "pixel", "fit", "stretch", "centre"]), ("wallSpeed", &["0.5", "0.75", "1", "1.5", "2"]), ("barLook", &["", "clear", "blur", "frost", "glass", "solid"]), ("barSearch", &["", "clear", "blur", "frost", "solid"])];   // (the background's motion and cost, as settings.rs checks them: never its paths)
pub const THEME_SECTIONS: [&str; 9] = ["games", "music", "sound", "folders", "files", "clock", "cover", "apps", "corner"];   // Home parts that can be hidden
pub const THEME_LOOKS: [&str; 15] = ["glasscolor", "glassfit", "glitch", "artcolor", "covers", "big", "contrast", "noline", "nextsong", "gamecards", "compactsound", "dotnames", "noplaytime", "tilenames", "nohovername"];   // Settings' look switches (covers: older files, now gamesView)
// every setting a theme (or "Default look") can change: what "Put my old look back" keeps
pub fn look_keys() -> impl Iterator<Item = &'static str> { ["accent", "bg"].into_iter().chain(THEME_PICK.iter().map(|p| p.0)).chain(["clock24", "wallLiveBeat", "coverBright", "wallDim", "wallAsciiSize", "wallAsciiVivid", "wallVivid", "barTint", "barSee", "fontAll", "hiddenSections", "blankParts", "beta", "styles", "decor", "wallpaper", "wallVideo", "wallLayers", "slideDir", "shuffle"]) }
// the look switches a theme may set, swapped for `looks`; every other switch in `beta` stays as it is
pub fn swap_looks(beta: &J, looks: &J) -> J { let theirs = |b: &&J| THEME_LOOKS.contains(&b.str()); J::Arr(beta.arr().iter().filter(|b| !theirs(b)).chain(looks.arr().iter().filter(theirs)).cloned().collect()) }
// duskscape.'s own look, as on a first start (Settings > Themes > Default look)
pub fn default_look(now: &J) -> J {
    let (fresh, mut o) = (super::settings::fresh(), J::Obj(vec![]));
    for k in look_keys() { o.put(k, if k == "beta" { swap_looks(now.get(k), &J::Null) } else { fresh.get(k).clone() }); }
    o
}
pub const THEME_WALL_MAX: usize = 8 << 20;
// the first bytes of a picture of that type
pub fn picture_sig(ctype: &str) -> Option<&'static [u8]> { match ctype { "image/png" => Some(&[0x89, 0x50, 0x4e, 0x47]), "image/jpeg" => Some(&[0xff, 0xd8, 0xff]), "image/webp" => Some(&[0x52, 0x49, 0x46, 0x46]), "image/gif" => Some(b"GIF8"), _ => None } }
// A theme's own files (fields "video", "pictures" and "shot"): checked here like everything else, saved by routes.rs under names it makes
pub const THEME_FILE_MAX: usize = 64 << 20;   // the whole .duskscapetheme file
pub const THEME_VIDEO_MAX: usize = 30 << 20;
pub struct Media { pub video: Option<(String, Vec<u8>)>, pub pics: Vec<(String, Vec<u8>)> }   // the background video or GIF (type, bytes); Edit look's pictures (the name decor uses, bytes)
// one embedded file { type, data: base64 }: a type from `types`, at most max bytes, and really that kind of file
fn embedded(f: &J, what: &str, types: &[&str], max: usize) -> Result<(String, Vec<u8>), String> {
    if !f.is_obj() || !one_of(f.get("type"), types) || !f.get("data").is_str() || !f.obj().iter().all(|k| k.0 == "type" || k.0 == "data") { return Err(format!("\"{what}\" must be {{ \"type\": {}, \"data\": \"<base64>\" }}", quoted(types))); }
    let buf = unb64(f.get("data").str());
    if buf.is_empty() || buf.len() > max { return Err(format!("\"{what}\" must be {} MB at most", max >> 20)); }
    if !media_ok(f.get("type").str(), &buf) { return Err(format!("\"{what}\" is not really a {} file", type_ext(f.get("type").str()).to_uppercase())); }
    Ok((f.get("type").str().to_string(), buf))
}
// A picture inside a file ({ type, data: base64 }), checked: a known type, not over max bytes, and really that kind of picture.
pub fn clean_wallpaper(w: &J, max: usize) -> Result<(String, Vec<u8>), String> {
    let Some(sig) = picture_sig(w.get("type").str()).filter(|_| w.get("type").is_str() && w.get("data").is_str() && w.obj().iter().all(|f| f.0 == "type" || f.0 == "data")) else {
        return Err("\"wallpaper\" must be { \"type\": \"image/png\" | \"image/jpeg\" | \"image/webp\", \"data\": \"<base64>\" }".into());
    };
    let buf = unb64(w.get("data").str());
    if buf.is_empty() || buf.len() > max { return Err(format!("the wallpaper must be a picture of {} MB at most", max >> 20)); }
    if !buf.starts_with(sig) { return Err(format!("the wallpaper data is not a {} picture", w.get("type").str()[6..].to_uppercase())); }
    Ok((w.get("type").str().to_string(), buf))
}
// the fields a theme file may have ("wallRingVoice": a choice that is gone, still in themes saved with it: let in, not used). The gallery's own check has the same list: gallery\tools\lib.js
const THEME_KNOWN: [&str; 53] = ["wallVivid", "wallAscii", "wallAsciiSize", "wallAsciiVivid", "video", "pictures", "shot", "duskscapeTheme", "perchTheme", "name", "author", "accent", "bg", "style", "layout", "tileSize", "nav", "queueStyle", "coverDetail", "gamesView", "homeGames", "clock24", "coverBright", "hiddenSections", "blankParts", "looks", "styles", "decor", "wallpaper", "barLook", "barSearch", "barTint", "barSee", "wallpaperNote", "neonPair", "wallMotion", "wallBeat", "wallDust", "wallRings", "wallRingShape", "wallRingIdle", "wallRingVoice", "wallFps", "wallSize", "wallFit", "wallDim", "wallSpeed", "wallLayers", "wallInk", "wallInkCols", "wallLive", "wallLiveCols", "wallLiveBeat"];
pub enum Wall { Keep, Remove, Picture(String, Vec<u8>) }
// t: the parsed file. Answers (the settings to save, the wallpaper: keep yours | remove | a picture), or a plain-English reason.
pub fn clean_theme(t: &J, fonts: &J) -> Result<(J, Wall, Media), String> {
    if !t.is_obj() || !t.marked("Theme") { return Err("it is not a duskscape. theme (it needs \"duskscapeTheme\": 1)".into()); }
    if let Some((extra, _)) = t.obj().iter().find(|f| !THEME_KNOWN.contains(&f.0.as_str())) { return Err(format!("\"{extra}\" is not something a theme can set")); }
    let mut set = J::Obj(vec![]);
    for k in ["accent", "bg"] { if t.has(k) { if !is_color(t.get(k)) { return Err(format!("\"{k}\" must be a colour like \"#e8173f\"")); } set.put(k, J::Str(t.get(k).str().to_lowercase())); } }
    for (k, ok) in THEME_PICK { if t.has(k) {
        if k == "coverDetail" && t.get(k).is_num() && t.get(k).num() >= 0.0 && t.get(k).num() <= 1.0 { set.put(k, t.get(k).clone()); continue; }   // (the slider: a number 0 to 1, as settings.rs takes it)
        if k == "wallSpeed" && super::settings::speed_ok(t.get(k).str()) { set.put(k, t.get(k).clone()); continue; }   // (a slider too)
        if !one_of(t.get(k), ok) { return Err(format!("\"{k}\" must be one of: {}", quoted(ok))); }
        // (an older theme's Style or Layout, no longer on offer, still imports: it becomes Mix / Cover, the rest of the file applies)
        set.put(k, match k { "style" if !super::settings::STYLES.contains(&t.get(k).str()) => J::s("mix"), "layout" if !super::settings::LAYOUTS.contains(&t.get(k).str()) => J::s("split"), _ => t.get(k).clone() });
    } }
    if t.has("barTint") { let v = t.get("barTint"); if !(is_color(v) || v.is_str() && v.str().is_empty()) { return Err("\"barTint\" must be a colour like \"#101820\", or \"\"".into()); } set.put("barTint", J::Str(v.str().to_lowercase())); }   // (the taskbar's own colour; "": the usual)
    for k in ["clock24", "wallLiveBeat"] { if t.has(k) { let J::Bool(_) = t.get(k) else { return Err(format!("\"{k}\" must be true or false")) }; set.put(k, t.get(k).clone()); } }
    if t.has("coverBright") {   // (the same range as settings.rs)
        let v = t.get("coverBright");
        if !v.is_num() || !(v.num() >= 0.4 && v.num() <= 1.6) { return Err("\"coverBright\" must be a number from 0.4 to 1.6".into()); }
        set.put("coverBright", v.clone());
    }
    for (k, least, most) in [("wallDim", 0.0, 80.0), ("barSee", 0.0, 100.0), ("wallAsciiSize", 6.0, 24.0), ("wallAsciiVivid", 20.0, 180.0), ("wallVivid", 20.0, 180.0)] { if t.has(k) {   // (the same ranges as settings.rs)
        let v = t.get(k);
        if !v.is_num() || !(v.num() >= least && v.num() <= most) { return Err(format!("\"{k}\" must be a number from {least} to {most}")); }
        set.put(k, J::Num(v.num().round()));
    } }
    if t.has("barLook") && !t.has("barSee") { set.put("barSee", J::Num(100.0)); }   // (an export leaves it out at 100: the theme before must not lend it its own)
    if t.has("barLook") && !t.has("barTint") { set.put("barTint", J::s("")); }   // (nor its taskbar colour)
    if t.get("wallAscii").truthy() && !t.has("wallAsciiVivid") { set.put("wallAsciiVivid", J::Num(100.0)); }   // (nor how strong its letters' colours are)
    for (k, ok) in [("hiddenSections", &THEME_SECTIONS[..]), ("blankParts", &super::settings::BLANK_PARTS[..]), ("looks", &THEME_LOOKS[..])] { if t.has(k) {
        if !t.get(k).is_arr() || t.get(k).arr().iter().any(|v| !one_of(v, ok)) { return Err(format!("\"{k}\" must be a list of: {}", quoted(ok))); }
        let mut once: Vec<J> = vec![]; for v in t.get(k).arr() { if !once.contains(v) { once.push(v.clone()); } }
        set.put(k, J::Arr(once));
    } }
    if set.get("looks").has_str("covers") {   // (game covers are one setting now: gamesView)
        if !set.get("gamesView").truthy() { set.put("gamesView", J::s("covers")); }
        let l = J::Arr(set.get("looks").arr().iter().filter(|l| l.str() != "covers").cloned().collect()); set.put("looks", l);
    }
    if t.has("styles") { if !t.get("styles").is_obj() { return Err("\"styles\" must be an object".into()); } set.put("styles", clean_styles(t.get("styles"), fonts)); }
    let pics = pictures(t)?; // (Edit look's pictures and GIFs)
    if t.has("decor") { if !t.get("decor").is_arr() { return Err("\"decor\" must be a list".into()); }   // (a picture item only with its picture inside the file)
        let d = clean_decor(t.get("decor"), fonts);
        set.put("decor", J::Arr(d.arr().iter().filter(|i| i.get("t").str() != "pic" || pics.iter().any(|p| p.0 == i.get("file").str())).cloned().collect())); }
    if t.has("wallLayers") {   // the parallax layers: up to 4 of the pictures inside the file, by name
        let l = t.get("wallLayers");
        if !l.is_arr() || l.arr().len() > 4 || l.arr().iter().any(|f| !f.is_str() || !pics.iter().any(|p| p.0 == f.str())) { return Err("\"wallLayers\" must be a list of at most 4 names from \"pictures\"".into()); }
        set.put("wallLayers", l.clone());
    }
    let video = if t.has("video") { Some(embedded(t.get("video"), "video", &["video/mp4", "image/gif"], THEME_VIDEO_MAX)?) } else { None };
    if t.has("shot") { embedded(t.get("shot"), "shot", &["image/png", "image/jpeg"], 2 << 20)?; }   // (only shown before the theme is used, never saved)
    let w = t.get("wallpaper");
    let wallpaper = if !t.has("wallpaper") { Wall::Keep } else if *w == J::Null || (w.is_str() && w.str().is_empty()) { Wall::Remove } else { let (ty, buf) = clean_wallpaper(w, THEME_WALL_MAX)?; Wall::Picture(ty, buf) };
    for k in ["name", "author", "wallpaperNote"] { if t.has(k) && !t.get(k).is_str() { return Err(format!("\"{k}\" must be text")); } }
    Ok((set, wallpaper, Media { video, pics }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    fn theme(text: &str) -> Result<(J, Wall, Media), String> { clean_theme(&J::strict(text).expect(text), &J::Null) }

    #[test]
    fn the_default_look_leaves_the_rest_alone() {
        let d = default_look(&J::strict(r##"{"accent":"#112233","wallpaper":"image/png","beta":["flyin","artcolor"],"pinned":[1]}"##).unwrap());
        assert_eq!(d.get("accent"), crate::hub::settings::fresh().get("accent")); assert!(d.has("wallpaper") && d.get("wallpaper").str().is_empty()); assert!(!d.has("pinned"));
        assert_eq!(d.get("beta").js(), r#"["flyin"]"#);
        assert_eq!(swap_looks(&J::strict(r#"["flyin","artcolor"]"#).unwrap(), &J::strict(r#"["nextsong","vinyl"]"#).unwrap()).js(), r#"["flyin","nextsong"]"#);
    }
    // a new setting must be put on one of the two lists, and what is part of the look must be something a theme file can say (the gallery's check too)
    #[test]
    fn the_lists_of_look_settings_agree() {
        let not_look = ["homeLight", "wallAsciiMusic", "barSide", "barSize", "hidden", "order", "pinned", "folders", "files", "pageKeys", "searchKey", "animations", "animSpeed", "name", "wallpaperV", "wallpaper2", "wallpaper2V", "wallVideo2", "slideDir2", "wallOther", "wallBattery", "slideMins", "extras", "monitor", "games", "setupDone", "barPins", "barHidden", "barOrder", "barOff", "barAuto", "gameClose", "gameProfiles",
            "widgets", "statLines", "weatherCity", "weatherUnit", "kbMode", "kbBright", "myWidgets", "fonts", "favLayouts", "favStyles", "shuffleMins", "updateCheck", "updateSkip"];
        for (k, _) in crate::hub::settings::fresh().obj() { assert!(look_keys().any(|l| l == k) != not_look.contains(&k.as_str()), "{k}: in look_keys, or not part of the look?"); }
        for k in look_keys() { assert!(THEME_KNOWN.contains(&k) != ["wallVideo", "slideDir", "shuffle", "beta", "fontAll"].contains(&k), "{k}"); }   // (a path, a font that may be yours alone, or said in another way: "video", "looks")
        let lib = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../gallery/tools/lib.js")).unwrap();
        let known = lib.lines().find(|l| l.starts_with("const KNOWN")).unwrap();
        for k in THEME_KNOWN { assert!(known.contains(&format!("\"{k}\"")), "{k} is missing in gallery/tools/lib.js"); }
    }
    // each reason a picture is kept, and one nothing uses
    #[test]
    fn only_pictures_nothing_uses_are_deleted() {
        let s = J::parse(r#"{"decor":[{"t":"pic","file":"screen.png"},{"t":"text"}],"myWidgets":[{"items":[{"t":"pic","file":"widget.png"}]}],"wallLayers":["layer.png","screen.png"]}"#);
        let kept = J::parse(r#"{"decor":[{"t":"pic","file":"old.png"}],"wallLayers":["oldlayer.png"]}"#);
        let files = ["screen.png", "widget.png", "layer.png", "old.png", "oldlayer.png", "new.png", "gone.png"].map(String::from);
        assert_eq!(pics_unused(&files, &s, &kept, |f| f == "new.png"), ["gone.png"]);
        assert_eq!(pics_used(&s), ["screen.png", "widget.png", "layer.png"]);
    }
    fn set(text: &str) -> J { theme(text).unwrap_or_else(|e| panic!("{e}")).0 }
    fn bad(text: &str, why: &str) { match theme(text) { Err(e) => assert!(e.contains(why), "{e}"), Ok(_) => panic!("taken: {text}") } }
    #[test]
    fn theme_files() {
        // the example imports cleanly, and everything in it is kept as written; and so does what export writes from it
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/example.duskscapetheme")).unwrap();
        let ex = J::strict(&text).unwrap();
        let (r, wall, _) = clean_theme(&ex, &J::Null).unwrap();
        for k in ["accent", "bg", "style", "layout", "tileSize", "nav", "queueStyle", "clock24", "coverDetail", "coverBright", "gamesView"] { assert_eq!(r.get(k), ex.get(k), "{k}"); }
        assert!(matches!(wall, Wall::Keep));
        for (k, v) in ex.get("styles").obj() { for (f, x) in v.obj() { assert_eq!(r.get("styles").get(k).get(f), x, "{k}.{f}"); } }
        assert_eq!(r.get("styles").obj().len(), ex.get("styles").obj().len());
        assert_eq!(clean_theme(&r.clone().set("duskscapeTheme", J::Num(1.0)), &J::Null).unwrap().0.set("duskscapeTheme", J::Null), r.clone().set("duskscapeTheme", J::Null));
        let with = |extra: &str| format!("{},{}", text.trim_end().strip_suffix('}').unwrap(), extra);
        bad(&with(r#""extras":["taskbar"]}"#), "\"extras\" is not something");   // non-look settings refused
        bad(&with(r#""folders":[]}"#), "\"folders\"");
        // a theme from before the Styles and Layouts were taken off still imports: Mix and Cover, and the rest of it applies
        let old = set(r##"{"duskscapeTheme":1,"style":"console","layout":"glance","accent":"#112233"}"##); assert_eq!((old.get("style").str(), old.get("layout").str(), old.get("accent").str()), ("mix", "split", "#112233"));
        bad(r#"{"duskscapeTheme":1,"accent":"red"}"#, "accent"); bad(r#"{"duskscapeTheme":1,"style":"<script>"}"#, "style"); bad(r#"{"duskscapeTheme":1,"looks":["nativehome"]}"#, "looks");
        for v in ["0.39", "1.61", "\"1\"", "null"] { bad(&format!(r#"{{"duskscapeTheme":1,"coverBright":{v}}}"#), "coverBright"); }   // the album background's brightness: a number, 0.4 to 1.6
        for v in [0.4, 1.25, 1.6] { assert_eq!(set(&format!(r#"{{"duskscapeTheme":1,"coverBright":{v}}}"#)).get("coverBright").num(), v); }
        // the cover slider's number (0 to 1) is taken as settings.rs takes it, the words still are, and anything else is not; Home's game pictures and the newer look switches carry too
        for v in ["0", "0.35", "1"] { assert_eq!(set(&format!(r#"{{"duskscapeTheme":1,"coverDetail":{v}}}"#)).get("coverDetail").num(), v.parse::<f64>().unwrap()); }
        assert_eq!(set(r#"{"duskscapeTheme":1,"coverDetail":"sharp","homeGames":"icons"}"#).js(), r#"{"coverDetail":"sharp","homeGames":"icons"}"#);
        for v in ["-0.1", "1.1", "\"0.5\"", "null", "true"] { bad(&format!(r#"{{"duskscapeTheme":1,"coverDetail":{v}}}"#), "coverDetail"); }
        bad(r#"{"duskscapeTheme":1,"homeGames":"both"}"#, "homeGames");
        assert_eq!(set(r#"{"duskscapeTheme":1,"homeGames":""}"#).js(), r#"{"homeGames":""}"#);   // (never picked on the PC it was exported from)
        // the background's motion and cost travel in a theme, allowed values only; its paths never do
        assert_eq!(set(r#"{"duskscapeTheme":1,"wallMotion":"drift","wallBeat":"both","wallDust":"snow","wallFps":"60","wallSize":"half"}"#).js(), r#"{"wallMotion":"drift","wallBeat":"both","wallDust":"snow","wallFps":"60","wallSize":"half"}"#);
        assert_eq!(set(r#"{"duskscapeTheme":1,"wallFit":"centre","wallDim":20.4}"#).js(), r#"{"wallFit":"centre","wallDim":20}"#);
        assert_eq!(set(r#"{"duskscapeTheme":1,"wallAscii":"flicker","wallAsciiSize":12}"#).js(), r#"{"wallAscii":"flicker","wallAsciiSize":12,"wallAsciiVivid":100}"#); bad(r#"{"duskscapeTheme":1,"wallAsciiSize":5}"#, "from 6 to 24");
        assert_eq!(set(r#"{"duskscapeTheme":1,"wallAsciiVivid":150}"#).js(), r#"{"wallAsciiVivid":150}"#); bad(r#"{"duskscapeTheme":1,"wallAsciiVivid":181}"#, "from 20 to 180"); assert_eq!(set(r#"{"duskscapeTheme":1,"wallVivid":150}"#).js(), r#"{"wallVivid":150}"#); bad(r#"{"duskscapeTheme":1,"wallVivid":19}"#, "from 20 to 180");
        for v in ["-1", "81", "\"20\""] { bad(&format!(r#"{{"duskscapeTheme":1,"wallDim":{v}}}"#), "wallDim"); }
        assert_eq!(set(r#"{"duskscapeTheme":1,"wallRings":"chrome","wallRingShape":"lines","wallRingIdle":"drift","wallRingVoice":"beats"}"#).js(), r#"{"wallRings":"chrome","wallRingShape":"lines","wallRingIdle":"drift"}"#);
        assert_eq!(set(r#"{"duskscapeTheme":1,"wallRings":"bars"}"#).js(), r#"{"wallRings":"bars"}"#);
        assert_eq!(set(r#"{"duskscapeTheme":1,"wallDust":"stars"}"#).js(), r#"{"wallDust":"stars"}"#);
        for k in ["wallRings", "wallRingShape", "wallRingIdle", "wallAscii", "wallInk", "wallInkCols", "wallLive", "wallLiveCols", "wallMotion", "wallBeat", "wallDust", "wallFps", "wallSize", "wallFit"] { bad(&format!(r#"{{"duskscapeTheme":1,"{k}":"nope"}}"#), k); }
        bad(r#"{"duskscapeTheme":1,"wallVideo":"C:\\a.mp4"}"#, "wallVideo"); bad(r#"{"duskscapeTheme":1,"slideDir":"C:\\a"}"#, "slideDir");
        assert_eq!(set(r#"{"duskscapeTheme":1,"looks":["noline","nextsong","gamecards","compactsound","dotnames","noplaytime","big","glasscolor","glassfit","noline"]}"#).get("looks").js(), r#"["noline","nextsong","gamecards","compactsound","dotnames","noplaytime","big","glasscolor","glassfit"]"#);
        bad(r#"{"duskscapeTheme":1,"looks":["kbgames"]}"#, "looks");
        assert_eq!(set(r#"{"duskscapeTheme":1,"layout":"blank","blankParts":["music","clock"]}"#).get("blankParts").js(), r#"["music","clock"]"#); bad(r#"{"duskscapeTheme":1,"blankParts":["taskbar"]}"#, "blankParts");
        // the older looks "covers" is game covers now (gamesView), unless the file says gamesView itself
        let t = set(r#"{"duskscapeTheme":1,"looks":["covers","big"]}"#); assert_eq!((t.get("gamesView").str(), t.get("looks").js()), ("covers", r#"["big"]"#.to_string()));
        assert_eq!(set(r#"{"duskscapeTheme":1,"looks":["covers"],"gamesView":"icons"}"#).get("gamesView").str(), "icons");
        assert_eq!(set(r##"{"perchTheme":1,"accent":"#112233"}"##).js(), r##"{"accent":"#112233"}"##);   // (saved while duskscape. was called perch.)
        assert!(clean_widget(&J::parse(r#"{"perchWidget":1,"items":[{"id":"a","t":"viz"}]}"#), &J::Null).is_ok());
        bad(r#"{"duskscapeTheme":2}"#, "not a duskscape"); bad("[]", "not a duskscape");
        bad(&format!(r#"{{"duskscapeTheme":1,"wallpaper":{{"type":"image/png","data":"{}"}}}}"#, b64(b"<svg/>")), "not a PNG");
        bad(r#"{"duskscapeTheme":1,"wallpaper":{"type":"text/html","data":""}}"#, "wallpaper");
        bad(r#"{"duskscapeTheme":1,"name":5}"#, "\"name\" must be text"); bad(r#"{"duskscapeTheme":1,"clock24":1}"#, "clock24"); bad(r#"{"duskscapeTheme":1,"styles":[]}"#, "styles");
        // numbers are pulled into range; unknown parts and fields are dropped; selectors stay plain
        assert_eq!(set(r##"{"duskscapeTheme":1,"styles":{"hero":{"radius":999,"opacity":-5,"x":1.6,"onclick":"x"},"nope":{"radius":1},"el:#a{}":{"radius":1},"el:#a > .b":{"bg":"#AbCdEf"}}}"##).get("styles").js(),
            r##"{"hero":{"opacity":10,"radius":60,"x":2},"el:#a > .b":{"bg":"#AbCdEf"}}"##);
        assert_eq!(clean_styles(&J::parse(r#"{"hero":{"hide":true},"card":{"hide":1},"dock":{"hide":0},"menu":{"hide":"1"}}"#), &J::Null).js(), r#"{"hero":{"hide":1},"card":{"hide":1}}"#);
        // a real PNG wallpaper is taken; '' removes the wallpaper
        assert!(matches!(theme(&format!(r#"{{"duskscapeTheme":1,"wallpaper":{{"type":"image/png","data":"{PNG}"}}}}"#)), Ok((_, Wall::Picture(t, b), _)) if t == "image/png" && b.len() == 70));
        assert!(matches!(theme(r#"{"duskscapeTheme":1,"wallpaper":""}"#), Ok((_, Wall::Remove, _))));
        // a theme's own files: Edit look's pictures by name (an item whose picture is not inside is dropped), a video or GIF, a screenshot; each really that kind, never a made-up name
        let gif = "R0lGODlhAQABAAAAACw="; let mp4 = "AAAAGGZ0eXBtcDQyAAAAAA==";   // ("GIF89a..." and "....ftypmp42")
        let (s, _, m) = theme(&format!(r#"{{"duskscapeTheme":1,"pictures":{{"0123456789.png":{{"type":"image/png","data":"{PNG}"}},"abcdef0123.gif":{{"type":"image/gif","data":"{gif}"}}}},"decor":[{{"id":"a","t":"pic","file":"0123456789.png"}},{{"id":"b","t":"pic","file":"ffffffffff.png"}}],"video":{{"type":"video/mp4","data":"{mp4}"}},"shot":{{"type":"image/png","data":"{PNG}"}}}}"#)).unwrap();
        assert_eq!((s.get("decor").arr().len(), m.pics.len(), m.video.map(|v| v.0)), (1, 2, Some("video/mp4".to_string())));
        assert_eq!(set(&format!(r#"{{"duskscapeTheme":1,"pictures":{{"0123456789.png":{{"type":"image/png","data":"{PNG}"}}}},"wallLayers":["0123456789.png"]}}"#)).get("wallLayers").js(), r#"["0123456789.png"]"#);
        bad(&format!(r#"{{"duskscapeTheme":1,"pictures":{{"0123456789.png":{{"type":"image/png","data":"{PNG}"}}}},"wallLayers":["ffffffffff.png"]}}"#), "wallLayers");
        bad(&format!(r#"{{"duskscapeTheme":1,"pictures":{{"..\\x.png":{{"type":"image/png","data":"{PNG}"}}}}}}"#), "not a picture name");
        bad(&format!(r#"{{"duskscapeTheme":1,"pictures":{{"0123456789.gif":{{"type":"image/gif","data":"{PNG}"}}}}}}"#), "not really a GIF");
        bad(&format!(r#"{{"duskscapeTheme":1,"video":{{"type":"video/mp4","data":"{PNG}"}}}}"#), "not really a MP4");
        bad(&format!(r#"{{"duskscapeTheme":1,"video":{{"type":"application/x-exe","data":"{PNG}"}}}}"#), "\"video\" must be");
        // a font that is neither Windows' own nor one of yours is dropped
        assert_eq!(set(r#"{"duskscapeTheme":1,"styles":{"hero":{"font":"My Own Font","radius":3}}}"#).get("styles").js(), r#"{"hero":{"radius":3}}"#);
        assert_eq!(clean_styles(&J::parse(r#"{"hero":{"font":"My Own Font"}}"#), &J::parse(r#"[{"file":"x.ttf","name":"My Own Font"}]"#)).js(), r#"{"hero":{"font":"My Own Font"}}"#);
    }
    // a .duskscapewidget file: only things clean_decor knows, its pictures really pictures; anything else is refused or dropped
    #[test]
    fn a_widget_file_is_only_data() {
        let w = |t: &str| clean_widget(&J::parse(t), &J::Arr(vec![]));
        let (got, pics) = w(&format!(r#"{{"duskscapeWidget":1,"name":"  My\u0001 corner ","items":[{{"id":"a","t":"stat","what":"ram","show":"evil","run":"calc.exe","g":"w1"}},{{"id":"b","t":"stat","what":"C:\\x"}},{{"id":"c","t":"script"}},{{"id":"d","t":"pic","file":"0123456789.png"}},{{"id":"e","t":"pic","file":"abcdef0123.png"}}],"pictures":{{"0123456789.png":{{"type":"image/png","data":"{PNG}"}}}}}}"#)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((got.get("name").str(), got.get("items").arr().len(), pics.len()), ("My corner", 2, 1)); // (the unknown reading, the unknown kind and the picture that is not in the file are left out)
        assert_eq!(got.get("items").at(0).js(), r#"{"id":"a","t":"stat","page":"","x":100,"y":100,"w":120,"h":80,"g":"w1","what":"ram","show":"ring"}"#);
        for bad in [r#"{"items":[]}"#, r#"{"duskscapeWidget":1,"items":[]}"#, r#"{"duskscapeWidget":1,"items":[{"id":"a","t":"viz"}],"run":"x"}"#, r#"{"duskscapeWidget":1,"items":[{"id":"a","t":"viz"}],"pictures":{"..\\x.png":{}}}"#] { assert!(w(bad).is_err(), "{bad}"); }
        assert_eq!(clean_widgets(&J::parse(r#"[{"name":7,"items":[{"id":"a","t":"cal"}]},{"name":"empty","items":[]},5]"#), &J::Arr(vec![])).js(), r#"[{"name":"My widget","items":[{"id":"a","t":"cal","page":"","x":100,"y":100,"w":120,"h":80}]}]"#);
    }
    // the taskbar's own colour in a theme: a colour, or "" for the usual one
    #[test]
    fn a_theme_can_colour_the_taskbar() {
        assert_eq!(set(r##"{"duskscapeTheme":1,"barTint":"#AABBCC","barSearch":"blur"}"##).js(), r##"{"barTint":"#aabbcc","barSearch":"blur"}"##.replace(r##""barTint":"#aabbcc","barSearch":"blur""##, r##""barSearch":"blur","barTint":"#aabbcc""##));
        bad(r#"{"duskscapeTheme":1,"barTint":"red"}"#, "barTint"); bad(r#"{"duskscapeTheme":1,"barSearch":"x"}"#, "barSearch");
        assert_eq!(set(r#"{"duskscapeTheme":1,"barSee":40}"#).js(), r#"{"barSee":40}"#); bad(r#"{"duskscapeTheme":1,"barSee":101}"#, "from 0 to 100");
        let r = set(r#"{"duskscapeTheme":1,"barLook":"blur"}"#); assert_eq!((r.get("barSee"), r.get("barTint")), (&J::Num(100.0), &J::s("")));
    }
    #[test]
    fn a_pictures_own_type() { assert_eq!([&b"RIFF\0\0\0\0WEBP"[..], b"\x89PNG\r\n", b"\xff\xd8\xff\xe0", b"GIF89a", b"<svg/>", b""].map(picture_type), [Some("image/webp"), Some("image/png"), Some("image/jpeg"), Some("image/gif"), None, None]); }
    // the things added in Edit look ("decor"): known kinds only, every number pulled into range, text cut, a picture only with its file, 100 at most
    #[test]
    fn added_things() {
        let d = set(&format!(r##"{{"duskscapeTheme":1,"decor":[
            {{"id":"a1","t":"rect","x":99999,"y":-99999,"w":1,"h":20.6,"radius":999,"opacity":1,"bg":"#FF0000","border":"red","onclick":"x","page":"nope"}},
            {{"id":"a2","t":"text","text":"hi\u0007{}","font":"Georgia","size":9999,"bold":true,"page":"media"}},
            {{"id":"a3","t":"icon","glyph":59155}},{{"id":"a4","t":"icon","glyph":65}},{{"id":"a5","t":"line","arrow":9,"borderW":99}},
            {{"id":"a6","t":"pic","file":"abcdef0123.png"}},{{"id":"a1","t":"rect"}},{{"id":"A B","t":"rect"}},{{"id":"a7","t":"script"}},null,"x"]}}"##, "x".repeat(300)));
        assert_eq!(d.get("decor").js(), format!(r##"[{{"id":"a1","t":"rect","page":"","x":8000,"y":-4000,"w":4,"h":21,"opacity":10,"radius":400,"bg":"#ff0000"}},{{"id":"a2","t":"text","page":"media","x":100,"y":100,"w":120,"h":80,"size":400,"text":"hi {}","font":"Georgia","bold":true}},{{"id":"a3","t":"icon","page":"","x":100,"y":100,"w":120,"h":80,"glyph":59155}},{{"id":"a5","t":"line","page":"","x":100,"y":100,"w":120,"h":80,"borderW":40,"arrow":2}}]"##, "x".repeat(197)));
        let many: Vec<String> = (0..150).map(|i| format!(r#"{{"id":"n{i}","t":"ellipse"}}"#)).collect();
        assert_eq!(set(&format!(r#"{{"duskscapeTheme":1,"decor":[{}]}}"#, many.join(","))).get("decor").arr().len(), 100);
        bad(r#"{"duskscapeTheme":1,"decor":{}}"#, "decor");
        // outside a theme a picture stays, by its made-up file name only
        assert_eq!(clean_decor(&J::parse(r#"[{"id":"p","t":"pic","file":"abcdef0123.png","under":true},{"id":"q","t":"pic","file":"..\\x.png"}]"#), &J::Null).js(), r#"[{"id":"p","t":"pic","page":"","x":100,"y":100,"w":120,"h":80,"under":true,"file":"abcdef0123.png"}]"#);
        // the live things: an app by its id only, a music button by one of three names; anything else is dropped
        let l = clean_decor(&J::parse(r#"[{"id":"a","t":"app","app":"spotify"},{"id":"b","t":"app","app":"c:\\x.exe"},{"id":"c","t":"btn","act":"next"},{"id":"d","t":"btn","act":"run"},{"id":"e","t":"clock","text":"x","size":96,"fit":true},{"id":"f","t":"rect","fit":true},{"id":"g","t":"text","fit":1}]"#), &J::Null);
        assert_eq!(l.arr().iter().map(|d| d.has("fit")).collect::<Vec<_>>(), [false, false, true, false, false]);
        assert_eq!(l.arr().iter().map(|d| d.get("id").str()).collect::<Vec<_>>(), ["a", "c", "e", "f", "g"]);
        assert_eq!((l.at(0).get("app").str(), l.at(1).get("act").str(), l.at(2).get("text"), l.at(2).get("size").num()), ("spotify", "next", &J::Null, 96.0));
    }
}
