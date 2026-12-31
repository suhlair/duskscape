// duskscape.'s own windows. Rebuild after changes: double-click build.bat in this "app" folder.
//
// What this does:
//   * the main screen (nhome.rs) on the chosen monitor, sized to that monitor's work area (everything except the
//     taskbar strip), drawn with Direct2D like every other window here (no web page anywhere)
//   * on every other monitor, a plain backdrop window (nbg.rs) with a "Move duskscape. here" button
//   * those all stay BEHIND every other window, like the desktop does
//   * optionally: duskscape.'s own taskbar (nbar.rs) along the bottom of every monitor, in the strip the Windows taskbar
//     normally uses. The Windows one is only hidden (not changed) and is shown again whenever the bar is off,
//     duskscape. closes, or the hub stops answering.
//   * optionally: a tap of the Windows key opens duskscape.'s search instead of the Start menu
// The windows tell each other things through Msg (below), sent on the event loop.
#![windows_subsystem = "windows"] // no black console window

mod hub; // the hub: settings and data files, the PowerShell helpers, and the answers to every window on 127.0.0.1:4777 (hub\mod.rs)
mod media; // music and sound for the hub (media.rs)
mod spotify; // Spotify's "Next up" queue for the hub (spotify.rs)
mod jobs; // small jobs for the hub: sound devices, Recycle Bin (jobs.rs)
// perch2: the windows drawn with Direct2D instead of web pages (so far: the taskbar)
mod gfx; // drawing, text and pictures (gfx.rs)
mod json; // reading the hub's answers (json.rs)
mod net; // asking the hub, from the native windows (net.rs)
mod nbar; // the taskbar (nbar.rs; was pages\bar.html)
mod nbg; // the other monitors' backdrops (nbg.rs; was pages\bg.html)
mod nprev; // the strip of window previews above the taskbar (nprev.rs; was pages\preview.html)
mod nsnap; // snap layouts: a window into a half or a quarter of the screen above the taskbar (nsnap.rs)
mod npop; // perch2's own right-click menus and the volume mixer (npop.rs; were Windows' plain menus)
mod nshell; // Windows' own desktop menu as a list, drawn by npop.rs (nshell.rs)
mod tray; // the programs in Windows' notification area, for the taskbar's "^" (tray.rs)
mod nnotify; // the taskbar clock's panel: a calendar and Windows' notifications (nnotify.rs)
mod nsearch; // the search panel (nsearch.rs)
mod nclip; // clipboard history + screenshot button for the search (nclip.rs)
mod nsettings; // the search's Settings tab (nsettings.rs)
mod profiles; // per-game profiles: taskbar, Windows key and what closes, by the game's program (profiles.rs)
mod npages; // the Settings and Tweaks pages (npages.rs)
mod ndecor; // the things added in Edit look (text, shapes, lines, icons, pictures) and your own fonts (ndecor.rs)
mod npieces; // the live pieces Edit look adds: PC stats, and what the pieces on the other monitors show (npieces.rs)
mod neditor; // Edit look: per-part styles read by the native drawing, and the editor itself (neditor.rs; was editor.js)
mod ncontrols; // small native controls for the native pages: text box and area, drop-down, slider, switch, Windows' pickers (ncontrols.rs)
mod nsetup;
mod ntour; // the first-run setup, and the card it and the scan results sit in (nsetup.rs; was pages\main\js\setup.js)
mod ninstall; // duskscape-setup.exe's window, and removing duskscape. (ninstall.rs)
mod nscan; // the file scans and their results (nscan.rs; was pages\main\js\tools.js)
mod nsheet; // the System page's closer looks at memory and disk (nsheet.rs)
mod nwidgets; // Home's widgets: weather, to-do, calendar (nwidgets.rs; was extras.js drawWidgets)
mod nhome; // the main screen: every page, and what opens over them (nhome.rs)
mod wooting; // a Wooting keyboard's lights following the album cover (wooting.rs)
mod neon; // Style "Neon": its sharp shapes, stars and glitch (neon.rs)
mod anim; // animations: values gliding to their target, for every window (anim.rs)
mod nglow;
mod nink;
mod nrain; // rain on the glass, over any background (nrain.rs, rain.hlsl)
mod nplanes; // a still background kept in three bytes a pixel (nplanes.rs, planes.hlsl)
mod nascii; // the background drawn in letters (nascii.rs, ascii.hlsl)
mod nrings; // the music rings: a silk or chrome background that moves with the sound (nrings.rs, rings.hlsl)
mod ncopy; // a background video much bigger than the screen, copied once at the size it is shown (ncopy.rs)
mod nh264; // a plain H.264 video decoded with as few pictures as it needs (nh264.rs)
mod nmp4; // an MP4 file read without Windows' own reader and all it keeps in memory (nmp4.rs)
mod nwall; // the background you chose: a picture, a slideshow or a video, how it moves, the beat, specks, the time of day (nwall.rs)

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
};

const DARK: (u8, u8, u8, u8) = (11, 11, 13, 255); // window background colour, so there is no white flash at start
const BAR_HEIGHT: i32 = 48; // (at 100% zoom) only used if Windows has no taskbar strip reserved (taskbar set to auto-hide)

#[derive(Debug, Clone)]
enum Msg {
    Search,
    WinKey, // the Windows key tapped on its own
    Pin(bool), // true = sent by the main screen, false = by a backdrop showing the search
    Move(usize),
    Taskbar(bool),
    Focus(isize),
    FocusTop(Vec<isize>), // an app with several windows clicked on the bar: the one you used last comes forward
    Close(isize),
    MinimizeOn(usize), // the taskbar's "Minimise all windows": only the windows on that bar's monitor
    MinimizeAll, // a click beside the open search: every window on every monitor, only duskscape. left
    Peek,
    Hide, // the taskbar menu's "Hide duskscape.": Windows' own desktop and taskbar until the Windows key (or "Show duskscape.")
    Settings,
    SettingsOn(&'static str),          // ...open on that tab (the taskbar's menus: "taskbar")
    Repaint,                           // the main screen's colours or music changed: taskbars and backdrops look again now
    LiveArt(String, Vec<u8>, Option<(u32, u32, Vec<u8>)>), // the main screen just drew this cover version (its bytes, its blurred background as a gfx::Px: w, h, pixels): taskbars crossfade on the same frame (the hub's round trip lagged a moment, an edge)
    Song,                              // the hub saw the song change: the main screen and taskbars read it again now
    Reveal,                            // the hub is about to open something: step back and bring its window forward
    Quit,                              // the hub was told to close duskscape. (POST /quit): lights and Windows' taskbar back, then end
    Front,                             // taskbar menu "Show duskscape.": bring the main screen in front of everything
    ShellMenu(u32, bool),              // Windows' desktop menu was read (nshell.rs): which reading, and did it work
    DeskMenu,                          // show Windows' own desktop right-click menu at the mouse
    Preview(String, i32, Vec<isize>),  // hovering a taskbar icon: which bar, where along it, which windows
    PreviewOff,
    PreviewKeep,
    AutoHide(bool),                    // the main screen's page wants the taskbar to slide away until the mouse reaches the bottom
    HomeJob(String),                   // a backdrop's Settings asks the main screen for the setup, a setting or a scan (nhome.rs job)
    Show(isize),                      // picked a window in the preview: bring it forward
    Snap(isize, usize, usize),         // a snap layout picked for a window (preview, icon's menu): which window, layout (nsnap.rs), bar's monitor
    Kill(isize),                       // "End task" on a taskbar icon: stop that window's program outright
    Pop(npop::Owner, Vec<String>),     // show duskscape.'s own menu at the mouse with these lines ("-" = a divider, "✓ " = the one in use)
    QueueCovers(f32, Vec<(String, String)>), // Home's queue was read (its monitor's scale, title and artist): fetch its covers before it is opened
    PopPick(npop::Owner, usize),       // ...and the line picked, back to whoever asked
    PopClose,                          // a click outside the menu or mixer
    Mixer,                             // the per-program volume mixer at the mouse (Home's volume, the "^" panel's Mixer button)
    Tray,                              // the taskbar's "^": sound and the background programs' icons at the mouse (npop.rs, tray.rs)
    Clock,                             // the taskbar's clock: the calendar and Windows' notifications at the mouse (npop.rs, nnotify.rs)
    Online(bool),                      // this PC has a network connection (Wi-Fi or cable) or has just lost it: the taskbars show it
    GameMode(bool, Vec<String>),       // Settings > Game mode: on or off, and the programs (process names, lower case) it closes
    Net(usize, String, Vec<u8>),       // an answer from the hub for a native window: (its monitor, what was asked, the body)
    WallFrame(usize),                   // the video background has a new frame (nwall.rs): the screens showing it draw it
    Due,                               // the background's next frame is due (nwall.rs Clock): the tick asks for it
    WinEvent(bool),                    // Windows says another program's window changed (events.rs): the tick runs now; true = the window list too
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Main,
    Backdrop,
    Bar,
    Preview, // the little strip of window previews above the taskbar; behaves like the bar (on top, never takes focus)
}

static WINKEY: AtomicBool = AtomicBool::new(false); // catch the Windows key?
static PINNED: AtomicBool = AtomicBool::new(true); // main window held behind everything?
// The monitor the main screen is really on: the chosen one (settings.monitor), or the first when that one is off or unplugged.
// (never set in a snapshot run: then the setting is the answer)
static MAIN_AT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
pub fn main_monitor(s: &json::J) -> usize { match MAIN_AT.load(Relaxed) { usize::MAX => s.get("monitor").num() as usize, m => m } }
static RAISED: AtomicIsize = AtomicIsize::new(0); // a backdrop brought forward to show the search on its monitor (0 = none)
static SCREEN_OFF: AtomicBool = AtomicBool::new(false); // Windows has switched the screens off (window_rules): nothing is drawn for nobody
static WIN_HELD: AtomicBool = AtomicBool::new(false); // the Windows key is physically down (and hidden from Windows so far)
static WIN_SENT: AtomicBool = AtomicBool::new(false); // ...and we have since told Windows about it, because a combo followed
static START_ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // when Windows' own Start menu or search was last asked for on purpose (Ctrl+Windows, Win+S...)
static WIN_TIME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // when we last saw it held
thread_local! { static PROXY: RefCell<Option<EventLoopProxy<Msg>>> = RefCell::new(None); }
// The Windows-key listener lives on its own thread (see key_thread), so it reaches the window code through this.
static KEY_PROXY: std::sync::OnceLock<std::sync::Mutex<EventLoopProxy<Msg>>> = std::sync::OnceLock::new();
static HOTKEY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); // Settings > Search key: what is held << 16 | the key (0: none)
static HOTKEY_WANTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); // ...set by the tick: what Windows should be listening for right now
static HOTKEY_TAKEN: AtomicBool = AtomicBool::new(false); // another program already has it
static HOOK_WANTED: AtomicBool = AtomicBool::new(false); // set by the tick: should the listener be installed right now?
static HOOK_RENEW: AtomicBool = AtomicBool::new(false); // a press got past the listener: install it again at once, not at its next half minute (every press until then went to Windows' own search)
static HOOK_SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // when the listener was last asked about any key, and how late at worst (ms): for the log when a press got past it
static HOOK_LATE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static WIN_CTRL: AtomicBool = AtomicBool::new(false);    // Ctrl was held when the Windows key went down
static WIN_ALT: AtomicBool = AtomicBool::new(false);     // Alt was held when the Windows key went down (Alt+Windows: Windows' own Start and taskbar)

// ---- the rest of the app, one file per job (pasted in here by include!, so all of it shares one scope) ----
include!("win32.rs"); // The Windows calls duskscape. needs, declared by hand (no extra library to keep in step), and two small text helpers.
include!("monitors.rs"); // Monitors, and the real Windows taskbar (only ever hidden or shown, never changed).
include!("other_windows.rs"); // Other programs' windows: the list for duskscape.'s taskbar, and bringing a newly opened program to the front.
include!("keys.rs"); // The Windows-key listener: a tap opens duskscape.'s search, Windows+something still works.
include!("windows.rs"); // duskscape.'s own windows: their layout rules, placing them, memory.
include!("events.rs"); // Windows telling us the moment a window changes, so the tick need not keep asking.

// Is this PC on any network (Wi-Fi or cable)? Windows' own answer, checked every 3 seconds on its own thread; only a change
// is passed on (Msg::Online), and the taskbars then show a small crossed-out Wi-Fi icon while there is none.
fn watch_network(proxy: EventLoopProxy<Msg>) {
    std::thread::spawn(move || unsafe {
        use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NetworkListManager};
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(nlm) = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL) else { return };
        let mut was = true;
        loop {
            let on = nlm.IsConnected().map(|b| b.as_bool()).unwrap_or(true); // (if Windows can't say, assume all is well)
            if on != was { was = on; if proxy.send_event(Msg::Online(on)).is_err() { return; } }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

// A developer's timing log: on only when data\prof.on exists at start; every 30s data\prof.txt gets how often and how
// long each part of the event loop ran. Off, it costs one check of a flag.
static PROF_ON: AtomicBool = AtomicBool::new(false);
thread_local! { static PROF: std::cell::RefCell<(Option<Instant>, std::collections::BTreeMap<&'static str, (u32, f64, f64)>)> = Default::default(); }
fn prof(name: &'static str, t0: Instant) {
    if !PROF_ON.load(Relaxed) { return; }
    PROF.with(|p| {
        let mut p = p.borrow_mut();
        let ms = t0.elapsed().as_secs_f64() * 1000.0; let e = p.1.entry(name).or_default(); e.0 += 1; e.1 += ms; e.2 = e.2.max(ms); // (and the slowest one: a stutter is one long frame, not the average)
        if p.0.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(30) {
            let txt: String = p.1.iter().map(|(k, (n, ms, top))| format!("{k}: {n} times, {ms:.1} ms, slowest {top:.1} ms\n")).collect();
            if let Some(f) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("data").join("prof.txt"))) { let _ = std::fs::write(f, txt); }
            p.1.clear(); p.0 = Some(Instant::now());
        }
    });
}
struct Prof(&'static str, Instant); // (times the block it lives in)
impl Drop for Prof { fn drop(&mut self) { prof(self.0, self.1) } }
// Windows' own Start menu or search, by its program
// Windows' own Start or search has just come in front: what duskscape. does about it. asked: on purpose, a moment ago; kept: on purpose, and nothing else was used since;
// chasing: duskscape. is already taking over from it; ours: duskscape.'s search was open in front, so this is the Windows key's second press, which the listener missed
#[derive(Debug, PartialEq)]
enum StartIs { Wanted, SecondPress, Chased, Unasked }
fn start_is(asked: bool, kept: bool, chasing: bool, ours: bool) -> StartIs { if asked || kept { StartIs::Wanted } else if chasing { StartIs::Chased } else if ours { StartIs::SecondPress } else { StartIs::Unasked } }
#[test] fn windows_search_asked_for_stays() {
    assert_eq!(start_is(true, false, false, false), StartIs::Wanted); assert_eq!(start_is(false, true, false, false), StartIs::Wanted); // (it lost the front and came back later than a moment: still wanted)
    assert_eq!(start_is(false, false, false, true), StartIs::SecondPress); assert_eq!(start_is(false, false, true, true), StartIs::Chased); // (taken from it once, not again at each look: that shut and opened duskscape.'s)
    assert_eq!(start_is(false, false, false, false), StartIs::Unasked);
}
fn is_start(exe: &str) -> bool { let e = exe.to_lowercase(); e.ends_with("\\searchhost.exe") || e.ends_with("\\startmenuexperiencehost.exe") || e.ends_with("\\searchapp.exe") } // (SearchApp: Windows 10's search)
#[test] fn windows_10_search_is_start() { assert!(is_start("C:\\Windows\\SystemApps\\Microsoft.Windows.Search_cw5n1h2txyewy\\SearchApp.exe") && !is_start("C:\\x\\myapp.exe")); }
// One line added to data\bar-log.txt (kept under 200 KB), with the time.
fn bar_log(line: &str) {
    use std::io::Write;
    let Some(f) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("data").join("bar-log.txt"))) else { return };
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::remove_file(&f); }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(&f) { let _ = writeln!(o, "{secs} {line}"); }
}
// One bar per screen, made hidden: the tick's bars loop shows each one only if no game covers it (visible bars flashed over a fullscreen game)
fn make_bars(target: &tao::event_loop::EventLoopWindowTarget<Msg>, screens: &[Screen], proxy: &EventLoopProxy<Msg>, online: bool) -> Vec<nbar::Bar> {
    let mut bars = Vec::new();
    for (i, screen) in screens.iter().enumerate() {
        bars.push(nbar::Bar::make(target, i, screen.bar(), screen.full, proxy.clone(), false));
        if let Some(b) = bars.last_mut() { place(b.hwnd, screen.bar(), Kind::Bar); b.set_online(online); }
    }
    bars
}
// The album colour (Settings > Colours "Follow the album cover"): worked out here on every song change and told to
// the hub, so the taskbar, the main screen and the other monitors all use the one same colour. Runs on a short thread
// of its own; does nothing if the song's cover is the one already done.
fn follow_cover() {
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    std::thread::spawn(|| {
        let get = |p: &str| net::fetch(p, false).map(|b| json::J::parse(&String::from_utf8_lossy(&b)));
        let Some(s) = get("/settings") else { return };
        if !s.get("beta").has_str("artcolor") { // (switched off: the taskbars and backdrops go back to the accent)
            if let Ok(mut l) = LAST.lock() { l.clear(); }
            if !s.get("liveAccent").str().is_empty() { let _ = net::fetch("/artcolor/off", true); }
            return;
        }
        let Some(m) = get("/media") else { return };
        let art = if m.get("title").truthy() { m.get("art").num() } else { 0.0 };
        let key = format!("{art}");
        { let Ok(mut l) = LAST.lock() else { return }; if *l == key && !s.get("liveAccent").str().is_empty() == (art != 0.0) { return; } *l = key.clone(); }
        // (three tries, a second apart: one failed read left the soft white below for the whole song)
        let pic = || (0..3).find_map(|i| { if i > 0 { std::thread::sleep(Duration::from_secs(1)); } gfx::decode(&net::fetch(&format!("/art?v={art}"), false)?, Some((32, 32)), None) });
        let colour = if art != 0.0 { pic().and_then(|p| gfx::cover_colour(&p)) } else { None };
        // (a grey or black-and-white cover has no colour of its own: a soft white with half your accent in it then - the full accent (a red one) looked wrong on such covers, plain white made every button grey)
        let soft = { let (w, a) = (gfx::hex("#e4e4ea", 1.0), gfx::hex(s.get("accent").str(), 1.0)); [w.r + a.r, w.g + a.g, w.b + a.b].iter().map(|v| format!("{:02x}", (v * 127.5).round() as u8)).collect::<String>() };
        let colour = if art != 0.0 { colour.or(Some(soft)).map(|c| gfx::readable(&c)) } else { None };
        if LAST.lock().map_or(true, |l| *l != key) { return; } // a newer song started its own thread while this one was fetching: its colour wins
        let _ = net::fetch(&format!("/artcolor/{}", colour.as_deref().unwrap_or("off")), true);
    });
}

