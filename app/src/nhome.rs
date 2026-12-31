// ---- duskscape.'s main screen, drawn with Direct2D: this window IS the main window (main.rs). Every page (Home, Music,
// Games, Settings, Tweaks, System), every Style and layout, and what opens over them (search, menus, the
// setup, the scans, Edit look) are drawn here; check with "duskscape.exe --snapshot-home file.png".
// Sizes are CSS pixels, as measured from the old web page (base.css, home.css, music.css, looks.css, extras.css, now
// gone from the folder: git history has them).
use crate::gfx::{self, hex, rect, rgba, Font, Line};
use crate::json::J;
use crate::{net, Msg};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tao::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use tao::keyboard::{Key, ModifiersState};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{CursorIcon, Window};
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget};
// the visualizer's box as the last full frame drew it (its move/zoom, box, corner, colour, what lay under it, where that is on screen), and "drawing only the box now" (paint_bars)
thread_local! { static VIZ: std::cell::RefCell<Vec<(Viz, ID2D1Bitmap, D2D_RECT_F)>> = const { std::cell::RefCell::new(Vec::new()) };
    static PEND: std::cell::RefCell<Vec<Viz>> = const { std::cell::RefCell::new(Vec::new()) }; // (bars a full frame still has to draw, and the page's clip on screen then)
    pub(crate) static CLIP: std::cell::Cell<Option<D2D_RECT_F>> = const { std::cell::Cell::new(None) };
    pub(crate) static ATLAS: std::cell::RefCell<Vec<((usize, [u32; 7], bool), ID2D1Bitmap)>> = const { std::cell::RefCell::new(Vec::new()) }; } // (the visualizer's columns, bars_atlas; let go with a new surface) // (Home's page clip on screen while it draws, home_page.rs)

// what is under the mouse
#[derive(Clone, Copy, PartialEq, Debug, Hash)]
enum Hit { App(usize), Game(usize), Folder, File(usize), MoreFiles, Drive(usize), DrivePick(usize), Prev, Toggle, Next, Queue, Mute, Vol, Seek, Cover, Out, Mic, Page(usize), Tab, Power, Shot, Unhide, News, NewsX, // (News: "Version 1.1 is out" by the power button)
    LibGame(usize), LibAdd, LibSort(usize), LibView(usize), HeroPlay, LibFind, Sing, NoWords, Lyric(usize), // (the words: karaoke on or off; one of its lines)
    // (the Games page)
    SysBtn(usize), SysEnd(usize), SysList, Notes,
    Widget(usize), Thing(usize) } // (Thing: an app or music button added in Edit look, its number in editor.decor.clicks) // (a spot of the widgets', nwidgets.rs: its number in wg.spots)
// (the System page: a card's button; End on an open app; the list itself)

// the newer version that is out ("1.1"), when the person asked to be told (hub\system.rs update_new)
pub fn new_version(s: &J) -> Option<&str> { let v = s.get("updateNew").str(); (!v.is_empty()).then(|| v.strip_suffix(".0").unwrap_or(v)) }
pub const ID: usize = 3000; // its answers from the hub (Msg::Net)
// its menus: the power button's, the Output and Mic pickers', the Spotify queue's (were power.js, sound.js, extras.js, queue.js)
#[derive(Clone, Copy, PartialEq)]
enum Menu { Power, Out, Mic, Queue, Song, Game, Tile, Drop, Desk, Shell, News } // Desk: layout Empty's right-click on the background // Drop: a native page's drop-down (ncontrols.rs DropDown), its ids "WHAT\nline"
fn soft() -> D2D1_COLOR_F { if gfx::contrast() { rgba(0xe6, 0xe6, 0xec, 1.0) } else { rgba(0xd6, 0xd6, 0xdc, 1.0) } } // .np-artist, .time (High contrast: #e6e6ec)
// the pages' SVG icons (viewBox 24)
pub(crate) const PREV: &str = "M6 5h2v14H6zm3 7 9-7v14z";
pub(crate) const PLAY: &str = "M7 4v16l13-8z";
pub(crate) const PAUSE: &str = "M6 4h4v16H6zm8 0h4v16h-4z";
pub(crate) const NEXT: &str = "M16 5h2v14h-2zM6 5l9 7-9 7z";
const QUEUE: &str = "M4 6h12v2H4zm0 5h12v2H4zm0 5h8v2H4zm13-5 5 3.500-5 3.500z";
const SPEAKER: &str = "M4 9v6h4l5 4V5L8 9z";
const MUTED_X: &str = "M16 9l5 6M21 9l-5 6";
const WAVES: &str = "M15.5 8.5a5 5 0 0 1 0 7l-1.4-1.4a3 3 0 0 0 0-4.2zM18.3 5.7a9 9 0 0 1 0 12.6l-1.4-1.4a7 7 0 0 0 0-9.8z"; // the taskbar's speaker (nbar.rs SPEAKER)
const SOUND: &str = "M4 9v6h4l5 4V5L8 9zm11.5 3a4 4 0 0 0-2-3.5v7a4 4 0 0 0 2-3.5zM14 3.5v2a7 7 0 0 1 0 13v2a9 9 0 0 0 0-17z";
const FOLDER: &str = "M3 6a2 2 0 0 1 2-2h4.6l2 2H19a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z";
const MENU: &str = "M4 7h16M4 12h16M4 17h10";
const SHOT: &str = "M9 4 7.500 6H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-2.500L15 4zm3 4.500a4 4 0 1 1 0 8 4 4 0 0 1 0-8z"; // (extras.js #shot)
const POWER: &str = "M12 3v9M6.3 6.8a8 8 0 1 0 11.4 0";
const MIC: &str = "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3"; // (drawn as lines; npop.rs has the same one)

const COVER: f32 = 190.0; // the album cover on Home at most (home.css .hero-np .np-art), corners CR round; down to 120 to fit (np_cover)
const CR: f32 = 22.0;
const SP_GAP: f32 = 96.0; // ...and the room between it and the column at its right
const SP_COVER: f32 = 600.0; // the cover in the Cover layout (beside the clock and the player, not over them)
const NP_W: f32 = 520.0; // the player's width (home.css .hero-np)
// Blink keeps lengths in 1/64 px: a line-height of 22.4 becomes 22.390625
use crate::gfx::lu;
// a page comes up: it rises as one (home.page) and Home's parts settle one after another (home.part, anim.rs)
fn page_in() { crate::anim::set("home.page", 0.0); for i in 0..8usize { crate::anim::set(("home.part", i), 0.0); crate::anim::set(("home.row", i), 0.0); } }
// look switch "flyinpages": Music's, Games' and System's parts fly in from off screen, each from its own side; started by pages_in() on going there
fn flies_in(page: &str) -> bool { matches!(page, "media" | "games" | "system" | "custom" | "tweaks") }
fn pages_in() { for i in 0..8usize { crate::anim::set(("page.fly", i), 0.0); } }
// ...how far from where it lands part i of Games or System still is: 0.08s after the one before, 0.45s each, `far` px at the start
// (Games came up 140px from below: "already on screen"; before that all of it from under the screen, slow and streaky. From the sides, as Music's do)
pub(crate) fn fly_page(fly: f32, i: usize, far: f32) -> f32 { if fly == 0.0 { 0.0 } else { (1.0 - crate::anim::after(("page.fly", i), i as f32 * 0.08, 0.45, 0.9)) * fly * far } }

struct Fonts { dot: Font, mini: Font, mini_i: Font, clock: Font, body: Font, title: Font, artist: Font, time: Font, small: Font, pick_b: Font, pick: Font, m_title: Font, m_artist: Font, m_time: Font,
    g_h2: Font, g_count: Font, g_pill_on: Font, g_h3: Font, g_name: Font, g_tiny: Font,
    top_clock: Font, d_title: Font, d_artist: Font, d_time: Font, np_title: Font, np_artist: Font, np_next: Font, np_next_b: Font, // (np_: the song on Home; its Up next line)
    s_label: Font, s_big: Font, s_note: Font, s_btn: Font, s_em: Font,
    h2_q: Font }

// The one look (Mix) the page switcher and the colours still change: the page names as words, or as dots (Settings > Page switcher: Dots);
// "Increase contrast" makes the edge and the pills brighter. (The older Styles were taken off the pickers 2026-12-15 and removed 2026-12-17.)
#[derive(Clone, Copy, PartialEq)]
enum Dots { Words, Circles } // the page names: words, the one shown underlined / 12px dots
#[derive(Clone, Copy)]
struct Look { edge: &'static str, dots: Dots, pill_bg: &'static str, pill_edge: &'static str }
// The pages: Music, Games, System and Home draw in a file each (a method of Home, the same one long run of numbers as before).
#[path = "nhome/music.rs"] mod music;
#[path = "nhome/games.rs"] mod games;
#[path = "nhome/system.rs"] mod system;
#[path = "nhome/data.rs"] mod data;
#[path = "nhome/input.rs"] mod input;
#[path = "nhome/menus.rs"] mod menus; pub use menus::{desk, home_light};
#[path = "nhome/home_page.rs"] mod home_page;
#[path = "nhome/lyrics.rs"] mod lyrics;
#[path = "nhome/edge.rs"] mod edge; pub use edge::{dims, panel_col, panels};
// What draw_all works out once per frame and the pages share (made at the top of the page's drawing, read by the page methods)
struct Frame<'a> {
    rt: &'a ID2D1RenderTarget, f: &'a Fonts, lk: Look, acc: D2D1_COLOR_F, w: f32, h: f32, k: f32, hv: Option<Hit>,
    hover_bg: D2D1_COLOR_F, edge: D2D1_COLOR_F, pg_dy: f32,
    styles: &'a J, ed_spots: &'a std::cell::RefCell<Vec<crate::neditor::Spot>>,
}
impl Frame<'_> {
    // how far under the mouse a thing is, 0..1: it eases in and out over 0.14s (anim.rs; tick draws the frames between)
    fn ht_of(&self, hit: Hit) -> f32 { crate::anim::to(("hv", hit), if self.hv == Some(hit) { 1.0 } else { 0.0 }, 0.14) }
    // ...and just clicked: it dips 2px and comes back (Full only)
    fn lift(&self, hit: Hit) -> f32 { 2.0 * crate::anim::slide(("press", hit), 0.0, 0.3) }
    fn shift(&self, dx: f32, dy: f32) { gfx::shift(self.rt, dx, dy) }
    fn page_in(&self, on: bool) { self.shift(0.0, if on { self.pg_dy } else { 0.0 }) } // (off while a page sets its clip: that stays where the page ends up)
}
const DISPLAY: &str = "Segoe UI Variable Display";
const TEXTF: &str = "Segoe UI Variable Text";
const REST_AFTER: Duration = Duration::from_secs(60); // look switch "rest": this long without the mouse or a key
const CLOCK_LH: f32 = 108.0; const CLOCK_LS: f32 = -5.4; // the big clock's line height and letter spacing (at 120px)

