// Other programs' windows: the list for duskscape.'s taskbar, and bringing a newly opened program to the front.
// Pulled into main.rs with include!(), so everything in main.rs is in scope here and the other way round.

// ---- open windows, for the taskbar ----
unsafe extern "system" fn add_window(hwnd: isize, data: isize) -> i32 {
    (*(data as *mut Vec<isize>)).push(hwnd);
    1
}
struct Open { hwnd: isize, title: String, exe: String, minimised: bool }
// The same windows Alt+Tab shows: visible, has a title, not a tool window, not a hidden Store-app shell, not ours.
fn open_windows() -> Vec<Open> {
    let mut all: Vec<isize> = Vec::new();
    unsafe { EnumWindows(add_window, &mut all as *mut _ as isize) };
    let me = unsafe { GetCurrentProcessId() };
    let mut list = Vec::new();
    for hwnd in all.iter().copied() {
        unsafe {
            if IsWindowVisible(hwnd) == 0 { continue; }
            // as Alt+Tab: skip owned windows, tool windows and no-activate ones, unless the window says it is an app window
            let ex = GetWindowLongPtrW(hwnd, -20); let app = ex & 0x40000 != 0;
            if !app && (GetWindow(hwnd, 4) != 0 || ex & 0x80 != 0 || ex & 0x0800_0000 != 0) { continue; }
            let mut cloaked = 0;
            DwmGetWindowAttribute(hwnd, 14, &mut cloaked, 4);
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if cloaked != 0 || pid == me { continue; }
            let title = text_of(hwnd, false);
            if title.is_empty() || crate::hub::util::windows_10() && text_of(hwnd, true) == "Windows.UI.Core.CoreWindow" { continue; } // (on its own that is a piece of Windows, as Windows 10's "Microsoft Text Input Application": a Store app's is inside its frame)
            let mut exe = exe_of(pid).unwrap_or_default();
            if exe.to_lowercase().ends_with("\\applicationframehost.exe") { exe = store_app_exe(hwnd).unwrap_or(exe); }
            list.push(Open { hwnd, title, exe, minimised: IsIconic(hwnd) != 0 });
        }
    }
    store_app_forget(&all); // frames that are gone leave the cache
    list.sort_by_key(|w| w.hwnd); // steady order, so buttons don't jump around when you switch windows
    list
}
// A Store app (Settings, Calculator...) shows in a frame owned by ApplicationFrameHost.exe, whose plain icon is no use:
// the app itself is the frame's inner window, from another program. That inner window leaves the frame while the app is
// minimised, so what was found is kept per frame (else the button's icon would swap back and forth).
thread_local! { static SEEN: std::cell::RefCell<std::collections::HashMap<isize, String>> = Default::default(); }
fn store_app_forget(open: &[isize]) { SEEN.with(|s| s.borrow_mut().retain(|h, _| open.contains(h))); }
fn store_inner_pid(frame: isize) -> Option<u32> {
    let class = wide("Windows.UI.Core.CoreWindow");
    let mut inner = unsafe { FindWindowExW(frame, 0, class.as_ptr(), std::ptr::null()) };
    // (minimised: the app's window has left the frame and waits on its own, with the same title)
    if inner == 0 { inner = unsafe { FindWindowExW(0, 0, class.as_ptr(), wide(&text_of(frame, false)).as_ptr()) }; }
    if inner == 0 { return None; }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(inner, &mut pid) };
    Some(pid)
}
fn store_app_exe(frame: isize) -> Option<String> {
    if let Some(e) = SEEN.with(|s| s.borrow().get(&frame).cloned()) { return Some(e); }
    let pid = store_inner_pid(frame)?;
    let exe = exe_of(pid)?;
    SEEN.with(|s| { let mut s = s.borrow_mut(); if s.len() > 200 { s.clear(); } s.insert(frame, exe.clone()); });
    Some(exe)
}
// ---- bringing a newly opened program to the front (was scripts\focus.ps1) ----
// Ordinary windows a person can see, not ours. Dialogs count (a "Run as administrator" box must come forward too).
fn real_windows() -> Vec<isize> {
    let mut all: Vec<isize> = Vec::new();
    unsafe { EnumWindows(add_window, &mut all as *mut _ as isize) };
    let me = unsafe { GetCurrentProcessId() };
    all.into_iter().filter(|&h| unsafe {
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || GetWindowLongPtrW(h, -20) & 0x80 != 0 { return false; }
        let mut cloaked = 0; DwmGetWindowAttribute(h, 14, &mut cloaked, 4);
        let mut pid = 0; GetWindowThreadProcessId(h, &mut pid);
        let mut r = Rect::default(); GetWindowRect(h, &mut r);
        let class = text_of(h, true);
        cloaked == 0 && pid != me && !text_of(h, false).is_empty() && r.r - r.l > 120 && r.b - r.t > 80
            && class != "Shell_TrayWnd" && class != "Progman" && class != "WorkerW"
    }).collect()
}
// A taskbar click minimises a window only when you can see it: in front, not minimised, and nothing (a full-screen game
// left on screen) over its middle. Without the last part, a window in front but under a game was minimised by every click
// and never came up (docs\pitfalls.md, "Taskbar clicks").
fn click_minimises(in_front: bool, minimised: bool, covered: bool) -> bool { in_front && !minimised && !covered }
// Does a taskbar go down (true), show (false) or stay as it is (None)? covered: a full-screen window over its monitor; held: that game is
// only behind a click; gone: slid away; desktop, nothing: duskscape. or the desktop in front, or no window at all; under: the bar went down under
// a game whose profile is careful, which has been out of front this long. (A bar shown over a full-screen game makes the screen flash black.)
fn bar_hides(covered: bool, held: bool, gone: bool, desktop: bool, nothing: bool, under: Option<Duration>) -> Option<bool> {
    if nothing && under.is_some() { return None; }
    Some(covered || held || gone || !desktop && under.is_some_and(|t| t < Duration::from_secs(1)))
}
// Does this turn of the loop look at the other windows? Always when something asks for it; else only once the last look is `every` old (main.rs)
fn look_now(asked: bool, since: Duration, every: Duration) -> bool { asked || since >= every }
#[cfg(test)]
mod click_tests {
    #[test] fn a_maximised_program_is_no_fullscreen_game() { // Chrome, Malwarebytes (a title bar of its own); a borderless game
        assert!(super::framed(0x15C7_0000) && super::framed(0x170F_0000) && !super::framed(0x9400_0000) && !super::framed(0x9600_0000));
    }
    #[test] fn a_drawn_frame_alone_does_not_look_at_the_windows() {
        let ms = std::time::Duration::from_millis;
        assert!(!super::look_now(false, ms(8), ms(450)) && super::look_now(true, ms(0), ms(450)) && super::look_now(false, ms(450), ms(450)));
    }
    #[test] fn a_bar_never_shows_over_a_game() {
        let (now, later) = (Some(std::time::Duration::ZERO), Some(std::time::Duration::from_secs(1)));
        let hides = super::bar_hides;
        assert_eq!(hides(true, false, false, false, false, None), Some(true)); // a game in front
        assert_eq!(hides(false, true, false, true, false, None), Some(true)); // still on screen behind a click
        assert_eq!(hides(false, false, false, true, false, now), Some(false)); // the search over it (duskscape. in front, the game not counted as covering)
        assert_eq!(hides(false, false, false, false, true, now), None); // no window in front, mid-switch: left alone
        assert_eq!(hides(false, false, true, true, false, None), Some(true)); // slid away
        assert_eq!((hides(false, false, false, false, false, now), hides(false, false, false, false, false, later)), (Some(true), Some(false))); // another window after a careful game: a second later
    }
    #[test] fn game_modes_list_is_read_back() {
        let game = |pid| (pid == 7).then(|| r"C:\g.exe".to_string());
        assert_eq!(super::game_left("7\nC:\\g.exe\nC:\\a.exe\nC:\\b.exe", game), Some((7, vec![r"C:\a.exe".into(), r"C:\b.exe".into()])));
        assert_eq!(super::game_left("8\nC:\\g.exe\nC:\\a.exe", game).unwrap().0, u32::MAX); // the game has ended
        assert_eq!(super::game_left("7\nC:\\old.exe\nC:\\a.exe", game).unwrap().0, u32::MAX); // another program has its number now
        assert!(super::game_left("", game).is_none() && super::game_left("x", game).is_none());
    }
    #[test] fn a_covered_window_comes_up() {
        assert!(super::click_minimises(true, false, false)); // the one you see: a second click puts it away, as Windows does
        assert!(!super::click_minimises(true, false, true)); // in front but under a game: brought up, never minimised
        assert!(!super::click_minimises(true, true, false) && !super::click_minimises(false, false, false));
    }
    #[test]
    fn the_window_used_last() {
        assert_eq!(super::last_used(&[(1, true), (2, false), (3, false)]), Some(2)); // a minimised one sits at the back, whatever the list says
        assert_eq!(super::last_used(&[(1, true), (2, true)]), Some(2)); // all minimised: the one minimised last
        assert_eq!(super::last_used(&[]), None);
    }
}
// Of these windows, the one you used last: EnumWindows goes front to back, but a window minimised goes to the very back,
// so the first one not minimised; all minimised: the last one (minimised last)
fn top_of(list: &[isize]) -> Option<isize> {
    let mut all: Vec<isize> = Vec::new();
    unsafe { EnumWindows(add_window, &mut all as *mut _ as isize) };
    last_used(&all.into_iter().filter(|h| list.contains(h)).map(|h| (h, unsafe { IsIconic(h) } != 0)).collect::<Vec<_>>())
}
// (front to back, and whether each is minimised)
fn last_used(order: &[(isize, bool)]) -> Option<isize> { order.iter().find(|w| !w.1).or(order.last()).map(|w| w.0) }
// What is on top at the middle of this window, if not the window itself: a full-screen game left on screen, which stays over it
unsafe fn covered_by(hwnd: isize, screens: &[Screen]) -> Option<isize> {
    let mut r = Rect::default(); GetWindowRect(hwnd, &mut r); let t = GetAncestor(WindowFromPoint(Point { x: (r.l + r.r) / 2, y: (r.t + r.b) / 2 }), 2); let mut pid = 0; GetWindowThreadProcessId(t, &mut pid);
    let c = text_of(t, true); (t != 0 && t != hwnd && GetAncestor(t, 3) != hwnd && pid != GetCurrentProcessId() && c != "Progman" && c != "WorkerW" && !framed_max(t) && screens.iter().any(|s| { let mut tr = Rect::default(); GetWindowRect(t, &mut tr); s.full.filled_by(&tr) })).then_some(t)
}
// Other programs' windows lie over all of this area (several side by side, or with a backdrop or nothing in front): looked at in 5 x 5 places.
// See-through ones (0x80000, layered) don't count: then something of Home may still show. duskscape.'s own small ones (a preview, a menu) do, or a hover on the bar was "coming back" to Home.
// shortcut: a gap between windows that misses all 25 places counts as covered (Home stands still in it); add places if anyone sees that
fn all_covered(r: &Rect, home: isize) -> bool {
    let mut last = 0; // (nearly always one window under all the dots: looked into once)
    (0..25).all(|i| unsafe {
        let t = GetAncestor(WindowFromPoint(Point { x: r.l + 8 + (r.r - r.l - 17) * (i % 5) / 4, y: r.t + 8 + (r.b - r.t - 17) * (i / 5) / 4 }), 2);
        if t != 0 && t == last { return true; } // (it covered the dot before)
        last = t; let mut pid = 0; GetWindowThreadProcessId(t, &mut pid); let c = text_of(t, true);
        if pid == GetCurrentProcessId() { t != home } else { t != 0 && c != "Progman" && c != "WorkerW" && GetWindowLongPtrW(t, -20) & 0x80000 == 0 }
    })
}
// Five dots of the screen along the row y, evenly spread from l to r. The row is copied once and the dots read from the copy:
// each one read from the screen itself waited for Windows, ~20ms for the five, on the thread that draws everything
unsafe fn dots_at(w: &Rect) -> Vec<u32> {
    let (x, y, cx, cy) = match edge() { 1 => (w.l, w.t + 1, w.r - w.l, 1), 2 => (w.l + 1, w.t, 1, w.b - w.t), 3 => (w.r - 2, w.t, 1, w.b - w.t), _ => (w.l, w.b - 2, w.r - w.l, 1) };
    let screen = GetDC(0);
    let (dc, bmp) = (CreateCompatibleDC(screen), CreateCompatibleBitmap(screen, cx, cy));
    let old = SelectObject(dc, bmp);
    let ok = BitBlt(dc, 0, 0, cx, cy, screen, x, y, 0x00CC_0020) != 0; // SRCCOPY
    let dots = (1..=5).filter(|_| ok).map(|i| GetPixel(dc, (cx - 1) * i / 6, (cy - 1) * i / 6)).filter(|&c| c != 0xFFFF_FFFF).collect();
    SelectObject(dc, old); DeleteObject(bmp); DeleteDC(dc); ReleaseDC(0, screen);
    dots
}
// Does this program answer within 0.3s? (IsHungAppWindow says no only after 5s of silence.) Asked before anything that waits for it: that froze duskscape. too
fn answers(h: isize) -> bool { let mut r = 0isize; unsafe { SendMessageTimeoutW(h, 0, 0, 0, 2, 300, &mut r) != 0 } } // 0: a message that does nothing; 2: gives up at once on one known to hang
// a window of a program run as administrator (or gone): Windows keeps the rest of duskscape.'s questions, and its keys, from it
fn above_us(h: isize) -> bool { unsafe { let mut pid = 0; GetWindowThreadProcessId(h, &mut pid); let p = OpenProcess(0x0400, 0, pid); if p != 0 { CloseHandle(p); } p == 0 } } // 0x0400: PROCESS_QUERY_INFORMATION, refused for those
// a minimised window opened again; one that does not answer is asked, not waited for
fn restore(h: isize) { unsafe { if answers(h) { ShowWindow(h, 9); } else { ShowWindowAsync(h, 9); } } }
// Windows only lets the program you last used put a window in front; borrowing that program's input does it,
// and if that is still refused, a tap of Alt unlocks it.
fn bring_to_front(h: isize) {
    unsafe {
        let mut pid = 0;
        let me = GetCurrentThreadId();
        let front = GetForegroundWindow();
        if front == h { SetWindowPos(h, 0, 0, 0, 0, 0, 0x4003); return; } // 0x4003: to the top as it is, not waiting for it
        let fg = if answers(front) { GetWindowThreadProcessId(front, &mut pid) } else { 0 }; // (joined to a program that hangs, duskscape. would hang with it)
        if fg != 0 { AttachThreadInput(me, fg, 1); }
        SetWindowPos(h, 0, 0, 0, 0, 0, 0x4003); SetForegroundWindow(h);
        if fg != 0 { AttachThreadInput(me, fg, 0); }
        if GetForegroundWindow() != h { keybd_event(0x12, 0, 0, 0); keybd_event(0x12, 0, 2, 0); SetForegroundWindow(h); }
    }
}
// The program file a process was started from ("C:\...\Spotify.exe").
fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(0x1000, 0, pid); // 0x1000 = just enough access to ask for the file name
        if process == 0 { return None; }
        let mut buf = [0u16; 520];
        let mut size = 520u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut size) != 0;
        CloseHandle(process);
        ok.then(|| String::from_utf16_lossy(&buf[..size as usize]))
    }
}
// Opens again what Game mode closed; not one that has a window already (you opened it yourself meanwhile, or it never went)
fn reopen(list: Vec<String>) {
    if list.is_empty() { return; }
    let open = open_windows();
    for exe in list.into_iter().filter(|e| !open.iter().any(|w| w.exe == *e)) {
        let dir = std::path::Path::new(&exe).parent().map(|d| d.to_path_buf());
        let mut c = std::process::Command::new(&exe);
        if let Some(d) = dir { c.current_dir(d); }
        // (a Store app's exe under WindowsApps often refuses a direct start: then its alias of the same name, which Windows keeps for it in %LOCALAPPDATA%\Microsoft\WindowsApps)
        if let (Err(_), Some(name), Ok(la)) = (c.spawn(), std::path::Path::new(&exe).file_name(), std::env::var("LOCALAPPDATA")) { let _ = std::process::Command::new(std::path::Path::new(&la).join("Microsoft\\WindowsApps").join(name)).spawn(); }
    }
}
// Game mode's list as data\game-closed.txt keeps it (the game's process number, its program, then what was closed), read back when
// duskscape. starts: a number that is gone, or another program's by now, becomes one that never runs, so the programs open at once
fn game_left(text: &str, exe_of: impl Fn(u32) -> Option<String>) -> Option<(u32, Vec<String>)> {
    let mut l = text.lines();
    let (pid, game) = (l.next()?.parse().ok()?, l.next()?);
    Some((if exe_of(pid).as_deref() == Some(game) { pid } else { u32::MAX }, l.map(String::from).collect()))
}
// Is that process still running? (0x1000 = ask only; exit code 259 = STILL_ACTIVE)
fn pid_alive(pid: u32) -> bool {
    #[link(name = "kernel32")] extern "system" { fn GetExitCodeProcess(process: isize, code: *mut u32) -> i32; }
    unsafe {
        let p = OpenProcess(0x1000, 0, pid);
        if p == 0 { return false; }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(p, &mut code) != 0 && code == 259;
        CloseHandle(p);
        ok
    }
}

fn json_text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003c"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

