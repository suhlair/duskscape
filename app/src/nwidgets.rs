// ---- Home's widgets, drawn natively: weather, a to-do list, this month's calendar (were pages\main\js\extras.js
// drawWidgets and css\home.css .widget ...) ----
// Glass cards 280 wide in a wrapping, centred row under Output and Mic. The weather
// and the list come from the hub as the page had them: GET /weather?u=c|f (the hub looks the place up on Open-Meteo
// and keeps it 15 minutes: the only part that goes online, and only while the weather card is on), GET and POST /todo.
// nhome.rs lays them out (height), draws them (draw) and hands them the mouse (click) and the keys (key / typed).
use crate::gfx::{self, hex, rect, rgba, Font};
use crate::json::J;
use crate::ncontrols::{Did, Mouse, TextField};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Row(usize), Tick(usize), Remove(usize), Add, List }
// Open-Meteo's weather codes in groups, each with a name and an icon (24x24, stroked) (extras.js WX)
const WX: [(&str, &str, &str); 8] = [
    ("sun", "Clear", "M16 12a4 4 0 1 1-8 0a4 4 0 1 1 8 0M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"),
    ("moon", "Clear", "M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z"),
    ("part", "Partly cloudy", "M8 6.5a4 4 0 0 1 7.3 1.2M3.5 9.5l1 .5M8 2.5v1.5M7 19h10a4 4 0 0 0 0-8 5.5 5.5 0 0 0-10.4 1.6A3.2 3.2 0 0 0 7 19z"),
    ("cloud", "Cloudy", "M7 19h10a4 4 0 0 0 0-8 5.5 5.5 0 0 0-10.4 1.6A3.2 3.2 0 0 0 7 19z"),
    ("fog", "Fog", "M4 9h16M3 13h18M5 17h14"),
    ("rain", "Rain", "M7 15h10a4 4 0 0 0 0-8 5.5 5.5 0 0 0-10.4 1.6A3.2 3.2 0 0 0 7 15zM8 18l-1 3M12 18l-1 3M16 18l-1 3"),
    ("snow", "Snow", "M7 15h10a4 4 0 0 0 0-8 5.5 5.5 0 0 0-10.4 1.6A3.2 3.2 0 0 0 7 15zM8 19h.01M12 21h.01M16 19h.01"),
    ("storm", "Storm", "M7 15h10a4 4 0 0 0 0-8 5.5 5.5 0 0 0-10.4 1.6A3.2 3.2 0 0 0 7 15zM12.5 14l-2 4h3l-2 4"),
];
const CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
fn wx(code: f64, day: bool) -> (&'static str, &'static str) { // (extras.js wxOf)
    let c = code as i64;
    let k = match c { 0 | 1 => if day { 0 } else { 1 }, 2 => 2, 3 => 3, 45 | 48 => 4, 71..=77 | 85 | 86 => 6, c if c >= 95 => 7, _ => 5 };
    (WX[k].1, WX[k].2)
}
use crate::gfx::lu;
const CARD: f32 = 280.0;
const GAP: f32 = 14.0;
const SMALL_H: f32 = 15.39;   // the card's heading: 11px, line-height normal
const ROW: f32 = 26.0;        // a to-do row, 2 apart
const ADD_H: f32 = 36.19;     // the add box: 13px text, 8px 10px inside, a 1px edge
const STAT_ROW_H: f32 = 24.0; // a PC stats line: 13px text and 5 under it
const STAT_CORES_H: f32 = 48.0; // ...and the cores line: the label, then a row of bars 18 high
const DAYS_H: f32 = 73.59;    // the weather's three days

struct Fonts { small: Font, p: Font, big: Font, row: Font, add: Font, d12: Font, d12b: Font, d11: Font }

