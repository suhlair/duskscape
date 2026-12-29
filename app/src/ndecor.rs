// ---- the things added in Edit look (settings.decor): text, shapes, lines, icons, pictures; and your own fonts ----
// Each is plain values the hub has checked (hub\look.js cleanDecor): where it is (window pixels), how big, turned how
// far, its colours. nhome.rs draws the ones of its page twice a frame: those "under" before the page, the rest over it.
// They never take a click outside Edit look: they only leave a Spot for the editor (neditor.rs) to pick.
// shortcut: they stay put while a page scrolls under them; tie them to the page's scroll if that is ever wanted.
use crate::gfx::{self, hex, rect, Matrix3x2};
use crate::json::J;
use crate::neditor::Spot;
use crate::nsearch::Action;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::*;

// Windows' own icon letters (Segoe Fluent Icons on Windows 11, Segoe MDL2 Assets on 10: the same letters in both)
pub const ICON_FONTS: [&str; 2] = ["Segoe Fluent Icons", "Segoe MDL2 Assets"];
pub const ICONS: &[(u32, &str)] = &[(0xE80F, "home house"), (0xE713, "settings gear cog"), (0xE721, "search magnifier find"), (0xEB51, "heart love"), (0xEB52, "heart filled love"), (0xE734, "star favourite"),
    (0xE735, "star filled favourite"), (0xE8E1, "like thumbs up"), (0xE899, "emoji smile face"), (0xEC4F, "music note song"), (0xE8D6, "audio music notes"), (0xE768, "play"), (0xE769, "pause"), (0xE71A, "stop"),
    (0xE892, "previous"), (0xE893, "next"), (0xE8B1, "shuffle"), (0xE8EE, "repeat loop"), (0xE767, "volume speaker sound"), (0xE7F5, "speakers"), (0xE7F6, "headphones"), (0xE720, "microphone mic"),
    (0xE7FC, "game controller gamepad"), (0xE7F4, "monitor screen tv"), (0xE7F8, "laptop"), (0xE770, "pc system computer"), (0xE772, "devices"), (0xE717, "phone"), (0xE722, "camera"), (0xE714, "video camera"),
    (0xE8B9, "picture photo image"), (0xE8B2, "movies film"), (0xE8F1, "library books"), (0xE8B7, "folder"), (0xE8A5, "document file"), (0xE7C3, "page"), (0xE8E5, "open file"), (0xE74E, "save disk"),
    (0xE8C8, "copy"), (0xE77F, "paste clipboard"), (0xE8C6, "cut scissors"), (0xE74D, "delete bin trash"), (0xE70F, "edit pencil"), (0xE771, "personalize brush paint"), (0xE790, "colour palette"),
    (0xE8D2, "font letter"), (0xE8DD, "bold"), (0xE8DB, "italic"), (0xE8DC, "underline"), (0xE7A8, "crop"), (0xE710, "add plus"), (0xE738, "remove minus"), (0xE711, "cancel close x"), (0xE73E, "check mark tick"),
    (0xE8FB, "accept tick"), (0xE712, "more dots"), (0xE700, "menu lines"), (0xE71D, "all apps list"), (0xE8FD, "bulleted list"), (0xECA5, "tiles grid"), (0xE71C, "filter funnel"), (0xE8CB, "sort"),
    (0xE70D, "chevron down"), (0xE70E, "chevron up"), (0xE76B, "chevron left"), (0xE76C, "chevron right"), (0xE74A, "arrow up"), (0xE74B, "arrow down"), (0xE72B, "arrow back left"), (0xE72A, "arrow forward right"),
    (0xE72C, "refresh reload"), (0xE7A7, "undo"), (0xE7A6, "redo"), (0xE896, "download"), (0xE898, "upload"), (0xE72D, "share"), (0xE724, "send"), (0xE71B, "link chain"), (0xE723, "attach paperclip"),
    (0xE8A7, "open in new window"), (0xE8AB, "switch swap"), (0xE8B3, "select all"), (0xE8B5, "import"), (0xE71E, "zoom in"), (0xE71F, "zoom out"), (0xE890, "view eye"), (0xE72E, "lock"), (0xE785, "unlock"),
    (0xE8D7, "key permissions"), (0xE7E8, "power"), (0xE945, "lightning bolt"), (0xE754, "flashlight torch"), (0xE706, "brightness sun"), (0xE708, "moon night quiet"), (0xE753, "cloud"), (0xE774, "globe web"),
    (0xE909, "world earth"), (0xE701, "wifi"), (0xE702, "bluetooth"), (0xE703, "connect cast"), (0xE709, "airplane flight"), (0xE707, "map pin"), (0xE81D, "location"), (0xE81E, "map layers"),
    (0xE715, "mail email"), (0xE8BD, "message chat"), (0xE90A, "comment speech"), (0xE716, "people"), (0xE77B, "contact person user"), (0xE787, "calendar"), (0xEC92, "date time"), (0xE823, "recent clock"),
    (0xE81C, "history"), (0xE916, "stopwatch timer"), (0xEA8F, "ringer bell"), (0xE7BA, "warning"), (0xE783, "error"), (0xE946, "info"), (0xE7C1, "flag"), (0xE8EC, "tag label"), (0xE718, "pin"),
    (0xE840, "pinned"), (0xE719, "shop bag"), (0xE7BF, "shopping cart"), (0xE825, "bank"), (0xE8EF, "calculator"), (0xE7BE, "education school"), (0xE82D, "dictionary book"), (0xE7BC, "reading list"),
    (0xE70B, "quick note"), (0xE90F, "repair wrench tools"), (0xE9D9, "diagnostic pulse"), (0xE95E, "health"), (0xE99A, "robot"), (0xEA86, "puzzle")];

