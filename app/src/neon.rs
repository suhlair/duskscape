// Style "Neon" (Customize > Themes > Style): the sharp shapes it draws where Mix draws round ones. Everything here is
// straight lines and flat colour: a cover with a cut corner, a zigzag for the part of a song already played, a diamond
// to play, darts for previous and next, pills with a point, and a few stars and two shards behind it all.
use crate::gfx::{self, hex, rect};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget};

pub const GREEN: &str = "#39FF88";
pub const CRIMSON: &str = "#FF1F5A";
fn a(c: D2D1_COLOR_F, alpha: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { a: c.a * alpha, ..c } }
// a number 0..1 from a seed, the same every time (stars and glitches must not jump about between frames by chance)
pub fn rnd(seed: u32) -> f32 { let mut x = seed.wrapping_mul(747796405).wrapping_add(2891336453); x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737); ((x >> 22) ^ x) as f32 / u32::MAX as f32 }

// behind the page: faint stars, and a crimson shard in the top right and the bottom left corner
pub fn backdrop(rt: &ID2D1RenderTarget, w: f32, h: f32, top: f32, second: D2D1_COLOR_F) {
    for i in 0..80u32 { let (x, y, s) = (rnd(i * 3 + 1) * w, top + rnd(i * 3 + 2) * (h - top), if rnd(i * 3 + 3) > 0.8 { 2.0 } else { 1.0 }); gfx::fill(rt, rect(x.round(), y.round(), s, s), 0.0, hex("#ffffff", 0.12 + 0.3 * rnd(i + 900))); }
    gfx::poly(rt, &[(w, top), (w, top + 164.0), (w - 66.0, top)], second);
    gfx::poly(rt, &[(0.0, h), (0.0, h - 174.0), (44.0, h)], second);
}
// the album cover: its top right and bottom left corners cut off, a thin second-colour frame set off down and right, a spike of each colour
pub fn cover_shape(r: D2D_RECT_F) -> [(f32, f32); 6] {
    let c = ((r.right - r.left) * 0.12).min(60.0);
    [(r.left, r.top), (r.right - c, r.top), (r.right, r.top + c), (r.right, r.bottom), (r.left + c, r.bottom), (r.left, r.bottom - c)]
}
pub fn cover(rt: &ID2D1RenderTarget, b: Option<&ID2D1Bitmap>, r: D2D_RECT_F, acc: D2D1_COLOR_F, second: D2D1_COLOR_F) {
    let s = r.right - r.left; let p = cover_shape(r); let o = (s * 0.03).clamp(4.0, 14.0);
    if s > 150.0 { // (a small cover, Minimal's: the frame alone)
        gfx::poly(rt, &[(r.left + s * 0.72, r.top), (r.left + s * 0.9, r.top), (r.left + s * 1.1, r.top - s * 0.08)], second);
        gfx::poly(rt, &[(r.left + s * 0.14, r.bottom), (r.left + s * 0.3, r.bottom), (r.left - s * 0.05, r.bottom + s * 0.07)], acc);
    }
    gfx::poly_line(rt, &p.map(|(x, y)| (x + o, y + o)), true, 1.5, second);
    gfx::poly(rt, &p, hex("#0d1114", 1.0));
    if let Some(b) = b { gfx::draw_poly(rt, b, r, &p); }
    gfx::poly_line(rt, &p, true, 1.0, hex("#ffffff", 0.85));
}
// the song's progress: a zigzag in the accent as far as it has played, a dart at its tip pointing the way its last stroke
// goes, and a faint straight line for the rest
pub fn seek(rt: &ID2D1RenderTarget, x: f32, cy: f32, w: f32, part: f32, acc: D2D1_COLOR_F, second: D2D1_COLOR_F) {
    let e = w * part.clamp(0.0, 1.0); const STEP: f32 = 6.0; const AMP: f32 = 5.0;
    let mut pts = vec![(x, cy)]; let n = (e / STEP).floor() as usize;
    for i in 1..=n { pts.push((x + i as f32 * STEP, cy + if i % 2 == 1 { -AMP } else { AMP })); }
    // (the tip moves smoothly: the stroke being drawn is as long as the time into it)
    let f = e / STEP - n as f32; let (lx, ly) = *pts.last().unwrap(); let ny = cy + if (n + 1) % 2 == 1 { -AMP } else { AMP }; let ty = if n == 0 { cy + (ny - cy) * f } else { ly + (ny - ly) * f };
    let tip = (lx + STEP * f, ty); if f > 0.01 { pts.push(tip); }
    let (dx, dy) = (STEP, ny - if n == 0 { cy } else { ly }); let l = (dx * dx + dy * dy).sqrt(); let (ux, uy) = (dx / l, dy / l);
    gfx::fill(rt, rect(tip.0 + 18.0, cy - 0.5, (x + w - tip.0 - 18.0).max(0.0), 1.0), 0.0, hex("#ffffff", 0.3));
    if pts.len() > 1 { gfx::poly_line(rt, &pts, false, 1.5, acc); }
    let p = |f: f32, s: f32| (tip.0 + ux * f - uy * s, tip.1 + uy * f + ux * s);
    gfx::poly(rt, &[p(-4.0, -6.0), p(17.0, 0.0), p(-4.0, 6.0), p(1.0, 0.0)], second);
}
// play / pause: a diamond in the second colour, a thin white edge set off behind it; previous / next: an outlined dart
pub fn play(rt: &ID2D1RenderTarget, r: D2D_RECT_F, second: D2D1_COLOR_F, on: bool) {
    let (cx, cy, d) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0, (r.right - r.left) / 2.0 + 4.0);
    gfx::poly_line(rt, &[(cx + 4.0, cy - d + 4.0), (cx + d + 4.0, cy + 4.0), (cx + 4.0, cy + d + 4.0), (cx - d + 4.0, cy + 4.0)], true, 1.0, hex("#ffffff", if on { 1.0 } else { 0.7 }));
    gfx::poly(rt, &[(cx, cy - d), (cx + d, cy), (cx, cy + d), (cx - d, cy)], second);
}
pub fn dart(rt: &ID2D1RenderTarget, r: D2D_RECT_F, left: bool, acc: D2D1_COLOR_F, on: bool) {
    let (cy, h) = ((r.top + r.bottom) / 2.0, (r.bottom - r.top) / 2.0 - 3.0); let (a0, b0) = if left { (r.right, r.left) } else { (r.left, r.right) }; let n = a0 + (b0 - a0) * 0.28;
    let p = [(a0, cy - h), (b0, cy), (a0, cy + h), (n, cy)];
    if on { gfx::poly(rt, &p, a(acc, 0.22)); }
    gfx::poly_line(rt, &p, true, 1.5, acc);
}
// a pill with a point on the left and a slanted right end, outlined in the accent; a short second-colour line under its right end
pub fn pill_shape(r: D2D_RECT_F) -> [(f32, f32); 5] { let h = r.bottom - r.top; let c = (h * 0.42).min(16.0); [(r.left, r.top + h / 2.0), (r.left + c, r.top), (r.right, r.top), (r.right - c, r.bottom), (r.left + c, r.bottom)] }
pub fn pill(rt: &ID2D1RenderTarget, r: D2D_RECT_F, acc: D2D1_COLOR_F, second: Option<D2D1_COLOR_F>, on: bool) {
    let p = pill_shape(r);
    gfx::poly(rt, &p, if on { a(acc, 0.16) } else { hex("#04060a", 0.7) });
    gfx::poly_line(rt, &p, true, 1.2, acc);
    if let Some(s) = second { let w = (r.right - r.left) * 0.3; gfx::fill(rt, rect(r.right - 22.0 - w, r.bottom + 5.0, w, 1.5), 0.0, s); }
}
// a soft glow round a line of text: the same words drawn faintly a few times round where the real ones go. shortcut: eight
// faint copies, not a true blur; fine at clock and title sizes, upgrade to a blurred picture of the text if it shows as rings.
pub fn glow(rt: &ID2D1RenderTarget, l: &gfx::Line, x: f32, y: f32, c: D2D1_COLOR_F, size: f32) {
    let r = (size * 0.045).clamp(1.5, 6.0);
    for (k, al) in [(2.2, 0.05), (1.0, 0.11)] { for i in 0..8 { let t = i as f32 * std::f32::consts::FRAC_PI_4; gfx::text(rt, l, x + t.cos() * r * k, y + t.sin() * r * k, a(c, al)); } }
}
// the picture of a page just left, torn into strips that jump sideways, with a few bars of the two colours: what Neon
// shows where the other Styles crossfade. `t` 0..1; the strips are picked anew about 25 times a second.
pub fn glitch(rt: &ID2D1RenderTarget, old: &ID2D1Bitmap, area: D2D_RECT_F, t: f32, tick: u32) {
    let (w, h) = (area.right - area.left, area.bottom - area.top); let left = 1.0 - t;
    let mut y = 0.0; let mut i = tick.wrapping_mul(131);
    while y < h {
        i = i.wrapping_add(1); let sh = (h * (0.02 + 0.09 * rnd(i))).max(6.0).min(h - y);
        if rnd(i + 7000) < left { // (fewer and fewer strips of the old page are left as it goes)
            let dx = if rnd(i + 3000) < 0.45 { (rnd(i + 5000) - 0.5) * 2.0 * 70.0 * left } else { 0.0 };
            let src = rect(0.0, y, w, sh);
            gfx::draw_part(rt, old, src, rect(area.left + dx, area.top + y, w, sh), 1.0);
            if dx != 0.0 && rnd(i + 9000) < 0.5 { gfx::fill(rt, rect(area.left, area.top + y, w, 2.0), 0.0, a(if rnd(i + 11000) < 0.5 { gfx::second_now() } else { gfx::bright_now() }, 0.8 * left)); }
        }
        y += sh;
    }
}
