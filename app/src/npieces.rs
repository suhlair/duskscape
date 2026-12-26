// ---- the pieces that keep themselves up to date, put anywhere in Edit look: PC stats (here), weather, calendar and
// to-do (the cards of nwidgets.rs, without their glass), the sound's visualizer (nhome.rs dots_draw) ----
// Home reads what they show (the PC's stats every 3 seconds, only while such a piece is on a screen that can be seen)
// and leaves it here, so the pieces on your other monitors (nbg.rs) draw from the same readings and ask for nothing.
use crate::gfx::{self, hex, rect};
use crate::json::J;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;

// what a stat piece can show (hub\look.rs clean_decor has the same ids), and as what
pub const STATS: [(&str, &str); 6] = [("cpu", "CPU"), ("ram", "Memory"), ("gpu", "Graphics"), ("net", "Network"), ("disk", "Disk"), ("battery", "Battery")];
pub const SHOWS: [(&str, &str); 4] = [("ring", "Ring"), ("bar", "Bar"), ("number", "Number"), ("graph", "Graph")];
const KEEP: usize = 60; // readings a graph shows (3 minutes)

#[derive(Default)]
pub struct Share {
    pub v: u64, // goes up with every change: another monitor's pieces draw again when it does
    pub stats: J, hist: VecDeque<[f32; 6]>, at: Option<Instant>, pub song: J, pub games: Vec<String>, // games: the ids drawn with round corners
    pub home: (f32, f32), // the main screen's size: where the pieces for the other monitors were placed
    pub weather: J, pub todos: Vec<(String, bool)>, pub place: String,
    pub seen: Option<Instant>, // when another monitor last really drew a stat piece (covered ones do not count)
}
thread_local! { static SHARE: RefCell<Share> = RefCell::new(Share { stats: J::Null, song: J::Null, weather: J::Null, ..Default::default() }); } // (every window draws on the one thread)
pub fn share<T>(f: impl FnOnce(&mut Share) -> T) -> T { SHARE.with(|s| f(&mut s.borrow_mut())) }
// each reading as one number: percent, or for the network bytes a second both ways (NaN: this PC has none)
fn reading(st: &J) -> [f32; 6] {
    let n = |k: &str| if st.get(k).is_num() { st.get(k).num() as f32 } else { f32::NAN };
    [n("cpu"), n("ram"), n("gpu"), n("netDown") + n("netUp"), n("diskBusy"), n("battery")]
}
// (nothing was read for a while, a game or another page: the graph starts afresh, or old readings would look minutes old)
pub fn stats_in(st: &J) { share(|s| { if s.at.replace(Instant::now()).is_some_and(|t| t.elapsed().as_secs() >= 15) { s.hist.clear(); } s.stats = st.clone(); s.hist.push_back(reading(st)); while s.hist.len() > KEEP { s.hist.pop_front(); } s.v += 1; }) }
// the song changed, or plays or not (Home says so each tick)
pub fn song_in(song: &J) { share(|s| { if ["title", "artist", "playing"].iter().any(|k| s.song.get(k) != song.get(k)) { s.song = song.clone(); s.v += 1; } }) }
// what the clock, the date and the song name you added say now
pub fn words(s: &J, song: &J) -> [String; 3] {
    let now = crate::nhome::local_time(); let (t, a) = (song.get("title").str(), song.get("artist").str());
    [crate::nhome::clock_text(&now, s.get("clock24").truthy()), crate::nhome::date_text(&now), if t.is_empty() { "Nothing playing".into() } else if a.is_empty() { t.into() } else { format!("{t} \u{b7} {a}") }]
}
// how full each reading is, 0..1: percent as it is, the network beside its own highest lately (at least 1 MB a second, or a quiet line would look busy)
fn fulls(hist: &VecDeque<[f32; 6]>, i: usize) -> Vec<f32> {
    let top = if i == 3 { hist.iter().map(|h| h[3]).filter(|v| v.is_finite()).fold(1048576.0, f32::max) } else { 100.0 };
    hist.iter().map(|h| if h[i].is_finite() { (h[i] / top).clamp(0.0, 1.0) } else { 0.0 }).collect()
}