// ---- the list itself (plain functions, tested below) ----
pub fn kind_name(t: &str) -> &'static str { match t { "text" => "Text", "rect" => "Shape", "ellipse" => "Circle", "line" => "Line", "icon" => "Icon", "pic" => "Picture", "clock" => "Clock", "date" => "Date", "song" => "Song name", "app" => "App", "btn" => "Music button", "stat" => "PC stat", "weather" => "Weather", "cal" => "Calendar", "todo" => "To-do", "viz" => "Visualizer", _ => "Thing" } }
pub fn name_of(d: &J) -> String {
    let t = d.get("t").str();
    if t == "text" && !d.get("text").str().is_empty() { let s: String = d.get("text").str().chars().take(24).collect(); return format!("Text: {s}"); }
    if t == "icon" { if let Some(i) = ICONS.iter().find(|i| i.0 == d.get("glyph").num() as u32) { return format!("Icon: {}", i.1.split(' ').next().unwrap_or("")); } }
    if t == "stat" { if let Some(s) = crate::npieces::STATS.iter().find(|s| s.0 == d.get("what").str()) { return s.1.to_string(); } }
    kind_name(t).to_string()
}
// a name no other thing in the list has
pub fn new_id(list: &[J]) -> String { (1..).map(|n| format!("d{n}")).find(|id| !list.iter().any(|d| d.get("id").str() == id)).unwrap_or_default() }
// a widget's tie no other widget on the screen has
pub fn new_group(list: &[J]) -> String { (1..).map(|n| format!("w{n}")).find(|g| !list.iter().any(|d| d.get("g").str() == g)).unwrap_or_default() }
// the box round these things: left, top, width, height
pub fn bounds(items: &[J]) -> (f32, f32, f32, f32) {
    let n = |d: &J, k: &str| d.get(k).num() as f32;
    let (l, t) = (items.iter().map(|d| n(d, "x")).fold(f32::MAX, f32::min), items.iter().map(|d| n(d, "y")).fold(f32::MAX, f32::min));
    let (r, b) = (items.iter().map(|d| n(d, "x") + n(d, "w")).fold(f32::MIN, f32::max), items.iter().map(|d| n(d, "y") + n(d, "h")).fold(f32::MIN, f32::max));
    if items.is_empty() { (0.0, 0.0, 0.0, 0.0) } else { (l, t, r - l, b - t) }
}
// these things as one of your widgets: their places counted from its corner, tied to no page
pub fn as_widget(name: &str, items: &[J]) -> J {
    let (l, t, _, _) = bounds(items);
    let one = |d: &J| J::Obj(d.obj().iter().filter(|e| e.0 != "g").map(|(k, v)| (k.clone(), match k.as_str() { "x" => J::Num(v.num() - l as f64), "y" => J::Num(v.num() - t as f64), "page" => J::s(""), _ => v.clone() })).collect());
    J::Obj(vec![("name".into(), J::Str(name.into())), ("items".into(), J::Arr(items.iter().map(one).collect()))])
}
// A new thing of `what` ("text", "rect", "round", "ellipse", "line", "arrow", "icon", "pic", "clock", "date", "song", "app", "btn", "stat", "weather", "cal", "todo", "viz") with its middle at (cx, cy)
pub fn new_item(what: &str, id: &str, page: &str, cx: f32, cy: f32, accent: &str) -> J {
    let (t, w, h) = match what { "text" => ("text", 260.0, 44.0), "rect" => ("rect", 200.0, 120.0), "round" => ("rect", 200.0, 120.0), "ellipse" => ("ellipse", 140.0, 140.0), "line" => ("line", 240.0, 24.0),
        "arrow" => ("line", 240.0, 24.0), "icon" => ("icon", 64.0, 64.0), "clock" => ("clock", 380.0, 120.0), "date" => ("date", 380.0, 40.0), "song" => ("song", 480.0, 40.0),
        "app" => ("app", 64.0, 64.0), "btn" => ("btn", 56.0, 56.0), "stat" => ("stat", 150.0, 150.0), "weather" => ("weather", 280.0, 190.0), "cal" => ("cal", 280.0, 230.0), "todo" => ("todo", 280.0, 260.0), "viz" => ("viz", 480.0, 140.0), _ => ("pic", 240.0, 160.0) };
    let s = |v: &str| J::Str(v.into());
    let mut f: Vec<(String, J)> = vec![("id".into(), s(id)), ("t".into(), s(t)), ("page".into(), s(page)), ("x".into(), J::Num((cx - w / 2.0).round() as f64)), ("y".into(), J::Num((cy - h / 2.0).round() as f64)),
        ("w".into(), J::Num(w as f64)), ("h".into(), J::Num(h as f64))];
    let mut add = |k: &str, v: J| f.push((k.into(), v));
    match what {
        "text" => { add("text", s("Your text")); add("size", J::Num(28.0)); add("color", s("#f5f5f6")); }
        "rect" | "round" | "ellipse" => { add("bg", s(accent)); if what == "round" { add("radius", J::Num(24.0)); } }
        "line" | "arrow" => { add("color", s("#f5f5f6")); add("borderW", J::Num(3.0)); if what == "arrow" { add("arrow", J::Num(1.0)); } }
        "stat" => { add("what", s("cpu")); add("show", s("ring")); }
        "icon" | "btn" => { add("color", s("#f5f5f6")); }
        "clock" => { add("size", J::Num(96.0)); add("color", s("#f5f5f6")); }
        "date" | "song" => { add("size", J::Num(24.0)); add("color", s("#f5f5f6")); }
        _ => {}
    }
    J::Obj(f)
}
// ---- words (a text, the clock, the date, the song name) and the box they are in ----
fn is_words(d: &J) -> bool { matches!(d.get("t").str(), "text" | "clock" | "date" | "song") }
fn live_words(d: &J) -> bool { matches!(d.get("t").str(), "clock" | "date") }
fn boxed(d: &J) -> bool { !d.get("bg").str().is_empty() || d.get("borderW").num() > 0.0 }
pub fn size_of(d: &J) -> f32 { if d.get("size") == &J::Null { 28.0 } else { d.get("size").num() as f32 } }
fn line_h(size: f32) -> f32 { (size * 1.25).round() }
// The words laid out, and how wide and high the box is they show in. "fit" true: always as big as the words now (the clock and date; a text nobody gave a width: one line,
// wrapped only past 22 times its letters' size). False: the size it was given. Not there (added before "fit" was): laid out in its own box as ever, but framed round the words, unless that box is seen (a song name, or a text that wraps: its width stays framed, so pulling an edge does not make it jump).
fn laid(d: &J, words: &str) -> Option<(gfx::Line, f32, f32)> {
    let (w, h, size, fam) = ((d.get("w").num() as f32).max(4.0), (d.get("h").num() as f32).max(4.0), size_of(d), d.get("font").str());
    let f = crate::neditor::made(if fam.is_empty() { "Segoe UI Variable Display" } else { fam }, if d.get("bold").truthy() { 700 } else { 400 }, size)?;
    let (lh, fit, all) = (line_h(size), d.get("fit") == &J::Bool(true), gfx::width(&f, words, 0.0).ceil() + 1.0);
    let w = if live_words(d) && h < lh * 2.0 { w.max(all) } else { w }; // (a clock from before was cut to "10:42..." once the time got wider than its box)
    let (mw, most) = if fit { (all.min(if live_words(d) { 1e5 } else { size * 22.0 }), 99) } else { (w, ((h / lh).floor() as u32).max(1)) };
    let (l, n) = gfx::lines(&f, words, mw, lh, 0.0, most)?;
    let own = !fit && (d.get("fit") == &J::Bool(false) || boxed(d)); let wide = !fit && !live_words(d) && (d.get("t").str() == "song" || all > mw.min(size * 22.0));
    let (bw, bh) = if own { (w, h) } else if wide { (w, n as f32 * lh) } else { ((l.width.ceil() + 1.0).min(mw).max(size * 0.5), n as f32 * lh) };
    Some((l, bw, bh))
}
// Bring forward / Send back: the things are drawn in list order, those "under" the page first. Forward puts it over the
// next one up that shows on a page with it (past another page's things nothing would be seen to move); the top one under the page comes over it instead (and back: the other way round).
pub fn reorder(list: &mut Vec<J>, id: &str, forward: bool) {
    let under = |d: &J| d.get("under").truthy();
    let mut all: Vec<J> = list.iter().filter(|d| under(d)).chain(list.iter().filter(|d| !under(d))).cloned().collect();
    let Some(p) = all.iter().position(|d| d.get("id").str() == id) else { return };
    let meets = |q: &usize| { let (a, b) = (&all[p], &all[*q]); under(a) == under(b) && (on_page(a, b.get("page").str()) || on_page(b, a.get("page").str())) };
    let q = if forward { (p + 1..all.len()).find(meets) } else { (0..p).rev().find(meets) };
    let flip = |d: J, to: bool| match d { J::Obj(mut v) => { v.retain(|e| e.0 != "under"); if to { v.push(("under".into(), J::Bool(true))); } J::Obj(v) } o => o };
    if let Some(q) = q { let d = all.remove(p); all.insert(q, d); } // (moved, not swapped: the ones between keep their order on their own pages)
    else if under(&all[p]) == forward { all[p] = flip(all[p].clone(), !forward); }
    *list = all;
}

