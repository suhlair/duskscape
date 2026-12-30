// Your own choices from the Settings tab live in data\settings.json. This is what may be saved in it, and in what range:
// POST /settings and Restore from a backup (backup.rs) both save only through apply(). (Was hub\settings.js and the
// top of hub\routes\settings.js.)
use super::util::*;
use super::{look, st, Hub};
use crate::json::J;

// extras = optional features that are OFF until switched on in Settings (only "nobrand" starts on: no "duskscape." on the taskbar). monitor = which screen duskscape. lives on.
// barPins / barHidden / barOrder: duskscape.'s taskbar: programs you pinned there, Windows pins you unpinned there, the order you
// dragged them into. barOff: what is switched off on duskscape.'s taskbar (BAR_OFF below). barAuto: pages on which the taskbar
// slides away. gameClose: programs (by process name) closed while a game fills the screen. gameProfiles: per game, by its
// .exe name in lower case (bar: 'duskscape' | 'windows' | 'none'; winkey: 'default' | 'off' | 'on'; close; closeGlobal).
// widgets, weatherCity, weatherUnit: Home's widgets. decor, fonts, fontAll: Edit look's added things and your own fonts.
const DEFAULTS: &str = r##"{"accent":"#7aa2c8","bg":"#1a2028","hidden":[],"order":[],"pinned":[],"folders":[],"files":[],"pageKeys":{},"searchKey":"","hiddenSections":[],"blankParts":[],
  "clock24":false,"animations":"","animSpeed":"1","name":"","tileSize":"m","layout":"split","style":"mix","neonPair":"capri","nav":"dots","queueStyle":"line","wallpaper":"","wallpaperV":0,"wallpaper2":"","wallpaper2V":0,"wallVideo2":"","slideDir2":"","wallOther":"","wallVideo":"","wallFps":"30","wallSize":"full","wallFit":"fill","wallDim":0,"homeLight":100,"wallAscii":"","wallAsciiSize":9,"wallVivid":100,"wallAsciiVivid":100,"wallAsciiMusic":true,"wallSpeed":"1","wallBattery":"","wallLayers":[],"wallMotion":"","barLook":"solid","barSide":"","barSize":"s","barTint":"","barSearch":"","barSee":100,"slideDir":"","slideMins":"5","wallBeat":"","wallDust":"","wallInk":"","wallInkCols":"silver","wallLive":"","wallLiveCols":"own","wallLiveBeat":false,"wallRings":"","wallRingShape":"lines","wallRingIdle":"settle","extras":["nobrand"],"beta":["nowplaying","flyin","flyinpages","barsbare","nocover"],"gamesView":"covers","monitor":0,"styles":{"bigclock":{"color":"#dfe8f2","font":"Bahnschrift"},"bigdate":{"color":"#dfe8f2","font":"Bahnschrift"},"cover":{"radius":10}},"games":[],"setupDone":false,
  "barPins":[],"barHidden":[],"barOrder":[],"barOff":["clock","date"],"barAuto":["media"],"gameClose":[],
  "gameProfiles":{"valorant-win64-shipping.exe":{"name":"Valorant","bar":"windows","winkey":"off","close":[],"closeGlobal":true},
    "valorant.exe":{"name":"Valorant (launcher)","bar":"windows","winkey":"off","close":[],"closeGlobal":true},
    "league of legends.exe":{"name":"League of Legends","bar":"windows","winkey":"off","close":[],"closeGlobal":true}},
  "widgets":[],"statLines":["net","gpu"],"weatherCity":"","weatherUnit":"","coverDetail":1,"coverBright":1.25,"homeGames":"icons","kbMode":"off","kbBright":80,"decor":[],"myWidgets":[],"fonts":[],"fontAll":"",
  "favLayouts":[],"favStyles":[],"shuffle":"","shuffleMins":25,"updateCheck":true,"updateSkip":""}"##;
pub fn fresh() -> J { J::parse(DEFAULTS) }
// barOff's ids: parts not shown (music, clock, the date under it, notification dot, "^", offline icon, running-app lines), hover
// previews, middle-click closes, and 'centre' (off = the icons start at the left). Keep in step with BAR_OFF in app\src\nsettings.rs.
const BAR_OFF: [&str; 10] = ["music", "clock", "date", "dot", "tray", "wifi", "rundots", "previews", "midclose", "centre"];

pub fn strs(list: &[&str]) -> J { J::Arr(list.iter().map(|s| J::s(s)).collect()) }
pub fn list_of(v: &J, keep: impl Fn(&J) -> bool) -> J { J::Arr(v.arr().iter().filter(|x| keep(x)).cloned().collect()) }
// a.filter(id => typeof id === 'string' && /^[\w-]+$/.test(id)).slice(0, 5000), or None when it is not a list
fn id_list(a: &J) -> Option<J> { a.is_arr().then(|| J::Arr(a.arr().iter().filter(|x| x.is_str() && is_id(x.str())).take(5000).cloned().collect())) }
// positions in a list: whole numbers 0 and up, 400 at most
pub fn idx_list(a: &J) -> Vec<usize> { a.arr().iter().filter(|n| n.is_num() && n.num() >= 0.0 && n.num().fract() == 0.0).take(400).map(|n| n.num() as usize).collect() }

// Game launcher links (steam://..., shell:...) are not files: don't expand or look for them on disk.
pub fn list_items(cfg: &J) -> Vec<J> {
    ["apps", "games", "folders", "tools"].iter().flat_map(|k| cfg.get(k).arr().iter()).map(|i| { let run = i.get("run").str(); let run = if is_link(run) { run.to_string() } else { expand(run) }; i.clone().set("run", J::Str(run)) }).collect()
}
pub fn there(run: &str) -> bool { is_link(run) || exists(run) }

