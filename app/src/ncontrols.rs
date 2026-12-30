// ---- perch2's small native controls, for the native pages to put where the web page had <input>, <textarea>,
// <select>, colour and file boxes and sliders ----
// Each is a plain struct (or a drawing function when it keeps nothing): the page that owns it calls draw() where it
// sits, keeps the spot in its own hit list as nsettings/npages do, and hands it the mouse and the keys it gets. Each
// answers with what changed (Did). No framework.
// - TextField: one line (TextField::new) or many, wrapping and scrolling (TextField::area). Caret, selection, mouse
//   placing and drag-selecting, Home/End, Ctrl+arrows, Ctrl+A/C/X/V/Z through the Windows clipboard. Letters come in
//   through on_char (the window's typed text and IME text: nhome.rs), the other keys through on_key.
// - DropDown: the closed box; its list is duskscape.'s own menu (npop.rs): the page returns nsearch::Action::Menu and the
//   picked line comes back through its on_net.
// - Slider, switch(), color_box(): the volume slider's, the settings switches' and a colour swatch's look.
// - pick_color, pick_file, save_file, pick_folder: Windows' own pickers. They wait for the person, so run them on a
//   thread of their own (nhome.rs pick_dialog does: nsearch::Action::Dialog("color:WHAT", now) and the like).
use crate::gfx::{self, hex, rect, rgba, Font, Line};
use crate::json::J;
use std::time::Instant;
use tao::keyboard::{Key, KeyCode, ModifiersState};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};
use windows::Win32::Graphics::DirectWrite::*;

// what an event did: nothing (the page may use the key itself) / only the look (caret, selection) / the value
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Did { No, Redraw, Changed }
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mouse { Down, Drag, Up }
pub const PLACEHOLDER: D2D1_COLOR_F = rgba(0x8a, 0x8a, 0x93, 1.0);   // (::placeholder)
const CHEVRON: &str = "m6 9 6 6 6-6";
use crate::gfx::lu;
pub fn line_h(f: &Font) -> f32 { lu(f.size * 1.4) }   // CSS line-height: normal for Segoe UI Variable (16px: 22.4)

// A key as the text boxes name it: its letter, or "ArrowLeft" and the like. With Ctrl on a Russian, Greek, Arabic ... keyboard: the Latin letter printed on that key, as Ctrl+C and Ctrl+V are elsewhere
pub fn key_name(key: &Key, code: KeyCode, mods: ModifiersState) -> String {
    match key {
        Key::Character(c) if mods.control_key() && !mods.alt_key() && !c.is_ascii() => format!("{code:?}").strip_prefix("Key").map_or(c.to_string(), str::to_lowercase),
        Key::Character(c) => c.to_string(), Key::Space => " ".into(), k => format!("{k:?}"),
    }
}