// ---- drawing them, and keeping their pictures and your fonts ----
static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new(); // (every GIF's clock: frame = time since this, round its loop)
#[derive(Default)]
pub struct Decor {
    pics: HashMap<String, (Vec<(gfx::Px, u32)>, Option<(ID2D1Bitmap, usize)>)>, // a picture's file name (data\decor): its frames (one, or a GIF's), each with its pixels and how long it shows (ms); and as drawn: one bitmap, and the frame now in it (one a frame kept a whole GIF on the graphics card too, up to 48 MB)
    pub next: Option<std::time::Instant>, // when a GIF shown now wants its next frame (nhome.rs redraws then)
    asked: HashSet<String>,   // pictures and fonts asked of the hub
    failed: HashMap<String, std::time::Instant>, // pictures whose bytes did not come or decode: asked again after 10s
    font_key: String,         // your fonts as last seen in the settings
    pub demo: Option<J>,      // (the snapshot check: these things whatever the settings say)
    pub refont: bool,         // your fonts changed: fonts made before are stale (nhome.rs makes its own again)
    pub page: String,         // the page being drawn (a new thing goes on it)
    live: [String; 3],        // what the clock, the date and the song name say now
    playing: bool,            // (a play/pause button shows pause while music plays)
    pub viz: Vec<(Matrix3x2, D2D_RECT_F, D2D1_COLOR_F, f32)>, // the visualizers of this frame (where, colour, how solid): the window draws them last
    pub cards: std::ops::Range<usize>, // which of the widgets' spots (nwidgets.rs) belong to pieces over the page, or under it (two runs, one after the other)
    pub cards_under: std::ops::Range<usize>,
    pub clicks: Vec<(D2D_RECT_F, String)>, // where an app or music button was drawn, and what it does ("app:ID", "toggle", "prev", "next"): nhome.rs makes them clickable
}
// what the pieces need from their window: the widgets' cards, the song, the accent colour, and whether the to-do's text cursor shows now (None: it is not typed in)
pub struct Live<'a> { pub wg: &'a mut crate::nwidgets::Widgets, pub song: &'a J, pub acc: D2D1_COLOR_F, pub caret: Option<bool> }
impl Decor {
    // is there one of these on that page? ("" as the kind: anything at all)
    pub fn has(&self, s: &J, page: &str, kind: &str) -> bool { self.list(s).iter().any(|d| (kind.is_empty() || d.get("t").str() == kind) && on_page(d, page)) }
    pub fn list<'a>(&'a self, s: &'a J) -> &'a [J] { match &self.demo { Some(d) => d.arr(), None => s.get("decor").arr() } }
    // the drawing surface was made again: every stored bitmap belonged to the old one (a GIF is drawn again from its pixels; a still picture let its own go once drawn, so it is asked of the hub again)
    pub fn forget(&mut self) { let asked = &mut self.asked; self.pics.retain(|f, p| { let held = p.0.iter().all(|x| !x.0.px.is_empty()); if !held { asked.remove(&format!("pic:{f}")); } held }); for f in self.pics.values_mut() { f.1 = None; } }
    pub fn has_pic(&mut self, file: &str, bytes: &[u8]) -> bool { {
        // an animated GIF: every frame, whole (all of them at most 48 MB as pixels: a longer one keeps every 2nd or 3rd)
        if let Some(f) = bytes.starts_with(b"GIF8").then(|| crate::nwall::gif_frames(bytes, 48 << 20)).flatten().filter(|f| f.len() > 1) { self.pics.insert(file.into(), (f, None)); return true; }
        // (a camera photo is ~100 MB as pixels: kept no larger than a big screen)
        let fit = gfx::size_of(bytes).filter(|(w, h)| *w.max(h) > 2560).map(|(w, h)| { let k = 2560.0 / w.max(h) as f32; (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1)) });
        match gfx::decode(bytes, fit, None) { Some(px) => { self.pics.insert(file.into(), (vec![(px, 0)], None)); true } None => { self.asked.remove(&format!("pic:{file}")); self.failed.insert(file.into(), std::time::Instant::now()); false } }
    } }
    // one of your fonts' bytes arrived: duskscape.'s own collection has it from now on
    pub fn has_font(&mut self, file: &str, bytes: &[u8], s: &J) {
        if bytes.is_empty() { self.asked.remove(&format!("font:{file}")); self.failed.insert(format!("font:{file}"), std::time::Instant::now()); return; } // (no answer: text in it falls back to Segoe UI, and it is asked again after 10s)
        gfx::own_fonts(&Self::font_files(s), Some((file, bytes)));
        crate::neditor::refont(); self.refont = true;
    }
    fn font_files(s: &J) -> Vec<String> { s.get("fonts").arr().iter().map(|f| f.get("file").str().to_string()).chain(std::iter::once("demo".to_string())).collect() }
    fn sync_fonts(&mut self, s: &J, acts: &mut Vec<Action>) {
        let want = Self::font_files(s);
        let key = want.join("|");
        if key != self.font_key { self.font_key = key; self.asked.retain(|a| !a.starts_with("font:")); gfx::own_fonts(&want, None); crate::neditor::refont(); self.refont = true; } // (a removed one goes)
        for f in &want { if f != "demo" && !gfx::own_font_held(f) && self.failed.get(&format!("font:{f}")).map_or(true, |t| t.elapsed().as_secs() >= 10) && self.asked.insert(format!("font:{f}")) { self.failed.remove(&format!("font:{f}")); acts.push(Action::Ask(format!("ed:font:{f}"), format!("/fonts/{f}"), false)); } }
    }
    fn words<'a>(&'a self, d: &'a J) -> &'a str { match d.get("t").str() { "clock" => &self.live[0], "date" => &self.live[1], "song" => &self.live[2], _ => d.get("text").str() } }
    // how big the box shows (words: as laid out)
    pub fn shown(&self, d: &J) -> (f32, f32) { is_words(d).then(|| laid(d, self.words(d))).flatten().map_or((d.get("w").num() as f32, d.get("h").num() as f32), |l| (l.1, l.2)) }
    // Words whose letters, font or text changed: the box goes along (`was`: their size before). The clock and date are as big as what they say; a text on one line too; one that wraps and the
    // song name (its words change) keep a width of their own, grown with the letters.
    pub fn refit(&self, d: J, was: f32) -> J {
        if !is_words(&d) { return d; }
        let (w, h, k, text) = (d.get("w").num() as f32, d.get("h").num() as f32, size_of(&d) / was, d.get("t").str() == "text");
        let one = d.clone().set("fit", J::Bool(true));
        let (ow, oh) = self.shown(&one);
        if live_words(&d) || text && (d.get("fit") == &J::Bool(true) || d.get("fit") == &J::Null && !boxed(&d) && oh <= line_h(size_of(&d)) && ow <= w * k + 1.0) { return one.set("w", J::Num(ow.round() as f64)).set("h", J::Num(oh.round() as f64)); }
        let d = d.set("fit", J::Bool(false)).set("w", J::Num((w * k).round() as f64));
        let nh = if text { self.high(&d, h * k) } else { (h / line_h(was)).floor().max(1.0) * line_h(size_of(&d)) };
        d.set("h", J::Num(nh.round() as f64))
    }
    // how high a text of a set width has to be for all its lines (one with a background or outline keeps the room it had: `h`)
    fn high(&self, d: &J, h: f32) -> f32 {
        let n = laid(&d.clone().set("h", J::Num(8000.0)).set("fit", J::Null).set("bg", J::Null).set("borderW", J::Null), self.words(d)).map_or(h, |l| l.2);
        if boxed(d) { n.max(h) } else { n }
    }
    // `field` of `old` was just set, giving `d`: words and their box kept together
    pub fn edited(&self, old: &J, d: J, field: &str) -> J {
        if !is_words(&d) { return d; }
        let d = if d.get("t").str() == "text" && old.get("fit") == &J::Null && !boxed(old) && self.shown(old).1 > line_h(size_of(old)) { d.set("fit", J::Bool(false)) } else { d }; // (one from before that wraps keeps its width, also while its words are typed again)
        match field {
            "size" | "font" | "bold" | "text" => self.refit(d, size_of(old)),
            "bg" | "borderW" if old.get("fit") == &J::Null && !boxed(old) => self.refit(d, size_of(old)), // (the box is seen from now on: as the frame was, round the words)
            "w" | "h" if live_words(&d) => { // the clock and date have no box of their own: their letters grow
                let (sw, sh) = self.shown(old); let k = if field == "w" { d.get("w").num() as f32 / sw } else { d.get("h").num() as f32 / sh };
                self.refit(old.clone().set("size", J::Num((size_of(old) * k).round().clamp(8.0, 400.0) as f64)), size_of(old))
            }
            "w" | "h" => { let d = d.set("fit", J::Bool(false)); if field == "w" && d.get("t").str() == "text" { let h = self.high(&d, d.get("h").num() as f32); d.set("h", J::Num(h as f64)) } else { d } }
            _ => d,
        }
    }
    // An edge or corner of words dragged (the box at the press: `w0` by `h0`; the edges as in neditor.rs): what to set. A corner makes the letters grow, as with a picture; a text's or the
    // song name's side sets its width; the top or bottom only a box that is seen.
    pub fn pull(d: &J, edge: u8, w0: f32, h0: f32, dx: f32, dy: f32) -> Option<(&'static str, f32)> {
        if !is_words(d) { return None; }
        let (w, h) = (w0 + if edge & 4 != 0 { dx } else if edge & 8 != 0 { -dx } else { 0.0 }, h0 + if edge & 2 != 0 { dy } else if edge & 1 != 0 { -dy } else { 0.0 });
        let (side, tall) = (edge & 12 != 0, edge & 3 != 0);
        if !live_words(d) && side && !tall { return Some(("w", w.max(size_of(d)))); }
        if !live_words(d) && !side && boxed(d) { return Some(("h", h.max(10.0))); }
        let k = if side && tall { (w * w0 + h * h0) / (w0 * w0 + h0 * h0) } else if side { w / w0 } else { h / h0 };
        Some(("size", (size_of(d) * k).round().clamp(8.0, 400.0)))
    }
    // `icon`: an app or game's picture by its id (Home has them), and whether it is a game (round corners)
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, s: &J, page: &str, under: bool, spots: &RefCell<Vec<Spot>>, icon: &dyn Fn(&str) -> Option<(ID2D1Bitmap, bool)>, live: &mut Live) -> Vec<Action> {
        let mut acts = vec![];
        if under { self.page = page.into(); self.sync_fonts(s, &mut acts); self.clicks.clear(); self.next = None; self.viz.clear(); self.live = crate::npieces::words(s, live.song); self.playing = live.song.get("playing").truthy(); }
        let first = live.wg.spots.len();
        if under && !(self.pics.is_empty() && self.asked.is_empty() && self.failed.is_empty()) { // pictures nobody uses any more go (and may be asked again if added back)
            let used: HashSet<String> = self.list(s).iter().filter(|d| d.get("t").str() == "pic").map(|d| d.get("file").str().to_string()).collect();
            self.pics.retain(|f, _| used.contains(f)); self.failed.retain(|f, _| f.starts_with("font:") || used.contains(f)); self.asked.retain(|a| a.strip_prefix("pic:").map_or(true, |f| used.contains(f)));
        }
        let items: Vec<J> = self.list(s).iter().filter(|d| d.get("under").truthy() == under && on_page(d, page)).cloned().collect();
        let editing = crate::neditor::EDITING.load(std::sync::atomic::Ordering::Relaxed);
        for d in &items {
            let n = |k: &str| d.get(k).num() as f32;
            let word = if is_words(d) { laid(d, self.words(d)) } else { None };
            let (px, py) = (n("x") + n("w").max(4.0) / 2.0, n("y") + n("h").max(4.0) / 2.0); // (what it turns round: the middle of its saved box, so a clock that gets wider does not move)
            let r = word.as_ref().map_or(rect(n("x"), n("y"), n("w").max(4.0), n("h").max(4.0)), |l| rect(n("x"), n("y"), l.1, l.2));
            match d.get("t").str() { "app" => self.clicks.push((r, format!("app:{}", d.get("app").str()))), "btn" => self.clicks.push((r, d.get("act").str().to_string())), _ => {} } // (turned or not, the click is its box; in Edit look too: Home leaves them out itself, and another monitor is not drawn again when it closes)
            let (rot, mx, my) = (n("rot"), (r.left + r.right) / 2.0 - px, (r.top + r.bottom) / 2.0 - py);
            let (c, sn) = (rot.to_radians().cos(), rot.to_radians().sin());
            let seen = if rot == 0.0 { r } else { let (dx, dy) = (c * mx - sn * my - mx, sn * mx + c * my - my); D2D_RECT_F { left: r.left + dx, right: r.right + dx, top: r.top + dy, bottom: r.bottom + dy } }; // (turned words: the frame round where their middle went)
            spots.borrow_mut().push(Spot { r: seen, group: "decor", el: d.get("id").str().into(), name: if editing { name_of(d) } else { String::new() }, k: 1.0, from: [r, r] }); // (the name is only shown in Edit look)
            // turned round its middle, and as solid as it says, all of it together
            let mut old = Matrix3x2::default();
            unsafe { rt.GetTransform(&mut old); }
            if rot != 0.0 { unsafe { rt.SetTransform(&(Matrix3x2 { M11: c, M12: sn, M21: -sn, M22: c, M31: px - c * px + sn * py, M32: py - sn * px - c * py } * old)); } }
            let o = if d.get("opacity") == &J::Null { 1.0 } else { n("opacity") / 100.0 };
            if o < 1.0 { gfx::layer(rt, rect(-1e5, -1e5, 2e5, 2e5), o, || self.one(rt, d, r, word.as_ref(), &mut acts, icon, live)); } else { self.one(rt, d, r, word.as_ref(), &mut acts, icon, live); }
            if rot != 0.0 { unsafe { rt.SetTransform(&old); } }
        }
        *(if under { &mut self.cards_under } else { &mut self.cards }) = first..live.wg.spots.len();
        acts
    }
    #[allow(clippy::too_many_arguments)]
    fn one(&mut self, rt: &ID2D1RenderTarget, d: &J, r: D2D_RECT_F, word: Option<&(gfx::Line, f32, f32)>, acts: &mut Vec<Action>, icon: &dyn Fn(&str) -> Option<(ID2D1Bitmap, bool)>, live: &mut Live) {
        let col = |key: &str| -> Option<D2D1_COLOR_F> { let s = d.get(key).str(); (!s.is_empty()).then(|| hex(s, 1.0)) };
        let (w, h, cx, cy) = (r.right - r.left, r.bottom - r.top, (r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        let bw = d.get("borderW").num() as f32;
        let rad = (d.get("radius").num() as f32).min(w.min(h) / 2.0);
        let edge = || if bw > 0.0 { gfx::ring_box(rt, r, rad, bw, col("border").unwrap_or(gfx::c_text())); };
        let back = || if let Some(c) = col("bg") { gfx::fill(rt, r, rad, c); };
        match d.get("t").str() {
            "rect" => { back(); edge(); }
            "ellipse" => unsafe {
                if let Some(b) = col("bg").and_then(|c| gfx::brush(rt, c)) { rt.FillEllipse(&D2D1_ELLIPSE { point: gfx::v2(cx, cy), radiusX: w / 2.0, radiusY: h / 2.0 }, &b); }
                if let (true, Some(b)) = (bw > 0.0, gfx::brush(rt, col("border").unwrap_or(gfx::c_text()))) { rt.DrawEllipse(&D2D1_ELLIPSE { point: gfx::v2(cx, cy), radiusX: (w - bw) / 2.0, radiusY: (h - bw) / 2.0 }, &b, bw, None); }
            },
            "line" => unsafe { // along the box's middle; an arrow head is two short strokes back from the end
                let Some(b) = gfx::brush(rt, col("color").unwrap_or(gfx::c_text())) else { return };
                let t = bw.max(1.0);
                let a = (t * 3.5).max(9.0).min(w / 2.0);
                rt.DrawLine(gfx::v2(r.left, cy), gfx::v2(r.right, cy), &b, t, None);
                let heads = d.get("arrow").num() as u32;
                for (on, x, dir) in [(heads >= 1, r.right, -1.0f32), (heads >= 2, r.left, 1.0)] {
                    if on { for up in [-1.0f32, 1.0] { rt.DrawLine(gfx::v2(x, cy), gfx::v2(x + dir * a, cy + up * a * 0.6), &b, t, None); } }
                }
            },
            "text" | "clock" | "date" | "song" => { back(); edge(); if let Some((l, ..)) = word { gfx::text(rt, l, r.left, r.top, col("color").unwrap_or(gfx::c_text())); } }
            "icon" => {
                back(); edge();
                let size = (w.min(h) * 0.8).max(6.0);
                let Some(f) = icon_font(size) else { return };
                let ch = char::from_u32(d.get("glyph").num() as u32).unwrap_or(' ').to_string();
                if let Some(l) = gfx::line(&f, &ch, size * 4.0, size, 0.0) { gfx::text(rt, &l, cx - l.width / 2.0, cy - size / 2.0, col("color").unwrap_or(gfx::c_text())); }
            }
            "app" => { // the app's own picture, as big as the box allows, in its middle
                back();
                let sd = w.min(h);
                match icon(d.get("app").str()) {
                    Some((b, game)) => { let q = rect(cx - sd / 2.0, cy - sd / 2.0, sd, sd); if game || rad > 0.0 { gfx::draw_rounded(rt, &b, q, if rad > 0.0 { rad } else { sd * 0.16 }); } else { gfx::draw(rt, &b, q, 1.0); } }
                    None => gfx::fill(rt, r, rad.max(sd * 0.16), hex("#ffffff14", 1.0)), // (no longer one of Home's apps, or its picture is still on its way)
                }
                edge();
            }
            "btn" => { // play/pause, previous or next, drawn as the player's own
                back(); edge();
                let sd = w.min(h) * 0.5;
                let p = match d.get("act").str() { "prev" => crate::nhome::PREV, "next" => crate::nhome::NEXT, _ if self.playing => crate::nhome::PAUSE, _ => crate::nhome::PLAY };
                gfx::svg(rt, p, cx - sd / 2.0, cy - sd / 2.0, sd, col("color").unwrap_or(gfx::c_text()));
            }
            "stat" => { back(); edge(); crate::npieces::stat(rt, d, inset(r, d), col("color").unwrap_or(live.acc)); }
            t @ ("weather" | "cal" | "todo") => { back(); edge(); live.wg.piece(rt, if t == "cal" { "calendar" } else { t }, inset(r, d), col("color").unwrap_or(live.acc), live.caret); }
            "viz" => { back(); edge(); let mut m = Matrix3x2::default(); unsafe { rt.GetTransform(&mut m); } self.viz.push((m, inset(r, d), col("color").unwrap_or(live.acc), if d.get("opacity") == &J::Null { 1.0 } else { d.get("opacity").num() as f32 / 100.0 })); }
            "pic" => {
                let file = d.get("file").str();
                match self.pics.get_mut(file) {
                    Some((frames, bmp)) => {
                        // a GIF: the frame for now, by its own times, looping; and when the next is due
                        let total: u64 = frames.iter().map(|f| f.1 as u64).sum();
                        let mut i = 0;
                        if total > 0 && frames.len() > 1 { let now = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64; let mut t = now % total; while t >= frames[i].1 as u64 { t -= frames[i].1 as u64; i += 1; }
                            let at = std::time::Instant::now() + std::time::Duration::from_millis(frames[i].1 as u64 - t); self.next = Some(self.next.map_or(at, |n| n.min(at))); }
                        let still = frames.len() == 1; let px = &mut frames[i].0;
                        if let Some((b, n)) = bmp.as_mut().filter(|b| b.1 != i) { if unsafe { b.CopyFromMemory(None, px.px.as_ptr() as _, px.w * 4) }.is_ok() { *n = i; } else { *bmp = None; } } // (the next frame into the same bitmap: a GIF's are all one size)
                        if bmp.is_none() { *bmp = gfx::bitmap(rt, px, 1.0).map(|b| (b, i)); if still && bmp.is_some() { px.px = vec![]; } } // (a photo's pixels are up to 20 MB: not kept beside the drawn copy)
                        if let Some((b, _)) = bmp { gfx::draw_rounded(rt, b, r, rad); } }
                    None => { gfx::fill(rt, r, rad, hex("#ffffff10", 1.0)); if self.failed.get(file).map_or(true, |t| t.elapsed().as_secs() >= 10) && self.asked.insert(format!("pic:{file}")) { self.failed.remove(file); acts.push(Action::Ask(format!("ed:pic:{file}"), format!("/decor/{file}"), false)); } }
                }
                edge();
            }
            _ => {}
        }
    }
}
// on this page? ("" = every page of the main screen; "mon" = the other monitors, only there)
fn on_page(d: &J, page: &str) -> bool { let p = d.get("page").str(); p == page || p.is_empty() && page != "mon" }
// room inside a piece that was given a background or an outline, so what it shows does not touch the edge
fn inset(r: D2D_RECT_F, d: &J) -> D2D_RECT_F {
    if d.get("bg").str().is_empty() && d.get("borderW").num() <= 0.0 { return r; }
    let p = ((r.right - r.left).min(r.bottom - r.top) * 0.1).min(18.0) + d.get("borderW").num() as f32;
    D2D_RECT_F { left: r.left + p, top: r.top + p, right: (r.right - p).max(r.left + p + 1.0), bottom: (r.bottom - p).max(r.top + p + 1.0) }
}
// Windows' icon font at that size (the first of the two this PC has)
pub fn icon_font(size: f32) -> Option<gfx::Font> { ICON_FONTS.iter().filter_map(|f| crate::neditor::made(f, 400, size)).find(|f| f.found).or_else(|| crate::neditor::made(ICON_FONTS[1], 400, size)) }

#[cfg(test)]
mod tests {
    use super::*;
    fn ids(l: &[J]) -> String { l.iter().map(|d| format!("{}{}", d.get("id").str(), if d.get("under").truthy() { "_" } else { "" })).collect::<Vec<_>>().join(" ") }
    #[test]
    fn order_and_layers() {
        let mut l: Vec<J> = ["a", "b", "c"].iter().map(|id| new_item("rect", id, "home", 100.0, 100.0, "#ff0000")).collect();
        reorder(&mut l, "a", true); assert_eq!(ids(&l), "b a c");
        reorder(&mut l, "c", true); assert_eq!(ids(&l), "b a c"); // already on top
        reorder(&mut l, "a", false); assert_eq!(ids(&l), "a b c");
        reorder(&mut l, "a", false); assert_eq!(ids(&l), "a_ b c"); // the lowest one goes under the page
        reorder(&mut l, "b", false); assert_eq!(ids(&l), "a_ b_ c"); // ...and so does the next, above it
        reorder(&mut l, "b", false); assert_eq!(ids(&l), "b_ a_ c");
        reorder(&mut l, "a", true); assert_eq!(ids(&l), "b_ a c"); // back over the page, lowest there
        reorder(&mut l, "nope", true); assert_eq!(ids(&l), "b_ a c");
        // things of other pages are passed over, and keep their own order
        let mut l: Vec<J> = [("a", "home"), ("m", "media"), ("x", "mon"), ("b", "home"), ("e", "")].iter().map(|(id, page)| new_item("rect", id, page, 100.0, 100.0, "#ff0000")).collect();
        reorder(&mut l, "b", false); assert_eq!(ids(&l), "b a m x e");
        reorder(&mut l, "x", true); assert_eq!(ids(&l), "b a m x e"); // alone on its page
        reorder(&mut l, "m", true); assert_eq!(ids(&l), "b a x e m"); // over the one on every page
        reorder(&mut l, "x", false); assert_eq!(ids(&l), "b a x_ e m");
    }
    #[test]
    fn a_drawn_picture_is_asked_again() {
        let mut d = Decor::default(); let px = |n: usize| gfx::Px { w: 1, h: 1, px: vec![0; n] };
        for (f, p) in [("drawn", vec![(px(0), 0)]), ("waiting", vec![(px(4), 0)]), ("gif", vec![(px(4), 50), (px(4), 50)])] { d.pics.insert(f.into(), (p, None)); d.asked.insert(format!("pic:{f}")); }
        d.forget();
        assert!(!d.pics.contains_key("drawn") && !d.asked.contains("pic:drawn") && d.pics.len() == 2 && d.asked.len() == 2);
    }
    #[test]
    fn a_gif_shows_every_frame_from_one_bitmap() { unsafe {
        let cols = [[10u8, 20, 200, 255], [200, 10, 20, 255], [20, 200, 10, 255]]; let px = |c: [u8; 4]| gfx::Px { w: 8, h: 8, px: c.repeat(64) };
        let mut d = Decor::default(); d.pics.insert("a.gif".into(), (cols.iter().map(|c| (px(*c), 20)).collect(), None));
        let s = J::Obj(vec![("decor".into(), J::Arr(vec![new_item("pic", "p", "home", 0.0, 0.0, "").set("file", J::s("a.gif")).set("x", J::Num(0.0)).set("y", J::Num(0.0)).set("w", J::Num(40.0)).set("h", J::Num(40.0))]))]);
        let (mut wg, song, spots) = (crate::nwidgets::Widgets::new(), J::Null, RefCell::new(vec![])); let (keep, rt) = gfx::offscreen(64, 64, 1.0).unwrap(); let mut seen = HashSet::new(); let mut one = None;
        for _ in 0..200 { if seen.len() == 3 { break; }
            rt.BeginDraw(); rt.Clear(None); d.draw(&rt, &s, "home", false, &spots, &|_| None, &mut Live { wg: &mut wg, song: &song, acc: gfx::rgba(0, 0, 0, 1.0), caret: None }); rt.EndDraw(None, None).unwrap();
            let mut all = vec![0u8; 64 * 64 * 4]; keep.CopyPixels(std::ptr::null(), 64 * 4, &mut all).unwrap(); let c: [u8; 4] = all[(20 * 64 + 20) * 4..][..4].try_into().unwrap();
            let (b, n) = d.pics["a.gif"].1.as_ref().unwrap(); assert_eq!(c, cols[*n]); let at = windows::core::Interface::as_raw(b) as usize; assert_eq!(*one.get_or_insert(at), at); seen.insert(*n); std::thread::sleep(std::time::Duration::from_millis(3)); }
        assert_eq!(seen.len(), 3);
    } }
    // words and their box: a new one fits them, one added before keeps its place and size until it is edited
    #[test]
    fn a_box_fits_its_words() {
        let mut d = Decor { live: ["1:11".into(), "Monday".into(), "A song".into()], ..Default::default() };
        let wh = |j: &J| (j.get("w").num() as f32, j.get("h").num() as f32);
        let c = d.refit(new_item("clock", "c", "", 0.0, 0.0, ""), 96.0);
        assert!(c.get("fit") == &J::Bool(true) && wh(&c).0 < 300.0 && wh(&c).1 == 120.0, "{}", c.js());
        // the time gets wider: the box follows, the saved one (its place, what it turns round) does not
        let narrow = d.shown(&c).0; d.live[0] = "10:58".into(); assert!(d.shown(&c).0 > narrow + 20.0);
        // bigger letters, or a width typed: the box and the letters go together
        let big = d.edited(&c, c.clone().set("size", J::Num(192.0)), "size"); assert!((wh(&big).0 / d.shown(&c).0 - 2.0).abs() < 0.05 && wh(&big).1 == 240.0);
        let half = d.edited(&big, big.clone().set("w", J::Num(wh(&big).0 as f64 / 2.0)), "w"); assert!((size_of(&half) - 96.0).abs() <= 1.0);
        // a clock from before: framed round its words, unless its own box is seen; edited, it fits
        let old = J::parse(r##"{"id":"o","t":"clock","x":10,"y":10,"w":380,"h":120,"size":96}"##);
        assert_eq!(d.shown(&old), d.shown(&c)); let seen = old.clone().set("bg", J::s("#112233")); assert_eq!(d.shown(&seen), (380.0, 120.0));
        assert_eq!(d.edited(&seen, seen.clone().set("opacity", J::Num(50.0)), "opacity"), seen.clone().set("opacity", J::Num(50.0)));
        assert_eq!(wh(&d.edited(&old, seen.clone(), "bg")), d.shown(&c));
        d.live[0] = "10:42 AM".into(); assert!(d.shown(&old) == d.shown(&c) && d.shown(&seen).0 > 380.0); d.live[0] = "10:58".into(); // (never cut short)
        // a text: one line grows with what is typed and wraps when long; one given a width keeps it and gets the lines it needs
        let t = d.refit(new_item("text", "t", "", 0.0, 0.0, ""), 28.0); assert!(wh(&t).0 < 200.0 && wh(&t).1 == 35.0);
        let long = "one two three four five six seven eight nine ten ".repeat(3);
        let l = d.edited(&t, t.clone().set("text", J::Str(long.clone())), "text"); assert!(wh(&l).0 <= 616.0 && wh(&l).0 > 400.0 && wh(&l).1 >= 70.0);
        let n = d.edited(&l, l.clone().set("w", J::Num(300.0)), "w"); assert!(n.get("fit") == &J::Bool(false) && wh(&n).0 == 300.0 && wh(&n).1 > wh(&l).1);
        let b = d.edited(&n, n.clone().set("size", J::Num(56.0)), "size"); assert!(wh(&b).0 == 600.0 && wh(&b).1 >= wh(&n).1 * 1.8);
        // the song name keeps its width whatever plays
        let s = d.refit(new_item("song", "s", "", 0.0, 0.0, ""), 24.0); assert_eq!(wh(&s), (480.0, 30.0)); d.live[2] = "Another, longer song name".into(); assert_eq!(d.shown(&s), (480.0, 30.0));
        // ...one from before too: framed as wide as it is, or its left corner pulled made it jump; and a text that wrapped keeps its width when typed again
        let s = J::parse(r##"{"id":"s","t":"song","x":10,"y":10,"w":480,"h":40,"size":24}"##); assert_eq!(d.shown(&s), (480.0, 30.0)); assert_eq!(wh(&d.edited(&s, s.clone().set("size", J::Num(48.0)), "size")), (960.0, 60.0));
        let o = J::parse(r##"{"id":"w","t":"text","x":10,"y":10,"w":300,"h":400,"size":28}"##).set("text", J::Str(long)); assert_eq!(d.shown(&o).0, 300.0); assert_eq!(wh(&d.edited(&o, o.clone().set("text", J::s("A")), "text")), (300.0, 35.0));
        // the edges: a corner is the letters' size, a text's side its width
        assert_eq!(Decor::pull(&c, 6, 200.0, 100.0, 200.0, 100.0), Some(("size", 192.0))); assert_eq!(Decor::pull(&t, 8, 200.0, 35.0, 50.0, 0.0), Some(("w", 150.0)));
        assert_eq!(Decor::pull(&new_item("rect", "r", "", 0.0, 0.0, ""), 6, 1.0, 1.0, 1.0, 1.0), None);
    }
    #[test]
    fn new_things() {
        let l = vec![new_item("arrow", "d1", "", 200.0, 100.0, "#112233"), new_item("round", "d3", "media", 0.0, 0.0, "#112233")];
        assert_eq!(new_id(&l), "d2");
        assert_eq!((l[0].get("t").str(), l[0].get("arrow").num(), l[0].get("x").num(), l[0].get("y").num()), ("line", 1.0, 80.0, 88.0));
        assert_eq!((l[1].get("t").str(), l[1].get("radius").num(), l[1].get("bg").str(), l[1].get("page").str()), ("rect", 24.0, "#112233", "media"));
        assert_eq!(name_of(&new_item("text", "x", "", 0.0, 0.0, "")), "Text: Your text");
        // things saved as a widget: placed from its own corner, no longer tied to a page or an older widget
        let w = as_widget("Mine", &[new_item("rect", "a", "home", 200.0, 160.0, "").set("g", J::s("w1")), new_item("stat", "b", "home", 400.0, 300.0, "")]);
        let i = w.get("items").arr();
        assert_eq!((i[0].get("x").num(), i[0].get("y").num(), i[1].get("x").num(), i[1].get("y").num()), (0.0, 0.0, 225.0, 125.0));
        assert!(!i[0].has("g") && bounds(i) == (0.0, 0.0, 375.0, 275.0) && new_group(&[J::parse(r#"{"g":"w1"}"#)]) == "w2");
        // every icon is one of the icon font's own letters (the hub refuses any other), and none is listed twice
        assert!(ICONS.iter().all(|i| (0xE000..=0xF8FF).contains(&i.0)));
        let mut seen = std::collections::HashSet::new(); assert!(ICONS.iter().all(|i| seen.insert(i.0)));
    }
}
