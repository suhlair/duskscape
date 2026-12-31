// ---- the music rings (Settings > Background > Music rings): nested wobbly rings over the whole background, in silk or chrome,
// or ("Bars") a circle of sound bars standing out round the album cover ----
// Drawn by a small program on the graphics card (rings.hlsl) into a picture, which the background (nwall.rs) then draws like any
// other. Off until chosen; no thread. It draws about 120 frames a second while music plays, each on a refresh of the screen; after it stops the rings
// settle and nothing is drawn any more (or, "Keep drifting", about 30 a second).
use crate::gfx::hex;
use crate::json::J;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{Interface, IUnknown, IUnknownImpl, OutRef, Ref, Result, GUID, HRESULT, PCWSTR};
#[cfg(test)] use windows::core::PCSTR;
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
#[cfg(test)] use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::Win32::Graphics::Dxgi::Common::*;

// the song's cover colour ("rrggbb"; empty: no cover), set by the helper thread that makes the cover's pictures (nhome\data.rs)
static COVER: Mutex<String> = Mutex::new(String::new());
pub fn set_cover(c: &str) { if let Ok(mut l) = COVER.lock() { *l = c.to_string(); } }
pub fn cover() -> String { COVER.lock().map(|c| c.clone()).unwrap_or_default() }

#[repr(C)] #[derive(Clone, Copy)]
pub struct Consts { pub size: [f32; 2], pub time: f32, pub flow: f32, pub beat: f32, pub chrome: f32, pub lines: f32, pub glow: f32, pub mid: [f32; 2], pub round: f32, pub long: f32, pub cols: [[f32; 4]; 3], pub bars: [f32; LENS] }
impl Default for Consts { fn default() -> Self { unsafe { std::mem::zeroed() } } } // (only numbers)
impl Consts { pub fn kind(&self) -> usize { match self.chrome as u32 { 0..=2 => 0, n @ 3..=5 => n as usize - 2, 6..=11 => 4, _ => 5 } } pub fn bytes(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self as *const Consts as *const u8, size_of::<Consts>()) } } }
const LENS: usize = 40; // the circle's heights, each shown twice, on opposite sides

pub fn on(s: &J, other: bool) -> bool { !s.get("wallRings").str().is_empty() && !(other && !s.get("wallOther").str().is_empty()) }

// The music rings: a slow flow, and one clear push outward on each drum hit. Only about 140 to 210 Hz counts (bands 12 to 17 of 64): the knock of a kick or a snare shows there, a bass note
// between two beats mostly does not. (Tried on nine songs: with every band counted, a loud song pushed all the time and its beat got lost.)
#[derive(Default)]
pub struct Kick { was: [f32; 6], heard: bool, usual: f32, most: f32, mask: f32, level: f32, since: f32, lull: f32, pub jump: f32 }
const FAST: f32 = 1.7; const PUNCH: f32 = 4.0; // a part with no drums (lull) moves as the bars do: rings a second at their highest, and on top of it right after they jump up
impl Kick {
    // rings a second
    pub fn step(&mut self, bars: &[f32], dt: f32) -> f32 {
        let ease = |k: f32| 1.0 - (-dt * k).exp(); let loud = bars.iter().map(|b| b.min(1.5)).sum::<f32>() / bars.len().max(1) as f32;
        let low = bars.get(12..18).unwrap_or(&[0.0; 6]); if !self.heard { self.heard = true; self.was.copy_from_slice(low); }
        let rose = low.iter().zip(&self.was).map(|(b, w)| (b - w).max(0.0)).sum::<f32>() / 6.0; for (w, b) in self.was.iter_mut().zip(low) { *w += (b - *w) * ease(10.0); }
        let over = (rose - self.usual).max(0.0); self.usual += (rose - self.usual) * ease(0.7); // (a rumbling bass line lifts this: only what stands out of it counts)
        self.most = (self.most * (-dt * 0.4).exp()).max(over).max(0.08); self.mask *= (-dt * 1.3).exp(); // (most: the hardest hit of the last seconds. mask: a hit hides the smaller ones right after it)
        let t = if over > self.mask { ((over / self.most - 0.4) / 0.25).clamp(0.0, 1.0) } else { 0.0 }; self.mask = self.mask.max(over);
        self.jump = (self.jump * (-dt * 14.0).exp()).max(t * t * (3.0 - 2.0 * t)); // (small bumps nothing, a real hit all of it)
        self.since = if t > 0.5 { 0.0 } else { self.since + dt }; let quiet = self.since > 3.0; self.lull += (quiet as u8 as f32 - self.lull) * ease(if quiet { 0.7 } else { 8.0 });
        self.level += ((loud / 0.3).min(1.0) - self.level) * ease(2.0);
        0.06 + 0.24 * self.level + 5.2 * self.jump
    }
}

// For the ink and the cover's glitch: as fast as the visualizer's bars stand high, beside how high they stood in the last seconds (a loud song's stand high all the time, a quiet one's
// never: against themselves, both speed up and slow down). Only a speed: up or down, the way is always outward.
#[derive(Default)]
pub struct Bars { lo: f32, hi: f32, v: f32, was: Vec<f32>, usual: f32, most: f32, pub jump: f32, since: f32, busy: f32 }
impl Bars {
    // 0 (still) to 1
    pub fn step(&mut self, bars: &[f32], dt: f32) -> f32 {
        let now = bars.iter().map(|b| b.min(1.5)).sum::<f32>() / bars.len().max(1) as f32;
        let to = |a: f32, up: f32, down: f32| a + (now - a) * (dt * if now > a { up } else { down }).min(1.0);
        (self.lo, self.hi) = (to(self.lo, 0.4, 6.0), to(self.hi, 6.0, 0.25));
        let x = ((now - self.lo) / (self.hi - self.lo).max(0.12)).clamp(0.0, 1.0) * (now / 0.08).min(1.0); // (0.12: a held chord's trembling is not a song's loud and quiet)
        self.v += (x * x - self.v) * (dt * if x * x > self.v { 30.0 } else { 7.0 }).min(1.0); // (up at once, down softly; squared: the high moments stand out)
        // a jump: bars suddenly higher than they were over the last tenth of a second. The quarter that rose most counts, so a ding in a few bars shows as well as
        // a drum in all of them; its size is what it has over the song's usual flicker, beside the biggest of the last ten seconds, squared: the big ones punch, the small ones only nudge
        if self.was.len() != bars.len() { self.was = bars.to_vec(); }
        let mut rose: Vec<f32> = bars.iter().zip(&self.was).map(|(b, w)| (b - w).max(0.0)).collect(); rose.sort_by(|a, b| b.total_cmp(a));
        let n = (bars.len() / 4).max(1); let rose = rose.iter().take(n).sum::<f32>() / n as f32;
        for (w, b) in self.was.iter_mut().zip(bars) { *w += (b - *w) * (dt * 10.0).min(1.0); }
        let over = (rose - 1.25 * self.usual).max(0.0); self.usual += (rose - self.usual) * (dt * 0.7).min(1.0);
        self.most = (self.most * (1.0 - 0.1 * dt)).max(over).max(0.12);
        let size = (over / self.most).powi(2);
        // how busy the song is: jumps a second, over about four seconds (not the tempo: that is easily heard at half or double)
        self.since += dt; self.busy *= (-dt / 4.0).exp();
        if size > 0.15 { if self.since > 0.1 { self.busy += 0.25; } self.since = 0.0; }
        self.jump = (self.jump * (-dt * 9.0).exp()).max(size);
        self.v
    }
    pub fn pace(&self) -> f32 { (0.45 + 0.33 * self.busy).clamp(0.6, 1.6) }
}

