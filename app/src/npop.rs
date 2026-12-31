// ---- perch2's own right-click menus and the volume mixer: a small dark card with rounded corners, drawn with Direct2D,
// in place of Windows' plain menus (the user found those ugly). One window, made once and kept, shown where the mouse is.
// It never takes focus (like the taskbar), so a click anywhere else is caught by a mouse hook while it is up and closes it.
// Menus: the owner (a taskbar or a page) gets the line picked back as Msg::PopPick. Lines are the same as before: "-" is a
// dividing line, "✓ " in front marks the one in use. The mixer: a slider and a mute button per program making sound
// (the hub's /appvol, the same list as the page's mixer.js). The taskbar's "^" panel: the main volume, the sound output and
// the background programs' icons (tray.rs) in a grid, as Windows 11's hidden-icons flyout has them.
use crate::gfx::{self, hex, rect, Font};
use crate::json::J;
use crate::{net, Msg};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tao::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::Window;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget};

// A picture's pixels and, beside them, its bitmap on the current surface: made on first draw, not every frame. Pop::gen changes when the surface is made again, which drops it.
pub struct Pic { px: gfx::Px, bmp: std::cell::RefCell<Option<(u32, ID2D1Bitmap)>> }
impl Pic {
    fn new(px: gfx::Px) -> Pic { Pic { px, bmp: Default::default() } }
    fn bitmap(&self, rt: &ID2D1RenderTarget, scale: f32, gen: u32) -> Option<ID2D1Bitmap> {
        if let Some((g, b)) = &*self.bmp.borrow() { if *g == gen { return Some(b.clone()); } }
        let b = gfx::bitmap(rt, &self.px, scale)?; *self.bmp.borrow_mut() = Some((gen, b.clone())); Some(b)
    }
}
fn pics(v: Vec<(String, Option<gfx::Px>)>) -> Vec<(String, Option<Pic>)> { v.into_iter().map(|(n, p)| (n, p.map(Pic::new))).collect() }

pub const ID: usize = 3100; // its answers from the hub (Msg::Net; nhome.rs has 3000)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Owner { Bar(usize), Home, Out } // a taskbar (by monitor), the main screen, the panel's sound-output menu (handled here)

const PAD: f32 = 6.0; // inside the card, round the rows
const ROW: f32 = 38.0;
const SEP: f32 = 11.0;
const SONG: f32 = 48.0; // a queue line with its cover ("@song Title\tArtist", nhome.rs): the cover 36px, the artist under the title
const BRIGHT: f32 = 58.0; // the background menu's sliders ("@bright 100" and "@vivid 100", percent): the name, the slider under it
fn bright_of(label: &str) -> Option<f32> { label.strip_prefix("@bright ").or_else(|| label.strip_prefix("@vivid "))?.parse().ok() }
// where its knob is (0..1) for a percent, and back: 20 to 180, as it is in the middle, which it catches on
fn knob(pct: f32) -> f32 { (pct - 20.0) / 160.0 }
fn percent(v: f32) -> f32 { let p = (20.0 + 160.0 * v.clamp(0.0, 1.0)).round(); if (p - 100.0).abs() <= 4.0 { 100.0 } else { p } }
fn row_h(label: &str) -> f32 { if label == "-" { SEP } else if label.starts_with("@song ") { SONG } else if bright_of(label).is_some() { BRIGHT } else { ROW } }
// a line of Windows' desktop menu (nshell.rs), "@win FLAGS\tText\tShortcut": "!" can't be used now, ">" opens a list, "<" goes back, then its picture's number or one of our icons' names
struct WinLine<'a> { grey: bool, sub: bool, back: bool, icon: &'a str, text: &'a str, key: &'a str }
fn win_of(label: &str) -> Option<WinLine<'_>> {
    let mut p = label.strip_prefix("@win ")?.splitn(3, '\t');
    let (f, text, key) = (p.next()?, p.next()?, p.next().unwrap_or(""));
    Some(WinLine { grey: f.contains('!'), sub: f.contains('>'), back: f.contains('<'), icon: f.trim_start_matches(['!', '>', '<']), text, key })
}
fn song_of(label: &str) -> Option<(&str, &str)> { label.strip_prefix("@song ").map(|s| s.split_once('\t').unwrap_or((s, ""))) }
// where the hub has a queued song's cover (extra "qcovers": it says 404 while that is off, or when it found none)
pub fn cover_path(title: &str, artist: &str) -> String { format!("/queue/cover/0?k={}", net::enc(&format!("{title}{artist}"))) }
const MIX_W: f32 = 340.0;
const MIX_HEAD: f32 = 46.0;
const MIX_ROW: f32 = 56.0;
// the "^" panel: 5 icons of 40px a row with 8px between, 16px in from the sides; the sound part above them
const P_W: f32 = 264.0;
const P_CELL: f32 = 40.0;
const P_GAP: f32 = 8.0;
const P_COLS: usize = 5;
const P_VOL: f32 = 52.0; // the volume row's top
const P_GRID: f32 = 113.0; // the icons' top (under the divider)
const TEXT: &str = "#f2f2f4";
const DIM: &str = "#9a9aa3";
const CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
const SPEAKER: [&str; 2] = ["M4 9v6h4l5 4V5L8 9z", "M15.5 8.5a5 5 0 0 1 0 7l-1.4-1.4a3 3 0 0 0 0-4.2zM18.3 5.7a9 9 0 0 1 0 12.6l-1.4-1.4a7 7 0 0 0 0-9.8z"];
const MUTED_X: &str = "M16 9l5 6M21 9l-5 6";
// Each menu line's icon (24 grid, drawn as lines): named in front of it ("@speaker Headphones"), else picked from its words.
fn icon_for(label: &str) -> (&'static str, &str) {
    const I: [(&str, &str); 27] = [("drop", "M12 3L7 10a6.2 6.2 0 1 0 10 0L12 3"), ("sun", "M12 8a4 4 0 1 0 0.01 0M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"),
        ("home", "M3 11 12 4l9 7v9H15v-6H9v6H3z"), ("gear", "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2zM9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0"), // (Lucide's "settings", ISC licence)
        ("chart", "M3 12h4l3-8 4 16 3-8h4"), ("desktop", "M3 5h18v11H3zM8 20h8M12 16v4"), ("bar", "M3 4h18v16H3zM3 15h18"),
        ("close", "M6 6l12 12M18 6 6 18"), ("end", "M12 3a9 9 0 1 0 0.01 0M5.6 5.6l12.8 12.8"), ("open", "M14 4h6v6M20 4l-9 9M18 14v6H4V6h6"),
        ("pin", "M9 4h6l-1 6 4 4H6l4-4zM12 14v6"), ("lock", "M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3"), ("moon", "M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z"),
        ("restart", "M20 12a8 8 0 1 1-2.3-5.6M20 4v5h-5"), ("power", "M12 3v9M6.3 6.3a8 8 0 1 0 11.4 0"), ("speaker", "M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 0 1 0 6"),
        ("mic", "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3"), ("note", "M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0a3 3 0 1 1 6 0M20 16a3 3 0 1 1-6 0a3 3 0 1 1 6 0"),
        ("mute", "M4 9v6h4l5 4V5L8 9zM16 9l5 6M21 9l-5 6"), ("folder", "M3 6h6l2 2h10v11H3z"), ("trash", "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"), ("info", "M12 3a9 9 0 1 0 0.01 0M12 11v6M12 7v.5"),
        ("heart", "M12 21 3.5 12.5A5 5 0 0 1 12 6a5 5 0 0 1 8.5 6.5Z"),
        ("pencil", "M4 20l1-5L16 4l4 4L9 19zM13 7l4 4"), ("terminal", "M3 5h18v14H3zM7 9l3 3-3 3M12 15h5"), ("plus", "M12 5v14M5 12h14"), ("back", "M15 5l-7 7 7 7")]; // (arcs and lines only: gfx's path reader skips curves)
    let pick = |n: &str| I.iter().find(|i| i.0 == n).map_or("", |i| i.1);
    if let Some(rest) = label.strip_prefix('@') { let (n, t) = rest.split_once(' ').unwrap_or((rest, "")); return (pick(n), t); }
    let l = label.to_lowercase();
    let n = [("show duskscape", "home"), ("duskscape. settings", "gear"), ("settings", "gear"), ("task manager", "chart"), ("minimi", "desktop"), ("taskbar for", "bar"),
        ("close window", "close"), ("close duskscape", "close"), ("end task", "end"), ("unpin", "pin"), ("pin ", "pin"), ("open", "open"), ("lock", "lock"), ("sleep", "moon"),
        ("restart", "restart"), ("shut down", "power"), ("mute", "mute"), ("folder", "folder"), ("remove", "trash"), ("delete", "trash")]
        .iter().find(|(k, _)| l.contains(k)).map_or("", |(_, n)| n);
    (pick(n), label)
}

