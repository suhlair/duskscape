// ---- the playing song's words on Home ----
// Layout "Focus": the cover alone in the middle, and while someone sings, the words instead, each popping in as it is sung. Karaoke (the microphone by the
// music buttons, any layout; extra "lyrics"): the whole song's lines beside the cover, the words filling in; a click on a line goes there.
// The words and their times come from the hub (hub\lyrics.rs). Here too: the cover's glitch on a big beat (look switch "glitch").
use super::*;
use crate::hub::util::alone;
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::*;

pub(super) const MICRO: &str = "M12 3a3.500 3.500 0 0 0-3.500 3.500v5a3.500 3.500 0 0 0 7 0v-5A3.500 3.500 0 0 0 12 3zM5 11.500a7 7 0 0 0 6 6.900V22h2v-3.600a7 7 0 0 0 6-6.900h-2a5 5 0 0 1-10 0z";
pub struct Said { t: f32, e: f32, words: Vec<(f32, f32, String, bool)> } // one line: from, to, and its words' from and to, and whether a space follows
struct Row { line: usize, words: std::ops::Range<usize>, xs: Vec<f32>, w: f32, y: f32 } // a line cut to the width: which words, where each starts, and how far down it is
#[derive(Default)]
pub struct Lyrics { pub(super) key: String, lines: Vec<Said>, asked: bool, late: Option<Instant>, tries: u8, rows: Vec<Row>, rows_for: (u32, u32, u32), pub sing: bool, pub(super) quiet: bool, on: bool, with: bool, up: f32, dur: f64, pub(super) again: u8 } // (quiet: "No lyrics" hidden for this song; dur: the song's length when they were asked for; again: how often it changed since)
#[derive(Default)]
pub struct Glitch { hit: f32, bars: crate::nrings::Bars, at: Option<Instant>, tick: u32, pub(super) pics: std::cell::RefCell<Option<(String, [ID2D1Bitmap; 3])>> }

