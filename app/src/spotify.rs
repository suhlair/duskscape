// ---- Spotify's "Next up" queue, for the hub (this used to be scripts\spotify.ps1 -Serve, a PowerShell kept running: ~40 MB) ----
// Reads the open Spotify window through Windows' accessibility interface (what screen readers use): no mouse, no keys,
// no login, no internet, never Spotify's files. Spotify only describes its window that way when started with
// --force-renderer-accessibility ("Restart Spotify" under the queue does that).
// shortcut: reads Spotify's English labels ("Queue", "Next up", "Play X by Y"); other languages need those names added here.
//
// The hub (hub\routes.rs) asks:  read | peek | restart | like | play <nth> <title>
// and gets back:  {"state":..,"songs":[{"title":..,"artist":..}]}
//   state: ok | closed (Spotify not open) | blind (open, but not describing its window) | restarting | missing
//          | shut (peek only: its Queue panel was shut again by hand)
//   peek (background refresh) opens Spotify's Queue panel only the first time it finds it shut
//   play presses Play on the queued song with that title: played | gone (not in the queue) | failed, plus "where"
//   (its place, or -1) and "seen" (Spotify's next 6), which the hub writes to data\spotify-log.txt
// Everything with Spotify's window happens on one worker thread, one request at a time, so music and sound requests on
// the same line never wait for it.
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

type Out = mpsc::Sender<String>;
// A fullscreen window is in front (main.rs's tick; nnotify.rs doesn't ask for notifications then). Spotify's queue: Home doesn't ask while it is covered (peek_queue, nhome.rs).
pub static FULLSCREEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static WORK: OnceLock<Mutex<mpsc::Sender<(String, Out, std::time::Instant, Duration)>>> = OnceLock::new();

// One request. The answer comes down the line this hands back, when it is ready. wait: how long the asker waits for it: not started after that.
pub fn ask(what: String, wait: Duration) -> mpsc::Receiver<String> {
    let (out, answer) = mpsc::channel();
    let tx = WORK.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, Out, std::time::Instant, Duration)>();
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let mut sp = Spotify::default();
            for (what, out, at, wait) in rx { if at.elapsed() > wait { continue; } let _ = out.send(format!("{{{}}}", sp.handle(&what))); }
        });
        Mutex::new(tx)
    });
    if let Ok(tx) = tx.lock() { let _ = tx.send((what, out, std::time::Instant::now(), wait)); }
    answer
}