// the backgrounds drawn on the graphics card (silk, chrome; the moving ink, nink.rs; the live wallpapers, nglow.rs): nothing else shows. The circle of bars stands on top of any background
pub fn ground(s: &J, other: bool) -> bool { on(s, other) && !circle(s) || crate::nink::on(s, other) || crate::nglow::on(s, other) }
// any of them on, the circle too: no crossfades (the frame before would stand still over the moving one)
pub fn flows(s: &J, other: bool) -> bool { on(s, other) || crate::nink::on(s, other) || crate::nglow::on(s, other) }
pub fn circle(s: &J) -> bool { s.get("wallRings").str() == "bars" }
// the circle's bars: up at once with their own part of the sound, down at a steady speed (from the top in about 0.6 s), as the sound bars' do. levels: about 0..1, past 1 in loud songs: room is kept for that, so their hits still show
fn stand(lens: &mut [f32; LENS], now: &[f32], dt: f32) { for (i, l) in lens.iter_mut().enumerate() { *l = (now.get(i).copied().unwrap_or(0.0) / 1.4).min(1.0).max(*l - 1.6 * dt).max(0.0); } }

pub struct Rings { lens: [f32; LENS], kick: Kick, bars: Bars, pub low: Option<std::rc::Rc<crate::nwall::Cut>>, beat: f32, run: f32, time: f64, flow: f32, cols: Option<[[f32; 4]; 3]>, gpu: Option<Rc<Gpu>>, bad: bool,
    pub at: Option<[f32; 4]>, pub ride: bool, mid: Option<[f32; 4]>, centre: bool } // at: where the rings should come from, as parts of the screen (the album cover's place, told by Home and the Music page; None: the middle), and how far from there the circle of bars stands and how long its bars get, as parts of its height; ride: that place is itself flying in, so they move with it, no glide; mid: where they do now, gliding there; centre: the circle in the middle of the screen instead (look switch "barsmid")
