// Told by Windows the moment another program's window changes, so the tick in main.rs runs right then instead of waiting
// for its next turn. Pulled into main.rs with include!(), so everything in main.rs is in scope here and the other way round.
//
// Only ever "out of context" (flag 0): Windows posts the news to this thread; nothing of duskscape. is loaded into any other
// program, so there is nothing for an anti-cheat to find. And while Valorant runs the listeners are removed altogether
// (EVENTS_OFF, set by the tick, as for the Windows-key listener): the tick's own slow turn carries on alone.
static EVENTS_OFF: AtomicBool = AtomicBool::new(false); // Valorant is running: no listeners at all
static EVENTS_SLOW: AtomicBool = AtomicBool::new(false); // Game mode has a game up: news once a second at most (a new window in front still at once)
static BAR_SEEN: AtomicBool = AtomicBool::new(true); // one of its taskbars is on screen (the tick)
static BAR_ON: AtomicBool = AtomicBool::new(false); // duskscape.'s taskbar is switched on (set where main.rs's bar_on changes)
static EVENT_NEWS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); // not yet passed on: 1 = the front window moved, 2 = the window list changed, 4 = another window in front, 8 = only a title changed
static FRONT_HOOK: AtomicIsize = AtomicIsize::new(0); // the listener for the front window's moves (see watch_front)

#[link(name = "user32")]
extern "system" {
    fn SetWinEventHook(min: u32, max: u32, module: isize, f: unsafe extern "system" fn(isize, u32, isize, i32, i32, u32, u32), pid: u32, thread: u32, flags: u32) -> isize;
    fn UnhookWinEvent(hook: isize) -> i32;
    fn GetClipCursor(r: *mut Rect) -> i32;
}
static LAST_FG: AtomicIsize = AtomicIsize::new(0);

// The mouse leaving a game: who took the front from a fullscreen game (bar-log.txt), with what was held at that moment
// (a click or Alt+Tab is the person; nothing held is a program). Cheap: one line, only when a game loses the front.
unsafe fn note_front(now: isize) {
    let was = LAST_FG.swap(now, Relaxed);
    if was == 0 || was == now { return; }
    let mut r = Rect::default();
    if GetWindowRect(was, &mut r) == 0 { return; } // (closed)
    let mut info = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 };
    if GetMonitorInfoW(MonitorFromWindow(was, 2), &mut info) == 0 || !info.monitor.filled_by(&r) || framed_max(was) || text_of(was, true) == "Progman" || text_of(was, true) == "WorkerW" { return; }
    let exe = |h: isize| { let mut pid = 0; GetWindowThreadProcessId(h, &mut pid); exe_of(pid).map(|e| e.rsplit('\\').next().unwrap_or("").to_string()).unwrap_or_default() };
    let held: Vec<&str> = [(0x01, "left"), (0x02, "right"), (0x12, "alt"), (0x5B, "win"), (0x11, "ctrl"), (0x09, "tab")].iter().filter(|(k, _)| GetAsyncKeyState(*k) < 0).map(|(_, n)| *n).collect();
    bar_log(&format!("game lost the front: \"{}\" -> \"{}\" [{}] \"{}\" held: {}", exe(was), exe(now), text_of(now, true), text_of(now, false), if held.is_empty() { "nothing".into() } else { held.join("+") }));
}
// Run by the tick with the fullscreen game in front (0: none). The game kept the front but its mouse lock went: logged too.
fn watch_clip(game: isize, game_rect: Rect) {
    thread_local! { static WAS: std::cell::Cell<(isize, bool)> = const { std::cell::Cell::new((0, false)) }; }
    if game == 0 { WAS.set((0, false)); return; }
    let mut c = Rect::default();
    unsafe { GetClipCursor(&mut c) };
    let locked = c.l >= game_rect.l && c.t >= game_rect.t && c.r <= game_rect.r && c.b <= game_rect.b;
    let (was_game, was_locked) = WAS.get();
    if was_game == game && was_locked && !locked { bar_log(&format!("game's mouse lock released while it stayed in front (clip now {},{},{},{})", c.l, c.t, c.r, c.b)); }
    WAS.set((game, locked));
}

// Moves and resizes are listened for on the front window's own thread only: asked of every program, the mouse pointer
// and every caret would wake this thread hundreds of times a second.
unsafe fn watch_front(hwnd: isize) {
    if EVENTS_OFF.load(Relaxed) { return; } // (an event queued before the unhook must not bring a listener back while such a game runs)
    let old = FRONT_HOOK.swap(0, Relaxed);
    if old != 0 { UnhookWinEvent(old); }
    let thread = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
    if thread != 0 { FRONT_HOOK.store(SetWinEventHook(0x800B, 0x800B, 0, win_event, 0, thread, 2), Relaxed); } // 0x800B = moved or resized; 2 = not duskscape.'s own windows
}

