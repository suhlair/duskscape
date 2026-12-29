// ---- Home, layouts "Edge" and "Picture": the background is the page, and everything on it grows out of the screen's edge ----
// The clock in the top left corner, the page dots and the power button in the top right, the song hanging from the middle of the top (it opens
// under the mouse) and the apps, games and folder in a panel on the right side (the left with the taskbar on the right), so a taskbar sliding out at the bottom never covers them. One flat colour (Settings > Background > Background colour), the same as the
// taskbar's own colour in the themes made for it, so panels and bar are one shape. The search rises from the bottom too (nsearch.rs).
// Picture: the same, but its panels wait outside the screen until the mouse is at the top or at that side (peek); till then only a small clock and
// the song's name, in the bottom left corner.
use super::*;

pub(super) const ROUND: f32 = 22.0; // the panels' corners, and the hollow ones where they meet the edge
fn a(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { a: c.a * a, ..c } }
// how many tiles a column of the side panel holds: all in one if they fit, else the games and the apps each on their own, cut to the height
fn lines_of(apps: usize, games: usize, folder: usize, most: usize) -> Vec<Vec<usize>> {
    let all: Vec<usize> = (0..apps + games + folder).collect(); if all.is_empty() { return vec![]; }
    if all.len() <= most { return vec![all]; }
    let (g, rest): (Vec<usize>, Vec<usize>) = all.into_iter().partition(|&i| i >= apps && i < apps + games);
    [g, rest].iter().flat_map(|v| v.chunks(most.max(1)).map(|c| c.to_vec())).collect()
}

