// ---- Games: the Steam games on this PC and their covers (all from Steam's own files here, never the internet), covers
// you chose, and playtime. (Was hub\steam.js and hub\playtime.js in the old Node hub; the tests at
// the bottom check this one.)
use super::util::*;
use super::{data, st};
use crate::json::{js_num, J};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Default)]
pub struct Game { pub id: String, pub name: String, pub run: String, pub appid: String, pub last: f64, pub size: f64, pub dir: String, pub icon_from: Option<String> }
#[derive(Default)]
pub struct Games {
    pub steam_base: String,                          // where Steam is installed ('' until looked up)
    covers: HashMap<String, (Option<String>, Instant)>, // appid -> the tall box art Steam keeps for it (a miss is looked for again after 5 minutes: a new install gets its art)
    pub library: Vec<Game>,                          // the Steam games, from the Games page's last look (/library)
    dirs: HashMap<String, (String, Instant)>,         // appid -> the folder Steam installed it in (an empty answer is asked again after 5 minutes)
    steam_played: (Option<Instant>, Vec<(String, std::time::SystemTime)>, HashMap<String, [f64; 3]>), // looked at when, the files then, appid -> [mins, last, two]
    pub played: J,                                   // duskscape.'s own count, by game id: { minutes, lastPlayed, firstTracked } (the last two: seconds since 1970)
    exes: HashMap<String, Vec<String>>,
    seen: HashMap<String, u64>,
}
impl Games {
    pub fn load() -> Games { Games { played: clean_played(&read_played(&data("playtime.json"), &data("playtime.good.json"), &data("playtime.bad.json"))), ..Default::default() } }
}
// the saved count, or (unreadable: a power cut can leave it empty) the last good copy, keeping the bad one so the first save does not overwrite it
fn read_played(path: &str, good: &str, bad: &str) -> J {
    let read = |p: &str| std::fs::read_to_string(p).ok().and_then(|t| J::strict(t.trim_start_matches('\u{feff}'))).filter(|j| j.is_obj());   // ("null" or "[]" is JSON too, but not a count)
    let mut file = read(path);
    if file.is_some() { keep_good(path, good); } // load runs once per start (saves keep it fresh: write_kept)
    else if exists(path) { let _ = std::fs::copy(path, bad); file = read(good); }
    file.unwrap_or(J::Null)
}

