// ---- Windows' own desktop menu (View, Sort by, Paste, New, and the lines other programs add), read as a list so duskscape. can
// draw it in its own look (npop.rs): Windows 11 itself first shows a shorter menu with a second "Show more options" in it.
// The list comes from the desktop that explorer.exe is showing, so View and Sort by act on it, and the other programs' menu
// parts are loaded in explorer.exe, never in duskscape. Read afresh at each click; one thread, which ends with the menu.
use crate::gfx::Px;
use crate::Msg;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use windows::core::{Interface, Result, PCSTR, PWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP};
use windows::Win32::System::Com::{CoCreateInstance, IServiceProvider, CLSCTX_ALL};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{IContextMenu, IContextMenu2, IShellBrowser, IShellWindows, SID_STopLevelBrowser, ShellWindows, CMINVOKECOMMANDINFO, SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, CreatePopupMenu, DestroyMenu, DispatchMessageW, GetMenuItemCount, GetMenuItemInfoW, PeekMessageW, HMENU, MENUITEMINFOW, MFS_CHECKED, MFS_GRAYED, MFT_SEPARATOR,
    MIIM_BITMAP, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, MSG, PM_REMOVE, WM_INITMENUPOPUP};

#[derive(Clone, Default)]
pub struct Item { text: String, key: String, id: u32, grey: bool, on: bool, sub: Vec<Item>, pic: Option<usize> } // text "": a dividing line; key: its shortcut ("Ctrl+Z"); pic: its place in PICS

static LIST: Mutex<(Vec<Item>, Vec<Px>)> = Mutex::new((Vec::new(), Vec::new())); // the lines, and their pictures
static PICK: Mutex<Option<Sender<u32>>> = Mutex::new(None); // to the thread that holds the open menu; dropped: it ends
static NEWEST: AtomicU32 = AtomicU32::new(0); // which reading is wanted: an older one that comes in late is dropped

// Reads the menu, then says Msg::ShellMenu(which reading, did it work) and waits for the pick
pub fn open(proxy: tao::event_loop::EventLoopProxy<Msg>) {
    close();
    let (n, (tx, rx)) = (NEWEST.load(Relaxed), channel());
    *PICK.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    std::thread::spawn(move || unsafe {
        if OleInitialize(None).is_err() { let _ = proxy.send_event(Msg::ShellMenu(n, false)); return; }
        match read() {
            Ok((cm, menu, list)) => {
                if NEWEST.load(Relaxed) == n { *LIST.lock().unwrap_or_else(|e| e.into_inner()) = list; }
                let _ = proxy.send_event(Msg::ShellMenu(n, true));
                let picked = loop { // (its messages are answered while it waits: Windows sends some to every such thread)
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                    match rx.recv_timeout(std::time::Duration::from_millis(50)) { Ok(id) => break Some(id), Err(RecvTimeoutError::Timeout) => {} Err(_) => break None }
                };
                if let Some(id) = picked { crate::hub::reveal_first(); let _ = invoke(&cm, id); }
                done(cm, menu);
            }
            Err(_) => { let _ = proxy.send_event(Msg::ShellMenu(n, false)); }
        }
        OleUninitialize();
    });
}
pub fn wanted(n: u32) -> bool { NEWEST.load(Relaxed) == n }
pub fn close() { NEWEST.fetch_add(1, Relaxed); *PICK.lock().unwrap_or_else(|e| e.into_inner()) = None; }
pub fn pick(id: u32) { if let Some(tx) = PICK.lock().unwrap_or_else(|e| e.into_inner()).take() { let _ = tx.send(id); } }
pub fn pics() -> Vec<Px> { std::mem::take(&mut LIST.lock().unwrap_or_else(|e| e.into_inner()).1) } // (the popup keeps them: read once)

// The lines of the list at `path` ("": the top one, "0": inside its first line, "0/2"...), as npop.rs draws them, each with what a click means
pub fn lines(path: &str) -> Vec<(String, String)> {
    let all = LIST.lock().unwrap_or_else(|e| e.into_inner());
    lines_of(&all.0, path)
}
fn lines_of(all: &[Item], path: &str) -> Vec<(String, String)> {
    let (mut list, mut v) = (all, vec![]);
    for i in path.split('/').filter_map(|p| p.parse::<usize>().ok()) {
        let Some(it) = list.get(i) else { return v };
        v = vec![(format!("@win <back\t{}", it.text), format!("in:{}", path.rsplit_once('/').map_or("", |p| p.0))), ("-".into(), String::new())];
        list = &it.sub;
    }
    for (i, it) in list.iter().enumerate() {
        if it.text.is_empty() { v.push(("-".into(), String::new())); continue; }
        let sub = !it.sub.is_empty();
        let label = format!("{}@win {}{}{}\t{}\t{}", if it.on { "✓ " } else { "" }, if it.grey { "!" } else { "" }, if sub { ">" } else { "" }, it.pic.map_or(String::new(), |p| p.to_string()), it.text, it.key);
        v.push((label, if it.grey { String::new() } else if sub { format!("in:{}{i}", if path.is_empty() { String::new() } else { format!("{path}/") }) } else { format!("do:{}", it.id) }));
    }
    v
}

