// ---- duskscape.'s background (Settings > Background), for the main screen and the other monitors' backdrops (nbg.rs) ----
// One picture, a folder of them in turn (the slideshow), or a looping video; how it moves (slow drift, or a tilt after the
// mouse), a soft pulse to the music, drifting specks over it, and a tint by the time of day. Everything here is off until chosen.
// Light by design: the video is decoded by the graphics card (Media Foundation, the same as Windows' own player) straight
// to the screen's size or smaller, on one helper thread with one frame kept, shared by every screen. Nothing draws it while
// it is covered; 20s later the decoder and its memory are let go, and it starts again from where it was when uncovered.
use crate::gfx::{self, rect, rgba};
use crate::json::J;
use crate::{net, Msg};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tao::event_loop::EventLoopProxy;
use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Media::MediaFoundation::*;

static START: OnceLock<Instant> = OnceLock::new();
fn ms() -> u64 { START.get_or_init(Instant::now).elapsed().as_millis() as u64 }
fn secs() -> f32 { START.get_or_init(Instant::now).elapsed().as_secs_f32() }

// ---------- the video, on its own thread ----------
struct Frame { seq: u64, w: u32, h: u32, px: Vec<u8> }
type Want = (String, u32, u32, u32); // the file, the size to decode it to (pixels), at most this many frames a second (0: all)
// two videos can play at once, each with its own thread: slot 0 is the main screen's (also the other monitors' while wallOther is "Same"), slot 1 the other monitors' own
struct Slot {
    frame: Mutex<Frame>, want: Mutex<Option<Want>>,
    wanted_at: AtomicU64, // when a screen last drew it (ms): older than 0.7s and the thread pauses
    running: AtomicBool,
    posted: AtomicBool,   // a frame is on its way to the event loop (never more than one queued)
    bad: Mutex<String>,   // a video that would not open or play: not tried again until another file is chosen
    at: Mutex<(String, i64)>, // the file whose frame was shown last and that frame's time in it (100ns): opened again, it goes on from there
    single: AtomicBool,   // a GIF of one frame is shown: no other frame will come
}
impl Slot { const fn new() -> Slot { Slot { frame: Mutex::new(Frame { seq: 0, w: 0, h: 0, px: Vec::new() }), want: Mutex::new(None), wanted_at: AtomicU64::new(0), running: AtomicBool::new(false), posted: AtomicBool::new(false), bad: Mutex::new(String::new()), at: Mutex::new((String::new(), 0)), single: AtomicBool::new(false) } } }
static SLOTS: [Slot; 2] = [Slot::new(), Slot::new()];
static PROXY: Mutex<Option<EventLoopProxy<Msg>>> = Mutex::new(None);
static DUE: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)]; // when the next frame of something moving is due (ms; 0: nothing moves): on the main screen, on the other monitors
static PLAYING: AtomicBool = AtomicBool::new(false);
static SPEED: AtomicU64 = AtomicU64::new(100); // the video's or GIF's speed, percent (wallSpeed)
static POWER: AtomicU64 = AtomicU64::new(0); // when the battery was last read (ms) and what it said: bit 62 has a battery, bit 63 on it now
// the PC has a battery, and runs on it now (Windows' own answer, read at most every 5 seconds)
pub fn battery() -> (bool, bool) {
    #[link(name = "kernel32")] extern "system" { fn GetSystemPowerStatus(p: *mut u8) -> i32; }
    let v = POWER.load(Relaxed);
    let v = if v != 0 && ms().saturating_sub(v & ((1 << 62) - 1)) < 5000 { v } else {
        let mut b = [0u8; 12]; // (AC line: 0 off, 1 on; flags: 128 no battery)
        let ok = unsafe { GetSystemPowerStatus(b.as_mut_ptr()) } != 0;
        let has = ok && b[1] & 128 == 0 && b[1] != 255;
        let v = ms().max(1) | if has { 1 << 62 } else { 0 } | if has && b[0] == 0 { 1 << 63 } else { 0 }; POWER.store(v, Relaxed); v };
    (v & 1 << 62 != 0, v & 1 << 63 != 0)
}
static FLICK: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)]; // that frame is only for the letters that swap (nascii.rs): eight a second need no fine timer, and what is between them may draw alone
static PACE: AtomicU64 = AtomicU64::new(0); // the music rings' screen refreshes per frame (the low 4 bits), and when a screen last drew them (ms, above)
// how many refreshes the event loop waits for before their next frame; 0: they are not moving anywhere (or are covered: nothing drew them lately)
pub fn pace() -> u32 { let p = PACE.load(Relaxed); if ms().saturating_sub(p >> 4) < 200 { (p & 15) as u32 } else { 0 } }
static GAME: AtomicBool = AtomicBool::new(false);
pub fn set_game(on: bool) { GAME.store(on, Relaxed); }
// the frames a second the music rings and sound bars aim for: half as many while a game fills another screen, out of its way
pub fn ring_fps() -> f64 { if GAME.load(Relaxed) { 60.0 } else { 120.0 } }
static BEAT_AT: AtomicU64 = AtomicU64::new(0); // when the beat pulse last listened (the main screen keeps the sound copy open meanwhile)

pub fn init(p: EventLoopProxy<Msg>) { *PROXY.lock().unwrap() = Some(p); }
pub fn frame_shown(slot: usize) { SLOTS[slot].posted.store(false, Relaxed); }
// this screen shows that slot's video: only then does a new frame of it draw the screen again
pub fn shows(s: &J, other: bool, slot: usize) -> bool { video(s, other).is_some_and(|v| v.1 == slot) }
pub fn set_playing(on: bool) { PLAYING.store(on, Relaxed); }
// the beat pulse wants the speakers' sound (nhome.rs closes its copy only when neither it nor the sound bars do)
pub fn hears() -> bool { PLAYING.load(Relaxed) && ms().saturating_sub(BEAT_AT.load(Relaxed)) < 1000 }
pub fn listen() { BEAT_AT.store(ms(), Relaxed); } // (a visualizer on another monitor: the sound copy stays open for it)
// something here is moving: the event loop wakes for it, on the fine timer
// (a due time over 0.1s in the past is ignored: while a screen is covered nothing draws there, so it is never moved on, and the loop would spin)
fn soonest(due: [u64; 2], now: u64) -> Option<u64> { due.into_iter().filter(|d| *d != 0 && now < d + 100).min() }
fn due_ms() -> Option<u64> { soonest([DUE[0].load(Relaxed), DUE[1].load(Relaxed)], ms()) }
pub fn due() -> Option<Instant> { due_ms().map(|d| { let now = ms(); Instant::now() + Duration::from_millis(d.saturating_sub(now)) }) }
pub fn live() -> bool { SLOTS.iter().any(|s| s.running.load(Relaxed) && ms().saturating_sub(s.wanted_at.load(Relaxed)) < 700) || (0..2).any(|i| !FLICK[i].load(Relaxed) && soonest([DUE[i].load(Relaxed), 0], ms()).is_some()) }
static FAILED: AtomicBool = AtomicBool::new(false); // Home shows "Couldn't play that video" once for it
fn fail(slot: usize, path: &str) { *SLOTS[slot].bad.lock().unwrap() = path.to_string(); FAILED.store(true, Relaxed); }
pub fn failed() -> bool { FAILED.swap(false, Relaxed) }

