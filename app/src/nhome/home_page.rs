// ---- the Home page, in its four layouts (home.css body[data-layout]): split out of nhome.rs's draw_all; same numbers, same order.
use super::*;

const WIDE_STAGE: f32 = 580.0; // the cover in Stage, and in Headline
const WIDE_HEAD: f32 = 440.0;
// Stage and Headline: where things go (spread): x and y of each, or just a y
#[derive(Default, Clone, Copy)]
struct Spread { cover: (f32, f32), clock: (f32, f32), picks: f32, song: (f32, f32), title: f32, time: f32, ctl: f32, low: f32, widgets: f32, games: (f32, f32), apps: (f32, f32), folder: (f32, f32), files: f32 } // (song: x and width)
// Stage: how far each side's own middle is from the page's
fn stage_off(w: f32) -> f32 { ((w / 2.0 + WIDE_STAGE / 2.0) / 2.0).min(610.0) }
// where a line's ink starts and ends in its box (a letter's own side room left out)
fn ink(l: &Line) -> (f32, f32) { unsafe { l.layout.GetOverhangMetrics().map_or((0.0, l.width), |o| (-o.left, l.layout.GetMaxWidth() + o.right)) } }
// a song's name `room` wide: one line as big as fits, `max` down to `min`; longer still: two lines, from `min` down to
// `low`, then cut with "…". Returns the text, its lines and their height.
fn fit_title(st: &crate::neditor::Sty, text: &str, room: f32, max: f32, min: f32, low: f32) -> Option<(Line, u32, f32)> {
    let font = |s: f32| crate::neditor::made(DISPLAY, 600, s).map(|b| st.font(&b).unwrap_or(b)); // (Edit look's own size wins: then nothing shrinks)
    let one = |s: f32, w: f32| font(s).and_then(|f| { let lh = (f.size * 1.05).round(); gfx::line(&f, text, w, lh, f.size * -0.02).map(|l| (l, 1, lh)) });
    let big = one(max, 10000.0)?;
    if big.0.width <= room { return Some(big); }
    let s = (max * room / big.0.width / 2.0).floor() * 2.0;
    if s >= min { if let Some(l) = one(s, 10000.0).filter(|l| l.0.width <= room) { return Some(l); } }
    let wrap = |s: f32, w: f32, n: u32| font(s).and_then(|f| { let lh = (f.size * 1.05).round(); gfx::lines(&f, text, w, lh, f.size * -0.02, n).map(|(l, k)| (l, k, lh)) });
    let mut s = min;
    // (the two lines about as long as each other: as narrow as still makes two, so no word is left alone on the second)
    while s >= low { if wrap(s, room, 9).is_some_and(|l| l.1 <= 2) { let mut w = room; while w > room / 2.0 && wrap(s, w - 40.0, 9).is_some_and(|l| l.1 <= 2) { w -= 40.0; } return wrap(s, w, 2); } s -= 8.0; }
    wrap(low, room, 2)
}

// Cover and Minimal: a song name too long for its one line is drawn smaller, then on two lines that grow upward (so nothing
// under it moves), instead of cut with "...". Returns the line, its left edge from `x`, and how far up it starts.
fn whole_title(st: &crate::neditor::Sty, base: &crate::gfx::Font, text: &str, room: f32) -> Option<(Line, f32, f32)> {
    let l = st.line(base, text, room, lu(30.0), 0.0)?;
    let sized = st.font(base);
    let f = sized.as_ref().unwrap_or(base);
    if gfx::width(f, text, 0.0) <= room || st.n("size").is_some() { let x = (room - l.width) / 2.0; return Some((l, x, 0.0)); } // (a size picked in Edit look wins: nothing shrinks)
    for s in [22.0, 20.0] { if let Some(l) = crate::neditor::made(&f.family, f.weight, s).and_then(|f| gfx::line(&f, text, 10000.0, lu(30.0), 0.0)).filter(|l| l.width <= room) { let x = (room - l.width) / 2.0; return Some((l, x, 0.0)); } }
    let two = |s: f32, lh: f32, n: u32| crate::neditor::made(&f.family, f.weight, s).and_then(|f| gfx::lines(&f, text, room, lh, 0.0, n));
    let (s, lh) = if two(18.0, 21.0, 9).is_some_and(|l| l.1 <= 2) { (18.0, 21.0) } else { (15.0, 18.0) };
    let (l, n) = two(s, lh, 2)?;
    unsafe { let _ = l.layout.SetTextAlignment(windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER); }
    Some((l, 0.0, (n as f32 * lh - lu(30.0)).max(0.0)))
}

