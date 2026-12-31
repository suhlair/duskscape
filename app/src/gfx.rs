// Drawing for perch2's native windows: Direct2D (shapes, pictures), DirectWrite (text, the same text engine the web view
// used underneath) and WIC (decoding PNG/JPEG). Sizes are CSS pixels ("DIPs"); each window's render target is told its
// monitor's scale, so 1 unit here is 1 CSS pixel in the old pages and the numbers can be copied from their CSS.
use std::{cell::{Cell, RefCell}, rc::Rc};
use windows::core::{Interface, PCWSTR};
pub(crate) use crate::wide; // (one copy, in win32.rs)
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::{Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP}, Direct3D11::*, Dxgi::{Common::*, *}};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
pub use windows_numerics::{Matrix3x2, Vector2};

pub struct Gfx { pub d2d: ID2D1Factory, pub dw: IDWriteFactory, pub wic: IWICImagingFactory }
thread_local! { static GFX: Gfx = unsafe {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // the window thread; harmless if already done
    Gfx {
        d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).expect("Direct2D"),
        dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).expect("DirectWrite"),
        wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).expect("WIC"),
    }
} }
pub fn with<R>(f: impl FnOnce(&Gfx) -> R) -> R { GFX.with(f) }

pub type Rect = D2D_RECT_F;
// Draw `f` as one group at `opacity` (CSS opacity on an element: its parts fade together, not each on its own).
pub fn layer(rt: &ID2D1RenderTarget, bounds: D2D_RECT_F, opacity: f32, f: impl FnOnce()) {
    unsafe {
        let Ok(l) = rt.CreateLayer(None) else { f(); return };
        let p = D2D1_LAYER_PARAMETERS { contentBounds: bounds, geometricMask: std::mem::ManuallyDrop::new(None), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(), opacity, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS_NONE };
        rt.PushLayer(&p, &l);
        f();
        rt.PopLayer();
    }
}
pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a } }
// Settings > Beta "High contrast" (beta.css b-contrast): the page's text colours, brighter while it is on
pub static CONTRAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn contrast() -> bool { CONTRAST.load(std::sync::atomic::Ordering::Relaxed) }
pub fn c_text() -> D2D1_COLOR_F { if contrast() { rgba(0xff, 0xff, 0xff, 1.0) } else { rgba(0xf5, 0xf5, 0xf6, 1.0) } }  // --text
pub fn c_dim() -> D2D1_COLOR_F { if contrast() { rgba(0xe6, 0xe6, 0xec, 1.0) } else { rgba(0xa3, 0xa3, 0xab, 1.0) } }   // --dim
// "#rrggbb" or "#rrggbbaa" (as in the CSS); alpha multiplies the colour's own.
pub fn hex(s: &str, alpha: f32) -> D2D1_COLOR_F {
    let s = s.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(s.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    let a = if s.len() >= 8 { p(6) as f32 / 255.0 } else { 1.0 };
    rgba(p(0), p(2), p(4), a * alpha)
}
// The accent colour from the settings (the cover's, when it is live); a pale one is dimmed here, once, so the white words on every button filled with it can be read.
// Style "Solid": no album glow, one flat colour: Background, or (Follow the album cover on) the cover's colour sunk deep into it
// Style "Neon": Solid's flat background, near black, two hard colours (green and crimson, or the cover's and its
// opposite with Follow the album cover), the Oxanium font, sharp shapes (neon.rs) and a glitch where Mix crossfades
pub fn solid(s: &crate::json::J) -> bool { matches!(s.get("style").str(), "solid" | "neon") }
pub fn neon_style(s: &crate::json::J) -> bool { s.get("style").str() == "neon" }
pub static NEON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // (the main screen's settings say so: `look_flags`)
pub fn neon() -> bool { NEON.load(std::sync::atomic::Ordering::Relaxed) }
thread_local! { static SECOND: std::cell::Cell<D2D1_COLOR_F> = const { std::cell::Cell::new(D2D1_COLOR_F { r: 1.0, g: 0.12, b: 0.35, a: 1.0 }) }; }
thread_local! { static BRIGHT: std::cell::Cell<D2D1_COLOR_F> = const { std::cell::Cell::new(D2D1_COLOR_F { r: 0.22, g: 1.0, b: 0.53, a: 1.0 }) }; }
pub fn second_now() -> D2D1_COLOR_F { SECOND.with(|c| c.get()) }
pub fn bright_now() -> D2D1_COLOR_F { BRIGHT.with(|c| c.get()) }
pub fn look_flags(s: &crate::json::J) { NEON.store(neon_style(s), std::sync::atomic::Ordering::Relaxed); SECOND.with(|c| c.set(second(s))); BRIGHT.with(|c| c.set(bright(s))); }
pub fn back(s: &crate::json::J) -> D2D1_COLOR_F {
    let b = hex(if neon_style(s) { "#04060a" } else if s.get("bg").str().is_empty() { "#0b0b0d" } else { s.get("bg").str() }, 1.0); let l = s.get("liveAccent").str();
    if !solid(s) || l.is_empty() { return b; }
    let c = hex(l, 1.0); let t = if neon_style(s) { 0.06 } else { 0.2 }; let m = |x: f32, y: f32| t * x + (1.0 - t) * y; D2D1_COLOR_F { r: m(c.r, b.r), g: m(c.g, b.g), b: m(c.b, b.b), a: 1.0 }
}
// a colour's place on the colour wheel (0..360) and how much colour it has (0 grey .. 1 full)
fn hue(c: D2D1_COLOR_F) -> (f32, f32) {
    let (mx, mn) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b)); let d = mx - mn;
    (if d < 0.001 { 0.0 } else if mx == c.r { ((c.g - c.b) / d).rem_euclid(6.0) } else if mx == c.g { (c.b - c.r) / d + 2.0 } else { (c.r - c.g) / d + 4.0 } * 60.0, if mx < 0.12 { 0.0 } else { d / mx })
}
// Neon colours (Settings > Look & size): Capri's green and crimson is the first
pub const PAIRS: [(&str, &str, &str); 5] = [("capri", "#39FF88", "#FF1F5A"), ("blue", "#2E9BFF", "#FF4FD8"), ("purple", "#B04DFF", "#22E5FF"), ("orange", "#FF8A1F", "#1FE0C8"), ("gold", "#FFD23F", "#8A5CFF")];
// Neon's two colours: the pair you chose; with Follow the album cover on, the pair colour nearest the cover's (either way round, so the main one is
// the most like it; a grey cover keeps yours); "cover": the cover's own colour and the opposite side of the colour wheel from it
pub fn pair(s: &crate::json::J) -> (String, String) {
    let (p, l) = (s.get("neonPair").str(), s.get("liveAccent").str()); let own = PAIRS.iter().find(|x| x.0 == p).unwrap_or(&PAIRS[0]);
    let mine = (own.1.to_string(), own.2.to_string()); if l.is_empty() { return mine; }
    let (h, sat) = hue(hex(l, 1.0));
    if p == "cover" {
        let f = |n: f32| { let k = (n + (h + 200.0) / 60.0).rem_euclid(6.0); ((1.0 - 0.88 * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8 }; // (hue turned 200 degrees, bright and strong)
        return (l.to_string(), format!("#{:02X}{:02X}{:02X}", f(5.0), f(3.0), f(1.0)));
    }
    if sat < 0.2 { return mine; }
    let far = |x: &str| { let a = (hue(hex(x, 1.0)).0 - h).abs(); a.min(360.0 - a) };
    PAIRS.iter().flat_map(|x| [(x.1, x.2), (x.2, x.1)]).min_by(|a, b| far(a.0).total_cmp(&far(b.0))).map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or(mine)
}
pub fn second(s: &crate::json::J) -> D2D1_COLOR_F { hex(&pair(s).1, 1.0) }
// Neon's shapes (the zigzag, the darts, the glow, the pills' edges) take the colour bright as it is: no white words sit on them
pub fn bright(s: &crate::json::J) -> D2D1_COLOR_F { if !neon_style(s) { return accent(s); } hex(&pair(s).0, 1.0) }
pub fn accent(s: &crate::json::J) -> D2D1_COLOR_F {
    let n = if neon_style(s) { pair(s).0 } else { String::new() }; let l = s.get("liveAccent").str();
    let a = if !n.is_empty() { &n } else if !l.is_empty() { l } else { s.get("accent").str() }; // (Neon: its own pair, not the colour you chose)
    let c = hex(a, 1.0); if crate::nsetup::on_accent(c).r < 0.5 { hex(&readable(a.trim_start_matches('#')), 1.0) } else { c }
}
pub fn rect(l: f32, t: f32, w: f32, h: f32) -> D2D_RECT_F { D2D_RECT_F { left: l, top: t, right: l + w, bottom: t + h } }
pub fn lu(v: f32) -> f32 { (v * 64.0).floor() / 64.0 }   // (the web engine's layout unit)
pub fn v2(x: f32, y: f32) -> Vector2 { Vector2 { X: x, Y: y } }

// The graphics card, one connection for every window's surface. Made here, not by Direct2D (CreateHwndRenderTarget): only then can memory it no longer
// uses be handed back (`give_back`); Direct2D's own kept every picture, copy and surface once made, 15 to 30 MB of graphics memory for good.
struct Card { d3: ID3D11Device, d2: ID2D1Device, cards: RefCell<IDXGIFactory1>, tried: Cell<bool>, real: bool, packs: Cell<Option<bool>> } // (tried: `warm_video` has been asked; real: not the processor doing a card's work; packs: `packs` has been tried)
thread_local! { static CARD: RefCell<Option<Rc<Card>>> = const { RefCell::new(None) }; static CHAINS: RefCell<Vec<(usize, Option<IDXGISwapChain1>, isize, *const Card)>> = const { RefCell::new(vec![]) }; } // (CHAINS: what shows each surface's frame, by the surface (none: a see-through window's, `hand_over`), its window, and the connection it was made on: `end`)
// What a bar's blurred glass is made with, kept for its next frame: surface, box and blur, whether this frame used it, the copy, and the smaller and smaller pictures. Made new for every frame they were a quarter of the bar's drawing time.
// Only for a window's own surface, and gone with it (Screen's drop), so an address used again never finds an old one's
struct Blur { key: (usize, [u32; 3]), used: bool, copy: ID2D1Bitmap, small: Vec<ID2D1BitmapRenderTarget> }
thread_local! { static BLURS: RefCell<Vec<Blur>> = const { RefCell::new(vec![]) }; }
fn drop_blurs(at: usize) { let _ = BLURS.try_with(|b| b.borrow_mut().retain(|b| b.key.0 != at)); }
// The same connection for the video player's thread (nwall.rs), once `warm_video` made it ready: one of its own costs 7 MB of graphics memory, and every frame handed over counts twice. None: not ready, or this card can't
static VIDEO: std::sync::Mutex<Option<ID3D11Device>> = std::sync::Mutex::new(None);
// The first video decoded on a connection holds everything drawn on it up for 15 to 25 ms (the driver sets itself up for video, 27 ms in all here; every video after it 4), and all of our windows draw on this one: so that is done ahead, with a tiny
// made-up frame, and only when nobody sees a window of ours (nwall.rs `want`, main.rs). Any kind of video is quick after it. Costs 0.4 MB of graphics memory, only with a video as the background
pub fn warm_video() { if let Some(c) = card() { ready(&c); } }
fn ready(c: &Card) {
    if c.tried.replace(true) { return; } let kind = D3D11_DECODER_PROFILE_H264_VLD_NOFGT;
    let Ok(turns) = c.d3.cast::<ID3D11Multithread>() else { *VIDEO.lock().unwrap() = None; return };
    let ok = (|| unsafe {
        let _ = turns.SetMultithreadProtected(true); // (the player's thread decodes and copies on it while the windows draw. It never touches what Direct2D sets up on the card, so Direct2D itself stays single-threaded)
        let (d, x) = (c.d3.cast::<ID3D11VideoDevice>().ok()?, c.d3.GetImmediateContext().ok()?.cast::<ID3D11VideoContext>().ok()?); let of = D3D11_VIDEO_DECODER_DESC { Guid: kind, SampleWidth: 64, SampleHeight: 64, OutputFormat: DXGI_FORMAT_NV12 };
        let how = crate::nh264::way(&d, &of)?; let dec = d.CreateVideoDecoder(&of, &how).ok()?;
        let mut t = None; c.d3.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: 64, Height: 64, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_DECODER.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 }, None, Some(&mut t)).ok()?;
        let mut v = None; d.CreateVideoDecoderOutputView(&t?, &D3D11_VIDEO_DECODER_OUTPUT_VIEW_DESC { DecodeProfile: kind, ViewDimension: D3D11_VDOV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(&mut v)).ok()?;
        x.DecoderBeginFrame(&dec, &v?, 0, None).ok()?; x.DecoderEndFrame(&dec).ok()
    })();
    *VIDEO.lock().unwrap() = ok.map(|_| c.d3.clone());
    if ok.is_none() { unsafe { let _ = turns.SetMultithreadProtected(false); } } // (no card, or one that can't: only our windows use this one, as before)
}
// ...and the player has closed: what its decoder had goes back now, about 24 MB at 1920x1080, not at the next minute (asked by the player's thread. Not when another video follows: this can hold a window's drawing up for 20 ms, and the next decoder starts quicker in the memory of the last; `give_back_old` finds what stays)
pub fn video_done() { if let Some(d) = for_video() { unsafe { if let Ok(c) = d.GetImmediateContext() { c.Flush(); } if let Ok(d) = d.cast::<IDXGIDevice3>() { d.Trim(); } } } }
pub fn for_video() -> Option<ID3D11Device> { VIDEO.lock().unwrap().clone().filter(|d| unsafe { d.GetDeviceRemovedReason() }.is_ok()) }
pub static CARDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); // how many connections were made: at a new one a video that plays the long way round tries the short one again (nwall.rs)
fn card_now() -> Option<Rc<Card>> { CARD.with(|c| c.borrow().clone()).filter(|c| unsafe { c.d3.GetDeviceRemovedReason() }.is_ok()) }
// (a test: as on a PC without a graphics card that can, on this thread, or everywhere with DUSKSCAPE_WARP set)
#[cfg(test)] thread_local! { pub static NO_CARD: Cell<bool> = Cell::new(std::env::var_os("DUSKSCAPE_WARP").is_some()); }
#[cfg(test)] pub fn no_card() -> bool { NO_CARD.with(|n| n.get()) }
#[cfg(not(test))] fn no_card() -> bool { false }
fn card() -> Option<Rc<Card>> {
    if let Some(c) = card_now() { return Some(c); } // (else: the first, or it was reset)
    let made = [(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT), (D3D_DRIVER_TYPE_HARDWARE, Default::default()), (D3D_DRIVER_TYPE_WARP, Default::default())].into_iter().filter(|k| k.0 == D3D_DRIVER_TYPE_WARP || !no_card()).find_map(|(kind, video)| unsafe { // (WARP: no graphics card that can, drawn by the processor, as Direct2D's own did)
        let mut d = None;
        D3D11CreateDevice(None, kind, Default::default(), video | D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, None, D3D11_SDK_VERSION, Some(&mut d), None, None).ok()?; // (without the graphics driver's own helper threads, 45 of them here: they took a fifth of duskscape.'s processor time for nothing)
        let d3 = d?; let d2 = with(|g| g.d2d.cast::<ID2D1Factory1>()?.CreateDevice(&d3.cast::<IDXGIDevice>()?)).ok()?; let cards = RefCell::new(CreateDXGIFactory1().ok()?); Some(Rc::new(Card { d3, d2, cards, tried: Cell::new(false), real: kind == D3D_DRIVER_TYPE_HARDWARE, packs: Cell::new(None) }))
    });
    CARDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed); BLURS.with(|b| b.borrow_mut().clear()); CARD.with(|c| *c.borrow_mut() = made.clone());
    if VIDEO.lock().unwrap().is_some() { if let Some(c) = &made { ready(c); } else { *VIDEO.lock().unwrap() = None; } } // (the video played on the one before: on this one too, at once. Every window is made again now anyway)
    made
}
// What keeps the player's next frame out of a picture while it is drawn from: the picture's own lock, or, on this connection, the connection's: the player waits a moment at its next word to the graphics card. Hold it over the drawing and its Flush: Direct2D
// draws one frame in many pieces, and between two of them the next frame could come in: a tear
pub enum Lock { Key(IDXGIKeyedMutex), Card(ID3D11Multithread) }
impl Lock {
    pub unsafe fn hold(&self) -> bool { match self { Lock::Key(k) => crate::nwall::lock(k) == 0, Lock::Card(m) => { m.Enter(); true } } } // (false: waited too long)
    pub unsafe fn let_go(&self) { match self { Lock::Key(k) => { let _ = k.ReleaseSync(0); } Lock::Card(m) => m.Leave() } }
}
// A picture the video player made (nwall.rs): on this connection as it is; on another (its own, or the one from before `give_back` made a new one) opened here too; with its lock
unsafe fn theirs(c: &Card, pic: &ID3D11Texture2D, handle: usize) -> Option<(ID3D11Texture2D, Option<Lock>)> {
    if pic.GetDevice().ok()? == c.d3 { return Some((pic.clone(), c.d3.cast().ok().map(Lock::Card))); }
    let mut t = None::<ID3D11Texture2D>; c.d3.OpenSharedResource(windows::Win32::Foundation::HANDLE(handle as _), &mut t).ok()?; let t = t?; let lock = t.cast().ok().map(Lock::Key); Some((t, lock))
}
// ...drawn from where it is: the bitmap and its lock. None: `rt` is not drawn by our card (a snapshot), or the card can't
pub fn shared(rt: &ID2D1RenderTarget, pic: &ID3D11Texture2D, handle: usize) -> Option<(ID2D1Bitmap, Option<Lock>)> { unsafe {
    let c = card_now()?; let dc = rt.cast::<ID2D1DeviceContext>().ok()?; if dc.GetDevice().ok()? != c.d2 { return None; }
    let (t, lock) = theirs(&c, pic, handle)?;
    let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_UNKNOWN, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_NONE, colorContext: std::mem::ManuallyDrop::new(None) };
    Some((dc.CreateBitmapFromDxgiSurface(&t.cast::<IDXGISurface>().ok()?, Some(&props)).ok()?.cast().ok()?, lock))
} }
// A picture changed a little at a time (a GIF, nwall.rs Frames): the change goes straight into memory the graphics card copies from by itself, not the whole picture through Windows' hands: half the processor time. None: not on our connection (a snapshot)
pub struct Moving { pub bmp: ID2D1Bitmap, pic: ID3D11Texture2D, from: ID3D11Texture2D, on: ID3D11DeviceContext, size: (u32, u32) }
impl Moving {
    // (what is written has its rows filled up to 8 pixels)
    pub fn new(rt: &ID2D1RenderTarget, w: u32, h: u32) -> Option<Moving> { if !ours(rt) { return None; } let c = card_now()?; unsafe {
        let make = |w: u32, usage: D3D11_USAGE, bind: u32, cpu: u32| { let mut t = None; c.d3.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: usage, BindFlags: bind, CPUAccessFlags: cpu, MiscFlags: 0 }, None, Some(&mut t)).ok()?; t };
        let (pic, from) = (make(w, D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE.0 as u32, 0)?, make(w.next_multiple_of(8), D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_WRITE.0 as u32)?);
        let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_NONE, colorContext: std::mem::ManuallyDrop::new(None) };
        let bmp = rt.cast::<ID2D1DeviceContext>().ok()?.CreateBitmapFromDxgiSurface(&pic.cast::<IDXGISurface>().ok()?, Some(&props)).ok()?.cast().ok()?; Some(Moving { bmp, pic, from, on: c.d3.GetImmediateContext().ok()?, size: (w, h) })
    } }
    // put: writes what changed into the picture as it was, and how many bytes from one row to the next
    pub fn change(&self, put: impl FnOnce(&mut [u8], usize)) -> Option<()> { let (w, h) = self.size; unsafe {
        let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.on.Map(&self.from, 0, D3D11_MAP_WRITE, 0, Some(&mut m)).ok()?; let row = m.RowPitch as usize;
        put(std::slice::from_raw_parts_mut(m.pData as *mut u8, row * (h as usize - 1) + w.next_multiple_of(8) as usize * 4), row); self.on.Unmap(&self.from, 0);
        self.on.CopySubresourceRegion(&self.pic, 0, 0, 0, 0, &self.from, 0, Some(&D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 })); Some(())
    } }
}
// `rt` is drawn by a real graphics card, by our connection to it (not a snapshot, nor the processor standing in for a card: a small program for each pixel costs that one eight times a plain picture, and its rounding is its own)
pub fn on_card(rt: &ID2D1RenderTarget) -> bool { ours(rt) && card_now().is_some_and(|c| c.real) }
// this PC has none that can: Windows draws with the processor
pub fn no_real_card() -> bool { card_now().is_some_and(|c| !c.real) }
// `rt` is drawn by our connection to the card (not a snapshot)
pub fn ours(rt: &ID2D1RenderTarget) -> bool { let d = rt.cast::<ID2D1DeviceContext>().ok().and_then(|c| unsafe { c.GetDevice() }.ok()); d.is_some() && card_now().is_some_and(|c| d.as_ref() == Some(&c.d2)) }
// a window's surface made on a connection that is not used any more: its next `end` says it is lost
pub fn left(rt: &ID2D1RenderTarget) -> bool { CHAINS.with(|c| c.borrow().iter().any(|c| c.0 == rt.as_raw() as usize && !CARD.with(|now| now.borrow().as_ref().is_some_and(|n| Rc::as_ptr(n) == c.3)))) }
// The same for a video's frame as it was decoded (NV12: 1.5 bytes a pixel, not 4), its colours worked out as it is drawn. space: how they are to be read (DXGI_COLOR_SPACE_TYPE).
// Tried on a tiny picture first: a card that can't would only say so at the end of a window's frame, and every frame after it would fail too
pub fn shared_yuv(rt: &ID2D1RenderTarget, pic: &ID3D11Texture2D, handle: usize, space: i32) -> Option<(ID2D1ImageSource, ID2D1Device, Option<Lock>)> { unsafe {
    let c = card_now()?; let dc = rt.cast::<ID2D1DeviceContext>().ok()?; if dc.GetDevice().ok()? != c.d2 { return None; }
    let (t, lock) = theirs(&c, pic, handle)?;
    let img = yuv(&c.d2, &t.cast().ok()?, space, lock.as_ref())?; Some((img, c.d2.clone(), lock))
} }
unsafe fn tiny_picture(dc: &ID2D1DeviceContext, how: D2D1_BITMAP_OPTIONS) -> Option<ID2D1Bitmap1> { dc.CreateBitmap(D2D_SIZE_U { width: 8, height: 8 }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: how, colorContext: std::mem::ManuallyDrop::new(None) }).ok() }
// This card puts a picture kept colour by colour (nplanes.rs) together right: tried once for each connection, `draw` on a tiny frame, which must come out as `px`
pub fn packs(px: &[u8], draw: impl FnOnce(&ID2D1RenderTarget) -> Option<()>) -> bool {
    let Some(c) = card_now() else { return false }; if let Some(p) = c.packs.get() { return p; }
    let ok = (|| unsafe { let dc = c.d2.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).ok()?; let to = tiny_picture(&dc, D2D1_BITMAP_OPTIONS_TARGET)?; dc.SetTarget(&to); dc.BeginDraw(); let drew = draw(&dc.cast().ok()?); dc.EndDraw(None, None).ok()?; drew?;
        let read = tiny_picture(&dc, D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?; read.CopyFromBitmap(None, &to, None).ok()?; let m = read.Map(D2D1_MAP_OPTIONS_READ).ok()?; let same = (0..8).all(|y| std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), 32) == &px[y * 32..y * 32 + 32]); let _ = read.Unmap(); same.then_some(()) })().is_some();
    c.packs.set(Some(ok)); ok
}
unsafe fn yuv(d2: &ID2D1Device, s: &IDXGISurface, space: i32, lock: Option<&Lock>) -> Option<ID2D1ImageSource> {
    let tiny = d2.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).ok()?; tiny.SetTarget(&tiny_picture(&tiny, D2D1_BITMAP_OPTIONS_TARGET)?); let img = tiny.cast::<ID2D1DeviceContext2>().ok()?.CreateImageSourceFromDxgi(&[Some(s.clone())], DXGI_COLOR_SPACE_TYPE(space), D2D1_IMAGE_SOURCE_FROM_DXGI_OPTIONS_NONE).ok()?;
    if lock.is_some_and(|l| !l.hold()) { return None; } tiny.BeginDraw(); tiny.DrawImage(&img, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER); let ok = tiny.EndDraw(None, None).is_ok(); if let Some(l) = lock { l.let_go(); }
    ok.then_some(img)
}
// ...and for a video decoder's own pictures, drawn where they are: each of them, then `edge` (nwall.rs `Now`). None: they are on another connection, or this card can't
pub fn live_yuv(d2: &ID2D1Device, pics: &ID3D11Texture2D, edge: Option<&ID3D11Texture2D>, space: i32) -> Option<Vec<ID2D1ImageSource>> { unsafe {
    let c = card_now()?; if c.d2 != *d2 || pics.GetDevice().ok()? != c.d3 { return None; } let mut d = D3D11_TEXTURE2D_DESC::default(); pics.GetDesc(&mut d);
    let mut v = vec![]; for i in 0..d.ArraySize { let s: IDXGISurface = if d.ArraySize == 1 { pics.cast().ok()? } else { pics.cast::<IDXGIResource1>().ok()?.CreateSubresourceSurface(i).ok()?.cast().ok()? }; v.push(yuv(d2, &s, space, None)?); }
    if let Some(e) = edge { v.push(yuv(d2, &e.cast().ok()?, space, None)?); } Some(v)
} }
// Windows says "the graphics cards changed" for much less than another card (seen 5 s after starting): the connection stays while the first card, the one a new connection would be made on, is still the one it is on
fn same_card(c: &Card) -> bool { (|| unsafe {
    let now: IDXGIFactory1 = CreateDXGIFactory1()?; let id = |a: IDXGIAdapter| a.GetDesc().map(|d| (d.AdapterLuid.LowPart, d.AdapterLuid.HighPart));
    let same = id(now.EnumAdapters(0)?)? == id(c.d3.cast::<IDXGIDevice>()?.GetAdapter()?)?; if same { *c.cards.borrow_mut() = now; } windows::core::Result::Ok(same)
})().unwrap_or(false) }
// Graphics memory nothing uses any more, back to Windows: once a minute, with nothing moving (about 5 ms; the next frame makes its small buffers again)
pub fn give_back() {
    BLURS.with(|b| b.borrow_mut().clear());
    let Some(c) = CARD.with(|c| c.borrow().clone()) else { return };
    if !unsafe { c.cards.borrow().IsCurrent() }.as_bool() && !same_card(&c) { remake(); return; } // (the graphics cards changed, as after a driver update: every window's next frame moves to a new connection, or one made meanwhile on the processor would stay)
    unsafe { c.d2.ClearResources(0); if let Ok(d) = c.d3.cast::<IDXGIDevice3>() { d.Trim(); } }
}
// ...and within seconds: only what no frame has used for 3 (a crossfade's old frame, 8 MB for a 1920x1080 screen; a shut menu's surface); the frames after it may make some working buffers again (they took about 1 ms, one just after starting 9). The call itself: about 1 ms, up to 8 the time something goes; without Trim nothing really does
pub fn give_back_old() { if let Some(c) = CARD.with(|c| c.borrow().clone()) { unsafe { c.d2.ClearResources(3000); if let Ok(d) = c.d3.cast::<IDXGIDevice3>() { d.Trim(); } } } }
// (made at once, not with the next frame: a video starting before that would be opened on the old one first)
pub fn remake() { CARD.with(|c| *c.borrow_mut() = None); card(); }
// (a test: whether calls on our connection wait for each other, `warm_video`)
#[cfg(test)] pub fn locked() -> bool { unsafe { card().unwrap().d3.cast::<ID3D11Multithread>().unwrap().GetMultithreadProtected().as_bool() } }
// how much of the graphics card's own memory this program holds now, in MB
pub fn used() -> f64 { (|| unsafe { let c = CARD.with(|c| c.borrow().clone())?; let mut i = DXGI_QUERY_VIDEO_MEMORY_INFO::default(); c.d3.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?.cast::<IDXGIAdapter3>().ok()?.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut i).ok()?; Some(i.CurrentUsage as f64 / 1048576.0) })().unwrap_or(0.0) }
// One window's drawing surface, at its monitor's scale (scale 1.25 = 120 dpi). Drawn on through `rt`; `end` shows the frame.
#[derive(Clone)] pub struct Surface(Rc<Screen>);
struct Screen { rt: ID2D1RenderTarget, dc: ID2D1DeviceContext, chain: Option<IDXGISwapChain1>, scale: f32, hwnd: isize, asked: Cell<bool>, size: Cell<(u32, u32)>, resting: Cell<bool>, seen: Cell<bool> }
impl Drop for Screen { fn drop(&mut self) { let at = self.rt.as_raw() as usize; drop_blurs(at); let _ = SHADE.try_with(|s| s.borrow_mut().take_if(|s| s.0.0 == at)); let _ = CHAINS.try_with(|c| c.borrow_mut().retain(|c| c.0 != at)); let _ = AWAY.try_with(|a| a.borrow_mut().retain(|a| a.0 != at)); unsafe { self.dc.SetTarget(None); } } }
impl Screen { unsafe fn aim(&self, w: u32, h: u32) -> windows::core::Result<()> { // (draws into the frame to be shown; w, h: a see-through one's size)
    let frame: IDXGISurface = if let Some(c) = &self.chain { c.GetBuffer(0)? } else {
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, CPUAccessFlags: 0, MiscFlags: D3D11_RESOURCE_MISC_GDI_COMPATIBLE.0 as u32 };
        let mut t = None; card().ok_or(windows::core::Error::from_hresult(DXGI_ERROR_DEVICE_REMOVED))?.d3.CreateTexture2D(&desc, None, Some(&mut t))?; t.unwrap().cast()? };
    let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0 * self.scale, dpiY: 96.0 * self.scale, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) };
    self.dc.SetTarget(&self.dc.CreateBitmapFromDxgiSurface(&frame, Some(&props))?); Ok(())
} }
impl Surface {
    pub fn rt(&self) -> ID2D1RenderTarget { self.0.rt.clone() }
    // the window is covered or off, so nobody would see a frame (DXGI_STATUS_OCCLUDED). Never the first time it is asked: a new surface has nothing to show yet, and gets its first frame
    pub fn covered(&self) -> bool { let c = self.0.asked.replace(true) && unsafe { match &self.0.chain { Some(c) => c.Present(0, DXGI_PRESENT_TEST).0 == 0x087A0001, None => crate::IsWindowVisible(self.0.hwnd) == 0 } }; if c { drop_blurs(self.0.rt.as_raw() as usize); } c }
    pub fn see_through(&self) -> bool { self.0.chain.is_none() }
    pub fn resize(&self, w: u32, h: u32) { self.0.size.set((w, h)); self.0.resting.set(false); self.buffer(w, h); }
    fn buffer(&self, w: u32, h: u32) { drop_blurs(self.0.rt.as_raw() as usize); AWAY.with(|a| for a in a.borrow_mut().iter_mut().filter(|a| a.0 == self.0.rt.as_raw() as usize) { a.2 = None; }); unsafe { self.0.dc.SetTarget(None); if self.0.chain.as_ref().map_or(Ok(()), |c| c.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))).and_then(|_| self.0.aim(w, h)).is_err() { let at = self.0.rt.as_raw() as usize; CHAINS.with(|c| for c in c.borrow_mut().iter_mut().filter(|c| c.0 == at) { c.3 = std::ptr::null(); }); } } } // (failed: the next `end` says it is lost)
    // Nobody sees this window: its frame's memory goes back (8 MB for a 1920x1080 screen); Windows keeps showing the last frame by itself. `wake` before drawing: true = it had rested, so there is no last frame to fade from and all of it is drawn
    pub fn rest(&self) { self.0.seen.set(false); if !self.0.resting.replace(true) { self.buffer(8, 8); } }
    // The same for a window on screen that stands still: Windows shows the picture from its own copy of the window, so the frame here is one too many. Its memory really goes with Trim only; a crossfade in the next frame reads that copy (last_frame)
    pub fn rest_seen(&self) { if !self.0.resting.get() { self.rest(); self.0.seen.set(true); if let Some(d) = CARD.with(|c| c.borrow().as_ref().and_then(|c| c.d3.cast::<IDXGIDevice3>().ok())) { unsafe { d.Trim(); } } } }
    pub fn resting(&self) -> bool { self.0.resting.get() }
    pub fn wake(&self) -> bool { let (was, seen) = (self.0.resting.replace(false), self.0.seen.replace(false)); if was { let (w, h) = self.0.size.get(); self.buffer(w, h); if seen { AWAY.with(|a| a.borrow_mut().push((self.0.rt.as_raw() as usize, self.0.hwnd, None))); } } was && !seen }
}
thread_local! { static AWAY: RefCell<Vec<(usize, isize, Option<(u64, std::time::Instant)>)>> = const { RefCell::new(vec![]) }; } // (surfaces, and their windows, whose last frame is only in Windows' own copy until their next one is drawn, `end`: woken after rest_seen, or worked in for another window, `spare`; then maybe: which finished background was left in it, and when, `hand`)
pub fn away(rt: &ID2D1RenderTarget) -> bool { AWAY.with(|a| a.borrow().iter().any(|a| a.0 == rt.as_raw() as usize)) }
pub fn surface(hwnd: isize, w_px: u32, h_px: u32, scale: f32) -> Option<Surface> { surface_of(hwnd, w_px, h_px, scale, false) }
// clear: a window that shows what is behind it wherever nothing is drawn, and lets clicks through there (the taskbar that hides). It must be "layered" (windows.rs `layered`); every frame starts empty (Clear)
pub fn surface_of(hwnd: isize, w_px: u32, h_px: u32, scale: f32, clear: bool) -> Option<Surface> {
    let c = card()?; let at = hwnd;
    (|| unsafe {
        let chain = if clear { None } else { let dev: IDXGIDevice = c.d3.cast()?; let f: IDXGIFactory2 = dev.GetAdapter()?.GetParent()?; let hwnd = HWND(hwnd as _);
        // one buffer, kept after it is shown (SEQUENTIAL): so a change can crossfade from it (last_frame, anim.rs Fade)
        let desc = DXGI_SWAP_CHAIN_DESC1 { Width: w_px, Height: h_px, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT | DXGI_USAGE_SHADER_INPUT, BufferCount: 1, SwapEffect: DXGI_SWAP_EFFECT_SEQUENTIAL, Scaling: DXGI_SCALING_STRETCH, ..Default::default() };
        let chain = f.CreateSwapChainForHwnd(&dev, hwnd, &desc, None, None)?; f.MakeWindowAssociation(hwnd, DXGI_MWA_NO_WINDOW_CHANGES | DXGI_MWA_NO_ALT_ENTER)?; Some(chain) }; // (Alt+Enter must not make it full screen)
        let dc = c.d2.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?; dc.SetDpi(96.0 * scale, 96.0 * scale);
        let s = Screen { rt: dc.cast()?, dc, chain, scale, hwnd: at, asked: Cell::new(false), size: Cell::new((w_px, h_px)), resting: Cell::new(false), seen: Cell::new(false) }; s.aim(w_px, h_px)?; CHAINS.with(|l| l.borrow_mut().push((s.rt.as_raw() as usize, s.chain.clone(), at, Rc::as_ptr(&c))));
        windows::core::Result::Ok(Surface(Rc::new(s)))
    })().ok()
}
// EndDraw, and the frame shown at once, not at the screen's next refresh (hover feels a frame quicker). False only when the surface is truly lost
// (D2DERR_RECREATE_TARGET, or the card reset or gone): any other error keeps it (a rebuild every frame would never end)
pub fn end(rt: &ID2D1RenderTarget) -> bool {
    AWAY.with(|a| a.borrow_mut().retain(|a| a.0 != rt.as_raw() as usize)); BLURS.with(|b| b.borrow_mut().retain_mut(|b| b.key.0 != rt.as_raw() as usize || std::mem::take(&mut b.used))); // (a blur this frame did without: another look or size now)
    let done = unsafe { rt.EndDraw(None, None) }; if done.as_ref().is_err_and(|e| e.code().0 as u32 == 0x8899000C) { return false; }
    let Some((_, chain, hwnd, on)) = CHAINS.with(|c| c.borrow().iter().find(|c| c.0 == rt.as_raw() as usize).cloned()) else { return true }; // (a picture in memory)
    let same = || CARD.with(|c| c.borrow().as_ref().is_some_and(|c| Rc::as_ptr(c) == on));
    let Some(chain) = chain else { if done.is_ok() { let _ = unsafe { hand_over(rt, hwnd) }; } return same() && CARD.with(|c| c.borrow().as_ref().is_some_and(|c| unsafe { c.d3.GetDeviceRemovedReason() }.is_ok())) };
    let r = unsafe { chain.Present(0, if done.is_ok() { DXGI_PRESENT(0) } else { DXGI_PRESENT_TEST }) }; // (a frame that went wrong is not shown: the one before it stays)
    r != DXGI_ERROR_DEVICE_REMOVED && r != DXGI_ERROR_DEVICE_RESET && same()
}
// Room for a copy of a w x h part of `rt`'s frame while it is worked on, at no cost: the frame of another window of ours just as big (the other screen's: 8 MB at 1920x1080; in a bigger one the card rounds where it looks a little otherwise, off by up to 3 of 255). Windows shows each window from a copy of its own, so between two of its drawings its frame is free.
// Let go of it before the frame ends. None: no such window, or it rests; and never for something as small as a taskbar, which would only make that window's next crossfade fetch its old frame from Windows (`last_frame`)
pub fn spare(rt: &ID2D1RenderTarget, w: u32, h: u32) -> Option<ID2D1Bitmap> { room(rt, w, h, None) }
// (to read from and to draw into)
unsafe fn as_room(dc: &ID2D1DeviceContext, frame: &IDXGISurface) -> Option<ID2D1Bitmap> { let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: dc.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, colorContext: std::mem::ManuallyDrop::new(None) }; dc.CreateBitmapFromDxgiSurface(frame, Some(&props)).ok()?.cast().ok() }
// The frame `rt` is drawing, as a picture to read: only while something else is drawn into (nascii.rs). None: not a window's frame
pub fn own_frame(rt: &ID2D1RenderTarget) -> Option<ID2D1Bitmap> { let chain = CHAINS.with(|c| c.borrow().iter().find(|c| c.0 == rt.as_raw() as usize).and_then(|c| c.1.clone()))?; unsafe { as_room(&rt.cast().ok()?, &chain.GetBuffer(0).ok()?) } }
fn room(rt: &ID2D1RenderTarget, w: u32, h: u32, what: Option<u64>) -> Option<ID2D1Bitmap> {
    if w * h < 1 << 19 { return None; } let at = rt.as_raw() as usize; let dc = rt.cast::<ID2D1DeviceContext>().ok()?;
    let (b, x) = CHAINS.with(|c| { let c = c.borrow(); let on = c.iter().find(|c| c.0 == at)?.3; c.iter().filter(|c| c.0 != at && c.3 == on).find_map(|c| unsafe {
        let frame: IDXGISurface = c.1.as_ref()?.GetBuffer(0).ok()?; let d = frame.GetDesc().ok()?; if (d.Width, d.Height) != (w, h) { return None; }
        Some((as_room(&dc, &frame)?, (c.0, c.2))) }) })?;
    AWAY.with(|a| { let mut a = a.borrow_mut(); a.retain(|a| a.0 != x.0); a.push((x.0, x.1, what.map(|w| (w, std::time::Instant::now())))); }); Some(b)
}
// The background `rt` has finished, put in the other window's frame for it to go on from (`what`: what it is, as a number), and is it there for this one? Only one put there this very moment: a new video frame has both windows drawn one right after the other
pub fn hand(rt: &ID2D1RenderTarget, what: u64) { let z = unsafe { rt.GetPixelSize() }; if let Some(b) = room(rt, z.width, z.height, Some(what)) { unsafe { let _ = rt.Flush(None, None); if b.CopyFromRenderTarget(None, rt, None).is_err() { AWAY.with(|a| for a in a.borrow_mut().iter_mut() { a.2 = None; }); } } } } // (only with no clip or layer pushed)
pub fn handed(rt: &ID2D1RenderTarget, what: u64) -> bool { AWAY.with(|a| a.borrow().iter().any(|a| a.0 == rt.as_raw() as usize && a.2.is_some_and(|w| w.0 == what && w.1.elapsed().as_millis() < 10))) }
// A see-through window's frame, given to Windows with how solid each of its pixels is. (Costs a copy of the frame from the graphics card, so only for a window as small as a taskbar and not drawn all the time)
unsafe fn hand_over(rt: &ID2D1RenderTarget, hwnd: isize) -> windows::core::Result<()> {
    use windows::Win32::{Foundation::{COLORREF, POINT, SIZE}, Graphics::Gdi::*, UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA}};
    let frame: IDXGISurface1 = rt.cast::<ID2D1DeviceContext>()?.GetTarget()?.cast::<ID2D1Bitmap1>()?.GetSurface()?.cast()?; let z = rt.GetPixelSize();
    let from = frame.GetDC(false)?;
    let done = UpdateLayeredWindow(HWND(hwnd as _), None, None, Some(&SIZE { cx: z.width as i32, cy: z.height as i32 }), Some(from), Some(&POINT::default()), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 }), ULW_ALPHA);
    frame.ReleaseDC(None)?; done
}
// what Windows shows of a window now, from its own copy of it (also where other windows cover it), copied on the graphics card (about 1 ms at 1920x1080; through memory it was 5 to 10)
unsafe fn window_picture(dc: &ID2D1DeviceContext, hwnd: isize, size: D2D_SIZE_U, scale: f32) -> Option<ID2D1Bitmap> {
    use windows::Win32::Graphics::Gdi::*;
    let desc = D3D11_TEXTURE2D_DESC { Width: size.width, Height: size.height, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, CPUAccessFlags: 0, MiscFlags: D3D11_RESOURCE_MISC_GDI_COMPATIBLE.0 as u32 };
    let mut t = None; card()?.d3.CreateTexture2D(&desc, None, Some(&mut t)).ok()?; let pic: IDXGISurface1 = t?.cast().ok()?; let to = pic.GetDC(true).ok()?;
    let from = GetDC(Some(HWND(hwnd as _))); let ok = BitBlt(to, 0, 0, size.width as i32, size.height as i32, Some(from), 0, 0, SRCCOPY).is_ok(); ReleaseDC(Some(HWND(hwnd as _)), from); pic.ReleaseDC(None).ok()?; if !ok { return None; }
    let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0 * scale, dpiY: 96.0 * scale, bitmapOptions: D2D1_BITMAP_OPTIONS_NONE, colorContext: std::mem::ManuallyDrop::new(None) };
    dc.CreateBitmapFromDxgiSurface(&pic, Some(&props)).ok()?.cast().ok()
}
// What the surface shows now, as a picture: the frame before the one about to be drawn (asked right after BeginDraw).
pub fn last_frame(rt: &ID2D1RenderTarget) -> Option<ID2D1Bitmap> {
    unsafe {
        if let Some(hwnd) = AWAY.with(|a| a.borrow().iter().find(|a| a.0 == rt.as_raw() as usize).map(|a| a.1)) { return window_picture(&rt.cast().ok()?, hwnd, rt.GetPixelSize(), scale_of(rt)); }
        let (k, size) = (scale_of(rt), rt.GetPixelSize());
        let props = D2D1_BITMAP_PROPERTIES { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0 * k, dpiY: 96.0 * k };
        let copy = rt.CreateBitmap(size, None, 0, &props).ok()?;
        copy.CopyFromRenderTarget(None, rt, None).ok()?;
        Some(copy)
    }
}
// A drawing surface that is a picture in memory (for the snapshot check), and saving such a picture as a PNG file.
pub fn offscreen(w_px: u32, h_px: u32, scale: f32) -> Option<(IWICBitmap, ID2D1RenderTarget)> { with(|g| offscreen_on(g, &g.d2d, w_px, h_px, scale)) }
// ...for words only, and nothing of it left after: Direct2D keeps the graphics card it plays in memory for this (WARP) as long as the factory it was made with, about 2 MB, so this one has its own
pub fn offscreen_once(w_px: u32, h_px: u32) -> Option<(IWICBitmap, ID2D1RenderTarget)> { with(|g| offscreen_on(g, &unsafe { D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.ok()?, w_px, h_px, 1.0)) }
fn offscreen_on(g: &Gfx, d2d: &ID2D1Factory, w_px: u32, h_px: u32, scale: f32) -> Option<(IWICBitmap, ID2D1RenderTarget)> {
    unsafe {
        let bmp = g.wic.CreateBitmap(w_px, h_px, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).ok()?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0 * scale, dpiY: 96.0 * scale, usage: D2D1_RENDER_TARGET_USAGE_NONE, minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt = d2d.CreateWicBitmapRenderTarget(&bmp, &props).ok()?;
        Some((bmp, rt))
    }
}
pub fn save_png(bmp: &IWICBitmap, file: &str) -> bool {
    with(|g| unsafe {
        let go = || -> windows::core::Result<()> {
            let stream = g.wic.CreateStream()?;
            stream.InitializeFromFilename(PCWSTR(wide(file).as_ptr()), 0x4000_0000)?; // write
            let enc = g.wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.unwrap();
            frame.Initialize(None)?;
            frame.WriteSource(bmp, std::ptr::null())?;
            frame.Commit()?;
            enc.Commit()
        };
        go().is_ok()
    })
}
// A picture made smaller (no wider than max_w) and saved fresh as a JPEG in `file` (a theme's screenshot: Export)
pub fn save_small_jpeg(bytes: &[u8], max_w: u32, file: &str) -> bool {
    let Some((w, h)) = size_of(bytes) else { return false };
    let k = (max_w as f32 / w as f32).min(1.0);
    let Some(p) = decode(bytes, Some((((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1))), None) else { return false };
    with(|g| unsafe {
        let go = || -> windows::core::Result<()> {
            let src = g.wic.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppPBGRA, p.w * 4, &p.px)?;
            let conv = g.wic.CreateFormatConverter()?;
            conv.Initialize(&src, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let stream = g.wic.CreateStream()?;
            stream.InitializeFromFilename(PCWSTR(wide(file).as_ptr()), 0x4000_0000)?; // write
            let enc = g.wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
            enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.unwrap();
            frame.Initialize(None)?;
            frame.WriteSource(&conv, std::ptr::null())?;
            frame.Commit()?;
            enc.Commit()
        };
        go().is_ok()
    })
}
pub fn brush(rt: &ID2D1RenderTarget, c: D2D1_COLOR_F) -> Option<ID2D1SolidColorBrush> { unsafe { rt.CreateSolidColorBrush(&c, None).ok() } }
pub fn fill(rt: &ID2D1RenderTarget, r: D2D_RECT_F, radius: f32, c: D2D1_COLOR_F) {
    if c.a <= 0.0 { return; }
    let Some(b) = brush(rt, c) else { return };
    unsafe { if radius > 0.0 { rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &b); } else { rt.FillRectangle(&r, &b); } }
}
// A 1px border drawn inside the box, as CSS draws one (box-sizing: border-box).
pub fn border(rt: &ID2D1RenderTarget, r: D2D_RECT_F, radius: f32, c: D2D1_COLOR_F) {
    if c.a <= 0.0 { return; }
    let Some(b) = brush(rt, c) else { return };
    let inner = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
    unsafe { rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: inner, radiusX: (radius - 0.5).max(0.0), radiusY: (radius - 0.5).max(0.0) }, &b, 1.0, None); }
}
// CSS radial-gradient(rx ry at cx cy, color 0, transparent end): an ellipse fading to nothing at `end` (0..1) of its radius.
pub fn radial(rt: &ID2D1RenderTarget, area: D2D_RECT_F, cx: f32, cy: f32, rx: f32, ry: f32, c: D2D1_COLOR_F, end: f32) {
    unsafe {
        let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: c }, D2D1_GRADIENT_STOP { position: end, color: D2D1_COLOR_F { a: 0.0, ..c } }];
        let Ok(coll) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: v2(cx, cy), gradientOriginOffset: v2(0.0, 0.0), radiusX: rx, radiusY: ry };
        // past `end` of the radius the brush is clear: fill only where `area` meets the ellipse's box (same pixels, less to fill)
        let (ex, ey) = (rx.abs() * end.max(0.0), ry.abs() * end.max(0.0));
        let a = D2D_RECT_F { left: area.left.max(cx - ex), top: area.top.max(cy - ey), right: area.right.min(cx + ex), bottom: area.bottom.min(cy + ey) };
        if a.right <= a.left || a.bottom <= a.top { return; }
        if let Ok(b) = rt.CreateRadialGradientBrush(&props, None, &coll) { rt.FillRectangle(&a, &b); }
    }
}
// A dashed outline `width` thick just inside a rounded box (CSS border: dashed): dashes 3 widths long, 2 apart.
pub fn dashed(rt: &ID2D1RenderTarget, r: D2D_RECT_F, radius: f32, width: f32, c: D2D1_COLOR_F) {
    let Some(b) = brush(rt, c) else { return };
    with(|g| unsafe {
        let cached = DASH.with(|d| d.borrow().clone());   // made once, like STROKE
        let Some(ss) = cached.or_else(|| {
            let props = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_FLAT, endCap: D2D1_CAP_STYLE_FLAT, dashCap: D2D1_CAP_STYLE_FLAT, lineJoin: D2D1_LINE_JOIN_MITER,
                miterLimit: 10.0, dashStyle: D2D1_DASH_STYLE_CUSTOM, dashOffset: 0.0 };
            let st = g.d2d.CreateStrokeStyle(&props, Some(&[3.0, 2.0])).ok(); DASH.with(|d| *d.borrow_mut() = st.clone()); st }) else { return };
        let h = width / 2.0;
        let rr = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: r.left + h, top: r.top + h, right: r.right - h, bottom: r.bottom - h }, radiusX: (radius - h).max(0.0), radiusY: (radius - h).max(0.0) };
        rt.DrawRoundedRectangle(&rr, &b, width, &ss);
    })
}
// A border `w` thick just inside a rounded box (border() is the 1px one).
pub fn ring_box(rt: &ID2D1RenderTarget, r: D2D_RECT_F, radius: f32, w: f32, c: D2D1_COLOR_F) {
    let Some(b) = brush(rt, c) else { return };
    let h = w / 2.0;
    let inner = D2D_RECT_F { left: r.left + h, top: r.top + h, right: r.right - h, bottom: r.bottom - h };
    unsafe { rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: inner, radiusX: (radius - h).max(0.0), radiusY: (radius - h).max(0.0) }, &b, w, None); }
}
// A box with its own radius at each corner (top-left, top-right, bottom-right, bottom-left), as a shape.
pub fn corners_geo(r: D2D_RECT_F, c: [f32; 4]) -> Option<ID2D1PathGeometry> {
    with(|g| unsafe {
        let geo = g.d2d.CreatePathGeometry().ok()?;
        let s = geo.Open().ok()?;
        let [tl, tr, br, bl] = c.map(|v| v.max(0.0).min((r.right - r.left) / 2.0).min((r.bottom - r.top) / 2.0));
        let arc = |to: Vector2, rr: f32| s.AddArc(&D2D1_ARC_SEGMENT { point: to, size: D2D_SIZE_F { width: rr, height: rr }, rotationAngle: 0.0, sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: D2D1_ARC_SIZE_SMALL });
        s.BeginFigure(v2(r.left + tl, r.top), D2D1_FIGURE_BEGIN_FILLED);
        s.AddLine(v2(r.right - tr, r.top)); if tr > 0.0 { arc(v2(r.right, r.top + tr), tr); }
        s.AddLine(v2(r.right, r.bottom - br)); if br > 0.0 { arc(v2(r.right - br, r.bottom), br); }
        s.AddLine(v2(r.left + bl, r.bottom)); if bl > 0.0 { arc(v2(r.left, r.bottom - bl), bl); }
        s.AddLine(v2(r.left, r.top + tl)); if tl > 0.0 { arc(v2(r.left + tl, r.top), tl); }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close().ok()?;
        Some(geo)
    })
}
pub fn fill_corners(rt: &ID2D1RenderTarget, r: D2D_RECT_F, c: [f32; 4], col: D2D1_COLOR_F) {
    if c.iter().all(|v| *v == c[0]) { return fill(rt, r, c[0], col); }
    let (Some(geo), Some(b)) = (corners_geo(r, c), brush(rt, col)) else { return };
    unsafe { rt.FillGeometry(&geo, &b, None); }
}
// its 1px border, inside the box as CSS draws one
pub fn border_corners(rt: &ID2D1RenderTarget, r: D2D_RECT_F, c: [f32; 4], col: D2D1_COLOR_F) {
    let inner = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
    let (Some(geo), Some(b)) = (corners_geo(inner, c.map(|v| (v - 0.5).max(0.0))), brush(rt, col)) else { return };
    unsafe { rt.DrawGeometry(&geo, &b, 1.0, None); }
}
// The hollow corner where a panel meets an edge it grows out of: the corner of a square `r` wide at (x, y), going `dx`, `dy` (1 or -1) from there, less a quarter circle
pub fn fillet(rt: &ID2D1RenderTarget, x: f32, y: f32, r: f32, dx: f32, dy: f32, c: D2D1_COLOR_F) {
    let geo = with(|g| unsafe {
        let geo = g.d2d.CreatePathGeometry().ok()?; let s = geo.Open().ok()?;
        s.BeginFigure(v2(x, y), D2D1_FIGURE_BEGIN_FILLED); s.AddLine(v2(x + dx * r, y));
        s.AddArc(&D2D1_ARC_SEGMENT { point: v2(x, y + dy * r), size: D2D_SIZE_F { width: r, height: r }, rotationAngle: 0.0, sweepDirection: if dx * dy > 0.0 { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_CLOCKWISE }, arcSize: D2D1_ARC_SIZE_SMALL });
        s.EndFigure(D2D1_FIGURE_END_CLOSED); s.Close().ok()?; Some(geo) });
    if let (Some(geo), Some(b)) = (geo, brush(rt, c)) { unsafe { rt.FillGeometry(&geo, &b, None); } }
}
// where a page starts in its window (not 0, 0 with the taskbar at the top or left): Home and the backdrops set it while they draw; click areas are noted from there
thread_local! { pub static BASE: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) }; }
pub fn shift(rt: &ID2D1RenderTarget, dx: f32, dy: f32) { let b = BASE.get(); unsafe { rt.SetTransform(&Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: b.0 + dx, M32: b.1 + dy }) } }
// How bright what is drawn so far in `r` (a whole window) is, 1 = as it is. Brighter: the same picture added to itself (every colour times v), from a copy that is let go at once
pub fn light(rt: &ID2D1RenderTarget, r: D2D_RECT_F, v: f32) {
    if v < 1.0 { return fill(rt, r, 0.0, rgba(0, 0, 0, 1.0 - v)); }
    if v == 1.0 { return; }
    in_strips(rt, r, |dc, copy, at, part| unsafe {
        dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_ADD);
        rt.DrawBitmap(copy, Some(&D2D_RECT_F { left: at.X, top: at.Y, right: at.X + part.right, bottom: at.Y + part.bottom }), v - 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&part));
        dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER); Ok(())
    });
}
// `f` for each strip of what is drawn so far in `r`: a copy of it, where it goes and how much of the copy it is, all in pixels. All of it in one go where another window has room (`spare`), else a quarter of the screen at a time, not all of it (2 MB of graphics memory at 1920x1080, not 8)
fn in_strips(rt: &ID2D1RenderTarget, r: D2D_RECT_F, f: impl Fn(&ID2D1DeviceContext, &ID2D1Bitmap, Vector2, D2D_RECT_F) -> windows::core::Result<()>) {
    if r.right <= r.left || r.bottom <= r.top { return; }
    let _ = unsafe { (|| -> windows::core::Result<()> {
        let src = pixels(rt, D2D_RECT_F { right: r.right + 1.0, bottom: r.bottom + 1.0, ..r }); let (w, h) = (src.right.saturating_sub(src.left), src.bottom.saturating_sub(src.top)); if w == 0 || h == 0 { return Ok(()); } // (a pixel more, cut at the window's edge: rounding left the last row out)
        let dc: ID2D1DeviceContext = rt.cast()?; let room = spare(rt, w, h); let tall = if room.is_some() { h } else { h.div_ceil(4).max(256).min(h) }; let (unit, mut m) = (dc.GetUnitMode(), Matrix3x2::identity()); rt.GetTransform(&mut m);
        let copy = match room { Some(b) => b, None => rt.CreateBitmap(D2D_SIZE_U { width: w, height: tall }, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0, dpiY: 96.0 })? };
        rt.SetTransform(&Matrix3x2::identity()); dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
        let done = (src.top..src.bottom).step_by(tall as usize).try_for_each(|top| { let n = tall.min(src.bottom - top);
            rt.Flush(None, None)?; copy.CopyFromRenderTarget(None, rt, Some(&windows::Win32::Graphics::Direct2D::Common::D2D_RECT_U { top, bottom: top + n, ..src }))?; // (only with no clip or layer pushed)
            f(&dc, &copy, v2(src.left as f32, top as f32), rect(0.0, 0.0, w as f32, n as f32)) });
        dc.SetUnitMode(unit); rt.SetTransform(&m); done
    })() };
}
// How strong the colours of what is drawn so far in `r` (a whole window) are, 1 = as they are; greys and whites stay. From a copy, as `light`, whose brightness it does in the same go
pub fn vivid(rt: &ID2D1RenderTarget, r: D2D_RECT_F, v: f32, bright: f32) {
    if v == 1.0 { return light(rt, r, bright); }
    let (red, green, blue) = (0.213 * (1.0 - v), 0.715 * (1.0 - v), 0.072 * (1.0 - v));
    let m: [f32; 20] = [red + v, red, red, 0.0,  green, green + v, green, 0.0,  blue, blue, blue + v, 0.0,  0.0, 0.0, 0.0, 1.0 / bright,  0.0, 0.0, 0.0, 0.0].map(|n| n * bright); // (a row for each colour that goes in)
    in_strips(rt, r, |dc, copy, at, part| unsafe {
        let fx = dc.CreateEffect(&CLSID_D2D1ColorMatrix)?; fx.SetInput(0, copy, true);
        fx.SetValue(D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32, D2D1_PROPERTY_TYPE_MATRIX_5X4, std::slice::from_raw_parts(m.as_ptr() as *const u8, 80))?;
        fx.SetValue(D2D1_COLORMATRIX_PROP_CLAMP_OUTPUT.0 as u32, D2D1_PROPERTY_TYPE_BOOL, &1i32.to_ne_bytes())?;
        dc.DrawImage(&fx.GetOutput()?, Some(&at), Some(&part), D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_SOURCE_OVER); Ok(())
    });
}
// `r` in the surface's own pixels, cut at its edges
unsafe fn pixels(rt: &ID2D1RenderTarget, r: D2D_RECT_F) -> windows::Win32::Graphics::Direct2D::Common::D2D_RECT_U {
    let (k, full) = (scale_of(rt), rt.GetPixelSize());
    let mut m = Matrix3x2::identity(); rt.GetTransform(&mut m); // (only ever moved here, never zoomed)
    windows::Win32::Graphics::Direct2D::Common::D2D_RECT_U { left: ((r.left + m.M31) * k).max(0.0) as u32, top: ((r.top + m.M32) * k).max(0.0) as u32, right: (((r.right + m.M31) * k) as u32).min(full.width), bottom: (((r.bottom + m.M32) * k) as u32).min(full.height) }
}
// a copy of what is drawn so far in `r` (into `kept`, all of it written over, when that has the right size)
fn copied(rt: &ID2D1RenderTarget, r: D2D_RECT_F, kept: Option<ID2D1Bitmap>) -> Option<ID2D1Bitmap> {
    unsafe {
        if r.right <= r.left || r.bottom <= r.top { return None; }
        let (k, src) = (scale_of(rt), pixels(rt, r));
        let size = D2D_SIZE_U { width: src.right.saturating_sub(src.left).max(1), height: src.bottom.saturating_sub(src.top).max(1) };
        let props = D2D1_BITMAP_PROPERTIES { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0 * k, dpiY: 96.0 * k };
        let copy = match kept.filter(|c| c.GetPixelSize() == size) { Some(c) => c, None => rt.CreateBitmap(size, None, 0, &props).ok()? };
        if rt.Flush(None, None).is_err() || copy.CopyFromRenderTarget(None, rt, Some(&src)).is_err() { return None; } // (only with no clip or layer pushed)
        Some(copy)
    }
}
// backdrop-filter: blur(px) over `r`: what is drawn there so far, copied, shrunk (one pixel per blur radius) and
// stretched back smoothly, which reads as a soft blur. shortcut: a tent blur, not CSS's Gaussian; fine under the dark
// layer that always sits over it (the scan results, the setup), upgrade to the Gaussian blur effect if one shows bare.
pub fn backdrop_blur(rt: &ID2D1RenderTarget, r: D2D_RECT_F, blur: f32) { if let Some(b) = blurred(rt, r, blur) { unsafe { rt.DrawBitmap(&b, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None); } } }
// ...and in a box with round corners
pub fn backdrop_blur_round(rt: &ID2D1RenderTarget, r: D2D_RECT_F, blur: f32, radius: f32) { if let Some(b) = blurred(rt, r, blur) { draw_rounded(rt, &b, r, radius); } }
fn blurred(rt: &ID2D1RenderTarget, r: D2D_RECT_F, blur: f32) -> Option<ID2D1Bitmap> {
    unsafe {
        // halved again and again (each halving averages 2x2 pixels, so nothing is skipped) down to about one pixel per
        // blur radius, then stretched back
        let (fw, fh) = (r.right - r.left, r.bottom - r.top); let key = (rt.as_raw() as usize, [fw, fh, blur].map(f32::to_bits));
        let (copy, mut small) = BLURS.with(|b| { let mut b = b.borrow_mut(); b.iter().position(|b| b.key == key).map(|i| b.swap_remove(i)) }).map_or((None, vec![]), |b| (Some(b.copy), b.small));
        let copy = copied(rt, r, copy)?; let mut cur = copy.clone(); let mut n = 0;
        let (mut w, mut h) = (fw, fh);
        while w / 2.0 >= (fw / (blur.max(1.0) * 3.0)).max(1.0) && h >= 2.0 { // (CSS blur(r) spreads about 3r: one pixel per 3r)
            let (nw, nh) = ((w / 2.0).ceil().max(1.0), (h / 2.0).ceil().max(1.0));
            if n == small.len() { small.push(rt.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: nw, height: nh }), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE).ok()?); }
            let half = &small[n]; n += 1;
            half.BeginDraw(); half.Clear(None); // (its last row and column can be part of a pixel: the frame before would shine through there)
            half.DrawBitmap(&cur, Some(&D2D_RECT_F { left: 0.0, top: 0.0, right: nw, bottom: nh }), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            if half.EndDraw(None, None).is_err() { return None; }
            cur = half.GetBitmap().ok()?; w = nw; h = nh;
        }
        let z = copy.GetPixelSize(); // (a bar's, at most 2 MB: the setup's whole screen would hold 10 MB)
        if z.width * z.height <= 1 << 19 && CHAINS.with(|c| c.borrow().iter().any(|c| c.0 == key.0)) { BLURS.with(|b| b.borrow_mut().push(Blur { key, used: true, copy, small })); }
        Some(cur)
    }
}
// Draw `f` only outside the box `hole` (its corners' radii as above), within `area` (a CSS box-shadow shows around its
// box, never under it).
pub fn outside(rt: &ID2D1RenderTarget, area: D2D_RECT_F, hole: D2D_RECT_F, radii: [f32; 4], f: impl FnOnce()) {
    let hole_geo = corners_geo(hole, radii);
    let mask = with(|g| unsafe {
        let a = g.d2d.CreateRectangleGeometry(&area).ok()?;
        let b = hole_geo?;
        let p = g.d2d.CreatePathGeometry().ok()?;
        let sink = p.Open().ok()?;
        a.CombineWithGeometry(&b, D2D1_COMBINE_MODE_EXCLUDE, None, 0.25, &sink).ok()?;
        sink.Close().ok()?;
        Some(p)
    });
    unsafe {
        let (Some(mask), Ok(l)) = (mask, rt.CreateLayer(None)) else { f(); return };
        let p = D2D1_LAYER_PARAMETERS { contentBounds: area, geometricMask: std::mem::ManuallyDrop::new(mask.cast::<ID2D1Geometry>().ok()), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(), opacity: 1.0, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS_NONE };
        rt.PushLayer(&p, &l);
        f();
        rt.PopLayer();
        drop(std::mem::ManuallyDrop::into_inner(p.geometricMask));
    }
}
// A top-to-bottom gradient in a rounded box, from `top` at `from` (0..1 down the box) to `bottom` at its foot.
pub fn linear(rt: &ID2D1RenderTarget, r: D2D_RECT_F, radius: f32, top: D2D1_COLOR_F, bottom: D2D1_COLOR_F, from: f32) {
    unsafe {
        let stops = [D2D1_GRADIENT_STOP { position: from, color: top }, D2D1_GRADIENT_STOP { position: 1.0, color: bottom }];
        let Ok(coll) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(r.left, r.top), endPoint: v2(r.left, r.bottom) };
        if let Ok(b) = rt.CreateLinearGradientBrush(&props, None, &coll) { rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &b); }
    }
}

