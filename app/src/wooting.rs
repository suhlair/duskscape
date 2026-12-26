// ---- A Wooting keyboard's lights following the album cover (Customize > Music > Keyboard). ----
// Wooting's own RGB SDK (vendor\wooting; the copy duskscape. loads is bin\wooting-rgb-sdk64.dll, beside duskscape.exe) is loaded
// the first time it is needed. No DLL, or no keyboard: nothing happens, quietly. Every call into it is made on ONE thread
// (run): the SDK is not thread-safe and a USB write can block. The rest of duskscape. only pokes that thread (poke, in_game,
// status, quit). The colour sums are plain functions, tested at the bottom.
use crate::{gfx, json::J, net};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const DLL: &str = "wooting-rgb-sdk64.dll";
const ROWS: usize = 6; const COLS: usize = 21;      // the SDK's own grid (WOOTING_RGB_ROWS x WOOTING_RGB_COLS), whatever the keyboard
type Frame = [u8; ROWS * COLS * 3];                 // a whole keyboard: red, green, blue for each key, row by row
const STEPS: u32 = 8; const STEP: Duration = Duration::from_millis(30);  // a change of colours fades over 240 ms
const FLOOR: f32 = 70.0;                            // no key darker than this (its strongest colour, of 255): a dark key looks broken
const NONE: &str = "No Wooting keyboard found";

// WOOTING_USB_META (wooting-usb.h), as far as it is read here
#[repr(C)] struct Meta { connected: u8, model: *const std::ffi::c_char, max_rows: u8, max_columns: u8, led_index_max: u8, device_type: i32, v2_interface: u8, layout: i32 }
struct Sdk {
    connected: unsafe extern "C" fn() -> u8,           // wooting_rgb_kbd_connected: finds and opens it; changes no light
    set_full: unsafe extern "C" fn(*const u8) -> u8,   // wooting_rgb_array_set_full: a Frame into the SDK's own copy
    update: unsafe extern "C" fn() -> u8,              // wooting_rgb_array_update_keyboard: ...and that copy to the keyboard
    reset: unsafe extern "C" fn() -> u8,               // wooting_rgb_reset_rgb: the keyboard's own lights (its Wootility profile) again
    info: unsafe extern "C" fn() -> *const Meta,       // wooting_rgb_device_info
    on_lost: unsafe extern "C" fn(unsafe extern "C" fn()), // wooting_rgb_set_disconnected_cb
}
struct Device { model: String, rows: usize, cols: usize, kind: i32, layout: i32 }

#[link(name = "kernel32")] extern "system" { fn LoadLibraryW(name: *const u16) -> isize; fn GetProcAddress(lib: isize, name: *const u8) -> usize; }

// The DLL, by its full path only (never searched for by name): beside duskscape.exe, or in vendor\wooting one folder up.
fn load() -> Option<Sdk> {
    use std::os::windows::ffi::OsStrExt;
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let lib = [dir.join(DLL), dir.join("..").join("vendor").join("wooting").join(DLL)].iter().filter(|p| p.is_file()).find_map(|p| {
        let w: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
        let h = unsafe { LoadLibraryW(w.as_ptr()) };
        (h != 0).then_some(h)
    })?;
    let f = |name: &str| { let a = unsafe { GetProcAddress(lib, format!("{name}\0").as_ptr()) }; (a != 0).then_some(a) };
    unsafe {
        Some(Sdk { connected: std::mem::transmute::<usize, unsafe extern "C" fn() -> u8>(f("wooting_rgb_kbd_connected")?),
            set_full: std::mem::transmute::<usize, unsafe extern "C" fn(*const u8) -> u8>(f("wooting_rgb_array_set_full")?),
            update: std::mem::transmute::<usize, unsafe extern "C" fn() -> u8>(f("wooting_rgb_array_update_keyboard")?),
            reset: std::mem::transmute::<usize, unsafe extern "C" fn() -> u8>(f("wooting_rgb_reset_rgb")?),
            info: std::mem::transmute::<usize, unsafe extern "C" fn() -> *const Meta>(f("wooting_rgb_device_info")?),
            on_lost: std::mem::transmute::<usize, unsafe extern "C" fn(unsafe extern "C" fn())>(f("wooting_rgb_set_disconnected_cb")?) })
    }
}
// The keyboard plugged in now, if any. Only looks: no light changes.
// shortcut: the first Wooting keyboard only; with two plugged in the other keeps its own lights (wooting_usb_select_device would reach it).
fn device(s: &Sdk) -> Option<Device> {
    unsafe {
        if (s.connected)() == 0 { return None; }
        let m = (s.info)();
        if m.is_null() || (*m).connected == 0 { return None; }
        let m = &*m;
        let model = if m.model.is_null() { "Wooting".to_string() } else { std::ffi::CStr::from_ptr(m.model).to_string_lossy().into_owned() };
        let size = |n: u8, most: usize| if n == 0 { most } else { (n as usize).min(most) }; // (a keyboard that does not say: the whole grid)
        Some(Device { model, rows: size(m.max_rows, ROWS), cols: size(m.max_columns, COLS), kind: m.device_type, layout: m.layout })
    }
}