pub struct Home {
    art_px: Option<data::ArtPx>, // a new cover's pictures from the helper thread (data.rs art:), until prepare has used them
    pub window: Window, pub hwnd: isize, proxy: EventLoopProxy<Msg>, pub size_px: (u32, u32),
    // what the hub said
    s: J, home: J, song: J, stats: J, out_name: String, mic_name: String,
    // pictures: app/game icons by id (made at their drawn size), their shadows, the cover and its glow
    icon_bytes: HashMap<String, Vec<u8>>, icons: HashMap<String, Option<(ID2D1Bitmap, Option<(ID2D1Bitmap, f32)>)>>,
    cover_v: String, cover_raw: Vec<u8>, cover_small: Option<(String, gfx::Px)>, wheeled: bool, cover: Option<ID2D1Bitmap>, glow: Option<ID2D1Bitmap>, cover_shadow: Option<(ID2D1Bitmap, f32)>, cover_glow: Option<(ID2D1Bitmap, f32)>, grain: Option<ID2D1Bitmap>,
    hover_glows: HashMap<String, Vec<(ID2D1Bitmap, f32)>>, // an icon's accent glow while hovered (.app:hover img)
    vol_track: (f32, f32), // the volume slider's left edge and width, for dragging it
    was_moving: bool, // (the last frame left something on its way)
    pub owed: bool, // covered, but the taskbar needs a new strip of the background: drawn once (paint)
    pub behind: bool, // another window fills duskscape.'s own screen (main.rs): nothing here is seen, so nothing moves and no PC readout is asked for
    wall: crate::nwall::Wall, // the background you chose: picture, slideshow or video, and how it moves (nwall.rs)
    pub game: bool, // something fullscreen on ANY screen, a game on the other monitor say: no PC readout (nvidia-smi made games hitch), but duskscape. still moves
    pub pads: [f32; 3], // ...and at its left, top and right, with the taskbar on one of those (monitors.rs pads): the pages are drawn inside, the background over all of it
    pub bottom_pad: f32, // the room the taskbar takes at the bottom of this window (main.rs; the page's --barpad)
    fonts: Option<Rc<Fonts>>, look_key: String, look_tint: String,
    // on the screen: its surface, where things are, the mouse, the slider being dragged, the "Opening …" message
    rt: Option<(gfx::Surface, f32)>, hits: Vec<(D2D_RECT_F, Hit)>, mouse: Option<(f32, f32)>, hover: Option<Hit>, down: Option<Hit>,
    vol_drag: Option<(D2D_RECT_F, Instant)>, vol_mine: Option<(f32, Instant)>, seek_drag: bool, seek_mine: Option<(f32, Instant)>, pub toast: Option<(String, Instant)>,
    song_at: Instant, next_stats: Instant, drawn_minute: u16, drawn_at: Instant, drawn_sec: u64, fit_z: f32, fit_for: (String, u8), spun: std::cell::Cell<(f32, Instant)>, label: std::cell::RefCell<Option<(String, u32, ID2D1Bitmap)>>, pub(crate) active_at: Instant, pub resting: bool, // (look switch "rest": the last mouse or key on Home; resting now)
    // which page it shows: "home" or "media" (the Music page); the Music page's big cover and its shadow
    pub snap_ms: (f32, f32), // the snapshot check: how long its first and second frames took to draw
    pub page: String, media_cover: Option<ID2D1Bitmap>, media_n: u32, media_shadow: Option<(ID2D1Bitmap, f32)>,
    // the Games page: the hub's list (/library), the order picked, how far it is scrolled, and its pictures: covers by
    // game id (empty = none), made at size
    lib: J, lib_cache: std::cell::RefCell<Option<std::rc::Rc<Vec<LibGame>>>>, pub lib_sort: String, games_scroll: f32, games_max: f32, more_pics: bool,
    pub find: crate::ncontrols::TextField, pub find_on: bool, // the Games page's search: what is typed, and whether it has the keys
    game_pics: HashMap<String, Vec<u8>>, game_bmps: HashMap<String, Option<ID2D1Bitmap>>, game_tints: HashMap<String, Option<ID2D1Bitmap>>, game_thumbs: HashMap<String, Option<(ID2D1Bitmap, Option<(ID2D1Bitmap, f32)>)>>, thumb_glow: Option<(String, Option<(ID2D1Bitmap, f32)>)>,
    game_icons: HashMap<String, Option<ID2D1Bitmap>>, hero_blur: Option<(String, Option<ID2D1Bitmap>)>, poster_shadows: HashMap<(u32, u32, bool), Option<(ID2D1Bitmap, f32)>>,
    // the music bar at the bottom of the other pages (music.css #dock): its small cover, the cover's glow, its shadow
    dock_cover: Option<ID2D1Bitmap>, dock_glow: Option<ID2D1Bitmap>, dock_shadow: Option<(u32, Option<(ID2D1Bitmap, f32)>)>,
    // the System page: the Recycle Bin, old temp files, the open apps (and how far their list is scrolled), when they were read
    bin: J, temp: J, procs: Vec<J>, procs_scroll: f32, procs_left: f32, procs_max: f32, next_procs: Instant,
    // blurred shadows by size; when the text cursor last moved (it blinks from then) and whether it was shown in the last
    // frame; the keys held
    card_shadows: HashMap<String, Option<(ID2D1Bitmap, f32)>>, caret_at: Instant, caret_on: bool,
    mods: ModifiersState,
    undo: Option<(Instant, &'static str, J)>, // something was just hidden: when (its message's own time), and the setting as it was; a click on that message puts it back
    nav_near: bool, // "Hide the page switcher": the mouse is at the top, so it shows
    pub tour: crate::ntour::Tour, // the quick tour (ntour.rs)
    all_files: bool, drives: J, drive: usize, // Home: every file shown, not two lines of them; the System page: every drive (/drives), and the one its card shows
    corner: Vec<(D2D_RECT_F, &'static str)>, // layout "Picture": the words at the bottom left, and the part each belongs to (for the right-click)
    peek: (bool, bool), apps_w: f32, // layout "Picture": the mouse is at the top, at the apps' side (its panels are out); the app panel's width
    strip_l: f32, // layout "Edge": where the strip's things at the top right began in the last frame (its corner panel is that wide)
    np_cover: f32, // the cover's size now: smaller when Home would not fit (render.js fitHome)
    again: Option<f32>, // Home settled on another size while drawing: draw it once more, with the cover this big
    menu_at: Instant, // when a menu that waits for Spotify's answer was clicked (menu_late)
    queue_due: bool, // Spotify's queue was not read because Home was covered: read when it is seen again
    queue_next: String, // the next song in Spotify's queue ("title · artist"), for the Up next line (queue.js afterNow)
    queue_old: (Vec<(String, String)>, Instant), // you jumped to a song that was not in the list: that list, and when (see `still_old`)
    queue_at: Instant, queue_miss: u32, queue_tries: u8, down_id: String, queue_blind: bool, // while it is empty: when to ask again, how often it was asked in vain, and whether Spotify can't be read
    next_late: (u8, Option<Instant>), // that cover did not come: how often it was asked for again, and when next
    next_pic: (String, Vec<u8>, Option<ID2D1Bitmap>), // look switch "nextsong": the next song's cover (title+artist it is for, the hub's bytes, made at size)
    after_pic: (String, Vec<u8>), // ...and the song after that one's, fetched early (title+artist, bytes)
    page_at: Instant, // when the page last changed (look switch "dotnames": its dot grows into the name)
    // animations (anim.rs): the crossfade from the frame before a change; which way the last page change went (1: to a
    // later page, the new one rises; -1: it comes down); what was open and which tab showed in the last frame
    fade: crate::anim::Fade, page_dir: f32, was_view: ([bool; 4], (usize, usize)), pub from_page: Option<String>, // (from_page: the snapshot check "--from-page home": as if just come from that page)
    pub wg: crate::nwidgets::Widgets, // the widgets on Home (nwidgets.rs)
    pub search: crate::nsearch::Search, // the search panel, drawn here (nsearch.rs)
    pub pages: crate::npages::Pages, // Settings and Tweaks, drawn here (npages.rs)
    pub sheet: crate::nsheet::Sheet, // the System page's closer looks (nsheet.rs)
    pub setup: crate::nsetup::Setup, pub scan: crate::nscan::Scan, // the first-run setup and the file scans' results, cards over the page (nsetup.rs, nscan.rs)
    sys_sure: Option<(Hit, f64, Instant)>, // a System button waiting for its second click (3s): which, the program's id for End
    prefs_sent: String, prefs_dirty: bool, live_sent: String, glow_key: String, live_at: Instant, // what send_prefs last said, and when /live last went out
    // its own menus (npop.rs): which is open, with what its lines stand for; the devices and the queue they list
    menu: Option<(Menu, Vec<String>)>, outs: Vec<J>, mics: Vec<J>, queue_list: Vec<(String, String)>, power_sure: Option<(String, Instant)>,
    pub force_widgets: bool, // (the snapshot check: draw the saved widgets whatever the settings say)
    pub force_queue: Option<String>, // (...and a queue style)
    light_held: Option<(&'static str, f64)>, // a slider of the background's menu, brightness or vibrancy, while it is held: its setting (npop.rs)
    pub force_layout: Option<String>, // (...and a layout)
    notes: Notes, // the System page's Quick notes (area D)
    hd: HomeD, // Home and System scrolling, game cover pictures (area D)
    styles_c: Rc<J>, styles_raw: J, styles_for: (bool, String), // (the styles as drawn: layout Empty adds "hidden for good" to the parts you did not add back; made again only when one of those changes)
    pub editor: crate::neditor::Editor, // Edit look (neditor.rs): open over Home, it has the mouse
    ly: lyrics::Lyrics, gl: lyrics::Glitch, // the playing song's words, and the cover's glitch (nhome/lyrics.rs)
    pub force_styles: Option<J>, // (the snapshot check: these Edit look styles whatever the settings say)
}

impl Home {
    pub fn new(target: &EventLoopWindowTarget<Msg>, r: crate::Rect, proxy: EventLoopProxy<Msg>, show: bool) -> Home {
        let (window, hwnd) = crate::nbar::native_window(target, "duskscape.", r, crate::Kind::Main, show);
        let h = Home { window, hwnd, proxy, size_px: ((r.r - r.l) as u32, (r.b - r.t) as u32), s: J::Null, home: J::Null, song: J::Null, stats: J::Null,
            out_name: String::new(), mic_name: String::new(), icon_bytes: HashMap::new(), icons: HashMap::new(), cover_v: String::new(), cover_raw: vec![], cover_small: None, wheeled: false,
            cover: None, glow: None, cover_shadow: None, cover_glow: None, grain: None, hover_glows: HashMap::new(), vol_track: (0.0, 90.0), fonts: None, look_key: String::new(), look_tint: String::new(), was_moving: false, owed: false, behind: false, wall: Default::default(), game: false, pads: [0.0; 3], bottom_pad: 0.0,
            art_px: None, rt: None, hits: vec![], mouse: None, hover: None, down: None, vol_drag: None, vol_mine: None, seek_drag: false, seek_mine: None, toast: None,
            song_at: Instant::now(), next_stats: Instant::now() + Duration::from_secs(3), drawn_minute: 99, drawn_at: Instant::now(), drawn_sec: 0, fit_z: 1.0, fit_for: Default::default(), spun: std::cell::Cell::new((0.0, Instant::now())), label: Default::default(), active_at: Instant::now(), resting: false,
            snap_ms: (0.0, 0.0), undo: None, page: "home".into(), media_cover: None, media_n: 0, media_shadow: None,
            lib: J::Null, lib_cache: Default::default(), lib_sort: "recent".into(), games_scroll: 0.0, games_max: 0.0, more_pics: false, find: { let mut t = crate::ncontrols::TextField::new("Search games"); t.max = 60; t }, find_on: false, game_pics: HashMap::new(), game_bmps: HashMap::new(),
            game_tints: HashMap::new(), game_thumbs: HashMap::new(), thumb_glow: None, game_icons: HashMap::new(), hero_blur: None, poster_shadows: HashMap::new(), dock_cover: None, dock_glow: None, dock_shadow: None,
            tour: Default::default(), all_files: false, drives: J::Null, drive: 0,
            bin: J::Null, temp: J::Null, procs: vec![], procs_scroll: 0.0, procs_left: 0.0, procs_max: 0.0, next_procs: Instant::now(),
            card_shadows: HashMap::new(), caret_at: Instant::now(), caret_on: true, mods: ModifiersState::empty(), queue_next: String::new(), strip_l: 1e5, corner: vec![], peek: (false, false), nav_near: false, apps_w: 0.0, again: None, menu_at: Instant::now(), queue_due: false, next_pic: Default::default(), after_pic: Default::default(), next_late: (0, None), page_at: Instant::now(), fade: Default::default(), page_dir: 1.0, was_view: Default::default(), from_page: None, live_at: Instant::now(), glow_key: String::new(), queue_old: (vec![], Instant::now()), queue_at: Instant::now(), queue_miss: 0, queue_tries: 0, down_id: String::new(), queue_blind: false, np_cover: COVER, wg: crate::nwidgets::Widgets::new(), search: crate::nsearch::Search::new(), pages: crate::npages::Pages::new(), sheet: crate::nsheet::Sheet::new(), setup: crate::nsetup::Setup::new(), scan: crate::nscan::Scan::new(), sys_sure: None, prefs_sent: String::new(), prefs_dirty: true, live_sent: String::new(), menu: None, outs: vec![], mics: vec![], queue_list: vec![], power_sure: None, force_widgets: false, force_queue: None,
            light_held: None, force_layout: None, styles_c: Rc::new(J::Null), styles_raw: J::Null, styles_for: (false, String::new()), notes: Notes::new(), hd: HomeD::default(), editor: crate::neditor::Editor::new(), ly: Default::default(), gl: Default::default(), force_styles: None };
        h.load_look(); h.load_sound(); h.load_song(); h.ask("stats", "/stats".into()); h.load_library(); // (the games too, so their covers are ready before the page is)
        h
    }
    fn ask(&self, what: &str, path: String) { net::ask(&self.proxy, ID, what, path, false, 0); }
    pub fn get_ready(&self) { crate::nwall::get_ready(&self.s); }
    // has what it draws (so it never shows up half empty): settings, the tiles and their icons, the song
    pub fn ready(&self) -> bool {
        self.s != J::Null && self.home != J::Null && self.song != J::Null
            && self.home.get("apps").arr().iter().chain(self.home.get("games").arr()).chain(self.home.get("files").arr()).all(|a| self.icon_bytes.contains_key(a.get("id").str()))
            && (!self.song.get("art").truthy() || !self.cover_raw.is_empty())
            && (self.page != "games" || self.lib != J::Null)
            && (self.page != "system" || self.stats != J::Null)
    }
    fn post(&self, path: String) { net::ask(&self.proxy, ID, "sent", path, true, 0); }
    // ---- the search panel (nsearch.rs) ----
    pub fn open_search(&mut self, typed: &str) { let a = self.search.show(typed); self.run_search(a); }   // (the snapshot check)
    // what Settings asks of the native Home (Action::Home), from this window's search or a backdrop's (Msg::HomeJob)
    pub fn job(&mut self, job: &str) {
        if let Some(q) = job.strip_prefix("settings:") { self.open_settings(""); self.pages.look_for(q); return; } // (a setting found by the search)
        let mut p = job.splitn(4, ':');
        let a = match p.next() {
            Some("tour") => { self.to_page("home"); self.tour.start(0); self.fade.ask(0.25); return self.window.request_redraw(); }
            Some("page") => { self.to_page(p.next().unwrap_or("")); return; } // (Settings' and Tweaks' "Home" button)
            Some("themes") => { self.open_settings("themes"); return; } // (a theme file to look at)
            Some("setup") => { self.search.open = false; self.setup.show(&self.s) }
            Some("scan") => { let (k, at, label) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or("")); self.scan.run(k == "dupes", at, label) }
            _ => return,
        };
        self.run_search(a);
    }
    pub fn setup_step(&mut self, n: usize) { let a = self.setup.demo(n); self.run_search(a); } // (the snapshot check)
    pub fn edit_demo(&mut self, key: &str) { let _ = self.editor.open(); self.editor.demo(key); } // (the snapshot check)
    pub fn prime_sheet(&mut self) { net::ask(&self.proxy, ID, "h:mem", "/memory".into(), false, 0); net::ask(&self.proxy, ID, "h:disk", "/storage".into(), false, 0); } // (the snapshot check)
    pub fn prime_tweaks(&mut self) { let a = self.pages.prime(); self.run_search(a); } // (the snapshot check)
    pub fn menu_closed(&mut self) { self.menu = None; self.peeks(); crate::nshell::close(); self.window.request_redraw(); } // its menu shut without a pick (Esc, a click elsewhere): or Home never rested, and the sound bars redrew all of it
    pub(crate) fn to_page(&mut self, id: &str) { if let Some(i) = self.home.get("pages").arr().iter().position(|p| p.at(0).str() == id) { self.click(Hit::Page(i), -1.0, -1.0); } }
    // the Settings page, on one of its own pages (ncustom.rs PAGES; "": its list)
    pub fn open_settings(&mut self, id: &str) {
        self.tour = Default::default(); self.search.open = false; self.sheet.close(); self.scan.close(); // (a closer look or a scan's results would stay on top of Settings)
        self.to_page("custom");
        self.pages.set_section(id); self.window.request_redraw();
    }
    pub fn toggle_search(&mut self) { if self.search.open { self.search.open = false; self.window.request_redraw(); let _ = self.proxy.send_event(Msg::Pin(true)); } else { let a = self.search.show(""); self.run_search(a); } }
    fn run_search(&mut self, acts: Vec<crate::nsearch::Action>) {
        use crate::nsearch::Action;
        for a in acts { match a {
            Action::Redraw => self.window.request_redraw(),
            Action::Ask(what, path, post) => net::ask(&self.proxy, ID, &what, path, post, 0),
            Action::Close { pin } => { self.search.open = false; self.hover = None; self.window.request_redraw(); if pin { let _ = self.proxy.send_event(Msg::Pin(true)); } else { let _ = self.proxy.send_event(Msg::MinimizeAll); } } // (a click beside the panel: every other window minimised, only duskscape. left)
            Action::Opened(msg) => { self.search.open = false; self.toast = Some((msg, Instant::now())); self.window.request_redraw(); let _ = self.proxy.send_event(Msg::Pin(true)); }
            Action::Send(what, path, body) => { // (Settings saving: the hub answers with the settings, taken as this window's own)
                // (...but shown at once: a switch or choice moves on the click, not after the hub has saved and answered)
                if path == "/settings" { if let Some(J::Obj(f)) = J::strict(&body) {
                    if f.iter().any(|(k, _)| ["style", "layout", "nav", "tileSize", "accent", "liveAccent", "bg", "wallpaperV"].contains(&k.as_str())) { self.fade.ask(0.3); } // (the whole look: crossfades, as the answer did)
                    for (k, v) in f { self.s = self.s.clone().set(&k, v); }
                    self.window.request_redraw();
                } }
                let proxy = self.proxy.clone();
                // settings saves go out one at a time, in order (a slider's later value can't be overtaken by an earlier one),
                // and are answered as "settings!" so an older save's answer doesn't undo a newer change (on_net)
                use std::sync::atomic::Ordering::SeqCst;
                let turn = (path == "/settings" && what == "settings").then(|| { SETS_OUT.fetch_add(1, SeqCst); SETS_NEXT.fetch_add(1, SeqCst) });
                let what = if turn.is_some() { "settings!".to_string() } else { what };
                std::thread::spawn(move || {
                    if let Some(t) = turn { while SETS_DONE.load(SeqCst) != t { std::thread::sleep(Duration::from_millis(2)); } }
                    let b = net::send(&path, true, &body).unwrap_or_default();
                    if turn.is_some() { SETS_DONE.fetch_add(1, SeqCst); }
                    let _ = proxy.send_event(Msg::Net(ID, what, b));
                });
            }
            Action::Home(job) => { let was = std::mem::replace(&mut self.search.open, false); self.hover = None; self.window.request_redraw(); if was { let _ = self.proxy.send_event(Msg::HomeJob(job)); } else { self.job(&job); } } // (from the panel: main.rs sees to a game it was open over)
            Action::Toast(msg) => { self.toast = Some((msg, Instant::now())); self.window.request_redraw(); }
            Action::AppsTab => { let a = self.search.show(""); self.run_search(a); }
            Action::EditLook => { self.tour = Default::default(); self.search.open = false; self.hover = None; let a = self.editor.open(); self.run_search(a); }
            Action::Dialog(kind, cur) => self.pick_dialog(kind, cur),
            Action::Menu(what, labels) => self.show_menu(Menu::Drop, labels.into_iter().enumerate().map(|(i, l)| (l, format!("{what}\n{i}"))).collect()),
        } }
    }
    // the widgets shown on Home, in Settings' order (the snapshot check: all three)
    fn widget_list(&self) -> Vec<String> {
        if self.bare() && !self.s.get("blankParts").has_str("widgets") { return vec![]; } // (layout Empty: only if you added them back)
        if self.edgy() { return vec![]; } // (Edge and Picture have no place for them: nothing is asked for them either)
        if self.force_widgets { let mut v: Vec<String> = vec!["weather".into(), "todo".into(), "calendar".into()]; if self.s.get("widgets").has_str("stats") { v.push("stats".into()); } return v; } // (+ PC stats where the sample's settings ask for it)
        self.s.get("widgets").arr().iter().map(|w| w.str().to_string()).collect()
    }
    fn wg_hit(&self, h: Option<Hit>) -> Option<crate::nwidgets::Hit> { match h { Some(Hit::Widget(n)) => self.wg.spots.get(n).map(|s| s.1), _ => None } }
    fn has(&self, x: &str) -> bool { self.s.get("extras").has_str(x) }
    fn numkeys(&self) -> bool { self.has("numkeys") || self.has("nonav") } // 1 to 9 switch pages (always while the page switcher is hidden)
    // look switch "Matching cards" in Minimal: a game that is not Steam's takes the Steam covers' size (the widest), so the row is even
    fn card_size(&self) -> (f32, f32) {
        self.home.get("games").arr().iter().filter(|g| steam_run(g.get("run").str()))
            .filter_map(|g| self.hd.covers.get(g.get("id").str())?.as_ref().filter(|c| !c.0.is_empty()).map(|c| c.1))
            .fold(None, |m: Option<(f32, f32)>, s| if m.is_some_and(|m| m.0 >= s.0) { m } else { Some(s) }).unwrap_or((130.0, 196.0))
    }
    // a song is known and it is Spotify's (or Windows does not say whose): only then is Spotify's queue what comes next
    fn spotify_song(&self) -> bool { let a = self.song.get("app").str().to_lowercase(); self.song.get("title").truthy() && (a.is_empty() || a.contains("spotify")) }
    // how the Spotify queue shows on Home (Settings > Up next): line, left, volume or round
    fn queue_style(&self) -> &str { if let Some(q) = &self.force_queue { return q; } match self.s.get("queueStyle").str() { s @ ("left" | "volume" | "round") => s, _ => "line" } }
    fn beta(&self, x: &str) -> bool { self.s.get("beta").has_str(x) }
    // (flyinpages: Full 1, Subtle a quarter of the way, else 0: what fly_page is given)
    fn fly_pages(&self) -> f32 { if !self.beta("flyinpages") { 0.0 } else { match crate::anim::mode() { crate::anim::Mode::Full => 1.0, crate::anim::Mode::Subtle => 0.25, _ => 0.0 } } }
    fn off(&self, x: &str) -> bool { if self.bare() { return !self.s.get("blankParts").has_str(x); } self.s.get("hiddenSections").has_str(x) }
    fn gone(&self, x: &str) -> bool { !self.bare() && self.off(x) } // (the clock, the cover, the apps: Empty has its own way for them, the styles in draw_all) // (layout Empty: a part shows only once added back in Edit look)
    fn accent(&self) -> D2D1_COLOR_F { gfx::accent(&self.s) }
    fn css(&self, k: f32) -> (f32, f32) { let [l, t, r] = self.pads; (self.size_px.0 as f32 / k - l - r, self.size_px.1 as f32 / k - t) } // (the pages' room)

    // the one played last (the first of those if several), for "Jump back in"; none if nothing was ever played
    fn recent(list: &[LibGame]) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (i, g) in list.iter().enumerate() { if g.last > 0.0 && best.map_or(true, |b| g.last > list[b].last) { best = Some(i); } }
        best
    }
    // .lib (at most 1400 wide, centred) and its grid: columns at least 150 wide, 18 apart
    // (the Icons view, .lib-grid.icons: columns at least 112 wide, 10 apart)
    fn games_grid(w: f32, icons: bool) -> (f32, f32, usize, f32) {
        let lw = (w - 112.0).min(1400.0);
        let (min, gap) = if icons { (112.0, 10.0) } else { (150.0, 18.0) };
        let cols = (((lw + gap) / (min + gap)).floor() as usize).max(1);
        (( w - lw) / 2.0, lw, cols, (lw - gap * (cols - 1) as f32) / cols as f32)
    }
    // game pictures: Covers or Icons, on the Games page and for Steam tiles on Home (the hub's gamesView; unset = Covers)
    fn lib_icons(&self) -> bool { self.s.get("gamesView").str() == "icons" }
    // ...and Home's own choice for its game tiles (homeGames; unset: the same as the Games page)
    fn home_icons(&self) -> bool { match self.s.get("homeGames").str() { "icons" => true, "covers" => false, _ => self.lib_icons() } }
    // the music bar shows at the bottom of every page but Home and Music, unless switched off (nav.js showDock)
    fn dock_shown(&self) -> bool { self.page != "home" && self.page != "media" && !self.off("music") }
    fn look(&self) -> Look {
        let mut l = Look { edge: "#ffffff1f", dots: if self.s.get("nav").str() == "dots" || self.edgy() { Dots::Circles } else { Dots::Words }, pill_bg: "#17171b", pill_edge: "#ffffff1f" }; // (Settings > Page switcher: Dots)
        if self.beta("contrast") { // beta.css b-contrast: --edge and --glass win over the look's
            l.edge = "#a4a4b0"; l.pill_bg = "#050506"; l.pill_edge = "#a4a4b0";
        }
        l
    }
    // Home's layout (Settings > Layout; anything else is Cover)
    // (Empty is Minimal underneath: the parts you add back sit where Minimal has them, then go wherever you drag them)
    fn layout(&self) -> &str { match self.s.get("layout").str() { l @ ("minimal" | "split" | "stage" | "headline") => l, "blank" => "minimal", _ => "split" } }
    // Home in layout Empty: nothing on it but the background and what you add in Edit look
    fn bare(&self) -> bool { self.page == "home" && self.s.get("layout").str() == "blank" }
    // the big clock's size, by layout
    fn clock_px(&self) -> f32 { match self.layout() { "minimal" | "split" => 120.0, "stage" => 126.0, _ => 96.0 } }
    fn ensure_fonts(&mut self) {
        if self.fonts.is_some() { return; }
        let lk = self.look();
        let f = |fam: &str, w: i32, s: f32| gfx::font(fam, w, s);
        self.fonts = (|| { // (a font Windows could not make skips the frame, see draw_all)
        let (t, n) = (TEXTF, "Cascadia Mono");
        let dot = match lk.dots { Dots::Words => f(t, 400, 15.0)?, Dots::Circles => f(t, 600, 10.0)? };
        Some(Rc::new(Fonts { dot, mini: f(TEXTF, 500, 12.0)?, mini_i: f(TEXTF, 600, 10.0)?,   // (looks.css: the readout is the same quiet type in every look)
            clock: f(DISPLAY, 200, self.clock_px())?,
            h2_q: f(t, 500, 14.0)?, // (the headings)
            body: f(t, 400, 16.0)?, title: f(t, 700, 16.0)?, artist: f(t, 400, 13.0)?, time: f(n, 400, 12.0)?, small: f(t, 600, 12.0)?, pick_b: f(t, 700, 15.0)?, pick: f(t, 400, 15.0)?,
            m_title: f(DISPLAY, 800, 44.0)?, m_artist: f(t, 400, 22.0)?, m_time: f(n, 400, 14.0)?,
            g_h2: f(DISPLAY, 800, 30.0)?, g_count: f(TEXTF, 500, 15.0)?, g_pill_on: f(t, 600, 16.0)?, g_h3: f(DISPLAY, 800, 34.0)?, g_name: f(t, 600, 14.0)?, g_tiny: f(t, 400, 13.0)?, // (Games: games.css)
            np_title: f(t, 700, 24.0)?, np_artist: f(t, 400, 15.0)?, np_next: f(t, 400, 12.0)?, np_next_b: f(t, 600, 12.0)?,
            top_clock: f(DISPLAY, 500, 17.0)?, d_title: f(t, 600, 14.0)?, d_artist: f(t, 400, 12.0)?, d_time: f(n, 400, 11.0)?, // (the strip's clock; the music bar)
            // (the System cards' small capitals and big number, .card small / .card b with --num)
            s_label: f(t, 600, 12.0)?, s_big: f(DISPLAY, 200, 40.0)?,
            s_note: f(t, 400, 14.0)?, s_btn: f(t, 400, 13.0)?, s_em: f(t, 600, 11.0)? })) })(); // (System: system.css, extras.css) // (the Music page: music.css .media)
    }


