// Installing and removing duskscape., each in one small window of its own.
// duskscape-setup.exe is duskscape.exe with the other files duskscape. needs stuck on its end (scripts\make-release.ps1 makes it). Opened, it copies itself, without
// that end, and those files to %LOCALAPPDATA%\Programs\duskscape: no administrator, nothing for other users. "duskscape.exe --uninstall" (Windows' Installed apps
// runs it) takes them out again. Neither starts the hub, so nothing here may use hub::st(), and hub::data / hub::script only after hub::set_root.
use crate::{gfx, hub::util, json::J, nsetup, Msg};
use gfx::{hex, rect};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tao::{event::{ElementState, Event, MouseButton, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, keyboard::Key};
use windows::Win32::Graphics::Direct2D::{Common::D2D_RECT_F, ID2D1RenderTarget};
use windows::core::{Interface, HSTRING};

// ---- the files on the end ----
// duskscape.exe | every file, one after another | the list: "size path" lines | MD5 of all before it (16) | the list's length (u32) | duskscape.exe's length (u64) | MARK
const MARK: &[u8; 16] = b"duskscape set1\r\n";
const LIST: &str = "installed.txt"; // what setup put in the folder, so removing (and the next setup) touches nothing else
const EXE: &str = "bin\\duskscape.exe";
const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\duskscape";
type Files = Vec<(String, Vec<u8>)>;

fn has_mark(exe: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let mut b = [0u8; 16];
    std::fs::File::open(exe).and_then(|mut f| { f.seek(SeekFrom::End(-16))?; f.read_exact(&mut b) }).is_ok() && &b == MARK
}
// a path a setup file may write: inside the folder, and never your own things
fn allowed(p: &str) -> bool {
    let l = p.to_lowercase();
    !p.is_empty() && !p.contains([':', '/']) && p.split('\\').all(|s| !s.is_empty() && s != "." && s != "..") && !l.starts_with("data\\") && l != "data" && l != "config\\apps.json" && l != LIST
}
fn unpack(all: &[u8]) -> Option<Files> {
    let end = all.len().checked_sub(44)?;
    if &all[end + 28..] != MARK || util::md5(&all[..end])[..] != all[end..end + 16] { return None; }
    let list_len = u32::from_le_bytes(all[end + 16..end + 20].try_into().ok()?) as usize;
    let mut at = usize::try_from(u64::from_le_bytes(all[end + 20..end + 28].try_into().ok()?)).ok()?;
    let list = end.checked_sub(list_len)?;
    let mut files = vec![(EXE.to_string(), all.get(..at)?.to_vec())];
    for l in std::str::from_utf8(&all[list..end]).ok()?.lines() {
        let (n, p) = l.split_once(' ')?; let to = at.checked_add(n.parse().ok()?)?;
        if !allowed(p) || to > list { return None; }
        files.push((p.to_string(), all.get(at..to)?.to_vec())); at = to;
    }
    (at == list && files.len() > 1).then_some(files)
}

// ---- where duskscape. is put ----
fn apps_page() -> &'static str { if crate::hub::util::windows_10() { "Apps & features" } else { "Installed apps" } } // (what Windows calls the list of programs)
fn target() -> PathBuf { PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Programs\\duskscape") }
// (the real folders: Windows names a running program by its real path, also where AppData was moved to another drive with a link)
fn same(a: &Path, b: &Path) -> bool { let s = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into()).to_string_lossy().trim_start_matches("\\\\?\\").trim_end_matches('\\').to_lowercase(); s(a) == s(b) }
// the folder to remove, or None: this is not a copy that setup made (the project folder, an unpacked zip), and nothing of it may be touched
fn removable(root: &Path, recorded: Option<&str>) -> bool { recorded.is_some_and(|r| !r.is_empty() && same(root, Path::new(r))) && same(root, &target()) && root.join(LIST).is_file() }
// was this copy put here by setup? Only then can the Update button replace it (hub\update.rs)
pub(crate) fn installed(root: &Path) -> bool { removable(root, util::reg_text(KEY, "InstallLocation").as_deref()) }
fn system(name: &str) -> String { format!("{}\\System32\\{name}", std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())) } // (by its full path: a program of that name beside a downloaded setup file is not run instead)
fn lines(root: &Path) -> Vec<String> { std::fs::read_to_string(root.join(LIST)).unwrap_or_default().lines().filter(|l| allowed(l)).map(|l| l.to_string()).collect() }
// something may hold a file for a moment (a virus scanner, duskscape. still ending)
fn keep_trying(mut f: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let t = Instant::now();
    loop { match f() { Err(e) if e.kind() != std::io::ErrorKind::NotFound && t.elapsed() < Duration::from_secs(8) => std::thread::sleep(Duration::from_millis(200)), r => return r } }
}
// Every file is written beside its place first and only then swapped in, duskscape.exe last: a full disk leaves the old copy as it was
fn put_files(root: &Path, files: &Files) -> Result<(), String> {
    let part = |p: &str| root.join(format!("{p}.new"));
    let drop_parts = || for (p, _) in files { let _ = std::fs::remove_file(part(p)); };
    let old = lines(root);
    // (updating: your settings are not touched, but a copy goes to data\before-update first, in case the new version ever gets them wrong)
    let keep = root.join("data\\before-update");
    let prev = root.join("data\\before-update.prev"); if keep.is_dir() { let _ = std::fs::remove_dir_all(&prev); let _ = std::fs::rename(&keep, &prev); } // (and the one before it: running setup twice must not put a bad file over the good copy)
    for p in ["data\\settings.json", "config\\apps.json"] { let from = root.join(p); if from.is_file() { if let Err(e) = std::fs::create_dir_all(&keep).and_then(|_| keep_trying(|| std::fs::write(keep.join(from.file_name().unwrap_or_default()), std::fs::read(&from)?))) { return Err(format!("Couldn't save a copy of your settings first ({e}). Nothing was changed.")); } } }
    for (p, b) in files {
        let to = part(p);
        if let Err(e) = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&to, b)) {
            drop_parts();
            return Err(format!("Couldn't write {p} ({e})."));
        }
    }
    // (the list first, old and new together: a setup that stops half way can still be removed)
    let mut both: Vec<String> = files.iter().map(|f| f.0.clone()).collect(); both.extend(old.iter().filter(|o| !files.iter().any(|f| f.0.eq_ignore_ascii_case(o))).cloned());
    std::fs::write(root.join(LIST), both.join("\r\n")).map_err(|e| { drop_parts(); format!("Couldn't write the list of files ({e}).") })?;
    for (p, _) in files.iter().skip(1).chain(files.first()) { if let Err(e) = keep_trying(|| std::fs::rename(part(p), root.join(p))) { drop_parts(); return Err(format!("Couldn't replace {p} ({e}).")); } }
    for p in both.iter().skip(files.len()) { let _ = std::fs::remove_file(root.join(p)); } // what an older duskscape. had and this one doesn't
    let _ = std::fs::write(root.join(LIST), both[..files.len()].join("\r\n"));
    Ok(())
}
// Takes out what setup put there, and with `all` your settings too; folders only when they are empty. duskscape.exe is this program and goes last (gone_after).
// Gives back what would not go.
fn take_files(root: &Path, all: bool) -> Vec<String> {
    let mut left = vec![];
    let mut gone = |what: &str, r: std::io::Result<()>| if let Err(e) = r { if e.kind() != std::io::ErrorKind::NotFound { left.push(what.to_string()); } };
    if all { for d in ["data", "config"] { gone(d, keep_trying(|| std::fs::remove_dir_all(root.join(d)))); } }
    let list = lines(root);
    for p in &list { let _ = std::fs::remove_file(root.join(format!("{p}.new"))); } // (a setup that was cut off)
    for p in list.iter().filter(|p| !p.eq_ignore_ascii_case(EXE)) { gone(p, keep_trying(|| std::fs::remove_file(root.join(p)))); }
    let mut dirs: Vec<&Path> = list.iter().flat_map(|p| Path::new(p).ancestors().skip(1)).filter(|d| !d.as_os_str().is_empty()).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count())); dirs.dedup();
    for d in dirs { let _ = std::fs::remove_dir(root.join(d)); }
    if left.is_empty() { let _ = std::fs::remove_file(root.join(LIST)); }
    left
}
// duskscape.exe can't delete itself while it runs: a hidden command line does it once this has ended, then the folders if they are empty.
// (not when duskscape. was installed again meanwhile: the list of files is back then. The paths go in as variables, so nothing in a folder's name can be read as a command)
fn gone_after(root: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new(system("cmd.exe")).raw_arg(r#"/d /v:on /c "(for /l %i in (1,1,30) do @if exist "!DUSKSCAPE_X!" ("%SystemRoot%\System32\ping.exe" -n 2 127.0.0.1 >nul & if not exist "!DUSKSCAPE_R!\installed.txt" del /f /q "!DUSKSCAPE_X!")) & rd "!DUSKSCAPE_R!\bin" & rd "!DUSKSCAPE_R!\config" & rd "!DUSKSCAPE_R!"""#)
        .env("DUSKSCAPE_X", root.join(EXE)).env("DUSKSCAPE_R", root).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
}

// ---- shortcuts and the registry (this Windows user's only) ----
fn shortcuts() -> [String; 3] { [crate::hub::system::my_folder("Desktop") + "\\duskscape..lnk", crate::hub::startup_lnk(), util::join(&[&std::env::var("APPDATA").unwrap_or_default(), "Microsoft\\Windows\\Start Menu\\Programs\\duskscape..lnk"])] }
fn link_to(lnk: &str) -> Option<PathBuf> { unsafe {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
    let mut b = [0u16; 1024]; l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?])))
} }
pub(crate) fn make_link(lnk: &str, root: &Path) -> bool { (|| unsafe {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    l.SetPath(&HSTRING::from(root.join(EXE).as_os_str()))?; l.SetWorkingDirectory(&HSTRING::from(root.as_os_str()))?;
    l.SetIconLocation(&HSTRING::from(root.join("assets\\duskscape.ico").as_os_str()), 0)?; l.SetDescription(&HSTRING::from("duskscape."))?;
    l.cast::<IPersistFile>()?.Save(&HSTRING::from(lnk), true)
})().is_ok() }
#[link(name = "advapi32", kind = "raw-dylib")] extern "system" {
    fn RegSetKeyValueW(root: isize, key: *const u16, name: *const u16, kind: u32, data: *const u8, bytes: u32) -> i32;
    fn RegDeleteTreeW(root: isize, key: *const u16) -> i32;
    fn RegDeleteKeyValueW(root: isize, key: *const u16, name: *const u16) -> i32;
}
const ME: isize = 0x8000_0001u32 as i32 as isize; // HKEY_CURRENT_USER
fn reg_put(key: &str, name: &str, text: &str) -> bool { let t = crate::wide(text); unsafe { RegSetKeyValueW(ME, crate::wide(key).as_ptr(), crate::wide(name).as_ptr(), 1, t.as_ptr() as _, (t.len() * 2) as u32) == 0 } }
fn reg_num(key: &str, name: &str, n: u32) { unsafe { RegSetKeyValueW(ME, crate::wide(key).as_ptr(), crate::wide(name).as_ptr(), 4, &n as *const u32 as _, 4); } }
pub(crate) fn reg_gone(key: &str) { unsafe { RegDeleteTreeW(ME, crate::wide(key).as_ptr()); } }
// Task Manager's own "disabled" mark for the Startup shortcut: it outlives the shortcut, and would keep a new one from starting
const STARTUP_MARKS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder";
pub(crate) fn startup_mark_gone() { unsafe { RegDeleteKeyValueW(ME, crate::wide(STARTUP_MARKS).as_ptr(), crate::wide("duskscape..lnk").as_ptr()); } }

