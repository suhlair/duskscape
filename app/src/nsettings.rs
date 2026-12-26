// ---- perch2's Settings, drawn natively (the Settings tab of the pull-out panel: was pages\main\html\drawer.html,
// js\settings.js and render.js, css\panels.css and settings.css) ----
// Inside the search panel (nsearch.rs), under its Apps / Settings switch: a search box, the Home / Features / Tools /
// System tabs and their sections. Changes are saved through the hub as the page saved them (POST /settings with only
// what changed; it answers with the settings, which the native Home takes as its own). The setup, Customize and the file
// scans are the native Home's (Action::Home); the weather place is a native text box here.
use crate::gfx::{self, hex, rect, rgba, Font};
use crate::json::J;
use crate::ncontrols::{Did, DropDown, Mouse, TextField};
use crate::nsearch::Action;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

const FOLDER: &str = "M3 6a2 2 0 0 1 2-2h4.6l2 2H19a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z";   // (core.js ICON.folder)
const TABS: [(&str, &str); 5] = [("home", "Home"), ("features", "Features"), ("taskbar", "Taskbar"), ("tools", "Tools"), ("system", "System")];
// Settings > Taskbar's own switches, kept together in the "barOff" setting (what is in it is off; BAR_OFF in hub\settings.js):
// id, name, one line about it. The last two are habits, the rest parts of the bar; "centre" is the Icons choice.
const BAR_OFF: [(&str, &str, &str); 9] = [
    ("music", "Music controls", "The song and its buttons, while duskscape.'s screen is not showing them itself"),
    ("clock", "Clock", "The time at the right; a click opens the calendar and notifications"),
    ("date", "Date under the clock", "Only on a tall taskbar; a short one has no room for it"),
    ("dot", "Notification dot", "A small dot by the clock while notifications wait"),
    ("tray", "\"^\" button", "Sound and the background programs"),
    ("wifi", "Offline icon", "A crossed-out Wi-Fi icon while there is no network"),
    ("rundots", "Running-app lines", "The short line under the icon of an app that is open"),
    ("previews", "Hover previews", "Resting the mouse on an open app's icon shows its windows"),
    ("midclose", "Middle click closes", "A middle click on an app's icon closes its window")];
// Settings > Extras: id, name, one line about it, the heading it sits under
// (looks, the Spotify queue button and its covers included, are on the Customize page: npages.rs; the heading "bar" = the
// taskbar's own, shown on the Taskbar tab instead of under Features)
const EXTRAS: [(&str, &str, &str, &str); 16] = [
    ("stats", "PC stats in the corner", "Processor, memory and graphics use at the top right", "On screen"),
    ("nobrand", "Hide the duskscape. name", "Takes the name off the left of the taskbar", "bar"),
    ("taskbar", "duskscape. taskbar", "Hides the Windows taskbar and shows duskscape.'s own", "bar"),
    ("winkey", "Windows key opens search", "A tap opens duskscape. search; Windows key shortcuts still work", "Keys and games"),
    ("barhide", "Slide the taskbar away", "It slides away everywhere and comes back when the mouse touches the bottom of the screen", "bar"),
    ("barmatch", "Taskbar matches the window above", "Takes on the colour of a window that reaches down to it, like YouTube's dark background", "bar"),
    ("clearbar", "See-through taskbar", "On the Music page, the cover's blurred colours carry on behind the taskbar (only with Full now-playing screen on)", "bar"),
    ("gamemode", "Game mode", "While a game fills the screen, duskscape. sleeps and closes the apps you pick below; all back when you stop", "Keys and games"),
    ("numkeys", "Number keys switch page", "Press 1, 2, 3\u{2026} on the main screen", "Keys and games"),
    ("mic", "Microphone switch", "Pick and mute your microphone on Home", "Music and sound"),
    ("tweaks", "PC tweaks page", "Speed-ups, clutter removal and advice for your parts", "Tools"),
    ("screenshot", "Screenshot", "A Screenshot button on Home and a Screenshot tab in search", "Tools"),
    ("cliptools", "Clipboard in search", "A Clipboard tab in search: the last 25 texts you copied, kept in memory only", "Tools"),
    ("notes", "Quick notes", "A small notepad on the System page", "Tools"),
    ("kill", "Close frozen apps", "A list on the System page to end a stuck app", "Tools"),
    ("temp", "Clear temp files", "Shows old temporary files on the System page and clears them", "Tools")];
const GROUPS: [&str; 3] = ["apps", "games", "folders"];