pub struct Widgets {
    pub weather: J, pub stats: J, pub lines: Vec<String>, wx_key: String, wx_next: Option<Instant>, wx_n: u32, // wx_next: when to ask again; wx_n: which ask is the newest (an older answer landing late is dropped)
    pub todos: Vec<(String, bool)>, todo_asked: bool, todo_ok: bool, removed: Option<Instant>, fixed: bool, // fixed: sample data (the snapshot check): never asked for
    pub add: TextField, pub typing: bool,
    scroll: f32, scroll_max: f32,
    fonts: Option<Fonts>,
    pub spots: Vec<(D2D_RECT_F, Hit)>, // (emptied by the window at the start of each frame)
    pub hover: Option<Hit>, bare: bool, no_add: bool, // bare: a piece you placed yourself, without the glass; no_add: ...on another monitor, where nothing can be typed
    pub add_at: Option<(f32, f32, f32, f32)>, // where the cards the add box was last drawn in start on the window, and how big they are, across and down
}
impl Widgets {
    pub fn new() -> Widgets {
        let mut add = TextField::new("Add a task\u{2026}"); add.max = 200;
        Widgets { weather: J::Null, stats: J::Null, lines: vec![], wx_key: String::new(), wx_next: None, wx_n: 0, todos: vec![], todo_asked: false, todo_ok: false, removed: None, fixed: false, add, typing: false, scroll: 0.0, scroll_max: 0.0, fonts: None, spots: vec![], hover: None, bare: false, no_add: false, add_at: None }
    }
    pub fn is_fixed(&self) -> bool { self.fixed }
    // the snapshot check: {"weather": {...}, "todo": [...]} as the hub would answer
    pub fn demo(&mut self, j: &J) { self.fixed = true; self.weather = j.get("weather").clone(); self.stats = j.get("stats").clone(); self.todos = todo_list(j.get("todo")); }
    // what to ask the hub for now (the cards shown; the place or unit changed; the weather 15 minutes old, or a minute after it could not be read)
    pub fn wants(&mut self, on: &[String], city: &str, unit: &str) -> Vec<(String, String)> {
        let mut v = vec![];
        if self.fixed { return v; }
        if on.iter().any(|w| w == "weather") {
            let key = format!("{city}|{unit}");
            if key != self.wx_key || self.wx_next.is_none_or(|t| Instant::now() >= t) { if key != self.wx_key { self.weather = J::Null; } /* (another town's must not stay up if this one can't be read) */ self.wx_key = key; self.wx_next = Some(Instant::now() + Duration::from_secs(900)); self.wx_n += 1; v.push((format!("w:weather:{}", self.wx_n),format!("/weather?u={unit}"))); }
        }
        if on.iter().any(|w| w == "todo") && !self.todo_asked { self.todo_asked = true; v.push(("w:todo".into(), "/todo".into())); }
        v
    }
    pub fn on_net(&mut self, what: &str, body: Vec<u8>) {
        let j = J::parse(&String::from_utf8_lossy(&body));
        match what {
            w if w.starts_with("weather:") => if w[8..] == self.wx_n.to_string() { if j == J::Null || j.get("error").truthy() { self.wx_next = Some(Instant::now() + Duration::from_secs(60)); if self.weather.get("now") == &J::Null { self.weather = J::Obj(vec![("error".into(), J::Bool(true))]); } } else { self.weather = j; } }, // a failed answer asks again in 60s and leaves the weather already shown; an answer to an older ask (the town or unit changed since) is dropped
            "todo" => if j == J::Null { self.todo_asked = false; } else { self.todos = todo_list(&j); self.todo_ok = true; }, // a failed read asks again, and never stands in as an empty list a later save would write over the real one
            _ => {}
        }
        self.tell();
    }
    // the pieces on the other monitors show the same
    fn tell(&self) { crate::npieces::share(|s| { s.weather = self.weather.clone(); s.todos = self.todos.clone(); s.place = self.wx_key.clone(); s.v += 1; }); }
    pub fn copy(&mut self) { crate::npieces::share(|s| { self.weather = s.weather.clone(); self.todos = s.todos.clone(); self.wx_key = s.place.clone(); }); self.no_add = true; }
    // One card as a piece you placed (Edit look), as big as its box allows and without the glass; its spots are on the window's own coordinates
    pub fn piece(&mut self, rt: &ID2D1RenderTarget, kind: &str, r: D2D_RECT_F, acc: D2D1_COLOR_F, caret: Option<bool>) {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let k = (w / CARD).min(h / self.card_h(kind));
        let (ox, oy) = (r.left + (w - CARD * k) / 2.0, r.top);
        let mut old = gfx::Matrix3x2::default();
        unsafe { rt.GetTransform(&mut old); rt.SetTransform(&(gfx::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: ox, M32: oy } * old)); }
        let n = self.spots.len(); self.bare = true;
        self.draw(rt, 0.0, 0.0, CARD, &[kind.to_string()], acc, self.hover, caret);
        self.bare = false; unsafe { rt.SetTransform(&old); }
        for s in &mut self.spots[n..] { s.0 = D2D_RECT_F { left: ox + s.0.left * k, right: ox + s.0.right * k, top: oy + s.0.top * k, bottom: oy + s.0.bottom * k }; }
        if kind == "todo" { self.add_at = Some((ox, oy, k, k)); }
    }
    // a point of the window as the add box sees it (no add box drawn: as it is)
    pub fn add_xy(&self, x: f32, y: f32) -> (f32, f32) { self.add_at.map_or((x, y), |(ox, oy, kx, ky)| ((x - ox) / kx, (y - oy) / ky)) }
    fn save(&self) {
        self.tell();
        let body = format!("[{}]", self.todos.iter().map(|(t, d)| format!("{{\"t\":{},\"d\":{d}}}", crate::json_text(t))).collect::<Vec<_>>().join(","));
        let n = SAVE_N.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        // saves may finish out of order: a newer one taken means this one is stale
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150)); // (a newer save within 150ms replaces this one)
            let mut told = false;
            while SAVE_N.load(std::sync::atomic::Ordering::SeqCst) == n && crate::net::send("/todo", true, &body).is_none() { // (the disk is full, or another program has the file: said once, then again until it works or a newer save takes over)
                if !std::mem::replace(&mut told, true) { if let Some(p) = crate::KEY_PROXY.get() { if let Ok(p) = p.lock() { let _ = p.send_event(crate::Msg::Net(crate::nhome::ID, "p:toast".into(), b"Couldn't save your to-do list, trying again".to_vec())); } } }
                std::thread::sleep(Duration::from_secs(5));
            }
        });
    }
    // None when DirectWrite can't make a font: the caller skips the frame
    fn fonts(&mut self) -> Option<&Fonts> {
        if gfx::fonts_stale("widgets", 0) { self.fonts = None; }   // (Edit look's "one font for everything")
        if self.fonts.is_none() {
            let t = "Segoe UI Variable Text"; let f = |w, sz| gfx::font(t, w, sz);
            self.fonts = (|| Some(Fonts { small: f(600, 11.0)?, p: f(400, 13.0)?, big: gfx::font("Segoe UI Variable Display", 300, 44.0)?, row: f(400, 14.0)?, add: f(400, 13.0)?, d12: f(400, 12.0)?, d12b: f(700, 12.0)?, d11: f(400, 11.0)? }))();
        }
        self.fonts.as_ref()
    }

    // ---- the layout: each card's height, then the rows they wrap into (each as tall as its tallest card) ----
    fn card_h(&mut self, kind: &str) -> f32 {
        let inner = match kind {
            "weather" => {
                let w = &self.weather;
                if w.get("now") == &J::Null { let n = self.message().map_or(1, |m| self.fonts().and_then(|f| gfx::lines(&f.p, &m, 242.0, lu(18.85), 0.0, 9)).map_or(1, |l| l.1)); n as f32 * lu(18.85) }
                else { 44.0 + 10.0 + DAYS_H }
            }
            "todo" => { let n = self.todos.len() as f32; (n * ROW + (n - 1.0).max(0.0) * 2.0).min(150.0) + 10.0 + ADD_H }
            "stats" => self.stat_rows().iter().map(|k| if *k == "cores" { STAT_CORES_H } else { STAT_ROW_H }).sum::<f32>(),
            _ => { let (lead, days, _) = month(); let rows = (lead + days).div_ceil(7) as f32; SMALL_H + 2.0 + rows * 22.8 + rows * 2.0 }
        };
        (34.0 + SMALL_H + 10.0 + inner).max(150.0)
    }
    // where each card goes in a box `w` wide: (kind, x, y, height); and the height of it all
    fn place(&mut self, on: &[String], w: f32) -> (Vec<(String, f32, f32, f32)>, f32) {
        let kinds: Vec<String> = ["weather", "todo", "calendar", "stats"].iter().filter(|k| on.iter().any(|o| o == *k)).map(|k| k.to_string()).collect();
        let per = (((w + GAP) / (CARD + GAP)).floor() as usize).max(1);
        let (mut out, mut y) = (vec![], 0.0);
        for line in kinds.chunks(per) {
            let hh = line.iter().map(|k| self.card_h(k)).fold(0.0, f32::max);
            let lw = line.len() as f32 * (CARD + GAP) - GAP;
            for (i, k) in line.iter().enumerate() { out.push((k.clone(), (w - lw) / 2.0 + i as f32 * (CARD + GAP), y, hh)); }
            y += hh + GAP;
        }
        (out, (y - GAP).max(0.0))
    }
    pub fn height(&mut self, on: &[String], w: f32) -> f32 { self.place(on, w).1 }
    // the PC stats lines to show, in a fixed order: the ones picked (a PC with no battery has no battery line)
    fn stat_rows(&self) -> Vec<&'static str> { ["net", "gpu", "cores", "disk", "uptime", "battery"].into_iter().filter(|k| self.lines.iter().any(|l| l == k) && (*k != "battery" || self.stats.has("battery"))).collect() }
    fn message(&self) -> Option<String> {
        let w = &self.weather;
        if w.get("now") != &J::Null { return None; }
        Some(if *w == J::Null { "Checking\u{2026}".into() } else if w.get("need").str() == "city" { "Type your town or city in Settings > Home > Widgets.".into() }
            else if w.get("need").str() == "place" { format!("Couldn't find {}. Try another spelling in Settings.", self.wx_key.split('|').next().unwrap_or("")) } else { "Couldn't reach the weather just now.".into() })
    }

    // ---- drawing, in the box at (x, y) `w` wide; hover: the spot under the mouse; caret: the add box focused (blink) ----
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, x: f32, y: f32, w: f32, on: &[String], acc: D2D1_COLOR_F, hover: Option<Hit>, caret: Option<bool>) {
        if on.iter().any(|o| o == "todo") { self.add_at = None; }
        let (cards, _) = self.place(on, w);
        let Some(f) = self.fonts().map(|f| f as *const Fonts) else { return };
        let f = unsafe { &*f }; // (the fonts live as long as self; the cards below borrow self mutably)
        let (dim, text) = (gfx::c_dim(), gfx::c_text());
        let small = |t: &str, ix: f32, iy: f32| if let Some(l) = gfx::line(&f.small, &t.to_uppercase(), 242.0, SMALL_H, 1.32) { gfx::text(rt, &l, ix, iy, dim); };
        let centred = |font: &Font, t: &str, cx: f32, ty: f32, lh: f32, c: D2D1_COLOR_F| if let Some(l) = gfx::line(font, t, 200.0, lh, 0.0) { gfx::text(rt, &l, cx - l.width / 2.0, ty, c); };
        for (kind, cx, cy, ch) in cards {
            let r = gfx::snap(rect(x + cx, y + cy, CARD, ch), gfx::scale_of(rt));
            if !self.bare { gfx::fill(rt, r, 18.0, hex("#ffffff0d", 1.0)); gfx::border(rt, r, 18.0, hex("#ffffff14", 1.0)); }
            let (ix, iy, bottom) = (r.left + 19.0, r.top + 17.0, r.bottom - 17.0);
            let by = iy + SMALL_H + 10.0; // under the heading
            match kind.as_str() {
                "weather" => {
                    if let Some(m) = self.message() {
                        small("Weather", ix, iy);
                        if let Some((l, _)) = gfx::lines(&f.p, &m, 242.0, lu(18.85), 0.0, 9) { gfx::text(rt, &l, ix, by, dim); }
                        continue;
                    }
                    let wd = &self.weather;
                    small(wd.get("place").str(), ix, iy);
                    // now: the icon in the accent, the temperature big and light, the sky and "Feels" beside it
                    let (name, icon) = wx(wd.get("now").get("code").num(), wd.get("now").get("day").truthy());
                    gfx::svg_stroke(rt, icon, ix, by + 2.0, 40.0, 1.8, acc);
                    let tx = ix + 52.0;
                    let tw = gfx::line(&f.big, &format!("{}\u{b0}", wd.get("now").get("t").num()), 200.0, 44.0, 0.0).map_or(0.0, |l| { gfx::text(rt, &l, tx, by, text); l.width });
                    let sx = tx + tw + 12.0; let sl = lu(17.55);
                    if let Some(l) = gfx::line(&f.p, name, 242.0 - (sx - ix), sl, 0.0) { gfx::text(rt, &l, sx, by + (44.0 - 2.0 * sl) / 2.0, text); }
                    if let Some(l) = gfx::line(&f.p, &format!("Feels {}\u{b0}", wd.get("now").get("feels").num()), 242.0 - (sx - ix), sl, 0.0) { gfx::text(rt, &l, sx, by + (44.0 - 2.0 * sl) / 2.0 + sl, dim); }
                    // the next three days, at the card's foot: the day, its icon, high and low
                    let dy = bottom - DAYS_H; let dw = (242.0 - 12.0) / 3.0;
                    for (n, d) in wd.get("days").arr().iter().skip(1).take(3).enumerate() {
                        let dx = ix + n as f32 * (dw + 6.0); let mid = dx + dw / 2.0;
                        gfx::fill(rt, rect(dx, dy, dw, DAYS_H), 10.0, hex("#ffffff08", 1.0));
                        centred(&f.d12, weekday(d.get("d").str()), mid, dy + 6.0, 16.8, dim);
                        gfx::svg_stroke(rt, wx(d.get("code").num(), true).1, mid - 10.0, dy + 26.8, 20.0, 1.8, text);
                        let (hi, lo) = (format!("{}\u{b0} ", d.get("hi").num()), format!("{}\u{b0}", d.get("lo").num()));
                        let (hl, ll) = (gfx::line(&f.d12, &hi, 100.0, 16.8, 0.0), gfx::line(&f.d12, &lo, 100.0, 16.8, 0.0));
                        let (hw, lw) = (hl.as_ref().map_or(0.0, |l| l.width), ll.as_ref().map_or(0.0, |l| l.width));
                        if let Some(l) = &hl { gfx::text(rt, l, mid - (hw + lw) / 2.0, dy + 50.8, text); }
                        if let Some(l) = &ll { gfx::text(rt, l, mid - (hw + lw) / 2.0 + hw, dy + 50.8, dim); }
                    }
                }
                "todo" => {
                    small("To do", ix, iy);
                    // the list (at most 150 high, then it scrolls): a round tick, the task, an ✕ while the row is hovered
                    let n = self.todos.len() as f32;
                    let full = (n * ROW + (n - 1.0).max(0.0) * 2.0).max(0.0);
                    let lh = full.min(150.0);
                    self.scroll_max = full - lh; self.scroll = self.scroll.clamp(0.0, self.scroll_max);
                    let list = rect(ix, by, 242.0, lh);
                    if lh > 0.0 { self.spots.push((list, Hit::List)); }
                    unsafe { rt.PushAxisAlignedClip(&list, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
                    for (i, (t, done)) in self.todos.iter().enumerate() {
                        let ry = by + i as f32 * (ROW + 2.0) - self.scroll;
                        if ry + ROW < by || ry > by + lh { continue; }
                        let vis = |r: D2D_RECT_F| D2D_RECT_F { top: r.top.max(list.top), bottom: r.bottom.min(list.bottom), ..r };
                        self.spots.push((vis(rect(ix, ry, 242.0, ROW)), Hit::Row(i)));
                        let lit = matches!(hover, Some(Hit::Row(j) | Hit::Tick(j) | Hit::Remove(j)) if j == i);
                        let tick = rect(ix + 2.0, ry + 3.0, 20.0, 20.0);
                        if *done { gfx::circle(rt, tick.left + 10.0, tick.top + 10.0, 10.0, acc); gfx::svg_stroke(rt, CHECK, tick.left + 4.0, tick.top + 4.0, 12.0, 3.0, rgba(255, 255, 255, 1.0)); }
                        else { gfx::ring(rt, tick, 2.0, if hover == Some(Hit::Tick(i)) { acc } else { hex("#ffffff4d", 1.0) }); }
                        self.spots.push((vis(tick), Hit::Tick(i)));
                        let xw = 21.81;
                        if let Some(l) = gfx::line(&f.row, t, 242.0 - 28.0 - 6.0 - xw - 4.0, lu(19.6), 0.0) {
                            let (tx, ty) = (ix + 28.0, ry + 3.2);
                            gfx::text(rt, &l, tx, ty, if *done { dim } else { text });
                            if *done { gfx::fill(rt, rect(tx, gfx::px(ty + l.baseline - 4.0, gfx::scale_of(rt)), l.width, 1.0), 0.0, dim); } // (text-decoration: line-through)
                        }
                        // (the ✕ is there, unseen, while the row is not hovered: opacity 0 on the page; another monitor knows no hover, so it always shows there)
                        let xr = rect(ix + 242.0 - 2.0 - xw, ry + (ROW - 16.8) / 2.0, xw, 16.8);
                        if lit || self.no_add { centred(&f.d12, "\u{2715}", xr.left + xw / 2.0, xr.top, 16.8, if hover == Some(Hit::Remove(i)) { text } else { dim }); }
                        self.spots.push((vis(xr), Hit::Remove(i)));
                    }
                    unsafe { rt.PopAxisAlignedClip(); }
                    if self.scroll_max > 0.0 { // its thin scrollbar
                        let th = (lh * lh / full).max(18.0);
                        gfx::fill(rt, rect(ix + 242.0 - 6.0, by + self.scroll / self.scroll_max * (lh - th), 6.0, th), 3.0, hex("#ffffff24", 1.0));
                    }
                    if self.no_add { continue; }
                    // the add box, at the card's foot (lit in the accent while typed in)
                    let ar = rect(ix, bottom - ADD_H, 242.0, ADD_H);
                    gfx::fill(rt, ar, 10.0, hex("#ffffff0a", 1.0));
                    gfx::border(rt, ar, 10.0, if caret.is_some() { D2D1_COLOR_F { a: 0.7, ..acc } } else { hex("#ffffff14", 1.0) });
                    self.add.draw_text(rt, rect(ar.left + 11.0, ar.top + 9.0, 242.0 - 22.0, lu(18.2)), &f.add, acc, caret);
                    self.spots.push((ar, Hit::Add));
                }
                "stats" => {
                    small("PC stats", ix, iy);
                    let st = &self.stats; let lh = lu(18.85);
                    let mut ry = by;
                    for k in self.stat_rows() {
                        let label = match k { "net" => "Network", "gpu" => "GPU", "cores" => "CPU cores", "disk" => "Disk", "uptime" => "Uptime", _ => "Battery" };
                        let pct = |key: &str| if st.get(key).is_num() { format!("{}%", st.get(key).num()) } else { "\u{2014}".into() };
                        let val = match k {
                            "net" => format!("\u{2193} {}  \u{2191} {}", rate(st.get("netDown").num()), rate(st.get("netUp").num())),
                            "gpu" => pct("gpu"), "disk" => pct("diskBusy"), "uptime" => up_text(st.get("uptime").num()),
                            "battery" => format!("{}%{}", st.get("battery").num(), if st.get("charging").truthy() { " charging" } else { "" }),
                            _ => String::new(),
                        };
                        if let Some(l) = gfx::line(&f.p, label, 242.0, lh, 0.0) { gfx::text(rt, &l, ix, ry, dim); }
                        if let Some(l) = gfx::line(&f.p, &val, 242.0, lh, 0.0) { gfx::text(rt, &l, ix + 242.0 - l.width, ry, text); }
                        if k == "cores" { // one thin bar per core, as tall as it is busy
                            let cs = st.get("cores").arr(); let n = cs.len().max(1) as f32; let bw = ((242.0 - (n - 1.0) * 2.0) / n).clamp(2.0, 14.0);
                            for (i, c) in cs.iter().enumerate() {
                                let bx = ix + i as f32 * (bw + 2.0);
                                gfx::fill(rt, rect(bx, ry + lh + 6.0, bw, 18.0), 1.5, hex("#ffffff14", 1.0));
                                let h = (c.num() as f32 / 100.0 * 18.0).clamp(1.0, 18.0);
                                gfx::fill(rt, rect(bx, ry + lh + 6.0 + 18.0 - h, bw, h), 1.5, acc);
                            }
                        }
                        ry += if k == "cores" { STAT_CORES_H } else { STAT_ROW_H };
                    }
                }
                _ => {
                    let t = crate::nhome::local_time();
                    let (lead, days, today) = month();
                    small(&format!("{} {}", crate::nhome::MONTHS[(t.month as usize).clamp(1, 12) - 1], t.year), ix, iy);
                    // the week starts as the Windows region says; today in the accent
                    let cw = (242.0 - 12.0) / 7.0;
                    let start = crate::nnotify::week_start();
                    for i in 0..7 { centred(&f.d11, &crate::nhome::DAYS[(start + i) % 7][..1], ix + i as f32 * (cw + 2.0) + cw / 2.0, by, SMALL_H, dim); }
                    for d in 0..days {
                        let c = lead + d;
                        let (gx, gy) = (ix + (c % 7) as f32 * (cw + 2.0), by + SMALL_H + 2.0 + 2.0 + (c / 7) as f32 * (22.8 + 2.0));
                        let now = d + 1 == today;
                        if now { gfx::fill(rt, gfx::snap(rect(gx, gy, cw, 22.8), gfx::scale_of(rt)), 7.0, acc); }
                        centred(if now { &f.d12b } else { &f.d12 }, &(d + 1).to_string(), gx + cw / 2.0, gy + 3.0, 16.8, if now { rgba(255, 255, 255, 1.0) } else { text });
                    }
                }
            }
        }
    }

    // ---- the mouse and the keys ----
    // pressed: on the add box it takes the keys (and places the caret); anywhere else they leave it
    pub fn press(&mut self, at: Option<Hit>, x: f32, y: f32, shift: bool) -> bool {
        let was = self.typing;
        self.typing = at == Some(Hit::Add);
        if self.typing { self.add.on_mouse(Mouse::Down, x, y, shift); }
        was || self.typing
    }
    pub fn drag(&mut self, x: f32, y: f32) -> bool { self.add.dragging() && self.add.on_mouse(Mouse::Drag, x, y, false) != Did::No }
    pub fn mouse_up(&mut self) { self.add.on_mouse(Mouse::Up, 0.0, 0.0, false); }
    // clicked (pressed and let go on it): a tick done / not done, an ✕ removes it; saved at once
    pub fn click(&mut self, at: Hit) -> bool {
        if !self.todo_ok && !self.fixed && matches!(at, Hit::Tick(_) | Hit::Remove(_)) { return false; } // (the saved list was not read yet: a save now would overwrite it)
        match at {
            Hit::Tick(i) => { if let Some(t) = self.todos.get_mut(i) { t.1 = !t.1; } }
            Hit::Remove(_) if self.removed.is_some_and(|t| t.elapsed().as_millis() < 500) => return false, // (a double-click: the next task has moved up under the mouse)
            Hit::Remove(i) => { self.removed = Some(Instant::now()); if i < self.todos.len() { self.todos.remove(i); } }
            _ => return false,
        }
        self.save(); true
    }
    pub fn wheel(&mut self, dy: f32) -> bool { let to = (self.scroll - dy).clamp(0.0, self.scroll_max); if to != self.scroll { self.scroll = to; return true; } false }
    // a key while the add box has them: Enter adds the task, Esc leaves the box; the rest edit it
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool) -> bool {
        match key {
            "Enter" => { if !self.todo_ok && !self.fixed { return false; } let t = self.add.value.trim().to_string(); if t.is_empty() || self.todos.len() >= 100 { return false; } self.todos.push((t, false)); self.add.set(""); self.scroll = f32::MAX; self.save(); true }
            "Escape" => { self.typing = false; true }
            _ => self.add.on_key(key, ctrl, shift) != Did::No,
        }
    }
    pub fn typed(&mut self, t: &str) -> bool { self.add.on_char(t) != Did::No }
}