// the saved file, or (unreadable: a power cut can leave it empty) the last good copy, keeping the bad one; None: no file yet
fn read_file(path: &str, good: &str, bad: &str) -> Option<J> {
    let read = |p: &str| std::fs::read_to_string(p).ok().and_then(|t| J::strict(t.trim_start_matches('\u{feff}'))).filter(|j| j.is_obj());   // ("null" or "[]" is JSON too, but not your settings)
    let mut file = read(path);
    if file.is_none() && exists(path) { let _ = std::fs::copy(path, bad); file = read(good); }
    else if file.is_some() { static COPIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); if !COPIED.swap(true, std::sync::atomic::Ordering::Relaxed) { keep_good(path, good); } } // once per start (saves keep it fresh: write_kept)
    file
}
// the saved values over the defaults; one of the wrong kind (text where a list belongs) keeps its default, or every backup made from it would be refused. coverDetail may be a word or a number.
fn put_saved(s: &mut J, file: &J) {
    for (k, v) in file.obj() { if k == "coverDetail" || !s.has(k) || std::mem::discriminant(s.get(k)) == std::mem::discriminant(v) { s.put(k, v.clone()); } }
}
pub fn load() -> J {
    let mut s = fresh();
    // no file yet = brand new: the page shows the setup
    if let Some(file) = read_file(&super::data("settings.json"), &super::data("settings.good.json"), &super::data("settings.bad.json")) {
        s.put("setupDone", J::Bool(true));
        put_saved(&mut s, &file);
        if !file.get("homeGames").is_str() { s.put("homeGames", J::s("")); }   // (never picked: still follows gamesView, as before "icons" became the default)
    }
    // older settings: the Beta "covers" is now gamesView (one switch for game covers on Home and the Games page), and the
    // Screenshot tab that "cliptools" put in search is now the "screenshot" extra's (done once: shotMerged)
    if s.get("beta").has_str("covers") { s.put("gamesView", J::s("covers")); let b = list_of(s.get("beta"), |b| b.str() != "covers"); s.put("beta", b); }
    if !s.get("shotMerged").truthy() && s.get("extras").has_str("cliptools") && !s.get("extras").has_str("screenshot") { let mut e = s.get("extras").arr().to_vec(); e.push(J::s("screenshot")); s.put("extras", J::Arr(e)); }
    s.put("shotMerged", J::Bool(true));
    // ...and "wingame" used to keep the Windows key caught in Valorant: now that is Valorant's own profile (done once: profilesMade)
    if !s.get("profilesMade").truthy() && s.get("extras").has_str("wingame") {
        let p = J::Obj(s.get("gameProfiles").obj().iter().map(|(k, p)| (k.clone(), if p.get("winkey").str() == "off" { p.clone().set("winkey", J::s("on")) } else { p.clone() })).collect());
        s.put("gameProfiles", p);
    }
    s.put("profilesMade", J::Bool(true));
    // ...and a League of Legends match (Vanguard, like Valorant) got Valorant's profile 2026-12-17: added once to saved ones too (leagueGame), so deleting it sticks.
    // Not the League client: the Riot Client starts it with Valorant and it stays running, which kept Windows' taskbar up for good (the first try, leagueAdded, had it: taken out again)
    if !s.get("leagueGame").truthy() {
        let mut p: Vec<(String, J)> = s.get("gameProfiles").obj().iter().filter(|(k, v)| !(k == "leagueclientux.exe" && v.get("name").str() == "League of Legends (client)")).cloned().collect();
        if !p.iter().any(|(e, _)| e == "league of legends.exe") { p.push(("league of legends.exe".into(), fresh().get("gameProfiles").get("league of legends.exe").clone())); }
        s.put("gameProfiles", J::Obj(p));
    }
    s.put("leagueGame", J::Bool(true));
    if let J::Obj(o) = &mut s { o.retain(|(k, _)| k != "leagueAdded"); }
    // ...and the styles and layouts taken off (2026-12-15), their drawing removed (2026-12-17): Mix, and Cover unless it was one still on offer
    if !STYLES.contains(&s.get("style").str()) { s.put("style", J::s("mix")); }
    if s.get("barSize").str() == "l" { s.put("barSize", J::s("m")); } // (a bigger taskbar 1.0.2 had)
    if !LAYOUTS.contains(&s.get("layout").str()) { s.put("layout", J::s("split")); }
    settle(&mut s);
    s
}
// Look switches that take each other's place are never both on (Settings blocks the second one; a theme, a backup or an older file could still bring both).
// The one that showed stays: the music rings over the sound bars, the sound bars over the vinyl record.
pub fn settle(s: &mut J) {
    let drop = |s: &mut J, id: &str| { let l = list_of(s.get("beta"), |b| b.str() != id); s.put("beta", l); };
    if !s.get("wallLive").str().is_empty() { s.put("wallInk", J::s("")); }
    if !(s.get("wallInk").str().is_empty() && s.get("wallLive").str().is_empty()) && matches!(s.get("wallRings").str(), "silk" | "chrome") { s.put("wallRings", J::s("")); }
    if !s.get("wallRings").str().is_empty() && s.get("beta").has_str("visualizer") { drop(s, "visualizer"); }
    if s.get("beta").has_str("visualizer") && s.get("beta").has_str("vinyl") { drop(s, "vinyl"); }
}
impl Hub {
    // written, and the other windows look again
    pub fn save_settings(&self) {
        static FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let bad = !write_kept(&super::data("settings.json"), &super::data("settings.good.json"), self.settings.pretty(2));
        let was = FAILED.swap(bad, std::sync::atomic::Ordering::Relaxed);
        if bad && !was { super::log_crash("could not save settings.json"); super::tell("nosave"); }   // (said once until a save works again: a slider saves many times a second)
        super::tell("look");
    }
}
// saved, and sent back whole (what most routes that change a setting answer)
pub fn send_settings() -> super::Resp { let mut h = st(); settle(&mut h.settings); h.save_settings(); super::json(whole(&h).js()) }
// the settings as the windows get them: with the album cover's colour and what the main screen shows now, for the taskbar and the other monitors
// (a save's answer came without those two: the main screen faded to your plain colour and back at every step of a slider)
pub fn whole(h: &Hub) -> J { let mut s = shown(&h.settings); s.put("liveAccent", J::s(&h.live_accent)); s.put("liveView", h.live_view.clone()); s }