    // ---- drawing ----
    pub fn draw_all(&mut self, rt: &ID2D1RenderTarget, k: f32) -> bool {
        self.ensure_fonts();
        if self.fonts.is_none() { return true; } // (Windows' font service failed for a moment: skip this frame, the next one tries again)
        { let t0 = Instant::now(); self.prepare(rt, k); crate::prof("home: making pictures", t0); }
        let lk = self.look();
        let (w, h) = self.css(k);
        let (ox, oy) = (self.pads[0], self.pads[1]); let (fw, fh0) = (w + ox + self.pads[2], h + oy); // (the whole window, for the background)
        let acc = self.accent();
        let sn = |r: D2D_RECT_F| gfx::snap(r, k);
        let hv = self.hover;
        let mut hits: Vec<(D2D_RECT_F, Hit)> = vec![];
        // Edit look (neditor.rs): each part's values, and where it went (for the editor to pick it)
        let want = (self.bare(), format!("{}{}", self.s.get("blankParts").js(), self.s.get("hiddenSections").js()));
        if self.styles_raw != *self.s.get("styles") || self.styles_for != want { // (copied only when they changed, not every frame)
            self.styles_raw = self.s.get("styles").clone();
            let mut st = self.styles_raw.clone();
            if want.0 { // layout Empty: each part not added back is hidden for good (hide 2: not even faint in Edit look; never saved)
                let parts = self.s.get("blankParts");
                for (part, keys) in [("clock", &["bigclock", "bigdate"][..]), ("apps", &["el:#apps hr"]), ("top", &["top"])] {
                    if parts.has_str(part) { continue; }
                    for k in keys { let mine = st.get(k).clone(); st.put(k, (if mine.is_obj() { mine } else { J::Obj(vec![]) }).set("hide", J::Num(2.0))); }
                }
            }
            else { for (part, keys) in [("clock", &["bigclock", "bigdate"][..]), ("cover", &["el:#hero-np .np-art"])] { // (hidden from the right-click menu or Settings > Home: gone the same way)
                if !self.off(part) { continue; }
                for k in keys { let mine = st.get(k).clone(); st.put(k, (if mine.is_obj() { mine } else { J::Obj(vec![]) }).set("hide", J::Num(2.0))); }
            } }
            self.styles_c = Rc::new(st); self.styles_for = want;
        }
        let styles = self.styles_c.clone();
        let ed_spots: std::cell::RefCell<Vec<crate::neditor::Spot>> = Default::default();
        crate::neditor::EDITING.store(self.editor.on, std::sync::atomic::Ordering::Relaxed);
        let ed = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F| crate::neditor::spot(rt, &styles, &ed_spots, group, el, name, r);
        // ...and a thing whose drawing knows nothing of Edit look (a picture, an icon, a bar): drawn as ever until .end(rt), moved and stretched to where Edit look put it; `rad`: how round it is
        let part = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32| crate::neditor::part(rt, &styles, &ed_spots, group, el, name, r, rad);
        use crate::neditor::{begin, end};
        let mut search_acts: Vec<crate::nsearch::Action> = vec![];
        let hover_bg = hex("#1f1f25", 1.0); // button:hover in base.css
        let edge = hex(lk.edge, 1.0);
        let top_h = 67.0; // the strip's inside (a line is drawn along its bottom)
        unsafe { rt.BeginDraw(); }
        // Animations (anim.rs). Covered by another window or a game: none. Something opened or shut, or another tab of it
        // picked: the frame before crossfades into this one, and what opened rises into place.
        use crate::anim;
        anim::begin(anim::HOME, (&self.page, self.search.open, self.search.tab), self.behind);
        let view = ([self.search.open, self.editor.on, self.sheet.open.is_some(), self.scan.open || self.setup.open], (self.pages.view(), self.search.tab));
        if view != self.was_view {
            let opened = view.0.iter().zip(&self.was_view.0).any(|(now, was)| *now && !*was);
            if opened { anim::set("home.over", 0.0); }
            if view.0 == self.was_view.0 { anim::set("home.tab", 0.0); }
            self.fade.ask(if opened || view.0 == self.was_view.0 { 0.22 } else { 0.16 }); // (shutting: a little faster)
            self.was_view = view;
        }
        if self.pages.holding() { self.fade.hold(); }
        { let _p = crate::Prof("home: crossfade's picture taken", Instant::now()); self.fade.begin(rt, "home.fade", self.behind); }
        // Home or System, where the wheel put it: glides there (it went a third of the way each frame, which on a 270 Hz screen is a jump)
        { let off = anim::glide("home.scroll"); self.hd.at = self.hd.to + off; self.wheeled |= off != 0.0; } // (wheeled: what is under the mouse is looked up again as it moves)
        let over = if self.edgy() { (0.0, anim::enter("home.over", 0.24, 500.0).1) } else { (-anim::enter("home.over", 0.24, 24.0).1, 0.0) }; // the search panel on its way in from the left edge (layout Edge: from the bottom)
        let shift = |dx: f32, dy: f32| gfx::shift(rt, dx, dy);
        // background (body background: the top layer listed first in the CSS, drawn last here)
        gfx::BASE.set((0.0, 0.0)); shift(0.0, 0.0);
        let all = rect(0.0, 0.0, fw, fh0);
        self.wall.plain = self.page == "media" && !crate::nascii::on_music(&self.s);
        let covered = crate::nwall::cover_page(&self.s, false, &self.page) && self.song.get("title").truthy(); // (the Music page with Beta "nowplaying": its cover all over the background)
        self.wall.hide(&self.s, covered);
        let tall = self.wall_h(k, fh0); let wet = crate::to_screen_end(self.hwnd, k, fh0); // (wet: it rains over the whole screen, as on the other monitors and the taskbar. With another height here neither screen ever took over the other's background, `Wall::alike`)
        let (px, bare) = (((fw * k).round() as u32, (tall * k).round() as u32), !covered && !dims(&self.s, &self.page)); let lit = (crate::nwall::vivid(&self.s, &self.page, covered), home_light(&self.s, &self.page)); let there = self.wall.ready(rt, fw, tall, wet, &self.s, px, false, bare, lit);
        if there { unsafe { rt.PushAxisAlignedClip(&rect(0.0, 0.0, 0.0, 0.0), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); } } // (another monitor's window has just drawn this very background: it is in the frame already)
        gfx::fill(rt, all, 0.0, gfx::back(&self.s));
        if gfx::neon_style(&self.s) { crate::neon::backdrop(rt, fw, fh0, 68.0 + oy, gfx::second(&self.s)); } // (Neon: stars and two shards on the flat colour)
        let walled = self.wall.under(rt, fw, tall, &self.s, px, false, self.hwnd, crate::main_monitor(&self.s)); // (nwall.rs: the picture, slideshow or video you chose)
        if !gfx::solid(&self.s) { // (Solid: the flat colour alone)
        let fh = crate::to_screen_end(self.hwnd, k, fh0); // (the screen below Home too: the taskbar carries the same glow on)
        if crate::nwall::tinted(&self.s, false) { gfx::radial(rt, all, 0.82 * fw, 0.52 * fh, 0.6 * fw, 0.75 * fh, D2D1_COLOR_F { a: 0.42, ..acc }, 0.7); } // (the music rings carry the colour themselves: under it their dark parts went grey)
        if !walled { if let Some(g) = &self.glow { gfx::draw_smooth(rt, g, rect(0.0, 0.0, fw, fh), 1.0); } gfx::fill(rt, all, 0.0, hex("#0710137a", 1.0)); } // (looks.css: 48% dark over the album glow; a background you chose: no glow over it)
        }
        self.wall.over(rt, fw, tall, &self.s);
        if walled && dims(&self.s, &self.page) { gfx::fill(rt, all, 0.0, rgba(0, 0, 0, 0.5)); } // (Edge and Picture show the picture itself on Home; the other pages have words right on it)
        // the Music page with Beta "nowplaying": the whole page glows with the cover too (under the strip at the top)
        if covered { // (Solid: the flat colour here too)
            let ph = h - self.bottom_pad;
            if walled { gfx::fill(rt, all, 0.0, gfx::back(&self.s)); } // (the cover is a little see-through, and a skipped song has none for a moment: a chosen background showed)
            if let Some(g) = &self.glow { gfx::draw_smooth(rt, g, rect(ox - 0.12 * w, oy - 0.12 * ph, 1.24 * w, 1.24 * ph), 0.95); }
        }
        if there { unsafe { rt.PopAxisAlignedClip(); } }
        self.wall.rain(rt, fw, wet, &self.s, bare);
        self.wall.front(rt, fw, tall); // (the circle of bars)
        gfx::BASE.set((ox, oy)); shift(0.0, 0.0); // (from here on everything is placed inside the taskbar's side)

        // resting (look switch "rest"): the strip, the page and the things added in Edit look are left out (clipped to
        // nothing, their click areas dropped); only the background, then draw_rest
        let other = self.editor.on && self.editor.other; // (Edit look on the other monitors' pieces: only those, on the bare background)
        let rest_view = self.resting && self.page == "home" || other;
        if rest_view && !other { unsafe { rt.PushAxisAlignedClip(&rect(0.0, 0.0, 0.0, 0.0), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); } }
        // the things you added that sit under the page (Edit look; ndecor.rs)
        let caret = self.wg.typing.then(|| self.caret_at.elapsed().as_millis() / 530 % 2 == 0);
        self.wg.hover = self.wg_hit(hv); self.wg.spots.clear(); // (what was hovered is read from the last frame's spots before they go)
        crate::npieces::share(|s| if s.home != (w, h) { s.home = (w, h); s.v += 1; }); // (another size: the pieces on the other monitors are placed again)
        let on_page = self.view().to_string();
        search_acts.extend(self.editor.decor.draw(rt, &self.s, &on_page, true, &ed_spots, &|id| icon_of(&self.icons, &self.home, id), &mut crate::ndecor::Live { wg: &mut self.wg, song: &self.song, acc, caret }));
        if other { unsafe { rt.PushAxisAlignedClip(&rect(0.0, 0.0, 0.0, 0.0), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); } } // (the page itself is not drawn, only its pieces before and after it)
        let fonts = self.fonts.clone().unwrap(); let f = &*fonts; // (an Rc: the pages are drawn by &mut self methods, which a borrow of self.fonts would block)
        // ---- top strip ----
        // (the Music page: only the page dots, nothing else; the music is the page)
        let top_shown = self.page != "media";
        let edge_home = self.edge_home(); let (mut pad_r, mut lift) = (78.0, 0.0);
        let mut stay = 0.0; // (layout Picture: the page dots stay on the screen while their panel is away)
        if edge_home { let up = self.edge_top(f, &styles); if self.s.get("layout").str() == "picture" { stay = -up; } lift = up; shift(0.0, up); self.draw_edge_top(rt, f, w, k, &styles, &ed_spots); }
        let (st_top, top_r) = ed("top", "#top", "Top strip", rect(0.0, 0.0, w, top_h + 1.0));
        let sc_top = begin(rt, &st_top, top_r);
        if top_shown { st_top.decor(rt, top_r); }
        if top_shown && !self.beta("noline") && !edge_home { let p = part("divider", "#top hr", "Top strip line", rect(0.0, 64.0, w, 7.0), 0.0); gfx::fill(rt, rect(0.0, 67.0, w, 1.0), 0.0, p.st.col(edge)); p.end(rt); }
        // (no name beside the menu button: it is on the taskbar)
        // the pages: words (one underlined), or dots
        let pages: Vec<String> = self.home.get("pages").arr().iter().map(|p| p.at(1).str().to_string()).collect();
        let cur = self.home.get("pages").arr().iter().position(|p| p.at(0).str() == self.page).unwrap_or(0); // the page shown
        let music = self.page == "media";
        let names_end; // where the page names stop
        // "Hide the page switcher": it comes down while the mouse is at the top (the way out when no key works), and in Edit look; with "Never show it" (nonavever) only in the tour (the ways out then: right-click the background, Esc)
        let nav = crate::anim::to("home.nav.shown", if !self.has("nonav") || self.nav_near || self.editor.on && !self.has("nonavever") || self.tour.at() == crate::ntour::At::Pages || matches!(hv, Some(Hit::Page(_))) { 1.0 } else { 0.0 }, 0.22); let nav_hits = hits.len();
        let (open, mut dots_w) = (edge::dots_room(nav), 0.0); // (Edge and Picture: the dots' room beside the power button, closed while they are hidden)
        if nav < 1.0 { shift(0.0, lift - 70.0 * (1.0 - nav)); }
        if nav <= 0.0 { unsafe { rt.PushAxisAlignedClip(&rect(0.0, 0.0, 0.0, 0.0), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); } } // (still laid out: what stands beside it keeps its place)
        match lk.dots {
            Dots::Words => {
                let lines: Vec<Line> = pages.iter().map(|p| gfx::line(&f.dot, p, 1000.0, 21.0, 0.0)).collect::<Option<_>>().unwrap_or_default(); // (one label that fails to lay out drops the row for this frame: a filter would shift every later dot onto the wrong page)
                let total: f32 = lines.iter().map(|l| l.width).sum::<f32>() + 30.0 * lines.len().saturating_sub(1) as f32;
                let mut x = (w - total) / 2.0;
                for (i, l) in lines.iter().enumerate() {
                    let (st, dr) = ed("dots", &format!("#dots > :nth-child({})", i + 1), &pages[i], rect(x, 0.0, l.width, 68.0));
                    let sc = begin(rt, &st, dr); st.decor(rt, dr);
                    hits.push((st.vis(dr), Hit::Page(i)));
                    gfx::text(rt, l, x, 22.5, st.col(if i == cur || hv == Some(Hit::Page(i)) { gfx::c_text() } else { gfx::c_dim() }));
                    if i == cur { gfx::fill(rt, sn(rect(anim::slide("home.nav.x", x, 0.3), 66.0, anim::slide("home.nav.w", l.width, 0.3), 2.0)), 0.0, acc); } // (the line glides to the page picked)
                    end(rt, sc);
                    x += l.width + 30.0;
                }
                names_end = x - 30.0;
            }
            Dots::Circles => { // 12px rings 10px apart, the one shown filled in, centred on the screen (no page name: the dots say where you are)
                let n = pages.len();
                // look switch "Page names on the dots": the page shown is a short pill with its name, grown from its dot
                // (0.18s, tick redraws meanwhile); another dot under the mouse says its page in a small label below
                let named = self.beta("dotnames");
                let cur_l = named.then(|| pages.get(cur).and_then(|p| gfx::line(&f.small, p, 300.0, lu(16.8), 0.0))).flatten();
                let grow = crate::nbar::ease((self.page_at.elapsed().as_secs_f32() * crate::anim::speed() / 0.18).min(1.0));
                let cur_w = cur_l.as_ref().map_or(12.0, |l| 12.0 + (l.width + 8.0) * grow);
                let total = 12.0 * n as f32 + 10.0 * n.saturating_sub(1) as f32 + cur_w - 12.0;
                let right = self.edgy(); let mut x = if right { w - pad_r - total } else { (w - total) / 2.0 }; // (Edge and Picture: beside the power button on every page, as on Home the song hangs in the middle; they must not jump as you change page)
                let cy = (top_h - 12.0) / 2.0 + stay;
                if stay > 0.0 { gfx::radial(rt, rect(w - 620.0, stay, 620.0, 220.0), w - 110.0, stay, 510.0, 200.0, rgba(0, 0, 0, 0.42 * (stay / 60.0).min(1.0)), 1.0); } // (a soft shade: readable on a bright picture)
                let mut tip = None;
                for i in 0..n {
                    let dw = if i == cur { cur_w } else { 12.0 };
                    let pill = i == cur && cur_l.is_some();
                    let (st, r) = ed("dots", &format!("#dots > :nth-child({})", i + 1), pages.get(i).map_or("", |p| p.as_str()), sn(if pill { rect(x, cy - 4.0, dw, 20.0) } else { rect(x, cy, 12.0, 12.0) }));
                    let sc = begin(rt, &st, r);
                    hits.push((crate::neditor::seen(rt, rect(x - 5.0, stay, dw + 10.0, top_h)).0, Hit::Page(i))); // (taller than the dot, so place_hits can't match it: noted where it is seen)
                    if named && i != cur && hv == Some(Hit::Page(i)) { tip = Some((x + 6.0, i)); }
                    if let (true, Some(l)) = (pill, &cur_l) {
                        let bg = st.bg(acc);
                        gfx::fill(rt, r, st.rad(10.0), bg);
                        let dark = 0.299 * bg.r + 0.587 * bg.g + 0.114 * bg.b > 0.55; // (the name readable on any accent)
                        unsafe { rt.PushAxisAlignedClip(&r, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); }
                        gfx::text(rt, l, r.left + 10.0, r.top + (20.0 - lu(16.8)) / 2.0, st.col(if dark { rgba(0x0b, 0x0b, 0x0d, grow) } else { rgba(255, 255, 255, grow) }));
                        unsafe { rt.PopAxisAlignedClip(); }
                    }
                    else if i == cur { // (the filled dot glides over from the page before; its own place shows a ring meanwhile)
                        let dx = anim::slide("home.nav.x", r.left, 0.3) - r.left;
                        if dx.abs() > 0.5 { if let Some(b) = gfx::brush(rt, hex("#ffffff73", 1.0)) { unsafe { rt.DrawRoundedRectangle(&windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: r.left + 1.0, top: r.top + 1.0, right: r.right - 1.0, bottom: r.bottom - 1.0 }, radiusX: 5.0, radiusY: 5.0 }, &b, 2.0, None); } } }
                        gfx::fill(rt, D2D_RECT_F { left: r.left + dx, right: r.right + dx, ..r }, st.rad(6.0), st.bg(acc));
                    }
                    else {
                        if hv == Some(Hit::Page(i)) { gfx::fill(rt, r, 6.0, hex("#ffffff26", 1.0)); }
                        let ring = D2D_RECT_F { left: r.left + 1.0, top: r.top + 1.0, right: r.right - 1.0, bottom: r.bottom - 1.0 };
                        if let Some(b) = gfx::brush(rt, hex("#ffffff73", 1.0)) { unsafe { rt.DrawRoundedRectangle(&windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT { rect: ring, radiusX: 5.0, radiusY: 5.0 }, &b, 2.0, None); } }
                        st.decor_r(rt, r, 6.0);
                    }
                    end(rt, sc);
                    x += dw + 10.0;
                }
                names_end = if edge_home { w / 2.0 + 215.0 } else if right { w / 2.0 } else { x - 10.0 }; if right { dots_w = total + 20.0; pad_r += dots_w * open; }
                if let Some((cx, l)) = tip.and_then(|(cx, i)| Some((cx, gfx::line(&f.mini, &pages[i], 300.0, 16.0, 0.0)?))) {
                    let r = sn(rect(cx - l.width / 2.0 - 8.0, cy + 12.0 + 5.0, l.width + 16.0, 18.0));
                    gfx::fill(rt, r, 9.0, hex("#1f1f25", 1.0)); gfx::border(rt, r, 9.0, hex("#ffffff24", 1.0));
                    gfx::text(rt, &l, r.left + 8.0, r.top + 1.0, gfx::c_text());
                }
            }
        }
        if nav <= 0.0 { unsafe { rt.PopAxisAlignedClip(); } hits.truncate(nav_hits); }
        if nav < 1.0 { shift(0.0, lift); }
        if top_shown {
        // "Version 1.1 is out" left of the power button, until its x is clicked: the rest of the strip moves along (no room: only Settings > General says it)
        let shut = dots_w * (1.0 - open); // (what does not fit beside the dots stays out while they are hidden too, or it would blink away as they come)
        let news = new_version(&self.s).filter(|_| !self.has("nonews") && self.s.get("updateSkip") != self.s.get("updateNew")).and_then(|v| gfx::line(&f.small, &match self.s.get("updateHow").str() { "busy" => format!("Getting version {v}\u{2026}"), "failed" => format!("Couldn't update to {v}"), _ => format!("Version {v} is out") }, 300.0, lu(16.8), 0.0)).filter(|l| w - pad_r - shut - l.width - 200.0 > names_end);
        let lone = news.is_none();
        let pad_r = if let Some(l) = news {
            let pw = l.width + 12.0 + 30.0;
            let r = sn(rect(w - pad_r - pw, (top_h - 28.0) / 2.0, pw, 28.0));
            let p = part("topbtn", "#news", "New version", r, 14.0);
            for (b, hit) in [(D2D_RECT_F { right: r.right - 28.0, ..r }, Hit::News), (D2D_RECT_F { left: r.right - 28.0, ..r }, Hit::NewsX)] { hits.push((crate::neditor::seen(rt, b).0, hit)); } // (halves of one thing: place_hits can't match them, so where they are seen is worked out here)
            gfx::fill(rt, r, p.st.rad(14.0), hex(if hv == Some(Hit::News) { "#22222a" } else { "#17171b" }, 1.0)); gfx::border(rt, r, p.st.rad(14.0), D2D1_COLOR_F { a: 0.6, ..acc });
            gfx::text(rt, &l, r.left + 12.0, r.top + (28.0 - lu(16.8)) / 2.0, p.st.col(gfx::c_text()));
            gfx::svg_stroke(rt, "M6 6l12 12M18 6 6 18", r.right - 23.0, r.top + 7.0, 14.0, 2.0, p.st.col(if hv == Some(Hit::NewsX) { gfx::c_text() } else { gfx::c_dim() }));
            p.end(rt);
            pad_r + pw + 14.0
        } else { pad_r };
        // the PC readout, right-aligned at 78px from the edge: "CPU 4%  RAM 85%  GPU 6% · 49°"
        // (the readout only with Extras > PC stats in the corner; the time is shown either way)
        {
            let st = &self.stats;
            let mut parts = vec![];
            if self.has("stats") && st != &J::Null {
                parts = vec![("CPU", format!("{}%", st.get("cpu").num())), ("RAM", format!("{}%", st.get("ram").num()))];
                if st.get("gpu") != &J::Null { parts.push(("GPU", if st.get("gpuTemp") != &J::Null { format!("{}% · {}°", st.get("gpu").num(), st.get("gpuTemp").num()) } else { format!("{}%", st.get("gpu").num()) })); }
            }
            let lh = 12.0; // looks.css #mini: 12px numbers, 10px labels spaced .12em, 5px then 14px apart
            let made: Vec<(Line, Line)> = parts.iter().filter_map(|(a, b)| Some((gfx::line(&f.mini_i, a, 1000.0, lh, 1.2)?, gfx::line(&f.mini, b, 1000.0, lh, 0.0)?))).collect();
            let total: f32 = made.iter().map(|(a, b)| a.width + 5.0 + b.width).sum::<f32>() + 14.0 * made.len().saturating_sub(1) as f32;
            // (on every page but Home the time comes last, after a thin line: looks.css #clock)
            let clock = (self.page != "home").then(|| gfx::line(&f.top_clock, &clock_text(&local_time(), self.s.get("clock24").truthy()), 400.0, 17.0, 0.17)).flatten();
            let right = w - pad_r - clock.as_ref().map_or(0.0, |c| c.width + 16.0 + 1.0 + 16.0);
            if let Some(c) = &clock {
                gfx::fill(rt, gfx::snap(rect(w - pad_r - c.width - 16.0 - 1.0, (top_h - 17.0) / 2.0, 1.0, 17.0), k), 0.0, hex("#ffffff1f", 1.0));
                let (st, r) = ed("clocksmall", "#clock", "Small clock", rect(w - pad_r - c.width, (top_h - 17.0) / 2.0, c.width, 17.0));
                let sc = begin(rt, &st, r); st.decor(rt, r);
                gfx::text(rt, c, w - pad_r - c.width, (top_h - 17.0) / 2.0, st.col(gfx::c_text()));
                end(rt, sc);
            }
            // Extras > Screenshot: a 38px button left of the time, 16 apart (extras.css #shot), the readout 16 left of it
            let right = if self.has("screenshot") {
                let bx = right - 38.0; // (right already leaves the 16px gap before the time's line)
                let r = sn(rect(bx, (top_h - 38.0) / 2.0, 38.0, 38.0));
                let p = part("topbtn", "#shot", "Screenshot", r, 10.0);
                hits.push((p.vis, Hit::Shot));
                gfx::fill(rt, r, p.st.rad(10.0), hex(if hv == Some(Hit::Shot) { "#22222a" } else { "#17171b" }, 1.0));
                gfx::svg(rt, SHOT, bx + 9.0, r.top + 9.0, 20.0, p.st.col(rgba(255, 255, 255, 1.0)));
                p.end(rt);
                bx - 16.0
            } else { right };
            let (made, total) = if right - shut - total < names_end + 16.0 { (vec![], 0.0) } else { (made, total) }; // (a narrow screen: no room left beside the page names)
            let far = if lone && total == 0.0 && !self.has("screenshot") { w - 50.0 - (28.0 + dots_w) * open } else { right - total }; // (nothing but the power button: as much room left of it as right)
            if edge_home && (self.strip_l - far).abs() > 0.5 { self.strip_l = far; self.again = Some(self.np_cover); } // (the panel under it is drawn once more, as wide)
            let (mut x, y) = (right - total, (top_h - lh) / 2.0);
            let (st, r) = ed("mini", "#mini", "PC readout", rect(x, y, total, lh));
            let sc = begin(rt, &st, r); if !made.is_empty() { st.decor(rt, r); }
            for (a, b) in &made {
                gfx::text(rt, a, x, y + b.baseline - a.baseline, hex("#8b8b94", 1.0)); x += a.width + 5.0; // the label sits on the number's baseline
                gfx::text(rt, b, x, y, st.col(hex("#e4e4e8", 1.0))); x += b.width + 14.0;
            }
            end(rt, sc);
        }
        // the menu and power buttons in the top corners
        for (bx, icon, hit) in [(16.0, MENU, Hit::Tab), (w - 60.0, POWER, Hit::Power)] {
            // both only an icon until hovered, in every look (looks.css #pw, #tab): they sit in the background, not on it
            let (st, r) = ed("cornerbtn", if hit == Hit::Tab { "#tab" } else { "#pw" }, if hit == Hit::Tab { "Menu" } else { "Power" }, sn(rect(bx, 12.0, 44.0, 44.0)));
            let sc = begin(rt, &st, r);
            hits.push((st.vis(r), hit));
            let on = hv == Some(hit);
            if on { gfx::fill(rt, r, st.rad(12.0), hex("#ffffff12", 1.0)); }
            st.decor_r(rt, r, 12.0);
            gfx::svg_stroke(rt, icon, bx + 12.0, r.top + 12.0, 20.0, 2.2, D2D1_COLOR_F { a: if on { 1.0 } else { 0.65 }, ..st.col(rgba(255, 255, 255, 1.0)) });
            end(rt, sc);
        }
        } // top_shown
        end(rt, sc_top); shift(0.0, 0.0);
        // (Edit look: a click area follows its thing wherever that, or what it is inside, was moved; the page's own from here on)
        crate::neditor::place_hits(&mut hits, &ed_spots.borrow(), |r| r);
        let (n_pg, e_pg) = (hits.len(), ed_spots.borrow().len());
        let mut placed = false;
        // a page just come to rises (or, going back, comes down) the last 20px into place; a section of Settings, a few
        let pg_dy = anim::enter("home.page", 0.32, 20.0 * self.page_dir).1 + anim::enter("home.tab", 0.24, 10.0).1 * if self.search.open { 0.0 } else { 1.0 };
        let page_in = |on: bool| shift(0.0, if on { pg_dy } else { 0.0 }); // (off while a page sets its clip: that stays where the page ends up)

        let fr = Frame { rt, f, lk, acc, w, h, k, hv, hover_bg, edge, pg_dy, styles: &styles, ed_spots: &ed_spots };
        if !matches!(self.page.as_str(), "custom" | "tweaks") { let a = self.pages.left(); search_acts.extend(a); }
        if self.page == "games" {
            self.draw_games(&fr, &mut hits);
        } else if matches!(self.page.as_str(), "custom" | "tweaks") {
            // ---- Settings and Tweaks, drawn natively (npages.rs): they scroll under the strip, above the music bar ----
            let (view_t, view_b) = (68.0, h - self.bottom_pad - if self.dock_shown() { 64.0 + 14.0 } else { 0.0 });
            let lk = self.look();
            let page = self.page.clone();
            page_in(true);
            self.pages.fly = self.fly_pages();
            let a = self.pages.draw(rt, &page, rect(0.0, view_t, w, view_b - view_t), acc, &self.s, (hex(lk.pill_bg, 1.0), hex(lk.pill_edge, 1.0)), hex(lk.edge, 1.0));
            search_acts.extend(a);
            shift(0.0, 0.0);
            if self.dock_shown() { let vt = self.draw_dock(rt, w, h, acc, &mut hits, &styles, &ed_spots); self.vol_track = vt; }
        } else if self.page == "system" {
            self.draw_system(&fr, &mut hits);
        } else if !music && self.sings() && !self.resting {
            self.draw_lyrics(&fr, &mut hits);
        } else if edge_home {
            self.draw_edge(&fr, &mut hits);
        } else if !music && self.edgy() && self.resting { let ph = h - self.bottom_pad; self.rings_at(w / 2.0, ph * 0.46, ph * 0.4, w, h, false); // (resting: the circle of bars stays where draw_edge has it)
        } else if !music {
            self.draw_home(&fr, &mut hits); placed = true; // (Home's own click areas are placed there)
        } else {
            self.draw_music(&fr, &mut hits);
        }
        shift(0.0, 0.0);
        if !placed { crate::neditor::place_hits(&mut hits[n_pg..], &ed_spots.borrow()[e_pg..], |r| r); } // (the other pages' click areas, as Home's above)
        if other { unsafe { rt.PopAxisAlignedClip(); } hits.clear(); ed_spots.borrow_mut().retain(|s| s.group == "decor"); PEND.with(|p| p.borrow_mut().clear()); }
        search_acts.extend(self.editor.decor.draw(rt, &self.s, &on_page, false, &ed_spots, &|id| icon_of(&self.icons, &self.home, id), &mut crate::ndecor::Live { wg: &mut self.wg, song: &self.song, acc, caret }));
        if !rest_view || other { PEND.with(|p| p.borrow_mut().extend(self.editor.decor.viz.iter().map(|&(m, r, acc, o)| Viz { m, r, rad: 0.0, acc, clip: None, bare: true, o }))); } // (your visualizers, over the page: drawn by bars_late)
        if rest_view && !other { unsafe { rt.PopAxisAlignedClip(); } hits.clear(); self.draw_rest(rt, f, w, h, acc); }
        // something lies over the page: the visualizers go under it now, and none is kept, as redrawing their boxes alone would paint over it
        if self.toast.is_some() || self.editor.on || self.search.open || self.sheet.open.is_some() || self.scan.open || self.setup.open || self.tour.open() { self.bars_late(rt); VIZ.with(|v| v.borrow_mut().clear()); }
        // Edit look (neditor.rs): what each thing drawn is, then the editor over the page
        self.editor.spots = ed_spots.into_inner();
        // things hidden in Edit look take no clicks either (in Edit look they stay, faint, to be picked and shown again)
        if !self.editor.on {
            let gone: Vec<(D2D_RECT_F, bool)> = self.editor.spots.iter().filter(|sp| crate::neditor::Sty::of(&styles, sp.group, &sp.el).hidden()).map(|sp| (sp.r, sp.group == "picker")).collect(); // (true: Output or Mic itself)
            if !gone.is_empty() { hits.retain(|(r, h)| { if edge_home && *h == Hit::Cover { return true; } // (Edge's player: all of it, not the one part in its middle)
                 let pick = matches!(h, Hit::Out | Hit::Mic); // (in Stage and Headline they stand in the clock card's box, or the player's, but are not part of it: only hiding them takes their clicks)
                 let (x, y) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0); !gone.iter().any(|(g, own)| (*own || !pick) && x >= g.left && x < g.right && y >= g.top && y < g.bottom) }); }
            if !rest_view { hits.extend(self.editor.decor.clicks.iter().enumerate().map(|(i, c)| (c.0, Hit::Thing(i)))); let d = &self.editor.decor; hits.extend(d.cards_under.clone().chain(d.cards.clone()).filter_map(|i| self.wg.spots.get(i).map(|s| (s.0, Hit::Widget(i))))); } // (the apps and music buttons you added: after the hidden parts are taken out, so one over a hidden part still clicks)
        } else { self.editor.spots.retain(|sp| !crate::neditor::Sty::of(&styles, sp.group, &sp.el).gone()); } // (Edit look: a part layout Empty leaves out can't be picked)
        if self.editor.on && !self.search.open { self.editor.draw(rt, w, h, self.bottom_pad, acc, &self.s); hits.clear(); }
        // the System page's closer look (nsheet.rs), over the page: it has the clicks while open
        if self.sheet.open.is_some() { self.sheet.draw(rt, w, h, acc, &self.stats); hits.clear(); }
        // the scan results and the setup (nscan.rs, nsetup.rs), cards over the page: they have the clicks while open
        if self.scan.open || self.setup.open {
            let lk = self.look(); let pill = (hex(lk.pill_bg, 1.0), hex(lk.pill_edge, 1.0));
            self.scan.draw(rt, w, h, self.bottom_pad, acc, pill);
            self.setup.draw(rt, w, h, self.bottom_pad, acc, &self.s, pill);
            hits.clear();
        }
        // the quick tour (ntour.rs), over Home: the step's thing is found by its click area
        if self.tour.open() && !self.setup.open {
            use crate::ntour::At;
            let mut lit: Option<D2D_RECT_F> = None; let at = self.tour.at();
            for (r, h) in &hits { if match at { At::Pages => matches!(h, Hit::Page(_)), At::Search => *h == Hit::Tab, At::Power => *h == Hit::Power, At::Tile => lit.is_none() && matches!(h, Hit::App(_) | Hit::Game(_) | Hit::File(_)), At::Middle => false } {
                lit = Some(lit.map_or(*r, |l| D2D_RECT_F { left: l.left.min(r.left), top: l.top.min(r.top), right: l.right.max(r.right), bottom: l.bottom.max(r.bottom) })); } }
            self.tour.draw(rt, w, h - self.bottom_pad, acc, &self.s, lit);
            hits.clear();
        }
        // "Opening Spotify…": the page's toast (system.css #toast), 112px above the bottom, fading and rising in over .2s; after the cards above, whose own messages it also shows
        if let Some((msg, at)) = &self.toast {
            let age = at.elapsed().as_secs_f32();
            let t = if anim::on() { anim::ease((age / 0.2).min(1.0).min(((self.toast_life() - age) / 0.2).clamp(0.0, 1.0))) } else { 1.0 }; // (Animations off: there at once)
            if let (Some(l), true) = (gfx::line(&f.body, msg, w - 40.0, lu(22.4), 0.0), t > 0.0) {
                let (bw, bh) = (l.width + 34.0, lu(22.4) + 20.0);
                let r = sn(rect((w - bw) / 2.0, h - self.bottom_pad - 112.0 - bh + 20.0 * (1.0 - t), bw, bh));
                gfx::layer(rt, r, t, || { gfx::fill(rt, r, 12.0, hex("#17171b", 1.0)); gfx::border(rt, r, 12.0, acc); gfx::text(rt, &l, r.left + 17.0, r.top + 10.0, gfx::c_text()); });
                if self.can_undo() { hits.push((r, Hit::Unhide)); }
            }
        }
        // the search panel (nsearch.rs), over the page
        if self.search.open {
            self.search.caret_on = self.search.blink();
            shift(over.0, over.1);
            let a = self.search.draw(rt, w, h, self.bottom_pad, hex(self.s.get("bg").str(), 1.0), acc, &self.s);
            shift(0.0, 0.0);
            hits.clear();
            search_acts.extend(a);
        }
        gfx::BASE.set((0.0, 0.0)); shift(0.0, 0.0);
        // the faint grain over everything (was pages\grain.js)
        if let Some(g) = &self.grain { gfx::tile(rt, g, all, 0.0, 0.02); }
        self.bars_late(rt); // (the visualizer, noted while its page drew)
        self.fade.end(rt, "home.fade", all); // (the frame before a change, fading away over this one)
        self.hits = hits;
        let ok = gfx::end(rt);
        if std::mem::take(&mut self.wheeled) { self.update_hover(); } // a wheel scroll moved things under the mouse: the same hover update a mouse move does, on the new hits
        if !search_acts.is_empty() { self.run_search(search_acts); }
        if std::mem::take(&mut self.editor.decor.refont) { self.fonts = None; self.window.request_redraw(); } // (one of your fonts arrived or went: text in it is made again)
        ok
    }
    // The music bar (music.css #dock): a floating bar 14px above the bottom, at most 900 wide, the song at the left, the
    // buttons and the time in the middle, the volume at the right, the cover's colours softly across it.
    #[allow(clippy::too_many_arguments)]
    fn draw_dock(&self, rt: &ID2D1RenderTarget, w: f32, h: f32, acc: D2D1_COLOR_F, hits: &mut Vec<(D2D_RECT_F, Hit)>, styles: &J, spots: &std::cell::RefCell<Vec<crate::neditor::Spot>>) -> (f32, f32) {
        use crate::neditor::{begin, end};
        let ed = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F| crate::neditor::spot(rt, styles, spots, group, el, name, r); // (returns the volume slider's place)
        let part = |group: &'static str, el: &str, name: &str, r: D2D_RECT_F, rad: f32| crate::neditor::part(rt, styles, spots, group, el, name, r, rad);
        let Some(f) = self.fonts.as_ref() else { return self.vol_track };
        let k = gfx::scale_of(rt);
        let hv = self.hover;
        let dw = (w - 40.0).min(900.0);
        let r = gfx::snap(rect((w - dw) / 2.0, h - self.bottom_pad - 14.0 - 64.0, dw, 64.0), k);
        if let Some((_, Some((b, pad)))) = &self.dock_shadow { gfx::draw(rt, b, rect(r.left + 10.0 - pad, r.top - 2.0 + 10.0 - pad, dw - 20.0 + 2.0 * pad, 64.0 - 20.0 + 2.0 * pad), 1.0); }
        let (st_dock, r) = ed("dock", "#dock", "Bottom music bar", r);
        let sc_dock = begin(rt, &st_dock, r);
        let dr = st_dock.rad(20.0);
        let neon = gfx::neon_style(&self.s); let acc = if neon { gfx::bright(&self.s) } else { acc }; // (Style "Neon": a dark box edged in the bright accent, no cover glow in it; a diamond to play, darts beside it)
        let dr = if neon { st_dock.rad(0.0) } else { dr };
        gfx::fill(rt, r, dr, st_dock.bg(if neon { hex("#04060a", 0.92) } else { rgba(20, 20, 24, 0.82) }));
        if let (Some(g), false) = (&self.dock_glow, neon) { // inset -30px, 42%, cut to the bar's rounded shape
            gfx::draw_rounded_at(rt, g, r, dr, 0.42);
        }
        st_dock.border(rt, r, dr, Some(if neon { D2D1_COLOR_F { a: 0.7, ..acc } } else { hex("#ffffff14", 1.0) }));
        // three columns: 1fr, 1.2fr (at least 280), .7fr, 22px apart, inside 10px left and 14px right
        let inner = dw - 10.0 - 14.0 - 44.0;
        let (c1, c2) = (inner / 2.9, (inner / 2.9 * 1.2).max(280.0));
        let c1 = if c2 > inner / 2.9 * 1.2 { (inner - c2) / 1.7 } else { c1 };
        let x1 = r.left + 10.0; let x2 = x1 + c1 + 22.0; let x4 = r.right - 14.0;
        let my = (r.top + r.bottom) / 2.0;
        let none = !self.song.get("title").truthy();
        // the song: the cover (44px, radius 10), its title and artist
        let cr = gfx::snap(rect(x1, my - 22.0, 44.0, 44.0), k);
        { let p = part("cover", "#dock .np-art", "Album cover", cr, 10.0);
          gfx::fill(rt, cr, p.st.rad(10.0), hex("#1c1c21", 1.0));
          if let (Some(b), false) = (&self.dock_cover, none) { gfx::draw_rounded(rt, b, cr, p.st.rad(10.0)); }
          p.end(rt); }
        let title = if none { "Nothing playing".to_string() } else { self.song.get("title").str().to_string() };
        let artist = if none { String::new() } else { let a = self.song.get("artist").str(); if a.is_empty() { self.song.get("album").str().to_string() } else { a.to_string() } };
        let tw = c1 - 44.0 - 12.0;
        let th = lu(19.6) + 1.0 + lu(16.8);
        { let (st, r) = ed("songtitle", "#dock .np-title", "Song title", rect(x1 + 56.0, my - th / 2.0, tw, lu(19.6))); let sc = begin(rt, &st, r); st.decor(rt, r);
          if let Some(l) = st.line(&f.d_title, &title, tw, lu(19.6), 0.0) { gfx::text(rt, &l, x1 + 56.0, my - th / 2.0, st.col(gfx::c_text())); } end(rt, sc); }
        { let (st, r) = ed("songartist", "#dock .np-artist", "Song artist", rect(x1 + 56.0, my - th / 2.0 + lu(19.6) + 1.0, tw, lu(16.8))); let sc = begin(rt, &st, r); st.decor(rt, r);
          if let Some(l) = st.line(&f.d_artist, &artist, tw, lu(16.8), 0.0) { gfx::text(rt, &l, x1 + 56.0, my - th / 2.0 + lu(19.6) + 1.0, st.col(gfx::c_dim())); } end(rt, sc); }
        // the buttons: 34px, play 38px in the album colour, 4px apart; then the time row
        let mut x = x2;
        for (i, (d, icon, hit)) in [(34.0, PREV, Hit::Prev), (38.0, if !none && self.song.get("playing").truthy() { PAUSE } else { PLAY }, Hit::Toggle), (34.0, NEXT, Hit::Next)].iter().enumerate() {
            let (st, b) = ed("musicbtn", &format!("#dock .ctl > button:nth-of-type({})", i + 1), ["Previous song", "Play or pause", "Next song"][i], gfx::snap(rect(x, my - d / 2.0, *d, *d), k));
            let sc = begin(rt, &st, b);
            hits.push((st.vis(b), *hit));
            let on = hv == Some(*hit);
            if on { let g = d / 2.0 + 14.0; gfx::radial(rt, rect(x + d / 2.0 - g, my - g, 2.0 * g, 2.0 * g), x + d / 2.0, my, g, g, D2D1_COLOR_F { a: if i == 1 { 0.55 } else { 0.4 }, ..acc }, 1.0); }
            let rad = st.rad(d / 2.0);
            if neon { let q = D2D_RECT_F { left: b.left + 5.0, top: b.top + 5.0, right: b.right - 5.0, bottom: b.bottom - 5.0 }; if i == 1 { crate::neon::play(rt, q, st.bg(gfx::second(&self.s)), on); } else { crate::neon::dart(rt, q, i == 0, st.col(acc), on); } }
            else if i == 1 { gfx::fill(rt, b, rad, st.bg(acc)); gfx::ring_box(rt, b, rad, 2.0, rgba(0, 0, 0, 0.4)); } else if on { gfx::fill(rt, b, rad, hex("#ffffff1f", 1.0)); } else { st.decor_r(rt, b, d / 2.0); }
            if i == 1 && !neon { st.border(rt, b, rad, None); }
            if !neon || i == 1 { gfx::svg(rt, icon, x + (d - 16.0) / 2.0, my - 8.0, 16.0, st.col(rgba(255, 255, 255, 1.0))); }
            end(rt, sc);
            x += d + 4.0;
        }
        let t0 = x - 4.0 + 18.0;
        let dur = if none { 0.0 } else { self.song.get("dur").num() as f32 };
        let ran = if self.song.get("playing").truthy() { self.song_at.elapsed().as_secs_f32() } else { 0.0 };
        let pos = if none { 0.0 } else { self.seek_pos((self.song.get("pos").num() as f32 + ran).min(dur), dur) };
        let (lp, ld) = (gfx::line(&f.d_time, &mmss(pos), 100.0, lu(15.4), 0.0), gfx::line(&f.d_time, &mmss(dur), 100.0, lu(15.4), 0.0));
        let (pw, dw2) = (lp.as_ref().map_or(0.0, |l| l.width), ld.as_ref().map_or(0.0, |l| l.width));
        let tend = x2 + c2;
        for (el, name, x, wd, secs) in [("#dock .pos", "Time played", t0, pw, pos), ("#dock .dur", "Song length", tend - dw2, dw2, dur)] {
            let p = part("songtime", el, name, rect(x, my - 11.5, wd, 23.0), 0.0);
            if let Some(l) = p.st.line(&f.d_time, &mmss(secs), 100.0, lu(15.4), 0.0) { gfx::text(rt, &l, x, my - lu(15.4) / 2.0, p.st.col(gfx::c_dim())); }
            p.end(rt);
        }
        let (bx, bw) = (t0 + pw + 10.0, tend - dw2 - 10.0 - (t0 + pw + 10.0));
        if bw > 10.0 {
            hits.push((rect(bx, my - 11.5, bw, 23.0), Hit::Seek));
            let p = part("progress", "#dock .seek", "Progress bar", rect(bx, my - 11.5, bw, 23.0), 0.0);
            seek_bar(rt, bx, my, bw, if hv == Some(Hit::Seek) { 7.0 } else { 5.0 }, if dur > 0.0 { pos / dur } else { 0.0 }, p.st.col(acc)); p.end(rt);
        }
        // the volume, at the right: the speaker, then a 130px slider (2px margin round it)
        let (sx, sw) = (x4 - 2.0 - 130.0, 130.0);
        let vx = sx - 2.0 - 10.0 - 36.0;
        hits.push((rect(vx, my - 18.0, 36.0, 36.0), Hit::Mute));
        hits.push((rect(sx - 2.0, my - 10.0, sw + 4.0, 20.0), Hit::Vol));
        { let p = part("volicon", "#dock .vol-low", "Speaker (mute)", rect(vx, my - 18.0, 36.0, 36.0), 8.0);
          let c = p.st.col(rgba(255, 255, 255, 1.0));
          gfx::svg(rt, SPEAKER, vx + 8.0, my - 10.0, 20.0, c);
          if self.song.get("muted").truthy() { gfx::svg_stroke(rt, MUTED_X, vx + 8.0, my - 10.0, 20.0, 2.2, c); } else { gfx::svg(rt, WAVES, vx + 8.0, my - 10.0, 20.0, c); }
          p.end(rt); }
        let p_vol = part("volume", "#dock .vol", "Volume slider", rect(sx - 2.0, my - 10.0, sw + 4.0, 20.0), 0.0);
        let track = { let t = crate::neditor::seen(rt, rect(sx, my, sw, 1.0)).0; (t.left, t.right - t.left) }; // (where it is seen: dragging it reads the screen)
        let v = self.vol_now();
        let thumb = sx + 5.5 + (sw - 11.0) * v;
        gfx::fill(rt, rect(sx, my - 1.5, sw, 3.0), 1.5, rgba(255, 255, 255, 0.19));
        gfx::fill(rt, rect(sx, my - 1.5, thumb - sx, 3.0), 1.5, p_vol.st.col(acc));
        gfx::circle(rt, thumb, my, 5.5, hex("#fcfcfc", 1.0));
        p_vol.end(rt);
        end(rt, sc_dock);
        track
    }
    // One game's poster in `r` (2:3): its cover, or (no cover) its icon on a soft blur of the icon's own colours, darker
    // towards the bottom (games.css .poster, .poster.icon).
    fn draw_poster(&self, rt: &ID2D1RenderTarget, g: &LibGame, r: D2D_RECT_F, acc: D2D1_COLOR_F) {
        gfx::fill(rt, r, 12.0, hex("#16161a", 1.0));
        if let Some(Some(b)) = self.game_bmps.get(&g.id) { gfx::draw_rounded(rt, b, r, 12.0); return; }
        gfx::linear(rt, r, 12.0, D2D1_COLOR_F { r: acc.r * 0.3 + 0.026, g: acc.g * 0.3 + 0.026, b: acc.b * 0.3 + 0.031, a: 1.0 }, hex("#101013", 1.0), 0.0);
        if let Some(Some(t)) = self.game_tints.get(&g.id) { gfx::draw_rounded(rt, t, r, 12.0); }
        gfx::linear(rt, r, 12.0, rgba(0, 0, 0, 0.0), rgba(0, 0, 0, 0.55), 0.3);
        if let Some(Some(ic)) = self.game_icons.get(&g.id) {
            let s = (r.right - r.left) * 0.44;
            gfx::draw(rt, ic, rect((r.left + r.right - s) / 2.0, (r.top + r.bottom - s) / 2.0, s, s), 1.0);
        }
    }
    // You came back to duskscape. (its screen uncovered, or Home picked): Shuffle favourites' next pick, if due (the hub says
    // when it changed, and every window looks again); Home's parts fly in (look switch "flyin")
    pub fn came_back(&mut self) {
        if std::mem::take(&mut self.queue_due) { self.queue_tries = 4; self.queue_at = Instant::now() + Duration::from_secs(8); self.peek_queue(0); }
        self.load_sound(); // (the output or microphone may have changed meanwhile: a headset plugged in, Windows' own settings)
        if !self.s.get("shuffle").str().is_empty() { std::thread::spawn(|| { net::send("/shuffle", true, ""); }); }
        if self.page == "games" { self.load_library(); } // (a game just played: its time, and "Jump back in")
    }
    // Spotify's queue read for the Up next line; covered, nobody sees that line: then once it is seen again (came_back)
    fn peek_queue(&mut self, wait_ms: u64) { if self.behind { self.queue_due = true; } else { net::ask(&self.proxy, ID, "queue", "/queue?peek".into(), false, wait_ms); } }
    // Spotify answered too late for the menu that was asked for: duskscape. is covered now, another menu is open, or the click is long ago
    fn menu_late(&self) -> bool { self.behind || self.menu.is_some() || self.menu_at.elapsed() > Duration::from_secs(8) }
    // For checking it against the web page without showing anything.
    pub fn snapshot(&mut self, file: &str) -> bool {
        if self.beta("flyin") && self.page == "home" { page_in(); } // (--anim-at: Home's parts mid-flight)
        if self.beta("flyinpages") && flies_in(&self.page) { pages_in(); }
        let k = self.window.scale_factor() as f32;
        let Some((bmp, rt)) = gfx::offscreen(self.size_px.0, self.size_px.1, k) else { return false };
        self.forget_pictures();
        if let Some(from) = self.from_page.take() { // (the page change, mid-flight: the page come from drawn first, then this one over it)
            let to = std::mem::replace(&mut self.page, from);
            self.draw_all(&rt, k); self.draw_all(&rt, k);
            self.page = to; self.prefs_dirty = true; self.fade.ask(0.18); // (one clean crossfade, nothing moving: a 20px rise and Home's parts settling in turn under a fading old page showed two pages out of line, a flash)
        }
        let t = Instant::now();
        let ok = self.draw_all(&rt, k);
        let cold = t.elapsed().as_secs_f32() * 1000.0;
        let t = Instant::now();
        let ok = ok && self.draw_all(&rt, k);
        self.snap_ms = (cold, t.elapsed().as_secs_f32() * 1000.0); // (the first frame makes every picture; the next only draws)
        for _ in 0..12 { self.draw_all(&rt, k); if self.again.is_none() { break; } } // (a small screen: drawn till Home has settled on its size, as it does live a frame or two later)
        ok && gfx::save_png(&bmp, file)
    }
    fn forget_pictures(&mut self) { self.wall.forget(); self.drop_pictures(); }
    fn drop_pictures(&mut self) { self.label.replace(None); self.gl.pics.replace(None); self.next_pic.2 = None; self.icons.clear(); self.hover_glows.clear(); self.cover = None; self.glow = None; self.cover_shadow = None; self.grain = None; self.media_cover = None; self.media_shadow = None;
        self.game_bmps.clear(); self.game_icons.clear(); self.game_tints.clear(); self.game_thumbs.clear(); self.thumb_glow = None; self.hero_blur = None; self.poster_shadows.clear(); self.dock_cover = None; self.dock_glow = None; self.dock_shadow = None; self.card_shadows.clear(); self.search.forget(); self.pages.forget(); self.sheet.forget(); self.setup.forget(); self.scan.forget(); self.hd.cover_bmps.clear(); self.cover_glow = None; self.editor.forget(); }
    // Always drawn when asked, covered or not: it is only asked while it is the one on screen (or about to be). (It used
    // to skip drawing while Direct2D said "covered"; its first frame is drawn while still under the page, so that flag
    // stuck and it never drew again: no hover, a frozen clock.)
    pub fn paint(&mut self) { let owed = std::mem::take(&mut self.owed) && crate::nwall::bar_sees(&self.s, false); if !owed && self.behind && !self.search.open && self.rt.as_ref().is_some_and(|t| t.0.resting()) { return; } self.paint_now(); } // (rested: nobody sees it, and it is drawn the moment it is uncovered)
    // main.rs also calls this just before taking the page's window away, so the native Home is fully drawn the moment it
    // is seen. Its size is read from the window itself, as it may have just been moved or resized.
    // Covered: its frame goes back (gfx.rs `rest`) and the rings' picture. With a full-screen game its icons and covers too: making those again takes up to 80 ms, a hitch each time any other window is moved off it
    pub fn rest(&mut self) { self.search.rest(); self.drop_unseen(); if let Some((t, _)) = self.rt.as_ref().filter(|_| self.behind && !self.search.open) { t.rest(); self.wall.rest(&self.s, false); if self.game && !self.editor.on { self.drop_pictures(); } } }
    // What only the Music page, or something pointed at a while ago, needs: made again in a few ms when it is shown (prepare). The Games page's covers stay: a screenful takes 15 to 50 ms, a hitch as it opens, and threads for it left more RAM behind than they saved
    fn drop_unseen(&mut self) {
        if self.page != "games" { self.thumb_glow = None; }
        if self.page != "media" { self.media_cover = None; }
        self.hover_glows.clear(); if self.hover != Some(Hit::Cover) { self.cover_glow = None; }
    }
    // Nothing on it moved for 10s: the frame kept for it goes until the next one is drawn (gfx.rs `rest_seen`)
    fn rest_still(&self) { if let Some((t, _)) = self.rt.as_ref().filter(|_| !self.behind && self.drawn_at.elapsed() > Duration::from_secs(10)) { t.rest_seen(); } }
    pub fn paint_now(&mut self) {
        let s = self.window.inner_size();
        if (s.width.max(1), s.height.max(1)) != self.size_px { self.size_px = (s.width.max(1), s.height.max(1)); self.rt = None; self.fade.reset(); }
        let k = self.window.scale_factor() as f32;
        if self.rt.as_ref().map_or(true, |r| r.1 != k) { self.rt = gfx::surface(self.hwnd, self.size_px.0, self.size_px.1, k).map(|t| (t, k)); self.forget_pictures(); ATLAS.with(|a| a.borrow_mut().clear()); }
        let Some((hrt, _)) = self.rt.clone() else { return };
        if hrt.wake() { self.fade.reset(); }
        let rt = hrt.rt();
        // (a gap since the last frame that no drawing of ours made, the graphics card or another program being busy: the animation goes on from where it was seen, not where the clock is. Only a real stall: a slow PC's every frame held would be slow motion)
        { let gap = self.drawn_at.elapsed(); if self.was_moving && gap > Duration::from_millis(100) { crate::anim::hold_since(crate::anim::HOME, self.drawn_at, gap - Duration::from_millis(30)); } }
        let (t0, moving) = (Instant::now(), crate::anim::active(crate::anim::HOME));
        if self.was_moving { crate::prof("home: time between frames while moving", self.drawn_at); } // (data\prof.on: a long gap is a visible stutter)
        VIZ.with(|v| v.borrow_mut().clear()); PEND.with(|p| p.borrow_mut().clear()); CLIP.with(|c| c.set(None)); // (a frame without the bars on screen leaves none to put back: paint_bars waits for the next full one)
        if !self.draw_all(&rt, k) { self.rt = None; self.fade.reset(); self.window.request_redraw(); crate::bar_log("main screen: graphics surface lost, made again"); } // the graphics card was reset: a new surface next time
        crate::prof(if !moving { "home: one frame at rest" } else { match self.page.as_str() { "home" => "home: moving, Home", "media" => "home: moving, Music", "games" => "home: moving, Games", "system" => "home: moving, System", _ => "home: moving, Settings/Tweaks" } }, t0); // (which page's frames are slow)
        { let (took, f) = (t0.elapsed(), crate::anim::frame()); if took > Duration::from_millis(40) && crate::anim::active(crate::anim::HOME) { crate::anim::hold(crate::anim::HOME, took - f); } } // (a really slow frame, a page laying out or a cover read: the animation waits, not skips. Not "two refreshes": at 270 Hz that is 7ms, and every slightly heavy frame stretched the animation out, slow and hitchy)
        self.drawn_at = Instant::now(); self.was_moving = moving || crate::anim::active(crate::anim::HOME); // (moving: one more frame, so a stall longer than the rest of the animation never leaves the page half way)
    }
    // nobody has touched it for a moment: time for housekeeping that the next page change would feel
    pub fn settled(&self) -> bool { self.active_at.elapsed() > Duration::from_secs(5) }

    // ---- the mouse and keys ----
    // for the snapshot check: draw as if app tile n were under the mouse (its glow fully faded in)
    pub fn force_hover(&mut self, n: usize) { self.hover = Some(if n == 999 { Hit::Cover } else if n >= 900 { Hit::Page(n - 900) } else { Hit::App(n) }); } // (999: the album cover; 900 + n: page dot n)
    // (how big Home is drawn on a small screen: 3/4 at the smallest, but below that, when even the smaller clock and no cover are too tall, down to 3/5)
    fn fit_zoom(&self) -> f32 { if self.fit_z < 0.5 { self.fit_z * 1.5 } else { self.fit_z.max(0.75) } }
    pub fn scroll_to(&mut self, y: f32) { self.hd.page = self.page.clone(); self.hd.to = y; self.hd.at = y; } // (the snapshot check: --home-scroll N)

    // ---- timers: the clock, the song moving on, the PC readout every 3s, the message fading ----
    // look switch "rest": a minute without the mouse or a key on Home and it rests (crossfades to the clock, the song and
    // its cover: draw_rest); any of them brings Home back, its parts flying in if "Fly in on Home" is on
    pub(crate) fn rest_check(&mut self) {
        let rest = self.beta("rest") && self.page == "home" && !self.search.open && !self.editor.on && self.sheet.open.is_none() && !self.scan.open && !self.setup.open && !self.tour.open() && self.menu.is_none() && !self.wg.typing && !(self.sings() && self.song.get("playing").truthy()) && self.active_at.elapsed() >= REST_AFTER;
        if rest != self.resting { self.resting = rest; self.fade.ask(if rest { 0.9 } else { 0.25 }); if !rest && self.beta("flyin") { page_in(); } self.window.request_redraw(); }
    }
    // duskscape. is closing: what was typed in Quick notes in the last moment is saved first (never over notes that were not read yet)
    pub fn keep_notes(&self) { if self.notes.loaded && self.notes.save_at.is_some() { net::send_last("/notes", &self.notes.field.value); } }
    pub fn tick(&mut self) {
        let now = Instant::now();
        self.send_prefs(); self.rest_still();
        self.widgets_ask(); // (the weather again every 15 minutes, as the page did)
        if self.again.is_some() && !self.behind { self.window.request_redraw(); }
        if self.next_late.1.is_some_and(|t| Instant::now() >= t) { self.next_late.1 = None; if let Some((t, a)) = self.queue_list.first().cloned() { self.ask(&format!("qnext:{}", self.next_pic.0), crate::npop::cover_path(&t, &a)); } }
        if !self.behind && std::mem::take(&mut self.more_pics) { self.window.request_redraw(); } // (more game covers to make)
        let a = self.sheet.tick(self.behind || self.game); self.run_search(a);
        let a = self.scan.tick(); self.run_search(a);
        if self.sys_sure.as_ref().is_some_and(|s| s.2.elapsed().as_secs_f32() > 3.0) { self.sys_sure = None; self.window.request_redraw(); } // (not clicked again in time)
        if self.search.tick() { self.window.request_redraw(); } // (...nor the search's power button)
        if self.pages.tick() { self.window.request_redraw(); } // (...nor a button on Settings or Tweaks)
        if let Some(a) = self.editor.nudge_due(&self.s) { self.run_search(vec![a]); }
        // The Up next line with a Spotify song known and nothing to show: ask again, less and less often (3s, 6s, 12s .. a
        // minute). duskscape. starts before Spotify, Spotify needs a while before its window can be read, its Queue panel may
        // be shut, and a list from a while ago may not hold this song yet: each used to leave the line empty until a click.
        if !self.behind && self.queue_next.is_empty() && now >= self.queue_at && self.has("queue") && self.queue_style() == "line" && self.spotify_song() {
            self.queue_at = now + Duration::from_secs((3u64 << self.queue_miss.min(5)).min(60)); self.queue_miss += 1;
            self.ask("queue", "/queue?peek".into());
        }
        if self.wants_stats() && now >= self.next_stats { self.next_stats = now + Duration::from_secs(3); self.ask("stats", "/stats".into()); }
        if self.page == "system" && self.has("kill") && !self.behind && !self.game && now >= self.next_procs && !matches!(self.sys_sure, Some((Hit::SysEnd(_), _, _))) { self.next_procs = now + Duration::from_secs(5); self.ask("procs", "/procs".into()); } // (not while an End is half-confirmed)
        if self.notes.save_at.is_some_and(|t| now >= t) { // Quick notes saved by itself (extras.js: 0.6s after the last key)
            if self.notes.loaded { self.notes.save_at = None; let (body, proxy) = (self.notes.field.value.clone(), self.proxy.clone()); std::thread::spawn(move || { let ok = net::send("/notes", true, &body).is_some(); let _ = proxy.send_event(Msg::Net(ID, "notes:saved".into(), vec![1; ok as usize])); }); }
            else { self.notes.save_at = Some(now + Duration::from_millis(600)); } // (never over notes that were not read yet: once they are)
        }
        if !self.behind && self.page == "games" && self.find_on && self.find.blink() != self.caret_on { self.caret_on = !self.caret_on; self.window.request_redraw(); } // (the Games search's caret blinks; not while covered, nor the ones below: each blink drew all of Home under a game, and kept a video background running)
        if !self.behind && matches!(self.page.as_str(), "custom" | "tweaks") && self.pages.typing() && self.pages.blink() != self.caret_on { self.caret_on = !self.caret_on; self.window.request_redraw(); } // (...and Settings' and Tweaks')
        if !self.behind && self.page == "system" && self.notes.focus && self.notes.field.blink() != self.caret_on { self.caret_on = !self.caret_on; self.window.request_redraw(); } // (its caret blinks)
        self.hd.to = self.hd.to.min(self.hd.max);
        if self.page_at.elapsed().mul_f32(crate::anim::speed()) < Duration::from_millis(220) && self.beta("dotnames") { self.window.request_redraw(); } // (the page's dot growing into its name)
        // something is gliding (anim.rs): a frame per screen refresh until it settles, none while covered
        if !self.behind && (self.was_moving || crate::anim::active(crate::anim::HOME)) && self.drawn_at.elapsed() * 4 >= crate::anim::frame() { self.window.request_redraw(); } // (a quarter frame: the refresh paces it, main.rs's DwmFlush; a full one skipped every other refresh, and half still did whenever the flush came back early: frames 4, 8, 17ms apart at 240 Hz, a judder)
        if self.behind { self.fade.reset(); } // (covered: the kept frame is let go)
        crate::nwall::set_playing(self.song.get("playing").truthy()); crate::nwall::set_game(self.game);
        if self.wall.lost() { self.owed = true; if self.rt.as_ref().is_some_and(|t| !gfx::ours(&t.0.rt())) { self.rt = None; self.fade.reset(); } self.window.request_redraw(); } // (covered too: the taskbar stayed plain until you came back)
        if (self.wall.tick(&self.s, false, &self.proxy, ID, self.hwnd) || self.wall.late(&self.s)) && !self.behind { self.window.request_redraw(); }
        if self.resting && self.page == "home" { self.editor.decor.next = None; } // (resting: the things you added are not shown, so a GIF among them asks for no frames)
        if !self.behind && self.editor.decor.next.is_some_and(|t| Instant::now() >= t) { self.editor.decor.next = None; self.window.request_redraw(); } // (an Edit look GIF's next frame) // (the background: a new slide, or its next frame while it moves; not while covered)
        let m = local_time().minute;
        if m != self.drawn_minute && !self.behind { self.drawn_minute = m; self.window.request_redraw(); } // (covered: nobody sees the clock, and a video background would start its reader for each of these)
        // the song's time and bar: drawn again when the bar's end moves a screen pixel (it was once a second: the bar jumped), not while covered
        self.rest_check(); self.lyrics_tick();
        crate::npieces::song_in(&self.song);
        if self.song.get("playing").truthy() && !self.behind && !self.resting && (self.page == "media" || !self.off("music") || self.sings()) { let sec = ((self.song.get("pos").num() + self.song_at.elapsed().as_secs_f64()) * self.bar_steps()) as u64; if sec != self.drawn_sec { self.drawn_sec = sec; if !self.wall.flows(&self.s) { self.window.request_redraw(); } } } // (it set drawn_at too, before any drawing: the animation's next frame was held back once a second)
        if self.spins() && self.drawn_at.elapsed() >= self.spin_gap() { if !self.paint_bars() { self.window.request_redraw(); } } // (the visualizer: only its own box when it can, paint_bars) (vinyl: the record's next turn, every screen refresh: at 30 a second it looked jittery)
        else if !self.spins() && !crate::nwall::hears() { crate::media::tap_stop(); } // (the sound bars' copy of the speakers' sound: closed whenever they are not moving on screen)
        let caret = !self.behind && (self.search.open || self.todo_typing());
        if caret && (self.caret_at.elapsed().as_millis() / 530 % 2 == 0) != self.caret_on { self.caret_on = !self.caret_on; self.window.request_redraw(); }
        if !self.behind && self.search.open && self.search.blink() != self.search.caret_on { self.window.request_redraw(); } // (the search box's cursor)
        if crate::nwall::failed() { self.toast = Some(("Couldn't play that video".into(), Instant::now())); self.window.request_redraw(); } // (nwall.rs: it is not tried again until another file is chosen)
        if self.toast.as_ref().is_some_and(|t| t.1.elapsed().as_secs_f32() > self.toast_life() + 0.1) { self.toast = None; self.undo = None; self.window.request_redraw(); }
        // the "Opening …" message fades in and out: a frame every 16ms while it does (a redraw asked for while drawing
        // got lost, so animations are driven from here, by the timer)
        else if self.toast_moves() { self.window.request_redraw(); }
    }
    // the message at the bottom says something was just hidden, and Home is in front of the person: a click on it brings that back (any other message since: no more)
    fn can_undo(&self) -> bool { self.page == "home" && !self.editor.on && matches!((&self.toast, &self.undo), (Some(t), Some(u)) if t.1 == u.0) }
    fn toast_life(&self) -> f32 { if self.can_undo() { 6.0 } else if self.toast.as_ref().is_some_and(|t| t.0.len() > 80) { 12.0 } else { 1.8 } } // (seconds; time to read it and get there)
    fn toast_moves(&self) -> bool { self.toast.as_ref().is_some_and(|t| { let age = t.1.elapsed().as_secs_f32(); age < 1.0 || age > self.toast_life() - 0.3 }) } // (standing still in between: no frames for it)
    // the readout is asked for only where it is drawn: the corner extra, the System page, a System closer look (and never while covered)
    // ...or a piece you placed, here or on another monitor (that one also while this window is covered or a game fills it, as long as its own can be seen)
    fn wants_stats(&self) -> bool { crate::npieces::share(|s| s.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(10))) || !self.behind && !self.game && (self.editor.decor.has(&self.s, self.view(), "stat") || self.page == "system" || self.sheet.open.is_some() || self.has("stats") || (self.page == "home" && self.widget_list().iter().any(|w| w == "stats"))) }
    // redraws a second while playing: one per screen pixel the bar's end moves (whole per second, so the time shown still changes on the second); once with Animations off
    fn bar_steps(&self) -> f64 { let (dur, px) = (self.song.get("dur").num(), SEEK_W.with(|w| w.get()) as f64 * self.window.scale_factor()); if crate::anim::on() && dur > 0.0 && px > 0.0 { (px / dur).ceil().clamp(1.0, 60.0) } else { 1.0 } }
    // look switch "vinyl": the record turns slowly (once in 15s: 6s was "way too fast", 30s "a lil too slow") while a song plays where a big cover is shown, and stands still when paused.
    // Its angle moves on by the time since the frame before (at most 0.1s): taken from the song's position it jumped each time Windows sent a new one
    // another song's crossfade. Not over the music rings: the frame before has the old rings in it, standing still over the moving ones
    fn song_fade(&mut self, secs: f32) { if !crate::nrings::flows(&self.s, false) { self.fade.ask(secs); } }
    // the sound bars show: switched on, and no music rings (those take their place, coming from where the bars were: never two visualizers at once)
    fn dots(&self) -> bool { self.beta("visualizer") && !crate::nrings::on(&self.s, false) }
    // the big cover left out while the music rings are on (look switch "nocover"): only the rings come from its place
    pub(super) fn no_cover(&self) -> bool { (self.beta("nocover") || self.bar_vinyl()) && crate::nrings::on(&self.s, false) }
    // the circle of bars at the cover's place with a record filling it, the cover its label (look switch "barsvinyl")
    pub(super) fn bar_vinyl(&self) -> bool { self.beta("barsvinyl") && !self.beta("barsmid") && crate::nrings::on(&self.s, false) && crate::nrings::circle(&self.s) }
    // ...drawn into the middle of the cover's place r
    fn mid_vinyl(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, none: bool, k: f32, acc: D2D1_COLOR_F) {
        if !self.bar_vinyl() { return; }
        let g = (r.right - r.left) * 0.095; // (the bars start at 0.42 of the cover's side, `rings_at`: the record ends just inside)
        gfx::vinyl(rt, if none { None } else { self.label(rt, (r.right - r.left) * 0.72, k) }.as_ref(), rect(r.left + g, r.top + g, r.right - r.left - 2.0 * g, r.bottom - r.top - 2.0 * g), self.spin(), if gfx::neon() { acc } else { hex("#ffffff1f", 1.0) });
    }
    // where the music rings come from: the middle of the cover's (or sound bars') place, in this window's own sizes. The background is drawn before that place is known: a new one shows from the next frame
    // how tall the background is drawn: down to the end of the monitor when the taskbar carries it on (nwall.rs), else this window
    pub fn shows_video(&self, slot: usize) -> bool { !self.wall.hidden && crate::nwall::shows(&self.s, false, slot) } // (not under the Music page's cover: another monitor may keep the same video going)
    fn wall_h(&self, k: f32, h: f32) -> f32 { if crate::nwall::bar_sees(&self.s, false) { crate::to_screen_end(self.hwnd, k, h) } else { h } }
    pub(super) fn rings_at(&mut self, x: f32, y: f32, side: f32, w: f32, h: f32, ride: bool) { self.wall.rings.ride = ride; // (ride: the place is flying in, nrings.rs; side: the cover's; the circle of bars goes round its corners, close round the record, or, with no cover, smaller, so the longest bars stay about in its place)
        let (round, long) = if self.no_cover() { (0.42, 0.42) } else if self.beta("vinyl") { (0.53, 0.4) } else { (0.69, 0.3) };
        let [l, t, r] = self.pads; let (x, y, w) = (x + l, y + t, w + l + r);
        let h = self.wall_h(self.window.scale_factor() as f32, h + t); let at = Some([x / w, y / h, round * side / h, long * side / h]); if self.wall.rings.at != at { self.wall.rings.at = at; if crate::nrings::on(&self.s, false) { self.window.request_redraw(); } } }
    // the album cover is here: the edge light sends a bar of light round it (nink.rs)
    pub(super) fn light_at(&mut self, r: D2D_RECT_F, rad: f32, w: f32, h: f32) { let [pl, pt, pr] = self.pads; let (w, h) = (w + pl + pr, self.wall_h(self.window.scale_factor() as f32, h + pt)); self.wall.ink.at = Some([((r.left + r.right) / 2.0 + pl) / w, ((r.top + r.bottom) / 2.0 + pt) / h, (r.right - r.left) / h, rad / h]); }
    // the Music page's cover: 400, or in layout Focus as big as Home's there
    pub(super) fn media_side(&self, w: f32, h: f32) -> f32 { if self.focus() { ((h - self.bottom_pad) * 0.66).min(w - 112.0 - 56.0 - 440.0).clamp(400.0, 900.0).floor() } else { 400.0 } }
    pub(crate) fn spins(&self) -> bool { crate::anim::on() && self.song.get("playing").truthy() && !self.behind && !self.resting && ((self.beta("vinyl") && !self.no_cover() || self.bar_vinyl() || self.dots()) && (self.page == "media" || self.page == "home" && !self.off("music") && !self.edge_home() && !self.sings()) || self.viz_here()) } // (Focus and karaoke draw no record or bars)
    // a visualizer you placed yourself (Edit look) is on this page
    fn viz_here(&self) -> bool { self.editor.decor.has(&self.s, self.view(), "viz") }
    // only the dots move, not the record: the visualizers' boxes are all there is to draw
    fn boxes(&self) -> bool { self.dots() || self.viz_here() && !self.beta("vinyl") && !self.bar_vinyl() }
    // the page the things you added are drawn for: this one, or in Edit look the other monitors' ("mon")
    fn view(&self) -> &str { if self.editor.on && self.editor.other { "mon" } else { &self.page } }
    // the to-do's add box has the keys, and is on screen
    fn todo_typing(&self) -> bool { self.wg.typing && (self.page == "home" && self.widget_list().iter().any(|w| w == "todo") || self.editor.decor.has(&self.s, &self.page, "todo")) }
    // drawn every screen refresh by its own clock, not anim.rs: the vinyl, a toast, the page dot growing (main.rs keeps the fine timer on for them)
    // the screen refreshes each of its frames lasts: nearest 120 a second for the sound bars (only their box is drawn), 60 for the vinyl (every refresh on a fast screen, ~270 a second, kept duskscape. drawing flat out as if it were a game: a lot of CPU, and the screen could go black for a second on switching to another program)
    fn spin_refreshes(&self) -> u32 { crate::anim::refreshes(if self.boxes() { crate::nwall::ring_fps() } else { 60.0 }) }
    fn spin_gap(&self) -> Duration { crate::anim::paced(self.spin_refreshes()) }
    // how many refreshes the event loop waits for before the next one; 0: nothing turns, or the window is not drawing (hidden)
    pub fn pace(&self) -> u32 { if self.spins() && self.drawn_at.elapsed() < Duration::from_millis(250) { self.spin_refreshes() } else { 0 } }
    // A visualizer frame that draws only its own box: what lay under the bars (kept by the last full frame, bars()) put back, the bars drawn over it.
    // Only while nothing else on Home moves or sits on top; else false, and the whole screen is drawn as before. (~0.1ms, not ~2ms: under 1% at every refresh)
    fn paint_bars(&mut self) -> bool {
        let quiet = self.boxes() && !self.was_moving && !crate::anim::active(crate::anim::HOME) && self.toast.is_none() && self.menu.is_none() && !self.search.open && !self.editor.on && self.sheet.open.is_none() && !self.scan.open && !self.setup.open && !self.wall.redraws(&self.s) && !self.words_move();
        let (Some((hrt, _)), true) = (self.rt.clone(), quiet) else { return false };
        let boxes = VIZ.with(|v| v.borrow().clone());
        if boxes.is_empty() || hrt.resting() || gfx::away(&hrt.rt()) { return false; } // (rested: the next frame is a whole one)
        let (rt, _p) = (hrt.rt(), crate::Prof("home: visualizer box only", Instant::now()));
        unsafe { rt.BeginDraw(); }
        for (v, under, d) in &boxes {
            unsafe { rt.SetTransform(&gfx::Matrix3x2::identity()); rt.PushAxisAlignedClip(d, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); }
            gfx::draw(&rt, under, *d, 1.0);
            unsafe { rt.SetTransform(&v.m); }
            dots_draw(&rt, v, self.spins());
            unsafe { rt.PopAxisAlignedClip(); rt.SetTransform(&gfx::Matrix3x2::identity()); }
        }
        let t1 = Instant::now(); let ok = gfx::end(&rt); crate::prof("home: visualizer box, shown", t1);
        if !ok { self.rt = None; self.fade.reset(); VIZ.with(|v| v.borrow_mut().clear()); return false; }
        self.drawn_at = Instant::now(); true
    }
    pub(crate) fn ticking(&self) -> bool { self.spins() || self.toast_moves() || self.page_at.elapsed().mul_f32(crate::anim::speed()) < Duration::from_millis(220) && self.beta("dotnames") }
    // The bars a full frame noted (bars()), drawn last, over the grain and under the crossfade: no clip is pushed by then, so what lies under their box
    // (whole screen pixels, inside the page's clip) is kept first for paint_bars. A turned transform or an empty box: drawn as usual, nothing kept.
    fn bars_late(&self, rt: &ID2D1RenderTarget) {
        let (todo, mut all) = (PEND.with(|p| std::mem::take(&mut *p.borrow_mut())), true);
        for v in &todo { let Viz { m, r, clip, .. } = *v; unsafe {
            let (k, mut was) = (gfx::scale_of(rt), gfx::Matrix3x2::identity()); rt.GetTransform(&mut was); rt.SetTransform(&gfx::Matrix3x2::identity());
            let c = clip.unwrap_or(rect(0.0, 0.0, 1e6, 1e6));
            let (l, t) = ((r.left * m.M11 + m.M31).max(c.left).max(0.0), (r.top * m.M22 + m.M32).max(c.top).max(0.0));
            let (rr, b) = ((r.right * m.M11 + m.M31).min(c.right), (r.bottom * m.M22 + m.M32).min(c.bottom));
            let src = windows::Win32::Graphics::Direct2D::Common::D2D_RECT_U { left: (l * k).floor() as u32, top: (t * k).floor() as u32, right: (rr * k).ceil().max(0.0) as u32, bottom: (b * k).ceil().max(0.0) as u32 };
            let size = windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U { width: src.right.saturating_sub(src.left), height: src.bottom.saturating_sub(src.top) };
            if size.width > 0 && size.height > 0 {
                let d = rect(src.left as f32 / k, src.top as f32 / k, size.width as f32 / k, size.height as f32 / k);
                let props = windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES { pixelFormat: rt.GetPixelFormat(), dpiX: 96.0 * k, dpiY: 96.0 * k };
                let kept = if m.M12 != 0.0 || m.M21 != 0.0 { None } else { rt.CreateBitmap(size, None, 0, &props).ok().filter(|bm| rt.Flush(None, None).is_ok() && bm.CopyFromRenderTarget(None, rt, Some(&src)).is_ok()) };
                match kept { Some(bm) => VIZ.with(|k| k.borrow_mut().push((*v, bm, d))), None => all = false }
                rt.PushAxisAlignedClip(&d, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED); rt.SetTransform(&m);
                dots_draw(rt, v, self.spins());
                rt.SetTransform(&gfx::Matrix3x2::identity()); rt.PopAxisAlignedClip();
            }
            rt.SetTransform(&was);
        } }
        if !all { VIZ.with(|k| k.borrow_mut().clear()); } // (one that could not be kept: the whole screen is drawn each time)
    }
    // look switch "visualizer": a frequency analyser where the cover was, as music players draw one. Each column is one pitch band (media::spectrum: bass at the
    // left, highs at the right); a band jumps up at once when it gets louder and falls back at a steady speed (as the bars of Winamp's), so a beat
    // reads as a burst and nothing flickers. Asked for and redrawn only while spins() (a song playing, the cover's place on screen, Animations not Off); else they lie low.
    // Each column is a stack of small square dots, mirrored round the middle row. Look switch "barsbare": no dark box; each dot gets a tiny glow instead.
    fn bars(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F, rad: f32, acc: D2D1_COLOR_F) {
        if !self.dots() { return; } // (the music rings are on: they come from here instead)
        // (only noted here and drawn at the frame's end, bars_late: no clip is pushed by then, and what lies under the box can be kept for paint_bars)
        if self.resting && self.page == "home" { return; } // (resting: Home's page is hidden)
        let mut m = gfx::Matrix3x2::identity(); unsafe { rt.GetTransform(&mut m); }
        PEND.with(|p| p.borrow_mut().push(Viz { m, r, rad, acc, clip: CLIP.with(|c| c.get()), bare: self.beta("barsbare"), o: 1.0 }));
    }
    // the vinyl's label: the cover decoded at the label's own size, kept per song and size (the big cover shrunk to it every frame, turned, shimmered)
    fn label(&self, rt: &ID2D1RenderTarget, d: f32, k: f32) -> Option<ID2D1Bitmap> {
        if self.cover_raw.is_empty() { return None; }
        let n = (d * k).round().max(1.0) as u32;
        if let Some((v, m, b)) = &*self.label.borrow() { if *v == self.cover_v && *m == n { return Some(b.clone()); } }
        let b = gfx::decode_cover(&self.cover_raw, n, n).and_then(|p| gfx::bitmap(rt, &p, k))?;
        *self.label.borrow_mut() = Some((self.cover_v.clone(), n, b.clone())); Some(b)
    }
    fn spin(&self) -> f32 { let (a, t) = self.spun.get(); let a = if self.spins() { (a + t.elapsed().as_secs_f32().min(0.1) * 24.0) % 360.0 } else { a }; self.spun.set((a, Instant::now())); a }
    pub fn next_wake(&self) -> Instant {
        // (playing: wake at the bar's next pixel)
        let soon = Instant::now() + Duration::from_secs(60);
        let soon = if self.beta("rest") && !self.resting && self.page == "home" && self.active_at.elapsed() < REST_AFTER { soon.min(self.active_at + REST_AFTER) } else { soon }; // (when Home should rest)
        let soon = if self.song.get("playing").truthy() && !self.behind && !self.resting { let n = self.bar_steps(); let p = (self.song.get("pos").num() + self.song_at.elapsed().as_secs_f64()) * n; soon.min(Instant::now() + Duration::from_secs_f64(((1.0 - p.fract()) / n).max(0.005))) } else { soon.min(Instant::now() + Duration::from_secs(1)) }; // (playing: the bar's next pixel)
        let soon = if self.ticking() { soon.min(if self.drawn_at.elapsed() > Duration::from_millis(250) { Instant::now() + Duration::from_millis(250) } else { self.drawn_at + crate::anim::frame().max(if self.spins() { self.spin_gap() } else { Duration::ZERO }) }) } else { soon }; // (not drawing at all, hidden or minimised: a look 4 times a second; the frame after a long-gone last one was always "now", and the loop spun flat out) // (vinyl, toast, page dot: a frame per screen refresh; they were 16ms on the 15.6ms timer, so about 30 a second)
        let soon = match &self.toast { Some(t) if !self.ticking() => soon.min(t.1 + Duration::from_secs_f32(self.toast_life() - 0.3)), _ => soon }; // (a message standing still: up again when it starts to fade)
        let caret = !self.behind && (self.search.open || self.todo_typing());
        let soon = match self.editor.decor.next { Some(t) if !self.behind => soon.min(t), _ => soon }; // (a GIF you added in Edit look: its next frame)
        let soon = if caret { let ms = self.caret_at.elapsed().as_millis() as u64; soon.min(Instant::now() + Duration::from_millis(530 - ms % 530)) } else { soon };
        let soon = if !self.behind && self.page == "games" && self.find_on { soon.min(Instant::now() + Duration::from_millis(530 - self.find.typed_at.elapsed().as_millis() as u64 % 530)) } else { soon };
        let soon = if !self.behind && self.page == "system" && self.notes.focus { soon.min(Instant::now() + Duration::from_millis(530 - self.notes.field.typed_at.elapsed().as_millis() as u64 % 530)) } else { soon };
        let soon = self.notes.save_at.map_or(soon, |t| soon.min(t)); let soon = if self.more_pics && !self.behind { soon.min(Instant::now() + crate::anim::frame()) } else { soon };

        let soon = self.lyrics_wake().map_or(soon, |t| soon.min(t));
        if !self.wants_stats() { soon } else { soon.min(self.next_stats) } // (where no readout is asked for, its time stays in the past: waking for it spun the whole loop without a pause)
    }
}
// A song's progress: a rounded bar `h` high, the part played in the accent
thread_local! { static SEEK_W: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) }; } // the song bar's width last drawn: how often a playing song redraws (bar_steps)
fn seek_bar(rt: &ID2D1RenderTarget, x: f32, cy: f32, w: f32, h: f32, part: f32, acc: D2D1_COLOR_F) {
    SEEK_W.with(|c| c.set(w));
    let part = part.clamp(0.0, 1.0);
    if gfx::neon() { return crate::neon::seek(rt, x, cy, w, part, acc, gfx::second_now()); } // (Style "Neon": a zigzag with a dart at its tip)
    meter_bar(rt, x, cy, w, h, part, acc);
}
// a plain bar filled as far as `part` (0..1): a song's progress, how full a disk is
fn meter_bar(rt: &ID2D1RenderTarget, x: f32, cy: f32, w: f32, h: f32, part: f32, acc: D2D1_COLOR_F) {
    let part = part.clamp(0.0, 1.0);
    gfx::fill(rt, rect(x, cy - h / 2.0, w, h), h / 2.0, hex("#ffffff2e", 1.0));
    if part > 0.0 { gfx::fill(rt, rect(x, cy - h / 2.0, w * part, h), h / 2.0, acc); }
}
// How far the wheel turned, 100 a notch: tao gives lines, and how many a notch is is the person's own mouse setting (3 unless changed)
pub(crate) fn notches(d: &tao::event::MouseScrollDelta) -> f32 {
    #[link(name = "user32")] extern "system" { fn SystemParametersInfoW(action: u32, n: u32, out: *mut i32, flags: u32) -> i32; }
    match d {
        tao::event::MouseScrollDelta::LineDelta(_, y) => { let mut l = 3i32; unsafe { SystemParametersInfoW(0x0068, 0, &mut l, 0) }; y * 100.0 / if l < 1 { 3.0 } else { l as f32 } } // SPI_GETWHEELSCROLLLINES (-1: a page at a time, which tao counts as 3)
        tao::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 * 100.0 / 3.0, _ => 0.0 }
}
// The wheel over a list that moves by whole rows: how many rows, 100px each; what is left over waits in `left` (a touchpad sends many small steps), until the wheel turns the other way
pub(crate) fn wheel_rows(left: &mut f32, d: f32) -> f32 {
    if *left * d < 0.0 { *left = 0.0; }
    *left += d;
    let rows = (*left / 100.0).trunc();
    *left -= rows * 100.0;
    rows
}
// the text on the clipboard (Ctrl+V into the search box)
pub fn clipboard_text() -> Option<String> {
    #[link(name = "user32")] extern "system" { fn CloseClipboard() -> i32; fn GetClipboardOwner() -> isize; fn GetClipboardData(f: u32) -> isize; }
    #[link(name = "kernel32")] extern "system" { fn GlobalLock(h: isize) -> *const u16; fn GlobalUnlock(h: isize) -> i32; fn GlobalSize(h: isize) -> usize; }
    unsafe {
        if !crate::nclip::open_clipboard() { return None; }
        let owner = GetClipboardOwner(); // (it may hand the text over only now: one that hangs would freeze duskscape. too)
        let h = if owner == 0 || crate::answers(owner) { GetClipboardData(13) } else { 0 }; // unicode text
        let mut out = None;
        if h != 0 { let p = GlobalLock(h); if !p.is_null() { let (mut n, cap) = (0, (GlobalSize(h) / 2).min(100_000)); while n < cap && *p.add(n) != 0 { n += 1; } out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))); GlobalUnlock(h); } }
        CloseClipboard();
        out
    }
}
// a copy of an object with one field set

