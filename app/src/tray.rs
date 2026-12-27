// ---- The programs in Windows' notification area (Discord, Steam, NVIDIA...), for the "^" button on duskscape.'s taskbar ----
// Windows 11 (build 26300) gives no way to read them: its ITrayNotify answers but never calls back, the old toolbar is
// gone, and UI Automation only sees the icons not tucked into the hidden-icons flyout, with no window to click and no
// right-click. So, the way the replacement taskbars do it: for 2 seconds after the "^" is clicked, duskscape. puts up a
// second, invisible "Shell_TrayWnd" above Windows' own and says "TaskbarCreated" (what Windows says after Explorer
// restarts). Every program then adds its icons again, to us: we note each one (its window, id, message, icon, tooltip)
// and pass every message on to Windows' own taskbar unchanged, so Windows keeps its icons as they were.
// A click is then what Windows would send that program: its own message, with the mouse button in it.
// shortcut: the list is what programs said in those 2 seconds; one started later shows from the next click of "^".
use crate::gfx::Px;
use std::cell::RefCell;
use std::time::{Duration, Instant};

pub type Key = (isize, u32, u128);   // (hwnd, uid, 0) or (0, 0, guid)
pub struct Item { key: Key, hwnd: isize, uid: u32, cb: u32, ver: u32, pub tip: String, icon: isize, pub px: Option<Px>, hidden: bool, pid: u32, seen: bool }
#[derive(Default)]
struct State { me: isize, until: Option<Instant>, items: Vec<Item>, changed: bool, stuck: bool } // stuck: Explorer did not answer in time during this look, so it ends early
thread_local! { static S: RefCell<State> = RefCell::default(); } // the window thread only (the catcher's messages come there)

#[repr(C)] struct WndClass { style: u32, proc_: unsafe extern "system" fn(isize, u32, usize, isize) -> isize, cls: i32, wnd: i32, inst: isize, icon: isize, cursor: isize, bg: isize, menu: *const u16, name: *const u16 }
#[repr(C)] struct CopyData { data: usize, len: u32, ptr: *const u8 }
#[repr(C)] struct BitmapInfo { size: u32, w: i32, h: i32, planes: u16, bits: u16, compression: u32, image: u32, xppm: i32, yppm: i32, used: u32, important: u32 }
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: *const WndClass) -> u16;
    fn CreateWindowExW(ex: u32, cls: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize;
    fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize;
    fn DestroyWindow(h: isize) -> i32;
    fn ChangeWindowMessageFilterEx(h: isize, m: u32, action: u32, p: isize) -> i32;
    fn RegisterWindowMessageW(s: *const u16) -> u32;
    fn AllowSetForegroundWindow(pid: u32) -> i32;
    fn DrawIconEx(dc: isize, x: i32, y: i32, icon: isize, w: i32, h: i32, step: u32, brush: isize, flags: u32) -> i32;
    fn LoadIconW(inst: isize, name: *const u16) -> isize;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn CreateDIBSection(dc: isize, bi: *const BitmapInfo, usage: u32, bits: *mut *mut u8, section: isize, offset: u32) -> isize;
    fn SelectObject(dc: isize, obj: isize) -> isize;
    fn DeleteObject(obj: isize) -> i32;
    fn DeleteDC(dc: isize) -> i32;
}
const WM_COPYDATA: u32 = 0x4A;
const NIN_SELECT: u32 = 0x400;
const ICON_PX: i32 = 32;

