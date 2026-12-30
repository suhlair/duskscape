// The Windows calls duskscape. needs, declared by hand (no extra library to keep in step), and two small text helpers.
// Pulled into main.rs with include!(), so everything in main.rs is in scope here and the other way round.

// ---- the Windows calls we need, declared by hand so there is no extra library to keep in step ----
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
struct Rect { l: i32, t: i32, r: i32, b: i32 }
impl Rect {
    // A window filling this whole screen (fullscreen), give or take 2px: Valorant sits at 1920x1079 at times.
    // (A maximised window stops at the taskbar, so it never counts.)
    fn filled_by(&self, w: &Rect) -> bool { w.l <= self.l + 2 && w.t <= self.t + 2 && w.r >= self.r - 2 && w.b >= self.b - 2 }
}
// A maximised window with a title bar is never fullscreen (with an auto-hide taskbar its rectangle fills the monitor); borderless games and F11 browsers have neither that nor a sizing edge (a program with a title bar of its own, as Malwarebytes, has the edge).
fn framed_max(h: isize) -> bool { unsafe { IsZoomed(h) != 0 && framed(GetWindowLongPtrW(h, -16)) } }
fn framed(style: isize) -> bool { style & 0x00C0_0000 == 0x00C0_0000 || style & 0x0004_0000 != 0 }
#[repr(C)]
struct MonitorInfo { size: u32, monitor: Rect, work: Rect, flags: u32 }
#[repr(C)]
struct KeyInfo { vk: u32, scan: u32, flags: u32, time: u32, extra: usize }
#[repr(C)]
struct WindowPos { hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32 }