unsafe fn read() -> Result<(IContextMenu, HMENU, (Vec<Item>, Vec<Px>))> {
    let (windows, none, mut hwnd): (IShellWindows, _, _) = (CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?, VARIANT::default(), 0);
    let desk = windows.FindWindowSW(&VARIANT::from(0i32), &none, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?; // (0: the desktop)
    let browser: IShellBrowser = desk.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
    let cm: IContextMenu = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
    let menu = CreatePopupMenu()?;
    if let Err(e) = cm.QueryContextMenu(menu, 0, 1, 0x7FFF, 0).ok() { let _ = DestroyMenu(menu); return Err(e); }
    let mut pics = vec![];
    let list = items(&cm, menu, &mut pics, 0);
    if list.is_empty() { let _ = DestroyMenu(menu); return Err(windows::core::Error::empty()); }
    Ok((cm, menu, (list, pics)))
}
// The menu is over. Its pictures are copies made for this program when it came from explorer.exe, and nobody else lets go of them (7 a time stayed behind: test desk_refresh)
unsafe fn done(cm: IContextMenu, menu: HMENU) {
    let pics: Vec<HBITMAP> = (0..GetMenuItemCount(Some(menu)).max(0) as u32).filter_map(|i| {
        let mut it = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_BITMAP, ..Default::default() };
        GetMenuItemInfoW(menu, i, true, &mut it).ok().map(|_| it.hbmpItem).filter(|b| !(-1..=11).contains(&(b.0 as isize)))
    }).collect();
    drop(cm);
    let _ = DestroyMenu(menu);
    for p in pics { let _ = DeleteObject(p.into()); }
}
unsafe fn items(cm: &IContextMenu, menu: HMENU, pics: &mut Vec<Px>, depth: usize) -> Vec<Item> {
    let mut v: Vec<Item> = vec![];
    for i in 0..GetMenuItemCount(Some(menu)).max(0) as u32 {
        let mut b = [0u16; 260];
        let mut it = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_STRING | MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_SUBMENU | MIIM_BITMAP, dwTypeData: PWSTR(b.as_mut_ptr()), cch: 259, ..Default::default() };
        if GetMenuItemInfoW(menu, i, true, &mut it).is_err() { continue; }
        if it.fType.contains(MFT_SEPARATOR) { v.push(Item::default()); continue; }
        let (text, key) = words(&String::from_utf16_lossy(&b[..(it.cch as usize).min(259)]));
        if text.is_empty() { continue; } // (a line the program draws itself: nothing to show)
        let sub = if it.hSubMenu.is_invalid() || depth > 2 { vec![] } else {
            if let Ok(c) = cm.cast::<IContextMenu2>() { let _ = c.HandleMenuMsg(WM_INITMENUPOPUP, WPARAM(it.hSubMenu.0 as usize), LPARAM(i as isize)); } // (New and others are only filled when they are about to open)
            items(cm, it.hSubMenu, pics, depth + 1)
        };
        let pic = pixels(it.hbmpItem).map(|p| { pics.push(p); pics.len() - 1 });
        v.push(Item { text, key, id: it.wID, grey: it.fState.0 & MFS_GRAYED.0 != 0 || !it.hSubMenu.is_invalid() && sub.is_empty(), on: it.fState.contains(MFS_CHECKED), sub, pic });
    }
    tidy(v)
}
// no dividing line first, last or twice
fn tidy(v: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for it in v { if !it.text.is_empty() || out.last().is_some_and(|l| !l.text.is_empty()) { out.push(it); } }
    if out.last().is_some_and(|l| l.text.is_empty()) { out.pop(); }
    out
}
// "&Undo Delete\tCtrl+Z": the words and the shortcut, without the mark for the underlined letter ("&&" is a real &; "(&V)" stands after Japanese and Chinese words)
fn words(s: &str) -> (String, String) {
    let (t, key) = s.split_once('\t').unwrap_or((s, ""));
    let c: Vec<char> = t.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        if c[i] == '(' && c.get(i + 1) == Some(&'&') && c.get(i + 3) == Some(&')') { i += 4; continue; }
        if c[i] == '&' { i += 1; if i >= c.len() { break; } }
        out.push(c[i]); i += 1;
    }
    (out.trim().to_string(), key.trim().replace('\t', " "))
}
// a line's little picture (premultiplied, as Windows draws it). None for the lines inside "New": those pictures are explorer.exe's own and can't be read from here
unsafe fn pixels(bmp: HBITMAP) -> Option<Px> {
    if (-1..=11).contains(&(bmp.0 as isize)) { return None; } // (none, or one of Windows' own numbered signs)
    let mut b = BITMAP::default();
    if GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _)) == 0 || !(1..=256).contains(&b.bmWidth) || !(1..=256).contains(&b.bmHeight) { return None; }
    let mut px = vec![0u8; (b.bmWidth * b.bmHeight * 4) as usize];
    let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: b.bmWidth, biHeight: -b.bmHeight, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let dc = GetDC(None);
    let got = GetDIBits(dc, bmp, 0, b.bmHeight as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if got == 0 { return None; }
    if px.chunks(4).all(|p| p[3] == px[3]) { solid(&mut px, b.bmWidth as usize); }
    Some(Px { w: b.bmWidth as u32, h: b.bmHeight as u32, px })
}
// Coming from explorer.exe a picture loses which parts are see-through: they are black then. The black reached from its sides is made see-through again.
fn solid(px: &mut [u8], w: usize) {
    for p in px.chunks_mut(4) { p[3] = 255; }
    let n = px.len() / 4;
    let mut todo: Vec<usize> = (0..n).filter(|i| i % w == 0 || i % w == w - 1 || *i < w || i + w >= n).collect();
    while let Some(i) = todo.pop() {
        if px[i * 4 + 3] == 0 || px[i * 4..i * 4 + 3].iter().any(|c| *c > 8) { continue; }
        px[i * 4..i * 4 + 4].fill(0);
        if i % w > 0 { todo.push(i - 1); } if i % w + 1 < w { todo.push(i + 1); } if i >= w { todo.push(i - w); } if i + w < n { todo.push(i + w); }
    }
}
unsafe fn invoke(cm: &IContextMenu, id: u32) -> Result<()> {
    let _ = AllowSetForegroundWindow(u32::MAX); // so what it opens may come to the front
    cm.InvokeCommand(&CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, lpVerb: PCSTR((id - 1) as usize as *const u8), nShow: 1, ..Default::default() }) // (counted from the 1 given to QueryContextMenu)
}

