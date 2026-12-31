// ---- duskscape.'s hub: the part that owns the settings and data files, runs the PowerShell helpers and answers duskscape.'s
// windows on http://127.0.0.1:4777 (this PC only). It used to be a Node program of its own (hub.js and hub\*.js, kept in
// the repo history, tag before-onehub); now it is these files inside duskscape.exe:
//   mod.rs       the shared state, the small web server, "something changed" (tell), opening things in front (reveal),
//                and the jobs that run on a timer
//   routes.rs    every request, in the old order (was hub\routes\*.js)
//   settings.rs  the settings file and what may be saved in it        look.rs    Edit-look styles, added things, theme files
//   backup.rs    the one-file backup and restoring it                 games.rs   Steam, covers, playtime
//   search.rs    search: Start-menu apps, Windows' settings, files    system.rs  stats, scans, temp files, weather, pins, first run
//   util.rs      text checks, MD5, base64, running other programs
// The windows still ask over HTTP (net.rs), so snapshots of another build and the restart script work as before.
// "duskscape.exe --hub-only PORT --root DIR" runs only this, on another port and folder: no window, no keyboard listener, no
// Wooting, no taskbar change (scripts\check-screens.js uses it on a copy of the data).
pub mod util;
mod backup;
pub mod desktop; // "Bring my old desktop to Home"
pub mod cursors; // Settings > General > Mouse cursor
mod games;
mod lyrics; // the playing song's words, with their times (LRCLIB)
pub mod look;
mod routes;
mod search;
mod settings; pub use settings::FPS; #[cfg(test)] pub use settings::speed_ok;
pub mod system;
pub mod update;

use crate::json::J;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

// "--check-theme FILE" (main.rs): would Settings > Themes take this file, the same checks as /theme/use, with no fonts of
// the person's own to name? For a theme gallery's automatic check; nothing is saved
pub fn check_theme(path: &str) -> Result<(), String> {
    let b = std::fs::read(path).map_err(|e| format!("could not read it: {e}"))?;
    if b.len() > look::THEME_FILE_MAX { return Err("it is over 64 MB".into()); }
    let t = J::strict(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}')).ok_or("it is not valid JSON (it could not be read)")?;
    look::clean_theme(&t, &J::Arr(vec![])).map(|_| ())
}

static ROOT: OnceLock<String> = OnceLock::new();
static PORT: AtomicU16 = AtomicU16::new(4777);
// Where things live (README.md shows the folder layout). data\ holds everything personal and is never published.
pub fn root() -> &'static str { ROOT.get().map_or(".", |s| s.as_str()) }
pub fn set_root(r: String) { let _ = ROOT.set(r); } // (removing duskscape. needs the folders without a running hub: ninstall.rs)
pub fn rooted() -> bool { ROOT.get().is_some() } // (not in a snapshot run, which only asks a hub)
pub fn data(name: &str) -> String { util::join(&[root(), "data", name]) }
pub fn script(name: &str) -> String { util::join(&[root(), "scripts", name]) }
pub fn icon(id: &str) -> String { util::join(&[root(), "data", "icons", &format!("{id}.png")]) }
pub fn config_file() -> String { util::join(&[root(), "config", "apps.json"]) }
pub fn port() -> u16 { PORT.load(Relaxed) }
pub fn startup_lnk() -> String { util::join(&[&std::env::var("APPDATA").unwrap_or_default(), "Microsoft\\Windows\\Start Menu\\Programs\\Startup\\duskscape..lnk"]) } // shows as "duskscape."

// Everything the hub remembers while it runs. One lock for all of it, held only for a moment: never across a PowerShell
// run, a file scan or a wait for Spotify.
pub struct Hub {
    pub settings: J,                       // data\settings.json (settings.rs)
    pub cfg: J,                            // config\apps.json
    pub items: Vec<J>,                     // cfg's apps, games, folders and tools, with %NAMES% in their paths filled in
    pub start_apps: Vec<(String, String)>, // every app in the Start menu: (name, AppID)
    pub no_admin: Vec<String>,             // AppIDs of Store apps Windows cannot "Run as administrator"
    pub live_accent: String,               // colour of the album cover now playing (never saved)
    pub live_view: J,                      // the main screen right now: { page, art, song } (never saved)
    pub song: J,                           // the song as last read
    pub queue: J,                          // the Spotify queue as last shown to the page
    pub app_vols: J,                       // per-app volume: the list last shown, so a slider can say "app 2"
    pub proc_list: J,                      // the open windows last listed (/procs), so /kill takes only one of those
    pub mem_list: Vec<String>,             // the programs "What's using memory" last listed (/memory), so /memkill takes only one of those
    pub searches: Vec<(u64, Vec<search::Found>)>, // the last few result lists, so a click can say "result 3 of search 12"
    pub search_no: u64,
    pub scan: (u64, Vec<(String, Option<usize>)>), // the scan on screen: its number and files, each with its group of copies (duplicates only)
    pub weather: (String, Option<Instant>, J),
    pub cover_cache: HashMap<String, Option<Vec<u8>>>, // queue covers from Deezer, for this run
    pub games: games::Games,
    pub pins: system::Pins,
    pub detected: Option<system::Detected>,
    pub picking: bool,                     // the folder picker is open
    pub cpu: (u64, u64),                   // processor time so far (idle, all), for the next /stats
}
static HUB: OnceLock<Mutex<Hub>> = OnceLock::new();
pub fn st() -> MutexGuard<'static, Hub> { HUB.get().expect("the hub has not started").lock().unwrap_or_else(|e| e.into_inner()) }

// ---- Push: the hub says when something changed, and duskscape.'s windows look again at once ----
//   "look"  settings, colours or the live view changed        "song"  the song, play/pause, volume, or the position jumped
//   "reveal" something is about to open: step behind it       "quit"  duskscape. is closing
type Tell = Box<dyn Fn(&str) + Send + Sync>;
static TELL: OnceLock<Tell> = OnceLock::new();
pub fn tell(what: &str) { if let Some(f) = TELL.get() { f(what); } }

