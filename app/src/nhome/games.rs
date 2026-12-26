// ---- the Games page (games.css): split out of nhome.rs's draw_all; it draws with the same numbers, in the same order.
use super::*;

impl Home {
    pub(super) fn draw_games(&mut self, fr: &Frame, mut hits: &mut Vec<(D2D_RECT_F, Hit)>) {
        let Frame { rt, f, lk, acc, w, h, k, hv, hover_bg, edge, styles, ed_spots, .. } = *fr;
        let sn = |r: D2D_RECT_F| gfx::snap(r, k);
        let ht_of = |hit: Hit| fr.ht_of(hit);
        let ed = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F| crate::neditor::spot(rt, styles, ed_spots, group, el, name, r);
        let part = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32| crate::neditor::part(rt, styles, ed_spots, group, el, name, r, rad);
        use crate::neditor::{begin, end};
        let page_in = |on: bool| fr.page_in(on);
        let shift = |dx: f32, dy: f32| fr.shift(dx, dy);
        // ---- the Games page (games.css): the header, "Jump back in", then the posters and an "Add a game" tile. It
        // scrolls under the strip at the top (the wheel moves it; games_scroll).
        let list = self.lib_games();
        let icons = self.lib_icons();
        let (lx, lw, cols, cw) = Self::games_grid(w, icons);
        let (gap_x, gap_y) = if icons { (10.0, 14.0) } else { (18.0, 22.0) };
        let ph = if icons { cw } else { cw * 1.5 };
        let (view_t, view_b) = (68.0, h - self.bottom_pad - if self.dock_shown() { 64.0 + 14.0 } else { 0.0 }); // (above the music bar)
        let finding = !self.find.value.trim().is_empty();
        let recent = if finding { None } else { Self::recent(&list) }; // (searching: only the games that match)
        let item_h = ph + 8.0 + lu(19.6) + 2.0 + lu(16.8);
        let n = list.len();
        let rows = (n + !finding as usize + cols - 1) / cols; // (+1: the "Add a game" tile after the last game; not while searching)
        let grid_h = rows as f32 * item_h + gap_y * rows.saturating_sub(1) as f32;
        let rh = 40.4;
        let sorts: &[&str] = if self.beta("noplaytime") { &["Recently played", "A to Z", "Biggest"] } else { &["Recently played", "A to Z", "Biggest", "Most played"] };
        let groups: [(&[&str], usize, bool); 2] = [(&["Covers", "Icons"], icons as usize, true), (sorts, LIB_SORTS.iter().position(|s| *s == self.lib_sort).filter(|i| *i < sorts.len()).unwrap_or(0), false)];
        let pill_w = |s: &str, on: bool| gfx::width(if on { &f.g_pill_on } else { &f.body }, s, 0.0) + 28.0 + 2.0;
        let total: f32 = groups.iter().map(|(names, on, _)| names.iter().enumerate().map(|(i, s)| pill_w(s, i == *on)).sum::<f32>() + 8.0 * (names.len() - 1) as f32).sum::<f32>() + 16.0;
        let count = format!("{} {}", list.len(), if finding { "found" } else { "installed" });
        let head_r = lx + gfx::width(&f.g_h2, "Games ", -0.6) + 6.0 + gfx::width(&f.g_count, &count, 0.0); // (where the heading ends)
        let fw = 240.0; // the search box opened (a round button shut)
        let two_rows = lx + lw - total - 16.0 - fw < head_r + 24.0; // big text / small screen: the search would touch the heading
        let content = |hero: f32| 6.0 + 40.4 + 18.0 + if two_rows { rh + 10.0 } else { 0.0 } + if recent.is_some() { hero + 18.0 } else { 0.0 } + grid_h;
        // (only a little too tall, the last row's playtime cut off by the music bar: "Jump back in" gives up that much, so all of it shows without scrolling)
        let over = 10.0 + content(230.0) + 24.0 - (view_b - view_t);
        let hero_h = if over > 0.0 && over <= 60.0 { 230.0 - over.ceil() } else { 230.0 };
        let content = content(hero_h);
        self.games_max = (10.0 + content + 24.0 - (view_b - view_t)).max(0.0);
        let sy = { let off = crate::anim::glide("games.scroll"); self.wheeled |= off != 0.0; self.games_scroll.min(self.games_max) + off }; // (the wheel glides)
        let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(view_t), bottom: r.bottom.min(view_b), ..r }; // where it can be clicked
        unsafe { rt.PushAxisAlignedClip(&rect(0.0, view_t, w, view_b - view_t), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        page_in(true);
        // (flyinpages: the heading flies in from the left and the pills from the right, then "Jump back in" from the left and each row
        // of posters from the side opposite the one above; `go(i, from the left?)` moves what is drawn next)
        let fly = self.fly_pages();
        let go = |i: usize, left_side: bool| fr.shift(if left_side { -1.0 } else { 1.0 } * fly_page(fly, i, w - lx + 60.0), fr.pg_dy); // (60: its shadow too is off the screen at the start)
        go(0, true);
        let mut y = view_t + 10.0 + 6.0 - sy;
        // "Games  6 installed", then Covers | Icons and the order, at the right
        if let Some(l) = gfx::line(&f.g_h2, "Games", 1000.0, 30.0, -0.6) {
            let ty = y + (rh - 30.0) / 2.0;
            let (st, hr) = ed("heading", "#p-games h2", "Games heading", rect(lx, ty, l.width, 30.0));
            let sc = begin(rt, &st, hr); st.decor(rt, hr);
            gfx::text(rt, &l, lx, ty, st.col(gfx::c_dim()));
            end(rt, sc);
            let gap = gfx::width(&f.g_h2, "Games ", -0.6) - l.width + 6.0; // the space after the word, then 6px
            if let Some(c) = gfx::line(&f.g_count, &&count, 400.0, 30.0, 0.0) { let p = part("libcount", "#p-games .lib-count", "Games count", rect(lx + l.width + gap, ty, c.width, 30.0), 0.0); gfx::text(rt, &c, lx + l.width + gap, ty + l.baseline - c.baseline, p.st.col(gfx::c_dim())); p.end(rt); }
        }
        if two_rows { y += rh + 10.0; } // (the pills and the search on a row of their own)
        go(0, false);
        let mut x = lx + lw - total;
        let fw = fw.min(x - 16.0 - lx).max(rh); // (narrow screen: no further than the page's left edge)
        { // the search, left of the pills: a round magnifying glass that, clicked, grows leftwards into a box to type in
            let open = crate::anim::to("gfind", if self.find_on || finding { 1.0 } else { 0.0 }, 0.35);
            let fr_ = sn(rect(x - 16.0 - (rh + (fw - rh) * open), y, rh + (fw - rh) * open, rh));
            hits.push((vis(fr_), Hit::LibFind));
            let ho = ht_of(Hit::LibFind);
            gfx::fill(rt, fr_, rh / 2.0, crate::anim::mix(hex(lk.pill_bg, 1.0), hover_bg, ho));
            gfx::border(rt, fr_, rh / 2.0, if self.find_on { acc } else { crate::anim::mix(hex(lk.pill_edge, 1.0), acc, ho) });
            let lens = fr_.left + (rh - 18.0) / 2.0;
            gfx::svg_stroke(rt, crate::nsearch::LENS_C, lens, y + (rh - 18.0) / 2.0, 18.0, 2.2, gfx::c_text()); gfx::svg_stroke(rt, crate::nsearch::LENS_H, lens, y + (rh - 18.0) / 2.0, 18.0, 2.2, gfx::c_text());
            let tw = fr_.right - fr_.left - rh - 14.0;
            if tw > 30.0 { // (the words once there is room for them)
                unsafe { rt.PushAxisAlignedClip(&fr_, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
                self.find.draw_text(rt, rect(fr_.left + rh - 4.0, y + 9.0, tw, lu(22.4)), &f.body, acc, self.find_on.then(|| self.find.blink()));
                unsafe { rt.PopAxisAlignedClip(); }
            }
        }
        for (names, on, view) in groups {
            for (i, s) in names.iter().enumerate() {
                let lit = i == on;
                let pw = pill_w(s, lit);
                let hit = if view { Hit::LibView(i) } else { Hit::LibSort(i) };
                let r = sn(rect(x, y, pw, rh));
                hits.push((vis(r), hit));
                let pr = rh / 2.0;
                let pp = part("libpill", &format!(".lib .pill.{}", s.to_lowercase().replace(' ', "-")), s, r, pr);
                // (the accent moves over to the pill picked, and the one under the mouse lights, in a moment: anim.rs)
                let (lt, ho) = (crate::anim::to(("pill", hit), if lit { 1.0 } else { 0.0 }, 0.2), ht_of(hit));
                gfx::fill(rt, r, pr, crate::anim::mix(crate::anim::mix(hex(lk.pill_bg, 1.0), hover_bg, ho), acc, lt));
                gfx::border(rt, r, pr, crate::anim::mix(hex(lk.pill_edge, 1.0), acc, lt.max(ho)));
                if let Some(l) = gfx::line(if lit { &f.g_pill_on } else { &f.body }, s, 1000.0, lu(22.4), 0.0) { gfx::text(rt, &l, x + 15.0, y + 9.0, pp.st.col(gfx::c_text())); }
                pp.end(rt);
                x += pw + 8.0;
            }
            x += 8.0;
        }
        y += rh + 18.0;
        // "Jump back in": the last one played, on its own blurred cover
        go(1, true);
        if let Some(ri) = recent {
            let g = &list[ri];
            let (st_lh, hr) = ed("libhero", ".lib-hero", "Jump back in", sn(rect(lx, y, lw, hero_h)));
            let sc_lh = begin(rt, &st_lh, hr);
            let hr_r = st_lh.rad(18.0);
            gfx::fill(rt, hr, hr_r, hex("#0e0e11", 1.0));
            match self.hero_blur.as_ref().and_then(|b| b.1.as_ref()) {
                Some(b) => gfx::draw_rounded(rt, b, hr, hr_r),
                None => gfx::radial(rt, hr, hr.left, hr.top, lw * 0.8, 400.0, D2D1_COLOR_F { a: 0.45, ..acc }, 1.0),
            }
            st_lh.border(rt, hr, hr_r, Some(edge));
            let (pw, p_h) = ((hero_h - 44.0) / 1.5, hero_h - 44.0);
            let pr = sn(rect(hr.left + 23.0, hr.bottom - 23.0 - p_h, pw, p_h));
            if let Some(Some((b, pad))) = self.poster_shadows.get(&(((cw * k).round() as u32), ((ph * k).round() as u32), false)) { gfx::draw(rt, b, rect(pr.left - pad * pw / cw, pr.top + 10.0 - pad * pw / cw, pw + 2.0 * pad * pw / cw, p_h + 2.0 * pad * pw / cw), 1.0); }
            self.draw_poster(rt, g, pr, acc);
            let block = lu(18.2) + 4.0 + lu(35.7) + 14.0 + 46.4;
            let (tx, ty) = (pr.right + 22.0, hr.bottom - 23.0 - block);
            if let Some(l) = gfx::line(&f.artist, "Jump back in", lw, lu(18.2), 0.0) { gfx::text(rt, &l, tx, ty, rgba(255, 255, 255, 0.7)); }
            // at the right, so the banner is not three-quarters empty: when it was played and for how long, a number over its label
            let mut stats_left = hr.right; // (the name is cut before the stats start)
            if lw > 760.0 {
                let last = ago(g.last); let last = last.trim_start_matches("Played ");
                let mut rx = hr.right - 36.0;
                for (val, lab) in [(g.time.trim_end_matches(" played").to_string(), "played"), (last[..1].to_uppercase() + &last[1..], "last played")].into_iter().filter(|s| !s.0.is_empty() && g.last > 0.0) {
                    let (v, l) = (gfx::line(&f.g_h2, &val, 400.0, 36.0, -0.6), gfx::line(&f.artist, lab, 300.0, lu(18.2), 0.0));
                    let bw = v.as_ref().map_or(0.0, |v| v.width).max(l.as_ref().map_or(0.0, |l| l.width));
                    stats_left = rx - bw;
                    if let Some(v) = &v { gfx::text(rt, v, rx - v.width, hr.bottom - 30.0 - lu(18.2) - 4.0 - 36.0, gfx::c_text()); }
                    if let Some(l) = &l { gfx::text(rt, l, rx - l.width, hr.bottom - 30.0 - lu(18.2), rgba(255, 255, 255, 0.7)); }
                    rx -= bw + 44.0;
                }
            }
            if let Some(l) = gfx::line(&f.g_h3, &g.name, (stats_left - tx - 24.0).min(hr.right - tx - 24.0).max(40.0), lu(35.7), -0.68) { gfx::text(rt, &l, tx, ty + lu(18.2) + 4.0, gfx::c_text()); }
            if let Some(l) = gfx::line(&f.title, "Play", 200.0, lu(22.4), 0.0) {
                let br = sn(rect(tx, ty + lu(18.2) + 4.0 + lu(35.7) + 14.0, l.width + 54.0, 46.4));
                hits.push((vis(br), Hit::HeroPlay));
                if hv == Some(Hit::HeroPlay) { let (gx, gy) = ((br.left + br.right) / 2.0, (br.top + br.bottom) / 2.0); gfx::radial(rt, rect(br.left - 20.0, br.top - 20.0, br.right - br.left + 40.0, 86.4), gx, gy, (br.right - br.left) / 2.0 + 20.0, 43.0, D2D1_COLOR_F { a: 0.45, ..acc }, 1.0); }
                gfx::fill(rt, br, 12.0, acc);
                gfx::text(rt, &l, br.left + 27.0, br.top + 12.0, rgba(255, 255, 255, 1.0));
            }
            end(rt, sc_lh);
            y += hero_h + 18.0;
        }
        // the posters, then "Add a game"
        if n == 0 && finding { if let Some(l) = gfx::line(&f.body, &format!("No game called \u{201c}{}\u{201d}", self.find.value.trim()), lw, lu(22.4), 0.0) { gfx::text(rt, &l, lx, y + 20.0, gfx::c_dim()); } }
        for idx in 0..n {
            let (col, row) = (idx % cols, idx / cols);
            let (x, gy) = (lx + col as f32 * (cw + gap_x), y + row as f32 * (item_h + gap_y));
            go(2 + row.min(3), row % 2 == 1); // (each row of posters a step after the one above; past the fourth, with the fourth)
            if gy > view_b || gy + item_h < view_t { continue; }
            let hit = Hit::LibGame(idx);
            let on = hv == Some(hit);
            hits.push((vis(rect(x, gy, cw, item_h)), hit));
            let on_t = ht_of(hit);
            let pr = sn(rect(x, gy - 4.0 * on_t, cw, ph));
            let (name, small) = {
                let g = &list[idx];
                // under the name: its playtime if known; under the mouse, when it was played (or since when duskscape. has counted)
                (g.name.clone(), if self.lib_sort == "size" && g.size > 0.0 { gb(g.size) } else if g.time.is_empty() || (on && g.since.is_empty()) { ago(g.last) } else if on { g.since.clone() } else { g.time.clone() })
            };
            if icons { // .lib-grid.icons: the picture at 60% in the middle of its square, the name and line under it centred
                let s = cw * 0.6;
                let (cx, cy) = (x + cw / 2.0, gy + cw / 2.0);
                {
                    let id = &list[idx].id;
                    let s2 = s * (1.0 + 0.04 * on_t);
                    let r = rect(cx - s2 / 2.0, cy - s2 / 2.0, s2, s2);
                    match self.game_thumbs.get(id) {
                        Some(Some((b, sh))) => {
                            if on { if let Some((_, Some((g, pad)))) = self.thumb_glow.as_ref().filter(|t| &t.0 == id) { gfx::draw(rt, g, rect(r.left - pad * s2 / s, r.top - pad * s2 / s, s2 + 2.0 * pad * s2 / s, s2 + 2.0 * pad * s2 / s), 1.0); } }
                            else if let Some((sh, pad)) = sh { gfx::draw(rt, sh, rect(r.left - pad, r.top + 6.0 - pad, s + 2.0 * pad, s + 2.0 * pad), 1.0); }
                            if sh.is_some() { gfx::draw(rt, b, r, 1.0); } else { gfx::draw_rounded(rt, b, r, 16.0); } // (a cover: rounded corners)
                        }
                        _ => { gfx::fill(rt, r, 16.0, hex("#16161a", 1.0)); }
                    }
                }
                let tw = |l: &gfx::Line| x + (cw - l.width.min(cw)) / 2.0;
                if let Some(l) = gfx::line(&f.g_name, &name, cw, lu(19.6), 0.0) { gfx::text(rt, &l, tw(&l), gy + ph + 8.0, gfx::c_text()); }
                if let Some(l) = gfx::line(&f.g_tiny, &small, cw, lu(16.8), 0.0) { gfx::text(rt, &l, tw(&l), gy + ph + 8.0 + lu(19.6) + 2.0, soft()); }
                continue;
            }
            {
                if let Some(Some((b, pad))) = self.poster_shadows.get(&(((cw * k).round() as u32), ((ph * k).round() as u32), on)) { gfx::draw(rt, b, rect(pr.left - pad, pr.top + if on { 16.0 } else { 10.0 } - pad, cw + 2.0 * pad, ph + 2.0 * pad), 1.0); }
                let pp = part("poster", &format!(".poster[data-id=\"{}\"]", list[idx].id), &name, pr, 12.0);
                self.draw_poster(rt, &list[idx], pr, acc);
                pp.end(rt);
                if on { // the play button, bottom right
                    let (cx, cy) = (pr.right - 10.0 - 20.0, pr.bottom - 10.0 - 20.0);
                    gfx::circle(rt, cx, cy, 20.0, acc);
                    gfx::svg(rt, PLAY, cx - 9.0, cy - 9.0, 18.0, rgba(255, 255, 255, 1.0));
                }
            }
            { let p = part("postername", &format!(".lib-name[data-id=\"{}\"]", list[idx].id.as_str()), "Name", rect(x, gy + ph + 8.0, cw, lu(19.6)), 0.0);
              if let Some(l) = p.st.line(&f.g_name, &name, cw, lu(19.6), 0.0) { gfx::text(rt, &l, x, gy + ph + 8.0, p.st.col(gfx::c_text())); } p.end(rt); }
            { let sy = gy + ph + 8.0 + lu(19.6) + 2.0; let p = part("postersmall", &format!(".lib-sub[data-id=\"{}\"]", list[idx].id.as_str()), "Playtime", rect(x, sy, cw, lu(16.8)), 0.0);
              if let Some(l) = p.st.line(&f.g_tiny, &small, cw, lu(16.8), 0.0) { gfx::text(rt, &l, x, sy, p.st.col(soft())); } p.end(rt); } // (lighter than --dim: it sits on the blurred album background)
        }
        if !finding { // "Add a game": a dashed empty poster after the last game, a "+" in it and its name under it like a game's (any .exe or shortcut, the hub's picker)
            let (col, row) = (n % cols, n / cols);
            let (x, gy) = (lx + col as f32 * (cw + gap_x), y + row as f32 * (item_h + gap_y));
            go(2 + row.min(3), row % 2 == 1);
            hits.push((vis(rect(x, gy, cw, item_h)), Hit::LibAdd));
            let ho = ht_of(Hit::LibAdd);
            let r = sn(if icons { rect(x + cw * 0.2, gy + cw * 0.2 - 4.0 * ho, cw * 0.6, cw * 0.6) } else { rect(x, gy - 4.0 * ho, cw, ph) }); // (Icons: as big as a game's icon)
            let rad = if icons { 16.0 } else { 12.0 };
            gfx::fill(rt, r, rad, crate::anim::mix(hex("#ffffff0a", 1.0), hover_bg, ho));
            gfx::dashed(rt, r, rad, 1.5, crate::anim::mix(hex("#ffffff33", 1.0), acc, ho));
            let ps = (cw * 0.22).clamp(22.0, 40.0);
            gfx::svg_stroke(rt, PLUS, (r.left + r.right - ps) / 2.0, (r.top + r.bottom - ps) / 2.0, ps, 2.0, crate::anim::mix(gfx::c_dim(), gfx::c_text(), ho));
            if let Some(l) = gfx::line(&f.g_name, "Add a game", cw, lu(19.6), 0.0) { gfx::text(rt, &l, if icons { x + (cw - l.width) / 2.0 } else { x }, gy + ph + 8.0, gfx::c_text()); }
        }
        unsafe { rt.PopAxisAlignedClip(); }
        shift(0.0, 0.0); // (the music bar stays where it is)
        if self.dock_shown() { let vt = self.draw_dock(rt, w, h, acc, &mut hits, &styles, &ed_spots); self.vol_track = vt; }
    }
}