#[link(name = "user32")]
extern "system" {
    fn EnumDisplayMonitors(hdc: isize, clip: *const Rect, cb: unsafe extern "system" fn(isize, isize, *mut Rect, isize) -> i32, data: isize) -> i32;
    fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    fn RedrawWindow(hwnd: isize, area: *const Rect, region: isize, flags: u32) -> i32;
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn FindWindowExW(parent: isize, after: isize, class: *const u16, title: *const u16) -> isize;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn GetForegroundWindow() -> isize;
    fn GetFocus() -> isize;
    fn SetFocus(hwnd: isize) -> isize;
    fn IsZoomed(hwnd: isize) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
    fn SetWindowsHookExW(id: i32, f: unsafe extern "system" fn(i32, usize, isize) -> isize, module: isize, thread: u32) -> isize;
    fn CallNextHookEx(hook: isize, code: i32, w: usize, l: isize) -> isize;
    fn UnhookWindowsHookEx(hook: isize) -> i32;
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn PeekMessageW(msg: *mut [usize; 6], hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
    fn DispatchMessageW(msg: *const [usize; 6]) -> isize;
    fn MsgWaitForMultipleObjects(count: u32, handles: *const isize, all: i32, ms: u32, wake: u32) -> u32;
    fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
    fn LockWorkStation() -> i32;
    fn RegisterHotKey(hwnd: isize, id: i32, mods: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn IsIconic(hwnd: isize) -> i32;
    fn SendMessageTimeoutW(h: isize, m: u32, w: usize, l: isize, flags: u32, ms: u32, r: *mut isize) -> isize;
    fn ShowWindowAsync(hwnd: isize, cmd: i32) -> i32;
    fn EnumWindows(cb: unsafe extern "system" fn(isize, isize) -> i32, data: isize) -> i32;
    fn GetWindowTextW(hwnd: isize, text: *mut u16, max: i32) -> i32;
    fn GetClassNameW(hwnd: isize, text: *mut u16, max: i32) -> i32;
    fn GetWindow(hwnd: isize, cmd: u32) -> isize;
    fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    fn PostMessageW(hwnd: isize, msg: u32, w: usize, l: isize) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn AttachThreadInput(attach: u32, to: u32, on: i32) -> i32;
    fn MonitorFromPoint(pt: Point, flags: u32) -> isize;
    fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
    fn RegisterPowerSettingNotification(to: isize, what: *const windows::core::GUID, flags: u32) -> isize; // tells that window when the setting changes
}
#[link(name = "shcore", kind = "raw-dylib")]
extern "system" {
    fn GetDpiForMonitor(monitor: isize, kind: i32, x: *mut u32, y: *mut u32) -> i32; // the menus' size on that monitor (npop.rs)
}
#[repr(C)]
struct Point { x: i32, y: i32 }
// Two unnamed Windows calls (known only by number) that make right-click menus dark instead of white.
#[link(name = "uxtheme", kind = "raw-dylib")]
extern "system" {
    #[link_ordinal(135)]
    fn SetPreferredAppMode(mode: i32) -> i32;
    #[link_ordinal(136)]
    fn FlushMenuThemes();
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> isize;
    fn GetTickCount64() -> u64;
    fn GetCurrentThread() -> isize;
    fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn WindowFromPoint(p: Point) -> isize;
    fn GetAncestor(hwnd: isize, flags: u32) -> isize;
    fn GetCurrentThreadId() -> u32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameW(process: isize, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    fn CloseHandle(handle: isize) -> i32;
    fn CreateMutexW(attrs: usize, owner: i32, name: *const u16) -> isize;
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> isize;
    fn TerminateProcess(process: isize, code: u32) -> i32;
}
#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(hwnd: isize, f: unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize, id: usize, data: usize) -> i32;
    fn DefSubclassProc(hwnd: isize, msg: u32, w: usize, l: isize) -> isize;
}
#[link(name = "gdi32")]
extern "system" {
    fn GetPixel(dc: isize, x: i32, y: i32) -> u32; // 0x00BBGGRR, or CLR_INVALID (0xFFFFFFFF)
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn CreateCompatibleBitmap(dc: isize, w: i32, h: i32) -> isize;
    fn SelectObject(dc: isize, thing: isize) -> isize;
    fn BitBlt(to: isize, x: i32, y: i32, w: i32, h: i32, from: isize, fx: i32, fy: i32, how: u32) -> i32;
    fn DeleteDC(dc: isize) -> i32;
    fn DeleteObject(thing: isize) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
    fn SetLayeredWindowAttributes(hwnd: isize, key: u32, alpha: u8, flags: u32) -> i32; // (a whole window see-through: anim.rs, nprev.rs, spotify.rs)
}
#[link(name = "winmm", kind = "raw-dylib")]
extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
    fn timeEndPeriod(ms: u32) -> u32;
}
#[link(name = "dwmapi", kind = "raw-dylib")] // raw-dylib: Rust's light toolchain has no ready-made import file for this one
extern "system" {
    fn DwmGetWindowAttribute(hwnd: isize, attr: u32, value: *mut i32, size: u32) -> i32;
    fn DwmFlush() -> i32; // waits for the screen's next refresh (animation frames paced on it)
    fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const u32, size: u32) -> i32; // rounded corners and edge colour of the menus (npop.rs)
    // live miniature pictures of other windows, drawn by Windows itself into one of our windows
    fn DwmRegisterThumbnail(into: isize, of: isize, thumb: *mut isize) -> i32;
    fn DwmUnregisterThumbnail(thumb: isize) -> i32;
    fn DwmUpdateThumbnailProperties(thumb: isize, props: *const ThumbProps) -> i32;
    fn DwmQueryThumbnailSourceSize(thumb: isize, size: *mut Size) -> i32;
}
#[repr(C, packed)] // Windows declares this one without padding between fields
struct ThumbProps { flags: u32, dest: Rect, source: Rect, opacity: u8, visible: i32, client_only: i32 }
#[repr(C)]
struct Size { cx: i32, cy: i32 }
// Size of one preview card, in page pixels (nprev.rs draws them).
const CARD_W: f64 = 232.0;
const CARD_H: f64 = 200.0;
const CARD_GAP: f64 = 8.0;
const CARD_TITLE: f64 = 34.0; // height of the buttons' row above the picture (the title is under it)
const HWND_TOP: isize = 0;
const HWND_BOTTOM: isize = 1;
const HWND_TOPMOST: isize = -1;
const HWND_NOTOPMOST: isize = -2;
const SW_HIDE: i32 = 0;
const SW_SHOWNA: i32 = 8; // show without taking focus

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
fn text_of(hwnd: isize, class: bool) -> String {
    let mut buf = [0u16; 300];
    let n = unsafe { if class { GetClassNameW(hwnd, buf.as_mut_ptr(), 300) } else { GetWindowTextW(hwnd, buf.as_mut_ptr(), 300) } };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

#[cfg(test)]
mod rect_tests {
    use super::*;
    #[test]
    fn fullscreen_means_filling_the_monitor() {
        let m = Rect { l: 0, t: 0, r: 1920, b: 1080 };
        assert!(m.filled_by(&Rect { l: 0, t: 0, r: 1920, b: 1080 }));
        assert!(m.filled_by(&Rect { l: 1, t: 1, r: 1919, b: 1079 })); // (Valorant: a pixel short)
        assert!(!m.filled_by(&Rect { l: 0, t: 0, r: 1920, b: 1040 })); // (maximised: stops at the taskbar)
    }
}