impl Home {
    pub(super) fn edgy(&self) -> bool { panels(&self.s) }
    pub(super) fn picture(&self) -> bool { self.s.get("layout").str() == "picture" }
    pub(super) fn edge_home(&self) -> bool { self.page == "home" && self.edgy() && !self.sings() && !self.resting } // (karaoke has the whole page, as in the other layouts)
    pub(super) fn panel_col(&self) -> D2D1_COLOR_F { panel_col(&self.s) }
    // look switch "flyin": each part comes in from past its own edge, `i` steps after the first; else it only settles. How far it still is, 0..1
    fn edge_off(&self, i: usize) -> f32 {
        let came = self.edge_came(i); if !self.picture() { return came; }
        let low = i == 2; let on = self.editor.on || self.tour.open() || if low { !self.search.open && (self.peek.1 || matches!(self.hover, Some(Hit::App(_) | Hit::Game(_) | Hit::Folder | Hit::File(_) | Hit::MoreFiles))) } else { self.peek.0 || self.seek_drag || self.vol_drag.is_some() || matches!(self.menu, Some((Menu::Power | Menu::Song | Menu::Queue, _))) || matches!(self.hover, Some(Hit::Cover | Hit::Page(_) | Hit::Tab | Hit::Power)) };
        came.max(1.0 - crate::anim::to(("home.peek", low), if on { 1.0 } else { 0.0 }, 0.26))
    }
    // layout Picture: is the mouse at the top or at the apps' side (once a panel is out, anywhere on it)? Asked at every move of the mouse; true if that changed
    pub(super) fn peeks(&mut self) -> bool {
        if matches!(self.menu, Some((Menu::Tile, _))) { return false; } // (a tile's or a part's menu is up: the panels stay as they were)
        let w = self.css(self.window.scale_factor() as f32).0;
        let hides = self.bottom_pad == 0.0 && self.pads[1] == 0.0 && self.has("taskbar");
        let strip = if hides && crate::edge() == 1 { crate::thick() as f32 + 28.0 } else { 28.0 }; // (a taskbar that hides at the top comes out under the mouse: the panel opens on the way off it too)
        let now = match self.mouse { Some((x, y)) if self.edge_home() && self.picture() => { let top = y < if self.peek.0 { 150.0 } else { strip }; (top, !top && if on_left() { x } else { w - x } <= if self.peek.1 { self.apps_w + 24.0 } else { 28.0 }) } _ => (false, false) };
        std::mem::replace(&mut self.peek, now) != now
    }
    fn edge_came(&self, i: usize) -> f32 {
        if self.beta("flyin") { return match crate::anim::mode() { crate::anim::Mode::Full => 1.0, crate::anim::Mode::Subtle => 0.25, _ => 0.0 } * (1.0 - crate::anim::after(("home.part", i), i as f32 * 0.12, 0.55, 0.91)); }
        1.0 - crate::anim::to(("home.part", i), 1.0, 0.35)
    }
    // the two top corners, under the strip's own things (the menu button, the dots, the readout, the power button): from draw_all, which moves the strip along with them
    pub(super) fn edge_top(&self, f: &Fonts, styles: &J) -> f32 { let (ch, dh) = Self::clock_lines(f, styles); -(ch + dh + 56.0) * self.edge_off(0) }
    // the clock's and the date's line heights (Edit look can make them bigger; the panel grows with them)
    fn clock_lines(f: &Fonts, styles: &J) -> (f32, f32) {
        let lh = |g: &'static str, f: &Font, size: f32, lh: f32| crate::neditor::Sty::of(styles, g, "").lh(&Font { size, ..f.clone() }, lh);
        (lh("bigclock", &f.clock, 38.0, 46.0), lh("bigdate", &f.body, 13.0, 18.0))
    }
    pub(super) fn draw_edge_top(&self, rt: &ID2D1RenderTarget, f: &Fonts, w: f32, k: f32, styles: &J, spots: &std::cell::RefCell<Vec<crate::neditor::Spot>>) {
        let (sn, c, now) = (|r: D2D_RECT_F| gfx::snap(r, k), self.panel_col(), local_time());
        let made = |f: &Font, weight: i32, size: f32| crate::neditor::made(&f.family, weight, size).unwrap_or_else(|| f.clone());
        let (cf, df) = (made(&f.clock, 600, 38.0), made(&f.body, 500, 13.0));
        let (ct, dt) = (clock_text(&now, self.s.get("clock24").truthy()), date_text(&now));
        let wide = |g: &'static str, f: &Font, t: &str, lh: f32| crate::neditor::Sty::of(styles, g, "").line(f, t, 600.0, lh, 0.0).map_or(0.0, |l| l.width);
        let cw = wide("bigclock", &cf, &ct, 46.0).max(wide("bigdate", &df, &dt, 18.0));
        let (ch, dh) = Self::clock_lines(f, styles);
        let r = sn(rect(0.0, 0.0, 74.0 + cw + 30.0, 10.0 + ch + 1.0 + dh + 13.0));
        let gone = |g: &'static str, el: &str| crate::neditor::Sty::of(styles, g, el).hidden() && !self.editor.on; // (hidden in Edit look: no empty panel either)
        if !(gone("bigclock", "#clock") && gone("bigdate", "#date")) { gfx::fill_corners(rt, r, [0.0, 0.0, ROUND, 0.0], c); gfx::fillet(rt, r.right, 0.0, ROUND, 1.0, 1.0, c); gfx::fillet(rt, 0.0, r.bottom, ROUND, 1.0, 1.0, c); }
        for (g, el, name, f, t, y, lh, col) in [("bigclock", "#clock", "Clock", &cf, &ct, 10.0, ch, gfx::c_text()), ("bigdate", "#date", "Date", &df, &dt, 11.0 + ch, dh, soft())] {
            let q = crate::neditor::part(rt, styles, spots, g, el, name, rect(74.0, y, cw, lh), 0.0);
            if let Some(l) = q.st.line(f, t, 600.0, if g == "bigclock" { 46.0 } else { 18.0 }, 0.0) { gfx::text(rt, &l, 74.0, y, q.st.col(col)); } q.end(rt);
        }
        if gone("top", "#top") { return; }
        let r = sn(rect(self.strip_l - 26.0, 0.0, w - self.strip_l + 26.0, 67.0)); // (how far left the strip's things reached in the frame before)
        gfx::fill_corners(rt, r, [0.0, 0.0, 0.0, ROUND], c); gfx::fillet(rt, r.left, 0.0, ROUND, -1.0, 1.0, c); gfx::fillet(rt, w, r.bottom, ROUND, -1.0, 1.0, c);
    }

