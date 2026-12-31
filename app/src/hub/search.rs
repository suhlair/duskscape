// ---- search: Start-menu apps + Windows settings pages + files and folders from Windows' own search index ----
// scripts\search.ps1 keeps running and does the index lookups and the icons (see that file). (Was hub\search.js.)
use super::util::*;
use super::{games, script, st};
use crate::json::J;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::os::windows::process::CommandExt;
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

// Windows settings pages (ms-settings:...): [name, page, words people use for it]. A search finds one when every word typed
// (leaving out "settings", "open", "windows"...) starts a word of its name or of those words: "display settings",
// "refresh rate", "monitor" all find Display.
// (one with "://" is a page of Windows Security, by the names Windows' own Settings search uses)
const SETTINGS_PAGES: [[&str; 3]; 93] = [
    ["Display", "display", "screen monitor resolution scale scaling brightness hdr orientation night multiple displays"], ["Advanced display", "display-advanced", "refresh rate hz hertz monitor screen frequency"],
    ["Graphics", "display-advancedgraphics", "gpu graphics card preference game performance hardware accelerated scheduling hags vrr variable refresh windowed"], ["Night light", "nightlight", "blue light warm eye strain"],
    ["Sound", "sound", "audio volume speakers headphones output input microphone"], ["Sound devices", "sound-devices", "audio speakers headphones microphone devices"],
    ["Volume mixer", "apps-volume", "audio app volume sound mixer"], ["Notifications", "notifications", "alerts banners do not disturb focus"],
    ["Focus", "quiethours", "do not disturb focus assist quiet hours"], ["Power and battery", "powersleep", "sleep power plan battery screen off energy shutdown"],
    ["Storage", "storagesense", "disk space drive cleanup storage sense free up"], ["Multitasking", "multitasking", "snap windows alt tab virtual desktops"],
    ["Clipboard", "clipboard", "copy paste history"], ["Bluetooth and devices", "bluetooth", "bluetooth devices headphones controller pair"],
    ["Mouse", "mousetouchpad", "mouse pointer cursor speed scroll buttons"], ["Touchpad", "devices-touchpad", "touchpad trackpad gestures"],
    ["Keyboard and typing", "typing", "keyboard typing autocorrect"], ["Pen and Windows Ink", "pen", "pen stylus ink"],
    ["Printers and scanners", "printers", "printer scanner print"], ["Cameras", "camera", "webcam camera"],
    ["USB", "usb", "usb devices"], ["AutoPlay", "autoplay", "autoplay usb drive"],
    ["Phone Link", "mobile-devices", "phone android iphone mobile"], ["Network and internet", "network", "internet network connection online"],
    ["Wi-Fi", "network-wifi", "wifi wireless wlan internet"], ["Ethernet", "network-ethernet", "ethernet cable wired lan"],
    ["VPN", "network-vpn", "vpn"], ["Mobile hotspot", "network-mobilehotspot", "hotspot tethering share internet"],
    ["Airplane mode", "network-airplanemode", "flight airplane aeroplane"], ["Proxy", "network-proxy", "proxy"],
    ["Data usage", "datausage", "data usage traffic"], ["Personalisation", "personalization", "personalize personalise look appearance"],
    ["Background", "personalization-background", "wallpaper desktop background picture"], ["Colours", "colors", "colors colours dark mode light mode accent theme"],
    ["Themes", "themes", "theme"], ["Lock screen", "lockscreen", "lock screen screensaver"],
    ["Start menu", "personalization-start", "start menu"], ["Taskbar", "taskbar", "taskbar tray icons"],
    ["Fonts", "fonts", "font typeface"], ["Installed apps", "appsfeatures", "apps programs uninstall remove installed"],
    ["Default apps", "defaultapps", "default browser apps open with"], ["Startup apps", "startupapps", "startup boot launch at sign in"],
    ["Optional features", "optionalfeatures", "features optional"], ["Your account", "yourinfo", "account profile picture"],
    ["Sign-in options", "signinoptions", "password pin windows hello fingerprint face login"], ["Email and accounts", "emailandaccounts", "email accounts"],
    ["Family", "family-group", "family parental"], ["Date and time", "dateandtime", "date time clock timezone"],
    ["Language and region", "regionlanguage", "language region country keyboard layout"], ["Gaming", "gaming-gamebar", "xbox game bar"],
    ["Game Mode", "gaming-gamemode", "game mode gaming performance"], ["Captures", "gaming-gamedvr", "record clips captures screen recording"],
    ["Accessibility", "easeofaccess", "ease of access"], ["Text size", "easeofaccess-display", "text size bigger font larger"],
    ["Colour filters", "easeofaccess-colorfilter", "color filters colour blind grayscale"], ["Narrator", "easeofaccess-narrator", "screen reader narrator"],
    ["Privacy and security", "privacy", "privacy permissions"], ["Microphone privacy", "privacy-microphone", "microphone mic permissions"],
    ["Camera privacy", "privacy-webcam", "camera webcam permissions"], ["Location", "privacy-location", "location gps"],
    ["Find my device", "findmydevice", "find lost device"], ["Windows Update", "windowsupdate", "update updates upgrade patch"],
    ["Recovery", "recovery", "reset recovery restore reinstall"], ["Activation", "activation", "activate product key license"],
    ["Backup", "backup", "backup onedrive"], ["For developers", "developers", "developer mode"],
    ["Remote Desktop", "remotedesktop", "remote desktop rdp"], ["Nearby sharing", "crossdevice", "nearby share sharing"],
    ["Projecting to this PC", "project", "cast project miracast"], ["About this PC", "about", "pc name specs system info rename computer"],
    ["Windows Security", "windowsdefender", "antivirus defender virus security firewall"], ["Troubleshoot", "troubleshoot", "fix problems troubleshooter"],
    ["Memory integrity", "windowsdefender://coreisolation", "core isolation hvci memory integrity virtualization vbs kernel protection"], ["Virus and threat protection", "windowsdefender://threat", "antivirus defender virus malware scan"],
    ["Real-time protection", "windowsdefender://threatsettings", "real time realtime protection tamper exclusions defender off antivirus"], ["Ransomware protection", "windowsdefender://ransomwareprotection", "controlled folder access ransomware"],
    ["Firewall", "windowsdefender://network", "firewall network protection"], ["App and browser control", "windowsdefender://appbrowser", "smartscreen reputation"],
    ["Potentially unwanted apps", "windowsdefender://smartscreenpua", "smartscreen pua blocking downloads"], ["Smart App Control", "windowsdefender://smartapp", "smart app control"],
    ["Exploit protection", "windowsdefender://exploitprotection", "exploit mitigation dep aslr cfg"], ["Device security", "windowsdefender://devicesecurity", "secure boot core isolation tpm"],
    ["Security processor", "windowsdefender://securityprocessor", "tpm trusted platform module"], ["Account protection", "windowsdefender://accountprotection", "dynamic lock hello"],
    ["Device encryption", "deviceencryption", "bitlocker encrypt drive"], ["Visual effects", "easeofaccess-visualeffects", "transparency animations effects scrollbars"],
    ["Mouse pointer and touch", "easeofaccess-mousepointer", "cursor size colour color pointer"], ["Contrast themes", "easeofaccess-highcontrast", "high contrast"],
    ["Accessibility keyboard", "easeofaccess-keyboard", "sticky keys filter keys toggle on-screen print screen"], ["Other users", "otherusers", "add account user family guest"],
    ["Passkeys", "savedpasskeys", "passkey saved"], ["Windows Insider", "windowsinsider", "insider beta dev preview"],
    ["Settings", "", "settings"],
];
// Where a page is on this Windows. Windows 10 has no Passkeys page and no Smart App Control (None: not offered); its transparency and animation switches are on its Display page
fn place(page: &str, ten: bool) -> Option<&str> { match page { "savedpasskeys" | "windowsdefender://smartapp" if ten => None, "easeofaccess-visualeffects" if ten => Some("easeofaccess-display"), _ => Some(page) } }
// Windows' own tools (opened as files, so Windows uses its usual program for each): [name, file under the Windows folder, words]
const TOOLS: [[&str; 3]; 25] = [
    ["Control Panel", "\\System32\\control.exe", "control panel classic"], ["Device Manager", "\\System32\\devmgmt.msc", "device manager drivers hardware"],
    ["Disk Management", "\\System32\\diskmgmt.msc", "disk management partition format drive"], ["Services", "\\System32\\services.msc", "services"],
    ["Event Viewer", "\\System32\\eventvwr.msc", "event viewer logs errors"], ["System Information", "\\System32\\msinfo32.exe", "system information specs hardware msinfo"],
    ["Sound control panel", "\\System32\\mmsys.cpl", "sound playback recording devices classic"], ["Network connections", "\\System32\\ncpa.cpl", "network adapters connections ncpa"],
    ["Power options", "\\System32\\powercfg.cpl", "power plan options classic"], ["Programs and Features", "\\System32\\appwiz.cpl", "uninstall programs features classic"],
    ["Registry Editor", "\\regedit.exe", "registry regedit"], ["Resource Monitor", "\\System32\\resmon.exe", "resource monitor"],
    ["Disk Cleanup", "\\System32\\cleanmgr.exe", "disk cleanup clean temp"],
    ["Mouse properties", "\\System32\\main.cpl", "mouse acceleration enhance pointer precision speed classic"], ["Create a restore point", "\\System32\\SystemPropertiesProtection.exe", "system restore point protection"],
    ["System Restore", "\\System32\\rstrui.exe", "restore undo earlier"], ["Advanced system settings", "\\System32\\SystemPropertiesAdvanced.exe", "advanced environment variables path system properties startup"],
    ["Performance options", "\\System32\\SystemPropertiesPerformance.exe", "visual effects virtual memory page file pagefile performance"], ["User Account Control", "\\System32\\UserAccountControlSettings.exe", "uac admin prompt user account control"],
    ["Windows Memory Diagnostic", "\\System32\\mdsched.exe", "ram memory test check diagnostic"], ["Defragment and optimise drives", "\\System32\\dfrgui.exe", "defrag optimize trim ssd drives"],
    ["Windows features", "\\System32\\OptionalFeatures.exe", "turn features on off hyper-v hyperv wsl sandbox"], ["Task Scheduler", "\\System32\\taskschd.msc", "task scheduler scheduled tasks"],
    ["Game controllers", "\\System32\\joy.cpl", "controller joystick gamepad"], ["Firewall rules", "\\System32\\WF.msc", "firewall advanced security inbound outbound rules ports"],
];
// Typed like Windows' Run box (Win+R): a program's own name, "regedit", "cmd", "services.msc", "dxdiag", finds that
// program (in Windows' folders, then the PATH) and puts it first, under its proper name when it has one here.
const RUN_NAMES: [(&str, &str); 40] = [
    ("cmd", "Command Prompt"), ("powershell", "Windows PowerShell"), ("pwsh", "PowerShell"), ("wt", "Terminal"),
    ("regedit", "Registry Editor"), ("taskmgr", "Task Manager"), ("msconfig", "System Configuration"), ("control", "Control Panel"),
    ("notepad", "Notepad"), ("calc", "Calculator"), ("mspaint", "Paint"), ("explorer", "File Explorer"),
    ("msinfo32", "System Information"), ("dxdiag", "DirectX Diagnostic Tool"), ("mstsc", "Remote Desktop Connection"), ("cleanmgr", "Disk Cleanup"),
    ("resmon", "Resource Monitor"), ("perfmon", "Performance Monitor"), ("eventvwr", "Event Viewer"), ("winver", "About Windows"),
    ("osk", "On-Screen Keyboard"), ("charmap", "Character Map"), ("magnify", "Magnifier"), ("snippingtool", "Snipping Tool"),
    ("services.msc", "Services"), ("devmgmt.msc", "Device Manager"), ("diskmgmt.msc", "Disk Management"), ("compmgmt.msc", "Computer Management"),
    ("gpedit.msc", "Group Policy Editor"), ("taskschd.msc", "Task Scheduler"), ("eventvwr.msc", "Event Viewer"), ("sysdm.cpl", "System Properties"),
    ("ncpa.cpl", "Network Connections"), ("appwiz.cpl", "Programs and Features"), ("mmsys.cpl", "Sound"), ("powercfg.cpl", "Power Options"),
    ("main.cpl", "Mouse Properties"), ("inetcpl.cpl", "Internet Options"), ("firewall.cpl", "Windows Defender Firewall"), ("timedate.cpl", "Date and Time"),
];
const FILLER: [&str; 16] = ["settings", "setting", "windows", "win", "open", "change", "menu", "page", "options", "option", "my", "the", "how", "to", "in", "of"];

