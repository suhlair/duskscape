// ---- The PC itself: stats, PC tweaks, file scans, old temp files, what fills C:, the weather and to-do widgets, taskbar
// pins, and finding this person's apps, games and folders on a first run. (Was hub\system.js, cache.js, scans.js,
// extras.js, pins.js, setup.js and detect.js.)
use super::util::*;
use super::{data, games, script, st, WALKED};
use crate::json::J;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::{sync::Mutex, time::{Duration, Instant}};


// ---- PC stats: processor, memory and disk from Windows, graphics card from NVIDIA's own tool ----
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    fn GlobalMemoryStatusEx(m: *mut [u64; 8]) -> i32;
    fn GetDiskFreeSpaceExW(dir: *const u16, free_for_me: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
}
// The drives inside this PC (fixed ones only), C: first, sizes in GB as stats() gives them. Only asked when the page opens: asking can wake a sleeping disk
pub fn drives() -> J {
    let mask = unsafe { GetLogicalDrives() };
    let mut letters: Vec<char> = ('A'..='Z').enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|d| d.1).collect();
    letters.sort_by_key(|&d| d != 'C');
    J::Arr(letters.into_iter().filter_map(|d| {
        let (dir, mut total, mut free) = (crate::wide(&format!("{d}:\\")), 0u64, 0u64);
        if unsafe { GetDriveTypeW(dir.as_ptr()) } != 3 || unsafe { GetDiskFreeSpaceExW(dir.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) } == 0 || total < 1 << 30 { return None; } // (under 1 GB: a hidden system part, not a drive anyone uses)
        Some(obj(vec![("d", J::Str(format!("{d}:"))), ("total", J::Num((total as f64 / 1073741824.0).round())), ("free", J::Num((free as f64 / 1073741824.0).round()))]))
    }).take(8).collect())
}
// bytes free on the disk that folder is on (0: not known)
pub fn disk_free(dir: &str) -> u64 { let (mut a, mut b, mut c) = (0, 0, 0); unsafe { GetDiskFreeSpaceExW(crate::wide(dir).as_ptr(), &mut a, &mut b, &mut c) }; a }
// processor time since Windows started: (idle, all of it)
pub fn cpu_times() -> (u64, u64) { let (mut i, mut k, mut u) = (0, 0, 0); unsafe { GetSystemTimes(&mut i, &mut k, &mut u) }; (i, k + u) } // (kernel time includes the idle time)
pub fn stats() -> J {
    let mut s = vec![];
    let (dir, mut total, mut free): (Vec<u16>, u64, u64) = ("C:\\\0".encode_utf16().collect(), 0, 0);
    if unsafe { GetDiskFreeSpaceExW(dir.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) } != 0 { s.push(("diskTotal", J::Num((total as f64 / 1073741824.0).round()))); s.push(("diskFree", J::Num((free as f64 / 1073741824.0).round()))); }
    let now = cpu_times();
    let was = std::mem::replace(&mut st().cpu, now);
    let (idle, all) = (now.0.saturating_sub(was.0) as f64, now.1.saturating_sub(was.1) as f64);
    let mut m = [0u64; 8]; m[0] = 64; // MEMORYSTATUSEX: its size and the load in the first 8 bytes, then all of the memory, then what is free
    unsafe { GlobalMemoryStatusEx(&mut m) };
    let (ram, free) = (m[1] as f64, m[2] as f64);
    s.push(("cpu", J::Num(if all > 0.0 { js_round(100.0 * (1.0 - idle / all)) } else { 0.0 })));
    s.push(("ram", J::Num(js_round(100.0 * (1.0 - free / ram.max(1.0)))))); s.push(("ramGb", J::Num(((ram - free) / 1073741824.0 * 10.0).round() / 10.0))); s.push(("ramTotal", J::Num((ram / 1073741824.0).round())));
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static MISSES: AtomicU32 = AtomicU32::new(0);   // times in a row nvidia-smi could not be started at all: after 3 it is asked once a minute (no NVIDIA card); a timeout or odd answer is not a miss
    static RETRY: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);   // when the 3rd miss (or the last retry) happened
    static LAST: std::sync::Mutex<(Vec<Option<f64>>, Option<Instant>)> = std::sync::Mutex::new((Vec::new(), None));   // the last good gpu and temperature and when, kept for 30s when a read fails
    let skip = MISSES.load(Relaxed) >= 3 && RETRY.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed().as_secs() < 60);
    let (ok, out) = if skip { (false, String::new()) } else { match run_opt("nvidia-smi", &["--query-gpu=utilization.gpu,temperature.gpu", "--format=csv,noheader,nounits"], &[], 2500) {
        Some(r) => { MISSES.store(0, Relaxed); r }
        None => { if MISSES.fetch_add(1, Relaxed) + 1 >= 3 { *RETRY.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now()); } (false, String::new()) } } };
    let mut n: Vec<Option<f64>> = if ok { out.lines().next().unwrap_or("").split(',').map(|x| if js_trim(x).is_empty() { Some(0.0) } else { js_trim(x).parse::<f64>().ok().filter(|n| n.is_finite()) }).collect() } else { vec![] };
    { let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
      if n.first().is_some_and(|g| g.is_some()) { *last = (n.clone(), Some(Instant::now())); } else { n = if last.1.is_some_and(|t| t.elapsed().as_secs() < 30) { last.0.clone() } else { vec![] }; } }
    s.push(("gpu", n.first().cloned().flatten().map_or(J::Null, J::Num))); s.push(("gpuTemp", n.get(1).cloned().flatten().map_or(J::Null, J::Num)));
    let (down, up, cores, disk) = extra_stats();
    s.push(("netDown", J::Num(down))); s.push(("netUp", J::Num(up))); s.push(("cores", J::Arr(cores.into_iter().map(J::Num).collect())));
    if let Some(d) = disk { s.push(("diskBusy", J::Num(d))); }
    s.push(("uptime", J::Num((unsafe { GetTickCount64() } / 1000) as f64)));
    let mut b = [0u8; 12]; // SYSTEM_POWER_STATUS: AC line, battery flag, percent, ...; flag 128 = no battery, percent 255 = unknown
    if unsafe { GetSystemPowerStatus(b.as_mut_ptr()) } != 0 && b[1] & 128 == 0 && b[2] <= 100 { s.push(("battery", J::Num(b[2] as f64))); s.push(("charging", J::Bool(b[1] & 8 != 0))); }
    obj(s)
}
#[link(name = "kernel32")]
extern "system" {
    fn GetTickCount64() -> u64;
    fn GetSystemPowerStatus(p: *mut u8) -> i32;
    fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *const u8, disp: u32, flags: u32, tmpl: isize) -> isize;
    fn DeviceIoControl(h: isize, code: u32, inp: *const u8, inl: u32, out: *mut u8, outl: u32, ret: *mut u32, ov: *const u8) -> i32;
    fn CloseHandle(h: isize) -> i32;
}
#[link(name = "iphlpapi")]
extern "system" { fn GetIfTable(t: *mut u8, size: *mut u32, order: i32) -> u32; }
#[link(name = "ntdll")]
extern "system" { fn NtQuerySystemInformation(class: u32, buf: *mut u8, len: u32, ret: *mut u32) -> i32; }
// what the last /stats saw, for the differences: (when, [(adapter, bytes in, bytes out)], [(core idle, core all)], (disk idle, disk query time))
static PREV: std::sync::Mutex<Option<(Instant, Vec<(u32, u32, u32)>, Vec<(i64, i64)>, Option<(i64, i64)>)>> = std::sync::Mutex::new(None);
fn rd32(b: &[u8], at: usize) -> u32 { b.get(at..at + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])) }
fn rd64(b: &[u8], at: usize) -> i64 { b.get(at..at + 8).map_or(0, |x| i64::from_le_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]])) }
// The network cards that are up: (adapter, bytes in, bytes out). MIB_IFTABLE: a count, then 860-byte rows; type at 516, state at 544 (4, 5 = up), octets in at 552, out at 576.
// Left out: loopback (24) and tunnels (23, 53, 131: a VPN's traffic passes a real card too). A VPN that calls itself an ordinary network card is still counted twice.
fn cards(t: &[u8]) -> Vec<(u32, u32, u32)> {
    let (mut nics, mut seen) = (vec![], vec![]);
    for i in 0..(rd32(t, 0) as usize).min(256) { let o = 4 + i * 860; if !matches!(rd32(t, o + 516), 23 | 24 | 53 | 131) && matches!(rd32(t, o + 544), 4 | 5) {
        let (addr, i, u) = (rd64(t, o + 532), rd32(t, o + 552), rd32(t, o + 576));   // Windows lists one card several times (its filter and scheduler rows, same address at 532): counted once, or the speed shows several times too high
        let k = if addr != 0 { (addr, 0, 0) } else { (0, i, u) };   // (no address: the same counts are the same one)
        if !seen.contains(&k) { seen.push(k); nics.push((rd32(t, o + 512), i, u)); } } }
    nics
}
// (bytes/s down, bytes/s up, each core's busy %, physical disk 0's busy %): all from Windows' own counters, nothing started; the first reading has no difference yet: 0
fn extra_stats() -> (f64, f64, Vec<f64>, Option<f64>) {
    let mut size = 0u32; unsafe { GetIfTable(std::ptr::null_mut(), &mut size, 0) };
    let mut t = vec![0u8; (size as usize).clamp(4, 1 << 20)]; let mut size = t.len() as u32;
    let nics = if unsafe { GetIfTable(t.as_mut_ptr(), &mut size, 0) } == 0 { cards(&t) } else { vec![] };
    let mut p = vec![0u8; 48 * 256]; let mut got = 0u32; // SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION, 48 bytes each: idle, kernel (idle included), user
    let cores: Vec<(i64, i64)> = if unsafe { NtQuerySystemInformation(8, p.as_mut_ptr(), p.len() as u32, &mut got) } >= 0 { (0..(got as usize / 48).min(256)).map(|i| (rd64(&p, i * 48), rd64(&p, i * 48 + 8) + rd64(&p, i * 48 + 16))).collect() } else { vec![] };
    let name: Vec<u16> = "\\\\.\\PhysicalDrive0\0".encode_utf16().collect(); let mut dp = [0u8; 88]; let mut r = 0u32; // DISK_PERFORMANCE: idle time at 32, query time at 56 (100 ns)
    let h = unsafe { CreateFileW(name.as_ptr(), 0, 3, std::ptr::null(), 3, 0, 0) };
    let disk = if h != -1 { let ok = unsafe { DeviceIoControl(h, 0x70020, std::ptr::null(), 0, dp.as_mut_ptr(), 88, &mut r, std::ptr::null()) } != 0; unsafe { CloseHandle(h) }; if ok { Some((rd64(&dp, 32), rd64(&dp, 56))) } else { None } } else { None };
    let now = Instant::now();
    let was = PREV.lock().unwrap_or_else(|e| e.into_inner()).replace((now, nics.clone(), cores.clone(), disk));
    let Some((at, onics, ocores, odisk)) = was else { return (0.0, 0.0, vec![0.0; cores.len()], disk.map(|_| 0.0)) };
    let secs = now.duration_since(at).as_secs_f64().max(0.2);
    let (mut d, mut u) = (0u64, 0u64);
    for (i, a, b) in &nics { if let Some((_, oa, ob)) = onics.iter().find(|n| n.0 == *i) { d += a.wrapping_sub(*oa) as u64; u += b.wrapping_sub(*ob) as u64; } } // (32-bit counters wrap: the difference is taken wrapping)
    let busy = |idle: i64, all: i64| if all > 0 { js_round((100.0 * (1.0 - idle as f64 / all as f64)).clamp(0.0, 100.0)) } else { 0.0 };
    let c = cores.iter().enumerate().map(|(i, (a, b))| ocores.get(i).map_or(0.0, |(oa, ob)| busy(a - oa, b - ob))).collect();
    (js_round(d as f64 / secs), js_round(u as f64 / secs), c, disk.map(|(a, b)| odisk.map_or(0.0, |(oa, ob)| busy(a - oa, b - ob))))
}
// Power buttons. Fixed commands only; the page asks "Sure?" before calling these.
pub fn power(what: &str) -> bool {
    match what {
        "lock" => spawn("rundll32.exe", &["user32.dll,LockWorkStation"]),
        "sleep" => spawn("powershell", &["-NoProfile", "-Command", "Add-Type -AssemblyName System.Windows.Forms; [void][Windows.Forms.Application]::SetSuspendState(\"Suspend\", $false, $false)"]),
        "restart" => spawn("shutdown", &["/r", "/t", "0"]),
        "shutdown" => spawn("shutdown", &["/s", "/t", "0"]),
        "signout" => spawn("shutdown", &["/l"]),
        _ => return false,
    }
    true
}
// PC tweaks (extra). The page sends only ids; scripts\tweaks.ps1 owns what each id does and keeps the undo record.
pub fn run_tweaks(args: &[&str]) -> String {
    // two changing runs at once could overwrite each other's undo file (the read-only lists may run together)
    static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = if ["-List", "-Check", "-Startup", "-Apps", "-Hardware"].contains(&args.first().copied().unwrap_or("")) { None } else { Some(BUSY.lock().unwrap_or_else(|e| e.into_inner())) };
    let (file, undo) = (script("tweaks.ps1"), data("tweaks-undo.json"));
    let mut all = vec!["-File", &file, "-UndoFile", &undo]; all.extend_from_slice(args);
    let out = ps(&all, &[], if _one.is_some() { 3600000 } else { 180000 }).1; // (a change may wait on the admin prompt or remove apps for minutes: cut off at 3, its admin copy ran on with no undo kept; net.rs waits an hour)
    if js_trim(&out).is_empty() { "{\"error\":true}".into() } else { js_trim(&out).to_string() }
}
// ---- The programs running, read inside duskscape. (was a PowerShell Get-Process each time). The answers keep Get-Process's own names, order and
// choice of window: /kill, /memkill and Game mode's saved list match on them. ----
#[link(name = "kernel32")]
extern "system" { fn LCMapStringW(locale: u32, flags: u32, src: *const u16, len: i32, dst: *mut u8, size: i32) -> i32; }
pub struct Proc { pub id: u32, pub parent: u32, pub exe: String, name: String, mem: f64 } // exe: the file name as Windows gives it, name: as shown
fn running() -> Vec<Proc> {
    static ONE: Mutex<()> = Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); // (one at a time: hundreds of names each, and two lists made at once (the System page and "What's using memory") left the heap about 4 MB bigger for good)
    let mut l = all_running();
    l.sort_by_cached_key(|p| { // by name as Windows sorts words (capitals the same), then by number
        let (w, mut k): (Vec<u16>, _) = (p.name.encode_utf16().collect(), [0u8; 4096]);
        let n = unsafe { LCMapStringW(0x400, 0x401, w.as_ptr(), w.len() as i32, k.as_mut_ptr(), 4096) }; (k[..n.max(0) as usize].to_vec(), p.id)
    });
    l
}
pub fn all_running() -> Vec<Proc> { // (as Windows lists them)
    static SIZE: AtomicUsize = AtomicUsize::new(1 << 19); let mut size = SIZE.load(Relaxed); // (550 programs take 1.4 MB; one too small costs a second read, so what the last one took is remembered)
    for _ in 0..6 {
        let mut b = vec![0u8; size]; let mut got = 0u32;
        let r = unsafe { NtQuerySystemInformation(5, b.as_mut_ptr(), b.len() as u32, &mut got) };
        if r >= 0 {
            SIZE.store(got as usize + (1 << 16), Relaxed);
            return read_procs(&b, b.as_ptr() as usize);
        }
        if r as u32 != 0xC000_0004 { break; } // (that one: the list did not fit)
        size = (got as usize + (1 << 16)).max(size * 2);
    }
    vec![]
}
// SYSTEM_PROCESS_INFORMATION rows: where the next one starts at 0, the name's length in bytes at 56 and its address (inside this same block, which is at `base`) at 64, its number at 80, its starter's at 88, its memory in use at 144
fn read_procs(b: &[u8], base: usize) -> Vec<Proc> {
    let (mut l, mut at) = (vec![], 0);
    while at + 152 <= b.len() {
        let id = rd32(b, at + 80);
        let name = (rd64(b, at + 64) as usize).checked_sub(base).and_then(|o| b.get(o..)?.get(..(rd32(b, at + 56) & 0xFFFF) as usize)).unwrap_or(&[]);
        let exe = String::from_utf16_lossy(&name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
        l.push(Proc { id, parent: rd32(b, at + 88), name: shown_name(id, &exe), exe, mem: rd64(b, at + 144) as f64 });
        match rd32(b, at) { 0 => break, n => at += n as usize }
    }
    l
}
// Get-Process's ProcessName: no folder, no ".exe" (only that ending goes), its own capitals; a nameless one is Idle, System or its number
fn shown_name(id: u32, exe: &str) -> String {
    let n = exe.rsplit('\\').next().unwrap_or("");
    let n = match n.rfind('.') { Some(i) if n[i..].eq_ignore_ascii_case(".exe") => &n[..i], _ => n };
    match (n, id) { ("", 0) => "Idle".into(), ("", 4) => "System".into(), ("", _) => id.to_string(), _ => n.into() }
}
// Get-Process's Description: what the program's file says it is; none when Windows won't tell which file it is, or the file has no such part
fn description(id: u32) -> J {
    static SEEN: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None); // by file. shortcut: an app updated in place keeps its old one until duskscape. starts again, look at the file's date if that ever shows
    let Some(file) = crate::exe_of(id) else { return J::Null };
    let seen = SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&file).cloned());
    let d = seen.unwrap_or_else(|| { let d = file_description(&file); SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(file, d.clone()); d });
    d.map_or(J::Null, |d| J::s(&d))
}
fn file_description(file: &str) -> Option<String> {
    use windows::{core::PCWSTR, Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW}};
    let name = crate::wide(file);
    let mut b = vec![0u8; unsafe { GetFileVersionInfoSizeW(PCWSTR(name.as_ptr()), None) } as usize];
    if b.is_empty() { return None; }
    unsafe { GetFileVersionInfoW(PCWSTR(name.as_ptr()), None, b.len() as u32, b.as_mut_ptr() as _) }.ok()?;
    let ask = |what: &str| { let (mut p, mut n) = (std::ptr::null_mut(), 0u32); (unsafe { VerQueryValueW(b.as_ptr() as _, PCWSTR(crate::wide(what).as_ptr()), &mut p, &mut n) }.as_bool() && !p.is_null()).then_some((p as *const u16, n as usize)) };
    let text = |lang: u32, key: &str| ask(&format!("\\StringFileInfo\\{lang:08X}\\{key}")).map_or(String::new(), |(p, n)| { let w = unsafe { std::slice::from_raw_parts(p, n) }; String::from_utf16_lossy(w.split(|c| *c == 0).next().unwrap_or(&[])) });
    let own = ask("\\VarFileInfo\\Translation").filter(|t| t.1 >= 4).map_or(0x0409_04E4, |(p, _)| unsafe { (*p as u32) << 16 | *p.add(1) as u32 }); // (its length is in bytes)
    let langs = [own, 0x0409_04B0, 0x0409_04E4, 0x0409_0000]; // the file's own language, then English as .NET tries it: the first that has a version
    Some(text(langs.into_iter().find(|l| !text(*l, "FileVersion").is_empty()).unwrap_or(langs[3]), "FileDescription"))
}
// Each program's main window, by its number, as .NET picks it: the topmost one that shows and belongs to no other window
fn main_windows() -> HashMap<u32, isize> {
    unsafe extern "system" fn each(h: isize, to: isize) -> i32 { unsafe {
        let mut pid = 0;
        if crate::IsWindowVisible(h) != 0 && crate::GetWindow(h, 4) == 0 { crate::GetWindowThreadProcessId(h, &mut pid); (*(to as *mut HashMap<u32, isize>)).entry(pid).or_insert(h); }
        1
    } }
    let mut m = HashMap::new(); unsafe { crate::EnumWindows(each, &mut m as *mut _ as isize) }; m
}
// Get-Process's Responding, asked the same way: a message that does nothing, at most 5s, given up at once on one Windows knows to hang
fn responds(h: isize) -> bool { let mut r = 0isize; unsafe { crate::SendMessageTimeoutW(h, 0, 0, 0, 2, 5000, &mut r) != 0 } }
// System page > Memory: the programs using the most, all their processes added up (the 18 biggest)
pub fn memory_use() -> J {
    let procs = running(); let list = most_memory(&procs);
    st().mem_list = list.iter().map(|p| p.0.to_lowercase()).collect();
    J::Arr(list.into_iter().map(|(n, first, m, c)| obj(vec![("n", J::s(n)), ("d", description(first)), ("m", J::Num(m)), ("c", J::Num(c)), ("x", J::Bool(can_end(n)))])).collect()) // x: End task offered
}
// (name, the number of its first process, memory, how many processes), capitals not counting
fn most_memory(procs: &[Proc]) -> Vec<(&str, u32, f64, f64)> {
    let mut at: HashMap<String, usize> = HashMap::new(); let mut l: Vec<(&str, u32, f64, f64)> = vec![];
    for p in procs { let i = *at.entry(p.name.to_lowercase()).or_insert(l.len()); if i == l.len() { l.push((&p.name, p.id, 0.0, 0.0)); } l[i].2 += p.mem; l[i].3 += 1.0; }
    l.sort_by(|a, b| b.2.total_cmp(&a.2)); l.truncate(18); l
}
// Programs End task never offers or ends: duskscape. itself and the parts of Windows the PC can't run without
const KEEP: &[&str] = &["duskscape", "system", "idle", "registry", "secure system", "memory compression", "smss", "csrss", "wininit", "winlogon", "services", "lsass", "lsaiso", "svchost", "dwm", "fontdrvhost", "sihost", "ctfmon", "explorer", "spoolsv", "audiodg", "conhost", "taskhostw", "runtimebroker", "dllhost", "searchhost", "searchapp", "startmenuexperiencehost", "shellexperiencehost", "textinputhost", "msmpeng", "nissrv", "securityhealthservice", "smartscreen", "wudfhost", "vmmem", "vmmemwsl"];
pub fn can_end(name: &str) -> bool { !name.is_empty() && !KEEP.contains(&name.to_lowercase().as_str()) }
// Programs with a window that the list leaves out: duskscape. and parts of Windows
const NOT_LISTED: &[&str] = &["duskscape", "explorer", "textinputhost", "applicationframehost", "systemsettings"];
pub fn open_windows() -> J {
    let (procs, wins) = (running(), main_windows());
    let shown: Vec<(&Proc, isize, String)> = procs.iter().filter(|p| p.id != std::process::id() && !NOT_LISTED.contains(&p.name.to_lowercase().as_str())).filter_map(|p| { // (never asks duskscape.'s own window its title: that waits for the drawing thread)
        let h = *wins.get(&p.id)?; let mut t = [0u16; 2048];
        let n = unsafe { crate::GetWindowTextW(h, t.as_mut_ptr(), 2048) }; (n > 0).then(|| (p, h, String::from_utf16_lossy(&t[..n as usize])))
    }).collect();
    let mem: HashMap<u32, f64> = procs.iter().map(|p| (p.id, p.mem)).collect();
    let tree: Vec<(u32, u32, String)> = procs.iter().map(|p| (p.id, p.parent, p.exe.to_lowercase())).collect();
    let sums = whole_apps(&shown.iter().map(|s| s.0.id).collect::<Vec<_>>(), &tree, &mem);
    let list = J::Arr(shown.iter().zip(sums).map(|((p, h, title), m)| obj(vec![("Id", J::Num(p.id as f64)), ("ProcessName", J::s(&p.name)), ("MainWindowTitle", J::s(title)),
        ("Responding", J::Bool(responds(*h))), ("Description", description(p.id)), ("WorkingSet64", J::Num(m))])).collect());
    st().proc_list = list.clone();
    list
}
// The memory of each app with a window (`rows`, by process number) with its helpers' added: a browser is one process with
// the window and dozens without. A helper has the app's own name and counts for the window process that started it (or
// that started its starter); one whose starter is gone counts for the first of that name.
fn whole_apps(rows: &[u32], tree: &[(u32, u32, String)], mem: &HashMap<u32, f64>) -> Vec<f64> {
    let by: HashMap<u32, (u32, &str)> = tree.iter().map(|p| (p.0, (p.1, p.2.as_str()))).collect();
    let mut sums: Vec<f64> = rows.iter().map(|r| mem.get(r).copied().unwrap_or(0.0)).collect();
    for (pid, _, name) in tree.iter().filter(|p| !rows.contains(&p.0)) {
        let (mut at, mut row) = (*pid, None);
        for _ in 0..16 { // (a number used again can make a loop)
            let Some(up) = by.get(&at).map(|p| p.0).filter(|u| by.get(u).is_some_and(|p| p.1 == name.as_str())) else { break };
            row = rows.iter().position(|r| *r == up); if row.is_some() { break; }
            at = up;
        }
        if let Some(i) = row.or_else(|| rows.iter().position(|r| by.get(r).is_some_and(|p| p.1 == name.as_str()))) { sums[i] += mem.get(pid).copied().unwrap_or(0.0); }
    }
    sums
}

