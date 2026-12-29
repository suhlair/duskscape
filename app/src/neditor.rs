// ---- Edit look, natively (was pages\main\js\editor.js, html\editor.html, css\editor.css) ----
// settings.styles holds plain values per part: a group id from PARTS (hub\look.js, kept in step here) or "el:" + one
// thing's path. The hub checks them (look.js cleanStyles). The native draw code (nhome.rs, nsearch.rs; nbar.rs reads its
// own three) asks for what applies to a thing it draws (spot() or part()), draws it with those values (moved, zoomed,
// see-through), and so notes where it went (Spot) for the editor to pick it. The editor: a panel that can be dragged
// about, a frame round what is picked (drag it to move, its edges to resize), an outline round what a click would
// pick, undo/redo; and the things you add yourself (ndecor.rs: settings.decor) and your own fonts. Every change is
// drawn at once and saved with POST /settings {styles, decor, fontAll}.
use crate::gfx::{self, hex, rect, rgba, Font, Matrix3x2};
use crate::hub::look::FONTS;
use crate::json::J;
use crate::ncontrols::{DropDown, Mouse, Slider, TextField};
use crate::ndecor::{self, Decor};
use crate::nsearch::Action;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;
use tao::window::CursorIcon;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::*;

// The groups (hub\look.rs PARTS has these and two that are gone, "logo" and "dotsbar", so older themes still load). The letter says what it is, so the panel shows only the rows that do
// something to it: t text, b a box with text in it, p a picture, i an icon or bar, c a container.
pub const PARTS: [(&str, &str, char); 50] = [("top", "Top strip", 'c'), ("dots", "Page dots", 'b'), ("mini", "PC readout", 't'), ("clocksmall", "Small clock", 't'),
    ("hero", "Clock card", 'c'), ("bigclock", "Big clock", 't'), ("bigdate", "Date", 't'), ("songtitle", "Song title", 't'), ("songartist", "Song artist", 't'), ("musicbtn", "Music buttons", 'i'), ("picker", "Output / mic buttons", 'b'),
    ("heading", "Section headings", 't'), ("apptile", "App tiles", 'b'), ("gametile", "Game tiles", 'b'), ("folderbtn", "Folder button", 'b'), ("card", "System cards", 'c'), ("cardnum", "System numbers", 't'), ("dock", "Bottom music bar", 'c'),
    ("menu", "Side menu", 'c'), ("cornerbtn", "Menu and power buttons", 'i'), ("bar", "Taskbar", 'b'), ("baricon", "Taskbar icons", 'b'), ("barlogo", "Taskbar duskscape. logo", 'b'),
    ("music", "Music player", 'c'), ("cover", "Album cover", 'p'), ("progress", "Progress bar", 'i'), ("songtime", "Song times", 't'), ("volume", "Volume slider", 'i'), ("volicon", "Volume icons", 'i'),
    ("upnext", "Up next", 'i'), ("pickicon", "Output / mic icon", 'i'), ("picklabel", "Output / mic label", 't'), ("pickname", "Output / mic device name", 't'), ("pickarrow", "Output / mic arrow", 'i'),
    ("topbtn", "Top strip buttons", 'i'), ("divider", "Section dividers", 'i'), ("widget", "Widgets", 'c'), ("tileicon", "Tile icons", 'p'), ("tilename", "Tile names", 't'),
    ("tilebar", "App bar", 'c'), ("cardlabel", "System labels", 't'), ("cardnote", "System notes", 't'), ("cardbar", "System bars", 'i'), ("cardbtn", "System buttons", 'i'),
    ("libpill", "Games page buttons", 'i'), ("libhero", "Jump back in", 'c'), ("poster", "Game posters", 'p'), ("postername", "Game names", 't'), ("postersmall", "Game playtime", 't'), ("libcount", "Games count", 't')];

