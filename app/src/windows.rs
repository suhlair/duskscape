// duskscape.'s own windows: their layout rules, placing them, and handing memory back.
// Pulled into main.rs with include!(), so everything in main.rs is in scope here and the other way round.

const DISPLAY_STATE: windows::core::GUID = windows::core::GUID::from_u128(0x2b84c20e_ad23_4ddf_93db_05ffbd7efca5); // GUID_SESSION_DISPLAY_STATUS: are the screens duskscape. is seen on lit? (this session's: over Remote Desktop the PC's own may be off)
// "layered": may be see-through, spot by spot (the taskbar that hides: gfx.rs `hand_over`). UNLAYER: the window that may stop being so just now (window_rules keeps it otherwise)
static UNLAYER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
pub fn layered(hwnd: isize, on: bool) { unsafe {
    let ex = GetWindowLongPtrW(hwnd, -20); if (ex & 0x0008_0000 != 0) == on { return; }
    UNLAYER.store(if on { 0 } else { hwnd }, Relaxed); SetWindowLongPtrW(hwnd, -20, ex ^ 0x0008_0000); UNLAYER.store(0, Relaxed);
} }
// Runs for window-layout messages. data: 0 = main window (kept at the back while PINNED), 1 = backdrop (always at
// the back), 2 = taskbar (left on top). All three get "the drawing area is the whole window".
unsafe extern "system" fn window_rules(hwnd: isize, msg: u32, w: usize, l: isize, _id: usize, data: usize) -> isize {
    const WM_WINDOWPOSCHANGING: u32 = 0x0046;
    const WM_NCCALCSIZE: u32 = 0x0083;
    const WM_STYLECHANGING: u32 = 0x007C;
    const WM_NCACTIVATE: u32 = 0x0086;
    if msg == WM_NCCALCSIZE {
        return 0; // no title bar or border strip around the drawing, whichever way Windows asks
    }
    if msg == WM_STYLECHANGING && w as i32 == -16 {
        // tao puts back a title bar and resize border now and then (it keeps them on borderless windows): refuse,
        // or Windows draws an old-style "duskscape. bar 0" title bar over the taskbar
        let s = &mut *(l as *mut [u32; 2]); // STYLESTRUCT: old style, new style
        s[1] = (s[1] & !(0x00C0_0000 | 0x0004_0000 | 0x0002_0000 | 0x0001_0000)) | 0x8000_0000; // no caption, sizing frame, min/max boxes; popup
        // ...and a style change never shows or hides a window: duskscape. hides some windows itself (the main screen until it
        // is ready, a bar under a game), and tao, not knowing, would otherwise put them back on screen when it restyles them
        s[1] = (s[1] & !0x1000_0000) | (s[0] & 0x1000_0000);
    }
    if msg == WM_STYLECHANGING && w as i32 == -20 && data >= 2 {
        // tao also rewrites the extended style, dropping "never takes focus | not in Alt+Tab | on top" from the taskbar and
        // preview strip: then a click makes the bar the active window and Windows paints a title bar on it
        let s = &mut *(l as *mut [u32; 2]);
        s[1] |= 0x0800_0000 | 0x80 | 0x8 | if UNLAYER.load(Relaxed) == hwnd { 0 } else { s[0] & 0x0008_0000 }; // (and the preview strip stays "layered", for its fade, and the taskbar that hides, `layered`)
    }
    if msg == 0x0021 && data >= 2 { return 3; } // WM_MOUSEACTIVATE > MA_NOACTIVATE: with Home in front, "never takes focus" alone still let a press put a menu in front, and it shut (npop.rs tick) before the click counted
    if msg == 0x0218 && w == 0x8013 && l != 0 { // WM_POWERBROADCAST, a power setting changed: its GUID, a length, then the value (0 = screens off, 1 on, 2 dimmed)
        if data == 0 && *(l as *const windows::core::GUID) == DISPLAY_STATE { SCREEN_OFF.store(*(l as *const u8).add(20) == 0, Relaxed); }
    }
    if msg == 0x02E0 { // WM_DPICHANGED (moved to a monitor of another zoom level, or its zoom changed): duskscape. has already sized the window in real pixels, so it keeps its place, not Windows' stretched one
        let mut r = Rect::default();
        if GetWindowRect(hwnd, &mut r) != 0 { return DefSubclassProc(hwnd, msg, w, &r as *const Rect as isize); }
    }
    if msg == WM_NCACTIVATE {
        return DefSubclassProc(hwnd, msg, w, -1); // lParam -1: Windows notes the change but never paints a title bar for it
    }
    if msg == WM_WINDOWPOSCHANGING && ((data == 1 && hwnd != RAISED.load(Relaxed)) || (data == 0 && PINNED.load(Relaxed))) {
        let pos = &mut *(l as *mut WindowPos);
        pos.after = HWND_BOTTOM;
        pos.flags &= !0x0004; // clear "don't change the stacking order"
    }
    DefSubclassProc(hwnd, msg, w, l)
}