pub static SAVE_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
// this month: the empty days before the 1st (the week starts as the Windows region says, as the clock panel), how many days, today
fn month() -> (usize, usize, usize) {
    let t = crate::nhome::local_time();
    let (y, m) = (t.year as i32, t.month as u32);
    (crate::nnotify::lead(y, m, crate::nnotify::week_start()), crate::nnotify::days_in(y, m) as usize, t.day as usize)
}
// "2026-12-11" -> "Fri" (Sakamoto's method)
fn weekday(date: &str) -> &'static str {
    let p: Vec<i32> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 3 { return ""; }
    let (mut y, m, d) = (p[0], p[1], p[2]);
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    if m < 3 { y -= 1; }
    let w = (y + y / 4 - y / 100 + y / 400 + T[((m - 1).clamp(0, 11)) as usize] + d).rem_euclid(7);
    &crate::nhome::DAYS[w as usize][..3]
}
// bytes per second as "80 KB/s" or "1.2 MB/s"
pub fn rate(b: f64) -> String { if b >= 1048576.0 { format!("{:.1} MB/s", b / 1048576.0) } else if b >= 1024.0 { format!("{:.0} KB/s", b / 1024.0) } else { format!("{:.0} B/s", b) } }
// seconds up as "3 d 4 h" or "5 h 12 min"
fn up_text(s: f64) -> String { let m = (s / 60.0) as u64; if m >= 1440 { format!("{} d {} h", m / 1440, m % 1440 / 60) } else { format!("{} h {} min", m / 60, m % 60) } }
fn todo_list(j: &J) -> Vec<(String, bool)> { j.arr().iter().filter(|x| !x.get("t").str().trim().is_empty()).map(|x| (x.get("t").str().to_string(), x.get("d").truthy())).collect() }