thread_local! { static SHADE: RefCell<Option<((usize, [u32; 5]), ID2D1LinearGradientBrush)>> = const { RefCell::new(None) }; }
// A left-to-right gradient: clear at the left edge, all of `c` from `at` (0..1 along the box) on.
pub fn shade_right(rt: &ID2D1RenderTarget, r: D2D_RECT_F, c: D2D1_COLOR_F, at: f32) {
    unsafe {
        // (kept from frame to frame: making one costs more than drawing with it; let go with its surface, `Drop for Screen`)
        let key = (rt.as_raw() as usize, [c.r, c.g, c.b, c.a, at].map(f32::to_bits));
        let b = SHADE.with(|s| s.borrow().as_ref().filter(|s| s.0 == key).map(|s| s.1.clone())).or_else(|| {
            let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: D2D1_COLOR_F { a: 0.0, ..c } }, D2D1_GRADIENT_STOP { position: at, color: c }];
            let coll = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            let b = rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default(), None, &coll).ok()?;
            SHADE.with(|s| *s.borrow_mut() = Some((key, b.clone()))); Some(b) });
        if let Some(b) = b { b.SetStartPoint(v2(r.left, r.top)); b.SetEndPoint(v2(r.right, r.top)); rt.FillRectangle(&r, &b); }
    }
}

