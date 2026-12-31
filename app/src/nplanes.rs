// ---- a still background in three bytes a pixel, not four: a picture has nothing see-through, but the graphics card only takes colours by fours ----
// So its red, green and blue are kept one below the other as a picture of one byte a pixel, three times as tall, and a tiny program on the graphics card (planes.hlsl) puts them together as it is
// drawn: the very same pixels, a quarter less graphics memory (2 MB at 1920x1080, 8 on a 4K screen). Only pixel for pixel: a background that moves or zooms is kept as it always was (nwall.rs `picture`).
use std::cell::{Cell, RefCell};
use windows::core::{Interface, IUnknown, IUnknownImpl, OutRef, Ref, Result, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;

// planes.hlsl made ready for the graphics card, as rain.cso. After changing planes.hlsl: cargo test --release make_the_planes_ready -- --ignored
static READY: &[u8] = include_bytes!("planes.cso");
const TALLEST: u32 = 16384 / 3; // (16384: the longest picture a graphics card takes)

// A picture filling w x h as those three, one below the other, unpacked and sent a strip at a time (gfx.rs `strips`; `each` as there); None: some of it is see-through, it is too tall, or the card can't
pub fn pack_strips(rt: &ID2D1RenderTarget, bytes: &[u8], w: u32, h: u32, mut each: impl FnMut(u32, &[u8])) -> Option<ID2D1Bitmap> {
    if !can(rt, h) { return None; } let b = crate::gfx::mask_of(rt, w, h * 3, None)?; let mut one = vec![];
    crate::gfx::strips(bytes, true, w, h, |y, px| { if !solid(px) { return None; } each(y, px); for i in 0..3 { one.clear(); one.extend(px.chunks_exact(4).map(|c| c[2 - i])); crate::gfx::send_by(&b, w, y + i as u32 * h, &one, 1)?; } Some(()) })?; Some(b)
}
fn solid(px: &[u8]) -> bool { px.chunks_exact(4).fold(255, |a, c| a & c[3]) == 255 }
// ...one already unpacked
#[cfg(test)]
pub fn pack(rt: &ID2D1RenderTarget, p: &crate::gfx::Px) -> Option<ID2D1Bitmap> {
    if !can(rt, p.h) || !solid(&p.px) { return None; } three(rt, p)
}
fn can(rt: &ID2D1RenderTarget, h: u32) -> bool {
    if !crate::gfx::on_card(rt) || h > TALLEST || known().is_none() { return false; }
    let small = crate::gfx::Px { w: 8, h: 8, px: (0..256).map(|i| if i % 4 == 3 { 255 } else { (i * 37 % 256) as u8 }).collect() }; crate::gfx::packs(&small.px, |t| draw(t, &three(t, &small)?, &mut None)) // (a card that can't would only say so at the end of a window's frame, and every frame after it would fail too)
}
fn three(rt: &ID2D1RenderTarget, p: &crate::gfx::Px) -> Option<ID2D1Bitmap> {
    let one = p.px.len() / 4; let mut px = vec![0u8; one * 3]; let (r, gb) = px.split_at_mut(one); let (g, b) = gb.split_at_mut(one); for (((c, r), g), b) in p.px.chunks_exact(4).zip(r).zip(g).zip(b) { (*b, *g, *r) = (c[0], c[1], c[2]); }
    crate::gfx::mask(rt, &crate::gfx::Px { w: p.w, h: p.h * 3, px })
}
// ...drawn from the frame's corner, pixel for pixel. fx: the effect, kept for the next frame
pub fn draw(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, fx: &mut Option<ID2D1Effect>) -> Option<()> { draw_at(rt, b, fx, (0.0, 0.0)) }
// ...or from that many screen pixels off it: the taskbar, which starts further down
pub fn draw_at(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, fx: &mut Option<ID2D1Effect>, at: (f32, f32)) -> Option<()> { unsafe {
    let dc: ID2D1DeviceContext = rt.cast().ok()?; if fx.is_none() { *fx = Some(dc.CreateEffect(&EFFECT).ok()?); } let fx = fx.as_ref()?; fx.SetInput(0, b, true); let out = fx.GetOutput().ok()?; let (unit, mut m) = (dc.GetUnitMode(), crate::gfx::Matrix3x2::identity()); dc.GetTransform(&mut m);
    dc.SetTransform(&crate::gfx::Matrix3x2::identity()); dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS); dc.DrawImage(&out, Some(&crate::gfx::v2(at.0, at.1)), None, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_SOURCE_OVER); dc.SetUnitMode(unit); dc.SetTransform(&m); fx.SetInput(0, None, true); Some(())
} }

