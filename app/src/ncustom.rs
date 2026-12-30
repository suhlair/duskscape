// ---- the Settings page (a part of npages.rs, which draws it in its page area): a short list of names; a click opens one on a
// page of its own, with a way back at the top. Every control is a row: its name at the left, the control at the right.
// Each page shows the few settings most people want, the rest is under "More". A setting that can't do anything yet is left out until it can. ----
use super::*;

// the pages: id (what --settings and other windows open), name, its icon on the list (24 grid, drawn as lines). The ones after "general" open from another page
const PAGES: [(&str, &str, &str); 32] = [("", "Settings", ""),
    ("themes", "Themes", "M12 3l2.6 5.8 6.4.7-4.8 4.3 1.400 6.2L12 16.800 6.400 20l1.400-6.200L3 9.500l6.400-.7z"), ("colours", "Colours", "M12 3l5.500 7a7 7 0 1 1-11 0z"), ("background", "Background", "M3 5h18v14H3zM3 16l5-5 5 5 3-3 5 5M16 9v.5"),
    ("layout", "Layout & size", "M3 4h18v16H3zM3 10h18M10 10v10"), ("edit", "Edit look", "M4 20l1-4L16 5l3 3L8 19z"),
    ("home", "Home", "M3 11 12 4l9 7v9H15v-6H9v6H3z"), ("music", "Music", "M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0a3 3 0 1 1 6 0M20 16a3 3 0 1 1-6 0a3 3 0 1 1 6 0"), ("games", "Games", "M6 7h12a4 4 0 0 1 4 4v3a4 4 0 0 1-4 4H6a4 4 0 0 1-4-4v-3a4 4 0 0 1 4-4zM8 10v5M5.500 12.500h5M16 11v.5M18 14v.5"),
    ("taskbar", "Taskbar", "M3 4h18v16H3zM3 15h18"), ("search", "Search & keys", "M4.5 11a6.5 6.5 0 1 0 13 0a6.5 6.5 0 1 0 -13 0M16 16l4 4"), ("tools", "Tools", "M4 7h16v13H4zM9 7V4h6v3M4 12h16"), ("general", "General", "M4 7h9M17 7h3M13 7a2 2 0 1 0 4 0a2 2 0 1 0-4 0M4 17h3M11 17h9M7 17a2 2 0 1 0 4 0a2 2 0 1 0-4 0"),
    ("rings", "Music rings", ""), ("effects", "Effects", ""), ("monitors", "Other monitors", ""), ("share", "Share a theme", ""), ("apps", "Apps", ""), ("gametiles", "Games on Home", ""), ("folders", "Folders", ""), ("files", "Files", ""), ("pagekeys", "Page keys", ""), ("widgets", "Widgets", ""),
    ("barparts", "What's on it", ""), ("pins", "Pinned apps", ""), ("profiles", "Game profiles", ""), ("sort", "Tidy up loose files", ""), ("big", "Biggest files", ""), ("dupes", "Duplicate files", ""), ("queue", "Up next", ""), ("keyboard", "Wooting keyboard", ""), ("backup", "Backup", "")];
const LIST: [&[&str]; 3] = [&["themes", "colours", "background", "layout", "edit"], &["home", "music", "games", "taskbar"], &["search", "tools", "general"]]; // the first page's cards
const OLD_IDS: [(&str, &str); 2] = [("system", "general"), ("features", "search")]; // (the pages of the panel this was)
fn page_at(id: &str) -> usize { let id = OLD_IDS.iter().find(|o| o.0 == id).map_or(id, |o| o.1); PAGES.iter().position(|p| p.0 == id).unwrap_or(0) }
pub(super) const WIDE: f32 = 680.0;               // the column's width
pub(super) const IN: f32 = 20.0;                  // a card's inside starts this far in
pub const BW: f32 = 76.0; pub const BH: f32 = 46.0; // a choice's picture is drawn on this grid (thumb) and shown 1.5 times larger
fn tk(key: &str) -> f32 { if matches!(key, "style" | "layout") { 1.5 } else { 1.0 } } // how much larger than its grid a choice's picture is shown: Style and Layout are the big ones
pub(super) const PAD: f32 = 12.0;                 // above and below each row

