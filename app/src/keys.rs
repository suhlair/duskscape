// The Windows-key listener: a tap opens duskscape.'s search, Windows+something still works.
// Pulled into main.rs with include!(), so everything in main.rs is in scope here and the other way round.

// Sees every key press on the PC (only while duskscape. is running). A tap of the Windows key on its own opens
// duskscape.'s search; Windows+something (Win+D, Win+Shift+S ...) still works.
//
// How: the Windows key going down is kept from Windows altogether (returning 1 swallows a key). If another key
// follows while it is held, we replay "Windows key down" and then that key ourselves, in that order, so the combo
// arrives exactly as typed. If the Windows key comes back up with nothing in between, Windows never knew it was
// pressed, so the Start menu cannot open, and we open duskscape.'s search instead.
// (An earlier version let the key through and tried to cancel the Start menu afterwards; that sometimes lost the race.)
static WIN_VK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0x5B); // which Windows key (left 0x5B or right 0x5C) started the press: the combo replays that one
// The decision part, with no Windows calls so it can be tested: what the hook knows, one key in, what to do out.
#[derive(Clone, Copy, Default)]
struct WinSt { held: bool, sent: bool, vk: u8, ctrl: bool, alt: bool, time: u64 }
#[derive(Debug, PartialEq)]
enum WinAct { Key(u8, u8, u32), Peek, Search, Lock } // Key(vk, scan, flags): keybd_event, flags 0 = down, 2 = up
// Returns (what to do in order, true = swallow the key, false = let it through). `q(vk)` = that key is really down now.
fn win_step(st: &mut WinSt, vk: u32, scan: u32, ext: bool, down: bool, now: u64, q: &dyn Fn(i32) -> bool) -> (Vec<WinAct>, bool) {
    let mut a = vec![];
    // Safety: if we never saw the key come back up (locking the PC with Win+L does that), don't stay stuck
    // believing it is held. A held key repeats several times a second, so 3 quiet seconds means it is up.
    if st.held && now.saturating_sub(st.time) > 3000 && !q(0x5B) && !q(0x5C) { // (a Win key still really held after a combo is left alone)
        st.held = false;
        if std::mem::replace(&mut st.sent, false) { a.push(WinAct::Key(st.vk, 0, 2)); }
    }
    if vk == 0x5B || vk == 0x5C {
        st.time = now;
        if down {
            if !std::mem::replace(&mut st.held, true) { st.sent = false; st.vk = vk as u8; st.ctrl = q(0x11); st.alt = q(0x12); }
            return (a, true); // also swallows the repeats while it is held
        }
        if !std::mem::replace(&mut st.held, false) { return (a, false); } // its press never came by here (Windows skips a listener now and then), so Windows saw it: let it see the key come up, or it stays down
        if std::mem::replace(&mut st.sent, false) { return (a, false); } // it was a combo: Windows saw the key go down, so let it see it come up
        // Ctrl + Windows tapped: Windows' own Start menu, on purpose. (Sent as Ctrl+Esc while Ctrl is still held,
        // Windows' other Start-menu key, or else as a fresh Windows-key tap. Both are marked as ours, so this
        // listener lets them through.)
        // Alt + Windows tapped: Windows' own Start menu AND Windows' own taskbar (duskscape.'s steps aside while you use them).
        // Alt is let go first (Alt+Windows means nothing to Windows), then a fresh Windows-key tap, marked as ours.
        if std::mem::replace(&mut st.alt, false) {
            a.extend([WinAct::Peek, WinAct::Key(0x12, 0, 2), WinAct::Key(0x5B, 0, 0), WinAct::Key(0x5B, 0, 2)]);
            return (a, true);
        }
        if std::mem::replace(&mut st.ctrl, false) {
            if q(0x11) { a.extend([WinAct::Key(0x1B, 0, 0), WinAct::Key(0x1B, 0, 2)]); } else { a.extend([WinAct::Key(0x5B, 0, 0), WinAct::Key(0x5B, 0, 2)]); }
            return (a, true);
        }
        a.push(WinAct::Search);
        return (a, true);
    } else if down && st.held && vk == 0x4C && !std::mem::replace(&mut st.sent, true) {
        a.push(WinAct::Lock); return (a, true); // Win+L: Windows ignores a replayed Win+L, so the PC is locked directly
    } else if down && st.held && !std::mem::replace(&mut st.sent, true) {
        a.extend([WinAct::Key(st.vk, 0, 0), WinAct::Key(vk as u8, scan as u8, ext as u32)]); // the real press is replaced by the replayed pair (arrow keys and friends need the extended flag kept)
        return (a, true);
    }
    (a, false)
}
unsafe extern "system" fn key_hook(code: i32, w: usize, l: isize) -> isize {
    if code >= 0 && WINKEY.load(Relaxed) {
        let key = &*(l as *const KeyInfo);
        let injected = key.flags & 0x10 != 0;
        let down = w == 0x0100 || w == 0x0104;
        HOOK_SEEN.store(GetTickCount64(), Relaxed); HOOK_LATE.fetch_max(((GetTickCount64() as u32).wrapping_sub(key.time) as i32).max(0) as u32, Relaxed);
        if !injected {
            let mut st = WinSt { held: WIN_HELD.load(Relaxed), sent: WIN_SENT.load(Relaxed), vk: WIN_VK.load(Relaxed), ctrl: WIN_CTRL.load(Relaxed), alt: WIN_ALT.load(Relaxed), time: WIN_TIME.load(Relaxed) };
            let (acts, swallow) = win_step(&mut st, key.vk, key.scan, key.flags & 0x01 != 0, down, GetTickCount64(), &|vk| GetAsyncKeyState(vk) < 0);
            WIN_HELD.store(st.held, Relaxed); WIN_SENT.store(st.sent, Relaxed); WIN_VK.store(st.vk, Relaxed); WIN_CTRL.store(st.ctrl, Relaxed); WIN_ALT.store(st.alt, Relaxed); WIN_TIME.store(st.time, Relaxed);
            if down && key.vk == 0x1B && GetAsyncKeyState(0x11) < 0 || acts.iter().any(|a| matches!(a, WinAct::Peek | WinAct::Key(_, _, 0))) { START_ASKED.store(GetTickCount64(), Relaxed); }
            for a in acts {
                match a {
                    WinAct::Key(v, s, f) => keybd_event(v, s, f, 0),
                    WinAct::Peek => { if let Some(p) = KEY_PROXY.get() { if let Ok(p) = p.lock() { let _ = p.send_event(Msg::Peek); } } }
                    WinAct::Lock => { LockWorkStation(); }
                    WinAct::Search => { if let Some(p) = KEY_PROXY.get() { if let Ok(p) = p.lock() { let _ = p.send_event(Msg::WinKey); } } }
                }
            }
            if swallow { return 1; }
        }
    }
    CallNextHookEx(0, code, w, l)
}

