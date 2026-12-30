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
use windows::Win32::Graphics::Dxgi::{Common::*, IDXGIKeyedMutex, IDXGIResource};
use windows::Win32::Media::MediaFoundation::*;

static START: OnceLock<Instant> = OnceLock::new();
fn ms() -> u64 { START.get_or_init(Instant::now).elapsed().as_millis() as u64 }
pub fn us() -> u64 { START.get_or_init(Instant::now).elapsed().as_micros() as u64 }
fn secs() -> f32 { START.get_or_init(Instant::now).elapsed().as_secs_f32() }

// ---------- the video, on its own thread ----------
// (card: the frame is on the graphics card instead: that picture's number, itself, how the windows' connection opens it, and `OnCard::space`)
struct Frame { seq: u64, w: u32, h: u32, px: Vec<u8>, card: Option<(u64, windows::Win32::Graphics::Direct3D11::ID3D11Texture2D, usize, i32)> }
type Want = (String, u32, u32, u32); // the file, the size to decode it to (pixels), at most this many frames a second (0: all)
// two videos can play at once, each with its own thread: slot 0 is the main screen's (also the other monitors' while wallOther is "Same"), slot 1 the other monitors' own
struct Slot {
    frame: Mutex<Frame>, want: Mutex<Option<Want>>,
    wanted_at: AtomicU64, // when a screen last drew it (ms): older than 0.7s and the thread pauses
    running: AtomicBool,
    posted: AtomicBool,   // a frame is on its way to the event loop (never more than one queued)
    bad: Mutex<String>,   // a video that would not open or play: not tried again until another file is chosen
    at: Mutex<(String, i64)>, // the file whose frame was shown last and that frame's time in it (100ns): opened again, it goes on from there
    refused: AtomicBool,  // the windows could not open the shared picture (another graphics card, a snapshot): frames go through memory until a video is opened again
    rgb: AtomicBool,      // its frames are to be turned into RGB before they are drawn: pixel art's hard edges, or a graphics card that can't draw them as they were decoded
    single: AtomicBool,   // a GIF of one frame is shown: no other frame will come
}
impl Slot { const fn new() -> Slot { Slot { frame: Mutex::new(Frame { seq: 0, w: 0, h: 0, px: Vec::new(), card: None }), want: Mutex::new(None), wanted_at: AtomicU64::new(0), running: AtomicBool::new(false), posted: AtomicBool::new(false), bad: Mutex::new(String::new()), at: Mutex::new((String::new(), 0)), refused: AtomicBool::new(false), rgb: AtomicBool::new(false), single: AtomicBool::new(false) } } }
static SLOTS: [Slot; 2] = [Slot::new(), Slot::new()];
static PROXY: Mutex<Option<EventLoopProxy<Msg>>> = Mutex::new(None);
const SCREENS: usize = 16; // (by the monitor's number; more than these share the last place)
static DUE: [AtomicU64; SCREENS] = [const { AtomicU64::new(0) }; SCREENS]; // when the next frame of something moving is due on each monitor (us(); 0: nothing moves)
static HZ: [AtomicU64; SCREENS] = [const { AtomicU64::new(0) }; SCREENS]; // how often each monitor shows a new picture (0: not known)
pub fn set_hz(monitor: usize, hz: u32) { if let Some(h) = HZ.get(monitor) { h.store(if (20..=1000).contains(&hz) { hz as u64 } else { 0 }, Relaxed); } } // (0 or 1: "the usual", says Windows)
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
static FLICK: [AtomicBool; SCREENS] = [const { AtomicBool::new(false) }; SCREENS]; // that frame is only for the letters that swap (nascii.rs): eight a second need no fine timer, and what is between them may draw alone
static PACE: AtomicU64 = AtomicU64::new(0); // the music rings' screen refreshes per frame (the low 4 bits), and when a screen last drew them (ms, above)
// how many refreshes the event loop waits for before their next frame; 0: they are not moving anywhere (or are covered: nothing drew them lately)
pub fn pace() -> u32 { let p = PACE.load(Relaxed); if ms().saturating_sub(p >> 4) < 200 { (p & 15) as u32 } else { 0 } }
static GAME: AtomicBool = AtomicBool::new(false);
pub fn set_game(on: bool) { GAME.store(on, Relaxed); }
pub fn game() -> bool { GAME.load(Relaxed) }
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
fn soonest(due: impl IntoIterator<Item = u64>, now: u64) -> Option<u64> { due.into_iter().filter(|d| *d != 0 && now < d + 100_000).min() }
fn dues() -> impl Iterator<Item = u64> { DUE.iter().map(|d| d.load(Relaxed)) }
pub fn due() -> Option<Instant> { soonest(dues(), us()).map(|d| Instant::now() + Duration::from_micros(d.saturating_sub(us()))) }
// The same moment by a timer of our own: the window library wakes up to 1ms before a time it was asked to wait for and spins until then, at every frame. One small thread sleeps
// on Windows' fine timer instead and sends Msg::Due; with nothing moving the timer is not set, and it sleeps on.
static RANG: AtomicBool = AtomicBool::new(false); // a Msg::Due is on its way (never more than one queued)
#[link(name = "kernel32")] extern "system" {
    fn CreateWaitableTimerExW(security: *const u8, name: *const u16, flags: u32, access: u32) -> isize;
    fn SetWaitableTimer(timer: isize, due: *const i64, period: i32, done: *const u8, arg: *const u8, wake_pc: i32) -> i32;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
}
pub struct Clock { timer: isize, set: u64 }
impl Clock {
    // None: Windows has no such timer (before Windows 10 1803); the event loop then waits for `due` itself
    pub fn start(proxy: EventLoopProxy<Msg>) -> Option<Clock> {
        let timer = unsafe { CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), 2, 0x0010_0002) }; // 2: high resolution | may be waited for and set
        if timer == 0 { return None; }
        std::thread::Builder::new().spawn(move || while unsafe { WaitForSingleObject(timer, u32::MAX) } == 0 { if !RANG.swap(true, Relaxed) && proxy.send_event(Msg::Due).is_err() { RANG.store(false, Relaxed); } }).ok()?;
        Some(Clock { timer, set: 0 })
    }
    pub fn rang(&mut self) { RANG.store(false, Relaxed); self.set = 0; }
    // Set for the next frame. `turn`: when this turn's checks began: what was due by then has been looked at (a covered screen's is never moved on, and must not hide another's). False: it could not be set
    pub fn set(&mut self, turn: u64) -> bool {
        let Some(d) = after(dues(), turn).filter(|d| *d != self.set) else { return true };
        let ok = unsafe { SetWaitableTimer(self.timer, &-(d.saturating_sub(us()).max(1) as i64 * 10), 0, std::ptr::null(), std::ptr::null(), 0) } != 0;
        self.set = if ok { d } else { 0 }; ok // (below zero: from now, in 100ns)
    }
}
fn after(due: impl IntoIterator<Item = u64>, turn: u64) -> Option<u64> { due.into_iter().filter(|d| *d > turn).min() }
pub fn live() -> bool { SLOTS.iter().any(|s| s.running.load(Relaxed) && ms().saturating_sub(s.wanted_at.load(Relaxed)) < 700) || soonest((0..SCREENS).filter(|i| !FLICK[*i].load(Relaxed)).map(|i| DUE[i].load(Relaxed)), us()).is_some() }
static FAILED: AtomicBool = AtomicBool::new(false); // Home shows "Couldn't play that video" once for it
fn fail(slot: usize, path: &str) { *SLOTS[slot].bad.lock().unwrap() = path.to_string(); FAILED.store(true, Relaxed); }
pub fn failed() -> bool { FAILED.swap(false, Relaxed) }