    pub(super) fn draw_edge(&mut self, fr: &Frame, hits: &mut Vec<(D2D_RECT_F, Hit)>) {
        let Frame { rt, f, acc, w, h, k, hv, styles, ed_spots, .. } = *fr;
        let acc = if gfx::neon_style(&self.s) { gfx::bright(&self.s) } else { acc };
        let (sn, c, ph) = (|r: D2D_RECT_F| gfx::snap(r, k), self.panel_col(), gfx::px(h - self.bottom_pad, k));
        let part = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32| crate::neditor::part(rt, styles, ed_spots, group, el, name, r, rad);
        let made = |f: &Font, weight: i32, size: f32| crate::neditor::made(&f.family, weight, size).unwrap_or_else(|| f.clone());
        self.hd.max = 0.0; self.hd.at = 0.0; // (nothing here scrolls)
        if self.picture() && self.mouse.is_some() && !self.search.open && !self.editor.on && !self.seek_drag && self.vol_drag.is_none() && self.edge_off(1).min(self.edge_off(2)) < 1.0 { self.wheeled = true; } // (a panel slides under a still mouse: what is under it is looked up again after each frame)
        self.rings_at(w / 2.0, ph * 0.46, ph * 0.4, w, h, false); // (the circle of sound bars, if it is on: in the middle)
        if self.picture() { self.small_words(rt, f, ph, styles, (self.edge_off(1).min(self.edge_off(2)) * 2.0 - 1.0).max(0.0) * (1.0 - crate::anim::to("edge.apps", if self.search.open { 1.0 } else { 0.0 }, 0.24))); } // (gone while a panel or the search is out)
        else { gfx::fillet(rt, 0.0, ph, ROUND, 1.0, -1.0, c); gfx::fillet(rt, w, ph, ROUND, -1.0, -1.0, c); }

        // ---- the song: a pill, opening into the player while the mouse is on it ----
        if self.edge_off(1) >= 1.0 { SEEK_W.with(|s| s.set(0.0)); } // (not on the screen: once a second is enough, not once per pixel of its bar)
        else if !self.off("music") && self.song.get("title").truthy() {
            let open = self.seek_drag || self.vol_drag.is_some() || self.editor.on || matches!(self.menu, Some((Menu::Queue, _))) || matches!(hv, Some(Hit::Cover | Hit::Prev | Hit::Toggle | Hit::Next | Hit::Seek | Hit::Sing | Hit::Queue | Hit::Mute | Hit::Vol)); // (the queue's list holds it open)
            let t = crate::anim::to("edge.song", if open { 1.0 } else { 0.0 }, 0.26);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let (small, big) = ((1.0 - t * 2.5).max(0.0), (t * 2.5 - 1.5).max(0.0)); // (the pill's line fades out before the player's come in)
            let (title, artist) = (self.song.get("title").str().to_string(), self.song.get("artist").str().to_string());
            let (tf, af) = (made(&f.np_title, 600, 14.0), made(&f.np_artist, 400, 14.0));
            let room = (w * 0.26).clamp(200.0, 360.0);
            let tl = gfx::line(&tf, &title, room, 20.0, 0.0); let tw = tl.as_ref().map_or(0.0, |l| l.width);
            let al = (room - tw > 60.0 && !artist.is_empty()).then(|| gfx::line(&af, &format!("\u{b7}  {artist}"), room - tw - 8.0, 20.0, 0.0)).flatten(); let aw = al.as_ref().map_or(0.0, |l| l.width + 8.0);
            let up = -(160.0 * self.edge_off(1));
            let (pw, pht) = (mix(12.0 + 28.0 + 12.0 + tw + aw + 18.0, 450.0), mix(46.0, 134.0));
            let r = sn(rect((w - pw) / 2.0, up, pw, pht)); let x = r.left;
            gfx::fill_corners(rt, r, [0.0, 0.0, ROUND, ROUND], c); gfx::fillet(rt, r.left, r.top, ROUND, -1.0, 1.0, c); gfx::fillet(rt, r.right, r.top, ROUND, 1.0, 1.0, c);
            hits.push((r, Hit::Cover)); // (all of it opens the Music page, as a cover does; the buttons lie over it)
            let cs = mix(28.0, 102.0); let cr = sn(rect(x + mix(12.0, 16.0), r.top + mix(9.0, 16.0), cs, cs));
            let q = part("cover", "#hero-np .np-art", "Album cover", cr, mix(8.0, 14.0)); let rad = q.st.rad(mix(8.0, 14.0));
            let pic = if t == 0.0 { self.big_cover(rt, (cs * k).round() as u32, k) } else { None }.or_else(|| self.cover.clone()); // (still: made at that very size, so it is sharp)
            match &pic { Some(b) => gfx::draw_rounded(rt, b, cr, rad), None => gfx::fill(rt, cr, rad, hex("#ffffff14", 1.0)) }
            q.end(rt);
            let playing = self.song.get("playing").truthy(); let dur = self.song.get("dur").num() as f32;
            let pos = self.seek_pos(((self.song.get("pos").num() + if playing { self.song_at.elapsed().as_secs_f64() } else { 0.0 }) as f32).min(dur), dur);
            let button = |hits: &mut Vec<(D2D_RECT_F, Hit)>, cx: f32, cy: f32, d: f32, icon: &str, hit: Hit, on: f32| {
                let b = sn(rect(cx - d / 2.0, cy - d / 2.0 + fr.lift(hit), d, d)); if on > 0.3 { hits.push((b, hit)); }
                let main = hit == Hit::Toggle;
                if main { gfx::fill(rt, b, d / 2.0, a(acc, on)); } else if hv == Some(hit) { gfx::fill(rt, b, d / 2.0, hex("#ffffff1f", on)); }
                let ink = if main && 0.299 * acc.r + 0.587 * acc.g + 0.114 * acc.b > 0.6 { rgba(0x0b, 0x0b, 0x0d, on) } else { rgba(255, 255, 255, on) }; // (readable on a pale accent)
                gfx::svg(rt, icon, cx - 7.0, (b.top + b.bottom) / 2.0 - 7.0, 14.0, ink);
            };
            let play = if playing { PAUSE } else { PLAY };
            if small > 0.0 {
                let y = r.top + 13.0;
                if let Some(l) = &tl { gfx::text(rt, l, x + 52.0, y, a(gfx::c_text(), small)); }
                if let Some(l) = &al { gfx::text(rt, l, x + 52.0 + tw + 8.0, y, a(soft(), small)); }
                if dur > 0.0 { SEEK_W.with(|s| s.set(pw - 2.0 * ROUND)); gfx::fill(rt, rect(x + ROUND, r.bottom - 2.0, pw - 2.0 * ROUND, 2.0), 1.0, hex("#ffffff1f", small)); gfx::fill(rt, rect(x + ROUND, r.bottom - 2.0, (pw - 2.0 * ROUND) * (pos / dur).clamp(0.0, 1.0), 2.0), 1.0, a(acc, small)); } // (how far the song is, along the pill's foot)
            }
            if big > 0.0 {
                let (lx, lw) = (x + 134.0, pw - 134.0 - 20.0);
                for (g, el, name, font, s, y, lh, col) in [("songtitle", "#hero-np .np-title", "Song title", made(&f.np_title, 600, 17.0), &title, 14.0, 24.0, gfx::c_text()), ("songartist", "#hero-np .np-artist", "Song artist", af.clone(), &artist, 38.0, 20.0, soft())] {
                    let q = part(g, el, name, rect(lx, r.top + y, lw, lh), 0.0);
                    if let Some(l) = q.st.line(&font, s, lw, lh, 0.0) { gfx::text(rt, &l, lx, r.top + y, a(q.st.col(col), big)); } q.end(rt);
                }
                let sy = r.top + 72.0; let q = part("progress", "#hero-np .seek", "Progress bar", rect(lx, sy - 9.0, lw, 18.0), 0.0); if big > 0.3 { hits.push((q.vis, Hit::Seek)); }
                seek_bar(rt, lx, sy, lw, if hv == Some(Hit::Seek) { 7.0 } else { 5.0 }, if dur > 0.0 { pos / dur } else { 0.0 }, a(q.st.col(acc), big)); q.end(rt);
                for (s, right) in [(pos, false), (dur, true)] { if let Some(l) = gfx::line(&f.time, &mmss(s), 100.0, 16.0, 0.0) { gfx::text(rt, &l, if right { lx + lw - l.width } else { lx }, sy + 12.0, a(soft(), big)); } }
                let (cx, cy) = (lx + lw / 2.0, r.top + 112.0);
                button(hits, cx - 36.0, cy, 26.0, PREV, Hit::Prev, big); button(hits, cx, cy, 30.0, play, Hit::Toggle, big); button(hits, cx + 36.0, cy, 26.0, NEXT, Hit::Next, big);
                let mut x = lx + 9.0; for (on, icon, hit) in [(self.has("queue"), QUEUE, Hit::Queue), (self.has("lyrics"), lyrics::MICRO, Hit::Sing)] { if on { button(hits, x, cy, 26.0, icon, hit, big); x += 30.0; } } // (at the left end: the queue and karaoke)
                // the volume, at the right end: the speaker (click: mute) and a short slider
                let (sw, white) = (64.0, |h: Hit| rgba(255, 255, 255, big * if hv == Some(h) { 1.0 } else { 0.7 })); let sx = lx + lw - sw;
                let q = part("volicon", "#hero-np .vol-low", "Speaker (mute)", rect(sx - 26.0, cy - 11.0, 22.0, 22.0), 6.0); if big > 0.3 { hits.push((q.vis, Hit::Mute)); }
                let ink = D2D1_COLOR_F { a: white(Hit::Mute).a, ..q.st.col(white(Hit::Mute)) }; gfx::svg(rt, SPEAKER, sx - 23.0, cy - 8.0, 16.0, ink);
                if self.song.get("muted").truthy() { gfx::svg_stroke(rt, MUTED_X, sx - 23.0, cy - 8.0, 16.0, 2.2, ink); } else { gfx::svg(rt, WAVES, sx - 23.0, cy - 8.0, 16.0, ink); } q.end(rt);
                let q = part("volume", "#hero-np .vol", "Volume slider", rect(sx - 2.0, cy - 10.0, sw + 4.0, 20.0), 0.0); if big > 0.3 { hits.push((q.vis, Hit::Vol)); }
                self.vol_track = { let t = crate::neditor::seen(rt, rect(sx, cy, sw, 1.0)).0; (t.left, t.right - t.left) }; // (where it is seen: dragging it reads the screen)
                let thumb = sx + 5.5 + (sw - 11.0) * self.vol_now();
                gfx::fill(rt, rect(sx, cy - 1.5, sw, 3.0), 1.5, rgba(255, 255, 255, 0.19 * big)); gfx::fill(rt, rect(sx, cy - 1.5, thumb - sx, 3.0), 1.5, a(q.st.col(acc), big)); gfx::circle(rt, thumb, cy, 4.5, hex("#fcfcfc", big)); q.end(rt);
            }
        }

        // ---- the apps, the games and the folder, on the right side (or the left) ----
        let list = |key: &str| self.home.get(key).arr().iter().map(|a| (a.get("id").str().to_string(), a.get("name").str().to_string())).collect::<Vec<_>>();
        let apps = if self.gone("apps") { vec![] } else { list("apps") }; let mut files = if self.off("files") { vec![] } else { list("files") };
        if files.len() > 6 { let n = files.len(); if self.all_files { files.push((String::new(), "Less".into())); } else { files.truncate(5); files.push((String::new(), format!("+{}", n - 5))); } } // (the panel is small: six of them, the last one opens the rest)
        let games = if self.off("games") { vec![] } else { list("games") };
        let folder = if self.off("folders") { String::new() } else { self.home.get("folders").at(0).get("name").str().to_string() };
        let (side, air) = if self.picture() { (match self.s.get("tileSize").str() { "s" => 40.0, "m" => 48.0, _ => 56.0 }, 9.0) } else { (edge_side(&self.s), 6.0) }; // (Edge: always there, so smaller than Picture's; air: round each icon)
        let side = side * if h < 800.0 { 0.84 } else { 1.0 }; // (a small screen: a little smaller, so more of the picture stays)
        let (step, gap) = (side + 2.0 * air, 21.0); // (gap: round the thin line between the apps, the games and the folder)
        let (left, top, foot) = (on_left(), if on_left() { 142.0 } else { 119.0 }, ph - ROUND - 12.0); // (room for it: under the corner's panel and its hollow corner, over the taskbar)
        let most = ((foot - top - 2.0 * gap - 28.0) / step).floor().max(1.0) as usize;
        let cols = lines_of(apps.len(), games.len(), !folder.is_empty() as usize + files.len(), most); if cols.is_empty() { self.apps_w = 0.0; return; }
        let kind = |i: usize| if i < apps.len() { 0 } else if i < apps.len() + games.len() { 1 } else if i < apps.len() + games.len() + !folder.is_empty() as usize { 2 } else { 3 };
        let long = |v: &[usize]| v.len() as f32 * step + v.windows(2).filter(|p| kind(p[0]) != kind(p[1])).count() as f32 * gap;
        let pht = cols.iter().map(|v| long(v)).fold(0.0, f32::max) + 28.0; let pw = cols.len() as f32 * step + 2.0 * air;
        self.apps_w = pw; let out = (pw + 40.0) * self.edge_off(2);
        let r = sn(rect(if left { -out } else { w - pw + out }, ((ph - pht) / 2.0).min(foot - pht).max(top), pw, pht)); let r = if left { D2D_RECT_F { left: r.left.min(0.0), ..r } } else { D2D_RECT_F { right: r.right.max(w), ..r } };
        let q = part("tilebar", "#apps.bar", "App bar", r, ROUND); let c = q.st.bg(c);
        gfx::fill_corners(rt, r, if left { [0.0, ROUND, ROUND, 0.0] } else { [ROUND, 0.0, 0.0, ROUND] }, c);
        let (ex, dx, deep) = if left { (0.0, 1.0, r.right) } else { (w, -1.0, w - r.left) }; if deep > 0.0 { for (y, dy) in [(r.top, -1.0), (r.bottom, 1.0)] { gfx::fillet(rt, ex, y, ROUND.min(deep), dx, dy, c); } }
        let mut tip = None;
        for (n, col) in cols.iter().enumerate() { // (the last column, the apps, at the screen's edge)
            let (x, mut y) = (if left { r.right - air - (n + 1) as f32 * step } else { r.left + air + n as f32 * step }, (r.top + r.bottom - long(col)) / 2.0);
            for (j, &i) in col.iter().enumerate() {
                if j > 0 && kind(col[j - 1]) != kind(i) { gfx::fill(rt, sn(rect(x + step * 0.24, y + gap / 2.0, step * 0.52, 1.0)), 0.0, hex("#ffffff24", 1.0)); y += gap; }
                let (hit, g, el, id, name) = match kind(i) { 0 => (Hit::App(i), "apptile", "#apps", &apps[i].0, &apps[i].1), 1 => { let i = i - apps.len(); (Hit::Game(i), "gametile", "#games", &games[i].0, &games[i].1) } 2 => (Hit::Folder, "folderbtn", "#folders", &folder, &folder),
                    _ => { let i = i - apps.len() - games.len() - !folder.is_empty() as usize; (if files[i].0.is_empty() { Hit::MoreFiles } else { Hit::File(i) }, "apptile", "#files", &files[i].0, &files[i].1) } };
                let el = if hit == Hit::Folder { "#folders .pill".to_string() } else { format!("{el} > [data-id=\"{id}\"]") };
                let (st, tr) = crate::neditor::spot(rt, styles, ed_spots, g, &el, name, rect(x, y, step, step)); let sc = crate::neditor::begin(rt, &st, tr); st.decor_r(rt, tr, 14.0); hits.push((st.vis(tr), hit));
                let lit = fr.ht_of(hit); if lit > 0.0 { gfx::fill(rt, tr, 14.0, hex("#ffffff14", lit)); tip = tip.or((hv == Some(hit)).then(|| (y + step / 2.0, name.clone()))); }
                let ir = sn(rect(x + air, y + air + fr.lift(hit), side, side));
                if hit == Hit::Folder { gfx::svg(rt, FOLDER, ir.left + side * 0.14, ir.top + side * 0.14, side * 0.72, st.col(acc)); }
                else if hit == Hit::MoreFiles { if let Some(l) = gfx::line(&f.g_name, name, step, 20.0, 0.0) { gfx::text(rt, &l, x + (step - l.width) / 2.0, (ir.top + ir.bottom - 20.0) / 2.0, gfx::c_text()); } }
                else if let Some(Some((b, _))) = self.icons.get(id) { if kind(i) == 1 { gfx::draw_rounded(rt, b, ir, 9.0); } else { gfx::draw(rt, b, ir, 1.0); } }
                crate::neditor::end(rt, sc); y += step;
            }
        }
        q.end(rt);
        // the name of the one under the mouse, just beside the panel
        if let (Some((cy, name)), false) = (tip, self.beta("nohovername")) { if let Some(l) = gfx::line(&f.g_name, &name, 400.0, 20.0, 0.0) {
            let b = sn(rect(if left { r.right + 8.0 } else { r.left - l.width - 32.0 }, cy - 15.0, l.width + 24.0, 30.0)); gfx::fill(rt, b, 15.0, c); gfx::text(rt, &l, b.left + 12.0, b.top + 5.0, gfx::c_text()); } }
    }
}
impl Home {
    // layout Picture at rest: the time, the date and the song in the bottom left corner, on a soft shade so they read on a bright picture
    fn small_words(&mut self, rt: &ID2D1RenderTarget, f: &Fonts, ph: f32, styles: &J, on: f32) {
        self.corner.clear();
        if on <= 0.0 || self.off("corner") { return; }
        let made = |f: &Font, weight: i32, size: f32| crate::neditor::made(&f.family, weight, size).unwrap_or_else(|| f.clone());
        let now = local_time(); let (title, artist) = (self.song.get("title").str(), self.song.get("artist").str());
        let song = if self.off("music") || title.is_empty() { String::new() } else if artist.is_empty() { title.to_string() } else { format!("{title}  \u{b7}  {artist}") };
        let lines = [("songtitle", "#hero-np .np-title", song, made(&f.body, 500, 14.0), 22.0, gfx::c_text()), ("bigdate", "#date", date_text(&now), made(&f.body, 500, 14.0), 22.0, soft()), ("bigclock", "#clock", clock_text(&now, self.s.get("clock24").truthy()), made(&f.clock, 600, 40.0), 50.0, gfx::c_text())];
        if lines.iter().all(|l| l.2.is_empty() || crate::neditor::Sty::of(styles, l.0, l.1).hidden()) { return; } // (no words: no shade either)
        gfx::radial(rt, rect(0.0, ph - 260.0, 620.0, 260.0), 90.0, ph - 40.0, 520.0, 220.0, rgba(0, 0, 0, 0.5 * on), 1.0);
        let (mut y, mut seen) = (ph - 26.0, vec![]);
        for (g, el, t, font, lh, col) in lines {
            let st = crate::neditor::Sty::of(styles, g, el); if t.is_empty() || st.hidden() { continue; }
            y -= st.lh(&font, lh); if let Some(l) = st.line(&font, &t, 460.0, lh, 0.0) { seen.push((rect(20.0, y, l.width + 20.0, st.lh(&font, lh)), if g == "songtitle" { "music" } else { "clock" })); gfx::text(rt, &l, 30.0, y + 1.0, rgba(0, 0, 0, 0.55 * on)); gfx::text(rt, &l, 30.0, y, a(st.col(col), on)); }
        }
        self.corner = seen;
    }
}
// the two layouts whose parts are panels on the screen's edges (also asked by the search and the taskbar)
pub(super) fn edge_side(s: &J) -> f32 { match s.get("tileSize").str() { "s" => 28.0, "m" => 34.0, _ => 42.0 } } // layout Edge: its app icons
fn on_left() -> bool { crate::edge() == 3 } // (a taskbar on the right has that side: the apps go to the other)
pub fn panels(s: &J) -> bool { matches!(s.get("layout").str(), "edge" | "picture") }
// how much of the dots' room beside the power button is open, from how far down they are (0..1): a little ahead of them, so they never stand outside the panel
pub(super) fn dots_room(nav: f32) -> f32 { nav * (2.0 - nav) }
// ...and their pages with words right on the picture darken it: the taskbar has to as well, or a clear one shows as a lighter strip
// (by your own layout, not Shuffle favourites' pick of the moment: Settings and the other pages got twice as bright or dark at each pick)
pub fn dims(s: &J, page: &str) -> bool { let own = s.get("layoutOwn"); matches!(if own.is_str() { own } else { s.get("layout") }.str(), "edge" | "picture") && !matches!(page, "" | "home" | "media") }
// the panels' colour: the background colour, dimmed until white words show on it, as the taskbar's own colour is (nbar.rs)
pub fn panel_col(s: &J) -> D2D1_COLOR_F { let b = s.get("bg").str(); if b.len() < 7 { return hex("#0c0c0f", 1.0); } hex(&format!("#{}", gfx::readable(&b[1..7])), 1.0) }

