// Animations, one small store for every window: values that glide to where they were told to go (a "tween": from, to,
// since, how long) with the mockup's soft ease-out, cubic-bezier(.2,.8,.2,1). Drawing code asks `to(key, target, secs)`
// each frame and draws what comes back; the logical state (what a click did) is never delayed. A window's tick asks
// `active(owner)` and redraws only while one of its own is still moving, so nothing is drawn at rest.
// Settings: Full / Subtle (fades only, shorter, nothing moves: `slide` jumps) / Off. Snapshots are frozen at the end
// state ("--anim-at 0.5": half way instead, for looking at one mid-flight).
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Full, Subtle, Off }

#[derive(Clone, Copy)]
struct Tween { from: f32, to: f32, at: Instant, secs: f32, owner: u8, curve: u8 } // curve: 0 soft ease-out, 1 aniv2, 2 aniv2 with a pull-back (see `shape`)
impl Tween {
    fn done(&self, now: Instant) -> bool { self.from == self.to || now.duration_since(self.at).as_secs_f32() >= self.secs }
    fn value(&self, now: Instant) -> f32 {
        if self.done(now) { return self.to; }
        self.from + (self.to - self.from) * shape(self.curve, now.duration_since(self.at).as_secs_f32() / self.secs)
    }
}
// amp: the "aniv2" setting (Full's movement, with the aniv2 curve); kick: the next `to` is something that moves (`slide`), so it may pull back first
pub struct Store { tweens: HashMap<u64, Tween>, mode: Mode, quiet: bool, owner: u8, scope: u64, frozen: Option<f32>, amp: bool, kick: bool, speed: f32 } // (speed: the "Animation speed" setting, 1 = as made)
impl Default for Store { fn default() -> Store { Store { tweens: HashMap::new(), mode: Mode::Full, quiet: false, owner: 0, scope: 0, frozen: None, amp: false, kick: false, speed: 1.0 } } }
impl Store {
    fn still(&self) -> bool { self.mode == Mode::Off || self.quiet }
    fn takes(&self, secs: f32) -> f32 { (if self.mode == Mode::Subtle { secs * 0.6 } else if self.amp { secs * 1.4 } else { secs }) / self.speed } // (aniv2 takes longer: its burst is under a third of the time)
    fn curve(&self) -> u8 { if !self.amp { 0 } else if self.kick { 2 } else { 1 } }
    // glide towards `target`; the value to draw now. Seen for the first time: already there (nothing animates in from nowhere).
    pub fn to(&mut self, key: u64, target: f32, secs: f32, now: Instant) -> f32 {
        let (owner, still, frozen, curve) = (self.owner, self.still(), self.frozen, self.curve());
        let secs = self.takes(secs);
        if self.tweens.len() > 400 { self.tweens.retain(|_, t| !t.done(now) || now.saturating_duration_since(t.at).as_secs_f32() < 1.0); } // (ones settled a while ago are forgotten, not an entrance just set to its start: seen again, they start where they should be)
        let t = self.tweens.entry(key).or_insert(Tween { from: target, to: target, at: now, secs, owner, curve });
        t.owner = owner;
        if let Some(p) = frozen { let v = t.from + (target - t.from) * shape(curve, p); if p >= 1.0 { t.from = target; t.to = target; } return v; } // (a snapshot: no clock)
        if still || secs <= 0.0 { *t = Tween { from: target, to: target, at: now, secs, owner, curve }; return target; }
        if t.to != target { *t = Tween { from: t.value(now), to: target, at: now, secs, owner, curve }; } // told somewhere else mid-flight: on from where it is
        t.value(now)
    }
    // put it at `v` at once (the start of an entrance: `set(key, 0.0)` when it opens, `to(key, 1.0, ..)` when drawn)
    pub fn set(&mut self, key: u64, v: f32, now: Instant) { let owner = self.owner; self.tweens.insert(key, Tween { from: v, to: v, at: now, secs: 0.0, owner, curve: 0 }); }
    // an entrance to 1 like `to`, but how far along it is in TIME (0..1, not eased): for one that waits its turn (`after`)
    fn along(&mut self, key: u64, secs: f32, now: Instant) -> f32 {
        let (owner, still, frozen, curve) = (self.owner, self.still(), self.frozen, self.curve());
        let secs = self.takes(secs);
        let t = self.tweens.entry(key).or_insert(Tween { from: 1.0, to: 1.0, at: now, secs, owner, curve });
        t.owner = owner;
        if let Some(p) = frozen { let v = if t.from == 1.0 { 1.0 } else { p }; if p >= 1.0 { t.from = 1.0; t.to = 1.0; } return v; } // (a snapshot: no clock)
        if still || secs <= 0.0 { *t = Tween { from: 1.0, to: 1.0, at: now, secs, owner, curve }; return 1.0; }
        if t.to != 1.0 { *t = Tween { from: t.from, to: 1.0, at: now, secs, owner, curve }; }
        if t.done(now) { 1.0 } else { now.duration_since(t.at).as_secs_f32() / t.secs }
    }
    // (quiet: only for the window that said so; another one's fade went on being asked about, and stopped half way)
    pub fn active(&self, owner: u8, now: Instant) -> bool { self.frozen.is_none() && self.mode != Mode::Off && !(self.quiet && self.owner == owner) && self.tweens.values().any(|t| t.owner == owner && !t.done(now)) }
}