// Making whatever we open appear in FRONT of duskscape. (Windows doesn't let a background program do that by itself): the
// windows are told first, note what is already open and bring the first new window forward. Nobody listening: the
// thing still opens, just maybe behind.
pub fn reveal(open: impl FnOnce() + Send + 'static) {
    if TELL.get().is_none() { return open(); }
    tell("reveal");
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(80)); open(); }); // a moment to note what is open before the new window appears
}
// the same for something this request itself is about to show and must wait for (a file picker)
pub fn reveal_first() { reveal(|| {}); if TELL.get().is_some() { std::thread::sleep(Duration::from_millis(80)); } }

// ---- Remembered answers: lists that take a PowerShell start (~0.3-0.5 s) are answered at once from the last read,
// and read again in the background so the next look is current. forget(key) after anything that changes it. Warmed
// shortly after start, so even the first look is instant.
static MEMO: Mutex<Vec<(&'static str, Option<String>, bool, u32)>> = Mutex::new(Vec::new()); // (key, text, being read now, how often forget ran: a read that began before a forget must not store its old answer)
pub fn remembered(key: &'static str) -> String {
    struct Done(&'static str); // clears the "being read" mark even if the read panics
    impl Drop for Done { fn drop(&mut self) { if let Some(e) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().find(|e| e.0 == self.0) { e.2 = false; } } }
    let make = move |g: u32| {
        let _done = Done(key);
        let text = match key {
            "tweaks" => Some(system::run_tweaks(&["-List"])).filter(|t| !t.contains("\"error\"")).unwrap_or_default(),
            "startup" => Some(system::run_tweaks(&["-Startup"])).filter(|t| !t.contains("\"error\"")).unwrap_or_default(),
            "audio" => crate::jobs::devices(false, None),
            "mic" => crate::jobs::devices(true, None),
            _ => crate::jobs::recycle_bin(false),
        };
        let mut m = MEMO.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(e) = m.iter_mut().find(|e| e.0 == key) { e.2 = false; if !text.is_empty() && e.3 == g { e.1 = Some(text); } }
    };
    let (text, busy, g) = {
        let mut m = MEMO.lock().unwrap_or_else(|e| e.into_inner());
        if !m.iter().any(|e| e.0 == key) { m.push((key, None, false, 0)); }
        let e = m.iter_mut().find(|e| e.0 == key).unwrap();
        let was = (e.1.clone(), e.2, e.3); e.2 = true; was
    };
    match (text, busy) {
        (Some(t), true) => t,
        (Some(t), false) => { std::thread::spawn(move || { unsafe { com() }; make(g) }); t }
        (None, busy) => {
            if busy { let mut left = 750; loop { std::thread::sleep(Duration::from_millis(40)); if !MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|e| e.0 == key && e.2) { break; } left -= 1; if left == 0 { return "{}".into(); } } } else { make(g); }   // (waits while the read runs: answering {} early handed the window an empty list. After 30s the read is stuck (a broken driver), and waiting on would pile up one thread per ask for ever)
            let (stale, now) = { let m = MEMO.lock().unwrap_or_else(|e| e.into_inner()); m.iter().find(|e| e.0 == key).map_or((false, g), |e| (e.1.is_none(), e.3)) };
            if stale && (busy || now != g) { make(now); }   // (a forget came during the read, so its answer was dropped: read again)
            MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|e| e.0 == key).and_then(|e| e.1.clone()).unwrap_or_else(|| "{}".into())
        }
    }
}
pub fn forget(key: &str) { if let Some(e) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().find(|e| e.0 == key) { e.1 = None; e.3 = e.3.wrapping_add(1); } }

// media.rs and jobs.rs talk to Windows through COM: every thread of the hub that may reach them says so first
pub unsafe fn com() { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
// The song, read from Windows (media.rs) and kept
pub fn get_song() -> J { let j = crate::media::cmd("get").and_then(|t| J::strict(&t)).unwrap_or(J::Null); st().song = j.clone(); SONG_AT.store(util::now_ms() as u64, std::sync::atomic::Ordering::Relaxed); j }
pub static SONG_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // when the stored song was read (ms)
/// The song, from the stored read when it is under 400ms old (several windows ask at once after a change), else read fresh
pub fn song_now() -> J { if (util::now_ms() as u64).saturating_sub(SONG_AT.load(std::sync::atomic::Ordering::Relaxed)) < 400 { st().song.clone() } else { get_song() } }
/// After your own next / previous: look every 50ms (for 2s at most) until Windows has the new song (or the same one
/// started again), then tell the windows at once, instead of leaving it to the 1s look above
static CHASE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // the newest chase: older ones stop (fast clicks must not pile up threads)
pub fn chase_song() {
    let (title, pos) = { let h = st(); (h.song.get("title").str().to_string(), h.song.get("pos").num()) };
    let me = CHASE.fetch_add(1, Relaxed) + 1;
    std::thread::spawn(move || { unsafe { com() }; for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        if CHASE.load(Relaxed) != me { return; }
        let s = get_song();
        if s.get("title").str() != title || s.get("pos").num() + 2.0 < pos { tell("song"); return; }
    } });
}
pub static WALKED: AtomicUsize = AtomicUsize::new(0); // files looked at by the scan running now, for its progress count