// ---- what applies to one drawn thing: its group's values, then its own ("el:" + path) over them ----
#[derive(Clone, Default)]
pub struct Sty { f: Vec<(String, J)>, el: String } // (el: the thing it is for, only noted while Edit look is open)
static NULL: J = J::Null;
// Edit look is open (nhome.rs says so before it paints): a hidden thing is then drawn faintly, so it can be picked and shown again
pub static EDITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
thread_local! { static MADE: RefCell<HashMap<(String, i32, u32), Option<Font>>> = Default::default(); }
// a font in that family, weight and size, made once (None: DirectWrite could not)
pub fn made(family: &str, weight: i32, size: f32) -> Option<Font> {
    MADE.with(|m| m.borrow_mut().entry((family.to_string(), weight, size.to_bits())).or_insert_with(|| gfx::font(family, weight, size)).clone())
}
// your fonts or the one font for everything changed: every font is made again when next asked for
pub fn refont() { MADE.with(|m| m.borrow_mut().clear()); }
impl Sty {
    pub fn of(styles: &J, group: &str, el: &str) -> Sty {
        let mut f: Vec<(String, J)> = vec![];
        let mut add = |j: &J| if let J::Obj(v) = j { for (k, x) in v { match f.iter_mut().find(|e| &e.0 == k) { Some(e) => e.1 = x.clone(), None => f.push((k.clone(), x.clone())) } } };
        add(styles.get(group));
        if !el.is_empty() { add(styles.get(&format!("el:{el}"))); }
        Sty { f, el: String::new() }
    }
    fn get(&self, k: &str) -> &J { self.f.iter().find(|e| e.0 == k).map_or(&NULL, |e| &e.1) }
    pub fn n(&self, k: &str) -> Option<f32> { match self.get(k) { J::Num(v) => Some(*v as f32), _ => None } }
    fn c(&self, k: &str) -> Option<D2D1_COLOR_F> { let s = self.get(k).str(); (!s.is_empty()).then(|| hex(s, 1.0)) }
    pub fn col_of(&self, k: &str, d: D2D1_COLOR_F) -> D2D1_COLOR_F { self.c(k).unwrap_or(d) }
    pub fn col(&self, d: D2D1_COLOR_F) -> D2D1_COLOR_F { self.c("color").unwrap_or(d) }
    pub fn bg(&self, d: D2D1_COLOR_F) -> D2D1_COLOR_F { self.c("bg").unwrap_or(d) }
    pub fn rad(&self, d: f32) -> f32 { self.n("radius").unwrap_or(d) }
    // "Hide this" in Edit look: not drawn and not clickable (outside Edit look)
    pub fn hidden(&self) -> bool { self.n("hide").is_some_and(|h| h > 0.0) }
    // left out by layout Empty (nhome.rs): not drawn even in Edit look, and can't be picked there
    pub fn gone(&self) -> bool { self.n("hide").is_some_and(|h| h >= 2.0) }
    fn zoom(&self) -> f32 { self.n("zoom").map_or(1.0, |z| z / 100.0) }
    // the box with its dragged size (CSS width/height; its top-left stays)
    pub fn boxed(&self, r: D2D_RECT_F) -> D2D_RECT_F { D2D_RECT_F { right: self.n("w").map_or(r.right, |w| r.left + w), bottom: self.n("h").map_or(r.bottom, |h| r.top + h), ..r } }
    // where it shows: zoomed round its middle, then moved (as begin() draws it)
    pub fn vis(&self, r: D2D_RECT_F) -> D2D_RECT_F {
        let (z, cx, cy) = (self.zoom(), (r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        let (dx, dy) = (self.n("x").unwrap_or(0.0), self.n("y").unwrap_or(0.0));
        D2D_RECT_F { left: cx + (r.left - cx) * z + dx, right: cx + (r.right - cx) * z + dx, top: cy + (r.top - cy) * z + dy, bottom: cy + (r.bottom - cy) * z + dy }
    }
    // its background and edge, for a thing that has none of its own (text): drawn only if Edit look gave one
    pub fn decor(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F) { self.decor_r(rt, r, 0.0); }
    // ...or over its own box, round as that is (`rad`) unless Edit look says otherwise
    pub fn decor_r(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, rad: f32) {
        let rad = self.rad(rad);
        if let Some(c) = self.c("bg") { gfx::fill(rt, r, rad, c); }
        self.border(rt, r, rad, None);
    }
    // the edge: Edit look's colour and thickness over the thing's own (`d`; none: a colour alone makes CSS's 3px "medium" one)
    pub fn border(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, rad: f32, d: Option<D2D1_COLOR_F>) {
        let w = self.n("borderW");
        let Some(c) = self.c("border").or(d).or_else(|| w.filter(|w| *w > 0.0).map(|_| self.col(gfx::c_text()))) else { return };
        let w = w.unwrap_or(if d.is_some() { 1.0 } else { 3.0 });
        if w <= 0.0 { return; }
        if w == 1.0 { gfx::border(rt, r, rad, c); } else { gfx::ring_box(rt, r, rad, w, c); }
    }
    // the thing's font in Edit look's family, size and boldness (None: unchanged)
    pub fn font(&self, base: &Font) -> Option<Font> {
        let fam = self.get("font").str();
        let bold = match self.get("bold") { J::Bool(b) => Some(*b), _ => None };
        if fam.is_empty() && self.n("size").is_none() && bold.is_none() { return None; }
        made(if fam.is_empty() { &base.family } else { fam }, bold.map_or(base.weight, |b| if b { 700 } else { 400 }), self.n("size").unwrap_or(base.size))
    }
    // a line of text in that font, its line height and spacing grown with it
    pub fn line(&self, base: &Font, text: &str, max_w: f32, lh: f32, sp: f32) -> Option<gfx::Line> {
        match self.font(base) { Some(f) => { let k = f.size / base.size; gfx::line(&f, text, max_w * k.max(1.0), (lh * k).floor().max(1.0), sp * k) } None => gfx::line(base, text, max_w, lh, sp) }
    }
    // the line height `lh` would grow to
    pub fn lh(&self, base: &Font, lh: f32) -> f32 { self.n("size").map_or(lh, |s| (lh * s / base.size).floor().max(1.0)) }
}
// Drawing one thing with its Edit look: moved and zoomed (round its middle), and as solid as "Solidness %" says, all of
// it together (CSS opacity). begin() before its drawing, end() after.
pub struct Scope { old: Option<Matrix3x2>, layer: bool, none: bool, open: usize }
// While Edit look is open: the things being drawn right now (begin() to end()), and what each thing was drawn inside of. A thing moves with what it is
// inside, so of several picked at once only the outer one is moved. The boxes can't tell: Output and Mic can stand in the clock card's box without being part of it.
#[derive(Default)]
struct Nest { open: Vec<String>, up: HashMap<String, String> }
thread_local! { static NEST: RefCell<Nest> = Default::default(); }
fn note(st: &mut Sty, el: &str) {
    if !EDITING.load(std::sync::atomic::Ordering::Relaxed) { return; }
    st.el = el.into();
    NEST.with(|n| { let n = &mut *n.borrow_mut(); match n.open.last() { Some(o) => { n.up.insert(el.into(), o.clone()); } None => { n.up.remove(el); } } });
}
// is `el` drawn inside a thing `hit` says yes to (at any depth)?
fn held(el: &str, hit: impl Fn(&str) -> bool) -> bool {
    NEST.with(|n| { let n = n.borrow(); let mut at = el; for _ in 0..8 { match n.up.get(at) { Some(o) if hit(o) => return true, Some(o) => at = o, None => return false } } false })
}
pub fn begin(rt: &ID2D1RenderTarget, st: &Sty, r: D2D_RECT_F) -> Scope {
    let (z, dx, dy) = (st.zoom(), st.n("x").unwrap_or(0.0), st.n("y").unwrap_or(0.0));
    let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
    scope(rt, st, (z != 1.0 || dx != 0.0 || dy != 0.0).then(|| Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: cx * (1.0 - z) + dx, M32: cy * (1.0 - z) + dy }))
}
fn scope(rt: &ID2D1RenderTarget, st: &Sty, m: Option<Matrix3x2>) -> Scope {
    let mut sc = Scope { old: None, layer: false, none: false, open: 0 };
    if !st.el.is_empty() { NEST.with(|n| { let o = &mut n.borrow_mut().open; sc.open = o.len() + 1; o.push(st.el.clone()); }); }
    if let Some(m) = m {
        let mut old = Matrix3x2::default();
        unsafe { rt.GetTransform(&mut old); rt.SetTransform(&(m * old)); }
        sc.old = Some(old);
    }
    let o = st.n("opacity").map_or(1.0, |o| o / 100.0);
    let o = if st.hidden() { if EDITING.load(std::sync::atomic::Ordering::Relaxed) && !st.gone() { 0.22 } else { 0.0 } } else { o };
    if o <= 0.0 { unsafe { rt.PushAxisAlignedClip(&rect(0.0, 0.0, 0.0, 0.0), D2D1_ANTIALIAS_MODE_ALIASED); } sc.none = true; } // (hidden: clipped to nothing. A layer would hold a picture as big as the window, for nothing)
    else if o < 1.0 { unsafe {
        if let Ok(l) = rt.CreateLayer(None) {
            let p = D2D1_LAYER_PARAMETERS { contentBounds: rect(-1e6, -1e6, 2e6, 2e6), geometricMask: std::mem::ManuallyDrop::new(None), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(), opacity: o, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS_NONE };
            rt.PushLayer(&p, &l); sc.layer = true;
        }
    } }
    sc
}
pub fn end(rt: &ID2D1RenderTarget, sc: Scope) {
    unsafe {
        if sc.layer { rt.PopLayer(); } if sc.none { rt.PopAxisAlignedClip(); }
        if let Some(o) = sc.old { rt.SetTransform(&o); }
    }
    if sc.open > 0 { NEST.with(|n| n.borrow_mut().open.truncate(sc.open - 1)); }
}
// where a thing was drawn, for the editor to pick: its group, its own path ("" = only the group), its name; k: how
// much what it is drawn inside is zoomed (a drag across the screen moves it that much less)
// from: its box as the page's own code knows it (as drawn; as Edit look moved it inside what holds it): a click area noted with either follows it
#[derive(Clone)]
pub struct Spot { pub r: D2D_RECT_F, pub group: &'static str, pub el: String, pub name: String, pub k: f32, pub from: [D2D_RECT_F; 2] }
// The click areas the page noted while drawing, put where their things are seen: one that is a thing's own box follows
// that thing through every move and zoom of it and of what it is inside; any other goes through `other` (the page's own
// scroll and zoom).
pub fn place_hits<T>(hits: &mut [(D2D_RECT_F, T)], spots: &[Spot], other: impl Fn(D2D_RECT_F) -> D2D_RECT_F) {
    let same = |a: &D2D_RECT_F, b: &D2D_RECT_F| (a.left - b.left).abs() < 0.01 && (a.top - b.top).abs() < 0.01 && (a.right - b.right).abs() < 0.01 && (a.bottom - b.bottom).abs() < 0.01;
    for h in hits { h.0 = match spots.iter().find(|s| s.from.iter().any(|f| same(f, &h.0))) { Some(s) => s.r, None => other(h.0) }; }
}
// where `r` is seen on screen: through the page's scroll and zoom and any moved thing it is being drawn inside
pub fn seen(rt: &ID2D1RenderTarget, r: D2D_RECT_F) -> (D2D_RECT_F, f32) {
    let mut m = Matrix3x2::default();
    unsafe { rt.GetTransform(&mut m); } let b = gfx::BASE.get(); m.M31 -= b.0; m.M32 -= b.1;
    (D2D_RECT_F { left: r.left * m.M11 + m.M31, right: r.right * m.M11 + m.M31, top: r.top * m.M22 + m.M32, bottom: r.bottom * m.M22 + m.M32 }, m.M11)
}
// One thing about to be drawn at `r`: its Edit look, its box (with a dragged size), and its Spot noted. The caller
// draws it between begin() and end(), with the look's colours, in the box.
pub fn spot(rt: &ID2D1RenderTarget, styles: &J, spots: &RefCell<Vec<Spot>>, group: &'static str, el: &str, name: &str, r: D2D_RECT_F) -> (Sty, D2D_RECT_F) {
    let mut st = Sty::of(styles, group, el); note(&mut st, el);
    let b = st.boxed(r);
    let (sr, k) = seen(rt, st.vis(b));
    spots.borrow_mut().push(Spot { r: sr, group, el: el.into(), name: name.into(), k, from: [st.vis(r), st.vis(b)] });
    (st, b)
}
// ...or a thing whose drawing code knows nothing of Edit look (a picture, an icon, a bar): what is drawn at `r` until
// end() is moved and stretched to where Edit look put it, see-through as it says, on its background if it has one;
// end() draws its outline. `vis`: where it ends up (for its click). `rad`: how round it is by itself.
pub struct Part { pub st: Sty, pub vis: D2D_RECT_F, r: D2D_RECT_F, rad: f32, sc: Scope }
#[allow(clippy::too_many_arguments)]
pub fn part(rt: &ID2D1RenderTarget, styles: &J, spots: &RefCell<Vec<Spot>>, group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32) -> Part {
    let mut st = Sty::of(styles, group, el); note(&mut st, el);
    let vis = st.vis(st.boxed(r));
    let (sr, k) = seen(rt, vis);
    spots.borrow_mut().push(Spot { r: sr, group, el: el.into(), name: name.into(), k, from: [r, vis] });
    let (sx, sy) = ((vis.right - vis.left) / (r.right - r.left).max(0.01), (vis.bottom - vis.top) / (r.bottom - r.top).max(0.01));
    let sc = scope(rt, &st, (sx != 1.0 || sy != 1.0 || vis.left != r.left || vis.top != r.top).then(|| Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: vis.left - r.left * sx, M32: vis.top - r.top * sy }));
    let rad = st.rad(rad);
    if let Some(c) = st.c("bg") { gfx::fill(rt, r, rad, c); }
    Part { st, vis, r, rad, sc }
}
impl Part {
    pub fn end(self, rt: &ID2D1RenderTarget) { self.st.border(rt, self.r, self.rad, None); end(rt, self.sc); }
}

// ---- picking (plain functions, tested below) ----
fn inside(r: &D2D_RECT_F, x: f32, y: f32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }
fn area(r: &D2D_RECT_F) -> f32 { (r.right - r.left).max(0.0) * (r.bottom - r.top).max(0.0) }
fn holds(out: &D2D_RECT_F, r: &D2D_RECT_F) -> bool { out.left <= r.left + 0.5 && out.right >= r.right - 0.5 && out.top <= r.top + 0.5 && out.bottom >= r.bottom - 0.5 }
// everything under (x, y), the smallest first (of two the same size: the one drawn later, which is on top)
fn under(spots: &[Spot], x: f32, y: f32) -> Vec<usize> {
    let mut v: Vec<usize> = (0..spots.len()).rev().filter(|&i| inside(&spots[i].r, x, y)).collect();
    v.sort_by(|&a, &b| area(&spots[a].r).partial_cmp(&area(&spots[b].r)).unwrap_or(std::cmp::Ordering::Equal));
    v
}
// What a click at (x, y) picks: the smallest thing there, so a big picked area never hides what is inside it. `again`:
// the same place clicked once more: one step out from the picked thing (`cur`: its group and path) to what holds it,
// and from the outermost back to the smallest.
pub fn pick_at(spots: &[Spot], x: f32, y: f32, cur: Option<(&str, &str)>, again: bool) -> Option<usize> {
    let v = under(spots, x, y);
    let at = cur.filter(|_| again).and_then(|(g, e)| v.iter().position(|&i| spots[i].group == g && spots[i].el == e));
    match at { Some(p) => v.get((p + 1) % v.len()).copied(), None => v.first().copied() }
}
// the things a spot is inside of, the outermost first, then the spot itself ("Clock card > Music player > Album cover")
pub fn chain(spots: &[Spot], i: usize) -> Vec<usize> {
    let me = &spots[i];
    let mut v: Vec<usize> = (0..spots.len()).filter(|&j| j != i && holds(&spots[j].r, &me.r) && area(&spots[j].r) > area(&me.r) + 1.0).collect();
    v.sort_by(|&a, &b| area(&spots[b].r).partial_cmp(&area(&spots[a].r)).unwrap_or(std::cmp::Ordering::Equal));
    v.push(i);
    v
}

// ---- the editor ----
#[derive(Clone, Copy, PartialEq)]
enum Kind { Color, Range(f32, f32), Font, Check, Words, Arrow, Pick(&'static [(&'static str, &'static str)]) }
#[derive(Clone, Copy)]
struct Row { f: &'static str, label: &'static str, kind: Kind, sec: i32 }
const SECS: [&str; 5] = ["WHAT IT SHOWS", "POSITION & SIZE", "COLOURS", "TEXT", "SHAPE"]; // (a row's `sec` is one less: the first is -1's)
// The rows that do something to a thing of kind `k` (PARTS' letters; capitals: a thing you added: T text, R shape,
// E circle, L line, I icon, P picture, S PC stat, Q weather, calendar, to-do or visualizer). The others are left out, not greyed.
fn rows(k: char) -> Vec<Row> {
    let dc = k.is_ascii_uppercase();
    let mut v = vec![];
    let mut add = |on: bool, f: &'static str, label: &'static str, kind: Kind, sec: i32| if on { v.push(Row { f, label, kind, sec }); };
    add(k == 'S', "what", "Reading", Kind::Pick(&crate::npieces::STATS), -1);
    add(k == 'S', "show", "Shown as", Kind::Pick(&crate::npieces::SHOWS), -1);
    add(!dc && k != ' ', "zoom", "Size %", Kind::Range(50.0, 250.0), 0);
    add(dc, "rot", "Turn \u{b0}", Kind::Range(-180.0, 180.0), 0);
    add("tbicTRIEWSQ".contains(k), "bg", if "RE".contains(k) { "Fill" } else { "Background" }, Kind::Color, 1);
    add("tbiTILWSQ".contains(k), "color", match k { 'S' | 'Q' => "Accent colour", 't' | 'b' | 'T' | 'W' => "Text colour", 'L' => "Line colour", _ => "Icon colour" }, Kind::Color, 1);
    add(k != 'L' && k != ' ', "border", "Outline colour", Kind::Color, 1);
    add(k != ' ', "opacity", "Solidness %", Kind::Range(10.0, 100.0), 1);
    add(k == 'T', "text", "Words", Kind::Words, 2);
    add("tbTWS".contains(k), "font", "Font", Kind::Font, 2);
    add("tbTW".contains(k), "size", "Text size", Kind::Range(8.0, if dc { 400.0 } else { 160.0 }), 2);
    add("tbTWS".contains(k), "bold", "Bold", Kind::Check, 2);
    add(k != ' ', "borderW", if k == 'L' { "Thickness" } else { "Outline width" }, Kind::Range(if k == 'L' { 1.0 } else { 0.0 }, if dc { 40.0 } else { 8.0 }), 3);
    add(k != 'L' && k != 'E' && k != ' ', "radius", "Roundness", Kind::Range(0.0, if dc { 400.0 } else { 60.0 }), 3);
    add(k == 'L', "arrow", "Arrow ends", Kind::Arrow, 3);
    v
}
const ADD: [(&str, &str); 17] = [("text", "Text"), ("rect", "Rectangle"), ("round", "Rounded rectangle"), ("ellipse", "Circle"), ("line", "Line"), ("arrow", "Arrow"), ("icon", "Icon\u{2026}"), ("pic", "Picture\u{2026}"),
    ("clock", "Clock"), ("date", "Date"), ("app", "App\u{2026}"), ("song", "Song name"), ("btn", "Music button\u{2026}"), ("stat", "PC stat\u{2026}"), ("live", "Weather, calendar\u{2026}"), ("mine", "My widgets\u{2026}"), ("whole", "Whole part\u{2026}")]; // (whole: layout Empty only)
const BTNS: [(&str, &str); 3] = [("toggle", "Play / pause"), ("prev", "Previous"), ("next", "Next")];
const LIVE: [(&str, &str); 4] = [("weather", "Weather"), ("cal", "Calendar"), ("todo", "To-do"), ("viz", "Music visualizer")];
// layout Empty's parts, added back whole (settings.blankParts; hub\settings.rs BLANK_PARTS)
const WHOLE: [(&str, &str); 9] = [("clock", "Clock and date"), ("apps", "Apps"), ("music", "Music player"), ("sound", "Sound (Output and Mic)"), ("games", "Games"), ("widgets", "Widgets"), ("folders", "Folders"), ("files", "Files"), ("top", "Top strip (pages, menu, power)")];
// the Add list's lines: every one, but "Whole part" only on Home in layout Empty
fn adds(s: &J, page: &str) -> Vec<usize> { (0..ADD.len()).filter(|&i| ADD[i].0 != "whole" || page == "home" && s.get("layout").str() == "blank").collect() }
#[derive(Clone, Copy, PartialEq)]
enum B { Head, Prev, Next, Done, Undo, Redo, Add, AddItem(usize), One, All, Part, Crumb(usize), Ctl(&'static str), X(&'static str), Num(&'static str), ResetBox, ResetPart, ResetAll, Hide,
    Fwd, Back, Dup, Del, SaveW, ExportW, Apart, Other, EveryPage, FontAll, FontX(usize), Icon(u32), IconBox, IconClose, Quiet }
struct Drag { edge: u8, mx: f32, my: f32, x0: f32, y0: f32, vis: D2D_RECT_F, z: f32, k: f32, moved: bool, old: String, still: Vec<Spot> }   // edge: 1 n, 2 s, 4 e, 8 w (0: move); the look before it; what was drawn at the press
struct IconPick { q: TextField, scroll: f32, max: f32, r: D2D_RECT_F }
fn icon_pick() -> IconPick { IconPick { q: TextField::new("Search icons"), scroll: 0.0, max: 0.0, r: rect(0.0, 0.0, 0.0, 0.0) } }
const HELP: &str = "Click a thing to pick it; click the same spot again for what it is inside. Drag it to move, its edges to resize. Arrow keys nudge (Shift: 10), Esc lets go, Del removes a thing you added. Drag a box from an empty spot to pick all it touches (or Ctrl+click): they move together, and things you added can be saved as a widget.";
pub struct Editor {
    pub on: bool,
    pub spots: Vec<Spot>,   // what the last frame drew (nhome.rs)
    pub step: i32,          // ‹ or › pressed: Home moves a page (and sets this back to 0)
    pub decor: Decor,       // the things you added, their pictures, your fonts (ndecor.rs)
    pub other: bool,        // showing the pieces of your other monitors instead of this page
    pub apps: Vec<(String, String)>, // Home's apps, then its games: id and name (+ Add > App)
    key: String,            // what is being restyled: a PARTS id, "el:" + one thing's path, "dc:" + an added thing's id, or "" (nothing)
    pick: Option<Spot>,     // the thing clicked (framed)
    more: Vec<String>, pub ctrl: bool, // the others picked with it (a box dragged round them, Ctrl+click), as `pick_id` writes them; and is Ctrl held
    band: Option<(f32, f32)>, // where the mouse went down on an empty spot: a box is dragged from there
    clicked: Option<(f32, f32)>, // where the last click picked (the same place again: one step out)
    mouse: Option<(f32, f32)>, alt: bool,
    btns: Vec<(D2D_RECT_F, B)>, panel: D2D_RECT_F, down: Option<B>,
    at: Option<(f32, f32)>, pan: Option<(f32, f32)>, left: bool, // where the panel was dragged to; being dragged (the grip's offset); else: flipped to the left
    scroll: f32, scroll_max: f32,
    sliders: HashMap<&'static str, Slider>, slide: Option<(&'static str, f32, f32, String)>, // the row whose slider is dragged (its range), and the look before it
    typing: Option<(&'static str, TextField, String)>, // a number or the words being typed (the field, the box, the look before)
    drag: Option<Drag>, guides: (Option<f32>, Option<f32>),
    past: Vec<String>, next: Vec<String>,
    cancelled: bool, // Esc stopped a drag: the mouse release that follows picks nothing
    nudge: Option<(Instant, Instant, bool)>, // arrow keys held: (last key, last save, a save still owed)
    add_open: bool, icons: Option<IconPick>, sure: Option<((), Instant)>, sure_font: Option<(usize, Instant)>, font_for: &'static str, font_to: Option<(String, &'static str)>, // font_to: what a font file being picked is for (key, font_for)
    fonts: Option<[Font; 6]>, // 14px, 15px bold, 12px, 11px semi-bold (names, headings), 14px bold, the icons
    sw: f32, sh: f32, // the screen, as last drawn (its middle is a line-up guide)
    shadow: Option<((u32, u32), Option<(ID2D1Bitmap, f32)>)>,
    demo_el: Option<String>, demo_all: Option<String>, // (the snapshot check)
}
static NO_STYLES: J = J::Obj(Vec::new());
fn styles(s: &J) -> &J { match s.get("styles") { o @ J::Obj(_) => o, _ => &NO_STYLES } }
// the limits the hub keeps (clean_styles / clean_decor in hub\look.rs): a part's x,y +-4000 and w,h 10..4000; an added thing's x,y -4000..8000 and w,h 10..8000
fn limit(field: &str, n: f64, decor: bool) -> f64 { let hi = if decor { 8000.0 } else { 4000.0 }; match field { "x" | "y" => n.clamp(-4000.0, hi), "w" | "h" => n.clamp(10.0, hi), _ => n } }
fn without(j: J, key: &str) -> J { match j { J::Obj(mut v) => { v.retain(|e| e.0 != key); J::Obj(v) } o => o } }
fn part_of(id: &str) -> Option<&'static (&'static str, &'static str, char)> { PARTS.iter().find(|p| p.0 == id) }
fn part_name(id: &str) -> &'static str { part_of(id).map_or("", |p| p.1) }
fn overlap(a: &D2D_RECT_F, b: &D2D_RECT_F) -> bool { a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom }
// a drawn thing's name in what is picked: an added thing's id, or "el:" + the path of a part of duskscape. itself (as its key in the styles)
fn pick_id(sp: &Spot) -> String { if sp.group == "decor" { sp.el.clone() } else { format!("el:{}", sp.el) } }
fn span(a: (f32, f32), b: (f32, f32)) -> D2D_RECT_F { D2D_RECT_F { left: a.0.min(b.0), top: a.1.min(b.1), right: a.0.max(b.0), bottom: a.1.max(b.1) } }
// What a box dragged from `from` picks: all it touches. Not what the whole box is within, nor the card it was begun on (those are its background),
// nor a thing inside another caught one (it goes along with that).
fn caught(spots: &[Spot], b: &D2D_RECT_F, from: (f32, f32)) -> Vec<usize> {
    let ground = |s: &Spot| holds(&s.r, b) || s.group != "decor" && part_of(s.group).is_some_and(|p| p.2 == 'c') && inside(&s.r, from.0, from.1);
    let v: Vec<usize> = (0..spots.len()).filter(|&i| area(&spots[i].r) > 1.0 && overlap(&spots[i].r, b) && !ground(&spots[i])).collect();
    let own: std::collections::HashSet<&str> = v.iter().map(|&i| &spots[i]).filter(|s| s.group != "decor").map(|s| s.el.as_str()).collect();
    v.into_iter().filter(|&i| spots[i].group == "decor" || !held(&spots[i].el, |o| own.contains(o))).collect()
}
fn num(v: f32) -> J { J::Num(v.round() as f64) }
impl Editor {
    // the drawing surface was made again: the panel's shadow and the added pictures belonged to the old one
    pub fn forget(&mut self) { self.shadow = None; self.decor.forget(); }
    pub fn new() -> Editor {
        Editor { on: false, other: false, spots: vec![], step: 0, decor: Decor::default(), apps: vec![], key: String::new(), pick: None, more: vec![], ctrl: false, band: None, clicked: None, mouse: None, alt: false, btns: vec![], panel: rect(0.0, 0.0, 0.0, 0.0), down: None,
            at: None, pan: None, left: false, scroll: 0.0, scroll_max: 0.0, sliders: HashMap::new(), slide: None, typing: None, drag: None, guides: (None, None), past: vec![], next: vec![], cancelled: false, nudge: None,
            add_open: false, icons: None, sure: None, sure_font: None, font_for: "font", font_to: None, fonts: None, shadow: None, sw: 0.0, sh: 0.0, demo_el: None, demo_all: None }
    }
    // (the snapshot check) "--edit WHAT": a group's id; "el:PATH": that one thing picked; "add": the Add list open; "icons": the icon
    // grid; "decor" or "decor:N": sample added things (the Nth picked); "font:FILE" / "fontall:FILE": that font file as one of yours
    // (used by the sample text / by everything)
    pub fn demo(&mut self, what: &str) {
        self.mouse = Some((-1.0, -1.0));
        let font = |f: &str| std::fs::read(f).ok().and_then(|b| { let n = gfx::font_name(&b)?; gfx::own_fonts(&["demo".to_string()], Some(("demo", &b))); refont(); Some(n) });
        let sample = |font: &str| J::parse(&format!(r##"[{{"id":"d1","t":"rect","page":"","under":true,"x":90,"y":110,"w":300,"h":170,"radius":28,"bg":"#1d4ed8","opacity":70}},
            {{"id":"d2","t":"text","page":"","x":112,"y":128,"w":260,"h":80,"text":"Your own words","size":30,"color":"#f5f5f6","bold":true,"font":"{font}"}},
            {{"id":"d3","t":"line","page":"","x":110,"y":330,"w":240,"h":24,"color":"#facc15","borderW":4,"arrow":1,"rot":-12}},
            {{"id":"d4","t":"icon","page":"","x":300,"y":200,"w":64,"h":64,"glyph":60241,"color":"#fb7185"}},
            {{"id":"d5","t":"ellipse","page":"","x":120,"y":400,"w":110,"h":110,"border":"#34d399","borderW":5}}]"##));
        match what.split_once(':') {
            Some(("el", p)) => self.demo_el = Some(p.to_string()),
            Some(("box" | "boxing", _)) => self.demo_el = Some(what.to_string()), // ("box:10,20,300,400": picked with a box from there to there; "boxing:...": still being dragged)
            Some(("font", f)) => { self.decor.demo = Some(sample(&font(f).unwrap_or_default())); self.key = "dc:d2".into(); }
            Some(("fontall", f)) => self.demo_all = font(f),
            Some(("decor", n)) => { self.decor.demo = Some(sample("")); self.key = format!("dc:d{n}"); }
            _ => match what {
                "add" => self.add_open = true,
                "other" => self.other = true, // (the other monitors' pieces)
                "icons" => self.icons = Some(icon_pick()),
                "decor" => { self.decor.demo = Some(sample("")); self.key = "dc:d3".into(); }
                _ => { self.key = what.into(); if let Some(g) = part_of(what) { self.pick = Some(Spot { r: rect(0.0, 0.0, 0.0, 0.0), group: g.0, el: String::new(), name: g.1.into(), k: 1.0, from: [rect(0.0, 0.0, 0.0, 0.0); 2] }); } }
            },
        }
    }
    pub fn open(&mut self) -> Vec<Action> { self.on = true; vec![Action::Toast("Click anything; click the same spot again to step out to what it is inside".into()), Action::Redraw] }
    // a whole look was put on (theme, preset, reset, restore): the steps belong to the old one and would put its pieces on the new
    pub fn forget_steps(&mut self) { self.past.clear(); self.next.clear(); }
    // the one font for everything, from the settings: true if it changed (the caller makes its fonts again)
    // (Style "Neon": its own font, Oxanium, unless you chose one for everything)
    pub fn font_all(&mut self, s: &J) -> bool { let own = self.demo_all.as_deref().unwrap_or(s.get("fontAll").str()); let ch = gfx::font_all(if own.is_empty() && gfx::neon_style(s) && gfx::builtin_font() { "Oxanium" } else { own }); if ch { refont(); self.fonts = None; } ch }
    fn dc(&self) -> Option<&str> { self.key.strip_prefix("dc:") }
    // every added thing a move, copy or removal is for: the picked ones, and all of each widget they belong to
    fn set(&self, s: &J) -> Vec<String> {
        let Some(id) = self.dc() else { return vec![] };
        let list = self.decor.list(s);
        let picked = |d: &J| d.get("id").str() == id || self.more.iter().any(|m| m == d.get("id").str());
        let groups: Vec<&str> = list.iter().filter(|d| picked(d)).map(|d| d.get("g").str()).filter(|g| !g.is_empty()).collect();
        list.iter().filter(|d| picked(d) || groups.contains(&d.get("g").str())).map(|d| d.get("id").str().to_string()).collect()
    }
    // the parts of duskscape. itself picked along with it, that are on screen
    fn own(&self) -> Vec<Spot> { self.more.iter().filter_map(|m| m.strip_prefix("el:")).filter_map(|el| self.spots.iter().find(|p| p.el == el && p.group != "decor").cloned()).collect() }
    // everything a move takes along, as `pick_id` writes it
    fn all(&self, s: &J) -> Vec<String> { let mut v = self.set(s); if self.key.starts_with("el:") { v.push(self.key.clone()); } v.extend(self.own().iter().map(pick_id)); v }
    fn things(&self, s: &J) -> Vec<J> { self.decor.list(s).to_vec() }
    // the values of what is being edited as saved (a part's own, or the added thing)
    fn mine(&self, s: &J) -> J { match self.dc() { Some(id) => self.decor.list(s).iter().find(|d| d.get("id").str() == id).cloned().unwrap_or(J::Null), None => styles(s).get(&self.key).clone() } }
    // ...and as drawn: its group's under its own
    fn sty(&self, s: &J) -> Sty {
        if self.dc().is_some() { return Sty { f: match self.mine(s) { J::Obj(v) => v, _ => vec![] }, ..Default::default() }; }
        match (self.key.strip_prefix("el:"), &self.pick) { (Some(el), Some(p)) => Sty::of(&styles(s), p.group, el), _ => Sty::of(&styles(s), &self.key, "") }
    }
    fn kind(&self, s: &J) -> char {
        if self.dc().is_some() { return match self.mine(s).get("t").str() { "text" => 'T', "rect" => 'R', "ellipse" => 'E', "line" => 'L', "icon" | "btn" => 'I', "pic" | "app" => 'P', "clock" | "date" | "song" => 'W', "stat" => 'S', "weather" | "cal" | "todo" | "viz" => 'Q', _ => ' ' }; } // (W: words that keep themselves up to date, so no Words row)
        let g = if self.key.starts_with("el:") { self.pick.as_ref().map_or("", |p| p.group) } else { self.key.as_str() };
        part_of(g).map_or(' ', |p| p.2)
    }
    // everything Edit look saves, as text: the undo steps, and what is sent to the hub
    fn state(s: &J) -> String { format!("{{\"styles\":{},\"decor\":{},\"fontAll\":{}}}", styles(s).js(), J::Arr(s.get("decor").arr().to_vec()).js(), crate::json_text(s.get("fontAll").str())) }
    // ...and with the parts hidden from Home: only "Reset everything" changes those, so only its own undo step has them (they can be hidden and shown outside Edit look too)
    fn whole(s: &J) -> String { J::parse(&Self::state(s)).set("hiddenSections", J::Arr(s.get("hiddenSections").arr().to_vec())).js() }
    fn restore(s: &mut J, old: &str) { let o = J::parse(old); if o.has("hiddenSections") { *s = s.clone().set("hiddenSections", o.get("hiddenSections").clone()); } *s = s.clone().set("styles", o.get("styles").clone()).set("decor", o.get("decor").clone()).set("fontAll", J::s(o.get("fontAll").str())); }
    // something on screen that is not saved yet: words being typed, a drag, a slider held, the last arrow key
    pub fn unsaved(&self) -> bool { self.on && (self.typing.is_some() || self.drag.is_some() || self.slide.is_some() || self.nudge.is_some_and(|n| n.2)) }
    fn save(s: &J) -> Action { Action::Send("settings".into(), "/settings".into(), Self::state(s)) }
    // a value of what is being edited set (None: back to normal), drawn at once
    // (a move takes the parts of duskscape. picked along with it as far across the screen; a resize is only for the one picked)
    fn put(&self, s: &mut J, field: &str, v: Option<J>) {
        let own = if matches!(field, "x" | "y") && v.is_some() && !self.drag.as_ref().is_some_and(|d| d.edge != 0) { self.own() } else { vec![] };
        if own.is_empty() { return self.put_one(s, field, v); }
        let at = |s: &J| self.sty(s).n(field).unwrap_or(0.0);
        let was = at(s); self.put_one(s, field, v);
        let by = (at(s) - was) * self.framed().map_or(1.0, |f| f.k);
        let mut all = styles(s).clone();
        for p in own { // (not rounded here: a drag comes in small steps, and the hub rounds what it saves)
            let to = Sty::of(&all, p.group, &p.el).n(field).unwrap_or(0.0) + by / p.k.max(0.01); let key = pick_id(&p);
            let o = match all.get(&key) { o @ J::Obj(_) => o.clone(), _ => J::Obj(vec![]) };
            all = all.set(&key, o.set(field, J::Num(limit(field, to as f64, false))));
        }
        *s = s.clone().set("styles", all);
    }
    fn put_one(&self, s: &mut J, field: &str, v: Option<J>) {
        let v = match v { Some(J::Num(n)) => Some(J::Num(limit(field, n, self.dc().is_some()))), v => v };
        if let Some(id) = self.dc() {
            let (sw, sh) = (self.sw as f64, self.sh as f64);
            // an added thing keeps 40px of itself on screen, so it can't be lost off the edge
            let fit = |mut d: J| { if sw > 0.0 { for (k, sz, scr) in [("x", "w", sw), ("y", "h", sh)] { if d.get(k).is_num() && d.get(sz).is_num() { let lo = 40.0 - d.get(sz).num(); let nv = d.get(k).num().clamp(lo, (scr - 40.0).max(lo)); d = d.set(k, J::Num(nv)); } } } d };
            let mates = if matches!(field, "x" | "y") && !self.drag.as_ref().is_some_and(|d| d.edge != 0) { self.set(s) } else { vec![] }; // (a move takes the whole widget along; a resize is only for the one picked)
            let was = self.mine(s).get(field).num();
            let mut list: Vec<J> = self.things(s).into_iter().map(|d| if d.get("id").str() != id { d } else { let old = d.clone(); let d = match &v { Some(v) => d.set(field, v.clone()), None => without(d, field) }; let d = self.decor.edited(&old, d, field); if matches!(field, "x" | "y" | "w" | "h") { fit(d) } else { d } }).collect(); // only a move or resize is kept on screen
            if mates.len() > 1 { let by = list.iter().find(|d| d.get("id").str() == id).map_or(0.0, |d| d.get(field).num()) - was; for d in &mut list { let i = d.get("id").str(); if i != id && mates.iter().any(|m| m == i) { let to = d.get(field).num() + by; *d = d.clone().set(field, J::Num(to)); } } }
            *s = s.clone().set("decor", J::Arr(list));
            return;
        }
        if self.key.is_empty() { return; }
        let all = styles(s).clone();
        let mut p = match all.get(&self.key) { o @ J::Obj(_) => o.clone(), _ => J::Obj(vec![]) };
        p = match v { Some(v) => p.set(field, v), None => without(p, field) };
        let all = if matches!(&p, J::Obj(v) if v.is_empty()) { without(all, &self.key) } else { all.set(&self.key, p) };
        *s = s.clone().set("styles", all);
    }
    // a part of duskscape. hidden, or shown again (Delete, or the button): it stays in Edit look, faint, to be brought back
    fn hide_toggle(&mut self, s: &mut J) -> Vec<Action> {
        if self.dc().is_some() || self.key.is_empty() { return vec![]; }
        let hide = !self.sty(s).hidden();
        self.before(s); self.hide(s, hide); self.hide_own(s, hide);
        vec![Self::save(s), Action::Redraw]
    }
    // ...and the parts picked along with it
    fn hide_own(&mut self, s: &mut J, hide: bool) {
        let was = (self.key.clone(), self.pick.clone());
        for p in self.own() { self.key = pick_id(&p); self.pick = Some(p); self.hide(s, hide); }
        (self.key, self.pick) = was;
    }
    fn hide(&mut self, s: &mut J, hide: bool) {
        self.put(s, "hide", hide.then(|| num(1.0))); if hide { return; }
        if let Some(g) = self.pick.as_ref().filter(|_| self.key.starts_with("el:")).map(|p| p.group) { let own = std::mem::replace(&mut self.key, g.into()); self.put(s, "hide", None); self.key = own; } // (hidden with its whole group: the group is shown again)
    }
    // one undo step saved (the look before it): the newest 60 stay, and what was undone can't be redone any more
    fn keep(&mut self, old: String) { self.past.push(old); if self.past.len() > 60 { self.past.remove(0); } self.next.clear(); }
    fn before(&mut self, s: &J) { self.keep(Self::state(s)); }
    fn change(&mut self, s: &mut J, field: &str, v: Option<J>) -> Vec<Action> { self.before(s); self.put(s, field, v); vec![Self::save(s), Action::Redraw] }
    fn undo(&mut self, s: &mut J, redo: bool) -> Vec<Action> {
        let (from, to) = if redo { (&mut self.next, &mut self.past) } else { (&mut self.past, &mut self.next) };
        let Some(old) = from.pop() else { return vec![Action::Toast(if redo { "Nothing to redo" } else { "Nothing to undo" }.into())] };
        let now = if J::parse(&old).has("hiddenSections") { Self::whole } else { Self::state };
        to.push(now(s)); if to.len() > 60 { to.remove(0); } self.nudge = None;
        Self::restore(s, &old);
        vec![Action::Send("settings".into(), "/settings".into(), now(s)), Action::Toast(if redo { "Redone" } else { "Undone" }.into()), Action::Redraw]
    }
    fn select(&mut self, sp: Spot) {
        self.key = if sp.group == "decor" { format!("dc:{}", sp.el) } else if sp.el.is_empty() { sp.group.to_string() } else { format!("el:{}", sp.el) };
        self.pick = Some(sp); self.scroll = 0.0; self.typing = None; self.nudge = None; self.more.clear();
    }
    fn let_go(&mut self) { self.more.clear(); self.key.clear(); self.pick = None; self.typing = None; self.clicked = None; self.nudge = None; }
    // the thing framed: the one clicked if it is still on screen, else the first of the group
    fn framed_at(&self) -> Option<usize> {
        if let Some(id) = self.dc() { return self.spots.iter().position(|s| s.group == "decor" && s.el == id); }
        if let Some(el) = self.key.strip_prefix("el:") { return self.spots.iter().position(|s| s.el == el && s.group != "decor"); }
        if self.key.is_empty() { return None; }
        if let Some(p) = &self.pick { if let Some(i) = self.spots.iter().position(|s| s.group == p.group && s.el == p.el && s.group == self.key) { return Some(i); } }
        self.spots.iter().position(|s| s.group == self.key)
    }
    fn framed(&self) -> Option<&Spot> { self.framed_at().map(|i| &self.spots[i]) }
    // what a click at the mouse would pick (the same place as the last click: one step out)
    fn would_pick(&self, x: f32, y: f32) -> Option<usize> {
        let again = self.clicked.is_some_and(|(cx, cy)| (cx - x).abs() < 5.0 && (cy - y).abs() < 5.0);
        let f = self.framed();
        pick_at(&self.spots, x, y, f.map(|f| (f.group, f.el.as_str())), again)
    }
    fn click_pick(&mut self, x: f32, y: f32) {
        if self.ctrl && self.key.contains(':') { // Ctrl: one more thing with the picked ones, or one less (an added thing there first, else the smallest part of duskscape.)
            let v = under(&self.spots, x, y);
            let Some(sp) = v.iter().find(|&&i| self.spots[i].group == "decor").or(v.first()).map(|&i| self.spots[i].clone()) else { return };
            let (t, me) = (pick_id(&sp), self.dc().map_or(self.key.clone(), str::to_string));
            if t == me { let v: Vec<usize> = (0..self.spots.len()).filter(|&i| self.more.contains(&pick_id(&self.spots[i]))).collect(); self.pick_all(&v); return; } // (the leading one taken out: another leads)
            if let Some(i) = self.more.iter().position(|m| *m == t || sp.group != "decor" && held(&sp.el, |o| m.strip_prefix("el:") == Some(o))) { self.more.remove(i); return; } // (or clicked on something inside a picked card: that card)
            let mine: Vec<&str> = self.more.iter().chain([&me]).filter_map(|m| m.strip_prefix("el:")).collect();
            if sp.group != "decor" && (held(&sp.el, |o| mine.contains(&o)) || mine.iter().any(|m| held(m, |o| o == sp.el))) { return; } // (inside a picked one, or round it: it would move twice)
            if sp.group == "decor" && self.dc().is_none() { let mut more = std::mem::take(&mut self.more); more.push(me); self.select(sp); self.more = more; } else { self.more.push(t); } // (an added thing leads: the panel then has what is only for those)
            return;
        }
        match self.would_pick(x, y) { Some(i) => { let sp = self.spots[i].clone(); self.select(sp); self.clicked = Some((x, y)); } None => self.let_go() }
    }
    // several at once, from a box: an added thing leads, if there is one
    fn pick_all(&mut self, v: &[usize]) {
        let Some(&lead) = v.iter().find(|&&i| self.spots[i].group == "decor").or(v.first()) else { return };
        let mut more: Vec<String> = vec![];
        for t in v.iter().map(|&i| pick_id(&self.spots[i])) { if t != pick_id(&self.spots[lead]) && !more.contains(&t) { more.push(t); } }
        let sp = self.spots[lead].clone(); self.select(sp); self.more = more; self.clicked = None;
    }
    // which edge of the frame is under the mouse (0: its middle; None: not on it)
    fn frame_edge(&self, x: f32, y: f32) -> Option<u8> {
        let r = self.framed()?.r;
        if x < r.left - 7.0 || x > r.right + 7.0 || y < r.top - 7.0 || y > r.bottom + 7.0 { return None; }
        let near = |a: f32, b: f32| (a - b).abs() <= 6.0;
        let mut e = 0;
        if near(y, r.top) { e |= 1; } else if near(y, r.bottom) { e |= 2; }
        if near(x, r.right) { e |= 4; } else if near(x, r.left) { e |= 8; }
        if e == 0 && !inside(&r, x, y) { return None; }
        Some(e)
    }
    // over the panel, the Add list or the icon grid (not the page)
    fn over_ui(&self, x: f32, y: f32) -> bool { inside(&self.panel, x, y) || self.btns.iter().any(|b| inside(&b.0, x, y)) || self.icons.as_ref().is_some_and(|i| inside(&i.r, x, y)) }
    pub fn cursor(&self) -> CursorIcon {
        let Some((x, y)) = self.mouse else { return CursorIcon::Default };
        if self.pan.is_some() { return CursorIcon::Move; }
        if self.band.is_some() { return CursorIcon::Crosshair; }
        if self.over_ui(x, y) { return match self.btns.iter().rev().find(|b| inside(&b.0, x, y)).map(|b| b.1) { Some(B::Head) => CursorIcon::Move, Some(B::Quiet) | None => CursorIcon::Default, Some(B::Num(_) | B::IconBox) => CursorIcon::Text, Some(_) => CursorIcon::Hand }; }
        match self.drag.as_ref().map(|d| d.edge).or_else(|| self.frame_edge(x, y)) {
            Some(0) => CursorIcon::Move, Some(1 | 2) => CursorIcon::NsResize, Some(4 | 8) => CursorIcon::EwResize,
            Some(5 | 10) => CursorIcon::NeswResize, Some(_) => CursorIcon::NwseResize, None => CursorIcon::Crosshair,
        }
    }
    // ---- the mouse (nhome.rs hands it all while the editor is open) ----
    pub fn mouse_move(&mut self, x: f32, y: f32, alt: bool, s: &mut J) {
        self.mouse = Some((x, y)); self.alt = alt;
        if let Some((ox, oy)) = self.pan { self.at = Some((x - ox, y - oy)); return; }
        if let Some((_, t, _)) = &mut self.typing { if t.dragging() { t.on_mouse(Mouse::Drag, x, y, false); return; } }
        if let Some((f, lo, hi, _)) = &self.slide { let (f, lo, hi) = (*f, *lo, *hi); let sl = self.sliders.entry(f).or_insert_with(|| Slider::new(0.0)); sl.on_mouse(Mouse::Drag, x); let v = lo + (hi - lo) * sl.value; if f == "size" && self.dc().is_some() { if let Some(l) = &self.slide { Self::restore(s, &l.3); } } self.put(s, f, Some(num(v))); return; } // (a size: counted from how it was at the press, so the words' box does not drift)
        let Some(d) = &mut self.drag else { return };
        let (dx, dy) = (x - d.mx, y - d.my);
        if !d.moved && dx.abs() + dy.abs() < 3.0 { return; } // a click, not a drag
        d.moved = true;
        let (edge, z, k, vis, x0, y0) = (d.edge, d.z, d.k, d.vis, d.x0, d.y0);
        let (w0, h0) = ((vis.right - vis.left) / (z * k), (vis.bottom - vis.top) / (z * k));
        let (mut nx, mut ny) = (x0, y0);
        if edge != 0 && self.key.starts_with("dc:") { Self::restore(s, &d.old); } // (counted from how it was at the press, so nothing adds up over a long drag)
        self.guides = (None, None);
        if edge == 0 { let (sx, sy) = if alt { (dx, dy) } else { let mates = self.all(s); self.snap(vis, dx, dy, &mates) }; nx += sx / k; ny += sy / k; } // the middle: move (Alt: no lining up)
        let (dx, dy) = (dx / k, dy / k);
        if let Some((f, v)) = if edge != 0 { ndecor::Decor::pull(&self.mine(s), edge, w0, h0, dx, dy) } else { None } { // words: the letters or the width, then the far edge back where it was
            self.put(s, f, Some(num(v)));
            let (w, h) = self.decor.shown(&self.mine(s));
            if edge & 8 != 0 { self.put(s, "x", Some(num(x0 + w0 - w))); }
            if edge & 1 != 0 { self.put(s, "y", Some(num(y0 + h0 - h))); }
            return;
        }
        let mut w = None; let mut h = None;
        // an edge: that edge follows the mouse, the far one stays put (zoomed round the middle, so both move the box too)
        if edge & 4 != 0 { let v = (w0 + dx / z).max(10.0); nx -= (v - w0) * (1.0 - z) / 2.0; w = Some(v); }
        if edge & 8 != 0 { let v = (w0 - dx / z).max(10.0); nx -= (v - w0) * (1.0 + z) / 2.0; w = Some(v); }
        if edge & 2 != 0 { let v = (h0 + dy / z).max(10.0); ny -= (v - h0) * (1.0 - z) / 2.0; h = Some(v); }
        if edge & 1 != 0 { let v = (h0 - dy / z).max(10.0); ny -= (v - h0) * (1.0 + z) / 2.0; h = Some(v); }
        self.put(s, "x", Some(num(nx))); self.put(s, "y", Some(num(ny)));
        if let Some(w) = w { self.put(s, "w", Some(num(w))); }
        if let Some(h) = h { self.put(s, "h", Some(num(h))); }
    }
    // line-up guides: the moved box's edges and middle snap to the other things' (and the screen's middle) within 6px
    fn snap(&mut self, b: D2D_RECT_F, dx: f32, dy: f32, mates: &[String]) -> (f32, f32) {
        let others: Vec<D2D_RECT_F> = self.drag.as_ref().map_or(&self.spots, |d| &d.still).iter().filter(|s| !mates.contains(&pick_id(s)) && (s.group == "decor" || !held(&s.el, |o| mates.iter().any(|m| m.strip_prefix("el:") == Some(o))))).map(|s| s.r).filter(|r| !holds(r, &b) && !holds(&b, r)).collect();
        let fit = |mine: [f32; 3], lines: Vec<f32>| { let mut best: Option<(f32, f32)> = None; for m in mine { for l in &lines { if (l - m).abs() < 6.0 && best.map_or(true, |b| (l - m).abs() < b.0.abs()) { best = Some((l - m, *l)); } } } best };
        let mut xs = vec![self.sw / 2.0]; let mut ys = vec![self.sh / 2.0];
        for r in &others { xs.extend([r.left, (r.left + r.right) / 2.0, r.right]); ys.extend([r.top, (r.top + r.bottom) / 2.0, r.bottom]); }
        let gx = fit([b.left + dx, (b.left + b.right) / 2.0 + dx, b.right + dx], xs);
        let gy = fit([b.top + dy, (b.top + b.bottom) / 2.0 + dy, b.bottom + dy], ys);
        self.guides = (gx.map(|g| g.1), gy.map(|g| g.1));
        (dx + gx.map_or(0.0, |g| g.0), dy + gy.map_or(0.0, |g| g.0))
    }
    pub fn press(&mut self, s: &mut J) -> Vec<Action> {
        let Some((x, y)) = self.mouse else { return vec![] };
        let mut out = vec![Action::Redraw];
        if self.over_ui(x, y) {
            self.down = self.btns.iter().rev().find(|b| inside(&b.0, x, y)).map(|b| b.1);
            if !(matches!(self.down, Some(B::Num(_))) || self.down == Some(B::SaveW) && self.typing.as_ref().is_some_and(|t| t.0 == "wname")) { out.extend(self.typed(s)); } // ("Save as widget" keeps only its own name box)
            match self.down {
                Some(B::Ctl(f)) => if let Some(Kind::Range(lo, hi)) = rows(self.kind(s)).iter().find(|r| r.f == f).map(|r| r.kind) {
                    self.slide = Some((f, lo, hi, Self::state(s)));
                    let sl = self.sliders.entry(f).or_insert_with(|| Slider::new(0.0));
                    sl.on_mouse(Mouse::Down, x);
                    let v = lo + (hi - lo) * sl.value;
                    self.put(s, f, Some(num(v)));
                },
                Some(B::Head) => self.pan = Some((x - self.panel.left, y - self.panel.top)),
                Some(B::Num(f)) => if let Some((tf, t, _)) = &mut self.typing { if *tf == f { t.on_mouse(Mouse::Down, x, y, false); } }, // (already typing here: place the caret)
                Some(B::IconBox) => if let Some(i) = &mut self.icons { i.q.on_mouse(Mouse::Down, x, y, false); i.q.on_mouse(Mouse::Up, x, y, false); },
                _ => {}
            }
            return out;
        }
        out.extend(self.typed(s));
        self.add_open = false;
        let mates = self.all(s); // (any of the picked things drags them all, not only the framed one)
        let e = self.frame_edge(x, y).or_else(|| (mates.len() > 1 && self.spots.iter().any(|p| inside(&p.r, x, y) && mates.contains(&pick_id(p)))).then_some(0));
        if let (Some(e), Some(f)) = (e, self.framed().cloned()) {
            let st = self.sty(s);
            self.drag = Some(Drag { edge: e, mx: x, my: y, x0: st.n("x").unwrap_or(0.0), y0: st.n("y").unwrap_or(0.0), vis: f.r, z: if self.dc().is_some() { 1.0 } else { st.zoom() }, k: f.k.max(0.01), moved: false, old: Self::state(s), still: self.spots.clone() });
        } else { self.band = Some((x, y)); } // (not on what is picked: a box from here, or a click)
        out
    }
    fn release_in(&mut self, s: &mut J) -> Vec<Action> {
        if std::mem::take(&mut self.cancelled) { return vec![Action::Redraw]; } // (before the mouse check, or a release outside the window leaves it set and eats the next click)
        let Some((x, y)) = self.mouse else { return vec![] };
        if let Some(from) = self.band.take() {
            let v = if (x - from.0).abs() + (y - from.1).abs() < 3.0 { vec![] } else { caught(&self.spots, &span(from, (x, y)), from) };
            if !v.is_empty() { self.pick_all(&v); } else if !self.over_ui(x, y) { self.click_pick(x, y); } // (it caught nothing, as a click with a shaky hand on one tile: a click)
            return vec![Action::Redraw];
        }
        if let Some((_, t, _)) = &mut self.typing { t.on_mouse(Mouse::Up, x, y, false); } // (a drag-select in the number box ends)
        if self.pan.take().is_some() { self.down = None; return vec![Action::Redraw]; }
        if let Some((f, _, _, old)) = self.slide.take() { // a slider let go: saved (one undo step), unless it never moved
            if let Some(sl) = self.sliders.get_mut(f) { sl.on_mouse(Mouse::Up, x); }
            self.down = None;
            if Self::state(s) == old { return vec![Action::Redraw]; }
            self.keep(old);
            return vec![Self::save(s), Action::Redraw];
        }
        if let Some(d) = self.drag.take() {
            self.guides = (None, None);
            if d.moved { // the move or new size saved (the look before it is the undo step)
                self.keep(d.old);
                return vec![Self::save(s), Action::Redraw];
            }
            self.click_pick(x, y); // a plain click on the frame: what is inside it there, or (the same place again) what it is inside
            return vec![Action::Redraw];
        }
        if self.over_ui(x, y) || self.down.is_some() {
            let at = self.btns.iter().rev().find(|b| inside(&b.0, x, y)).map(|b| b.1);
            let down = self.down.take();
            if at.is_none() || at != down { return vec![]; }
            return self.button(at.unwrap(), s);
        }
        self.click_pick(x, y);
        vec![Action::Redraw]
    }
    // the wheel over the panel or the icon grid scrolls it (true: it was used)
    pub fn wheel(&mut self, d: f32) -> bool {
        let Some((x, y)) = self.mouse else { return false };
        if let Some(i) = &mut self.icons { if inside(&i.r, x, y) { i.scroll = (i.scroll - d).clamp(0.0, i.max); return true; } }
        if !inside(&self.panel, x, y) { return false; }
        self.scroll = (self.scroll - d).clamp(0.0, self.scroll_max);
        true
    }
    fn add_thing(&mut self, s: &mut J, d: J) -> Vec<Action> {
        let mut list = self.things(s);
        self.select(Spot { r: rect(0.0, 0.0, 0.0, 0.0), group: "decor", el: d.get("id").str().to_string(), name: ndecor::name_of(&d), k: 1.0, from: [rect(0.0, 0.0, 0.0, 0.0); 2] });
        list.push(d);
        *s = s.clone().set("decor", J::Arr(list));
        vec![Self::save(s), Action::Redraw]
    }
    fn new_thing(&mut self, what: &str, s: &mut J, more: Vec<(&str, J)>) -> Vec<Action> {
        let list = self.things(s);
        if list.len() >= 100 { return vec![Action::Toast("That is 100 things: remove one first".into())]; }
        self.before(s);
        let mut d = ndecor::new_item(what, &ndecor::new_id(&list), &self.decor.page.clone(), self.sw / 2.0, self.sh / 2.0, s.get("accent").str());
        for (k, v) in more { d = d.set(k, v); }
        let size = ndecor::size_of(&d); d = self.decor.refit(d, size); // (words: the box as big as they are)
        let (w, h) = (d.get("w").num() as f32, d.get("h").num() as f32);
        d = d.set("x", num((self.sw - w) / 2.0)).set("y", num((self.sh - h) / 2.0));
        self.add_thing(s, d)
    }
    // copies of these things put on the page, moved by (dx, dy) and, when there are several, tied together as one widget; the first is picked
    fn put_copies(&mut self, s: &mut J, items: &[J], dx: f32, dy: f32) -> Vec<Action> {
        let mut list = self.things(s);
        if items.is_empty() { return vec![]; }
        if list.len() + items.len() > 100 { return vec![Action::Toast("That would be more than 100 things: remove some first".into())]; }
        self.before(s);
        let (g, mut first) = (ndecor::new_group(&list), None);
        for d in items {
            let id = ndecor::new_id(&list);
            let mut d = without(d.clone(), "g").set("id", J::Str(id)).set("x", num(d.get("x").num() as f32 + dx)).set("y", num(d.get("y").num() as f32 + dy));
            if items.len() > 1 { d = d.set("g", J::Str(g.clone())); }
            first.get_or_insert_with(|| d.clone()); list.push(d);
        }
        *s = s.clone().set("decor", J::Arr(list));
        if let Some(d) = first { self.select(Spot { r: rect(0.0, 0.0, 0.0, 0.0), group: "decor", el: d.get("id").str().to_string(), name: ndecor::name_of(&d), k: 1.0, from: [rect(0.0, 0.0, 0.0, 0.0); 2] }); }
        vec![Self::save(s), Action::Redraw]
    }
    fn picked(&self, s: &J) -> Vec<J> { let ids = self.set(s); self.things(s).into_iter().filter(|d| ids.iter().any(|i| i == d.get("id").str())).collect() }
    fn dup(&mut self, s: &mut J) -> Vec<Action> { let l = self.picked(s); self.put_copies(s, &l, 16.0, 16.0) }
    // ---- your own widgets: added things kept together under a name (settings.myWidgets), their places counted from the widget's own corner ----
    fn save_widget(&mut self, s: &mut J, name: &str) -> Vec<Action> {
        self.typing = None;
        let (items, mut mine) = (self.picked(s), s.get("myWidgets").arr().to_vec());
        if items.is_empty() { return vec![]; }
        if mine.len() >= 30 { return vec![Action::Toast("That is 30 widgets: remove one first (+ Add > My widgets)".into())]; }
        self.before(s);
        let name = if name.trim().is_empty() { format!("Widget {}", mine.len() + 1) } else { name.trim().to_string() };
        mine.push(ndecor::as_widget(&name, &items));
        if items.len() > 1 { // the ones on the page are one widget from now on too
            let (g, ids) = (ndecor::new_group(&self.things(s)), self.set(s));
            let list = self.things(s).into_iter().map(|d| if ids.iter().any(|i| i == d.get("id").str()) { d.set("g", J::Str(g.clone())) } else { d }).collect();
            *s = s.clone().set("decor", J::Arr(list));
        }
        self.more.clear();
        *s = s.clone().set("myWidgets", J::Arr(mine));
        vec![Self::save(s), Self::save_mine(s), Action::Toast(format!("Saved {name}: it is in + Add > My widgets")), Action::Redraw]
    }
    fn save_mine(s: &J) -> Action { Action::Send("settings".into(), "/settings".into(), format!("{{\"myWidgets\":{}}}", s.get("myWidgets").js())) }
    fn add_widget(&mut self, s: &mut J, n: usize) -> Vec<Action> {
        let items: Vec<J> = s.get("myWidgets").at(n).get("items").arr().iter().map(|d| d.clone().set("page", J::Str(self.decor.page.clone()))).collect(); // (on the page you are on)
        let (l, t, w, h) = ndecor::bounds(&items); // (a file's things can start anywhere)
        self.put_copies(s, &items, ((self.sw - w) / 2.0 - l).round(), ((self.sh - h) / 2.0 - t).round())
    }
    fn del(&mut self, s: &mut J) -> Vec<Action> {
        if self.dc().is_none() { return vec![]; }
        let ids = self.set(s);
        self.before(s);
        *s = s.clone().set("decor", J::Arr(self.things(s).into_iter().filter(|d| !ids.iter().any(|i| i == d.get("id").str())).collect()));
        self.hide_own(s, true); // (parts of duskscape. itself can't be removed: hidden)
        self.let_go();
        vec![Self::save(s), Action::Redraw]
    }
    fn button(&mut self, b: B, s: &mut J) -> Vec<Action> {
        let m = self.mine(s);
        if b != B::ResetAll { self.sure = None; }
        if !matches!(b, B::FontX(_)) { self.sure_font = None; }
        if !matches!(b, B::Add | B::AddItem(_)) { self.add_open = false; }
        match b {
            B::Head | B::Quiet | B::IconBox => vec![],
            B::Prev | B::Next if self.other => { self.other = false; self.let_go(); vec![Action::Redraw] }
            B::Other => { self.other = !self.other; self.let_go(); vec![Action::Redraw] }
            B::SaveW => match self.typing.take() { // its name is asked for first; Enter or this button again saves it
                Some(("wname", t, _)) => self.save_widget(s, &t.value),
                _ => { let mut t = TextField::new(""); t.max = 40; t.set(&format!("Widget {}", s.get("myWidgets").arr().len() + 1)); t.select_all(); self.typing = Some(("wname", t, Self::state(s))); vec![Action::Redraw] }
            },
            B::ExportW => vec![Action::Dialog("widgetsave".into(), J::Obj(vec![("ids".into(), J::Arr(self.set(s).into_iter().map(J::Str).collect()))]).js())],
            B::Apart => { // the things of a widget go their own ways again
                let ids = self.set(s); self.before(s); self.more.clear();
                *s = s.clone().set("decor", J::Arr(self.things(s).into_iter().map(|d| if ids.iter().any(|i| i == d.get("id").str()) { without(d, "g") } else { d }).collect()));
                vec![Self::save(s), Action::Redraw]
            }
            B::Prev => { self.step = -1; vec![Action::Redraw] }
            B::Next => { self.step = 1; vec![Action::Redraw] }
            B::Done => { self.on = false; if self.other { self.other = false; self.let_go(); } self.drag = None; self.slide = None; self.icons = None; self.typing = None; vec![Action::Redraw] }
            B::Undo => self.undo(s, false),
            B::Redo => self.undo(s, true),
            B::Add => { self.add_open = !self.add_open; vec![Action::Redraw] }
            B::AddItem(i) => {
                self.add_open = false;
                match ADD[i].0 {
                    "icon" => { self.icons = Some(icon_pick()); vec![Action::Redraw] }
                    "pic" => vec![Action::Dialog("file:ed:picfile".into(), "Pictures (PNG, JPG, WEBP, GIF)\0*.png;*.jpg;*.jpeg;*.webp;*.gif\0".into())],
                    "app" if self.apps.is_empty() => vec![Action::Toast("Home has no apps yet: add some in Settings first".into())],
                    "app" => vec![Action::Menu("ed:app".into(), self.apps.iter().map(|a| a.1.clone()).collect())],
                    "btn" => vec![Action::Menu("ed:btn".into(), BTNS.iter().map(|b| b.1.to_string()).collect())],
                    "stat" => vec![Action::Menu("ed:stat".into(), crate::npieces::STATS.iter().map(|b| b.1.to_string()).collect())],
                    "live" => vec![Action::Menu("ed:live".into(), LIVE.iter().map(|b| b.1.to_string()).collect())],
                    "mine" => { // your widgets, then a file of someone else's, then taking one off the list
                        let mut l: Vec<String> = s.get("myWidgets").arr().iter().map(|w| w.get("name").str().to_string()).collect();
                        let any = !l.is_empty(); l.push("Add a widget file\u{2026}".into()); if any { l.push("Remove one from this list\u{2026}".into()); }
                        vec![Action::Menu("ed:mine".into(), l)]
                    }
                    "whole" => vec![Action::Menu("ed:whole".into(), WHOLE.iter().map(|p| format!("{}{}", if s.get("blankParts").has_str(p.0) { "\u{2713} " } else { "" }, p.1)).collect())],
                    what => self.new_thing(what, s, vec![]),
                }
            }
            B::Icon(g) => { self.icons = None; self.new_thing("icon", s, vec![("glyph", J::Num(g as f64))]) }
            B::IconClose => { self.icons = None; vec![Action::Redraw] }
            B::One => { if let Some(p) = self.pick.clone().filter(|p| !p.el.is_empty()) { self.key = format!("el:{}", p.el); } vec![Action::Redraw] }
            B::All => { if let Some(p) = &self.pick { self.key = p.group.to_string(); self.more.clear(); } vec![Action::Redraw] }
            B::Part => { let dd = self.part_dd(); vec![Action::Menu("ed:part".into(), dd.labels())] }
            B::Crumb(i) => { if let Some(sp) = self.spots.get(i).cloned() { self.select(sp); } vec![Action::Redraw] }
            B::Num(f) => { // the number (or the words) typed: the box takes the keys until Enter or a click elsewhere
                if self.typing.as_ref().is_some_and(|t| t.0 == f) { return vec![]; }
                let mut out = self.typed(s);
                let mut t = TextField::new(""); t.max = if f == "text" { 200 } else { 6 };
                t.set(&if f == "text" { self.mine(s).get("text").str().to_string() } else { self.shown(f, s).map_or(String::new(), |v| v.round().to_string()) });
                t.select_all();
                self.typing = Some((f, t, Self::state(s)));
                out.push(Action::Redraw); out
            }
            B::Ctl(f) => match rows(self.kind(s)).iter().find(|r| r.f == f).map(|r| r.kind) {
                Some(Kind::Color) => vec![Action::Dialog(format!("color:ed:c:{f}:{}", self.key), if m.get(f).str().is_empty() { "#000000".into() } else { m.get(f).str().to_string() })],
                Some(Kind::Font) => { self.font_for = "font"; vec![Action::Menu("ed:font".into(), DropDown::new(Self::font_items(s, "(normal)"), m.get("font").str()).labels())] }
                Some(Kind::Pick(l)) => vec![Action::Menu(format!("ed:pick:{f}"), l.iter().map(|i| i.1.to_string()).collect())],
                Some(Kind::Check) => { let on = m.get(f) == &J::Bool(true); self.change(s, f, Some(J::Bool(!on))) }
                Some(Kind::Arrow) => { let n = (m.get("arrow").num() as u32 + 1) % 3; self.change(s, "arrow", Some(J::Num(n as f64))) }
                _ => vec![],
            },
            B::X(f) => self.change(s, f, None),
            B::Hide => self.hide_toggle(s),
            B::ResetBox => { self.before(s); for k in ["x", "y", "w", "h"] { self.put(s, k, None); } vec![Self::save(s), Action::Redraw] }
            B::ResetPart => { self.before(s); *s = s.clone().set("styles", without(styles(s).clone(), &self.key)); vec![Self::save(s), Action::Redraw] }
            B::ResetAll => { // (asks twice: the second click within 4 seconds does it)
                match crate::gfx::confirm(&mut self.sure, (), 4.0) { 0 => return vec![], 1 => return vec![Action::Redraw], _ => {} } // (0: a double-click is one click)
                self.keep(Self::whole(s)); self.let_go();
                *s = s.clone().set("styles", J::Obj(vec![])).set("decor", J::Arr(vec![])).set("fontAll", J::s("")).set("hiddenSections", J::Arr(vec![]));
                vec![Action::Send("settings".into(), "/settings".into(), Self::whole(s)), Action::Toast("Everything is back to normal, hidden parts too (Undo reverses it all)".into()), Action::Redraw]
            }
            B::Fwd | B::Back => {
                let Some(id) = self.dc().map(str::to_string) else { return vec![] };
                self.before(s);
                let mut list = self.things(s);
                ndecor::reorder(&mut list, &id, b == B::Fwd);
                *s = s.clone().set("decor", J::Arr(list));
                vec![Self::save(s), Action::Redraw]
            }
            B::Dup => self.dup(s),
            B::Del => self.del(s),
            B::EveryPage => { // (all of a widget goes along)
                let page = if m.get("page").str().is_empty() { self.decor.page.clone() } else { String::new() }; let ids = self.set(s); self.before(s);
                *s = s.clone().set("decor", J::Arr(self.things(s).into_iter().map(|d| if ids.iter().any(|i| i == d.get("id").str()) { d.set("page", J::Str(page.clone())) } else { d }).collect()));
                vec![Self::save(s), Action::Redraw]
            }
            B::FontAll => { self.font_for = "fontall"; vec![Action::Menu("ed:font".into(), DropDown::new(Self::font_items(s, "(duskscape.'s own)"), s.get("fontAll").str()).labels())] }
            B::FontX(i) => { let f = s.get("fonts").at(i).get("file").str(); // (asks twice: a removed font's file is gone and Undo can't bring it back)
                match crate::gfx::confirm(&mut self.sure_font, i, 4.0) { 0 => return vec![], 1 => return vec![Action::Redraw], _ => {} }
                if f.is_empty() { vec![] } else { vec![Action::Ask("settings".into(), format!("/fonts/remove/{f}"), true), Action::Toast("Font removed".into())] } }
        }
    }
    // the number a row or box shows for `f` (None: on its normal look)
    fn shown(&self, f: &str, s: &J) -> Option<f32> {
        let st = self.sty(s);
        let words = matches!(f, "w" | "h") && matches!(self.kind(s), 'T' | 'W'); // (words: the box as it shows, not as saved)
        if let Some(v) = st.n(f).filter(|_| !words) { return Some(v); }
        let fr = self.framed()?;
        match f { "x" | "y" => Some(0.0), "w" => Some((fr.r.right - fr.r.left) / (fr.k * st.zoom())), "h" => Some((fr.r.bottom - fr.r.top) / (fr.k * st.zoom())), _ => None }
    }
    // what was being typed is taken: a number into its range, the words as they are (one undo step)
    fn typed(&mut self, s: &mut J) -> Vec<Action> {
        let Some((f, t, old)) = self.typing.take() else { return vec![] };
        if f == "wname" { return vec![]; } // (a widget is only saved by Enter or its button)
        if f != "text" {
            let Ok(v) = t.value.trim().parse::<f32>() else { return vec![] };
            let d = self.dc().is_some(); let (lo, hi) = match f { "x" | "y" => (-4000.0, if d { 8000.0 } else { 4000.0 }), "w" | "h" => (10.0, if d { 8000.0 } else { 4000.0 }), _ => match rows(self.kind(s)).iter().find(|r| r.f == f).map(|r| r.kind) { Some(Kind::Range(lo, hi)) => (lo, hi), _ => return vec![] } };
            if self.shown(f, s).is_some_and(|n| n.round() == v.round()) { return vec![]; } // (the number the box opened with: a part never resized keeps following its layout)
            self.put(s, f, Some(num(v.clamp(lo, hi))));
        }
        if Self::state(s) == old { return vec![]; }
        self.keep(old);
        vec![Self::save(s), Action::Redraw]
    }
    fn part_dd(&self) -> DropDown {
        let mut items = vec![(String::new(), "Pick a whole group\u{2026}".to_string())];
        items.extend(PARTS.iter().map(|p| (p.0.to_string(), p.1.to_string())));
        DropDown::new(items, if self.key.contains(':') { "" } else { &self.key })
    }
    // the font list: normal, "Add a font…", your own, then Windows'
    fn font_items(s: &J, first: &str) -> Vec<(String, String)> {
        let mut items = vec![(String::new(), first.to_string()), ("+".to_string(), "Add a font\u{2026}".to_string())];
        let own = s.get("fonts").arr();
        items.extend(own.iter().enumerate().filter(|(i, f)| !own[..*i].iter().any(|o| o.get("name") == f.get("name"))).map(|(_, f)| (f.get("name").str().to_string(), format!("{}  \u{b7}  yours", f.get("name").str()))));
        items.extend(FONTS.iter().map(|f| (f.to_string(), f.to_string())));
        items
    }
    fn set_font(&mut self, s: &mut J, v: String) -> Vec<Action> {
        if self.font_for == "fontall" { self.before(s); *s = s.clone().set("fontAll", J::Str(v)); return vec![Self::save(s), Action::Redraw]; }
        self.change(s, "font", (!v.is_empty()).then_some(J::Str(v)))
    }
    // The keys: Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) undo and redo, the arrows nudge what is picked by 1px (Shift: 10), Esc lets
    // go of it, Del removes and Ctrl+D copies a thing you added; a box being typed into takes them first. None: not used.
    // the last nudge that was skipped by the 300ms limit still has to be saved: done at the next key that is not an arrow, at a mouse release
    fn flush_nudge(&mut self, s: &J) -> Option<Action> { if self.nudge.is_some_and(|n| n.2) { self.nudge = None; Some(Self::save(s)) } else { None } }
    // ...or 300ms after the last arrow key (nhome.rs tick). The step stays open: an arrow soon after still joins it
    pub fn nudge_due(&mut self, s: &J) -> Option<Action> { if self.holding() { return None; } let n = self.nudge.as_mut().filter(|n| n.2 && n.0.elapsed().as_millis() >= 300)?; n.2 = false; Some(Self::save(s)) }
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool, s: &mut J) -> Option<Vec<Action>> {
        let flush = if key.starts_with("Arrow") { None } else { self.flush_nudge(s) };
        match (flush, self.key_in(key, ctrl, shift, s)) { (Some(f), Some(mut a)) => { a.insert(0, f); Some(a) } (Some(f), None) => Some(vec![f]), (None, r) => r }
    }
    // a file read in the background has arrived in the middle of a drag: what is held stays where it is, one undo step of its own
    fn drop_hold(&mut self, s: &J) -> Option<Action> {
        let old = if let Some((f, _, _, old)) = self.slide.take() { if let (Some(sl), Some((x, _))) = (self.sliders.get_mut(f), self.mouse) { sl.on_mouse(Mouse::Up, x); } old } else { self.drag.take()?.old };
        self.guides = (None, None); self.cancelled = true; self.down = None;
        (old != Self::state(s)).then(|| { self.keep(old); Self::save(s) })
    }
    pub fn holding(&self) -> bool { self.band.is_some() || self.drag.is_some() || self.slide.is_some() || self.pan.is_some() } // the mouse has hold of a thing, a slider, the panel or a box
    pub fn release(&mut self, s: &mut J) -> Vec<Action> {
        let flush = self.flush_nudge(s);
        let mut a = self.release_in(s); if let Some(f) = flush { a.insert(0, f); } a
    }
    // text from a Chinese, Japanese or Korean input method (it comes whole, not as keys): into whichever box is open
    pub fn ime(&mut self, t: &str, s: &mut J) {
        if let Some(i) = &mut self.icons { i.q.on_char(t); i.scroll = 0.0; return; }
        let v = match &mut self.typing { Some((f, b, _)) if matches!(*f, "text" | "wname") => { b.on_char(t); (*f == "text").then(|| b.value.clone()) } _ => None };
        if let Some(v) = v { self.put(s, "text", Some(J::Str(v))); }
    }
    fn key_in(&mut self, key: &str, ctrl: bool, shift: bool, s: &mut J) -> Option<Vec<Action>> {
        let ch = if key == "Space" { " " } else { key };
        let letter = ch.chars().count() == 1 && !ctrl;
        if let Some(i) = &mut self.icons {
            if key == "Escape" { self.icons = None; } else if letter { i.q.on_char(ch); i.scroll = 0.0; } else { i.q.on_key(key, ctrl, shift); i.scroll = 0.0; }
            return Some(vec![Action::Redraw]);
        }
        if let Some((f, t, old)) = &mut self.typing {
            let f = *f;
            match key {
                "Enter" if f == "wname" => { let n = t.value.clone(); return Some(self.save_widget(s, &n)); }
                "Enter" => { let mut a = self.typed(s); a.push(Action::Redraw); return Some(a); }
                "Escape" => { let old = old.clone(); self.typing = None; Self::restore(s, &old); return Some(vec![Action::Redraw]); }
                "ArrowUp" | "ArrowDown" if !matches!(f, "text" | "wname") => { // the number goes up or down by 1 (Shift: 10)
                    let d = if key == "ArrowUp" { 1.0 } else { -1.0 } * if shift { 10.0 } else { 1.0 };
                    let v = t.value.trim().parse::<f32>().unwrap_or(0.0) + d;
                    t.set(&v.round().to_string()); t.select_all();
                    return Some(vec![Action::Redraw]);
                }
                _ => { if letter { if matches!(f, "text" | "wname") || ch.chars().all(|c| c.is_ascii_digit() || c == '-') { t.on_char(ch); } } else { t.on_key(key, ctrl, shift); } }
            }
            if f == "text" { let v = t.value.clone(); self.put(s, "text", Some(J::Str(v))); } // (the words show as they are typed)
            return Some(vec![Action::Redraw]);
        }
        if key == "Escape" && self.band.take().is_some() { self.cancelled = true; return Some(vec![Action::Redraw]); }
        if key == "Escape" && (self.slide.is_some() || self.drag.is_some()) { // Esc during a drag: put it back as it was, save nothing
            let old = if let Some((f, _, _, old)) = self.slide.take() { if let (Some(sl), Some((x, _))) = (self.sliders.get_mut(f), self.mouse) { sl.on_mouse(Mouse::Up, x); } old }
                else { self.guides = (None, None); self.drag.take().map(|d| d.old).unwrap_or_default() };
            if !old.is_empty() { Self::restore(s, &old); }
            self.cancelled = true; self.down = None;
            return Some(vec![Action::Redraw]);
        }
        let step = if shift { 10.0 } else { 1.0 };
        if ctrl && matches!(key.to_lowercase().as_str(), "z" | "y" | "d") && (self.drag.is_some() || self.slide.is_some()) { return Some(vec![]); } // (no undo or copy while something is held)
        Some(match (ctrl, key.to_lowercase().as_str()) {
            (true, "z") => self.undo(s, shift),
            (true, "y") => self.undo(s, true),
            (true, "d") | (false, "delete") if self.framed().is_none() => vec![], // (what is picked is on another page, or gone: nothing would be seen to happen)
            (true, "d") => self.dup(s),
            (false, "delete") => if self.dc().is_some() { self.del(s) } else { self.hide_toggle(s) }, // (a thing you added: gone; a part of duskscape.: hidden)
            (false, "escape") => { if self.add_open { self.add_open = false; } else { self.let_go(); } vec![Action::Redraw] }
            (false, k @ ("arrowleft" | "arrowright" | "arrowup" | "arrowdown")) => {
                if self.framed().is_none() { return None; } // (nothing picked: the arrows still change the page)
                let (f, d) = match k { "arrowleft" => ("x", -step), "arrowright" => ("x", step), "arrowup" => ("y", -step), _ => ("y", step) };
                let v = self.sty(s).n(f).unwrap_or(0.0) + d;
                // one undo step per held key (arrows within 1s of the last one join it); saved at most every 300ms, the rest when something else happens (flush_nudge)
                let now = Instant::now();
                let (held, saved) = self.nudge.map_or((false, now - std::time::Duration::from_secs(1)), |(t, sv, _)| (t.elapsed().as_millis() < 1000, sv));
                if !held { self.before(s); }
                self.put(s, f, Some(num(v)));
                if saved.elapsed().as_millis() >= 300 { self.nudge = Some((now, now, false)); vec![Self::save(s), Action::Redraw] } else { self.nudge = Some((now, saved, true)); vec![Action::Redraw] }
            }
            _ => vec![],
        })
    }
    // A file picked for Edit look, read and given to the hub on the picker's own thread (pick_dialog, nhome\menus.rs: a OneDrive or network file can take
    // seconds): what on_net gets for it, or why not. Any other page's file: its path as it is.
    pub fn take_file(what: &str, path: String) -> Result<Vec<u8>, &'static str> {
        match what {
            "ed:widgetfile" => { // someone's .duskscapewidget: the hub checks every value and keeps it with yours
                let b = crate::hub::util::read_max(&path, 64 << 20).ok_or("Couldn't read that file (or it is over 64 MB)")?;
                crate::net::send("/widget/add", true, &String::from_utf8_lossy(&b)).ok_or("Couldn't reach duskscape.'s hub")
            }
            "ed:fontfile" => { // a .ttf or .otf: its family name read here, its bytes kept by the hub (data\fonts); never installed into Windows
                let b = crate::hub::util::read_max(&path, 10 << 20).filter(|b| !b.is_empty()).ok_or("That font file is over 10 MB or can't be read")?;
                let name = gfx::font_name(&b).ok_or("That file is not a TTF or OTF font")?;
                if !FONTS.contains(&name.as_str()) { crate::net::send_bin(&format!("/fonts/add?name={}", crate::net::enc(&name)), "font/sfnt", &b).ok_or("Could not add that font (30 at most, TTF or OTF)")?; } // (else one Windows has already)
                Ok(name.into_bytes())
            }
            "ed:picfile" => { // a picture: the hub keeps a copy (data\decor); its name there and its size
                let (b, ctype) = crate::hub::util::read_max(&path, 8 << 20).and_then(|b| crate::hub::look::picture_type(&b).map(|t| (b, t))).ok_or("That is not a PNG, JPG, WEBP or GIF picture of 8 MB at most")?;
                let (pw, ph) = gfx::size_of(&b).filter(|p| p.0 > 0 && p.1 > 0).ok_or("That picture can't be read")?;
                let r = crate::net::send_bin("/decor/picture", ctype, &b).map(|r| J::parse(&String::from_utf8_lossy(&r))).filter(|r| !r.get("file").str().is_empty()).ok_or("Could not add that picture")?;
                Ok(r.set("w", num(pw as f32)).set("h", num(ph as f32)).js().into_bytes())
            }
            _ => Ok(path.into_bytes()),
        }
    }
    // a colour picked in Windows' window ("c:FIELD:KEY"), a line picked in a list, a file picked, a picture's or font's bytes
    pub fn on_net(&mut self, what: &str, body: Vec<u8>, s: &mut J) -> Vec<Action> {
        if let Some(f) = what.strip_prefix("pic:") { self.decor.has_pic(f, &body); return vec![Action::Redraw]; }
        if let Some(f) = what.strip_prefix("font:") { self.decor.has_font(f, &body, s); self.fonts = None; return vec![Action::Redraw]; }
        let text = String::from_utf8_lossy(&body).to_string();
        if let Some((field, key)) = what.strip_prefix("c:").and_then(|w| w.split_once(':')) {
            if text.len() != 7 || !text.starts_with('#') { return vec![]; }
            let own = std::mem::replace(&mut self.key, key.to_string()); // (for what it was picked for, not what has been clicked meanwhile; that thing gone: nothing)
            let out = if self.dc().is_some() && self.mine(s) == J::Null { vec![] } else { self.change(s, field, Some(J::Str(text.to_lowercase()))) };
            self.key = own;
            return out;
        }
        if let Some(f) = what.strip_prefix("pick:") {
            let l: &[(&str, &str)] = if f == "what" { &crate::npieces::STATS } else { &crate::npieces::SHOWS };
            return match text.parse::<usize>().ok().and_then(|n| l.get(n)) { Some(v) => self.change(s, f, Some(J::s(v.0))), None => vec![] };
        }
        match what {
            "stat" => { let Some(v) = text.parse::<usize>().ok().and_then(|n| crate::npieces::STATS.get(n)) else { return vec![] }; self.new_thing("stat", s, vec![("what", J::s(v.0))]) }
            "live" => { let Some(v) = text.parse::<usize>().ok().and_then(|n| LIVE.get(n)) else { return vec![] }; let mut a = self.new_thing(v.0, s, vec![]);
                if v.0 == "weather" && s.get("weatherCity").str().is_empty() { a.push(Action::Toast("Type your town in Settings > Home > Widgets".into())); } a }
            "mine" => { let (Ok(n), have) = (text.parse::<usize>(), s.get("myWidgets").arr().len()) else { return vec![] };
                if n < have { self.add_widget(s, n) } else if n == have { vec![Action::Dialog("file:ed:widgetfile".into(), "duskscape. widget\0*.duskscapewidget;*.perchwidget\0".into())] }
                else { vec![Action::Menu("ed:unmine".into(), s.get("myWidgets").arr().iter().map(|w| format!("Remove {}", w.get("name").str())).collect())] } }
            "unmine" => { let Some(n) = text.parse::<usize>().ok().filter(|n| *n < s.get("myWidgets").arr().len()) else { return vec![] }; // (asked twice: a saved widget can't be got back)
                vec![Action::Menu(format!("ed:unmine!{n}"), vec![format!("Yes, remove {}", s.get("myWidgets").at(n).get("name").str()), "No, keep it".into()])] }
            w if w.starts_with("unmine!") => { let Some(n) = w[7..].parse::<usize>().ok().filter(|n| text == "0" && *n < s.get("myWidgets").arr().len()) else { return vec![] };
                let mut l = s.get("myWidgets").arr().to_vec(); let gone = l.remove(n); *s = s.clone().set("myWidgets", J::Arr(l));
                vec![Self::save_mine(s), Action::Toast(format!("{} is off the list; the ones on your screen stay", gone.get("name").str())), Action::Redraw] }
            "widgetfile" => { // the hub's answer (take_file): the widget goes on the page
                let j = J::parse(&text);
                if !j.get("myWidgets").is_arr() { return vec![Action::Toast(format!("That widget can't be used: {}", j.get("bad").str()))]; }
                let mut out: Vec<Action> = self.drop_hold(s).into_iter().collect();
                *s = s.clone().set("myWidgets", j.get("myWidgets").clone());
                let n = j.get("myWidgets").arr().len(); out.extend(self.add_widget(s, n.saturating_sub(1))); out
            }
            "fontfile" => { // its family name (take_file). The hub has it now; its bytes come with the next settings, which the save here answers with
                let mut out = if FONTS.contains(&text.as_str()) { vec![] } else { vec![Action::Toast(format!("Added {text}"))] };
                out.extend(self.drop_hold(s));
                let (key, to) = self.font_to.take().unwrap_or((self.key.clone(), self.font_for)); // (for what it was picked for, not what has been clicked meanwhile)
                let (own, own_for) = (std::mem::replace(&mut self.key, key), std::mem::replace(&mut self.font_for, to));
                if to == "fontall" || if self.dc().is_some() { self.mine(s) != J::Null } else { !self.key.is_empty() } { out.extend(self.set_font(s, text)); } // (that thing is gone: the font is only in the list)
                self.key = own; self.font_for = own_for;
                out
            }
            "picfile" => { // the hub's name for it and its size (take_file): it goes in the middle of the page at its own shape
                let j = J::parse(&text); let (pw, ph) = (j.get("w").num() as f32, j.get("h").num() as f32);
                let k = (360.0 / pw).min(360.0 / ph).min(1.0);
                let mut out: Vec<Action> = self.drop_hold(s).into_iter().collect();
                out.extend(self.new_thing("pic", s, vec![("file", j.get("file").clone()), ("w", num((pw * k).max(10.0))), ("h", num((ph * k).max(10.0)))])); out
            }
            "font" => { let Ok(n) = text.parse::<usize>() else { return vec![] };
                match Self::font_items(s, "").get(n).map(|i| i.0.clone()) {
                    Some(v) if v == "+" => { self.font_to = Some((self.key.clone(), self.font_for)); vec![Action::Dialog("file:ed:fontfile".into(), "Fonts (TTF, OTF)\0*.ttf;*.otf\0".into())] }
                    Some(v) => self.set_font(s, v),
                    None => vec![],
                } }
            "app" => { let Some(id) = text.parse::<usize>().ok().and_then(|n| self.apps.get(n)).map(|a| a.0.clone()) else { return vec![] }; self.new_thing("app", s, vec![("app", J::Str(id))]) }
            "btn" => { let Some(b) = text.parse::<usize>().ok().and_then(|n| BTNS.get(n)) else { return vec![] }; self.new_thing("btn", s, vec![("act", J::s(b.0))]) }
            "whole" => { // a whole part on or off again (layout Empty); not one of the undo steps
                let Some(p) = text.parse::<usize>().ok().and_then(|n| WHOLE.get(n)) else { return vec![] };
                let mut l: Vec<J> = s.get("blankParts").arr().to_vec();
                if l.iter().any(|v| v.str() == p.0) { l.retain(|v| v.str() != p.0); } else { l.push(J::s(p.0)); }
                *s = s.clone().set("blankParts", J::Arr(l.clone()));
                vec![Action::Send("settings".into(), "/settings".into(), format!("{{\"blankParts\":{}}}", J::Arr(l).js())), Action::Redraw]
            }
            "part" => { if let Some(p) = text.parse::<usize>().ok().and_then(|n| PARTS.get(n.wrapping_sub(1))) { self.key = p.0.to_string(); self.pick = None; self.more.clear(); self.scroll = 0.0; } vec![Action::Redraw] }
            _ => vec![],
        }
    }

    // ---- drawing: the outlines and frame over the page, then the panel ----
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, pad_b: f32, acc: D2D1_COLOR_F, s: &J) {
        if self.fonts.is_none() {
            let f = |fam: &str, wt: i32, sz: f32| gfx::font(fam, wt, sz);
            let made = (|| Some([f("Segoe UI", 400, 14.0)?, f("Segoe UI", 700, 15.0)?, f("Segoe UI", 400, 12.0)?, f("Segoe UI Variable Text", 600, 11.0)?, f("Segoe UI", 700, 14.0)?, ndecor::icon_font(22.0).or_else(|| f("Segoe UI", 400, 22.0))?]))();
            match made { Some(a) => self.fonts = Some(a), None => return } // (no fonts: skip this frame, don't crash)
        }
        self.sw = w; self.sh = h;
        if let Some((w, b)) = self.demo_el.as_deref().and_then(|d| d.split_once(':')).filter(|d| d.0.starts_with("box") && !self.spots.is_empty()) {
            let n: Vec<f32> = b.split(',').filter_map(|v| v.parse().ok()).collect(); let hold = w == "boxing"; self.demo_el = None;
            if let [x, y, x2, y2] = n[..] { if hold { self.band = Some((x, y)); self.mouse = Some((x2, y2)); } else { let v = caught(&self.spots, &span((x, y), (x2, y2)), (x, y)); self.pick_all(&v); } }
        }
        if let Some(el) = self.demo_el.take() { match self.spots.iter().find(|sp| sp.el == el).cloned() { Some(sp) => self.select(sp), None => self.demo_el = Some(el) } }
        let k = gfx::scale_of(rt);
        let [body, head, small, tag, bold, glyphs] = self.fonts.as_ref().unwrap();
        let (x, y) = self.mouse.unwrap_or((-1.0, -1.0));
        let (white, dim, dark, edge) = (hex("#f5f5f6", 1.0), hex("#a3a3ab", 1.0), hex("#17171b", 1.0), hex("#2b2b31", 1.0));
        let is_group = !self.key.is_empty() && !self.key.contains(':');
        // a whole group: each thing in it outlined (dashed, 2px out)
        if is_group { for sp in self.spots.iter().filter(|s| s.group == self.key) { gfx::dashed(rt, rect(sp.r.left - 2.5, sp.r.top - 2.5, sp.r.right - sp.r.left + 5.0, sp.r.bottom - sp.r.top + 5.0), 0.0, 1.0, D2D1_COLOR_F { a: 0.6, ..acc }); } }
        let fi = self.framed_at();
        let framed = fi.map(|i| self.spots[i].clone());
        let busy = self.band.is_some() || self.drag.is_some() || self.slide.is_some() || self.pan.is_some();
        // what a click would pick: a thin white outline (dark round it, so it shows on anything) and its name
        if !busy && !self.over_ui(x, y) && self.frame_edge(x, y).map_or(true, |e| e == 0) {
            if let Some(sp) = self.would_pick(x, y).filter(|i| Some(*i) != fi).map(|i| &self.spots[i]) {
                let r = sp.r;
                gfx::fill(rt, r, 3.0, D2D1_COLOR_F { a: 0.10, ..acc });
                gfx::ring_box(rt, rect(r.left - 1.0, r.top - 1.0, r.right - r.left + 2.0, r.bottom - r.top + 2.0), 4.0, 1.0, rgba(0, 0, 0, 0.55));
                gfx::ring_box(rt, r, 3.0, 1.5, rgba(255, 255, 255, 0.92));
                if let Some(l) = gfx::line(&tag, &sp.name, 246.0, 11.0, 0.0) { let tr = gfx::snap(rect(r.left - 1.0, (r.top - 3.0 - 19.0).max(0.0), l.width + 14.0, 19.0), k); gfx::fill(rt, tr, 5.0, rgba(255, 255, 255, 0.95)); gfx::text(rt, &l, tr.left + 7.0, tr.top + 4.0, rgba(0, 0, 0, 1.0)); }
            }
        }
        // the others picked with it, or of the same widget: a thin outline each
        let mates = self.set(s);
        let all = self.all(s); let several = all.len() > 1;
        if several { for sp in self.spots.iter().enumerate().filter(|(i, p)| Some(*i) != fi && all.contains(&pick_id(p))).map(|p| p.1) { gfx::ring_box(rt, sp.r, 4.0, 1.5, acc); } }
        // the frame round what is picked: 2px in the accent, white squares at its corners
        if let Some(f) = &framed {
            let r = f.r;
            gfx::ring_box(rt, rect(r.left - 1.0, r.top - 1.0, r.right - r.left + 2.0, r.bottom - r.top + 2.0), 5.0, 1.0, rgba(0, 0, 0, 0.53));
            gfx::ring_box(rt, r, 4.0, 2.0, acc);
            for (cx, cy) in [(r.left, r.top), (r.right, r.top), (r.left, r.bottom), (r.right, r.bottom)] {
                let c = rect(cx - 6.0, cy - 6.0, 12.0, 12.0);
                gfx::fill(rt, c, 3.0, rgba(255, 255, 255, 1.0)); gfx::ring_box(rt, c, 3.0, 2.0, acc);
            }
        }
        // the box being dragged, and what it would pick
        if let Some(from) = self.band.filter(|f| (x - f.0).abs() + (y - f.1).abs() >= 3.0) {
            let b = span(from, (x, y));
            for i in caught(&self.spots, &b, from) { gfx::ring_box(rt, self.spots[i].r, 4.0, 1.5, acc); }
            gfx::fill(rt, b, 0.0, D2D1_COLOR_F { a: 0.12, ..acc }); gfx::ring_box(rt, b, 0.0, 1.0, acc);
        }
        if let Some(gx) = self.guides.0 { gfx::fill(rt, rect(gx, 0.0, 1.0, h), 0.0, acc); }
        if let Some(gy) = self.guides.1 { gfx::fill(rt, rect(0.0, gy, w, 1.0), 0.0, acc); }

        // ---- the panel: 340 wide; its top (the title, Undo, Redo, Add, Done) stays put, the rest scrolls under it ----
        enum Blk { Crumbs, OneAll, PartDD, Sec(&'static str), Xywh, Row(Row), Pair(&'static str, B, &'static str, B), Check(&'static str, B, bool), FontAll, MyFont(usize), WName, Help }
        let (lh, cw, pw) = (18.2, 310.0, 340.0);
        let bh = lh + 14.0; // a button: 6px 10px inside, a 1px edge
        let kind = self.kind(s);
        let mine = self.mine(s);
        let dc = self.dc().is_some();
        let help = gfx::lines(&small, HELP, cw, 15.6, 0.0, 8);
        let mut blks = vec![Blk::Crumbs];
        if !dc && self.pick.is_some() && !self.key.is_empty() { blks.push(Blk::OneAll); }
        if !dc && !self.other { blks.push(Blk::PartDD); }
        if self.other || crate::monitors().len() > 1 { blks.push(Blk::Check("Show my other monitors", B::Other, self.other)); }
        let rws = rows(kind);
        for (i, name) in SECS.iter().enumerate() {
            let i = i as i32 - 1;
            let xywh = i == 0 && framed.is_some() && kind != ' ';
            if !xywh && !rws.iter().any(|r| r.sec == i) { continue; }
            blks.push(Blk::Sec(name));
            if xywh { blks.push(Blk::Xywh); }
            blks.extend(rws.iter().filter(|r| r.sec == i).map(|r| Blk::Row(*r)));
        }
        if dc && mine != J::Null {
            blks.extend([Blk::Sec("WIDGET"), Blk::Pair(if mates.len() > 1 { "Save these as a widget" } else { "Save as widget" }, B::SaveW, "Export\u{2026}", B::ExportW)]);
            if self.typing.as_ref().is_some_and(|t| t.0 == "wname") { blks.push(Blk::WName); }
            if !mine.get("g").str().is_empty() { blks.push(Blk::Pair("Take this widget apart", B::Apart, "", B::Quiet)); }
            blks.push(Blk::Sec(if several { "ALL OF THESE" } else { "THIS THING" }));
            if !self.other { blks.push(Blk::Check("On every page", B::EveryPage, mine.get("page").str().is_empty())); }
            let (order, all) = (Blk::Pair("Bring forward", B::Fwd, "Send back", B::Back), Blk::Pair("Duplicate", B::Dup, "Delete", B::Del));
            if several { blks.extend([all, Blk::Sec("THIS THING"), order]); } else { blks.extend([order, all]); } // (forward and back move only the one picked)
        }
        blks.extend([Blk::Sec("THE WHOLE OF DUSKSCAPE."), Blk::FontAll]);
        blks.extend((0..s.get("fonts").arr().len()).map(Blk::MyFont));
        if !dc && !self.key.is_empty() { blks.extend([Blk::Sec(if several { "ALL OF THESE" } else { "THIS THING" }), Blk::Pair(match (self.sty(s).hidden(), several) { (true, false) => "Show this again", (true, true) => "Show these again", (_, false) => "Hide this (Delete)", _ => "Hide these (Delete)" }, B::Hide, "", B::Quiet)]); }
        blks.push(Blk::Sec("RESET"));
        if !dc && !self.key.is_empty() { blks.push(Blk::Pair("Reset position and size", B::ResetBox, "Reset this part", B::ResetPart)); }
        let sure = self.sure.is_some_and(|(_, t)| t.elapsed().as_secs() < 4);
        blks.extend([Blk::Pair(if sure { "Sure? Your edits go, hidden parts return" } else { "Reset everything" }, B::ResetAll, "", B::Quiet), Blk::Help]);
        let help_h = help.as_ref().map_or(15.6, |l| l.1 as f32 * 15.6) + 8.0;
        let height = |b: &Blk| match b { Blk::Crumbs => lh + 10.0, Blk::OneAll | Blk::Pair(..) => bh + 8.0, Blk::PartDD => 42.0, Blk::Sec(_) => 30.0, Blk::Xywh => 64.0, Blk::Check(..) => 32.0, Blk::FontAll | Blk::WName => 40.0, Blk::MyFont(_) => 28.0, Blk::Help => help_h,
            Blk::Row(r) => if matches!(r.kind, Kind::Font | Kind::Words) { 40.0 } else { 34.0 } };
        let total: f32 = blks.iter().map(height).sum::<f32>() + 6.0;
        let hh = 15.0 + bh + 8.0 + bh + 12.0;
        let ph = (hh + total).min((h - pad_b - 24.0).max(hh + 60.0));
        self.scroll_max = (hh + total - ph).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.scroll_max);
        // where: top right, so it grows downwards; over on the left while what is picked would be under it; or where it was dragged to, moved up while it is too tall to fit there
        let low = (h - 16.0 - pad_b - ph).max(8.0); let def_y = low.min(16.0);
        if !busy && self.at.is_none() { self.left = framed.as_ref().is_some_and(|f| overlap(&f.r, &rect(w - 16.0 - pw, def_y, pw, ph)) && !overlap(&f.r, &rect(16.0, def_y, pw, ph))); }
        let (px, py) = match self.at { Some((ax, ay)) => (ax.clamp(0.0, (w - pw).max(0.0)), ay.clamp(0.0, low)), None => (if self.left { 16.0 } else { w - 16.0 - pw }, def_y) };
        let p = gfx::snap(rect(px, py, pw, ph), k);
        self.panel = p;
        let key = (((pw - 40.0) * k) as u32, ((ph - 40.0) * k).max(1.0) as u32);
        if self.shadow.as_ref().map_or(true, |s| s.0 != key) { // 0 20px 60px .7
            self.shadow = Some((key, gfx::soft_shadow(rt, key.0, key.1, 16.0 * k, 60.0 * k, rgba(0, 0, 0, 0.7), k)));
        }
        if let Some((_, Some((b, pad)))) = &self.shadow { gfx::draw(rt, b, rect(p.left + 20.0 - pad, p.top + 40.0 - pad, 300.0 + 2.0 * pad, ph - 40.0 + 2.0 * pad), 1.0); }
        gfx::fill(rt, p, 16.0, hex("#101013", 1.0)); gfx::border(rt, p, 16.0, acc);
        let mut btns: Vec<(D2D_RECT_F, B)> = vec![];
        let x0 = p.left + 15.0;
        let ui_free = self.icons.as_ref().map_or(true, |i| !inside(&i.r, x, y));
        let over = |r: &D2D_RECT_F| ui_free && inside(r, x, y);
        // a button: dark, an accent edge when hovered, filled with the accent when on, faded when it can't be used
        let button = |btns: &mut Vec<(D2D_RECT_F, B)>, bx: f32, by: f32, text: &str, b: B, on: bool, off: bool| -> f32 {
            let bw = gfx::width(&body, text, 0.0) + 22.0;
            let r = gfx::snap(rect(bx, by, bw, bh), k);
            gfx::layer(rt, r, if off { 0.4 } else { 1.0 }, || {
                gfx::fill(rt, r, 9.0, if on { acc } else { dark });
                gfx::border(rt, r, 9.0, if on || (!off && over(&r)) { acc } else { edge });
                if let Some(l) = gfx::line(&body, text, bw, lh, 0.0) { gfx::text(rt, &l, r.left + 11.0, r.top + 7.0, white); }
            });
            if !off { btns.push((r, b)); }
            bw
        };
        let bw_of = |t: &str| gfx::width(&body, t, 0.0) + 22.0;
        // a small box holding a number (or the words): a click types into it
        let numbox = |r: D2D_RECT_F, text: &str, faint: bool, typing: Option<&mut TextField>| {
            let lit = typing.is_some();
            gfx::fill(rt, r, 6.0, dark); gfx::border(rt, r, 6.0, if lit || over(&r) { acc } else { edge });
            match typing {
                Some(t) => t.draw_text(rt, rect(r.left + 7.0, r.top, r.right - r.left - 12.0, r.bottom - r.top), &small, acc, Some(true)),
                None => if let Some(l) = gfx::line(&small, text, r.right - r.left - 12.0, 15.6, 0.0) { gfx::text(rt, &l, r.left + 7.0, (r.top + r.bottom) / 2.0 - 7.8, if faint { hex("#6f6f78", 1.0) } else { white }); },
            }
        };
        // ---- the part that scrolls ----
        let view = rect(p.left + 1.0, p.top + hh, pw - 2.0, ph - hh - 8.0);
        let clip = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(view.top), bottom: r.bottom.min(view.bottom), ..r };
        let put = |btns: &mut Vec<(D2D_RECT_F, B)>, r: D2D_RECT_F, b: B| { let c = clip(r); if c.bottom > c.top { btns.push((c, b)); } };
        unsafe { rt.PushAxisAlignedClip(&view, D2D1_ANTIALIAS_MODE_ALIASED); }
        let mut cy = view.top - self.scroll;
        for blk in &blks {
            let bhh = height(blk);
            if cy + bhh < view.top || cy > view.bottom { cy += bhh; continue; }
            match blk {
                Blk::Crumbs => { // "Clock card › Music player › Album cover": each one before the last picks that level
                    if is_group { if let Some(l) = gfx::line(&bold, &format!("All: {}", part_name(&self.key)), cw, lh, 0.0) { gfx::text(rt, &l, x0, cy, white); } }
                    else if let Some(i) = fi {
                        let mut ch = chain(&self.spots, i);
                        let wd = |i: usize| gfx::width(if Some(i) == fi { &bold } else { &body }, &self.spots[i].name, 0.0).min(150.0);
                        while ch.len() > 1 && ch.iter().map(|&i| wd(i) + 18.0).sum::<f32>() - 18.0 > cw { ch.remove(0); }
                        let mut bx = x0;
                        for (n, &j) in ch.iter().enumerate() {
                            let last = n + 1 == ch.len();
                            let r = rect(bx, cy, wd(j), lh);
                            if let Some(l) = gfx::line(if last { &bold } else { &body }, &self.spots[j].name, 150.0, lh, 0.0) { gfx::text(rt, &l, bx, cy, if last || over(&clip(r)) { white } else { dim }); }
                            if !last { put(&mut btns, r, B::Crumb(j)); if let Some(l) = gfx::line(&body, "\u{203a}", 20.0, lh, 0.0) { gfx::text(rt, &l, r.right + 6.0, cy, dim); } }
                            bx = r.right + 18.0;
                        }
                    } else if let Some(l) = gfx::line(&body, if self.key.is_empty() { "Nothing picked: click anything on the page" } else { "Not on this page" }, cw, lh, 0.0) { gfx::text(rt, &l, x0, cy, dim); }
                }
                Blk::OneAll => {
                    let single = self.key.starts_with("el:");
                    let group = self.pick.as_ref().map(|p| p.group).filter(|g| !g.is_empty());
                    let has_el = self.pick.as_ref().is_some_and(|p| !p.el.is_empty());
                    let mut b2: Vec<(D2D_RECT_F, B)> = vec![];
                    button(&mut b2, x0, cy, "This one only", B::One, single, !has_el);
                    let all_t = group.map_or("No group".to_string(), |g| format!("All {}", part_name(g).to_lowercase()));
                    button(&mut b2, x0 + cw - bw_of(&all_t), cy, &all_t, B::All, !single, group.is_none());
                    for (r, b) in b2 { put(&mut btns, r, b); }
                }
                Blk::PartDD => { let r = gfx::snap(rect(x0, cy, cw, 34.0), k); self.part_dd().draw(rt, r, &body, acc, (dark, edge), over(&clip(r))); put(&mut btns, r, B::Part); }
                Blk::Sec(name) => { if let Some(l) = gfx::line(&tag, name, cw, 11.0, 1.1) { gfx::text(rt, &l, x0, cy + 12.0, hex("#8b8b94", 1.0)); gfx::fill(rt, gfx::snap(rect(x0 + l.width + 8.0, cy + 17.0, cw - l.width - 8.0, 1.0), k), 0.0, hex("#ffffff14", 1.0)); } }
                Blk::Xywh => {
                    for (n, f) in ["x", "y", "w", "h"].into_iter().enumerate() {
                        let (bx, by) = (x0 + (n % 2) as f32 * 160.0, cy + (n / 2) as f32 * 32.0);
                        if let Some(l) = gfx::line(&body, ["X", "Y", "W", "H"][n], 16.0, lh, 0.0) { gfx::text(rt, &l, bx, by + (26.0 - lh) / 2.0, dim); }
                        let r = gfx::snap(rect(bx + 20.0, by, 122.0, 26.0), k);
                        let v = self.shown(f, s).map_or(String::new(), |v| v.round().to_string());
                        numbox(r, &v, false, self.typing.as_mut().filter(|t| t.0 == f).map(|t| &mut t.1));
                        put(&mut btns, r, B::Num(f));
                    }
                }
                Blk::Row(row) => {
                    let rh = bhh - 6.0;
                    let v = mine.get(row.f);
                    let has = v != &J::Null;
                    let mid = cy + rh / 2.0;
                    if let Some(l) = gfx::line(&body, row.label, 104.0, lh, 0.0) { gfx::text(rt, &l, x0, mid - lh / 2.0, if has { white } else { dim }); }
                    let cx = x0 + 108.0;
                    let mut can_x = has;
                    match row.kind {
                        Kind::Color => {
                            let c = gfx::snap(rect(cx, mid - 13.0, 172.0, 26.0), k);
                            gfx::fill(rt, c, 6.0, dark); gfx::border(rt, c, 6.0, if over(&clip(c)) { acc } else { edge });
                            if has { gfx::fill(rt, rect(c.left + 4.0, c.top + 4.0, 40.0, 18.0), 3.0, hex(v.str(), 1.0)); }
                            if let Some(l) = gfx::line(&small, if has { v.str() } else { "as it is" }, 110.0, 15.6, 0.0) { gfx::text(rt, &l, c.left + if has { 52.0 } else { 9.0 }, mid - 7.8, if has { white } else { hex("#6f6f78", 1.0) }); }
                            put(&mut btns, c, B::Ctl(row.f));
                        }
                        Kind::Range(lo, hi) => {
                            let now = if has { v.num() as f32 } else if matches!(row.f, "zoom" | "opacity") { 100.0 } else { lo.max(0.0).min(hi) };
                            let ctl = gfx::snap(rect(cx, cy, 118.0, rh), k);
                            let sliding = self.slide.as_ref().is_some_and(|sl| sl.0 == row.f);
                            let sl = self.sliders.entry(row.f).or_insert_with(|| Slider::new(0.0));
                            if !sliding { sl.value = ((now - lo) / (hi - lo)).clamp(0.0, 1.0); }
                            sl.draw(rt, ctl, acc, over(&clip(ctl)));
                            put(&mut btns, ctl, B::Ctl(row.f));
                            let nb = gfx::snap(rect(cx + 124.0, mid - 12.0, 48.0, 24.0), k);
                            numbox(nb, &now.round().to_string(), !has, self.typing.as_mut().filter(|t| t.0 == row.f).map(|t| &mut t.1));
                            put(&mut btns, nb, B::Num(row.f));
                        }
                        Kind::Font => { let c = gfx::snap(rect(cx, cy, 172.0, rh), k); DropDown::new(Self::font_items(s, "(normal)"), v.str()).draw(rt, c, &small, acc, (dark, edge), over(&clip(c))); put(&mut btns, c, B::Ctl(row.f)); }
                        Kind::Pick(l) => { let c = gfx::snap(rect(cx, cy, 172.0, rh), k); DropDown::new(l.iter().map(|i| (i.0.to_string(), i.1.to_string())).collect(), v.str()).draw(rt, c, &small, acc, (dark, edge), over(&clip(c))); put(&mut btns, c, B::Ctl(row.f)); can_x = false; }
                        Kind::Words => { let c = gfx::snap(rect(cx, cy + 3.0, 202.0, 28.0), k); numbox(c, v.str(), false, self.typing.as_mut().filter(|t| t.0 == "text").map(|t| &mut t.1)); put(&mut btns, c, B::Num("text")); can_x = false; }
                        Kind::Check => {
                            let c = gfx::snap(rect(cx + 2.0, mid - 8.0, 16.0, 16.0), k); let on = v == &J::Bool(true);
                            gfx::fill(rt, c, 4.0, if on { acc } else { dark }); gfx::border(rt, c, 4.0, if on || over(&clip(c)) { acc } else { hex("#8a8a93", 1.0) });
                            if on { gfx::svg_stroke(rt, "M5 12l5 5L19 7", c.left + 2.0, c.top + 2.0, 12.0, 3.0, rgba(255, 255, 255, 1.0)); }
                            put(&mut btns, rect(cx, cy, 60.0, rh), B::Ctl(row.f));
                        }
                        Kind::Arrow => { let mut b2 = vec![]; button(&mut b2, cx, mid - bh / 2.0, ["None", "One end", "Both ends"][(v.num() as usize).min(2)], B::Ctl(row.f), false, false); for (r, b) in b2 { put(&mut btns, r, b); } can_x = false; }
                    }
                    if can_x { // back to its normal look
                        let xr = gfx::snap(rect(x0 + cw - 24.0, mid - 12.0, 24.0, 24.0), k);
                        gfx::fill(rt, xr, 7.0, dark); gfx::border(rt, xr, 7.0, if over(&clip(xr)) { acc } else { edge });
                        if let Some(l) = gfx::line(&body, "\u{d7}", 24.0, lh, 0.0) { gfx::text(rt, &l, xr.left + (24.0 - l.width) / 2.0, xr.top + 3.0, white); }
                        put(&mut btns, xr, B::X(row.f));
                    }
                }
                Blk::Pair(a, ba, b, bb) => {
                    let mut b2 = vec![];
                    button(&mut b2, x0, cy, a, *ba, *ba == B::ResetAll && sure, false);
                    if !b.is_empty() { button(&mut b2, x0 + cw - bw_of(b), cy, b, *bb, false, false); }
                    for (r, b) in b2 { put(&mut btns, r, b); }
                }
                Blk::Check(label, b, on) => {
                    let c = gfx::snap(rect(x0 + 1.0, cy + 6.0, 16.0, 16.0), k);
                    let r = rect(x0, cy, 26.0 + gfx::width(&body, label, 0.0), 28.0);
                    gfx::fill(rt, c, 4.0, if *on { acc } else { dark }); gfx::border(rt, c, 4.0, if *on || over(&clip(r)) { acc } else { hex("#8a8a93", 1.0) });
                    if *on { gfx::svg_stroke(rt, "M5 12l5 5L19 7", c.left + 2.0, c.top + 2.0, 12.0, 3.0, rgba(255, 255, 255, 1.0)); }
                    if let Some(l) = gfx::line(&body, label, cw, lh, 0.0) { gfx::text(rt, &l, x0 + 26.0, cy + 14.0 - lh / 2.0, white); }
                    put(&mut btns, r, *b);
                }
                Blk::FontAll => {
                    if let Some(l) = gfx::line(&body, "Font", 104.0, lh, 0.0) { gfx::text(rt, &l, x0, cy + 17.0 - lh / 2.0, white); }
                    let c = gfx::snap(rect(x0 + 108.0, cy, 202.0, 34.0), k);
                    DropDown::new(Self::font_items(s, "(duskscape.'s own)"), s.get("fontAll").str()).draw(rt, c, &small, acc, (dark, edge), over(&clip(c)));
                    put(&mut btns, c, B::FontAll);
                }
                Blk::MyFont(i) => { // one of your fonts, and the x that removes it
                    let name = s.get("fonts").at(*i).get("name").str();
                    if let Some(l) = gfx::line(&small, &format!("Yours: {name}"), cw - 34.0, 15.6, 0.0) { gfx::text(rt, &l, x0, cy + 12.0 - 7.8, dim); }
                    let ask = self.sure_font.is_some_and(|(n, t)| n == *i && t.elapsed().as_secs() < 4); // (first click shows "Sure?")
                    let xw = if ask { 52.0 } else { 24.0 };
                    let xr = gfx::snap(rect(x0 + cw - xw, cy, xw, 24.0), k);
                    gfx::fill(rt, xr, 7.0, dark); gfx::border(rt, xr, 7.0, if ask || over(&clip(xr)) { acc } else { edge });
                    if let Some(l) = gfx::line(&body, if ask { "Sure?" } else { "\u{d7}" }, xw, lh, 0.0) { gfx::text(rt, &l, xr.left + (xw - l.width) / 2.0, xr.top + 3.0, white); }
                    put(&mut btns, xr, B::FontX(*i));
                }
                Blk::WName => { // the new widget's name, being typed
                    if let Some(l) = gfx::line(&body, "Its name", 104.0, lh, 0.0) { gfx::text(rt, &l, x0, cy + 17.0 - lh / 2.0, white); }
                    let c = gfx::snap(rect(x0 + 108.0, cy + 3.0, 202.0, 28.0), k);
                    numbox(c, "", false, self.typing.as_mut().filter(|t| t.0 == "wname").map(|t| &mut t.1)); put(&mut btns, c, B::Num("wname"));
                }
                Blk::Help => if let Some((l, _)) = &help { gfx::text(rt, l, x0, cy, hex("#8b8b94", 1.0)); },
            }
            cy += bhh;
        }
        unsafe { rt.PopAxisAlignedClip(); }
        if self.scroll_max > 0.0 { // how far down it is
            let (th, track) = ((view.bottom - view.top) * (view.bottom - view.top) / (hh + total - 8.0).max(1.0), view.bottom - view.top);
            gfx::fill(rt, rect(p.right - 6.0, view.top + (track - th) * self.scroll / self.scroll_max, 3.0, th), 1.5, hex("#ffffff30", 1.0));
        }
        // ---- its top: drag it by here ----
        btns.push((rect(p.left, p.top, pw, hh), B::Head));
        let mut cy = p.top + 15.0;
        if let Some(l) = gfx::line(&head, "Edit look", 200.0, 19.5, 0.0) { gfx::text(rt, &l, x0, cy + (bh - 19.5) / 2.0, white); }
        let mut bx = x0 + cw - bw_of("Done") - 4.0 - bw_of("\u{203a}") - 4.0 - bw_of("\u{2039}");
        bx += button(&mut btns, bx, cy, "\u{2039}", B::Prev, false, false) + 4.0;
        bx += button(&mut btns, bx, cy, "\u{203a}", B::Next, false, false) + 4.0;
        button(&mut btns, bx, cy, "Done", B::Done, false, false);
        cy += bh + 8.0;
        let uw = button(&mut btns, x0, cy, "\u{21b6} Undo", B::Undo, false, self.past.is_empty());
        button(&mut btns, x0 + uw + 6.0, cy, "Redo \u{21b7}", B::Redo, false, self.next.is_empty());
        let ax = x0 + cw - bw_of("+ Add");
        button(&mut btns, ax, cy, "+ Add", B::Add, self.add_open, false);
        gfx::fill(rt, gfx::snap(rect(p.left + 1.0, p.top + hh - 1.0, pw - 2.0, 1.0), k), 0.0, hex("#ffffff14", 1.0));
        // the Add list, under its button
        if self.add_open {
            let list = adds(s, &self.decor.page);
            let lh_all = list.len() as f32 * 30.0 + 10.0;
            let top = if cy + bh + 4.0 + lh_all > h - 8.0 { (cy - 4.0 - lh_all).max(8.0) } else { cy + bh + 4.0 }; // (no room under the button: it opens upward)
            let r = gfx::snap(rect((ax + bw_of("+ Add") - 200.0).max(0.0), top, 200.0, lh_all), k);
            gfx::fill(rt, r, 12.0, hex("#1b1b20", 1.0)); gfx::border(rt, r, 12.0, acc);
            btns.push((r, B::Quiet));
            for (n, &i) in list.iter().enumerate() {
                let a = ADD[i];
                let ir = rect(r.left + 5.0, r.top + 5.0 + n as f32 * 30.0, 190.0, 30.0);
                if over(&ir) { gfx::fill(rt, ir, 8.0, hex("#ffffff14", 1.0)); }
                if let Some(l) = gfx::line(&body, a.1, 170.0, lh, 0.0) { gfx::text(rt, &l, ir.left + 11.0, ir.top + 15.0 - lh / 2.0, white); }
                btns.push((ir, B::AddItem(i)));
            }
        }
        // the icon grid: a box beside the panel, a search line over 7 icons a row
        if let Some(ic) = &mut self.icons {
            let (iw, ih) = (372.0, 430.0f32.min(h - pad_b - 16.0));
            let r = gfx::snap(rect(if p.left - iw - 10.0 >= 0.0 { p.left - iw - 10.0 } else { (p.right + 10.0).min(w - iw) }, (h - pad_b - ih - 16.0).max(8.0).min(p.top.max(8.0)), iw, ih), k);
            ic.r = r;
            gfx::fill(rt, r, 16.0, hex("#101013", 1.0)); gfx::border(rt, r, 16.0, acc);
            btns.push((r, B::Quiet));
            if let Some(l) = gfx::line(&head, "Pick an icon", 200.0, 19.5, 0.0) { gfx::text(rt, &l, r.left + 15.0, r.top + 15.0, white); }
            let xr = gfx::snap(rect(r.right - 15.0 - 26.0, r.top + 11.0, 26.0, 26.0), k);
            gfx::fill(rt, xr, 8.0, dark); gfx::border(rt, xr, 8.0, if inside(&xr, x, y) { acc } else { edge });
            if let Some(l) = gfx::line(&body, "\u{d7}", 26.0, lh, 0.0) { gfx::text(rt, &l, xr.left + (26.0 - l.width) / 2.0, xr.top + 4.0, white); }
            btns.push((xr, B::IconClose));
            let qr = gfx::snap(rect(r.left + 15.0, r.top + 46.0, iw - 30.0, 34.0), k);
            ic.q.draw(rt, qr, &body, acc, Some(true));
            btns.push((qr, B::IconBox));
            let words: Vec<String> = ic.q.value.to_lowercase().split_whitespace().map(str::to_string).collect();
            let list: Vec<&(u32, &str)> = ndecor::ICONS.iter().filter(|i| words.iter().all(|wd| i.1.contains(wd.as_str()))).collect();
            let grid = rect(r.left + 11.0, qr.bottom + 10.0, 350.0, r.bottom - qr.bottom - 10.0 - 34.0);
            ic.max = (((list.len() + 6) / 7) as f32 * 50.0 - (grid.bottom - grid.top)).max(0.0);
            ic.scroll = ic.scroll.clamp(0.0, ic.max);
            let mut named = "";
            unsafe { rt.PushAxisAlignedClip(&grid, D2D1_ANTIALIAS_MODE_ALIASED); }
            for (n, i) in list.iter().enumerate() {
                let c = rect(grid.left + (n % 7) as f32 * 50.0, grid.top + (n / 7) as f32 * 50.0 - ic.scroll, 48.0, 48.0);
                if c.bottom < grid.top || c.top > grid.bottom { continue; }
                let hit = D2D_RECT_F { top: c.top.max(grid.top), bottom: c.bottom.min(grid.bottom), ..c };
                if inside(&hit, x, y) { gfx::fill(rt, c, 10.0, D2D1_COLOR_F { a: 0.35, ..acc }); named = i.1; }
                if let Some(l) = gfx::line(&glyphs, &char::from_u32(i.0).unwrap_or(' ').to_string(), 60.0, 22.0, 0.0) { gfx::text(rt, &l, c.left + (48.0 - l.width) / 2.0, c.top + 13.0, white); }
                btns.push((hit, B::Icon(i.0)));
            }
            unsafe { rt.PopAxisAlignedClip(); }
            let foot = if list.is_empty() { "No icon by that name" } else if named.is_empty() { "Click one to put it on the page" } else { named };
            if let Some(l) = gfx::line(&small, foot, iw - 30.0, 15.6, 0.0) { gfx::text(rt, &l, r.left + 15.0, r.bottom - 26.0, dim); }
        }
        self.btns = btns;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sp(group: &'static str, el: &str, x: f32, y: f32, w: f32, h: f32) -> Spot { Spot { r: rect(x, y, w, h), group, el: el.into(), name: el.into(), k: 1.0, from: [rect(0.0, 0.0, 0.0, 0.0); 2] } }
    // a clock added, then its corner dragged: letters and box together, the far corner staying where it was
    #[test]
    fn a_clock_grows_by_its_corner() {
        let mut e = Editor::new(); e.on = true; e.sw = 1366.0; e.sh = 768.0;
        let mut s = J::parse(r##"{"styles":{},"decor":[],"fontAll":"","accent":"#112233"}"##);
        e.new_thing("clock", &mut s, vec![]);
        let get = |s: &J| { let d = s.get("decor").at(0).clone(); let n = |k: &str| d.get(k).num() as f32; (n("x"), n("y"), n("w"), n("h"), n("size")) };
        let (x, y, w, h, size) = get(&s); assert_eq!((h, size), (120.0, 96.0));
        let id = s.get("decor").at(0).get("id").str().to_string();
        e.spots = vec![sp("decor", &id, x, y, w, h)]; e.mouse = Some((x, y)); e.press(&mut s);
        for i in 1..=10 { let i = i as f32 / 10.0; e.mouse_move(x - w * i, y - h * i, true, &mut s); }
        let b = get(&s); assert_eq!((b.3, b.4), (240.0, 192.0)); assert!((b.0 + b.2 - x - w).abs() <= 1.0 && (b.1 + b.3 - y - h).abs() <= 1.0, "{b:?}");
        e.release(&mut s); e.undo(&mut s, false); assert_eq!(get(&s), (x, y, w, h, size));
    }
    fn page() -> Vec<Spot> { vec![sp("hero", "#hero", 0.0, 0.0, 500.0, 600.0), sp("music", "#np", 100.0, 200.0, 300.0, 300.0), sp("cover", "#np .cover", 150.0, 220.0, 200.0, 200.0), sp("songtitle", "#np .title", 100.0, 430.0, 300.0, 30.0)] }
    #[test]
    fn the_smallest_thing_under_the_mouse_is_picked() {
        let s = page();
        assert_eq!(pick_at(&s, 200.0, 300.0, None, false), Some(2));
        assert_eq!(pick_at(&s, 120.0, 210.0, None, false), Some(1));
        assert_eq!(pick_at(&s, 10.0, 10.0, None, false), Some(0));
        assert_eq!(pick_at(&s, 900.0, 10.0, None, false), None);
        // a big area that is picked never hides what is inside it, wherever the last click was
        assert_eq!(pick_at(&s, 200.0, 300.0, Some(("hero", "#hero")), false), Some(2));
        assert_eq!(pick_at(&s, 200.0, 440.0, Some(("music", "#np")), false), Some(3));
        // two things of one size: the one drawn later (on top)
        let mut t = page(); t.push(sp("decor", "d1", 150.0, 220.0, 200.0, 200.0));
        assert_eq!(pick_at(&t, 200.0, 300.0, None, false), Some(4));
    }
    #[test]
    fn the_same_place_again_steps_out() {
        let s = page();
        assert_eq!(pick_at(&s, 200.0, 300.0, Some(("cover", "#np .cover")), true), Some(1));
        assert_eq!(pick_at(&s, 200.0, 300.0, Some(("music", "#np")), true), Some(0));
        assert_eq!(pick_at(&s, 200.0, 300.0, Some(("hero", "#hero")), true), Some(2)); // from the outermost: back to the smallest
        assert_eq!(pick_at(&s, 200.0, 300.0, Some(("songtitle", "#np .title")), true), Some(2)); // what is picked is not there: the smallest
        assert_eq!(pick_at(&s, 10.0, 10.0, Some(("hero", "#hero")), true), Some(0)); // nothing to step out to
    }
    #[test]
    fn the_levels_a_thing_is_inside() {
        let s = page();
        assert_eq!(chain(&s, 2), vec![0, 1, 2]);
        assert_eq!(chain(&s, 3), vec![0, 1, 3]);
        assert_eq!(chain(&s, 0), vec![0]);
    }
    #[test]
    fn only_the_rows_that_apply() {
        let has = |k: char, f: &str| rows(k).iter().any(|r| r.f == f);
        assert!(has('t', "font") && has('t', "color") && has('b', "bold"));
        assert!(!has('p', "font") && !has('p', "bg") && !has('p', "color") && has('p', "radius") && has('p', "border"));
        assert!(!has('c', "font") && !has('i', "size") && has('i', "color"));
        assert!(has('L', "arrow") && !has('L', "radius") && has('T', "text") && !has('R', "text") && has('R', "rot") && !has('t', "rot"));
        assert!(rows(' ').is_empty());
        let mut seen = std::collections::HashSet::new(); assert!(PARTS.iter().all(|p| seen.insert(p.0) && "tbpic".contains(p.2)));
    }
    // a widget: its things are picked, moved, copied and removed as one; Ctrl+click adds a loose thing to them
    #[test]
    fn widgets_move_as_one() {
        let mut e = Editor::new(); e.sw = 1920.0; e.sh = 1080.0;
        let mut s = J::parse(r#"{"decor":[{"id":"d1","t":"rect","page":"home","x":100,"y":100,"w":50,"h":50,"g":"w1"},{"id":"d2","t":"stat","page":"home","x":200,"y":120,"w":50,"h":50,"g":"w1"},{"id":"d3","t":"text","page":"home","x":500,"y":500,"w":50,"h":50}],"myWidgets":[]}"#);
        let xy = |s: &J| s.get("decor").arr().iter().map(|d| (d.get("x").num() as i32, d.get("y").num() as i32)).collect::<Vec<_>>();
        e.key = "dc:d1".into();
        assert_eq!(e.set(&s), ["d1", "d2"]);
        e.put(&mut s, "x", Some(num(130.0))); assert_eq!(xy(&s), [(130, 100), (230, 120), (500, 500)]);
        e.more = vec!["d3".into()];
        e.put(&mut s, "y", Some(num(90.0))); assert_eq!(xy(&s), [(130, 90), (230, 110), (500, 490)]);
        e.save_widget(&mut s, "Corner"); // all three: one widget now, on the page and in the list
        assert_eq!(e.set(&s).len(), 3);
        let w = s.get("myWidgets").at(0); assert_eq!((w.get("name").str(), w.get("items").arr().len(), w.get("items").at(1).get("x").num()), ("Corner", 3, 100.0));
        e.decor.page = "media".into(); e.add_widget(&mut s, 0);
        let l = s.get("decor").arr(); assert_eq!((l.len(), l[5].get("page").str(), l[5].get("id").str()), (6, "media", "d6"));
        assert!(l[3].get("g") == l[5].get("g") && l[3].get("g") != l[0].get("g"));
        e.del(&mut s); assert_eq!(s.get("decor").arr().len(), 3); // (only the copy goes)
        e.key = "dc:d1".into(); e.decor.page = "home".into(); let steps = e.past.len();
        let pages = |s: &J| s.get("decor").arr().iter().map(|d| d.get("page").str().to_string()).collect::<Vec<_>>();
        e.button(B::EveryPage, &mut s); assert_eq!(pages(&s), ["", "", ""]); assert_eq!(e.past.len(), steps + 1);
        e.button(B::EveryPage, &mut s); assert_eq!(pages(&s), ["home", "home", "home"]);
    }
    // a box dragged from an empty spot: all it touches is picked, moves, and goes as one step each
    #[test]
    fn a_box_picks_all_it_touches() {
        let mut e = Editor::new(); e.on = true; e.sw = 1920.0; e.sh = 1080.0;
        let mut s = J::parse(r#"{"styles":{},"decor":[{"id":"d1","t":"rect","page":"","x":600,"y":100,"w":50,"h":50}],"fontAll":"","myWidgets":[]}"#);
        let first = Editor::state(&s);
        let mut half = sp("music", "#np", 100.0, 200.0, 300.0, 300.0); half.k = 0.5; // (drawn at half size: it has to move twice as many of its own pixels)
        e.spots = vec![sp("hero", "#hero", 0.0, 0.0, 500.0, 600.0), half, sp("cover", "#np .cover", 150.0, 220.0, 200.0, 200.0), sp("decor", "d1", 600.0, 100.0, 50.0, 50.0), sp("apptile", "#t1", 700.0, 100.0, 60.0, 60.0)];
        NEST.with(|n| { n.borrow_mut().up.insert("#np .cover".into(), "#np".into()); });
        let drag = |e: &mut Editor, s: &mut J, a: (f32, f32), b: (f32, f32)| { e.mouse = Some(a); e.press(s); e.mouse_move(b.0, b.1, true, s); e.release(s); };
        drag(&mut e, &mut s, (20.0, 20.0), (720.0, 300.0)); // (begun on the clock card: that is the background; the cover goes with its player)
        assert_eq!((e.key.as_str(), e.more.join(" "), e.past.len()), ("dc:d1", "el:#np el:#t1".into(), 0));
        // any of them takes them all along
        drag(&mut e, &mut s, (730.0, 130.0), (740.0, 120.0));
        let at = |s: &J, k: &str| (styles(s).get(k).get("x").num(), styles(s).get(k).get("y").num());
        assert_eq!((at(&s, "el:#np"), at(&s, "el:#t1"), s.get("decor").at(0).get("x").num(), styles(&s).get("el:#np .cover"), e.past.len()), ((20.0, -20.0), (10.0, -10.0), 610.0, &J::Null, 1));
        e.key("ArrowLeft", false, true, &mut s); assert_eq!((at(&s, "el:#np").0, at(&s, "el:#t1").0, s.get("decor").at(0).get("x").num(), e.past.len()), (0.0, 0.0, 600.0, 2));
        // Ctrl+click takes one out and puts it back; then Delete removes the added one and hides the others
        e.ctrl = true; e.click_pick(730.0, 130.0); assert_eq!(e.more, ["el:#np"]); e.click_pick(200.0, 300.0); assert!(e.more.is_empty()); e.click_pick(110.0, 490.0); assert_eq!(e.more, ["el:#np"]); e.click_pick(730.0, 130.0); assert_eq!(e.more, ["el:#np", "el:#t1"]);
        e.click_pick(610.0, 110.0); assert_eq!((e.key.as_str(), e.more.join(" ")), ("el:#np", "el:#t1".into())); e.click_pick(610.0, 110.0); assert_eq!((e.key.as_str(), e.more.len()), ("dc:d1", 2)); e.ctrl = false; // (the leading one out and in)
        e.key("Delete", false, false, &mut s);
        assert!(s.get("decor").arr().is_empty() && ["#np", "#t1"].iter().all(|el| Sty::of(styles(&s), "", el).hidden())); assert_eq!((e.past.len(), e.key.as_str()), (3, ""));
        while !e.past.is_empty() { e.undo(&mut s, false); } assert_eq!(Editor::state(&s), first);
        // under 3px is a click; a box that catches nothing is one too; Esc stops a box
        drag(&mut e, &mut s, (720.0, 120.0), (721.0, 121.0)); assert_eq!((e.key.as_str(), e.more.len()), ("el:#t1", 0));
        drag(&mut e, &mut s, (900.0, 700.0), (1000.0, 800.0)); assert_eq!(e.key, "");
        e.mouse = Some((690.0, 90.0)); e.press(&mut s); assert!(e.holding()); e.mouse_move(800.0, 200.0, false, &mut s); e.key("Escape", false, false, &mut s); e.release(&mut s); assert!(e.key.is_empty() && e.band.is_none());
        // only parts of duskscape. itself: hidden and shown again together
        drag(&mut e, &mut s, (560.0, 190.0), (20.0, 610.0)); assert_eq!((e.key.as_str(), e.more.len()), ("el:#hero", 1));
        e.spots.retain(|p| p.group != "decor"); drag(&mut e, &mut s, (690.0, 90.0), (90.0, 410.0)); let n = e.past.len(); e.button(B::Hide, &mut s); assert_eq!(e.past.len(), n + 1); e.button(B::Hide, &mut s); assert_eq!(Editor::state(&s), first);
    }
    #[test]
    fn edits_are_kept_and_undone() {
        let mut e = Editor::new(); e.on = true; e.sw = 1920.0; e.sh = 1080.0;
        let mut s = J::parse(r#"{"styles":{},"decor":[{"id":"d1","t":"text","text":"Hi","page":"home","x":100,"y":100,"w":50,"h":50}],"fontAll":"","myWidgets":[]}"#);
        let first = Editor::state(&s);
        // a whole group hidden, then shown again from one tile that also has its own hide: one step, and the tile stays picked
        let tile = sp("apptile", "#t1", 0.0, 0.0, 50.0, 50.0);
        e.select(tile.clone()); e.button(B::Hide, &mut s); e.button(B::All, &mut s); e.button(B::Hide, &mut s);
        assert!(Sty::of(&styles(&s), "apptile", "#t2").hidden());
        e.select(tile); let steps = e.past.len(); e.button(B::Hide, &mut s);
        assert_eq!((styles(&s).js().as_str(), e.past.len(), e.key.as_str()), ("{}", steps + 1, "el:#t1"));
        while !e.past.is_empty() { e.undo(&mut s, false); } assert_eq!(Editor::state(&s), first);
        // the one font for everything: undone and redone, not touched by another edit's undo
        e.font_for = "fontall"; e.set_font(&mut s, "Georgia".into()); assert_eq!(s.get("fontAll").str(), "Georgia");
        e.key = "dc:d1".into(); e.change(&mut s, "x", Some(num(200.0))); e.undo(&mut s, false); assert_eq!((s.get("fontAll").str(), s.get("decor").at(0).get("x").num()), ("Georgia", 100.0));
        e.undo(&mut s, false); assert_eq!(Editor::state(&s), first); e.undo(&mut s, true); assert_eq!(s.get("fontAll").str(), "Georgia");
        // a font file read slowly: it goes to what it was picked for, not to what is picked by then; that thing gone, to nothing
        let at = Editor::state(&s); e.font_for = "font"; e.font_to = Some(("dc:d1".into(), "font")); e.key = "music".into(); e.on_net("fontfile", b"Georgia".to_vec(), &mut s);
        assert_eq!((s.get("decor").at(0).get("font").str(), e.key.as_str(), styles(&s).get("music")), ("Georgia", "music", &J::Null)); e.undo(&mut s, false); assert_eq!(Editor::state(&s), at);
        e.font_to = Some(("dc:gone".into(), "font")); e.on_net("fontfile", b"Georgia".to_vec(), &mut s); assert_eq!(Editor::state(&s), at); e.key = "dc:d1".into();
        // ...and so does a colour
        e.key = "music".into(); e.on_net("c:color:dc:d1", b"#AABBCC".to_vec(), &mut s); assert_eq!((s.get("decor").at(0).get("color").str(), e.key.as_str(), styles(&s).get("music")), ("#aabbcc", "music", &J::Null)); e.undo(&mut s, false);
        e.on_net("c:color:dc:gone", b"#AABBCC".to_vec(), &mut s); assert_eq!(Editor::state(&s), at); e.key = "dc:d1".into();
        // a typed number is taken when "Save as widget" is pressed, and the name box then stays open for a second press
        e.button(B::Num("w"), &mut s); for c in ["3", "0", "0"] { e.key(c, false, false, &mut s); }
        e.panel = rect(0.0, 0.0, 300.0, 300.0); e.btns = vec![(rect(0.0, 0.0, 50.0, 20.0), B::SaveW)]; e.mouse = Some((5.0, 5.0));
        e.press(&mut s); assert_eq!(s.get("decor").at(0).get("w").num(), 300.0);
        e.release(&mut s); assert!(e.typing.as_ref().is_some_and(|t| t.0 == "wname"));
        e.press(&mut s); e.release(&mut s); assert_eq!(s.get("myWidgets").at(0).get("items").at(0).get("w").num(), 300.0);
        // words: shown while typed, Esc puts them back, Enter keeps them as one step
        let words = |s: &J| s.get("decor").at(0).get("text").str().to_string();
        e.button(B::Num("text"), &mut s); e.key("Y", false, false, &mut s); assert_eq!(words(&s), "Y"); e.key("Escape", false, false, &mut s); assert_eq!(words(&s), "Hi");
        let steps = e.past.len(); e.button(B::Num("text"), &mut s); e.key("Y", false, false, &mut s); e.key("o", false, false, &mut s); e.key("Enter", false, false, &mut s);
        assert_eq!((words(&s).as_str(), e.past.len()), ("Yo", steps + 1));
        // the arrows: a held key is one step, and the last nudge is still saved at the next other key
        e.spots = vec![sp("decor", "d1", 100.0, 100.0, 300.0, 50.0)]; let steps = e.past.len();
        for _ in 0..3 { e.key("ArrowRight", false, false, &mut s); } assert_eq!((s.get("decor").at(0).get("x").num(), e.past.len(), e.unsaved()), (103.0, steps + 1, true));
        assert!(e.nudge_due(&s).is_none()); e.nudge.as_mut().unwrap().0 -= std::time::Duration::from_millis(400); assert!(e.nudge_due(&s).is_some() && !e.unsaved()); // (saved by itself soon after...)
        e.nudge.as_mut().unwrap().1 = Instant::now(); e.key("ArrowRight", false, false, &mut s); assert_eq!((e.past.len(), e.unsaved()), (steps + 1, true)); // (...and still the same step)
        let sent = e.key("Escape", false, false, &mut s).unwrap(); assert!(matches!(&sent[0], Action::Send(_, _, b) if *b == Editor::state(&s)));
        // a box opened and left as it was changes nothing; Delete and Ctrl+D leave alone what is on another page
        e.key = "cover".into(); e.spots = vec![sp("cover", "", 0.0, 0.0, 200.4, 200.0)]; let was = (Editor::state(&s), e.past.len());
        e.button(B::Num("w"), &mut s); e.key("Enter", false, false, &mut s); e.spots.clear(); e.key("Delete", false, false, &mut s); e.key = "dc:d1".into(); e.key("d", true, false, &mut s); e.key("Delete", false, false, &mut s);
        assert_eq!((Editor::state(&s), e.past.len()), was);
        // "Reset everything" takes the font too, and Undo brings it all back
        let was = Editor::state(&s); e.sure = Instant::now().checked_sub(std::time::Duration::from_secs(1)).map(|t| ((), t));
        e.button(B::ResetAll, &mut s); assert_eq!(Editor::state(&s), r#"{"styles":{},"decor":[],"fontAll":""}"#); e.undo(&mut s, false); assert_eq!(Editor::state(&s), was);
        // ...and the parts hidden from Home come back with it, are hidden again by its Undo, and no other step touches them
        s = s.set("hiddenSections", J::parse(r#"["clock"]"#)).set("hidden", J::parse(r#"["a"]"#)); let hid = |s: &J| s.get("hiddenSections").js(); e.sure = Instant::now().checked_sub(std::time::Duration::from_secs(1)).map(|t| ((), t));
        let sent = e.button(B::ResetAll, &mut s); assert!(matches!(&sent[0], Action::Send(_, _, b) if b.contains(r#""hiddenSections":[]"#))); assert_eq!((hid(&s).as_str(), s.get("hidden").js().as_str()), ("[]", r#"["a"]"#));
        let sent = e.undo(&mut s, false); assert!(matches!(&sent[0], Action::Send(_, _, b) if b.contains(r#""hiddenSections":["clock"]"#))); assert_eq!((hid(&s), Editor::state(&s)), (r#"["clock"]"#.into(), was));
        e.undo(&mut s, true); assert_eq!(hid(&s), "[]"); e.undo(&mut s, false); assert_eq!(hid(&s), r#"["clock"]"#);
        s = s.set("hiddenSections", J::Arr(vec![])); let sent = e.undo(&mut s, false); assert_eq!(hid(&s), "[]"); assert!(matches!(&sent[0], Action::Send(_, _, b) if !b.contains("hiddenSections"))); // (an older step: shown outside Edit look since, it stays shown)
    }
    #[test]
    fn a_part_is_seen_where_edit_look_put_it() {
        let st = Sty::of(&J::parse(r#"{"cover":{"zoom":200},"el:#a":{"x":10,"y":-5,"w":50}}"#), "cover", "#a");
        let v = st.vis(st.boxed(rect(100.0, 100.0, 100.0, 100.0)));
        assert_eq!((v.left, v.top, v.right, v.bottom), (85.0, 45.0, 185.0, 245.0)); // 50 wide, twice the size round its middle, then moved
    }
}
