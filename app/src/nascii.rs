// ---- the background in letters (Settings > Background > Effects > ASCII letters): whatever background is there, drawn as small letters in its own colours ----
// A small program on the graphics card (ascii.hlsl) over the finished background, as the rain (nrain.rs): it gets a copy of it, a strip at a time (let go at once, not kept) and a sheet
// of letters. Off until chosen; no thread. Still: nothing moves by itself. Flicker: a few letters swap about eight times a second, more of them on a beat.
use crate::json::J;
use std::cell::{Cell, RefCell};
use windows::core::{Interface, IUnknown, IUnknownImpl, OutRef, Ref, Result, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;

pub const PERIOD: std::time::Duration = std::time::Duration::from_millis(120);
pub fn on(s: &J) -> bool { !s.get("wallAscii").str().is_empty() }
pub fn on_music(s: &J) -> bool { *s.get("wallAsciiMusic") != J::Bool(false) } // (the Music page too, unless switched off)
pub fn moves(s: &J) -> bool { s.get("wallAscii").str() == "flicker" }

// how strong the letters' colours are, in percent (the background's right-click menu); 100: as they come
pub fn vivid(s: &J) -> f64 { let n = s.get("wallAsciiVivid").num(); if n > 0.0 { n } else { 100.0 } }

// ascii.hlsl made ready for the graphics card, as rain.cso. After changing ascii.hlsl: cargo test --release make_the_letters_ready -- --ignored
static READY: &[u8] = include_bytes!("ascii.cso");
const MANY: usize = 64; // steps from the emptiest letter to the fullest
const LETTERS: &str = " .'`,:;-~_=+*^\"!|/\\()<>[]{}?1il7rcvxzsoeanutjfLJCTYVXZUFPSEAGKRHDBNOQ023456789wmqpdbkhg&%#@MW$";

// Which letters are swapped now: one for every monitor and the taskbar
#[derive(Clone, Copy, Default)]
struct Say { turn: f32, amount: f32 }
thread_local! { static NOW: Cell<Say> = Cell::default(); static SHEET: RefCell<Option<((u32, u32), crate::gfx::Px)>> = const { RefCell::new(None) }; }
// which swap is on screen now, for a window that follows another's (0: none, nothing swaps)
pub fn turn(s: &J) -> u64 { if moves(s) { NOW.get().turn as u64 + 1 } else { 0 } }
pub fn step(s: &J, playing: bool, held: bool) {
    if !moves(s) { NOW.set(Say::default()); return; } if held { return; }
    if crate::nhome::FROZEN.load(std::sync::atomic::Ordering::Relaxed) { NOW.set(Say { turn: 7.0, amount: 0.04 }); return; }
    let turn = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() / PERIOD.as_millis()) % 4096) as f32;
    if NOW.get().turn == turn { return; } // (one amount for the whole turn: following the bass on every frame, cells popped in and out between turns)
    let bass = if playing { crate::nwall::listen(); crate::media::spectrum(16).iter().take(3).fold(0.0f32, |a, v| a.max(*v)) } else { 0.0 };
    NOW.set(Say { turn, amount: 0.015 + 0.12 * bass.clamp(0.0, 1.0).powi(2) });
}

