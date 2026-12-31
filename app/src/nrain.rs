// ---- rain on the glass (Settings > Background > Particles > Rain): drops land on the screen as on a window, sit there, and now and then one runs down and leaves a wet trail ----
// Drawn by a small program on the graphics card (rain.hlsl) over whatever background is there (picture, video, rings, ink, the album's glow): it gets a copy of it and
// shows it bent through each drop. Off until chosen; no thread. As many frames a second as Settings > Background > Frames per second says.
use crate::json::J;
use std::cell::{Cell, RefCell};
use windows::core::{Interface, IUnknown, IUnknownImpl, OutRef, Ref, Result, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;

pub fn on(s: &J) -> bool { s.get("wallDust").str() == "rain" }

// rain.hlsl made ready for the graphics card: the text's fingerprint (10 letters), then the program. After changing rain.hlsl: cargo test --release make_the_rain_ready -- --ignored
static READY: &[u8] = include_bytes!("rain.cso");
const ROUND: f64 = 14_400.0; // after four hours it starts over, drying up and coming back (a graphics card counts in f32: later its steps would show)

// How hard it rains and since when: one for every monitor and the taskbar, or a drop would break where two windows meet
#[derive(Clone, Copy, Default)]
pub struct Say { time: f32, amount: f32 }
struct Sky { time: Option<f64>, loud: f32, at: Option<std::time::Instant> }
thread_local! { static SKY: RefCell<Sky> = const { RefCell::new(Sky { time: None, loud: 0.5, at: None }) }; static NOW: Cell<Say> = Cell::default(); static SAID: RefCell<std::collections::HashMap<usize, (u64, Say)>> = RefCell::default(); }
// the moment monitor `m` was last drawn at, and a number that changes with each: its taskbar shows that one (another monitor's rain goes on while this one is covered)
pub fn said(m: usize) -> Option<(u64, Say)> { SAID.with(|s| s.borrow().get(&m).copied()) }
pub fn now() -> Say { NOW.get() }
// held: on battery, nothing moves. A loud part brings more drops and a quiet one fewer, over about three seconds; no song: in between
pub fn step(monitor: usize, playing: bool, held: bool) {
    let frozen = crate::nhome::FROZEN.load(std::sync::atomic::Ordering::Relaxed);
    SKY.with(|k| { let mut k = k.borrow_mut();
        let dt = k.at.map_or(0.0, |a| a.elapsed().as_secs_f32().min(0.2)); k.at = Some(std::time::Instant::now());
        let env = |n: &str| std::env::var(n).ok().and_then(|v| v.parse::<f64>().ok());
        let start = || env("DUSKSCAPE_INK_AT").unwrap_or(if frozen { 91.0 } else { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }) % ROUND;
        let t = (k.time.unwrap_or_else(start) + if frozen || held { 0.0 } else { dt as f64 }) % ROUND; k.time = Some(t);
        if !frozen && !held { let to = if playing { crate::nwall::listen(); loud(&crate::media::levels(64, false)) } else { 0.5 }; k.loud += (to - k.loud) * (1.0 - (-dt / 1.5).exp()); }
        NOW.set(Say { time: t as f32, amount: (0.4 + 0.6 * k.loud) * (t / 4.0).min((ROUND - t) / 4.0).clamp(0.0, 1.0) as f32 }); });
    same(monitor);
}
// this monitor shows the same moment as the one just drawn
pub fn same(monitor: usize) { SAID.with(|s| { let mut s = s.borrow_mut(); let n = s.get(&monitor).map_or(1, |o| o.0 + 1); s.insert(monitor, (n, NOW.get())); }); }
fn loud(l: &[f32]) -> f32 { (l.iter().sum::<f32>() / l.len().max(1) as f32 * 1.4).clamp(0.0, 1.0) }

#[repr(C)] #[derive(Clone, Copy, Default)]
struct Consts { screen: [f32; 2], at: [f32; 2], size: [f32; 2], time: f32, amount: f32, k: f32, lane0: f32, many: [f32; 2], grid: [[f32; 4]; 4] } // (as rain.hlsl's)
impl Consts { fn bytes(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self as *const Consts as *const u8, size_of::<Consts>()) } } }