impl Default for Rings { fn default() -> Self { Rings { lens: [0.0; LENS], kick: Kick::default(), bars: Bars::default(), low: None, beat: 0.0, run: 0.0, time: 6.0, flow: 0.0, cols: None, gpu: None, bad: false, at: None, ride: false, mid: None, centre: false } } }
impl Rings {
    // still changing (`playing`: a song plays): the next frame is wanted
    pub fn moving(&self, s: &J, playing: bool) -> bool { playing || s.get("wallRingIdle").str() == "drift" && !circle(s) || self.run > 0.0 || self.gliding() || self.cols.is_some_and(|c| c != goal(s)) }
    fn place(&self) -> Option<[f32; 4]> { if self.centre { Some(MIDDLE) } else { self.at } }
    fn gliding(&self) -> bool { let at = self.place(); self.mid != at && (self.mid.is_some() || at.is_some()) && self.mid != Some(at.unwrap_or(MIDDLE)) }
    // the screen refreshes each frame lasts while they follow music, settle or glide: main.rs waits for them. 0: only drifting, on the timer
    pub fn pace(&self, playing: bool) -> u32 { if playing || self.run > 0.0 || self.gliding() { crate::anim::refreshes(crate::nwall::ring_fps()) } else { 0 } }
    // the time between two frames (drifting: about 30 a second, a tenth of a refresh short so the one aimed at is not missed)
    pub fn period(&self, playing: bool) -> Duration { match self.pace(playing) { 0 => crate::anim::frame() * crate::anim::refreshes(30.0) - crate::anim::frame() / 10, n => crate::anim::paced(n) } }
    pub fn forget(&mut self) { self.gpu = None; self.bad = false; }
    // the time since the last frame gone by: the sound in, the rings on their way
    fn step(&mut self, s: &J, dt: f32, playing: bool) {
        self.centre = circle(s) && s.get("beta").has_str("barsmid");
        if circle(s) { stand(&mut self.lens, &if playing { crate::media::levels(LENS, true) } else { vec![] }, dt); }
        let fast = if circle(s) { 0.0 } else if playing { let l = crate::media::levels(64, false); let v = self.bars.step(&l, dt); self.kick.step(&l, dt) + self.kick.lull * (FAST * self.bars.pace() * v + PUNCH * self.bars.jump) } else { self.kick.jump = 0.0; self.bars.v = 0.0; self.bars.jump = 0.0; 0.0 };
        // (how thick the lines are: up over two or three frames, so the eye sees them swell)
        let now = (0.45 * self.kick.jump).max(self.kick.lull * self.bars.jump.max(0.3 * self.bars.v)); // (0.45: much thicker lines flash over the whole screen)
        self.beat += (now - self.beat) * (dt * if now > self.beat { 80.0 } else { 20.0 }).min(1.0);
        let to = if playing { 1.0 } else { 0.0 };
        self.run += (to - self.run) * (dt * if playing { 8.0 } else { 1.6 }).min(1.0); // (going again at once: a skip pauses the music for a moment)
        if !playing && self.run < 0.01 { self.run = 0.0; self.beat = 0.0; }
        // (always outward, never back. Paused, "Keep drifting" flows as it always did)
        let drift = if s.get("wallRingIdle").str() == "drift" { 0.3 * (1.0 - self.run) } else { 0.0 };
        self.time = (self.time + (dt * (0.15 * self.run + drift)) as f64) % 100_000.0; // (f64: after a day or two an f32 is too coarse for one frame's step, and the bending stopped)
        let was = self.flow;
        self.flow = (self.flow + dt * (0.02 * self.run + 0.28 * drift + fast)) % 1000.0;
        // the circle turns as the vinyl record does, once in 15 seconds, and slows to a stop with the music (look switch "barsspin")
        if circle(s) { self.flow = if s.get("beta").has_str("barsspin") { (was + dt * self.run / 15.0) % 1.0 } else { 0.0 }; }
        // the place they come from: there at once the first time (and with no time passing: a snapshot, a paused battery), else a glide of about half a second
        let to = self.place().unwrap_or(MIDDLE);
        self.mid = match self.mid { Some(m) if dt > 0.0 && !self.ride => { let g = |a: f32, b: f32| { let v = a + (b - a) * (dt * 7.0).min(1.0); if (v - b).abs() < 0.0005 { b } else { v } }; Some(std::array::from_fn(|i| g(m[i], to[i]))) } _ => self.place() };
        let goal = goal(s); // (a new song: its colour over about a second; at once with no time passing, a paused battery)
        let c = self.cols.get_or_insert(goal);
        for (a, b) in c.iter_mut().flatten().zip(goal.iter().flatten()) { *a += (b - *a) * if dt > 0.0 { (dt * 3.0).min(1.0) } else { 1.0 }; if (*a - b).abs() < 0.004 { *a = *b; } }
    }
    // this frame's picture; None: the graphics card can't (the picture or video shows instead)
    pub fn frame(&mut self, rt: &ID2D1RenderTarget, s: &J, px: (u32, u32), dt: f32, playing: bool, cut: bool) -> Option<ID2D1Bitmap> { // (cut: its lowest rows kept in `low`, for the taskbar)
        let frozen = crate::nhome::FROZEN.load(std::sync::atomic::Ordering::Relaxed);
        self.step(s, if frozen { 0.0 } else { dt }, playing && !frozen);
        if let Some(b) = std::env::var("DUSKSCAPE_BARS_SAMPLE").ok().and_then(|v| v.parse().ok()) { self.beat = b; if !circle(s) { self.flow = 0.87 * (1.0 - b); } self.lens = std::array::from_fn(|i| { let t = i as f32; b * (0.62 - 0.008 * t + 0.2 * (t * 0.9).sin() * (t * 0.37).cos() + 0.1 * (t * 2.3).sin()) }); } // (snapshots: a made-up hit, from 1, just heard, to 0, died away)
        let sc = ((px.1 as f32 / 1.5).clamp(720.0, 1440.0) / px.1.max(1) as f32).min(1.0); // (two thirds of the screen's lines, 720 to 1440, then stretched: looks the same, at under half the work)
        let size = (((px.0 as f32 * sc) as u32).max(1), ((px.1 as f32 * sc) as u32).max(1));
        if self.bad { return None; }
        let ([mx, my, round, long], (w, h)) = (self.mid.unwrap_or(MIDDLE), (size.0 as f32, size.1 as f32));
        let c = Consts { mid: [(2.0 * mx - 1.0) * w / w.min(h), (1.0 - 2.0 * my) * h / w.min(h)], round: 2.0 * round * h / w.min(h), long: 2.0 * long * h / w.min(h), bars: self.lens, size: [size.0 as f32, size.1 as f32], time: self.time as f32, flow: self.flow, beat: self.beat, chrome: match s.get("wallRings").str() { "chrome" => 1.0, "bars" => 2.0, _ => 0.0 },
            lines: (s.get("wallRingShape").str() == "lines") as u8 as f32, glow: s.get("beta").has_str("ringglow") as u8 as f32, cols: self.cols? };
        if self.gpu.as_ref().map_or(true, |g| (g.size, g.clear, g.kind) != (size, circle(s), c.kind())) { self.gpu = unsafe { Gpu::shared(rt, size, circle(s), c.kind()) }; self.bad = self.gpu.is_none(); }
        let t0 = std::time::Instant::now(); let b = unsafe { self.gpu.as_ref()?.draw(&c) }; crate::prof("background: music rings", t0);
        self.low = (cut && b.is_some()).then(|| crate::nwall::Cut::rings(self.low.take(), c, size.0, size.1, crate::nwall::from_bar(s, px, crate::gfx::scale_of(rt))));
        if b.is_none() { self.gpu = None; } // (the graphics card was reset: made again next frame)
        b
    }
}
const MIDDLE: [f32; 4] = [0.5, 0.5, 0.24, 0.24]; // (no cover's place known, or "In the middle of the screen")
// dark, main and highlight colour (the circle of bars: not used, at the tips, at the inside): silk's and chrome's own, re-dyed with the song's cover
fn goal(s: &J) -> [[f32; 4]; 3] {
    let chrome = s.get("wallRings").str() == "chrome";
    let cover = cover();
    let f = |h: &str| { let c = hex(h, 1.0); [c.r, c.g, c.b, 1.0] };
    if cover.is_empty() { return if circle(s) { [[0.0; 4], f("#c800b8"), f("#ff8ae8")] } else if chrome { [f("#070908"), f("#74877e"), f("#f4f9f6")] } else { [f("#0a0613"), f("#5526d6"), f("#f3cfe6")] }; }
    let c = f(&cover);
    let mix = |a: [f32; 4], b: [f32; 4], t: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    let (black, white) = ([0.02, 0.02, 0.02, 1.0], [1.0; 4]);
    if circle(s) { let v = vivid(c); [[0.0; 4], mix(black, v, 0.78), mix(white, v, 0.76)] } else if chrome { [mix(black, c, 0.03), mix([0.45, 0.47, 0.47, 1.0], c, 0.45), mix(white, c, 0.08)] } else { [mix(black, c, 0.06), mix(black, c, 0.88), mix(white, c, 0.22)] }
}