enum Mode { Menu(Owner, Vec<(String, bool)>), Mixer, Tray(Vec<(String, Option<Pic>)>), Clock } // Tray: the "^" panel (sound, then the programs in Windows' notification area, tray.rs). Clock: the calendar and notifications (nnotify.rs)
const TRAY_EMPTY: &str = "No programs in the background.";
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Row(usize), Slider(usize), Mute(usize), Out, Mix, Clock(crate::nnotify::Hit) } // Out, Mix: the panel's sound output and its Mixer button

// where the card is on screen (physical pixels), for the mouse hook; and whether the hook is wanted (hook_thread)
static AT: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
static HOOK_ON: AtomicBool = AtomicBool::new(false);
pub static HOME_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // one of the main screen's menus is on screen (Home itself is not told when one closes without a pick)
static PRELOAD: AtomicU32 = AtomicU32::new(0); // which preload of queue covers is the newest: an older one stops
unsafe extern "system" fn mouse_hook(code: i32, w: usize, l: isize) -> isize {
    // a button pressed outside the card closes it (the press still goes on to whatever is there, as with Windows' menus)
    if code >= 0 && HOOK_ON.load(Relaxed) && matches!(w, 0x201 | 0x204 | 0x207 | 0x20B) {
        let p = &*(l as *const [i32; 2]);
        let r = [AT[0].load(Relaxed), AT[1].load(Relaxed), AT[2].load(Relaxed), AT[3].load(Relaxed)];
        if p[0] < r[0] || p[0] >= r[2] || p[1] < r[1] || p[1] >= r[3] {
            if let Some(px) = crate::KEY_PROXY.get() { if let Ok(px) = px.lock() { let _ = px.send_event(Msg::PopClose); } }
        }
    }
    crate::CallNextHookEx(0, code, w, l)
}
// The hook's own thread, as key_thread (keys.rs): Windows asks it about every mouse move first, and on the thread that draws
// a busy moment there held up the mouse on the whole PC. Made at the first menu; asleep, with no hook, while none is open.
fn hook_thread() -> std::thread::Thread {
    std::thread::spawn(|| unsafe {
        crate::SetThreadPriority(crate::GetCurrentThread(), 15); // 15 = time critical
        let mut hook: isize = 0;
        let mut msg = [0usize; 6];
        loop {
            if !HOOK_ON.load(Relaxed) {
                if hook != 0 { crate::UnhookWindowsHookEx(hook); hook = 0; }
                std::thread::park(); // (until open() wakes it)
                continue;
            }
            if hook == 0 { hook = crate::SetWindowsHookExW(14, mouse_hook, crate::GetModuleHandleW(std::ptr::null()), 0); } // 14 = low-level mouse
            crate::MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 100, 0x04FF); // (100ms: to see the menu close)
            while crate::PeekMessageW(&mut msg, 0, 0, 0, 1) != 0 { crate::DispatchMessageW(&msg); }
        }
    }).thread().clone()
}

pub struct Popup {
    pub window: Window, pub hwnd: isize, proxy: EventLoopProxy<Msg>, rt: Option<(gfx::Surface, f32, (u32, u32))>, gen: std::cell::Cell<u32>,
    k: f32, size: (f32, f32), anchor: (i32, i32), stay: Option<(i32, i32, i32, i32)>, styled: bool, pub shown: bool,
    own_edge: bool, closing: bool, place: (i32, i32, bool), moved: i32, // own_edge: Windows 10, which has no edge for it (new) | fading out after hide(); where fit put it (and: above the mouse) and how far from there it is drawn now, on its way in
    mode: Mode, accent: D2D1_COLOR_F, fonts: Option<(Font, Font, Font)>, // menu line, mixer heading, app name
    mouse: Option<(f32, f32)>, hover: Option<Hit>, down: Option<Hit>,
    outs: Vec<(String, String, bool)>, // the sound outputs (the hub's /audio): id, name, in use
    tray_keys: Vec<crate::tray::Key>,   // the identity of each row of the "^" panel's copy, so a click finds the same program even if the live list moved
    apps: Vec<(String, f32, bool)>, drag: Option<usize>, unsaved: bool, wheel_left: f32, sent: Instant, touched: Instant, next_read: Instant,
    clock: crate::nnotify::Panel, // the clock's panel: calendar and notifications
    scroll: f32, // a menu taller than its card (a long queue): how far the wheel moved it
    covers: std::collections::HashMap<String, Option<Pic>>, // queue covers by title+artist (None: asked for, or it has none)
    win_pics: Vec<Pic>, swapped: Option<Instant>, // the pictures of Windows' desktop menu; when the open menu last became another list
    opened: u32, fg: isize, // the window in front when it opened: if that changes (Alt+Tab, Win key) the card closes
    pub shut: Option<Instant>, // when a press outside the card closed it (just_shut)
}