// ---- Settings > Tools: the biggest files, and duplicate files, in a folder you choose (or the whole PC) ----
// where Windows keeps one of your own folders: it may be on another drive, or in a OneDrive with any name. (Windows doesn't say: the plain place)
pub fn my_folder(name: &str) -> String {
    use windows::Win32::UI::Shell::*;
    let id = match name { "Downloads" => FOLDERID_Downloads, "Documents" => FOLDERID_Documents, "Pictures" => FOLDERID_Pictures, "Videos" => FOLDERID_Videos, "Music" => FOLDERID_Music, _ => FOLDERID_Desktop };
    unsafe { SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) }.ok().and_then(|p| unsafe { let s = p.to_string().ok(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); s })
        .unwrap_or_else(|| join(&[&std::env::var("USERPROFILE").unwrap_or_default(), name]))
}
// the places you can scan: the usual folders, plus any you added to duskscape.: (name, path)
pub fn scan_roots() -> Vec<(String, String)> {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let mut list: Vec<(String, String)> = ["Downloads", "Videos", "Documents", "Pictures", "Desktop", "Music"].iter().map(|n| (n.to_string(), my_folder(n))).chain(std::iter::once(("OneDrive".to_string(), join(&[&home, "OneDrive"])))).collect();
    { let h = st(); for f in h.cfg.get("folders").arr() { list.push((f.get("name").str().into(), expand(f.get("run").str()))); } for f in h.settings.get("folders").arr() { list.push((f.get("name").str().into(), f.get("run").str().into())); } }
    let mut seen: Vec<String> = vec![];
    list.retain(|r| exists(&r.1) && !seen.contains(&r.1.to_lowercase()) && { seen.push(r.1.to_lowercase()); true });
    list
}
// The number of the newest scan. A scan stops as soon as it is no longer the newest: a new scan, or POST /scan/cancel (the scan card was closed), moves it on.
pub static SCAN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn scan_start() -> u64 { SCAN.fetch_add(1, Relaxed) + 1 }
pub fn scan_cancel() { SCAN.fetch_add(1, Relaxed); }
// Calls on_file for every file under root. Skips links, system folders and anything it isn't allowed to read.
// skip(full path) can leave out more folders.
fn walk(root: &str, scan: u64, mut on_file: impl FnMut(String, u64), skip: Option<&dyn Fn(&str) -> bool>, limit: usize) {
    let (mut todo, mut count) = (vec![root.to_string()], 0);
    while count < limit && SCAN.load(Relaxed) == scan { let Some(dir) = todo.pop() else { break };
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_symlink() { continue; }
            let name = e.file_name().to_string_lossy().into_owned();
            let full = join(&[&dir, &name]);
            if t.is_dir() { if !["$recycle.bin", "system volume information", "appdata", "node_modules", ".git"].contains(&name.to_lowercase().as_str()) && !skip.is_some_and(|s| s(&full)) { todo.push(full); } }
            else if t.is_file() { count += 1; WALKED.fetch_add(1, Relaxed); if let Ok(m) = e.metadata() { use std::os::windows::fs::MetadataExt; if m.file_attributes() & 0x441000 == 0 { on_file(full, m.len()); } } }   // 0x441000: OneDrive online-only files (cloud) are skipped, opening them would download them
        }
    }
}
pub fn biggest(root: &str, scan: u64) -> Vec<(String, u64)> {
    let _low = crate::jobs::BelowNormal::new();   // a walk of a whole folder should not slow a game down
    let mut top: Vec<(String, u64)> = vec![];
    walk(root, scan, |file, size| if top.len() < 40 || size > top[top.len() - 1].1 { top.push((file, size)); top.sort_by(|a, b| b.1.cmp(&a.1)); top.truncate(40); }, None, 300000);
    top
}
// Fingerprint of a file from its first and last megabyte. With the exact same size as well, that is as good as certain,
// and it means multi-gigabyte videos are compared in a blink. (Anything recycled can still be restored from the bin.)
fn quick_hash(file: &str, size: u64) -> Option<[u8; 16]> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(file).ok()?;
    let chunk = size.min(1 << 20) as usize;
    let mut buf = vec![0u8; chunk * if size > chunk as u64 { 2 } else { 1 }];
    f.read_exact(&mut buf[..chunk]).ok()?;
    if size > chunk as u64 { f.seek(SeekFrom::Start(size - chunk as u64)).ok()?; f.read_exact(&mut buf[chunk..]).ok()?; }
    Some(md5(&buf))
}
// Whole-file check, streamed a megabyte at a time (util's md5 wants the whole file in memory). A cancelled scan says "different".
fn same_bytes(a: &str, b: &str, scan: u64) -> bool {
    use std::io::Read;
    let (Ok(mut fa), Ok(mut fb)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        if SCAN.load(Relaxed) != scan { return false; }
        let (Ok(n), Ok(m)) = (fa.read(&mut x), fb.read(&mut y)) else { return false };
        // a short read is not the end: top both up to the same length before comparing
        let (mut n, mut m) = (n, m);
        while n < x.len() && n > 0 { match fa.read(&mut x[n..]) { Ok(0) | Err(_) => break, Ok(k) => n += k } }
        while m < y.len() && m > 0 { match fb.read(&mut y[m..]) { Ok(0) | Err(_) => break, Ok(k) => m += k } }
        if n != m || x[..n] != y[..m] { return false; }
        if n == 0 { return true; }
    }
}
// "Whole PC" leaves these out: Windows, programs and game libraries keep identical files on purpose, and recycling
// one of those breaks the program or game. What is left is your own files.
// /^[a-z]:\\(windows|...)$|\\(steamapps|...)$/i
pub fn pc_skip(dir: &str) -> bool {
    let d = dir.to_lowercase();
    let b = d.as_bytes();
    (b.len() > 3 && b[0].is_ascii_lowercase() && &d[1..3] == ":\\" && ["windows", "windows.old", "program files", "program files (x86)", "programdata", "recovery", "perflogs", "msocache", "xboxgames", "$windows.~bt", "$winreagent"].contains(&&d[3..]))
        || ["steamapps", "steamlibrary", "epic games", "riot games", "ea games", "battle.net", "ubisoft game launcher", "gog galaxy"].iter().any(|n| d.ends_with(&format!("\\{n}")))
}
// this PC's own drives, no USB sticks or network drives
pub fn local_drives() -> Vec<String> {
    ps(&["-Command", "(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3').DeviceID -join ','"], &[], 15000).1.trim().split(',').filter(|d| d.len() == 2 && d.as_bytes()[0].is_ascii_uppercase() && d.ends_with(':')).map(|d| format!("{d}\\")).collect()
}
// groups of files that are the same: (bytes each, the files), most space to win back first
pub fn duplicates(roots: &[String], min: u64, pc: bool, scan: u64) -> Vec<(u64, Vec<String>)> {
    let _low = crate::jobs::BelowNormal::new();   // the walk and the hashing give way to a game
    let (mut sizes, mut at): (Vec<(u64, Vec<String>)>, HashMap<u64, usize>) = (vec![], Default::default());
    for root in roots {
        walk(root, scan, |file, size| if size >= min { let i = *at.entry(size).or_insert_with(|| { sizes.push((size, vec![])); sizes.len() - 1 }); sizes[i].1.push(file); },   // tiny files aren't worth it
            if pc { Some(&pc_skip) } else { None }, if pc { 3_000_000 } else { 300_000 });
    }
    let mut groups = vec![];
    for (size, files) in sizes.into_iter().filter(|s| s.1.len() > 1) {
        if SCAN.load(Relaxed) != scan { break; }
        let mut same: Vec<([u8; 16], Vec<String>)> = vec![];
        for f in files { if let Some(k) = quick_hash(&f, size) { match same.iter_mut().find(|s| s.0 == k) { Some(s) => s.1.push(f), None => same.push((k, vec![f])) } } }
        // only files that already look the same get the whole-file read: each is compared with the first of its kind, a megabyte at a time
        for (_, g) in same.into_iter().filter(|s| s.1.len() > 1) {
            let mut kinds: Vec<Vec<String>> = vec![];
            for f in g { match kinds.iter_mut().find(|k| same_bytes(&k[0], &f, scan)) { Some(k) => k.push(f), None => kinds.push(vec![f]) } }
            groups.extend(kinds.into_iter().filter(|k| k.len() > 1).map(|k| (size, k)));
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.0 * (g.1.len() as u64 - 1)));
    groups.truncate(60);
    groups
}