#[cfg(test)]
mod key_tests {
    use super::*;
    const W: u32 = 0x5B;
    fn none(_: i32) -> bool { false }
    fn st() -> WinSt { WinSt { vk: 0x5B, ..Default::default() } }
    #[test] fn win_l_locks() {
        let mut s = st();
        win_step(&mut s, W, 0, false, true, 100, &none);
        assert_eq!(win_step(&mut s, 0x4C, 38, false, true, 150, &none), (vec![WinAct::Lock], true));
        assert!(!win_step(&mut s, W, 0, false, false, 200, &none).1); // the Win key coming up goes to Windows: no Start menu, no search
    }
    #[test] fn win_d_is_a_combo_not_search() {
        let mut s = st();
        assert_eq!(win_step(&mut s, W, 0, false, true, 100, &none), (vec![], true));
        assert_eq!(win_step(&mut s, 0x44, 32, false, true, 150, &none), (vec![WinAct::Key(0x5B, 0, 0), WinAct::Key(0x44, 32, 0)], true));
        let (a, swallow) = win_step(&mut s, W, 0, false, false, 200, &none);
        assert!(a.is_empty() && !swallow); // let Windows see the Win key come up
    }
    #[test] fn win_tap_opens_search() {
        let mut s = st();
        win_step(&mut s, W, 0, false, true, 100, &none);
        assert_eq!(win_step(&mut s, W, 0, false, false, 120, &none), (vec![WinAct::Search], true));
    }
    #[test] fn a_release_without_its_press_goes_to_windows() { assert_eq!(win_step(&mut st(), W, 0, false, false, 120, &none), (vec![], false)); }
    #[test] fn ctrl_win_tap_is_ctrl_esc() {
        let mut s = st();
        win_step(&mut s, W, 0, false, true, 100, &|v| v == 0x11); // Ctrl held when Win went down
        assert_eq!(win_step(&mut s, W, 0, false, false, 120, &|v| v == 0x11).0, vec![WinAct::Key(0x1B, 0, 0), WinAct::Key(0x1B, 0, 2)]);
        let mut s = st(); // Ctrl already let go: a fresh Win tap
        win_step(&mut s, W, 0, false, true, 100, &|v| v == 0x11);
        assert_eq!(win_step(&mut s, W, 0, false, false, 120, &none).0, vec![WinAct::Key(0x5B, 0, 0), WinAct::Key(0x5B, 0, 2)]);
    }
    #[test] fn stale_held_resets() {
        let mut s = st();
        win_step(&mut s, W, 0, false, true, 100, &none);
        // 3+ s later, Win not really held: a plain key passes, and the old press is forgotten
        assert_eq!(win_step(&mut s, 0x41, 30, false, true, 3200, &none), (vec![], false));
        assert!(!s.held);
        // a combo had been sent: the stale reset lets Windows see the key come up
        let mut s = st();
        win_step(&mut s, W, 0, false, true, 100, &none); win_step(&mut s, 0x44, 32, false, true, 150, &none);
        assert_eq!(win_step(&mut s, 0x41, 30, false, true, 3300, &none), (vec![WinAct::Key(0x5B, 0, 2)], false));
    }
}