#[derive(Clone, PartialEq)]
enum Hit { Query, Tab(usize), Pick(&'static str, String), Show(usize, usize), Up(usize, usize), Down(usize, usize), Remove(usize, usize), Switch(&'static str, String), Button(&'static str, usize), City, Why(&'static str) } // Why: a switch that is blocked, and by what
enum Block {
    P(&'static str),
    Picks(&'static str, Vec<(String, String, bool)>),        // a row of choices (value, label, lit), wrapping
    Tiles(usize),                                             // a group's tiles: show / hide, up, down, remove
    Wide(&'static str, String),                               // a full-width button
    Rows(&'static str, Vec<(&'static str, String, String, String, bool)>),   // switch rows: heading, id, name, line, on
    Tools, Scan(usize), City(String),
    Profile(usize, String, J),                                // a game's profile: its place in the list, its program, its picks
}
// a new game profile's picks: nothing special until changed
const PROFILE_NEW: &str = r#"{"bar":"duskscape","winkey":"default","close":[],"closeGlobal":true}"#;
struct Sec { tab: &'static str, title: &'static str, keys: &'static str, blocks: Vec<Block> }
struct Fonts { body: Font, body_b: Font, h2: Font, h3: Font, p: Font, b: Font, small: Font, tile: Font, ts: Font, ts_b: Font }
use crate::gfx::lu;

pub struct Settings {
    pub tab: usize, pub q: TextField, pub q_on: bool, pub scroll: f32, scroll_max: f32,
    prefs: J, prefs_key: String, running: Vec<String>,
    pins: Vec<String>, pins_key: String,   // the taskbar's pinned apps in their order (the hub's /taskpins), and the settings they were read for
    profs: J, menu: Vec<(String, String)>,   // the game profiles when a menu of theirs was opened, and that menu's lines (a name, and for "Add a game" its program)
    fonts: Option<Fonts>, icons: gfx::IconCache,
    spots: Vec<(D2D_RECT_F, Hit)>, pub mouse: Option<(f32, f32)>, down: Option<Hit>,
    roots: [DropDown; 2],              // the folder each scan looks in (the hub's /scan/roots; duplicates also "Whole PC")
    city: TextField, city_on: bool, city_was: String, later: Vec<Action>, restore_sure: Option<((), Instant)>, reset_sure: Option<((), Instant)>, pins_sure: Option<((), Instant)>, last_hv: Option<Hit>, // the weather's place being typed; its save, made on a press elsewhere (sent with the next frame)
}
impl Settings {
    pub fn new() -> Settings {
        let mut city = TextField::new("Your town or city"); city.max = 60;
        Settings { tab: 0, q: TextField::new("Search settings"), q_on: false, scroll: 0.0, scroll_max: 0.0, prefs: J::Null, prefs_key: String::new(), running: vec![], pins: vec![], pins_key: String::new(), profs: J::Null, menu: vec![],
            fonts: None, icons: gfx::IconCache::default(), spots: vec![], mouse: None, down: None,
            roots: [DropDown::new(vec![("0".into(), "Downloads".into())], "0"), DropDown::new(vec![("pc".into(), "Whole PC".into())], "pc")],
            city, city_on: false, city_was: String::new(), later: vec![], restore_sure: None, reset_sure: None, pins_sure: None, last_hv: None }
    }
    // the place typed is saved (trimmed) when the box is left or Enter pressed, if it changed
    fn city_done(&mut self) -> Vec<Action> {
        if !std::mem::take(&mut self.city_on) { return vec![]; }
        let v = self.city.value.trim().to_string();
        self.city.set(&v);
        if v == self.city_was { return vec![Action::Redraw]; }
        vec![Action::Send("settings".into(), "/settings".into(), format!("{{\"weatherCity\":{}}}", crate::json_text(&v))), Action::Redraw]
    }
    pub fn forget(&mut self) { self.icons.forget(); }
    pub fn tab_id(&self) -> &'static str { TABS[self.tab.min(TABS.len() - 1)].0 }
    // open on the tab with that id ("taskbar": the taskbar's menus); an unknown one = Home
    pub fn open_tab(&mut self, id: &str) { self.tab = TABS.iter().position(|t| t.0 == id).unwrap_or(0); self.scroll = 0.0; }
    // shown (the Settings tab picked, or "duskscape. settings" from a menu): the tiles and the open programs read again
    pub fn show(&mut self) -> Vec<Action> {
        self.q.set(""); self.q_on = false; self.scroll = 0.0; self.restore_sure = None; self.reset_sure = None; self.pins_sure = None;
        vec![Action::Ask("s:set:prefs".into(), "/prefs.json".into(), false), Action::Ask("s:set:procs".into(), "/procs".into(), false), Action::Ask("s:set:roots".into(), "/scan/roots".into(), false), Action::Redraw]
    }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) -> Vec<Action> {
        let j = || J::parse(&String::from_utf8_lossy(&body));
        match what {
            "prefs" => { let p = j(); if p != J::Null { self.prefs = p; } }
            "procs" => { // the programs with a window open now, for Game mode closes (render.js loadRunningApps)
                let mut v: Vec<String> = vec![];
                for p in j().arr() { let n = p.get("ProcessName").str(); if !n.is_empty() && !["duskscape", "explorer", "steam", "steamwebhelper"].contains(&n.to_lowercase().as_str()) && !v.iter().any(|x| x == n) { v.push(n.to_string()); } }
                self.running = v;
            }
            "roots" => { // (tools.js loadRoots: the same places for both, duplicates with "Whole PC" first; the pick kept, by its name: a folder taken away moves the others' numbers)
                let list: Vec<(String, String)> = j().arr().iter().enumerate().map(|(i, r)| (i.to_string(), r.get("name").str().to_string())).collect();
                if list.is_empty() { return vec![]; }
                let keep = |was: &DropDown, l: Vec<(String, String)>| { let was = was.items.get(was.chosen).cloned().unwrap_or_default(); let v = l.iter().find(|i| **i == was).or_else(|| l.iter().find(|i| i.1 == was.1)).map_or(String::new(), |i| i.0.clone()); DropDown::new(l, &v) };
                self.roots = [keep(&self.roots[0], list.clone()), keep(&self.roots[1], std::iter::once(("pc".to_string(), "Whole PC".to_string())).chain(list).collect())];
            }
            w if w.starts_with("root:") => { let (Ok(n), Ok(i)) = (w[5..].parse::<usize>(), String::from_utf8_lossy(&body).trim().parse::<usize>()) else { return vec![] }; if n < 2 { self.roots[n].pick(i); } }
            w if w.starts_with("prof:") => { // a line picked in one of a game profile's menus ("prof:bar:game.exe"), or in "Add a game": the lines as release made them
                let (Some((what, exe)), Ok(n)) = (w[5..].split_once(':'), String::from_utf8_lossy(&body).trim().parse::<usize>()) else { return vec![] };
                if what == "add" { let Some((name, exe)) = self.menu.get(n).cloned() else { return vec![] }; return self.prof_save(&exe, Some(J::parse(PROFILE_NEW).set("name", J::Str(name)))); }
                let p = self.profs.get(exe).clone();
                if p == J::Null { return vec![]; }
                let pick = |list: [&str; 3]| J::Str(list.get(n).unwrap_or(&list[0]).to_string());
                let p = match what {
                    "bar" => p.set("bar", pick(["duskscape", "windows", "none"])),
                    "key" => p.set("winkey", pick(["default", "off", "on"])),
                    _ if n == 0 => { let on = p.get("closeGlobal") != &J::Bool(false); p.set("closeGlobal", J::Bool(!on)) } // (the first line: the list for every game too)
                    _ => { // a program: closed for this game, or no longer
                        let Some((v, _)) = self.menu.get(n - 1) else { return vec![] };
                        let mut l: Vec<J> = p.get("close").arr().to_vec();
                        if l.iter().any(|x| x.str() == v) { l.retain(|x| x.str() != v); } else { l.push(J::Str(v.clone())); }
                        p.set("close", J::Arr(l))
                    }
                };
                return self.prof_save(exe, Some(p));
            }
            "pins" => { // the taskbar's pins; their pictures are filed by place, so they are asked for again even if the names are as shown (taken away here, the names move up before the hub's list has, and pictures asked for in between are a place off)
                if body.is_empty() { return vec![]; } // an empty body = the ask failed: keep the old pins
                let v: Vec<String> = j().arr().iter().map(|p| p.get("name").str().to_string()).collect();
                self.pins = v; self.icons.drop_prefix("barpin");
            }
            "pinsdone" => return vec![Action::Ask("s:set:pins".into(), "/taskpins".into(), false)], // a pin moved or taken away: the list as it is now
            "startup" => { let b = String::from_utf8_lossy(&body); let b = b.trim(); if b == "true" || b == "false" { self.prefs = self.prefs.clone().set("startup", J::Bool(b == "true")); } }
            w if w.starts_with("icon:") => { if !self.icons.on_net(&w[5..], body) { return vec![]; } } // (empty: not ready yet, asked again after 5s)
            _ => return vec![],
        }
        vec![Action::Redraw]
    }

    // one game's profile changed, added or (None) taken away: the whole list is saved, as the hub takes it
    fn prof_save(&self, exe: &str, to: Option<J>) -> Vec<Action> {
        let mut list = match &self.profs { J::Obj(l) => l.clone(), _ => vec![] };
        match (list.iter().position(|(k, _)| k == exe), to) { (Some(i), Some(p)) => list[i].1 = p, (Some(i), None) => { list.remove(i); } (None, Some(p)) => list.push((exe.to_string(), p)), _ => {} }
        vec![Action::Send("settings".into(), "/settings".into(), format!("{{\"gameProfiles\":{}}}", J::Obj(list).js())), Action::Redraw]
    }
    // what a search on the Customize page finds here: (name, one line about it). Opened, the panel searches for that name
    pub fn finds(q: &str) -> Vec<(&'static str, &'static str)> {
        let hit = |t: &str| crate::npages::has_words(t, q);
        let rows = EXTRAS.iter().map(|e| (e.1, e.2)).chain(BAR_OFF.iter().map(|b| (b.1, b.2))).filter(|r| hit(&format!("{} {}", r.0, r.1)));
        rows.chain(Settings::new().sections(&J::Null).into_iter().filter(|x| !matches!(x.title, "Extras" | "Show on the bar" | "Behaviour") && hit(&format!("{} {}", x.title, x.keys))).map(|x| (x.title, ""))).collect()
    }
    // opened with something searched for already
    pub fn look_for(&mut self, q: &str) { self.q.set(q); self.q_on = true; self.scroll = 0.0; }
    // why a switch can't do anything now, and what is in its way ("": usable), as on the Customize page
    fn why(s: &J, id: &str) -> &'static str {
        let bar = matches!(id, "nobrand" | "barhide" | "barmatch" | "clearbar") || BAR_OFF.iter().any(|b| b.0 == id);
        if bar && !s.get("extras").has_str("taskbar") { "Needs duskscape.'s own taskbar. Switch on \"duskscape. taskbar\" first (this tab, under Behaviour)." }
        else if matches!(id, "date" | "dot") && s.get("barOff").has_str("clock") { "Needs the Clock above switched on." }
        else if id == "clearbar" && s.get("barLook").str() == "solid" { "Blocked by Taskbar look (Customize > Background): it is Solid. Pick another one first." }
        else { "" }
    }
    // ---- what is on each tab (drawer.html; render.js fills it) ----
    fn sections(&self, s: &J) -> Vec<Sec> {
        let has = |k: &str, v: &str| s.get(k).has_str(v);
        let picks = |_key: &str, list: &[(&str, &str)], on: &dyn Fn(&str) -> bool| list.iter().map(|(v, l)| (v.to_string(), l.to_string(), on(v))).collect::<Vec<_>>();
        let c24 = s.get("clock24").truthy();
        let mut widgets = vec![Block::P("Small cards on Home, under the music. Weather looks your place up on Open-Meteo (goes online)."),
            Block::Picks("widgets", picks("widgets", &[("weather", "Weather"), ("todo", "To-do"), ("calendar", "Calendar"), ("stats", "PC stats")], &|v| has("widgets", v)))];
        if has("widgets", "stats") { widgets.push(Block::Picks("statlines", picks("statlines", &[("net", "Network"), ("gpu", "GPU"), ("cores", "CPU cores"), ("disk", "Disk"), ("uptime", "Uptime"), ("battery", "Battery")], &|v| has("statLines", v)))); }
        if has("widgets", "weather") || s.get("decor").arr().iter().any(|d| d.get("t").str() == "weather") {
            widgets.push(Block::City(s.get("weatherCity").str().to_string()));
            let unit = if s.get("weatherUnit").str().is_empty() { default_unit() } else { s.get("weatherUnit").str() }.to_string();
            widgets.push(Block::Picks("unit", picks("unit", &[("c", "\u{b0}C"), ("f", "\u{b0}F")], &|v| v == unit)));
        }
        let pages: Vec<(String, String, bool)> = self.prefs.get("pages").arr().iter().map(|p| (p.at(0).str().to_string(), p.at(1).str().to_string(), has("barAuto", p.at(0).str()))).collect();
        let mut close: Vec<String> = s.get("gameClose").arr().iter().map(|n| n.str().to_string()).chain(self.running.iter().cloned()).collect();
        close.sort_by_key(|a| a.to_lowercase()); close.dedup();
        let mut profiles = vec![Block::P("Pick what changes while one game runs: the taskbar, the Windows key, and what closes. Windows key \"off\" is for games with anti-cheat.")];
        if let J::Obj(l) = crate::profiles::saved(s) { profiles.extend(l.into_iter().enumerate().map(|(n, (exe, p))| Block::Profile(n, exe, p))); }
        if matches!(crate::profiles::saved(s), J::Obj(ref l) if l.len() >= 40) { profiles.push(Block::P("That is the most games duskscape. keeps a profile for (40). Take one away to add another.")); } // (the hub keeps only 40)
        else { profiles.push(Block::Wide("addgame", "\u{ff0b} Add a game\u{2026} (start the game first)".into())); }
        vec![
            // (only while searching: what the Customize page has of it; a click opens it there)
            Sec { tab: "find", title: "On the Customize page", keys: "", blocks: vec![Block::Picks("custfind", if self.q.value.trim().is_empty() { vec![] } else { crate::npages::Pages::finds(s, self.q.value.trim()).into_iter().map(|n| (n.to_string(), n.to_string(), false)).collect() })] },
            Sec { tab: "home", title: "Clock", keys: "time 12 24 hour taskbar clock", blocks: vec![Block::Picks("clock", vec![("12".into(), "12 hour".into(), !c24), ("24".into(), "24 hour".into(), c24)])] },
            Sec { tab: "home", title: "Widgets", keys: "widgets weather todo to-do list calendar", blocks: widgets },
            Sec { tab: "home", title: "Sections shown", keys: "hide show music games sound folders",
                blocks: if s.get("layout").str() == "blank" { vec![Block::P("Layout Empty: add or remove Home's parts in Edit look > + Add > Whole part. This one is for the other pages."), Block::Picks("sections", picks("sections", &[("music", "Music bar")], &|v| !has("hiddenSections", v)))] }   // (Home ignores this list then; the other pages' music bar does not)
                    else { vec![Block::Picks("sections", picks("sections", &[("games", "Games"), ("music", "Music bar"), ("sound", "Sound"), ("folders", "Folders")], &|v| !has("hiddenSections", v)))] } },
            Sec { tab: "home", title: "App tiles", keys: "apps order hide pin", blocks: vec![Block::P("Click a name to show or hide it. Arrows change the order."), Block::Tiles(0), Block::Wide("addapp", "\u{ff0b} Add an app\u{2026}".into())] },
            Sec { tab: "home", title: "Game tiles", keys: "games order hide", blocks: vec![Block::Tiles(1)] },
            Sec { tab: "home", title: "Folders", keys: "folders order", blocks: vec![Block::P("The folder at the top of this list is the button at the bottom of Home."), Block::Tiles(2), Block::Wide("addfolder", "\u{ff0b} Add a folder\u{2026}".into())] },
            Sec { tab: "home", title: "Setup", keys: "setup find again", blocks: vec![Block::Wide("setup", "Find my apps, games and folders again\u{2026}".into())] },
            Sec { tab: "features", title: "Extras", keys: "extras optional",
                blocks: vec![Block::P("Optional features. All off until you switch them on. The taskbar's own are on the Taskbar tab."), Block::Rows("extras", EXTRAS.iter().filter(|e| e.3 != "bar").map(|(id, n, sub, g)| (*g, id.to_string(), n.to_string(), sub.to_string(), has("extras", id))).collect())] },
            // ---- the Taskbar tab: everything about duskscape.'s taskbar (its switches were under Features > Extras) ----
            Sec { tab: "taskbar", title: "Show on the bar", keys: "taskbar hide show remove duskscape name logo music controls clock date notification dot tray button wifi offline running lines",
                blocks: vec![Block::P("Right-click a part of the taskbar to hide it there. Anything hidden is switched back on here."),
                    Block::Rows("bar", std::iter::once(("", "nobrand".to_string(), "duskscape. name".to_string(), "The name at the left; a click opens search".to_string(), !has("extras", "nobrand")))
                        .chain(BAR_OFF[..7].iter().map(|(id, n, sub)| ("", id.to_string(), n.to_string(), sub.to_string(), !has("barOff", id)))).collect())] },
            Sec { tab: "taskbar", title: "Behaviour", keys: "taskbar windows hide slide match window colour see-through clear transparent hover preview middle click close",
                blocks: vec![Block::Rows("bar", EXTRAS.iter().filter(|e| e.3 == "bar" && e.0 != "nobrand").map(|(id, n, sub, _)| ("", id.to_string(), n.to_string(), sub.to_string(), has("extras", id)))
                    .chain(BAR_OFF[7..].iter().map(|(id, n, sub)| ("", id.to_string(), n.to_string(), sub.to_string(), !has("barOff", id)))).collect())] },
            Sec { tab: "taskbar", title: "Taskbar slides away on", keys: "taskbar hide auto slide away pages",
                blocks: if has("extras", "barhide") { vec![Block::P("\"Slide the taskbar away\" (above) is on, so it already does this on every page. Switch that off to pick pages here.")] } else { vec![Block::P("On these pages duskscape.'s taskbar hides until the mouse reaches the bottom of the screen."), Block::Picks("barauto", pages)] } },
            Sec { tab: "taskbar", title: "Size and place", keys: "taskbar icons align alignment centre center left height size small large",
                blocks: vec![Block::P("Where the app icons sit. The taskbar is as tall as the strip Windows keeps for its own (Windows' taskbar settings: if duskscape.'s covers the bottom of your windows, switch hiding off and \"Show my taskbar on all displays\" on there); the icons' size is in Edit look > Taskbar icons."),
                    Block::Picks("baralign", vec![("centre".into(), "Centre".into(), !has("barOff", "centre")), ("left".into(), "Left".into(), has("barOff", "centre"))])] },
            Sec { tab: "taskbar", title: "Pinned apps", keys: "taskbar pins pinned apps order remove unpin reset",
                blocks: vec![Block::P("The same order as dragging the icons along the taskbar. To pin a program, right-click its icon on the taskbar while it is open."), Block::Tiles(3), Block::Wide("resetpins", if self.pins_sure.is_some() { "Click again: your own pins and their order go" } else { "Reset pins" }.into())] },
            Sec { tab: "features", title: "Game mode closes", keys: "game mode close apps gaming fullscreen",
                blocks: vec![Block::P("With Game mode on (above), these close while a game fills the screen and open again after. Only programs open right now are listed."),
                    Block::Picks("gameclose", close.iter().map(|n| (n.clone(), n.clone(), has("gameClose", n))).collect())] },
            Sec { tab: "features", title: "Game profiles", keys: "game profile profiles per game valorant anti-cheat anticheat taskbar windows key close fullscreen", blocks: profiles },
            Sec { tab: "tools", title: "Sort loose files", keys: "sort organize organized tidy downloads desktop documents",
                blocks: vec![Block::P("Tidies the loose files in Downloads, Desktop and Documents into your Organized folder. It shows a list first and waits for you to type Y."), Block::Tools, Block::Wide("organized", "Open the Organized folder".into())] },
            Sec { tab: "tools", title: "Biggest files", keys: "large space disk storage cleanup", blocks: vec![Block::P("The 40 largest files in a folder, so you can see what is using your space."), Block::Scan(0)] },
            Sec { tab: "tools", title: "Duplicate files", keys: "copies same identical cleanup space",
                blocks: vec![Block::P("Files that are copies of each other. \"Whole PC\" looks at every drive but leaves out Windows, programs and games, which keep identical files on purpose."), Block::Scan(1)] },
            Sec { tab: "system", title: "Windows", keys: "startup sign in boot windows",
                blocks: vec![Block::Rows("startup", vec![("", "startup".into(), "Open duskscape. when the PC starts".into(), "Starts by itself when you sign in to Windows".into(), self.prefs.get("startup").truthy())])] },
            // (restore_sure: "Restore from a backup" was clicked once; it replaces everything, so it asks twice)
            Sec { tab: "system", title: "Updates", keys: "update new version notify release download github",
                blocks: { let mut b = vec![Block::Rows("updates", vec![("", "updates".into(), "Tell me when there's a new version".into(), "A small note at the top of the main screen. Asks GitHub for the newest version's number when duskscape. starts, then once a day; never downloads or installs anything".into(), s.get("updateCheck").truthy())])];
                    if let Some(v) = crate::nhome::new_version(s) { b.push(Block::Wide("update", format!("Version {v} is out: open its download page"))); } b } },
            Sec { tab: "system", title: "Backup", keys: "backup back up restore save copy export import move new pc everything",
                blocks: vec![Block::P("One file with everything that is yours: settings, tiles and their order, taskbar pins, Edit look, notes, to-dos, your game covers and the wallpaper (a background video is not inside, only where it is). Restoring replaces what you have now; that is kept, once, as backup-before-restore.duskscapebackup in duskscape.'s data folder."),
                    Block::Wide("backup", "Back up everything\u{2026}".into()), Block::Wide("restore", if self.restore_sure.is_some() { "Click again: everything you have now is replaced\u{2026}" } else { "Restore from a backup\u{2026}" }.into())] },
            Sec { tab: "system", title: "Start over", keys: "reset default start over", blocks: vec![Block::Wide("reset", if self.reset_sure.is_some() { "Click again: every setting goes back to default" } else { "Reset everything to default" }.into())] },
        ].into_iter().filter(|x| x.title != "Game mode closes" || has("extras", "gamemode")).collect() // (the list only matters while Game mode is on)
    }
    // a group's tiles in their order (settings.js ordered): (id, name, shown, yours)
    fn tiles(&self, s: &J, g: usize) -> Vec<(String, String, bool, bool)> {
        if g == 3 { return self.pins.iter().enumerate().map(|(i, n)| (format!("barpin{i}"), n.clone(), true, true)).collect(); } // (the taskbar's pins: always shown, by place)
        let order = s.get("order").arr();
        let rank = |id: &str| order.iter().position(|o| o.str() == id).unwrap_or(1_000_000);
        let mut v: Vec<(String, String, bool, bool)> = self.prefs.get(GROUPS[g]).arr().iter().map(|a| { let id = a.get("id").str().to_string(); (id.clone(), a.get("name").str().to_string(), !s.get("hidden").has_str(&id), a.get("mine").truthy()) }).collect();
        v.sort_by_key(|t| rank(&t.0)); // (stable: never moved keep their own order, after the moved ones)
        v
    }

    // ---- drawing: in `area` (the panel's inside, below the Apps / Settings switch) ----
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, area: D2D_RECT_F, acc: D2D1_COLOR_F, s: &J, pill: (D2D1_COLOR_F, D2D1_COLOR_F), caret: bool) -> Vec<Action> {
        let mut out = std::mem::take(&mut self.later);
        for s in [&mut self.restore_sure, &mut self.reset_sure, &mut self.pins_sure] { if s.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() >= 3.0) { *s = None; out.push(Action::Redraw); } } // (the "Click again" label goes away)
        self.spots.clear();
        let at = self.scroll + crate::anim::glide("settings.scroll"); // (where it is drawn: the wheel glides)
        crate::anim::within(("settings", self.tab, at as i32)); // (a switch at the same spot on another tab, or after scrolling, is another switch)
        // the tiles' list is read again when tiles were added or taken away (and the folders to scan: they go by their place in the hub's list)
        let key = format!("{}|{}|{}", s.get("pinned").arr().len(), s.get("games").arr().len(), s.get("folders").arr().len());
        if key != self.prefs_key { if !self.prefs_key.is_empty() { out.push(Action::Ask("s:set:prefs".into(), "/prefs.json".into(), false)); out.push(Action::Ask("s:set:roots".into(), "/scan/roots".into(), false)); } self.prefs_key = key; }
        // the taskbar's pins are read at first, and again when they changed (here, or on the bar itself)
        let key = format!("{}{}{}", s.get("barPins").js(), s.get("barHidden").js(), s.get("barOrder").js());
        if key != self.pins_key { self.pins_key = key; out.push(Action::Ask("s:set:pins".into(), "/taskpins".into(), false)); }
        if gfx::fonts_stale("settings", self as *const Settings as isize) { self.fonts = None; } // (Edit look's "one font for everything"; each search panel has its own Settings)
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |w, sz| gfx::font(t, w, sz);
            let made = (|| Some(Fonts { body: f(400, 16.0)?, body_b: f(600, 16.0)?, h2: f(500, 14.0)?, h3: f(600, 11.0)?, p: f(400, 13.0)?, b: f(600, 14.0)?, small: f(400, 12.0)?, tile: f(400, 14.0)?, ts: f(400, 13.333)?, ts_b: f(600, 13.333)? }))();
            match made { Some(m) => self.fonts = Some(m), None => return out } // (no fonts: skip this frame, don't crash)
        }
        let f = self.fonts.as_ref().unwrap() as *const Fonts;
        let f = unsafe { &*f };
        let hov = self.hover();
        let (pbg, pedge) = pill;
        let (x0, w0) = (area.left, area.right - area.left);
        // the search box (.text: lit while typed in)
        let qb = rect(x0, area.top, w0, 42.4);
        self.q.draw(rt, qb, &f.body, acc, self.q_on.then_some(caret));
        self.spots.push((qb, Hit::Query));
        let q = self.q.value.trim().to_lowercase();
        let mut top = qb.bottom + 10.0;
        // the tabs (hidden while searching)
        if q.is_empty() {
            let tw = (w0 - (TABS.len() - 1) as f32 * 8.0) / TABS.len() as f32;
            for (n, (_, name)) in TABS.iter().enumerate() {
                let r = rect(x0 + n as f32 * (tw + 8.0), top, tw, 40.4);
                self.pill(rt, r, 12.0, name, n == self.tab, hov == Some(Hit::Tab(n)), acc, pill, f);
                self.spots.push((r, Hit::Tab(n)));
            }
            top += 40.4 + 10.0;
        }
        // the sections, scrolled inside the body
        let body = rect(x0, top, w0, (area.bottom - top).max(0.0));
        let cw = w0 - 6.0 - if self.scroll_max > 0.0 { 6.0 } else { 0.0 };
        unsafe { rt.PushAxisAlignedClip(&body, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let mut y = top - at;
        let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(body.top), bottom: r.bottom.min(body.bottom), ..r };
        let seen = |r: D2D_RECT_F| r.bottom > body.top && r.top < body.bottom;
        let mut any = false; let mut tip = None; // (the blocked switch under the mouse, and why)
        let tab = TABS[self.tab].0;
        for sec in self.sections(s) {
            // which sections and rows show (settings.js showSettings): the tab's, or, while searching, what matches
            if let ("find", Some(Block::Picks(_, l))) = (sec.tab, sec.blocks.first()) { if l.is_empty() { continue; } } // (found by its own search, words and all)
            let whole = !q.is_empty() && sec.tab == "find" || !q.is_empty() && format!("{} {}", sec.title, sec.keys).to_lowercase().contains(&q);
            let row_ok = |t: &str| q.is_empty() || whole || t.to_lowercase().contains(&q);
            if q.is_empty() { if sec.tab != tab { continue; } }
            else if !whole {
                let mut text = sec.title.to_lowercase();
                for b in &sec.blocks { match b {
                    Block::Picks(_, l) => for x in l { text += &x.1.to_lowercase(); },
                    Block::Wide(_, l) => text += &l.to_lowercase(),
                    Block::Rows(_, l) => for x in l { text += &format!("{}{}", x.2, x.3).to_lowercase(); },
                    Block::Tiles(g) => for t in self.tiles(s, *g) { text += &t.1.to_lowercase(); },
                    Block::Profile(_, exe, p) => text += &format!("{}{exe}", p.get("name").str()).to_lowercase(),
                    _ => {}
                } }
                if !text.contains(&q) { continue; }
            }
            any = true;
            let small = sec.tab == "home"; // (Home's headings are the small capitals the Features tab uses, with one gap above each)
            if y > top - at { y += if small { 22.0 } else { 14.0 }; } // (the gap between sections)
            y += 4.0;
            if small { if let Some(l) = gfx::line(&f.h3, &sec.title.to_uppercase(), cw, lu(15.4), 1.1) { gfx::text(rt, &l, x0, y, acc); } y += lu(15.4); }
            else { if let Some(l) = gfx::line(&f.h2, sec.title, cw, lu(19.6), 0.28) { gfx::text(rt, &l, x0, y, gfx::c_dim()); } y += lu(19.6); }
            for b in &sec.blocks {
                y += 8.0;
                match b {
                    Block::P(t) => { if let Some((l, n)) = gfx::lines(&f.p, t, cw, lu(18.85), 0.0, 6) { gfx::text(rt, &l, x0, y, gfx::c_dim()); y += n as f32 * lu(18.85); } }
                    Block::Picks(group, list) => {
                        // flex: 1 in a wrapping row: as many as fit on a line at their narrowest, then the line shared out
                        let mins: Vec<f32> = list.iter().map(|(_, l, on)| gfx::width(if *on { &f.body_b } else { &f.body }, l, 0.0) + 22.0).collect();
                        let mut i = 0;
                        if list.is_empty() { y -= 8.0; }
                        while i < list.len() {
                            let (mut j, mut used) = (i, 0.0);
                            while j < list.len() && (j == i || used + 8.0 + mins[j] <= cw) { used += mins[j] + if j > i { 8.0 } else { 0.0 }; j += 1; }
                            let n = j - i;
                            let mut ws = vec![0.0f32; n];
                            let mut free: Vec<usize> = (0..n).collect();
                            let mut room = cw - 8.0 * (n as f32 - 1.0);
                            loop { // (an item that would be squeezed under its narrowest keeps that; the rest share what is left)
                                let share = room / free.len().max(1) as f32;
                                let tight: Vec<usize> = free.iter().copied().filter(|&m| mins[i + m] > share).collect();
                                if tight.is_empty() { for &m in &free { ws[m] = share; } break; }
                                for m in tight { ws[m] = mins[i + m]; room -= mins[i + m]; free.retain(|&x| x != m); }
                                if free.is_empty() { break; }
                            }
                            let mut x = x0;
                            for m in 0..n {
                                let (v, l, on) = &list[i + m];
                                let r = rect(x, y, ws[m], 40.4);
                                if seen(r) { let h = Hit::Pick(group, v.clone()); self.pill(rt, r, 12.0, l, *on, hov.as_ref() == Some(&h), acc, pill, f); self.spots.push((vis(r), h)); }
                                x += ws[m] + 8.0;
                            }
                            y += 40.4;
                            i = j;
                            if i < list.len() { y += 8.0; }
                        }
                    }
                    Block::Tiles(g) => {
                        let list: Vec<_> = self.tiles(s, *g).into_iter().enumerate().filter(|(_, t)| row_ok(&t.1)).collect();
                        if list.is_empty() { y -= 8.0; }
                        for (c, (i, (id, name, shown, mine))) in list.iter().enumerate() {
                            if c > 0 { y += 6.0; }
                            let row = rect(x0, y, cw, 42.0);
                            if seen(row) {
                                let minis = if *mine { 3.0 } else { 2.0 };
                                let pw = cw - 4.0 - minis * (34.0 + 6.0);
                                let pr = rect(x0 + 2.0, y + 3.0, pw, 36.0);
                                let h = Hit::Show(*g, *i);
                                let mut draw_pill = || {
                                    gfx::fill(rt, pr, 10.0, if hov.as_ref() == Some(&h) { hex("#1f1f25", 1.0) } else { pbg });
                                    gfx::border(rt, pr, 10.0, if *shown || hov.as_ref() == Some(&h) { acc } else { pedge });
                                    if *g == 2 { gfx::svg(rt, FOLDER, pr.left + 11.0, pr.top + 9.0, 18.0, acc); }
                                    else if let Some(b) = self.icon(rt, id, &mut out) { gfx::draw_smooth(rt, &b, rect(pr.left + 11.0, pr.top + 8.0, 20.0, 20.0), 1.0); }
                                    let (sx, sw) = (pr.left + 39.0, pw - 39.0 - 11.0 - if *g != 3 { 24.0 } else { 0.0 });
                                    if let Some(l) = gfx::line(&f.tile, name, sw, lu(19.6), 0.0) { gfx::text(rt, &l, sx, pr.top + 8.2, gfx::c_text()); }   // (left-aligned beside the icon)
                                    if *g != 3 { let (bx, by) = (pr.right - 11.0 - 16.0, pr.top + 10.0); if *shown { crate::nsetup::check(rt, bx, by, true, acc); } else { gfx::border(rt, rect(bx, by, 16.0, 16.0), 2.5, hex("#8a8a94", 1.0)); } }   // (on / off tick at the right; the row stays readable when off)
                                };
                                draw_pill();
                                if *g != 3 { self.spots.push((vis(pr), h)); } // (a taskbar pin has no show / hide: it is only moved or taken away)
                                let mut mx = pr.right + 6.0;
                                for (m, t) in ["\u{2191}", "\u{2193}", "\u{2715}"].iter().enumerate().take(minis as usize) {
                                    let mr = rect(mx, y + 9.2, 34.0, 23.6);
                                    let mh = match m { 0 => Hit::Up(*g, *i), 1 => Hit::Down(*g, *i), _ => Hit::Remove(*g, *i) };
                                    let on = hov.as_ref() == Some(&mh);
                                    gfx::fill(rt, mr, 10.0, if on { hex("#1f1f25", 1.0) } else { pbg }); gfx::border(rt, mr, 10.0, if on { acc } else { pedge });
                                    if let Some(l) = gfx::line(&f.tile, t, 34.0, lu(19.6), 0.0) { gfx::text(rt, &l, mr.left + (34.0 - l.width) / 2.0, mr.top + 2.0, if on { gfx::c_text() } else { gfx::c_dim() }); }
                                    self.spots.push((vis(mr), mh));
                                    mx += 34.0 + 6.0;
                                }
                            }
                            y += 42.0;
                        }
                    }
                    Block::Wide(id, label) => {
                        let r = rect(x0, y, cw, 42.4);
                        if seen(r) { let h = Hit::Button(id, 0); self.pill(rt, r, 12.0, label, false, hov.as_ref() == Some(&h), acc, pill, f); self.spots.push((vis(r), h)); }
                        y += 42.4;
                    }
                    Block::Rows(id, list) => {
                        let mut head = "";
                        let mut first = true;
                        for (g, key, name, sub, on) in list {
                            if !q.is_empty() && !whole && !row_ok(&format!("{name}{sub}")) { continue; }
                            if !g.is_empty() && *g != head && (q.is_empty() || whole) {
                                head = g; y += 12.0;
                                if let Some(l) = gfx::line(&f.h3, &g.to_uppercase(), cw, lu(15.4), 1.1) { gfx::text(rt, &l, x0, y, acc); }
                                y += lu(15.4) + 2.0; first = true;
                            }
                            let line_w = cw - 4.0 - 12.0 - 40.0;
                            let (sl, n) = gfx::lines(&f.small, sub, line_w, lu(16.8), 0.0, 4).map_or((None, 0), |(l, n)| (Some(l), n));
                            let edge = if first { 0.0 } else { 1.0 };
                            let rh = edge + 9.0 + lu(19.6) + 1.0 + n as f32 * lu(16.8) + 9.0;
                            let row = rect(x0, y, cw, rh);
                            if seen(row) {
                                if edge > 0.0 { gfx::fill(rt, rect(x0, y, cw, 1.0), 0.0, pedge); }
                                let why = Self::why(s, key); let dim = |c: D2D1_COLOR_F| if why.is_empty() { c } else { D2D1_COLOR_F { a: c.a * 0.45, ..c } };
                                if let Some(l) = gfx::line(&f.b, name, line_w, lu(19.6), 0.0) { gfx::text(rt, &l, x0 + 2.0, y + edge + 9.0, dim(gfx::c_text())); }
                                if let Some(l) = &sl { gfx::text(rt, l, x0 + 2.0, y + edge + 9.0 + lu(19.6) + 1.0, dim(gfx::c_dim())); }
                                let h = if why.is_empty() { Hit::Switch(id, key.clone()) } else { Hit::Why(why) };
                                if hov == Some(Hit::Why(why)) && self.mouse.is_some_and(|m| m.1 >= row.top && m.1 < row.bottom) { tip = Some((vis(row), why)); }
                                let sw = rect(row.right - 2.0 - 40.0, y + edge + (rh - edge - 22.0) / 2.0, 40.0, 22.0);
                                let draw = || crate::ncontrols::switch(rt, sw, *on, why.is_empty() && hov.as_ref() == Some(&h), acc);
                                if why.is_empty() { draw(); } else { gfx::layer(rt, body, 0.45, draw); }
                                self.spots.push((vis(row), h));
                            }
                            y += rh; first = false;
                        }
                    }
                    Block::Tools => {
                        let tools = self.prefs.get("tools").arr().to_vec();
                        for (n, t) in tools.iter().enumerate() {
                            if n > 0 { y += 8.0; }
                            let r = rect(x0, y, cw, 48.4);
                            if seen(r) {
                                let h = Hit::Button("tool", n);
                                let lit = hov.as_ref() == Some(&h);
                                if n == 0 { gfx::fill(rt, r, 12.0, acc); } else { gfx::fill(rt, r, 12.0, if lit { hex("#1f1f25", 1.0) } else { pbg }); gfx::border(rt, r, 12.0, if lit { acc } else { pedge }); }
                                gfx::svg(rt, crate::nsearch::TOOL, r.left + 15.0, r.top + 15.2, 18.0, if n == 0 { rgba(255, 255, 255, 1.0) } else { acc });
                                let (nf, sf) = if n == 0 { (&f.body_b, &f.ts_b) } else { (&f.body, &f.ts) };
                                let name = t.get("name").str();
                                if let Some(l) = gfx::line(nf, name, cw - 60.0, lu(22.4), 0.0) {
                                    gfx::text(rt, &l, r.left + 41.0, r.top + 13.0, gfx::c_text());
                                    let sx = r.left + 41.0 + gfx::width(nf, &format!("{name} "), 0.0);
                                    if let Some(l2) = gfx::line(sf, &format!("\u{b7} {}", t.get("sub").str()), (r.right - 14.0 - sx).max(10.0), lu(18.67), 0.0) { gfx::text(rt, &l2, sx, r.top + 15.0, if n == 0 { hex("#ffd9df", 1.0) } else { gfx::c_dim() }); }
                                }
                                self.spots.push((vis(r), h));
                            }
                            y += 48.4;
                        }
                    }
                    Block::Scan(n) => { // the folder drop-down and Scan ("Scanning…" while one runs: nscan.rs)
                        y += 12.0; // (.scanbar: margin-top 12)
                        let t = if crate::nscan::BUSY.load(std::sync::atomic::Ordering::Relaxed) { "Scanning\u{2026}" } else { "Scan" };
                        let bw = if t == "Scan" { 59.1 } else { gfx::width(&f.body, t, 0.0) + 34.0 };
                        let sw = cw - 8.0 - bw;
                        let sr = rect(x0, y, sw, 41.0); let br = rect(x0 + sw + 8.0, y, bw, 41.0);
                        if seen(sr) {
                            let (hp, hs) = (Hit::Button("scanpick", *n), Hit::Button("scan", *n));
                            self.roots[*n].draw(rt, sr, &f.body, acc, pill, hov.as_ref() == Some(&hp));
                            let on = hov.as_ref() == Some(&hs);
                            gfx::fill(rt, br, 10.0, if on { hex("#1f1f25", 1.0) } else { pbg }); gfx::border(rt, br, 10.0, if on { acc } else { pedge });
                            if let Some(l) = gfx::line(&f.body, t, bw, lu(22.4), 0.0) { gfx::text(rt, &l, br.left + (bw - l.width) / 2.0, br.top + 9.3, gfx::c_text()); }
                            self.spots.push((vis(sr), hp)); self.spots.push((vis(br), hs));
                        }
                        y += 41.0;
                    }
                    Block::Profile(n, exe, p) => { // a game: its name and program with a remove button, then its three picks (each opens a menu)
                        y += 4.0;
                        let name = if p.get("name").str().is_empty() { exe.trim_end_matches(".exe") } else { p.get("name").str() };
                        let hw = (cw - 16.0) / 2.0;
                        let close = p.get("close").arr().len();
                        let labels = [
                            ("pbar", format!("Taskbar: {}", match p.get("bar").str() { "windows" => "Windows'", "none" => "none", _ => "duskscape." })),
                            ("pkey", format!("Windows key: {}", match p.get("winkey").str() { "off" => "off", _ => "opens search" })),
                            ("pclose", match (p.get("closeGlobal") != &J::Bool(false), close) { (true, 0) => "Closes: the Game mode list".to_string(), (true, c) => format!("Closes: the Game mode list + {c}"), (false, 0) => "Closes: nothing".to_string(), (false, c) => format!("Closes: {c} of its own") }),
                        ];
                        if seen(rect(x0, y, cw, 23.6 + 6.0 + 41.0 + 8.0 + 41.0)) {
                            let nw = gfx::width(&f.b, name, 0.0).min(cw - 48.0);
                            if let Some(l) = gfx::line(&f.b, name, cw - 48.0, lu(19.6), 0.0) { gfx::text(rt, &l, x0 + 2.0, y + 2.0, gfx::c_text()); }
                            if let Some(l) = gfx::line(&f.small, exe, (cw - 48.0 - nw - 10.0).max(1.0), lu(16.8), 0.0) { gfx::text(rt, &l, x0 + 2.0 + nw + 10.0, y + 4.4, gfx::c_dim()); }
                            let (mr, mh) = (rect(x0 + cw - 34.0, y, 34.0, 23.6), Hit::Button("pdel", *n));
                            let on = hov.as_ref() == Some(&mh);
                            gfx::fill(rt, mr, 10.0, if on { hex("#1f1f25", 1.0) } else { pbg }); gfx::border(rt, mr, 10.0, if on { acc } else { pedge });
                            if let Some(l) = gfx::line(&f.tile, "\u{2715}", 34.0, lu(19.6), 0.0) { gfx::text(rt, &l, mr.left + (34.0 - l.width) / 2.0, mr.top + 2.0, if on { gfx::c_text() } else { gfx::c_dim() }); }
                            self.spots.push((vis(mr), mh));
                            for (m, (id, label)) in labels.into_iter().enumerate() {
                                let r = if m < 2 { rect(x0 + m as f32 * (hw + 16.0), y + 29.6, hw, 41.0) } else { rect(x0, y + 78.6, cw, 41.0) };
                                let h = Hit::Button(id, *n);
                                DropDown::new(vec![(String::new(), label)], "").draw(rt, r, &f.tile, acc, pill, hov.as_ref() == Some(&h));
                                self.spots.push((vis(r), h));
                            }
                        }
                        y += 119.6;
                    }
                    Block::City(city) => { // the weather's place: a text box, saved on Enter or on leaving it (render.js #o-city onchange)
                        y += 10.0; // (#o-weather's input: margin-top 10)
                        let r = rect(x0, y, cw, 42.4);
                        if !self.city_on && self.city.value != *city { self.city.set(city); }
                        if seen(r) {
                            self.city.draw(rt, r, &f.body, acc, self.city_on.then_some(caret));
                            self.spots.push((vis(r), Hit::City));
                        }
                        y += 42.4;
                    }
                }
            }
        }
        if let Some((r, why)) = tip { crate::ncontrols::tip(rt, r, body, why, &f.p); }
        if !any { if let Some(l) = gfx::line(&f.p, "No setting matches that.", cw, lu(18.85), 0.0) { gfx::text(rt, &l, x0, y, gfx::c_dim()); } }
        self.scroll_max = (y + at - top - (body.bottom - body.top) + 2.0).max(0.0);
        if self.scroll > self.scroll_max { self.scroll = self.scroll_max; out.push(Action::Redraw); } // (this frame was drawn at the old spot)
        unsafe { rt.PopAxisAlignedClip(); }
        if self.scroll_max > 0.0 { // its thin scrollbar
            let bh = body.bottom - body.top; let th = (bh * bh / (bh + self.scroll_max)).max(18.0);
            let ty2 = body.top + (at / self.scroll_max).clamp(0.0, 1.0) * (bh - th);
            gfx::fill(rt, rect(body.right - 6.0, ty2, 6.0, th), 3.0, hex("#ffffff24", 1.0));
        }
        out
    }
    // a choice or button (.pill): lit = the chosen one (accent, bold); hovered: the accent edge (base.css button:hover)
    #[allow(clippy::too_many_arguments)]
    fn pill(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, rad: f32, label: &str, lit: bool, hover: bool, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), f: &Fonts) {
        let t = crate::anim::to(crate::anim::here("pick", &r), if lit { 1.0 } else { 0.0 }, 0.18); // (picked: the accent fades in over it; anim.rs)
        if t >= 1.0 { gfx::fill(rt, r, rad, acc); }
        else { gfx::fill(rt, r, rad, if hover { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, r, rad, if hover { acc } else { pill.1 }); if t > 0.0 { gfx::fill(rt, r, rad, D2D1_COLOR_F { a: acc.a * t, ..acc }); } }
        let font = if lit { &f.body_b } else { &f.body };
        let w = r.right - r.left;
        if let Some(l) = gfx::line(font, label, w - 20.0, lu(22.4), 0.0) { gfx::text(rt, &l, r.left + ((w - l.width) / 2.0).max(10.0), r.top + (r.bottom - r.top - lu(22.4)) / 2.0, if t > 0.5 { crate::nsetup::on_accent(acc) } else { gfx::c_text() }); }   // (dark on a light accent)
    }
    fn icon(&mut self, rt: &ID2D1RenderTarget, id: &str, out: &mut Vec<Action>) -> Option<ID2D1Bitmap> {
        self.icons.get(rt, id, Some((40, 40)), 2.0, out, || Action::Ask(format!("s:set:icon:{id}"), id.strip_prefix("barpin").map_or(format!("/icons/{id}.png"), |i| format!("/pinicon/{i}")), false))
    }
    fn hover(&self) -> Option<Hit> { let (x, y) = self.mouse?; self.spots.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|s| s.1.clone()) }
    pub fn hand_cursor(&self) -> bool { self.hover().is_some_and(|h| !matches!(h, Hit::Query | Hit::City | Hit::Why(_))) }
    pub fn over(&self) -> bool { self.hover().is_some() }

    // ---- the mouse and the keys ----
    pub fn wheel(&mut self, dy: f32) -> Vec<Action> { let to = (self.scroll - dy).clamp(0.0, self.scroll_max); if to != self.scroll { crate::anim::nudge("settings.scroll", self.scroll - to); self.scroll = to; return vec![Action::Redraw]; } vec![] }
    pub fn press(&mut self) {
        self.down = self.hover();
        if self.down != Some(Hit::City) { let a = self.city_done(); self.later.extend(a); } // (pressed anywhere else, in the panel or out: the place is saved)
        match (&self.down, self.mouse) {
            (Some(Hit::Query), Some((x, y))) => { self.q_on = true; self.q.on_mouse(Mouse::Down, x, y, false); }
            (Some(Hit::City), Some((x, y))) => { if !self.city_on { self.city_was = self.city.value.clone(); } self.city_on = true; self.q_on = false; self.city.on_mouse(Mouse::Down, x, y, false); }
            _ => {}
        }
    }
    // the mouse moved: dragging across the search box (or the place's box) selects
    pub fn drag(&mut self) -> bool {
        match self.mouse { Some((x, y)) if self.q.dragging() => self.q.on_mouse(Mouse::Drag, x, y, false) != Did::No, Some((x, y)) if self.city.dragging() => self.city.on_mouse(Mouse::Drag, x, y, false) != Did::No, _ => false }
    }
    // true when what the mouse is over changed since the last move (a move over the same thing needs no redraw)
    pub fn moved(&mut self) -> bool { let h = self.hover(); let c = h != self.last_hv; self.last_hv = h; c }
    pub fn mouse_up(&mut self) {
        self.q.on_mouse(Mouse::Up, 0.0, 0.0, false); self.city.on_mouse(Mouse::Up, 0.0, 0.0, false); }
    // a click on one of its own things (press and release on it); what it changes is saved at once
    pub fn release(&mut self, s: &J) -> Vec<Action> {
        let at = self.hover(); let down = self.down.take();
        self.mouse_up();
        if at != down { return vec![]; }
        let Some(at) = at else { return vec![] };
        self.q_on = matches!(at, Hit::Query);
        // a list in the settings with `v` taken out, or put in
        let flip = |key: &str, v: &str| { let mut l: Vec<String> = s.get(key).arr().iter().map(|x| x.str().to_string()).collect(); if l.iter().any(|x| x == v) { l.retain(|x| x != v); } else { l.push(v.to_string()); } J::Arr(l.into_iter().map(J::Str).collect()) };
        let save = |key: &str, v: J| vec![Action::Send("settings".into(), "/settings".into(), format!("{{{}:{}}}", crate::json_text(key), v.js())), Action::Redraw];
        match at {
            Hit::Query | Hit::City => vec![Action::Redraw],
            Hit::Why(why) => vec![Action::Toast(why.into())],
            Hit::Tab(n) => { self.tab = n; self.scroll = 0.0; vec![Action::Redraw] }
            Hit::Pick(g, v) => match g {
                "custfind" => vec![Action::Home(format!("customize:{v}"))],
                "clock" => save("clock24", J::Bool(v == "24")),
                "unit" => save("weatherUnit", J::Str(v)),
                "widgets" => save("widgets", flip("widgets", &v)),
                "statlines" => save("statLines", flip("statLines", &v)),
                "sections" => save("hiddenSections", flip("hiddenSections", &v)),
                "barauto" => save("barAuto", flip("barAuto", &v)),
                "gameclose" => save("gameClose", flip("gameClose", &v)),
                "baralign" => if (v == "left") == s.get("barOff").has_str("centre") { vec![] } else { save("barOff", flip("barOff", "centre")) },
                _ => vec![],
            },
            Hit::Show(3, _) => vec![],
            // a taskbar pin: moved or taken away by the hub, as dragging and "Unpin from taskbar" do on the bar itself
            Hit::Up(3, i) | Hit::Down(3, i) => {
                let j = if matches!(at, Hit::Up(..)) { i.wrapping_sub(1) } else { i + 1 };
                if j >= self.pins.len() { return vec![]; }
                vec![Action::Ask("s:set:pinsdone".into(), format!("/barpin/move?from={i}&to={j}"), true)]
            }
            Hit::Remove(3, i) => { if i < self.pins.len() { self.pins.remove(i); self.icons.drop_prefix("barpin"); } // (the list as the hub will have it: a quick second click is then the row it shows)
                vec![Action::Ask("s:set:pinsdone".into(), format!("/barpin/remove/{i}"), true)] }
            Hit::Show(g, i) => { let Some(t) = self.tiles(s, g).get(i).cloned() else { return vec![] }; save("hidden", flip("hidden", &t.0)) }
            Hit::Up(g, i) | Hit::Down(g, i) => { // (settings.js move: the group's order, the two swapped, put after the other ids)
                let list = self.tiles(s, g);
                let j = if matches!(at, Hit::Up(..)) { i as isize - 1 } else { i as isize + 1 };
                if j < 0 || j as usize >= list.len() { return vec![]; }
                let mut ids: Vec<String> = list.iter().map(|t| t.0.clone()).collect();
                ids.swap(i, j as usize);
                let mut order: Vec<J> = s.get("order").arr().iter().filter(|o| !ids.iter().any(|x| x == o.str())).cloned().collect();
                order.extend(ids.into_iter().map(J::Str));
                save("order", J::Arr(order))
            }
            Hit::Remove(g, i) => {
                let Some(t) = self.tiles(s, g).get(i).cloned() else { return vec![] };
                let path = match g { 0 => "/unpin/", 1 => "/game/remove/", _ => "/folder/remove/" };
                vec![Action::Ask("settings".into(), format!("{path}{}", t.0), true)]
            }
            Hit::Switch(kind, v) => match kind {
                "startup" => vec![Action::Ask("s:set:startup".into(), format!("/startup/{}", if self.prefs.get("startup").truthy() { "off" } else { "on" }), true)],
                "updates" => save("updateCheck", J::Bool(!s.get("updateCheck").truthy())),
                "bar" if BAR_OFF.iter().any(|b| b.0 == v) => save("barOff", flip("barOff", &v)),
                _ => save("extras", flip("extras", &v)),
            },
            Hit::Button(b, n) => match b {
                "addapp" => vec![Action::AppsTab],
                "update" => vec![Action::Ask("s:set:sent".into(), "/update/open".into(), true), Action::Opened("Opening the download page\u{2026}".into())],
                "addfolder" => vec![Action::Toast("Pick a folder in the window that opens\u{2026}".into()), Action::Ask("settings".into(), "/folder/add".into(), true)],
                "setup" => vec![Action::Home("setup".into())],
                "addgame" => { // your games whose tile is their own program, then the programs open now; none that has a profile already
                    self.profs = crate::profiles::saved(s);
                    let mut list: Vec<(String, String)> = self.prefs.get("games").arr().iter().map(|g| (g.get("name").str().to_string(), g.get("exe").str().to_string()))
                        .chain(self.running.iter().map(|r| (r.clone(), format!("{}.exe", r.to_lowercase())))).filter(|g| g.1.len() > 4 && self.profs.get(&g.1) == &J::Null).collect();
                    let mut seen: Vec<String> = vec![];
                    list.retain(|g| { let new = !seen.contains(&g.1); seen.push(g.1.clone()); new });
                    if list.is_empty() { return vec![Action::Toast("Start the game first, then add it here".into())]; }
                    self.menu = list;
                    vec![Action::Menu("s:set:prof:add:".into(), self.menu.iter().map(|(name, exe)| format!("@- {name}  \u{b7}  {exe}")).collect())]
                }
                "pdel" | "pbar" | "pkey" | "pclose" => {
                    self.profs = crate::profiles::saved(s);
                    let Some((exe, p)) = (match &self.profs { J::Obj(l) => l.get(n).cloned(), _ => None }) else { return vec![] };
                    let tick = |on: bool, l: &str| format!("{}@- {l}", if on { "\u{2713} " } else { "" });
                    let lines = |v: &str, list: &[(&str, &str)]| list.iter().map(|(id, l)| tick(*id == v, l)).collect::<Vec<_>>();
                    match b {
                        "pdel" => self.prof_save(&exe, None),
                        "pbar" => vec![Action::Menu(format!("s:set:prof:bar:{exe}"), lines(if ["windows", "none"].contains(&p.get("bar").str()) { p.get("bar").str() } else { "duskscape" },
                            &[("duskscape", "duskscape.'s taskbar, hidden while the game fills the screen"), ("windows", "Windows' own taskbar while the game runs"), ("none", "No taskbar while the game runs")]))],
                        "pkey" => vec![Action::Menu(format!("s:set:prof:key:{exe}"), lines(if p.get("winkey").str() == "off" { "off" } else { "default" },
                            &[("default", "Opens duskscape. search over the game"), ("off", "Off the whole time the game runs")]))],
                        _ => { // the list for every game, then this game's own and the programs open now
                            let mut v: Vec<String> = p.get("close").arr().iter().map(|x| x.str().to_string()).chain(self.running.iter().cloned()).collect();
                            v.sort_by_key(|a| a.to_lowercase()); v.dedup();
                            let lines = std::iter::once(tick(p.get("closeGlobal") != &J::Bool(false), "The Game mode list (closes for every game)")).chain(v.iter().map(|x| tick(p.get("close").has_str(x), x))).collect();
                            self.menu = v.into_iter().map(|x| (x, String::new())).collect();
                            vec![Action::Menu(format!("s:set:prof:close:{exe}"), lines)]
                        }
                    }
                }
                "tool" => {
                    let t = self.prefs.get("tools").at(n);
                    vec![Action::Ask(format!("s:opened:{}", t.get("name").str()), format!("/go/{}", t.get("id").str()), true), Action::Opened(format!("Opening {}\u{2026}", t.get("name").str()))]
                }
                "organized" => vec![Action::Ask("s:opened:the Organized folder".into(), "/go/f-organized".into(), true), Action::Opened("Opening Organized folder\u{2026}".into())],
                "scan" => { let dd = &self.roots[n]; let label = dd.items.get(dd.chosen).map_or("", |i| i.1.as_str()); vec![Action::Home(format!("scan:{}:{}:{label}", if n == 0 { "big" } else { "dupes" }, dd.value()))] }
                "scanpick" => vec![Action::Menu(format!("s:set:root:{n}"), self.roots[n].labels())],
                "backup" => vec![Action::Dialog("backup".into(), String::new())],
                "restore" => match gfx::confirm(&mut self.restore_sure, (), 3.0) { 0 => vec![], 1 => vec![Action::Redraw], _ => vec![Action::Dialog("restore".into(), String::new())] },
                "resetpins" => match gfx::confirm(&mut self.pins_sure, (), 3.0) { 0 => vec![], 1 => vec![Action::Redraw], _ => vec![Action::Send("settings".into(), "/settings".into(), "{\"barPinsReset\":true}".into()), Action::Toast("Windows' own pins again".into())] },
                "reset" => match gfx::confirm(&mut self.reset_sure, (), 3.0) { 0 => vec![], 1 => vec![Action::Redraw], _ => vec![Action::Send("settings".into(), "/settings".into(), "{\"reset\":true}".into()), Action::Toast("Back to default".into())] } // (asks twice, like restore)
                _ => vec![],
            },
        }
    }
    // a key: into its search box (Esc shuts the panel)
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool) -> Vec<Action> {
        if self.city_on { // (the place's box has the keys: Enter saves it, Esc saves it and shuts the panel)
            match key {
                "Enter" => return self.city_done(),
                "Escape" => { let mut a = self.city_done(); a.push(Action::Close { pin: true }); return a; }
                _ => return if self.city.on_key(key, ctrl, shift) != Did::No { vec![Action::Redraw] } else { vec![] },
            }
        }
        if key == "Escape" { return vec![Action::Close { pin: true }]; }
        self.q_on = true;
        match self.q.on_key(key, ctrl, shift) { Did::No => vec![], Did::Redraw => vec![Action::Redraw], Did::Changed => { self.scroll = 0.0; vec![Action::Redraw] } }
    }
    // typed text (letters, the IME's words): into its search box
    // the panel is shut some other way than a click beside it: the place being typed is kept too
    pub fn leave(&mut self) -> Vec<Action> { let mut a = self.city_done(); a.extend(self.take_later()); a }
    pub fn take_later(&mut self) -> Vec<Action> { std::mem::take(&mut self.later) }
    pub fn typed(&mut self, t: &str) -> Vec<Action> {
        if self.city_on { self.city.on_char(t); return vec![Action::Redraw]; }
        self.q_on = true; if self.q.on_char(t) == Did::Changed { self.scroll = 0.0; } vec![Action::Redraw] }
}