// Old temp files (extra 'temp'): in your temp folder and not touched for over a week, so files that open programs are
// using are left alone. Claude keeps its working files in there too: anything under a "claude" folder is never counted
// or cleared, and nor is a Blender file (its autosaves and quit.blend live there: the only copy of unsaved work).
// clear: delete them for good first (the page asks twice), then report what is left.
fn temp_keep(full: &str) -> bool { let f = full.to_lowercase(); f.contains("\\claude\\") || f.rsplit('\\').next().and_then(|n| n.rsplit_once('.')).is_some_and(|(_, x)| x.starts_with("blend")) }   // (.blend1, .blend2: its older copies)
// (both lower-case) a real temp folder ends in \temp, or sits under %LOCALAPPDATA%
fn temp_safe(t: &str, la: &str) -> bool { let t = t.trim_end_matches('\\'); !t.is_empty() && (t.ends_with("\\temp") || (!la.is_empty() && t.starts_with(&format!("{}\\", la.trim_end_matches('\\'))))) }
pub fn old_temp(clear: bool) -> J {
    let _low = crate::jobs::BelowNormal::new();   // a walk of the temp folder should not slow a game down
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(7 * 86400);   // (some programs unpack themselves there, leave the files unlocked and stay open for days)
    // never delete from a TEMP that is not really a temp folder (a changed %TEMP% could point at documents): it must end in \Temp or sit under %LOCALAPPDATA%
    let (t, la) = (std::env::var("TEMP").unwrap_or_default().to_lowercase(), std::env::var("LOCALAPPDATA").unwrap_or_default().to_lowercase());
    let safe = temp_safe(&t, &la);
    if clear && !safe { return old_temp(false).set("refused", J::Bool(true)); }   // (so the message can say nothing was deleted)
    let (mut todo, mut found, mut count, mut bytes): (Vec<String>, Vec<(String, u64)>, usize, u64) = (vec![std::env::var("TEMP").unwrap_or_default()], vec![], 0, 0);
    while count < 200000 { let Some(dir) = todo.pop().filter(|d| !d.is_empty()) else { break };
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let (Ok(t), full) = (e.file_type(), join(&[&dir, &e.file_name().to_string_lossy()])) else { continue };
            if t.is_symlink() { continue; }                                   // never follow a link out of the temp folder
            if t.is_dir() { if !temp_keep(&format!("{full}\\")) { todo.push(full); } continue; }
            if !t.is_file() || temp_keep(&full) { continue; }
            // (both dates: files a program unpacked today often keep their old "changed" one)
            if let Ok(m) = e.metadata() { if m.modified().is_ok_and(|at| at < cutoff) && m.created().is_ok_and(|at| at < cutoff) { count += 1; bytes += m.len(); if clear { found.push((full, m.len())); } } }   // paths are kept only when they will be deleted
        }
    }
    if !clear { return obj(vec![("count", J::Num(count as f64)), ("bytes", J::Num(bytes as f64))]); }
    let (mut left, mut left_bytes) = (0usize, 0u64);   // what could not be deleted is what is left
    for (f, n) in &found {   // read-only ones too, as the script did
        if std::fs::remove_file(f).is_err() { if let Ok(m) = std::fs::metadata(f) { let mut p = m.permissions(); p.set_readonly(false); let _ = std::fs::set_permissions(f, p); if std::fs::remove_file(f).is_err() { left += 1; left_bytes += n; } } }
    }
    obj(vec![("count", J::Num(left as f64)), ("bytes", J::Num(left_bytes as f64))])
}

