// ---- perch2's taskbar, drawn with Direct2D. It replaced pages\bar.html (a web page, now in git history) and copies it detail
// for detail: every size, colour and rule below is that page's CSS, in CSS pixels, so read bar.html in git history for the why of
// each one. What it shows: the duskscape. logo (click: search), one icon per pinned or open app (click: show / minimise /
// step through its windows; hover: live previews; middle click: close; right click: its menu), the music pill, the
// "^" for the background programs and sound (tray.rs, npop.rs). The data comes from the hub (net.rs) and the window list from main.rs.
use crate::gfx::{self, hex, rect, rgba, Font, Line};
use crate::json::J;
use crate::{net, Msg};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tao::event::{ElementState, MouseButton, WindowEvent};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Window, WindowBuilder};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1DeviceContext, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_PRIMITIVE_BLEND_ADD, D2D1_PRIMITIVE_BLEND_SOURCE_OVER};

// "Hide it until needed": this bar comes up over other windows, so its window is really see-through and only its own parts show (other: another monitor's bar never hides)
pub fn see_through(s: &J) -> bool { s.get("extras").has_str("barhide") }

// One open window, as main.rs lists them.
#[derive(Clone, PartialEq)]
pub struct Win { pub h: isize, pub t: String, pub p: String, pub a: bool, pub m: bool }
struct Item { pin: Option<usize>, name: String, icon: String, wins: Vec<Win> }
impl Item {
    // the window a middle click or the menu acts on: the one in front, else the one used last, as a left click brings up (the list itself is in no useful order)
    fn top(&self) -> Option<&Win> {
        self.wins.iter().find(|w| w.a).or_else(|| { let t = crate::top_of(&self.wins.iter().map(|w| w.h).collect::<Vec<_>>()); self.wins.iter().find(|w| Some(w.h) == t) }).or(self.wins.first())
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Hit { Logo, Find, Item(usize), Gap, Prev, Toggle, Next, Tray, Clock, Music, Net }
type Pick = (String, Box<dyn Fn(&Bar)>); // a menu line and what it does
fn pick(label: &str, f: impl Fn(&Bar) + 'static) -> Pick { (label.to_string(), Box::new(f)) }

// Each icon's own name for its animations: its picture (a pin: its name, as "pin:3" is whoever stands third), and which one it is of several alike (two that shared a
// name would each pull the glide to their own place and it would never settle).
fn icon_keys(items: &[Item]) -> Vec<(String, usize)> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    items.iter().map(|i| { let k = if i.icon.is_empty() || i.icon.starts_with("pin:") { &i.name } else { &i.icon }; let n = seen.entry(k).or_insert(0); *n += 1; (k.clone(), *n) }).collect()
}

// What a program not pinned is known by: its file, else (none known) the one window
fn win_key(w: &Win) -> String { if w.p.is_empty() { format!("window{}", w.h) } else { w.p.to_lowercase() } }
// The order they were dragged into; one not in it (opened since) goes after, in the order it had
fn in_moved_order(order: &mut [String], moved: &[String]) { order.sort_by_key(|k| moved.iter().position(|m| m == k).unwrap_or(usize::MAX)); }

// The slot of a dragged icon whose near edge is `off` from the first slot's: it moves on once it covers half of the next one
fn slot_at(off: f32, step: f32) -> usize { (off / step).round().max(0.0) as usize }

// Pins and the other programs in one row: each of the others stands after as many pins as it did when something was last dragged (usize::MAX, or never dragged: after them all)
fn mixed<T>(pins: Vec<T>, others: Vec<(usize, T)>) -> Vec<T> {
    let (mut row, mut others, n) = (vec![], others.into_iter().peekable(), pins.len());
    for (i, p) in pins.into_iter().enumerate() { while others.peek().is_some_and(|o| o.0 <= i && o.0 < n) { row.extend(others.next().map(|o| o.1)); } row.push(p); }
    row.extend(others.map(|o| o.1)); row
}

// How long a hover highlight takes to come and go. The pages used .12s; the user wanted everything snappier (and with
// 26px buttons side by side a slow fade looked like the wrong one was lit), so all of perch2 uses this.
// 0 = at once: a fade's later frames were asked for while drawing and got lost, so hovers showed late or barely at all.
// (Hovers go through anim.rs now, whose frames tick draws, so none is lost: a time here would fade them properly.)
pub const FADE: f32 = 0.0;
const TEXT: D2D1_COLOR_F = rgba(0xf5, 0xf5, 0xf6, 1.0);
const DIM: D2D1_COLOR_F = rgba(0xa3, 0xa3, 0xab, 1.0);
const WIFI_OFF: &str = "M2.5 8.8a14 14 0 0 1 19 0M5.5 12.1a9.5 9.5 0 0 1 13 0M8.6 15.3a5 5 0 0 1 6.8 0M3.5 3.5l17 17";
const HOVER: D2D1_COLOR_F = rgba(255, 255, 255, 0x14 as f32 / 255.0);
// the pages' SVG icons (viewBox 24)
pub const PREV: &str = "M6 5h2v14H6zm3 7 9-7v14z";
pub const PLAY: &str = "M7 4v16l13-8z";
pub const PAUSE: &str = "M6 5h4v14H6zm8 0h4v14h-4z";
pub const NEXT: &str = "M16 5h2v14h-2zM6 5l9 7-9 7z";

pub struct Bar {
    pub window: Window, pub hwnd: isize, pub monitor: usize, pub title: String,
    proxy: EventLoopProxy<Msg>, size_px: (u32, u32), full: (f32, f32), at: (f32, f32), // its monitor's size, and where on it the bar is (screen pixels)
    rt: Option<(gfx::Surface, f32)>,
    // what the hub said
    s: J, pins: Vec<(String, String)>, wins: Vec<Win>, song: J, menu: Vec<(String, String)>,
    online: bool, // on a network (main.rs watch_network); if not, a small crossed-out Wi-Fi icon by the "^"
    picks: Vec<Box<dyn Fn(&Bar)>>, // what the lines of the menu that is up do (menu / pick)
    // pictures (CSS size is in each bitmap); None = could not load (an icon then shows its first letter)
    icons: HashMap<String, Option<ID2D1Bitmap>>, icon_bytes: HashMap<String, Vec<u8>>, asked: std::collections::HashSet<String>,
    cover_v: String, cover_raw: Vec<u8>, cover_pill: Option<ID2D1Bitmap>, glows: HashMap<(u32, u32), ID2D1Bitmap>,
    next_cover: Option<(String, Vec<u8>, Vec<((u32, u32), gfx::Px)>)>, glow_px: Vec<((u32, u32), gfx::Px)>, // (with its glows already blurred, which took a few frames at the switch)
    // the new song's cover, fetched before the main screen shows it: swapped in the moment it does, so the bar never trails a step behind
    told: Option<(String, Instant)>, // the cover the main screen last said it shows (live_art), and when: newer than what the hub knows for a moment
    grain: Option<ID2D1Bitmap>,
    fonts: Option<(Font, Font, Font, Font, Font, Font)>, // logo, song title, artist, letter, small letter, the clock of a Medium or Small glass bar at the side
    // the mouse
    mouse: Option<(f32, f32)>, wheel_left: f32, hover: Option<Hit>, down: Option<(MouseButton, Option<Hit>, String)>, preview_at: Option<(Instant, i32, Vec<isize>)>,
    under: std::cell::RefCell<crate::nwall::Under>, // the background above carried on behind the bar (nwall.rs)
    ascii: std::cell::RefCell<crate::nascii::Ascii>, ascii_at: std::cell::Cell<u64>, rain: std::cell::RefCell<crate::nrain::Rain>, rain_at: std::cell::Cell<u64>, bare: std::cell::Cell<bool>, // (bare: see_through, with no background of its own as last drawn: what is behind it shows) the rain on the bar, and which moment of its screen it shows (0: none here)
    fade: crate::anim::Fade, // a new song's glow, another look: the frame before crossfades into the new one (anim.rs)
    known: std::collections::HashSet<(String, usize)>, // the icons drawn last time: one not among them has just arrived and grows in
    drag: Option<(usize, f32, Option<usize>)>, // an icon held down: which one, where the press was, the slot it is over once it really moves
    pub force_drag: Option<(usize, f32)>, // (a snapshot's)
    held: (f32, f32), // ...where on the icon it was taken, and where the mouse is now, both along the bar
    moved: Vec<(String, usize)>, // the programs not pinned, in the order you dragged them (win_key) and how many pins stand before each; one is forgotten when its last window goes
    logo_cache: Option<((u64, u32), Option<gfx::Line>)>, logo_font: (String, i32, f32), icon_scale_made: f32, glass_made: (bool, bool), // the logo font in use; the icon size the icon pictures were made at
    next_pins: Instant, next_look: Instant, next_song: Instant,
    pub searching: bool, // the search is open on this monitor (main.rs): Settings > Background > Taskbar "While search is open"
    pub maxed: bool, // a maximised window is in front on this monitor (main.rs): Settings > Background > Taskbar "Solid when a window is maximised"
    pub tint: Option<D2D1_COLOR_F>, // Extras > "Taskbar matches the window above": that window's colour (main.rs), else None
    pin_launch: std::sync::Mutex<Option<(usize, Instant)>>, // the last pinned app started from here: a second start within 6s is ignored
    clock_seen: (String, bool), // the time and the notifications dot as last drawn (tick draws again when either changes)
    pub force_mouse: Option<(f32, f32)>, pub force: Vec<(String, J)>, // the snapshot check's "--set KEY VALUE": settings as if they were saved so
}

// the cover to go by instead of the hub's `art`: the one the main screen told less than 2s ago, if the hub is still behind ("" is a song with no cover: the hub's word)
fn newer_art<'a>(told: &'a Option<(String, Instant)>, art: &str) -> Option<&'a str> { told.as_ref().filter(|(v, at)| !art.is_empty() && v != art && at.elapsed() < Duration::from_secs(2)).map(|t| t.0.as_str()) }
#[test]
fn an_old_answer_does_not_bring_the_old_cover_back() {
    let told = Some(("8".to_string(), Instant::now()));
    assert_eq!(newer_art(&told, "7"), Some("8")); assert_eq!(newer_art(&told, "8"), None); assert_eq!(newer_art(&told, ""), None); assert_eq!(newer_art(&None, "7"), None);
    if let Some(old) = Instant::now().checked_sub(Duration::from_secs(3)) { assert_eq!(newer_art(&Some(("8".into(), old)), "9"), None); }
}

impl Bar {
    // the monitor's size changed: take the new size and make a new surface (a bar kept its old size and picture otherwise)
    pub fn set_rect(&mut self, r: crate::Rect, f: crate::Rect) {
        self.size_px = ((r.r - r.l) as u32, (r.b - r.t) as u32); self.full = ((f.r - f.l) as f32, (f.b - f.t) as f32); self.at = ((r.l - f.l) as f32, (r.t - f.t) as f32);
        self.hover = None; self.mouse = None; self.drag = None; self.preview_at = None;
        self.rt = None; self.window.request_redraw();
    }
    // show: false = never put on screen (the snapshot check)
    pub fn make(target: &EventLoopWindowTarget<Msg>, monitor: usize, r: crate::Rect, f: crate::Rect, proxy: EventLoopProxy<Msg>, show: bool) -> Bar {
        let title = format!("duskscape. bar {monitor}");
        let (window, hwnd) = native_window(target, &title, r, crate::Kind::Bar, show);
        let now = Instant::now();
        let bar = Bar {
            window, hwnd, monitor, title, proxy, size_px: ((r.r - r.l) as u32, (r.b - r.t) as u32), full: ((f.r - f.l) as f32, (f.b - f.t) as f32), at: ((r.l - f.l) as f32, (r.t - f.t) as f32), rt: None,
            s: J::Null, pins: vec![], wins: vec![], song: J::Null, menu: vec![], picks: vec![], online: true,
            icons: HashMap::new(), icon_bytes: HashMap::new(), asked: Default::default(), cover_v: String::new(), cover_raw: vec![], cover_pill: None, glows: HashMap::new(), next_cover: None, glow_px: vec![], told: None,
            grain: None, fonts: None,
            mouse: None, wheel_left: 0.0, hover: None, down: None, preview_at: None, under: Default::default(), ascii: Default::default(), ascii_at: Default::default(), rain: Default::default(), rain_at: Default::default(), bare: Default::default(), fade: Default::default(), known: Default::default(), drag: None, force_drag: None, held: (0.0, 0.0), moved: vec![], logo_cache: None, logo_font: (String::new(), 0, 17.0), icon_scale_made: 1.0, glass_made: (false, false),
            next_pins: now + Duration::from_secs(30), next_look: now + Duration::from_secs(30), next_song: now + Duration::from_secs(10), tint: None, searching: false, maxed: false, clock_seen: Default::default(), force_mouse: None, force: vec![], pin_launch: Default::default(),
        };
        bar.load_look(); bar.load_song(); bar.ask("pins", "/taskpins".into()); bar.ask("menus", "/menus".into());
        bar
    }
    fn ask(&self, what: &str, path: String) { net::ask(&self.proxy, self.monitor, what, path, false, 0); }
    fn post(&self, what: &str, path: String) { net::ask(&self.proxy, self.monitor, what, path, true, 0); }
    // start a pinned app that is not running; a double click must not start it twice
    fn start_pin(&self, p: usize) {
        let mut l = self.pin_launch.lock().unwrap();
        if l.is_some_and(|(q, t)| q == p && t.elapsed() < Duration::from_secs(6)) { return; } // (a game takes a while to show its window)
        *l = Some((p, Instant::now()));
        self.post("pinned-start", format!("/taskpin/{p}"));
    }
    pub fn load_look(&self) { self.ask("settings", "/settings".into()); }   // paint() in bar.html
    pub fn load_song(&self) { self.ask("media", "/media".into()); }        // loadSong() in bar.html
    pub fn set_online(&mut self, on: bool) { if on != self.online { self.online = on; self.window.request_redraw(); } }
    pub fn set_windows(&mut self, list: Vec<Win>) {
        if list == self.wins { return; }
        let same = list.iter().map(|w| (w.h, &w.p)).eq(self.wins.iter().map(|w| (w.h, &w.p))); // (only a title changed: keep the press, hover and preview timer)
        let held = self.drag.take();
        let of = |i: &Item| i.pin.map_or_else(|| win_key(&i.wins[0]), |p| format!("pin:{p}"));
        let dragged = held.filter(|_| !same).and_then(|d| self.items().get(d.0).map(of));
        self.wins = list;
        if same { self.drag = held; } else {
            // (a program opened or closed during a drag: it goes on, unless the dragged one is gone)
            if !self.moved.is_empty() { self.moved = self.places(&self.items()); } // (closed ones forgotten, new ones added at the end, where they stay)
            self.drag = held.and_then(|d| { let items = self.items(); let i = items.iter().position(|i| Some(of(i)) == dragged)?; Some((i, d.1, d.2.map(|t| t.min(items.len() - 1)))) });
            self.list_moved();
        }
        self.window.request_redraw();
    }
    // the icons moved (Hit::Item(i) is a position: the old one may be another app now): the hover is looked at again, but a
    // preview comes back only if one was on its way or up (it popped up unasked after a pinned app opened under the mouse)
    fn list_moved(&mut self) {
        let armed = self.preview_at.is_some() || crate::nprev::UP.load(std::sync::atomic::Ordering::Relaxed);
        self.hover = None; self.preview_at = None; self.update_hover();
        if !armed { self.preview_at = None; }
    }
    fn redraw(&self) { self.window.request_redraw(); }