// "^" clicked: catch what the programs say for the next 2 seconds (the old list stays up meanwhile)
pub fn ask() {
    S.with_borrow_mut(|s| unsafe {
        if s.me == 0 {
            let cls = crate::wide("Shell_TrayWnd");
            let wc = WndClass { style: 0, proc_: catcher, cls: 0, wnd: 0, inst: crate::GetModuleHandleW(std::ptr::null()), icon: 0, cursor: 0, bg: 0, menu: std::ptr::null(), name: cls.as_ptr() };
            RegisterClassW(&wc); // (fails harmlessly the second time)
            s.me = CreateWindowExW(0x80 | 0x8, cls.as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 0, 0, 0, 0, wc.inst, std::ptr::null()); // tool window, on top, never shown
            if s.me == 0 { return; }
            ChangeWindowMessageFilterEx(s.me, WM_COPYDATA, 1, 0); // programs running as administrator may tell us too
            crate::SetWindowPos(s.me, crate::HWND_TOPMOST, 0, 0, 0, 0, 0x0013); // above Windows' own, so it is the one programs find
        }
        s.stuck = false;
        for it in &mut s.items { it.seen = false; }
        s.until = Some(Instant::now() + Duration::from_secs(2));
        crate::PostMessageW(0xFFFF, RegisterWindowMessageW(crate::wide("TaskbarCreated").as_ptr()), 0, 0);
    });
}
// Twice a second (npop.rs): after the 2 seconds, take the catcher down and drop icons nobody re-added. True = list changed.
pub fn tick() -> bool {
    S.with_borrow_mut(|s| {
        if s.until.is_some_and(|t| s.stuck || Instant::now() >= t) {
            s.until = None;
            unsafe { DestroyWindow(s.me); }
            s.me = 0;
            let n = s.items.len();
            if !s.stuck { s.items.retain(|i| i.seen); } // (cut short: the ones not heard yet stay)
            if s.items.len() != n { s.changed = true; }
        }
        std::mem::take(&mut s.changed)
    })
}
pub fn looking() -> bool { S.with_borrow(|s| s.until.is_some()) }
// What the popup shows: (name, icon) of every icon not hidden by its program, less Windows' own volume icon (the panel has sound)
pub fn list() -> Vec<(String, Option<Px>)> {
    S.with_borrow(|s| s.items.iter().filter(|i| shown(i)).map(|i| (name(i), i.px.clone())).collect())
}
fn shown(i: &Item) -> bool { !i.hidden && !is_volume(&i.tip, crate::exe_of(i.pid).as_deref()) }
// Windows' volume icon: Explorer's own, its tooltip "Headphones (USB): 100%" (or "...: Muted"). Its GUID is not published,
// so it goes by owner and tooltip; a program whose owner can't be read goes by the tooltip alone.
fn is_volume(tip: &str, exe: Option<&str>) -> bool {
    if exe.is_some_and(|e| !e.to_lowercase().ends_with("\\explorer.exe")) { return false; }
    let Some((dev, level)) = tip.trim().rsplit_once(": ") else { return false };
    let level = level.trim().trim_end_matches('%');
    !dev.is_empty() && !tip.contains('\n') && ((!level.is_empty() && level.len() <= 3 && level.bytes().all(|b| b.is_ascii_digit())) || level.eq_ignore_ascii_case("muted"))
}
// The tooltip's first line, else the program's file name
fn name(i: &Item) -> String {
    let t = i.tip.lines().map(|l| l.trim().trim_matches('\u{202a}').trim_matches('\u{202c}')).find(|l| !l.is_empty()).unwrap_or("");
    if !t.is_empty() { return t.to_string(); }
    crate::exe_of(i.pid).and_then(|e| e.rsplit('\\').next().map(|f| f.trim_end_matches(".exe").trim_end_matches(".EXE").to_string())).unwrap_or_else(|| "Program".into())
}

// The identity of each row list() gives, in the same order (the panel keeps them with its copy)
pub fn keys() -> Vec<Key> { S.with_borrow(|s| s.items.iter().filter(|i| shown(i)).map(|i| i.key).collect()) }
// A click on the icon with this key (nothing if it has gone since): what Windows' taskbar sends that program for a left or right click there.
pub fn click(key: Key, right: bool) {
    let Some((hwnd, uid, cb, ver, pid)) = S.with_borrow(|s| s.items.iter().find(|i| i.key == key && shown(i)).map(|i| (i.hwnd, i.uid, i.cb, i.ver, i.pid))) else { return };
    if cb == 0 { return; } // (it never asked to hear about clicks)
    let mut at = crate::Point { x: 0, y: 0 };
    unsafe {
        crate::GetCursorPos(&mut at);
        AllowSetForegroundWindow(pid); // so its window or menu may come to the front
        if right { crate::SetForegroundWindow(hwnd); } // or its menu would not close when clicked away from
        let (down, up, last) = if right { (0x204, 0x205, 0x7B) } else { (0x201, 0x202, NIN_SELECT) }; // button down, up, then context menu / select
        let mut msgs = vec![down, up];
        if ver >= 3 { msgs.push(last); } // (only programs that asked for the newer messages get these)
        for m in msgs { let (w, l) = pack(ver, at.x, at.y, uid, m); crate::PostMessageW(hwnd, cb, w, l); }
    }
}
fn pack(ver: u32, x: i32, y: i32, uid: u32, m: u32) -> (usize, isize) {
    if ver >= 4 { (((y as u16 as usize) << 16) | x as u16 as usize, ((uid as u16 as isize) << 16) | m as isize) } else { (uid as usize, m as isize) }
}

