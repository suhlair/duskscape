// ---- perch2's Settings and Tweaks pages, drawn natively (were pages\main\html\customize.html and tweaks.html,
// js\render.js, themes.js and tweaks.js, css\panels.css, settings.css and tweaks.css) ----
// Drawn by the native Home in the page area, scrolled there. Settings saves through the hub as the page did (POST
// /settings, only what changed); its colour and file pickers are Windows' own dialogs (ncontrols.rs; main thread stays free: they run
// on a thread of their own, nhome.rs pick_dialog). Edit look's editor is neditor.rs. Tweaks asks the hub's /tweaks
// routes; what each tweak is called and says comes from scripts\tweaks.ps1.
use crate::gfx::{self, hex, rect, rgba, Font, Line};
use crate::json::J;
use crate::ncontrols::{Did, Mouse, Slider, TextField};
use crate::nsearch::Action;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

const GOLD: D2D1_COLOR_F = rgba(0xf5, 0xc5, 0x18, 1.0);
const SWATCHES: [&str; 8] = ["#e8173f", "#ff7a1a", "#f5c518", "#22c55e", "#06b6d4", "#3b82f6", "#8b5cf6", "#ec4899"];
pub const PRESETS: [(&str, &str, &str); 6] = [("Crimson", "#e8173f", "#0b0b0d"), ("Ocean", "#3b82f6", "#070b14"), ("Violet", "#8b5cf6", "#0c0a14"), ("Mint", "#22c55e", "#07110c"), ("Sunset", "#ff7a1a", "#120a07"), ("Mono", "#d4d4d8", "#0a0a0a")];
const MORE: [(&str, &str, &str); 8] = [("Sakura", "#f472b6", "#140a10"), ("Gold", "#f5c518", "#0f0d06"), ("Ice", "#67e8f9", "#061014"), ("Forest", "#4ade80", "#08100a"), ("Ember", "#ef4444", "#140807"), ("Midnight", "#6366f1", "#05060f"), ("Slate", "#94a3b8", "#0d1117"), ("Grape", "#c084fc", "#10071a")];
const STYLES: [(&str, &str); 3] = [("mix", "Mix"), ("solid", "Solid"), ("neon", "Neon")];
const PAIRS: [(&str, &str); 6] = [("capri", "Capri"), ("blue", "Blue"), ("purple", "Purple"), ("orange", "Orange"), ("gold", "Gold"), ("cover", "Cover")]; // Neon colours (gfx::pair)
const NAVS: [(&str, &str); 2] = [("", "Words"), ("dots", "Dots")];
const ANIMS: [(&str, &str); 4] = [("full", "Full"), ("aniv2", "Punchy"), ("subtle", "Subtle"), ("off", "Off")]; // how things glide when they change (anim.rs)
const SHUFFLE: [(&str, &str); 3] = [("", "Off"), ("each", "Each time"), ("timed", "Every 25 min")]; // Shuffle favourites (hub\settings.rs reshuffle; 25 = shuffleMins)
const QUEUES: [(&str, &str); 4] = [("line", "Line"), ("left", "Left"), ("volume", "By volume"), ("round", "Round")];
const LAYOUTS: [(&str, &str); 5] = [("split", "Cover"), ("minimal", "Minimal"), ("stage", "Stage"), ("headline", "Headline"), ("blank", "Empty")]; 
const SIZES: [(&str, &str); 3] = [("s", "Small"), ("m", "Medium"), ("l", "Large")];
const VIEWS: [(&str, &str); 2] = [("covers", "Covers"), ("icons", "Icons")];
// Settings > Background (nwall.rs)
const WFPS: [(&str, &str); 5] = [("15", "15"), ("24", "24"), ("30", "30"), ("60", "60"), ("max", "Max")];
const WSIZE: [(&str, &str); 3] = [("full", "Full"), ("half", "Half"), ("quarter", "Quarter")];
const WSPEED: [(&str, &str); 5] = [("0.5", "0.5x"), ("0.75", "0.75x"), ("1", "1x"), ("1.5", "1.5x"), ("2", "2x")];
const WBATT: [(&str, &str); 2] = [("", "Keep moving"), ("pause", "Pause")];
const WFIT: [(&str, &str); 4] = [("fill", "Fill"), ("fit", "Fit"), ("stretch", "Stretch"), ("centre", "Centre")];
const WSLIDE: [(&str, &str); 5] = [("1", "1 min"), ("5", "5 min"), ("15", "15 min"), ("30", "30 min"), ("60", "1 hour")];
const WMOTION: [(&str, &str); 3] = [("", "Off"), ("drift", "Drift"), ("mouse", "Follow mouse")];
const BLOOK: [(&str, &str); 5] = [("", "Normal"), ("clear", "Clear"), ("blur", "Blurred"), ("frost", "Frosted"), ("solid", "Solid")];
const BSEARCH: [(&str, &str); 5] = [("", "The same"), ("clear", "Clear"), ("blur", "Blurred"), ("frost", "Frosted"), ("solid", "Solid")];
const WBEAT: [(&str, &str); 4] = [("", "Off"), ("glow", "Glow"), ("zoom", "Zoom"), ("both", "Both")];
const WDUST: [(&str, &str); 5] = [("", "Off"), ("dust", "Dust"), ("snow", "Snow"), ("bokeh", "Bokeh"), ("stars", "Stars")];
const WINK: [(&str, &str); 3] = [("", "Off"), ("water", "In water"), ("bubble", "Bubbles")];
const WINKC: [(&str, &str); 3] = [("silver", "Silver and gold"), ("cover", "Album cover"), ("change", "Changing")];
const WRINGS: [(&str, &str); 4] = [("", "Off"), ("silk", "Silk"), ("chrome", "Chrome"), ("bars", "Bars")];
const WRSHAPE: [(&str, &str); 2] = [("bands", "Full bands"), ("lines", "Lines")];
const WRIDLE: [(&str, &str); 2] = [("settle", "Stop"), ("drift", "Keep moving")];
const WOTHER: [(&str, &str); 3] = [("", "Same"), ("none", "Plain"), ("own", "Their own")];
const KEYS: [(&str, &str); 3] = [("off", "Off"), ("colour", "Album colour"), ("glow", "Album glow")]; // a Wooting keyboard's lights (wooting.rs)
const MODES: [&str; 3] = ["Tweaks", "Startup apps", "Advice for this PC"];

// whole looks that come with duskscape.: their folder in gallery\themes, and name
pub const READY_PX: (u32, u32) = (480, 270); // a READY picture's size (a card is at most ~250 wide: twice that for sharp screens)
const READY: [(&str, &str); 14] = [("starry", "Starry"), ("dusk-dunes", "Dusk Dunes"), ("northern-lake", "Northern Lake"), ("evening-blossom", "Evening Blossom"), ("paper-moon", "Paper Moon"), ("rainy-window", "Rainy Window"), ("clay", "Clay"), ("pinewood", "Pinewood"),
    ("low-orbit", "Low Orbit"), ("neon-night", "Neon Night"), ("album-glow", "Album Glow"), ("night-snow", "Night Snow"), ("slate", "Slate"), ("ink", "Ink")];
#[path = "ncustom.rs"] mod ncustom; // the Settings page
pub use ncustom::has_words;