// ---- the text box ----
struct Drawn { layout: IDWriteTextLayout, fmt: IDWriteTextFormat, text: String, w: f32, size: f32, x: f32, y: f32, lh: f32, tw: f32, th: f32, vh: f32 }
pub struct TextField {
    pub value: String, pub caret: usize, pub sel: usize,   // byte offsets into value; sel == caret: nothing selected
    pub placeholder: String, pub multi: bool, pub max: usize,
    scroll: f32, follow: bool,           // how far the text is moved (left on one line, up on many); keep the caret in sight
    undo: Vec<(String, usize)>, typing: bool, // Ctrl+Z: what it was; the last change was typed letters (a run is one step)
    drawn: Option<Drawn>,                 // the text as last drawn: where the mouse lands in it
    drag: bool,
    last: Option<(Instant, f32, f32, u8)>, // the last press: when, where, and how many in a row (double and triple click)
    pub typed_at: Instant,               // the caret blinks from here (solid while typing)
}
impl TextField {
    pub fn new(placeholder: &str) -> TextField {
        TextField { value: String::new(), caret: 0, sel: 0, placeholder: placeholder.into(), multi: false, max: 4000, scroll: 0.0, follow: true, undo: vec![], typing: false, drawn: None, drag: false, last: None, typed_at: Instant::now() }
    }
    pub fn area(placeholder: &str) -> TextField { TextField { multi: true, max: 100_000, ..TextField::new(placeholder) } }
    // a new value from outside (the caret at its end; nothing to undo)
    pub fn set(&mut self, v: &str) { self.value = v.into(); self.caret = v.len(); self.sel = self.caret; self.undo.clear(); self.typing = false; self.scroll = 0.0; self.follow = true; }
    pub fn select_all(&mut self) { self.sel = 0; self.caret = self.value.len(); self.typing = false; }
    pub fn selected(&self) -> &str { let (a, b) = self.range(); &self.value[a..b] }
    pub fn blink(&self) -> bool { self.typed_at.elapsed().as_millis() / 530 % 2 == 0 }
    fn range(&self) -> (usize, usize) { (self.caret.min(self.sel), self.caret.max(self.sel)) }
    fn prev(&self, b: usize) -> usize { self.value[..b].char_indices().next_back().map_or(0, |(i, _)| i) }
    fn next(&self, b: usize) -> usize { self.value[b..].chars().next().map_or(b, |c| b + c.len_utf8()) }
    fn word_left(&self, b: usize) -> usize { let t = self.value[..b].trim_end(); t.char_indices().rev().find(|c| c.1.is_whitespace()).map_or(0, |(i, c)| i + c.len_utf8()) }
    fn word_right(&self, b: usize) -> usize { let t = &self.value[b..]; let skip = t.len() - t.trim_start().len(); let r = &t[skip..]; b + skip + r.find(char::is_whitespace).unwrap_or(r.len()) }
    // DirectWrite counts in UTF-16 units, the value in bytes
    fn u16_at(&self, b: usize) -> u32 { self.value[..b].encode_utf16().count() as u32 }
    fn byte_at(&self, u: u32) -> usize { let mut n = 0; for (i, c) in self.value.char_indices() { if n >= u { return i; } n += c.len_utf16() as u32; } self.value.len() }
    // the selection swapped for `s` (typed: a run of typed letters is undone at once)
    fn replace(&mut self, s: &str, typed: bool) -> Did {
        let mut s = if self.multi { s.replace("\r\n", "\n").replace('\r', "\n") } else { s.replace(['\r', '\n'], " ") };
        s.retain(|c| !c.is_control() || (self.multi && c == '\n') || c == '\t');
        let (a, b) = self.range();
        if a == b && s.is_empty() { return Did::No; }
        let room = self.max.saturating_sub(self.value.len() - (b - a));
        while s.len() > room { s.pop(); }
        if a == b && s.is_empty() { return Did::No; } // at the length limit nothing is inserted: no undo step, no change
        if !(typed && self.typing) { self.undo.push((self.value.clone(), self.caret)); if self.undo.len() > 100 { self.undo.remove(0); } }
        self.typing = typed;
        self.value.replace_range(a..b, &s);
        self.caret = a + s.len(); self.sel = self.caret; self.follow = true;
        Did::Changed
    }
    // typed text (a letter, or a word from the IME); Enter and the like come through on_key
    pub fn on_char(&mut self, t: &str) -> Did { self.typed_at = Instant::now(); if t.chars().all(|c| c.is_control()) { return Did::No; } self.replace(t, true) }
    // a key (as nhome.rs names them: "ArrowLeft", "a" ...). Did::No: not one it uses (Esc, Tab, Enter on one line ...)
    pub fn on_key(&mut self, key: &str, ctrl: bool, shift: bool) -> Did {
        self.typed_at = Instant::now();
        let (a, b) = self.range();
        let to = match key {
            "ArrowLeft" => Some(if ctrl { self.word_left(self.caret) } else if a != b && !shift { a } else { self.prev(self.caret) }),
            "ArrowRight" => Some(if ctrl { self.word_right(self.caret) } else if a != b && !shift { b } else { self.next(self.caret) }),
            "Home" => Some(if ctrl || !self.multi { 0 } else { self.line_end(false) }),
            "End" => Some(if ctrl || !self.multi { self.value.len() } else { self.line_end(true) }),
            "ArrowUp" | "ArrowDown" if self.multi => Some(self.vertical(if key == "ArrowUp" { -1.0 } else { 1.0 })),
            _ => None,
        };
        if let Some(to) = to { self.caret = to; if !shift { self.sel = to; } self.typing = false; self.follow = true; return Did::Redraw; }
        match key {
            "Backspace" | "Delete" => {
                if a == b { self.sel = match (key, ctrl) { ("Backspace", true) => self.word_left(a), ("Backspace", _) => self.prev(a), (_, true) => self.word_right(a), _ => self.next(a) }; }
                self.typing = false; self.replace("", false)
            }
            "Enter" if self.multi => self.replace("\n", false),
            _ if ctrl => match key.to_ascii_lowercase().as_str() {
                "a" => { self.select_all(); Did::Redraw }
                "c" if a != b => { crate::nclip::set_text(self.selected()); Did::Redraw }
                "x" if a != b => if crate::nclip::set_text(self.selected()) { self.replace("", false) } else { Did::Redraw }, // (not on the clipboard: the text stays)
                "v" => match crate::nhome::clipboard_text() { Some(t) => self.replace(&t, false), None => Did::No },
                "z" => match self.undo.pop() { Some((v, c)) => { self.value = v; self.caret = c.min(self.value.len()); self.sel = self.caret; self.typing = false; self.follow = true; Did::Changed } None => Did::Redraw },
                _ => Did::No,
            },
            _ => Did::No,
        }
    }
    // the mouse, at (x, y) in the window: a press places the caret, dragging selects
    pub fn on_mouse(&mut self, m: Mouse, x: f32, y: f32, shift: bool) -> Did {
        match m {
            Mouse::Down => {
                let p = self.at(x, y); self.caret = p; if !shift { self.sel = p; } self.drag = true; self.typing = false; self.typed_at = Instant::now();
                // a second press within 500ms and 4px selects the word, a third all of it (shortcut: words end at spaces only)
                let n = match self.last { Some((t, lx, ly, n)) if t.elapsed().as_millis() < 500 && (lx - x).abs() <= 4.0 && (ly - y).abs() <= 4.0 => n % 3 + 1, _ => 1 };
                self.last = Some((Instant::now(), x, y, n));
                if n == 2 { self.sel = self.value[..p].rfind(char::is_whitespace).map_or(0, |i| i + self.value[i..].chars().next().unwrap().len_utf8()); self.caret = p + self.value[p..].find(char::is_whitespace).unwrap_or(self.value.len() - p); self.drag = false; } else if n == 3 { self.select_all(); self.drag = false; } // (n == 2: plain whitespace edges, as word_left/right skip spaces first and would take the neighbour word)
                Did::Redraw
            }
            Mouse::Drag if self.drag => { let p = self.at(x, y); if p == self.caret { return Did::No; } self.caret = p; self.follow = true; Did::Redraw }
            Mouse::Up => { self.drag = false; Did::No }
            _ => Did::No,
        }
    }
    pub fn dragging(&self) -> bool { self.drag }
    // the wheel over a text area
    pub fn on_wheel(&mut self, dy: f32) -> Did {
        let Some(d) = &self.drawn else { return Did::No };
        let to = (self.scroll - dy).clamp(0.0, (d.th - d.vh).max(0.0));
        if !self.multi || to == self.scroll { return Did::No; }
        self.scroll = to; Did::Redraw
    }
    // where a spot of the window falls in the text (as last drawn)
    fn at(&self, x: f32, y: f32) -> usize {
        let Some(d) = &self.drawn else { return self.value.len() };
        let (mut trailing, mut inside, mut m) = (windows::core::BOOL(0), windows::core::BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        if unsafe { d.layout.HitTestPoint(x - d.x, y - d.y, &mut trailing, &mut inside, &mut m) }.is_err() { return self.value.len(); }
        let p = self.byte_at(m.textPosition + if trailing.as_bool() { m.length } else { 0 });
        // (after a wrapped row's last letter is the start of the next row: stay on the row that was hit)
        if self.multi && self.xy(p).is_some_and(|(_, t)| t > d.y + m.top + 0.5) { self.prev(p) } else { p }
    }
    // where a place in the text is drawn: x, y of the line's top (in the window)
    fn xy(&self, b: usize) -> Option<(f32, f32)> {
        let d = self.drawn.as_ref()?;
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        unsafe { d.layout.HitTestTextPosition(self.u16_at(b), false, &mut x, &mut y, &mut m) }.ok()?;
        Some((d.x + x, d.y + m.top))
    }
    // the start or end of the caret's line (wrapped lines too), never past a line break
    fn line_end(&self, end: bool) -> usize {
        let (Some((_, y)), Some(lh)) = (self.xy(self.caret), self.drawn.as_ref().map(|d| d.lh)) else { return if end { self.value.len() } else { 0 } };
        let p = self.at(if end { 1e6 } else { -1e6 }, y + lh / 2.0);
        if end { p.min(self.value[self.caret..].find('\n').map_or(self.value.len(), |i| self.caret + i)) }
        else { p.max(self.value[..self.caret].rfind('\n').map_or(0, |i| i + 1)) }
    }
    // a line up or down, keeping the caret's x
    fn vertical(&self, dir: f32) -> usize {
        let (Some((x, y)), Some(lh)) = (self.xy(self.caret), self.drawn.as_ref().map(|d| d.lh)) else { return self.caret };
        let ty = y + lh / 2.0 + dir * lh;
        if ty < self.drawn.as_ref().unwrap().y { return 0; }
        self.at(x, ty)
    }
    // the box (.text: lit while typed in) with the text in it: 13px in, one line centred, an area 10px down
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, font: &Font, acc: D2D1_COLOR_F, caret: Option<bool>) {
        field_box(rt, r, acc, caret.is_some());
        let pad = if self.multi { 10.0 } else { 0.0 };
        self.draw_text(rt, D2D_RECT_F { left: r.left + 13.0, right: r.right - 13.0, top: r.top + pad, bottom: r.bottom - pad }, font, acc, caret);
    }
    // only the text (for a box drawn by the page itself, as the search box's): placeholder, selection, text, caret.
    // caret: None = not focused; Some(on) = focused, the caret shown or not (blinking)
    pub fn draw_text(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, font: &Font, acc: D2D1_COLOR_F, caret: Option<bool>) {
        let k = gfx::scale_of(rt);
        let lh = line_h(font);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        // the layout, made again only when the text, width or font changed
        if !self.drawn.as_ref().is_some_and(|d| d.text == self.value && d.w == w && d.size == font.size && d.fmt == font.format) {
            let Some(layout) = gfx::with(|g| unsafe {
                let t: Vec<u16> = self.value.encode_utf16().collect();
                let l = g.dw.CreateTextLayout(&t, &font.format, if self.multi { w.max(1.0) } else { 100_000.0 }, lh).ok()?;
                l.SetWordWrapping(if self.multi { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP }).ok()?;
                let (a, d) = (font.ascent.round(), font.descent.round());
                l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, lh, ((lh - a - d) / 2.0).floor() + a).ok()?; // (placed as gfx::line places a line)
                Some(l)
            }) else { return };
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = unsafe { layout.GetMetrics(&mut m) };
            self.drawn = Some(Drawn { layout, fmt: font.format.clone(), text: self.value.clone(), w, size: font.size, x: 0.0, y: 0.0, lh, tw: m.widthIncludingTrailingWhitespace, th: m.height.max(lh), vh: h });
        }
        // scrolled so the caret is in sight (after a key or the mouse; the wheel may move an area away from it)
        let (cx, cy) = { let d = self.drawn.as_mut().unwrap(); d.x = 0.0; d.y = 0.0; self.xy(self.caret).unwrap_or((0.0, 0.0)) };
        let d = self.drawn.as_ref().unwrap();
        if self.multi {
            if self.follow && caret.is_some() { if cy < self.scroll { self.scroll = cy; } if cy + lh > self.scroll + h { self.scroll = cy + lh - h; } }
            self.scroll = self.scroll.clamp(0.0, (d.th - h).max(0.0));
        } else {
            if self.follow && caret.is_some() { if cx < self.scroll { self.scroll = cx; } if cx + 2.0 > self.scroll + w { self.scroll = cx + 2.0 - w; } }
            self.scroll = self.scroll.clamp(0.0, (d.tw + 2.0 - w).max(0.0));
        }
        if caret.is_some() { self.follow = false; }
        let (ox, oy) = if self.multi { (r.left, r.top - self.scroll) } else { (r.left - self.scroll, r.top + ((h - lh) / 2.0).max(0.0)) };
        let d = self.drawn.as_mut().unwrap(); d.x = ox; d.y = oy; d.vh = h;
        let d = self.drawn.as_ref().unwrap();
        let clip = D2D_RECT_F { left: r.left - 2.0, right: r.right + 2.0, ..r };
        unsafe { rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
        if self.value.is_empty() {
            if let Some(l) = if self.multi { gfx::lines(font, &self.placeholder, w, lh, 0.0, 20).map(|x| x.0) } else { gfx::line(font, &self.placeholder, w, lh, 0.0) } { gfx::text(rt, &l, ox, oy, PLACEHOLDER); }
        }
        let (a, b) = self.range();
        if a != b && caret.is_some() { // the selection: the accent, faint, behind each line's part
            let (mut n, mut rs) = (0u32, vec![DWRITE_HIT_TEST_METRICS::default(); 256]);
            let (u0, ul) = (self.u16_at(a), self.u16_at(b) - self.u16_at(a));
            if unsafe { d.layout.HitTestTextRange(u0, ul, ox, oy, Some(&mut rs), &mut n) }.is_err() && n > 256 { rs.resize(n as usize, DWRITE_HIT_TEST_METRICS::default()); let _ = unsafe { d.layout.HitTestTextRange(u0, ul, ox, oy, Some(&mut rs), &mut n) }; } // too many lines for 256 boxes: n is the count needed
            {
                for m in &rs[..(n as usize).min(rs.len())] { gfx::fill(rt, rect(m.left, m.top + 1.0, m.width.max(4.0), m.height - 2.0), 2.0, D2D1_COLOR_F { a: 0.35, ..acc }); }
            }
        }
        if !self.value.is_empty() { gfx::text(rt, &Line { layout: d.layout.clone(), width: d.tw, baseline: 0.0 }, ox, oy, gfx::c_text()); }
        if caret == Some(true) {
            let (x, y) = self.xy(self.caret).unwrap_or((ox, oy));
            gfx::fill(rt, rect(gfx::px(x, k), y + 2.0, 1.5, lh - 4.0), 0.0, gfx::c_text());
        }
        unsafe { rt.PopAxisAlignedClip(); }
        if self.multi && d.th > h { // its thin scrollbar
            let th = (h * h / d.th).max(18.0);
            let ty = r.top + (self.scroll / (d.th - h)) * (h - th);
            gfx::fill(rt, rect(r.right + 5.0, ty, 4.0, th), 2.0, hex("#ffffff24", 1.0));
        }
    }
}
// a text box's box (.text in settings.css): lit while typed in (an accent edge and a soft accent ring)
pub fn field_box(rt: &ID2D1RenderTarget, r: D2D_RECT_F, acc: D2D1_COLOR_F, lit: bool) {
    if lit {
        gfx::ring_box(rt, rect(r.left - 4.0, r.top - 4.0, r.right - r.left + 8.0, r.bottom - r.top + 8.0), 18.0, 4.0, D2D1_COLOR_F { a: 0.18, ..acc });
        gfx::fill(rt, r, 14.0, hex("#ffffff10", 1.0)); gfx::border(rt, r, 14.0, D2D1_COLOR_F { a: 0.7, ..acc });
    } else { gfx::fill(rt, r, 14.0, hex("#ffffff0b", 1.0)); gfx::border(rt, r, 14.0, hex("#ffffff14", 1.0)); }
}

