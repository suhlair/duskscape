// ---- the Customize page (a part of npages.rs, which draws it in its page area): the sections listed at the left, the
// one opened in a single column at the right. Every control is a row: its name at the left, the control at the right. ----
use super::*;
use std::cell::Cell;

const SECTS: [&str; 8] = ["Themes", "Colours", "Background", "Look & size", "Home", "Music", "Games", "Edit look"];
const SECT_IDS: [&str; 8] = ["themes", "colours", "background", "layout", "home", "music", "games", "edit"]; // (what --custom-section takes; the labels above may change)
const SIDE: f32 = 168.0;               // the list's width; the column starts 32 further on
const BW: f32 = 76.0; const BH: f32 = 46.0; // a choice's picture is drawn on this grid (thumb) and shown 1.5 times larger
fn tk(key: &str) -> f32 { if matches!(key, "style" | "layout") { 1.5 } else { 1.0 } } // how much larger than its grid a choice's picture is shown: Style and Layout are the big ones
const PW: f32 = 320.0;                 // the preview card's width (a screen 288 x 180 inside it)
const PAD: f32 = 11.0;                 // above and below each row
// (the section opened, remembered while duskscape. runs)
thread_local! { static SECT: Cell<usize> = const { Cell::new(0) }; }

type List = &'static [(&'static str, &'static str)];
enum Ctl {
    Switch(bool, Hit),
    Thumbs(&'static str, List, String), // a setting's choices as small pictures: (key, choices, the one chosen)
    Seg(&'static str, List, String),    // ...or as words in one joined box
    Slide(usize),                       // a brightness: 0 Album background's, 1 the keyboard lights', 2 its detail, 3 the taskbar's see-through, 4 the wallpaper's darkness
    Colour(&'static str),
    Swatches,
    Btns(Vec<(String, Hit, bool)>),     // buttons: (words, what it does, filled with the accent)
    Ready,                              // the whole looks that come with duskscape., as pictures (READY)
    Themes,                             // the colour themes, in a grid
    Waiting(String, bool),              // a theme file being looked at: its screenshot, name, author, what it brings (its words, and if it names its author); Use it / Cancel
}
struct Row { name: &'static str, help: &'static str, ctl: Ctl, sub: bool, why: &'static str } // sub: belongs to the row above (set in); why: it can't do anything now, and what is in its way ("": usable). A row with a why is dimmed, takes no clicks and says why under the mouse
struct Lay { inline: bool, h: f32, cw: f32, ch: f32, text_h: f32, tw: f32 }           // inline: the control fits beside the name
fn row(name: &'static str, help: &'static str, ctl: Ctl) -> Row { Row { name, help, ctl, sub: false, why: "" } }
fn sub(r: Row, off: bool, why: &'static str) -> Row { Row { sub: true, ..block(r, off, why) } }
fn block(r: Row, off: bool, why: &'static str) -> Row { if off && r.why.is_empty() { Row { why, ..r } } else { r } } // (several in the way: the first one asked is the one told)
// what can be in the way of more than one setting
const BY_RINGS: &str = "Blocked by Music rings (Customize > Background): they are drawn instead of this. Set Rings to Off first.";
const BY_VIDEO: &str = "Blocked by Video or GIF: it plays instead of this. Remove the video first.";
const BY_SLIDES: &str = "Blocked by Slideshow: it shows instead of this. Stop the slideshow first.";
const BY_SOLID: &str = "Blocked by Style (Customize > Look & size): Solid and Neon have one plain colour here. Pick Mix first.";
const BY_NO_ANIM: &str = "Blocked by Animations (Customize > Look & size): they are Off, so this would not move. Pick another one first.";
const NEEDS_WALL: &str = "Needs a picture, video, slideshow or the music rings behind it. Pick one of those first.";
const NEEDS_RINGS: &str = "Needs the music rings. Set Rings above to Silk or Chrome first.";
const NEEDS_CIRCLE: &str = "Needs the circle of bars. Set Rings above to Bars first.";
const NEEDS_BAR: &str = "Needs duskscape.'s own taskbar. Switch on \"duskscape. taskbar\" first (Settings > Taskbar).";
const NEEDS_OWN: &str = "Needs Background above set to Their own.";
// more words the search finds a setting by (its name, its help, its choices and its headings are searched too)
const ALSO: [(&str, &str); 22] = [("Pulse to the music", "beat flash bass react audio"), ("Rings", "visualizer audio waves beat circle round sound bars spectrum equalizer"), ("Visualizer (sound bars)", "audio equalizer spectrum"), ("Cover as a vinyl record", "disc spin spinning turntable"),
    ("Accent", "theme"), ("Picture", "wallpaper image photo"), ("Video or GIF", "wallpaper live moving animated"), ("Darkness", "dim bright brightness"), ("Animations", "motion transitions smooth speed"), ("Bigger text and tiles", "font scale zoom large"),
    ("High contrast", "accessibility"), ("Taskbar look", "transparent see-through glass"), ("Page switcher", "tabs navigation"), ("Wooting keyboard lights", "rgb"), ("Names only on hover", "labels hide text"), ("Follow the album cover", "auto song music"),
    ("Rest when idle", "sleep screensaver afk"), ("Frames a second", "fps performance lag"), ("Video size", "performance memory resolution"), ("Layout", "arrange position"), ("Shuffle favourites", "random"), ("Change any part of the screen", "move resize font customize")];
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
        Ctl::Slide(_) => (260.0f32.min(w), 32.0),
        Ctl::Colour(_) => (124.0, 36.0),
        Ctl::Swatches => (SWATCHES.len() as f32 * 34.0 - 8.0, 26.0),
        Ctl::Btns(b) => (b.iter().map(|x| gfx::width(&f.b, &x.0, 0.0) + 40.0).sum::<f32>() - 8.0, 36.0),
        Ctl::Themes => (w, (PRESETS.len() + MORE.len()).div_ceil(theme_cols(w).0) as f32 * 56.0 - 8.0),
        Ctl::Ready => { let (cols, tw) = ready_cols(w); (w, READY.len().div_ceil(cols) as f32 * (tw * 0.5625 + 34.0) - 12.0) }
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
    if r.name.is_empty() { return Lay { inline: false, h: ch + 2.0 * PAD, cw, ch, text_h: 0.0, tw: w }; }
    let inline = gfx::width(&f.row, r.name, 0.0) + 20.0 + cw <= w;
    let tw = if inline { w - cw - 20.0 } else { w };
    let rows = |tw: f32, max: u32| if r.help.is_empty() { 0 } else { gfx::lines(&f.small, r.help, tw, lu(16.8), 0.0, max).map_or(0, |x| x.1) };
    let (inline, tw) = if inline && rows(tw, 4) > 3 { (false, w) } else { (inline, tw) }; // (a long line about it beside a wide control: the control goes under it instead)
    let n = rows(tw, 4);
    let text_h = lu(19.6) + if n > 0 { 2.0 + n as f32 * lu(16.8) } else { 0.0 };
    Lay { inline, h: if inline { text_h.max(ch) } else { text_h + 10.0 + ch } + 2.0 * PAD, cw, ch, text_h, tw }
}

impl Pages {
    // (the snapshot check, "--custom-section music": that section opened)
    pub fn set_section(&mut self, name: &str) { if let Some(n) = SECT_IDS.iter().position(|x| x.starts_with(&name.to_lowercase())) { SECT.set(n); } } // (by id: the labels may change)
    // which part of these pages shows (the section, Tweaks' mode): a change of it crossfades (nhome.rs)
    pub fn view(&self) -> usize { SECT.get() * 8 + self.mode }
    pub(super) fn show_themes(&mut self) { SECT.set(0); self.scroll = 0.0; }
    pub fn demo_waiting(&mut self) { self.waiting = Some(J::parse(r#"{"name":"Midnight Drive","author":"suhlair","wallpaper":true,"video":"gif","pictures":3,"shot":false}"#)); self.undo_ok = true; self.show_themes(); }
    // Customize's own buttons: a section picked; Edit look's changes dropped (asked twice)
    pub(super) fn custom_btn(&mut self, b: &'static str, n: usize) -> Vec<Action> {
        match b {
            "panel" => { let q = self.find.value.clone(); crate::nsettings::Settings::finds(&q).get(n).map_or(vec![], |x| vec![Action::Home(format!("settings:{}", x.0))]) } // (found in the Settings panel: opened there, searched for)
            "sect" => { self.find.set(""); self.find_on = false; SECT.set(n); self.scroll = 0.0; self.sure = None; vec![Action::Redraw] }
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
                vec![Action::Send("settings".into(), "/settings".into(), "{\"styles\":{},\"decor\":[],\"fontAll\":\"\"}".into()), Action::Toast("Edit look's changes are gone".into())] // (as Edit look's own "Reset everything": neditor.rs)
            }
            _ => vec![],
        }
    }

    // what the search box finds, in every section: (the section, the heading, the rows)
    fn found(&self, s: &J, q: &str) -> Vec<(usize, &'static str, Vec<Row>)> {
        let mut out = vec![];
        for (n, sect) in SECTS.iter().enumerate() { for (title, rows) in self.rows(n, s) {
            let rows: Vec<Row> = rows.into_iter().filter(|r| !matches!(r.ctl, Ctl::Waiting(..))).filter(|r| {
                let picks = match &r.ctl { Ctl::Seg(_, l, _) | Ctl::Thumbs(_, l, _) => l.iter().map(|x| x.1).collect::<Vec<_>>().join(" "), _ => String::new() };
                has_words(&format!("{sect} {title} {} {} {picks} {}", r.name, r.help, ALSO.iter().find(|a| a.0 == r.name).map_or("", |a| a.1)), q)
            }).map(|r| Row { sub: false, ..r }).collect();
            if !rows.is_empty() { out.push((n, title, rows)); }
        } }
        out
    }
    // the names alone, for the Settings panel's own search (nsettings.rs)
    pub fn finds(s: &J, q: &str) -> Vec<&'static str> { let mut v: Vec<&'static str> = vec![]; for (_, title, rows) in Pages::new().found(s, q) { for r in rows { let n = if r.name.is_empty() { title } else { r.name }; if !v.contains(&n) { v.push(n); } } } v }
    // Customize opened from somewhere else with something searched for ("" = as it was)
    pub fn look_for(&mut self, q: &str) { self.find.set(q); self.find_on = !q.is_empty(); self.scroll = 0.0; }

    // what a section holds: its groups (a card each), and their rows
    fn rows(&self, sect: usize, s: &J) -> Vec<(&'static str, Vec<Row>)> {
        let beta = |id: &str| s.get("beta").has_str(id);
        let extra = |id: &str| s.get("extras").has_str(id);
        let cur = |key: &str, dflt: &str| { let own = s.get(&format!("{key}Own")); let v = if own.is_str() { own } else { s.get(key) }; if v.str().is_empty() { dflt.to_string() } else { v.str().to_string() } }; // (styleOwn / layoutOwn: your own pick, under Shuffle favourites' one)
        let flip = |name, help, id: &'static str| row(name, help, Ctl::Switch(beta(id), Hit::Flip("beta", id)));
        let btn = |t: &str, what: &'static str, main: bool| (t.to_string(), Hit::Btn(what, 0), main);
        // what is behind everything now, and what keeps other settings from doing anything (every `why` below comes from these)
        let set_ = |k: &str| !s.get(k).str().is_empty();
        let circle = s.get("wallRings").str() == "bars"; let any_rings = set_("wallRings"); // (rings: silk or chrome, a background of their own; the circle of bars goes on top of any)
        let (rings, vid, sl, solid) = (any_rings && !circle, set_("wallVideo"), set_("slideDir"), gfx::solid(s));
        let own_wall = set_("wallpaper") || vid || sl; let walled = own_wall || rings || !s.get("wallLayers").arr().is_empty();
        let hidden = |part: &str| if s.get("layout").str() == "blank" { !s.get("blankParts").has_str(part) } else { s.get("hiddenSections").has_str(part) };
        let no_anim = crate::anim::mode_name() == "off";
        match sect {
            0 => {
                let mut themes = vec![row("", "", Ctl::Themes)];
                if self.mine.is_some() { themes.push(row("Your own colours", "As they were before you picked a theme", Ctl::Btns(vec![btn("Back to my colours", "mine", false)]))); }
                let mut file = vec![row("Your whole look", "Style, layout, colours, sizes, wallpaper, video and Edit look with its pictures, as a .duskscapetheme file to share. A small picture of your Home goes inside: your apps and games show in it, not your song, to-dos or weather", Ctl::Btns(vec![btn("Export\u{2026}", "export", false), btn("Import\u{2026}", "load", false)]))];
                file.push(row("Open theme files with duskscape.", "A double-click on a .duskscapetheme shows it here first. Tells Windows for your account only; switched off, that is taken out again", Ctl::Switch(self.assoc == Some(true), Hit::Btn("assoc", 0))));
                let sure = self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn("treset", 0));
                let mut off = vec![];
                let forget = self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn("tforget", 0));
                // (Forget it: the look on screen becomes the one to keep, for a theme you decided to stay on; the age warns of a kept look that is an old one)
                let kept = match self.undo_days { 0 => "Kept today, from before the first theme you tried, however many since. Forget it: stay as you are now", 1..=6 => "Kept a few days ago, from before the first theme you tried. Forget it: stay as you are now", _ => "Kept over a week ago, from before the first theme you tried. Forget it: stay as you are now" };
                if self.undo_ok { off.push(row("Your look before themes", kept, Ctl::Btns(vec![btn(if self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn("tundo", 0)) { "Sure? Click again" } else { "Put my old look back" }, "tundo", true), btn(if forget { "Sure? Click again" } else { "Forget it" }, "tforget", false)]))); }
                off.push(row("Default look", "Colours, layout, background and Edit look as on a first start. Your apps and other settings stay", Ctl::Btns(vec![btn(if sure { "Sure? Click again" } else { "Reset to default" }, "treset", false)])));
                let mut g = vec![("Take a theme off", off), ("Ready-made looks", vec![row("", "", Ctl::Ready)]), ("Colour themes", themes), ("Theme file", file)];
                if let Some(j) = &self.waiting {
                    let n = j.get("pictures").num() as usize;
                    let mut brings: Vec<String> = vec!["its colours and layout".into()];
                    if j.get("wallpaper").truthy() { brings.push("a wallpaper".into()); }
                    match j.get("video").str() { "gif" => brings.push("a moving GIF background".into()), "video" => brings.push("a video background".into()), _ => {} }
                    if n > 0 { brings.push(format!("{n} picture{} for Edit look", if n == 1 { "" } else { "s" })); }
                    let what = format!("Brings {}. Only checked pictures and videos, nothing that runs. Your apps, games and folders stay as they are.", brings.join(", "));
                    g.insert(0, ("Look before you use it", vec![row("", "", Ctl::Waiting(what, !j.get("author").str().is_empty()))]));
                }
                g
            }
            1 => vec![
                ("Colours", vec![row("Accent", if beta("artcolor") { "Buttons, sliders and whatever is lit. While a song plays, Follow the album cover (below) uses the cover's colour instead" } else { "Buttons, sliders and whatever is lit" }, Ctl::Colour("accent")), sub(row("Quick picks", "", Ctl::Swatches), false, ""), row("Background", "The plain colour at the very back. A wallpaper or the music rings cover it", Ctl::Colour("bg"))]),
                ("Options", vec![flip("Follow the album cover", "While music plays, the accent (and Solid's background, Neon's two colours) comes from the cover", "artcolor"), flip("High contrast", "Brighter text and edges, easier to read", "contrast")])],
            2 => {
                let mut b = vec![btn("Choose a picture\u{2026}", "wallpaper", false)];
                if !s.get("wallpaper").str().is_empty() { b.push(btn("Remove", "wpoff", false)); }
                // (nwall.rs) a video wins over the picture and the slideshow; the slideshow over the picture
                let nothing = "Needs a video or a slideshow. Choose one first.";
                // (the other monitors' own: these rows work on it too, whatever the main screen shows)
                let theirs = s.get("wallOther").str() == "own"; let (vid2, sl2) = (theirs && set_("wallVideo2"), theirs && set_("slideDir2")); let (moves2, wall2) = (vid2 || sl2, vid2 || sl2 || theirs && set_("wallpaper2"));
                let mut v = vec![btn("Choose a video\u{2026}", "video", false)]; if vid { v.push(btn("Remove", "vidoff", false)); }
                let mut f = vec![btn("Choose a folder\u{2026}", "slides", false)]; if sl { f.push(btn("Stop", "slideoff", false)); }
                let mut p2 = vec![btn("Choose a picture\u{2026}", "wall2", false)]; if set_("wallpaper2") { p2.push(btn("Remove", "wpoff2", false)); }
                let mut v2 = vec![btn("Choose a video\u{2026}", "video2", false)]; if !s.get("wallVideo2").str().is_empty() { v2.push(btn("Remove", "vidoff2", false)); }
                let mut f2 = vec![btn("Choose a folder\u{2026}", "slides2", false)]; if !s.get("slideDir2").str().is_empty() { f2.push(btn("Stop", "slideoff2", false)); }
                vec![("Wallpaper", vec![block(block(block(row("Picture", "One picture behind everything", Ctl::Btns(b)), rings, BY_RINGS), vid, BY_VIDEO), sl, BY_SLIDES),
                        block(row("Video or GIF", "Loops behind everything, without sound. Pauses while a window or game covers it", Ctl::Btns(v)), rings, BY_RINGS),
                        sub(block(row("Video size", "Smaller: less memory, a little softer", Ctl::Seg("wallSize", &WSIZE, cur("wallSize", "full"))), rings && !moves2, BY_RINGS), !vid && !sl && !moves2, nothing),
                        sub(block(row("Video speed", "How fast the video plays", Ctl::Seg("wallSpeed", &WSPEED, cur("wallSpeed", "1"))), rings && !moves2, BY_RINGS), !vid && !sl && !moves2, nothing),
                        block(block(row("Slideshow", "A folder of pictures, videos and GIFs, one after another", Ctl::Btns(f)), rings, BY_RINGS), vid, BY_VIDEO),
                        { let show2 = sl2 && !vid2; sub(block(block(row("Each one for", "How long the slideshow shows each one", Ctl::Seg("slideMins", &WSLIDE, cur("slideMins", "5"))), rings && !show2, BY_RINGS), vid && !show2, BY_VIDEO), !sl && !show2, "Needs a slideshow. Choose its folder above first.") },
                        row("Layers", "Pictures with see-through parts laid over it (up to 4). With Motion on, the nearer ones move more", Ctl::Btns(if s.get("wallLayers").arr().is_empty() { vec![btn("Add a layer\u{2026}", "layer", false)] } else if s.get("wallLayers").arr().len() >= 4 { vec![btn("Remove all", "layersoff", false)] } else { vec![btn("Add a layer\u{2026}", "layer", false), btn("Remove all", "layersoff", false)] })),
                        block(block(row("Fit", "Fill crops the edges. Fit shows it whole. Centre: its own size", Ctl::Seg("wallFit", &WFIT, cur("wallFit", "fill"))), rings && !wall2, BY_RINGS), !own_wall && !wall2, "Needs a picture, video or slideshow. Choose one above first."),
                        block(row("Darkness", "Darkens the picture, video or music rings so text on them stays easy to read. Right: darker", Ctl::Slide(4)), !walled && !wall2, NEEDS_WALL)]),
                    ("Music rings", { let off = !any_rings; let none = off || circle; vec![block(row("Rings", "Silk and Chrome ripple with the music behind everything, instead of the picture or video. Bars: a circle of sound bars round the album cover, on top of any background, and it stays when you pick another theme", Ctl::Seg("wallRings", &WRINGS, cur("wallRings", ""))), off && beta("visualizer"), "Blocked by the Visualizer, the sound bars (Customize > Music): only one of the two can move with the music. Switch the sound bars off first."),
                        sub(row("Shape", "Full bands fill the whole screen. Lines are thin rings on the dark", Ctl::Seg("wallRingShape", &WRSHAPE, cur("wallRingShape", "bands"))), none, NEEDS_RINGS),
                        sub(row("When nothing plays", "The rings come to rest, or keep moving slowly. Drifting keeps the graphics card a little busy", Ctl::Seg("wallRingIdle", &WRIDLE, cur("wallRingIdle", "settle"))), none, NEEDS_RINGS),
                        sub(flip("Hide the album cover", "Home and the Music page show no big cover, only the rings or bars at its place", "nocover"), off, NEEDS_RINGS),
                        sub(flip("Bars in the middle of the screen", "The circle of bars sits in the middle of every page, behind the text and apps, instead of at the album cover's place", "barsmid"), !circle, NEEDS_CIRCLE),
                        sub(flip("Spin the bars", "The circle turns slowly while music plays, once in 15 seconds, as the vinyl record does", "barsspin"), !circle, NEEDS_CIRCLE),
                        sub(block(flip("Vinyl record inside the bars", "On Home and the Music page: a turning record with the cover as its label fills the empty circle, instead of the square cover", "barsvinyl"), circle && beta("barsmid"), "Blocked by Bars in the middle of the screen: the record needs the circle at the album cover's place. Switch that off first."), !circle, NEEDS_CIRCLE),
                        sub(flip("Colour pulses on the beat", "The rings flash brighter on each drum hit", "ringglow"), none, NEEDS_RINGS)] }),
                    ("Effects", vec![block(row("Motion", "Drift: the background moves slowly by itself. Mouse: it shifts a little when you move the mouse", Ctl::Seg("wallMotion", &WMOTION, cur("wallMotion", ""))), !walled && !wall2, NEEDS_WALL),
                        row("Pulse to the music", if walled { "On every bass beat while a song plays. Glow: a soft light in the accent colour swells behind everything. Zoom: the picture, video or rings grow a tiny bit" } else { "On every bass beat while a song plays. Glow: a soft light in the accent colour swells behind everything. Zoom has nothing to move yet: it needs a picture, video or the music rings" }, Ctl::Seg("wallBeat", &WBEAT, cur("wallBeat", ""))),
                        row("Particles", "Dust, snow or soft lights drift over the background. Stars are small and stand still, on a dark sky if you have no picture", Ctl::Seg("wallDust", &WDUST, cur("wallDust", ""))),
                        block(row("Frames a second", "How often the video and these effects are drawn, at most. Fewer: less work for the PC", Ctl::Seg("wallFps", &WFPS, cur("wallFps", "30"))), !((vid || sl) && !rings || moves2 || set_("wallMotion") || set_("wallBeat") || set_("wallDust") && cur("wallDust", "") != "stars"), "Needs something that moves: a video, Motion, Pulse to the music or Particles. (The music rings keep their own speed.)"),
                        flip("Time of day", "Tints the background: darker at night, warmer in the evening", "walltime")].into_iter()
                        .chain(crate::nwall::battery().0.then(|| row("On battery", "Pause: the video and every effect stop while the PC runs on its battery", Ctl::Seg("wallBattery", &WBATT, cur("wallBattery", ""))))).collect()), // (only on a PC that has a battery)
                    ("Other monitors", { let (not, v2on, s2on) = (s.get("wallOther").str() != "own", set_("wallVideo2"), set_("slideDir2")); vec![row("Background on them", "Same: as the main screen. Plain: only the colours. Their own: what you choose below", Ctl::Seg("wallOther", &WOTHER, cur("wallOther", ""))),
                        sub(block(block(block(row("Their picture", "", Ctl::Btns(p2)), not, NEEDS_OWN), v2on, "Blocked by Their video: it plays instead of this. Remove it first."), s2on, "Blocked by Their slideshow: it shows instead of this. Stop it first."), false, ""),
                        sub(row("Their video", "A second video: about twice the work for the PC", Ctl::Btns(v2)), not, NEEDS_OWN),
                        sub(block(row("Their slideshow", "", Ctl::Btns(f2)), not, NEEDS_OWN), v2on, "Blocked by Their video: it plays instead of this. Remove it first.")] }),
                    // (nbar.rs paint_back; "Normal" and Solid have nothing to see through)
                    ("Taskbar", { let tint = !s.get("barTint").str().is_empty(); let look = s.get("barLook").str(); let see = !matches!(look, "" | "solid") || tint && look.is_empty() || !matches!(s.get("barSearch").str(), "" | "solid"); let mut own = vec![btn(if tint { "Change\u{2026}" } else { "Choose a colour\u{2026}" }, "barTint", false)]; if tint { own.push(btn("Back to normal", "tintoff", false)); } vec![row("Taskbar look", "How much of the background shows through duskscape.'s taskbar. Blurred and Frosted: a little more work for the PC", Ctl::Seg("barLook", &BLOOK, cur("barLook", ""))),
                        row("Its own colour", "duskscape.'s taskbar only, never Windows' own. A light colour is darkened until the icons show on it", Ctl::Btns(own)),
                        row("While search is open", "The taskbar's look while the search panel is open", Ctl::Seg("barSearch", &BSEARCH, cur("barSearch", ""))),
                        sub(row("See-through", "Right: more shows through", Ctl::Slide(3)), !see, "Needs Taskbar look set to Clear, Blurred or Frosted, or a colour of its own."),
                        sub(flip("Solid when a window is maximised", "The taskbar turns plain while a window fills the screen", "barmaxsolid"), !see && !rings, "Needs Taskbar look set to Clear, Blurred or Frosted, or a colour of its own.")].into_iter().map(|r| block(r, !extra("taskbar"), NEEDS_BAR)).collect() }),
                    ("Album background", { // (the album's glow: only where you chose no background. Other monitors with their own or none, and the Music page's full screen, may show it still)
                        let still = !s.get("wallOther").str().is_empty();
                        [row("Detail", "With no wallpaper, the album cover is spread behind everything. Left: only its colours. Right: its shapes too", Ctl::Slide(2)), row("Brightness", "How bright that is", Ctl::Slide(0))].into_iter()
                            .map(|r| block(block(block(r, solid, BY_SOLID), rings && !still, BY_RINGS), walled && !still && !beta("nowplaying"), "Blocked by your wallpaper (Customize > Background): it is shown instead of the album's colours. Remove it first.")).collect() })]
            }
            3 => {
                let dots = s.get("nav").str() == "dots"; // (nhome.rs: the names grow from the round dots only)
                let neon = gfx::neon_style(s); // (Neon colours: shown under Style only while Neon is on)
                vec![("Look", [row("Style", "", Ctl::Thumbs("style", &STYLES, cur("style", "mix")))].into_iter().chain(neon.then(|| sub(row("Neon colours", "With Follow the album cover on, each song picks the pair nearest its cover", Ctl::Seg("neonPair", &PAIRS, cur("neonPair", "capri"))), false, ""))).chain([row("Layout", "", Ctl::Thumbs("layout", &LAYOUTS, cur("layout", "split"))),
                    row("Shuffle favourites", "Star your favourites above: duskscape. shows one of them, on every screen, instead of your own pick", Ctl::Seg("shuffle", &SHUFFLE, cur("shuffle", "")))]).collect()),
                    ("Pages", vec![row("Page switcher", "The pages at the top of the screen, as their names or as small dots", Ctl::Seg("nav", &NAVS, cur("nav", ""))), sub(flip("Page names on the dots", "The page you are on shows its name by its dot", "dotnames"), !dots, "Needs Page switcher set to Dots."),
                        row("Line under the top strip", "The thin line across the top of every page", Ctl::Switch(!beta("noline"), Hit::Flip("beta", "noline")))]), // ("noline": off = the line shows)
                    ("Size", vec![row("Tile size", "How big the apps and games on Home are", Ctl::Thumbs("tileSize", &SIZES, cur("tileSize", "m"))), flip("Bigger text and tiles", "Home drawn a fifth larger", "big"),
                        row("Names only on hover", "Apps and games show just their icon until the mouse is over them", Ctl::Switch(!beta("tilenames"), Hit::Flip("beta", "tilenames"))),
                        sub(row("Name when hovered", "The name shows just under the app or game the mouse is on", Ctl::Switch(!beta("nohovername"), Hit::Flip("beta", "nohovername"))), beta("tilenames"), "Blocked by Names only on hover: it is off, so every name shows already.")]), // ("tilenames": off = names only on hover; "nohovername": not even then)
                    // (the one in use is lit: never chosen, that is Full, or Off where Windows' own "Animation effects" is off; it moves every window)
                    ("Motion", vec![row("Animations", "How things move when they change. Full: smooth. aniv2: wind-up, burst, hard stop, slow settle. Subtle: mostly fades. Off: nothing glides", Ctl::Seg("animations", &ANIMS, crate::anim::mode_name().to_string())),
                        block(flip("Fly in on Home", "The clock card drops in from above and the rest flies up from below when you come back to Home", "flyin"), no_anim, BY_NO_ANIM),
                        block(flip("Fly in on the other pages", "Music, Games, System, Customize and Tweaks: their parts fly in from the sides, one after another, when you go to them", "flyinpages"), no_anim, BY_NO_ANIM)])]
            }
            4 => vec![("Sound", vec![block(flip("Compact sound row", "Home's sound and microphone choices as two small icons", "compactsound"), hidden("sound"), "Needs Sound on Home. Show it first (Settings > Home > Sections shown, or Edit look in layout Empty).")]),
                ("Resting", vec![flip("Rest when idle", "After a minute without the mouse, Home calms down to the clock, the song and its cover; move the mouse and it comes back", "rest")])],
            5 => {
                let q = extra("queue"); const NEEDS_QUEUE: &str = "Needs the Spotify queue button above switched on.";
                let kb = if matches!(s.get("kbMode").str(), "colour" | "glow") { s.get("kbMode").str() } else { "off" }; const NEEDS_KEYS: &str = "Needs Wooting keyboard lights above set to Album colour or Album glow.";
                vec![("Spotify queue", vec![row("Spotify queue button", "What is up next, beside the Next button", Ctl::Switch(q, Hit::Flip("extras", "queue"))),
                        sub(row("Up next style", "Where the queue button sits", Ctl::Thumbs("queueStyle", &QUEUES, cur("queueStyle", "line"))), !q, NEEDS_QUEUE),
                        sub(block(flip("Up next shows the next song", "Its name and artist, in the line under the buttons", "nextsong"), !q, NEEDS_QUEUE), cur("queueStyle", "line") != "line", "Needs Up next style set to Line."),
                        sub(row("Album covers in the queue", "Looks each song up on Deezer (goes online)", Ctl::Switch(extra("qcovers"), Hit::Flip("extras", "qcovers"))), !q, NEEDS_QUEUE)]),
                    ("Album cover", vec![block(block(block(flip("Cover as a vinyl record", "On Home and the Music page: a black record with the cover as its label, turning while music plays", "vinyl"), circle && beta("barsvinyl") && !beta("barsmid"), "Blocked by Vinyl record inside the bars (Customize > Background > Music rings): the record is already there."), any_rings && beta("nocover"), "Blocked by Hide the album cover (Customize > Background > Music rings): there is no cover to turn into a record. Switch that off first."), beta("visualizer"), "Blocked by Visualizer (sound bars): both take the cover's place. Switch the sound bars off first."),
                        block(block(block(flip("Visualizer (sound bars)", "On Home and the Music page: bars in the album colour, instead of the cover, that move with what is playing", "visualizer"),
                            beta("vinyl"), "Blocked by Cover as a vinyl record: both take the cover's place. Switch the vinyl record off first."), any_rings, "Blocked by Music rings (Customize > Background): only one of the two can move with the music. Set Rings to Off first."), no_anim, BY_NO_ANIM),
                        sub(flip("Without the dark box", "The bars float on the background", "barsbare"), !beta("visualizer"), "Needs Visualizer (sound bars) switched on.")]),
                    ("Music page", vec![block(block(block(flip("Full now-playing screen", "The Music page is filled with the playing cover's colours, up to its edges", "nowplaying"), rings, BY_RINGS), set_("wallDust") && cur("wallDust", "") == "stars" && !own_wall, "Blocked by Particles set to Stars (Customize > Background): with no picture, the starry sky stays on the Music page too."), solid, BY_SOLID)]),
                    // a Wooting keyboard's lights (wooting.rs). "kbgames" in the look switches = the lights stay duskscape.'s in games too
                    ("Keyboard", vec![row("Wooting keyboard lights", crate::wooting::status(), Ctl::Seg("kbMode", &KEYS, kb.to_string())),
                        sub(row("Brightness", "How bright the keyboard's lights are", Ctl::Slide(1)), kb == "off", NEEDS_KEYS),
                        sub(row("Leave the keyboard alone in games", "Its own lights come back while a game fills the screen", Ctl::Switch(!beta("kbgames"), Hit::Flip("beta", "kbgames"))), kb == "off", NEEDS_KEYS)])]
            }
            6 => {
                let home = cur("homeGames", if s.get("gamesView").str() == "icons" { "icons" } else { "covers" }); // (unset: follows the Games page)
                let (cards, no_games) = (home == "covers", hidden("games")); const NEEDS_GAMES: &str = "Needs Games on Home. Show them first (Settings > Home > Sections shown, or Edit look in layout Empty).";
                vec![("Game pictures", vec![block(row("On Home", "Steam games, as tall covers or small icons", Ctl::Thumbs("homeGames", &VIEWS, home)), no_games, NEEDS_GAMES), sub(block(flip("Matching cards for games without cover art", "They get a card in the covers' shape instead of a small icon", "gamecards"), no_games, NEEDS_GAMES), !cards, "Needs On Home set to Covers."),
                    row("On the Games page", "Every game, as tall covers or small icons", Ctl::Thumbs("gamesView", &VIEWS, cur("gamesView", "covers")))]),
                    ("Playtime", vec![row("Show playtime on games", "duskscape. also keeps its own count for non-Steam games", Ctl::Switch(!beta("noplaytime"), Hit::Flip("beta", "noplaytime")))])]
            }
            _ => {
                let sure = self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn("resetlook", 0));
                vec![("Edit look", vec![row("Change any part of the screen", "Click it, then drag it, resize it or change its colours and font", Ctl::Btns(vec![btn("Start editing", "edit", true)])),
                    row("Reset Edit look", "Undoes every change made in Edit look. Your other settings stay as they are", Ctl::Btns(vec![btn(if sure { "Sure? Click again" } else { "Reset" }, "resetlook", false)]))])]
            }
        }
    }

    // A section that is too tall for the page area as one column is laid in two, across the room at the right; still too
    // tall after that, the page scrolls.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn custom_page(&mut self, rt: &ID2D1RenderTarget, x0: f32, y0: f32, cw: f32, view: D2D_RECT_F, acc: D2D1_COLOR_F, s: &J, pill: (D2D1_COLOR_F, D2D1_COLOR_F), edge: D2D1_COLOR_F, _out: &mut Vec<Action>) -> f32 {
        let f = self.fonts.as_ref().unwrap() as *const Fonts; let f = unsafe { &*f };
        let sect = SECT.get().min(SECTS.len() - 1);
        let base = { let mut b = gfx::Matrix3x2::default(); unsafe { rt.GetTransform(&mut b); } b }; let fly = self.fly; let go = |dx: f32, dy: f32| unsafe { rt.SetTransform(&(gfx::Matrix3x2::translation(dx, dy) * base)) }; // (flyinpages: `go` shifts what is drawn next, off the transform the page came in with; clicks stay where parts land)
        let q = self.find.value.trim().to_string(); let finding = !q.is_empty();
        crate::anim::within(("custom", sect, &q)); // (a switch at the same spot in another section is another switch)
        // a card's heading: small capitals
        let (cf, ch, csp) = (&f.cap, lu(16.8), 1.68);
        let pt = 17.0;
        let ind = |r: &Row| if r.sub { 22.0 } else { 0.0 };
        let groups: Vec<(String, Vec<Row>)> = if !finding { self.rows(sect, s).into_iter().map(|(t, r)| (t.to_string(), r)).collect() } else { // (searching: what matches in every section, then the Settings panel's)
            let mut g: Vec<(String, Vec<Row>)> = self.found(s, &q).into_iter().map(|(n, t, r)| (if t == SECTS[n] { t.to_string() } else { format!("{} \u{203a} {t}", SECTS[n]) }, r)).collect();
            let more: Vec<Row> = crate::nsettings::Settings::finds(&q).into_iter().enumerate().map(|(n, (name, help))| row(name, help, Ctl::Btns(vec![("Open".into(), Hit::Btn("panel", n), false)]))).collect();
            if !more.is_empty() { g.push(("In the Settings panel".into(), more)); }
            g
        };
        let measure = |colw: f32| -> Vec<Vec<Lay>> { groups.iter().map(|(_, rows)| rows.iter().map(|r| lay(r, colw - 40.0 - ind(r), f)).collect()).collect() };
        let heights = |lays: &Vec<Vec<Lay>>| -> Vec<f32> { lays.iter().map(|l| pt + ch + 6.0 + l.iter().map(|l| l.h).sum::<f32>() + 8.0).collect() };
        let room = view.bottom - view.top - 34.0 - 46.0; // (the page's own padding, and the title)
        // the columns in `av` wide room: one (720 at most), or two across it where one is too tall; and whether that all fits the page area
        let plan = |av: f32| -> (usize, f32, Vec<Vec<Lay>>, bool) {
            let (one, tall) = (av.min(720.0), |l: &Vec<Vec<Lay>>, c: usize| { let hs = heights(l); balance(&hs, 16.0, c).iter().zip(&hs).map(|(p, h)| p.1 + h).fold(0.0, f32::max) });
            let l1 = measure(one);
            if tall(&l1, 1) <= room { return (1, one, l1, true); }
            let wide = ((av - 16.0) / 2.0).min(560.0);
            if groups.len() > 1 && wide >= 330.0 { let l2 = measure(wide); let ok = tall(&l2, 2) <= room; return (2, wide, l2, ok); }
            (1, one, l1, false)
        };
        // the preview goes at the right of the settings when the window is wide enough and everything still fits beside it
        let avail = cw - SIDE - 32.0;
        let mut p = plan(avail - 24.0 - PW);
        let show = avail - 24.0 - PW >= 560.0 && p.3 && (p.0 == 1 || p.1 >= 480.0); // (two columns beside it only if they stay roomy)
        if !show { p = plan(avail); }
        let show = show && !finding;
        if finding { // one column, and the list stays where it was: the box must not move while it is typed in
            let left = self.find_x.map_or(((avail - 720.0) / 2.0).max(0.0), |x| x.clamp(0.0, (avail - 330.0).max(0.0)));
            let one = (avail - left).min(720.0); let l = measure(one); let fits = groups.is_empty() || heights(&l).iter().map(|h| h + 16.0).sum::<f32>() - 16.0 <= room;
            p = (1, one, l, fits); self.find_x = Some(left);
        }
        let (cols, colw, lays, fits) = p;
        let used = if cols == 2 { colw * 2.0 + 16.0 } else { colw };
        // the list, the settings and the preview together, centred
        let bx = x0 + if finding { self.find_x.unwrap_or(0.0) } else { (avail - if show { used + 24.0 + PW } else { used }) / 2.0 }; if !finding { self.find_x = Some(bx - x0); } // (two columns are wider than one: centred as 720, they ran off the right edge of a small screen)
        go(-crate::nhome::fly_page(fly, 0, bx + SIDE + 60.0), 0.0); // (flyinpages: the list from the left, the heading and first column from the right, then the second column and the preview)
        // the search box, over the list: finds a setting in every section and in the Settings panel
        let fr = rect(bx, view.top + 10.0, SIDE, 36.0);
        let caret = self.find_on.then(|| self.find.blink());
        self.find.draw(rt, fr, &f.row, acc, caret);
        self.spots.push((vis(fr, view), Hit::Find));
        // shortcut: the list is not scrolled either, so a page area under 380 high cuts its last names
        for (n, name) in SECTS.iter().enumerate() {
            let r = rect(bx, view.top + 58.0 + n as f32 * 40.0, SIDE, 36.0);
            let (on, hov) = (n == sect && !finding, self.hover_at(&r, view));
            if on || hov { gfx::fill(rt, r, 10.0, hex(if on { "#ffffff17" } else { "#ffffff0d" }, 1.0)); }
            if on { gfx::fill(rt, rect(r.left, r.top + 10.0, 3.0, 16.0), 1.5, acc); }
            if let Some(l) = gfx::line(if on { &f.b } else { &f.row }, name, SIDE - 28.0, lu(19.6), 0.0) { gfx::text(rt, &l, r.left + 14.0, r.top + (36.0 - lu(19.6)) / 2.0, if on || hov { gfx::c_text() } else { gfx::c_dim() }); }
            self.spots.push((vis(r, view), Hit::Btn("sect", n)));
        }
        let x = bx + SIDE + 32.0;
        let mut y = y0;
        go(crate::nhome::fly_page(fly, 1, view.right - x + 60.0), 0.0);
        let far2 = view.right - if cols == 2 { x + colw + 16.0 } else { x + used + 24.0 } + 60.0;
        if let Some(l) = crate::neditor::made("Segoe UI Variable Display", 600, 24.0).and_then(|ft| gfx::line(&ft, if !finding { SECTS[sect] } else if groups.is_empty() { "No setting matches that" } else { "Found" }, avail.min(720.0), 32.0, 0.0)) { gfx::text(rt, &l, x, y, gfx::c_text()); }
        y += 32.0 + 14.0;
        let hs = heights(&lays);
        let (iw, mut bottom) = (colw - 40.0, y);
        let mut tip = None; // (the blocked row under the mouse, and why)
        for (((title, rows), lays), (&h, (col, top))) in groups.iter().zip(&lays).zip(hs.iter().zip(balance(&hs, 16.0, cols))) {
            go(crate::nhome::fly_page(fly, 1 + col, if col == 0 { view.right - x + 60.0 } else { far2 }), 0.0);
            let (x, y) = (x + col as f32 * (colw + 16.0), y + top);
            let ix = x + 20.0;
            bottom = bottom.max(y + h);
            Self::card(rt, rect(x, y, colw, h), edge);
            if let Some(l) = gfx::line(cf, &title.to_uppercase(), iw, ch, csp) { gfx::text(rt, &l, ix, y + pt, gfx::c_dim()); }
            let mut ry = y + pt + ch + 6.0;
            for (n, (r, l)) in rows.iter().zip(lays).enumerate() {
                let a = rect(ix + ind(r), ry, iw - ind(r), l.h);
                if n > 0 { gfx::fill(rt, rect(a.left, ry, a.right - a.left, 1.0), 0.0, hex("#ffffff0d", 1.0)); }
                // (something is in its way: dimmed, its controls take no mouse, and the whole row says why. A switch left on can still be switched off)
                if !r.why.is_empty() {
                    if self.hover_at(&a, view) { tip = Some((a, r.why)); }
                    let (n, m) = (self.spots.len(), self.mouse.take());
                    gfx::layer(rt, view, 0.45, || self.row(rt, r, l, a, s, acc, pill, view, f));
                    self.mouse = m; self.spots.truncate(n);
                    self.spots.push((vis(a, view), match &r.ctl { Ctl::Switch(true, h) => h.clone(), _ => Hit::Why(r.why) }));
                } else { self.row(rt, r, l, a, s, acc, pill, view, f); }
                ry += l.h;
            }
        }
        if show { // the preview card: a drawing from the settings now, no clicks
            go(crate::nhome::fly_page(fly, 2, far2), 0.0);
            let (px, ph) = (x + used + 24.0, pt + ch + 10.0 + 180.0 + 16.0);
            let pr = rect(px, y, PW, ph);
            Self::card(rt, pr, edge);
            if let Some(l) = gfx::line(cf, "PREVIEW", PW - 32.0, ch, csp) { gfx::text(rt, &l, px + 16.0, y + pt, gfx::c_dim()); }
            let bg = if s.get("bg").str().is_empty() { hex("#0b0b0d", 1.0) } else { hex(s.get("bg").str(), 1.0) };
            let lo = if s.get("layout").str().is_empty() { "split" } else { s.get("layout").str() };
            if let Some(ft) = crate::neditor::made("Segoe UI Variable Display", 600, 24.0) { mini_home(rt, rect(px + 16.0, y + pt + ch + 10.0, 288.0, 180.0), lo, acc, bg, &ft); }
            bottom = bottom.max(y + ph);
        }
        if let Some((a, why)) = tip { go(0.0, 0.0); crate::ncontrols::tip(rt, a, view, why, &f.p); }
        if fits { (bottom - y0).min(view.bottom - view.top - 34.0) } else { bottom - y0 } // (capped to the page area when it fits: nothing to scroll; uncapped when not, so the scroll reaches the last rows)
    }

    // one row in `a`: its name and one line about it, and its control (at the right, or under the name where it does not fit)
    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, rt: &ID2D1RenderTarget, r: &Row, l: &Lay, a: D2D_RECT_F, s: &J, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), view: D2D_RECT_F, f: &Fonts) {
        let (x, y, w) = (a.left, a.top, a.right - a.left);
        let ty = if l.inline { y + (l.h - l.text_h) / 2.0 } else { y + PAD };
        if !r.name.is_empty() {
            if let Some(n) = gfx::line(&f.row, r.name, l.tw, lu(19.6), 0.0) { gfx::text(rt, &n, x, ty, gfx::c_text()); }
            if !r.help.is_empty() { if let Some((h, _)) = gfx::lines(&f.small, r.help, l.tw, lu(16.8), 0.0, 4) { gfx::text(rt, &h, x, ty + lu(19.6) + 2.0, gfx::c_dim()); } }
        }
        let (cx, cy) = if l.inline { (x + w - l.cw, y + (l.h - l.ch) / 2.0) } else { (x, y + PAD + if r.name.is_empty() { 0.0 } else { l.text_h + 10.0 }) };
        let words = |ft: &Font, t: &str, b: D2D_RECT_F| { if let Some(n) = gfx::line(ft, t, b.right - b.left, lu(19.6), 0.0) { gfx::text(rt, &n, b.left + (b.right - b.left - n.width) / 2.0, b.top + (b.bottom - b.top - lu(19.6)) / 2.0, gfx::c_text()); } };
        match &r.ctl {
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
                    // (the picture is drawn small, on its own grid, and scaled up)
                    let mut old = gfx::Matrix3x2::default();
                    unsafe { rt.GetTransform(&mut old); rt.SetTransform(&(gfx::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: t.left, M32: t.top } * old)); }
                    thumb(rt, key, v, rect(0.0, 0.0, BW, BH), acc);
                    unsafe { rt.SetTransform(&old); }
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
            Ctl::Seg(key, list, cur) => {
                let o = rect(cx, cy, l.cw, 34.0);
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
                let (n, b) = (*n, s.get(["coverBright", "kbBright", "coverDetail", "barSee", "wallDim"][*n]).num());
                if n == 4 { if !self.bright[4].dragging() { self.bright[4].value = (b / 80.0).clamp(0.0, 1.0) as f32; } } // (the wallpaper's darkness, 0..80 percent)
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
                for (label, hit, main) in list.iter() {
                    let b = rect(bx, cy, gfx::width(&f.b, label, 0.0) + 32.0, 36.0);
                    let hov = self.hover_at(&b, view);
                    if *main { gfx::fill(rt, b, 10.0, acc); } else { gfx::fill(rt, b, 10.0, if hov { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, b, 10.0, if hov { acc } else { pill.1 }); }
                    words(&f.b, label, b);
                    self.spots.push((vis(b, view), hit.clone()));
                    bx = b.right + 8.0;
                }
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
                for (label, hit, main) in [("Use it", Hit::Btn("tuse", 0), true), ("Cancel", Hit::Btn("tcancel", 0), false)] {
                    let b = rect(bx, cy + btop, gfx::width(&f.b, label, 0.0) + 32.0, 36.0);
                    let hov = self.hover_at(&b, view);
                    if main { gfx::fill(rt, b, 10.0, acc); } else { gfx::fill(rt, b, 10.0, if hov { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, b, 10.0, if hov { acc } else { pill.1 }); }
                    words(&f.b, label, b);
                    self.spots.push((vis(b, view), hit));
                    bx = b.right + 8.0;
                }
            }
            Ctl::Ready => { // each whole look's own screenshot, its name under it
                let (cols, tw) = ready_cols(w); let ph = tw * 0.5625;
                for (n, t) in READY.iter().enumerate() {
                    let p = rect(cx + (n % cols) as f32 * (tw + 12.0), cy + (n / cols) as f32 * (ph + 34.0), tw, ph);
                    let all = rect(p.left, p.top, tw, ph + 22.0); let over = self.hover_at(&all, view);
                    match self.ready.get_mut(n).and_then(|r| r.as_mut()) {
                        Some((px, bmp)) => { if bmp.is_none() { *bmp = gfx::bitmap(rt, px, px.w as f32 / tw); } if let Some(b) = bmp { gfx::draw_rounded(rt, b, p, 10.0); } }
                        None => gfx::fill(rt, p, 10.0, pill.0),
                    }
                    gfx::border(rt, p, 10.0, if over { rgba(255, 255, 255, 0.6) } else { hex("#ffffff24", 1.0) });
                    if let Some(l) = gfx::line(&f.small, t.1, tw, lu(16.8), 0.0) { gfx::text(rt, &l, p.left + 2.0, p.bottom + 4.0, if over { gfx::c_text() } else { gfx::c_dim() }); }
                    self.spots.push((vis(all, view), Hit::Btn("ready", n)));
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

// The preview: a simplified Home in `r` (288 x 180), drawn from the settings now: the background, the accent and
// the Layout's arrangement (as `thumb` pictures them, larger). A drawing only: nothing in it is clickable.
fn mini_home(rt: &ID2D1RenderTarget, r: D2D_RECT_F, layout: &str, acc: D2D1_COLOR_F, bg: D2D1_COLOR_F, ft: &Font) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let b = |x: f32, y: f32, w: f32, h: f32| rect(r.left + x, r.top + y, w, h);
    let (ink, mid) = (mix(gfx::c_text(), 0.85), mix(gfx::c_text(), 0.38));
    gfx::fill(rt, r, 10.0, bg);
    let glow = |x: f32, y: f32, rad: f32, a: f32| gfx::radial(rt, r, r.left + x, r.top + y, rad, rad, mix(acc, a), 1.0);
    glow(w / 2.0, h / 2.0, 150.0, 0.4);
    let tile = |q: D2D_RECT_F, n: usize| {
        let (cx, cy, s) = ((q.left + q.right) / 2.0, (q.top + q.bottom) / 2.0, (q.right - q.left).min(q.bottom - q.top));
        let c = if n == 0 { mix(acc, 0.85) } else { mid };
        gfx::circle(rt, cx, cy, s * 0.3, c);
    };
    let dots = |y: f32| for n in 0..5 { gfx::circle(rt, r.left + w / 2.0 + (n as f32 - 2.0) * 11.0, r.top + y, 2.5, if n == 2 { acc } else { mid }); };
    let time = |q: D2D_RECT_F, left: bool| { // the clock's words in `q`, and a small line under them
        if let Some(l) = gfx::line(ft, "10:42", 140.0, 32.0, 0.0) {
            let x = if left { q.left } else { q.left + (q.right - q.left - l.width) / 2.0 };
            gfx::text(rt, &l, x, q.top + (q.bottom - q.top - 32.0 - 8.0) / 2.0, ink);
            gfx::fill(rt, rect(if left { q.left } else { q.left + (q.right - q.left - 44.0) / 2.0 }, q.top + (q.bottom - q.top - 32.0 - 8.0) / 2.0 + 36.0, 44.0, 3.0), 1.5, mid);
        }
    };
    match layout {
        "blank" => { gfx::fill(rt, b(w / 2.0 - 2.0, 66.0, 4.0, 44.0), 2.0, mid); gfx::fill(rt, b(w / 2.0 - 22.0, 86.0, 44.0, 4.0), 2.0, mid); }
        "minimal" => {
            dots(14.0); time(b(0.0, 36.0, w, 56.0), false);
            for n in 0..5 { let (cx, cy) = (r.left + w / 2.0 + (n as f32 - 2.0) * 40.0, r.top + 124.0); gfx::circle(rt, cx, cy, 12.0, if n == 0 { mix(acc, 0.85) } else { mid }); }
        }
        "split" => {
            let c = b(18.0, 20.0, 98.0, 98.0); gfx::linear_at(rt, c, 8.0, mix(acc, 0.9), mix(acc, 0.3), 135.0, -1.0);
            time(b(132.0, 26.0, 140.0, 56.0), true);
            for n in 0..3 { gfx::circle(rt, r.left + 138.0 + n as f32 * 18.0, r.top + 98.0, if n == 1 { 6.0 } else { 4.5 }, ink); }
            gfx::fill(rt, b(132.0, 112.0, 138.0, 3.0), 1.5, mid); gfx::fill(rt, b(132.0, 112.0, 52.0, 3.0), 1.5, acc);
            for n in 0..5 { tile(b(20.0 + n as f32 * 52.0, 134.0, 40.0, 34.0), n); }
        }
        "stage" => {
            let c = b(w / 2.0 - 52.0, 16.0, 104.0, 104.0); gfx::linear_at(rt, c, 8.0, mix(acc, 0.9), mix(acc, 0.3), 135.0, -1.0);
            time(b(4.0, 40.0, 84.0, 56.0), false);
            gfx::fill(rt, b(w - 78.0, 50.0, 64.0, 8.0), 2.0, ink); gfx::fill(rt, b(w - 66.0, 63.0, 40.0, 3.0), 1.5, mid);
            for n in 0..3 { gfx::circle(rt, r.left + w - 62.0 + n as f32 * 16.0, r.top + 81.0, if n == 1 { 6.0 } else { 4.5 }, ink); }
            for n in 0..5 { gfx::circle(rt, r.left + w / 2.0 + (n as f32 - 2.0) * 34.0, r.top + 148.0, 11.0, if n == 0 { mix(acc, 0.85) } else { mid }); }
        }
        "headline" => {
            if let Some(l) = gfx::line(ft, "10:42", 140.0, 32.0, 0.0) { gfx::text(rt, &l, r.left + 18.0, r.top + 8.0, ink); }
            let c = b(18.0, 48.0, 66.0, 66.0); gfx::linear_at(rt, c, 7.0, mix(acc, 0.9), mix(acc, 0.3), 135.0, -1.0);
            gfx::fill(rt, b(96.0, 72.0, 158.0, 24.0), 4.0, ink); gfx::fill(rt, b(96.0, 105.0, 54.0, 5.0), 2.0, mid);
            gfx::fill(rt, b(18.0, 124.0, w - 36.0, 3.0), 1.5, mid); gfx::fill(rt, b(18.0, 124.0, 90.0, 3.0), 1.5, acc);
            for n in 0..5 { gfx::circle(rt, r.left + 29.0 + n as f32 * 28.0, r.top + 152.0, 9.0, if n == 0 { mix(acc, 0.85) } else { mid }); }
        }
        _ => {}
    }
    gfx::border(rt, r, 10.0, mix(gfx::c_text(), 0.12));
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
        let f = |q: &str| Pages::finds(&s, q);
        assert!(f("pulse").contains(&"Pulse to the music") && f("beat music").contains(&"Pulse to the music") && f("VISUALIZER").contains(&"Visualizer (sound bars)"));
        assert_eq!(f("color high"), f("colour high")); assert_eq!(f("color"), f("colour")); assert!(f("colou high").contains(&"High contrast")); assert!(f("color high").contains(&"High contrast"));
        assert!(f("zzqq").is_empty() && f("visualiser").contains(&"Visualizer (sound bars)") && f("sound bars").contains(&"Visualizer (sound bars)"));
        for (name, _) in ALSO { assert!((0..SECTS.len()).any(|n| Pages::new().rows(n, &s).iter().any(|g| g.1.iter().any(|r| r.name == name))), "{name} is no setting"); }
    }
    #[test]
    fn what_cannot_work_together_is_blocked() {
        let why = |s: &str, name: &str| { let s = J::parse(s); (0..SECTS.len()).flat_map(|n| Pages::new().rows(n, &s)).flat_map(|g| g.1).find(|r| r.name == name).unwrap().why };
        assert!(why(r#"{"beta":["visualizer"]}"#, "Cover as a vinyl record").contains("Visualizer (sound bars)"));
        assert!(why(r#"{"beta":["vinyl"]}"#, "Visualizer (sound bars)").contains("Cover as a vinyl record"));
        assert!(why(r#"{"wallRings":"silk"}"#, "Visualizer (sound bars)").contains("Music rings") && why(r#"{"beta":["visualizer"]}"#, "Rings").contains("Visualizer"));
        assert!(why(r#"{"wallRings":"bars"}"#, "Picture").is_empty() && why(r#"{"wallRings":"bars"}"#, "Visualizer (sound bars)").contains("Music rings"));
        assert!(why(r#"{"wallRings":"bars"}"#, "Shape").contains("Needs") && why(r#"{"wallRings":"bars"}"#, "Hide the album cover").is_empty());
        assert!(why(r#"{"wallRings":"silk"}"#, "Spin the bars").contains("Bars first") && why(r#"{"wallRings":"bars"}"#, "Vinyl record inside the bars").is_empty() && why(r#"{"wallRings":"bars","beta":["barsmid"]}"#, "Vinyl record inside the bars").contains("middle"));
        assert_eq!(why("{}", "Cover as a vinyl record"), ""); assert!(why(r#"{"wallRings":"silk","beta":["nocover"]}"#, "Cover as a vinyl record").contains("Hide the album cover") && why(r#"{"beta":["nocover"]}"#, "Cover as a vinyl record").is_empty() && why("{}", "Hide the album cover").contains("Needs")); assert_eq!(why(r#"{"wallRings":"silk"}"#, "Cover as a vinyl record"), "");
        assert!(why(r#"{"wallRings":"silk","wallVideo":"a.mp4"}"#, "Picture").contains("Music rings") && why(r#"{"wallVideo":"a.mp4"}"#, "Picture").contains("Video") && why("{}", "Picture").is_empty());
        assert!(why("{}", "Motion").contains("Needs") && why(r#"{"wallRings":"silk"}"#, "Motion").is_empty() && why("{}", "Pulse to the music").is_empty());
        // the other monitors' own background opens the rows that work on it, whatever the main screen shows
        for main in ["", r#","wallRings":"silk""#] {
            let open = |own: &str| ["Video size", "Video speed", "Frames a second", "Each one for", "Fit", "Darkness", "Motion"].map(|r| why(&format!(r#"{{"wallOther":"own"{own}{main}}}"#), r).is_empty());
            assert_eq!(open(r#","wallVideo2":"a.mp4""#), [true, true, true, false, true, true, true]); assert_eq!(open(r#","slideDir2":"a""#), [true; 7]);
            assert_eq!(open(r#","wallpaper2":"image/png""#), [false, false, false, false, true, true, true]);
        }
        assert!(why(r#"{"wallOther":"","wallVideo2":"a.mp4"}"#, "Video size").contains("Needs")); // (chosen once, not used now)
    }
    #[test]
    fn every_section_opens_by_name() {
        for (n, name) in ["themes", "colours", "background", "layout", "home", "music", "games", "edit"].iter().enumerate() { assert_eq!(SECT_IDS.iter().position(|x| x.starts_with(name)), Some(n)); }
    }
}
