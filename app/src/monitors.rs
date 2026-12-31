// Monitors, and the real Windows taskbar (only ever hidden or shown, never changed).
// Pulled into main.rs with include!(), so everything in main.rs is in scope here and the other way round.

// ---- monitors ----
#[derive(Clone, Copy, PartialEq)]
struct Screen { full: Rect, work: Rect, dpi: i32, name: [u16; 32] } // whole monitor, the part not covered by the taskbar strip, its zoom (96 = 100%), Windows' name for it (\\.\DISPLAY1)
// Which monitor duskscape. goes on: the one you chose, found by its name (the numbers move when a monitor is plugged in or out, or
// another becomes the main one); that one gone, or its name not known yet: by its number; else the first.
fn monitor_for(list: &[Screen], name: &[u16; 32], number: usize) -> usize {
    list.iter().position(|s| s.name == *name && name[0] != 0).unwrap_or(if number < list.len() { number } else { 0 })
}
// Which side duskscape.'s taskbar is on (Settings > Taskbar): 0 the bottom, 1 the top, 2 the left, 3 the right; with its taskbar off, or Windows' own shown, the bottom.
static SIDE: AtomicU8 = AtomicU8::new(0);
static THICK: AtomicIsize = AtomicIsize::new(BAR_HEIGHT as isize); // how thick the bar is there (at 100% zoom): as Windows' own taskbar is at the bottom (32 where that is set to small)
static BAR_HIDES: AtomicBool = AtomicBool::new(false); // "Hide it until needed": windows get the bar's strip too
static BAR_SIZE: AtomicU8 = AtomicU8::new(0); // Settings > Taskbar > Size: 0 as thick as Windows' own, 1 Medium, 2 Large, 3 Small
fn size_of_bar(s: &json::J) -> u8 { match s.get("barSize").str() { "s" => 1, "m" => 2, "xs" => 3, _ => 0 } }
pub fn bar_size() -> u8 {
    #[cfg(test)] { return SIZE_TEST.get(); }
    #[cfg(not(test))] if BAR_ON.load(Relaxed) { BAR_SIZE.load(Relaxed) } else { 0 }
}
// how thick duskscape.'s bar is (at 100% zoom), and how much smaller everything on it is drawn (Medium: the bar's own short layout, nbar.rs; Small is that one, zoomed out)
fn thick() -> isize { match bar_size() { 1 => 36, 2 => 48, 3 => 30, _ => THICK.load(Relaxed) } }
pub fn bar_zoom() -> f32 { if bar_size() == 3 { 30.0 / 36.0 } else { 1.0 } }
// the strip windows keep free is not where, or not as thick as, Windows has it: duskscape. sets it (settle_area)
// (Windows' own taskbar at another side than the bottom, as Windows 10 allows: its strip is no place for duskscape.'s bar)
fn own_strip() -> bool { edge() != 0 || bar_size() != 0 || BAR_ON.load(Relaxed) && monitors_now().iter().any(|s| s.windows_bar().is_some_and(|(side, _)| side != 0)) && !auto_hides() } // (one that hides by itself keeps no strip, and hangs over the edge into the next monitor)
// Which side of the monitor f a taskbar lying at r is on (numbers as SIDE)
// (only where it touches that edge: just after a change of resolution it can still lie where the old bottom was)
fn docked(f: &Rect, r: &Rect) -> u8 { if r.b - r.t > r.r - r.l { if r.l <= f.l { 2 } else if r.r >= f.r { 3 } else { 0 } } else if r.t <= f.t && r.b < f.b { 1 } else { 0 } }
fn auto_hides() -> bool {
    #[link(name = "shell32")] extern "system" { fn SHAppBarMessage(msg: u32, data: *mut [usize; 6]) -> usize; }
    let mut d = [0usize; 6]; d[0] = 48; // APPBARDATA
    unsafe { SHAppBarMessage(4, &mut d) & 1 != 0 } // ABM_GETSTATE > ABS_AUTOHIDE
}
fn side_of(s: &json::J) -> u8 { match s.get("barSide").str() { "top" => 1, "left" => 2, "right" => 3, _ => 0 } }
#[cfg(test)] thread_local! { pub static EDGE_TEST: std::cell::Cell<u8> = const { std::cell::Cell::new(0) }; pub static SIZE_TEST: std::cell::Cell<u8> = const { std::cell::Cell::new(0) }; }
pub fn edge() -> u8 {
    #[cfg(test)] { return EDGE_TEST.get(); }
    #[cfg(not(test))] if BAR_ON.load(Relaxed) { SIDE.load(Relaxed) } else { 0 }
}
// the room (left, top, right; CSS pixels) that bar takes from a window made by `main` below (which starts, or ends, one screen pixel late there). At the bottom: none, that is bottom_pad
pub fn pads(k: f32) -> [f32; 3] { let p = thick() as f32 - 1.0 / k; match edge() { 1 => [0.0, p, 0.0], 2 => [p, 0.0, 0.0], 3 => [0.0, 0.0, p], _ => [0.0; 3] } }
impl Screen {
    // the monitor without duskscape.'s bar on that side
    fn free(&self, side: u8) -> Rect { self.without(side, thick()) }
    fn without(&self, side: u8, thick: isize) -> Rect { let (f, t) = (self.full, thick as i32 * self.dpi / 96); match side { 1 => Rect { t: f.t + t, ..f }, 2 => Rect { l: f.l + t, ..f }, 3 => Rect { r: f.r - t, ..f }, _ => Rect { b: f.b - t, ..f } } }
    // Where duskscape.'s taskbar goes: the strip Windows keeps free for its own taskbar, else the bottom 48 pixels (more on a zoomed monitor).
    fn bar(&self) -> Rect {
        let (f, w) = (self.full, self.free(edge()));
        match edge() { 1 => Rect { b: w.t, ..f }, 2 => Rect { r: w.l, ..f }, 3 => Rect { l: w.r, ..f }, _ if bar_size() != 0 => Rect { t: w.b, ..f }, _ => self.bottom_strip() }
    }
    fn bottom_strip(&self) -> Rect {
        if self.work.b < self.full.b { Rect { l: self.full.l, t: self.work.b, r: self.full.r, b: self.full.b } }
        else { Rect { l: self.full.l, t: self.full.b - BAR_HEIGHT * self.dpi / 96, r: self.full.r, b: self.full.b } }
    }
    // Where the main screen (and, with false, another monitor's backdrop) goes: the whole monitor (duskscape.'s taskbar on; for a backdrop: one that hides) or the part above Windows' taskbar, but never
    // exactly the whole monitor: one pixel short, under the taskbar. Windows ("Optimizations for windowed games") took a
    // window filling the monitor for a full-screen game and switched G-Sync on and off as duskscape. came and went, and a
    // 270 Hz monitor lost its picture for a second each time.
    fn main(&self, full: bool) -> Rect {
        let mut r = if full || edge() != 0 || BAR_ON.load(Relaxed) && BAR_HIDES.load(Relaxed) { self.full } else { self.work };
        if r == self.full { match edge() { 1 => r.t += 1, 2 => r.l += 1, 3 => r.r -= 1, _ => r.b -= 1 } } // (the missing pixel is under the taskbar, whichever side that is)
        r
    }
}
unsafe extern "system" fn add_monitor(monitor: isize, _hdc: isize, _rect: *mut Rect, data: isize) -> i32 {
    let list = &mut *(data as *mut Vec<(bool, Screen)>);
    #[repr(C)] struct Named { info: MonitorInfo, name: [u16; 32] } // MONITORINFOEXW
    let mut m = Named { info: MonitorInfo { size: std::mem::size_of::<Named>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 }, name: [0; 32] };
    if GetMonitorInfoW(monitor, &mut m as *mut Named as *mut MonitorInfo) != 0 {
        let (mut dx, mut dy) = (96u32, 96u32);
        GetDpiForMonitor(monitor, 0, &mut dx, &mut dy);
        list.push((m.info.flags & 1 == 1, Screen { full: m.info.monitor, work: m.info.work, dpi: dx.max(96) as i32, name: m.name }));
    }
    1
}
// Main monitor first, then left to right. With the bar on another side than the bottom, or of another size, `work` is what it leaves, whatever Windows has set at that moment.
fn monitors() -> Vec<Screen> {
    let (e, own, now, moved) = (edge(), own_strip(), monitors_now(), area_mark().0);
    let strip = now.first().filter(|s| !own && moved == 0 && Rect { b: s.full.b, ..s.work } == s.full).map_or(moved, |s| ((s.full.b - s.work.b) * 96 / s.dpi) as isize);
    if (24..=72).contains(&strip) { THICK.store(strip, Relaxed); }
    now.into_iter().map(|s| if !own { s } else { Screen { work: s.free(e), ..s } }).collect()
}
// How thick Windows' own strip was before duskscape. moved or resized it (0: it did not), and how thick duskscape.'s is. Noted on Windows' taskbar itself: still there if duskscape. crashed (the
// watchdog puts the strip back), and gone if Explorer started again, which puts the strip back too.
#[link(name = "user32")] extern "system" { fn SetPropW(h: isize, name: *const u16, v: isize) -> i32; fn GetPropW(h: isize, name: *const u16) -> isize; fn RemovePropW(h: isize, name: *const u16) -> isize; }
fn windows_tray() -> isize { // (not the "^" panel's own catcher of the same name, tray.rs)
    let (class, mut h) = (wide("Shell_TrayWnd"), 0);
    loop { h = unsafe { FindWindowExW(0, h, class.as_ptr(), std::ptr::null()) }; let mut pid = 0; unsafe { GetWindowThreadProcessId(h, &mut pid) }; if h == 0 || pid != unsafe { GetCurrentProcessId() } { return h; } }
}
fn area_mark() -> (isize, isize) { let v = unsafe { GetPropW(windows_tray(), wide("duskscape.area").as_ptr()) }; (v & 0xFF, if v >> 8 != 0 { v >> 8 } else { v & 0xFF }) }
fn monitors_now() -> Vec<Screen> {
    let mut list: Vec<(bool, Screen)> = Vec::new();
    unsafe { EnumDisplayMonitors(0, std::ptr::null(), add_monitor, &mut list as *mut _ as isize) };
    list.sort_by_key(|(primary, s)| (!*primary, s.full.l, s.full.t));
    list.into_iter().map(|(_, s)| s).collect()
}
// how often each of them shows a new picture, for what moves in the background there (nwall.rs)
fn read_rates(list: &[Screen]) {
    use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
    for (i, s) in list.iter().enumerate() {
        let mut m = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
        let ok = unsafe { EnumDisplaySettingsW(windows::core::PCWSTR(s.name.as_ptr()), ENUM_CURRENT_SETTINGS, &mut m) }.as_bool();
        nwall::set_hz(i, if ok { m.dmDisplayFrequency } else { 0 });
    }
}

