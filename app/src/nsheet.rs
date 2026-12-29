// ---- perch2's closer looks from the System page, drawn natively (were pages\main\js\extras.js openSheet / openMemory /
// openStorage and css\system.css #sheet): a card over the page, dimmed behind. "What's using memory": the programs
// using the most (the hub's /memory, read again every 5s while open). "What's using D:": a drive's big folders (the hub's
// /storage, duskscape.exe's walk of the drive), clicked into, each with Open (shown in File Explorer).
use crate::gfx::{self, hex, rect, rgba, Font};
use crate::json::J;
use crate::nsearch::Action;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

const FOLDER: &str = "M3 6.5A1.5 1.5 0 0 1 4.5 5h4.6l2 2h8.4A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z";
const FILE: &str = "M6 3h8l5 5v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zm7 1.5V9h4.5z";

#[derive(Clone, PartialEq)]
enum Hit { Close, Again, Crumb(usize), Row(usize), Open(usize), End(usize), Card }
#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Mem, Disk }
struct Fonts { title: Font, btn: Font, sum: Font, wait: Font, name: Font, i: Font, size: Font, open: Font }
use crate::gfx::lu;
use crate::nhome::gb;

pub struct Sheet {
    pub open: Option<Kind>, pub drive: String, pub room: Option<(f64, f64)>, mem: J, disk: J, // drive: the one looked into; room: its (free, total) GB (None: stats' C: numbers)
    at: Vec<String>, waiting: bool, next_read: Instant, asking: bool,
    scroll: f32, scroll_max: f32, fonts: Option<Fonts>, spots: Vec<(D2D_RECT_F, Hit)>, pub mouse: Option<(f32, f32)>, down: Option<Hit>,
    shadow: Option<((u32, u32), Option<(ID2D1Bitmap, f32)>)>,
    sure: Option<(String, Instant)>, failed: Option<(String, Instant)>, // End task: the program asked "Sure?", and one that could not be ended (by name: the list re-sorts every 5s)
    turned: Option<Instant>, // when a click last opened the card or a folder in it
}
impl Sheet {
    pub fn new() -> Sheet {
        Sheet { open: None, drive: "C:".into(), room: None, mem: J::Null, disk: J::Null, at: vec![], waiting: false, next_read: Instant::now(), asking: false, scroll: 0.0, scroll_max: 0.0, fonts: None, spots: vec![], mouse: None, down: None, shadow: None, sure: None, failed: None, turned: None }
    }
    pub fn forget(&mut self) { self.shadow = None; }
    pub fn show(&mut self, k: Kind, fresh: bool) -> Vec<Action> {
        self.open = Some(k); self.scroll = 0.0; self.down = None; self.turned = Some(Instant::now());
        match k {
            Kind::Mem => { self.waiting = self.mem == J::Null; self.next_read = Instant::now() + Duration::from_secs(5); self.asking = true; vec![Action::Ask("h:mem".into(), "/memory".into(), false), Action::Redraw] }
            Kind::Disk => {
                self.waiting = fresh || !matches!(self.disk, J::Obj(_)); self.at.clear();   // ("Scan again": say it is walking, not show the old tree as if done)   // (asked again every time: the hub caches for 10 minutes itself; the old answer stays up meanwhile)
                vec![Action::Ask("h:disk".into(), format!("/storage?d={}{}", &self.drive[..1], if fresh { "&fresh" } else { "" }), false), Action::Redraw]
            }
        }
    }
    // a drive's closer look (another drive than before: its old tree is not this one's)
    pub fn show_disk(&mut self, d: &str, room: Option<(f64, f64)>, fresh: bool) -> Vec<Action> {
        if d != self.drive { self.disk = J::Null; self.at.clear(); }
        self.drive = d.into(); self.room = room;
        self.show(Kind::Disk, fresh)
    }
    pub fn close(&mut self) { self.open = None; }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) -> bool {
        let j = J::parse(&String::from_utf8_lossy(&body));
        match what {
            "mem" => { self.asking = false; if j != J::Null { self.mem = j; } if self.open == Some(Kind::Mem) { self.waiting = false; } }
            w if w.starts_with("ended:") => { if body.is_empty() { self.failed = Some((w[6..].to_string(), Instant::now())); } self.next_read = Instant::now(); } // (read again at once: it is gone, or says it could not be)
            "disk" => { if !j.get("n").str().is_empty() && j.get("n").str() != self.drive { return true; } // (a late answer for another drive)
                if self.open == Some(Kind::Disk) { self.waiting = false; } self.disk = if j.get("s") != &J::Null { j } else { J::Str("failed".into()) };
                let mut n = &self.disk; let found = self.at.iter().take_while(|p| match n.get("c").arr().iter().find(|k| k.get("n").str() == p.as_str()) { Some(k) => { n = k; true } None => false }).count();
                if found < self.at.len() { self.at.truncate(found); self.scroll = 0.0; }   // (the folder being looked in is not in the new list: up to the nearest one that is)
            }
            _ => return false,
        }
        true
    }
    // twice a second: the memory list read again every 5s while it is open (not while the last ask is unanswered, nor `away`: covered or in a game, each read starts a PowerShell)
    pub fn tick(&mut self, away: bool) -> Vec<Action> {
        let gone = |s: &mut Option<(String, Instant)>| { let g = s.as_ref().is_some_and(|s| s.1.elapsed().as_secs_f32() >= 3.0); if g { *s = None; } g };
        if gone(&mut self.sure) | gone(&mut self.failed) && self.open == Some(Kind::Mem) { return vec![Action::Redraw]; } // ("Sure?" and "Couldn't end" go back to End task)
        if self.open == Some(Kind::Mem) && !away && !self.asking && Instant::now() >= self.next_read { self.next_read = Instant::now() + Duration::from_secs(5); self.asking = true; return vec![Action::Ask("h:mem".into(), "/memory".into(), false)]; }
        if self.open.is_some() && self.scroll > self.scroll_max { return vec![Action::Redraw]; } // (the list shrank: draw again from the new end)
        vec![]
    }
    fn node(&self) -> &J {
        let mut n = &self.disk;
        for p in &self.at { if let Some(k) = n.get("c").arr().iter().find(|k| k.get("n").str() == p) { n = k; } }
        n
    }

    // ---- drawing, over the whole window; stats: the System page's numbers (memory size, disk free) ----
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, acc: D2D1_COLOR_F, stats: &J) {
        let Some(kind) = self.open else { return };
        let k = gfx::scale_of(rt);
        if gfx::fonts_stale("sheet", 0) { self.fonts = None; } // (a font change in Edit look)
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |wt, s| gfx::font(t, wt, s);
            self.fonts = (|| Some(Fonts { title: f(600, 18.0)?, btn: f(400, 13.0)?, sum: f(400, 13.0)?, wait: f(400, 14.0)?, name: f(400, 14.0)?, i: f(400, 12.0)?, size: f(400, 13.0)?, open: f(400, 12.0)? }))();
        }
        let Some(f) = self.fonts.as_ref() else { return }; // (a font that failed skips this frame instead of ending duskscape.)
        let f = f as *const Fonts; let f = unsafe { &*f };
        self.spots.clear();
        gfx::fill(rt, rect(0.0, 0.0, w, h), 0.0, rgba(0, 0, 0, 0.3)); // (the page dimmed behind)
        // the rows first (their height sets the card's), then the card around them
        let cw = 680.0f32.min(w - 40.0);
        let max_h = (h * 0.78).min(760.0).min(h - 192.0); // (a small screen: it stops above the music bar, which it touched at 680 high)
        let iw = cw - 2.0 - 48.0;
        struct Row { icon: Option<(&'static str, bool)>, name: String, extra: String, size: String, part: f32, dim: bool, deep: bool, open: bool, end: Option<&'static str> }
        let mut rows: Vec<Row> = vec![];
        let mut crumbs: Vec<String> = vec![];
        let (title, sum): (String, String);
        let mut wait: Option<String> = None;
        match kind {
            Kind::Mem => {
                title = "What's using memory".into();
                let total = if stats.get("ramTotal").num() > 0.0 { stats.get("ramTotal").num() } else { 16.0 } * 1073741824.0;
                sum = if stats != &J::Null { format!("{} of {} GB in use. The bars are out of all your memory.", stats.get("ramGb").num(), stats.get("ramTotal").num()) } else { String::new() };
                if self.waiting { wait = Some("Checking\u{2026}".into()); }
                for p in self.mem.arr() {
                    let c = p.get("c").num();
                    let n = p.get("n").str().to_lowercase(); let was = |s: &Option<(String, Instant)>| s.as_ref().is_some_and(|s| s.0 == n);
                    let end = p.get("x").truthy().then(|| if was(&self.failed) { "Couldn't end" } else if was(&self.sure) { "Sure?" } else { "End task" });
                    rows.push(Row { end, icon: None, name: if p.get("d").str().is_empty() { p.get("n").str().into() } else { p.get("d").str().into() }, extra: if c > 1.0 { format!("{c} processes") } else { String::new() },
                        size: gb(p.get("m").num()), part: (p.get("m").num() / total) as f32, dim: false, deep: false, open: false });
                }
            }
            Kind::Disk => {
                let d = &self.drive;
                title = format!("What's using {d}");
                if self.waiting { wait = Some(format!("Going through everything on {d}. The first look can take up to a minute.")); sum = String::new(); }
                else if self.disk.str() == "failed" { wait = Some(format!("Couldn't look through {d} just now. Try again in a moment.")); sum = String::new(); }
                else {
                    let node = self.node().clone();
                    crumbs = std::iter::once(d.clone()).chain(self.at.iter().cloned()).collect();
                    let s = node.get("s").num();
                    sum = format!("{} in here{}. Click a folder to look inside it.", gb(s), match self.room.or_else(|| (stats.get("diskTotal").num() > 0.0).then(|| (stats.get("diskFree").num(), stats.get("diskTotal").num()))) { Some((free, total)) if self.at.is_empty() => format!(" \u{b7} {free} GB free of {total} GB"), _ => String::new() });
                    let kids = node.get("c").arr();
                    for kd in kids {
                        let deep = kd.get("c") != &J::Null;
                        rows.push(Row { end: None, icon: Some((if kd.get("f").truthy() { FILE } else { FOLDER }, deep)), name: kd.get("n").str().into(), extra: String::new(), size: gb(kd.get("s").num()), part: if s > 0.0 { (kd.get("s").num() / s) as f32 } else { 0.0 }, dim: false, deep, open: true });
                    }
                    let rest = s - kids.iter().map(|kd| kd.get("s").num()).sum::<f64>();
                    if rest > 1048576.0 { rows.push(Row { end: None, icon: Some(("", false)), name: "Everything smaller".into(), extra: String::new(), size: gb(rest), part: (rest / s) as f32, dim: true, deep: false, open: false }); }
                }
            }
        }
        let body_h = if let Some(_) = wait { 30.0 + 22.0 + 30.0 } else {
            (if crumbs.is_empty() { 0.0 } else { 26.0 + 8.0 }) + 2.0 + if sum.is_empty() { 0.0 } else { lu(18.2) + 12.0 } + rows.len() as f32 * 51.6 - if rows.is_empty() { 0.0 } else { 2.0 }
        };
        let ch = (62.0 + body_h + 22.0 + 2.0).min(max_h);
        let card = gfx::snap(rect((w - cw) / 2.0, (h - ch) / 2.0, cw, ch), k);
        // its shadow (0 30px 90px #000a), made once for its size
        let key = ((cw * k) as u32, (ch * k) as u32);
        if self.shadow.as_ref().map_or(true, |s| s.0 != key) {
            self.shadow = Some((key, gfx::soft_shadow(rt, key.0, key.1, 20.0 * k, 45.0 * k, rgba(0, 0, 0, 0.67), k)));
        }
        if let Some((_, Some((b, pad)))) = &self.shadow { gfx::draw(rt, b, rect(card.left - pad, card.top + 30.0 - pad, cw + 2.0 * pad, ch + 2.0 * pad), 1.0); }
        gfx::fill(rt, card, 20.0, hex("#141417", 1.0)); gfx::border(rt, card, 20.0, hex("#ffffff17", 1.0));
        self.spots.push((card, Hit::Card));
        let hov = self.hover();
        // the header: the title, Scan again (storage), and the close button
        let (hx, hy) = (card.left + 1.0 + 24.0, card.top + 1.0 + 18.0);
        let xr = rect(card.right - 1.0 - 18.0 - 34.0, hy, 34.0, 34.0);
        let small_btn = |rt: &ID2D1RenderTarget, r: D2D_RECT_F, t: &str, on: bool| {
            gfx::fill(rt, r, 10.0, hex(if on { "#ffffff1a" } else { "#ffffff0d" }, 1.0)); gfx::border(rt, r, 10.0, hex("#ffffff17", 1.0));
            if let Some(l) = gfx::line(&f.btn, t, 200.0, lu(18.2), 0.0) { gfx::text(rt, &l, r.left + (r.right - r.left - l.width) / 2.0, r.top + (r.bottom - r.top - lu(18.2)) / 2.0, gfx::c_text()); }
        };
        small_btn(rt, xr, "\u{2715}", hov == Some(Hit::Close)); self.spots.push((xr, Hit::Close));
        let mut tr = xr.left - 10.0;
        if kind == Kind::Disk && !self.waiting {
            let bw = gfx::width(&f.btn, "Scan again", 0.0) + 26.0;
            let ar = rect(tr - bw, hy + (34.0 - 32.2) / 2.0, bw, 32.2);
            small_btn(rt, ar, "Scan again", hov == Some(Hit::Again)); self.spots.push((ar, Hit::Again));
            tr = ar.left - 10.0;
        }
        if let Some(l) = gfx::line(&f.title, &title, tr - hx, lu(25.2), 0.0) { gfx::text(rt, &l, hx, hy + (34.0 - lu(25.2)) / 2.0, gfx::c_text()); }
        // the body, scrolled inside the card
        let body = rect(card.left + 1.0, card.top + 62.0 + 1.0, cw - 2.0, ch - 62.0 - 2.0);
        unsafe { rt.PushAxisAlignedClip(&body, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let x0 = body.left + 24.0;
        let at = self.scroll + crate::anim::glide("sheet.scroll"); // (where it is drawn: the wheel glides)
        let mut y = body.top - at;
        let seen = |r: D2D_RECT_F| r.bottom > body.top && r.top < body.bottom;
        let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(body.top), bottom: r.bottom.min(body.bottom), ..r };
        if let Some(t) = wait {
            let cy = y + 30.0 + 11.0;
            gfx::ring(rt, rect(x0, cy - 9.0, 18.0, 18.0), 2.0, hex("#ffffff24", 1.0));
            gfx::fill(rt, rect(x0 + 5.0, cy - 9.0, 8.0, 2.0), 1.0, acc); // (the spinner's lit part: still)
            if let Some((l, _)) = gfx::lines(&f.wait, &t, iw - 30.0, lu(19.6), 0.0, 3) { gfx::text(rt, &l, x0 + 30.0, cy - lu(19.6) / 2.0, gfx::c_dim()); }
        } else {
            if !crumbs.is_empty() { // C: › Users › you: each goes back there
                let mut cx = x0;
                let sep = gfx::line(&f.btn, "\u{203a}", 20.0, lu(18.2), 0.0);
                let wide = |i: usize| 20.0 + if i > 0 { sep.as_ref().map_or(0.0, |l| l.width) + 8.0 } else { 0.0 } + gfx::width(&f.btn, &crumbs[i], 0.0) + 4.0;
                let mut from = 0; while from + 1 < crumbs.len() && (from..crumbs.len()).map(wide).sum::<f32>() > iw { from += 1; } // (a deep folder: the first names give way)
                for (i, c) in crumbs.iter().enumerate().skip(from) {
                    // (each after the first has "›" in front, inside it: .crumb + .crumb::before)
                    let pre = if i > 0 { sep.as_ref().map_or(0.0, |l| l.width) + 8.0 } else { 0.0 };
                    let tw = gfx::width(&f.btn, c, 0.0);
                    let r = rect(cx, y, 10.0 + pre + tw + 10.0, 26.2);
                    let on = hov == Some(Hit::Crumb(i));
                    if on { gfx::fill(rt, r, 8.0, hex("#ffffff0d", 1.0)); }
                    if i > 0 { if let Some(l) = &sep { gfx::text(rt, l, r.left + 10.0, y + 4.0, hex("#ffffff40", 1.0)); } }
                    if let Some(l) = gfx::line(&f.btn, c, tw + 2.0, lu(18.2), 0.0) { gfx::text(rt, &l, r.left + 10.0 + pre, y + 4.0, if on || i == crumbs.len() - 1 { gfx::c_text() } else { gfx::c_dim() }); }
                    self.spots.push((vis(r), Hit::Crumb(i)));
                    cx = r.right + 4.0;
                }
                y += 26.2 + 8.0;
            }
            y += 2.0;
            if !sum.is_empty() { if let Some((l, n)) = gfx::lines(&f.sum, &sum, iw, lu(18.2), 0.0, 3) { gfx::text(rt, &l, x0, y, gfx::c_dim()); y += n as f32 * lu(18.2) + 12.0; } }
            for (i, r) in rows.iter().enumerate() {
                let rr = rect(x0, y, iw, 49.6);
                if seen(rr) {
                    let over = self.mouse.is_some_and(|(mx, my)| mx >= rr.left && mx < rr.right && my >= rr.top.max(body.top) && my < rr.bottom.min(body.bottom));
                    if over { gfx::fill(rt, rr, 12.0, hex("#ffffff0a", 1.0)); }
                    let mut nx = rr.left + 12.0;
                    if let Some((ic, deep)) = r.icon { if !ic.is_empty() { gfx::svg(rt, ic, nx, rr.top + (49.6 - 20.0) / 2.0, 20.0, if deep { acc } else { hex("#8a8a93", 1.0) }); } nx += 20.0 + 12.0; }
                    if r.deep { self.spots.push((vis(rr), Hit::Row(i))); } // (before Open: hover looks from the last one, so Open wins)
                    // Open (storage) or End task (memory), shown while the row is pointed at (and while it says "Sure?")
                    let mut right = rr.right - 12.0;
                    if let Some((t, bh)) = if r.open { Some(("Open", Hit::Open(i))) } else { r.end.map(|t| (t, Hit::End(i))) } {
                        let ow = gfx::width(&f.open, t, 0.0) + 24.0;
                        let or = rect(right - ow, rr.top + (49.6 - 28.0) / 2.0, ow, 28.0);
                        let armed = t == "Sure?" || t == "Couldn't end";
                        if over || armed { let on = hov == Some(bh.clone()) || armed; gfx::fill(rt, or, 9.0, hex(if on { "#ffffff1a" } else { "#ffffff0d" }, 1.0)); if t == "Sure?" { gfx::border(rt, or, 9.0, acc); } if let Some(l) = gfx::line(&f.open, t, ow, lu(16.8), 0.0) { gfx::text(rt, &l, or.left + 12.0, or.top + (28.0 - lu(16.8)) / 2.0, if on { gfx::c_text() } else { gfx::c_dim() }); } }
                        self.spots.push((vis(or), bh));
                        right = or.left - 12.0;
                    }
                    let sw = gfx::width(&f.size, &r.size, 0.0);
                    if let Some(l) = gfx::line(&f.size, &r.size, 200.0, lu(18.2), 0.0) { gfx::text(rt, &l, right - sw, rr.top + 10.7, gfx::c_dim()); }
                    let nw = right - sw - 12.0 - nx;
                    let ny = rr.top + 10.0;
                    if let Some(l) = gfx::line(&f.name, &r.name, nw, lu(19.6), 0.0) {
                        gfx::text(rt, &l, nx, ny, if r.dim { gfx::c_dim() } else { gfx::c_text() });
                        if !r.extra.is_empty() { if let Some(e) = gfx::line(&f.i, &r.extra, (nw - l.width - 6.0).max(0.0), lu(16.8), 0.0) { gfx::text(rt, &e, nx + l.width + 6.0, ny + 2.0, gfx::c_dim()); } }
                    }
                    // its bar, under the name and the size
                    let bw = right - nx;
                    gfx::fill(rt, rect(nx, rr.top + 35.6, bw, 4.0), 2.0, hex("#ffffff2e", 1.0));
                    gfx::fill(rt, rect(nx, rr.top + 35.6, (bw * r.part.clamp(0.0, 1.0)).max(if r.part > 0.0 { bw * 0.005 } else { 0.0 }), 4.0), 2.0, acc);
                }
                y += 49.6 + 2.0;
            }
        }
        self.scroll_max = (y + at + 22.0 - body.top - (body.bottom - body.top)).max(0.0);
        self.scroll = self.scroll.min(self.scroll_max); // (the list shrank while scrolled down: the next frame starts inside it)
        unsafe { rt.PopAxisAlignedClip(); }
        if self.scroll_max > 0.0 {
            let bh = body.bottom - body.top; let th = (bh * bh / (bh + self.scroll_max)).max(18.0);
            gfx::fill(rt, rect(body.right - 6.0, body.top + (at / self.scroll_max).clamp(0.0, 1.0) * (bh - th), 4.0, th), 2.0, hex("#ffffff24", 1.0));
        }
    }
    fn hover(&self) -> Option<Hit> { let (x, y) = self.mouse?; self.spots.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|s| s.1.clone()) }
    pub fn hand_cursor(&self) -> bool { matches!(self.hover(), Some(Hit::Close | Hit::Again | Hit::Crumb(_) | Hit::Row(_) | Hit::Open(_) | Hit::End(_))) }
    pub fn wheel(&mut self, dy: f32) -> bool { let to = (self.scroll - dy).clamp(0.0, self.scroll_max); if to != self.scroll { crate::anim::nudge("sheet.scroll", self.scroll - to); self.scroll = to; return true; } false }
    pub fn press(&mut self) { self.down = self.hover(); }
    // a click: outside the card shuts it (as a click on the dimmed page did)
    pub fn release(&mut self) -> Vec<Action> {
        let at = self.hover(); let down = self.down.take();
        if at != down || self.turned.is_some_and(|t| t.elapsed().as_millis() < 500) { return vec![]; } // (the second half of a double-click must not act on what the first one brought up)
        match at {
            None | Some(Hit::Close) => { self.open = None; vec![Action::Redraw] }
            Some(Hit::Again) => self.show(Kind::Disk, true),
            Some(Hit::Crumb(i)) => { self.at.truncate(i); self.scroll = 0.0; vec![Action::Redraw] }
            Some(Hit::Row(i)) => { // into it (straight through a folder that is nearly all one folder, like Users > you)
                let Some(kd) = self.node().get("c").arr().get(i).cloned() else { return vec![] };
                self.at.push(kd.get("n").str().into());
                let mut n = kd;
                loop {
                    let kids = n.get("c").arr();
                    if kids.len() == 1 && kids[0].get("c") != &J::Null && kids[0].get("s").num() > 0.9 * n.get("s").num() { let only = kids[0].clone(); self.at.push(only.get("n").str().into()); n = only; } else { break; }
                }
                self.scroll = 0.0; self.turned = Some(Instant::now()); vec![Action::Redraw]
            }
            Some(Hit::Open(i)) => {
                let Some(kd) = self.node().get("c").arr().get(i).cloned() else { return vec![] };
                let path: Vec<J> = std::iter::once(self.drive.clone()).chain(self.at.iter().cloned()).chain(std::iter::once(kd.get("n").str().to_string())).map(J::Str).collect();
                vec![Action::Send(format!("h:opened:{}", kd.get("n").str()), "/storage/open".into(), J::Arr(path).js()), Action::Toast(format!("Opening {}", kd.get("n").str()))]
            }
            Some(Hit::End(i)) => { // the hub ends every process of that program; it asks twice, like the System page's End
                let p = self.mem.at(i).clone(); let n = p.get("n").str().to_lowercase();
                if n.is_empty() { return vec![]; }
                match gfx::confirm(&mut self.sure, n.clone(), 3.0) {
                    0 => vec![],
                    1 => { self.failed = None; vec![Action::Redraw] }
                    _ => vec![Action::Ask(format!("h:ended:{n}"), format!("/memkill/{i}?n={}", crate::net::enc(&n)), true), Action::Toast(format!("Ending {}", if p.get("d").str().is_empty() { p.get("n").str() } else { p.get("d").str() })), Action::Redraw],
                }
            }
            Some(Hit::Card) => vec![],
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_new_scan_without_the_open_folder_goes_up() {
        let mut s = Sheet::new(); s.at = vec!["Users".into(), "me".into(), "old".into()];
        s.on_net("disk", br#"{"s":9,"c":[{"n":"Users","s":8,"c":[{"n":"me","s":7,"c":[{"n":"new","s":6}]}]}]}"#.to_vec());
        assert_eq!(s.at, ["Users", "me"]); assert_eq!(s.node().get("s").num(), 7.0);
        s.on_net("disk", br#"{"s":9,"c":[{"n":"Users","s":8,"c":[{"n":"me","s":7}]}]}"#.to_vec()); assert_eq!(s.at, ["Users", "me"]);   // still there: stays
    }
    #[test]
    fn a_late_answer_for_another_drive_is_ignored() {
        let mut s = Sheet::new(); s.show_disk("D:", None, false);
        s.on_net("disk", br#"{"n":"C:","s":9}"#.to_vec()); assert!(s.waiting && s.disk == J::Null);
        s.on_net("disk", br#"{"n":"D:","s":5}"#.to_vec()); assert!(!s.waiting && s.node().get("s").num() == 5.0);
    }
    #[test]
    fn a_double_click_opens_only_one_thing() {
        let mut s = Sheet::new(); let click = |s: &mut Sheet| { s.press(); s.release(); };
        s.show(Kind::Disk, false); click(&mut s); assert!(s.open == Some(Kind::Disk));   // (outside the card, just opened: it stays)
        s.on_net("disk", br#"{"s":9,"c":[{"n":"a","s":8,"c":[{"n":"b","s":4,"c":[{"n":"d","s":4}]},{"n":"c","s":4}]}]}"#.to_vec());
        s.spots = vec![(rect(0.0, 0.0, 10.0, 10.0), Hit::Row(0))]; s.mouse = Some((5.0, 5.0)); s.turned = None;
        click(&mut s); click(&mut s); assert_eq!(s.at, ["a"]);
        s.turned = None; s.mouse = None; click(&mut s); assert!(s.open.is_none());
    }
}
