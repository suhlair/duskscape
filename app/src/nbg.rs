// ---- perch2's backdrop on every monitor duskscape. is NOT on, drawn with Direct2D (was pages\bg.html). Copies that page:
// duskscape.'s background (colour, wallpaper, accent glow) and one small icon button, "Move duskscape. here".
// Right-click: Windows' own desktop menu. The Windows key with the mouse on this monitor opens the search here (nsearch.rs).
use crate::gfx::{self, hex, rect, Font, Line};
use crate::json::J;
use crate::{net, Msg};
// (animations: anim.rs)
use tao::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use tao::keyboard::{Key, ModifiersState};
use tao::window::CursorIcon;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::Window;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget};

pub struct Backdrop {
    pub window: Window, pub hwnd: isize, pub monitor: usize, pub id: usize,
    proxy: EventLoopProxy<Msg>, size_px: (u32, u32), rt: Option<(gfx::Surface, f32)>,
    s: J, wall: crate::nwall::Wall, grain: Option<ID2D1Bitmap>, font: Option<Font>,
    art_v: String, art_bytes: Vec<u8>, glow: Option<ID2D1Bitmap>, // the album cover's soft glow as on Home
    mouse: Option<(f32, f32)>, hover: bool, fade: crate::anim::Fade, down: bool, // fade: another cover or look crossfades in (anim.rs)
    pub search: crate::nsearch::Search, mods: ModifiersState,
    // the pieces you placed on your other monitors (Edit look; page "mon"): what they show comes from the main screen (npieces.rs)
    decor: crate::ndecor::Decor, wg: crate::nwidgets::Widgets, spots: std::cell::RefCell<Vec<crate::neditor::Spot>>, icons: std::collections::HashMap<String, (Vec<u8>, Option<ID2D1Bitmap>)>,
    does: Vec<(D2D_RECT_F, String)>, press: Option<String>, seen: u64, minute: u16, pub behind: bool, covered: bool, owed: bool, drawn: Option<std::time::Instant>, // does: what a click where does; owed: a new picture or look the taskbar below has not been handed yet
}