// Which squares and lanes touch this piece of the screen: the list rain.hlsl's `table` fills, one pixel each (all in 1080p pixels, as there)
const TILT: [(f32, f32, f32); 4] = [(118.0, 0.940, 0.342), (52.0, 0.819, -0.574), (27.0, 0.530, 0.848), (14.0, 0.970, -0.242)]; // (square, tilt: as rain.hlsl's)
impl Consts { fn listed(mut self) -> Consts {
    let (x, y) = ([self.at[0] / self.k, (self.at[0] + self.size[0]) / self.k], [self.at[1] / self.k, (self.at[1] + self.size[1]) / self.k]); let mut big = [(0.0f32, 0.0f32); 4];
    for ((g, big), (cell, tx, ty)) in self.grid.iter_mut().zip(&mut big).zip(TILT) {
        let span = |f: &dyn Fn(f32, f32) -> f32| { let v = [f(x[0], y[0]), f(x[1], y[0]), f(x[0], y[1]), f(x[1], y[1])]; let lo = (v.iter().copied().fold(f32::MAX, f32::min) / cell).floor() - 1.0; (lo, (v.iter().copied().fold(f32::MIN, f32::max) / cell).floor() + 2.0 - lo) }; // (one more each way: rounding)
        let ((a, w), (b, h)) = (span(&|x, y| x * tx + y * ty), span(&|x, y| y * tx - x * ty)); *g = [a, b, 0.0, 0.0]; *big = (w, h); }
    // (the smallest drops on top, the next below them, the two big ones beside those: little of it is left empty: half a MB of graphics memory for 1920x1080)
    let [d0, d1, d2, d3] = big; let place = [(d3.1 + d1.1, d2.0), (d3.1, d2.0), (d3.1, 0.0), (0.0, 0.0)]; for (g, p) in self.grid.iter_mut().zip(place) { (g[2], g[3]) = p; }
    self.lane0 = (x[0] / 160.0).floor() - 1.0; self.many = [d3.0.max(d2.0 + d1.0.max(d0.0)).max((x[1] / 160.0).floor() + 2.0 - self.lane0), d3.1 + d2.1.max(d1.1 + d0.1) + 3.0]; self
} }

#[derive(Default)]
pub struct Rain { fx: Option<(ID2D1Effect, ID2D1Effect)>, bad: bool }
impl Rain {
    // over what is drawn so far in `r` of this window; at: where r's corner is on the screen, `screen` big (all DIPs); room: what the letters over the same `r` had their copy in, if they were drawn; true: it has them in it already
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, at: (f32, f32), screen: (f32, f32), say: Say, room: &mut Option<(ID2D1Bitmap, bool)>) {
        if self.bad { return; } let t0 = std::time::Instant::now();
        if unsafe { self.paint(rt, r, at, screen, say, room) }.is_err() { self.bad = self.fx.is_none(); self.fx = None; } // (the graphics card can't, or was reset: made again next frame)
        crate::prof("background: rain", t0);
    }
    unsafe fn paint(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, at: (f32, f32), screen: (f32, f32), say: Say, room: &mut Option<(ID2D1Bitmap, bool)>) -> Result<()> {
        let k = crate::gfx::scale_of(rt); let mut m = crate::gfx::Matrix3x2::identity(); rt.GetTransform(&mut m);
        let px = |v: f32| (v * k).round().max(0.0) as u32; let full = rt.GetPixelSize();
        let src = D2D_RECT_U { left: px(r.left + m.M31), top: px(r.top + m.M32), right: px(r.right + m.M31).min(full.width), bottom: px(r.bottom + m.M32).min(full.height) };
        if src.right <= src.left || src.bottom <= src.top { return Ok(()); }
        let size = (src.right - src.left, src.bottom - src.top); let dc: ID2D1DeviceContext = rt.cast()?;
        if self.fx.is_none() { known().filter(|_| exact(&dc)).ok_or(E_FAIL)?; self.fx = Some((dc.CreateEffect(&EFFECT)?, dc.CreateEffect(&LIST)?)); }
        // (all of it, not in strips: a drop shows what is up to 400 pixels beside it. Else one of its own, not kept between frames: Direct2D hands the same piece of memory to the next one that asks)
        let (copy, full) = match room.take().or_else(|| crate::gfx::spare(rt, size.0, size.1).map(|b| (b, false))) { Some(b) => b, None => (rt.CreateBitmap(D2D_SIZE_U { width: size.0, height: size.1 }, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0 })?, false) };
        let (fx, drops) = self.fx.as_ref().ok_or(E_FAIL)?;
        if !full { rt.Flush(None, None)?; copy.CopyFromRenderTarget(None, rt, Some(&src))?; } // (only with no clip or layer pushed)
        let c = Consts { screen: [screen.0 * k, screen.1 * k], at: [(at.0 * k).round(), (at.1 * k).round()], size: [size.0 as f32, size.1 as f32], time: say.time, amount: say.amount, k: (screen.0.min(screen.1) * k / 1080.0).max(0.5), ..Default::default() }.listed();
        drops.SetValue(0, D2D1_PROPERTY_TYPE_BLOB, c.bytes())?; let list = list(&dc, drops, c.many)?;
        fx.SetInput(0, &copy, true); fx.SetInput(1, &list, true); fx.SetValue(0, D2D1_PROPERTY_TYPE_BLOB, c.bytes())?;
        let out = fx.GetOutput()?; let unit = dc.GetUnitMode();
        dc.SetTransform(&crate::gfx::Matrix3x2::identity()); dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS); // (pixel for pixel, whatever the screen's scale)
        dc.DrawImage(&out, Some(&crate::gfx::v2(src.left as f32, src.top as f32)), None, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        dc.SetUnitMode(unit); dc.SetTransform(&m); fx.SetInput(0, None, true); fx.SetInput(1, None, true); Ok(())
    }
}

