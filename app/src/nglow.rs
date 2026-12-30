// ---- the live wallpapers (Settings > Background > Live wallpapers): twelve slow pictures drawn by maths ----
// Tide to Orbit are duskscape.'s own (live.hlsl). Halo to Nacre are from Afterglow by sharknado55, used with permission (glow.hlsl; to take them out: that file, its lines in ALL and WLIVE, `sway`).
// Drawn on the graphics card, the same way as the moving ink (nink.rs): a background of its own, off until chosen, no thread, as many frames a second as
// Settings > Background > Frames per second says. In their own colours, or turned towards the album cover's; at their own slow speed, or with the song as the ink runs.
use crate::gfx::hex;
use crate::json::J;
use crate::nrings::{cover, Consts, Gpu};
use windows::Win32::Graphics::Direct2D::*;

// each one's id and the colour it is made in: live.hlsl's, then glow.hlsl's, in their order
const ALL: [(&str, &str); 12] = [("tide", "#2f86a8"), ("veil", "#3fce8c"), ("lantern", "#ff9a48"), ("dune", "#d8784a"), ("mist", "#7d6bd0"), ("orbit", "#d9ab6a"),
    ("halo", "#2f8cff"), ("strand", "#3b7bff"), ("ribbon", "#ff8fe6"), ("molten", "#f0913a"), ("petal", "#ff7d6b"), ("nacre", "#28c7a2")];
const OWN: usize = 6; // the first six
fn which(s: &J) -> Option<usize> { ALL.iter().position(|a| a.0 == s.get("wallLive").str()) }
pub fn on(s: &J, other: bool) -> bool { which(s).is_some() && !(other && !s.get("wallOther").str().is_empty()) }