impl Home {
    // (returns nothing: Home's click areas are placed here, in its own scaled and scrolled space)
    pub(super) fn draw_home(&mut self, fr: &Frame, mut hits: &mut Vec<(D2D_RECT_F, Hit)>) {
        let Frame { rt, f, lk, acc, w, h, k, hv, hover_bg, edge, pg_dy, styles, ed_spots, .. } = *fr;
        let sn = |r: D2D_RECT_F| gfx::snap(r, k);
        let (neon, sec) = (gfx::neon_style(&self.s), gfx::second(&self.s));
        let acc = if neon { gfx::bright(&self.s) } else { acc }; // (Style "Neon": sharp shapes in two colours, neon.rs)
        let ht_of = |hit: Hit| fr.ht_of(hit);
        let lift = |hit: Hit| fr.lift(hit);
        let ed = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F| crate::neditor::spot(rt, styles, ed_spots, group, el, name, r);
        let part = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32| crate::neditor::part(rt, styles, ed_spots, group, el, name, r, rad);
        use crate::neditor::{begin, end};
        // ---- Home (.home: max 1400 wide, items 20px apart), centred in the page, in its layout (home.css body[data-layout]):
        // Minimal one column of bare icons; the others (Cover, Stage, Headline) the apps in a bar along the bottom when the music part is off
        let none = !self.song.get("title").truthy();
        let app_side = match self.s.get("tileSize").str() { "s" => 40.0, "m" => 48.0, _ => 56.0 };
        let apps: Vec<String> = if self.off("apps") { vec![] } else { self.home.get("apps").arr().iter().map(|a| a.get("id").str().to_string()).collect() };
        let files: Vec<String> = if self.off("files") { vec![] } else { self.home.get("files").arr().iter().map(|a| a.get("id").str().to_string()).collect() };
        let (no_clock, no_cov) = (self.gone("clock"), self.gone("cover"));
        let games: Vec<String> = self.home.get("games").arr().iter().map(|a| a.get("id").str().to_string()).collect();
        let folder = self.home.get("folders").at(0).get("name").str().to_string();
        // Beta "big" (beta.css: zoom 1.2 on the page's content): laid out in the room / 1.2 and drawn 1.2 times as big; taller
        // than the room (that, game covers), the page scrolls (the wheel, smoothly: self.hd)
        let z0 = if self.beta("big") { 1.2 } else { 1.0 };
        let z = z0 * self.fit_zoom(); // (a small screen: a little smaller, so it fits; set below, from the frame before)
        if self.hd.page != self.page { self.hd = HomeD { page: self.page.clone(), covers: std::mem::take(&mut self.hd.covers), cover_bmps: std::mem::take(&mut self.hd.cover_bmps), tints: std::mem::take(&mut self.hd.tints), ..HomeD::default() }; }
        let (sy, n0, e0) = (self.hd.at, hits.len(), ed_spots.borrow().len());
        { let (c, mut t) = (rect(0.0, 68.0, w, h - self.bottom_pad - 68.0), gfx::Matrix3x2::identity()); unsafe { rt.GetTransform(&mut t); } super::CLIP.with(|v| v.set(Some(D2D_RECT_F { left: c.left * t.M11 + t.M31, top: c.top * t.M22 + t.M32, right: c.right * t.M11 + t.M31, bottom: c.bottom * t.M22 + t.M32 }))); } // (the visualizer, drawn at the frame's end, stays inside it: nhome.rs bars_late)
        unsafe { rt.PushAxisAlignedClip(&rect(0.0, 68.0, w, h - self.bottom_pad - 68.0), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); rt.SetTransform(&gfx::Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: gfx::BASE.get().0, M32: gfx::BASE.get().1 + pg_dy - sy }); }
        let (page_t, page_b) = (78.0 / z, (h - self.bottom_pad - 24.0) / z); // (the taskbar's room at the bottom, as the page's --barpad)
        let room = page_b - page_t;
        let home_w = ((w - 112.0) / z).min(1400.0);
        let home_x = 56.0 / z + ((w - 112.0) / z - home_w) / 2.0;
        let lay = self.layout().to_string();
        // Cover (split): the album cover very big at the left, in the middle of the room over the apps' bar (across
        // the whole page); everything else (the clock over the player, Output and Mic, the games, the folder) in a column
        // at its right, no card. The music part off: no cover, the apps in a bar.
        // Stage and Headline (`wide`): their own places, worked out in `spread` below; the parts themselves are drawn by the same
        // code as Cover's. Stage: the cover in the middle, the clock side and the song side mirrored round it. Headline: the
        // song's name very big beside the cover, the time bar across the page. The music part off: as Cover is then.
        let sp = matches!(lay.as_str(), "split" | "stage" | "headline");
        let no_np = self.off("music");
        let (stage, head) = (lay == "stage" && !no_np, lay == "headline" && !no_np);
        let wide = stage || head;
        let (minimal, dock) = (lay == "minimal", sp && !wide); // (dock: the apps in a bar, as Cover has them when there is no player)
        let split = lay == "split" && !no_np;
        let (pg_x, pg_w) = (home_x, home_w); // (the page's own span: the apps' bar stays in its middle)
        let span_w = ((w - 112.0) / z).min(1600.0); // (Cover: a wider span, so the cover sits well to the left)
        let span_x = 56.0 / z + ((w - 112.0) / z - span_w) / 2.0;
        let sp_room = if split { room } else { room - (1.0 + 10.0 + app_side + 22.0 + 10.0 + 1.0) - 36.0 }; // (Cover: the apps sit in the right column, so the cover is centred on the whole room, level with that column)
        let (sp_cov, sp_gap) = if no_cov { (0.0, 0.0) } else { ((sp_room - 24.0).min(span_w * 0.38).clamp(200.0, SP_COVER), SP_GAP) }; // (the cover hidden: the column has the whole page)
        let (home_x, home_w) = if split { (span_x + sp_cov + sp_gap, span_w - sp_cov - sp_gap) } else { (home_x, home_w) };
        let (home_x, home_w) = if wide { let all = (w - 112.0) / z; let ww = all.min(if head { 1680.0 } else { 1808.0 }); (56.0 / z + (all - ww) / 2.0, ww) } else { (home_x, home_w) };
        let (lx, lw) = (home_x, home_w);
        let hero_w = (if wide { home_w } else if sp { 460.0 + 48.0 } else { 620.0 }).min(lw);
        let hero_x = lx + (lw - hero_w) / 2.0;
        let st_clock = crate::neditor::Sty::of(&styles, "bigclock", ""); let st_date = crate::neditor::Sty::of(&styles, "bigdate", "");
        // (Stage: the clock stops 32px short of the cover: a wide font (Neon's, or your own) on a small screen made them touch)
        let ck = if stage { let px = self.clock_px(); st_clock.line(&f.clock, &clock_text(&local_time(), self.s.get("clock24").truthy()), 2000.0, CLOCK_LH * px / 120.0, CLOCK_LS * px / 120.0).map_or(1.0, |l| { let (a, b) = ink(&l); ((2.0 * (stage_off(home_w) - WIDE_STAGE / 2.0 - 32.0) / (b - a) * 20.0).floor() / 20.0).clamp(0.5, 1.0) }) } else if wide { 1.0 } else { ((self.fit_z / 0.75 * 20.0).round() / 20.0).clamp(2.0 / 3.0, 1.0) }; // (in steps of 0.05, so a window drag makes few fonts; smaller than 3/4 the words get too small: past that the big clock alone shrinks, to 2/3)
        let cpx = self.clock_px() * ck;
        let small_clock; let clock_f = if ck < 1.0 { small_clock = crate::neditor::made(&f.clock.family, f.clock.weight, f.clock.size * ck); small_clock.as_ref().unwrap_or(&f.clock) } else { &f.clock };
        let clock_lh0 = CLOCK_LH * cpx / 120.0;
        let (clock_lh, date_lh) = if no_clock { (0.01, 0.0) } else { (st_clock.lh(clock_f, clock_lh0), st_date.lh(&f.body, lu(22.4))) }; // (never quite 0: it is divided by, below)
        // the player, top to bottom: the cover, the title, the artist, the time row, the buttons (home.css .hero-np)
        let np_line = self.has("queue") && self.queue_style() == "line"; // (the Up next line under the buttons: 12 apart, 30 high)
        let mut np_h = COVER + 16.0 + lu(30.0) + 3.0 + lu(21.0) + 14.0 + 23.0 + 10.0 + 52.0 + 10.0 + 24.0 + if np_line { 12.0 + 30.0 } else { 0.0 };
        let (pad_t, pad_b) = (20.0, 22.0);
        let top_part = pad_t + clock_lh + 12.0 + date_lh + pad_b;
        let show_out = !self.off("sound"); let show_mic = self.has("mic") && show_out;
        let pick_h = 45.0;
        // Output and Mic, measured first: in a column too narrow for both each gets half and a long
        // device name wraps onto a second line, centred (the button is then 21px taller)
        let mut btns = vec![];
        if show_out { btns.push(("OUTPUT", if self.out_name.is_empty() { "Output…".to_string() } else { self.out_name.clone() })); }
        if show_mic { let m = if self.mic_name.is_empty() { "…".to_string() } else { self.mic_name.clone() }; btns.push(("MIC", if self.song.get("micMuted").truthy() { format!("{m} (muted)") } else { m })); }
        let made: Vec<(Line, Line, Line)> = btns.iter().filter_map(|(a, b)| Some((gfx::line(&f.small, a, 1000.0, lu(16.8), 1.44)?, gfx::line(&f.pick_b, b, 1000.0, 21.0, 0.0)?, gfx::line(&f.pick, "▾", 100.0, 21.0, 0.0)?))).collect();
        let pad = 19.0; // 18px + its 1px edge
        let wid = |m: &(Line, Line, Line)| pad + 18.0 + 10.0 + m.0.width + 10.0 + m.1.width + 10.0 + m.2.width + pad;
        // both: the same width (the wider one's), the gap on the centre line; each one's insides centred in it
        let same = made.iter().map(wid).fold(0.0f32, f32::max);
        // (where they go: Stage one above the other in the clock's column; Headline at the right end of the clock's row)
        let (kx, kw, ka) = if stage { (home_x + home_w / 2.0 - stage_off(home_w) - 220.0, 440.0, 0.5) } else if head { (home_x + 660.0, home_w - 660.0, 1.0) } else { (lx, lw, 0.5) };
        let same = if stage { same.max(273.0) } else { same };
        let most = if stage { kw } else { (kw - 12.0) / 2.0 };
        let squeezed = (made.len() == 2 || stage) && same > most;
        let same = if squeezed { most } else { same };
        let wrapped: Vec<Option<(Line, u32)>> = made.iter().enumerate().map(|(n, m)| {
            let room = same - (wid(m) - m.1.width);
            if !squeezed || m.1.width <= room { return None; }
            let (l, nl) = gfx::lines(&f.pick_b, &btns[n].1, room, 21.0, 0.0, 2)?;
            unsafe { let _ = l.layout.SetTextAlignment(windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER); }
            Some((Line { width: room, ..l }, nl))
        }).collect();
        let pick_row = pick_h + 21.0 * (wrapped.iter().flatten().map(|w| w.1).max().unwrap_or(1) - 1) as f32;
        let compact = self.beta("compactsound") || split && squeezed && same - made.iter().map(|m| wid(m) - m.1.width).fold(0.0f32, f32::max) < 80.0; // (look switch "Compact sound row": one quiet row, 28 high; Cover also where boxed buttons would leave a name too little room)
        let pick_row = if compact { 28.0 } else { pick_row };
        let hover_names = !self.beta("tilenames"); // (look switch "Names only on hover": on unless "tilenames"; a tile's name fades in with its hover)
        let hover_txt = hover_names && !self.beta("nohovername"); // (look switch "Name when hovered": off = icons only, even on hover)
        let nv = |hit: Hit, mut c: D2D1_COLOR_F| { if hover_names { c.a *= if hover_txt { ht_of(hit) } else { 0.0 }; } c };
        let wgt_on = self.widget_list();
        if wgt_on.iter().any(|w| w == "stats") { self.wg.lines = self.s.get("statLines").arr().iter().map(|l| l.str().to_string()).collect(); if !self.wg.is_fixed() { self.wg.stats = self.stats.clone(); } } // (the PC stats card: its lines and the last /stats answer; a sample's own numbers stay)
        let wgt_h = if wgt_on.is_empty() { None } else { Some(self.wg.height(&wgt_on, lw)) };
        // the apps and the games: Minimal a row of bare icons each; otherwise a heading ("Apps", "Games") over a grid of
        // named tiles (the apps 8/10/12 across by tile size, or as many 112px ones as fit; the games 6 across in 82% of
        // the width, or as many 190px ones as fit), and with no player the apps as bare icons in a bar
        let tile = app_side + 26.0;
        let strip = |t: f32| 1.0 + 20.0 + t;
        let hb = 1.0 + 20.0 + lu(19.6) + 8.0; // the heading (a line, 20px, then it)
        let fit = |w: f32, min: f32, gap: f32| (((w + gap) / (min + gap)).floor() as usize).max(1); // repeat(auto-fill, minmax(min, 1fr))
        let (gx, gw) = if split || wide { (home_x, home_w) } else { (home_x + home_w * 0.09, home_w * 0.82) };
        let cols_g = if split { fit(gw, 140.0, 12.0).min(6) } else { 6 };
        let tw_g = (gw - 12.0 * (cols_g - 1) as f32) / cols_g as f32;
        let grid_h = |n: usize, cols: usize, th: f32, gap: f32| { let r = ((n + cols - 1) / cols) as f32; (r * (th + gap) - gap).max(0.0) };
        let bar_w = if split { home_w } else { pg_w };
        let bar_n = (((bar_w - 30.0 + 6.0) / (app_side + 22.0 + 6.0)).floor() as usize).clamp(1, apps.len().max(1)); // (icons on one line of the apps' bar: a narrow screen, one stood on its side, wraps them)
        let bar_h = 2.0 + 20.0 + apps.len().div_ceil(bar_n).max(1) as f32 * (app_side + 22.0 + 6.0) - 6.0;
        // Minimal's rows and Cover's games: how many icons `t` wide one line holds, and how high the lines are together
        let per = |t: f32| (((home_w + 6.0) / (t + 6.0)).floor() as usize).max(1);
        let rows_h = |n: usize, t: f32| n.div_ceil(per(t)).max(1) as f32 * (t + 6.0) - 6.0;
        let apps_h = if minimal { strip(rows_h(apps.len(), tile)) } else { bar_h };
        let show_games = !self.off("games") && !games.is_empty();
        // game pictures "Covers" (gamesView; was beta.css b-covers): a Steam game's tile is its cover. Minimal: each tile the picture's own size (+ its
        // 1px edge), the others 54 wide, all as tall as the row's tallest (2:3), in rows 6 apart that wrap; the other layouts:
        // 132x198 tiles 12 apart, as many as fit, centred. A game without a cover: its 52px icon (and its name, not in Minimal)
        let covers = !self.home_icons();
        // look switch "Matching cards for games without cover art": a game that is not Steam's gets a tile the covers' size
        // (its own picture if you chose one on the Games page, else a card in its icon's colour with the icon and its name)
        let cards = covers && self.beta("gamecards");
        let g_steam: Vec<bool> = self.home.get("games").arr().iter().map(|g| steam_run(g.get("run").str())).collect();
        let card_w = self.card_size().0 + 2.0;
        let cov_w: Vec<f32> = games.iter().enumerate().map(|(i, id)| if cards && !g_steam[i] { card_w } else { self.hd.covers.get(id).and_then(|c| c.as_ref()).filter(|c| !c.0.is_empty()).map_or(54.0, |c| c.1 .0 + 2.0) }).collect();
        let mut cov_rows: Vec<(Vec<usize>, f32, f32)> = vec![]; // Minimal: each row's games, width, height
        for (i, cw) in cov_w.iter().enumerate() {
            if cov_rows.last().map_or(true, |r| r.1 + 6.0 + cw > home_w) { cov_rows.push((vec![], -6.0, 0.0)); }
            let r = cov_rows.last_mut().unwrap(); r.0.push(i); r.1 += 6.0 + cw; r.2 = r.2.max(cw * 1.5);
        }
        let cols_c = ((((gw + 12.0) / 144.0).floor() as usize).max(1)).min(games.len().max(1));
        let games_h = match (covers, minimal) {
            (true, true) => strip(cov_rows.iter().map(|r| r.2).sum::<f32>() + 6.0 * cov_rows.len().saturating_sub(1) as f32),
            (true, false) => hb + grid_h(games.len(), cols_c, 198.0, 12.0),
            _ if minimal => strip(rows_h(games.len(), 66.0)),
            _ if wide => rows_h(games.len(), tile),
            _ if split => strip(rows_h(games.len(), 48.0 + 26.0)), // (Cover: the games as a close row of bare icons, no heading, no names)
            _ => hb + grid_h(games.len(), cols_g, 66.0, 12.0),
        };
        let fold_h = if folder.is_empty() || self.off("folders") { 0.0 } else { 2.0 + 18.0 + lu(22.4) };
        // what came over from the old desktop: small bare icons under everything, two lines of them and then "+12"
        const FILE: f32 = 40.0;
        let files_n = per(FILE + 26.0).min(files.len().max(1));
        let (files_on, more_files) = if files.len() <= 2 * files_n { (files.len(), None) } else if self.all_files { (files.len(), Some("Less".to_string())) } else { (2 * files_n - 1, Some(format!("+{}", files.len() + 1 - 2 * files_n))) };
        let files_h = if files.is_empty() { 0.0 } else { rows_h(files_on + more_files.is_some() as usize, FILE + 26.0) };
        let extra = if files_h > 0.0 { files_h - rows_h((files_on + more_files.is_some() as usize).min(2 * files_n), FILE + 26.0) } else { 0.0 }; // ("+12" opened: those lines scroll, they don't shrink the page)
        let fold_gap = if fold_h > 0.0 && files_h > 0.0 { 14.0 } else { 0.0 };
        let picks = show_out || show_mic;
        // ---- Stage and Headline: every place, for a page whose top is at `t` ----
        let clock_ln = st_clock.line(clock_f, &clock_text(&local_time(), self.s.get("clock24").truthy()), 2000.0, clock_lh0, CLOCK_LS * cpx / 120.0);
        let ccap = 0.7 * st_clock.font(clock_f).map_or(clock_f.size, |f| f.size); // (its figures' height)
        let picks_h = if stage && !compact { made.len() as f32 * (pick_row + 12.0) - 12.0 } else { pick_row };
        let fold_w = if self.off("folders") || folder.is_empty() { 0.0 } else { gfx::line(&f.body, &folder, 1000.0, lu(22.4), 0.0).map_or(0.0, |l| l.width + 56.0) };
        let icons_w = |n: usize| n as f32 * (tile + 6.0) - 6.0;
        // (games | apps in one row when they fit, else the games over the apps; covers are always a row of their own)
        let one_w = icons_w(games.len()) + 41.0 + icons_w(apps.len());
        let line_w = home_w - if head && fold_w > 0.0 { fold_w + 40.0 } else { 0.0 }; // (Headline: the folder stands at the end of the apps' line)
        let one_row = show_games && !covers && one_w <= line_w;
        // (more than one line holds: they wrap, `games_n` and `apps_n` to a line)
        let games_n = per(tile).min(games.len().max(1));
        let apps_w = home_w - if head && fold_w > 0.0 { fold_w - 13.0 } else { 0.0 }; // (right up to the folder, from 13 left of the margin: apps that stood clear of it on one line stay there)
        let apps_n = (((apps_w + 6.0) / (tile + 6.0)).floor() as usize).clamp(1, apps.len().max(1));
        let song_h = 48.0 * 0.7 + 14.0 + 30.0 + 28.0 + 23.0 + 22.0 + 52.0 + 10.0 + 24.0 + if np_line { 12.0 + 30.0 } else { 0.0 }; // (Stage: the song side, from the name's capitals down)
        let spread = |t: f32| -> (f32, Spread) {
            let mut s = Spread::default();
            let (top, t) = (t, t + if stage { 24.0 } else { 12.0 }); // (never right against the line under the top strip on a small screen)
            let mut y = t;
            if stage {
                let off = stage_off(home_w); let cx = home_x + home_w / 2.0;
                s.cover = (cx - WIDE_STAGE / 2.0, t);
                let mid = t + WIDE_STAGE / 2.0;
                let clock_h = ccap + 26.0 + 15.0; // (figures, gap, the date's capitals)
                let left_h = if picks { (clock_h + 36.0 + picks_h).max(song_h) } else { clock_h }; // (both sides start and end level)
                s.clock = (cx - off, mid - left_h / 2.0); s.picks = mid + left_h / 2.0 - picks_h;
                s.song = (cx + off - 210.0, 420.0); s.title = mid - song_h / 2.0;
                s.time = s.title + 48.0 * 0.7 + 14.0 + 30.0 + 28.0; s.ctl = s.time + 23.0 + 22.0;
                y += WIDE_STAGE + 48.0;
            } else {
                s.clock = (home_x, t + 12.0); s.picks = t + 12.0 + ccap / 2.0 - pick_row / 2.0; // (12 nearer the cover than the strip's line)
                s.cover = (home_x, t + ccap + 72.0);
                s.song = if no_cov { (home_x, home_w) } else { (home_x + WIDE_HEAD + 50.0, home_w - WIDE_HEAD - 50.0) }; s.title = s.cover.1 + WIDE_HEAD - 76.0; // (the name's last baseline)
                s.time = s.cover.1 + WIDE_HEAD + 30.0; s.ctl = s.time + 23.0 + 14.0;
                y = s.ctl + 52.0 + 40.0;
            }
            s.low = y;
            if let Some(h) = wgt_h { s.widgets = y; y += h + 32.0; }
            let from = |wd: f32| if head { home_x - 13.0 } else { home_x + (home_w - wd) / 2.0 }; // (13: an icon's tile is that much wider on each side)
            if one_row { s.games = (from(one_w), y); s.apps = (s.games.0 + icons_w(games.len()) + 41.0, y); } else {
                if show_games { s.games = (from(icons_w(games_n)), y); y += games_h - if covers { hb } else { 0.0 } + if covers { 20.0 } else { 0.0 }; }
                s.apps = (from(icons_w(apps_n)), y);
            }
            y += apps.len().div_ceil(apps_n).max(1) as f32 * (tile + 6.0) - 6.0;
            if fold_w > 0.0 { if head { s.folder = (home_x + home_w - fold_w, y - (tile + fold_h) / 2.0); } else { s.folder = (home_x + (home_w - fold_w) / 2.0, y + 20.0); y += 20.0 + fold_h; } }
            if files_h > 0.0 { s.files = y + 20.0; y += 20.0 + files_h; }
            (y - top, s)
        };
        // where each part's top goes (the card, Output and Mic, widgets, apps, games, folder) for a card hh tall, and the
        // height of it all
        let place = |hh: f32| -> (f32, [f32; 6]) {
            if wide { let tot = spread(0.0).0; let t = (page_t + (room - tot) / 2.0).max(page_t); let s = spread(t).1; return (tot, [t, if picks { s.picks } else { 0.0 }, s.widgets, s.apps.1, s.games.1, s.folder.1]); }
            let mut seq: Vec<(usize, f32)> = vec![(0, hh)];
            if picks { seq.push((1, pick_row)); }
            if let Some(h) = wgt_h { seq.push((2, h)); }
            let bar = !apps.is_empty(); // (no apps shown: no room kept for them)
            if !dock && bar { seq.push((3, apps_h)); }
            if show_games { seq.push((4, games_h)); }
            if split && bar { seq.push((3, apps_h)); } // (Cover: the apps right under the games, centred with them)
            if fold_h + files_h > 0.0 { seq.push((5, fold_h + fold_gap + files_h)); }
            let pin = dock && !split; // (no player: the apps' bar pinned to the bottom)
            if pin && bar { seq.push((3, apps_h)); }
            let gap = if sp { 36.0 } else { 20.0 }; // (Cover: its parts further apart)
            let close = if split && show_games && bar { gap - 12.0 } else { 0.0 }; // (Cover: the apps only 12 under the games, one block)
            let total = seq.iter().map(|s| s.1).sum::<f32>() + gap * (seq.len() - 1) as f32 - close;
            let free = room - total;
            // (the bar: the room left over goes half above the card, half above the bar, which sits at the bottom)
            let mut y = if pin { page_t + free.max(0.0) / 2.0 } else { (page_t + free / 2.0).max(page_t) };
            let mut at = [0.0f32; 6];
            for (i, hh) in seq { if pin && i == 3 && free > 0.0 { y = page_b - hh; } at[i] = y; y += hh + gap - if i == 4 { close } else { 0.0 }; }
            (total, at)
        };
        let frame = pad_t + pad_b;
        let sp_head = clock_lh + 12.0 + date_lh + 18.0; // (Cover: the clock and date over the player's lines)
        let right_h = sp_head + np_h - COVER - 16.0;
        let hero0 = if no_np { top_part } else if split { frame + right_h } else { top_part + 18.0 + np_h };
        // taller than the room: the cover smaller by that much, down to 120 (render.js fitHome)
        let over = (place(hero0).0 - extra - room).max(0.0); // (page units: the cover gives back what the page is over by)
        // (and smallest of all, with the cover at 120 and everything at 3/4 and the clock at 2/3 still too tall: no cover)
        let no_art = !no_np && !split && !wide && (no_cov || (place(hero0 - (COVER - 120.0) - (clock_lh - clock_lh / ck * (2.0 / 3.0))).0 - extra) * 0.75 * z0 > z * room + 0.5); // (decided from the sizes alone, not from where the shrinking is now, or the cover would flicker)
        let cov = if no_np { COVER } else if no_cov { 0.0 } else if stage { WIDE_STAGE } else if head { WIDE_HEAD } else if split { sp_cov } else if no_art { 0.0 } else { (COVER - over).clamp(120.0, COVER) };
        let art_gap = if no_art { 16.0 } else { 0.0 };
        if split { np_h = right_h - sp_head; } else { np_h -= COVER - cov + art_gap; }
        let hero_h = if split { hero0 } else { hero0 - (COVER - cov) - art_gap };
        // still taller (the widgets): the page scrolls (hd, eased by tick), cut under the top strip
        let (tot, mut at) = place(hero_h);
        let sd = spread(at[0]).1;
        let hero_h = if wide { sd.low - at[0] - 40.0 } else { hero_h };
        // (each part a little later and from a little lower than the one above it; the apps' bar last)
        // (look switch "flyin": everything under the clock card flies up from below the screen instead, and the clock card (and
        // Cover's big cover) drops in from above it; Subtle: a quarter of the way)
        let fly = if !self.beta("flyin") { 0.0 } else { match crate::anim::mode() { crate::anim::Mode::Full => 1.0, crate::anim::Mode::Subtle => 0.25, _ => 0.0 } };
        // (one after another, from the middle out: the part under the clock card (Output / Mic) and the Up next line first,
        // then each part below it in turn, FLY_GAP apart; the clock card's box drops in at the start, its rows (`row_y`)
        // one by one from the volume up, the clock last, with the lowest part. All share one length, so a snapshot's
        // --anim-at keeps them in order)
        // (Headline: its music bar (time, then controls) comes up from the bottom first, two steps, so the parts under it wait those two and never cross it)
        let lead = if head { 2.0 } else { 0.0 };
        const FLY_GAP: f32 = 0.12; const FLY_GO: f32 = 0.45;
        let fin = at; let mut low: Vec<usize> = (1..at.len()).filter(|&i| fin[i] > 0.0 && !(wide && i == 1)).collect(); low.sort_by(|a, b| fin[*a].total_cmp(&fin[*b])); // (the highest first)
        let fly_all = FLY_GAP * (5.0f32).max(lead + low.len() as f32) + FLY_GO; // (long enough for the last one to land)
        let fly_last = low.len().saturating_sub(1) as f32 * FLY_GAP;
        let (mut hero_off, mut first_off) = (0.0, 0.0);
        for (i, y) in at.iter_mut().enumerate() { if wide && fly > 0.0 && i < 2 { continue; } // (those have their own way in: `from`)
            let rank = if i == 3 && dock { 6.0 } else { i as f32 };
            *y += if fly > 0.0 { let far = if i == 0 { -(*y + hero_h + 40.0) } else { h / z - *y + 40.0 }; let wait = if i == 0 { 0.0 } else { (lead + low.iter().position(|&j| j == i).unwrap_or(0) as f32) * FLY_GAP };
                let o = (1.0 - crate::anim::after(("home.part", i), wait, FLY_GO, fly_all)) * fly * far; if i == 0 { hero_off = o; } if low.first() == Some(&i) { first_off = o; } o } else { crate::anim::enter(("home.part", i), 0.3 + 0.07 * rank, 14.0 + 5.0 * rank).1 }; }
        // (flyin: the Up next line leaves the clock card and moves with the first part, Output / Mic, as one)
        let next_y = move |q: f32| if fly > 0.0 { q - hero_off + first_off } else { q };
        // (flyin: a row of the clock card, `y` where it is drawn now: k 1 the volume .. 6 the clock, each a step later, from above)
        let row_y = move |k: usize, y: f32| if fly > 0.0 { let y0 = y - hero_off; y0 - (1.0 - crate::anim::after(("home.row", k), fly_last.max(0.5) * k as f32 / 6.0, FLY_GO, fly_all)) * fly * (y0 + 300.0) } else { y };
        // (Stage and Headline: a thing drawn at x, y, where it is now. flyin: on its way in from its own side of the screen,
        // 'l'eft, 'r'ight, 't'op or 'b'ottom, `step` steps after the first; a pair that mirrors each other shares a step)
        let rise = at[0] - fin[0];
        let from = move |step: usize, side: char, r: (f32, f32, f32, f32)| -> (f32, f32) {
            if fly == 0.0 { return (r.0, r.1 + rise); }
            let p = (1.0 - crate::anim::after(("home.row", 0usize), step as f32 * FLY_GAP, FLY_GO, fly_all)) * fly;
            match side { 'l' => (r.0 - p * (r.0 + r.2 + 40.0), r.1), 'r' => (r.0 + p * (w / z - r.0 + 40.0), r.1), 't' => (r.0, r.1 - p * (r.1 + r.3 + 40.0)), _ => (r.0, r.1 + p * (h / z - r.1 + 40.0)) }
        };
        // (Cover's big cover: in from the left; flyin: from above with the clock card, as far as its own bottom edge is down)
        let (cover_in, cover_drop) = if fly > 0.0 { (0.0, (1.0 - crate::anim::after(("home.part", 7usize), fly_last, FLY_GO, fly_all)) * fly) } else { (crate::anim::enter(("home.part", 7usize), 0.5, 1.0).1, 0.0) };
        let (song_dy, art_pop) = (crate::anim::enter("song.in", 0.45, 12.0).1, crate::anim::enter("cover.in", 0.5, 1.0).1); // a new song's name rises in; its cover grows the last 3%
        // still taller with the cover at its smallest (a small screen, 1366x768): everything smaller to fit, down to 3/4, then the clock smaller, then it scrolls
        let tot_min = if no_np || split || wide || no_art { tot } else { place(hero_h - (cov - 120.0)).0 } - extra; // (the page with the cover at 120)
        let mut fit = z * room / tot_min / z0;
        if fit < 0.75 { let room75 = room * z / (0.75 * z0); fit = 0.75 * (room75 - (tot_min - clock_lh)) / (clock_lh / ck); } // (at 3/4: the clock what is left)
        // (still too tall with the clock at 2/3 and no cover: the whole page smaller than 3/4, down to 3/5)
        if fit < 0.5 { fit = z * room / (tot_min - clock_lh + clock_lh / ck * (2.0 / 3.0)) / z0 / 1.5; }
        if wide { let f = (z * room / (tot - extra)).min((w - 112.0) / if stage { 1560.0 } else { 1400.0 }) / z0; fit = if f < 0.75 { f / 1.5 } else { f }; } // (narrower or lower than its places need: the whole page smaller, down to 3/5)
        let fit = fit.clamp(0.4, 1.0);
        self.hd.max = ((tot - room) * z).max(0.0);
        // (what is on the page, in sizes that don't depend on how big it is drawn: `settle` starts again when that changes)
        let lh = (st_clock.lh(&f.clock, CLOCK_LH * self.clock_px() / 120.0), date_lh);
        let what = format!("{:?}", ((w, h, self.bottom_pad, z0), &lay, app_side, (apps.len(), games.len(), show_games), (fold_h, files_h, no_clock, no_cov), (no_np, np_line, self.beta("compactsound"), covers, self.off("folders")), &btns, &cov_w, lh, if wgt_on.is_empty() { 0.0 } else { self.wg.height(&wgt_on, 280.0) }));
        if what == self.fit_for.0 { self.fit_for.1 = self.fit_for.1.saturating_add(1); } else { self.fit_for = (what, 0); }
        let to = super::settle(self.fit_z, fit, self.fit_for.1);
        let cov_to = if cov > 0.0 && (cov - self.np_cover).abs() > 0.25 { cov } else { self.np_cover };
        if to != self.fit_z || cov_to != self.np_cover { self.fit_z = to; self.again = Some(cov_to); } // (drawn once more: a redraw asked for here, while drawing, is lost, so tick asks; the old cover is stretched till then)