// The invisible "Shell_TrayWnd": note what programs say about their icons, then pass everything on to Windows' own.
unsafe extern "system" fn catcher(h: isize, m: u32, w: usize, l: isize) -> isize {
    let added = m == WM_COPYDATA && note(&*(l as *const CopyData));
    if m == WM_COPYDATA || m == 0x111 || (0x400..0xC000).contains(&m) { // (not registered messages: those are broadcasts, which reach Windows' own anyway. Sent after `note` has let go of the list: passing on can bring other messages in)
        let real = windows_tray(h);
        let mut r = 0isize;
        // (one wait that ran out ends the look: each program's messages waited 300 ms in turn, and duskscape. drew nothing for seconds)
        if real == 0 || S.with_borrow(|s| s.stuck) { return 0; }
        let t0 = Instant::now();
        let heard = crate::SendMessageTimeoutW(real, m, w, l, 0x2, 300, &mut r) != 0;
        if !heard && t0.elapsed() > Duration::from_millis(250) { S.with_borrow_mut(|s| s.stuck = true); } // 2 = give up if Explorer is hung; 300 ms: long enough for a busy Explorer
        // (Explorer says no to an icon it already has; a program told so may never say which click messages it wants, NIM_SETVERSION, and then ignores ours)
        return if added && heard { 1 } else { r };
    }
    DefWindowProcW(h, m, w, l)
}
fn windows_tray(me: isize) -> isize {
    let c = crate::wide("Shell_TrayWnd");
    let mut h = 0;
    loop { h = unsafe { crate::FindWindowExW(0, h, c.as_ptr(), std::ptr::null()) }; if h != me { return h; } }
}
// Shell_NotifyIcon's message: "TRAYNOTIFYDATA" (signature, NIM_ what, then NOTIFYICONDATA with 32-bit handles)
// True: a program adding an icon (NIM_ADD)
fn note(cd: &CopyData) -> bool {
    if cd.data != 1 || (cd.len as usize) < 8 + 952 || cd.ptr.is_null() { return false; }
    let b = unsafe { std::slice::from_raw_parts(cd.ptr, cd.len as usize) };
    let u = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let n = 8;
    let (what, hwnd, uid, flags) = (u(4), u(n + 4) as i32 as isize, u(n + 8), u(n + 12));
    let guid = if flags & 0x20 != 0 { u128::from_le_bytes(b[n + 936..n + 952].try_into().unwrap()) } else { 0 };
    let key = if guid != 0 { (0, 0, guid) } else { (hwnd, uid, 0) };
    S.with_borrow_mut(|s| {
        let at = s.items.iter().position(|i| i.key == key);
        if what == 2 { if let Some(i) = at { s.items.remove(i); s.changed = true; } return; } // NIM_DELETE
        if what > 4 { return; }
        let i = match at {
            Some(i) => i,
            None if what <= 1 => { // NIM_ADD (or a change to one we have not heard of)
                let mut pid = 0; unsafe { crate::GetWindowThreadProcessId(hwnd, &mut pid) };
                s.items.push(Item { key, hwnd, uid, cb: 0, ver: 0, tip: String::new(), icon: 0, px: None, hidden: false, pid, seen: true });
                s.items.len() - 1
            }
            None => return,
        };
        let it = &mut s.items[i];
        it.seen = true; it.uid = uid;
        if it.hwnd != hwnd { it.hwnd = hwnd; unsafe { crate::GetWindowThreadProcessId(hwnd, &mut it.pid) }; } // (its program was started again: a click must let the new one come to the front)
        if what == 4 { it.ver = u(n + 800); s.changed = true; return; } // NIM_SETVERSION
        if flags & 1 != 0 { it.cb = u(n + 16); }
        if flags & 2 != 0 {
            let icon = u(n + 20) as i32 as isize;
            if icon != it.icon { it.icon = icon; it.px = icon_px(icon); }
        }
        if flags & 4 != 0 { it.tip = String::from_utf16_lossy(&(0..128).map(|k| u16::from_le_bytes([b[n + 24 + k * 2], b[n + 25 + k * 2]])).take_while(|c| *c != 0).collect::<Vec<_>>()); }
        if flags & 8 != 0 { let mask = u(n + 284); if mask & 1 != 0 { it.hidden = u(n + 280) & 1 != 0; } } // NIS_HIDDEN
        s.changed = true;
    });
    what == 0
}
// A program's icon as pixels (premultiplied BGRA, ICON_PX square): drawn onto a clear picture; an old icon without
// see-through parts is drawn a second time as its mask, to know which pixels are the icon.
fn icon_px(icon: isize) -> Option<Px> {
    if icon == 0 { return None; }
    let draw = |flags: u32, fill: u8| -> Option<Vec<u8>> {
        unsafe {
            let dc = CreateCompatibleDC(0);
            let bi = BitmapInfo { size: 40, w: ICON_PX, h: -ICON_PX, planes: 1, bits: 32, compression: 0, image: 0, xppm: 0, yppm: 0, used: 0, important: 0 };
            let mut bits: *mut u8 = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, 0, &mut bits, 0, 0);
            if bmp == 0 || bits.is_null() { DeleteDC(dc); return None; }
            let len = (ICON_PX * ICON_PX * 4) as usize;
            std::ptr::write_bytes(bits, fill, len);
            let old = SelectObject(dc, bmp);
            let ok = DrawIconEx(dc, 0, 0, icon, ICON_PX, ICON_PX, 0, 0, flags) != 0;
            let px = std::slice::from_raw_parts(bits, len).to_vec();
            SelectObject(dc, old); DeleteObject(bmp); DeleteDC(dc);
            ok.then_some(px)
        }
    };
    let mut px = draw(3, 0)?; // DI_NORMAL
    if px.chunks(4).all(|p| p[3] == 0) { // no see-through parts of its own: the mask says which pixels are the icon
        let mask = draw(1, 0xFF)?; // DI_MASK onto white: black = the icon
        for (p, m) in px.chunks_mut(4).zip(mask.chunks(4)) { p[3] = if m[0] == 0 { 255 } else { 0 }; if p[3] == 0 { p[0] = 0; p[1] = 0; p[2] = 0; } }
    }
    Some(Px { w: ICON_PX as u32, h: ICON_PX as u32, px })
}