// which line is on at `p`: the last one started (None: before the first)
fn line_at(l: &[Said], p: f32) -> Option<usize> { l.partition_point(|x| x.t <= p).checked_sub(1) }
// someone sings at `p`, or is about to within half a second, or it is only a short breath between two lines
fn sung(l: &[Said], p: f32) -> bool {
    let i = line_at(l, p); let next = l.get(i.map_or(0, |i| i + 1)).map_or(f32::MAX, |n| n.t);
    next - p < 0.5 || i.is_some_and(|i| p < l[i].e + 1.2 || next - l[i].e < 5.0)
}
fn read(j: &J) -> Vec<Said> {
    let lines = j.get("lines").arr();
    let tells = lines.iter().flat_map(|l| l.at(2).arr()).any(|x| { let s = x.at(1).str(); s.trim() != s || s.contains(alone) }); // (a song with no space anywhere: its words are whole words)
    lines.iter().map(|l| { let (t, e, w) = (l.at(0).num() as f32, l.at(1).num() as f32, l.at(2).arr()); let mut words = vec![];
        for (i, x) in w.iter().enumerate() {
            let (s, to, text) = (x.at(0).num() as f32, w.get(i + 1).map_or(e, |n| n.at(0).num() as f32), x.at(1).str());
            let space = !tells || text.ends_with(char::is_whitespace) || w.get(i + 1).is_none_or(|n| n.at(1).str().starts_with(char::is_whitespace));
            let cut = pieces(text.trim()); let n = cut.len(); let at = |k: usize| if k == n { to } else { s + (to - s) * k as f32 / n as f32 }; // (its time shared over its pieces)
            for (k, p) in cut.into_iter().enumerate() { words.push((at(k), at(k + 1), p, k + 1 == n && space)); }
        }
        Said { t, e, words } }).collect()
}
// where Chinese or Japanese may be cut: before a letter, or before a bracket that opens
fn opens(c: char) -> bool { matches!(c, '\u{3008}' | '\u{300a}' | '\u{300c}' | '\u{300e}' | '\u{3010}' | '\u{3014}' | '\u{ff08}') }
fn apart(c: char) -> bool { alone(c) || opens(c) }
// a word cut there (it is written without spaces, a whole line was one word); any other word stays whole
fn pieces(s: &str) -> Vec<String> {
    let (mut out, mut was) = (vec![String::new()], None);
    for c in s.chars() { if apart(c) && was.is_some_and(|w| !opens(w)) { out.push(String::new()); } if let Some(p) = out.last_mut() { p.push(c); } was = Some(c); }
    out
}
// Arabic or Hebrew, by its first letter (None: it has no letter)
fn rtl(s: &str) -> Option<bool> { s.chars().find(|c| c.is_alphabetic()).map(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')) }
// a row of an Arabic or Hebrew line, `w` wide: its words from the right to the left; English words in it keep their own order
fn turned(words: &[(f32, f32, String, bool)], wide: &[f32], mut xs: Vec<f32>, w: f32) -> Vec<f32> {
    let mut i = 0;
    while i < xs.len() {
        let mut n = i + 1; if rtl(&words[i].2) == Some(false) { while n < xs.len() && rtl(&words[n].2) != Some(true) { n += 1; } }
        let (from, to) = (xs[i], xs[n - 1] + wide[n - 1]); for x in &mut xs[i..n] { *x += w - to - from; } i = n;
    }
    xs
}
fn a(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { a: c.a * a, ..c } }

impl Home {
    pub(super) fn focus(&self) -> bool { self.s.get("layout").str() == "focus" }
    pub(super) fn sings(&self) -> bool { self.page == "home" && (self.focus() || self.ly.sing && self.has("lyrics")) } // this view instead of Home's own page
    fn song_key(&self) -> String { format!("{}\n{}", self.song.get("title").str(), self.song.get("artist").str()) }
    fn sung_at(&self) -> f32 { (self.song.get("pos").num() + if self.song.get("playing").truthy() { self.song_at.elapsed().as_secs_f64() } else { 0.0 }) as f32 }
    pub(super) fn toggle_sing(&mut self) {
        if !self.has("lyrics") { return self.show_menu(Menu::Song, vec![("The words come from LRCLIB, a free lyrics site.".into(), String::new()), ("It is sent the song's name and artist.".into(), String::new()), ("@mic Turn on lyrics".into(), "sing:on".into())]); } // (it goes online: only once chosen)
        self.ly.sing = !self.ly.sing; self.ly.rows.clear(); self.fade.ask(0.35); self.window.request_redraw(); }
    // "Turn on lyrics" under the microphone: the extra, and karaoke at once
    pub(super) fn sing_on(&mut self) {
        let mut l = self.s.get("extras").arr().to_vec(); if !self.has("lyrics") { l.push(J::s("lyrics")); } let l = J::Arr(l);
        self.s = self.s.clone().set("extras", l.clone()); self.run_search(vec![crate::npages::save(&[("extras", l)])]); self.ly.sing = false; self.toggle_sing();
    }
    // the hub's answer; empty: LRCLIB could not be asked
    pub(super) fn lyrics_in(&mut self, body: &[u8]) {
        if self.ly.late.is_some() { return; } // (about to be asked again: this is the answer from before that)
        let j = J::parse(&String::from_utf8_lossy(body));
        if body.is_empty() || !j.is_obj() { self.ly.late = (self.ly.tries < 3).then(|| Instant::now() + Duration::from_secs(8)); self.ly.tries += 1; if self.ly.tries > 3 { self.ly.asked = false; self.window.request_redraw(); } return; }
        if j.get("key").str() != self.song_key() { self.ly.late = Some(Instant::now() + Duration::from_secs(1)); return; } // (another song by now: asked again)
        self.ly.lines = read(&j); self.ly.asked = false; self.ly.rows.clear(); self.window.request_redraw();
    }
    // from tick: the words asked for when their song starts, the glitch's ear, and the next frame while words move
    pub(super) fn lyrics_tick(&mut self) {
        if self.sings() && !self.behind {
            let key = self.song_key();
            let (with, other) = (self.has("lyrics"), self.other_length()); if key != self.ly.key || with != self.ly.with || other { let again = if key == self.ly.key { self.ly.again + other as u8 } else { 0 };
                self.ly = Lyrics { late: Some(Instant::now() + Duration::from_millis(400)), key, sing: self.ly.sing, with, asked: with && self.song.get("title").truthy(), dur: self.song.get("dur").num(), again, ..Default::default() }; } // (a moment later: skipping through songs asks for none of them)
            if self.ly.asked && self.ly.late.is_some_and(|t| Instant::now() >= t) { self.ly.late = None; self.ask(&format!("lyrics:{}:{}", self.ly.again, self.ly.key), "/lyrics".into()); }
            let on = self.words_move(); if on != self.ly.on || on && self.drawn_at.elapsed() >= word_frame() { self.ly.on = on; self.window.request_redraw(); }
        }
        if !self.glitches() { if self.gl.at.is_some() { self.gl = Glitch::default(); } return; }
        if self.gl.at.is_some_and(|t| t.elapsed() < HEAR) { return; }
        let dt = self.gl.at.map_or(0.03, |t| t.elapsed().as_secs_f32().min(0.2)); self.gl.at = Some(Instant::now()); crate::nwall::listen();
        self.gl.bars.step(&crate::media::levels(64, false), dt); let was = self.gl.hit;
        self.gl.hit = if self.gl.bars.jump > 0.55 { self.gl.bars.jump } else { let h = was * (-dt * 7.0).exp(); if h < 0.06 { 0.0 } else { h } }; // (only the big ones: each beside the biggest of the last ten seconds)
        if self.gl.hit > 0.0 || was > 0.0 { self.gl.tick = self.gl.tick.wrapping_add(1); self.window.request_redraw(); }
    }
    // Windows can still give the song before's length just after a skip, and the words are picked by length: another one now, they are looked up again (3 times at most: a live stream's length keeps growing)
    fn other_length(&self) -> bool { let dur = self.song.get("dur").num(); dur > 0.0 && (dur - self.ly.dur).abs() > 3.0 && self.ly.again < 3 }
    pub fn words_move(&self) -> bool { self.sings() && !self.behind && self.song.get("playing").truthy() && { let p = self.sung_at(); sung(&self.ly.lines, p) } }
    fn glitches(&self) -> bool { self.beta("glitch") && self.page == "home" && self.song.get("playing").truthy() && !self.behind && !self.resting && crate::anim::on() && !self.beta("vinyl") && !self.beta("visualizer") && !gfx::neon_style(&self.s) && !self.edgy() && (self.focus() || !self.off("music")) }
    // when tick should look again (next_wake)
    pub(super) fn lyrics_wake(&self) -> Option<Instant> {
        let now = Instant::now(); if self.behind { return None; }
        let words = self.sings().then(|| if self.song_key() != self.ly.key || self.other_length() { Some(now + Duration::from_millis(50)) } else if self.words_move() { Some((self.drawn_at + word_frame()).max(now + Duration::from_millis(1))) }
            else if self.song.get("playing").truthy() { let p = self.sung_at(); self.ly.lines.iter().find(|l| l.t - 0.5 > p).map(|l| now + Duration::from_secs_f32((l.t - 0.5 - p).max(0.001))) } else { None }).flatten();
        let asked = self.ly.late.filter(|_| self.sings() && self.ly.asked);
        [words, asked, self.gl.at.filter(|_| self.glitches()).map(|t| t + HEAR)].into_iter().flatten().min()
    }
    // the cover on a big beat: its red and its blue-green pulled apart, and strips of it thrown sideways. false: nothing now, draw it as it is
    pub(super) fn glitch_cover(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F) -> bool {
        let frozen = std::env::var("DUSKSCAPE_BARS_SAMPLE").ok().and_then(|v| v.parse().ok()).filter(|_| self.beta("glitch"));
        let hit: f32 = frozen.unwrap_or(self.gl.hit); if hit <= 0.0 || self.cover_raw.is_empty() { return false; }
        if self.gl.pics.borrow().as_ref().is_none_or(|p| p.0 != self.cover_v) {
            let made = gfx::decode_cover(&self.cover_raw, 420, 420).and_then(|p| { // (smaller than the cover: it is only there for a tenth of a second)
                let of = |f: fn(&[u8]) -> [u8; 3]| gfx::bitmap(rt, &gfx::Px { w: p.w, h: p.h, px: p.px.chunks_exact(4).flat_map(|c| { let [b, g, r] = f(c); [b, g, r, 255] }).collect() }, 1.0);
                Some([of(|c| [0, 0, c[2]])?, of(|c| [c[0], c[1], 0])?, of(|c| { let up = |v: u8| (v as u16 * 3 / 2).min(255) as u8; [up(c[2]), up(c[0]), up(c[1])] })?]) }); // (red alone, the rest alone, and its colours moved round)
            *self.gl.pics.borrow_mut() = made.map(|m| (self.cover_v.clone(), m));
        }
        let pics = self.gl.pics.borrow(); let (Some((_, p)), Ok(dc)) = (pics.as_ref(), rt.cast::<ID2D1DeviceContext>()) else { return false };
        let (w, h) = (r.right - r.left, r.bottom - r.top); let (sw, sh) = { let s = unsafe { p[0].GetSize() }; (s.width, s.height) };
        let moved = |dx: f32| rect(r.left + dx, r.top, w, h); let d = w * 0.022 * hit;
        gfx::fill(rt, r, 0.0, rgba(0, 0, 0, 1.0));
        unsafe { dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_ADD); } gfx::draw(rt, &p[0], moved(-d), 1.0); gfx::draw(rt, &p[1], moved(d), 1.0); unsafe { dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER); }
        let rnd = |n: u32| { let x = (n.wrapping_mul(2_654_435_761) ^ 0x9e37) as f32 * 0.000_001_37; let v = (x.sin() * 43758.547).abs(); v - v.floor() };
        let seed = (self.gl.tick / 2).wrapping_mul(97) + 11; // (new strips every other look, about 15 times a second)
        for i in 0..(3.0 + 7.0 * hit) as u32 {
            let n = seed + i * 13; let (y, tall) = (rnd(n) * 0.94, 0.012 + 0.10 * rnd(n + 1) * rnd(n + 2)); let tall = tall.min(1.0 - y);
            let half = rnd(n + 3) < 0.35; let (x, wide) = if half { (rnd(n + 4) * 0.55, 0.2 + 0.25 * rnd(n + 5)) } else { (0.0, 1.0) };
            let dx = (rnd(n + 6) - 0.5) * 0.34 * w * hit; let pic = if rnd(n + 7) < 0.55 { &p[2] } else if rnd(n + 8) < 0.5 { &p[0] } else { &p[1] };
            gfx::draw_part(rt, pic, rect(x * sw, y * sh, wide * sw, tall * sh), rect(r.left + x * w + dx, r.top + y * h, wide * w, tall * h), 1.0);
        }
        true
    }
    // the song's lines cut into rows no wider than `room`, at this size
    fn cut_rows(&mut self, f: &Font, room: f32, lh: f32, gap: f32) {
        let is = (f.id as u32, room.to_bits(), lh.to_bits()); if self.ly.rows_for == is && !self.ly.rows.is_empty() { return; }
        self.ly.rows_for = is; self.ly.rows.clear(); let space = f.size * 0.27; let mut y = 0.0;
        for (n, l) in self.ly.lines.iter().enumerate() {
            let (mut from, mut x, mut brk): (usize, f32, usize) = (0, 0.0, 0); let mut xs: Vec<f32> = vec![]; // (brk: the last place this row may be cut: after a space, or at a Chinese or Japanese letter)
            let after = |i: usize| if l.words[i].3 { space } else { 0.0 }; let right = l.words.iter().find_map(|w| rtl(&w.2)) == Some(true);
            let wide: Vec<f32> = l.words.iter().map(|w| gfx::line(f, &w.2, 4000.0, lh, 0.0).map_or(0.0, |l| l.width)).collect();
            let placed = |r: std::ops::Range<usize>, xs: Vec<f32>, w: f32| if right { turned(&l.words[r.clone()], &wide[r], xs, w) } else { xs };
            let all = wide.iter().sum::<f32>() + space * l.words.iter().filter(|w| w.3).count() as f32; let room = if gap == 0.0 && all > room { (all / (all / room).ceil() * 1.12).min(room) } else { room }; // (words in the middle: rows about as long as each other, never one word alone)
            for (i, &ww) in wide.iter().enumerate() {
                if i > from && (l.words[i - 1].3 || l.words[i].2.starts_with(apart)) { brk = i; }
                if x > 0.0 && x + ww > room {
                    let cut = if brk > from { brk } else { i }; let rest = xs.split_off(cut - from); let end = rest.first().copied().unwrap_or(x); let w = end - after(cut - 1); // (what began after the cut moves down with this word)
                    self.ly.rows.push(Row { line: n, words: from..cut, xs: placed(from..cut, xs, w), w, y }); y += lh; from = cut; x -= end; xs = rest.into_iter().map(|v| v - end).collect();
                }
                xs.push(x); x += ww + after(i);
            }
            let w = x - space; self.ly.rows.push(Row { line: n, words: from..l.words.len(), xs: placed(from..l.words.len(), xs, w), w, y }); y += lh + gap;
        }
    }

    pub(super) fn draw_lyrics(&mut self, fr: &Frame, hits: &mut Vec<(D2D_RECT_F, Hit)>) {
        let Frame { rt, f, acc, w, h, k, hv, styles, ed_spots, .. } = *fr;
        let (neon, sn) = (gfx::neon_style(&self.s), |r: D2D_RECT_F| gfx::snap(r, k)); let acc = if neon { gfx::bright(&self.s) } else { acc };
        let part = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32| crate::neditor::part(rt, styles, ed_spots, group, el, name, r, rad);
        fr.page_in(true);
        self.hd.max = 0.0; self.hd.at = 0.0; // (nothing here scrolls)
        let (none, ph, top) = (!self.song.get("title").truthy(), h - self.bottom_pad, 68.0);
        let z = ((ph - top) / 980.0).min(w / 1500.0).clamp(0.55, 1.5); // (1 on a 1920x1080 screen)
        let karaoke = self.ly.sing && self.has("lyrics"); let p = self.sung_at();
        let show = crate::anim::to("lyric.show", if !karaoke && !none && sung(&self.ly.lines, p) { 1.0 } else { 0.0 }, 0.45); // the cover, or the words
        let made = |f: &Font, weight: i32, size: f32| crate::neditor::made(&f.family, weight, size).unwrap_or_else(|| f.clone());
        let text = |group: &'static str, el: &str, name: &str, font: &Font, s: &str, cx: f32, y: f32, room: f32, lh: f32, c: D2D1_COLOR_F| { // (one line in the middle of `cx`)
            if let Some(l) = gfx::line(font, s, room, lh, 0.0) { let x = cx - l.width / 2.0; let q = part(group, el, name, rect(x, y, l.width, lh), 0.0); if let Some(l) = q.st.line(font, s, room, lh, 0.0) { gfx::text(rt, &l, cx - l.width / 2.0, y, q.st.col(c)); } q.end(rt); } };
        // the clock small, the date over it
        let now = local_time();
        let clock = |cx: f32, y: f32| { text("bigdate", "#date", "Date", &made(&f.body, 500, 17.0 * z), &date_text(&now), cx, y, w, 24.0 * z, soft()); text("bigclock", "#clock", "Clock", &made(&f.clock, 600, 62.0 * z), &clock_text(&now, self.s.get("clock24").truthy()), cx, y + 24.0 * z, w, 74.0 * z, gfx::c_text()); };
        // karaoke: the cover's side at the left; else everything in the middle
        let (cx, bh) = (if karaoke { w * 0.27 } else { w / 2.0 }, 156.0 * z); // (bh: the song's name, the time bar and the buttons)
        let (cy0, cov) = if karaoke { let c = (ph * 0.42).min(w * 0.32); (top + ((ph - top - c - 98.0 * z - 26.0 * z - 24.0 * z - bh) / 2.0).max(0.0), c) } else { (top + 14.0 * z, (ph - top - 14.0 * z - 98.0 * z - 40.0 * z - bh - 34.0 * z).min(w * 0.6)) };
        clock(cx, cy0);
        let cy = cy0 + 98.0 * z + if karaoke { 26.0 } else { 20.0 } * z;
        let by = if karaoke { cy + cov + 24.0 * z } else { ph - bh - 18.0 * z };
        if show < 1.0 && cov > 40.0 {
            let g = cov * 0.03 * crate::anim::enter("cover.in", 0.5, 1.0).1 + cov * 0.05 * show; let r = sn(rect(cx - cov / 2.0 + g, cy + g, cov - 2.0 * g, cov - 2.0 * g));
            let q = part("cover", "#hero-np .np-art", "Album cover", r, CR);
            if show < 0.5 { hits.push((q.vis, Hit::Cover)); self.rings_at((q.vis.left + q.vis.right) / 2.0, (q.vis.top + q.vis.bottom) / 2.0, q.vis.right - q.vis.left, w, h, false); }
            if show < 0.5 && !q.st.hidden() && !(self.editor.on && self.editor.other) { self.light_at(q.vis, q.st.rad(CR), w, h); } let pic = (cov * k).round() as u32; let b = if none { None } else { self.big_cover(rt, pic, k) };
            let paint = || { if show > 0.0 || !self.glitch_cover(rt, r) { gfx::fill(rt, r, q.st.rad(CR), hex("#1c1c21", 1.0)); if let Some(b) = &b { gfx::draw_rounded(rt, b, r, q.st.rad(CR)); } } };
            if show > 0.0 { gfx::layer(rt, rect(r.left - 2.0, r.top - 2.0, r.right - r.left + 4.0, r.bottom - r.top + 4.0), 1.0 - show, paint); } else { paint(); }
            q.end(rt);
        }
        // the song's name, the time and the buttons: faint while the words show, until the mouse comes near
        let block = rect(cx - 260.0 * z, by, 520.0 * z, bh);
        let near = self.mouse.is_some_and(|(x, y)| x > block.left - 40.0 && x < block.right + 40.0 && y > block.top - 30.0);
        let on = crate::anim::to("lyric.ctl", if show > 0.5 && !near { 0.28 } else { 1.0 }, 0.3);
        let title = if none { "Nothing playing" } else { self.song.get("title").str() }; let artist = if none { "Start some music and it shows up here" } else { self.song.get("artist").str() };
        text("songtitle", "#hero-np .np-title", "Song title", &made(&f.np_title, 600, 22.0 * z), title, cx, by, 520.0 * z, 30.0 * z, a(gfx::c_text(), on));
        text("songartist", "#hero-np .np-artist", "Song artist", &made(&f.np_artist, 400, 15.0 * z), artist, cx, by + 31.0 * z, 520.0 * z, 22.0 * z, a(soft(), on));
        let dur = if none { 0.0 } else { self.song.get("dur").num() as f32 }; let pos = if none { 0.0 } else { self.seek_pos(p.min(dur), dur) };
        let (bw, sy) = (360.0 * z, by + 72.0 * z); let bx = cx - bw / 2.0;
        { let q = part("progress", "#hero-np .seek", "Progress bar", rect(bx, sy - 11.5, bw, 23.0), 0.0); hits.push((q.vis, Hit::Seek));
          gfx::layer(rt, rect(bx - 10.0, sy - 12.0, bw + 20.0, 24.0), on, || seek_bar(rt, bx, sy, bw, if hv == Some(Hit::Seek) { 7.0 } else { 5.0 }, if dur > 0.0 { pos / dur } else { 0.0 }, q.st.col(acc))); q.end(rt); }
        let tf = made(&f.time, f.time.weight, 13.0 * z); for (t, right) in [(pos, false), (dur, true)] { if let Some(l) = gfx::line(&tf, &mmss(t), 100.0, 18.0 * z, 0.0) { gfx::text(rt, &l, if right { bx + bw + 12.0 } else { bx - 12.0 - l.width }, sy - 9.0 * z, a(soft(), on)); } }
        let mid = by + 118.0 * z; let playing = !none && self.song.get("playing").truthy();
        let mut btns = vec![(cx - 58.0 * z, 40.0 * z, PREV, Hit::Prev), (cx, 52.0 * z, if playing { PAUSE } else { PLAY }, Hit::Toggle), (cx + 58.0 * z, 40.0 * z, NEXT, Hit::Next)];
        btns.push((cx + 112.0 * z, 34.0 * z, MICRO, Hit::Sing));
        for (x, d, icon, hit) in btns {
            let r = sn(rect(x - d / 2.0, mid - d / 2.0 + fr.lift(hit), d, d)); hits.push((r, hit)); let over = hv == Some(hit);
            if hit == Hit::Toggle { gfx::fill(rt, r, d / 2.0, a(acc, on)); } else if hit != Hit::Sing || over { gfx::fill(rt, r, d / 2.0, a(hex(if over { "#ffffff26" } else { "#ffffff14" }, 1.0), on)); }
            let is = if hit == Hit::Sing { 20.0 } else { 18.0 } * z; gfx::svg(rt, icon, x - is / 2.0, (r.top + r.bottom - is) / 2.0, is, if hit == Hit::Sing && karaoke { a(acc, on) } else { rgba(255, 255, 255, on * if hit == Hit::Sing && !over { 0.7 } else { 1.0 }) });
        }
        // ---- the words ----
        let white = gfx::c_text();
        if karaoke {
            let (x0, room, y0, y1) = (w * 0.5, w * 0.5 - 90.0 * z, top + 8.0, ph - 12.0);
            let never = self.beta("nonowords"); if self.ly.lines.is_empty() && (none || never || self.ly.quiet && !self.ly.asked) { fr.shift(0.0, 0.0); return; } // (nothing to say)
            gfx::shade_right(rt, rect(x0 - 170.0 * z, 0.0, w - x0 + 170.0 * z, h), rgba(0, 0, 0, 0.66), 0.22); // (the words stay readable on any picture)
            if self.ly.lines.is_empty() {
                let s = if self.ly.asked { "Looking for the words\u{2026}" } else { "No lyrics for this song" };
                if let Some(l) = gfx::line(&made(&f.body, 600, 28.0 * z), s, room, 40.0 * z, 0.0) { gfx::text(rt, &l, x0, (y0 + y1) / 2.0 - 20.0 * z, a(white, 0.6));
                    if !self.ly.asked { let d = 32.0 * z; let b = sn(rect(x0 + l.width + 12.0 * z, (y0 + y1) / 2.0 - d / 2.0 + 2.0 * z, d, d)); hits.push((b, Hit::NoWords)); let over = hv == Some(Hit::NoWords); // (its x: hide it)
                        if over { gfx::fill(rt, b, d / 2.0, hex("#ffffff26", 1.0)); } gfx::svg_stroke(rt, "M6 6l12 12M18 6 6 18", b.left + 7.0 * z, b.top + 7.0 * z, 18.0 * z, 2.0, a(white, if over { 1.0 } else { 0.6 })); } } fr.shift(0.0, 0.0); return;
            }
            let font = made(&f.body, 700, 38.0 * z); let lh = 48.0 * z; self.cut_rows(&font, room, lh, 22.0 * z);
            let cur = line_at(&self.ly.lines, p); let first = self.ly.rows.iter().find(|r| r.line == cur.unwrap_or(0)).map_or(0.0, |r| r.y);
            let up = crate::anim::slide(("lyric.at", &self.ly.key), first, 0.45); let base = y0 + (y1 - y0) * 0.36 - up;
            self.wheeled |= up != self.ly.up && !self.search.open && !self.editor.on && !self.seek_drag && self.vol_drag.is_none(); self.ly.up = up; // (the lines slide under a still mouse; a slider being dragged keeps the hover)
            unsafe { rt.PushAxisAlignedClip(&rect(x0 - 24.0, y0, room + 48.0, y1 - y0), D2D1_ANTIALIAS_MODE_ALIASED); }
            for r in &self.ly.rows {
                let y = base + r.y; if y + lh < y0 || y > y1 { continue; }
                let edge = ((y - y0) / 90.0).clamp(0.0, 1.0).min(((y1 - y - lh) / 160.0).clamp(0.0, 1.0)); // (fading out towards both ends)
                let area = rect(x0 - 14.0, y - 4.0, r.w + 28.0, lh + 8.0); let over = hv == Some(Hit::Lyric(r.line)); if edge > 0.2 { hits.push((D2D_RECT_F { top: area.top.max(y0), bottom: area.bottom.min(y1), ..area }, Hit::Lyric(r.line))); }
                let live = cur == Some(r.line); let past = cur.is_some_and(|c| r.line < c);
                let dim = edge * if over { 0.85 } else if live { 0.55 } else if past { 0.4 } else { 0.55 };
                for (i, x) in r.words.clone().zip(&r.xs) {
                    let (s, e, word, _) = &self.ly.lines[r.line].words[i]; let Some(l) = gfx::line(&font, word, 4000.0, lh, 0.0) else { continue };
                    let done = if live { ((p - s) / (e - s).clamp(0.08, 0.9)).clamp(0.0, 1.0) } else { 0.0 }; // (how much of the word is sung)
                    if done < 1.0 { gfx::text(rt, &l, x0 + x, y, a(white, dim)); }
                    if done > 0.0 && done < 1.0 { let part = (l.width + 4.0) * done; let left = x0 + x - 2.0 + if rtl(word) == Some(true) { l.width + 4.0 - part } else { 0.0 }; // (Arabic and Hebrew fill from the right)
                        unsafe { rt.PushAxisAlignedClip(&rect(left, y - 4.0, part, lh + 8.0), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); } }
                    if done > 0.0 { gfx::text(rt, &l, x0 + x, y, a(white, edge)); if done < 1.0 { unsafe { rt.PopAxisAlignedClip(); } } }
                }
            }
            unsafe { rt.PopAxisAlignedClip(); }
        } else if show > 0.0 && !self.ly.lines.is_empty() {
            let font = made(&f.body, 700, 76.0 * z); let lh = 96.0 * z; self.cut_rows(&font, (w * 0.72).min(1300.0 * z), lh, 0.0);
            // (the row whose words are being sung, the one before it faint over it; nothing is shown before it is sung)
            let at = self.ly.rows.iter().rposition(|r| r.words.clone().next().is_some_and(|i| self.ly.lines[r.line].words[i].0 <= p)).unwrap_or(0);
            let go = crate::anim::slide(("lyric.row", &self.ly.key), at as f32, 0.3); let my = (cy + by) / 2.0 - lh * 0.35;
            for n in at.saturating_sub(2)..=at {
                let Some(r) = self.ly.rows.get(n) else { continue };
                if self.ly.lines.get(r.line + 1).is_some_and(|x| x.t - self.ly.lines[r.line].e >= 5.0 && x.t - p < 0.5) { continue; } // (the line from before a long break: gone by now, it does not come back with the next one)
                let back = go - n as f32; // (0: the one sung, 1: the one before)
                let fade = show * if back <= 1.0 { 1.0 - 0.66 * back.max(0.0) } else { 0.34 * (2.0 - back).max(0.0) }; if fade <= 0.01 { continue; }
                let (x0, y) = ((w - r.w) / 2.0, my - back * lh);
                for (i, x) in r.words.clone().zip(&r.xs) {
                    let t = p - self.ly.lines[r.line].words[i].0; if t < 0.0 { continue; } let q = if crate::anim::mode() == crate::anim::Mode::Off { 1.0 } else { crate::nbar::ease((t / 0.24).min(1.0)) }; // (each word comes up into its place as it is sung)
                    if let Some(l) = gfx::line(&font, &self.ly.lines[r.line].words[i].2, 4000.0, lh, 0.0) { pop(rt, &l, x0 + x, y, lh, 1.0 - q, z, a(white, fade * q)); }
                }
            }
        }
        fr.shift(0.0, 0.0);
    }
    // the cover at this view's own size (kept until the song or the size changes)
    pub(super) fn big_cover(&self, rt: &ID2D1RenderTarget, n: u32, k: f32) -> Option<ID2D1Bitmap> {
        if self.cover_raw.is_empty() || n == 0 { return None; }
        if let Some((v, m, b)) = &*self.label.borrow() { if *v == self.cover_v && *m == n { return Some(b.clone()); } }
        let b = gfx::decode_cover(&self.cover_raw, n, n).and_then(|p| gfx::bitmap(rt, &p, k))?; *self.label.borrow_mut() = Some((self.cover_v.clone(), n, b.clone())); Some(b)
    }
    pub(super) fn sing_to(&mut self, line: usize) { // a line clicked: the song goes there, as on the time bar
        let (Some(l), dur) = (self.ly.lines.get(line), self.song.get("dur").num()) else { return };
        if dur <= 0.0 { return; } // (no length: the jump would go to the start)
        if self.song.get("canSeek") == &J::Bool(false) { self.toast = Some(("This player doesn't allow jumping around".into(), Instant::now())); return self.window.request_redraw(); }
        let sec = (l.t as f64).min(dur); self.song = self.song.clone().set("pos", J::Num(sec)); self.song_at = Instant::now(); self.window.request_redraw();
        self.post(format!("/media/seek/{sec:.1}")); net::ask(&self.proxy, ID, "media", "/media".into(), false, 700);
    }
    // the snapshot check: these words, this far into the song
    pub fn sing_sample(&mut self, file: &str, at: f64, karaoke: bool) { self.song = self.song.clone().set("pos", J::Num(at)); self.ly = Lyrics { key: self.song_key(), sing: karaoke, ..Default::default() }; if let Ok(t) = std::fs::read_to_string(file) { self.ly.lines = read(&J::parse(&t)); } }
}
// a word on its way in: `far` 1 (just begun: low, tilted, out of focus) to 0 (in its place). The blur is a ring of faint copies, for a quarter of a second
fn pop(rt: &ID2D1RenderTarget, l: &gfx::Line, x: f32, y: f32, lh: f32, far: f32, z: f32, c: D2D1_COLOR_F) {
    if far <= 0.001 { return gfx::text(rt, l, x, y, c); }
    let mut was = gfx::Matrix3x2::identity(); unsafe { rt.GetTransform(&mut was); }
    let (mx, my, (s, co)) = (x + l.width / 2.0, y + lh / 2.0, (-0.10 * far).sin_cos());
    let turn = gfx::Matrix3x2 { M11: co, M12: s, M21: -s, M22: co, M31: mx - co * mx + s * my, M32: my - s * mx - co * my + 26.0 * z * far };
    unsafe { rt.SetTransform(&(turn * was)); }
    let blur = 7.0 * z * far; for n in 0..12 { let (s, co) = (n as f32 * 2.4).sin_cos(); let d = blur * ((n as f32 + 0.5) / 12.0).sqrt(); gfx::text(rt, l, x + co * d, y + s * d, a(c, 0.16)); }
    unsafe { rt.SetTransform(&was); }
}
fn word_frame() -> Duration { Duration::from_millis(if crate::anim::on() { 16 } else { 100 }) } // words move at 60 a second at most; with Animations off they only have to be on time
const HEAR: Duration = Duration::from_millis(30); // how often the glitch listens

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn when_the_words_show() {
        let l = read(&J::parse(r#"{"lines":[[10,12,[[10,"a "],[11,"b"]]],[14,16,[[14,"c"]]],[40,42,[[40,"d"]]]]}"#));
        assert_eq!((l[0].words[0].1, l[0].words[1].1, l[0].words[0].2.as_str()), (11.0, 12.0, "a"));
        assert_eq!([0.0, 10.0, 13.0, 14.0, 99.0].map(|p| line_at(&l, p)), [None, Some(0), Some(0), Some(1), Some(2)]);
        assert_eq!([0.0, 9.6, 11.0, 13.5, 16.5, 25.0, 39.7, 42.5, 60.0].map(|p| sung(&l, p)), [false, true, true, true, true, false, true, true, false]); // (a breath keeps them, a long break brings the cover back)
        assert!(!sung(&[], 5.0) && line_at(&[], 5.0).is_none());
    }
    #[test]
    fn words_are_cut_and_ordered() {
        assert_eq!(pieces("don\u{2019}t"), ["don\u{2019}t"]); assert_eq!(pieces("\u{300c}\u{541b}\u{3060}\u{3063}\u{3066}\u{300d}"), ["\u{300c}\u{541b}", "\u{3060}\u{3063}", "\u{3066}\u{300d}"]); // (brackets and small kana stay with their letter)
        let said = |s: &str| read(&J::parse(s))[0].words.iter().map(|w| (w.0, w.1, w.2.clone(), w.3)).collect::<Vec<_>>();
        assert_eq!(said("{\"lines\":[[10,14,[[10,\"\u{541b}\u{597d} \"],[12,\"hap\"],[13,\"py\"]]]]}"), [(10.0, 11.0, "\u{541b}".to_string(), false), (11.0, 12.0, "\u{597d}".into(), true), (12.0, 13.0, "hap".into(), false), (13.0, 14.0, "py".into(), true)]);
        assert!(said(r#"{"lines":[[10,14,[[10,"one"],[12,"two"]]]]}"#)[0].3); // (no space anywhere in the song: whole words)
        let w = |s: &str| (0.0, 0.0, s.to_string(), true); let row = [w("\u{5d0}"), w("I"), w("do"), w("\u{5d1}")];
        assert_eq!(turned(&row, &[1.0, 2.0, 3.0, 4.0], vec![0.0, 2.0, 5.0, 9.0], 13.0), [12.0, 5.0, 8.0, 0.0]); // (right to left, the English pair in its own order)
    }
}