// the same colour at full brightness and much stronger; silver (a grey cover) stays silver
pub fn vivid(c: [f32; 4]) -> [f32; 4] {
    let top = c[0].max(c[1]).max(c[2]).max(0.01); let sat = 1.0 - c[0].min(c[1]).min(c[2]) / top;
    let k = if sat < 0.1 { 1.0 } else { (sat * 1.8).min(0.95) / sat };
    [0, 1, 2, 3].map(|i| if i == 3 { 1.0 } else { 1.0 - (1.0 - c[i] / top) * k })
}

// The rings' program as a Direct2D effect: it runs inside the drawing surface's own connection to the graphics card. (A connection of its own, as it was,
// cost about 7 MB of memory a screen: Direct2D won't share a window surface's, so every frame was copied through ordinary memory.)
// Six programs, sent the same numbers the same way, each made ready only when first used. kind: 0 the rings, 1 to 3 the moving ink in water, with bubbles and as the edge light (nink.rs), 4 and 5 the live wallpapers (nglow.rs)
const KINDS: usize = 6;
const fn ids(first: u128) -> [GUID; KINDS] { let (mut all, mut n) = ([GUID::from_u128(0); KINDS], 0); while n < KINDS { all[n] = GUID::from_u128(first + n as u128); n += 1; } all }
static EFFECTS: [GUID; KINDS] = ids(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4200);
static IDS: [GUID; KINDS] = ids(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4300); // (their programs')
#[windows::core::implement(ID2D1EffectImpl, ID2D1DrawTransform)]
struct Effect { kind: usize, c: Cell<Consts>, info: RefCell<Option<ID2D1DrawInfo>> }
impl ID2D1EffectImpl_Impl for Effect_Impl {
    fn Initialize(&self, ctx: Ref<ID2D1EffectContext>, graph: Ref<ID2D1TransformGraph>) -> Result<()> { unsafe {
        ctx.ok()?.LoadPixelShader(&IDS[self.kind], program(self.kind).ok_or(E_FAIL)?)?;
        graph.ok()?.SetSingleTransformNode(&self.to_interface::<ID2D1DrawTransform>())
    } }
    fn PrepareForRender(&self, _: D2D1_CHANGE_TYPE) -> Result<()> { let c = self.c.get(); unsafe { self.info.borrow().as_ref().ok_or(E_FAIL)?.SetPixelShaderConstantBuffer(c.bytes()) } }
    fn SetGraph(&self, _: Ref<ID2D1TransformGraph>) -> Result<()> { Err(E_NOTIMPL.into()) } // (only for effects with a changing number of inputs)
}
impl ID2D1DrawTransform_Impl for Effect_Impl {
    fn SetDrawInfo(&self, info: Ref<ID2D1DrawInfo>) -> Result<()> { let i = info.ok()?; unsafe { i.SetPixelShader(&IDS[self.kind], D2D1_PIXEL_OPTIONS_NONE)?; } *self.info.borrow_mut() = Some(i.clone()); Ok(()) }
}
impl ID2D1Transform_Impl for Effect_Impl {
    fn MapOutputRectToInputRects(&self, _: *const RECT, _: *mut RECT, _: u32) -> Result<()> { Ok(()) }
    fn MapInputRectsToOutputRect(&self, _: *const RECT, _: *const RECT, _: u32, out: *mut RECT, solid: *mut RECT) -> Result<()> { let r = self.whole(); unsafe { *out = r; *solid = if self.c.get().chrome == 2.0 { RECT::default() } else { r }; } Ok(()) }
    fn MapInvalidRect(&self, _: u32, _: &RECT) -> Result<RECT> { Ok(self.whole()) }
}
impl ID2D1TransformNode_Impl for Effect_Impl { fn GetInputCount(&self) -> u32 { 0 } }
impl Effect { fn whole(&self) -> RECT { let [w, h] = self.c.get().size; RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 } } }
unsafe extern "system" fn make(out: OutRef<IUnknown>) -> HRESULT { out.write(Some(ID2D1EffectImpl::from(Effect { kind: MAKING.get(), c: Default::default(), info: Default::default() }).into())).into() }
unsafe extern "system" fn told(fx: Ref<IUnknown>, data: *const u8, len: u32) -> HRESULT {
    let Some(fx) = fx.as_ref() else { return E_FAIL }; if len as usize != size_of::<Consts>() { return E_FAIL; }
    match fx.cast_object_ref::<Effect>() { Ok(e) => { e.c.set(std::ptr::read_unaligned(data as *const Consts)); HRESULT(0) } Err(e) => e.code() }
}
thread_local! { static KNOWN: Cell<[bool; KINDS]> = const { Cell::new([false; KINDS]) }; static MAKING: Cell<usize> = const { Cell::new(0) }; } // (Direct2D has been told of the effect, one a kind; gfx.rs keeps one Direct2D a thread. MAKING: the kind `make` is asked for now)
unsafe fn effect(dc: &ID2D1DeviceContext, kind: usize) -> Option<ID2D1Effect> { known(kind)?; MAKING.set(kind); dc.CreateEffect(&EFFECTS[kind]).ok() }
fn known(kind: usize) -> Option<()> {
    let mut done = KNOWN.get(); if done[kind] { return Some(()); }
    let xml = "<?xml version='1.0'?><Effect><Property name='DisplayName' type='string' value='Rings'/><Property name='Author' type='string' value='duskscape.'/><Property name='Category' type='string' value='Background'/><Property name='Description' type='string' value='Music rings'/><Inputs/><Property name='Now' type='blob'><Property name='DisplayName' type='string' value='Now'/></Property></Effect>";
    let (xml, now) = (crate::wide(xml), crate::wide("Now"));
    let set = [D2D1_PROPERTY_BINDING { propertyName: PCWSTR(now.as_ptr()), setFunction: Some(told), getFunction: None }];
    crate::gfx::with(|g| unsafe { g.d2d.cast::<ID2D1Factory1>()?.RegisterEffectFromString(&EFFECTS[kind], PCWSTR(xml.as_ptr()), Some(&set), Some(make)) }).ok()?;
    done[kind] = true; KNOWN.set(done); Some(())
}

