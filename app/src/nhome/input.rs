// ---- The main screen's mouse and keyboard: what a click, a key, the wheel and a drag do, and which panel gets them first (a part of nhome.rs) ----
use super::*;

impl Home {
    // the mouse while a closer look is open: all of it is the card's (a click outside shuts it)
    pub(super) fn sheet_event(&mut self, e: &WindowEvent) -> bool {
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                let m = ((position.x / k) as f32 - self.pads[0], (position.y / k) as f32 - self.pads[1]);
                self.mouse = Some(m); self.near_top(); self.sheet.mouse = Some(m); self.window.request_redraw();
                self.window.set_cursor_icon(if self.sheet.hand_cursor() { CursorIcon::Hand } else { CursorIcon::Default });
                true
            }
            WindowEvent::CursorLeft { .. } => { self.sheet.mouse = None; self.window.request_redraw(); true }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                if self.sheet.wheel(d) { self.window.request_redraw(); }
                true
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if *state == ElementState::Pressed { self.sheet.press(); } else { let a = self.sheet.release(); self.run_search(a); }
                true
            }
            WindowEvent::MouseInput { .. } => true,
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && event.logical_key == Key::Escape => { self.sheet.close(); self.window.request_redraw(); true }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => true, // (no other key reaches the page behind)
            _ => false,
        }
    }
    // the mouse while the setup or the scan results are open: all of it is the card's (the setup over the scans)
    // the quick tour has the mouse and the keys while it is up
    fn tour_event(&mut self, e: &WindowEvent) -> bool {
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor(); let m = ((position.x / k) as f32 - self.pads[0], (position.y / k) as f32 - self.pads[1]);
                self.mouse = Some(m); self.hover = None; self.tour.mouse = Some(m); self.window.set_cursor_icon(if self.tour.hand_cursor() { CursorIcon::Hand } else { CursorIcon::Default });
            }
            WindowEvent::CursorLeft { .. } => self.tour.mouse = None,
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => if *state == ElementState::Pressed { self.tour.press() } else { self.tour.release() },
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => self.tour.key(&crate::ncontrols::key_name(&event.logical_key, event.physical_key, self.mods)),
            WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::KeyboardInput { .. } | WindowEvent::ReceivedImeText(_) => {}
            _ => return false,
        }
        if !self.tour.open() { self.window.set_cursor_icon(CursorIcon::Default); self.peeks(); self.fade.ask(0.25); }
        self.window.request_redraw(); true
    }
    pub(super) fn card_event(&mut self, e: &WindowEvent) -> bool {
        let setup = self.setup.open;
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                let m = ((position.x / k) as f32 - self.pads[0], (position.y / k) as f32 - self.pads[1]);
                self.mouse = Some(m); self.near_top(); self.window.request_redraw();
                let hand = if setup { self.setup.mouse = Some(m); self.setup.hand_cursor() } else { self.scan.mouse = Some(m); self.scan.hand_cursor() };
                self.window.set_cursor_icon(if hand { CursorIcon::Hand } else { CursorIcon::Default });
                true
            }
            WindowEvent::CursorLeft { .. } => { self.setup.mouse = None; self.scan.mouse = None; self.window.request_redraw(); true }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                if if setup { self.setup.wheel(d) } else { self.scan.wheel(d) } { self.window.request_redraw(); }
                true
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if *state == ElementState::Pressed { if setup { self.setup.press() } else { self.scan.press() } }
                else {
                    let a = if setup { self.setup.release(&self.s) } else { self.scan.release() };
                    self.run_search(a);
                }
                true
            }
            WindowEvent::MouseInput { .. } => true,
            WindowEvent::KeyboardInput { event, .. } if setup && *self.s.get("setupDone") != J::Bool(false) && event.state == ElementState::Pressed && event.logical_key == Key::Escape => { // Esc closes the list opened from Settings; never the first run
                self.setup.open = false; self.window.request_redraw(); true
            }
            WindowEvent::KeyboardInput { event, .. } if !setup && event.state == ElementState::Pressed && event.logical_key == Key::Escape => { self.scan.close(); self.window.request_redraw(); true }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => true, // (no other key reaches the page behind)
            _ => false,
        }
    }
    // the mouse on Settings or Tweaks: theirs where they have something under it
    pub(super) fn page_event(&mut self, e: &WindowEvent) -> bool {
        if matches!(e, WindowEvent::MouseWheel { .. } | WindowEvent::MouseInput { .. }) && self.pages.mouse != self.mouse { self.pages.mouse = self.mouse; self.pages.mouse_move(); } // (the page came under a mouse held still)
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                let m = ((position.x / k) as f32 - self.pads[0], (position.y / k) as f32 - self.pads[1]);
                self.pages.mouse = Some(m);
                if self.pages.mouse_move() {
                    if let Some((k, v)) = self.pages.dragged() { if *self.s.get(k) != v { self.s = self.s.clone().set(k, v); self.glow = None; } } // (Settings > Background's sliders: the picture follows the mouse, as the volume does)
                    self.window.request_redraw();
                }
                if !self.pages.over() || self.vol_drag.is_some() || self.seek_drag { return false; } // (the music bar's slider is held: it keeps the mouse)
                self.mouse = Some(m); self.near_top();
                if self.hover.take().is_some() { self.window.request_redraw(); }
                self.window.set_cursor_icon(if self.pages.hand_cursor() { CursorIcon::Hand } else { CursorIcon::Default });
                true
            }
            WindowEvent::CursorLeft { .. } => { self.pages.mouse = None; self.window.request_redraw(); false }
            WindowEvent::MouseWheel { delta, .. } if self.pages.mouse.is_some_and(|m| m.1 >= 68.0) => {
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                if self.pages.wheel(d) { self.window.request_redraw(); }
                true
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } if self.pages.over() => { self.pages.press(); true }
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } if self.pages.blur() => { self.window.request_redraw(); false } // (a click beside a box being typed in: saved)
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } if self.pages.pressed() => { let a = self.pages.release(&self.s); self.run_search(a); true }
            _ => false,
        }
    }
    // the mouse and keys while Edit look is open: all of them are the editor's (nothing on the page is used meanwhile)
    pub(super) fn edit_event(&mut self, e: &WindowEvent) -> bool {
        let a = match e {
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                let m = ((position.x / k) as f32 - self.pads[0], (position.y / k) as f32 - self.pads[1]);
                self.mouse = Some(m); self.near_top(); self.hover = None; self.editor.ctrl = self.mods.control_key();
                self.editor.mouse_move(m.0, m.1, self.mods.alt_key(), &mut self.s);
                self.window.set_cursor_icon(self.editor.cursor());
                vec![crate::nsearch::Action::Redraw]
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                self.editor.ctrl = self.mods.control_key();
                if *state == ElementState::Pressed { self.editor.press(&mut self.s) } else { self.editor.release(&mut self.s) }
            }
            WindowEvent::MouseInput { .. } => vec![],
            WindowEvent::MouseWheel { delta, .. } => { // (over its panel: that scrolls; anywhere else the page does)
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 60.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                if !self.editor.wheel(d) { return false; }
                vec![crate::nsearch::Action::Redraw]
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let key = crate::ncontrols::key_name(&event.logical_key, event.physical_key, self.mods);
                match self.editor.key(&key, self.mods.control_key(), self.mods.shift_key(), &mut self.s) { Some(a) => a, None => return false } // (None: an arrow with nothing picked: pages still switch)
            }
            WindowEvent::KeyboardInput { .. } => vec![],
            WindowEvent::ReceivedImeText(t) => { self.editor.ime(t, &mut self.s); vec![crate::nsearch::Action::Redraw] } // (an input method's text: the editor's, never the page behind's)
            _ => return false,
        };
        self.run_search(a);
        let step = std::mem::take(&mut self.editor.step);
        if step != 0 { // ‹ ›: the page before or after
            let n = self.home.get("pages").arr().len() as i32;
            let here = self.home.get("pages").arr().iter().position(|p| p.at(0).str() == self.page).unwrap_or(0) as i32;
            if (0..n).contains(&(here + step)) { self.click(Hit::Page((here + step) as usize), -1.0, -1.0); }
        }
        true
    }
    // the mouse while the search is open: all of it is the search's (a click outside shuts it)
    pub(super) fn search_event(&mut self, e: &WindowEvent) -> bool {
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                let m = ((position.x / k) as f32 - self.pads[0], (position.y / k) as f32 - self.pads[1]);
                self.mouse = Some(m); self.near_top(); self.search.mouse = Some(m);
                let a = self.search.mouse_move(); self.run_search(a);
                self.window.set_cursor_icon(if self.search.hand_cursor() { CursorIcon::Hand } else { CursorIcon::Default });
                true
            }
            WindowEvent::CursorLeft { .. } => { self.search.mouse = None; self.mouse = None; self.update_hover(); self.window.request_redraw(); true }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                let a = self.search.wheel(d); self.run_search(a); true
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                self.search.mouse = self.mouse; // (just opened, the mouse not moved since: it still had the place from the last time it was open)
                if *state == ElementState::Pressed { self.search.press(self.mods.shift_key()); } else { let a = self.search.release(&self.s); self.run_search(a); }
                true
            }
            WindowEvent::MouseInput { .. } => true,
            _ => false,
        }
    }
    pub(super) fn hit_at(&self) -> Option<Hit> { let (x, y) = self.mouse?; self.hits.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|h| h.1) }
    // the hidden page switcher shows while the mouse is in the top strip, on every page and behind every panel; `peeks` first: it says if the top panel is still out
    fn near_top(&mut self) {
        let peeked = self.peeks(); // (Edge and Picture: coming straight onto the screenshot button or the new-version notice leaves the dots away: they come in beside the power button and push those two aside, so the click landed on a dot)
        let on_btn = |x: f32| self.edgy() && !self.nav_near && self.hits.iter().any(|(r, h)| matches!(h, Hit::Shot | Hit::News | Hit::NewsX) && x >= r.left && x < r.right);
        let near = self.has("nonav") && !self.has("nonavever") && (self.peek.0 || self.mouse.is_some_and(|m| m.1 < 68.0 && !on_btn(m.0)));
        if peeked | (std::mem::replace(&mut self.nav_near, near) != near) { self.window.request_redraw(); }
    }
    pub(super) fn update_hover(&mut self) {
        self.near_top();
        let now = self.hit_at();
        if now == self.hover { return; }
        self.hover = now;
        self.window.set_cursor_icon(if now.is_some() { CursorIcon::Hand } else { CursorIcon::Default });
        self.window.request_redraw();
    }
    pub fn on_window_event(&mut self, e: &WindowEvent) {
        if matches!(e, WindowEvent::CursorMoved { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::KeyboardInput { .. }) { self.active_at = Instant::now(); if self.resting { self.rest_check(); } } // (look switch "rest": Home wakes)
                if matches!(e, WindowEvent::Focused(false)) { self.seek_drag = false; self.vol_drag = None; } // (the mouse-up went to another window: don't stay mid-drag)
        if matches!(e, WindowEvent::Focused(true)) && self.page == "custom" { self.ask("s:set:procs", "/procs".into()); } // (back in the Settings panel, from starting a game say: the open programs read again, for "Add a game" and the lists of what closes)
        // (a panel opened in mid-drag takes the mouse-up: the slider is let go here, or it would follow the mouse from then on)
        if matches!(e, WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. }) && (self.search.open || self.setup.open || self.scan.open || self.sheet.open.is_some()) { self.seek_drag = false; self.vol_drag = None; self.pages.let_go(); self.find.on_mouse(crate::ncontrols::Mouse::Up, 0.0, 0.0, false); if self.editor.on && self.editor.holding() { let a = self.editor.release(&mut self.s); self.run_search(a); } }
        if self.search.open && self.search_event(e) { return; }
        if (self.setup.open || self.scan.open) && !self.search.open && self.card_event(e) { return; }
        if self.tour.open() && !self.search.open && self.tour_event(e) { return; }
        if self.sheet.open.is_some() && !self.search.open && self.sheet_event(e) { return; }
        if self.editor.on && !self.search.open && self.sheet.open.is_none() && self.edit_event(e) { return; }
        if matches!(self.page.as_str(), "custom" | "tweaks") && !self.search.open && self.page_event(e) { return; }
        match e {
            WindowEvent::Resized(s) => { self.size_px = (s.width.max(1), s.height.max(1)); self.rt = None; self.fade.reset(); self.window.request_redraw(); }
            WindowEvent::CursorMoved { position, .. } => {
                let k = self.window.scale_factor();
                let (x, y) = ((position.x / k) as f32 - self.pads[0], (position.y / k) as f32 - self.pads[1]);
                self.mouse = Some((x, y));
                if self.vol_drag.is_some() { self.set_vol(x, false); } else if self.seek_drag { self.seek_to(x); } else { self.update_hover(); }
                let (hx, hy) = self.wg.add_xy(x, y);
                if self.wg.drag(hx, hy) { self.window.request_redraw(); } // (selecting in the to-do's add box)
                if self.notes.field.dragging() && !matches!(self.notes.field.on_mouse(crate::ncontrols::Mouse::Drag, x, y, false), crate::ncontrols::Did::No) { self.window.request_redraw(); } // (selecting in Quick notes)
                if self.find.dragging() && !matches!(self.find.on_mouse(crate::ncontrols::Mouse::Drag, x, y, false), crate::ncontrols::Did::No) { self.window.request_redraw(); } // (selecting in the Games page's search)
                if self.page == "system" && self.hover == Some(Hit::SysList) || matches!(self.hover, Some(Hit::SysEnd(_))) { self.window.request_redraw(); } // (the row under the mouse lights up)
            }
            WindowEvent::CursorLeft { .. } => { if self.vol_drag.is_none() && !self.seek_drag { self.mouse = None; self.update_hover(); } }
            WindowEvent::ModifiersChanged(m) => self.mods = *m,
            // the to-do list scrolls in its box, on every page (it can be placed on any); at its end the page's own scrolling below takes over
            WindowEvent::MouseWheel { delta, .. } if self.wg_hit(self.hit_at()).is_some() && self.wg.wheel(match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 }) => self.window.request_redraw(),
            // Home itself when taller than the screen, 100px a notch
            WindowEvent::MouseWheel { delta, .. } if self.page == "home" => {
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                self.page_wheel(d);
            }
            WindowEvent::MouseWheel { delta, .. } if self.page == "system" => { // the open apps list scrolls inside its box (Quick notes in theirs)
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                let at = self.hit_at(); // (not self.hover: a scroll empties it until the redraw)
                if at == Some(Hit::Notes) { if !matches!(self.notes.field.on_wheel(d), crate::ncontrols::Did::No) { self.window.request_redraw(); } return; }
                if !matches!(at, Some(Hit::SysList | Hit::SysEnd(_))) { return self.page_wheel(d); } // (off the list: the page)
                let rows = wheel_rows(&mut self.procs_left, d); // whole rows (58.2 each, as system.rs draws them), so none is cut
                if rows == 0.0 { return; }
                let to = (((self.procs_scroll.min(self.procs_max) / 58.2).round() - rows) * 58.2).clamp(0.0, self.procs_max);
                if to != self.procs_scroll { self.procs_scroll = to; self.hover = None; self.wheeled = true; self.window.request_redraw(); }
            }
            WindowEvent::MouseWheel { delta, .. } if self.page == "games" => { // 100px a notch, as the web page scrolls
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => *y * 100.0, MouseScrollDelta::PixelDelta(p) => p.y as f32, _ => 0.0 };
                let to = (self.games_scroll.min(self.games_max) - d).clamp(0.0, self.games_max);
                if to != self.games_scroll { crate::anim::nudge("games.scroll", self.games_scroll.min(self.games_max) - to); self.games_scroll = to; self.hover = None; self.wheeled = true; self.window.request_redraw(); }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let at = self.hit_at();
                let (x, y) = self.mouse.unwrap_or((0.0, 0.0));
                // the to-do's add box takes the keys when pressed, and lets them go on a press anywhere else
                let (hx, hy) = self.wg.add_xy(x, y);
                if *state == ElementState::Pressed && *button == MouseButton::Left && self.wg.press(self.wg_hit(at), hx, hy, self.mods.shift_key()) { self.window.request_redraw(); }
                if *state == ElementState::Released && *button == MouseButton::Left { self.wg.mouse_up(); }
                if *button == MouseButton::Left && self.page == "system" { // Quick notes: a press in it gives it the keys and places the caret; anywhere else takes them away
                    use crate::ncontrols::Mouse;
                    if *state == ElementState::Pressed {
                        let was = self.notes.focus;
                        self.notes.focus = at == Some(Hit::Notes);
                        if self.notes.focus { self.notes.field.on_mouse(Mouse::Down, x, y, self.mods.shift_key()); self.window.request_redraw(); return; }
                        if was { self.window.request_redraw(); }
                    } else if self.notes.field.dragging() { self.notes.field.on_mouse(Mouse::Up, x, y, false); return; }
                }
                if *button == MouseButton::Left && self.page == "games" { // the Games page's search: a press on it gives it the keys (and opens it); anywhere else takes them away, and shuts it if empty
                    use crate::ncontrols::Mouse;
                    if *state == ElementState::Pressed {
                        let was = self.find_on;
                        self.find_on = at == Some(Hit::LibFind);
                        if self.find_on { if was { self.find.on_mouse(Mouse::Down, x, y, self.mods.shift_key()); } self.window.request_redraw(); return; }
                        if was { self.window.request_redraw(); }
                    } else if self.find.dragging() { self.find.on_mouse(Mouse::Up, x, y, false); return; }
                }
                if *state == ElementState::Pressed { self.menu = None; } // a press on Home means any old popup menu is gone; a menu opened by the click is set after this
                match (state, button) {
                    // a page changes as the mouse goes down (a tenth of a second sooner than on letting go)
                    (ElementState::Pressed, MouseButton::Left) if matches!(at, Some(Hit::Page(_))) => { self.down = None; self.click(at.unwrap(), x, y); }
                    (ElementState::Pressed, MouseButton::Left) => { self.down = at; self.down_id = self.row_id(at); if let Some(h) = at { crate::anim::set(("press", h), 1.0); self.window.request_redraw(); } if at == Some(Hit::Vol) { self.vol_drag = Some((rect(0.0, 0.0, 0.0, 0.0), Instant::now() - Duration::from_secs(1))); self.set_vol(x, false); }
                        if at == Some(Hit::Seek) && self.song.get("dur").num() > 0.0 && self.song.get("title").truthy() && self.song.get("canSeek") != &J::Bool(false) { self.seek_drag = true; self.seek_to(x); } }
                    (ElementState::Released, MouseButton::Left) => {
                        let dragged = self.vol_drag.is_some() || self.seek_drag;
                        if self.vol_drag.is_some() { self.set_vol(x, true); self.vol_drag = None; }
                        else if self.seek_drag { self.seek_drag = false; self.seek_to(x); self.click(Hit::Seek, x, y); } // ONE seek, to where it was let go (the same route as a plain click)
                        else if at.is_some() && at == self.down && self.row_id(at) == self.down_id { self.click(at.unwrap(), x, y); }
                        if dragged { // (a drag held on to the hover: what is under the mouse now; let go outside the page, as over the taskbar, nothing is)
                            let (w, h) = self.css(self.window.scale_factor() as f32); if x < 0.0 || x >= w || y < 0.0 || y >= h - self.bottom_pad { self.mouse = None; }
                            self.update_hover();
                        }
                        self.down = None;
                    }
                    (ElementState::Released, MouseButton::Right) => match at {
                        Some(Hit::Vol) | Some(Hit::Mute) => { let _ = self.proxy.send_event(Msg::Mixer); } // each program's volume (npop.rs, as on the taskbar)
                        Some(Hit::Cover | Hit::Prev | Hit::Toggle | Hit::Next | Hit::Seek | Hit::Queue | Hit::Sing) => self.open_menu(Menu::Song), // the song playing: karaoke, Add to Liked Songs
                        Some(Hit::LibGame(i)) => { // the game's menu, as games.js gameMenu: cover picture, usual picture, folder (Steam), remove (added ones)
                            if let Some(g) = self.lib_games().get(i) {
                                let mut l = vec![("Choose cover picture\u{2026}".to_string(), format!("cover:{}", g.id))];
                                if self.lib.get("custom").has_str(&g.id) { l.push(("Use the usual picture".into(), format!("plain:{}", g.id))); }
                                if !g.steam.is_empty() { l.push(("-".into(), String::new())); l.push(("Open its folder".into(), format!("where:{}", g.steam))); }
                                if g.steam.is_empty() && self.s.get("games").arr().iter().any(|h| h.get("id").str() == g.id) { l.push(("-".into(), String::new())); l.push(("Remove from games".into(), format!("remove:{}", g.id))); }
                                self.show_menu(Menu::Game, l);
                            }
                        }
                        _ if self.page == "home" && self.tile_menu(at, x, y) => {} // (a tile, or a part of Home: hide it...)
                        None | Some(Hit::SysList) => self.open_menu(Menu::Desk), // (on layout Empty it is also the way back to Settings)
                        _ => {}
                    },
                    _ => {}
                }
            }
            // keys go to the page as they are (typed into the search box there, Esc, Enter, the arrows...)
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if event.logical_key == Key::Escape && crate::npop::HOME_UP.load(std::sync::atomic::Ordering::Relaxed) { return; } // (Esc shuts the open menu, npop.rs, and only that)
                let key = crate::ncontrols::key_name(&event.logical_key, event.physical_key, self.mods);
                if matches!(event.logical_key, Key::Shift | Key::Control | Key::Alt | Key::AltGraph | Key::Super) { return; }
                let (ctrl, shift) = (self.mods.control_key(), self.mods.shift_key());
                if self.search.open { // letters as the window typed them (the layout's own, dead keys, AltGr); the rest as keys
                    if event.repeat && key == "Enter" { return; } // (a held Enter must not be the second "click again")
                    let text = event.text.filter(|t| !(ctrl && !self.mods.alt_key()) && !t.is_empty() && !t.chars().any(char::is_control));
                    let a = match text { Some(t) => self.search.typed(t), None => self.search.key(&key, ctrl, shift) };
                    self.run_search(a); return;
                }
                if self.todo_typing() { // the to-do's add box has the keys
                    let text = event.text.filter(|t| !(ctrl && !self.mods.alt_key()) && !t.is_empty() && !t.chars().any(char::is_control));
                    if match text { Some(t) => self.wg.typed(t), None => self.wg.key(&key, ctrl, shift) } { self.caret_at = Instant::now(); self.window.request_redraw(); } // (the caret solid while typing)
                    return;
                }
                if self.page == "games" && self.find_on { // the Games page's search has the keys (Esc empties it, then shuts it)
                    use crate::ncontrols::Did;
                    if event.logical_key == Key::Escape { if self.find.value.is_empty() { self.find_on = false; } else { self.find.set(""); self.lib_cache.replace(None); } self.window.request_redraw(); return; }
                    let text = event.text.filter(|t| !(ctrl && !self.mods.alt_key()) && !t.is_empty() && !t.chars().any(char::is_control));
                    let d = match text { Some(t) => self.find.on_char(t), None => self.find.on_key(&key, ctrl, shift) };
                    if matches!(d, Did::Changed) { self.lib_cache.replace(None); self.games_scroll = 0.0; self.hover = None; }
                    if !matches!(d, Did::No) { self.window.request_redraw(); }
                    return;
                }
                if self.page == "custom" && self.pages.catching() { // Settings > Search & keys > Page keys: the next key pressed is the one for that page
                    let digit = format!("{:?}", event.physical_key).strip_prefix("Digit").filter(|_| shift && !(ctrl && self.mods.alt_key()) && self.pages.catch == Some(crate::npages::SEARCH_KEY)).map(str::to_string); // (Ctrl + Shift + 1 arrives as "!")
                    let made = if self.pages.catch == Some(crate::npages::SEARCH_KEY) { crate::ncontrols::search_combo } else { crate::ncontrols::combo };
                    let a = self.pages.catch_key(if self.mods.super_key() { None } else { made(digit.as_deref().unwrap_or(&key), ctrl, shift, self.mods.alt_key()) }, &key, &self.s); return self.run_search(a);
                }
                if matches!(self.page.as_str(), "custom" | "tweaks") && self.pages.typing() { // Settings' or Tweaks' search box has the keys
                    let text = event.text.filter(|t| !(ctrl && !self.mods.alt_key()) && !t.is_empty() && !t.chars().any(char::is_control));
                    if self.pages.find_key(text.as_deref(), &key, ctrl, shift) { self.window.request_redraw(); }
                    return;
                }
                if self.page == "system" && self.notes.focus { // Quick notes has the keys: letters as typed, the rest as keys (Esc lets go)
                    use crate::ncontrols::Did;
                    if event.logical_key == Key::Escape { self.notes.focus = false; self.window.request_redraw(); return; }
                    let text = event.text.filter(|t| !(ctrl && !self.mods.alt_key()) && !t.is_empty() && !t.chars().any(char::is_control));
                    let d = match text { Some(t) => self.notes.field.on_char(t), None => self.notes.field.on_key(&key, ctrl, shift) };
                    if matches!(d, Did::Changed) { self.notes.save_at = Some(Instant::now() + Duration::from_millis(600)); }
                    if !matches!(d, Did::No) { self.window.request_redraw(); }
                    return;
                }
                if event.logical_key == Key::Escape && (self.page == "custom" && self.pages.page_back() || self.page == "tweaks" && self.pages.tweaks_back()) { self.window.request_redraw(); return; } // (one page back in Settings or Tweaks)
                if event.logical_key == Key::Escape && matches!(self.page.as_str(), "custom" | "tweaks") { return self.to_page("home"); }
                if let Some(to) = crate::ncontrols::combo(&key, ctrl, shift, self.mods.alt_key()).and_then(|c| crate::ncontrols::page_key(&self.s, &c)) { // (before the search: a letter you chose for a page is not typed into it)
                    let pages = self.home.get("pages").arr(); let here = pages.iter().position(|p| p.at(0).str() == self.page).unwrap_or(0);
                    let i = match to { "prev" => here.checked_sub(1), "next" => Some(here + 1), id => pages.iter().position(|p| p.at(0).str() == id) };
                    if let Some(i) = i.filter(|i| *i < pages.len()) { self.click(Hit::Page(i), -1.0, -1.0); }
                    return;
                }
                if !ctrl && key.chars().count() == 1 && key != " " && !(self.numkeys() && key.chars().all(|c| c.is_ascii_digit())) {
                    let a = self.search.show(&key); self.run_search(a); return;
                }
                // 1-9 and the left / right arrows switch page (or the keys you chose: above), Esc has nothing to shut; the rest mean nothing on these pages.
                let n = self.home.get("pages").arr().len();
                let to = match key.as_str() {
                    k if self.numkeys() && !ctrl && k.len() == 1 && ('1'..='9').contains(&k.chars().next().unwrap()) => Some(k.parse::<usize>().unwrap() - 1),
                    _ => None,
                };
                if let Some(i) = to.filter(|i| *i < n) { self.click(Hit::Page(i), -1.0, -1.0); }
            }
            // a word finished in the IME (Chinese, Japanese ...): typed into the search
            WindowEvent::ReceivedImeText(t) if self.search.open => { let a = self.search.typed(t); self.run_search(a); }
            WindowEvent::ReceivedImeText(t) if self.todo_typing() => { if self.wg.typed(t) { self.window.request_redraw(); } }
            WindowEvent::ReceivedImeText(t) if self.page == "games" && self.find_on => { if matches!(self.find.on_char(t), crate::ncontrols::Did::Changed) { self.lib_cache.replace(None); self.games_scroll = 0.0; } self.window.request_redraw(); }
            WindowEvent::ReceivedImeText(t) if matches!(self.page.as_str(), "custom" | "tweaks") && self.pages.typing() => { if self.pages.find_key(Some(t), "", false, false) { self.window.request_redraw(); } }
            WindowEvent::ReceivedImeText(t) if self.page == "system" && self.notes.focus => { if matches!(self.notes.field.on_char(t), crate::ncontrols::Did::Changed) { self.notes.save_at = Some(Instant::now() + Duration::from_millis(600)); } self.window.request_redraw(); }
            _ => {}
        }
    }
    // Home or System scrolled by the wheel (100px a notch, as the page did), eased there by draw_all
    pub(super) fn page_wheel(&mut self, d: f32) { let to = (self.hd.to - d).clamp(0.0, self.hd.max); if to != self.hd.to { crate::anim::nudge("home.scroll", self.hd.to - to); self.hd.to = to; self.hover = None; self.wheeled = true; self.window.request_redraw(); } }
    // the volume slider, dragged: the page's slider sends a value at most every 60ms while it moves
    // where the volume knob is drawn: your own value while you drag, and after you let go until Windows reports it back (or 3s), so a reading
    // from before the drag never pulls the knob back for a moment (it used to after 1.5s, or while held still)
    pub(super) fn vol_now(&self) -> f32 {
        let got = (self.song.get("vol").num() as f32 / 100.0).clamp(0.0, 1.0);
        match self.vol_mine { Some((v, at)) if self.vol_drag.is_some() || ((got - v).abs() > 0.015 && at.elapsed() < Duration::from_secs(3)) => v, _ => got }
    }
    // the seek bar, dragged: shows your own position (0..1 of the song) while you drag and for 2s after letting go, so it doesn't snap back before the song data catches up
    pub fn seek_pos(&self, pos: f32, dur: f32) -> f32 {
        // (let go and playing: it runs on from there; held still, the bar stood frozen for those 2s, plain to see on Neon's moving dart)
        let run = |at: Instant| if self.seek_drag || !self.song.get("playing").truthy() { 0.0 } else { at.elapsed().as_secs_f32() };
        match self.seek_mine { Some((fr, at)) if dur > 0.0 && (self.seek_drag || at.elapsed() < Duration::from_secs(2)) => (fr * dur + run(at)).min(dur), _ => pos }
    }
    pub(super) fn seek_to(&mut self, x: f32) {
        if let Some(r) = self.hits.iter().find(|h| h.1 == Hit::Seek).map(|h| h.0) { self.seek_mine = Some((((x - r.left) / (r.right - r.left)).clamp(0.0, 1.0), Instant::now())); self.window.request_redraw(); }
    }
    pub(super) fn set_vol(&mut self, x: f32, last: bool) {
        let (sx, sw) = self.vol_track;
        let v = ((x - sx - 5.5) / (sw - 11.0)).clamp(0.0, 1.0);
        self.vol_mine = Some((v, Instant::now()));
        self.window.request_redraw();
        let send = match self.vol_drag.as_mut() { Some((_, sent)) if last || sent.elapsed() >= Duration::from_millis(60) => { *sent = Instant::now(); true } _ => false };
        if send { self.post(format!("/media/vol/{}", (v * 100.0).round())); }
    }
    // Which game or program a list row is right now (a refresh between press and release can shift the rows: act only if it is still the same one)
    pub(super) fn row_id(&self, h: Option<Hit>) -> String { match h { Some(Hit::LibGame(i)) => self.lib_games().get(i).map(|g| g.id.clone()).unwrap_or_default(), Some(Hit::SysEnd(i)) => self.procs.get(i).map(|p| p.get("Id").num().to_string()).unwrap_or_default(), _ => String::new() } }
    // an app or music button added in Edit look (its "app:ID", "toggle", "prev" or "next"), here or on another monitor
    pub(super) fn thing(&mut self, a: &str) {
        let pos = |list: &str, id: &str| self.home.get(list).arr().iter().position(|x| x.get("id").str() == id);
        let to = match a.strip_prefix("app:") { Some(id) => pos("apps", id).map(Hit::App).or_else(|| pos("games", id).map(Hit::Game)), None => match a { "toggle" => Some(Hit::Toggle), "prev" => Some(Hit::Prev), "next" => Some(Hit::Next), _ => None } };
        if let Some(h) = to { self.click(h, 0.0, 0.0); }
    }
    pub(super) fn click(&mut self, hit: Hit, x: f32, _y: f32) {
        if let Hit::Thing(i) = hit { // an app or music button added in Edit look: just as the tile, or the player's own button
            if let Some(a) = self.editor.decor.clicks.get(i).map(|c| c.1.clone()) { self.thing(&a); }
            return;
        }
        let item = |list: &str, i: usize| { let a = self.home.get(list).at(i); (a.get("id").str().to_string(), a.get("name").str().to_string()) };
        let open = match hit { Hit::App(i) => Some(item("apps", i)), Hit::Game(i) => Some(item("games", i)), Hit::Folder => Some(item("folders", 0)), Hit::File(i) => Some(item("files", i)), _ => None };
        if let Some((id, name)) = open { // go() in core.js
            if id.is_empty() { return; } // (the tile went between drawing and the click)
            net::ask(&self.proxy, ID, &format!("opened:{name}"), format!("/go/{}", net::enc(&id)), true, 0);
            self.toast = Some((format!("Opening {name}…"), Instant::now())); self.window.request_redraw();
            return;
        }
        let media = |me: &Home, c: &str, waits: &[u64]| { me.post(format!("/media/{c}")); for ms in waits { net::ask(&me.proxy, ID, "media", "/media".into(), false, *ms); } };
        match hit {
            Hit::Toggle => {
                if self.song.get("title").truthy() { // show it at once; Windows confirms a moment later (mediaCmd in music.js)
                    let playing = self.song.get("playing").truthy();
                    let pos = self.song.get("pos").num() + if playing { self.song_at.elapsed().as_secs_f64() } else { 0.0 };
                    let dur = self.song.get("dur").num();
                    let pos = self.seek_pos(pos as f32, dur as f32) as f64; // (just after a seek: on from what the bar shows, or it jumped back and forth; held 2s more, as Windows may still report the place from before the seek)
                    if dur > 0.0 && self.seek_mine.is_some_and(|s| s.1.elapsed() < Duration::from_secs(2)) { self.seek_mine = Some(((pos / dur) as f32, Instant::now())); }
                    self.song = self.song.clone().set("playing", J::Bool(!playing)).set("pos", J::Num(pos.min(dur)));
                    self.song_at = Instant::now(); self.window.request_redraw();
                }
                media(self, "toggle", &[350]);
            }
            Hit::Prev => media(self, "prev", &[250, 700, 1500]),
            Hit::Next => media(self, "next", &[250, 700, 1500]),
            Hit::Mute => media(self, "mute", &[250]),
            Hit::Seek => {
                let dur = self.song.get("dur").num();
                let bar = self.hits.iter().find(|h| h.1 == Hit::Seek).map(|h| h.0);
                if let (Some(r), true) = (bar, dur > 0.0 && self.song.get("title").truthy()) {
                    if self.song.get("canSeek") == &J::Bool(false) { self.toast = Some(("This player doesn't allow jumping around".into(), Instant::now())); return self.window.request_redraw(); } // (music.js)
                    let sec = ((x - r.left) / (r.right - r.left)).clamp(0.0, 1.0) as f64 * dur;
                    self.song = self.song.clone().set("pos", J::Num(sec)); self.song_at = Instant::now(); self.window.request_redraw();
                    self.post(format!("/media/seek/{sec:.1}")); net::ask(&self.proxy, ID, "media", "/media".into(), false, 700);
                }
            }
            Hit::LibGame(_) | Hit::HeroPlay => {
                let list = self.lib_games();
                let g = match hit { Hit::LibGame(i) => list.get(i), _ => Self::recent(&list).map(|i| &list[i]) };
                if let Some(g) = g {
                    net::ask(&self.proxy, ID, &format!("opened:{}", g.name), if g.steam.is_empty() { format!("/go/{}", net::enc(&g.id)) } else { format!("/library/play/{}", g.steam) }, true, 0);
                    self.toast = Some((format!("Opening {}…", g.name), Instant::now())); self.window.request_redraw();
                }
            }
            Hit::LibSort(i) => { // the order: here at once
                let s = LIB_SORTS[i.min(3)];
                if s != self.lib_sort { self.lib_sort = s.into(); self.lib_cache.replace(None); self.window.request_redraw(); }
            }
            Hit::LibView(i) => { // Covers or Icons: here at once, kept in the hub's settings (Home's Steam tiles follow it too)
                let v = if i == 1 { "icons" } else { "covers" };
                if self.s.get("gamesView").str() != v {
                    self.s = self.s.clone().set("gamesView", J::Str(v.into())); self.window.request_redraw();
                    let body = format!("{{\"gamesView\":\"{v}\"}}"); std::thread::spawn(move || { net::send("/settings", true, &body); });
                }
            }
            Hit::MoreFiles => { self.all_files = !self.all_files; self.hover = None; self.fade.ask(0.25); self.window.request_redraw(); }
            Hit::DrivePick(i) => { self.drive = i; self.window.request_redraw(); }
            Hit::Drive(i) => { let d = self.drives.at(i).clone(); self.sheet.mouse = self.mouse; let a = self.sheet.show_disk(d.get("d").str(), Some((d.get("free").num(), d.get("total").num())), false); self.run_search(a); }
            Hit::Tab => { let a = self.search.show(""); self.run_search(a); }
            Hit::Power => self.open_menu(Menu::Power),
            Hit::News if self.s.get("updateHow").str() == "busy" => {}
            Hit::News if self.s.get("updateHow").str() == "can" => self.show_menu(Menu::News, vec![("Update now".into(), "get".into()), ("See what's new".into(), "page".into())]),
            Hit::News => { self.post("/update/open".into()); self.toast = Some(("Opening the download page\u{2026}".into(), Instant::now())); self.window.request_redraw(); }
            Hit::Unhide => if let Some((_, key, was)) = self.undo.take() { self.put_back(key, was); }
            Hit::NewsX => self.show_menu(Menu::News, vec![("Hide until the next version".into(), "skip".into()), ("Only show it in Settings".into(), "never".into()), ("Don't tell me about new versions".into(), "off".into())]),
            Hit::Shot => crate::nclip::screenshot(), // (Windows' snipping overlay; was POST /screenshot)
            Hit::Out => self.open_menu(Menu::Out),
            Hit::Mic => self.open_menu(Menu::Mic),
            Hit::Queue => { self.menu_at = Instant::now(); net::ask(&self.proxy, ID, "qmenu", "/queue".into(), false, 0); } // (a full read: it opens Spotify's Queue panel if it is shut, as the page did)
            Hit::Sing => self.toggle_sing(),
            Hit::NoWords => self.show_menu(Menu::Song, vec![("Hide for this song".into(), "words:once".into()), ("Never show this".into(), "words:never".into())]),
            Hit::Lyric(n) => self.sing_to(n),
            Hit::Cover => { if let Some(i) = self.home.get("pages").arr().iter().position(|p| p.at(0).str() == "media") { self.click(Hit::Page(i), -1.0, -1.0); } } // (music.js: the cover opens the Music page)
            // the System page's buttons: the closer looks (nsheet.rs), "Delete for good? Click again"
            // (the card gets the mouse's place now: held still, it had none, or the one from the last time it was open)
            Hit::SysBtn(0) => { self.sheet.mouse = self.mouse; let a = self.sheet.show(crate::nsheet::Kind::Mem, false); self.run_search(a); }
            Hit::SysBtn(1) => { self.sheet.mouse = self.mouse; let a = self.sheet.show_disk("C:", None, false); self.run_search(a); }
            Hit::SysBtn(n) => { // Empty it (the Recycle Bin), Clear them (old temp files): "Delete for good? Click again"
                if !self.sys_sure.as_ref().is_some_and(|s| s.0 == Hit::SysBtn(n)) { self.sys_sure = Some((Hit::SysBtn(n), 0.0, Instant::now())); self.window.request_redraw(); return; }
                if self.sys_sure.as_ref().is_some_and(|s| s.2.elapsed().as_millis() < 500) { return; } // (the second half of a double-click is not a "yes")
                self.sys_sure = None;
                if n == 2 { net::ask(&self.proxy, ID, "bin:emptied", "/bin/empty".into(), true, 0); } else { net::ask(&self.proxy, ID, "temp:cleared", "/temp/clear".into(), true, 0); }
                self.window.request_redraw();
            }
            Hit::SysEnd(i) => { // that very program's End (by its process id): "Sure?", then ended
                let Some(p) = self.procs.get(i) else { return };
                let (id, name) = (p.get("Id").num(), p.get("ProcessName").str().to_string());
                if !self.sys_sure.as_ref().is_some_and(|s| matches!(s.0, Hit::SysEnd(_)) && s.1 == id) { self.sys_sure = Some((Hit::SysEnd(i), id, Instant::now())); self.window.request_redraw(); return; }
                if self.sys_sure.as_ref().is_some_and(|s| s.2.elapsed().as_millis() < 500) { return; } // (the second half of a double-click is not a "yes")
                self.sys_sure = None;
                net::ask(&self.proxy, ID, &format!("killed:{name}"), format!("/kill/{id}"), true, 0);
                self.window.request_redraw();
            }
            Hit::SysList => {}
            Hit::Widget(_) => { if let Some(h) = self.wg_hit(Some(hit)) { if self.wg.click(h) { self.window.request_redraw(); } } }
            Hit::LibAdd => { self.toast = Some(("Pick the game in the window that opens".into(), Instant::now())); self.window.request_redraw(); self.pick_dialog("game".into(), String::new()); }
            Hit::Page(i) => {
                let id = self.home.get("pages").at(i).at(0).str().to_string();
                if id.is_empty() || id == self.page { return; } // (already there: nothing to do)
                if id == "system" { self.load_system(); }
                if id == "games" || self.page == "games" { self.games_scroll = 0.0; self.find.set(""); self.find_on = false; self.lib_cache.replace(None); } // (on leaving too: the covers kept ready are then the ones the page opens with)
                if id == "games" { self.load_library(); }
                if id == "custom" { self.pages.set_section(""); } // (Tweaks shares its search box: what was typed there is not a search of Settings)
                // (anim.rs: the page before crossfades into this one, which rises into place, or comes down going back)
                self.page_dir = if self.home.get("pages").arr().iter().position(|p| p.at(0).str() == self.page).is_some_and(|was| was > i) { -1.0 } else { 1.0 };
                self.fade.ask(0.18); // (one clean crossfade, nothing moving: a 20px rise and Home's parts settling in turn under a fading old page showed two pages out of line, a flash)
                self.page = id; self.prefs_dirty = true; self.page_at = Instant::now(); self.hover = None; self.window.request_redraw();
                if self.page == "home" { self.peek.0 = self.mouse.is_some_and(|(_, y)| y < 68.0); self.came_back(); /* (layout Picture: the dot just clicked is on the top panel, so it stays out) */ if self.beta("flyin") { page_in(); } } // (fly-in: only on clicking over to Home, not on switching windows)
                if flies_in(&self.page) && self.beta("flyinpages") { pages_in(); }
            }
            _ => {} // (SysList is only the scrolling box)
        }
    }
}