// "--wooting-check": is the DLL there, is a keyboard plugged in, which one. Changes no light.
pub fn check() -> String {
    let Some(s) = load() else { return format!("{DLL}: not found beside duskscape.exe or in ..\\vendor\\wooting (or Windows would not load it)") };
    match device(&s) {
        None => format!("{DLL} loaded. {NONE}."),
        Some(d) => format!("{DLL} loaded. Wooting keyboard found: {}; layout: {}; lights: {} rows x {} columns; type: {}", d.model,
            ["unknown", "ANSI", "ISO", "JIS", "ANSI split", "ISO split"].get((d.layout + 1) as usize).unwrap_or(&"unknown"), d.rows, d.cols,
            ["?", "tenkeyless", "full size", "60%", "3-key keypad", "80%"].get(d.kind as usize).unwrap_or(&"?")),
    }
}
// "--wooting-test": the whole keyboard green for 3 seconds, then its own lights back; says what the SDK answered each time.
pub fn test() -> String {
    let Some(s) = load() else { return "DLL not loaded".into() };
    let Some(d) = device(&s) else { return "no keyboard".into() };
    let f: Frame = std::array::from_fn(|i| if i % 3 == 1 { 255 } else { 0 });
    let mut log = format!("{} {}x{}: ", d.model, d.rows, d.cols);
    for n in 0..10 { let (a, b) = unsafe { ((s.set_full)(f.as_ptr()), (s.update)()) }; if n == 0 || n == 9 { log += &format!("set_full={a} update={b}; "); } std::thread::sleep(Duration::from_millis(300)); }
    log + &format!("reset={}", unsafe { (s.reset)() })
}
// The watchdog's turn: the hub has ended and duskscape.exe with it, perhaps with no chance to hand the keyboard back. If the
// lights were duskscape.'s (the saved settings say so), the keyboard's own come back.
pub fn release(settings: &std::path::Path) {
    if !std::fs::read_to_string(settings).is_ok_and(|t| matches!(J::parse(&t).get("kbMode").str(), "colour" | "glow")) { return; }
    if let Some(s) = load() { unsafe { if (s.connected)() != 0 { (s.reset)(); } } }
}

