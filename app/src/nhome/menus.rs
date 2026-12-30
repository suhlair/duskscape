// ---- The main screen's right-click menus and pickers: their lines, and what each line does (a part of nhome.rs) ----
use super::*;

// the background's right-click menu: (its line, what it does). Windows' own menu (View, Sort by, Undo...) is the "more options" line, drawn in the same card (nshell.rs)
const DESK: [(&str, &str); 11] = [("@folder New folder", "folder"), ("-", ""), ("@desktop Display settings", "display"), ("@pencil Personalize", "personalize"), ("@terminal Open in Terminal", "terminal"), ("-", ""),
    ("@gear duskscape. settings", "custom"), ("@plus Add things (Edit look)", "edit"), ("@win >open\tShow more options", "win"), ("-", ""), ("Close duskscape.", "quit")];
// its lines; light: the background's brightness, for the slider (npop.rs draws a "@bright" line as one); vivid: how strong its colours are ("@vivid"). Both only on Home and the other monitors, whose own they are
pub fn desk(light: Option<f64>, vivid: Option<f64>) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = DESK.iter().map(|l| (l.0.to_string(), l.1.to_string())).collect();
    if let Some(n) = vivid { v.insert(6, (format!("@vivid {n}"), String::new())); }
    if let Some(n) = light { v.insert(6, (format!("@bright {n}"), String::new())); }
    v
}
// how bright the background of `page` (another monitor: "home") is drawn, 1 = as it is (homeLight: Home alone)
pub fn home_light(s: &J, page: &str) -> f32 { let n = s.get("homeLight").num() as f32; if page == "home" && n > 0.0 { n / 100.0 } else { 1.0 } }

// the last line of every menu that hides something: the way to have it back
fn what_shows() -> (String, String) { ("@gear Choose what Home shows".into(), "shows".into()) }
// Home's parts that a right-click hides: (its name in settings.hiddenSections, what it is called)
const PARTS: [(&str, &str); 10] = [("corner", "everything in this corner"), ("clock", "clock and date"), ("cover", "album cover"), ("music", "music player"), ("sound", "sound buttons"), ("apps", "all apps"), ("games", "all games"), ("folders", "folder button"), ("files", "all files"), ("widgets", "widget")];

// the parts hidden from Home that this layout has room for (Empty has none: it shows only what was added)
fn hidden_parts(s: &J) -> Vec<&'static (&'static str, &'static str)> {
    let no = match s.get("layout").str() { "blank" => return vec![], "picture" => &["sound"][..], _ if panels(s) => &["sound", "corner"], _ => &["corner"] };
    PARTS.iter().filter(|p| s.get("hiddenSections").has_str(p.0) && !no.contains(&p.0)).collect()
}