// ---- pictures ----
// Pixels ready for Direct2D: premultiplied BGRA, top row first.
#[derive(Clone)]
pub struct Px { pub w: u32, pub h: u32, pub px: Vec<u8> }
// An app icon in white alone (the taskbar's Glass look): its light parts show and its dark ones let the glass through, so a white sign on a coloured
// tile becomes the sign. One of a single shade stays whole.
pub fn whitened(p: &mut Px) {
    let light = |c: &[u8]| (0.114 * c[0] as f32 + 0.587 * c[1] as f32 + 0.299 * c[2] as f32) / c[3].max(1) as f32; // (premultiplied: over its own alpha)
    let mut all: Vec<f32> = p.px.chunks_exact(4).filter(|c| c[3] > 128).map(|c| light(c)).collect();
    if all.is_empty() { return; }
    all.sort_by(|a, b| a.total_cmp(b));
    let (lo, hi) = (all[all.len() / 20], all[all.len() - 1 - all.len() / 20]);
    for c in p.px.chunks_exact_mut(4) {
        let t = if hi - lo < 0.12 { 1.0 } else { ((light(c) - lo) / (hi - lo)).clamp(0.0, 1.0).powf(0.7) };
        c.fill((c[3] as f32 * (0.1 + 0.9 * t)).round() as u8);
    }
}
#[test]
fn a_white_sign_on_a_coloured_tile_stays_and_the_tile_goes() {
    let (tile, sign) = ([242u8, 101, 88, 255], [255u8, 255, 255, 255]);
    let mut p = Px { w: 10, h: 1, px: [tile, tile, tile, tile, tile, tile, sign, sign, sign, [0; 4]].concat() };
    whitened(&mut p);
    assert!(p.px[3] < 40 && p.px[27] == 255 && p.px[24] == 255 && p.px[39] == 0);
    let mut flat = Px { w: 2, h: 1, px: [tile, tile].concat() }; whitened(&mut flat); assert!(flat.px.iter().all(|b| *b == 255));
}
// How a photo is to be turned to stand upright: a phone saves it lying down with a note in the JPEG (Exif orientation 2 to 8)
unsafe fn turned(frame: &IWICBitmapFrameDecode) -> WICBitmapTransformOptions {
    let (h, v) = (WICBitmapTransformFlipHorizontal.0, WICBitmapTransformRotate180.0);
    WICBitmapTransformOptions(match frame.GetMetadataQueryReader().map_or(0, |q| crate::nwall::meta(&q, "/app1/ifd/{ushort=274}")) {
        2 => h, 3 => v, 4 => WICBitmapTransformFlipVertical.0, 5 => WICBitmapTransformRotate270.0 | h, 6 => WICBitmapTransformRotate90.0, 7 => WICBitmapTransformRotate90.0 | h, 8 => WICBitmapTransformRotate270.0, _ => 0 })
}
// ...and the picture turned so (from memory: turned straight from the file, each row would unpack the JPEG again)
unsafe fn upright(g: &Gfx, frame: IWICBitmapFrameDecode) -> Option<IWICBitmapSource> {
    let t = turned(&frame);
    if t == WICBitmapTransformRotate0 { return frame.cast().ok(); }
    let all = g.wic.CreateBitmapFromSource(&frame, WICBitmapCacheOnLoad).ok()?;
    let r = g.wic.CreateBitmapFlipRotator().ok()?; r.Initialize(&all, t).ok()?; r.cast().ok()
}
// A picture filling exactly w x h pixels, cropped from its middle (CSS background: center/cover).
pub fn decode_cover(bytes: &[u8], w: u32, h: u32) -> Option<Px> { all_of(&cover_source(bytes, w, h)?, w, h) }
fn all_of(src: &IWICFormatConverter, w: u32, h: u32) -> Option<Px> { let mut px = vec![0u8; (w * h * 4) as usize]; unsafe { src.CopyPixels(std::ptr::null(), w * 4, &mut px) }.ok()?; Some(Px { w, h, px }) }
// (reads `bytes` as its pixels are asked for: not to be kept longer than those)
fn cover_source(bytes: &[u8], w: u32, h: u32) -> Option<IWICFormatConverter> {
    let (iw, ih) = size_of(bytes)?;
    let s = (w as f32 / iw as f32).max(h as f32 / ih as f32);
    let (cw, ch) = (((w as f32 / s).round() as u32).clamp(1, iw), ((h as f32 / s).round() as u32).clamp(1, ih));
    with(|g| unsafe {
        let stream = g.wic.CreateStream().ok()?; stream.InitializeFromMemory(bytes).ok()?;
        let frame = g.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let frame = upright(g, frame)?;
        let clip = g.wic.CreateBitmapClipper().ok()?;
        clip.Initialize(&frame, &WICRect { X: ((iw - cw) / 2) as i32, Y: ((ih - ch) / 2) as i32, Width: cw as i32, Height: ch as i32 }).ok()?;
        let sc = g.wic.CreateBitmapScaler().ok()?;
        sc.Initialize(&clip, w, h, WICBitmapInterpolationModeHighQualityCubic).ok()?;
        let conv = g.wic.CreateFormatConverter().ok()?;
        conv.Initialize(&sc, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut).ok()?;
        Some(conv)
    })
}
// A picture as big as the screen, unpacked a strip at a time, never whole (8 MB at 1920x1080): filling w x h as `decode_cover`, or made that size as `decode`; the same pixels as theirs. `each`: a strip's first row, its pixels
pub fn strips(bytes: &[u8], cover: bool, w: u32, h: u32, mut each: impl FnMut(u32, &[u8]) -> Option<()>) -> Option<()> {
    let src = if cover { cover_source(bytes, w, h)? } else { source(bytes, Some((w, h)), None, WICBitmapInterpolationModeHighQualityCubic)?.0 }; let mut px = vec![0u8; (w * STRIP.min(h) * 4) as usize];
    for y in (0..h).step_by(STRIP as usize) { let n = STRIP.min(h - y); let px = &mut px[..(w * n * 4) as usize]; unsafe { src.CopyPixels(&WICRect { X: 0, Y: y as i32, Width: w as i32, Height: n as i32 }, w * 4, px) }.ok()?; each(y, px)?; }
    Some(())
}
const STRIP: u32 = 64;
// ...straight into a bitmap
pub fn bitmap_in_strips(rt: &ID2D1RenderTarget, bytes: &[u8], cover: bool, w: u32, h: u32, scale: f32, mut each: impl FnMut(u32, &[u8])) -> Option<ID2D1Bitmap> {
    let b = empty(rt, w, h, scale)?; strips(bytes, cover, w, h, |y, px| { each(y, px); send(&b, w, y, px) })?; Some(b)
}
fn empty(rt: &ID2D1RenderTarget, w: u32, h: u32, scale: f32) -> Option<ID2D1Bitmap> { unsafe { rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &like(scale)) }.ok() }
fn like(scale: f32) -> D2D1_BITMAP_PROPERTIES { D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0 * scale, dpiY: 96.0 * scale } }
// A strip on its way to the graphics card at once (Flush): what waits there is held in memory by the graphics driver, all 8 MB of a picture sent in one go
fn send(b: &ID2D1Bitmap, w: u32, y: u32, px: &[u8]) -> Option<()> { send_by(b, w, y, px, 4) }
// ...of `n` bytes a pixel
pub fn send_by(b: &ID2D1Bitmap, w: u32, y: u32, px: &[u8], n: u32) -> Option<()> { unsafe {
    b.CopyFromMemory(Some(&D2D_RECT_U { left: 0, top: y, right: w, bottom: y + px.len() as u32 / (w * n) }), px.as_ptr() as _, w * n).ok()?; send_off(); Some(())
} }
pub fn decode(bytes: &[u8], fit: Option<(u32, u32)>, rows: Option<(u32, u32)>) -> Option<Px> { decode_by(bytes, fit, rows, WICBitmapInterpolationModeHighQualityCubic) }
fn decode_by(bytes: &[u8], fit: Option<(u32, u32)>, rows: Option<(u32, u32)>, how: WICBitmapInterpolationMode) -> Option<Px> {
    let (src, w, h) = source(bytes, fit, rows, how)?; all_of(&src, w, h)
}
fn source(bytes: &[u8], fit: Option<(u32, u32)>, rows: Option<(u32, u32)>, how: WICBitmapInterpolationMode) -> Option<(IWICFormatConverter, u32, u32)> {
    if bytes.is_empty() { return None; }
    with(|g| unsafe {
        let stream = g.wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let dec = g.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let mut src = upright(g, frame)?;
        let (mut w, mut h) = (0u32, 0u32);
        src.GetSize(&mut w, &mut h).ok()?;
        if let Some((from, to)) = rows {
            let clip = g.wic.CreateBitmapClipper().ok()?;
            let (from, to) = (from.min(h.saturating_sub(1)), to.min(h).max(from + 1));
            clip.Initialize(&src, &WICRect { X: 0, Y: from as i32, Width: w as i32, Height: (to - from) as i32 }).ok()?;
            src = clip.cast().ok()?; h = to - from;
        }
        if let Some((fw, fh)) = fit {
            if fw > 0 && fh > 0 && (fw, fh) != (w, h) {
                let sc = g.wic.CreateBitmapScaler().ok()?;
                sc.Initialize(&src, fw, fh, how).ok()?;
                src = sc.cast().ok()?; w = fw; h = fh;
            }
        }
        let conv = g.wic.CreateFormatConverter().ok()?;
        conv.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut).ok()?;
        Some((conv, w, h))
    })
}
// A cover to make its glows from. They squash it to 64 x 64 and 36 x 36 averages, so one over 1280 pixels is unpacked at 576 x 576, whole pixels for each and averaged too (Fant): a 3000 pixel cover was 34 MB
pub fn decode_small(bytes: &[u8]) -> Option<Px> { let (w, h) = size_of(bytes)?; if w.max(h) > 1280 { decode_by(bytes, Some((576, 576)), None, WICBitmapInterpolationModeFant) } else { decode(bytes, None, None) } }
#[test]
fn a_big_cover_unpacked_small_glows_the_same() {
    let b = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../gallery/themes/sky-islands/screenshot.jpg")).unwrap(); let (all, small) = (decode(&b, None, None).unwrap(), decode_by(&b, Some((576, 576)), None, WICBitmapInterpolationModeFant).unwrap());
    assert_eq!(decode_small(&b).unwrap().w, all.w); // (this one is small enough to be unpacked whole)
    assert_eq!((small.w, small.h), (576, 576));
    for (a, c) in [(album_glow(&all, true, 1.2, 1.0), album_glow(&small, true, 1.2, 1.0)), (soft_glow(&all, 2.0, 1.1), soft_glow(&small, 2.0, 1.1))] { assert!(a.px.iter().zip(&c.px).all(|(x, y)| x.abs_diff(*y) <= 2)); }
}
#[test]
fn a_picture_in_strips_is_the_same() {
    let b = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../gallery/themes/sky-islands/screenshot.jpg")).unwrap();
    for (cover, w, h) in [(true, 700, 401), (true, 1920, 1080), (false, 333, 129), (false, 90, 50)] { let whole = if cover { decode_cover(&b, w, h) } else { decode(&b, Some((w, h)), None) }.unwrap();
        let mut got = vec![]; strips(&b, cover, w, h, |y, px| { assert_eq!(got.len(), (y * w * 4) as usize); got.extend_from_slice(px); Some(()) }).unwrap(); assert!(got == whole.px, "{cover} {w}x{h}"); }
}
pub fn size_of(bytes: &[u8]) -> Option<(u32, u32)> {
    with(|g| unsafe {
        let stream = g.wic.CreateStream().ok()?; stream.InitializeFromMemory(bytes).ok()?;
        let frame = g.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0); frame.GetSize(&mut w, &mut h).ok()?;
        Some(if turned(&frame).0 & 1 == 1 { (h, w) } else { (w, h) }) // (a quarter turn, 90 or 270: 1 or 3)
    })
}
// What was drawn or sent so far goes to the graphics card at once: many pictures in a row wait there in memory otherwise, held by the graphics driver for seconds (the 25 of Settings > Themes: 5 MB)
pub fn send_off() { if let Some(c) = card_now().and_then(|c| unsafe { c.d3.GetImmediateContext() }.ok()) { unsafe { c.Flush() }; } }
// The picture as a Direct2D bitmap whose size in CSS pixels is (w, h) / scale.
pub fn bitmap(rt: &ID2D1RenderTarget, p: &Px, scale: f32) -> Option<ID2D1Bitmap> {
    if p.px.len() > 2 << 20 { let b = empty(rt, p.w, p.h, scale)?; for (i, px) in p.px.chunks((p.w * STRIP * 4) as usize).enumerate() { send(&b, p.w, i as u32 * STRIP, px)?; } return Some(b); }
    unsafe { rt.CreateBitmap(D2D_SIZE_U { width: p.w, height: p.h }, Some(p.px.as_ptr() as _), p.w * 4, &like(scale)).ok() }
}
// A button that asks twice. `slot` holds the armed button and when; `secs` is how long the "Sure?" waits. 0 = ignore (a second
// click within 500 ms of the first: a double-click), 1 = armed now (redraw), 2 = confirmed (go).
pub fn confirm<K: PartialEq>(slot: &mut Option<(K, std::time::Instant)>, key: K, secs: f32) -> u8 {
    match slot { Some((k, t)) if *k == key && t.elapsed().as_secs_f32() < secs => { if t.elapsed().as_millis() < 500 { return 0; } *slot = None; 2 } _ => { *slot = Some((key, std::time::Instant::now())); 1 } }
}
// Icons the hub sends as PNG bytes, asked for one at a time: the bytes, the time of the last empty answer (no re-ask for 5 s) and the bitmaps.
#[derive(Default)]
pub struct IconCache { bytes: std::collections::HashMap<String, Vec<u8>>, failed: std::collections::HashMap<String, std::time::Instant>, bmps: std::collections::HashMap<String, Option<ID2D1Bitmap>> }
impl IconCache {
    // The bitmap if it is ready; else asks (once: `ask` runs and its action goes to `out`) and gives None.
    pub fn get<A>(&mut self, rt: &ID2D1RenderTarget, key: &str, fit: Option<(u32, u32)>, scale: f32, out: &mut Vec<A>, ask: impl FnOnce() -> A) -> Option<ID2D1Bitmap> {
        if let Some(b) = self.bmps.get(key) { return b.clone(); }
        match self.bytes.get(key) {
            Some(b) if !b.is_empty() => { let bm = decode(b, fit, None).and_then(|p| bitmap(rt, &p, scale)); self.bmps.insert(key.to_string(), bm.clone()); bm }
            Some(_) => None,
            None if self.failed.get(key).is_some_and(|t| t.elapsed().as_secs() < 5) => None, // (the hub had no icon just now: don't ask on every redraw)
            None => { self.failed.remove(key); self.bytes.insert(key.to_string(), vec![]); out.push(ask()); None }
        }
    }
    // The answer for `key`: true when there is a picture to draw (redraw); an empty one is "not ready yet", asked again after 5 s.
    pub fn on_net(&mut self, key: &str, body: Vec<u8>) -> bool {
        self.bmps.remove(key);
        if body.is_empty() { self.bytes.remove(key); self.failed.insert(key.to_string(), std::time::Instant::now()); return false; }
        self.bytes.insert(key.to_string(), body); true
    }
    pub fn len(&self) -> usize { self.bytes.len() }
    pub fn clear(&mut self) { self.bytes.clear(); self.failed.clear(); self.bmps.clear(); }
    pub fn forget(&mut self) { self.bmps.clear(); } // (a new drawing surface: bitmaps are made again)
    pub fn drop_prefix(&mut self, p: &str) { self.bmps.retain(|k, _| !k.starts_with(p)); self.bytes.retain(|k, _| !k.starts_with(p)); }
}
pub fn draw(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, dest: D2D_RECT_F, opacity: f32) {
    unsafe { rt.DrawBitmap(b, Some(&dest), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None); }
}
// A small picture stretched over a big area the way the web engine stretches one (bicubic, not straight-line blending:
// the album glow, 24px wide, filling a whole screen). Falls back to plain blending where the surface can't do it.
pub fn draw_smooth(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, dest: D2D_RECT_F, opacity: f32) {
    match rt.cast::<ID2D1DeviceContext>() {
        Ok(dc) => unsafe { dc.DrawBitmap(b, Some(&dest), opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) },
        Err(_) => draw(rt, b, dest, opacity),
    }
}
// A picture filling a rounded box (the cover on the music pill: object-fit cover, rounded corners).
pub fn draw_rounded(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, dest: D2D_RECT_F, radius: f32) { draw_rounded_at(rt, b, dest, radius, 1.0) }
pub fn draw_rounded_at(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, dest: D2D_RECT_F, radius: f32, opacity: f32) { // (one see-through picture: no `layer`, which draws it to the side first)
    unsafe {
        let s = b.GetSize();
        let props = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
        let Ok(br) = rt.CreateBitmapBrush(b, Some(&props), None) else { return };
        let (dw, dh) = (dest.right - dest.left, dest.bottom - dest.top);
        br.SetOpacity(opacity);
        let k = (dw / s.width).max(dh / s.height); // cover
        let (ox, oy) = (dest.left + (dw - s.width * k) / 2.0, dest.top + (dh - s.height * k) / 2.0);
        br.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: ox, M32: oy });
        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dest, radiusX: radius, radiusY: radius }, &br);
    }
}

