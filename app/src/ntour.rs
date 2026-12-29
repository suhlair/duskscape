// ---- The quick tour: a short card with what everyone should know, then (if wanted) a few steps that light up the real thing on Home ----
// Shown once after the first setup, and again from Settings > General. Nothing runs while it is shut.
use crate::gfx::{self, hex, lu, rect, rgba};
use crate::json::J;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Next, Back, Shut }
// what a step lights up (nhome.rs finds where that is; none of it on screen: the card stands in the middle)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At { Middle, Pages, Search, Tile, Power }
const STEPS: [At; 5] = [At::Pages, At::Search, At::Tile, At::Middle, At::Power];
#[derive(Default)]
pub struct Tour { step: Option<usize>, pub mouse: Option<(f32, f32)>, spots: Vec<(D2D_RECT_F, Do)>, down: Option<Do> } // (step 0: the short card)

// a step's name and words, with the keys as they are set now
fn words(step: usize, s: &J) -> (&'static str, String) {
    let key = |id: &str| crate::ncontrols::key_label(crate::ncontrols::key_of(s, id));
    let arrows = match (key("prev"), key("next")) { (a, b) if a == "None" || b == "None" => String::new(), (a, b) => format!(" {a} and {b} change it from the keyboard.") };
    match STEPS.get(step.wrapping_sub(1)) {
        Some(At::Pages) => ("Pages", format!("{}{arrows} To get back to Home, right-click the background, or press Esc in Settings. Your own keys: Settings > Search & keys.", if s.get("extras").has_str("nonav") && s.get("extras").has_str("nonavever") { "Keys 1 to 9 change page." } else if s.get("extras").has_str("nonav") { "Move the mouse to the top to see your pages." } else { "Click up here to change page." })),
        Some(At::Search) => ("Search", format!("Just start typing, anywhere on Home. It finds apps, files and settings, and Enter opens the first one.{}", if s.get("extras").has_str("winkey") { " The Windows key opens it too." } else { "" })),
        Some(At::Tile) => ("Right-click anything", "Open it, show where its file is, or hide it. The clock, the album cover and the music player can be hidden the same way. Settings > Home brings things back.".into()),
        Some(At::Middle) => ("The background has a menu too", "Right-click an empty spot for Settings and brightness. \"Add things (Edit look)\" lets you move, resize and recolour anything.".into()),
        _ => ("If something goes wrong", "This button closes duskscape. or shuts down the PC. Ctrl + Alt + Backspace brings Windows' taskbar back and starts duskscape. again.".into()),
    }
}