    // ---- answers from the hub ----
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) {
        let text = || String::from_utf8_lossy(&body).to_string();
        match what {
            "settings" => {
                let mut s = J::parse(&text());
                if s == J::Null { return; }
                for (k, v) in &self.force { s = s.set(k, v.clone()); }
                // (an answer from just before the switch still names the old cover: taken, it put that back and faded twice, the bar a second behind the screen)
                if let Some(v) = newer_art(&self.told, s.get("liveView").get("art").str()) { let lv = s.get("liveView").clone().set("art", J::s(v)); s = s.set("liveView", lv); }
                // pins added, taken away or moved somewhere else (Settings > Taskbar): read the list again
                if self.s != J::Null && ["barPins", "barHidden", "barOrder"].iter().any(|k| s.get(k) != self.s.get(k)) { self.ask("pins", "/taskpins".into()); }
                if (s.get("coverDetail") != self.s.get("coverDetail") || s.get("coverBright") != self.s.get("coverBright")) || s.get("beta").has_str("nowplaying") != self.beta("nowplaying") { self.glows.clear(); self.glow_px.clear(); self.next_cover = None; }
                let other = self.other(); // (another monitor's bar shows nothing of Home's page: a page change is no new look there)
                let look = |s: &J| (if other { s.clone().set("liveView", s.get("liveView").get("art").clone()) } else { s.clone() }).set("coverDetail", J::Null).set("coverBright", J::Null).set("wallAsciiSize", J::Null).set("wallAsciiVivid", J::Null).set("wallVivid", J::Null).set("homeLight", J::Null); // (the Background sliders: no fade, or each step faded from the last, a trail of after-images)
                if self.s != J::Null && look(&s) != look(&self.s) { self.fade.ask(0.3); } // (another look, page or pin: it crossfades in)
                self.s = s;
                let sc = self.icon_scale();
                if sc != self.icon_scale_made { self.icon_scale_made = sc; self.icons.clear(); } // icon size changed in Edit look: remake the pictures from the kept bytes
                self.follow_art();
                self.redraw();
            }
            "pins" => {
                let j = J::parse(&text());
                if j == J::Null { return; } // (no answer: the pins stay as they are)
                let pins: Vec<(String, String)> = j.arr().iter().map(|p| {
                    let (name, exe) = (p.get("name").str().to_string(), p.get("exe").str().to_string());
                    let exe = if exe.is_empty() && name.to_lowercase().contains("explorer") { "explorer.exe".into() } else { exe }; // File Explorer's shortcut names no program
                    (name, exe)
                }).collect();
                if pins != self.pins { self.icons.retain(|k, _| !k.starts_with("pin:")); self.icon_bytes.retain(|k, _| !k.starts_with("pin:")); self.asked.retain(|k| !k.starts_with("pin:")); for i in (0..self.pins.len()).rev().filter(|i| !pins.contains(&self.pins[*i])) { for m in &mut self.moved { if m.1 != usize::MAX && m.1 > i { m.1 -= 1; } } } self.pins = pins; self.drag = None; self.list_moved(); self.redraw(); }
            }
            "menus" => { self.menu = J::parse(&text()).get("taskbar").arr().iter().map(|m| (m.get("name").str().to_string(), m.get("do").str().to_string())).collect(); }
            "media" => {
                let j = J::parse(&text());
                if j == J::Null { return; }
                let j = j.set("pos", J::Null); // (how far the song is: not shown here, and it had the whole bar drawn again at every look)
                let art = j.get("art").num().to_string();
                if j.get("art").truthy() && art != self.cover_v && self.next_cover.as_ref().is_none_or(|n| n.0 != art) { self.ask(&format!("art:{art}"), format!("/art?v={art}")); }
                if j.get("title") != self.song.get("title") { self.fade.ask(0.5); } // (another song: its name and cover crossfade)
                if j != self.song { self.song = j; self.redraw(); }
            }
            w if w.starts_with("art:") => {
                if gfx::size_of(&body).is_none() { return; } // (no picture came, or half of one: asked again at the next song check, not kept as "have it")
                let v = w[4..].to_string();
                if v == self.cover_v { return; } // (the main screen handed it over meanwhile: showing it again started the fade over)
                if v == self.want_art_v() { self.show_cover(v, body, vec![]); }
                else if v == self.song.get("art").num().to_string() {
                    let glows = gfx::decode_small(&body).map(|p| self.glow_looks().into_iter().map(|l| (l, gfx::album_glow(&p, self.beta("nowplaying"), gfx::detail_sigma(self.s.get("coverDetail")), self.s.get("coverBright").num()))).collect()).unwrap_or_default();
                    self.next_cover = Some((v, body, glows));
                } // (the main screen hasn't switched yet: kept ready for when it does)
            }
            w if w.starts_with("icon:") => { if w[5..].starts_with("pin:") && !self.asked.contains(&w[5..]) { return; } /* (a pin's icon made for a place that has changed since) */
                if body.is_empty() { if self.icons.insert(w[5..].to_string(), None).is_none() { self.redraw(); } return; } // (the hub has none, as for an installer's .tmp: its first letter shows; asked again within 30s)
                self.icon_bytes.insert(w[5..].to_string(), body); self.icons.remove(&w[5..]); self.redraw(); }
            "pinned" => self.ask("pins", "/taskpins".into()),
            _ => {}
        }
    }
    // which art version the screen above shows now (and the song's, for the pill)
    fn show_cover(&mut self, v: String, body: Vec<u8>, glows: Vec<((u32, u32), gfx::Px)>) { self.fade.ask(0.5); self.cover_raw = body; self.cover_pill = None; self.glows.clear(); self.glow_px = glows; self.cover_v = v; self.redraw(); }
    // the screen above shows another cover: swap in the one kept ready, or ask for it
    fn follow_art(&mut self) {
        let art = self.scene_art();
        if art.is_empty() || art == self.cover_v || !self.ambient() { return; }
        match self.next_cover.take() { Some((v, b, g)) if v == art => self.show_cover(v, b, g), _ => self.ask(&format!("art:{art}"), format!("/art?v={art}")) }
    }
    // the main screen's cover changed (told directly, not through the hub): the same frame as its own crossfade
    // Home went to another page: known here at once, or a bar sliding up for it still wore the last page's cover and then faded
    pub fn live_page(&mut self, page: &str) {
        if let (J::Obj(_), true) = (self.s.get("liveView"), self.s.get("liveView").get("page").str() != page) { let lv = self.s.get("liveView").clone().set("page", J::s(page)); self.s = self.s.clone().set("liveView", lv); if !self.other() { self.fade.ask(0.3); self.redraw(); } }
    }
    pub fn live_art(&mut self, v: &str, body: &[u8], glow: &Option<(u32, u32, Vec<u8>)>) {
        self.told = Some((v.to_string(), Instant::now()));
        if self.s == J::Null || v == self.cover_v { return; }
        if let (Some((w, h, px)), false) = (glow, body.is_empty()) { self.next_cover = Some((v.to_string(), body.to_vec(), self.glow_looks().into_iter().map(|l| (l, gfx::Px { w: *w, h: *h, px: px.clone() })).collect())); } // (the same pixels the main screen just drew: nothing to fetch or blur)
        if self.s.get("liveView").get("art").str() != v {
            let lv = match self.s.get("liveView") { J::Obj(_) => self.s.get("liveView").clone(), _ => J::Obj(vec![]) }.set("art", J::s(v));
            self.s = self.s.clone().set("liveView", lv); // (the hub's copy, arriving a moment later, then matches: no second fade)
        }
        self.follow_art(); self.redraw();
    }
    fn want_art_v(&self) -> String { let a = self.scene_art(); if !a.is_empty() { a } else { self.song.get("art").num().to_string() } }
    pub fn has(&self, id: &str) -> bool { self.s.get("extras").has_str(id) }
    // Settings > Taskbar: is this part or habit switched off ("barOff"; the ids are BAR_OFF in nsettings.rs)
    fn off(&self, id: &str) -> bool { self.s.get("barOff").has_str(id) }
    fn clear(&self) -> bool { self.s.get("extras").has_str("clearbar") }
    fn ambient(&self) -> bool { self.s != crate::json::J::Null } // (the album background: every look has it once the settings have come; until then the plain bar)
    fn beta(&self, id: &str) -> bool { self.s.get("beta").has_str(id) }
    fn live(&self) -> &J { if crate::main_monitor(&self.s) == self.monitor { self.s.get("liveView") } else { &crate::json::J::Null } }
    // the album cover behind everything: the same on every monitor, as the backdrops show it too (nbg.rs)
    // (if the main screen has not said which cover yet, the bar's own song check stands in, so it never goes without its glow)
    fn scene_art(&self) -> String {
        if !self.ambient() { return self.live().get("art").str().to_string(); }
        let a = self.s.get("liveView").get("art").str();
        if a.is_empty() && self.song.get("art").truthy() { self.song.get("art").num().to_string() } else { a.to_string() }
    }
    fn accent(&self) -> D2D1_COLOR_F { gfx::accent(&self.s) }

    // Pinned apps first (each collects its own open windows), then one icon per other open program, until you drag them otherwise.
    fn items(&self) -> Vec<Item> {
        let mut taken = std::collections::HashSet::new();
        let items: Vec<Item> = self.pins.iter().enumerate().map(|(i, (name, exe))| {
            let mine: Vec<Win> = self.wins.iter().filter(|w| !w.p.is_empty() && !taken.contains(&w.h) && pin_has(exe, &w.p)).cloned().collect();
            for w in &mine { taken.insert(w.h); }
            Item { pin: Some(i), name: name.clone(), icon: format!("pin:{i}"), wins: mine }
        }).collect();
        let mut order: Vec<String> = vec![];
        let mut others: HashMap<String, Item> = HashMap::new();
        for w in self.wins.iter().filter(|w| !taken.contains(&w.h)) {
            let key = win_key(w);
            let it = others.entry(key.clone()).or_insert_with(|| { order.push(key.clone()); Item { pin: None, name: w.t.clone(), icon: if w.p.is_empty() { String::new() } else { format!("exe:{}", w.p) }, wins: vec![] } });
            it.wins.push(w.clone());
        }
        in_moved_order(&mut order, &self.moved.iter().map(|m| m.0.clone()).collect::<Vec<_>>());
        let others = order.into_iter().filter_map(|k| { let before = self.moved.iter().find(|m| m.0 == k).map_or(usize::MAX, |m| m.1); others.remove(&k).map(|it| (before, it)) }).collect();
        let mut items = mixed(items, others);
        // being dragged: shown in the slot it is over, the others shift aside
        if let Some((from, _, Some(to))) = self.drag { if from < items.len() && to < items.len() { let it = items.remove(from); items.insert(to, it); } }
        items
    }
    // the programs not pinned, as they stand in this row, and how many pins are before each (after all of them: MAX, so a new pin does not end up behind it)
    fn places(&self, row: &[Item]) -> Vec<(String, usize)> {
        let mut pins = 0;
        row.iter().filter_map(|i| if i.pin.is_some() { pins += 1; None } else { Some((win_key(&i.wins[0]), if pins == self.pins.len() { usize::MAX } else { pins })) }).collect()
    }
    // Let go of an icon in slot `to`: any of them can go anywhere. The pins' own order is kept for good; where the others stand only until they close (self.drag is taken by now)
    fn drop_icon(&mut self, from: usize, to: usize) {
        let mut row = self.items(); if from >= row.len() || to >= row.len() { return; }
        let it = row.remove(from); let pin = it.pin; row.insert(to, it);
        self.moved = self.places(&row);
        if let Some(p) = pin { let now = row[..to].iter().filter(|i| i.pin.is_some()).count(); self.drop_pin(p, now); }
    }
    // A dragged pin is now the `to`th of the pins: reorder here at once (keeping each pin's icon, which is filed under its
    // place in the list), and tell the hub, which remembers the order.
    fn drop_pin(&mut self, from: usize, to: usize) {
        let n = self.pins.len();
        if from >= n || to >= n || from == to { return; }
        let mut old: Vec<usize> = (0..n).collect(); // old[new place] = old place
        let x = old.remove(from); old.insert(to, x);
        let p = self.pins.remove(from); self.pins.insert(to, p);
        let key = |i: usize| format!("pin:{i}");
        let (mut icons, mut bytes, mut asked) = (HashMap::new(), HashMap::new(), std::collections::HashSet::new());
        for (new, &o) in old.iter().enumerate() {
            if let Some(v) = self.icons.remove(&key(o)) { icons.insert(key(new), v); }
            if let Some(v) = self.icon_bytes.remove(&key(o)) { bytes.insert(key(new), v); }
            if self.asked.remove(&key(o)) { asked.insert(key(new)); }
        }
        self.icons.extend(icons); self.icon_bytes.extend(bytes); self.asked.extend(asked);
        self.post("pinned", format!("/barpin/move?from={from}&to={to}"));
    }