// ---- the drop-down (<select>): the box shows the chosen line; a click opens duskscape.'s menu (npop.rs) at the mouse ----
pub struct DropDown { pub items: Vec<(String, String)>, pub chosen: usize }   // (value, label)
impl DropDown {
    pub fn new(items: Vec<(String, String)>, value: &str) -> DropDown { let chosen = items.iter().position(|i| i.0 == value).unwrap_or(0); DropDown { items, chosen } }
    pub fn value(&self) -> &str { self.items.get(self.chosen).map_or("", |i| i.0.as_str()) }
    // the menu's lines: the chosen one ticked; "@-" keeps npop from giving a line an icon by its words
    pub fn labels(&self) -> Vec<String> { self.items.iter().enumerate().map(|(i, (_, l))| format!("{}@- {l}", if i == self.chosen { "\u{2713} " } else { "" })).collect() }
    // a line picked in the menu
    pub fn pick(&mut self, n: usize) -> Did { if n < self.items.len() && n != self.chosen { self.chosen = n; Did::Changed } else { Did::No } }
    // as the scan folder box (.scanbar select): the pill look, the accent edge when hovered, a chevron at the right
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, font: &Font, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), hover: bool) {
        gfx::fill(rt, r, 10.0, if hover { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, r, 10.0, if hover { acc } else { pill.1 });
        let lh = line_h(font);
        let label = self.items.get(self.chosen).map_or("", |i| i.1.as_str());
        if let Some(l) = gfx::line(font, label, r.right - r.left - 17.0 - 34.0, lh, 0.0) { gfx::text(rt, &l, r.left + 17.0, r.top + (r.bottom - r.top - lh) / 2.0, gfx::c_text()); }
        gfx::svg_stroke(rt, CHEVRON, r.right - 22.0, r.top + (r.bottom - r.top - 13.0) / 2.0, 13.0, 2.4, gfx::c_text());
    }
}

