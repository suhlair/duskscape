// ---- Snap layouts: moving another program's window into a part of a monitor's work area (the screen above duskscape.'s
// taskbar). Asked for by the preview strip's little buttons (nprev.rs) and by a taskbar icon's menu (nbar.rs) through
// Msg::Snap; main.rs only lets it through for a window the bars list. The rectangle sums are plain functions, tested below.
use crate::Rect;

// The layouts, in the order of the buttons and the menu lines: name, then the part of the work area (left, top, width,
// height, each 0..1). "Centre" keeps the window's own size; its part here is only what its button draws.
pub const LAYOUTS: [(&str, [f32; 4]); 8] = [
    ("Left half", [0.0, 0.0, 0.5, 1.0]), ("Right half", [0.5, 0.0, 0.5, 1.0]),
    ("Top-left", [0.0, 0.0, 0.5, 0.5]), ("Top-right", [0.5, 0.0, 0.5, 0.5]),
    ("Bottom-left", [0.0, 0.5, 0.5, 0.5]), ("Bottom-right", [0.5, 0.5, 0.5, 0.5]),
    ("Maximise", [0.0, 0.0, 1.0, 1.0]), ("Centre", [0.25, 0.2, 0.5, 0.6]),
];
pub const MAXIMISE: usize = 6;
pub const CENTRE: usize = 7;

// Layout i's part of the work area. Both sides of a split round the same middle line, so neighbours meet exactly.
pub fn cell(work: Rect, i: usize) -> Rect {
    let [x, y, w, h] = LAYOUTS[i].1;
    let (ww, wh) = ((work.r - work.l) as f32, (work.b - work.t) as f32);
    let at = |from: i32, size: f32, part: f32| from + (size * part).round() as i32;
    Rect { l: at(work.l, ww, x), t: at(work.t, wh, y), r: at(work.l, ww, x + w), b: at(work.t, wh, y + h) }
}
// A window w x h in the middle of an area, its size kept; one too big for the area starts at the area's corner.
pub fn centred(area: Rect, w: i32, h: i32) -> Rect {
    let l = area.l + ((area.r - area.l - w) / 2).max(0);
    let t = area.t + ((area.b - area.t - h) / 2).max(0);
    Rect { l, t, r: l + w, b: t + h }
}
// Windows 10/11 windows carry an invisible resize border: `win` is the whole window, `frame` the part you see. Where the
// whole window must go for the part you see to fill `want`.
pub fn outer(want: Rect, win: Rect, frame: Rect) -> Rect {
    Rect { l: want.l - (frame.l - win.l), t: want.t - (frame.t - win.t), r: want.r + (win.r - frame.r), b: want.b + (win.b - frame.b) }
}
// Where the part you see of a window (now `frame`) goes for layout i. A window that can't be resized keeps its size and
// sits in the middle of its part.
pub fn target(work: Rect, i: usize, frame: Rect, sizable: bool) -> Rect {
    let (w, h) = (frame.r - frame.l, frame.b - frame.t);
    if i == CENTRE || i == MAXIMISE { centred(work, w, h) } // (Maximise: onto this monitor first, then Windows maximises it)
    else if !sizable { centred(cell(work, i), w, h) }
    else { cell(work, i) }
}

pub fn snap(hwnd: isize, work: Rect, i: usize) {
    if i >= LAYOUTS.len() || !crate::answers(hwnd) { return; } // (not responding: moving it would wait for it, and freeze duskscape. too)
    unsafe {
        if crate::IsIconic(hwnd) != 0 { crate::ShowWindow(hwnd, 9); } // restore: a minimised or maximised window can't be placed
        let zoomed = crate::IsZoomed(hwnd) != 0;
        if zoomed { crate::ShowWindow(hwnd, 9); }
        let style = crate::GetWindowLongPtrW(hwnd, -16);
        let sizable = style & 0x0004_0000 != 0; // has a resize border
        // twice: moved onto a monitor with another scale, its borders change size, so measure and place it again there
        for _ in 0..2 {
            let (mut win, mut frame) = (Rect::default(), Rect::default());
            if crate::GetWindowRect(hwnd, &mut win) == 0 { return; }
            if crate::DwmGetWindowAttribute(hwnd, 9, &mut frame as *mut Rect as *mut i32, 16) != 0 { frame = win; } // 9: the part you see
            let o = outer(target(work, i, frame, sizable), win, frame);
            crate::SetWindowPos(hwnd, 0, o.l, o.t, o.r - o.l, o.b - o.t, 0x0004 | 0x0010); // keep its place in the stack | don't take focus
        }
        if i == MAXIMISE && (zoomed || sizable || style & 0x0001_0000 != 0) { crate::ShowWindow(hwnd, 3); } // (0x10000: has a maximise button; a fixed-size window is only centred, Windows would stretch it)
        crate::SetForegroundWindow(hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORK: Rect = Rect { l: 1920, t: 0, r: 1920 + 1921, b: 1031 }; // a second monitor, odd width and height
    fn t(r: Rect) -> (i32, i32, i32, i32) { (r.l, r.t, r.r, r.b) }

    #[test]
    fn parts_tile_the_work_area_edge_to_edge() {
        let c: Vec<Rect> = (0..6).map(|i| cell(WORK, i)).collect();
        assert_eq!(t(c[0]), (1920, 0, 2881, 1031)); // left half (the odd pixel goes to it)
        assert_eq!(t(c[1]), (2881, 0, 3841, 1031)); // right half starts where the left ends
        assert_eq!((c[2].r, c[2].b), (c[3].l, c[4].t)); // quarters meet in the middle
        assert_eq!(t(c[5]), (c[0].r, c[2].b, WORK.r, WORK.b));
        assert_eq!(t(cell(WORK, MAXIMISE)), t(WORK));
        for r in &c { assert!(r.l >= WORK.l && r.t >= WORK.t && r.r <= WORK.r && r.b <= WORK.b); }
    }
    #[test]
    fn invisible_borders_are_added_back() {
        // a window at 100,100 800x600 whose visible part is 7px in on the left, right and bottom
        let (win, frame) = (Rect { l: 100, t: 100, r: 900, b: 700 }, Rect { l: 107, t: 100, r: 893, b: 693 });
        let want = cell(WORK, 0);
        let o = outer(want, win, frame);
        assert_eq!(t(o), (want.l - 7, want.t, want.r + 7, want.b + 7));
        assert_eq!(t(outer(want, win, win)), t(want)); // no hidden border: placed as asked
    }
    #[test]
    fn centre_and_fixed_size_windows_keep_their_size() {
        let frame = Rect { l: 0, t: 0, r: 801, b: 601 };
        assert_eq!(t(target(WORK, CENTRE, frame, true)), (1920 + 560, 215, 1920 + 560 + 801, 215 + 601));
        let fixed = target(WORK, 5, frame, false); // bottom-right, can't be resized
        assert_eq!((fixed.r - fixed.l, fixed.b - fixed.t), (801, 601));
        let c = cell(WORK, 5);
        assert!(fixed.l >= c.l && fixed.t >= c.t);
        assert_eq!(t(target(WORK, 5, frame, true)), t(c));
        // bigger than the screen: starts at its corner, not off the left or top
        assert_eq!(t(centred(WORK, 4000, 2000)), (1920, 0, 5920, 2000));
    }
}