// The snapshot check (--snapshot-pop f.png tray): a sample list with Windows' own stock icons, nothing caught
pub fn sample() -> Vec<(String, Option<Px>)> {
    [("Steam", 32512), ("Discord", 32516), ("NVIDIA Settings", 32518), ("OneDrive", 32517), ("Logitech G HUB", 32514), ("Windows Security", 32515), ("SecurityHealthSystray", 0)].iter()
        .map(|(n, id)| (n.to_string(), if *id == 0 { None } else { icon_px(unsafe { LoadIconW(0, *id as usize as *const u16) }) })).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn click_message_packing() {
        let (w, l) = super::pack(4, 1700, 1050, 3, 0x202); // newer programs: the mouse place, then the message and id
        assert_eq!((w & 0xFFFF, w >> 16, l & 0xFFFF, l >> 16), (1700, 1050, 0x202, 3));
        assert_eq!(super::pack(0, 1700, 1050, 3, 0x202), (3, 0x202)); // older ones: the id, then the message
    }
    #[test]
    fn a_look_cut_short_keeps_the_list() {
        for (stuck, left) in [(true, 1), (false, 0)] {
            super::S.with_borrow_mut(|s| { s.items = vec![super::Item { key: (1, 1, 0), hwnd: 1, uid: 1, cb: 0, ver: 0, tip: String::new(), icon: 0, px: None, hidden: false, pid: 0, seen: false }]; s.until = Some(std::time::Instant::now()); s.stuck = stuck; });
            super::tick();
            assert!(super::S.with_borrow(|s| s.items.len()) == left && !super::looking());
        }
    }
    #[test]
    fn volume_icon_is_known() {
        let ex = Some(r"C:\Windows\explorer.exe");
        assert!(super::is_volume("Headphones (USB): 100%", ex));
        assert!(super::is_volume("Speakers: 7%", None));
        assert!(super::is_volume("Speakers: Muted", ex));
        assert!(!super::is_volume("Headphones (USB): 100%", Some(r"C:\Program Files\G HUB\lghub.exe"))); // a program's own battery or level
        assert!(!super::is_volume("NVIDIA Container is using your microphone", ex));
        assert!(!super::is_volume("Network\nInternet access", ex));
    }
}