// System page > Storage > View storage: what fills a drive, as a tree of the big folders (jobs.rs storage). A walk of a whole
// drive takes a while, so each drive's answer is kept for 10 minutes and asks made during a walk wait for that walk.
static TREES: Mutex<std::collections::BTreeMap<char, (Instant, String)>> = Mutex::new(std::collections::BTreeMap::new());
fn trees() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<char, (Instant, String)>> { TREES.lock().unwrap_or_else(|e| e.into_inner()) }
pub fn storage(d: char, fresh: bool) -> String {
    static WALK: Mutex<()> = Mutex::new(());
    if !drives().arr().iter().any(|v| v.get("d").str().starts_with(d)) { return "{}".into(); } // (only a drive from our own list is walked; one just unplugged: the sheet says it could not look)
    if !fresh { if let Some(k) = trees().get(&d).filter(|k| k.0.elapsed().as_secs() < 600) { return k.1.clone(); } }
    let asked = Instant::now();
    let _one = WALK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = trees().get(&d).filter(|k| k.0 > asked) { return k.1.clone(); }   // a walk of this drive finished while this one waited: that answer
    let out = crate::jobs::storage(d);
    trees().insert(d, (Instant::now(), out.clone()));
    out
}
// The folder (or file) at these names (the drive first: ["D:","Games"]) down that drive's tree we last sent, as (full path, it is
// a file); None if it isn't in it (only places from that list can be opened)
pub fn storage_path(names: &J) -> Option<(String, bool)> {
    if !names.is_arr() || names.arr().is_empty() || names.arr().len() > 11 { return None; }
    let (drive, rest) = (names.arr()[0].str(), &names.arr()[1..]);
    let d = drive.chars().next().filter(|c| c.is_ascii_uppercase() && drive.len() == 2 && drive.ends_with(':'))?;
    let mut node = J::strict(&trees().get(&d)?.1)?;
    for n in rest { node = node.get("c").arr().iter().find(|k| n.is_str() && k.get("n").str() == n.str())?.clone(); }
    Some((format!("{drive}\\{}", rest.iter().map(|n| n.str()).collect::<Vec<_>>().join("\\")), node.get("f").truthy()))
}