// One thing a search found. The window only ever gets its place in the list; what is opened is looked up here again.
#[derive(Clone)]
pub struct Found { pub group: &'static str, pub name: String, pub sub: String, pub target: String, pub path: Option<String>, pub admin: bool, pub where_: Option<String>, pub app_index: Option<usize> }

fn sys() -> String { std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()) }
// path.extname: ".msc" of "services.msc", "" when there is none
fn extname(q: &str) -> &str { match q.rfind('.') { Some(i) if i > 0 && !q[..i].bytes().all(|c| c == b'.') => &q[i..], _ => "" } }
// the PATH folders that answered, looked at once a minute: a sleeping or unplugged drive in PATH must not slow every letter typed
fn path_dirs() -> Vec<String> {
    static KEPT: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    if let Some((t, l)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { if t.elapsed() < Duration::from_secs(60) { return l.clone(); } }
    let list: Vec<String> = std::env::var("PATH").unwrap_or_default().split(';').filter(|p| !p.is_empty() && is_dir(p)).map(|p| p.to_string()).collect();   // (not held across the slow is_dir calls)
    *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), list.clone()));
    list
}
fn run_command(q: &str) -> Option<Found> {
    if !(2..=40).contains(&q.len()) || !q.chars().all(|c| word(c) || c == '.' || c == '-') { return None; }   // one word, as typed in Run: /^[\w.-]{2,40}$/
    let exts: &[&str] = if extname(q).is_empty() { &[".exe", ".msc", ".cpl", ".bat", ".cmd"] } else { &[""] };
    let (sys, path) = (sys(), path_dirs());
    let named = |k: &str| RUN_NAMES.iter().find(|n| n.0 == k.to_lowercase()).map(|n| n.1.to_string());
    for d in [join(&[&sys, "System32"]), sys.clone()].iter().map(|s| s.as_str()).chain(path.iter().map(|s| s.as_str())) {
        for e in exts {
            let f = join(&[d, &format!("{q}{e}")]);
            if is_file(&f) {
                return Some(Found { group: "app", name: named(&format!("{q}{}", if *e == ".exe" { "" } else { e })).or_else(|| named(q)).unwrap_or_else(|| basename(&f).to_string()),
                    sub: basename(&f).to_string(), admin: [".exe", ".bat", ".cmd"].iter().any(|x| ends_ci(&f, x)), where_: Some(f.clone()), path: Some(f.clone()), target: f, app_index: None });
            }
        }
    }
    None
}
// How well a settings page or tool fits what was typed: 0 = its name starts the same, 1 = every word found, -1 = no.
fn fits(q_words: &[&str], name: &str, words: &str) -> i32 { fits_by(q_words, name, words, |h, w| h.starts_with(w)) }
// (nothing fits: one slip a word is forgiven, "integirty")
fn fits_near(q_words: &[&str], name: &str, words: &str) -> i32 { fits_by(q_words, name, words, |h, w| h.starts_with(w) || near(h, w)) }
// w, 5 letters or more, is the start of h with one letter wrong, missing, too many, or two swapped
fn near(h: &str, w: &str) -> bool {
    let (h, w): (Vec<char>, Vec<char>) = (h.chars().collect(), w.chars().collect()); if w.len() < 5 { return false; }
    let i = h.iter().zip(&w).take_while(|(a, b)| a == b).count(); if i == w.len() { return true; }
    let rest = |a: usize, b: usize| h.get(a..).is_some_and(|h| h.starts_with(w.get(b..).unwrap_or(&[])));
    rest(i + 1, i + 1) && i < h.len() || rest(i + 1, i) || rest(i, i + 1) || i + 1 < h.len() && i + 1 < w.len() && h[i] == w[i + 1] && h[i + 1] == w[i] && rest(i + 2, i + 2)
}
fn fits_by(q_words: &[&str], name: &str, words: &str, same: fn(&str, &str) -> bool) -> i32 {
    if q_words.is_empty() { return -1; }
    let (hay, name) = (format!("{name} {words}").to_lowercase(), name.to_lowercase());
    if !q_words.iter().all(|w| hay.split(|c: char| c.is_whitespace() || c == '-').any(|h| same(h, w))) { return -1; }
    if name.starts_with(&q_words.join(" ")) || name.starts_with(q_words[0]) { 0 } else { 1 }
}