#[derive(Clone, PartialEq)]
enum Hit { Pick(&'static str, String), Btn(&'static str, usize), Flip(&'static str, &'static str), Slide(usize), Mode(usize), Tw(usize), Info(usize), Start(usize), App(usize), Want(usize), More, Done, Find, Fps, Go(usize), Why(&'static str) } // Find: Settings' search box; Why: a setting that is blocked, and by what
struct Fonts { lite: Font, gh: Font, body: Font, body_b: Font, p: Font, b: Font, head: Font, row: Font, small: Font, adm: Font, strong: Font, cap_c: Font }
use crate::gfx::lu;
use crate::nhome::fly_page;
fn mix(a: D2D1_COLOR_F, t: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { a: a.a * t, ..a } }

pub struct Pages {
    pub set: crate::nsettings::Settings, sect: usize, trail: Vec<(usize, f32)>, more_on: bool, fps: TextField, fps_on: bool, // Settings: its lists (nsettings.rs), the page open (ncustom.rs PAGES), the ones behind it and where they stood, "More" unfolded, the frame rate being typed
    pub find: TextField, pub find_on: bool, // Settings' (and Tweaks') search box, and whether it has the keys
    for_page: String, scroll: f32, scroll_max: f32, pub fly: f32, // fly: look switch "flyinpages" (0: off; nhome sets it before each draw)
    fonts: Option<Fonts>, spots: Vec<(D2D_RECT_F, Hit)>, pub mouse: Option<(f32, f32)>, down: Option<Hit>, hov_was: Option<Hit>,
    mine: Option<(String, String)>,        // (the eight more themes) the colours from before the first pick, for "Back to my colours"
    bright: [Slider; 5], bright_sent: Instant, later: Vec<Action>, // Album background's brightness, and the keyboard lights': sent while dragged (~12 a second), and when let go, with the next frame
    mode: usize, tweaks: J, apps: J, tips: J, pc: String, start: J, asked_apps: bool, asked_start: bool,
    more: bool, open: HashSet<String>, result: String, // Tweaks: "More" unfolded; the tweaks showing their Details; how the last change went
    picks: J, note: String, skip: HashSet<String>, // "Check my PC": what it found (Null: not asked, Bool: checking), what to do first, and the ones unticked
    was_on: Option<HashSet<String>>, done: bool, // the tweaks on when the page opened (folded away: one switched on since stays where it is), and that fold open
    tick: HashSet<String>, sure: Option<(Hit, Instant)>, // the ticked apps; a button waiting for its second click (3s)
    wraps: HashMap<(String, u32, bool), (Line, u32)>,     // pill labels wrapped and centred, by width
    ready: Vec<Option<(gfx::Px, Option<ID2D1Bitmap>)>>, // the READY themes' pictures: asked for when Settings > Themes opens, let go with the page
    waiting: Option<J>, shot: Option<(gfx::Px, Option<ID2D1Bitmap>)>, undo_ok: bool, undo_days: u64, assoc: Option<bool>, // (undo_days: how long ago that look was kept) Settings > Themes: (assoc: theme files open with duskscape.) a theme being looked at before it is used (the hub's /theme/check), its screenshot; a theme was used (Put my old look back)
}
impl Pages {
    pub fn new() -> Pages {
        let mut fps = TextField::new("Other"); fps.max = 3;
        Pages { set: crate::nsettings::Settings::new(), sect: 0, trail: vec![], more_on: false, fps, fps_on: false, find: TextField::new("Search settings"), find_on: false, for_page: String::new(), scroll: 0.0, scroll_max: 0.0, fly: 0.0, fonts: None, spots: vec![], mouse: None, down: None, hov_was: None, mine: None,
            mode: 0, tweaks: J::Null, apps: J::Null, tips: J::Null, pc: String::new(), start: J::Null, asked_apps: false, asked_start: false, more: false, open: HashSet::new(), result: String::new(),
            picks: J::Null, note: String::new(), skip: HashSet::new(), was_on: None, done: false, tick: HashSet::new(), sure: None, wraps: HashMap::new(), bright: [Slider::new(0.5), Slider::new(0.78), Slider::new(0.52), Slider::new(0.5), Slider::new(0.475)], bright_sent: Instant::now(), later: vec![], ready: vec![], waiting: None, shot: None, undo_ok: false, undo_days: 0, assoc: None }
    }
    pub fn forget(&mut self) { self.set.forget(); self.wraps.clear(); for s in self.ready.iter_mut().chain(std::iter::once(&mut self.shot)).flatten() { s.1 = None; } }
    fn ask(what: &str, path: &str) -> Action { Action::Ask(format!("p:{what}"), path.into(), false) }
    // a ready-made look's picture, already unpacked to READY_PX (nhome\data.rs)
    pub fn ready_px(&mut self, n: &str, px: Vec<u8>) { if let Some(r) = n.parse::<usize>().ok().and_then(|n| self.ready.get_mut(n)) { *r = Some((gfx::Px { w: READY_PX.0, h: READY_PX.1, px }, None)); } }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) -> Vec<Action> {
        let text = String::from_utf8_lossy(&body).to_string();
        let j = J::parse(&text);
        let mut out = vec![Action::Redraw];
        match what {
            "tweaks" => { if j.get("tweaks") != &J::Null { self.tweaks = j.get("tweaks").clone(); } else if self.tweaks == J::Null { self.tweaks = J::Bool(false); } self.note_on(); } // (Bool(false): asked, the script did not answer)
            "twcheck" => { if self.picks != J::Null { // (Null: "Not now" pressed meanwhile)
                self.picks = J::Null; self.note = j.get("note").str().into();
                if !j.get("picks").is_arr() { self.result = "Couldn't check this PC, try again.".into(); }
                else if j.get("picks").arr().is_empty() { self.result = format!("Checked: nothing left that is worth changing on this PC. {}", self.note).trim().into(); }
                else { self.picks = j.get("picks").clone(); self.result.clear(); self.scroll = 0.0; }
            } }
            "twload" => { // a tweaks file: what it has on and is off here, as a list to tick (nothing changes until "Switch on"). Its ids are only compared with this PC's own list
                self.result.clear(); self.note.clear(); self.picks = J::Null; self.skip.clear(); self.scroll = 0.0;
                if !j.marked("Tweaks") || !j.get("on").is_arr() { self.result = "That is not a duskscape. tweaks file.".into(); return out; }
                let (mut picks, mut gone) = (vec![], 0);
                for id in j.get("on").arr() { match self.tweaks.arr().iter().find(|t| t.get("id").str() == id.str() && !t.get("gone").truthy()) {
                    None => gone += 1,
                    Some(t) => if !t.get("on").truthy() { picks.push(J::Obj(vec![("id".into(), J::Str(id.str().into())), ("why".into(), J::Str("On in your file.".into()))])); }
                } }
                let left = if gone > 0 { format!("{gone} in that file {} not offered by this version of duskscape., so left out.", if gone == 1 { "is" } else { "are" }) } else { String::new() };
                if picks.is_empty() { self.result = format!("Nothing to switch on: everything in that file is already on. {left}").trim().into(); } else { self.picks = J::Arr(picks); self.note = left; }
            }
            w if w.starts_with("twdo:") => { // a change the tweaks script made: the list as it stands now, what it did ("did") and what it could not ("failed")
                if j.get("tweaks") == &J::Null { self.result = "Couldn't confirm that change: the tweaks script did not answer. The list below shows how things stand now.".into(); out.push(Self::ask("tweaks", "/tweaks")); }
                else {
                    self.tweaks = j.get("tweaks").clone();
                    let of = |id: &J| self.tweaks.arr().iter().find(|t| t.get("id").str() == id.str());
                    let needs = |what: &str| j.get("did").arr().iter().filter(|id| of(id).is_some_and(|t| t.get("restart").str() == what)).count();
                    let bad: Vec<String> = j.get("failed").arr().iter().map(|id| of(id).map_or(id.str(), |t| t.get("name").str()).to_string()).collect();
                    // (said No to Windows' permission question: every one that failed is one that needed it)
                    let denied = !bad.is_empty() && j.get("failed").arr().iter().all(|id| of(id).is_some_and(|t| t.get("admin").truthy()));
                    self.result = result_line(&w[5..] == "1", j.get("did").arr().len(), needs("restart"), needs("signout"), &bad, denied);
                }
                out.push(Action::Toast(self.result.clone()));
            }
            "advice" => self.set_advice(&j),
            "apps" => { self.apps = j.get("apps").clone(); }
            "rm" => {
                if j.get("apps") == &J::Null { out.push(Action::Toast("Couldn't remove them, try again".into())); return out; } // (no list came back: nothing is known to be gone, keep the list and the ticks)
                self.apps = j.get("apps").clone(); self.tick.clear();
                out.push(Action::Toast(if !j.get("failed").arr().is_empty() { format!("Couldn't remove {} of them", j.get("failed").arr().len()) } else { "Removed. Most can be had again from the Microsoft Store".into() }));
            }
            "start" => { self.start = if j.get("apps") == &J::Null { J::Bool(false) } else { j.get("apps").clone() }; } // (Bool(false): the read failed)
            w if w.starts_with("su:") => {
                if j.get("apps") != &J::Null { self.start = j.get("apps").clone(); }
                if j.get("apps") == &J::Null || !j.get("failed").arr().is_empty() { out.push(Action::Toast(format!("Couldn't change {}", &w[3..]))); }
                if j.get("apps") == &J::Null { out.push(Self::ask("start", "/tweaks/startup")); } // (the switch flipped at once: read the truth again)
            }
            w if w.starts_with("color:") => { // a colour picked in Windows' dialog: "#rrggbb"
                let key = match &w[6..] { "bg" => "bg", "barTint" => "barTint", _ => "accent" };
                if text.len() == 7 && text.starts_with('#') { out.push(save(&[(key, J::Str(text))])); }
            }
            "theme" => { // a theme used (the hub checked it and answers with the settings, already taken as Home's own)
                self.undo_ok = true; out.push(Action::Toast("Theme on. To undo it, go to Settings, Themes".into()));
            }
            "canundo" => { self.undo_ok = j.get("on").truthy(); self.undo_days = j.get("days").num() as u64; }
            "reset" => { self.undo_ok = true; out.push(Action::Toast("Back to duskscape.'s default look".into())); }
            "undone" => { self.undo_ok = false; self.undo_days = 0; out.push(Action::Toast("Your old look is back".into())); }
            "assoc" => { self.assoc = Some(j.get("on").truthy()); }
            "waiting" => { if !j.get("bad").str().is_empty() || !j.is_obj() { return vec![]; } self.waiting = Some(j); self.shot = None; self.show_themes(); if self.waiting.as_ref().is_some_and(|w| w.get("shot").truthy()) { out.push(Self::ask("shot", "/theme/shot")); } out.push(Action::Home("themes".into())); } // (a theme to look at: Settings > Themes shows it, with Use it / Cancel)
            "shot" => { // its screenshot, kept no bigger than the card needs (twice, for sharp screens)
                let fit = gfx::size_of(&body).map(|(w, h)| { let k = (640.0 / w as f32).min(360.0 / h as f32).min(1.0); (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1)) });
                self.shot = gfx::decode(&body, fit, None).map(|p| (p, None));
            }
            _ => return vec![],
        }
        out
    }

    fn note_on(&mut self) { if self.was_on.is_none() && self.tweaks.is_arr() { self.was_on = Some(self.tweaks.arr().iter().filter(|t| t.get("on").truthy()).map(|t| t.get("id").str().to_string()).collect()); } }
    // what "Check my PC" found that is still off: each one's place in the list, and why
    fn picked(&self) -> Vec<(usize, String)> { self.picks.arr().iter().filter_map(|p| Some((self.tweaks.arr().iter().position(|t| t.get("id").str() == p.get("id").str() && !t.get("on").truthy())?, p.get("why").str().to_string()))).collect() }
    fn back(&self) -> Vec<&J> { self.tweaks.arr().iter().filter(|t| t.get("back").truthy()).collect() }
    fn set_advice(&mut self, j: &J) {
        let p = j.get("pc");
        self.pc = [p.get("cpu"), p.get("memory"), p.get("graphics"), p.get("board")].iter().map(|v| v.str()).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
        if p == &J::Null { self.pc = "Couldn't read this PC's parts. Click Advice again to try again.".into(); }
        self.tips = j.get("tips").clone();
    }