// can this graphics card keep a list of exact numbers? Where it can't the rain and the letters stay off, and the background is drawn plain
pub unsafe fn exact(dc: &ID2D1DeviceContext) -> bool { dc.IsBufferPrecisionSupported(D2D1_BUFFER_PRECISION_32BPC_FLOAT).as_bool() && dc.IsDxgiFormatSupported(windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32G32B32A32_FLOAT).as_bool() }
// What `fx` works out, one of its pixels for each thing in a list, as exact numbers and not colours: in a picture of just that size, let go after the frame as the copy is (between two steps of one effect Direct2D takes 4 MB for it)
pub unsafe fn list(dc: &ID2D1DeviceContext, fx: &ID2D1Effect, size: [f32; 2]) -> Result<ID2D1Bitmap1> {
    let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32G32B32A32_FLOAT, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, colorContext: std::mem::ManuallyDrop::new(None) };
    let to = dc.CreateBitmap(D2D_SIZE_U { width: size[0] as u32, height: size[1] as u32 }, None, 0, &props)?; let (was, unit, mut m) = (dc.GetTarget()?, dc.GetUnitMode(), crate::gfx::Matrix3x2::identity()); dc.GetTransform(&mut m); let out = fx.GetOutput()?;
    dc.SetTarget(&to); dc.SetTransform(&crate::gfx::Matrix3x2::identity()); dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
    dc.DrawImage(&out, None, None, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY); // (as it is: its fourth number is not how see-through it is)
    dc.SetTarget(&was); dc.SetUnitMode(unit); dc.SetTransform(&m); Ok(to)
}
// Two programs, one after the other (each says at its 24th byte how long it is): the first makes the picture, the second the list it reads
pub fn split(both: &[u8]) -> Option<(&[u8], &[u8])> { both.split_at_checked(u32::from_le_bytes(both.get(24..28)?.try_into().ok()?) as usize) }
#[cfg(test)] pub fn programs(text: &str, list: &str) -> Vec<u8> { ["ps", list].iter().flat_map(|e| crate::nrings::compile(text, e, "ps_4_0").unwrap()).collect() }