// ---- scripts\search.ps1, kept running: one JSON request per line in, one answer per line out, matched by id ----
// Memory: a PowerShell helper costs 60-110 MB, so it closes itself when idle (90 s) and starts again on the next use.
// Search is woken as soon as the search panel opens (POST /search/warm), so it is ready before the first letter is typed.
#[derive(Default)]
struct Finder { stdin: Option<std::sync::Arc<Mutex<std::process::ChildStdin>>>,   // (its own lock: a write that blocks on a hung helper must not hold FINDER, which the 20s timeout needs to end it)
 asked: HashMap<u64, mpsc::Sender<J>>, no: u64, used: Option<Instant>, run: u64, pid: u32 }
static FINDER: Mutex<Option<Finder>> = Mutex::new(None);
fn finder<T>(f: impl FnOnce(&mut Finder) -> T) -> T { f(FINDER.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Finder::default)) }
// A helper that stopped answering is ended for good (closing stdin would not stop a hung one); the next search starts a fresh one.
fn kill_finder(f: &mut Finder) {
    f.stdin = None; f.asked.clear();   // the ones waiting get {} at once, not after 20 seconds
    if f.pid != 0 { let _ = std::process::Command::new("taskkill").args(["/F", "/PID", &f.pid.to_string()]).creation_flags(0x0800_0000).spawn(); f.pid = 0; }
}
pub fn start_finder() {
    static SWEEP: std::sync::Once = std::sync::Once::new();
    SWEEP.call_once(|| { std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(15));
        finder(|f| if f.stdin.is_some() && f.asked.is_empty() && f.used.is_none_or(|t| t.elapsed() > Duration::from_secs(90)) { kill_finder(f); });   // ends it, so it exits (~40 MB back; opening search starts it again)
    }); });
    finder(|f| {
        f.used = Some(Instant::now());
        if f.stdin.is_some() { return; }
        let Ok(mut child) = std::process::Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &script("search.ps1")])
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).creation_flags(0x0800_0000).spawn() else { return };
        (f.stdin, f.run, f.pid) = (child.stdin.take().map(|i| std::sync::Arc::new(Mutex::new(i))), f.run + 1, child.id());
        let (out, run) = (child.stdout.take(), f.run);
        std::thread::spawn(move || {
            if let Some(out) = out { for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                let Some(r) = J::strict(line.trim_start_matches('\u{feff}')) else { continue };
                if let Some(tx) = finder(|f| f.asked.remove(&(r.get("id").num() as u64))) { let _ = tx.send(r); }
            } }
            let _ = child.wait();
            finder(|f| if f.run == run { f.stdin = None; f.pid = 0; f.asked.clear(); });   // pid 0: a later kill must not hit a reused process id
        });
    });
}
// msg: the request's fields after its id. Answers what search.ps1 said, or {} after 20 seconds without a word (long, so one slow preview waiting in the queue does not kill the helper for the rest).
pub fn ask(msg: &[(&str, J)]) -> J {
    start_finder();
    let (tx, rx) = mpsc::channel();
    let (id, run, pipe) = finder(|f| { f.no += 1; f.asked.insert(f.no, tx); (f.no, f.run, f.stdin.clone()) });
    let mut line = J::Obj(vec![("id".into(), J::Num(id as f64))]);
    for (k, v) in msg { line.put(k, v.clone()); }
    let sent = pipe.is_some_and(|p| { let mut i = p.lock().unwrap_or_else(|e| e.into_inner()); i.write_all(format!("{}\n", line.js()).as_bytes()).and_then(|_| i.flush()).is_ok() });
    if !sent { finder(|f| { f.asked.remove(&id); }); }   // no helper to answer: say so at once
    // only end the helper this request was sent to: a newer one may already be running
    rx.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| { finder(|f| { f.asked.remove(&id); if f.run == run { kill_finder(f); } }); J::Obj(vec![]) })
}
// The icon of a program, shortcut or file, saved as data\icons\<id>.png (search.ps1 makes it); nothing to do if it is there
pub fn icon_for(thing: &str, id: &str) {
    let png = super::icon(id);
    if thing.is_empty() || exists(&png) { return; }
    ask(&[("cmd", J::s("icon")), ("path", J::s(thing)), ("out", J::Str(png)), ("size", J::Num(128.0)), ("preview", J::Bool(false))]);
}