// ---- the slider (the volume's look: a 4px track, the filled part in the accent, a white knob that grows and glows) ----
pub fn slider(rt: &ID2D1RenderTarget, l: f32, r: f32, cy: f32, v: f32, col: D2D1_COLOR_F, lit: bool) {
    let x = l + (r - l) * v.clamp(0.0, 1.0);
    gfx::fill(rt, rect(l, cy - 2.0, r - l, 4.0), 2.0, hex("#ffffff24", 1.0));
    gfx::fill(rt, rect(l, cy - 2.0, x - l, 4.0), 2.0, col);
    if lit { gfx::radial(rt, rect(x - 16.0, cy - 16.0, 32.0, 32.0), x, cy, 16.0, 16.0, D2D1_COLOR_F { a: 0.45, ..col }, 1.0); }
    gfx::circle(rt, x, cy, if lit { 8.0 } else { 7.0 }, hex("#fcfcfc", 1.0));
}
pub struct Slider { pub value: f32, drag: bool, moved: bool, at: (f32, f32) }   // value 0..1; moved: being dragged along (not just pressed); the track's ends as last drawn
impl Slider {
    pub fn new(value: f32) -> Slider { Slider { value: value.clamp(0.0, 1.0), drag: false, moved: false, at: (0.0, 1.0) } }
    // in `r`: the track across it (8px in at each end for the knob), down its middle
    pub fn draw(&mut self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, acc: D2D1_COLOR_F, hover: bool) {
        self.at = (r.left + 8.0, r.right - 8.0);
        // a click on the track: the knob glides there; dragged, it stays under the mouse (anim.rs)
        let key = crate::anim::here("slider", &r);
        let shown = if self.moved { crate::anim::set(key, self.value); self.value } else { crate::anim::slide(key, self.value, 0.16) };
        slider(rt, self.at.0, self.at.1, (r.top + r.bottom) / 2.0, shown, acc, hover || self.drag);
    }
    // pressed and dragged anywhere on it: the knob follows the mouse (Did::Changed while it moves)
    pub fn on_mouse(&mut self, m: Mouse, x: f32) -> Did {
        match m {
            Mouse::Down | Mouse::Drag if m == Mouse::Down || self.drag => {
                self.drag = true; self.moved = m == Mouse::Drag;
                let v = ((x - self.at.0) / (self.at.1 - self.at.0).max(1.0)).clamp(0.0, 1.0);
                if v == self.value { return Did::Redraw; } self.value = v; Did::Changed
            }
            Mouse::Up if self.drag => { self.drag = false; self.moved = false; Did::Redraw }
            _ => Did::No,
        }
    }
    pub fn dragging(&self) -> bool { self.drag }
}

