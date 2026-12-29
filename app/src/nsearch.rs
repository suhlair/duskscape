// ---- perch2's search, drawn natively (was pages\main\js\search.js and css\search.css: the pull-out panel) ----
// The panel down the left: Apps / Settings at the top, the search box, then either every app A-Z (each with "+ Add" to
// put it on Home) or, once something is typed, the hub's results grouped (apps, Windows settings, files and folders)
// with a panel for the picked one: its big icon, where it is, and what can be done with it. The hub does the searching
// (GET /search, /apps; POST /result, /pin); this draws it and takes the mouse and the keys while it is open.
// The Settings tab is nsettings.rs, drawn in the same panel.
use crate::gfx::{self, hex, rect, rgba, Font, Line};
use crate::json::J;
use crate::ncontrols::{Did, Mouse, TextField};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

pub const TOOL: &str = "M9 3 7.8 7.8 3 9l4.8 1.2L9 15l1.2-4.8L15 9l-4.8-1.2zm8 9-1 3-3 1 3 1 1 3 1-3 3-1-3-1z";   // (core.js ICON.tool)
pub const LENS_C: &str = "M4.5 11a6.5 6.5 0 1 0 13 0a6.5 6.5 0 1 0 -13 0"; pub const LENS_H: &str = "m16 16 4 4"; // (also the Games page's search)
const MENU: &str = "M4 7h16M4 12h16M4 17h10";
const HELP: &str = "Every app on this PC. Click a name to open it; point at one for \u{201c}\u{ff0b} Add\u{201d} to put it on the main screen. Type to search everything.";
const PLACEHOLDER: &str = "Search apps, settings, files and folders\u{2026}";
// The power row under the list, and the same five as results when typed: the hub's own fixed command (POST /power/<id>,
// hub\system.js), its name, icon, what its second click says ("": it acts at once), the message, and the words that find it.
// Restart, Shut down and Sign out need a second click within 3s (as Home's power menu does).
struct Power { id: &'static str, name: &'static str, icon: &'static str, again: &'static str, toast: &'static str, words: &'static [&'static str] }
const POWERS: [Power; 5] = [
    Power { id: "sleep", name: "Sleep", icon: "M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z", again: "", toast: "Going to sleep\u{2026}", words: &["sleep"] },
    Power { id: "restart", name: "Restart", icon: "M21 5v5h-5M19.4 14.5a8 8 0 1 1-1.9-8.3L21 10", again: "Click again to restart", toast: "Restarting\u{2026}", words: &["restart", "reboot"] },
    Power { id: "shutdown", name: "Shut down", icon: "M12 3v9M6.3 6.8a8 8 0 1 0 11.4 0", again: "Click again to shut down", toast: "Shutting down\u{2026}", words: &["shut down", "shutdown", "power off", "turn off"] },
    Power { id: "lock", name: "Lock", icon: "M6 11h12v9H6zM8.5 11V8a3.500 3.500 0 0 1 7 0v3", again: "", toast: "Locking\u{2026}", words: &["lock"] },
    Power { id: "signout", name: "Sign out", icon: "M10 4H6a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h4M15 8l4 4-4 4M19 12H10", again: "Click again to sign out", toast: "Signing out\u{2026}", words: &["sign out", "signout", "log out", "logout", "log off"] },
];
const POW_H: f32 = 50.0;
// which of them something typed finds (three letters or more), and whether it is the whole word: only then does it go
// first, so Enter on "sle" never puts the PC to sleep instead of opening an app
fn power_found(q: &str) -> Vec<(usize, bool)> {
    let q = q.trim().to_lowercase();
    if q.len() < 3 { return vec![]; }
    POWERS.iter().enumerate().filter(|(_, p)| p.words.iter().any(|w| w.starts_with(&q))).map(|(i, p)| (i, p.words.contains(&q.as_str()))).collect()
}
// the A-Z list's heading for an app: its first letter without its accent (Windows sorts Élan among the E's), or #
fn heading(name: &str) -> char {
    let c = name.chars().flat_map(char::to_lowercase).next().unwrap_or('#');
    match c {
        'a'..='z' => c.to_ascii_uppercase(),
        'à'..='å' | 'ą' | 'ă' => 'A', 'ç' | 'ć' | 'č' => 'C', 'è'..='ë' | 'ę' | 'ě' => 'E', 'ğ' => 'G', 'ì'..='ï' | 'ı' => 'I', 'ł' => 'L', 'ñ' | 'ń' => 'N',
        'ò'..='ö' | 'ø' | 'ő' => 'O', 'ř' => 'R', 'ś' | 'š' | 'ş' | 'ș' => 'S', 'ț' => 'T', 'ù'..='ü' | 'ů' | 'ű' => 'U', 'ý' | 'ÿ' => 'Y', 'ź' | 'ż' | 'ž' => 'Z',
        _ => '#',
    }
}

// what the caller (nhome.rs) does after an event
pub enum Action {
    Redraw,
    Ask(String, String, bool),   // (what, hub path, post): a hub request; the answer comes back through on_net(what)
    Close { pin: bool },         // shut; pin: duskscape. may drop back behind other windows (closed by Esc or by opening something)
    Opened(String),              // something is opening: the toast says so, and the panel shuts
    Send(String, String, String),   // (what, hub path, body): a POST with a body (Settings saving); the answer as for Ask
    Home(String),                // a job for the native Home (nhome.rs job): "settings:NAME" (that setting on the Settings page), "setup", "scan:big|dupes:WHERE:NAME"
    Toast(String),               // the message at the bottom
    AppsTab,                     // (Settings: "+ Add an app": over to the Apps tab)
    Dialog(String, String),      // one of Windows' pickers: "accent", "bg" (with the colour now), "wallpaper", "export" or "theme" (Settings); for
                                 // any page: "color:WHAT" (the colour now), "file:WHAT" (the filter), "folder:WHAT" (the folder now): the pick comes back to on_net(WHAT)
    EditLook,                    // (Settings: Edit look) the editor opens over Home (neditor.rs)
    Menu(String, Vec<String>),   // (WHAT, lines): a drop-down's list as duskscape.'s menu at the mouse (ncontrols DropDown::labels); the line picked comes back to on_net(WHAT) as its number
}
#[derive(Clone, Copy, PartialEq)]
enum Spot { Clip(usize), Tabs(usize), Menu, Box, App(usize), Pin(usize), Res(usize), Act(usize), Pow(usize), List, Panel }

pub struct Search {
    pub open: bool,
    q: TextField,                      // what is typed (ncontrols.rs: caret, selection, the clipboard)
    apps: Vec<String>,                 // every app, A-Z (the hub's /apps)
    sid: f64, results: Vec<J>, sel: usize, seq: u64, asked_at: Option<Instant>, enter: Option<bool>, // enter: pressed while the answer was still coming (true: with Ctrl+Shift), done when it is in
    scroll: f32, scroll_max: f32,
    fonts: Option<Fonts>,
    icons: gfx::IconCache,
    spots: Vec<(D2D_RECT_F, Spot)>, pub mouse: Option<(f32, f32)>, off: (f32, f32), down: Option<Spot>, // (off: how far the panel is moved from the top left, layout Edge)
    caret_at: Instant, pub caret_on: bool,
    shadow: Option<((u32, u32), Option<(ID2D1Bitmap, f32)>)>,
    pub tab: usize,                    // 0: Apps, 2: Clipboard
    demo: bool, csel: usize,           // (the snapshot check: tab shown without the extra; the picked clipboard item)
    sure: Option<(usize, Instant)>,    // a power button waiting for its second click (3s): which of POWERS
    clip: Vec<String>,                 // the clipboard list as last drawn (one copy per draw)
    last_hv: Option<Spot>, last_q: String, // what the mouse was over at the last move; the trimmed query last asked (same again: keep the results and scroll)
    reveal: bool,                      // an arrow key moved the highlight: the next draw scrolls it into view
}
struct Fonts { q: Font, tab: Font, help: Font, row: Font, head: Font, letter: Font, sub: Font, pin: Font, big: Font, btn: Font, btn_b: Font, path: Font, small: Font }
use crate::gfx::lu;

impl Search {
    pub fn new() -> Search {
        Search { open: false, q: TextField::new(PLACEHOLDER), apps: vec![], sid: 0.0, results: vec![], sel: 0, seq: 0, asked_at: None, enter: None, scroll: 0.0, scroll_max: 0.0,
            fonts: None, icons: gfx::IconCache::default(), spots: vec![], mouse: None, off: (0.0, 0.0), down: None, caret_at: Instant::now(), caret_on: true, shadow: None, tab: 0, demo: false, csel: 0, sure: None, clip: vec![], last_hv: None, last_q: String::new(), reveal: false }
    }
    // None when DirectWrite can't make a font: the caller skips the frame
    fn fonts(&mut self) -> Option<&Fonts> {
        if gfx::fonts_stale("search", 0) { self.fonts = None; }   // (Edit look's "one font for everything")
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |w, s| gfx::font(t, w, s);
            self.fonts = (|| Some(Fonts { q: f(400, 17.0)?, tab: f(500, 15.0)?, help: f(400, 13.0)?, row: f(400, 16.0)?, head: f(600, 11.0)?, letter: f(600, 12.0)?, sub: f(400, 12.0)?,
                pin: f(600, 12.0)?, big: f(700, 18.0)?, btn: f(400, 16.0)?, btn_b: f(600, 16.0)?, path: f(400, 12.0)?, small: f(400, 13.333)? }))();
        }
        self.fonts.as_ref()
    }
    pub fn rest(&mut self) { if !self.open { self.icons.forget(); } } // (shut: its results' icons and big previews leave the graphics card; their files stay, so opening it asks for nothing. Its shadow is small, and slow to make: kept)
    pub fn forget(&mut self) { self.icons.forget(); self.shadow = None; }   // (a new drawing surface: pictures are made again)
    // open it (the menu button, the Windows key, a letter typed on Home: `first`)
    pub fn show(&mut self, first: &str) -> Vec<Action> {
        self.open = true; self.tab = 0; self.q.set(first); self.scroll = 0.0; self.caret_at = Instant::now(); self.sure = None; self.results.clear(); self.asked_at = None; self.enter = None; self.last_q.clear(); // (old results must not answer an Enter)
        let mut out = vec![Action::Ask("s:warm".into(), "/search/warm".into(), true), Action::Redraw];
        out.push(Action::Ask("s:apps".into(), "/apps".into(), false)); // (every time: the hub's list moves when apps come and go, and the A-Z list sends positions)
        if !self.q.value.is_empty() { out.push(self.ask_search()); }
        out
    }
    fn clip_on(&self, s: &J) -> bool { self.demo || s.get("extras").has_str("cliptools") }
    fn shot_on(&self, s: &J) -> bool { self.demo || s.get("extras").has_str("screenshot") } // (the same extra as Home's Screenshot button)
    // the snapshot check: open on the Clipboard tab with sample items
    pub fn demo_clip(&mut self) { self.demo = true; self.tab = 2; crate::nclip::demo(); }
    // ...or with a power button as after its first click ("restart"): nothing is sent
    pub fn demo_sure(&mut self, id: &str) { self.sure = POWERS.iter().position(|p| p.id == id).map(|i| (i, Instant::now())); }
    // A power button or result picked. Restart, Shut down and Sign out only on a second click within 3s, and not within
    // half a second of the first (a double-click, a key held down).
    fn power(&mut self, i: usize) -> Vec<Action> {
        let Some(p) = POWERS.get(i) else { return vec![] };
        if !p.again.is_empty() {
            match gfx::confirm(&mut self.sure, i, 3.0) { 0 => return vec![], 1 => return vec![Action::Redraw], _ => {} }
        }
        self.sure = None; self.open = false;
        vec![Action::Ask("s:sent".into(), format!("/power/{}", p.id), true), Action::Opened(p.toast.into())]
    }
    // the second click did not come in time: true when the panel has to be drawn again
    pub fn tick(&mut self) -> bool { let late = self.sure.is_some_and(|s| s.1.elapsed().as_secs_f32() >= 3.0); if late { self.sure = None; } late && self.open }
    fn ask_search(&mut self) -> Action { self.enter = None; self.seq += 1; self.asked_at = Some(Instant::now()); self.last_q = self.q.value.trim().to_string(); Action::Ask(format!("s:q:{}", self.seq), format!("/search?q={}", crate::net::enc(self.q.value.trim())), false) }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) -> Vec<Action> {
        let j = || J::parse(&String::from_utf8_lossy(&body));
        if what == "s:apps" { let apps: Vec<String> = j().arr().iter().map(|a| a.str().to_string()).collect(); if !apps.is_empty() { self.apps = apps; } return vec![Action::Redraw]; }
        if let Some(n) = what.strip_prefix("s:q:") {
            if n.parse::<u64>().ok() != Some(self.seq) || self.q.value.trim().is_empty() { return vec![]; }   // an answer to something typed before: ignored
            let r = j(); self.sid = r.get("sid").num(); self.results = r.get("results").arr().to_vec(); self.sel = 0; self.scroll = 0.0; self.asked_at = None;
            // "shut down", "restart", "sleep", "lock", "sign out" typed: the power buttons as results too (made here, the hub is not asked)
            for (i, whole) in power_found(&self.q.value).into_iter().rev() {
                let r = J::Obj(vec![("group".into(), J::Str("power".into())), ("name".into(), J::Str(POWERS[i].name.into())), ("sub".into(), J::Str("Power".into())), ("pow".into(), J::Num(i as f64))]);
                if whole { self.results.insert(0, r); } else { self.results.push(r); }
            }
            // duskscape.'s own settings with that name: opened on the Settings page
            if self.q.value.trim().chars().count() >= 3 { for (name, page) in crate::npages::Pages::finds(&J::Null, self.q.value.trim()).into_iter().take(4) {
                self.results.push(J::Obj(vec![("group".into(), J::Str("own".into())), ("name".into(), J::Str(name.into())), ("sub".into(), J::Str(page.into()))]));
            } }
            let mut a = vec![Action::Redraw];
            if let Some(admin) = self.enter.take().filter(|_| self.open && self.tab == 0) { a.extend(self.enter(admin)); }
            return a;
        }
        if let Some(k) = what.strip_prefix("s:icon:") { return if self.icons.on_net(k, body) { vec![Action::Redraw] } else { vec![] }; } // (empty = not ready yet: the next draw asks again, so the icon isn't blank for good)
        vec![]
    }
    fn icon(&mut self, rt: &ID2D1RenderTarget, key: String, path: String, out: &mut Vec<Action>) -> Option<ID2D1Bitmap> {
        self.icons.get(rt, &key, None, 1.0, out, || Action::Ask(format!("s:icon:{key}"), path, false))
    }
    fn result_icon(&mut self, rt: &ID2D1RenderTarget, i: usize, big: bool, out: &mut Vec<Action>) -> Option<ID2D1Bitmap> {
        let n = self.results.get(i)?.get("i").num();
        // cached by what it is (group, name, path: apps have no path), not by sid/n, so a new keystroke keeps the icons it already has; asked for by sid/n
        let r = &self.results[i];
        let key = format!("{}|{}|{}{}", r.get("group").str(), r.get("name").str(), r.get("path").str(), if big { "|big" } else { "" });
        let path = format!("/resulticon/{}/{}{}", self.sid, n, if big { "/big" } else { "" });
        if self.icons.len() > 300 { self.icons.clear(); }   // (a long session of searches: start over)
        self.icon(rt, key, path, out)
    }