// ...is it there? (its first byte is odd while the shortcut is switched off)
fn startup_off() -> bool {
    let (mut b, mut n) = ([0u8; 64], 64u32);
    unsafe { util::RegGetValueW(ME, crate::wide(STARTUP_MARKS).as_ptr(), crate::wide("duskscape..lnk").as_ptr(), 8, std::ptr::null_mut(), b.as_mut_ptr() as _, &mut n) == 0 && b[0] & 1 == 1 } // (8: bytes only)
}
// does Windows open duskscape. at sign-in: the shortcut is there and not switched off in Task Manager (the "Start with Windows" switch: hub\routes.rs)
pub(crate) fn starts() -> bool { util::exists(&crate::hub::startup_lnk()) && !startup_off() }
fn is_duskscape(exe: &Path) -> bool { exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("duskscape.exe")) }

// ---- a duskscape. that is running ----
// the program file of the duskscape. on the screen (the one that has the main screen, so the one /quit reaches), if any
fn live() -> Option<PathBuf> {
    let mut h = 0;
    loop {
        h = unsafe { crate::FindWindowExW(0, h, std::ptr::null(), crate::wide("duskscape.").as_ptr()) };
        if h == 0 { return None; }
        let mut pid = 0; unsafe { crate::GetWindowThreadProcessId(h, &mut pid) };
        if let Some(p) = crate::exe_of(pid).filter(|p| p.to_lowercase().ends_with("\\duskscape.exe")) { return Some(p.into()); } // (a folder window can have that title too)
    }
}
fn running(exe: &Path) -> Vec<u32> {
    let me = std::process::id();
    crate::process_tree().into_iter().filter(|p| p.0 != me && p.2 == "duskscape.exe" && crate::exe_of(p.0).is_some_and(|e| same(Path::new(&e), exe))).map(|p| p.0).collect()
}
// Closes that copy: asked first, so Quick notes are saved. `force`: one that won't go is ended (only ever the copy being replaced or removed)
fn close(exe: &Path, force: bool) -> Result<(), String> {
    let gone = |secs: u64| { let t = Instant::now(); while !running(exe).is_empty() { if t.elapsed() > Duration::from_secs(secs) { return false; } std::thread::sleep(Duration::from_millis(150)); } true };
    if live().is_some_and(|l| same(&l, exe)) { let _ = crate::net::send("/quit", true, ""); }
    let mut ok = gone(12);
    if !ok && force {
        let flag = exe.parent().and_then(|b| b.parent()).map(|r| r.join("data\\quit.flag"));
        for _ in 0..10 {
            if let Some(f) = &flag { let _ = std::fs::write(f, ""); } // (or its watchdog starts it again)
            for pid in running(exe) { unsafe { let p = crate::OpenProcess(1, 0, pid); if p != 0 { crate::TerminateProcess(p, 1); crate::CloseHandle(p); } } }
            if gone(1) { ok = true; break; }
        }
    }
    crate::show_windows_taskbar(true);
    if ok { Ok(()) } else { Err("duskscape. is still running and wouldn't close. Close it with its power button, then try again.".into()) }
}