// Shuffle favourites (Settings > Look): the style and layout drawn are `shufflePick`, one pair for every window and monitor,
// picked from favStyles / favLayouts. Your own `style` and `layout` are never touched: the windows get them as styleOwn / layoutOwn.
pub const STYLES: [&str; 3] = ["mix", "solid", "neon"];   // the ones on offer (an older style or layout, in a settings file, theme or backup, becomes Mix / Cover: `load`, `clean_theme`, `apply`)
pub const FPS: (u32, u32) = (5, 360);   // the frame rates one can type
pub fn speed_ok(v: &str) -> bool { v.len() <= 5 && v.bytes().all(|b| b.is_ascii_digit() || b == b'.') && v.parse::<f64>().is_ok_and(|n| (0.25..=4.0).contains(&n)) }   // the video's or GIF's speed, as words ("1" is its own)
#[test]
fn any_speed_in_range() { for v in ["0.25", "0.5", "1", "1.35", "4"] { assert!(speed_ok(v), "{v}"); } for v in ["", "0", "0.2", "4.05", "-1", "1e0", "NaN", "fast", "1.00000"] { assert!(!speed_ok(v), "{v}"); } }
fn fps_ok(v: &str) -> bool { v == "max" || v.parse::<u32>().is_ok_and(|n| (FPS.0..=FPS.1).contains(&n) && n.to_string() == v) }
#[test]
fn any_frame_rate_in_range() { for v in ["15", "75", "144", "360", "max"] { assert!(fps_ok(v), "{v}"); } for v in ["", "0", "4", "361", "030", "+60", "-5", "6.5", "fast"] { assert!(!fps_ok(v), "{v}"); } }
pub const LAYOUTS: [&str; 8] = ["minimal", "split", "stage", "headline", "focus", "edge", "picture", "blank"];
pub const BLANK_PARTS: [&str; 9] = ["clock", "apps", "music", "sound", "games", "widgets", "folders", "files", "top"];
const FAVS: [(&str, &str); 2] = [("style", "favStyles"), ("layout", "favLayouts")];
pub fn shown(s: &J) -> J {
    let mut o = s.clone();
    if let Some(v) = super::system::update_new(s) { o.put("updateNew", J::Str(v)); o.put("updateHow", super::update::how()); }   // a newer version is out (never saved)
    let n = super::desktop::to_undo(s).len(); if n > 0 { o.put("deskUndo", J::Num(n as f64)); }   // tiles "Bring over my old desktop" added that are still there (never saved)
    if s.get("shuffle").str().is_empty() { return o; }
    for (k, fav) in FAVS { let p = s.get("shufflePick").get(k); if s.get(fav).has_str(p.str()) { o.put(&format!("{k}Own"), s.get(k).clone()); o.put(k, p.clone()); } }
    o
}
// a new pick where it is due (`back`: you came back to duskscape. and the mode says so) or the old one is no longer a favourite.
// true when it changed. (A favourite list of one: always that one; none: your own style or layout. No pick yet, just switched on: your own too, until you come back.)
pub fn reshuffle(s: &mut J, back: bool) -> bool {
    let mode = s.get("shuffle").str().to_string();
    if mode.is_empty() { return false; }
    let mut pick = if s.get("shufflePick").is_obj() { s.get("shufflePick").clone() } else { J::Obj(vec![]) };
    let due = back && (mode == "each" || now_ms() as f64 - pick.get("at").num() >= s.get("shuffleMins").num().max(1.0) * 60000.0);
    let mut seed = now_ms() ^ (std::process::id() as u64) << 20;
    let mut changed = false;
    for (k, fav) in FAVS {
        let favs: Vec<&str> = s.get(fav).arr().iter().map(|v| v.str()).collect();
        let was = pick.get(k).str().to_string();
        if favs.is_empty() || (!due && (was.is_empty() || favs.contains(&was.as_str()))) { continue; }
        let seen = if was.is_empty() { s.get(k).str() } else { was.as_str() };
        let others: Vec<&str> = favs.iter().copied().filter(|f| *f != seen).collect(); // (never the same one twice in a row, when there is a choice)
        let list = if others.is_empty() { &favs } else { &others };
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let new = list[(seed >> 33) as usize % list.len()];
        if new != was { pick.put(k, J::s(new)); changed = true; }
    }
    if due || changed { pick.put("at", J::Num(now_ms() as f64)); s.put("shufflePick", pick); }
    changed
}

// the game profiles as sent, with only what is allowed kept (anything else becomes the usual pick)
fn clean_profiles(p: &J) -> J {
    let mut out = J::Obj(vec![]);
    let exe_ok = |exe: &str| ends_ci(exe, ".exe") && prog_name(&exe[..exe.len() - 4]);
    for (exe, o) in p.obj().iter().filter(|(exe, o)| exe_ok(exe) && (o.is_obj() || o.is_arr())).take(40) {
        let pick = |v: &J, ok: [&str; 2], usual: &str| J::s(if one_of(v, &ok) { v.str() } else { usual });
        out.put(&exe.to_lowercase(), J::Obj(vec![
            ("name".into(), J::Str(if o.get("name").is_str() { js_slice(&o.get("name").str().chars().filter(|c| *c as u32 >= 0x20).collect::<String>(), 60) } else { String::new() })),
            ("bar".into(), pick(o.get("bar"), ["windows", "none"], "duskscape")), ("winkey".into(), pick(o.get("winkey"), ["off", "on"], "default")),
            ("close".into(), J::Arr(o.get("close").arr().iter().filter(|n| n.is_str() && prog_name(n.str())).take(40).cloned().collect())),
            ("closeGlobal".into(), J::Bool(*o.get("closeGlobal") != J::Bool(false))),
        ]));
    }
    out
}
// a video or GIF duskscape. can play, by its name (lower case)
pub fn is_video(n: &str) -> bool { [".mp4", ".m4v", ".mov", ".wmv", ".avi", ".mkv", ".webm", ".gif"].iter().any(|e| n.ends_with(e)) }