#[cfg(test)]
mod tests {
    #[test]
    fn weather_again_after_a_failure() {
        let mut w = super::Widgets::new(); let on = ["weather".to_string()];
        let secs = |w: &super::Widgets| w.wx_next.unwrap().duration_since(std::time::Instant::now()).as_secs();
        assert_eq!(w.wants(&on, "Oslo", "c").len(), 1); assert!(w.wants(&on, "Oslo", "c").is_empty() && secs(&w) > 800);
        w.on_net("weather:1", br#"{"error":true}"#.to_vec()); assert!(secs(&w) <= 60 && w.weather.get("error").truthy());
        w.wx_next = None; w.wants(&on, "Oslo", "c"); w.on_net("weather:2", br#"{"now":{"t":3}}"#.to_vec()); assert!(secs(&w) > 800);
        w.wx_next = None; w.wants(&on, "Oslo", "c"); w.on_net("weather:3", vec![]); assert!(secs(&w) <= 60 && w.weather.get("now").get("t").num() == 3.0); // the weather shown stays
        assert_eq!(w.wants(&on, "Bergen", "c").len(), 1); assert!(w.weather == crate::json::J::Null); // ...but not for another town
    }
    #[test]
    fn days() {
        assert_eq!(super::weekday("2026-12-11"), "Fri");
        assert_eq!(super::weekday("2024-02-29"), "Thu");
        assert_eq!(super::weekday("2000-01-01"), "Sat");
    }
    #[test]
    fn stat_words() {
        assert_eq!(super::rate(80.0 * 1024.0), "80 KB/s"); assert_eq!(super::rate(1.2 * 1048576.0), "1.2 MB/s"); assert_eq!(super::rate(5.0), "5 B/s");
        assert_eq!(super::up_text(3.0 * 86400.0 + 4.0 * 3600.0), "3 d 4 h"); assert_eq!(super::up_text(5.0 * 3600.0 + 12.0 * 60.0), "5 h 12 min");
    }
}