// glow.hlsl made ready for the graphics card: the text's fingerprint (10 letters), then the program. After changing glow.hlsl: cargo test --release make_the_glow_ready -- --ignored
pub static READY: &[u8] = include_bytes!("glow.cso");
pub static OURS: &[u8] = include_bytes!("live.cso"); // live.hlsl, the same way
#[derive(Default)]
pub struct Glow { time: Option<f64>, hue: Option<f32>, gpu: Option<Gpu>, fx: Option<(usize, ID2D1Effect)>, bad: Option<usize>, pub low: Option<std::rc::Rc<crate::nwall::Cut>> } // (bad: the one the graphics card could not show; another one chosen is tried. fx: `straight`'s)
impl Glow {
    pub fn forget(&mut self) { self.gpu = None; self.fx = None; self.bad = None; }
    // this frame drawn straight into the window's own (which must be neither moved nor zoomed), with no picture kept between: 8 MB of graphics memory less a 1920x1080 screen. false: not this one, it is stretched
    pub fn straight(&mut self, rt: &ID2D1RenderTarget, s: &J, px: (u32, u32), dt: f32, playing: bool, cut: bool) -> bool {
        if which(s).is_none_or(|n| self.bad == Some(n) || size(n, px) != px) { return false; } let Some((kind, c)) = self.now(s, px, dt, playing) else { return false };
        let t0 = std::time::Instant::now(); let ok = unsafe { crate::nrings::straight(rt, &mut self.fx, kind, &c) }.is_some(); crate::prof("background: live wallpaper", t0);
        if ok { self.gpu = None; self.keep(rt, s, px, c, cut); } else { self.fx = None; } ok
    }
    // the numbers it is drawn with now, and which program
    fn now(&mut self, s: &J, px: (u32, u32), dt: f32, playing: bool) -> Option<(usize, Consts)> {
        let n = which(s)?; let t = crate::nink::flow(self.time, dt, playing && s.get("wallLiveBeat").truthy(), false).0; self.time = Some(t); let size = size(n, px);
        let to = turn(s, n); let h = self.hue.get_or_insert(to); let off = wrap(to - *h); *h = if dt <= 0.0 || off.abs() < 0.002 { to } else { wrap(*h + off * (dt * 2.0).min(1.0)) }; // (a new song's colour: the short way round, over about a second)
        Some((if n < OWN { 3 } else { 2 }, Consts { size: [size.0 as f32, size.1 as f32], time: clock(t), flow: sway(t, n), beat: *h, chrome: if n < OWN { 12 + n } else { 6 + n - OWN } as f32, ..Default::default() }))
    }
    fn keep(&mut self, rt: &ID2D1RenderTarget, s: &J, px: (u32, u32), c: Consts, cut: bool) { self.low = cut.then(|| crate::nwall::Cut::rings(self.low.take(), c, c.size[0] as u32, c.size[1] as u32, crate::nwall::from_bar(s, px, crate::gfx::scale_of(rt)))); }
    // this frame's picture; None: the graphics card can't (the picture or video shows instead). cut: its lowest rows kept in `low`, for the taskbar
    pub fn frame(&mut self, rt: &ID2D1RenderTarget, s: &J, px: (u32, u32), dt: f32, playing: bool, cut: bool) -> Option<ID2D1Bitmap> {
        let n = which(s)?; if self.bad == Some(n) { return None; } let (kind, c) = self.now(s, px, dt, playing)?; let size = size(n, px); self.fx = None;
        if self.gpu.as_ref().map_or(true, |g| g.size != size || g.kind != kind) { self.gpu = unsafe { Gpu::new(rt, size, (0, 0, size.0, size.1), false, kind) }; self.bad = self.gpu.is_none().then_some(n); }
        let t0 = std::time::Instant::now(); let b = unsafe { self.gpu.as_ref()?.draw(&c) }; crate::prof("background: live wallpaper", t0);
        self.keep(rt, s, px, c, cut && b.is_some());
        if b.is_none() { self.gpu = None; } // (the graphics card was reset: made again next frame)
        b
    }
}
// how many pixels it is drawn in on a screen of px (its thin lines need the screen's own pixels; past 1440 lines it is stretched. Mist is fog all over: half the size looks the same)
fn size(n: usize, px: (u32, u32)) -> (u32, u32) {
    let sc = (1440.0 / px.0.min(px.1).max(1) as f32).min(1.0) * if ALL[n].0 == "mist" { 0.5 } else { 1.0 };
    (((px.0 as f32 * sc) as u32).max(1), ((px.1 as f32 * sc) as u32).max(1))
}
// the time as glow.hlsl takes it (a graphics card counts in f32: a big number's steps would show). Every speed in there is a whole number of turns in 1000 pi seconds, so starting over there can't be seen
fn clock(t: f64) -> f32 { (t % (1000.0 * std::f64::consts::PI)) as f32 }
// (only the slow drift of Ribbon and Nacre has no such end, and goes as a part of its own)
fn sway(t: f64, n: usize) -> f32 { (t * if n == OWN + 2 { 0.03 } else { 0.02 }).fract() as f32 }
fn wrap(a: f32) -> f32 { use std::f32::consts::{PI, TAU}; (a + PI).rem_euclid(TAU) - PI }
// how far its colours turn to be the album cover's (0: its own, or no cover, or a grey one)
fn turn(s: &J, n: usize) -> f32 {
    let c = if s.get("wallLiveCols").str() == "cover" { cover() } else { String::new() }; if c.is_empty() { return 0.0; }
    match (hue(&c), hue(ALL[n].1)) { (Some(a), Some(b)) => wrap(a - b), _ => 0.0 }
}
// a colour's place on OKLab's colour wheel, in radians; None: next to no colour
fn hue(h: &str) -> Option<f32> {
    let c = hex(h, 1.0); let [r, g, b] = [c.r, c.g, c.b].map(|v| v.powf(2.2)); let f = |x: f32, y: f32, z: f32| (x * r + y * g + z * b).cbrt();
    let (l, m, s) = (f(0.41222147, 0.53633254, 0.05144599), f(0.2119035, 0.68069955, 0.10739696), f(0.08830246, 0.28171884, 0.6299787));
    let (a, b) = (1.9779985 * l - 2.428592 * m + 0.4505937 * s, 0.02590404 * l + 0.78277177 * m - 0.80867577 * s); (a.hypot(b) > 0.02).then(|| b.atan2(a))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mark(text: &str) -> String { crate::hub::util::md5_10(text.replace('\r', "").as_bytes()) }
    const BOTH: [(&str, &str, &[u8]); 2] = [("glow", include_str!("glow.hlsl"), READY), ("live", include_str!("live.hlsl"), OURS)];
    #[test]
    fn the_ready_glow_is_of_this_text() { for (name, text, made) in BOTH { assert!(made.starts_with(mark(text).as_bytes()) && made[10..].starts_with(b"DXBC"), "{name}.hlsl changed: cargo test --release make_the_glow_ready -- --ignored"); } }
    #[test] #[ignore]
    fn make_the_glow_ready() { for (name, text, _) in BOTH { let mut out = mark(text).into_bytes(); out.extend(crate::nrings::compile(text, "ps", "ps_4_0").unwrap()); std::fs::write(format!("src/{name}.cso"), out).unwrap(); } }
    // each one really draws, into a picture in memory, and moves; nothing jumps where its time starts over
    #[test]
    fn they_draw() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let (w, h) = (640u32, 360u32); let (keep, rt) = crate::gfx::offscreen(w, h, 1.0).unwrap(); let round = 1000.0 * std::f64::consts::PI;
        for (kind, _) in ALL {
            let s = J::parse(&format!(r#"{{"wallLive":"{kind}"}}"#)); let mut g = Glow::default();
            let mut at = |t: f64| { g.time = Some(t); unsafe { rt.BeginDraw(); rt.Clear(None); } let b = g.frame(&rt, &s, (w, h), 0.0, false, true).expect("no picture"); crate::gfx::draw(&rt, &b, crate::gfx::rect(0.0, 0.0, w as f32, h as f32), 1.0); unsafe { rt.EndDraw(None, None) }.unwrap();
                let mut px = vec![0u8; (w * h * 4) as usize]; unsafe { keep.CopyPixels(std::ptr::null(), w * 4, &mut px) }.unwrap(); px };
            let (a, b) = (at(91.0), at(97.0)); let (e, f) = (at(round - 0.001), at(round + 0.001)); assert!(g.low.is_some());
            let far = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as f64).sum::<f64>() / a.len() as f64;
            let lit = a.chunks(4).filter(|c| c[..3].iter().any(|v| *v > 40)).count(); assert!(lit > (w * h / 10) as usize, "{kind}: {lit}");
            println!("{kind}: lit {lit}, moved {:.2}, at the turn {:.3}", far(&a, &b), far(&e, &f)); assert!(far(&a, &b) > 0.3 && far(&e, &f) < 0.3, "{kind}");
        }
    }
    // drawn straight into the frame it is the very same picture as through one of its own; a stretched one (Mist, a 4K screen) is not drawn that way
    #[test]
    fn straight_is_the_same_picture() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let (w, h) = (640u32, 360u32);
        for k in [1.0f32, 1.25] { let (keep, rt) = crate::gfx::offscreen(w, h, k).unwrap(); for (kind, _) in ALL {
            let s = J::parse(&format!(r#"{{"wallLive":"{kind}"}}"#)); let mut g = Glow { time: Some(91.0), ..Default::default() };
            let mut at = |plain: bool| { unsafe { rt.BeginDraw(); rt.Clear(None); }
                let ok = if plain { let b = g.frame(&rt, &s, (w, h), 0.0, false, true).expect("no picture"); crate::gfx::draw(&rt, &b, crate::gfx::rect(0.0, 0.0, w as f32 / k, h as f32 / k), 1.0); true } else { g.straight(&rt, &s, (w, h), 0.0, false, true) };
                unsafe { rt.EndDraw(None, None) }.unwrap(); assert!(!ok || g.low.is_some()); let mut px = vec![0u8; (w * h * 4) as usize]; unsafe { keep.CopyPixels(std::ptr::null(), w * 4, &mut px) }.unwrap(); (ok, px) };
            let ((_, a), (ok, b)) = (at(true), at(false)); assert_eq!(ok, kind != "mist"); if ok { let most = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).max().unwrap(); println!("{kind} at {k}: {most}"); assert!(most == 0, "{kind} at {k}: {most}"); }
        } }
        assert_eq!((size(11, (1920, 1080)), size(11, (3840, 2160))), ((1920, 1080), (2560, 1440)));
    }
    #[test]
    fn colours_time_and_monitors() {
        let s = |t: &str| J::parse(t);
        assert!(on(&s(r#"{"wallLive":"tide"}"#), true) && !on(&s("{}"), false) && !on(&s(r#"{"wallLive":"x"}"#), false) && !on(&s(r#"{"wallLive":"tide","wallOther":"own"}"#), true) && on(&s(r#"{"wallLive":"tide","wallOther":"own"}"#), false));
        assert_eq!(turn(&s(r#"{"wallLive":"tide"}"#), 0), 0.0); assert!(hue("#808080").is_none() && (wrap(hue("#ff0000").unwrap() - 0.51)).abs() < 0.03); // (red's place, 29 degrees)
        assert!((wrap(3.5) + 2.783).abs() < 0.001 && wrap(-0.5) == -0.5);
        let t = 1_770_000_000.0; assert!((clock(t + 0.01) - clock(t) - 0.01).abs() < 0.0005);
    }
}
