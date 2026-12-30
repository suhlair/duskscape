// ---- the Music page (music.css .media): split out of nhome.rs's draw_all; same numbers, same order.
use super::*;

impl Home {
    pub(super) fn draw_music(&mut self, fr: &Frame, hits: &mut Vec<(D2D_RECT_F, Hit)>) {
        let Frame { rt, f, acc, w, h, k, hv, styles, ed_spots, .. } = *fr;
        let acc = if gfx::neon() { gfx::bright(&self.s) } else { acc }; // (Style "Neon": its shapes in the bright colour)
        let sn = |r: D2D_RECT_F| gfx::snap(r, k);
        let lift = |hit: Hit| fr.lift(hit);
        let ed = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F| crate::neditor::spot(rt, styles, ed_spots, group, el, name, r);
        let part = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32| crate::neditor::part(rt, styles, ed_spots, group, el, name, r, rad);
        use crate::neditor::{begin, end};
        let page_in = |on: bool| fr.page_in(on);
        page_in(true);
        // (flyinpages: from off screen, in turn: the cover from the left, the title and artist from the right, then the time row and the buttons from below; `go(i)` moves what is drawn next)
        let fly = self.fly_pages();
        let none = !self.song.get("title").truthy();
        let ph = h - self.bottom_pad;
        let side = self.media_side(w, h); // (the cover's)
        let mw = (w - 112.0).min(700.0 + side);
        let mx = (w - mw) / 2.0;
        let go = |i: usize, y: f32| { let o = if fly == 0.0 { 0.0 } else { (1.0 - crate::anim::after(("page.fly", i), [0.0, 0.15, 0.22, 0.35, 0.42][i], 0.45, 0.9)) * fly };
            match i { 0 => fr.shift(-o * (mx + side + 40.0), fr.pg_dy), 1 | 2 => fr.shift(o * (w - mx - side - 56.0 + 40.0), fr.pg_dy), _ => fr.shift(0.0, fr.pg_dy + o * (h - y + 40.0)) } }; // (each starts 40px past the screen's edge; y: where that part lands)
        let tw = mw - side - 56.0;
        let title = if none { "Nothing playing".to_string() } else { self.song.get("title").str().to_string() };
        let artist = if none { String::new() } else { let a = self.song.get("artist").str(); if a.is_empty() { self.song.get("album").str().to_string() } else { a.to_string() } };
        let tlh = lu(50.6); // 44px, line-height 1.15, at most two lines
        let (tl, tn) = gfx::lines(&f.m_title, &title, tw, tlh, -0.88, 2).map(|(l, n)| (Some(l), n as f32)).unwrap_or((None, 1.0));
        let alh = lu(30.8);
        let col_h = 2.0 * tlh + 8.0 + alh + 30.0 + 25.0 + 14.0 + 68.0; // title, artist, the time row, the buttons
        let row_h = col_h.max(side);
        let my = (10.0 + ((ph - 34.0) - row_h) / 2.0).max(10.0); // the page's padding: 10 above, 24 below
        // the cover and its shadow
        go(0, my + (row_h - side) / 2.0);
        let cy = my + (row_h - side) / 2.0;
        let off = if self.beta("nowplaying") { 30.0 } else { 10.0 };
        let (st_mp, mp_r) = ed("music", "#p-media", "Music player", rect(mx, my, mw, row_h));
        let sc_mp = begin(rt, &st_mp, mp_r); st_mp.decor_r(rt, mp_r, 22.0);
        let p_cov = part("cover", "#p-media .np-art", "Album cover", rect(mx, cy, side, side), 22.0);
        let cr = { let g = side * 0.03 * crate::anim::enter("cover.in", 0.5, 1.0).1; sn(rect(mx + g, cy + g, side - 2.0 * g, side - 2.0 * g)) }; // (a new song's cover grows the last 3%, as on Home)
        self.rings_at((p_cov.vis.left + p_cov.vis.right) / 2.0, (p_cov.vis.top + p_cov.vis.bottom) / 2.0, p_cov.vis.right - p_cov.vis.left, w, h, false);
        if self.beta("visualizer") || self.no_cover() { self.bars(rt, cr, p_cov.st.rad(22.0), acc); self.mid_vinyl(rt, cr, none, k, acc); } // (look switch "visualizer": bars instead of the cover)
        else if self.beta("vinyl") { gfx::vinyl(rt, if none { None } else { self.label(rt, side * 0.72, k) }.as_ref(), cr, self.spin(), if gfx::neon() { acc } else { hex("#ffffff1f", 1.0) }); } // (look switch "vinyl": a record, the cover its label)
        else if gfx::neon() { crate::neon::cover(rt, if none { None } else { self.media_cover.as_ref() }, cr, acc, gfx::second_now()); } else { // (Style "Neon": the cut-corner cover, as on Home)
        if crate::nink::on(&self.s, false) && crate::nink::edge(&self.s) { if !p_cov.st.hidden() && !st_mp.hidden() { let (at, z) = crate::neditor::seen(rt, cr); self.light_at(at, p_cov.st.rad(22.0) * z, w, h); } } // (a light round it instead of a shadow, where it shows: flying in, or moved in Edit look; none round a hidden cover)
        else if let Some((b, pad)) = &self.media_shadow { gfx::draw(rt, b, rect(mx - pad, cy + off - pad, side + 2.0 * pad, side + 2.0 * pad), 1.0); }
        gfx::fill(rt, cr, p_cov.st.rad(22.0), hex("#1c1c21", 1.0));
        if let (Some(b), false) = (&self.media_cover, none) { gfx::draw_rounded(rt, b, cr, p_cov.st.rad(22.0)); }
        }
        p_cov.end(rt);
        // the song
        go(1, my + (row_h - col_h) / 2.0);
        let tx = mx + side + 56.0;
        let ty = my + (row_h - col_h) / 2.0 + (2.0 - tn) * tlh; // room for two title lines is always kept and a one-line title sits at its bottom, so the artist, bar and buttons never move between songs
        { let (st, r) = ed("songtitle", "#p-media .np-title", "Song title", rect(tx, ty, tw, tn * tlh)); let sc = begin(rt, &st, r); st.decor(rt, r);
          let own = st.font(&f.m_title).and_then(|fo| gfx::lines(&fo, &title, tw, st.lh(&f.m_title, tlh), -0.88, 2).map(|x| x.0));
          if let Some(l) = own.as_ref().or(tl.as_ref()) { gfx::text(rt, l, tx, ty, st.col(gfx::c_text())); } end(rt, sc); }
        go(2, ty + tn * tlh + 8.0);
        { let (st, r) = ed("songartist", "#p-media .np-artist", "Song artist", rect(tx, ty + tn * tlh + 8.0, tw, alh)); let sc = begin(rt, &st, r); st.decor(rt, r);
          if let Some(l) = st.line(&f.m_artist, &artist, tw, alh, 0.0) { gfx::text(rt, &l, tx, ty + tn * tlh + 8.0, st.col(if gfx::neon() { gfx::second_now() } else { soft() })); } end(rt, sc); }
        // the time row: position, the bar (7px), length
        go(3, ty + tn * tlh + 8.0 + alh + 30.0);
        let y0 = ty + tn * tlh + 8.0 + alh + 30.0;
        let dur = if none { 0.0 } else { self.song.get("dur").num() as f32 };
        let ran = if self.song.get("playing").truthy() { self.song_at.elapsed().as_secs_f32() } else { 0.0 };
        let pos = if none { 0.0 } else { self.seek_pos((self.song.get("pos").num() as f32 + ran).min(dur), dur) };
        let tlh2 = lu(19.6);
        let (lp, ld) = (gfx::line(&f.m_time, &mmss(pos), 200.0, tlh2, 0.0), gfx::line(&f.m_time, &mmss(dur), 200.0, tlh2, 0.0));
        let (pw, dw) = (lp.as_ref().map_or(0.0, |l| l.width), ld.as_ref().map_or(0.0, |l| l.width));
        for (el, name, x, wd, secs) in [("#p-media .pos", "Time played", tx, pw, pos), ("#p-media .dur", "Song length", tx + tw - dw, dw, dur)] {
            let p = part("songtime", el, name, rect(x, y0, wd, 25.0), 0.0);
            if let Some(l) = p.st.line(&f.m_time, &mmss(secs), 200.0, tlh2, 0.0) { gfx::text(rt, &l, x, y0 + (25.0 - tlh2) / 2.0, p.st.col(soft())); }
            p.end(rt);
        }
        let (bx, bw) = (tx + pw + 10.0, (tw - pw - dw - 20.0).max(0.0));
        hits.push((rect(bx, y0, bw, 25.0), Hit::Seek));
        { let p = part("progress", "#p-media .seek", "Progress bar", rect(bx, y0, bw, 25.0), 0.0); seek_bar(rt, bx, y0 + 12.5, bw, 7.0, if dur > 0.0 { pos / dur } else { 0.0 }, p.st.col(acc)); p.end(rt); }
        // the buttons (54px, play 68px, 16px apart, 24px icons), and the volume at the right
        go(4, y0 + 25.0 + 14.0);
        let y1 = y0 + 25.0 + 14.0;
        let mut bxs = vec![(54.0, PREV, Hit::Prev), (68.0, if !none && self.song.get("playing").truthy() { PAUSE } else { PLAY }, Hit::Toggle), (54.0, NEXT, Hit::Next)];
        if self.has("queue") && (self.queue_style() != "line" || !self.queue_list.is_empty()) { bxs.push((54.0, QUEUE, Hit::Queue)); } // (as on Home: the line goes away with nothing queued; an icon always shows, as its list is only read at the click)
        let mut x = tx;
        for (i, (d, icon, hit)) in bxs.iter().enumerate() {
            let up = lift(*hit);
            let b0 = rect(x, y1 + (68.0 - d) / 2.0, *d, *d);
            let (st, _) = ed("musicbtn", &format!("#p-media .ctl > button:nth-of-type({})", i + 1), ["Previous song", "Play or pause", "Next song", "Up next"][i.min(3)], b0);
            let sc = begin(rt, &st, b0);
            let r = sn(rect(x, y1 + (68.0 - d) / 2.0 + up, *d, *d));
            hits.push((st.vis(b0), *hit));
            let on = hv == Some(*hit);
            if on { let (gx, gy, g) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, d / 2.0 + 16.0); gfx::radial(rt, rect(gx - g, gy - g, 2.0 * g, 2.0 * g), gx, gy, g, g, D2D1_COLOR_F { a: if i == 1 { 0.55 } else { 0.4 }, ..acc }, 1.0); }
            let rad = st.rad(d / 2.0);
            let sharp = gfx::neon() && i < 3; // (Style "Neon": a diamond to play, darts for previous and next)
            if sharp { if i == 1 { crate::neon::play(rt, D2D_RECT_F { left: r.left + 6.0, top: r.top + 6.0, right: r.right - 6.0, bottom: r.bottom - 6.0 }, st.bg(gfx::second_now()), on); } else { crate::neon::dart(rt, D2D_RECT_F { left: r.left + 6.0, top: r.top + 6.0, right: r.right - 6.0, bottom: r.bottom - 6.0 }, i == 0, st.col(acc), on); } }
            else if i == 1 { gfx::fill(rt, r, rad, st.bg(acc)); gfx::ring_box(rt, r, rad, 2.0, rgba(0, 0, 0, 0.4)); st.border(rt, r, rad, None); } else { gfx::fill(rt, r, rad, st.bg(hex(if on { "#ffffff26" } else { "#ffffff14" }, 1.0))); st.border(rt, r, rad, Some(hex(if on { "#ffffff3d" } else { "#ffffff24" }, 1.0))); }
            if !sharp || i == 1 { gfx::svg(rt, icon, x + (d - 24.0) / 2.0, r.top + (d - 24.0) / 2.0, 24.0, st.col(rgba(255, 255, 255, 1.0))); }
            end(rt, sc);
            x += d + 16.0;
        }
        let sw = (tw - (x - tx - 16.0) - 16.0 - 52.0).clamp(60.0, 200.0); // narrower when the buttons would reach the speaker (small screens)
        let sx = tx + tw - 2.0 - sw; // the range input: up to 200 wide with the web engine's 2px margin round it
        let vx = sx - 2.0 - 10.0 - 36.0;
        let vcy = y1 + 34.0;
        if vx >= x - 16.0 { // (a narrow screen: no volume here rather than one lying over the buttons and taking their clicks)
            hits.push((rect(vx, vcy - 18.0, 36.0, 36.0), Hit::Mute));
            hits.push((rect(sx - 2.0, vcy - 10.0, sw + 4.0, 20.0), Hit::Vol));
            { let p = part("volicon", "#p-media .vol-low", "Speaker (mute)", rect(vx, vcy - 18.0, 36.0, 36.0), 8.0);
              let c = p.st.col(rgba(255, 255, 255, 1.0));
              gfx::svg(rt, SPEAKER, vx + 8.0, vcy - 10.0, 20.0, c);
              if self.song.get("muted").truthy() { gfx::svg_stroke(rt, MUTED_X, vx + 8.0, vcy - 10.0, 20.0, 2.2, c); } else { gfx::svg(rt, WAVES, vx + 8.0, vcy - 10.0, 20.0, c); }
              p.end(rt); }
            let p_vol = part("volume", "#p-media .vol", "Volume slider", rect(sx - 2.0, vcy - 10.0, sw + 4.0, 20.0), 0.0);
            self.vol_track = { let t = crate::neditor::seen(rt, rect(sx, vcy, sw, 1.0)).0; (t.left, t.right - t.left) };
            let v = self.vol_now();
            let thumb = sx + 5.5 + (sw - 11.0) * v;
            gfx::fill(rt, rect(sx, vcy - 1.5, sw, 3.0), 1.5, rgba(255, 255, 255, 0.19));
            gfx::fill(rt, rect(sx, vcy - 1.5, thumb - sx, 3.0), 1.5, p_vol.st.col(acc));
            gfx::circle(rt, thumb, vcy, 5.5, hex("#fcfcfc", 1.0));
            p_vol.end(rt);
        }
        end(rt, sc_mp);
        page_in(true);
    }
}