// °C or °F when none was picked: as the page decides it (extras.js weatherUnit), from the language Windows is set to
pub fn default_unit() -> &'static str {
    #[link(name = "kernel32")] extern "system" { fn GetUserDefaultLocaleName(buf: *mut u16, n: i32) -> i32; }
    let mut b = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), 85) };
    let name = String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    if ["en-US", "en-LR", "en-MM"].contains(&name.as_str()) { "f" } else { "c" }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_removed_folder_does_not_move_the_scan_pick() {
        let mut s = Settings::new();
        let read = |s: &mut Settings, l: &str| { s.on_net("roots", l.as_bytes().to_vec()); (s.roots[0].value().to_string(), s.roots[1].value().to_string()) };
        read(&mut s, r#"[{"name":"Downloads"},{"name":"Mine"},{"name":"Other"}]"#);
        s.roots[0].pick(2); s.roots[1].pick(3);
        assert_eq!(read(&mut s, r#"[{"name":"Downloads"},{"name":"Other"}]"#), ("1".into(), "1".into()));   // still Other
        assert_eq!(read(&mut s, r#"[{"name":"Downloads"}]"#), ("0".into(), "pc".into()));   // gone: the first
    }
    // a game profile's menus save the line that was picked: each opened by its button, its lines read, one picked by its number
    #[test]
    fn a_profile_menu_saves_the_line_picked() {
        let mut p = Settings::new(); p.mouse = Some((5.0, 5.0));
        p.running = vec!["Discord".into(), "Zed".into()]; p.prefs = J::parse(r#"{"games":[{"name":"Alpha","exe":"alpha.exe"},{"name":"Beta","exe":"beta.exe"}]}"#);
        let s = J::parse(r#"{"gameProfiles":{"other.exe":{"bar":"none"},"alpha.exe":{"name":"Alpha","bar":"duskscape","winkey":"default","close":["Spotify"],"closeGlobal":true}}}"#);
        // (the line picked is found by its words, as a person would; what is saved for that program comes back)
        let mut pick = |button: &'static str, n: usize, words: &str, exe: &str| {
            p.spots = vec![(rect(0.0, 0.0, 10.0, 10.0), Hit::Button(button, n))]; p.press();
            let a = p.release(&s); let Some(Action::Menu(what, lines)) = a.first() else { panic!("{button}: no menu") };
            let line = lines.iter().position(|l| l.contains(words)).unwrap_or_else(|| panic!("{button}: no line with {words}"));
            let a = p.on_net(what.strip_prefix("s:set:").unwrap(), line.to_string().into_bytes());
            let Some(Action::Send(_, _, body)) = a.first() else { panic!("{button}: nothing saved") };
            let all = J::parse(body).get("gameProfiles").clone(); assert_eq!(all.get("other.exe").js(), r#"{"bar":"none"}"#); all.get(exe).clone()
        };
        for (words, v) in [("duskscape.'s taskbar", "duskscape"), ("Windows' own", "windows"), ("No taskbar", "none")] { assert_eq!(pick("pbar", 1, words, "alpha.exe").get("bar").str(), v); }
        for (words, v) in [("Opens duskscape. search", "default"), ("Off the whole time", "off")] { assert_eq!(pick("pkey", 1, words, "alpha.exe").get("winkey").str(), v); }
        let q = pick("pclose", 1, "The Game mode list", "alpha.exe"); assert_eq!((q.get("closeGlobal"), q.get("close").js().as_str()), (&J::Bool(false), r#"["Spotify"]"#));
        assert_eq!(pick("pclose", 1, "Zed", "alpha.exe").get("close").js(), r#"["Spotify","Zed"]"#); assert_eq!(pick("pclose", 1, "Spotify", "alpha.exe").get("close").js(), "[]");
        let q = pick("addgame", 0, "Beta", "beta.exe"); assert_eq!((q.get("name").str(), q.get("bar").str()), ("Beta", "duskscape"));
    }
}