// Hands the memory pages duskscape. is not using right now back to Windows, so a game or another app can have
// them (if duskscape. needs one again, it comes back from Windows' standby list, near instantly).
pub fn trim_memory() { trim_over(0); }
// From the top of this window to the bottom of its monitor, in CSS pixels (at least h): the whole screen below it, the
// taskbar's strip included. Home, the taskbar and the backdrops measure the album glow over this, so they line up.
pub fn to_screen_end(hwnd: isize, k: f32, h: f32) -> f32 {
    unsafe {
        let mut info = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 };
        let mut me = Rect::default();
        GetWindowRect(hwnd, &mut me);
        if GetMonitorInfoW(MonitorFromWindow(hwnd, 2), &mut info) != 0 && info.monitor.b > me.t { (info.monitor.b - me.t) as f32 / k } else { h }
    }.max(h)
}
// The programs running, by file name, for the game profiles' check twice a second. A full list each time (below, 5 to 8
// ms with a few hundred programs) was nearly all of duskscape.'s processor use at rest. Now: the process IDs only (fast), a
// name read only for an ID not seen before, and one full list only when a new one's name can't be read (a protected game),
// so none is missed. Not for one that was just ending: with programs starting and stopping, those had 1700 pages of memory fetched every few seconds.
pub fn running_names<T>(see: impl FnOnce(&std::collections::HashMap<u32, String>) -> T) -> T {
    thread_local! { static SEEN: std::cell::RefCell<std::collections::HashMap<u32, String>> = Default::default(); }
    #[link(name = "psapi")] extern "system" { fn EnumProcesses(ids: *mut u32, bytes: u32, used: *mut u32) -> i32; }
    let mut ids = vec![0u32; 4096];
    let mut used = 0u32;
    if unsafe { EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut used) } == 0 { return see(&processes().into_iter().collect()); }
    ids.truncate(used as usize / 4);
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        let now: std::collections::HashSet<u32> = ids.iter().copied().collect();
        s.retain(|pid, _| now.contains(pid)); // (gone: forgotten, so a reused ID is read again)
        let mut unread = false;
        for &pid in &ids { if !s.contains_key(&pid) { match exe_of(pid) { Some(p) => { s.insert(pid, p.rsplit('\\').next().unwrap_or("").to_lowercase()); } None => unread |= !ended(pid) } } }
        if unread {
            for (pid, exe) in processes() { if now.contains(&pid) { s.insert(pid, exe); } }
            for &pid in &ids { s.entry(pid).or_default(); } // (not in the list either: nameless, not asked again)
        }
        see(&s)
    })
}
// has this program ended (or is it ending: Windows still lists it for a moment, but no longer says its name)? One that can't be asked counts as running
fn ended(pid: u32) -> bool {
    extern "system" { fn GetExitCodeProcess(h: isize, code: *mut u32) -> i32; }
    unsafe {
        let h = OpenProcess(0x1000, 0, pid); // (as exe_of)
        if h == 0 { return pid != 0 && std::io::Error::last_os_error().raw_os_error() == Some(87); } // 87: no such program
        let mut code = 259; let ok = GetExitCodeProcess(h, &mut code) != 0; CloseHandle(h);
        ok && code != 259 // 259: still running
    }
}
pub fn processes() -> Vec<(u32, String)> { process_tree().into_iter().map(|p| (p.0, p.2)).collect() }
// ...and which program started each: (its number, its starter's, its name). Not number 0: that is the processor doing nothing
pub fn process_tree() -> Vec<(u32, u32, String)> { hub::system::all_running().into_iter().filter(|p| p.id != 0).map(|p| (p.id, p.parent, p.exe.to_lowercase())).collect() }
// The minute's check: is this much RAM (MB) a spike to hand back? Only once per rise: what is there again a minute after a trim is really in use, and trimming
// that every minute made duskscape. fetch it all back each time, a hitch in the next page change ("sometimes laggy", with a video background).
pub fn spike(mb: usize, usual: &mut usize, trimmed: &mut bool) -> bool {
    if std::mem::take(trimmed) { *usual = mb; return false; }
    if mb > 60.max(*usual * 13 / 10) { *trimmed = true; return true; }
    *usual = (*usual).min(mb); false
}
#[test]
fn a_spike_is_trimmed_once() {
    let (mut usual, mut trimmed) = (0, false);
    let got: Vec<bool> = [50, 90, 85, 88, 90, 130, 90, 50, 70].map(|mb| spike(mb, &mut usual, &mut trimmed)).into();
    assert_eq!(got, [false, true, false, false, false, true, false, false, true]);
}
// The same every 5s for graphics memory: 4 MB over the usual, what is unused goes back. Twice at most (at the first look it can be too fresh to go): what is still there then is in use, and is the new usual
pub fn grown(mb: f64, usual: &mut f64, tries: &mut u8) -> bool {
    if mb <= *usual + 4.0 { *usual = usual.min(mb); *tries = 0; return false; }
    if *tries < 2 { *tries += 1; return true; }
    *usual = mb; *tries = 0; false
}
#[test]
fn grown_graphics_memory_goes_back_twice_at_most() {
    let (mut usual, mut tries) = (100.0, 0);
    let got: Vec<bool> = [101.0, 108.0, 108.0, 100.0, 120.0, 120.0, 120.0, 120.0, 128.0, 120.0, 90.0, 98.0].map(|mb| grown(mb, &mut usual, &mut tries)).into();
    assert_eq!(got, [false, true, true, false, true, true, false, false, true, false, false, true]);
}
// Hands memory back when duskscape. is using more than `mb` MB of RAM right now (0: whatever it uses); gives how many MB it was
pub fn trim_over(mb: usize) -> usize {
    #[link(name = "kernel32")]
    extern "system" {
        fn K32EmptyWorkingSet(h: isize) -> i32;
        fn K32GetProcessMemoryInfo(h: isize, c: *mut [usize; 9], cb: u32) -> i32;
    }
    unsafe {
        {
            let h = OpenProcess(0x0100 | 0x0400 | 0x0010, 0, GetCurrentProcessId()); // set quota, query, read (its memory counters)
            if h == 0 { return 0; }
            // PROCESS_MEMORY_COUNTERS: cb + page faults (two u32 = one usize here), peak working set, working set, ...
            let mut c = [0usize; 9]; c[0] = 72; // (cb = 72, the struct's size on 64-bit; the page-fault count shares that usize)
            let got = K32GetProcessMemoryInfo(h, &mut c, 72) != 0;
            if mb == 0 || got && c[2] >> 20 > mb { K32EmptyWorkingSet(h); }
            CloseHandle(h);
            c[2] >> 20
        }
    }
}