// a screen draws the video: start or steer the thread. `main`: the main screen sets the size; another screen only keeps it going
// (`part`: the Size chosen, 4 = full, 2 = half, 1 = quarter)
static OWN_PART: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn want(slot: usize, path: &str, w: u32, h: u32, fps: u32, part: u32, main: bool) {
    let sl = &SLOTS[slot];
    sl.wanted_at.store(ms(), Relaxed);
    { let mut wt = sl.want.lock().unwrap();
      let own_new = slot == 1 && OWN_PART.swap(part, Relaxed) != part;   // (slot 1, the other monitors' own video: nobody else sets it, so a new Size or frame rate is taken from the first of them to draw; not each one's own size, or two monitors would open it again and again)
      let keep = !main && !own_new && wt.as_ref().is_some_and(|x| x.0 == path && (slot == 0 || x.3 == fps));
      if !keep { let new = Some((path.to_string(), w, h, fps)); if *wt != new { *wt = new; } } }
    { let mut bad = sl.bad.lock().unwrap(); if !bad.is_empty() && *bad != path { bad.clear(); } } // (another file chosen: the one that failed may be tried again later)
    if !sl.running.swap(true, Relaxed) { std::thread::spawn(move || loop {
        play(slot);
        sl.running.store(false, Relaxed);
        if ms().saturating_sub(sl.wanted_at.load(Relaxed)) < 700 && !sl.running.swap(true, Relaxed) { continue; } // (wanted again as it was ending)
        break;
    }); }
}
struct Reader { r: IMFSourceReader, w: u32, h: u32, _dev: Option<IMFDXGIDeviceManager> }
const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
fn play(slot: usize) {
    let sl = &SLOTS[slot];
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let mut mf = false;
    let (mut tape, mut taping, mut gap) = (None::<Loop>, true, 0i64); // the loop being kept, whether this video may be, and the time between its last two frames shown
    let mut cur: Option<(Src, Want)> = None;
    let mut idle: Option<Instant> = None;
    let mut again = false; // the last read failed and the video was opened again
    let mut shown = false; // a frame was shown since the video last began again
    let mut broke = -1i64; // where in the video the last failed read was
    sl.single.store(false, Relaxed); // (a one-frame GIF already shown: nothing to draw again until another file is chosen)
    let mut back: Vec<u8> = Vec::new(); // the frame being filled (swapped with the shown one: two frames in memory, never more)
    let (mut t0, mut ts0, mut next) = (Instant::now(), -1i64, 0i64);
    let mut spoke = 100u64; // (the speed its clock was started at)
    loop {
        let Some(want) = sl.want.lock().unwrap().clone() else { break };
        if ms().saturating_sub(sl.wanted_at.load(Relaxed)) > 700 { // covered, or another background chosen: wait, and after 20s let it all go
            if idle.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(20) { break; }
            std::thread::sleep(Duration::from_millis(200)); continue;
        }
        if idle.take().is_some() { ts0 = -1; } // (its clock starts again from the frame it stopped on)
        if cur.as_ref().map_or(true, |c| c.1 != want) {
            if *sl.bad.lock().unwrap() == want.0 { std::thread::sleep(Duration::from_millis(500)); continue; }
            drop(cur.take()); (tape, taping, gap) = (None, true, 0); let speed = SPEED.load(Relaxed).clamp(25, 400) as u64;
            let kept = LOOPS[slot].lock().unwrap().take().filter(|l| l.want == want && (l.thin == 0 || l.thin == speed) && l.file == stamp(&want.0));
            if kept.is_none() && !mf && !is_gif(&want.0) { mf = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }.is_ok(); } // (without it a video fails to open and is said so once)
            cur = if let (Some(l), Some(wic)) = (kept, unsafe { pictures() }) { *LOOPS[slot].lock().unwrap() = Some(l.clone()); spoke = speed; Some(Src::Loop(l, 0, wic)) } else if is_gif(&want.0) { unsafe { Gif::open(&want.0) }.map(Src::Gif) } else { unsafe { open(&want, true).or_else(|| open(&want, false)) }.map(Src::Mf) }.map(|r| (r, want.clone())); ts0 = -1;
            sl.single.store(false, Relaxed);
            { let mut at = sl.at.lock().unwrap(); if at.0 != want.0 { *at = (want.0.clone(), 0); } // (the same file again: on from the frame shown last, or from the start where Windows can't)
              if let (Some((Src::Mf(rd), _)), true) = (&cur, at.1 > 0) { let _ = unsafe { rd.r.SetCurrentPosition(&GUID::zeroed(), &position(at.1)) }; }
              if let Some((Src::Loop(l, i, _), _)) = cur.as_mut() { *i = l.frames.iter().position(|f| f.1 >= at.1).unwrap_or(0); }
              if at.1 == 0 { if let Some((Src::Mf(rd), _)) = &cur { tape = Some(Loop { want: want.clone(), thin: 0, file: stamp(&want.0), w: rd.w, h: rd.h, frames: vec![] }); } } }
            if cur.is_none() { fail(slot, &want.0); continue; } // (not a video Windows can play: not tried again until another file is chosen)
        }
        let speed = SPEED.load(Relaxed).clamp(25, 400) as u64; // (percent: Settings > Background > Speed)
        if speed != spoke { spoke = speed; ts0 = -1; tape = None; if matches!(&cur, Some((Src::Loop(l, ..), _)) if l.thin != 0) { cur = None; continue; } } // (a new speed: the clock starts again from this frame)
        if let Some((Src::Gif(g), _)) = cur.as_mut() { // a GIF: each frame shown for its own time (Media Foundation can't read GIFs; WIC can)
            if sl.single.load(Relaxed) { std::thread::sleep(Duration::from_millis(250)); continue; } // (a still GIF was redrawn 10 times a second, all day)
            let one = g.n <= 1;
            let (least, t) = (if want.3 == 0 { Duration::ZERO } else { Duration::from_secs(1) / want.3 }, Instant::now());
            let mut all = unsafe { g.next(&mut back) }; let mut n = 1; while let (true, Some(d)) = (n < g.n, all) { if d * 100 / speed as u32 >= least { break; } all = unsafe { g.next(&mut back) }.map(|x| d + x); n += 1; } // (speeded up past the frames a second chosen: some are passed over)
            let Some((delay, w, h)) = all.map(|d| (d, g.w, g.h)) else { cur = None; fail(slot, &want.0); continue };
            sl.single.store(one, Relaxed);
            show(slot, &mut back, w, h);
            rest(sl, &want, t + delay * 100 / speed as u32);
            continue;
        }
        if let Some((Src::Loop(l, i, wic), _)) = cur.as_mut() {
            let (l, t) = (l.clone(), Instant::now()); let f = &l.frames[*i];
            if unsafe { unpack(wic, &f.0, l.w, l.h, &mut back) }.is_none() { cur = None; *LOOPS[slot].lock().unwrap() = None; std::thread::sleep(Duration::from_millis(200)); continue; } // (read from the file again)
            show(slot, &mut back, l.w, l.h); sl.at.lock().unwrap().1 = f.1;
            let least = if want.3 == 0 { 0 } else { 10_000_000 / want.3 as u64 }; let mut long = 0; // (speeded up past the frames a second chosen: some are passed over)
            for _ in 0..l.frames.len() { long += l.frames[*i].2.max(0) as u64 * 100 / speed; *i = (*i + 1) % l.frames.len(); if long >= least { break; } }
            rest(sl, &want, t + Duration::from_nanos(long * 100)); continue;
        }
        let Some((Src::Mf(rd), _)) = cur.as_mut() else { continue };
        let (mut flags, mut ts, mut sample) = (0u32, 0i64, None::<IMFSample>);
        if unsafe { rd.r.ReadSample(VIDEO, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut sample)) }.is_err() { // (one failed read, as after sleep or a graphics reset: opened again where it was; failing there again, from its start; then given up)
            cur = None; tape = None; let mut at = sl.at.lock().unwrap(); let (last, stuck) = (at.1, (at.1 - broke).abs() < 10_000_000); broke = last;
            if std::mem::replace(&mut again, true) && last == 0 { fail(slot, &want.0); } else if stuck { at.1 = 0; }
            continue;
        }
        again = false;
        if flags & (MF_SOURCE_READERF_NATIVEMEDIATYPECHANGED.0 | MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0) as u32 != 0 { if let Some((w, h)) = unsafe { frame_size(&rd.r) } { (rd.w, rd.h) = (w, h); } } // (joined clips: the picture's size changed partway)
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { // looped: the last frame has its time first (a one-frame video would be read flat out); one that can't go back to its start, or gave no frame, is given up
            rest(sl, &want, Instant::now() + if gap > 0 { Duration::from_nanos(gap.min(20_000_000) as u64 * 100 * 100 / speed) } else { Duration::from_millis(33) }); // (the last frame shows as long as the one before it did: it was gone at once, a hitch at every turn)
            if let (Some(mut l), Some(wic)) = (tape.take().filter(|l| shown && l.frames.len() > 1), unsafe { pictures() }) { // (all of it kept: the player is closed)
                l.frames.last_mut().unwrap().2 = gap; let l = std::sync::Arc::new(l); *LOOPS[slot].lock().unwrap() = Some(l.clone());
                cur = Some((Src::Loop(l, 0, wic), want.clone())); if std::mem::take(&mut mf) { unsafe { let _ = MFShutdown(); } } continue;
            }
            if taping { tape = Some(Loop { want: want.clone(), thin: 0, file: stamp(&want.0), w: rd.w, h: rd.h, frames: vec![] }); }
            let resumed = std::mem::take(&mut sl.at.lock().unwrap().1) > 0; // (opened again at its very end: no frame came, yet it plays)
            if unsafe { rd.r.SetCurrentPosition(&GUID::zeroed(), &position(0)) }.is_err() || !std::mem::take(&mut shown) && !resumed { cur = None; fail(slot, &want.0); }
            ts0 = -1; continue;
        }
        let Some(sample) = sample else { continue };
        let step = if want.3 == 0 { 0 } else { 10_000_000 * speed as i64 / 100 / want.3 as i64 }; // (100ns of the video's own time between frames shown: faster, more of it each second)
        if ts0 < 0 { (t0, ts0, next) = (Instant::now(), ts, ts); }
        if ts < next { if let Some(l) = tape.as_mut() { l.thin = speed; } continue; } // more frames than asked for: this one is skipped
        next = if next + step > ts { next + step } else { ts + step };
        // shown at its own time in the video (at the speed chosen): wait for it; far behind (the PC was busy), the clock moves on rather than racing
        let real = |ts: i64| Duration::from_nanos(((ts - ts0).max(0) as u64) * 100 * 100 / speed);
        let at = t0 + real(ts);
        let now = Instant::now();
        if at > now { if !rest(sl, &want, at) { tape = None; continue; } } else if now - at > Duration::from_millis(400) { t0 = now - real(ts); }
        let (w, h) = (rd.w, rd.h);
        if !unsafe { copy_out(&sample, w, h, &mut back) } { tape = None; continue; }
        { let last = std::mem::replace(&mut sl.at.lock().unwrap().1, ts); if shown && ts > last { gap = ts - last; } }
        if let Some(l) = tape.as_mut() {
            if let Some(f) = l.frames.last_mut() { f.2 = ts - f.1; }
            let calm = l.frames.is_empty() || gap > 0 && w as i64 * h as i64 * 10_000_000 / gap <= LOOP_RATE;
            let jpg = if calm && (w, h) == (l.w, l.h) { unsafe { pictures().and_then(|p| pack(&p, &back, w, h)) } } else { None };
            match jpg { Some(j) if l.frames.iter().map(|f| f.0.len()).sum::<usize>() + j.len() <= LOOP_BYTES => l.frames.push((j, ts, 0)), _ => { tape = None; taping = false; } } // (too long or too quick: played as any video)
        }
        show(slot, &mut back, w, h); shown = true;
    }
    drop(cur);
    { let mut f = sl.frame.lock().unwrap(); f.px = Vec::new(); f.w = 0; f.h = 0; f.seq += 1; } // (its memory back)
    if mf { unsafe { let _ = MFShutdown(); } }
}
// Wait until a frame is due, in short steps: one that stays for minutes must not keep another background from starting. False: another is wanted now
fn rest(sl: &Slot, want: &Want, end: Instant) -> bool {
    let same = || sl.want.lock().unwrap().as_ref() == Some(want);
    while Instant::now() < end && same() && ms().saturating_sub(sl.wanted_at.load(Relaxed)) <= 700 { std::thread::sleep((end - Instant::now()).min(Duration::from_millis(200))); }
    same()
}
// a new frame to the screens (the filled one swapped in: two frames in memory, never more)
fn show(slot: usize, back: &mut Vec<u8>, w: u32, h: u32) {
    let sl = &SLOTS[slot];
    { let mut f = sl.frame.lock().unwrap(); std::mem::swap(&mut f.px, back); f.w = w; f.h = h; f.seq += 1; }
    if !sl.posted.swap(true, Relaxed) { if let Some(p) = PROXY.lock().unwrap().as_ref() { let _ = p.send_event(Msg::WallFrame(slot)); } }
}
enum Src { Mf(Reader), Gif(Gif), Loop(std::sync::Arc<Loop>, usize, windows::Win32::Graphics::Imaging::IWICImagingFactory) }
// A short, calm video (a GIF saved as one, say) read once: its frames kept as JPEGs, a few MB, and Windows' video player closed, which alone takes about 70 MB of RAM.
// Kept while covered too, so coming back needs no player either; let go when another background is chosen (Wall::tick).
struct Loop { want: Want, thin: u64, file: (u64, u64), w: u32, h: u32, frames: Vec<(Vec<u8>, i64, i64)> } // (a frame: its JPEG, its time in the video and how long it shows, 100ns)
static LOOPS: [Mutex<Option<std::sync::Arc<Loop>>>; 2] = [Mutex::new(None), Mutex::new(None)];
const LOOP_BYTES: usize = 12 << 20;
const LOOP_RATE: i64 = 35_000_000; // pixels a second at most (16 frames of 1920x1080): unpacking more would cost more processor than the player does
fn stamp(path: &str) -> (u64, u64) { std::fs::metadata(path).map_or((0, 0), |m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64))) } // (the same name saved again is another video)
unsafe fn pictures() -> Option<windows::Win32::Graphics::Imaging::IWICImagingFactory> { windows::Win32::System::Com::CoCreateInstance(&windows::Win32::Graphics::Imaging::CLSID_WICImagingFactory, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER).ok() }
unsafe fn pack(wic: &windows::Win32::Graphics::Imaging::IWICImagingFactory, px: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    use windows::Win32::{Graphics::Imaging::*, System::{Com::{StructuredStorage::PROPBAG2, STREAM_SEEK_CUR, STREAM_SEEK_SET}, Variant::VARIANT}};
    let src = wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGR, w * 4, px).ok()?;
    let conv = wic.CreateFormatConverter().ok()?; conv.Initialize(&src, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
    let out = windows::Win32::UI::Shell::SHCreateMemStream(None)?;
    let enc = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()).ok()?; enc.Initialize(&out, WICBitmapEncoderNoCache).ok()?;
    let (mut f, mut bag) = (None, None); enc.CreateNewFrame(&mut f, &mut bag).ok()?; let (f, bag) = (f?, bag?);
    let mut name = crate::wide("ImageQuality"); let _ = bag.Write(1, &PROPBAG2 { pstrName: windows::core::PWSTR(name.as_mut_ptr()), ..Default::default() }, &VARIANT::from(0.96f32));
    f.Initialize(&bag).ok()?; f.WriteSource(&conv, std::ptr::null()).ok()?; f.Commit().ok()?; enc.Commit().ok()?;
    let mut n = 0u64; out.Seek(0, STREAM_SEEK_CUR, Some(&mut n)).ok()?; if n == 0 { return None; } out.Seek(0, STREAM_SEEK_SET, None).ok()?;
    let (mut b, mut got) = (vec![0u8; n as usize], 0u32); (out.Read(b.as_mut_ptr() as _, n as u32, Some(&mut got)).is_ok() && got as u64 == n).then_some(b)
}
unsafe fn unpack(wic: &windows::Win32::Graphics::Imaging::IWICImagingFactory, jpg: &[u8], w: u32, h: u32, out: &mut Vec<u8>) -> Option<()> {
    use windows::Win32::Graphics::Imaging::*;
    let s = wic.CreateStream().ok()?; s.InitializeFromMemory(jpg).ok()?;
    let f = wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
    let conv = wic.CreateFormatConverter().ok()?; conv.Initialize(&f, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
    out.resize((w * h * 4) as usize, 0); conv.CopyPixels(std::ptr::null(), w * 4, out).ok()
}
fn is_gif(p: &str) -> bool { p.to_lowercase().ends_with(".gif") }
// An animated GIF, read a frame at a time with WIC and laid onto one picture as GIFs say (each frame is a patch at an offset;
// after it shows, its patch stays, is cleared, or the picture goes back to before it). Kept at the GIF's own size: drawn center/cover.
struct Gif { wic: windows::Win32::Graphics::Imaging::IWICImagingFactory, dec: windows::Win32::Graphics::Imaging::IWICBitmapDecoder, n: u32, i: u32, w: u32, h: u32, canvas: Vec<u8>, keep: Vec<u8>, patch: Vec<u8>, undo: Option<(u32, u32, u32, u32, u32)> }
impl Gif {
    unsafe fn open(path: &str) -> Option<Gif> {
        use windows::Win32::Graphics::Imaging::*;
        let wic: IWICImagingFactory = windows::Win32::System::Com::CoCreateInstance(&CLSID_WICImagingFactory, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER).ok()?;
        let p = crate::wide(path);
        let dec = wic.CreateDecoderFromFilename(PCWSTR(p.as_ptr()), None, windows::Win32::Foundation::GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        Self::with(wic, dec)
    }
    unsafe fn with(wic: windows::Win32::Graphics::Imaging::IWICImagingFactory, dec: windows::Win32::Graphics::Imaging::IWICBitmapDecoder) -> Option<Gif> {
        use windows::Win32::Graphics::Imaging::*;
        if dec.GetContainerFormat().ok()? != GUID_ContainerFormatGif { return None; }
        let n = dec.GetFrameCount().ok()?;
        let q = dec.GetMetadataQueryReader().ok()?;
        let (mut w, mut h) = (meta(&q, "/logscrdesc/Width"), meta(&q, "/logscrdesc/Height"));
        if w == 0 || h == 0 { dec.GetFrame(0).ok()?.GetSize(&mut w, &mut h).ok()?; }
        if n == 0 || w == 0 || h == 0 || w > 4096 || h > 4096 { return None; } // (a bigger one would take far too much memory)
        Some(Gif { wic, dec, n, i: 0, w, h, canvas: vec![0; (w * h * 4) as usize], keep: Vec::new(), patch: Vec::new(), undo: None })
    }
    // the next frame, whole, into `out` (w x h x 4, BGRX); how long it shows
    unsafe fn next(&mut self, out: &mut Vec<u8>) -> Option<Duration> {
        use windows::Win32::Graphics::Imaging::*;
        let row = self.w as usize * 4;
        match self.undo.take() { // what the last frame asked for once shown: 2 its patch cleared, 3 the picture as before it
            Some((x, y, fw, fh, 2)) => for yy in y..(y + fh).min(self.h) { let a = yy as usize * row + x.min(self.w) as usize * 4; let b = yy as usize * row + (x + fw).min(self.w) as usize * 4; self.canvas[a..b].fill(0); },
            Some((_, _, _, _, 3)) if self.keep.len() == self.canvas.len() => self.canvas.copy_from_slice(&self.keep),
            _ => {}
        }
        if self.i == 0 { self.canvas.fill(0); } // (each loop starts clean)
        let f = self.dec.GetFrame(self.i).ok()?;
        let q = f.GetMetadataQueryReader().ok()?;
        let (x, y, disp, delay) = (meta(&q, "/imgdesc/Left"), meta(&q, "/imgdesc/Top"), meta(&q, "/grctlext/Disposal"), meta(&q, "/grctlext/Delay"));
        let (mut fw, mut fh) = (0u32, 0u32); f.GetSize(&mut fw, &mut fh).ok()?;
        if fw > 4096 || fh > 4096 { return None; } // (each frame gives its own size: a crafted one could ask for gigabytes)
        if disp == 3 { self.keep.clear(); self.keep.extend_from_slice(&self.canvas); }
        let conv = self.wic.CreateFormatConverter().ok()?;
        conv.Initialize(&f, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        self.patch.resize((fw * fh * 4) as usize, 0);
        conv.CopyPixels(std::ptr::null(), fw * 4, &mut self.patch).ok()?;
        for yy in 0..fh.min(self.h.saturating_sub(y)) { for xx in 0..fw.min(self.w.saturating_sub(x)) { // (see-through pixels leave what is under them)
            let s = (yy * fw + xx) as usize * 4;
            if self.patch[s + 3] >= 128 { let d = (y + yy) as usize * row + (x + xx) as usize * 4; self.canvas[d..d + 4].copy_from_slice(&self.patch[s..s + 4]); }
        } }
        out.clear(); out.extend_from_slice(&self.canvas);
        self.undo = Some((x, y, fw, fh, disp));
        self.i = (self.i + 1) % self.n;
        Some(Duration::from_millis(if delay < 2 { 100 } else { delay as u64 * 10 })) // (in 1/100 s; 0 or 1 means 0.1s, as browsers show it)
    }
}
// A GIF in memory (Edit look's pictures, ndecor.rs): all its frames, whole, premultiplied, and how long each shows (ms); more than `cap` bytes of pixels: only every 2nd (3rd...) frame is kept, each shown for the skipped ones' time too, so it plays to its end at its own speed
pub fn gif_frames(bytes: &[u8], cap: usize) -> Option<Vec<(gfx::Px, u32)>> { unsafe {
    use windows::Win32::Graphics::Imaging::*;
    let wic: IWICImagingFactory = windows::Win32::System::Com::CoCreateInstance(&CLSID_WICImagingFactory, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER).ok()?;
    let stream = wic.CreateStream().ok()?; stream.InitializeFromMemory(bytes).ok()?;
    let dec = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
    let mut g = Gif::with(wic, dec)?;
    let (mut out, mut frames, mut used, n) = (Vec::new(), Vec::<(gfx::Px, u32)>::new(), 0usize, g.n.min(1000) as usize);
    let every = (g.canvas.len() * n).div_ceil(cap).max(1);
    let t0 = Instant::now();
    for i in 0..n {
        if !frames.is_empty() && t0.elapsed() > Duration::from_millis(500) { break; } // (the windows wait for this: a huge one plays only its first part)
        let d = g.next(&mut out)?;
        if let Some(last) = frames.last_mut().filter(|_| i % every != 0 || used + out.len() > cap) { last.1 += d.as_millis() as u32; continue; }
        used += out.len();
        for p in out.chunks_exact_mut(4) { let a = p[3] as u32; if a < 255 { for c in &mut p[..3] { *c = (*c as u32 * a / 255) as u8; } } } // (Direct2D wants colours already multiplied by how solid they are)
        frames.push((gfx::Px { w: g.w, h: g.h, px: out.clone() }, d.as_millis() as u32));
    }
    Some(frames)
} }
// a number from a GIF's or photo's own data (0 if it isn't there)
pub unsafe fn meta(q: &windows::Win32::Graphics::Imaging::IWICMetadataQueryReader, name: &str) -> u32 {
    use windows::Win32::System::Variant::{VT_UI1, VT_UI2};
    let n = crate::wide(name);
    let mut v = PROPVARIANT::default();
    if q.GetMetadataByName(PCWSTR(n.as_ptr()), &mut v).is_err() { return 0; }
    let a = &v.Anonymous.Anonymous;
    let r = match a.vt { VT_UI1 => a.Anonymous.bVal as u32, VT_UI2 => a.Anonymous.uiVal as u32, _ => 0 };
    let _ = windows::Win32::System::Com::StructuredStorage::PropVariantClear(&mut v);
    r
}
// a time in the video, as Media Foundation wants a position (100ns units, as a VT_I8)
fn position(at: i64) -> PROPVARIANT { let mut v = PROPVARIANT::default(); unsafe { (*v.Anonymous.Anonymous).vt = windows::Win32::System::Variant::VT_I8; (*v.Anonymous.Anonymous).Anonymous.hVal = at; } v }
// the size of the frames the reader hands over now
unsafe fn frame_size(r: &IMFSourceReader) -> Option<(u32, u32)> { let got = r.GetCurrentMediaType(VIDEO).ok()?.GetUINT64(&MF_MT_FRAME_SIZE).ok()?; Some(((got >> 32) as u32, got as u32)) }
// open the file: on the graphics card (hw) or, where it can't, on the CPU; decoded straight to RGB at the size asked for, or
// smaller to keep the video's shape (never bigger than the video itself)
unsafe fn open(want: &Want, hw: bool) -> Option<Reader> {
    let dev = if hw { gpu() } else { None };
    if hw && dev.is_none() { return None; }
    let mut at = None; MFCreateAttributes(&mut at, 4).ok()?; let at: IMFAttributes = at?;
    at.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).ok()?;
    at.SetUINT32(&MF_LOW_LATENCY, 1).ok()?; // (no stock of frames decoded ahead: 30 MB of RAM less at 1920x1080)
    if let Some(d) = &dev { at.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, d).ok()?; at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).ok()?; }
    let path = crate::wide(&want.0);
    let r = MFCreateSourceReaderFromURL(PCWSTR(path.as_ptr()), &at).ok()?;
    r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).ok()?; // (no sound: only the picture is read)
    r.SetStreamSelection(VIDEO, true).ok()?;
    let sz = r.GetNativeMediaType(VIDEO, 0).ok()?.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
    let (vw, vh) = (((sz >> 32) as u32).max(2), (sz as u32).max(2));
    let sc = (want.1 as f32 / vw as f32).max(want.2 as f32 / vh as f32).min(1.0); // covers the screen once cropped (drawn: center/cover)
    let (ow, oh) = (((vw as f32 * sc) as u32 & !1).max(2), ((vh as f32 * sc) as u32 & !1).max(2));
    let mt = MFCreateMediaType().ok()?;
    mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
    mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).ok()?;
    mt.SetUINT64(&MF_MT_FRAME_SIZE, ((ow as u64) << 32) | oh as u64).ok()?;
    r.SetCurrentMediaType(VIDEO, None, &mt).ok()?;
    let (w, h) = frame_size(&r)?;
    Some(Reader { r, w, h, _dev: dev })
}
// the graphics card, for decoding: a Direct3D 11 device handed to Media Foundation
unsafe fn gpu() -> Option<IMFDXGIDeviceManager> {
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    let mut dev = None;
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, windows::Win32::Foundation::HMODULE::default(), D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, None).ok()?;
    let dev: ID3D11Device = dev?;
    if let Ok(m) = dev.cast::<ID3D11Multithread>() { let _ = m.SetMultithreadProtected(true); }
    let (mut token, mut mgr) = (0u32, None);
    MFCreateDXGIDeviceManager(&mut token, &mut mgr).ok()?;
    let mgr: IMFDXGIDeviceManager = mgr?;
    mgr.ResetDevice(&dev, token).ok()?;
    Some(mgr)
}
// the decoded frame's pixels, top row first, w x h x 4 (BGRX); false: none, or fewer than that (reading on would run past the frame's memory)
unsafe fn copy_out(s: &IMFSample, w: u32, h: u32, out: &mut Vec<u8>) -> bool {
    let Ok(b) = s.ConvertToContiguousBuffer() else { return false };
    let row = w as usize * 4;
    out.resize(row * h as usize, 0);
    if let Ok(b2) = b.cast::<IMF2DBuffer>() {
        if b2.GetContiguousLength().map_or(true, |n| (n as usize) < out.len()) { return false; }
        let (mut p, mut pitch) = (std::ptr::null_mut(), 0i32);
        if b2.Lock2D(&mut p, &mut pitch).is_err() || p.is_null() { return false; }
        let fits = pitch.unsigned_abs() as usize >= row;
        if fits { for y in 0..h as isize { std::ptr::copy_nonoverlapping(p.offset(y * pitch as isize), out.as_mut_ptr().add(y as usize * row), row); } } // (a negative pitch: stored bottom-up, read top-down)
        let _ = b2.Unlock2D();
        fits
    } else {
        let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
        if b.Lock(&mut p, None, Some(&mut len)).is_err() || p.is_null() { return false; }
        let fits = len as usize >= out.len();
        if fits { std::ptr::copy_nonoverlapping(p, out.as_mut_ptr(), out.len()); }
        let _ = b.Unlock();
        fits
    }
}