// What kind of file it is, in words: Windows gives a program's inner name for some ("WMP11.AssocFile.MP4", "txtfilelegacy"): "MP4 file"
fn kind_of(name: &str, kind: &str) -> String {
    let inner = !kind.contains(' ') && (kind.contains('.') || kind.starts_with(|c: char| c.is_ascii_lowercase()));
    match extname(name).trim_start_matches('.') { "" if inner => "File".into(), e if inner => format!("{} file", e.to_uppercase()), _ => kind.into() }
}
// A shortcut that says nothing new: to an app already found under that name, or the same name to the same place as one
// before it. (Uninstallers share a name and are not the same thing; a shortcut whose place is unknown stays.)
fn repeated(name: &str, link: &str, apps: &[String], seen: &mut Vec<(String, String)>) -> bool {
    let low = name.to_lowercase();
    let Some(stem) = low.strip_suffix(".lnk").or_else(|| low.strip_suffix(".url")) else { return false };
    if stem.starts_with("uninstall") { return false; }
    if apps.iter().any(|a| a == stem) { return true; }
    let it = (stem.to_string(), link.to_lowercase());
    if link.is_empty() { return false; }
    if seen.contains(&it) { return true; }
    seen.push(it); false
}

// "Run as administrator" only where it opens something: not the Store apps Windows says no to, web links, or documents (an id that is a path)
fn can_admin(id: &str, no_admin: &[String]) -> bool {
    !no_admin.iter().any(|n| n == id) && !id.contains("://") && (!id.contains('\\') || [".exe", ".bat", ".cmd", ".msc"].iter().any(|x| ends_ci(id, x)))
}

