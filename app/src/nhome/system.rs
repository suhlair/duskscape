// ---- the System page (each card is text on a thin line at its left; system.js, extras.js): split out of nhome.rs's draw_all; same numbers, same order.
use super::*;

impl Home {
    pub(super) fn draw_system(&mut self, fr: &Frame, mut hits: &mut Vec<(D2D_RECT_F, Hit)>) {
        let Frame { rt, f, lk, acc, w, h, k, hv, hover_bg, styles, ed_spots, .. } = *fr;
        let sn = |r: D2D_RECT_F| gfx::snap(r, k);
        let ed = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F| crate::neditor::spot(rt, styles, ed_spots, group, el, name, r);
        let part = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32| crate::neditor::part(rt, styles, ed_spots, group, el, name, r, rad);
        use crate::neditor::{begin, end};
        use crate::anim;
        let page_in = |on: bool| fr.page_in(on);
        let shift = |dx: f32, dy: f32| fr.shift(dx, dy);
        let st = &self.stats;
        let mut cards: Vec<(String, String, String, Option<f32>, Option<(usize, &str, bool)>)> = vec![]; // label, number, note, bar %, button
        let num = |k: &str| st.get(k).num();
        // (a meter's number and bar glide to each new reading over 0.4s: anim.rs)
        let glide = |k: &str| anim::to(("sys", k), num(k) as f32, 0.4);
        let num = |k: &str| if matches!(k, "cpu" | "ram" | "gpu" | "gpuTemp") { glide(k).round() as f64 } else { num(k) };
        cards.push(("Processor".into(), format!("{}%", num("cpu")), "in use right now".into(), Some(glide("cpu")), None));
        cards.push(("Memory".into(), format!("{}%", num("ram")), format!("{} of {} GB", fmt_num(num("ramGb")), num("ramTotal")), Some(glide("ram")), Some((0, "What's using it", true))));
        if st.get("gpu") != &J::Null {
            cards.push(("Graphics card".into(), format!("{}%", num("gpu")), "in use right now".into(), Some(glide("gpu")), None));
            if st.get("gpuTemp") != &J::Null { cards.push(("Graphics temperature".into(), format!("{}°C", num("gpuTemp")), if num("gpuTemp") >= 85.0 { "running hot".into() } else { "normal".into() }, Some(glide("gpuTemp")), None)); } // (no reading, e.g. "N/A": no card, not a false 0°C)
        }
        // two drives or more: one card listing them all ("Storage", no button), or with "onedrive" one drive at a time, picked by letter
        let drives = self.drives.arr();
        let (many, one) = (drives.len() > 1, self.beta("onedrive"));
        let shown = self.drive.min(drives.len().saturating_sub(1));
        if many && !one { cards.push(("Storage".into(), String::new(), String::new(), None, None)); }
        else if many {
            let d = &drives[shown];
            let (free, total) = (d.get("free").num(), d.get("total").num());
            cards.push((format!("Storage ({})", d.get("d").str()), format!("{free} GB"), format!("free of {total} GB"), Some((100.0 * (total - free) / total) as f32), Some((1, "View storage", true))));
        } else if num("diskTotal") > 0.0 {
            let used = num("diskTotal") - num("diskFree");
            cards.push(("Storage (C:)".into(), format!("{} GB", num("diskFree")), format!("free of {} GB", num("diskTotal")), Some((100.0 * used / num("diskTotal")) as f32), Some((1, "View storage", true))));
        }
        let bc = self.bin.get("count").num();
        cards.push(("Recycle Bin".into(), if self.bin == J::Null { "…".into() } else { gb(self.bin.get("bytes").num()) },
            if self.bin == J::Null { "checking".into() } else if bc > 0.0 { format!("{} item{}", bc, if bc == 1.0 { "" } else { "s" }) } else { "empty".into() }, None,
            (bc > 0.0).then_some((2, if self.sys_sure.as_ref().is_some_and(|s| s.0 == Hit::SysBtn(2)) { "Sure? Click again" } else { "Empty it" }, false))));
        let show_temp = self.has("temp"); let show_kill = self.has("kill"); let show_notes = self.has("notes");
        // each card (looks.css, extras.css .card): a thin line at its left
        let (pt, pl, pr, pb) = (14.0, 29.0, 28.0, 14.0);
        // .card small: 12px spaced .14em in capitals
        let (lab_h, lab_ls) = (16.8, 1.68);
        let big_h = lu(f.s_big.size * 1.15);
        let bar_h = 6.0;
        let head = pt + lab_h + 6.0 + big_h + 2.0 + 20.0; // a card down to the end of its note
        // the grid: 1100 wide at most, 3 columns 18 apart; rows as tall as their tallest card; centred in the page
        let (view_t, view_b) = (68.0, h - self.bottom_pad - if self.dock_shown() { 64.0 + 14.0 } else { 0.0 });
        let sw = (w - 112.0).min(1100.0);
        let sx = 56.0 + (w - 112.0 - sw) / 2.0;
        let cw = (sw - 36.0) / 3.0;
        let drives_h = pt + lab_h + 10.0 + drives.len() as f32 * 44.0 - 12.0 + pb; // the drive list: rows 44 apart, the last one 32 high
        let card_h = |c: &(String, String, String, Option<f32>, Option<(usize, &str, bool)>)| if c.0 == "Storage" { drives_h } else { head + if c.3.is_some() { 10.0 + bar_h } else { 0.0 }
            + c.4.map_or(0.0, |b| 10.0 + if b.2 { 34.2 } else { 42.4 }) + pb };
        let rows: Vec<f32> = cards.chunks(3).map(|r| r.iter().map(card_h).fold(0.0, f32::max)).collect();
        // the extras under them (#sys-extra, 3 columns): Quick notes (two wide), Old temp files (one), Open apps (two), in that order
        let temp_h = head + if self.temp.get("count").num() > 0.0 { 10.0 + 42.4 } else { 0.0 } + pb;
        let notes_h = pt + lab_h + 10.0 + 96.0 + pb;
        // Open apps: up to five whole rows (a sixth cut in half looked broken); on a short screen fewer, so the card is never cut off, and a "+N more" line says the rest are under the wheel
        let mut n_show = self.procs.len().min(5);
        let (mut list_h, mut kill_h, mut ex_rows, mut total);
        loop {
            list_h = if self.procs.is_empty() { 20.0 } else { n_show as f32 * 58.2 - 2.0 }; // (empty: room for the one dim line)
            kill_h = pt + lab_h + 20.0 + 10.0 + list_h + pb + if self.procs.len() > n_show { 22.0 } else { 0.0 };
            ex_rows = Vec::<(Vec<(u8, usize, usize)>, f32)>::new(); // per row: (what, column, columns wide), its height
            let mut col = 3;
            for (kd, span, eh) in [(0u8, 2usize, notes_h, show_notes), (1, 1, temp_h, show_temp), (2, 2, kill_h, show_kill)].into_iter().filter(|e| e.3).map(|e| (e.0, e.1, e.2)) {
                if col + span > 3 { ex_rows.push((vec![], 0.0)); col = 0; }
                let r = ex_rows.last_mut().unwrap(); r.0.push((kd, col, span)); r.1 = r.1.max(eh); col += span;
            }
            total = rows.iter().sum::<f32>() + 18.0 * (rows.len() - 1) as f32 + ex_rows.iter().map(|r| 18.0 + r.1).sum::<f32>();
            if total + 34.0 <= view_b - view_t || n_show <= 2 { break; }
            n_show -= 1;
        }
        if self.hd.page != self.page { self.hd = HomeD { page: self.page.clone(), covers: std::mem::take(&mut self.hd.covers), cover_bmps: std::mem::take(&mut self.hd.cover_bmps), tints: std::mem::take(&mut self.hd.tints), ..HomeD::default() }; }
        self.hd.max = (total + 34.0 - (view_b - view_t)).max(0.0); // (taller than the room: it scrolls, as the page did)
        let mut y = (view_t + 10.0 + ((view_b - view_t - 34.0) - total) / 2.0).max(view_t + 10.0) - self.hd.at;
        let n0 = hits.len();
        unsafe { rt.PushAxisAlignedClip(&rect(0.0, view_t, w, view_b - view_t), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); }
        page_in(true);
        let line = hex(lk.edge, 1.0);
        let fly = self.fly_pages();
        let boxit = |r: D2D_RECT_F| { // (a dark sheet behind each: white words straight on a bright album background were hard to read)
            gfx::fill(rt, sn(r), 14.0, hex("#0a0b0e8c", 1.0)); gfx::fill(rt, sn(rect(r.left, r.top, 1.0, r.bottom - r.top)), 0.0, line)
        };
        let label = |s: &str, x: f32, y: f32, wd: f32, st: &crate::neditor::Sty| if let Some(l) = st.line(&f.s_label, &s.to_uppercase(), wd, lab_h, lab_ls) { gfx::text(rt, &l, x, y, st.col(gfx::c_dim())); };
        let btn = |hits: &mut Vec<(D2D_RECT_F, Hit)>, text: &str, x: f32, y: f32, small: bool, hit: Hit| {
            let fnt = if small { &f.s_btn } else { &f.body };
            let tw = gfx::width(fnt, text, 0.0);
            let (bw, bh) = if small { (tw + 28.0 + 2.0, 34.2) } else { (tw + 32.0 + 2.0, 42.4) };
            hits.push((sn(rect(x, y, bw, bh)), hit));
            let on = hv == Some(hit);
            let r = sn(rect(x, y, bw, bh));
            if small { gfx::fill(rt, r, 12.0, hex(if on { "#ffffff1a" } else { "#ffffff0d" }, 1.0)); gfx::border(rt, r, 12.0, if on { D2D1_COLOR_F { a: 0.6, ..acc } } else { hex("#ffffff17", 1.0) }); }
            else { gfx::fill(rt, r, 12.0, if on { hover_bg } else { hex("#17171b", 1.0) }); gfx::border(rt, r, 12.0, if on { acc } else { line }); }
            if let Some(l) = gfx::line(fnt, text, 1000.0, if small { lu(18.2) } else { lu(22.4) }, 0.0) { gfx::text(rt, &l, x + if small { 15.0 } else { 17.0 }, y + if small { 8.0 } else { 10.0 }, gfx::c_text()); }
        };
        // (flyinpages: a card at the left flies in from the left, one at the right from the right, one in the middle from below, row after row)
        let go = |i: usize, col: usize, span: usize, x: f32, y: f32| { let i = i.min(5); match (col, col + span) { (0, _) => fr.shift(-fly_page(fly, i, x + span as f32 * (cw + 18.0) + 40.0), fr.pg_dy), (_, 3) => fr.shift(fly_page(fly, i, w - x + 40.0), fr.pg_dy), _ => fr.shift(0.0, fr.pg_dy + fly_page(fly, i, view_b - y + 40.0)) } };
        for (ri, row) in cards.chunks(3).enumerate() {
            for (ci, c) in row.iter().enumerate() {
                let x = sx + ci as f32 * (cw + 18.0);
                go(ri, ci, 1, x, y);
                let cel = format!(".card:nth-child({})", ri * 3 + ci + 1);
                let (st, cr) = ed("card", &cel, &c.0, rect(x, y, cw, rows[ri]));
                let sc = begin(rt, &st, cr);
                boxit(rect(x, y, cw, rows[ri])); st.decor(rt, cr);
                let (ix, iw) = (x + pl, cw - pl - pr);
                { let p = part("cardlabel", &format!("{cel} small"), "Label", rect(ix, y + pt, iw, lab_h), 0.0); label(&c.0, ix, y + pt, iw, &p.st); p.end(rt); }
                if c.0 == "Storage" {
                    for (i, d) in drives.iter().enumerate() {
                        let ry = y + pt + lab_h + 10.0 + i as f32 * 44.0;
                        let (free, total) = (d.get("free").num(), d.get("total").num());
                        let over = sn(rect(ix - 10.0, ry - 5.0, iw + 20.0, 42.0));
                        hits.push((over, Hit::Drive(i)));
                        if hv == Some(Hit::Drive(i)) { gfx::fill(rt, over, 12.0, hex("#ffffff0a", 1.0)); }
                        { let p = part("cardnote", &format!("{cel} p"), "Note", rect(ix, ry, iw, lu(19.6)), 0.0);
                          if let Some(l) = p.st.line(&f.s_note, d.get("d").str(), iw, lu(19.6), 0.0) { gfx::text(rt, &l, ix, ry, p.st.col(gfx::c_text())); }
                          if let Some(l) = p.st.line(&f.s_note, &format!("{free} GB free of {total} GB"), iw - 30.0, lu(19.6), 0.0) { gfx::text(rt, &l, ix + iw - l.width, ry, p.st.col(gfx::c_dim())); } p.end(rt); }
                        let p = part("cardbar", &format!("{cel} .bar"), "Bar", rect(ix, ry + 26.0, iw, bar_h), 0.0); meter_bar(rt, ix, ry + 26.0 + bar_h / 2.0, iw, bar_h, ((total - free) / total) as f32, p.st.col(acc)); p.end(rt);
                    }
                    end(rt, sc);
                    continue;
                }
                { let (sn_, nr) = ed("cardnum", &format!("{cel} b"), "Number", rect(ix, y + pt + lab_h + 6.0, iw, big_h)); let sc = begin(rt, &sn_, nr); sn_.decor(rt, nr);
                  if let Some(l) = sn_.line(&f.s_big, &c.1, iw, big_h, 0.0) { gfx::text(rt, &l, ix, y + pt + lab_h + 6.0, sn_.col(gfx::c_text())); } end(rt, sc); }
                { let p = part("cardnote", &format!("{cel} p"), "Note", rect(ix, y + head - 20.0, iw, lu(19.6)), 0.0);
                  if let Some(l) = p.st.line(&f.s_note, &c.2, iw, lu(19.6), 0.0) { gfx::text(rt, &l, ix, y + head - 20.0, p.st.col(gfx::c_dim())); } p.end(rt); }
                let mut cy = y + head;
                if let Some(pct) = c.3 { let p = part("cardbar", &format!("{cel} .bar"), "Bar", rect(ix, cy + 10.0, iw, bar_h), 0.0); meter_bar(rt, ix, cy + 10.0 + bar_h / 2.0, iw, bar_h, pct / 100.0, p.st.col(acc)); p.end(rt); cy += 10.0 + bar_h; }
                if let Some((i, t, small)) = c.4 {
                    let (bw, bh) = (gfx::width(if small { &f.s_btn } else { &f.body }, t, 0.0) + if small { 30.0 } else { 34.0 }, if small { 34.2 } else { 42.4 });
                    let p = part("cardbtn", &format!("{cel} button"), t, sn(rect(ix, cy + 10.0, bw, bh)), 12.0);
                    btn(&mut hits, t, ix, cy + 10.0, small, if i == 1 && many { Hit::Drive(shown) } else { Hit::SysBtn(i) });
                    p.end(rt);
                }
                if many && one && c.4.is_some_and(|b| b.0 == 1) { // the drive letters, at the right of the label's line
                    let used = gfx::width(&f.s_label, &c.0.to_uppercase(), lab_ls) + 8.0;
                    let right = x + cw - 10.0;
                    let pw = ((right - ix - used) / drives.len() as f32).min(22.0); // (a narrow card: tighter, and without the colon)
                    for (i, d) in drives.iter().enumerate() {
                        let pr_ = sn(rect(right - (drives.len() - i) as f32 * pw, y + pt + lab_h / 2.0 - 9.0, pw - 1.0, 18.0));
                        let t = if pw < 18.0 { d.get("d").str().trim_end_matches(':') } else { d.get("d").str() };
                        let (on, hot) = (i == shown, hv == Some(Hit::DrivePick(i)));
                        hits.push((pr_, Hit::DrivePick(i)));
                        if on || hot { gfx::fill(rt, pr_, 6.0, hex(if hot { "#ffffff1a" } else { "#ffffff0d" }, 1.0)); }
                        if let Some(l) = gfx::line(&f.g_tiny, t, 40.0, lu(16.8), 0.0) { gfx::text(rt, &l, pr_.left + (pr_.right - pr_.left - l.width) / 2.0, pr_.top + (18.0 - lu(16.8)) / 2.0, if on { acc } else { gfx::c_dim() }); }
                    }
                }
                end(rt, sc);
            }
            y += rows[ri] + 18.0;
        }
        for (ri, (row, rh)) in ex_rows.iter().enumerate() {
            for &(kd, col, span) in row {
                let x = sx + col as f32 * (cw + 18.0);
                go(rows.len() + ri, col, span, x, y);
                let kw = span as f32 * cw + (span - 1) as f32 * 18.0;
                let own_h = [notes_h, temp_h, kill_h][(kd as usize).min(2)]; // (each card as tall as its own content: one stretched to its neighbour's height had an empty lower half)
                let (st_x, xr) = ed("card", [".card.notes", ".card.temp", ".card.apps"][(kd as usize).min(2)], ["Quick notes", "Old temp files", "Open apps"][(kd as usize).min(2)], rect(x, y, kw, own_h));
                let sc_x = begin(rt, &st_x, xr);
                boxit(rect(x, y, kw, own_h)); st_x.decor(rt, xr);
                let (ix, iw) = (x + pl, kw - pl - pr);
                match kd {
                    0 => { // Quick notes: a text area 96 high (extras.css #notes), saved by itself as it is typed into
                        label("Quick notes", ix, y + pt, iw, &Default::default());
                        let nr = sn(rect(ix, y + pt + lab_h + 10.0, iw, 96.0));
                        hits.push((nr, Hit::Notes));
                        gfx::fill(rt, nr, 12.0, hex("#0e0e11", 1.0)); gfx::border(rt, nr, 12.0, if self.notes.focus { acc } else { line });
                        let caret = self.notes.focus.then(|| self.notes.field.blink());
                        self.notes.field.draw_text(rt, rect(nr.left + 13.0, nr.top + 11.0, iw - 26.0, 96.0 - 22.0), &f.body, acc, caret);
                    }
                    1 => {
                        label("Old temp files", ix, y + pt, iw, &Default::default());
                        let tc = self.temp.get("count").num();
                        if let Some(l) = gfx::line(&f.s_big, &if self.temp == J::Null { "…".to_string() } else { gb(self.temp.get("bytes").num()) }, iw, big_h, 0.0) { gfx::text(rt, &l, ix, y + pt + lab_h + 6.0, gfx::c_text()); }
                        let note = if self.temp == J::Null { "checking".to_string() } else { format!("{} files not touched for over a week", tc) };
                        if let Some(l) = gfx::line(&f.s_note, &note, iw, lu(19.6), 0.0) { gfx::text(rt, &l, ix, y + head - 20.0, gfx::c_dim()); }
                        if tc > 0.0 { btn(&mut hits, if self.sys_sure.as_ref().is_some_and(|s| s.0 == Hit::SysBtn(3)) { "Sure? Click again" } else { "Clear them" }, ix, y + head + 10.0, false, Hit::SysBtn(3)); }
                    }
                    _ => {
                        label("Open apps", ix, y + pt, iw, &Default::default());
                        if let Some(l) = gfx::line(&f.s_note, "Biggest first. End one that has frozen: unsaved work in it is lost.", iw, lu(19.6), 0.0) { gfx::text(rt, &l, ix, y + pt + lab_h, gfx::c_dim()); }
                        // the list: rows 56 high, 2 apart, scrolled by the wheel inside its 320px box
                        let (lx, ly, lw) = (ix - 10.0, y + pt + lab_h + 30.0, iw + 20.0 - 10.0);
                        let all_h = self.procs.len() as f32 * 58.2 - 2.0;
                        self.procs_max = (all_h - list_h).max(0.0);
                        let ps = self.procs_scroll.min(self.procs_max);
                        hits.push((rect(lx, ly, lw + 10.0, list_h), Hit::SysList));
                        unsafe { rt.PushAxisAlignedClip(&rect(lx, ly, lw + 10.0, list_h), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
                        for (i, p) in self.procs.iter().enumerate() {
                            let ry = ly + i as f32 * 58.2 - ps;
                            if ry + 56.2 < ly || ry > ly + list_h { continue; }
                            let rr = rect(lx, ry, lw, 56.2);
                            let stuck = !p.get("Responding").truthy();
                            let over = self.mouse.is_some_and(|(mx, my)| mx >= rr.left && mx < rr.right && my >= rr.top.max(ly) && my < rr.bottom.min(ly + list_h));
                            if over { gfx::fill(rt, rr, 12.0, hex("#ffffff0a", 1.0)); }
                            // End, then the memory, at the right
                            let eb = sn(rect(rr.right - 10.0 - 47.6, ry + (56.2 - 30.2) / 2.0, 47.6, 30.2));
                            let eh = Hit::SysEnd(i);
                            hits.push((D2D_RECT_F { top: eb.top.max(ly), bottom: eb.bottom.min(ly + list_h), ..eb }, eh));
                            let on = hv == Some(eh);
                            if stuck { gfx::fill(rt, eb, 9.0, acc); } else if on { gfx::fill(rt, eb, 9.0, hex("#ffffff14", 1.0)); }
                            gfx::border(rt, eb, 9.0, if stuck { acc } else { hex("#ffffff1f", 1.0) });
                            let end_t = if self.sys_sure.as_ref().is_some_and(|s| matches!(s.0, Hit::SysEnd(_)) && s.1 == p.get("Id").num()) { "Sure?" } else { "End" };
                            if let Some(l) = gfx::line(if stuck { &f.g_pill_on } else { &f.s_btn }, end_t, 100.0, lu(18.2), 0.0) { gfx::text(rt, &l, eb.left + (47.6 - l.width) / 2.0, eb.top + 6.0, gfx::c_text()); }
                            let ws = p.get("WorkingSet64").num();
                            let mem = if ws > 0.0 { gb(ws) } else { String::new() };
                            let mw = gfx::width(&f.g_tiny, &mem, 0.0);
                            if let Some(l) = gfx::line(&f.g_tiny, &mem, 200.0, lu(16.8), 0.0) { gfx::text(rt, &l, eb.left - 14.0 - mw, ry + (56.2 - lu(16.8)) / 2.0, gfx::c_dim()); }
                            // the program's name (and "Not responding"), its window's title under it
                            let nx = rr.left + 10.0; let nw = eb.left - 14.0 - mw - 14.0 - nx;
                            let name = { let d = p.get("Description").str(); if d.is_empty() { p.get("ProcessName").str().to_string() } else { d.to_string() } };
                            let ny = ry + (56.2 - 38.4) / 2.0;
                            if let Some(l) = gfx::line(&f.g_name, &name, if stuck { (nw - 115.0).max(20.0) } else { nw }, lu(19.6), 0.0) { // (stuck: room left for the red "Not responding")
                                gfx::text(rt, &l, nx, ny, gfx::c_text());
                                if stuck { if let Some(e) = gfx::line(&f.s_em, "Not responding", 200.0, lu(19.6), 0.0) { gfx::text(rt, &e, nx + l.width + 8.0, ny + l.baseline - e.baseline, hex("#ff6b7d", 1.0)); } }
                            }
                            if let Some(l) = gfx::line(&f.g_tiny, p.get("MainWindowTitle").str(), nw, lu(16.8), 0.0) { gfx::text(rt, &l, nx, ny + lu(19.6) + 2.0, gfx::c_dim()); }
                        }
                        unsafe { rt.PopAxisAlignedClip(); }
                        if self.procs.len() > n_show { if let Some(l) = gfx::line(&f.g_tiny, &format!("+{} more, scroll the list", self.procs.len() - n_show), iw, lu(16.8), 0.0) { gfx::text(rt, &l, ix, ly + list_h + 6.0, gfx::c_dim()); } }
                        if self.procs.is_empty() { if let Some(l) = gfx::line(&f.s_note, "No open windows", iw, lu(19.6), 0.0) { gfx::text(rt, &l, ix, ly, gfx::c_dim()); } }
                    }
                }
                end(rt, sc_x);
            }
            y += rh + 18.0;
        }
        unsafe { rt.PopAxisAlignedClip(); }
        clip_hits(&mut hits, n0, view_t, view_b);
        shift(0.0, 0.0);
        if self.dock_shown() { let vt = self.draw_dock(rt, w, h, acc, &mut hits, &styles, &ed_spots); self.vol_track = vt; }
    }
}
