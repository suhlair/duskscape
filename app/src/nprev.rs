// ---- perch2's strip of window previews above the taskbar, drawn with Direct2D (was pages\preview.html). One card per
// window of the hovered app: on top a row that shows with the mouse (snap layouts, nsnap.rs, and a × to close it), the
// live picture, which Windows itself draws over the dark box in the middle (DwmRegisterThumbnail, in open below), and
// the title under it. The card sizes are CARD_* in win32.rs. The strip shows and goes at once (its fade lagged and could stick half see-through) and never takes focus.
use crate::anim::mix;
use crate::gfx::{self, hex, rect, Font};
use crate::json::J;
use crate::nsnap::LAYOUTS;
use crate::{net, Msg};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use tao::event::{ElementState, MouseButton, WindowEvent};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::Window;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget};

pub const ID: usize = 2000; // its answers from the hub (Msg::Net)
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Hit { Card(usize), Close(usize), Media(usize), Snap(usize, usize), Dead(usize) } // Snap: which card, which layout
pub const MUSIC_ROW: f32 = 48.0; // the music buttons' row under the cards (Spotify's preview), its height
pub static UP: AtomicBool = AtomicBool::new(false); // the strip is on screen: the bar then swaps it to the next icon at once
const W: f32 = crate::CARD_W as f32;
const H: f32 = crate::CARD_H as f32;
const GAP: f32 = crate::CARD_GAP as f32;
const TOP: f32 = crate::CARD_TITLE as f32; // the buttons' row above the picture
const TITLE: f32 = 32.0; // the title's row under it
const ICON: f32 = 48.0; // a window Windows has no picture of: its program's icon, this big

struct Card {
    h: isize, title: String, exe: String,
    thumb: isize,    // Windows' live picture of it (0: it gave none, the icon shows)
    minimised: bool, // its picture is the last one Windows kept, if any: the icon sits under it in case there is none
}
pub struct Preview {
    pub window: Window, pub hwnd: isize, proxy: EventLoopProxy<Msg>, rt: Option<(gfx::Surface, f32, (u32, u32))>, own_edge: bool, // own_edge: Windows 10, which has no edge for it (new)
    cards: Vec<Card>, accent: D2D1_COLOR_F, fonts: Option<(Font, Font)>,
    pub monitor: usize, // the taskbar it is over: windows snap onto that monitor
    music: Option<bool>, // Spotify's preview: the music buttons, and whether it plays (for play / pause)
    mouse: Option<(f32, f32)>, hover: Option<Hit>, down: Option<Hit>,
    icon_bytes: HashMap<String, Vec<u8>>, icons: HashMap<String, Option<ID2D1Bitmap>>, // programs' icons by exe: as the hub sent them, and made for this surface
}