// One letter's cell in screen pixels, for the size chosen (6..24)
fn cell(s: &J, k: f32) -> (u32, u32) { let n = s.get("wallAsciiSize").num() as f32; let n = if n > 0.0 { n.clamp(6.0, 24.0) } else { 9.0 } * k; (((n * 0.58).round() as u32).max(3), ((n * 1.02).round() as u32).max(6)) }
// Every letter drawn once at that size, then MANY of them side by side by how much of the cell they fill
fn sheet((w, h): (u32, u32)) -> Option<crate::gfx::Px> {
    let all: Vec<char> = LETTERS.chars().collect(); let wide = w * all.len() as u32;
    let (keep, rt) = crate::gfx::offscreen(wide, h, 1.0)?; let f = crate::gfx::font("Consolas", 700, h as f32 / 0.98)?;
    unsafe { rt.BeginDraw(); rt.Clear(None); rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); }
    for (i, c) in all.iter().enumerate() { if let Some(l) = crate::gfx::line(&f, &c.to_string(), 1e4, h as f32, 0.0) { crate::gfx::text(&rt, &l, (i as u32 * w) as f32 + (w as f32 - l.width) / 2.0, 0.0, crate::gfx::rgba(255, 255, 255, 1.0)); } }
    if !crate::gfx::end(&rt) { return None; }
    let mut px = vec![0u8; (wide * h * 4) as usize]; unsafe { keep.CopyPixels(std::ptr::null(), wide * 4, &mut px) }.ok()?;
    let at = |i: usize, x: u32, y: u32| px[((y * wide + i as u32 * w + x) * 4 + 3) as usize];
    let ink: Vec<u32> = (0..all.len()).map(|i| (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| at(i, x, y) as u32).sum()).collect(); let most = ink[all.iter().position(|c| *c == '$')?]; // ($ is the brightest: M, W and Q made stripes)
    let wide = w * MANY as u32; let mut out = vec![0u8; (wide * h * 4) as usize];
    for n in 0..MANY { let want = most * n as u32 / (MANY as u32 - 1); let i = (0..ink.len()).min_by_key(|&i| ink[i].abs_diff(want))?;
        for y in 0..h { for x in 0..w { let p = ((y * wide + n as u32 * w + x) * 4) as usize; out[p..p + 4].fill(at(i, x, y)); } } }
    Some(crate::gfx::Px { w: wide, h, px: out })
}

#[repr(C)] #[derive(Clone, Copy, Default)]
struct Consts { at: [f32; 2], size: [f32; 2], cell: [f32; 2], many: f32, turn: f32, amount: f32, vivid: f32, none: [f32; 2] } // (as ascii.hlsl's)
impl Consts { fn bytes(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self as *const Consts as *const u8, size_of::<Consts>()) } } }

#[derive(Default)]
pub struct Ascii { sheet: Option<(ID2D1Bitmap, (u32, u32))>, fx: Option<ID2D1Effect>, bad: bool }
impl Ascii {
    // over what is drawn so far in `r` of this window; at: where r's corner is on the screen (DIPs)
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, at: (f32, f32), s: &J, zoom: f32) {
        if self.bad { return; } let t0 = std::time::Instant::now();
        if unsafe { self.paint(rt, r, at, s, zoom) }.is_err() { self.bad = self.fx.is_none(); (self.sheet, self.fx) = (None, None); } // (the graphics card can't, or was reset: made again next frame)
        crate::prof("background: letters", t0);
    }
    unsafe fn paint(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, at: (f32, f32), s: &J, zoom: f32) -> Result<()> {
        let k = crate::gfx::scale_of(rt); let mut m = crate::gfx::Matrix3x2::identity(); rt.GetTransform(&mut m);
        let px = |v: f32| (v * k).round().max(0.0) as u32; let full = rt.GetPixelSize();
        let src = D2D_RECT_U { left: px(r.left + m.M31), top: px(r.top + m.M32), right: px(r.right + m.M31).min(full.width), bottom: px(r.bottom + m.M32).min(full.height) };
        if src.right <= src.left || src.bottom <= src.top { return Ok(()); }
        let size = (src.right - src.left, src.bottom - src.top); let dc: ID2D1DeviceContext = rt.cast()?; let cell = cell(s, k / zoom);
        if self.fx.is_none() { known().ok_or(E_FAIL)?; self.fx = Some(dc.CreateEffect(&EFFECT)?); }
        if self.sheet.as_ref().map_or(true, |c| c.1 != cell) {
            let b = SHEET.with(|k| { let mut k = k.borrow_mut(); if k.as_ref().map_or(true, |k| k.0 != cell) { *k = sheet(cell).map(|p| (cell, p)); } k.as_ref().and_then(|k| crate::gfx::bitmap(rt, &k.1, 1.0)) });
            self.sheet = Some((b.ok_or(E_FAIL)?, cell));
        }
        let (fx, sheet) = (self.fx.as_ref().ok_or(E_FAIL)?, &self.sheet.as_ref().ok_or(E_FAIL)?.0);
        let say = NOW.get(); let (ax, ay) = ((at.0 * k).round(), (at.1 * k).round());
        // Drawn in strips, each a whole number of letters tall: the copy it reads from is a quarter of the screen, not all of it (2 MB of graphics memory at 1920x1080, not 8)
        let tall = size.1.div_ceil(4).div_ceil(cell.1) * cell.1; let first = tall - (ay as i64).rem_euclid(cell.1 as i64) as u32; // (the letters line up over the whole screen: the first strip ends where a letter does)
        // (the copy is not kept between frames: Direct2D hands the same piece of memory to the next one that asks, a page's crossfade too)
        let copy = rt.CreateBitmap(D2D_SIZE_U { width: size.0, height: tall.min(size.1) }, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0 })?;
        let unit = dc.GetUnitMode(); let (mut y, mut res) = (0, Ok(()));
        while y < size.1 && res.is_ok() {
            let h = if y == 0 { first } else { tall }.min(size.1 - y); let top = src.top + y;
            res = (|| {
                rt.Flush(None, None)?; copy.CopyFromRenderTarget(None, rt, Some(&D2D_RECT_U { top, bottom: top + h, ..src }))?; // (only with no clip or layer pushed)
                let c = Consts { at: [ax, ay + y as f32], size: [size.0 as f32, h as f32], cell: [cell.0 as f32, cell.1 as f32], many: MANY as f32, turn: say.turn, amount: say.amount, vivid: vivid(s) as f32 / 100.0, none: [0.0; 2] };
                fx.SetInput(0, &copy, true); fx.SetInput(1, sheet, true); fx.SetValue(0, D2D1_PROPERTY_TYPE_BLOB, c.bytes())?;
                let out = fx.GetOutput()?;
                dc.SetTransform(&crate::gfx::Matrix3x2::identity()); dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS); // (pixel for pixel, whatever the screen's scale)
                dc.DrawImage(&out, Some(&crate::gfx::v2(src.left as f32, top as f32)), None, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_SOURCE_OVER); Ok(())
            })();
            y += h;
        }
        dc.SetUnitMode(unit); dc.SetTransform(&m); fx.SetInput(0, None, true); fx.SetInput(1, None, true); res
    }
}