// ---- the colour sums ----
// The album background (gfx::album_glow's 64x64 picture) as rows x cols keys: a band across its middle, as wide as the
// picture and as tall as a keyboard is beside its width, each key the average of its patch. A strip of the background.
pub fn sample(p: &gfx::Px, rows: usize, cols: usize) -> Vec<[u8; 3]> {
    let (w, h) = (p.w as usize, p.h as usize);
    if w == 0 || h == 0 || p.px.len() < w * h * 4 { return vec![[0; 3]; rows * cols]; }
    let band = (h * rows / cols).clamp(1, h);
    let top = (h - band) / 2;
    (0..rows * cols).map(|n| {
        let (r, c) = (n / cols, n % cols);
        let (x0, y0) = ((c * w / cols).min(w - 1), (top + r * band / rows).min(h - 1));
        let (x1, y1) = (((c + 1) * w / cols).clamp(x0 + 1, w), (top + (r + 1) * band / rows).clamp(y0 + 1, h));
        let mut sum = [0u32; 3];
        for y in y0..y1 { for x in x0..x1 { let i = (y * w + x) * 4; sum[0] += p.px[i + 2] as u32; sum[1] += p.px[i + 1] as u32; sum[2] += p.px[i] as u32; } } // (the picture is blue, green, red)
        sum.map(|v| (v / ((x1 - x0) * (y1 - y0)) as u32) as u8)
    }).collect()
}
// Colours made for a screen, into colours for LEDs, which want them strong: each key half as colourful again and never
// darker than FLOOR; then the whole keyboard lifted until its brightest key is at full; then the brightness slider (0.1..1).
pub fn light(keys: &mut [[u8; 3]], bright: f32) {
    let strong: Vec<[f32; 3]> = keys.iter().map(|k| {
        let c = k.map(|v| v as f32);
        let mid = (c[0] + c[1] + c[2]) / 3.0;
        let c = c.map(|v| (mid + (v - mid) * 1.5).clamp(0.0, 255.0));
        let max = c[0].max(c[1]).max(c[2]);
        if max < 1.0 { [FLOOR; 3] } else { c.map(|v| v * max.max(FLOOR) / max) }
    }).collect();
    let top = strong.iter().flatten().fold(FLOOR, |a, &v| a.max(v));
    // (dimmer keys lifted towards the brightest - the square root of how bright each is - so the whole keyboard glows
    // and not only the cover's brightest patch; each key keeps its own colour)
    let b = bright.clamp(0.1, 1.0);
    for (k, c) in keys.iter_mut().zip(strong) {
        let m = c[0].max(c[1]).max(c[2]) / top;
        let up = if m > 0.0 { m.sqrt() / m } else { 1.0 };
        *k = c.map(|v| (v / top * up * 255.0 * b).round().min(255.0) as u8);
    }
}
// rows x cols keys into the SDK's grid (a smaller keyboard fills its top-left part; the rest does not exist: black)
pub fn frame(keys: &[[u8; 3]], cols: usize) -> Frame {
    let mut f = [0u8; ROWS * COLS * 3];
    for (n, k) in keys.iter().enumerate() { let (r, c) = (n / cols.max(1), n % cols.max(1)); if r < ROWS && c < COLS { f[(r * COLS + c) * 3..][..3].copy_from_slice(k); } }
    f
}
// a fade's step: `step` of `steps` of the way from one keyboard-full of colours to another
pub fn blend(from: &Frame, to: &Frame, step: u32, steps: u32) -> Frame {
    let t = step.min(steps) as f32 / steps.max(1) as f32;
    std::array::from_fn(|i| (from[i] as f32 + (to[i] as f32 - from[i] as f32) * t).round() as u8)
}
fn rgb(hex: &str) -> Option<[u8; 3]> {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() { return None; }
    Some([u8::from_str_radix(&h[0..2], 16).ok()?, u8::from_str_radix(&h[2..4], 16).ok()?, u8::from_str_radix(&h[4..6], 16).ok()?])
}
// What the keys show, before the brightness: "glow" = a strip of the album background; "colour" (and glow with no cover) =
// the cover's strongest colour everywhere (the same sum as "Follow the album cover"), or the accent for no or a grey cover.
fn keys_for(mode: &str, cover: &[u8], accent: [u8; 3], detail: f32, cover_bright: f64, rows: usize, cols: usize) -> Vec<[u8; 3]> {
    if mode == "glow" { if let Some(p) = gfx::decode(cover, None, None) { return sample(&gfx::album_glow(&p, false, detail, cover_bright), rows, cols); } }
    vec![gfx::decode(cover, Some((32, 32)), None).and_then(|p| gfx::cover_colour(&p)).and_then(|h| rgb(&h)).unwrap_or(accent); rows * cols]
}