impl Home {
    // the right-click menu of a tile on Home, or of the part of it under the mouse; false: nothing there has one
    pub(super) fn tile_menu(&mut self, at: Option<Hit>, x: f32, y: f32) -> bool {
        let hide = |p: &str| (format!("@close Hide {}", PARTS.iter().find(|q| q.0 == p).map_or("", |q| q.1)), format!("hide:{p}"));
        let tile = match at { Some(Hit::App(i)) => Some(("apps", i)), Some(Hit::Game(i)) => Some(("games", i)), Some(Hit::File(i)) => Some(("files", i)), Some(Hit::Folder) => Some(("folders", 0)), _ => None };
        let sep = || ("-".to_string(), String::new());
        // (layout Picture: the clock, the date and the song at the bottom left; the panel at the top keeps its own unless the part itself is hidden)
        let corner = if at.is_none() && self.picture() && self.edge_home() { self.corner.iter().find(|c| x >= c.0.left && x < c.0.right && y >= c.0.top && y < c.0.bottom).map(|c| c.1) } else { None };
        if let Some(p) = corner { self.show_menu(Menu::Tile, vec![hide(p), hide("corner"), what_shows()]); return true; }
        let v = if let Some((list, i)) = tile {
            let id = self.home.get(list).at(i).get("id").str().to_string(); if id.is_empty() { return true; }
            let mut v = vec![("@open Open".to_string(), format!("open:{id}")), ("@folder Open file location".to_string(), format!("where:{id}")), sep()];
            if list != "folders" { v.push(("@close Hide from Home".into(), format!("tile:{id}"))); }
            v.push(hide(list)); v.push(what_shows()); v
        } else {
            let part = match at {
                Some(Hit::Out | Hit::Mic) => "sound".to_string(), Some(Hit::MoreFiles) => "files".into(),
                _ => { // (no click area of its own, as the clock: what was drawn there, from Edit look's list)
                    let on = |g: &[&str]| self.editor.spots.iter().any(|s| g.contains(&s.group) && x >= s.r.left && x < s.r.right && y >= s.r.top && y < s.r.bottom);
                    if on(&["bigclock", "bigdate"]) { "clock".into() } else if on(&["widget"]) { "widgets".into() } else if at.is_none() || matches!(at, Some(Hit::Widget(_))) { return false } else { return true }
                }
            };
            if part == "widgets" { vec![("@close Hide the widgets".into(), "hide:widgets".into()), what_shows()] } else { vec![hide(&part), what_shows()] }
        };
        self.show_menu(Menu::Tile, v); true
    }
    // a line of it picked. Hidden things are only left out of Home: the program, the file or the widget itself stays
    pub(super) fn tile_pick(&mut self, what: &str, x: &str) {
        let name = |me: &Home| ["apps", "games", "files", "folders"].iter().find_map(|l| me.home.get(l).arr().iter().find(|a| a.get("id").str() == x).map(|a| a.get("name").str().to_string())).unwrap_or_default();
        let with = |l: &J, x: &str| J::Arr(l.arr().iter().filter(|v| v.str() != x).cloned().chain(std::iter::once(J::s(x))).collect());
        let (key, list, say) = match what {
            "open" | "where" => {
                let n = name(self); net::ask(&self.proxy, ID, &format!("opened:{n}"), format!("/{}/{}", if what == "open" { "go" } else { "where" }, net::enc(x)), true, 0);
                self.toast = Some((if what == "open" { format!("Opening {n}\u{2026}") } else { "Opening the folder".into() }, Instant::now())); return self.window.request_redraw();
            }
            "shows" => return self.open_settings("home"),
            "show" => return self.put_back("hiddenSections", J::Arr(self.s.get("hiddenSections").arr().iter().filter(|v| v.str() != x).cloned().collect())),
            "tile" => ("hidden", with(self.s.get("hidden"), x), format!("{} is hidden. Click here to undo (later: Settings > Home)", name(self))),
            _ if x == "widgets" && !self.bare() => ("widgets", J::Arr(vec![]), "Hidden. Click here to undo (later: Settings > Home)".into()),
            _ if self.bare() => ("blankParts", J::Arr(self.s.get("blankParts").arr().iter().filter(|v| v.str() != x).cloned().collect()), "Hidden. Click here to undo (later: Edit look > Add)".into()),
            _ => ("hiddenSections", with(self.s.get("hiddenSections"), x), "Hidden. Click here to undo, or right-click the background later".into()),
        };
        let (now, was) = (Instant::now(), J::Arr(self.s.get(key).arr().to_vec()));
        self.fade.ask(0.25); self.run_search(vec![crate::npages::save(&[(key, list)])]);
        self.toast = Some((say, now)); self.undo = Some((now, key, was)); self.window.request_redraw();
    }
    // something hidden is on Home again: that setting as it should be now
    pub(super) fn put_back(&mut self, key: &'static str, list: J) {
        self.fade.ask(0.25); self.run_search(vec![crate::npages::save(&[(key, list)]), crate::nsearch::Action::Toast("Back on Home".into())]);
    }
    pub(super) fn desk_lines(&self, sliders: bool) -> Vec<(String, String)> { let n = self.s.get(crate::nwall::vivid_key(&self.s)).num(); let mut v = desk(sliders.then(|| (home_light(&self.s, "home") * 100.0).round() as f64), sliders.then_some(if n > 0.0 { n } else { 100.0 })); if self.page != "home" { v.splice(0..0, [("@home Back to Home".into(), "home".into()), ("-".into(), String::new())]); } else { match &hidden_parts(&self.s)[..] { [] => {} [p] => v.insert(0, (format!("@plus Show again: {}", p.1.replace("this corner", "the bottom left corner")), format!("show:{}", p.0))), l => v.insert(0, (format!("@win >plus\tShow again: {} hidden parts", l.len()), "shows".into())) } } v }
    // Windows' own colour, file or folder picker (ncontrols.rs), on a thread of its own; what was picked comes back as an answer
    pub(super) fn pick_dialog(&self, kind: String, cur: String) {
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let send = |what: &str, b: Vec<u8>| { let _ = proxy.send_event(Msg::Net(ID, what.to_string(), b)); };
            let picked = match kind.split_once(':') { // (any page's: "color:WHAT", "file:WHAT", "folder:WHAT", answered to WHAT)
                Some(("color", w)) => Some((w, crate::ncontrols::pick_color(&cur))),
                Some(("file", w)) => Some((w, crate::ncontrols::pick_file(&cur, "Choose a file"))),
                Some(("folder", w)) => Some((w, crate::ncontrols::pick_folder(&cur, "Choose a folder"))),
                _ => None,
            };
            if let Some((what, p)) = picked { if let Some(p) = p { match crate::neditor::Editor::take_file(what, p) { Ok(b) => send(what, b), Err(why) => send("p:toast", why.into()) } } return; }
            match kind.as_str() {
                "curown" => { // a folder with a cursor pack: the hub checks and copies its files
                    let Some(f) = crate::ncontrols::pick_folder("", "Choose the folder with the cursors") else { return };
                    match net::send("/cursors/own", true, &format!("{{\"p\":{}}}", crate::json_text(&f))) { Some(b) => send("p:cursors", b), None => send("p:toast", b"Couldn't change the mouse cursor".to_vec()) }
                }
                "accent" | "bg" | "barTint" => { if let Some(c) = crate::ncontrols::pick_color(&cur) { send(&format!("p:color:{kind}"), c.into_bytes()); } }
                "desktop" => { // Settings > Home > "Bring over my old desktop": the hub reads the desktop and adds what is missing (nothing real is touched)
                    let Some(b) = net::send("/desktop/import", true, "") else { return send("p:toast", b"Couldn't read your desktop".to_vec()) };
                    let n = J::parse(&String::from_utf8_lossy(&b)).get("imported").num() as usize;
                    send("settings", b); send("p:toast", if n == 0 { "Everything on your desktop is already on Home".into() } else { format!("Added {n} thing{} from your desktop to Home", if n == 1 { "" } else { "s" }) }.into_bytes());
                }
                "deskundo" => { // ...and its Undo: what it added goes, nothing else
                    let Some(b) = net::send("/desktop/undo", true, "") else { return send("p:toast", b"Couldn't undo that".to_vec()) };
                    let n = J::parse(&String::from_utf8_lossy(&b)).get("undone").num() as usize;
                    send("settings", b); send("p:toast", format!("Took {n} thing{} off Home. Your real files are untouched", if n == 1 { "" } else { "s" }).into_bytes());
                }
                "homefile" | "homedir" => { // Settings > Home > Files: any file or folder becomes a tile
                    let Some(f) = (if kind == "homefile" { crate::ncontrols::pick_file("All files\0*.*\0", "Add a file to Home") } else { crate::ncontrols::pick_folder("", "Add a folder to Home") }) else { return };
                    match net::send("/file/add", true, &format!("{{\"p\":{}}}", crate::json_text(&f))) { Some(b) => { send("settings", b); send("p:toast", b"It is on Home".to_vec()) } None => send("p:toast", b"Only files and folders on this PC's own drives can be added".to_vec()) }
                }
                "game" => { // Games page > "Add a game": Windows' file picker shown by duskscape. itself (the hub's own never came to the front), then the hub adds it
                    let Some(f) = crate::ncontrols::pick_file("Games and shortcuts\0*.exe;*.lnk;*.url\0All files\0*.*\0", "Add a game to duskscape.") else { return };
                    match net::send("/game/add", true, &format!("{{\"p\":{}}}", crate::json_text(&f))) { Some(b) => send("gamepick", b), None => send("p:toast", b"Could not add that game".to_vec()) }
                }
                "wallpaper" | "wallpaper2" => { // the background's picture, or the other monitors' own (Settings > Background > Other monitors)
                    let Some(f) = crate::ncontrols::pick_file("Pictures (PNG, JPG, WEBP)\0*.png;*.jpg;*.jpeg;*.webp\0", if kind == "wallpaper" { "Choose a picture" } else { "Choose a picture for the other monitors" }) else { return };
                    if std::fs::metadata(&f).is_ok_and(|m| m.len() >= 30 << 20) { return send("p:toast", b"That picture is too big (30 MB at most)".to_vec()); }
                    let r = crate::hub::util::read_max(&f, 30 << 20).and_then(|b| { let t = crate::hub::look::picture_type(&b).filter(|t| *t != "image/gif")?; net::send_bin(&format!("/{kind}"), t, &b) });
                    match r { Some(b) => send("settings", b), None => send("p:toast", b"Couldn't save that picture (disk full, or not really a PNG, JPG or WEBP)".to_vec()) }
                }
                "video" | "slides" | "video2" | "slides2" => { // a video, or a folder for the slideshow: only its path is saved (duskscape. reads the file where it is; nothing is copied)
                    let (key, p) = if kind.starts_with("video") { (if kind == "video" { "wallVideo" } else { "wallVideo2" }, crate::ncontrols::pick_file("Videos and GIFs (MP4, MOV, WMV, MKV, WEBM, AVI, GIF)\0*.mp4;*.m4v;*.mov;*.wmv;*.mkv;*.webm;*.avi;*.gif\0", "Choose a video or GIF")) } else { (if kind == "slides" { "slideDir" } else { "slideDir2" }, crate::ncontrols::pick_folder(&cur, "Choose a folder of pictures or videos")) };
                    let Some(p) = p else { return };
                    match net::send("/settings", true, &format!("{{\"{key}\":{}}}", crate::json_text(&p))) { Some(b) => send("settings", b), None => send("p:toast", b"Couldn't use that".to_vec()) }
                }
                "export" => { // the look as a .duskscapetheme file, where the person chooses (the hub writes the text, this saves it)
                    let Some(f) = crate::ncontrols::save_file("duskscape. theme\0*.duskscapetheme\0", "Export theme", "My duskscape theme.duskscapetheme") else { return };
                    let Some(text) = net::fetch("/theme/export", true) else { return send("p:toast", b"Couldn't save the theme there".to_vec()) };
                    let shot = home_shot(960); // (for whoever opens it)
                    let mut t = J::parse(&String::from_utf8_lossy(&text));
                    if let Some(b) = shot { t.put("shot", J::Obj(vec![("type".into(), J::Str("image/jpeg".into())), ("data".into(), J::Str(crate::hub::util::b64(&b)))])); }
                    let ok = std::fs::write(&f, t.pretty(2)).is_ok(); let left = if t.get("wallpaperNote").str().is_empty() { "" } else { ", but the background or some pictures were left out" };   // (the hub's note, inside the file: which and why)
                    send("p:toast", if ok { format!("Saved {}{left}", f.rsplit('\\').next().unwrap_or(&f)) } else { "Couldn't save the theme there".into() }.into_bytes());
                }
                "widgetsave" => { // things picked in Edit look as a .duskscapewidget file others can add (the hub writes the text, this saves it); its name is the file's
                    let Some(f) = crate::ncontrols::save_file("duskscape. widget\0*.duskscapewidget\0", "Export widget", "My widget.duskscapewidget") else { return };
                    let name = f.rsplit('\\').next().unwrap_or("").trim_end_matches(".duskscapewidget").to_string();
                    let j = net::send("/widget/export", true, &J::parse(&cur).set("name", J::Str(name)).js()).map(|b| J::parse(&String::from_utf8_lossy(&b))).unwrap_or(J::Null);
                    let ok = j.has("duskscapeWidget") && std::fs::write(&f, j.pretty(2)).is_ok();
                    send("p:toast", if ok { format!("Saved {}", f.rsplit('\\').next().unwrap_or(&f)) } else if !j.get("bad").str().is_empty() { format!("Couldn't export it: {}", j.get("bad").str()) } else { "Couldn't save the widget there".into() }.into_bytes());
                }
                "tweaksave" => { // which tweaks are on, as a small .duskscapetweaks file (cur: its text, from npages.rs)
                    let Some(f) = crate::ncontrols::save_file("duskscape. tweaks\0*.duskscapetweaks\0", "Save my tweaks", "My tweaks.duskscapetweaks") else { return };
                    send("p:toast", if std::fs::write(&f, &cur).is_ok() { format!("Saved {}", f.rsplit('\\').next().unwrap_or(&f)) } else { "Couldn't save the tweaks there".into() }.into_bytes());
                }
                "tweakload" => { // ...and one read back: the page lists what it would switch on, and waits for a yes
                    let Some(f) = crate::ncontrols::pick_file("duskscape. tweaks\0*.duskscapetweaks;*.perchtweaks\0", "Load tweaks") else { return };
                    match crate::hub::util::read_max(&f, 64 << 10) { Some(b) => send("p:twload", b), None => send("p:toast", b"Couldn't read that file".to_vec()) }
                }
                "backup" => { // everything that is yours as one .duskscapebackup file (the hub writes the text: hub\backup.rs)
                    let Some(f) = crate::ncontrols::save_file("duskscape. backup\0*.duskscapebackup\0", "Back up everything", "My duskscape.duskscapebackup") else { return };
                    let b = net::fetch("/backup", false).filter(|b| crate::hub::util::write_safe(&f, b)); // (an older backup stays until the new one is whole)
                    let left = b.as_ref().map_or(0, |b| String::from_utf8_lossy(&b[b.len().saturating_sub(40)..]).rsplit_once("\"leftOut\":").map_or(0, |t| t.1.trim_end_matches('}').parse::<usize>().unwrap_or(0)));   // (the last field, so 96 MB need not be read through)
                    let name = f.rsplit('\\').next().unwrap_or(&f);
                    send("p:toast", if left > 0 { format!("Saved {name}, but {left} file{} left out (too big, too many, damaged, or a theme's video)", if left == 1 { " was" } else { "s were" }) } else if b.is_some() { format!("Saved {name}") } else { "Couldn't save the backup there".into() }.into_bytes());
                }
                "restore" => { // a backup file: the hub checks every part, keeps what you have now aside, then replaces it
                    let Some(f) = crate::ncontrols::pick_file("duskscape. backup\0*.duskscapebackup;*.perchbackup\0", "Restore from a backup") else { return };
                    let Some(text) = crate::hub::util::read_max(&f, 96 << 20).filter(|b| b.len() < 96 << 20).map(|b| String::from_utf8_lossy(&b).into_owned()) else { return send("p:toast", b"Couldn't read that file (or it is over 96 MB)".to_vec()) };
                    let Some(b) = net::send("/backup/restore", true, &text) else { return send("p:toast", b"Couldn't reach duskscape.'s hub".to_vec()) };
                    let j = J::parse(&String::from_utf8_lossy(&b));
                    if !j.get("ok").truthy() { return send("p:toast", format!("Couldn't restore it: {}", j.get("bad").str()).into_bytes()); }
                    let left = j.get("skipped").num() as usize;
                    send("restored", if j.get("partial").truthy() { "Restored, but some files could not be written (is the disk full?)".into() } else if left > 0 { format!("Restored. {left} thing{} not on this PC {} left out", if left == 1 { "" } else { "s" }, if left == 1 { "was" } else { "were" }) } else { "Restored from the backup".into() }.into_bytes());
                }
                "layer" => { // a parallax layer: kept by the hub as Edit look's pictures are (data\decor), then added to the list (cur: the list now)
                    let Some(f) = crate::ncontrols::pick_file("Pictures with see-through parts (PNG, WEBP)\0*.png;*.webp\0", "Add a layer") else { return };
                    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 8 << 20) { return send("p:toast", b"That picture is too big (8 MB at most)".to_vec()); }
                    let file = crate::hub::util::read_max(&f, 8 << 20).and_then(|b| { let t = crate::hub::look::picture_type(&b).filter(|t| matches!(*t, "image/png" | "image/webp"))?; net::send_bin("/decor/picture", t, &b) }).map(|r| J::parse(&String::from_utf8_lossy(&r)).get("file").str().to_string()).filter(|f| !f.is_empty());
                    let Some(file) = file else { return send("p:toast", b"Couldn't save that picture (disk full, 60 pictures in use, or not really a PNG or WEBP)".to_vec()) };
                    let list = J::Arr(J::parse(&cur).arr().iter().cloned().chain(std::iter::once(J::Str(file))).collect());
                    match net::send("/settings", true, &format!("{{\"wallLayers\":{}}}", list.js())) { Some(b) => send("settings", b), None => send("p:toast", b"Couldn't add that layer".to_vec()) }
                }
                "psave" => { // the look on screen kept as a preset (Settings > Themes), with a small picture of it
                    let Some(b) = net::send("/preset/save", true, "") else { send("p:psaved", vec![]); return send("p:toast", b"Couldn't save your look".to_vec()) };
                    let j = J::parse(&String::from_utf8_lossy(&b));
                    if !j.get("bad").str().is_empty() { send("p:psaved", vec![]); return send("p:toast", format!("Couldn't save it: {}", j.get("bad").str()).into_bytes()); }
                    let (id, name) = j.get("presets").arr().last().map_or(Default::default(), |p| (p.get("id").str().to_string(), p.get("name").str().to_string()));
                    send("p:presets", b); send("p:toast", format!("Saved as {name}").into_bytes());
                    let shot = home_shot(480).unwrap_or_default(); // (a second duskscape. draws it: about 5 seconds, so after the look itself is safe and on the page)
                    if shot.is_empty() || net::send_bin(&format!("/preset/{id}/shot"), "image/jpeg", &shot).map_or(true, |b| !J::parse(&String::from_utf8_lossy(&b)).get("bad").str().is_empty()) { send("p:toast", format!("{name} is saved, but without its picture").into_bytes()); }
                    send("p:psaved", id.into_bytes());
                }
                "tuse" | "tundo" | "treset" | "puse" => { // the theme being looked at, used; the look from before themes, back (the hub kept both); duskscape.'s own look; or one of your presets (cur: its id)
                    let Some(b) = net::send(&match kind.as_str() { "tuse" => "/theme/use".into(), "tundo" => "/theme/undo".into(), "puse" => format!("/preset/{cur}/use"), _ => "/theme/reset".to_string() }, true, "") else { return send("p:toast", b"Couldn't reach duskscape.'s hub".to_vec()) };
                    let bad = J::parse(&String::from_utf8_lossy(&b)).get("bad").str().to_string();
                    if !bad.is_empty() { return send("p:toast", format!("Couldn't do that: {bad}").into_bytes()); }
                    send("settings", b.clone()); send(match kind.as_str() { "tuse" => "p:theme", "puse" => "p:pused", "tundo" => "p:undone", _ => "p:reset" }, b);
                }
                _ => { // a theme file (picked here, or "theme:PATH" from a double-click on one): the hub checks every value (look::clean_theme), then it is shown before it is used
                    let Some(f) = (match kind.strip_prefix("theme:") { Some(p) => Some(p.to_string()), None => crate::ncontrols::pick_file("duskscape. theme\0*.duskscapetheme;*.perchtheme;*.json\0", "Import theme") }) else { return };
                    let Some(text) = crate::hub::util::read_max(&f, 64 << 20).map(|b| String::from_utf8_lossy(&b).into_owned()) else { return send("p:toast", b"Couldn't read that file (or it is over 64 MB)".to_vec()) };
                    let Some(b) = net::send("/theme/check", true, &text) else { return send("p:toast", b"Couldn't reach duskscape.'s hub".to_vec()) };
                    let j = J::parse(&String::from_utf8_lossy(&b));
                    if !j.get("bad").str().is_empty() { return send("p:toast", format!("That theme can't be used: {}", j.get("bad").str()).into_bytes()); }
                    send("p:waiting", b); // (its screenshot: npages.rs asks for it)
                }
            }
        });
    }
    // ---- its menus ----
    pub(super) fn open_menu(&mut self, m: Menu) {
        self.list_menu(m);
        if matches!(m, Menu::Out | Menu::Mic) { self.load_sound(); } // (the devices are read now, not on every look change; this menu shows the last reading until the answer rebuilds it: list_menu)
    }
    pub(super) fn list_menu(&mut self, m: Menu) {
        let short = |d: &J| { let n = d.get("name").str(); let (a, b) = n.split_once(" - ").unwrap_or((n, "")); if b.is_empty() { a.to_string() } else { format!("{a}  \u{b7}  {b}") } };
        let lines: Vec<(String, String)> = match m {
            Menu::Power => { // Restart and Shut down ask once more (power.js)
                let sure = self.power_sure.as_ref().filter(|s| s.1.elapsed().as_secs_f32() < 3.0).map(|s| s.0.clone());
                [("lock", "Lock"), ("sleep", "Sleep"), ("restart", "Restart"), ("shutdown", "Shut down"), ("-", "-"), ("quit", "Close duskscape.")].iter()
                    .map(|(id, l)| (if sure.as_deref() == Some(*id) { format!("{l}? Click again") } else { l.to_string() }, id.to_string())).collect()
            }
            Menu::Out => self.outs.iter().map(|d| (format!("{}@speaker {}", if d.get("active").truthy() { "\u{2713} " } else { "" }, short(d)), d.get("id").str().to_string())).collect(),
            Menu::Mic => {
                let mut v: Vec<(String, String)> = self.mics.iter().map(|d| (format!("{}@mic {}", if d.get("active").truthy() { "\u{2713} " } else { "" }, short(d)), d.get("id").str().to_string())).collect();
                v.push(("-".into(), String::new()));
                v.push((if self.song.get("micMuted").truthy() { "Unmute mic".into() } else { "Mute mic".into() }, "\u{1}mute".into()));
                v
            }
            Menu::Queue => self.queue_list.iter().enumerate().map(|(i, (t, a))| (if self.has("qcovers") { format!("@song {t}\t{a}") } else if a.is_empty() { format!("@note {t}") } else { format!("@note {t}  \u{b7}  {a}") }, format!("{i}\u{1}{t}"))).collect(),   // (the title rides along: the pick finds the same song even if the queue moved meanwhile)
            Menu::Song => { let mut v = vec![("@heart Add to Liked Songs".to_string(), "like".to_string())]; if self.page == "home" { v.insert(0, (if self.ly.sing && self.has("lyrics") { "@mic Close karaoke" } else { "@mic Karaoke" }.into(), "sing".into())); if !self.bare() { v.push(("@close Hide album cover".into(), "hide:cover".into())); } if !self.sings() { v.push(("@close Hide music player".into(), "hide:music".into())); } v.push(what_shows()); } v } // (right-click on the player: Spotify's own heart, spotify.rs like())
            Menu::Desk => {
                let mut v = self.desk_lines(self.page == "home");
                if self.page == "media" && crate::nascii::on(&self.s) { v.insert(8, (if crate::nascii::on_music(&self.s) { "@close Turn off ASCII on this page" } else { "@terminal Turn on ASCII on this page" }.into(), "asciimusic".into())); }
                v
            }
            Menu::Game | Menu::Tile | Menu::Drop | Menu::Shell | Menu::News => vec![], // (made by game_menu: it knows which game; by the drop-down; by the notice)
        };
        let lines = if lines.is_empty() { vec![(if m == Menu::Queue { "Nothing is queued up in Spotify." } else { "Nothing found." }.to_string(), String::new())] } else { lines };
        self.show_menu(m, lines);
    }
    pub(super) fn show_menu(&mut self, m: Menu, lines: Vec<(String, String)>) {
        let labels = lines.iter().map(|l| l.0.clone()).collect();
        self.menu = Some((m, lines.into_iter().map(|l| l.1).collect()));
        let _ = self.proxy.send_event(Msg::Pop(crate::npop::Owner::Home, labels));
    }
    // Windows' own desktop menu: its top list, or the one inside a line (nshell.rs)
    pub fn shell_menu(&mut self, path: &str) { self.show_menu(Menu::Shell, crate::nshell::lines(path)); }
    // a line picked in one of its menus (npop.rs)
    pub fn menu_pick(&mut self, n: usize) {
        let Some((m, ids)) = self.menu.take() else { return }; self.peeks(); self.window.request_redraw(); // (layout Picture: the panel the menu held out goes)
        let Some(id) = ids.get(n).cloned().filter(|i| !i.is_empty()) else { return };
        if m == Menu::Desk && id != "win" { crate::nshell::close(); } // (something else picked while "Show more options" was still being read)
        match m {
            Menu::Power => {
                if ["restart", "shutdown"].contains(&id.as_str()) { if gfx::confirm(&mut self.power_sure, id.clone(), 3.0) < 2 { self.open_menu(Menu::Power); return; } } // (asks once more; a double-click is not a yes)
                self.power_sure = None;
                self.post(if id == "quit" { "/quit".into() } else { format!("/power/{id}") });
            }
            Menu::Out | Menu::Mic => {
                if id == "\u{1}mute" { self.post("/media/micmute".into()); for ms in [250, 700] { net::ask(&self.proxy, ID, "media", "/media".into(), false, ms); } return; }
                let (path, what) = if m == Menu::Out { ("audio", "out:set") } else { ("mic", "mic:set") }; // (the answer says whether Windows switched: data.rs)
                net::ask(&self.proxy, ID, &format!("{what}:{id}"), format!("/{path}/{}", net::enc(&id)), true, 0);
            }
            Menu::Desk => match id.as_str() { // the background's right-click, on every monitor
                "quit" => self.post("/quit".into()),
                "folder" => net::ask(&self.proxy, ID, "newfolder", "/desk/folder".into(), true, 0), // (its answer says whether it could: data.rs)
                "display" | "personalize" | "terminal" => self.post(format!("/desk/{id}")),
                "edit" => { let _ = self.proxy.send_event(Msg::Front); self.run_search(vec![crate::nsearch::Action::EditLook]); } // (picked on another monitor, this window can be under others: it comes forward, as for the settings)
                "custom" => { let _ = self.proxy.send_event(Msg::Settings); }
                "home" => self.to_page("home"),
                "shows" => self.show_menu(Menu::Tile, hidden_parts(&self.s).iter().map(|p| (format!("@plus Show again: {}", p.1.replace("this corner", "the bottom left corner")), format!("show:{}", p.0))).collect()), // (more than one: which)
                w if w.starts_with("show:") => self.tile_pick("show", &w[5..]),
                "asciimusic" => { let on = !crate::nascii::on_music(&self.s); self.s = self.s.clone().set("wallAsciiMusic", J::Bool(on)); self.fade.ask(0.3); self.run_search(vec![crate::npages::save(&[("wallAsciiMusic", J::Bool(on))])]); }
                _ => { self.menu = Some((m, ids)); crate::nshell::open(self.proxy.clone()); } // (this menu stays up until the list is in: main.rs, Msg::ShellMenu)
            },
            Menu::News if id == "get" => { self.post("/update/get".into()); self.toast = Some(("duskscape. closes and opens again when it's ready".into(), Instant::now())); }
            Menu::News if id == "page" => self.post("/update/open".into()),
            Menu::News => { // the new version's notice: this one hidden or every one ("nonews"; Settings > General still says it), or no more looking for them
                let (k, v) = if id == "off" { ("updateCheck", J::Bool(false)) } else if id == "never" { let mut l = self.s.get("extras").arr().to_vec(); l.push(J::s("nonews")); ("extras", J::Arr(l)) } else { ("updateSkip", self.s.get("updateNew").clone()) };
                if id == "off" { self.s = self.s.clone().set("updateNew", J::Null); self.toast = Some(("Off. Turn it back on in Settings > General".into(), Instant::now())); }
                if id == "never" { self.toast = Some(("Hidden. The Update button is in Settings > General".into(), Instant::now())); }
                self.run_search(vec![crate::nsearch::Action::Send("settings".into(), "/settings".into(), format!("{{\"{k}\":{}}}", v.js()))]);
            }
            Menu::Shell => match id.split_once(':') {
                Some(("in", path)) => self.shell_menu(path),
                Some((_, n)) => if let Ok(n) = n.parse() { crate::nshell::pick(n) },
                None => {}
            },
            Menu::Tile => { let (what, x) = id.split_once(':').unwrap_or((&id, "")); self.tile_pick(what, x); }
            Menu::Song if id == "sing" => self.toggle_sing(),
            Menu::Song if id == "sing:on" => self.sing_on(),
            Menu::Song if id == "words:once" => self.ly.quiet = true,
            Menu::Song if id == "words:never" => {
                let mut l = self.s.get("beta").arr().to_vec(); l.push(J::s("nonowords")); let l = J::Arr(l); self.s = self.s.clone().set("beta", l.clone());
                self.run_search(vec![crate::npages::save(&[("beta", l)]), crate::nsearch::Action::Toast("Hidden. Settings > Music brings it back".into())]);
            }
            Menu::Song if id != "like" => { let (what, x) = id.split_once(':').unwrap_or((&id, "")); self.tile_pick(what, x); }
            Menu::Song => { self.menu_at = Instant::now(); net::ask(&self.proxy, ID, "liked", "/media/like".into(), true, 0); }
            Menu::Drop => { if let Some((what, n)) = id.split_once('\n') { let (what, n) = (what.to_string(), n.as_bytes().to_vec()); self.on_net(&what, n); } } // (the page that owns it hears the line's number)
            Menu::Game => { // ids are "what:game id" (games.js gameMenu)
                let Some((what, gid)) = id.split_once(':') else { return };
                let e = net::enc(gid);
                match what {
                    "cover" => { // Windows' file window on a thread of its own, then the picture goes to the hub (games.js pickCover)
                        let (proxy, gid) = (self.proxy.clone(), gid.to_string());
                        std::thread::spawn(move || {
                            let send = |what: String, b: Vec<u8>| { let _ = proxy.send_event(Msg::Net(ID, what, b)); };
                            let Some(f) = crate::ncontrols::pick_file("Pictures\0*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp\0", "Choose a cover picture") else { return };
                            let ctype = match f.rsplit('.').next().unwrap_or("").to_lowercase().as_str() { "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", "gif" => "image/gif", _ => "image/bmp" };
                            if std::fs::metadata(&f).is_ok_and(|m| m.len() > 15 << 20) { return send("p:toast".into(), b"That picture is too big (15 MB at most)".to_vec()); }
                            let Some(b) = crate::hub::util::read_max(&f, 15 << 20) else { return send("p:toast".into(), b"Couldn't use that picture".to_vec()) };
                            match net::send_bin(&format!("/cover/{}", net::enc(&gid)), ctype, &b) { Some(r) => send(format!("gamecover:{gid}"), r), None => send("p:toast".into(), b"Couldn't use that picture".to_vec()) }
                        });
                    }
                    "plain" => { net::ask(&self.proxy, ID, &format!("gamecover:{gid}"), format!("/cover/{e}/remove"), true, 0); }
                    "where" => { net::ask(&self.proxy, ID, "opened:the folder", format!("/library/where/{e}"), true, 0); self.toast = Some(("Opening the folder".into(), Instant::now())); self.window.request_redraw(); }
                    "remove" => { net::ask(&self.proxy, ID, "gameremoved", format!("/game/remove/{e}"), true, 0); }
                    _ => {}
                }
            }
            Menu::Queue => {
                if id == "restart" { self.post("/queue/restart".into()); self.toast = Some(("Restarting Spotify\u{2026}".into(), Instant::now())); self.window.request_redraw(); return; }
                let Some((row, want)) = id.split_once('\u{1}') else { return };
                // (the row as shown if that song is still there, else wherever it moved to; "nth" tells the hub which copy of a repeated title is meant)
                let Some(i) = row.parse::<usize>().ok().filter(|&r| self.queue_list.get(r).is_some_and(|q| q.0 == want)).or_else(|| self.queue_list.iter().position(|q| q.0 == want)) else { return };
                let Some((title, artist)) = self.queue_list.get(i).cloned() else { return };
                let nth = self.queue_list[..i].iter().filter(|q| q.0 == title).count();
                // on screen at once; Spotify follows in a moment (queue.js)
                self.song = self.song.clone().set("title", J::Str(title.clone())).set("artist", J::Str(artist)).set("playing", J::Bool(true));
                self.song_at = Instant::now(); self.queue_list.drain(..=i); self.set_next();
                self.window.request_redraw();
                let (proxy, body) = (self.proxy.clone(), format!("{{\"title\":{},\"nth\":{nth}}}", crate::json_text(&title)));
                std::thread::spawn(move || { let b = net::send(&format!("/queue/play/{i}"), true, &body).unwrap_or_default(); let _ = proxy.send_event(Msg::Net(ID, "qplay".into(), b)); });
                net::ask(&self.proxy, ID, "queue", "/queue?peek".into(), false, 1500);
            }
        }
    }
}