    // ---- drawing, in `view` (the page area); `s`: the settings; style: the look's own colours ----
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, page: &str, view: D2D_RECT_F, acc: D2D1_COLOR_F, s: &J, pill: (D2D1_COLOR_F, D2D1_COLOR_F), edge: D2D1_COLOR_F) -> Vec<Action> {
        let mut out = std::mem::take(&mut self.later);
        if self.for_page != page { // just opened: read what it shows
            if self.for_page == "custom" { self.blur(); self.set_section(""); out.append(&mut self.later); } // (Settings to Tweaks: what was being typed is saved, and Settings opens on its list next time)
            if !self.for_page.is_empty() { self.scroll = 0.0; } self.for_page = page.into(); self.sure = None; // (the first page: a snapshot's --tw-scroll stays)
            if page == "tweaks" { self.result.clear(); self.asked_start = false; self.asked_apps = false; self.tick.clear(); self.start = J::Null; self.apps = J::Null; self.picks = J::Null; self.was_on = None; self.done = false; } // (opened again: ask the lists again)
            self.ready.clear();
            if page == "custom" { out.extend(self.set.show()); }
            if page == "custom" { out.push(Self::ask("canundo", "/theme/undo")); } // (is a look from before a theme kept? also after a restart)
            if page == "custom" && self.assoc.is_none() { out.push(Self::ask("assoc", "/theme/assoc")); } // (are theme files opened by duskscape.? Windows' own answer)
            if page == "tweaks" { out.push(Self::ask("tweaks", "/tweaks")); if self.tips == J::Null { self.tips = J::Arr(vec![]); out.push(Self::ask("advice", "/tweaks/advice")); } }
        }
        if page == "custom" && self.shows_themes() && self.ready.is_empty() { self.ready.resize_with(READY.len(), || None); out.extend(READY.iter().enumerate().map(|(n, t)| Self::ask(&format!("ready:{n}"), &format!("/theme/ready/{}.jpg", t.0)))); }
        if gfx::fonts_stale("pages", 0) { self.fonts = None; } // (Edit look's "one font for everything")
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |w, sz| gfx::font(t, w, sz);
            let made = (|| Some(Fonts { lite: f(400, 14.0)?, gh: f(600, 17.0)?, body: f(400, 16.0)?, body_b: f(600, 16.0)?, p: f(400, 13.0)?, b: f(600, 14.0)?, head: f(600, 15.0)?, row: f(500, 14.0)?, small: f(400, 12.0)?,
                adm: f(500, 11.0)?, strong: f(700, 14.0)?, cap_c: gfx::font("Cascadia Mono", 500, 11.0)? }))();
            match made { Some(m) => self.fonts = Some(m), None => return out } // (no fonts: skip this frame, don't crash) // (cap_c: the details under a tweak)
        }
        self.spots.clear(); self.set.mouse = self.mouse; self.set.no_spots();
        let hint = if page == "tweaks" { "Search tweaks" } else { "Search settings" }; if self.find.placeholder != hint { self.find.placeholder = hint.into(); } // (the two pages share one box)
        let base = { let mut b = gfx::Matrix3x2::default(); unsafe { rt.GetTransform(&mut b); } b };
        unsafe { rt.PushAxisAlignedClip(&view, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        // the page: padding 10 56 24, its content centred (Settings: up to 1300 wide; Tweaks: 1400), a scrollbar 6 wide when it scrolls
        let w = view.right - view.left - if self.scroll_max > 0.0 { 6.0 } else { 0.0 };
        let (maxw, top_pad) = if page == "tweaks" { (1400.0, 6.0) } else { (1300.0, 0.0) };
        let cw = (w - 112.0).min(maxw);
        let x0 = view.left + (w - cw) / 2.0;
        let at = self.scroll + crate::anim::glide("pages.scroll"); // (where it is drawn: the wheel glides)
        let y0 = view.top + 10.0 + top_pad - at;
        let h = if page == "tweaks" { self.tweaks_page(rt, x0, y0, cw, view, acc, pill, edge, &mut out) } else { self.custom_page(rt, x0, y0, cw, view, acc, s, pill, edge, &mut out) };
        unsafe { rt.SetTransform(&base); } // (the parts flew; the scrollbar and what follows do not)
        let total = 10.0 + top_pad + h + 24.0;
        self.scroll_max = (total - (view.bottom - view.top)).max(0.0);
        if self.scroll > self.scroll_max { self.scroll = self.scroll_max; out.push(Action::Redraw); } // (drawn too far down: once more, no blank space)
        unsafe { rt.PopAxisAlignedClip(); }
        if self.scroll_max > 0.0 {
            let vh = view.bottom - view.top; let th = (vh * vh / (vh + self.scroll_max)).max(18.0);
            gfx::fill(rt, rect(view.right - 6.0, view.top + (at / self.scroll_max).clamp(0.0, 1.0) * (vh - th), 6.0, th), 3.0, hex("#9a9aa455", 1.0));
        }
        out
    }

    // a card (.ccard / .twset): a line along the top of `r`
    fn card(rt: &ID2D1RenderTarget, r: D2D_RECT_F, edge: D2D1_COLOR_F) { gfx::fill(rt, rect(r.left, r.top, r.right - r.left, 1.0), 0.0, edge); }
    fn wrapped(&mut self, label: &str, w: f32, bold: bool) -> Option<(Line, u32)> {
        let key = (label.to_string(), (w * 4.0) as u32, bold);
        if let Some(v) = self.wraps.get(&key) { return Some(v.clone()); }
        let f = self.fonts.as_ref()?;
        let (l, n) = gfx::lines(if bold { &f.body_b } else { &f.body }, label, w.max(1.0), lu(22.4), 0.0, 4)?;
        unsafe { let _ = l.layout.SetTextAlignment(windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER); }
        if self.wraps.len() > 400 { self.wraps.clear(); }
        self.wraps.insert(key, (l.clone(), n));
        Some((l, n))
    }
    // one pill: lit = chosen (accent, bold); hovered: the accent edge. `dot`: a small colour dot (or a two-colour chip) before the words
    #[allow(clippy::too_many_arguments)]
    fn pill(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, label: &str, lit: bool, hit: Hit, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), dot: Option<(D2D1_COLOR_F, Option<D2D1_COLOR_F>)>, view: D2D_RECT_F) {
        let hov = self.hover_at(&r, view);
        if lit { gfx::fill(rt, r, 12.0, acc); } else { gfx::fill(rt, r, 12.0, if hov { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, r, 12.0, if hov { acc } else { pill.1 }); }
        let w = r.right - r.left;
        let Some((l, n)) = self.wrapped(label, w - 22.0, lit) else { return };
        let th = n as f32 * lu(22.4);
        if let Some((a, b)) = dot { // centred together with the words
            let (dw, lw) = (if b.is_some() { 22.0 } else { 12.0 }, l.width);
            let gx = r.left + (w - dw - 8.0 - lw) / 2.0;
            let cy = (r.top + r.bottom) / 2.0;
            match b {
                None => gfx::circle(rt, gx + 6.0, cy, 6.0, a),
                Some(bg) => { // linear-gradient(135deg, accent 50%, bg 50%) in a 22x14 chip with a faint edge
                    let c = rect(gx, cy - 7.0, 22.0, 14.0);
                    gfx::linear_at(rt, c, 4.0, a, bg, 135.0, 0.5); gfx::border(rt, c, 4.0, hex("#ffffff40", 1.0));
                }
            }
            let f = self.fonts.as_ref().unwrap();
            if let Some(l1) = gfx::line(if lit { &f.body_b } else { &f.body }, label, w - 22.0 - dw - 8.0, lu(22.4), 0.0) { gfx::text(rt, &l1, gx + dw + 8.0, r.top + (r.bottom - r.top - lu(22.4)) / 2.0, gfx::c_text()); }
        } else {
            gfx::text(rt, &l, r.left + 11.0, r.top + (r.bottom - r.top - th) / 2.0, gfx::c_text());
        }
        self.spots.push((vis(r, view), hit));
    }
    fn hover_at(&self, r: &D2D_RECT_F, view: D2D_RECT_F) -> bool { self.mouse.is_some_and(|(x, y)| x >= r.left && x < r.right && y >= r.top && y < r.bottom && y >= view.top && y < view.bottom) }

    // (Settings itself: ncustom.rs)

    // ---- Tweaks: one list grouped by what you get, each tweak in plain words (what you gain, what it costs, how it
    // stands, Undo). Only what is still off shows; what is on, and the ones with a real trade-off ("More"), are folded
    // away. "Check my PC" shows its own short list in their place. Then Startup apps and Advice. The words
    // and the technical "Details" come from scripts\tweaks.ps1. ----
    #[allow(clippy::too_many_arguments)]
    fn tweaks_page(&mut self, rt: &ID2D1RenderTarget, x0: f32, y0: f32, cw: f32, view: D2D_RECT_F, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), edge: D2D1_COLOR_F, out: &mut Vec<Action>) -> f32 {
        let f = self.fonts.as_ref().unwrap() as *const Fonts; let f = unsafe { &*f };
        let base = { let mut b = gfx::Matrix3x2::default(); unsafe { rt.GetTransform(&mut b); } b }; let fly = self.fly; let go = |dx: f32, dy: f32| unsafe { rt.SetTransform(&(gfx::Matrix3x2::translation(dx, dy) * base)) }; // (flyinpages: `go` shifts what is drawn next, off the transform the page came in with; clicks stay where parts land)
        let mut y = y0;
        let tw = (cw.min(560.0) - 16.0) / 3.0;
        for (n, name) in MODES.iter().enumerate() { let r = rect(x0 + n as f32 * (tw + 8.0), y, tw, 40.4); self.pill(rt, r, name, n == self.mode, Hit::Mode(n), acc, pill, None, view); }
        // the search box, at the right of the tabs (under them where there is no room): not while "Check my PC" or a file shows its own list
        if self.mode == 0 && self.tweaks.is_arr() && self.picked().is_empty() {
            let used = 3.0 * tw + 32.0; let room = cw - used; let beside = room >= 180.0;
            if !beside { y += 40.4 + 8.0; }
            let bw = if beside { room.min(300.0) } else { cw.min(300.0) };
            let fr = rect(if beside { x0 + cw - bw } else { x0 }, y + 2.2, bw, 36.0);
            let caret = self.find_on.then(|| self.find.blink());
            self.find.draw(rt, fr, &f.row, acc, caret); self.spots.push((vis(fr, view), Hit::Find));
        }
        y += 40.4 + 14.0;
        // a paragraph across the page: the page's one-sentence header (bright), or a quieter line
        let para = |rt: &ID2D1RenderTarget, t: &str, y: &mut f32, font: &Font, c: D2D1_COLOR_F| { if let Some((l, n)) = gfx::lines(font, t, cw.min(980.0), lu(19.6), 0.0, 4) { gfx::text(rt, &l, x0, *y, c); *y += n as f32 * lu(19.6) + 12.0; } };
        // the panels (sets) in columns at least 360 wide, 16 apart, balanced as CSS columns balance them
        let cols = (((cw + 16.0) / (360.0 + 16.0)).floor() as usize).clamp(1, 3);
        let colw = (cw - 16.0 * (cols as f32 - 1.0)) / cols as f32;
        // (flyinpages: tabs, words and buttons from the left; each column of panels is a part: the first from the left, the last from the right, one between from below)
        let col_go = |c: usize, sx: f32| { let i = c + 1; if cols == 1 || c == cols - 1 { go(fly_page(fly, i, view.right - sx + 60.0), 0.0) } else if c == 0 { go(-fly_page(fly, i, sx + colw + 60.0), 0.0) } else { go(0.0, fly_page(fly, i, view.bottom - view.top)) } };
        go(-fly_page(fly, 0, x0 + cw.min(980.0) + 60.0), 0.0);

        if self.mode == 2 { // ---- Advice: what only you can do, the most worthwhile first ----
            para(rt, "Things only you can do, because duskscape. can't reach them: memory speed, drivers, the screen. Most are free and take a few minutes.", &mut y, &f.lite, gfx::c_dim());
            para(rt, if self.pc.is_empty() { "Reading your PC's parts\u{2026}" } else { &self.pc }, &mut y, &f.p, gfx::c_dim());
            let kinds = [("do", "Worth doing", hex("#22c55e", 1.0)), ("care", "A real gain, but read it first", GOLD), ("info", "Good to know", gfx::c_dim())];
            let mut tips: Vec<(usize, &J)> = self.tips.arr().iter().map(|t| (kinds.iter().position(|k| k.0 == t.get("kind").str()).unwrap_or(2), t)).collect();
            tips.sort_by_key(|t| t.0);
            let heights: Vec<f32> = tips.iter().map(|(_, t)| { let a = gfx::lines(&f.strong, t.get("title").str(), colw - 32.0, lu(19.6), 0.0, 3).map_or(1, |l| l.1); let b = gfx::lines(&f.p, t.get("text").str(), colw - 32.0, lu(18.2), 0.0, 12).map_or(1, |l| l.1); 24.0 + 18.0 + a as f32 * lu(19.6) + 4.0 + b as f32 * lu(18.2) }).collect();
            let mut bottom = y;
            for (i, &(c, top)) in balance(&heights, 12.0, cols).iter().enumerate() {
                let (sx, sy, (k, t)) = (x0 + c as f32 * (colw + 16.0), y + top, tips[i]);
                col_go(c, sx);
                bottom = bottom.max(sy + heights[i]);
                let mut ty = sy + 12.0;
                if let Some(l) = gfx::line(&f.adm, kinds[k].1, colw - 32.0, lu(14.3), 0.0) { gfx::text(rt, &l, sx + 16.0, ty, kinds[k].2); ty += 18.0; }
                if let Some((l, n)) = gfx::lines(&f.strong, t.get("title").str(), colw - 32.0, lu(19.6), 0.0, 3) { gfx::text(rt, &l, sx + 16.0, ty, gfx::c_text()); ty += n as f32 * lu(19.6) + 4.0; }
                if let Some((l, _)) = gfx::lines(&f.p, t.get("text").str(), colw - 32.0, lu(18.2), 0.0, 12) { gfx::text(rt, &l, sx + 16.0, ty, gfx::c_dim()); }
            }
            return bottom - y0;
        }

        // a row: its name, one line on what you get, a smaller one on what it costs, then small print (how it stands,
        // what it needs, Undo, Details), and the switch or tick box at the right
        enum Right { Sw(bool), Tick(bool) }
        enum Meta<'a> { State(&'a str, bool), Tag(&'static str, bool), Link(&'static str, Hit), Undo(Hit) } // (bool: in the accent colour / in yellow; Undo: a small button, only on a tweak you changed)
        struct Row<'a> { name: String, gain: String, cost: String, meta: Vec<Meta<'a>>, detail: String, hit: Hit, right: Right }
        struct Set<'a> { title: String, count: String, rows: Vec<Row<'a>>, foot: Option<&'static str>, empty: Option<&'static str> }
        let found = self.picked(); // (what "Check my PC" picked: shown alone until it is switched on or put away)
        let mut main: Vec<Set> = vec![];
        let (mut done, mut more): (Vec<Set>, Vec<Set>) = (vec![], vec![]);
        let (mut done_n, mut more_n) = (0, 0);
        if self.mode == 1 {
            para(rt, "These open by themselves every time you sign in. Fewer of them means a quicker start, and you can still open any of them yourself. Flip a switch back whenever you like.", &mut y, &f.lite, gfx::c_dim());
            if !self.asked_start { self.asked_start = true; out.push(Self::ask("start", "/tweaks/startup")); }
            let list = self.start.arr();
            let rows = list.iter().enumerate().map(|(i, a)| { let on = a.get("on").truthy();
                Row { name: a.get("name").str().into(), gain: if on { "Opens by itself when you sign in." } else { "Stays closed until you open it." }.into(), cost: String::new(), detail: String::new(), hit: Hit::Start(i), right: Right::Sw(on),
                    meta: if a.get("admin").truthy() { vec![Meta::Tag("Asks for administrator", false)] } else { vec![] } } }).collect();
            let on = list.iter().filter(|a| a.get("on").truthy()).count();
            main.push(Set { title: "Open when you sign in".into(), count: if self.start == J::Null { "Looking\u{2026}".into() } else if self.start == J::Bool(false) { "Couldn't read this, try again later".into() } else if list.is_empty() { "Nothing here".into() } else { format!("{on} of {} on", list.len()) }, rows, foot: None, empty: None });
        } else {
            para(rt, "Small Windows settings for a faster, tidier, more private PC. Everything here can be undone.", &mut y, &f.lite, gfx::c_dim());
            if self.tweaks == J::Null { para(rt, "Checking your settings\u{2026}", &mut y, &f.p, gfx::c_dim()); }
            else if self.tweaks == J::Bool(false) { para(rt, "Couldn't read your settings, try again later.", &mut y, &f.p, gfx::c_dim()); }
            else {
                let want = found.iter().filter(|p| !self.skip.contains(self.tweaks.at(p.0).get("id").str())).count();
                let mine = self.tweaks.arr().iter().filter(|t| t.get("by").str() == "you").count();
                let sure = self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn("undoall", 0));
                // a row of buttons, `main` (if any) filled with the accent
                let row = |me: &mut Self, btns: &[(String, &'static str)], main: &str, y: &mut f32| { let mut bx = x0; for (label, b) in btns { let bw = gfx::width(if *b == main { &f.body_b } else { &f.body }, label, 0.0) + 34.0; if bx > x0 && bx + bw > x0 + cw { bx = x0; *y += 40.4 + 8.0; } me.pill(rt, rect(bx, *y, bw, 40.4), label, *b == main, Hit::Btn(b, 0), acc, pill, None, view); bx += bw + 8.0; } *y += 40.4 + 14.0; };
                if !found.is_empty() {
                    row(self, &[(if want == 0 { "Tick at least one".into() } else if want == found.len() { format!("Switch on {}", if want == 1 { "it".into() } else { format!("all {want}") }) } else { format!("Switch on the {want} ticked") }, "pickgo"), ("Not now".into(), "pickno")], "pickgo", &mut y);
                    if !self.note.is_empty() { para(rt, &self.note, &mut y, &f.p, GOLD); }
                } else {
                    let mut btns = vec![(if self.picks == J::Null { "Check my PC" } else { "Checking\u{2026}" }.to_string(), "check")];
                    if mine > 0 { btns.push((if sure { format!("Put {} back as {} was? Click again", if mine > 1 { format!("all {mine}") } else { "it".into() }, if mine > 1 { "they" } else { "it" }) } else { format!("Undo everything duskscape. changed ({mine})") }, "undoall")); }
                    btns.push(("Save my tweaks".into(), "twsave")); btns.push(("Load tweaks".into(), "twload"));
                    row(self, &btns, "check", &mut y);
                    let back: Vec<String> = self.back().iter().map(|t| t.get("name").str().to_string()).collect();
                    if !back.is_empty() { // switched on here once, and off again without duskscape.
                        para(rt, &format!("You switched {} on before, but Windows or another program set {} back: {}.", if back.len() == 1 { "this" } else { "these" }, if back.len() == 1 { "it" } else { "them" }, back.join(", ")), &mut y, &f.p, GOLD);
                        row(self, &[("Switch on again".into(), "again"), ("Leave off".into(), "leave")], "", &mut y);
                    }
                }
                if !self.result.is_empty() { // how the last change went
                    if let Some((l, n)) = gfx::lines(&f.b, &self.result, cw.min(980.0) - 16.0, lu(19.6), 0.0, 4) {
                        gfx::fill(rt, rect(x0, y + 2.0, 3.0, n as f32 * lu(19.6) - 4.0), 1.5, acc);
                        gfx::text(rt, &l, x0 + 12.0, y, gfx::c_text()); y += n as f32 * lu(19.6) + 14.0;
                    }
                }
                let all = self.tweaks.arr();
                let q = if found.is_empty() { self.find.value.trim().to_string() } else { String::new() }; let finding = !q.is_empty(); // (searching: every match in one list, whether on, off or under "More")
                for (i, t) in all.iter().enumerate() {
                    if finding && !tweak_has(t, &q) { continue; }
                    let (g, on, risky, id) = (t.get("group").str(), t.get("on").truthy(), t.get("level").str() == "more", t.get("id").str());
                    let why = found.iter().find(|p| p.0 == i).map(|p| p.1.as_str());
                    if !found.is_empty() && why.is_none() { continue; }
                    let old = why.is_none() && !finding && self.was_on.as_ref().is_some_and(|w| w.contains(id)); // (on since before the page opened)
                    let sets = if why.is_some() { &mut main } else if old { done_n += 1; &mut done } else if risky && !finding { more_n += 1; &mut more } else { &mut main };
                    if sets.last().map_or(true, |s| s.title != g) {
                        sets.push(Set { title: g.into(), count: String::new(), rows: vec![], foot: None, empty: None });
                    }
                    let mut meta = match t.get("by").str() { _ if why.is_some() => vec![Meta::State(why.unwrap_or(""), true)], "you" => vec![Meta::State("Changed by you", true), Meta::Undo(Hit::Tw(i))], "windows" if on => vec![Meta::State("Windows default", false)], _ if on => vec![Meta::State("Already set on this PC", false)], _ => vec![] };
                    if why.is_none() && recommended(t) { meta.push(Meta::Tag("Recommended", false)); }
                    match t.get("restart").str() { _ if on && self.was_on.as_ref().is_some_and(|w| w.contains(id)) => {} "restart" => meta.push(Meta::Tag("Needs a restart", true)), "signout" => meta.push(Meta::Tag("Needs a sign-out", true)), _ => {} } // (on since before the page opened: nothing left to sign out for)
                    if t.get("admin").truthy() { meta.push(Meta::Tag("Asks for administrator", true)); }
                    let open = self.open.contains(id);
                    if !t.get("detail").str().is_empty() { meta.push(Meta::Link(if open { "Hide details" } else { "Details" }, Hit::Info(i))); }
                    sets.last_mut().unwrap().rows.push(Row { name: t.get("name").str().into(), gain: t.get("gain").str().into(), cost: t.get("cost").str().into(), meta, hit: if why.is_some() { Hit::Want(i) } else { Hit::Tw(i) }, right: if why.is_some() { Right::Tick(!self.skip.contains(id)) } else { Right::Sw(on) },
                        detail: if open { format!("What it changes in Windows:\n{}", t.get("detail").str()) } else { String::new() } });
                }
                if found.is_empty() && main.is_empty() { para(rt, if finding { "No tweak matches that." } else { "Everything here is on." }, &mut y, &f.p, gfx::c_dim()); }
                if !self.asked_apps && self.more { self.asked_apps = true; out.push(Self::ask("apps", "/tweaks/apps")); }
                let rows: Vec<Row> = self.apps.arr().iter().enumerate().map(|(i, a)| Row { name: a.get("name").str().into(), gain: String::new(), cost: String::new(), meta: vec![], detail: String::new(), hit: Hit::App(i), right: Right::Tick(self.tick.contains(a.get("id").str())) }).collect();
                let empty = rows.is_empty();
                if found.is_empty() && !finding { more.push(Set { title: "Remove apps that came with Windows".into(), count: "tick, then remove".into(), rows, foot: if empty { None } else { Some("Remove the ticked apps") }, empty: if empty { Some("None of the usual preinstalled apps are on this PC (or still looking).") } else { None } }); }
            }
        }

        let pt = 17.0;
        for (part, sets) in [main, done, more].into_iter().enumerate() {
            if part > 0 {
                if sets.is_empty() { continue; }
                let (title, sub, shown, hit) = if part == 1 { (format!("Already on ({done_n})"), "Nothing to do here. Open it to see them, or to switch one off.".to_string(), self.done, Hit::Done) }
                    else { ("More, for experienced users".into(), format!("{more_n} stronger tweak{} that change the whole PC or give something up in return, and removing apps that came with Windows.", if more_n == 1 { "" } else { "s" }), self.more, Hit::More) };
                // the bar that opens them: what is behind it
                y += 6.0;
                go(-fly_page(fly, 0, x0 + cw + 60.0), 0.0); // (the "More" bar and its warning: with the tabs)
                let r = rect(x0, y, cw, 62.0);
                let hov = self.hover_at(&r, view);
                gfx::fill(rt, r, 12.0, if hov { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, r, 12.0, if hov { acc } else { pill.1 });
                if let Some(l) = gfx::line(&f.head, &title, cw - 80.0, lu(21.0), 0.0) { gfx::text(rt, &l, x0 + 16.0, y + 11.0, gfx::c_text()); }
                if let Some(l) = gfx::line(&f.small, &sub, cw - 80.0, lu(16.8), 0.0) { gfx::text(rt, &l, x0 + 16.0, y + 34.0, gfx::c_dim()); }
                gfx::svg_stroke(rt, if shown { "M6 15l6-6 6 6" } else { "M6 9l6 6 6-6" }, x0 + cw - 16.0 - 20.0, y + 21.0, 20.0, 2.0, gfx::c_dim());
                self.spots.push((vis(r, view), hit));
                y += 62.0;
                if !shown { y += 16.0; continue; }
                y += 14.0;
                if part == 2 { para(rt, "Read the small print on each one before you switch it on. Most of them make Windows ask for permission. Every one can still be undone here, except removing an app: the Microsoft Store has most of those if you want one back, but no longer Maps or 3D Viewer.", &mut y, &f.p, GOLD); }
                y += 2.0;
            }
            // each row laid out once: its lines, where its small print goes, its height
            const RP: f32 = 15.0; // (above and below a row's words)
            struct Laid { name: Option<(Line, u32)>, gain: Option<(Line, u32)>, cost: Option<(Line, u32)>, det: Option<(Line, u32)>, meta: Vec<(f32, f32, f32)>, meta_h: f32, h: f32 }
            let lay = |r: &Row| -> Laid {
                let lw = colw - 32.0 - 14.0 - if matches!(r.right, Right::Sw(_)) { 36.0 } else { 18.0 };
                let some = |font: &Font, t: &str, w: f32, lh: f32, max: u32| if t.is_empty() { None } else { gfx::lines(font, t, w, lh, 0.0, max) };
                let (name, gain, cost) = (some(&f.b, &r.name, lw, lu(19.6), 3), some(&f.p, &r.gain, lw, lu(18.2), 4), some(&f.small, &r.cost, lw, lu(16.8), 4));
                let det = some(&f.cap_c, &r.detail, colw - 32.0, 15.0, 30);
                // the small print flows left to right and wraps: (x, y, width) of each piece
                let (mut mx, mut my, mut meta) = (0.0f32, 0.0f32, vec![]);
                for m in &r.meta {
                    if matches!(m, Meta::Tag("Recommended", _)) { meta.push((0.0, 0.0, 0.0)); continue; } // (drawn as a green tick beside the name)
                    let w = match m { Meta::State(t, _) | Meta::Link(t, _) => gfx::width(&f.small, t, 0.0), Meta::Undo(_) => gfx::width(&f.small, "Undo", 0.0) + 28.0, Meta::Tag(t, _) => gfx::width(&f.adm, t, 0.0) + 14.0 };
                    if mx > 0.0 && mx + w > colw - 32.0 { mx = 0.0; my += 22.0; }
                    meta.push((mx, my, w)); mx += w + 10.0;
                }
                let meta_h = if r.meta.iter().all(|m| matches!(m, Meta::Tag("Recommended", _))) { 0.0 } else { 8.0 + my + 18.0 };
                let n = |l: &Option<(Line, u32)>, lh: f32, gap: f32| l.as_ref().map_or(0.0, |x| gap + x.1 as f32 * lh);
                let text_h = (n(&name, lu(19.6), 0.0) + n(&gain, lu(18.2), 2.0) + n(&cost, lu(16.8), 2.0)).max(20.0);
                Laid { h: 1.0 + RP + text_h + meta_h + n(&det, 15.0, 8.0) + RP, name, gain, cost, det, meta, meta_h }
            };
            let laid: Vec<Vec<Laid>> = sets.iter().map(|s| s.rows.iter().map(&lay).collect()).collect();
            let heights: Vec<f32> = sets.iter().zip(&laid).map(|(s, l)| pt + 47.0 + l.iter().map(|r| r.h).sum::<f32>() + if s.foot.is_some() { 8.0 + 42.4 + 14.0 } else { 0.0 } + if s.empty.is_some() { 4.0 + 18.85 + 14.0 } else { 0.0 }).collect();
            let mut bottom = y;
            for (i, &(c, top)) in balance(&heights, 16.0, cols).iter().enumerate() {
                let (sx, sy, set) = (x0 + c as f32 * (colw + 16.0), y + top, &sets[i]);
                col_go(c, sx);
                bottom = bottom.max(sy + heights[i]);
                gfx::fill(rt, rect(sx, sy, colw, heights[i]), 14.0, hex("#0a0b0e9e", 1.0)); // a dark sheet behind each group: white words on a see-through page were hard to read
                Self::card(rt, rect(sx, sy, colw, heights[i]), edge);
                let hy = sy + pt;
                if let Some(l) = gfx::line(&f.gh, &set.title, colw - 32.0 - 110.0, lu(23.8), 0.0) { gfx::text(rt, &l, sx + 16.0, hy + 14.0, gfx::c_text()); }
                if let Some(l) = gfx::line(&f.small, &set.count, 160.0, lu(16.8), 0.0) { gfx::text(rt, &l, sx + colw - 16.0 - l.width, hy + 18.0, gfx::c_dim()); }
                let mut ry = hy + 47.0;
                for (r, l) in set.rows.iter().zip(&laid[i]) {
                    gfx::fill(rt, rect(sx, ry, colw, 1.0), 0.0, hex("#ffffff0d", 1.0));
                    // a click on the name, the words under it or the switch flips it; the small print has its own links
                    let n = |l: &Option<(Line, u32)>, lh: f32, gap: f32| l.as_ref().map_or(0.0, |x| gap + x.1 as f32 * lh);
                    let text_h = (n(&l.name, lu(19.6), 0.0) + n(&l.gain, lu(18.2), 2.0) + n(&l.cost, lu(16.8), 2.0)).max(20.0);
                    let tap = rect(sx, ry + 1.0, colw, RP + text_h + if l.meta.is_empty() && l.det.is_none() { RP } else { 4.0 });
                    let hov = self.hover_at(&tap, view);
                    if hov { gfx::fill(rt, tap, 0.0, hex("#ffffff08", 1.0)); }
                    self.spots.push((vis(tap, view), r.hit.clone()));
                    let mut ty = ry + 1.0 + RP;
                    if let Some((t, k)) = &l.name {
                        gfx::text(rt, t, sx + 16.0, ty, gfx::c_text());
                        if r.meta.iter().any(|m| matches!(m, Meta::Tag("Recommended", _))) { // a green tick beside the name; under the mouse it says what it means
                            let green = hex("#34d399", 1.0);
                            let tr = rect(sx + 16.0 + t.width + 6.0, ty, 20.0, 20.0);
                            gfx::svg_stroke(rt, "M5 12.5l4.5 4.5L19 7.5", tr.left + 1.0, tr.top + 1.0, 18.0, 2.4, green);
                            if self.hover_at(&tr, view) {
                                let w = gfx::width(&f.adm, "RECOMMENDED", 0.0) + 16.0;
                                let lr = rect(tr.right + 4.0, tr.top, w, 20.0);
                                gfx::fill(rt, lr, 10.0, hex("#0b1410", 1.0)); gfx::ring_box(rt, lr, 10.0, 1.0, mix(green, 0.6));
                                if let Some(tl) = gfx::line(&f.adm, "RECOMMENDED", w, lu(14.3), 0.0) { gfx::text(rt, &tl, lr.left + 8.0, lr.top + 3.0, green); }
                            }
                        }
                        ty += *k as f32 * lu(19.6);
                    }
                    if let Some((t, k)) = &l.gain { gfx::text(rt, t, sx + 16.0, ty + 2.0, mix(gfx::c_text(), 0.8)); ty += 2.0 + *k as f32 * lu(18.2); }
                    if let Some((t, k)) = &l.cost { gfx::text(rt, t, sx + 16.0, ty + 2.0, gfx::c_dim()); ty += 2.0 + *k as f32 * lu(16.8); }
                    let ty = ry + 1.0 + RP + text_h.max(ty - ry - 1.0 - RP);
                    for (m, &(mx, my, w)) in r.meta.iter().zip(&l.meta) {
                        let (px, py) = (sx + 16.0 + mx, ty + 8.0 + my);
                        match m {
                            Meta::State(t, lit) => { if let Some(tl) = gfx::line(&f.small, t, w + 2.0, lu(16.8), 0.0) { gfx::text(rt, &tl, px, py + 1.0, if *lit { acc } else { gfx::c_dim() }); } }
                            Meta::Tag("Recommended", _) => {}
                            Meta::Tag(t, warn) => {
                                gfx::ring_box(rt, rect(px, py, w, 18.0), 9.0, 1.0, if *warn { mix(GOLD, 0.55) } else { mix(gfx::c_dim(), 0.55) });
                                if let Some(tl) = gfx::line(&f.adm, t, w, lu(14.3), 0.0) { gfx::text(rt, &tl, px + 7.0, py + 2.0, if *warn { GOLD } else { gfx::c_dim() }); }
                            }
                            Meta::Link(t, hit) => { // (Details: quiet, the accent and an underline only under the mouse)
                                let lr = rect(px - 3.0, py - 2.0, w + 6.0, 22.0);
                                let hv = self.hover_at(&lr, view);
                                let c = if hv { acc } else { mix(gfx::c_dim(), 0.85) };
                                if let Some(tl) = gfx::line(&f.small, t, w + 2.0, lu(16.8), 0.0) { gfx::text(rt, &tl, px, py + 1.0, c); }
                                if hv { gfx::fill(rt, rect(px, py + 16.0, w, 1.0), 0.0, mix(c, 0.6)); }
                                self.spots.push((vis(lr, view), hit.clone()));
                            }
                            Meta::Undo(hit) => { // a small button with a turn-back arrow, only on a tweak you changed
                                let ur = rect(px, py, w, 18.0);
                                let hv = self.hover_at(&rect(px, py - 2.0, w, 22.0), view);
                                if hv { gfx::fill(rt, ur, 9.0, mix(acc, 0.18)); }
                                gfx::ring_box(rt, ur, 9.0, 1.0, mix(acc, if hv { 1.0 } else { 0.6 }));
                                gfx::svg_stroke(rt, "M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11", px + 6.0, py + 3.0, 12.0, 2.4, acc);
                                if let Some(tl) = gfx::line(&f.small, "Undo", w, lu(16.8), 0.0) { gfx::text(rt, &tl, px + 21.0, py + 0.5, acc); }
                                self.spots.push((vis(rect(px, py - 2.0, w, 22.0), view), hit.clone()));
                            }
                        }
                    }
                    if let Some((t, _)) = &l.det { gfx::text(rt, t, sx + 16.0, ty + l.meta_h + 8.0, gfx::c_dim()); }
                    match r.right {
                        Right::Sw(on) => crate::ncontrols::switch(rt, rect(sx + colw - 16.0 - 36.0, ry + 1.0 + RP, 36.0, 20.0), on, hov, acc),
                        Right::Tick(on) => {
                            let b = rect(sx + colw - 16.0 - 18.0, ry + 2.0 + RP, 18.0, 18.0);
                            if on { gfx::fill(rt, b, 3.0, acc); gfx::svg_stroke(rt, "M5 12l5 5 9-10", b.left + 2.0, b.top + 2.0, 14.0, 3.0, rgba(255, 255, 255, 1.0)); }
                            else { gfx::fill(rt, b, 3.0, rgba(255, 255, 255, 1.0)); gfx::border(rt, b, 3.0, rgba(0x76, 0x76, 0x76, 1.0)); }
                        }
                    }
                    ry += l.h;
                }
                if let Some(e) = set.empty { if let Some((l, _)) = gfx::lines(&f.p, e, colw - 32.0, lu(18.85), 0.0, 3) { gfx::text(rt, &l, sx + 16.0, ry + 4.0, gfx::c_dim()); } }
                if let Some(label) = set.foot {
                    let sure = self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn("remove", 0));
                    let b = rect(sx + 16.0, ry + 8.0, colw - 32.0, 42.4);
                    self.pill(rt, b, if sure { "Uninstall them? Click again" } else { label }, false, Hit::Btn("remove", 0), acc, pill, None, view);
                }
            }
            y = bottom + 16.0;
        }
        y - 16.0 - y0
    }

    fn hover(&self) -> Option<Hit> { let (x, y) = self.mouse?; self.spots.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|s| s.1.clone()) }
    pub fn over(&self) -> bool { self.hover().is_some() || self.set.over() }
    pub fn hand_cursor(&self) -> bool { self.hover().is_some_and(|h| !matches!(h, Hit::Find | Hit::Fps | Hit::Why(_))) || self.set.hand_cursor() }
    // the mouse moved: a redraw only when what it is over changed
    pub fn mouse_move(&mut self) -> bool {
        self.set.mouse = self.mouse;
        if self.set.drag() { return true; }
        if let (true, Some((x, y))) = (self.fps.dragging(), self.mouse) { return self.fps.on_mouse(Mouse::Drag, x, y, false) != Did::No; }
        if let (true, Some((x, y))) = (self.find.dragging(), self.mouse) { return self.find.on_mouse(Mouse::Drag, x, y, false) != Did::No; }
        if let (Some(n), Some((x, _))) = (self.bright.iter().position(|b| b.dragging()), self.mouse) {
            let d = self.bright[n].on_mouse(Mouse::Drag, x);
            // while dragging: sent ~12 times a second, so the backgrounds and the taskbar get brighter and darker as it moves
            if d == Did::Changed && self.bright_sent.elapsed() > Duration::from_millis(80) { self.bright_sent = Instant::now(); let a = self.bright_save(n); self.later.extend(a); }
            return d != Did::No;
        }
        let h = self.hover(); let changed = h != self.hov_was; self.hov_was = h; self.set.moved() || changed }
    // a panel came over the page in mid-drag: the slider stays where it is
    pub fn let_go(&mut self) { self.down = None; self.set.mouse_up(); self.fps.on_mouse(Mouse::Up, 0.0, 0.0, false); self.find.on_mouse(Mouse::Up, 0.0, 0.0, false); if let Some((x, _)) = self.mouse { for b in self.bright.iter_mut().filter(|b| b.dragging()) { b.on_mouse(Mouse::Up, x); } } }
    // another page is shown: coming back reads Tweaks again
    // a button not clicked again in time: its "Click again" goes away (true: draw it)
    pub fn tick(&mut self) -> bool { let late = self.sure.as_ref().is_some_and(|s| s.1.elapsed().as_secs_f32() >= 3.0); if late { self.sure = None; } self.set.tick() || late }
    // your colours kept for "Back to my colours", before a theme's: the first time, and again when you have picked your own since
    fn keep_mine(&mut self, s: &J) {
        let (a, b) = (s.get("accent").str(), s.get("bg").str());
        if self.mine.is_none() || !PRESETS.iter().chain(&MORE).any(|p| (p.1, p.2) == (a, b)) { self.mine = Some((a.into(), b.into())); }
    }
    // a box has the keys (the search, the weather's place, the frame rate), and its caret
    pub fn typing(&self) -> bool { self.find_on || self.set.city_on || self.fps_on }
    pub fn blink(&self) -> bool { if self.set.city_on { self.set.city.blink() } else if self.fps_on { self.fps.blink() } else { self.find.blink() } }
    // pressed beside everything on the page: what was being typed is saved. True: draw again
    pub fn blur(&mut self) -> bool { let was = self.typing(); self.find_on = false; self.fps_done(); let a = self.set.leave(); self.later.extend(a); was }
    // (each frame another page is drawn: what was typed and not saved yet is sent, Settings opens on its list again)
    pub fn left(&mut self) -> Vec<Action> {
        if self.for_page == "custom" { self.set_section(""); }
        self.blur(); self.for_page.clear(); self.ready.clear(); if self.find_on || !self.find.value.is_empty() { self.find.set(""); self.find_on = false; }
        std::mem::take(&mut self.later)
    }
    // a key while the search box has them: typed text, or the key's name. True: draw again. (Esc empties it, then lets go)
    pub fn find_key(&mut self, text: Option<&str>, key: &str, ctrl: bool, shift: bool) -> bool {
        if self.set.city_on { return match text { Some(t) => { self.set.typed(t); true } None => self.set.key(key, ctrl, shift) }; }
        if self.fps_on { return match (text, key) {
            (Some(t), _) => { let n: String = t.chars().filter(char::is_ascii_digit).collect(); !n.is_empty() && self.fps.on_char(&n) != Did::No }
            (_, "Enter") => { self.fps_done(); true } (_, "Escape") => { self.fps_on = false; true } // (Esc: as it was)
            _ => self.fps.on_key(key, ctrl, shift) != Did::No,
        }; }
        if text.is_none() && key == "Escape" { if self.find.value.is_empty() { self.find_on = false; } else { self.find.set(""); self.scroll = 0.0; } return true; }
        let d = match text { Some(t) => self.find.on_char(t), None => self.find.on_key(key, ctrl, shift) };
        if d == Did::Changed { self.scroll = 0.0; }
        d != Did::No
    }
    pub fn wheel(&mut self, dy: f32) -> bool { let to = (self.scroll - dy).clamp(0.0, self.scroll_max); if to != self.scroll { crate::anim::nudge("pages.scroll", self.scroll - to); self.scroll = to; return true; } false }
    pub fn press(&mut self) {
        self.down = self.hover(); self.set.mouse = self.mouse; self.set.press();
        if self.down != Some(Hit::Fps) { self.fps_done(); }
        else if let Some((x, y)) = self.mouse { let first = !self.fps_on; self.fps_on = true; self.fps.on_mouse(Mouse::Down, x, y, false); if first { self.fps.select_all(); } }
        self.find_on = self.down == Some(Hit::Find);
        if let (true, Some((x, y))) = (self.find_on, self.mouse) { self.find.on_mouse(Mouse::Down, x, y, false); }
        if let (Some(Hit::Slide(n)), Some((x, _))) = (self.down.clone(), self.mouse) { self.bright[n].on_mouse(Mouse::Down, x); self.bright_sent = Instant::now(); let a = self.bright_save(n); self.later.extend(a); }
    }
    fn bright_save(&self, n: usize) -> Vec<Action> { let (k, v) = self.bright_value(n); vec![save(&[(k, v)]), Action::Redraw] }
    fn bright_value(&self, n: usize) -> (&'static str, J) { // (1: the keyboard lights', 10..100 percent)
        let v = self.bright[n].value as f64;
        if n == 4 { return ("wallDim", J::Num((v * 80.0).round())); } // (4: how much darker the wallpaper is drawn, 0..80 percent)
        if n == 3 { return ("barSee", J::Num((v * 100.0).round())); } // (3: how see-through the taskbar is, percent)
        if n == 2 { return ("coverDetail", J::Num((v * 100.0).round() / 100.0)); } // (2: the album background's detail, 0 soft .. 1 sharp)
        if n == 1 { ("kbBright", J::Num((10.0 + 90.0 * v).round())) } else { ("coverBright", J::Num(((0.4 + 1.2 * v) * 100.0).round() / 100.0)) }
    }
    pub fn holding(&self) -> bool { self.bright.iter().any(|b| b.dragging()) }
    // the album background's slider being dragged, and its value now: the main screen shows it on every move, not only when the hub has saved it
    pub fn dragged(&self) -> Option<(&'static str, J)> { [0, 2, 4].into_iter().find(|&n| self.bright[n].dragging()).map(|n| self.bright_value(n)) }
    pub fn pressed(&self) -> bool { self.down.is_some() || self.set.pressed() }
    // (first what the press left to save: a number or a place typed)
    pub fn release(&mut self, s: &J) -> Vec<Action> { let mut a = self.set.take_later(); a.extend(std::mem::take(&mut self.later)); a.extend(if self.set.pressed() { self.down = None; self.set.release(s) } else { self.release_in(s) }); a }
    fn release_in(&mut self, s: &J) -> Vec<Action> {
        self.fps.on_mouse(Mouse::Up, 0.0, 0.0, false);
        if let Some(n) = self.bright.iter().position(|b| b.dragging()) { self.bright[n].on_mouse(Mouse::Up, 0.0); self.down = None; let mut a = std::mem::take(&mut self.later); a.extend(self.bright_save(n)); return a; } // (the brightness let go, anywhere: saved)
        self.find.on_mouse(Mouse::Up, 0.0, 0.0, false);
        let at = self.hover(); let down = self.down.take();
        if at != down { return vec![Action::Redraw]; }
        let Some(at) = at else { return vec![] };
        let flip = |key: &str, v: &str| { let mut l: Vec<String> = s.get(key).arr().iter().map(|x| x.str().to_string()).collect(); if l.iter().any(|x| x == v) { l.retain(|x| x != v); } else { l.push(v.to_string()); } J::Arr(l.into_iter().map(J::Str).collect()) };
        match at {
            Hit::Pick(key, v) => vec![save(&[(key, J::Str(v))])],
            Hit::Flip(key, id) => vec![save(&[(key, flip(key, id))])], // a switch: an id in the "beta" or "extras" list
            Hit::Slide(_) => vec![],
            Hit::Find | Hit::Fps => vec![Action::Redraw],
            Hit::Go(n) => { self.trail.push((if self.find.value.trim().is_empty() { self.sect } else { 0 }, self.scroll)); self.sect = n; self.more_on = false; self.scroll = 0.0; self.sure = None; self.find.set(""); self.find_on = false; vec![Action::Redraw] }
            Hit::Why(why) => vec![Action::Toast(why.into())],
            Hit::Btn(b, n) => match b {
                "accent" | "bg" => vec![Action::Dialog(if b == "bg" { "bg".into() } else { "accent".into() }, s.get(b).str().to_string())],
                "barTint" => vec![Action::Dialog("barTint".into(), if s.get(b).str().is_empty() { "#0c0c0f".into() } else { s.get(b).str().to_string() })],
                "tintoff" => vec![save(&[("barTint", J::Str(String::new()))])],
                "swatch" => vec![save(&[("accent", J::Str(SWATCHES[n].into()))])],
                "wallpaper" => vec![Action::Dialog("wallpaper".into(), String::new())],
                "wpoff" => vec![save(&[("wallpaper", J::Str(String::new()))])],
                "video" => vec![Action::Dialog("video".into(), String::new())],
                "vidoff" => vec![save(&[("wallVideo", J::Str(String::new()))])],
                "layer" => vec![Action::Dialog("layer".into(), s.get("wallLayers").js())],
                "layersoff" => vec![save(&[("wallLayers", J::Arr(vec![]))])],
                "slides" => vec![Action::Dialog("slides".into(), s.get("slideDir").str().to_string())],
                "slideoff" => vec![save(&[("slideDir", J::Str(String::new()))])],
                "wpoff2" => vec![save(&[("wallpaper2", J::Str(String::new()))])],
                "vidoff2" => vec![save(&[("wallVideo2", J::Str(String::new()))])],
                "slideoff2" => vec![save(&[("slideDir2", J::Str(String::new()))])],
                "video2" => vec![Action::Dialog("video2".into(), String::new())],
                "slides2" => vec![Action::Dialog("slides2".into(), s.get("slideDir2").str().to_string())],
                "wall2" => vec![Action::Dialog("wallpaper2".into(), String::new())],
                "preset" => { self.keep_mine(s); vec![save(&[("accent", J::Str(PRESETS[n].1.into())), ("bg", J::Str(PRESETS[n].2.into()))])] }
                "more" => { self.keep_mine(s); vec![save(&[("accent", J::Str(MORE[n].1.into())), ("bg", J::Str(MORE[n].2.into()))])] }
                "mine" => { let Some((a, b)) = self.mine.take() else { return vec![] }; vec![save(&[("accent", J::Str(a)), ("bg", J::Str(b))])] }
                "export" => vec![Action::Dialog("export".into(), String::new())],
                "ready" => vec![Action::Ask("p:waiting".into(), format!("/theme/ready/{}", READY[n].0), true)], // (shown first, as any theme file: Use it / Cancel)
                "load" => vec![Action::Dialog("theme".into(), String::new())],
                "tuse" => { self.waiting = None; self.shot = None; vec![Action::Dialog("tuse".into(), String::new()), Action::Redraw] }
                "tcancel" => { self.waiting = None; self.shot = None; vec![Action::Send("p:none".into(), "/theme/cancel".into(), "{}".into()), Action::Redraw] }
                "tundo" => match crate::gfx::confirm(&mut self.sure, Hit::Btn(b, 0), 3.0) { 0 => vec![], 1 => vec![Action::Redraw], _ => vec![Action::Dialog("tundo".into(), String::new()), Action::Redraw] }, // (asked twice: the look on screen now is not kept)
                "assoc" => { let on = self.assoc != Some(true); self.assoc = Some(on); vec![Action::Ask("p:assoc".into(), format!("/theme/assoc/{}", if on { "on" } else { "off" }), true), Action::Redraw] } // (flipped at once; the hub's answer is the truth)
                "edit" => vec![Action::EditLook],
                "twsave" => { // everything that is on and is not simply how Windows comes, whoever set it
                    let on: Vec<J> = self.tweaks.arr().iter().filter(|t| t.get("on").truthy() && !t.get("gone").truthy() && t.get("by").str() != "windows").map(|t| t.get("id").clone()).collect();
                    if on.is_empty() { return vec![Action::Toast("No tweaks are on yet, so there is nothing to save".into())]; }
                    vec![Action::Dialog("tweaksave".into(), J::Obj(vec![("duskscapeTweaks".into(), J::Num(1.0)), ("on".into(), J::Arr(on))]).pretty(2))]
                }
                "twload" => vec![Action::Dialog("tweakload".into(), String::new())],
                "check" => { if self.picks != J::Null { return vec![]; } self.find.set(""); self.picks = J::Bool(true); self.skip.clear(); self.result.clear(); vec![Self::ask("twcheck", "/tweaks/check"), Action::Redraw] }
                "pickno" => { self.picks = J::Null; self.scroll = 0.0; vec![Action::Redraw] }
                "pickgo" => {
                    let ids: Vec<String> = self.picked().iter().map(|p| self.tweaks.at(p.0).get("id").str().to_string()).filter(|i| !self.skip.contains(i)).collect();
                    if !ids.is_empty() { self.picks = J::Null; self.scroll = 0.0; } self.tw_do(true, ids)
                }
                "again" | "leave" => { let ids = self.back().iter().map(|t| t.get("id").str().to_string()).collect(); self.tw_do(b == "again", ids) } // (leave: undone, so the values are as before duskscape. and it is not mentioned again)
                "undoall" | "remove" => {
                    if b == "remove" && self.tick.is_empty() { return vec![Action::Toast("Tick an app first".into()), Action::Redraw]; }
                    match crate::gfx::confirm(&mut self.sure, Hit::Btn(b, 0), 3.0) { 0 => return vec![], 1 => return vec![Action::Redraw], _ => {} } // (older than 3s = a first click; 0: a double-click is not a confirm)
                    if b == "undoall" { // the script works out which: everything it holds an undo record for
                        if let J::Arr(v) = &mut self.tweaks { for t in v.iter_mut() { if t.get("by").str() == "you" { *t = t.clone().set("on", J::Bool(false)).set("by", J::Str("windows".into())); } } }
                        vec![Action::Ask("p:twdo:0".into(), "/tweaks/undo/all".into(), true), Action::Redraw]
                    } else {
                        let ids: Vec<String> = self.tick.iter().cloned().collect();
                        vec![Action::Toast("Removing\u{2026}".into()), Action::Ask("p:rm".into(), format!("/tweaks/remove/{}", ids.join(",")), true)]
                    }
                }
                _ => self.custom_btn(b, n, s),
            },
            Hit::Mode(n) => { self.mode = n; self.find.set(""); self.find_on = false; self.scroll = 0.0; self.sure = None; if n == 1 { self.asked_start = false; } if n == 2 && self.pc.starts_with("Couldn't") { self.pc.clear(); return vec![Self::ask("advice", "/tweaks/advice"), Action::Redraw]; } vec![Action::Redraw] }
            Hit::More => { self.more = !self.more; vec![Action::Redraw] }
            Hit::Done => { self.done = !self.done; vec![Action::Redraw] }
            Hit::Want(i) => { let id = self.tweaks.at(i).get("id").str().to_string(); if !id.is_empty() && !self.skip.remove(&id) { self.skip.insert(id); } vec![Action::Redraw] }
            Hit::Info(i) => { let id = self.tweaks.at(i).get("id").str().to_string(); if !id.is_empty() && !self.open.remove(&id) { self.open.insert(id); } vec![Action::Redraw] }
            Hit::Tw(i) => { let Some(t) = self.tweaks.arr().get(i) else { return vec![] }; let (on, id) = (t.get("on").truthy(), t.get("id").str().to_string()); self.tw_do(!on, vec![id]) }
            Hit::Start(i) => {
                let Some(a) = self.start.arr().get(i).cloned() else { return vec![] };
                let on = !a.get("on").truthy();
                if let J::Arr(v) = &mut self.start { if let Some(x) = v.get_mut(i) { *x = x.clone().set("on", J::Bool(on)); } } // (slides at once; the script confirms)
                vec![Action::Ask(format!("p:su:{}", a.get("name").str()), format!("/tweaks/startup/{}/{}", if on { "on" } else { "off" }, a.get("id").str()), true), Action::Redraw]
            }
            Hit::App(i) => { self.sure = None; let id = self.apps.at(i).get("id").str().to_string(); if !id.is_empty() && !self.tick.remove(&id) { self.tick.insert(id); } vec![Action::Redraw] }
        }
    }
    // switch tweaks on (apply) or off (undo): the switches slide at once, the script then says how it went
    fn tw_do(&mut self, apply: bool, ids: Vec<String>) -> Vec<Action> {
        if ids.is_empty() { return vec![]; }
        if let J::Arr(v) = &mut self.tweaks { for t in v.iter_mut() { if ids.iter().any(|i| i == t.get("id").str()) { *t = t.clone().set("on", J::Bool(apply)).set("back", J::Bool(false)).set("by", J::Str(if apply { "you" } else { "windows" }.into())); } } }
        vec![Action::Ask(format!("p:twdo:{}", apply as u8), format!("/tweaks/{}/{}", if apply { "apply" } else { "undo" }, ids.join(",")), true), Action::Redraw]
    }
}
impl Pages {
    // (the snapshot check: a mode, and everything Tweaks reads asked for at once, as it is drawn only at the end)
    pub fn set_mode(&mut self, n: usize) { self.mode = n.min(2); }
    pub fn scroll_to(&mut self, y: f32) { self.scroll = y; } // ("--tw-scroll N": scrolled that far, or to the end if that is nearer)
    // ("--tw-sample FILE": what the tweaks script printed, {"tweaks":..,"apps":..,"start":..,"pc":..,"tips":..}, with nothing
    // asked of the hub; "--tw-more": More unfolded, its first tweak's Details open, and a result line)
    pub fn demo(&mut self, j: &J, more: bool) {
        self.for_page = "tweaks".into(); self.asked_apps = true; self.asked_start = true;
        self.tweaks = j.get("tweaks").clone(); self.apps = j.get("apps").clone(); self.start = j.get("start").clone(); self.set_advice(j); self.note_on();
        self.picks = j.get("picks").clone(); self.note = j.get("note").str().into();
        if more {
            self.more = true; self.done = true; self.result = result_line(true, 4, 1, 0, &[], false);
            if let Some(t) = self.tweaks.arr().iter().find(|t| t.get("level").str() == "more") { self.open.insert(t.get("id").str().into()); }
        }
    }
    pub fn prime(&mut self) -> Vec<Action> {
        self.for_page = "tweaks".into(); self.tips = J::Arr(vec![]); self.asked_apps = true; self.asked_start = true;
        vec![Self::ask("tweaks", "/tweaks"), Self::ask("advice", "/tweaks/advice"), Self::ask("apps", "/tweaks/apps"), Self::ask("start", "/tweaks/startup")]
    }
}
// a tweak the search finds: every typed word somewhere in its name, its lines or its group
fn tweak_has(t: &J, q: &str) -> bool { has_words(&["name", "gain", "cost", "group"].map(|k| t.get(k).str()).join(" "), q) }
// a tweak that is safe for everyone, and off (a green tick beside its name)
fn recommended(t: &J) -> bool { t.get("level").str() == "safe" && t.get("rec").truthy() && !t.get("on").truthy() }
// The line under the page's buttons after a change: how many were made (or undone), what still needs a restart or a
// sign-out, and what was left alone (`denied`: because Windows' permission question was answered No).
fn result_line(apply: bool, n: usize, restart: usize, signout: usize, failed: &[String], denied: bool) -> String {
    let mut s = match (n, apply) {
        (0, _) => if failed.is_empty() { "Nothing needed changing.".to_string() } else { String::new() },
        (1, true) => "1 change made.".into(), (_, true) => format!("{n} changes made."),
        (1, false) => "1 change undone.".into(), (_, false) => format!("{n} changes undone."),
    };
    let of = |k: usize| if n == 1 { "it".to_string() } else { format!("{k} of them") };
    if restart > 0 { s += &format!(" Restart the PC to finish {}.", of(restart)); }
    if signout > 0 { s += &format!(" Sign out and back in to finish {}.", of(signout)); }
    if !failed.is_empty() {
        if !s.is_empty() { s.push(' '); }
        s += &format!("{}: {}.", if denied { "Left as it was, because Windows was not given permission" } else { "Could not be changed" }, failed.join(", "));
    }
    s
}
fn vis(r: D2D_RECT_F, view: D2D_RECT_F) -> D2D_RECT_F { D2D_RECT_F { top: r.top.max(view.top), bottom: r.bottom.min(view.bottom), ..r } }
// the settings saved (only these fields; the hub answers with them all)
fn save(f: &[(&str, J)]) -> Action {
    let body = J::Obj(f.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()).js();
    Action::Send("settings".into(), "/settings".into(), body)
}
// CSS columns, balanced: the panels kept in order, each column filled up to the lowest height that fits them all in `cols`
// columns. Returns each panel's column and its top in it.
fn balance(h: &[f32], gap: f32, cols: usize) -> Vec<(usize, f32)> {
    let fill = |limit: f32| -> Option<Vec<(usize, f32)>> {
        let (mut c, mut y, mut out) = (0usize, 0.0f32, vec![]);
        for &x in h {
            if y > 0.0 && y + x > limit + 0.5 { c += 1; y = 0.0; }
            if c >= cols { return None; }
            out.push((c, y)); y += x + gap;
        }
        Some(out)
    };
    let total: f32 = h.iter().map(|x| x + gap).sum();
    let mut limit = h.iter().cloned().fold(total / cols as f32 - gap, f32::max);
    for _ in 0..200 { if let Some(p) = fill(limit) { return p; } limit += 4.0; }
    fill(f32::MAX).unwrap_or_default()
}
#[cfg(test)]
mod tests {
    #[test]
    fn result_lines() {
        let r = super::result_line;
        assert_eq!(r(true, 4, 1, 0, &[], false), "4 changes made. Restart the PC to finish 1 of them.");
        assert_eq!(r(true, 1, 0, 1, &[], false), "1 change made. Sign out and back in to finish it.");
        assert_eq!(r(false, 3, 0, 0, &[], false), "3 changes undone.");
        assert_eq!(r(true, 0, 0, 0, &["Quicker shut down".into()], true), "Left as it was, because Windows was not given permission: Quicker shut down.");
        assert_eq!(r(true, 2, 0, 0, &["A".into(), "B".into()], false), "2 changes made. Could not be changed: A, B.");
        assert_eq!(r(false, 0, 0, 0, &[], false), "Nothing needed changing.");
    }
    // "Check my PC": only what is still off is offered, the unticked ones stay off, and one set back is mentioned until it is on again
    #[test]
    fn check_my_pc() {
        let mut p = super::Pages::new(); let r = super::D2D_RECT_F { left: 0.0, top: 0.0, right: 9.0, bottom: 9.0 };
        let btn = |p: &mut super::Pages, b| { let h = super::Hit::Btn(b, 0); p.spots = vec![(r, h.clone())]; p.mouse = Some((1.0, 1.0)); p.down = Some(h); p.release(&super::J::Null).iter().filter_map(|a| if let super::Action::Ask(_, path, _) = a { Some(path.clone()) } else { None }).collect::<String>() };
        p.demo(&super::J::parse(r#"{"tweaks":[{"id":"a","on":false},{"id":"b","on":true},{"id":"c","on":false,"back":true},{"id":"d","on":false}],"picks":[{"id":"a","why":"x"},{"id":"b","why":"x"},{"id":"d","why":"x"}]}"#), false);
        assert_eq!(p.picked().iter().map(|f| f.0).collect::<Vec<_>>(), [0, 3]); assert_eq!(p.back().len(), 1);
        p.skip.insert("d".into()); assert!(btn(&mut p, "pickgo").contains("/tweaks/apply/a")); assert!(p.picked().is_empty() && !p.tweaks.at(3).get("on").truthy());
        assert_eq!(btn(&mut p, "pickgo"), ""); assert!(btn(&mut p, "again").contains("/tweaks/apply/c") && p.back().is_empty());
    }
    // a tweaks file: only what this PC offers and has off is listed, nothing is switched on by loading; saving leaves out what Windows ships with
    #[test]
    fn tweaks_files() {
        let mut p = super::Pages::new(); let parse = super::J::parse;
        let list = r#"{"tweaks":[{"id":"a","on":false,"name":"Quiet sound"},{"id":"b","on":true,"by":"you"},{"id":"c","on":true,"by":"windows"},{"id":"d","on":false,"gone":true}]}"#;
        p.demo(&parse(list), false);
        let acts = p.on_net("twload", br#"{"duskscapeTweaks":1,"on":["a","b","d","nope; calc"]}"#.to_vec());
        assert!(acts.iter().all(|a| matches!(a, super::Action::Redraw))); assert_eq!(p.picked().iter().map(|f| f.0).collect::<Vec<_>>(), [0]); assert!(p.note.starts_with("2 in that file are"));
        p.on_net("twload", br#"{"perchTweaks":1,"on":["b"]}"#.to_vec()); assert!(p.picked().is_empty() && p.result.starts_with("Nothing to switch on"));
        for bad in [&b"not json"[..], b"[]", b"{\"on\":[\"a\"]}"] { p.on_net("twload", bad.to_vec()); assert!(p.picked().is_empty() && p.result.starts_with("That is not")); }
        let r = super::D2D_RECT_F { left: 0.0, top: 0.0, right: 9.0, bottom: 9.0 }; let h = super::Hit::Btn("twsave", 0); p.spots = vec![(r, h.clone())]; p.mouse = Some((1.0, 1.0)); p.down = Some(h);
        let saved = p.release(&super::J::Null).into_iter().find_map(|a| if let super::Action::Dialog(_, t) = a { Some(t) } else { None }).unwrap();
        assert_eq!(parse(&saved).get("on").js(), r#"["b"]"#);
        assert!(super::tweak_has(p.tweaks.at(0), "sound quiet") && !super::tweak_has(p.tweaks.at(0), "sound loud"));
    }
    #[test]
    fn your_own_colours_are_kept() {
        let mut p = super::Pages::new(); let s = |a: &str, b: &str| super::J::parse(&format!(r#"{{"accent":"{a}","bg":"{b}"}}"#));
        let (ocean, gold) = (super::PRESETS[1], super::MORE[1]);
        p.keep_mine(&s(ocean.1, ocean.2)); assert_eq!(p.mine.as_ref().unwrap().0, ocean.1); // (a theme's colours, in use from before)
        p.keep_mine(&s("#123456", gold.2)); p.keep_mine(&s(gold.1, gold.2)); assert_eq!(p.mine.as_ref().unwrap().0, "#123456"); // (picked by hand since; trying more themes keeps them)
    }
    #[test]
    fn columns_balance() {
        // the Recommended page: three panels in the first column, one in each of the others (as the web page lays them)
        let p = super::balance(&[97.0, 136.0, 97.0, 331.0, 175.0], 16.0, 3);
        assert_eq!(p.iter().map(|x| x.0).collect::<Vec<_>>(), vec![0, 0, 0, 1, 2]);
    }
}