// the mouse at the very edge of this monitor that brings its bar back
fn at_edge(f: &Rect, at: &Point) -> bool { at.x >= f.l && at.x < f.r && at.y >= f.t && at.y < f.b && match edge() { 1 => at.y <= f.t + 1, 2 => at.x <= f.l + 1, 3 => at.x >= f.r - 2, _ => at.y >= f.b - 2 } }
// A bar that slides away, one per monitor (main.rs, the tick). at: 0 fully up, 1 fully away; away: where it is heading; left: since when the mouse is off it (it goes a moment later)
#[derive(Default)] struct Slide { at: f32, away: bool, left: Option<Instant> }
impl Slide { fn moving(&self) -> bool { self.at != self.away as u8 as f32 } fn up(&mut self) { self.away = false; self.left = None; } }

// ---- the real Windows taskbar: only ever hidden or shown, never changed ----
fn windows_taskbars() -> Vec<isize> {
    let mut found = Vec::new();
    for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let class = wide(class);
        let mut h = 0;
        loop {
            h = unsafe { FindWindowExW(0, h, class.as_ptr(), std::ptr::null()) };
            if h == 0 { break; }
            found.push(h);
        }
    }
    found
}
fn show_windows_taskbar(show: bool) { windows_taskbar(show); settle_area(show); }
fn windows_taskbar(show: bool) { // (alone for a peek of a few seconds: your windows are not moved for that)
    for h in windows_taskbars() {
        if show && unsafe { IsWindowVisible(h) } != 0 { unsafe { SetWindowPos(h, 0, 0, 0, 0, 0, 0x4057) }; } // (already up: asked again, as a hide may still be waiting there, but never lifted: SW_SHOWNA put it over a game twice a second. 0x4057: no size, move or order change, no focus, shown, not waited for)
        else if show || unsafe { IsWindowVisible(h) } != 0 { unsafe { ShowWindowAsync(h, if show { SW_SHOWNA } else { SW_HIDE }) }; } // (Async: Explorer hanging must not hang duskscape., or the "get me out" key; it does it once it answers, also if duskscape. has ended by then. Showing is always asked: a hide may still be waiting there)
    }
}
// The strip Windows keeps free for its taskbar, at the bottom even while that is hidden: moved to the side duskscape.'s bar is on, and made as thick, while it shows, and back
// whenever Windows' taskbar does (every way duskscape. ends comes through here, the watchdog too). Never saved by Windows: a restart or Explorer starting again undoes it as well.
// shortcut: a third program docked to an edge loses its own strip meanwhile, keep each monitor's first area if someone has one.
fn settle_area(windows_bar: bool) {
    #[link(name = "user32")] extern "system" { fn SystemParametersInfoW(action: u32, n: u32, out: *mut i32, flags: u32) -> i32; }
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static LAST_WAY: AtomicU8 = AtomicU8::new(0);
    let (tray, mark, was) = (windows_tray(), wide("duskscape.area"), area_mark());
    let (side, own) = (edge(), !windows_bar && own_strip());
    if tray == 0 || !own && was.0 == 0 { return; }
    let (now, hides) = (unsafe { GetTickCount64() }, BAR_HIDES.load(Relaxed));
    let way = side | (hides as u8) << 3 | bar_size() << 4;
    if own {
        if LAST_WAY.swap(way, Relaxed) == way && now - LAST.load(Relaxed) < 3000 { return; } // (should Explorer keep setting it back: no tug of war)
        // (Windows 10's taskbar can be several rows high, more than THICK takes: measured while the strip is still Windows' own, and kept)
        let rows = if was.0 != 0 { was.0 } else { monitors_now().first().filter(|s| s.windows_bar().is_some_and(|(side, r)| side == 0 && r.t == s.work.b)).map_or(0, |s| ((s.full.b - s.work.b) * 96 / s.dpi) as isize) };
        let theirs = if (73..=255).contains(&rows) { rows } else { THICK.load(Relaxed) };
        if unsafe { SetPropW(tray, mark.as_ptr(), theirs | thick() << 8) } == 0 { return; } // (no mark, no move: nothing would put it back after a crash)
    } else { LAST_WAY.store(0, Relaxed); unsafe { RemovePropW(tray, mark.as_ptr()) }; }
    for s in monitors_now() {
        let want = if !own { s.windows_area(was.0 as i32) } else if hides { s.full } else { s.free(side) };
        if want == s.work || !own && !(s.work.b > want.b || s.work == s.full || (0..=3).any(|n| s.work == s.without(n, was.1))) { continue; } // (only what duskscape. moved is put back)
        LAST.store(now, Relaxed);
        let ok = unsafe { SystemParametersInfoW(0x002F, 0, &want as *const Rect as *mut i32, 0) }; // SPI_SETWORKAREA: the monitor this rectangle is on
        bar_log(&format!("free area: side {side} {},{},{},{} -> {},{},{},{} ok={ok}", s.work.l, s.work.t, s.work.r, s.work.b, want.l, want.t, want.r, want.b));
        if ok != 0 { refit(&s.work, &want); }
    }
}
// maximised windows follow: Windows leaves them as big as they were
fn refit(was: &Rect, now: &Rect) {
    let mut all: Vec<isize> = Vec::new();
    unsafe { EnumWindows(add_window, &mut all as *mut _ as isize) };
    for h in all { unsafe {
        let mut r = Rect::default();
        if IsWindowVisible(h) == 0 || IsZoomed(h) == 0 || IsIconic(h) != 0 || GetWindowRect(h, &mut r) == 0 { continue; }
        if let Some(n) = refitted(&r, was, now) { SetWindowPos(h, 0, n.l, n.t, n.r - n.l, n.b - n.t, 0x0004 | 0x0010 | 0x4000); } // same order | no focus | asked, not waited for
    } }
}
// Is this window up against the bar's side of the free area, along (nearly) all of it?
fn against(f: &Rect, w: &Rect) -> bool {
    let (wide, tall) = (f.l <= w.l + 8 && f.r >= w.r - 8, f.t <= w.t + 8 && f.b >= w.b - 8);
    match edge() { 1 => wide && f.t <= w.t + 2, 2 => tall && f.l <= w.l + 2, 3 => tall && f.r >= w.r - 2, _ => wide && f.b >= w.b - 2 }
}
// (a maximised window lies a few pixels over its area on every side: only one that did so with the old area is moved, by as much)
fn refitted(r: &Rect, was: &Rect, now: &Rect) -> Option<Rect> { let e = was.l - r.l; ((0..=32).contains(&e) && *r == Rect { l: was.l - e, t: was.t - e, r: was.r + e, b: was.b + e }).then(|| Rect { l: now.l - e, t: now.t - e, r: now.r + e, b: now.b + e }) }
impl Screen {
    // Windows' own taskbar on this monitor, hidden or not: its side, and where it lies
    fn windows_bar(&self) -> Option<(u8, Rect)> {
        let f = self.full;
        windows_taskbars().into_iter().find_map(|h| { let mut r = Rect::default(); unsafe { GetWindowRect(h, &mut r) }; let x = (r.l + r.r) / 2; (x >= f.l && x < f.r && r.b > f.t && r.t < f.b).then(|| (docked(&f, &r), r)) })
    }
    // what Windows itself keeps free here: all but its own taskbar's strip, `thick` at 100% zoom at the bottom, as big as it is at another side (all of it where that hides by itself, or there is none)
    fn windows_area(&self, thick: i32) -> Rect {
        if auto_hides() { return self.full; }
        let f = self.full;
        match self.windows_bar() { None => f, Some((1, r)) => Rect { t: r.b, ..f }, Some((2, r)) => Rect { l: r.r, ..f }, Some((3, r)) => Rect { r: r.l, ..f }, _ => Rect { b: f.b - thick * self.dpi / 96, ..f } }
    }
}