// "key"   "value" in one of Steam's files: the first value for that key (digits: only a whole number counts), searching on from `from`
fn vdf_next(t: &str, key: &str, any_case: bool, digits_only: bool, from: usize) -> Option<(String, usize)> {
    let (b, want) = (t.as_bytes(), format!("\"{key}\""));
    let mut i = from;
    while i + want.len() < b.len() {
        if b[i] == b'"' && (if any_case { b[i..i + want.len()].eq_ignore_ascii_case(want.as_bytes()) } else { b[i..].starts_with(want.as_bytes()) }) {
            let mut j = i + want.len();
            while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
            if j > i + want.len() && b.get(j) == Some(&b'"') {
                if let Some(n) = b[j + 1..].iter().position(|c| *c == b'"').filter(|n| *n > 0) {
                    let v = &t[j + 1..j + 1 + n];
                    if !digits_only || digits(v) { return Some((v.to_string(), j + 2 + n)); }
                }
            }
        }
        i += 1;
    }
    None
}
fn vdf(t: &str, key: &str) -> Option<String> { vdf_next(t, key, false, false, 0).map(|v| v.0) }
// every Steam library folder: Steam's own, then the ones its libraryfolders.vdf lists
fn steam_libs(base: &str) -> Vec<String> {
    let mut libs = vec![base.to_string()];
    if let Ok(t) = std::fs::read_to_string(join(&[base, "steamapps", "libraryfolders.vdf"])) {
        let mut at = 0;
        while let Some((p, next)) = vdf_next(&t, "path", false, false, at) { libs.push(p.replace("\\\\", "\\")); at = next; }
    }
    libs
}
pub fn steam_path() -> String {
    let known = st().games.steam_base.clone();
    if !known.is_empty() { return known; }
    let Some(base) = reg_text("Software\\Valve\\Steam", "SteamPath").map(|p| p.trim().replace('/', "\\")).filter(|p| !p.is_empty()) else { return "C:\\Program Files (x86)\\Steam".into() };   // (a failed lookup is not remembered)
    st().games.steam_base = base.clone();
    base
}
// The tall box art Steam already keeps on this PC for a game. Newer Steam gives the pictures random names, so pick by
// shape: the first JPG that is clearly taller than wide.
fn jpg_size(f: &str) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut b = vec![];
    std::fs::File::open(f).ok()?.take(65536).read_to_end(&mut b).ok()?;   // (the size is in the first bytes)
    let be = |i: usize| (b[i] as u32) << 8 | b[i + 1] as u32;
    let mut i = 2;
    while i + 9 < b.len() && b[i] == 0xFF {
        let m = b[i + 1];
        if (0xC0..=0xCF).contains(&m) && m != 0xC4 && m != 0xC8 && m != 0xCC { return Some((be(i + 5), be(i + 7))); } // (height, width)
        i += 2 + be(i + 2) as usize;
    }
    None
}
pub fn steam_cover(base: &str, appid: &str) -> Option<String> {
    let was = st().games.covers.get(appid).cloned();   // (looked for after the hub's lock is let go: the drive may be asleep)
    if let Some(c) = was.filter(|c| c.0.as_deref().map_or(c.1.elapsed().as_secs() < 300, exists)) { return c.0; }   // a found cover is looked up again if Steam moved or removed the file
    let (dir, mut jpgs) = (join(&[base, "appcache", "librarycache", appid]), vec![]);
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if e.file_type().is_ok_and(|t| t.is_dir()) { for f in names(&join(&[&dir, &name])).unwrap_or_default() { jpgs.push(join(&[&dir, &name, &f])); } } else { jpgs.push(join(&[&dir, &name])); }
    }
    jpgs.retain(|f| ends_ci(f, ".jpg"));
    jpgs.sort_by_key(|f| !f.ends_with("library_600x900.jpg"));
    let tall = jpgs.into_iter().find(|f| jpg_size(f).is_some_and(|(h, w)| h as f64 > w as f64 * 1.2));
    st().games.covers.insert(appid.to_string(), (tall.clone(), Instant::now()));
    tall
}
// "Open file location" for a Steam game: its Start-menu entry is only a link (steam://rungameid/N), so the folder
// comes from Steam's own record of where it installed that game. '' when it cannot be found.
fn steam_dir(appid: &str) -> String {
    let base = { let h = st(); if let Some(d) = h.games.dirs.get(appid).filter(|d| !d.0.is_empty() || d.1.elapsed().as_secs() < 300) { return d.0.clone(); } h.games.steam_base.clone() };
    if base.is_empty() { return String::new(); }
    let dir = steam_libs(&base).iter().find_map(|lib| {
        let d = join(&[lib, "steamapps", "common", &vdf(&std::fs::read_to_string(join(&[lib, "steamapps", &format!("appmanifest_{appid}.acf")])).ok()?, "installdir")?]);
        exists(&d).then_some(d)
    }).unwrap_or_default();
    st().games.dirs.insert(appid.to_string(), (dir.clone(), Instant::now()));
    dir
}
// "steam://rungameid/730" -> "730"
pub fn steam_link(run: &str) -> Option<&str> { run.strip_prefix("steam://rungameid/").filter(|n| digits(n)) }
pub fn where_of(id: &str) -> Option<String> { if exists(id) { return Some(id.to_string()); } steam_link(id).map(steam_dir).filter(|d| !d.is_empty()) }
pub fn steam_games() -> Vec<Game> {
    static KEPT: std::sync::Mutex<Option<(Instant, Vec<Game>)>> = std::sync::Mutex::new(None);   // the last read of every appmanifest, reused for 30 seconds (the Games page asks on every open)
    if let Some((t, g)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { if t.elapsed().as_secs() < 30 { return g.clone(); } }
    let g = steam_games_read();
    *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), g.clone()));
    g
}
pub fn steam_games_read() -> Vec<Game> {
    let base = steam_path();
    let (mut libs, mut games, mut seen): (Vec<String>, Vec<Game>, Vec<String>) = (vec![], vec![], vec![]);
    for l in steam_libs(&base) { match libs.iter_mut().find(|x| x.to_lowercase() == l.to_lowercase()) { Some(x) => *x = l, None => libs.push(l) } }   // the same folder can be listed twice with different capitals
    for lib in &libs {
        // /^appmanifest_\d+\.acf$/
        for f in names(&join(&[lib, "steamapps"])).unwrap_or_default().iter().filter(|f| f.strip_prefix("appmanifest_").and_then(|r| r.strip_suffix(".acf")).is_some_and(digits)) {
            let Ok(t) = std::fs::read_to_string(join(&[lib, "steamapps", f])) else { continue };
            let (Some(name), Some(appid), Some(installdir)) = (vdf(&t, "name"), vdf(&t, "appid"), vdf(&t, "installdir")) else { continue };
            let low = name.to_lowercase();
            let dir = join(&[lib, "steamapps", "common", &installdir]);
            if ["redistributable", "proton", "steamworks", "runtime"].iter().any(|w| low.contains(w)) || seen.contains(&appid) || !is_dir(&dir) { continue; }   // (an uninstalled game's manifest can stay behind)
            seen.push(appid.clone());
            let num = |k: &str| vdf_next(&t, k, true, true, 0).and_then(|v| v.0.parse::<f64>().ok()).unwrap_or(0.0);
            games.push(Game { id: format!("g-steam-{appid}"), name, run: format!("steam://rungameid/{appid}"), last: num("LastPlayed"), size: num("SizeOnDisk"), dir, appid, icon_from: None });
        }
    }
    games
}