type List = &'static [(&'static str, &'static str)];
enum Ctl {
    Switch(bool, Hit),
    Thumbs(&'static str, List, String), // a setting's choices as small pictures: (key, choices, the one chosen)
    Seg(&'static str, List, String),    // ...or as words in one joined box
    Fps(String),                        // the frame rate: the usual ones in a joined box, and a box to type any other
    Slide(usize),                       // a brightness: 0 Album background's, 1 the keyboard lights', 2 its detail, 3 the taskbar's see-through, 4 the wallpaper's darkness, 5 how big its letters are, 6 the video's or GIF's speed
    Colour(&'static str),
    Swatches,
    Btns(Vec<(String, Hit, bool)>),     // buttons: (words, what it does, filled with the accent)
    Go(usize, String),                  // opens that page; what it is set to now
    Part(&'static str, f32),            // a list or the like, drawn by nsettings.rs; its height, measured before each frame
    Ready,                              // the whole looks that come with duskscape., as pictures (READY)
    Mine(usize),                        // ...and the ones you saved (presets): how many
    Themes,                             // the colour themes, in a grid
    Waiting(String, bool),              // a theme file being looked at: its screenshot, name, author, what it brings (its words, and if it names its author); Use it / Cancel
}
struct Row { name: &'static str, help: &'static str, ctl: Ctl, sub: bool, why: &'static str } // sub: belongs to the row above (set in); why: it can't do anything now, and what to do about it ("": usable). "Needs ...": left out until it can; else dimmed, saying why
type Group = (&'static str, bool, Vec<Row>); // a card: its heading, if it is under "More", its rows
struct Lay { inline: bool, h: f32, cw: f32, ch: f32, text_h: f32, tw: f32 }           // inline: the control fits beside the name
fn row(name: &'static str, help: &'static str, ctl: Ctl) -> Row { Row { name, help, ctl, sub: false, why: "" } }
fn go(id: &str, now: &str) -> Row { let n = page_at(id); row(PAGES[n].1, "", Ctl::Go(n, now.into())) }
fn part(name: &'static str, id: &'static str) -> Row { row(name, "", Ctl::Part(id, 0.0)) } // (its name is only for the search)
fn sub(r: Row, off: bool, why: &'static str) -> Row { Row { sub: true, ..block(r, off, why) } }
fn block(r: Row, off: bool, why: &'static str) -> Row { if off && r.why.is_empty() { Row { why, ..r } } else { r } } // (several in the way: the first one asked is the one told)
// what can be in the way of more than one setting
const BY_RINGS: &str = "Turn off Music rings first, they cover this.";
const BY_VIDEO: &str = "Remove the video first, it covers this.";
const BY_SLIDES: &str = "Stop the slideshow first, it covers this.";
const BY_SOLID: &str = "Only works with the Mix style (in Layout & size).";
const BY_NO_ANIM: &str = "Turn on Animations first (in Layout & size).";
const NEEDS_WALL: &str = "Needs a picture, video, slideshow, moving ink, live wallpaper or music rings.";
const NEEDS_RINGS: &str = "Needs Music rings set to Silk or Chrome.";
const NEEDS_CIRCLE: &str = "Needs Music rings set to Bars.";
const NEEDS_BAR: &str = "Needs duskscape.'s taskbar turned on (in Taskbar).";
const NEEDS_OWN: &str = "Needs Background set to Their own.";
// more words the search finds a setting by (its name, its help, its choices and its page's name are searched too)
// the slider's place (0..1) as a speed; near the middle it catches on 1x
pub fn speed_at(v: f64) -> String { let x = 2f64.powf(4.0 * (v - 0.5)); let x = if (v - 0.5).abs() < 0.025 { 1.0 } else { ((x * 20.0).round() / 20.0).clamp(0.25, 4.0) }; format!("{x}") }
fn speed_help(v: &str) -> &'static str { match v.parse::<f32>().unwrap_or(1.0) { x if x < 0.99 => "Slower than it was made", x if x > 1.01 => "Faster than it was made", _ => "The middle is its own speed" } }
#[test]
fn the_speed_slider() { assert_eq!([0.0, 0.25, 0.5, 0.51, 0.75, 1.0].map(speed_at), ["0.25", "0.5", "1", "1", "2", "4"]); for i in 0..=100 { assert!(crate::hub::speed_ok(&speed_at(i as f64 / 100.0))); } }
const ALSO: [(&str, &str); 70] = [("Search key", "keyboard shortcut hotkey bind keybind mod super alt space broken windows key"), ("Search button", "taskbar magnifying glass find icon"), ("Quick tour", "tutorial help how to onboarding guide learn"), ("Previous page", "keyboard shortcut hotkey bind keybind rebind change key"), ("Next page", "keyboard shortcut hotkey bind keybind rebind change key"), ("Bring over my old desktop", "import transfer old desktop icons undo remove"), ("Only as wide as its apps", "glass taskbar dock short width narrow shrink"), ("Live wallpapers", "animated moving background abstract waves glow halo strand ribbon molten petal nacre"), ("Speeds up with the music", "beat react audio live wallpaper"), ("Animation speed", "faster slower slow motion transitions"), ("Mouse cursor", "pointer arrow pack cyberpunk neon scheme"), ("Ready-made cursors", "mouse pointer arrow pack cyberpunk neon minimal dark pixel art glass scheme"), ("Never show it", "page switcher remove dots words tabs navigation completely off"), ("Hide the page switcher", "remove dots words tabs navigation number keys clean"), ("Scroll to change the volume", "sound louder quieter mouse wheel taskbar"), ("Video and GIF speed", "faster slower slow motion playback"), ("ASCII letters", "text characters matrix terminal code cyberpunk flicker"), ("Particles", "rain snow dust bokeh stars drops"), ("Lyrics and karaoke", "karaoke words sing song text microphone"), ("Cover glitches on big beats", "effect distort beat"), ("Side of the screen", "taskbar position move top left right bottom vertical edge"), ("Moving ink", "live wallpaper animated background liquid fluid water bubbles silver gold marble"), ("Pulse to the music", "beat flash bass react audio"), ("Rings", "visualizer music audio waves beat circle round sound bars spectrum equalizer"), ("Visualizer", "sound bars audio equalizer spectrum"), ("Vinyl record", "cover disc spin spinning turntable"),
    ("Accent colour", "theme"), ("Picture", "wallpaper image photo"), ("Video or GIF", "wallpaper live moving animated"), ("Darkness", "dim bright brightness"), ("Animations", "motion transitions smooth speed"), ("Make everything bigger", "font text tiles scale zoom large"),
    ("High contrast", "accessibility"), ("Taskbar look", "transparent see-through glass blur floating rounded pill white icons start button"), ("Page switcher", "tabs navigation dots words"), ("Keyboard lights", "wooting rgb"), ("Hide names until hovered", "labels text"), ("Follow the album cover", "auto song music"),
    ("Rest when idle", "sleep screensaver afk"), ("Frames per second", "fps performance lag frame rate smooth"), ("Video size", "performance memory resolution"), ("Layout", "arrange position"), ("Shuffle favourites", "random"), ("Move or change anything", "resize font customize customise edit"),
    ("Use duskscape.'s taskbar", "windows bar"), ("Hide it until needed", "slide away auto hide"), ("Icons in the middle", "centre center left align"), ("Hidden icons button", "tray sound background programs arrow"), ("No internet icon", "wifi offline"), ("Lines under open apps", "running dots"),
    ("Game mode", "fullscreen close sleep"), ("Apps closed in Game mode", "close gaming"), ("Game profiles", "per game valorant anti-cheat anticheat windows key close"), ("PC tweaks page", "tweaker optimize speed debloat"), ("Tidy up loose files", "sort organize organised downloads desktop documents"), ("Biggest files", "large space disk storage cleanup"),
    ("Duplicate files", "copies same identical cleanup space"), ("Start with Windows", "startup boot sign in"), ("Tell me about new versions", "update notify release download github"), ("Save a backup", "copy export move new pc"), ("Open a backup", "restore import"), ("Reset everything", "default start over"),
    ("Find my apps and games again", "setup scan"), ("24-hour clock", "time 12"), ("Apps", "tiles order hide pin add"), ("Games on Home", "tiles order hide"), ("Folders", "order add"), ("Widgets", "weather todo to-do list calendar stats temperature city"), ("Pinned apps", "pins order remove unpin reset"), ("Show on Home", "sections hide music games sound folders files clock album cover")];
// is every word of `q` in `text`? (both in small letters; "color" finds "colour", "visualiser" finds "visualizer")
pub fn has_words(text: &str, q: &str) -> bool { let plain = |x: &str| x.to_lowercase().replace("colou", "colo").replace("visualis", "visualiz"); let t = plain(text); plain(q).split_whitespace().all(|w| t.contains(w)) } // ("colou", not "colour": the half-typed word finds them too)
fn theme_cols(w: f32) -> (usize, f32) { let cols = (((w + 8.0) / 118.0).floor() as usize).clamp(2, 7); (cols, (w - 8.0 * (cols as f32 - 1.0)) / cols as f32) }
fn ready_cols(w: f32) -> (usize, f32) { let cols = (((w + 12.0) / 172.0).floor() as usize).clamp(2, 6); (cols, (w - 12.0 * (cols as f32 - 1.0)) / cols as f32) }
fn thumbs_per(w: f32, n: usize, k: f32) -> usize { (((w + 10.0) / (BW * k + 8.0)).floor() as usize).clamp(1, n.max(1)) } // (2px of give: a card's own padding)
fn thumb_n(key: &str, n: usize) -> usize { if matches!(key, "style" | "layout") { 5 } else { n } } // (Style and Layout wrap on one grid, so their pictures line up)
// a control's size in a row `w` wide
fn ctl_size(c: &Ctl, w: f32, f: &Fonts) -> (f32, f32) {
    match c {
        Ctl::Switch(..) => (40.0, 22.0),
        Ctl::Thumbs(key, list, _) => { let (k, per) = (tk(key), thumbs_per(w, thumb_n(key, list.len()), tk(key))); (per as f32 * (BW * k + 8.0) - 8.0, list.len().div_ceil(per) as f32 * (BH * k + 30.0) - 8.0) }
        Ctl::Seg(_, list, _) => (list.iter().map(|x| gfx::width(&f.b, x.1, 0.0) + 28.0).sum::<f32>() + 6.0, 34.0),
        Ctl::Fps(_) => (WFPS.iter().map(|x| gfx::width(&f.b, x.1, 0.0) + 28.0).sum::<f32>() + 6.0 + 8.0 + 76.0, 34.0),
        Ctl::Slide(_) => (260.0f32.min(w), 32.0),
        Ctl::Go(_, now) => (gfx::width(&f.row, now, 0.0) + 24.0, 22.0),
        Ctl::Part(_, h) => (w, *h),
        Ctl::Colour(_) => (124.0, 36.0),
        Ctl::Swatches => (SWATCHES.len() as f32 * 34.0 - 8.0, 26.0),
        Ctl::Btns(b) => (b.iter().map(|x| gfx::width(&f.b, &x.0, 0.0) + 40.0).sum::<f32>() - 8.0, 36.0),
        Ctl::Themes => (w, (PRESETS.len() + MORE.len()).div_ceil(theme_cols(w).0) as f32 * 56.0 - 8.0),
        Ctl::Ready => { let (cols, tw) = ready_cols(w); (w, READY.len().div_ceil(cols) as f32 * (tw * 0.5625 + 34.0) - 12.0) }
        Ctl::Mine(n) => { let (cols, tw) = ready_cols(w); (w, n.div_ceil(cols) as f32 * (tw * 0.5625 + 34.0) - 12.0) }
        Ctl::Waiting(what, by) => (w, waiting_place(what, *by, w, f).3 + 36.0),
    }
}
// the waiting theme's card in `w` wide room: (picture's width, its height, where the words start and how wide they are, the buttons' top). The words go beside the picture, or under it where the buttons would not fit beside it
fn waiting_place(what: &str, by: bool, w: f32, f: &Fonts) -> (f32, f32, (f32, f32, f32), f32) {
    let (pw, ph) = if w >= 560.0 { (288.0, 162.0) } else { (192.0, 108.0) };
    let beside = w >= pw + 20.0 + 180.0;
    let (tx, ty, tw) = if beside { (pw + 20.0, 0.0, w - pw - 20.0) } else { (0.0, ph + 12.0, w) };
    let n = gfx::lines(&f.small, what, tw, lu(16.8), 0.0, 12).map_or(0, |x| x.1);
    let end = ty + lu(19.6) + 4.0 + if by { lu(16.8) + 4.0 } else { 0.0 } + 4.0 + n as f32 * lu(16.8);
    (pw, ph, (tx, ty, tw), (end + 12.0).max(ph - 36.0))
}
fn lay(r: &Row, w: f32, f: &Fonts) -> Lay {
    let (cw, ch) = ctl_size(&r.ctl, w, f);
    if r.name.is_empty() || matches!(r.ctl, Ctl::Part(..)) { return Lay { inline: false, h: ch + 2.0 * PAD, cw, ch, text_h: 0.0, tw: w }; }
    let inline = gfx::width(&f.row, r.name, 0.0) + 20.0 + cw <= w;
    let tw = if inline { w - cw - 20.0 } else { w };
    let rows = |tw: f32, max: u32| if r.help.is_empty() { 0 } else { gfx::lines(&f.small, r.help, tw, lu(16.8), 0.0, max).map_or(0, |x| x.1) };
    let (inline, tw) = if inline && rows(tw, 4) > 3 { (false, w) } else { (inline, tw) }; // (a long line about it beside a wide control: the control goes under it instead)
    let n = rows(tw, 4);
    let text_h = lu(19.6) + if n > 0 { 2.0 + n as f32 * lu(16.8) } else { 0.0 };
    Lay { inline, h: if inline { text_h.max(ch) } else { text_h + 10.0 + ch } + 2.0 * PAD, cw, ch, text_h, tw }
}

impl Pages {
    // ("--settings taskbar", a menu's "taskbar settings": that page opened, with its way back)
    pub fn set_section(&mut self, id: &str) { let n = page_at(id); self.trail = if n == 0 { vec![] } else { vec![(0, 0.0)] }; self.sect = n; self.more_on = false; self.scroll = 0.0; self.find.set(""); self.find_on = false; self.sure = None; }
    pub fn show_more(&mut self) { self.more_on = true; } // (the snapshot check)
    // which part of these pages shows (the page, More, Tweaks' mode): a change of it crossfades (nhome.rs)
    pub fn view(&self) -> usize { (self.sect * 2 + self.more_on as usize) * 32 + self.mode * 2 + self.picks.is_arr() as usize }
    pub(super) fn shows_themes(&self) -> bool { self.sect == page_at("themes") }
    pub(super) fn show_themes(&mut self) { self.set_section("themes"); }
    pub fn demo_waiting(&mut self) { self.waiting = Some(J::parse(r#"{"name":"Midnight Drive","author":"suhlair","wallpaper":true,"video":"gif","pictures":3,"shot":false}"#)); self.undo_ok = true; self.show_themes(); }
    // one page back (Esc, or the name at the top); false: this is the first
    pub fn page_back(&mut self) -> bool {
        if !self.find.value.is_empty() { self.find.set(""); self.find_on = false; return true; }
        let Some((n, at)) = self.trail.pop() else { return false };
        self.sect = n; self.more_on = false; self.scroll = at; self.sure = None; true
    }
    // Page keys: waiting for the key to be pressed, and that key. It leaves whatever page had it before
    pub fn catching(&self) -> bool { self.catch.is_some() }
    pub fn catch_key(&mut self, combo: Option<String>, key: &str, s: &J) -> Vec<Action> {
        if key == "Escape" { self.catch = None; return vec![Action::Redraw]; }
        let (Some(n), Some(c)) = (self.catch, combo) else { return vec![] };
        self.catch = None;
        if n == SEARCH_KEY { return vec![save(&[("searchKey", J::Str(c))]), Action::Redraw]; }
        let mut k = if s.get("pageKeys").is_obj() { s.get("pageKeys").clone() } else { J::Obj(vec![]) };
        for (id, _) in crate::ncontrols::PAGE_KEYS { if crate::ncontrols::key_of(s, id) == c { k.put(id, J::s("")); } }
        k.put(crate::ncontrols::PAGE_KEYS[n].0, J::Str(c));
        vec![save(&[("pageKeys", k)]), Action::Redraw]
    }
    // this page's own buttons
    pub(super) fn custom_btn(&mut self, b: &'static str, n: usize, s: &J) -> Vec<Action> {
        match b {
            "pkey" => { self.catch = Some(n); vec![Action::Redraw] }
            "skeyoff" => { self.catch = None; vec![save(&[("searchKey", J::s(""))]), Action::Redraw] }
            "pkeyoff" => { use crate::ncontrols::{key_of, PAGE_KEYS}; let id = PAGE_KEYS[n].0; let mut k = J::Obj(s.get("pageKeys").obj().iter().filter(|k| k.0 != id).map(|(k, v)| (k.to_string(), v.clone())).collect()); let def = key_of(&J::Null, id).to_string();
                if !def.is_empty() { for p in PAGE_KEYS { if p.0 != id && key_of(s, p.0) == def { k.put(p.0, J::s("")); } } } // (another line took its key meanwhile: that one lets go)
                vec![save(&[("pageKeys", k)])] }
            "back" => { self.page_back(); vec![Action::Redraw] }
            "cmore" => { self.more_on = !self.more_on; vec![Action::Redraw] }
            "asciimusic" => vec![save(&[("wallAsciiMusic", J::Bool(!crate::nascii::on_music(s)))])],
            "livebeat" => vec![save(&[("wallLiveBeat", J::Bool(!s.get("wallLiveBeat").truthy()))])],
            "tour" => vec![Action::Home("tour".into())],
            "gohome" => vec![Action::Home("page:home".into())], // (Settings' and Tweaks' first page)
            "desktop" | "deskundo" => {
                match crate::gfx::confirm(&mut self.sure, Hit::Btn(b, 0), 3.0) { 0 => return vec![], 1 => return vec![Action::Redraw], _ => {} } // (both change much at once)
                vec![Action::Dialog(b.into(), String::new()), Action::Toast(if b == "desktop" { "Bringing your desktop over\u{2026}" } else { "Taking it off again\u{2026}" }.into())]
            }
            "clock24" => vec![save(&[("clock24", J::Bool(!s.get("clock24").truthy()))])],
            "updates" => vec![save(&[("updateCheck", J::Bool(!s.get("updateCheck").truthy()))])],
            "treset" => {
                match crate::gfx::confirm(&mut self.sure, Hit::Btn(b, 0), 3.0) { 0 => return vec![], 1 => return vec![Action::Redraw], _ => {} }
                vec![Action::Dialog("treset".into(), String::new()), Action::Redraw]
            }
            "tforget" => { // the kept look let go (asked twice: it can't be got back); the hub's answer hides the row
                match crate::gfx::confirm(&mut self.sure, Hit::Btn(b, 0), 3.0) { 0 => return vec![], 1 => return vec![Action::Redraw], _ => {} }
                vec![Action::Ask("p:canundo".into(), "/theme/forget".into(), true), Action::Redraw]
            }
            "resetlook" => {
                match crate::gfx::confirm(&mut self.sure, Hit::Btn(b, 0), 3.0) { 0 => return vec![], 1 => return vec![Action::Redraw], _ => {} } // (0: a double-click is one click)
                vec![Action::Send("settings".into(), "/settings".into(), "{\"styles\":{},\"decor\":[],\"fontAll\":\"\"}".into()), Action::Toast("Edit look's changes are gone".into())] // (as Edit look's own "Reset everything", neditor.rs, but parts hidden from Home stay so: there is no undo here)
            }
            _ => self.set.button(b, 0, s), // (the rest are nsettings.rs's: the setup, backups, the start with Windows)
        }
    }
    // the frame rate typed is saved when the box is left or Enter pressed; not a number: the box shows what it is again
    pub(super) fn fps_done(&mut self) {
        if !std::mem::take(&mut self.fps_on) { return; }
        let v = self.fps.value.trim().parse::<u32>();
        self.fps.set("");
        if let Ok(v) = v { self.later.push(save(&[("wallFps", J::Str(v.clamp(crate::hub::FPS.0, crate::hub::FPS.1).to_string()))])); }
    }

    // a preset's name typed: saved when the box is left or Enter pressed; nothing typed, or the same: as it was
    pub(super) fn name_done(&mut self) {
        let Some(id) = self.naming.take() else { return }; let v = self.name_box.value.trim().to_string();
        let Some(p) = self.presets.iter_mut().find(|p| p.0 == id).filter(|p| !v.is_empty() && p.1 != v) else { return };
        p.1 = v.clone(); self.later.push(Action::Send("p:presets".into(), format!("/preset/{id}/name"), J::Obj(vec![("name".into(), J::Str(v))]).js()));
    }

    // the rows whose words have every word typed: (the page, the row). `names`: by name, page and ALSO only, not by the line about it
    fn found(&self, s: &J, q: &str, names: bool) -> Vec<(usize, Row)> {
        let mut out: Vec<(usize, Row)> = vec![];
        for n in 1..PAGES.len() { for (title, _, rows) in self.rows(n, s) { for r in rows {
            if matches!(r.ctl, Ctl::Waiting(..) | Ctl::Go(..)) { continue; }
            let name = if r.name.is_empty() { title } else { r.name };
            let picks = match &r.ctl { Ctl::Seg(_, l, _) | Ctl::Thumbs(_, l, _) if !names => l.iter().map(|x| x.1).collect::<Vec<_>>().join(" "), _ => String::new() };
            if !has_words(&format!("{} {name} {picks} {} {}", PAGES[n].1, if names { "" } else { r.help }, ALSO.iter().find(|a| a.0 == name).map_or("", |a| a.1)), q) { continue; }
            // (a list is not shown among the results: a click opens its page, or says what it needs first)
            out.push((n, if matches!(r.ctl, Ctl::Part(..)) { Row { why: r.why, ..row(name, "", Ctl::Go(n, String::new())) } } else { Row { sub: false, name, ..r } }));
        } } }
        out
    }
    // the names alone and the page each is on, for the search panel (nsearch.rs): the ones with the words in their own name first
    pub fn finds(s: &J, q: &str) -> Vec<(&'static str, &'static str)> {
        let mut v: Vec<(&'static str, &'static str)> = vec![];
        for (n, r) in Pages::new().found(s, q, true) { if !v.iter().any(|x| x.0 == r.name) { v.push((r.name, PAGES[n].1)); } }
        v.sort_by_key(|x| !has_words(x.0, q)); v
    }
    // opened from somewhere else with something searched for
    pub fn look_for(&mut self, q: &str) { self.set_section(""); self.find.set(q); self.find_on = !q.is_empty(); }

    // what a page holds: its cards, and their rows
    fn rows(&self, page: usize, s: &J) -> Vec<Group> {
        let beta = |id: &str| s.get("beta").has_str(id);
        let extra = |id: &str| s.get("extras").has_str(id);
        let cur = |key: &str, dflt: &str| { let own = s.get(&format!("{key}Own")); let v = if own.is_str() { own } else { s.get(key) }; if v.str().is_empty() { dflt.to_string() } else { v.str().to_string() } }; // (styleOwn / layoutOwn: your own pick, under Shuffle favourites' one)
        let flip = |name, help, id: &'static str| row(name, help, Ctl::Switch(beta(id), Hit::Flip("beta", id)));
        let unflip = |name, help, id: &'static str| row(name, help, Ctl::Switch(!beta(id), Hit::Flip("beta", id))); // (saved as what is switched off)
        let ext = |name, help, id: &'static str| row(name, help, Ctl::Switch(extra(id), Hit::Flip("extras", id)));
        let bar = |name, help, id: &'static str| row(name, help, Ctl::Switch(!s.get("barOff").has_str(id), Hit::Flip("barOff", id))); // (hub\settings.rs BAR_OFF)
        let btn = |t: &str, what: &'static str, main: bool| (t.to_string(), Hit::Btn(what, 0), main);
        let sure = |b: &'static str| self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn(b, 0));
        let ask = |t: &str, b: &'static str| btn(if sure(b) || self.set.sure(b) { "Click again" } else { t }, b, false);
        let one = |t: &str, b: &'static str| Ctl::Btns(vec![btn(t, b, false)]);
        let on_off = |on: bool| if on { "On" } else { "Off" };
        // what is behind everything now, and what keeps other settings from doing anything (every `why` below comes from these)
        let set_ = |k: &str| !s.get(k).str().is_empty();
        let circle = s.get("wallRings").str() == "bars"; let any_rings = set_("wallRings"); // (rings: silk or chrome, a background of their own; the circle of bars goes on top of any)
        let ink = set_("wallInk"); let live = set_("wallLive"); let by = if ink { "Turn off Moving ink first, it covers this." } else if live { "Turn off Live wallpapers first, it covers this." } else { BY_RINGS };
        let (rings, vid, sl, solid) = (any_rings && !circle || ink || live, set_("wallVideo"), set_("slideDir"), gfx::solid(s));
        let own_wall = set_("wallpaper") || vid || sl; let walled = own_wall || rings || !s.get("wallLayers").arr().is_empty();
        let hidden = |part: &str| if s.get("layout").str() == "blank" { !s.get("blankParts").has_str(part) } else { s.get("hiddenSections").has_str(part) };
        let no_anim = crate::anim::mode_name() == "off";
        // (the other monitors' own background: some rows work on it too, whatever the main screen shows)
        let theirs = s.get("wallOther").str() == "own"; let (vid2, sl2) = (theirs && set_("wallVideo2"), theirs && set_("slideDir2")); let (moves2, wall2) = (vid2 || sl2, vid2 || sl2 || theirs && set_("wallpaper2"));
        let pick_off = |set: bool, words: &str, pick: &'static str, no: &str, off: &'static str| { let mut b = vec![btn(words, pick, false)]; if set { b.push(btn(no, off, false)); } Ctl::Btns(b) };
        let rings_now = WRINGS.iter().find(|w| w.0 == s.get("wallRings").str()).map_or("Off", |w| w.1);
        match PAGES[page].0 {
            "" => vec![],
            "themes" => {
                let mut g: Vec<Group> = vec![];
                if let Some(j) = &self.waiting {
                    let n = j.get("pictures").num() as usize;
                    let mut brings: Vec<String> = vec!["its colours and layout".into()];
                    if j.get("wallpaper").truthy() { brings.push("a wallpaper".into()); }
                    match j.get("video").str() { "gif" => brings.push("a moving GIF background".into()), "video" => brings.push("a video background".into()), _ => {} }
                    if n > 0 { brings.push(format!("{n} picture{} for Edit look", if n == 1 { "" } else { "s" })); }
                    let what = format!("Changes {}. Your apps, games and folders stay.", brings.join(", "));
                    g.push(("Use this theme?", false, vec![row("", "", Ctl::Waiting(what, !j.get("author").str().is_empty()))]));
                }
                // (Keep this one: the look on screen becomes the one to keep; the age warns of a kept look that is an old one)
                let kept = match self.undo_days { 0 => "From before you tried themes today", 1..=6 => "From before you tried themes, a few days ago", _ => "From before you tried themes, over a week ago" };
                if self.undo_ok { g.push(("", false, vec![row("Your old look", kept, Ctl::Btns(vec![btn(if sure("tundo") { "Click again" } else { "Go back to it" }, "tundo", true), ask("Keep this one", "tforget")]))])); }
                let mut own = vec![row("Save this look as a preset", "Stays here until you delete it, whatever you reset or try. Click its name to rename it", one(match self.saving { None => "Save as preset", Some((_, false)) => "Saving\u{2026}", _ => "Saved" }, "psave"))];
                if !self.presets.is_empty() { own.push(row("", "", Ctl::Mine(self.presets.len()))); }
                g.push(("Your presets", false, own));
                g.push(("Ready-made themes", false, vec![row("", "", Ctl::Ready)]));
                g.push(("", false, vec![go("share", ""), row("Reset the look", "Your presets, apps and other settings stay", Ctl::Btns(vec![ask("Reset", "treset")]))]));
                g
            }
            "share" => vec![("", false, vec![row("Save my look as a file", "The picture inside shows your apps and games", one("Save\u{2026}", "export")), row("Open a theme file", "", one("Open\u{2026}", "load")),
                row("Open theme files with a double-click", "", Ctl::Switch(self.assoc == Some(true), Hit::Btn("assoc", 0)))])],
            "colours" => {
                let mut themes = vec![row("", "", Ctl::Themes)];
                if self.mine.is_some() { themes.push(row("Your own colours", "", one("Go back to them", "mine"))); }
                vec![("", false, vec![row("Accent colour", "", Ctl::Colour("accent")), row("Quick picks", "", Ctl::Swatches), row("Background colour", "", Ctl::Colour("bg")), flip("Follow the album cover", "Colours change with the song", "artcolor"), flip("High contrast", "", "contrast")]),
                    ("Colour themes", false, themes)]
            }
            "background" => {
                let nothing = "Needs a video or a slideshow.";
                let still = set_("wallOther"); // (the album's glow: only where you chose no background. Other monitors with their own or none, and the Music page's full screen, may show it still)
                let layers = s.get("wallLayers").arr().len();
                vec![("", false, vec![block(block(block(row("Picture", "", pick_off(set_("wallpaper"), "Choose\u{2026}", "wallpaper", "Remove", "wpoff")), rings, by), vid, BY_VIDEO), sl, BY_SLIDES),
                        block(row("Video or GIF", "", pick_off(vid, "Choose\u{2026}", "video", "Remove", "vidoff")), rings, by),
                        block(block(row("Slideshow", "Plays everything in a folder", pick_off(sl, "Choose a folder\u{2026}", "slides", "Stop", "slideoff")), rings, by), vid, BY_VIDEO),
                        block(row("Video and GIF speed", speed_help(s.get("wallSpeed").str()), Ctl::Slide(6)), (rings || !vid && !sl) && !moves2, nothing),
                        { let show2 = sl2 && !vid2; sub(block(block(row("Change every", "", Ctl::Seg("slideMins", &WSLIDE, cur("slideMins", "5"))), rings && !show2, if ink { "Needs Moving ink turned off." } else if live { "Needs Live wallpapers turned off." } else { "Needs Music rings turned off." }), vid && !show2, "Needs the video removed."), !sl && !show2, "Needs a slideshow.") },
                        row("Moving ink", "Drawn live on your graphics card", Ctl::Seg("wallInk", &WINK, cur("wallInk", ""))),
                        sub(row("Ink colours", "", Ctl::Seg("wallInkCols", &WINKC, cur("wallInkCols", "silver"))), !ink, "Needs Moving ink turned on."),
                        row("Live wallpapers", "Slow moving pictures drawn on your graphics card", Ctl::Seg("wallLive", &WLIVE, cur("wallLive", ""))),
                        row("More live wallpapers", "From Afterglow by sharknado55", Ctl::Seg("wallLive", &WLIVE2, cur("wallLive", ""))),
                        sub(row("Colours", "", Ctl::Seg("wallLiveCols", &WLIVEC, cur("wallLiveCols", "own"))), !live, "Needs Live wallpapers turned on."),
                        sub(row("Speeds up with the music", "Slower where a song is quiet, a push on each beat", Ctl::Switch(s.get("wallLiveBeat").truthy(), Hit::Btn("livebeat", 0))), !live, "Needs Live wallpapers turned on."),
                        block(row("Darkness", "", Ctl::Slide(4)), !walled && !wall2, NEEDS_WALL),
                        row("Frames per second", "For videos and effects. Lower is lighter on your PC", Ctl::Fps(cur("wallFps", "30")))]),
                    ("", false, vec![go("rings", rings_now), go("effects", ""), go("monitors", match s.get("wallOther").str() { "none" => "Plain", "own" => "Their own", _ => "Same" })]),
                    ("", true, vec![block(row("Fit", "", Ctl::Seg("wallFit", &WFIT, cur("wallFit", "fill"))), !own_wall && !wall2 || rings && !wall2, "Needs a picture, video or slideshow."),
                        block(row("Video size", "Smaller uses less memory", Ctl::Seg("wallSize", &WSIZE, cur("wallSize", "full"))), (rings || !vid && !sl) && !moves2, nothing),
                        row("Layers", "See-through pictures on top, up to 4", Ctl::Btns(if layers == 0 { vec![btn("Add\u{2026}", "layer", false)] } else if layers >= 4 { vec![btn("Remove all", "layersoff", false)] } else { vec![btn("Add\u{2026}", "layer", false), btn("Remove all", "layersoff", false)] }))]
                        .into_iter().chain([row("Album cover detail", "How sharp the cover is behind everything", Ctl::Slide(2)), row("Album cover brightness", "", Ctl::Slide(0))].into_iter()
                            .map(|r| block(r, solid || (rings || walled && !beta("nowplaying")) && !still, "Needs the album cover as your background."))).collect())]
            }
            "rings" => { let off = !any_rings; let none = off || circle;
                vec![("", false, vec![block(row("Rings", "", Ctl::Seg("wallRings", &WRINGS, cur("wallRings", ""))), off && beta("visualizer"), "Turn off the Visualizer first (in Music)."),
                    block(row("Shape", "", Ctl::Seg("wallRingShape", &WRSHAPE, cur("wallRingShape", "bands"))), none, NEEDS_RINGS),
                    block(flip("Flash on the beat", "", "ringglow"), none, NEEDS_RINGS),
                    block(row("When music stops", "", Ctl::Seg("wallRingIdle", &WRIDLE, cur("wallRingIdle", "settle"))), none, NEEDS_RINGS),
                    block(flip("Bars in the middle of the screen", "", "barsmid"), !circle, NEEDS_CIRCLE),
                    block(flip("Spin the bars", "", "barsspin"), !circle, NEEDS_CIRCLE),
                    block(block(flip("Vinyl record inside the bars", "", "barsvinyl"), !circle, NEEDS_CIRCLE), beta("barsmid"), "Turn off Bars in the middle of the screen first."),
                    block(flip("Hide the album cover", "", "nocover"), off, "Needs Music rings turned on.")])]
            }
            "effects" => vec![("", false, vec![block(row("Movement", "Drifts by itself, or follows your mouse", Ctl::Seg("wallMotion", &WMOTION, cur("wallMotion", ""))), !walled && !wall2, NEEDS_WALL),
                row("Pulse to the music", "", Ctl::Seg("wallBeat", &WBEAT, cur("wallBeat", ""))), row("Particles", "", Ctl::Seg("wallDust", &WDUST, cur("wallDust", ""))),
                row("ASCII letters", "Draws your background in small letters", Ctl::Seg("wallAscii", &WASCII, cur("wallAscii", ""))),
                sub(row("Letter size", "Small letters show more detail", Ctl::Slide(5)), !set_("wallAscii"), "Needs ASCII letters turned on."),
                sub(row("ASCII on the Music page", "Off: the Music page shows your background as it is", Ctl::Switch(crate::nascii::on_music(s), Hit::Btn("asciimusic", 0))), !set_("wallAscii"), "Needs ASCII letters turned on."),
                flip("Time of day", "Darker at night, warmer in the evening", "walltime")].into_iter()
                .chain(crate::nwall::battery().0.then(|| row("On battery", "", Ctl::Seg("wallBattery", &WBATT, cur("wallBattery", ""))))).collect())], // (only on a PC that has a battery)
            "monitors" => { let (not, v2on, s2on) = (!theirs, set_("wallVideo2"), set_("slideDir2"));
                vec![("", false, vec![row("Background", "", Ctl::Seg("wallOther", &WOTHER, cur("wallOther", ""))),
                    block(block(block(row("Their picture", "", pick_off(set_("wallpaper2"), "Choose\u{2026}", "wall2", "Remove", "wpoff2")), not, NEEDS_OWN), v2on, BY_VIDEO), s2on, BY_SLIDES),
                    block(row("Their video", "About twice the work for your PC", pick_off(v2on, "Choose\u{2026}", "video2", "Remove", "vidoff2")), not, NEEDS_OWN),
                    block(block(row("Their slideshow", "", pick_off(s2on, "Choose a folder\u{2026}", "slides2", "Stop", "slideoff2")), not, NEEDS_OWN), v2on, BY_VIDEO)])] }
            "layout" => {
                let panels = crate::nhome::panels(s); let dots = panels || s.get("nav").str() == "dots"; // (nhome.rs: the names grow from the round dots only)
                let mut look = vec![row("Style", "", Ctl::Thumbs("style", &STYLES, cur("style", "mix")))];
                if gfx::neon_style(s) { look.push(sub(row("Neon colours", "", Ctl::Seg("neonPair", &PAIRS, cur("neonPair", "capri"))), false, "")); }
                look.push(row("Layout", "", Ctl::Thumbs("layout", &LAYOUTS, cur("layout", "split"))));
                vec![("", false, look), ("", false, vec![row("Tile size", "", Ctl::Thumbs("tileSize", &SIZES, cur("tileSize", "m"))), block(row("Page switcher", "", Ctl::Seg("nav", &NAVS, cur("nav", ""))), panels, "Always dots in the Edge and Picture layouts."),
                        ext("Hide the page switcher", "Keys 1 to 9 and the left and right arrows change page. It shows while your mouse is at the top of the screen", "nonav"),
                        sub(ext("Never show it", "Not even with your mouse at the top. Right-click the background to get to Home or Settings", "nonavever"), !extra("nonav"), "Needs Hide the page switcher."),
                        row("Animations", "", Ctl::Seg("animations", &ANIMS, crate::anim::mode_name().to_string())), sub(row("Animation speed", match s.get("animSpeed").str().parse::<f32>().unwrap_or(1.0) { x if x < 0.99 => "Slower than normal", x if x > 1.01 => "Faster than normal", _ => "The middle is normal" }, Ctl::Slide(7)), no_anim, BY_NO_ANIM)]), // (the one in use is lit: never chosen, that is Full)
                    ("", true, vec![block(flip("Make everything bigger", "", "big"), panels, "Not in the Edge and Picture layouts."), if panels { block(row("Hide names until hovered", "", Ctl::Switch(true, Hit::Why("Always so in the Edge and Picture layouts."))), true, "Always so in the Edge and Picture layouts.") } else { unflip("Hide names until hovered", "", "tilenames") }, block(unflip("Show the name when hovered", "", "nohovername"), beta("tilenames") && !panels, "Needs Hide names until hovered."),
                        block(flip("Page name next to its dot", "", "dotnames"), !dots, "Needs Page switcher set to Dots."), unflip("Line under the top bar", "", "noline"),
                        block(flip("Home flies in", "", "flyin"), no_anim, BY_NO_ANIM), block(flip("Other pages fly in", "", "flyinpages"), no_anim, BY_NO_ANIM),
                        row("Shuffle favourites", "Star the styles and layouts you like above", Ctl::Seg("shuffle", &SHUFFLE, cur("shuffle", "")))])]
            }
            "edit" => vec![("", false, vec![row("Move or change anything", "Click a part of the screen, then drag it, resize it or recolour it", Ctl::Btns(vec![btn("Start", "edit", true)])), row("Reset Edit look", "", Ctl::Btns(vec![ask("Reset", "resetlook")]))])],
            "home" => vec![("", false, vec![part("Show on Home", "sections"), row("24-hour clock", "", Ctl::Switch(s.get("clock24").truthy(), Hit::Btn("clock24", 0)))]),
                ("", false, vec![go("apps", ""), go("gametiles", ""), go("folders", ""), go("files", ""), go("widgets", ""), row("Bring over my old desktop", if s.get("deskUndo").num() > 0.0 { "Undo takes off only what it added. Your real files stay" } else { "Adds the apps, games and files on your Windows desktop to Home. Nothing is moved" }, Ctl::Btns(if s.get("deskUndo").num() > 0.0 { vec![ask("Undo", "deskundo"), ask("Bring over", "desktop")] } else { vec![ask("Bring over", "desktop")] }))]),
                ("", true, vec![flip("Rest when idle", "Shows just the clock and song after a minute", "rest"), ext("PC stats in the corner", "", "stats"), block(ext("Microphone switch", "", "mic"), crate::nhome::panels(s), "The Edge and Picture layouts have no sound buttons."), block(block(flip("Small sound buttons", "", "compactsound"), crate::nhome::panels(s), "The Edge and Picture layouts have no sound buttons."), hidden("sound"), "Needs Sound shown on Home.")])],
            "apps" => vec![("", false, vec![part("Apps", "apps")])],
            "gametiles" => vec![("", false, vec![part("Games on Home", "games")])],
            "folders" => vec![("", false, vec![part("Folders", "folders")])],
            "files" => vec![("", false, vec![part("Files", "files")])],
            "widgets" => vec![("", false, vec![part("Widgets", "widgets")])],
            "music" => {
                let vis = beta("visualizer");
                vec![("", false, vec![ext("Lyrics and karaoke", "Click the microphone by the music buttons on Home. The words are looked up online by song name, on LRCLIB", "lyrics"), sub(flip("Hide \"No lyrics for this song\"", "Karaoke then shows only the cover for songs without words", "nonowords"), !extra("lyrics"), "Needs Lyrics and karaoke turned on.")]), ("", false, vec![block(block(flip("Cover glitches on big beats", "", "glitch"), crate::nhome::panels(s), "Not in the Edge and Picture layouts."), no_anim || vis || beta("vinyl") || gfx::neon_style(s), if vis { "Turn off the Visualizer first." } else if beta("vinyl") { "Turn off Vinyl record first." } else if no_anim { BY_NO_ANIM } else { "Not in Style Neon." }), block(block(block(flip("Visualizer", "Sound bars instead of the album cover", "visualizer"), beta("vinyl"), "Turn off Vinyl record first."), any_rings, "Turn off Music rings first."), no_anim, BY_NO_ANIM),
                        sub(flip("Without the dark box", "", "barsbare"), !vis, "Needs the Visualizer turned on."),
                        block(block(block(flip("Vinyl record", "The album cover as a spinning record", "vinyl"), circle && beta("barsvinyl") && !beta("barsmid"), "The record is already inside the Music rings."), any_rings && beta("nocover"), "Turn off Hide the album cover first (in Music rings)."), vis, "Turn off the Visualizer first."),
                        block(block(block(flip("Full screen Music page", "The album cover's colours fill the whole page", "nowplaying"), rings, by), set_("wallDust") && cur("wallDust", "") == "stars" && !own_wall, "Turn off the Stars first (in Effects)."), solid, BY_SOLID)]),
                    ("", false, vec![go("rings", rings_now), go("queue", on_off(extra("queue"))), go("keyboard", if matches!(s.get("kbMode").str(), "colour" | "glow") { "On" } else { "Off" })])]
            }
            "queue" => {
                let q = extra("queue"); const NEEDS_QUEUE: &str = "Needs Up next turned on."; const PANELS: &str = "The Edge and Picture layouts have a queue button in the song panel at the top.";
                vec![("", false, vec![ext("Show what's up next", "From your Spotify queue", "queue"), block(block(row("Where it goes", "", Ctl::Thumbs("queueStyle", &QUEUES, cur("queueStyle", "line"))), !q, NEEDS_QUEUE), crate::nhome::panels(s), PANELS),
                    block(block(block(flip("Show the next song's name", "", "nextsong"), !q, NEEDS_QUEUE), cur("queueStyle", "line") != "line", "Needs Where it goes set to Line."), crate::nhome::panels(s), PANELS),
                    block(ext("Album covers in the queue", "Looked up online, on Deezer", "qcovers"), !q, NEEDS_QUEUE)])]
            }
            // a Wooting keyboard's lights (wooting.rs). "kbgames" in the look switches = the lights stay duskscape.'s in games too
            "keyboard" => {
                let kb = if matches!(s.get("kbMode").str(), "colour" | "glow") { s.get("kbMode").str() } else { "off" }; const NEEDS_KEYS: &str = "Needs Keyboard lights turned on.";
                vec![("", false, vec![row("Keyboard lights", crate::wooting::status(), Ctl::Seg("kbMode", &KEYS, kb.to_string())), block(row("Brightness", "", Ctl::Slide(1)), kb == "off", NEEDS_KEYS), block(unflip("Turn off in games", "", "kbgames"), kb == "off", NEEDS_KEYS)])]
            }
            "games" => {
                let home = cur("homeGames", if s.get("gamesView").str() == "icons" { "icons" } else { "covers" }); // (unset: follows the Games page)
                let (cards, no_games) = (home == "covers", hidden("games")); const NEEDS_GAMES: &str = "Needs Games shown on Home.";
                let mut mode = vec![ext("Game mode", "Closes the apps you pick while you play", "gamemode")];
                if extra("gamemode") { mode.push(part("Apps closed in Game mode", "gameclose")); }
                mode.push(go("profiles", ""));
                vec![("", false, vec![block(block(row("Games on Home as", "", Ctl::Thumbs("homeGames", &VIEWS, home)), no_games, NEEDS_GAMES), crate::nhome::panels(s), "The Edge and Picture layouts always show games as icons."), row("Games page as", "", Ctl::Thumbs("gamesView", &VIEWS, cur("gamesView", "covers"))), unflip("Show playtime", "", "noplaytime")]),
                    ("", false, mode),
                    ("", true, vec![block(block(block(flip("Covers for games without one", "", "gamecards"), no_games, NEEDS_GAMES), !cards, "Needs Games on Home as Covers."), crate::nhome::panels(s), "The Edge and Picture layouts always show games as icons.")])]
            }
            "profiles" => vec![("", false, vec![part("Game profiles", "profiles")])],
            // everything about duskscape.'s taskbar (nbar.rs; paint_back: "Normal" and Solid have nothing to see through)
            "taskbar" => {
                let tint = set_("barTint"); let look = s.get("barLook").str(); let see = !matches!(look, "" | "solid") || tint && look.is_empty() || !matches!(s.get("barSearch").str(), "" | "solid");
                const SEE: &str = "Needs a see-through Taskbar look."; let hides = extra("barhide");
                let on = |v: Vec<Row>| v.into_iter().map(|r| block(r, !extra("taskbar"), NEEDS_BAR)).collect::<Vec<_>>();
                let mut more = vec![row("Its own colour", if look == "clear" && s.get("barSee").num() >= 100.0 { "Turn See-through down to see it on a Clear taskbar" } else { "" }, pick_off(tint, "Choose\u{2026}", "barTint", "Remove", "tintoff")), row("Look while search is open", "", Ctl::Seg("barSearch", &BSEARCH, cur("barSearch", ""))),
                    block(flip("Solid behind a maximised window", "", "barmaxsolid"), !see && !rings, SEE), ext("Match the window above it", "", "barmatch"),
                    block(block(ext("Blend into the Music page", "", "clearbar"), !beta("nowplaying"), "Needs the full screen Music page."), look == "solid", "Needs a Taskbar look other than Solid."),
                    bar("Window previews", "Shown when you point at an open app", "previews"), bar("Middle click closes a window", "", "midclose"), ext("Scroll to change the volume", "Turn the mouse wheel over the taskbar", "barwheel")];
                more.push(block(part("Hide the taskbar on some pages", "barauto"), hides, "Needs Hide it until needed turned off."));
                let mut main: Vec<Row> = std::iter::once(ext("Use duskscape.'s taskbar", "Hides the Windows taskbar", "taskbar")).chain(on(vec![row("Side of the screen", if s.get("barSide").str().is_empty() { "" } else { "Your windows make room there while duskscape. runs" }, Ctl::Seg("barSide", &BSIDE, cur("barSide", ""))), row("Taskbar size", if s.get("barSize").str().is_empty() { "" } else { "Your windows make room for it while duskscape. runs" }, Ctl::Seg("barSize", &BSIZE, cur("barSize", ""))), row("Taskbar look", if look == "glass" { "A floating glass bar: a start button and the song on the left" } else { "" }, Ctl::Seg("barLook", &BLOOK, cur("barLook", ""))), sub(row("See-through", "", Ctl::Slide(3)), !see, SEE),
                        bar("Icons in the middle", "", "centre"), ext("Hide it until needed", match s.get("barSide").str() { "top" => "Touch the top of the screen to bring it back", "left" => "Touch the left edge of the screen to bring it back", "right" => "Touch the right edge of the screen to bring it back", _ => "Touch the bottom of the screen to bring it back" }, "barhide")])).collect();
                if look == "glass" { main.insert(4, block(sub(flip("Only as wide as its apps", "The bar shrinks to the middle, your background shows beside it", "glassfit"), false, ""), !extra("taskbar"), NEEDS_BAR)); main.insert(4, block(sub(flip("Keep the icons' colours", "App icons on the bar stay as they are instead of turning white", "glasscolor"), false, ""), !extra("taskbar"), NEEDS_BAR)); } // (right under Taskbar look)
                vec![("", false, main), ("", false, on(vec![go("barparts", ""), go("pins", "")])), ("", true, on(more))]
            }
            "barparts" => { let no_clock = s.get("barOff").has_str("clock"); const NEEDS_CLOCK: &str = "Needs the Clock turned on.";
                vec![("", false, vec![block(row("duskscape. name", "", Ctl::Switch(!extra("nobrand"), Hit::Flip("extras", "nobrand"))), s.get("barLook").str() == "glass", "The Glass taskbar has a start button there."), ext("Search button", "A magnifying glass that opens search", "barfind"), bar("Music controls", "", "music"), bar("Clock", "", "clock"), block(sub(bar("Date under the clock", "", "date"), no_clock, NEEDS_CLOCK), matches!(s.get("barSide").str(), "left" | "right") || matches!(s.get("barSize").str(), "xs" | "s"), "Only fits on a Large taskbar at the top or bottom."), sub(bar("Notification dot", "", "dot"), no_clock, NEEDS_CLOCK),
                    bar("Hidden icons button", "The small arrow with sound and background apps", "tray"), bar("No internet icon", "", "wifi"), bar("Lines under open apps", "", "rundots")].into_iter().map(|r| block(r, !extra("taskbar"), NEEDS_BAR)).collect())] }
            "pins" => vec![("", false, vec![block(part("Pinned apps", "pins"), !extra("taskbar"), NEEDS_BAR)])],
            "search" => vec![("", false, vec![ext("Windows key opens search", "", "winkey"), {
                let k = s.get("searchKey").str(); let on = self.catch == Some(SEARCH_KEY); let mut b = vec![(if on { "Press a key\u{2026}".to_string() } else { crate::ncontrols::key_label(k) }, Hit::Btn("pkey", SEARCH_KEY), on)]; if !k.is_empty() { b.push(("Off".into(), Hit::Btn("skeyoff", 0), false)); }
                row("Search key", if on { "F1 to F11, or Alt, Ctrl + Alt or Ctrl + Shift with a letter, a number or Space. Esc stops" } else if !k.is_empty() && crate::HOTKEY_TAKEN.load(std::sync::atomic::Ordering::Relaxed) { "Another program already uses this key. Pick a different one" } else { "Another key that opens search, from any program" }, Ctl::Btns(b)) }, block(ext("Number keys switch pages", "", "numkeys"), extra("nonav"), "Always on while the page switcher is hidden."), ext("Clipboard history in search", "Your last 25 copied texts, never saved to disk", "cliptools"), ext("Screenshot button", "", "screenshot")]), ("", false, vec![go("pagekeys", "")])],
            "pagekeys" => { use crate::ncontrols::{key_label, key_of, PAGE_KEYS};
                let line = |n: usize| { let (id, name) = PAGE_KEYS[n]; let mut b = vec![(if self.catch == Some(n) { "Press a key\u{2026}".to_string() } else { key_label(key_of(s, id)) }, Hit::Btn("pkey", n), self.catch == Some(n))]; if s.get("pageKeys").has(id) { b.push(("Reset".into(), Hit::Btn("pkeyoff", n), false)); }
                    row(name, if n == 0 { "Click a button, then press the key you want, also with Ctrl or Shift. Esc stops" } else { "" }, Ctl::Btns(b)) };
                vec![("", false, (0..2).map(line).collect()), ("Straight to a page", false, (2..PAGE_KEYS.len()).filter(|&n| PAGE_KEYS[n].0 != "tweaks" || extra("tweaks")).map(line).collect())] }
            "tools" => vec![("", false, vec![ext("PC tweaks page", "Speeds up and cleans up Windows", "tweaks"), ext("Quick notes", "On the System page", "notes"), ext("Close frozen apps", "On the System page", "kill"), ext("Clear temp files", "On the System page", "temp"), flip("One drive at a time", "The System page's Storage card shows one drive, with buttons to change it. Only matters with more than one drive", "onedrive")]),
                ("", false, vec![go("sort", ""), go("big", ""), go("dupes", "")])],
            "sort" => vec![("", false, vec![part("Tidy up loose files", "sort")])],
            "big" => vec![("", false, vec![part("Biggest files", "big")])],
            "dupes" => vec![("", false, vec![part("Duplicate files", "dupes")])],
            "general" => {
                let mut up = vec![row("Tell me about new versions", "Checks GitHub once a day. Nothing installs until you click Update", Ctl::Switch(s.get("updateCheck").truthy(), Hit::Btn("updates", 0))),
                    sub(ext("Only show it here", "No notice at the top of the screen. The Update button is still on this page", "nonews"), !s.get("updateCheck").truthy(), "Needs Tell me about new versions.")];
                if crate::nhome::new_version(s).is_some() { up.push(match s.get("updateHow").str() {
                    "can" => row("A new version is out", "Update downloads it, checks it is really ours, then closes and opens duskscape. again. Your setup stays", Ctl::Btns(vec![btn("What's new", "update", false), btn("Update", "updatenow", true)])),
                    "busy" => row("Getting the new version\u{2026}", "duskscape. closes and opens again when it's ready", Ctl::Btns(vec![])),
                    "failed" => row("Couldn't update", "Nothing was changed. Try again, or get it from the page", Ctl::Btns(vec![btn("Open the page", "update", false), btn("Try again", "updatenow", true)])),
                    _ => row("A new version is out", "", Ctl::Btns(vec![btn("Get it", "update", true)])) }); }
                vec![("", false, std::iter::once(row("Start with Windows", "", Ctl::Switch(self.set.startup(), Hit::Btn("startup", 0)))).chain(up).collect()),
                    ("", false, vec![row("Mouse cursor", "Changes it in all of Windows. Your own: a folder with cursor files. Off brings back the one you had", Ctl::Btns(vec![("Off".into(), Hit::Btn("curoff", 0), self.cursors.is_empty()), ("Your own\u{2026}".into(), Hit::Btn("curown", 0), self.cursors == "own")])),
                        sub(row("Ready-made cursors", "Click one to put it on", Ctl::Btns(crate::hub::cursors::PACKS.iter().enumerate().map(|(i, p)| (p.1.to_string(), Hit::Btn("curpack", i), self.cursors == p.0)).collect())), false, "")]),
                    ("", false, vec![go("backup", ""), row("Quick tour", "How to get around duskscape.", one("Show me", "tour")), row("Find my apps and games again", "", one("Search\u{2026}", "setup")), row("Reset everything", "All settings go back to how they came", Ctl::Btns(vec![ask("Reset", "reset")]))])]
            }
            _ => vec![("", false, vec![row("Save a backup", "Everything except a background video and your presets", one("Save\u{2026}", "backup")), row("Open a backup", "Replaces what you have now", Ctl::Btns(vec![ask("Open\u{2026}", "restore")]))])],
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn custom_page(&mut self, rt: &ID2D1RenderTarget, x0: f32, y0: f32, cw: f32, view: D2D_RECT_F, acc: D2D1_COLOR_F, s: &J, pill: (D2D1_COLOR_F, D2D1_COLOR_F), edge: D2D1_COLOR_F, out: &mut Vec<Action>) -> f32 {
        let f = self.fonts.as_ref().unwrap() as *const Fonts; let f = unsafe { &*f };
        self.set.begin(s, out);
        let base = { let mut b = gfx::Matrix3x2::default(); unsafe { rt.GetTransform(&mut b); } b }; let fly = self.fly; let shift = |dx: f32| unsafe { rt.SetTransform(&(gfx::Matrix3x2::translation(dx, 0.0) * base)) }; // (flyinpages: what is drawn next is shifted, off the transform the page came in with; clicks stay where parts land)
        let q = self.find.value.trim().to_string(); let finding = !q.is_empty();
        let sect = if finding { 0 } else { self.sect };
        crate::anim::within(("custom", sect, &q)); // (a switch at the same spot on another page is another switch)
        let colw = cw.min(WIDE); let x = x0 + (cw - colw) / 2.0;
        // the cards: (heading, rows). What needs something else first is left out (found by searching, it says what)
        let mut more = false;
        let mut cards: Vec<(String, Vec<Row>)> = vec![];
        if finding {
            for (n, r) in self.found(s, &q, false) { let t = PAGES[n].1; if cards.last().is_none_or(|c| c.0 != t) { cards.push((t.into(), vec![])); } cards.last_mut().unwrap().1.push(r); }
        } else if sect == 0 {
            cards = LIST.iter().map(|l| (String::new(), l.iter().map(|id| go(id, "")).collect())).collect();
        } else {
            for (t, m, rows) in self.rows(sect, s) {
                let rows: Vec<Row> = rows.into_iter().filter(|r| !r.why.starts_with("Needs")).collect();
                if rows.is_empty() { continue; }
                more |= m; if !m || self.more_on { cards.push((t.into(), rows)); }
            }
        }
        for r in cards.iter_mut().flat_map(|c| c.1.iter_mut()) {
            if !r.why.is_empty() { r.help = r.why; } // (what is in its way, in place of the line about it)
            if let Ctl::Part(id, h) = &mut r.ctl { *h = self.set.part(rt, id, 0.0, 0.0, colw - 2.0 * IN, view, acc, s, pill, true, out); }
        }
        // the top: the first page's name and the search box; on another, the way back and its name
        shift(-fly_page(fly, 0, x + colw + 60.0));
        let mut y = y0; self.on_pic = ["wallpaper", "wallVideo", "slideDir"].iter().any(|k| !s.get(k).str().is_empty()); // (the words outside the cards: white on a picture, grey ones vanish on a bright one)
        let to = PAGES[self.trail.last().map_or(0, |t| t.0)].1;
        if finding { y += 38.0; } // (searching has no way back, but the search box must not jump while you type)
        let back = if sect > 0 { Some((to, "back")) } else if finding { None } else { Some(("Home", "gohome")) };
        self.top(rt, x, &mut y, colw, PAGES[sect].1, back, sect == 0, view, acc);
        if finding && cards.is_empty() { if let Some(l) = gfx::line(&f.row, "Nothing found.", colw, lu(19.6), 0.0) { gfx::text(rt, &l, x + 4.0, y, gfx::c_dim()); } y += 30.0; }
        for (n, (title, rows)) in cards.iter().enumerate() {
            shift(fly_page(fly, 1 + n.min(3), view.right - x + 60.0));
            if !title.is_empty() { if let Some(l) = gfx::line(&f.b, title, colw, lu(19.6), 0.0) { gfx::text(rt, &l, x + 4.0, y + 4.0, if self.on_pic { gfx::c_text() } else { gfx::c_dim() }); } y += lu(19.6) + 12.0; }
            let ind = |r: &Row| if r.sub { 22.0 } else { 0.0 };
            let lays: Vec<Lay> = rows.iter().map(|r| lay(r, colw - 2.0 * IN - ind(r), f)).collect();
            let h = lays.iter().map(|l| l.h).sum::<f32>() + 8.0;
            let card = rect(x, y, colw, h);
            gfx::fill(rt, card, 16.0, D2D1_COLOR_F { a: 0.82, ..pill.0 }); gfx::border(rt, card, 16.0, mix(edge, 0.6));
            let mut ry = y + 4.0;
            for (n, (r, l)) in rows.iter().zip(&lays).enumerate() {
                let a = rect(x + IN + ind(r), ry, colw - 2.0 * IN - ind(r), l.h);
                if n > 0 { let icon = if matches!(r.ctl, Ctl::Go(p, _) if sect == 0 && !PAGES[p].2.is_empty()) { 44.0 } else { 0.0 }; gfx::fill(rt, rect(a.left + icon, ry, a.right - a.left - icon, 1.0), 0.0, hex("#ffffff12", 1.0)); }
                if a.bottom < view.top || a.top > view.bottom { ry += l.h; continue; }
                // (something is in its way: dimmed, its controls take no mouse. A switch left on can still be switched off)
                if !r.why.is_empty() {
                    let (n, m) = (self.spots.len(), self.mouse.take());
                    let own = rect(x, a.top, colw, l.h); // (only the row is drawn to the side, not the whole page once for each dimmed row)
                    gfx::layer(rt, vis(own, view), 0.5, || self.row(rt, r, l, a, s, acc, pill, view, f, out));
                    self.mouse = m; self.spots.truncate(n);
                    self.spots.push((vis(a, view), match &r.ctl { Ctl::Switch(true, h) => h.clone(), _ => Hit::Why(r.why) }));
                } else { self.row(rt, r, l, a, s, acc, pill, view, f, out); }
                ry += l.h;
            }
            y += h + 16.0;
        }
        if more { self.more_bar(rt, x, &mut y, colw, self.more_on, Hit::Btn("cmore", 0), view, acc, pill, edge); }
        y - 16.0 - y0
    }

    // a page's top (Settings and Tweaks): the way back (its words, its button) if there is one, the page's name, the search box if it has one
    #[allow(clippy::too_many_arguments)]
    pub(super) fn top(&mut self, rt: &ID2D1RenderTarget, x: f32, y: &mut f32, colw: f32, title: &str, back: Option<(&str, &'static str)>, search: bool, view: D2D_RECT_F, acc: D2D1_COLOR_F) {
        let f = self.fonts.as_ref().unwrap() as *const Fonts; let f = unsafe { &*f };
        if let Some((to, btn)) = back {
            let b = rect(x - 8.0, *y, gfx::width(&f.row, to, 0.0) + 36.0, 32.0);
            let hov = self.hover_at(&b, view);
            if hov { gfx::fill(rt, b, 9.0, hex("#ffffff12", 1.0)); }
            gfx::svg_stroke(rt, "M15 5l-7 7 7 7", b.left + 4.0, *y + 7.0, 18.0, 2.2, acc);
            if let Some(l) = gfx::line(&f.row, to, 300.0, lu(19.6), 0.0) { gfx::text(rt, &l, b.left + 25.0, *y + (32.0 - lu(19.6)) / 2.0, if hov || self.on_pic { gfx::c_text() } else { gfx::c_dim() }); }
            self.spots.push((vis(b, view), Hit::Btn(btn, 0)));
            *y += 38.0;
        }
        if let Some(l) = crate::neditor::made("Segoe UI Variable Display", 600, 28.0).and_then(|ft| gfx::line(&ft, title, colw, 38.0, 0.0)) { gfx::text(rt, &l, x, *y, gfx::c_text()); }
        *y += 38.0 + 14.0;
        if search {
            let b = rect(x, *y, colw, 40.0);
            let caret = self.find_on.then(|| self.find.blink());
            self.find.draw(rt, b, &f.row, acc, caret);
            self.spots.push((vis(b, view), Hit::Find));
            *y += 40.0 + 16.0;
        }
    }
    // the bar that unfolds the rarer things
    #[allow(clippy::too_many_arguments)]
    pub(super) fn more_bar(&mut self, rt: &ID2D1RenderTarget, x: f32, y: &mut f32, colw: f32, open: bool, hit: Hit, view: D2D_RECT_F, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), edge: D2D1_COLOR_F) {
        let b = rect(x, *y, colw, 44.0); let hov = self.hover_at(&b, view);
        gfx::fill(rt, b, 14.0, D2D1_COLOR_F { a: 0.82, ..if hov { hex("#1f1f25", 1.0) } else { pill.0 } }); gfx::border(rt, b, 14.0, if hov { acc } else { mix(edge, 0.6) });
        if let Some(l) = gfx::line(&self.fonts.as_ref().unwrap().b, if open { "Show less" } else { "More" }, colw, lu(19.6), 0.0) {
            let lx = x + (colw - l.width - 22.0) / 2.0; gfx::text(rt, &l, lx, *y + (44.0 - lu(19.6)) / 2.0, gfx::c_text());
            gfx::svg_stroke(rt, if open { "M6 15l6-6 6 6" } else { "M6 9l6 6 6-6" }, lx + l.width + 6.0, *y + 14.0, 16.0, 2.2, gfx::c_dim());
        }
        self.spots.push((vis(b, view), hit));
        *y += 44.0 + 16.0;
    }
    // a button at x, y (`main`: filled with the accent). Returns its right edge
    #[allow(clippy::too_many_arguments)]
    pub(super) fn button(&mut self, rt: &ID2D1RenderTarget, x: f32, y: f32, label: &str, hit: Hit, main: bool, view: D2D_RECT_F, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F)) -> f32 {
        let font = &self.fonts.as_ref().unwrap().b; let l = gfx::line(font, label, 600.0, lu(19.6), 0.0);
        let b = rect(x, y, gfx::width(font, label, 0.0) + 32.0, 36.0); let hov = self.hover_at(&b, view);
        if main { gfx::fill(rt, b, 10.0, acc); } else { gfx::fill(rt, b, 10.0, if hov { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, b, 10.0, if hov { acc } else { pill.1 }); }
        if let Some(l) = l { gfx::text(rt, &l, b.left + (b.right - b.left - l.width) / 2.0, b.top + (36.0 - lu(19.6)) / 2.0, gfx::c_text()); }
        self.spots.push((vis(b, view), hit)); b.right
    }

    // one row in `a`: its name and one line about it, and its control (at the right, or under the name where it does not fit)
    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, rt: &ID2D1RenderTarget, r: &Row, l: &Lay, a: D2D_RECT_F, s: &J, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), view: D2D_RECT_F, f: &Fonts, out: &mut Vec<Action>) {
        let (x, y, w) = (a.left, a.top, a.right - a.left);
        let ty = if l.inline { y + (l.h - l.text_h) / 2.0 } else { y + PAD };
        if let Ctl::Part(id, _) = &r.ctl { self.set.part(rt, id, x, y + PAD, w, view, acc, s, pill, false, out); return; }
        if let Ctl::Go(n, now) = &r.ctl { // a page: its icon (on the first list), its name, what it is set to, and an arrow; the whole row opens it
            let whole = rect(x - IN + 5.0, y + 1.0, w + 2.0 * IN - 10.0, l.h - 2.0); let hov = self.hover_at(&whole, view);
            if hov { gfx::fill(rt, whole, 11.0, hex("#ffffff0f", 1.0)); }
            let mid = y + l.h / 2.0; let icon = PAGES[*n].2; let first = !icon.is_empty() && self.sect == 0 && self.find.value.trim().is_empty();
            if first { let b = rect(x, mid - 15.0, 30.0, 30.0); gfx::fill(rt, b, 8.0, acc); gfx::svg_stroke(rt, icon, b.left + 6.0, b.top + 6.0, 18.0, 2.0, crate::nsetup::on_accent(acc)); }
            if let Some(t) = gfx::line(&f.row, r.name, w - 60.0 - l.cw, lu(19.6), 0.0) { gfx::text(rt, &t, x + if first { 44.0 } else { 0.0 }, mid - lu(19.6) / 2.0, gfx::c_text()); }
            if let Some(t) = gfx::line(&f.row, now, 200.0, lu(19.6), 0.0) { gfx::text(rt, &t, x + w - 24.0 - t.width, mid - lu(19.6) / 2.0, gfx::c_dim()); }
            gfx::svg_stroke(rt, "M9 5l7 7-7 7", x + w - 16.0, mid - 8.0, 16.0, 2.2, gfx::c_dim());
            self.spots.push((vis(whole, view), Hit::Go(*n)));
            return;
        }
        if !r.name.is_empty() {
            if let Some(n) = gfx::line(&f.row, r.name, l.tw, lu(19.6), 0.0) { gfx::text(rt, &n, x, ty, gfx::c_text()); }
            if !r.help.is_empty() { if let Some((h, _)) = gfx::lines(&f.small, r.help, l.tw, lu(16.8), 0.0, 4) { gfx::text(rt, &h, x, ty + lu(19.6) + 2.0, gfx::c_dim()); } }
        }
        let (cx, cy) = if l.inline { (x + w - l.cw, y + (l.h - l.ch) / 2.0) } else { (x, y + PAD + if r.name.is_empty() { 0.0 } else { l.text_h + 10.0 }) };
        let words = |ft: &Font, t: &str, b: D2D_RECT_F| { if let Some(n) = gfx::line(ft, t, b.right - b.left, lu(19.6), 0.0) { gfx::text(rt, &n, b.left + (b.right - b.left - n.width) / 2.0, b.top + (b.bottom - b.top - lu(19.6)) / 2.0, gfx::c_text()); } };
        match &r.ctl {
            Ctl::Go(..) | Ctl::Part(..) => {} // (drawn above)
            Ctl::Switch(on, hit) => { // (the whole row is the switch)
                crate::ncontrols::switch(rt, rect(cx, cy, 40.0, 22.0), *on, self.hover_at(&a, view), acc);
                self.spots.push((vis(a, view), hit.clone()));
            }
            Ctl::Thumbs(key, list, cur) => {
                let (k, per) = (tk(key), thumbs_per(l.cw, thumb_n(key, list.len()), tk(key))); let (tw, th) = (BW * k, BH * k);
                for (n, (v, name)) in list.iter().enumerate() {
                    let t = rect(cx + (n % per) as f32 * (tw + 8.0), cy + (n / per) as f32 * (th + 30.0), tw, th);
                    let whole = rect(t.left, t.top, tw, th + 22.0);
                    let (lit, hov) = (v == cur, self.hover_at(&whole, view));
                    gfx::fill(rt, t, 9.0, if hov { hex("#1f1f25", 1.0) } else { pill.0 });
                    thumb_in(rt, key, v, t, k, acc);
                    if lit {
                        gfx::ring_box(rt, t, 9.0, 2.0, acc);
                        let (tx, ty) = (t.right - 12.0, t.top + 12.0); // a small tick on the one chosen (white on the accent)
                        gfx::circle(rt, tx, ty, 8.0, acc); gfx::svg_stroke(rt, "M5 12.5l4.5 4.5L19 7.5", tx - 6.0, ty - 6.0, 12.0, 2.6, rgba(255, 255, 255, 1.0));
                    } else { gfx::border(rt, t, 9.0, if hov { acc } else { pill.1 }); }
                    if let Some(n) = gfx::line(&f.small, name, tw + 8.0, lu(16.8), 0.0) { gfx::text(rt, &n, t.left + (tw - n.width) / 2.0, t.bottom + 4.0, if lit { gfx::c_text() } else { gfx::c_dim() }); }
                    self.spots.push((vis(whole, view), Hit::Pick(key, v.to_string())));
                    // Shuffle favourites on: a star at the top left marks a favourite (filled with the accent), a click on it flips it
                    let fav = match *key { "style" => "favStyles", "layout" => "favLayouts", _ => "" };
                    if !fav.is_empty() && !s.get("shuffle").str().is_empty() {
                        let (on, sb) = (s.get(fav).has_str(v), rect(t.left + 2.0, t.top + 2.0, 24.0, 24.0));
                        let star = "M12 2.5l2.9 6.1 6.6.8-4.9 4.6 1.3 6.6L12 17.3l-5.9 3.3 1.3-6.6-4.9-4.6 6.6-.8z";
                        gfx::circle(rt, sb.left + 12.0, sb.top + 12.0, 11.0, hex("#0b0b0dcc", 1.0));
                        if on { gfx::svg(rt, star, sb.left + 4.0, sb.top + 4.0, 16.0, acc); } else { gfx::svg_stroke(rt, star, sb.left + 4.0, sb.top + 4.0, 16.0, 1.6, if self.hover_at(&sb, view) { acc } else { gfx::c_dim() }); }
                        self.spots.push((vis(sb, view), Hit::Flip(fav, *v)));
                    }
                }
            }
            Ctl::Fps(_) | Ctl::Seg(..) => {
                let (key, list, cur) = match &r.ctl { Ctl::Seg(k, l, c) => (*k, *l, c), Ctl::Fps(c) => ("wallFps", &WFPS[..], c), _ => return };
                let typed = matches!(r.ctl, Ctl::Fps(_)); let o = rect(cx, cy, l.cw - if typed { 84.0 } else { 0.0 }, 34.0);
                if typed { // any other number: typed here (saved by Enter or a click elsewhere)
                    let b = rect(o.right + 8.0, cy, 76.0, 34.0); let own = !list.iter().any(|x| x.0 == cur);
                    if !self.fps_on { let v = if own { cur.as_str() } else { "" }; if self.fps.value != v { self.fps.set(v); } }
                    let caret = self.fps_on.then(|| self.fps.blink());
                    self.fps.draw(rt, b, &f.row, acc, caret);
                    if own && !self.fps_on { gfx::ring_box(rt, b, 10.0, 2.0, acc); }
                    self.spots.push((vis(b, view), Hit::Fps));
                }
                gfx::fill(rt, o, 10.0, pill.0); gfx::border(rt, o, 10.0, pill.1);
                // the accent box glides to the choice picked (anim.rs)
                let ws: Vec<f32> = list.iter().map(|x| gfx::width(&f.b, x.1, 0.0) + 28.0).collect();
                if let Some(n) = list.iter().position(|x| x.0 == cur) {
                    let (to_x, to_w) = (cx + 3.0 + ws[..n].iter().sum::<f32>(), ws[n]);
                    let (hx, hw) = (crate::anim::slide(crate::anim::here("segx", &o), to_x, 0.22), crate::anim::slide(crate::anim::here("segw", &o), to_w, 0.22));
                    gfx::fill(rt, rect(hx, cy + 3.0, hw, 28.0), 8.0, acc);
                }
                let mut sx = cx + 3.0;
                for (v, name) in list.iter() {
                    let b = rect(sx, cy + 3.0, gfx::width(&f.b, name, 0.0) + 28.0, 28.0);
                    let lit = v == cur;
                    if !lit && self.hover_at(&b, view) { gfx::fill(rt, b, 8.0, hex("#ffffff12", 1.0)); }
                    words(if lit { &f.b } else { &f.row }, name, b);
                    self.spots.push((vis(b, view), Hit::Pick(key, v.to_string())));
                    sx = b.right;
                }
            }
            Ctl::Slide(n) => {
                // 0..1 on the slider = 0.4x..1.6x (the middle is as it was); the keyboard's: 10..100 percent
                let (n, b) = (*n, s.get(["coverBright", "kbBright", "coverDetail", "barSee", "wallDim", "wallAsciiSize", "wallSpeed", "animSpeed"][*n]).num());
                if n >= 6 { if !self.bright[n].dragging() { self.bright[n].value = (s.get(["wallSpeed", "animSpeed"][n - 6]).str().parse::<f32>().unwrap_or(1.0).log2() / 4.0 + 0.5).clamp(0.0, 1.0); } } // (each step doubles or halves: 0.25x, 0.5x, 1x, 2x, 4x are evenly apart)
                else if n == 5 { if !self.bright[5].dragging() { self.bright[5].value = ((b - 6.0) / 18.0).clamp(0.0, 1.0) as f32; } } // (the letters' size, 6..24)
                else if n == 4 { if !self.bright[4].dragging() { self.bright[4].value = (b / 80.0).clamp(0.0, 1.0) as f32; } } // (the wallpaper's darkness, 0..80 percent)
                else if n == 3 { if !self.bright[3].dragging() { self.bright[3].value = (b / 100.0).clamp(0.0, 1.0) as f32; } } // (the taskbar's see-through, 0..100 percent)
                else if n == 2 { if !self.bright[2].dragging() { self.bright[2].value = ((6.0 - gfx::detail_sigma(s.get("coverDetail"))) / 4.8).clamp(0.0, 1.0); } }
                else if !self.bright[n].dragging() { self.bright[n].value = if b <= 0.0 { [0.5, 0.78][n] } else if n == 1 { ((b - 10.0) / 90.0).clamp(0.0, 1.0) as f32 } else { ((b - 0.4) / 1.2).clamp(0.0, 1.0) as f32 }; }
                let b = rect(cx, cy, l.cw, 32.0);
                let hov = self.hover_at(&b, view);
                self.bright[n].draw(rt, b, acc, hov);
                self.spots.push((vis(b, view), Hit::Slide(n)));
            }
            Ctl::Colour(key) => {
                let b = rect(cx, cy, l.cw, 36.0);
                crate::ncontrols::color_box(rt, b, s.get(key).str(), &f.row, acc, pill, self.hover_at(&b, view));
                self.spots.push((vis(b, view), Hit::Btn(key, 0)));
            }
            Ctl::Swatches => for (n, c) in SWATCHES.iter().enumerate() {
                let b = rect(cx + n as f32 * 34.0, cy, 26.0, 26.0);
                gfx::circle(rt, b.left + 13.0, b.top + 13.0, 13.0, hex(c, 1.0));
                gfx::ring(rt, b, 2.0, if s.get("accent").str().eq_ignore_ascii_case(c) || self.hover_at(&b, view) { rgba(255, 255, 255, 0.9) } else { hex("#ffffff33", 1.0) });
                self.spots.push((vis(b, view), Hit::Btn("swatch", n)));
            },
            Ctl::Btns(list) => {
                let mut bx = cx;
                for (label, hit, main) in list.iter() { bx = self.button(rt, bx, cy, label, hit.clone(), *main, view, acc, pill) + 8.0; }
            }
            Ctl::Waiting(what, by) => { // the screenshot at the left (16:9), what the file says at the right, and the two buttons under that (waiting_place)
                let Some(j) = self.waiting.clone() else { return };
                let (pw, ph, (tx, ty, tw), btop) = waiting_place(what, *by, w, f);
                let p = rect(cx, cy, pw, ph);
                match self.shot.as_mut() {
                    Some((px, bmp)) => { if bmp.is_none() { *bmp = gfx::bitmap(rt, px, px.w as f32 / pw); } if let Some(b) = bmp { gfx::draw_rounded(rt, b, p, 10.0); } }
                    None => { gfx::fill(rt, p, 10.0, pill.0); gfx::border(rt, p, 10.0, pill.1); if let Some(n) = gfx::line(&f.small, "No picture in this theme", pw - 16.0, lu(16.8), 0.0) { gfx::text(rt, &n, p.left + (pw - n.width) / 2.0, p.top + (ph - lu(16.8)) / 2.0, gfx::c_dim()); } }
                }
                let name = if j.get("name").str().is_empty() { "A duskscape. theme" } else { j.get("name").str() };
                let (tx, mut ty) = (cx + tx, cy + ty);
                if let Some(n) = gfx::line(&f.b, name, tw, lu(19.6), 0.0) { gfx::text(rt, &n, tx, ty, gfx::c_text()); } ty += lu(19.6) + 4.0;
                if *by { if let Some(n) = gfx::line(&f.small, &format!("by {}", j.get("author").str()), tw, lu(16.8), 0.0) { gfx::text(rt, &n, tx, ty, gfx::c_dim()); } ty += lu(16.8) + 4.0; }
                if let Some((l, _)) = gfx::lines(&f.small, what, tw, lu(16.8), 0.0, 12) { gfx::text(rt, &l, tx, ty + 4.0, gfx::c_dim()); }
                let mut bx = tx;
                for (label, hit, main) in [("Use it", Hit::Btn("tuse", 0), true), ("Cancel", Hit::Btn("tcancel", 0), false)] { bx = self.button(rt, bx, cy + btop, label, hit, main, view, acc, pill) + 8.0; }
            }
            Ctl::Ready | Ctl::Mine(_) => { // each whole look's own screenshot, its name under it (and Delete, under one of yours)
                let mine = matches!(r.ctl, Ctl::Mine(_)); let from = if mine { READY.len() } else { 0 };
                let names: Vec<String> = if mine { self.presets.iter().map(|p| p.1.clone()).collect() } else { READY.iter().map(|t| t.1.to_string()).collect() };
                let (cols, tw) = ready_cols(w); let ph = tw * 0.5625;
                for (n, name) in names.iter().enumerate() {
                    let p = rect(cx + (n % cols) as f32 * (tw + 12.0), cy + (n / cols) as f32 * (ph + 34.0), tw, ph);
                    let all = rect(p.left, p.top, tw, if mine { ph } else { ph + 22.0 }); let over = self.hover_at(&all, view);
                    match self.ready.get_mut(from + n).and_then(|r| r.as_mut()) {
                        Some((px, bmp)) => { if bmp.is_none() { *bmp = gfx::bitmap(rt, px, px.w as f32 / tw); if bmp.is_some() && !std::env::args().any(|a| a.starts_with("--snapshot")) { px.px = vec![]; } /* (half a MB each, 13 for all of them. A snapshot draws them once more, on another surface) */ } if let Some(b) = bmp { gfx::draw_rounded(rt, b, p, 10.0); } }
                        None => gfx::fill(rt, p, 10.0, pill.0),
                    }
                    gfx::border(rt, p, 10.0, if over { rgba(255, 255, 255, 0.6) } else { hex("#ffffff24", 1.0) });
                    let sure = |b: &'static str| self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn(b, n));
                    let (using, going) = (mine && sure("puse"), mine && sure("pdel"));
                    if mine && self.naming.is_some() && self.presets.get(n).is_some_and(|p| Some(&p.0) == self.naming.as_ref()) { // its name being typed, over the whole line under its picture
                        let b = rect(p.left, p.bottom + 1.0, tw, 24.0); gfx::fill(rt, b, 7.0, pill.0); gfx::border(rt, b, 7.0, acc); let caret = Some(self.name_box.blink());
                        self.name_box.draw_text(rt, rect(b.left + 8.0, b.top, tw - 16.0, 24.0), &f.small, acc, caret);
                        self.spots.push((vis(b, view), Hit::Name)); self.spots.push((vis(all, view), Hit::Btn("puse", n))); continue;
                    }
                    let words = if using { "Click again to use it" } else if going { "" } else { name.as_str() };
                    let room = if mine && !using { tw - gfx::width(&f.small, "Delete", 0.0) - 30.0 } else { tw }; // (beside Delete, with the pencil between)
                    if mine && !using && !going { // the name and its pencil: click to rename
                        let nw = gfx::width(&f.small, name, 0.0).min(room); let b = rect(p.left, p.bottom, nw + 22.0, 24.0); let on = self.hover_at(&b, view);
                        gfx::svg_stroke(rt, "M4 20l1-5L16 4l4 4L9 19zM13 7l4 4", p.left + nw + 7.0, p.bottom + 6.0, 12.0, 2.0, if on { gfx::c_text() } else { gfx::c_dim() });
                        self.spots.push((vis(b, view), Hit::Btn("pname", n)));
                    }
                    if let Some(l) = gfx::line(&f.small, words, room, lu(16.8), 0.0) { gfx::text(rt, &l, p.left + 2.0, p.bottom + 4.0, if over { gfx::c_text() } else { gfx::c_dim() }); }
                    if mine && !using {
                        let words = if going { "Click again to delete" } else { "Delete" }; let lw = gfx::width(&f.small, words, 0.0);
                        let d = rect(p.right - lw - 8.0, p.bottom, lw + 8.0, 24.0);
                        if let Some(l) = gfx::line(&f.small, words, lw + 2.0, lu(16.8), 0.0) { gfx::text(rt, &l, d.left + 6.0, p.bottom + 4.0, if going || self.hover_at(&d, view) { gfx::c_text() } else { gfx::c_dim() }); }
                        self.spots.push((vis(d, view), Hit::Btn("pdel", n)));
                    }
                    self.spots.push((vis(all, view), Hit::Btn(if mine { "puse" } else { "ready" }, n)));
                }
            }
            Ctl::Themes => { // each theme on its own background colour, its accent as a dot; the one in use ringed
                let (cols, tw) = theme_cols(w);
                for (n, (name, ac, bg)) in PRESETS.iter().chain(MORE.iter()).enumerate() {
                    let t = rect(cx + (n % cols) as f32 * (tw + 8.0), cy + (n / cols) as f32 * 56.0, tw, 48.0);
                    let now = s.get("accent").str().eq_ignore_ascii_case(ac) && s.get("bg").str().eq_ignore_ascii_case(bg);
                    gfx::fill(rt, t, 10.0, hex(bg, 1.0));
                    gfx::circle(rt, t.left + 20.0, t.top + 24.0, 7.0, hex(ac, 1.0));
                    if let Some(n) = gfx::line(&f.row, name, tw - 44.0, lu(19.6), 0.0) { gfx::text(rt, &n, t.left + 36.0, t.top + (48.0 - lu(19.6)) / 2.0, gfx::c_text()); }
                    if now { gfx::ring_box(rt, t, 10.0, 2.0, hex(ac, 1.0)); } else { gfx::border(rt, t, 10.0, if self.hover_at(&t, view) { rgba(255, 255, 255, 0.6) } else { hex("#ffffff24", 1.0) }); }
                    self.spots.push((vis(t, view), if n < PRESETS.len() { Hit::Btn("preset", n) } else { Hit::Btn("more", n - PRESETS.len()) }));
                }
            }
        }
    }
}

// ...drawn small, on its own grid, and scaled up `k` times at `t` (the first setup's layouts too, nsetup.rs)
pub fn thumb_in(rt: &ID2D1RenderTarget, key: &str, v: &str, t: D2D_RECT_F, k: f32, acc: D2D1_COLOR_F) {
    let mut old = gfx::Matrix3x2::default();
    unsafe { rt.GetTransform(&mut old); rt.SetTransform(&(gfx::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: t.left, M32: t.top } * old)); }
    thumb(rt, key, v, rect(0.0, 0.0, BW, BH), acc);
    unsafe { rt.SetTransform(&old); }
}
// a choice's small picture, in `r` (BW x BH, shown larger): a few plain shapes that show what it changes
fn thumb(rt: &ID2D1RenderTarget, key: &str, v: &str, r: D2D_RECT_F, acc: D2D1_COLOR_F) {
    let b = |x: f32, y: f32, w: f32, h: f32| rect(r.left + x, r.top + y, w, h);
    let (ink, mid, faint) = (mix(gfx::c_text(), 0.62), mix(gfx::c_text(), 0.34), mix(gfx::c_text(), 0.15));
    let glow = |x: f32, y: f32, rad: f32, c: D2D1_COLOR_F, a: f32| gfx::radial(rt, b(2.0, 2.0, BW - 4.0, BH - 4.0), r.left + x, r.top + y, rad, rad, mix(c, a), 1.0);
    match key {
        "style" => { // a small Home: the clock over a row of tiles
            if v == "neon" { // (Neon: near black, a green clock, a crimson diamond among the tiles and a crimson corner)
                gfx::fill(rt, b(2.0, 2.0, BW - 4.0, BH - 4.0), 3.0, hex("#04060a", 1.0)); gfx::poly(rt, &[(r.left + BW - 2.0, r.top + 2.0), (r.left + BW - 2.0, r.top + 20.0), (r.left + BW - 10.0, r.top + 2.0)], hex(crate::neon::CRIMSON, 1.0));
                gfx::fill(rt, b(25.0, 10.0, 26.0, 6.0), 0.0, hex(crate::neon::GREEN, 1.0));
                for n in 0..4 { let (cx, cy) = (r.left + 18.5 + n as f32 * 13.0, r.top + 32.5); gfx::poly(rt, &[(cx, cy - 4.5), (cx + 4.5, cy), (cx, cy + 4.5), (cx - 4.5, cy)], if n == 1 { hex(crate::neon::CRIMSON, 1.0) } else { ink }); }
                return;
            }
            if v == "solid" { gfx::fill(rt, b(2.0, 2.0, BW - 4.0, BH - 4.0), 3.0, hex("#16161a", 1.0)); } else { glow(38.0, 23.0, 40.0, acc, 0.75); } // (Solid: one flat dark colour, no glow)
            gfx::fill(rt, b(25.0, 10.0, 26.0, 6.0), 1.0, ink);
            for n in 0..4 { let q = b(14.0 + n as f32 * 13.0, 28.0, 9.0, 9.0); gfx::circle(rt, q.left + 4.5, q.top + 4.5, 3.5, ink); }
        }
        "layout" => match v {
            "blank" => { gfx::fill(rt, b(37.0, 15.0, 2.0, 14.0), 1.0, mid); gfx::fill(rt, b(31.0, 21.0, 14.0, 2.0), 1.0, mid); } // (Empty: only a + to build on)
            "minimal" => { gfx::fill(rt, b(25.0, 12.0, 26.0, 6.0), 1.0, ink); for n in 0..4 { gfx::circle(rt, r.left + 20.0 + n as f32 * 12.0, r.top + 31.0, 3.0, mid); } }
            "split" => { gfx::fill(rt, b(12.0, 7.0, 22.0, 22.0), 3.0, mid); gfx::fill(rt, b(43.0, 8.0, 18.0, 5.0), 1.0, ink); gfx::fill(rt, b(41.0, 17.0, 22.0, 1.5), 0.5, mid); for n in 0..3 { gfx::circle(rt, r.left + 45.0 + n as f32 * 7.0, r.top + 24.0, 2.0, ink); } for n in 0..5 { gfx::circle(rt, r.left + 18.0 + n as f32 * 10.0, r.top + 37.0, 2.5, mid); } }
            "focus" => { gfx::fill(rt, b(33.0, 5.0, 10.0, 2.5), 1.0, ink); gfx::fill(rt, b(27.0, 10.0, 22.0, 22.0), 3.0, mid); for n in 0..3 { gfx::circle(rt, r.left + 31.0 + n as f32 * 7.0, r.top + 38.0, 2.0, ink); } } // (only the cover, or the words)
            "edge" => { gfx::fill_corners(rt, b(3.0, 3.0, 16.0, 8.0), [0.0, 0.0, 4.0, 0.0], mid); gfx::fill_corners(rt, b(28.0, 3.0, 20.0, 6.0), [0.0, 0.0, 3.0, 3.0], ink); gfx::fill_corners(rt, b(BW - 15.0, 3.0, 12.0, 6.0), [0.0, 0.0, 0.0, 3.0], mid); gfx::fill_corners(rt, b(BW - 11.0, 14.0, 8.0, BH - 22.0), [4.0, 0.0, 0.0, 4.0], mid); } // (panels growing out of the edges, the picture between them)
            "picture" => { gfx::fill(rt, b(9.0, BH - 17.0, 13.0, 4.0), 1.0, ink); gfx::fill(rt, b(9.0, BH - 11.0, 20.0, 1.5), 0.5, mid); } // (only the small clock and the song, in the corner)
            "stage" => { gfx::fill(rt, b(27.0, 6.0, 22.0, 22.0), 3.0, mid); gfx::fill(rt, b(9.0, 13.0, 14.0, 4.0), 1.0, ink); gfx::fill(rt, b(11.0, 20.0, 10.0, 1.5), 0.5, mid); gfx::fill(rt, b(54.0, 13.0, 13.0, 3.0), 1.0, ink); for n in 0..3 { gfx::circle(rt, r.left + 56.0 + n as f32 * 4.5, r.top + 21.0, 1.5, ink); } for n in 0..5 { gfx::circle(rt, r.left + 18.0 + n as f32 * 10.0, r.top + 37.0, 2.5, mid); } } // (the cover in the middle, the clock and the song mirrored round it)
            "headline" => { gfx::fill(rt, b(10.0, 5.0, 13.0, 3.0), 1.0, ink); gfx::fill(rt, b(10.0, 12.0, 16.0, 16.0), 2.5, mid); gfx::fill(rt, b(30.0, 17.0, 34.0, 7.0), 1.5, ink); gfx::fill(rt, b(30.0, 26.0, 14.0, 2.0), 1.0, mid); gfx::fill(rt, b(10.0, 31.0, 56.0, 1.5), 0.5, mid); for n in 0..4 { gfx::circle(rt, r.left + 12.5 + n as f32 * 8.0, r.top + 38.0, 2.5, mid); } } // (the song's name as big as a headline)
            _ => {}
        },
        "queueStyle" => { // the player's three buttons and the volume; the queue's three lines (in the accent) where that style puts them
            let q = |x: f32, y: f32| { for n in 0..3 { gfx::fill(rt, b(x, y + n as f32 * 3.0, if n == 2 { 5.0 } else { 8.0 }, 1.5), 0.0, acc); } };
            let cy = if v == "line" { 16.0 } else { 23.0 };
            for (x, rad) in [(22.0, 3.0), (33.0, 5.5), (44.0, 3.0)] { gfx::circle(rt, r.left + x, r.top + cy, rad, ink); }
            gfx::fill(rt, b(61.0, cy - 1.0, 9.0, 2.0), 1.0, mid);
            match v {
                "left" => q(7.0, cy - 4.0),
                "volume" => q(50.0, cy - 4.0),
                "round" => { gfx::ring(rt, b(48.5, cy - 5.5, 11.0, 11.0), 1.5, acc); gfx::fill(rt, b(51.5, cy - 2.0, 5.0, 1.5), 0.0, acc); gfx::fill(rt, b(51.5, cy + 1.0, 5.0, 1.5), 0.0, acc); }
                _ => { q(18.0, 29.0); gfx::fill(rt, b(30.0, 32.0, 26.0, 2.0), 1.0, mid); }
            }
        }
        "tileSize" => {
            let (n, sz) = match v { "s" => (4, 8.0), "l" => (2, 18.0), _ => (3, 12.0) };
            let all = n as f32 * sz + (n - 1) as f32 * 5.0;
            for i in 0..n { gfx::fill(rt, b((BW - all) / 2.0 + i as f32 * (sz + 5.0), (BH - sz) / 2.0, sz, sz), sz / 4.0, mid); }
        }
        _ => match v { // game pictures: tall covers, or small icons with their names
            "icons" => for n in 0..3 { gfx::fill(rt, b(14.0 + n as f32 * 18.0, 11.0, 12.0, 12.0), 3.0, mid); gfx::fill(rt, b(14.0 + n as f32 * 18.0, 28.0, 12.0, 2.0), 1.0, faint); },
            _ => for n in 0..3 { gfx::fill(rt, b(13.5 + n as f32 * 18.0, 10.0, 13.0, 26.0), 2.0, mid); },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ready_made_looks_can_be_used() { // each one's file and picture are there, and the hub's own check takes it
        for (id, name) in READY {
            let dir = format!("{}/../gallery/themes/{id}/", env!("CARGO_MANIFEST_DIR"));
            let f = format!("{dir}theme.duskscapetheme");
            assert_eq!(J::parse(&std::fs::read_to_string(&f).expect(id)).get("name").str(), name); assert_eq!(crate::hub::check_theme(&f), Ok(()), "{id}");
            assert!(std::fs::read(format!("{dir}screenshot.jpg")).is_ok_and(|b| b.starts_with(&[0xff, 0xd8])), "{id}");
        }
    }
    #[test]
    fn grids_fit_their_width() {
        // Style and Layout pictures share one grid of up to five; fewer in a narrow column; never none in a line
        assert_eq!(thumbs_per(680.0, thumb_n("style", 7), 1.5), 5);
        assert_eq!(thumbs_per(680.0, thumb_n("layout", 5), 1.5), 5);
        assert_eq!(thumbs_per(300.0, 7, 1.5), 2);
        assert_eq!(thumbs_per(10.0, 7, 1.0), 1);
        let (cols, tw) = theme_cols(680.0);
        assert!(cols >= 2 && (cols as f32 * tw + (cols as f32 - 1.0) * 8.0 - 680.0).abs() < 0.01);
        assert_eq!(theme_cols(100.0).0, 2);
    }
    #[test]
    fn search_finds_settings() {
        let s = J::parse("{}");
        let f = |q: &str| Pages::finds(&s, q).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert!(f("pulse").contains(&"Pulse to the music") && f("beat music").contains(&"Pulse to the music") && f("VISUALIZER").contains(&"Visualizer"));
        assert_eq!(f("color high"), f("colour high")); assert_eq!(f("color"), f("colour")); assert!(f("colou high").contains(&"High contrast"));
        assert!(f("zzqq").is_empty() && f("visualiser").contains(&"Visualizer") && f("fps").contains(&"Frames per second"));
        assert!(Pages::finds(&s, "windows bar").contains(&("Use duskscape.'s taskbar", "Taskbar")) && f("weather").contains(&"Widgets"));
        assert!(f("taskbar size").contains(&"Taskbar size") && f("rain").contains(&"Particles"));
        let why = |s: &str, q: &str| Pages::new().found(&J::parse(s), q, true).into_iter().next().map(|x| x.1.why); // (a list found keeps what it needs)
        assert!(why("{}", "pinned apps").is_some_and(|w| w.contains("taskbar")) && why(r#"{"extras":["taskbar","barhide"]}"#, "taskbar on some pages").is_some_and(|w| w.contains("Hide it until needed")));
        assert!(["cursor", "mouse", "pixel"].iter().all(|q| Pages::new().found(&s, q, false).iter().any(|r| r.1.name == "Ready-made cursors")));
        for (name, _) in ALSO { assert!((0..PAGES.len()).any(|n| Pages::new().rows(n, &s).iter().any(|g| g.2.iter().any(|r| r.name == name))) || matches!(name, "Apps closed in Game mode" | "Only as wide as its apps"), "{name} is no setting"); }
    }
    #[test]
    fn what_cannot_work_together_is_blocked() {
        let why = |s: &str, name: &str| { let s = J::parse(s); (0..PAGES.len()).flat_map(|n| Pages::new().rows(n, &s)).flat_map(|g| g.2).find(|r| r.name == name).unwrap_or_else(|| panic!("no {name}")).why };
        assert!(why(r#"{"beta":["visualizer"]}"#, "Vinyl record").contains("Visualizer") && why(r#"{"beta":["vinyl"]}"#, "Visualizer").contains("Vinyl record"));
        assert!(why(r#"{"wallRings":"silk"}"#, "Visualizer").contains("Music rings") && why(r#"{"beta":["visualizer"]}"#, "Rings").contains("Visualizer"));
        assert!(why(r#"{"wallRings":"bars"}"#, "Picture").is_empty() && why(r#"{"wallRings":"bars"}"#, "Visualizer").contains("Music rings"));
        assert!(why(r#"{"wallRings":"bars"}"#, "Shape").contains("Needs") && why(r#"{"wallRings":"bars"}"#, "Hide the album cover").is_empty());
        assert!(why(r#"{"wallRings":"silk"}"#, "Spin the bars").contains("Bars") && why(r#"{"wallRings":"bars"}"#, "Vinyl record inside the bars").is_empty() && why(r#"{"wallRings":"bars","beta":["barsmid"]}"#, "Vinyl record inside the bars").contains("middle"));
        assert_eq!(why("{}", "Vinyl record"), ""); assert!(why(r#"{"wallRings":"silk","beta":["nocover"]}"#, "Vinyl record").contains("Hide the album cover") && why(r#"{"beta":["nocover"]}"#, "Vinyl record").is_empty() && why("{}", "Hide the album cover").contains("Needs")); assert_eq!(why(r#"{"wallRings":"silk"}"#, "Vinyl record"), "");
        assert!(why(r#"{"wallInk":"water"}"#, "Picture").contains("Moving ink") && why("{}", "Ink colours").contains("Needs") && why(r#"{"wallInk":"bubble"}"#, "Darkness").is_empty() && why(r#"{"wallInk":"water"}"#, "Rings").is_empty());
        assert!(why(r#"{"wallLive":"tide"}"#, "Picture").contains("Live wallpapers") && why("{}", "Colours").contains("Needs") && why(r#"{"wallLive":"tide"}"#, "Speeds up with the music").is_empty() && why(r#"{"wallLive":"tide"}"#, "Darkness").is_empty() && why(r#"{"wallLive":"tide"}"#, "Moving ink").is_empty());
        assert!(why(r#"{"wallRings":"silk","wallVideo":"a.mp4"}"#, "Picture").contains("Music rings") && why(r#"{"wallVideo":"a.mp4"}"#, "Picture").contains("video") && why("{}", "Picture").is_empty());
        assert!(why("{}", "Movement").contains("Needs") && why(r#"{"wallRings":"silk"}"#, "Movement").is_empty() && why("{}", "Pulse to the music").is_empty());
        // the other monitors' own background opens the rows that work on it, whatever the main screen shows
        for main in ["", r#","wallRings":"silk""#] {
            let open = |own: &str| ["Video size", "Video and GIF speed", "Change every", "Fit", "Darkness", "Movement"].map(|r| why(&format!(r#"{{"wallOther":"own"{own}{main}}}"#), r).is_empty());
            assert_eq!(open(r#","wallVideo2":"a.mp4""#), [true, true, false, true, true, true]); assert_eq!(open(r#","slideDir2":"a""#), [true; 6]);
            assert_eq!(open(r#","wallpaper2":"image/png""#), [false, false, false, true, true, true]);
        }
        assert!(why(r#"{"wallOther":"","wallVideo2":"a.mp4"}"#, "Video size").contains("Needs")); // (chosen once, not used now)
        assert!(why("{}", "Taskbar look").contains("Needs") && why(r#"{"extras":["taskbar"]}"#, "Taskbar look").is_empty() && why("{}", "Use duskscape.'s taskbar").is_empty());
    }
    #[test]
    fn every_page_opens_and_goes_back() {
        for id in ["themes", "colours", "background", "layout", "home", "music", "games", "edit", "taskbar", "tools", "system", "features"] { assert!(page_at(id) > 0, "{id}"); }
        // each page can be reached from the list, and has something on it
        let s = J::parse(r#"{"extras":["taskbar"]}"#); let p = Pages::new(); let mut seen: Vec<usize> = LIST.iter().flat_map(|l| l.iter()).map(|id| page_at(id)).collect(); let mut i = 0;
        while i < seen.len() { let g = p.rows(seen[i], &s); assert!(!g.is_empty()); for r in g.iter().flat_map(|g| &g.2) { if let Ctl::Go(n, _) = r.ctl { if !seen.contains(&n) { seen.push(n); } } } i += 1; }
        assert_eq!(seen.len(), PAGES.len() - 1);
        let mut p = Pages::new(); p.set_section("taskbar"); assert!(p.page_back() && p.sect == 0 && !p.page_back());
    }
}