unsafe extern "system" fn win_event(_hook: isize, event: u32, hwnd: isize, object: i32, child: i32, _thread: u32, _time: u32) {
    if object != 0 || child != 0 || hwnd == 0 { return; } // whole windows only: not their buttons, carets or the mouse pointer
    let news = match event {
        0x0003 => { note_front(hwnd); watch_front(hwnd); 4 } // another window in front
        0x800B => if hwnd == GetForegroundWindow() { 1 } else { return },
        0x800C if !BAR_ON.load(Relaxed) => return, // a title change only matters to duskscape.'s taskbar list: with the taskbar off it would wake the tick for nothing
        0x0016 | 0x0017 => 2, // minimised, or back
        // (0x4000_0000 = a window inside another window; an owner or tool window (tooltip, menu) is never in open_windows either: all return 0 once dead, so closing still passes)
        _ => if GetWindowLongPtrW(hwnd, -16) & 0x4000_0000 != 0 || GetWindow(hwnd, 4) != 0 || GetWindowLongPtrW(hwnd, -20) & 0x80 != 0 { return } else if event == 0x800C { 8 } else { 2 },
    };
    EVENT_NEWS.fetch_or(news, Relaxed);
}

// Titles go at most once a second: a download's percentage or a spinning sign in one had every window listed again 33 times a second.
// How long this news still waits, and which of it goes then; sent, titled: how long ago the last news, and the last title, went.
fn pass_on(news: u32, slow: bool, sent: Duration, titled: Duration) -> (Duration, u32) {
    let rest = Duration::from_millis(if slow && news & 4 == 0 { 1000 } else { 30 }).saturating_sub(sent);
    let title = Duration::from_secs(1).saturating_sub(titled);
    (if news == 8 { rest.max(title) } else { rest }, if news & 6 != 0 || title <= rest || news == 8 { 15 } else { 7 }) // (the list is read anyway: the titles come with it)
}
#[cfg(test)]
mod event_tests {
    #[test] fn titles_wait_their_turn() {
        let ms = std::time::Duration::from_millis; let p = super::pass_on;
        assert_eq!(p(8, false, ms(2000), ms(2000)), (ms(0), 15)); // the first one: at once
        assert_eq!(p(8, false, ms(100), ms(100)), (ms(900), 15)); // the next: a second later
        assert_eq!(p(8 | 1, false, ms(30), ms(100)), (ms(0), 7)); // a window dragged meanwhile: that goes, the title stays behind
        assert_eq!(p(8 | 2, false, ms(30), ms(100)), (ms(0), 15)); // a window opened: at once, with the title
        assert_eq!(p(4, true, ms(10), ms(0)).0, ms(20)); // in a game, another window in front still comes quickly...
        assert_eq!(p(2, true, ms(10), ms(0)).0, ms(990)); // ...and the rest once a second
    }
}
// The listeners live on a thread of their own (Windows hands the news over only while that thread reads its messages).
// It passes the news on as Msg::WinEvent at most once every 30ms: a window being dragged reports every few milliseconds.
fn event_thread(proxy: EventLoopProxy<Msg>) {
    std::thread::spawn(move || unsafe {
        let (mut hooks, mut names): (Vec<isize>, isize) = (vec![], 0);
        let (mut sent, mut titled) = (Instant::now(), Instant::now());
        let mut msg = [0usize; 6];
        loop {
            let off = EVENTS_OFF.load(Relaxed);
            if off && !hooks.is_empty() {
                for h in hooks.drain(..) { UnhookWinEvent(h); }
                let h = FRONT_HOOK.swap(0, Relaxed);
                if h != 0 { UnhookWinEvent(h); }
                EVENT_NEWS.store(0, Relaxed);
            } else if !off && hooks.is_empty() {
                // in front · minimised, restored · closed, shown, hidden · hidden by Windows itself (another desktop), or back
                for (a, b) in [(0x0003, 0x0003), (0x0016, 0x0017), (0x8001, 0x8003), (0x8017, 0x8018)] { hooks.push(SetWinEventHook(a, b, 0, win_event, 0, 0, 2)); }
                watch_front(GetForegroundWindow());
            }
            // renamed: only while a taskbar shows the names (Task Manager alone renames 50 times a second, and each one woke this thread)
            let want = !off && BAR_ON.load(Relaxed) && BAR_SEEN.load(Relaxed);
            if want && names == 0 { names = SetWinEventHook(0x800C, 0x800C, 0, win_event, 0, 0, 2); } else if !want && names != 0 { UnhookWinEvent(names); names = 0; }
            let news = EVENT_NEWS.load(Relaxed);
            let (left, what) = pass_on(news, EVENTS_SLOW.load(Relaxed), sent.elapsed(), titled.elapsed());
            if news != 0 && left.is_zero() {
                sent = Instant::now();
                let news = EVENT_NEWS.fetch_and(!what, Relaxed) & what;
                if news & 8 != 0 { titled = sent; }
                if proxy.send_event(Msg::WinEvent(news & 14 != 0)).is_err() { return; }
                continue;
            }
            // wait for news (or, with some held back, until it may go; else 500ms, to see EVENTS_OFF change), then take it in
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, if news != 0 { left.as_millis() as u32 + 1 } else { 500 }, 0x04FF); // 0x04FF = any input or message
            while PeekMessageW(&mut msg, 0, 0, 0, 1) != 0 { DispatchMessageW(&msg); }
        }
    });
}
