// ---- the background in letters (Settings > Background > Effects > ASCII letters): whatever background is there, drawn as small letters in its own colours ----
// A small program on the graphics card (ascii.hlsl) over the finished background, as the rain (nrain.rs): it gets a copy of it (let go at once, not kept) and a sheet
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
static COPIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // (a test: with a copy for the letters and one for the rain, as it was)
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
    let (keep, rt) = crate::gfx::offscreen_once(wide, h)?; let f = crate::gfx::font("Consolas", 700, h as f32 / 0.98)?;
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
struct Consts { at: [f32; 2], size: [f32; 2], cell: [f32; 2], many: f32, turn: f32, amount: f32, vivid: f32, first: [f32; 2] } // (as ascii.hlsl's)
impl Consts {
    fn cells(&self) -> [f32; 2] { [0, 1].map(|i| ((self.at[i] + self.size[i]) / self.cell[i]).ceil() - self.first[i]) } // (how many cells this piece touches, across and down)
    fn bytes(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self as *const Consts as *const u8, size_of::<Consts>()) } } }

#[derive(Default)]
pub struct Ascii { sheet: Option<(ID2D1Bitmap, (u32, u32))>, fx: Option<(ID2D1Effect, ID2D1Effect)>, bad: bool }
impl Ascii {
    // over what is drawn so far in `r` of this window; at: where r's corner is on the screen (DIPs); left: the copy it was read from, all of `r`, for the rain to use after (true: with the letters in it, no need to copy them again)
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, at: (f32, f32), s: &J, zoom: f32, left: &mut Option<(ID2D1Bitmap, bool)>) {
        if self.bad { return; } let t0 = std::time::Instant::now();
        if unsafe { self.paint(rt, r, at, s, zoom, left) }.is_err() { self.bad = self.fx.is_none(); (self.sheet, self.fx) = (None, None); } // (the graphics card can't, or was reset: made again next frame)
        crate::prof("background: letters", t0);
    }
    unsafe fn paint(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, at: (f32, f32), s: &J, zoom: f32, left: &mut Option<(ID2D1Bitmap, bool)>) -> Result<()> {
        let k = crate::gfx::scale_of(rt); let mut m = crate::gfx::Matrix3x2::identity(); rt.GetTransform(&mut m);
        let px = |v: f32| (v * k).round().max(0.0) as u32; let full = rt.GetPixelSize();
        let src = D2D_RECT_U { left: px(r.left + m.M31), top: px(r.top + m.M32), right: px(r.right + m.M31).min(full.width), bottom: px(r.bottom + m.M32).min(full.height) };
        if src.right <= src.left || src.bottom <= src.top { return Ok(()); }
        let size = (src.right - src.left, src.bottom - src.top); let dc: ID2D1DeviceContext = rt.cast()?; let cell = cell(s, k / zoom);
        if self.fx.is_none() { known().filter(|_| crate::nrain::exact(&dc)).ok_or(E_FAIL)?; self.fx = Some((dc.CreateEffect(&EFFECT)?, dc.CreateEffect(&LIST)?)); }
        if self.sheet.as_ref().map_or(true, |c| c.1 != cell) {
            let b = SHEET.with(|k| { let mut k = k.borrow_mut(); if k.as_ref().map_or(true, |k| k.0 != cell) { *k = sheet(cell).map(|p| (cell, p)); } k.as_ref().and_then(|k| crate::gfx::bitmap(rt, &k.1, 1.0)) });
            self.sheet = Some((b.ok_or(E_FAIL)?, cell));
        }
        let ((fx, cells), sheet) = (self.fx.as_ref().ok_or(E_FAIL)?, &self.sheet.as_ref().ok_or(E_FAIL)?.0);
        let say = NOW.get(); let (ax, ay) = ((at.0 * k).round(), (at.1 * k).round());
        // In one go where another window has room for the copy, where the rain needs as much right after (`left`) and for something as low as a taskbar. Else in strips, each a whole number of letters tall:
        // the copy it reads from is then a quarter of the screen, not all of it (2 MB of graphics memory at 1920x1080, not 8). A letter's look reaches 4 rows further (ascii.hlsl): those above a strip are kept from before the strip there was drawn over
        const MORE: u32 = 4; let room = crate::gfx::spare(rt, size.0, size.1); let whole = room.is_some() || crate::nrain::on(s) || size.1 < 512;
        let tall = if whole { size.1 } else { size.1.div_ceil(4).div_ceil(cell.1) * cell.1 }; let first = if whole { tall } else { tall - (ay as i64).rem_euclid(cell.1 as i64) as u32 }; // (the letters line up over the whole screen: the first strip ends where a letter does)
        // (the copy is not kept between frames: Direct2D hands the same piece of memory to the next one that asks, a page's crossfade too)
        let new = |height| rt.CreateBitmap(D2D_SIZE_U { width: size.0, height }, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0 });
        // A whole window with rain over it: the letters are read from its own frame and drawn into the copy the rain needs of them anyway, and that is put in the frame: one full-screen copy for the two, not one each
        let frame = if whole && crate::nrain::on(s) && (src.left, src.top, size) == (0, 0, (full.width, full.height)) && !(cfg!(test) && COPIED.load(std::sync::atomic::Ordering::Relaxed)) { crate::gfx::own_frame(rt) } else { None };
        let copy = match room { Some(b) => b, None if frame.is_some() => dc.CreateBitmap(D2D_SIZE_U { width: size.0, height: size.1 }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, colorContext: std::mem::ManuallyDrop::new(None) })?.cast()?, None => new(if whole { tall } else { tall + 2 * MORE })? }; let above = if whole { None } else { Some(new(MORE)?) };
        let unit = dc.GetUnitMode(); let (mut y, mut res) = (0, Ok(()));
        while y < size.1 && res.is_ok() {
            let h = if y == 0 { first } else { tall }.min(size.1 - y); let top = src.top + y; let (up, down) = (MORE.min(y), MORE.min(size.1 - y - h));
            res = (|| {
                rt.Flush(None, None)?; if frame.is_none() { copy.CopyFromRenderTarget(None, rt, Some(&D2D_RECT_U { top: top - up, bottom: top + h + down, ..src }))?; } let back = frame.as_ref().unwrap_or(&copy); // (only with no clip or layer pushed)
                if let Some(a) = &above { if up > 0 { copy.CopyFromBitmap(None, a, None)?; } if down > 0 { a.CopyFromRenderTarget(None, rt, Some(&D2D_RECT_U { top: top + h - MORE, bottom: top + h, ..src }))?; } }
                let c = Consts { at: [ax, ay + (y - up) as f32], size: [size.0 as f32, (up + h + down) as f32], cell: [cell.0 as f32, cell.1 as f32], many: MANY as f32, turn: say.turn, amount: say.amount, vivid: vivid(s) as f32 / 100.0, first: [(ax / cell.0 as f32).floor(), ((ay + (y - up) as f32) / cell.1 as f32).floor()] };
                cells.SetInput(0, back, true); cells.SetValue(0, D2D1_PROPERTY_TYPE_BLOB, c.bytes())?; let list = crate::nrain::list(&dc, cells, c.cells())?;
                fx.SetInput(0, back, true); fx.SetInput(1, sheet, true); fx.SetInput(2, &list, true); fx.SetValue(0, D2D1_PROPERTY_TYPE_BLOB, c.bytes())?;
                let out = fx.GetOutput()?; let was = if frame.is_some() { let was = dc.GetTarget()?; dc.SetTarget(&copy); Some(was) } else { None };
                dc.SetTransform(&crate::gfx::Matrix3x2::identity()); dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS); // (pixel for pixel, whatever the screen's scale)
                dc.DrawImage(&out, Some(&crate::gfx::v2(src.left as f32, top as f32)), Some(&crate::gfx::rect(0.0, up as f32, size.0 as f32, h as f32)), D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY); // (every pixel is written, none see-through: what was there need not be read)
                if let (Some(f), Some(was)) = (&frame, was) { let done = rt.Flush(None, None); dc.SetTarget(&was); done?; f.CopyFromBitmap(None, &copy, None)?; } Ok(())
            })();
            y += h;
        }
        dc.SetUnitMode(unit); dc.SetTransform(&m); cells.SetInput(0, None, true); for n in 0..3 { fx.SetInput(n, None, true); } if whole { *left = Some((copy, frame.is_some() && res.is_ok())); } res
    }
}