// a screen draws the video: start or steer the thread. `main`: the main screen sets the size; another screen only keeps it going
// (`part`: the Size chosen, 4 = full, 2 = half, 1 = quarter)
pub static SEEN: AtomicBool = AtomicBool::new(false); // the main screen has been shown
pub fn get_ready(s: &J) { if [false, true].into_iter().any(|o| video(s, o).is_some_and(|v| !is_gif(&v.0))) { gfx::warm_video(); } } // (just before duskscape. is first shown)
// a video is wanted, but nobody sees one now: the moment to make the windows' connection ready for the next one (gfx.rs `warm_video`), when it was chosen after the start
pub fn unseen() -> bool { !game() && !live() && SLOTS.iter().any(|s| s.want.lock().unwrap().as_ref().is_some_and(|w| !is_gif(&w.0))) }
static OWN_PART: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn want(slot: usize, path: &str, w: u32, h: u32, fps: u32, part: u32, main: bool) {
    let sl = &SLOTS[slot];
    sl.wanted_at.store(ms(), Relaxed);
    { let mut wt = sl.want.lock().unwrap();
      let own_new = slot == 1 && OWN_PART.swap(part, Relaxed) != part;   // (slot 1, the other monitors' own video: nobody else sets it, so a new Size or frame rate is taken from the first of them to draw; not each one's own size, or two monitors would open it again and again)
      let keep = !main && !own_new && wt.as_ref().is_some_and(|x| x.0 == path && (slot == 0 || x.3 == fps));
      if !keep { let new = Some((path.to_string(), w, h, fps)); if *wt != new { *wt = new; } } }
    { let mut bad = sl.bad.lock().unwrap(); if !bad.is_empty() && *bad != path { bad.clear(); } } // (another file chosen: the one that failed may be tried again later)
    if !SEEN.load(Relaxed) && !is_gif(path) { gfx::warm_video(); } // (at start: another monitor may come first)
    if !sl.running.swap(true, Relaxed) { std::thread::spawn(move || loop {
        if std::panic::catch_unwind(|| play(slot)).is_err() { sl.frame.lock().unwrap_or_else(|e| e.into_inner()).card = None; if let Some(w) = sl.want.lock().unwrap().clone() { fail(slot, &w.0); } } // (a video the player broke on: as one that would not open, and the next one plays)
        sl.running.store(false, Relaxed);
        if ms().saturating_sub(sl.wanted_at.load(Relaxed)) < 700 && !sl.running.swap(true, Relaxed) { continue; } // (wanted again as it was ending)
        break;
    }); }
}
struct Reader { r: IMFSourceReader, w: u32, h: u32, _dev: Option<IMFDXGIDeviceManager>, raw: Option<Raw>, own: Option<crate::nh264::Own> }
const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
fn play(slot: usize) {
    let sl = &SLOTS[slot];
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let mut mf = false; let (mut plain, mut theirs) = (false, false); // (theirs: Windows' own decoder plays this video, not nh264.rs. plain: this video's frames can't be turned into a picture here, Windows does it)
    let (mut tape, mut taping, mut gap) = (None::<Loop>, true, 0i64); // the loop being kept, whether this video may be, and the time between its last two frames shown
    let mut cur: Option<(Src, Want)> = None;
    let mut idle: Option<Instant> = None;
    let mut again = false; // the last read failed and the video was opened again
    let mut shown = false; // a frame was shown since the video last began again
    let mut broke = -1i64; // where in the video the last failed read was
    let mut from = 0i64; // opened again partway: frames before this one are passed over (Windows goes back to the last whole picture, up to seconds before)
    let mut file = String::new(); // the file that plays: the video, or its copy at this size (ncopy.rs)
    sl.single.store(false, Relaxed); // (a one-frame GIF already shown: nothing to draw again until another file is chosen)
    let mut card: Option<OnCard> = None; // ...or where its frames go on the graphics card
    let mut back: Vec<u8> = Vec::new(); // the frame being filled (swapped with the shown one: two frames in memory, never more)
    let (mut t0, mut ts0, mut next) = (Instant::now(), -1i64, 0i64);
    let mut spoke = 100u64; // (the speed its clock was started at)
    let mut made = 0; // gfx::CARDS as it was opened
    loop {
        let Some(want) = sl.want.lock().unwrap().clone() else { break };
        if ms().saturating_sub(sl.wanted_at.load(Relaxed)) > 700 { // covered, or another background chosen: wait, and after 20s let it all go
            if idle.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(20) { break; }
            std::thread::sleep(Duration::from_millis(200)); continue;
        }
        if idle.take().is_some() { ts0 = -1; } // (its clock starts again from the frame it stopped on)
        if match &cur { Some((Src::Mf(Reader { raw: Some(r), .. }), _)) => r.ours != gfx::for_video(), Some((Src::Mf(rd), _)) => made != gfx::CARDS.load(Relaxed) && (plain || rd._dev.is_none()), _ => plain && made != gfx::CARDS.load(Relaxed) } { (plain, cur) = (false, None); } // (the windows moved to a new connection, or theirs is ready now: opened again on that one, where it was. Windows' converter took 34 MB more at 1920x1080, and the processor decoding is worse: neither for good after a graphics reset)
        if cur.as_ref().map_or(true, |c| c.1 != want) {
            made = gfx::CARDS.load(Relaxed);
            if *sl.bad.lock().unwrap() == want.0 { std::thread::sleep(Duration::from_millis(500)); continue; }
            if cur.is_some() { (plain, theirs) = (false, false); } crate::ncopy::stop(slot, &want.0); from = 0; drop(cur.take()); sl.frame.lock().unwrap().card = None; card = None; /* (in this order: a window must not find it gone and think this card can't draw it) */ sl.refused.store(false, Relaxed); (tape, taping, gap) = (None, true, 0); let speed = SPEED.load(Relaxed).clamp(25, 400) as u64;
            let kept = LOOPS[slot].lock().unwrap().take().filter(|l| l.want == want && (l.thin == 0 || l.thin == speed) && l.file == stamp(&want.0));
            if kept.is_none() && !mf && !is_gif(&want.0) { mf = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }.is_ok(); } // (without it a video fails to open and is said so once)
            cur = if let (Some(l), Some(wic)) = (kept, unsafe { pictures() }) { *LOOPS[slot].lock().unwrap() = Some(l.clone()); spoke = speed; Some(Src::Loop(l, 0, wic)) } else if is_gif(&want.0) { unsafe { Gif::open(&want.0) }.map(Src::Gif) } else {
                file = crate::ncopy::pick(&want.0, want.1, want.2); let it = (file.clone(), want.1, want.2, want.3); let mut r = if plain || sl.refused.load(Relaxed) { None } else { unsafe { open_raw(&it, !theirs).filter(|r| !calm(r, want.3, speed)) } }; if r.is_none() { r = unsafe { open(&it, true) }; }
                if r.is_none() && file != want.0 { file = want.0.clone(); r = unsafe { open(&want, true) }; if r.is_some() { crate::ncopy::bad(&want.0, want.1, want.2); } } // (neither opens: the graphics card, not the copy)
                r.or_else(|| unsafe { open(&want, false) }).map(Src::Mf) }.map(|r| (r, want.clone())); ts0 = -1;
            sl.single.store(false, Relaxed);
            { let mut at = sl.at.lock().unwrap(); if at.0 != want.0 { *at = (want.0.clone(), 0); } // (the same file again: on from the frame shown last, or from the start where Windows can't)
              if let (Some((Src::Mf(rd), _)), true) = (&cur, at.1 > 0) { if unsafe { rd.r.SetCurrentPosition(&GUID::zeroed(), &position(at.1)) }.is_ok() { from = at.1; } }
              if let Some((Src::Gif(g), _)) = cur.as_mut() { for _ in 0..std::mem::take(&mut at.1).min(g.n as i64) { let _ = unsafe { g.next(&mut back) }; } } // (each frame is laid on the one before it: wound on from the first)
              if let Some((Src::Loop(l, i, _), _)) = cur.as_mut() { *i = l.frames.iter().position(|f| f.1 >= at.1).unwrap_or(0); }
              if let Some((Src::Mf(rd), _)) = &cur { taping = unsafe { calm(rd, want.3, speed) }; if !taping && file == want.0 { crate::ncopy::make(slot, &want.0, want.1, want.2); } } // (too quick to be kept: played from a copy at this size, if it is much bigger)
              if at.1 == 0 && taping { if let Some((Src::Mf(rd), _)) = &cur { tape = Some(Loop { want: want.clone(), thin: 0, file: stamp(&want.0), w: rd.w, h: rd.h, frames: vec![] }); } } }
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
            sl.single.store(one, Relaxed); sl.at.lock().unwrap().1 = if g.i == 0 { g.n } else { g.i } as i64; // (a GIF: how many of its frames have been shown)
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
        let (mut flags, mut ts, mut sample, mut decoded) = (0u32, 0i64, None::<IMFSample>, None);
        if unsafe { rd.r.ReadSample(VIDEO, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut sample)) }.is_err() { // (one failed read, as after sleep or a graphics reset: opened again where it was; failing there again, from its start; then given up)
            if again && rd.raw.is_some() { (plain, again, card, tape, cur) = (true, false, None, None, None); continue; } // (twice: this card can't do it the short way; the other one before anything is blamed)
            cur = None; tape = None; if again && file != want.0 { crate::ncopy::bad(&want.0, want.1, want.2); again = false; sl.at.lock().unwrap().1 = 0; continue; } /* (the copy is broken, not the video: that one from its start) */ let mut at = sl.at.lock().unwrap(); let (last, stuck) = (at.1, (at.1 - broke).abs() < 10_000_000); broke = last;
            if std::mem::replace(&mut again, true) && last == 0 { fail(slot, &want.0); } else if stuck { at.1 = 0; }
            continue;
        }
        again = false;
        if let Some(o) = rd.own.as_mut() { if flags & MF_SOURCE_READERF_NATIVEMEDIATYPECHANGED.0 as u32 != 0 || sample.as_ref().is_some_and(|s| { let d = unsafe { o.decode(s) }; let ok = d.is_some(); if ok { decoded = d; } !ok }) { theirs = !o.lost(); card = None; tape = None; cur = None; continue; } if decoded.is_some() { sample = decoded; } } // (not a plain one after all: on from here with Windows' decoder. The graphics card was reset: the same again)
        else if flags & (MF_SOURCE_READERF_NATIVEMEDIATYPECHANGED.0 | MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0) as u32 != 0 { if let Some((w, h)) = unsafe { frame_size(&rd.r) } { match &rd.raw {
            Some(r) if (r.from.right..r.from.right + 16).contains(&(w as i32)) && (r.from.bottom..r.from.bottom + 16).contains(&(h as i32)) && unsafe { colours(&rd.r, r.from.bottom as u32) } == Some((r.hd, r.full)) => {} // (only its edge, which decoders round up)
            Some(_) => { plain = true; cur = None; continue; }
            None => (rd.w, rd.h) = (w, h) } } } // (joined clips: the picture's size changed partway)
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { // looped: the last frame has its time first (a one-frame video would be read flat out); one that can't go back to its start, or gave no frame, is given up
            rest(sl, &want, Instant::now() + if gap > 0 { Duration::from_nanos(gap.min(20_000_000) as u64 * 100 * 100 / speed) } else { Duration::from_millis(33) }); // (the last frame shows as long as the one before it did: it was gone at once, a hitch at every turn)
            if let (Some(mut l), Some(wic)) = (tape.take().filter(|l| shown && l.frames.len() > 1), unsafe { pictures() }) { // (all of it kept: the player is closed)
                l.frames.last_mut().unwrap().2 = gap; let l = std::sync::Arc::new(l); *LOOPS[slot].lock().unwrap() = Some(l.clone());
                cur = Some((Src::Loop(l, 0, wic), want.clone())); gfx::video_done(); if std::mem::take(&mut mf) { unsafe { let _ = MFShutdown(); } } continue;
            }
            if file == want.0 && crate::ncopy::pick(&want.0, want.1, want.2) != file { cur = None; sl.at.lock().unwrap().1 = 0; continue; } // (its copy is ready: played from here on)
            if taping { tape = Some(Loop { want: want.clone(), thin: 0, file: stamp(&want.0), w: rd.w, h: rd.h, frames: vec![] }); }
            let resumed = std::mem::take(&mut sl.at.lock().unwrap().1) > 0; // (opened again at its very end: no frame came, yet it plays)
            if unsafe { rd.r.SetCurrentPosition(&GUID::zeroed(), &position(0)) }.is_err() || !std::mem::take(&mut shown) && !resumed { cur = None; fail(slot, &want.0); }
            ts0 = -1; from = 0; continue;
        }
        let Some(sample) = sample else { continue }; if ts < from { continue; } from = 0;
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
        let kept = if tape.is_none() && !sl.refused.load(Relaxed) { unsafe { keep_on_card(&sample, w, h, &mut card, rd.raw.as_mut(), !sl.rgb.load(Relaxed) && !NO_YUV.load(Relaxed)) } } else { None };
        if kept == Some(false) { continue; } // (a window still had the picture: this frame is passed over)
        let kept = kept.is_some(); // (else, or while the loop is being kept: through memory)
        if !kept && rd.raw.is_some() { card = None; plain = true; cur = None; continue; } // (opened again where it was, the other way)
        if !kept { card = None; if !unsafe { copy_out(&sample, w, h, &mut back) } { tape = None; continue; } }
        drop(sample); // (its picture back to the player before the next one is read, or it makes another)
        { let last = std::mem::replace(&mut sl.at.lock().unwrap().1, ts); if shown && ts > last { gap = ts - last; } }
        if let Some(l) = tape.as_mut() {
            if let Some(f) = l.frames.last_mut() { f.2 = ts - f.1; }
            let calm = l.frames.is_empty() || gap > 0 && w as i64 * h as i64 * 10_000_000 / gap <= LOOP_RATE;
            let jpg = if calm && (w, h) == (l.w, l.h) { unsafe { pictures().and_then(|p| pack(&p, &back, w, h)) } } else { None };
            match jpg { Some(j) if l.frames.iter().map(|f| f.0.len()).sum::<usize>() + j.len() <= LOOP_BYTES => l.frames.push((j, ts, 0)), _ => { tape = None; taping = false; if file == want.0 { crate::ncopy::make(slot, &want.0, want.1, want.2); } } } // (too long or too quick: played as any video, from a copy at this size if it is much bigger)
        }
        if let Some(c) = &card { back = Vec::new(); { let mut f = sl.frame.lock().unwrap(); f.px = Vec::new(); f.card = Some((c.id, c.pic.clone(), c.end, c.space)); f.w = w; f.h = h; f.seq += 1; } tell(slot); } else { show(slot, &mut back, w, h); }
        shown = true;
    }
    drop(cur); drop(card);
    { let mut f = sl.frame.lock().unwrap(); f.px = Vec::new(); f.card = None; f.w = 0; f.h = 0; f.seq += 1; } // (its memory back)
    gfx::video_done();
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
    { let mut f = sl.frame.lock().unwrap(); std::mem::swap(&mut f.px, back); f.card = None; f.w = w; f.h = h; f.seq += 1; }
    tell(slot);
}
fn tell(slot: usize) {
    let sl = &SLOTS[slot];
    if !sl.posted.swap(true, Relaxed) { if let Some(p) = PROXY.lock().unwrap().as_ref() { let _ = p.send_event(Msg::WallFrame(slot)); } }
}
enum Src { Mf(Reader), Gif(Gif), Loop(std::sync::Arc<Loop>, usize, windows::Win32::Graphics::Imaging::IWICImagingFactory) }
// A short, calm video (a GIF saved as one, say) read once: its frames kept as JPEGs, a few MB, and Windows' video player closed, which alone takes about 70 MB of RAM.
// Kept while covered too, so coming back needs no player either; let go when another background is chosen (Wall::tick).
struct Loop { want: Want, thin: u64, file: (u64, u64), w: u32, h: u32, frames: Vec<(Vec<u8>, i64, i64)> } // (a frame: its JPEG, its time in the video and how long it shows, 100ns)
static LOOPS: [Mutex<Option<std::sync::Arc<Loop>>>; 2] = [Mutex::new(None), Mutex::new(None)];
const LOOP_BYTES: usize = 12 << 20;
const LOOP_RATE: i64 = 35_000_000; // pixels a second at most (16 frames of 1920x1080): unpacking more would cost more processor than the player does
// ...asked before its first frame: one too quick to be kept never goes through memory at all (what the file says of its frames a second; unknown: found out as it plays)
unsafe fn calm(rd: &Reader, fps: u32, speed: u64) -> bool {
    let Some(r) = rd.r.GetNativeMediaType(VIDEO, 0).ok().and_then(|t| t.GetUINT64(&MF_MT_FRAME_RATE).ok()).filter(|r| *r as u32 > 0) else { return true };
    let own = (r >> 32) as f64 / (r as u32) as f64; let shown = if fps == 0 { own } else { own.min(fps as f64 * speed as f64 / 100.0) }; // (as `gap`: in the video's own time)
    rd.w as f64 * rd.h as f64 * shown <= LOOP_RATE as f64 * 1.05
}
pub fn stamp(path: &str) -> (u64, u64) { std::fs::metadata(path).map_or((0, 0), |m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64))) } // (the same name saved again is another video)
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
        let rows = 32.min(fh); self.patch.resize((fw * rows * 4) as usize, 0); // (read a few rows at a time: a whole one was as much memory again as the picture)
        for top in (0..fh.min(self.h.saturating_sub(y))).step_by(rows.max(1) as usize) {
            let n = rows.min(fh - top); conv.CopyPixels(&WICRect { X: 0, Y: top as i32, Width: fw as i32, Height: n as i32 }, fw * 4, &mut self.patch[..(fw * n * 4) as usize]).ok()?;
            for yy in 0..n.min(self.h - y - top) { for xx in 0..fw.min(self.w.saturating_sub(x)) { // (see-through pixels leave what is under them)
                let s = (yy * fw + xx) as usize * 4;
                if self.patch[s + 3] >= 128 { let d = (y + top + yy) as usize * row + (x + xx) as usize * 4; self.canvas[d..d + 4].copy_from_slice(&self.patch[s..s + 4]); }
            } }
        }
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
    let dev = if hw { gpu(None) } else { None };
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
    Some(Reader { r, w, h, _dev: dev, raw: None, own: None })
}
// The same file, its frames left as the graphics card decodes them and turned into the picture shown by `Raw`, straight into the one kept: Windows' own converter holds three more pictures as big as the screen
// (17 MB at 1920x1080). ours: the windows' connection to the graphics card, which it then decodes on. Only for the plain kinds, whose colours are said in the file and come out the same (`it_turns_as_windows_does`); None: opened by `open`
struct Raw { ours: Option<windows::Win32::Graphics::Direct3D11::ID3D11Device>, full: bool, hd: bool, from: windows::Win32::Foundation::RECT, turn: Option<Turn> }
struct Turn { vd: windows::Win32::Graphics::Direct3D11::ID3D11VideoDevice, vc: windows::Win32::Graphics::Direct3D11::ID3D11VideoContext, kinds: windows::Win32::Graphics::Direct3D11::ID3D11VideoProcessorEnumerator, vp: windows::Win32::Graphics::Direct3D11::ID3D11VideoProcessor, to: windows::Win32::Graphics::Direct3D11::ID3D11VideoProcessorOutputView, id: u64 }
// colours, turning, lines and pixels as nearly every video has them
unsafe fn usual(own: &IMFMediaType) -> bool {
    let has = |k, ok: &[u32]| own.GetUINT32(k).map_or(true, |v| ok.contains(&v));
    has(&MF_MT_TRANSFER_FUNCTION, &[0, 4, 5, 6, 7]) && has(&MF_MT_VIDEO_ROTATION, &[0]) && has(&MF_MT_INTERLACE_MODE, &[0, 2, 7]) && !own.GetUINT64(&MF_MT_PIXEL_ASPECT_RATIO).is_ok_and(|p| p >> 32 != p & 0xffff_ffff)
}
// a plain H.264 video (nh264.rs): how its colours are read is said in the video, or in the file (both, and not the same: Windows knows best), or guessed as Windows does
unsafe fn open_own(want: &Want) -> Option<Reader> {
    let ours = gfx::for_video(); let (r, o) = crate::nh264::Own::open(&want.0, || card_for_decoding(ours.clone()))?; let own = r.GetNativeMediaType(VIDEO, 0).ok()?; if !usual(&own) { return None; }
    let one = |video: Option<bool>, k: &GUID, yes: u32, guess: bool| { let file = own.GetUINT32(k).ok().filter(|v| *v != 0); if file.is_some_and(|v| !matches!(v, 1 | 2)) { return None; } let file = file.map(|v| v == yes); if video.is_some() && file.is_some() && video != file { None } else { Some(video.or(file).unwrap_or(guess)) } };
    let (hd, full) = (one(o.hd, &MF_MT_YUV_MATRIX, 1, own.GetUINT64(&MF_MT_FRAME_SIZE).ok()? as u32 > 576)?, one(o.full, &MF_MT_VIDEO_NOMINAL_RANGE, 1, false)?);
    raw_reader(want, r, &own, None, hd, full, ours, Some(o))
}
unsafe fn open_raw(want: &Want, short: bool) -> Option<Reader> { // (short: decoded by nh264.rs, if the video is that plain)
    if let Some(r) = short.then(|| open_own(want)).flatten() { return Some(r); }
    let ours = gfx::for_video(); let dev = gpu(ours.clone())?; let mut at = None; MFCreateAttributes(&mut at, 3).ok()?; let at: IMFAttributes = at?;
    at.SetUINT32(&MF_LOW_LATENCY, 1).ok()?; at.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &dev).ok()?; at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).ok()?;
    let path = crate::wide(&want.0); let r = MFCreateSourceReaderFromURL(PCWSTR(path.as_ptr()), &at).ok()?;
    r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).ok()?; r.SetStreamSelection(VIDEO, true).ok()?;
    let own = r.GetNativeMediaType(VIDEO, 0).ok()?; if !usual(&own) { return None; }
    let mt = MFCreateMediaType().ok()?; mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?; mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).ok()?; r.SetCurrentMediaType(VIDEO, None, &mt).ok()?;
    if own.GetGUID(&MF_MT_SUBTYPE).is_ok_and(|g| g == MFVideoFormat_H264) { whole(&r)?; }
    let (hd, full) = colours(&r, own.GetUINT64(&MF_MT_FRAME_SIZE).ok()? as u32)?;
    raw_reader(want, r, &own, Some(dev), hd, full, ours, None)
}
unsafe fn raw_reader(want: &Want, r: IMFSourceReader, own: &IMFMediaType, dev: Option<IMFDXGIDeviceManager>, hd: bool, full: bool, ours: Option<windows::Win32::Graphics::Direct3D11::ID3D11Device>, own_way: Option<crate::nh264::Own>) -> Option<Reader> {
    let sz = own.GetUINT64(&MF_MT_FRAME_SIZE).ok()?; let (vw, vh) = (((sz >> 32) as u32).max(2), (sz as u32).max(2));
    let sc = (want.1 as f32 / vw as f32).max(want.2 as f32 / vh as f32).min(1.0); let (w, h) = (((vw as f32 * sc) as u32 & !1).max(2), ((vh as f32 * sc) as u32 & !1).max(2)); // (as `open`)
    Some(Reader { r, w, h, _dev: dev, own: own_way, raw: Some(Raw { ours, full, hd, from: windows::Win32::Foundation::RECT { left: 0, top: 0, right: vw as i32, bottom: vh as i32 }, turn: None }) })
}
// An MP4 never says whether an H.264 video is interlaced ("mixed"), and Windows' decoder then keeps two pictures more than for whole frames (6 MB at 1920x1080): told they are whole. Only the number of
// pictures hangs on it: it still reads each frame's own kind from the video and marks the interlaced ones, which `keep_on_card` turns away as before
// (Microsoft's pages advise against setting a reader's decoder yourself: only for Windows' own decoder, not one a graphics card's maker brought. One that says no is left as it was and the video plays all the same; None: stopped halfway)
unsafe fn whole(r: &IMFSourceReader) -> Option<()> {
    let told = (|| { let mut t = None; r.cast::<IMFSourceReaderEx>().ok()?.GetTransformForStream(VIDEO, 0, None, &mut t).ok()?; let t: IMFTransform = t?;
    if t.GetAttributes().is_ok_and(|a| a.GetStringLength(&MFT_ENUM_HARDWARE_URL_Attribute).is_ok()) { return None; }
    let (from, to) = (t.GetInputCurrentType(0).ok()?, t.GetOutputCurrentType(0).ok()?); from.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).ok()?;
    t.SetInputType(0, &from, 0).ok()?; Some((t, to)) })();
    told.map_or(Some(()), |(t, to)| t.SetOutputType(0, &to, 0).ok()) // (a new input makes it forget its output)
}
// how its frames say their colours are to be read (BT.709, 0..255); asked again when the decoder changes its mind at the first frame. None: a kind left to Windows' converter
unsafe fn colours(r: &IMFSourceReader, tall: u32) -> Option<(bool, bool)> {
    let got = r.GetCurrentMediaType(VIDEO).ok()?; let said = |k| got.GetUINT32(k).ok().filter(|v| *v != 0);
    let (hd, full) = (said(&MF_MT_YUV_MATRIX).unwrap_or(if tall > 576 { 1 } else { 2 }), said(&MF_MT_VIDEO_NOMINAL_RANGE).unwrap_or(2)); // (not said in the file: as Windows guesses)
    (matches!(hd, 1 | 2) && matches!(full, 1 | 2) && matches!(said(&MF_MT_TRANSFER_FUNCTION), None | Some(4..=7))).then_some((hd == 1, full == 1))
}
impl Raw { unsafe fn into(&mut self, t: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D, sub: u32, c: &OnCard) -> Option<()> {
    use windows::Win32::Graphics::Direct3D11::*;
    if self.turn.as_ref().map_or(true, |x| x.id != c.id) {
        let dev = t.GetDevice().ok()?; let vd: ID3D11VideoDevice = dev.cast().ok()?; let vc: ID3D11VideoContext = dev.GetImmediateContext().ok()?.cast().ok()?; let one = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
        let kinds = vd.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: one, InputWidth: self.from.right as u32, InputHeight: self.from.bottom as u32, OutputFrameRate: one, OutputWidth: c.w, OutputHeight: c.h, Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL }).ok()?;
        let vp = vd.CreateVideoProcessor(&kinds, 0).ok()?; let mut to = None; vd.CreateVideoProcessorOutputView(&c.pic, &kinds, &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(&mut to)).ok()?;
        vc.VideoProcessorSetStreamAutoProcessingMode(&vp, 0, false); vc.VideoProcessorSetStreamFrameFormat(&vp, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE); vc.VideoProcessorSetStreamSourceRect(&vp, 0, true, Some(&self.from));
        vc.VideoProcessorSetStreamColorSpace(&vp, 0, &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: (self.hd as u32) << 2 | if self.full { 2 } else { 1 } << 4 }); vc.VideoProcessorSetOutputColorSpace(&vp, &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 0 }); // (what the frames are; out: 0..255 RGB)
        self.turn = Some(Turn { vd, vc, kinds, vp, to: to?, id: c.id });
    }
    let x = self.turn.as_ref()?; let mut view = None; let mut d = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() }; d.Anonymous.Texture2D.ArraySlice = sub;
    x.vd.CreateVideoProcessorInputView(t, &x.kinds, &d, Some(&mut view)).ok()?;
    let mut s = D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: std::mem::ManuallyDrop::new(view), ..Default::default() }; let done = x.vc.VideoProcessorBlt(&x.vp, &x.to, 0, std::slice::from_ref(&s)); std::mem::ManuallyDrop::drop(&mut s.pInputSurface); done.ok()
} }
// the graphics card, for decoding: a Direct3D 11 device handed to Media Foundation. The windows' own (`on`) only for `Raw`: that way nothing but decoding and copying is done on it. Windows' converter, and
// frames copied out to memory, would hold the windows' drawing up: those get one of their own
unsafe fn card_for_decoding(on: Option<windows::Win32::Graphics::Direct3D11::ID3D11Device>) -> Option<windows::Win32::Graphics::Direct3D11::ID3D11Device> {
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    #[cfg(test)] if on.is_none() && std::env::var("DUSKSCAPE_WARP").is_ok_and(|v| v != "windows") { return None; } // (a test: no card for videos either; "windows": only the windows go without)
    let mut dev = on;
    if dev.is_none() { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, windows::Win32::Foundation::HMODULE::default(), D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, None, D3D11_SDK_VERSION, Some(&mut dev), None, None).ok()?; }
    let dev: ID3D11Device = dev?;
    if let Ok(m) = dev.cast::<ID3D11Multithread>() { let _ = m.SetMultithreadProtected(true); }
    Some(dev)
}
unsafe fn gpu(on: Option<windows::Win32::Graphics::Direct3D11::ID3D11Device>) -> Option<IMFDXGIDeviceManager> { // (the same handed to Media Foundation)
    let dev = card_for_decoding(on)?; let (mut token, mut mgr) = (0u32, None);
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

// ---------- a video's frame kept on the graphics card ----------
// The decoder works on the windows' connection to the graphics card (gfx.rs `for_video`). Its frames are copied, on the card, into one picture and drawn from there; a window
// holds the connection while it draws from it (gfx.rs `Lock`), so no half-changed frame is ever seen. With a connection of its own (`gpu`) the windows' opens the picture too, and it has a lock, held only while it is filled or drawn from, for the same. (Through memory each frame was copied down, over and up
// again, 8 MB each time at 1920x1080, and two stayed in RAM. Only one: a picture two connections have open counts twice in the graphics memory Windows shows.)
// space: the frame is kept as it was decoded, NV12 (3 MB, not 8), and Direct2D works out its colours as it draws, read like this (DXGI_COLOR_SPACE_TYPE); 0: an RGB picture.
// Only a frame already as big as it is shown: a bigger one is made smaller on its way in, by `Raw::into`
static NO_YUV: AtomicBool = AtomicBool::new(false); // (this graphics card can't draw those)
struct OnCard { space: i32, id: u64, w: u32, h: u32, format: DXGI_FORMAT, pic: windows::Win32::Graphics::Direct3D11::ID3D11Texture2D, key: Option<IDXGIKeyedMutex>, end: usize } // (key: its lock; None: on the windows' connection, whose own does. end: how another one opens it)
pub unsafe fn lock(m: &IDXGIKeyedMutex) -> i32 { (Interface::vtable(m).AcquireSync)(m.as_raw(), 0, 100).0 } // 0: held; 0x102: waited too long // (asked by hand: "waited too long" counts as fine in the ready-made call)
unsafe fn keep_on_card(s: &IMFSample, w: u32, h: u32, card: &mut Option<OnCard>, raw: Option<&mut Raw>, yuv: bool) -> Option<bool> { // (Some(false): the picture was in use a moment too long, only this frame is lost)
    use windows::Win32::Graphics::Direct3D11::*;
    if s.GetBufferCount().ok()? != 1 { return None; }
    let b: IMFDXGIBuffer = s.GetBufferByIndex(0).ok()?.cast().ok()?; let (mut t, mut d) = (None::<ID3D11Texture2D>, D3D11_TEXTURE2D_DESC::default());
    b.GetResource(&ID3D11Texture2D::IID, &mut t as *mut _ as _).ok()?; let (t, sub) = (t?, b.GetSubresourceIndex().ok()?); t.GetDesc(&mut d);
    if let Some(r) = &raw { if d.Format != DXGI_FORMAT_NV12 || (d.Width as i32) < r.from.right || (d.Height as i32) < r.from.bottom || s.GetUINT32(&MFSampleExtension_Interlaced).is_ok_and(|v| v != 0) { return None; } /* (interlaced: Windows' converter smooths its lines) */ if !yuv { d.Format = DXGI_FORMAT_B8G8R8X8_UNORM; } }
    else if d.Width < w || d.Height < h || !matches!(d.Format, DXGI_FORMAT_B8G8R8X8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM) { return None; }
    let mut raw = raw; let ours = raw.as_ref().is_some_and(|r| r.ours.is_some()); let mut space = 0; if let Some(r) = raw.as_mut().filter(|r| yuv && (r.from.right, r.from.bottom) == (w as i32, h as i32)) { r.turn = None; space = match (r.hd, r.full) { (true, false) => 8, (true, true) => 9, (false, false) => 6, _ => 7 }; } else if raw.is_some() { d.Format = DXGI_FORMAT_B8G8R8X8_UNORM; }
    let dev = t.GetDevice().ok()?;
    if card.as_ref().map_or(true, |c| (c.w, c.h, c.format, c.space) != (w, h, d.Format, space)) {
        let of = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: d.Format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | if space == 0 { D3D11_BIND_RENDER_TARGET.0 } else { 0 }) as u32, CPUAccessFlags: 0, MiscFlags: if ours { D3D11_RESOURCE_MISC_SHARED } else { D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX }.0 as u32 };
        let mut pic = None; if dev.CreateTexture2D(&of, None, Some(&mut pic)).is_err() && space != 0 { NO_YUV.store(true, Relaxed); return Some(false); } let pic: ID3D11Texture2D = pic?; // (the next frame the other way)
        *card = Some(OnCard { space, id: FRAMES.fetch_add(1, Relaxed) + 1, w, h, format: d.Format, key: if ours { None } else { Some(pic.cast().ok()?) }, end: pic.cast::<IDXGIResource>().ok()?.GetSharedHandle().ok()?.0 as usize, pic });
    }
    let c = card.as_ref()?; match c.key.as_ref().map_or(0, |k| lock(k)) { 0 => {} 0x102 if raw.is_some() => return Some(false), _ => return None }
    if let Some(r) = raw.filter(|_| space == 0) { let done = r.into(&t, sub, c); if let Some(k) = &c.key { let _ = k.ReleaseSync(0); } return done.map(|_| true); }
    dev.GetImmediateContext().ok()?.CopySubresourceRegion(&c.pic, 0, 0, 0, 0, &t, sub, Some(&D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 }));
    c.key.as_ref().map_or(Ok(()), |k| k.ReleaseSync(0)).ok().map(|_| true)
}
// a video and its copy (ncopy.rs) look the same as they would be shown here: of the first 48 frames every eighth has under 1 in 1000 pixels off by 16 of 255 or more
// (not the 8 rows at the top and bottom: HEVC has a black edge there, softer in the copy, and the screen never shows it)
pub unsafe fn same(a: &str, b: &str, w: u32, h: u32) -> bool {
    let go = |p: &str| { let want = (p.to_string(), w, h, 0); open(&want, true).or_else(|| open(&want, false)) }; let (Some(a), Some(b)) = (go(a), go(b)) else { return false }; let (mut x, mut y, mut n) = (vec![], vec![], 0);
    let next = |r: &Reader, out: Option<&mut Vec<u8>>| loop { let (mut fl, mut s) = (0u32, None::<IMFSample>); if r.r.ReadSample(VIDEO, 0, None, Some(&mut fl), None, Some(&mut s)).is_err() || fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { return None; } if let Some(s) = s { return Some(out.map_or(true, |o| copy_out(&s, r.w, r.h, o))); } };
    for i in 0..48 { let look = i % 8 == 0;
        match (next(&a, look.then_some(&mut x)), next(&b, look.then_some(&mut y))) { (None, None) => break, (Some(true), Some(true)) => {} _ => return false }
        if look { n += 1; if (a.w, a.h) != (b.w, b.h) || { let edge = a.w as usize * 4 * 8; x[edge..].chunks_exact(4).zip(y[edge..].chunks_exact(4)).take((a.w * (a.h - 16)) as usize).filter(|(p, q)| (0..3).any(|c| p[c].abs_diff(q[c]) >= 16)).count() * 1000 > (a.w * a.h) as usize } { return false; } } }
    n > 0
}