thread_local! { static STORE: RefCell<Store> = RefCell::default(); }
fn key(k: impl Hash) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); k.hash(&mut h); h.finish() }

// the windows that animate (each redraws only for its own)
pub const HOME: u8 = 1; pub const BAR: u8 = 2; pub const POP: u8 = 3; pub const BACK: u8 = 4; pub const PREV: u8 = 5;
// ...and one of several alike, by its monitor: a hover on one screen's taskbar had every other screen's drawn again for each of its frames
pub fn of(kind: u8, monitor: usize) -> u8 { kind + 8 * (monitor as u8 & 31) }
// A window starts drawing: the tweens asked for from here on are its own, told apart from another screen's at the same
// spot by `scope` (the page shown); `quiet`: covered by another window or a game, so everything jumps to its end.
pub fn begin(owner: u8, scope: impl Hash, quiet: bool) { let k = key((owner, scope)); STORE.with(|s| { let mut s = s.borrow_mut(); s.owner = owner; s.quiet = quiet; s.scope = k; }); }
// a key for a control that has no name of its own: where it is drawn, on the screen being drawn (see begin)
pub fn here(what: &str, r: &crate::gfx::Rect) -> u64 { key((STORE.with(|s| s.borrow().scope), what, r.left.round() as i32, r.top.round() as i32)) }
// ...and a part of that screen (a section, a tab) that has the same spots as another
pub fn within(part: impl Hash) { let k = key((STORE.with(|s| s.borrow().scope), part)); STORE.with(|s| s.borrow_mut().scope = k); }
pub fn to(k: impl Hash, target: f32, secs: f32) -> f32 { let k = key(k); STORE.with(|s| s.borrow_mut().to(k, target, secs, Instant::now())) }
// ...for something that moves (a knob, a highlight): Subtle keeps the fades and drops the movement
pub fn slide(k: impl Hash, target: f32, secs: f32) -> f32 {
    if mode() != Mode::Full { return target; }
    let k = key(k);
    STORE.with(|s| { let mut s = s.borrow_mut(); s.kick = true; let v = s.to(k, target, secs, Instant::now()); s.kick = false; v })
}
pub fn set(k: impl Hash, v: f32) { let k = key(k); STORE.with(|s| s.borrow_mut().set(k, v, Instant::now())) }
// one of several that come in one after another: waits `wait` seconds of the `total` (the same for all of them, so they
// keep their order), then glides in over `secs`. Started with `set(k, 0.0)` as above; 0..1, eased
pub fn after(k: impl Hash, wait: f32, secs: f32, total: f32) -> f32 { let k = key(k); let p = STORE.with(|s| s.borrow_mut().along(k, total, Instant::now())); ease(((p * total - wait) / secs).clamp(0.0, 1.0)) }
// an entrance that started with `set(k, 0.0)`: how far in it is (0..1), and how far it still has to travel of `px`
pub fn enter(k: impl Hash, secs: f32, px: f32) -> (f32, f32) { let t = to(k, 1.0, secs); (t, if mode() == Mode::Full { (1.0 - t) * px } else { 0.0 }) }
// A list the wheel moved glides there instead of jumping: `nudge(k, old - new)` in the wheel handler, and the list is drawn
// at its scroll + `glide(k)` (how far it still is behind; 0 at rest). Anything else that moves a list (a new tab, an arrow
// key) still jumps. Touchpads send tiny steps that are smooth already: those are not slowed.
pub fn nudge(k: impl Hash, by: f32) {
    if mode() != Mode::Full || by.abs() < 24.0 { return; }
    let (k, now) = (key(k), Instant::now());
    STORE.with(|s| { let mut s = s.borrow_mut(); let left = s.tweens.get(&k).map_or(0.0, |t| t.value(now)); s.set(k, left + by, now); });
}
pub fn glide(k: impl Hash) -> f32 { to(k, 0.0, 0.18) }
pub fn active(owner: u8) -> bool { STORE.with(|s| s.borrow().active(owner, Instant::now())) }
// a frame took `d` longer than it should (a new page laying itself out, a cover read): what is moving waits that long
// instead of jumping ahead, so a slow first frame is not a visible skip
pub fn hold(owner: u8, d: Duration) { hold_since(owner, Instant::now(), d) }
// ...all that was still moving at `seen` (the last frame shown), also what the clock has finished since; not what began after it, and never into the future: one that began late in a slow frame stood still for as long again
pub fn hold_since(owner: u8, seen: Instant, d: Duration) { let now = Instant::now(); STORE.with(|s| { for t in s.borrow_mut().tweens.values_mut() { if t.owner == owner && t.at <= seen && !t.done(seen) { t.at = (t.at + d).min(now); } } }) }
// when the event loop should wake for the next frame: a screen refresh from now while anything at all is moving, else never
pub fn wake() -> Option<Instant> { let now = Instant::now(); STORE.with(|s| { let s = s.borrow(); s.frozen.is_none() && s.mode != Mode::Off && s.tweens.values().any(|t| !t.done(now)) }).then(|| now + frame()) }
pub fn mode() -> Mode { STORE.with(|s| s.borrow().mode) }
pub fn on() -> bool { STORE.with(|s| { let s = s.borrow(); s.mode != Mode::Off && s.frozen != Some(1.0) }) } // worth preparing an animation at all?
pub fn freeze(at: f32) { STORE.with(|s| s.borrow_mut().frozen = Some(at.clamp(0.0, 1.0))); }
// The "Animations" setting; never chosen: Full, whatever Windows' own "Animation effects" says (the owner's choice, 2026-12-29).
pub fn set_mode(setting: &str, speed: &str) {
    let m = match setting { "subtle" => Mode::Subtle, "off" => Mode::Off, _ => Mode::Full };
    STORE.with(|s| { let mut s = s.borrow_mut(); s.mode = m; s.amp = setting == "aniv2"; s.speed = speed.parse().unwrap_or(1.0f32).clamp(0.25, 4.0); });
}
pub fn speed() -> f32 { STORE.with(|s| s.borrow().speed) } // for code that times itself
pub fn mode_name() -> &'static str { match mode() { Mode::Full if amp() => "aniv2", Mode::Full => "full", Mode::Subtle => "subtle", Mode::Off => "off" } }
fn amp() -> bool { STORE.with(|s| s.borrow().amp) }
// the curve for code that times itself (staggered fly-ins, the toast, the taskbar's slide): aniv2's when that is picked
pub fn ease(t: f32) -> f32 { shape(if amp() { 1 } else { 0 }, t) }
// One frame of the screen (its refresh rate, kept in HZ): how soon a window that is animating wakes again, so it never
// draws faster than the screen shows.
pub fn frame() -> Duration { Duration::from_micros(1_000_000 / HZ.with(|h| h.get()) as u64) }
thread_local! { static HZ: std::cell::Cell<u32> = std::cell::Cell::new(screen_hz()); }
fn screen_hz() -> u32 {
    #[link(name = "gdi32")] extern "system" { fn GetDeviceCaps(dc: isize, what: i32) -> i32; }
    unsafe { let dc = crate::GetDC(0); let hz = GetDeviceCaps(dc, 116); crate::ReleaseDC(0, dc); if (30..=360).contains(&hz) { hz as u32 } else { 60 } } // 116 = VREFRESH
}
// read again with the monitors (main.rs): another rate picked in Windows, or another screen, changes it while duskscape. runs
pub fn read_hz() { HZ.with(|h| h.set(screen_hz())); }