// ---- the switch (settings and Tweaks rows) ----
pub fn switch(rt: &ID2D1RenderTarget, r: D2D_RECT_F, on: bool, hov: bool, acc: D2D1_COLOR_F) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    // flipped: its colour blends over and the knob slides across (anim.rs; told apart by where it is on its page)
    let on = if on { 1.0 } else { 0.0 };
    let (c, at) = (crate::anim::to(crate::anim::here("switch", &r), on, 0.18), crate::anim::slide(crate::anim::here("knob", &r), on, 0.18));
    gfx::fill(rt, r, h / 2.0, crate::anim::mix(if hov { hex("#4a4a54", 1.0) } else { hex("#3a3a42", 1.0) }, acc, c));
    let k = h - 6.0;
    gfx::circle(rt, r.left + 3.0 + k / 2.0 + (w - 6.0 - k) * at, r.top + h / 2.0, k / 2.0, rgba(255, 255, 255, 1.0));
}

// ---- a colour box (<input type=color>): the colour as a chip and its #rrggbb; a click: Action::Dialog("color:WHAT", now) ----
#[allow(clippy::too_many_arguments)]
pub fn color_box(rt: &ID2D1RenderTarget, r: D2D_RECT_F, colour: &str, font: &Font, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), hover: bool) {
    gfx::fill(rt, r, 10.0, if hover { hex("#1f1f25", 1.0) } else { pill.0 }); gfx::border(rt, r, 10.0, if hover { acc } else { pill.1 });
    let h = r.bottom - r.top;
    let chip = rect(r.left + 8.0, r.top + 7.0, 28.0, h - 14.0);
    gfx::fill(rt, chip, 6.0, hex(colour, 1.0)); gfx::border(rt, chip, 6.0, hex("#ffffff40", 1.0));
    let lh = line_h(font);
    if let Some(l) = gfx::line(font, colour, r.right - chip.right - 20.0, lh, 0.0) { gfx::text(rt, &l, chip.right + 10.0, r.top + (h - lh) / 2.0, gfx::c_text()); }
}

// ---- Windows' own pickers (each waits for the person: run on a thread of its own) ----
#[repr(C)] struct ChooseColor { size: u32, owner: isize, inst: isize, rgb: u32, custom: *mut u32, flags: u32, data: isize, hook: isize, tmpl: *const u16 }
#[repr(C)] struct OpenFile { size: u32, owner: isize, inst: isize, filter: *const u16, cfilter: *mut u16, ncf: u32, fidx: u32, file: *mut u16, nfile: u32, ftitle: *mut u16, nftitle: u32,
    idir: *const u16, title: *const u16, flags: u32, off: u16, ext: u16, defext: *const u16, data: isize, hook: isize, tmpl: *const u16, res: *mut u8, res2: u32, flagsex: u32 }