// The program as a Direct2D effect with the kept picture as its input (as the rain's, nrain.rs)
const EFFECT: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4115);
const SHADER: GUID = GUID::from_u128(0x6b1d0a52_3c1e_4d5b_9d0e_7a5f2c8e4116);
#[cfg(test)] pub const GUIDS: [GUID; 2] = [EFFECT, SHADER];
#[windows::core::implement(ID2D1EffectImpl, ID2D1DrawTransform)]
struct Effect { kept: Cell<RECT>, info: RefCell<Option<ID2D1DrawInfo>> }
impl ID2D1EffectImpl_Impl for Effect_Impl {
    fn Initialize(&self, ctx: Ref<ID2D1EffectContext>, graph: Ref<ID2D1TransformGraph>) -> Result<()> { unsafe { ctx.ok()?.LoadPixelShader(&SHADER, &READY[10..])?; graph.ok()?.SetSingleTransformNode(&self.to_interface::<ID2D1DrawTransform>()) } }
    fn PrepareForRender(&self, _: D2D1_CHANGE_TYPE) -> Result<()> { Ok(()) }
    fn SetGraph(&self, _: Ref<ID2D1TransformGraph>) -> Result<()> { Err(E_NOTIMPL.into()) }
}
impl ID2D1DrawTransform_Impl for Effect_Impl {
    fn SetDrawInfo(&self, info: Ref<ID2D1DrawInfo>) -> Result<()> { let i = info.ok()?; unsafe { i.SetInputDescription(0, D2D1_INPUT_DESCRIPTION { filter: D2D1_FILTER_MIN_MAG_MIP_POINT, levelOfDetailCount: 0 })?; i.SetPixelShader(&SHADER, D2D1_PIXEL_OPTIONS_NONE)?; i.SetOutputBuffer(D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_CHANNEL_DEPTH_4)?; } *self.info.borrow_mut() = Some(i.clone()); Ok(()) }
}
impl ID2D1Transform_Impl for Effect_Impl {
    fn MapOutputRectToInputRects(&self, _: *const RECT, ins: *mut RECT, n: u32) -> Result<()> { if n == 1 { unsafe { *ins = self.kept.get(); } } Ok(()) }
    fn MapInputRectsToOutputRect(&self, ins: *const RECT, _: *const RECT, n: u32, out: *mut RECT, solid: *mut RECT) -> Result<()> { if n != 1 { return Err(E_FAIL.into()); } unsafe { let r = *ins; self.kept.set(r); *out = RECT { bottom: r.top + (r.bottom - r.top) / 3, ..r }; *solid = *out; } Ok(()) }
    fn MapInvalidRect(&self, _: u32, r: &RECT) -> Result<RECT> { let k = self.kept.get(); Ok(if k.bottom > k.top { RECT { bottom: k.top + (k.bottom - k.top) / 3, ..k } } else { *r }) }
}
impl ID2D1TransformNode_Impl for Effect_Impl { fn GetInputCount(&self) -> u32 { 1 } }
unsafe extern "system" fn make(out: OutRef<IUnknown>) -> HRESULT { out.write(Some(ID2D1EffectImpl::from(Effect { kept: Default::default(), info: Default::default() }).into())).into() }
thread_local! { static KNOWN: Cell<bool> = const { Cell::new(false) }; } // (Direct2D has been told of it; gfx.rs keeps one Direct2D a thread)
fn known() -> Option<()> {
    if KNOWN.get() { return Some(()); }
    let xml = crate::wide("<?xml version='1.0'?><Effect><Property name='DisplayName' type='string' value='Planes'/><Property name='Author' type='string' value='duskscape.'/><Property name='Category' type='string' value='Background'/><Property name='Description' type='string' value='A picture kept colour by colour'/><Inputs><Input name='Kept'/></Inputs></Effect>");
    crate::gfx::with(|g| unsafe { g.d2d.cast::<ID2D1Factory1>()?.RegisterEffectFromString(&EFFECT, PCWSTR(xml.as_ptr()), None, Some(make)) }).ok()?; KNOWN.set(true); Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mark() -> String { crate::hub::util::md5_10(include_str!("planes.hlsl").replace('\r', "").as_bytes()) }
    #[test]
    fn the_ready_planes_are_of_this_text() { assert!(READY.starts_with(mark().as_bytes()) && READY[10..].starts_with(b"DXBC"), "planes.hlsl changed: cargo test --release make_the_planes_ready -- --ignored"); }
    #[test] #[ignore]
    fn make_the_planes_ready() { let mut out = mark().into_bytes(); out.extend(crate::nrings::compile(include_str!("planes.hlsl"), "ps", "ps_4_0").unwrap()); std::fs::write("src/planes.cso", out).unwrap(); }
    // Drawn from its three it is to the pixel what the picture itself draws, at any size and scale; a see-through one is left as it is. PLANES_TIME: also how long each takes the graphics card, in turn
    #[test]
    fn drawn_the_same() { unsafe {
        use windows::Win32::Graphics::Direct3D11::*;
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); let time = std::env::var("PLANES_TIME").is_ok();
        for (w, h, k) in [(1920u32, 1080u32, 1.0f32), (1366, 768, 1.0), (1600, 900, 1.25), (1919, 1079, 1.5), (2560, 1440, 1.0), (3440, 1440, 1.0), (3840, 2160, 1.5), (3840, 2160, 2.25)] {
            let x = crate::gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, 0, std::ptr::null()), w, h, k).unwrap(); let rt = x.rt(); let all = crate::gfx::rect(0.0, 0.0, w as f32 / k, h as f32 / k); if !crate::gfx::on_card(&rt) { println!("no graphics card: kept as it was"); return; }
            let mut seed = 7u32; let mut px = vec![255u8; (w * h * 4) as usize]; for p in px.chunks_mut(4) { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; p[..3].copy_from_slice(&seed.to_le_bytes()[..3]); } let mut p = crate::gfx::Px { w, h, px }; // (every pixel its own colour)
            let began = std::time::Instant::now(); let own = crate::gfx::bitmap(&rt, &p, k).unwrap(); let one = began.elapsed(); let kept = pack(&rt, &p).unwrap(); let three = began.elapsed() - one; assert!(crate::gfx::is_mask(&kept) && !crate::gfx::is_mask(&own)); let mut fx = None;
            let look = || { let dc: ID2D1DeviceContext = rt.cast().unwrap(); let (z, f) = (rt.GetPixelSize(), rt.GetPixelFormat()); let to = |o| dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap(); let b = to(D2D1_BITMAP_OPTIONS_NONE); rt.Flush(None, None).unwrap(); b.CopyFromRenderTarget(None, &rt, None).unwrap();
                let read = to(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW); read.CopyFromBitmap(None, &b, None).unwrap(); let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let v: Vec<u8> = (0..z.height).flat_map(|y| std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), z.width as usize * 4).to_vec()).collect(); read.Unmap().unwrap(); v };
            rt.BeginDraw(); rt.Clear(None); crate::gfx::draw(&rt, &own, all, 1.0); let a = look(); rt.Clear(None); draw(&rt, &kept, &mut fx).unwrap(); let b = look(); assert!(crate::gfx::end(&rt)); let off = a.iter().zip(&b).filter(|(a, b)| a != b).count(); assert!(off == 0 && a == p.px, "{w}x{h} at {k}: {off} values differ");
            if time { let dc: ID2D1DeviceContext = rt.cast().unwrap(); let d3: ID3D11Device = dc.GetTarget().unwrap().cast::<ID2D1Bitmap1>().unwrap().GetSurface().unwrap().cast::<ID3D11DeviceChild>().unwrap().GetDevice().unwrap(); let ctx = d3.GetImmediateContext().unwrap();
                let query = |kind| { let mut q: Option<ID3D11Query> = None; d3.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q)).unwrap(); q.unwrap() }; let (span, from, to) = (query(D3D11_QUERY_TIMESTAMP_DISJOINT), query(D3D11_QUERY_TIMESTAMP), query(D3D11_QUERY_TIMESTAMP));
                let ask = |q: &ID3D11Query, to: *mut std::ffi::c_void, n: u32| while (Interface::vtable(&ctx).GetData)(ctx.as_raw(), q.as_raw(), to, n, 0).0 != 0 { std::thread::yield_now(); }; let mut took = [vec![], vec![]];
                for i in 0..400 { rt.BeginDraw(); rt.Clear(None); let _ = rt.Flush(None, None); ctx.Begin(&span); ctx.End(&from); for _ in 0..4 { if i % 2 == 0 { crate::gfx::draw(&rt, &own, all, 1.0); } else { draw(&rt, &kept, &mut fx).unwrap(); } } let _ = rt.Flush(None, None); ctx.End(&to); ctx.End(&span); assert!(crate::gfx::end(&rt));
                    let mut j = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(); ask(&span, &mut j as *mut _ as _, size_of_val(&j) as u32); let (mut a, mut b) = (0u64, 0u64); ask(&from, &mut a as *mut _ as _, 8); ask(&to, &mut b as *mut _ as _, 8); if !j.Disjoint.as_bool() && i > 20 { took[i % 2].push((b - a) as f64 * 250.0 / j.Frequency as f64); } }
                for t in &mut took { t.sort_by(f64::total_cmp); } println!("{w}x{h}: the picture {:.4} ms, from its three {:.4}; made in {one:.1?}, {three:.1?}", took[0][took[0].len() / 2], took[1][took[1].len() / 2]); }
            p.px[7] = 254; assert!(pack(&rt, &p).is_none());
        } } }
    // unpacked and sent a strip at a time, it is what the whole picture draws; a see-through one is left alone
    #[test]
    fn in_strips_the_same() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); let root = concat!(env!("CARGO_MANIFEST_DIR"), "/.."); let jpg = std::fs::read(format!("{root}/gallery/themes/sky-islands/screenshot.jpg")).unwrap();
        for (w, h) in [(1920u32, 1080u32), (1366, 768), (801, 449)] {
            let x = crate::gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, w as i32, h as i32, 0, 0, 0, std::ptr::null()), w, h, 1.0).unwrap(); let rt = x.rt(); if !crate::gfx::on_card(&rt) { return; }
            let p = crate::gfx::decode_cover(&jpg, w, h).unwrap(); let mut seen = vec![]; let kept = pack_strips(&rt, &jpg, w, h, |y, px| { assert_eq!(seen.len(), (y * w * 4) as usize); seen.extend_from_slice(px); }).unwrap(); assert!(seen == p.px); let whole = pack(&rt, &p).unwrap();
            let look = |b: &ID2D1Bitmap| { let dc: ID2D1DeviceContext = rt.cast().unwrap(); let z = b.GetPixelSize(); let read = dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: b.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap(); read.CopyFromBitmap(None, b, None).unwrap(); let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let v: Vec<u8> = (0..z.height).flat_map(|y| std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), z.width as usize).to_vec()).collect(); read.Unmap().unwrap(); v };
            assert!(look(&kept) == look(&whole), "{w}x{h}"); let png = std::fs::read(format!("{root}/assets/duskscape.ico")).unwrap(); assert!(pack_strips(&rt, &png, w, h, |_, _| {}).is_none());
        } } }
    // a graphics card that can't draw them, or draws them wrong, keeps the picture as it was; asked once
    #[test]
    fn a_card_that_cant_keeps_the_whole_picture() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); let p = crate::gfx::Px { w: 64, h: 64, px: vec![255; 64 * 64 * 4] };
        for (cant, wrong) in [(true, false), (false, true), (false, false)] { crate::gfx::remake(); let x = crate::gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 64, 64, 0, 0, 0, std::ptr::null()), 64, 64, 1.0).unwrap(); if !crate::gfx::on_card(&x.rt()) { return; }
            if cant || wrong { assert!(!crate::gfx::packs(&[7; 256], |_| (!cant).then_some(()))); } assert_eq!(pack(&x.rt(), &p).is_some(), !cant && !wrong); }
    } }
}
