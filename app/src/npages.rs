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
use std::collections::HashSet;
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
pub const LAYOUTS: [(&str, &str); 8] = [("split", "Cover"), ("minimal", "Minimal"), ("stage", "Stage"), ("headline", "Headline"), ("focus", "Focus"), ("edge", "Edge"), ("picture", "Picture"), ("blank", "Empty")]; 
const SIZES: [(&str, &str); 3] = [("s", "Small"), ("m", "Medium"), ("l", "Large")];
const VIEWS: [(&str, &str); 2] = [("covers", "Covers"), ("icons", "Icons")];
// Settings > Background (nwall.rs)
const WFPS: [(&str, &str); 5] = [("15", "15"), ("24", "24"), ("30", "30"), ("60", "60"), ("max", "Max")];
const WSIZE: [(&str, &str); 3] = [("full", "Full"), ("half", "Half"), ("quarter", "Quarter")];
const WBATT: [(&str, &str); 2] = [("", "Keep moving"), ("pause", "Pause")];
const WFIT: [(&str, &str); 5] = [("fill", "Fill"), ("pixel", "Pixel art"), ("fit", "Fit"), ("stretch", "Stretch"), ("centre", "Centre")];
const WSLIDE: [(&str, &str); 5] = [("1", "1 min"), ("5", "5 min"), ("15", "15 min"), ("30", "30 min"), ("60", "1 hour")];
const WMOTION: [(&str, &str); 3] = [("", "Off"), ("drift", "Drift"), ("mouse", "Follow mouse")];
const BSIZE: [(&str, &str); 4] = [("xs", "Small"), ("s", "Medium"), ("m", "Large"), ("", "Like Windows")];
const BSIDE: [(&str, &str); 4] = [("", "Bottom"), ("top", "Top"), ("left", "Left"), ("right", "Right")];
const BLOOK: [(&str, &str); 6] = [("", "Normal"), ("clear", "Clear"), ("blur", "Blurred"), ("frost", "Frosted"), ("glass", "Glass"), ("solid", "Solid")];
pub const SEARCH_KEY: usize = 99;
const BSEARCH: [(&str, &str); 5] = [("", "The same"), ("clear", "Clear"), ("blur", "Blurred"), ("frost", "Frosted"), ("solid", "Solid")];
const WBEAT: [(&str, &str); 4] = [("", "Off"), ("glow", "Glow"), ("zoom", "Zoom"), ("both", "Both")];
const WASCII: [(&str, &str); 3] = [("", "Off"), ("still", "Still"), ("flicker", "Flicker")];
const WDUST: [(&str, &str); 6] = [("", "Off"), ("dust", "Dust"), ("snow", "Snow"), ("bokeh", "Bokeh"), ("rain", "Rain"), ("stars", "Stars")];
const WINK: [(&str, &str); 4] = [("", "Off"), ("water", "In water"), ("bubble", "Bubbles"), ("edge", "Edge light")];
const WLIVE: [(&str, &str); 7] = [("", "Off"), ("tide", "Tide"), ("veil", "Veil"), ("lantern", "Lantern"), ("dune", "Dune"), ("mist", "Mist"), ("orbit", "Orbit")];
const WLIVE2: [(&str, &str); 6] = [("halo", "Halo"), ("strand", "Strand"), ("ribbon", "Ribbon"), ("molten", "Molten"), ("petal", "Petal"), ("nacre", "Nacre")];
const WLIVEC: [(&str, &str); 2] = [("own", "Its own"), ("cover", "Album cover")];
const WINKC: [(&str, &str); 3] = [("silver", "Silver and gold"), ("cover", "Album cover"), ("change", "Changing")];
const WRINGS: [(&str, &str); 4] = [("", "Off"), ("silk", "Silk"), ("chrome", "Chrome"), ("bars", "Bars")];
const WRSHAPE: [(&str, &str); 2] = [("bands", "Full bands"), ("lines", "Lines")];
const WRIDLE: [(&str, &str); 2] = [("settle", "Stop"), ("drift", "Keep moving")];
const WOTHER: [(&str, &str); 3] = [("", "Same"), ("none", "Plain"), ("own", "Their own")];
const KEYS: [(&str, &str); 3] = [("off", "Off"), ("colour", "Album colour"), ("glow", "Album glow")]; // a Wooting keyboard's lights (wooting.rs)