// What may be saved, and in what range.
pub fn apply(h: &mut Hub, s: &J) {
    if *s.get("reset") == J::Bool(true) {
        if super::rooted() { let _ = std::fs::remove_file(super::data("desktop-undo.json")); }   // (what it could undo is gone: the same apps picked again later are yours)
        // (your font files stay: they are files in data\fonts)   (shotMerged, profilesMade: load above)
        let fonts = if h.settings.get("fonts").truthy() { h.settings.get("fonts").clone() } else { J::Arr(vec![]) };
        h.settings = fresh(); h.settings.put("shotMerged", J::Bool(true)); h.settings.put("profilesMade", J::Bool(true)); h.settings.put("leagueGame", J::Bool(true)); h.settings.put("fonts", fonts);
    }
    let set = &mut h.settings;
    let n = |k: &str| s.get(k).num();
    let pick = |set: &mut J, k: &str, ok: &[&str]| if one_of(s.get(k), ok) { set.put(k, s.get(k).clone()); };
    for k in ["accent", "bg"] { if is_color(s.get(k)) { set.put(k, s.get(k).clone()); } }
    for k in ["hidden", "order", "hiddenSections", "barAuto"] { if let Some(l) = id_list(s.get(k)) { set.put(k, l); } }
    { let k = s.get("searchKey"); if k.is_str() && (k.str().is_empty() || crate::ncontrols::hot_key(k.str()).is_some()) { set.put("searchKey", k.clone()); } }   // the key that opens search from any program ("" = none)
    if s.get("pageKeys").is_obj() { set.put("pageKeys", J::Obj(crate::ncontrols::PAGE_KEYS.iter().filter(|p| s.get("pageKeys").get(p.0).is_str() && s.get("pageKeys").get(p.0).str().len() <= 30 && !s.get("pageKeys").get(p.0).str().chars().any(char::is_control)).map(|p| (p.0.to_string(), s.get("pageKeys").get(p.0).clone())).collect())); }   // the keys that change page ("" = none)
    if s.get("blankParts").is_arr() { set.put("blankParts", J::Arr(BLANK_PARTS.iter().filter(|v| s.get("blankParts").has_str(v)).map(|v| J::s(v)).collect())); }   // layout Empty: the whole parts you added back (Edit look > + Add > Whole part)
    if s.get("barOff").is_arr() { set.put("barOff", J::Arr(BAR_OFF.iter().filter(|v| s.get("barOff").has_str(v)).map(|v| J::s(v)).collect())); }
    if *s.get("barPinsReset") == J::Bool(true) { for k in ["barPins", "barHidden", "barOrder"] { set.put(k, J::Arr(vec![])); } }   // Settings > Taskbar > Reset pins: Windows' own pins again, in Windows' order
    if s.get("widgets").is_arr() { set.put("widgets", list_of(s.get("widgets"), |w| one_of(w, &["weather", "todo", "calendar", "stats"]))); }
    if s.get("statLines").is_arr() { set.put("statLines", list_of(s.get("statLines"), |w| one_of(w, &["net", "gpu", "cores", "disk", "uptime", "battery"]))); } // (the PC stats card's lines)
    if s.get("weatherCity").is_str() { set.put("weatherCity", J::Str(js_slice(&s.get("weatherCity").str().chars().filter(|c| *c as u32 >= 0x20).collect::<String>(), 60))); }
    pick(set, "weatherUnit", &["", "c", "f"]);
    pick(set, "homeGames", &["", "covers", "icons"]);   // the same choice for Home's game tiles alone (unset: follows gamesView)
    pick(set, "gamesView", &["covers", "icons"]);   // game pictures: Covers or Icons, on the Games page and for Steam games on Home
    pick(set, "coverDetail", &["soft", "medium", "sharp"]);   // how sharp the album-cover background is: one of those, or a number from 0 to 1 (the slider)
    if s.get("coverDetail").is_num() && n("coverDetail") >= 0.0 && n("coverDetail") <= 1.0 { set.put("coverDetail", J::Num(n("coverDetail"))); }
    pick(set, "animations", &["full", "aniv2", "subtle", "off"]);   // Settings > Home > Animations (app\src\anim.rs); '' = never chosen: Full
    if s.get("coverBright").is_num() && n("coverBright") >= 0.4 && n("coverBright") <= 1.6 { set.put("coverBright", J::Num(n("coverBright"))); }   // how bright it is (1 = as made)
    pick(set, "kbMode", &["off", "colour", "glow"]);   // a Wooting keyboard's lights: left alone, the album's colour, or a strip of the album background (app\src\wooting.rs)
    if s.get("kbBright").is_num() && n("kbBright") >= 10.0 && n("kbBright") <= 100.0 { set.put("kbBright", J::Num(js_round(n("kbBright")))); }   // ...and how bright, in percent
    if s.get("gameClose").is_arr() { set.put("gameClose", J::Arr(s.get("gameClose").arr().iter().filter(|n| n.is_str() && prog_name(n.str())).take(40).cloned().collect())); }
    if s.get("gameProfiles").is_obj() { set.put("gameProfiles", clean_profiles(s.get("gameProfiles"))); }
    if let J::Bool(_) = s.get("wallAsciiMusic") { set.put("wallAsciiMusic", s.get("wallAsciiMusic").clone()); }
    if let J::Bool(_) = s.get("clock24") { set.put("clock24", s.get("clock24").clone()); }
    if let J::Bool(_) = s.get("updateCheck") { set.put("updateCheck", s.get("updateCheck").clone()); }   // "Tell me when there's a new version" (system.rs update_tick)
    if s.get("updateSkip").is_str() && (s.get("updateSkip").str().is_empty() || super::system::version_of(s.get("updateSkip").str()).is_some()) { set.put("updateSkip", s.get("updateSkip").clone()); }   // ...the version whose notice was closed
    if s.get("name").is_str() { set.put("name", J::Str(js_slice(s.get("name").str(), 30))); }
    pick(set, "tileSize", &["s", "m", "l"]);
    pick(set, "layout", &LAYOUTS);
    for (k, ok) in [("favLayouts", &LAYOUTS[..]), ("favStyles", &STYLES[..])] { if s.get(k).is_arr() { set.put(k, J::Arr(ok.iter().filter(|v| s.get(k).has_str(v)).map(|v| J::s(v)).collect())); } }
    let off = set.get("shuffle").str().is_empty();
    pick(set, "shuffle", &["", "each", "timed"]);   // Shuffle favourites: off, each time you come back to duskscape., or every shuffleMins minutes
    if s.get("shuffleMins").is_num() && n("shuffleMins") >= 5.0 && n("shuffleMins") <= 240.0 { set.put("shuffleMins", J::Num(js_round(n("shuffleMins")))); }
    if off && !set.get("shuffle").str().is_empty() { let mut p = J::Obj(vec![]); p.put("at", J::Num(now_ms() as f64)); set.put("shufflePick", p); } // (just switched on: nothing changes on the screen now, the pick from last time neither)
    reshuffle(set, false); // (a pick no longer among the favourites: a new one now)
    pick(set, "nav", &["", "dots"]);   // '' = the style's own page switcher, 'dots' = always the dots
    pick(set, "queueStyle", &["line", "left", "volume", "round"]);   // the Spotify queue on Home: the Up next line, a plain icon (left / by the volume), or the round button
    pick(set, "style", &STYLES);
    pick(set, "neonPair", &["capri", "blue", "purple", "orange", "gold", "cover"]);   // Neon's two colours (gfx::pair); "cover": the cover's own colour and its opposite
    if s.get("wallpaper").is_str() && s.get("wallpaper").str().is_empty() { set.put("wallpaper", J::s("")); }
    // Settings > Background (app\src\nwall.rs): a video, a folder of pictures, how they move, the beat, drifting specks, the time of day, other monitors
    if s.get("wallpaper2").is_str() && s.get("wallpaper2").str().is_empty() { set.put("wallpaper2", J::s("")); }
    pick(set, "wallOther", &["", "none", "own"]);   // other monitors: the same background, the plain colour, or their own picture (wallpaper2)
    pick(set, "wallSize", &["full", "half", "quarter"]);   // the video decoded at the screen's size, half or a quarter of it (less memory and work, softer)
    if speed_ok(s.get("animSpeed").str()) { set.put("animSpeed", s.get("animSpeed").clone()); }   // Animations, faster or slower
    if speed_ok(s.get("wallSpeed").str()) { set.put("wallSpeed", s.get("wallSpeed").clone()); }   // the video or GIF played slower or faster
    pick(set, "wallBattery", &["", "pause"]);   // on battery: the background keeps moving, or stops (this PC's own, never in a theme)
    if s.get("wallLayers").is_arr() { let l: Vec<J> = s.get("wallLayers").arr().iter().filter(|f| f.is_str() && super::look::decor_file(f.str())).take(4).cloned().collect(); set.put("wallLayers", J::Arr(l)); } // parallax layers: pictures the hub saved (data\decor), 4 at most
    pick(set, "wallFit", &["fill", "pixel", "fit", "stretch", "centre"]);   // how the picture or video meets the screen's shape: cropped to fill, the same with hard-edged pixels (pixel art), whole with bars, stretched, or its own size
    if s.get("homeLight").is_num() && n("homeLight") >= 20.0 && n("homeLight") <= 180.0 { set.put("homeLight", J::Num(js_round(n("homeLight")))); } // Home's own brightness, in percent (the background's right-click menu)
    if s.get("wallDim").is_num() && n("wallDim") >= 0.0 && n("wallDim") <= 80.0 { set.put("wallDim", J::Num(js_round(n("wallDim")))); } // ...and how much darker it is drawn, in percent
    if s.get("wallAsciiVivid").is_num() && n("wallAsciiVivid") >= 20.0 && n("wallAsciiVivid") <= 180.0 { set.put("wallAsciiVivid", J::Num(js_round(n("wallAsciiVivid")))); } // how strong the letters' colours are, in percent (the same menu)
    if s.get("wallVivid").is_num() && n("wallVivid") >= 20.0 && n("wallVivid") <= 180.0 { set.put("wallVivid", J::Num(js_round(n("wallVivid")))); } // ...and of a background not in letters
    pick(set, "wallAscii", &["", "still", "flicker"]); if s.get("wallAsciiSize").is_num() && n("wallAsciiSize") >= 6.0 && n("wallAsciiSize") <= 24.0 { set.put("wallAsciiSize", J::Num(js_round(n("wallAsciiSize")))); } // the background drawn in letters, and how big they are
    pick(set, "wallMotion", &["", "drift", "mouse"]);
    pick(set, "wallBeat", &["", "glow", "zoom", "both"]);
    pick(set, "barSide", &["", "top", "left", "right"]); // Settings > Taskbar > Side of the screen (monitors.rs edge)
    pick(set, "barSize", &["", "xs", "s", "m"]); if s.get("barSize").str() == "l" { set.put("barSize", J::s("m")); } // Settings > Taskbar > Size: as Windows' own, Small, Medium, Large (monitors.rs bar_size; "l" was a bigger one, until 1.0.2)
    pick(set, "barLook", &["", "clear", "blur", "frost", "glass", "solid"]); // Settings > Background > Taskbar (nbar.rs paint_back)
    pick(set, "barSearch", &["", "clear", "blur", "frost", "solid"]); // ...its look while the search is open ("": the same)
    if is_color(s.get("barTint")) || s.get("barTint").is_str() && s.get("barTint").str().is_empty() { set.put("barTint", s.get("barTint").clone()); } // ...its own colour ("": the usual near-black)
    if s.get("barSee").is_num() && n("barSee") >= 0.0 && n("barSee") <= 100.0 { set.put("barSee", J::Num(js_round(n("barSee")))); } // ...how see-through, in percent
    // the moving ink (nink.rs) and its colours. It, a live wallpaper (nglow.rs) and silk or chrome rings are each the whole background: the one chosen last stays
    pick(set, "wallInk", &["", "water", "bubble", "edge"]); pick(set, "wallInkCols", &["silver", "cover", "change"]);
    pick(set, "wallLive", &["", "tide", "veil", "lantern", "dune", "mist", "orbit", "halo", "strand", "ribbon", "molten", "petal", "nacre"]); pick(set, "wallLiveCols", &["own", "cover"]); if let J::Bool(_) = s.get("wallLiveBeat") { set.put("wallLiveBeat", s.get("wallLiveBeat").clone()); }
    if !s.get("wallInk").str().is_empty() && s.get("wallLive").str().is_empty() { set.put("wallLive", J::s("")); }
    pick(set, "wallRings", &["", "silk", "chrome", "bars"]);   // the music rings (nrings.rs), what they are made of, bands or lines, and whether they stop when nothing plays
    if matches!(s.get("wallRings").str(), "silk" | "chrome") && s.get("wallInk").str().is_empty() && s.get("wallLive").str().is_empty() { set.put("wallInk", J::s("")); set.put("wallLive", J::s("")); }
    pick(set, "wallRingShape", &["bands", "lines"]);
    pick(set, "wallRingIdle", &["settle", "drift"]);
    pick(set, "wallDust", &["", "dust", "snow", "bokeh", "stars", "rain"]);
    if fps_ok(s.get("wallFps").str()) { set.put("wallFps", s.get("wallFps").clone()); }   // the video at most this many frames a second (max: every screen refresh)
    pick(set, "slideMins", &["1", "5", "15", "30", "60"]);   // the slideshow: minutes per picture
    // the two paths: picked in Windows' own picker; kept only if that file or folder is there (a video by its ending; duskscape.exe only ever reads them)
    let vid = |p: &str| is_video(&p.to_lowercase()) && std::path::Path::new(p).is_file();
    if s.get("wallVideo").is_str() && (s.get("wallVideo").str().is_empty() || s.get("wallVideo").str().len() <= 520 && vid(s.get("wallVideo").str())) { set.put("wallVideo", s.get("wallVideo").clone()); }
    if s.get("slideDir").is_str() && (s.get("slideDir").str().is_empty() || s.get("slideDir").str().len() <= 520 && std::path::Path::new(s.get("slideDir").str()).is_dir()) { set.put("slideDir", s.get("slideDir").clone()); }
    if s.get("wallVideo2").is_str() && (s.get("wallVideo2").str().is_empty() || s.get("wallVideo2").str().len() <= 520 && vid(s.get("wallVideo2").str())) { set.put("wallVideo2", s.get("wallVideo2").clone()); } // (the other monitors' own: checked the same)
    if s.get("slideDir2").is_str() && (s.get("slideDir2").str().is_empty() || s.get("slideDir2").str().len() <= 520 && std::path::Path::new(s.get("slideDir2").str()).is_dir()) { set.put("slideDir2", s.get("slideDir2").clone()); }
    for k in ["extras", "beta"] { if let Some(l) = id_list(s.get(k)) { set.put(k, l); } }   // beta: Settings' look switches (app\src\npages.rs)
    if s.get("monitor").is_num() && n("monitor").fract() == 0.0 && n("monitor") >= 0.0 && n("monitor") < 16.0 { set.put("monitor", J::Num(n("monitor"))); }
    let fonts = set.get("fonts").clone();
    if s.get("styles").is_obj() || s.get("styles").is_arr() { set.put("styles", look::clean_styles(s.get("styles"), &fonts)); }
    if s.get("myWidgets").is_arr() { set.put("myWidgets", look::clean_widgets(s.get("myWidgets"), &fonts)); }   // Edit look > Save as widget
    if s.get("decor").is_arr() { set.put("decor", list_of(&look::clean_decor(s.get("decor"), &fonts), |d| d.get("t").str() != "pic" || exists(&join(&[&super::data("decor"), d.get("file").str()])))); }   // Edit look > Add
    if s.get("fontAll").is_str() && (s.get("fontAll").str().is_empty() || look::font_ok(s.get("fontAll"), &fonts)) { set.put("fontAll", s.get("fontAll").clone()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hub() -> Hub {
        Hub { settings: fresh(), cfg: J::Obj(vec![]), items: vec![], start_apps: vec![], no_admin: vec![], live_accent: String::new(), live_view: J::Null, song: J::Null, queue: J::Null, app_vols: J::Null, proc_list: J::Null, mem_list: vec![],
            searches: vec![], search_no: 0, scan: (0, vec![]), weather: (String::new(), None, J::Null), cover_cache: Default::default(), games: Default::default(), pins: Default::default(), detected: None, picking: false, cpu: (0, 0) }
    }
    #[test]
    fn an_empty_settings_file_loads_the_good_copy() {
        let d = std::env::temp_dir().join(format!("duskscape-t-settings-{}", std::process::id())); let _ = std::fs::create_dir_all(&d);
        let p = |n: &str| d.join(n).to_string_lossy().into_owned();
        std::fs::write(p("s.json"), "").unwrap(); std::fs::write(p("g.json"), r##"{"accent":"#112233"}"##).unwrap();
        assert_eq!(read_file(&p("s.json"), &p("g.json"), &p("b.json")).unwrap().get("accent").str(), "#112233");
        assert!(exists(&p("b.json")));   // the empty file is kept
        assert!(read_file(&p("none.json"), &p("g.json"), &p("b.json")).is_none());   // no file: brand new
        std::fs::write(p("s.json"), "null").unwrap();   // JSON, but not settings: the good copy is used, not overwritten
        assert_eq!(read_file(&p("s.json"), &p("g.json"), &p("b.json")).unwrap().get("accent").str(), "#112233");
        assert!(std::fs::read_to_string(p("g.json")).unwrap().contains("#112233"));
        let _ = std::fs::remove_dir_all(&d);
    }
    // an older file becomes today's, and a second start changes nothing more: what you did since (a profile deleted, the Windows key off again) stays
    #[test]
    fn an_old_settings_file_is_brought_up_to_date_once() {
        let (_one, d) = crate::hub::test_root();
        let start = |s: &str| { std::fs::write(d.join("data").join("settings.json"), s).unwrap(); load() };
        let s = start(r##"{"accent":"#112233","barSize":"l","style":"console","layout":"glance","beta":["covers","visualizer","vinyl"],"extras":["cliptools","wingame"],"leagueAdded":true,
            "gameProfiles":{"valorant.exe":{"name":"V","bar":"windows","winkey":"off","close":[],"closeGlobal":true},"leagueclientux.exe":{"name":"League of Legends (client)","bar":"windows","winkey":"off","close":[],"closeGlobal":true}}}"##);
        assert_eq!(s.get("barSize").str(), "m");
        assert_eq!((s.get("accent").str(), s.get("style").str(), s.get("layout").str(), s.get("gamesView").str(), s.get("homeGames").str()), ("#112233", "mix", "split", "covers", ""));
        assert_eq!((s.get("beta").js().as_str(), s.get("extras").js().as_str(), s.has("leagueAdded"), s.get("setupDone")), (r#"["visualizer"]"#, r#"["cliptools","wingame","screenshot"]"#, false, &J::Bool(true)));
        let p = s.get("gameProfiles"); assert_eq!(p.obj().iter().map(|(k, v)| (k.as_str(), v.get("winkey").str())).collect::<Vec<_>>(), [("valorant.exe", "on"), ("league of legends.exe", "off")]);
        assert_eq!(start(&s.js()).js(), s.js());
        let s = s.set("gameProfiles", J::parse(r#"{"valorant.exe":{"winkey":"off"}}"#)).set("extras", J::parse(r#"["cliptools","wingame"]"#));
        assert_eq!(start(&s.js()).js(), s.js());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_saved_value_of_the_wrong_kind_keeps_its_default() {
        let mut s = fresh();
        put_saved(&mut s, &J::parse(r#"{"pinned":"x","extras":7,"monitor":[1],"styles":null,"accent":5,"tileSize":"s","coverDetail":0.3,"homeGames":"icons"}"#));
        assert_eq!(s.js(), fresh().set("tileSize", J::s("s")).set("coverDetail", J::Num(0.3)).set("homeGames", J::s("icons")).js());
    }
    #[test]
    fn looks_that_clash_are_not_both_on() {
        let f = |t: &str| { let mut s = J::parse(t); settle(&mut s); s.get("beta").js() };
        assert_eq!(f(r#"{"wallRings":"","beta":["big","visualizer","vinyl"]}"#), r#"["big","visualizer"]"#);
        assert_eq!(f(r#"{"wallRings":"silk","beta":["visualizer","vinyl"]}"#), r#"["vinyl"]"#);
        assert_eq!(f(r#"{"wallRings":"silk","beta":["vinyl"]}"#), r#"["vinyl"]"#);
        let g = |t: &str| { let mut s = J::parse(t); settle(&mut s); s.get("wallRings").str().to_string() }; assert_eq!((g(r#"{"wallInk":"water","wallRings":"silk"}"#).as_str(), g(r#"{"wallInk":"water","wallRings":"bars"}"#).as_str()), ("", "bars")); // (the circle stands on the ink)
        // a live wallpaper, the ink and silk rings: the one chosen last stays, and a file with more than one gives one
        let mut h = hub(); let mut got = |t: &str| { apply(&mut h, &J::parse(t)); settle(&mut h.settings); ["wallLive", "wallInk", "wallRings"].map(|k| h.settings.get(k).str().to_string()).join("|") };
        assert_eq!([r#"{"wallLive":"tide"}"#, r#"{"wallRings":"bars"}"#, r#"{"wallInk":"water"}"#, r#"{"wallLive":"orbit"}"#, r#"{"wallLive":"nope"}"#, r#"{"wallRings":"silk"}"#, r#"{"wallLive":"mist"}"#, r#"{"wallLive":"mist","wallInk":"edge","wallRings":"silk"}"#].map(&mut got), ["tide||", "tide||bars", "|water|bars", "orbit||bars", "orbit||bars", "||silk", "mist||", "mist||"]);
    }
    #[test]
    fn only_what_is_allowed_is_saved() {
        let mut h = hub();
        apply(&mut h, &J::parse(r##"{"accent":"#ABCDEF","bg":"red","hidden":["a","b c",3,"d-e"],"barOff":["clock","nope","music"],"widgets":["todo","x","stats"],"statLines":["disk","bad","net"],"weatherCity":"Lis\u0001bon","weatherUnit":"k",
            "coverBright":1.7,"kbBright":55.5,"kbMode":"glow","gameClose":["Discord.exe","bad/name","","Pokémon & Co, it's [1]!"],"clock24":"yes","name":"0123456789012345678901234567890123","tileSize":"xl","style":"quiet",
            "monitor":16,"extras":["taskbar","no good"],"setupDone":true,"pinned":[{"id":"x"}],"fontAll":"Arial","styles":{"hero":{"radius":999},"nope":{"radius":1}},"homeGames":"icons",
            "gameProfiles":{"My Game.EXE":{"name":"G","bar":"none","winkey":"maybe","close":["a.exe",7],"closeGlobal":false},"bad|name.exe":{},"x.txt":{}}}"##));
        let s = &h.settings;
        assert_eq!(s.get("accent").str(), "#ABCDEF"); assert_eq!(s.get("bg").str(), "#1a2028");
        assert_eq!(s.get("hidden").js(), r#"["a","d-e"]"#); assert_eq!(s.get("barOff").js(), r#"["music","clock"]"#); assert_eq!(s.get("widgets").js(), r#"["todo","stats"]"#); assert_eq!(s.get("statLines").js(), r#"["disk","net"]"#);
        assert_eq!(s.get("weatherCity").str(), "Lisbon"); assert_eq!(s.get("weatherUnit").str(), ""); assert_eq!(s.get("coverBright").num(), 1.25); assert_eq!(s.get("kbBright").num(), 56.0);
        assert_eq!(s.get("kbMode").str(), "glow"); assert_eq!(s.get("gameClose").js(), r#"["Discord.exe","Pokémon & Co, it's [1]!"]"#); assert_eq!(*s.get("clock24"), J::Bool(false));
        assert_eq!(s.get("name").str().len(), 30); assert_eq!(s.get("tileSize").str(), "m"); assert_eq!(s.get("style").str(), "mix"); assert_eq!(s.get("monitor").num(), 0.0);
        assert_eq!(s.get("extras").js(), r#"["taskbar"]"#); assert_eq!(*s.get("setupDone"), J::Bool(false)); assert_eq!(s.get("pinned").js(), "[]"); assert_eq!(s.get("fontAll").str(), "Arial");
        assert_eq!(s.get("styles").js(), r#"{"hero":{"radius":60}}"#); assert_eq!(s.get("homeGames").str(), "icons");
        assert_eq!(s.get("gameProfiles").js(), r#"{"my game.exe":{"name":"G","bar":"none","winkey":"default","close":["a.exe"],"closeGlobal":false}}"#);
        apply(&mut h, &J::parse(r#"{"coverDetail":0.35,"animations":"subtle"}"#)); apply(&mut h, &J::parse(r#"{"coverDetail":1.5,"animations":"fast"}"#));
        assert_eq!((h.settings.get("coverDetail").num(), h.settings.get("animations").str()), (0.35, "subtle"));
        // reset: the defaults again, your fonts kept
        h.settings.put("fonts", J::parse(r#"[{"file":"0123456789.ttf","name":"Mine"}]"#));
        apply(&mut h, &J::parse(r#"{"reset":true,"fontAll":"Mine"}"#));
        assert_eq!(h.settings.get("style").str(), "mix"); assert_eq!(h.settings.get("fontAll").str(), "Mine"); assert_eq!(*h.settings.get("shotMerged"), J::Bool(true));
        assert_eq!(h.settings.obj().iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join(","), fresh().obj().iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join(",") + ",shotMerged,profilesMade,leagueGame");
    }
    // the background's paths are kept only when the file or folder is there, and a video only by its ending
    #[test]
    fn background_paths_are_checked() {
        let mut h = hub();
        let d = std::env::temp_dir().join(format!("duskscape-t-wall-{}", std::process::id())); let _ = std::fs::create_dir_all(&d);
        let (mp4, txt) = (d.join("a.mp4"), d.join("a.txt")); std::fs::write(&mp4, b"x").unwrap(); std::fs::write(&txt, b"x").unwrap();
        let q = |p: &std::path::Path| J::Str(p.to_string_lossy().into_owned()).js();
        apply(&mut h, &J::parse(&format!(r#"{{"wallVideo":{},"slideDir":{}}}"#, q(&mp4), q(&d)))); // (a real video and a real folder)
        assert_eq!((h.settings.get("wallVideo").str(), h.settings.get("slideDir").str()), (mp4.to_str().unwrap(), d.to_str().unwrap()));
        for bad in [d.join("missing.mp4"), txt.clone()] { apply(&mut h, &J::parse(&format!(r#"{{"wallVideo":{}}}"#, q(&bad)))); assert_eq!(h.settings.get("wallVideo").str(), mp4.to_str().unwrap(), "{bad:?}"); } // (a missing file, a file that is not a video: refused)
        apply(&mut h, &J::parse(&format!(r#"{{"slideDir":{}}}"#, q(&d.join("nope"))))); assert_eq!(h.settings.get("slideDir").str(), d.to_str().unwrap()); // (a missing folder: refused)
        apply(&mut h, &J::parse(&format!(r#"{{"wallVideo2":{},"slideDir2":{}}}"#, q(&mp4), q(&d)))); // (the other monitors' own: the same checks)
        assert_eq!((h.settings.get("wallVideo2").str(), h.settings.get("slideDir2").str()), (mp4.to_str().unwrap(), d.to_str().unwrap()));
        for bad in [d.join("missing.mp4"), txt.clone()] { apply(&mut h, &J::parse(&format!(r#"{{"wallVideo2":{}}}"#, q(&bad)))); assert_eq!(h.settings.get("wallVideo2").str(), mp4.to_str().unwrap(), "{bad:?}"); }
        apply(&mut h, &J::parse(&format!(r#"{{"slideDir2":{}}}"#, q(&d.join("nope"))))); assert_eq!(h.settings.get("slideDir2").str(), d.to_str().unwrap());
        apply(&mut h, &J::parse(r#"{"wallVideo2":"","slideDir2":""}"#)); assert_eq!((h.settings.get("wallVideo2").str(), h.settings.get("slideDir2").str()), ("", ""));
        apply(&mut h, &J::parse(r#"{"wallVideo":"","slideDir":""}"#)); assert_eq!((h.settings.get("wallVideo").str(), h.settings.get("slideDir").str()), ("", "")); // (empty: switched off)
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn shuffle_favourites() {
        let mut h = hub();
        apply(&mut h, &J::parse(r#"{"layout":"minimal","favLayouts":["split","minimal","nope"],"favStyles":[]}"#));
        assert_eq!(shown(&h.settings).js(), h.settings.js()); // (off: just your own)
        h.live_accent = "#123456".into(); assert_eq!(whole(&h).get("liveAccent").str(), "#123456"); // (a save's answer has it too)
        h.settings.put("shufflePick", J::parse(r#"{"layout":"split","at":1}"#)); // (from the last time it was on)
        apply(&mut h, &J::parse(r#"{"shuffle":"each"}"#)); assert_eq!(shown(&h.settings).js(), h.settings.js()); // (just switched on: nothing changes yet)
        apply(&mut h, &J::parse(r#"{"tileSize":"s"}"#)); assert_eq!(shown(&h.settings).js(), h.settings.js()); // (nor at the next setting saved)
        assert!(reshuffle(&mut h.settings, true)); let a = shown(&h.settings);
        assert_eq!(a.get("layout").str(), "split"); assert_eq!(a.get("layoutOwn").str(), "minimal");
        assert_eq!(a.get("style").str(), "mix"); assert_eq!(*a.get("styleOwn"), J::Null); // (no favourite styles: yours)
        assert!(!reshuffle(&mut h.settings, false)); // (not back yet: kept)
        assert!(reshuffle(&mut h.settings, true)); assert_ne!(shown(&h.settings).get("layout").str(), a.get("layout").str()); // (back: the other one)
        assert_eq!(h.settings.get("layout").str(), "minimal"); // (your own never touched)
        apply(&mut h, &J::parse(r#"{"shuffle":""}"#)); apply(&mut h, &J::parse(r#"{"shuffle":"timed"}"#)); assert!(!reshuffle(&mut h.settings, true)); // (every 25 minutes: not due yet)
    }
}
