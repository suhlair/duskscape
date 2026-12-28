// ---- perch2's file scans, natively (were pages\main\js\tools.js runScan and html\popups.html #scanbox) ----
// Settings > Tools > Biggest files / Duplicate files: the hub walks the folder picked (POST /scan/big|dupes/N, "pc" for
// the whole PC), this asks how far it got every second (/scan/progress) and then shows the results in a card over
// the page: each file with Show (in its folder) and Recycle, which asks twice ("Sure?") and only ever recycles. The hub
// keeps the list itself; a file is named by its place in the last scan (/scanitem/ID/I/...), never by its path.
use crate::gfx::{self, hex, rect, Font};
use crate::json::J;
use crate::nsearch::Action;
use crate::gfx::lu;
use crate::nhome::gb;
use crate::nsetup::{button, h2_of, Frame};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

// a scan is running (Settings' Scan button says "Scanning…"; read by every Settings, the backdrops' too)
pub static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, PartialEq)]
enum Hit { Close, Show(usize), Recycle(usize), Card }
struct Fonts { h1: Font, p: Font, btn: Font, name: Font, small: Font, b13: Font, b13b: Font }
fn size_text(b: f64) -> String { if b < 1048576.0 { format!("{} KB", (b / 1024.0).ceil()) } else { gb(b) } } // (gb says "0 MB" for a small file)
fn thousands(n: f64) -> String { // (toLocaleString: 12,345)
    let s = format!("{}", n.max(0.0) as u64);
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); } out.push(c); }
    out
}