#[link(name = "comdlg32", kind = "raw-dylib")] extern "system" { fn ChooseColorW(c: *mut ChooseColor) -> i32; fn GetOpenFileNameW(o: *mut OpenFile) -> i32; fn GetSaveFileNameW(o: *mut OpenFile) -> i32; }
// "#rrggbb" picked, starting from `cur`
pub fn pick_color(cur: &str) -> Option<String> {
    let c = hex(cur, 1.0);
    let rgb = (c.r * 255.0).round() as u32 | ((c.g * 255.0).round() as u32) << 8 | ((c.b * 255.0).round() as u32) << 16;
    let mut custom = [0x00ffffffu32; 16];
    let mut cc = ChooseColor { size: std::mem::size_of::<ChooseColor>() as u32, owner: 0, inst: 0, rgb, custom: custom.as_mut_ptr(), flags: 0x1 | 0x2, data: 0, hook: 0, tmpl: std::ptr::null() }; // rgb to start from | the full picker
    if unsafe { ChooseColorW(&mut cc) } == 0 { return None; }
    Some(format!("#{:02x}{:02x}{:02x}", cc.rgb & 0xff, (cc.rgb >> 8) & 0xff, (cc.rgb >> 16) & 0xff))
}
// a file picked; filter: "name\0*.a;*.b\0" pairs
pub fn pick_file(filter: &str, title: &str) -> Option<String> { file_dialog(filter, title, None) }
// where to save a new file: Windows' Save as box, starting at `name` (its extension is added if left off; it asks before replacing a file)
pub fn save_file(filter: &str, title: &str, name: &str) -> Option<String> { file_dialog(filter, title, Some(name)) }
fn file_dialog(filter: &str, title: &str, save: Option<&str>) -> Option<String> {
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
    let f: Vec<u16> = filter.encode_utf16().chain([0, 0]).collect();
    let t: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let ext: Vec<u16> = save.and_then(|n| n.rsplit_once('.')).map_or("", |p| p.1).encode_utf16().chain([0]).collect();
    let mut buf = vec![0u16; 2048];
    for (i, c) in save.unwrap_or("").encode_utf16().take(200).enumerate() { buf[i] = c; }
    let flags = if save.is_some() { 0x2 | 0x800 | 0x8 | 0x80000 } else { 0x1000 | 0x800 | 0x8 | 0x80000 }; // ask before replacing (save) or must exist (open) | path must exist | keep the working folder | the usual look
    let mut o = OpenFile { size: std::mem::size_of::<OpenFile>() as u32, owner: 0, inst: 0, filter: f.as_ptr(), cfilter: std::ptr::null_mut(), ncf: 0, fidx: 1, file: buf.as_mut_ptr(), nfile: 2048,
        ftitle: std::ptr::null_mut(), nftitle: 0, idir: std::ptr::null(), title: t.as_ptr(), flags, off: 0, ext: 0, defext: if save.is_some() { ext.as_ptr() } else { std::ptr::null() }, data: 0, hook: 0, tmpl: std::ptr::null(),
        res: std::ptr::null_mut(), res2: 0, flagsex: 0 };
    if unsafe { if save.is_some() { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } } == 0 { return None; }
    let n = buf.iter().position(|c| *c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buf[..n]))
}
// a folder picked (Windows' own folder window), opening at `cur` if it is one
pub fn pick_folder(cur: &str, title: &str) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let _ = d.SetTitle(PCWSTR(gfx::wide(title).as_ptr()));
        if !cur.is_empty() { if let Ok(it) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(gfx::wide(cur).as_ptr()), None) { let _ = d.SetFolder(&it); } }
        d.Show(None).ok()?; // (an error: closed without picking)
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

// ---- "duskscape.exe --snapshot-controls FILE": every control in a sample panel, drawn into a picture (nothing shown) ----
pub fn snapshot(file: &str) -> bool {
    let (w, h, k) = (520.0f32, 600.0f32, 1.5f32);
    let Some((bmp, rt)) = gfx::offscreen((w * k) as u32, (h * k) as u32, k) else { return false };
    let (Some(body), Some(small)) = (gfx::font("Segoe UI Variable Text", 400, 16.0), gfx::font("Segoe UI Variable Text", 600, 11.0)) else { return false };
    let acc = hex("#e8173f", 1.0);
    let pill = (hex("#17171c", 1.0), hex("#ffffff14", 1.0));
    // the sample values, set the way a person would: typed, then selected with Shift+arrows / Ctrl+Left
    let mut empty = TextField::new("Your town or city");
    let mut one = TextField::new("");
    for c in "Hello wrld".chars() { one.on_char(&c.to_string()); }
    for _ in 0..3 { one.on_key("ArrowLeft", false, false); }
    one.on_char("o"); one.on_key("End", false, false); one.on_key("ArrowLeft", true, true);
    let mut area = TextField::area("Quick notes");
    area.set("Milk, eggs, bread\nCall the dentist about Thursday\n\nA long line that has to wrap onto the next one inside the box, and then some more words so that it wraps again and the area scrolls.");
    area.on_key("ArrowUp", false, false);
    let dd = DropDown::new(vec![("c".into(), "C:\\ (Windows)".into()), ("d".into(), "D:\\ Games".into())], "d");
    let mut sl = Slider::new(0.62);
    unsafe { rt.BeginDraw(); }
    gfx::fill(&rt, rect(0.0, 0.0, w, h), 0.0, hex("#0b0b0d", 1.0));
    gfx::fill(&rt, rect(10.0, 10.0, w - 20.0, h - 20.0), 22.0, hex("#141418", 1.0)); gfx::border(&rt, rect(10.0, 10.0, w - 20.0, h - 20.0), 22.0, hex("#ffffff14", 1.0));
    let x = 30.0; let cw = w - 60.0;
    let mut y = 28.0;
    let head = |t: &str, y: &mut f32| { if let Some(l) = gfx::line(&small, t, cw, lu(15.4), 0.99) { gfx::text(&rt, &l, x, *y, gfx::c_dim()); } *y += 22.0; };
    head("TEXT FIELD (EMPTY, NOT FOCUSED)", &mut y); empty.draw(&rt, rect(x, y, cw, 42.4), &body, acc, None); y += 42.4 + 18.0;
    head("TEXT FIELD (FOCUSED, A WORD SELECTED)", &mut y); one.draw(&rt, rect(x, y, cw, 42.4), &body, acc, Some(true)); y += 42.4 + 18.0;
    head("TEXT AREA (WRAPS AND SCROLLS)", &mut y); area.draw(&rt, rect(x, y, cw, 110.0), &body, acc, Some(true)); y += 110.0 + 18.0;
    head("DROP-DOWN / ITS HOVER", &mut y);
    dd.draw(&rt, rect(x, y, cw / 2.0 - 6.0, 41.0), &body, acc, pill, false); dd.draw(&rt, rect(x + cw / 2.0 + 6.0, y, cw / 2.0 - 6.0, 41.0), &body, acc, pill, true); y += 41.0 + 18.0;
    head("COLOUR BOX / SWITCHES", &mut y);
    color_box(&rt, rect(x, y, 150.0, 41.0), "#3b82f6", &body, acc, pill, false);
    switch(&rt, rect(x + 170.0, y + 9.5, 40.0, 22.0), true, false, acc); switch(&rt, rect(x + 226.0, y + 9.5, 40.0, 22.0), false, false, acc); switch(&rt, rect(x + 282.0, y + 9.5, 40.0, 22.0), false, true, acc);
    y += 41.0 + 18.0;
    head("SLIDER", &mut y); sl.draw(&rt, rect(x, y, cw, 24.0), acc, true);
    let ok = unsafe { rt.EndDraw(None, None) }.is_ok();
    // what the keys did, written beside the picture
    let _ = std::fs::write(format!("{file}.txt"), format!("one: {:?} selected {:?}\narea caret {} of {}\ndrop-down: {} {:?}\n", one.value, one.selected(), area.caret, area.value.len(), dd.value(), dd.labels()));
    ok && gfx::save_png(&bmp, file)
}

