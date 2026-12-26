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
impl Screen {
    // Where duskscape.'s taskbar goes: the strip Windows keeps free for its own taskbar, else the bottom 48 pixels (more on a zoomed monitor).
    fn bar(&self) -> Rect {
        if self.work.b < self.full.b { Rect { l: self.full.l, t: self.work.b, r: self.full.r, b: self.full.b } }
        else { Rect { l: self.full.l, t: self.full.b - BAR_HEIGHT * self.dpi / 96, r: self.full.r, b: self.full.b } }
    }
    // Where the main screen (and, with false, another monitor's backdrop) goes: the whole monitor (duskscape.'s taskbar on) or the part above Windows' taskbar, but never
    // exactly the whole monitor: one pixel short, under the taskbar. Windows ("Optimizations for windowed games") took a
    // window filling the monitor for a full-screen game and switched G-Sync on and off as duskscape. came and went, and a
    // 270 Hz monitor lost its picture for a second each time.
    fn main(&self, full: bool) -> Rect {
        let mut r = if full { self.full } else { self.work };
        if r.b - r.t >= self.full.b - self.full.t { r.b -= 1; }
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
// Main monitor first, then left to right.
fn monitors() -> Vec<Screen> {
    let mut list: Vec<(bool, Screen)> = Vec::new();
    unsafe { EnumDisplayMonitors(0, std::ptr::null(), add_monitor, &mut list as *mut _ as isize) };
    list.sort_by_key(|(primary, s)| (!*primary, s.full.l, s.full.t));
    list.into_iter().map(|(_, s)| s).collect()
}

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
fn show_windows_taskbar(show: bool) {
    for h in windows_taskbars() {
        if show || unsafe { IsWindowVisible(h) } != 0 { unsafe { ShowWindowAsync(h, if show { SW_SHOWNA } else { SW_HIDE }) }; } // (Async: Explorer hanging must not hang duskscape., or the "get me out" key; it does it once it answers, also if duskscape. has ended by then. Showing is always asked: a hide may still be waiting there)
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