// ---- the internet: only ever these four places, each asked through Windows' own curl.exe (hidden, with a time limit) ----
//   Deezer's public search, for the Spotify queue's covers (extra 'qcovers', off by default: see queue_cover)
//   LRCLIB, for the playing song's lyrics (extra 'lyrics', off by default: see lyrics.rs)
//   Open-Meteo, for Home's weather widget (only the place's name and its map position are sent)
//   GitHub, for the newest version's number (setting 'updateCheck', on by default, asked only once the first setup is done; nothing is sent but the question itself)
fn fetch(url: &str, secs: u64) -> Option<Vec<u8>> { curl(&["--max-time", &secs.to_string(), url]) }
// a file of a release (GitHub sends you on to where it lies: only ever over https), not when it is over `most` bytes
pub fn fetch_up_to(url: &str, secs: u64, most: usize) -> Option<Vec<u8>> { curl(&["-L", "--proto", "=https", "--proto-redir", "=https", "--max-filesize", &most.to_string(), "--speed-limit", "1000", "--speed-time", "30", "--max-time", &secs.to_string(), url]).filter(|b| b.len() <= most) }
fn curl(args: &[&str]) -> Option<Vec<u8>> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(join(&[&std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()), "System32", "curl.exe"])).args(["-s", "-f"]).args(args)
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).creation_flags(0x0800_0000).output().ok()?;
    out.status.success().then_some(out.stdout)
}
pub fn fetch_json(url: &str, secs: u64) -> Option<J> { J::strict(&String::from_utf8_lossy(&fetch(url, secs)?)) }
// ---- "Tell me when there's a new version" ----
// Only tells: nothing is downloaded or installed until "Update now" is clicked (update.rs). Of GitHub's answer only the version's number is used, and the page a
// click opens is the one written here, never one from the answer.
const LATEST_ASK: &str = "https://api.github.com/repos/suhlair/duskscape/releases/latest";
pub const LATEST_PAGE: &str = "https://github.com/suhlair/duskscape/releases/latest";
type Version = [u32; 3];
static LATEST: Mutex<(Option<Version>, Option<Instant>)> = Mutex::new((None, None)); // the newest one out, and when to ask next (None: at once)
// "v1.2.0", "1.2.0" or "1.2"; anything else is no version
pub fn version_of(s: &str) -> Option<Version> {
    let n: Vec<&str> = s.strip_prefix('v').unwrap_or(s).split('.').collect();
    if !(2..=3).contains(&n.len()) || !n.iter().all(|p| digits(p) && p.len() <= 4) { return None; }
    let at = |i: usize| n.get(i).and_then(|p| p.parse().ok()).unwrap_or(0);
    Some([at(0), at(1), at(2)])
}
fn newer(latest: Option<Version>, mine: &str) -> Option<String> { latest.filter(|v| version_of(mine).is_some_and(|m| *v > m)).map(|[a, b, c]| format!("{a}.{b}.{c}")) }
// the newer version, if the person wants to be told and there is one
pub fn update_new(s: &J) -> Option<String> { if *s.get("updateCheck") != J::Bool(true) { return None; } newer(LATEST.lock().unwrap_or_else(|e| e.into_inner()).0, env!("CARGO_PKG_VERSION")) }
// Once a minute (mod.rs): asks when it is due: a minute after the start, then once a day, answered or not. Switched off: asks nothing.
fn update_asks(s: &J) -> bool { *s.get("updateCheck") == J::Bool(true) && *s.get("setupDone") == J::Bool(true) } // (on from the start, so nothing is asked before the setup has shown its switch)
pub fn update_tick() {
    let on = update_asks(&st().settings);
    { let mut l = LATEST.lock().unwrap_or_else(|e| e.into_inner());
      if !on { *l = (None, None); return; }
      if l.1.is_some_and(|t| Instant::now() < t) { return; }
      l.1 = Some(Instant::now() + Duration::from_secs(86400)); }
    let Some(v) = fetch_json(LATEST_ASK, 8).and_then(|j| version_of(j.get("tag_name").str())) else { return };
    let was = LATEST.lock().unwrap_or_else(|e| e.into_inner()).0.replace(v);
    if was != Some(v) { super::tell("look"); }
}
// "Song (feat. X) - Remix" -> "Song": title.replace(/\s*[([].*?[)\]]/g, '').replace(/\s+-\s+.*$/, '').trim() || title
pub fn plain_title(title: &str) -> String {
    let (c, mut out, mut i): (Vec<char>, String, usize) = (title.chars().collect(), String::new(), 0);
    while i < c.len() {
        if let Some(n) = Some(&c[i]).filter(|x| **x == '(' || **x == '[').and_then(|_| c[i + 1..].iter().position(|x| *x == ')' || *x == ']')) { out.truncate(out.trim_end().len()); i += n + 2; continue; }
        out.push(c[i]); i += 1;
    }
    let c: Vec<char> = out.chars().collect();
    for j in 0..c.len() {
        let k = j + c[j..].iter().take_while(|x| x.is_whitespace()).count();
        if k > j && c.get(k) == Some(&'-') && c.get(k + 1).is_some_and(|x| x.is_whitespace()) { out = c[..j].iter().collect(); break; }
    }
    if js_trim(&out).is_empty() { title.to_string() } else { js_trim(&out).to_string() }
}
// Album covers for the Spotify queue (extra 'qcovers'). Spotify's window gives song names but no pictures, so the title and
// first artist are looked up on Deezer's public search (no account, no key). That sends those words to Deezer, which is
// why it is its own switch. Pictures are only taken from Deezer's picture servers and kept in memory for this run.
pub fn queue_cover(title: &str, artist: &str) -> Option<Vec<u8>> {
    let key = format!("{title}|{artist}");
    if let Some(c) = st().cover_cache.get(&key) { return c.clone(); }
    let artist = js_trim(artist.split(',').next().unwrap_or(""));
    let plain = plain_title(title);
    let plain = plain.as_str();
    // plain words: Deezer's artist:"" track:"" form finds nothing. A reply without a list (Deezer said "slow down" or similar) is not an answer, so not remembered
    let find = |q: &str| fetch_json(&format!("https://api.deezer.com/search?limit=5&q={}", crate::net::enc(q)), 6).filter(|r| r.get("data").is_arr()).map(|r| r.get("data").arr().to_vec());
    let mut hits = find(&format!("{artist} {title}"))?;
    if hits.is_empty() && plain != title { hits = find(&format!("{artist} {plain}"))?; }
    if hits.is_empty() { hits = find(plain)?.into_iter().filter(|h| h.get("artist").truthy() && h.get("artist").get("name").str().to_lowercase() == artist.to_lowercase()).collect(); }   // title alone, same artist only
    let pic = hits.first().map(|h| h.get("album").get("cover_medium").str().to_string()).unwrap_or_default();
    // /^https:\/\/[\w.-]+\.dzcdn\.net\//
    let host_ok = pic.strip_prefix("https://").and_then(|r| r.split_once('/')).is_some_and(|(host, _)| host.ends_with(".dzcdn.net") && host.len() > 10 && host.chars().all(|c| word(c) || c == '.' || c == '-'));
    let img = if host_ok { Some(fetch(&pic, 6)?).filter(|b| b.len() < 2_000_000) } else { None };
    let mut h = st();
    // memory: past 60, only the songs still queued keep theirs (emptying it all threw away the covers loaded ahead, so Up next's came late)
    if h.cover_cache.len() > 60 { let q: Vec<String> = h.queue.arr().iter().map(|s| format!("{}|{}", s.get("title").str(), s.get("artist").str())).collect(); h.cover_cache.retain(|k, _| q.contains(k)); }
    if h.cover_cache.len() > 120 { h.cover_cache.clear(); }   // (a very long queue: still bounded, about 2 MB)
    h.cover_cache.insert(key, img.clone());   // "not found" is remembered too; a network failure (the ?s above) is not
    img
}
// Home > Weather widget: the place you typed in Settings, looked up on Open-Meteo (free, no account), kept 15 minutes.
// unit: 'c' or 'f'. None: the weather could not be read.
pub fn weather(unit: &str) -> Option<J> {
    let city = js_trim(st().settings.get("weatherCity").str()).to_string();
    if city.is_empty() { return Some(obj(vec![("need", J::s("city"))])); }
    let key = format!("{}|{unit}", city.to_lowercase());
    { let h = st(); if h.weather.0 == key && h.weather.2.truthy() && h.weather.1.is_some_and(|t| t.elapsed().as_secs() < 840) { return Some(h.weather.2.clone()); } } // (a minute under the 15 the window asks at, or every second ask got the old copy)
    let geo = fetch_json(&format!("https://geocoding-api.open-meteo.com/v1/search?count=1&name={}", crate::net::enc(&city)), 8)?;
    let at = geo.get("results").at(0);
    if !at.truthy() { return Some(obj(vec![("need", J::s("place"))])); }
    let w = fetch_json(&format!("https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&timezone=auto&forecast_days=4&current=temperature_2m,apparent_temperature,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min{}",
        at.get("latitude").js(), at.get("longitude").js(), if unit == "f" { "&temperature_unit=fahrenheit" } else { "" }), 8)?;
    let (now, daily) = (w.get("current"), w.get("daily"));
    if !now.truthy() || !daily.is_obj() { return None; }
    let round = |v: &J| if v.is_num() { J::Num(js_round(v.num())) } else { J::Null };
    let out = obj(vec![("place", at.get("name").clone()), ("unit", J::s(unit)),
        ("now", obj(vec![("t", round(now.get("temperature_2m"))), ("feels", round(now.get("apparent_temperature"))), ("code", now.get("weather_code").clone()), ("day", J::Bool(now.get("is_day").truthy()))])),
        ("days", J::Arr(daily.get("time").arr().iter().enumerate().map(|(i, d)| obj(vec![("d", d.clone()), ("code", daily.get("weather_code").at(i).clone()), ("hi", round(daily.get("temperature_2m_max").at(i))), ("lo", round(daily.get("temperature_2m_min").at(i)))])).collect()))]);
    st().weather = (key, Some(Instant::now()), out.clone());
    Some(out)
}
// Home > To-do widget: a short list kept in data\todo.json, [{ t: text, d: done }]. None: it is not a list.
pub fn clean_todo(a: &J) -> Option<J> {
    a.is_arr().then(|| J::Arr(a.arr().iter().filter(|x| x.get("t").is_str() && !js_trim(x.get("t").str()).is_empty()).take(100).map(|x| obj(vec![("t", J::Str(js_slice(js_trim(x.get("t").str()), 200))), ("d", J::Bool(x.get("d").truthy()))])).collect()))
}
pub fn read_todo() -> Option<J> {   // (None: it can't be read right now)
    todo_from(&data("todo.json"), &data("todo.bad.json")) }