// Covers for games that aren't on Steam. data\covers holds pictures you chose yourself (Games page: right-click > Choose cover
// picture), named by the game's id. Epic games: the tall splash picture Epic installs with the game (Fortnite has one).
pub fn pic_type(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8]) { Some("image/jpeg") } else if b.starts_with(&[0x89, 0x50]) { Some("image/png") } else if b.starts_with(b"BM") { Some("image/bmp") }
    else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") { Some("image/webp") } else if b.starts_with(b"GIF") { Some("image/gif") } else { None }
}
fn epic_manifests() -> Vec<J> {
    let dir = join(&[&std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into()), "Epic", "EpicGamesLauncher", "Data", "Manifests"]);
    names(&dir).unwrap_or_default().iter().filter(|f| f.ends_with(".item")).filter_map(|f| J::strict(std::fs::read_to_string(join(&[&dir, f])).ok()?.trim_start_matches('\u{feff}'))).collect()
}
pub fn epic_splash(name: &str) -> Option<String> {
    for m in epic_manifests() {
        let at = m.get("InstallLocation").str();
        if m.get("DisplayName").str().to_lowercase() != name.to_lowercase() || at.is_empty() { continue; }
        let Some(n) = names(at) else { continue }; // (one unreadable folder must not end the whole search)
        if let Some(game) = n.iter().find(|d| exists(&join(&[at, d, "Content", "Splash", "Splash.bmp"]))) { return Some(join(&[at, game, "Content", "Splash", "Splash.bmp"])); }
    }
    None
}