// One stat in the box `r`; everything grows with the box. `mark`: the ring, bar, line or number's colour.
pub fn stat(rt: &ID2D1RenderTarget, d: &J, r: D2D_RECT_F, mark: D2D1_COLOR_F) {
    let i = STATS.iter().position(|s| s.0 == d.get("what").str()).unwrap_or(0);
    let show = d.get("show").str();
    let (now, hist) = share(|s| {
        let mut h = fulls(&s.hist, i);
        if std::env::var_os("DUSKSCAPE_BARS_SAMPLE").is_some() { h = (0..KEEP).map(|n| { let t = n as f32; (0.35 + 0.2 * (t * 0.37).sin() + 0.15 * (t * 0.9).cos()).clamp(0.0, 1.0) }).chain(h.last().copied()).collect(); } // (snapshots: a made-up past, there is only one reading)
        let st = &s.stats; let pct = |k: &str| if st.get(k).is_num() { format!("{}%", st.get(k).num()) } else { "\u{2014}".into() };
        (match i { 1 => pct("ram"), 2 => pct("gpu"), 4 => pct("diskBusy"), 5 => pct("battery"), 0 => pct("cpu"),
            _ if !st.get("netDown").is_num() => "\u{2014}".into(),
            _ if show == "ring" => crate::nwidgets::rate(st.get("netDown").num() + st.get("netUp").num()),
            _ => format!("\u{2193} {}  \u{2191} {}", crate::nwidgets::rate(st.get("netDown").num()), crate::nwidgets::rate(st.get("netUp").num())) }, h)
    });
    let full = hist.last().copied().unwrap_or(0.0);
    let (w, h, label) = (r.right - r.left, r.bottom - r.top, STATS[i].1);
    let (fam, bold) = (d.get("font").str(), d.get("bold").truthy());
    // a line of text `size` tall, smaller where it would not fit `max`; at the left, the middle or the right of what is there
    let put = |t: &str, size: f32, max: f32, x: f32, y: f32, at: f32, c: D2D1_COLOR_F| {
        let fam = if fam.is_empty() { "Segoe UI Variable Display" } else { fam }; let wt = if bold { 700 } else { 400 };
        let size0 = size.round().max(6.0);
        let Some(f) = crate::neditor::made(fam, wt, size0) else { return };
        let tw = gfx::width(&f, t, 0.0);
        let size1 = if tw > max { (size0 * max / tw).floor().max(6.0) } else { size0 };
        let Some(f) = (if size1 == size0 { Some(f) } else { crate::neditor::made(fam, wt, size1) }) else { return };
        let lh = (size1 * 1.25).round();
        if let Some(l) = gfx::line(&f, t, max + 2.0, lh, 0.0) { gfx::text(rt, &l, x + (max - l.width).max(0.0) * at, y + (size0 - size1) * 0.6, c); }
    };
    let (text, dim, track) = (gfx::c_text(), gfx::c_dim(), hex("#ffffff24", 1.0));
    match show {
        "number" => { put(&now, h * 0.58, w, r.left, r.top, 0.0, mark); put(label, h * 0.2, w, r.left, r.top + h * 0.74, 0.0, dim); }
        "bar" => {
            let (th, size) = ((h * 0.2).max(3.0), h * 0.42);
            put(label, size, w * 0.42, r.left, r.top, 0.0, dim); put(&now, size, w * 0.55, r.left + w * 0.45, r.top, 1.0, text);
            gfx::fill(rt, rect(r.left, r.bottom - th, w, th), th / 2.0, track);
            if full > 0.0 { gfx::fill(rt, rect(r.left, r.bottom - th, (w * full).max(th), th), th / 2.0, mark); }
        }
        "graph" => {
            let size = (h * 0.2).clamp(8.0, 40.0);
            put(label, size, w * 0.42, r.left, r.top, 0.0, dim); put(&now, size, w * 0.55, r.left + w * 0.45, r.top, 1.0, text);
            let (top, step) = (r.top + size * 1.5, w / (KEEP - 1) as f32);
            let hh = r.bottom - top - 1.0;
            gfx::fill(rt, rect(r.left, r.bottom - 1.0, w, 1.0), 0.0, track);
            let n = hist.len().min(KEEP);
            let mut pts: Vec<(f32, f32)> = hist[hist.len() - n..].iter().enumerate().map(|(k, v)| (r.right - (n - 1 - k) as f32 * step, r.bottom - 1.0 - v * hh)).collect();
            if n >= 2 {
                gfx::poly_line(rt, &pts, false, (h * 0.02).clamp(1.5, 4.0), mark);
                pts.push((r.right, r.bottom - 1.0)); pts.push((r.right - (n - 1) as f32 * step, r.bottom - 1.0));
                gfx::poly(rt, &pts, D2D1_COLOR_F { a: mark.a * 0.2, ..mark });
            }
        }
        _ => {
            let side = w.min(h); let sw = (side * 0.09).max(2.0);
            let (cx, cy, rad) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, (side - sw) / 2.0);
            gfx::ring(rt, rect(cx - side / 2.0, cy - side / 2.0, side, side), sw, track);
            let n = (full * 90.0).ceil() as usize; // (a point every 4 degrees, from the top round)
            let pts: Vec<(f32, f32)> = (0..=n).map(|k| { let a = (k as f32 / n.max(1) as f32 * full) * std::f32::consts::TAU; (cx + rad * a.sin(), cy - rad * a.cos()) }).collect();
            if full > 0.0 { gfx::poly_line(rt, &pts, false, sw, mark); for p in [pts[0], pts[n]] { gfx::circle(rt, p.0, p.1, sw / 2.0, mark); } }
            let inside = side - sw * 3.4;
            put(&now, side * 0.23, inside, cx - inside / 2.0, cy - side * 0.2, 0.5, text); put(label, side * 0.105, inside, cx - inside / 2.0, cy + side * 0.1, 0.5, dim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readings_and_how_full() {
        for n in 0..70 { stats_in(&J::parse(&format!(r#"{{"cpu":{n},"ram":50,"netDown":1048576,"netUp":{}}}"#, if n == 69 { 3145728 } else { 0 }))); }
        share(|s| {
            assert_eq!((s.hist.len(), s.v), (KEEP, 70)); // (only the last 3 minutes are kept)
            assert_eq!(fulls(&s.hist, 0).last(), Some(&0.69)); assert_eq!(fulls(&s.hist, 1)[0], 0.5);
            assert_eq!((fulls(&s.hist, 3)[0], fulls(&s.hist, 3)[59]), (0.25, 1.0)); // (the network: beside its own highest)
            assert_eq!(fulls(&s.hist, 5)[0], 0.0); // (no battery here)
        });
        share(|s| s.at = Instant::now().checked_sub(std::time::Duration::from_secs(20))); stats_in(&J::parse("{}")); assert_eq!(share(|s| s.hist.len()), 1); // (after a break: afresh)
    }
}