// whole looks that come with duskscape.: their folder in gallery\themes, and name
pub const READY_PX: (u32, u32) = (480, 270); // a READY picture's size (a card is at most ~250 wide: twice that for sharp screens)
const READY: [(&str, &str); 21] = [("pixel-city", "Pixel City"), ("night-train", "Night Train"), ("sky-islands", "Sky Islands"), ("great-wave", "Great Wave"), ("last-light", "Last Light"), ("aurora", "Aurora"), ("afterglow", "Afterglow"), ("starry", "Starry"), ("dusk-dunes", "Dusk Dunes"), ("northern-lake", "Northern Lake"), ("evening-blossom", "Evening Blossom"), ("paper-moon", "Paper Moon"), ("rainy-window", "Rainy Window"), ("clay", "Clay"), ("pinewood", "Pinewood"),
    ("low-orbit", "Low Orbit"), ("neon-night", "Neon Night"), ("album-glow", "Album Glow"), ("night-snow", "Night Snow"), ("slate", "Slate"), ("ink", "Ink")];
#[path = "ncustom.rs"] mod ncustom; // the Settings page
#[path = "ntweaks.rs"] mod ntweaks; // the Tweaks page
pub use ncustom::{has_words, thumb_in, BH, BW};

#[derive(Clone, PartialEq)]
enum Hit { Pick(&'static str, String), Btn(&'static str, usize), Flip(&'static str, &'static str), Slide(usize), Mode(usize), Tw(usize), Info(usize), Start(usize), App(usize), Want(usize), More, Find, Fps, Name, Go(usize), Why(&'static str) } // Find: Settings' search box; Why: a setting that is blocked, and by what
struct Fonts { p: Font, b: Font, row: Font, small: Font, cap_c: Font }
use crate::gfx::lu;
use crate::nhome::fly_page;
fn mix(a: D2D1_COLOR_F, t: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { a: a.a * t, ..a } }

pub struct Pages {
    pub set: crate::nsettings::Settings, sect: usize, trail: Vec<(usize, f32)>, more_on: bool, fps: TextField, fps_on: bool, name_box: TextField, naming: Option<String>, // (naming: the preset whose name is being typed, by id)
    // Settings: its lists (nsettings.rs), the page open (ncustom.rs PAGES), the ones behind it and where they stood, "More" unfolded, the frame rate being typed
    pub(super) catch: Option<usize>, // Settings > Page keys: waiting for this line's key to be pressed (SEARCH_KEY: for the one that opens search)
    pub find: TextField, pub find_on: bool, // Settings' (and Tweaks') search box, and whether it has the keys
    for_page: String, scroll: f32, scroll_max: f32, pub fly: f32, // fly: look switch "flyinpages" (0: off; nhome sets it before each draw)
    fonts: Option<Fonts>, spots: Vec<(D2D_RECT_F, Hit)>, pub mouse: Option<(f32, f32)>, down: Option<Hit>, hov_was: Option<Hit>,
    mine: Option<(String, String)>,        // (the eight more themes) the colours from before the first pick, for "Back to my colours"
    bright: [Slider; 8], bright_sent: Instant, later: Vec<Action>, // Album background's brightness, and the keyboard lights': sent while dragged (~12 a second), and when let go, with the next frame
    mode: usize, tw_at: f32, tweaks: J, apps: J, tips: J, pc: String, start: J, asked_apps: bool, asked_start: bool,
    more: bool, open: HashSet<String>, result: String, // Tweaks: "More" unfolded; the tweaks showing their Details; how the last change went
    picks: J, note: String, skip: HashSet<String>, // "Check my PC": what it found (Null: not asked, Bool: checking), what to do first, and the ones unticked
    was_on: Option<HashSet<String>>, // the tweaks on when the page opened
    tick: HashSet<String>, sure: Option<(Hit, Instant)>, // the ticked apps; a button waiting for its second click (3s)
    presets: Vec<(String, String)>, saving: Option<(Instant, bool)>, // your own saved looks (id, name); one being saved, since when, and is it in the list yet
    ready: Vec<Option<(gfx::Px, Option<ID2D1Bitmap>)>>, // the READY themes' pictures, then your presets': asked for when Settings > Themes opens, let go with the page
    waiting: Option<J>, shot: Option<(gfx::Px, Option<ID2D1Bitmap>)>, undo_ok: bool, undo_days: u64, on_pic: bool, cursors: String, assoc: Option<bool>, // (undo_days: how long ago that look was kept) Settings > Themes: (assoc: theme files open with duskscape.) a theme being looked at before it is used (the hub's /theme/check), its screenshot; a theme was used (Put my old look back)
}
impl Pages {
    pub fn new() -> Pages {
        let mut fps = TextField::new("Other"); fps.max = 3; let mut name_box = TextField::new("Name"); name_box.max = 40;
        Pages { set: crate::nsettings::Settings::new(), sect: 0, trail: vec![], more_on: false, fps, fps_on: false, name_box, naming: None, find: TextField::new("Search settings"), find_on: false, catch: None, for_page: String::new(), scroll: 0.0, scroll_max: 0.0, fly: 0.0, fonts: None, spots: vec![], mouse: None, down: None, hov_was: None, mine: None,
            mode: 0, tw_at: 0.0, tweaks: J::Null, apps: J::Null, tips: J::Null, pc: String::new(), start: J::Null, asked_apps: false, asked_start: false, more: false, open: HashSet::new(), result: String::new(),
            on_pic: false, picks: J::Null, note: String::new(), skip: HashSet::new(), was_on: None, tick: HashSet::new(), sure: None, bright: [Slider::new(0.5), Slider::new(0.78), Slider::new(0.52), Slider::new(0.5), Slider::new(0.475), Slider::new(0.17), Slider::new(0.5), Slider::new(0.5)], bright_sent: Instant::now(), later: vec![], presets: vec![], saving: None, ready: vec![], waiting: None, shot: None, undo_ok: false, undo_days: 0, cursors: String::new(), assoc: None }
    }
    // (a theme's picture is only on the drawing surface once drawn: with that surface gone they are asked for again)
    pub fn forget(&mut self) { self.set.forget(); if self.ready.iter().flatten().any(|r| r.0.px.is_empty()) { self.ready.clear(); } for s in self.ready.iter_mut().chain(std::iter::once(&mut self.shot)).flatten() { s.1 = None; } }
    fn ask(what: &str, path: &str) -> Action { Action::Ask(format!("p:{what}"), path.into(), false) }
    // a ready-made look's picture, already unpacked to READY_PX (nhome\data.rs). Onto the graphics card as it comes: kept for the next frame, most of the 25 were in memory together, half a MB each
    fn preset_px(id: &str) -> Action { Self::ask(&format!("ready:my{id}"), &format!("/preset/{id}.jpg")) } // (by its id: its place in the list can change before the picture comes)
    pub fn ready_px(&mut self, n: &str, px: Vec<u8>, rt: Option<&ID2D1RenderTarget>) { let at = match n.strip_prefix("my") { Some(id) => self.presets.iter().position(|p| p.0 == id).map(|i| READY.len() + i), None => n.parse::<usize>().ok() }; if let Some(r) = at.and_then(|n| self.ready.get_mut(n)) { let mut p = gfx::Px { w: READY_PX.0, h: READY_PX.1, px }; let b = rt.and_then(|rt| gfx::bitmap(rt, &p, 1.0)); if b.is_some() { p.px = vec![]; gfx::send_off(); } *r = Some((p, b)); } }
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
                if j.get("tweaks") == &J::Null { self.result = "Couldn't confirm that change: the tweaks script did not answer. The switches show how things stand now.".into(); out.push(Self::ask("tweaks", "/tweaks")); }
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
            "apps" => { self.apps = if j.get("apps") == &J::Null { J::Bool(false) } else { j.get("apps").clone() }; } // (as "start")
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
            "presets" => { // (none open yet: draw asks for the ready-made ones' pictures first, then for this list)
                if !j.get("presets").is_arr() { return if j.get("bad").truthy() { vec![Action::Toast(j.get("bad").str().into()), Self::ask("presets", "/presets")] } else { vec![] }; } // (a name that could not be saved: said, and the list as it really is)
                if let Some(s) = &mut self.saving { s.1 = true; } // (in the list: "Saved", while its picture is still being made)
                let was = std::mem::take(&mut self.presets);
                self.presets = j.get("presets").arr().iter().map(|p| (p.get("id").str().to_string(), p.get("name").str().to_string())).collect();
                if self.ready.len() >= READY.len() { // (the pictures there already stay with their presets: only the new ones are asked for)
                    let mut old = self.ready.split_off(READY.len());
                    for (id, _) in &self.presets { let px = was.iter().position(|w| w.0 == *id).and_then(|i| old.get_mut(i)).and_then(|o| o.take()); if px.is_none() { out.push(Self::preset_px(id)); } self.ready.push(px); }
                }
            }
            "psaved" => { self.saving = None; if !text.is_empty() { out.push(Self::preset_px(&text)); } out.push(Action::Redraw); } // its picture is there too
            "pused" => { self.undo_ok = true; out.push(Action::Toast("Your preset is on".into())); out.push(Self::ask("canundo", "/theme/undo")); }
            "canundo" => { self.undo_ok = j.get("on").truthy(); self.undo_days = j.get("days").num() as u64; }
            "reset" => { self.undo_ok = true; out.push(Action::Toast("Back to duskscape.'s default look".into())); }
            "undone" => { self.undo_ok = false; self.undo_days = 0; out.push(Action::Toast("Your old look is back".into())); }
            "assoc" => { self.assoc = Some(j.get("on").truthy()); }
            "cursors" => { if !j.is_obj() { return vec![Action::Toast("Couldn't change the mouse cursor".into())]; } self.cursors = j.get("on").str().into(); if !j.get("bad").str().is_empty() { out.push(Action::Toast(format!("Couldn't change the mouse cursor: {}", j.get("bad").str()))); } } // (which is on, as Windows has it now)
            "waiting" => { if !j.get("bad").str().is_empty() || !j.is_obj() { return vec![]; } self.waiting = Some(j); self.shot = None; self.show_themes(); if self.waiting.as_ref().is_some_and(|w| w.get("shot").truthy()) { out.push(Self::ask("shot", "/theme/shot")); } out.push(Action::Home("themes".into())); } // (a theme to look at: Settings > Themes shows it, with Use it / Cancel)
            "shot" => { // its screenshot, kept no bigger than the card needs (twice, for sharp screens)
                let fit = gfx::size_of(&body).map(|(w, h)| { let k = (640.0 / w as f32).min(360.0 / h as f32).min(1.0); (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1)) });
                self.shot = gfx::decode(&body, fit, None).map(|p| (p, None));
            }
            _ => return vec![],
        }
        if self.picks.is_arr() && self.tweaks != J::Null && self.picked().is_empty() { // (found, but none of it is off in the page's list, or that list never came: nothing to show, and "Checking" would stay)
            self.picks = J::Null; self.result = "The list of tweaks was being updated, check again.".into(); out.push(Self::ask("tweaks", "/tweaks"));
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
            if page == "tweaks" { self.result.clear(); self.asked_start = false; self.asked_apps = false; self.tick.clear(); self.start = J::Null; self.apps = J::Null; self.picks = J::Null; self.was_on = None; self.mode = 0; self.more = false; } // (opened again: ask the lists again)
            self.ready.clear();
            if page == "custom" { out.extend(self.set.show()); }
            if page == "custom" { out.push(Self::ask("canundo", "/theme/undo")); } // (is a look from before a theme kept? also after a restart)
            if page == "custom" { out.push(Self::ask("cursors", "/cursors")); } // (Windows' own mouse settings may have changed it since)
            if page == "custom" && self.assoc.is_none() { out.push(Self::ask("assoc", "/theme/assoc")); } // (are theme files opened by duskscape.? Windows' own answer)
            if page == "tweaks" { out.push(Self::ask("tweaks", "/tweaks")); if self.tips == J::Null { self.tips = J::Arr(vec![]); out.push(Self::ask("advice", "/tweaks/advice")); } }
        }
        if page == "custom" && (self.shows_themes() || !self.find.value.trim().is_empty()) && self.ready.is_empty() { /* (a search can show them too) */ self.ready.resize_with(READY.len(), || None); out.extend(READY.iter().enumerate().map(|(n, t)| Self::ask(&format!("ready:{n}"), &format!("/theme/ready/{}.jpg", t.0)))); out.push(Self::ask("presets", "/presets")); }
        else if page == "custom" && !self.shows_themes() && self.find.value.trim().is_empty() && !self.ready.is_empty() { self.ready.clear(); } // (half a MB each on the graphics card: only while they can be seen)
        if gfx::fonts_stale("pages", 0) { self.fonts = None; } // (Edit look's "one font for everything")
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |w, sz| gfx::font(t, w, sz);
            let made = (|| Some(Fonts { p: f(400, 13.0)?, b: f(600, 14.0)?, row: f(500, 14.0)?, small: f(400, 12.0)?,
                cap_c: gfx::font("Cascadia Mono", 500, 11.0)? }))();
            match made { Some(m) => self.fonts = Some(m), None => return out } // (no fonts: skip this frame, don't crash) // (cap_c: the details under a tweak)
        }
        self.spots.clear(); self.set.mouse = self.mouse; self.set.no_spots();
        let hint = if page == "tweaks" { "Search tweaks" } else { "Search settings" }; if self.find.placeholder != hint { self.find.placeholder = hint.into(); } // (the two pages share one box)
        let base = { let mut b = gfx::Matrix3x2::default(); unsafe { rt.GetTransform(&mut b); } b };
        unsafe { rt.PushAxisAlignedClip(&view, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        // the page: padding 10 56 24, its content centred (up to 1300 wide), a scrollbar 6 wide when it scrolls
        let w = view.right - view.left - if self.scroll_max > 0.0 { 6.0 } else { 0.0 };
        let cw = (w - 112.0).min(1300.0);
        let x0 = view.left + (w - cw) / 2.0;
        let at = self.scroll + crate::anim::glide("pages.scroll"); // (where it is drawn: the wheel glides)
        let y0 = view.top + 10.0 - at;
        let h = if page == "tweaks" { self.tweaks_page(rt, x0, y0, cw, view, acc, pill, edge, &mut out) } else { self.custom_page(rt, x0, y0, cw, view, acc, s, pill, edge, &mut out) };
        unsafe { rt.SetTransform(&base); } // (the parts flew; the scrollbar and what follows do not)
        let total = 10.0 + h + 24.0;
        self.scroll_max = (total - (view.bottom - view.top)).max(0.0);
        if self.scroll > self.scroll_max { self.scroll = self.scroll_max; out.push(Action::Redraw); } // (drawn too far down: once more, no blank space)
        unsafe { rt.PopAxisAlignedClip(); }
        if self.scroll_max > 0.0 {
            let vh = view.bottom - view.top; let th = (vh * vh / (vh + self.scroll_max)).max(18.0);
            gfx::fill(rt, rect(view.right - 6.0, view.top + (at / self.scroll_max).clamp(0.0, 1.0) * (vh - th), 6.0, th), 3.0, hex("#9a9aa455", 1.0));
        }
        out
    }

    fn hover_at(&self, r: &D2D_RECT_F, view: D2D_RECT_F) -> bool { self.mouse.is_some_and(|(x, y)| x >= r.left && x < r.right && y >= r.top && y < r.bottom && y >= view.top && y < view.bottom) }

    // (Settings itself: ncustom.rs)

    // (Tweaks itself: ntweaks.rs)

    fn hover(&self) -> Option<Hit> { let (x, y) = self.mouse?; self.spots.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|s| s.1.clone()) }
    pub fn over(&self) -> bool { self.hover().is_some() || self.set.over() }
    pub fn hand_cursor(&self) -> bool { self.hover().is_some_and(|h| !matches!(h, Hit::Find | Hit::Fps | Hit::Name | Hit::Why(_))) || self.set.hand_cursor() }
    // the mouse moved: a redraw only when what it is over changed
    pub fn mouse_move(&mut self) -> bool {
        self.set.mouse = self.mouse;
        if self.set.drag() { return true; }
        if let (true, Some((x, y))) = (self.name_box.dragging(), self.mouse) { return self.name_box.on_mouse(Mouse::Drag, x, y, false) != Did::No; }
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
    pub fn let_go(&mut self) { self.down = None; self.set.mouse_up(); self.fps.on_mouse(Mouse::Up, 0.0, 0.0, false); self.name_box.on_mouse(Mouse::Up, 0.0, 0.0, false); self.find.on_mouse(Mouse::Up, 0.0, 0.0, false); if let Some((x, _)) = self.mouse { for b in self.bright.iter_mut().filter(|b| b.dragging()) { b.on_mouse(Mouse::Up, x); } } }
    // another page is shown: coming back reads Tweaks again
    // a button not clicked again in time: its "Click again" goes away (true: draw it)
    pub fn tick(&mut self) -> bool { let late = self.sure.as_ref().is_some_and(|s| s.1.elapsed().as_secs_f32() >= 3.0); if late { self.sure = None; } self.set.tick() || late }
    // your colours kept for "Back to my colours", before a theme's: the first time, and again when you have picked your own since
    fn keep_mine(&mut self, s: &J) {
        let (a, b) = (s.get("accent").str(), s.get("bg").str());
        if self.mine.is_none() || !PRESETS.iter().chain(&MORE).any(|p| (p.1, p.2) == (a, b)) { self.mine = Some((a.into(), b.into())); }
    }
    // a box has the keys (the search, the weather's place, the frame rate), and its caret
    pub fn typing(&self) -> bool { self.find_on || self.set.city_on || self.fps_on || self.naming.is_some() }
    pub fn blink(&self) -> bool { if self.set.city_on { self.set.city.blink() } else if self.fps_on { self.fps.blink() } else if self.naming.is_some() { self.name_box.blink() } else { self.find.blink() } }
    // pressed beside everything on the page: what was being typed is saved. True: draw again
    pub fn blur(&mut self) -> bool { let was = self.typing() || self.catch.take().is_some(); self.find_on = false; self.fps_done(); self.name_done(); let a = self.set.leave(); self.later.extend(a); was }
    // (each frame another page is drawn: what was typed and not saved yet is sent, Settings opens on its list again)
    pub fn left(&mut self) -> Vec<Action> {
        if self.for_page == "custom" { self.set_section(""); }
        self.blur(); self.for_page.clear(); self.ready.clear(); if self.find_on || !self.find.value.is_empty() { self.find.set(""); self.find_on = false; }
        std::mem::take(&mut self.later)
    }
    // a key while the search box has them: typed text, or the key's name. True: draw again. (Esc empties it, then lets go)
    pub fn find_key(&mut self, text: Option<&str>, key: &str, ctrl: bool, shift: bool) -> bool {
        if self.set.city_on { return match text { Some(t) => { self.set.typed(t); true } None => self.set.key(key, ctrl, shift) }; }
        if self.naming.is_some() { return match (text, key) {
            (Some(t), _) => self.name_box.on_char(t) != Did::No,
            (_, "Enter") => { self.name_done(); true } (_, "Escape") => { self.naming = None; true } // (Esc: as it was)
            _ => self.name_box.on_key(key, ctrl, shift) != Did::No,
        }; }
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
        self.catch = None; self.down = self.hover(); self.set.mouse = self.mouse; self.set.press();
        if self.down != Some(Hit::Name) { self.name_done(); } else if let Some((x, y)) = self.mouse { self.name_box.on_mouse(Mouse::Down, x, y, false); }
        if self.down != Some(Hit::Fps) { self.fps_done(); }
        else if let Some((x, y)) = self.mouse { let first = !self.fps_on; self.fps_on = true; self.fps.on_mouse(Mouse::Down, x, y, false); if first { self.fps.select_all(); } }
        self.find_on = self.down == Some(Hit::Find);
        if let (true, Some((x, y))) = (self.find_on, self.mouse) { self.find.on_mouse(Mouse::Down, x, y, false); }
        if let (Some(Hit::Slide(n)), Some((x, _))) = (self.down.clone(), self.mouse) { self.bright[n].on_mouse(Mouse::Down, x); self.bright_sent = Instant::now(); let a = self.bright_save(n); self.later.extend(a); }
    }
    fn bright_save(&self, n: usize) -> Vec<Action> { let (k, v) = self.bright_value(n); vec![save(&[(k, v)]), Action::Redraw] }
    fn bright_value(&self, n: usize) -> (&'static str, J) { // (1: the keyboard lights', 10..100 percent)
        let v = self.bright[n].value as f64;
        if n == 7 { return ("animSpeed", J::Str(ncustom::speed_at(v))); } // (7: the animations', the same way)
        if n == 6 { return ("wallSpeed", J::Str(ncustom::speed_at(v))); } // (6: the video's or GIF's speed, 0.25x .. 4x, its own in the middle)
        if n == 5 { return ("wallAsciiSize", J::Num((6.0 + v * 18.0).round())); } // (5: how big the background's letters are, 6..24)
        if n == 4 { return ("wallDim", J::Num((v * 80.0).round())); } // (4: how much darker the wallpaper is drawn, 0..80 percent)
        if n == 3 { return ("barSee", J::Num((v * 100.0).round())); } // (3: how see-through the taskbar is, percent)
        if n == 2 { return ("coverDetail", J::Num((v * 100.0).round() / 100.0)); } // (2: the album background's detail, 0 soft .. 1 sharp)
        if n == 1 { ("kbBright", J::Num((10.0 + 90.0 * v).round())) } else { ("coverBright", J::Num(((0.4 + 1.2 * v) * 100.0).round() / 100.0)) }
    }
    pub fn holding(&self) -> bool { self.bright.iter().any(|b| b.dragging()) }
    // the album background's slider being dragged, and its value now: the main screen shows it on every move, not only when the hub has saved it
    pub fn dragged(&self) -> Option<(&'static str, J)> { [0, 2, 4, 5, 6].into_iter().find(|&n| self.bright[n].dragging()).map(|n| self.bright_value(n)) }
    pub fn pressed(&self) -> bool { self.down.is_some() || self.set.pressed() }
    // (first what the press left to save: a number or a place typed)
    pub fn release(&mut self, s: &J) -> Vec<Action> { let mut a = self.set.take_later(); a.extend(std::mem::take(&mut self.later)); a.extend(if self.set.pressed() { self.down = None; self.set.release(s) } else { self.release_in(s) }); a }
    fn release_in(&mut self, s: &J) -> Vec<Action> {
        self.fps.on_mouse(Mouse::Up, 0.0, 0.0, false); self.name_box.on_mouse(Mouse::Up, 0.0, 0.0, false);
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
            Hit::Find | Hit::Fps | Hit::Name => vec![Action::Redraw],
            Hit::Go(n) => { self.trail.push((if self.find.value.trim().is_empty() { self.sect } else { 0 }, self.scroll)); self.sect = n; self.more_on = !self.find.value.trim().is_empty() /* (what was searched for may be under More) */; self.scroll = 0.0; self.sure = None; self.find.set(""); self.find_on = false; vec![Action::Redraw] }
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
                "psave" => { if self.saving.is_some_and(|t| t.0.elapsed().as_secs() < 30) { return vec![]; } self.saving = Some((Instant::now(), false)); vec![Action::Dialog("psave".into(), String::new()), Action::Redraw] } // (one click, one preset)
                "pdel" if self.sure.as_ref().is_some_and(|s| s.0 == Hit::Btn("pgone", 0) && s.1.elapsed().as_millis() < 700) => vec![], // (one was just deleted and the next slid under the mouse: a click too many must not take that one)
                "puse" | "pdel" => match (crate::gfx::confirm(&mut self.sure, Hit::Btn(b, n), 3.0), self.presets.get(n).map(|p| p.0.clone())) { // (asked twice: using one replaces the look on screen, a deleted one can't be got back)
                    (a, Some(id)) if b == "pdel" && a != 1 => { self.sure = Some((Hit::Btn("pgone", 0), Instant::now())); self.presets.remove(n); if READY.len() + n < self.ready.len() { self.ready.remove(READY.len() + n); } vec![Action::Ask("p:presets".into(), format!("/preset/{id}/delete"), true), Action::Redraw] } // (two quick clicks count too: with those left out it took a third; gone from the page at once)
                    (a, Some(id)) if a != 1 => { self.sure = None; vec![Action::Dialog("puse".into(), id), Action::Redraw] }
                    (0, _) => vec![], _ => vec![Action::Redraw] },
                "pname" => { if let Some((id, name)) = self.presets.get(n).cloned() { self.sure = None; self.name_box.set(&name); self.name_box.select_all(); self.name_box.typed_at = Instant::now(); self.naming = Some(id); } vec![Action::Redraw] }
                "load" => vec![Action::Dialog("theme".into(), String::new())],
                "tuse" => { self.waiting = None; self.shot = None; vec![Action::Dialog("tuse".into(), String::new()), Action::Redraw] }
                "tcancel" => { self.waiting = None; self.shot = None; vec![Action::Send("p:none".into(), "/theme/cancel".into(), "{}".into()), Action::Redraw] }
                "tundo" => match crate::gfx::confirm(&mut self.sure, Hit::Btn(b, 0), 3.0) { 0 => vec![], 1 => vec![Action::Redraw], _ => vec![Action::Dialog("tundo".into(), String::new()), Action::Redraw] }, // (asked twice: the look on screen now is not kept)
                "assoc" => { let on = self.assoc != Some(true); self.assoc = Some(on); vec![Action::Ask("p:assoc".into(), format!("/theme/assoc/{}", if on { "on" } else { "off" }), true), Action::Redraw] } // (flipped at once; the hub's answer is the truth)
                "curoff" => vec![Action::Ask("p:cursors".into(), format!("/cursors/{}", &b[3..]), true)],
                "curpack" => crate::hub::cursors::PACKS.get(n as usize).map(|p| Action::Ask("p:cursors".into(), format!("/cursors/{}", p.0), true)).into_iter().collect(),
                "curown" => vec![Action::Dialog("curown".into(), String::new())],
                "edit" => vec![Action::EditLook],
                "twsave" => { // everything that is on and is not simply how Windows comes, whoever set it
                    let on: Vec<J> = self.tweaks.arr().iter().filter(|t| t.get("on").truthy() && !t.get("gone").truthy() && t.get("by").str() != "windows").map(|t| t.get("id").clone()).collect();
                    if on.is_empty() { return vec![Action::Toast("No tweaks are on yet, so there is nothing to save".into())]; }
                    vec![Action::Dialog("tweaksave".into(), J::Obj(vec![("duskscapeTweaks".into(), J::Num(1.0)), ("on".into(), J::Arr(on))]).pretty(2))]
                }
                "twload" => vec![Action::Dialog("tweakload".into(), String::new())],
                "twback" => { self.tweaks_back(); vec![Action::Redraw] }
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
            Hit::Mode(n) => self.tweaks_open(n),
            Hit::More => { self.more = !self.more; vec![Action::Redraw] }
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
    pub fn set_mode(&mut self, n: usize) { self.mode = n; }
    pub fn scroll_to(&mut self, y: f32) { self.scroll = y; } // ("--tw-scroll N": scrolled that far, or to the end if that is nearer)
    // ("--tw-sample FILE": what the tweaks script printed, {"tweaks":..,"apps":..,"start":..,"pc":..,"tips":..}, with nothing
    // asked of the hub; "--tw-more": More unfolded, its first tweak's Details open, and a result line)
    pub fn demo(&mut self, j: &J, more: bool) {
        self.for_page = "tweaks".into(); self.asked_apps = true; self.asked_start = true;
        self.tweaks = j.get("tweaks").clone(); self.apps = j.get("apps").clone(); self.start = j.get("start").clone(); self.set_advice(j); self.note_on();
        self.picks = j.get("picks").clone(); self.note = j.get("note").str().into();
        if more {
            self.more = true; self.result = result_line(true, 4, 1, 0, &[], false);
            if let Some(t) = self.tweaks.arr().iter().find(|t| t.get("level").str() == "more") { self.open.insert(t.get("id").str().into()); }
        }
    }
    pub fn prime(&mut self) -> Vec<Action> {
        self.for_page = "tweaks".into(); self.tips = J::Arr(vec![]); self.asked_apps = true; self.asked_start = true;
        vec![Self::ask("tweaks", "/tweaks"), Self::ask("advice", "/tweaks/advice"), Self::ask("apps", "/tweaks/apps"), Self::ask("start", "/tweaks/startup")]
    }
}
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
pub fn save(f: &[(&str, J)]) -> Action {
    let body = J::Obj(f.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()).js();
    Action::Send("settings".into(), "/settings".into(), body)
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
        // all it found is on by now: the check ends, and can be started again
        assert_eq!(btn(&mut p, "check"), "/tweaks/check"); p.on_net("twcheck", br#"{"picks":[{"id":"b","why":"x"}]}"#.to_vec());
        assert!(p.result.ends_with("check again.")); assert_eq!(btn(&mut p, "check"), "/tweaks/check");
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
        assert!(super::ntweaks::tweak_has(p.tweaks.at(0), "sound quiet") && !super::ntweaks::tweak_has(p.tweaks.at(0), "sound loud"));
    }
    #[test]
    fn your_own_colours_are_kept() {
        let mut p = super::Pages::new(); let s = |a: &str, b: &str| super::J::parse(&format!(r#"{{"accent":"{a}","bg":"{b}"}}"#));
        let (ocean, gold) = (super::PRESETS[1], super::MORE[1]);
        p.keep_mine(&s(ocean.1, ocean.2)); assert_eq!(p.mine.as_ref().unwrap().0, ocean.1); // (a theme's colours, in use from before)
        p.keep_mine(&s("#123456", gold.2)); p.keep_mine(&s(gold.1, gold.2)); assert_eq!(p.mine.as_ref().unwrap().0, "#123456"); // (picked by hand since; trying more themes keeps them)
    }
    // Tweaks: every page behind the list opens and goes back, and a picked list is put away first
    #[test]
    fn tweaks_pages_go_back() {
        let mut p = super::Pages::new(); p.demo(&super::J::parse(r#"{"tweaks":[{"id":"a","on":false,"group":"One"},{"id":"b","on":false,"group":"Two"}],"picks":[{"id":"a","why":"x"}]}"#), false);
        p.tweaks_open(6); p.more = true; assert!(p.tweaks_back() && p.mode == 6 && p.picked().is_empty());
        assert!(p.tweaks_back() && p.mode == 0 && !p.more && !p.tweaks_back());
    }
    // Settings > Themes: its pictures are asked for as it opens and let go on Settings' next page, not only when Settings is left
    #[test]
    fn theme_pictures_go_with_their_page() { unsafe {
        let (_keep, rt) = crate::gfx::offscreen(900, 700, 1.0).unwrap(); let (mut p, c) = (super::Pages::new(), crate::gfx::rgba(9, 9, 9, 1.0));
        let mut there = |to: &str, find: &str| { p.set_section(to); p.find.set(find); rt.BeginDraw(); let asked = p.draw(&rt, "custom", crate::gfx::rect(0.0, 0.0, 900.0, 700.0), c, &super::J::parse("{}"), (c, c), c).iter().filter(|a| matches!(a, super::Action::Ask(w, ..) if w.contains("ready:"))).count(); rt.EndDraw(None, None).unwrap(); if !p.ready.is_empty() { p.ready_px("0", vec![0; (super::READY_PX.0 * super::READY_PX.1 * 4) as usize], Some(&rt)); } (asked, p.ready.len()) };
        let all = super::READY.len(); assert_eq!([there("themes", ""), there("themes", ""), there("general", ""), there("general", "aurora"), there("general", ""), there("themes", "")], [(all, all), (0, all), (0, 0), (all, all), (0, 0), (all, all)]);
    } }
}