// the rings' picture for one window: `at` of it (the taskbar's: only the part next to it)
pub struct Gpu { pub size: (u32, u32), at: crate::nwall::Band, clear: bool, pub kind: usize, on: ID2D1Device, pic: ID2D1BitmapRenderTarget, dc: ID2D1DeviceContext, fx: ID2D1Effect, last: Cell<Option<Consts>> } // (last: the numbers the picture was drawn with)
thread_local! { static SHARED: RefCell<Vec<Weak<Gpu>>> = const { RefCell::new(vec![]) }; }
impl Gpu {
    // ...the same one for every screen of that size: each fills it and draws it into its own frame before the next one's turn (3.5 MB of graphics memory less a 1920x1080 screen, 14 a 4K one). Not for something that draws the picture again later without filling it, as a taskbar does
    pub unsafe fn shared(rt: &ID2D1RenderTarget, size: (u32, u32), clear: bool, kind: usize) -> Option<Rc<Gpu>> { let on = rt.cast::<ID2D1DeviceContext>().ok()?.GetDevice().ok()?;
        SHARED.with(|l| { let mut l = l.borrow_mut(); l.retain(|g| g.strong_count() > 0); if let Some(g) = l.iter().filter_map(Weak::upgrade).find(|g| (g.size, g.clear, g.kind) == (size, clear, kind) && g.on == on) { return Some(g); }
            let g = Rc::new(Gpu::new(rt, size, (0, 0, size.0, size.1), clear, kind)?); l.push(Rc::downgrade(&g)); Some(g) })
    }
    pub unsafe fn new(rt: &ID2D1RenderTarget, size: (u32, u32), at: crate::nwall::Band, clear: bool, kind: usize) -> Option<Gpu> {
        let (w, h) = (at.2, at.3);
        let format = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: if clear { D2D1_ALPHA_MODE_PREMULTIPLIED } else { D2D1_ALPHA_MODE_IGNORE } }; // (clear: see-through but for what is drawn, the circle of bars)
        let pic = rt.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: w as f32, height: h as f32 }), Some(&D2D_SIZE_U { width: w, height: h }), Some(&format), D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE).ok()?;
        let dc: ID2D1DeviceContext = pic.cast().ok()?;
        let (fx, on) = (effect(&dc, kind)?, dc.GetDevice().ok()?);
        Some(Gpu { size, at, clear, kind, on, pic, dc, fx, last: Cell::new(None) })
    }
    pub unsafe fn draw(&self, c: &Consts) -> Option<ID2D1Bitmap> {
        if self.last.take().is_some_and(|l| l.bytes() == c.bytes()) { self.last.set(Some(*c)); return self.pic.GetBitmap().ok(); } // (paused and settled: the same picture again)
        self.fx.SetValue(0, D2D1_PROPERTY_TYPE_BLOB, c.bytes()).ok()?;
        self.dc.BeginDraw(); if self.clear { self.dc.Clear(None); }
        self.dc.DrawImage(&self.fx.GetOutput().ok()?, Some(&crate::gfx::v2(-(self.at.0 as f32), -(self.at.1 as f32))), None, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        self.dc.EndDraw(None, None).ok()?; self.last.set(Some(*c));
        self.pic.GetBitmap().ok()
    }
}
// ...or with no picture between: the program drawn straight into the window's own frame, from its corner, pixel for pixel (nglow.rs). fx: the effect, kept for the next frame, and its kind
pub unsafe fn straight(rt: &ID2D1RenderTarget, fx: &mut Option<(usize, ID2D1Effect)>, c: &Consts) -> Option<()> {
    let kind = c.kind(); let dc: ID2D1DeviceContext = rt.cast().ok()?;
    if fx.as_ref().is_none_or(|f| f.0 != kind) { *fx = Some((kind, effect(&dc, kind)?)); }
    let fx = &fx.as_ref()?.1; fx.SetValue(0, D2D1_PROPERTY_TYPE_BLOB, c.bytes()).ok()?; let out = fx.GetOutput().ok()?;
    let (unit, mut m) = (dc.GetUnitMode(), crate::gfx::Matrix3x2::identity()); dc.GetTransform(&mut m);
    dc.SetTransform(&crate::gfx::Matrix3x2::identity()); dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
    dc.DrawImage(&out, None, None, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
    dc.SetUnitMode(unit); dc.SetTransform(&m); Some(())
}
// the same frame's `at`, for another window (the taskbar)
pub fn rows(gpu: &mut Option<Gpu>, rt: &ID2D1RenderTarget, c: &Consts, at: crate::nwall::Band) -> Option<ID2D1Bitmap> {
    let (size, kind) = ((c.size[0] as u32, c.size[1] as u32), c.kind());
    if gpu.as_ref().map_or(true, |g| g.size != size || g.at != at || g.kind != kind) { *gpu = unsafe { Gpu::new(rt, size, at, false, kind) }; }
    let b = unsafe { gpu.as_ref()?.draw(c) }; if b.is_none() { *gpu = None; } b
}

// The programs made ready for the graphics card, each .hlsl's one after the other: the text's fingerprint (10 letters), then the programs. After changing rings.hlsl: cargo test --release make_the_rings_ready -- --ignored
static READY: &[u8] = include_bytes!("rings.cso");
fn program(kind: usize) -> Option<&'static [u8]> { let (all, before) = match kind { 0 => (READY, 0), 1..4 => (crate::nink::READY, kind - 1), 4 => (crate::nglow::READY, 0), _ => (crate::nglow::OURS, 0) };
    let mut left = &all[10..]; for _ in 0..before { left = crate::nrain::split(left)?.1; } Some(crate::nrain::split(left)?.0) }