// The soft colour glow made from an album cover, the same recipe as softGlow() in the pages: the cover drawn 36px wide at
// -6,-6 on a 24px canvas, blurred 2.5px, then saturate/brightness. It is stretched over a whole screen afterwards.
pub fn soft_glow(src: &Px, saturate: f32, brightness: f32) -> Px {
    // 1) the cover shrunk to 36x36 (area average), premultiplied RGBA as floats
    let n = 36usize;
    let mut img = vec![[0f32; 4]; n * n];
    for y in 0..n {
        for x in 0..n {
            let (x0, x1) = (x * src.w as usize / n, ((x + 1) * src.w as usize / n).max(x * src.w as usize / n + 1));
            let (y0, y1) = (y * src.h as usize / n, ((y + 1) * src.h as usize / n).max(y * src.h as usize / n + 1));
            let mut acc = [0f32; 4]; let mut cnt = 0f32;
            for sy in y0..y1.min(src.h as usize) { for sx in x0..x1.min(src.w as usize) {
                let i = (sy * src.w as usize + sx) * 4;
                acc[0] += src.px[i + 2] as f32; acc[1] += src.px[i + 1] as f32; acc[2] += src.px[i] as f32; acc[3] += src.px[i + 3] as f32; cnt += 1.0;
            } }
            if cnt > 0.0 { img[y * n + x] = [acc[0] / cnt / 255.0, acc[1] / cnt / 255.0, acc[2] / cnt / 255.0, acc[3] / cnt / 255.0]; }
        }
    }
    // 2) Gaussian blur (sigma 2.5) onto the 24px canvas; outside the drawn cover is transparent
    let sigma = 2.5f32; let r = 8i32;
    let k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let ks: f32 = k.iter().sum();
    let k: Vec<f32> = k.iter().map(|v| v / ks).collect();
    let c = 24usize; let off = 6i32;
    let mut rows = vec![[0f32; 4]; n * c]; // horizontal pass: for each cover row, 24 canvas columns
    for v in 0..n { for x in 0..c {
        let mut a = [0f32; 4];
        for (j, w) in k.iter().enumerate() { let u = x as i32 + off + (j as i32 - r); if u >= 0 && u < n as i32 { let p = img[v * n + u as usize]; for q in 0..4 { a[q] += p[q] * w; } } }
        rows[v * c + x] = a;
    } }
    let mut out = Px { w: c as u32, h: c as u32, px: vec![0; c * c * 4] };
    let m = |s: f32| [[0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s], [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s], [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s]];
    let sm = m(saturate);
    for y in 0..c { for x in 0..c {
        let mut a = [0f32; 4];
        for (j, w) in k.iter().enumerate() { let v = y as i32 + off + (j as i32 - r); if v >= 0 && v < n as i32 { let p = rows[v as usize * c + x]; for q in 0..4 { a[q] += p[q] * w; } } }
        // 3) the colour filters work on un-premultiplied colour; alpha stays
        let al = a[3];
        let (rr, gg, bb) = if al > 0.0 { (a[0] / al, a[1] / al, a[2] / al) } else { (0.0, 0.0, 0.0) };
        let f = |row: [f32; 3]| ((row[0] * rr + row[1] * gg + row[2] * bb) * brightness).clamp(0.0, 1.0);
        let (r2, g2, b2) = (f(sm[0]), f(sm[1]), f(sm[2]));
        let i = (y * c + x) * 4;
        out.px[i] = (b2 * al * 255.0).round() as u8; out.px[i + 1] = (g2 * al * 255.0).round() as u8; out.px[i + 2] = (r2 * al * 255.0).round() as u8; out.px[i + 3] = (al * 255.0).round() as u8;
    } }
    out
}
// The album background behind Home, the taskbar and the other monitors' backdrops. One recipe for all three, so where
// Home meets the taskbar there is no edge (the taskbar once kept an older colour-wash recipe: a visible line).
// Album background > Detail as a blur: a number 0 (soft) .. 1 (sharp) from the slider, or the older three words
pub fn detail_sigma(d: &crate::json::J) -> f32 {
    match d { crate::json::J::Num(v) => 6.0 - 4.8 * (*v as f32).clamp(0.0, 1.0), _ => match d.str() { "soft" => 6.0, "sharp" => 1.8, _ => 3.5 } }
}
pub fn album_glow(src: &Px, nowplaying: bool, sigma: f32, bright: f64) -> Px {
    let (sat, bri) = if nowplaying { (1.25, 0.55) } else { (1.25, 0.8) };
    let bri = bri * if bright > 0.0 { bright.clamp(0.4, 1.6) as f32 } else { 1.0 }; // Settings > Album background > Brightness (unset: 1)
    cover_backdrop(src, sat, bri, sigma)
}
// The cover as a whole-screen backdrop that still looks like the cover (its shapes, not only its colours): shrunk to
// 64x64 (area average), lightly blurred (sigma 1.8, edges held), a little more colourful, darkened for the text on it.
pub fn cover_backdrop(src: &Px, saturate: f32, brightness: f32, sigma: f32) -> Px {   // sigma: blur, in 64ths of the cover
    let n = 64usize;
    let (sw, sh) = (src.w as usize, src.h as usize);
    let mut img = vec![[0f32; 3]; n * n];
    for y in 0..n { for x in 0..n {
        let (x0, x1) = (x * sw / n, ((x + 1) * sw / n).max(x * sw / n + 1).min(sw));
        let (y0, y1) = (y * sh / n, ((y + 1) * sh / n).max(y * sh / n + 1).min(sh));
        let (mut acc, mut cnt) = ([0f32; 3], 0f32);
        for sy in y0..y1 { for sx in x0..x1 { let i = (sy * sw + sx) * 4; acc[0] += src.px[i + 2] as f32; acc[1] += src.px[i + 1] as f32; acc[2] += src.px[i] as f32; cnt += 1.0; } }
        if cnt > 0.0 { img[y * n + x] = [acc[0] / cnt / 255.0, acc[1] / cnt / 255.0, acc[2] / cnt / 255.0]; }
    } }
    let r = (sigma * 3.0).ceil() as i32;
    let k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let ks: f32 = k.iter().sum();
    let at = |v: i32| v.clamp(0, n as i32 - 1) as usize;
    let mut tmp = vec![[0f32; 3]; n * n];
    for y in 0..n { for x in 0..n { let mut a = [0f32; 3]; for (j, w) in k.iter().enumerate() { let p = img[y * n + at(x as i32 + j as i32 - r)]; for q in 0..3 { a[q] += p[q] * w / ks; } } tmp[y * n + x] = a; } }
    let s = saturate;
    let m = [[0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s], [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s], [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s]];
    let mut out = Px { w: n as u32, h: n as u32, px: vec![255; n * n * 4] };
    for y in 0..n { for x in 0..n {
        let mut a = [0f32; 3]; for (j, w) in k.iter().enumerate() { let p = tmp[at(y as i32 + j as i32 - r) * n + x]; for q in 0..3 { a[q] += p[q] * w / ks; } }
        let f = |row: [f32; 3]| ((row[0] * a[0] + row[1] * a[1] + row[2] * a[2]) * brightness).clamp(0.0, 1.0);
        let i = (y * n + x) * 4;
        out.px[i] = (f(m[2]) * 255.0).round() as u8; out.px[i + 1] = (f(m[1]) * 255.0).round() as u8; out.px[i + 2] = (f(m[0]) * 255.0).round() as u8;
    } }
    out
}
// The album cover's strongest colour, as "rrggbb" (the old page's coverColour(), the same recipe): the cover
// at 32x32, colours sorted into 18 hue groups, each pixel counting more the more colourful and bright it is, the biggest
// group wins, then made vivid (1.5x away from grey) and bright (strongest channel 236). None: a grey cover.
pub fn cover_colour(p: &Px) -> Option<String> {
    let mut groups = [[0f32; 4]; 18]; // weight, r, g, b
    let mut total = 0f32;
    for i in (0..p.px.len()).step_by(4) {
        let (b, g, r) = (p.px[i] as f32, p.px[i + 1] as f32, p.px[i + 2] as f32);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let chroma = max - min;
        if max < 40.0 || chroma < 25.0 { continue; } // near-black and greys say nothing about the cover's colour
        let h = if max == r { ((g - b) / chroma) % 6.0 } else if max == g { (b - r) / chroma + 2.0 } else { (r - g) / chroma + 4.0 };
        let h = (h * 60.0 + 360.0) % 360.0;
        let w = (chroma / 255.0).powi(2) * (max / 255.0);
        let k = &mut groups[((h / 20.0) as usize).min(17)];
        k[0] += w; k[1] += r * w; k[2] += g * w; k[3] += b * w; total += w;
    }
    if total < 3.0 { return None; }
    let best = groups.iter().fold([0f32; 4], |a, g| if g[0] > a[0] { *g } else { a });
    let c = [best[1] / best[0], best[2] / best[0], best[3] / best[0]];
    let mid = (c[0] + c[1] + c[2]) / 3.0;
    let c = c.map(|v| mid + (v - mid) * 1.5);
    let lift = 236.0 / c[0].max(c[1]).max(c[2]).max(1.0);
    Some(c.iter().map(|v| format!("{:02x}", (v * lift).round().clamp(0.0, 255.0) as u8)).collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] #[ignore]
    fn the_same_card_keeps_its_connection() { let c = card().unwrap(); assert!(same_card(&c)); give_back(); assert!(Rc::ptr_eq(&c, &card().unwrap())); } // (Windows' "the cards changed" can't be brought on in a test: this is the question asked then)
    #[test]
    fn cover_colours() {
        let solid = |r: u8, g: u8, b: u8| Px { w: 32, h: 32, px: [b, g, r, 255].repeat(32 * 32) };
        assert_eq!(cover_colour(&solid(128, 128, 128)), None);                 // grey: no colour
        assert_eq!(cover_colour(&solid(200, 40, 40)).as_deref(), Some("ec0c0c")); // red stays red, more vivid, brightest channel 236
        assert_eq!(cover_colour(&solid(10, 10, 10)), None);                    // near black
    }
    #[test]
    fn fast_blur_looks_like_the_real_one() {
        // a rounded-box shadow mask, blurred both ways: never more than 3% apart anywhere
        for sigma in [1.0f32, 5.0, 13.0, 45.0] {
            let pad = (sigma * 3.0).ceil() as usize;
            let (w, h) = (60 + 2 * pad, 40 + 2 * pad);
            let mut m = vec![0f32; w * h];
            for y in pad..pad + 40 { for x in pad..pad + 60 { m[y * w + x] = 1.0; } }
            let (a, b) = (blur_mask(m.clone(), w, h, sigma), blur_exact(&m, w, h, sigma));
            let worst = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
            assert!(worst < 0.03, "sigma {sigma}: {worst}");
        }
    }
}
// The faint grain tile every duskscape. screen lays over itself (was pages\grain.js): the same 64x64 noise from the same seed.
pub fn grain_tile() -> Px {
    let mut px = vec![0u8; 64 * 64 * 4];
    let mut s: u32 = 20261117;
    for i in (0..px.len()).step_by(4) {
        s = s.wrapping_mul(1103515245).wrapping_add(12345);
        let v = (s >> 24) as u8;
        px[i] = v; px[i + 1] = v; px[i + 2] = v; px[i + 3] = 255;
    }
    Px { w: 64, h: 64, px }
}
pub fn tile(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, area: D2D_RECT_F, dy: f32, opacity: f32) {
    unsafe {
        let props = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
        let bp = D2D1_BRUSH_PROPERTIES { opacity, transform: Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: dy } };
        if let Ok(br) = rt.CreateBitmapBrush(b, Some(&props), Some(&bp)) { rt.FillRectangle(&area, &br); }
    }
}