// ---- the time, as the page writes it (toLocaleTimeString / toLocaleDateString in English) ----
#[repr(C)] #[derive(Default)]
pub struct SystemTime { pub year: u16, pub month: u16, pub weekday: u16, pub day: u16, pub hour: u16, pub minute: u16, second: u16, ms: u16 }
#[link(name = "kernel32")] extern "system" { fn GetLocalTime(t: *mut SystemTime); }
// Test pictures that compare (DUSKSCAPE_FROZEN, main.rs): a fixed time, Tuesday 15 December 2026, 10:42
pub static FROZEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// settings saves: how many are still out, and the turn each takes so they reach the hub in order (Action::Send)
static SETS_OUT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static SETS_NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static SETS_DONE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
// One visualizer to draw: where (its transform and box), its colour, the dots alone or on a dark box, how solid, and the page's clip then
#[derive(Clone, Copy)]
pub(crate) struct Viz { pub m: gfx::Matrix3x2, pub r: D2D_RECT_F, pub rad: f32, pub acc: D2D1_COLOR_F, pub clip: Option<D2D_RECT_F>, pub bare: bool, pub o: f32 }
// ...drawn now, where the surface's transform is; run: a song plays (else the dots lie low)
pub(crate) fn dots_draw(rt: &ID2D1RenderTarget, v: &Viz, run: bool) {
    let (r, rad, acc, bare) = (v.r, v.rad, v.acc, v.bare);
    const N: usize = 64; // bands
    thread_local! { static SHOWN: std::cell::RefCell<([f32; N], Option<Instant>)> = const { std::cell::RefCell::new(([0.0; N], None)) }; }
    let lv: [f32; N] = SHOWN.with(|s| { let mut s = s.borrow_mut(); let (shown, at) = &mut *s;
        let fall = at.map_or(0.0, |t| t.elapsed().as_secs_f32().min(0.1) * 1.6); *at = Some(Instant::now()); // (a full-height band falls back in about 0.6s)
        let now = if run { let _p = crate::Prof("home: visualizer sound read", Instant::now()); crate::media::spectrum(N) } else { Vec::new() };
        for i in 0..N { let v = now.get(i).copied().unwrap_or(0.0); shown[i] = if run { v.max(shown[i] - fall) } else { 0.0 }; } // (paused: flat at once; no more frames come to let them fall)
        *shown });
    let lv = if std::env::var_os("DUSKSCAPE_BARS_SAMPLE").is_some() { std::array::from_fn(|i| { let t = i as f32 / N as f32; ((0.95 - 0.55 * t) * (0.7 + 0.3 * (t * 23.0).sin() * (t * 7.0).cos()) + 0.25 * (-(t - 0.45) * (t - 0.45) * 60.0).exp()).clamp(0.0, 1.0) }) } else { lv }; // (snapshots: a made-up spectrum, as a paused song shows none)
            if !bare { gfx::fill(rt, r, rad, hex("#1c1c21", 1.0)); }
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let step = w * 0.9 / N as f32; let dot = (step * 0.62).max(1.0); let x0 = r.left + w * 0.05 + (step - dot) / 2.0; let mid = r.top + h / 2.0;
    let most = ((h * 0.8 / step) as i32 / 2).max(1); // dots above (and below) the middle row at full loudness
    // Every column height drawn once into one picture (kept while the colour and size stay), each frame stamping 64 of them: drawn dot by dot,
    // thousands of little squares a frame cost ~2.4ms, at every screen refresh 2% of the CPU
    let e = if bare { (dot * 0.26).max(0.5) } else { 0.0 }; // (the glow's reach round a dot)
    let (cw, ch) = (dot + 2.0 * e, 2.0 * most as f32 * step + dot + 2.0 * e); let slot = cw.ceil() + 2.0;
    let key = (rt.as_raw() as usize, [acc.r, acc.g, acc.b, acc.a, w, h, gfx::scale_of(rt)].map(f32::to_bits), bare);
    let atlas = ATLAS.with(|a| { let mut a = a.borrow_mut(); if let Some((_, b)) = a.iter().find(|(k, _)| *k == key) { return Some(b.clone()); } let b = bars_atlas(rt, acc, bare, dot, step, most, e, slot, ch)?; if a.len() >= 6 { a.remove(0); } a.push((key, b.clone())); Some(b) }); // (one for each visualizer on screen: yours can be more than one)
    let Some(atlas) = atlas else { return };
    for i in 0..N {
        let n = (lv[i] * most as f32).round() as i32; // (silent: the middle row alone)
        let x = x0 + i as f32 * step;
        unsafe { rt.DrawBitmap(&atlas, Some(&rect(x - e, mid - ch / 2.0, cw, ch)), v.o, windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&rect(n as f32 * slot + 1.0, 0.0, cw, ch))); }
    }
}
// the visualizer's columns, one of each height (0 ..= most dots above and below the middle row), side by side `slot` apart, for bars() to stamp
#[allow(clippy::too_many_arguments)]
fn bars_atlas(rt: &ID2D1RenderTarget, acc: D2D1_COLOR_F, bare: bool, dot: f32, step: f32, most: i32, e: f32, slot: f32, ch: f32) -> Option<ID2D1Bitmap> {
    let at = unsafe { rt.CreateCompatibleRenderTarget(Some(&windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F { width: slot * (most + 1) as f32, height: ch }), None, None, windows::Win32::Graphics::Direct2D::D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE) }.ok()?;
    let art: ID2D1RenderTarget = at.cast().ok()?;
    unsafe { art.BeginDraw(); art.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 })); }
    let (rt, mid) = (&art, ch / 2.0);
    let Some(b) = gfx::brush(rt, acc) else { unsafe { let _ = art.EndDraw(None, None); } return None };
    for n in 0..=most {
        let x = n as f32 * slot + 1.0 + e;
        // bare: each dot the album colour, solid and lighter at the tips, in a tiny glow of a lighter album colour (two faint squares a little
        // bigger than it), so it reads on any cover background (dark dots alone vanished on dark covers, album-coloured ones on album-coloured backgrounds)
        if bare { let g = D2D1_COLOR_F { r: acc.r + (1.0 - acc.r) * 0.6, g: acc.g + (1.0 - acc.g) * 0.6, b: acc.b + (1.0 - acc.b) * 0.6, a: 1.0 };
            for (k, a) in [(0.26, 0.1), (0.13, 0.22)] { unsafe { b.SetColor(&D2D1_COLOR_F { a, ..g }); } let e = (dot * k).max(0.5);
                for j in -n..=n { unsafe { rt.FillRectangle(&rect(x - e, mid + j as f32 * step - dot / 2.0 - e, dot + 2.0 * e, dot + 2.0 * e), &b); } } } }
        for j in -n..=n {
            let tip = if n == 0 { 0.0 } else { j.abs() as f32 / n as f32 };
            let c = if bare { let l = 0.15 + 0.35 * tip; D2D1_COLOR_F { r: acc.r + (1.0 - acc.r) * l, g: acc.g + (1.0 - acc.g) * l, b: acc.b + (1.0 - acc.b) * l, a: 1.0 } } else { D2D1_COLOR_F { a: 0.45 + 0.55 * tip, ..acc } };
            unsafe { b.SetColor(&c); rt.FillRectangle(&rect(x, mid + j as f32 * step - dot / 2.0, dot, dot), &b); }
        }
    }
    unsafe { art.EndDraw(None, None).ok()?; at.GetBitmap().ok() }
}
// an app or game's picture as Home drew it, for an app button added in Edit look (and whether it is a game: round corners)
fn icon_of(icons: &HashMap<String, Option<(ID2D1Bitmap, Option<(ID2D1Bitmap, f32)>)>>, home: &J, id: &str) -> Option<(ID2D1Bitmap, bool)> {
    icons.get(id)?.as_ref().map(|(b, _)| (b.clone(), home.get("games").arr().iter().any(|g| g.get("id").str() == id)))
}
pub fn local_time() -> SystemTime {
    if FROZEN.load(std::sync::atomic::Ordering::Relaxed) { return SystemTime { year: 2026, month: 12, weekday: 2, day: 15, hour: 10, minute: 42, ..Default::default() }; }
    let mut t = SystemTime::default(); unsafe { GetLocalTime(&mut t) }; t
}
// the names, in full (short ones: [..3])
pub const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub fn clock_text(t: &SystemTime, h24: bool) -> String {
    if h24 { format!("{:02}:{:02}", t.hour, t.minute) } else { format!("{}:{:02} {}", if t.hour % 12 == 0 { 12 } else { t.hour % 12 }, t.minute, if t.hour < 12 { "AM" } else { "PM" }) }
}
pub fn date_text(t: &SystemTime) -> String {
    format!("{}, {} {}", DAYS[t.weekday as usize % 7], MONTHS[(t.month as usize + 11) % 12], t.day)
}
fn steam_run(run: &str) -> bool { run.len() > 18 && run.starts_with("steam://rungameid/") && run[18..].chars().all(|c| c.is_ascii_digit()) }
#[derive(Clone)]
struct LibGame { id: String, name: String, last: f64, size: f64, steam: String, icon: String, mins: f64, time: String, since: String } // (time: "12.5 h played", since: "Counted since Dec 2026" for the ones duskscape. counts; hub\playtime.js)
const PLUS: &str = "M12 5v14M5 12h14";
const LIB_SORTS: [&str; 4] = ["recent", "az", "size", "most"]; // the Games page's orders, as their pills stand
// "Played 3 days ago", as games.js ago() (JavaScript's Math.round: halves go up)
fn ago(s: f64) -> String {
    if s <= 0.0 { return "Not played yet".into(); }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let m = (now - s) / 60.0;
    let r = |x: f64| (x + 0.5).floor() as i64;
    let pl = |n: i64| if n == 1 { "" } else { "s" };
    if m < 60.0 { "Played just now".into() }
    else if m < 1440.0 { format!("Played {} hour{} ago", r(m / 60.0), pl(r(m / 60.0))) }
    else if m < 2880.0 { "Played yesterday".into() }
    else if m < 43200.0 { format!("Played {} days ago", r(m / 1440.0)) }
    else if m < 525600.0 { format!("Played {} month{} ago", r(m / 43200.0), pl(r(m / 43200.0))) }
    else { "Played over a year ago".into() }
}
// "75.8 GB" / "940 MB", as system.js gb()
// a number as JavaScript prints it: 14.8, 32 (no ".0")
fn fmt_num(v: f64) -> String { if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") } }
pub fn gb(b: f64) -> String { if b >= 1073741824.0 { format!("{:.1} GB", b / 1073741824.0) } else { format!("{} MB", (b / 1048576.0 + 0.5).floor()) } }
fn mmss(s: f32) -> String { let s = s.max(0.0) as u32; format!("{}:{:02}", s / 60, s % 60) }
// After a jump (a song picked in Spotify's search) Spotify's panel names the new song at once but keeps the old list under it for
// several seconds: exactly the list from before the jump is not believed until half a minute has passed.
fn still_old(old: &[(String, String)], got: &[(String, String)], since: Duration) -> bool { !old.is_empty() && old == got && since < Duration::from_secs(30) }
#[test]
fn the_list_from_before_a_jump_is_not_believed() {
    let l = |t: &[&str]| t.iter().map(|t| (t.to_string(), String::new())).collect::<Vec<_>>();
    let (old, s) = (l(&["LAX", "Timezones"]), Duration::from_secs);
    assert!(still_old(&old, &old, s(9)));
    assert!(!still_old(&old, &l(&["LAX", "In My Head"]), s(9))); // (a song you queued yourself stays first, the rest is new)
    assert!(!still_old(&old, &old, s(31)));
    assert!(!still_old(&[], &[], s(1)));
}
// the same song under two names: Windows and Spotify's queue differ a little ("song*", "song (feat. X)")
fn same_song(raw_a: &str, raw_b: &str) -> bool {
    let (a, b) = (raw_a, raw_b);
    let norm = |t: &str| t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (a, b) = (norm(a), norm(b));
    if a.is_empty() || b.is_empty() { return false; }
    if a == b { return true; }
    // a prefix counts only when the longer title carries on with a mark ("*", "(feat. X)", "- Remix"), not more words ("Home" vs "Home Again")
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if !long.starts_with(&short) { return false; }
    let (ra, rb) = (raw_a.to_lowercase(), raw_b.to_lowercase());
    let rl = if raw_a.chars().filter(|c| c.is_alphanumeric()).count() >= raw_b.chars().filter(|c| c.is_alphanumeric()).count() { ra } else { rb };
    let at = rl.char_indices().filter(|(_, c)| c.is_alphanumeric()).nth(short.chars().count().saturating_sub(1)).map_or(0, |(i, c)| i + c.len_utf8()); // (just after the shorter title's last letter)
    let rest = &rl[at..];
    let rest = rest.trim_start(); // (right after it, so "Home Again (Live)" is still not "Home")
    ["(", "[", "- ", "*", "feat", "ft."].iter().any(|m| rest.starts_with(m))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_wheel_moves_whole_rows() {
        let mut left = 0.0;
        assert_eq!((0..10).map(|_| wheel_rows(&mut left, 25.0)).sum::<f32>(), 2.0); // (ten touchpad steps: two rows, half of one waits)
        assert_eq!((wheel_rows(&mut left, -90.0), wheel_rows(&mut left, -10.0)), (0.0, -1.0)); // (the other way: from nothing)
        assert_eq!(wheel_rows(&mut left, 300.0), 3.0);
    }
    #[test]
    fn time_words() {
        let t = SystemTime { year: 2026, month: 11, weekday: 4, day: 26, hour: 23, minute: 5, ..Default::default() };
        assert_eq!(clock_text(&t, false), "11:05 PM");
        assert_eq!(clock_text(&t, true), "23:05");
        assert_eq!(date_text(&t), "Thursday, November 26");
        assert_eq!(clock_text(&SystemTime { hour: 0, minute: 7, ..Default::default() }, false), "12:07 AM");
        assert_eq!(mmss(154.9), "2:34");
        assert!(!same_song("Home", "Home Again") && same_song("Song", "Song*") && same_song("Song", "Song (feat. X)") && !same_song("Time", "Time After Time") && same_song("a", "a"));
        assert!(same_song("Pulsewidth", "pulsewidth*") && same_song("Song (feat. X)", "Song") && !same_song("", "Song") && !same_song("Xtal", "Tha") && !same_song("Home", "Home Again (Live)") && same_song("Song", "Song - Remix"));
        assert_eq!(lu(22.4), 22.390625);
    }
}
// the System page's Quick notes (extras.css #notes; was extras.js): the text area, whether it has the keys, when the
// last change is saved (0.6s after typing stops, POST /notes as the page did), and whether the saved text was read in
struct Notes { field: crate::ncontrols::TextField, focus: bool, save_at: Option<Instant>, loaded: bool, asked: bool, failed: bool } // failed: the last save did not work (said once, then tried again until one does)
impl Notes { fn new() -> Notes { Notes { field: crate::ncontrols::TextField::area("Type anything. It saves by itself."), focus: false, save_at: None, loaded: false, asked: false, failed: false } } }
// Home and the System page taller than the screen (Beta "big", "covers", many extras) scroll, smoothly: where the wheel
// asked to go, where it is drawn now, how far it can go, for which page. game covers: each Steam game's cover from the
// hub (None: asked for; empty: it has none) with its own size, and its picture made at the size it is drawn
#[derive(Default)]
struct HomeD { tints: HashMap<String, Option<String>>, to: f32, at: f32, max: f32, page: String, covers: HashMap<String, Option<(Vec<u8>, (f32, f32))>>, cover_bmps: HashMap<String, ((u32, u32), Option<ID2D1Bitmap>)> }
// Home's size on a small screen, from the one it has now and the one that would fit. A size changes how many tiles stand on a
// line, and so the size that would fit: some pages went back and forth between two for good. So for the first 4 frames of the same
// things on the page (`frame` 0..) it goes either way, after that only smaller, which ends.
fn settle(now: f32, fit: f32, frame: u8) -> f32 { if fit < now - 0.005 || frame < 4 && (fit > now + 0.03 || fit == 1.0) { fit } else { now } }
#[test]
fn home_size_settles() {
    let run = |f: &dyn Fn(f32) -> f32| { let mut z = 1.0; let mut at = vec![]; for i in 0..30u8 { z = settle(z, f(z), i); at.push(z); } assert!(at[12..].iter().all(|v| *v == z), "{at:?}"); z };
    assert_eq!(run(&|z| if z > 0.9 { 0.85 } else { 1.0 }), 0.85); // (fits at 1 only while it is smaller: stays at the size that fits)
    assert_eq!(run(&|_| 0.8), 0.8); assert_eq!(run(&|_| 1.0), 1.0);
    assert_eq!(settle(0.8, 1.0, 0), 1.0); // (a bigger window: grows again)
}
// the clickable spots added since `from` kept to the part of the page that shows (scrolled ones may be under the strip)
fn clip_hits(hits: &mut Vec<(D2D_RECT_F, Hit)>, from: usize, top: f32, bottom: f32) {
    for h in &mut hits[from..] { h.0.top = h.0.top.max(top); h.0.bottom = h.0.bottom.min(bottom); }
    let mut i = from; while i < hits.len() { if hits[i].0.bottom <= hits[i].0.top { hits.remove(i); } else { i += 1; } }
}