// ---- the thread, and how the rest of duskscape. reaches it ----
enum Cmd { Poke, Check, Quit(mpsc::Sender<()>) }
static TX: OnceLock<mpsc::Sender<Cmd>> = OnceLock::new();
static POKED: AtomicBool = AtomicBool::new(false); // a Poke is already waiting: ten changes at once are read once
static GAME: AtomicBool = AtomicBool::new(false);  // a game fills a screen and is in front (main.rs's tick)
static LOST: AtomicBool = AtomicBool::new(false);  // the SDK says the keyboard was unplugged
static STATUS: Mutex<&'static str> = Mutex::new(NONE);
unsafe extern "C" fn lost() { LOST.store(true, Relaxed); }
fn send(c: Cmd) -> bool { TX.get().is_some_and(|t| t.send(c).is_ok()) }

pub fn start(proxy: tao::event_loop::EventLoopProxy<crate::Msg>) {
    let (tx, rx) = mpsc::channel();
    if TX.set(tx).is_ok() { std::thread::spawn(move || run(rx, proxy)); poke(); }
}
// the settings, the song or the colours changed: look again
pub fn poke() { if !POKED.swap(true, Relaxed) { send(Cmd::Poke); } }
pub fn in_game(on: bool) { if GAME.swap(on, Relaxed) != on { poke(); } }
// Customize's line, "Wooting keyboard found: <model>" or not; asking also has the thread look again (every 3 s at most)
pub fn status() -> &'static str {
    static ASKED: Mutex<Option<Instant>> = Mutex::new(None);
    if let Ok(mut a) = ASKED.lock() { if a.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) { *a = Some(Instant::now()); send(Cmd::Check); } }
    STATUS.lock().map_or(NONE, |s| *s)
}
// duskscape. is closing: the keyboard's own lights back first (waits for that, 0.4 s at most)
pub fn quit() {
    let (done, wait) = mpsc::channel();
    if send(Cmd::Quit(done)) { let _ = wait.recv_timeout(Duration::from_millis(400)); }
}

