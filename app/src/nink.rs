// ---- the moving ink (Settings > Background > Moving ink): ink in water, or pools of ink with bubbles ----
// Drawn by a small program on the graphics card (ink.hlsl) by the same way as the music rings (nrings.rs): a background of its own, in place of a picture or
// video. The circle of sound bars can stand on top of it. Off until chosen; no thread. As many frames a second as Settings > Background > Frames per second says.
use crate::gfx::hex;
use crate::json::J;
use crate::nrings::{cover, vivid, Consts, Gpu};
use windows::Win32::Graphics::Direct2D::*;

pub fn on(s: &J, other: bool) -> bool { !s.get("wallInk").str().is_empty() && !(other && !s.get("wallOther").str().is_empty()) }

// ink.hlsl made ready for the graphics card: the text's fingerprint (10 letters), then the program. After changing ink.hlsl: cargo test --release make_the_ink_ready -- --ignored
pub static READY: &[u8] = include_bytes!("ink.cso");
const ROUND: f64 = 14_400.0; // after four hours of ink it starts over, fading out and in (a graphics card counts in f32: later its steps would show)
#[derive(Default)]
pub struct Ink { time: Option<f64>, cols: Option<[[f32; 4]; 2]>, gpu: Option<Gpu>, bad: bool, pub low: Option<std::rc::Rc<crate::nwall::Cut>> }
impl Ink {
    pub fn forget(&mut self) { self.gpu = None; self.bad = false; }
    // this frame's picture; None: the graphics card can't (the picture or video shows instead). cut: its lowest rows kept in `low`, for the taskbar
    pub fn frame(&mut self, rt: &ID2D1RenderTarget, s: &J, px: (u32, u32), dt: f32, cut: bool) -> Option<ID2D1Bitmap> {
        if self.bad { return None; }
        let frozen = crate::nhome::FROZEN.load(std::sync::atomic::Ordering::Relaxed);
        // (it starts where the clock is, so every monitor shows the same ink)
        let start = || std::env::var("DUSKSCAPE_INK_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(if frozen { 91.0 } else { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) });
        let t = (self.time.unwrap_or_else(start) + if frozen { 0.0 } else { dt as f64 }) % ROUND; self.time = Some(t);
        let to = goal(s, t); let c = self.cols.get_or_insert(to);
        for (a, b) in c.iter_mut().flatten().zip(to.iter().flatten()) { *a += (b - *a) * (dt * 2.0).min(1.0); } // (a new song's colour, or another choice: over about a second)
        let sc = ((px.1 as f32 / 1.5).clamp(720.0, 1440.0) / px.1.max(1) as f32).min(1.0); // (as the rings: two thirds of the screen's lines, then stretched)
        let size = (((px.0 as f32 * sc) as u32).max(1), ((px.1 as f32 * sc) as u32).max(1));
        if self.gpu.as_ref().map_or(true, |g| g.size != size) { self.gpu = unsafe { Gpu::new(rt, size, 0, false, true) }; self.bad = self.gpu.is_none(); }
        let c = Consts { size: [size.0 as f32, size.1 as f32], time: t as f32, flow: (t / 4.0).min((ROUND - t) / 4.0).clamp(0.0, 1.0) as f32, chrome: if s.get("wallInk").str() == "bubble" { 4.0 } else { 3.0 }, cols: [c[0], c[1], [0.0; 4]], ..Default::default() };
        let t0 = std::time::Instant::now(); let b = unsafe { self.gpu.as_ref()?.draw(&c) }; crate::prof("background: moving ink", t0);
        self.low = (cut && b.is_some()).then(|| std::rc::Rc::new(crate::nwall::Cut::rings(c, size.0, size.1, 0.85)));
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
    // the graphics card's own time for a frame, beside the silk rings' (each frame waited for: --nocapture)
    #[test] #[ignore]
    fn how_long() {
        use windows::core::Interface; use windows::Win32::Graphics::Direct2D::Common::*;
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let hwnd = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 2560, 1440, 0, 0, 0, std::ptr::null()) }; // (a popup never shown)
        let win: ID2D1RenderTarget = crate::gfx::surface(hwnd, 2560, 1440, 1.0).unwrap().cast().unwrap(); let dc: ID2D1DeviceContext = win.cast().unwrap();
        let (mut ink, mut rings) = (Ink::default(), crate::nrings::Rings::default());
        for set in [r#"{"wallRings":"silk"}"#, r#"{"wallInk":"water"}"#, r#"{"wallInk":"bubble"}"#] {
            let s = J::parse(set); let mut all = vec![]; let mut read: Option<ID2D1Bitmap1> = None;
            for i in 0..220 { let t = std::time::Instant::now();
                let b = if on(&s, false) { ink.frame(&win, &s, (2560, 1440), 1.0, false) } else { rings.frame(&win, &s, (2560, 1440), 0.1, true, false) }.unwrap();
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
        for kind in ["water", "bubble"] {
            let s = J::parse(&format!(r#"{{"wallInk":"{kind}"}}"#)); let mut i = Ink::default();
            let mut at = |t: f64| { i.time = Some(t); unsafe { rt.BeginDraw(); rt.Clear(None); } let b = i.frame(&rt, &s, (w, h), 0.0, true).expect("no picture"); crate::gfx::draw(&rt, &b, crate::gfx::rect(0.0, 0.0, w as f32, h as f32), 1.0); unsafe { rt.EndDraw(None, None) }.unwrap();
                let mut px = vec![0u8; (w * h * 4) as usize]; unsafe { keep.CopyPixels(std::ptr::null(), w * 4, &mut px) }.unwrap(); px };
            let lit = |p: &[u8]| p.chunks(4).filter(|c| c[..3].iter().any(|v| *v > 40)).count();
            let (a, b, end) = (at(91.0), at(97.0), at(ROUND)); let all = (w * h) as usize;
            assert!(lit(&a) > all / 50 && lit(&a) < all * 9 / 10, "{kind}: {}", lit(&a)); assert!(a != b); assert!(lit(&end) < 50, "{kind}: {}", lit(&end)); assert!(i.low.is_some());
        }
    }
    #[test]
    fn colours_and_monitors() {
        let s = |t: &str| J::parse(t);
        assert!(on(&s(r#"{"wallInk":"water"}"#), true) && !on(&s("{}"), false) && !on(&s(r#"{"wallInk":"water","wallOther":"own"}"#), true) && on(&s(r#"{"wallInk":"water","wallOther":"own"}"#), false));
        let c = s(r#"{"wallInkCols":"change"}"#); assert_eq!(goal(&c, 0.0), goal(&s("{}"), 0.0)); assert!(goal(&c, 19.0) != goal(&c, 0.0)); for i in 0..200 { let (a, b) = (goal(&c, i as f64), goal(&c, i as f64 + 0.05)); assert!(a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < 0.02)); } // (never a jump)
    }
}
