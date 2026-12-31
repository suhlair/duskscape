// ---- The clock's panel: a click on the taskbar's clock (nbar.rs) opens it as one of npop.rs's cards, like the "^" panel.
// Today's date in words, a month calendar (the week starts where Windows' region says; today in the accent; arrows for
// the months either side, the heading goes back to today), and under it Windows' notifications, newest first, by app.
// The notifications come from Windows' UserNotificationListener, which needs the user's say-so: duskscape. asks once, at the
// first click on the clock (never in a snapshot run), and changes no Windows setting itself. Without it the panel says
// why in one line, with a button for Windows' own notification centre (Win+N; Win+A on Windows 10), and the calendar still works.
// No days are marked: duskscape.'s calendar widget keeps no events and its to-dos have no dates (nwidgets.rs).
use crate::gfx::{self, hex, rect, Font};
use crate::hub::util::windows_10; // (its notification centre has another key and its Settings page another name)
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::UI::Notifications::Management::{UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Access};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Note { id: u32, app: String, title: String, text: String, at: i64 } // at: Windows' clock, 100-nanosecond steps since 1601

// What Windows last said about reading notifications, and whether duskscape. has asked for it this run (0 no, 1 waiting, 2 answered)
const UNKNOWN: i32 = 0; const ALLOWED: i32 = 1; const DENIED: i32 = 2; const FAILED: i32 = 3;
static STATE: AtomicI32 = AtomicI32::new(UNKNOWN);
static ASKED: AtomicI32 = AtomicI32::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);
static SOON: AtomicBool = AtomicBool::new(false); // read again now, not at the next 3 seconds
static WANT: AtomicBool = AtomicBool::new(false); // the panel was opened (or Windows answered): one read even while a game or video fills a monitor
static SHOWN: AtomicBool = AtomicBool::new(false); // duskscape.'s taskbar and its clock are on: without them nothing shows the notifications, so they are not read
static NOTES: Mutex<Vec<Note>> = Mutex::new(Vec::new());
static ERR: Mutex<String> = Mutex::new(String::new()); // Windows' error number, if it gave one

// How many notifications are waiting (0 unless Windows lets duskscape. read them): the dot on the taskbar's clock
pub fn count() -> usize { COUNT.load(Relaxed) }
fn failed(e: &windows::core::Error) { *ERR.lock().unwrap() = format!("{:08X}", e.code().0); }