fn todo_from(path: &str, bad: &str) -> Option<J> {
    let t = read_mine(path)?;
    if t.is_empty() { return Some(J::Arr(vec![])); }
    Some(J::strict(&t).and_then(|j| clean_todo(&j)).unwrap_or_else(|| { let _ = std::fs::copy(path, bad); J::Arr(vec![]) }))   // unreadable: keep it, the next save would overwrite it
}

// ---- Apps pinned to the real Windows taskbar (their shortcuts live in one folder), for duskscape.'s own taskbar ----
#[derive(Clone)]
pub struct Pin { pub name: J, pub lnk: String, pub exe: J, pub own: bool }
#[derive(Default)]
pub struct Pins { pub win: Vec<Pin>, pub task: Vec<Pin>, read_at: Option<(Option<std::time::SystemTime>, u32)> }
// Ordinary programs have a shortcut in that folder; a Store app (Outlook, Microsoft Store) is only in Windows' own list of pins
// (Taskband > Favorites: bytes with each pin's name in them, in the order they stand), so its id is picked out of there.
// Discord's shortcut (and its like) starts Update.exe, told which program to run: that program is the pin's, or its window gets an icon of its own (\x22: a double quote).
const READ_PINS: &str = r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; $ErrorActionPreference='SilentlyContinue'; $sh = New-Object -ComObject WScript.Shell;
$f = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband').Favorites; $t = '', '';
if ($f) { $t = [Text.Encoding]::Unicode.GetString($f), [Text.Encoding]::Unicode.GetString($f, 1, $f.Length - 1) };
function Get-Place($n) { $best = 1e9; foreach ($o in 0, 1) { $i = $t[$o].IndexOf($n, [StringComparison]::OrdinalIgnoreCase); if ($i -ge 0) { $best = [Math]::Min($best, $i * 2 + $o) } }; $best };
$n = 0; $all = @(Get-ChildItem ($env:APPDATA + '\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar') -Filter *.lnk | Sort-Object CreationTime | ForEach-Object { $n++; $l = $sh.CreateShortcut($_.FullName); $x = $l.TargetPath;
if ($x -like '*\Update.exe' -and $l.Arguments -match '--processStart[= ]+(?:\x22([^\x22\\]+\.exe)|([^\x22 \\]+\.exe))') { $x = $x.Substring(0, $x.Length - 10) + $Matches[1] + $Matches[2] };
@{ name = $_.BaseName; lnk = $_.FullName; exe = $x; at = (Get-Place $_.Name); n = $n } });
$ids = @(foreach ($o in 0, 1) { [regex]::Matches($t[$o], '[A-Za-z0-9.\-]{3,}_[a-z0-9]{13}![A-Za-z0-9._\-]+') | ForEach-Object { $_.Value } }) | Sort-Object -Unique;
if ($ids) { $apps = Get-StartApps; $packs = Get-AppxPackage; foreach ($id in $ids) { $fam, $app = $id -split '!'; $k = $packs | Where-Object { $_.PackageFamilyName -eq $fam } | Select-Object -First 1; $s = $apps | Where-Object { $_.AppID -eq $id } | Select-Object -First 1; if (-not $k -or -not $s) { continue };
$x = @((Get-AppxPackageManifest $k).Package.Applications.Application | Where-Object { $_.Id -eq $app })[0].Executable; $exe = ''; if ($x) { $exe = Join-Path $k.InstallLocation $x }; $n++; $all += @{ name = $s.Name; lnk = 'shell:AppsFolder\' + $s.AppID; exe = $exe; at = (Get-Place $id); n = $n } } };
ConvertTo-Json -Compress @($all | Sort-Object { $_.at }, { $_.n })"#;
// Each taskbar asks every 30s; PowerShell reads the folder only when it has changed since (a pin added or removed), not
// every time: two PowerShells starting every 30s cost a burst of CPU in the middle of a game.
pub fn load_task_pins() {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());   // (two taskbars ask at once: the second finds the first one's answer)
    let at = std::fs::metadata(join(&[&std::env::var("APPDATA").unwrap_or_default(), "Microsoft", "Internet Explorer", "Quick Launch", "User Pinned", "TaskBar"])).and_then(|m| m.modified()).ok();
    let at = (at, reg_number("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband", "FavoritesChanges"));   // (Windows counts its changes: a Store app's pin doesn't touch the folder)
    let moved = st().pins.win.iter().any(|p| p.exe.str().to_ascii_lowercase().contains("\\windowsapps\\") && !exists(p.exe.str()));   // (a Store app updated: its program is in a new folder)
    if moved || st().pins.read_at != Some(at) {
        let list = J::strict(ps(&["-Command", READ_PINS], &[], 60000).1.trim_start_matches('\u{feff}'));
        if let Some(list) = list.filter(|l| l.is_arr()) {
            let mut h = st();
            h.pins.win = list.arr().iter().map(|p| Pin { name: p.get("name").clone(), lnk: p.get("lnk").str().to_string(), exe: p.get("exe").clone(), own: false }).collect();
            h.pins.read_at = Some(at);
        }
    }
    // a Store app you pinned (or one with a folder per version, as Discord) has updated: its pin follows it to today's folder (asked only while such a pin's file is missing)
    let gone: Vec<String> = st().settings.get("barPins").arr().iter().map(|p| p.get("exe").str().to_string()).filter(|e| { let l = e.to_ascii_lowercase(); (l.contains("\\windowsapps\\") || l.contains("\\app-")) && !exists(e) }).collect();
    static MISSED: std::sync::Mutex<Missed> = std::sync::Mutex::new((Vec::new(), 0, None));
    if look_again(&mut MISSED.lock().unwrap_or_else(|e| e.into_inner()), &gone, Instant::now()) {
        let (_, packages) = run("reg", &["query", "HKCU\\Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages"], &[], 5000);
        let mut h = st();
        for old in gone {
            let Some(new) = store_moved(&old, &packages).into_iter().chain(app_moved(&old, names(dirname(dirname(&old))).unwrap_or_default())).find(|n| exists(n)) else { continue };
            let pins = J::Arr(h.settings.get("barPins").arr().iter().map(|p| if p.get("exe").str() == old { obj(vec![("name", p.get("name").clone()), ("exe", J::s(&new))]) } else { p.clone() }).collect());
            let order = J::Arr(h.settings.get("barOrder").arr().iter().map(|o| if o.str() == old.to_lowercase() { J::Str(new.to_lowercase()) } else { o.clone() }).collect());   // (it keeps its place on the bar)
            h.settings.put("barPins", pins); h.settings.put("barOrder", order); h.save_settings();
        }
    }
    st().order_task_pins();
}
// Pins whose file is missing (the list, how often it was looked up in vain, when last): an uninstalled app's never comes back, and each look starts reg.exe.
// The first 5 looks come at every ask (an update has the old folder gone a moment before the new one is listed), after that one every 10 minutes; another list starts over.
type Missed = (Vec<String>, u32, Option<Instant>);
fn look_again(m: &mut Missed, gone: &[String], now: Instant) -> bool {
    if m.0 != gone { *m = (gone.to_vec(), 0, None); }
    if gone.is_empty() || (m.1 >= 5 && m.2.is_some_and(|at| now.duration_since(at).as_secs() < 600)) { return false; }
    m.1 += 1; m.2 = Some(now); true
}
// A Store app's folder carries its version (...\WindowsApps\Claude_19.3.0_x64__abc\app\claude.exe), so every update moved the
// program away from under its pin: the pin stopped holding the app's window and a click opened a folder. These are the
// places the same file may be now: the folders of the same app (same name and publisher) in Windows' list of Store apps.
fn store_moved(old: &str, packages: &str) -> Vec<String> {
    let Some(at) = old.to_ascii_lowercase().find("\\windowsapps\\").map(|i| i + 13) else { return vec![] };
    let Some((folder, rest)) = old[at..].split_once('\\') else { return vec![] };
    let ends = |f: &str| (f.split('_').next().unwrap_or("").to_lowercase(), f.rsplit('_').next().unwrap_or("").to_lowercase());
    packages.lines().map(|l| basename(l.trim())).filter(|f| f.split('_').count() == 5 && *f != folder && ends(f) == ends(folder)).map(|f| format!("{}{f}\\{rest}", &old[..at])).collect()
}
// The same for a program in a folder per version (...\Discord\app-1.0.9\Discord.exe): the app- folders beside that one, newest first.
fn app_moved(old: &str, mut folders: Vec<String>) -> Vec<String> {
    let dir = dirname(old);
    if !basename(dir).starts_with("app-") { return vec![]; }
    folders.retain(|f| f.starts_with("app-"));
    folders.sort_by_key(|f| std::cmp::Reverse(f[4..].split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u64>>()));
    folders.iter().map(|f| join(&[dirname(dir), f, basename(old)])).collect()
}
impl super::Hub {
    pub fn order_task_pins(&mut self) {
        // Windows' own pins (minus any you unpinned from duskscape.'s bar), then the ones you pinned in duskscape.
        // duskscape. never edits Windows' pin list: unpinning only hides it here, pinning is remembered in duskscape.'s settings.
        let s = &self.settings;
        let mut pins: Vec<Pin> = self.pins.win.iter().filter(|p| !s.get("barHidden").has_str(&p.lnk.to_lowercase())).cloned()
            .chain(s.get("barPins").arr().iter().map(|p| Pin { name: p.get("name").clone(), lnk: p.get("exe").str().to_string(), exe: p.get("exe").clone(), own: true })).collect();
        // then in the order you dragged them into on duskscape.'s bar (barOrder); new pins go at the end
        pins.sort_by_key(|p| s.get("barOrder").arr().iter().position(|o| o.str() == p.lnk.to_lowercase()).unwrap_or(1_000_000));
        self.pins.task = pins;
    }
}

// ---- first-run setup: find this person's apps, games and folders so they don't start from someone else's list ----
const POPULAR: [&str; 20] = ["spotify", "discord", "steam", "brave", "firefox", "google chrome", "microsoft edge", "visual studio code", "blender", "roblox studio", "obs studio", "file explorer", "notepad", "calculator", "capcut", "paint",
    "epic games launcher", "nvidia app", "vlc", "task manager"];
pub struct Detected { pub apps: Vec<(String, String)>, pub games: Vec<games::Game>, pub folders: Vec<(String, String)> }
// The biggest .exe within two folders of a game's own folder is nearly always the game itself: used for its icon.
fn best_exe(dir: &str) -> Option<String> {
    fn look(d: &str, depth: u32, best: &mut Option<(String, u64)>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let (name, full) = (e.file_name().to_string_lossy().to_lowercase(), join(&[d, &e.file_name().to_string_lossy()]));
            if e.file_type().is_ok_and(|t| t.is_dir()) { if depth < 2 { look(&full, depth + 1, best); } }
            else if name.ends_with(".exe") && !["crash", "unins", "setup", "redist", "report", "helper"].iter().any(|w| name.contains(w)) { if let Ok(m) = std::fs::metadata(&full) { if best.as_ref().is_none_or(|b| m.len() > b.1) { *best = Some((full, m.len())); } } }
        }
    }
    let mut best = None; look(dir, 0, &mut best); best.map(|b| b.0)
}
// just after a start the Start-menu list (PowerShell, about a second) may not be in yet: wait for it, so many seconds at most, the lock let go between looks
pub fn wait_for_apps(secs: usize) { for _ in 0..secs * 5 { let ready = !st().start_apps.is_empty(); if ready { break; } std::thread::sleep(std::time::Duration::from_millis(200)); } }
pub fn detect() -> J {
    let mut found = games::steam_games();
    for g in &mut found { g.icon_from = best_exe(&g.dir); }
    let folders: Vec<(String, String)> = ["Downloads", "Documents", "Pictures", "Videos", "Desktop", "Music"].iter().map(|n| (n.to_string(), my_folder(n))).filter(|f| exists(&f.1)).collect();
    std::thread::spawn(load_task_pins);   // (duskscape.'s taskbar may come next: its icons are then ready)
    wait_for_apps(90);   // (else the setup would show no apps: a slow PC's first read took over 30 seconds)
    let mut h = st();
    let apps = J::Arr(h.start_apps.iter().enumerate().map(|(i, a)| obj(vec![("i", J::Num(i as f64)), ("name", J::s(&a.0)), ("on", J::Bool(POPULAR.iter().any(|p| a.0.to_lowercase().starts_with(p))))])).collect());
    let out = obj(vec![("apps", apps), ("games", J::Arr(found.iter().map(|g| J::s(&g.name)).collect())), ("folders", J::Arr(folders.iter().map(|f| J::s(&f.0)).collect()))]);
    let shown = h.start_apps.clone();   // (as the setup shows them: the list is read again when an app comes or goes, and the picks are positions in this one)
    h.detected = Some(Detected { apps: shown, games: found, folders });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_apps_memory_has_its_helpers() {
        let t = |v: &[(u32, u32, &str)]| v.iter().map(|p| (p.0, p.1, p.2.to_string())).collect::<Vec<_>>();
        let mem: HashMap<u32, f64> = (1..10).map(|n| (n, 10f64.powi(n as i32))).collect();
        // two windows of one app, a helper of each (2's through 4), one whose starter is gone, another app, a loop
        let tree = t(&[(1, 99, "a.exe"), (2, 1, "a.exe"), (3, 1, "a.exe"), (4, 2, "a.exe"), (5, 4, "a.exe"), (6, 77, "a.exe"), (7, 1, "b.exe"), (8, 9, "c.exe"), (9, 8, "c.exe")]);
        assert_eq!(whole_apps(&[1, 2, 7], &tree, &mem), vec![1001010.0, 110100.0, 1e7]);
    }
    #[test]
    fn a_programs_name_is_as_get_process_says_it() {
        for (id, exe, name) in [(9, "Spotify.exe", "Spotify"), (9, "GAME.EXE", "GAME"), (9, "a.b.exe", "a.b"), (9, "tool.com", "tool.com"), (9, "Memory Compression", "Memory Compression"), (9, "C:\\x\\Y.exe", "Y"), (9, "é.exe", "é"), (0, "", "Idle"), (4, "", "System"), (4, "System", "System"), (77, "", "77")] { assert_eq!(shown_name(id, exe), name); }
    }
    #[test]
    fn windows_list_of_programs_is_read() {
        let mut b = vec![0u8; 700]; let base = 0x7000_0000usize;
        let mut row = |at: usize, next: u32, id: u32, parent: u32, mem: u64, name: &str| {
            let w: Vec<u8> = name.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
            b[at..at + 4].copy_from_slice(&next.to_le_bytes()); b[at + 56..at + 58].copy_from_slice(&(w.len() as u16).to_le_bytes()); b[at + 58] = 0xFF; // (the room it has, beside the length)
            b[at + 64..at + 72].copy_from_slice(&((base + at + 160) as u64).to_le_bytes()); b[at + 80..at + 84].copy_from_slice(&id.to_le_bytes()); b[at + 88..at + 92].copy_from_slice(&parent.to_le_bytes());
            b[at + 144..at + 152].copy_from_slice(&mem.to_le_bytes()); b[at + 160..at + 160 + w.len()].copy_from_slice(&w);
        };
        row(0, 200, 0, 0, 8192, ""); row(200, 200, 12, 4, 50, "App.exe"); row(400, 0, 13, 12, 6_000_000_000, "app.EXE");
        let l = read_procs(&b, base);
        assert_eq!(l.iter().map(|p| (p.id, p.parent, p.name.as_str(), p.mem)).collect::<Vec<_>>(), [(0, 0, "Idle", 8192.0), (12, 4, "App", 50.0), (13, 12, "app", 6e9)]);
        assert_eq!(most_memory(&l), [("App", 12, 6_000_000_050.0, 2.0), ("Idle", 0, 8192.0, 1.0)]);
        assert_eq!(read_procs(&b[..300], base).len(), 1); // cut short: no reading past the end
        b[0..4].copy_from_slice(&u32::MAX.to_le_bytes()); b[64..72].copy_from_slice(&[0xFF; 8]); b[56] = 9; assert_eq!(read_procs(&b, base).len(), 1); // nonsense in it: the same
    }
    #[test]
    fn this_pcs_programs_are_read() {
        let l = running(); let me = std::env::current_exe().unwrap();
        assert!(l.iter().any(|p| p.id == std::process::id() && p.mem > 0.0 && me.ends_with(&p.exe)) && l.iter().any(|p| p.id == 4 && p.name == "System"));
        assert!(l.iter().filter(|p| ["System", "Idle", "Registry", "Memory Compression"].contains(&p.name.as_str())).all(|p| !can_end(&p.name)));
        assert_eq!(file_description("C:\\Windows\\explorer.exe").as_deref(), Some("Windows Explorer")); assert_eq!(file_description("C:\\no such.exe"), None);
    }
    #[test]
    fn a_pin_in_a_version_folder_follows_its_update() {
        let f = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(app_moved("C:\\D\\app-1.0.8\\Discord.exe", f(&["app-1.0.9", "packages", "app-1.0.10"])), f(&["C:\\D\\app-1.0.10\\Discord.exe", "C:\\D\\app-1.0.9\\Discord.exe"]));
        assert!(app_moved("C:\\D\\Discord.exe", f(&["app-1.0.9"])).is_empty());
    }
    #[test]
    fn a_store_app_pin_follows_its_update() {
        let list = "HKEY_CURRENT_USER\\Software\\X\\Packages\\Claude_19.56994.1.0_x64__pzs8sxrjxfjjc\r\nHKEY_CURRENT_USER\\Software\\X\\Packages\\ClaudeOther_1.0.0.0_x64__pzs8sxrjxfjjc\r\nHKEY_CURRENT_USER\\Software\\X\\Packages\\Claude_1.0.0.0_x64__someoneelse\r\n";
        assert_eq!(store_moved("C:\\Program Files\\WindowsApps\\Claude_19.39161.7.0_x64__pzs8sxrjxfjjc\\app\\claude.exe", list), vec!["C:\\Program Files\\WindowsApps\\Claude_19.56994.1.0_x64__pzs8sxrjxfjjc\\app\\claude.exe".to_string()]);
        assert!(store_moved("C:\\Program Files\\Mozilla Firefox\\firefox.exe", list).is_empty() && store_moved("C:\\Program Files\\WindowsApps\\Gone_1.0.0.0_x64__abc\\a.exe", list).is_empty());   // (not a Store app; one that is no longer installed)
    }
    #[test]
    fn a_pin_that_stays_missing_is_looked_up_less() {
        let (mut m, t, a, b) = ((vec![], 0, None), Instant::now(), ["a".to_string()], ["a".to_string(), "b".to_string()]);
        let mut at = |gone: &[String], s: u64| look_again(&mut m, gone, t + std::time::Duration::from_secs(s));
        assert!((0..5).all(|i| at(&a, i * 30)) && !at(&a, 150) && !at(&a, 700) && at(&a, 720) && !at(&a, 750));
        assert!(at(&b, 760) && !at(&[], 790) && at(&b, 820));   // (another pin gone missing, or the same one again later: looked up at once)
    }
    #[test]
    fn each_network_card_is_counted_once() {
        let rows = [(1u32, 6u32, 7u8, 5u32, 100u32), (2, 6, 7, 5, 100), (3, 71, 8, 5, 50), (4, 53, 0, 5, 99), (5, 131, 0, 5, 98), (6, 24, 0, 5, 1), (7, 6, 9, 0, 3)];   // (adapter, type, address, state, bytes): a card, its filter row, Wi-Fi, two tunnels, loopback, a card that is down
        let mut t = vec![0u8; 4 + rows.len() * 860]; t[0] = rows.len() as u8;
        for (i, (n, kind, addr, state, bytes)) in rows.iter().enumerate() { let o = 4 + i * 860; for (at, v) in [(512, n), (516, kind), (544, state), (552, bytes), (576, bytes)] { t[o + at..o + at + 4].copy_from_slice(&v.to_le_bytes()); } t[o + 532] = *addr; }
        assert_eq!(cards(&t), [(1, 100, 100), (3, 50, 50)]);
    }
    #[test]
    fn windows_says_where_your_folders_are() {
        let l: Vec<String> = ["Downloads", "Documents", "Pictures", "Videos", "Desktop", "Music"].iter().map(|n| my_folder(n)).collect();
        assert!(l.iter().enumerate().all(|(i, p)| p.contains('\\') && !l[..i].contains(p)), "{l:?}");   // (six different places)
    }
    #[test]
    fn only_a_real_temp_folder_is_cleared() {
        let la = "c:\\users\\me\\appdata\\local";
        assert!(temp_safe("c:\\windows\\temp", la) && temp_safe("c:\\users\\me\\appdata\\local\\temp\\", la) && temp_safe("c:\\users\\me\\appdata\\local\\x", la));
        assert!(!temp_safe("", la) && !temp_safe("c:\\users\\me\\documents", la) && !temp_safe("c:\\users\\me\\appdata\\localx", la) && !temp_safe("c:\\users\\me\\documents", ""));
    }
    #[test]
    fn clearing_temp_keeps_blender_and_claude_files() {
        assert!(["c:\\t\\quit.blend", "C:\\T\\My_scene_autosave.BLEND", "c:\\t\\a.blend1", "c:\\t\\Claude\\x.txt"].iter().all(|f| temp_keep(f)));
        assert!(!["c:\\t\\x.tmp", "c:\\t\\blend", "c:\\t\\my.blend\\x.txt"].iter().any(|f| temp_keep(f)));
    }
    #[test]
    fn whole_pc_scan_leaves_programs_alone() {
        assert!(pc_skip("C:\\Windows") && pc_skip("D:\\SteamLibrary") && pc_skip("C:\\Program Files (x86)") && pc_skip("E:\\Games\\steamapps") && !pc_skip("C:\\Users\\me\\Videos") && !pc_skip("C:\\Windows\\Fonts") && !pc_skip("C:\\"));
    }
    #[test]
    fn only_a_newer_version_is_told() {
        assert_eq!((version_of("v1.2.3"), version_of("1.10"), version_of("0.0.0")), (Some([1, 2, 3]), Some([1, 10, 0]), Some([0, 0, 0])));
        for bad in ["", "v", "1", "1.2.3.4", "1..2", "1.2.x", "1.2.3-beta", " 1.2.3", "-1.2", "1.99999", "https://x.y", "vv1.2"] { assert_eq!(version_of(bad), None, "{bad}"); }
        assert_eq!(newer(version_of("1.10.0"), "1.9.9").as_deref(), Some("1.10.0"));   // (numbers, not letters: 10 is after 9)
        assert!(newer(version_of("1.0.0"), "1.0.0").is_none() && newer(version_of("0.9.9"), "1.0.0").is_none() && newer(None, "1.0.0").is_none());
        assert!(version_of(env!("CARGO_PKG_VERSION")).is_some());   // (or nobody would ever be told)
        assert!(update_new(&J::parse(r#"{"updateCheck":false}"#)).is_none());
        let s = super::super::settings::fresh(); assert!(!update_asks(&s)); let s = s.set("setupDone", J::Bool(true)); assert!(update_asks(&s) && !update_asks(&s.set("updateCheck", J::Bool(false)))); // (a new copy: only after its setup, and never once switched off)
    }
    #[test]
    fn song_titles_for_the_cover_search() {
        assert_eq!([plain_title("Song (feat. X) - Remix"), plain_title("Song"), plain_title("A [Live] B - 2011 Remaster"), plain_title("(Intro)"), plain_title("Up-Town (x")], ["Song", "Song", "A B", "(Intro)", "Up-Town (x"]);
    }
    #[test]
    fn duplicates_need_the_whole_file_to_match() {
        let d = std::env::temp_dir().join(format!("duskscape-dupe-test-{}", std::process::id())); let _ = std::fs::create_dir_all(&d);
        let a = vec![7u8; 3 << 20]; let mut b = a.clone(); b[3 << 19] = 9;   // same size, same first and last megabyte, one byte different in the middle
        let (pa, pb, pc) = (d.join("a"), d.join("b"), d.join("c")); std::fs::write(&pa, &a).unwrap(); std::fs::write(&pb, &b).unwrap(); std::fs::write(&pc, &a).unwrap();
        let (sa, sb, sc) = (pa.to_string_lossy().into_owned(), pb.to_string_lossy().into_owned(), pc.to_string_lossy().into_owned());
        assert!(quick_hash(&sa, 3 << 20) == quick_hash(&sb, 3 << 20) && same_bytes(&sa, &sc, SCAN.load(Relaxed)) && !same_bytes(&sa, &sb, SCAN.load(Relaxed)));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn todo_list() {
        assert_eq!(clean_todo(&J::parse(r#"[{"t":" milk ","d":1},{"t":"  "},{"t":5},null,{"t":"x","d":false,"z":1}]"#)).unwrap().js(), r#"[{"t":"milk","d":true},{"t":"x","d":false}]"#);
        assert!(clean_todo(&J::parse("{}")).is_none());
        // a file with Notepad's mark in front, or a letter that is not UTF-8: still your list; a broken one is kept aside
        let d = std::env::temp_dir().join(format!("duskscape-t-todo-{}", std::process::id())); let _ = std::fs::create_dir_all(&d);
        let (p, b) = (d.join("t.json").to_string_lossy().into_owned(), d.join("b.json").to_string_lossy().into_owned());
        std::fs::write(&p, b"\xef\xbb\xbf[{\"t\":\"caf\xe9\",\"d\":false}]").unwrap();
        assert_eq!(todo_from(&p, &b).unwrap().js(), "[{\"t\":\"caf\u{fffd}\",\"d\":false}]"); assert!(!exists(&b));
        std::fs::write(&p, "[{").unwrap(); assert_eq!(todo_from(&p, &b).unwrap().js(), "[]"); assert!(exists(&b));
        assert_eq!(todo_from(&(p.clone() + "x"), &b).unwrap().js(), "[]");   // none yet: an empty list
        assert!(todo_from(&d.to_string_lossy(), &b).is_none());   // there, but not readable (here: a folder): not an empty list
        let _ = std::fs::remove_dir_all(&d);
    }
}