// ---- Playtime (Settings > "Show playtime on games"; off = "noplaytime" in settings.beta) ----
// Steam games: Steam's own count, kept on this PC. Every other game: duskscape. counts it itself from the day the switch is
// on, in data\playtime.json. Nothing goes online and no launcher's login is read.
pub fn play_on(settings: &J) -> bool { !settings.get("beta").has_str("noplaytime") }
// "45 min played" / "12.5 h played" ('' under a minute); "Counted since Dec 2026" for the games duskscape. counts
pub fn play_text(mins: f64) -> String { if mins < 1.0 { String::new() } else if mins < 60.0 { format!("{} min played", js_num(js_round(mins))) } else { format!("{} h played", js_num(js_round(mins / 6.0) / 10.0)) } }
pub fn play_since(secs: f64) -> String { let t = clock(secs.max(0.0) as u64, true); format!("Counted since {} {}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(t[1] as usize).clamp(1, 12) - 1], t[0]) }

// Steam's localconfig.vdf, Software > Valve > Steam > apps > <appid>: Playtime (minutes), LastPlayed, Playtime2wks.
// The file also holds account data: only those three numbers are taken, nothing else is kept or logged.
// Answers appid -> [mins, last, two].
fn steam_play_parse(text: &str) -> Vec<(String, [f64; 3])> {
    let (c, mut out): (Vec<char>, Vec<(String, [f64; 3])>) = (text.chars().collect(), vec![]);
    let (mut at, mut key, mut i): (Vec<String>, Option<String>, usize) = (vec![], None, 0);
    while i < c.len() {
        match c[i] {
            '{' => { at.push(key.take().unwrap_or_default().to_lowercase()); i += 1; }
            '}' => { at.pop(); key = None; i += 1; }
            '"' => {
                // "((?:[^"\\]|\\.)*)" : to the closing quote, a backslash taking the letter after it along (never a new line)
                let (mut j, mut whole) = (i + 1, false);
                while j < c.len() { match c[j] { '"' => { whole = true; break; } '\\' if c.get(j + 1).is_some_and(|n| !"\n\r\u{2028}\u{2029}".contains(*n)) => j += 2, '\\' => break, _ => j += 1 } }
                if !whole { i += 1; continue; }
                let word: String = c[i + 1..j].iter().collect();
                i = j + 1;
                let Some(k) = key.take() else { key = Some(word); continue };
                let which = match k.to_lowercase().as_str() { "playtime" => 0, "lastplayed" => 1, "playtime2wks" => 2, _ => continue };
                if at.len() == 6 && at[1..5] == ["software", "valve", "steam", "apps"] && digits(&at[5]) && digits(&word) && word.len() <= 12 {
                    if !out.iter().any(|e| e.0 == at[5]) { out.push((at[5].clone(), [0.0; 3])); }
                    if let Some(e) = out.iter_mut().find(|e| e.0 == at[5]) { e.1[which] = word.parse().unwrap_or(0.0); }
                }
            }
            _ => i += 1,
        }
    }
    out
}
// ...read again when a file changed, looked at no more than every 3 minutes. Several Steam accounts on this PC: each
// game's numbers come from the account that played it last.
pub fn steam_play(base: &str) -> HashMap<String, [f64; 3]> {
    let was = { let mut h = st(); let p = &mut h.games.steam_played; if p.0.is_some_and(|t| t.elapsed().as_secs() < 180) { return p.2.clone(); } p.0 = Some(Instant::now()); p.1.clone() };
    let files: Vec<(String, std::time::SystemTime)> = names(&join(&[base, "userdata"])).unwrap_or_default().iter().filter_map(|id| { let f = join(&[base, "userdata", id, "config", "localconfig.vdf"]); let at = std::fs::metadata(&f).ok()?.modified().ok()?; Some((f, at)) }).collect();
    if files == was { return st().games.steam_played.2.clone(); }
    let mut apps: HashMap<String, [f64; 3]> = HashMap::new();
    for (f, _) in &files {
        let Ok(b) = std::fs::read(f) else { return st().games.steam_played.2.clone() };   // (Steam is writing it: the numbers from before, and tried again in 3 minutes)
        for (id, p) in steam_play_parse(&String::from_utf8_lossy(&b)) { if apps.get(&id).is_none_or(|a| p[1] > a[1] || (p[1] == a[1] && p[0] > a[0])) { apps.insert(id, p); } }
    }
    let mut h = st(); h.games.steam_played.1 = files; h.games.steam_played.2 = apps.clone();
    apps
}

// what a file may bring into duskscape.'s own count: only the three numbers, by a plain id
pub fn clean_played(o: &J) -> J {
    let ok = |n: &J| n.is_num() && n.num() >= 0.0 && n.num() < 1e11;
    J::Obj(o.obj().iter().filter(|(id, p)| is_id80(id) && ok(p.get("minutes")) && ok(p.get("lastPlayed")) && ok(p.get("firstTracked"))).take(500)
        .map(|(id, p)| (id.clone(), J::Obj(["minutes", "lastPlayed", "firstTracked"].iter().map(|k| (k.to_string(), p.get(k).clone())).collect()))).collect())
}
// written beside the file, then swapped in: a crash half-way leaves the old file whole
pub fn save_played(played: &J) { write_kept(&data("playtime.json"), &data("playtime.good.json"), played.pretty(1)); }

// Which programs mean "this game is running", by file name in lower case ("a+b": both at once). [] = it can't be told
// on this PC, and then nothing is counted or shown: no number is better than a wrong one.
// Launchers, which stay open when no game does, never count; neither does a Steam game (Steam's number is used).
// /^(.*launcher.*|.*bootstrap.*|riotclient\w*|battle\.net|steam|eadesktop|origin|upc|ubisoftconnect|galaxyclient|minecraft|explorer|cmd|powershell|conhost|javaw?)\.exe$/
fn play_not(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".exe") else { return false };
    stem.contains("launcher") || stem.contains("bootstrap") || stem.strip_prefix("riotclient").is_some_and(|r| r.chars().all(word))
        || ["battle.net", "steam", "eadesktop", "origin", "upc", "ubisoftconnect", "galaxyclient", "minecraft", "explorer", "cmd", "powershell", "conhost", "java", "javaw"].contains(&stem)
}
// the first "X:\...\something.exe" in a shortcut's text: /[a-z]:\\[^\0-\x1f<>"|?*:]+?\.exe/i
fn exe_inside(c: &[char]) -> String {
    for i in 0..c.len().saturating_sub(7) {
        if !(c[i].is_ascii_alphabetic() && c[i + 1] == ':' && c[i + 2] == '\\') { continue; }
        let mut j = i + 3;
        while j < c.len() && c[j] as u32 >= 0x20 && !"<>\"|?*:".contains(c[j]) {
            j += 1;
            if c.len() >= j + 4 && c[j] == '.' && c[j + 1].eq_ignore_ascii_case(&'e') && c[j + 2].eq_ignore_ascii_case(&'x') && c[j + 3].eq_ignore_ascii_case(&'e') { return c[i..j + 4].iter().collect(); }
        }
    }
    String::new()
}
fn find_play_exes(run: &str, args: &str) -> Vec<String> {
    let mut run = run.to_string();
    // an internet shortcut: where it points (/^URL=(.+)$/m)
    if ends_ci(&run, ".url") { if let Ok(b) = std::fs::read(&run) { if let Some(u) = String::from_utf8_lossy(&b).split(['\n', '\r', '\u{2028}', '\u{2029}']).find_map(|l| l.strip_prefix("URL=").filter(|u| !u.is_empty())) { run = js_trim(u).to_string(); } } }
    if starts_ci(&run, "steam:") { return vec![]; }
    let (mut text, mut exe) = (format!("{run} {args}"), if ends_ci(&run, ".exe") { run.clone() } else { String::new() });
    if ends_ci(&run, ".lnk") { if let Ok(b) = std::fs::read(&run) {   // a shortcut: its target and arguments are in it as plain text (one or two bytes a letter)
        let wide = |b: &[u8]| String::from_utf16_lossy(&b.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect::<Vec<_>>());
        let inside = format!("{} {} {}", b.iter().map(|x| *x as char).collect::<String>(), wide(&b), wide(b.get(1..).unwrap_or(&[])));
        exe = exe_inside(&inside.chars().collect::<Vec<_>>());
        text = format!("{text} {inside}");
    } }
    let low = text.to_lowercase();
    if low.contains("--launch-product=valorant") { return vec!["valorant-win64-shipping.exe".into()]; }
    if low.contains("--launch-product=league_of_legends") { return vec!["league of legends.exe".into()]; }
    // Minecraft's launcher: Java started by it, or Bedrock (/Microsoft\.4297127D64EC6_\w+!Minecraft/i)
    if low.match_indices("microsoft.4297127d64ec6_").any(|(i, m)| { let rest = &low[i + m.len()..]; let n = rest.chars().take_while(|c| word(*c)).count(); n > 0 && rest[n..].starts_with("!minecraft") }) { return vec!["javaw.exe+minecraft.exe".into(), "minecraft.windows.exe".into()]; }
    // Epic: its own note of where the game is; any program in the folder of the one it starts counts (that one often only starts the real game)
    if starts_ci(&run, "com.epicgames.launcher://apps/") {
        let part = run["com.epicgames.launcher://apps/".len()..].split('?').next().unwrap_or("");
        if let Some(app) = Some(part).filter(|p| !p.is_empty()).and_then(decode).map(|a| a.rsplit(':').next().unwrap_or("").to_string()) {
            for m in epic_manifests() {
                if !m.get("AppName").is_str() || m.get("AppName").str() != app || !m.get("InstallLocation").truthy() || !m.get("LaunchExecutable").truthy() { continue; }
                if let Some(list) = names(dirname(&join(&[m.get("InstallLocation").str(), m.get("LaunchExecutable").str()]))) {
                    return list.iter().map(|n| n.to_lowercase()).filter(|n| n.ends_with(".exe") && !["crash", "unins", "setup", "install", "report"].iter().any(|w| n.contains(w))).collect();
                }
                break;
            }
        }
    }
    let name = basename(&exe).to_lowercase();
    if !name.is_empty() && !play_not(&name) { vec![name] } else { vec![] }
}
// a game's place in the list of program names, and what to look them up by
fn exe_key(g: &J) -> (String, String, String) {
    let run = g.get("run").str();
    let (run, args) = (if is_link(run) { run.to_string() } else { expand(run) }, g.get("args").arr().iter().map(|a| a.str()).collect::<Vec<_>>().join(" "));
    (format!("{run}\n{args}"), run, args)
}
impl Games {
    fn play_exes(&mut self, g: &J) -> Vec<String> {
        let (key, run, args) = exe_key(g);
        if let Some(e) = self.exes.get(&key) { return e.clone(); }
        let e = find_play_exes(&run, &args);
        if !e.is_empty() { self.exes.insert(key, e.clone()); }   // (an empty answer is asked again next time)
        e
    }
    // One look at what is running (names: program file names in lower case): each of `games` among them gets the time since
    // it was last seen. A gap over 3 minutes (the PC slept, duskscape. was restarting) is not counted. true = something to save.
    // shortcut: a game is known by its program's name alone, so two games with the same file name would share a count; compare full paths if that ever shows.
    fn count(&mut self, games: &[J], now: u64, names: &[String]) -> bool {
        let mut changed = false;
        for g in games {
            let (id, exes) = (g.get("id").str(), self.play_exes(g));
            if exes.is_empty() { continue; }
            if !exes.iter().any(|e| e.split('+').all(|n| names.iter().any(|x| x == n))) { self.seen.remove(id); continue; }
            let secs = J::Num((now / 1000) as f64);
            if !self.played.has(id) { self.played.put(id, J::Obj(vec![("minutes".into(), J::Num(0.0)), ("lastPlayed".into(), J::Num(0.0)), ("firstTracked".into(), secs.clone())])); }
            let mut p = self.played.get(id).clone();
            if let Some(was) = self.seen.get(id).filter(|was| now - **was < 180000) { p.put("minutes", J::Num(js_round((p.get("minutes").num() + (now - was) as f64 / 60000.0) * 100.0) / 100.0)); }
            self.seen.insert(id.to_string(), now);
            p.put("lastPlayed", secs);
            self.played.put(id, p); changed = true;
        }
        changed
    }
}
// Once a minute: which programs are running (jobs.rs, names only), and each game among them gets its time.
pub fn play_tick(now: u64) {
    if !play_on(&st().settings) { return; }
    let names = crate::jobs::procs(); // (only when tracking is on; read without the hub lock held)
    let (games, mut exes) = { let h = st(); (h.cfg.get("games").arr().iter().chain(h.settings.get("games").arr()).cloned().collect::<Vec<J>>(), h.games.exes.clone()) };
    for g in &games { let (key, run, args) = exe_key(g); exes.entry(key).or_insert_with(|| find_play_exes(&run, &args)); }   // (reads shortcuts, perhaps on a sleeping drive: not with the hub's lock held)
    let mut h = st();
    h.games.exes = exes;
    if h.games.count(&games, now, &names) { save_played(&h.games.played); }
    h.games.exes.retain(|_, e| !e.is_empty());   // (an empty answer is asked again next time)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_empty_playtime_file_loads_the_good_copy() {
        let d = std::env::temp_dir().join(format!("duskscape-t-playtime-{}", std::process::id())); let _ = std::fs::create_dir_all(&d);
        let p = |n: &str| d.join(n).to_string_lossy().into_owned();
        std::fs::write(p("p.json"), "").unwrap(); std::fs::write(p("g.json"), r#"{"g-a":{"minutes":5,"lastPlayed":1,"firstTracked":1}}"#).unwrap();
        assert_eq!(clean_played(&read_played(&p("p.json"), &p("g.json"), &p("b.json"))).get("g-a").get("minutes").num(), 5.0);
        assert!(exists(&p("b.json")));
        std::fs::write(p("p.json"), "[1]").unwrap();   // JSON, but not a count: the good copy is used, not overwritten
        assert!(read_played(&p("p.json"), &p("g.json"), &p("b.json")).has("g-a") && std::fs::read_to_string(p("g.json")).unwrap().contains("g-a"));
        std::fs::write(p("p.json"), "\u{feff}{\"g-b\":{}}").unwrap();   // (saved by Notepad with its mark in front: read as it is)
        assert!(read_played(&p("p.json"), &p("g.json"), &p("b.json")).has("g-b"));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn steam_numbers_only() {
        let file = "\"UserLocalConfigStore\"\n{\n\t\"friends\"\n\t{\n\t\t\"PersonaName\"\t\t\"Someone \\\"Quoted\\\" {\"\n\t\t\"apps\" { \"999\" { \"Playtime\" \"5\" } }\n\t}\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"730\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1765000000\"\n\t\t\t\t\t\t\"Playtime\"\t\t\"7530\"\n\t\t\t\t\t\t\"Playtime2wks\"\t\t\"120\"\n\t\t\t\t\t\t\"cloud\" { \"last_sync_state\" \"synchronized\" \"Playtime\" \"1\" }\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-novid\"\n\t\t\t\t\t}\n\t\t\t\t\t\"1091500\" { \"playtime\" \"45\" \"BadgeData\" \"secret\" }\n\t\t\t\t\t\"notanapp\" { \"Playtime\" \"9\" }\n\t\t\t\t\t\"570\" { \"Playtime\" \"abc\" }\n\t\t\t\t}\n\t\t\t\t\"AccountName\"\t\t\"hidden\"\n\t\t\t}\n\t\t}\n\t}\n\t\"apps\" { \"111\" { \"Playtime\" \"3\" } }\n}";
        assert_eq!(steam_play_parse(file), vec![("730".to_string(), [7530.0, 1765000000.0, 120.0]), ("1091500".to_string(), [45.0, 0.0, 0.0])]);
        assert!(steam_play_parse("not a vdf {{{ \"").is_empty());
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"730\"\n\t\"name\"\t\t\"Counter-Strike 2\"\n\t\"installdir\"\t\t\"Counter-Strike Global Offensive\"\n\t\"lastplayed\"\t\t\"x\"\n\t\"LastPlayed\"\t\t\"1765000000\"\n}";
        assert_eq!((vdf(acf, "name"), vdf(acf, "appid"), vdf(acf, "nope")), (Some("Counter-Strike 2".into()), Some("730".into()), None));
        assert_eq!(vdf_next(acf, "LASTPLAYED", true, true, 0).map(|v| v.0), Some("1765000000".into()));
    }
    #[test]
    fn the_words_under_a_game() {
        for (m, t) in [(0.0, ""), (0.9, ""), (1.0, "1 min played"), (45.0, "45 min played"), (59.4, "59 min played"), (60.0, "1 h played"), (750.0, "12.5 h played"), (7530.0, "125.5 h played"), (720.0, "12 h played")] { assert_eq!(play_text(m), t, "{m}"); }
        assert_eq!(play_since(1765713600.0), "Counted since Dec 2025"); // (noon UTC on the 14th: December in every time zone)
        assert_eq!(clean_played(&J::parse(r#"{"g-a":{"minutes":5,"lastPlayed":1,"firstTracked":1,"x":"y"},"../b":{"minutes":1,"lastPlayed":1,"firstTracked":1},"g-c":{"minutes":"5"},"g-d":null}"#)).js(), r#"{"g-a":{"minutes":5,"lastPlayed":1,"firstTracked":1}}"#);
        assert_eq!(clean_played(&J::parse("[1]")).js(), "{}");
    }
    // which programs count: the game's own; never a launcher or a Steam link; the ones known by how they are started
    #[test]
    fn which_programs_count_and_the_count() {
        let games: Vec<J> = J::parse(r#"[{"id":"g-cs2","name":"CS2","run":"steam://rungameid/730"},{"id":"g-riot","name":"Valorant","run":"C:\\Riot Games\\Riot Client\\RiotClientServices.exe","args":["--launch-product=valorant"]},
            {"id":"g-launch","name":"Some launcher","run":"C:\\Games\\X\\X Launcher.exe"},{"id":"g-mc","name":"Minecraft","run":"shell:AppsFolder\\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft"},{"id":"g-mine","name":"Mine","run":"C:\\Games\\Mine\\Mine.exe"}]"#).arr().to_vec();
        let mut g = Games { played: J::Obj(vec![]), ..Default::default() };
        let exes: Vec<Vec<String>> = games.iter().map(|x| g.play_exes(x)).collect();
        assert_eq!(exes, [vec![], vec!["valorant-win64-shipping.exe".to_string()], vec![], vec!["javaw.exe+minecraft.exe".to_string(), "minecraft.windows.exe".to_string()], vec!["mine.exe".to_string()]]);
        assert!(find_play_exes("com.epicgames.launcher://apps/x%3Ay%3ANoSuchGameHere?action=launch", "").is_empty());
        for (name, not) in [("x launcher.exe", true), ("riotclientservices.exe", true), ("javaw.exe", true), ("java.exe", true), ("steam.exe", true), ("steamy.exe", false), ("cs2.exe", false), ("riotclient-x.exe", false)] { assert_eq!(play_not(name), not, "{name}"); }
        // a shortcut says its target inside (two bytes a letter here)
        let lnk = std::env::temp_dir().join(format!("duskscape-test-{}.lnk", std::process::id()));
        let mut b = vec![0x4c, 0, 0, 0, 1]; b.extend("C:\\Games\\Über\\Game One.exe\0".encode_utf16().flat_map(|u| u.to_le_bytes()));
        std::fs::write(&lnk, b).unwrap();
        assert_eq!(find_play_exes(&lnk.to_string_lossy(), ""), ["game one.exe"]);
        let _ = std::fs::remove_file(&lnk);
        // duskscape.'s own count: a minute for each minute seen running, not for the first sighting, a long gap or a launcher alone
        let mut now = 1_000_000_000_000u64;
        let mut tick = |g: &mut Games, mins: u64, list: &[&str]| { now += mins * 60000; g.count(&games, now, &list.iter().map(|s| s.to_string()).collect::<Vec<_>>()); now };
        tick(&mut g, 1, &["mine.exe", "riotclientservices.exe", "javaw.exe"]); tick(&mut g, 1, &["mine.exe", "minecraft.exe", "javaw.exe"]); tick(&mut g, 1, &["mine.exe", "minecraft.exe", "javaw.exe"]);
        tick(&mut g, 30, &["mine.exe"]); tick(&mut g, 1, &["mine.exe"]); let end = tick(&mut g, 1, &[]);
        assert_eq!(g.played.obj().iter().map(|(id, p)| format!("{id}={}", p.get("minutes").num())).collect::<Vec<_>>(), ["g-mine=3", "g-mc=1"]);
        assert_eq!(g.played.get("g-mine").get("lastPlayed").num(), ((end - 60000) / 1000) as f64);
    }
}