// A picture of one byte a pixel, and whether one is
pub fn mask(rt: &ID2D1RenderTarget, p: &Px) -> Option<ID2D1Bitmap> { mask_of(rt, p.w, p.h, Some(p.px.as_ptr() as _)) }
pub fn mask_of(rt: &ID2D1RenderTarget, w: u32, h: u32, px: Option<*const std::ffi::c_void>) -> Option<ID2D1Bitmap> { unsafe { rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, px, w, &D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 }) }.ok() }
pub fn is_mask(b: &ID2D1Bitmap) -> bool { unsafe { b.GetPixelFormat() }.format == DXGI_FORMAT_A8_UNORM }

// ---- shadows (CSS box-shadow and filter: drop-shadow), made once on the CPU: blur = 2 x sigma, as CSS defines it ----
// Blur an alpha mask (w x h, 0..1) with a Gaussian of `sigma` pixels, both directions (outside it counts as empty).
// Three box blurs one after another, each a running sum, so the cost does not grow with the blur: done exactly
// (blur_exact, kept for the check below) the Music page's 90px shadow took about a quarter of a second, and the window
// froze that long the first time the page was shown.
fn blur_mask(mut m: Vec<f32>, w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if w == 0 || h == 0 { return m; }
    if sigma < 3.0 { return blur_exact(&m, w, h, sigma); } // (small blurs: cheap anyway, and three boxes are too coarse for them)
    // box widths whose three passes add up to this sigma (Kutskir, "fastest Gaussian blur")
    let n = 3.0f32;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = ideal.floor() as i32; if wl % 2 == 0 { wl -= 1; } let wl = wl.max(1);
    let mm = ((12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n) / (-4.0 * wl as f32 - 4.0)).round() as i32;
    for i in 0..3 {
        let r = (((if i < mm { wl } else { wl + 2 }) - 1) / 2) as usize;
        box_pass(&mut m, w, h, r, true);
        box_pass(&mut m, w, h, r, false);
    }
    m
}
// one box blur along rows (or columns): the mean of the 2r+1 values around each, by a running sum. In place, a line put aside at a time (whole copies made the Music page's shadow a 9 MB spike)
fn box_pass(m: &mut [f32], w: usize, h: usize, r: usize, rows: bool) {
    let (lines, len) = if rows { (h, w) } else { (w, h) };
    let at = |l: usize, i: usize| if rows { l * w + i } else { i * w + l };
    let d = (2 * r + 1) as f32; let mut was = vec![0f32; len];
    for l in 0..lines {
        let mut acc = 0f32;
        for i in 0..len { was[i] = m[at(l, i)]; }
        for i in 0..=r.min(len - 1) { acc += was[i]; }
        for i in 0..len {
            m[at(l, i)] = acc / d;
            if i + r + 1 < len { acc += was[i + r + 1]; }
            if i >= r { acc -= was[i - r]; }
        }
    }
}
fn blur_exact(m: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let r = (sigma * 3.0).ceil() as i32;
    let k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let ks: f32 = k.iter().sum();
    let mut tmp = vec![0f32; w * h];
    for y in 0..h { for x in 0..w { let mut a = 0.0; for (j, kv) in k.iter().enumerate() { let u = x as i32 + j as i32 - r; if u >= 0 && (u as usize) < w { a += m[y * w + u as usize] * kv; } } tmp[y * w + x] = a / ks; } }
    let mut out = vec![0f32; w * h];
    for y in 0..h { for x in 0..w { let mut a = 0.0; for (j, kv) in k.iter().enumerate() { let v = y as i32 + j as i32 - r; if v >= 0 && (v as usize) < h { a += tmp[v as usize * w + x] * kv; } } out[y * w + x] = a / ks; } }
    out
}
fn shadow_px(m: Vec<f32>, w: usize, h: usize, sigma: f32, c: D2D1_COLOR_F) -> Px {
    let b = blur_mask(m, w, h, sigma);
    let mut px = vec![0u8; w * h * 4];
    for i in 0..w * h { let a = (b[i] * c.a).clamp(0.0, 1.0); px[i * 4] = (c.b * a * 255.0).round() as u8; px[i * 4 + 1] = (c.g * a * 255.0).round() as u8; px[i * 4 + 2] = (c.r * a * 255.0).round() as u8; px[i * 4 + 3] = (a * 255.0).round() as u8; }
    Px { w: w as u32, h: h as u32, px }
}
// filter: drop-shadow(0 dy blur colour) of a picture: its own shape, blurred. Returns the shadow and how many pixels it
// spills past the picture on each side (draw it at picture position - pad, then + dy).
pub fn drop_shadow(p: &Px, blur_px: f32, c: D2D1_COLOR_F) -> (Px, u32) {
    let sigma = (blur_px / 2.0).max(0.5); let pad = (sigma * 3.0).ceil() as usize;
    let (w, h) = (p.w as usize + 2 * pad, p.h as usize + 2 * pad);
    let mut m = vec![0f32; w * h];
    for y in 0..p.h as usize { for x in 0..p.w as usize { m[(y + pad) * w + x + pad] = p.px[(y * p.w as usize + x) * 4 + 3] as f32 / 255.0; } }
    (shadow_px(m, w, h, sigma, c), pad as u32)
}
// box-shadow (0 dy blur colour) of a rounded box w x h pixels with corner radius r pixels; same return as drop_shadow.
pub fn box_shadow(w0: u32, h0: u32, r: f32, blur_px: f32, c: D2D1_COLOR_F) -> (Px, u32) {
    let sigma = (blur_px / 2.0).max(0.5); let pad = (sigma * 3.0).ceil() as usize;
    let (w, h) = (w0 as usize + 2 * pad, h0 as usize + 2 * pad);
    // the last coloured one's blurred shape is kept (about half a MB): a new album colour (Follow the album cover) only recolours the cover's glow, which took 12ms every song
    thread_local! { static LAST: std::cell::RefCell<Option<([u32; 4], Vec<u8>)>> = const { std::cell::RefCell::new(None) }; }
    let key = [w0, h0, r.to_bits(), blur_px.to_bits()];
    let glow = c.r + c.g + c.b > 0.0; // (a black one is never asked for again: not kept, and leaves the glow's be)
    let kept = if glow { LAST.take().filter(|x| x.0 == key).map(|x| x.1) } else { None };
    let mask = kept.unwrap_or_else(|| {
        let mut m = vec![0f32; w * h];
        let (bw, bh) = (w0 as f32, h0 as f32);
        for y in 0..h0 as usize { for x in 0..w0 as usize {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = ((r - cx).max(cx - (bw - r)).max(0.0), (r - cy).max(cy - (bh - r)).max(0.0)); // distance into a corner square
            let a = if dx > 0.0 && dy > 0.0 { (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0) } else { 1.0 };
            m[(y + pad) * w + x + pad] = a;
        } }
        blur_mask(m, w, h, sigma).iter().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8).collect()
    });
    let mut px = vec![0u8; w * h * 4];
    for i in 0..w * h { let a = (mask[i] as f32 / 255.0 * c.a).clamp(0.0, 1.0); px[i * 4] = (c.b * a * 255.0).round() as u8; px[i * 4 + 1] = (c.g * a * 255.0).round() as u8; px[i * 4 + 2] = (c.r * a * 255.0).round() as u8; px[i * 4 + 3] = (a * 255.0).round() as u8; }
    if glow { LAST.set(Some((key, mask))); }
    (Px { w: w as u32, h: h as u32, px }, pad as u32)
}
// ...that shadow as a bitmap, a third or (very soft ones) a quarter as big each way: it has no detail to lose, and stretched back over the same box it looks
// the same for a fifth or an eighth of the graphics memory. In 16 bits a colour, or its steps would show other than the full one's. Gives also how far it spills past the box, in CSS pixels
pub fn soft_shadow(rt: &ID2D1RenderTarget, w0: u32, h0: u32, r: f32, blur_px: f32, c: D2D1_COLOR_F, k: f32) -> Option<(ID2D1Bitmap, f32)> {
    let (p, pad) = box_shadow(w0, h0, r, blur_px, c); let (px, w, h) = smaller(&p, if blur_px >= 45.0 * k { 4 } else { 3 });
    let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_R16G16B16A16_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
    unsafe { rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as _), w * 8, &props) }.ok().map(|b| (b, pad as f32 / k))
}
// a picture `d` times smaller each way, each pixel the mean of those it stands for (one shared by two counts for its part in each: the size need not divide by d)
fn smaller(p: &Px, d: u32) -> (Vec<u16>, u32, u32) { // (red, green, blue, alpha)
    let side = |of: u32| { let n = of.div_ceil(d); (0..n).map(|i| { let (a, b) = ((i * of) as f32 / n as f32, ((i + 1) * of) as f32 / n as f32); (a as u32..(b.ceil() as u32).min(of)).map(|j| (j as usize, ((b.min(j as f32 + 1.0) - a.max(j as f32)) * n as f32 / of as f32))).collect::<Vec<_>>() }).collect::<Vec<_>>() };
    let (xs, ys) = (side(p.w), side(p.h)); let mut px = Vec::with_capacity(xs.len() * ys.len() * 4);
    for y in &ys { for x in &xs { let mut s = [0.5f32; 4]; for (j, fy) in y { for (i, fx) in x { let q = &p.px[(j * p.w as usize + i) * 4..][..4]; for (c, v) in [q[2], q[1], q[0], q[3]].into_iter().enumerate() { s[c] += v as f32 * 257.0 * fx * fy; } } } px.extend(s.map(|v| v as u16)); } }
    (px, xs.len() as u32, ys.len() as u32)
}