// A browser or video player filling the screen (a video, not a game), or a full-screen part of Windows (the lock screen,
// Task View, the screenshot overlay, a screensaver): Game mode leaves it alone.
fn is_player(exe: &str) -> bool {
    let f = exe.rsplit('\\').next().unwrap_or("").to_lowercase();
    ["firefox.exe", "chrome.exe", "msedge.exe", "brave.exe", "opera.exe", "vivaldi.exe", "vlc.exe", "mpv.exe", "mpc-hc64.exe", "mpc-be64.exe",
     "potplayermini64.exe", "wmplayer.exe", "video.ui.exe", "microsoft.media.player.exe", "spotify.exe", "discord.exe", "obs64.exe", "powerpnt.exe",
     "zoom.exe", "teams.exe", "ms-teams.exe", "mstsc.exe", "code.exe", "msedgewebview2.exe", "acrord32.exe", "acrobat.exe", "excel.exe", "winword.exe", "slack.exe", "skype.exe", "vmware.exe", "virtualboxvm.exe", "parsecd.exe",
     "lockapp.exe", "explorer.exe", "snippingtool.exe", "screenclippinghost.exe"].contains(&f.as_str()) || f.ends_with(".scr") || is_start(exe) // (Windows 10 can show Start over the whole screen)
}
#[test] fn the_lock_screen_is_no_game() { assert!(is_player("C:\\Windows\\SystemApps\\Microsoft.LockApp_cw5n1h2txyewy\\LockApp.exe") && is_player("C:\\Windows\\System32\\Mystify.scr") && is_player("C:\\Windows\\SystemApps\\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\\StartMenuExperienceHost.exe") && !is_player("C:\\Games\\hl2.exe")); }

// (the path quoted by hand, as hub\util.rs launch: Rust leaves one without spaces bare, and an "&" in the folder's name split the command)
fn start_watchdog(tries: u32) {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::process::Command::new("cmd").args(["/c", "start", "", "/min"]).raw_arg(hub::util::q(&exe.to_string_lossy())).args(["--watchdog", &std::process::id().to_string(), "--tries", &tries.to_string()]).creation_flags(0x0800_0000).spawn();
}

fn hub_is_up() -> bool {
    std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], net::port()).into(), Duration::from_millis(300)).is_ok()
}