// ---------- the background carried on behind the taskbar ----------
// The taskbar is a window of its own with a drawing surface of its own, which can't show pictures of another's. So the screen above it draws its
// background as tall as the whole monitor, keeps the lowest rows of what it drew, and the taskbar draws those: nothing is decoded or worked out twice.
// the lowest rows of a picture of w x `of` pixels: from row y0 down
// (or, with the taskbar on another side, the rows or columns there: `band`)
pub struct Cut { w: u32, of: u32, at: Band, px: Vec<u8>, solid: bool, rings: Option<crate::nrings::Consts>, one: Option<Rc<One>> } // (solid: a frame with nothing see-through; its fourth byte means nothing. rings: no pixels but how to draw them again, on the graphics card. one: none either, the video's frame that is on the graphics card, drawn from there)
pub type Band = (u32, u32, u32, u32); // left, top, width, height
// the part of a w x h picture next to the taskbar: from `from` of the way there to its edge
fn band(w: u32, h: u32, from: f32) -> Band {
    let (x, y) = (((w as f32 * from) as u32).min(w.saturating_sub(1)), ((h as f32 * from) as u32).min(h.saturating_sub(1)));
    match crate::edge() { 1 => (0, 0, w, h - y), 2 => (0, 0, w - x, h), 3 => (x, 0, w - x, h), _ => (0, y, w, h - y) }
}
// ...from where, for the music rings and the ink, which the taskbar draws again: just past its own thickness, at `k` screen pixels to one of its own (a background that zooms or moves, or Windows' own strip, which may be thicker: the last fifth)
pub fn from_bar(s: &J, px: (u32, u32), k: f32) -> f32 {
    if on(s, "wallMotion") || matches!(s.get("wallBeat").str(), "zoom" | "both") || crate::edge() == 0 && crate::bar_size() == 0 { return 0.8; }
    (1.0 - (crate::thick() as f32 * k + 8.0) / if crate::edge() > 1 { px.0 } else { px.1 }.max(1) as f32).max(0.8)
}
impl Cut { pub fn of(px: &[u8], pitch: usize, w: u32, h: u32, from: f32) -> Cut {
    let at = band(w, h, from); let (x, row) = (at.0 as usize * 4, at.2 as usize * 4);
    let mut out = Vec::with_capacity(row * at.3 as usize);
    for y in at.1 as usize..(at.1 + at.3) as usize { out.extend_from_slice(&px[y * pitch + x..y * pitch + x + row]); }
    Cut { w, of: h, at, px: out, solid: true, rings: None, one: None }
}
// (from an even row: the graphics card compares neighbouring pixels in twos, and the taskbar must pair the same ones)
// (`was`: the frame before's, handed on when nothing in it changed: the taskbar then has nothing to draw)
pub fn rings(was: Option<Rc<Cut>>, c: crate::nrings::Consts, w: u32, h: u32, from: f32) -> Rc<Cut> { let (x, y, bw, bh) = band(w, h, from); let at = (x & !1, y & !1, bw + (x & 1), bh + (y & 1));
    was.filter(|o| (o.w, o.of, o.at) == (w, h, at) && o.rings.is_some_and(|r| r.bytes() == c.bytes())).unwrap_or_else(|| Rc::new(Cut { w, of: h, at, px: vec![], solid: true, rings: Some(c), one: None })) } }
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
    if o == "none" || !s.get("extras").has_str("taskbar") || crate::nbar::see_through(s) { return false; } // (a bar that hides shows what is really behind it)
    let own = o == "own";
    let plays = video(s, other).is_some() || on(s, if own { "slideDir2" } else { "slideDir" });
    let still = rings || !plays && (sky(s, other) || Wall::wanted(s, other).is_some() || !own && !s.get("wallLayers").arr().is_empty());
    let glass = |k: &str| matches!(s.get(k).str(), "clear" | "blur" | "frost" | "glass"); // (barSearch: its look while the search is open)
    still && s.get("barLook").str().is_empty() || (glass("barLook") || glass("barSearch")) && (still || plays)
}
static FRAMES: AtomicU64 = AtomicU64::new(0);
// a number that changes with each new picture of its background a screen draws (0: none kept)
pub fn shown(monitor: usize) -> u64 { SHOWN.with(|m| m.borrow().get(&monitor).map_or(0, |s| s.n)) }
// a video's picture there belongs to a graphics connection that is gone; a still one is made again from memory
pub fn forget_video_shown() { SHOWN.with(|m| m.borrow_mut().retain(|_, s| !s.parts.iter().any(|p| p.0.one.is_some()))); }
pub fn forget_shown() { SHOWN.with(|m| m.borrow_mut().clear()); } // (the monitors changed: one that is gone keeps nothing, the others fill it again as they draw)
#[derive(Default)]
pub struct Under { bits: Vec<(Rc<Cut>, Shot)>, rings: Option<crate::nrings::Gpu>, stars: Option<ID2D1Bitmap>, pub seen: u64 } // the taskbar's own copies, and the frame they are of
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
                let fits = self.bits.get(i).is_some_and(|b| b.0.one.is_none() && (b.0.at.2, b.0.at.3) == (c.at.2, c.at.3) && b.0.solid == c.solid);
                if let Some(o) = &c.one { if i < self.bits.len() { self.bits[i] = (c.clone(), o.bmp.clone()); } else { self.bits.push((c.clone(), o.bmp.clone())); } }
                else if let Some(r) = &c.rings {
                    let Some(b) = crate::nrings::rows(&mut self.rings, rt, r, c.at) else { self.bits.truncate(i); break };
                    if i < self.bits.len() { self.bits[i] = (c.clone(), Shot::Pic(b)); } else { self.bits.push((c.clone(), Shot::Pic(b))); }
                }
                else if fits && matches!(&self.bits[i].1, Shot::Pic(b) if unsafe { b.CopyFromMemory(None, c.px.as_ptr() as _, c.at.2 * 4) }.is_ok()) { self.bits[i].0 = c.clone(); }
                else {
                    let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: if c.solid { D2D1_ALPHA_MODE_IGNORE } else { D2D1_ALPHA_MODE_PREMULTIPLIED } }, dpiX: 96.0, dpiY: 96.0 };
                    let Ok(b) = (unsafe { rt.CreateBitmap(D2D_SIZE_U { width: c.at.2, height: c.at.3 }, Some(c.px.as_ptr() as _), c.at.2 * 4, &props) }) else { self.bits.truncate(i); break };
                    if i < self.bits.len() { self.bits[i] = (c.clone(), Shot::Pic(b)); } else { self.bits.push((c.clone(), Shot::Pic(b))); }
                }
            }
            shift(*sc, *dx, *dy);
            let (zx, zy) = ((to.right - to.left) / c.w as f32, (to.bottom - to.top) / c.of as f32);
            let r = rect(to.left + c.at.0 as f32 * zx, to.top + c.at.1 as f32 * zy, c.at.2 as f32 * zx, c.at.3 as f32 * zy);
            let mode = if i == 0 && c.rings.is_none() && s.get("wallFit").str() == "pixel" && (video(s, other).is_some() || Wall::wanted(s, other).is_some()) { D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }; // (pixel art: as hard-edged as above it)
            let b = &self.bits[i].1; if let Some(o) = &c.one { let from = rect(c.at.0 as f32, c.at.1 as f32, c.at.2 as f32, c.at.3 as f32); o.drawn(rt, || b.draw(rt, &r, mode, &from)); } else if let Shot::Pic(b) = b { unsafe { rt.DrawBitmap(b, Some(&r), 1.0, mode, None); } } // (one: the whole frame is there, only the bar's part of it)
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
// (lock: the bitmap is a video's picture on the graphics card, which the player fills)
// A picture, or a video's frame as it was decoded (and the graphics connection it belongs to)
#[derive(Clone)] enum Shot { Pic(ID2D1Bitmap), Yuv(ID2D1ImageSource, ID2D1Device) }
static WHOLE: AtomicBool = AtomicBool::new(false); // (a test: a video drawn whole, as it was)
impl Shot { fn draw(&self, rt: &ID2D1RenderTarget, to: &D2D_RECT_F, mode: D2D1_BITMAP_INTERPOLATION_MODE, from: &D2D_RECT_F) { unsafe { match self {
    Shot::Pic(b) => rt.DrawBitmap(b, Some(to), 1.0, mode, Some(from)),
    Shot::Yuv(b, _) => { let Ok(dc) = rt.cast::<ID2D1DeviceContext>() else { return }; let (x, y) = ((to.right - to.left) / (from.right - from.left), (to.bottom - to.top) / (from.bottom - from.top)); // (drawn whole, cut off at `to`: a part of it alone got soft edges)
        let mut was = gfx::Matrix3x2::identity(); rt.GetTransform(&mut was); rt.PushAxisAlignedClip(to, D2D1_ANTIALIAS_MODE_ALIASED); let (dx, dy) = (to.left - from.left * x, to.top - from.top * y);
        rt.SetTransform(&gfx::Matrix3x2 { M11: x * was.M11, M12: 0.0, M21: 0.0, M22: y * was.M22, M31: dx * was.M11 + was.M31, M32: dy * was.M22 + was.M32 });
        // Moved by part of a pixel (a 1920x1080 video on a main screen, 1079 high), Direct2D works through a picture of its own: 1024x1024, 4 MB of graphics memory, or 512x512, 1 MB, for a part no bigger than that. So such a frame is drawn in parts,
        // 12 for 1920x1080 (0.1 ms more), every pixel just the same: "a_video_drawn_in_parts_is_the_same". Not one resized, or on a scaled screen: there some pixels rounded the other way
        let (z, (mut dpi, mut dpy), mut now) = (rt.GetPixelSize(), (0.0, 0.0), gfx::Matrix3x2::identity()); rt.GetDpi(&mut dpi, &mut dpy); rt.GetTransform(&mut now); let draw = || dc.DrawImage(b, None, None, D2D1_INTERPOLATION_MODE(mode.0), D2D1_COMPOSITE_MODE_SOURCE_OVER);
        if dpi == 96.0 && (now.M11, now.M22) == (1.0, 1.0) && (now.M31.fract(), now.M32.fract()) != (0.0, 0.0) && mode == D2D1_BITMAP_INTERPOLATION_MODE_LINEAR && !(cfg!(test) && WHOLE.load(Relaxed)) {
            for (px, py) in (0..z.height).step_by(512).flat_map(|y| (0..z.width).step_by(512).map(move |x| (x as f32, y as f32))) { rt.SetTransform(&gfx::Matrix3x2::identity()); rt.PushAxisAlignedClip(&rect(px, py, 512.0, 512.0), D2D1_ANTIALIAS_MODE_ALIASED); rt.SetTransform(&now); draw(); rt.PopAxisAlignedClip(); }
        } else { draw(); }
        rt.SetTransform(&was); rt.PopAxisAlignedClip(); }
} } } }
struct One { key: String, bmp: Shot, seq: std::cell::Cell<u64>, lock: Option<gfx::Lock> }
impl One { fn drawn(&self, rt: &ID2D1RenderTarget, f: impl FnOnce()) { // (sent to the graphics card before the lock is let go: Direct2D only collects what it is told to draw)
    let Some(m) = &self.lock else { return f() }; if unsafe { m.hold() } { f(); unsafe { let _ = rt.Flush(None, None); m.let_go(); } }
} }
thread_local! { static LEFT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; } // (the last background left for the other screen, `Wall::alike`)
thread_local! { static ONES: RefCell<Vec<Weak<One>>> = const { RefCell::new(vec![]) }; }
fn one(rt: &ID2D1RenderTarget, key: String, make: impl FnOnce() -> Option<ID2D1Bitmap>) -> Option<(ID2D1Bitmap, Rc<One>)> { one_of(rt, key, || make().map(|b| (Shot::Pic(b), None))).and_then(|(b, x)| if let Shot::Pic(b) = b { Some((b, x)) } else { None }) }
fn one_of(rt: &ID2D1RenderTarget, key: String, make: impl FnOnce() -> Option<(Shot, Option<gfx::Lock>)>) -> Option<(Shot, Rc<One>)> {
    let had = ONES.with(|o| { let mut o = o.borrow_mut(); o.retain(|w| w.strong_count() > 0); o.iter().filter_map(Weak::upgrade).find(|x| x.key == key) });
    if let Some(x) = had { match &x.bmp {
        Shot::Pic(p) => { let mut b = None; if unsafe { rt.CreateSharedBitmap(&ID2D1Bitmap::IID, p.as_raw() as *mut _, None, &mut b) }.is_ok() { if let Some(b) = b { return Some((Shot::Pic(b), x)); } } }
        Shot::Yuv(_, d) => if rt.cast::<ID2D1DeviceContext>().ok().and_then(|c| unsafe { c.GetDevice() }.ok()).is_some_and(|c| c == *d) { return Some((x.bmp.clone(), x)); } } } // (refused, as on another graphics card: a copy of its own)
    let (bmp, lock) = make()?; let x = Rc::new(One { key, bmp: bmp.clone(), seq: Default::default(), lock });
    ONES.with(|o| o.borrow_mut().push(Rc::downgrade(&x))); Some((bmp, x))
}
#[derive(Default)]
pub struct Wall {
    key: String, bytes: Vec<u8>, pic: Option<(ID2D1Bitmap, Rc<One>)>, // the picture (or slide) now: its name, its file, made at the screen's size
    vid: Option<(Shot, u64, u32, u32, Rc<One>)>, // the video's frame as last copied: the bitmap, the frame's number, its size, the copy the monitors share
    tilt: (f32, f32), beat: f32, drawn: Option<Instant>, monitor: usize, due: u64, hour: u16, // (monitor: the one it was last drawn on; due: when what moves may be drawn again, us())
    fit: String, // the wallFit the picture was made for (Fill: cropped to the screen; the others: whole)
    pub rings: crate::nrings::Rings, // the music rings (wallRings), instead of the picture or video; or the circle of bars on top of it
    handed: bool, sized: (f32, f32, (u32, u32), bool), // (handed: this frame's background came finished from another window, `ready`; sized: how big `under` drew it, and for another monitor or not)
    rain: crate::nrain::Rain, // the rain on the glass (wallDust "rain")
    pub plain: bool, // no letters here now (the Music page, wallAsciiMusic)
    pub hidden: bool, // the Music page's cover lies over all of it, set before each frame (`hide`): the video stops on the frame it shows, nothing under the cover asks to be drawn, nor is drawn
    ascii: crate::nascii::Ascii, // the background in letters (wallAscii)
    pub ink: crate::nink::Ink, // the moving ink (wallInk), instead of the picture or video too
    glow: crate::nglow::Glow, // the live wallpaper (wallLive), the same way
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
fn period(s: &J, monitor: usize) -> Duration {
    let one = match HZ[monitor.min(SCREENS - 1)].load(Relaxed) { 0 => crate::anim::frame(), hz => Duration::from_micros(1_000_000 / hz) };
    match s.get("wallFps").str() { "max" => one, f => Duration::from_micros(1_000_000 / f.parse::<u64>().unwrap_or(30).max(1)).max(one) } // (never more than that monitor shows: the others would be drawn for nothing)
}
// when the next frame may come: a little late counts from when this one should have been, or each wake's delay added up to fewer frames than asked for; really late, or early, from now (never two in a row to catch up)
fn next_due(was: u64, now: u64, gap: u64) -> u64 { if was <= now && now - was < gap / 2 { was + gap } else { now + gap } }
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
    fn paced(&self, s: &J, other: bool) -> bool { !self.hidden && video(s, other).is_some_and(|v| !(self.vid.is_some() && SLOTS[v.1].single.load(Relaxed))) }
    // `covered`: the Music page's cover is drawn over the whole background. Only once there is something of it to show again on the way out (this very video's frame, not one of the video before it), and not while the taskbar shows the background
    // (its place is locked while the video is being opened or wound on: not hidden then, rather than wait for it)
    pub fn hide(&mut self, s: &J, covered: bool) { self.hidden = covered && !bar_sees(s, false) && match video(s, false) {
        Some((path, slot)) => self.vid.is_some() && SLOTS[slot].at.try_lock().is_ok_and(|a| a.0 == path && a.1 > 0),
        None => self.pic.is_some() || self.layers.iter().any(|l| l.2.is_some()) }; }
    // something moves on this screen now. Drift, Mouse and the beat's Zoom need a background to move; the specks and the beat's glow don't
    fn moves(&self, s: &J, other: bool, beat: bool, mouse: bool) -> bool {
        if self.hidden { return crate::nrain::on(s); } // (the rain alone runs over the cover)
        let some = || crate::nrings::ground(s, other) || video(s, other).is_some() || Self::wanted(s, other).is_some() || !self.layers.is_empty();
        drifts(s) || crate::nink::on(s, other) || crate::nglow::on(s, other) || beat && s.get("wallBeat").str() != "zoom" || (beat || match s.get("wallMotion").str() { "drift" => true, "mouse" => mouse, _ => false }) && some()
    }
    // every tick: ask for a new picture or slide when it changes; true = draw again now (something moves, or the hour changed)
    pub fn tick(&mut self, s: &J, other: bool, proxy: &EventLoopProxy<Msg>, id: usize, hwnd: isize) -> bool {
        if *s == J::Null { return false; }
        let mut redraw = false;
        match Self::wanted(s, other) {
            Some((k, path)) if k != self.key => { self.key = k.clone(); net::ask(proxy, id, &k, path, false, 0); }
            None if !self.key.is_empty() => { *self = Wall { vid: self.vid.take(), rings: std::mem::take(&mut self.rings), ink: std::mem::take(&mut self.ink), glow: std::mem::take(&mut self.glow), ..Default::default() }; redraw = true; }
            _ => {}
        }
        // the parallax layers (not on another monitor with its own background or none): asked when the list changes
        let want: Vec<&str> = if other && s.get("wallOther").str() != "" { vec![] } else { s.get("wallLayers").arr().iter().map(|f| f.str()).take(4).collect() };
        if want.join("|") != self.layers_key {
            self.layers_key = want.join("|"); redraw = true;
            self.layers = want.iter().map(|f| self.layers.iter().position(|l| l.0 == *f).map_or_else(|| (f.to_string(), vec![], None, None), |i| self.layers[i].clone())).collect();
            for l in self.layers.iter().filter(|l| l.1.is_empty()) { net::ask(proxy, id, &format!("wall/L:{}", l.0), format!("/decor/{}", l.0), false, 0); }
        }
        if !other { for (i, l) in LOOPS.iter().enumerate() { let mut l = l.lock().unwrap(); if !shows(s, false, i) && !shows(s, true, i) { *l = None; crate::ncopy::stop(i, ""); } } } // (another background: the kept loop is let go)
        if s.get("beta").has_str("walltime") && local_hour() != self.hour { redraw = true; }
        let moving = !still(s) && self.moves(s, other, on(s, "wallBeat") && PLAYING.load(Relaxed), s.get("wallMotion").str() == "mouse" && self.tilt != tilt_goal(hwnd));
        let rings = crate::nrings::on(s, other);
        if rings && !still(s) && self.rings.moving(s, PLAYING.load(Relaxed)) && self.drawn.map_or(true, |t| t.elapsed() >= self.rings.period(PLAYING.load(Relaxed))) { redraw = true; }
        if self.vid.is_some() && video(s, other).is_none() { redraw = true; } // (the video ended or would not play: its last frame goes)
        if crate::nascii::moves(s) && !self.plain && !still(s) && self.drawn.map_or(true, |t| t.elapsed() >= crate::nascii::PERIOD) { redraw = true; }
        let video_on = !crate::nrings::ground(s, other) && self.paced(s, other) && !still(s);
        if moving && !video_on && us() >= self.due { redraw = true; } // (with a video, its frames pace the drawing)
        let wait = if moving && gif(s, other) { period(s, self.monitor) * 2 } else { Duration::from_millis(400) }; // (a GIF may bring few frames: what moves over it does not wait for them)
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
    // Nobody sees this window: what is made anew for every frame goes; the picture or video stays, reading that again takes long
    // (but not the picture shown until a video's first frame came: covered before that, a window kept it for as long as it stayed covered, 8 MB of graphics memory at 1920x1080. Uncovered, it shows the video, or reads the picture again)
    pub fn rest(&mut self, s: &J, other: bool) {
        if video(s, other).is_some() { (self.pic, self.pic_low) = (None, None); }
        self.rings.forget(); self.circle = None; self.ink.forget(); self.glow.forget(); self.rain = Default::default(); self.ascii = Default::default();
    }
    pub fn forget(&mut self) {
        for s in &SLOTS { s.refused.store(false, Relaxed); } // (refused by the old surface: the new one may take frames from the card)
        let mine: Vec<*const One> = self.pic.iter().map(|p| Rc::as_ptr(&p.1)).chain(self.vid.iter().filter(|v| matches!(v.0, Shot::Pic(_))).map(|v| Rc::as_ptr(&v.4))).collect(); ONES.with(|o| o.borrow_mut().retain(|w| !mine.contains(&w.as_ptr()))); // (its surface may be lost, and these with it: nobody takes them over. Another window's copy stays, or a window's first drawing would end the sharing. A frame kept as it was decoded belongs to the connection, not to a surface, and `one_of` checks that: opened a second time, its 3 MB stay in Windows' count of this program's graphics memory for good, though nothing holds them)
        self.rings.forget(); self.ink.forget(); self.glow.forget(); self.rain = Default::default(); self.ascii = Default::default(); self.circle = None; self.stars = None; self.pic = None; self.vid = None; for l in &mut self.layers { l.2 = None; } } // (a new drawing surface: bitmaps are made again)
    // Two screens that show the same video under letters or rain show the very same picture: the one drawn first leaves it, finished, in the other's frame (`rain`), and the other draws only what is on top of it. About half the graphics card's work for the background.
    // `plain`: nothing of the page's own is drawn between the background and the letters. True: it is there, so nothing under or over it may be drawn until `rain`
    pub fn ready(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, wet_h: f32, s: &J, px: (u32, u32), other: bool, plain: bool) -> bool {
        self.sized = (w, h, px, other); self.handed = plain && self.vid.is_some() && video(s, other).is_some_and(|v| { let n = SLOTS[v.1].frame.lock().unwrap().seq; self.alike(s, n, wet_h).is_some_and(|a| gfx::handed(rt, a)) }); self.handed
    }
    // all that says how this background looks, as one number (the second: how far down it rains); None: something in it is only this window's, or it is so light that drawing it again costs no more
    fn alike(&self, s: &J, seq: u64, wet_h: f32) -> Option<u64> {
        use std::hash::{Hash, Hasher}; let (w, h, px, other) = self.sized; let (v, slot) = video(s, other)?; let (letters, rain) = (crate::nascii::on(s), crate::nrain::on(s));
        if !(letters || rain) || self.hidden || self.plain && letters || still(s) || !rain && !s.get("wallDust").str().is_empty() || ["wallMotion", "wallBeat"].iter().any(|k| on(s, k)) || !self.layers.is_empty() || s.get("beta").has_str("walltime") || crate::nrings::on(s, other) || crate::nink::on(s, other) || crate::nglow::on(s, other) { return None; }
        let mut n = std::hash::DefaultHasher::new(); (v, slot, seq, px, [w, h, wet_h].map(f32::to_bits), crate::nascii::turn(s)).hash(&mut n); for k in ["wallDim", "wallFit", "wallSize", "wallAscii", "wallAsciiSize", "wallAsciiVivid", "wallDust"] { s.get(k).js().hash(&mut n); } Some(n.finish())
    }
    // Under everything: the picture or video, moved as chosen, darkened a little so what is on it stays readable.
    // True when something was drawn (the album's glow is then left out: the background you chose is the background).
    // h: the window's height, or the whole monitor's when the taskbar carries it on (`bar_sees`): then its lowest rows are kept for the bar on `monitor`
    pub fn under(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, s: &J, px: (u32, u32), other: bool, hwnd: isize, monitor: usize) -> bool {
        let bar = bar_sees(s, other); let seen = bar.then(crate::edge); // (and from which side)
        if seen != self.bar { self.bar = seen; self.pic = None; self.vid = None; (self.pic_low, self.vid_low) = (None, None); for l in &mut self.layers { l.2 = None; l.3 = None; } }
        let dt = self.drawn.map_or(0.0, |t| t.elapsed().as_secs_f32().min(0.2));
        self.drawn = Some(Instant::now()); let now = us(); self.monitor = monitor; self.hour = local_hour();
        // the beat: bass, risen at once, falling back over ~0.4s (only while music plays)
        if crate::nrain::on(s) { if self.handed { crate::nrain::same(monitor); } else { crate::nrain::step(monitor, PLAYING.load(Relaxed), still(s)); } }
        if !self.handed { crate::nascii::step(s, PLAYING.load(Relaxed), still(s)); }
        let held = still(s); // (on battery, as chosen: nothing moves, the video stops on the frame it shows)
        if !other { SPEED.store((s.get("wallSpeed").str().parse::<f32>().unwrap_or(1.0) * 100.0).round() as u64, Relaxed); } // (the main screen says: while its slider is dragged the others still have the old one)
        let beat_on = on(s, "wallBeat") && PLAYING.load(Relaxed) && !held;
        if beat_on { BEAT_AT.store(ms(), Relaxed); let sp = crate::media::spectrum(16); let b = sp.iter().take(3).fold(0.0f32, |a, v| a.max(*v)); self.beat = if b > self.beat { b } else { (self.beat - dt * 2.5).max(b) }; } else { self.beat = 0.0; }
        // how it moves: a scale about the middle and a shift
        let t = secs();
        let goal = if s.get("wallMotion").str() == "mouse" { tilt_goal(hwnd) } else { self.tilt }; // (Windows is asked only when it is used)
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
        let ink = crate::nink::on(s, other); if !ink { self.ink = Default::default(); } let live = crate::nglow::on(s, other); if !live { self.glow = Default::default(); }
        let step = if held { 0.0 } else { dt }; let straight = live && !ink && !held && sc == 1.0 && was == gfx::Matrix3x2::identity() && self.glow.straight(rt, s, px, step, playing, bar); // (nothing moved or zoomed: straight into the frame. Standing still on battery its picture is kept, not worked out again for each redraw)
        let rings = if ink { self.ink.frame(rt, s, px, step, playing, bar) } else if live && !straight { self.glow.frame(rt, s, px, step, playing, bar) } else { rings }; let made = straight || rings.is_some(); let low = if ink { &self.ink.low } else if live { &self.glow.low } else { &self.rings.low };
        let vid = if made { None } else { video(s, other) };
        let paced = vid.is_some() && self.paced(s, other); // (a video: its frames pace the drawing, `tick`)
        let slow = paced && gif(s, other);
        let black = !made && !fills(fit) && (vid.is_some() || !self.bytes.is_empty()); if black { gfx::fill(rt, all, 0.0, rgba(0, 0, 0, 1.0)); } // (the bars round a whole picture: black, as Windows does)
        let mut parts = vec![]; let mut keep = |c: &Option<Rc<Cut>>, to: D2D_RECT_F, m: (f32, f32, f32)| if let (true, Some(c)) = (bar, c) { parts.push((c.clone(), to, m)); };
        let drew = if made { self.vid = None; if let Some(b) = &rings { gfx::draw(rt, b, all, 1.0); } keep(low, all, (sc, dx, dy)); true } else if let Some((path, slot)) = vid {
            let part = match s.get("wallSize").str() { "half" => 2, "quarter" => 1, _ => 4 }; // (full under the letters too: they take colour and edges from every pixel, and at half size faces went soft and flickered a third more) // (from the setting: worked out from the width, two monitors could differ and open it again and again)
            let (vw, vh) = (px.0 * part / 4, px.1 * part / 4);
            if !(held || self.hidden) || self.vid.is_none() { want(slot, &path, vw, vh, fps(s), part, !other); } // (paused with no frame yet, as when duskscape. starts on battery: one is fetched to stand still on)
            self.frame(rt, slot, px);
            let vk = k * vw as f32 / px.0.max(1) as f32; // (a smaller video size: its pixels stand for bigger ones on screen)
            if let Some((b, _, bw, bh, x)) = &self.vid { if !self.handed && !self.hidden { x.drawn(rt, || place(rt, b, *bw as f32, *bh as f32, all, fit, vk)); } keep(&self.vid_low, lands(*bw as f32, *bh as f32, all, fit, vk), (sc, dx, dy)); true } else { let d = self.picture(rt, px, all, k); if let Some(to) = d { keep(&self.pic_low, to, (sc, dx, dy)); } d.is_some() }
        } else { self.vid = None; let d = self.picture(rt, px, all, k); if let Some(to) = d { keep(&self.pic_low, to, (sc, dx, dy)); } d.is_some() };
        // parallax: each layer over the last, moved further the nearer it is (with Motion off, all still and lined up)
        let sky = sky(s, other); let mut drew = drew || sky;
        for (i, l) in self.layers.iter_mut().enumerate() {
            if l.2.is_none() && !l.1.is_empty() { let p = gfx::decode_cover(&l.1, px.0, px.1); l.3 = p.as_ref().filter(|_| bar).map(|p| Rc::new(Cut { solid: false, ..Cut::of(&p.px, p.w as usize * 4, p.w, p.h, 0.7) })); l.2 = p.and_then(|p| gfx::bitmap(rt, &p, k)); } // (moved further than the picture: more of its rows can reach the taskbar)
            let Some(b) = &l.2 else { continue };
            let m = 1.0 + 0.7 * (i + 1) as f32;
            let (ls, lx, ly) = (1.0 + (sc - 1.0) * m, dx * m, dy * m);
            unsafe { rt.SetTransform(&gfx::Matrix3x2 { M11: ls, M12: 0.0, M21: 0.0, M22: ls, M31: was.M31 + w / 2.0 * (1.0 - ls) + lx, M32: was.M32 + h / 2.0 * (1.0 - ls) + ly }); }
            if !self.hidden { gfx::draw(rt, b, all, 1.0); } drew = true; keep(&l.3, all, (ls, lx, ly));
        }
        unsafe { rt.SetTransform(&was); }
        SHOWN.with(|m| { let mut m = m.borrow_mut(); if bar {
            let same = |o: &&Shown| !drifts(s) && (o.h, o.sky, o.black, o.beat) == (h, sky, black, self.beat) && o.parts.len() == parts.len() && o.parts.iter().zip(&parts).all(|(a, b)| Rc::ptr_eq(&a.0, &b.0) && a.1 == b.1 && a.2 == b.2); // (a still background: the screen drawn again for something on it must not draw the taskbar again each time)
            let n = m.get(&monitor).filter(same).map_or_else(|| FRAMES.fetch_add(1, Relaxed) + 1, |o| o.n); m.insert(monitor, Shown { n, h, sky, black, beat: self.beat, parts }); } else { m.remove(&monitor); } });
        if made || self.vid.is_some() { (self.pic, self.pic_low) = (None, None); } // (a video, the rings or the ink cover all of the picture chosen before: 8 MB on the graphics card nobody sees. Its file is kept, made again when they are switched off)
        if drew && !self.hidden { gfx::fill(rt, all, 0.0, rgba(0, 0, 0, s.get("wallDim").num() as f32 / 100.0)); } // (Settings > Background > Darkness, 38% unless changed)
        let moving = !held && self.moves(s, other, beat_on, self.tilt != goal);
        let moving = moving && (!paced || slow) || ringing; let flick = !moving && (!paced || slow) && crate::nascii::moves(s) && !self.plain && !held; // (letters that swap over something still: about eight frames a second do)
        let next = if ringing { self.rings.period(playing) } else if flick { crate::nascii::PERIOD } else if slow { period(s, monitor) * 2 } else { period(s, monitor) }.as_micros() as u64;
        if ringing { PACE.store(ms() << 4 | self.rings.pace(playing).min(15) as u64, Relaxed); }
        self.due = if ringing || flick || slow { now + next + 1 } else { next_due(self.due, now, next) }; // (those three: `tick` counts their time from this drawing)
        let i = monitor.min(SCREENS - 1); FLICK[i].store(flick, Relaxed); DUE[i].store(if moving || flick { self.due } else { 0 }, Relaxed);
        drew
    }
    // Over the background (under everything else): the beat's glow, the drifting specks, the time of day's tint; the stars
    pub fn over(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, s: &J) {
        over(rt, w, h, s, self.beat); stars(rt, &mut self.stars, w, h, s);
    }
    // the letters it is all drawn in, then the rain, over everything that is background (the Music page's big cover too)
    pub fn rain(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, s: &J, plain: bool) {
        if std::mem::take(&mut self.handed) { return; }
        let mut room = None; if crate::nascii::on(s) && !self.plain { self.ascii.draw(rt, rect(0.0, 0.0, w, h), (0.0, 0.0), s, 1.0, &mut room); } else { self.ascii = Default::default(); }
        if crate::nrain::on(s) { self.rain.draw(rt, rect(0.0, 0.0, w, h), (0.0, 0.0), (w, h), crate::nrain::now(), &mut room); } else { self.rain = Default::default(); } // (off: its program let go)
        if let Some(a) = self.vid.as_ref().filter(|_| plain).and_then(|v| self.alike(s, v.1, h)) { if LEFT.replace(a) != a { gfx::hand(rt, a); } } // (once for each of the video's frames: a window drawn again for something on it has nothing new for the other)
    }
    // ...and over those (and the Music page's cover colours): the circle of bars, never darkened or moved with the background
    pub fn front(&self, rt: &ID2D1RenderTarget, w: f32, h: f32) { if let Some(b) = &self.circle { gfx::draw(rt, b, rect(0.0, 0.0, w, h), 1.0); } }
    // where the whole picture went (None: there is none)
    fn picture(&mut self, rt: &ID2D1RenderTarget, px: (u32, u32), all: D2D_RECT_F, k: f32) -> Option<D2D_RECT_F> {
        let bar = self.bar.is_some(); let low = |p: &gfx::Px| bar.then(|| Rc::new(Cut { solid: false, ..Cut::of(&p.px, p.w as usize * 4, p.w, p.h, low_from(p.w, p.h, px, &self.fit)) }));
        let name = |b: &[u8], fit: &str| { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); b.hash(&mut h); format!("pic {:x} {fit} {px:?} {k}", h.finish()) }; // (by its bytes: `key` already names the next one while that is on its way)
        if self.fit == "fill" {
            if self.pic.is_none() && !self.bytes.is_empty() { let read = || gfx::decode_cover(&self.bytes, px.0, px.1); let p = if bar { read() } else { None }; self.pic_low = p.as_ref().and_then(low); self.pic = one(rt, name(&self.bytes, &self.fit), || p.or_else(read).and_then(|p| gfx::bitmap(rt, &p, k))); }
            let b = &self.pic.as_ref()?.0; if !self.hidden { gfx::draw(rt, b, all, 1.0); } return Some(all);
        }
        // the whole picture, made no bigger than the screen (a huge photo would cost its full size in memory), one bitmap pixel = one DIP
        if self.pic.is_none() && !self.bytes.is_empty() {
            let at = if self.fit == "stretch" { Some(px) } else { gfx::size_of(&self.bytes).map(|(iw, ih)| { let (a, b) = (px.0 as f32 / iw as f32, px.1 as f32 / ih as f32); let sc = if self.fit == "pixel" { a.max(b).min(16384.0 / iw.max(ih) as f32) } else { a.min(b) }.min(1.0); /* (pixel art fills the screen: no smaller than that needs, or it is blown up again; 16384: the longest a graphics card takes) */ (((iw as f32 * sc).round() as u32).max(1), ((ih as f32 * sc).round() as u32).max(1)) }) };
            let read = || at.and_then(|a| gfx::decode(&self.bytes, Some(a), None)); let p = if bar { read() } else { None }; self.pic_low = p.as_ref().and_then(low); self.pic = one(rt, name(&self.bytes, &self.fit), || p.or_else(read).and_then(|p| gfx::bitmap(rt, &p, 1.0)));
        }
        let b = &self.pic.as_ref()?.0;
        let sz = unsafe { b.GetSize() };
        if !self.hidden { place(rt, &Shot::Pic(b.clone()), sz.width, sz.height, all, &self.fit, k); } Some(lands(sz.width, sz.height, all, &self.fit, k))
    }
    // the newest decoded frame into the bitmap the monitors share (one copy per new frame)
    fn frame(&mut self, rt: &ID2D1RenderTarget, slot: usize, px: (u32, u32)) {
        let f = SLOTS[slot].frame.lock().unwrap();
        SLOTS[slot].rgb.store(self.fit == "pixel", Relaxed);
        if let Some((id, pic, end, space)) = f.card.as_ref().map(|c| (c.0, &c.1, c.2, c.3)) { // (it is there already: opened once, then only the taskbar is told)
            let key = format!("card {id}"); if self.vid.as_ref().is_some_and(|v| v.4.key != key) { self.vid = None; }
            if self.vid.is_none() { self.vid = one_of(rt, key, || if space != 0 { gfx::shared_yuv(rt, pic, end, space).map(|(b, d, m)| (Shot::Yuv(b, d), m)) } else { gfx::shared(rt, pic, end).map(|(b, m)| (Shot::Pic(b), m)) }).map(|(b, x)| (b, 0, f.w, f.h, x)); }
            match self.vid.as_mut() { Some(v) if v.1 != f.seq => { v.1 = f.seq; let x = v.4.clone();
                self.vid_low = self.bar.map(|_| Rc::new(Cut { w: f.w, of: f.h, at: band(f.w, f.h, low_from(f.w, f.h, px, &self.fit)), px: vec![], solid: true, rings: None, one: Some(x) })); }
              None if gfx::left(rt) => {} // (only this frame: its new surface can)
              None if space != 0 && unsafe { pic.GetDevice() }.map_or(true, |d| gfx::for_video().map_or_else(|| unsafe { d.GetDeviceRemovedReason() }.is_err(), |v| v != d)) => {} // (a picture from the connection before: the player is moving over, and it says nothing about this card)
              None if space != 0 && gfx::ours(rt) => NO_YUV.store(true, Relaxed), None => SLOTS[slot].refused.store(true, Relaxed), _ => {} }
            return;
        }
        if f.w == 0 || f.px.len() < (f.w * f.h * 4) as usize { return; }
        let key = format!("vid {slot} {} {}", f.w, f.h); if self.vid.as_ref().is_some_and(|v| v.4.key != key) { self.vid = None; } // (the other video now: its frames must not go into the copy another monitor shows)
        if self.vid.as_ref().is_some_and(|v| v.1 == f.seq) { return; }
        if self.vid.is_none() {
            let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0 };
            self.vid = one(rt, key, || unsafe { rt.CreateBitmap(D2D_SIZE_U { width: f.w, height: f.h }, None, 0, &props) }.ok()).map(|(b, x)| (Shot::Pic(b), 0, f.w, f.h, x));
        }
        if let Some(v) = self.vid.as_mut() { if v.4.seq.get() == f.seq || matches!(&v.0, Shot::Pic(b) if unsafe { b.CopyFromMemory(None, f.px.as_ptr() as _, f.w * 4) }.is_ok()) { v.1 = f.seq; v.4.seq.set(f.seq); // (another monitor may have put this frame in already)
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
fn cover(rt: &ID2D1RenderTarget, b: &Shot, bw: f32, bh: f32, to: D2D_RECT_F, fit: &str) {
    let (tw, th) = (to.right - to.left, to.bottom - to.top);
    let (sw, sh) = if bw / bh > tw / th { (bh * tw / th, bh) } else { (bw, bw * th / tw) };
    let src = rect((bw - sw) / 2.0, (bh - sh) / 2.0, sw, sh);
    b.draw(rt, &to, if fit == "pixel" { D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }, &src);
}
// a frame of bw x bh bitmap units on `to` as Settings > Background > Fit says; k: screen pixels per bitmap unit's worth of DIP (Centre: shown at its own size)
fn place(rt: &ID2D1RenderTarget, b: &Shot, bw: f32, bh: f32, to: D2D_RECT_F, fit: &str, k: f32) {
    if fills(fit) { return cover(rt, b, bw, bh, to, fit); }
    b.draw(rt, &lands(bw, bh, to, fit, k), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, &rect(0.0, 0.0, bw, bh));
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
    // under the Music page's cover nothing of the background asks to be drawn but the rain; never with nothing of it yet to show again, or while the taskbar shows it
    #[test]
    fn the_cover_hides_what_moves() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let mut bmp = b"BM".to_vec(); for v in [58u32, 0, 54, 40, 1, 1] { bmp.extend(v.to_le_bytes()); } bmp.extend([1, 0, 32, 0]); for v in [0u32; 7] { bmp.extend(v.to_le_bytes()); }
        let (_t, rt) = gfx::offscreen(8, 8, 1.0).unwrap(); let mut w = Wall { bytes: bmp, ..Default::default() };
        let mut hid = |set: &str, covered: bool| { let s = J::parse(&format!(r#"{{"wallpaper":true,"wallMotion":"drift",{set}}}"#));
            unsafe { rt.BeginDraw(); } w.under(&rt, 8.0, 8.0, &s, (8, 8), false, 0, 70); unsafe { rt.EndDraw(None, None).unwrap(); }
            w.hide(&s, covered); (w.hidden, w.moves(&s, false, false, false)) };
        assert_eq!(hid(r#""x":1"#, false), (false, true)); assert_eq!(hid(r#""x":1"#, true), (true, false)); assert_eq!(hid(r#""wallDust":"snow""#, true), (true, false)); assert_eq!(hid(r#""wallDust":"rain""#, true), (true, true));
        assert_eq!(hid(r#""extras":["taskbar"],"barLook":"clear""#, true), (false, true)); let v = hid(r#""wallVideo":"none such.mp4""#, true); assert!(v == (false, true) || v == (true, false) && !SLOTS[0].bad.lock().unwrap().is_empty()); // (the player may already have given it up: then the picture shows)
        w = Wall::default(); w.hide(&J::parse("{}"), true); assert!(!w.hidden);
    }
    #[test]
    fn the_bar_carries_the_background_on() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let (w, h, bar) = (960u32, 540u32, 36u32); crate::SIZE_TEST.set(1); // (a Medium bar: the rings' part is only just thicker)
        // (a small picture made here: a BMP of slopes)
        let make = |bw: u32, bh: u32| { let mut bmp = b"BM".to_vec();
            for v in [54 + bw * bh * 4, 0, 54, 40, bw, bh] { bmp.extend(v.to_le_bytes()); } bmp.extend([1, 0, 32, 0]); for v in [0u32; 6] { bmp.extend(v.to_le_bytes()); }
            for y in 0..bh { for x in 0..bw { bmp.extend([(x * 255 / bw) as u8, (y * 255 / bh) as u8, ((x + y) / 8) as u8, 255]); } } bmp };
        let (bmp, tall, wide) = (make(400, 300), make(300, 900), make(1400, 300)); // (the last two: far from the screen's shape)
        for side in 0..4u8 { crate::EDGE_TEST.set(side); let (bx, by, bw2, bh2) = [(0, h - bar, w, bar), (0, 0, w, bar), (0, 0, bar, h), (w - bar, 0, bar, h)][side as usize];
        for (i, set) in [r#""wallRings":"silk""#, r#""wallDust":"stars","barLook":"clear""#, r#""wallRings":"chrome","wallRingShape":"lines""#, r#""wallpaper":true,"wallMotion":"drift","barLook":"clear""#, r#""wallpaper":true,"wallMotion":"drift","barLook":"clear","wallFit":"fit""#, r#""wallpaper":true,"wallLayers":["a"],"wallBeat":"zoom","barLook":"blur""#, r#""wallpaper":true,"wallFit":"stretch""#, r#""wallpaper":true,"wallFit":"pixel""#, r#""wallpaper":true,"wallFit":"pixel","tall":1"#, r#""wallpaper":true,"wallFit":"pixel","wide":1"#, r#""wallInk":"water""#, r#""wallInk":"bubble""#, r#""wallLive":"tide""#, r#""wallLive":"veil""#, r#""wallLive":"lantern""#, r#""wallLive":"dune""#, r#""wallLive":"mist""#, r#""wallLive":"orbit""#, r#""wallLive":"halo""#, r#""wallLive":"strand""#, r#""wallLive":"ribbon""#, r#""wallLive":"molten""#, r#""wallLive":"petal""#, r#""wallLive":"nacre""#].iter().enumerate() {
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
            if set.contains("stretch") || set.contains("Rings") { wall.under(&a, w as f32, h as f32, &s, (w, h), false, 0, 90 + i); assert_eq!(under.seen, shown(90 + i)); } // (nothing moved: the taskbar is not drawn again)
            let (mut pa, mut pb) = (vec![0u8; (w * h * 4) as usize], vec![0u8; (bw2 * bh2 * 4) as usize]);
            unsafe { big.CopyPixels(std::ptr::null(), w * 4, &mut pa).unwrap(); small.CopyPixels(std::ptr::null(), bw2 * 4, &mut pb).unwrap(); }
            let end: Vec<u8> = (by..by + bh2).flat_map(|y| pa[((y * w + bx) * 4) as usize..((y * w + bx + bw2) * 4) as usize].to_vec()).collect(); assert!(side > 1 && set.contains("fit") || if set.contains("Ink") || set.contains("veil") || set.contains("strand") { &pa } else { &end }.chunks(4).any(|c| c[..3].iter().any(|v| *v > 20)), "side {side}, {i}: nothing there"); // (a fitted picture leaves the sides empty, and ink or a dark ridge is not at every edge all the time)
            let worst = end.iter().zip(&pb).map(|(a, b)| a.abs_diff(*b)).max().unwrap(); assert!(worst <= 4, "side {side}, {i}: off by {worst}");
        } } crate::EDGE_TEST.set(0); crate::SIZE_TEST.set(0);
        // a picture, then a video's frame of the same size, whose fourth bytes mean nothing: drawn as on a new copy
        let (s, (small, b)) = (J::parse("{}"), gfx::offscreen(8, 4, 1.0).unwrap());
        let draw = |u: &mut Under, solid: bool, a: u8| { let c = Rc::new(Cut { solid, ..Cut::of(&[90, 60, 30, a].repeat(32), 32, 8, 4, 0.0) });
            SHOWN.with(|m| m.borrow_mut().insert(80, Shown { n: 1, h: 4.0, black: false, sky: false, beat: 0.0, parts: vec![(c, rect(0.0, 0.0, 8.0, 4.0), (1.0, 0.0, 0.0))] }));
            let mut px = vec![0u8; 128]; unsafe { b.BeginDraw(); b.Clear(Some(&rgba(255, 255, 255, 1.0))); assert!(u.draw(&b, 8.0, (0.0, 0.0), &s, false, 80)); b.EndDraw(None, None).unwrap(); small.CopyPixels(std::ptr::null(), 32, &mut px).unwrap(); } px };
        let mut used = Under::default(); draw(&mut used, false, 255); assert_eq!(draw(&mut used, true, 0), draw(&mut Under::default(), true, 0));
        // the circle of bars leaves every background as it is; stars are a sky only where nothing else is
        let is = |t: &str| { let s = J::parse(t); (crate::nrings::on(&s, false), crate::nrings::ground(&s, false), sky(&s, false)) };
        assert_eq!(is(r#"{"wallRings":"bars","wallpaper":true,"wallDust":"stars"}"#), (true, false, false)); assert_eq!(is(r#"{"wallRings":"bars","wallDust":"stars"}"#), (true, false, true)); assert_eq!(is(r#"{"wallRings":"silk","wallDust":"stars"}"#), (true, true, false));
        assert!(!bar_sees(&J::parse(r#"{"extras":["taskbar","barhide"],"wallpaper":true,"barLook":"clear"}"#), false)); assert!(!bar_sees(&J::parse(r#"{"extras":["taskbar","barhide"],"wallpaper":true,"barLook":"clear"}"#), true)); // (the bar that hides has no copy of the background)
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
        let s = |a: u64, b: u64, now: u64| super::soonest([a * 1000, b * 1000], now * 1000);
        assert_eq!([s(500, 300, 250), s(0, 300, 350), s(500, 300, 450), s(0, 300, 400)], [Some(300_000), Some(300_000), Some(500_000), None]); // (each screen its own next frame; one long past is no reason to wake)
        assert!(!m(r#"{"wallMotion":"drift","wallBeat":"zoom"}"#) && m(r#"{"wallMotion":"drift","wallpaper":true}"#) && m(r#"{"wallBeat":"both"}"#) && m(r#"{"wallDust":"snow"}"#));
        assert!(!Wall::default().moves(&J::parse(r#"{"wallMotion":"drift","wallpaper":true,"wallOther":"none"}"#), true, false, false));
        let s = J::parse(r#"{"wallOther":"own","wallVideo2":"broken.mp4"}"#);
        assert!(shows(&s, true, 1) && !shows(&s, true, 0) && !shows(&s, false, 1));
        *SLOTS[1].bad.lock().unwrap() = "broken.mp4".into(); assert!(!shows(&s, true, 1)); SLOTS[1].bad.lock().unwrap().clear();
    }
    // each monitor its own rate, the frames spaced from when they were due, and the timer passes over a screen that was looked at and not drawn
    #[test]
    fn frames_come_at_the_monitors_own_rate() {
        let p = |fps: &str, m| super::period(&J::parse(&format!(r#"{{"wallFps":"{fps}"}}"#)), m).as_micros();
        super::set_hz(12, 144); super::set_hz(13, 1);
        assert_eq!([p("max", 12), p("200", 12), p("60", 12)], [6944, 6944, 16666]);
        assert_eq!(p("max", 13), crate::anim::frame().as_micros()); // (its rate not known: the main screen's)
        assert_eq!([(1000, 1100), (1000, 1900), (1000, 9000), (1000, 400), (0, 5000)].map(|(was, now)| super::next_due(was, now, 1000)), [2000, 2900, 10000, 1400, 6000]); // (on time, late, long still, drawn early for something else, the first)
        assert_eq!([super::after([0, 300, 500], 200), super::after([0, 300, 500], 300), super::after([0, 300, 0], 300)], [Some(300), Some(500), None]);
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
    // how much of the graphics card's memory each background takes on two 1920x1080 screens, piece by piece (MB; DUSKSCAPE_GIF: a GIF to try): cargo test --release what_a_background_keeps -- --ignored --nocapture
    #[test] #[ignore]
    fn what_a_background_keeps() {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let win = || { let h = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()) }; gfx::surface(h, 1920, 1080, 1.0).unwrap() };
        let a = win(); println!("one screen {:.1}", gfx::used()); let b = win(); println!("two screens {:.1}", gfx::used()); let gif = std::env::var("DUSKSCAPE_GIF").unwrap_or_default().replace('\\', "/");
        for set in ["{}".to_string(), r#"{"wallLive":"nacre"}"#.into(), r#"{"wallLive":"nacre","wallMotion":"drift"}"#.into(), r#"{"wallLive":"nacre","wallAscii":"still"}"#.into(), format!(r#"{{"wallVideo":"{gif}"}}"#), format!(r#"{{"wallVideo":"{gif}","wallVivid":140}}"#), format!(r#"{{"wallVideo":"{gif}","wallAscii":"still"}}"#)] {
            let s = J::parse(&set); let mut walls = [Wall::default(), Wall::default()]; let mut most = 0.0f64;
            for _ in 0..60 { for (i, x) in [&a, &b].into_iter().enumerate() { let rt = x.rt(); unsafe { rt.BeginDraw(); rt.Clear(None); } walls[i].under(&rt, 1920.0, 1080.0, &s, (1920, 1080), i == 1, 0, 90 + i); walls[i].rain(&rt, 1920.0, 1080.0, &s, false); gfx::vivid(&rt, gfx::rect(0.0, 0.0, 1920.0, 1080.0), vivid(&s, "home", false), 1.0); gfx::end(&rt); most = most.max(gfx::used()); } std::thread::sleep(Duration::from_millis(16)); }
            let now = gfx::used(); gfx::give_back(); std::thread::sleep(Duration::from_millis(300)); println!("{set}: drawing {now:.1}, most {most:.1}, handed back {:.1}, video there {}", gfx::used(), walls[0].vid.is_some());
        }
    }
    // DUSKSCAPE_VID: what each layer over a video adds on two 1920x1080 screens, as Task Manager counts it (and what is left after handing back)
    #[test] #[ignore]
    fn what_each_layer_takes() {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        #[link(name = "kernel32")] extern "system" { fn GetCurrentProcessId() -> u32; }
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let told = || { let q = format!("(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -Filter \"Name LIKE 'pid_{}%'\" | Measure-Object DedicatedUsage -Sum).Sum/1MB", unsafe { GetCurrentProcessId() }); String::from_utf8_lossy(&std::process::Command::new("powershell").args(["-NoProfile", "-Command", &q]).output().unwrap().stdout).trim().to_string() };
        let win = || { let h = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()) }; gfx::surface(h, 1920, 1080, 1.0).unwrap() }; let wins = [win(), win()]; println!("two screens: {:.1}, told {}", gfx::used(), told());
        let v = std::env::var("DUSKSCAPE_VID").unwrap().replace('\\', "/"); let mut walls = [Wall::default(), Wall::default()];
        for (what, more, vivid) in [("video", "", 1.0), ("letters", r#","wallAscii":"still""#, 1.0), ("rain", r#","wallDust":"rain""#, 1.0), ("letters and rain", r#","wallAscii":"still","wallDust":"rain""#, 1.0), ("all with vivid", r#","wallAscii":"still","wallDust":"rain""#, 1.5)] {
            let s = J::parse(&format!(r#"{{"wallVideo":"{v}","wallFps":"200"{more}}}"#)); let (t, mut n, mut ms) = (Instant::now(), 0, 0.0);
            while t.elapsed().as_secs_f32() < 4.0 { for (i, x) in wins.iter().enumerate() { let rt = x.rt(); let all = rect(0.0, 0.0, 1920.0, 1080.0); let a = Instant::now(); unsafe { rt.BeginDraw(); rt.Clear(None); } walls[i].under(&rt, 1920.0, 1080.0, &s, (1920, 1080), i == 1, 0, 90 + i); walls[i].rain(&rt, 1920.0, 1080.0, &s, false); gfx::vivid(&rt, all, vivid, 0.8); gfx::end(&rt); ms += a.elapsed().as_secs_f64() * 1000.0; n += 1; } std::thread::sleep(Duration::from_millis(16)); }
            let (u, g) = (gfx::used(), told()); gfx::give_back(); std::thread::sleep(Duration::from_millis(300)); println!("{what}: {u:.1}, told {g}; handed back {:.1}, told {}; {:.2} ms a frame", gfx::used(), told(), ms / n as f64);
        }
    }
    // frames turned by `Raw` are those Windows' converter makes (DUSKSCAPE_VID: files, ";" between): cargo test --release it_turns_as_windows_does -- --ignored --nocapture
    #[test] #[ignore]
    fn it_turns_as_windows_does() { unsafe {
        if std::env::var("DUSKSCAPE_TWO").is_err() { gfx::warm_video(); }
        use windows::Win32::Graphics::Direct3D11::*;
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
        for f in std::env::var("DUSKSCAPE_VID").unwrap().replace('\\', "/").split(';') {
            let want = (f.to_string(), 1920, 1080, 0); let name = f.rsplit('/').next().unwrap(); let Some(mut b) = open_raw(&want, false) else { println!("{name}: left to Windows"); continue }; let a = open(&want, true).unwrap(); assert_eq!((a.w, a.h), (b.w, b.h));
            let next = |r: &Reader| loop { let (mut fl, mut s) = (0u32, None::<IMFSample>); r.r.ReadSample(VIDEO, 0, None, Some(&mut fl), None, Some(&mut s)).unwrap(); if s.is_some() || fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { return s; } };
            let (mut card, mut x, mut off, mut most, mut sum, mut n) = (None::<OnCard>, vec![], 0usize, 0u8, 0u64, 0usize);
            for i in 0..40 { let (Some(s), Some(t)) = (next(&a), next(&b)) else { break }; let (w, h) = (b.w, b.h); keep_on_card(&t, w, h, &mut card, b.raw.as_mut(), false).expect("not turned"); if i % 8 != 0 { continue; }
                assert!(copy_out(&s, w, h, &mut x)); let c = card.as_ref().unwrap(); let dev = c.pic.GetDevice().unwrap(); let cx = dev.GetImmediateContext().unwrap(); let mut d = D3D11_TEXTURE2D_DESC::default(); c.pic.GetDesc(&mut d); (d.Usage, d.BindFlags, d.CPUAccessFlags, d.MiscFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
                let mut st = None; dev.CreateTexture2D(&d, None, Some(&mut st)).unwrap(); let st = st.unwrap(); let k = c.key.as_ref(); assert_eq!(k.map_or(0, |k| lock(k)), 0); cx.CopyResource(&st, &c.pic); k.map(|k| k.ReleaseSync(0).unwrap()); let mut m = D3D11_MAPPED_SUBRESOURCE::default(); cx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).unwrap();
                for y in 0..h as usize { let row = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w as usize * 4); for (p, q) in row.chunks_exact(4).zip(x[y * w as usize * 4..].chunks_exact(4)) { let e = (0..3).map(|k| p[k].abs_diff(q[k])).max().unwrap(); if e > 2 { off += 1; } most = most.max(e); sum += e as u64; n += 1; } } cx.Unmap(&st, 0); }
            println!("{name}: {}x{}, {n} pixels, off by over 2: {off}, most {most}, average {:.4}", b.w, b.h, sum as f64 / n as f64); assert!(n > 0 && off * 1000 < n);
        } } }
    // every live wallpaper in turn with letters on and the song's speed, other backgrounds between, again and again: nothing may grow (DUSKSCAPE_PICS: files to show too, ";" between): cargo test --release going_through_them_all -- --ignored --nocapture
    #[test] #[ignore]
    fn going_through_them_all() {
        #[link(name = "kernel32")] extern "system" { fn GetCurrentProcess() -> isize; fn K32GetProcessMemoryInfo(p: isize, m: *mut [usize; 9], cb: u32) -> i32; fn GetProcessHandleCount(p: isize, n: *mut u32) -> i32; }
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; fn GetGuiResources(p: isize, k: u32) -> u32; }
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let win = |h: i32| { let w = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, h, 0, 0, 0, std::ptr::null()) }; gfx::surface(w, 1920, h as u32, 1.0).unwrap() };
        let now = || unsafe { let mut m = [0usize; 9]; K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, 72); let mut h = 0; GetProcessHandleCount(GetCurrentProcess(), &mut h); (gfx::used(), m[8] as f64 / 1048576.0, h, GetGuiResources(GetCurrentProcess(), 0)) };
        let screens = [win(1080), win(1080)]; let bars = [win(48), win(48)]; let mut walls = [Wall::default(), Wall::default()]; let mut unders = [Under::default(), Under::default()]; PLAYING.store(true, Relaxed);
        let pics: Vec<String> = std::env::var("DUSKSCAPE_PICS").unwrap_or_default().replace('\\', "/").split(';').filter(|p| !p.is_empty()).map(String::from).collect();
        let mut draw = |s: &str, frames: usize, wait: u64| { let s = J::parse(s); for _ in 0..frames {
            for (i, x) in screens.iter().enumerate() { let rt = x.rt(); unsafe { rt.BeginDraw(); rt.Clear(None); } walls[i].under(&rt, 1920.0, 1080.0, &s, (1920, 1080), i == 1, 0, 90 + i); walls[i].over(&rt, 1920.0, 1080.0, &s); walls[i].rain(&rt, 1920.0, 1080.0, &s, false); gfx::end(&rt);
                let rt = bars[i].rt(); unsafe { rt.BeginDraw(); rt.Clear(None); } unders[i].draw(&rt, 1920.0, (0.0, 1032.0), &s, i == 1, 90 + i); gfx::end(&rt); } std::thread::sleep(Duration::from_millis(wait)); } };
        let bar = r#""extras":["taskbar"],"barLook":"clear""#; let mut first = None;
        for round in 1..=5 { let mut most = 0.0f64; let began = Instant::now();
            for l in ["tide", "veil", "lantern", "dune", "mist", "orbit", "halo", "strand", "ribbon", "molten", "petal", "nacre"] { for a in ["", "still", "flicker"] { for beat in ["false", "true"] { draw(&format!(r#"{{{bar},"wallLive":"{l}","wallAscii":"{a}","wallLiveBeat":{beat},"wallLiveCols":"cover"}}"#), 3, 4); most = most.max(gfx::used()); } } }
            for x in [r#""wallInk":"water""#, r#""wallInk":"bubble""#, r#""wallInk":"edge""#, r#""wallRings":"silk""#, r#""wallRings":"chrome""#, r#""wallRings":"bars""#, r#""wallDust":"rain""#, r#""wallDust":"stars""#] { draw(&format!("{{{bar},{x}}}"), 4, 4); most = most.max(gfx::used()); }
            for p in &pics { draw(&format!(r#"{{{bar},"wallVideo":"{p}","wallAscii":"still","wallFps":"30"}}"#), 40, 25); most = most.max(gfx::used()); }
            draw(&format!(r#"{{{bar},"wallLive":"veil","wallAscii":"still"}}"#), 5, 10); let a = now(); gfx::give_back(); std::thread::sleep(Duration::from_millis(200)); let b = now(); if round == 2 { first = Some(b); }
            println!("round {round} ({} ms): graphics most {most:.1}, now {:.1}, handed back {:.1}; RAM kept {:.1} MB, handles {}, drawing objects {}", began.elapsed().as_millis(), a.0, b.0, b.1, b.2, b.3); }
        println!("round 2 was {first:?}");
    }
    // what a video (DUSKSCAPE_VID) leaves on the graphics card and in memory once a live wallpaper is chosen after it: cargo test --release what_a_video_leaves -- --ignored --nocapture
    // DUSKSCAPE_VID: a frame drawn as it was decoded lands on the very pixels an RGB picture of it does (made bigger or smaller its colours are a little finer: only the brightness is compared), at every size and Fit, in two windows at once, also a part of it as the taskbar draws
    #[test] #[ignore]
    fn a_decoded_frame_lands_as_a_picture_does() { unsafe {
        if std::env::var("DUSKSCAPE_TWO").is_err() { gfx::warm_video(); }
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
        let win = |w: u32, h: u32, k: f32| gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, 0, std::ptr::null()), w, h, k).unwrap();
        let mut r = open_raw(&(std::env::var("DUSKSCAPE_VID").unwrap(), 1920, 1080, 0), false).unwrap(); let (mut card, mut n) = (None, 0);
        while n < 60 { let (mut fl, mut s) = (0u32, None::<IMFSample>); r.r.ReadSample(VIDEO, 0, None, Some(&mut fl), None, Some(&mut s)).unwrap(); if let Some(s) = s { assert_eq!(keep_on_card(&s, r.w, r.h, &mut card, r.raw.as_mut(), true), Some(true)); n += 1; } }
        let c = card.as_ref().unwrap(); assert!(c.space != 0, "not kept as decoded"); let (fw, fh) = (r.w as f32, r.h as f32);
        let grab = |rt: &ID2D1RenderTarget, w: u32, h: u32| { let (dc, z) = (rt.cast::<ID2D1DeviceContext>().unwrap(), D2D_SIZE_U { width: w, height: h }); let f = rt.GetPixelFormat(); let b = rt.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }).unwrap(); b.CopyFromRenderTarget(None, rt, None).unwrap();
            let read = dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap(); read.CopyFromBitmap(None, &b, None).unwrap(); let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let v: Vec<u8> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), w as usize * 4).to_vec()).collect(); read.Unmap().unwrap(); (b, v) };
        let one = win(r.w, r.h, 1.0); let rt = one.rt(); let (img, d, m) = gfx::shared_yuv(&rt, &c.pic, c.end, c.space).unwrap(); let yuv = Rc::new(One { key: "t".into(), bmp: Shot::Yuv(img, d), seq: Default::default(), lock: m });
        rt.BeginDraw(); yuv.drawn(&rt, || place(&rt, &yuv.bmp, fw, fh, rect(0.0, 0.0, fw, fh), "fill", 1.0)); let (pic, _) = grab(&rt, r.w, r.h); gfx::end(&rt); let mut bad = vec![];
        for (w, h, k) in [(1920u32, 1080u32, 1.0f32), (1920, 1080, 1.25), (1366, 768, 1.0), (2560, 1440, 1.5), (1080, 1920, 1.0)] { let s = win(w, h, k); let rt = s.rt(); let all = rect(0.0, 0.0, w as f32 / k, h as f32 / k);
            for fit in ["fill", "fit", "stretch", "centre", "moved", "bar"] { let mut out = vec![];
                for shot in [&yuv.bmp, &Shot::Pic(pic.clone())] { rt.BeginDraw(); rt.Clear(None); if fit == "moved" { rt.SetTransform(&gfx::Matrix3x2 { M11: 1.08, M12: 0.0, M21: 0.0, M22: 1.08, M31: -20.3, M32: -11.7 }); }
                    yuv.drawn(&rt, || if fit == "bar" { shot.draw(&rt, &rect(0.0, 0.0, all.right, 40.0), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, &rect(0.0, fh - 44.0, fw, 44.0)) } else { place(&rt, shot, fw, fh, all, if fit == "moved" { "fill" } else { fit }, k) });
                    rt.SetTransform(&gfx::Matrix3x2::identity()); out.push(grab(&rt, w, h).1); assert!(gfx::end(&rt)); }
                let (mut off, mut most) = (0, 0u8); for (a, b) in out[0].chunks(4).zip(out[1].chunks(4)) { let l = |p: &[u8]| (p[0] as u32 * 7 + p[1] as u32 * 72 + p[2] as u32 * 21) / 100; let e = l(a).abs_diff(l(b)) as u8; most = most.max(e); if e > 6 { off += 1; } }
                println!("{w}x{h} at {k} {fit}: brightness off by over 6: {off}, most {most}, lit {}", out[0].chunks(4).any(|p| p[0] > 60)); if off * 500 > w * h { bad.push(format!("{w}x{h} {k} {fit}: {off}")); } } }
        assert!(bad.is_empty(), "{bad:?}");
    } }
    // a video's frame drawn in parts (`Shot::draw`) is, to the last bit, the frame drawn whole; moved by part of a pixel it takes 3 MB less: cargo test --release a_video_drawn_in_parts -- --ignored --nocapture
    #[test] #[ignore]
    fn a_video_drawn_in_parts_is_the_same() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
        let win = |w: u32, h: u32, k: f32| gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, 0, std::ptr::null()), w, h, k).unwrap();
        let mut r = open_raw(&(std::env::var("DUSKSCAPE_VID").unwrap(), 1920, 1080, 0), false).unwrap(); let (mut card, mut n) = (None, 0);
        while n < 60 { let (mut fl, mut s) = (0u32, None::<IMFSample>); r.r.ReadSample(VIDEO, 0, None, Some(&mut fl), None, Some(&mut s)).unwrap(); if let Some(s) = s { assert_eq!(keep_on_card(&s, r.w, r.h, &mut card, r.raw.as_mut(), true), Some(true)); n += 1; } }
        let c = card.as_ref().unwrap(); assert!(c.space != 0, "not kept as decoded"); let (fw, fh) = (r.w as f32, r.h as f32);
        let grab = |rt: &ID2D1RenderTarget, w: u32, h: u32| { let (dc, z) = (rt.cast::<ID2D1DeviceContext>().unwrap(), D2D_SIZE_U { width: w, height: h }); let f = rt.GetPixelFormat(); let b = rt.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }).unwrap(); b.CopyFromRenderTarget(None, rt, None).unwrap();
            let read = dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap(); read.CopyFromBitmap(None, &b, None).unwrap(); let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let v: Vec<u8> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), w as usize * 4).to_vec()).collect(); read.Unmap().unwrap(); (b, v) };
        let one = win(r.w, r.h, 1.0); let rt = one.rt(); let (img, d, m) = gfx::shared_yuv(&rt, &c.pic, c.end, c.space).unwrap(); let yuv = Rc::new(One { key: "t".into(), bmp: Shot::Yuv(img, d), seq: Default::default(), lock: m });
        let mut bad = vec![]; let mut times = [vec![], vec![]];
        for (w, h, k) in [(1920u32, 1079u32, 1.0f32), (1920, 1080, 1.0), (1920, 1079, 1.25), (1920, 1079, 1.5), (1366, 767, 1.0), (2560, 1439, 1.5), (2560, 1439, 1.0), (1080, 1919, 1.0), (1920, 48, 1.0), (1920, 1077, 1.0), (1917, 1079, 1.0), (1280, 1023, 1.0)] { let s = win(w, h, k); let rt = s.rt(); let all = rect(0.0, 0.0, w as f32 / k, h as f32 / k);
            for fit in ["fill", "pixel", "fit", "stretch", "centre", "moved", "shifted", "bar"] { let mut out = vec![];
                for whole in [true, false] { WHOLE.store(whole, Relaxed); gfx::give_back(); std::thread::sleep(Duration::from_millis(100)); let mut last = vec![];
                    let mut frame = |keep: bool| { rt.BeginDraw(); rt.Clear(None); if fit == "moved" { rt.SetTransform(&gfx::Matrix3x2 { M11: 1.0371, M12: 0.0, M21: 0.0, M22: 1.0371, M31: -20.3, M32: -11.7 }); } if fit == "shifted" { rt.SetTransform(&gfx::Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 10.27, M32: -11.7 }); }
                        yuv.drawn(&rt, || if fit == "bar" { yuv.bmp.draw(&rt, &rect(0.0, 3.0, all.right, 40.0), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, &rect(0.0, fh - 44.0, fw, 41.5)) } else { place(&rt, &yuv.bmp, fw, fh, all, if fit == "moved" || fit == "shifted" { "fill" } else { fit }, k) });
                        rt.SetTransform(&gfx::Matrix3x2::identity()); if keep { last = grab(&rt, w, h).1; } assert!(gfx::end(&rt)); };
                    for _ in 0..3 { frame(false); } let used = gfx::used(); frame(true); if (w, h, k, fit) == (1920, 1079, 1.0, "fill") { for _ in 0..5 { let t = Instant::now(); for _ in 0..199 { frame(false); } frame(true); times[whole as usize].push(t.elapsed().as_secs_f32() * 5.0); } } out.push((used, last)); }
                let off = out[0].1.chunks(4).zip(out[1].1.chunks(4)).filter(|(a, b)| a != b).count(); println!("{w}x{h} at {k} {fit}: pixels off {off}, {:.1} -> {:.1} MB, lit {}", out[0].0, out[1].0, out[1].1.iter().filter(|v| **v > 60).count() > 1000); if off > 0 { bad.push(format!("{w}x{h} {k} {fit}: {off}")); } } }
        println!("ms a frame, whole {:?}, in parts {:?}", times[1], times[0]); assert!(bad.is_empty(), "{bad:?}");
    } }
    // the player filling the picture while a window draws from it, red and blue in turn: no frame drawn has both (a tear): cargo test --release no_frame_is_torn -- --ignored --nocapture
    #[test] #[ignore]
    fn no_frame_is_torn() { unsafe {
        use windows::Win32::Graphics::Direct3D11::*;
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); let (w, h) = (1920u32, 1079u32);
        let win = gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, 0, std::ptr::null()), w, h, 1.0).unwrap(); let rt = win.rt(); gfx::warm_video(); let dev = gfx::for_video().unwrap();
        let pic = |c: [u8; 3], misc| { let px: Vec<u8> = (0..1920 * 1080).map(|_| c[0]).chain((0..1920 * 540).map(|i| c[1 + i % 2])).collect(); let mut t = None;
            dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: 1920, Height: 1080, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, CPUAccessFlags: 0, MiscFlags: misc }, Some(&D3D11_SUBRESOURCE_DATA { pSysMem: px.as_ptr() as _, SysMemPitch: 1920, SysMemSlicePitch: 0 }), Some(&mut t)).unwrap(); t.unwrap() };
        let (red, blue) = ([63, 102, 240], [32, 240, 118]); let (from, to) = ([pic(red, 0), pic(blue, 0)], pic(red, D3D11_RESOURCE_MISC_SHARED.0 as u32)); let (img, d, m) = gfx::shared_yuv(&rt, &to, 0, 8).unwrap(); let one = One { key: "t".into(), bmp: Shot::Yuv(img, d), seq: Default::default(), lock: m };
        let read = rt.cast::<ID2D1DeviceContext>().unwrap().CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap();
        let on = std::sync::Arc::new(AtomicBool::new(true)); let go = on.clone(); let player = std::thread::spawn(move || { let c = dev.GetImmediateContext().unwrap(); let mut n = 0; while go.load(Relaxed) { c.CopySubresourceRegion(&to, 0, 0, 0, 0, &from[n % 2], 0, None); n += 1; let t = Instant::now(); while t.elapsed() < Duration::from_micros(40 + n as u64 % 7 * 30) { std::hint::spin_loop(); } } n });
        let (mut torn, mut reds) = (0, 0); for _ in 0..400 { rt.BeginDraw(); rt.Clear(None); one.drawn(&rt, || place(&rt, &one.bmp, 1920.0, 1080.0, rect(0.0, 0.0, w as f32, h as f32), "fill", 1.0)); read.CopyFromRenderTarget(None, &rt, None).unwrap(); assert!(gfx::end(&rt));
            let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let at = |x: u32, y: u32| { let p = m.bits.add((y * m.pitch + x * 4) as usize); *p.add(2) > *p }; let first = at(8, 8); reds += first as u32; torn += (8..h).step_by(64).any(|y| (8..w).step_by(64).any(|x| at(x, y) != first)) as u32; read.Unmap().unwrap(); }
        on.store(false, Relaxed); println!("{torn} of 400 frames torn, {reds} red, {} pictures put in meanwhile", player.join().unwrap()); assert!(torn == 0 && reds > 20 && reds < 380);
    } }
    // DUSKSCAPE_VID: the graphics memory each step of playing a video takes, and how many pictures the decoder keeps
    #[test] #[ignore]
    fn what_a_video_takes() { unsafe {
        use windows::Win32::Graphics::Direct3D11::*;
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
        let hwnd = CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 640, 360, 0, 0, 0, std::ptr::null()); let win = gfx::surface(hwnd, 64, 64, 1.0).unwrap(); let _rt = win.rt();
        let say = |w: &str| { std::thread::sleep(Duration::from_millis(250)); println!("{w}: {:.1}", gfx::used()); };
        for v in std::env::var("DUSKSCAPE_VID").unwrap().split(';') { let want: Want = (v.into(), 1920, 1080, 30);
            if std::env::var("DUSKSCAPE_TWO").is_err() { gfx::warm_video(); } say("start"); let d = gpu(None); say("a second connection"); drop(d); say("...gone");
            let mut r = open_raw(&want, false).unwrap(); say("opened"); let mut card = None;
            for i in 0..90 { let (mut fl, mut s) = (0u32, None::<IMFSample>); r.r.ReadSample(VIDEO, 0, None, Some(&mut fl), None, Some(&mut s)).unwrap(); let Some(s) = s else { continue };
                if i == 0 || i == 89 { say("a frame decoded"); let b: IMFDXGIBuffer = s.GetBufferByIndex(0).unwrap().cast().unwrap(); let mut t = None::<ID3D11Texture2D>; b.GetResource(&ID3D11Texture2D::IID, &mut t as *mut _ as _).unwrap(); let mut d = D3D11_TEXTURE2D_DESC::default(); t.unwrap().GetDesc(&mut d); println!("   the decoder keeps {} pictures of {}x{}", d.ArraySize, d.Width, d.Height); }
                keep_on_card(&s, r.w, r.h, &mut card, r.raw.as_mut(), true).unwrap(); if i == 0 { say("turned and kept"); } }
            say("90 frames on"); let c = card.as_ref().unwrap(); let seen = (gfx::shared_yuv(&_rt, &c.pic, c.end, c.space), c.space == 0 && gfx::shared(&_rt, &c.pic, c.end).is_some()); say("opened by the windows too"); drop(seen); drop(card); drop(r); say("closed"); }
    } }
    // the decoder with fewer pictures (`whole`) gives every frame just as without: all of the video, on from its start again, and from a few places in it (DUSKSCAPE_VID: files, ";" between): cargo test --release fewer_pictures_same_frames -- --ignored --nocapture
    #[test] #[ignore]
    fn fewer_pictures_same_frames() { unsafe {
        use windows::Win32::Graphics::Direct3D11::*;
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
        for f in std::env::var("DUSKSCAPE_VID").unwrap().split(';') { let name = f.rsplit(['/', '\\']).next().unwrap();
            let Some(b) = open_raw(&(f.into(), 1920, 1080, 0), false) else { println!("{name}: left to Windows"); continue };
            let dev = gpu(None).unwrap(); let mut at = None; MFCreateAttributes(&mut at, 3).unwrap(); let at: IMFAttributes = at.unwrap(); at.SetUINT32(&MF_LOW_LATENCY, 1).unwrap(); at.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &dev).unwrap(); at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).unwrap();
            let a = MFCreateSourceReaderFromURL(PCWSTR(crate::wide(f).as_ptr()), &at).unwrap(); a.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).unwrap(); a.SetStreamSelection(VIDEO, true).unwrap();
            let mt = MFCreateMediaType().unwrap(); mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap(); mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).unwrap(); a.SetCurrentMediaType(VIDEO, None, &mt).unwrap();
            // (a frame: its time, whether interlaced, its pixels, and how many pictures its decoder has)
            let next = |r: &IMFSourceReader| loop { let (mut fl, mut ts, mut s) = (0u32, 0i64, None::<IMFSample>); r.ReadSample(VIDEO, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s)).unwrap(); if fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { return None; } let Some(s) = s else { continue };
                let b = s.GetBufferByIndex(0).unwrap(); let (mut t, mut d) = (None::<ID3D11Texture2D>, D3D11_TEXTURE2D_DESC::default()); b.cast::<IMFDXGIBuffer>().unwrap().GetResource(&ID3D11Texture2D::IID, &mut t as *mut _ as _).unwrap(); t.unwrap().GetDesc(&mut d);
                let b: IMF2DBuffer = b.cast().unwrap(); let mut px = vec![0u8; b.GetContiguousLength().unwrap() as usize]; b.ContiguousCopyTo(&mut px).unwrap(); return Some((ts, s.GetUINT32(&MFSampleExtension_Interlaced).unwrap_or(0), px, d.ArraySize)); };
            let seen = std::cell::Cell::new(0i64); let (mut n, mut sizes) = (0, (0, 0));
            let mut both = |most: usize| for _ in 0..most { match (next(&a), next(&b.r)) { (None, None) => break, (Some(x), Some(y)) => { assert!(x.0 == y.0 && x.1 == y.1 && x.2 == y.2, "{name}: frame {n} at {}", x.0); assert!(x.2.iter().any(|p| *p != x.2[0])); n += 1; seen.set(seen.get().max(x.0)); sizes = (x.3, y.3); } _ => panic!("{name}: one ended before the other, frame {n}") } };
            both(usize::MAX); let len = seen.get(); for at in [0, len / 3, len / 7, len * 9 / 10] { for r in [&a, &b.r] { r.SetCurrentPosition(&GUID::zeroed(), &position(at)).unwrap(); } both(if at == 0 { usize::MAX } else { 90 }); }
            println!("{name}: {n} frames the same, pictures {} and {}", sizes.0, sizes.1); }
    } }
    // DUSKSCAPE_VID: two screens with the same video, letters and rain: the second one's background, taken over from the first (`ready`), is to the pixel the one it draws itself; and the graphics card's time for both, each way in turn
    #[test] #[ignore]
    fn the_second_screen_takes_the_first_ones_background() { unsafe {
        use windows::Win32::Graphics::Direct3D11::*; crate::nhome::FROZEN.store(true, Relaxed);
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let wins = [(), ()].map(|_| gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()), 1920, 1080, 1.0).unwrap()); let mut walls = [Wall::default(), Wall::default()];
        let s = J::parse(&format!(r#"{{"wallVideo":"{}","wallFps":"200","wallSpeed":"0.25","wallDim":10,"wallAscii":"still","wallAsciiVivid":150,"wallDust":"rain"}}"#, std::env::var("DUSKSCAPE_VID").unwrap().replace('\\', "/"))); let all = rect(0.0, 0.0, 1920.0, 1080.0);
        let dc: ID2D1DeviceContext = wins[0].rt().cast().unwrap(); let d3: ID3D11Device = dc.GetTarget().unwrap().cast::<ID2D1Bitmap1>().unwrap().GetSurface().unwrap().cast::<ID3D11DeviceChild>().unwrap().GetDevice().unwrap(); let ctx = d3.GetImmediateContext().unwrap();
        let query = |kind| { let mut q = None; d3.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q)).unwrap(); q.unwrap() }; let (span, from, to): (ID3D11Query, ID3D11Query, ID3D11Query) = (query(D3D11_QUERY_TIMESTAMP_DISJOINT), query(D3D11_QUERY_TIMESTAMP), query(D3D11_QUERY_TIMESTAMP));
        let ask = |q: &ID3D11Query, to: *mut std::ffi::c_void, n: u32| while (Interface::vtable(&ctx).GetData)(ctx.as_raw(), q.as_raw(), to, n, 0).0 != 0 { std::thread::sleep(Duration::from_millis(1)); };
        let look = |rt: &ID2D1RenderTarget| { let (dc, z) = (rt.cast::<ID2D1DeviceContext>().unwrap(), rt.GetPixelSize()); let f = rt.GetPixelFormat(); let b = rt.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }).unwrap(); rt.Flush(None, None).unwrap(); b.CopyFromRenderTarget(None, rt, None).unwrap();
            let read = dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap(); read.CopyFromBitmap(None, &b, None).unwrap(); let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let v: Vec<u8> = (0..z.height).flat_map(|y| std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), z.width as usize * 4).to_vec()).collect(); read.Unmap().unwrap(); v };
        // (one screen's frame as nhome.rs and nbg.rs draw theirs, then something of its own over it; gives whether the background was there, and the background if asked for)
        let mut go = |i: usize, share: bool, see: bool| { let rt = wins[i].rt(); rt.BeginDraw(); let there = walls[i].ready(&rt, 1920.0, 1080.0, 1080.0, &s, (1920, 1080), i == 1, share); if there { rt.PushAxisAlignedClip(&rect(0.0, 0.0, 0.0, 0.0), D2D1_ANTIALIAS_MODE_ALIASED); } gfx::fill(&rt, all, 0.0, rgba(0, 0, 0, 1.0));
            walls[i].under(&rt, 1920.0, 1080.0, &s, (1920, 1080), i == 1, 0, 90 + i); walls[i].over(&rt, 1920.0, 1080.0, &s); if there { rt.PopAxisAlignedClip(); } walls[i].rain(&rt, 1920.0, 1080.0, &s, share); let px = if see { look(&rt) } else { vec![] };
            gfx::fill(&rt, rect(100.0, 100.0, 500.0, 200.0), 8.0, rgba(200, 30 + i as u8, 30, 0.7)); assert!(gfx::end(&rt)); (there, px, walls[i].vid.as_ref().map_or(0, |v| v.1)) };
        let (mut same, mut seen, mut last) = (0, 0, 0); let mut took = [vec![], vec![]]; let mut shared = [0, 0]; let began = Instant::now();
        while began.elapsed().as_secs_f32() < 12.0 { let n = SLOTS[0].frame.lock().unwrap().seq; if n == last && n != 0 { std::thread::sleep(Duration::from_millis(1)); continue; } last = n; seen += 1; if n < 5 { for i in 0..2 { go(i, false, false); } std::thread::sleep(Duration::from_millis(5)); continue; }
            if began.elapsed().as_secs_f32() < 4.0 { let own = go(1, false, true); let first = go(seen % 2, true, false); let got = go(1 - seen % 2, true, true); assert!(!first.0); if got.0 && (first.2, got.2) == (own.2, own.2) && SLOTS[0].frame.lock().unwrap().seq == own.2 { let off = got.1.iter().zip(&own.1).filter(|(a, b)| a != b).count(); assert!(off == 0 && got.1.iter().any(|v| *v > 40), "frame {n}: {off} values differ"); same += 1; } }
            else { let share = seen % 2; ctx.Begin(&span); ctx.End(&from); let one = go(0, share == 1, false); let two = go(1, share == 1, false); ctx.End(&to); ctx.End(&span); ctx.Flush(); assert!(!one.0); if two.0 { shared[share] += 1; }
                let mut j = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(); ask(&span, &mut j as *mut _ as _, size_of_val(&j) as u32); let (mut a, mut b) = (0u64, 0u64); ask(&from, &mut a as *mut _ as _, 8); ask(&to, &mut b as *mut _ as _, 8); if !j.Disjoint.as_bool() && two.0 == (share == 1) { took[share].push((b - a) as f64 * 1000.0 / j.Frequency as f64); } } }
        for (what, t) in ["each its own", "taken over"].iter().zip(&mut took) { t.sort_by(f64::total_cmp); println!("{what}: {} frames, both screens {:.3} ms ({:.3}..{:.3})", t.len(), t[t.len() / 2], t[t.len() / 10], t[t.len() * 9 / 10]); }
        println!("{same} backgrounds the same to the pixel; taken over {shared:?} of the timed; graphics memory {:.1}", gfx::used()); assert!(same > 5 && shared[0] == 0 && shared[1] > took[1].len() / 2);
    } }
    // the short way (nh264.rs) gives every frame just as Windows' decoder does: all of the video, on from its start again, and from a few places in it (DUSKSCAPE_VID: files, ";" between): cargo test --release our_decoder_same_frames -- --ignored --nocapture
    #[test] #[ignore]
    fn our_decoder_same_frames() { unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
        let px = |s: &IMFSample| { let b: IMF2DBuffer = s.GetBufferByIndex(0).unwrap().cast().unwrap(); let mut px = vec![0u8; b.GetContiguousLength().unwrap() as usize]; b.ContiguousCopyTo(&mut px).unwrap(); px };
        let next = |r: &IMFSourceReader| loop { let (mut fl, mut ts, mut s) = (0u32, 0i64, None::<IMFSample>); r.ReadSample(VIDEO, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s)).unwrap(); if fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { return None; } if let Some(s) = s { return Some((ts, s)); } };
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _win = gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 64, 64, 0, 0, 0, std::ptr::null()), 64, 64, 1.0).unwrap(); // (only so `used` has a card to ask)
        for f in std::env::var("DUSKSCAPE_VID").unwrap().split(';') { let name = f.rsplit(['/', '\\']).next().unwrap();
            let base = gfx::used(); let Some(a) = open_raw(&(f.into(), 1920, 1080, 0), false) else { println!("{name}: left to Windows' converter"); continue }; next(&a.r); let said = colours(&a.r, a.raw.as_ref().unwrap().from.bottom as u32); std::thread::sleep(Duration::from_millis(300)); let theirs = gfx::used() - base; a.r.SetCurrentPosition(&GUID::zeroed(), &position(0)).unwrap();
            let d = card_for_decoding(None).unwrap(); let base = gfx::used(); let Some((r, mut b)) = crate::nh264::Own::open(f, || Some(d.clone())) else { println!("{name}: left to Windows' decoder"); continue }; if let Some(o) = open_own(&(f.into(), 1920, 1080, 0)) { let r = o.raw.unwrap(); assert_eq!(Some((r.hd, r.full)), said, "{name}: colours"); assert_eq!((o.w, o.h, r.from), (a.w, a.h, a.raw.as_ref().unwrap().from)); } else { println!("{name}: colours left to Windows"); } let s = next(&r).unwrap().1; b.decode(&s).unwrap(); std::thread::sleep(Duration::from_millis(300)); println!("{name}: a connection and Windows' decoder {theirs:.1} MB, ours without the connection {:.1}", gfx::used() - base); r.SetCurrentPosition(&GUID::zeroed(), &position(0)).unwrap();
            let (mut n, mut len) = (0, 0i64);
            let mut both = |b: &mut crate::nh264::Own, from: i64, most: usize| { let mut i = 0; while i < most { let y = loop { match next(&r) { None => break None, Some((ts, s)) => { let s = b.decode(&s).unwrap_or_else(|| panic!("{name}: gave up at {ts}")); if ts >= from { break Some((ts, s)); } } } }; let x = loop { match next(&a.r) { Some(x) if x.0 < from => {} x => break x } };
                match (x, y) { (None, None) => break, (Some(x), Some(y)) => { let (p, q) = (px(&x.1), px(&y.1)); assert!(x.0 == y.0 && p == q, "{name}: frame {n} at {} and {}, {} bytes off", x.0, y.0, p.iter().zip(&q).filter(|z| z.0 != z.1).count()); n += 1; i += 1; len = len.max(x.0); } _ => panic!("{name}: one ended before the other, frame {n}") } } len };
            let most = std::env::var("FRAMES").ok().and_then(|n| n.parse().ok()).unwrap_or(usize::MAX); let len = both(&mut b, 0, most); for at in [0, len / 3, len / 7, len * 9 / 10] { for r in [&a.r, &r] { r.SetCurrentPosition(&GUID::zeroed(), &position(at)).unwrap(); } both(&mut b, at, if at == 0 { most } else { 90 }); }
            println!("{name}: {n} frames the same"); }
    } }
    #[test] #[ignore]
    fn what_a_video_leaves() {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let win = || { let h = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()) }; gfx::surface(h, 1920, 1080, 1.0).unwrap() };
        let (a, b) = (win(), win()); let vids: Vec<String> = std::env::var("DUSKSCAPE_VID").unwrap().replace('\\', "/").split(';').map(String::from).collect(); let mut walls = [Wall::default(), Wall::default()];
        let live = J::parse(r#"{"wallLive":"veil","wallAscii":"still"}"#); let play = |v: &str| J::parse(&format!(r#"{{"wallVideo":"{v}","wallFps":"30","wallAscii":"still"}}"#));
        let mut run = |what: &str, s: &J, secs: f32| { let t = Instant::now(); let mut most = 0.0f64;
            while t.elapsed().as_secs_f32() < secs { for (i, x) in [&a, &b].into_iter().enumerate() { let rt = x.rt(); unsafe { rt.BeginDraw(); rt.Clear(None); } walls[i].under(&rt, 1920.0, 1080.0, s, (1920, 1080), i == 1, 0, 90 + i); walls[i].rain(&rt, 1920.0, 1080.0, s, false); gfx::end(&rt); most = most.max(gfx::used()); } std::thread::sleep(Duration::from_millis(33)); }
            let now = gfx::used(); gfx::give_back(); std::thread::sleep(Duration::from_millis(300)); println!("{what}: most {most:.1}, now {now:.1}, handed back {:.1}, player going {}", gfx::used(), SLOTS[0].running.load(Relaxed)); };
        run("live", &live, 2.0); for v in &vids { run(v.rsplit('/').next().unwrap(), &play(v), 4.0); } run("live, 1 s after", &live, 1.0); run("live, 24 s after", &live, 23.0); assert!(!SLOTS[0].running.load(Relaxed));
    }
    // DUSKSCAPE_VID (several, ";" between): two windows drawing while videos play, two at once, are switched, and the connection to the graphics card is lost and made again: how long the windows' thread takes for a frame and the longest it was held up, the frames that came, the memory. DUSKSCAPE_SECS: how long to switch for, DUSKSCAPE_HZ: the screen's refreshes, DUSKSCAPE_TWO: the player with a connection of its own, as before the windows' is ready
    #[test] #[ignore]
    fn windows_draw_while_videos_change() {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        #[link(name = "kernel32")] extern "system" { fn GetCurrentThread() -> isize; fn GetCurrentProcess() -> isize; fn QueryThreadCycleTime(t: isize, n: *mut u64) -> i32; fn GetProcessTimes(p: isize, a: *mut u64, b: *mut u64, k: *mut u64, u: *mut u64) -> i32; }
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let wins: Vec<isize> = (0..2).map(|_| unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()) }).collect(); let make = |i: usize| gfx::surface(wins[i], 1920, 1080, 1.0).unwrap(); let mut on = [make(0), make(1)];
        let vids: Vec<String> = std::env::var("DUSKSCAPE_VID").unwrap().replace('\\', "/").split(';').map(String::from).collect(); let mut walls = [Wall::default(), Wall::default()]; if std::env::var("DUSKSCAPE_TWO").is_ok() { SEEN.store(true, Relaxed); } let secs: f32 = std::env::var("DUSKSCAPE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(60.0);
        let cpu = || unsafe { let (mut a, mut b, mut k, mut u) = (0, 0, 0, 0); GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); (k + u) as f64 / 10_000.0 };
        let hz: u32 = std::env::var("DUSKSCAPE_HZ").ok().and_then(|s| s.parse().ok()).unwrap_or(60); let tick = Duration::from_secs(1) / hz;
        let mut run = |what: &str, secs: f32, every: f32, remake: f32, pick: &dyn Fn(usize) -> String| { let (t, c0) = (Instant::now(), cpu()); let (mut turn, mut late, mut lates) = (t, 0, 0); let (mut wall, mut cyc, mut most, mut made, mut lost) = (vec![], 0u64, 0.0f64, 0, 0); let mut seen = [(SLOTS[0].frame.lock().unwrap().seq, 0u32, t, 0.0f32), (SLOTS[1].frame.lock().unwrap().seq, 0, t, 0.0)];
            while t.elapsed().as_secs_f32() < secs { let s = J::parse(&pick((t.elapsed().as_secs_f32() / every) as usize)); if remake > 0.0 && (t.elapsed().as_secs_f32() / remake) as i32 > made { made += 1; gfx::remake(); }
                for i in 0..2 { let rt = on[i].rt(); let (mut c, a) = ((0, 0), Instant::now()); unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c.0); rt.BeginDraw(); rt.Clear(None); } walls[i].under(&rt, 1920.0, 1080.0, &s, (1920, 1080), i == 1, 0, 90 + i); walls[i].rain(&rt, 1920.0, 1080.0, &s, true); let ok = gfx::end(&rt); unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c.1); } wall.push(a.elapsed().as_secs_f64() * 1000.0); cyc += c.1 - c.0;
                    if !ok { lost += 1; walls[i].forget(); on[i] = make(i); } }
                for (i, x) in seen.iter_mut().enumerate() { let n = SLOTS[i].frame.lock().unwrap().seq; if n != x.0 { x.3 = x.3.max(x.2.elapsed().as_secs_f32()); (x.0, x.1, x.2) = (n, x.1 + (n - x.0) as u32, Instant::now()); } }
                if wall.len() % 64 == 0 { most = most.max(gfx::used()); } turn += tick; if Instant::now() > turn { late += 1; while Instant::now() > turn { turn += tick; lates += 1; } } while Instant::now() < turn { if turn - Instant::now() > Duration::from_millis(2) { std::thread::sleep(Duration::from_millis(1)); } else { std::thread::yield_now(); } } }
            let (all, n) = (t.elapsed().as_secs_f32(), wall.len()); let mut top: Vec<(f64, usize)> = wall.iter().cloned().zip(0..).collect(); top.sort_by(|a, b| b.0.total_cmp(&a.0)); let top: String = top.iter().take(8).map(|t| format!(" {:.1}", t.0)).collect(); wall.sort_by(f64::total_cmp); let at = |p: f64| wall[((n - 1) as f64 * p) as usize];
            println!("{what}: {n} frames, ms each {:.2}, middle {:.2}, 99 in 100 {:.2}, longest {:.2}, over 8 ms {} ({top}); {:.2} M cycles each; processor {:.1}%; memory {:.1} (most {most:.1}); video frames a second {:.1} + {:.1}, longest wait {:.2} + {:.2} s; surfaces made again {lost}; screen refreshes missed at {hz} Hz: {lates} in {late} places", wall.iter().sum::<f64>() / n as f64, at(0.5), at(0.99), at(1.0), wall.iter().filter(|w| **w > 8.0).count(), cyc as f64 / n as f64 / 1e6, (cpu() - c0) / all as f64 / 10.0, gfx::used(), seen[0].1 as f32 / all, seen[1].1 as f32 / all, seen[0].3, seen[1].3); };
        let v = |a: usize, b: Option<usize>| format!(r#"{{"wallVideo":"{}","wallFps":"0","wallAscii":"still","wallDust":"rain"{}}}"#, vids[a % vids.len()], b.map_or(String::new(), |b| format!(r#","wallOther":"own","wallVideo2":"{}""#, vids[b % vids.len()])));
        let none = r#"{"wallAscii":"still","wallDust":"rain"}"#.to_string();
        run("no video", 4.0, 99.0, 0.0, &|_| none.clone()); run("a video", 8.0, 99.0, 0.0, &|_| v(0, None)); gfx::give_back(); run("a video, handed back", 4.0, 99.0, 0.0, &|_| v(0, None)); if std::env::var("DUSKSCAPE_LOOPS").is_ok() { let one = |n: usize| if n % 3 == 2 { none.clone() } else { v(2 + n % 2, None) }; run("short ones going round", 20.0, 99.0, 0.0, &|_| v(2, None)); run("away 0.8 s and back", 60.0, 1.2, 0.0, &one); return; } run("two at once", 6.0, 99.0, 0.0, &|_| v(0, Some(1)));
        run("switched every 1.2 s", secs, 1.2, 0.0, &|n| v(n, Some(n * 7 + 1))); run("...and the connection made again every 2.9 s", secs, 1.7, 2.9, &|n| v(n, Some(n * 5 + 2))); run("settled", 4.0, 99.0, 0.0, &|_| v(0, None));
        { let (a, was) = (Instant::now(), gfx::used()); gfx::give_back_old(); let ms = a.elapsed().as_secs_f64() * 1000.0; std::thread::sleep(Duration::from_millis(300)); println!("the tidy a few seconds later: {ms:.1} ms, {was:.1} to {:.1}", gfx::used()); } run("...after it", 2.0, 99.0, 0.0, &|_| v(0, None)); if std::env::var("DUSKSCAPE_SHORT").is_ok() { return; } run("no video for 23 s", 23.0, 99.0, 0.0, &|_| none.clone()); gfx::give_back(); run("handed back", 1.0, 99.0, 0.0, &|_| none.clone()); assert!(!SLOTS[0].running.load(Relaxed) && !SLOTS[1].running.load(Relaxed));
    }
    // DUSKSCAPE_VID: windows moved to a new connection to the graphics card, or given new surfaces, take no more afterwards (told: as Task Manager counts, its "dedicated" and "local". A shared picture opened, drawn from and
    // closed stays in "dedicated" until the program ends, though its memory is free: a flaw in Windows' count, whatever way it is shared or closed)
    #[test] #[ignore]
    fn a_new_connection_leaves_nothing() {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        #[link(name = "kernel32")] extern "system" { fn GetCurrentProcessId() -> u32; }
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let told = || { let q = format!("Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -Filter \"Name LIKE 'pid_{}%'\" | % {{ '{{0:n1}}/{{1:n1}}' -f ($_.DedicatedUsage/1MB), ($_.LocalUsage/1MB) }}", unsafe { GetCurrentProcessId() }); String::from_utf8_lossy(&std::process::Command::new("powershell").args(["-NoProfile", "-Command", &q]).output().unwrap().stdout).split_whitespace().collect::<Vec<_>>().join(" ") };
        let hs = [0, 1].map(|_| unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()) }); let mut wins = hs.map(|h| gfx::surface(h, 1920, 1080, 1.0));
        let v = std::env::var("DUSKSCAPE_VID").unwrap().replace('\\', "/"); let mut walls = [Wall::default(), Wall::default()];
        let new = std::cell::Cell::new(false); let mut run = |what: &str, secs: f32, after: f32, fps: u32| { if new.get() { wins[0] = None; } else if after == 0.3 { wins[1] = None; } /* (after: when the first screen draws again) */ let s = J::parse(&format!(r#"{{"wallVideo":"{v}","wallFps":"{fps}","wallAscii":"still","wallDust":"rain"}}"#)); let t = Instant::now(); let mut lost = 0;
            while t.elapsed().as_secs_f32() < secs { for i in [1, 0] { if i == 0 && t.elapsed().as_secs_f32() < after { continue; } if wins[i].is_none() { wins[i] = gfx::surface(hs[i], 1920, 1080, 1.0); walls[i].forget(); } let rt = wins[i].as_ref().unwrap().rt(); unsafe { rt.BeginDraw(); rt.Clear(None); } walls[i].under(&rt, 1920.0, 1080.0, &s, (1920, 1080), i == 1, 0, 90 + i); walls[i].rain(&rt, 1920.0, 1080.0, &s, true); gfx::vivid(&rt, rect(0.0, 0.0, 1920.0, 1080.0), 1.5, 0.8); std::thread::sleep(Duration::from_millis(if gfx::left(&rt) { 30 } else { 0 })); /* (the rest of a page) */ if !gfx::end(&rt) { wins[i] = None; lost += 1; } } std::thread::sleep(Duration::from_millis(16)); }
            gfx::give_back(); std::thread::sleep(Duration::from_millis(300)); println!("{what}: {:.1}, told (dedicated/local) {}, lost {lost}, refused {}, kept as decoded {}", gfx::used(), told(), SLOTS[0].refused.load(Relaxed), SLOTS[0].frame.lock().unwrap().card.as_ref().is_some_and(|c| c.3 != 0)); gfx::used() };
        let first = run("playing", 3.0, 0.0, 200); let mut worst = 0.0f64; SEEN.store(true, Relaxed); // (from here only a connection that is made anew is made ready for the video, by `card` in gfx.rs)
        for _ in 0..2 { gfx::remake(); std::thread::sleep(Duration::from_secs(22)); worst = worst.max(run("lost, the video stopped and played again, the first screen drawn a second later", 3.0, 1.0, 200)); } // (its old surface can't have the new picture)
        for _ in 0..3 { for a in [0.0, 0.3] { new.set(a == 0.0); run("new surfaces", 0.6, a, 200); } } new.set(false);
        std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(1)); SLOTS[0].refused.store(true, Relaxed); std::thread::sleep(Duration::from_millis(150)); SLOTS[0].refused.store(false, Relaxed); }); run("refused for a moment", 3.0, 0.0, 100);
        gfx::remake(); let last = run("lost once more", 3.0, 0.0, 100); println!("first {first:.1}, worst {worst:.1}, last {last:.1}"); assert!(worst < first + 3.0 && last < first + 3.0);
    }
    // On the real graphics card, in a window never shown: every live wallpaper is the same picture beside the letters and the rain as without them, whichever came first, on the screen and on the taskbar; and they lie over it
    #[test] #[ignore]
    fn live_wallpapers_beside_letters_and_rain() {
        use windows::core::Interface; crate::nhome::FROZEN.store(true, Relaxed);
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        const ALL: [&str; 12] = ["tide", "veil", "lantern", "dune", "mist", "orbit", "halo", "strand", "ribbon", "molten", "petal", "nacre"]; const ROW: usize = 640 * 4;
        // (each on a thread of its own, so with a Direct2D of its own: '-' the wallpapers alone, '+' with letters and rain over them, '.' those over nothing, as they are before a wallpaper is chosen)
        let run = |order: &'static str| std::thread::spawn(move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } let (w, h) = (640.0, 360.0);
            let hwnd = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 640, 360, 0, 0, 0, std::ptr::null()) }; // (a popup never shown)
            let shown = gfx::surface(hwnd, 640, 360, 1.0).unwrap(); let win = shown.rt(); let dc: ID2D1DeviceContext = win.cast().unwrap(); let (mut wall, mut under) = (Wall::default(), Under::default());
            let (size, f) = (D2D_SIZE_U { width: 640, height: 360 }, unsafe { win.GetPixelFormat() }); let step = unsafe { win.CreateBitmap(size, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }) }.unwrap();
            let read = unsafe { dc.CreateBitmap(size, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }) }.unwrap();
            order.chars().map(|wet| ALL.map(|kind| { let s = J::parse(&format!(r#"{{"wallLive":"{}","extras":["taskbar"],"barLook":"glass"{}}}"#, if wet == '.' { "" } else { kind }, if wet != '-' { r#","wallAscii":"still","wallDust":"rain""# } else { "" }));
                let mut take = |bar: bool| unsafe { win.BeginDraw(); win.Clear(None); if bar { under.draw(&win, w, (0.0, 0.0), &s, false, 95); } else { wall.under(&win, w, h, &s, (640, 360), false, 0, 95); wall.rain(&win, w, h, &s, false); }
                    win.Flush(None, None).unwrap(); step.CopyFromRenderTarget(None, &win, None).unwrap(); let _ = win.EndDraw(None, None); read.CopyFromBitmap(None, &step, None).unwrap();
                    let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let px: Vec<u8> = (0..360).flat_map(|y| std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), ROW).to_vec()).collect(); read.Unmap().unwrap(); px };
                (take(false), take(true)) })).collect::<Vec<_>>()
        }).join().unwrap();
        let (alone, after, before) = (run("-"), run(".-+"), run("-+-")); let near = |a: &[u8], b: &[u8]| a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) < 3); let mut bad = vec![];
        for (i, kind) in ALL.iter().enumerate() { let a = &alone[0][i].0;
            for (what, ok) in [("draws nothing", a.chunks(4).filter(|c| c[..3].iter().any(|v| *v > 40)).count() > 640 * 36), ("is another one's picture", (0..i).all(|n| !near(a, &alone[0][n].0))),
                ("wrong once the letters and the rain are in use", near(a, &after[1][i].0)), ("wrong before them", near(a, &before[0][i].0)), ("wrong after them again", near(a, &before[2][i].0)),
                ("no letters and rain over it", !near(a, &after[2][i].0)), ("letters and rain not the same in both orders", near(&after[2][i].0, &before[1][i].0)),
                ("wrong on the taskbar", [&alone[0][i], &after[1][i], &before[0][i], &before[2][i]].iter().all(|p| near(&a[352 * ROW..], &p.1[352 * ROW..])))] { if !ok { bad.push(format!("{kind}: {what}")); } } }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
    // A PC with no graphics card that can: the processor draws every window (WARP). The background with rain, letters, stronger colours, a live wallpaper looks as it does on the card, in both of two windows, and nothing goes wrong on the way (a few drops of the rain land elsewhere, rounded otherwise: about 1 in 100 pixels); asking for video there is a plain no, and takes no lock
    #[test] #[ignore]
    fn without_a_graphics_card_it_looks_the_same() {
        crate::nhome::FROZEN.store(true, Relaxed); const SETS: [&str; 7] = ["{}", r#"{"wallDust":"rain"}"#, r#"{"wallAscii":"still"}"#, r#"{"wallAscii":"still","wallAsciiVivid":150,"wallDust":"rain"}"#, r#"{"wallAscii":"flicker","wallDust":"rain"}"#, r#"{"wallLive":"halo"}"#, r#"{"wallLive":"halo","wallAscii":"still","wallDust":"rain"}"#];
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let run = |none: bool| std::thread::spawn(move || unsafe { gfx::NO_CARD.with(|n| n.set(none)); let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            let wins = [(), ()].map(|_| gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()), 1920, 1080, 1.0).unwrap()); gfx::warm_video(); if none { assert!(gfx::for_video().is_none() && !gfx::locked()); }
            let look = |rt: &ID2D1RenderTarget| { let (dc, z, f) = (rt.cast::<ID2D1DeviceContext>().unwrap(), rt.GetPixelSize(), rt.GetPixelFormat()); let b = rt.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }).unwrap(); b.CopyFromRenderTarget(None, rt, None).unwrap(); let read = dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap(); read.CopyFromBitmap(None, &b, None).unwrap();
                let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let v = (0..1080).flat_map(|y| std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), 1920 * 4).to_vec()).collect::<Vec<u8>>(); read.Unmap().unwrap(); v };
            let out = SETS.map(|s| { let s = J::parse(s); let mut walls = [(), ()].map(|_| Wall { bytes: std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../gallery/themes/sky-islands/screenshot.jpg")).unwrap(), fit: "fill".into(), ..Default::default() }); let (t, mut out) = (Instant::now(), vec![]);
                for turn in 0..2 { for (i, x) in wins.iter().enumerate() { let rt = x.rt(); rt.BeginDraw(); rt.Clear(None); walls[i].under(&rt, 1920.0, 1080.0, &s, (1920, 1080), i == 1, 0, 80 + i); walls[i].over(&rt, 1920.0, 1080.0, &s); walls[i].rain(&rt, 1920.0, 1080.0, &s, false); gfx::vivid(&rt, rect(0.0, 0.0, 1920.0, 1080.0), 1.3, 0.9); assert!(rt.Flush(None, None).is_ok());
                    if turn == 1 { out.push(look(&rt)); } assert!(gfx::end(&rt)); } } (out, t.elapsed().as_millis()) });
            { let (a, b) = (wins[0].rt(), wins[1].rt()); let bmp = gfx::bitmap(&a, &gfx::decode(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../gallery/themes/sky-islands/screenshot.jpg")).unwrap(), Some((1920, 1080)), None).unwrap(), 1.0).unwrap(); a.BeginDraw(); a.Clear(None); gfx::draw(&a, &bmp, rect(0.0, 0.0, 1920.0, 1080.0), 1.0); gfx::hand(&a, 7); assert!(gfx::handed(&b, 7) && !gfx::handed(&b, 8) && !gfx::handed(&a, 7)); // (one window's background left in the other's frame)
              b.BeginDraw(); b.Flush(None, None).unwrap(); let (x, y) = (look(&a), look(&b)); assert!(x == y && x.iter().filter(|v| **v > 60).count() > 1_000_000); assert!(gfx::end(&a) && gfx::end(&b)); }
            if let Some(v) = std::env::var("DUSKSCAPE_VID").ok().filter(|_| none) { let s = J::parse(&format!(r#"{{"wallVideo":"{}","wallFps":"30"}}"#, v.replace('\\', "/"))); let mut wall = Wall::default(); let (t, rt) = (Instant::now(), wins[0].rt()); let mut n = 0; // (and a video: through memory, as ever)
                while n < 10 && t.elapsed().as_secs() < 15 { rt.BeginDraw(); rt.Clear(None); let was = wall.vid.as_ref().map_or(0, |v| v.1); wall.under(&rt, 1920.0, 1080.0, &s, (1920, 1080), false, 0, 85); if wall.vid.as_ref().is_some_and(|v| v.1 != was) { n += 1; if n == 10 { rt.Flush(None, None).unwrap(); assert!(look(&rt).iter().filter(|v| **v > 60).count() > 100_000); } } assert!(gfx::end(&rt)); std::thread::sleep(Duration::from_millis(5)); }
                println!("a video: {n} frames in {} ms", t.elapsed().as_millis()); assert!(n == 10); }
            out }).join().unwrap();
        let (card, none) = (run(false), run(true)); let mut bad = vec![];
        for (n, s) in SETS.iter().enumerate() { for i in 0..2 { let (a, b) = (&card[n].0[i], &none[n].0[i]); let (mut off, mut most, mut sum) = (0, 0u8, 0u64); for (p, q) in a.chunks(4).zip(b.chunks(4)) { let e = (0..3).map(|k| p[k].abs_diff(q[k])).max().unwrap(); most = most.max(e); sum += e as u64; if e > 8 { off += 1; } }
            println!("{s} window {i}: over 8 off {off} of 2073600, most {most}, average {:.3}; the card's {} ms, without {} ms", sum as f64 / 2073600.0, card[n].1, none[n].1); if off > 2073600 / if s.contains("rain") { 50 } else { 1000 } || a.iter().filter(|v| **v > 60).count() < 100_000 { bad.push(format!("{s} window {i}: {off}")); } } }
        assert!(bad.is_empty(), "{bad:?}");
    }
    // On the real graphics card, in a window never shown: covered before its video's first frame came, a window lets go of the picture shown until then, and uncovered shows the same one again or the video; a still picture stays (DUSKSCAPE_TEST_VIDEO, as below)
    #[test] #[ignore]
    fn a_covered_window_keeps_no_picture_under_a_video() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let shown = gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()), 1920, 1080, 1.0).unwrap(); let rt = shown.rt();
        let still = J::parse("{}"); let s = J::parse(&format!(r#"{{"wallVideo":"{}","wallFps":"30"}}"#, std::env::var("DUSKSCAPE_TEST_VIDEO").unwrap().replace('\\', "/")));
        let mut wall = Wall { bytes: std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../gallery/themes/sky-islands/screenshot.jpg")).unwrap(), fit: "fill".into(), ..Default::default() };
        let draw = |wall: &mut Wall, s: &J| { rt.BeginDraw(); rt.Clear(None); let drew = wall.under(&rt, 1920.0, 1080.0, s, (1920, 1080), false, 0, 96); assert!(gfx::end(&rt)); drew };
        assert!(draw(&mut wall, &still) && wall.pic.is_some()); wall.rest(&still, false); assert!(wall.pic.is_some());
        let left = || { gfx::give_back(); std::thread::sleep(Duration::from_millis(300)); gfx::used() }; let full = left(); wall.rest(&s, false); assert!(wall.pic.is_none()); let after = left(); println!("{full:.1} -> {after:.1} MB"); assert!(full - after > 7.0);
        assert!(draw(&mut wall, &s) && (wall.pic.is_some() || wall.vid.is_some())); // (there again at once)
        let t = Instant::now(); while wall.vid.is_none() && t.elapsed().as_secs() < 5 { std::thread::sleep(Duration::from_millis(30)); draw(&mut wall, &s); } assert!(wall.vid.is_some() && wall.pic.is_none());
        wall.rest(&s, false); assert!(wall.vid.is_some()); assert!(draw(&mut wall, &s) && wall.pic.is_none()); // (the video itself stays)
    } }
    // a frame kept on the graphics card is the very frame that came through memory, and still is while later ones are decoded (as below, DUSKSCAPE_TEST_VIDEO)
    #[test] #[ignore]
    fn a_video_frame_stays_on_the_card() { unsafe {
        use super::*; use windows::Win32::Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*};
        let p = std::env::var("DUSKSCAPE_TEST_VIDEO").expect("DUSKSCAPE_TEST_VIDEO");
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
        let mut d = None; D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED, None, D3D11_SDK_VERSION, Some(&mut d), None, None).unwrap(); let d: ID3D11Device = d.unwrap(); let x = d.GetImmediateContext().unwrap(); // (as gfx.rs's)
        let r = open(&(p, 960, 540, 0), true).unwrap(); let (mut card, mut px, mut n) = (None, vec![], 0);
        let read = || { let (mut fl, mut ts, mut s) = (0u32, 0i64, None::<IMFSample>); r.r.ReadSample(VIDEO, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s)).unwrap(); s };
        while n < 60 { let Some(s) = read() else { continue }; n += 1;
            assert!(copy_out(&s, r.w, r.h, &mut px)); keep_on_card(&s, r.w, r.h, &mut card, None, false).expect("kept"); drop(s); if n % 5 == 0 { read(); }
            let mut t = None::<ID3D11Texture2D>; d.OpenSharedResource(windows::Win32::Foundation::HANDLE(card.as_ref().unwrap().end as _), &mut t).unwrap(); let t = t.unwrap(); let m: IDXGIKeyedMutex = t.cast().unwrap(); assert!(lock(&m) == 0, "frame {n}");
            let mut c = D3D11_TEXTURE2D_DESC::default(); t.GetDesc(&mut c); (c.Usage, c.BindFlags, c.CPUAccessFlags, c.MiscFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0); let mut st = None; d.CreateTexture2D(&c, None, Some(&mut st)).unwrap(); let st = st.unwrap(); x.CopyResource(&st, &t); m.ReleaseSync(0).unwrap();
            let mut g = D3D11_MAPPED_SUBRESOURCE::default(); x.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut g)).unwrap(); let row = r.w as usize * 4;
            for y in 0..r.h as usize { assert!(std::slice::from_raw_parts((g.pData as *const u8).add(y * g.RowPitch as usize), row) == &px[y * row..(y + 1) * row], "frame {n}, row {y}"); } x.Unmap(&st, 0); }
    } }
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