impl Preview {
    pub fn new(target: &EventLoopWindowTarget<Msg>, proxy: EventLoopProxy<Msg>, show: bool) -> Preview {
        let (window, hwnd) = crate::nbar::native_window(target, "duskscape. preview", crate::Rect { l: 0, t: 0, r: 240, b: 190 }, crate::Kind::Preview, show);
        if show { unsafe { crate::ShowWindow(hwnd, crate::SW_HIDE) }; }
        // Windows 11 rounds the window itself, smoothly, with a thin edge in the strip's own border colour: the strip was a
        // square window with a rounded line drawn inside it, so its corners showed
        // (Windows 10 knows neither: a square strip, and draw_all draws the edge)
        let own_edge = unsafe { let (round, edge) = (2u32, 0x0031_2b2bu32); crate::DwmSetWindowAttribute(hwnd, 33, &round, 4); crate::DwmSetWindowAttribute(hwnd, 34, &edge, 4) != 0 };
        let p = Preview { window, hwnd, proxy, rt: None, own_edge, cards: vec![], accent: hex("#e8173f", 1.0), fonts: None, monitor: 0, music: None, mouse: None, hover: None, down: None,
            icon_bytes: HashMap::new(), icons: HashMap::new() };
        p.load_look();
        p
    }
    pub fn load_look(&self) { net::ask(&self.proxy, ID, "settings", "/settings".into(), false, 0); }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) {
        if what == "media" { let j = J::parse(&String::from_utf8_lossy(&body)); if j != J::Null && self.music.is_some() { self.music = Some(j.get("playing").truthy()); self.window.request_redraw(); } }
        if what == "settings" { let s = J::parse(&String::from_utf8_lossy(&body)); if s != J::Null { self.accent = gfx::accent(&s); self.window.request_redraw(); } }
        if let Some(exe) = what.strip_prefix("icon:") { if !body.is_empty() { self.icon_bytes.insert(exe.to_string(), body); self.icons.remove(exe); self.window.request_redraw(); } else if self.icon_bytes.get(exe).is_some_and(|b| b.is_empty()) { self.icon_bytes.remove(exe); } } // (no answer: asked again the next time)
    }
    // a window's shape (size) fitted in the middle of card n's picture box, in screen dots
    fn fitted(n: usize, k: f64, size: &crate::Size) -> crate::Rect {
        let a = Self::pic(n);
        let (ax, ay, aw, ah) = (a.left as f64 * k, a.top as f64 * k, (a.right - a.left) as f64 * k, (a.bottom - a.top) as f64 * k);
        let fit = (aw / size.cx as f64).min(ah / size.cy as f64);
        let (w, h) = (size.cx as f64 * fit, size.cy as f64 * fit);
        crate::Rect { l: (ax + (aw - w) / 2.0) as i32, t: (ay + (ah - h) / 2.0) as i32, r: (ax + (aw + w) / 2.0) as i32, b: (ay + (ah + h) / 2.0) as i32 }
    }
    fn set_cards(&mut self, cards: Vec<Card>, music: bool) {
        // an icon for each window that may have no picture (asked once per program)
        for c in cards.iter().filter(|c| (c.thumb == 0 || c.minimised) && !c.exe.is_empty()) {
            if !self.icon_bytes.contains_key(&c.exe) { self.icon_bytes.insert(c.exe.clone(), vec![]); net::ask(&self.proxy, ID, &format!("icon:{}", c.exe), format!("/exeicon?p={}", net::enc(&c.exe)), false, 0); }
        }
        self.cards = cards;
        self.hover = None; if let Some((x, y)) = self.mouse { let h = self.hit(x, y); self.set_hover(h); } // (the mouse may already be on the new cards)
        self.music = music.then_some(self.music.unwrap_or(false));
        if music { net::ask(&self.proxy, ID, "media", "/media".into(), false, 0); }
        self.window.request_redraw();
    }
    // Show these windows (handle, title, program) over a taskbar on `monitor`, at that bar's scale. main.rs sizes and
    // places the strip right after. Windows draws each live picture itself, fitted into its card's dark box; a window
    // also in the last strip keeps its picture, so nothing blinks.
    pub fn open(&mut self, wins: Vec<(isize, String, String)>, music: bool, monitor: usize, scale: f64) {
        let mut old: HashMap<isize, isize> = self.cards.iter().filter(|c| c.thumb != 0).map(|c| (c.h, c.thumb)).collect();
        let mut cards = vec![];
        for (i, (h, title, exe)) in wins.into_iter().enumerate() {
            let mut thumb = old.remove(&h).unwrap_or(0);
            unsafe {
                if thumb == 0 && crate::DwmRegisterThumbnail(self.hwnd, h, &mut thumb) != 0 { thumb = 0; }
                let mut size = crate::Size { cx: 0, cy: 0 };
                if thumb != 0 && (crate::DwmQueryThumbnailSourceSize(thumb, &mut size) != 0 || size.cx <= 0 || size.cy <= 0) { crate::DwmUnregisterThumbnail(thumb); thumb = 0; }
                if thumb != 0 {
                    // the window's shape fitted inside the card's picture box
                    let props = crate::ThumbProps { flags: 0x1 | 0x4 | 0x8, dest: Self::fitted(i, scale, &size), source: crate::Rect::default(), opacity: 255, visible: 1, client_only: 0 }; // where | opacity | visible
                    crate::DwmUpdateThumbnailProperties(thumb, &props);
                }
            }
            cards.push(Card { h, title, exe, thumb, minimised: unsafe { crate::IsIconic(h) } != 0 });
        }
        for t in old.into_values() { unsafe { crate::DwmUnregisterThumbnail(t) }; }
        self.monitor = monitor;
        UP.store(true, Relaxed);
        self.set_cards(cards, music);
    }
    // Hide it and let go of the pictures (main.rs waits a moment first, so the mouse can move up onto it)
    pub fn close(&mut self) { self.gone(); }
    fn gone(&mut self) {
        for c in self.cards.iter_mut().filter(|c| c.thumb != 0) { unsafe { crate::DwmUnregisterThumbnail(c.thumb) }; c.thumb = 0; }
        unsafe { crate::ShowWindow(self.hwnd, crate::SW_HIDE) };
        UP.store(false, Relaxed);
    }
    // the three music buttons (back, play / pause, skip), centred under the cards
    fn media(&self, i: usize) -> gfx::Rect {
        let w = 9.0 + self.cards.len() as f32 * (W + GAP) + 1.0;
        let x0 = (w - (3.0 * 52.0 + 2.0 * 10.0)) / 2.0;
        rect(x0 + i as f32 * 62.0, 9.0 + H + 6.0, 52.0, 36.0)
    }

    fn card(i: usize) -> gfx::Rect { rect(1.0 + GAP + i as f32 * (W + GAP), 1.0 + GAP, W, H) } // the strip's 1px border + 8px padding
    fn pic(i: usize) -> gfx::Rect { let c = Self::card(i); rect(c.left + 8.0, c.top + TOP, W - 16.0, H - TOP - TITLE) } // where the live picture goes
    fn close_box(i: usize) -> gfx::Rect { let c = Self::card(i); rect(c.right - 1.0 - 5.0 - 24.0, c.top + 1.0 + 5.0, 24.0, 24.0) }
    fn snap_box(i: usize, j: usize) -> gfx::Rect { let c = Self::card(i); rect(c.left + 7.0 + j as f32 * 23.0, c.top + 8.0, 20.0, 20.0) }
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let inside = |r: gfx::Rect| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        if self.music.is_some() { if let Some(i) = (0..3).find(|&i| inside(self.media(i))) { return Some(Hit::Media(i)); } }
        (0..self.cards.len()).find_map(|i| if inside(Self::close_box(i)) { Some(Hit::Close(i)) } else if let Some(j) = (0..LAYOUTS.len()).find(|&j| inside(Self::snap_box(i, j))) { Some(Hit::Snap(i, j)) } else if inside(rect(Self::card(i).left, Self::card(i).top, W, TOP)) { Some(Hit::Dead(i)) } /* the buttons' row: a click that misses the buttons does nothing */ else if inside(Self::card(i)) { Some(Hit::Card(i)) } else { None })
    }
    pub fn on_window_event(&mut self, e: &WindowEvent) {
        match e {
            WindowEvent::CursorEntered { .. } => { let _ = self.proxy.send_event(Msg::PreviewKeep); } // the mouse made it up here: stay open
            WindowEvent::CursorLeft { .. } => { self.mouse = None; self.set_hover(None); let _ = self.proxy.send_event(Msg::PreviewOff); }
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                let (x, y) = ((position.x / k) as f32, (position.y / k) as f32);
                self.mouse = Some((x, y)); let h = self.hit(x, y); self.set_hover(h);
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => match state {
                ElementState::Pressed => self.down = self.hover,
                ElementState::Released => {
                    if self.down.is_some() && self.down == self.hover {
                        let send = |m: Msg| { let _ = self.proxy.send_event(m); };
                        match self.hover {
                            Some(Hit::Close(i)) if i < self.cards.len() => { send(Msg::Close(self.cards[i].h)); if self.cards.len() > 1 { self.drop_card(i); } else { self.gone(); } } // (hidden here: main.rs ignores PreviewOff while the mouse is on the strip)
                            Some(Hit::Card(i)) if i < self.cards.len() => send(Msg::Show(self.cards[i].h)),
                            Some(Hit::Snap(i, j)) if i < self.cards.len() => send(Msg::Snap(self.cards[i].h, j, self.monitor)),
                            Some(Hit::Media(i)) => {
                                let c = ["prev", "toggle", "next"][i];
                                if i == 1 { self.music = self.music.map(|p| !p); self.window.request_redraw(); } // the icon switches at once
                                net::ask(&self.proxy, ID, "sent", format!("/media/{c}"), true, 0);
                                for ms in [400, 1000] { net::ask(&self.proxy, ID, "media", "/media".into(), false, ms); } // then what Windows says
                            }
                            _ => {}
                        }
                    }
                    self.down = None;
                }
                _ => {}
            },
            _ => {}
        }
    }
    // × on a card: that card goes, the others close up and the strip gets narrower (still centred), so several can be closed in a row
    fn drop_card(&mut self, i: usize) {
        let c = self.cards.remove(i);
        if c.thumb != 0 { unsafe { crate::DwmUnregisterThumbnail(c.thumb) }; }
        // the Spotify window was the one closed: its music row has no window left to belong to, so hide the strip (as the last card does)
        if self.music.is_some() && !self.cards.iter().any(|c| c.exe.to_lowercase().ends_with("\\spotify.exe")) { self.gone(); return; }
        let k = self.window.scale_factor();
        unsafe {
            for (n, c) in self.cards.iter().enumerate().skip(i).filter(|(_, c)| c.thumb != 0) { // later cards moved left: their pictures too
                let mut size = crate::Size { cx: 0, cy: 0 };
                if crate::DwmQueryThumbnailSourceSize(c.thumb, &mut size) != 0 || size.cx <= 0 || size.cy <= 0 { continue; }
                crate::DwmUpdateThumbnailProperties(c.thumb, &crate::ThumbProps { flags: 0x1, dest: Self::fitted(n, k, &size), source: crate::Rect::default(), opacity: 255, visible: 1, client_only: 0 });
            }
            let mut r = crate::Rect { l: 0, t: 0, r: 0, b: 0 };
            if crate::GetWindowRect(self.hwnd, &mut r) != 0 {
                let dw = ((W + GAP) as f64 * k).round() as i32;
                crate::SetWindowPos(self.hwnd, 0, r.l + match crate::edge() { 2 => 0, 3 => dw, _ => dw / 2 }, r.t, r.r - r.l - dw, r.b - r.t, 0x0004 | 0x0010); // keep order, don't take focus
            }
        }
        self.mouse = None; self.hover = None; // (the cards moved under a still mouse: the next move says where it is, so a click without moving can't hit the wrong card)
        self.window.request_redraw();
    }
    // the card under the mouse (and the card itself while over its buttons) lights up over .12s, as the CSS transitions
    fn set_hover(&mut self, h: Option<Hit>) {
        if h == self.hover { return; }
        self.hover = h; self.window.request_redraw();
    }
    // how lit a spot is: a card while the mouse is on it or on one of its buttons, a button while the mouse is on it (anim.rs)
    fn level(&self, h: Hit) -> f32 {
        let card_of = |h: Option<Hit>| match h { Some(Hit::Card(i) | Hit::Close(i) | Hit::Snap(i, _) | Hit::Dead(i)) => Some(Hit::Card(i)), _ => None };
        let lit = if matches!(h, Hit::Card(_)) { card_of(self.hover) == Some(h) } else { self.hover == Some(h) };
        crate::anim::to(("prev.hv", h), if lit { 1.0 } else { 0.0 }, crate::nbar::FADE)
    }

    // hidden: its frame's memory goes back, once a minute (main.rs), so going along the icons does not make it again each time
    pub fn rest(&self) { if let Some((s, ..)) = self.rt.as_ref().filter(|_| !UP.load(Relaxed)) { s.rest(); } }
    pub fn paint(&mut self) {
        if !UP.load(Relaxed) { return; }
        crate::anim::begin(crate::anim::PREV, 0, false); // (the cards' hover glows are the strip's own)
        let k = self.window.scale_factor() as f32;
        let size = self.window.inner_size();
        let px = (size.width.max(1), size.height.max(1));
        if self.rt.as_ref().map_or(true, |r| r.1 != k) { self.rt = gfx::surface(self.hwnd, px.0, px.1, k).map(|t| (t, k, px)); self.icons.clear(); } // (pictures belong to the old surface)
        let Some((hrt, _, was)) = self.rt.clone() else { return };
        if was != px { hrt.resize(px.0, px.1); if let Some(r) = self.rt.as_mut() { r.2 = px; } }
        hrt.wake();
        let rt = hrt.rt();
        if !self.draw_all(&rt, px, k) { self.rt = None; self.icons.clear(); self.window.request_redraw(); }
        if crate::anim::active(crate::anim::PREV) { self.window.request_redraw(); } // (the cards' hover glows, which used to stop half way)
    }
    fn icon(&mut self, rt: &ID2D1RenderTarget, exe: &str, k: f32) -> Option<ID2D1Bitmap> {
        if !self.icons.contains_key(exe) {
            let side = (ICON * k).round() as u32;
            let b = self.icon_bytes.get(exe).filter(|b| !b.is_empty()).and_then(|b| gfx::decode(b, Some((side, side)), None)).and_then(|p| gfx::bitmap(rt, &p, k));
            self.icons.insert(exe.to_string(), b);
        }
        self.icons.get(exe).cloned().flatten()
    }
    fn draw_all(&mut self, rt: &ID2D1RenderTarget, px: (u32, u32), k: f32) -> bool {
        if gfx::fonts_stale("prev", 0) { self.fonts = None; }
        if self.fonts.is_none() { self.fonts = gfx::font("Segoe UI Variable Text", 600, 13.0).zip(gfx::font("Segoe UI Variable Text", 400, 15.0)); }
        if self.fonts.is_none() { return true; }
        let icons: Vec<Option<ID2D1Bitmap>> = (0..self.cards.len()).map(|i| { let c = &self.cards[i]; if c.thumb != 0 && !c.minimised { return None; } let exe = c.exe.clone(); self.icon(rt, &exe, k) }).collect();
        let Some(fonts) = &self.fonts else { return true };
        let (w, h) = (px.0 as f32 / k, px.1 as f32 / k);
        unsafe { rt.BeginDraw(); }
        // the strip: #0c0c0f, a 1px border with rounded top corners and no bottom edge
        gfx::fill(rt, rect(0.0, 0.0, w, h), 0.0, hex("#0c0c0f", 1.0));
        if self.own_edge { gfx::border(rt, rect(0.0, 0.0, w, h), 0.0, hex("#2b2b31", 1.0)); } // (on Windows 11 its edge and round corners are Windows' own: see new())
        for (i, card) in self.cards.iter().enumerate() {
            let c = gfx::snap(Self::card(i), k);
            let t = self.level(Hit::Card(i));
            gfx::fill(rt, c, 10.0, mix(hex("#17171b", 1.0), hex("#1f1f25", 1.0), t));
            gfx::border(rt, c, 10.0, mix(hex("#2b2b31", 1.0), self.accent, t));
            // the picture's box: Windows draws the live picture over it; with none to draw, the program's icon shows
            let p = gfx::snap(Self::pic(i), k);
            gfx::fill(rt, p, 6.0, hex("#0c0c0f", 1.0));
            if let Some(b) = &icons[i] { gfx::draw(rt, b, gfx::snap(rect((p.left + p.right - ICON) / 2.0, (p.top + p.bottom - ICON) / 2.0, ICON, ICON), k), if card.minimised { 0.7 } else { 1.0 }); }
            // the row above it, only with the mouse on the card: a button per snap layout (a little screen with the
            // window's part filled in), and the ×
            let snap_on = match self.hover { Some(Hit::Snap(ci, j)) if ci == i => Some(j), _ => None };
            if t > 0.0 {
                for (j, (_, part)) in LAYOUTS.iter().enumerate() {
                    let b = gfx::snap(Self::snap_box(i, j), k);
                    let u = self.level(Hit::Snap(i, j));
                    gfx::fill(rt, b, 5.0, D2D1_COLOR_F { a: 0.16 * u * t, ..hex("#ffffff", 1.0) });
                    let s = gfx::snap(rect(b.left + 3.0, b.top + 5.0, 14.0, 10.0), k); // the little screen
                    let ink = mix(hex("#a3a3ab", t), hex("#ffffff", t), u);
                    gfx::border(rt, s, 2.0, D2D1_COLOR_F { a: 0.55 * t, ..ink });
                    gfx::fill(rt, gfx::snap(rect(s.left + 2.0 + 10.0 * part[0], s.top + 2.0 + 6.0 * part[1], 10.0 * part[2], 6.0 * part[3]), k), 1.0, mix(ink, D2D1_COLOR_F { a: t, ..self.accent }, u));
                }
                // the ×: accent with a white × while the mouse is on it
                let x = gfx::snap(Self::close_box(i), k);
                let u = self.level(Hit::Close(i));
                gfx::fill(rt, x, 7.0, D2D1_COLOR_F { a: u * t, ..self.accent });
                let lh = 18.0; // font: inherit gives it the page line height 1.2 (x 15px)
                if let Some(l) = gfx::line(&fonts.1, "×", 100.0, lh, 0.0) { gfx::text(rt, &l, x.left + (24.0 - l.width) / 2.0, x.top + (24.0 - lh) / 2.0, mix(hex("#a3a3ab", t), hex("#ffffff", t), u)); }
            }
            // the title under the picture, cut with "…"; over a snap button it says what that button does
            let (says, ink) = match snap_on { Some(j) => (format!("Snap: {}", LAYOUTS[j].0), hex("#ffffff", 1.0)), None => (card.title.clone(), hex("#f5f5f6", if card.minimised { 0.6 } else { 1.0 })) };
            if let Some(l) = gfx::line(&fonts.0, &says, W - 2.0 - 20.0, TITLE - 2.0, 0.0) { gfx::text(rt, &l, c.left + 1.0 + 10.0, c.bottom - TITLE, ink); }
        }
        if let Some(playing) = self.music {
            for (i, icon) in [crate::nbar::PREV, if playing { crate::nbar::PAUSE } else { crate::nbar::PLAY }, crate::nbar::NEXT].into_iter().enumerate() {
                let b = gfx::snap(self.media(i), k);
                let u = self.level(Hit::Media(i));
                gfx::fill(rt, b, 10.0, mix(hex("#17171b", 1.0), D2D1_COLOR_F { a: 1.0, ..self.accent }, u));
                gfx::border(rt, b, 10.0, mix(hex("#2b2b31", 1.0), self.accent, u));
                gfx::svg(rt, icon, b.left + (52.0 - 20.0) / 2.0, b.top + (36.0 - 20.0) / 2.0, 20.0, mix(hex("#d4d4d8", 1.0), hex("#ffffff", 1.0), u));
            }
        }
        gfx::end(rt)
    }
    // The snapshot check's cards: a window with the mouse on its first snap button (its live picture is only the dark
    // box here), and a minimised one Windows has no picture of (its icon).
    pub fn sample(&mut self) {
        let card = |h, title: &str, exe: &str, minimised| Card { h, title: title.into(), exe: exe.into(), thumb: 0, minimised };
        self.set_cards(vec![card(1, "Spotify Premium", "", false), card(2, "A much longer window title that will not fit in the card", "C:\\Windows\\explorer.exe", true)], true);
        self.hover = Some(Hit::Snap(0, 0));
    }
    pub fn snapshot(&mut self, file: &str) -> bool {
        let k = self.window.scale_factor() as f32;
        let css = (GAP + self.cards.len() as f32 * (W + GAP), H + 2.0 * GAP + if self.music.is_some() { MUSIC_ROW } else { 0.0 });
        let px = ((css.0 * k).round() as u32, (css.1 * k).round() as u32);
        let Some((bmp, rt)) = gfx::offscreen(px.0, px.1, k) else { return false };
        self.draw_all(&rt, px, k) && gfx::save_png(&bmp, file)
    }
}