impl Tour {
    pub fn open(&self) -> bool { self.step.is_some() }
    pub fn start(&mut self, step: usize) { self.step = Some(step.min(STEPS.len())); self.down = None; }
    pub fn at(&self) -> At { self.step.and_then(|n| STEPS.get(n.wrapping_sub(1))).copied().unwrap_or(At::Middle) }
    fn act(&mut self, d: Do) { self.step = match (d, self.step) { (Do::Next, Some(n)) if n < STEPS.len() => Some(n + 1), (Do::Back, Some(n)) if n > 1 => Some(n - 1), (Do::Back, n) => n, _ => None }; }
    fn over(&self) -> Option<Do> { let (x, y) = self.mouse?; self.spots.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|s| s.1) }
    pub fn hand_cursor(&self) -> bool { self.over().is_some() }
    pub fn press(&mut self) { self.down = self.over(); }
    pub fn release(&mut self) { if let Some(d) = self.down.take().filter(|d| self.over() == Some(*d)) { self.act(d); } }
    pub fn key(&mut self, key: &str) { match key { "Escape" => self.act(Do::Shut), "Enter" | "ArrowRight" | " " => if self.step == Some(0) && key != "ArrowRight" { self.act(Do::Shut) } else { self.act(Do::Next) }, "ArrowLeft" => self.act(Do::Back), _ => {} } }

    // lit: where the thing this step is about is drawn
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, w: f32, h: f32, acc: D2D1_COLOR_F, s: &J, lit: Option<D2D_RECT_F>) {
        let Some(step) = self.step else { return };
        self.spots.clear();
        let dim = rgba(0, 0, 0, 0.62); let (far, r) = (600.0f32, 14.0f32);
        // everything dark but the lit thing, whose place glides from step to step
        if let Some(l) = lit {
            let g = |n: usize, v: f32| crate::anim::to(("tour", n), v, 0.3);
            let (x0, y0, x1, y1) = (g(0, l.left - 8.0), g(1, l.top - 8.0), g(2, l.right + 8.0), g(3, l.bottom + 8.0));
            for q in [rect(-far, -far, w + 2.0 * far, y0 + far), rect(-far, y1, w + 2.0 * far, h + far - y1), rect(-far, y0, x0 + far, y1 - y0), rect(x1, y0, w + far - x1, y1 - y0)] { gfx::fill(rt, q, 0.0, dim); }
            let r = r.min((y1 - y0) / 2.0).min((x1 - x0) / 2.0);
            for (x, y, dx, dy) in [(x0, y0, 1.0, 1.0), (x1, y0, -1.0, 1.0), (x0, y1, 1.0, -1.0), (x1, y1, -1.0, -1.0)] { gfx::fillet(rt, x, y, r, dx, dy, dim); }
            gfx::border(rt, rect(x0, y0, x1 - x0, y1 - y0), r, acc);
        } else { gfx::fill(rt, rect(-far, -far, w + 2.0 * far, h + 2.0 * far), 0.0, dim); }
        let made = |f: &str, wt: i32, sz: f32| crate::neditor::made(f, wt, sz);
        let (Some(big), Some(body), Some(bold)) = (made("Segoe UI Variable Display", 600, 21.0), made("Segoe UI Variable Text", 400, 14.0), made("Segoe UI Variable Text", 600, 14.0)) else { return };
        let (cw, pad, lh) = ((if step == 0 { 460.0f32 } else { 380.0 }).min(w - 24.0), 24.0f32, lu(20.3));
        let key = |id: &str| crate::ncontrols::key_label(crate::ncontrols::key_of(s, id));
        let (title, text) = if step == 0 { ("Quick start", String::new()) } else { words(step, s) };
        let para = gfx::lines(&body, &text, cw - 2.0 * pad, lh, 0.0, 8);
        let quick: Vec<(&str, String)> = if step > 0 { vec![] } else { vec![
            ("Type to search", "Opens any app, file or setting".into()),
            ("Change page", match (key("prev"), key("next")) { (a, b) if a == "None" || b == "None" => "At the top of the screen".into(), (a, b) => format!("{a} and {b}, or the top of the screen") }),
            ("Right-click anything", "Open it, find its file, or hide it".into()),
            ("Right-click the background", "Settings, Edit look, and the way back to Home".into())] };
        let inner = if step == 0 { quick.len() as f32 * 48.0 - 8.0 } else { para.as_ref().map_or(0.0, |p| p.1 as f32 * lh) };
        let ch = pad + 30.0 + 12.0 + inner + 20.0 + 36.0 + pad - 4.0;
        // beside the lit thing: under it, or over it where there is no room
        let (x, y) = match lit { Some(l) => { let y = if l.bottom + 24.0 + ch < h - 12.0 { l.bottom + 24.0 } else { l.top - 24.0 - ch }; ((l.left + l.right - cw) / 2.0, y) } None => ((w - cw) / 2.0, (h - ch) / 2.0) };
        let (x, y) = (x.min(w - cw - 12.0).max(12.0).round(), y.min(h - ch - 12.0).max(12.0).round());
        let c = rect(x, y, cw, ch);
        gfx::fill(rt, c, 18.0, hex("#17171b", 1.0)); gfx::border(rt, c, 18.0, hex("#ffffff24", 1.0));
        if let Some(l) = gfx::line(&big, title, cw - 2.0 * pad, 30.0, 0.0) { gfx::text(rt, &l, x + pad, y + pad - 2.0, gfx::c_text()); }
        let mut ty = y + pad + 42.0;
        if let Some((l, _)) = &para { gfx::text(rt, l, x + pad, ty, gfx::c_dim()); }
        for (a, b) in &quick {
            gfx::fill(rt, rect(x + pad, ty + 2.0, 3.0, 36.0), 1.5, acc);
            if let Some(l) = gfx::line(&bold, a, cw - 2.0 * pad - 14.0, lh, 0.0) { gfx::text(rt, &l, x + pad + 14.0, ty, gfx::c_text()); }
            if let Some(l) = gfx::line(&body, b, cw - 2.0 * pad - 14.0, lh, 0.0) { gfx::text(rt, &l, x + pad + 14.0, ty + lh, gfx::c_dim()); }
            ty += 48.0;
        }
        // the buttons: what goes on at the right, the way out at the left, how far along between them
        let by = c.bottom - pad + 4.0 - 36.0;
        let last = step == STEPS.len();
        let mut right = c.right - pad;
        let list: Vec<(&str, Do, bool)> = if step == 0 { vec![("Show me around", Do::Next, true), ("Got it", Do::Shut, false)] } else { let mut v = vec![(if last { "Done" } else { "Next" }, Do::Next, true)]; if step > 1 { v.push(("Back", Do::Back, false)); } v };
        let hv = self.over();
        for (t, d, main) in list {
            let bw = gfx::width(&bold, t, 0.0) + 32.0; let b = rect(right - bw, by, bw, 36.0); let on = hv == Some(d);
            gfx::fill(rt, b, 10.0, if main { acc } else { hex(if on { "#ffffff24" } else { "#ffffff14" }, 1.0) }); if main && on { gfx::fill(rt, b, 10.0, hex("#ffffff24", 1.0)); }
            if let Some(l) = gfx::line(&bold, t, bw, lh, 0.0) { gfx::text(rt, &l, b.left + 16.0, by + (36.0 - lh) / 2.0, if main { crate::nsetup::on_accent(acc) } else { gfx::c_text() }); }
            self.spots.push((b, d)); right -= bw + 8.0;
        }
        if step > 0 && !last { let b = rect(x + pad - 8.0, by, gfx::width(&body, "Skip", 0.0) + 16.0, 36.0); if let Some(l) = gfx::line(&body, "Skip", 80.0, lh, 0.0) { gfx::text(rt, &l, x + pad, by + (36.0 - lh) / 2.0, if self.over() == Some(Do::Shut) { gfx::c_text() } else { gfx::c_dim() }); } self.spots.push((b, Do::Shut)); }
        if step > 0 { for n in 1..=STEPS.len() { gfx::circle(rt, x + pad + 52.0 + n as f32 * 11.0, by + 18.0, 2.5, if n == step { acc } else { hex("#ffffff38", 1.0) }); } }
    }
}

#[test]
fn the_tour_goes_on_back_and_out() {
    let mut t = Tour::default(); assert!(!t.open());
    t.start(0); t.key("ArrowLeft"); assert_eq!(t.step, Some(0)); t.key("Enter"); assert!(!t.open()); // (Enter on the short card: that was enough)
    t.start(0); t.act(Do::Next); assert_eq!((t.step, t.at()), (Some(1), At::Pages)); t.key("ArrowLeft"); assert_eq!(t.step, Some(1));
    for _ in 1..STEPS.len() { t.key("Enter"); } assert!(t.open() && t.at() == At::Power); t.key("Enter"); assert!(!t.open());
    t.start(2); t.key("Escape"); assert!(!t.open());
    let s = J::parse(r#"{"pageKeys":{"next":"f2","prev":""}}"#); assert!(!words(1, &s).1.contains("keyboard") && words(1, &J::Null).1.contains('\u{2190}'));
}