    // ---- layout (CSS pixels) ----
    // screen pixels to one of the bar's own: a Large bar is the Medium one drawn bigger
    fn k(&self) -> f32 { self.window.scale_factor() as f32 * crate::bar_zoom() }
    fn css(&self) -> (f32, f32, f32) { let k = self.k(); (self.size_px.0 as f32 / k, self.size_px.1 as f32 / k, k) }
    fn layout(&mut self, items: &[Item]) -> Option<Lay> {
        let (w, h, _) = self.css();
        self.ensure_fonts();
        if self.fonts.is_none() { return None; }   // (no font loadable: skip this frame)
        if self.glassy() { return Some(self.layout_glass(items, w, h)); }
        if crate::edge() > 1 { return Some(self.layout_side(items, w, h)); }
        let short = h <= 40.0; // @media (max-height: 40px)
        let bh = (h - 6.0).min(40.0);
        let mid = if crate::edge() == 1 { 0.0 } else { 1.0 } + (h - 1.0) / 2.0; // flex centring inside the 1px border (on the side facing the screen)
        let fonts = self.fonts.as_ref().unwrap();   // (layout() checked it above)
        // the logo: a button at left 12px, border 1, padding 0 10 0 2, "duskscape." 17px with -0.01em letter spacing
        let logo_size = self.logo_font.2;
        // (Extras > Hide the duskscape. name: none, and nothing to click there)
        // (its own: coloured in part; kept per font and size: every mouse move comes through here)
        let key = (fonts.0.id, logo_size.to_bits());
        let logo_line = if self.s.get("extras").has_str("nobrand") { None } else if let Some((_, l)) = self.logo_cache.as_ref().filter(|c| c.0 == key) { l.clone() } else {
            let l = gfx::line_own(&fonts.0, "duskscape.", 1000.0, logo_size, -0.01 * logo_size); self.logo_cache = Some((key, l.clone())); l };
        let logo_w = logo_line.as_ref().map(|l| l.width).unwrap_or(0.0);
        let logo = if logo_line.is_none() { rect(12.0, mid - bh / 2.0, 0.0, 0.0) } else { rect(12.0, mid - bh / 2.0, 2.0 + 2.0 + logo_w + 10.0, bh) };
        // the right end: the clock (time, and the date under it on a tall bar; click: calendar and notifications, nnotify.rs),
        // "^" before it (sound and the background programs: npop.rs, tray.rs), the music pill before that
        let now = crate::nhome::local_time();
        let time = gfx::line(&fonts.1, &crate::nhome::clock_text(&now, self.s.get("clock24").truthy()), 200.0, 13.8, 0.0);
        let date = if short || self.off("date") { None } else { gfx::line(&fonts.2, &crate::nnotify::short_date(&now), 200.0, 12.65, 0.0) };
        let cw = time.as_ref().map_or(0.0, |l| l.width).max(date.as_ref().map_or(0.0, |l| l.width)) + 16.0;
        // (a part switched off in Settings > Taskbar takes no room: the ones before it move up to the right)
        let (clock, time, date) = if self.off("clock") { (rect(w - 8.0 + 2.0, mid, 0.0, 0.0), None, None) } else { (rect(w - 8.0 - cw, mid - bh.min(34.0) / 2.0, cw, bh.min(34.0)), time, date) };
        let tray = if self.off("tray") { rect(clock.left - 2.0, mid, 0.0, 0.0) } else { rect(clock.left - 2.0 - 26.0, mid - 13.0, 26.0, 26.0) };
        let net = (!self.online && !self.off("wifi")).then(|| rect(tray.left - 4.0 - 24.0, mid - 12.0, 24.0, 24.0)); // no network: a crossed-out Wi-Fi icon before the "^"
        let right = net.map_or(tray.left, |n| n.left);
        let n = items.len() as f32;
        let start = if logo_line.is_some() { logo.right + 8.0 } else { 12.0 };
        let (find, start) = if self.has("barfind") { (rect(start - 4.0, mid - 13.0, 26.0, 26.0), start + 30.0) } else { (rect(start, mid, 0.0, 0.0), start) };
        let mut music = None;
        let title = self.song.get("title").str().to_string();
        if !title.is_empty() && self.live().get("song").num() == 0.0 && !self.off("music") {   // duskscape's screen above already shows the song (Home or its music bar)
            let artist = self.song.get("artist").str().to_string();
            let show_artist = !artist.is_empty() && !short;
            let art = if self.song.get("art").truthy() { if short { 20.0 } else { 22.0 } } else { 0.0 };
            let fixed = if art > 0.0 { art + 6.0 + 2.0 } else { 0.0 } + 4.0 + 2.0 + 26.0 * 3.0 + 4.0;
            let natural = gfx::width(&fonts.1, &title, 0.0).max(if show_artist { gfx::width(&fonts.2, &artist, 0.0) } else { 0.0 });
            let tw = natural.min(150.0).min(260.0 - fixed).max(0.0);
            // (many icons on a narrow screen: the song's words give way, before the last icons are cut off)
            let left = right - 6.0 - fixed - start - (n * 34.0 - 4.0);
            let tw = if left >= tw { tw } else if left >= 20.0 { left } else { 0.0 };
            let total = fixed + tw;
            let mut x = right - 6.0 - total;
            let area = rect(x, mid - bh / 2.0, total, bh);
            let art_r = if art > 0.0 { let r = rect(x, mid - art / 2.0, art, art); x += art + 6.0 + 2.0; Some(r) } else { None };
            let th = 13.8 + if show_artist { 12.65 } else { 0.0 };
            let (tx, ty) = (x, mid - th / 2.0);
            x += tw + 4.0 + 2.0;
            let b = [rect(x, mid - 13.0, 26.0, 26.0), rect(x + 28.0, mid - 13.0, 26.0, 26.0), rect(x + 56.0, mid - 13.0, 26.0, 26.0)];
            let t1 = if tw > 0.0 { gfx::line(&fonts.1, &title, tw, 13.8, 0.0) } else { None };
            let t2 = if show_artist && tw > 0.0 { gfx::line(&fonts.2, &artist, tw, 12.65, 0.0) } else { None };
            music = Some(MusicLay { area, art: art_r, tx, ty, title: t1, artist: t2, btns: b, playing: self.song.get("playing").truthy() });
        }
        // the icons, centred, in what the wider end (the duskscape. name; or the clock, "^", Wi-Fi, music pill) leaves on both sides
        // (Settings > Taskbar > Icons: Left: they start after the duskscape. name instead, and have all the room up to the right end)
        let rw = w - music.as_ref().map_or(right, |m| m.area.left);
        let mid_room = w - 2.0 * (rw + 12.0).max(start); let centred = !self.off("centre") && n * 34.0 - 4.0 <= mid_room; // (not even the smallest cells fit in the middle: from the left, or the last ones were cut off)
        let room = if centred { mid_room } else { w - rw - start }.max(0.0);
        let iw = if n > 0.0 { ((room + 4.0) / n - 4.0).clamp(30.0, if short { 36.0 } else { 42.0 }) } else { 42.0 }; // too many icons: the cells shrink to 30 before the row clips
        let total = if n > 0.0 { n * iw + (n - 1.0) * 4.0 } else { 0.0 };
        let ww = total.min(room);
        let left = if centred { 12.0 + (w - 24.0 - ww) / 2.0 } else { start };
        let cells = (0..items.len()).map(|i| rect(left + i as f32 * (iw + 4.0), mid - bh / 2.0, iw, bh)).collect();
        Some(Lay { w, h, tall: false, short, bh, logo, find, logo_line, logo_size, cells, wins: rect(left, 0.0, ww, h), net, tray, clock, time, date, music, glass: None })
    }
    fn white_icons(&self) -> bool { self.glassy() && !self.beta("glasscolor") }
    fn glassy(&self) -> bool { self.s.get("barLook").str() == "glass" }
    // Taskbar look > Glass: one floating bar with round ends; on it, each in a box of its own, the start button and the song (its buttons show under the mouse) at one end,
    // Wi-Fi, "^" and the clock at the other, the icons between them. The same at the side of the screen, from top to bottom (the song: its buttons only)
    fn layout_glass(&self, items: &[Item], w: f32, h: f32) -> Lay {
        let len = if crate::edge() > 1 { h } else { w }; let whole = self.lay_glass(items, w, h, len, 0.0);
        if !self.beta("glassfit") { return whole.0; }
        let need = whole.1.min(len); self.lay_glass(items, w, h, need, (len - need) / 2.0).0 // ("Only as wide as its apps": the same bar, in the middle, as long as what is on it)
    }
    // ...on `len` of the bar's length, `off` from its start; and how long it would be with no room to spare
    fn lay_glass(&self, items: &[Item], w: f32, h: f32, len: f32, off: f32) -> (Lay, f32) {
        let fonts = self.fonts.as_ref().unwrap(); // (layout() checked it)
        let tall = crate::edge() > 1;
        let thick = if tall { w } else { h };
        let (short, mid) = (thick <= 40.0, thick / 2.0);
        let r = |a: f32, l: f32, t: f32| if tall { rect(mid - t / 2.0, off + a, t, l) } else { rect(off + a, mid - t / 2.0, l, t) }; // from a, l long, t thick
        let deep = thick - if short { 4.0 } else { 8.0 }; let (b, inset) = if short { (deep - 6.0, 3.0) } else { (deep - 8.0, 4.0) }; // the bar, and a box on it
        let pill = r(10.0, len - 20.0, deep);
        let logo = r(10.0 + inset, b, b);
        let mut start = 10.0 + inset + b + 6.0;
        let find = if self.has("barfind") { let f = r(start, b, b); start += b + 6.0; f } else { r(start, 0.0, 0.0) };
        // the far end, from its last part back
        let text = crate::nhome::clock_text(&crate::nhome::local_time(), self.s.get("clock24").truthy());
        let (t, half) = if tall { text.split_once(' ').unwrap_or((&text, "")) } else { (&text[..], "") };
        let (time, date) = if self.off("clock") { (None, None) } else {
            (gfx::line(if tall && short { &fonts.5 } else if tall { &fonts.4 } else { &fonts.3 }, t, 200.0, 13.8, 0.0), if tall { (!half.is_empty()).then(|| half.to_string()) } else { (!short && !self.off("date")).then(|| crate::nnotify::short_date(&crate::nhome::local_time())) }.and_then(|d| gfx::line(&fonts.2, &d, 200.0, 12.65, 0.0))) };
        let end = len - 10.0 - inset; let lone = (b - 26.0) / 2.0; // (the arrow alone: a round box)
        let mut p = end - if time.is_some() { if tall { 6.0 } else { 4.0 } } else { lone };
        let clock = if time.is_none() { r(end, 0.0, 0.0) } else {
            let l = if tall { 13.8 + if date.is_some() { 12.65 } else { 0.0 } } else { time.as_ref().map_or(0.0, |l| l.width).max(date.as_ref().map_or(0.0, |l| l.width)) + 16.0 }; p -= l; r(p, l, b) };
        let tray = if self.off("tray") { r(p, 0.0, 0.0) } else { if time.is_some() { p -= 2.0; } p -= 26.0; r(p, 26.0, 26.0) };
        let net = (!self.online && !self.off("wifi")).then(|| { p -= 28.0; r(p, 24.0, 24.0) });
        let boxed = time.is_some() || !self.off("tray") || net.is_some();
        let from = if boxed { p - if self.off("tray") && net.is_none() { 6.0 } else { lone.max(if time.is_some() { 4.0 } else { 0.0 }) } } else { end + 6.0 };
        let right = boxed.then(|| r(from, end - from, b));
        // the song: always here (the picture this look was made from has it so), also while Home shows it
        let title = self.song.get("title").str(); let n = items.len() as f32;
        let mut music = None;
        if !title.is_empty() && !self.off("music") {
            let playing = self.song.get("playing").truthy();
            let btns = |a: f32| [0.0, 28.0, 56.0].map(|d| r(a + d, 26.0, 26.0));
            let area = if tall { let area = r(start, 82.0 + 8.0, b); music = Some(MusicLay { area, art: None, tx: 0.0, ty: 0.0, title: None, artist: None, btns: btns(start + 4.0), playing }); area } else {
                let art = if self.song.get("art").truthy() { b - 4.0 } else { 0.0 };
                let lead = if art > 0.0 { 2.0 + art + 8.0 } else { 12.0 };
                let tw = gfx::width(&fonts.3, title, 0.0).min(from - 20.0 - start - lead - 12.0 - n * 34.0).clamp(82.0, 140.0); // (room for the three buttons at least: they take the name's place)
                let area = r(start, lead + tw + 12.0, b);
                music = Some(MusicLay { area, art: (art > 0.0).then(|| r(start + 2.0, art, art)), tx: off + start + lead, ty: mid - 6.9, title: gfx::line(&fonts.3, title, tw, 13.8, 0.0), artist: None, btns: btns(start + lead + (tw - 82.0) / 2.0), playing });
                area
            };
            start = if tall { area.bottom } else { area.right } - off + 6.0;
        }
        // the icons: in the middle of the screen where both ends leave room for that, else after the song
        let (start, stop) = (start + 4.0, from - 10.0);
        let mid_room = len - 2.0 * start.max(len - stop); let centred = off == 0.0 && !self.off("centre") && n * 34.0 - 4.0 <= mid_room;
        let room = if centred { mid_room } else { stop - start }.max(0.0);
        let iw = if n > 0.0 { ((room + 4.0) / n - 4.0).clamp(30.0, if short { 34.0 } else { 40.0 }) } else { 40.0 };
        let ww = (n * (iw + 4.0) - 4.0).clamp(0.0, room);
        let first = if centred { (len - ww) / 2.0 } else { start }; let need = start + (n * (iw + 4.0) - 4.0).max(0.0) + len - stop;
        let cells = (0..items.len()).map(|i| r(first + i as f32 * (iw + 4.0), iw, b)).collect();
        (Lay { w, h, tall, short, bh: b, logo, find, logo_line: None, logo_size: 17.0, cells, wins: r(first, ww, thick), net, tray, clock, time, date, music, glass: Some((pill, right)) }, need)
    }
    // at the left or right of the screen: icons only, one under the other; at the lower end the music buttons, the arrow and a small time (AM / PM under it), no duskscape. name
    fn layout_side(&self, items: &[Item], w: f32, h: f32) -> Lay {
        let fonts = self.fonts.as_ref().unwrap(); // (layout() checked it)
        let short = w <= 40.0; // (as along the bottom)
        let (mid, bh) = (if crate::edge() == 3 { 1.0 } else { 0.0 } + (w - 1.0) / 2.0, (w - 6.0).min(40.0));
        let b = |y: f32, s: f32| rect(mid - s / 2.0, y, s, s);
        let text = crate::nhome::clock_text(&crate::nhome::local_time(), self.s.get("clock24").truthy());
        let (t, half) = text.split_once(' ').unwrap_or((&text, ""));
        let (time, date) = if self.off("clock") { (None, None) } else { (gfx::line(if short { &fonts.2 } else { &fonts.1 }, t, 200.0, 13.8, 0.0), if half.is_empty() { None } else { gfx::line(&fonts.2, half, 200.0, 12.65, 0.0) }) };
        let ch = if time.is_none() { 0.0 } else { 16.0 + 13.8 + if date.is_some() { 12.65 } else { 0.0 } };
        let clock = if ch == 0.0 { rect(mid, h - 6.0, 0.0, 0.0) } else { rect(mid - bh / 2.0, h - 4.0 - ch, bh, ch) };
        let tray = if self.off("tray") { rect(mid, clock.top - 2.0, 0.0, 0.0) } else { b(clock.top - 2.0 - 26.0, 26.0) };
        let net = (!self.online && !self.off("wifi")).then(|| b(tray.top - 4.0 - 24.0, 24.0));
        let mut end = net.map_or(tray.top, |n| n.top);
        let mut music = None;
        if !self.song.get("title").str().is_empty() && self.live().get("song").num() == 0.0 && !self.off("music") {
            let y = end - 6.0 - 82.0; end = y;
            music = Some(MusicLay { area: rect(mid - 13.0, y, 26.0, 82.0), art: None, tx: 0.0, ty: 0.0, title: None, artist: None, btns: [b(y, 26.0), b(y + 28.0, 26.0), b(y + 56.0, 26.0)], playing: self.song.get("playing").truthy() });
        }
        // the icons as along the bottom: in the middle of the screen while the lower end leaves room for that, else from the top
        let (find, first) = if self.has("barfind") { (b(8.0, 26.0), 42.0) } else { (rect(mid, 0.0, 0.0, 0.0), 8.0) };
        let (n, room) = (items.len() as f32, (end - 8.0 - first).max(0.0));
        let ih = if n > 0.0 { ((room + 4.0) / n - 4.0).clamp(30.0, if short { 36.0 } else { 40.0 }) } else { 40.0 };
        let hh = (n * (ih + 4.0) - 4.0).clamp(0.0, room);
        let top = if self.off("centre") { first } else { ((h - hh) / 2.0).min(end - 8.0 - hh).max(first) };
        let cells = (0..items.len()).map(|i| rect(mid - bh / 2.0, top + i as f32 * (ih + 4.0), bh, ih)).collect();
        Lay { w, h, tall: true, short, bh, logo: rect(mid, 0.0, 0.0, 0.0), find, logo_line: None, logo_size: 17.0, cells, wins: rect(0.0, top, w, hh), net, tray, clock, time, date, music, glass: None }
    }
    fn ensure_fonts(&mut self) {
        // the logo's font as Edit look set it ("Taskbar duskscape. logo": font, text size, bold), else 17px Display, extra bold
        let lg = self.part("barlogo");
        let want = (if lg.get("font").str().is_empty() { "Segoe UI Variable Display".to_string() } else { lg.get("font").str().to_string() },
                    match lg.get("bold") { J::Bool(true) => 700, J::Bool(false) => 400, _ => 800 }, if lg.get("size").num() > 0.0 { lg.get("size").num() as f32 } else { 17.0 });
        if gfx::fonts_stale("bar", self.monitor as isize) { self.fonts = None; }
        if self.fonts.is_some() {
            if want != self.logo_font { if let Some(f) = gfx::font(&want.0, want.1, want.2) { self.fonts.as_mut().unwrap().0 = f; } self.logo_font = want; }
            return;
        }
        let f = |fam: &str, w: i32, s: f32| gfx::font(fam, w, s);
        // (no font loadable: skip this frame instead of panicking)
        let Some(set) = (|| Some((gfx::font(&want.0, want.1, want.2).or_else(|| f("Segoe UI Variable Display", 800, 17.0))?, f("Segoe UI Variable Text", 400, 12.0)?, f("Segoe UI Variable Text", 400, 11.0)?,
                           f("Segoe UI Variable Text", 700, 13.0)?, f("Segoe UI Variable Text", 700, 11.0)?, f("Segoe UI Variable Text", 400, 9.0)?)))() else { return; };
        self.fonts = Some(set);
        self.logo_font = want;
    }
    // Edit look's changes for one of the taskbar's parts ("bar", "baricon", "barlogo"; PARTS in hub\look.js)
    fn part(&self, id: &str) -> &J { self.s.get("styles").get(id) }
    // a colour picked in Edit look, made as solid as its "Solidness %" says
    fn part_color(&self, id: &str, key: &str) -> Option<D2D1_COLOR_F> {
        let p = self.part(id); let c = p.get(key).str();
        if c.is_empty() { return None; }
        Some(hex(c, if p.get("opacity").num() > 0.0 { p.get("opacity").num() as f32 / 100.0 } else { 1.0 }))
    }
    // Edit look's "Size %" for the taskbar icons (kept inside their 42px boxes)
    // an app icon's side in CSS px: 22 (20 on a short bar) times Edit look's zoom, never taller than a short cell leaves room for (with the running line under it)
    fn icon_side(&self, lay: &Lay) -> f32 { let s = if lay.short { 20.0 } else { 22.0 } * self.icon_scale(); if lay.glass.is_some() { (s - 2.0).min(lay.bh - 7.0) } else if lay.short { s.min(lay.bh - 4.0) } else { s } }
    fn icon_scale(&self) -> f32 { let z = self.part("baricon").get("zoom").num() as f32; if z > 0.0 { (z / 100.0).clamp(0.5, 1.6) } else { 1.0 } }
    fn hit(&self, lay: &Lay, x: f32, y: f32) -> Option<Hit> {
        let inside = |r: &D2D_RECT_F| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        let (p, q, thick) = if lay.tall { (y, x, lay.w) } else { (x, y, lay.h) }; // along the bar, and across it
        let tall = q >= 0.0 && q < thick; // the logo, icons and music buttons answer over the bar's whole height (the top edge too), not only their centred box
        let across = |r: &D2D_RECT_F| { let (a, b) = lay.ends(r); tall && p >= a && p < b };
        if self.beta("glassfit") && lay.glass.is_some_and(|g| !(lay.ends(&g.0).0..lay.ends(&g.0).1).contains(&p)) { return None; } // (beside a short glass bar: nothing there)
        if across(&lay.logo) || lay.glass.is_some() && tall && p < lay.ends(&lay.logo).1 { return Some(Hit::Logo); } // (Glass: the start button to the screen's corner, as the clock at the other end)
        if across(&lay.find) || tall && lay.find.right > lay.find.left && lay.logo.right <= lay.logo.left && p < lay.ends(&lay.find).1 { return Some(Hit::Find); } // (first on the bar: to the corner too)
        // (the "^" and the clock too, and the last of them to the screen's corner: a mouse thrown there hits it)
        let (tray, clock) = (lay.tray.right > lay.tray.left, lay.clock.right > lay.clock.left);
        if clock && tall && p >= lay.ends(&lay.clock).0 { return Some(Hit::Clock); }
        if tray && tall && p >= lay.ends(&lay.tray).0 && (!clock || p < lay.ends(&lay.tray).1) { return Some(Hit::Tray); }
        if let Some(m) = &lay.music { for (i, b) in m.btns.iter().enumerate() { if across(b) { return Some([Hit::Prev, Hit::Toggle, Hit::Next][i]); } } if inside(&m.area) { return Some(Hit::Music); } }
        if lay.net.is_some_and(|n| inside(&n)) { return Some(Hit::Net); }
        let row = lay.ends(&lay.wins);
        if p >= row.0 && p < row.1 {
            for (i, c) in lay.cells.iter().enumerate() { if across(c) && lay.ends(c).0 < row.1 { return Some(Hit::Item(i)); } }
            if if lay.tall { inside(&rect(4.0, 0.0, lay.w - 8.0, lay.h)) } else { y >= lay.logo.top && y < lay.logo.bottom } { return Some(Hit::Gap); } // over the icon row, between icons (the old vertical range: the top and bottom edges stay empty)
        }
        None
    }

