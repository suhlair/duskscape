// ---- What the main screen asks the hub for, what it does with each answer, and the pictures it makes ready before drawing (a part of nhome.rs) ----
use super::*;
static PICS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0); // look pictures being unpacked, or waiting for this window to take them
// Waits for a turn: four at a time, or most of the 25 were unpacked before the window took the first, 13 MB. (Half a second at most: a window kept busy, or a picture that never got there, holds no others up)
fn pic_turn() { for _ in 0..500 { if PICS.try_update(std::sync::atomic::Ordering::SeqCst, std::sync::atomic::Ordering::SeqCst, |n| (n < 4).then_some(n + 1)).is_ok() { return; } std::thread::sleep(Duration::from_millis(1)); } PICS.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }
fn pic_taken() { PICS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); }
#[test]
fn four_pictures_wait_at_most() {
    for _ in 0..4 { pic_turn(); } let fifth = std::thread::spawn(pic_turn); std::thread::sleep(Duration::from_millis(50)); assert!(!fifth.is_finished());
    pic_taken(); fifth.join().unwrap(); assert_eq!(PICS.load(std::sync::atomic::Ordering::SeqCst), 4); pic_turn(); assert_eq!(PICS.load(std::sync::atomic::Ordering::SeqCst), 5); for _ in 0..5 { pic_taken(); } // (nobody took one: after half a second it goes on)
}