// config\apps.json; unreadable: kept as `bad` (the next save would overwrite it) and no tiles. Only tiles in lists are kept (text or a null where one belongs is not), or every backup made from it would be refused.
fn load_cfg(path: &str, bad: &str) -> J {
    let mut cfg = util::read_text(path).and_then(|t| J::strict(&t)).filter(|j| j.is_obj()).unwrap_or_else(|| { let _ = std::fs::copy(path, bad); J::Obj(vec![]) });
    for k in ["apps", "games", "folders", "tools"] { let l = settings::list_of(cfg.get(k), |i| i.is_obj()); cfg.put(k, l); }
    if !cfg.get("menus").is_obj() { cfg.put("menus", J::Obj(vec![])); }
    cfg
}
// the hub's state as it is at start (ROOT must be set: the settings and playtime are read from data\)
fn new_hub(cfg: J) -> Hub {
    let items = settings::list_items(&cfg);
    Hub {
        settings: settings::load(), cfg, items, start_apps: vec![], no_admin: vec![], live_accent: String::new(), live_view: J::Obj(vec![]), song: J::Obj(vec![("none".into(), J::Bool(true))]),
        queue: J::Arr(vec![]), app_vols: J::Arr(vec![]), proc_list: J::Arr(vec![]), mem_list: vec![], searches: vec![], search_no: 0, scan: (0, vec![]),
        weather: (String::new(), None, J::Null), cover_cache: HashMap::new(), games: games::Games::load(), pins: system::Pins::default(), detected: None, picking: false, cpu: system::cpu_times(),
    }
}
// Windows says when an app was installed or removed: something changed in a Start menu folder, or among the Store apps' own folders.
// Reading the whole list starts PowerShell, so it is not done on a timer (it was: every 10 minutes, all day).
#[link(name = "kernel32")]
extern "system" { fn FindFirstChangeNotificationW(dir: *const u16, inside: i32, what: u32) -> isize; fn FindNextChangeNotification(h: isize) -> i32; fn WaitForMultipleObjects(n: u32, h: *const isize, all: i32, ms: u32) -> u32; }
struct AppNews { hands: Vec<isize>, again: bool }
impl AppNews {
    fn new() -> Self {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        let menu = r"\Microsoft\Windows\Start Menu";
        Self::on(&[(var("APPDATA") + menu, true), (var("ProgramData") + menu, true), (var("LOCALAPPDATA") + r"\Packages", false)])
    }
    fn on(dirs: &[(String, bool)]) -> Self {
        let hands = dirs.iter().map(|(d, inside)| { let d: Vec<u16> = d.encode_utf16().chain([0]).collect(); unsafe { FindFirstChangeNotificationW(d.as_ptr(), *inside as i32, if *inside { 0x13 } else { 3 }) } }).collect::<Vec<_>>(); // 3 = a file or folder made, renamed or gone; 0x10 = or saved over (an update can point its shortcut somewhere else)
        if hands.iter().any(|h| *h == -1) { return Self { hands: vec![], again: false }; } // (one of them can't be watched: the old timer, below)
        Self { hands, again: true } // (read once more 2 minutes after the start: right at sign-in Windows may not know every app yet)
    }
    // did something change within this time?
    fn changed(&self, within: Duration) -> bool {
        let n = self.hands.len() as u32;
        unsafe { WaitForMultipleObjects(n, self.hands.as_ptr(), 0, within.as_millis() as u32) < n }
    }
    fn listen_again(&self) { for h in &self.hands { if unsafe { WaitForMultipleObjects(1, h, 0, 0) } == 0 { unsafe { FindNextChangeNotification(*h) }; } } }
    // Back when the list should be read again: 10 seconds after a change (an installer makes several), but never within 2 minutes of the
    // last read; once more 2 minutes after that (a Store app's folder can come before the app is ready); and every 6 hours whatever happens.
    fn wait(&mut self, read_at: Instant) {
        if self.hands.is_empty() { std::thread::sleep(Duration::from_secs(600)); return; }
        let changed = self.changed(Duration::from_secs(if self.again { 120 } else { 6 * 3600 }));
        self.again = changed;
        std::thread::sleep(Duration::from_secs(if changed { 10 } else { 0 }).max(Duration::from_secs(120).saturating_sub(read_at.elapsed()))); // (the 2 minutes also if the wait itself ever fails)
        if changed { self.listen_again(); }
    }
}
#[test]
fn a_new_app_is_noticed() {
    let dir = std::env::temp_dir().join(format!("duskscape-news-{}", std::process::id())); std::fs::create_dir_all(dir.join("in")).unwrap();
    let news = AppNews::on(&[(dir.to_string_lossy().into(), true)]); let soon = Duration::from_millis(300);
    assert!(!news.changed(soon)); // nothing yet
    std::fs::write(dir.join("in").join("a.lnk"), "x").unwrap();
    assert!(news.changed(Duration::from_secs(5))); news.listen_again(); while news.changed(soon) { news.listen_again(); } // (settles)
    std::fs::remove_file(dir.join("in").join("a.lnk")).unwrap();
    assert!(news.changed(Duration::from_secs(5))); // and heard a second time
    assert!(AppNews::on(&[("Z:\\no such folder".into(), true)]).hands.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
// Starts the hub: false if the port is taken (duskscape. is running already). `tell` hands "look" / "song" / "reveal" / "quit"
// to the windows (None: there are none).
pub fn start(root: String, port: u16, to_windows: Option<Tell>) -> bool {
    let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", port)) else { return false };
    let _ = ROOT.set(root); PORT.store(port, Relaxed);
    if let Some(t) = to_windows { let _ = TELL.set(t); }
    let _ = std::fs::create_dir_all(data("icons"));
    // config\apps.json is yours and is not published; a fresh copy of duskscape. starts from the empty apps.default.json
    // and the first-run setup fills in that person's own apps, games and folders.
    if !util::exists(&config_file()) { let _ = std::fs::copy(util::join(&[self::root(), "config", "apps.default.json"]), config_file()); }
    let cfg = load_cfg(&config_file(), &util::join(&[self::root(), "config", "apps.bad.json"]));
    let _ = HUB.set(Mutex::new(new_hub(cfg)));
    let _ = std::fs::remove_file(data("quit.flag"));
    for f in util::names(&data("")).unwrap_or_default().iter().filter(|f| f.contains(routes::WAITING)) { let _ = std::fs::remove_file(data(f)); }   // (a theme still being looked at when duskscape. ended)
    // a crash's reason goes in data\hub-crash.log (one request failing does not end duskscape.: only its own thread)
    std::panic::set_hook(Box::new(|why| log_crash(&why.to_string())));
    std::thread::spawn(move || for conn in listener.incoming().flatten() { crate::net::helper(Box::new(move || { unsafe { com() }; answer(conn); })); });
    // Every app in your Start menu (same list Windows search uses for apps), read at start (every 5 seconds until a read works), then when an app comes or goes (AppNews).
    std::thread::spawn(|| { let mut news = AppNews::new(); loop {
        let read_at = Instant::now();
        let (_, out) = util::ps(&["-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8; $a = @(Get-StartApps | Sort-Object Name); $n = @((New-Object -ComObject Shell.Application).NameSpace('shell:AppsFolder').Items() | Where-Object { $_.ExtendedProperty('System.AppUserModel.HostEnvironment') -eq 1 } | ForEach-Object { $_.Path }); ConvertTo-Json @{a=$a;n=$n} -Compress"], &[], 60000);   // (the lock is not held during this run)
        let read = J::strict(out.trim_start_matches('\u{feff}')).unwrap_or(J::Null);
        let apps: Vec<(String, String)> = read.get("a").arr().iter().map(|a| (a.get("Name").str().to_string(), a.get("AppID").str().to_string())).collect();
        let ok = !apps.is_empty();
        if ok { let no_admin = read.get("n").arr().iter().map(|x| x.str().to_string()).collect(); let mut h = st(); h.start_apps = apps; h.no_admin = no_admin; }
        if ok { news.wait(read_at); } else { std::thread::sleep(Duration::from_secs(5)); }
    } });
    std::thread::spawn(|| { games::steam_path(); });   // look Steam up once at start, so steam_dir can answer straight away
    // search-result and preview icons (c-, t-, s-, x-) are only a cache: forget the ones not touched for 30 days (taskbar pins are t-... and are made again when missing)
    std::thread::spawn(|| { let done = data("icons\\.unboxed"); if !util::exists(&done) && util::ps(&["-File", &util::join(&[&self::root(), "scripts", "make-icons.ps1"]), "-Repair"], &[], 60000).0 { let _ = std::fs::write(&done, ""); }   // (once: the icons saved with a grey box round them)
        let old = Duration::from_secs(30 * 86400); for f in util::names(&util::join(&[self::root(), "data", "icons"])).unwrap_or_default() {
        if !(f.starts_with("c-") || f.starts_with("t-") ||f.starts_with("s-") || f.starts_with("x-")) { continue; }
        let p = util::join(&[self::root(), "data", "icons", &f]);
        if std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > old) { let _ = std::fs::remove_file(&p); }
    } });
    // The song is read here the moment Windows says Spotify changed (media::watch), and once a second besides, for
    // everyone; only a change is passed on.
    std::thread::spawn(|| {
        unsafe { com() };
        let (wake, nudged) = std::sync::mpsc::channel();
        let (mut hooks, mut tried) = (crate::media::watch(wake.clone()), Instant::now());
        let (mut key_was, mut pos_was, mut at) = (String::new(), 0.0, Instant::now());
        let mut idle = false; // the last read found no media session at all: look less often
        let mut quick = 0; // after a nudge: a few more looks 100ms apart (Spotify can say "changed" a moment before the new name and cover are there)
        loop {
            // (position is worked out from elapsed time, so a slower look loses nothing)
            match nudged.recv_timeout(Duration::from_millis(if quick > 0 { 100 } else if idle { 2000 } else { 1000 })) {
                Ok(()) => { while nudged.try_recv().is_ok() {} quick = 8; } // (several nudges at once: one read)
                Err(_) => quick = (quick - 1).max(0),
            }
            if hooks.is_none() && tried.elapsed().as_secs() >= 30 { hooks = crate::media::watch(wake.clone()); tried = Instant::now(); }   // (Windows' media service was not up yet at sign-in)
            let song = get_song();
            idle = song.get("none").truthy();
            let (pos, key) = (song.get("pos").num(), J::Obj(song.obj().iter().filter(|f| f.0 != "pos").cloned().collect()).js());
            let expected = pos_was + if song.get("playing").truthy() { at.elapsed().as_secs_f64() } else { 0.0 };
            if key != key_was || (pos - expected).abs() > 2.0 { tell("song"); } // a jump, not the normal ticking along
            (key_was, pos_was, at) = (key, pos, Instant::now());
        }
    });
    std::thread::spawn(|| {
        unsafe { com() };
        std::thread::sleep(Duration::from_secs(20));
        for k in ["tweaks", "startup", "audio", "mic"] { if matches!(k, "tweaks" | "startup") && !st().settings.get("extras").has_str("tweaks") { continue; }   // (that page is off: nobody asks)
            remembered(k); std::thread::sleep(Duration::from_secs(4)); }
    });
    std::thread::spawn(|| loop { std::thread::sleep(Duration::from_secs(60)); games::play_tick(util::now_ms()); system::update_tick(); update::tidy(); });
    true
}
// Closing on purpose ("Close duskscape."): data\quit.flag tells the watchdog not to start duskscape. again. The windows hand a
// Wooting keyboard's lights back and show Windows' taskbar again on their way out (Msg::Quit); with no windows, or if
// they do not answer, the hub just ends.
// a line in data\hub-crash.log, the way the panic hook writes one
pub fn log_crash(what: &str) { if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(data("hub-crash.log")) { let _ = writeln!(f, "{} {what}", util::iso_now()); } }
pub fn quit() {
    let _ = std::fs::write(data("quit.flag"), "");
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(150)); // (the answer "bye" is on its way first)
        if TELL.get().is_some() { tell("quit"); std::thread::sleep(Duration::from_secs(3)); }
        std::process::exit(0);
    });
}