// for --snapshot-pop FILE win[:PATH]: the real list, nothing picked
pub fn peek() -> bool {
    unsafe { let _ = OleInitialize(None); match read() { Ok((cm, menu, list)) => { done(cm, menu); *LIST.lock().unwrap() = list; true } Err(e) => { println!("{e:?}"); false } } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn menu_words() {
        for (s, t, k) in [("&Undo Delete\tCtrl+Z", "Undo Delete", "Ctrl+Z"), ("S&ort by", "Sort by", ""), ("Cut && paste", "Cut & paste", ""), ("表示(&V)", "表示", ""), ("odd&", "odd", "")] { assert_eq!(words(s), (t.to_string(), k.to_string())); }
    }
    #[test] fn black_round_a_picture() { // 5 x 5: a white ring with black round it and in it
        let mut px: Vec<u8> = (0..25).flat_map(|i| if [6, 7, 8, 11, 13, 16, 17, 18].contains(&i) { [255, 255, 255, 0] } else { [0; 4] }).collect();
        solid(&mut px, 5);
        assert_eq!((px[3], px[6 * 4 + 3], px[12 * 4 + 3], px[24 * 4 + 3]), (0, 255, 255, 0));
    }
    #[test] fn menu_lines() {
        let it = |t: &str, id, grey, sub| Item { text: t.into(), id, grey, sub, ..Default::default() };
        let all = tidy(vec![Item::default(), it("View", 9, false, vec![it("Large icons", 17, false, vec![])]), Item::default(), Item::default(), it("Paste", 3, true, vec![]), it("Refresh", 4, false, vec![]), Item::default()]);
        let ids = |p: &str| lines_of(&all, p).into_iter().map(|l| l.1).collect::<Vec<_>>();
        assert_eq!(ids(""), ["in:0", "", "", "do:4"]); // (one dividing line, and nothing for the grey line)
        assert_eq!(ids("0"), ["in:", "", "do:17"]);
        assert!(ids("7").is_empty());
    }
    // "cargo test -- --ignored desk_refresh": asks the real desktop to refresh itself, which changes nothing
    #[test] #[ignore] fn desk_refresh() { unsafe {
        let _ = OleInitialize(None);
        let t = std::time::Instant::now();
        let (cm, menu, (list, pics)) = read().unwrap();
        println!("{} lines, {} pictures, {:?}", list.len(), pics.len(), t.elapsed());
        let r = list.iter().find(|i| i.text == "Refresh").unwrap();
        invoke(&cm, r.id).unwrap();
        done(cm, menu);
        #[link(name = "user32")] extern "system" { fn GetGuiResources(p: isize, what: u32) -> u32; }
        let held = GetGuiResources(-1, 0); // pictures and the like this program holds: reading the menu again and again must not add to them
        for _ in 0..15 { let (cm, menu, _) = read().unwrap(); done(cm, menu); }
        println!("{held} -> {}", GetGuiResources(-1, 0));
        assert!(GetGuiResources(-1, 0) < held + 15);
    } }
}