        // the clock card: Minimal 620 wide, Cover 508; no box
        let hy = at[0];
        let (st_hero, hero_r) = ed("hero", "#hero", "Clock card", rect(hero_x, hy, hero_w, hero_h));
        let sc_hero = begin(rt, &st_hero, hero_r);
        st_hero.decor(rt, hero_r);
        let hx = hero_x + 24.0; // its inside
        let iw = hero_w - 48.0;
        let cy0 = hy + pad_t;
        let now = local_time();
        let clock24 = self.s.get("clock24").truthy();
        if wide { // (both placed by their ink, so the clock is truly in the middle of its side, or truly at the margin)
            if let Some(l) = &clock_ln {
                let (a, b) = ink(l);
                let df = crate::neditor::made(&f.body.family, f.body.weight, 20.0).unwrap_or_else(|| f.body.clone());
                let dl = st_date.line(&df, &date_text(&now), 600.0, 28.0, 0.0);
                let (dw, db) = dl.as_ref().map_or((0.0, 0.0), |l| (l.width, l.baseline));
                let x = if stage { sd.clock.0 - (b - a) / 2.0 } else { sd.clock.0 };
                let (x1, y1) = from(1, 'l', (x, sd.clock.1, b - a, ccap));
                let (st, r) = ed("bigclock", "#big-clock", "Big clock", rect(x1, y1 - 8.0, b - a, ccap + 16.0)); let sc = begin(rt, &st, r); st.decor(rt, r);
                if neon { crate::neon::glow(rt, l, x1 - a, y1 + ccap - l.baseline, acc, ccap); }
                gfx::text(rt, l, x1 - a, y1 + ccap - l.baseline, st.col(gfx::c_text())); end(rt, sc);
                let (x2, y2) = if stage { from(2, 'l', (sd.clock.0 - dw / 2.0, sd.clock.1 + ccap + 26.0 + 14.0 - db, dw, 28.0)) } else { (x1 + b - a + 28.0, y1 + ccap - db) }; // (Headline: beside the clock, so in with it)
                let (st, r) = ed("bigdate", "#big-date", "Date", rect(x2, y2, dw, 28.0)); let sc = begin(rt, &st, r); st.decor(rt, r);
                if let Some(l) = &dl { gfx::text(rt, l, x2, y2, st.col(rgba(255, 255, 255, 0.72))); /* (c_dim is too faint with no card behind it) */ }
                end(rt, sc);
            }
        } else { // the big clock and the date (a line each, the card's width)
            let (yc, yd) = (row_y(6, cy0), row_y(5, cy0 + clock_lh + 12.0));
            let (st, r) = ed("bigclock", "#big-clock", "Big clock", rect(hx, yc, iw, clock_lh)); let sc = begin(rt, &st, r); st.decor(rt, r);
            if let Some(l) = st.line(clock_f, &clock_text(&now, clock24), 2000.0, clock_lh0, CLOCK_LS * cpx / 120.0) { if neon { crate::neon::glow(rt, &l, hx + (iw - l.width) / 2.0, yc, acc, cpx); } gfx::text(rt, &l, hx + (iw - l.width) / 2.0, yc, st.col(gfx::c_text())); }
            end(rt, sc);
            let (st, r) = ed("bigdate", "#big-date", "Date", rect(hx, yd, iw, date_lh)); let sc = begin(rt, &st, r); st.decor(rt, r);
            if let Some(l) = st.line(&f.body, &date_text(&now), iw, lu(22.4), 0.0) { gfx::text(rt, &l, hx + (iw - l.width) / 2.0, yd, st.col(gfx::c_dim())); }
            end(rt, sc);
        }
        if (no_np || cov <= 0.0) && self.wall.rings.at.take().is_some() { self.window.request_redraw(); } // (no cover on this page: the circle of bars and the rings go to the middle)
        let mut head_row: Option<(f32, f32, f32)> = None; // (Headline: Output and Mic sit on the buttons' row: its middle, and the room between the buttons and the volume)
        if !no_np {
            // ---- the song as a centred player (home.css .hero-np): 520 wide, in the middle of the card ----
            let pw0 = if stage { sd.song.1 } else if head { home_w } else { NP_W.min(iw) };
            let px0 = if stage { sd.song.0 } else if head { home_x } else { hx + (iw - pw0) / 2.0 }; let px = px0;
            let ny = cy0 + clock_lh + 12.0 + date_lh + 18.0;
            let (st_np, np_r) = ed("music", "#hero-np", "Music player", if stage { rect(px, sd.title, pw0, song_h) } else if head { rect(px, sd.cover.1, pw0, sd.ctl + 52.0 - sd.cover.1) } else { rect(px, ny, pw0, np_h) });
            let sc_np = begin(rt, &st_np, np_r); st_np.decor_r(rt, np_r, 16.0);
            // the cover, its shadow underneath
            let (cx0, cy) = if wide { from(0, if stage { 't' } else { 'l' }, (sd.cover.0, sd.cover.1, cov, cov)) } else if split { (span_x - 48.0 * cover_in, { let y = page_t + ((sp_room - cov) / 2.0).max(0.0); y - cover_drop * (y + cov + 40.0) }) } else { (px + (pw0 - cov) / 2.0, row_y(4, ny)) };
            if cov > 0.0 {
            let p_cov = part("cover", "#hero-np .np-art", "Album cover", rect(cx0, cy, cov, cov), CR);
            { let (rx, ry) = if wide { (sd.cover.0, sd.cover.1) } else if split { (span_x, page_t + ((sp_room - cov) / 2.0).max(0.0)) } else { (cx0, cy) }; let v = p_cov.vis; // (where it comes to rest, not where it is while it flies in, but for Minimal, below; moved in Edit look: with it)
              self.rings_at(((v.left + v.right) / 2.0 + rx - cx0) * z, ((v.top + v.bottom) / 2.0 + ry - cy) * z - sy, (v.right - v.left) * z, w, h, !wide && !split && fly > 0.0 && (cy - (ny - hero_off)).abs() > 0.01); } // (Minimal: the circle comes down with the cover; gliding from the Music page's place it first went up to meet it)
            if self.beta("visualizer") || self.no_cover() { // (look switch "visualizer": bars instead of the cover; still clicks through to Music. No cover: nothing here but the rings)
                hits.push((p_cov.vis, Hit::Cover));
                self.bars(rt, sn(rect(cx0, cy, cov, cov)), p_cov.st.rad(CR), acc); self.mid_vinyl(rt, sn(rect(cx0, cy, cov, cov)), none, k, acc);
                p_cov.end(rt);
            } else if self.beta("vinyl") { // (look switch "vinyl": a record, the cover its label; hovered: a little bigger. No square shadow or glow under a round record)
                let g = if hv == Some(Hit::Cover) { -cov * 0.02 } else { cov * 0.03 * art_pop };
                hits.push((p_cov.vis, Hit::Cover));
                gfx::vinyl(rt, if none { None } else { self.label(rt, cov * 0.72, k) }.as_ref(), sn(rect(cx0 + g, cy + g, cov - 2.0 * g, cov - 2.0 * g)), self.spin(), if neon { acc } else { hex("#ffffff1f", 1.0) });
                p_cov.end(rt);
            } else if neon { // (Neon: a cut corner, a thin frame set off behind, a spike of each colour; hovered: a little bigger)
                let g = if hv == Some(Hit::Cover) { -cov * 0.02 } else { cov * 0.03 * art_pop };
                hits.push((p_cov.vis, Hit::Cover));
                crate::neon::cover(rt, if none { None } else { self.cover.as_ref() }, sn(rect(cx0 + g, cy + g, cov - 2.0 * g, cov - 2.0 * g)), acc, sec);
                p_cov.end(rt);
            } else {
            if let Some((b, pad)) = &self.cover_shadow { gfx::draw(rt, b, rect(cx0 - pad, cy + 10.0 - pad, cov + 2.0 * pad, cov + 2.0 * pad), 1.0); }
            let cr = { let g = cov * 0.03 * art_pop; sn(rect(cx0 + g, cy + g, cov - 2.0 * g, cov - 2.0 * g)) };
            hits.push((p_cov.vis, Hit::Cover));
            // hovered (home.css .np-art:hover): 4% bigger, a 2px ring in the album colour, and a soft glow of it round the cover
            let cr = if hv == Some(Hit::Cover) {
                let g = cov * 0.02;
                let big = sn(rect(cx0 - g, cy - g, cov + 2.0 * g, cov + 2.0 * g));
                if let Some((b, pad)) = &self.cover_glow { gfx::draw(rt, b, rect(big.left - 4.0 - pad, big.top - 4.0 - pad, big.right - big.left + 8.0 + 2.0 * pad, big.bottom - big.top + 8.0 + 2.0 * pad), 1.0); }
                let ring = D2D1_COLOR_F { r: acc.r * 0.85 + 0.15, g: acc.g * 0.85 + 0.15, b: acc.b * 0.85 + 0.15, a: 1.0 };
                gfx::fill(rt, rect(big.left - 2.0, big.top - 2.0, big.right - big.left + 4.0, big.bottom - big.top + 4.0), CR + 2.0, ring);
                big
            } else { cr };
            if !self.glitch_cover(rt, cr) {
            gfx::fill(rt, cr, p_cov.st.rad(CR), hex("#1c1c21", 1.0));
            if let (Some(b), false) = (&self.cover, none) { gfx::draw_rounded(rt, b, cr, p_cov.st.rad(CR)); }
            }
            p_cov.end(rt);
            }
            }
            // the title and the artist, centred under it
            let title = if none { "Nothing playing".to_string() } else { self.song.get("title").str().to_string() };
            let artist = if none { "Start some music and it shows up here".to_string() } else { let a = self.song.get("artist").str(); if a.is_empty() { self.song.get("album").str().to_string() } else { a.to_string() } };
            let tt0 = (if split { ny } else { ny + cov + 16.0 - art_gap }) + song_dy; let tt = row_y(4, tt0); // (tt0 .. ry0: where each row ends up, before its fly-in)
            if wide {
                // (as big as fits; its last line always at the same place, a second one grows upward)
                let (tx, tw) = sd.song;
                let st0 = crate::neditor::Sty::of(&styles, "songtitle", "#hero-np .np-title");
                if let Some((l, n, lh)) = if stage { fit_title(&st0, &title, tw, 48.0, 32.0, 32.0) } else { fit_title(&st0, &title, tw, 136.0, 104.0, 72.0) } {
                    let th = n as f32 * lh;
                    if stage && n > 1 { unsafe { let _ = l.layout.SetTextAlignment(windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER); } }
                    let (a, b) = ink(&l);
                    let y = sd.title + if stage { 48.0 * 0.7 } else { 0.0 } - l.baseline - (th - lh);
                    let x = if stage { tx + (tw - (b - a)) / 2.0 } else { tx };
                    let (x, y) = from(if stage { 1 } else { 2 }, 'r', (x, y + song_dy, b - a, th));
                    let (st, r) = ed("songtitle", "#hero-np .np-title", "Song title", rect(x, y, b - a, th)); let sc = begin(rt, &st, r); st.decor(rt, r);
                    if neon { crate::neon::glow(rt, &l, x - a, y, acc, lh); }
                    gfx::text(rt, &l, x - a, y, st.col(gfx::c_text())); end(rt, sc);
                }
                let (asz, alh) = if stage { (20.0, 30.0) } else { (32.0, 44.0) };
                let af = crate::neditor::made(&f.np_artist.family, f.np_artist.weight, asz).unwrap_or_else(|| f.np_artist.clone());
                if let Some(l) = crate::neditor::Sty::of(&styles, "songartist", "#hero-np .np-artist").line(&af, &artist, tw, alh, 0.0) {
                    let (x, y) = from(if stage { 2 } else { 3 }, 'r', (if stage { tx + (tw - l.width) / 2.0 } else { tx }, if stage { sd.title + 48.0 * 0.7 + 14.0 } else { sd.cover.1 + WIDE_HEAD - 6.0 - l.baseline }, l.width, alh));
                    let (st, r) = ed("songartist", "#hero-np .np-artist", "Song artist", rect(x, y, l.width, alh)); let sc = begin(rt, &st, r); st.decor(rt, r);
                    gfx::text(rt, &l, x, y, st.col(if neon { sec } else { soft() })); end(rt, sc);
                }
            } else {
            { let (st, r) = ed("songtitle", "#hero-np .np-title", "Song title", rect(px, tt, pw0, lu(30.0))); let sc = begin(rt, &st, r); st.decor(rt, r);
              if let Some((l, dx, up)) = whole_title(&st, &f.np_title, &title, pw0) { if neon { crate::neon::glow(rt, &l, px + dx, tt - up, acc, 30.0); } gfx::text(rt, &l, px + dx, tt - up, st.col(gfx::c_text())); } end(rt, sc); }
            let at = tt + lu(30.0) + 3.0;
            { let (st, r) = ed("songartist", "#hero-np .np-artist", "Song artist", rect(px, at, pw0, lu(21.0))); let sc = begin(rt, &st, r); st.decor(rt, r);
              if let Some(l) = st.line(&f.np_artist, &artist, pw0, lu(21.0), 0.0) { gfx::text(rt, &l, px + (pw0 - l.width) / 2.0, at, st.col(if neon { sec } else { soft() })); } end(rt, sc); }
            }
            // the time row, the player's full width: position, the bar, length
            let ty0 = tt0 + lu(30.0) + 3.0 + lu(21.0) + 14.0; let (px, ty) = if wide { from(if stage { 2 } else { 0 }, if stage { 'r' } else { 'b' }, (px0, sd.time, pw0, 23.0)) } else { (px, row_y(3, ty0)) };
            let tf = if wide { &f.m_time } else { &f.time }; // (a wider bar, a bigger time)
            let dur = if none { 0.0 } else { self.song.get("dur").num() as f32 };
            let ran = if self.song.get("playing").truthy() { self.song_at.elapsed().as_secs_f32() } else { 0.0 }; // it moves on between reads, as drawSong() does
            let pos = if none { 0.0 } else { self.seek_pos((self.song.get("pos").num() as f32 + ran).min(dur), dur) };
            let (lp, ld) = (gfx::line(tf, &mmss(pos), 200.0, lu(16.8), 0.0), gfx::line(tf, &mmss(dur), 200.0, lu(16.8), 0.0));
            let (pw, dw) = (lp.as_ref().map_or(0.0, |l| l.width), ld.as_ref().map_or(0.0, |l| l.width));
            // (both times get the same room, the wider one's, each against the bar: the bar stays centred when they differ, 9:59 / 10:00)
            let slot = pw.max(dw);
            for (el, name, x, wd, secs) in [("#hero-np .pos", "Time played", px + slot - pw, pw, pos), ("#hero-np .dur", "Song length", px + pw0 - slot, dw, dur)] {
                let p = part("songtime", el, name, rect(x, ty, wd, 23.0), 0.0);
                if let Some(l) = p.st.line(tf, &mmss(secs), 200.0, lu(16.8), 0.0) { gfx::text(rt, &l, x, ty + (23.0 - lu(16.8)) / 2.0, p.st.col(soft())); }
                p.end(rt);
            }
            let (bx, bw) = (px + slot + 10.0, pw0 - 2.0 * slot - 20.0);
            let p_bar = part("progress", "#hero-np .seek", "Progress bar", rect(bx, ty, bw, 23.0), 0.0);
            hits.push((p_bar.vis, Hit::Seek));
            seek_bar(rt, bx, ty + 11.5, bw, if hv == Some(Hit::Seek) { 7.0 } else { 5.0 } + if wide { 1.0 } else { 0.0 }, if dur > 0.0 { pos / dur } else { 0.0 }, p_bar.st.col(acc)); p_bar.end(rt); // .seek:hover .bar grows to 7px
            // the buttons: previous, play/pause (in the accent) exactly under the cover, next, 10 apart; Spotify's "up next"
            // smaller, just after next (outside the centred three, so play stays in the middle)
            let ry0 = ty0 + 23.0 + 10.0; let (px, ry) = if wide { from(if stage { 3 } else { 1 }, if stage { 'r' } else { 'b' }, (px0, sd.ctl, pw0, 52.0)) } else { (px0, row_y(2, ry0)) }; let ry0 = if wide { sd.ctl } else { ry0 }; // the row: 52 high (the play button)
            let mid_x = px + pw0 / 2.0;
            let mut sizes = vec![(mid_x - 26.0 - 10.0 - 40.0, 40.0, PREV, Hit::Prev), (mid_x - 26.0, 52.0, if !none && self.song.get("playing").truthy() { PAUSE } else { PLAY }, Hit::Toggle), (mid_x + 26.0 + 10.0, 40.0, NEXT, Hit::Next)];
            match (self.has("queue"), self.queue_style()) {
                (true, "round") => sizes.push((mid_x + 26.0 + 10.0 + 40.0 + 10.0, 32.0, QUEUE, Hit::Queue)),
                (true, "left") => sizes.push((px, 30.0, QUEUE, Hit::Queue)),
                (true, "volume") => sizes.push((px + pw0 - 30.0 - if head { 220.0 } else { 0.0 }, 30.0, QUEUE, Hit::Queue)),
                _ => {}
            }
            sizes.push((mid_x - 26.0 - 10.0 - 40.0 - 10.0 - 32.0, 32.0, lyrics::MICRO, Hit::Sing)); // (always there, so karaoke is easy to find; lyrics still off: a click asks)
            let plain = self.queue_style() != "round"; // (the icon on its own: no circle until hovered)
            for (i, (x, d, icon, hit)) in sizes.iter().enumerate() {
                let (x, d) = (*x, *d);
                let up = lift(*hit);
                let (st, _) = ed("musicbtn", &format!("#hero-np .ctl > button:nth-of-type({})", if *hit == Hit::Sing { 5 } else { i + 1 }), if *hit == Hit::Sing { "Karaoke" } else { ["Previous song", "Play or pause", "Next song", "Up next"][i.min(3)] }, rect(x, ry + (52.0 - d) / 2.0, d, d));
                let sc = begin(rt, &st, rect(x, ry + (52.0 - d) / 2.0, d, d));
                let r = sn(rect(x, ry + (52.0 - d) / 2.0 + up, d, d));
                hits.push((st.vis(rect(x, ry + (52.0 - d) / 2.0, d, d)), *hit));
                let on = hv == Some(*hit);
                // hovered: a faint glow in the album colour round it (music.css .ctl button:hover)
                if on { let (cx, cy, g) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, d / 2.0 + 14.0); gfx::radial(rt, rect(cx - g, cy - g, 2.0 * g, 2.0 * g), cx, cy, g, g, D2D1_COLOR_F { a: if i == 1 { 0.55 } else { 0.4 }, ..acc }, 1.0); }
                // play/pause: the album colour with a dark 2px rim (music.css); the others: faint glass circles, lighter when hovered
                if *hit == Hit::Queue && plain {
                    if on { gfx::fill(rt, r, d / 2.0, hex("#ffffff12", 1.0)); }
                    st.decor_r(rt, r, d / 2.0);
                    gfx::svg(rt, icon, x + (d - 18.0) / 2.0, ry + (52.0 - 18.0) / 2.0, 18.0, D2D1_COLOR_F { a: if on { 1.0 } else { 0.65 }, ..st.col(rgba(255, 255, 255, 1.0)) });
                    end(rt, sc);
                    continue;
                }
                if neon && i < 3 { // (Neon: a diamond to play, darts for previous and next)
                    if i == 1 { crate::neon::play(rt, r, st.bg(sec), on); gfx::svg(rt, icon, x + (d - 18.0) / 2.0, ry + (52.0 - 18.0) / 2.0 + up, 18.0, st.col(rgba(255, 255, 255, 1.0))); } else { crate::neon::dart(rt, r, i == 0, st.col(acc), on); }
                    end(rt, sc);
                    continue;
                }
                let rad = st.rad(d / 2.0);
                if i == 1 { gfx::fill(rt, r, rad, st.bg(acc)); gfx::ring_box(rt, r, rad, 2.0, rgba(0, 0, 0, 0.4)); st.border(rt, r, rad, None); } else { gfx::fill(rt, r, rad, st.bg(hex(if on { "#ffffff26" } else { "#ffffff14" }, 1.0))); st.border(rt, r, rad, Some(hex(if on { "#ffffff3d" } else { "#ffffff24" }, 1.0))); }
                let is = if d < 40.0 { 16.0 } else { 18.0 }; // (the small queue button's icon: 16px)
                gfx::svg(rt, icon, x + (d - is) / 2.0, ry + (52.0 - is) / 2.0 + up, is, st.col(rgba(255, 255, 255, 1.0)));
                end(rt, sc);
            }
            // volume: its own row, centred under the buttons and mirrored round the middle like the rest: a quiet speaker
            // (click: mute; crossed out when muted), the slider, a loud speaker (click: all the way up)
            // (Headline: at the right end of the buttons' row)
            let (px, mid) = if head { (px, ry + 26.0) } else if stage { from(4, 'r', (px0, ry0 + 52.0 + 10.0 + 12.0, pw0, 24.0)) } else { (px0, row_y(1, ry0 + 52.0 + 10.0 + 12.0)) };
            let sw = 140.0;
            let vw = 24.0 + 8.0 + sw + 8.0 + 24.0;
            let vx = if head { px + pw0 - vw } else { px + pw0 / 2.0 - vw / 2.0 };
            let (sx, rx) = (vx + 24.0 + 8.0, vx + 24.0 + 8.0 + sw + 8.0);
            let ic = |h: Hit| rgba(255, 255, 255, if hv == Some(h) { 1.0 } else { 0.7 });
            { let p = part("volicon", "#hero-np .vol-low", "Quiet speaker (mute)", rect(vx, mid - 12.0, 24.0, 24.0), 6.0);
              hits.push((p.vis, Hit::Mute));
              let c = D2D1_COLOR_F { a: ic(Hit::Mute).a, ..p.st.col(ic(Hit::Mute)) };
              gfx::svg(rt, SPEAKER, vx + 2.0, mid - 10.0, 20.0, c);
              if self.song.get("muted").truthy() { gfx::svg_stroke(rt, MUTED_X, vx + 2.0, mid - 10.0, 20.0, 2.2, c); }
              p.end(rt); }
            { let p = part("volicon", "#hero-np .vol-high", "Loud speaker (full volume)", rect(rx, mid - 12.0, 24.0, 24.0), 6.0);
              hits.push((p.vis, Hit::Vol)); // (a click there is past the slider's end, so 100%)
              let c = D2D1_COLOR_F { a: ic(Hit::Vol).a, ..p.st.col(ic(Hit::Vol)) };
              gfx::svg(rt, SPEAKER, rx + 2.0, mid - 10.0, 20.0, c); gfx::svg(rt, WAVES, rx + 2.0, mid - 10.0, 20.0, c);
              p.end(rt); }
            let p_vol = part("volume", "#hero-np .vol", "Volume slider", rect(sx - 2.0, mid - 10.0, sw + 4.0, 20.0), 0.0);
            hits.push((p_vol.vis, Hit::Vol));
            self.vol_track = { let t = crate::neditor::seen(rt, rect(sx, mid, sw, 1.0)).0; (t.left, t.right - t.left) }; // (where it is seen: dragging it reads the screen)
            let v = self.vol_now();
            let scy = mid; // the slider's middle line
            let thumb = sx + 5.5 + (sw - 11.0) * v; // Edge's own slider: a 3px track the full width, an 11px white knob
            gfx::fill(rt, rect(sx, scy - 1.5, sw, 3.0), 1.5, rgba(255, 255, 255, 0.19));
            gfx::fill(rt, rect(sx, scy - 1.5, thumb - sx, 3.0), 1.5, p_vol.st.col(acc));
            gfx::circle(rt, thumb, scy, 5.5, hex("#fcfcfc", 1.0));
            p_vol.end(rt);
            if head { let q = |k: &str| self.has("queue") && self.queue_style() == k; head_row = Some((mid, mid_x + 26.0 + 10.0 + 40.0 + if q("round") { 50.0 } else { 0.0 } + 24.0, vx - 24.0 - if q("volume") { 46.0 } else { 0.0 })); }
            // (Headline: the Up next line at the left end of the buttons' row, its words at the margin)
            let (npx, nw, next_at) = if head { (px, (pw0 / 2.0 - 120.0).min(520.0), ry + 11.0) } else { let q = ry0 + 52.0 + 10.0 + 24.0 + 12.0; if stage { let (x, y) = from(5, 'r', (px0, q, pw0, 30.0)); (x, pw0, y) } else { (px0, pw0, next_y(q)) } };
            let next_x = |qw: f32, flat: bool| if head { npx - if flat { 12.0 } else { 0.0 } } else { npx + (nw - qw) / 2.0 };
            // the Up next line: a pill centred 12px under the buttons, "≡ Up next  Title · Artist" (cut with … to fit)
            if np_line && self.beta("nextsong") && !self.queue_list.is_empty() {
                // look switch "Up next shows the next song": "Next", its small cover (queue covers on), its name and, dimmer,
                // the artist, cut with … to the player's width; the same click as the pill (nothing known: the pill, below)
                let qy = next_at;
                let (t, a) = &self.queue_list[0];
                let lab = gfx::line(&f.np_next, "Next", 100.0, 12.0, 0.0);
                let pic = self.next_pic.2.as_ref();
                let fixed = 24.0 + lab.as_ref().map_or(0.0, |l| l.width + 10.0) + if pic.is_some() { 30.0 } else { 0.0 };
                let room = (nw - fixed).max(20.0);
                let tl = gfx::line(&f.np_next_b, t, room, 12.0, 0.0);
                let tw = tl.as_ref().map_or(0.0, |l| l.width);
                let al = (!a.is_empty() && room - tw - 8.0 > 30.0).then(|| gfx::line(&f.np_next, a, room - tw - 8.0, 12.0, 0.0)).flatten();
                let qw = fixed + tw + al.as_ref().map_or(0.0, |l| 8.0 + l.width);
                let qr = sn(rect(next_x(qw, true), qy, qw, 30.0));
                let p_q = part("upnext", "#hero-np .np-next", "Up next", qr, 15.0);
                hits.push((p_q.vis, Hit::Queue));
                let on = hv == Some(Hit::Queue);
                if on { gfx::fill(rt, qr, p_q.st.rad(15.0), hex("#ffffff14", 1.0)); }
                let dim = p_q.st.col(hex(if on { "#d6d6dc" } else { "#a3a3ab" }, 1.0));
                let mut x = qr.left + 12.0;
                if let Some(l) = &lab { gfx::text(rt, l, x, qy + 9.0, dim); x += l.width + 10.0; }
                if let Some(b) = pic { gfx::draw_rounded(rt, b, sn(rect(x, qy + 4.0, 22.0, 22.0)), 5.0); x += 30.0; }
                if let Some(l) = &tl { gfx::text(rt, l, x, qy + 9.0, p_q.st.col(hex("#e4e4e8", 1.0))); x += tw + 8.0; }
                if let Some(l) = &al { gfx::text(rt, l, x, qy + 9.0, dim); }
                p_q.end(rt);
            } else if np_line && (!self.queue_next.is_empty() || (self.queue_blind && self.queue_miss >= 3 && self.spotify_song())) { // (nothing queued: no pill at all)
                let qy = next_at;
                let lab = gfx::line(&f.np_next, "Up next", 200.0, 12.0, 0.0);
                let lw = lab.as_ref().map_or(0.0, |l| l.width);
                let room = nw - 2.0 - 24.0 - 14.0 - 8.0 - lw - 8.0;
                // (Spotify open but unreadable for a while: say what to do; a click offers the restart)
                let hint = self.queue_next.is_empty() && self.queue_blind && self.queue_miss >= 3 && self.spotify_song();
                let name = if hint { gfx::line(&f.np_next, "restart Spotify once to see it", room.max(10.0), 12.0, 0.0) } else { if self.queue_next.is_empty() { gfx::line(&f.np_next, "Nothing queued", room.max(10.0), 12.0, 0.0) } else { gfx::line(&f.np_next_b, &self.queue_next, room.max(10.0), 12.0, 0.0) } };   // (an empty queue: a short dim line, so the pill is not just its label)
                let qw = 2.0 + 24.0 + 14.0 + 8.0 + lw + name.as_ref().map_or(0.0, |n| 8.0 + n.width);
                let qr = sn(rect(next_x(qw, false), qy, qw, 30.0));
                let p_q = part("upnext", "#hero-np .np-next", "Up next", qr, 15.0);
                hits.push((p_q.vis, Hit::Queue));
                let on = hv == Some(Hit::Queue);
                gfx::fill(rt, qr, p_q.st.rad(15.0), hex(if on { "#ffffff14" } else { "#ffffff0a" }, 1.0)); gfx::border(rt, qr, p_q.st.rad(15.0), hex("#ffffff12", 1.0));
                let c = p_q.st.col(hex(if on { "#d6d6dc" } else { "#a3a3ab" }, 1.0));
                let mut x = qr.left + 13.0;
                gfx::svg(rt, QUEUE, x, qy + 8.0, 14.0, c); x += 14.0 + 8.0;
                if let Some(l) = &lab { gfx::text(rt, l, x, qy + 9.0, c); x += lw + 8.0; }
                if let Some(n) = &name { gfx::text(rt, n, x, qy + 9.0, if hint || self.queue_next.is_empty() { c } else { p_q.st.col(hex("#e4e4e8", 1.0)) }); }
                p_q.end(rt);
            }
            end(rt, sc_np);
            if st_np.hidden() || st_hero.hidden() { hits.retain(|x| x.1 != Hit::Cover); } // (Cover and Stage: the cover goes with them but stands outside their boxes, so nhome.rs would leave its click area)
        }
        end(rt, sc_hero);
        // Output and Mic: "🔈 OUTPUT Headphones ▾", on a pill
        let (pkx, pky) = if wide { from(if stage { 3 } else { 1 }, if stage { 'l' } else { 'r' }, (kx, sd.picks, kw, picks_h)) } else { (kx, at[1]) };
        if picks && (compact || head) { // (Headline: always this quiet way, beside the volume: boxed pills alone at the top looked left over)
            // an icon and the device's name each, small and dim (the mic crossed out while muted); a click opens the same menu
            let items: Vec<(Hit, Line)> = [(show_out, Hit::Out, &self.out_name), (show_mic, Hit::Mic, &self.mic_name)].into_iter().filter(|i| i.0)
                .filter_map(|(_, h, n)| gfx::line(&f.artist, if n.is_empty() { "\u{2026}" } else { n }, head_row.map_or((kw / 2.0 - 50.0).max(40.0), |(_, l, r)| ((r - l - if show_out && show_mic { 30.0 } else { 0.0 }) / if show_out && show_mic { 2.0 } else { 1.0 } - 25.0).max(40.0)), lu(18.2), 0.0).map(|l| (h, l))).collect();
            // (each gets the same room, the wider one's, with its icon and name centred in it: the row is the same on both
            // sides of the middle whatever the two names are)
            let cell = items.iter().map(|i| 25.0 + i.1.width).fold(0.0f32, f32::max);
            let total = cell * items.len() as f32 + 30.0 * items.len().saturating_sub(1) as f32;
            let (mut x0, y) = head_row.map_or((pkx + (kw - total) * ka, pky), |(mid, _, r)| (r - total, mid - 14.0)); // (Headline: ending just before the volume)
            for (hit, l) in &items {
                let x = x0 + (cell - 25.0 - l.width) / 2.0;
                let mic = *hit == Hit::Mic;
                let (st, r) = ed("picker", if mic { "#mic-btn" } else { "#out-btn" }, if mic { "Mic" } else { "Output" }, rect(x - 10.0, y, 25.0 + l.width + 20.0, 28.0));
                let sc = begin(rt, &st, r);
                hits.push((st.vis(r), *hit));
                let on = hv == Some(*hit);
                if on { gfx::fill(rt, sn(r), 14.0, hex("#ffffff12", 1.0)); }
                st.decor_r(rt, r, 14.0);
                let c = if on { gfx::c_text() } else { gfx::c_dim() };
                if mic {
                    let off = self.song.get("micMuted").truthy();
                    gfx::svg_stroke(rt, MIC, x, y + 5.0, 18.0, 1.7, D2D1_COLOR_F { a: if off { 0.55 } else { 1.0 }, ..c });
                    if off { gfx::svg_stroke(rt, "M4 4l16 16", x, y + 5.0, 18.0, 1.9, c); }
                } else {
                    gfx::svg(rt, SPEAKER, x, y + 5.0, 18.0, c);
                    if self.song.get("muted").truthy() { gfx::svg_stroke(rt, MUTED_X, x, y + 5.0, 18.0, 2.0, c); } else { gfx::svg(rt, WAVES, x, y + 5.0, 18.0, c); }
                }
                gfx::text(rt, l, x + 25.0, y + (28.0 - lu(18.2)) / 2.0, st.col(c));
                end(rt, sc);
                x0 += cell + 30.0;
            }
        } else if picks {
            let total: f32 = if made.len() == 2 { 2.0 * same + 12.0 } else { made.iter().map(wid).sum::<f32>() };
            let (mut x, mut y) = (if stage { pkx + (kw - same) / 2.0 } else { pkx + (kw - total) * ka }, pky);
            let top = 12.0;
            for (n, m) in made.iter().enumerate() {
                let bw = if made.len() == 2 || stage { same } else { wid(m) };
                let wr = wrapped[n].as_ref();
                let name_w = wr.map_or(m.1.width, |w| w.0.width);
                let inset = (bw - (wid(m) - m.1.width + name_w)) / 2.0; // (the words centred in a wider pill)
                let bh = pick_row; // (both the height of the taller, so a wrapped one beside a one-line one is not out of line)
                let mid = (bh - pick_h) / 2.0; // (a wrapped one: the one-line parts in its middle)
                let hit = if btns[n].0 == "MIC" { Hit::Mic } else { Hit::Out };
                let on = hv == Some(hit);
                let up = lift(hit);
                let (st, _) = ed("picker", if hit == Hit::Mic { "#mic-btn" } else { "#out-btn" }, if hit == Hit::Mic { "Mic" } else { "Output" }, rect(x, y, bw, bh));
                let sc = begin(rt, &st, rect(x, y, bw, bh));
                hits.push((st.vis(rect(x, y, bw, bh)), hit));
                let r = sn(rect(x, y + up, bw, bh));
                {
                    let rad = bh / 2.0;
                    if neon { crate::neon::pill(rt, r, acc, Some(sec), on); } else { gfx::fill(rt, r, rad, hex(if on { "#ffffff24" } else { "#ffffff14" }, 1.0)); gfx::border(rt, r, rad, if on { acc } else { hex("#ffffff14", 1.0) }); }
                    st.decor_r(rt, r, rad);
                }
                let by = y + up + mid;
                let pk = if hit == Hit::Mic { "#mic-btn" } else { "#out-btn" };
                { let p = part("pickicon", &format!("{pk} svg"), "Icon", rect(x + inset + pad, by + top + 1.5, 18.0, 18.0), 0.0); let c = p.st.col(acc);
                  if hit == Hit::Mic { gfx::svg_stroke(rt, MIC, x + inset + pad, by + top + 1.5, 18.0, 1.7, c); if self.song.get("micMuted").truthy() { gfx::svg_stroke(rt, "M4 4l16 16", x + inset + pad, by + top + 1.5, 18.0, 1.9, c); } }
                  else { gfx::svg(rt, SOUND, x + inset + pad, by + top + 1.5, 18.0, c); }
                  p.end(rt); }
                let mut cx = x + inset + pad + 28.0;
                { let p = part("picklabel", &format!("{pk} small"), "Label", rect(cx, by + top, m.0.width, 21.0), 0.0);
                  let l = p.st.line(&f.small, btns[n].0, 1000.0, lu(16.8), 1.44);
                  gfx::text(rt, l.as_ref().unwrap_or(&m.0), cx, by + top + (21.0 - lu(16.8)) / 2.0, p.st.col(gfx::c_dim())); p.end(rt); }
                cx += m.0.width + 10.0;
                { let p = part("pickname", &format!("{pk} b"), "Device name", rect(cx, y + up + top, name_w, bh - 2.0 * top - 1.0), 0.0);
                  let c = p.st.col(st.col(gfx::c_text()));
                  match wr { Some((l, _)) => gfx::text(rt, l, cx, y + up + top, c), None => { let l = p.st.line(&f.pick_b, &btns[n].1, 1000.0, 21.0, 0.0); gfx::text(rt, l.as_ref().unwrap_or(&m.1), cx, by + top, c) } }
                  p.end(rt); }
                cx += name_w + 10.0;
                { let p = part("pickarrow", &format!("{pk} i"), "Arrow", rect(cx, by + top, m.2.width, 21.0), 0.0); gfx::text(rt, &m.2, cx, by + top, p.st.col(st.col(gfx::c_text()))); p.end(rt); }
                end(rt, sc);
                if stage { y += bh + 12.0; } else { x += bw + 12.0; }
            }
        }
        // the widgets (weather, to-do, calendar) in their room under the pickers (nwidgets.rs)
        if wgt_h.is_some() {
            let caret = self.wg.typing.then(|| self.caret_at.elapsed().as_millis() / 530 % 2 == 0);
            let (wh, n0) = (self.wg.hover, self.wg.spots.len());
            let p = part("widget", "#widgets", "Widgets", rect(lx, at[2], lw, wgt_h.unwrap_or(0.0)), 0.0);
            self.wg.draw(rt, lx, at[2], lw, &wgt_on, acc, wh, caret);
            let (mx, my) = ((p.vis.right - p.vis.left) / lw, (p.vis.bottom - p.vis.top) / wgt_h.unwrap_or(1.0).max(1.0));
            let (dx, dy) = (p.vis.left - lx * mx, p.vis.top - at[2] * my); // (moved or resized: its click areas and the add box's caret go with it)
            for (i, s) in self.wg.spots.iter().enumerate().skip(n0) { hits.push((D2D_RECT_F { left: s.0.left * mx + dx, right: s.0.right * mx + dx, top: s.0.top * my + dy, bottom: s.0.bottom * my + dy }, Hit::Widget(i))); }
            if wgt_on.iter().any(|o| o == "todo") { self.wg.add_at = Some((dx * z, dy * z - sy, mx * z, my * z)); }
            p.end(rt);
        }

        // an app or game icon at (ix, iy); hovered it glows in the accent colour and grows a little (3%, looks.css
        // .app:hover img) from its middle
        let icon = |id: &str, ix: f32, iy: f32, side: f32, hit: Hit| {
            let lit = ht_of(hit);
            let grow = side * 0.03 * lit;
            let (ix, iy, sd) = (ix - grow / 2.0, iy - grow / 2.0, side + grow);
            if let Some(Some((b, sh))) = self.icons.get(id) {
                if let Some((s, pad)) = sh { if lit < 1.0 { gfx::draw(rt, s, rect(ix - pad, iy + 6.0 - pad, sd + 2.0 * pad, sd + 2.0 * pad), 1.0 - lit); } }
                if lit > 0.0 { for (g, pad) in self.hover_glows.get(id).map(|v| v.as_slice()).unwrap_or(&[]) { gfx::draw(rt, g, rect(ix - pad, iy - pad, sd + 2.0 * pad, sd + 2.0 * pad), lit); } }
                let r = if lit > 0.0 { rect(ix, iy, sd, sd) } else { sn(rect(ix, iy, side, side)) };
                if games.iter().any(|g| g == id) { gfx::draw_rounded(rt, b, r, 9.0); } else { gfx::draw(rt, b, r, 1.0); }
            }
        };
        let tile_of = |game: bool, i: usize, id: &str| (if game { "gametile" } else { "apptile" }, format!("{} > [data-id=\"{id}\"]", if game { "#games" } else { "#apps" }), self.home.get(if game { "games" } else { "apps" }).at(i).get("name").str().to_string());
        // bare icons from (x0, y), 6px apart, 13px of room round each, `n` to a line (the last one in the middle)
        let tiles = |hits: &mut Vec<(D2D_RECT_F, Hit)>, ids: &[String], side: f32, x0: f32, y: f32, game: bool, n: usize| {
            let t = side + 26.0;
            for (i, id) in ids.iter().enumerate() {
                let line = i / n; let left = if head { 0 } else { n - (ids.len() - line * n).min(n) }; // (Headline: every line starts at the margin)
                let (x, y) = (x0 + ((i % n) as f32 + left as f32 / 2.0) * (t + 6.0), y + line as f32 * (t + 6.0));
                let hit = if game { Hit::Game(i) } else { Hit::App(i) };
                let (g, el, name) = tile_of(game, i, id);
                let (st, tr) = ed(g, &el, &name, rect(x, y, t, t));
                let sc = begin(rt, &st, tr); st.decor_r(rt, tr, 16.0);
                hits.push((st.vis(tr), hit));
                icon(id, x + 13.0, y + 13.0 + lift(hit), side, hit);
                end(rt, sc);
                if hover_txt && ht_of(hit) > 0.0 { if let Some(l) = gfx::line(&f.g_name, &name, 400.0, lu(19.6), 0.0) { gfx::text(rt, &l, x + (t - l.width) / 2.0, y + 13.0 + side + 8.0, nv(hit, gfx::c_text())); } } // (bare icons: the name just under the hovered one)
            }
        };
        // Minimal: the app tiles, then the game tiles: icons only, centred, 6px apart (a line above each row)
        let row = |hits: &mut Vec<(D2D_RECT_F, Hit)>, ids: &[String], side: f32, y: f32, game: bool| {
            let t = side + 26.0;
            let n = per(t).min(ids.len().max(1));
            let total = n as f32 * (t + 6.0) - 6.0;
            let x0 = home_x + (home_w - total) / 2.0;
            let lw = if split && !made.is_empty() && !compact { (same * made.len() as f32 + 12.0 * (made.len() - 1) as f32).min(home_w) } else { home_w }; // (Cover: the line as wide as Output and Mic, not the whole column)
            let lx = home_x + (home_w - lw) / 2.0;
            { let p = part("divider", if game { "#games hr" } else { "#apps hr" }, "Divider", rect(lx, y - 3.0, lw, 7.0), 0.0); gfx::fill(rt, sn(rect(lx, y, lw, 1.0)), 0.0, p.st.col(edge)); p.end(rt); }
            let y = y + 21.0;
            tiles(hits, ids, side, x0, y, game, n);
        };
        // "Games" over named tiles (.app: a 1px edge)
        let heading = |x: f32, y: f32, w: f32, t: &str| {
            let (st, hr) = ed("heading", &format!("#{} h2", t.to_lowercase()), &format!("{t} heading"), rect(x, y, w, hb - 8.0));
            let sc = begin(rt, &st, hr); st.decor(rt, hr);
            { let p = part("divider", &format!("#{} hr", t.to_lowercase()), "Divider", rect(x, y - 3.0, w, 7.0), 0.0); gfx::fill(rt, sn(rect(x, y, w, 1.0)), 0.0, p.st.col(edge)); p.end(rt); }
            if let Some(l) = st.line(&f.h2_q, t, w, lu(19.6), 0.28) { gfx::text(rt, &l, x, y + 21.0, st.col(gfx::c_dim())); }
            end(rt, sc);
        };
        let names = |key: &str| -> Vec<String> { self.home.get(key).arr().iter().map(|a| a.get("name").str().to_string()).collect() };
        let ay = at[3];
        if wide {
            tiles(&mut hits, &apps, app_side, sd.apps.0, ay, false, apps_n);
            if one_row && !apps.is_empty() { let p = part("divider", "#apps hr", "Divider", rect(sd.apps.0 - 24.0, ay + 13.0, 7.0, app_side), 0.0); gfx::fill(rt, sn(rect(sd.apps.0 - 21.0, ay + 17.0, 1.0, app_side - 8.0)), 0.0, p.st.col(edge)); p.end(rt); }
        }
        else if minimal { if !apps.is_empty() { row(&mut hits, &apps, app_side, ay, false); } }
        else if !apps.is_empty() {
            // the apps as a bar of bare icons along the bottom (10px round each, 6 apart; 10px 14px inside the bar)
            let t = app_side + 22.0;
            let n = bar_n as f32;
            let bw = n * t + (n - 1.0).max(0.0) * 6.0 + 30.0;
            let (bx0, bw0) = (if split { home_x } else { pg_x }, bar_w); // (Cover: centred in the right column, under the games)
            let r = sn(rect(bx0 + (bw0 - bw) / 2.0, ay, bw, bar_h));
            let p_bar = part("tilebar", "#apps.bar", "App bar", r, 24.0);
            if split { p_bar.st.decor_r(rt, r, 24.0); } else { gfx::fill(rt, r, p_bar.st.rad(24.0), hex("#141417cc", 1.0)); gfx::border(rt, r, p_bar.st.rad(24.0), edge); } // (Cover: no dark box behind the apps)
            for (i, id) in apps.iter().enumerate() {
                let line = i / bar_n; let left = bar_n - (apps.len() - line * bar_n).min(bar_n); // (a last line not full: in the middle)
                let (x, ay, hit) = (r.left + 15.0 + ((i % bar_n) as f32 + left as f32 / 2.0) * (t + 6.0), ay + line as f32 * (t + 6.0), Hit::App(i));
                let (g, el, name) = tile_of(false, i, id);
                let (st, tr) = ed(g, &el, &name, rect(x, ay + 11.0, t, t));
                let sc = begin(rt, &st, tr); st.decor_r(rt, tr, 16.0);
                hits.push((st.vis(tr), hit));
                icon(id, x + 11.0, ay + 22.0 + lift(hit), app_side, hit);
                end(rt, sc);
                if hover_txt && ht_of(hit) > 0.0 { if let Some(l) = gfx::line(&f.g_name, &name, 400.0, lu(19.6), 0.0) { gfx::text(rt, &l, x + (t - l.width) / 2.0, ay + 22.0 + app_side + 8.0, nv(hit, gfx::c_text())); } } // (the bar's icons: the name just under the hovered one, in the bar's bottom room; above, it sat over the row above)
            }
            p_bar.end(rt);
        }
        if show_games {
            let y = at[4];
            // one game's tile with covers on: its picture inside the 1px edge, cut to the tile's corners; or its icon (and name)
            let ctile = |hits: &mut Vec<(D2D_RECT_F, Hit)>, i: usize, r: D2D_RECT_F, named: bool| {
                let hit = Hit::Game(i);
                let (g, el, name) = tile_of(true, i, &games[i]);
                let (st, r) = ed(g, &el, &name, r);
                let sc = begin(rt, &st, r);
                hits.push((st.vis(r), hit));
                let up = if named { lift(hit) } else { 0.0 };
                let r = D2D_RECT_F { top: r.top + up, bottom: r.bottom + up, ..r };
                if named { st.decor_r(rt, sn(r), 16.0); }
                match self.hd.cover_bmps.get(&games[i]).and_then(|c| c.1.as_ref()) {
                    Some(b) => gfx::draw_rounded(rt, b, sn(D2D_RECT_F { left: r.left + 1.0, top: r.top + 1.0, right: r.right - 1.0, bottom: r.bottom - 1.0 }), 15.0),
                    None if cards => {
                        let c = self.hd.tints.get(&games[i]).and_then(|c| c.as_ref()).map_or(rgba(0x5a, 0x5a, 0x66, 1.0), |c| hex(&format!("#{c}"), 1.0));
                        let shade = |m: f32| D2D1_COLOR_F { r: c.r * m + 0.03, g: c.g * m + 0.03, b: c.b * m + 0.035, a: 1.0 }; // (dark enough for the icon to stand out)
                        gfx::linear(rt, sn(D2D_RECT_F { left: r.left + 1.0, top: r.top + 1.0, right: r.right - 1.0, bottom: r.bottom - 1.0 }), 15.0, shade(0.42), shade(0.13), 0.0);
                        let (cx, cw, ch) = ((r.left + r.right) / 2.0, r.right - r.left, r.bottom - r.top);
                        let side = if minimal { (cw * 0.34).clamp(40.0, 96.0) } else { 52.0 };
                        icon(&games[i], cx - side / 2.0, r.top + (ch - side) / 2.0 - 10.0, side, hit);
                        if let Some(l) = gfx::line(&f.g_name, self.home.get("games").at(i).get("name").str(), cw - 20.0, lu(19.6), 0.0) { gfx::text(rt, &l, cx - l.width / 2.0, r.bottom - 12.0 - lu(19.6), nv(hit, st.col(gfx::c_text()))); }
                    }
                    None => {
                        let name = if named { self.home.get("games").at(i).get("name").str().to_string() } else { String::new() };
                        let nl = (!name.is_empty()).then(|| gfx::line(&f.g_name, &name, r.right - r.left - 16.0, lu(19.6), 0.0)).flatten();
                        let ch = 52.0 + nl.as_ref().map_or(0.0, |_| 8.0 + lu(19.6));
                        let (cx, ty) = ((r.left + r.right) / 2.0, (r.top + r.bottom - ch) / 2.0);
                        icon(&games[i], cx - 26.0, ty, 52.0, hit);
                        if let Some(l) = nl { gfx::text(rt, &l, cx - l.width / 2.0, ty + 60.0, nv(hit, st.col(gfx::c_text()))); }
                    }
                }
                end(rt, sc);
            };
            if covers && minimal {
                { let p = part("divider", "#games hr", "Divider", rect(home_x, y - 3.0, home_w, 7.0), 0.0); gfx::fill(rt, sn(rect(home_x, y, home_w, 1.0)), 0.0, p.st.col(edge)); p.end(rt); }
                let mut ry = y + 21.0;
                for (ids, rw0, rh) in &cov_rows {
                    let mut x = home_x + (home_w - rw0) / 2.0;
                    for &i in ids { ctile(&mut hits, i, rect(x, ry, cov_w[i], *rh), false); x += cov_w[i] + 6.0; }
                    ry += rh + 6.0;
                }
            } else if covers {
                let cw = cols_c as f32 * 144.0 - 12.0; let x0 = if head { home_x } else { gx + (gw - cw) / 2.0 }; let hb = if wide { 0.0 } else { hb };
                if !wide { heading(x0, y, cw, "Games"); } // (over the covers left edge, not the grid's)
                for i in 0..games.len() { ctile(&mut hits, i, rect(x0 + (i % cols_c) as f32 * 144.0, y + hb + (i / cols_c) as f32 * 210.0, 132.0, 198.0), true); }
            } else if wide { tiles(&mut hits, &games, app_side, sd.games.0, y, true, games_n); } else if minimal { row(&mut hits, &games, 40.0, y, true); } else if split { row(&mut hits, &games, 48.0, y, true); } else {
                heading(gx, y, gw, "Games");
                let nm = names("games");
                for (i, id) in games.iter().enumerate() {
                    let r0 = rect(gx + (i % cols_g) as f32 * (tw_g + 12.0), y + hb + (i / cols_g) as f32 * 78.0, tw_g, 66.0);
                    let hit = Hit::Game(i);
                    let (g, el, name) = tile_of(true, i, id);
                    let (st, b0) = ed(g, &el, &name, r0);
                    let sc = begin(rt, &st, b0);
                    hits.push((st.vis(b0), hit));
                    let up = lift(hit);
                    st.decor_r(rt, sn(D2D_RECT_F { top: b0.top + up, bottom: b0.bottom + up, ..b0 }), 16.0);
                    { let p = part("tileicon", &format!("{el} img"), "Icon", rect(r0.left + 15.0, r0.top + 13.0 + up, 40.0, 40.0), 0.0); icon(id, r0.left + 15.0, r0.top + 13.0 + up, 40.0, hit); p.end(rt); }
                    { let p = part("tilename", &format!("{el} span"), "Name", rect(r0.left + 67.0, r0.top + (66.0 - lu(19.6)) / 2.0 + up, tw_g - 82.0, lu(19.6)), 0.0);
                      let own = if p.st.font(&f.g_name).is_some() { &p.st } else { &st };
                      // (a long name wraps onto a second line, still centred in the tile, before it is cut with "...")
                      let gf = own.font(&f.g_name); let gf = gf.as_ref().unwrap_or(&f.g_name); let glh = (lu(19.6) * gf.size / f.g_name.size).floor().max(1.0);
                      if let Some((l, nl)) = nm.get(i).and_then(|n| gfx::lines(gf, n, tw_g - 82.0, glh, 0.0, 2)) { gfx::text(rt, &l, r0.left + 67.0, r0.top + (66.0 - nl as f32 * glh) / 2.0 + up, nv(hit, p.st.col(st.col(gfx::c_text())))); }
                      p.end(rt); }
                    end(rt, sc);
                }
            }
        }

        // the folder button: a pill with the folder icon and its name
        if !self.off("folders") && !folder.is_empty() {
            if let Some(l) = gfx::line(&f.body, &folder, 1000.0, lu(22.4), 0.0) {
                let bw = 1.0 + 12.0 + 18.0 + 8.0 + l.width + 16.0 + 1.0;
                let up = lift(Hit::Folder);
                let (st, r0) = ed("folderbtn", "#folders .pill", "Folder button", sn(rect(if wide { sd.folder.0 } else { lx + (lw - bw) / 2.0 }, at[5], bw, 2.0 + 18.0 + lu(22.4))));
                let sc = begin(rt, &st, r0);
                let r = D2D_RECT_F { top: r0.top + up, bottom: r0.bottom + up, ..r0 };
                let rad = st.rad((r.bottom - r.top) / 2.0);
                hits.push((st.vis(r0), Hit::Folder));
                let on = hv == Some(Hit::Folder);
                let (pill_bg, pill_edge) = if split || wide { ("#ffffff14", "#ffffff14") } else { (lk.pill_bg, lk.pill_edge) }; // (Cover: glass like Output and Mic, not a dark pill)
                let bg = if on { if pill_bg == "#ffffff14" { hex("#ffffff24", 1.0) } else { hover_bg } } else { hex(pill_bg, 1.0) };
                if neon { crate::neon::pill(rt, r, acc, None, on); } else { gfx::fill(rt, r, rad, st.bg(bg)); st.border(rt, r, rad, Some(if on { acc } else { hex(pill_edge, 1.0) })); }
                gfx::svg(rt, FOLDER, r.left + 13.0, r.top + 10.0 + (lu(22.4) - 18.0) / 2.0, 18.0, acc);
                let l = st.line(&f.body, &folder, 1000.0, lu(22.4), 0.0).unwrap_or(l);
                gfx::text(rt, &l, r.left + 39.0, r.top + 10.0, st.col(gfx::c_text()));
                end(rt, sc);
            }
        }
        // the files: icons only, the name under the one the mouse is on
        if files_h > 0.0 {
            let (t, n) = (FILE + 26.0, files_n); let y0 = if wide { sd.files + at[3] - fin[3] } else { at[5] + fold_h + fold_gap };
            let (x0, count) = (if head { home_x - 13.0 } else { home_x + (home_w - n as f32 * (t + 6.0) + 6.0) / 2.0 }, files_on + more_files.is_some() as usize);
            for i in 0..count {
                let line = i / n; let left = if head { 0 } else { n - (count - line * n).min(n) };
                let (x, y) = (x0 + ((i % n) as f32 + left as f32 / 2.0) * (t + 6.0), y0 + line as f32 * (t + 6.0));
                if i == files_on { // "+12" and "Less"
                    let r = sn(rect(x + 8.0, y + 13.0, t - 16.0, FILE)); let on = ht_of(Hit::MoreFiles);
                    hits.push((r, Hit::MoreFiles)); gfx::fill(rt, r, 12.0, hex("#ffffff14", 1.0)); if on > 0.0 { gfx::fill(rt, r, 12.0, hex("#ffffff14", on)); }
                    if let Some(l) = more_files.as_ref().and_then(|m| gfx::line(&f.g_name, m, t, lu(19.6), 0.0)) { gfx::text(rt, &l, (r.left + r.right - l.width) / 2.0, (r.top + r.bottom - lu(19.6)) / 2.0, gfx::c_text()); }
                    continue;
                }
                let (id, hit) = (&files[i], Hit::File(i)); let name = self.home.get("files").at(i).get("name").str();
                let (st, tr) = ed("apptile", &format!("#files > [data-id=\"{id}\"]"), name, rect(x, y, t, t));
                let sc = begin(rt, &st, tr); st.decor_r(rt, tr, 16.0); hits.push((st.vis(tr), hit));
                icon(id, x + 13.0, y + 13.0 + lift(hit), FILE, hit); end(rt, sc);
                if ht_of(hit) > 0.0 && !self.beta("nohovername") { if let Some(l) = gfx::line(&f.g_name, name, 400.0, lu(19.6), 0.0) { let mut c = gfx::c_text(); c.a *= ht_of(hit); gfx::text(rt, &l, x + (t - l.width) / 2.0, y + 13.0 + FILE + 4.0, c); } }
            }
        }
        gfx::shift(rt, 0.0, 0.0); unsafe { rt.PopAxisAlignedClip(); } super::CLIP.with(|v| v.set(None));
        let onscreen = |r: D2D_RECT_F| D2D_RECT_F { left: r.left * z, top: r.top * z - sy, right: r.right * z, bottom: r.bottom * z - sy };
        crate::neditor::place_hits(&mut hits[n0..], &ed_spots.borrow()[e0..], onscreen); // (...each where it, or the thing it belongs to, is seen)
        clip_hits(&mut hits, n0, 68.0, h - self.bottom_pad);
    }
    // Home at rest (look switch "rest"): the big clock and the date in the middle, and under them the song with its cover, small
    pub(super) fn draw_rest(&self, rt: &ID2D1RenderTarget, f: &Fonts, w: f32, h: f32, acc: D2D1_COLOR_F) {
        let h = h - self.bottom_pad;
        let neon = gfx::neon_style(&self.s);
        let acc = if neon { gfx::bright(&self.s) } else { acc };
        let px = (w * 0.11).clamp(96.0, 190.0); // (a tenth of the screen's width: 150 at 1366, 190 from 1728 on)
        let made = |f: &Font, weight: i32, size: f32| crate::neditor::made(&f.family, weight, size).unwrap_or_else(|| f.clone());
        let (cf, df, tf, af) = (made(&f.clock, f.clock.weight, px), made(&f.body, f.body.weight, 20.0), made(&f.body, 600, 20.0), made(&f.body, 400, 15.0));
        let now = local_time();
        let ch = CLOCK_LH * px / 120.0;
        let song = self.song.get("title").truthy() && !self.off("music");
        let mut y = ((h - ch - 8.0 - 28.0 - if song { 56.0 + 64.0 } else { 0.0 }) / 2.0).max(16.0);
        if let Some(l) = gfx::line(&cf, &clock_text(&now, self.s.get("clock24").truthy()), 4000.0, ch, CLOCK_LS * px / 120.0) { let x = (w - l.width) / 2.0; if neon { crate::neon::glow(rt, &l, x, y, acc, px); } gfx::text(rt, &l, x, y, gfx::c_text()); }
        y += ch + 8.0;
        if let Some(l) = gfx::line(&df, &date_text(&now), w - 80.0, 28.0, 0.0) { gfx::text(rt, &l, (w - l.width) / 2.0, y, soft()); }
        y += 28.0 + 56.0;
        if !song { return; }
        // the cover 64 wide, 16 from the words; both together in the middle
        let cover = self.cover.as_ref().or(self.dock_cover.as_ref()).or(self.media_cover.as_ref());
        let lead = if cover.is_some() { 64.0 + 16.0 } else { 0.0 };
        let room = (w * 0.6 - lead).max(200.0);
        let (t, a) = (gfx::line(&tf, self.song.get("title").str(), room, 26.0, 0.0), gfx::line(&af, self.song.get("artist").str(), room, 20.0, 0.0));
        let tw = t.as_ref().map_or(0.0, |l| l.width).max(a.as_ref().map_or(0.0, |l| l.width));
        let x = (w - lead - tw) / 2.0;
        if let Some(b) = cover { gfx::draw_rounded(rt, b, rect(x.round(), y.round(), 64.0, 64.0), 10.0); }
        if let Some(l) = &t { gfx::text(rt, l, x + lead, y + 8.0, gfx::c_text()); }
        if let Some(l) = &a { gfx::text(rt, l, x + lead, y + 8.0 + 26.0 + 2.0, if neon { gfx::second(&self.s) } else { soft() }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn song_names_fit() {
        // short: one big line; longer: smaller; longer still: two lines (Headline) smaller (Stage); never wider than the room
        let st = crate::neditor::Sty::of(&J::Null, "", "");
        let f = |t: &str, two: bool| { let (l, n, lh) = if two { fit_title(&st, t, 1190.0, 136.0, 104.0, 72.0) } else { fit_title(&st, t, 420.0, 48.0, 32.0, 32.0) }.unwrap(); assert!(l.width <= if two { 1190.0 } else { 420.0 }, "{t}"); (n, lh) };
        assert_eq!(f("Nights", true), (1, 143.0)); assert_eq!(f("Nights", false), (1, 50.0));
        assert_eq!(f("Everything In Its Right Place", true).0, 2);
        let long = "A very long song name that goes on and on ".repeat(5);
        assert_eq!(f(&long, true), (2, 76.0)); assert_eq!(f(&long, false), (2, 34.0));
        assert!((stage_off(1808.0) - 597.0).abs() < 0.01);
    }
}