fn place(hwnd: isize, r: Rect, kind: Kind) {
    unsafe {
        // Plain "popup" style = no title bar and no resize border at all, so the drawing fills the window edge to edge.
        SetWindowLongPtrW(hwnd, -16, 0x8000_0000u32 as isize | 0x0200_0000 | 0x1000_0000); // popup | clip children | visible
        let on_top = kind == Kind::Bar || kind == Kind::Preview;
        if on_top {
            // never takes focus (so the window you were in stays "the one in front") | not in Alt+Tab | on top
            SetWindowLongPtrW(hwnd, -20, 0x0800_0000 | 0x80 | 0x8);
        }
        let layer = if on_top { HWND_TOPMOST } else { HWND_BOTTOM };
        SetWindowPos(hwnd, layer, r.l, r.t, r.r - r.l, r.b - r.t, 0x0010 | 0x0020); // don't take focus | redo the frame
    }
}

#[test] fn running_names_sees_itself() { let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase(); for _ in 0..2 { assert!(running_names(|n| n.get(&std::process::id()) == Some(&me))); } } // (twice: the second from what it remembered)
#[test] fn an_ended_program_is_told_from_one_that_runs() {
    use std::os::windows::process::CommandExt; // (hidden: no black window during the tests)
    let mut c = std::process::Command::new("cmd").args(["/c", "pause"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).creation_flags(0x0800_0000).spawn().unwrap();
    assert!(!ended(c.id()) && !ended(std::process::id()) && !ended(4)); c.kill().unwrap(); c.wait().unwrap(); assert!(ended(c.id())); // (4: Windows itself, may not be asked)
    assert!(process_tree().iter().any(|p| p.0 == std::process::id() && p.2 == std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase()));
}
