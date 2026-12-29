// ---- the parts of the Settings page that are more than a row (ncustom.rs draws the page and its plain rows): lists of apps, games, folders
// and pins, the widgets and the weather's place, game profiles, the sort tools and the file scans ----
// Each is drawn by `part` inside one of the page's cards. Changes are saved through the hub (POST /settings with only what
// changed; it answers with the settings, which the native Home takes as its own). The setup and the scans are the native Home's (Action::Home).
use crate::gfx::{self, hex, rect, rgba, Font};
use crate::json::J;
use crate::ncontrols::{Did, DropDown, Mouse, TextField};
use crate::nsearch::Action;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget};

const FOLDER: &str = "M3 6a2 2 0 0 1 2-2h4.6l2 2H19a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z";   // (core.js ICON.folder)
const GROUPS: [&str; 5] = ["apps", "games", "folders", "", "files"]; // (3 is the taskbar's pins, which are not in the prefs)

#[derive(Clone, PartialEq)]
enum Hit { Pick(&'static str, String), Show(usize, usize), Up(usize, usize), Down(usize, usize), Remove(usize, usize), Button(&'static str, usize), City }
enum Block {
    P(&'static str),
    Picks(&'static str, Vec<(String, String, bool)>),        // a row of choices (value, label, lit), wrapping
    Tiles(usize),                                             // a group's tiles: show / hide, up, down, remove
    Wide(&'static str, String),                               // a full-width button
    Tools, Scan(usize), City(String),
    Profile(usize, String, J),                                // a game's profile: its place in the list, its program, its picks
}
// a new game profile's picks: nothing special until changed
const PROFILE_NEW: &str = r#"{"bar":"duskscape","winkey":"default","close":[],"closeGlobal":true}"#;
struct Fonts { body: Font, body_b: Font, p: Font, b: Font, small: Font, tile: Font, ts: Font, ts_b: Font }
use crate::gfx::lu;

pub struct Settings {
    prefs: J, prefs_key: String, running: Vec<String>,
    pins: Vec<String>, pins_key: String,   // the taskbar's pinned apps in their order (the hub's /taskpins), and the settings they were read for
    profs: J, menu: Vec<(String, String)>,   // the game profiles when a menu of theirs was opened, and that menu's lines (a name, and for "Add a game" its program)
    fonts: Option<Fonts>, icons: gfx::IconCache,
    spots: Vec<(D2D_RECT_F, Hit)>, pub mouse: Option<(f32, f32)>, down: Option<Hit>,
    roots: [DropDown; 2],              // the folder each scan looks in (the hub's /scan/roots; duplicates also "Whole PC")
    pub city: TextField, pub city_on: bool, city_was: String, later: Vec<Action>, restore_sure: Option<((), Instant)>, reset_sure: Option<((), Instant)>, pins_sure: Option<((), Instant)>, last_hv: Option<Hit>, // the weather's place being typed; its save, made on a press elsewhere (sent with the next frame)
}
impl Settings {
    pub fn new() -> Settings {
        let mut city = TextField::new("Your town or city"); city.max = 60;
        Settings { prefs: J::Null, prefs_key: String::new(), running: vec![], pins: vec![], pins_key: String::new(), profs: J::Null, menu: vec![],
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
    // the page opened: the tiles and the open programs read again
    pub fn show(&mut self) -> Vec<Action> {
        self.restore_sure = None; self.reset_sure = None; self.pins_sure = None;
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
    // did Windows say duskscape. starts with it?
    pub fn startup(&self) -> bool { self.prefs.get("startup").truthy() }
    // is this button waiting for its second click?
    pub fn sure(&self, b: &str) -> bool { match b { "restore" => self.restore_sure.is_some(), "reset" => self.reset_sure.is_some(), "resetpins" => self.pins_sure.is_some(), _ => false } }
    // a second click did not come in time: true when it has to be drawn again
    pub fn tick(&mut self) -> bool { let mut late = false; for s in [&mut self.restore_sure, &mut self.reset_sure, &mut self.pins_sure] { if s.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() >= 3.0) { *s = None; late = true; } } late }
    // ---- what a part shows ----
    fn blocks(&self, id: &str, s: &J) -> Vec<Block> {
        let has = |k: &str, v: &str| s.get(k).has_str(v);
        let picks = |list: &[(&str, &str)], on: &dyn Fn(&str) -> bool| list.iter().map(|(v, l)| (v.to_string(), l.to_string(), on(v))).collect::<Vec<_>>();
        match id {
            "widgets" => {
                let panels = crate::nhome::panels(s);
                let mut w = vec![if panels { Block::P("The Edge and Picture layouts have no widgets. Weather, to-do and calendar can be added in Edit look.") } else { Block::Picks("widgets", picks(&[("weather", "Weather"), ("todo", "To-do"), ("calendar", "Calendar"), ("stats", "PC stats")], &|v| has("widgets", v))) }];
                if !panels && has("widgets", "stats") { w.push(Block::P("In PC stats")); w.push(Block::Picks("statlines", picks(&[("net", "Network"), ("gpu", "GPU"), ("cores", "CPU cores"), ("disk", "Disk"), ("uptime", "Uptime"), ("battery", "Battery")], &|v| has("statLines", v)))); }
                if has("widgets", "weather") || s.get("decor").arr().iter().any(|d| d.get("t").str() == "weather") {
                    w.push(Block::P("Weather for (looked up online)"));
                    w.push(Block::City(s.get("weatherCity").str().to_string()));
                    let unit = if s.get("weatherUnit").str().is_empty() { default_unit() } else { s.get("weatherUnit").str() }.to_string();
                    w.push(Block::Picks("unit", picks(&[("c", "\u{b0}C"), ("f", "\u{b0}F")], &|v| v == unit)));
                }
                if s.get("layout").str() == "blank" && !s.get("blankParts").has_str("widgets") { w.insert(0, Block::P("The Empty layout shows these once you add Widgets in Edit look, under Add, Whole part.")); } // (else the picks light up and nothing appears)
                w
            }
            // (layout Empty: Home ignores this list then; the other pages' music bar does not)
            "sections" => if s.get("layout").str() == "blank" { vec![Block::P("The Empty layout gets its parts in Edit look, under Add. This one is for the other pages."), Block::Picks("sections", picks(&[("music", "Music bar")], &|v| !has("hiddenSections", v)))] }
                else { vec![Block::P("Show on Home"), Block::Picks("sections", picks(if s.get("layout").str() == "picture" { &[("games", "Games"), ("music", "Music"), ("folders", "Folders"), ("files", "Files"), ("clock", "Clock"), ("cover", "Album cover"), ("apps", "Apps"), ("corner", "Bottom left corner")] } else if crate::nhome::panels(s) { &[("games", "Games"), ("music", "Music"), ("folders", "Folders"), ("files", "Files"), ("clock", "Clock"), ("cover", "Album cover"), ("apps", "Apps")] } else { &[("games", "Games"), ("music", "Music"), ("sound", "Sound"), ("folders", "Folders"), ("files", "Files"), ("clock", "Clock"), ("cover", "Album cover"), ("apps", "Apps")] }, &|v| !has("hiddenSections", v)))] },
            "apps" => vec![Block::Tiles(0), Block::Wide("addapp", "Add an app\u{2026}".into())],
            "games" => vec![Block::Tiles(1)],
            "folders" => vec![Block::P("The first one is the button at the bottom of Home."), Block::Tiles(2), Block::Wide("addfolder", "Add a folder\u{2026}".into())],
            "files" => if s.get("files").arr().is_empty() { vec![Block::P("Nothing here yet. Add files or folders below, or bring over your old desktop in Settings > Home."), Block::Wide("homefile", "Add a file\u{2026}".into()), Block::Wide("homedir", "Add a folder\u{2026}".into())] }
                else { vec![Block::P("Files and folders on Home. Removing one here never deletes the real file."), Block::Tiles(4), Block::Wide("homefile", "Add a file\u{2026}".into()), Block::Wide("homedir", "Add a folder\u{2026}".into())] },
            "barauto" => vec![Block::P("Hide the taskbar only on these pages"), Block::Picks("barauto", self.prefs.get("pages").arr().iter().map(|p| (p.at(0).str().to_string(), p.at(1).str().to_string(), has("barAuto", p.at(0).str()))).collect())],
            "pins" => vec![Block::P("To pin an app, open it and right-click its icon on the taskbar."), Block::Tiles(3), Block::Wide("resetpins", if self.pins_sure.is_some() { "Click again to go back to Windows' pins" } else { "Use Windows' pins again" }.into())],
            "gameclose" => {
                let mut close: Vec<String> = s.get("gameClose").arr().iter().map(|n| n.str().to_string()).chain(self.running.iter().cloned()).collect();
                close.sort_by_key(|a| a.to_lowercase()); close.dedup();
                vec![Block::P("Close these while you play (open an app to see it here)"), Block::Picks("gameclose", close.iter().map(|n| (n.clone(), n.clone(), has("gameClose", n))).collect())]
            }
            "profiles" => {
                let mut v = vec![Block::P("What changes while one game runs. For games with anti-cheat, turn the Windows key off.")];
                let n = if let J::Obj(l) = crate::profiles::saved(s) { let n = l.len(); v.extend(l.into_iter().enumerate().map(|(n, (exe, p))| Block::Profile(n, exe, p))); n } else { 0 };
                if n >= 40 { v.push(Block::P("That's the most it can keep (40). Remove one to add another.")); } // (the hub keeps only 40)
                else { v.push(Block::Wide("addgame", "Add a game\u{2026} (start the game first)".into())); }
                v
            }
            "sort" => vec![Block::P("Moves loose files from Downloads, Desktop and Documents into your Organized folder. It shows you the list first."), Block::Tools, Block::Wide("organized", "Open the Organized folder".into())],
            "big" => vec![Block::P("Finds the 40 biggest files in a folder."), Block::Scan(0)],
            "dupes" => vec![Block::P("Finds files you have twice. Whole PC skips Windows, programs and games."), Block::Scan(1)],
            _ => vec![],
        }
    }
    // a group's tiles in their order (settings.js ordered): (id, name, shown, yours)
    fn tiles(&self, s: &J, g: usize) -> Vec<(String, String, bool, bool)> {
        if g == 3 { return self.pins.iter().enumerate().map(|(i, n)| (format!("barpin{i}"), n.clone(), true, true)).collect(); } // (the taskbar's pins: always shown, by place)
        let order = s.get("order").arr();
        let rank = |id: &str| order.iter().position(|o| o.str() == id).unwrap_or(1_000_000);
        let mut v: Vec<(String, String, bool, bool)> = self.prefs.get(GROUPS[g]).arr().iter().map(|a| { let id = a.get("id").str().to_string(); (id.clone(), a.get("name").str().to_string(), !s.get("hidden").has_str(&id), g == 4 || a.get("mine").truthy()) }).collect(); // (every file can be taken off Home)
        v.sort_by_key(|t| rank(&t.0)); // (stable: never moved keep their own order, after the moved ones)
        v
    }

    // ---- drawing ----
    // before a frame's parts: the lists read again where they changed, the clickable spots cleared
    pub fn begin(&mut self, s: &J, out: &mut Vec<Action>) {
        out.append(&mut self.later);
        self.spots.clear();
        // the tiles' list is read again when tiles were added or taken away (and the folders to scan: they go by their place in the hub's list)
        let key = format!("{}|{}|{}|{}", s.get("pinned").arr().len(), s.get("games").arr().len(), s.get("folders").arr().len(), s.get("files").arr().len());
        if key != self.prefs_key { if !self.prefs_key.is_empty() { out.push(Action::Ask("s:set:prefs".into(), "/prefs.json".into(), false)); out.push(Action::Ask("s:set:roots".into(), "/scan/roots".into(), false)); } self.prefs_key = key; }
        // the taskbar's pins are read at first, and again when they changed (here, or on the bar itself)
        let key = format!("{}{}{}", s.get("barPins").js(), s.get("barHidden").js(), s.get("barOrder").js());
        if key != self.pins_key { self.pins_key = key; out.push(Action::Ask("s:set:pins".into(), "/taskpins".into(), false)); }
        if gfx::fonts_stale("settings", self as *const Settings as isize) { self.fonts = None; } // (Edit look's "one font for everything"; each search panel has its own Settings)
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |w, sz| gfx::font(t, w, sz);
            let made = (|| Some(Fonts { body: f(400, 16.0)?, body_b: f(600, 16.0)?, p: f(400, 13.0)?, b: f(600, 14.0)?, small: f(400, 12.0)?, tile: f(400, 14.0)?, ts: f(400, 13.333)?, ts_b: f(600, 13.333)? }))();
            match made { Some(m) => self.fonts = Some(m), None => {} } // (no fonts: nothing drawn this frame, no crash)
        }
    }
    pub fn no_spots(&mut self) { self.spots.clear(); }
    // one part at x0, y0, `cw` wide, inside `body` (what is outside it is not drawn and takes no clicks); returns its height. `measure`: only that
    #[allow(clippy::too_many_arguments)]
    pub fn part(&mut self, rt: &ID2D1RenderTarget, id: &str, x0: f32, y0: f32, cw: f32, body: D2D_RECT_F, acc: D2D1_COLOR_F, s: &J, pill: (D2D1_COLOR_F, D2D1_COLOR_F), measure: bool, out: &mut Vec<Action>) -> f32 {
        if self.fonts.is_none() { return 0.0; }
        let body = if measure { rect(0.0, -90000.0, 0.0, 0.0) } else { body };
        let f = self.fonts.as_ref().unwrap() as *const Fonts;
        let f = unsafe { &*f };
        let hov = self.hover();
        let caret = self.city.blink();
        let (pbg, pedge) = pill;
        crate::anim::within(("settings", id)); // (a switch at the same spot in another part is another switch)
        let mut y = y0 - 8.0; // (each block starts 8 further down)
        let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(body.top), bottom: r.bottom.min(body.bottom), ..r };
        let seen = |r: D2D_RECT_F| r.bottom > body.top && r.top < body.bottom;
            for b in &self.blocks(id, s) {
                y += 8.0;
                match b {
                    Block::P(t) => { if let Some((l, n)) = gfx::lines(&f.p, t, cw, lu(18.85), 0.0, 6) { if seen(rect(x0, y, cw, n as f32 * lu(18.85))) { gfx::text(rt, &l, x0, y, gfx::c_dim()); } y += n as f32 * lu(18.85); } }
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
                        let list: Vec<_> = self.tiles(s, *g).into_iter().enumerate().collect();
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
                                    else if let Some(b) = self.icon(rt, id, out) { gfx::draw_smooth(rt, &b, rect(pr.left + 11.0, pr.top + 8.0, 20.0, 20.0), 1.0); }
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
        y - y0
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
    pub fn hand_cursor(&self) -> bool { self.hover().is_some_and(|h| h != Hit::City) }
    pub fn over(&self) -> bool { self.hover().is_some() }
    pub fn pressed(&self) -> bool { self.down.is_some() }

    // ---- the mouse and the keys ----
    pub fn press(&mut self) {
        self.down = self.hover();
        if self.down != Some(Hit::City) { let a = self.city_done(); self.later.extend(a); } // (pressed anywhere else, in the panel or out: the place is saved)
        match (&self.down, self.mouse) {
            (Some(Hit::City), Some((x, y))) => { if !self.city_on { self.city_was = self.city.value.clone(); } self.city_on = true; self.city.on_mouse(Mouse::Down, x, y, false); }
            _ => {}
        }
    }
    // the mouse moved: dragging across the place's box selects
    pub fn drag(&mut self) -> bool {
        match self.mouse { Some((x, y)) if self.city.dragging() => self.city.on_mouse(Mouse::Drag, x, y, false) != Did::No, _ => false }
    }
    // true when what the mouse is over changed since the last move (a move over the same thing needs no redraw)
    pub fn moved(&mut self) -> bool { let h = self.hover(); let c = h != self.last_hv; self.last_hv = h; c }
    pub fn mouse_up(&mut self) {
        self.city.on_mouse(Mouse::Up, 0.0, 0.0, false); }
    // a click on one of its own things (press and release on it); what it changes is saved at once
    pub fn release(&mut self, s: &J) -> Vec<Action> {
        let at = self.hover(); let down = self.down.take();
        self.mouse_up();
        if at != down { return vec![]; }
        let Some(at) = at else { return vec![] };
        // a list in the settings with `v` taken out, or put in
        let flip = |key: &str, v: &str| { let mut l: Vec<String> = s.get(key).arr().iter().map(|x| x.str().to_string()).collect(); if l.iter().any(|x| x == v) { l.retain(|x| x != v); } else { l.push(v.to_string()); } J::Arr(l.into_iter().map(J::Str).collect()) };
        let save = |key: &str, v: J| vec![Action::Send("settings".into(), "/settings".into(), format!("{{{}:{}}}", crate::json_text(key), v.js())), Action::Redraw];
        match at {
            Hit::City => vec![Action::Redraw],
            Hit::Pick(g, v) => match g {
                "unit" => save("weatherUnit", J::Str(v)),
                "widgets" => save("widgets", flip("widgets", &v)),
                "statlines" => save("statLines", flip("statLines", &v)),
                "sections" => save("hiddenSections", flip("hiddenSections", &v)),
                "barauto" => save("barAuto", flip("barAuto", &v)),
                "gameclose" => save("gameClose", flip("gameClose", &v)),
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
                let path = match g { 0 => "/unpin/", 1 => "/game/remove/", 4 => "/file/remove/", _ => "/folder/remove/" };
                vec![Action::Ask("settings".into(), format!("{path}{}", t.0), true)]
            }
            Hit::Button(b, n) => self.button(b, n, s),
        }
    }
    // one of its buttons (the page's own rows use some of them too: ncustom.rs)
    pub fn button(&mut self, b: &'static str, n: usize, s: &J) -> Vec<Action> {
            match b {
                "startup" => vec![Action::Ask("s:set:startup".into(), format!("/startup/{}", if self.startup() { "off" } else { "on" }), true)],
                "addapp" => vec![Action::AppsTab],
                "updatenow" => vec![Action::Ask("s:set:sent".into(), "/update/get".into(), true), Action::Opened("duskscape. closes and opens again when it's ready".into())],
                "update" => vec![Action::Ask("s:set:sent".into(), "/update/open".into(), true), Action::Opened("Opening the download page\u{2026}".into())],
                "addfolder" => vec![Action::Toast("Pick a folder in the window that opens\u{2026}".into()), Action::Ask("settings".into(), "/folder/add".into(), true)],
                "homefile" | "homedir" => vec![Action::Dialog(b.into(), String::new())],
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
            }
    }
    // a key while the place's box has them: Enter and Esc save it
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool) -> bool {
        if matches!(key, "Enter" | "Escape") { let a = self.city_done(); self.later.extend(a); return true; }
        self.city.on_key(key, ctrl, shift) != Did::No
    }
    pub fn typed(&mut self, t: &str) { self.city.on_char(t); }
    // the page is left, or something else pressed: the place being typed is kept
    pub fn leave(&mut self) -> Vec<Action> { let mut a = self.city_done(); a.extend(self.take_later()); a }
    pub fn take_later(&mut self) -> Vec<Action> { std::mem::take(&mut self.later) }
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
    // a file's tile always has its remove button, and it only asks for the tile to be taken off Home
    #[test]
    fn a_file_tile_is_removed_from_home_only() {
        let mut p = Settings::new(); p.mouse = Some((5.0, 5.0)); p.prefs = J::parse(r#"{"files":[{"id":"x1","name":"Notes"}]}"#);
        let s = J::parse("{}"); assert!(p.tiles(&s, 4)[0].3);
        p.spots = vec![(rect(0.0, 0.0, 10.0, 10.0), Hit::Remove(4, 0))]; p.press();
        assert!(matches!(p.release(&s).first(), Some(Action::Ask(_, path, true)) if path == "/file/remove/x1"));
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