// what those files hold, made by Windows' own compiler (up to 7 seconds)
#[cfg(test)] pub fn mark(text: &str) -> String { crate::hub::util::md5_10(text.replace('\r', "").as_bytes()) }
#[cfg(test)] pub fn made(text: &str, first_lines: &[&str]) -> Vec<u8> { let mut out = mark(text).into_bytes(); for l in first_lines { out.extend(compile(&format!("{l}{text}"), "ps", "ps_4_0").unwrap()); } out }
#[cfg(test)] pub fn compile(src: &str, entry: &str, model: &str) -> Option<Vec<u8>> {
    #[link(name = "kernel32")] extern "system" { fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize; fn GetProcAddress(lib: isize, name: *const u8) -> usize; fn FreeLibrary(lib: isize) -> i32; }
    type Compile = unsafe extern "system" fn(*const u8, usize, PCSTR, *const u8, *const u8, PCSTR, PCSTR, u32, u32, *mut Option<ID3DBlob>, *mut Option<ID3DBlob>) -> i32;
    let (entry, model) = (format!("{entry}\0"), format!("{model}\0"));
    unsafe {
        let lib = LoadLibraryExW(crate::wide("d3dcompiler_47.dll").as_ptr(), 0, 0x800); // (0x800: from System32 only)
        if lib == 0 { return None; }
        let f = GetProcAddress(lib, c"D3DCompile".as_ptr() as _);
        let (mut code, mut err) = (None, None);
        if f != 0 { std::mem::transmute::<usize, Compile>(f)(src.as_ptr(), src.len(), PCSTR::null(), std::ptr::null(), std::ptr::null(), PCSTR(entry.as_ptr()), PCSTR(model.as_ptr()), 1 << 15, 0, &mut code, &mut err); }
        let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec();
        if let (None, Some(e)) = (&code, &err) { eprintln!("the graphics card's program: {}", String::from_utf8_lossy(&bytes(e))); }
        let out = code.as_ref().map(bytes);
        drop((code, err)); FreeLibrary(lib); // (what it handed out goes first: its code lives in there)
        out
    }
}