// ---- icons from the pages' SVG paths (viewBox 0 0 24 24), drawn at `size` with the top-left at (x, y) ----
pub fn svg(rt: &ID2D1RenderTarget, d: &str, x: f32, y: f32, size: f32, c: D2D1_COLOR_F) {
    let Some(geo) = path(d, size / 24.0) else { return };
    let Some(b) = brush(rt, c) else { return };
    at(rt, x, y, || unsafe { rt.FillGeometry(&geo, &b, None); });
}
// The same path drawn as a line (SVG fill:none; stroke; stroke-linecap:round), `width` in the path's own 24-unit size.
pub fn svg_stroke(rt: &ID2D1RenderTarget, d: &str, x: f32, y: f32, size: f32, width: f32, c: D2D1_COLOR_F) {
    let Some(geo) = path(d, size / 24.0) else { return };
    let Some(b) = brush(rt, c) else { return };
    let cached = STROKE.with(|s| s.borrow().clone());
    let Some(st) = cached.or_else(|| { // one round-capped style for every icon (a factory resource: it outlives a lost surface)
        let props = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_MITER,
            miterLimit: 4.0, dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0.0 };
        let st = with(|g| unsafe { g.d2d.CreateStrokeStyle(&props, None).ok() }); STROKE.with(|s| *s.borrow_mut() = st.clone()); st }) else { return };
    at(rt, x, y, || unsafe { rt.DrawGeometry(&geo, &b, width * size / 24.0, &st); });
}
// run `f` with the drawing moved to (x, y): the icon's geometry is kept at the origin, so one copy serves every place it is drawn
fn at(rt: &ID2D1RenderTarget, x: f32, y: f32, f: impl FnOnce()) {
    unsafe { let mut old = Matrix3x2::identity(); rt.GetTransform(&mut old); rt.SetTransform(&(Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: x, M32: y } * old)); f(); rt.SetTransform(&old); }
}
thread_local! {
    static STROKE: std::cell::RefCell<Option<ID2D1StrokeStyle>> = const { std::cell::RefCell::new(None) };
    static DASH: std::cell::RefCell<Option<ID2D1StrokeStyle>> = const { std::cell::RefCell::new(None) };
    // shortcut: keyed by the path text's address, length and scale (they are all &'static); the text is compared too, so a reused address can never show the wrong icon. Cleared past 1000.
    static PATHS: std::cell::RefCell<std::collections::HashMap<(usize, usize, u32), (Box<str>, ID2D1PathGeometry)>> = Default::default();
}
// a round box's border `w` wide drawn inside it (CSS border on a circle: border-radius 50%)
pub fn ring(rt: &ID2D1RenderTarget, r: D2D_RECT_F, w: f32, c: D2D1_COLOR_F) {
    let Some(b) = brush(rt, c) else { return };
    let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
    let rad = (r.right - r.left) / 2.0 - w / 2.0;
    unsafe { rt.DrawEllipse(&D2D1_ELLIPSE { point: v2(cx, cy), radiusX: rad, radiusY: rad }, &b, w, None); }
}
// the album cover as a record (look switch "vinyl"): a black disc with fine grooves and a rim, the cover as its round label, turned `turn` degrees round its middle
pub fn vinyl(rt: &ID2D1RenderTarget, cover: Option<&ID2D1Bitmap>, r: D2D_RECT_F, turn: f32, rim: D2D1_COLOR_F) {
    let (cx, cy, rad) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, (r.right - r.left) / 2.0);
    circle(rt, cx, cy, rad, hex("#0c0c0e", 1.0));
    for i in 0..14 { if let Some(b) = brush(rt, hex(if i % 2 == 0 { "#ffffff10" } else { "#ffffff08" }, 1.0)) { let g = rad * (0.42 + 0.04 * i as f32); unsafe { rt.DrawEllipse(&D2D1_ELLIPSE { point: v2(cx, cy), radiusX: g, radiusY: g }, &b, 1.0, None); } } }
    ring(rt, r, 1.5, rim);
    let lr = rad * 0.36; // (the label: a little over a third of the record, as on a real one)
    let mut old = Matrix3x2::default();
    let (c, s) = (turn.to_radians().cos(), turn.to_radians().sin());
    unsafe { rt.GetTransform(&mut old); rt.SetTransform(&(Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: cx - c * cx + s * cy, M32: cy - s * cx - c * cy } * old)); }
    match cover { Some(b) => draw_rounded(rt, b, rect(cx - lr, cy - lr, 2.0 * lr, 2.0 * lr), lr), None => circle(rt, cx, cy, lr, hex("#2a2a30", 1.0)) }
    unsafe { rt.SetTransform(&old); }
    ring(rt, rect(cx - lr, cy - lr, 2.0 * lr, 2.0 * lr), 2.0, hex("#00000066", 1.0));
    circle(rt, cx, cy, (rad * 0.03).max(3.0), hex("#0c0c0e", 1.0)); // (the hole)
}
pub fn circle(rt: &ID2D1RenderTarget, cx: f32, cy: f32, r: f32, c: D2D1_COLOR_F) {
    let Some(b) = brush(rt, c) else { return };
    unsafe { rt.FillEllipse(&D2D1_ELLIPSE { point: v2(cx, cy), radiusX: r, radiusY: r }, &b); }
}
fn path(d: &str, k: f32) -> Option<ID2D1PathGeometry> {
    let key = (d.as_ptr() as usize, d.len(), k.to_bits());
    if let Some(g) = PATHS.with(|p| p.borrow().get(&key).filter(|e| &*e.0 == d).map(|e| e.1.clone())) { return Some(g); }
    let geo = build_path(d, k)?;
    PATHS.with(|p| { let mut p = p.borrow_mut(); if p.len() > 1000 { p.clear(); } p.insert(key, (d.into(), geo.clone())); });
    Some(geo)
}
fn build_path(d: &str, k: f32) -> Option<ID2D1PathGeometry> {
    with(|g| unsafe {
        let geo = g.d2d.CreatePathGeometry().ok()?;
        let sink = geo.Open().ok()?;
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        let t = |x: f32, y: f32| v2(x * k, y * k);
        let mut nums: Vec<f32> = Vec::new();
        let (mut cur, mut start, mut open) = ((0f32, 0f32), (0f32, 0f32), false);
        let flush = |cmd: char, nums: &mut Vec<f32>, cur: &mut (f32, f32), start: &mut (f32, f32), open: &mut bool| {
            let rel = cmd.is_ascii_lowercase();
            let take = |n: usize, nums: &Vec<f32>, at: usize| -> Option<Vec<f32>> { nums.get(at..at + n).map(|s| s.to_vec()) };
            let mut at = 0;
            let mut first = true;
            loop {
                match cmd.to_ascii_uppercase() {
                    'M' => { let Some(p) = take(2, nums, at) else { break }; at += 2;
                        let (x, y) = if rel { (cur.0 + p[0], cur.1 + p[1]) } else { (p[0], p[1]) };
                        if first { if *open { sink.EndFigure(D2D1_FIGURE_END_OPEN); } sink.BeginFigure(t(x, y), D2D1_FIGURE_BEGIN_FILLED); *open = true; *start = (x, y); }
                        else { sink.AddLine(t(x, y)); } // more pairs after M are lines
                        *cur = (x, y); }
                    'L' => { let Some(p) = take(2, nums, at) else { break }; at += 2; let (x, y) = if rel { (cur.0 + p[0], cur.1 + p[1]) } else { (p[0], p[1]) }; sink.AddLine(t(x, y)); *cur = (x, y); }
                    'H' => { let Some(p) = take(1, nums, at) else { break }; at += 1; let x = if rel { cur.0 + p[0] } else { p[0] }; sink.AddLine(t(x, cur.1)); cur.0 = x; }
                    'V' => { let Some(p) = take(1, nums, at) else { break }; at += 1; let y = if rel { cur.1 + p[0] } else { p[0] }; sink.AddLine(t(cur.0, y)); cur.1 = y; }
                    'A' => { let Some(p) = take(7, nums, at) else { break }; at += 7;
                        let (x, y) = if rel { (cur.0 + p[5], cur.1 + p[6]) } else { (p[5], p[6]) };
                        sink.AddArc(&D2D1_ARC_SEGMENT { point: t(x, y), size: D2D_SIZE_F { width: p[0] * k, height: p[1] * k }, rotationAngle: p[2],
                            sweepDirection: if p[4] != 0.0 { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                            arcSize: if p[3] != 0.0 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } });
                        *cur = (x, y); }
                    'Z' => { if *open { sink.EndFigure(D2D1_FIGURE_END_CLOSED); *open = false; } *cur = *start; break; }
                    _ => break,
                }
                first = false;
                if at >= nums.len() { break; }
            }
            nums.clear();
        };
        let mut cmd = ' '; let mut num = String::new();
        for ch in d.chars().chain(std::iter::once(' ')) {
            let ends = |num: &mut String, nums: &mut Vec<f32>| { if !num.is_empty() { if let Ok(v) = num.parse() { nums.push(v); } num.clear(); } };
            if ch.is_ascii_alphabetic() && ch != 'e' {
                ends(&mut num, &mut nums);
                if cmd != ' ' { flush(cmd, &mut nums, &mut cur, &mut start, &mut open); }
                cmd = ch;
                if ch == 'z' || ch == 'Z' { flush(cmd, &mut nums, &mut cur, &mut start, &mut open); cmd = ' '; }
            } else if ch == '-' && !num.is_empty() && !num.ends_with('e') { ends(&mut num, &mut nums); num.push('-'); }
            else if ch == '.' && num.contains('.') { ends(&mut num, &mut nums); num.push('.'); }
            else if ch == ',' || ch.is_whitespace() { ends(&mut num, &mut nums); }
            else { num.push(ch); }
        }
        if cmd != ' ' { flush(cmd, &mut nums, &mut cur, &mut start, &mut open); }
        if open { sink.EndFigure(D2D1_FIGURE_END_OPEN); }
        sink.Close().ok()?;
        Some(geo)
    })
}