fn placed_apps(s: &J) -> Vec<String> { s.get("decor").arr().iter().filter(|d| d.get("t").str() == "app").map(|d| d.get("app").str().to_string()).collect() }
impl Home {
    pub fn load_look(&self) { for (what, path) in [("settings", "/settings"), ("home", "/home.json")] { self.ask(what, path.into()); } }
    pub fn load_sound(&self) { for (what, path) in [("audio", "/audio?fresh"), ("mic", "/mic?fresh")] { self.ask(what, path.into()); } } // (each ask reads the devices in the hub, a few ms: at start, when a sound menu opens and when you come back to duskscape.; fresh: a headset just plugged in is in it)
    pub fn load_song(&self) { self.ask("media", "/media".into()); }
    // what the main screen tells the rest of duskscape.exe and the hub (the taskbar, keys, Game mode, the sliding taskbar,
    // /live for the taskbars and backdrops); only changes
    // which side the taskbar is on and whether it hides by itself (monitors.rs); None: no settings yet
    pub fn bar_side(&self) -> Option<(u8, u8, bool)> { (self.s != J::Null).then(|| (crate::side_of(&self.s), crate::size_of_bar(&self.s), self.has("barhide"))) } // (which side, which size, does it hide)
    pub(super) fn send_prefs(&mut self) {
        if self.s == J::Null { return; }
        if std::mem::take(&mut self.prefs_dirty) { self.send_game_prefs(); }   // (only when the settings were reloaded or the page changed)
        self.send_live();
    }
    pub(super) fn send_game_prefs(&mut self) {
        let list: Vec<String> = self.s.get("gameClose").arr().iter().map(|n| n.str().to_lowercase()).filter(|n| !n.is_empty()).collect();
        crate::nnotify::shown(self.has("taskbar") && !self.s.get("barOff").has_str("clock"));
        let auto = self.s.get("barAuto").has_str(&self.page);
        let v = format!("{}{}{}{}{auto}{}{}", self.s.get("searchKey").str(), self.has("taskbar"), self.has("winkey"), self.has("gamemode"), list.join(","), self.s.get("gameProfiles").js());
        if v != self.prefs_sent {
            self.prefs_sent = v;
            crate::profiles::set(&self.s); // (before the Windows key: a game that wants no listener is known first)
            crate::WINKEY.store(self.has("winkey"), std::sync::atomic::Ordering::Relaxed);
            crate::HOTKEY.store(crate::ncontrols::hot_key(self.s.get("searchKey").str()).map_or(0, |(held, k)| held << 16 | k), std::sync::atomic::Ordering::Relaxed);
            let _ = self.proxy.send_event(Msg::GameMode(self.has("gamemode"), list));
            let _ = self.proxy.send_event(Msg::Taskbar(self.has("taskbar")));
            let _ = self.proxy.send_event(Msg::AutoHide(auto));
        }
    }
    pub(super) fn send_live(&mut self) {
        let art = if self.song.get("art").truthy() { self.cover_v.clone() } else { String::new() }; // (the cover on screen now, not the song's newest: the taskbar switches the moment this window does, not before)
        let playing = self.song != J::Null && !self.song.get("none").truthy();
        let live = format!("{{\"page\":\"{}\",\"art\":\"{art}\",\"song\":{}}}", self.page, (playing && (self.page == "media" || self.dock_shown() || (self.page == "home" && !self.off("music")))) as u8); // song: this page shows the song itself (paused too), so the taskbar leaves its own music pill out
        // (said again every 5s: two quick changes can reach the hub in the wrong order, or one be lost while it restarts,
        // and the taskbars and backdrops would keep the wrong cover - a black bar - until the next song)
        if live != self.live_sent || self.live_at.elapsed() > Duration::from_secs(5) {
            self.live_sent = live.clone(); self.live_at = Instant::now();
            net::helper(Box::new(move || { let _ = net::send("/live", true, &live); }));
        }
    }
    pub(super) fn widgets_ask(&mut self) {
        if SETS_OUT.load(std::sync::atomic::Ordering::SeqCst) > 0 { return; } // (a town just typed is still being saved: the hub would answer for the old one; asked again once the save is answered)
        let unit = { let u = self.s.get("weatherUnit").str(); if u.is_empty() { crate::nsettings::default_unit() } else { u } }.to_string();
        let city = self.s.get("weatherCity").str().trim().to_string();
        let mut on = self.widget_list(); for k in ["weather", "todo"] { if self.editor.decor.list(&self.s).iter().any(|d| d.get("t").str() == k) { on.push(k.into()); } } // (those placed in Edit look too)
        for (what, path) in self.wg.wants(&on, &city, &unit) { self.ask(&what, path); }
    }
    pub fn load_library(&self) { self.ask("library", "/library".into()); }
    // the System page's extras: read when it is shown (system.js loadBin, extras.js loadSysExtras)
    pub fn load_system(&mut self) {
        self.ask("bin", "/bin".into()); self.ask("drives", "/drives".into()); self.ask("stats", "/stats".into()); self.next_stats = Instant::now() + Duration::from_secs(3); // (the next reading not at once: CPU use is measured between two readings)
        if self.has("temp") { self.ask("temp", "/temp".into()); }
        if self.has("kill") { self.ask("procs", "/procs".into()); self.next_procs = Instant::now() + Duration::from_secs(5); }
        self.ask_notes();
    }
    fn ask_notes(&mut self) { if self.has("notes") && !self.notes.loaded && !self.notes.asked { self.notes.asked = true; self.ask("notes", "/notes".into()); } }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) {
        // (while a settings save is still out, an older answer would undo a newer change made on screen: only the last one is taken)
        let saved = what == "settings!";
        let what = if what == "settings!" { if SETS_OUT.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) > 1 { return; } "settings" } else { what };
        if what == "settings" && SETS_OUT.load(std::sync::atomic::Ordering::SeqCst) > 0 { return; }
        // something was to be opened ("opened:NAME", from here, the search, a closer look or a scan): no answer means the hub could not, because it is gone
        if let Some(name) = ["", "s:", "h:", "n:"].iter().find_map(|p| what.strip_prefix(p)?.strip_prefix("opened:")) {
            if body.is_empty() { self.toast = Some((format!("Couldn't open {name}. Was it moved or removed?"), Instant::now())); self.window.request_redraw(); }
            return;
        }
        let j = || J::parse(&String::from_utf8_lossy(&body));
        match what {
            "settings" => {
                let s = j(); if s == J::Null { if saved { self.load_look(); } return; } // (a save the hub did not answer: the screen goes back to what it really holds)
                if self.s.get("reset").truthy() { self.editor.forget_steps(); } // (Settings > "Reset everything" was sent, see Action::Send: Undo would put the old look's pieces back)
                // (a change made elsewhere crossfades in; one made in Settings shows in its own control,
                // which glides, so only a change of the whole look fades there)
                let whole = |j: &J| ["style", "layout", "nav", "tileSize", "accent", "liveAccent", "bg", "wallpaperV"].map(|k| j.get(k).js()).concat() + &j.get("beta").has_str("big").to_string();
                let ringed = crate::nrings::flows(&s, false); // (the music rings: a new cover's colour is no crossfade, see song_fade)
                let look = |s: &J| { let s = s.clone().set("liveView", J::Null).set("homeLight", J::Null).set("wallAsciiVivid", J::Null).set("wallVivid", J::Null); if ringed { s.set("liveAccent", J::Null) } else { s } }; // (liveView is this window's own page and music bar coming back: not a change to fade in, it restarted the page switch's fade)
                if look(&s) != look(&self.s) && (!(self.search.open || self.page == "custom") || whole(&s) != whole(&self.s)) { self.fade.ask(0.3); }
                let s = if self.editor.unsaved() { s.set("styles", self.s.get("styles").clone()).set("decor", self.s.get("decor").clone()) } else { s }; // (words being typed, a drag: an answer from before them must not take them away)
                self.owed |= look(&s) != look(&self.s) || s.get("liveAccent") != self.s.get("liveAccent"); // (covered: the taskbar still needs the new background)
                let was = std::mem::replace(&mut self.s, s); crate::nwall::chosen(&self.s); self.prefs_dirty = true; self.lib_cache.replace(None); crate::nclip::sync(self.s.get("extras").has_str("cliptools"));
                if let Some((k, v)) = self.pages.dragged() { self.s = self.s.clone().set(k, v); } // (a slider still held: an older saved step must not pull the background back)
                if let Some((k, n)) = self.light_held { self.s = self.s.clone().set(k, J::Num(n)); } // (the same for the menu's sliders)
                if let Some(st) = &self.force_styles { self.s = self.s.clone().set("styles", st.clone()); } // (the snapshot check: Edit look styles)
                if let Some(l) = &self.force_layout { self.s = self.s.clone().set("layout", J::Str(l.clone())); } // (...or layout)
                if self.force_widgets { self.s = self.s.clone().set("widgets", J::Arr(self.widget_list().into_iter().map(J::Str).collect())); } // (...with the widgets on: Settings shows the weather's place too)
                if std::env::args().any(|a| a == "--games-icons") { self.s = self.s.clone().set("gamesView", J::Str("icons".into())); } // (the snapshot check of the Icons view)
                { // (...and of look switches, as many as wanted: "--beta contrast --beta noline"; of any plain setting: "--set homeGames covers")
                    let a: Vec<String> = std::env::args().collect();
                    let mut l = self.s.get("beta").arr().to_vec(); l.extend(a.windows(2).filter(|w| w[0] == "--beta").map(|w| J::Str(w[1].clone())));
                    if a.iter().any(|x| x == "--beta") { self.s = self.s.clone().set("beta", J::Arr(l)); }
                    for w in a.windows(3).filter(|w| w[0] == "--set") { self.s = self.s.clone().set(&w[1], if w[2].starts_with('[') { J::parse(&w[2]) } else { J::Str(w[2].clone()) }); } // (a value starting with [ is a list: --set widgets ["stats"])
                }
                if let Some(b) = std::env::args().skip_while(|a| a != "--extra").nth(1) { let mut l = self.s.get("extras").arr().to_vec(); l.push(J::Str(b)); self.s = self.s.clone().set("extras", J::Arr(l)); } // (...or an extra: "--extra notes")
                gfx::CONTRAST.store(self.beta("contrast"), std::sync::atomic::Ordering::Relaxed); gfx::look_flags(&self.s); self.fade.glitch = gfx::neon(); // (Style "Neon": sharp shapes, and a glitch where the others crossfade)
                crate::anim::set_mode(self.s.get("animations").str(), self.s.get("animSpeed").str()); // (Settings > Home > Animations)
                if self.editor.font_all(&self.s) { self.fonts = None; let _ = self.proxy.send_event(Msg::Repaint); } // (Edit look: one font for everything)
                // style or tile size changed: remake fonts, icons and glows; only the colour changed (a new song's album
                // colour): just the glows in that colour (remaking every icon on each song was a hitch)
                let key = format!("{}|{}|{}|{}", self.s.get("style").str(), self.s.get("nav").str(), self.s.get("tileSize").str(), self.s.get("layout").str()) + self.s.get("homeGames").str() + if self.lib_icons() { "" } else { "|covers" } + if self.beta("big") { "|big" } else { "" } + if self.beta("gamecards") { "|cards" } else { "" } + &if self.s.get("layout").str() == "edge" { placed_apps(&self.s).join("|") } else { String::new() };
                let tint = self.s.get("liveAccent").str().to_string() + self.s.get("accent").str();
                // (the album background's detail or brightness: only that picture again - remaking every icon and font on each
                // step of the slider made the whole screen flash)
                let gk = self.s.get("coverDetail").js() + &self.s.get("coverBright").js() + if self.beta("nowplaying") { "|np" } else { "" };
                if gk != self.glow_key { self.glow_key = gk; self.glow = None; self.media_shadow = None; }
                if key != self.look_key { self.look_key = key; self.icons.clear(); self.hover_glows.clear(); self.cover_glow = None; self.glow = None; self.fonts = None; }
                if self.has("queue") && self.queue_style() == "line" && self.queue_next.is_empty() { self.peek_queue(0); } // (the Up next line: what is next)
                self.ask_next_pic();
                if tint != self.look_tint { self.look_tint = tint; self.hover_glows.clear(); self.cover_glow = None; self.thumb_glow = None; }
                if self.page == "system" { if self.bin == J::Null { self.load_system(); } else { self.ask_notes(); if self.has("temp") && self.temp == J::Null { self.ask("temp", "/temp".into()); } } } // (shown on the System page before its settings were in, or a card of it switched on since)
                self.send_prefs();
                // a fresh copy: the first-run setup, once (setup.js; not in the snapshot check unless asked for)
                if !self.setup.asked && *self.s.get("setupDone") == J::Bool(false) && !std::env::args().any(|a| a.starts_with("--snapshot")) { self.job("setup"); }
                self.widgets_ask(); // (a widget switched on, or the weather's place or unit changed)
                if std::env::args().any(|a| a == "--snapshot-home") { self.wall.tick(&self.s, false, &self.proxy, ID, self.hwnd); } // (no tick runs in a snapshot: the background's picture was never asked for, so a wallpaper was missing from it)
                if (self.light_held.is_some() || self.pages.dragged().is_some()) && self.s == was && self.fonts.is_some() { return; } // (a slider held: its own saved step coming back, already on screen, had all of Home drawn once or twice more for each)
            }
            "home" => {
                let h = j(); if h == J::Null { return; }
                for a in h.get("apps").arr().iter().chain(h.get("games").arr()).chain(h.get("files").arr()) { let id = a.get("id").str().to_string(); if self.icon_bytes.get(&id).map_or(true, |b| b.is_empty()) { self.ask(&format!("icon:{id}"), format!("/icons/{id}.png")); } } // (an empty one may be a busy hub: asked again)
                self.hd.covers.retain(|_, c| c.as_ref().map_or(true, |c| !c.0.is_empty())); // (same for the Steam pictures behind the cards: asked again as they are drawn)
                self.editor.apps = h.get("apps").arr().iter().chain(h.get("games").arr()).map(|a| (a.get("id").str().to_string(), a.get("name").str().to_string())).collect(); // (+ Add > App lists them)
                crate::npieces::share(|s| { s.games = h.get("games").arr().iter().map(|g| g.get("id").str().to_string()).collect(); s.v += 1; });
                self.home = h; self.lib_cache.replace(None);
            }
            w if w.starts_with("w:") => { self.wg.on_net(&w[2..], body); self.window.request_redraw(); }
            w if w.starts_with("h:") => { if self.sheet.on_net(&w[2..], body) { self.window.request_redraw(); } if self.game && w.starts_with("h:ended:") { self.ask("h:mem", "/memory".into()); } } // (a game on the other monitor: the list is not read by itself then, so once after End task)
            "u:done" => { if self.setup.first && !body.is_empty() && !std::env::args().any(|a| a.starts_with("--snapshot")) { self.tour.start(0); } self.on_net("settings", body.clone()); let a = self.setup.on_net("done", body); self.run_search(a); } // (the setup finished: the hub answers with the settings)
            w if w.starts_with("p:ready:") || w.starts_with("u:pic:") => { // a ready-made look's picture: unpacked on a helper thread (14 of them here, 10ms each, froze Settings just as it slid in), then "readypx:" shows it
                let (proxy, what) = (self.proxy.clone(), w.replacen("p:ready:", "readypx:", 1).replacen("u:pic:", "u:px:", 1));
                std::thread::spawn(move || { pic_turn(); if let Some(p) = gfx::decode(&body, Some(crate::npages::READY_PX), None) { let _ = proxy.send_event(Msg::Net(ID, what, p.px)); } else { pic_taken(); } });
            }
            "u:used" => { if j().get("bad").str().is_empty() { self.editor.forget_steps(); self.on_net("settings", body.clone()); } let a = self.setup.on_net("used", body); self.run_search(a); } // (a look picked in the setup is on: the same)
            w if w.starts_with("u:") => { if w.starts_with("u:px:") { pic_taken(); } let a = self.setup.on_net(&w[2..], body); self.run_search(a); }
            w if w.starts_with("n:") => { let a = self.scan.on_net(&w[2..], body); self.run_search(a); }
            "gamepick" => { let none = j().get("none").truthy(); self.toast = Some((if none { "That can't be added: pick a program or shortcut on this PC" } else { "Added to your games" }.into(), Instant::now())); if !none { self.load_library(); } self.window.request_redraw(); }
            w if w.starts_with("gamecover:") => { self.game_pics.remove(&w[10..]); self.toast = Some((if body.is_empty() { "Couldn't change that picture" } else { "Cover picture changed" }.into(), Instant::now())); self.load_library(); self.window.request_redraw(); } // (the library answer fetches it again)
            "gameremoved" => { if j() != J::Null { self.ask("settings", "/settings".into()); self.ask("home", "/home.json".into()); self.load_library(); self.toast = Some(("Removed from your games".into(), Instant::now())); self.window.request_redraw(); } }
            "bin:emptied" => { let b = j(); let ok = b != J::Null && *b.get("ok") != J::Bool(false); if b != J::Null { self.bin = b; } self.toast = Some((if !ok { "Couldn't empty the Recycle Bin" } else { "Recycle Bin emptied" }.into(), Instant::now())); self.window.request_redraw(); }
            "temp:cleared" => { // (the answer is what is left)
                let t = j(); let n = t.get("count").num();
                self.toast = Some((if t == J::Null { "Couldn't clear the temp files".into() } else if t.get("refused").truthy() { "Your temp folder is in an unusual place, so nothing was deleted".into() } else if n > 0.0 { format!("Cleared what it could: {n} file{} still there", if n == 1.0 { " is" } else { "s are" }) } else { "Old temp files cleared".into() }, Instant::now()));
                if t == J::Null { self.ask("temp", "/temp".into()); }
                self.temp = t; self.window.request_redraw();
            }
            w if w.starts_with("killed:") => { self.toast = Some((format!("{} {}", if body.is_empty() { "Couldn't close" } else { "Closed" }, &w[7..]), Instant::now())); net::ask(&self.proxy, ID, "procs", "/procs".into(), false, 800); self.window.request_redraw(); }
            "p:toast" => { self.toast = Some((String::from_utf8_lossy(&body).into(), Instant::now())); self.window.request_redraw(); }
            "themeopen" => { self.ask("p:waiting", "/theme/pending".into()); } // (a theme file double-clicked: the hub holds it; Settings > Themes shows it)
            w if w.starts_with("ed:") => { let a = self.editor.on_net(&w[3..], body, &mut self.s); self.run_search(a); }
            w if w.starts_with("readypx:") => { pic_taken(); let rt = self.rt.as_ref().map(|t| t.0.rt()); self.pages.ready_px(&w[8..], body, rt.as_ref()); self.window.request_redraw(); }
            w if w.starts_with("p:") => { if matches!(w, "p:theme" | "p:pused" | "p:undone" | "p:reset") { self.editor.forget_steps(); } let a = self.pages.on_net(&w[2..], body); self.run_search(a); }
            w if w.starts_with("s:set:") => { let a = self.pages.set.on_net(&w[6..], body); self.run_search(a); }
            w if w.starts_with("s:") => {
                if w == "s:pinned" { self.load_look(); } // (+ Add: the settings changed)
                let a = self.search.on_net(w, body); self.run_search(a);
            }
            "media" => {
                let m = j(); if m == J::Null { return; }
                let v = m.get("art").num().to_string();
                if m.get("art").truthy() && v != self.cover_v { self.ask(&format!("art:{v}"), format!("/art?v={v}")); }
                if !m.get("art").truthy() { if m.get("title").str().is_empty() { crate::nrings::set_cover(""); } /* (a skip has no cover for a moment: the rings keep their colour) */ self.cover_raw.clear(); self.cover = None; self.media_cover = None; self.dock_cover = None; self.dock_glow = None; self.glow = None; self.cover_v.clear(); }
                let new_song = m.get("title").str() != self.song.get("title").str();
                if new_song { crate::anim::set("song.in", 0.0); self.seek_mine = None; } // (a seek aimed at the old song must not hold the new one's bar)
                if new_song || m.get("art").truthy() != self.song.get("art").truthy() { self.song_fade(0.5); } // (the song's name and cover crossfade)
                let resumed = m.get("playing").truthy() && !self.song.get("playing").truthy();
                // (Spotify's reported position wobbles by up to 0.3s from one reading to the next: the bar went back and forth a little each
                // time. Under 1s off, the song still playing, the bar keeps its own steady count; more is a real skip and is taken)
                let ran = self.song.get("pos").num() + self.song_at.elapsed().as_secs_f64();
                let m = if !new_song && !resumed && m.get("playing").truthy() && (m.get("pos").num() - ran).abs() < 1.0 { m.set("pos", J::Num(ran)) } else { m };
                let was = self.song.get("title").str().to_string();
                self.song = m; self.song_at = Instant::now();
                if self.has("queue") && self.queue_style() == "line" {
                    if new_song {
                        // the song that was "next" is the one playing now: on to the one after it in the list already here, so the
                        // line never names the playing song while Spotify is asked
                        if let Some(i) = self.queue_list.iter().position(|q| same_song(&q.0, self.song.get("title").str())) { self.queue_list.drain(..=i); self.queue_old.0.clear(); self.set_next(); }
                        // (not in it: you jumped to another song, and that list is not what comes next any more; not so when it is the song already
                        // showing under Windows' spelling of it: one picked in the queue was named, and taken off the list, by Spotify's)
                        else if !same_song(&was, self.song.get("title").str()) { let l = std::mem::take(&mut self.queue_list); if !l.is_empty() { self.queue_old.0 = l; } self.queue_old.1 = Instant::now(); self.set_next(); }
                        // (what is next now; asked again a few times, as Spotify's own queue catches up a moment after the song changes)
                        self.queue_tries = 4; self.peek_queue(0); // (each answer asks again, 4 times over 20 seconds: a list was read, but it may still be the old one)
                    } else if resumed { self.peek_queue(0); } // (playing again: Spotify's queue may have changed meanwhile)
                    if new_song || resumed { self.queue_miss = 0; self.queue_at = Instant::now() + Duration::from_secs(8); } // (tick asks on while the line is empty)
                    if !self.spotify_song() && !self.queue_next.is_empty() { self.queue_next.clear(); self.queue_list.clear(); } // (another player's song: Spotify's queue is not what comes next)
                }
            }
            w if w.starts_with("lyrics:") => { if w[7..] == format!("{}:{}", self.ly.again, self.ly.key) { self.lyrics_in(&body); } return; } // (a slow answer from before the song or its length changed is dropped)
            "qmenu" => { // the queue read for its menu (queue.js openQueue): the songs, or why there are none
                let q = j();
                if self.menu_late() {
                    if !self.behind && self.menu.is_none() && q.get("state").str() != "ok" { self.toast = Some(("Couldn't reach Spotify. Try again".into(), Instant::now())); self.window.request_redraw(); }
                    self.on_net("queue", body); return;
                } // (no menu out of nowhere over a game; the list is still good for the Up next line)
                match q.get("state").str() {
                    "ok" if !q.get("songs").arr().is_empty() => { self.queue_old.0.clear(); self.on_net("queue", body); self.open_menu(Menu::Queue); }
                    "ok" => self.show_menu(Menu::Queue, vec![("Nothing is queued up in Spotify.".into(), String::new())]),
                    "closed" => self.show_menu(Menu::Queue, vec![("Spotify isn't open.".into(), String::new())]),
                    "blind" => self.show_menu(Menu::Queue, vec![("Spotify has to be restarted once so duskscape. can read its queue.".into(), String::new()), ("Restart Spotify (your music stops for a few seconds)".into(), "restart".into())]),
                    _ => self.show_menu(Menu::Queue, vec![("Couldn't read Spotify.".into(), String::new())]),
                }
                return;
            }
            "liked" => { // Add to Liked Songs: what Spotify's heart did
                let st = j().get("state").str().to_string();
                if st == "blind" && !self.menu_late() { self.show_menu(Menu::Queue, vec![("Spotify has to be restarted once so duskscape. can reach its buttons.".into(), String::new()), ("Restart Spotify (your music stops for a few seconds)".into(), "restart".into())]); return; }
                self.toast = Some((match st.as_str() { "liked" => "Added to your Liked Songs", "already" => "Already in your Liked Songs", "closed" => "Spotify isn't open",
                    "nobutton" => "Couldn't find Spotify's heart button", _ => "Couldn't reach Spotify. Try again" }.into(), Instant::now()));
                self.window.request_redraw();
                return;
            }
            "qplay" => { // a song picked in the queue: Spotify's answer (queue.js)
                let st = j().get("state").str().to_string();
                if st != "played" { self.toast = Some((match st.as_str() { "gone" => "Spotify has taken that song out of its queue", "failed" => "Spotify didn't take the click. Try again", _ => "Couldn't reach Spotify. Try again" }.into(), Instant::now())); self.window.request_redraw(); }
                for ms in [150, 400, 800, 1500] { net::ask(&self.proxy, ID, "media", "/media".into(), false, ms); }
                return;
            }
            "queue" => { // the songs after the one playing (queue.js afterNow): the first is "up next"
                let q = j(); let list = q.get("songs").arr(); let st = q.get("state").str();
                if self.queue_tries > 0 { self.queue_tries -= 1; self.peek_queue([10000, 6000, 3000, 1200][self.queue_tries as usize]); }
                if q != J::Null && (st == "blind") != self.queue_blind { self.queue_blind = st == "blind"; self.window.request_redraw(); }
                // (Spotify shut: its queue is gone with it, the line stops naming a song)
                if st == "closed" && !self.queue_next.is_empty() { self.queue_next.clear(); self.queue_list.clear(); self.window.request_redraw(); }
                if st != "ok" || list.is_empty() { return; } // (no answer, or the Queue panel shut: keep what it showed; tick asks again)
                // the song playing, found in Spotify's list though Windows may name it a little differently ("song*", "song (feat. X)")
                let t = self.song.get("title").str();
                let same = |s: &J| same_song(s.get("title").str(), t);
                // Spotify's list is up to date when its own "now playing" is this song (or it does not say); then the
                // next is its first, unless the song is in it. A list from a while ago (Spotify's window not on screen): the song
                // after this one in it; this one not in it: nothing rather than a wrong song.
                let live = q.get("now") == &J::Null || same(&J::Obj(vec![("title".into(), q.get("now").clone())]));
                // (its own title exactly first, then what Spotify says is playing: "Song (Remix)" later in the list is not this song)
                let now = q.get("now").str(); let exact = |x: &str| list.iter().position(|s| s.get("title").str() == x);
                let at = match exact(t).or_else(|| if live && !now.is_empty() { exact(now) } else { list.iter().position(same) }) { Some(i) => i + 1, None if live => 0, None => list.len() };
                let got: Vec<(String, String)> = list.iter().skip(at).take(30).map(|s| (s.get("title").str().to_string(), s.get("artist").str().to_string())).collect();
                if still_old(&self.queue_old.0, &got, self.queue_old.1.elapsed()) { return; } // (nothing for a moment, rather than a wrong song)
                if !got.is_empty() { self.queue_old.0.clear(); }
                self.queue_list = got;
                if self.has("qcovers") { let _ = self.proxy.send_event(Msg::QueueCovers(self.window.scale_factor() as f32, self.queue_list.clone())); }
                let was = std::mem::take(&mut self.queue_next); self.set_next();
                if !self.queue_next.is_empty() { self.queue_miss = 0; }
                if was != self.queue_next { self.song_fade(0.3); self.window.request_redraw(); }
            }
            w if w.starts_with("wall/") => { if self.wall.on_net(w, body) { self.owed = true; self.fade.ask(0.8); self.window.request_redraw(); } } // (the background's picture or next slide: crossfades in)
            w if w.starts_with("art:") && (w[4..] != self.song.get("art").num().to_string() || gfx::size_of(&body).is_none()) => {} // (no picture came, or half of one, or a late answer for an older song: asked again at the next song check)
            w if w.starts_with("art:") => { // a new cover: its pictures are made on a helper thread (decoding and blurring here held the screen up to 70ms, a hitch in anything moving), then "artready:" shows it
                let k = self.window.scale_factor() as f32; let kz = k * if self.beta("big") { 1.2 } else { 1.0 };
                let sizes = [(self.np_cover * kz).round() as u32, (44.0 * k).round() as u32, if self.page != "media" { 0 } else { let (w, h) = self.css(k); (self.media_side(w, h) * k).round() as u32 }]; // (0: not now, prepare)
                let (np, sg, br) = (self.beta("nowplaying"), gfx::detail_sigma(self.s.get("coverDetail")), self.s.get("coverBright").num());
                let (proxy, v) = (self.proxy.clone(), w[4..].to_string());
                std::thread::spawn(move || {
                    let small = gfx::decode_small(&body); let (glow, dock_glow) = (small.as_ref().map(|p| gfx::album_glow(p, np, sg, br)), small.as_ref().map(|p| gfx::soft_glow(p, 2.0, 1.1))); drop(small);
                    let colour = gfx::decode(&body, Some((32, 32)), None).and_then(|p| gfx::cover_colour(&p)).unwrap_or_else(|| "c8c8d0".into()); // (the music rings' colour; a grey cover: silver)
                    let px = ArtPx { covers: sizes.map(|n| if n == 0 { None } else { gfx::decode_cover(&body, n, n).map(|p| (n, p)) }), glow, dock_glow };
                    if let Ok(mut s) = ART_PX.lock() { *s = Some((v.clone(), px)); }
                    let _ = proxy.send_event(Msg::Net(ID, format!("artready:{v}:{colour}"), body));
                });
            }
            w if w.starts_with("artready:") => { let (v, colour) = w[9..].split_once(':').unwrap_or((&w[9..], "")); let px = ART_PX.lock().ok().and_then(|mut s| s.take_if(|p| p.0 == v)).map(|p| p.1); /* (the pictures, if no other cover took their place) */
                if v != self.song.get("art").num().to_string() { return; } // (skipped meanwhile: an older song's cover must not replace this one's)
                self.art_px = px; crate::nrings::set_cover(colour); self.song_fade(0.5); crate::anim::set("cover.in", 0.0); self.cover_raw = body; self.cover = None; self.media_cover = None; self.dock_cover = None; self.dock_glow = None; self.glow = None; self.cover_v = v.to_string(); self.send_live(); if !self.window.is_visible() { let _ = self.proxy.send_event(crate::Msg::LiveArt(self.cover_v.clone(), vec![], None)); } } // (told at once; the taskbars are told by prepare, on the frame this window draws it, or now if it draws nothing)
            "stats" => { let s = j(); if s != J::Null { crate::npieces::stats_in(&s); self.stats = s; } }
            w if w.starts_with("light:") || w.starts_with("vivid:") => { // the background menu's sliders: seen at once, saved a few times a second and when let go ("save", then "done")
                let mut p = w[6..].split(':'); let Some(n) = p.next().and_then(|n| n.parse::<f64>().ok()) else { return }; let how = p.next().unwrap_or(""); let key = if w.starts_with("vivid:") { crate::nwall::vivid_key(&self.s) } else { "homeLight" };
                self.light_held = (how != "done").then_some((key, n)); self.s = self.s.clone().set(key, J::Num(n));
                if !how.is_empty() { self.run_search(vec![crate::npages::save(&[(key, J::Num(n))])]); }
            }
            "mon:menu" => self.show_menu(Menu::Desk, self.desk_lines(true)), // another monitor's background, right-clicked (nbg.rs)
            "newfolder" => if body.is_empty() { self.toast = Some(("Couldn't make a folder on the desktop".into(), Instant::now())); }
            w if w.starts_with("mon:") => { // a click on a piece on another monitor (nbg.rs)
                use crate::nwidgets::Hit as W;
                match w[4..].split_once('#') { Some(("tick", n)) => { self.wg.click(W::Tick(n.parse().unwrap_or(usize::MAX))); } Some(("remove", n)) => { self.wg.click(W::Remove(n.parse().unwrap_or(usize::MAX))); } _ => { let a = w[4..].to_string(); self.thing(&a); } }
                self.window.request_redraw(); // (the same to-do card on this screen shows the tick too)
            }
            "drives" => { let d = j(); if d.is_arr() { self.drives = d; self.window.request_redraw(); } }
            "bin" => { let b = j(); if b != J::Null { self.bin = b; } }
            "temp" => { let t = j(); if t != J::Null { self.temp = t; } }
            w if w.starts_with("qnext:") => { if w[6..] == self.next_pic.0 { self.next_pic.1 = if gfx::size_of(&body).is_some() { body } else { vec![] }; self.next_pic.2 = None;
                if self.next_pic.1.is_empty() && self.next_late.0 < 4 { self.next_late = (self.next_late.0 + 1, Some(Instant::now() + Duration::from_secs(5 << self.next_late.0))); } } } // (no answer, or Deezer said "slow down": asked again after 5, 10, 20 and 40 seconds. It used to stay without a cover until the next song)
            w if w.starts_with("qafter:") => { if w[7..] == self.after_pic.0 && gfx::size_of(&body).is_some() { self.after_pic.1 = body; } }
            w if w.starts_with("hcov:") => { let sz = gfx::size_of(&body).map(|(a, b)| (a as f32, b as f32)); self.hd.covers.insert(w[5..].to_string(), Some(match sz { Some(sz) => (body, sz), None => (vec![], (0.0, 0.0)) })); }
            "restored" => { // a backup was put back (the hub already told every window to look again): the notes and to-dos are read again too
                self.editor.forget_steps();
                self.notes.loaded = false; self.notes.asked = true; self.notes.save_at = None; self.notes.field.set(""); crate::nwidgets::SAVE_N.fetch_add(1, std::sync::atomic::Ordering::SeqCst); /* (a to-do save still being tried again must not go over the restored list) */ self.ask("notes", "/notes".into()); self.ask("w:todo", "/todo".into());
                self.toast = Some((String::from_utf8_lossy(&body).into_owned(), Instant::now())); self.window.request_redraw();
            }
            "notes:saved" => if !body.is_empty() { self.notes.failed = false; } else if self.notes.loaded { // (the disk is full, or another program has the file)
                self.notes.save_at.get_or_insert(Instant::now() + Duration::from_secs(5));
                if !std::mem::replace(&mut self.notes.failed, true) { self.toast = Some(("Couldn't save your notes, trying again".into(), Instant::now())); self.window.request_redraw(); }
            }
            "notes" => if !self.notes.loaded { // (a good answer starts with a mark, U+FEFF: an empty one without it is a busy hub or a file that can't be read right now, asked again until it can; nothing is saved before that)
                match String::from_utf8_lossy(&body).strip_prefix('\u{feff}') {
                    Some(t) => {
                        self.notes.loaded = true; self.notes.asked = false;
                        let typed = std::mem::take(&mut self.notes.field.value); // (typed before the saved notes were in: goes under them)
                        self.notes.field.set(&if t.is_empty() || typed.is_empty() { format!("{t}{typed}") } else { format!("{t}\n{typed}") });
                    }
                    None => net::ask(&self.proxy, ID, "notes", "/notes".into(), false, 1000),
                }
            }
            "procs" => { // biggest first, the ones not responding before all (extras.js loadProcs)
                let mut l: Vec<J> = j().arr().to_vec();
                l.sort_by(|a, b| (!b.get("Responding").truthy()).cmp(&!a.get("Responding").truthy()).then(b.get("WorkingSet64").num().partial_cmp(&a.get("WorkingSet64").num()).unwrap_or(std::cmp::Ordering::Equal)));
                self.procs = l;
            }
            "library" => { // the games, then each one's cover (again for the ones with a picture you chose: it may have changed)
                let l = j(); if l == J::Null { return; }
                self.lib_cache.replace(None); self.lib = std::env::args().skip_while(|a| a != "--library").nth(1).and_then(|f| std::fs::read_to_string(f).ok()).map_or(l, |t| J::parse(&t)); // (the snapshot check with a made-up answer: "--library sample.json")
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                for g in self.lib_games().iter() {
                    if self.game_pics.get(&g.id).map_or(true, |p| p.is_empty()) || self.lib.get("custom").has_str(&g.id) { self.ask(&format!("pic:{}", g.id), format!("/cover/{}.jpg?v={stamp}", g.id)); }
                }
            }
            w if w.starts_with("pic:") => {
                let id = w[4..].to_string();
                let pic = if gfx::size_of(&body).is_some() { body } else { vec![] }; // (no cover: the hub said 404)
                if self.game_pics.get(&id) != Some(&pic) {
                    self.game_bmps.remove(&id); self.game_icons.remove(&id); self.game_tints.remove(&id); self.game_thumbs.remove(&id);
                    if self.hero_blur.as_ref().is_some_and(|h| h.0 == id) { self.hero_blur = None; }
                    self.hd.covers.remove(&id); self.hd.cover_bmps.remove(&id);
                    self.game_pics.insert(id, pic);
                }
            }
            // the button shows the device in use: its name before " - " (short() in sound.js)
            "audio" | "mic" => {
                let l = j(); if l == J::Null { return; } // (no answer: the list as it was)
                let name = l.arr().iter().find(|d| d.get("active").truthy()).map(|d| d.get("name").str().split(" - ").next().unwrap_or("").to_string()).unwrap_or_else(|| "none".into());
                if &name != if what == "audio" { &self.out_name } else { &self.mic_name } { self.fade.ask(0.25); } // (a device came, went or was picked: its row crossfades)
                let changed = l.arr() != if what == "audio" { &self.outs[..] } else { &self.mics[..] };
                if what == "audio" { self.out_name = name; self.outs = l.arr().to_vec(); } else { self.mic_name = name; self.mics = l.arr().to_vec(); }
                let kind = if what == "audio" { Menu::Out } else { Menu::Mic };
                if changed && self.menu.as_ref().is_some_and(|x| x.0 == kind) && crate::npop::HOME_UP.load(std::sync::atomic::Ordering::Relaxed) { self.list_menu(kind); } // (the open menu was drawn from the last reading: show the new one now; not one closed meanwhile)
            }
            w if w.starts_with("icon:") => { self.icon_bytes.insert(w[5..].to_string(), body); self.icons.remove(&w[5..]); }
            w if w.starts_with("out:set:") || w.starts_with("mic:set:") => { // a device picked ("out:set:ID"): the devices as they are now, so whether Windows really switched
                let out = w.starts_with("out"); let l = j();
                let now = l.arr().iter().find(|d| d.get("active").truthy()); let name = now.map_or("", |d| d.get("name").str().split(" - ").next().unwrap_or(""));
                let done = now.is_some_and(|d| d.get("id").str() == &w[8..]);
                let said = if done && out { format!("Sound now plays through {name}") } else if done { String::new() } else if out && !name.is_empty() { format!("Couldn't switch: sound still plays through {name}") } else { format!("Couldn't switch the {}", if out { "sound" } else { "microphone" }) };
                if !said.is_empty() { self.toast = Some((said, Instant::now())); }
                self.on_net(if out { "audio" } else { "mic" }, body); self.window.request_redraw(); return;
            }
            _ => {}
        }
        if !self.behind || self.owed && crate::nwall::bar_sees(&self.s, false) { self.window.request_redraw(); } // (covered: nothing of it is seen; uncovering redraws, main.rs was_behind)
    }
    // the Up next line's song: the first of the queue kept here
    pub(super) fn set_next(&mut self) { self.queue_next = self.queue_list.first().map(|(t, a)| if a.is_empty() { t.clone() } else { format!("{t} \u{b7} {a}") }).unwrap_or_default(); self.ask_next_pic(); }
    // look switch "Up next shows the next song": that song's cover from the hub, with queue covers on (the same picture the queue menu shows)
    pub(super) fn ask_next_pic(&mut self) {
        let next = self.queue_list.first().filter(|_| self.beta("nextsong") && self.has("qcovers")).cloned();
        let key = next.as_ref().map(|(t, a)| format!("{t}{a}")).unwrap_or_default();
        if key == self.next_pic.0 { return; }
        let ready = if !key.is_empty() && self.after_pic.0 == key { std::mem::take(&mut self.after_pic.1) } else { vec![] }; // (fetched one song early: shows the moment the list moves up)
        self.next_pic = (key.clone(), ready, None); self.next_late = (0, None);
        if let Some((t, a)) = next.filter(|_| self.next_pic.1.is_empty()) { self.ask(&format!("qnext:{key}"), crate::npop::cover_path(&t, &a)); }
        // ...and the song after it, ahead of time
        let after = self.queue_list.get(1).filter(|_| !key.is_empty()).cloned();
        self.after_pic = (after.as_ref().map(|(t, a)| format!("{t}{a}")).unwrap_or_default(), vec![]);
        if let Some((t, a)) = after { self.ask(&format!("qafter:{}", self.after_pic.0), crate::npop::cover_path(&t, &a)); }
    }
    // The games, as games.js libGames(): the Steam games (not the ones that are apps on Home, nor well-known tools), then
    // the other games on Home; sorted as picked.
    // cached: cleared where home, lib, the settings or the sort are replaced
    pub(super) fn lib_games(&self) -> std::rc::Rc<Vec<LibGame>> {
        if let Some(c) = &*self.lib_cache.borrow() { return c.clone(); }
        let out = std::rc::Rc::new(self.lib_games_build()); self.lib_cache.replace(Some(out.clone())); out
    }
    pub(super) fn lib_games_build(&self) -> Vec<LibGame> {
        let apps: Vec<String> = self.home.get("apps").arr().iter().map(|a| a.get("name").str().to_lowercase()).collect();
        let tools = ["blender", "3dmark", "wallpaper engine", "steamvr", "soundpad", "obs studio", "aseprite", "krita"];
        let tool = |n: &str| { let n = n.to_lowercase(); tools.iter().any(|t| n.starts_with(t) && !n[t.len()..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_')) };
        let home_games = self.home.get("games").arr();
        let play = !self.beta("noplaytime"); // Settings > Show playtime on games
        let mut out = vec![];
        for g in self.lib.get("steam").arr() {
            let (appid, name) = (g.get("appid").str(), g.get("name").str());
            if apps.contains(&name.to_lowercase()) || tool(name) { continue; }
            let run = format!("steam://rungameid/{appid}");
            let icon = home_games.iter().find(|h| h.get("run").str() == run).map(|h| h.get("id").str().to_string()).unwrap_or_default();
            out.push(LibGame { id: format!("g-steam-{appid}"), name: name.into(), last: g.get("last").num(), size: g.get("size").num(), steam: appid.into(), icon, mins: if play { g.get("mins").num() } else { 0.0 }, time: if play { g.get("time").str().into() } else { String::new() }, since: String::new() });
        }
        for h in home_games {
            let run = h.get("run").str();
            if steam_run(run) { continue; }
            let name = h.get("name").str();
            let last = if name.to_lowercase().contains("roblox") { self.lib.get("roblox").num() } else { 0.0 };
            let p = self.lib.get(if play { "played" } else { "-" }).get(h.get("id").str()); // duskscape.'s own count for this game, if it has one
            out.push(LibGame { id: h.get("id").str().into(), name: name.into(), last: last.max(p.get("last").num()), size: 0.0, steam: String::new(), icon: h.get("id").str().into(), mins: p.get("mins").num(), time: p.get("time").str().into(), since: p.get("since").str().into() });
        }
        match self.lib_sort.as_str() {
            "az" => out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            "size" => out.sort_by(|a, b| b.size.partial_cmp(&a.size).unwrap_or(std::cmp::Ordering::Equal)),
            "most" if play => out.sort_by(|a, b| b.mins.partial_cmp(&a.mins).unwrap_or(std::cmp::Ordering::Equal).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))),
            _ => out.sort_by(|a, b| b.last.partial_cmp(&a.last).unwrap_or(std::cmp::Ordering::Equal).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))),
        }
        let q = self.find.value.trim().to_lowercase(); // (the Games page's search: only the names holding what is typed; emptied on coming to the page, so covers are asked for every game)
        if !q.is_empty() { out.retain(|g| g.name.to_lowercase().contains(&q)); }
        out
    }
    // ---- pictures, made at the size they are drawn (k = screen pixels per CSS pixel) ----
    pub(super) fn prepare(&mut self, rt: &ID2D1RenderTarget, k: f32) {
        if let Some(c) = self.again.take() { if c != self.np_cover { self.np_cover = c; self.cover = None; self.cover_shadow = None; self.cover_glow = None; } }
        if self.grain.is_none() { self.grain = gfx::bitmap(rt, &gfx::grain_tile(), 1.0); }
        let games: Vec<String> = self.home.get("games").arr().iter().map(|a| a.get("id").str().to_string()).collect();
        let files: Vec<String> = self.home.get("files").arr().iter().map(|a| a.get("id").str().to_string()).collect();
        let full_side = match self.s.get("tileSize").str() { "s" => 40.0, "m" => 48.0, _ => 56.0 }; let edge_side = if self.layout() == "edge" { edge::edge_side(&self.s) } else { full_side };
        let placed = placed_apps(&self.s); // (an app placed in Edit look is drawn bigger from the same picture: not made small for Edge)
        let hot = match self.hover { _ if self.edgy() => None, Some(Hit::App(i)) => Some(self.home.get("apps").at(i).get("id").str().to_string()), Some(Hit::Game(i)) => Some(self.home.get("games").at(i).get("id").str().to_string()), Some(Hit::File(i)) => files.get(i).cloned(), _ => None }; // (the glow is built only for the hovered icon, when first needed; Edge and Picture draw none)
        let ids: Vec<String> = self.icon_bytes.keys().filter(|id| !self.icons.contains_key(*id) || hot.as_deref() == Some(id.as_str()) && !self.hover_glows.contains_key(*id)).cloned().collect();
        let kz = k * if self.beta("big") { 1.2 } else { 1.0 }; // (Beta "big": Home drawn 1.2 times as big)
        let covers = !self.home_icons() && !self.edgy(); // (game pictures on Home: Covers)
        let cards = covers && self.beta("gamecards"); // (look switch "Matching cards for games without cover art")
        let minimal_cards = cards && self.layout() == "minimal"; // (those cards are big there: a bigger icon)
        if cards { for id in &games { if !self.hd.tints.contains_key(id) { if let Some(b) = self.icon_bytes.get(id) { // the card's colour: its icon's strongest (none: a grey icon)
            let c = gfx::decode(b, Some((32, 32)), None).and_then(|p| gfx::cover_colour(&p)); self.hd.tints.insert(id.clone(), c); } } } }
        if self.next_pic.2.is_none() && !self.next_pic.1.is_empty() { let n = (22.0 * kz).round() as u32; self.next_pic.2 = gfx::decode_cover(&self.next_pic.1, n, n).and_then(|p| gfx::bitmap(rt, &p, kz)); }
        for id in ids {
            let k = kz; let app_side = if placed.contains(&id) { full_side } else { edge_side };
            let side = ((if games.contains(&id) { if covers && minimal_cards { 96.0 } else if covers { 52.0 } else if matches!(self.layout(), "stage" | "headline") || self.edgy() { app_side } else if self.layout() == "split" { 48.0 } else { 40.0 } } else if files.contains(&id) && !self.edgy() { 40.0 } else { app_side }) * k).round() as u32;
            if !self.icons.contains_key(&id) {
                let made = gfx::decode(&self.icon_bytes[&id], Some((side, side)), None).map(|p| {
                    // filter: drop-shadow(0 6px 10px rgba(0,0,0,.45))
                    let sh = if self.edgy() { None } else { let (sh, pad) = gfx::drop_shadow(&p, 10.0 * k, rgba(0, 0, 0, 0.45)); gfx::bitmap(rt, &sh, k).map(|b| (b, pad as f32 / k)) }; // (Edge and Picture draw none: edge.rs)
                    (gfx::bitmap(rt, &p, k), sh)
                });
                self.icons.insert(id.clone(), made.and_then(|(b, s)| b.map(|b| (b, s))));
            }
            if hot.as_deref() != Some(id.as_str()) || self.hover_glows.contains_key(&id) { continue; }
            // while hovered: filter: drop-shadow(0 0 2px accent) (0 0 8px accent) (0 0 18px accent 60%) instead of the dark one
            let acc = self.accent();
            let glows = gfx::decode(&self.icon_bytes[&id], Some((side, side)), None).map(|p| [(2.0f32, 1.0f32), (8.0, 1.0), (18.0, 0.6)].iter().filter_map(|(blur, a)| {
                let (g, pad) = gfx::drop_shadow(&p, blur * k, D2D1_COLOR_F { a: *a, ..acc }); gfx::bitmap(rt, &g, k).map(|b| (b, pad as f32 / k)) }).collect()).unwrap_or_default();
            self.hover_glows.insert(id, glows);
        }
        let small = std::cell::OnceCell::new(); if let Some((_, p)) = self.cover_small.take().filter(|c| c.0 == self.cover_v) { let _ = small.set(Some(p)); } // (the cover for both glows, when a helper thread did not make them)
        if !self.cover_raw.is_empty() {
            if self.cover.is_none() { let n = (self.np_cover * kz).round() as u32; self.cover = self.art_take(0, n).or_else(|| gfx::decode_cover(&self.cover_raw, n, n)).and_then(|p| gfx::bitmap(rt, &p, kz)); }
            if self.glow.is_none() { // --cover: softGlow(cover, the Music-page look) stretched over the screen
                // (the cover itself, lightly blurred, so the background looks like the album; was soft_glow's colour wash)
                let (np, sg, br) = (self.beta("nowplaying"), gfx::detail_sigma(self.s.get("coverDetail")), self.s.get("coverBright").num());
                let g = self.art_px.as_mut().and_then(|a| a.glow.take()).or_else(|| small.get_or_init(|| gfx::decode_small(&self.cover_raw)).as_ref().map(|p| gfx::album_glow(p, np, sg, br)));
                self.glow = g.as_ref().and_then(|g| gfx::bitmap(rt, g, 1.0));
                if let (Some(g), false, true) = (g, self.cover_v.is_empty(), self.window.is_visible()) { let _ = self.proxy.send_event(crate::Msg::LiveArt(self.cover_v.clone(), self.cover_raw.clone(), Some((g.w, g.h, g.px)))); } // the taskbars switch on this very frame, with these very pixels (they used to fetch and blur their own, a few frames late). Not from a snapshot's hidden window: each message woke its loop into drawing again, and it never quit
            }
        }
        if covers { // game pictures "Covers": each Steam game's cover (render.js pic): Minimal at its own size, the others 130x196 inside the tile's edge
            let minimal = self.layout() == "minimal";
            for g in self.home.get("games").arr() {
                let id = g.get("id").str().to_string();
                let run = g.get("run").str();
                let steam = steam_run(run);
                if !steam && !cards { continue; } // (the others only with "Matching cards": a picture you chose for one is its cover)
                if !steam && !self.hd.covers.contains_key(&id) && std::env::args().any(|a| a == "--bare-cards") { self.hd.covers.insert(id.clone(), Some((vec![], (0.0, 0.0)))); } // (the snapshot check: as if they had no picture)
                let Some(got) = self.hd.covers.get(&id) else { self.hd.covers.insert(id.clone(), None); self.ask(&format!("hcov:{id}"), format!("/cover/{id}.jpg")); continue };
                let Some((b, (nw, nh))) = got.as_ref().filter(|c| !c.0.is_empty()) else { continue };
                let (cw, ch) = if !minimal { (130.0, 196.0) } else if steam { (*nw, *nh) } else { self.card_size() };
                let px = ((cw * kz).round() as u32, (ch * kz).round() as u32);
                if self.hd.cover_bmps.get(&id).is_some_and(|c| c.0 == px) { continue; }
                let bmp = gfx::decode_cover(b, px.0, px.1).and_then(|p| gfx::bitmap(rt, &p, kz));
                self.hd.cover_bmps.insert(id, (px, bmp));
            }
        }
        if self.lib != J::Null {
            let (w, h) = self.css(k);
            let (_, _, _, cw) = Self::games_grid(w, false);
            let (pw, ph) = ((cw * k).round() as u32, (cw * 1.5 * k).round() as u32);
            let list = self.lib_games();
            let (icons_view, rec) = (self.lib_icons(), Self::recent(&list));
            // Only the pictures one screen shows are always ready (every one of a big library took a lot of memory all day); on the Games
            // page the others follow once nothing moves, a few each frame, and are let go again once it is left
            let (_, _, cols, gw) = Self::games_grid(w, icons_view);
            let row = (if icons_view { gw + 14.0 } else { gw * 1.5 + 22.0 } + 8.0 + lu(19.6) + 2.0 + lu(16.8)).max(60.0); // (a row as games.rs draws it)
            let open = self.page == "games";
            let first = if open { ((self.games_scroll.min(self.games_max) - 373.0).max(0.0) / row) as usize * cols } else { 0 }; // (373: the most there is above the first row)
            let last = first + ((h / row) as usize + 3) * cols;
            let near = move |i: usize| (first..last).contains(&i) || Some(i) == rec;
            let t0 = Instant::now();
            let calm = open && !crate::anim::active(crate::anim::HOME); // (not while the page opens or scrolls: a cover takes longer than a frame at 270 Hz)
            let more = move || calm && t0.elapsed() < Duration::from_millis(4);
            if !open && self.game_bmps.len().max(self.game_thumbs.len()) > last + 1 {
                let keep: std::collections::HashSet<&str> = list.iter().enumerate().filter(|(i, _)| near(*i)).map(|(_, g)| g.id.as_str()).collect();
                self.game_bmps.retain(|id, _| keep.contains(id.as_str())); self.game_thumbs.retain(|id, _| keep.contains(id.as_str()));
                self.game_icons.retain(|id, _| keep.contains(id.as_str())); self.game_tints.retain(|id, _| keep.contains(id.as_str()));
            }
            if icons_view { // the Icons view: each game's icon at 60% of its square with a drop shadow (0 6px 14px .45); no icon: its cover, square
                let (_, _, _, iw) = Self::games_grid(w, true);
                let s = ((iw * 0.6 * k).round() as u32).max(1);
                for (gi, g) in list.iter().enumerate() {
                    if self.game_thumbs.contains_key(&g.id) || !near(gi) && !more() { continue; }
                    let made = if let Some(bytes) = self.icon_bytes.get(&g.icon).filter(|b| !b.is_empty()) {
                        gfx::decode(bytes, Some((s, s)), None).and_then(|p| { let (sh, pad) = gfx::drop_shadow(&p, 14.0 * k, rgba(0, 0, 0, 0.45)); gfx::bitmap(rt, &p, k).map(|b| (b, gfx::bitmap(rt, &sh, k).map(|x| (x, pad as f32 / k)))) })
                    } else if let Some(b) = self.game_pics.get(&g.id) {
                        if b.is_empty() { None } else { gfx::decode_cover(b, s, s).and_then(|p| gfx::bitmap(rt, &p, k)).map(|b| (b, None)) }
                    } else { continue }; // (its picture not in yet)
                    self.game_thumbs.insert(g.id.clone(), made);
                }
                // the one under the mouse: its icon glows in the accent colour (drop-shadow 2px/8px/18px accent)
                let hov = match self.hover { Some(Hit::LibGame(i)) => list.get(i).map(|g| g.clone()), _ => None };
                if let Some(g) = hov.filter(|g| self.thumb_glow.as_ref().map_or(true, |t| t.0 != g.id)) {
                    let acc = self.accent();
                    let made = self.icon_bytes.get(&g.icon).filter(|b| !b.is_empty()).and_then(|bytes| gfx::decode(bytes, Some((s, s)), None))
                        .and_then(|p| { let (sh, pad) = gfx::drop_shadow(&p, 8.0 * k, D2D1_COLOR_F { a: 0.9, ..acc }); gfx::bitmap(rt, &sh, k).map(|b| (b, pad as f32 / k)) });
                    self.thumb_glow = Some((g.id.clone(), made));
                }
            }
            for (gi, g) in list.iter().enumerate() {
                if icons_view && Some(gi) != rec || !near(gi) && !more() { continue; } // (the Icons view draws a cover only for "Jump back in")
                if !self.game_bmps.contains_key(&g.id) { if let Some(b) = self.game_pics.get(&g.id) {
                    let bmp = if b.is_empty() { None } else { gfx::decode_cover(b, pw, ph).and_then(|p| gfx::bitmap(rt, &p, k)) };
                    self.game_bmps.insert(g.id.clone(), bmp);
                } }
                // no cover: its icon (44% of the poster wide) and the icon's colours behind it
                if self.game_bmps.get(&g.id).is_some_and(|b| b.is_none()) && !self.game_icons.contains_key(&g.id) {
                    if let Some(bytes) = self.icon_bytes.get(&g.icon) {
                        let s = (cw * 0.44 * k).round() as u32;
                        self.game_icons.insert(g.id.clone(), gfx::decode(bytes, Some((s, s)), None).and_then(|p| gfx::bitmap(rt, &p, k)));
                        self.game_tints.insert(g.id.clone(), gfx::decode(bytes, None, None).map(|p| gfx::soft_glow(&p, 1.7, 0.8)).and_then(|g| gfx::bitmap(rt, &g, 1.0)));
                    }
                }
            }
            self.more_pics = open && !self.behind && list.len() > last - first && !more(); // (tick asks for the next frame: a redraw asked for here, while drawing, is lost. Some may be left to make: another frame, until they are, so scrolling later has none to wait for)
            // "Jump back in": the last played game's cover, blurred and darkened behind it
            if let Some(r) = Self::recent(&list).map(|i| &list[i]) {
                if self.hero_blur.as_ref().map_or(true, |h| h.0 != r.id) && self.game_pics.contains_key(&r.id) {
                    let b = self.game_pics.get(&r.id).filter(|b| !b.is_empty()).and_then(|b| gfx::decode_small(b)).map(|p| gfx::soft_glow(&p, 1.3, 0.45)).and_then(|g| gfx::bitmap(rt, &g, 1.0));
                    self.hero_blur = Some((r.id.clone(), b));
                }
            }
            if self.poster_shadows.len() > 64 { self.poster_shadows.clear(); } // (sizes never repeat after a resize: keep the cache small)
            for lifted in [false, true] { // .poster: 0 10px 26px .45; hovered 0 16px 34px .55
                self.poster_shadows.entry((pw, ph, lifted)).or_insert_with(|| {
                    let (blur, a) = if lifted { (34.0, 0.55) } else { (26.0, 0.45) };
                    let (sh, pad) = gfx::box_shadow(pw, ph, 12.0 * k, blur * k, rgba(0, 0, 0, a)); // (at their full size: posters side by side lie in each other's shadow, and two small ones add up to two steps off)
                    gfx::bitmap(rt, &sh, k).map(|b| (b, pad as f32 / k))
                });
            }
        }
        { // (made for every page up front: a page switched to then has nothing left to make but the Music page's cover)
            if !self.cover_raw.is_empty() {
                let n = (44.0 * k).round() as u32;
                if self.dock_cover.is_none() { self.dock_cover = self.art_take(1, n).or_else(|| gfx::decode_cover(&self.cover_raw, n, n)).and_then(|p| gfx::bitmap(rt, &p, k)); }
                if self.dock_glow.is_none() { let ready = self.art_px.as_mut().and_then(|a| a.dock_glow.take()); self.dock_glow = ready.or_else(|| small.get_or_init(|| gfx::decode_small(&self.cover_raw)).as_ref().map(|p| gfx::soft_glow(p, 2.0, 1.1))).and_then(|g| gfx::bitmap(rt, &g, 1.0)); }
            }
            let w = self.css(k).0;
            let dw = ((w - 40.0).min(900.0) * k).round() as u32;
            if self.dock_shadow.as_ref().map_or(true, |d| d.0 != dw) { // 0 -2px 26px -10px #0009: the bar less 10px all round, 2px up
                self.dock_shadow = Some((dw, gfx::soft_shadow(rt, dw.saturating_sub((20.0 * k) as u32).max(1), ((64.0 - 20.0) * k).round() as u32, 10.0 * k, 26.0 * k, rgba(0, 0, 0, 0.6), k)));
            }
        }
        { // the Music page's cover (media_side), radius 22, its shadow (Beta nowplaying: 0 30px 90px .7, else 0 10px 30px .6)
            let (w, h) = self.css(k); let n = (self.media_side(w, h) * k).round() as u32;
            if self.media_n != n { self.media_n = n; self.media_cover = None; self.media_shadow = None; } // (another layout or screen: another size)
            if self.page == "media" && self.media_cover.is_none() && !self.cover_raw.is_empty() { // (made as the page opens, 2 ms: 0.7 MB of graphics memory; let go by `rest`)
                self.media_cover = self.art_take(2, n).or_else(|| gfx::decode_cover(&self.cover_raw, n, n)).and_then(|p| gfx::bitmap(rt, &p, k)); }
            if self.pages.dragged().is_some() { self.cover_small = small.into_inner().flatten().map(|p| (self.cover_v.clone(), p)); } // (Brightness or Detail held: the next step makes the glow again)
            self.art_px = None; // (every size of the cover is a bitmap by now)
            if self.media_shadow.is_none() {
                let (blur, a) = if self.beta("nowplaying") { (90.0, 0.7) } else { (30.0, 0.6) };
                self.media_shadow = gfx::soft_shadow(rt, n, n, 22.0 * k, blur * k, rgba(0, 0, 0, a), k);
            }
        }
        if self.cover_glow.is_none() && self.hover == Some(Hit::Cover) { // (made when it is first pointed at, 3 ms) .np-art:hover: 0 0 26px 4px in the album colour at 65% (the cover's size + 4px all round)
            let n = ((self.np_cover * 1.04 + 8.0) * k).round() as u32;
            let (g, pad) = gfx::box_shadow(n, n, (CR + 4.0) * k, 26.0 * k, D2D1_COLOR_F { a: 0.65, ..self.accent() }); // (at its full size: a bright colour made smaller can be two steps off)
            self.cover_glow = gfx::bitmap(rt, &g, k).map(|b| (b, pad as f32 / k));
        }
        if self.cover_shadow.is_none() && !self.edgy() { // (Edge and Picture have no such cover) .np-art: box-shadow 0 10px 30px rgba(0,0,0,.6), radius 12
            let n = (self.np_cover * k).round() as u32;
            self.cover_shadow = gfx::soft_shadow(rt, n, n, CR * k, 30.0 * k, rgba(0, 0, 0, 0.6), k);
        }
    }
}

// A new cover's pictures, made on a helper thread (art: above) and used once by prepare where their size still fits
pub(super) struct ArtPx { pub covers: [Option<(u32, gfx::Px)>; 3], pub glow: Option<gfx::Px>, pub dock_glow: Option<gfx::Px> } // covers: Home's, the music bar's, the Music page's
pub(super) static ART_PX: std::sync::Mutex<Option<(String, ArtPx)>> = std::sync::Mutex::new(None);
impl Home { fn art_take(&mut self, i: usize, n: u32) -> Option<gfx::Px> { self.art_px.as_mut().and_then(|a| a.covers[i].take()).filter(|(m, _)| *m == n).map(|p| p.1) } }