#[cfg(test)]
mod tests {
    // (two effects with one id: Direct2D runs the first program for both. The letters stood in for the live wallpapers that way)
    #[test]
    fn every_effect_has_an_id_of_its_own() { let mut all: Vec<_> = super::EFFECTS.iter().chain(&super::IDS).chain(&crate::nrain::GUIDS).chain(&crate::nascii::GUIDS).chain(&crate::nplanes::GUIDS).map(|g| g.to_u128()).collect(); let n = all.len(); all.sort(); all.dedup(); assert_eq!(all.len(), n); }
    use super::*;
    // the rings go faster while the visualizer's bars are up, in a loud song and a quiet one alike; silence and bars that hardly move leave them all but still
    #[test]
    fn as_fast_as_the_bars() {
        let run = |low: f32, high: f32| { let (mut b, mut up, mut down) = (Bars::default(), 0.0, 0.0);
            for i in 0..1800 { let on = i / 30 % 2 == 0; let v = b.step(&[if on { high } else { low }; 64], 1.0 / 120.0); assert!((0.0..=1.0).contains(&v)); if i >= 1200 { if on { up += v } else { down += v } } }
            (up / 300.0, down / 300.0) };
        for (low, high) in [(0.6, 0.9), (0.15, 0.35)] { let (up, down) = run(low, high); assert!(up > 0.5 && up > 1.8 * down, "{low} {high}: {up} {down}"); }
        for (low, high) in [(0.0, 0.0), (0.4, 0.42)] { let (up, down) = run(low, high); assert!(up < 0.1 && down < 0.1, "{low} {high}: {up} {down}"); }
    }
    // bars that jump punch, in all of them or in a few (a ding), the bigger one harder; bars that climb slowly do not
    #[test]
    fn a_jump_punches() {
        let run = |some: usize, high: f32, secs: f32| { let mut b = Bars::default(); let mut most = 0.0f32;
            for i in 0..960 { let t = i as f32 / 120.0; let mut l = [0.3f32; 64]; if t > 2.0 && t < 2.2 { l = [0.8; 64]; } // (one big jump first: what the others are beside)
                if t > 5.0 { for x in &mut l[20..20 + some] { *x += (high * ((t - 5.0) / secs).min(1.0)).min(high); } }
                b.step(&l, 1.0 / 120.0); if t > 5.0 { most = most.max(b.jump); } } most };
        let (all, few, small, slow) = (run(44, 0.5, 0.02), run(12, 0.6, 0.02), run(44, 0.2, 0.02), run(44, 0.5, 2.0));
        assert!(all > 0.7 && few > 0.4 && small < 0.4 * all && slow < 0.1, "{all} {few} {small} {slow}");
    }
    // a quick song flows faster than a slow one that is just as loud
    #[test]
    fn a_quick_song_flows_faster() {
        let far = |every: usize| { let (mut b, mut far) = (Kick::default(), 0.0f32); for i in 0..2400 { let l = 0.3 + 0.5 * (-((i % every) as f32) / 12.0).exp(); let v = b.step(&[l; 64], 1.0 / 120.0); if i >= 1200 { far += v / 1200.0; } } far };
        let (slow, quick) = (far(100), far(40)); assert!(quick > 1.5 * slow && quick < 3.0, "{slow} {quick}"); // (72 and 180 a minute)
    }
    // from a kick or clap starting in the sound to the rings having gone a tenth of a gap further for it: soon enough to look like the same moment
    #[test]
    fn hits_show_at_once() {
        let (tau, rate) = (std::f32::consts::TAU, 48000.0f32);
        for (name, kind) in [("kick", 0), ("clap", 1)] {
            let run = |hit: bool| { let (mut b, mut ring, mut seed, mut far, mut out) = (Kick::default(), vec![0.0f32; 2048], 1u32, 0.0f32, vec![]);
                for i in 0..(5.0 * rate) as usize {
                    let t = i as f32 / rate; seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; let nz = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
                    let one = |k: f32| if kind == 0 { 0.6 * (-k * 14.0).exp() * (tau * 60.0 * k).sin() } else { 0.3 * (-k * 20.0).exp() * nz };
                    let k = (t % 1.0) as f32; let on = t < 4.0 || hit;
                    ring[i % 2048] = 0.05 * (tau * 110.0 * t).sin() + if on { one(k) } else { 0.0 };
                    if i % 400 == 399 { far += b.step(&crate::media::bands(&ring, (i + 1) % 2048, rate, 64, false), 1.0 / 120.0) / 120.0; if t >= 4.0 { out.push(((t - 4.0) * 1000.0, far)); } }
                } out };
            let (with, without) = (run(true), run(false));
            let ms = with.iter().zip(&without).find(|(a, b)| a.1 - b.1 > 0.1).map_or(999.0, |(a, _)| a.0); println!("{name}: shows after {ms:.0} ms");
            assert!(ms < if kind == 0 { 45.0 } else { 65.0 }, /* (a clap has little in the low bands: a frame later) */ "{name}: {ms} ms");
        }
    }
    // loud all the time, with a bass note between the beats: one push on each kick, next to nothing between (it pushed all the time once)
    #[test]
    fn a_loud_song_pushes_on_its_beat() {
        for fps in [30, 60] { let beat = fps / 2; let (mut k, mut on, mut off) = (Kick::default(), 0.0f32, 0.0f32);
            for i in 0..fps * 20 { let at = |from: usize| (-(((i + beat - from) % beat) as f32) / (fps as f32 * 0.08)).exp(); let mut b = [0.8f32; 64]; for x in &mut b[0..12] { *x += 0.4 * at(0) + 0.4 * at(beat / 2); } for x in &mut b[12..18] { *x += 0.4 * at(0) + 0.12 * at(beat / 2); }
                let v = k.step(&b, 1.0 / fps as f32); if i > fps * 5 { if i % beat == 0 { on += v; } else if i % beat == beat / 2 { off += v; } } }
            assert!(on > 6.0 * off && k.lull < 0.01, "{fps}: {on} {off}"); for _ in 0..fps * 8 { k.step(&[0.5; 64], 1.0 / fps as f32); } assert!(k.lull > 0.9); } // (the drums stop: the bars take over)
    }
    // needs DUSKSCAPE_WAV, a 16-bit stereo 48 kHz file: how fast the rings go with it, in rings a second
    #[test] #[ignore]
    fn wav_bars() {
        let b = std::fs::read(std::env::var("DUSKSCAPE_WAV").unwrap()).unwrap(); let (mut s, mut ring, mut v) = (Kick::default(), vec![0.0f32; 2048], vec![]); let (mut hits, mut was) = (0, false);
        for (i, f) in b[44..].chunks_exact(4).enumerate() { let x = |k: usize| i16::from_le_bytes([f[k], f[k + 1]]) as f32 / 65536.0; ring[i % 2048] = x(0) + x(2); if i % 400 == 399 { v.push(s.step(&crate::media::bands(&ring, (i + 1) % 2048, 48000.0, 64, false), 1.0 / 120.0)); if s.jump > 0.5 && !was { hits += 1; } was = s.jump > 0.5; if v.len() % 1200 == 0 { println!("{:.1} hits a second", hits as f32 / 10.0); hits = 0; } } }
        for c in v.chunks(1200) { let mut o = c.to_vec(); o.sort_by(f32::total_cmp); let (mut ups, mut low) = (0, 9.0f32); for x in c { if *x > low + 0.4 { ups += 1; low = 9.0; } low = low.min(*x); if low == 9.0 { low = *x; } } println!("mean {:.2} slow {:.2} fast {:.2} speed-ups {ups}", c.iter().sum::<f32>() / c.len() as f32, o[c.len() / 10], o[c.len() * 9 / 10]); }
    }
    #[test]
    fn the_ready_rings_are_of_this_text() { assert!(READY.starts_with(mark(include_str!("rings.hlsl")).as_bytes()), "rings.hlsl changed: cargo test --release make_the_rings_ready -- --ignored"); assert_eq!(std::mem::size_of::<Consts>() % 16, 0);
        let all: Vec<_> = (0..KINDS).map(|k| program(k).unwrap()).collect(); assert!(all.iter().all(|p| p.starts_with(b"DXBC"))); for (i, p) in all.iter().enumerate() { assert!(!all[..i].contains(p), "{i}"); } } // (every kind has a program, its own)
    #[test] #[ignore]
    fn make_the_rings_ready() { std::fs::write("src/rings.cso", made(include_str!("rings.hlsl"), &[""])).unwrap(); }
    // a paused song: "Settle" comes to a stop, "Keep drifting" never does; other monitors with their own background show none
    #[test]
    fn settle_or_drift() {
        let (settle, drift) = (J::parse(r#"{"wallRings":"silk"}"#), J::parse(r#"{"wallRings":"silk","wallRingIdle":"drift"}"#));
        for s in [&settle, &drift] {
            let mut r = Rings { run: 1.0, ..Default::default() }; r.beat = 1.0;
            r.at = Some([0.5, 0.5, 0.2, 0.2]); r.step(s, 0.0, false); r.at = Some([0.2, 0.4, 0.3, 0.1]); assert!(r.moving(s, false)); // (the cover's place moved: they glide there, then stop)
            for _ in 0..240 { r.step(s, 1.0 / 60.0, false); }
            assert_eq!(r.moving(s, false), std::ptr::eq(s, &drift)); assert_eq!(r.mid, r.at); assert_eq!(r.beat, 0.0);
            assert!(r.moving(s, true));
            r.run = 1.0; r.time = 90_000.0; r.step(s, 1.0 / 60.0, true); assert!((r.time - 90_000.0025).abs() < 1e-4); // (days in, a frame still moves it as far)
        }
        assert!(on(&settle, true) && !on(&J::parse("{}"), false));
        assert!(!on(&J::parse(r#"{"wallRings":"silk","wallOther":"own"}"#), true) && on(&J::parse(r#"{"wallRings":"silk","wallOther":"own"}"#), false));
    }
    // the circle of bars: a hit shows at once and falls back softly, a loud song's hits still stand out, silence comes to rest (even with the rings' "Keep drifting" left on)
    #[test]
    fn the_circle_follows_the_sound() {
        let mut l = [0.0; LENS]; stand(&mut l, &[0.7; LENS], 0.008); assert_eq!(l, [0.5; LENS]);
        stand(&mut l, &[0.0; LENS], 0.1); assert!(l[0] > 0.3 && l[0] < 0.4, "{}", l[0]);
        stand(&mut l, &[1.0; LENS], 0.008); let loud = l[0]; stand(&mut l, &[1.3; LENS], 0.008); assert!(l[0] > loud + 0.15 && l[0] <= 1.0);
        let (s, mut r) = (J::parse(r#"{"wallRings":"bars","wallRingIdle":"drift"}"#), Rings { run: 1.0, lens: l, ..Default::default() });
        for _ in 0..240 { r.step(&s, 1.0 / 60.0, false); } assert!(!r.moving(&s, false) && r.moving(&s, true)); assert_eq!(r.lens, [0.0; LENS]);
    }
    // the circle turns only while the music plays and only when asked; "In the middle of the screen" glides there and back; a dull cover gets a vivid colour of the same kind, a grey one stays grey
    #[test]
    fn the_circle_spins_centres_and_shines() {
        let with = |b: &str| J::parse(&format!(r#"{{"wallRings":"bars","beta":[{b}]}}"#)); let mut r = Rings { at: Some([0.2, 0.4, 0.3, 0.1]), ..Default::default() };
        r.step(&with(""), 0.0, false); assert!(r.mid == r.at && r.flow == 0.0);
        let s = with(r#""barsmid","barsspin""#); r.run = 1.0; r.step(&s, 0.1, false); assert!(r.flow > 0.0 && r.moving(&s, false));
        for _ in 0..400 { r.step(&s, 1.0 / 60.0, false); } let f = r.flow; r.step(&s, 1.0, false); assert!(r.mid == Some(MIDDLE) && r.flow == f && !r.gliding());
        for _ in 0..400 { r.step(&with(""), 1.0 / 60.0, false); } assert!(r.mid == r.at && r.flow == 0.0);
        let v = vivid([0.5, 0.35, 0.3, 1.0]); assert!(v[0] == 1.0 && v[1] > v[2] && v[2] < 0.35, "{v:?}"); let g = vivid([0.78, 0.78, 0.82, 1.0]); assert!(g[0] > 0.9, "{g:?}");
    }
    // standing still on battery: another choice's colours are there at once
    #[test]
    fn the_colours_change_with_no_time_passing() {
        let (silk, chrome, mut r) = (J::parse(r#"{"wallRings":"silk"}"#), J::parse(r#"{"wallRings":"chrome"}"#), Rings::default());
        r.step(&silk, 0.0, false); r.step(&chrome, 0.0, false); assert!(r.cols == Some(goal(&chrome)) && goal(&silk) != goal(&chrome));
    }
    // Minimal's cover flying in from above: the circle is where the cover is at once, not on its way there from the last page's place; then it glides again
    #[test]
    fn the_circle_rides_the_fly_in() {
        let s = J::parse(r#"{"wallRings":"bars"}"#); let mut r = Rings { at: Some([0.5, -0.3, 0.2, 0.2]), ride: true, mid: Some([0.2, 0.5, 0.2, 0.2]), ..Default::default() };
        r.step(&s, 0.01, true); assert!(r.mid == r.at); r.ride = false; r.at = Some([0.5, 0.4, 0.2, 0.2]); r.step(&s, 0.01, true); assert!(r.mid != r.at && r.gliding());
    }
    // two screens of one size fill one picture in turn, another size or kind has its own, and it goes with the last of them
    #[test]
    fn screens_share_the_picture() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let win = || crate::gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 640, 360, 0, 0, 0, std::ptr::null()), 640, 360, 1.0).unwrap(); let (a, b) = (win(), win());
        let get = |x: &crate::gfx::Surface, size, kind| Gpu::shared(&x.rt(), size, false, kind).unwrap(); let (one, two) = (get(&a, (640, 360), 0), get(&b, (640, 360), 0));
        assert!(Rc::ptr_eq(&one, &two) && !Rc::ptr_eq(&one, &get(&b, (320, 180), 0)) && !Rc::ptr_eq(&one, &get(&b, (640, 360), 3))); let was = Rc::downgrade(&one); drop((one, two)); assert!(was.upgrade().is_none());
    } }
    // it really draws, into a picture in memory (the snapshots) and into a window's own surface (hidden), and Direct2D still draws after it. Timings with --nocapture
    #[test]
    fn it_draws() {
        use crate::gfx;
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; fn DestroyWindow(h: isize) -> i32; }
        let (w, h) = (1920u32, 1080u32);
        let hwnd = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, 0, std::ptr::null()) }; // (a popup never shown)
        let (_keep, mem) = gfx::offscreen(w, h, 1.0).unwrap();
        let shown = gfx::surface(hwnd, w, h, 1.0).unwrap(); let win = shown.rt();
        for (name, rt) in [("memory", &mem), ("window", &win)] {
            for s in [r#"{"wallRings":"silk"}"#, r#"{"wallRings":"chrome","wallRingShape":"lines"}"#, r#"{"wallRings":"bars"}"#] {
                let (s, mut r) = (J::parse(s), Rings::default());
                
                for i in 0..30 {
                    let t = std::time::Instant::now();
                    unsafe { rt.BeginDraw(); rt.Clear(None); }
                    let b = r.frame(rt, &s, (w, h), 0.016, false, i % 2 == 0).unwrap_or_else(|| panic!("{name}: no picture"));
                    if circle(&s) { gfx::fill(rt, gfx::rect(0.0, 0.0, w as f32, h as f32), 0.0, hex("#0000c8", 1.0)); } // (something behind it, that must show)
                    gfx::draw(rt, &b, gfx::rect(0.0, 0.0, w as f32, h as f32), 1.0); gfx::fill(rt, gfx::rect(0.0, 0.0, 50.0, 50.0), 0.0, hex("#ff0000", 1.0));
                    unsafe { rt.EndDraw(None, None) }.unwrap();
                    if i == 0 || i == 29 { println!("{name} frame {i}: {:?}", t.elapsed()); }
                }
                if name == "memory" { let mut px = vec![0u8; (w * h * 4) as usize]; unsafe { _keep.CopyPixels(std::ptr::null(), w * 4, &mut px) }.unwrap();
                    assert_eq!(&px[..3], &[0, 0, 255]); let lit = px.chunks(4).filter(|c| c[..3].iter().any(|v| *v > 60)).count(); assert!(lit > 50_000, "{lit}");
                    if circle(&s) { let at = |x: u32, y: u32| px[((y * w + x) * 4) as usize..][..3].to_vec(); assert_eq!(at(960, 540), [200, 0, 0]); assert_eq!(at(1800, 1000), [200, 0, 0]); assert!(px.chunks(4).any(|c| c[1] > 90 && c[2] > 200)); } }
            }
        }
        drop(win); unsafe { DestroyWindow(hwnd); }
    }
}