#[cfg(test)]
mod tests {
    use super::{dims, dots_room, lines_of, J};
    #[test]
    fn shuffle_keeps_the_pages_as_bright() {
        let d = |s: &str, page: &str| dims(&J::parse(s), page);
        assert!(d(r#"{"layout":"edge"}"#, "custom") && !d(r#"{"layout":"edge"}"#, "home") && !d(r#"{"layout":"stage"}"#, "custom"));
        assert!(d(r#"{"layout":"stage","layoutOwn":"edge"}"#, "custom") && !d(r#"{"layout":"picture","layoutOwn":"stage"}"#, "custom"));
    }
    #[test]
    fn the_panel_opens_ahead_of_the_dots() {
        assert_eq!((dots_room(0.0), dots_room(1.0)), (0.0, 1.0));
        for i in 1..100 { let n = i as f32 / 100.0; assert!(dots_room(n) > n && dots_room(n) < 1.0); }
    }
    #[test]
    fn tiles_fit_the_bottom_panel() {
        assert!(lines_of(0, 0, 0, 10).is_empty());
        assert_eq!(lines_of(3, 2, 1, 10), [vec![0, 1, 2, 3, 4, 5]]);
        assert_eq!(lines_of(4, 2, 1, 5), [vec![4, 5], vec![0, 1, 2, 3, 6]]); // (the games over the apps, the folder at the apps' end)
        assert_eq!(lines_of(5, 0, 0, 2), [vec![0, 1], vec![2, 3], vec![4]]);
        for most in 0..9 { let mut all: Vec<usize> = lines_of(6, 4, 1, most).concat(); all.sort(); assert_eq!(all, (0..11).collect::<Vec<_>>()); } // (none is lost)
    }
}