impl Popup {
    pub fn new(target: &EventLoopWindowTarget<Msg>, proxy: EventLoopProxy<Msg>) -> Popup {
        let (window, hwnd) = crate::nbar::native_window(target, "duskscape. menu", crate::Rect { l: 0, t: 0, r: 200, b: 100 }, crate::Kind::Preview, false);
        let own_edge = unsafe {
            let round: u32 = 2; // DWMWCP_ROUND: Windows 11's rounded corners, as its own menus have
            crate::DwmSetWindowAttribute(hwnd, 33, &round, 4);
            let edge: u32 = 0x0036_3030; // DWMWA_BORDER_COLOR, 0x00BBGGRR: #303036, a faint edge
            crate::DwmSetWindowAttribute(hwnd, 34, &edge, 4) != 0 // (Windows 10 knows neither: a square card, as its own menus are, and draw_all draws the edge)
        };
        let now = Instant::now();
        let p = Popup { window, hwnd, proxy, rt: None, gen: Default::default(), k: 1.0, size: (200.0, 100.0), anchor: (0, 0), stay: None, styled: false, shown: false, own_edge, closing: false, place: (0, 0, false), moved: 0,
            mode: Mode::Mixer, accent: hex("#e8173f", 1.0), fonts: None, mouse: None, hover: None, down: None,
            outs: vec![], tray_keys: vec![], apps: vec![], drag: None, unsaved: false, wheel_left: 0.0, sent: now, touched: now - Duration::from_secs(10), next_read: now, clock: crate::nnotify::Panel::new(), scroll: 0.0, covers: Default::default(), win_pics: vec![], swapped: None, opened: 0, fg: 0, shut: None };
        p.load_look();
        p
    }
    pub fn dragging(&self) -> bool { self.drag.is_some() }
    pub fn load_look(&self) { net::ask(&self.proxy, ID, "settings", "/settings".into(), false, 0); }
    fn ask(&self, what: &str, path: String, post: bool, wait: u64) { net::ask(&self.proxy, ID, what, path, post, wait); }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) {
        if let Some(key) = what.strip_prefix("cover:") { // a queued song's cover, made the size it is drawn
            let n = (36.0 * self.k).round() as u32;
            self.covers.insert(key.to_string(), gfx::decode_cover(&body, n, n).map(Pic::new));
            if self.shown { self.window.request_redraw(); }
            return;
        }
        let j = J::parse(&String::from_utf8_lossy(&body));
        match what {
            "settings" if j != J::Null => {
                let a = j.get("liveAccent").str();
                let was = std::mem::replace(&mut self.accent, hex(if a.is_empty() { j.get("accent").str() } else { a }, 1.0));
                if self.accent != was || self.drag.is_none() { self.window.request_redraw(); } // (a slider held: only its own saved step coming back)
            }
            "appvol" => {
                if !matches!(self.mode, Mode::Mixer) { return; }
                let new: Vec<(String, f32, bool)> = j.arr().iter().map(|a| (a.get("name").str().to_string(), (a.get("vol").num() as f32 / 100.0).clamp(0.0, 1.0), a.get("muted").truthy())).collect();
                // don't fight a slider being moved, unless the programs changed (row numbers go to the hub and must mean the same program)
                if (self.drag.is_some() || self.touched.elapsed() < Duration::from_millis(1200)) && new.iter().map(|a| &a.0).eq(self.apps.iter().map(|a| &a.0)) { return; }
                self.drag = None; self.apps = new;
                if matches!(self.mode, Mode::Mixer) && self.shown { self.fit(); }
            }
            "media" => { // the main volume, for the "^" panel (the slider's one row is apps[0])
                if !j.get("pcVol").is_num() || !matches!(self.mode, Mode::Tray(_)) || self.drag.is_some() || self.touched.elapsed() < Duration::from_millis(1200) { return; }
                self.apps = vec![("Volume".into(), (j.get("pcVol").num() as f32 / 100.0).clamp(0.0, 1.0), j.get("muted").truthy())];
                self.window.request_redraw();
            }
            "notes" => if matches!(self.mode, Mode::Clock) && self.shown { self.clock.refresh(); self.fit(); } // Windows' notifications changed (nnotify.rs)
            "audio" if j != J::Null && !matches!(self.mode, Mode::Menu(Owner::Out, _)) => { // (not while the output menu is open: its row numbers would point at another device)
                self.outs = j.arr().iter().map(|d| (d.get("id").str().to_string(), d.get("name").str().to_string(), d.get("active").truthy())).collect();
                self.window.request_redraw();
            }
            _ => {}
        }
    }

    // ---- opening and closing ----
    pub fn bar_menu(&self) -> bool { self.shown && !self.closing && matches!(self.mode, Mode::Menu(Owner::Bar(_), _)) }
    pub fn show_menu(&mut self, owner: Owner, labels: Vec<String>) {
        self.let_go();
        let items: Vec<(String, bool)> = labels.into_iter().map(|l| match l.strip_prefix("✓ ") { Some(rest) => (rest.trim().to_string(), true), None => (l.trim().to_string(), false) }).collect();
        self.mode = Mode::Menu(owner, items);
        self.scroll = 0.0; crate::anim::set("pop.scroll", 0.0);
        if matches!(&self.mode, Mode::Menu(_, i) if i.iter().any(|l| l.0.starts_with("@win "))) { let p = crate::nshell::pics(); if !p.is_empty() { self.win_pics = p.into_iter().map(Pic::new).collect(); } } else { self.win_pics.clear(); }
        if self.shown && owner == Owner::Home && HOME_UP.load(Relaxed) { self.swapped = Some(Instant::now()); self.hover = None; self.down = None; self.stay = Some((AT[0].load(Relaxed), AT[1].load(Relaxed), AT[2].load(Relaxed), AT[3].load(Relaxed))); self.fit(); } else { self.open(); } // (Home's open menu with a newer list: it stays where it is; a press begun on an old row picks nothing)
        self.covers.retain(|_, c| c.is_some()); // (one it could not get last time is asked for again)
        self.want_covers();
    }
    // The queue was read (a song change, a click): its covers are fetched now, so the menu opens with them in it. Looking a new
    // song up on Deezer takes about half a second. Three at a time (Deezer allows 50 questions in 5 seconds) on threads that then end,
    // and only songs not here yet: one lookup for each song that moves up. Covers of songs no longer queued are dropped (at most 30 small pictures kept).
    pub fn preload(&mut self, k: f32, songs: Vec<(String, String)>) {
        if self.shown { return; } // (an open queue asks for its own, want_covers; the next song change catches up)
        self.k = k; // (the size they are made for: the menu opens at the mouse, on Home's monitor)
        self.covers.retain(|key, c| c.is_some() && songs.iter().any(|(t, a)| *key == format!("{t}{a}")));
        let want: Vec<_> = songs.into_iter().filter(|(t, a)| !self.covers.contains_key(&format!("{t}{a}"))).collect();
        let (n, left) = (PRELOAD.fetch_add(1, Relaxed) + 1, want.len().min(3));
        let want = std::sync::Arc::new(std::sync::Mutex::new(want.into_iter()));
        for _ in 0..left {
            let (want, proxy) = (want.clone(), self.proxy.clone());
            std::thread::spawn(move || while PRELOAD.load(Relaxed) == n {
                let next = want.lock().ok().and_then(|mut w| w.next()); // (on a line of its own: the lock is let go before the fetch)
                let Some((t, a)) = next else { return };
                if let Some(b) = net::fetch(&cover_path(&t, &a), false) { let _ = proxy.send_event(Msg::Net(ID, format!("cover:{t}{a}"), b)); }
            });
        }
    }
    // the covers of the song lines in view and just below, asked for once each (the hub remembers them)
    fn want_covers(&mut self) {
        if self.covers.len() > 200 { self.covers.clear(); } // (before asking: clearing after it threw away the covers of the rows in view)
        let Mode::Menu(_, items) = &self.mode else { return };
        let (mut y, mut ask) = (PAD - self.scroll, vec![]);
        for (label, _) in items {
            if let Some((t, a)) = song_of(label) { if y + SONG > 0.0 && y < self.size.1 + 2.0 * SONG && !self.covers.contains_key(&format!("{t}{a}")) { ask.push((t.to_string(), a.to_string())); } }
            y += row_h(label);
        }
        for (t, a) in ask { self.covers.insert(format!("{t}{a}"), None); self.ask(&format!("cover:{t}{a}"), cover_path(&t, &a), false, 0); }
    }
    fn max_scroll(&self) -> f32 { match &self.mode { Mode::Menu(_, items) => (2.0 * PAD + items.iter().map(|i| row_h(&i.0)).sum::<f32>() - self.size.1).max(0.0),
        Mode::Mixer => ((MIX_HEAD + MIX_ROW * self.apps.len().max(1) as f32 + 8.0 - self.size.1).max(0.0) / MIX_ROW).ceil() * MIX_ROW, _ => 0.0 } } // (the mixer: whole programs, so the wheel over a name never ends up over a slider)
    pub fn show_mixer(&mut self) {
        if matches!(self.mode, Mode::Tray(_)) { self.apps.clear(); } // (the panel's one volume row is not a program)
        self.mode = Mode::Mixer; self.scroll = 0.0;
        self.next_read = Instant::now() + Duration::from_secs(2);
        self.ask("appvol", "/appvol".into(), false, 0);
        self.open();
    }
    // the taskbar's "^": the main volume and sound output, then the background programs' icons, as last heard, while they
    // are asked again (tray.rs)
    pub fn show_tray(&mut self) {
        if self.panel() && self.just_shut() { return; }
        crate::tray::ask();
        self.mode = Mode::Tray(pics(crate::tray::list())); self.tray_keys = crate::tray::keys();
        self.next_read = Instant::now() + Duration::from_secs(2);
        if self.apps.first().map_or(true, |a| a.0 != "Volume") { self.apps.clear(); } // (never read yet, or the mixer's programs: no slider until the real volume is in)
        self.ask("media", "/media".into(), false, 0);
        self.ask("audio", "/audio".into(), false, 0);
        self.ask("audio", "/audio?fresh".into(), false, 0); // (the remembered list first, then what is true right now)
        self.open();
    }
    // the taskbar's clock: the calendar and Windows' notifications (asked for at the first click: nnotify.rs)
    pub fn show_clock(&mut self) {
        if matches!(self.mode, Mode::Clock) && self.just_shut() { return; }
        crate::nnotify::request();
        self.clock.open();
        self.mode = Mode::Clock;
        self.open();
    }
    // this same click closed the card on its way down (mouse_hook): a second click on the clock or the "^" leaves it closed (another monitor's taskbar: it opens there)
    fn just_shut(&self) -> bool {
        let mut at = crate::Point { x: 0, y: 0 }; unsafe { crate::GetCursorPos(&mut at) };
        !self.shown && self.shut.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) && unsafe { crate::MonitorFromPoint(at, 2) == crate::MonitorFromPoint(crate::Point { x: self.anchor.0, y: self.anchor.1 }, 2) }
    }
    // the panel's Mixer button: the same card becomes the mixer, where it is
    fn to_mixer(&mut self) {
        self.mode = Mode::Mixer; self.apps.clear(); self.scroll = 0.0; // (the panel's "Volume" row is not program #0)
        self.hover = None; self.down = None;
        self.next_read = Instant::now() + Duration::from_secs(2);
        self.ask("appvol", "/appvol".into(), false, 0);
        self.fit();
    }
    // the panel's sound output: the plugged-in outputs as a menu, the one in use ticked (a pick is sent from here)
    fn out_menu(&mut self) {
        if self.outs.is_empty() { return; }
        let items = self.outs.iter().map(|o| (o.1.split(" - ").next().unwrap_or("").to_string(), o.2)).collect();
        self.mode = Mode::Menu(Owner::Out, items);
        self.hover = None; self.down = None; self.scroll = 0.0;
        self.fit();
    }
    fn open(&mut self) {
        self.shut = None;
        self.opened = self.opened.wrapping_add(1); // (part of the row highlight's key, so a new menu does not start lit like the last one)
        let mut at = crate::Point { x: 0, y: 0 };
        unsafe { crate::GetCursorPos(&mut at) };
        self.anchor = (at.x, at.y);
        self.hover = None; self.down = None; self.drag = None; self.mouse = None;
        unsafe { crate::GetAsyncKeyState(0x1B); } // (forget an Esc pressed before now: see tick)
        // (anim.rs: it fades in, the last few pixels of the way from the mouse; see paint)
        self.closing = false;
        if crate::anim::on() { crate::anim::set("pop.vis", 0.0); crate::anim::window_alpha(self.hwnd, 0.0); }
        self.fit();
        static HOOK: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
        HOOK_ON.store(true, Relaxed); HOOK.get_or_init(hook_thread).unpark();
        self.shown = true; HOME_UP.store(matches!(self.mode, Mode::Menu(Owner::Home, _)), Relaxed);
        self.fg = unsafe { crate::GetForegroundWindow() };
    }
    // shut, or its list swapped, with the slider still held: what it shows is kept
    fn let_go(&mut self) {
        if let (Some(i), Mode::Menu(_, items)) = (self.drag, &self.mode) { if let Some(p) = items.get(i).and_then(|l| bright_of(&l.0)) { let vivid = items[i].0.starts_with("@vivid"); self.tell_light(vivid, p, true); } }
        self.drag = None;
    }
    pub fn hide(&mut self) {
        if !self.shown { return; }
        self.let_go();
        self.shown = false; HOME_UP.store(false, Relaxed); HOOK_ON.store(false, Relaxed);
        // (gone for every click at once; what is seen fades out first: paint hides it at the end)
        self.closing = crate::anim::on();
        if self.closing { self.window.request_redraw(); }
        if !self.closing { unsafe { crate::ShowWindow(self.hwnd, crate::SW_HIDE) }; }
    }
    // the card's size for what it shows now, placed at the mouse: right and below it, or left / above where the screen ends
    fn fit(&mut self) {
        if gfx::fonts_stale("pop", 0) { self.fonts = None; }   // (Edit look's "one font for everything")
        if self.fonts.is_none() {
            self.fonts = match (gfx::font("Segoe UI Variable Text", 400, 14.0), gfx::font("Segoe UI Variable Text", 600, 13.0), gfx::font("Segoe UI Variable Text", 400, 13.0)) {
                (Some(a), Some(b), Some(c)) => Some((a, b, c)), _ => None };
        }
        let pt = crate::Point { x: self.anchor.0, y: self.anchor.1 };
        let (mon, k) = unsafe {
            let m = crate::MonitorFromPoint(crate::Point { x: pt.x, y: pt.y }, 2); // the monitor under the mouse
            let mut info = crate::MonitorInfo { size: std::mem::size_of::<crate::MonitorInfo>() as u32, monitor: crate::Rect::default(), work: crate::Rect::default(), flags: 0 };
            crate::GetMonitorInfoW(m, &mut info);
            let (mut dx, mut dy) = (96u32, 96u32);
            crate::GetDpiForMonitor(m, 0, &mut dx, &mut dy);
            (info.monitor, dx.max(96) as f32 / 96.0)
        };
        self.clock.room = (mon.b - mon.t) as f32 / k; // (its notifications stop where the screen does)
        let (w, h) = match &self.mode {
            Mode::Menu(_, items) => {
                let checks = items.iter().any(|i| i.1);
                let text = self.fonts.as_ref().map(|f| items.iter().map(|i| win_of(&i.0).map_or_else(|| icon_for(&i.0).1.split('\t').map(|t| gfx::width(&f.0, t, 0.0)).fold(0.0, f32::max), |l| gfx::width(&f.0, l.text, 0.0) + if l.key.is_empty() { 0.0 } else { 28.0 + gfx::width(&f.2, l.key, 0.0) } + if l.sub { 26.0 } else { 0.0 }) + if song_of(&i.0).is_some() { 16.0 } else { 0.0 }).fold(0.0, f32::max)).unwrap_or(160.0);
                let w = (text + 2.0 * PAD + 14.0 + 18.0 + 12.0 + 16.0 + if checks { 26.0 } else { 0.0 }).clamp(220.0, 440.0);
                (w, 2.0 * PAD + items.iter().map(|i| row_h(&i.0)).sum::<f32>())
            }
            Mode::Mixer => (MIX_W, MIX_HEAD + MIX_ROW * self.apps.len().max(1) as f32 + 8.0),
            Mode::Tray(items) => tray_size(items.len()),
            Mode::Clock => self.fonts.as_ref().map_or((320.0, 400.0), |f| self.clock.size(&f.2)),
        };
        let h = if matches!(self.mode, Mode::Menu(..)) { h.min(((mon.b - mon.t) as f32 / k * if matches!(&self.mode, Mode::Menu(_, i) if i.iter().any(|l| l.0.starts_with("@win "))) { 0.98 } else { 0.7 }).max(200.0)) } else if matches!(self.mode, Mode::Mixer) { h.min((mon.b - mon.t) as f32 / k) } else { h }; // (a long queue, a mixer full of programs: the card stops there and the wheel scrolls it)
        self.k = k; self.size = (w, h);
        self.scroll = self.scroll.min(self.max_scroll()); // (fewer programs than a moment ago)
        let (pw, ph) = ((w * k).ceil() as i32, (h * k).ceil() as i32);
        let mut x = if pt.x + pw > mon.r { pt.x - pw } else { pt.x };
        let mut y = if pt.y + ph > mon.b { pt.y - ph } else { pt.y };
        if let Some((l, t, r, b)) = self.stay.take() { // (a newer list in the open menu: the card stays put, moved only so far that the mouse is still on it)
            (x, y) = (l, t); let mut c = crate::Point { x: 0, y: 0 }; unsafe { crate::GetCursorPos(&mut c) };
            if (l..r).contains(&c.x) && (t..b).contains(&c.y) { x = x.max(c.x - pw + 1); y = y.max(c.y - ph + 1); }
        }
        x = x.clamp(mon.l, (mon.r - pw).max(mon.l)); y = y.clamp(mon.t, (mon.b - ph).max(mon.t));
        for (a, v) in AT.iter().zip([x, y, x + pw, y + ph]) { a.store(v, Relaxed); }
        self.place = (x, y, y < pt.y); self.moved = 0;
        unsafe {
            if !self.styled { self.styled = true; crate::place(self.hwnd, crate::Rect { l: x, t: y, r: x + pw, b: y + ph }, crate::Kind::Preview); } // on top, never takes focus
            crate::SetWindowPos(self.hwnd, crate::HWND_TOPMOST, x, y, pw, ph, 0x0010 | 0x0040); // don't take focus | show
        }
        self.window.request_redraw();
    }
    // Twice a second from main.rs: while the mixer is up, read the programs again now and then (one may have started). True: it just shut itself, nothing picked
    pub fn tick(&mut self) -> bool {
        if self.closing || self.shown && crate::anim::active(crate::anim::POP) { self.window.request_redraw(); } // (fading in or out: a frame per screen refresh; closing until paint has hidden it: on a slow PC the fade was over before its last frame, and the menu stayed, faint)
        if self.shown && unsafe { crate::GetAsyncKeyState(0x1B) } != 0 { self.hide(); return true; } // Esc closes it (it never has the keyboard, so the key is looked at here)
        if self.shown && unsafe { crate::GetForegroundWindow() } != self.fg { self.hide(); return true; } // focus moved by keyboard (Alt+Tab, Win key)
        if crate::tray::tick() && self.shown && matches!(self.mode, Mode::Tray(_)) { self.mode = Mode::Tray(pics(crate::tray::list())); self.tray_keys = crate::tray::keys(); self.fit(); }
        if self.shown && matches!(self.mode, Mode::Mixer | Mode::Tray(_)) && Instant::now() >= self.next_read {
            self.next_read = Instant::now() + Duration::from_secs(2);
            if matches!(self.mode, Mode::Tray(_)) { self.ask("media", "/media".into(), false, 0); } else { self.ask("appvol", "/appvol".into(), false, 0); }
        }
        false
    }

    // ---- the mouse ----
    fn rows(&self) -> Vec<(gfx::Rect, usize)> { // menu lines (not the dividers) and where they are
        if let Mode::Tray(items) = &self.mode { return (0..items.len()).map(|i| (cell(i), i)).collect(); }
        let Mode::Menu(_, items) = &self.mode else { return vec![] };
        let mut y = PAD - self.scroll; let mut v = vec![];
        for (i, it) in items.iter().enumerate() {
            let h = row_h(&it.0);
            if it.0 != "-" && !win_of(&it.0).is_some_and(|l| l.grey) { v.push((rect(PAD, y, self.size.0 - 2.0 * PAD, h), i)); }
            y += h;
        }
        v
    }
    fn panel(&self) -> bool { matches!(self.mode, Mode::Tray(_)) }
    // slider: left, right, middle line (the panel's one row: mute button at the left, the number at the right)
    fn track(&self, i: usize) -> (f32, f32, f32) {
        if self.panel() { return (12.0 + 36.0 + 12.0, self.size.0 - 16.0 - 40.0, P_VOL + 18.0); }
        if let Mode::Menu(..) = self.mode { let r = self.rows().into_iter().find(|r| r.1 == i).map_or(rect(0.0, 0.0, 1.0, 1.0), |r| r.0); return (r.left + 44.0, r.right - 20.0, r.top + 41.0); } // (a slider's line)
        let y = MIX_HEAD + MIX_ROW * i as f32 - self.scroll; (16.0, self.size.0 - 16.0 - 46.0, y + 38.0)
    }
    fn mute_r(&self, i: usize) -> gfx::Rect { if self.panel() { return rect(12.0, P_VOL, 36.0, 36.0); } let y = MIX_HEAD + MIX_ROW * i as f32 - self.scroll; rect(self.size.0 - 12.0 - 36.0, y + 10.0, 36.0, 36.0) }
    fn out_r(&self) -> gfx::Rect { rect(8.0, 10.0, self.size.0 - 16.0 - 70.0 - 6.0, 34.0) }
    fn mix_r(&self) -> gfx::Rect { rect(self.size.0 - 12.0 - 66.0, 14.0, 66.0, 26.0) }
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let inside = |r: gfx::Rect| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        match &self.mode {
            Mode::Menu(_, items) => self.rows().into_iter().find(|(r, _)| inside(*r)).and_then(|(r, i)| if bright_of(&items[i].0).is_none() { Some(Hit::Row(i)) } else if y > r.top + 26.0 { Some(Hit::Slider(i)) } else { None }), // (a press on its name moves nothing)
            Mode::Clock => self.fonts.as_ref().and_then(|f| self.clock.hit(x, y, &f.2)).map(Hit::Clock),
            Mode::Mixer if y < MIX_HEAD => None, // (rows scrolled up behind the heading)
            Mode::Mixer | Mode::Tray(_) => (0..self.apps.len()).find_map(|i| {
                let (l, r, cy) = self.track(i);
                if inside(self.mute_r(i)) { Some(Hit::Mute(i)) } else if inside(rect(l - 8.0, cy - 14.0, r - l + 16.0, 28.0)) { Some(Hit::Slider(i)) } else { None }
            }).or_else(|| if !self.panel() { None } else if inside(self.out_r()) { Some(Hit::Out) } else if inside(self.mix_r()) { Some(Hit::Mix) }
                else { self.rows().into_iter().find(|(r, _)| inside(*r)).map(|(_, i)| Hit::Row(i)) }),
        }
    }
    fn set_vol(&mut self, i: usize, x: f32, last: bool) {
        let (l, r, _) = self.track(i);
        let v = ((x - l) / (r - l)).clamp(0.0, 1.0);
        if let Mode::Menu(_, items) = &mut self.mode { let p = percent(v); let Some(l) = items.get_mut(i) else { return }; let vivid = l.0.starts_with("@vivid"); if bright_of(&l.0) == Some(p) && !last && !self.unsaved { return; } /* (the mouse moved, the percent did not) */ l.0 = format!("{} {p}", if vivid { "@vivid" } else { "@bright" }); self.window.request_redraw(); return self.tell_light(vivid, p, last); }
        let Some(app) = self.apps.get_mut(i) else { return };
        app.1 = v; self.touched = Instant::now(); self.window.request_redraw();
        if last || self.sent.elapsed() >= Duration::from_millis(50) { // at most 20 a second while dragging, and the last one always
            self.sent = Instant::now();
            let pct = (v * 100.0).round() as i32;
            self.ask("sent", if self.panel() { format!("/media/pcvol/{pct}") } else { format!("/appvol/{i}/{pct}") }, true, 0);
        }
    }
    // Home's brightness, or the letters' vibrancy, to the main screen: it shows every step, and saves at most 20 a second and the last one always
    fn tell_light(&mut self, vivid: bool, pct: f32, last: bool) {
        let how = if last { ":done" } else if self.sent.elapsed() >= Duration::from_millis(50) { self.sent = Instant::now(); ":save" } else { "" }; self.unsaved = how.is_empty();
        let _ = self.proxy.send_event(Msg::Net(crate::nhome::ID, format!("{}:{pct}{how}", if vivid { "vivid" } else { "light" }), vec![]));
    }
    pub fn on_window_event(&mut self, e: &WindowEvent) {
        match e {
            WindowEvent::CursorLeft { .. } => { self.mouse = None; if self.drag.is_none() && self.hover.take().is_some() { self.window.request_redraw(); } }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = ((position.x / self.k as f64) as f32, (position.y / self.k as f64) as f32);
                self.mouse = Some((x, y));
                if let Some(i) = self.drag { self.set_vol(i, x, false); return; }
                let h = self.hit(x, y);
                if h != self.hover { self.hover = h; self.window.request_redraw(); }
            }
            WindowEvent::MouseWheel { delta, .. } => { // the wheel over a program's row turns it up or down 5%
                let up = match delta { MouseScrollDelta::LineDelta(_, d) => *d, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                if up == 0.0 { return; } // (a sideways swipe is not "down")
                if let (Mode::Menu(_, items), Some(Hit::Slider(i))) = (&self.mode, self.hover) { // (over a slider: 5% a notch; a touchpad sends many small parts of one)
                    let n = crate::nhome::wheel_rows(&mut self.wheel_left, crate::nhome::notches(delta)); if n == 0.0 { return; }
                    let (l, r, _) = self.track(i); let p = items.get(i).and_then(|l| bright_of(&l.0)).unwrap_or(100.0) + 5.0 * n;
                    self.set_vol(i, l + (r - l) * knob(p), true); return;
                }
                if matches!(self.mode, Mode::Menu(..)) { // a menu taller than its card (a long queue): a row and a half a notch
                    let to = (self.scroll - up.signum() * 72.0).clamp(0.0, self.max_scroll());
                    if to != self.scroll { crate::anim::nudge("pop.scroll", self.scroll - to); self.scroll = to; self.hover = self.mouse.and_then(|(x, y)| self.hit(x, y)); self.want_covers(); self.window.request_redraw(); }
                    return;
                }
                let Some((x, y)) = self.mouse else { return };
                if let Some(Hit::Slider(i) | Hit::Mute(i)) = self.hit(x, y) {
                    let n = crate::nhome::wheel_rows(&mut self.wheel_left, crate::nhome::notches(delta)); if n == 0.0 { return; }
                    let (l, r, _) = self.track(i);
                    let v = self.apps.get(i).map_or(0.0, |a| a.1) + 0.05 * n;
                    self.set_vol(i, l + (r - l) * v.clamp(0.0, 1.0), true);
                } else if matches!(self.mode, Mode::Mixer) { // (over a name or the heading: more programs than fit, one a notch)
                    let to = (self.scroll - up.signum() * MIX_ROW).clamp(0.0, self.max_scroll());
                    if to != self.scroll { self.scroll = to; self.hover = self.hit(x, y); self.window.request_redraw(); }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let (x, y) = self.mouse.unwrap_or((-1.0, -1.0));
                match (state, button) {
                    (ElementState::Pressed, _) if self.swapped.is_some_and(|t| t.elapsed() < Duration::from_millis(400)) => self.down = None, // (the second half of a double-click must not land on the list that just came in)
                    (ElementState::Pressed, MouseButton::Right) => self.down = self.hit(x, y), // a row picks only where its press began (tray rows take right-clicks too)
                    (ElementState::Pressed, MouseButton::Left) => {
                        self.down = self.hit(x, y);
                        if let Some(Hit::Slider(i)) = self.down { self.drag = Some(i); self.set_vol(i, x, false); }
                    }
                    (ElementState::Released, MouseButton::Left | MouseButton::Right) => {
                        if let Some(i) = self.drag.take() { self.set_vol(i, x, true); self.down = None; return; }
                        let h = self.hit(x, y);
                        match (h, &self.mode) {
                            (Some(Hit::Row(i)), Mode::Menu(Owner::Out, _)) if self.down == h => {
                                if let Some(o) = self.outs.get(i) { self.ask("audio", format!("/audio/{}", net::enc(&o.0)), true, 0); }
                                // back to the "^" panel with the new device named (not closed); its volume is read again shortly
                                for (n, o) in self.outs.iter_mut().enumerate() { o.2 = n == i; }
                                self.mode = Mode::Tray(pics(crate::tray::list())); self.tray_keys = crate::tray::keys();
                                self.hover = None; self.down = None; self.ask("media", "/media".into(), false, 400); self.fit();
                            }
                            (Some(Hit::Row(i)), Mode::Menu(owner, items)) if self.down == h => {
                                let stays = items.get(i).and_then(|l| win_of(&l.0)).is_some_and(|l| l.sub || l.back); // (it becomes another list, where it is)
                                let _ = self.proxy.send_event(Msg::PopPick(*owner, i)); if !stays { self.hide(); }
                            }
                            (Some(Hit::Row(i)), Mode::Tray(_)) if self.down == h => { self.hide(); if let Some(k) = self.tray_keys.get(i).copied() { crate::tray::click(k, *button == MouseButton::Right); } }
                            (Some(Hit::Mute(i)), Mode::Mixer | Mode::Tray(_)) if self.down == h => {
                                if let Some(a) = self.apps.get_mut(i) { a.2 = !a.2; }
                                self.touched = Instant::now() - Duration::from_millis(900); // the real state shortly after
                                if self.panel() { self.ask("sent", "/media/mute".into(), true, 0); self.ask("media", "/media".into(), false, 400); }
                                else { self.ask("sent", format!("/appmute/{i}"), true, 0); self.ask("appvol", "/appvol".into(), false, 400); }
                                self.window.request_redraw();
                            }
                            (Some(Hit::Clock(c)), Mode::Clock) if self.down == h => { if self.clock.click(c) { self.hide(); } else { self.hover = self.hit(x, y); self.fit(); } }
                            (Some(Hit::Out), Mode::Tray(_)) if self.down == h => self.out_menu(),
                            (Some(Hit::Mix), Mode::Tray(_)) if self.down == h => self.to_mixer(),
                            _ => {}
                        }
                        self.down = None;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    // the snapshot check (--snapshot-pop FILE [mixer|tray|tray-empty]): a sample menu, the mixer or the "^" panel drawn into a picture, never shown
    pub fn snapshot(&mut self, file: &str, kind: &str) -> bool {
        let mixer = kind == "mixer";
        // clock: sample notifications; clock-off: the line for when Windows gives none; clock-live: what this PC really answers (read only, never asked for)
        if kind == "clock-live" { crate::nnotify::poll(); println!("{}", crate::nnotify::status()); self.clock.open(); } else if kind.starts_with("clock") { self.clock.sample(kind == "clock-off"); }
        self.mode = if kind.starts_with("clock") { Mode::Clock } else if mixer { Mode::Mixer } else if kind.starts_with("tray") { { self.tray_keys.clear(); Mode::Tray(if kind == "tray" { pics(crate::tray::sample()) } else { vec![] }) } } else { Mode::Menu(Owner::Bar(0), ["Show duskscape.", "-", "Task Manager", "Taskbar settings", "-", "✓ Headphones", "Minimise all windows", "-", "duskscape. settings"].iter().map(|s| s.to_string()).map(|l| match l.strip_prefix("✓ ") { Some(r) => (r.to_string(), true), None => (l, false) }).collect()) };
        if self.panel() { self.apps = vec![("Volume".into(), 0.64, false)]; self.outs = vec![("x".into(), "Headphones - SteelSeries Arctis Nova 5".into(), true)]; self.hover = Some(Hit::Row(1)); }
        else if mixer { self.apps = vec![("Spotify".into(), 0.64, false), ("Microsoft Edge".into(), 0.3, false), ("Discord".into(), 1.0, true)]; self.hover = Some(Hit::Slider(0)); } else { self.hover = Some(Hit::Row(2)); }
        if kind == "desk" { self.mode = Mode::Menu(Owner::Home, crate::nhome::desk(Some(60.0), Some(140.0)).into_iter().map(|l| (l.0, false)).collect()); }
        if let Some(path) = kind.strip_prefix("win") { // Windows' own desktop menu, as this PC has it ("win:0" what is inside its first line)
            if !crate::nshell::peek() { return false; }
            self.win_pics = crate::nshell::pics().into_iter().map(Pic::new).collect();
            self.mode = Mode::Menu(Owner::Home, crate::nshell::lines(path.trim_start_matches(':')).into_iter().map(|l| match l.0.strip_prefix("✓ ") { Some(r) => (r.to_string(), true), None => (l.0, false) }).collect());
        }
        let queue = kind == "queue";
        if queue { // the real queue from the hub; the first eight covers fetched here, the rest left as they look while they load
            let q = net::fetch("/queue?peek", false).map_or(J::Null, |b| J::parse(&String::from_utf8_lossy(&b)));
            let songs: Vec<(String, String)> = q.get("songs").arr().iter().take(30).map(|s| (s.get("title").str().to_string(), s.get("artist").str().to_string())).collect();
            for (t, a) in songs.iter().take(8) { if let Some(b) = net::fetch(&cover_path(t, a), false) { self.covers.insert(format!("{t}{a}"), gfx::decode_cover(&b, 54, 54).map(Pic::new)); } }
            self.mode = Mode::Menu(Owner::Home, songs.iter().map(|(t, a)| (format!("@song {t}\t{a}"), false)).collect());
            self.scroll = 30.0;
        }
        self.k = 1.5; self.anchor = (-100000, -100000);
        if gfx::fonts_stale("pop", 0) { self.fonts = None; }
        if self.fonts.is_none() { self.fonts = match (gfx::font("Segoe UI Variable Text", 400, 14.0), gfx::font("Segoe UI Variable Text", 600, 13.0), gfx::font("Segoe UI Variable Text", 400, 13.0)) { (Some(a), Some(b), Some(c)) => Some((a, b, c)), _ => None }; }
        self.size = match &self.mode {
            Mode::Menu(_, items) => (if queue { 340.0 } else { 240.0 }, (2.0 * PAD + items.iter().map(|i| row_h(&i.0)).sum::<f32>()).min(if queue { 500.0 } else { 9000.0 })),
            Mode::Mixer => (MIX_W, MIX_HEAD + MIX_ROW * self.apps.len() as f32 + 8.0),
            Mode::Tray(items) => tray_size(items.len()),
            Mode::Clock => self.fonts.as_ref().map_or((320.0, 400.0), |f| self.clock.size(&f.2)),
        };
        let Some((bmp, rt)) = gfx::offscreen((self.size.0 * 1.5) as u32, (self.size.1 * 1.5) as u32, 1.5) else { return false };
        self.draw_all(&rt) && gfx::save_png(&bmp, file)
    }

    // ---- drawing ----
    // no menu open: its frame's memory goes back (once a minute, main.rs)
    pub fn rest(&self) { if let Some((s, ..)) = self.rt.as_ref().filter(|_| !self.shown && !self.closing) { s.rest(); } }
    pub fn paint(&mut self) {
        // how solid the whole card is: in over 0.18s (rising, or dropping, its last 8px into place), out a little faster
        crate::anim::begin(crate::anim::POP, 0, false);
        let a = crate::anim::to("pop.vis", if self.shown { 1.0 } else { 0.0 }, if self.shown { 0.18 } else { 0.12 });
        if !self.shown && (!self.closing || a <= 0.0) { if std::mem::take(&mut self.closing) { unsafe { crate::ShowWindow(self.hwnd, crate::SW_HIDE); } } return; }
        crate::anim::window_alpha(self.hwnd, a);
        if !self.shown { return; }
        let off = if crate::anim::mode() == crate::anim::Mode::Full { ((1.0 - a) * 8.0 * self.k).round() as i32 * if self.place.2 { 1 } else { -1 } } else { 0 };
        if off != self.moved { self.moved = off; unsafe { crate::SetWindowPos(self.hwnd, 0, self.place.0, self.place.1 + off, 0, 0, 0x0001 | 0x0004 | 0x0010); } } // keep its size and order, don't take focus
        let k = self.k;
        let px = (((self.size.0 * k).ceil() as u32).max(1), ((self.size.1 * k).ceil() as u32).max(1));
        if self.rt.as_ref().map_or(true, |r| r.1 != k) { self.gen.set(self.gen.get() + 1); self.rt = gfx::surface(self.hwnd, px.0, px.1, k).map(|t| (t, k, px)); }
        let Some((hrt, _, was)) = self.rt.clone() else { return };
        if was != px { hrt.resize(px.0, px.1); if let Some(r) = self.rt.as_mut() { r.2 = px; } }
        hrt.wake();
        let rt = hrt.rt();
        if !self.draw_all(&rt) { self.gen.set(self.gen.get() + 1); self.rt = None; self.window.request_redraw(); }
    }
    fn draw_all(&self, rt: &ID2D1RenderTarget) -> bool {
        let Some(f) = &self.fonts else { return true };
        let (w, h) = self.size;
        let acc = self.accent;
        unsafe { rt.BeginDraw(); }
        gfx::fill(rt, rect(0.0, 0.0, w, h), 0.0, hex("#17171b", 1.0));
        gfx::fill(rt, rect(0.0, 0.0, w, 1.0), 0.0, hex("#ffffff0f", 1.0)); // a faint light along the top edge
        match &self.mode {
            Mode::Menu(_, items) => {
                let checks = items.iter().any(|i| i.1);
                let at = self.scroll + crate::anim::glide("pop.scroll"); // (where it is drawn: the wheel glides)
                let mut y = PAD - at;
                for (i, (label, on)) in items.iter().enumerate() {
                    if y > h || y + row_h(label) < 0.0 { y += row_h(label); continue; } // (scrolled out of the card)
                    if let Some((t, a)) = song_of(label) { // a queued song: its cover (a quiet square until it is in), the title, the artist under it
                        let r = rect(PAD, y, w - 2.0 * PAD, SONG);
                        let lit = self.hover == Some(Hit::Row(i));
                        { let ho = crate::anim::to(("pop.row", self.opened, i), if lit { 1.0 } else { 0.0 }, 0.12); if ho > 0.0 { gfx::fill(rt, r, 9.0, D2D1_COLOR_F { a: 0.22 * ho, ..acc }); } } // (the highlight eases in and out under the mouse)
                        let c = gfx::snap(rect(r.left + 8.0, y + 6.0, 36.0, 36.0), self.k);
                        match self.covers.get(&format!("{t}{a}")).and_then(|p| p.as_ref()).and_then(|p| p.bitmap(rt, self.k, self.gen.get())) {
                            Some(b) => gfx::draw_rounded(rt, &b, c, 6.0),
                            None => { gfx::fill(rt, c, 6.0, hex("#ffffff0f", 1.0)); gfx::svg_stroke(rt, icon_for("@note").0, c.left + 10.0, c.top + 10.0, 16.0, 1.6, hex("#ffffff40", 1.0)); }
                        }
                        let (tx, tw) = (r.left + 8.0 + 36.0 + 12.0, r.right - 14.0 - (r.left + 8.0 + 36.0 + 12.0));
                        if let Some(l) = gfx::line(&f.0, t, tw, 18.0, 0.0) { gfx::text(rt, &l, tx, y + if a.is_empty() { 15.0 } else { 6.0 }, hex(if lit { "#ffffff" } else { TEXT }, 1.0)); }
                        if let Some(l) = gfx::line(&f.2, a, tw, 17.0, 0.0) { gfx::text(rt, &l, tx, y + 25.0, hex(DIM, 1.0)); }
                        y += SONG; continue;
                    }
                    if let Some(p) = bright_of(label) {
                        let (l, r, cy) = self.track(i); let lit = self.drag == Some(i) || self.drag.is_none() && self.hover == Some(Hit::Slider(i)); let vivid = label.starts_with("@vivid");
                        gfx::svg_stroke(rt, icon_for(if vivid { "@drop" } else { "@sun" }).0, PAD + 14.0, y + 10.0, 18.0, 1.8, if lit { acc } else { hex(DIM, 1.0) });
                        if let Some(t) = gfx::line(&f.0, if vivid { "Colour vibrancy" } else { "Brightness" }, r - l, 18.0, 0.0) { gfx::text(rt, &t, l, y + 10.0, hex(TEXT, 1.0)); }
                        if let Some(t) = gfx::line(&f.2, &format!("{p}%"), 60.0, 18.0, 0.0) { gfx::text(rt, &t, r - t.width, y + 10.0, hex(DIM, 1.0)); }
                        crate::ncontrols::slider(rt, l, r, cy, knob(p), acc, lit);
                        y += BRIGHT; continue;
                    }
                    if label == "-" { gfx::fill(rt, gfx::snap(rect(PAD + 8.0, y + 4.0, w - 2.0 * PAD - 16.0, 1.0), self.k), 0.0, hex("#ffffff17", 1.0)); y += SEP; continue; }
                    let r = rect(PAD, y, w - 2.0 * PAD, ROW);
                    let lit = self.hover == Some(Hit::Row(i));
                    { let ho = crate::anim::to(("pop.row", self.opened, i), if lit { 1.0 } else { 0.0 }, 0.12); if ho > 0.0 { gfx::fill(rt, r, 9.0, D2D1_COLOR_F { a: 0.22 * ho, ..acc }); } } // (the highlight eases in and out under the mouse)
                    let win = win_of(label);
                    let named = win.as_ref().map(|l| format!("@{}", l.icon));
                    let (icon, text) = match (&win, &named) { (Some(l), Some(n)) => (icon_for(n).0, l.text), _ => icon_for(label) };
                    let ic = if lit || *on { acc } else { hex(DIM, 1.0) };
                    if let Some(b) = win.as_ref().and_then(|l| l.icon.parse::<usize>().ok()).and_then(|n| self.win_pics.get(n)).and_then(|p| p.bitmap(rt, 1.0, self.gen.get())) { gfx::draw_smooth(rt, &b, gfx::snap(rect(r.left + 14.0, y + (ROW - 18.0) / 2.0, 18.0, 18.0), self.k), if win.as_ref().is_some_and(|l| l.grey) { 0.4 } else { 1.0 }); }
                    if !icon.is_empty() { gfx::svg_stroke(rt, icon, r.left + 14.0, y + (ROW - 18.0) / 2.0, 18.0, 1.8, ic); }
                    let tx = r.left + 14.0 + 18.0 + 12.0;
                    let mut right = r.right - 12.0 - if checks { 26.0 } else { 0.0 };
                    if let Some(l) = &win { // its arrow, or its shortcut, at the right
                        if l.sub { right -= 14.0; gfx::svg_stroke(rt, "M9 5l7 7-7 7", right, y + (ROW - 14.0) / 2.0, 14.0, 2.0, ic); right -= 8.0; }
                        if let Some(t) = Some(l.key).filter(|k| !k.is_empty()).and_then(|k| gfx::line(&f.2, k, 160.0, 18.0, 0.0)) { right -= t.width; gfx::text(rt, &t, right, y + (ROW - 18.0) / 2.0, hex(DIM, 1.0)); right -= 12.0; }
                    }
                    if let Some(l) = gfx::line(&f.0, text, right - tx, 18.0, 0.0) { gfx::text(rt, &l, tx, y + (ROW - 18.0) / 2.0, hex(if win.as_ref().is_some_and(|l| l.grey) { "#6a6a73" } else if lit { "#ffffff" } else { TEXT }, 1.0)); }
                    if *on { gfx::svg_stroke(rt, CHECK, r.right - 12.0 - 18.0, y + (ROW - 18.0) / 2.0, 18.0, 2.2, acc); }
                    y += ROW;
                }
                let m = self.max_scroll(); // more than fits: a thin bar at the right says where you are
                if m > 0.0 { let th = (h - 8.0) * h / (h + m); gfx::fill(rt, rect(w - 5.0, 4.0 + (h - 8.0 - th) * (at / m).clamp(0.0, 1.0), 3.0, th), 1.5, hex("#ffffff33", 1.0)); }
            }
            Mode::Tray(items) => {
                // the sound output in use (click: the others) and the Mixer button
                let o = self.out_r();
                let lit = self.hover == Some(Hit::Out);
                if lit { gfx::fill(rt, o, 9.0, hex("#ffffff12", 1.0)); }
                gfx::svg_stroke(rt, icon_for("@speaker").0, o.left + 8.0, o.top + 8.0, 18.0, 1.8, if lit { acc } else { hex(DIM, 1.0) });
                let out = self.outs.iter().find(|o| o.2).map_or("Sound output", |o| o.1.split(" - ").next().unwrap_or(""));
                let tx = o.left + 8.0 + 18.0 + 10.0;
                if let Some(l) = gfx::line(&f.1, out, o.right - 24.0 - tx, 18.0, 0.0) {
                    gfx::text(rt, &l, tx, o.top + 8.0, hex(TEXT, 1.0));
                    gfx::svg_stroke(rt, "M6 9l6 6 6-6", tx + l.width + 6.0, o.top + 10.0, 14.0, 2.0, hex(DIM, 1.0));
                }
                let m = self.mix_r();
                gfx::fill(rt, m, 13.0, hex(if self.hover == Some(Hit::Mix) { "#ffffff24" } else { "#ffffff12" }, 1.0));
                if let Some(l) = gfx::line(&f.2, "Mixer", m.right - m.left, 18.0, 0.0) { gfx::text(rt, &l, m.left + (m.right - m.left - l.width) / 2.0, m.top + 4.0, hex(TEXT, 1.0)); }
                // the main volume: mute, slider, the number
                if let Some((_, v, muted)) = self.apps.first() {
                    self.draw_vol(rt, 0, *v, *muted);
                    let pct = format!("{}", (v * 100.0).round() as i32);
                    if let Some(l) = gfx::line(&f.2, &pct, 40.0, 18.0, 0.0) { gfx::text(rt, &l, w - 16.0 - l.width, self.track(0).2 - 9.0, hex(DIM, 1.0)); }
                }
                gfx::fill(rt, gfx::snap(rect(16.0, P_GRID - 13.0, w - 32.0, 1.0), self.k), 0.0, hex("#ffffff12", 1.0));
                // the background programs: their own icons (else a first letter) in a grid, the hovered one softly lit
                if items.is_empty() {
                    let t = if crate::tray::looking() { "Looking for background programs..." } else { TRAY_EMPTY };
                    if let Some(l) = gfx::line(&f.2, t, w - 32.0, 18.0, 0.0) { gfx::text(rt, &l, (w - l.width) / 2.0, P_GRID + 3.0, hex(DIM, 1.0)); }
                }
                for (i, (name, px)) in items.iter().enumerate() {
                    let c = cell(i);
                    if self.hover == Some(Hit::Row(i)) { gfx::fill(rt, c, 10.0, D2D1_COLOR_F { a: 0.18, ..acc }); }
                    let ic = gfx::snap(rect(c.left + 10.0, c.top + 10.0, 20.0, 20.0), self.k);
                    match px.as_ref().and_then(|p| p.bitmap(rt, 1.0, self.gen.get())) {
                        Some(b) => gfx::draw_smooth(rt, &b, ic, 1.0),
                        None => {
                            gfx::fill(rt, ic, 6.0, hex("#ffffff1f", 1.0));
                            let letter: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
                            if let Some(l) = gfx::line(&f.1, &letter, 20.0, 18.0, 0.0) { gfx::text(rt, &l, ic.left + (20.0 - l.width) / 2.0, ic.top + 1.0, hex(TEXT, 1.0)); }
                        }
                    }
                }
                // the hovered program's name, in a small tip above its icon
                if let Some(Hit::Row(i)) = self.hover {
                    if let Some(l) = items.get(i).and_then(|it| gfx::line(&f.2, &it.0, w - 40.0, 18.0, 0.0)) {
                        let (c, tw) = (cell(i), l.width + 20.0);
                        let x = ((c.left + c.right - tw) / 2.0).clamp(8.0, w - 8.0 - tw);
                        let t = rect(x, if i < P_COLS { c.bottom + 4.0 } else { c.top - 30.0 }, tw, 26.0); // (the top row's tip goes under it: above, it sat on the divider)
                        gfx::fill(rt, t, 8.0, hex("#2a2a30", 1.0));
                        gfx::border(rt, t, 8.0, hex("#ffffff1a", 1.0));
                        gfx::text(rt, &l, x + 10.0, t.top + 4.0, hex(TEXT, 1.0));
                    }
                }
            }
            Mode::Clock => self.clock.draw(rt, &f.1, &f.2, acc, self.hover.and_then(|h| if let Hit::Clock(c) = h { Some(c) } else { None }), self.k),
            Mode::Mixer => {
                if self.apps.is_empty() {
                    if let Some(l) = gfx::line(&f.2, "Nothing is playing sound right now.", w - 32.0, 18.0, 0.0) { gfx::text(rt, &l, 16.0, MIX_HEAD + 14.0, hex(DIM, 1.0)); }
                }
                for (i, (name, v, muted)) in self.apps.iter().enumerate() {
                    let y = MIX_HEAD + MIX_ROW * i as f32 - self.scroll;
                    if y < MIX_HEAD || y > h { continue; } // (scrolled out of the card: always whole programs)
                    if i > 0 { gfx::fill(rt, gfx::snap(rect(16.0, y, w - 32.0, 1.0), self.k), 0.0, hex("#ffffff0d", 1.0)); }
                    let (l, r, _) = self.track(i);
                    let pct = format!("{}", (v * 100.0).round() as i32);
                    let pw = gfx::width(&f.2, &pct, 0.0);
                    if let Some(t) = gfx::line(&f.2, name, r - l - pw - 10.0, 18.0, 0.0) { gfx::text(rt, &t, l, y + 10.0, hex(if *muted { DIM } else { TEXT }, 1.0)); }
                    if let Some(t) = gfx::line(&f.2, &pct, 60.0, 18.0, 0.0) { gfx::text(rt, &t, r - pw, y + 10.0, hex(DIM, 1.0)); }
                    self.draw_vol(rt, i, *v, *muted);
                }
                if let Some(l) = gfx::line(&f.1, "Volume mixer", w - 32.0, 18.0, 0.2) { gfx::text(rt, &l, 16.0, 16.0, hex(TEXT, 1.0)); }
                let m = self.max_scroll(); // more than fits: the same thin bar as a long menu's
                if m > 0.0 { let th = (h - 8.0) * h / (h + m); gfx::fill(rt, rect(w - 5.0, 4.0 + (h - 8.0 - th) * (self.scroll / m), 3.0, th), 1.5, hex("#ffffff33", 1.0)); }
            }
        }
        if self.own_edge { let up = |v: f32| (v * self.k).ceil() / self.k; gfx::border(rt, rect(0.0, 0.0, up(w), up(h)), 0.0, hex("#303036", 1.0)); } // (the window is whole pixels, rounded up: fit)
        gfx::end(rt)
    }
    // one volume slider and its mute button
    fn draw_vol(&self, rt: &ID2D1RenderTarget, i: usize, v: f32, muted: bool) {
        let acc = self.accent;
        let (l, r, cy) = self.track(i);
        // the slider in the album colour (grey when muted), lit when held or hovered
        let lit = self.drag == Some(i) || (self.drag.is_none() && self.hover == Some(Hit::Slider(i)));
        crate::ncontrols::slider(rt, l, r, cy, v, if muted { hex("#6b6b73", 1.0) } else { acc }, lit);
        // mute: the speaker (crossed out when muted) in a round button that lights when hovered
        let m = self.mute_r(i);
        if self.hover == Some(Hit::Mute(i)) { gfx::fill(rt, m, 18.0, hex("#ffffff1a", 1.0)); }
        let (ix, iy) = (m.left + 8.0, m.top + 8.0);
        let ic = hex(if muted { DIM } else { TEXT }, 1.0);
        gfx::svg(rt, SPEAKER[0], ix, iy, 20.0, ic);
        if muted { gfx::svg_stroke(rt, MUTED_X, ix, iy, 20.0, 2.2, ic); } else { gfx::svg(rt, SPEAKER[1], ix, iy, 20.0, ic); }
    }
}

// the "^" panel: where the n-th icon sits, and the card's size for n icons
fn cell(n: usize) -> gfx::Rect { rect(16.0 + (n % P_COLS) as f32 * (P_CELL + P_GAP), P_GRID + (n / P_COLS) as f32 * (P_CELL + P_GAP), P_CELL, P_CELL) }
fn tray_size(n: usize) -> (f32, f32) { (P_W, if n == 0 { P_GRID + 24.0 + 14.0 } else { cell(n - 1).bottom + 14.0 + if n <= P_COLS { 20.0 } else { 0.0 } }) } // (one row: room for its tip underneath)

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_brightness_slider_catches_on_the_middle() {
        assert_eq!((percent(-1.0), percent(0.0), percent(0.5), percent(1.0)), (20.0, 20.0, 100.0, 180.0));
        assert_eq!((percent(knob(97.0)), percent(knob(95.0)), percent(knob(105.0))), (100.0, 95.0, 105.0));
        assert_eq!((bright_of("@bright 60"), bright_of("@vivid 140"), bright_of("@sun x")), (Some(60.0), Some(140.0), None));
    }
}