// ---- text ----
// A font as the CSS names it, plus its ascent and descent, so a line can be placed the way CSS line-height places it.
#[derive(Clone)] // (family and weight as asked: Edit look makes the same font again in another size, weight or family, neditor.rs)
pub struct Font { pub format: IDWriteTextFormat, pub size: f32, pub ascent: f32, pub descent: f32, pub found: bool, pub family: String, pub weight: i32, pub id: u64, pub dots: Rc<std::cell::OnceCell<IDWriteInlineObject>> } // (dots: the "…" where a line is cut, made for the first line that is and shared by all of them: it holds 17 KB, as a whole line does, and most fonts never cut one. id: its own for each font made, shared by its copies)
thread_local! { static MADE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
// What is used for a font this PC does not have, and how bold. Windows 10 lacks two of ours: "Segoe UI Variable ..." (Segoe UI: the same heights, at most 2% wider; no bolder than 700, the most the Variable one has, or 800 would pick the far heavier Segoe UI Black) and "Cascadia ..." (Consolas)
fn stand_in(asked: &str, weight: i32) -> (&'static str, i32) { if asked.starts_with("Cascadia ") { ("Consolas", weight) } else { ("Segoe UI", if asked.starts_with("Segoe UI Variable") { weight.min(700) } else { weight }) } }
#[test] fn windows_10_gets_fonts_it_has() { assert_eq!(stand_in("Segoe UI Variable Display", 800), ("Segoe UI", 700)); assert_eq!(stand_in("Segoe UI Variable Text", 600), ("Segoe UI", 600)); assert_eq!(stand_in("Cascadia Mono", 400), ("Consolas", 400)); assert_eq!(stand_in("My font", 800), ("Segoe UI", 800)); }
pub fn font(family: &str, weight: i32, size: f32) -> Option<Font> {
    // (one font for everything, Edit look: duskscape.'s own "Segoe UI ..." text fonts become that one; symbols and emoji stay)
    let all = OWN.with(|o| o.borrow().all.clone());
    let asked = if !all.is_empty() && family.starts_with("Segoe UI") && !family.ends_with("Symbol") && !family.ends_with("Emoji") { all.as_str() } else { family };
    if asked == PIXEL_FONT { built_in("builtin:pixel", include_bytes!("../../assets/fonts/DuskscapePixel.ttf")); }
    with(|g| unsafe {
        let mut sys: Option<IDWriteFontCollection> = None;
        g.dw.GetSystemFontCollection(&mut sys, false).ok()?;
        let sys = sys?;
        let find = |c: &IDWriteFontCollection, n: &str| { let (mut index, mut exists) = (0u32, windows::core::BOOL(0)); let _ = c.FindFamilyName(PCWSTR(wide(n).as_ptr()), &mut index, &mut exists); exists.as_bool().then_some(index) };
        // one of your own fonts first, then Windows'; a name neither has (its file is gone, or an older Windows): `stand_in`
        let own = OWN.with(|o| o.borrow().coll.clone()).and_then(|c| find(&c, asked).map(|i| (c, i)));
        let mine = own.is_some();
        let (coll, index, name, found, bold) = match own { Some((c, i)) => (c, i, asked, true, weight), None => match find(&sys, asked) { Some(i) => (sys, i, asked, true, weight), None => { let (n, w) = stand_in(asked, weight); let i = find(&sys, n).unwrap_or(0); (sys, i, n, false, w) } } };
        let mut m = DWRITE_FONT_METRICS::default();
        if let Ok(f) = coll.GetFontFamily(index).and_then(|fam| fam.GetFirstMatchingFont(DWRITE_FONT_WEIGHT(bold), DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)) { f.GetMetrics(&mut m); }
        let em = m.designUnitsPerEm.max(1) as f32;
        let format = g.dw.CreateTextFormat(PCWSTR(wide(name).as_ptr()), if mine { Some(&coll) } else { None }, DWRITE_FONT_WEIGHT(bold), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, PCWSTR(wide("en-us").as_ptr())).ok()?;
        Some(Font { format, dots: Default::default(), size, ascent: m.ascent as f32 / em * size, descent: m.descent as f32 / em * size, found, family: family.to_string(), weight, id: MADE.with(|m| { m.set(m.get() + 1); m.get() }) })
    })
}
// ---- your own fonts (Edit look > Font > "Add a font…") ----
// A font file's bytes (from the hub's data\fonts) are kept in memory in a DirectWrite collection of duskscape.'s own: only
// duskscape. sees them, nothing is installed into Windows. `all`: the one font for everything ("" = none).
#[derive(Default)]
struct OwnFonts { loader: Option<IDWriteInMemoryFontFileLoader>, files: Vec<(String, IDWriteFontFile)>, coll: Option<IDWriteFontCollection>, all: String }
thread_local! { static OWN: std::cell::RefCell<OwnFonts> = Default::default(); }
// the family name inside a .ttf / .otf file's bytes (None: DirectWrite can't read it as a font), and the file as DirectWrite holds it
fn own_file(bytes: &[u8]) -> Option<(IDWriteFontFile, IDWriteFontCollection, String)> {
    with(|g| unsafe {
        let f5: IDWriteFactory5 = g.dw.cast().ok()?;
        let loader = OWN.with(|o| -> Option<IDWriteInMemoryFontFileLoader> {
            let mut o = o.borrow_mut();
            if o.loader.is_none() { let l = f5.CreateInMemoryFontFileLoader().ok()?; f5.RegisterFontFileLoader(&l).ok()?; o.loader = Some(l); }
            o.loader.clone()
        })?;
        let file = loader.CreateInMemoryFontFileReference(&f5, bytes.as_ptr() as *const _, bytes.len() as u32, None).ok()?; // (no owner: DirectWrite copies the bytes)
        let coll = own_collection(&f5, std::slice::from_ref(&file))?;
        let names = coll.GetFontFamily(0).ok()?.GetFamilyNames().ok()?;
        let (mut at, mut has) = (0u32, windows::core::BOOL(0));
        let _ = names.FindLocaleName(PCWSTR(wide("en-us").as_ptr()), &mut at, &mut has);
        if !has.as_bool() { at = 0; }
        let mut buf = vec![0u16; names.GetStringLength(at).ok()? as usize + 1];
        names.GetString(at, &mut buf).ok()?;
        buf.pop();
        Some((file, coll, String::from_utf16_lossy(&buf)))
    })
}
unsafe fn own_collection(f5: &IDWriteFactory5, files: &[IDWriteFontFile]) -> Option<IDWriteFontCollection> {
    if files.is_empty() { return None; }
    let b = f5.CreateFontSetBuilder().ok()?;
    for f in files { let _ = b.AddFontFile(f); }
    f5.CreateFontCollectionFromFontSet(&b.CreateFontSet().ok()?).ok()?.cast().ok()
}
pub fn font_name(bytes: &[u8]) -> Option<String> { own_file(bytes).map(|f| f.2) }
// duskscape.'s own fonts are now these (key: the hub's file name): the ones already held stay, others are added or dropped
pub fn own_fonts(keep: &[String], add: Option<(&str, &[u8])>) {
    let new = add.and_then(|(k, b)| own_file(b).map(|f| (k.to_string(), f.0)));
    with(|g| OWN.with(|o| unsafe {
        let mut o = o.borrow_mut();
        o.files.retain(|f| keep.contains(&f.0) || f.0.starts_with("builtin:"));
        if let Some(n) = new { if !o.files.iter().any(|f| f.0 == n.0) { o.files.push(n); } }
        let files: Vec<IDWriteFontFile> = o.files.iter().map(|f| f.1.clone()).collect();
        o.coll = g.dw.cast::<IDWriteFactory5>().ok().and_then(|f5| own_collection(&f5, &files));
        if !o.all.is_empty() { FONT_GEN.with(|g| g.set(g.get() + 1)); } // (the font for everything may be the one that just arrived: every window makes its fonts again)
    }));
}
// Style "Neon"'s font, Oxanium (assets\fonts, SIL Open Font License): inside duskscape.exe, handed to DirectWrite the first time Neon is chosen; true: it is there
pub fn builtin_font() -> bool { built_in("builtin:oxanium", include_bytes!("../../assets/fonts/Oxanium.ttf")) }
// duskscape.'s own pixel font (scripts\make-pixel-font.js), on Edit look's font list by this name: handed over the first time something is drawn in it
pub const PIXEL_FONT: &str = "Duskscape Pixel";
fn built_in(key: &str, bytes: &[u8]) -> bool {
    if !own_font_held(key) { let keep: Vec<String> = OWN.with(|o| o.borrow().files.iter().map(|f| f.0.clone()).collect()); own_fonts(&keep, Some((key, bytes))); }
    own_font_held(key)
}
pub fn own_font_held(key: &str) -> bool { OWN.with(|o| o.borrow().files.iter().any(|f| f.0 == key)) }
// the one font for everything; true: it changed (fonts made before are still the old one)
pub fn font_all(name: &str) -> bool { let ch = OWN.with(|o| { let mut o = o.borrow_mut(); if o.all == name { false } else { o.all = name.to_string(); true } }); if ch { FONT_GEN.with(|g| g.set(g.get() + 1)); } ch }
// "One font for everything" changed since this window (who, which one) last asked: true once, and it makes its fonts
// again (the taskbar, menus, previews and backdrops kept the old ones: the choice only reached the main screen)
thread_local! { static FONT_GEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; static FONT_SEEN: std::cell::RefCell<std::collections::HashMap<(&'static str, isize), u32>> = Default::default(); }
pub fn fonts_stale(who: &'static str, id: isize) -> bool { let g = FONT_GEN.with(|g| g.get()); FONT_SEEN.with(|s| s.borrow_mut().insert((who, id), g) != Some(g)) && g != 0 }
// A cover's colour as the accent: dark enough for the white words on buttons filled with it (a grey or pale cover gave
// white on near-white). Its hue is kept; it is only dimmed until white on it has a contrast of about 3 to 1.
pub fn readable(hex6: &str) -> String {
    let c = |i: usize| u8::from_str_radix(hex6.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(128) as f32 / 255.0;
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let (mut r, mut g, mut b) = (c(0), c(2), c(4));
    for _ in 0..40 { if 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b) <= 0.30 { break; } r *= 0.96; g *= 0.96; b *= 0.96; }
    format!("{:02x}{:02x}{:02x}", (r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8)
}
#[test] fn neon_pair_follows_the_cover() {
    let p = |t: &str| pair(&crate::json::J::strict(t).unwrap());
    assert_eq!(p(r##"{"neonPair":"blue","liveAccent":""}"##), ("#2E9BFF".into(), "#FF4FD8".into())); // (no cover: the pair you chose)
    assert_eq!(p(r##"{"neonPair":"capri","liveAccent":"#2050c0"}"##).0, "#2E9BFF"); // (a blue cover: the blue pair)
    assert_eq!(p(r##"{"neonPair":"capri","liveAccent":"#c020c0"}"##), ("#FF4FD8".into(), "#2E9BFF".into())); // (a magenta cover: the blue pair the other way round)
    assert_eq!(p(r##"{"neonPair":"gold","liveAccent":"#808080"}"##).0, "#FFD23F"); // (a grey cover: yours)
    assert_eq!(p(r##"{"neonPair":"cover","liveAccent":"#3a7bd5"}"##).0, "#3a7bd5"); // (today's look)
}
#[test] fn readable_dims_only_pale_colours() { assert_eq!(readable("e8173f"), "e8173f"); let g = readable("e4e4ea"); assert!(g < "a0a0a0".to_string() && g > "808080".to_string(), "{g}"); assert_ne!(readable("ffe000"), "ffe000"); }
// One line of text in a box `max_w` wide, cut with "…" if longer (white-space: nowrap; text-overflow: ellipsis), with
// CSS line-height `line_h`, placed exactly as the web engine (Blink) places it, measured against it: the font's ascent
// and descent are rounded to whole pixels, and the half-leading (line_h - ascent - descent) / 2 is rounded down.
// (layout: only where something is still asked of it or changed in it; else just the letters, ready to draw: DirectWrite holds 17 KB for a layout, however short its text. ink: where its letters start and end in its box, a letter's own side room left out)
#[derive(Clone)]
pub struct Line { pub layout: Option<IDWriteTextLayout>, pub glyphs: Rc<Vec<Glyphs>>, pub width: f32, pub baseline: f32, pub ink: (f32, f32) }
pub struct Glyphs { face: IDWriteFontFace, em: f32, ids: Vec<u16>, wide: Vec<f32>, moved: Vec<DWRITE_GLYPH_OFFSET>, side: windows::core::BOOL, bidi: u32, mode: DWRITE_MEASURING_MODE, at: (f32, f32) }
fn ink_of(l: &IDWriteTextLayout) -> Option<(f32, f32)> { unsafe { l.GetOverhangMetrics().ok().map(|o| (-o.left, l.GetMaxWidth() + o.right)) } }
impl Line {
    pub fn of(layout: IDWriteTextLayout, width: f32, baseline: f32) -> Line { Line { layout: Some(layout), glyphs: Default::default(), width, baseline, ink: (0.0, width) } }
    pub fn ink(&self) -> (f32, f32) { self.layout.as_ref().and_then(ink_of).unwrap_or(self.ink) }
    pub fn centred(&self) { if let Some(l) = &self.layout { unsafe { let _ = l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER); } } } // (a wrapped text, `lines`: a line of its own has nothing to be in the middle of)
    // its letters taken out of the layout, which is let go, before anything in it is coloured or underlined: that is not taken along (one DirectWrite can't hand over: the layout stays)
    fn light(self) -> Line {
        let Some(l) = &self.layout else { return self }; let r = windows::core::ComObject::new(Taker::default());
        if unsafe { l.Draw(None, &r.to_interface::<IDWriteTextRenderer>(), 0.0, 0.0) }.is_err() { return self; }
        Line { ink: ink_of(l).unwrap_or((0.0, self.width)), glyphs: Rc::new(r.0.take()), layout: None, width: self.width, baseline: self.baseline }
    }
}
#[windows::core::implement(IDWriteTextRenderer)] #[derive(Default)] struct Taker(RefCell<Vec<Glyphs>>);
#[allow(non_snake_case)]
impl IDWritePixelSnapping_Impl for Taker_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> windows::core::Result<windows::core::BOOL> { Ok(true.into()) } // (`text` does it, where it draws)
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, m: *mut DWRITE_MATRIX) -> windows::core::Result<()> { unsafe { *m = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() }; } Ok(()) }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> windows::core::Result<f32> { Ok(1.0) }
}
#[allow(non_snake_case)]
impl IDWriteTextRenderer_Impl for Taker_Impl {
    fn DrawGlyphRun(&self, _: *const core::ffi::c_void, x: f32, y: f32, mode: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, _: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: windows::core::Ref<windows::core::IUnknown>) -> windows::core::Result<()> {
        unsafe { let r = &*run; let n = r.glyphCount as usize; let Some(face) = (*r.fontFace).clone() else { return Ok(()) }; if n == 0 { return Ok(()); }
            let all = |p: *const f32| if p.is_null() { vec![] } else { std::slice::from_raw_parts(p, n).to_vec() }; let moved = if r.glyphOffsets.is_null() { vec![] } else { std::slice::from_raw_parts(r.glyphOffsets, n).to_vec() };
            self.0.borrow_mut().push(Glyphs { face, em: r.fontEmSize, ids: std::slice::from_raw_parts(r.glyphIndices, n).to_vec(), wide: all(r.glyphAdvances), moved, side: r.isSideways, bidi: r.bidiLevel, mode, at: (x, y) }); }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: windows::core::Ref<windows::core::IUnknown>) -> windows::core::Result<()> { Ok(()) }
    fn DrawStrikethrough(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: windows::core::Ref<windows::core::IUnknown>) -> windows::core::Result<()> { Ok(()) }
    fn DrawInlineObject(&self, _: *const core::ffi::c_void, x: f32, y: f32, o: windows::core::Ref<IDWriteInlineObject>, side: windows::core::BOOL, rtl: windows::core::BOOL, _: windows::core::Ref<windows::core::IUnknown>) -> windows::core::Result<()> {
        unsafe { o.ok()?.Draw(None, &windows_core::IUnknownImpl::to_interface::<IDWriteTextRenderer>(self), x, y, side.as_bool(), rtl.as_bool(), None) } // (the "…")
    }
}
// Lines already laid out, kept: the same words in the same font and box are not laid out again each frame (most of a
// frame's time on the text-heavy pages). shortcut: keyed by the font and its size, a page has a few hundred lines.
// Each entry carries the tick it was last used; past 500 the older half is dropped (not all, which re-laid every line in one frame). Each takes about 1 KB (`light`), a page draws some 50, and what changes (the time, the song, a box that grows) adds new ones all day.
// (by the font's id: a freed font's address is reused by the next one, and after a font change the old lines, still in the old font, were found again)
thread_local! { static LINES: std::cell::RefCell<(u64, std::collections::HashMap<(u64, u32, String, u32, u32, u32), (Line, u64)>)> = Default::default(); }
pub fn line(f: &Font, text: &str, max_w: f32, line_h: f32, spacing: f32) -> Option<Line> {
    let key = (f.id, f.size.to_bits(), text.to_string(), max_w.to_bits(), line_h.to_bits(), spacing.to_bits());
    if let Some(l) = LINES.with(|c| { let mut c = c.borrow_mut(); c.0 += 1; let n = c.0; c.1.get_mut(&key).map(|e| { e.1 = n; e.0.clone() }) }) { return Some(l); }
    let l = line_own(f, text, max_w, line_h, spacing)?.light();
    LINES.with(|c| {
        let mut c = c.borrow_mut();
        if c.1.len() > 500 { newest(&mut c.1, 250); }
        let n = c.0; c.1.insert(key, (l.clone(), n));
    });
    Some(l)
}
fn newest<K, V>(l: &mut std::collections::HashMap<K, (V, u64)>, n: usize) { if l.len() > n { let mut t: Vec<u64> = l.values().map(|e| e.1).collect(); t.sort_unstable(); let cut = t[t.len() - n]; l.retain(|_, e| e.1 >= cut); } }
// Every few seconds only the lines used since the look before stay, and the `n` used last (main.rs; a page can have near 200, more than `n`, and what is on it is not laid out again each time): a few pages looked at, or the song's time, left hundreds of them for good. One wanted again is laid out anew, 0.01 ms
pub fn few_lines(n: usize) {
    thread_local! { static LOOKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
    LINES.with(|c| { let c = &mut *c.borrow_mut(); let since = LOOKED.replace(c.0); let used = c.1.values().filter(|e| e.1 > since).count(); newest(&mut c.1, n.max(used)); });
    thread_local! { static WRAPPED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; } // (the wrapped ones too: a long song name tries up to 20 widths, each a layout of 17 KB)
    WRAPS.with(|c| { let c = &mut *c.borrow_mut(); let since = WRAPPED.replace(c.0); let used = c.1.values().filter(|e| e.1 > since).count(); newest(&mut c.1, (n / 5).max(used)); });
}
#[cfg(test)] #[test]
fn the_newest_lines_stay() {
    let f = font("Segoe UI", 400, 14.0).unwrap(); let t = std::time::Instant::now(); for n in 0..300 { line(&f, &format!("Line {n} of a page"), 300.0, 20.0, 0.0).unwrap(); } println!("{:.3} ms a line", t.elapsed().as_secs_f64() * 1000.0 / 300.0);
    few_lines(100); assert_eq!(LINES.with(|c| c.borrow().1.len()), 300); // (all used since the look before)
    line(&f, "Line 7 of a page", 300.0, 20.0, 0.0); few_lines(100); LINES.with(|c| { let c = &c.borrow().1; assert_eq!(c.len(), 100); let has = |n: usize| c.keys().any(|k| k.2 == format!("Line {n} of a page")); assert!(has(7) && has(299) && has(201) && !has(200)); }); // (7: asked for again last)
}
// letters drawn without their layout: every pixel as DirectWrite draws the layout it was before (always told to end in "…"), wherever, zoomed, moved or turned; plain, cut, wrapped, in two colours, underlined, with letters the font lacks
#[cfg(test)] #[test] fn letters_without_their_layout_are_the_same() { same_letters(false, 1200); }
#[cfg(test)] #[test] #[ignore] fn letters_without_their_layout_are_the_same_on_the_card() { same_letters(true, 9000); }
#[cfg(test)]
fn same_letters(on_card: bool, tries: usize) {
    let fonts = [("Segoe UI Variable Text", 400, 14.0), ("Segoe UI Variable Display", 800, 47.0), ("Consolas", 700, 11.0), ("Segoe UI", 600, 11.6667), ("Segoe UI Variable Display", 700, 120.0), ("Segoe UI Emoji", 400, 20.0)].map(|(n, w, s)| font(n, w, s).unwrap());
    let words = ["Settings", "A longer line that is cut somewhere, for sure", "\u{5e9}\u{5dc}\u{5d5}\u{5dd} 12 abc", "\u{590f}\u{591c} caf\u{e9} \u{1f3b5} \u{b7} x", "office fjord AVATAR", "Two\nlines", " ", "\u{6771}\u{4eac}\u{306e}\u{591c}\u{3092}\u{8d70}\u{308b} \u{2708} ok", "e\u{301}\u{323}o \u{645}\u{631}\u{62d}\u{628}\u{627}"];
    let mut seed = 7u32; let mut rnd = |n: f32| { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / 16777216.0 * n }; let (mut seen, mut cuts) = (0, 0); let (w, h) = (420u32, 240u32);
    let dc = on_card.then(|| unsafe { card().unwrap().d2.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).unwrap() });
    for k in [1.0f32, 1.25, 1.5] {
        let (bmp, soft) = offscreen(w, h, k).unwrap(); let made = |o| unsafe { dc.as_ref().unwrap().CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0 * k, dpiY: 96.0 * k, bitmapOptions: o, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap() };
        let read = on_card.then(|| made(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)); let rt: ID2D1RenderTarget = match &dc { Some(dc) => unsafe { dc.SetDpi(96.0 * k, 96.0 * k); dc.SetTarget(&made(D2D1_BITMAP_OPTIONS_TARGET)); dc.cast().unwrap() }, None => soft };
        for i in 0..tries / 3 {
            let (f, word) = (&fonts[rnd(6.0) as usize], words[rnd(9.0) as usize]); let (sp, room, lh) = ([0.0, -0.3, 1.5][rnd(3.0) as usize], [60.0, 150.0, 400.0][rnd(3.0) as usize], (f.size * 1.4).ceil()); let kind = i % 6; // (0 to 2: a kept line; the others keep their layout. 3: wrapped, 4: two colours, 5: underlined)
            let make = || if kind == 3 { let (l, n) = lines_own(f, word, room, lh, sp, 2).unwrap(); (l, n) } else { (line_own(f, word, room, lh, sp).unwrap(), 1) }; let ((old, _), (mut new, n)) = (make(), make());
            let mut m = DWRITE_TEXT_METRICS::default(); with(|g| unsafe { cut(g, f, old.layout.as_ref().unwrap(), if kind == 3 { DWRITE_TRIMMING_GRANULARITY_WORD } else { DWRITE_TRIMMING_GRANULARITY_CHARACTER }, &mut m) }).unwrap(); cuts += (new.width > room - 1.0) as usize;
            assert_eq!((m.widthIncludingTrailingWhitespace.min(room), old.ink()), (new.width, new.ink()), "{word:?} {room}"); if kind == 3 { assert_eq!(m.lineCount.clamp(1, 2), n); if room < 400.0 { old.centred(); new.centred(); } }
            for l in [&old, &new] { let some = DWRITE_TEXT_RANGE { startPosition: 1, length: 3 }; if kind == 4 { color_range(&rt, l, 1, 3, hex("#ff4060", 1.0)); } if kind == 5 { unsafe { l.layout.as_ref().unwrap().SetUnderline(true, some).unwrap(); } } }
            if kind < 3 { new = new.light(); assert!(new.layout.is_none()); assert_eq!(old.ink(), new.ink()); }
            let (x, y, a, b, z) = (rnd(30.0), rnd(20.0), rnd(9.0), rnd(9.0), 0.6 + rnd(0.9)); let turn = |d: f32| { let ((s, c), px, py) = (d.to_radians().sin_cos(), 100.0 + a, 80.0 + b); Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: px - c * px + s * py, M32: py - s * px - c * py } }; let zoom = Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: a, M32: b };
            let m = match rnd(12.0) as u32 { 0 | 1 => Matrix3x2::identity(), 2 => Matrix3x2::translation(a, b), 3 => Matrix3x2::translation(0.0, -0.5), 4 => zoom, 5 => turn(90.0), 6 => turn(180.0), 7 => turn(270.0), 8 => Matrix3x2 { M11: 0.0, M12: 1.0, M21: -1.0, M22: 0.0, M31: 200.0 + a, M32: b }, 9 => turn(90.0) * zoom, 10 => turn(rnd(12.0) - 6.0), _ => turn(rnd(360.0)) }; // (8: a quarter turn to the last bit)
            let shot = |l: &Line| unsafe { rt.BeginDraw(); rt.SetTransform(&Matrix3x2::identity()); rt.Clear(None); rt.SetTransform(&m); text(&rt, l, x, y, rgba(255, 255, 255, 0.9)); rt.EndDraw(None, None).unwrap(); let mut px = vec![0u8; (w * h * 4) as usize]; let row = w as usize * 4;
                if let (Some(read), Some(dc)) = (&read, &dc) { read.CopyFromBitmap(None, &dc.GetTarget().unwrap().cast::<ID2D1Bitmap>().unwrap(), None).unwrap(); let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); for (y, to) in px.chunks_mut(row).enumerate() { std::ptr::copy_nonoverlapping(m.bits.add(y * m.pitch as usize), to.as_mut_ptr(), row); } read.Unmap().unwrap(); } else { bmp.CopyPixels(std::ptr::null(), row as u32, &mut px).unwrap(); } px };
            let (p, q) = (shot(&old), shot(&new)); assert!(p == q, "{} {word:?} kind {kind} {k} {x} {y} {m:?}", f.size); seen += p.iter().any(|p| *p != 0) as usize;
        }
    }
    assert!(seen > tries * 3 / 4 && cuts > tries / 10, "{seen} {cuts}");
}
// What does not fit (or only just) ends in "…"
unsafe fn cut(g: &Gfx, f: &Font, l: &IDWriteTextLayout, by: DWRITE_TRIMMING_GRANULARITY, m: &mut DWRITE_TEXT_METRICS) -> Option<()> {
    if f.dots.get().is_none() { let _ = f.dots.set(g.dw.CreateEllipsisTrimmingSign(&f.format).ok()?); }
    l.SetTrimming(&DWRITE_TRIMMING { granularity: by, delimiter: 0, delimiterCount: 0 }, f.dots.get()).ok()?; l.GetMetrics(m).ok()
}
// A line of its own, not shared (for one that gets coloured in parts: color_range sets a brush of one window on it)
pub fn line_own(f: &Font, text: &str, max_w: f32, line_h: f32, spacing: f32) -> Option<Line> {
    with(|g| unsafe {
        let t: Vec<u16> = text.encode_utf16().collect();
        let layout = g.dw.CreateTextLayout(&t, &f.format, max_w.max(1.0), line_h).ok()?;
        layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
        let (a, d) = (f.ascent.round(), f.descent.round());
        let baseline = ((line_h - a - d) / 2.0).floor() + a;
        layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line_h, baseline).ok()?;
        if spacing != 0.0 {
            if let Ok(l1) = layout.cast::<IDWriteTextLayout1>() { let _ = l1.SetCharacterSpacing(0.0, spacing, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: t.len() as u32 }); }
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m).ok()?;
        if m.lineCount > 1 || m.widthIncludingTrailingWhitespace > max_w.max(1.0) - 1.0 { cut(g, f, &layout, DWRITE_TRIMMING_GRANULARITY_CHARACTER, &mut m)?; }
        Some(Line::of(layout, m.widthIncludingTrailingWhitespace.min(max_w), baseline))
    })
}
// Text wrapped onto at most `max_lines` lines `max_w` wide, the last one cut with "…" (-webkit-line-clamp), each line
// `line_h` high as line() places it. Returns the text and how many lines it took.
thread_local! { static WRAPS: std::cell::RefCell<(u64, std::collections::HashMap<(u64, u32, String, u32, u32, u32, u32), ((Line, u32), u64)>)> = Default::default(); }
pub fn lines(f: &Font, text: &str, max_w: f32, line_h: f32, spacing: f32, max_lines: u32) -> Option<(Line, u32)> {
    let key = (f.id, f.size.to_bits(), text.to_string(), max_w.to_bits(), line_h.to_bits(), spacing.to_bits(), max_lines);
    if let Some(l) = WRAPS.with(|c| { let mut c = c.borrow_mut(); c.0 += 1; let n = c.0; c.1.get_mut(&key).map(|e| { e.1 = n; e.0.clone() }) }) { return Some(l); }
    let l = lines_own(f, text, max_w, line_h, spacing, max_lines)?;
    WRAPS.with(|c| {
        let mut c = c.borrow_mut();
        if c.1.len() > 200 { let mut t: Vec<u64> = c.1.values().map(|e| e.1).collect(); t.sort_unstable(); let cut = t[t.len() / 2]; c.1.retain(|_, e| e.1 >= cut); }
        let n = c.0; c.1.insert(key, (l.clone(), n));
    });
    Some(l)
}
fn lines_own(f: &Font, text: &str, max_w: f32, line_h: f32, spacing: f32, max_lines: u32) -> Option<(Line, u32)> {
    with(|g| unsafe {
        let t: Vec<u16> = text.encode_utf16().collect();
        let layout = g.dw.CreateTextLayout(&t, &f.format, max_w.max(1.0), line_h * max_lines as f32).ok()?;
        layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP).ok()?;
        let (a, d) = (f.ascent.round(), f.descent.round());
        let baseline = ((line_h - a - d) / 2.0).floor() + a;
        layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line_h, baseline).ok()?;
        if spacing != 0.0 {
            if let Ok(l1) = layout.cast::<IDWriteTextLayout1>() { let _ = l1.SetCharacterSpacing(0.0, spacing, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: t.len() as u32 }); }
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m).ok()?;
        if m.lineCount >= max_lines || m.widthIncludingTrailingWhitespace > max_w.max(1.0) - 1.0 { cut(g, f, &layout, DWRITE_TRIMMING_GRANULARITY_WORD, &mut m)?; }
        let n = m.lineCount.clamp(1, max_lines);
        Some((Line::of(layout, m.widthIncludingTrailingWhitespace.min(max_w), baseline), n))
    })
}
// The surface's scale (1.25 = 120 dpi), and a length or box snapped to whole screen pixels the way the web engine snaps
// boxes before drawing them (so edges are crisp and land on the same pixels).
pub fn scale_of(rt: &ID2D1RenderTarget) -> f32 { let (mut x, mut y) = (96.0, 96.0); unsafe { rt.GetDpi(&mut x, &mut y) }; x / 96.0 }
pub fn px(v: f32, k: f32) -> f32 { (v * k).round() / k }
pub fn snap(r: D2D_RECT_F, k: f32) -> D2D_RECT_F { D2D_RECT_F { left: px(r.left, k), top: px(r.top, k), right: px(r.right, k), bottom: px(r.bottom, k) } }
// The natural width of a line (no limit), for laying things out before drawing.
thread_local! { static WIDTHS: std::cell::RefCell<std::collections::HashMap<(u64, u32, String, u32), f32>> = Default::default(); } // (only the number kept, not the line)
pub fn width(f: &Font, text: &str, spacing: f32) -> f32 {
    let key = (f.id, f.size.to_bits(), text.to_string(), spacing.to_bits());
    if let Some(w) = WIDTHS.with(|c| c.borrow().get(&key).copied()) { return w; }
    let Some(l) = line_own(f, text, 100000.0, f.size * 2.0, spacing) else { return 0.0 };
    WIDTHS.with(|c| { let mut c = c.borrow_mut(); if c.len() > 2000 { c.clear(); } c.insert(key, l.width); }); l.width
}
// Draw a line with its top at (x, y). Its baseline lands on a whole screen pixel, as the web engine's text does.
pub fn text(rt: &ID2D1RenderTarget, l: &Line, x: f32, y: f32, c: D2D1_COLOR_F) {
    let Some(b) = brush(rt, c) else { return };
    let k = scale_of(rt);
    let y = px(y + l.baseline, k) - l.baseline;
    if let Some(a) = &l.layout { unsafe { rt.DrawTextLayout(v2(x, y), a, &b, D2D1_DRAW_TEXT_OPTIONS_NONE); } return; }
    let mut m = Matrix3x2::identity(); unsafe { rt.GetTransform(&mut m); }
    let (zk, by) = if m.M12 == 0.0 { (m.M22 * k, m.M32) } else if m.M11 == 0.0 { (m.M21 * k, m.M31) } else { (0.0, 0.0) }; // (upright; a quarter turn; at an angle: nothing to snap to)
    for r in l.glyphs.iter() {
        let mut to = y + r.at.1; if zk != 0.0 { to = ((to * zk + by + 0.5).floor() - by) * (1.0 / zk); } // (on a whole pixel also where the window moves, zooms or turns it, by DirectWrite's own sum to the last bit: a letter over 100 px showed even that one. It takes the move for pixels)
        let p = |v: &Vec<f32>| if v.is_empty() { std::ptr::null() } else { v.as_ptr() };
        let run = DWRITE_GLYPH_RUN { fontFace: unsafe { std::mem::transmute_copy(&r.face) }, fontEmSize: r.em, glyphCount: r.ids.len() as u32, glyphIndices: r.ids.as_ptr(), glyphAdvances: p(&r.wide), glyphOffsets: if r.moved.is_empty() { std::ptr::null() } else { r.moved.as_ptr() }, isSideways: r.side, bidiLevel: r.bidi }; // (the face only lent: the run never lets go of it)
        unsafe { rt.DrawGlyphRun(v2(x + r.at.0, to), &run, &b, r.mode); }
    }
}
// Colour one part of a line differently (the accent "." of the logo).
pub fn color_range(rt: &ID2D1RenderTarget, l: &Line, start: u32, len: u32, c: D2D1_COLOR_F) {
    if let Some(b) = brush(rt, c) { if let Some(l) = &l.layout { unsafe { let _ = l.SetDrawingEffect(&b, DWRITE_TEXT_RANGE { startPosition: start, length: len }); } } }
}
#[cfg(test)]
mod speed {
    #[test]
    #[ignore] // cargo test --release -- --ignored --nocapture: how long the Music page's cover shadow takes, both ways
    fn music_shadow_time() {
        let sigma = 45.0f32; let pad = (sigma * 3.0).ceil() as usize; let (w, h) = (400 + 2 * pad, 400 + 2 * pad);
        let m = vec![0.5f32; w * h];
        let t = std::time::Instant::now(); let _ = super::blur_exact(&m, w, h, sigma); let slow = t.elapsed();
        let t = std::time::Instant::now(); let _ = super::blur_mask(m.clone(), w, h, sigma); let fast = t.elapsed();
        println!("exact {slow:?}, fast {fast:?}");
    }
    // a font made again is another font to the kept lines, wherever Windows puts it; its copies are the same one
    #[test]
    fn a_new_font_has_a_new_id() {
        let f = || super::font("Segoe UI", 400, 14.0).unwrap().id; let a = f(); assert_ne!(a, f());
        let b = super::font("Segoe UI", 400, 14.0).unwrap(); assert_eq!(b.clone().id, b.id);
    }
    // a photo with a note how to turn it stands upright, whichever of the 8 ways it was saved
    #[test]
    fn a_photo_is_turned_upright() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        // a 48x32 picture, its four corners red, green, blue and white (a BMP, its rows from the bottom up), saved as a JPEG
        let mut bmp = b"BM".to_vec(); for v in [54u32 + 48 * 32 * 4, 0, 54, 40, 48, 32] { bmp.extend(v.to_le_bytes()); } bmp.extend([1, 0, 32, 0]); bmp.extend([0u8; 24]);
        for y in 0..32 { for x in 0..48 { bmp.extend(match (y >= 16, x < 24) { (true, true) => [0u8, 0, 255, 255], (true, false) => [0, 255, 0, 255], (false, true) => [255, 0, 0, 255], _ => [255; 4] }); } }
        let f = std::env::temp_dir().join(format!("duskscape-turn-{}.jpg", std::process::id()));
        assert!(super::save_small_jpeg(&bmp, 960, &f.to_string_lossy())); let jpg = std::fs::read(&f).unwrap(); let _ = std::fs::remove_file(&f);
        // (where each note puts the stored corners, top left first: Exif's own table)
        for (n, want) in [(1u8, "RGBW"), (2, "GRWB"), (3, "WBGR"), (4, "BWRG"), (5, "RBGW"), (6, "BRWG"), (7, "WGBR"), (8, "GWRB")] {
            let mut b = jpg[..2].to_vec(); b.extend([0xFF, 0xE1, 0, 34]); b.extend(b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0"); b.extend([n, 0, 0, 0, 0, 0, 0]); b.extend(&jpg[2..]);
            let (w, h) = if n > 4 { (32, 48) } else { (48, 32) };
            assert_eq!(super::size_of(&b), Some((w, h)), "{n}");
            for p in [super::decode(&b, None, None).unwrap(), super::decode_cover(&b, w, h).unwrap()] {
                let at = |x: u32, y: u32| { let i = ((y * w + x) * 4) as usize; match (p.px[i] > 128, p.px[i + 1] > 128, p.px[i + 2] > 128) { (false, false, true) => 'R', (false, true, false) => 'G', (true, false, false) => 'B', _ => 'W' } };
                assert_eq!([at(6, 6), at(w - 6, 6), at(6, h - 6), at(w - 6, h - 6)].iter().collect::<String>(), want, "{n}");
            }
        }
    }
    // a theme's screenshot: a picture made smaller and saved fresh as a JPEG
    #[test]
    fn a_small_jpeg_is_made() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let png = crate::hub::util::unb64("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==");
        let f = std::env::temp_dir().join(format!("duskscape-test-{}.jpg", std::process::id()));
        assert!(super::save_small_jpeg(&png, 960, &f.to_string_lossy()));
        let b = std::fs::read(&f).unwrap(); let _ = std::fs::remove_file(&f);
        assert!(b.starts_with(&[0xff, 0xd8, 0xff]));
        assert_eq!(super::size_of(&b), Some((1, 1)));
    }
}

// ---- straight-edged shapes (Style "Neon", neon.rs): a filled or outlined run of points, a picture cut to one, a strip of a picture ----
pub fn poly_geo(pts: &[(f32, f32)], closed: bool) -> Option<ID2D1PathGeometry> {
    if pts.len() < 2 { return None; }
    with(|g| unsafe {
        let geo = g.d2d.CreatePathGeometry().ok()?;
        let s = geo.Open().ok()?;
        s.BeginFigure(v2(pts[0].0, pts[0].1), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
        for p in &pts[1..] { s.AddLine(v2(p.0, p.1)); }
        s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        s.Close().ok()?;
        Some(geo)
    })
}
pub fn poly(rt: &ID2D1RenderTarget, pts: &[(f32, f32)], c: D2D1_COLOR_F) {
    let (Some(geo), Some(b)) = (poly_geo(pts, true), brush(rt, c)) else { return };
    unsafe { rt.FillGeometry(&geo, &b, None); }
}
pub fn poly_line(rt: &ID2D1RenderTarget, pts: &[(f32, f32)], closed: bool, width: f32, c: D2D1_COLOR_F) {
    let (Some(geo), Some(b)) = (poly_geo(pts, closed), brush(rt, c)) else { return };
    unsafe { rt.DrawGeometry(&geo, &b, width, None); }
}
// a picture filling `dest` (object-fit: cover), cut to the shape `pts`
pub fn draw_poly(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, dest: D2D_RECT_F, pts: &[(f32, f32)]) {
    unsafe {
        let s = b.GetSize();
        let props = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
        let (Ok(br), Some(geo)) = (rt.CreateBitmapBrush(b, Some(&props), None), poly_geo(pts, true)) else { return };
        let (dw, dh) = (dest.right - dest.left, dest.bottom - dest.top);
        let k = (dw / s.width).max(dh / s.height);
        br.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: dest.left + (dw - s.width * k) / 2.0, M32: dest.top + (dh - s.height * k) / 2.0 });
        rt.FillGeometry(&geo, &br, None);
    }
}
// the part `src` of a picture, drawn at `dest`
pub fn draw_part(rt: &ID2D1RenderTarget, b: &ID2D1Bitmap, src: D2D_RECT_F, dest: D2D_RECT_F, opacity: f32) {
    unsafe { rt.DrawBitmap(b, Some(&dest), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&src)); }
}