fn run(rx: mpsc::Receiver<Cmd>, proxy: tao::event_loop::EventLoopProxy<crate::Msg>) {
    let get = |p: &str| net::fetch(p, false).map(|b| J::parse(&String::from_utf8_lossy(&b)));
    let (mut sdk, mut tried, mut found) = (None::<Sdk>, false, false);
    let (mut rows, mut cols) = (ROWS, COLS);
    let mut lit: Option<Frame> = None;                    // what duskscape. has put on the keyboard (None: it shows its own lights)
    let mut fade: Option<(Frame, Frame, u32)> = None;     // from, to, steps done
    let mut checked: Option<Instant> = None;              // when it was last asked whether it is plugged in
    let (mut s, mut art_now) = (J::parse("{}"), 0.0f64);  // the settings, and the playing song's cover (its version; 0 = none)
    let mut cover = (0.0f64, Vec::<u8>::new());           // the cover fetched last: its version and the picture file
    let mut made = (String::new(), Vec::<[u8; 3]>::new()); // the keys' colours before the brightness, and what they were made from
    loop {
        let mut asked = false;
        // (while duskscape. holds the lights it says them again twice a second: the keyboard, or Wootility if it is open, goes
        // back to its own lights by itself otherwise, and duskscape.'s colours only flashed up when something changed)
        match rx.recv_timeout(if fade.is_some() { STEP } else if lit.is_some() { Duration::from_millis(500) } else { Duration::from_secs(3) }) {
            Ok(Cmd::Quit(done)) => { if let (Some(k), true) = (&sdk, lit.is_some()) { unsafe { (k.reset)(); } } let _ = done.send(()); return; }
            Ok(Cmd::Check) => asked = true,
            Ok(Cmd::Poke) => {
                POKED.store(false, Relaxed);
                if let Some(j) = get("/settings") { s = j; }
                if matches!(s.get("kbMode").str(), "colour" | "glow") { if let Some(m) = get("/media") { art_now = if m.get("title").truthy() { m.get("art").num() } else { 0.0 }; } }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {} // (the colour re-send below runs on every wake; a new cover arrives through Poke)
            Err(_) => return,
        }
        let mode = s.get("kbMode").str();
        // on: duskscape. should hold the lights now. Not in a game, unless "Leave the keyboard alone in games" is switched off ("kbgames")
        let on = matches!(mode, "colour" | "glow") && !(GAME.load(Relaxed) && !s.get("beta").has_str("kbgames"));
        // Is it plugged in? Asked every 3 s while the option is on (so one plugged in later is picked up), or when Customize asks.
        if asked || (on && checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(3))) {
            checked = Some(Instant::now());
            if !tried { tried = true; sdk = load(); if let Some(k) = &sdk { unsafe { (k.on_lost)(lost); } } }
            let dev = sdk.as_ref().and_then(device);
            if LOST.swap(false, Relaxed) || dev.is_none() { lit = None; fade = None; } // unplugged (even if back already): it shows its own lights again
            found = dev.is_some();
            if let Some(d) = &dev { rows = d.rows; cols = d.cols; }
            let text = dev.map_or(NONE.to_string(), |d| format!("Wooting keyboard found: {}", d.model));
            if let Ok(mut st) = STATUS.lock() { if *st != text { *st = { static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new()); let mut seen = SEEN.lock().unwrap(); match seen.iter().find(|t| **t == text) { Some(t) => *t, None => { let t: &'static str = Box::leak(text.into_boxed_str()); seen.push(t); t } } }; let _ = proxy.send_event(crate::Msg::Repaint); } } // (each distinct text is kept once, so plugging in and out never adds more: the help line needs a &'static str)
        }
        let Some(k) = sdk.as_ref().filter(|_| found) else { continue };
        if !on { if lit.take().is_some() { fade = None; unsafe { (k.reset)(); } } continue; } // switched off, or a game: handed back
        let accent = rgb(s.get("liveAccent").str()).or_else(|| rgb(s.get("accent").str())).unwrap_or([232, 23, 63]);
        let (detail, cover_bright) = (gfx::detail_sigma(s.get("coverDetail")), s.get("coverBright").num());
        let key = format!("{mode}|{art_now}|{rows}x{cols}|{accent:?}|{detail}|{cover_bright}");
        if key != made.0 {
            if cover.0 != art_now { if art_now == 0.0 { cover = (art_now, vec![]); } else if let Some(b) = net::fetch(&format!("/art?v={art_now}"), false).filter(|b| !b.is_empty()) { cover = (art_now, b); } }   // a failed fetch is tried again, not kept as the empty picture
            made = (key, keys_for(mode, &cover.1, accent, detail, cover_bright, rows, cols));
            if cover.0 != art_now { made.0.clear(); } // (still the last song's cover: asked for again on the next look)
        }
        let mut keys = made.1.clone();
        let b = s.get("kbBright").num();
        light(&mut keys, if b > 0.0 { b as f32 / 100.0 } else { 0.8 });
        let to = frame(&keys, cols);
        let write = |f: &Frame| unsafe { (k.set_full)(f.as_ptr()); (k.update)() != 0 };
        let ok = match lit {
            None => { fade = None; lit = Some(to); write(&to) } // taking over: straight to the colours (what it showed before is not known)
            Some(now) => {
                if fade.as_ref().map_or(now, |f| f.1) != to { fade = Some((now, to, 0)); } // new colours: fade to them from what shows now
                match &mut fade {
                    Some((a, b, n)) => { *n += 1; let f = blend(a, b, *n, STEPS); lit = Some(f); if *n >= STEPS { fade = None; } write(&f) }
                    None => write(&now), // nothing changed: said again, so it stays
                }
            }
        };
        if !ok { found = false; lit = None; fade = None; } // the write failed (unplugged): looked for again in 3 s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_strip_of_the_picture() {
        // left half red, right half blue, a green line along the very top (outside the middle band: never sampled)
        let mut p = gfx::Px { w: 64, h: 64, px: vec![255; 64 * 64 * 4] };
        for y in 0..64 { for x in 0..64 { let i = (y * 64 + x) * 4; let c = if y == 0 { [0, 255, 0] } else if x < 32 { [255, 0, 0] } else { [0, 0, 255] }; p.px[i] = c[2]; p.px[i + 1] = c[1]; p.px[i + 2] = c[0]; } }
        let k = sample(&p, 6, 21);
        assert_eq!(k.len(), 126);
        assert_eq!((k[0], k[20], k[5 * 21], k[125]), ([255, 0, 0], [0, 0, 255], [255, 0, 0], [0, 0, 255]));
        assert!(k.iter().all(|c| c[1] == 0));
        // a 60% keyboard (5 x 14) gets the whole width too; a picture smaller than the grid, or empty, still answers
        let k = sample(&p, 5, 14);
        assert_eq!((k.len(), k[0], k[13]), (70, [255, 0, 0], [0, 0, 255]));
        assert_eq!(sample(&gfx::Px { w: 2, h: 2, px: vec![9; 16] }, 6, 21), vec![[9, 9, 9]; 126]);
        assert_eq!(sample(&gfx::Px { w: 0, h: 0, px: vec![] }, 6, 21), vec![[0, 0, 0]; 126]);
    }
    #[test]
    fn colours_for_leds() {
        // a dull red: more colourful, and lifted to full; at half brightness, half of that
        let mut k = [[120, 60, 60]]; light(&mut k, 1.0);
        assert_eq!(k[0][0], 255); assert!(k[0][1] < 100 && k[0][1] == k[0][2]);
        let mut h = [[120, 60, 60]]; light(&mut h, 0.5);
        assert_eq!(h[0][0], 128);
        // a dark key beside a bright one stays lit (the floor), and stays the darker of the two; black is a dim white, not off
        let mut k = [[240, 200, 40], [6, 3, 3], [0, 0, 0]]; light(&mut k, 1.0);
        assert_eq!(k[0][0], 255);
        assert!(k[1][0] >= 70 && k[1][0] < 255 && k[1][0] > k[1][1]);
        assert!(k[2][0] >= 70 && k[2][0] == k[2][1] && k[2][1] == k[2][2]);
        // the slider never goes under a tenth
        let mut k = [[255, 0, 0]]; light(&mut k, 0.0);
        assert_eq!(k[0], [26, 0, 0]);
    }
    #[test]
    fn fades_in_steps() {
        let (a, b) = ([0u8; ROWS * COLS * 3], [200u8; ROWS * COLS * 3]);
        assert_eq!(blend(&a, &b, 0, STEPS), a);
        assert_eq!(blend(&a, &b, STEPS / 2, STEPS)[5], 100);
        assert_eq!(blend(&a, &b, STEPS, STEPS), b);
        assert_eq!(blend(&a, &b, STEPS + 3, STEPS), b);
        assert_eq!(blend(&b, &a, STEPS / 4, STEPS)[0], 150); // and downwards
        let all: Vec<u8> = (0..=STEPS).map(|n| blend(&a, &b, n, STEPS)[0]).collect();
        assert!(all.windows(2).all(|w| w[1] > w[0])); // every step a little further
    }
    #[test]
    fn keys_into_the_grid() {
        // a 5 x 14 keyboard: its last key lands at row 4, column 13 of the SDK's 6 x 21; the rest stays black
        let mut keys = vec![[1u8, 2, 3]; 70]; keys[69] = [7, 8, 9];
        let f = frame(&keys, 14);
        assert_eq!(&f[(4 * COLS + 13) * 3..][..3], &[7, 8, 9]);
        assert_eq!(&f[..3], &[1, 2, 3]);
        assert_eq!(&f[14 * 3..][..3], &[0, 0, 0]);
        assert_eq!(&f[5 * COLS * 3..][..3], &[0, 0, 0]);
        assert_eq!((rgb("#e8173f"), rgb("ec0c0c"), rgb("nope")), (Some([232, 23, 63]), Some([236, 12, 12]), None));
    }
}