// Started through Explorer: as you, even if setup was run as administrator (in quotes: Explorer splits at commas)
fn open(exe: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new(format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))).raw_arg(util::q(&exe.to_string_lossy())).spawn();
}

// ---- the work ----
fn com() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } }
fn install(desktop: bool, startup: bool) -> Result<(), String> {
    com();
    let files = std::env::current_exe().ok().and_then(|e| std::fs::read(e).ok()).and_then(|b| unpack(&b)).ok_or("This setup file is damaged. Download it again.")?;
    let root = target();
    if !root.is_absolute() { return Err("Windows didn't say where your programs go.".into()); }
    if let Some(l) = live() { close(&l, same(&l, &root.join(EXE)))?; }
    close(&root.join(EXE), true)?; // (one with no main screen yet, or its watchdog still ending)
    put_files(&root, &files)?;
    let at = root.to_string_lossy().into_owned();
    let exe = root.join(EXE).to_string_lossy().into_owned();
    let size = files.iter().map(|f| f.1.len()).sum::<usize>() / 1024;
    let mut ok = true;
    for (n, v) in [("DisplayName", "duskscape."), ("DisplayVersion", env!("CARGO_PKG_VERSION")), ("Publisher", "suhlair"), ("DisplayIcon", &exe), ("InstallLocation", &at), ("UninstallString", &format!("\"{exe}\" --uninstall"))] { ok &= reg_put(KEY, n, v); }
    for (n, v) in [("EstimatedSize", size as u32), ("NoModify", 1), ("NoRepair", 1)] { reg_num(KEY, n, v); }
    if !ok { return Err(format!("duskscape. is copied, but Windows didn't let it into {}. Try again.", apps_page())); }
    let [d, s, m] = shortcuts();
    let mut made = make_link(&m, &root);
    if desktop { made &= make_link(&d, &root); } else if link_to(&d).is_some_and(|t| same(&t, &root.join(EXE))) { let _ = std::fs::remove_file(&d); }
    // (off: no duskscape. opens at sign-in, the other copy that was just closed neither)
    if startup { startup_mark_gone(); made &= make_link(&s, &root); } else if link_to(&s).is_some_and(|t| is_duskscape(&t)) { let _ = std::fs::remove_file(&s); startup_mark_gone(); }
    if !made { return Err(format!("duskscape. is installed, but a shortcut couldn't be made. You can start it from {exe}")); }
    Ok(())
}
// ids with an old Windows value still to be put back (scripts\tweaks.ps1 keeps them)
fn tweaks_left(root: &Path) -> usize { std::fs::read_to_string(root.join("data\\tweaks-undo.json")).map_or(0, |t| J::parse(t.trim_start_matches('\u{feff}')).obj().len()) }
fn remove(root: &Path, all: bool, tweaks: bool) -> Result<(), String> {
    com();
    let exe = root.join(EXE);
    close(&exe, true)?;
    // Windows' own settings first, while their old values and the script are still there
    if tweaks && tweaks_left(root) > 0 {
        // (its own "failed" list, not what is left in the file: a setting changed back since keeps its record there. No answer: none were)
        let r = J::parse(&crate::hub::system::run_tweaks(&["-Undo", "all"])); let n = if r.has("tweaks") { r.get("failed").arr().len() } else { tweaks_left(root) };
        if n > 0 { return Err(format!("{n} Windows {} could not be put back. Try again and say Yes if Windows asks, or untick it to leave {}.", if n == 1 { "setting" } else { "settings" }, if n == 1 { "it as it is" } else { "them as they are" })); }
    }
    crate::hub::cursors::off(&root.to_string_lossy()).map_err(|_| "Your old mouse cursor could not be put back. Try again.".to_string())?; // (before its files go)
    // (only what points at this copy: another duskscape. on this PC keeps its own)
    for (n, l) in shortcuts().iter().enumerate() { if link_to(l).is_some_and(|t| same(&t, &exe)) { let _ = std::fs::remove_file(l); if n == 1 { startup_mark_gone(); } } }
    let ours = format!("\"{}\"", exe.to_string_lossy()).to_lowercase();
    if util::reg_text("Software\\Classes\\duskscape.theme\\shell\\open\\command", "").is_some_and(|c| c.to_lowercase().starts_with(&ours)) {
        reg_gone("Software\\Classes\\duskscape.theme");
        if util::reg_text("Software\\Classes\\.duskscapetheme", "").as_deref() == Some("duskscape.theme") { reg_gone("Software\\Classes\\.duskscapetheme"); }
    }
    let left = take_files(root, all);
    if !left.is_empty() { return Err(format!("Couldn't delete {}. Something may be using it: close other programs, then try again.", left[..left.len().min(3)].join(", "))); }
    reg_gone(KEY);
    Ok(())
}