// Home as a small JPEG, `w` wide, to show what a look is like (DUSKSCAPE_SHOT: without your song, to-dos, notes and weather): drawn by a snapshot run of this same duskscape.exe (it only reads, shows nothing)
fn home_shot(w: u32) -> Option<Vec<u8>> {
    let tmp = std::env::temp_dir().join(format!("duskscape-shot-{}", std::process::id()));
    let (png, jpg) = (tmp.with_extension("png"), tmp.with_extension("jpg"));
    let shot = std::env::current_exe().ok().and_then(|exe| { use std::os::windows::process::CommandExt; std::process::Command::new(exe).arg("--snapshot-home").arg(&png).env("DUSKSCAPE_SHOT", "1").creation_flags(0x0800_0000).status().ok() })
        .and_then(|_| std::fs::read(&png).ok()).filter(|b| crate::gfx::save_small_jpeg(b, w, &jpg.to_string_lossy())).and_then(|_| std::fs::read(&jpg).ok()).filter(|b| b.len() <= 2 << 20);
    for p in [&png, &jpg, &png.with_extension("png.json")] { let _ = std::fs::remove_file(p); }
    shot
}

#[test]
fn hidden_parts_can_be_found_again() {
    let l = |layout: &str, hid: &str| hidden_parts(&J::parse(&format!("{{\"layout\":\"{layout}\",\"hiddenSections\":{hid}}}"))).iter().map(|p| p.0).collect::<Vec<_>>();
    assert_eq!(l("edge", r#"["clock"]"#), ["clock"]); assert_eq!(l("split", r#"["music","sound","clock"]"#), ["clock", "music", "sound"]);
    assert!(l("edge", r#"["sound"]"#).is_empty() && l("blank", r#"["clock"]"#).is_empty() && l("split", "[]").is_empty()); // (nothing a click could show)
}