// how many screen refreshes each frame of something that moves all song long lasts, to come nearest `per_sec` frames a second (143 Hz, 120 wanted: 1)
pub fn refreshes(per_sec: f64) -> u32 { nearest(frame(), per_sec) }
fn nearest(f: Duration, per_sec: f64) -> u32 { (1.0 / per_sec / f.as_secs_f64()).round().max(1.0) as u32 }
// how soon after the last such frame the next may be drawn, when main.rs waits for those refreshes itself: well before the last of them, so one that comes early is not skipped
pub fn paced(n: u32) -> Duration { frame() * n - frame() * 3 / 4 }

// A whole window this solid (0..1), for the small ones that fade in and out as one (menus, the previews).
pub fn window_alpha(hwnd: isize, a: f32) {
    thread_local! { static LAST: std::cell::RefCell<std::collections::HashMap<isize, u8>> = Default::default(); } // the alpha last set per window: unchanged = no call
    let al = (a.clamp(0.0, 1.0) * 255.0) as u8;
    unsafe {
        let ex = crate::GetWindowLongPtrW(hwnd, -20);
        let fresh = ex & 0x0008_0000 == 0; // (also covers a window handle that came back as a new window)
        if fresh { crate::SetWindowLongPtrW(hwnd, -20, ex | 0x0008_0000); } // "layered": may be see-through as a whole
        if !fresh && LAST.with(|l| l.borrow().get(&hwnd) == Some(&al)) { return; }
        crate::SetLayeredWindowAttributes(hwnd, 0, al, 2);
        LAST.with(|l| { l.borrow_mut().insert(hwnd, al); });
    }
}
// A change shown as a crossfade: the frame that was on screen just before it is kept as a picture and drawn over the
// new one, fading away. `ask` when something changed (any time); `begin` right after BeginDraw and `end` last before
// EndDraw, every frame. Nothing is kept at rest.
#[derive(Default)]
pub struct Fade { old: Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap>, want: Option<f32>, secs: f32, drawn: usize, pub glitch: bool, born: Option<Instant> } // (glitch: Style "Neon", the old frame torn into strips instead of fading)
impl Fade {
    pub fn reset(&mut self) { self.drawn = 0; self.old = None; } // a new surface: no frame of its own yet (a freed one's address can come back, so `drawn` alone was fooled)
    pub fn holds(&self) -> bool { self.old.is_some() } // (over, but the old frame is still kept, a trace of it on screen: one more frame lets both go)
    pub fn at(&self, key: impl Hash) -> f32 { to(key, 1.0, self.secs) } // how far along it is (asked between `begin` and `end`, while it `holds`)
    pub fn hold(&mut self) { self.want = None; self.old = None; } // (a slider being dragged: no fade, or the old frame's knob trailed behind the mouse as after-images)
    pub fn ask(&mut self, secs: f32) { if on() { self.want = Some(self.want.map_or(secs, |s| s.max(secs))); } }
    pub fn begin(&mut self, rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget, key: impl Hash, quiet: bool) {
        use windows::core::Interface;
        let (same, Some(secs)) = (self.drawn == rt.as_raw() as usize, self.want.take()) else { return }; // (a new surface holds no frame yet)
        if quiet || !same { return; }
        self.old = None; // (let go first: the new copy can use its memory)
        if let Some(b) = crate::gfx::last_frame(rt) { self.old = Some(b); self.secs = if self.glitch && mode() == Mode::Full { secs.max(0.26) } else { secs }; self.born = Some(Instant::now()); set(key, 0.0); }
    }
    pub fn end(&mut self, rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget, key: impl Hash, area: crate::gfx::Rect) {
        use windows::core::Interface;
        self.drawn = rt.as_raw() as usize;
        if self.old.is_none() { return; }
        let t = to(key, 1.0, self.secs);
        match &self.old {
            Some(b) if t < 1.0 && self.glitch && mode() == Mode::Full => { let tick = STORE.with(|s| s.borrow().frozen).map_or_else(|| self.born.map_or(0, |i| (i.elapsed().as_millis() / 40) as u32), |_| 3); crate::neon::glitch(rt, b, area, t, tick) } // (a new tear every 40ms; a snapshot: always the same one)
            Some(b) if t < 1.0 => crate::gfx::draw(rt, b, area, 1.0 - t), _ => self.old = None }
    }
}

