// ---- the search's Clipboard tab and Screenshot button (Settings > Extras > "Clipboard history and screenshot") ----
// The last 25 copied TEXT items, kept in memory only (never written to disk: copies can hold passwords). While the extra is
// on, a thread of its own owns a hidden message-only window listening for WM_CLIPBOARDUPDATE; off, it stops and the list is wiped.
// Items a password manager marks (ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0) are skipped.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;

const MAX: usize = 25;
static ITEMS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static WANT: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static TID: AtomicU32 = AtomicU32::new(0);
static DEMO: AtomicBool = AtomicBool::new(false);

#[repr(C)] struct Msg { hwnd: isize, message: u32, wparam: usize, lparam: isize, time: u32, pt_x: i32, pt_y: i32 }
#[link(name = "user32")] extern "system" {
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, param: *const u8) -> isize;
    fn DestroyWindow(h: isize) -> i32;
    fn AddClipboardFormatListener(h: isize) -> i32; fn RemoveClipboardFormatListener(h: isize) -> i32;
    fn GetMessageW(m: *mut Msg, h: isize, min: u32, max: u32) -> i32;
    fn PostThreadMessageW(tid: u32, msg: u32, w: usize, l: isize) -> i32;
    fn OpenClipboard(h: isize) -> i32; fn CloseClipboard() -> i32; fn EmptyClipboard() -> i32;
    fn GetClipboardData(f: u32) -> isize; fn SetClipboardData(f: u32, h: isize) -> isize;
    fn IsClipboardFormatAvailable(f: u32) -> i32; fn RegisterClipboardFormatW(n: *const u16) -> u32;
    fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
}
#[link(name = "kernel32")] extern "system" {
    fn GlobalAlloc(flags: u32, n: usize) -> isize; fn GlobalLock(h: isize) -> *const u16; fn GlobalUnlock(h: isize) -> i32; fn GlobalFree(h: isize) -> isize; fn GlobalSize(h: isize) -> usize;
    fn GetCurrentThreadId() -> u32;
}

pub fn items() -> Vec<String> { ITEMS.lock().map(|v| v.clone()).unwrap_or_default() }
// for the snapshot check: sample items instead of the real clipboard
pub fn demo() { DEMO.store(true, SeqCst); *ITEMS.lock().unwrap() = ["https://example.com/some/long/link/to/a/page?with=query&and=more", "Meeting moved to 3pm, room 4B", "SELECT name, size FROM files\nWHERE size > 1000000\nORDER BY size DESC;", "dinner at 7?", "C:\\Users\\sample\\Documents\\report-final-v2.docx", "42"].map(String::from).to_vec(); }

// start or stop the listener to match the setting (called whenever the settings arrive)
pub fn sync(on: bool) {
    if DEMO.load(SeqCst) { return; }
    WANT.store(on, SeqCst);
    if on && !RUNNING.swap(true, SeqCst) { std::thread::spawn(listen); }
    if !on { let t = TID.load(SeqCst); if t != 0 { unsafe { PostThreadMessageW(t, 0x12, 0, 0); } } if let Ok(mut v) = ITEMS.lock() { v.clear(); } }
}
fn listen() {
    unsafe {
        let cls = crate::wide("STATIC");
        let h = CreateWindowExW(0, cls.as_ptr(), cls.as_ptr(), 0, 0, 0, 0, 0, -3, 0, 0, std::ptr::null()); // HWND_MESSAGE
        let mut ran = false;
        if h != 0 && AddClipboardFormatListener(h) != 0 && WANT.load(SeqCst) {
            ran = true;
            TID.store(GetCurrentThreadId(), SeqCst);
            let mut m: Msg = std::mem::zeroed();
            while GetMessageW(&mut m, 0, 0, 0) > 0 { if m.message == 0x031D { if let Some(t) = read() { add(t); } } }
            RemoveClipboardFormatListener(h);
        }
        if h != 0 { DestroyWindow(h); }
        if !ran && WANT.load(SeqCst) { std::thread::sleep(std::time::Duration::from_secs(5)); }   // (the listener couldn't start: don't retry in a tight loop)
        TID.store(0, SeqCst); RUNNING.store(false, SeqCst);
        if WANT.load(SeqCst) { sync(true); } // (switched off and on again meanwhile)
        else if let Ok(mut v) = ITEMS.lock() { v.clear(); }
    }
}
fn add(t: String) {
    if t.trim().is_empty() || !WANT.load(SeqCst) { return; }
    let Ok(mut v) = ITEMS.lock() else { return };
    v.retain(|x| *x != t); v.insert(0, t); v.truncate(MAX);
}
// another program may hold the clipboard for a moment: tried for up to 0.2s
pub fn open_clipboard() -> bool { (0..10).any(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(20)); } unsafe { OpenClipboard(0) != 0 } }) }
// the clipboard's text, unless it is marked as private or has no text (a picture)
fn read() -> Option<String> {
    unsafe {
        if !open_clipboard() { return None; }
        let mut out = None;
        let (excl, hist) = (RegisterClipboardFormatW(crate::wide("ExcludeClipboardContentFromMonitorProcessing").as_ptr()), RegisterClipboardFormatW(crate::wide("CanIncludeInClipboardHistory").as_ptr()));
        let mut skip = IsClipboardFormatAvailable(excl) != 0;
        if !skip && IsClipboardFormatAvailable(hist) != 0 {
            let d = GetClipboardData(hist);
            if d != 0 { let p = GlobalLock(d) as *const u32; if !p.is_null() { skip = *p == 0; GlobalUnlock(d); } }
        }
        if !skip && IsClipboardFormatAvailable(13) != 0 {
            let d = GetClipboardData(13);
            if d != 0 { let p = GlobalLock(d); if !p.is_null() { let (mut n, cap) = (0, GlobalSize(d) / 2); while n < 20000 && n < cap && *p.add(n) != 0 { n += 1; } if n == cap || *p.add(n) == 0 { /* (cap: a program may forget the end mark) */ out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))); } GlobalUnlock(d); } }
        }
        CloseClipboard();
        out
    }
}
// put an item back on the clipboard; false: it did not get there (another program holds the clipboard)
pub fn set_text(t: &str) -> bool {
    let u = crate::wide(t);
    unsafe {
        if !open_clipboard() { return false; }
        EmptyClipboard();
        let mut done = false;
        let h = GlobalAlloc(0x2, u.len() * 2); // GMEM_MOVEABLE
        if h != 0 { let p = GlobalLock(h) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len()); GlobalUnlock(h); done = SetClipboardData(13, h) != 0; if !done { GlobalFree(h); } } else { GlobalFree(h); } }
        CloseClipboard();
        done
    }
}
// Windows' own snipping overlay, once the search is out of the way; Win+Shift+S if the ms-screenclip: link does not start
pub fn screenshot() {
    std::thread::spawn(|| {
        use std::os::windows::process::CommandExt;
        std::thread::sleep(std::time::Duration::from_millis(350));
        // (explorer's own exit code is unreliable, 1 even when the link opened: only a failure to start it counts, and cmd's start always said yes)
        let ok = std::process::Command::new("explorer.exe").arg("ms-screenclip:").creation_flags(0x0800_0000).spawn().is_ok();
        if !ok { unsafe { for (vk, up) in [(0x5Bu8, 0u32), (0x10, 0), (0x53, 0), (0x53, 2), (0x10, 2), (0x5B, 2)] { keybd_event(vk, 0, up, 0); } } }
    });
}