// Remembered between requests: finding the queue in Spotify's window is the slow part, so it is done once.
#[derive(Default)]
// opened: the window whose Queue panel was switched on already (a background read does it once per Spotify window).
struct Spotify { uia: Option<IUIAutomation>, hwnd: isize, root: Option<IUIAutomationElement>, grid: Option<IUIAutomationElement>, queue_btn: Option<IUIAutomationElement>, opened: isize }
// One read of the queue; btns[i] is the Play button of songs[i], in rows[i].
// now: the song Spotify's own Queue panel says is playing. Spotify stops updating that panel while its window is not on
// screen, so the list can be from a while ago: the reader compares `now` with what is really playing.
struct Read { state: &'static str, songs: Vec<(String, String)>, btns: Vec<IUIAutomationElement>, rows: Vec<IUIAutomationElement>, now: String }
impl Read { fn only(state: &'static str) -> Read { Read { state, songs: vec![], btns: vec![], rows: vec![], now: String::new() } } }

fn alive(e: &Option<IUIAutomationElement>) -> bool { e.as_ref().is_some_and(|e| unsafe { e.CurrentName() }.is_ok()) }
fn name(e: &IUIAutomationElement) -> String { unsafe { e.CurrentName() }.map(|s| s.to_string()).unwrap_or_default() }
fn list(a: windows::core::Result<IUIAutomationElementArray>) -> Vec<IUIAutomationElement> {
    let Ok(a) = a else { return vec![] };
    let n = unsafe { a.Length() }.unwrap_or(0);
    (0..n).filter_map(|i| unsafe { a.GetElement(i) }.ok()).collect()
}
// Spotify's main window (the same one Alt+Tab shows), and the program it belongs to.
fn spotify_window() -> Option<(isize, String)> {
    crate::open_windows().into_iter().find(|w| w.exe.to_lowercase().ends_with("\\spotify.exe")).map(|w| (w.hwnd, w.exe))
}
const NO_WINDOW: u32 = 0x0800_0000; // start helper programs without a console window

impl Spotify {
    fn uia(&mut self) -> Option<IUIAutomation> {
        if self.uia.is_none() { self.uia = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok(); }
        self.uia.clone()
    }
    fn forget(&mut self) { self.hwnd = 0; self.grid = None; self.queue_btn = None; }
    fn named(&mut self, text: &str) -> Option<IUIAutomationCondition> { unsafe { self.uia()?.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(text)) }.ok() }
    fn find(&mut self, under: &IUIAutomationElement, text: &str) -> Option<IUIAutomationElement> {
        let c = self.named(text)?;
        unsafe { under.FindFirst(TreeScope_Descendants, &c) }.ok()
    }
    // the "Next up" list itself: Spotify also has a "Next up" heading (plain text, no songs) that a search by name finds first
    fn find_grid(&mut self, under: &IUIAutomationElement, text: &str) -> Option<IUIAutomationElement> {
        let uia = self.uia()?;
        let c = unsafe { uia.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(text)).and_then(|a| uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DataGridControlTypeId.0)).and_then(|b| uia.CreateAndCondition(&a, &b))) }.ok()?;
        unsafe { under.FindFirst(TreeScope_Descendants, &c) }.ok()
    }
    // Spotify's side panel has two tabs, Queue and Recently played, and stays on the one last used: on the other one there is no "Next up"
    // list at all. True: it was on the other tab, and Queue is picked now.
    fn queue_tab(&mut self, root: &IUIAutomationElement) -> bool {
        let Some(uia) = self.uia() else { return false };
        unsafe {
            let tab = uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("queue-tab")).and_then(|c| root.FindFirst(TreeScope_Descendants, &c));
            let Ok(sel) = tab.and_then(|t| t.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)) else { return false };
            sel.CurrentIsSelected().is_ok_and(|s| !s.as_bool()) && sel.Select().is_ok()
        }
    }
    fn buttons(&mut self) -> Option<IUIAutomationCondition> {
        unsafe { self.uia()?.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)) }.ok()
    }

    fn root(&mut self) -> Option<IUIAutomationElement> {
        let (hwnd, _) = spotify_window()?;
        if hwnd != self.hwnd || !alive(&self.root) {   // Spotify restarted or its window changed: forget everything
            let uia = self.uia()?;
            self.root = unsafe { uia.ElementFromHandle(HWND(hwnd as *mut core::ffi::c_void)) }.ok();
            self.hwnd = hwnd; self.grid = None; self.queue_btn = None;
        }
        self.root.clone()
    }

    // A remembered queue element can outlive the real one: when Spotify swaps its list (song changes, jumps) the old element
    // still answers but has no rows, or the old ones. So both callers forget() everything first.
    fn read_queue(&mut self, open: bool, limit: usize) -> Read {
        let Some(root) = self.root() else { return Read::only("closed") };
        if !alive(&self.grid) { self.grid = self.find_grid(&root, "Next up"); }
        // (a background read leaves the tab alone while Spotify is the window in front: you may be looking at Recently played)
        let tab = self.grid.is_none() && (open || unsafe { crate::GetForegroundWindow() } != self.hwnd) && self.queue_tab(&root);
        if self.grid.is_none() {
            if !tab {
            if !alive(&self.queue_btn) { self.queue_btn = self.find(&root, "Queue"); }
            let Some(btn) = self.queue_btn.clone() else { return Read::only("blind") };   // open, but not describing its window
            // A background read switches the panel on too, once per Spotify window: Up next stayed empty after every start until
            // it was clicked. Shut again by hand, it stays shut ("shut") until the queue is asked for or Spotify restarts.
            if !open && self.opened == self.hwnd { return Read::only("shut"); }
            self.opened = self.hwnd;
            let on = unsafe { btn.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|t| t.CurrentToggleState()) } == Ok(ToggleState_On);
            if !on { unsafe { if let Ok(t) = btn.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) { let _ = t.Toggle(); } } }   // its Queue panel is shut: switch it on (already on, only not drawn yet: wait, a press would shut it)
            }
            for i in 0..20 { std::thread::sleep(Duration::from_millis(100)); self.grid = self.find_grid(&root, "Next up"); if self.grid.is_some() { break; } if i == 4 && !tab { self.queue_tab(&root); } } // (just switched on, it can open on Recently played)
            if self.grid.is_none() { return Read::only("ok"); }
        }
        let grid = self.grid.clone().unwrap();
        // Two look-ups in all (the rows, then every button under them) instead of one search per row; then pair them in order.
        let Some(uia) = self.uia() else { return Read::only("blind") };
        let rows = list(unsafe { uia.CreateTrueCondition().and_then(|c| grid.FindAll(TreeScope_Children, &c)) });
        let all: Vec<(IUIAutomationElement, String)> = match self.buttons() {
            Some(c) => list(unsafe { grid.FindAll(TreeScope_Descendants, &c) }).into_iter().map(|b| { let n = name(&b); (b, n) }).collect(),
            None => vec![],
        };
        let mut q = Read::only("ok");
        // (the "Now playing" list just above it, of one row)
        if let Some(par) = unsafe { uia.ControlViewWalker().and_then(|w| w.GetParentElement(&grid)) }.ok() {
            let c = unsafe { uia.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from("Now playing")).and_then(|a| uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DataGridControlTypeId.0)).and_then(|b| uia.CreateAndCondition(&a, &b))) };
            if let Some(np) = c.ok().and_then(|c| unsafe { par.FindFirst(TreeScope_Children, &c) }.ok()) {
                if let Some(row) = unsafe { uia.CreateTrueCondition().and_then(|c| np.FindFirst(TreeScope_Children, &c)) }.ok() { q.now = name(&row); }
            }
        }
        let mut at = 0;
        for row in rows {
            if q.songs.len() >= limit { break; }   // duskscape. shows the next 20 songs; a click looks through all of them
            let title = name(&row); if title.is_empty() { continue; }
            let pre = format!("Play {title} by ");
            if let Some(j) = (at..all.len()).find(|&j| all[j].1.starts_with(&pre)) {
                q.songs.push((title, all[j].1[pre.len()..].to_string())); q.btns.push(all[j].0.clone()); q.rows.push(row); at = j + 1;
            }
        }
        q
    }

    fn handle(&mut self, what: &str) -> String {
        let (cmd, arg) = what.split_once(' ').unwrap_or((what, ""));
        match cmd {
            "restart" => {
                let exe = spotify_window().map(|w| w.1).unwrap_or_else(|| std::env::var("APPDATA").unwrap_or_default() + "\\Spotify\\Spotify.exe");
                if !std::path::Path::new(&exe).exists() { return "\"state\":\"missing\"".into(); }
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("taskkill").args(["/IM", "Spotify.exe", "/F"]).creation_flags(NO_WINDOW).status();
                std::thread::sleep(Duration::from_millis(1500));
                // through cmd's "start", so Spotify gets its own separate life and is not ended along with duskscape.
                if exe.contains("WindowsApps") { let _ = std::process::Command::new("explorer.exe").arg("spotify:").creation_flags(NO_WINDOW).spawn(); } // (a Store install: a direct start can be refused, and it takes no flags)
                else { let _ = std::process::Command::new("cmd").args(["/c", "start", ""]).raw_arg(crate::hub::util::q(&exe)).arg("--force-renderer-accessibility").creation_flags(NO_WINDOW).spawn(); }
                self.forget();
                "\"state\":\"restarting\"".into()
            }
            "play" => { let (n, title) = arg.split_once(' ').unwrap_or(("0", arg)); self.play(title, n.parse().unwrap_or(0)) }   // play <nth> <title>
            "like" => self.like(),
            _ => {
                // (every read finds the list afresh: after a song change or a pick Spotify swaps it, and the remembered old one
                // still answers, with the old songs, so Up next stayed on them and the menu showed the few left after the pick)
                self.forget();
                // (the whole list: in a list from a while ago the song playing now can be far down it; Home keeps the 30 after it)
                // (no "wake" of a minimised Spotify to refresh a stale list: showing its window, even see-through and below everything,
                // flashed the monitor black for a second; removed 2026-12-17. Home asks again while Up next is empty instead)
                let q = self.read_queue(cmd != "peek", 300);
                let songs: Vec<String> = q.songs.iter().map(|(t, a)| format!("{{\"title\":{},\"artist\":{}}}", crate::json_text(t), crate::json_text(a))).collect();
                format!("\"state\":\"{}\",\"now\":{},\"songs\":[{}]", q.state, crate::json_text(&q.now), songs.join(","))
            }
        }
    }

    // Presses the heart of the song playing now: Spotify's own "Add to Liked Songs" button in its now-playing bar, the bar
    // along the bottom of its window, so the lowest such button inside the window (song rows scrolled out of view sit
    // outside it; rows in view sit above the bar). Already liked, the button is "Add to playlist": left alone.
    // liked | already | failed | nobutton (none found) | blind | closed
    fn like(&mut self) -> String {
        let Some(root) = self.root() else { return "\"state\":\"closed\"".into() };
        let Some(c) = self.buttons() else { return "\"state\":\"blind\"".into() };
        let all = list(unsafe { root.FindAll(TreeScope_Descendants, &c) });
        if all.len() < 5 { return "\"state\":\"blind\"".into(); }   // open, but not describing its window
        let win = unsafe { root.CurrentBoundingRectangle() }.unwrap_or_default();
        let hearts = ["Add to Liked Songs", "Save to Your Library", "Add to playlist", "Remove from Your Library", "Remove from Liked Songs"];
        let pick = all.into_iter().filter_map(|b| { let r = unsafe { b.CurrentBoundingRectangle() }.ok()?; let n = name(&b);
                (hearts.contains(&n.as_str()) && r.top >= win.top && r.bottom <= win.bottom).then_some((r.top, n, b)) })
            .max_by_key(|x| x.0);
        let Some((_, n, b)) = pick else { return "\"state\":\"nobutton\"".into() };
        if n != "Add to Liked Songs" && n != "Save to Your Library" { return "\"state\":\"already\"".into(); }
        match unsafe { b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()) } {
            Ok(()) => "\"state\":\"liked\"".into(),
            Err(_) => "\"state\":\"failed\"".into(),
        }
    }

    fn play(&mut self, want: &str, nth: usize) -> String {
        let norm = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let (mut result, mut seen, mut place): (&str, Vec<String>, i64) = ("gone", vec![], -1);
        for _ in 0..2 {
            self.forget();   // always find the queue afresh: after a jump Spotify redraws it, and a remembered one can look fine but press nothing
            let q = self.read_queue(true, 1000);   // the whole queue, not just the 20 shown
            if q.state != "ok" { result = q.state; break; }
            seen = q.songs.iter().take(6).map(|s| s.0.clone()).collect();
            let hits = q.songs.iter().enumerate().filter(|s| norm(&s.1.0) == norm(want)).map(|s| s.0);   // the nth song with that title, else the first
            let found = { let all: Vec<usize> = hits.collect(); all.get(nth).or(all.first()).copied() };
            place = found.map(|i| i as i64).unwrap_or(-1);
            let Some(i) = found else { result = "gone"; std::thread::sleep(Duration::from_millis(250)); continue };   // maybe mid-redraw: one more look
            // Spotify only draws about the first 10 rows; a Play button out of view does nothing. Scroll to the row, then take
            // its Play button again (scrolling can redraw it), then press it.
            let (row, mut btn) = (q.rows[i].clone(), q.btns[i].clone());
            if unsafe { btn.CurrentIsOffscreen() }.map(|b| b.as_bool()).unwrap_or(false) {
                unsafe { if let Ok(s) = row.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId) { let _ = s.ScrollIntoView(); } }
                std::thread::sleep(Duration::from_millis(200));
                let pre = format!("Play {} by ", q.songs[i].0);
                if let Some(c) = self.buttons() {
                    if let Some(b) = list(unsafe { row.FindAll(TreeScope_Descendants, &c) }).into_iter().find(|b| name(b).starts_with(&pre)) { btn = b; }
                }
            }
            let pressed = unsafe { btn.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()) };
            if pressed.is_ok() { result = "played"; break; }
            result = "failed";
        }
        let seen: Vec<String> = seen.iter().map(|t| crate::json_text(t)).collect();
        format!("\"state\":\"{result}\",\"where\":{place},\"seen\":[{}]", seen.join(","))
    }
}