#[cfg(test)]
mod surface_tests {
    use super::*;
    // every soft shadow duskscape. draws, on white (where a difference shows most): the small copy stretched back is within one step of 255 of the full one
    #[test]
    fn a_small_soft_shadow_looks_like_the_full_one() { unsafe {
        let mut bad = 0;
        for (what, w, h, r, blur, a) in [("search, wide", 951.0, 953.0, 0.0, 64.0, 0.65), ("search", 421.0, 953.0, 0.0, 64.0, 0.65), ("scan", 860.0, 501.0, 22.0, 45.0, 1.0), ("closer look", 640.0, 401.0, 20.0, 45.0, 0.67), ("Edit look", 300.0, 611.0, 16.0, 60.0, 0.7),
            ("cover", 191.0, 191.0, 12.0, 30.0, 0.6), ("Music", 401.0, 401.0, 22.0, 90.0, 0.7), ("Music, small", 401.0, 401.0, 22.0, 30.0, 0.6), ("music bar", 880.0, 44.0, 10.0, 26.0, 0.6)] { for k in [1.0f32, 1.25, 1.5] {
            let (w0, h0) = ((w * k) as u32, (h * k) as u32); let c = rgba(0, 0, 0, a); let (full, pad) = box_shadow(w0, h0, r * k, blur * k, c);
            for card in [false, true] { let shot = |small: bool| { let (keep, soft) = offscreen(full.w, full.h, 1.0).unwrap(); let dc = super::card().unwrap().d2.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).unwrap();
                let made = |o| dc.CreateBitmap(D2D_SIZE_U { width: full.w, height: full.h }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap();
                let to = made(D2D1_BITMAP_OPTIONS_TARGET); dc.SetTarget(&to); let rt: ID2D1RenderTarget = if card { dc.cast().unwrap() } else { soft }; let b = if small { soft_shadow(&rt, w0, h0, r * k, blur * k, c, k).map(|(b, p)| { assert_eq!(p, pad as f32 / k); b }) } else { bitmap(&rt, &full, 1.0) }.unwrap();
                rt.BeginDraw(); rt.Clear(Some(&rgba(255, 255, 255, 1.0))); draw(&rt, &b, rect(0.0, 0.0, full.w as f32, full.h as f32), 1.0); rt.EndDraw(None, None).unwrap(); let mut px = vec![0u8; full.px.len()];
                if card { let read = made(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW); read.CopyFromBitmap(None, &to, None).unwrap(); let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); for (y, row) in px.chunks_mut(full.w as usize * 4).enumerate() { std::ptr::copy_nonoverlapping(m.bits.add(y * m.pitch as usize), row.as_mut_ptr(), row.len()); } read.Unmap().unwrap(); }
                else { keep.CopyPixels(std::ptr::null(), full.w * 4, &mut px).unwrap(); } px };
            let (x, y) = (shot(true), shot(false)); let most = x.iter().zip(&y).map(|(a, b)| a.abs_diff(*b)).max().unwrap(); let over = x.iter().zip(&y).filter(|(a, b)| a.abs_diff(**b) > 1).count();
            println!("{what} x{k} card {card}: most {most}, more than 1 in {over} of {}", x.len()); bad += over; }
        } }
        assert_eq!(bad, 0);
    } }
    // what a surface shows now, one pixel (BGRA)
    // brighter and stronger colours, made a strip at a time: every pixel changed once, no seam between two strips, none left out
    #[test]
    fn brighter_in_strips_has_no_seams() { unsafe {
        for (scale, w, h) in [(1.0, 40, 1079), (1.25, 50, 1080), (1.5, 33, 300)] { let (keep, rt) = offscreen(w, h, scale).unwrap(); let all = rect(0.0, 0.0, w as f32 / scale, h as f32 / scale);
            let take = |f: &dyn Fn()| { rt.BeginDraw(); rt.Clear(Some(&rgba(100, 60, 20, 1.0))); f(); rt.EndDraw(None, None).unwrap(); let mut px = vec![0u8; (w * h * 4) as usize]; keep.CopyPixels(std::ptr::null(), w * 4, &mut px).unwrap(); let one = [px[0], px[1], px[2], px[3]]; assert!(px.chunks(4).all(|p| p == one), "{scale}"); one };
            assert_eq!(take(&|| light(&rt, all, 1.5)), [30, 90, 150, 255]); let [b, g, r, a] = take(&|| vivid(&rt, all, 1.5, 1.0)); assert!(r > 110 && b < 10 && g.abs_diff(58) < 4 && a == 255, "{r} {g} {b}"); }
    } }
    fn seen(rt: &ID2D1RenderTarget, x: u32, y: u32) -> [u8; 4] { unsafe {
        let dc: ID2D1DeviceContext = rt.cast().unwrap(); let one = D2D_SIZE_U { width: 1, height: 1 }; let f = rt.GetPixelFormat();
        let step = rt.CreateBitmap(one, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }).unwrap();
        let read = dc.CreateBitmap(one, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap();
        step.CopyFromRenderTarget(None, rt, Some(&D2D_RECT_U { left: x, top: y, right: x + 1, bottom: y + 1 })).unwrap(); read.CopyFromBitmap(None, &step, None).unwrap();
        let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let v = *(m.bits as *const [u8; 4]); read.Unmap().unwrap(); v
    } }
    // (left out by default: it shows a small window, under all others. `cargo test --release still_window -- --ignored`)
    #[test] #[ignore]
    fn a_still_window_gives_its_frame_back_and_still_fades_from_it() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let hwnd = CreateWindowExW(0x0800_0080, wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 40, 40, 200, 100, 0, 0, 0, std::ptr::null()); crate::SetWindowPos(hwnd, 1, 0, 0, 0, 0, 0x0053); // 1: under all others; 0x0053: shown there, not moved, sized or given focus
        let a = surface(hwnd, 200, 100, 1.25).unwrap(); let r = a.rt(); let frame = |red, blue| { r.Clear(Some(&rgba(red, 0, blue, 1.0))); fill(&r, rect(0.0, 0.0, 20.0, 20.0), 0.0, rgba(10, 200, 30, 1.0)); };
        r.BeginDraw(); frame(255, 0); assert!(end(&r)); crate::DwmFlush();
        a.rest_seen(); assert!(a.resting()); std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!a.wake()); r.BeginDraw(); let old = last_frame(&r).unwrap(); assert_eq!(old.GetSize().width, 160.0); frame(0, 255); draw(&r, &old, rect(0.0, 0.0, 160.0, 80.0), 1.0);
        assert_eq!((seen(&r, 5, 5), seen(&r, 150, 50)), ([30, 200, 10, 255], [0, 0, 255, 255])); assert!(end(&r)); // (the frame before the rest, to the pixel)
        r.BeginDraw(); assert!(last_frame(&r).is_some()); frame(0, 255); assert!(end(&r)); a.rest_seen(); a.rest(); assert!(a.wake()); // (covered meanwhile: nothing to fade from, as ever)
    } }
    // the taskbar that hides: Windows takes its frame, what is not drawn on stays empty, and it can turn into an ordinary window and back
    #[test]
    fn a_see_through_window_stays_empty_where_nothing_is_drawn() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let hwnd = CreateWindowExW(0x0800_0080, wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1920, 36, 0, 0, 0, std::ptr::null()); // (a popup never shown)
        for _ in 0..2 {
            crate::layered(hwnd, false); let s = surface(hwnd, 1920, 36, 1.0).unwrap(); assert!(!s.see_through()); let r = s.rt(); r.BeginDraw(); r.Clear(Some(&rgba(255, 0, 0, 1.0))); assert!(end(&r)); drop((s, r));
            crate::layered(hwnd, true); let s = surface_of(hwnd, 1920, 36, 1.0, true).unwrap(); assert!(s.see_through()); let r = s.rt();
            r.BeginDraw(); r.Clear(None); fill(&r, rect(0.0, 0.0, 36.0, 36.0), 18.0, rgba(12, 12, 15, 0.5)); r.EndDraw(None, None).unwrap(); hand_over(&r, hwnd).unwrap();
            r.BeginDraw(); assert_eq!((seen(&r, 100, 18), seen(&r, 0, 0)), ([0; 4], [0; 4])); assert!((127..=128).contains(&seen(&r, 18, 18)[3])); assert!((1..127).contains(&(0..18).map(|x| seen(&r, x, 5)[3]).find(|a| *a > 0).unwrap())); assert!(last_frame(&r).is_some()); assert!(end(&r)); // (its round edge is smooth, not cut)
            r.BeginDraw(); let old = last_frame(&r).unwrap(); r.Clear(None); let all = rect(0.0, 0.0, 1920.0, 36.0); layer(&r, all, 0.25, || fill(&r, all, 0.0, rgba(12, 12, 15, 0.5))); let dc: ID2D1DeviceContext = r.cast().unwrap(); dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_ADD); draw(&r, &old, all, 0.75); dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            assert!((126..=129).contains(&seen(&r, 18, 18)[3]) && (31..=33).contains(&seen(&r, 100, 18)[3])); assert!(end(&r)); // (a crossfade (nbar.rs draw_all): as solid all the way where both frames are, not darker)
            s.rest(); let z = r.GetPixelSize(); assert_eq!((z.width, z.height), (8, 8)); assert!(s.wake() && !s.wake()); r.BeginDraw(); r.Clear(None); fill(&r, rect(1880.0, 0.0, 36.0, 36.0), 18.0, rgba(12, 12, 15, 0.5)); assert!((127..=128).contains(&seen(&r, 1898, 18)[3])); assert!(end(&r)); // (hidden for a while, its frame given back, then up again: all of its size)
        }
        CARD.with(|c| *c.borrow_mut() = None);
    } }
    // the glass bar's blur: a frame drawn with what the ones before left is, to the pixel, one drawn with nothing kept; and what is kept goes when it should
    #[test]
    fn a_kept_blur_looks_like_a_new_one_and_is_let_go() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let kept = || BLURS.with(|b| b.borrow().len());
        for k in [1.0f32, 1.25, 1.5] {
            let hwnd = CreateWindowExW(0, wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1283, 47, 0, 0, 0, std::ptr::null()); // (a popup never shown)
            let s = surface(hwnd, 1283, 47, k).unwrap(); let r = s.rt(); let (w, h) = (1283.0 / k, 47.0 / k); let bar = snap(rect(5.0, 3.0, w - 10.0, h - 6.0), k);
            let frame = |n: u32, blur: f32| { r.BeginDraw(); r.Clear(Some(&rgba((n * 37 % 256) as u8, 20, 90, 1.0))); for i in 0..40 { fill(&r, rect((i * 97 + n * 13) as f32 % w, (i * 7 % 30) as f32, 23.0, 17.0), 5.0, rgba((i * 50 + n) as u8, (n * 90 + i) as u8, (i * 20) as u8, 0.8)); }
                if blur > 0.0 { backdrop_blur_round(&r, bar, blur, 12.0); } let z = r.GetPixelSize();
                let dc: ID2D1DeviceContext = r.cast().unwrap(); let f = r.GetPixelFormat(); let step = r.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES { pixelFormat: f, dpiX: 96.0, dpiY: 96.0 }).unwrap(); step.CopyFromRenderTarget(None, &r, None).unwrap();
                let read = dc.CreateBitmap(z, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: f, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, colorContext: std::mem::ManuallyDrop::new(None) }).unwrap(); read.CopyFromBitmap(None, &step, None).unwrap();
                let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap(); let px: Vec<u8> = (0..z.height).flat_map(|y| std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), z.width as usize * 4).to_vec()).collect(); read.Unmap().unwrap(); assert!(end(&r)); px };
            let new: Vec<_> = (0..12).map(|n| { drop_blurs(r.as_raw() as usize); frame(n, 18.0) }).collect(); assert!(new[0] != new[1] && new[3] != frame(3, 0.0)); assert_eq!(kept(), 0); // (the frame without a blur let it go)
            for n in 0..60 { assert!(frame(n % 12, 18.0) == new[n as usize % 12], "x{k}, frame {n}"); assert_eq!(kept(), 1); }
            let one = || BLURS.with(|b| b.borrow()[0].copy.as_raw()); let was = one(); frame(0, 18.0); assert_eq!(one(), was); frame(0, 24.0); assert_eq!(kept(), 1); // (kept, not made again; another blur takes its place)
            give_back(); assert_eq!(kept(), 0); frame(0, 18.0); s.rest(); assert_eq!(kept(), 0); s.wake(); frame(0, 18.0); s.resize(1200, 40); assert_eq!(kept(), 0); s.resize(1283, 47); assert!(frame(5, 18.0) == new[5]);
            let (_keep, soft) = offscreen(200, 50, k).unwrap(); soft.BeginDraw(); backdrop_blur(&soft, rect(0.0, 0.0, 100.0, 30.0), 18.0); assert!(end(&soft)); assert_eq!(kept(), 1); // (a picture in memory keeps none)
            drop((s, r)); assert_eq!(kept(), 0);
        }
    } }
    #[test]
    fn a_surface_keeps_its_frame_and_its_pictures_when_memory_is_given_back() { unsafe {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let window = || CreateWindowExW(0, wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 200, 100, 0, 0, 0, std::ptr::null()); // (a popup never shown)
        let (a, b) = (surface(window(), 200, 100, 1.25).unwrap(), surface(window(), 200, 100, 1.0).unwrap()); let (ra, rb) = (a.rt(), b.rt());
        assert_eq!(scale_of(&ra), 1.25);
        let pic = bitmap(&ra, &Px { w: 1, h: 1, px: vec![10, 20, 30, 255] }, 1.0).unwrap();
        for r in [&ra, &rb] { r.BeginDraw(); r.Clear(Some(&rgba(255, 0, 0, 1.0))); draw(r, &pic, rect(0.0, 0.0, 20.0, 20.0), 1.0); assert!(end(r)); } // (one picture, both windows)
        give_back();
        for r in [&ra, &rb] { r.BeginDraw(); assert_eq!((seen(r, 5, 5), seen(r, 150, 50)), ([10, 20, 30, 255], [0, 0, 255, 255])); assert!(last_frame(r).is_some()); draw(r, &pic, rect(50.0, 0.0, 20.0, 20.0), 1.0); assert_eq!(seen(r, 66, 5), [10, 20, 30, 255]); assert!(end(r)); }
        a.resize(300, 150); assert_eq!((ra.GetPixelSize().width, scale_of(&ra)), (300, 1.25)); ra.BeginDraw(); ra.Clear(Some(&rgba(0, 255, 0, 1.0))); assert_eq!(seen(&ra, 299, 149), [0, 255, 0, 255]); assert!(end(&ra));
        a.rest(); assert!(a.resting()); assert!(a.wake() && !a.wake()); let z = ra.GetPixelSize(); assert_eq!((z.width, z.height), (300, 150)); ra.BeginDraw(); draw(&ra, &pic, rect(0.0, 0.0, 20.0, 20.0), 1.0); assert_eq!(seen(&ra, 5, 5), [10, 20, 30, 255]); assert!(end(&ra)); // (rested, then drawn on again: its size and pictures are still there)
        CARD.with(|c| *c.borrow_mut() = None); rb.BeginDraw(); assert!(!end(&rb)); // (the connection was let go: lost, so its window makes a new surface)
        drop((a, b)); assert!(CHAINS.with(|c| c.borrow().is_empty()));
    } }
}