// The program as a Direct2D effect with the background as its input (as the rings', nrings.rs, which has none); the list as another, with no input
const EFFECT: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4105);
#[cfg(test)] pub const GUIDS: [GUID; 4] = [EFFECT, SHADER, LIST, LISTER];
const LIST: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4111);
const LISTER: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4112);
const SHADER: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4106);
#[cfg(test)] thread_local! { pub static TRY: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) }; } // (a test: another program than the ready one, on this thread)
#[cfg(test)] pub fn say(time: f32, amount: f32) -> Say { Say { time, amount } }
fn code(list: bool) -> Option<Vec<u8>> {
    #[cfg(test)] if let Some(c) = TRY.with(|t| t.borrow().clone()) { let (ps, l) = split(&c)?; if !list { return Some(ps.to_vec()); } if !l.is_empty() { return Some(l.to_vec()); } } // (an older one, from before there was a list: with the list of now)
    #[cfg(test)] if let Ok(f) = std::env::var("RAIN_HLSL") { return crate::nrings::compile(&std::fs::read_to_string(f).ok()?, if list { "table" } else { "ps" }, "ps_4_0"); }
    let (ps, l) = split(&READY[10..])?; Some(if list { l } else { ps }.to_vec())
}
#[windows::core::implement(ID2D1EffectImpl, ID2D1DrawTransform)]
struct Effect { list: bool, c: Cell<Consts>, info: RefCell<Option<ID2D1DrawInfo>> }
impl Effect {
    fn whole(&self) -> RECT { let c = self.c.get(); sized(if self.list { c.many } else { c.size }) }
    fn shader(&self) -> &'static GUID { if self.list { &LISTER } else { &SHADER } }
}
pub fn sized([w, h]: [f32; 2]) -> RECT { RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 } }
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
    fn MapOutputRectToInputRects(&self, _: *const RECT, ins: *mut RECT, n: u32) -> Result<()> { if n == 2 { unsafe { *ins = self.whole(); *ins.add(1) = sized(self.c.get().many); } } Ok(()) } // (a drop shows what is some way beside it)
    fn MapInputRectsToOutputRect(&self, _: *const RECT, _: *const RECT, _: u32, out: *mut RECT, solid: *mut RECT) -> Result<()> { unsafe { *out = self.whole(); *solid = RECT::default(); } Ok(()) }
    fn MapInvalidRect(&self, _: u32, _: &RECT) -> Result<RECT> { Ok(self.whole()) }
}
impl ID2D1TransformNode_Impl for Effect_Impl { fn GetInputCount(&self) -> u32 { if self.list { 0 } else { 2 } } }
unsafe extern "system" fn make<const LIST: bool>(out: OutRef<IUnknown>) -> HRESULT { out.write(Some(ID2D1EffectImpl::from(Effect { list: LIST, c: Default::default(), info: Default::default() }).into())).into() }
unsafe extern "system" fn told(fx: Ref<IUnknown>, data: *const u8, len: u32) -> HRESULT {
    let Some(fx) = fx.as_ref() else { return E_FAIL }; if len as usize != size_of::<Consts>() { return E_FAIL; }
    match fx.cast_object_ref::<Effect>() { Ok(e) => { e.c.set(unsafe { std::ptr::read_unaligned(data as *const Consts) }); HRESULT(0) } Err(e) => e.code() }
}
thread_local! { static KNOWN: Cell<bool> = const { Cell::new(false) }; } // (Direct2D has been told of it; gfx.rs keeps one Direct2D a thread)
fn known() -> Option<()> {
    if KNOWN.get() { return Some(()); }
    let xml = |inputs: &str| format!("<?xml version='1.0'?><Effect><Property name='DisplayName' type='string' value='Rain'/><Property name='Author' type='string' value='duskscape.'/><Property name='Category' type='string' value='Background'/><Property name='Description' type='string' value='Rain on the glass'/><Inputs>{inputs}</Inputs><Property name='Now' type='blob'><Property name='DisplayName' type='string' value='Now'/></Property></Effect>");
    let now = crate::wide("Now");
    let set = [D2D1_PROPERTY_BINDING { propertyName: PCWSTR(now.as_ptr()), setFunction: Some(told), getFunction: None }];
    for (id, inputs, make) in [(&EFFECT, "<Input name='Back'/><Input name='List'/>", make::<false> as unsafe extern "system" fn(OutRef<IUnknown>) -> HRESULT), (&LIST, "", make::<true>)] { let xml = crate::wide(&xml(inputs)); crate::gfx::with(|g| unsafe { g.d2d.cast::<ID2D1Factory1>()?.RegisterEffectFromString(id, PCWSTR(xml.as_ptr()), Some(&set), Some(make)) }).ok()?; }
    KNOWN.set(true); Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mark() -> String { crate::hub::util::md5_10(include_str!("rain.hlsl").replace('\r', "").as_bytes()) }
    fn com() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } }
    #[test]
    fn the_ready_rain_is_of_this_text() { assert!(READY.starts_with(mark().as_bytes()) && READY[10..].starts_with(b"DXBC"), "rain.hlsl changed: cargo test --release make_the_rain_ready -- --ignored"); }
    #[test] #[ignore]
    fn make_the_rain_ready() { let mut out = mark().into_bytes(); out.extend(programs(include_str!("rain.hlsl"), "table")); std::fs::write("src/rain.cso", out).unwrap(); }
    // RAIN_HLSL (a try at rain.hlsl) over the picture RAIN_BACK, at the seconds RAIN_AT ("91,91.1"), as RAIN_OUT0.png and so on; then the graphics card's own time for a frame at 2560x1440
    #[test] #[ignore]
    fn try_rain() {
        com(); let env = |n: &str| std::env::var(n).unwrap_or_default(); let amount = env("RAIN_AMOUNT").parse().unwrap_or(0.7);
        let bytes = std::fs::read(env("RAIN_BACK")).unwrap(); let (w, h) = (1920u32, 1080u32);
        let (keep, rt) = crate::gfx::offscreen(w, h, 1.0).unwrap(); let p = crate::gfx::decode_cover(&bytes, w, h).unwrap(); let b = crate::gfx::bitmap(&rt, &p, 1.0).unwrap(); let all = crate::gfx::rect(0.0, 0.0, w as f32, h as f32);
        let mut rain = Rain::default();
        for (i, t) in env("RAIN_AT").split(',').enumerate() { unsafe { rt.BeginDraw(); } crate::gfx::draw(&rt, &b, all, 1.0); rain.draw(&rt, all, (0.0, 0.0), (w as f32, h as f32), Say { time: t.parse().unwrap(), amount }, &mut None); unsafe { rt.EndDraw(None, None).unwrap(); } assert!(!rain.bad && rain.fx.is_some(), "the program did not run"); assert!(crate::gfx::save_png(&keep, &format!("{}{i}.png", env("RAIN_OUT")))); }
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let hwnd = unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 2560, 1440, 0, 0, 0, std::ptr::null()) }; // (a popup never shown)
        let shown = crate::gfx::surface(hwnd, 2560, 1440, 1.0).unwrap(); let win = shown.rt(); let dc: ID2D1DeviceContext = win.cast().unwrap(); let b = crate::gfx::bitmap(&win, &p, 1.0).unwrap(); let all = crate::gfx::rect(0.0, 0.0, 2560.0, 1440.0);
        let one = D2D_SIZE_U { width: 1, height: 1 }; let f = unsafe { win.GetPixelFormat() }; let step = unsafe { win.CreateBitmap(one, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }) }.unwrap();
        let read = unsafe { dc.CreateBitmap(one, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }) }.unwrap();
        for wet in [false, true] { let mut v = vec![]; let mut rain = Rain::default(); for i in 0..170 { let t = std::time::Instant::now(); unsafe { win.BeginDraw(); } crate::gfx::draw(&win, &b, all, 1.0); if wet { rain.draw(&win, all, (0.0, 0.0), (2560.0, 1440.0), Say { time: 91.0 + i as f32 / 60.0, amount }, &mut None); }
            unsafe { win.Flush(None, None).unwrap(); step.CopyFromRenderTarget(None, &win, Some(&D2D_RECT_U { left: 5, top: 5, right: 6, bottom: 6 })).unwrap(); read.CopyFromBitmap(None, &step, None).unwrap(); let _ = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); read.Unmap().unwrap(); let _ = win.EndDraw(None, None); }
            if i >= 20 { v.push(t.elapsed().as_secs_f32() * 1000.0); } } v.sort_by(f32::total_cmp); println!("{}: middle {:.2} ms, slow {:.2} ms", if wet { "with rain" } else { "without" }, v[75], v[142]); }
    }
}