// ---------- the background carried on behind the taskbar ----------
// The taskbar is a window of its own with a drawing surface of its own, which can't show pictures of another's. So the screen above it draws its
// background as tall as the whole monitor, keeps the lowest rows of what it drew, and the taskbar draws those: nothing is decoded or worked out twice.
// the lowest rows of a picture of w x `of` pixels: from row y0 down
// (or, with the taskbar on another side, the rows or columns there: `band`)
pub struct Cut { w: u32, of: u32, at: Band, px: Vec<u8>, solid: bool, rings: Option<crate::nrings::Consts> } // (solid: a frame with nothing see-through; its fourth byte means nothing. rings: no pixels but how to draw them again, on the graphics card)
pub type Band = (u32, u32, u32, u32); // left, top, width, height
// the part of a w x h picture next to the taskbar: from `from` of the way there to its edge
fn band(w: u32, h: u32, from: f32) -> Band {
    let (x, y) = (((w as f32 * from) as u32).min(w.saturating_sub(1)), ((h as f32 * from) as u32).min(h.saturating_sub(1)));
    match crate::edge() { 1 => (0, 0, w, h - y), 2 => (0, 0, w - x, h), 3 => (x, 0, w - x, h), _ => (0, y, w, h - y) }
}
impl Cut { pub fn of(px: &[u8], pitch: usize, w: u32, h: u32, from: f32) -> Cut {
    let at = band(w, h, from); let (x, row) = (at.0 as usize * 4, at.2 as usize * 4);
    let mut out = Vec::with_capacity(row * at.3 as usize);
    for y in at.1 as usize..(at.1 + at.3) as usize { out.extend_from_slice(&px[y * pitch + x..y * pitch + x + row]); }
    Cut { w, of: h, at, px: out, solid: true, rings: None }
}
// (from an even row: the graphics card compares neighbouring pixels in twos, and the taskbar must pair the same ones)
pub fn rings(c: crate::nrings::Consts, w: u32, h: u32, from: f32) -> Cut { let (x, y, bw, bh) = band(w, h, from); Cut { w, of: h, at: (x & !1, y & !1, bw + (x & 1), bh + (y & 1)), px: vec![], solid: true, rings: Some(c) } } }
// what one screen shows now: its height, the pictures (each: its rows, where the whole of it lies, its scale and shift), black under them, the beat
struct Shown { n: u64, h: f32, black: bool, sky: bool, beat: f32, parts: Vec<(Rc<Cut>, D2D_RECT_F, (f32, f32, f32))> }
thread_local! { static SHOWN: RefCell<HashMap<usize, Shown>> = RefCell::new(HashMap::new()); } // (by monitor; every window draws on the one thread)
// Particles > Stars with no picture, video or rings behind them: a dark sky, no album glow
pub fn sky(s: &J, other: bool) -> bool { s.get("wallDust").str() == "stars" && !(other && s.get("wallOther").str() == "none") && !crate::nrings::ground(s, other) && video(s, other).is_none() && Wall::wanted(s, other).is_none() }
// The soft glow in the song's colour, at the right, over the background. Not over one you chose: it tinted your picture, another colour with every song
pub fn tinted(s: &J, other: bool) -> bool { !crate::nrings::ground(s, other) && !sky(s, other) && video(s, other).is_none() && Wall::wanted(s, other).is_none() && (other && !s.get("wallOther").str().is_empty() || s.get("wallLayers").arr().is_empty()) }
// The Music page with the album cover all over it, instead of the background
pub fn cover_page(s: &J, other: bool, page: &str) -> bool { page == "media" && s.get("beta").has_str("nowplaying") && !crate::nrings::ground(s, other) && !sky(s, other) && !gfx::solid(s) }
// how strong the background's colours are drawn, 1 = as they are (the background's right-click menu). Drawn in letters it has a strength of its own (nascii.rs); `covered`: the album cover is drawn over it
pub fn vivid(s: &J, page: &str, covered: bool) -> f32 { let (n, letters) = (s.get("wallVivid").num() as f32, crate::nascii::on(s) && (page != "media" || crate::nascii::on_music(s))); if n > 0.0 && !letters && !covered { n / 100.0 } else { 1.0 } }
// ...and which setting its slider moves
pub fn vivid_key(s: &J) -> &'static str { if crate::nascii::on(s) { "wallAsciiVivid" } else { "wallVivid" } }
fn drifts(s: &J) -> bool { !matches!(s.get("wallDust").str(), "" | "stars") } // (the stars stand still: drawn once, they cost nothing)
// The taskbar shows this screen's background through itself: with Normal over the music rings, a picture, layers or stars (a video or slideshow: a
// plain bar), and with Clear, Blurred, Frosted or Glass over anything but the album's glow, which the taskbar draws by itself
pub fn bar_sees(s: &J, other: bool) -> bool {
    let (o, rings) = (if other { s.get("wallOther").str() } else { "" }, crate::nrings::ground(s, other)); // (the circle of bars ends just above the taskbar: not carried on)
    if o == "none" || !s.get("extras").has_str("taskbar") { return false; }
    let own = o == "own";
    let plays = video(s, other).is_some() || on(s, if own { "slideDir2" } else { "slideDir" });
    let still = rings || !plays && (sky(s, other) || Wall::wanted(s, other).is_some() || !own && !s.get("wallLayers").arr().is_empty());
    let glass = |k: &str| matches!(s.get(k).str(), "clear" | "blur" | "frost" | "glass"); // (barSearch: its look while the search is open)
    still && s.get("barLook").str().is_empty() || (glass("barLook") || glass("barSearch")) && (still || plays)
}
static FRAMES: AtomicU64 = AtomicU64::new(0);
// a number that changes with each new picture of its background a screen draws (0: none kept)
pub fn shown(monitor: usize) -> u64 { SHOWN.with(|m| m.borrow().get(&monitor).map_or(0, |s| s.n)) }
pub fn forget_shown() { SHOWN.with(|m| m.borrow_mut().clear()); } // (the monitors changed: one that is gone keeps nothing, the others fill it again as they draw)
#[derive(Default)]
pub struct Under { bits: Vec<(Rc<Cut>, ID2D1Bitmap)>, rings: Option<crate::nrings::Gpu>, stars: Option<ID2D1Bitmap>, pub seen: u64 } // the taskbar's own copies, and the frame they are of
impl Under {
    // the background of a screen `w` wide, as seen by a window that starts at `at` on it; false: that screen has shown nothing yet
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, at: (f32, f32), s: &J, other: bool, monitor: usize) -> bool { SHOWN.with(|m| {
        let m = m.borrow(); let Some(sh) = m.get(&monitor).filter(|s| !s.parts.is_empty() || s.sky) else { return false };
        let z = crate::bar_zoom(); // (a Small bar's own units are smaller than the screen's, which `w`, `at` and what was kept are in)
        let shift = |sc: f32, dx: f32, dy: f32| unsafe { rt.SetTransform(&gfx::Matrix3x2 { M11: sc / z, M12: 0.0, M21: 0.0, M22: sc / z, M31: (w / 2.0 * (1.0 - sc) + dx - at.0) / z, M32: (sh.h / 2.0 * (1.0 - sc) + dy - at.1) / z }) };
        let all = rect(0.0, 0.0, w, sh.h);
        shift(1.0, 0.0, 0.0);
        if sh.black { gfx::fill(rt, all, 0.0, rgba(0, 0, 0, 1.0)); }
        self.bits.truncate(sh.parts.len()); if !sh.parts.iter().any(|p| p.0.rings.is_some()) { self.rings = None; }
        for (i, (c, to, (sc, dx, dy))) in sh.parts.iter().enumerate() {
            if !self.bits.get(i).is_some_and(|b| Rc::ptr_eq(&b.0, c)) {
                let fits = self.bits.get(i).is_some_and(|b| (b.0.at.2, b.0.at.3) == (c.at.2, c.at.3) && b.0.solid == c.solid);
                if let Some(r) = &c.rings {
                    let Some(b) = crate::nrings::rows(&mut self.rings, rt, r, c.at) else { self.bits.truncate(i); break };
                    if i < self.bits.len() { self.bits[i] = (c.clone(), b); } else { self.bits.push((c.clone(), b)); }
                }
                else if fits && unsafe { self.bits[i].1.CopyFromMemory(None, c.px.as_ptr() as _, c.at.2 * 4) }.is_ok() { self.bits[i].0 = c.clone(); }
                else {
                    let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: if c.solid { D2D1_ALPHA_MODE_IGNORE } else { D2D1_ALPHA_MODE_PREMULTIPLIED } }, dpiX: 96.0, dpiY: 96.0 };
                    let Ok(b) = (unsafe { rt.CreateBitmap(D2D_SIZE_U { width: c.at.2, height: c.at.3 }, Some(c.px.as_ptr() as _), c.at.2 * 4, &props) }) else { self.bits.truncate(i); break };
                    if i < self.bits.len() { self.bits[i] = (c.clone(), b); } else { self.bits.push((c.clone(), b)); }
                }
            }
            shift(*sc, *dx, *dy);
            let (zx, zy) = ((to.right - to.left) / c.w as f32, (to.bottom - to.top) / c.of as f32);
            let r = rect(to.left + c.at.0 as f32 * zx, to.top + c.at.1 as f32 * zy, c.at.2 as f32 * zx, c.at.3 as f32 * zy);
            if i == 0 && c.rings.is_none() && s.get("wallFit").str() == "pixel" && (video(s, other).is_some() || Wall::wanted(s, other).is_some()) { unsafe { rt.DrawBitmap(&self.bits[i].1, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None); } } else { gfx::draw(rt, &self.bits[i].1, r, 1.0); } // (pixel art: as hard-edged as above it)
        }
        shift(1.0, 0.0, 0.0);
        gfx::fill(rt, all, 0.0, rgba(0, 0, 0, s.get("wallDim").num() as f32 / 100.0));
        if tinted(s, other) && !gfx::solid(s) { gfx::radial(rt, all, 0.82 * w, 0.52 * sh.h, 0.6 * w, 0.75 * sh.h, D2D1_COLOR_F { a: 0.42, ..gfx::accent(s) }, 0.7); } // (as Home and the backdrops)
        over(rt, w, sh.h, s, sh.beat); stars(rt, &mut self.stars, w, sh.h, s);
        unsafe { rt.SetTransform(&gfx::Matrix3x2::identity()); }
        self.seen = sh.n; true
    }) }
}