// The program as a Direct2D effect with two inputs, the background and the letters (as the rain's, nrain.rs, which has one)
const EFFECT: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4107);
#[cfg(test)] pub const GUIDS: [GUID; 4] = [EFFECT, SHADER, LIST, LISTER];
const LIST: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4113);
const LISTER: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4114);
const SHADER: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4108);
#[cfg(test)] thread_local! { static TRY: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) }; } // (a test: another program than the ready one, on this thread)
fn code(list: bool) -> Option<Vec<u8>> {
    #[cfg(test)] if let Some(c) = TRY.with(|t| t.borrow().clone()) { let (ps, l) = crate::nrain::split(&c)?; if !list { return Some(ps.to_vec()); } if !l.is_empty() { return Some(l.to_vec()); } } // (an older one, from before there was a list: with the list of now)
    let (ps, l) = crate::nrain::split(&READY[10..])?; Some(if list { l } else { ps }.to_vec())
}
#[windows::core::implement(ID2D1EffectImpl, ID2D1DrawTransform)]
struct Effect { list: bool, c: Cell<Consts>, info: RefCell<Option<ID2D1DrawInfo>> }
impl Effect {
    fn whole(&self) -> RECT { let c = self.c.get(); crate::nrain::sized(if self.list { c.cells() } else { c.size }) }
    fn shader(&self) -> &'static GUID { if self.list { &LISTER } else { &SHADER } }
}
impl ID2D1EffectImpl_Impl for Effect_Impl {
    fn Initialize(&self, ctx: Ref<ID2D1EffectContext>, graph: Ref<ID2D1TransformGraph>) -> Result<()> { unsafe {
        ctx.ok()?.LoadPixelShader(self.shader(), &code(self.list).ok_or(E_FAIL)?)?;
        graph.ok()?.SetSingleTransformNode(&self.to_interface::<ID2D1DrawTransform>())
    } }
    fn PrepareForRender(&self, _: D2D1_CHANGE_TYPE) -> Result<()> { let c = self.c.get(); unsafe { self.info.borrow().as_ref().ok_or(E_FAIL)?.SetPixelShaderConstantBuffer(c.bytes()) } }
    fn SetGraph(&self, _: Ref<ID2D1TransformGraph>) -> Result<()> { Err(E_NOTIMPL.into()) }
}
impl ID2D1DrawTransform_Impl for Effect_Impl {
    fn SetDrawInfo(&self, info: Ref<ID2D1DrawInfo>) -> Result<()> { let i = info.ok()?; unsafe { for n in 0..self.GetInputCount() { i.SetInputDescription(n, D2D1_INPUT_DESCRIPTION { filter: if n == 0 { D2D1_FILTER_MIN_MAG_LINEAR_MIP_POINT } else { D2D1_FILTER_MIN_MAG_MIP_POINT }, levelOfDetailCount: 0 })?; } i.SetPixelShader(self.shader(), D2D1_PIXEL_OPTIONS_NONE)?; if self.list { i.SetOutputBuffer(D2D1_BUFFER_PRECISION_32BPC_FLOAT, D2D1_CHANNEL_DEPTH_4)?; } } *self.info.borrow_mut() = Some(i.clone()); Ok(()) }
}
impl ID2D1Transform_Impl for Effect_Impl {
    fn MapOutputRectToInputRects(&self, _: *const RECT, ins: *mut RECT, n: u32) -> Result<()> { let c = self.c.get(); for i in 0..n as usize { unsafe { *ins.add(i) = crate::nrain::sized([c.size, [c.cell[0] * c.many, c.cell[1]], c.cells()][i]); } } Ok(()) }
    fn MapInputRectsToOutputRect(&self, _: *const RECT, _: *const RECT, _: u32, out: *mut RECT, solid: *mut RECT) -> Result<()> { unsafe { *out = self.whole(); *solid = RECT::default(); } Ok(()) }
    fn MapInvalidRect(&self, _: u32, _: &RECT) -> Result<RECT> { Ok(self.whole()) }
}
impl ID2D1TransformNode_Impl for Effect_Impl { fn GetInputCount(&self) -> u32 { if self.list { 1 } else { 3 } } }
unsafe extern "system" fn make<const LIST: bool>(out: OutRef<IUnknown>) -> HRESULT { out.write(Some(ID2D1EffectImpl::from(Effect { list: LIST, c: Default::default(), info: Default::default() }).into())).into() }
unsafe extern "system" fn told(fx: Ref<IUnknown>, data: *const u8, len: u32) -> HRESULT {
    let Some(fx) = fx.as_ref() else { return E_FAIL }; if len as usize != size_of::<Consts>() { return E_FAIL; }
    match fx.cast_object_ref::<Effect>() { Ok(e) => { e.c.set(unsafe { std::ptr::read_unaligned(data as *const Consts) }); HRESULT(0) } Err(e) => e.code() }
}
thread_local! { static KNOWN: Cell<bool> = const { Cell::new(false) }; } // (Direct2D has been told of it; gfx.rs keeps one Direct2D a thread)
fn known() -> Option<()> {
    if KNOWN.get() { return Some(()); }
    let xml = |inputs: &str| format!("<?xml version='1.0'?><Effect><Property name='DisplayName' type='string' value='Letters'/><Property name='Author' type='string' value='duskscape.'/><Property name='Category' type='string' value='Background'/><Property name='Description' type='string' value='The background in letters'/><Inputs>{inputs}</Inputs><Property name='Now' type='blob'><Property name='DisplayName' type='string' value='Now'/></Property></Effect>");
    let now = crate::wide("Now");
    let set = [D2D1_PROPERTY_BINDING { propertyName: PCWSTR(now.as_ptr()), setFunction: Some(told), getFunction: None }];
    for (id, inputs, make) in [(&EFFECT, "<Input name='Back'/><Input name='Sheet'/><Input name='List'/>", make::<false> as unsafe extern "system" fn(OutRef<IUnknown>) -> HRESULT), (&LIST, "<Input name='Back'/>", make::<true>)] { let xml = crate::wide(&xml(inputs)); crate::gfx::with(|g| unsafe { g.d2d.cast::<ID2D1Factory1>()?.RegisterEffectFromString(id, PCWSTR(xml.as_ptr()), Some(&set), Some(make)) }).ok()?; }
    KNOWN.set(true); Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mark() -> String { crate::hub::util::md5_10(include_str!("ascii.hlsl").replace('\r', "").as_bytes()) }
    #[test]
    fn the_ready_letters_are_of_this_text() { assert!(READY.starts_with(mark().as_bytes()) && READY[10..].starts_with(b"DXBC"), "ascii.hlsl changed: cargo test --release make_the_letters_ready -- --ignored"); }
    #[test] #[ignore]
    fn make_the_letters_ready() { let mut out = mark().into_bytes(); out.extend(crate::nrain::programs(include_str!("ascii.hlsl"), "cells")); std::fs::write("src/ascii.cso", out).unwrap(); }
    // The graphics card's own time for each step over a picture (TRY_BACK, 1920x1080), at the pace of a video: the programs as they are, and in turn with them those of files (TRY_LETTERS, TRY_RAIN: older .cso files, or a try as .hlsl; none: only as they are).
    // Then both draw the same moments, and no pixel may differ: cargo test --release letters_and_rain_against_older_ones -- --ignored --nocapture
    #[test] #[ignore]
    fn letters_and_rain_against_older_ones() {
        use windows::Win32::Graphics::Direct3D11::*; use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        static TURN: AtomicUsize = AtomicUsize::new(0); const ROUNDS: usize = 12; let env = |n: &str| std::env::var(n).ok();
        let old = |n: &str| env(n).map(|f| if f.ends_with(".hlsl") { crate::nrain::programs(&std::fs::read_to_string(f).unwrap(), if n == "TRY_RAIN" { "table" } else { "cells" }) } else { std::fs::read(f).unwrap()[10..].to_vec() }); let olds = (old("TRY_LETTERS"), old("TRY_RAIN")); let two = if olds.0.is_some() || olds.1.is_some() { 2 } else { 1 };
        let run = |me: usize, olds: (Option<Vec<u8>>, Option<Vec<u8>>)| std::thread::spawn(move || unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); if me == 1 { TRY.set(olds.0); crate::nrain::TRY.set(olds.1); }
            let bytes = std::fs::read(std::env::var("TRY_BACK").unwrap()).unwrap();
            let window = |w: u32, h: u32| { let hwnd = CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, 0, std::ptr::null()); crate::gfx::surface(hwnd, w, h, 1.0).unwrap() }; // (a popup never shown)
            // -- time
            let (w, h) = (1920.0f32, 1080.0f32); let all = crate::gfx::rect(0.0, 0.0, w, h); let shown = window(1920, 1080); let rt = shown.rt(); let dc: ID2D1DeviceContext = rt.cast().unwrap();
            let p = crate::gfx::decode_cover(&bytes, 1920, 1080).unwrap(); let b = crate::gfx::bitmap(&rt, &p, 1.0).unwrap();
            let d3: ID3D11Device = dc.GetTarget().unwrap().cast::<ID2D1Bitmap1>().unwrap().GetSurface().unwrap().cast::<ID3D11DeviceChild>().unwrap().GetDevice().unwrap(); let ctx = d3.GetImmediateContext().unwrap();
            let query = |kind| { let mut q = None; d3.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q)).unwrap(); q.unwrap() };
            let (span, at): (ID3D11Query, Vec<ID3D11Query>) = (query(D3D11_QUERY_TIMESTAMP_DISJOINT), (0..6).map(|_| query(D3D11_QUERY_TIMESTAMP)).collect());
            let s = J::parse(r#"{"wallAscii":"still","wallAsciiVivid":150}"#); let (mut letters, mut rain) = (Ascii::default(), crate::nrain::Rain::default()); let mut took: [Vec<f64>; 5] = Default::default();
            for round in 0..ROUNDS { while TURN.load(SeqCst) != round * two + me { std::thread::sleep(std::time::Duration::from_millis(1)); }
                for i in 0..20 { ctx.Begin(&span); rt.BeginDraw(); rt.Clear(None); rt.Flush(None, None).unwrap(); ctx.End(&at[0]);
                    let mut n = 0; let mut mark = || { rt.Flush(None, None).unwrap(); n += 1; ctx.End(&at[n]); };
                    crate::gfx::draw(&rt, &b, all, 1.0); crate::gfx::fill(&rt, all, 0.0, crate::gfx::rgba(0, 0, 0, 0.1)); mark();
                    let mut room = None; letters.draw(&rt, all, (0.0, 0.0), &s, 1.0, &mut room); mark(); rain.draw(&rt, all, (0.0, 0.0), (w, h), crate::nrain::say(91.0 + (round * 20 + i) as f32 / 36.0, 0.7), &mut room); drop(room); mark();
                    crate::gfx::vivid(&rt, all, 1.0, 0.8); mark(); crate::gfx::vivid(&rt, all, 1.5, 0.8); mark();
                    ctx.End(&span); let _ = rt.EndDraw(None, None); ctx.Flush();
                    let read = |q: &ID3D11Query, to: *mut std::ffi::c_void, n: u32| while (Interface::vtable(&ctx).GetData)(ctx.as_raw(), q.as_raw(), to, n, 0).0 != 0 { std::thread::sleep(std::time::Duration::from_millis(1)); }; // (asked by hand: "not yet" counts as fine in the ready-made call)
                    let mut j = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(); read(&span, &mut j as *mut _ as _, size_of_val(&j) as u32); let ts: Vec<u64> = at.iter().map(|q| { let mut t = 0u64; read(q, &mut t as *mut _ as _, 8); t }).collect();
                    if !j.Disjoint.as_bool() && i > 3 { for (n, t) in took.iter_mut().enumerate() { t.push((ts[n + 1] - ts[n]) as f64 * 1000.0 / j.Frequency as f64); } }
                    std::thread::sleep(std::time::Duration::from_millis(14)); }
                TURN.fetch_add(1, SeqCst); }
            assert!(!letters.bad && letters.fx.is_some(), "the letters did not run");
            println!("{}: {}", if me == 1 { "older" } else { "as it is" }, ["picture", "letters", "rain", "brightness", "with vivid"].iter().zip(&mut took).map(|(what, v)| { v.sort_by(f64::total_cmp); format!("{what} {:.3} ms ({:.3}..{:.3})", v[v.len() / 2], v[v.len() / 10], v[v.len() * 9 / 10]) }).collect::<Vec<_>>().join(", "));
            // -- pictures: sizes of the window and of the letters, where it is on the screen (a taskbar), how hard it rains, when
            if two == 1 { return vec![]; } let mut out = vec![];
            for (w, h, down, size, vivid, turn) in [(1920u32, 1080u32, 0.0f32, 9, 150, 0.0f32), (1920, 1080, 0.0, 6, 100, 0.0), (1920, 1080, 0.0, 14, 60, 0.1), (2560, 1440, 0.0, 9, 150, 0.0), (1366, 768, 0.0, 24, 200, 0.05), (1920, 30, 1050.0, 9, 150, 0.0), (1920, 48, 1032.0, 11, 100, 0.1), (333, 7, 401.0, 9, 150, 0.0)] {
                let shown = window(w, h); let rt = shown.rt(); let dc: ID2D1DeviceContext = rt.cast().unwrap(); let p = crate::gfx::decode_cover(&bytes, w, h).unwrap(); let b = crate::gfx::bitmap(&rt, &p, 1.0).unwrap(); let all = crate::gfx::rect(0.0, 0.0, w as f32, h as f32);
                let (z, f) = (D2D_SIZE_U { width: w, height: h }, rt.GetPixelFormat()); let step = rt.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }).unwrap();
                let read = dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap();
                let s = J::parse(&format!(r#"{{"wallAscii":"still","wallAsciiSize":{size},"wallAsciiVivid":{vivid}}}"#)); NOW.set(Say { turn: 7.0, amount: turn });
                for (what, ascii, wet, t) in [("letters", true, 0.0, 0.0), ("rain", false, 0.4, 91.0), ("rain", false, 0.7, 5000.3), ("rain", false, 1.0, 14_390.0), ("both", true, 1.0, 118.4), ("both", true, 0.7, 47.7)] {
                    rt.BeginDraw(); rt.Clear(None); crate::gfx::draw(&rt, &b, all, 1.0); let mut room = None; if ascii { letters.draw(&rt, all, (0.0, down), &s, 1.0, &mut room); } if wet > 0.0 { rain.draw(&rt, all, (0.0, down), (w as f32, h as f32 + down), crate::nrain::say(t, wet), &mut room); }
                    rt.Flush(None, None).unwrap(); step.CopyFromRenderTarget(None, &rt, None).unwrap(); let _ = rt.EndDraw(None, None); read.CopyFromBitmap(None, &step, None).unwrap();
                    let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let px: Vec<u8> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), w as usize * 4).to_vec()).collect(); read.Unmap().unwrap(); out.push((format!("{what} {w}x{h} down {down}, letters {size}, vivid {vivid}, amount {wet}, at {t}"), px)); } }
            out });
        let (a, b) = (run(0, (None, None)), (two == 2).then(|| run(1, olds))); let a = a.join().unwrap(); let Some(b) = b.map(|b| b.join().unwrap()) else { return }; let mut worst = 0;
        for (a, b) in a.iter().zip(&b) { assert!(a.1.iter().any(|v| *v > 40), "{}: nothing drawn", a.0); let most = a.1.iter().zip(&b.1).map(|(a, b)| a.abs_diff(*b)).max().unwrap(); worst = worst.max(most);
            println!("{}: most {most}, {} of {} values differ, {} by more than 1", a.0, a.1.iter().zip(&b.1).filter(|(a, b)| a != b).count(), a.1.len(), a.1.iter().zip(&b.1).filter(|(a, b)| a.abs_diff(**b) > 1).count()); }
        assert!(worst <= 1, "not the same picture");
    }
    // letters, rain and stronger colours worked out in the frame of another window (gfx.rs `spare`) are, to the pixel, those worked out in a copy of their own; and that window can go on, rest, wake and change its size after
    #[test]
    fn another_windows_frame_is_as_good_as_a_copy() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let window = |w: u32, h: u32| { let hwnd = CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, 0, std::ptr::null()); crate::gfx::surface(hwnd, w, h, 1.0).unwrap() }; // (a popup never shown)
        let mut seed = 7u32; let mut dice = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed }; let spots: Vec<_> = (0..4000).map(|_| (dice(), dice(), dice())).collect();
        for (w, h, ow, oh) in [(1920u32, 1079u32, 1920u32, 1079u32), (1366, 768, 1366, 768)] { let one = window(w, h); let rt = one.rt(); let dc: ID2D1DeviceContext = rt.cast().unwrap(); let all = crate::gfx::rect(0.0, 0.0, w as f32, h as f32); let (mut letters, mut rain) = (Ascii::default(), crate::nrain::Rain::default());
            let z = D2D_SIZE_U { width: w, height: h }; let step = rt.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0 }).unwrap(); let read = dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap();
            let mut go = |ascii: bool, wet: bool, vivid: f32, bright: f32| { rt.BeginDraw(); rt.Clear(None); for (a, b, c) in &spots { crate::gfx::fill(&rt, crate::gfx::rect((a % w) as f32, (b % h) as f32, (a >> 16 & 127) as f32, (b >> 16 & 63) as f32), 0.0, crate::gfx::rgba(*c as u8, (c >> 8) as u8, (c >> 16) as u8, 1.0)); }
                let mut room = None; if ascii { letters.draw(&rt, all, (0.0, 0.0), &J::parse(if wet { r#"{"wallAscii":"still","wallDust":"rain"}"# } else { r#"{"wallAscii":"still"}"# }), 1.0, &mut room); assert!(letters.fx.is_some()); } if wet { rain.draw(&rt, all, (0.0, 0.0), (w as f32, h as f32), crate::nrain::say(118.4, 0.9), &mut room); } drop(room); crate::gfx::vivid(&rt, all, vivid, bright);
                rt.Flush(None, None).unwrap(); step.CopyFromRenderTarget(None, &rt, None).unwrap(); assert!(crate::gfx::end(&rt)); read.CopyFromBitmap(None, &step, None).unwrap(); let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let px: Vec<u8> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), w as usize * 4).to_vec()).collect(); read.Unmap().unwrap(); px };
            let looks = [(false, false, 1.0, 1.0), (true, false, 1.0, 1.0), (false, true, 1.0, 1.0), (true, true, 1.0, 0.8), (false, false, 1.5, 1.2), (false, false, 1.0, 1.5)]; COPIED.store(true, std::sync::atomic::Ordering::Relaxed); let own: Vec<_> = looks.map(|l| go(l.0, l.1, l.2, l.3)).into(); COPIED.store(false, std::sync::atomic::Ordering::Relaxed);
            for (l, own) in looks.iter().zip(&own) { assert!(go(l.0, l.1, l.2, l.3) == *own, "{w}x{h} {l:?}: the letters read from the window's own frame differ"); }
            let other = window(ow, oh); let r = other.rt(); let frame = || { r.BeginDraw(); r.Clear(Some(&crate::gfx::rgba(200, 10, 10, 1.0))); assert!(crate::gfx::end(&r)); assert!(!crate::gfx::away(&r)); };
            for round in 0..3 { frame(); for (l, own) in looks.iter().zip(&own) { let px = go(l.0, l.1, l.2, l.3); let off: Vec<usize> = px.chunks(w as usize * 4).zip(own.chunks(w as usize * 4)).enumerate().filter(|(_, (a, b))| a != b).map(|(y, _)| y).collect(); assert!(off.is_empty() && px.iter().any(|v| *v > 40), "{w}x{h} {l:?}, round {round}: rows {off:?} differ"); }
                assert!(crate::gfx::away(&r)); if round == 0 { r.BeginDraw(); let old = crate::gfx::last_frame(&r).unwrap(); crate::gfx::draw(&r, &old, all, 0.5); assert!(crate::gfx::end(&r) && !crate::gfx::away(&r)); } /* (from Windows' own copy) */ else if round == 1 { other.rest(); assert!(crate::gfx::spare(&rt, w, h).is_none() && other.wake()); } else { other.resize(300, 200); assert!(crate::gfx::spare(&rt, w, h).is_none()); frame(); } }
        }
    } }
    #[test]
    fn the_sheet_goes_from_empty_to_full() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let c = (5, 9); let p = sheet(c).unwrap(); assert_eq!((p.w, p.h), (5 * MANY as u32, 9));
        let ink = |n: u32| (0..c.1).flat_map(|y| (0..c.0).map(move |x| (x, y))).map(|(x, y)| p.px[((y * p.w + n * c.0 + x) * 4) as usize] as u32).sum::<u32>();
        assert!(ink(0) == 0 && ink(MANY as u32 - 1) > 0 && (1..MANY as u32).all(|n| ink(n) >= ink(n - 1)));
    }
}