// A CSS cubic-bezier(x1, y1, x2, y2) at time t (0..1): the curve's x found by halving, its y returned.
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let bez = |a: f32, b: f32, s: f32| 3.0 * a * s * (1.0 - s) * (1.0 - s) + 3.0 * b * s * s * (1.0 - s) + s * s * s;
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..12 { let mid = (lo + hi) / 2.0; if bez(x1, x2, mid) < t { lo = mid; } else { hi = mid; } }
    bez(y1, y2, (lo + hi) / 2.0)
}
pub fn ease_out(t: f32) -> f32 { if t <= 0.0 { 0.0 } else if t >= 1.0 { 1.0 } else { bezier(0.2, 0.8, 0.2, 1.0, t) } }
// "aniv2": the shape of a well-timed game animation, a weapon's swing, as a 0..1 curve, fitted to UI changes 5x shorter than
// the swing. A quick snap into a "load" (first 10% of the time, visible at once), a short hold that keeps creeping and
// speeds up (to 25%), a burst with no ease into it (to 55%), a brake about three times slower, then a quiet settle.
// The swing's own 24% near-still hold and 14% burst read as a freeze then a jump-cut at 0.2 s (the burst was 1-2 frames).
// Fades and colours load forwards (never outside 0..1); things that move (`slide`, curve 2) pull back first, the
// anticipation, far enough to be seen (the old 5-7% was about 1px on a page's 20px rise).
fn amp_curve(back: bool, t: f32) -> f32 {
    let (load, held, hit) = if back { (-0.12, -0.15, 0.88) } else { (0.10, 0.18, 0.88) };
    if t <= 0.0 { 0.0 } else if t >= 1.0 { 1.0 }
    else if t < 0.10 { load * (1.0 - (std::f32::consts::PI * t / 0.10).cos()) / 2.0 }        // snap: fast in the middle, easing into the load
    else if t < 0.25 { let u = (t - 0.10) / 0.15; load + (held - load) * (0.4 * u + 0.6 * u * u) } // hold: never still, faster every frame
    else if t < 0.55 { held + (hit - held) * (t - 0.25) / 0.30 }                              // burst: full speed from its first frame
    else { let u = (t - 0.55) / 0.45; hit + (1.0 - hit) * (1.0 - (1.0 - u).powi(3)) }         // brake, then a quiet settle
}
fn shape(curve: u8, t: f32) -> f32 { match curve { 1 => amp_curve(false, t), 2 => amp_curve(true, t), _ => ease_out(t) } }
pub fn mix(a: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F, b: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F, t: f32) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
    windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ms(n: u64) -> Duration { Duration::from_millis(n) }
    // the frame drawn once it is over: the old picture let go, nothing of it left on screen
    #[test]
    fn a_fade_ends_with_nothing_left() { unsafe {
        use crate::gfx::{fill, offscreen, rect, rgba}; let all = rect(0.0, 0.0, 16.0, 16.0); let (keep, rt) = offscreen(16, 16, 1.0).unwrap(); let mut f = Fade::default();
        let frame = |f: &mut Fade, c: u8| { rt.BeginDraw(); begin(77, 0, false); f.begin(&rt, "t.fade", false); fill(&rt, all, 0.0, rgba(c, c, c, 1.0)); f.end(&rt, "t.fade", all); rt.EndDraw(None, None).unwrap(); let mut px = vec![0u8; 1024]; keep.CopyPixels(std::ptr::null(), 64, &mut px).unwrap(); px[0] };
        frame(&mut f, 0); f.ask(0.1); assert!(!f.holds());
        let mid = frame(&mut f, 255); assert!(f.holds() && mid < 255, "{mid}"); while active(77) { frame(&mut f, 255); std::thread::sleep(ms(5)); }
        assert_eq!(frame(&mut f, 255), 255); assert!(!f.holds());
    } }
    #[test]
    fn frames_fit_the_screen() { let n = |hz: u64, want| nearest(Duration::from_micros(1_000_000 / hz), want); assert_eq!([n(60, 120.0), n(143, 120.0), n(165, 120.0), n(240, 120.0), n(270, 120.0), n(143, 60.0), n(60, 30.0)], [1, 1, 1, 2, 2, 2, 2]); }
    #[test]
    fn reaches_its_target_and_settles() {
        let (mut s, t0) = (Store::default(), Instant::now());
        assert_eq!(s.to(1, 0.0, 0.2, t0), 0.0);                 // first seen: already there
        assert!(!s.active(0, t0));
        assert_eq!(s.to(1, 1.0, 0.2, t0), 0.0);                 // told to go: starts from where it was
        assert!(s.active(0, t0 + ms(100)) && !s.active(9, t0 + ms(100))); // (only its own window's)
        assert_eq!(s.to(1, 1.0, 0.2, t0 + ms(200)), 1.0);
        assert_eq!(s.to(1, 1.0, 0.2, t0 + ms(5000)), 1.0);
        assert!(!s.active(0, t0 + ms(200)));                    // settled: nothing left to draw
    }
    #[test]
    fn the_speed_setting() {
        let (mut s, t0) = (Store::default(), Instant::now()); s.speed = 0.5;
        s.to(1, 0.0, 0.2, t0); s.to(1, 1.0, 0.2, t0);
        assert!(s.active(0, t0 + ms(390)) && !s.active(0, t0 + ms(410))); // half as fast: twice as long
    }
    #[test]
    fn never_goes_backwards_or_past_the_end() {
        let (mut s, t0) = (Store::default(), Instant::now());
        s.to(1, 0.0, 0.4, t0);
        let mut last = 0.0;
        for i in 0..=40 { let v = s.to(1, 1.0, 0.4, t0 + ms(i * 10)); assert!(v >= last && v <= 1.0, "{i}: {v} after {last}"); last = v; }
        assert_eq!(last, 1.0);
        assert!(s.to(2, 5.0, 0.4, t0) == 5.0 && s.to(2, 3.0, 0.4, t0 + ms(100)) > 3.0); // (down as well as up)
    }
    #[test]
    fn retargets_from_where_it_is() {
        let (mut s, t0) = (Store::default(), Instant::now());
        s.to(1, 0.0, 0.2, t0); s.to(1, 1.0, 0.2, t0);
        let mid = s.to(1, 1.0, 0.2, t0 + ms(60));
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(s.to(1, 0.0, 0.2, t0 + ms(60)), mid);        // turned round mid-flight: no jump
        let back = s.to(1, 0.0, 0.2, t0 + ms(100));
        assert!(back < mid && back > 0.0);
        assert_eq!(s.to(1, 0.0, 0.2, t0 + ms(260)), 0.0);
    }
    #[test]
    fn off_quiet_and_snapshots_jump_to_the_end() {
        let t0 = Instant::now();
        for which in 0..3 {
            let mut s = Store::default();
            match which { 0 => s.mode = Mode::Off, 1 => s.quiet = true, _ => s.frozen = Some(1.0) }
            s.set(1, 0.0, t0);
            assert_eq!(s.to(1, 1.0, 0.3, t0), 1.0);
            assert!(!s.active(0, t0));
        }
        let mut s = Store { owner: 2, ..Store::default() };           // a covered window (1) drawn in between: the other one's fade goes on
        s.set(1, 0.0, t0); s.to(1, 1.0, 0.3, t0);
        s.owner = 1; s.quiet = true;
        assert!(s.active(2, t0 + ms(100)) && !s.active(1, t0 + ms(100)));
        let mut s = Store { frozen: Some(0.5), ..Store::default() };  // "--anim-at 0.5": an entrance half way, however often it is drawn
        s.set(1, 0.0, t0);
        let v = s.to(1, 1.0, 0.3, t0);
        assert!(v > 0.5 && v < 1.0 && s.to(1, 1.0, 0.3, t0 + ms(900)) == v);
    }
    #[test]
    fn a_wheeled_list_catches_up() {
        nudge("t", 100.0);
        assert!((glide("t") - 100.0).abs() < 1.0);              // drawn where it was...
        nudge("t", 100.0);
        assert!(glide("t") > 150.0);                            // ...another notch adds to what is left
        std::thread::sleep(ms(200));
        assert_eq!(glide("t"), 0.0);                            // ...and ends where the wheel put it
        nudge("t", 5.0);
        assert_eq!(glide("t"), 0.0);                            // a touchpad's small step is not slowed
    }
    #[test]
    fn every_monitor_has_an_owner_of_its_own() {
        let all: std::collections::HashSet<u8> = (0..32).flat_map(|m| [of(BAR, m), of(BACK, m)]).collect();
        assert!(all.len() == 64 && [HOME, POP, PREV].iter().all(|o| !all.contains(o)));
    }
    #[test]
    fn the_curve_is_an_ease_out() {
        assert_eq!((ease_out(0.0), ease_out(1.0)), (0.0, 1.0));
        assert!(ease_out(0.25) > 0.5 && ease_out(0.5) > 0.85); // quick at first, soft at the end
        assert!((bezier(0.25, 0.1, 0.25, 1.0, 0.5) - 0.8024).abs() < 0.01); // CSS "ease", as the taskbar's slide uses it
    }
    #[test]
    fn aniv2_has_the_gold_standard_rhythm() {
        let speed = |back, t: f32| (amp_curve(back, t + 0.01) - amp_curve(back, t)) / 0.01;
        for back in [false, true] {
            assert!(amp_curve(back, 0.0) == 0.0 && amp_curve(back, 1.0) == 1.0 && amp_curve(back, 0.03).abs() > 0.005); // moves at once
            assert!(speed(back, 0.11).abs() > 0.05 && speed(back, 0.23).abs() > 2.0 * speed(back, 0.11).abs()); // the hold never stops (a stop read as a freeze), and speeds up
            assert!(speed(back, 0.30) > 2.0 * speed(back, 0.23).abs());                    // the burst starts with a jump
            let brake = speed(back, 0.54) / speed(back, 0.55);
            assert!((2.5..=6.0).contains(&brake), "brake {brake}");                          // a clear brake, softer than the swing's 9x (a jolt in 0.3 s)
            assert!(amp_curve(back, 0.56) > 0.85);                                          // what is left only settles
        }
        for i in 0..=100 { let v = amp_curve(false, i as f32 / 100.0); assert!((0.0..=1.0).contains(&v)); } // fades never leave 0..1
        assert!(amp_curve(true, 0.2) < -0.1);                                               // movement pulls back first, far enough to see
        let (mut s, t0) = (Store { amp: true, ..Store::default() }, Instant::now());
        s.to(1, 0.0, 1.0, t0); s.to(1, 1.0, 1.0, t0);
        assert!((s.to(1, 1.0, 1.0, t0 + ms(700)) - 0.763).abs() < 0.01 && s.to(1, 1.0, 1.0, t0 + ms(1000)) < 1.0 && s.to(1, 1.0, 1.0, t0 + ms(1400)) == 1.0); // 1.4x as long
    }
    // what a crossfade over a moving background leaves on the graphics card, and that it goes with nothing else gone: cargo test --release what_a_crossfade_leaves -- --ignored --nocapture
    #[test] #[ignore]
    fn what_a_crossfade_leaves() {
        use crate::gfx::{self, rect, rgba};
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let h = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 1080, 0, 0, 0, std::ptr::null()) }; let x = gfx::surface(h, 1920, 1080, 1.0).unwrap(); let all = rect(0.0, 0.0, 1920.0, 1080.0);
        let mut f = Fade::default();
        let frames = |secs: f32, tidy: bool, f: &mut Fade| { let (t, mut at, mut n, mut sum, mut worst, mut took) = (Instant::now(), Instant::now(), 0, 0f64, 0f64, 0f64); let ms = |a: Instant| a.elapsed().as_secs_f64() * 1000.0;
            while t.elapsed().as_secs_f32() < secs {
                let (a, rt) = (Instant::now(), x.rt()); unsafe { rt.BeginDraw(); } begin(77, 0, false); f.begin(&rt, "t.live", false);
                gfx::fill(&rt, all, 0.0, rgba((n % 200) as u8, 40, 90, 1.0)); gfx::layer(&rt, all, 0.9, || gfx::fill(&rt, rect(50.0, 50.0, 900.0, 900.0), 20.0, rgba(200, 200, 200, 0.5))); gfx::vivid(&rt, all, 1.5, 0.8);
                f.end(&rt, "t.live", all); gfx::end(&rt); sum += ms(a); worst = worst.max(ms(a)); n += 1;
                if tidy && at.elapsed().as_secs_f32() > 1.0 { at = Instant::now(); gfx::give_back_old(); took = took.max(ms(at)); }
                std::thread::sleep(Duration::from_millis(6)); }
            println!("{:.1} MB, {:.2} ms a frame, worst {worst:.1}, handing back took {took:.2} ms at most", gfx::used(), sum / n as f64); gfx::used() };
        let calm = frames(2.0, false, &mut f); f.ask(0.5); let after = frames(4.0, false, &mut f); let gone = frames(6.0, true, &mut f);
        assert!(!f.holds() && after > calm + 6.0 && gone < calm + 1.0, "{calm:.1} {after:.1} {gone:.1}");
    }
}