// ---- the keys that change page (Settings > Search & keys > Page keys): settings.pageKeys, {"home":"f1","next":"ctrl+arrowright"} ----
pub const PAGE_KEYS: [(&str, &str); 8] = [("prev", "Previous page"), ("next", "Next page"), ("home", "Home"), ("media", "Music"), ("games", "Games"), ("custom", "Settings"), ("tweaks", "Tweaks"), ("system", "System")];
// a key as it is saved, from its name (key_name) and what is held with it; None: one that can't be used (Esc always goes back, Alt and the Windows key are Windows' own)
pub fn combo(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<String> {
    if alt || matches!(key, "" | "Escape" | "Dead" | "Unidentified") || key.chars().any(char::is_control) || key.len() > 16 { return None; }
    Some(format!("{}{}{}", if ctrl { "ctrl+" } else { "" }, if shift { "shift+" } else { "" }, if key == " " { "space".to_string() } else { key.to_lowercase() }))
}
pub fn key_of<'a>(s: &'a J, what: &str) -> &'a str { let k = s.get("pageKeys"); if k.has(what) { return k.get(what).str(); } match what { "prev" => "arrowleft", "next" => "arrowright", _ => "" } }
pub fn page_key(s: &J, combo: &str) -> Option<&'static str> { PAGE_KEYS.iter().map(|p| p.0).find(|p| key_of(s, p) == combo) }
// ...and as it is shown: "Ctrl + ←"
pub fn key_label(c: &str) -> String {
    let (alt, c) = c.strip_prefix("alt+").map_or((false, c), |r| (true, r)); let (ctrl, r) = c.strip_prefix("ctrl+").map_or((false, c), |r| (true, r)); let (shift, r) = r.strip_prefix("shift+").map_or((false, r), |r| (true, r));
    let n = match r { "" => return "None".into(), "arrowleft" => "\u{2190}".into(), "arrowright" => "\u{2192}".into(), "arrowup" => "\u{2191}".into(), "arrowdown" => "\u{2193}".into(), "pageup" => "Page Up".into(), "pagedown" => "Page Down".into(), _ => { let mut c = r.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) } };
    format!("{}{}{}{n}", if alt { "Alt + " } else { "" }, if ctrl { "Ctrl + " } else { "" }, if shift { "Shift + " } else { "" })
}
// ---- the key that opens search from anywhere (Settings > Search & keys > Search key): settings.searchKey, "alt+space" ----
pub fn search_combo(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<String> { combo(key, ctrl, shift, false).map(|c| if alt { format!("alt+{c}") } else { c }).filter(|c| hot_key(c).is_some()) }
// ...as Windows wants it: (what is held: 1 Alt, 2 Ctrl, 4 Shift; the key). It is taken from every program, so None for what they need themselves: plain letters, Ctrl+C and the like, Alt+F4, F12 (kept for debuggers)
pub fn hot_key(c: &str) -> Option<(u32, u32)> {
    let (mut held, mut r) = (0, c);
    for (name, bit) in [("alt+", 1), ("ctrl+", 2), ("shift+", 4)] { if let Some(k) = r.strip_prefix(name) { held |= bit; r = k; } }
    if let Some(n) = r.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) { return ((1..=24).contains(&n) && n != 12 && !(n == 4 && held & 1 != 0)).then_some((held, 0x6F + n)); }
    match (r.as_bytes(), r) {
        (_, "space") if held & 3 != 0 => Some((held, 0x20)),
        ([k], _) if k.is_ascii_alphanumeric() && (held & 1 != 0 || held == 6) => Some((held, k.to_ascii_uppercase() as u32)),
        _ => None,
    }
}
#[test]
fn the_search_key() {
    assert_eq!((search_combo(" ", false, false, true).as_deref(), search_combo("F8", false, false, false).as_deref(), search_combo("k", true, true, false).as_deref()), (Some("alt+space"), Some("f8"), Some("ctrl+shift+k")));
    assert_eq!((hot_key("alt+space"), hot_key("f8"), hot_key("ctrl+shift+k"), hot_key("alt+ctrl+k")), (Some((1, 0x20)), Some((0, 0x77)), Some((6, 0x4B)), Some((3, 0x4B))));
    for c in ["", "a", "space", "shift+space", "shift+a", "ctrl+c", "alt+f4", "f12", "f25", "f0", "escape", "enter", "alt+tab", "alt+\u{e9}"] { assert_eq!(hot_key(c), None, "{c}"); }
    assert_eq!((key_label("alt+space"), key_label("alt+ctrl+k")), ("Alt + Space".into(), "Alt + Ctrl + K".into()));
}
#[test]
fn page_keys() {
    let s = J::parse(r#"{"pageKeys":{"home":"h","next":"ctrl+arrowdown","prev":""}}"#);
    assert_eq!((page_key(&s, "h"), page_key(&s, "ctrl+arrowdown"), page_key(&s, "arrowright"), page_key(&s, "arrowleft")), (Some("home"), Some("next"), None, None));
    assert_eq!((page_key(&J::Null, "arrowright"), page_key(&J::Null, "f1")), (Some("next"), None));
    assert_eq!((combo("H", false, true, false).as_deref(), combo("Escape", false, false, false), combo("a", false, false, true), combo(" ", true, false, false).as_deref()), (Some("shift+h"), None, None, Some("ctrl+space")));
    assert_eq!((key_label("ctrl+shift+h"), key_label("+"), key_label("f5"), key_label("")), ("Ctrl + Shift + H".into(), "+".into(), "F5".into(), "None".into()));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn end_stays_on_its_row() {
        let mut t = TextField::new(""); t.multi = true; t.value = "aaaa bbbb cccc\n\ndd".into();
        let font = gfx::font("Segoe UI", 400, 14.0).unwrap(); let lh = 20.0; let w = gfx::width(&font, "aaaa bb", 0.0); // (room for one word a row)
        let layout = gfx::with(|g| unsafe { let l = g.dw.CreateTextLayout(&t.value.encode_utf16().collect::<Vec<_>>(), &font.format, w, lh).unwrap(); l.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP).unwrap(); l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, lh, 15.0).unwrap(); l });
        t.drawn = Some(Drawn { layout, fmt: font.format.clone(), text: t.value.clone(), w, size: 14.0, x: 0.0, y: 0.0, lh, tw: w, th: 5.0 * lh, vh: 5.0 * lh });
        for (caret, end) in [(0, 4), (5, 9), (10, 14), (15, 15), (16, 18)] { t.caret = caret; t.on_key("End", false, false); assert_eq!(t.caret, end); t.on_key("End", false, false); assert_eq!(t.caret, end); }
        assert_eq!((t.at(1e6, 10.0), t.at(1e6, 30.0), t.at(1e6, 50.0), t.at(1e6, 90.0), t.at(-5.0, 30.0), t.at(-5.0, -8.0)), (4, 9, 14, 18, 5, 0));
    }
    #[test]
    fn ctrl_on_other_keyboards() {
        let (none, ctrl) = (ModifiersState::empty(), ModifiersState::CONTROL);
        assert_eq!(key_name(&Key::Character("м"), KeyCode::KeyV, ctrl), "v");
        assert_eq!(key_name(&Key::Character("м"), KeyCode::KeyV, none), "м");
        assert_eq!(key_name(&Key::Character("м"), KeyCode::KeyV, ctrl | ModifiersState::ALT), "м"); // (AltGr types)
        assert_eq!(key_name(&Key::Character("a"), KeyCode::KeyQ, ctrl), "a"); // (a French keyboard: its own letters)
        assert_eq!(key_name(&Key::Character("é"), KeyCode::Digit2, ctrl), "é");
        assert_eq!((key_name(&Key::Space, KeyCode::Space, none), key_name(&Key::ArrowLeft, KeyCode::ArrowLeft, ctrl)), (" ".into(), "ArrowLeft".into()));
    }
    #[test]
    fn emoji_and_limit() {
        let mut t = TextField::new("");
        t.on_char("a😀b"); t.on_key("ArrowLeft", false, false); t.on_key("Backspace", false, false); assert_eq!(t.value, "ab");
        t.on_key("z", true, false); assert_eq!(t.value, "a😀b");
        t.max = 5; t.on_key("End", false, false); t.on_char("😀😀"); assert_eq!(t.value, "a😀b"); // (6 bytes of 4 would not fit: cut at a whole character)
        let mut u = TextField::new(""); u.max = 5; u.on_char("x😀😀"); assert_eq!(u.value, "x😀");
    }
    #[test]
    fn editing() {
        let mut t = TextField::new("");
        for c in "héllo world".chars() { t.on_char(&c.to_string()); }
        assert_eq!(t.value, "héllo world");
        t.on_key("ArrowLeft", true, true); assert_eq!(t.selected(), "world");
        t.on_char("there"); assert_eq!(t.value, "héllo there");
        t.on_key("Backspace", true, false); assert_eq!(t.value, "héllo ");
        t.on_key("Home", false, false); t.on_key("ArrowRight", false, false); t.on_key("ArrowRight", false, true); assert_eq!(t.selected(), "é");
        t.on_key("Delete", false, false); assert_eq!(t.value, "hllo ");
        t.on_key("z", true, false); assert_eq!(t.value, "héllo ");
        t.on_key("z", true, false); assert_eq!(t.value, "héllo there");
        t.on_key("z", true, false); assert_eq!(t.value, "héllo world");
        t.on_key("z", true, false); assert_eq!(t.value, ""); // (typed letters: one undo step)
        t.on_char("\u{7}"); assert_eq!(t.value, ""); t.on_char("ok"); t.on_key("a", true, false); assert_eq!(t.selected(), "ok");
        let mut d = DropDown::new(vec![("a".into(), "A".into()), ("b".into(), "B".into())], "b");
        assert_eq!(d.labels()[1], "\u{2713} @- B"); assert_eq!(d.pick(0), Did::Changed); assert_eq!(d.value(), "a");
    }
}