impl Backdrop {
    pub fn new(target: &EventLoopWindowTarget<Msg>, monitor: usize, id: usize, r: crate::Rect, proxy: EventLoopProxy<Msg>, show: bool) -> Backdrop {
        let (window, hwnd) = crate::nbar::native_window(target, &format!("duskscape. background {monitor}"), r, crate::Kind::Backdrop, show);
        let b = Backdrop { window, hwnd, monitor, id, proxy, size_px: ((r.r - r.l) as u32, (r.b - r.t) as u32), rt: None, s: J::Null,
            art_v: String::new(), art_bytes: vec![], glow: None, wall: Default::default(), grain: None, font: None, mouse: None, hover: false, fade: Default::default(), down: false, search: crate::nsearch::Search::new(), mods: ModifiersState::empty(),
            decor: Default::default(), wg: crate::nwidgets::Widgets::new(), spots: Default::default(), icons: Default::default(), does: vec![], press: None, seen: 0, minute: 99, behind: false, covered: false, owed: true, drawn: None };
        b.load_look();
        b
    }
    pub fn load_look(&self) { net::ask(&self.proxy, self.id, "settings", "/settings".into(), false, 0); } // paint() in bg.html
    pub fn shows_video(&self, slot: usize) -> bool { crate::nwall::shows(&self.s, true, slot) } // (the main screen's video, or its own: a monitor with none or only a picture has no use for frames)
    // duskscape. moved here and this backdrop went to the monitor it left
    pub fn set_monitor(&mut self, monitor: usize, r: crate::Rect) {
        self.monitor = monitor; self.size_px = ((r.r - r.l) as u32, (r.b - r.t) as u32);
        self.rt = None; self.wall.forget(); self.grain = None; self.glow = None; self.search.forget(); self.forget_pieces();
        let _ = self.window.set_title(&format!("duskscape. background {monitor}"));
        self.owed = true; self.window.request_redraw();
    }
    // ---- the search on this monitor ----
    fn forget_pieces(&mut self) { self.decor.forget(); for i in self.icons.values_mut() { i.1 = None; } }
    // the Windows key: open (in front), or shut if it is already open and in front
    pub fn toggle_search(&mut self, was_front: bool) {
        if self.search.open && was_front { self.search.open = false; self.window.request_redraw(); let _ = self.proxy.send_event(Msg::Pin(false)); return; }
        if self.search.open { self.window.request_redraw(); return; }
        let a = self.search.show(""); self.run_search(a);
    }
    fn run_search(&mut self, acts: Vec<crate::nsearch::Action>) {
        use crate::nsearch::Action;
        for a in acts { match a {
            Action::Redraw => self.window.request_redraw(),
            Action::Ask(what, path, post) => net::ask(&self.proxy, if what.starts_with("s:opened:") { crate::nhome::ID } else { self.id }, &what, path, post, 0), // (couldn't open it: the main screen says so)
            Action::Send(what, path, body) => { // (a setting is taken at once, as nhome.rs does: the next click must not start from the old list)
                if path == "/settings" { if let Some(J::Obj(f)) = J::strict(&body) { for (k, v) in f { self.s = self.s.clone().set(&k, v); } self.fade.ask(0.3); self.owed = true; self.window.request_redraw(); } }
                let (proxy, id) = (self.proxy.clone(), self.id); std::thread::spawn(move || { let b = net::send(&path, true, &body).unwrap_or_default(); let _ = proxy.send_event(Msg::Net(id, what, b)); });
            }
            Action::Close { pin: false } => { self.search.open = false; self.window.request_redraw(); let _ = self.proxy.send_event(Msg::Pin(false)); let _ = self.proxy.send_event(Msg::MinimizeAll); } // a click beside the panel: only the backdrop is left
            a @ (Action::Close { .. } | Action::Opened(_)) => { self.search.open = false; self.window.request_redraw(); let _ = self.proxy.send_event(Msg::Pin(false)); if let Action::Opened(m) = a { let _ = self.proxy.send_event(Msg::Net(crate::nhome::ID, "p:toast".into(), m.into_bytes())); } } // (back behind everything; what is opening: said on the main screen, as Toast below)
            Action::Home(job) => { self.search.open = false; self.window.request_redraw(); let _ = self.proxy.send_event(Msg::Pin(false)); let _ = self.proxy.send_event(Msg::HomeJob(job)); } // (the setup, Settings, a scan: on the main screen)
            Action::Toast(m) => { let _ = self.proxy.send_event(Msg::Net(crate::nhome::ID, "p:toast".into(), m.into_bytes())); } // (messages show on the main screen)
            Action::AppsTab | Action::EditLook | Action::Dialog(..) | Action::Menu(..) => {} // (none come from a search)
        } }
        if !self.search.open { self.window.set_cursor_icon(CursorIcon::Default); } // (the hand stayed after a click on a result)
    }
    // the mouse and keys while it is open: all of them are the search's
    fn search_event(&mut self, e: &WindowEvent) -> bool {
        match e {
            WindowEvent::ModifiersChanged(m) => { self.mods = *m; false }
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                let m = ((position.x / k) as f32, (position.y / k) as f32);
                let p = crate::pads(k as f32); self.mouse = Some(m); self.search.mouse = Some((m.0 - p[0], m.1 - p[1]));
                let a = self.search.mouse_move(); self.run_search(a);
                self.window.set_cursor_icon(if self.search.hand_cursor() { CursorIcon::Hand } else { CursorIcon::Default });
                true
            }
            WindowEvent::CursorLeft { .. } => { self.search.mouse = None; self.window.request_redraw(); true }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                let a = self.search.wheel(d); self.run_search(a); true
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let p = crate::pads(self.window.scale_factor() as f32); self.search.mouse = self.mouse.map(|m| (m.0 - p[0], m.1 - p[1])); // (just opened, the mouse not moved since: it still had the place from the last time it was open)
                if *state == ElementState::Pressed { self.search.press(self.mods.shift_key()); } else { let a = self.search.release(&self.s); self.run_search(a); }
                true
            }
            WindowEvent::MouseInput { .. } => true,
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if matches!(event.logical_key, Key::Shift | Key::Control | Key::Alt | Key::Super) { return true; }
                let key = crate::ncontrols::key_name(&event.logical_key, event.physical_key, self.mods);
                if event.repeat && key == "Enter" { return true; } // (a held Enter must not be the second "click again")
                let ctrl = self.mods.control_key();
                let text = event.text.filter(|t| !(ctrl && !self.mods.alt_key()) && !t.is_empty() && !t.chars().any(char::is_control)); // (as nhome.rs: letters typed, the rest keys)
                let a = match text { Some(t) => self.search.typed(t), None => self.search.key(&key, ctrl, self.mods.shift_key()) };
                self.run_search(a);
                true
            }
            WindowEvent::ReceivedImeText(t) => { let a = self.search.typed(t); self.run_search(a); true }
            _ => false,
        }
    }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) {
        if let Some(w) = what.strip_prefix("s:") { // the search's answers (and "+ Add": the settings changed)
            if w == "pinned" { self.load_look(); }
            let a = self.search.on_net(what, body); self.run_search(a); return;
        }
        match what {
            "settings" => {
                let s = J::parse(&String::from_utf8_lossy(&body)); if s == J::Null { return; }
                // the cover now playing on duskscape.'s screen fills this one too
                let art = s.get("liveView").get("art").str().to_string();
                let glow_look = |s: &J| s.get("beta").has_str("nowplaying");
                if art != self.art_v || glow_look(&s) != glow_look(&self.s) || (s.get("coverDetail") != self.s.get("coverDetail") || s.get("coverBright") != self.s.get("coverBright")) {
                    let same = art == self.art_v && !self.art_bytes.is_empty();
                    if (!same || glow_look(&s) != glow_look(&self.s)) && !crate::nrings::flows(&s, true) { self.fade.ask(0.5); } // (not for the Background sliders: each step faded from the last, a trail of after-images)
                    self.art_v = art.clone(); self.glow = None;
                    if same { self.window.request_redraw(); } else if art.is_empty() { self.art_bytes.clear(); self.window.request_redraw(); } else { net::ask(&self.proxy, self.id, &format!("art:{art}"), format!("/art?v={art}"), false, 0); }
                }
                let look = |s: &J| s.clone().set("liveView", J::Null).set("homeLight", J::Null).set("wallAsciiSize", J::Null).set("wallAsciiVivid", J::Null).set("wallVivid", J::Null).set("coverDetail", J::Null).set("coverBright", J::Null).set("liveAccent", if crate::nrings::flows(s, true) { J::Null } else { s.get("liveAccent").clone() }); // (the cover's detail and brightness: redrawn above, no fade; liveView is Home's page and music bar: a page change there is not a new look here; the cover has its own fade above)
                if ["wallAsciiSize", "wallAsciiVivid", "wallVivid", "homeLight"].iter().any(|k| s.get(k) != self.s.get(k)) { self.window.request_redraw(); } // (sliders too: no fade)
                if self.s == J::Null || look(&s) != look(&self.s) { if self.s != J::Null { self.fade.ask(0.3); } self.owed = true; self.window.request_redraw(); } // (another look: it crossfades in)
                self.s = s;
                self.icons.retain(|_, i| !i.0.is_empty()); // (an icon whose answer came back empty is asked for again)
                { let a: Vec<String> = std::env::args().collect(); for w in a.windows(3).filter(|w| w[0] == "--set") { self.s = self.s.clone().set(&w[1], if w[2].starts_with('[') { J::parse(&w[2]) } else { J::Str(w[2].clone()) }); } } // (the snapshot check: "--set decor [...]")
            }
            w if w.starts_with("ed:pic:") => { self.decor.has_pic(&w[7..], &body); self.window.request_redraw(); }
            w if w.starts_with("ed:font:") => { self.decor.has_font(&w[8..], &body, &self.s); self.window.request_redraw(); }
            w if w.starts_with("icon:") => { self.icons.insert(w[5..].into(), (body, None)); self.window.request_redraw(); }
            w if w.starts_with("wall/") => { if self.wall.on_net(w, body) { self.owed = true; self.fade.ask(0.8); self.window.request_redraw(); } } // (the background's picture or next slide: crossfades in)
            w if w.starts_with("art:") => { if w[4..] != self.art_v { return; } if body.is_empty() { self.art_v.clear(); return; } if !crate::nrings::flows(&self.s, true) { self.fade.ask(0.5); } self.art_bytes = body; self.glow = None; self.window.request_redraw(); }
            _ => {}
        }
    }
    fn css(&self) -> (f32, f32, f32) { let k = self.window.scale_factor() as f32; (self.size_px.0 as f32 / k, self.size_px.1 as f32 / k, k) }
    // the taskbar's room at the left, top and right, and what is left between
    fn inner(&self) -> ([f32; 3], f32, f32) { let (w, h, k) = self.css(); let p = crate::pads(k); (p, w - p[0] - p[2], h - p[1]) }
    // the button: a small faint screen icon at top 12px, right 16px (only the icon reacts to the mouse); its words,
    // "Move duskscape. here", slide out to its left while it is hovered
    fn button(&mut self) -> Option<(D2D_RECT_F, D2D_RECT_F, Option<Line>)> {
        if gfx::fonts_stale("bg", self.monitor as isize) { self.font = None; }
        if self.font.is_none() { self.font = gfx::font("Segoe UI Variable Text", 400, 13.0); }
        let f = self.font.as_ref()?; // (no font loadable: skip this frame instead of panicking)
        let lh = f.ascent.round() + f.descent.round();
        let l = gfx::line(f, "Move duskscape. here", 1000.0, lh, 0.0);
        let tw = l.as_ref().map_or(0.0, |l| l.width);
        let (p, w, _) = self.inner();
        let icon = rect(p[0] + w - 16.0 - 34.0, p[1] + 12.0, 34.0, 34.0);
        Some((icon, rect(icon.left - 8.0 - (tw + 24.0), icon.top + (34.0 - (lh + 12.0)) / 2.0, tw + 24.0, lh + 12.0), l))
    }
    pub fn on_window_event(&mut self, e: &WindowEvent) {
        if let WindowEvent::ModifiersChanged(m) = e { self.mods = *m; }
        if self.search.open && self.search_event(e) { return; }
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                self.mouse = Some(((position.x / k) as f32, (position.y / k) as f32));
                self.update_hover();
            }
            WindowEvent::CursorLeft { .. } => { self.mouse = None; self.update_hover(); }
            WindowEvent::MouseInput { state, button, .. } => match (state, button) {
                (ElementState::Pressed, MouseButton::Left) => { self.down = self.hover; self.press = if self.hover { None } else { self.piece_at() }; }
                (ElementState::Released, MouseButton::Left) => {
                    if let Some(p) = self.press.take().filter(|p| Some(p) == self.piece_at().as_ref()) { let _ = self.proxy.send_event(Msg::Net(crate::nhome::ID, format!("mon:{p}"), vec![])); } // (the main screen does it)
                    if self.down && self.hover { // remembered for next start, then the app window does the actual move
                        let (proxy, m) = (self.proxy.clone(), self.monitor);
                        std::thread::spawn(move || { let _ = net::send("/settings", true, &format!("{{\"monitor\":{m}}}")); let _ = proxy.send_event(Msg::Move(m)); });
                    }
                    self.down = false;
                }
                (ElementState::Released, MouseButton::Right) => { let _ = self.proxy.send_event(Msg::Net(crate::nhome::ID, "mon:menu".into(), vec![])); } // (the main screen owns the menu; it opens at the mouse)
                _ => {}
            },
            WindowEvent::MouseWheel { delta, .. } => { // (over a to-do list: it scrolls in its box, as on Home)
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                let over = self.mouse.is_some_and(|(x, y)| self.wg.spots.iter().any(|(r, h)| *h == crate::nwidgets::Hit::List && x >= r.left && x < r.right && y >= r.top && y < r.bottom));
                if over && self.wg.wheel(d) { self.window.request_redraw(); }
            }
            _ => {}
        }
    }
    fn piece_at(&self) -> Option<String> { let (x, y) = self.mouse?; self.does.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|d| d.1.clone()) }
    // The pieces of this monitor, placed on the main screen's size: grown or shrunk to this one, in its middle
    fn pieces(&mut self, rt: &ID2D1RenderTarget, acc: D2D1_COLOR_F) -> Vec<crate::nsearch::Action> {
        let (p, w, h) = self.inner();
        self.does.clear(); self.wg.spots.clear();
        if !self.decor.has(&self.s, "mon", "") { return vec![]; }
        let (song, home, games) = crate::npieces::share(|s| { self.seen = s.v; (s.song.clone(), s.home, s.games.clone()) });
        self.wg.copy(); self.spots.borrow_mut().clear();
        self.minute = crate::nhome::local_time().minute;
        let z = if home.0 > 0.0 { (w / home.0).min(h / home.1) } else { 1.0 };
        let (ox, oy) = if home.0 > 0.0 { (p[0] + (w - home.0 * z) / 2.0, p[1] + (h - home.1 * z) / 2.0) } else { (p[0], p[1]) };
        let mut acts = vec![];
        for id in self.decor.list(&self.s).iter().filter(|d| d.get("page").str() == "mon" && d.get("t").str() == "app").map(|d| d.get("app").str().to_string()) {
            match self.icons.get_mut(&id) { // (its picture, asked for once)
                None => { self.icons.insert(id.clone(), (vec![], None)); acts.push(crate::nsearch::Action::Ask(format!("icon:{id}"), format!("/icons/{id}.png"), false)); }
                Some((b, bmp)) => if bmp.is_none() && !b.is_empty() { *bmp = gfx::decode(b, None, None).and_then(|p| gfx::bitmap(rt, &p, 1.0)); }
            }
        }
        unsafe { rt.SetTransform(&gfx::Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: ox, M32: oy }); }
        for under in [true, false] {
            let icon = |id: &str| self.icons.get(id).and_then(|i| i.1.clone()).map(|b| (b, games.iter().any(|g| g == id)));
            acts.extend(self.decor.draw(rt, &self.s, "mon", under, &self.spots, &icon, &mut crate::ndecor::Live { wg: &mut self.wg, song: &song, acc, caret: None }));
        }
        let run = crate::anim::on() && song.get("playing").truthy();
        for &(m, r, acc, o) in &self.decor.viz { unsafe { rt.SetTransform(&m); } if run { crate::nwall::listen(); } crate::nhome::dots_draw(rt, &crate::nhome::Viz { m, r, rad: 0.0, acc, clip: None, bare: true, o }, run); }
        unsafe { rt.SetTransform(&gfx::Matrix3x2::identity()); }
        use crate::nwidgets::Hit as W;
        let at = |r: &D2D_RECT_F| D2D_RECT_F { left: ox + r.left * z, right: ox + r.right * z, top: oy + r.top * z, bottom: oy + r.bottom * z };
        for s in &mut self.wg.spots { s.0 = at(&s.0); } // (where they are on this screen: the wheel looks here too)
        self.does = self.decor.clicks.iter().map(|c| (at(&c.0), c.1.clone())).chain(self.wg.spots.iter().filter_map(|s| match s.1 { W::Tick(i) => Some((s.0, format!("tick#{i}"))), W::Remove(i) => Some((s.0, format!("remove#{i}"))), _ => None })).collect();
        if self.decor.has(&self.s, "mon", "stat") { crate::npieces::share(|s| s.seen = Some(std::time::Instant::now())); }
        acts
    }
    // when a piece here next has something new to draw by itself (a GIF, the visualizer): the event loop wakes for it
    pub fn next_wake(&self) -> Option<std::time::Instant> {
        if self.covered || crate::SCREEN_OFF.load(std::sync::atomic::Ordering::Relaxed) { return None; }
        let viz = (self.decor.has(&self.s, "mon", "viz") && crate::anim::on() && crate::npieces::share(|s| s.song.get("playing").truthy())).then(|| self.drawn.unwrap_or_else(std::time::Instant::now) + std::time::Duration::from_millis(33));
        [viz, self.decor.next].into_iter().flatten().min()
    }
    fn update_hover(&mut self) {
        self.window.set_cursor_icon(if self.piece_at().is_some() { CursorIcon::Hand } else { CursorIcon::Default });
        let Some((r, _, _)) = self.button() else { return };
        let now = self.mouse.is_some_and(|(x, y)| x >= r.left && x < r.right && y >= r.top && y < r.bottom);
        if now != self.hover { self.hover = now; self.window.request_redraw(); }
    }
    fn level(&self) -> f32 { crate::anim::to(("bg.hv", self.id), if self.hover { 1.0 } else { 0.0 }, 0.15) }
    pub fn tick(&mut self) {
        if crate::SCREEN_OFF.load(std::sync::atomic::Ordering::Relaxed) { return; } // (the screens are off: main.rs has it drawn again when they come on)
        if let Some((t, _)) = self.rt.as_ref().filter(|_| !self.behind && self.drawn.is_some_and(|d| d.elapsed().as_secs() >= 10)) { t.rest_seen(); } // (as Home's rest_still)
        if self.search.tick() || self.search.open && self.search.caret_on != self.search.blink() { self.window.request_redraw(); } // (its "Click again" runs out; its text cursor blinks)
        if self.fade.holds() && self.behind && !self.search.open { self.fade.reset(); } // (covered: nothing is drawn, so nothing would let it go)
        if crate::anim::active(crate::anim::of(crate::anim::BACK, self.monitor)) || self.fade.holds() { self.window.request_redraw(); }
        if self.next_wake().is_some_and(|t| std::time::Instant::now() >= t) { self.decor.next = None; self.drawn = Some(std::time::Instant::now()); self.window.request_redraw(); }
        if self.decor.has(&self.s, "mon", "") && (self.seen != crate::npieces::share(|s| s.v) || self.minute != crate::nhome::local_time().minute) { self.seen = crate::npieces::share(|s| s.v); self.minute = crate::nhome::local_time().minute; self.window.request_redraw(); } // (a new reading, song, task or minute)
        if self.wall.lost() { self.owed = true; if self.rt.as_ref().is_some_and(|t| !gfx::ours(&t.0.rt())) { self.rt = None; } self.window.request_redraw(); } // (as Home)
        if self.wall.tick(&self.s, true, &self.proxy, self.id, self.hwnd) && (!self.behind || self.search.open) { self.window.request_redraw(); } } // (covered: a moving background asked for a frame on every turn, none was drawn, and that was the next turn; main.rs has it drawn once uncovered) // (the background: a new slide, or its next frame while it moves) // (a hover or a crossfade on its way: its next frame)

    pub fn rest(&mut self) { self.search.rest(); if let Some((t, _)) = self.rt.as_ref().filter(|_| self.behind && !self.search.open) { t.rest(); self.wall.rest(&self.s, true); } } // (covered: gfx.rs `rest`)
    pub fn paint(&mut self) {
        let (wpx, hpx) = self.size_px;
        let k = self.window.scale_factor() as f32;
        if self.rt.as_ref().map_or(true, |r| r.1 != k) { self.rt = gfx::surface(self.hwnd, wpx, hpx, k).map(|t| (t, k)); self.wall.forget(); self.grain = None; self.glow = None; self.search.forget(); self.forget_pieces(); self.fade.reset(); crate::nhome::ATLAS.with(|a| a.borrow_mut().clear()); } // (the visualizer's columns too: a new surface can get a freed one's address)
        let Some((hrt, _)) = self.rt.clone() else { return };
        let owed = std::mem::take(&mut self.owed) && crate::nwall::bar_sees(&self.s, true);
        if !self.search.open && (self.behind || hrt.covered()) { self.fade.reset(); self.covered = true; if !owed { return; } } else { self.covered = false; } // (the search: always drawn; so is a new picture, once: the taskbar carries on what was last drawn here)
        self.drawn = Some(std::time::Instant::now());
        if hrt.wake() { self.fade.reset(); }
        let rt = hrt.rt();
        if !self.draw_all(&rt, k) { self.rt = None; self.window.request_redraw(); crate::bar_log("backdrop: graphics surface lost, made again"); }
    }
    fn draw_all(&mut self, rt: &ID2D1RenderTarget, k: f32) -> bool {
        let (w, h, _) = self.css();
        if self.grain.is_none() { self.grain = gfx::bitmap(rt, &gfx::grain_tile(), 1.0); }
        // the whole screen this backdrop is on, the taskbar's strip included: Home and the taskbar measure the glow over
        // that too, so the backdrop runs on into the bar below with no edge
        let fh = crate::to_screen_end(self.hwnd, k, h);
        let Some((r, label, line)) = self.button() else { return true };
        unsafe { rt.BeginDraw(); }
        crate::anim::begin(crate::anim::of(crate::anim::BACK, self.monitor), self.id, false);
        self.fade.glitch = gfx::neon_style(&self.s); // (Style "Neon": a glitch where the others crossfade)
        self.fade.begin(rt, ("bg.fade", self.id), false);
        // the background, as bg.html's body (its top layer listed first there, drawn last here)
        let all = rect(0.0, 0.0, w, h);
        let acc = gfx::accent(&self.s);
        let tall = if crate::nwall::bar_sees(&self.s, true) { fh } else { h }; // (the taskbar carries it on)
        let px = (self.size_px.0, (tall * k).round() as u32); let lit = (crate::nwall::vivid(&self.s, "home", false), crate::nhome::home_light(&self.s, "home")); /* (the two sliders are for every monitor) */ let there = self.wall.ready(rt, w, tall, fh, &self.s, px, true, true, lit);
        if there { unsafe { rt.PushAxisAlignedClip(&rect(0.0, 0.0, 0.0, 0.0), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); } } // (as Home: its background is there already)
        gfx::fill(rt, all, 0.0, gfx::back(&self.s));
        // (Neon: stars and two shards, as Home; over the height duskscape.'s taskbar draws them at, nbar.rs, or the lower shard broke where the two meet)
        if gfx::neon_style(&self.s) { crate::neon::backdrop(rt, w, if self.s.get("extras").has_str("taskbar") { h.max(fh - 1.0 / k) } else { h }, 0.0, gfx::second(&self.s)); }
        let walled = self.wall.under(rt, w, tall, &self.s, px, true, self.hwnd, self.monitor); // (nwall.rs: the picture, slideshow or video you chose)
        if self.s != J::Null && !gfx::solid(&self.s) { // (Solid: the flat colour alone, as Home)
            if crate::nwall::tinted(&self.s, true) { gfx::radial(rt, all, 0.82 * w, 0.52 * fh, 0.6 * w, 0.75 * fh, D2D1_COLOR_F { a: 0.42, ..acc }, 0.7); }
            // the album glow and the dark layer over it, exactly as Home (looks.css)
            if !walled { // (a background you chose: no album glow over it)
            if self.glow.is_none() && !self.art_bytes.is_empty() { // softGlow(cover, the Music-page look), as nhome.rs
                self.glow = gfx::decode_small(&self.art_bytes).map(|p| gfx::album_glow(&p, self.s.get("beta").has_str("nowplaying"), gfx::detail_sigma(self.s.get("coverDetail")), self.s.get("coverBright").num())).and_then(|g| gfx::bitmap(rt, &g, 1.0));
            }
                if let Some(gl) = &self.glow { gfx::draw_smooth(rt, gl, rect(0.0, 0.0, w, fh), 1.0); } gfx::fill(rt, all, 0.0, hex("#0710137a", 1.0));
            }
        }
        self.wall.over(rt, w, tall, &self.s); if there { unsafe { rt.PopAxisAlignedClip(); } } self.wall.rain(rt, w, fh, &self.s, true); // (rain: the whole screen, as the taskbar draws it, or drops were cut off at the bar)
        self.wall.front(rt, w, tall);
        let piece_acts = self.pieces(rt, acc);
        // the button: just a faint icon (30%); hovered (.15s) it gets its box and an accent edge, and its words fade in beside it
        let t = self.level();
        let sr = gfx::snap(r, k);
        // (at rest only the icon shows, one shape: drawn at 30% itself, not through a layer on every frame)
        if t == 0.0 { gfx::svg(rt, SCREEN_ICON, sr.left + 7.0, sr.top + 7.0, 20.0, hex("#f5f5f6", 0.3)); } else { gfx::layer(rt, sr, 0.3 + 0.7 * t, || {
            gfx::fill(rt, sr, 10.0, hex("#17171b", t));
            gfx::border(rt, sr, 10.0, D2D1_COLOR_F { a: t, ..acc });
            gfx::svg(rt, SCREEN_ICON, sr.left + 7.0, sr.top + 7.0, 20.0, hex("#f5f5f6", 1.0));
        }); }
        if t > 0.0 {
            let lr = gfx::snap(D2D_RECT_F { left: label.left + 6.0 * (1.0 - t), right: label.right + 6.0 * (1.0 - t), ..label }, k);
            gfx::layer(rt, lr, t, || {
                gfx::fill(rt, lr, 8.0, hex("#17171b", 0.92));
                gfx::border(rt, lr, 8.0, hex("#2b2b31", 1.0));
                if let Some(l) = &line { gfx::text(rt, l, lr.left + 12.0, lr.top + 6.0, hex("#f5f5f6", 1.0)); }
            });
        }
        if let Some(g) = &self.grain { gfx::tile(rt, g, all, 0.0, 0.02); }
        let mut acts: Vec<crate::nsearch::Action> = vec![];
        if self.search.open {
            let bg = if self.s == J::Null { hex("#0b0b0d", 1.0) } else { hex(self.s.get("bg").str(), 1.0) };
            self.search.caret_on = self.search.blink();
            let (p, w, h) = self.inner(); gfx::BASE.set((p[0], p[1])); gfx::shift(rt, 0.0, 0.0);
            acts = self.search.draw(rt, w, h, 0.0, bg, acc, &self.s);
            gfx::BASE.set((0.0, 0.0)); gfx::shift(rt, 0.0, 0.0);
        }
        self.fade.end(rt, ("bg.fade", self.id), all);
        let ok = gfx::end(rt);
        acts.extend(piece_acts);
        if !acts.is_empty() { self.run_search(acts); }
        ok
    }
    // For checking it against bg.html without showing anything.
    pub fn snapshot(&mut self, file: &str) -> bool {
        let k = self.window.scale_factor() as f32;
        let Some((bmp, rt)) = gfx::offscreen(self.size_px.0, self.size_px.1, k) else { return false };
        self.wall.forget(); self.grain = None;
        let ok = self.draw_all(&rt, k) && gfx::save_png(&bmp, file);
        self.wall.forget(); self.grain = None;
        ok
    }
}
// a screen on its stand with an arrow pointing into it ("come here"), 24x24
const SCREEN_ICON: &str = "M3 4H21V16H3Z M4.5 5.5V14.5H19.5V5.5Z M11.25 16H12.75V19H11.25Z M8.5 19H15.5V20.5H8.5Z M11.25 7H12.75V10.3H14.6L12 13.2L9.4 10.3H11.25Z";