pub struct Scan {
    pub open: bool, dupes: bool, title: String, busy: bool, cancel_due: bool, cancelled: bool, failed: bool, files: f64, id: f64, items: Vec<J>, gone: Vec<usize>,
    sure: Option<(usize, Instant)>, next_prog: Instant,
    scroll: f32, scroll_max: f32, fonts: Option<Fonts>, spots: Vec<(D2D_RECT_F, Hit)>, pub mouse: Option<(f32, f32)>, down: Option<Hit>, frame: Frame,
}
impl Scan {
    pub fn new() -> Scan {
        Scan { open: false, dupes: false, title: String::new(), busy: false, cancel_due: false, cancelled: false, failed: false, files: 0.0, id: 0.0, items: vec![], gone: vec![], sure: None, next_prog: Instant::now(),
            scroll: 0.0, scroll_max: 0.0, fonts: None, spots: vec![], mouse: None, down: None, frame: Frame::new() }
    }
    pub fn forget(&mut self) { self.frame.forget(); }
    // Scan pressed: (dupes, where: a root's number or "pc", its name). Already running: just shown again.
    // shortcut: one scan at a time (the page let both run; the hub keeps only the last list anyway), allow two if asked.
    pub fn run(&mut self, dupes: bool, at: &str, label: &str) -> Vec<Action> {
        if self.busy && self.cancelled { return vec![]; }   // the closed scan is still stopping: a new one would wake it up again
        self.open = true;
        if self.busy { return vec![Action::Redraw]; }
        if !(at == "pc" && dupes || at.parse::<u32>().is_ok()) { return vec![]; }
        self.dupes = dupes; self.busy = true; BUSY.store(true, Relaxed);
        self.title = format!("{} \u{b7} {label}", if dupes { "Duplicate files" } else { "Biggest files" });
        self.files = 0.0; self.items.clear(); self.gone.clear(); self.sure = None; self.scroll = 0.0;
        self.next_prog = Instant::now() + Duration::from_secs(1);
        vec![Action::Ask("n:done".into(), format!("/scan/{}/{at}", if dupes { "dupes" } else { "big" }), true), Action::Redraw]
    }
    // the snapshot check: sample results, as if a scan had found them (nothing is scanned, nothing asked of the hub)
    pub fn demo(&mut self, dupes: bool) {
        let (g, m) = (1073741824.0, 1048576.0);
        let rows: Vec<(&str, &str, f64, f64, f64)> = if dupes {
            vec![("movie.mp4", "Videos", 1.5 * g, 0.0, 2.0), ("movie (1).mp4", "Downloads", 1.5 * g, 0.0, 2.0), ("report.pdf", "Documents", 12.0 * m, 1.0, 3.0), ("report.pdf", "Downloads", 12.0 * m, 1.0, 3.0), ("report copy.pdf", "Desktop", 12.0 * m, 1.0, 3.0)]
        } else {
            vec![("Windows 11 ISO.iso", "Downloads", 6.2 * g, 0.0, 0.0), ("recording-2026-03-01.mkv", "Videos\\OBS", 3.4 * g, 0.0, 0.0), ("backup.zip", "Downloads", 1.1 * g, 0.0, 0.0), ("setup.exe", "Downloads", 512.0 * m, 0.0, 0.0), ("photo-archive.7z", "Downloads\\old", 300.0 * m, 0.0, 0.0), ("song.wav", "Downloads", 48.0 * m, 0.0, 0.0)]
        };
        self.open = true; self.dupes = dupes; self.id = 1.0;
        self.title = if dupes { "Duplicate files \u{b7} Whole PC" } else { "Biggest files \u{b7} Downloads" }.into();
        self.items = rows.into_iter().enumerate().map(|(i, (n, f, b, gr, c))| J::Obj(vec![("i".into(), J::Num(i as f64)), ("name".into(), J::Str(n.into())), ("folder".into(), J::Str(f.into())), ("bytes".into(), J::Num(b)), ("group".into(), J::Num(gr)), ("count".into(), J::Num(c))])).collect();
    }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) -> Vec<Action> {
        let j = J::parse(&String::from_utf8_lossy(&body));
        match what {
            "done" => { // finished (or failed: no answer, which is not "nothing found")
                self.busy = false; BUSY.store(false, Relaxed);
                if std::mem::take(&mut self.cancelled) { return vec![]; }   // closed while it ran: the half-done answer is thrown away
                self.failed = j == J::Null;
                self.items = j.get("items").arr().to_vec(); self.id = j.get("id").num(); self.gone.clear(); self.scroll = 0.0;
                self.open = true;
                vec![Action::Redraw]
            }
            "prog" => { if self.busy && j != J::Null { self.files = j.get("files").num(); } vec![Action::Redraw] }
            w if w.starts_with("bin:") => { // a Recycle's answer: the row goes once the file has
                // tagged with the scan's id: an answer from an earlier scan's list must not strike out a row of this one
                let Some((Ok(id), Ok(i))) = w[4..].split_once(':').map(|(a, b)| (a.parse::<f64>(), b.parse::<usize>())) else { return vec![] };
                if id != self.id { return vec![]; }
                if j.get("last").truthy() { self.gone.push(i); vec![Action::Toast("Kept: it is the only copy left".into()), Action::Redraw] }
                else if j.get("gone").truthy() { self.gone.push(i); vec![Action::Toast(if j.get("missing").truthy() { "It was already gone" } else { "Recycled, unless Windows said it would be deleted for good" }.into()), Action::Redraw] } else if j.get("cancelled").truthy() { vec![Action::Toast("Left where it is".into())] } else { vec![Action::Toast("Couldn't move it (is it open?)".into())] }
            }
            _ => vec![],
        }
    }
    // twice a second: how far the scan got, every second; a "Sure?" not clicked in 3s goes back
    pub fn tick(&mut self) -> Vec<Action> {
        let mut a = vec![];
        if std::mem::take(&mut self.cancel_due) { a.push(Action::Ask("n:cancel".into(), "/scan/cancel".into(), true)); }
        if self.busy && !self.cancelled && Instant::now() >= self.next_prog { self.next_prog = Instant::now() + Duration::from_secs(1); a.push(Action::Ask("n:prog".into(), "/scan/progress".into(), false)); }
        if self.sure.is_some_and(|s| s.1.elapsed() > Duration::from_secs(3)) { self.sure = None; a.push(Action::Redraw); }
        a
    }
    fn status(&self) -> String {
        if self.busy { return if self.files > 0.0 { format!("Scanning\u{2026} {} files looked at so far", thousands(self.files)) } else { "Scanning\u{2026}".into() }; }
        if self.failed { return "Couldn't finish the scan. Try again.".into(); }
        if self.items.is_empty() { return if self.dupes { "No duplicates found." } else { "Nothing found." }.into(); }
        if self.dupes { "Most space to win back first. Keep one of each and recycle the rest; the Recycle Bin can put them back." } else { "Biggest first. Recycle asks twice, and the Recycle Bin can put it back." }.into()
    }
    // the rows: a heading before each group of copies, then each file still there (one copy left is no duplicate: that group goes, so the last one is not recycled by mistake)
    fn rows(&self) -> Vec<(Option<String>, Option<usize>)> {
        let here = |it: &J| !self.gone.contains(&(it.get("i").num() as usize));
        let (mut rows, mut group, mut copies) = (vec![], -1.0, 0);
        for (n, it) in self.items.iter().enumerate() {
            if self.dupes && it.get("group").num() != group {
                group = it.get("group").num(); copies = self.items.iter().filter(|x| x.get("group").num() == group && here(x)).count();
                if copies > 1 { rows.push((Some(format!("{copies} copies \u{b7} {} each", size_text(it.get("bytes").num()))), None)); }
            }
            if here(it) && (!self.dupes || copies > 1) { rows.push((None, Some(n))); }
        }
        rows
    }

    // ---- drawing, over the whole window (#scanbox) ----
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, pad: f32, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F)) {
        if !self.open { return; }
        if gfx::fonts_stale("scan", 0) { self.fonts = None; } // (a font change in Edit look)
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |wt, s| gfx::font(t, wt, s);
            self.fonts = (|| Some(Fonts { h1: gfx::font("Segoe UI Variable Display", 800, 34.0)?, p: f(400, 16.0)?, btn: f(400, 16.0)?, name: f(400, 14.0)?, small: f(400, 11.6667)?, b13: f(400, 13.0)?, b13b: f(600, 13.0)? }))();
        }
        let Some(f) = self.fonts.as_ref() else { return }; // (a font that failed skips this frame instead of ending duskscape.)
        let f = f as *const Fonts; let f = unsafe { &*f };
        self.spots.clear();
        let hov = self.hover();
        let Some((h2f, h2h, h2s, _)) = h2_of("") else { return };
        let iw = 860.0f32.min(w - 48.0) - 2.0 - 64.0;
        let rows = self.rows();
        let status = self.status();
        let sh = gfx::lines(&f.p, &status, iw, lu(22.4), 0.0, 4).map_or(lu(22.4), |(_, n)| n as f32 * lu(22.4));
        let rh = lu(30.2);
        let list_h: f32 = rows.iter().map(|r| if r.0.is_some() { 12.0 + h2h } else { rh }).sum::<f32>() + 6.0 * (rows.len().max(1) - 1) as f32;
        let content = lu(40.4) + 10.0 + sh + if rows.is_empty() { 0.0 } else { 10.0 + 10.0 + list_h };
        let card = self.frame.draw(rt, w, h, pad, content, acc, false);
        self.spots.push((card, Hit::Card));
        let body = rect(card.left + 1.0, card.top + 1.0, card.right - card.left - 2.0, card.bottom - card.top - 2.0);
        self.scroll_max = (content + 56.0 - (body.bottom - body.top)).max(0.0).floor(); // (whole pixels: the card is snapped to them)
        self.scroll = self.scroll.min(self.scroll_max);
        unsafe { rt.PushAxisAlignedClip(&body, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(body.top), bottom: r.bottom.min(body.bottom), ..r };
        let seen = |r: D2D_RECT_F| r.bottom > body.top && r.top < body.bottom;
        let x0 = body.left + 32.0;
        let at = self.scroll + crate::anim::glide("scan.scroll"); // (where it is drawn: the wheel glides)
        let mut y = body.top + 28.0 - at;
        // the title and Close
        let cw = gfx::width(&f.btn, "Close", 0.0) + 34.0;
        let cr = rect(x0 + iw - cw, y, cw, lu(40.4));
        button(rt, cr, 12.0, "Close", &f.btn, &f.btn, false, hov == Some(Hit::Close), acc, pill); self.spots.push((vis(cr), Hit::Close));
        if let Some(l) = gfx::line(&f.h1, &self.title, iw - cw - 12.0, lu(37.4), 0.0) { gfx::text(rt, &l, x0, y + (lu(40.4) - lu(37.4)) / 2.0, gfx::c_text()); }
        y += lu(40.4) + 10.0;
        if let Some((l, _)) = gfx::lines(&f.p, &status, iw, lu(22.4), 0.0, 4) { gfx::text(rt, &l, x0, y, gfx::c_dim()); }
        y += sh + 20.0;
        for (c, (head, item)) in rows.iter().enumerate() {
            if c > 0 { y += 6.0; }
            if let Some(t) = head {
                y += 12.0;
                let Some((.., txt)) = h2_of(t) else { return };
                if let Some(l) = gfx::line(&h2f, &txt, iw, h2h, h2s) { gfx::text(rt, &l, x0, y, gfx::c_dim()); }
                y += h2h; continue;
            }
            let Some(n) = *item else { continue };
            let r = rect(x0, y, iw, rh);
            if seen(r) {
                let it = &self.items[n];
                let i = it.get("i").num() as usize;
                // Recycle ("Sure?" lit), Show, the size, then the name and its folder in what is left
                let sure = self.sure.is_some_and(|s| s.0 == i);
                let rl = if sure { "Sure?" } else { "Recycle" };
                let rw = gfx::width(if sure { &f.b13b } else { &f.b13 }, rl, 0.0) + 26.0;
                let rr = rect(r.right - rw, y, rw, rh);
                button(rt, rr, 9.0, rl, &f.b13, &f.b13b, sure, hov == Some(Hit::Recycle(i)), acc, pill); self.spots.push((vis(rr), Hit::Recycle(i)));
                let sw = gfx::width(&f.b13, "Show", 0.0) + 26.0;
                let sr = rect(rr.left - 10.0 - sw, y, sw, rh);
                button(rt, sr, 9.0, "Show", &f.b13, &f.b13b, false, hov == Some(Hit::Show(i)), acc, pill); self.spots.push((vis(sr), Hit::Show(i)));
                let size = size_text(it.get("bytes").num());
                let zw = gfx::width(&f.small, &size, 0.0);
                if let Some(l) = gfx::line(&f.small, &size, zw + 2.0, lu(16.33), 0.0) { gfx::text(rt, &l, sr.left - 10.0 - zw, y + (rh - lu(16.33)) / 2.0, gfx::c_dim()); }
                let room = sr.left - 10.0 - zw - 10.0 - x0;
                let ny = y + (rh - lu(19.6)) / 2.0;
                if let Some(l) = gfx::line(&f.name, &format!("{} ", it.get("name").str()), room, lu(19.6), 0.0) {
                    gfx::text(rt, &l, x0, ny, gfx::c_text());
                    let left = room - l.width;
                    if left > 8.0 { if let Some(s) = gfx::line(&f.small, &format!("\u{b7} {}", it.get("folder").str()), left, lu(16.33), 0.0) { gfx::text(rt, &s, x0 + l.width, ny + l.baseline - s.baseline, gfx::c_dim()); } }
                }
            }
            y += rh;
        }
        unsafe { rt.PopAxisAlignedClip(); }
        if self.scroll_max > 0.0 {
            let bh = body.bottom - body.top; let th = (bh * bh / (bh + self.scroll_max)).max(18.0);
            gfx::fill(rt, rect(body.right - 8.0, body.top + 14.0 + (at / self.scroll_max).clamp(0.0, 1.0) * (bh - 28.0 - th), 6.0, th), 3.0, hex("#ffffff24", 1.0));
        }
    }
    fn hover(&self) -> Option<Hit> { let (x, y) = self.mouse?; self.spots.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|s| s.1.clone()) }
    pub fn hand_cursor(&self) -> bool { !matches!(self.hover(), None | Some(Hit::Card)) }
    pub fn wheel(&mut self, dy: f32) -> bool { let to = (self.scroll - dy).clamp(0.0, self.scroll_max); if to != self.scroll { crate::anim::nudge("scan.scroll", self.scroll - to); self.scroll = to; return true; } false }
    pub fn press(&mut self) { self.down = self.hover(); }
    // Closing a scan that is still walking stops it (the next tick tells the hub: close() can't return actions to its callers).
    pub fn close(&mut self) { self.open = false; self.sure = None; if self.busy { self.cancel_due = true; self.cancelled = true; } }
    pub fn release(&mut self) -> Vec<Action> {
        let at = self.hover(); let down = self.down.take();
        if at != down { return vec![]; }
        match at {
            Some(Hit::Close) => { self.close(); vec![Action::Redraw] }
            Some(Hit::Show(i)) => vec![Action::Ask(format!("n:opened:{}", self.items.iter().find(|x| x.get("i").num() as usize == i).map_or("it", |x| x.get("name").str())), format!("/scanitem/{}/{i}/where", self.id), true)],
            Some(Hit::Recycle(i)) => { // asks twice (extras.js confirmBtn): "Sure?" for 3s, then to the Recycle Bin
                match crate::gfx::confirm(&mut self.sure, i, 3.0) { 0 => vec![], 1 => vec![Action::Redraw], _ => vec![Action::Ask(format!("n:bin:{}:{i}", self.id), format!("/scanitem/{}/{i}/recycle", self.id), true), Action::Redraw] }
            }
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copies_left_are_counted() {
        let mut s = Scan::new(); s.demo(true);
        let heads = |s: &Scan| s.rows().iter().filter_map(|r| r.0.as_ref().map(|h| h.split(' ').next().unwrap_or("").to_string())).collect::<Vec<_>>();
        assert_eq!(heads(&s), ["2", "3"]);
        s.gone = vec![0, 2]; // one of each: the pair is no longer a pair
        assert_eq!((heads(&s), s.rows().len()), (vec!["2".to_string()], 3));
        s.on_net("bin:1:3", br#"{"gone":true,"missing":true}"#.to_vec()); assert!(s.rows().is_empty()); // (deleted in Explorer meanwhile: its row goes, and the last copy with it)
        assert_eq!((size_text(200.0 * 1024.0), size_text(3.0 * 1048576.0)), ("200 KB".to_string(), "3 MB".to_string()));
        s.on_net("done", vec![]); assert!(s.status().starts_with("Couldn't"));
        s.on_net("done", b"{\"id\":2,\"items\":[]}".to_vec()); assert_eq!(s.status(), "No duplicates found.");
    }
}