    // ---- drawing (search.css): over everything; returns hub requests for icons not here yet ----
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, bottom_pad: f32, bg: D2D1_COLOR_F, acc: D2D1_COLOR_F, s: &J) -> Vec<Action> {
        self.off = (0.0, 0.0); if !crate::nhome::panels(s) { return self.draw_in(rt, w, h, bottom_pad, bg, acc, s, false); }
        // layout Edge: the same panel, lower, standing on the bottom in the middle. Drawn as ever, moved there; the mouse is moved back (`at`)
        let (k, room) = (gfx::scale_of(rt), h - bottom_pad); let ph = (room * 0.74).clamp(480.0, 800.0).min(room - 40.0);
        self.off = (gfx::px((w - self.wide_now(w)) / 2.0 - 3.0, k), gfx::px(room - ph, k));
        let mut old = gfx::Matrix3x2::identity();
        unsafe { rt.GetTransform(&mut old); rt.SetTransform(&(gfx::Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: self.off.0, M32: self.off.1 } * old)); }
        let out = self.draw_in(rt, w, ph + 12.0, 0.0, bg, acc, s, true);
        self.spots.push((rect(16.0 - self.off.0, 12.0 - self.off.1, 44.0, 44.0), Spot::Menu)); // (Home's own menu button shuts it too, as in the other layouts)
        unsafe { rt.SetTransform(&old); } out
    }
    fn wide_now(&self, w: f32) -> f32 { if self.tab == 0 && !self.q.value.trim().is_empty() { 880.0f32.min(w - 6.0) } else { 469.0 } }
    fn at(&self) -> Option<(f32, f32)> { self.mouse.map(|(x, y)| (x - self.off.0, y - self.off.1)) } // the mouse, from the panel's own corner
    #[allow(clippy::too_many_arguments)]
    fn draw_in(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, bottom_pad: f32, bg: D2D1_COLOR_F, acc: D2D1_COLOR_F, s: &J, low: bool) -> Vec<Action> {
        let mut out = vec![];
        let k = gfx::scale_of(rt);
        self.spots.clear();
        let wide = self.tab == 0 && !self.q.value.trim().is_empty();
        let dw = self.wide_now(w);
        let (dx, dy, dh) = (3.0, -1.0, h - 12.0 - bottom_pad + 1.0);
        let panel = rect(dx, dy, dw, dh);
        // its shadow (34px -24px 64px -30px .65: to the right and up, gone before the taskbar)
        let key = ((dw * k) as u32, (dh * k) as u32);
        if !low && self.shadow.as_ref().map_or(true, |s| s.0 != key) {
            let (sw, sh) = (((dw - 60.0) * k).max(1.0) as u32, ((dh - 60.0) * k).max(1.0) as u32);
            self.shadow = Some((key, gfx::soft_shadow(rt, sw, sh, 0.0, 64.0 * k, rgba(0, 0, 0, 0.65), k)));
        }
        if let (Some((_, Some((b, pad)))), false) = (&self.shadow, low) { gfx::draw(rt, b, rect(dx + 30.0 + 34.0 - pad, dy + 30.0 - 24.0 - pad, dw - 60.0 + 2.0 * pad, dh - 60.0 + 2.0 * pad), 1.0); }
        // the panel: near-solid dark glass (color-mix(var(--bg) 70%, #000000f2)), a faint edge, round at the bottom
        let fill = D2D1_COLOR_F { r: bg.r * 0.711, g: bg.g * 0.711, b: bg.b * 0.711, a: 0.985 };
        // (Edit look > Side menu: its background, edge and roundness; neditor.rs)
        let st = crate::neditor::Sty::of(s.get("styles"), "menu", "");
        let rad = st.rad(22.0);
        if low { // (Edge: round at the top, growing out of the bottom, in the panels' colour)
            let c = st.bg(crate::nhome::panel_col(s)); gfx::fill_corners(rt, panel, [rad, rad, 0.0, 0.0], c);
            gfx::fillet(rt, panel.left, panel.bottom, 22.0, -1.0, -1.0, c); gfx::fillet(rt, panel.right, panel.bottom, 22.0, 1.0, -1.0, c);
        } else {
        gfx::fill_corners(rt, panel, [0.0, 0.0, rad, rad], st.bg(fill));
        gfx::border_corners(rt, panel, [0.0, 0.0, rad, rad], st.col_of("border", hex("#ffffff14", 1.0)));
        }
        self.spots.push((panel, Spot::Panel));
        let Some(f) = self.fonts().map(|f| f as *const Fonts) else { return out };
        let f = unsafe { &*f };
        let hov = self.hover();
        // Apps / Clipboard / Screenshot: one segmented switch (Apps alone: only its name)
        let tr = rect(dx + 1.0 + 64.0, 12.0, dw - 2.0 - 64.0 - 12.0, 44.0);
                // (each tab keeps its number, Tabs(2) Clipboard and Tabs(3) Screenshot, whichever of the two is shown)
        let names: Vec<(usize, &str)> = [(0, "Apps"), (2, "Clipboard"), (3, "Screenshot")].into_iter().filter(|t| match t.0 { 2 => self.clip_on(s), 3 => self.shot_on(s), _ => true }).collect();
        if names.len() > 1 { gfx::fill(rt, tr, 12.0, hex("#ffffff0a", 1.0)); gfx::border(rt, tr, 12.0, hex("#ffffff14", 1.0)); }
        let tw = (tr.right - tr.left - 6.0 - 2.0 * (names.len() - 1) as f32) / names.len() as f32;
        for (m, &(n, name)) in names.iter().enumerate() {
            let r = rect(tr.left + 3.0 + m as f32 * (tw + 2.0), tr.top + 3.0, tw, 38.0);
            self.spots.push((r, Spot::Tabs(n)));
            if n == self.tab && n < 3 && names.len() > 1 { // (the lit box glides over from the tab before: anim.rs)
                let r = rect(crate::anim::slide("search.tab", r.left, 0.22), r.top, tw, 38.0);
                gfx::fill(rt, rect(r.left, r.top + 1.0, tw, 38.0), 9.0, rgba(0, 0, 0, 0.25)); gfx::fill(rt, r, 9.0, hex("#ffffff1a", 1.0));
            }
            if let Some(l) = gfx::line(&f.tab, name, tw, lu(21.0), 0.0) { gfx::text(rt, &l, r.left + (tw - l.width) / 2.0, r.top + (38.0 - lu(21.0)) / 2.0, if (n == self.tab && n < 3) || hov == Some(Spot::Tabs(n)) { gfx::c_text() } else { gfx::c_dim() }); }
        }
        // the menu button stays on top (it shuts the panel)
        let mb = rect(16.0, 12.0, 44.0, 44.0);
        self.spots.push((mb, Spot::Menu));
        if hov == Some(Spot::Menu) { gfx::fill(rt, mb, 12.0, hex("#ffffff12", 1.0)); }
        gfx::svg_stroke(rt, MENU, 28.0, 24.0, 20.0, 2.2, rgba(255, 255, 255, if hov == Some(Spot::Menu) { 1.0 } else { 0.65 }));
        if self.tab != 2 { self.clip.clear(); }   // (no second copy kept: switching the history off, on the Settings tab, wipes it all)
        // the Clipboard tab: the last copied texts, newest first (nclip.rs); a click or Enter puts one back
        if self.tab == 2 {
            let (cx, cw) = (dx + 1.0 + 12.0, dw - 2.0 - 24.0);
            let items = crate::nclip::items();
            self.csel = self.csel.min(items.len().saturating_sub(1));
            let mut y = 68.0;
            if let Some((l, n)) = gfx::lines(&f.help, "The last 25 texts you copied, kept in memory only. Click one to copy it again.", cw, lu(18.85), 0.0, 3) { gfx::text(rt, &l, cx, y, gfx::c_dim()); y += n as f32 * lu(18.85) + 10.0; }
            if items.is_empty() { if let Some(l) = gfx::line(&f.help, "Nothing copied yet.", cw, lu(18.85), 0.0) { gfx::text(rt, &l, cx, y, gfx::c_dim()); } }
            let list = rect(cx - 6.0, y, cw + 12.0, (dy + dh - 13.0 - y).max(0.0));
            self.spots.push((list, Spot::List));
            unsafe { rt.PushAxisAlignedClip(&list, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
            let rh = 44.0;
            self.scroll_max = (items.len() as f32 * (rh + 2.0) - list.bottom + list.top).max(0.0);
            if std::mem::take(&mut self.reveal) { let (top, lh) = (self.csel as f32 * (rh + 2.0), list.bottom - list.top); if top < self.scroll { self.scroll = top; } else if top + rh > self.scroll + lh { self.scroll = top + rh - lh; } }   // (arrow key: keep the picked row in the box)
            self.scroll = self.scroll.min(self.scroll_max);
            let at = self.scroll + crate::anim::glide("search.scroll"); // (where it is drawn: the wheel glides)
            for (i, t) in items.iter().enumerate() {
                let row = rect(cx, y + i as f32 * (rh + 2.0) - at, cw, rh);
                if row.bottom < list.top || row.top > list.bottom { continue; }
                if i == self.csel { gfx::fill(rt, row, 11.0, D2D1_COLOR_F { a: 0.22, ..acc }); } else if hov == Some(Spot::Clip(i)) { gfx::fill(rt, row, 11.0, hex("#ffffff0d", 1.0)); }
                let flat = t.chars().take(300).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");   // (a copied text can be 20000 characters: one line needs far fewer)
                if let Some(l) = gfx::line(&f.row, &flat, cw - 26.0, lu(22.4), 0.0) { gfx::text(rt, &l, row.left + 13.0, row.top + (rh - lu(22.4)) / 2.0, gfx::c_text()); }
                self.spots.push((D2D_RECT_F { top: row.top.max(list.top), bottom: row.bottom.min(list.bottom), ..row }, Spot::Clip(i)));
            }
            unsafe { rt.PopAxisAlignedClip(); }
            self.clip = items;   // clicks and keys use this very list, so a copy arriving after the draw can't shift the rows
            return out;
        }
        // the search box: always typed in (an accent edge and a soft accent ring)
        let (cx, cw) = (dx + 1.0 + 12.0, dw - 2.0 - 24.0);
        let qb = rect(cx, 68.0, cw, 55.8);
        gfx::ring_box(rt, rect(qb.left - 4.0, qb.top - 4.0, cw + 8.0, 55.8 + 8.0), 18.0, 4.0, D2D1_COLOR_F { a: 0.18, ..acc });
        gfx::fill(rt, qb, 14.0, hex("#ffffff10", 1.0)); gfx::border(rt, qb, 14.0, D2D1_COLOR_F { a: 0.7, ..acc });
        self.spots.push((qb, Spot::Box));
        gfx::svg_stroke(rt, LENS_C, qb.left + 16.0, qb.top + 17.9, 20.0, 2.2, gfx::c_dim()); gfx::svg_stroke(rt, LENS_H, qb.left + 16.0, qb.top + 17.9, 20.0, 2.2, gfx::c_dim());
        let (tx, ty) = (qb.left + 1.0 + 47.0, qb.top + 1.0 + 15.0);
        self.q.draw_text(rt, rect(tx, ty, cw - 64.0, lu(23.8)), &f.q, acc, Some(self.caret_on));
        let mut y = qb.bottom + 10.0;
        let bottom = dy + dh - 1.0 - 12.0;
        if !wide {
            if let Some((l, n)) = gfx::lines(&f.help, HELP, cw, lu(18.85), 0.0, 4) { gfx::text(rt, &l, cx, y, gfx::c_dim()); y += n as f32 * lu(18.85) + 10.0; }
        }
        // the list (A-Z, or the results), scrolled inside its box; the detail panel beside it while searching
        let (lx, lw) = (cx, if wide { cw - 340.0 - 14.0 } else { cw });
        let list = rect(lx - 6.0, y, lw + 12.0, (bottom - POW_H - 11.0 - y).max(0.0));
        self.spots.push((list, Spot::List));
        unsafe { rt.PushAxisAlignedClip(&list, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let at = self.scroll + crate::anim::glide("search.scroll"); // (where it is drawn: the wheel glides)
        let mut yy = y - at;
        let mut sel_row: Option<(f32, f32)> = None;
        let pinned: Vec<String> = s.get("pinned").arr().iter().map(|p| p.get("name").str().to_string()).collect();
        if !wide {
            let mut letter = ' ';
            let apps = std::mem::take(&mut self.apps); // (put back after the loop; nothing in it returns or reads self.apps)
            for (i, name) in apps.iter().enumerate() {
                let first = heading(name);
                if first != letter {
                    yy += if letter == ' ' { 0.0 } else { 12.0 };
                    letter = first;
                    if yy > list.top - 30.0 && yy < list.bottom { if let Some(l) = gfx::line(&f.letter, &first.to_string(), 100.0, lu(16.8), 0.72) { gfx::text(rt, &l, lx + 12.0, yy, acc); } }
                    yy += lu(16.8) + 2.0 + 2.0;
                }
                let rh = 44.4;
                if yy + rh > list.top && yy < list.bottom {
                    let row = rect(lx, yy, lw - if self.scroll_max > 0.0 { 10.0 } else { 0.0 }, rh);
                    let on_row = self.at().is_some_and(|(x, my)| x >= row.left && x < row.right && my >= row.top && my < row.bottom && my >= list.top && my < list.bottom);
                    let added = pinned.iter().any(|p| p == name);
                    let pin_t = if added { "\u{2713} Added" } else { "\u{ff0b} Add" };
                    let pl = gfx::line(&f.pin, pin_t, 200.0, lu(16.8), 0.0);
                    let pw = pl.as_ref().map_or(60.0, |l| l.width + 20.0);
                    let pr = rect(row.right - pw, yy + (rh - 30.8) / 2.0, pw, 30.8);
                    let nr = rect(row.left, yy, row.right - row.left - pw - 4.0, rh);
                    if hov == Some(Spot::App(i)) { gfx::fill(rt, nr, 11.0, hex("#ffffff0d", 1.0)); }
                    if let Some(l) = gfx::line(&f.row, name, nr.right - nr.left - 24.0, lu(22.4), 0.0) { gfx::text(rt, &l, nr.left + 13.0, yy + (rh - lu(22.4)) / 2.0, gfx::c_text()); }
                    if added || on_row {
                        if !added { gfx::fill(rt, pr, 9.0, hex(if hov == Some(Spot::Pin(i)) { "#ffffff1a" } else { "#ffffff0d" }, 1.0)); }
                        if let Some(l) = &pl { gfx::text(rt, l, pr.left + 10.0, pr.top + 7.0, if added { acc } else if hov == Some(Spot::Pin(i)) { gfx::c_text() } else { gfx::c_dim() }); }
                    }
                    let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(list.top), bottom: r.bottom.min(list.bottom), ..r };
                    self.spots.push((vis(nr), Spot::App(i)));
                    if !added { self.spots.push((vis(pr), Spot::Pin(i))); }
                }
                yy += rh + 2.0;
            }
            self.apps = apps;
        } else {
            let mut group = String::new();
            let n_res = self.results.len();
            if n_res == 0 && self.asked_at.is_none() { if let Some(l) = gfx::line(&f.help, "Nothing found.", lw, lu(18.85), 0.0) { gfx::text(rt, &l, lx, yy, gfx::c_dim()); } }
            for n in 0..n_res {
                let r = self.results[n].clone();
                let g = r.get("group").str().to_string();
                if g != group {
                    yy += if group.is_empty() { 2.0 } else { 14.0 };
                    group = g.clone();
                    let name = match g.as_str() { "app" => "APPS", "setting" => "SETTINGS", "power" => "POWER", "own" => "DUSKSCAPE. SETTINGS", _ => "FILES AND FOLDERS" };
                    if let Some(l) = gfx::line(&f.head, name, 300.0, lu(15.4), 0.99) { gfx::text(rt, &l, lx + 10.0, yy, gfx::c_dim()); }
                    yy += lu(15.4) + 4.0 + 2.0;
                }
                let rh = if g == "setting" { 40.4 } else { 44.0 };
                if n == self.sel { sel_row = Some((yy + at - y, rh)); }   // (its place in the whole list, whether or not it is on screen)
                if yy + rh > list.top && yy < list.bottom {
                    let row = rect(lx, yy, lw, rh);
                    if n == self.sel {
                        let a = 0.14 + 0.86 * 0.031; // color-mix(accent 14%, #ffffff08) mixes premultiplied, so divide by the alpha
                        gfx::fill(rt, row, 11.0, D2D1_COLOR_F { r: (acc.r * 0.14 + 0.86 * 0.031) / a, g: (acc.g * 0.14 + 0.86 * 0.031) / a, b: (acc.b * 0.14 + 0.86 * 0.031) / a, a });
                        gfx::outside(rt, row, rect(row.left + 3.0, row.top, lw, rh), [11.0; 4], || gfx::fill(rt, row, 11.0, acc));
                    } else if hov == Some(Spot::Res(n)) { gfx::fill(rt, row, 11.0, hex("#ffffff0d", 1.0)); }
                    let ix = row.left + 13.0;
                    if g == "setting" || g == "own" { gfx::svg(rt, TOOL, ix, yy + (rh - 18.0) / 2.0, 18.0, gfx::c_dim()); }
                    else if g == "power" { if let Some(p) = POWERS.get(r.get("pow").num() as usize) { gfx::svg_stroke(rt, p.icon, ix + 3.0, yy + (rh - 20.0) / 2.0, 20.0, 2.0, gfx::c_dim()); } }
                    else if let Some(b) = self.result_icon(rt, n, false, &mut out) { gfx::draw_smooth(rt, &b, rect(ix, yy + 9.0, 26.0, 26.0), 1.0); }
                    let sub = r.get("sub").str().to_string();
                    let sl = gfx::line(&f.sub, &sub, (lw - 24.0) * 0.42, lu(16.8), 0.0);
                    let sw = sl.as_ref().map_or(0.0, |l| l.width);
                    if let Some(l) = &sl { gfx::text(rt, l, row.right - 13.0 - sw, yy + (rh - lu(16.8)) / 2.0, gfx::c_dim()); }
                    let nx = ix + if g == "setting" { 18.0 } else { 26.0 } + 10.0;
                    if let Some(l) = gfx::line(&f.row, r.get("name").str(), (row.right - 13.0 - sw - 10.0 - nx).max(10.0), lu(22.4), 0.0) { gfx::text(rt, &l, nx, yy + (rh - lu(22.4)) / 2.0, gfx::c_text()); }
                    self.spots.push((D2D_RECT_F { top: row.top.max(list.top), bottom: row.bottom.min(list.bottom), ..row }, Spot::Res(n)));
                }
                yy += rh + 2.0;
            }
        }
        self.scroll_max = (yy + at - y - (list.bottom - list.top)).max(0.0);
        self.scroll = self.scroll.min(self.scroll_max);
        unsafe { rt.PopAxisAlignedClip(); }
        if std::mem::take(&mut self.reveal) { // an arrow key moved the highlight: scroll it into the box and draw once more
            if let Some((top, rh)) = sel_row {
                let lh = list.bottom - list.top;
                let to = if top < self.scroll { top } else if top + rh > self.scroll + lh { top + rh - lh } else { self.scroll };
                let to = if self.sel == 0 { 0.0 } else { to.clamp(0.0, self.scroll_max) };
                if to != self.scroll { self.scroll = to; out.push(Action::Redraw); }
            }
        }
        if self.scroll_max > 0.0 { // its thin scrollbar
            let lh2 = list.bottom - list.top; let th = (lh2 * lh2 / (lh2 + self.scroll_max)).max(18.0);
            let ty2 = list.top + (at / self.scroll_max).clamp(0.0, 1.0) * (lh2 - th);
            gfx::fill(rt, rect(list.right - 9.0, ty2 + 2.0, 6.0, th - 4.0), 3.0, hex("#ffffff24", 1.0));
        }
        // the power row under the list: quiet icons with their names; one waiting for its second click takes the whole row
        let fy = bottom - POW_H;
        gfx::fill(rt, rect(lx, fy - 6.0, lw, 1.0), 0.0, hex("#ffffff12", 1.0));
        if let Some((i, p)) = self.sure.and_then(|s| POWERS.get(s.0).map(|p| (s.0, p))) {
            let b = rect(lx, fy, lw, POW_H); let on = hov == Some(Spot::Pow(i));
            self.spots.push((b, Spot::Pow(i)));
            gfx::fill(rt, b, 11.0, hex("#e5484d", if on { 0.34 } else { 0.24 })); gfx::border(rt, b, 11.0, hex("#e5484d", 0.55));
            if let Some(l) = gfx::line(&f.tab, p.again, lw - 60.0, lu(21.0), 0.0) {
                let x = b.left + (lw - 20.0 - 10.0 - l.width) / 2.0;
                gfx::svg_stroke(rt, p.icon, x, fy + (POW_H - 20.0) / 2.0, 20.0, 2.0, gfx::c_text()); gfx::text(rt, &l, x + 30.0, fy + (POW_H - lu(21.0)) / 2.0, gfx::c_text());
            }
        } else {
            let bw = (lw - 4.0 * 4.0) / 5.0;
            for (i, p) in POWERS.iter().enumerate() {
                let b = rect(lx + i as f32 * (bw + 4.0), fy, bw, POW_H); let on = hov == Some(Spot::Pow(i));
                self.spots.push((b, Spot::Pow(i)));
                if on { gfx::fill(rt, b, 11.0, hex("#ffffff0d", 1.0)); }
                let c = if on { gfx::c_text() } else { gfx::c_dim() };
                gfx::svg_stroke(rt, p.icon, b.left + (bw - 18.0) / 2.0, fy + 7.0, 18.0, 2.0, c);
                if let Some(l) = gfx::line(&f.sub, p.name, bw, lu(16.8), 0.0) { gfx::text(rt, &l, b.left + (bw - l.width) / 2.0, fy + 28.0, c); }
            }
        }
        // the detail panel: the picked result's big icon, name, kind, where it is, and what can be done with it
        if wide && self.sel < self.results.len() {
            let r = self.results[self.sel].clone();
            let pr = rect(lx + lw + 14.0, y, 340.0, bottom - y);
            gfx::fill(rt, pr, 18.0, hex("#ffffff08", 1.0)); gfx::border(rt, pr, 18.0, hex("#ffffff10", 1.0));
            let (px0, pw0) = (pr.left + 19.0, 340.0 - 38.0);
            let mut py = pr.top + 27.0;
            if matches!(r.get("group").str(), "setting" | "own") { gfx::svg(rt, TOOL, pr.left + (340.0 - 72.0) / 2.0, py, 72.0, acc); py += 77.4 + 10.0; }
            else if r.get("group").str() == "power" { if let Some(p) = POWERS.get(r.get("pow").num() as usize) { gfx::svg_stroke(rt, p.icon, pr.left + (340.0 - 72.0) / 2.0, py, 72.0, 1.6, acc); py += 77.4 + 10.0; } }
            else if let Some(b) = self.result_icon(rt, self.sel, true, &mut out) {
                let sz = unsafe { b.GetSize() };
                // (as high as the words and buttons under it leave room for: on a low screen the last button fell off the panel)
                let under = gfx::lines(&f.big, r.get("name").str(), pw0, lu(25.2), 0.0, 3).map_or(0.0, |l| l.1 as f32 * lu(25.2)) + 10.0 + lu(18.7) + 10.0
                    + if r.get("path").str().is_empty() { 0.0 } else { gfx::lines(&f.path, r.get("path").str(), pw0 - 20.0, lu(16.8), 0.0, 4).map_or(0.0, |l| l.1 as f32 * lu(16.8)) + 26.0 } + self.actions(s).len() as f32 * 54.4;
                let room = (pr.bottom - py - 10.0 - under).clamp(48.0, 190.0);
                let sc = (pw0 / sz.width.max(1.0)).min(room / sz.height.max(1.0)).min(1.0);
                let (bw, bh) = (sz.width * sc, sz.height * sc);
                gfx::draw_smooth(rt, &b, rect(pr.left + (340.0 - bw) / 2.0, py, bw, bh), 1.0); py += bh + 10.0;
            }
            let centred = |l: &Line| pr.left + (340.0 - l.width) / 2.0;
            if let Some((l, n)) = gfx::lines(&f.big, r.get("name").str(), pw0, lu(25.2), 0.0, 3) { gfx::text(rt, &l, centred(&l).max(px0), py, gfx::c_text()); py += n as f32 * lu(25.2) + 10.0; }
            if let Some(l) = gfx::line(&f.small, r.get("sub").str(), pw0, lu(18.7), 0.0) { gfx::text(rt, &l, centred(&l), py, gfx::c_dim()); py += lu(18.7) + 10.0; }
            if !r.get("path").str().is_empty() {
                if let Some((l, n)) = gfx::lines(&f.path, r.get("path").str(), pw0 - 20.0, lu(16.8), 0.0, 4) {
                    let bh = n as f32 * lu(16.8) + 16.0;
                    gfx::fill(rt, rect(px0, py, pw0, bh), 10.0, rgba(0, 0, 0, 0.18)); gfx::text(rt, &l, px0 + 10.0, py + 8.0, gfx::c_text()); py += bh + 10.0;
                }
            }
            for (n, label) in self.actions(s).iter().enumerate() {
                let b = rect(px0, py, pw0, 44.4);
                self.spots.push((b, Spot::Act(n)));
                let on = hov == Some(Spot::Act(n));
                if n == 0 { gfx::fill(rt, b, 11.0, acc); } else { gfx::fill(rt, b, 11.0, hex(if on { "#ffffff16" } else { "#ffffff0b" }, 1.0)); gfx::border(rt, b, 11.0, hex("#ffffff12", 1.0)); }
                if let Some(l) = gfx::line(if n == 0 { &f.btn_b } else { &f.btn }, label, pw0 - 30.0, lu(22.4), 0.0) { gfx::text(rt, &l, b.left + 15.0, b.top + 11.0, gfx::c_text()); }
                py += 44.4 + 10.0;
            }
        }
        out
    }
    // what can be done with the picked result (search.js actionsFor)
    fn actions(&self, s: &J) -> Vec<&'static str> {
        let Some(r) = self.results.get(self.sel) else { return vec![] };
        if r.get("group").str() == "power" { // its one button: its name, or what the second click does
            let i = r.get("pow").num() as usize; let Some(p) = POWERS.get(i) else { return vec![] };
            return vec![if self.sure.is_some_and(|s| s.0 == i) { p.again } else { p.name }];
        }
        let mut v = vec!["Open"];
        if r.get("admin").truthy() { v.push("Run as administrator"); }
        if r.get("where").truthy() { v.push("Open file location"); }
        if r.get("appIndex") != &J::Null && !s.get("pinned").arr().iter().any(|p| p.get("name").str() == r.get("name").str()) { v.push("Add to main screen"); }
        v
    }
    fn hover(&self) -> Option<Spot> { let (x, y) = self.at()?; self.spots.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|s| s.1) }
    // the cursor blinks, from the last key (solid while typing)
    pub fn blink(&self) -> bool { self.caret_at.elapsed().as_millis() / 530 % 2 == 0 }
    pub fn hand_cursor(&self) -> bool {
        matches!(self.hover(), Some(Spot::Tabs(_) | Spot::Clip(_) | Spot::Menu | Spot::App(_) | Spot::Pin(_) | Spot::Res(_) | Spot::Act(_) | Spot::Pow(_)))
    }

    // ---- the mouse ----
    pub fn mouse_move(&mut self) -> Vec<Action> {
        let dragging = self.q.dragging();
        if let (true, Some((x, y))) = (dragging, self.at()) { self.q.on_mouse(Mouse::Drag, x, y, false); self.caret_at = Instant::now(); } // (selecting across the search box)
        let h = self.hover(); let changed = h != self.last_hv; self.last_hv = h;
        if changed { if let Some(Spot::Res(n)) = h { self.sel = n; } if let Some(Spot::Clip(n)) = h { self.csel = n; } } // pointing at a result picks it (search.js onmouseenter); only on arriving, or a small move took the arrow keys' pick back unseen
        if dragging || changed { vec![Action::Redraw] } else { vec![] }
    }
    pub fn wheel(&mut self, dy: f32) -> Vec<Action> {
        let to = (self.scroll - dy).clamp(0.0, self.scroll_max);
        if to != self.scroll { crate::anim::nudge("search.scroll", self.scroll - to); self.scroll = to; return vec![Action::Redraw]; } vec![]
    }
    pub fn press(&mut self, shift: bool) {
        self.down = self.hover();
        if let (Some(Spot::Box), Some((x, y))) = (self.down, self.at()) { self.q.on_mouse(Mouse::Down, x, y, shift); self.caret_at = Instant::now(); } // the caret where it was pressed
    }
    // a click (press and release on the same thing); outside the panel it shuts, staying in front
    pub fn release(&mut self, s: &J) -> Vec<Action> {
        let at = self.hover(); let down = self.down.take();
        self.q.on_mouse(Mouse::Up, 0.0, 0.0, false);
        if at != down { return vec![]; }
        match at {
            None => { self.open = false; vec![Action::Close { pin: false }] }
            Some(Spot::Menu) => { self.open = false; vec![Action::Close { pin: true }] }
            Some(Spot::Tabs(3)) => { crate::nclip::screenshot(); self.open = false; vec![Action::Close { pin: true }] } // (no message: it would be in the picture)
            Some(Spot::Tabs(n)) if self.tab != n => { self.tab = n; self.scroll = 0.0; self.csel = 0; self.caret_at = Instant::now(); vec![Action::Redraw] }
            Some(Spot::Clip(i)) => self.copy_clip(i),
            Some(Spot::App(i)) => { let name = self.apps.get(i).cloned().unwrap_or_default(); self.open = false; vec![Action::Ask(format!("s:opened:{name}"), format!("/app/{i}"), true), Action::Opened(format!("Opening {name}\u{2026}"))] }
            Some(Spot::Pin(i)) => vec![Action::Ask("s:pinned".into(), format!("/pin/{i}"), true)],
            Some(Spot::Res(n)) => self.act(n, "open"),
            Some(Spot::Pow(i)) => self.power(i),
            Some(Spot::Act(n)) => match self.actions(s).get(n).copied() {
                Some("Run as administrator") => self.act(self.sel, "admin"),
                Some("Open file location") => self.act(self.sel, "where"),
                Some("Add to main screen") => { let Some(r) = self.results.get(self.sel) else { return vec![] }; let i = r.get("appIndex").num(); vec![Action::Ask("s:pinned".into(), format!("/pin/{i}"), true)] }
                Some(_) => self.act(self.sel, "open"),
                None => vec![],
            },
            _ => vec![],
        }
    }
    fn copy_clip(&mut self, i: usize) -> Vec<Action> {
        let Some(t) = self.clip.get(i).cloned() else { return vec![] };
        if !crate::nclip::set_text(&t) { return vec![Action::Toast("Couldn't copy, try again".into())]; }
        self.open = false; vec![Action::Opened("Copied".into())]
    }
    fn act(&mut self, n: usize, what: &str) -> Vec<Action> {
        let Some(r) = self.results.get(n) else { return vec![] };
        if r.get("group").str() == "power" { return self.power(r.get("pow").num() as usize); }
        if r.get("group").str() == "own" { let name = r.get("name").str().to_string(); self.open = false; return vec![Action::Home(format!("settings:{name}"))]; }
        let msg = match what { "where" => "Showing where it is\u{2026}".to_string(), "admin" => "Asking Windows for permission\u{2026}".to_string(), _ => format!("Opening {}\u{2026}", r.get("name").str()) };
        let path = format!("/result/{}/{}/{what}", self.sid, r.get("i").num());
        let tag = format!("s:opened:{}", r.get("name").str());
        self.open = false;
        vec![Action::Ask(tag, path, true), Action::Opened(msg)]
    }

    fn enter(&mut self, admin: bool) -> Vec<Action> {
        let admin = admin && self.results.get(self.sel).is_some_and(|r| r.get("admin").truthy());
        self.act(self.sel, if admin { "admin" } else { "open" })
    }

    // ---- the keys: typed into the box; the arrows pick a result, Enter opens it, Esc shuts ----
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool) -> Vec<Action> {
        self.caret_at = Instant::now();
        if self.tab == 2 {
            let n = self.clip.len();
            match key {
                "Escape" => { self.open = false; return vec![Action::Close { pin: true }]; }
                "Enter" => return self.copy_clip(self.csel),
                "ArrowDown" if n > 0 => self.csel = (self.csel + 1).min(n - 1),
                "ArrowUp" => self.csel = self.csel.saturating_sub(1),
                _ => return vec![],
            }
            self.reveal = true;
            return vec![Action::Redraw];
        }
        match key {
            "Escape" => { self.open = false; return vec![Action::Close { pin: true }]; }
            "Enter" => {
                if self.q.value.trim().is_empty() { return vec![]; }   // (nothing typed: Enter must not open the first app of the A-Z list)
                if self.asked_at.is_some() { self.enter = Some(ctrl && shift); return vec![]; } // the answer for this text is still coming: Enter would act on the old results
                return self.enter(ctrl && shift);
            }
            "ArrowDown" | "ArrowUp" if !self.results.is_empty() && !self.q.value.trim().is_empty() => {
                let n = self.results.len();
                self.sel = if key == "ArrowDown" { (self.sel + 1).min(n - 1) } else { self.sel.saturating_sub(1) };
                self.reveal = true; self.enter = None;
                return vec![Action::Redraw];
            }
            _ => {}
        }
        let did = self.q.on_key(key, ctrl, shift);
        self.edited(did)
    }
    // typed text (letters, the IME's words): into the box
    pub fn typed(&mut self, t: &str) -> Vec<Action> {
        self.caret_at = Instant::now();
        match self.tab { 0 => { let did = self.q.on_char(t); self.edited(did) } _ => vec![] }
    }
    // the box changed: search again (or show the A-Z list once it is empty)
    fn edited(&mut self, did: Did) -> Vec<Action> {
        match did { Did::No => return vec![], Did::Redraw => return vec![Action::Redraw], Did::Changed => {} }
        if self.q.value.trim() == self.last_q && !self.results.is_empty() { return vec![Action::Redraw]; } // (only a space typed: same search, keep the pick and scroll)
        self.scroll = 0.0;
        if self.q.value.trim().is_empty() { self.results.clear(); self.asked_at = None; self.enter = None; self.last_q.clear(); return vec![Action::Redraw]; }
        vec![self.ask_search(), Action::Redraw]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accents_share_a_heading() { assert_eq!(["Edge", "Élan", "excel", "Öl", "7-Zip", "", "日本"].map(heading), ['E', 'E', 'E', 'O', '#', '#', '#']); }
    #[test]
    fn power_asks_twice() {
        assert_eq!(power_found("sl"), vec![]);
        assert_eq!(power_found("sle"), vec![(0, false)]);
        assert_eq!(power_found(" Shut Down "), vec![(2, true)]);
        assert_eq!(power_found("log out"), vec![(4, true)]);
        let sent = |a: &[Action]| a.iter().any(|x| matches!(x, Action::Ask(..)));
        let mut s = Search::new();
        for i in [1, 2, 4] { // Restart, Shut down, Sign out: the first click only asks, and a double-click is not a yes
            assert!(!sent(&s.power(i)) && !sent(&s.power(i)), "{}", POWERS[i].id);
            s.sure = Some((i, Instant::now() - std::time::Duration::from_secs(1)));
            assert!(sent(&s.power(i)));
            s.sure = Some((i, Instant::now() - std::time::Duration::from_secs(4))); // too late: asks again
            assert!(!sent(&s.power(i)));
        }
        s.sure = Some((1, Instant::now() - std::time::Duration::from_secs(1))); // armed for Restart is not a yes to Shut down
        assert!(!sent(&s.power(2)));
        assert!(sent(&s.power(0)) && sent(&s.power(3))); // Sleep and Lock act at once
    }
    #[test]
    fn an_empty_answer_keeps_the_app_list() {
        let mut s = Search::new(); s.on_net("s:apps", br#"["Calculator","Notepad"]"#.to_vec()); s.on_net("s:apps", vec![]); s.on_net("s:apps", b"[]".to_vec());
        assert_eq!(s.apps, ["Calculator", "Notepad"]);
    }
    #[test]
    fn a_quick_enter_waits_for_the_answer() {
        let opened = |a: &[Action]| a.iter().any(|x| matches!(x, Action::Ask(_, p, _) if p == "/result/7/0/open"));
        let answer = || br#"{"sid":7,"results":[{"group":"apps","name":"Notepad","i":0}]}"#.to_vec();
        let start = || { let mut s = Search::new(); s.show(""); s.typed("note"); assert!(s.key("Enter", false, false).is_empty()); s };
        let mut s = start(); let q = format!("s:q:{}", s.seq);
        assert!(opened(&s.on_net(&q, answer())) && !opened(&s.on_net(&q, answer()))); // once
        let mut s = start(); s.typed("p"); let q = format!("s:q:{}", s.seq); // typed on: that Enter was for the text before
        assert!(!opened(&s.on_net(&q, answer())));
        let mut s = start(); s.key("Escape", false, false); let q = format!("s:q:{}", s.seq);
        assert!(!opened(&s.on_net(&q, answer())));
    }
}
