// ---- perch2's first-run setup, drawn natively (was pages\main\js\setup.js, html\setup.html, css\setup.css #welcome) ----
// Shown once on a fresh copy (settings.setupDone false) and from Settings > Setup: the apps, Steam games and folders the
// hub found on this PC (GET /setup), each ticked or not, a colour, "Open duskscape. when I sign in", Finish / Skip for now.
// Finish sends only positions in the hub's own lists (POST /setup), never names or paths.
// Also the card this and the scan results (nscan.rs) sit in: the page blurred and dimmed behind, the card in the middle.
use crate::gfx::{self, hex, rect, rgba, Font};
use crate::json::J;
use crate::nsearch::Action;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

use crate::npages::PRESETS; // (the six accent colours, as Settings has them)
const GROUPS: [(&str, &str); 3] = [("apps", "Apps"), ("games", "Games"), ("folders", "Folders")];
const TICK: &str = "M5.5 12.5 10 17l8.5-9.5";
use crate::gfx::lu;

// ---- shared by the setup and the scan results ----
pub struct Frame { shadow: Option<((u32, u32), Option<(ID2D1Bitmap, f32)>)> }
impl Frame {
    pub fn new() -> Frame { Frame { shadow: None } }
    pub fn forget(&mut self) { self.shadow = None; }
    // the page behind blurred and dimmed (backdrop-filter blur(10px), #000000c0), then the card (.wz: 860 wide, its
    // content `ch` high plus its padding, at most the window less 24 each side, centred; the accent edge, 0 30px 90px #000)
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, pad: f32, ch: f32, acc: D2D1_COLOR_F) -> D2D_RECT_F { // (pad: what the taskbar covers at the bottom)
        gfx::backdrop_blur(rt, rect(0.0, 0.0, w, h), 10.0);
        gfx::fill(rt, rect(0.0, 0.0, w, h), 0.0, hex("#000000c0", 1.0));
        let k = gfx::scale_of(rt);
        let (cw, ch) = (860.0f32.min(w - 48.0), (ch + 58.0).min(h - pad - 48.0));
        let card = gfx::snap(rect((w - cw) / 2.0, (h - pad - ch) / 2.0, cw, ch), k);
        let key = ((cw * k) as u32, (ch * k) as u32);
        if self.shadow.as_ref().map_or(true, |s| s.0 != key) {
            let (px, pad) = gfx::box_shadow(key.0, key.1, 22.0 * k, 45.0 * k, rgba(0, 0, 0, 1.0));
            self.shadow = Some((key, gfx::bitmap(rt, &px, k).map(|b| (b, pad as f32 / k))));
        }
        if let Some((_, Some((b, pad)))) = &self.shadow { gfx::draw(rt, b, rect(card.left - pad, card.top + 30.0 - pad, cw + 2.0 * pad, ch + 2.0 * pad), 1.0); }
        gfx::fill(rt, card, 22.0, hex("#101013", 1.0)); gfx::border(rt, card, 22.0, acc);
        card
    }
}
// a button (base.css button: the look's box and edge; pointed at: #1f1f25 and the accent edge; lit: .pill.on / .sure,
// the accent and bold), its label in the middle
#[allow(clippy::too_many_arguments)]
pub fn button(rt: &ID2D1RenderTarget, r: D2D_RECT_F, rad: f32, label: &str, f: &Font, fb: &Font, lit: bool, hover: bool, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F)) {
    if lit { gfx::fill(rt, r, rad, acc); } else { gfx::fill(rt, r, rad, if hover { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, r, rad, if hover { acc } else { pill.1 }); }
    let font = if lit { fb } else { f };
    let lh = lu(font.size * 1.4);
    if let Some(l) = gfx::line(font, label, r.right - r.left - 4.0, lh, 0.0) { gfx::text(rt, &l, r.left + ((r.right - r.left - l.width) / 2.0).max(2.0), r.top + (r.bottom - r.top - lh) / 2.0, if lit { on_accent(acc) } else { gfx::c_text() }); }
}
// text on an accent fill: dark (#101014) when the accent is light (relative luminance above 0.45), white otherwise
pub fn on_accent(acc: D2D1_COLOR_F) -> D2D1_COLOR_F {
    let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    if 0.2126 * lin(acc.r) + 0.7152 * lin(acc.g) + 0.0722 * lin(acc.b) > 0.45 { hex("#101014", 1.0) } else { rgba(255, 255, 255, 1.0) }
}
// a tick box 16px (input[type=checkbox] with accent-color: filled and ticked, or white with a grey edge); the tick dark on a light accent
pub fn check(rt: &ID2D1RenderTarget, x: f32, y: f32, on: bool, acc: D2D1_COLOR_F) {
    let r = rect(x, y, 16.0, 16.0);
    if on {
        gfx::fill(rt, r, 2.5, acc);
        let light = 0.2126 * acc.r + 0.7152 * acc.g + 0.0722 * acc.b > 0.5;
        gfx::svg_stroke(rt, TICK, x, y, 16.0, 3.0, if light { hex("#2b2b2b", 1.0) } else { rgba(255, 255, 255, 1.0) });
    } else { gfx::fill(rt, r, 2.5, rgba(255, 255, 255, 1.0)); gfx::border(rt, r, 2.5, hex("#767676", 1.0)); }
}
// a heading (base.css h2: 500 14px as written): (font, line height, spacing, text)
// None when DirectWrite can't make the font: the caller skips the frame
pub fn h2_of(t: &str) -> Option<(Font, f32, f32, String)> {
    thread_local! { static H2: std::cell::RefCell<Option<Font>> = const { std::cell::RefCell::new(None) }; }   // (made once: this runs every frame; again when Edit look's font changes)
    let stale = gfx::fonts_stale("setup-h2", 0);
    let qf = H2.with(|c| { let mut c = c.borrow_mut(); if stale || c.is_none() { *c = gfx::font("Segoe UI Variable Text", 500, 14.0); } c.clone() })?;
    Some((qf, lu(19.6), 0.28, t.into()))
}

#[derive(Clone, PartialEq)]
enum Hit { Tick(usize, usize), Swatch(usize), Taskbar, Startup, Updates, Finish, Skip, Card }
struct Fonts { h1: Font, p: Font, body: Font, body_b: Font }

pub struct Setup {
    pub open: bool, pub asked: bool, found: J, ticks: [Vec<bool>; 3], have: Vec<String>, first: bool,
    pub picked: Option<String>, chosen: Option<String>, startup: Option<bool>, startup_was: Option<bool>, updates: bool, bar: bool, busy: bool, retried: bool,
    scroll: f32, scroll_max: f32, gscroll: [f32; 3], gmax: [f32; 3], grids: [D2D_RECT_F; 3],
    fonts: Option<Fonts>, spots: Vec<(D2D_RECT_F, Hit)>, pub mouse: Option<(f32, f32)>, down: Option<Hit>, frame: Frame,
}
impl Setup {
    pub fn new() -> Setup {
        let z = rect(0.0, 0.0, 0.0, 0.0);
        Setup { open: false, asked: false, found: J::Null, ticks: [vec![], vec![], vec![]], have: vec![], first: false, picked: None, chosen: None, startup: None, startup_was: None, updates: false, bar: false, busy: false, retried: false,
            scroll: 0.0, scroll_max: 0.0, gscroll: [0.0; 3], gmax: [0.0; 3], grids: [z; 3], fonts: None, spots: vec![], mouse: None, down: None, frame: Frame::new() }
    }
    pub fn forget(&mut self) { self.frame.forget(); }
    // opened (on a fresh copy, or Settings > Setup): what the hub finds on this PC, and whether duskscape. starts with Windows
    pub fn show(&mut self, s: &J) -> Vec<Action> {
        self.open = true; self.asked = true; self.found = J::Null; self.ticks = [vec![], vec![], vec![]]; self.chosen = None; self.busy = false; self.retried = false; self.scroll = 0.0; self.gscroll = [0.0; 3];
        self.have = s.get("pinned").arr().iter().map(|p| p.get("name").str().to_string()).collect();
        self.first = *s.get("setupDone") == J::Bool(false); self.updates = s.get("updateCheck").truthy();
        self.bar = self.first || s.get("extras").has_str("taskbar");   // (a fresh copy starts with duskscape.'s own taskbar)
        vec![Action::Ask("u:found".into(), "/setup".into(), false), Action::Ask("u:prefs".into(), "/prefs.json".into(), false), Action::Redraw]
    }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) -> Vec<Action> {
        let j = J::parse(&String::from_utf8_lossy(&body));
        match what {
            "found" => { // the well-known apps (and those already on Home) start ticked; every game and folder does the first time (later it would bring back the ones you removed)
                // an empty answer: ask once more, then carry on with empty lists so Finish isn't dead
                let j = if j == J::Null || j.get("apps").arr().is_empty() && j.get("games").arr().is_empty() && j.get("folders").arr().is_empty() {
                    if !self.retried { self.retried = true; return vec![Action::Ask("u:found".into(), "/setup".into(), false)]; }
                    if j == J::Null { J::parse("{}") } else { j }
                } else { j };
                self.ticks[0] = j.get("apps").arr().iter().map(|a| a.get("on").truthy() || self.have.iter().any(|h| h == a.get("name").str())).collect();
                self.ticks[1] = vec![self.first; j.get("games").arr().len()];
                self.ticks[2] = vec![self.first; j.get("folders").arr().len()];
                self.found = j;
            }
            "prefs" => { if j != J::Null { self.startup = Some(j.get("startup").truthy()); self.startup_was = self.startup; } }
            "done" => { // the hub's answer to Finish: the settings (nhome.rs takes them); then Windows startup if it was changed
                self.busy = false;
                if j == J::Null { return vec![Action::Toast("Couldn't finish the setup just now".into()), Action::Redraw]; }
                self.open = false;
                let mut a = vec![Action::Toast("All set".into()), Action::Redraw];
                if let Some(on) = self.startup.filter(|v| Some(*v) != self.startup_was) { a.push(Action::Ask("s:set:startup".into(), format!("/startup/{}", if on { "on" } else { "off" }), true)); }
                return a;
            }
            _ => return vec![],
        }
        vec![Action::Redraw]
    }

    // ---- drawing, over the whole window; `now`: the accent saved ----
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, pad: f32, acc: D2D1_COLOR_F, now: &str, pill: (D2D1_COLOR_F, D2D1_COLOR_F)) {
        if !self.open { return; }
        if gfx::fonts_stale("setup", 0) { self.fonts = None; }   // (Edit look's "one font for everything")
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |wt, s| gfx::font(t, wt, s);
            self.fonts = (|| Some(Fonts { h1: gfx::font("Segoe UI Variable Display", 800, 34.0)?, p: f(400, 16.0)?, body: f(400, 16.0)?, body_b: f(600, 16.0)? }))();
        }
        let Some(f) = self.fonts.as_ref().map(|f| f as *const Fonts) else { return }; let f = unsafe { &*f };
        let Some((h2f, h2h, h2s, _)) = h2_of("") else { return };
        self.spots.clear();
        let hov = self.hover();
        let iw = 860.0f32.min(w - 48.0) - 2.0 - 64.0;
        let colw = (iw - 28.0) / 3.0;
        let intro = if self.first { "duskscape. looked at this PC and found the things below. Untick anything you don't want on your main screen. You can change all of it later in Settings." }
            else { "duskscape. looked at this PC and found the things below. What you tick is added to your main screen. To take something off it, use Settings > Home." }; // (Finish only ever adds)
        let ph = gfx::lines(&f.p, intro, iw, lu(22.4), 0.0, 6).map_or(lu(22.4), |(_, n)| n as f32 * lu(22.4));
        // each group's list: its names (or the line shown instead), and its height (3 to a row, at most 190, then it scrolls)
        let note = |g: usize| -> Option<&str> {
            if g == 0 && self.found == J::Null { Some("Looking\u{2026}") } else if g == 0 && self.found.get("apps").arr().is_empty() { Some("Windows' list of apps isn't ready yet. You can add apps later in Settings.") } else if g == 1 && self.found != J::Null && self.found.get("games").arr().is_empty() { Some("No Steam games found. You can add games from the Apps list later.") } else { None }
        };
        let names = |g: usize| -> Vec<String> { self.found.get(GROUPS[g].0).arr().iter().map(|a| if g == 0 { a.get("name").str().to_string() } else { a.str().to_string() }).collect() };
        let mut gh = [0.0f32; 3];
        let mut full = [0.0f32; 3];
        for g in 0..3 {
            full[g] = if let Some(t) = note(g) { gfx::lines(&f.body, t, colw, lu(22.4), 0.0, 6).map_or(lu(22.4), |(_, n)| n as f32 * lu(22.4)) }
                else { let rows = names(g).len().div_ceil(3) as f32; if rows > 0.0 { rows * lu(22.4) + (rows - 1.0) * 4.0 } else { 0.0 } };
            gh[g] = full[g].min(7.0 * lu(22.4) + 6.0 * 4.0);   // 7 whole rows at most (was 190: cut the 8th row in half)
        }
        let sec = 10.0 + 12.0 + h2h + 10.0;
        let content = lu(37.4) + 10.0 + ph + gh.iter().map(|x| sec + x).sum::<f32>() + sec + 34.0 + 10.0 + (lu(22.4) + 10.0) * 3.0 + lu(40.4);
        let card = self.frame.draw(rt, w, h, pad, content, acc);
        self.spots.push((card, Hit::Card));
        let body = rect(card.left + 1.0, card.top + 1.0, card.right - card.left - 2.0, card.bottom - card.top - 2.0);
        self.scroll_max = (content + 56.0 - (body.bottom - body.top)).max(0.0).floor(); // (whole pixels: the card is snapped to them)
        self.scroll = self.scroll.min(self.scroll_max);
        // (a small screen: Finish and Skip stay put at the bottom and the rest scrolls above them, so the way on is always seen)
        let body = if self.scroll_max > 0.0 { D2D_RECT_F { bottom: body.bottom - 28.0 - lu(40.4) - 12.0, ..body } } else { body };
        unsafe { rt.PushAxisAlignedClip(&body, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(body.top), bottom: r.bottom.min(body.bottom), ..r };
        let x0 = body.left + 32.0;
        let mut y = body.top + 28.0 - self.scroll;
        // "Welcome to duskscape." with the dot in the accent
        if let Some(l) = gfx::line(&f.h1, "Welcome to duskscape", iw, lu(37.4), 0.0) {
            gfx::text(rt, &l, x0, y, gfx::c_text());
            if let Some(d) = gfx::line(&f.h1, ".", 40.0, lu(37.4), 0.0) { gfx::text(rt, &d, x0 + l.width, y, acc); }
        }
        y += lu(37.4) + 10.0;
        if let Some((l, _)) = gfx::lines(&f.p, intro, iw, lu(22.4), 0.0, 6) { gfx::text(rt, &l, x0, y, gfx::c_dim()); }
        y += ph;
        let heading = |rt: &ID2D1RenderTarget, y: f32, t: &str| { let Some((.., txt)) = h2_of(t) else { return }; if let Some(l) = gfx::line(&h2f, &txt, iw, h2h, h2s) { gfx::text(rt, &l, x0, y, gfx::c_dim()); } };
        for g in 0..3 {
            y += 22.0; heading(rt, y, GROUPS[g].1); y += h2h + 10.0;
            let gr = rect(x0, y, iw, gh[g]);
            self.grids[g] = vis(gr);
            self.gmax[g] = (full[g] - gh[g]).max(0.0);
            self.gscroll[g] = self.gscroll[g].min(self.gmax[g]);
            let clip = vis(gr);
            if clip.bottom > clip.top {
                unsafe { rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
                if let Some(t) = note(g) { if let Some((l, _)) = gfx::lines(&f.body, t, colw, lu(22.4), 0.0, 6) { gfx::text(rt, &l, x0, y, gfx::c_text()); } }
                else {
                    for (i, name) in names(g).iter().enumerate() {
                        let r = rect(x0 + (i % 3) as f32 * (colw + 14.0), y + (i / 3) as f32 * (lu(22.4) + 4.0) - self.gscroll[g], colw, lu(22.4));
                        if r.bottom <= clip.top || r.top >= clip.bottom { continue; }
                        check(rt, r.left + 4.0, r.top + 3.2, self.ticks[g].get(i).copied().unwrap_or(false), acc);
                        if let Some(l) = gfx::line(&f.body, name, colw - 31.0, lu(22.4), 0.0) { gfx::text(rt, &l, r.left + 31.0, r.top, gfx::c_text()); }
                        self.spots.push((D2D_RECT_F { top: r.top.max(clip.top), bottom: r.bottom.min(clip.bottom), ..r }, Hit::Tick(g, i)));
                    }
                    if self.gmax[g] > 0.0 { // its thin scrollbar
                        let th = (gh[g] * gh[g] / full[g]).max(18.0);
                        gfx::fill(rt, rect(gr.right - 6.0, gr.top + self.gscroll[g] / self.gmax[g] * (gh[g] - th), 6.0, th), 3.0, hex("#ffffff24", 1.0));
                    }
                }
                unsafe { rt.PopAxisAlignedClip(); }
            }
            y += gh[g];
        }
        // the colours: round swatches, the one in use with a white edge
        y += 22.0; heading(rt, y, "Colour"); y += h2h + 10.0;
        let cur = self.chosen.as_deref().unwrap_or(now).to_lowercase();
        for (n, (_, c, _)) in PRESETS.iter().enumerate() {
            let on = hov == Some(Hit::Swatch(n));
            let r = rect(x0 + n as f32 * 42.0, y - if on { 2.0 } else { 0.0 }, 34.0, 34.0);
            gfx::circle(rt, r.left + 17.0, r.top + 17.0, 13.0, hex(c, 1.0));   // 13 + 2 gap + 2 ring = the 17px box
            if cur == *c { gfx::ring(rt, r, 2.0, rgba(255, 255, 255, 1.0)); }
            self.spots.push((vis(rect(x0 + n as f32 * 42.0, y, 34.0, 34.0)), Hit::Swatch(n)));
        }
        y += 34.0 + 10.0;
        // duskscape.'s own taskbar; Open duskscape. when I sign in to Windows; the new-version notice (it goes online, so it starts unticked)
        for (label, on, hit) in [("Use duskscape.'s taskbar instead of Windows' own, with the apps you have pinned", self.bar, Hit::Taskbar), ("Open duskscape. when I sign in to Windows", self.startup.unwrap_or(false), Hit::Startup), ("Tell me when there's a new version (asks GitHub at start and once a day, never installs anything)", self.updates, Hit::Updates)] {
            check(rt, x0 + 4.0, y + 3.2, on, acc);
            if let Some(l) = gfx::line(&f.body, label, iw - 31.0, lu(22.4), 0.0) { gfx::text(rt, &l, x0 + 31.0, y, gfx::c_text()); self.spots.push((vis(rect(x0, y, 31.0 + l.width, lu(22.4))), hit)); }
            y += lu(22.4) + 10.0;
        }
        unsafe { rt.PopAxisAlignedClip(); }
        // Finish (lit) and Skip for now, sharing the width, where the card ends once scrolled down
        y += self.scroll - self.scroll_max;
        let bw = (iw - 8.0) / 2.0;
        let fr = rect(x0, y, bw, lu(40.4)); let sr = rect(x0 + bw + 8.0, y, bw, lu(40.4));
        button(rt, fr, 12.0, if self.busy { "Setting up\u{2026}" } else { "Finish" }, &f.body, &f.body_b, true, false, acc, pill);
        button(rt, sr, 12.0, "Skip for now", &f.body, &f.body_b, false, hov == Some(Hit::Skip), acc, pill);
        if self.found == J::Null { gfx::fill(rt, fr, 12.0, hex("#101013", 0.6)); }   // dimmed until the hub's list has arrived
        self.spots.push((fr, Hit::Finish)); self.spots.push((sr, Hit::Skip));
        if self.scroll_max > 0.0 {
            let bh = body.bottom - body.top; let th = (bh * bh / (bh + self.scroll_max)).max(18.0);
            gfx::fill(rt, rect(body.right - 8.0, body.top + 14.0 + (self.scroll / self.scroll_max) * (bh - 28.0 - th), 6.0, th), 3.0, hex("#ffffff24", 1.0));
        }
    }
    fn hover(&self) -> Option<Hit> { let (x, y) = self.mouse?; self.spots.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|s| s.1.clone()) }
    pub fn hand_cursor(&self) -> bool { !matches!(self.hover(), None | Some(Hit::Card)) }
    // the wheel: the list under the mouse while it can still move that way, else the card
    pub fn wheel(&mut self, dy: f32) -> bool {
        if let Some((x, y)) = self.mouse {
            for g in 0..3 {
                let r = self.grids[g];
                if x >= r.left && x < r.right && y >= r.top && y < r.bottom && self.gmax[g] > 0.0 {
                    let to = (self.gscroll[g] - dy).clamp(0.0, self.gmax[g]);
                    if to != self.gscroll[g] { self.gscroll[g] = to; return true; }
                }
            }
        }
        let to = (self.scroll - dy).clamp(0.0, self.scroll_max);
        if to != self.scroll { self.scroll = to; return true; }
        false
    }
    pub fn press(&mut self) { self.down = self.hover(); }
    // a click: ticks, the colour (tried on the screen at once, saved by Finish), Finish, Skip
    pub fn release(&mut self, s: &J) -> Vec<Action> {
        let at = self.hover(); let down = self.down.take();
        if at != down { return vec![]; }
        match at {
            Some(Hit::Tick(g, i)) => { if let Some(t) = self.ticks[g].get_mut(i) { *t = !*t; } vec![Action::Redraw] }
            Some(Hit::Swatch(n)) => { self.chosen = Some(PRESETS[n].1.into()); self.picked = self.chosen.clone(); vec![Action::Redraw] }
            Some(Hit::Taskbar) => { self.bar = !self.bar; vec![Action::Redraw] }
            Some(Hit::Startup) => { self.startup = Some(!self.startup.unwrap_or(false)); vec![Action::Redraw] }
            Some(Hit::Updates) => { self.updates = !self.updates; vec![Action::Redraw] }
            Some(Hit::Finish) if !self.busy && self.found != J::Null => {
                self.busy = true;
                let list = |g: usize| J::Arr(self.ticks[g].iter().enumerate().filter(|t| *t.1).map(|t| J::Num(t.0 as f64)).collect());
                let seen = |g: usize| J::Arr(self.ticks[g].iter().enumerate().filter(|t| *t.1).map(|t| { let a = self.found.get(GROUPS[g].0).at(t.0); J::Str(if g == 0 { a.get("name").str() } else { a.str() }.to_string()) }).collect()); // (the names the person saw: the hub skips a position whose name changed since)
                let mut body = format!("{{\"apps\":{},\"games\":{},\"folders\":{},\"an\":{},\"gn\":{},\"fn\":{},\"updates\":{},\"bar\":{}", list(0).js(), list(1).js(), list(2).js(), seen(0).js(), seen(1).js(), seen(2).js(), self.updates, self.bar);
                if let Some(c) = &self.chosen { body += &format!(",\"accent\":{}", crate::json_text(c)); }
                body += "}";
                vec![Action::Send("u:done".into(), "/setup".into(), body), Action::Redraw]
            }
            Some(Hit::Skip) => { // the first time it still counts as done (nothing added); a colour tried is put back
                self.open = false;
                let back = if *s.get("setupDone") == J::Bool(false) || self.first { Action::Send("settings".into(), "/setup".into(), format!("{{\"apps\":[],\"games\":[],\"folders\":[],\"bar\":{}}}", self.bar)) }
                    else { Action::Ask("settings".into(), "/settings".into(), false) };
                vec![back, Action::Redraw]
            }
            _ => vec![],
        }
    }
}