// ---------- one screen's background ----------
// One copy on the graphics card for every monitor that shows the same picture or video (a second one cost 8 MB at 1920x1080): its name, the bitmap,
// and the video frame last put in it. Each window draws it through a bitmap of its own (CreateSharedBitmap); gone when the last window lets go.
struct One { key: String, bmp: ID2D1Bitmap, seq: std::cell::Cell<u64> }
thread_local! { static ONES: RefCell<Vec<Weak<One>>> = const { RefCell::new(vec![]) }; }
fn one(rt: &ID2D1RenderTarget, key: String, make: impl FnOnce() -> Option<ID2D1Bitmap>) -> Option<(ID2D1Bitmap, Rc<One>)> {
    let had = ONES.with(|o| { let mut o = o.borrow_mut(); o.retain(|w| w.strong_count() > 0); o.iter().filter_map(Weak::upgrade).find(|x| x.key == key) });
    if let Some(x) = had { let mut b = None; if unsafe { rt.CreateSharedBitmap(&ID2D1Bitmap::IID, x.bmp.as_raw() as *mut _, None, &mut b) }.is_ok() { if let Some(b) = b { return Some((b, x)); } } } // (refused, as on another graphics card: a copy of its own)
    let bmp = make()?; let x = Rc::new(One { key, bmp: bmp.clone(), seq: Default::default() });
    ONES.with(|o| o.borrow_mut().push(Rc::downgrade(&x))); Some((bmp, x))
}
#[derive(Default)]
pub struct Wall {
    key: String, bytes: Vec<u8>, pic: Option<(ID2D1Bitmap, Rc<One>)>, // the picture (or slide) now: its name, its file, made at the screen's size
    vid: Option<(ID2D1Bitmap, u64, u32, u32, Rc<One>)>, // the video's frame as last copied: the bitmap, the frame's number, its size, the copy the monitors share
    tilt: (f32, f32), beat: f32, drawn: Option<Instant>, hour: u16,
    fit: String, // the wallFit the picture was made for (Fill: cropped to the screen; the others: whole)
    pub rings: crate::nrings::Rings, // the music rings (wallRings), instead of the picture or video; or the circle of bars on top of it
    rain: crate::nrain::Rain, // the rain on the glass (wallDust "rain")
    pub plain: bool, // no letters here now (the Music page, wallAsciiMusic)
    ascii: crate::nascii::Ascii, // the background in letters (wallAscii)
    pub ink: crate::nink::Ink, // the moving ink (wallInk), instead of the picture or video too
    circle: Option<ID2D1Bitmap>, stars: Option<ID2D1Bitmap>, // this frame's circle of bars, drawn last (`front`); the little stars (Particles > Stars)
    bar: Option<u8>, pic_low: Option<Rc<Cut>>, vid_low: Option<Rc<Cut>>, // the taskbar carries this background on: the lowest rows of the picture and of the video's frame
    layers: Vec<(String, Vec<u8>, Option<ID2D1Bitmap>, Option<Rc<Cut>>)>, layers_key: String, // parallax layers (wallLayers, files in data\decor): each its name, bytes, and as drawn (made at the screen's size)
}
fn on(s: &J, k: &str) -> bool { !s.get(k).str().is_empty() }
// Settings > Background > On battery: Pause, and the PC runs on its battery now
fn still(s: &J) -> bool { s.get("wallBattery").str() == "pause" && battery().1 }
// the video this screen plays and its slot (other: a monitor that is not duskscape.'s own: the same video, its own, or none)
// (the slideshow's folder can hold videos too: the one whose turn it is, SLIDE_VID)
pub const SLIDE_VIDEO: &str = "duskscape-video\n"; // the hub's answer when a slide is a video: this, then its path
static SLIDE_VID: Mutex<[String; 2]> = Mutex::new([String::new(), String::new()]);
fn video(s: &J, other: bool) -> Option<(String, usize)> {
    let own = other && s.get("wallOther").str() == "own";
    if other && s.get("wallOther").str() == "none" { return None; }
    let p = s.get(if own { "wallVideo2" } else { "wallVideo" }).str().to_string();
    let p = if p.is_empty() && on(s, if own { "slideDir2" } else { "slideDir" }) { SLIDE_VID.lock().unwrap()[own as usize].clone() } else { p };
    (!p.is_empty() && *SLOTS[own as usize].bad.lock().unwrap() != p).then_some((p, own as usize)) // (one that would not play: as if none were chosen)
}
fn period(s: &J) -> Duration { match s.get("wallFps").str() { "max" => crate::anim::frame(), f => Duration::from_micros(1_000_000 / f.parse::<u64>().unwrap_or(30).max(1)) } }
fn fps(s: &J) -> u32 { s.get("wallFps").str().parse().unwrap_or(0) }
fn gif(s: &J, other: bool) -> bool { video(s, other).is_some_and(|v| is_gif(&v.0)) }
impl Wall {
    // (the snapshot check: this screen's picture, fetched here and now)
    pub fn with_picture(s: &J, other: bool) -> Wall { Wall { bytes: Self::wanted(s, other).and_then(|(_, path)| net::fetch(&path, false)).unwrap_or_default(), ..Default::default() } }
    // the picture this screen should show, as (its name, where the hub has it)
    fn wanted(s: &J, other: bool) -> Option<(String, String)> {
        let o = if other { s.get("wallOther").str() } else { "" };
        if o == "none" { return None; }
        let (dir, route, tag) = if o == "own" { ("slideDir2", "/slide2", "s2") } else { ("slideDir", "/slide", "s") }; // (their own folder, before their own picture)
        if o == "own" && !on(s, dir) { let v = s.get("wallpaper2V").num(); return s.get("wallpaper2").truthy().then(|| (format!("wall/2:{v}"), format!("/wallpaper2?v={v}"))); }
        if on(s, dir) { let mins = s.get("slideMins").str().parse::<u64>().unwrap_or(5).max(1); let i = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) / 60 / mins;
            return Some((format!("wall/{tag}:{i}:{}", s.get(dir).str()), format!("{route}?i={i}"))); }
        let v = s.get("wallpaperV").num();
        s.get("wallpaper").truthy().then(|| (format!("wall/p:{v}"), format!("/wallpaper?v={v}")))
    }
    // the video's own frames pace the drawing (not a one-frame GIF's, once it is here)
    fn paced(&self, s: &J, other: bool) -> bool { video(s, other).is_some_and(|v| !(self.vid.is_some() && SLOTS[v.1].single.load(Relaxed))) }
    // something moves on this screen now. Drift, Mouse and the beat's Zoom need a background to move; the specks and the beat's glow don't
    fn moves(&self, s: &J, other: bool, beat: bool, mouse: bool) -> bool {
        let some = || crate::nrings::ground(s, other) || video(s, other).is_some() || Self::wanted(s, other).is_some() || !self.layers.is_empty();
        drifts(s) || crate::nink::on(s, other) || beat && s.get("wallBeat").str() != "zoom" || (beat || match s.get("wallMotion").str() { "drift" => true, "mouse" => mouse, _ => false }) && some()
    }
    // every tick: ask for a new picture or slide when it changes; true = draw again now (something moves, or the hour changed)
    pub fn tick(&mut self, s: &J, other: bool, proxy: &EventLoopProxy<Msg>, id: usize, hwnd: isize) -> bool {
        if *s == J::Null { return false; }
        let mut redraw = false;
        match Self::wanted(s, other) {
            Some((k, path)) if k != self.key => { self.key = k.clone(); net::ask(proxy, id, &k, path, false, 0); }
            None if !self.key.is_empty() => { *self = Wall { vid: self.vid.take(), rings: std::mem::take(&mut self.rings), ink: std::mem::take(&mut self.ink), ..Default::default() }; redraw = true; }
            _ => {}
        }
        // the parallax layers (not on another monitor with its own background or none): asked when the list changes
        let want: Vec<&str> = if other && s.get("wallOther").str() != "" { vec![] } else { s.get("wallLayers").arr().iter().map(|f| f.str()).take(4).collect() };
        if want.join("|") != self.layers_key {
            self.layers_key = want.join("|"); redraw = true;
            self.layers = want.iter().map(|f| self.layers.iter().position(|l| l.0 == *f).map_or_else(|| (f.to_string(), vec![], None, None), |i| self.layers[i].clone())).collect();
            for l in self.layers.iter().filter(|l| l.1.is_empty()) { net::ask(proxy, id, &format!("wall/L:{}", l.0), format!("/decor/{}", l.0), false, 0); }
        }
        if !other { for (i, l) in LOOPS.iter().enumerate() { let mut l = l.lock().unwrap(); if l.is_some() && !shows(s, false, i) && !shows(s, true, i) { *l = None; } } } // (another background: the kept loop is let go)
        if s.get("beta").has_str("walltime") && local_hour() != self.hour { redraw = true; }
        let moving = !still(s) && self.moves(s, other, on(s, "wallBeat") && PLAYING.load(Relaxed), s.get("wallMotion").str() == "mouse" && self.tilt != tilt_goal(hwnd));
        let rings = crate::nrings::on(s, other);
        if rings && !still(s) && self.rings.moving(s, PLAYING.load(Relaxed)) && self.drawn.map_or(true, |t| t.elapsed() >= self.rings.period(PLAYING.load(Relaxed))) { redraw = true; }
        if self.vid.is_some() && video(s, other).is_none() { redraw = true; } // (the video ended or would not play: its last frame goes)
        if crate::nascii::moves(s) && !self.plain && !still(s) && self.drawn.map_or(true, |t| t.elapsed() >= crate::nascii::PERIOD) { redraw = true; }
        let video_on = !crate::nrings::ground(s, other) && self.paced(s, other) && !still(s);
        if moving && !video_on && self.drawn.map_or(true, |t| t.elapsed() >= period(s)) { redraw = true; } // (with a video, its frames pace the drawing)
        let wait = if moving && gif(s, other) { period(s) * 2 } else { Duration::from_millis(400) }; // (a GIF may bring few frames: what moves over it does not wait for them)
        if video_on && self.drawn.map_or(true, |t| t.elapsed() >= wait) { redraw = true; } // (uncovered after a pause: asked to draw, which starts the video again)
        redraw
    }
    // the hub's answer for a picture; true = a new one to crossfade to
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) -> bool {
        if let Some(f) = what.strip_prefix("wall/L:") { return match self.layers.iter_mut().find(|l| l.0 == f) { Some(l) if !body.is_empty() => { l.1 = body; l.2 = None; true } _ => false }; }
        if what == self.key && body.is_empty() { if let Some(own) = what.strip_prefix("wall/s").map(|w| w.starts_with('2')) { return !std::mem::take(&mut SLIDE_VID.lock().unwrap()[own as usize]).is_empty(); } } // (no slide, as from an emptied folder: the video of the one before stops)
        if what != self.key || body.is_empty() { return false; }
        if let Some(own) = what.strip_prefix("wall/s").map(|w| w.starts_with('2')) { // a slide: a video (its path) plays; a picture ends the one before
            let path = body.strip_prefix(SLIDE_VIDEO.as_bytes()).map(|p| String::from_utf8_lossy(p).into_owned());
            SLIDE_VID.lock().unwrap()[own as usize] = path.clone().unwrap_or_default();
            if path.is_some() { return true; } // (the picture before it stays until its first frame)
        }
        self.bytes = body; self.pic = None; true
    }
    // standing still on battery, the light round the cover was drawn where the cover was a frame ago: one more frame puts it right
    pub fn late(&self, s: &J) -> bool { still(s) && crate::nink::on(s, false) && crate::nink::edge(s) && self.ink.late() }
    pub fn forget(&mut self) {
        let mine: Vec<*const One> = self.pic.iter().map(|p| Rc::as_ptr(&p.1)).chain(self.vid.iter().map(|v| Rc::as_ptr(&v.4))).collect(); ONES.with(|o| o.borrow_mut().retain(|w| !mine.contains(&w.as_ptr()))); // (its surface may be lost, and these with it: nobody takes them over. Another window's copy stays, or a window's first drawing would end the sharing)
        self.rings.forget(); self.ink.forget(); self.rain = Default::default(); self.ascii = Default::default(); self.circle = None; self.stars = None; self.pic = None; self.vid = None; for l in &mut self.layers { l.2 = None; } } // (a new drawing surface: bitmaps are made again)
    // Under everything: the picture or video, moved as chosen, darkened a little so what is on it stays readable.
    // True when something was drawn (the album's glow is then left out: the background you chose is the background).
    // h: the window's height, or the whole monitor's when the taskbar carries it on (`bar_sees`): then its lowest rows are kept for the bar on `monitor`
    pub fn under(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, s: &J, px: (u32, u32), other: bool, hwnd: isize, monitor: usize) -> bool {
        let bar = bar_sees(s, other); let seen = bar.then(crate::edge); // (and from which side)
        if seen != self.bar { self.bar = seen; self.pic = None; self.vid = None; (self.pic_low, self.vid_low) = (None, None); for l in &mut self.layers { l.2 = None; l.3 = None; } }
        let dt = self.drawn.map_or(0.0, |t| t.elapsed().as_secs_f32().min(0.2));
        self.drawn = Some(Instant::now()); self.hour = local_hour();
        // the beat: bass, risen at once, falling back over ~0.4s (only while music plays)
        if crate::nrain::on(s) { crate::nrain::step(monitor, PLAYING.load(Relaxed), still(s)); }
        crate::nascii::step(s, PLAYING.load(Relaxed), still(s));
        let held = still(s); // (on battery, as chosen: nothing moves, the video stops on the frame it shows)
        if !other { SPEED.store((s.get("wallSpeed").str().parse::<f32>().unwrap_or(1.0) * 100.0).round() as u64, Relaxed); } // (the main screen says: while its slider is dragged the others still have the old one)
        let beat_on = on(s, "wallBeat") && PLAYING.load(Relaxed) && !held;
        if beat_on { BEAT_AT.store(ms(), Relaxed); let sp = crate::media::spectrum(16); let b = sp.iter().take(3).fold(0.0f32, |a, v| a.max(*v)); self.beat = if b > self.beat { b } else { (self.beat - dt * 2.5).max(b) }; } else { self.beat = 0.0; }
        // how it moves: a scale about the middle and a shift
        let t = secs();
        let goal = tilt_goal(hwnd);
        self.tilt = if dt == 0.0 { goal } else { let a = (dt * 6.0).min(1.0); let n = (self.tilt.0 + (goal.0 - self.tilt.0) * a, self.tilt.1 + (goal.1 - self.tilt.1) * a); if (n.0 - goal.0).abs() < 0.002 && (n.1 - goal.1).abs() < 0.002 { goal } else { n } };
        let (mut sc, mut dx, mut dy) = match if held { "" } else { s.get("wallMotion").str() } {
            "drift" => (1.08, 0.03 * w * (t * std::f32::consts::TAU / 47.0).sin(), 0.03 * h * (t * std::f32::consts::TAU / 61.0).cos()),
            "mouse" => (1.06, -0.025 * w * self.tilt.0, -0.025 * h * self.tilt.1),
            _ => (1.0, 0.0, 0.0),
        };
        if matches!(s.get("wallBeat").str(), "zoom" | "both") { sc *= 1.0 + 0.03 * self.beat; }
        if crate::nink::on(s, other) && crate::nink::edge(s) { sc = 1.0; } // (the edge light sits on the screen's edges and round the cover: never zoomed or moved)
        if sc == 1.0 { (dx, dy) = (0.0, 0.0); }
        let mut was = gfx::Matrix3x2::identity();
        unsafe { rt.GetTransform(&mut was); rt.SetTransform(&gfx::Matrix3x2 { M11: sc, M12: 0.0, M21: 0.0, M22: sc, M31: was.M31 + w / 2.0 * (1.0 - sc) + dx, M32: was.M32 + h / 2.0 * (1.0 - sc) + dy }); }
        let all = rect(0.0, 0.0, w, h);
        let fit = match s.get("wallFit").str() { f @ ("pixel" | "fit" | "stretch" | "centre") => f, _ => "fill" };
        if fit != self.fit { self.fit = fit.to_string(); self.pic = None; self.vid = None; }
        let k = px.0 as f32 / w.max(1.0);
        let playing = PLAYING.load(Relaxed) && !held;
        let rings = if crate::nrings::on(s, other) { if playing { BEAT_AT.store(ms(), Relaxed); } self.rings.frame(rt, s, px, if held { 0.0 } else { dt }, playing, bar && !crate::nrings::circle(s)) } else { self.rings = Default::default(); None }; // (off: its memory on the graphics card let go)
        let ringing = rings.is_some() && !held && self.rings.moving(s, playing);
        let rings = if crate::nrings::circle(s) { self.circle = rings; None } else { self.circle = None; rings };
        let ink = crate::nink::on(s, other); if !ink { self.ink = Default::default(); }
        let rings = if ink { self.ink.frame(rt, s, px, if held { 0.0 } else { dt }, playing, bar) } else { rings }; let low = if ink { &self.ink.low } else { &self.rings.low };
        let vid = if rings.is_some() { None } else { video(s, other) };
        let paced = vid.is_some() && self.paced(s, other); // (a video: its frames pace the drawing, `tick`)
        let slow = paced && gif(s, other);
        let black = rings.is_none() && !fills(fit) && (vid.is_some() || !self.bytes.is_empty()); if black { gfx::fill(rt, all, 0.0, rgba(0, 0, 0, 1.0)); } // (the bars round a whole picture: black, as Windows does)
        let mut parts = vec![]; let mut keep = |c: &Option<Rc<Cut>>, to: D2D_RECT_F, m: (f32, f32, f32)| if let (true, Some(c)) = (bar, c) { parts.push((c.clone(), to, m)); };
        let drew = if let Some(b) = &rings { self.vid = None; gfx::draw(rt, b, all, 1.0); keep(low, all, (sc, dx, dy)); true } else if let Some((path, slot)) = vid {
            let part = match s.get("wallSize").str() { "half" => 2, "quarter" => 1, "full" | "" if !(crate::nascii::on(s) && (other || crate::nascii::on_music(s))) => 4, _ => 2 }; // (drawn in letters everywhere, half is all they can show: four looks at the picture across a letter) // (from the setting: worked out from the width, two monitors could differ and open it again and again)
            let (vw, vh) = (px.0 * part / 4, px.1 * part / 4);
            if !held || self.vid.is_none() { want(slot, &path, vw, vh, fps(s), part, !other); } // (paused with no frame yet, as when duskscape. starts on battery: one is fetched to stand still on)
            self.frame(rt, slot, px);
            let vk = k * vw as f32 / px.0.max(1) as f32; // (a smaller video size: its pixels stand for bigger ones on screen)
            if let Some((b, _, bw, bh, _)) = &self.vid { place(rt, b, *bw as f32, *bh as f32, all, fit, vk); keep(&self.vid_low, lands(*bw as f32, *bh as f32, all, fit, vk), (sc, dx, dy)); true } else { let d = self.picture(rt, px, all, k); if let Some(to) = d { keep(&self.pic_low, to, (sc, dx, dy)); } d.is_some() }
        } else { self.vid = None; let d = self.picture(rt, px, all, k); if let Some(to) = d { keep(&self.pic_low, to, (sc, dx, dy)); } d.is_some() };
        // parallax: each layer over the last, moved further the nearer it is (with Motion off, all still and lined up)
        let sky = sky(s, other); let mut drew = drew || sky;
        for (i, l) in self.layers.iter_mut().enumerate() {
            if l.2.is_none() && !l.1.is_empty() { let p = gfx::decode_cover(&l.1, px.0, px.1); l.3 = p.as_ref().filter(|_| bar).map(|p| Rc::new(Cut { solid: false, ..Cut::of(&p.px, p.w as usize * 4, p.w, p.h, 0.7) })); l.2 = p.and_then(|p| gfx::bitmap(rt, &p, k)); } // (moved further than the picture: more of its rows can reach the taskbar)
            let Some(b) = &l.2 else { continue };
            let m = 1.0 + 0.7 * (i + 1) as f32;
            let (ls, lx, ly) = (1.0 + (sc - 1.0) * m, dx * m, dy * m);
            unsafe { rt.SetTransform(&gfx::Matrix3x2 { M11: ls, M12: 0.0, M21: 0.0, M22: ls, M31: was.M31 + w / 2.0 * (1.0 - ls) + lx, M32: was.M32 + h / 2.0 * (1.0 - ls) + ly }); }
            gfx::draw(rt, b, all, 1.0); drew = true; keep(&l.3, all, (ls, lx, ly));
        }
        unsafe { rt.SetTransform(&was); }
        SHOWN.with(|m| { let mut m = m.borrow_mut(); if bar {
            let same = |o: &&Shown| !drifts(s) && (o.h, o.sky, o.black, o.beat) == (h, sky, black, self.beat) && o.parts.len() == parts.len() && o.parts.iter().zip(&parts).all(|(a, b)| Rc::ptr_eq(&a.0, &b.0) && a.1 == b.1 && a.2 == b.2); // (a still background: the screen drawn again for something on it must not draw the taskbar again each time)
            let n = m.get(&monitor).filter(same).map_or_else(|| FRAMES.fetch_add(1, Relaxed) + 1, |o| o.n); m.insert(monitor, Shown { n, h, sky, black, beat: self.beat, parts }); } else { m.remove(&monitor); } });
        if drew { gfx::fill(rt, all, 0.0, rgba(0, 0, 0, s.get("wallDim").num() as f32 / 100.0)); } // (Settings > Background > Darkness, 38% unless changed)
        let moving = !held && self.moves(s, other, beat_on, self.tilt != goal);
        let moving = moving && (!paced || slow) || ringing; let flick = !moving && (!paced || slow) && crate::nascii::moves(s) && !self.plain && !held; // (letters that swap over something still: about eight frames a second do)
        let next = if ringing { self.rings.period(playing) } else if flick { crate::nascii::PERIOD } else if slow { period(s) * 2 } else { period(s) };
        if ringing { PACE.store(ms() << 4 | self.rings.pace(playing).min(15) as u64, Relaxed); }
        FLICK[other as usize].store(flick, Relaxed); DUE[other as usize].store(if moving || flick { ms() + next.as_millis() as u64 } else { 0 }, Relaxed);
        drew
    }
    // Over the background (under everything else): the beat's glow, the drifting specks, the time of day's tint; the stars
    pub fn over(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, s: &J) {
        over(rt, w, h, s, self.beat); stars(rt, &mut self.stars, w, h, s);
    }
    // the letters it is all drawn in, then the rain, over everything that is background (the Music page's big cover too)
    pub fn rain(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, s: &J) {
        if crate::nascii::on(s) && !self.plain { self.ascii.draw(rt, rect(0.0, 0.0, w, h), (0.0, 0.0), s, 1.0); } else { self.ascii = Default::default(); }
        if crate::nrain::on(s) { self.rain.draw(rt, rect(0.0, 0.0, w, h), (0.0, 0.0), (w, h), crate::nrain::now()); } else { self.rain = Default::default(); } // (off: its program let go)
    }
    // ...and over those (and the Music page's cover colours): the circle of bars, never darkened or moved with the background
    pub fn front(&self, rt: &ID2D1RenderTarget, w: f32, h: f32) { if let Some(b) = &self.circle { gfx::draw(rt, b, rect(0.0, 0.0, w, h), 1.0); } }
    // where the whole picture went (None: there is none)
    fn picture(&mut self, rt: &ID2D1RenderTarget, px: (u32, u32), all: D2D_RECT_F, k: f32) -> Option<D2D_RECT_F> {
        let bar = self.bar.is_some(); let low = |p: &gfx::Px| bar.then(|| Rc::new(Cut { solid: false, ..Cut::of(&p.px, p.w as usize * 4, p.w, p.h, low_from(p.w, p.h, px, &self.fit)) }));
        let name = |b: &[u8], fit: &str| { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); b.hash(&mut h); format!("pic {:x} {fit} {px:?} {k}", h.finish()) }; // (by its bytes: `key` already names the next one while that is on its way)
        if self.fit == "fill" {
            if self.pic.is_none() && !self.bytes.is_empty() { let read = || gfx::decode_cover(&self.bytes, px.0, px.1); let p = if bar { read() } else { None }; self.pic_low = p.as_ref().and_then(low); self.pic = one(rt, name(&self.bytes, &self.fit), || p.or_else(read).and_then(|p| gfx::bitmap(rt, &p, k))); }
            gfx::draw(rt, &self.pic.as_ref()?.0, all, 1.0); return Some(all);
        }
        // the whole picture, made no bigger than the screen (a huge photo would cost its full size in memory), one bitmap pixel = one DIP
        if self.pic.is_none() && !self.bytes.is_empty() {
            let at = if self.fit == "stretch" { Some(px) } else { gfx::size_of(&self.bytes).map(|(iw, ih)| { let (a, b) = (px.0 as f32 / iw as f32, px.1 as f32 / ih as f32); let sc = if self.fit == "pixel" { a.max(b).min(16384.0 / iw.max(ih) as f32) } else { a.min(b) }.min(1.0); /* (pixel art fills the screen: no smaller than that needs, or it is blown up again; 16384: the longest a graphics card takes) */ (((iw as f32 * sc).round() as u32).max(1), ((ih as f32 * sc).round() as u32).max(1)) }) };
            let read = || at.and_then(|a| gfx::decode(&self.bytes, Some(a), None)); let p = if bar { read() } else { None }; self.pic_low = p.as_ref().and_then(low); self.pic = one(rt, name(&self.bytes, &self.fit), || p.or_else(read).and_then(|p| gfx::bitmap(rt, &p, 1.0)));
        }
        let b = &self.pic.as_ref()?.0;
        let sz = unsafe { b.GetSize() };
        place(rt, b, sz.width, sz.height, all, &self.fit, k); Some(lands(sz.width, sz.height, all, &self.fit, k))
    }
    // the newest decoded frame into the bitmap the monitors share (one copy per new frame)
    fn frame(&mut self, rt: &ID2D1RenderTarget, slot: usize, px: (u32, u32)) {
        let f = SLOTS[slot].frame.lock().unwrap();
        if f.w == 0 || f.px.len() < (f.w * f.h * 4) as usize { return; }
        let key = format!("vid {slot} {} {}", f.w, f.h); if self.vid.as_ref().is_some_and(|v| v.4.key != key) { self.vid = None; } // (the other video now: its frames must not go into the copy another monitor shows)
        if self.vid.as_ref().is_some_and(|v| v.1 == f.seq) { return; }
        if self.vid.is_none() {
            let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0 };
            self.vid = one(rt, key, || unsafe { rt.CreateBitmap(D2D_SIZE_U { width: f.w, height: f.h }, None, 0, &props) }.ok()).map(|(b, x)| (b, 0, f.w, f.h, x));
        }
        if let Some(v) = self.vid.as_mut() { if v.4.seq.get() == f.seq || unsafe { v.0.CopyFromMemory(None, f.px.as_ptr() as _, f.w * 4) }.is_ok() { v.1 = f.seq; v.4.seq.set(f.seq); // (another monitor may have put this frame in already)
            self.vid_low = self.bar.map(|_| Rc::new(Cut::of(&f.px, f.w as usize * 4, f.w, f.h, low_from(f.w, f.h, px, &self.fit)))); } }
    }
}
// Particles > Stars: small faint stars that stand still, one square of them (kept in `kept`) laid side by side
fn stars(rt: &ID2D1RenderTarget, kept: &mut Option<ID2D1Bitmap>, w: f32, h: f32, s: &J) {
    if s.get("wallDust").str() != "stars" { *kept = None; return; }
    if kept.is_none() { *kept = gfx::bitmap(rt, &star_tile(), 1.0); }
    if let Some(b) = kept { gfx::tile(rt, b, rect(0.0, 0.0, w, h), 0.0, 1.0); }
}
fn star_tile() -> gfx::Px {
    const N: usize = 768; const CELL: usize = 24; // (at most one star in each little square, so they never clump)
    let mut px = vec![0u8; N * N * 4]; let mut seed = 20261222u32;
    let mut r = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as f32 / u32::MAX as f32 };
    for cy in 0..N / CELL { for cx in 0..N / CELL {
        let (have, x, y, bright) = (r(), 3.0 + r() * 18.0, 3.0 + r() * 18.0, r()); if have < 0.5 { continue; }
        let (x, y, rad) = ((cx * CELL) as f32 + x, (cy * CELL) as f32 + y, 0.7 + 0.6 * bright); let top = 0.13 + 0.55 * bright.powi(3);
        for py in y as usize - 2..=y as usize + 2 { for qx in x as usize - 2..=x as usize + 2 {
            let d = ((qx as f32 + 0.5 - x).powi(2) + (py as f32 + 0.5 - y).powi(2)).sqrt(); let v = (255.0 * top * (rad + 0.5 - d).clamp(0.0, 1.0)) as u8;
            let i = (py * N + qx) * 4; if v > px[i] { px[i..i + 4].fill(v); } } }
    } }
    gfx::Px { w: N as u32, h: N as u32, px }
}
fn over(rt: &ID2D1RenderTarget, w: f32, h: f32, s: &J, beat: f32) {
    let all = rect(0.0, 0.0, w, h);
    let acc = gfx::accent(s);
    if matches!(s.get("wallBeat").str(), "glow" | "both") && beat > 0.01 { gfx::radial(rt, all, w / 2.0, h * 0.62, w * 0.75, h * 0.75, D2D1_COLOR_F { a: 0.38 * beat, ..acc }, 1.0); }
    let t = secs();
    let r = |i: u32, j: u32| { let x = ((i * 7 + j) as f32 * 12.9898).sin() * 43758.547; x - x.floor() }; // (each speck's own fixed randoms)
    let wrap = |v: f32| v - v.floor();
    match s.get("wallDust").str() {
        "dust" => for i in 0..22 { let a = (0.10 + 0.22 * r(i, 5)) * (0.6 + 0.4 * (t * 0.7 + i as f32).sin());
            gfx::circle(rt, wrap(r(i, 0) + t * 0.004 * (r(i, 2) - 0.5)) * w, wrap(r(i, 1) - t * (0.004 + 0.008 * r(i, 3))) * h, 0.8 + 1.6 * r(i, 4), rgba(255, 255, 255, a)); },
        "snow" => for i in 0..70 { let y = wrap(r(i, 1) + t * (0.025 + 0.04 * r(i, 3)));
            gfx::circle(rt, wrap(r(i, 0) + 0.012 * (t * 0.6 + i as f32).sin()) * w, y * h, 1.2 + 2.2 * r(i, 4), rgba(255, 255, 255, 0.3 + 0.4 * r(i, 5))); },
        "bokeh" => for i in 0..12 { let (cx, cy, rad) = (wrap(r(i, 0) + t * 0.003 * (r(i, 2) - 0.5)) * w, wrap(r(i, 1) + t * 0.002 * (r(i, 3) - 0.5)) * h, 30.0 + 70.0 * r(i, 4));
            let c = if i % 2 == 0 { acc } else { rgba(255, 255, 255, 1.0) }; gfx::radial(rt, all, cx, cy, rad, rad, D2D1_COLOR_F { a: 0.12 + 0.10 * r(i, 5), ..c }, 1.0); },
        _ => {}
    }
    if s.get("beta").has_str("walltime") { // (look switch "walltime") night darker and a little blue, the evening warm, the morning faintly golden; the day as it is
        match local_hour() { 22..=23 | 0..=5 => { gfx::fill(rt, all, 0.0, rgba(0, 0, 0, 0.30)); gfx::fill(rt, all, 0.0, rgba(20, 40, 110, 0.12)); }
            18..=21 => gfx::fill(rt, all, 0.0, rgba(255, 130, 50, 0.08)), 6..=8 => gfx::fill(rt, all, 0.0, rgba(255, 215, 150, 0.06)), _ => {} }
    }
}
// from where down a w x h picture is kept for the taskbar (Fill and Pixel art crop one of another shape than the screen: the lowest rows seen are not the lowest it has)
fn low_from(w: u32, h: u32, px: (u32, u32), fit: &str) -> f32 {
    let (a, b) = (w as f32 / h.max(1) as f32, px.0 as f32 / px.1.max(1) as f32);
    0.5 + 0.3 * if !fills(fit) { 1.0 } else if crate::edge() > 1 { (b / a).min(1.0) } else { (a / b).min(1.0) }
}
fn fills(fit: &str) -> bool { matches!(fit, "fill" | "pixel") }
// a frame of bw x bh pixels filling `to`, cropped from its middle (center/cover)
fn cover(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, bw: f32, bh: f32, to: D2D_RECT_F, fit: &str) {
    let (tw, th) = (to.right - to.left, to.bottom - to.top);
    let (sw, sh) = if bw / bh > tw / th { (bh * tw / th, bh) } else { (bw, bw * th / tw) };
    let src = rect((bw - sw) / 2.0, (bh - sh) / 2.0, sw, sh);
    unsafe { rt.DrawBitmap(b, Some(&to), 1.0, if fit == "pixel" { D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }, Some(&src)); }
}
// a frame of bw x bh bitmap units on `to` as Settings > Background > Fit says; k: screen pixels per bitmap unit's worth of DIP (Centre: shown at its own size)
fn place(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, bw: f32, bh: f32, to: D2D_RECT_F, fit: &str, k: f32) {
    if fills(fit) { return cover(rt, b, bw, bh, to, fit); }
    unsafe { rt.DrawBitmap(b, Some(&lands(bw, bh, to, fit, k)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None); }
}
// ...and where the whole of it lands (Fill: past the edges of `to`)
fn lands(bw: f32, bh: f32, to: D2D_RECT_F, fit: &str, k: f32) -> D2D_RECT_F {
    let (tw, th) = (to.right - to.left, to.bottom - to.top);
    let sc = match fit { "stretch" => 0.0, "fill" | "pixel" => (tw / bw).max(th / bh), "centre" => (tw / bw).min(th / bh).min(1.0 / k.max(0.01)), _ => (tw / bw).min(th / bh) };
    if sc == 0.0 { to } else { let (dw, dh) = (bw * sc, bh * sc); rect(to.left + (tw - dw) / 2.0, to.top + (th - dh) / 2.0, dw, dh) }
}
// where the mouse is across this screen, -0.5..0.5 each way (the tilt follows it)
fn tilt_goal(hwnd: isize) -> (f32, f32) {
    let (mut p, mut r) = (crate::Point { x: 0, y: 0 }, crate::Rect::default());
    unsafe { if crate::GetCursorPos(&mut p) == 0 || crate::GetWindowRect(hwnd, &mut r) == 0 || r.r <= r.l || r.b <= r.t { return (0.0, 0.0); } }
    let f = |v: i32, a: i32, b: i32| (((v - a) as f32 / (b - a) as f32).clamp(0.0, 1.0) - 0.5) * 2.0;
    let q = |v: f32| (v * 20.0).round() / 20.0; // (in small steps, so the resting mouse settles it)
    (q(f(p.x, r.l, r.r)) * 0.5, q(f(p.y, r.t, r.b)) * 0.5)
}
fn local_hour() -> u16 { crate::nhome::local_time().hour }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_keep_the_backgrounds_own_colours() {
        let t = |s: &str| tinted(&J::parse(s), false);
        assert!(!t(r#"{"wallpaper":"image/jpeg"}"#) && !t(r#"{"wallVideo":"a.gif"}"#) && t("{}") && !t(r#"{"wallpaper":"image/jpeg","wallAscii":"still"}"#));
        assert!(t(r#"{"wallAscii":"still"}"#)); // (with no background of your own the glow is all there is to draw)
    }
    #[test]
    fn vibrancy_is_the_backgrounds_alone() {
        let v = |s: &str, page: &str| { let s = J::parse(s); (vivid(&s, page, cover_page(&s, false, page)), vivid_key(&s)) };
        assert_eq!(v(r#"{"wallVivid":150}"#, "home"), (1.5, "wallVivid")); assert_eq!(v("{}", "home").0, 1.0);
        assert_eq!(v(r#"{"wallVivid":150,"wallAscii":"still"}"#, "home"), (1.0, "wallAsciiVivid"));
        assert_eq!((v(r#"{"wallVivid":150,"beta":["nowplaying"]}"#, "media").0, v(r#"{"wallVivid":150}"#, "media").0), (1.0, 1.5)); // (the Music page's cover keeps its own colours)
        assert_eq!(v(r#"{"wallVivid":150,"wallAscii":"still","wallAsciiMusic":false}"#, "media").0, 1.5); // (letters off on this page: the plain background)
        assert!(!tinted(&J::parse(r#"{"wallLayers":["a"]}"#), true)); // (your own layers, on the other monitors too)
    }
    #[test]
    fn a_kept_frame_looks_the_same() { unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let (w, h) = (64u32, 48u32); let px: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| [(x * 4) as u8, (y * 5) as u8, 90, 255])).collect();
        let (wic, mut out) = (pictures().unwrap(), vec![]); let j = pack(&wic, &px, w, h).unwrap(); assert!(j.len() < px.len() / 3, "{}", j.len());
        unpack(&wic, &j, w, h, &mut out).unwrap(); assert_eq!(out.len(), px.len());
        assert!(px.chunks(4).zip(out.chunks(4)).all(|(a, b)| (0..3).all(|i| a[i].abs_diff(b[i]) < 10)));
    } }
    // the taskbar's strip is, pixel for pixel, the bottom of the background above it: rings, a picture filled, fitted and drifting, with a layer over it
    #[test]
    fn the_bar_carries_the_background_on() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let (w, h, bar) = (960u32, 540u32, 24u32);
        // (a small picture made here: a BMP of slopes)
        let make = |bw: u32, bh: u32| { let mut bmp = b"BM".to_vec();
            for v in [54 + bw * bh * 4, 0, 54, 40, bw, bh] { bmp.extend(v.to_le_bytes()); } bmp.extend([1, 0, 32, 0]); for v in [0u32; 6] { bmp.extend(v.to_le_bytes()); }
            for y in 0..bh { for x in 0..bw { bmp.extend([(x * 255 / bw) as u8, (y * 255 / bh) as u8, ((x + y) / 8) as u8, 255]); } } bmp };
        let (bmp, tall, wide) = (make(400, 300), make(300, 900), make(1400, 300)); // (the last two: far from the screen's shape)
        for side in 0..4u8 { crate::EDGE_TEST.set(side); let (bx, by, bw2, bh2) = [(0, h - bar, w, bar), (0, 0, w, bar), (0, 0, bar, h), (w - bar, 0, bar, h)][side as usize];
        for (i, set) in [r#""wallRings":"silk""#, r#""wallDust":"stars","barLook":"clear""#, r#""wallRings":"chrome","wallRingShape":"lines""#, r#""wallpaper":true,"wallMotion":"drift","barLook":"clear""#, r#""wallpaper":true,"wallMotion":"drift","barLook":"clear","wallFit":"fit""#, r#""wallpaper":true,"wallLayers":["a"],"wallBeat":"zoom","barLook":"blur""#, r#""wallpaper":true,"wallFit":"stretch""#, r#""wallpaper":true,"wallFit":"pixel""#, r#""wallpaper":true,"wallFit":"pixel","tall":1"#, r#""wallpaper":true,"wallFit":"pixel","wide":1"#, r#""wallInk":"water""#, r#""wallInk":"bubble""#].iter().enumerate() {
            let s = J::parse(&format!(r##"{{"extras":["taskbar"],"accent":"#e8173f","wallDim":20,{set}}}"##));
            assert!(bar_sees(&s, false), "{i}");
            let ((big, a), (small, b)) = (gfx::offscreen(w, h, 1.0).unwrap(), gfx::offscreen(bw2, bh2, 1.0).unwrap());
            let mut wall = Wall { bytes: if set.contains("tall") { &tall } else if set.contains("wide") { &wide } else { &bmp }.clone(), layers: if set.contains("Layers") { vec![("a".into(), bmp.clone(), None, None)] } else { vec![] }, ..Default::default() };
            let mut under = Under::default();
            for _ in 0..2 { // (twice: the second time the taskbar only refreshes its copy)
                unsafe { a.BeginDraw(); a.Clear(None); }
                let sky = sky(&s, false); assert_eq!(sky, set.contains("stars"));
                assert!(wall.under(&a, w as f32, h as f32, &s, (w, h), false, 0, 90 + i));
                if sky { wall.over(&a, w as f32, h as f32, &s); }
                if tinted(&s, false) { gfx::radial(&a, rect(0.0, 0.0, w as f32, h as f32), 0.82 * w as f32, 0.52 * h as f32, 0.6 * w as f32, 0.75 * h as f32, D2D1_COLOR_F { a: 0.42, ..gfx::accent(&s) }, 0.7); }
                unsafe { a.EndDraw(None, None).unwrap(); b.BeginDraw(); b.Clear(None); }
                assert!(under.draw(&b, w as f32, (bx as f32, by as f32), &s, false, 90 + i));
                unsafe { b.EndDraw(None, None).unwrap(); }
            }
            assert_eq!(under.seen, shown(90 + i));
            if set.contains("stretch") { wall.under(&a, w as f32, h as f32, &s, (w, h), false, 0, 90 + i); assert_eq!(under.seen, shown(90 + i)); } // (nothing moved: the taskbar is not drawn again)
            let (mut pa, mut pb) = (vec![0u8; (w * h * 4) as usize], vec![0u8; (bw2 * bh2 * 4) as usize]);
            unsafe { big.CopyPixels(std::ptr::null(), w * 4, &mut pa).unwrap(); small.CopyPixels(std::ptr::null(), bw2 * 4, &mut pb).unwrap(); }
            let end: Vec<u8> = (by..by + bh2).flat_map(|y| pa[((y * w + bx) * 4) as usize..((y * w + bx + bw2) * 4) as usize].to_vec()).collect(); assert!(side > 1 && set.contains("fit") || if set.contains("Ink") { &pa } else { &end }.chunks(4).any(|c| c[..3].iter().any(|v| *v > 20)), "side {side}, {i}: nothing there"); // (a fitted picture leaves the sides empty, and ink is not at every edge all the time)
            let worst = end.iter().zip(&pb).map(|(a, b)| a.abs_diff(*b)).max().unwrap(); assert!(worst <= 4, "side {side}, {i}: off by {worst}");
        } } crate::EDGE_TEST.set(0);
        // a picture, then a video's frame of the same size, whose fourth bytes mean nothing: drawn as on a new copy
        let (s, (small, b)) = (J::parse("{}"), gfx::offscreen(8, 4, 1.0).unwrap());
        let draw = |u: &mut Under, solid: bool, a: u8| { let c = Rc::new(Cut { solid, ..Cut::of(&[90, 60, 30, a].repeat(32), 32, 8, 4, 0.0) });
            SHOWN.with(|m| m.borrow_mut().insert(80, Shown { n: 1, h: 4.0, black: false, sky: false, beat: 0.0, parts: vec![(c, rect(0.0, 0.0, 8.0, 4.0), (1.0, 0.0, 0.0))] }));
            let mut px = vec![0u8; 128]; unsafe { b.BeginDraw(); b.Clear(Some(&rgba(255, 255, 255, 1.0))); assert!(u.draw(&b, 8.0, (0.0, 0.0), &s, false, 80)); b.EndDraw(None, None).unwrap(); small.CopyPixels(std::ptr::null(), 32, &mut px).unwrap(); } px };
        let mut used = Under::default(); draw(&mut used, false, 255); assert_eq!(draw(&mut used, true, 0), draw(&mut Under::default(), true, 0));
        // the circle of bars leaves every background as it is; stars are a sky only where nothing else is
        let is = |t: &str| { let s = J::parse(t); (crate::nrings::on(&s, false), crate::nrings::ground(&s, false), sky(&s, false)) };
        assert_eq!(is(r#"{"wallRings":"bars","wallpaper":true,"wallDust":"stars"}"#), (true, false, false)); assert_eq!(is(r#"{"wallRings":"bars","wallDust":"stars"}"#), (true, false, true)); assert_eq!(is(r#"{"wallRings":"silk","wallDust":"stars"}"#), (true, true, false));
        let see = |t: &str| bar_sees(&J::parse(t), false);
        assert!(!see(r#"{"extras":["taskbar"],"wallRings":"silk","barLook":"solid"}"#) && !see(r#"{"extras":["taskbar"],"wallVideo":"a.mp4"}"#) && !see(r#"{"wallRings":"silk"}"#));
        assert!(see(r#"{"extras":["taskbar"],"wallVideo":"a.mp4","barLook":"frost"}"#));
        // a still picture too, each monitor its own; with none the taskbar draws the album's glow
        assert!(see(r#"{"extras":["taskbar"],"wallpaper":true}"#) && !see(r#"{"extras":["taskbar"],"wallpaper":true,"barLook":"solid"}"#) && !see(r#"{"extras":["taskbar"]}"#));
        let there = |t: &str| bar_sees(&J::parse(&format!(r#"{{"extras":["taskbar"],"wallpaper":true,{t}}}"#)), true);
        assert!(there(r#""wallOther":"""#) && !there(r#""wallOther":"none""#) && !there(r#""wallOther":"own""#) && there(r#""wallOther":"own","wallpaper2":true"#));
    }
    // which picture each screen asks the hub for: the main screen its own (slideshow before picture), other monitors by "wallOther" ("": the same, none: plain, own: wallpaper2)
    #[test]
    fn what_each_screen_shows() {
        use super::*;
        let s = |extra: &str| J::parse(&format!(r#"{{"wallpaper":"x","wallpaperV":3,"wallpaper2":"y","wallpaper2V":7{extra}}}"#));
        let w = |s: &J, other| Wall::wanted(s, other);
        let p = Some(("wall/p:3".to_string(), "/wallpaper?v=3".to_string()));
        assert_eq!(w(&s(""), false), p); assert_eq!(w(&s(r#","wallOther":"none""#), false), p); assert_eq!(w(&s(r#","wallOther":"own""#), false), p); // (the main screen ignores wallOther)
        assert_eq!(w(&s(""), true), p); assert_eq!(w(&s(r#","wallOther":"none""#), true), None);
        assert_eq!(w(&s(r#","wallOther":"own""#), true), Some(("wall/2:7".to_string(), "/wallpaper2?v=7".to_string())));
        assert_eq!(w(&J::parse(r#"{"wallOther":"own"}"#), true), None); // (own, but no second picture)
        let own = |extra: &str| s(&format!(r#","wallOther":"own","slideDir":"C:\\a","slideDir2":"C:\\b"{extra}"#));
        assert!(w(&own(""), true).unwrap().1.starts_with("/slide2?i=")); assert!(w(&own(""), false).unwrap().1.starts_with("/slide?i=")); // (their own folder before their picture; the main screen keeps its own)
        assert_eq!(w(&s(r#","wallOther":"own","slideDir":"C:\\a""#), true), Some(("wall/2:7".to_string(), "/wallpaper2?v=7".to_string()))); // (the main folder is not theirs)
        assert!(w(&s(r#","slideDir":"C:\\a""#), true).unwrap().1.starts_with("/slide?i=")); // ("Same": the main slideshow)
        // which video each screen plays, and in which slot
        let v = |extra: &str, other| video(&J::parse(&format!(r#"{{"wallVideo":"a.mp4","wallVideo2":"b.mp4"{extra}}}"#)), other).map(|(p, i)| (p.as_bytes()[0] as char, i)); // (its first letter: which file)
        assert_eq!((v("", false), v("", true)), (Some(('a', 0)), Some(('a', 0)))); // (shared while "Same")
        assert_eq!((v(r#","wallOther":"own""#, false), v(r#","wallOther":"own""#, true)), (Some(('a', 0)), Some(('b', 1))));
        assert_eq!((v(r#","wallOther":"none""#, true), v(r#","wallOther":"none""#, false)), (None, Some(('a', 0))));
        // a slideshow's video: plays when its turn comes, and a video chosen by itself wins over it
        SLIDE_VID.lock().unwrap()[0] = "s.gif".into();
        assert_eq!(video(&J::parse(r#"{"slideDir":"C:\\pics"}"#), false), Some(("s.gif".to_string(), 0))); assert_eq!(video(&J::parse(r#"{"slideDir":"C:\\pics","wallVideo":"a.mp4"}"#), false).map(|v| v.0), Some("a.mp4".to_string())); assert_eq!(video(&J::parse("{}"), false), None);
        SLIDE_VID.lock().unwrap()[0].clear();
        assert_eq!(video(&J::parse(r#"{"wallVideo":"a.mp4","wallOther":"own"}"#), true), None); // (own, but no second video: a picture or nothing, not the main video)
        assert!(w(&s(r#","slideDir":"C:\\pics""#), false).unwrap().1.starts_with("/slide?i=")); // (the slideshow comes before the picture)
        assert_eq!(w(&J::parse(r#"{}"#), false), None);
    }
    // Drift and Zoom with nothing to move draw nothing; a video that would not play counts as none
    #[test]
    fn nothing_moves_without_a_background() {
        let m = |t: &str| Wall::default().moves(&J::parse(t), false, true, false);
        assert_eq!([super::soonest([500, 300], 250), super::soonest([0, 300], 350), super::soonest([500, 300], 450), super::soonest([0, 300], 400)], [Some(300), Some(300), Some(500), None]); // (each screen its own next frame; one long past is no reason to wake)
        assert!(!m(r#"{"wallMotion":"drift","wallBeat":"zoom"}"#) && m(r#"{"wallMotion":"drift","wallpaper":true}"#) && m(r#"{"wallBeat":"both"}"#) && m(r#"{"wallDust":"snow"}"#));
        assert!(!Wall::default().moves(&J::parse(r#"{"wallMotion":"drift","wallpaper":true,"wallOther":"none"}"#), true, false, false));
        let s = J::parse(r#"{"wallOther":"own","wallVideo2":"broken.mp4"}"#);
        assert!(shows(&s, true, 1) && !shows(&s, true, 0) && !shows(&s, false, 1));
        *SLOTS[1].bad.lock().unwrap() = "broken.mp4".into(); assert!(!shows(&s, true, 1)); SLOTS[1].bad.lock().unwrap().clear();
    }
    // an animated GIF plays: frames laid on one picture, patches at their place, each for its own time, looping
    #[test]
    fn a_gif_plays() {
        use super::*;
        // a 4x4 GIF made by hand: frame 1 all red (0.05s), frame 2 a blue 2x2 patch at (1,1) (no delay given: 0.1s).
        // Its pixels are stored "uncompressed" (a clear code before each), so no LZW packer is needed.
        let pixels = |idx: u8, n: usize| { let codes: Vec<u8> = (0..n).flat_map(|_| [4, idx]).chain([5]).collect();
            let mut bytes = vec![0u8; (codes.len() * 3 + 7) / 8]; for (i, c) in codes.iter().enumerate() { for b in 0..3 { if c >> b & 1 == 1 { bytes[(i * 3 + b) / 8] |= 1 << ((i * 3 + b) % 8); } } }
            let mut v = vec![2, bytes.len() as u8]; v.extend(bytes); v.push(0); v };
        let frame = |delay: u8, x: u8, w: u8, idx: u8| { let mut v = vec![0x21, 0xF9, 4, 1 << 2, delay, 0, 0, 0, 0x2C, x, 0, x, 0, w, 0, w, 0, 0]; v.extend(pixels(idx, w as usize * w as usize)); v };
        let mut gif = b"GIF89a\x04\x00\x04\x00\x91\x00\x00".to_vec();
        gif.extend([0, 0, 0, 255, 0, 0, 0, 0, 255, 0, 255, 0]); // black, red, blue, green
        gif.extend(frame(5, 0, 4, 1)); gif.extend(frame(0, 1, 2, 2)); gif.push(0x3B);
        let f = std::env::temp_dir().join(format!("duskscape-test-{}.gif", std::process::id()));
        std::fs::write(&f, &gif).unwrap();
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let mut g = unsafe { Gif::open(f.to_str().unwrap()) }.expect("opened");
        assert!(unsafe { Gif::open(f.with_extension("missing.gif").to_str().unwrap()) }.is_none());
        assert_eq!((g.w, g.h, g.n), (4, 4, 2));
        let mut out = Vec::new();
        let px = |out: &Vec<u8>, x: usize, y: usize| [out[(y * 4 + x) * 4 + 2], out[(y * 4 + x) * 4 + 1], out[(y * 4 + x) * 4]]; // (R, G, B)
        assert_eq!(unsafe { g.next(&mut out) }, Some(Duration::from_millis(50)));
        assert_eq!((px(&out, 0, 0), px(&out, 2, 2)), ([255, 0, 0], [255, 0, 0]));
        assert_eq!(unsafe { g.next(&mut out) }, Some(Duration::from_millis(100)));
        assert_eq!((px(&out, 0, 0), px(&out, 1, 1), px(&out, 2, 2), px(&out, 3, 3)), ([255, 0, 0], [0, 0, 255], [0, 0, 255], [255, 0, 0])); // (the patch over the kept red)
        unsafe { g.next(&mut out) }.unwrap();
        assert_eq!(px(&out, 1, 1), [255, 0, 0]); // (looped: red again)
        let _ = std::fs::remove_file(&f);
        // the same GIF from memory, as Edit look keeps it: both frames whole, with their times; a cap keeps at least the first
        let fr = gif_frames(&gif, 1 << 20).expect("frames");
        assert_eq!(fr.iter().map(|f| (f.0.w, f.1)).collect::<Vec<_>>(), vec![(4, 50), (4, 100)]);
        assert_eq!(px(&fr[1].0.px, 1, 1), [0, 0, 255]);
        assert_eq!(gif_frames(&gif, 1).map(|f| f.len()), Some(1));
        // a long one, too big for the cap: every 2nd frame kept, the whole time played
        let mut long = gif[..25].to_vec(); for _ in 0..5 { long.extend(frame(5, 0, 4, 1)); } long.push(0x3B);
        assert_eq!(gif_frames(&long, 64 * 3).unwrap().iter().map(|f| f.1).collect::<Vec<_>>(), vec![100, 100, 50]);
        // a frame that says it is 20000 x 20000: refused, not made room for
        let mut huge = gif.clone(); let at = huge.windows(5).rposition(|w| w == [0x2C, 1, 0, 1, 0]).unwrap(); huge[at + 5..at + 9].copy_from_slice(&[0x20, 0x4E, 0x20, 0x4E]);
        assert!(gif_frames(&huge, 1 << 20).is_none());
    }
    // a real video file decodes on the graphics card and on the CPU: cargo test --release -- --ignored a_video (DUSKSCAPE_TEST_VIDEO=the file)
    #[test] #[ignore]
    fn a_video_decodes() {
        use super::*;
        let p = std::env::var("DUSKSCAPE_TEST_VIDEO").expect("DUSKSCAPE_TEST_VIDEO");
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap(); }
        for hw in [true, false] {
            let t = Instant::now();
            let r = unsafe { open(&(p.clone(), 960, 540, 30), hw) }.expect("opened");
            let mut px = Vec::new();
            let mut n = 0;
            while n < 30 { let (mut fl, mut ts, mut s) = (0u32, 0i64, None::<IMFSample>); unsafe { r.r.ReadSample(VIDEO, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s)) }.unwrap(); if let Some(s) = s { assert!(unsafe { copy_out(&s, r.w, r.h, &mut px) }); n += 1; } }
            let lit = px.chunks(4).filter(|c| c[0] as u32 + c[1] as u32 + c[2] as u32 > 30).count();
            eprintln!("hw={hw}: {}x{}, 30 frames in {:?}, {} of {} pixels lit", r.w, r.h, t.elapsed(), lit, px.len() / 4);
            assert!(r.w <= 960 && r.h >= 2 && lit > 0);
            // on from a time in it, as after being covered: the frame there or a little before (Windows starts from a whole one)
            let read = || { let (mut fl, mut ts, mut s) = (0u32, 0i64, None::<IMFSample>); unsafe { r.r.ReadSample(VIDEO, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s)) }.unwrap(); ts };
            let last = read(); unsafe { r.r.SetCurrentPosition(&GUID::zeroed(), &position(last)) }.unwrap(); let back = read(); eprintln!("asked for {last}, on from {back}"); assert!(back <= last);
        }
    }
}