#[cfg(test)]
mod screen_tests {
    use super::*;
    #[test]
    fn bar_is_the_taskbar_strip_else_the_bottom_48() {
        let full = Rect { l: 0, t: 0, r: 1920, b: 1080 };
        let with_strip = Screen { full, work: Rect { b: 1040, ..full }, dpi: 96, name: [0; 32] };
        assert!(with_strip.bar() == Rect { l: 0, t: 1040, r: 1920, b: 1080 });
        let none = Screen { full, work: full, dpi: 96, name: [0; 32] };
        assert!(none.bar() == Rect { l: 0, t: 1080 - BAR_HEIGHT, r: 1920, b: 1080 });
        assert!(Screen { dpi: 144, ..none }.bar().t == 1080 - 72); // (150%: as tall as everything else)
    }
    #[test]
    fn a_bar_on_every_side() {
        let full = Rect { l: 1920, t: 0, r: 3840, b: 1080 };
        let s = Screen { full, work: full, dpi: 144, name: [0; 32] };
        for (side, bar, free, main) in [(1, Rect { b: 72, ..full }, Rect { t: 72, ..full }, Rect { t: 1, ..full }), (2, Rect { r: 1992, ..full }, Rect { l: 1992, ..full }, Rect { l: 1921, ..full }), (3, Rect { l: 3768, ..full }, Rect { r: 3768, ..full }, Rect { r: 3839, ..full })] {
            EDGE_TEST.set(side);
            assert!(s.bar() == bar && s.free(side) == free && s.main(true) == main && s.main(false) == main, "{side}");
            let p = pads(1.5); assert!((p.iter().sum::<f32>() * 1.5 - 71.0).abs() < 0.01 && (side != 1) == (p[1] == 0.0));
        }
        // Medium, Large and Small, on every side: the bar and what it leaves are the whole monitor, and Home keeps just that room
        for (size, px) in [(1, 54), (2, 72), (3, 45)] {
            SIZE_TEST.set(size);
            for (side, bar) in [(0, Rect { t: 1080 - px, ..full }), (1, Rect { b: px, ..full }), (2, Rect { r: 1920 + px, ..full }), (3, Rect { l: 3840 - px, ..full })] {
                EDGE_TEST.set(side);
                let f = s.free(side);
                assert!(s.bar() == bar && own_strip() && ((f.r - f.l) * (f.b - f.t) + (bar.r - bar.l) * (bar.b - bar.t) == 1920 * 1080), "{size} {side}");
                assert!((pads(1.5).iter().sum::<f32>() * 1.5 - if side == 0 { 0.0 } else { px as f32 - 1.0 }).abs() < 0.01);
            }
        }
        SIZE_TEST.set(0);
        EDGE_TEST.set(0); assert!(!own_strip()); assert!(pads(1.0) == [0.0; 3] && s.main(true) == Rect { b: 1079, ..full });
        // a maximised window follows the area; a full-screen or snapped one is left alone
        let (was, now) = (Rect { b: 1032, ..full }, Rect { t: 48, ..full });
        assert!(refitted(&Rect { l: 1912, t: -8, r: 3848, b: 1040 }, &was, &now) == Some(Rect { l: 1912, t: 40, r: 3848, b: 1088 }));
        assert!(refitted(&was, &was, &now) == Some(now) && refitted(&full, &was, &now).is_none() && refitted(&Rect { r: 2880, ..was }, &was, &now).is_none());
    }
    #[test]
    fn windows_10s_taskbar_on_every_side() {
        let f = Rect { l: 1920, t: 0, r: 3840, b: 1080 };
        for (side, r) in [(0, Rect { t: 1040, ..f }), (0, Rect { t: 960, ..f }), (1, Rect { b: 40, ..f }), (2, Rect { r: 1982, ..f }), (3, Rect { l: 3778, ..f })] { assert_eq!(docked(&f, &r), side); }
        assert_eq!(docked(&Rect { l: 0, t: 0, r: 3840, b: 2160 }, &Rect { l: 0, t: 1032, r: 1920, b: 1080 }), 0); // (the monitor has just become bigger, Explorer has not caught up)
    }
    #[test]
    fn duskscape_stays_on_the_monitor_you_chose() {
        let list = |names: &str| names.chars().map(|c| Screen { full: Rect::default(), work: Rect::default(), dpi: 96, name: name(c) }).collect::<Vec<_>>();
        fn name(c: char) -> [u16; 32] { let mut n = [0; 32]; n[0] = c as u16; n }
        assert_eq!(monitor_for(&list("BA"), &name('B'), 1), 0); // made the main one: it is number 0 now
        assert_eq!(monitor_for(&list("ACB"), &name('B'), 1), 2); // a third plugged in to its left
        assert_eq!(monitor_for(&list("AC"), &name('C'), 2), 1); // the one between them unplugged
        assert_eq!((monitor_for(&list("A"), &name('B'), 1), monitor_for(&list("AB"), &name('B'), 1)), (0, 1)); // switched off, then back
        assert_eq!((monitor_for(&list("AB"), &[0; 32], 1), monitor_for(&list("A"), &[0; 32], 1)), (1, 0)); // not seen yet: by number
    }
}