// The Windows-key listener runs on a thread that does nothing else. Windows skips (and after a few misses silently
// removes) a listener that takes too long to answer, and the window thread is sometimes busy for a moment (listing
// windows, drawing pages); each miss let the key through to the Start menu. Here it always answers at once. It is
// also re-installed every 5 seconds (it was 30: four presses in a row went to Windows' search meanwhile), in case Windows dropped it anyway.
fn key_thread() {
    std::thread::spawn(|| unsafe {
        // a game keeping the processor busy left this thread waiting its turn past Windows' deadline, and the key went to
        // Windows' own search (bar-log: SearchHost in front, then duskscape.'s search 3s later). It sleeps between keys, so the priority costs nothing.
        SetThreadPriority(GetCurrentThread(), 15); // 15 = time critical
        let mut hook: isize = 0;
        let mut since = Instant::now();
        let mut msg = [0usize; 6];
        let (mut hot, mut tried) = (0, Instant::now()); // the search key as it was last asked for (Windows itself listens for it: nothing runs until it is pressed)
        let tell = |m: Msg| if let Some(p) = KEY_PROXY.get() { if let Ok(p) = p.lock() { let _ = p.send_event(m); } };
        loop {
            let key = HOTKEY_WANTED.load(Relaxed);
            if key != hot || key != 0 && HOTKEY_TAKEN.load(Relaxed) && tried.elapsed() > Duration::from_secs(5) { // (another program had it: asked again, it may have closed)
                if hot != 0 { UnregisterHotKey(0, 1); }
                (hot, tried) = (key, Instant::now());
                let taken = key != 0 && RegisterHotKey(0, 1, 0x4000 | key >> 16, key & 0xFFFF) == 0; // 0x4000 = no repeats
                if HOTKEY_TAKEN.swap(taken, Relaxed) != taken { tell(Msg::Repaint); } // (Settings says so under the row)
            }
            let want = HOOK_WANTED.load(Relaxed);
            if want && (hook == 0 || HOOK_RENEW.swap(false, Relaxed) || since.elapsed() > Duration::from_secs(5)) {
                let new = SetWindowsHookExW(13, key_hook, GetModuleHandleW(std::ptr::null()), 0); // 13 = low-level keyboard
                if new != 0 { if hook != 0 { UnhookWindowsHookEx(hook); } hook = new; } // (the new one first, then the old: no moment without a listener; a failed install keeps the old)
                since = Instant::now();
            } else if !want && hook != 0 {
                UnhookWindowsHookEx(hook);
                hook = 0;
                WIN_HELD.store(false, Relaxed);
                if WIN_SENT.swap(false, Relaxed) { keybd_event(WIN_VK.load(Relaxed), 0, 2, 0); }
            }
            // the listener only runs while this thread is handling its messages: wait for some (or 100ms), then handle them
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, if hook == 0 && !want { 1000 } else { 100 }, 0x04FF); // 0x04FF = any input or message
            while PeekMessageW(&mut msg, 0, 0, 0, 1) != 0 { if msg[1] as u32 == 0x0312 { tell(Msg::Search); } else { DispatchMessageW(&msg); } } // 0x0312 = the search key
        }
    });
}

