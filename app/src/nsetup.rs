// ---- perch2's first-run setup, drawn natively (was pages\main\js\setup.js, html\setup.html, css\setup.css #welcome) ----
// Shown once on a fresh copy (settings.setupDone false), in five short pages: a look, a layout, the music, the taskbar, and what goes on
// Home. Each pick is saved as it is made, so the screen behind the card shows it. The last page has the apps, Steam games and folders the
// hub found on this PC (GET /setup), each ticked or not behind "Change". From Settings it is only that list.
// Finish sends only positions in the hub's own lists (POST /setup), never names or paths.
// Also the card this and the scan results (nscan.rs) sit in: the page blurred and dimmed behind, the card in the middle.
use crate::gfx::{self, hex, rect, rgba, Font};
use crate::json::J;
use crate::nsearch::Action;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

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
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, pad: f32, ch: f32, acc: D2D1_COLOR_F, low: bool) -> D2D_RECT_F { // (pad: what the taskbar covers at the bottom; low: the card at the bottom and the page behind it left clear, to see what a pick changes)
        if !low { gfx::backdrop_blur(rt, rect(0.0, 0.0, w, h), 10.0); gfx::fill(rt, rect(0.0, 0.0, w, h), 0.0, hex("#000000c0", 1.0)); }
        let k = gfx::scale_of(rt);
        let (cw, ch) = (860.0f32.min(w - 48.0), (ch + 58.0).min(h - pad - 48.0));
        let card = gfx::snap(rect((w - cw) / 2.0, if low { h - pad - ch - 24.0 } else { (h - pad - ch) / 2.0 }, cw, ch), k);
        let key = ((cw * k) as u32, (ch * k) as u32);
        if self.shadow.as_ref().map_or(true, |s| s.0 != key) {
            self.shadow = Some((key, gfx::soft_shadow(rt, key.0, key.1, 22.0 * k, 45.0 * k, rgba(0, 0, 0, 1.0), k)));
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
enum Hit { Tick(usize, usize), Look(usize), Layout(usize), Music, Follow, Taskbar, Name, Startup, Updates, Change, From(bool), Next, Back, Skip, Card }
struct Fonts { h1: Font, p: Font, body: Font, body_b: Font, small: Font }
// the ready-made looks offered on the first page (gallery\themes; all of them are in Settings > Themes)
const LOOKS: [(&str, &str); 8] = [("slate", "Slate"), ("album-glow", "Album Glow"), ("great-wave", "Great Wave"), ("ink", "Ink"), ("afterglow", "Afterglow"), ("aurora", "Aurora"), ("starry", "Starry"), ("neon-night", "Neon Night")];
const LAST: usize = 4; // the pages: 0 look, 1 layout, 2 music, 3 taskbar, 4 what goes on Home (the only one outside the first run)
const NOPE: &str = "Needs duskscape.'s taskbar.";
fn listed(l: &J, id: &str, on: bool) -> J { let mut l: Vec<J> = l.arr().iter().filter(|x| x.str() != id).cloned().collect(); if on { l.push(J::s(id)); } J::Arr(l) }
fn save(f: &[(&str, J)]) -> Action { let mut o = J::Obj(vec![]); for (k, v) in f { o.put(k, v.clone()); } Action::Send("settings".into(), "/settings".into(), o.js()) } // (shown at once, as Settings' own switches)
// "Background follows the song": the cover's colours, and its glow as the background where the look has none of its own (a picture, stars, rings)
fn own_back(s: &J) -> bool { s.get("wallpaper").truthy() || ["wallVideo", "slideDir", "wallRings", "wallDust"].iter().any(|k| !s.get(k).str().is_empty()) }
fn follows(s: &J) -> bool { s.get("beta").has_str("artcolor") || s.get("style").str() == "mix" && s.get("wallInk").str().is_empty() && s.get("wallLive").str().is_empty() && !own_back(s) }
fn follow(s: &J, on: bool) -> Action {
    let mut f = vec![("beta", listed(s.get("beta"), "artcolor", on))];
    if !s.get("wallInk").str().is_empty() { f.push(("wallInkCols", J::s(if on { "cover" } else { "silver" }))); }
    else if !s.get("wallLive").str().is_empty() { f.push(("wallLiveCols", J::s(if on { "cover" } else { "own" }))); }
    else if !own_back(s) && s.get("style").str() != "neon" { f.push(("style", J::s(if on { "mix" } else { "solid" }))); }
    save(&f)
}

pub struct Setup {
    pub open: bool, pub asked: bool, found: J, ticks: [Vec<bool>; 3], have: Vec<String>, away: Vec<String>, pub first: bool, step: usize, list: bool,
    startup: Option<bool>, startup_was: Option<bool>, updates: bool, bar: bool, busy: bool, retried: bool,
    desk: J, desktop: bool, // what is on the Windows desktop (GET /desktop), and whether Home is to be filled from it
    look: Option<usize>, using: Option<usize>, pics: [Option<(gfx::Px, Option<ID2D1Bitmap>)>; LOOKS.len()], // look: the one picked; using: the one the hub is putting on now
    scroll: f32, scroll_max: f32, gscroll: [f32; 3], gmax: [f32; 3], grids: [D2D_RECT_F; 3],
    fonts: Option<Fonts>, spots: Vec<(D2D_RECT_F, Hit)>, pub mouse: Option<(f32, f32)>, down: Option<Hit>, frame: Frame,
}
impl Setup {
    pub fn new() -> Setup {
        let z = rect(0.0, 0.0, 0.0, 0.0);
        Setup { open: false, asked: false, found: J::Null, ticks: [vec![], vec![], vec![]], have: vec![], away: vec![], first: false, step: 0, list: false, startup: None, startup_was: None, updates: false, bar: false, busy: false, retried: false, desk: J::Null, desktop: false,
            look: None, using: None, pics: Default::default(), scroll: 0.0, scroll_max: 0.0, gscroll: [0.0; 3], gmax: [0.0; 3], grids: [z; 3], fonts: None, spots: vec![], mouse: None, down: None, frame: Frame::new() }
    }
    pub fn forget(&mut self) { self.frame.forget(); for p in self.pics.iter_mut().flatten() { p.1 = None; } }
    // opened (on a fresh copy, or Settings > General > "Find my apps and games again": then only the list): what the hub finds on this PC, and whether duskscape. starts with Windows
    pub fn show(&mut self, s: &J) -> Vec<Action> {
        self.open = true; self.asked = true; self.found = J::Null; self.ticks = [vec![], vec![], vec![]]; self.busy = false; self.retried = false; self.scroll = 0.0; self.gscroll = [0.0; 3]; self.look = None; self.using = None; self.desk = J::Null; self.desktop = false;
        self.have = s.get("pinned").arr().iter().map(|p| p.get("name").str().to_string()).collect();
        self.away = s.get("pinned").arr().iter().filter(|p| s.get("hidden").has_str(p.get("id").str())).map(|p| p.get("name").str().to_string()).collect();   // hidden on purpose: not ticked for you
        self.first = *s.get("setupDone") == J::Bool(false); self.updates = s.get("updateCheck").truthy();
        self.step = if self.first { 0 } else { LAST }; self.list = !self.first;
        self.bar = true;   // (a fresh copy starts with duskscape.'s own taskbar)
        let mut a = vec![Action::Ask("u:found".into(), "/setup".into(), false), Action::Redraw];
        if self.first { a.push(Action::Ask("u:prefs".into(), "/prefs.json".into(), false)); a.push(Self::ask_desk()); a.extend(self.ask_pics()); }
        a
    }
    fn ask_pics(&self) -> Vec<Action> { LOOKS.iter().enumerate().map(|(n, t)| Action::Ask(format!("u:pic:{n}"), format!("/theme/ready/{}.jpg", t.0), false)).collect() } // (unpacked on a helper thread, nhome\data.rs: back as "px:N")
    // (the snapshot check: the first run's page N; 5 = the last one with its list open)
    pub fn demo(&mut self, n: usize) -> Vec<Action> { self.first = true; self.step = n.min(LAST); self.list = n > LAST; let mut a = self.ask_pics(); a.push(Self::ask_desk()); a }
    fn ask_desk() -> Action { Action::Ask("u:desk".into(), "/desktop".into(), false) }
    // apps, games and files on the desktop; None until the hub has said
    fn on_desk(&self) -> Option<[usize; 3]> { (self.desk != J::Null).then(|| ["apps", "games", "files"].map(|k| self.desk.get(k).num() as usize)) }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) -> Vec<Action> {
        if let Some(n) = what.strip_prefix("px:").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < LOOKS.len()) { let (w, h) = crate::npages::READY_PX; self.pics[n] = Some((gfx::Px { w, h, px: body }, None)); return vec![Action::Redraw]; }
        let j = J::parse(&String::from_utf8_lossy(&body));
        match what {
            "found" => { // the well-known apps (and those already on Home) start ticked; every game and folder does the first time (later it would bring back the ones you removed)
                // an empty answer: ask once more, then carry on with empty lists so Finish isn't dead
                let j = if j == J::Null || j.get("apps").arr().is_empty() && j.get("games").arr().is_empty() && j.get("folders").arr().is_empty() {
                    if !self.retried { self.retried = true; return vec![Action::Ask("u:found".into(), "/setup".into(), false)]; }
                    if j == J::Null { J::parse("{}") } else { j }
                } else { j };
                self.ticks[0] = j.get("apps").arr().iter().map(|a| (a.get("on").truthy() || self.have.iter().any(|h| h == a.get("name").str())) && !self.away.iter().any(|h| h == a.get("name").str())).collect();
                self.ticks[1] = vec![self.first; j.get("games").arr().len()];
                self.ticks[2] = vec![self.first; j.get("folders").arr().len()];
                self.found = j;
            }
            "desk" => self.desk = if j == J::Null { J::Obj(vec![]) } else { j }, // (no answer reads as nothing there, not "Looking" for ever)
            "prefs" => { if j != J::Null { self.startup = Some(j.get("startup").truthy()); self.startup_was = self.startup; } }
            // a look picked: the hub has read it, so it is put on; then the one picked meanwhile, if any (the hub holds one at a time)
            "waiting" if j != J::Null && j.get("bad").str().is_empty() => return vec![Action::Ask("u:used".into(), "/theme/use".into(), true)],
            "waiting" | "used" => {
                let done = self.using.take();
                if j == J::Null || !j.get("bad").str().is_empty() { self.look = None; return vec![Action::Toast("Couldn't put that look on".into()), Action::Redraw]; }
                if self.look != done { return self.put_on(); }
            }
            "done" => { // the hub's answer to Finish: the settings (nhome.rs takes them); then Windows startup if it was changed
                self.busy = false;
                if j == J::Null { return vec![Action::Toast("Couldn't finish the setup just now".into()), Action::Redraw]; }
                self.open = false; self.pics = Default::default();
                let mut a = vec![Action::Toast("All set".into()), Action::Redraw];
                a.extend(self.startup_ask());
                return a;
            }
            _ => return vec![],
        }
        vec![Action::Redraw]
    }
    fn put_on(&mut self) -> Vec<Action> { let Some(n) = self.look.filter(|_| self.using.is_none()) else { return vec![Action::Redraw] }; self.using = Some(n); vec![Action::Ask("u:waiting".into(), format!("/theme/ready/{}", LOOKS[n].0), true), Action::Redraw] }

    // ---- drawing, over the whole window; `s`: the settings as they are now (each pick is saved, so shows behind the card, as it is made) ----
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, pad: f32, acc: D2D1_COLOR_F, s: &J, pill: (D2D1_COLOR_F, D2D1_COLOR_F)) {
        if !self.open { return; }
        if gfx::fonts_stale("setup", 0) { self.fonts = None; }   // (Edit look's "one font for everything")
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |wt, s| gfx::font(t, wt, s);
            self.fonts = (|| Some(Fonts { h1: gfx::font("Segoe UI Variable Display", 800, 30.0)?, p: f(400, 16.0)?, body: f(400, 16.0)?, body_b: f(600, 16.0)?, small: f(400, 13.0)? }))();
        }
        let Some(f) = self.fonts.as_ref().map(|f| f as *const Fonts) else { return }; let f = unsafe { &*f };
        let Some((h2f, h2h, h2s, _)) = h2_of("") else { return };
        self.spots.clear();
        let hov = self.hover();
        let (first, step) = (self.first, self.step);
        let iw = 860.0f32.min(w - 48.0) - 2.0 - 64.0;
        let colw = (iw - 28.0) / 3.0;
        let lh = lu(22.4);
        let (title, intro) = if !first { ("Your apps and games", "duskscape. looked at this PC and found the things below. What you tick is added to your main screen. To take something off it, use Settings > Home.") } else { match step { // (Finish only ever adds)
            0 => ("Welcome to duskscape", "Pick a look to start with. It shows behind this straight away, and you can change everything later in Settings."),
            1 => ("Pick a layout", "Where the clock, the music and your apps go."),
            2 => ("Music", "duskscape. shows what Spotify or another music player is playing."),
            3 => ("Taskbar", "duskscape. has its own taskbar, with the apps you have pinned now."),
            _ if ["games", "folders"].iter().any(|k| s.get("hiddenSections").has_str(k)) || matches!(s.get("layout").str(), "focus" | "blank") => ("Ready to go", "What should go on your main screen? The look you picked keeps some things off it; you can change that later in Settings."),
            _ => ("Ready to go", "What should go on your main screen?"),
        } };
        let ph = gfx::lines(&f.p, intro, iw, lh, 0.0, 6).map_or(lh, |(_, n)| n as f32 * lh);
        // each group's list: its names (or the line shown instead), and its height (3 to a row, at most 7 rows, then it scrolls)
        let looking = self.found == J::Null;
        let note = |g: usize| -> Option<&str> {
            if g == 0 && looking { Some("Looking\u{2026}") } else if g == 0 && self.found.get("apps").arr().is_empty() { Some("Windows' list of apps isn't ready yet. You can add apps later in Settings.") } else if g == 1 && !looking && self.found.get("games").arr().is_empty() { Some("No Steam games found") } else { None }
        };
        let names = |g: usize| -> Vec<String> { self.found.get(GROUPS[g].0).arr().iter().map(|a| if g == 0 { a.get("name").str().to_string() } else { a.str().to_string() }).collect() };
        let (mut gh, mut full) = ([0.0f32; 3], [0.0f32; 3]);
        for g in 0..3 {
            full[g] = if let Some(t) = note(g) { gfx::lines(&f.body, t, colw, lh, 0.0, 6).map_or(lh, |(_, n)| n as f32 * lh) }
                else { let rows = names(g).len().div_ceil(3) as f32; if rows > 0.0 { rows * lh + (rows - 1.0) * 4.0 } else { 0.0 } };
            gh[g] = full[g].min(7.0 * lh + 6.0 * 4.0);
        }
        let sec = 22.0 + h2h + 10.0;
        const GAP: f32 = 20.0; const ROW: f32 = 50.0; const BOX: f32 = 64.0;
        let lw = (iw - 3.0 * 12.0) / 4.0; let lp = (lw * 0.5).round(); // (a look's picture, 4 to a row, its name under it)
        let layouts = &crate::npages::LAYOUTS[..7]; // (all but Empty: nothing to see on it yet)
        let tw = (iw - 6.0 * 8.0) / 7.0; let tk = tw / crate::npages::BW; let th = crate::npages::BH * tk;
        let on = |k: usize| -> usize { self.ticks[k].iter().filter(|t| **t).count() };
        let middle = match step { 0 => 2.0 * (lp + 24.0) + 12.0, 1 => th + 24.0, 2 | 3 => 2.0 * ROW, _ => (if first { BOX + 14.0 + lu(40.4) + 14.0 + 2.0 * ROW } else { 0.0 }) + if self.list { gh.iter().map(|x| sec + x).sum::<f32>() - if first { 0.0 } else { GAP } } else { 0.0 } };
        let content = lu(33.0) + 8.0 + ph + GAP + middle + GAP + lu(40.4);
        let card = self.frame.draw(rt, w, h, pad, content, acc, first);
        self.spots.push((card, Hit::Card));
        let body = rect(card.left + 1.0, card.top + 1.0, card.right - card.left - 2.0, card.bottom - card.top - 2.0);
        self.scroll_max = (content + 56.0 - (body.bottom - body.top)).max(0.0).floor(); // (whole pixels: the card is snapped to them)
        self.scroll = self.scroll.min(self.scroll_max);
        // (a small screen or the list open: the buttons stay put at the bottom and the rest scrolls above them, so the way on is always seen)
        let body = if self.scroll_max > 0.0 { D2D_RECT_F { bottom: body.bottom - 28.0 - lu(40.4) - 12.0, ..body } } else { body };
        unsafe { rt.PushAxisAlignedClip(&body, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(body.top), bottom: r.bottom.min(body.bottom), ..r };
        let x0 = body.left + 32.0;
        let mut y = body.top + 28.0 - self.scroll;
        if let Some(l) = gfx::line(&f.h1, title, iw, lu(33.0), 0.0) {
            gfx::text(rt, &l, x0, y, gfx::c_text());
            if step == 0 { if let Some(d) = gfx::line(&f.h1, ".", 40.0, lu(33.0), 0.0) { gfx::text(rt, &d, x0 + l.width, y, acc); } } // "Welcome to duskscape." with the dot in the accent
        }
        if first { for n in 0..=LAST { gfx::circle(rt, x0 + iw - (LAST - n) as f32 * 16.0 - 4.0, y + 17.0, 4.0, if n == step { acc } else { hex("#ffffff30", 1.0) }); } } // how far along
        y += lu(33.0) + 8.0;
        if let Some((l, _)) = gfx::lines(&f.p, intro, iw, lh, 0.0, 6) { gfx::text(rt, &l, x0, y, gfx::c_dim()); }
        y += ph + GAP;
        // a picture's name under it, in the middle
        let named = |name: &str, r: D2D_RECT_F, lit: bool| if let Some(l) = gfx::line(&f.small, name, r.right - r.left + 6.0, lu(18.2), 0.0) { gfx::text(rt, &l, r.left + (r.right - r.left - l.width) / 2.0, r.bottom + 5.0, if lit { gfx::c_text() } else { gfx::c_dim() }); };
        // a switch with its name and a line about it; the whole row is the switch. `why`: it can't be used now, and this is why
        let row = |spots: &mut Vec<(D2D_RECT_F, Hit)>, y: f32, name: &str, help: &str, on: bool, hit: Hit, why: &str| {
            let r = rect(x0, y, iw, ROW); let c = |c: D2D1_COLOR_F| if why.is_empty() { c } else { D2D1_COLOR_F { a: c.a * 0.45, ..c } };
            if let Some(l) = gfx::line(&f.body, name, iw - 60.0, lh, 0.0) { gfx::text(rt, &l, x0, y + if help.is_empty() { 12.0 } else { 2.0 }, c(gfx::c_text())); }
            if let Some(l) = gfx::line(&f.small, if why.is_empty() { help } else { why }, iw - 60.0, lu(18.2), 0.0) { gfx::text(rt, &l, x0, y + 2.0 + lh, gfx::c_dim()); }
            crate::ncontrols::switch(rt, rect(x0 + iw - 40.0, y + 12.0, 40.0, 22.0), on, why.is_empty() && hov.as_ref() == Some(&hit), c(acc));
            if why.is_empty() { spots.push((vis(r), hit)); }
        };
        match step {
            0 => for (n, (_, name)) in LOOKS.iter().enumerate() {
                let r = rect(x0 + (n % 4) as f32 * (lw + 12.0), y + (n / 4) as f32 * (lp + 36.0), lw, lp); let (lit, over) = (self.look == Some(n), hov == Some(Hit::Look(n)));
                match self.pics[n].as_mut() { Some((px, b)) => { if b.is_none() { *b = gfx::bitmap(rt, px, px.w as f32 / lw); } if let Some(b) = b { gfx::draw_rounded(rt, b, r, 10.0); } } None => gfx::fill(rt, r, 10.0, pill.0) }
                if lit { gfx::ring_box(rt, r, 10.0, 2.0, acc); } else { gfx::border(rt, r, 10.0, if over { rgba(255, 255, 255, 0.6) } else { hex("#ffffff24", 1.0) }); }
                named(name, r, lit || over);
                self.spots.push((vis(D2D_RECT_F { bottom: r.bottom + 24.0, ..r }), Hit::Look(n)));
            },
            1 => for (n, (id, name)) in layouts.iter().enumerate() {
                let r = rect(x0 + n as f32 * (tw + 8.0), y, tw, th); let (lit, over) = (s.get("layout").str() == *id, hov == Some(Hit::Layout(n)));
                gfx::fill(rt, r, 9.0, if over { hex("#1f1f25", 1.0) } else { pill.0 });
                crate::npages::thumb_in(rt, "layout", id, r, tk, acc);
                if lit { gfx::ring_box(rt, r, 9.0, 2.0, acc); } else { gfx::border(rt, r, 9.0, if over { acc } else { pill.1 }); }
                named(name, r, lit || over);
                self.spots.push((vis(D2D_RECT_F { bottom: r.bottom + 24.0, ..r }), Hit::Layout(n)));
            },
            2 => {
                row(&mut self.spots, y, "Music player on the main screen", "The album cover, the song and its buttons", !s.get("hiddenSections").has_str("music"), Hit::Music, "");
                row(&mut self.spots, y + ROW, "Background follows the song", if own_back(s) { "Colours come from the album cover. This look keeps its own background" } else { "The album cover's colours glow behind everything" }, follows(s), Hit::Follow, "");
            }
            3 => {
                row(&mut self.spots, y, "Use duskscape.'s taskbar", "Off keeps the Windows taskbar", self.bar, Hit::Taskbar, "");
                row(&mut self.spots, y + ROW, "Show the duskscape. name on it", "In the corner, at the start of the taskbar", !s.get("extras").has_str("nobrand"), Hit::Name, if self.bar { "" } else { NOPE });
            }
            _ if first => {
                // where Home's things come from: two boxes side by side
                let found = self.on_desk(); let any = found.is_some_and(|n| n.iter().any(|n| *n > 0));
                let n = |v: usize, one: &str| format!("{v} {one}{}", if v == 1 { "" } else { "s" });
                let counts = match found { None => "Looking\u{2026}".to_string(), Some(_) if !any => "Nothing found on your desktop".to_string(), Some([a, g, x]) => format!("{}, {} and {}", n(a, "app"), n(g, "game"), n(x, "file")) };
                let bw = (iw - 12.0) / 2.0;
                for (k, (desk, name, line)) in [(true, "Use what was on my desktop", counts.as_str()), (false, "Pick from a list", "Apps, games and folders found on this PC")].into_iter().enumerate() {
                    let r = rect(x0 + k as f32 * (bw + 12.0), y, bw, BOX); let (lit, can, hit) = (self.desktop == desk, !desk || any, Hit::From(desk));
                    let over = can && hov.as_ref() == Some(&hit);
                    gfx::fill(rt, r, 12.0, if over { hex("#1f1f25", 1.0) } else { pill.0 });
                    if lit { gfx::ring_box(rt, r, 12.0, 2.0, acc); } else { gfx::border(rt, r, 12.0, if over { acc } else { pill.1 }); }
                    if let Some(l) = gfx::line(&f.body_b, name, bw - 28.0, lh, 0.0) { gfx::text(rt, &l, r.left + 14.0, y + 11.0, if can { gfx::c_text() } else { gfx::c_dim() }); }
                    if let Some(l) = gfx::line(&f.small, line, bw - 28.0, lu(18.2), 0.0) { gfx::text(rt, &l, r.left + 14.0, y + 13.0 + lh, gfx::c_dim()); }
                    if can { self.spots.push((vis(r), hit)); }
                }
                y += BOX + 14.0;
                if self.desktop {
                    if let Some(l) = gfx::line(&f.body, "Your files stay where they are. Home just links to them.", iw, lu(40.4), 0.0) { gfx::text(rt, &l, x0, y, gfx::c_dim()); }
                } else {
                    // "12 apps, 8 games and 4 folders", and the button that opens the list
                    let words = if looking { "Looking\u{2026}".to_string() } else { format!("{}, {} and {}", n(on(0), "app"), n(on(1), "game"), n(on(2), "folder")) };
                    if let Some(l) = gfx::line(&f.body_b, &words, iw - 130.0, lu(40.4), 0.0) { gfx::text(rt, &l, x0, y, gfx::c_text()); }
                    let r = rect(x0 + iw - 110.0, y, 110.0, lu(40.4)); button(rt, r, 12.0, if self.list { "Hide list" } else { "Change" }, &f.body, &f.body_b, false, hov == Some(Hit::Change), acc, pill); self.spots.push((vis(r), Hit::Change));
                }
                y += lu(40.4) + 14.0;
                row(&mut self.spots, y, "Open duskscape. when I sign in to Windows", "", self.startup.unwrap_or(false), Hit::Startup, "");
                row(&mut self.spots, y + ROW, "Tell me when there's a new version", "Asks GitHub at start and once a day. Nothing installs until you click Update", self.updates, Hit::Updates, ""); // (on unless switched off here; nothing is asked before this page: update_asks, hub\system.rs)
                y += 2.0 * ROW;
            }
            _ => y -= GAP,
        }
        self.grids = [rect(0.0, 0.0, 0.0, 0.0); 3];
        if step == LAST && self.list { for g in 0..3 {
            y += 22.0;
            if let Some(l) = gfx::line(&h2f, GROUPS[g].1, iw, h2h, h2s) { gfx::text(rt, &l, x0, y, gfx::c_dim()); }
            y += h2h + 10.0;
            let gr = rect(x0, y, iw, gh[g]);
            self.grids[g] = vis(gr);
            self.gmax[g] = (full[g] - gh[g]).max(0.0);
            self.gscroll[g] = self.gscroll[g].min(self.gmax[g]);
            let clip = vis(gr);
            if clip.bottom > clip.top {
                unsafe { rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
                if let Some(t) = note(g) { if let Some((l, _)) = gfx::lines(&f.body, t, colw, lh, 0.0, 6) { gfx::text(rt, &l, x0, y, gfx::c_text()); } }
                else {
                    for (i, name) in names(g).iter().enumerate() {
                        let r = rect(x0 + (i % 3) as f32 * (colw + 14.0), y + (i / 3) as f32 * (lh + 4.0) - self.gscroll[g], colw, lh);
                        if r.bottom <= clip.top || r.top >= clip.bottom { continue; }
                        check(rt, r.left + 4.0, r.top + 3.2, self.ticks[g].get(i).copied().unwrap_or(false), acc);
                        if let Some(l) = gfx::line(&f.body, name, colw - 31.0, lh, 0.0) { gfx::text(rt, &l, r.left + 31.0, r.top, gfx::c_text()); }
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
        } }
        unsafe { rt.PopAxisAlignedClip(); }
        // the buttons, at the card's bottom: Back at the left; Skip and Next (lit; Finish on the last page) at the right
        let y = card.bottom - 29.0 - lu(40.4);
        let nr = rect(x0 + iw - 150.0, y, 150.0, lu(40.4)); let sr = rect(nr.left - 8.0 - 130.0, y, 130.0, lu(40.4));
        button(rt, nr, 12.0, if self.busy { "Setting up\u{2026}" } else if step == LAST { "Finish" } else { "Next" }, &f.body, &f.body_b, true, false, acc, pill);
        if step == LAST && looking && !self.desktop { gfx::fill(rt, nr, 12.0, hex("#101013", 0.6)); }   // dimmed until the hub's list has arrived
        self.spots.push((nr, Hit::Next));
        if step != LAST || !first { button(rt, sr, 12.0, if first { "Skip setup" } else { "Cancel" }, &f.body, &f.body_b, false, hov == Some(Hit::Skip), acc, pill); self.spots.push((sr, Hit::Skip)); }
        if first && step > 0 { let r = rect(x0, y, 110.0, lu(40.4)); button(rt, r, 12.0, "Back", &f.body, &f.body_b, false, hov == Some(Hit::Back), acc, pill); self.spots.push((r, Hit::Back)); }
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
    fn startup_ask(&self) -> Option<Action> { self.startup.filter(|v| Some(*v) != self.startup_was).map(|on| Action::Ask("s:set:startup".into(), format!("/startup/{}", if on { "on" } else { "off" }), true)) }
    pub fn press(&mut self) { self.down = self.hover(); }
    pub fn release(&mut self, s: &J) -> Vec<Action> { let at = self.hover(); if at != self.down.take() { return vec![]; } at.map_or(vec![], |h| self.act(h, s)) }
    // a click: a pick on pages 0 to 3 is saved and shows at once; the last page's go with Finish
    fn act(&mut self, h: Hit, s: &J) -> Vec<Action> {
        let bar = |on: bool| save(&[("extras", listed(s.get("extras"), "taskbar", on))]);
        match h {
            Hit::Tick(g, i) => { if let Some(t) = self.ticks[g].get_mut(i) { *t = !*t; } vec![Action::Redraw] }
            Hit::Look(n) => { self.look = Some(n); self.put_on() }
            Hit::Layout(n) => vec![save(&[("layout", J::s(crate::npages::LAYOUTS[n].0))])],
            Hit::Music => vec![save(&[("hiddenSections", listed(s.get("hiddenSections"), "music", !s.get("hiddenSections").has_str("music")))])],
            Hit::Follow => vec![follow(s, !follows(s))],
            Hit::Taskbar => { self.bar = !self.bar; vec![bar(self.bar)] }
            Hit::Name => vec![save(&[("extras", listed(s.get("extras"), "nobrand", !s.get("extras").has_str("nobrand")))])],
            Hit::Startup => { self.startup = Some(!self.startup.unwrap_or(false)); vec![Action::Redraw] }
            Hit::Updates => { self.updates = !self.updates; vec![Action::Redraw] }
            Hit::Change => { self.list = !self.list; self.scroll = 0.0; vec![Action::Redraw] }
            Hit::From(desk) => {
                if desk && !self.on_desk().is_some_and(|n| n.iter().any(|n| *n > 0)) { return vec![]; }
                self.desktop = desk; if desk { self.list = false; } self.scroll = 0.0; vec![Action::Redraw]
            }
            Hit::Back => { self.step = self.step.saturating_sub(1); self.scroll = 0.0; vec![Action::Redraw] }
            Hit::Next if self.step < LAST => {
                self.step += 1; self.scroll = 0.0;
                if self.step == 3 && self.bar && !s.get("extras").has_str("taskbar") { return vec![bar(true)]; } // (the taskbar's page: it is on screen, to see what is chosen)
                vec![Action::Redraw]
            }
            Hit::Next if !self.busy && (self.desktop || self.found != J::Null) => {
                self.busy = true;
                let desktop = self.desktop;
                let picked = |g: usize| self.ticks[g].iter().enumerate().filter(move |t| *t.1 && !desktop); // (from the desktop: the hub adds it all, the lists go empty)
                let list = |g: usize| J::Arr(picked(g).map(|t| J::Num(t.0 as f64)).collect());
                let seen = |g: usize| J::Arr(picked(g).map(|t| { let a = self.found.get(GROUPS[g].0).at(t.0); J::Str(if g == 0 { a.get("name").str() } else { a.str() }.to_string()) }).collect()); // (the names the person saw: the hub skips a position whose name changed since)
                let mut body = format!("{{\"apps\":{},\"games\":{},\"folders\":{},\"an\":{},\"gn\":{},\"fn\":{}", list(0).js(), list(1).js(), list(2).js(), seen(0).js(), seen(1).js(), seen(2).js());
                if self.first { body += &format!(",\"updates\":{},\"bar\":{}", self.updates, self.bar); }
                if self.desktop { body += ",\"desktop\":true"; }
                body += "}";
                vec![Action::Send("u:done".into(), "/setup".into(), body), Action::Redraw]
            }
            Hit::Skip => { // the first time it still counts as done (nothing added; what was picked so far stays)
                self.open = false; self.pics = Default::default();
                if self.first { vec![Action::Send("settings".into(), "/setup".into(), format!("{{\"apps\":[],\"games\":[],\"folders\":[],\"updates\":{},\"bar\":{}}}", self.updates, self.bar)), Action::Redraw].into_iter().chain(self.startup_ask()).chain([Action::Home("tour".into())]).collect() } else { vec![Action::Redraw] }
            }
            _ => vec![],
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sent(a: &[Action]) -> Vec<(String, J)> { a.iter().filter_map(|a| match a { Action::Send(_, p, b) => Some((p.clone(), J::parse(b))), Action::Ask(_, p, true) => Some((p.clone(), J::Null)), _ => None }).collect() }
    #[test] fn the_steps_save_what_is_picked() {
        for (id, _) in LOOKS { assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../gallery/themes").join(id).join("theme.duskscapetheme").exists(), "{id}"); }
        let s = J::parse(r#"{"setupDone":false,"extras":["nobrand"],"beta":["flyin"],"style":"mix","hiddenSections":["games"]}"#);
        let mut u = Setup::new(); u.show(&s); assert!(u.first && u.step == 0 && !u.list);
        // two looks clicked quickly: one at a time, and the last one wins
        assert_eq!(sent(&u.act(Hit::Look(1), &s))[0].0, "/theme/ready/album-glow"); assert!(sent(&u.act(Hit::Look(3), &s)).is_empty());
        assert_eq!(sent(&u.on_net("waiting", b"{\"name\":\"x\"}".to_vec()))[0].0, "/theme/use"); assert_eq!(sent(&u.on_net("used", b"{\"accent\":\"x\"}".to_vec()))[0].0, "/theme/ready/ink");
        u.on_net("waiting", b"{\"name\":\"x\"}".to_vec()); assert!(sent(&u.on_net("used", b"{\"accent\":\"x\"}".to_vec())).is_empty() && u.using.is_none());
        // music and the background
        assert_eq!(sent(&u.act(Hit::Music, &s))[0].1.js(), r#"{"hiddenSections":["games","music"]}"#);
        assert!(follows(&s)); assert_eq!(sent(&u.act(Hit::Follow, &s))[0].1.js(), r#"{"beta":["flyin"],"style":"solid"}"#);
        let ink = J::parse(r#"{"style":"solid","wallInk":"water","beta":[]}"#); assert!(!follows(&ink)); assert_eq!(sent(&[follow(&ink, true)])[0].1.js(), r#"{"beta":["artcolor"],"wallInkCols":"cover"}"#);
        let live = J::parse(r#"{"style":"mix","wallLive":"tide","beta":[]}"#); assert!(!follows(&live)); assert_eq!(sent(&[follow(&live, true)])[0].1.js(), r#"{"beta":["artcolor"],"wallLiveCols":"cover"}"#);
        let pic = J::parse(r#"{"style":"mix","wallpaper":"image/png","beta":[]}"#); assert!(!follows(&pic)); assert_eq!(sent(&[follow(&pic, true)])[0].1.js(), r#"{"beta":["artcolor"]}"#);
        // the taskbar comes on as its page opens, and its name is the other way round
        u.step = 2; assert_eq!(sent(&u.act(Hit::Next, &s))[0].1.js(), r#"{"extras":["nobrand","taskbar"]}"#); assert_eq!(sent(&u.act(Hit::Name, &s))[0].1.js(), r#"{"extras":[]}"#);
        // Finish waits for the list, then sends it
        u.act(Hit::Next, &s); assert!(sent(&u.act(Hit::Next, &s)).is_empty()); u.on_net("found", br#"{"apps":[{"name":"A","on":true},{"name":"B"}],"games":["G"],"folders":[]}"#.to_vec());
        let b = sent(&u.act(Hit::Next, &s)); assert!(b[0].0 == "/setup" && b[0].1.get("apps").js() == "[0]" && b[0].1.get("gn").js() == r#"["G"]"# && *b[0].1.get("bar") == J::Bool(true) && !b[0].1.has("desktop"));
        // from the desktop: only once something is counted there, without the list of this PC, and nothing ticked goes along
        u.busy = false; u.act(Hit::From(true), &s); assert!(!u.desktop);
        u.on_net("desk", br#"{"apps":2,"games":0,"files":1}"#.to_vec()); let found = std::mem::replace(&mut u.found, J::Null); u.act(Hit::From(true), &s);
        let b = sent(&u.act(Hit::Next, &s)); assert!(*b[0].1.get("desktop") == J::Bool(true) && ["apps", "games", "folders", "an", "gn", "fn"].iter().all(|k| b[0].1.get(k).js() == "[]"));
        u.busy = false; u.found = found; u.act(Hit::From(false), &s); let b = sent(&u.act(Hit::Next, &s)); assert!(!b[0].1.has("desktop") && b[0].1.get("apps").js() == "[0]");
        // later, from Settings: only the list, and nothing else of yours is touched
        let done = J::parse(r#"{"setupDone":true,"extras":[]}"#); u.busy = false; u.show(&done); assert!(u.step == LAST && u.list); u.on_net("found", br#"{"apps":[{"name":"A","on":true}],"games":[],"folders":[]}"#.to_vec());
        let b = sent(&u.act(Hit::Next, &done)); assert!(!b[0].1.has("bar") && !b[0].1.has("updates")); assert!(sent(&u.act(Hit::Skip, &done)).is_empty());
    }
}