// ---- the window ----
#[derive(Clone, Copy, PartialEq)] enum Hit { Tick(usize), Go, Close }
#[derive(Clone, PartialEq)] enum State { Ready, Working, Failed(String), Done }
struct Ui { removing: bool, state: State, ticks: Vec<(&'static str, bool)>, note: String, update: bool, hits: Vec<(D2D_RECT_F, Hit)>, mouse: Option<(f32, f32)>, down: Option<Hit>, focus: Option<Hit> }
const SIZE: (f32, f32) = (520.0, 336.0);

impl Ui {
    fn install() -> Ui {
        let root = target(); let update = root.join(LIST).is_file();
        let [d, s, _] = shortcuts(); let here = link_to(&d).is_some_and(|t| same(&t, &root.join(EXE))); let starts = link_to(&s).is_some_and(|t| is_duskscape(&t)) && !startup_off();
        let note = match live() {
            Some(l) if !same(&l, &root.join(EXE)) => format!("Another duskscape. is open, from {}. Installing closes it, and its settings stay in that folder. To bring them along, first save a backup in its Settings.", l.parent().and_then(|b| b.parent()).unwrap_or(&l).display()),
            _ if !update && root.join("data\\settings.json").is_file() => "Your settings and notes from last time are still here. duskscape. opens with them, and with its own taskbar if you had that on.".into(),
            _ if update => "This updates the duskscape. you have. Your settings and notes stay as they are.".into(),
            _ => format!("Your apps, games and music as your desktop. Its taskbar takes the place of Windows' own unless you untick it in the setup, and you can remove duskscape. any time in Windows' {}.", apps_page()),
        };
        Ui::new(false, vec![("Put a shortcut on the desktop", !update || here), ("Open duskscape. when I sign in to Windows", starts)], note, update)
    }
    fn remove(root: &Path) -> Ui {
        let mut ticks = vec![("Also delete my settings and notes", false)];
        if tweaks_left(root) > 0 { ticks.push(("Put back the Windows settings changed on the Tweaks page", true)); }
        Ui::new(true, ticks, "This closes duskscape. and takes it off your PC. Windows' own taskbar comes back. Apps you removed or switched off on the Tweaks page stay that way.".into(), false)
    }
    fn new(removing: bool, ticks: Vec<(&'static str, bool)>, note: String, update: bool) -> Ui { Ui { removing, state: State::Ready, ticks, note, update, hits: vec![], mouse: None, down: None, focus: None } }
    fn hover(&self) -> Option<Hit> { let (x, y) = self.mouse?; self.hits.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|h| h.1) }
    fn draw(&mut self, rt: &ID2D1RenderTarget) {
        let (w, h) = SIZE; let (x, iw) = (32.0, w - 64.0);
        let acc = hex("#7aa2c8", 1.0); let pill = (hex("#17171c", 1.0), hex("#ffffff14", 1.0));
        gfx::fill(rt, rect(0.0, 0.0, w, h), 0.0, hex("#101216", 1.0));
        self.hits.clear();
        let t = "Segoe UI Variable Text";
        let (Some(h1), Some(p), Some(b), Some(bb)) = (gfx::font("Segoe UI Variable Display", 800, 30.0), gfx::font(t, 400, 14.0), gfx::font(t, 400, 15.0), gfx::font(t, 600, 15.0)) else { return };
        let title = match (self.removing, &self.state) { (true, State::Done) => "Removed duskscape", (true, _) => "Remove duskscape", (_, _) if self.update => "Update duskscape", _ => "Install duskscape" };
        if let Some(l) = gfx::line(&h1, title, iw, 38.0, 0.0) {
            gfx::text(rt, &l, x, 26.0, gfx::c_text());
            if let Some(d) = gfx::line(&h1, ".", 40.0, 38.0, 0.0) { gfx::text(rt, &d, x + l.width, 26.0, acc); }
        }
        let (note, c) = match &self.state { State::Failed(e) => (e.as_str(), hex("#ffb4a8", 1.0)), State::Done => (if self.ticks.first().is_some_and(|t| t.1) { "That's it. Thanks for trying it." } else { "That's it. Your settings and notes are still in the duskscape. folder, in case you come back. Installing duskscape. again picks them up." }, gfx::c_dim()), _ => (self.note.as_str(), gfx::c_dim()) };
        if let Some((l, _)) = gfx::lines(&p, note, iw, 20.0, 0.0, 5) { gfx::text(rt, &l, x, 76.0, c); }
        if self.state != State::Done { for (i, (t, on)) in self.ticks.iter().enumerate() {
            let y = 188.0 + i as f32 * 30.0;
            nsetup::check(rt, x + 2.0, y + 3.0, *on, acc);
            if let Some(l) = gfx::line(&b, t, iw - 30.0, 22.0, 0.0) { gfx::text(rt, &l, x + 30.0, y, gfx::c_text()); self.hits.push((rect(x - 4.0, y - 3.0, 40.0 + l.width, 28.0), Hit::Tick(i))); }
        } }
        let (bw, y) = ((iw - 8.0) / 2.0, h - 68.0);
        let (go, no) = (rect(x, y, bw, 40.0), rect(x + bw + 8.0, y, bw, 40.0));
        let hov = self.hover_at(&[(go, Hit::Go), (no, Hit::Close)]);
        if self.state == State::Done { let r = rect(x, y, iw, 40.0); nsetup::button(rt, r, 12.0, "Close", &b, &bb, true, false, acc, pill); self.hits.push((r, Hit::Close)); }
        else {
            let label = match (&self.state, self.removing) { (State::Working, true) => "Removing\u{2026}", (State::Working, _) => "Installing\u{2026}", (State::Failed(_), _) => "Try again", (_, true) => "Remove", _ if self.update => "Update", _ => "Install" };
            nsetup::button(rt, go, 12.0, label, &b, &bb, true, false, acc, pill);
            nsetup::button(rt, no, 12.0, "Cancel", &b, &bb, false, hov == Some(Hit::Close) && self.state != State::Working, acc, pill);
            if self.state == State::Working { gfx::fill(rt, rect(x, y, iw, 40.0), 12.0, hex("#101216", 0.55)); }
            self.hits.push((go, Hit::Go)); self.hits.push((no, Hit::Close));
        }
        if let Some((r, _)) = self.hits.iter().find(|h| Some(h.1) == self.focus) { gfx::border(rt, rect(r.left - 3.0, r.top - 3.0, r.right - r.left + 6.0, r.bottom - r.top + 6.0), 14.0, hex("#ffffff", 0.8)); } // (Tab: where the keyboard is)
    }
    fn hover_at(&self, of: &[(D2D_RECT_F, Hit)]) -> Option<Hit> { let (x, y) = self.mouse?; of.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|h| h.1) }
    fn tab(&mut self) { let n = self.hits.len().max(1); let at = self.hits.iter().position(|h| Some(h.1) == self.focus).map_or(0, |i| (i + 1) % n); self.focus = self.hits.get(at).map(|h| h.1); }
}

// "duskscape.exe --snapshot-install FILE [update|other|working|failed|remove|removed]": the window as a picture; nothing is shown or changed
pub fn snapshot(file: &str, kind: &str) -> bool {
    let k = 1.5f32;
    let Some((bmp, rt)) = gfx::offscreen((SIZE.0 * k) as u32, (SIZE.1 * k) as u32, k) else { return false };
    let mut ui = if kind.starts_with("remove") { Ui::new(true, vec![("Also delete my settings and notes", false), ("Put back the Windows settings changed on the Tweaks page", true)], Ui::remove(Path::new("")).note, false) }
        else { Ui::new(false, vec![("Put a shortcut on the desktop", true), ("Open duskscape. when I sign in to Windows", false)], format!("Your apps, games and music as your desktop. Its taskbar takes the place of Windows' own unless you untick it in the setup, and you can remove duskscape. any time in Windows' {}.", apps_page()), false) };
    match kind {
        "update" => { ui.update = true; ui.note = "This updates the duskscape. you have. Your settings and notes stay as they are.".into(); }
        "other" => ui.note = "Another duskscape. is open, from C:\\Users\\sample\\Downloads\\duskscape-2026-12-21\\duskscape. Installing closes it, and its settings stay in that folder. To bring them along, first save a backup in its Settings.".into(),
        "working" => ui.state = State::Working, "removed" => ui.state = State::Done,
        "failed" => ui.state = State::Failed("duskscape. is still running and wouldn't close. Close it with its power button, then try again.".into()),
        _ => {}
    }
    unsafe { rt.BeginDraw(); } ui.draw(&rt);
    gfx::end(&rt) && gfx::save_png(&bmp, file)
}

#[link(name = "user32")] extern "system" { fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32; }
fn say(t: &str) { unsafe { MessageBoxW(0, crate::wide(t).as_ptr(), crate::wide("duskscape.").as_ptr(), 0x1_0030); } } // (a warning sign, in front)
// ended at once, as duskscape. itself is (main.rs leave!): a normal exit unloads the graphics DLLs, and NVIDIA's capture hook crashed in it
fn end() -> ! { unsafe { crate::TerminateProcess(-1, 0); } std::process::exit(0) }

// Looked at before duskscape. starts: is this the setup file, or a removal? Then this never comes back. Nor does it when duskscape.'s files are not here (a download
// cut short lost its end, and would have started duskscape. for real, in the Downloads folder).
pub fn check(args: &[String], home_dir: &str) {
    let removing = args.iter().any(|a| a == "--uninstall");
    let setup = !removing && std::env::current_exe().is_ok_and(|e| has_mark(&e));
    let root = PathBuf::from(home_dir);
    if removing && !removable(&root, util::reg_text(KEY, "InstallLocation").as_deref()) { say("This duskscape. was not put here by its setup, so it can't remove itself. Close it, then delete its folder."); end() }
    if removing || setup { window(removing, setup && args.iter().any(|a| a == "--update"), root) }
    if !root.join("config\\apps.default.json").is_file() || !root.join("scripts\\tweaks.ps1").is_file() { say("duskscape. can't find its files. Download duskscape-setup.exe again and open it."); end() }
}
// `update`: opened by the Update button (hub\update.rs), so it starts at once, with the shortcuts as they are
fn window(removing: bool, update: bool, root: PathBuf) -> ! {
    let title = if removing { "Remove duskscape." } else { "duskscape. setup" };
    let mut there = 0;
    loop {
        there = unsafe { crate::FindWindowExW(0, there, std::ptr::null(), crate::wide(title).as_ptr()) };
        if there == 0 { break; }
        let mut pid = 0; unsafe { crate::GetWindowThreadProcessId(there, &mut pid) };
        if pid != std::process::id() && crate::exe_of(pid).is_some_and(|e| is_duskscape(Path::new(&e)) || has_mark(Path::new(&e))) { unsafe { crate::SetForegroundWindow(there); } end() }
    } // (one at a time)
    com();
    let _ = std::env::set_current_dir(std::env::temp_dir()); // (a program's working folder can't be deleted)
    if removing { crate::hub::set_root(root.to_string_lossy().into_owned()); } // (run_tweaks reads the script and the old values from there)
    crate::PINNED.store(false, std::sync::atomic::Ordering::Relaxed); // (a main window of duskscape.'s is kept at the back: not this one)
    let mut ui = if removing { Ui::remove(&root) } else { Ui::install() };
    let update = update && ui.update; let mut at_once = update;
    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let (area, k) = crate::monitors().first().map_or((crate::Rect { l: 0, t: 0, r: 1280, b: 720 }, 1.0), |s| (s.work, s.dpi as f32 / 96.0));
    let (pw, ph) = ((SIZE.0 * k) as i32, (SIZE.1 * k) as i32);
    let (window, hwnd) = crate::nbar::native_window(&event_loop, title, crate::nsnap::centred(area, pw, ph), crate::Kind::Main, false);
    let own_edge = unsafe {
        crate::DwmSetWindowAttribute(hwnd, 33, &2u32, 4); let own_edge = crate::DwmSetWindowAttribute(hwnd, 34, &0x0036_3030u32, 4) != 0; // rounded corners, a faint edge (Windows 10 knows neither: the edge is drawn below, as npop.rs does)
        crate::SetWindowLongPtrW(hwnd, -16, 0x8000_0000u32 as isize | 0x0200_0000);
        crate::SetWindowPos(hwnd, crate::HWND_TOP, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0020 | 0x0040); crate::SetForegroundWindow(hwnd);
        own_edge
    };
    let mut hrt: Option<gfx::Surface> = None;
    let root = std::sync::Arc::new(root);
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let mut did: Option<Hit> = std::mem::take(&mut at_once).then_some(Hit::Go);
        match event {
            Event::UserEvent(Msg::Net(_, _, why)) => {
                if why.is_empty() {
                    if !removing { open(&target().join(EXE)); end() }
                    ui.state = State::Done; ui.focus = None;
                } else { ui.state = State::Failed(String::from_utf8_lossy(&why).into_owned()); }
                window.request_redraw();
            }
            Event::LoopDestroyed => { if ui.state == State::Done { gone_after(&root); } end() }
            Event::RedrawRequested(_) => {
                if hrt.is_none() { hrt = gfx::surface(hwnd, pw as u32, ph as u32, k); }
                if let Some(rt) = hrt.as_ref().map(|r| r.rt()) { unsafe { rt.BeginDraw(); } ui.draw(&rt); if own_edge { gfx::border(&rt, rect(0.0, 0.0, pw as f32 / k, ph as f32 / k), 0.0, hex("#303036", 1.0)); } if !gfx::end(&rt) { hrt = None; window.request_redraw(); } }
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => did = Some(Hit::Close),
                WindowEvent::CursorMoved { position, .. } => {
                    let was = ui.hover(); ui.mouse = Some((position.x as f32 / k, position.y as f32 / k)); let now = ui.hover();
                    if was != now { window.set_cursor_icon(if now.is_some() { tao::window::CursorIcon::Hand } else { tao::window::CursorIcon::Default }); window.request_redraw(); }
                }
                WindowEvent::CursorLeft { .. } => { ui.mouse = None; window.request_redraw(); }
                WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => { ui.focus = None; ui.down = ui.hover(); if ui.down.is_none() { let _ = window.drag_window(); } window.request_redraw(); }
                WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => { let d = ui.down.take(); if d == ui.hover() { did = d; } }
                WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => match event.logical_key {
                    Key::Escape => did = Some(Hit::Close),
                    Key::Tab => { ui.tab(); window.request_redraw(); }
                    Key::Space if !event.repeat => did = ui.focus,
                    Key::Enter if !event.repeat => did = Some(ui.focus.filter(|f| !matches!(f, Hit::Tick(_))).unwrap_or(if ui.state == State::Done { Hit::Close } else { Hit::Go })),
                    _ => {}
                },
                _ => {}
            },
            _ => {}
        }
        if ui.state == State::Working { return; } // (nothing stops it half way)
        match did {
            Some(Hit::Close) => { if ui.state == State::Done { gone_after(&root); } if update && live().is_none() { open(&target().join(EXE)); } end() } // (an update that failed: the duskscape. it closed comes back)
            Some(Hit::Tick(i)) => { if let Some(t) = ui.ticks.get_mut(i) { t.1 = !t.1; } window.request_redraw(); }
            Some(Hit::Go) => {
                ui.state = State::Working; window.request_redraw();
                let on = |i: usize| ui.ticks.get(i).is_some_and(|t| t.1);
                let (a, b, proxy, root) = (on(0), on(1), proxy.clone(), root.clone());
                std::thread::spawn(move || {
                    let r = std::panic::catch_unwind(|| if removing { remove(&root, a, b) } else { install(a, b) }).unwrap_or_else(|_| Err("Something went wrong. Try again.".into()));
                    let _ = proxy.send_event(Msg::Net(0, String::new(), r.err().unwrap_or_default().into_bytes()));
                });
            }
            None => {}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut b = b"MZ the program".to_vec(); let n = b.len() as u64;
        for f in files { b.extend_from_slice(f.1); }
        let list: String = files.iter().map(|f| format!("{} {}\n", f.1.len(), f.0)).collect(); b.extend_from_slice(list.as_bytes());
        let sum = util::md5(&b); b.extend_from_slice(&sum); b.extend_from_slice(&(list.len() as u32).to_le_bytes()); b.extend_from_slice(&n.to_le_bytes()); b.extend_from_slice(MARK); b
    }
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("duskscape-install-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn a_setup_file_is_read_and_a_bad_one_refused() {
        let good = pack(&[("scripts\\a b.ps1", b"one"), ("config\\apps.default.json", b"{}")]);
        let f = unpack(&good).unwrap();
        assert_eq!(f[0], (EXE.to_string(), b"MZ the program".to_vec())); assert_eq!(f[1], ("scripts\\a b.ps1".to_string(), b"one".to_vec())); assert_eq!(f.len(), 3);
        let mut bad = good.clone(); bad[3] ^= 1; assert!(unpack(&bad).is_none()); // a changed byte
        for cut in [0, 10, 43, 44, good.len() - 1] { assert!(unpack(&good[..cut]).is_none()); }
        for p in ["..\\x", "a\\..\\..\\x", "C:\\x", "\\x", "a/b", "data\\settings.json", "Data\\x", "config\\apps.json", "installed.txt", ""] { assert!(unpack(&pack(&[(p, b"x")])).is_none(), "{p}"); }
    }
    #[test]
    fn installing_updating_and_removing_keep_what_is_yours() {
        let d = dir("files"); let has = |p: &str| d.join(p).exists();
        let v1 = unpack(&pack(&[("scripts\\old.ps1", b"1"), ("themes\\example.duskscapetheme", b"t"), ("config\\apps.default.json", b"{}")])).unwrap();
        put_files(&d, &v1).unwrap();
        std::fs::create_dir_all(d.join("data")).unwrap();
        for (p, t) in [("data\\settings.json", "mine"), ("config\\apps.json", "mine"), ("themes\\my own.duskscapetheme", "mine")] { std::fs::write(d.join(p), t).unwrap(); }
        put_files(&d, &unpack(&pack(&[("scripts\\new.ps1", b"2"), ("themes\\example.duskscapetheme", b"t2"), ("config\\apps.default.json", b"{}")])).unwrap()).unwrap();
        assert!(!has("scripts\\old.ps1") && has("scripts\\new.ps1") && !has("scripts\\new.ps1.new")); assert_eq!(std::fs::read_to_string(d.join("themes\\example.duskscapetheme")).unwrap(), "t2");
        for p in ["settings.json", "apps.json"] { assert_eq!(std::fs::read_to_string(d.join("data\\before-update").join(p)).unwrap(), "mine"); } // (a copy, made first)
        assert!(take_files(&d, false).is_empty());
        assert!(has("data\\settings.json") && has("config\\apps.json") && has("themes\\my own.duskscapetheme") && has(EXE) && !has("scripts") && !has("config\\apps.default.json") && !has(LIST));
        put_files(&d, &v1).unwrap(); assert!(take_files(&d, true).is_empty());
        assert!(!has("data") && !has("config") && has("themes\\my own.duskscapetheme")); // (even then: a file nobody said to delete)
        let _ = std::fs::remove_dir_all(&d);
    }
    // after scripts\make-release.ps1: cargo test --release -- --ignored the_made_setup_file
    #[test] #[ignore]
    fn the_made_setup_file_opens() {
        let up = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap(); let setup = up.join("release\\duskscape-setup.exe");
        assert!(has_mark(&setup));
        for (p, b) in unpack(&std::fs::read(setup).unwrap()).unwrap() { assert!(std::fs::read(up.join(&p)).unwrap() == b, "{p}"); }
    }
    #[test]
    fn only_a_folder_setup_made_can_be_removed() {
        let d = dir("not ours"); std::fs::write(d.join(LIST), "").unwrap();
        assert!(!removable(&d, Some(&d.to_string_lossy()))); // not where setup puts it
        assert!(!removable(&target(), None)); assert!(!removable(&target(), Some(""))); assert!(!removable(&target(), Some("C:\\elsewhere")));
        assert!(same(Path::new("C:\\A\\b\\"), Path::new("c:\\a\\B")));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_shortcut_says_where_it_points() {
        com(); let d = dir("lnk \u{17c}\u{f3}\u{142}"); std::fs::create_dir_all(d.join("bin")).unwrap(); std::fs::write(d.join(EXE), "x").unwrap();
        let l = d.join("duskscape..lnk").to_string_lossy().into_owned();
        assert!(make_link(&l, &d)); assert!(same(&link_to(&l).unwrap(), &d.join(EXE))); assert!(link_to(&d.join("none.lnk").to_string_lossy()).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn the_program_and_its_empty_folders_go_afterwards() {
        let d = dir("gone & away"); std::fs::create_dir_all(d.join("bin")).unwrap(); std::fs::create_dir_all(d.join("config")).unwrap(); std::fs::write(d.join(EXE), "x").unwrap();
        gone_after(&d);
        let t = Instant::now(); while d.exists() && t.elapsed() < Duration::from_secs(20) { std::thread::sleep(Duration::from_millis(100)); }
        assert!(!d.exists());
    }
}