    // ---- the mouse ----
    pub fn on_window_event(&mut self, e: &WindowEvent) {
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.k() as f64;
                let m = ((position.x / k) as f32, (position.y / k) as f32);
                let x = if crate::edge() > 1 { m.1 } else { m.0 }; // (along the bar)
                self.mouse = Some(m);
                if let Some((from, start, to)) = self.drag {
                    self.held.1 = x;
                    if to.is_some() || (x - start).abs() > 6.0 { // it really moves: follow the mouse from slot to slot
                        let items = self.items();
                        let Some(lay) = self.layout(&items) else { return };
                        let step = lay.cells.get(1).map_or(46.0, |c| lay.ends(c).0 - lay.ends(&lay.cells[0]).0);
                        let slot = lay.cells.first().map_or(0, |c| { let e = lay.ends(c); slot_at(x - self.held.0 - e.0, step) }); // (by the icon's own middle: it changes places half way, wherever on it you took it)
                        let seen = lay.cells.iter().filter(|c| lay.ends(c).0 < lay.ends(&lay.wins).1).count(); // (with more icons than fit: never let go of one where it can't be seen)
                        let slot = slot.min(seen.saturating_sub(1));
                        if to != Some(slot) { self.drag = Some((from, start, Some(slot))); self.preview_at = None; let _ = self.proxy.send_event(Msg::PreviewOff); }
                        self.redraw(); // (the icon itself is under the mouse at every step)
                        return;
                    }
                }
                self.update_hover();
            }
            WindowEvent::MouseWheel { delta, .. } if self.has("barwheel") => { // the PC's volume, 4% a notch: Windows' own volume keys, so its volume bar shows too
                let up = crate::nhome::notches(delta); if up == 0.0 { return; } // (a sideways swipe)
                let n = crate::nhome::wheel_rows(&mut self.wheel_left, up).clamp(-5.0, 5.0); if n == 0.0 { return; } // (a touchpad sends many small parts of a notch)
                // (a program run as administrator in front, Task Manager say: Windows drops keys sent from here, so the volume is set directly, without its bar)
                let deaf = unsafe { let mut pid = 0; crate::GetWindowThreadProcessId(crate::GetForegroundWindow(), &mut pid); let p = crate::OpenProcess(1, 0, pid); if p != 0 { crate::CloseHandle(p); } pid != 0 && p == 0 };
                if deaf { std::thread::spawn(move || { unsafe { crate::hub::com() }; crate::media::cmd(&format!("volstep {}", n * 4.0)); }); return; }
                let key = if n > 0.0 { 0xAF } else { 0xAE }; // louder, quieter: 2% a press
                for _ in 0..n.abs() as i32 * 2 { unsafe { crate::keybd_event(key, 0, 0, 0); crate::keybd_event(key, 0, 2, 0); } }
            }
            WindowEvent::CursorLeft { .. } => { self.mouse = None; if self.drag.is_some_and(|d| d.2.is_none()) { self.drag = None; } self.update_hover(); }
            WindowEvent::MouseInput { state, button, .. } => {
                if *state == ElementState::Released && *button == MouseButton::Left {
                    if let Some((from, _, Some(to))) = self.drag.take() { self.down = None; if from != to { self.drop_icon(from, to); } self.update_hover(); self.redraw(); return; } // a drag, not a click
                }
                if self.mouse.is_none() { unsafe { // (the bar came up under a still mouse: no move told us where it is, and the click was lost)
                    let (mut p, mut r) = (crate::Point { x: 0, y: 0 }, crate::Rect::default()); crate::GetCursorPos(&mut p); crate::GetWindowRect(self.hwnd, &mut r);
                    let k = self.k() as f64; self.mouse = Some(((p.x - r.l) as f64 / k) as f32).zip(Some(((p.y - r.t) as f64 / k) as f32));
                } }
                let items = self.items();
                let Some(lay) = self.layout(&items) else { return };
                let at = self.mouse.and_then(|(x, y)| self.hit(&lay, x, y));
                let id_of = |h: Option<Hit>| match h { Some(Hit::Item(i)) => items[i].icon.clone(), _ => String::new() };
                match state {
                    ElementState::Pressed => {
                        self.down = Some((*button, at, id_of(at))); // (and which app: a window opening can shift the icons before the release)
                        if let (MouseButton::Left, Some(Hit::Item(i))) = (button, at) { crate::anim::set(("bar.press", self.monitor, i), 1.0); self.redraw(); }
                        if let (MouseButton::Left, Some(Hit::Item(i)), Some(x)) = (button, at, self.mouse.map(|m| lay.along(m.0, m.1))) {
                            self.drag = Some((i, x, None)); self.held = (x - lay.ends(&lay.cells[i]).0, x);
                        }
                    }
                    ElementState::Released => {
                        self.drag = None;
                        let d = self.down.take();
                        let same = d.as_ref().is_some_and(|(b, h, id)| *b == *button && *h == at && *id == id_of(at));
                        if *button == MouseButton::Left && !same { crate::bar_log(&format!("bar click lost: pressed on {:?}, let go on {:?}", d.map(|d| (d.1, d.2)), (at, id_of(at)))); }
                        match button {
                            MouseButton::Left if same => self.click(at, &items, &lay),
                            MouseButton::Middle if same && !self.off("midclose") => if let Some(Hit::Item(i)) = at { // middle click: close
                                if let Some(w) = items[i].top() { let _ = self.proxy.send_event(Msg::Close(w.h)); }
                            },
                            MouseButton::Right => self.context_menu(at, &items),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn update_hover(&mut self) {
        let items = self.items();
        let Some(lay) = self.layout(&items) else { return };
        let now = self.mouse.and_then(|(x, y)| self.hit(&lay, x, y));
        if now == self.hover { return; }
        let was = self.hover;
        self.hover = now;
        // hovering an open app for 450ms shows its windows' previews; anything else over the icon row hides them
        let in_row = |h: Option<Hit>| matches!(h, Some(Hit::Item(_)) | Some(Hit::Gap));
        self.preview_at = None;
        match now {
            Some(Hit::Item(i)) if !items[i].wins.is_empty() && !self.off("previews") => {
                let wait = if crate::nprev::UP.load(std::sync::atomic::Ordering::Relaxed) { 0 } else { 200 }; // (110 felt like they jumped up when the mouse only crossed the bar, 450 and 300 felt laggy) previews already up: the next icon's come at once
                self.preview_at = Some((Instant::now() + Duration::from_millis(wait), lay.middle(i), items[i].wins.iter().map(|w| w.h).collect()));
            }
            _ if in_row(now) || in_row(was) => { let _ = self.proxy.send_event(Msg::PreviewOff); }
            _ => {}
        }
        self.redraw();
    }
    fn fade(&self, h: Hit) -> f32 {
        // the backgrounds that react to the mouse fade in and out (FADE)
        crate::anim::to(("bar.hv", self.monitor, h), if self.hover == Some(h) { 1.0 } else { 0.0 }, FADE)
    }
    fn click(&mut self, at: Option<Hit>, items: &[Item], lay: &Lay) {
        match at {
            Some(Hit::Logo | Hit::Find) => { let _ = self.proxy.send_event(Msg::Search); }
            Some(Hit::Item(i)) => {
                self.preview_at = None;
                let it = &items[i];
                if it.wins.len() > 1 && it.wins.iter().any(|w| w.a) { // several windows, one already in front: a picture of each right away, to pick another
                    let _ = self.proxy.send_event(Msg::Preview(self.title.clone(), lay.middle(i), it.wins.iter().map(|w| w.h).collect()));
                    return;
                }
                let _ = self.proxy.send_event(Msg::PreviewOff);
                if it.wins.len() > 1 { let _ = self.proxy.send_event(Msg::FocusTop(it.wins.iter().map(|w| w.h).collect())); return; } // several, none in front: the one used last comes up at once (it used to wait for a pick)
                if it.wins.is_empty() { if let Some(p) = it.pin { self.start_pin(p); } return; } // pinned but not open: start it
                let _ = self.proxy.send_event(Msg::Focus(it.wins[0].h)); // one window: show / minimise
            }
            Some(h @ (Hit::Prev | Hit::Toggle | Hit::Next)) => {
                let c = match h { Hit::Prev => "prev", Hit::Toggle => "toggle", _ => "next" };
                if h == Hit::Toggle && self.song.get("title").truthy() { // the icon switches at once; Windows confirms a moment later
                    let playing = self.song.get("playing").truthy();
                    self.song = self.song.clone().set("playing", J::Bool(!playing)); self.redraw();
                }
                self.post("sent", format!("/media/{c}"));
                // show the real song as soon as Windows has it (play/pause: not too soon, or the old state flicks back)
                let waits: &[u64] = if h == Hit::Toggle { &[350, 900] } else { &[150, 400, 800, 1500] };
                for ms in waits { net::ask(&self.proxy, self.monitor, "media", "/media".into(), false, *ms); }
            }
            Some(Hit::Tray) => { self.preview_at = None; let _ = self.proxy.send_event(Msg::PreviewOff); let _ = self.proxy.send_event(Msg::Tray); }
            Some(Hit::Clock) => { self.preview_at = None; let _ = self.proxy.send_event(Msg::PreviewOff); let _ = self.proxy.send_event(Msg::Clock); }
            _ => {}
        }
    }
    // Right-click: on an app's icon its own menu, anywhere else the taskbar menu from config\apps.json ("menus" > "taskbar").
    fn context_menu(&mut self, at: Option<Hit>, items: &[Item]) {
        self.preview_at = None; let _ = self.proxy.send_event(Msg::PreviewOff);
        // a part of the bar: what can be changed about that part, then duskscape.'s taskbar settings (Settings > Taskbar, where
        // anything hidden here is switched back on; the menu on an empty part of the bar brings the big ones back too)
        let hide = |label: &str, id: &'static str| pick(&format!("@close {label}"), move |b: &Bar| b.set_in("barOff", id, true));
        let part: Option<Vec<Pick>> = match at {
            Some(Hit::Logo) if !self.glassy() => Some(vec![pick("@close Hide the duskscape. name", |b: &Bar| b.set_in("extras", "nobrand", true))]),
            Some(Hit::Clock) => {
                let (c24, date) = (self.s.get("clock24").truthy(), !self.off("date"));
                let mut v = vec![hide("Hide the clock", "clock"), pick(if c24 { "@- Use the 12-hour clock" } else { "@- Use the 24-hour clock" }, move |b: &Bar| b.save(format!("{{\"clock24\":{}}}", !c24)))];
                if crate::edge() < 2 && self.css().1 > 40.0 { v.push(pick(if date { "@- Hide the date" } else { "@- Show the date" }, move |b: &Bar| b.set_in("barOff", "date", date))); } // (a short bar, or one at the side, has no room for it)
                v.push(pick("@info Open notifications", |b: &Bar| { let _ = b.proxy.send_event(Msg::Clock); }));
                Some(v)
            }
            Some(Hit::Music | Hit::Prev | Hit::Toggle | Hit::Next) => Some(vec![hide("Hide music controls", "music")]),
            Some(Hit::Tray) => Some(vec![hide("Hide this button", "tray")]),
            Some(Hit::Find) => Some(vec![pick("@close Hide this button", |b: &Bar| b.set_in("extras", "barfind", false))]),
            Some(Hit::Net) => Some(vec![hide("Hide the offline icon", "wifi")]),
            _ => None,
        };
        if let Some(mut v) = part {
            v.push(pick("-", |_: &Bar| {})); v.push(pick("duskscape. taskbar settings", |b: &Bar| { let _ = b.proxy.send_event(Msg::SettingsOn("taskbar")); }));
            let (labels, picks) = v.into_iter().unzip();
            self.menu(labels, picks); return;
        }
        if let Some(Hit::Item(i)) = at {
            let it = &items[i];
            let win = it.top().cloned();
            let exe = it.wins.iter().map(|w| w.p.clone()).find(|p| !p.is_empty());
            let mut picks: Vec<(String, Box<dyn Fn(&Bar)>)> = vec![];
            // a browser (open or pinned): a new window, and a private one, as its own taskbar menu offers
            let prog = exe.clone().or_else(|| it.pin.and_then(|p| self.pins.get(p)).map(|p| p.1.clone())).filter(|e| !e.is_empty());
            if let Some(e) = prog {
                let file = e.rsplit('\\').next().unwrap_or("").to_lowercase();
                let private = match file.as_str() {
                    "explorer.exe" if !it.wins.is_empty() => Some(("", "", "")), // (File Explorer on its own opens a new window; shut, "Open" does the same)
                    "firefox.exe" => Some(("New private window", "-private-window", "-new-window")),
                    "chrome.exe" | "brave.exe" | "vivaldi.exe" => Some(("New incognito window", "--incognito", "--new-window")),
                    "msedge.exe" => Some(("New InPrivate window", "--inprivate", "--new-window")),
                    "opera.exe" => Some(("New private window", "--private", "--new-window")),
                    _ => None,
                };
                if let Some((label, private, new)) = private {
                    let e2 = e.clone();
                    picks.push(("@open New window".into(), Box::new(move |b: &Bar| b.open_with(&e2, new))));
                    if !label.is_empty() { picks.push((format!("@lock {label}"), Box::new(move |b: &Bar| b.open_with(&e, private)))); }
                    picks.push(("-".into(), Box::new(|_: &Bar| {})));
                }
            }
            if let (Some(p), true) = (it.pin, it.wins.is_empty()) { picks.push(("Open".into(), Box::new(move |b: &Bar| b.start_pin(p)))); }
            // its window into a part of this monitor's screen (nsnap.rs): "Snap left half" ... "Maximise", "Centre"
            if let Some(w) = &win {
                let (h, mon) = (w.h, self.monitor);
                for (j, (name, _)) in crate::nsnap::LAYOUTS.iter().enumerate() {
                    let label = if j < crate::nsnap::MAXIMISE { format!("Snap {}", name.to_lowercase()) } else { name.to_string() };
                    picks.push((label, Box::new(move |b: &Bar| { let _ = b.proxy.send_event(Msg::Snap(h, j, mon)); })));
                }
                picks.push(("-".into(), Box::new(|_: &Bar| {})));
            }
            if let Some(w) = win { let h = w.h; picks.push((if it.wins.len() > 1 { "Close active window" } else { "Close window" }.into(), Box::new(move |b: &Bar| { let _ = b.proxy.send_event(Msg::Close(h)); }))); 
                // End task ends the program at once, as Windows' own does (asking again, by showing the menu a second time, was too slow: the person's choice)
                picks.push(("End task".into(), Box::new(move |b: &Bar| { let _ = b.proxy.send_event(Msg::Kill(h)); })));
            }
            if let Some(p) = it.pin { picks.push(("-".into(), Box::new(|_: &Bar| {}))); picks.push(("Unpin from taskbar".into(), Box::new(move |b: &Bar| b.post("pinned", format!("/barpin/remove/{p}"))))); }
            else if let Some(e) = exe { picks.push(("-".into(), Box::new(|_: &Bar| {}))); picks.push(("Pin to taskbar".into(), Box::new(move |b: &Bar| b.post("pinned", format!("/barpin/add?p={}", net::enc(&e)))))); }
            let labels: Vec<String> = picks.iter().map(|p| p.0.clone()).collect();
            self.menu(labels, picks.into_iter().map(|p| p.1).collect());
        } else {
            let mut labels: Vec<String> = self.menu.iter().map(|m| m.0.clone()).collect();
            let mon = self.monitor;
            let mut picks: Vec<Box<dyn Fn(&Bar)>> = self.menu.iter().enumerate().map(|(n, m)| {
                let msg = match m.1.as_str() { "peek" => Some(Msg::Peek), "minimize" => Some(Msg::MinimizeOn(mon)), "front" => Some(Msg::Front), "settings" => Some(Msg::Settings), _ => None };
                Box::new(move |b: &Bar| match &msg { Some(m) => { let _ = b.proxy.send_event(m.clone()); } None => b.post("sent", format!("/menu/taskbar/{n}")) }) as Box<dyn Fn(&Bar)>
            }).collect();
            if !labels.is_empty() { labels.push("-".into()); picks.push(Box::new(|_: &Bar| {})); }
            labels.push("duskscape. taskbar settings".into()); picks.push(Box::new(|b: &Bar| { let _ = b.proxy.send_event(Msg::SettingsOn("taskbar")); }));
            // duskscape. out of the way for now (the Windows key brings it back), or closed altogether
            labels.push("-".into()); picks.push(Box::new(|_: &Bar| {}));
            if self.has("winkey") { labels.push("Hide duskscape. (Windows key brings it back)".into()); picks.push(Box::new(|b: &Bar| { let _ = b.proxy.send_event(Msg::Hide); })); } // (only the Windows-key extra brings it back: without it duskscape. stayed hidden)
            labels.push("Close duskscape.".into()); picks.push(Box::new(|b: &Bar| b.post("quit", "/quit".into())));
            // what was hidden from the bar itself comes back from here (and from Settings > Taskbar)
            let mut back: Vec<Pick> = vec![];
            if self.has("nobrand") && crate::edge() < 2 && !self.glassy() { back.push(pick("@home Show the duskscape. name", |b: &Bar| b.set_in("extras", "nobrand", false))); }
            for (id, label) in [("clock", "@home Show the clock"), ("music", "@home Show music controls"), ("tray", "@home Show the \"^\" button"), ("wifi", "@home Show the offline icon")] {
                if self.off(id) { back.push(pick(label, move |b: &Bar| b.set_in("barOff", id, false))); }
            }
            if !back.is_empty() {
                back.push(pick("-", |_: &Bar| {}));
                let (l, p): (Vec<String>, Vec<Box<dyn Fn(&Bar)>>) = back.into_iter().unzip();
                labels.splice(0..0, l); picks.splice(0..0, p);
            }
            self.menu(labels, picks);
        }
    }
    // A setting changed from the bar's own menus; the hub saves it and tells every window to look again.
    fn save(&self, body: String) { std::thread::spawn(move || { net::send("/settings", true, &body); }); }
    // ...one id put into (on) or taken out of a list setting: "extras" (nobrand) or "barOff" (never before the settings have arrived: the whole list is saved, and an empty one would switch every extra off)
    fn set_in(&self, key: &str, id: &str, on: bool) { if self.s == J::Null { return; } self.save(format!("{{\"{key}\":{}}}", list_with(self.s.get(key), id, on))); }
    // Start a program with one fixed switch (a browser's new / private window); its new window is brought to the front.
    fn open_with(&self, exe: &str, flag: &str) {
        let _ = self.proxy.send_event(Msg::Reveal);
        let _ = std::process::Command::new(exe).args(Some(flag).filter(|f| !f.is_empty())).spawn();
    }
    // duskscape.'s own menu at the mouse (npop.rs); what each line does waits here until one is picked (pick, from main.rs)
    fn menu(&mut self, labels: Vec<String>, picks: Vec<Box<dyn Fn(&Bar)>>) {
        self.picks = picks;
        let _ = self.proxy.send_event(Msg::Pop(crate::npop::Owner::Bar(self.monitor), labels));
    }
    pub fn pick(&mut self, n: usize) {
        let picks = std::mem::take(&mut self.picks);
        if let Some(p) = picks.get(n) { p(self); }
    }

    // Timers: the hover preview, and the slow back-up reads (the hub normally says when something changed).
    pub fn tick(&mut self) {
        let now = Instant::now();
        if let Some((at, x, list)) = self.preview_at.clone() { if now >= at { self.preview_at = None; let _ = self.proxy.send_event(Msg::Preview(self.title.clone(), x, list)); } }
        let up = unsafe { crate::IsWindowVisible(self.hwnd) } != 0; // (hidden, as under a game: these wait, and run as soon as it is back; what the hub says still comes in)
        if up && now >= self.next_pins { self.next_pins = now + Duration::from_secs(30); self.ask("pins", "/taskpins".into()); if self.menu.is_empty() { self.ask("menus", "/menus".into()); } // (no answer at the start: asked again)
            let on_bar: std::collections::HashSet<String> = self.items().into_iter().map(|i| i.icon).collect(); // (programs no longer on the bar let go of their icons)
            self.icons.retain(|k, _| k.starts_with("pin:") || on_bar.contains(k)); self.icon_bytes.retain(|k, _| k.starts_with("pin:") || on_bar.contains(k));
            let n = self.asked.len(); self.asked.retain(|k| self.icon_bytes.contains_key(k)); if self.asked.len() != n { self.redraw(); } } // (an icon that never came is asked for again)
        if up && now >= self.next_look { self.next_look = now + Duration::from_secs(30); self.load_look(); }
        if up && now >= self.next_song { self.next_song = now + Duration::from_secs(10); self.load_song(); }
        let seen = (crate::nhome::clock_text(&crate::nhome::local_time(), self.s.get("clock24").truthy()), crate::nnotify::count() > 0);
        if seen != self.clock_seen { self.clock_seen = seen; self.redraw(); } // the minute turned, or the first notification came / the last went
        if crate::anim::active(crate::anim::of(crate::anim::BAR, self.monitor)) || self.fade.holds() && unsafe { crate::IsWindowVisible(self.hwnd) } != 0 { self.redraw(); } // (a hover or a crossfade on its way: its next frame)
    }
    fn other(&self) -> bool { crate::main_monitor(&self.s) != self.monitor }
    fn see_through(&self) -> bool { see_through(&self.s) }
    // the screen above drew a new frame of a background the bar carries on: drawn here in the same breath, so the two never part at the seam
    // (true: it was drawn. That frame has everything in it, so one it had asked for itself is let go, or it was drawn twice in one refresh)
    pub fn follow(&mut self) -> bool { let (r, a) = (self.rain_at.get(), self.ascii_at.get()); if (crate::nwall::bar_sees(&self.s, self.other()) && !matches!(self.under.borrow().seen, n if n == u64::MAX || n == crate::nwall::shown(self.monitor)) || r != 0 && crate::nrain::said(self.monitor).is_some_and(|s| s.0 != r) || a != 0 && a != crate::nascii::turn(&self.s)) && unsafe { crate::IsWindowVisible(self.hwnd) } != 0 { unsafe { crate::RedrawWindow(self.hwnd, std::ptr::null(), 0, 0x0010) }; self.paint(); true } else { false } } // 0x0010: RDW_NOINTERNALPAINT (before drawing: a lost surface asks for a new frame)
    // Away, as under a game or while it hides itself: its frame's memory goes back until it comes up (gfx.rs `rest`)
    pub fn rest(&self) { if let Some((s, _)) = self.rt.as_ref().filter(|_| unsafe { crate::IsWindowVisible(self.hwnd) } == 0) { s.rest(); } }
    // on screen again, and drawn at once as things are now: a hidden window draws nothing, so a crossfade asked for meanwhile was still waiting and began with the frame from before it went (the last song's colour)
    pub fn come_up(&mut self) { unsafe { crate::ShowWindow(self.hwnd, crate::SW_SHOWNA) }; self.fade.hold(); self.paint(); }
    pub fn next_wake(&self) -> Option<Instant> { self.preview_at.as_ref().map(|p| p.0) }

    // ---- drawing ----
    pub fn paint(&mut self) {
        let (wpx, hpx) = self.size_px;
        let k = self.k();
        let see = self.see_through();
        if self.rt.as_ref().map_or(true, |r| r.1 != k || r.0.see_through() != see) {
            self.rt = None; crate::layered(self.hwnd, see);
            self.rt = gfx::surface_of(self.hwnd, wpx, hpx, k, see).map(|t| (t, k));
            self.icons.clear(); self.cover_pill = None; self.glows.clear(); self.grain = None; self.under.take(); self.ascii.take(); self.rain.take(); self.fade.reset();
        }
        let Some((hrt, _)) = self.rt.clone() else { return };
        if hrt.covered() { self.fade.reset(); return; } // (covered: the kept frame is let go)
        if hrt.wake() { self.fade.reset(); }
        let rt = hrt.rt();
        if !self.draw_all(&rt, k) { self.rt = None; crate::nwall::forget_video_shown(); /* (a video's picture there belongs to the old connection: drawn on the new one, every frame of the bar would fail) */ self.redraw(); crate::bar_log("taskbar: graphics surface lost, made again"); } // the graphics card was reset: make a new surface next time
    }
    fn draw_all(&mut self, rt: &ID2D1RenderTarget, k: f32) -> bool {
        let items = self.items();
        let Some(lay) = self.layout(&items) else { return true };   // (true: not a lost surface, just no fonts yet)
        let made = (lay.glass.is_some(), self.white_icons()); if made != self.glass_made { self.glass_made = made; self.icons.clear(); self.cover_pill = None; } // (Glass has white icons, or their own colours, and a round cover, of other sizes)
        self.prepare_pictures(rt, &items, &lay, k);
        unsafe { rt.BeginDraw(); }
        crate::anim::begin(crate::anim::of(crate::anim::BAR, self.monitor), self.monitor, false);
        if crate::nrings::ground(&self.s, self.other()) && crate::nwall::bar_sees(&self.s, self.other()) { self.fade.hold(); } // (no crossfade over the music rings: the old ones would stand still over the moving ones, as on Home)
        self.fade.begin(rt, ("bar.fade", self.monitor), false);
        let keys: std::collections::HashSet<_> = icon_keys(&items).into_iter().collect();
        if !self.known.is_empty() { for k in keys.difference(&self.known) { crate::anim::set(("bar.in", self.monitor, k), 0.0); } } // (not the very first time: the whole row would grow)
        self.known = keys;
        let all = rect(0.0, 0.0, lay.w, lay.h);
        let draw = || {
            self.paint_back(rt, &lay);
            self.paint_front(rt, &items, &lay);
            // the faint grain over everything (as on Home), lined up with the screen above
            if let Some(g) = self.grain.as_ref().filter(|_| !self.bare.get()) { gfx::tile(rt, g, all, -((self.at.1 / k).round() % 64.0), 0.02); }
        };
        if self.see_through() { unsafe { rt.Clear(None); } }
        // (see-through: the new frame comes in as the old one goes, the two added up; the old one laid over a whole new one made the glass darker for a moment)
        let dc = if self.see_through() && self.fade.holds() { windows::core::Interface::cast::<ID2D1DeviceContext>(rt).ok() } else { None };
        if let Some(dc) = &dc { gfx::layer(rt, all, self.fade.at(("bar.fade", self.monitor)), draw); unsafe { dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_ADD) }; } else { draw(); }
        self.fade.end(rt, ("bar.fade", self.monitor), all);
        if let Some(dc) = &dc { unsafe { dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER) }; }
        gfx::end(rt)
    }
    // For checking it against the old web taskbar without showing anything: draw it into a PNG file instead of the window.
    pub fn snapshot(&mut self, file: &str) -> bool {
        let (wpx, hpx) = self.size_px;
        let k = self.k();
        let Some((bmp, rt)) = gfx::offscreen(wpx, hpx, k) else { return false };
        if let Some((x, y)) = self.force_mouse { let items = self.items(); self.hover = self.layout(&items).and_then(|l| self.hit(&l, x, y)); }
        if let Some((i, x)) = self.force_drag { let items = self.items(); if let Some(l) = self.layout(&items) { let first = l.cells.first().map_or(0.0, |c| l.ends(c).0); let s = slot_at(x - 18.0 - first, l.cells.get(1).map_or(46.0, |c| l.ends(c).0 - first)); self.drag = Some((i, 0.0, Some(s.min(items.len() - 1)))); self.held = (18.0, x); } }
        // (no screen above draws in a snapshot run: its music rings or picture are drawn once here, for the bar to carry on; a video or layers are not)
        let ((fw, tall), seat) = (self.full, (self.monitor, self.other())); if crate::nrain::on(&self.s) { crate::nrain::step(seat.0, false, true); }
        if let (true, Some((_keep, up))) = (crate::nwall::bar_sees(&self.s, seat.1), gfx::offscreen(fw as u32, tall as u32, k / crate::bar_zoom())) { let k = k / crate::bar_zoom(); unsafe { up.BeginDraw(); } crate::nwall::Wall::with_picture(&self.s, seat.1).under(&up, fw / k, tall / k, &self.s, (fw as u32, tall as u32), seat.1, self.hwnd, seat.0); gfx::end(&up); }
        self.icons.clear(); self.cover_pill = None; self.glows.clear(); self.grain = None;
        let ok = self.draw_all(&rt, k) && gfx::save_png(&bmp, file);
        self.icons.clear(); self.cover_pill = None; self.glows.clear(); self.grain = None;
        ok
    }
    pub fn css_size(&self) -> (f32, f32, f32) { self.css() }
    pub fn debug(&mut self) -> String {
        self.ensure_fonts();
        // the music buttons' boxes, and what the mouse would hit at each one's middle (they must agree)
        let items = self.items();
        let Some(lay) = self.layout(&items) else { return String::new() };
        let probe: Vec<String> = lay.music.as_ref().map(|m| m.btns.iter().map(|b| format!("[{:.1},{:.1},\"{:?}\"]", b.left, b.right, self.hit(&lay, (b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0))).collect()).unwrap_or_default();
        let Some(f) = self.fonts.as_ref() else { return String::new() };
        format!(r#""pins":{},"items":{},"asked":{},"bytes":{},"icons":{},"logoFont":[{},{},{}],"titleFont":[{},{},{}],"musicButtons":[{}]"#, self.pins.len(), items.len(), self.asked.len(), self.icon_bytes.len(), self.icons.len(), f.0.ascent, f.0.descent, f.0.found, f.1.ascent, f.1.descent, f.1.found, probe.join(","))
    }
    pub fn windows_json(&self) -> String {
        format!("[{}]", self.wins.iter().map(|w| format!("{{\"h\":{},\"t\":{},\"p\":{},\"a\":{},\"m\":{}}}", w.h, crate::json_text(&w.t), crate::json_text(&w.p), w.a, w.m)).collect::<Vec<_>>().join(","))
    }
    // Ask the hub for the icons it has not sent yet (normally done while drawing; the snapshot check calls it early).
    pub fn prefetch(&mut self) {
        for it in self.items() {
            if !it.icon.is_empty() && !self.icons.contains_key(&it.icon) && !self.icon_bytes.contains_key(&it.icon) { self.ask_icon(&it.icon); }
        }
    }
    fn ask_icon(&mut self, icon: &str) {
        if !self.asked.insert(icon.to_string()) { return; }
        let path = if let Some(i) = icon.strip_prefix("pin:") { format!("/pinicon/{i}") } else { format!("/exeicon?p={}", net::enc(&icon[4..])) };
        self.ask(&format!("icon:{icon}"), path);
    }
    fn prepare_pictures(&mut self, rt: &ID2D1RenderTarget, items: &[Item], lay: &Lay, k: f32) {
        if self.grain.is_none() { self.grain = gfx::bitmap(rt, &gfx::grain_tile(), 1.0); }
        // app icons: 22px (20 on a short bar), object-fit contain, scaled once to exactly the pixels they fill
        let side = self.icon_side(lay);
        for it in items {
            if it.icon.is_empty() || self.icons.get(&it.icon).is_some_and(|b| b.is_some() || self.icon_bytes.contains_key(&it.icon)) { continue; } // (a letter standing in for an icon that never came: asked for again below, once the tick forgets it was)
            if let Some(bytes) = self.icon_bytes.get(&it.icon).cloned() { // kept: a new surface (scale change) needs them again
                let px = (side * k).round() as u32;
                let fit = gfx::size_of(&bytes).map(|(w, h)| { let s = (px as f32 / w as f32).min(px as f32 / h as f32); (((w as f32 * s).round() as u32).max(1), ((h as f32 * s).round() as u32).max(1)) });
                let b = fit.and_then(|f| gfx::decode(&bytes, Some(f), None)).and_then(|mut p| { if self.white_icons() { gfx::whitened(&mut p); } gfx::bitmap(rt, &p, k) });
                self.icons.insert(it.icon.clone(), b);
            } else { self.ask_icon(&it.icon); }
        }
        // the cover: the pill's small rounded picture, and the soft glows made from it
        if self.scene_art().is_empty() { self.glows.clear(); } // (no cover now: the last album's stayed under the Music page)
        if !self.cover_raw.is_empty() {
            if self.cover_pill.is_none() {
                let side = (if lay.glass.is_some() { lay.bh - 4.0 } else if lay.short { 20.0 } else { 22.0 } * k).round() as u32;
                let fit = gfx::size_of(&self.cover_raw).map(|(w, h)| { let s = (side as f32 / w as f32).max(side as f32 / h as f32); (((w as f32 * s).round() as u32).max(1), ((h as f32 * s).round() as u32).max(1)) });
                self.cover_pill = fit.and_then(|f| gfx::decode(&self.cover_raw, Some(f), None)).and_then(|p| gfx::bitmap(rt, &p, k));
            }
            for look in self.glow_looks() {
                if !self.glows.contains_key(&look) {
                    if let Some(i) = self.glow_px.iter().position(|(l, _)| *l == look) { // (blurred while the cover waited)
                        let (_, g) = self.glow_px.swap_remove(i);
                        if let Some(b) = gfx::bitmap(rt, &g, 1.0) { self.glows.insert(look, b); }
                    } else if let Some(p) = gfx::decode_small(&self.cover_raw) {
                        let g = gfx::album_glow(&p, self.beta("nowplaying"), gfx::detail_sigma(self.s.get("coverDetail")), self.s.get("coverBright").num());
                        if let Some(b) = gfx::bitmap(rt, &g, 1.0) { self.glows.insert(look, b); }
                    }
                }
            }
        }
    }
    // the saturate/brightness pairs (x100) the background needs right now
    fn glow_looks(&self) -> Vec<(u32, u32)> {
        let np = self.beta("nowplaying");
        let mut v = vec![];
        if self.ambient() && !self.see_through() && !self.scene_art().is_empty() { v.push(if np { (190, 60) } else { (200, 100) }); }
        v
    }
    // The bar's background: the same layers as bar.html's body (top layer listed first there, drawn last here).
    fn paint_back(&self, rt: &ID2D1RenderTarget, lay: &Lay) {
        self.bare.set(false); self.paint_under(rt, lay);
        if self.bare.get() { gfx::fill(rt, rect(0.0, 0.0, lay.w, lay.h), 0.0, rgba(0, 0, 0, 1.0 / 255.0)); } // (a click on a spot with nothing at all would go to the window behind: a trace, not to be seen, keeps the whole strip the taskbar's, for its right-click menu)
        let Some((r, _)) = lay.glass else { return };
        let (r, own) = (gfx::snap(r, gfx::scale_of(rt)), self.s.get("barTint").str());
        if !self.see_through() { gfx::backdrop_blur_round(rt, r, 18.0, round(&r)); } // (only when the bar redraws, as Blurred)
        let see = self.s.get("barSee").num().clamp(0.0, 100.0) as f32 / 100.0;
        let c = if own.is_empty() { rgba(12, 12, 15, 1.0) } else { hex(&format!("#{}", gfx::readable(&own[1..])), 1.0) };
        gfx::fill(rt, r, round(&r), D2D1_COLOR_F { a: 0.9 - if self.bare.get() { 0.28 } else { 0.45 } * see, ..c }); // (over another window, not blurred there: a little darker, or white icons are lost on a white page) (never quite clear: the white icons must show on a white picture)
        gfx::border(rt, r, round(&r), rgba(255, 255, 255, 0.6));
    }
    fn paint_under(&self, rt: &ID2D1RenderTarget, lay: &Lay) {
        let (w, h) = (lay.w, lay.h);
        let all = rect(0.0, 0.0, w, h);
        if let Some(c) = self.tint.filter(|_| !(self.see_through() && lay.glass.is_some())) { self.under.borrow_mut().seen = u64::MAX; self.rain_at.set(0); self.ascii_at.set(0); gfx::fill(rt, all, 0.0, c); return; }
        let k = self.k();
        let (fw, fh, ax, ay) = (self.full.0 / k, self.full.1 / k, self.at.0 / k, self.at.1 / k);
        let boxr = rect(-ax, -ay, fw, fh);              // one picture: the whole screen, the bar included, as the native Home and the backdrops measure it
        let edge = |t: f32| match crate::edge() { 1 => rect(0.0, h - t, w, t), 2 => rect(w - t, 0.0, t, h), 3 => rect(0.0, 0.0, t, h), _ => rect(0.0, 0.0, w, t) }; // the bar's side facing the screen
        let bg = gfx::back(&self.s);
        let acc = self.accent();
        let glow = self.ambient() && !gfx::solid(&self.s); // (Solid: the flat colour alone, as Home)
        let own = crate::main_monitor(&self.s) != self.monitor && self.s.get("wallOther").str() == "own"; // (a bar on another monitor with its own background: that one's video or slideshow)
        let plain = self.other() && self.s.get("wallOther").str() == "none"; let moving_bg = !plain && (crate::nrings::ground(&self.s, crate::main_monitor(&self.s) != self.monitor) || if own { !self.s.get("wallVideo2").str().is_empty() || !self.s.get("slideDir2").str().is_empty() } else { !self.s.get("wallVideo").str().is_empty() || !self.s.get("slideDir").str().is_empty() }); // (a video or slideshow behind: the bar stays plain, or it draws the old picture or glow as a seam under itself)
        // Settings > Background > Taskbar: As now (""), Clear, Blurred, Frosted, Solid; Solid too while a window is maximised, if asked
        // With the music rings, As now is no bar at all: only its icons, on the rings carried on from above
        // Normal over a picture, layers or stars: that background carried on from above, with nothing over it
        let sees = crate::nwall::bar_sees(&self.s, self.other());
        let (rings, search, own_col) = (crate::nrings::ground(&self.s, self.other()), self.s.get("barSearch").str(), self.s.get("barTint").str());
        let base = if own_col.is_empty() { None } else { Some(hex(&format!("#{}", gfx::readable(&own_col[1..])), 1.0)) }; // (your own colour, dimmed until the white icons show on it)
        let look = if self.searching && !search.is_empty() { search } else { match self.s.get("barLook").str() { "" if !((rings || !matches!(search, "" | "solid") || !own_col.is_empty()) && self.maxed && self.beta("barmaxsolid")) => "", _ if self.maxed && self.beta("barmaxsolid") => "solid", l => l } };
        // the bar that hides: no copy of the background (As now: none where it had carried one on, else its own plain colour)
        let see = self.see_through(); // (see, not bare: a plain colour of its own, without the background's stars, letters or rain: they were a moving strip of it over other windows)
        let bare = see && look != "solid" && (rings || !look.is_empty() || !moving_bg && self.s.get("style").str() != "solid"); self.bare.set(bare);
        // a Large bar is drawn zoomed: where it is on the screen above it, in that screen's own units
        let z = crate::bar_zoom(); let at = (ax * z, ay * z); // (its resting place: a bar painted while it slides in would keep the wrong strip)
        let neon = || if gfx::neon_style(&self.s) { // (Neon: its stars and shards go on under the bar)
            unsafe { rt.SetTransform(&gfx::Matrix3x2 { M11: 1.0 / z, M12: 0.0, M21: 0.0, M22: 1.0 / z, M31: -at.0 / z, M32: -at.1 / z }) };
            crate::neon::backdrop(rt, fw * z, fh * z - z / k, if self.other() { 0.0 } else { 68.0 + crate::pads(k / z)[1] }, gfx::second(&self.s));
            unsafe { rt.SetTransform(&gfx::Matrix3x2::identity()) };
        };
        let glass = || {
            if !bare && (look == "blur" || look == "frost") { gfx::backdrop_blur(rt, all, if look == "frost" { 24.0 } else { 14.0 }); } // (only when the bar redraws: nothing while it is still)
            if look == "frost" { gfx::fill(rt, all, 0.0, rgba(255, 255, 255, 0.07)); gfx::fill(rt, edge(1.0), 0.0, rgba(255, 255, 255, 0.12)); } // (acrylic: a milky layer and a light top edge)
            if look != "glass" && (!look.is_empty() || base.is_some()) { gfx::fill(rt, all, 0.0, D2D1_COLOR_F { a: (0.9 * (1.0 - self.s.get("barSee").num().clamp(0.0, 100.0) as f32 / 100.0)).max(if base.is_some() && look != "clear" { 0.25 } else { 0.0 }).max(if bare && matches!(look, "blur" | "frost") { 0.55 } else { 0.0 }), ..base.unwrap_or(rgba(12, 12, 15, 1.0)) }); } // See-through: 0% is nearly the solid bar (a colour of your own always shows a little, but on Clear: there 100% is no bar at all)
        };
        // the Music page's big blurred cover goes on under the bar (below): the rain is over it, else under the glass
        let covered = !bare && self.clear() && !gfx::solid(&self.s) && look != "solid" && self.live().get("page").str() == "media" && self.beta("nowplaying") && !rings && !crate::nwall::sky(&self.s, self.other()) && self.song.get("title").truthy(); // (nothing playing: the page above shows its background, so the bar does too)
        self.rain_at.set(0); self.ascii_at.set(0);
        let rain = || { let mut room = None; if crate::nascii::on(&self.s) && (self.live().get("page").str() != "media" || crate::nascii::on_music(&self.s)) { self.ascii_at.set(crate::nascii::turn(&self.s)); self.ascii.borrow_mut().draw(rt, all, (at.0 / z, at.1 / z), &self.s, z, &mut room); } else { *self.ascii.borrow_mut() = Default::default(); } if crate::nrain::on(&self.s) { // (the same moment as the screen above it)
            let said = crate::nrain::said(self.monitor); self.rain_at.set(said.map_or(u64::MAX, |s| s.0));
            if let Some((_, say)) = said { self.rain.borrow_mut().draw(rt, all, (at.0 / z, at.1 / z), (fw, fh), say, &mut room); }
        } else { *self.rain.borrow_mut() = Default::default(); } }; // (off: its program let go)
        let lit = || { let l = self.live(); let page = if self.other() { "home" } else { l.get("page").str() }; gfx::vivid(rt, all, crate::nwall::vivid(&self.s, page, covered), crate::nhome::home_light(&self.s, page)); }; // (as Home above it)
        self.under.borrow_mut().seen = if look != "solid" && (rings || !look.is_empty() || !moving_bg) { 0 } else { u64::MAX }; // (MAX: nothing of the screen above is on the bar, so it need not follow it)
        if bare { glass(); }
        else if sees && look != "solid" && (rings || !look.is_empty() || !moving_bg) && { gfx::fill(rt, all, 0.0, bg); neon(); self.under.borrow_mut().draw(rt, fw * z, at, &self.s, self.other(), self.monitor) } {
            if crate::nhome::dims(&self.s, self.live().get("page").str()) { gfx::fill(rt, all, 0.0, rgba(0, 0, 0, 0.5)); } // (as the page above it)
            if !covered { rain(); } lit(); glass();
        }
        else if self.ambient() && !moving_bg && look != "solid" {
            gfx::fill(rt, all, 0.0, bg); if !see { neon(); }
            if glow && !see {
                let r = |rx: f32, ry: f32, cx: f32, cy: f32, mix: f32| gfx::radial(rt, all, boxr.left + cx * fw, boxr.top + cy * fh, rx * fw, ry * fh, D2D1_COLOR_F { a: mix, ..acc }, 0.7);
                r(0.6, 0.75, 0.82, 0.52, 0.42);
            }
            if glow && !sees { // (a background you chose, not drawn above yet: no album glow for that moment)
                // cubic stretch like Home and the backdrops (straight-line blending of the 24px glow left a visible edge at the bar)
                if let Some(g) = self.glow_looks().first().and_then(|l| self.glows.get(l)) { gfx::draw_smooth(rt, g, boxr, 1.0); }
                gfx::fill(rt, all, 0.0, hex("#0710137a", 1.0)); // (looks.css: 48% dark over the album glow)
            }
            if !see { if !covered { rain(); } lit(); } glass();
        } else {
            gfx::fill(rt, all, 0.0, base.unwrap_or(hex("#0c0c0f", 1.0)));
            if lay.glass.is_none() && (!crate::nhome::panels(&self.s) || self.other()) { gfx::fill(rt, edge(1.0), 0.0, if base.is_some() { rgba(255, 255, 255, 0.12) } else { hex("#2b2b31", 1.0) }); } // (Edge: no line, the bar and the panels on it are one)
        }
        // #under (see-through bar only): the music bar's tint, or the Music page's big blurred cover just above
        if self.clear() && !gfx::solid(&self.s) && look != "solid" { // (Solid: no blurred cover under the bar either)
            if covered { // (the music rings are on: the page has no such cover either)
                // the same picture as the page's own (nhome.rs): over the whole screen where the bar slides away on this page, else over the part above the bar
                let slides = self.has("barhide") || self.s.get("barAuto").has_str("media");
                let [l, t, r] = if slides { [0.0; 3] } else { let z = crate::bar_zoom(); crate::pads(k / z).map(|p| p / z) };
                let (pw, ph) = (fw - l - r, if slides { fh } else if crate::edge() == 0 { ay } else { fh - t });
                if sees { gfx::fill(rt, all, 0.0, bg); }
                if let Some(g) = self.glows.get(&(190, 60)) { gfx::draw_smooth(rt, g, rect(l - ax - 0.12 * pw, t - ay - 0.12 * ph, 1.24 * pw, 1.24 * ph), 0.95); }
            }
            if covered { rain(); }
        }
        // Edit look > Taskbar: its own background colour (as solid as "Solidness %") and top line (colour, thickness)
        if let Some(c) = self.part_color("bar", "bg") { gfx::fill(rt, all, 0.0, c); }
        let p = self.part("bar");
        let line_w = if p.get("borderW") != &J::Null { p.get("borderW").num() as f32 } else { 1.0 };
        if let Some(c) = (!p.get("border").str().is_empty()).then(|| hex(p.get("border").str(), 1.0)) { gfx::fill(rt, edge(line_w), 0.0, c); }
    }
    fn paint_front(&self, rt: &ID2D1RenderTarget, items: &[Item], lay: &Lay) {
        let Some(fonts) = self.fonts.as_ref() else { return };
        let acc = self.accent();
        let k = gfx::scale_of(rt);
        let sn = |r: D2D_RECT_F| gfx::snap(r, k); // boxes land on whole screen pixels, as the web engine draws them
        // straight on whatever window is behind: a thin dark rim round the words and signs, or they are lost on a white page
        let rim = |c: D2D1_COLOR_F, put: &dyn Fn(f32, f32, D2D1_COLOR_F)| { if self.bare.get() && lay.glass.is_none() { for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] { put(x / k, y / k, rgba(0, 0, 0, 0.4 * c.a)); } } put(0.0, 0.0, c); };
        let words = |l: &Line, x: f32, y: f32, c: D2D1_COLOR_F| rim(c, &|dx, dy, c| gfx::text(rt, l, x + dx, y + dy, c));
        let boxed = |r: D2D_RECT_F, t: f32| { let r = sn(r); gfx::fill(rt, r, round(&r), rgba(255, 255, 255, 0.09 * t)); gfx::border(rt, r, round(&r), rgba(255, 255, 255, 0.5 * t)); }; // Glass: a box on the bar
        if let Some((_, right)) = lay.glass {
            boxed(lay.logo, 1.0); let l = sn(lay.logo); gfx::fill(rt, l, round(&l), D2D1_COLOR_F { a: 0.14 * self.fade(Hit::Logo), ..HOVER });
            let (cx, cy) = ((l.left + l.right) / 2.0, (l.top + l.bottom) / 2.0);
            for (x, y) in [(-6.75, -6.75), (0.75, -6.75), (-6.75, 0.75), (0.75, 0.75)] { gfx::fill(rt, rect(cx + x, cy + y, 6.0, 6.0), 1.2, TEXT); } // the start button's four squares
            if let Some(r) = right { boxed(r, 1.0); }
            if let Some(m) = &lay.music { boxed(m.area, 1.0); }
        }
        // the search button (Settings > Taskbar)
        if lay.find.right > lay.find.left {
            let f = sn(lay.find); if lay.glass.is_some() { boxed(lay.find, 1.0); }
            gfx::fill(rt, f, if lay.glass.is_some() { round(&f) } else { 7.0 }, D2D1_COLOR_F { a: HOVER.a * self.fade(Hit::Find), ..HOVER });
            rim(TEXT, &|x, y, c| gfx::svg_stroke(rt, "M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14M20.5 20.5l-4.500-4.500", gfx::px((lay.find.left + lay.find.right) / 2.0 - 8.0, k) + x, gfx::px((lay.find.top + lay.find.bottom) / 2.0 - 8.0, k) + y, 16.0, 2.0, c));
        }
        // the logo ("." in the accent colour); 75% see-through while hovered
        if let Some(l) = &lay.logo_line {
            let lg = self.part("barlogo");
            let solid = if lg.get("opacity").num() > 0.0 { lg.get("opacity").num() as f32 / 100.0 } else { 1.0 };
            let a = solid * if self.hover == Some(Hit::Logo) { 0.75 } else { 1.0 };
            let col = if lg.get("color").str().is_empty() { TEXT } else { hex(lg.get("color").str(), 1.0) };
            rim(D2D1_COLOR_F { a, ..col }, &|x, y, c| { gfx::color_range(rt, l, "duskscape".len() as u32, 1, if (x, y) == (0.0, 0.0) { acc } else { c }); gfx::text(rt, l, lay.logo.left + 3.0 + x, lay.logo.top + 1.0 + (lay.bh - 2.0 - lay.logo_size) / 2.0 + y, c) }); // (the rim's "." dark too)
        }
        // the icons (Edit look > Taskbar icons: box colour, outline, roundness, size)
        let ic = self.part("baricon");
        let radius = if ic.get("radius") != &J::Null { ic.get("radius").num() as f32 } else if lay.glass.is_some() { lay.bh / 2.0 } else { 8.0 };
        let (box_bg, box_edge) = (self.part_color("baricon", "bg"), (!ic.get("border").str().is_empty()).then(|| hex(ic.get("border").str(), 1.0)));
        unsafe { let _ = rt.PushAxisAlignedClip(&lay.wins, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let keys = icon_keys(items);
        // (the one being dragged is drawn last, over the others and right under the mouse, anywhere along the bar)
        let held = self.drag.and_then(|d| d.2).filter(|&i| i < items.len().min(lay.cells.len()));
        for i in (0..items.len().min(lay.cells.len())).filter(|&i| Some(i) != held).chain(held) {
            let (it, c) = (&items[i], &lay.cells[i]); let mine = held == Some(i);
            if mine { crate::anim::set(("bar.x", self.monitor, &keys[i]), lay.under(self.held.1 - self.held.0, c)); unsafe { rt.PopAxisAlignedClip(); rt.PushAxisAlignedClip(&rect(0.0, 0.0, lay.w, lay.h), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); } }
            // (anim.rs) an app opened, shut or dragged: the others glide to their new places, a new one grows in. Clicks go by the real places at once
            let to = if mine { lay.under(self.held.1 - self.held.0, c) } else { crate::anim::slide(("bar.x", self.monitor, &keys[i]), lay.ends(c).0, 0.22) };
            let c = &if lay.tall { D2D_RECT_F { top: to, bottom: to + c.bottom - c.top, ..*c } } else { D2D_RECT_F { left: to, right: to + c.right - c.left, ..*c } };
            let (born, grow) = { let t = crate::anim::to(("bar.in", self.monitor, &keys[i]), 1.0, 0.22); (t, if crate::anim::mode() == crate::anim::Mode::Full { 0.6 + 0.4 * t } else { 1.0 }) };
            let on = it.wins.iter().any(|w| w.a);
            let hov = if held.is_some() { if mine { 1.0 } else { 0.0 } } else { self.fade(Hit::Item(i)) };
            // (anim.rs) the one in use fades in and out; its line grows and shrinks; a click dips the icon
            let key = (self.monitor, if it.icon.is_empty() { &it.name } else { &it.icon }); // (the icon, not the title: a title change must not restart the glide)
            let on_t = crate::anim::to(("bar.on", key), if on { 1.0 } else { 0.0 }, 0.2);
            let dip = 1.5 * crate::anim::slide(("bar.press", self.monitor, i), 0.0, 0.3);
            let bg = on_t.max(hov);
            if let Some(b) = box_bg { gfx::fill(rt, sn(*c), radius, b); }
            if lay.glass.is_some() { gfx::fill(rt, sn(*c), radius, rgba(255, 255, 255, 0.12 * bg)); } else { gfx::fill(rt, sn(*c), radius, D2D1_COLOR_F { a: HOVER.a * bg, ..HOVER }); }
            if lay.glass.is_some() && box_edge.is_none() { gfx::border(rt, sn(*c), radius, rgba(255, 255, 255, 0.5 * on_t)); } else if let Some(e) = box_edge { gfx::border(rt, sn(*c), radius, e); } else if on { gfx::border(rt, sn(*c), radius, hex("#ffffff1f", 1.0)); }
            let full = match (lay.glass.is_some(), lay.short, lay.tall) { (true, true, _) => 34.0, (true, ..) => 40.0, (_, true, _) => 36.0, (.., true) => 40.0, _ => 42.0 };
            let shrink = ((if lay.tall { c.bottom - c.top } else { c.right - c.left }) / full).min(1.0); // narrower cells (many icons): the art shrinks with them
            let side = self.icon_side(lay) * shrink;
            let up = if lay.short { 1.0 } else { 0.0 };
            let (cx, cy) = (c.left + 1.0 + (c.right - c.left - 2.0) / 2.0 + match crate::edge() { 2 => up, 3 => -up, _ => 0.0 }, c.top + 1.0 + (c.bottom - c.top - 2.0) / 2.0 + dip - if lay.tall { 0.0 } else { up });   // (a short bar: up one, so the running line has air under the bigger icon)
            match self.icons.get(&it.icon).cloned().flatten() {
                Some(b) => { let s = unsafe { b.GetSize() }; let (sw, sh) = (s.width * shrink * grow, s.height * shrink * grow); gfx::draw(rt, &b, sn(rect(cx - sw / 2.0, cy - sh / 2.0, sw, sh)), born); }
                None if it.icon.is_empty() || self.icons.contains_key(&it.icon) => { // no icon: its first letter on a soft square
                    gfx::fill(rt, sn(rect(cx - side / 2.0, cy - side / 2.0, side, side)), 6.0, hex("#ffffff1f", 1.0));
                    let f = if lay.short { &fonts.4 } else { &fonts.3 };
                    let letter: String = it.name.trim().chars().next().unwrap_or('?').to_string();
                    if let Some(l) = gfx::line(f, &letter, side * 2.0, f.size * 1.2, 0.0) { gfx::text(rt, &l, cx - l.width / 2.0, cy - f.size * 0.6, TEXT); }
                }
                None => {} // still loading
            }
            if !it.wins.is_empty() && !self.off("rundots") { // the short line underneath: open; wider for several windows; accent for the one in use
                let lw = crate::anim::slide(("bar.line", key), if on { 22.0 } else if it.wins.len() > 1 { 14.0 } else { 8.0 }, 0.22);
                let (lw, col) = if lay.glass.is_some() { (if it.wins.len() > 1 { 8.0 } else { 3.0 }, D2D1_COLOR_F { a: 0.6 + 0.4 * on_t, ..TEXT }) } else { (lw, crate::anim::mix(hex("#ffffff73", 1.0), acc, on_t)) }; // (Glass: a white dot)
                let r = match crate::edge() { 2 => rect(gfx::px(c.left + 1.0, k), cy - lw / 2.0, 2.0, lw), 3 => rect(gfx::px(c.right - 1.0 - 2.0, k), cy - lw / 2.0, 2.0, lw), _ => rect(cx - lw / 2.0, gfx::px(c.bottom - 1.0 - 2.0, k), lw, 2.0) }; // (at the side of the screen: up and down beside the icon)
                gfx::fill(rt, r, 2.0, col);
            }
        }
        unsafe { rt.PopAxisAlignedClip(); }
        // the music pill
        if let Some(m) = &lay.music {
            // (Glass: the name gives way to the buttons while the mouse is on the song)
            let over = if lay.glass.is_none() || lay.tall { 1.0 } else { crate::anim::to(("bar.song", self.monitor), if matches!(self.hover, Some(Hit::Music | Hit::Prev | Hit::Toggle | Hit::Next)) { 1.0 } else { 0.0 }, 0.15) };
            if let (Some(r), Some(b)) = (m.art, &self.cover_pill) { let r = sn(r); gfx::draw_rounded(rt, b, r, if lay.glass.is_some() { round(&r) } else { 5.0 }); }
            if let Some(t) = &m.title { words(t, m.tx, m.ty, D2D1_COLOR_F { a: if lay.glass.is_some() { 1.0 - over } else { 1.0 }, ..TEXT }); }
            if let Some(a) = &m.artist { words(a, m.tx, m.ty + 13.8, DIM); }
            for (i, (b, hit)) in m.btns.iter().zip([Hit::Prev, Hit::Toggle, Hit::Next]).enumerate() {
                gfx::fill(rt, sn(*b), 7.0, D2D1_COLOR_F { a: HOVER.a * self.fade(hit), ..HOVER });
                let d = [PREV, if m.playing { PAUSE } else { PLAY }, NEXT][i];
                rim(D2D1_COLOR_F { a: over, ..TEXT }, &|x, y, c| gfx::svg(rt, d, gfx::px(b.left + 6.0, k) + x, gfx::px(b.top + 6.0, k) + y, 14.0, c));
            }
        }
        // no network: Wi-Fi's three arcs and dot, crossed out, faint
        if let Some(n) = lay.net {
            let c = hex("#ffffffa6", 1.0);
            rim(c, &|x, y, c| gfx::svg_stroke(rt, WIFI_OFF, gfx::px(n.left + 4.0, k) + x, gfx::px(n.top + 4.0, k) + y, 16.0, 2.0, c));
            gfx::circle(rt, n.left + 4.0 + 16.0 * 12.0 / 24.0, n.top + 4.0 + 16.0 * 19.0 / 24.0, 1.4, c);
        }
        // "^": the background programs, as Windows' own taskbar has it
        if lay.tray.right > lay.tray.left {
            gfx::fill(rt, sn(lay.tray), 7.0, D2D1_COLOR_F { a: HOVER.a * self.fade(Hit::Tray), ..HOVER });
            rim(TEXT, &|x, y, c| gfx::svg_stroke(rt, ["M6 15l6-6 6 6", "M6 9l6 6 6-6", "M9 6l6 6-6 6", "M15 6l-6 6 6 6"][crate::edge() as usize], // (points to where it opens)
                 gfx::px(lay.tray.left + 6.0, k) + x, gfx::px(lay.tray.top + 6.0, k) + y, 14.0, 2.0, c));
        }
        // the clock: the time, the date under it, and a small dot in the accent while notifications wait (only if Windows lets duskscape. read them)
        gfx::fill(rt, sn(lay.clock), 7.0, D2D1_COLOR_F { a: HOVER.a * self.fade(Hit::Clock), ..HOVER });
        let cm = (lay.clock.top + lay.clock.bottom) / 2.0;
        let th = 13.8 + if lay.date.is_some() { 12.65 } else { 0.0 };
        let tx = |l: &Line| if lay.tall { (lay.clock.left + lay.clock.right - l.width) / 2.0 } else { lay.clock.right - 8.0 - l.width };
        if let Some(l) = &lay.time { words(l, tx(l), cm - th / 2.0, TEXT); }
        if let Some(l) = &lay.date { words(l, tx(l), cm - th / 2.0 + 13.8, if lay.glass.is_some() { D2D1_COLOR_F { a: 0.85, ..TEXT } } else { DIM }); }
        if crate::nnotify::count() > 0 && lay.time.is_some() && !self.off("dot") { gfx::circle(rt, if lay.tall { lay.clock.right - 5.0 } else { lay.clock.left + 3.0 }, lay.clock.top + if lay.tall { 5.0 } else { 6.0 }, 2.5, acc); }
    }
}

fn round(r: &D2D_RECT_F) -> f32 { (r.right - r.left).min(r.bottom - r.top) / 2.0 } // the corners of a box with fully round ends
struct Lay { w: f32, h: f32, tall: bool, short: bool, bh: f32, logo: D2D_RECT_F, find: D2D_RECT_F, logo_line: Option<Line>, logo_size: f32, cells: Vec<D2D_RECT_F>, wins: D2D_RECT_F, net: Option<D2D_RECT_F>, tray: D2D_RECT_F, clock: D2D_RECT_F, time: Option<Line>, date: Option<Line>, music: Option<MusicLay>, glass: Option<(D2D_RECT_F, Option<D2D_RECT_F>)> } // (glass: the floating bar, and the box round the clock's end)
impl Lay {
    fn along(&self, x: f32, y: f32) -> f32 { if self.tall { y } else { x } } // a place along the bar (tall: at the left or right of the screen, its parts one under the other)
    fn ends(&self, r: &D2D_RECT_F) -> (f32, f32) { if self.tall { (r.top, r.bottom) } else { (r.left, r.right) } }
    fn under(&self, at: f32, c: &D2D_RECT_F) -> f32 { let (a, b) = self.glass.map_or((0.0, if self.tall { self.h } else { self.w }), |g| { let e = self.ends(&g.0); (e.0 + 4.0, e.1 - 4.0) }); let (s, e) = self.ends(c); at.min(b - (e - s)).max(a) } // where a dragged icon is drawn: at `at`, but on the bar
    fn middle(&self, i: usize) -> i32 { let (a, b) = self.ends(&self.cells[i]); ((a + b) / 2.0).round() as i32 }
}
struct MusicLay { area: D2D_RECT_F, art: Option<D2D_RECT_F>, tx: f32, ty: f32, title: Option<Line>, artist: Option<Line>, btns: [D2D_RECT_F; 3], playing: bool }

// A borderless window for each of duskscape.'s windows (main screen, taskbar, backdrop, preview strip), with the window rules.
// show: false = never put on screen (the snapshot check); it is still sized on its monitor, so it gets that scale.
pub fn native_window(target: &EventLoopWindowTarget<Msg>, title: &str, r: crate::Rect, kind: crate::Kind, show: bool) -> (Window, isize) {
    // made at its final place and size, and known by its own handle (finding it by its title could miss and leave an
    // empty 800x600 window on the screen); the main screen carries duskscape.'s icon (Alt+Tab)
    let icon = (kind == crate::Kind::Main).then(|| tao::window::Icon::from_rgba(include_bytes!("../icon.rgba").to_vec(), 64, 64).ok()).flatten();
    let window = WindowBuilder::new().with_title(title).with_window_icon(icon.clone()).with_taskbar_icon(icon) // (the small one and the big one: with only the small, Windows' taskbar showed a plain window)
        .with_decorations(false).with_resizable(false).with_background_color(crate::DARK)
        .with_position(tao::dpi::PhysicalPosition::new(r.l, r.t)).with_inner_size(tao::dpi::PhysicalSize::new((r.r - r.l).max(1) as u32, (r.b - r.t).max(1) as u32))
        .with_skip_taskbar(kind != crate::Kind::Main).with_visible(false).build(target).expect("could not create a window");
    let hwnd = { use tao::platform::windows::WindowExtWindows; window.hwnd() as isize };
    unsafe { crate::SetWindowSubclass(hwnd, crate::window_rules, 1, kind as usize) };
    // shown without taking focus: tao's set_visible is SW_SHOW, which made a backdrop rebuilt mid-game (a resolution change)
    // the active window, so the game let go of the mouse and it slid onto the other monitor
    if show { crate::place(hwnd, r, kind); unsafe { crate::SetWindowPos(hwnd, 0, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0040) }; } // no size, move, order change | no focus | show
    else { unsafe { crate::SetWindowPos(hwnd, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x0010 | 0x0080) }; }
    (window, hwnd)
}
// A list setting as JSON text with one id put in (on) or taken out, whatever it held before.
fn list_with(list: &J, id: &str, on: bool) -> String {
    let mut ids: Vec<&str> = list.arr().iter().map(|e| e.str()).filter(|e| *e != id).collect();
    if on { ids.push(id); }
    format!("[{}]", ids.iter().map(|e| crate::json_text(e)).collect::<Vec<_>>().join(","))
}
// CSS "ease": cubic-bezier(.25, .1, .25, 1)
pub fn ease(t: f32) -> f32 { if crate::anim::mode_name() == "aniv2" { crate::anim::ease(t) } else { crate::anim::bezier(0.25, 0.1, 0.25, 1.0, t) } }

// Does a window running `win` belong to the pin for `exe`? The same program file, run from the pin's own folder or one
// inside it (Discord runs from Discord\app-1.0.x\Discord.exe). Only the file name counted before, so Tor Browser,
// whose program is also called firefox.exe, landed on the Firefox pin. A pin with no folder still goes by name alone.
fn pin_has(exe: &str, win: &str) -> bool {
    let last = |p: &str| p.rfind('\\').map_or(0, |i| i + 1);
    if exe.is_ascii() && win.is_ascii() && !exe[last(exe)..].eq_ignore_ascii_case(&win[last(win)..]) { return false; } // (another program, as nearly always: said without copying either path, at every paint)
    let (exe, win) = (exe.to_lowercase(), win.to_lowercase());
    let (dir, file) = exe.rsplit_once('\\').unwrap_or(("", exe.as_str()));
    let dir = dir.rsplit_once('\\').filter(|d| d.1.starts_with("app-")).map_or(dir, |d| d.0); // (pinned while it ran from app-1.0.9: app-1.0.10 is that program too)
    let wfile = win.rsplit('\\').next().unwrap_or("");
    wfile == file && (dir.is_empty() || win.starts_with(&format!("{dir}\\")))
}
#[cfg(test)]
mod pin_tests {
    #[test]
    fn every_icon_has_a_name_of_its_own() {
        let it = |name: &str, icon: &str| super::Item { pin: None, name: name.into(), icon: icon.into(), wins: vec![] };
        let k = super::icon_keys(&[it("Files", "pin:0"), it("a.txt - Notepad", "exe:n"), it("b.txt - Notepad", "exe:n"), it("Files", "pin:1")]);
        assert_eq!(k.iter().collect::<std::collections::HashSet<_>>().len(), 4);
        assert_eq!(k[0].0, "Files"); // (a pin dragged elsewhere keeps its name, so it does not glide from another pin's place)
    }
    #[test]
    fn same_program_elsewhere_is_not_the_pin() {
        assert!(super::pin_has(r"C:\Program Files\Mozilla Firefox\firefox.exe", r"C:\Program Files\Mozilla Firefox\firefox.exe"));
        assert!(!super::pin_has(r"C:\Program Files\Mozilla Firefox\firefox.exe", r"D:\Tor Browser\Browser\firefox.exe"));
        assert!(super::pin_has(r"C:\Users\a\AppData\Local\Discord\Discord.exe", r"C:\Users\a\AppData\Local\Discord\app-1.0.9\Discord.exe"));
        assert!(super::pin_has(r"C:\Users\a\AppData\Local\Discord\app-1.0.9\Discord.exe", r"C:\Users\a\AppData\Local\Discord\app-1.0.10\Discord.exe"));
        assert!(super::pin_has("explorer.exe", r"C:\Windows\explorer.exe"));
        assert!(super::pin_has(r"C:\Windows\Explorer.EXE", r"c:\windows\explorer.exe") && !super::pin_has("a.exe", r"C:\b.exe") && !super::pin_has("a.exe", ""));
        assert!(super::pin_has(r"C:\É\É.exe", r"C:\é\é.exe")); // (other letters still take the long way)
    }
    #[test]
    fn a_dragged_icon_changes_places_half_way() {
        assert_eq!([-90.0, 0.0, 22.0, 24.0, 46.0, 70.0].map(|x| super::slot_at(x, 46.0)), [0, 0, 0, 1, 1, 2]);
    }
    #[test]
    fn pins_and_open_programs_mix() {
        let row = |o: &[(usize, char)]| super::mixed(vec!['1', '2', '3'], o.to_vec()).into_iter().collect::<String>();
        assert_eq!(row(&[]), "123"); assert_eq!(row(&[(usize::MAX, 'a'), (usize::MAX, 'b')]), "123ab");
        assert_eq!(row(&[(0, 'a'), (1, 'b'), (1, 'c'), (usize::MAX, 'd')]), "a1bc23d");
        assert_eq!(super::mixed(vec!['1'], vec![(2, 'a')]), ['1', 'a']); // (two pins were taken off since)
    }
    #[test]
    fn dragged_programs_keep_their_order_and_new_ones_go_last() {
        let s = |l: &[&str]| l.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        let mut order = s(&["new", "a", "b", "c"]);
        super::in_moved_order(&mut order, &s(&["c", "shut", "a", "b"]));
        assert_eq!(order, s(&["c", "a", "b", "new"]));
    }
    #[test]
    fn a_part_is_hidden_once_and_shown_again() {
        let l = crate::json::J::parse(r#"["date","clock"]"#);
        assert_eq!(super::list_with(&l, "clock", true), r#"["date","clock"]"#);
        assert_eq!(super::list_with(&l, "clock", false), r#"["date"]"#);
        assert_eq!(super::list_with(&crate::json::J::Null, "tray", true), r#"["tray"]"#);
    }
}