// ---- the web server: one request per connection, each on its own short thread ----
pub struct Req { pub get: bool, pub post: bool, pub url: String, pub ctype: String, pub body: Vec<u8> }
pub struct Resp { pub code: u16, pub ctype: String, pub body: Vec<u8>, pub cache: &'static str, pub long: Long }
// A long answer is made while it is sent, never whole in memory: a file as it is, or a text with files inside (json.rs, J::File) and its indent
pub enum Long { No, File(std::fs::File), Text(J, usize) }
pub fn long(t: J, indent: usize) -> Resp { Resp { long: Long::Text(t, indent), ..json("") } }
impl Resp {
    fn write_to(&mut self, to: &mut impl Write) -> std::io::Result<()> { match &mut self.long { Long::No => to.write_all(&self.body), Long::File(f) => std::io::copy(f, to).map(|_| ()), Long::Text(t, indent) => t.write_to(to, *indent) } }
    // how long it will be: a text is written once to nowhere and counted (the other side must be able to tell that all of it came)
    fn len(&mut self) -> std::io::Result<u64> {
        struct Count(u64); impl Write for Count { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0 += b.len() as u64; Ok(b.len()) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
        if let Long::File(f) = &self.long { return Ok(f.metadata()?.len()); }
        let mut n = Count(0); self.write_to(&mut n)?; Ok(n.0)
    }
}
pub fn send(code: u16, ctype: &str, body: impl Into<Vec<u8>>) -> Resp { Resp { code, ctype: ctype.into(), body: body.into(), cache: "no-store", long: Long::No } }
pub fn json(body: impl Into<Vec<u8>>) -> Resp { send(200, "application/json", body) }
pub fn hang_up() -> Resp { send(0, "", "") } // too much was sent: the line is closed without an answer, as the old hub did
const MOST: usize = (96 << 20) + 1024; // the biggest thing a request may carry: a backup file
const MOST_OTHER: usize = (31 << 20) + 1024; // every other route (the biggest, the wallpaper, takes 30 MB)

// Only duskscape.exe (on this PC) may talk to the hub: the right Host, an Origin / Sec-Fetch-Site that is ours if a browser sent one, and an Origin of ours on every POST.
fn allowed(host: Option<&str>, origin: Option<&str>, site: Option<&str>, post: bool, here: &str) -> bool {
    let ours = format!("http://{here}");
    let from_web = origin.is_some_and(|o| o != ours) || site.is_some_and(|s| s != "same-origin" && s != "none");
    host == Some(here) && !from_web && !(post && origin != Some(ours.as_str()))
}
// What a request's head says: the request line, the headers that matter, and the biggest body this target may carry.
struct Head { method: String, target: String, host: Option<String>, origin: Option<String>, site: Option<String>, length: usize, cap: usize, ctype: String }
fn parse_head(head: &str) -> Head {
    let mut first = head.split("\r\n").next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("").to_string());
    let header = |name: &str| head.split("\r\n").skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string()));
    let length = header("content-length").and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    let cap = if ["/backup/restore", "/theme/", "/widget/add"].iter().any(|p| target.starts_with(p)) { MOST } else { MOST_OTHER };   // (a theme file may be 64 MB: its routes check that themselves)
    Head { method, target, host: header("host"), origin: header("origin"), site: header("sec-fetch-site"), length, cap, ctype: header("content-type").unwrap_or_default() }
}
// the tests that use data\: one folder for them all (ROOT is set once), one test at a time, each emptying it when done
#[cfg(test)]
fn test_root() -> (MutexGuard<'static, ()>, std::path::PathBuf) {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join(format!("duskscape-t-root-{}", std::process::id()));
    let _ = ROOT.set(d.to_string_lossy().into_owned()); let _ = std::fs::create_dir_all(d.join("data"));
    (one, d)
}
#[cfg(test)]
mod tests {
    use super::{allowed, load_cfg, parse_head};
    const H: &str = "127.0.0.1:4777";
    const O: &str = "http://127.0.0.1:4777";
    #[test]
    fn a_hand_edited_tile_list_still_loads() {
        let d = std::env::temp_dir().join(format!("duskscape-t-cfg-{}", std::process::id())); let _ = std::fs::create_dir_all(&d);
        let (p, b) = (d.join("a.json").to_string_lossy().into_owned(), d.join("b.json").to_string_lossy().into_owned());
        std::fs::write(&p, b"{\"apps\":[{\"id\":\"a\",\"name\":\"Caf\xe9\"}],\"games\":\"x\",\"tools\":[null,{\"id\":\"t\"}]}").unwrap();   // (saved as ANSI: one letter is not UTF-8)
        let c = load_cfg(&p, &b);
        assert_eq!((c.get("apps").at(0).get("id").str(), c.get("games").js().as_str(), c.get("tools").arr().len(), super::util::exists(&b)), ("a", "[]", 1, false));
        std::fs::write(&p, "{\"apps\":[{").unwrap();
        assert!(load_cfg(&p, &b).get("apps").arr().is_empty() && super::util::exists(&b));
        let _ = std::fs::remove_dir_all(&d);
    }
    // Trying themes one after another, then "Put my old look back": the look from before the FIRST one comes back, and the
    // first theme's picture is not carried onto the second. (The hub is made on an empty folder: no other test starts one.)
    #[test]
    fn the_old_look_survives_several_themes() {
        use super::{routes::handle, st, Req};
        const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        let (_one, d) = super::test_root(); let _ = super::HUB.set(std::sync::Mutex::new(super::new_hub(load_cfg("", ""))));
        let post = |url: &str, body: String| handle(&mut Req { get: false, post: true, url: url.into(), ctype: String::new(), body: body.into_bytes() }).body.starts_with(b"{\"bad\"");   // (true: refused)
        let theme = |b: String| post("/theme/check", b) || post("/theme/use", String::new());   // (looked at, then used, as the windows do)
        let now = |k: &str| st().settings.get(k).clone();
        let (accent, decor) = (now("accent"), now("decor"));
        assert!(!theme(format!(r##"{{"duskscapeTheme":1,"accent":"#ff0000","pictures":{{"0123456789.png":{{"type":"image/png","data":"{PNG}"}}}},"decor":[{{"id":"a","t":"pic","file":"0123456789.png"}}]}}"##)));
        assert_eq!((now("accent").str(), now("decor").arr().len()), ("#ff0000", 1));
        assert!(!theme(r##"{"duskscapeTheme":1,"accent":"#00ff00","decor":[]}"##.into()));
        assert_eq!((now("accent").str(), now("decor").arr().len()), ("#00ff00", 0));   // the first theme's picture is gone
        assert!(!post("/theme/undo", String::new()));
        assert!(now("accent") == accent && now("decor") == decor && super::routes::handle(&mut Req { get: true, post: false, url: "/theme/undo".into(), ctype: String::new(), body: vec![] }).body.starts_with(b"{\"on\":false"));
        assert!(!theme(r##"{"duskscapeTheme":1,"accent":"#0000ff"}"##.into()));
        assert!(!post("/theme/forget", String::new()));
        assert!(post("/theme/undo", String::new()) && now("accent").str() == "#0000ff");   // forgotten: nothing to go back to, the look on screen stays
        // your own pictures stay through themes: one with the id a theme's thing has, and one added after the first theme
        let pic = |id: &str, f: &str| super::util::obj(vec![("id", super::J::s(id)), ("t", super::J::s("pic")), ("file", super::J::s(f))]);
        let files = || now("decor").arr().iter().map(|d| d.get("file").str().to_string()).collect::<Vec<_>>();
        st().settings.put("decor", super::J::Arr(vec![pic("d1", "aaaaaaaaaa.png")])); st().settings.put("wallLayers", super::J::Arr(vec![super::J::s("aaaaaaaaaa.png")]));
        let with_pic = format!(r##"{{"duskscapeTheme":1,"wallpaper":null,"pictures":{{"0123456789.png":{{"type":"image/png","data":"{PNG}"}}}},"decor":[{{"id":"d1","t":"pic","file":"0123456789.png"}}]}}"##);
        assert!(!theme(with_pic));
        assert!(files().len() == 2 && files()[1] == "aaaaaaaaaa.png");
        let more = now("decor").arr().iter().cloned().chain([pic("d9", "bbbbbbbbbb.png")]).collect(); st().settings.put("decor", super::J::Arr(more));
        assert!(!theme(r##"{"duskscapeTheme":1,"decor":[]}"##.into()));
        assert_eq!(files(), ["aaaaaaaaaa.png", "bbbbbbbbbb.png"]);
        assert!(!post("/theme/undo", String::new()) && files() == ["aaaaaaaaaa.png"] && now("wallLayers").arr().len() == 1);
        // what a theme changes and what it leaves alone, and all of it back after
        let j = |t: &str| super::J::parse(t);
        for (k, v) in [("slideDir", r#""C:\\pics""#), ("wallVideo", r#""C:\\v.mp4""#), ("wallRings", r#""bars""#), ("shuffle", r#""each""#), ("beta", r#"["flyin","artcolor"]"#), ("layout", r#""blank""#), ("blankParts", r#"["clock","apps"]"#)] { st().settings.put(k, j(v)); }
        let look = || super::look::look_keys().map(|k| (k, now(k).js())).collect::<Vec<_>>();
        let before = look();
        assert!(!theme(r##"{"duskscapeTheme":1,"accent":"#123456"}"##.into()));   // (says nothing of the background, the switches or the layout: yours stay)
        assert!(look().iter().zip(&before).all(|(a, b)| a == b || a.0 == "accent"));
        assert!(!theme(format!(r##"{{"duskscapeTheme":1,"wallpaper":{{"type":"image/png","data":"{PNG}"}},"wallRings":"","layout":"blank","blankParts":["music"],"looks":["big"],"pictures":{{"0123456789.png":{{"type":"image/png","data":"{PNG}"}}}},"decor":[{{"id":"d1","t":"pic","file":"0123456789.png"}}]}}"##)));
        assert_eq!((now("wallpaper").str(), now("slideDir").str(), now("wallVideo").str(), now("wallLayers").arr().len()), ("image/png", "", "", 0));   // its own background: yours would play over it
        assert_eq!((now("wallRings").str(), now("shuffle").str(), now("beta").js().as_str(), now("blankParts").js().as_str()), ("bars", "", r#"["flyin","big"]"#, r#"["music"]"#));   // the circle of bars and the switches a theme may not touch stay
        assert!(files().len() == 2 && files()[1] == "aaaaaaaaaa.png");
        assert!(!theme(r#"{"duskscapeTheme":1,"wallRings":"silk"}"#.into()) && now("wallpaper").str() == "image/png");   // (nothing said: the picture stays)
        assert!(!theme(r#"{"duskscapeTheme":1,"wallpaper":""}"#.into()) && now("wallpaper").str().is_empty());
        assert!(!post("/theme/undo", String::new())); assert_eq!(look(), before);
        // a preset: saved with its picture, still there after a reset and other themes, all of it back when used, gone only when deleted
        let ask = |get: bool, url: &str, body: &[u8]| super::J::parse(&String::from_utf8_lossy(&handle(&mut Req { get, post: !get, url: url.into(), ctype: String::new(), body: body.to_vec() }).body));
        std::fs::write(super::data("wallpaper.img"), b"my picture").unwrap(); st().settings.put("wallpaper", super::J::s("image/png"));
        st().settings.put("wallVideo", super::J::s("")); st().settings.put("shuffle", super::J::s("")); st().settings.put("beta", super::J::parse(r#"["flyin","big","vinyl"]"#));
        let mine = look(); let l = ask(false, "/preset/save", b""); st().settings.put("beta", super::J::parse(r#"["flyin","big","visualizer"]"#)); /* (the record, not the bars, when it is used) */ let id = l.get("presets").at(0).get("id").str().to_string();
        let pic = super::util::join(&[&super::data("presets"), &format!("{id}.jpg")]); ask(false, &format!("/preset/{id}/shot"), b"not a picture"); assert!(!super::util::exists(&pic)); ask(false, &format!("/preset/{id}/shot"), &[0xff, 0xd8, 0xff, 1]); assert!(super::util::exists(&pic));
        assert_eq!((l.get("presets").arr().len(), l.get("presets").at(0).get("name").str()), (1, "My look 1"));
        assert!(!post("/theme/reset", String::new()) && !theme(format!(r##"{{"duskscapeTheme":1,"accent":"#abcdef","wallpaper":{{"type":"image/png","data":"{PNG}"}},"decor":[]}}"##)) && !post("/theme/forget", String::new()));
        assert!(look() != mine && std::fs::read(super::data("wallpaper.img")).unwrap() != b"my picture");
        assert_eq!(ask(false, &format!("/preset/{id}/name"), br#"{"name":" Rainy \u0001night "}"#).get("presets").at(0).get("name").str(), "Rainy night"); assert!(!ask(false, &format!("/preset/{id}/name"), br#"{"name":"  "}"#).get("bad").str().is_empty()); // (renamed; the look in it, below, is the same)
        assert!(!post(&format!("/preset/{id}/use"), String::new()) && look() == mine && std::fs::read(super::data("wallpaper.img")).unwrap() == b"my picture");
        assert_eq!(ask(false, "/preset/save", b"").get("presets").at(1).get("name").str(), "My look 1");
        assert!(ask(false, &format!("/preset/{id}/delete"), b"").get("presets").arr().len() == 1 && post(&format!("/preset/{id}/use"), String::new()));
        ask(false, &format!("/preset/{id}/shot"), &[0xff, 0xd8, 0xff, 1]); assert!(!super::util::exists(&pic)); // (a picture that comes after its preset was deleted stays nowhere)
        // ...and with its video, though the file it was chosen from is gone; the copy goes with the preset, but not from under the screen
        let clip = super::data("clip.mp4"); std::fs::write(&clip, b"a video").unwrap(); st().settings.put("wallVideo", super::J::s(&clip));
        let l = ask(false, "/preset/save", b""); let id = l.get("presets").arr().last().unwrap().get("id").str().to_string(); let own = super::util::join(&[&super::data("presets"), &format!("{id}.mp4")]);
        std::fs::remove_file(&clip).unwrap(); assert!(!ask(false, "/preset/save", b"").get("bad").str().is_empty()); /* (not saved without it, silently) */ st().settings.put("wallVideo", super::J::s(""));
        assert!(!post(&format!("/preset/{id}/use"), String::new()) && now("wallVideo").str() == own && std::fs::read(&own).unwrap() == b"a video");
        ask(false, &format!("/preset/{id}/delete"), b""); assert!(super::util::exists(&own)); st().settings.put("wallVideo", super::J::s(""));
        assert!(!post("/theme/forget", String::new())); st().settings.put("wallpaper", super::J::s(""));
        let l = ask(false, "/preset/save", b""); let n = l.get("presets").arr().last().unwrap().get("id").str().to_string(); ask(false, &format!("/preset/{n}/delete"), b""); assert!(!super::util::exists(&own));
        // an exported look says when it has no picture behind it, but not when one was only left out; layout Empty takes its parts along
        let whole = |mut r: super::Resp| { let mut b = vec![]; r.write_to(&mut b).unwrap(); assert_eq!(r.len().unwrap(), b.len() as u64); b };
        let export = || super::J::parse(&String::from_utf8_lossy(&whole(handle(&mut Req { get: false, post: true, url: "/theme/export".into(), ctype: String::new(), body: vec![] }))));
        for (video, slides, has, note) in [("", "", true, false), ("", "C:\\pics", false, true), ("C:\\not-here.mp4", "", false, true)] {
            { let mut h = st(); h.settings.put("wallVideo", super::J::s(video)); h.settings.put("slideDir", super::J::s(slides)); h.settings.put("decor", j("[]")); h.settings.put("wallLayers", j("[]")); }
            let t = export(); assert_eq!((t.has("wallpaper"), t.has("wallpaperNote")), (has, note), "{video} {slides}");
            assert_eq!(t.get("blankParts").js(), r#"["clock","apps"]"#); assert!(super::look::clean_theme(&t, &super::J::Null).is_ok());
        }
        st().settings.put("layout", super::J::s("split")); assert!(!export().has("blankParts"));
        // "Skip for now" before the setup's search is done counts; picks from lists it never sent do not
        let code = |url: &str, body: String| handle(&mut Req { get: false, post: true, url: url.into(), ctype: String::new(), body: body.into_bytes() }).code;
        assert_eq!((code("/setup", r#"{"apps":[],"games":[0],"folders":[]}"#.into()), now("setupDone").js().as_str()), (409, "false"));
        assert_eq!((code("/setup", r#"{"apps":[],"games":[],"folders":[]}"#.into()), now("setupDone").js().as_str()), (200, "true"));
        // the setup's taskbar line puts duskscape.'s taskbar on (once) or off, and leaves the other extras alone
        st().settings.put("extras", j(r#"["queue"]"#));
        for (on, want) in [(true, r#"["queue","taskbar"]"#), (true, r#"["queue","taskbar"]"#), (false, r#"["queue"]"#)] {
            assert_eq!((code("/setup", format!(r#"{{"apps":[],"games":[],"folders":[],"bar":{on}}}"#)), now("extras").js().as_str()), (200, want));
        }
        // a desktop file's tile is on Home, hiding takes it off, and removing it leaves the real file alone
        let real = d.join("note.txt"); std::fs::write(&real, "x").unwrap();
        st().settings.put("files", super::J::Arr(vec![super::util::obj(vec![("id", super::J::s("f-note")), ("name", super::J::s("note.txt")), ("run", super::J::Str(real.to_string_lossy().into_owned()))])])); st().settings.put("hidden", j("[]"));
        let listed = || ask(true, "/home.json", b"").get("files").arr().len();
        assert_eq!(listed(), 1); st().settings.put("hidden", j(r#"["f-note"]"#)); assert_eq!(listed(), 0);
        assert!(!post("/file/remove/f-note", String::new()) && now("files").arr().is_empty() && real.exists());
        // a hidden game added again is shown again, by the id it is there under
        let game = d.join("a.lnk"); std::fs::write(&game, "x").unwrap(); let p = super::J::Str(game.to_string_lossy().into_owned());
        st().settings.put("games", super::J::Arr(vec![super::util::obj(vec![("id", super::J::s("g-mine")), ("name", super::J::s("A")), ("run", p.clone())])])); st().settings.put("hidden", super::J::Arr(vec![super::J::s("g-mine"), super::J::s("other")]));
        assert_eq!(code("/game/add", format!("{{\"p\":{}}}", p.js())), 200);
        assert_eq!((now("hidden").js().as_str(), now("games").arr().len()), (r#"["other"]"#, 1));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn the_request_head() {
        let big = parse_head("POST /backup/restore HTTP/1.1\r\nHost: 127.0.0.1:4777\r\nContent-Length: 52428800");
        assert!(big.length <= big.cap && big.method == "POST" && big.target == "/backup/restore");   // 50 MB restore: allowed
        let s = parse_head("POST /settings HTTP/1.1\r\ncontent-length: 41943040");
        assert!(s.length > s.cap);   // 40 MB settings: over
        let t = parse_head("POST /theme/check HTTP/1.1\r\ncontent-length: 41943040");
        assert!(t.length <= t.cap);   // a 40 MB theme (one with a video inside): allowed
        assert_eq!(parse_head("GET /x HTTP/1.1\r\nContent-Length: abc").length, 0);
        let h = parse_head("GET /host: HTTP/1.1\r\nHost: 127.0.0.1:4777\r\nOrigin: http://127.0.0.1:4777\r\nSec-Fetch-Site: none");
        assert_eq!((h.host.as_deref(), h.origin.as_deref(), h.site.as_deref()), (Some(H), Some(O), Some("none")));
        assert_eq!(parse_head("GET /origin: HTTP/1.1").origin, None);   // the request line is not a header
    }
    #[test]
    fn the_request_gate() {
        assert!(allowed(Some(H), None, None, false, H));                       // duskscape.exe GET: no Origin
        assert!(allowed(Some(H), Some(O), None, true, H));                     // duskscape.exe POST with our Origin
        assert!(allowed(Some(H), Some(O), Some("same-origin"), true, H));      // our own page
        assert!(allowed(Some(H), None, Some("none"), false, H));               // typed into the address bar
        assert!(!allowed(Some(H), Some("http://evil.example"), None, false, H)); // foreign origin
        assert!(!allowed(Some(H), None, None, true, H));                       // POST without Origin
        assert!(!allowed(Some(H), None, Some("cross-site"), false, H));        // a site pointing at us
        assert!(!allowed(Some("evil.example:4777"), None, None, false, H));    // wrong host (DNS rebinding)
        assert!(!allowed(None, Some(O), None, true, H));                       // no Host
    }
}
fn answer(mut conn: std::net::TcpStream) {
    let _ = conn.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = conn.set_write_timeout(Some(Duration::from_secs(30)));   // (a backup goes straight on to where it is saved: a USB stick can stop for a while)
    let _ = conn.set_nodelay(true);
    let (mut all, mut buf) = (Vec::new(), [0u8; 16384]);
    let started = Instant::now();
    let head_end = loop {
        if started.elapsed() > Duration::from_secs(60) { return; }
        if let Some(at) = all.windows(4).position(|w| w == b"\r\n\r\n") { break at; }
        match conn.read(&mut buf) { Ok(n) if n > 0 && all.len() < 65536 => all.extend_from_slice(&buf[..n]), _ => return }
    };
    let h = parse_head(&String::from_utf8_lossy(&all[..head_end]));
    let (method, target, length) = (h.method.as_str(), h.target.as_str(), h.length);
    let mut body = all[head_end + 4..].to_vec();
    // Only duskscape.exe (on this PC) may talk to the hub, so a website can't make it launch things.
    let here = format!("127.0.0.1:{}", port());
    // a browser always adds Origin / Sec-Fetch-Site: if either is there it must be ours (duskscape.exe and curl send neither, or only our Origin)
    let mut resp = if !allowed(h.host.as_deref(), h.origin.as_deref(), h.site.as_deref(), method == "POST", &here) { send(403, "text/plain", "no") }
        else if length > h.cap { hang_up() }
        else {
            let limit = Duration::from_secs(if target.starts_with("/backup/restore") { 120 } else { 60 }); // (a slow trickle can't hold a thread for ever)
            body.reserve_exact(length.saturating_sub(body.len()));   // (a buffer that doubles as it fills takes up to three times a picture's size)
            while body.len() < length { if started.elapsed() > limit { return; } match conn.read(&mut buf) { Ok(n) if n > 0 => body.extend_from_slice(&buf[..n]), _ => return } }
            body.truncate(length);
            // the queue cover's ?k= holds a song name that may carry %26 / %23 / %2B: the route decodes it itself, after splitting
            match if target.starts_with("/queue/cover/") { Some(target.to_string()) } else { util::decode(target) } {
                Some(url) => routes::handle(&mut Req { get: method == "GET", post: method == "POST", url, ctype: h.ctype.clone(), body }),
                None => send(400, "text/plain", "bad"),
            }
        };
    if resp.code == 0 { return; }
    let len = resp.len().unwrap_or_else(|_| { resp = send(500, "text/plain", "could not read"); resp.body.len() as u64 });   // (a file in it is gone or locked)
    let reason = match resp.code { 200 => "OK", 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", 409 => "Conflict", 410 => "Gone", 413 => "Payload Too Large", 500 => "Internal Server Error", 415 => "Unsupported Media Type", 503 => "Service Unavailable", _ => "" };
    let head = format!("HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nCache-Control: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", resp.code, resp.ctype, resp.cache, len);
    if conn.write_all(head.as_bytes()).and_then(|_| resp.write_to(&mut conn)).is_err() { return; }
    // let the other side read it all before the line closes (an unread request body would cut the answer short)
    let _ = conn.shutdown(std::net::Shutdown::Write);
    let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
    while matches!(conn.read(&mut buf), Ok(n) if n > 0) {}
}