fn main() {
    // duskscape. is this one program: bin\duskscape.exe, started by the Startup shortcut. "--monitor N" picks the monitor (else: the one in the settings).
    let args: Vec<String> = std::env::args().collect();
    // the folder duskscape. lives in: bin\duskscape.exe -> its parent's parent (data\, config\ and scripts\ are in it)
    PROF_ON.store(std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("data").join("prof.on"))).is_some_and(|f| f.exists()), Relaxed);
    let home_dir = std::env::current_exe().ok().and_then(|e| e.parent().and_then(|b| b.parent()).map(|p| p.to_string_lossy().into_owned())).unwrap_or_else(|| ".".into());
    // "--watchdog PID": the safety net, a second duskscape.exe that duskscape. starts through cmd's "start" (so it has a life of
    // its own) and that only waits for duskscape. (process PID) to end. Then it un-hides the real Windows taskbar, in case
    // duskscape.'s taskbar had hidden it, hands a Wooting keyboard's lights back, and starts duskscape. again unless it was closed
    // on purpose. (This was scripts\watchdog.ps1: a PowerShell kept running the whole time, about 30 MB. This is about 1 MB.)
    let tries: u32 = args.iter().position(|a| a == "--tries").and_then(|i| args.get(i + 1)).and_then(|n| n.parse().ok()).unwrap_or(0); // crash-loop count: how many quick unplanned exits in a row
    if let Some(app) = args.iter().position(|a| a == "--watchdog").and_then(|i| args.get(i + 1)).and_then(|n| n.parse::<u32>().ok()) {
        unsafe {
            #[link(name = "user32")] extern "system" { fn SetProcessDpiAwarenessContext(c: isize) -> i32; }
            SetProcessDpiAwarenessContext(-4); // (real pixels on a zoomed screen: the free area is put back from here, and only the event loop, never made here, switches this on)
            let started = Instant::now();
            let process = OpenProcess(0x0010_0000, 0, app); // 0x0010_0000 = just enough access to wait for it to end
            #[link(name = "kernel32")] extern "system" { fn K32EmptyWorkingSet(h: isize) -> i32; }
            K32EmptyWorkingSet(-1); // all it does from here is wait: its memory goes back to Windows (9 MB -> under 1)
            // The "get me out" key, Ctrl+Alt+Backspace. It lives here, not in duskscape. itself, so it still works if duskscape. froze:
            // the Windows taskbar comes back and duskscape. is ended; the code below starts a fresh one.
            RegisterHotKey(0, 1, 0x4003, 0x08); // 0x4003 = Ctrl+Alt, no repeats; 0x08 = Backspace
            let _keep = CreateMutexW(0, 0, wide("Local\\duskscape-watchdog").as_ptr()); // duskscape. looks for this to know the watchdog is alive (kept open until we end)
            let mut asked = false;
            if process != 0 {
                let mut msg = [0usize; 6];
                while MsgWaitForMultipleObjects(1, &process, 0, u32::MAX, 0x0080) == 1 { // 1 = a hotkey arrived (0 = duskscape. ended)
                    while PeekMessageW(&mut msg, 0, 0, 0, 1) != 0 {
                        if msg[1] as u32 != 0x0312 { continue; } // WM_HOTKEY
                        show_windows_taskbar(true);
                        asked = true;
                        let p = OpenProcess(1, 0, app); // 1 = may end it
                        if p != 0 { TerminateProcess(p, 1); CloseHandle(p); }
                    }
                }
                CloseHandle(process);
            }
            // Closed on purpose ("Close duskscape." leaves data\quit.flag)? Looked at before anything else, so a duskscape. started
            // straight afterwards (a restart) cannot take the flag away first.
            let root = std::path::PathBuf::from(&home_dir);
            let on_purpose = std::fs::remove_file(root.join("data").join("quit.flag")).is_ok();
            std::thread::sleep(Duration::from_millis(500));
            show_windows_taskbar(true);
            wooting::release(&root.join("data").join("settings.json")); // (duskscape. may have had no chance to: a Wooting keyboard's own lights back)
            // On purpose: stay closed. Anything else (a crash, Alt+F4, the get-me-out key): start duskscape. again, so you are
            // never left on a bare desktop. Not if it ended within 5 seconds of starting (something is broken at start: no
            // endless loop), unless you asked with the key.
            if on_purpose || (!asked && started.elapsed() < Duration::from_secs(5)) { return; }
            let n = if started.elapsed() < Duration::from_secs(60) { tries + 1 } else { 0 }; // crashed again within a minute: count up, three in a row and it stays closed (taskbar is back)
            if n >= 3 && !asked { return; }
            while GetSystemMetrics(0x2000) != 0 { std::thread::sleep(Duration::from_secs(2)); } // SM_SHUTTINGDOWN: Windows is closing everything and will end this too; still here once that is over = the shutdown was cancelled, and duskscape. comes back
            if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).current_dir(&root).args(["--tries", &n.to_string()]).spawn(); }
        }
        return;
    }
    // "--hub-only PORT [--root DIR]": only the hub (hub\mod.rs), on that port and folder: no window, no keyboard listener, no
    // Wooting, no taskbar change, no watchdog. For the snapshot checks, on a copy of data\ and config\.
    if let Some(i) = args.iter().position(|a| a == "--hub-only") {
        let Some(port) = args.get(i + 1).and_then(|p| p.parse::<u16>().ok()) else { return };
        let root = args.iter().position(|a| a == "--root").and_then(|n| args.get(n + 1)).cloned().unwrap_or(home_dir);
        if hub::start(root, port, None) { loop { std::thread::park(); } }
        return;
    }
    // Any other "--snapshot..." this build does not know: stop here rather than start duskscape. on the screen.
    if args.iter().any(|a| a.starts_with("--snapshot") && !["--snapshot-bar", "--snapshot-bg", "--snapshot-preview", "--snapshot-home", "--snapshot-pop", "--snapshot-controls", "--snapshot-install"].contains(&a.as_str())) { return; }
    // A snapshot is drawn with every animation at its end ("--anim-at 0.5": half way, to look at one mid-flight)
    if args.iter().any(|a| a.starts_with("--snapshot")) { anim::freeze(args.iter().position(|a| a == "--anim-at").and_then(|n| args.get(n + 1)).and_then(|v| v.parse().ok()).unwrap_or(1.0)); }
    // "--set barSide left", "--set barSize s" with any of them: as if duskscape.'s taskbar were there, or of that size
    for v in args.windows(3).filter(|w| w[0] == "--set" && (w[1] == "barSide" || w[1] == "barSize") && args.iter().any(|a| a.starts_with("--snapshot"))) {
        if !BAR_ON.load(Relaxed) { let _ = monitors(); } // (how thick it is, read first)
        let s = json::J::Obj(vec![]).set(&v[1], json::J::s(v[2].trim_matches('"')));
        if v[1] == "barSide" { SIDE.store(side_of(&s), Relaxed); } else { BAR_SIZE.store(size_of_bar(&s), Relaxed); }
        BAR_ON.store(true, Relaxed);
    }
    // "--wooting-check": is Wooting's DLL there and a keyboard plugged in? Printed; no light is changed (wooting.rs)
    if args.iter().any(|a| a == "--wooting-check") { println!("{}", wooting::check()); return; }
    // "--check-theme FILE": "ok" (exit 0) or why it is refused (exit 1); nothing starts or is saved (hub::check_theme)
    if let Some(n) = args.iter().position(|a| a == "--check-theme") { match hub::check_theme(args.get(n + 1).map_or("", |s| s.as_str())) { Ok(()) => { println!("ok"); return; } Err(why) => { println!("refused: {why}"); std::process::exit(1); } } }
    // "--open-theme FILE" (a double-click on a .duskscapetheme, once Settings > Themes allows it): handed to the running duskscape., which shows it
    // before it is used; with none running, duskscape. is started first. This process itself starts nothing else and ends.
    if let Some(n) = args.iter().position(|a| a == "--open-theme") {
        // (a file that can't be used: said in a box of its own, as Home is behind the window it was clicked in)
        #[link(name = "user32")] extern "system" { fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32; }
        let say = |t: &str| unsafe { MessageBoxW(0, wide(t).as_ptr(), wide("duskscape. theme").as_ptr(), 0x1_0030); }; // a warning sign, in front
        let Some(text) = args.get(n + 1).and_then(|f| hub::util::read_max(f, 64 << 20)).map(|b| String::from_utf8_lossy(&b).into_owned()) else { return say("Couldn't read that file (or it is over 64 MB)") };
        let open = || net::send("/theme/open", true, &text).map(|b| { let j = json::J::parse(&String::from_utf8_lossy(&b)); let why = j.get("bad").str(); if !why.is_empty() { say(&format!("That theme can't be used: {why}")); } }).is_some();
        if open() { return; }
        if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(&exe).current_dir(exe.parent().and_then(|p| p.parent()).unwrap_or(std::path::Path::new("."))).spawn(); }
        for _ in 0..40 { std::thread::sleep(std::time::Duration::from_millis(500)); if open() { return; } }
        return;
    }
    if args.iter().any(|a| a == "--wooting-test") { println!("{}", wooting::test()); return; }
    // "--snapshot-controls FILE": every native control (ncontrols.rs) in a sample panel, drawn into a picture (and FILE.txt: what its keys did)
    if let Some(i) = args.iter().position(|a| a == "--snapshot-controls") { println!("{}", ncontrols::snapshot(&args.get(i + 1).cloned().unwrap_or_else(|| "controls.png".into()))); return; }
    // "--snapshot-pop FILE [mixer|tray|clock|clock-off|clock-live]": a sample of duskscape.'s own menu (or the mixer, the "^" panel, the clock's panel), drawn into a picture
    if let Some(i) = args.iter().position(|a| a == "--snapshot-pop") {
        let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
        let mut p = npop::Popup::new(&event_loop, event_loop.create_proxy());
        let ok = p.snapshot(&args.get(i + 1).cloned().unwrap_or_else(|| "pop.png".into()), args.get(i + 2).map_or("", |a| a.as_str()));
        println!("{ok}");
        return;
    }
    // "--snapshot-bg N FILE" and "--snapshot-preview FILE": the same check as --snapshot-bar (below) for a backdrop and for
    // the preview strip (with two sample cards).
    if let Some(i) = args.iter().position(|a| a == "--snapshot-bg" || a == "--snapshot-preview") {
        let bg = args[i] == "--snapshot-bg";
        let n: usize = if bg { args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0) } else { 0 };
        let file = args.get(i + if bg { 2 } else { 1 }).cloned().unwrap_or_else(|| "shot.png".into());
        let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
        let screens = monitors();
        let Some(screen) = screens.get(n).copied() else { return };
        let mut back = bg.then(|| nbg::Backdrop::new(&event_loop, n, 1000 + n, if edge() == 0 { screen.work } else { screen.main(false) }, event_loop.create_proxy(), false));
        let mut strip = (!bg).then(|| nprev::Preview::new(&event_loop, event_loop.create_proxy(), false));
        if let Some(p) = strip.as_mut() { p.sample(); }
        if bg { net::ask(&event_loop.create_proxy(), 1000 + n, "stats", "/stats".into(), false, 0); } // (what the main screen hands it when duskscape. runs)
        let start = Instant::now();
        event_loop.run(move |event, _, control_flow| {
            if matches!(event, Event::LoopDestroyed) { unsafe { TerminateProcess(-1, 0); } } // (ended at once, as `leave` below: a normal exit crashed in Windows' software drawing, also behind "Save as preset")
            *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(100));
            if let Event::UserEvent(Msg::Net(_, what, body)) = event {
                if let Some(b) = back.as_mut() { if what == "stats" { npieces::stats_in(&json::J::parse(&String::from_utf8_lossy(&body))); } b.on_net(&what, body.clone()); }
                if let Some(p) = strip.as_mut() { p.on_net(&what, body); }
            }
            if start.elapsed() > Duration::from_secs(3) {
                let ok = match (back.as_mut(), strip.as_mut()) { (Some(b), _) => b.snapshot(&file), (_, Some(p)) => p.snapshot(&file), _ => false };
                let _ = std::fs::write(format!("{file}.json"), format!("{{\"ok\":{ok},\"w\":{},\"h\":{}}}", screen.work.r - screen.work.l, screen.work.b - screen.work.t));
                *control_flow = ControlFlow::Exit;
            }
        });
    }
    // "--snapshot-home FILE": the native Home screen (nhome.rs), drawn the size of the first monitor's work area.
    if let Some(i) = args.iter().position(|a| a == "--snapshot-home") {
        let file = args.get(i + 1).cloned().unwrap_or_else(|| "home.png".into());
        let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
        let Some(screen) = monitors().first().copied() else { return };
        let mut home = nhome::Home::new(&event_loop, if edge() == 0 { screen.work } else { screen.main(true) }, event_loop.create_proxy(), false);
        home.pads = pads(screen.dpi as f32 / 96.0);
        if let Some(n) = args.get(i + 2).and_then(|s| s.parse().ok()) { home.force_hover(n); } // "--snapshot-home file.png 2": app tile 2 as if hovered
        if args.iter().any(|a| a == "--page-media") { home.page = "media".into(); } // the Music page instead
        if args.iter().any(|a| a == "--page-games") { home.page = "games".into(); home.load_library(); } // ...or the Games page
        if let Some(q) = args.iter().position(|a| a == "--games-find").and_then(|n| args.get(n + 1)) { home.find_on = true; home.find.set(q); } // "--games-find hal": the Games page's search open, that typed
        if let Some(f) = args.iter().position(|a| a == "--widgets").and_then(|n| args.get(n + 1)) { home.force_widgets = true; if let Ok(j) = std::fs::read_to_string(f) { home.wg.demo(&json::J::parse(&j)); } } // "--widgets sample.json": all three widgets, with that weather and to-do list ({"weather":..,"todo":..}; nothing asked of the hub)
        if args.iter().any(|a| a == "--page-system") { home.page = "system".into(); }
        if args.iter().any(|a| a == "--rest") { home.resting = true; if let Some(t) = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(3600)) { home.active_at = t; } } // "--rest" (with "--beta rest"): Home resting (look switch "rest")
        if let Some(k) = args.iter().position(|a| a == "--sheet").and_then(|n| args.get(n + 1)) { home.page = "system".into(); let _ = home.sheet.show(if k == "disk" { nsheet::Kind::Disk } else { nsheet::Kind::Mem }, false); home.prime_sheet(); } // "--sheet mem" / "--sheet disk"
        if let Some((x, y)) = args.iter().position(|a| a == "--sheet-mouse").and_then(|n| args.get(n + 1)).and_then(|v| v.split_once(',')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) { home.sheet.mouse = Some((x, y)); } // "--sheet-mouse X,Y": the pointer there (a row's Open / End task shows)
        let tw_sample = args.iter().position(|a| a == "--tw-sample").and_then(|n| args.get(n + 1)).and_then(|f| std::fs::read_to_string(f).ok()).map(|t| json::J::parse(t.trim_start_matches('\u{feff}'))); // "--tw-sample list.json": Tweaks drawn from that file, not the hub ("--tw-more": More unfolded)
        let slow = tw_sample.is_none() && args.windows(2).any(|w| w[0] == "--page" && w[1] == "tweaks");
        if let Some(pg) = args.iter().position(|a| a == "--page").and_then(|n| args.get(n + 1)) { home.page = pg.clone(); } // "--page custom" / "--page tweaks"
        if let Some(n) = args.iter().position(|a| a == "--custom-section").and_then(|n| args.get(n + 1)) { home.pages.set_section(n); } // "--page custom --custom-section music": Settings on that section
        if let Some(q) = args.iter().position(|a| a == "--custom-find").and_then(|n| args.get(n + 1)) { home.pages.look_for(q); } // "--custom-find pulse": Settings with that searched for
        if let Some((x, y)) = args.iter().position(|a| a == "--custom-mouse").and_then(|n| args.get(n + 1)).and_then(|v| v.split_once(',')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) { home.pages.mouse = Some((x, y)); } // "--custom-mouse X,Y": the pointer there (a blocked setting says why)
        if args.iter().any(|a| a == "--theme-waiting") { home.pages.demo_waiting(); } // "--theme-waiting": Settings > Themes with a theme waiting to be used, and Put my old look back
        if let Some(m) = args.iter().position(|a| a == "--tw-mode").and_then(|n| args.get(n + 1)).and_then(|v| v.parse().ok()) { home.pages.set_mode(m); match &tw_sample { Some(j) => home.pages.demo(j, args.iter().any(|a| a == "--tw-more")), None => home.prime_tweaks() } } // Tweaks: 0 the list, 1 Startup apps, 2 Remove apps, 3 Advice, 4 Save and undo, 5 and up its groups // ...or the System page (read once its settings are in)
        if let Some(y) = args.iter().position(|a| a == "--tw-scroll").and_then(|n| args.get(n + 1)).and_then(|v| v.parse().ok()) { home.pages.scroll_to(y); } // "--tw-scroll 900": Settings or Tweaks scrolled that far
        if let Some(b) = args.iter().position(|a| a == "--barpad").and_then(|n| args.get(n + 1)).and_then(|v| v.parse().ok()) { home.bottom_pad = b; } // "--barpad 48": as if the taskbar took 48px
        if let Some(q) = args.iter().position(|a| a == "--search").and_then(|n| args.get(n + 1)) { home.open_search(if q == "-" { "" } else { q }); } // "--search display": the search open, that typed
        if let Some(t) = args.iter().position(|a| a == "--settings").and_then(|n| args.get(n + 1)) { home.page = "custom".into(); home.pages.set_section(t); if args.iter().any(|a| a == "--settings-more") { home.pages.show_more(); } } // "--settings taskbar": that page of Settings (ncustom.rs PAGES), "--settings-more": its More unfolded
        if args.iter().any(|a| a == "--setup") { home.job("setup"); if let Some(n) = args.iter().position(|a| a == "--setup-step").and_then(|n| args.get(n + 1)).and_then(|v| v.parse().ok()) { home.setup_step(n); } } // "--setup": the setup as it would open (only read from the hub: never finished); "--setup-step 0" to 4: the first run's pages, 5: the last with its list open
        if let Some(n) = args.iter().position(|a| a == "--tour").and_then(|n| args.get(n + 1)).and_then(|v| v.parse().ok()) { home.tour.start(n); } // "--tour 0-5": the quick tour's short card, or one of its steps
        if let Some(k) = args.iter().position(|a| a == "--scan").and_then(|n| args.get(n + 1)) { home.scan.demo(k == "dupes"); } // "--scan big|dupes": the scan results with sample files (nothing scanned)
        if let Some(p) = args.iter().position(|a| a == "--power-sure").and_then(|n| args.get(n + 1)) { home.search.demo_sure(p); } // "--search - --power-sure restart": that power button after its first click (nothing is sent)
        if args.iter().any(|a| a == "--clip") { home.search.demo_clip(); } // "--search - --clip": the Clipboard tab with sample items (the real clipboard is never read)
        if let Some(y) = args.iter().position(|a| a == "--home-scroll").and_then(|n| args.get(n + 1)).and_then(|v| v.parse().ok()) { home.scroll_to(y); } // "--home-scroll 300": Home (or System) scrolled that far
        home.force_queue = args.iter().position(|a| a == "--queue-style").and_then(|n| args.get(n + 1)).cloned(); // "--queue-style left"
        if let Some(f) = args.iter().position(|a| a == "--styles").and_then(|n| args.get(n + 1)) { home.force_styles = std::fs::read_to_string(f).ok().map(|t| json::J::parse(&t)); } // "--styles saved.json": as if these Edit look styles were saved
        if let Some(k) = args.iter().position(|a| a == "--edit").and_then(|n| args.get(n + 1)) { home.edit_demo(k); } // "--edit apptile": the Edit look editor open, that part picked (also el:PATH, add, icons, decor[:N], font:FILE, fontall:FILE: neditor.rs demo)
        home.force_layout = args.iter().position(|a| a == "--layout").and_then(|n| args.get(n + 1)).cloned(); // "--layout stage": as if that layout were chosen
        if let Some(n) = args.iter().position(|a| a == "--size") { if let (Some(w), Some(h)) = (args.get(n + 1).and_then(|v| v.parse::<f64>().ok()), args.get(n + 2).and_then(|v| v.parse::<f64>().ok())) { let k = home.window.scale_factor(); home.size_px = ((w * k) as u32, (h * k) as u32); } } // "--size 1366 768": drawn as a window that many CSS pixels big
        home.from_page = args.iter().position(|a| a == "--from-page").and_then(|n| args.get(n + 1)).cloned(); // "--from-page home --anim-at 0.2": the page change from Home, a fifth of the way in
        // DUSKSCAPE_FROZEN=1 (scripts\check-screens.js): pictures that can be compared run to run: a fixed time and song, the
        // accent the settings save (not the cover's), and none of what changes by itself (the PC's readouts, the queue)
        // DUSKSCAPE_SHOT=1 (the picture inside an exported theme, menus.rs): the same, and nothing private that others would see: no to-dos, notes or weather
        let shy = std::env::var_os("DUSKSCAPE_SHOT").is_some();
        let frozen = shy || std::env::var_os("DUSKSCAPE_FROZEN").is_some();
        if frozen { nhome::FROZEN.store(true, Relaxed); home.on_net("media", br#"{"title":"Sample Song","artist":"Sample Artist","album":"","playing":false,"pos":83,"dur":214,"vol":60,"muted":false,"art":0}"#.to_vec()); }
        let start = Instant::now();
        event_loop.run(move |event, _, control_flow| {
            if matches!(event, Event::LoopDestroyed) { unsafe { TerminateProcess(-1, 0); } } // (ended at once, as `leave` below: a normal exit crashed in Windows' software drawing, also behind "Save as preset")
            *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(100));
            if let Event::UserEvent(Msg::Net(_, what, body)) = event {
                let body = if frozen && what == "settings" { let s = String::from_utf8_lossy(&body); match s.find("\"liveAccent\":\"") { Some(i) => { let j = i + 14 + s[i + 14..].find('"').unwrap_or(0); format!("{}{}", &s[..i + 14], &s[j..]).into_bytes() } None => body } } else { body };
                if !(frozen && (["media", "stats", "queue", "temp", "procs", "bin"].contains(&what.as_str()) || what.starts_with("art:")) || shy && (what == "w:todo" || what.starts_with("w:weather") || what == "notes")) { home.on_net(&what, body); }
            }
            if start.elapsed() > Duration::from_millis(if slow { 25000 } else { 4500 }) { // (Tweaks: its scripts take a while)
                if let Some(i) = args.iter().position(|a| a == "--lyrics") { home.sing_sample(args.get(i + 1).map_or("", |s| s), args.get(i + 2).and_then(|v| v.parse().ok()).unwrap_or(0.0), args.iter().any(|a| a == "--karaoke")); } // "--lyrics words.json 42.5 [--karaoke]": the words that far into the song (the file as /lyrics answers)
                let ok = home.snapshot(&file);
                let _ = std::fs::write(format!("{file}.json"), format!("{{\"ok\":{ok},\"first_ms\":{:.1},\"next_ms\":{:.1},\"anim\":\"{}\"}}", home.snap_ms.0, home.snap_ms.1, anim::mode_name()));
                *control_flow = ControlFlow::Exit;
            }
        });
    }
    // "--snapshot-bar N FILE": draw monitor N's native taskbar into FILE (a PNG) from the running hub's data, write what it
    // showed to FILE.json, and quit. Nothing appears on screen. For checking how it looks.
    if let Some(i) = args.iter().position(|a| a == "--snapshot-bar") {
        let n: usize = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let file = args.get(i + 2).cloned().unwrap_or_else(|| "bar.png".into());
        let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
        let screens = monitors();
        let Some(screen) = screens.get(n).copied() else { return };
        let mut bar = nbar::Bar::make(&event_loop, n, screen.bar(), screen.full, event_loop.create_proxy(), false);
        nnotify::poll(); // the clock's dot as it would be now (reads only; never asks Windows for anything)
        bar.force_mouse = args.iter().position(|a| a == "--mouse").and_then(|n| args.get(n + 1)).and_then(|p| { let (x, y) = p.split_once(',')?; Some((x.parse().ok()?, y.parse().ok()?)) }); // "--mouse 90,20": as if the pointer were there
        bar.force_drag = args.iter().position(|a| a == "--drag").and_then(|n| args.get(n + 1)).and_then(|p| { let (i, x) = p.split_once(',')?; Some((i.parse().ok()?, x.parse().ok()?)) }); // "--drag 3,700": icon 3 held there
        bar.force = args.windows(3).filter(|w| w[0] == "--set").map(|w| (w[1].clone(), json::J::parse(&w[2]))).collect(); // "--set barOff [\"clock\"]": as if that were saved (the value is JSON)
        if args.iter().any(|a| a == "--offline") { bar.set_online(false); } // "--offline": as if there were no network
        let front = unsafe { GetForegroundWindow() };
        bar.set_windows(open_windows().iter().map(|w| nbar::Win { h: w.hwnd, t: w.title.clone(), p: w.exe.clone(), a: w.hwnd == front, m: w.minimised }).collect());
        let (start, mut asked) = (Instant::now(), false);
        event_loop.run(move |event, _, control_flow| {
            if matches!(event, Event::LoopDestroyed) { unsafe { TerminateProcess(-1, 0); } } // (ended at once, as `leave` below: a normal exit crashed in Windows' software drawing, also behind "Save as preset")
            *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(100));
            if let Event::UserEvent(Msg::Net(_, what, body)) = event { bar.on_net(&what, body); }
            if !asked && start.elapsed() > Duration::from_millis(1500) { asked = true; bar.prefetch(); } // pins have arrived: now their icons
            if start.elapsed() > Duration::from_secs(4) {
                let dbg = bar.debug();
                let ok = bar.snapshot(&file);
                let (w, h, k) = bar.css_size();
                let _ = std::fs::write(format!("{file}.json"), format!("{{\"ok\":{ok},\"w\":{w},\"h\":{h},\"scale\":{k},\"availPx\":{},{dbg},\"wins\":{}}}", screen.work.b - screen.work.t, bar.windows_json()));
                *control_flow = ControlFlow::Exit;
            }
        });
    }
    if let Some(i) = args.iter().position(|a| a == "--snapshot-install") { println!("{}", ninstall::snapshot(&args.get(i + 1).cloned().unwrap_or_else(|| "install.png".into()), args.get(i + 2).map_or("", |a| a.as_str()))); return; }
    ninstall::check(&args, &home_dir); // (the setup file, or "--uninstall": it does not come back)
    if let Ok(u) = std::env::var("USERPROFILE") { let _ = std::env::set_current_dir(u); } // (programs opened from duskscape. start where duskscape. is: one still open kept duskscape.'s folder from being removed)
    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    // tao asks Windows for the raw keyboard while one of duskscape.'s windows is in front, and Windows then skips this program's own key listener (keys.rs): the Windows key's second press,
    // with duskscape.'s search open, always went to Windows. Nothing here uses it.
    event_loop.set_device_event_filter(tao::event_loop::DeviceEventFilter::Always);
    let proxy = event_loop.create_proxy();
    // The hub first (hub\mod.rs): it owns the settings and answers every window. Its port taken = duskscape. is running already.
    // What it has to say to the windows ("look", "song", "reveal", "quit") comes straight onto the event loop.
    let to_windows = std::sync::Mutex::new(proxy.clone());
    if !hub::start(home_dir.clone(), net::port(), Some(Box::new(move |what| { if let Ok(p) = to_windows.lock() { let _ = p.send_event(match what { "song" => Msg::Song, "reveal" => Msg::Reveal, "quit" => Msg::Quit, "theme" => Msg::Net(nhome::ID, "themeopen".into(), vec![]), "nosave" => Msg::Net(nhome::ID, "p:toast".into(), b"Couldn't save your settings (is the disk full?)".to_vec()), _ => Msg::Repaint }); } }))) {
        // The port taken and no watchdog of ours in this sign-in: say so, or a double-click does nothing. Waited for: a copy just starting takes the port first
        for _ in 0..10 {
            let m = unsafe { OpenMutexW(0x0010_0000, 0, wide("Local\\duskscape-watchdog").as_ptr()) };
            if m != 0 { unsafe { CloseHandle(m) }; return; }
            std::thread::sleep(Duration::from_millis(300));
        }
        #[link(name = "user32")] extern "system" { fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32; }
        unsafe { MessageBoxW(0, wide("duskscape. can't start: another account on this PC has it open, or another program is using its port (4777). Close it there, then try again.").as_ptr(), wide("duskscape.").as_ptr(), 0x1_0030) }; // a warning sign, in front
        return;
    }
    ncopy::tidy();
    // ...and the watchdog (see "--watchdog" above), through cmd's "start" so it is nobody's child
    start_watchdog(tries);
    let mut wanted: usize = args.iter().position(|a| a == "--monitor").and_then(|i| args.get(i + 1)).and_then(|n| n.parse().ok()).unwrap_or_else(|| hub::st().settings.get("monitor").num() as usize);
    PROXY.with(|p| *p.borrow_mut() = Some(proxy.clone()));
    let _ = KEY_PROXY.set(std::sync::Mutex::new(proxy.clone()));
    key_thread();
    event_thread(proxy.clone());

    let mut screens = monitors();
    let fallback =Rect { l: 0, t: 0, r: 1280, b: 720 };
    let mut wanted_name = screens.get(wanted).map_or([0; 32], |s| s.name); // ...the chosen monitor's name: its number can change (monitor_for)
    let mut main_at = monitor_for(&screens, &wanted_name, wanted);
    MAIN_AT.store(main_at, Relaxed);
    let first = screens.get(main_at).map(|s| s.main(false)).unwrap_or(fallback);

    // The main screen (nhome.rs): made hidden, shown by the tick once it has what it draws (so it never flashes up half empty).
    let mut home = nhome::Home::new(&event_loop, first, proxy.clone(), false);
    unsafe { SetWindowLongPtrW(home.hwnd, -16, 0x8000_0000u32 as isize | 0x0200_0000) }; // plain popup, as place() makes the others (not shown yet)
    let main_hwnd = home.hwnd;
    unsafe { RegisterPowerSettingNotification(main_hwnd, &DISPLAY_STATE, 0) }; // (screens off and on: window_rules)
    let mut shown = false;
    // the other monitors' backdrops (nbg.rs)
    let mut backdrops: Vec<nbg::Backdrop> = Vec::new();
    for (i, screen) in screens.iter().enumerate() {
        if i != main_at { backdrops.push(nbg::Backdrop::new(&event_loop, i, 1000 + i, screen.main(false), proxy.clone(), true)); }
    }
    let mut bars: Vec<nbar::Bar> = Vec::new(); // perch2: drawn natively (nbar.rs)
    let mut bar_on = false; // duskscape.'s taskbar switched on in Settings?
    let mut duskscape_hidden = false; // "Hide duskscape." was picked: Home, the backdrops and the bars are hidden
    let mut peek_until: Option<Instant> = None; // showing the real Windows taskbar until this moment
    let mut known: Vec<isize> = Vec::new(); // windows the bars currently show; clicks on anything else are ignored
    let mut last_tick = Instant::now();
    let mut lazy = false; // (the tick: every bar has slid away and the mouse is nowhere near its edge)
    let (mut looked, mut look_owed, mut win_news) = (Instant::now(), false, true); // the look at the windows (MainEventsCleared): when it last ran, whether a turn went by without it, whether Windows had news
    let mut refresh = false; // a bar click just changed which window is in front, or Windows said the window list changed
    let mut held_any = false; // a bar is being kept down under a game that is not in front (so the tick keeps its quick pace)
    let mut main_was_front = false; // duskscape. was raised (search) and has really been the window in front since
    let mut back_was_front = false; // ...the same for another monitor's backdrop with its search open
    let mut screen_off = false; // Windows had switched the screens off at the last look (SCREEN_OFF)
    let mut ticks = 0u32;
    let mut mon_pending = 0usize; // a different monitor count read once, waiting for a second equal read (0 = none)
    let mut hub_misses = 0u32;
    // Game mode (see the tick): switched on in Settings, a game filling a screen, since when, and what it closed to reopen
    // (still on if duskscape. ended in the middle of a game: game_file has what was closed, so it opens again after the game all the same)
    let game_file = hub::data("game-closed.txt");
    let (mut game_pid, mut game_closed) = std::fs::metadata(&game_file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).filter(|d| d.as_millis() < unsafe { GetTickCount64() } as u128) // (only a list written since the PC started: after a freeze or power cut nothing is opened)
        .and_then(|_| hub::util::read_text(&game_file)).and_then(|t| game_left(&t, exe_of)).unwrap_or_default(); // the game Game mode started for: Game mode lasts while it runs (alt-tab included); and the programs it closed
    let mut game_saved = (game_pid, game_closed.len()); // as game_file has them
    let (mut game_mode, mut game_close): (bool, Vec<String>) = (!game_closed.is_empty(), vec![]);
    let (mut game_on, mut game_at, mut game_off_at): (bool, Option<Instant>, Option<Instant>) = (game_mode, None, None);
    let mut reveal_found: Option<(isize, isize)> = None; // a new window seen while revealing: brought forward on the next slow turn
    let mut game_pending: Vec<(isize, String)> = vec![]; // windows asked to close: their program goes in game_closed once the window is gone
    let mut online = true; // (for bars made later: Msg::Online only says when it changes)
    watch_network(proxy.clone());
    let mut pop: Option<npop::Popup> = None; // duskscape.'s own menus and the volume mixer (npop.rs: made on first use, then kept)
    let mut preview: Option<nprev::Preview> = None; // the strip of window previews above the bar (nprev.rs: drawn natively, cheap, so kept once made)
    let mut preview_hide_at: Option<Instant> = None; // mouse left: hide then, unless it comes back first
    let mut revealing: Option<(Vec<isize>, Instant)> = None; // something is opening: windows open before it, and until when to watch
    // Taskbar that slides away (Settings > "Taskbar slides away on"; Music by default): only the main monitor's bar, only
    // while duskscape. itself is what you see; with "Hide it until needed" every monitor's, each by itself (slides: one per monitor, monitors.rs). While the page wants it, the main window
    // covers the whole monitor so nothing shows where the bar was; it goes back to the normal size once the bar is up again.
    let (mut auto_hide, mut slides, mut slide_at, mut main_full) = (false, Vec::<Slide>::new(), Instant::now(), false);
    let mut bar_pad = (-1.0f32, [0.0f32; 3]); // the room at the bottom (or at another side) the main screen leaves for the taskbar, last told
    let mut paced_at = Instant::now(); // when the last wait for the screen ended, for what moves all song long (the end of the loop)
    let mut fine_timer = false; // Windows' 1ms timer asked for, only while something moves (see the frame wait below)
    let mut resided = false; // the bar is on another side now: everything on the monitors placed again
    let mut mouse_still = ((0, 0), Instant::now()); // where the mouse was at the last look for the hiding bar, and since when
    // bars hidden for a fullscreen window, and since when that window has been out of front (see "get that monitor's bar out of the way")
    let mut bar_under_full: std::collections::HashMap<isize, Option<Instant>> = std::collections::HashMap::new();
    let mut full_on: std::collections::HashMap<isize, isize> = std::collections::HashMap::new(); // per bar: the fullscreen window last in front on its monitor
    let mut prof_open = profiles::Open::default(); // what the games with a profile that are running at all (in front or not) ask for: Valorant, as shipped, no Windows-key listener the whole time
    let mut keyless: (isize, Option<Instant>) = (0, None); // a window in front that can't use the keyboard (minimised, or another monitor's backdrop), and since when (None: Home has been given it)
    let mut game_back: Option<Instant> = None; // the search was opened over a game, and the game has been in front again since then
    let mut over_fg: isize = 0; // the game that was in front then
    let mut start_chase: Option<(Instant, Instant, u32, String)> = None; // duskscape.'s search taking over from Windows' own: since when, the next look, how many tries, what was in front at each (for the log)
    let (mut mem_usual, mut mem_trimmed) = (0usize, false); // the RAM it really needs now (MB), and whether the last minute's check handed some back (windows.rs spike)
    let mut start_kept = false; // Windows' own search was asked for: it is left alone until another program's window is used or the Windows key is pressed again
    let (mut start_from, mut start_seen, mut start_took) = (0isize, false, None::<Instant>); // the last window in front that was not Windows' Start or search; whether that one is in front now, and when duskscape.'s search took over from it
    let mut over_game: Vec<isize> = vec![]; // the Windows key pressed in a fullscreen game: duskscape.'s windows lifted over it (topmost) until the search closes
    let mut wd_at = Instant::now(); // when the watchdog was last started (it needs a moment to make its mutex)
    let mut tint_for = (0isize, Rect::default()); // the front window, and where it was, when "Taskbar matches the window above" last looked
    let mut mon_front: isize = 0; // the front window when the monitors were last read
    let (mut card_check, mut card_usual, mut card_tries) = (Instant::now(), 0.0f64, 0); // graphics memory: when it was last looked at, how much is usual (MB), and how often in a row some was handed back (windows.rs `grown`)
    let (mut hidden_since, mut trimmed_hidden, mut mem_check): (Option<Instant>, bool, Instant) = (None, false, Instant::now().checked_sub(Duration::from_secs(55)).unwrap_or_else(Instant::now)); // memory handed back (trim_memory; the first check 5s after starting, past its peak)
    // the main screen in front of everything, with the keyboard (search, Settings, "Show duskscape.")
    macro_rules! front { () => {{
        PINNED.store(false, Relaxed);
        unsafe { SetWindowPos(main_hwnd, HWND_TOP, 0, 0, 0, 0, 0x0003) };
        bring_to_front(main_hwnd); // (over a game too: plain SetForegroundWindow is refused there, the key having been swallowed)
        home.window.set_focus();
    }} }
    // Search open over a game (lifted topmost) and another program picked (bar click, card, Alt+Tab): the search shuts and duskscape.
    // drops back under at once, or the app came in front unseen beneath duskscape. (and a second click minimised it)
    macro_rules! unlift { () => {{
        if !over_game.is_empty() {
            if home.search.open { home.toggle_search(); }
            for b in backdrops.iter_mut() { if b.search.open { b.toggle_search(true); } } // (its own close: a half-typed town is saved)
            PINNED.store(true, Relaxed); // (opened on another monitor, nothing else locked the main screen to the back again: a click on it covered your windows)
            #[allow(unused_unsafe)] // (used both inside and outside unsafe arms)
            for h in over_game.drain(..).filter(|h| *h != 0) { unsafe { SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, 0x0013); SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, 0x0013); } }
            over_fg = 0; // (the tick must not hand the front back to the game)
        }
    }} }
    // duskscape. ends: Windows' taskbar back, the last words in Quick notes saved, and ended at once: a normal exit unloads the graphics DLLs, and
    // with NVIDIA's capture hook loaded DXGI crashed every time (Windows logged it as a duskscape. crash)
    macro_rules! leave { () => {{
        if bar_on { show_windows_taskbar(true); }
        home.keep_notes();
        wooting::quit();
        unsafe { TerminateProcess(-1, 0); }
    }} }
    nwall::init(proxy.clone()); read_rates(&screens);
    let mut starting = Some(Instant::now()); // (for a minute: `careful_start`)
    let careful = { let s = hub::st().settings.clone(); nwall::careful_start(&s) }; if careful { hub::log_crash("closed twice just after starting: the moving background is left out"); }
    let (mut clock, mut turn) = (nwall::Clock::start(proxy.clone()), 0u64); // what wakes the loop for the background's next frame; when this turn's tick began
    nnotify::start(proxy.clone()); // Windows' notifications, read in the background for the clock's dot and panel (it only reads)
    wooting::start(proxy.clone()); // a Wooting keyboard's lights (does nothing until the option is on)
    unsafe {
        SetPreferredAppMode(2); // 2 = always dark
        FlushMenuThemes();
    }

    event_loop.run(move |event, target, control_flow| {
        let _all = Prof("every event (main thread busy)", Instant::now());
        // how often the checks at the bottom run when nothing else happens: faster while the taskbar slides or waits for the mouse.
        // Windows itself says when a window changes (Msg::WinEvent), so with nothing going on a look every 450ms is only the
        // safety net; the old 150ms is kept while something in the tick is counting time (waiting: below).
        let moving = slides.iter().any(Slide::moving);
        let waiting = !shown || revealing.is_some() || prof_open.bar.is_empty() && peek_until.is_some_and(|t| t < Instant::now() + Duration::from_secs(3600)) || (game_at.is_some() && !game_on) || game_off_at.is_some() || held_any
            || bar_under_full.values().any(|v| v.is_some()) || pop.as_ref().is_some_and(|p| p.shown); // (a game with a taskbar of its own choice open, Valorant: the peek is marked ended all that time, with nothing to count)
        let every = Duration::from_millis(if moving { 16 } else if game_on { 1000 } else if (auto_hide || bars.first().is_some_and(|b| b.has("barhide"))) && bar_on && !spotify::FULLSCREEN.load(Relaxed) { if slides.iter().any(|s| s.left.is_some()) || mouse_still.1.elapsed() < Duration::from_secs(1) { 40 } else { 150 } } else if waiting { 150 } else { 450 }); // (in a game: once a second, out of its way; a bar that hides follows the mouse closely, but not a mouse that lies still)
        if matches!(event, Event::RedrawEventsCleared) { // (the last event of every turn: worked out for each of the five or six before it too, it was never used)
        let soon = Instant::now() + every;
        let soon = bars.iter().filter_map(|b| b.next_wake()).fold(soon, |a, b| a.min(b)); // a bar's hover-preview timer
        let soon = if backdrops.iter().any(|b| b.search.open) { soon.min(Instant::now() + Duration::from_millis(265)) } else { soon }; // the text cursor of a search on another monitor
        let soon = backdrops.iter().filter_map(|b| b.next_wake()).fold(soon, |a, t| a.min(t)); // a visualizer or GIF placed on another monitor
        let soon = if shown { soon.min(home.next_wake()) } else { soon }; // the main screen's clock and song
        let soon = start_chase.as_ref().map_or(soon, |c| soon.min(c.1));
        let soon = if look_owed && !lazy { soon.min(looked + every) } else { soon };
        let wake = anim::wake();
        let soon = wake.map_or(soon, |t| soon.min(t)); // something is gliding or fading (anim.rs): a frame per screen refresh until it settles
        // the background's next frame, while it moves: by its own timer (nwall.rs Clock), or as before where that can't be, and where the screen's refresh paces the loop (the end of it)
        let by_refresh = moving || wake.is_some() || nwall::pace() > 0 || shown && home.pace() > 0;
        let soon = preview_hide_at.map_or(soon, |t| t.min(soon));
        let ours = !by_refresh && clock.as_mut().is_some_and(|c| c.wait(soon, turn));
        // Windows' timer normally ticks every 15.6ms, so a 16.7ms frame wait often became 31ms: animations stuttered between 30 and 60
        // a second. While anything moves, a 1ms timer (frames land on time); back to normal the moment it settles, so nothing is spent at rest.
        if (moving || wake.is_some() || shown && (home.ticking() || anim::on() && home.words_move()) || nwall::live()) != fine_timer { fine_timer = !fine_timer; unsafe { if fine_timer { timeBeginPeriod(1); } else { timeEndPeriod(1); } } } // (also while the vinyl record turns: on the 15.6ms timer its frames came 31 or 47ms apart, a jerk)
        *control_flow = if ours { ControlFlow::Wait } else { ControlFlow::WaitUntil(nwall::due().map_or(soon, |t| soon.min(t))) };
        }
        // anything that happens has the windows looked at in this turn; not a frame drawn or due, nor the mouse moving over duskscape.
        // Nor, while a slider is held, its own steps coming back from the hub: seven answers for each, and a look at every window for each answer.
        let own_step = matches!(event, Event::UserEvent(Msg::Net(..) | Msg::Repaint)) && (pop.as_ref().is_some_and(|p| p.dragging()) || home.pages.dragged().is_some());
        if !own_step && !matches!(event, Event::NewEvents(_) | Event::MainEventsCleared | Event::RedrawRequested(_) | Event::RedrawEventsCleared | Event::DeviceEvent { .. } | Event::UserEvent(Msg::WallFrame(_) | Msg::Due) | Event::WindowEvent { event: WindowEvent::CursorMoved { .. }, .. }) { win_news = true; }
        match event {
            Event::UserEvent(Msg::Due) => if let Some(c) = clock.as_mut() { c.rang(); },
            Event::UserEvent(Msg::ShellMenu(n, ok)) => if nshell::wanted(n) {
                if ok && npop::HOME_UP.load(Relaxed) { home.shell_menu(""); } else { if let Some(p) = pop.as_mut() { p.hide(); } home.menu_closed(); if !ok { let _ = proxy.send_event(Msg::DeskMenu); } }
            },
            // Only when that list could not be read: ask Windows to show its own desktop menu at the mouse, exactly as if the
            // real desktop had been right-clicked.
            Event::UserEvent(Msg::DeskMenu) => unsafe {
                let view_class = wide("SHELLDLL_DefView");
                let mut view = FindWindowExW(FindWindowW(wide("Progman").as_ptr(), std::ptr::null()), 0, view_class.as_ptr(), std::ptr::null());
                let mut holder = 0;
                while view == 0 { // on some setups the desktop's icon view lives in a "WorkerW" window instead
                    holder = FindWindowExW(0, holder, wide("WorkerW").as_ptr(), std::ptr::null());
                    if holder == 0 { break; }
                    view = FindWindowExW(holder, 0, view_class.as_ptr(), std::ptr::null());
                }
                if view != 0 {
                    let icons = FindWindowExW(view, 0, wide("SysListView32").as_ptr(), std::ptr::null());
                    let mut at = Point { x: 0, y: 0 };
                    GetCursorPos(&mut at);
                    SetForegroundWindow(view);
                    PostMessageW(view, 0x007B, icons as usize, ((at.y as i16 as u16 as isize) << 16) | (at.x as i16 as u16 as isize)); // "context menu wanted here"
                }
            },
            // Hovering an icon on the bar: show a live picture of each of that app's windows just above it.
            Event::UserEvent(Msg::Preview(bar_title, x, hwnds)) => unsafe {
                if pop.as_ref().is_some_and(|p| p.bar_menu()) { return; } // a taskbar menu is open (End task...): no window pictures popping up round it
                if preview.is_none() && bar_on { preview = Some(nprev::Preview::new(target, proxy.clone(), true)); }
                let bar_hwnd = FindWindowW(std::ptr::null(), wide(&bar_title).as_ptr());
                if IsWindowVisible(bar_hwnd) == 0 { return; } // bar hidden (a fullscreen game): no preview over it
                let list: Vec<isize> = hwnds.into_iter().filter(|h| known.contains(h)).take(8).collect();
                if let (Some(bar), Some(strip_page), false) = (bars.iter().find(|b| b.hwnd == bar_hwnd), preview.as_mut(), list.is_empty()) {
                    preview_hide_at = None; // (only once there is something to show: an icon whose windows aren't listed yet used to cancel the hide and leave the old strip up)
                    let strip = &strip_page.hwnd.clone();
                    let screen = screens[bar.monitor];
                    let scale = bar.window.scale_factor();
                    let px = |v: f64| (v * scale).round() as i32; // page pixels -> screen pixels
                    let mut list = list;
                    list.truncate((((screen.full.r - screen.full.l) as f64 / scale - if edge() > 1 { thick() as f64 } else { 0.0 } - CARD_GAP) / (CARD_W + CARD_GAP)).floor().max(1.0) as usize); // only as many cards as fit the monitor's width
                    let width = px(CARD_GAP + list.len() as f64 * (CARD_W + CARD_GAP));
                    // Spotify's windows: its music buttons in a row under them
                    let music = list.iter().any(|h| { let mut pid = 0; GetWindowThreadProcessId(*h, &mut pid); exe_of(pid).is_some_and(|e| e.to_lowercase().ends_with("\\spotify.exe")) });
                    let height = px(CARD_H + 2.0 * CARD_GAP + if music { nprev::MUSIC_ROW as f64 } else { 0.0 });
                    let (at, f, x) = (screen.bar(), screen.full, x as f64 * bar_zoom() as f64);
                    let (left, strip_top) = match edge() { 1 => (at.l + px(x) - width / 2, at.b), 2 => (at.r, at.t + px(x) - height / 2), 3 => (at.l - width, at.t + px(x) - height / 2), _ => (at.l + px(x) - width / 2, at.t - height) }; // (x: along the bar)
                    let (left, strip_top) = (left.min(f.r - width).max(f.l), strip_top.min(f.b - height).max(f.t));
                    // the cards and their live pictures (nprev.rs), then the strip in its place, drawn at once so the
                    // old cards are never seen at the new size
                    let wins = list.iter().map(|h| { let mut pid = 0; GetWindowThreadProcessId(*h, &mut pid); (*h, text_of(*h, false), exe_of(pid).unwrap_or_default()) }).collect();
                    strip_page.open(wins, music, bar.monitor, scale);
                    SetWindowPos(*strip, HWND_TOPMOST, left, strip_top, width, height, 0x0010 | 0x0040); // don't take focus | show
                    SetWindowPos(*strip, HWND_TOPMOST, left, strip_top, width, height, 0x0010 | 0x0040); // again: moved onto a monitor of another scale, Windows resizes it once more (WM_DPICHANGED); the second one stays (as nsnap.rs)
                    strip_page.paint();
                } else { preview_hide_at = Some(Instant::now()); } // nothing to show for this icon: the last icon's strip goes
            },
            Event::UserEvent(Msg::PreviewOff) => if !preview.as_ref().is_some_and(|p| nprev::UP.load(Relaxed) && unsafe { let (mut at, mut r) = (Point { x: 0, y: 0 }, Rect::default()); GetCursorPos(&mut at); GetWindowRect(p.hwnd, &mut r) != 0 && at.x >= r.l && at.x < r.r && at.y >= r.t && at.y < r.b }) { preview_hide_at = Some(Instant::now() + Duration::from_millis(180)); }, // time to move the mouse up onto it (350 felt as if they would not go away); not with the mouse already on the strip: the taskbar's mouse-leave can come after the strip's mouse-enter, and closed it under the mouse
            Event::UserEvent(Msg::PreviewKeep) => preview_hide_at = None,
            Event::UserEvent(Msg::AutoHide(on)) => { auto_hide = on; for s in &mut slides { s.left = None; } for b in bars.iter_mut() { b.live_page(&home.page); } }
            Event::UserEvent(Msg::HomeJob(job)) => { // (picked in Settings, here or on another monitor: your windows stay, so the main screen comes over them if it is not in front)
                let g = over_fg; let fg = unsafe { GetForegroundWindow() };
                if g != 0 && (!over_game.is_empty() || fg == g) { if over_game.is_empty() { over_fg = 0; } else { unlift!(); } unsafe { ShowWindowAsync(g, 7); } front!(); } // (Settings was open over a full-screen game: that one is minimised, or it came back over the page just opened)
                else if fg != main_hwnd { front!(); }
                home.job(&job);
            }
            Event::UserEvent(Msg::Show(hwnd)) if known.contains(&hwnd) => unsafe {
                unlift!();
                if IsIconic(hwnd) != 0 { restore(hwnd); }
                if SetForegroundWindow(hwnd) == 0 || GetForegroundWindow() != hwnd { bring_to_front(hwnd); } // (Windows refuses a plain one now and then: the window only blinked on the taskbar)
                if let Some(g) = covered_by(hwnd, &screens) { ShowWindowAsync(g, 7); } // (as a bar click: a full-screen game still over the card picked is minimised, or it stayed hidden)
                preview_hide_at = Some(Instant::now());
            },
            // "Close duskscape." (the hub's POST /quit, which left data\quit.flag so the watchdog does not start it again)
            Event::UserEvent(Msg::Quit) => {
                let _ = std::fs::remove_file(&game_file); reopen(std::mem::take(&mut game_closed)); // (closed in the middle of a game: nobody is left to open them after it)
                nwall::started_well();
                leave!();
            }
            // Windows is shutting down or signing out (what Game mode closed is not opened at the next start)
            Event::LoopDestroyed => { let _ = std::fs::remove_file(&game_file); nwall::started_well(); leave!(); }
            // the main screen closed (Alt+F4): duskscape. ends normally (the Windows taskbar back; the watchdog opens it again)
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } if window_id == home.window.id() => { nwall::started_well(); leave!() }
            // duskscape.'s windows: the mouse over them, and drawing them
            Event::WindowEvent { window_id, event, .. } if bars.iter().any(|b| b.window.id() == window_id) || backdrops.iter().any(|b| b.window.id() == window_id)
                                                          || preview.as_ref().is_some_and(|p| p.window.id() == window_id) || home.window.id() == window_id
                                                          || pop.as_ref().is_some_and(|p| p.window.id() == window_id) => {
                if matches!(event, WindowEvent::ScaleFactorChanged { .. }) { // (it keeps its size, window_rules, so Windows asks for no new drawing)
                    for w in bars.iter().map(|b| &b.window).chain(backdrops.iter().map(|b| &b.window)).chain(preview.iter().map(|p| &p.window)).chain(pop.iter().map(|p| &p.window)).chain([&home.window]).filter(|w| w.id() == window_id) { w.request_redraw(); }
                }
                if matches!(event, WindowEvent::MouseInput { state: tao::event::ElementState::Pressed, .. }) && (home.window.id() == window_id || !home.behind && backdrops.iter().any(|b| b.window.id() == window_id && !b.search.open)) { // a click on the background, on any monitor: the keys are Home's (the arrows did nothing until a few clicks later)
                    unsafe { if GetForegroundWindow() != main_hwnd { SetForegroundWindow(main_hwnd); } if GetFocus() != main_hwnd { SetFocus(main_hwnd); } }
                }
                if let Some(p) = pop.as_mut().filter(|p| p.window.id() == window_id) { p.on_window_event(&event); }
                if let Some(b) = bars.iter_mut().find(|b| b.window.id() == window_id) { b.on_window_event(&event); }
                if let Some(b) = backdrops.iter_mut().find(|b| b.window.id() == window_id) { b.on_window_event(&event); }
                if let Some(p) = preview.as_mut().filter(|p| p.window.id() == window_id) { p.on_window_event(&event); }
                if home.window.id() == window_id { home.on_window_event(&event); }
            }
            Event::RedrawRequested(window_id) => {
                let t0 = Instant::now();
                if let Some(b) = bars.iter_mut().find(|b| b.window.id() == window_id) { b.paint(); prof("paint taskbar", t0); }
                if let Some(b) = backdrops.iter_mut().find(|b| b.window.id() == window_id) { b.paint(); prof("paint backdrop", t0); let m = b.monitor; for b in bars.iter_mut().filter(|b| b.monitor == m) { let t0 = Instant::now(); if b.follow() { prof("paint taskbar", t0); } } }
                if let Some(p) = preview.as_mut().filter(|p| p.window.id() == window_id) { p.paint(); prof("paint preview", t0); }
                if let Some(p) = pop.as_mut().filter(|p| p.window.id() == window_id) { p.paint(); prof("paint popup", t0); }
                if home.window.id() == window_id && shown { home.paint(); prof("paint home", t0); for b in bars.iter_mut() { let t0 = Instant::now(); if b.follow() { prof("paint taskbar", t0); } } }
            }
            Event::UserEvent(Msg::Net(to, what, body)) => { let t0 = Instant::now(); // to: a bar's monitor, 1000 + a backdrop's, the preview strip's or the main screen's ID
                for b in bars.iter_mut().filter(|b| b.monitor == to) { b.on_net(&what, body.clone()); }
                for b in backdrops.iter_mut().filter(|b| b.id == to) { b.on_net(&what, body.clone()); }
                if let Some(p) = preview.as_mut().filter(|_| to == nprev::ID) { p.on_net(&what, body.clone()); }
                if let Some(p) = pop.as_mut().filter(|_| to == npop::ID) { p.on_net(&what, body.clone()); }
                if to == npop::ID && what == "audio" && !body.is_empty() { home.on_net("audio", body.clone()); } // (the "^" panel read the sound devices, or switched one: Home names the one in use too)
                if to == nhome::ID { home.on_net(&what, body); }
                prof("answers from the hub", t0);
            }
            // Windows key tapped (or the bar's duskscape. button): come to the front just for the search.
            // It opens on whichever monitor the mouse is on: a backdrop there turns into the search-only page.
            Event::UserEvent(Msg::Hide) if bar_on => {
                duskscape_hidden = true;
                peek_until = Some(Instant::now() + Duration::from_secs(60 * 60 * 24 * 30));
                for b in &bars { unsafe { ShowWindow(b.hwnd, SW_HIDE) }; }
                unsafe { ShowWindow(main_hwnd, SW_HIDE) };
                for b in &backdrops { unsafe { ShowWindow(b.hwnd, SW_HIDE) }; }
                show_windows_taskbar(true);
            }
            // (hidden: the Windows key, or anything else that asks for duskscape., brings all of it back first)
            Event::UserEvent(Msg::Search | Msg::Front | Msg::Settings) if duskscape_hidden => {
                duskscape_hidden = false;
                peek_until = Some(Instant::now());
                unsafe { ShowWindow(main_hwnd, 4) }; // 4: shown, not taking focus
                for b in &mut backdrops { b.behind = false; unsafe { ShowWindow(b.hwnd, 4) }; b.window.request_redraw(); } // (drawn at once, not at the next window check)
            }
            // The Windows key: duskscape.'s search, and again while that is in front Windows' own, for what ours does not find (over a full-screen game it just closes)
            Event::UserEvent(Msg::WinKey) => {
                let fg = unsafe { GetForegroundWindow() }; let on_other = backdrops.iter().position(|b| b.search.open && b.hwnd == fg);
                if over_game.is_empty() && (on_other.is_some() || home.search.open && fg == main_hwnd) {
                    match on_other { Some(i) => backdrops[i].toggle_search(true), None => home.toggle_search() }
                    start_kept = true; start_chase = None; bar_log("the Windows key again: Windows' own search asked for");
                    START_ASKED.store(unsafe { GetTickCount64() }, Relaxed); unsafe { for (vk, f) in [(0x5B, 0), (0x53, 0), (0x53, 2), (0x5B, 2)] { keybd_event(vk, 0, f, 0); } } // (Win+S; marked as sent by a program, so the listener lets it through)
                } else {
                    start_kept = false; let mut pid = 0; unsafe { GetWindowThreadProcessId(fg, &mut pid) };
                    if over_game.is_empty() && exe_of(pid).is_some_and(|e| is_start(&e)) { start_took = Some(Instant::now()); start_chase = Some((Instant::now(), Instant::now() + Duration::from_millis(50), 0, String::new())); } // (a third press, over Windows' own: duskscape.'s, which it would take the front back from)
                    let _ = proxy.send_event(Msg::Search);
                }
            }
            Event::UserEvent(Msg::Search) if home.pages.catching() => { home.pages.blur(); home.window.request_redraw(); } // (Settings waits for a key and it is the search key itself: kept as it is)
            Event::UserEvent(Msg::Search) => {
                // In a fullscreen game (Valorant never gets here: the key is not caught there) duskscape.'s search and taskbar can't
                // come in front the usual way (Windows keeps the game in front), so they are lifted over it: always-on-top
                // until the search closes (over_game, undone in the tick).
                let fg = unsafe { GetForegroundWindow() };
                let fg = { let mut pid = 0; unsafe { GetWindowThreadProcessId(fg, &mut pid) }; if start_from != 0 && exe_of(pid).is_some_and(|e| is_start(&e)) { start_from } else { fg } }; // (Windows' own search came up over the game: the game is what counts)
                let in_game = fg != 0 && { let mut pid = 0; unsafe { GetWindowThreadProcessId(fg, &mut pid) }; pid != unsafe { GetCurrentProcessId() } }
                    && { let mut r = Rect::default(); unsafe { GetWindowRect(fg, &mut r) }; let c = text_of(fg, true); c != "Progman" && c != "WorkerW" && !framed_max(fg) && screens.iter().any(|s| s.full.filled_by(&r)) };
                let lift = |h: isize, over: &mut Vec<isize>| { unsafe { SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, 0x0013) }; if !over.contains(&h) { over.push(h); } };
                let mut at = Point { x: 0, y: 0 };
                unsafe { GetCursorPos(&mut at) };
                let here = screens.iter().position(|s| at.x >= s.full.l && at.x < s.full.r && at.y >= s.full.t && at.y < s.full.b).unwrap_or(main_at);
                if in_game {
                    // (un-pinned and raised first: windows.rs would turn the topmost lift below back into "bottom" while PINNED is set / the backdrop is not RAISED)
                    PINNED.store(false, Relaxed);
                    if let Some(b) = backdrops.iter().find(|b| b.monitor == here) { RAISED.store(b.hwnd, Relaxed); }
                    if bar_on { // (switched off, the old ones are still here, hidden)
                        for b in &mut bars { b.come_up(); } // (the bars are always on top already: just shown)
                        refresh = true; // (titles that changed while they were hidden)
                        bar_log("bars shown over a fullscreen window: the Windows key (duskscape. search)");
                    }
                    over_fg = fg;
                    if over_game.is_empty() { over_game.push(0); } // (marks it even with nothing lifted: the bars stay up)
                    lift(main_hwnd, &mut over_game);
                    for b in &backdrops { lift(b.hwnd, &mut over_game); }
                }
                if let Some(b) = backdrops.iter_mut().find(|b| b.monitor == here) { // (drawn on that monitor's backdrop: nbg.rs)
                    let was_front = unsafe { GetForegroundWindow() } == b.hwnd;
                    let old = RAISED.swap(b.hwnd, Relaxed);
                    if old != 0 && old != b.hwnd { unsafe { SetWindowPos(old, HWND_BOTTOM, 0, 0, 0, 0, 0x0013) }; } // (one at a time: the search left open on a third monitor would keep that backdrop on top)
                    unsafe { SetWindowPos(b.hwnd, HWND_TOP, 0, 0, 0, 0, 0x0003); }
                    bring_to_front(b.hwnd);
                    b.window.set_focus();
                    b.toggle_search(was_front);
                    return;
                }
                // (open but not in front, behind a game say: brought forward, not shut)
                let was_front = unsafe { GetForegroundWindow() } == main_hwnd;
                front!();
                if home.search.open && !was_front { home.window.request_redraw(); } else { home.toggle_search(); }
            }
            Event::UserEvent(Msg::Pin(from_main)) => {
                if from_main {
                    if !PINNED.swap(true, Relaxed) { unsafe { SetWindowPos(main_hwnd, HWND_BOTTOM, 0, 0, 0, 0, 0x0013) }; }
                } else {
                    let raised = RAISED.swap(0, Relaxed);
                    if raised != 0 { unsafe { SetWindowPos(raised, HWND_BOTTOM, 0, 0, 0, 0, 0x0013) }; }
                }
            }
            // Swap places with the backdrop that is on the wanted monitor.
            Event::UserEvent(Msg::Move(to)) => {
                if let Some(slot) = backdrops.iter_mut().find(|b| b.monitor == to) {
                    let from = main_at;
                    let r = screens[to].main(main_full);
                    unsafe { SetWindowPos(main_hwnd, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x0004 | 0x0010) };
                    if slides.iter().any(|s| s.at > 0.0) { for b in &bars { let r = screens[b.monitor].bar(); unsafe { SetWindowPos(b.hwnd, 0, r.l, r.t, 0, 0, 0x0001 | 0x0004 | 0x0010) }; } } slides.clear(); // the bars back up
                    let r = screens[from].main(false);
                    place(slot.hwnd, r, Kind::Backdrop);
                    slot.set_monitor(from, r);
                    main_at = to; wanted = to; wanted_name = screens[to].name; MAIN_AT.store(main_at, Relaxed); // (kept, so a monitor change rebuilds onto the same screen)
                }
            }
            Event::UserEvent(Msg::Taskbar(on)) => {
                if on != bar_on {
                    bar_on = on; if let Some((side, size, hides)) = home.bar_side() { SIDE.store(side, Relaxed); BAR_SIZE.store(size, Relaxed); BAR_HIDES.store(hides, Relaxed); } BAR_ON.store(on, Relaxed);
                    if SIDE.load(Relaxed) != 0 || BAR_SIZE.load(Relaxed) != 0 || BAR_HIDES.load(Relaxed) { let now = monitors(); if now.len() == screens.len() { screens = now; } resided = true; } // (what sits on the monitors moves with it, next turn; one just plugged in or out: the old list stays with the old windows until the tick rebuilds)
                    if on && bars.is_empty() { bars = make_bars(target, &screens, &proxy, online); }
                    refresh = on; // (new bars get their windows now, not at the list's next unasked turn)
                    peek_until = None;
                    held_any = false; bar_under_full.clear();
                    if !on { for b in &bars { unsafe { ShowWindow(b.hwnd, SW_HIDE) }; } } // (shown again only by the tick's bars loop, which checks for a game in front)
                    if !on { preview_hide_at = Some(Instant::now()); }
                    show_windows_taskbar(!on);
                }
            }
            Event::UserEvent(Msg::FocusTop(list)) => match top_of(&list) { Some(h) => { let _ = proxy.send_event(Msg::Focus(h)); } None => bar_log("bar click: none of the app's windows found") },
            Event::UserEvent(Msg::Focus(hwnd)) if !known.contains(&hwnd) => bar_log(&format!("bar click: {:?} not in the window list (yet)", text_of(hwnd, false))),
            // A window's button on the bar was clicked: bring it forward, or minimise it if it is already in front.
            Event::UserEvent(Msg::Focus(hwnd)) if known.contains(&hwnd) => unsafe {
                preview_hide_at = None; if let Some(p) = preview.as_mut() { p.close(); } // (it used to wait 180ms, then fade)
                let lifted = !over_game.is_empty(); unlift!(); // (lifted: the app was unseen under duskscape., so this click only brings it up)
                // what is on top at the middle of that window, if not the window itself (a game left on screen, which stays over it)
                let cover = || covered_by(hwnd, &screens);
                let (was_front, was_min) = (GetForegroundWindow() == hwnd, IsIconic(hwnd) != 0);
                if !lifted && click_minimises(was_front, was_min, cover().is_some()) {
                    ShowWindowAsync(hwnd, 6); // minimise (Async, here and below: a program that hangs is not waited for)
                } else {
                    if was_min { restore(hwnd); }
                    if SetForegroundWindow(hwnd) == 0 || GetForegroundWindow() != hwnd { bring_to_front(hwnd); } // (Windows refuses a plain one now and then: the click seemed to do nothing)
                    if let Some(g) = cover() { ShowWindowAsync(g, 7); } // a full-screen game still over it: minimised (without taking the front), so what you clicked shows
                }
                bar_log(&format!("bar click: {:?} was_front={was_front} minimised={was_min} now_front={} cover={:?}", text_of(hwnd, false), GetForegroundWindow() == hwnd, cover().map(|t| text_of(t, false))));
                refresh = true; // show the new "in front" mark on the bar now, not at the next slow check
            },
            // "End task": like Task Manager's button. Only for a window the bar is showing; unsaved work in it is lost.
            Event::UserEvent(Msg::Kill(hwnd)) if known.contains(&hwnd) => unsafe {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if exe_of(pid).is_some_and(|e| e.to_lowercase().ends_with("\\explorer.exe")) { pid = 0; } // a folder window belongs to explorer.exe, the shell itself: only ask the window to close
                else if exe_of(pid).is_some_and(|e| e.to_lowercase().ends_with("\\applicationframehost.exe")) { // a Store app: the frame host is not the app, end the app inside it (or just ask the window to close)
                    match store_inner_pid(hwnd) { Some(p) if p != 0 => pid = p, _ => pid = 0 }
                }
                if pid == 0 { PostMessageW(hwnd, 0x0010, 0, 0); } else {
                    let process = OpenProcess(0x0001, 0, pid); // 0x0001 = permission to end it
                    // (a program run as administrator, Task Manager say, can't be ended from here: it is asked to close instead, or End task did nothing)
                    if process == 0 || TerminateProcess(process, 1) == 0 { PostMessageW(hwnd, 0x0010, 0, 0); bar_log(&format!("end task: {:?} could not be ended, asked to close", text_of(hwnd, false))); }
                    if process != 0 { CloseHandle(process); }
                }
            },
            // A snap layout: only for a window the bar is showing, into the screen above that bar (nsnap.rs)
            Event::UserEvent(Msg::Snap(hwnd, layout, m)) if known.contains(&hwnd) => if let Some(s) = screens.get(m) {
                nsnap::snap(hwnd, if edge() == 0 { Rect { b: s.bar().t, ..s.work } } else { s.work }, layout);
                preview_hide_at = Some(Instant::now());
                refresh = true;
            },
            Event::UserEvent(Msg::Close(hwnd)) if known.contains(&hwnd) => unsafe {
                PostMessageW(hwnd, 0x0010, 0, 0); // the same polite "please close" as clicking the X
            },
            Event::UserEvent(Msg::MinimizeOn(m)) => if let Some(scr) = screens.get(m) {
                for w in open_windows().iter().filter(|w| !w.minimised) {
                    let mut r = Rect::default();
                    unsafe { GetWindowRect(w.hwnd, &mut r) };
                    let (cx, cy) = ((r.l + r.r) / 2, (r.t + r.b) / 2); // a window counts as on the monitor its middle is on
                    if cx >= scr.full.l && cx < scr.full.r && cy >= scr.full.t && cy < scr.full.b { unsafe { ShowWindowAsync(w.hwnd, 7) }; } // 7: minimised, not taking focus
                }
            },
            Event::UserEvent(Msg::MinimizeAll) => for w in open_windows().iter().filter(|w| !w.minimised) { unsafe { ShowWindowAsync(w.hwnd, 7) }; },
            Event::UserEvent(Msg::Pop(owner, labels)) => {
                if pop.is_none() { pop = Some(npop::Popup::new(target, proxy.clone())); }
                if matches!(owner, npop::Owner::Bar(_)) { preview_hide_at = None; if let Some(p) = preview.as_mut() { p.close(); } } // (the window pictures go at once: they stood where the menu opens)
                if let Some(p) = pop.as_mut() { p.show_menu(owner, labels); }
            }
            Event::UserEvent(Msg::QueueCovers(k, songs)) => {
                if pop.is_none() { pop = Some(npop::Popup::new(target, proxy.clone())); }
                if let Some(p) = pop.as_mut() { p.preload(k, songs); }
            }
            Event::UserEvent(Msg::Mixer) => {
                if pop.is_none() { pop = Some(npop::Popup::new(target, proxy.clone())); }
                if let Some(p) = pop.as_mut() { p.show_mixer(); }
            }
            Event::UserEvent(Msg::Online(on)) => { online = on; for b in bars.iter_mut() { b.set_online(on); } }
            Event::UserEvent(Msg::Tray) => {
                if pop.is_none() { pop = Some(npop::Popup::new(target, proxy.clone())); }
                if let Some(p) = pop.as_mut() { p.show_tray(); }
            }
            Event::UserEvent(Msg::Clock) => {
                if pop.is_none() { pop = Some(npop::Popup::new(target, proxy.clone())); }
                if let Some(p) = pop.as_mut() { p.show_clock(); }
            }
            Event::UserEvent(Msg::GameMode(on, list)) => { game_mode = on; game_close = list; }
            Event::UserEvent(Msg::WinEvent(list)) => { if list { refresh = true; } } // (the tick itself runs after every message: MainEventsCleared)
            Event::UserEvent(Msg::PopClose) => { if let Some(p) = pop.as_mut().filter(|p| p.shown) { p.hide(); p.shut = Some(Instant::now()); home.menu_closed(); } }
            Event::UserEvent(Msg::PopPick(owner, n)) => match owner {
                npop::Owner::Home => home.menu_pick(n),
                npop::Owner::Out => {} // (the popup's own sound-output menu: it acts on the pick itself)
                npop::Owner::Bar(m) => { for b in bars.iter_mut().filter(|b| b.monitor == m) { b.pick(n); } }
            },
            // "duskscape. settings" chosen from a menu: come forward and open the Settings tab.
            // Something is about to open: note what is open, step behind everything (as for Esc), then the tick below
            // brings the first NEW window forward (for up to 12 seconds; slow programs take a while to show a window).
            Event::UserEvent(Msg::LiveArt(v, body, glow)) => { for b in bars.iter_mut() { b.live_art(&v, &body, &glow); } }
            Event::UserEvent(Msg::Repaint) => {
                for b in &bars { b.load_look(); }
                for b in &backdrops { b.load_look(); }
                if let Some(p) = &preview { p.load_look(); }
                if let Some(p) = &pop { p.load_look(); }
                home.load_look();
                follow_cover();
                wooting::poke();
            }
            Event::UserEvent(Msg::Song) => {
                for b in &bars { b.load_song(); }
                home.load_song();
                follow_cover();
                wooting::poke();
            }
            Event::UserEvent(Msg::Reveal) => {
                revealing = Some((real_windows(), Instant::now() + Duration::from_secs(12))); reveal_found = None;
                PINNED.store(true, Relaxed);
                unsafe { SetWindowPos(main_hwnd, HWND_BOTTOM, 0, 0, 0, 0, 0x0013) };
                let raised = RAISED.swap(0, Relaxed);
                if raised != 0 { unsafe { SetWindowPos(raised, HWND_BOTTOM, 0, 0, 0, 0, 0x0013) }; }
            }
            Event::UserEvent(Msg::WallFrame(slot)) => { nwall::frame_shown(slot); if shown && !home.behind && home.shows_video(slot) { home.window.request_redraw(); } for b in backdrops.iter().filter(|b| b.shows_video(slot) && !b.behind) { b.window.request_redraw(); } } // (a covered backdrop skips the drawing itself)
            Event::UserEvent(Msg::Front) => front!(), // (it drops back by itself when another window comes forward: main_was_front)
            Event::UserEvent(Msg::Settings) => { front!(); home.open_settings(""); } // (ncustom.rs)
            Event::UserEvent(Msg::SettingsOn(tab)) => { front!(); home.open_settings(tab); }
            Event::UserEvent(Msg::Peek) if bar_on && !duskscape_hidden => { // (not while "Hide duskscape." holds its long peek: 8s would cut it short)
                peek_until = Some(Instant::now() + Duration::from_secs(8));
                for b in &bars { unsafe { ShowWindow(b.hwnd, SW_HIDE) }; }
                windows_taskbar(true);
            }
            // After every message and every wake: keep the bars up to date.
            Event::MainEventsCleared => {
                let _p = Prof("tick (all)", Instant::now()); turn = nwall::us();
                let t0 = Instant::now();
                for b in &mut bars { let on = if b.monitor == main_at { home.search.open } else { backdrops.iter().any(|d| d.monitor == b.monitor && d.search.open) }; if on != b.searching { b.searching = on; b.window.request_redraw(); } }
                for b in &mut bars { b.tick(); } prof("tick: taskbars", t0); // hover previews and the slow back-up reads
                for b in &mut backdrops { b.tick(); } // (a crossfade's next frame)
                if pop.as_mut().is_some_and(|p| p.tick()) { home.menu_closed(); }
                if preview_hide_at.is_some_and(|t| Instant::now() >= t) {
                    preview_hide_at = None;
                    if let Some(p) = preview.as_mut() { p.close(); } // fades out, then hides
                }
                // its taskbar went away (a game took the front, Alt+Tab, a peek): the strip goes too, as no mouse-leave ever comes over a game
                if let Some(p) = preview.as_mut() { if nprev::UP.load(Relaxed) && !bars.iter().any(|b| b.monitor == p.monitor && unsafe { IsWindowVisible(b.hwnd) } != 0) { p.close(); } }
                // the mouse is on neither the strip nor its taskbar (a game opened under it, so no mouse-leave came): it goes after the usual pause
                if let Some(p) = preview.as_ref().filter(|_| nprev::UP.load(Relaxed) && preview_hide_at.is_none()) { unsafe {
                    let mut at = Point { x: 0, y: 0 }; GetCursorPos(&mut at);
                    let over = |h: isize| { let mut r = Rect { l: 0, t: 0, r: 0, b: 0 }; GetWindowRect(h, &mut r) != 0 && at.x >= r.l && at.x < r.r && at.y >= r.t && at.y < r.b };
                    if !over(p.hwnd) && !bars.iter().any(|b| b.monitor == p.monitor && over(b.hwnd)) { preview_hide_at = Some(Instant::now() + Duration::from_millis(180)); }
                } }
                // Three speeds. Every wake (Windows saying a window changed, or else every 450ms): who is in front, so the bar
                // comes back the moment you leave a game. "timed", every 450ms: the chores nothing announces (is the hub
                // there, is Valorant running, Windows' taskbar kept hidden). "slow", those plus straight after a click on the
                // bar or news of a window ("refresh"): the bar's colour and, see the end, the heavier list of windows.
                let timed = last_tick.elapsed() >= Duration::from_millis(if anim::wake().is_some() { 1500 } else { 450 }); // (while something glides the chores wait for it to settle: the running-games check alone took up to 9ms, two dropped frames at 270 Hz)
                let (slow, asked) = (refresh || timed, refresh);
                if timed { last_tick = Instant::now(); ticks += 1; }
                refresh = false;
                let mut tp = Instant::now(); // (data\prof.on: the tick's untimed parts, in three pieces)
                // If the hub has stopped answering, duskscape. is no use: put the Windows taskbar back and leave.
                if timed && ticks % 6 == 0 {
                    // the watchdog is gone (killed)? start it again, at most once in 30s
                    if wd_at.elapsed() > Duration::from_secs(30) {
                        let m = unsafe { OpenMutexW(0x0010_0000, 0, wide("Local\\duskscape-watchdog").as_ptr()) };
                        if m != 0 { unsafe { CloseHandle(m) }; } else { wd_at = Instant::now(); start_watchdog(tries); }
                    }
                    let t0 = Instant::now(); hub_misses = if hub_is_up() { 0 } else { hub_misses + 1 }; prof("tick: hub check", t0);
                    if starting.is_some_and(|t| t.elapsed() > Duration::from_secs(60)) { starting = None; nwall::started_well(); }
                    if hub_misses >= 4 { // (two were too few for a slow PC short of memory: duskscape. closed itself without a word)
                        hub::log_crash("its own server did not answer four times in a row: ending"); leave!();
                    }
                }
                // A game or scale change moves the monitors' rectangles: read them again about every 2s and re-place what sat on the old ones
                let fg_now = unsafe { GetForegroundWindow() };
                if let Some((side, size, hides)) = home.bar_side() {
                    let hid = BAR_HIDES.swap(hides, Relaxed) != hides;
                    if (SIDE.swap(side, Relaxed) != side) | (BAR_SIZE.swap(size, Relaxed) != size) | hid { resided |= bar_on; } // (hid: a backdrop reaches under a bar that hides)
                    if bar_on && !duskscape_hidden && peek_until.is_none() && resided { settle_area(false); }
                }
                if resided || timed && (ticks % 5 == 0 || fg_now != mon_front) { // (also when the front window changed: a game changes the resolution as it starts)
                    mon_front = fg_now; anim::read_hz();
                    let now = monitors(); read_rates(&now);
                    let rebuild = now.len() != screens.len() || monitor_for(&now, &wanted_name, wanted) != main_at;
                    if !rebuild || now.is_empty() { mon_pending = 0; }
                    if now.is_empty() {}
                    else if rebuild {
                        // a monitor was plugged in or out, or duskscape.'s own has another number now: act once the same new count is read twice in a row, then rebuild what sat on monitors
                        if now.len() != mon_pending { mon_pending = now.len(); } else {
                            mon_pending = 0;
                            screens = now;
                            main_at = monitor_for(&screens, &wanted_name, wanted); MAIN_AT.store(main_at, Relaxed);
                            if wanted_name[0] == 0 && main_at == wanted { wanted_name = screens[main_at].name; } // (the chosen one, off until now)
                            if screens[main_at].name == wanted_name && main_at != wanted { wanted = main_at; std::thread::spawn(move || { let _ = net::send("/settings", true, &format!("{{\"monitor\":{main_at}}}")); }); } // (its new number, for the next start)
                            RAISED.store(0, Relaxed);
                            backdrops.clear(); nwall::forget_shown(); // (dropping a Backdrop closes its window)
                            slides.clear(); full_on.clear(); bar_under_full.clear(); known.clear();
                            if let Some(p) = preview.as_mut() { p.close(); }
                            for (i, screen) in screens.iter().enumerate() {
                                if i != main_at { backdrops.push(nbg::Backdrop::new(target, i, 1000 + i, screen.main(false), proxy.clone(), !duskscape_hidden)); }
                            }
                            if bar_on { // (the Windows taskbar is left to the tick's own hide logic, which also covers a new monitor's)
                                bars.clear();
                                bars = make_bars(target, &screens, &proxy, online); // (hidden until the bars loop below finds no game over them: a monitor waking mid-game flashed a bar over it)
                                refresh = true;
                            }
                            else { bars.clear(); } // (a bar left over would point at a monitor that is gone)
                            if let Some(scr) = screens.get(main_at) { let f = scr.main(main_full); unsafe { SetWindowPos(main_hwnd, 0, f.l, f.t, f.r - f.l, f.b - f.t, 0x0004 | 0x0010) }; }
                            home.owed = true; home.window.request_redraw();
                            bar_log(&format!("monitors changed: {} now, rebuilt", screens.len()));
                        }
                    }
                    else if now != screens || resided {
                        screens = now; resided = false; slides.clear();
                        if let Some(p) = preview.as_mut() { p.close(); }
                        bar_log("monitors changed: sizes read again, windows re-placed");
                        for b in bars.iter_mut() { let s = &screens[b.monitor]; let r = s.bar(); unsafe { SetWindowPos(b.hwnd, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x0004 | 0x0010) }; b.set_rect(r, s.full); }
                        for b in backdrops.iter_mut() { let w = screens[b.monitor].main(false); unsafe { SetWindowPos(b.hwnd, 0, w.l, w.t, w.r - w.l, w.b - w.t, 0x0004 | 0x0010) }; /* (keeps its place in the stack: the search may be open on it) */ b.set_monitor(b.monitor, w); }
                        if let Some(scr) = screens.get(main_at) { let f = scr.main(main_full); unsafe { SetWindowPos(main_hwnd, 0, f.l, f.t, f.r - f.l, f.b - f.t, 0x0004 | 0x0010) }; home.owed = true; home.window.request_redraw(); }
                    }
                }
                if let Some((before, until)) = &revealing {
                    if Instant::now() > *until { revealing = None; reveal_found = None; }
                    else if slow { // (only on slow turns, not every animation frame; a window found now is brought forward on the next one, so it has finished appearing)
                        if let Some((h, was_front)) = reveal_found {
                            if unsafe { IsWindowVisible(h) } == 0 { /* not shown yet: keep waiting until the limit */ }
                            else {
                                let now_front = unsafe { GetForegroundWindow() };
                                // raise it only if the person has not moved on to another window meanwhile
                                // (never over a fullscreen game: pulling a launcher or helper window forward made the game let go of the mouse)
                                let game = { let mut r = Rect::default(); unsafe { GetWindowRect(now_front, &mut r) }; !framed_max(now_front) && screens.iter().any(|s| s.full.filled_by(&r)) };
                                if now_front == was_front && !game || now_front == main_hwnd || backdrops.iter().any(|b| b.hwnd == now_front) || bars.iter().any(|b| b.hwnd == now_front) { bring_to_front(h); }
                                reveal_found = None; revealing = None;
                            }
                        } else { reveal_found = real_windows().into_iter().find(|h| !before.contains(h)).map(|h| (h, unsafe { GetForegroundWindow() })); }
                    }
                }
                // Windows' own search takes the front back as it finishes opening, over duskscape.'s: for a second and a half duskscape. takes it again, and from the 4th
                // try Windows' is closed first with Escape (last: that gives the front back to the administrator's window, which duskscape. may not be allowed to replace).
                // Over any other window nothing stops duskscape. from taking the front, so Windows' is closed at the first look: it showed for a quarter of a second.
                // It stops the moment you close the search or go to any other window.
                if start_chase.as_ref().is_some_and(|c| Instant::now() >= c.1) {
                    let (since, _, mut tries, mut trail) = start_chase.take().unwrap();
                    let raised = RAISED.load(Relaxed); let mine = if raised != 0 { raised } else { main_hwnd };
                    let fg = unsafe { GetForegroundWindow() }; let mut pid = 0; unsafe { GetWindowThreadProcessId(fg, &mut pid) };
                    let theirs = exe_of(pid).is_some_and(|e| is_start(&e));
                    trail += if fg == mine { "d" } else if theirs { "W" } else if fg == start_from { "a" } else { "o" };
                    let open = home.search.open || backdrops.iter().any(|b| b.search.open);
                    let over = since.elapsed() > Duration::from_millis(1500) || !open || !(fg == 0 || fg == mine || theirs || fg == start_from);
                    if !over && fg != mine && fg != 0 {
                        tries += 1;
                        if theirs && tries % 4 == if above_us(start_from) { 0 } else { 1 } && unsafe { GetForegroundWindow() } == fg { trail += "x"; unsafe { keybd_event(0x1B, 0, 0, 0); keybd_event(0x1B, 0, 2, 0); } }
                        else if raised == 0 { front!(); }
                        else { unsafe { SetWindowPos(raised, HWND_TOP, 0, 0, 0, 0, 0x0003) }; bring_to_front(raised); if let Some(b) = backdrops.iter().find(|b| b.hwnd == raised) { b.window.set_focus(); } }
                    }
                    if over { bar_log(&format!("the takeover ended: {trail} (in front at each look: d duskscape., W Windows' search, a the window before it, o another; x Escape sent), search open {open}")); }
                    else { start_chase = Some((since, Instant::now() + Duration::from_millis(40), tries, trail)); }
                }
                // The look at the windows (who is in front, what covers what) asks Windows some 60 questions, 2 ms and now and then 20. Run on every drawn frame, ~220 times a second with the
                // music rings, it was wasted work: a turn that is only a frame skips it, for as long as the loop would sleep with nothing moving (`every`). Any news runs it at once.
                let auto = (auto_hide || bars.first().is_some_and(|b| b.has("barhide"))) && bar_on && !peek_until.is_some_and(|t| Instant::now() < t);
                let mut at = Point { x: 0, y: 0 };
                if auto { unsafe { GetCursorPos(&mut at) }; if mouse_still.0 != (at.x, at.y) { mouse_still = ((at.x, at.y), Instant::now()); } }
                // (every bar slid away: the mouse only matters at the edge that brings one up, so anywhere else the look keeps to its safety net)
                lazy = auto && !waiting && !moving && slides.iter().all(|s| s.away) && !screens.iter().any(|s| at_edge(&s.full, &at));
                look_owed = !look_now(slow || win_news || moving || !shown || revealing.is_some() || start_chase.is_some(), looked.elapsed(), if lazy { every.max(Duration::from_millis(450)) } else { every });
                if look_owed { let _p = Prof("tick: home", Instant::now()); home.tick(); return; }
                looked = Instant::now(); win_news = false;
                // Is a game or video filling a whole monitor right now?
                let front = unsafe { GetForegroundWindow() };
                let mut front_rect = Rect::default();
                unsafe { GetWindowRect(front, &mut front_rect) };
                let class = text_of(front, true);
                let desktop = class == "Progman" || class == "WorkerW" || front == main_hwnd || backdrops.iter().any(|b| b.hwnd == front);
                // The main screen: shown the first time it has what it draws (at the back, as the desktop is), then its timers
                if !shown && home.ready() {
                    home.get_ready();
                    if careful { home.toast = Some(("duskscape. closed twice while starting, so your moving background is off. Pick another in Settings > Background".into(), Instant::now())); }
                    unsafe { SetWindowPos(main_hwnd, HWND_BOTTOM, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010 | 0x0040 | 0x0020) };
                    home.paint_now();
                    home.window.request_redraw(); // and once more now that it is on screen
                    shown = true; nwall::SEEN.store(true, Relaxed);
                }
                if shown {
                    // (behind: a window over duskscape.'s own screen, nothing of it seen. game: anything fullscreen on any screen, a
                    // game on the other monitor too: no PC readout then (nvidia-smi every 3s made games hitch or flash black), but
                    // duskscape. still moves, and focus going to or from that game is not "coming back" to duskscape.)
                    let was_behind = home.behind;
                    let full = !desktop && front != 0 && !framed_max(front);
                    home.game = full && screens.iter().any(|s| s.full.filled_by(&front_rect));
                    home.behind = SCREEN_OFF.load(Relaxed) || duskscape_hidden || front != main_hwnd && screens.get(main_at).is_some_and(|s| all_covered(&s.work, main_hwnd)) || !desktop && front != 0 && (full && screens.get(main_at).is_some_and(|s| s.full.filled_by(&front_rect))
                        || screens.get(main_at).is_some_and(|s| front_rect.l <= s.work.l && front_rect.t <= s.work.t && front_rect.r >= s.work.r && front_rect.b >= s.work.b));
                    if home.behind && nwall::unseen() { gfx::warm_video(); }
                    if was_behind && !home.behind { home.window.request_redraw(); home.came_back(); } // (uncovered: the song's time was not kept up meanwhile)
                    { let _p = Prof("tick: home", Instant::now()); home.tick(); }
                }
                for b in &mut backdrops { let was = b.behind; b.behind = SCREEN_OFF.load(Relaxed) || duskscape_hidden || screens.get(b.monitor).is_some_and(|s| all_covered(&s.work, b.hwnd)); if was && !b.behind { b.window.request_redraw(); } } // (as home.behind: covered by other windows, it stands still)
                if SCREEN_OFF.load(Relaxed) != screen_off { screen_off = !screen_off; if !screen_off { for b in &backdrops { b.window.request_redraw(); } for b in &bars { b.window.request_redraw(); } } } // (on again: the backdrops and taskbars too are drawn as things are now)
                // Raised for the search, duskscape. stays in front after a click on it (it only pins itself back for Esc, the
                // Windows key or opening something). It drops back behind once you go to another program's window.
                if PINNED.load(Relaxed) { main_was_front = false; }
                else if front == main_hwnd { main_was_front = true; }
                else if main_was_front && front != 0 && start_chase.is_none() {
                    let mut pid = 0;
                    unsafe { GetWindowThreadProcessId(front, &mut pid) };
                    if pid != unsafe { GetCurrentProcessId() } { // not our own bar or menu
                        main_was_front = false;
                        PINNED.store(true, Relaxed);
                        unsafe { SetWindowPos(main_hwnd, HWND_BOTTOM, 0, 0, 0, 0, 0x0013) };
                    }
                }
                // A window just minimised can stay "in front", and so can another monitor's backdrop: the keyboard went to it, and the arrow keys did nothing on Home. Home gets it, once
                if shown && !home.behind && PINNED.load(Relaxed) && over_game.is_empty() && start_chase.is_none() && revealing.is_none() && !pop.as_ref().is_some_and(|p| p.shown) && front != 0 && front != main_hwnd && (unsafe { IsIconic(front) } != 0 || backdrops.iter().any(|b| b.hwnd == front && !b.search.open)) {
                    if keyless.0 != front { keyless = (front, Some(Instant::now())); }
                    if keyless.1.is_some_and(|t| t.elapsed() > Duration::from_millis(300)) { keyless.1 = None; bring_to_front(main_hwnd); }
                } else { keyless = (0, None); }
                // The same for the search on another monitor: it shuts and its backdrop goes back behind, or it stayed over your windows there
                // (or open behind them, redrawn for its cursor). Over a game: below.
                if !backdrops.iter().any(|b| b.search.open) { back_was_front = false; }
                else if backdrops.iter().any(|b| b.search.open && b.hwnd == front) { back_was_front = true; }
                else if back_was_front && front != 0 && over_game.is_empty() && start_chase.is_none() {
                    let mut pid = 0;
                    unsafe { GetWindowThreadProcessId(front, &mut pid) };
                    if pid != unsafe { GetCurrentProcessId() } { back_was_front = false; for b in backdrops.iter_mut().filter(|b| b.search.open) { b.toggle_search(true); } }
                }
                // (another program's window came in front some other way, Alt+Tab or a pinned app starting: the same)
                if !over_game.is_empty() && front != 0 && front != over_fg && known.contains(&front) { unlift!(); }
                // the search opened over a game has closed: duskscape.'s windows go back to their usual place under everything
                if !over_game.is_empty() && !home.search.open && !backdrops.iter().any(|b| b.search.open) {
                    PINNED.store(true, Relaxed); // (as unlift!)
                    for h in over_game.drain(..).filter(|h| *h != 0) { unsafe { SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, 0x0013); SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, 0x0013); } }
                    // (closed by a click on the background or Escape, duskscape. still in front: the game gets the keyboard back,
                    // so the taskbar goes down with the search. An app opened from the search comes in front by itself.)
                    let mut pid = 0; unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
                    if pid == unsafe { GetCurrentProcessId() } && over_fg != 0 { bring_to_front(over_fg); } // (a closed game: nothing happens)
                }
                // Safety net: Windows' own desktop in front (Win+D, "Show desktop"): duskscape.'s Home brought back if it was
                // minimised with everything else, so you are never left on a bare desktop
                if (class == "Progman" || class == "WorkerW") && unsafe { IsIconic(main_hwnd) } != 0 { unsafe { ShowWindow(main_hwnd, 4) }; } // 4: show, not taking focus
                let fullscreen = !desktop && front != 0 && !framed_max(front) && screens.iter().any(|s| s.full.filled_by(&front_rect));
                // The Windows key in a game lifts duskscape.'s search and taskbar over it until the search closes. Clicking back
                // into the game did not close it, so the taskbar stayed over the game. Now: the game in front again for
                // 0.4s shuts the search, and the bars go back down with it.
                if !over_game.is_empty() && fullscreen {
                    if game_back.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(400) {
                        game_back = None;
                        if home.search.open { home.toggle_search(); }
                        for b in backdrops.iter_mut() { if b.search.open { b.toggle_search(true); } }
                    }
                } else { game_back = None; }
                // (a game in front, not a video: a Wooting keyboard gets its own lights back meanwhile, wooting.rs)
                spotify::FULLSCREEN.store(fullscreen, Relaxed); // (spotify.rs: its window is not woken under a game)
                if slow { watch_clip(if fullscreen { front } else { 0 }, front_rect); } // (events.rs: the mouse escaping a game, logged)
                let front_exe_once: std::cell::OnceCell<Option<String>> = std::cell::OnceCell::new(); // the front window's program, asked for once per tick and only when needed
                let front_pid = || { let mut pid = 0; unsafe { GetWindowThreadProcessId(front, &mut pid) }; if exe_of(pid).is_some_and(|e| e.to_lowercase().ends_with("\\applicationframehost.exe")) { store_inner_pid(front).filter(|p| *p != 0).unwrap_or(pid) } else { pid } }; // (a Store app: the app inside, not its frame, or a full-screen video passed for a game)
                let front_exe = || front_exe_once.get_or_init(|| exe_of(front_pid())).clone();
                // Windows gives no program the keys pressed while an administrator's window (Task Manager, some games) is in front: the Windows key then opens Windows' own
                // Start or search. With duskscape.'s taskbar on nothing else opens those unasked, so duskscape.'s search comes instead. Never with Valorant running (key_off).
                if front == 0 {} // (between two windows: Start handing over to search as you type is still the same Start)
                else if !(class == "Windows.UI.Core.CoreWindow" && front_exe().is_some_and(|e| is_start(&e))) {
                    let mut pid = 0; unsafe { GetWindowThreadProcessId(front, &mut pid) }; if pid != unsafe { GetCurrentProcessId() } { start_kept = false; }
                    start_from = front; start_seen = false; start_took = None;
                }
                else if !std::mem::replace(&mut start_seen, true) && WINKEY.load(Relaxed) && bar_on && !duskscape_hidden && peek_until.is_none() && !prof_open.key_off {
                    let on_other = backdrops.iter().position(|b| b.search.open && b.hwnd == start_from);
                    let ours = over_game.is_empty() && (on_other.is_some() || home.search.open && start_from == main_hwnd);
                    match start_is(unsafe { GetTickCount64() }.saturating_sub(START_ASKED.load(Relaxed)) <= 1500, start_kept, start_chase.is_some(), ours) {
                        StartIs::Wanted => start_kept = true,
                        StartIs::Chased => {}
                        StartIs::SecondPress => { start_kept = true; HOOK_RENEW.store(true, Relaxed); bar_log("Windows' own search opened over duskscape.'s: the Windows key again, left open"); match on_other { Some(i) => backdrops[i].toggle_search(true), None => home.toggle_search() } }
                        StartIs::Unasked => {
                            start_took = Some(Instant::now()); HOOK_RENEW.store(true, Relaxed); bar_log(&format!("Windows' own search opened by the Windows key: duskscape.'s instead (the listener last heard a key {} ms ago, at worst {} ms late)", unsafe { GetTickCount64() }.saturating_sub(HOOK_SEEN.load(Relaxed)), HOOK_LATE.swap(0, Relaxed))); let _ = proxy.send_event(Msg::Search);
                            start_chase = Some((Instant::now(), Instant::now() + Duration::from_millis(50), 0, String::new()));
                        }
                    }
                }
                wooting::in_game(fullscreen && front_exe().is_some_and(|e| !is_player(&e)));
                // A game whose profile (Settings > Game profiles, profiles.rs) has the Windows key "off" - Valorant as shipped: its
                // anti-cheat and its own fullscreen - gets the careful handling: no Windows-key listener, and the bar
                // waits 1s after it before coming back. Any other fullscreen game: the Windows key and the bar behave as usual.
                let front_prof = if fullscreen { front_exe().and_then(|e| profiles::of(&e)) } else { None };
                let careful = front_prof.as_ref().is_some_and(|p| p.key_off);
                // Game mode: once a game has filled a screen for 3 seconds, this loop checks in once a second instead of 7
                // times, and the programs picked in Settings are closed politely (as their own close button would). 2 seconds
                // after no game fills a screen, they open again. A browser or video player filling the screen is not a game.
                let mut back = vec![];
                let gaming = game_mode && fullscreen && front_exe().is_some_and(|e| !is_player(&e));
                // Which of the programs asked to close really went (a "save first?" box may keep one open): only those open again later
                if game_on { let closed = &mut game_closed; game_pending.retain(|(h, e)| { if unsafe { IsWindowVisible(*h) } != 0 { return true; } if !closed.contains(e) { closed.push(e.clone()); } false }); }
                if gaming {
                    game_off_at = None;
                    if game_on && !pid_alive(game_pid) { game_pid = front_pid(); } // game A ended while game B runs: follow B
                    if !game_on && game_at.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(3) {
                        game_on = true;
                        game_pid = front_pid();
                        let game_close = profiles::closes(front_prof.as_ref(), &game_close); // (this game's own list too, or only that)
                        for w in open_windows() {
                            let name = w.exe.rsplit('\\').next().unwrap_or("").to_lowercase().trim_end_matches(".exe").to_string();
                            if w.hwnd != front && !name.is_empty() && game_close.contains(&name) {
                                unsafe { PostMessageW(w.hwnd, 0x0010, 0, 0) }; // WM_CLOSE
                                game_pending.push((w.hwnd, w.exe.clone()));
                            }
                        }
                    }
                } else {
                    game_at = None;
                    // Game mode lasts while the game's program runs (alt-tab, a launcher in front...): it ends when that has exited, or after 60s with no game filling a screen
                    // (no game in front here, so a dead pid means it really ended; 60s for a pid we never learned, 10 min for one that lingers: a browser that went fullscreen for a video)
                    if game_on && (!game_mode || (game_pid != 0 && !pid_alive(game_pid)) || game_off_at.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(if game_pid == 0 { 60 } else { 600 })) {
                        game_on = false; game_off_at = None;
                        { let closed = &mut game_closed; game_pending.retain(|(h, e)| { if unsafe { IsWindowVisible(*h) } != 0 { return true; } if !closed.contains(e) { closed.push(e.clone()); } false }); } // a program that closed in the last tick still reopens
                        game_pending.clear();
                        back = std::mem::take(&mut game_closed);
                    }
                }
                // (kept in a file, in case duskscape. ends before the game does; gone before the programs open, so none is opened twice)
                if game_saved != (game_pid, game_closed.len()) {
                    game_saved = (game_pid, game_closed.len());
                    if game_closed.is_empty() { let _ = std::fs::remove_file(&game_file); } else { hub::util::write_safe_fast(&game_file, format!("{game_pid}\n{}\n{}", exe_of(game_pid).unwrap_or_default(), game_closed.join("\n"))); }
                }
                reopen(back);
                // Memory handed back to Windows (windows.rs trim_memory): all of duskscape.'s once a game or another window has
                // filled its screen for 10s.
                let hidden = game_on || !desktop && front != 0 && screens.get(main_at).is_some_and(|s| front_rect.l <= s.work.l && front_rect.t <= s.work.t && front_rect.r >= s.work.r && front_rect.b >= s.work.b);
                if !hidden { hidden_since = None; trimmed_hidden = false; }
                else if !trimmed_hidden && hidden_since.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(10) { trimmed_hidden = true; trim_memory(); }
                // and once a minute: duskscape., when using over 60 MB of RAM, hands back what it is not
                // using (it comes back from Windows' standby list in a moment when needed). In use it needs ~40-49 MB, so only a
                // spike (a page full of pictures) is trimmed; 120 let a 108 MB spike stay.
                // (every 15s over 30 MB was too eager: while the song's time redraws each second, what was handed back was taken back at
                // once, thousands of page faults a minute; now only a real rise, once a minute)
                // (every song's and page's crossfade leaves its old frame in Direct2D's store of used pictures, 8 MB a screen, and going through the live wallpapers 40: what nothing uses any more goes within seconds, not at the next minute)
                if anim::wake().is_none() && (home.behind || home.settled()) && nwall::closed() { gfx::give_back_old(); }
                if card_check.elapsed() > Duration::from_secs(5) && anim::wake().is_none() && (home.behind || home.settled()) { card_check = Instant::now(); gfx::few_lines(100); if grown(gfx::used(), &mut card_usual, &mut card_tries) { gfx::give_back_old(); } }
                if mem_check.elapsed() > Duration::from_secs(60) && anim::wake().is_none() && (home.behind || home.settled()) { mem_check = Instant::now(); home.rest(); for b in &mut backdrops { b.rest(); } for b in &bars { b.rest(); } if let Some(p) = &preview { p.rest(); } if let Some(p) = &pop { p.rest(); } gfx::give_back(); if spike(trim_over(usize::MAX), &mut mem_usual, &mut mem_trimmed) { trim_memory(); } } // (never in the middle of a page change, nor right before one: the frames after it had it all to fetch again)
                // The Windows-key listener only exists while the extra is on AND no game whose profile says "off" is running.
                // For such a game it is removed entirely, so there is nothing for an anti-cheat to see and the key behaves normally.
                // (checked every 450ms, and at once when the profiles change: the listener is off from the moment a game with the
                // Windows key "off" - Valorant or its launcher - starts until it has closed, tabbed out included. No gap where it
                // is on while that game runs. To have the key caught in it, its profile says so: nothing else overrides "off".)
                prof("tick: monitors, reveal, front window", tp); tp = Instant::now();
                if timed || profiles::changed() { let t0 = Instant::now(); prof_open = profiles::open(); prof("tick: running games check", t0); }
                EVENTS_OFF.store(prof_open.key_off, Relaxed); // (events.rs: no window listeners either while such a game runs)
                EVENTS_SLOW.store(game_on, Relaxed);
                let want_hook = WINKEY.load(Relaxed) && !(careful || prof_open.key_off);
                HOOK_WANTED.store(want_hook, Relaxed); // key_thread installs or removes it
                HOTKEY_WANTED.store(if careful || prof_open.key_off { 0 } else { HOTKEY.load(Relaxed) }, Relaxed); // (such a game keeps the search key too)

                // The taskbar that slides away (auto_hide). It only goes while duskscape. itself is what you see, comes back up
                // when the mouse touches the screen's edge there, and goes again half a second after the mouse leaves it.
                let always = bars.first().is_some_and(|b| b.has("barhide")); // Extras > Hide the taskbar: everywhere, not only over duskscape.
                let auto = (auto_hide || always) && bar_on && !peek_until.is_some_and(|t| Instant::now() < t);
                slides.resize_with(screens.len(), Slide::default);
                let dt = if slides.iter().any(Slide::moving) { slide_at.elapsed().as_secs_f32() } else { 0.016 } * anim::speed(); // (the first step: not the time they lay still)
                slide_at = Instant::now();
                for (i, s) in slides.iter_mut().enumerate() {
                    let scr = screens[i]; let r = scr.bar();
                    if auto && (always || i == main_at) {
                        let here = at.x >= scr.full.l && at.x < scr.full.r && at.y >= scr.full.t && at.y < scr.full.b;
                        let strip_up = preview.as_ref().is_some_and(|p| unsafe { IsWindowVisible(p.hwnd) } != 0);
                        // (slides away only over duskscape. itself: on Windows' own bare desktop it stays, or there'd be no taskbar at all)
                        // (or duskscape.'s Home is what shows on its monitor while you play on the other: the game in front, the bar still slides away here)
                        let home_seen = unsafe { GetAncestor(WindowFromPoint(Point { x: (scr.full.l + scr.full.r) / 2, y: (scr.full.t + scr.full.b) / 2 }), 2) } == main_hwnd;
                        if !((desktop && class != "Progman" && class != "WorkerW") || home_seen || always) { s.up(); }
                        else if s.away { if at_edge(&scr.full, &at) { s.up(); } }
                        else if strip_up || (here && at.x >= r.l - 8 && at.x < r.r + 8 && at.y >= r.t - 8 && at.y < r.b + 8) { s.left = None; }
                        else if s.left.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(500) { s.away = true; s.left = None; }
                    } else { s.up(); }
                    if s.moving() {
                        s.at = if s.away { (s.at + dt / 0.22).min(1.0) } else { (s.at - dt / 0.15).max(0.0) }; // away in .22s, up in .15s
                        let (dx, dy) = match edge() { 1 => (0, r.t - r.b), 2 => (r.l - r.r, 0), 3 => (r.r - r.l, 0), _ => (0, r.b - r.t) }; // where it is once fully away
                        // (another monitor there: it stays in place and only hides, below, or it slid across that one)
                        let beside = screens.iter().any(|o| o.full != scr.full && r.l + dx < o.full.r && r.r + dx > o.full.l && r.t + dy < o.full.b && r.b + dy > o.full.t);
                        let off = |px: i32| if beside { 0 } else { (nbar::ease(s.at) * px as f32).round() as i32 };
                        let (x, y) = (r.l + off(dx), r.t + off(dy));
                        for b in bars.iter().filter(|b| b.monitor == i) { unsafe { SetWindowPos(b.hwnd, 0, x, y, 0, 0, 0x0001 | 0x0004 | 0x0010) }; } // move only
                    }
                }
                if let Some(scr) = screens.get(main_at).copied() {
                    let r = scr.bar();
                    // With duskscape.'s taskbar on, the main window always covers the whole monitor, under the taskbar too: it is
                    // never resized when a page wants the taskbar out of the way. Instead the main screen is told how much
                    // room the taskbar takes at the bottom (bottom_pad), 0 on the pages where it slides away.
                    if main_full != bar_on {
                        main_full = bar_on;
                        let f = scr.main(bar_on);
                        unsafe { SetWindowPos(main_hwnd, 0, f.l, f.t, f.r - f.l, f.b - f.t, 0x0004 | 0x0010) }; // keep its place in the stack
                    }
                    let k = home.window.scale_factor() as f32;
                    let pad = if bar_on && !auto { (if edge() == 0 { (scr.full.b - r.t) as f32 / k } else { 0.0 }, pads(k)) } else { (0.0, [0.0; 3]) };
                    if pad != bar_pad { bar_pad = pad; (home.bottom_pad, home.pads) = pad; home.window.request_redraw(); }
                }

                if !bar_on { return; }
                // A game whose profile asks for it running (in front or not; Valorant as shipped): Windows' own taskbar instead of
                // duskscape.'s, or none at all, until it closes. (Marked as a peek
                // that just ended, so duskscape.'s bars are brought fully up to date again afterwards, as after Peek.)
                if !prof_open.bar.is_empty() && !duskscape_hidden { // (Hide duskscape. stays hidden, whatever starts)
                    peek_until = Some(Instant::now());
                    for b in &bars { if unsafe { IsWindowVisible(b.hwnd) } != 0 { unsafe { ShowWindow(b.hwnd, SW_HIDE) }; } }
                    if timed { show_windows_taskbar(prof_open.bar == "windows"); }
                    return;
                }
                // Windows' own Start or search in front while a bar is down under a game (an administrator game gets no Windows key from
                // duskscape.'s hook): Windows' taskbar is shown through the same peek, until that window is no longer in front. By exe name.
                let shell_ui = front != 0 && !duskscape_hidden && !start_took.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) && (peek_until.is_some() || bars.iter().any(|b| unsafe { IsWindowVisible(b.hwnd) } == 0)) && { front_exe().is_some_and(|e| is_start(&e)) };
                if shell_ui {
                    peek_until = Some(Instant::now());
                    for b in &bars { if unsafe { IsWindowVisible(b.hwnd) } != 0 { unsafe { ShowWindow(b.hwnd, SW_HIDE) }; } }
                    if timed { windows_taskbar(true); }
                    return;
                }
                if let Some(until) = peek_until {
                    if Instant::now() < until { return; }
                    if matches!(class.as_str(), "Windows.UI.Core.CoreWindow" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame") { return; } // (Windows' Start, search or Alt+Tab (the last name: Windows 10's) still open: keep its taskbar)
                    peek_until = None;
                    refresh = true; // (the bars are back: their windows read again on the next turn)
                }
                if timed { show_windows_taskbar(false); } // Windows sometimes brings it back by itself

                // ...and get that monitor's bar out of the way.
                // A bar is on top of everything, so one shown over a fullscreen game knocks the game out of its own
                // fullscreen mode for a moment: a black flash. So after a fullscreen window it only comes back once that
                // window has been out of front for 1s (not for a popup or notification taking focus for an instant), and
                // nothing changes while no window is in front at all (mid-switch). Straight back for duskscape. itself.
                held_any = false;
                let mut up = vec![]; // (the bars to show)
                for b in &bars {
                    if bars.iter().any(|x| x.hwnd == front) { continue; } // (one of duskscape.'s own bars in front, clicked or hovered: no bar changes, so the other monitor's doesn't pop up)
                    // ...or, whatever is in front (the desktop, duskscape. itself, nothing at all): another program's window fills this
                    // monitor and is the one on top at its middle. A game that lost the "in front" mark for a moment, or was
                    // never seen in front, is still a game on screen: the bar stays down.
                    let on_top_full = {
                        let f = screens[b.monitor].full;
                        let top = unsafe { GetAncestor(WindowFromPoint(Point { x: (f.l + f.r) / 2, y: (f.t + f.b) / 2 }), 2) }; // 2: its top-level window
                        let (mut pid, mut tr) = (0, Rect::default());
                        unsafe { GetWindowThreadProcessId(top, &mut pid); GetWindowRect(top, &mut tr) };
                        let c = text_of(top, true);
                        top != 0 && pid != unsafe { GetCurrentProcessId() } && c != "Progman" && c != "WorkerW" && !framed_max(top) && f.filled_by(&tr)
                    };
                    let covered = over_game.is_empty() && (on_top_full || (!desktop && front != 0 && !framed_max(front) && screens[b.monitor].full.filled_by(&front_rect)));
                    // Still under that game: it is still there filling the monitor, and what is in front now is not a real
                    // window (or duskscape. itself) on this same monitor. So an overlay, a popup, a click on the other monitor
                    // or a moment with nothing in front no longer brings the bar up over the game.
                    if covered && !desktop && front != 0 && !framed_max(front) && screens[b.monitor].full.filled_by(&front_rect) { full_on.insert(b.hwnd, front); }
                    let held = !covered && over_game.is_empty() && full_on.get(&b.hwnd).is_some_and(|&g| {
                        let mut gr = Rect::default();
                        unsafe { GetWindowRect(g, &mut gr) };
                        let f = screens[b.monitor].full;
                        let mut cloaked = 0; unsafe { DwmGetWindowAttribute(g, 14, &mut cloaked, 4) }; // cloaked: moved to another virtual desktop
                        let there = unsafe { IsWindowVisible(g) != 0 && IsIconic(g) == 0 } && cloaked == 0 && !framed_max(g) && f.filled_by(&gr);
                        let (cx, cy) = ((front_rect.l + front_rect.r) / 2, (front_rect.t + front_rect.b) / 2);
                        let front_here = front != 0 && front != g && (desktop || known.contains(&front)) && cx >= f.l && cx < f.r && cy >= f.t && cy < f.b;
                        there && !front_here
                    });
                    if !covered && !held { full_on.remove(&b.hwnd); }
                    held_any |= held;
                    let gone = slides.get(b.monitor).is_some_and(|s| s.at >= 1.0); // slid fully away: hidden too, so it can't show on a monitor below
                    let visible = unsafe { IsWindowVisible(b.hwnd) } != 0;
                    if covered && careful { bar_under_full.insert(b.hwnd, None); }
                    // (its second starts counting only once nothing else keeps the bar down)
                    let under = bar_under_full.get_mut(&b.hwnd).map(|since| if covered || held || gone || desktop || front == 0 { Duration::ZERO } else { since.get_or_insert_with(Instant::now).elapsed() });
                    let Some(hide) = bar_hides(covered, held, gone, desktop, front == 0, under) else { continue };
                    if !hide { bar_under_full.remove(&b.hwnd); }
                    if hide == visible {
                        if visible { unsafe { ShowWindow(b.hwnd, SW_HIDE) }; } else { up.push(b.hwnd); }
                        if visible { let mut pid = 0; unsafe { GetWindowThreadProcessId(front, &mut pid) }; bar_log(&format!("bar {} hidden: covered={} held={} gone={} on_top_full={} front {:?} [{}]", b.monitor, covered, held, gone, on_top_full, exe_of(pid).unwrap_or_default().rsplit('\\').next().unwrap_or(""), class)); } // (and why one went down, and what was in front)
                        // (why a bar came up, kept in data\bar-log.txt: to find what still brings it up over a game)
                        if !visible && front != 0 && front != main_hwnd {
                            let mut pid = 0; unsafe { GetWindowThreadProcessId(front, &mut pid) };
                            bar_log(&format!("bar {} shown: front {:?} [{}] rect {},{},{},{} screen {},{},{},{} desktop={} over_game={} on_top_full={}", b.monitor,
                                exe_of(pid).unwrap_or_default().rsplit('\\').next().unwrap_or(""), class, front_rect.l, front_rect.t, front_rect.r, front_rect.b,
                                screens[b.monitor].full.l, screens[b.monitor].full.t, screens[b.monitor].full.r, screens[b.monitor].full.b, desktop, over_game.len(), on_top_full));
                        }
                    }
                }

                for b in bars.iter_mut().filter(|b| up.contains(&b.hwnd)) { b.come_up(); }
                // (a window's new title is only news while a bar shows it, events.rs; as one comes up its list is read again)
                BAR_SEEN.store(bars.iter().any(|b| unsafe { IsWindowVisible(b.hwnd) } != 0), Relaxed);
                if !up.is_empty() { refresh = true; }

                prof("tick: games, taskbars shown", tp);
                if !slow { return; }
                let tp = Instant::now();
                // Extras > "Taskbar matches the window above": a window reaching down to a bar lends it its colour, read from
                // the screen just above the bar (the most common of 5 dots; too light a colour is left alone, the bar's
                // white text and icons would not show on it)
                // (looked at on the timed turns, and at once when another window is in front or it moved: not for every changed title)
                let look = timed || tint_for != (front, front_rect); tint_for = (front, front_rect);
                for b in bars.iter_mut() {
                    let w = screens[b.monitor].work;
                    // a maximised window in front on this monitor: the bar can go solid (Settings > Background > Taskbar)
                    let maxed = !desktop && front != 0 && unsafe { IsZoomed(front) != 0 } && { let (cx, cy) = ((front_rect.l + front_rect.r) / 2, (front_rect.t + front_rect.b) / 2); cx >= w.l && cx < w.r && cy >= w.t && cy < w.b };
                    if maxed != b.maxed { b.maxed = maxed; b.window.request_redraw(); }
                    let touching = b.has("barmatch") && !desktop && !fullscreen && front != 0 && against(&front_rect, &w);
                    if touching && !look { continue; }
                    let tint = touching.then(|| {
                        let dots = unsafe { dots_at(&w) };
                        dots.iter().copied().max_by_key(|c| dots.iter().filter(|d| *d == c).count())
                    }).flatten().map(|c| windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { r: (c & 0xff) as f32 / 255.0, g: ((c >> 8) & 0xff) as f32 / 255.0, b: ((c >> 16) & 0xff) as f32 / 255.0, a: 1.0 })
                        .filter(|c| 0.299 * c.r + 0.587 * c.g + 0.114 * c.b < 0.55);
                    let same = match (b.tint, tint) { (Some(a), Some(c)) => a.r == c.r && a.g == c.g && a.b == c.b, (None, None) => true, _ => false };
                    if !same { b.tint = tint; b.window.request_redraw(); }
                }
                prof("tick: taskbar colours", tp);
                // The list of windows: when Windows said it changed or a bar was clicked; else every 4th timed turn (1.8s), in
                // case some change was never announced.
                if !asked && ticks % 4 != 0 { return; }
                let t0 = Instant::now(); let list = open_windows(); prof("tick: window list", t0);
                known = list.iter().map(|w| w.hwnd).collect();
                let wins: Vec<nbar::Win> = list.iter().map(|w| nbar::Win { h: w.hwnd, t: w.title.clone(), p: w.exe.clone(), a: w.hwnd == front, m: w.minimised }).collect();
                for b in &mut bars { b.set_windows(wins.clone()); } // it redraws only if something changed
            }
            // While something moves: each frame waits for the screen's own refresh, then the next is drawn at once. Timed waits
            // drifted against the refresh, so now and then two frames fell in one refresh and none in the next: a judder.
            Event::RedrawEventsCleared if anim::wake().is_some() || slides.iter().any(Slide::moving) => { let _p = Prof("waiting for the screen", Instant::now()); unsafe { DwmFlush() }; *control_flow = ControlFlow::Poll; }
            // The same for what moves all song long (music rings, sound bars, vinyl), one frame every so many refreshes
            Event::RedrawEventsCleared => {
                let n = [nwall::pace(), if shown { home.pace() } else { 0 }].into_iter().filter(|n| *n > 0).min().unwrap_or(0);
                if n > 0 {
                    let (t, gap) = (Instant::now(), anim::frame() * n - anim::frame() / 2);
                    for _ in 0..n { unsafe { DwmFlush() }; if paced_at.elapsed() >= gap { break; } } // (counted from the frame before: drawing that ran past a refresh has used that one up. Always waiting for all of them gave uneven frames, ~100 a second for 135)
                    paced_at = Instant::now();
                    if t.elapsed() > Duration::from_millis(1) { *control_flow = ControlFlow::Poll; } // (a screen that is off doesn't make it wait: then the timed wait above stands, or this would spin)
                }
            }
            _ => {}
        }
    });
}