// The program as a Direct2D effect with two inputs, the background and the letters (as the rain's, nrain.rs, which has one)
const EFFECT: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4107);
#[cfg(test)] pub const GUIDS: [GUID; 2] = [EFFECT, SHADER];
const SHADER: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4108);
#[windows::core::implement(ID2D1EffectImpl, ID2D1DrawTransform)]
struct Effect { c: Cell<Consts>, info: RefCell<Option<ID2D1DrawInfo>> }
impl Effect { fn whole(&self) -> RECT { let [w, h] = self.c.get().size; RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 } } }
impl ID2D1EffectImpl_Impl for Effect_Impl {
    fn Initialize(&self, ctx: Ref<ID2D1EffectContext>, graph: Ref<ID2D1TransformGraph>) -> Result<()> { unsafe {
        ctx.ok()?.LoadPixelShader(&SHADER, &READY[10..])?;
        graph.ok()?.SetSingleTransformNode(&self.to_interface::<ID2D1DrawTransform>())
    } }
    fn PrepareForRender(&self, _: D2D1_CHANGE_TYPE) -> Result<()> { let c = self.c.get(); unsafe { self.info.borrow().as_ref().ok_or(E_FAIL)?.SetPixelShaderConstantBuffer(c.bytes()) } }
    fn SetGraph(&self, _: Ref<ID2D1TransformGraph>) -> Result<()> { Err(E_NOTIMPL.into()) }
}
impl ID2D1DrawTransform_Impl for Effect_Impl {
    fn SetDrawInfo(&self, info: Ref<ID2D1DrawInfo>) -> Result<()> { let i = info.ok()?; unsafe { for n in 0..2 { i.SetInputDescription(n, D2D1_INPUT_DESCRIPTION { filter: if n == 0 { D2D1_FILTER_MIN_MAG_LINEAR_MIP_POINT } else { D2D1_FILTER_MIN_MAG_MIP_POINT }, levelOfDetailCount: 0 })?; } i.SetPixelShader(&SHADER, D2D1_PIXEL_OPTIONS_NONE)?; } *self.info.borrow_mut() = Some(i.clone()); Ok(()) }
}
impl ID2D1Transform_Impl for Effect_Impl {
    fn MapOutputRectToInputRects(&self, _: *const RECT, ins: *mut RECT, n: u32) -> Result<()> { if n == 2 { let c = self.c.get(); unsafe { *ins = self.whole(); *ins.add(1) = RECT { left: 0, top: 0, right: (c.cell[0] * c.many) as i32, bottom: c.cell[1] as i32 }; } } Ok(()) }
    fn MapInputRectsToOutputRect(&self, _: *const RECT, _: *const RECT, _: u32, out: *mut RECT, solid: *mut RECT) -> Result<()> { unsafe { *out = self.whole(); *solid = RECT::default(); } Ok(()) }
    fn MapInvalidRect(&self, _: u32, _: &RECT) -> Result<RECT> { Ok(self.whole()) }
}
impl ID2D1TransformNode_Impl for Effect_Impl { fn GetInputCount(&self) -> u32 { 2 } }
unsafe extern "system" fn make(out: OutRef<IUnknown>) -> HRESULT { out.write(Some(ID2D1EffectImpl::from(Effect { c: Default::default(), info: Default::default() }).into())).into() }
unsafe extern "system" fn told(fx: Ref<IUnknown>, data: *const u8, len: u32) -> HRESULT {
    let Some(fx) = fx.as_ref() else { return E_FAIL }; if len as usize != size_of::<Consts>() { return E_FAIL; }
    match fx.cast_object_ref::<Effect>() { Ok(e) => { e.c.set(unsafe { std::ptr::read_unaligned(data as *const Consts) }); HRESULT(0) } Err(e) => e.code() }
}
thread_local! { static KNOWN: Cell<bool> = const { Cell::new(false) }; } // (Direct2D has been told of it; gfx.rs keeps one Direct2D a thread)
fn known() -> Option<()> {
    if KNOWN.get() { return Some(()); }
    let xml = "<?xml version='1.0'?><Effect><Property name='DisplayName' type='string' value='Letters'/><Property name='Author' type='string' value='duskscape.'/><Property name='Category' type='string' value='Background'/><Property name='Description' type='string' value='The background in letters'/><Inputs><Input name='Back'/><Input name='Sheet'/></Inputs><Property name='Now' type='blob'><Property name='DisplayName' type='string' value='Now'/></Property></Effect>";
    let (xml, now) = (crate::wide(xml), crate::wide("Now"));
    let set = [D2D1_PROPERTY_BINDING { propertyName: PCWSTR(now.as_ptr()), setFunction: Some(told), getFunction: None }];
    crate::gfx::with(|g| unsafe { g.d2d.cast::<ID2D1Factory1>()?.RegisterEffectFromString(&EFFECT, PCWSTR(xml.as_ptr()), Some(&set), Some(make)) }).ok()?;
    KNOWN.set(true); Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mark() -> String { crate::hub::util::md5_10(include_str!("ascii.hlsl").replace('\r', "").as_bytes()) }
    #[test]
    fn the_ready_letters_are_of_this_text() { assert!(READY.starts_with(mark().as_bytes()) && READY[10..].starts_with(b"DXBC"), "ascii.hlsl changed: cargo test --release make_the_letters_ready -- --ignored"); }
    #[test] #[ignore]
    fn make_the_letters_ready() { let mut out = mark().into_bytes(); out.extend(crate::nrings::compile(include_str!("ascii.hlsl"), "ps", "ps_4_0").unwrap()); std::fs::write("src/ascii.cso", out).unwrap(); }
    #[test]
    fn the_sheet_goes_from_empty_to_full() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let c = (5, 9); let p = sheet(c).unwrap(); assert_eq!((p.w, p.h), (5 * MANY as u32, 9));
        let ink = |n: u32| (0..c.1).flat_map(|y| (0..c.0).map(move |x| (x, y))).map(|(x, y)| p.px[((y * p.w + n * c.0 + x) * 4) as usize] as u32).sum::<u32>();
        assert!(ink(0) == 0 && ink(MANY as u32 - 1) > 0 && (1..MANY as u32).all(|n| ink(n) >= ink(n - 1)));
    }
}
