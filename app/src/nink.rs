// ---- the moving ink (Settings > Background > Moving ink): ink in water, or pools of ink with bubbles ----
// Drawn by a small program on the graphics card (ink.hlsl) by the same way as the music rings (nrings.rs): a background of its own, in place of a picture or
// video. The circle of sound bars can stand on top of it. Off until chosen; no thread. As many frames a second as Settings > Background > Frames per second says.
use crate::gfx::hex;
use crate::json::J;
use crate::nrings::{cover, vivid, Bars, Consts, Gpu};
use windows::Win32::Graphics::Direct2D::*;

pub fn on(s: &J, other: bool) -> bool { !s.get("wallInk").str().is_empty() && !(other && !s.get("wallOther").str().is_empty()) }

pub fn edge(s: &J) -> bool { s.get("wallInk").str() == "edge" }

// ink.hlsl made ready for the graphics card: the text's fingerprint (10 letters), then the program. After changing ink.hlsl: cargo test --release make_the_ink_ready -- --ignored
pub static READY: &[u8] = include_bytes!("ink.cso");
const ROUND: f64 = 14_400.0; // after four hours of ink it starts over, fading out and in (a graphics card counts in f32: later its steps would show)
// How the ink runs with the song: slower than usual where it is quiet, faster where it is loud, and a push on every beat that eases off over about a third of a
// second. Always forward. One for all monitors, so they keep showing the same ink; nothing playing: the usual speed
#[derive(Default)]
struct Flow { bars: Bars, rate: f32, beat: f32, run: f32, head: f64, time: Option<f64>, at: Option<std::time::Instant> }
thread_local! { static FLOW: std::cell::RefCell<Flow> = std::cell::RefCell::default(); }
const SLOW: f32 = 0.3; const LOUD: f32 = 0.45; const HIT: f32 = 4.5; // (times its usual speed)
// run: how fast the light goes round the album cover, in sides of the cover a second: slow where it is quiet, a bit faster where it is loud and on a beat, still with nothing playing. head: how far round it is, 0..16 (half a side each: two rounds of the cover, and the edge light's one round of the screen)
const ROUND_SLOW: f32 = 0.09; const ROUND_LOUD: f32 = 0.16; const ROUND_HIT: f32 = 0.6;
impl Flow {
    fn step(&mut self, sound: Option<&[f32]>, dt: f32, edge: bool) -> f32 { // (edge: the edge light, which only swells with the beat: no push, no flash)
        let (to, run) = match sound { Some(b) => { let v = self.bars.step(b, dt) * self.bars.pace(); (SLOW + LOUD * v + if edge { 0.0 } else { HIT * self.bars.jump }, ROUND_SLOW + ROUND_LOUD * v + ROUND_HIT * self.bars.jump) } None => { self.bars.jump = 0.0; (1.0, 0.0) } };
        self.rate += (to - self.rate) * (1.0 - (-dt * if to > self.rate && sound.is_some() && !edge { 25.0 } else { 3.5 }).exp()); // (up over two or three frames, down softly)
        self.run += (run - self.run) * (1.0 - (-dt * if run > self.run { 9.0 } else { 2.5 }).exp()); self.head = (self.head + (2.0 * self.run * dt) as f64) % 16.0;
        self.beat = if edge { self.beat + (self.bars.jump - self.beat) * (1.0 - (-dt * if self.bars.jump > self.beat { 6.0 } else { 1.8 }).exp()) } else { (self.beat * (-dt * 6.0).exp()).max(self.bars.jump) }; self.rate
    }
}
// the time a window draws now, and the beat and the light's place if they moved on (the live wallpapers too, nglow.rs). was: the time it drew last; dt 0: it stands still; playing: it runs with the song
pub fn flow(was: Option<f64>, dt: f32, playing: bool, edge: bool) -> (f64, Option<(f32, f32)>) {
    let frozen = crate::nhome::FROZEN.load(std::sync::atomic::Ordering::Relaxed);
    // (it starts where the clock is, so every monitor shows the same ink)
    let start = || std::env::var("DUSKSCAPE_INK_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(if frozen { 91.0 } else { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) });
    // (standing still on battery: the shared time is set too, so it goes on from this picture when the charger is back)
    if frozen { return (was.unwrap_or_else(start), None); } if dt <= 0.0 { return (was.unwrap_or_else(|| FLOW.with(|f| *f.borrow_mut().time.get_or_insert_with(start))), None); }
    FLOW.with(|f| { let mut f = f.borrow_mut();
        let gone = f.at.map_or(dt, |a| a.elapsed().as_secs_f32().min(0.2)); f.at = Some(std::time::Instant::now()); // (every monitor's frames move it on by the time since the last one's)
        let sound = playing.then(|| { crate::nwall::listen(); crate::media::levels(64, false) });
        let rate = f.step(sound.as_deref(), gone, edge);
        let t = f.time.unwrap_or_else(start) + (gone * rate) as f64; f.time = Some(t); (t, Some((f.beat, f.head as f32))) })
}
#[derive(Default)]
pub struct Ink { time: Option<f64>, cols: Option<[[f32; 4]; 2]>, gpu: Option<Gpu>, bad: bool, beat: f32, head: f32, lit: f32, seat: Option<[f32; 4]>, pub at: Option<[f32; 4]>, pub low: Option<std::rc::Rc<crate::nwall::Cut>> }
// at: where the album cover is (Home and the Music page say so each time they draw; None: no cover shows), as parts of the screen: its middle across and down, its side and its corners' radius as parts of the height
impl Ink {
    // the light round the cover fades in once the cover stands somewhere new, and out when it goes
    fn sit(&mut self, dt: f32) {
        let Some(at) = self.at.take() else { self.lit = if dt > 0.0 { (self.lit - dt * 5.0).max(0.0) } else { 0.0 }; if self.lit <= 0.0 { self.seat = None; } return };
        if self.seat.is_none_or(|s| s.iter().zip(&at).any(|(a, b)| (a - b).abs() > 0.03)) { self.lit = 0.0; }
        self.seat = Some(at); self.lit = if dt > 0.0 { (self.lit + dt * 2.5).min(1.0) } else { 1.0 };
    }
    pub fn late(&self) -> bool { !self.bad && self.seat != self.at }
    pub fn forget(&mut self) { self.gpu = None; self.bad = false; }
    // this frame's picture; None: the graphics card can't (the picture or video shows instead). cut: its lowest rows kept in `low`, for the taskbar
    pub fn frame(&mut self, rt: &ID2D1RenderTarget, s: &J, px: (u32, u32), dt: f32, playing: bool, cut: bool) -> Option<ID2D1Bitmap> {
        if self.bad { return None; }
        let frozen = crate::nhome::FROZEN.load(std::sync::atomic::Ordering::Relaxed);
        let (t, now) = flow(self.time, dt, playing, edge(s)); let t = t % ROUND; if let Some((beat, head)) = now { self.beat = beat; self.head = head; }
        self.time = Some(t); self.sit(if frozen { 0.0 } else { dt }); if frozen { self.head = (t * 0.35 % 16.0) as f32; self.beat = std::env::var("DUSKSCAPE_BARS_SAMPLE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0); } // (the edge light flares with it)
        let to = goal(s, t); let c = self.cols.get_or_insert(to);
        for (a, b) in c.iter_mut().flatten().zip(to.iter().flatten()) { *a += (b - *a) * if dt > 0.0 { (dt * 2.0).min(1.0) } else { 1.0 }; } // (a new song's colour, or another choice: over about a second; at once with no time passing, a paused battery)
        let sc = ((px.1 as f32 / 1.5).clamp(720.0, 1440.0) / px.1.max(1) as f32).min(1.0); // (as the rings: two thirds of the screen's lines, then stretched)
        let size = (((px.0 as f32 * sc) as u32).max(1), ((px.1 as f32 * sc) as u32).max(1));
        if self.gpu.as_ref().map_or(true, |g| g.size != size) { self.gpu = unsafe { Gpu::new(rt, size, (0, 0, size.0, size.1), false, 1) }; self.bad = self.gpu.is_none(); }
        let c = Consts { size: [size.0 as f32, size.1 as f32], time: t as f32, flow: (t / 4.0).min((ROUND - t) / 4.0).clamp(0.0, 1.0) as f32, chrome: match s.get("wallInk").str() { "bubble" => 4.0, "edge" => 5.0, _ => 3.0 }, beat: self.beat, lines: self.head, cols: [c[0], c[1], [0.0; 4]], ..Default::default() };
        let c = match self.seat { Some([x, y, side, r]) if edge(s) => { let (w, h) = (size.0 as f32, size.1 as f32); Consts { mid: [(2.0 * x - 1.0) * w / h, 1.0 - 2.0 * y], round: side, long: 2.0 * r, glow: self.lit, ..c } } _ => c }; // (ink.hlsl: seat, half_, corner, head, lit)
        let t0 = std::time::Instant::now(); let b = unsafe { self.gpu.as_ref()?.draw(&c) }; crate::prof("background: moving ink", t0);
        self.low = (cut && b.is_some()).then(|| crate::nwall::Cut::rings(self.low.take(), c, size.0, size.1, crate::nwall::from_bar(s, px, crate::gfx::scale_of(rt))));
        if b.is_none() { self.gpu = None; } // (the graphics card was reset: made again next frame)
        b
    }
}
// the main ink and the second one: silver and gold, the song's cover, or pairs that take turns
const PAIRS: [(&str, &str); 5] = [("#e4e2dc", "#c79b4b"), ("#cfdcf0", "#e08a78"), ("#e6d3ea", "#7fa8dc"), ("#d2e6da", "#e0b45c"), ("#f0d6cc", "#9a86d6")];
fn goal(s: &J, t: f64) -> [[f32; 4]; 2] {
    let f = |h: &str| { let c = hex(h, 1.0); [c.r, c.g, c.b, 1.0] };
    let mix = |a: [f32; 4], b: [f32; 4], t: f32| -> [f32; 4] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    let pair = |i: usize| { let p = PAIRS[i % PAIRS.len()]; [f(p.0), f(p.1)] };
    if edge(s) && s.get("wallInkCols").str() == "cover" { // (light, not ink: the cover's colour at full strength, and the one beside it)
        let c = cover(); let v = if c.is_empty() { f("#ff2fae") } else { vivid(f(&c)) };
        return [v, vivid(mix([v[1], v[2], v[0], 1.0], v, 0.5))];
    }
    match s.get("wallInkCols").str() {
        "cover" => { let c = cover(); if c.is_empty() { return pair(0); } let v = vivid(f(&c)); [mix(f("#e4e2dc"), v, 0.22), mix([0.0, 0.0, 0.0, 1.0], v, 0.86)] }
        "change" => { let u = t / 20.0; let x = ((u.fract() - 0.4) / 0.6).max(0.0) as f32; let x = x * x * (3.0 - 2.0 * x); let (a, b) = (pair(u as usize), pair(u as usize + 1)); [mix(a[0], b[0], x), mix(a[1], b[1], x)] }
        _ => pair(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mark() -> String { crate::hub::util::md5_10(include_str!("ink.hlsl").replace('\r', "").as_bytes()) }
    #[test]
    fn the_ready_ink_is_of_this_text() { assert!(READY.starts_with(mark().as_bytes()) && READY[10..].starts_with(b"DXBC"), "ink.hlsl changed: cargo test --release make_the_ink_ready -- --ignored"); }
    #[test] #[ignore]
    fn make_the_ink_ready() { let mut out = mark().into_bytes(); out.extend(crate::nrings::compile(include_str!("ink.hlsl"), "ps", "ps_4_0").unwrap()); std::fs::write("src/ink.cso", out).unwrap(); }
    // the graphics card's own time for a frame, beside the silk rings' and the live wallpapers' (each frame waited for: --nocapture)
    #[test] #[ignore]
    fn how_long() {
        use windows::core::Interface; use windows::Win32::Graphics::Direct2D::Common::*;
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let hwnd = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 2560, 1440, 0, 0, 0, std::ptr::null()) }; // (a popup never shown)
        let shown = crate::gfx::surface(hwnd, 2560, 1440, 1.0).unwrap(); let win = shown.rt(); let dc: ID2D1DeviceContext = win.cast().unwrap();
        let (mut ink, mut rings, mut glow) = (Ink::default(), crate::nrings::Rings::default(), crate::nglow::Glow::default());
        for set in [r#"{"wallRings":"silk"}"#, r#"{"wallInk":"water"}"#, r#"{"wallInk":"bubble"}"#, r#"{"wallInk":"edge"}"#, r#"{"wallLive":"tide"}"#, r#"{"wallLive":"veil"}"#, r#"{"wallLive":"lantern"}"#, r#"{"wallLive":"dune"}"#, r#"{"wallLive":"mist"}"#, r#"{"wallLive":"orbit"}"#, r#"{"wallLive":"halo"}"#, r#"{"wallLive":"strand"}"#, r#"{"wallLive":"ribbon"}"#, r#"{"wallLive":"molten"}"#, r#"{"wallLive":"petal"}"#, r#"{"wallLive":"nacre"}"#] {
            let s = J::parse(set); let mut all = vec![]; let mut read: Option<ID2D1Bitmap1> = None;
            for i in 0..220 { let t = std::time::Instant::now();
                let b = if on(&s, false) { ink.frame(&win, &s, (2560, 1440), 1.0, false, false) } else if crate::nglow::on(&s, false) { glow.frame(&win, &s, (2560, 1440), 1.0, false, false) } else { rings.frame(&win, &s, (2560, 1440), 0.1, true, false) }.unwrap();
                unsafe { let size = b.GetPixelSize(); let f = b.GetPixelFormat();
                    let r = read.get_or_insert_with(|| dc.CreateBitmap(D2D_SIZE_U { width: 1, height: 1 }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap());
                    let _ = size; r.CopyFromBitmap(None, &b, Some(&D2D_RECT_U { left: 5, top: 5, right: 6, bottom: 6 })).unwrap(); let _ = r.Map(D2D1_MAP_OPTIONS_READ).unwrap(); r.Unmap().unwrap(); }
                if i >= 20 { all.push(t.elapsed().as_secs_f32() * 1000.0); } }
            all.sort_by(f32::total_cmp); println!("{set}: middle {:.2} ms, slow {:.2} ms", all[100], all[190]);
        }
    }
    // both inks really draw, into a picture in memory: mostly dark, with ink in it, and not the same a few seconds on; the four-hour turn is dark
    #[test]
    fn it_draws() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let (w, h) = (640u32, 360u32); let (keep, rt) = crate::gfx::offscreen(w, h, 1.0).unwrap();
        for kind in ["water", "bubble", "edge"] {
            let s = J::parse(&format!(r#"{{"wallInk":"{kind}"}}"#)); let mut i = Ink::default();
            let mut at = |t: f64| { i.time = Some(t); unsafe { rt.BeginDraw(); rt.Clear(None); } let b = i.frame(&rt, &s, (w, h), 0.0, false, true).expect("no picture"); crate::gfx::draw(&rt, &b, crate::gfx::rect(0.0, 0.0, w as f32, h as f32), 1.0); unsafe { rt.EndDraw(None, None) }.unwrap();
                let mut px = vec![0u8; (w * h * 4) as usize]; unsafe { keep.CopyPixels(std::ptr::null(), w * 4, &mut px) }.unwrap(); px };
            let lit = |p: &[u8]| p.chunks(4).filter(|c| c[..3].iter().any(|v| *v > 40)).count();
            let (a, b, end) = (at(91.0), at(97.0), at(ROUND)); let all = (w * h) as usize;
            assert!(lit(&a) > all / if kind == "edge" { 100 } else { 50 } && lit(&a) < all * 9 / 10, "{kind}: {}", lit(&a)); assert!(a != b); assert!(lit(&end) < 50, "{kind}: {}", lit(&end)); assert!(i.low.is_some());
        }
    }
    // quiet: slower than usual; a beat: a lot faster at once, and back down before the next; paused: the usual speed again
    #[test]
    fn it_runs_with_the_song() {
        let mut f = Flow { rate: 1.0, ..Default::default() }; let dt = 1.0 / 60.0; let mut last = vec![];
        for i in 0..1188 { let l = 0.25 + 0.6 * (-((i % 36) as f32) / 6.0).exp(); let r = f.step(Some(&[l; 64]), dt, false); assert!(r > 0.0 && r < 11.0); if i >= 1188 - 36 { last.push(r); } }
        let (most, least) = (last.iter().fold(0.0f32, |a, b| a.max(*b)), last.iter().fold(99.0f32, |a, b| a.min(*b))); let peak = last.iter().position(|r| *r == most).unwrap();
        println!("beat {most:.2}, between {least:.2}, highest after {peak} frames"); assert!(most > 2.0 && most > 2.0 * least && peak < 8);
        for _ in 0..180 { f.step(Some(&[0.02; 64]), dt, false); } let quiet = f.rate; for _ in 0..180 { f.step(None, dt, false); } assert!(quiet < 0.5 && (f.rate - 1.0).abs() < 0.02 && f.beat < 0.01, "{quiet} {}", f.rate);
    }
    // the light round the cover: a round takes 8 to 30 seconds with a beat, longer where it is quiet, and it stands still with nothing playing. The edge light itself never jumps
    #[test]
    fn the_light_goes_round() {
        let dt = 1.0 / 60.0; let mut f = Flow { rate: 1.0, ..Default::default() }; let mut most = 0.0f32;
        let mut go = |f: &mut Flow, n: usize, beat: bool| { let mut far = 0.0; for i in 0..n { let l = if beat { 0.25 + 0.6 * (-((i % 30) as f32) / 6.0).exp() } else { 0.05 }; let was = f.beat; f.step(Some(&[l; 64]), dt, true); most = most.max((f.beat - was).abs()); far += f.run * dt; assert!((0.0..16.0).contains(&f.head)); } far / (n as f32 * dt) };
        go(&mut f, 600, true); let loud = go(&mut f, 1200, true); go(&mut f, 600, false); let quiet = go(&mut f, 600, false);
        println!("a round: {:.0}s with a beat, {:.0}s quiet; the edge light's biggest step {most:.3}", 4.0 / loud, 4.0 / quiet);
        assert!(4.0 / loud > 8.0 && 4.0 / loud < 30.0 && quiet > 0.0 && loud > 1.6 * quiet && most < 0.11);
        for _ in 0..300 { f.step(None, dt, true); } let at = f.head; f.step(None, dt, true); assert!((f.head - at).abs() < 1e-4);
    }
    // needs DUSKSCAPE_WAV, a 16-bit stereo 48 kHz file: the ink's speed with it, ten seconds a line
    #[test] #[ignore]
    fn wav_ink() {
        let b = std::fs::read(std::env::var("DUSKSCAPE_WAV").unwrap()).unwrap(); let (mut fl, mut ring, mut v) = (Flow { rate: 1.0, ..Default::default() }, vec![0.0f32; 2048], vec![]);
        for (i, f) in b[44..].chunks_exact(4).enumerate() { let x = |k: usize| i16::from_le_bytes([f[k], f[k + 1]]) as f32 / 65536.0; ring[i % 2048] = x(0) + x(2); if i % 800 == 799 { v.push(fl.step(Some(&crate::media::bands(&ring, (i + 1) % 2048, 48000.0, 64, false)), 1.0 / 60.0, false)); } }
        for c in v.chunks(600) { let mut o = c.to_vec(); o.sort_by(f32::total_cmp); println!("speed: average {:.2}, slow {:.2}, fast {:.2}, most {:.2}", c.iter().sum::<f32>() / c.len() as f32, o[c.len() / 10], o[c.len() * 9 / 10], o[c.len() - 1]); }
    }
    #[test]
    fn colours_and_monitors() {
        let s = |t: &str| J::parse(t);
        assert!(on(&s(r#"{"wallInk":"water"}"#), true) && !on(&s("{}"), false) && !on(&s(r#"{"wallInk":"water","wallOther":"own"}"#), true) && on(&s(r#"{"wallInk":"water","wallOther":"own"}"#), false));
        let c = s(r#"{"wallInkCols":"change"}"#); assert_eq!(goal(&c, 0.0), goal(&s("{}"), 0.0)); assert!(goal(&c, 19.0) != goal(&c, 0.0)); for i in 0..200 { let (a, b) = (goal(&c, i as f64), goal(&c, i as f64 + 0.05)); assert!(a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < 0.02)); } // (never a jump)
    }
}