// Read Windows' answer and its notifications (never asks for anything). True = something changed.
pub fn poll() -> bool {
    let read = || -> windows::core::Result<Option<(i32, Vec<Note>)>> {
        let l = Listener::Current()?;
        let st = l.GetAccessStatus()?;
        if st == Access::Denied { return Ok(Some((DENIED, vec![]))); }
        if st != Access::Allowed { return Ok(Some((UNKNOWN, vec![]))); }
        let op = l.GetNotificationsAsync(NotificationKinds::Toast)?;
        let end = std::time::Instant::now() + Duration::from_secs(3); // (a stuck Windows call must not hold this thread for ever: skip this round)
        while op.Status().map_or(1, |s| s.0) == 0 { if std::time::Instant::now() >= end { let _ = op.Cancel(); return Ok(None); } std::thread::sleep(Duration::from_millis(5)); }
        let v = op.GetResults()?;
        Ok(Some((ALLOWED, grouped((0..v.Size()?).filter_map(|i| v.GetAt(i).ok()).filter_map(|n| note(&n)).collect()))))
    };
    let (st, notes) = match read() { Ok(Some(r)) => { ERR.lock().unwrap().clear(); r } Ok(None) => return false, Err(e) => { failed(&e); (FAILED, vec![]) } };
    let mut have = NOTES.lock().unwrap();
    let changed = STATE.swap(st, Relaxed) != st || *have != notes;
    COUNT.store(notes.len(), Relaxed);
    *have = notes;
    changed
}
fn note(n: &UserNotification) -> Option<Note> {
    let id = n.Id().ok()?;
    let app = n.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default(); // (a plain desktop program may have none)
    let mut lines: Vec<String> = KnownNotificationBindings::ToastGeneric().and_then(|g| n.Notification()?.Visual()?.GetBinding(&g)).and_then(|b| b.GetTextElements())
        .map(|v| (0..v.Size().unwrap_or(0)).filter_map(|i| v.GetAt(i).and_then(|t| t.Text()).ok()).map(|s| s.to_string().replace(['\r', '\n'], " ").trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Some(Note { id, app, title, text: lines.join(" "), at: n.CreationTime().map(|t| t.UniversalTime).unwrap_or(0) })
}
// Newest first, each app's kept together (the app with the newest one first)
fn grouped(mut v: Vec<Note>) -> Vec<Note> {
    v.sort_by(|a, b| b.at.cmp(&a.at));
    let mut apps: Vec<String> = vec![];
    for n in &v { if !apps.contains(&n.app) { apps.push(n.app.clone()); } }
    v.sort_by_key(|n| apps.iter().position(|a| *a == n.app)); // (keeps the newest-first order inside an app)
    v
}
pub fn shown(on: bool) { if SHOWN.swap(on, Relaxed) != on && on { SOON.store(true, Relaxed); } }
// Keeps reading on a thread of its own (Windows' answer can take a moment), and tells the panel when something changed.
// It only ever reads: asking for access is `request`, at the user's click.
pub fn start(proxy: tao::event_loop::EventLoopProxy<crate::Msg>) {
    std::thread::spawn(move || {
        let mut asked = 0;
        loop {
            let a = ASKED.load(Relaxed);
            if (SHOWN.load(Relaxed) && (WANT.swap(false, Relaxed) || !crate::spotify::FULLSCREEN.load(Relaxed)) && poll()) || a != asked { asked = a; let _ = proxy.send_event(crate::Msg::Net(crate::npop::ID, "notes".into(), vec![])); }
            let waits = if STATE.load(Relaxed) == ALLOWED { 3 } else { 15 }; // (no access: look every 15s, not 3s; a click's SOON still wakes it within a second)
            for _ in 0..waits { if SOON.swap(false, Relaxed) { break; } std::thread::sleep(Duration::from_millis(1000)); }
        }
    });
}
// The clock was clicked: ask Windows for the notifications, once a run and only if it has not answered before.
// (Windows wants this from the window thread, and may show its own "let duskscape. access your notifications?" box.)
pub fn request() {
    if STATE.load(Relaxed) != UNKNOWN || ASKED.compare_exchange(0, 1, Relaxed, Relaxed).is_err() { return; }
    let sent = Listener::Current().and_then(|l| l.RequestAccessAsync()).and_then(|op| op.when(|r| {
        if let Err(e) = r { failed(&e); }
        WANT.store(true, Relaxed); ASKED.store(2, Relaxed); SOON.store(true, Relaxed);
    }));
    if let Err(e) = sent { failed(&e); ASKED.store(2, Relaxed); }
}
// Why there are no notifications to show ("" = there are, or could be)
fn why(state: i32, asked: i32, err: &str) -> String {
    let code = if err.is_empty() { String::new() } else { format!(" (error {err})") };
    match (state, asked) {
        (ALLOWED, _) => String::new(),
        (DENIED, _) => format!("Notifications are not available: they are switched off for duskscape. in Windows' Settings > {} > Notifications.", if windows_10() { "Privacy" } else { "Privacy & security" }),
        (FAILED, _) => format!("Notifications are not available: Windows would not let duskscape. read them{code}."),
        (_, 1) => "Asking Windows to let duskscape. show your notifications...".into(),
        (_, 2) => format!("Notifications are not available: Windows did not give duskscape. access{code}."),
        _ => "Notifications are not available: duskscape. has not asked Windows for them yet.".into(),
    }
}
// For the snapshot check (--snapshot-pop f.png clock-live): what this PC answered, in words
pub fn status() -> String {
    format!("{}, {} notifications. {}", ["not decided", "allowed", "denied", "failed"][STATE.load(Relaxed) as usize % 4], count(), why(STATE.load(Relaxed), ASKED.load(Relaxed), &ERR.lock().unwrap()))
}
fn now_filetime() -> i64 { (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64 + 11_644_473_600) * 10_000_000 }
// "now", "5m", "3h", "2d": how long ago
fn age(now: i64, at: i64) -> String {
    let s = (now - at).max(0) / 10_000_000;
    if s < 60 { "now".into() } else if s < 3600 { format!("{}m", s / 60) } else if s < 86400 { format!("{}h", s / 3600) } else { format!("{}d", s / 86400) }
}

// ---- the calendar ----
use crate::nhome::MONTHS;
// "Dec 14", for the taskbar's clock
pub fn short_date(t: &crate::nhome::SystemTime) -> String { format!("{} {}", &MONTHS[(t.month as usize + 11) % 12][..3], t.day) }
#[link(name = "kernel32")] extern "system" { fn GetLocaleInfoEx(name: *const u16, what: u32, out: *mut u16, n: i32) -> i32; }
// The first day of the week in the user's Windows region (0 = Sunday here; Windows counts from Monday). Monday if unknown.
pub fn week_start() -> usize {
    let mut v = 0u32;
    if unsafe { GetLocaleInfoEx(std::ptr::null(), 0x100C | 0x2000_0000, &mut v as *mut u32 as *mut u16, 2) } == 0 { return 1; } // LOCALE_IFIRSTDAYOFWEEK, as a number
    (v as usize + 1) % 7
}
pub fn days_in(y: i32, m: u32) -> u32 { match m { 2 => if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 } }
// The empty boxes before the 1st, for a week starting on `start` (0 = Sunday). (Sakamoto's method, as nwidgets.rs)
pub fn lead(y: i32, m: u32, start: usize) -> usize {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let first = (yy + yy / 4 - yy / 100 + yy / 400 + T[(m as usize + 11) % 12] + 1).rem_euclid(7) as usize;
    (first + 7 - start % 7) % 7
}
fn step((y, m): (i32, u32), by: i32) -> (i32, u32) { let n = y * 12 + m as i32 - 1 + by; (n.div_euclid(12), n.rem_euclid(12) as u32 + 1) }

// ---- the panel (npop.rs owns the window, the mouse and the card behind it) ----
const TEXT: &str = "#f2f2f4";
const DIM: &str = "#9a9aa3";
const W: f32 = 320.0;
const GRID: f32 = 98.0; // the days' top
const CELL: f32 = 32.0; // a week's height (always 6 weeks, so the arrows stay under the mouse)
const NHEAD: f32 = GRID + 6.0 * CELL + 14.0; // "Notifications"
const BODY: f32 = NHEAD + 36.0;
const APP: f32 = 24.0;
const NOTE: f32 = 46.0;
const MAX: usize = 8; // shortcut: the newest 8 (fewer on a low screen) are listed and the rest counted ("+3 more"); give it a wheel if people keep many
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Prev, Next, Today, Clear, Open, Row(u32), Dismiss(u32) }
enum Row<'a> { App(&'a str), Note(&'a Note), More(usize) }
pub struct Panel { ym: (i32, u32), start: usize, notes: Vec<Note>, off: String, now: i64, fonts: Option<(Font, Font)>, pub room: f32 } // fonts: the date, the small letters; room: the monitor's height

fn today() -> (i32, u32, u32) { let t = crate::nhome::local_time(); (t.year as i32, (t.month as u32).clamp(1, 12), t.day as u32) }
fn prev_r() -> gfx::Rect { rect(W - 12.0 - 26.0 - 30.0, 46.0, 26.0, 26.0) }
fn next_r() -> gfx::Rect { rect(W - 12.0 - 26.0, 46.0, 26.0, 26.0) }
fn today_r() -> gfx::Rect { rect(8.0, 44.0, 150.0, 30.0) }
fn clear_r() -> gfx::Rect { rect(W - 16.0 - 70.0, NHEAD + 2.0, 70.0, 26.0) }
fn x_r(top: f32) -> gfx::Rect { rect(W - 12.0 - 26.0, top + 9.0, 26.0, 26.0) }

impl Panel {
    pub fn new() -> Panel { Panel { ym: (2026, 1), start: 1, notes: vec![], off: String::new(), now: 0, fonts: None, room: f32::MAX } }
    // opened: this month again, and what Windows has now
    pub fn open(&mut self) { let t = today(); self.ym = (t.0, t.1); self.start = week_start(); self.refresh(); WANT.store(true, Relaxed); SOON.store(true, Relaxed); }
    pub fn refresh(&mut self) {
        if gfx::fonts_stale("notify", 0) { self.fonts = None; }
        if self.fonts.is_none() { self.fonts = gfx::font("Segoe UI Variable Display", 600, 17.0).zip(gfx::font("Segoe UI Variable Text", 400, 11.0)); }
        self.notes = NOTES.lock().unwrap().clone();
        self.off = why(STATE.load(Relaxed), ASKED.load(Relaxed), &ERR.lock().unwrap());
        self.now = now_filetime();
    }
    // the snapshot check: made-up notifications, or the line for when Windows gives none (nothing is read or asked)
    pub fn sample(&mut self, off: bool) {
        self.open();
        let n = |id, app: &str, title: &str, text: &str, mins: i64| Note { id, app: app.into(), title: title.into(), text: text.into(), at: self.now - mins * 600_000_000 };
        self.notes = if off { vec![] } else { vec![n(1, "Discord", "Robin", "are you coming on tonight? we need a fourth for the raid", 2), n(2, "Discord", "Sam (#general)", "new build is up", 47),
            n(3, "Outlook", "Your parcel is out for delivery", "It will arrive today between 14:00 and 16:00.", 190), n(4, "", "Backup finished", "", 3000)] };
        self.off = if off { why(DENIED, 0, "") } else { String::new() };
    }
    fn off_lines(&self, f: &Font) -> Option<(gfx::Line, u32)> { gfx::lines(f, &self.off, W - 32.0, 18.0, 0.0, 4) }
    fn open_r(&self, lines: u32) -> gfx::Rect { rect(16.0, BODY + lines as f32 * 18.0 + 10.0, 196.0, 28.0) }
    fn rows(&self) -> Vec<(f32, Row<'_>)> {
        let (mut y, mut v, mut shown) = (BODY, vec![], 0);
        for (i, n) in self.notes.iter().take(MAX).enumerate() {
            let head = i == 0 || self.notes[i - 1].app != n.app;
            if y + if head { APP } else { 0.0 } + NOTE + if i + 1 < self.notes.len() { APP } else { 0.0 } + 10.0 > self.room { break; } // (it, the "+N more" line after it and the panel's 10 at the bottom must fit)
            if head { v.push((y, Row::App(&n.app))); y += APP; }
            v.push((y, Row::Note(n))); y += NOTE; shown += 1;
        }
        if self.notes.len() > shown { v.push((y, Row::More(self.notes.len() - shown))); }
        v
    }
    pub fn size(&self, plain: &Font) -> (f32, f32) {
        if !self.off.is_empty() { return (W, self.open_r(self.off_lines(plain).map_or(2, |l| l.1)).bottom + 16.0); }
        (W, self.rows().last().map_or(BODY + 24.0, |(y, r)| y + match r { Row::Note(_) => NOTE, _ => APP }) + 10.0)
    }
    pub fn hit(&self, x: f32, y: f32, plain: &Font) -> Option<Hit> {
        let inside = |r: gfx::Rect| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        if inside(prev_r()) { return Some(Hit::Prev); }
        if inside(next_r()) { return Some(Hit::Next); }
        if inside(today_r()) { return Some(Hit::Today); }
        if !self.off.is_empty() { return inside(self.open_r(self.off_lines(plain).map_or(2, |l| l.1))).then_some(Hit::Open); }
        if !self.notes.is_empty() && inside(clear_r()) { return Some(Hit::Clear); }
        self.rows().into_iter().find_map(|(top, r)| match r {
            Row::Note(n) if y >= top && y < top + NOTE => Some(if inside(x_r(top)) { Hit::Dismiss(n.id) } else { Hit::Row(n.id) }),
            _ => None,
        })
    }
    // a click. True = the panel is done with (it closes).
    pub fn click(&mut self, h: Hit) -> bool {
        match h {
            Hit::Prev => self.ym = step(self.ym, -1),
            Hit::Next => self.ym = step(self.ym, 1),
            Hit::Today => { let t = today(); self.ym = (t.0, t.1); }
            // taken off Windows' list too (as its own "x" and "Clear all" do); ours goes at once, Windows' is read again right after
            Hit::Dismiss(id) => { let _ = Listener::Current().and_then(|l| l.RemoveNotification(id)); self.forget(|n| n.id != id); }
            Hit::Clear => { let _ = Listener::Current().and_then(|l| l.ClearNotifications()); self.forget(|_| false); }
            Hit::Open => { let n = if windows_10() { 0x41 } else { 0x4E }; unsafe { for (key, up) in [(0x5B, 0), (n, 0), (n, 2), (0x5B, 2)] { crate::keybd_event(key, 0, up, 0); } } return true; } // Win+N (Windows 10: Win+A): Windows' own notification centre
            Hit::Row(_) => {}
        }
        false
    }
    fn forget(&mut self, keep: impl Fn(&Note) -> bool) {
        let mut all = NOTES.lock().unwrap();
        all.retain(|n| keep(n));
        COUNT.store(all.len(), Relaxed);
        self.notes = all.clone();
        SOON.store(true, Relaxed);
    }
    pub fn draw(&self, rt: &ID2D1RenderTarget, bold: &Font, plain: &Font, acc: D2D1_COLOR_F, hover: Option<Hit>, k: f32) {
        let Some((big, small)) = &self.fonts else { return };
        let (text, dim) = (hex(TEXT, 1.0), hex(DIM, 1.0));
        let put = |f: &Font, s: &str, x: f32, y: f32, w: f32, lh: f32, c: D2D1_COLOR_F| if let Some(l) = gfx::line(f, s, w, lh, 0.0) { gfx::text(rt, &l, x, y, c); };
        let mid = |f: &Font, s: &str, cx: f32, y: f32, lh: f32, c: D2D1_COLOR_F| if let Some(l) = gfx::line(f, s, W, lh, 0.0) { gfx::text(rt, &l, cx - l.width / 2.0, y, c); };
        let pill = |r: gfx::Rect, label: &str, lit: bool| { gfx::fill(rt, r, 13.0, hex(if lit { "#ffffff24" } else { "#ffffff12" }, 1.0)); mid(plain, label, (r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0 - 9.0, 18.0, text); };
        // today in words, then the month: its name (click: back to today) and the arrows
        put(big, &crate::nhome::date_text(&crate::nhome::local_time()), 16.0, 14.0, W - 32.0, 24.0, text);
        let (y, m) = self.ym;
        if hover == Some(Hit::Today) { gfx::fill(rt, today_r(), 9.0, hex("#ffffff12", 1.0)); }
        put(bold, &format!("{} {y}", MONTHS[(m as usize + 11) % 12]), 16.0, 50.0, 140.0, 18.0, text);
        for (r, h, d) in [(prev_r(), Hit::Prev, "M15 6l-6 6 6 6"), (next_r(), Hit::Next, "M9 6l6 6-6 6")] {
            if hover == Some(h) { gfx::fill(rt, r, 13.0, hex("#ffffff1a", 1.0)); }
            gfx::svg_stroke(rt, d, r.left + 6.0, r.top + 6.0, 14.0, 2.0, if hover == Some(h) { text } else { dim });
        }
        let cw = (W - 32.0) / 7.0;
        for i in 0..7 { mid(small, ["S", "M", "T", "W", "T", "F", "S"][(self.start + i) % 7], 16.0 + i as f32 * cw + cw / 2.0, 78.0, 16.0, dim); }
        let (first, now) = (lead(y, m, self.start), today());
        for d in 1..=days_in(y, m) {
            let c = first + d as usize - 1;
            let (cx, cy) = (16.0 + (c % 7) as f32 * cw + cw / 2.0, GRID + (c / 7) as f32 * CELL);
            let on = (y, m, d) == now;
            if on { gfx::fill(rt, gfx::snap(rect(cx - 14.0, cy + 2.0, 28.0, 28.0), k), 14.0, acc); }
            mid(if on { bold } else { plain }, &d.to_string(), cx, cy + 7.0, 18.0, if on { hex("#ffffff", 1.0) } else { text });
        }
        // Windows' notifications: why there are none to show, or each app's, newest first
        gfx::fill(rt, gfx::snap(rect(16.0, NHEAD - 8.0, W - 32.0, 1.0), k), 0.0, hex("#ffffff12", 1.0));
        put(bold, "Notifications", 16.0, NHEAD + 6.0, 160.0, 18.0, text);
        if !self.off.is_empty() {
            let Some((l, n)) = self.off_lines(plain) else { return };
            gfx::text(rt, &l, 16.0, BODY, dim);
            pill(self.open_r(n), "Open Windows' notifications", hover == Some(Hit::Open));
            return;
        }
        if self.notes.is_empty() { put(plain, "No new notifications.", 16.0, BODY, W - 32.0, 18.0, dim); return; }
        pill(clear_r(), "Clear all", hover == Some(Hit::Clear));
        for (top, row) in self.rows() {
            match row {
                Row::App(a) => put(small, if a.is_empty() { "Other programs" } else { a }, 16.0, top + 7.0, W - 32.0, 14.0, dim),
                Row::More(n) => put(small, &format!("+{n} more"), 16.0, top + 4.0, W - 32.0, 14.0, dim),
                Row::Note(n) => {
                    let lit = matches!(hover, Some(Hit::Row(id) | Hit::Dismiss(id)) if id == n.id);
                    let (title, body) = if n.title.is_empty() { (n.text.as_str(), "") } else { (n.title.as_str(), n.text.as_str()) };
                    put(bold, title, 16.0, top + 4.0, W - 32.0 - 40.0, 18.0, text);
                    put(plain, body, 16.0, top + 22.0, W - 32.0 - 40.0, 18.0, dim);
                    if lit { // the "x": takes this one away
                        let x = x_r(top);
                        if hover == Some(Hit::Dismiss(n.id)) { gfx::fill(rt, x, 13.0, hex("#ffffff1a", 1.0)); }
                        gfx::svg_stroke(rt, "M6 6l12 12M18 6 6 18", x.left + 7.0, x.top + 7.0, 12.0, 2.0, if hover == Some(Hit::Dismiss(n.id)) { text } else { dim });
                    } else if let Some(l) = gfx::line(small, &age(self.now, n.at), 40.0, 14.0, 0.0) { gfx::text(rt, &l, W - 16.0 - l.width, top + 6.0, dim); }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn months() {
        assert_eq!((days_in(2024, 2), days_in(2026, 2), days_in(2026, 12), days_in(2026, 11)), (29, 28, 31, 30));
        assert_eq!((lead(2026, 12, 1), lead(2026, 12, 0), lead(2026, 12, 6)), (1, 2, 3)); // 1 December 2026 is a Tuesday: week from Monday, Sunday, Saturday
        assert_eq!((lead(2024, 2, 1), lead(2000, 1, 0)), (3, 6)); // Thursday 1 Feb 2024; Saturday 1 Jan 2000
        assert_eq!((step((2026, 12), 1), step((2026, 1), -1), step((2026, 6), -1)), ((2027, 1), (2025, 12), (2026, 5)));
    }
    #[test]
    fn newest_first_by_app() {
        let n = |id, app: &str, at| Note { id, app: app.into(), at, ..Default::default() };
        let ids: Vec<u32> = grouped(vec![n(1, "Mail", 10), n(2, "Chat", 30), n(3, "Mail", 40), n(4, "Chat", 20)]).iter().map(|n| n.id).collect();
        assert_eq!(ids, [3, 1, 2, 4]);
    }
    #[test]
    fn fits_the_screen() {
        let mut p = Panel::new();
        p.notes = (0..12).map(|i| Note { id: i, app: ["Mail", "Chat", "News"][i as usize / 4].into(), ..Default::default() }).collect();
        let look = |p: &Panel| { let r = p.rows(); let Some((y, Row::More(n))) = r.last() else { panic!() }; (r.iter().filter(|r| matches!(r.1, Row::Note(_))).count(), *n, y + APP + 10.0) };
        assert_eq!(look(&p), (8, 4, 790.0));
        for room in [768.0, 720.0, 480.0, 300.0] { p.room = room; let (shown, more, h) = look(&p); assert!(shown + more == 12 && (h <= room || shown == 0), "{room}"); }
        p.notes.truncate(2); p.room = BODY + APP + 2.0 * NOTE + 10.0; assert_eq!(p.rows().len(), 3); // the last ones need no room for "+N more"
    }
    #[test]
    fn words() {
        let s = 10_000_000;
        assert_eq!([age(100 * s, 70 * s), age(4000 * s, 0), age(8000 * s, 0), age(200_000 * s, 0), age(0, 5 * s)], ["now", "1h", "2h", "2d", "now"]);
        assert!(why(ALLOWED, 0, "").is_empty());
        assert!(why(DENIED, 2, "").contains("switched off"));
        assert!(why(FAILED, 0, "80070005").contains("(error 80070005)"));
        assert!(why(UNKNOWN, 1, "").starts_with("Asking"));
        assert!(why(UNKNOWN, 2, "").contains("did not give"));
    }
}