pub fn search(q: &str) -> J {
    let low = q.to_lowercase();
    let (start_apps, no_admin) = { let h = st(); (h.start_apps.clone(), h.no_admin.clone()) };
    let words: Vec<&str> = low.split_whitespace().collect();
    // apps: starts with what was typed, then every typed word starts a word of the name ("vs code"), then the text anywhere in it
    let (q_words, wants_settings): (Vec<&str>, bool) = (words.iter().filter(|w| !FILLER.contains(w)).cloned().collect(), words.iter().any(|w| w.starts_with("setting")));
    let want: &[&str] = if !q_words.is_empty() { &q_words } else if wants_settings { &["settings"] } else { &[] };
    let ten = windows_10();
    let score = |fits: fn(&[&str], &str, &str) -> i32| { let mut l: Vec<(i32, usize, bool, &[&str; 3])> = SETTINGS_PAGES.iter().filter(|p| place(p[1], ten).is_some()).map(|p| (false, p)).chain(TOOLS.iter().map(|p| (true, p))).enumerate().map(|(n, (tool, p))| (fits(want, p[0], p[2]), n, tool, p)).filter(|x| x.0 >= 0).collect(); l.sort_by_key(|x| (x.0, x.1)); l };
    let mut hits: Vec<(usize, usize)> = start_apps.iter().enumerate().filter_map(|(i, a)| { let n = a.0.to_lowercase();
        let r = if n.starts_with(&low) { 0 } else if fits(&words, &a.0, "") >= 0 { 1 } else { 2 };
        Some((r * 1000 + if r == 2 { n.find(&low)?.min(999) } else { 0 }, i)) }).collect();
    hits.sort_by_key(|h| h.0);
    let app = |i: usize| { let a = &start_apps[i];
        Found { group: "app", name: a.0.clone(), sub: "App".into(), target: format!("shell:AppsFolder\\{}", a.1), path: None, app_index: Some(i), admin: can_admin(&a.1, &no_admin), where_: games::where_of(&a.1) } };
    let mut apps: Vec<Found> = hits.iter().take(6).map(|h| app(h.1)).collect();
    let page = |(_, _, tool, p): &(i32, usize, bool, &[&str; 3])| Found { group: "setting", name: p[0].into(), sub: if *tool { "Windows tool" } else { "Windows setting" }.into(),
        target: if *tool { format!("{}{}", sys(), p[1]) } else if p[1].contains("://") { p[1].into() } else { format!("ms-settings:{}", place(p[1], ten).unwrap_or("")) }, path: None, admin: false, where_: None, app_index: None };
    let mut pages: Vec<Found> = score(fits).iter().take(5).map(page).collect();
    // the program typed by its own name (Run box): first of all; the same thing again lower down left out
    let run = run_command(js_trim(q));
    if let Some(run) = &run {
        let same = |x: &Found| x.name == run.name || x.target.to_lowercase() == run.target.to_lowercase();
        apps.retain(|x| !same(x)); apps.truncate(5); apps.insert(0, run.clone());
        pages.retain(|x| !same(x));
    }
    let r = if js_trim(q).chars().count() < 2 { J::Obj(vec![]) } else { ask(&[("cmd", J::s("find")), ("q", J::s(q))]) };   // one letter would only wake the file index for nothing
    let mut links: Vec<(String, String)> = vec![];
    let app_names: Vec<String> = apps.iter().map(|a| a.name.to_lowercase()).collect();
    let files: Vec<Found> = r.get("files").arr().iter().filter(|f| !repeated(f.get("name").str(), f.get("link").str(), &app_names, &mut links)).filter(|f| f.get("path").truthy() && !run.as_ref().is_some_and(|run| f.get("path").str().to_lowercase() == run.target.to_lowercase())).map(|f| {
        let p = f.get("path").str().to_string();
        Found { group: "file", name: f.get("name").str().into(), sub: if f.get("folder").truthy() { "Folder".into() } else if f.get("type").truthy() { kind_of(f.get("name").str(), f.get("type").str()) } else { "File".into() },
            admin: [".exe", ".bat", ".cmd", ".lnk"].iter().any(|x| ends_ci(&p, x)), where_: Some(p.clone()), path: Some(p.clone()), target: p, app_index: None } // (not .msi or .ps1: Windows has no "runas" for those)
    }).collect();
    // nothing at all: one typing slip a word forgiven (never before a file: a folder "Games" is not a slip for "game")
    if apps.is_empty() && pages.is_empty() && files.is_empty() { apps = start_apps.iter().enumerate().filter(|(_, a)| fits_near(&words, &a.0, "") >= 0).take(6).map(|(i, _)| app(i)).collect(); pages = score(fits_near).iter().take(5).map(page).collect(); }
    // asked for settings ("display settings"): those first; otherwise apps, then settings, then files
    let list: Vec<Found> = if wants_settings { pages.into_iter().chain(apps).chain(files).collect() } else { apps.into_iter().chain(pages).chain(files).collect() };
    let results = J::Arr(list.iter().enumerate().map(|(i, x)| {
        let mut o = J::Obj(vec![("i".into(), J::Num(i as f64)), ("group".into(), J::s(x.group)), ("name".into(), J::s(&x.name)), ("sub".into(), J::s(&x.sub)), ("path".into(), J::s(x.path.as_deref().unwrap_or(""))),
            ("admin".into(), J::Bool(x.admin)), ("where".into(), J::Bool(x.where_.as_ref().is_some_and(|w| !w.is_empty())))]);
        if let Some(n) = x.app_index { o.put("appIndex", J::Num(n as f64)); }
        o
    }).collect());
    let mut h = st();
    h.search_no += 1; let sid = h.search_no;
    keep(&mut h.searches, sid, list);
    J::Obj(vec![("sid".into(), J::Num(sid as f64)), ("results".into(), results)])
}
// the last 6 result lists stay, so a click can say "result 3 of search 12"
fn keep(searches: &mut Vec<(u64, Vec<Found>)>, sid: u64, list: Vec<Found>) { searches.push((sid, list)); if searches.len() > 6 { searches.remove(0); } }
pub fn lookup(searches: &[(u64, Vec<Found>)], sid: &str, i: &str) -> Option<Found> { searches.iter().find(|s| Some(s.0) == sid.parse().ok()).and_then(|s| s.1.get(i.parse::<usize>().ok()?)).cloned() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn administrator_only_where_it_works() {
        let no = vec!["Calc!App".to_string()];
        assert!(can_admin("Paint!App", &no) && can_admin(r"{G}\cmd.EXE", &no));
        assert!(!can_admin("Calc!App", &no) && !can_admin("https://x.y", &no) && !can_admin(r"{G}\readme.txt", &no));
    }
    // "result N of search S": only the last 6 searches answer, and a bad number finds nothing
    #[test]
    fn open_result_lookup() {
        let item = |n: &str| Found { group: "app", name: n.into(), sub: String::new(), target: String::new(), path: None, admin: false, where_: None, app_index: None };
        let mut s = vec![];
        for sid in 1..=7u64 { keep(&mut s, sid, vec![item(&format!("a{sid}")), item(&format!("b{sid}"))]); }
        assert_eq!(s.len(), 6);
        assert!(lookup(&s, "1", "0").is_none());   // pushed out
        assert!(lookup(&s, "99", "0").is_none());
        assert_eq!(lookup(&s, "7", "1").map(|f| f.name), Some("b7".to_string()));
        assert_eq!(lookup(&s, "2", "0").map(|f| f.name), Some("a2".to_string()));
        for bad in ["-1", "x", "", "2", "1.5"] { assert!(lookup(&s, "7", bad).is_none(), "{bad}"); }
        assert!(lookup(&s, "-7", "0").is_none() && lookup(&s, "", "0").is_none());
    }
    #[test]
    fn kinds_and_repeats() {
        assert_eq!((kind_of("a.b.mp4", "WMP11.AssocFile.MP4").as_str(), kind_of("n.txt", "txtfilelegacy").as_str(), kind_of("s.exe", "Application").as_str(), kind_of("v.vdf", "VDF File").as_str()), ("MP4 file", "TXT file", "Application", "VDF File"));
        let (apps, mut seen) = (vec!["steam".to_string()], vec![]);
        let mut r = |n: &str, l: &str| repeated(n, l, &apps, &mut seen);
        assert!(r("Steam.lnk", "C:\\s.exe") && !r("Steam.txt", "") && !r("Game.url", "https://a") && r("game.url", "https://A") && !r("Game.url", "https://b"));
        assert!(!r("Uninstall.lnk", "C:\\a") && !r("Uninstall.lnk", "C:\\a") && !r("x.lnk", "") && !r("x.lnk", ""));
    }
    #[test]
    fn windows_10_is_not_sent_to_pages_it_lacks() {
        let l = |ten| SETTINGS_PAGES.iter().filter_map(|p| place(p[1], ten)).collect::<Vec<_>>();
        assert_eq!(l(false), SETTINGS_PAGES.iter().map(|p| p[1]).collect::<Vec<_>>());   // (Windows 11: every page as it is)
        assert!(l(true).len() == SETTINGS_PAGES.len() - 2 && !l(true).contains(&"easeofaccess-visualeffects"));
    }
    #[test]
    fn settings_pages_and_run_names() {
        assert_eq!([fits(&["display"], "Display", "screen monitor"), fits(&["refresh", "rate"], "Advanced display", "refresh rate hz"), fits(&["monitor"], "Display", "screen monitor"), fits(&["zzz"], "Display", "screen"), fits(&[], "Display", "")], [0, 1, 1, -1, -1]);
        let first = |q: &[&str], f: fn(&[&str], &str, &str) -> i32| SETTINGS_PAGES.iter().chain(&TOOLS).filter(|p| f(q, p[0], p[2]) >= 0).min_by_key(|p| f(q, p[0], p[2])).map(|p| p[0]);
        assert_eq!([first(&["memory", "integrity"], fits), first(&["core", "isolation"], fits), first(&["memory", "integirty"], fits), first(&["memory", "integirty"], fits_near), first(&["restore", "point"], fits), first(&["hags"], fits)], [Some("Memory integrity"), Some("Memory integrity"), None, Some("Memory integrity"), Some("Create a restore point"), Some("Graphics")]);
        for (h, w, yes) in [("integrity", "integrty", true), ("integrity", "inntegrity", true), ("integrity", "integrety", true), ("bluetooth", "blutoo", true), ("display", "displayy", true), ("display", "dsiplya", false), ("sound", "soun", false), ("sound", "mouse", false)] { assert_eq!(near(h, w), yes, "{h} {w}"); }
        assert_eq!(fits(&["wi"], "Wi-Fi", "wifi wireless"), 0); assert_eq!(fits(&["fi"], "Wi-Fi", ""), 1);
        assert_eq!([extname("services.msc"), extname("cmd"), extname(".x"), extname("a.b.c")], [".msc", "", "", ".c"]);
        let cmd = run_command("cmd").expect("cmd is on every Windows PC");
        assert_eq!((cmd.name.as_str(), cmd.sub.to_lowercase().as_str(), cmd.admin), ("Command Prompt", "cmd.exe", true));
        assert_eq!(run_command("services.msc").map(|f| (f.name, f.admin)), Some(("Services".to_string(), false)));
        assert!(run_command("no such program here").is_none() && run_command("a").is_none() && run_command("..\\cmd").is_none());
    }
}
