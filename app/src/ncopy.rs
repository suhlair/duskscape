// ---- a background video much bigger than the screen, copied once at the size it is shown (Settings > Background > Video) ----
// Playing a 4K video on a 1920x1080 screen keeps nine 4K pictures on the graphics card. So its picture is saved once, at the size
// nwall.rs shows it at, in data\smaller, and that is played from then on. The original stays as it is, plays until the copy is
// whole, and plays again whenever there is none. Nothing else here is ever deleted: only names this file makes itself (`mine`).
use crate::hub::{self, util};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Media::MediaFoundation::*;
use crate::nwall::mf::{MFCreateAttributes, MFCreateDXGIDeviceManager, MFCreateMediaType, MFCreateSinkWriterFromURL, MFCreateSourceReaderFromURL, MFShutdown, MFStartup}; // (over the ones of the same name above: nwall.rs `mf` says why)

type Job = (String, u32, u32); // the original, and the size asked of it (pixels), as nwall.rs's `Want`
static WANT: [Mutex<Option<Job>>; 2] = [Mutex::new(None), Mutex::new(None)]; // what each slot plays
static BUSY: AtomicBool = AtomicBool::new(false);
const ONE: u64 = 512 << 20; // bytes a copy may have
const ALL: u64 = 1 << 30; // bytes all copies together may have
const FREE: u64 = 5 << 30; // bytes that must be free on the disk before one is begun
const DAY: u64 = 86400;

// (another file, the same name saved again, and another monitor or Size each make another name; "1": how copies are made, raise it to have them all made again)
fn name(j: &Job, stamp: (u64, u64)) -> String { format!("{}-{}x{}.mp4", util::md5_10(format!("1|{}|{}|{}", j.0.to_lowercase(), stamp.0, stamp.1).as_bytes()), j.1, j.2) }
fn mine(f: &str) -> bool {
    let num = |s: &str| (1..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let Some((id, size)) = f.strip_prefix("part-").unwrap_or(f).strip_suffix(".mp4").and_then(|f| f.split_once('-')) else { return false };
    id.len() == 10 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) && size.split_once('x').is_some_and(|(w, h)| num(w) && num(h))
}
// Which files go before a new copy is made: a half one, one not played for a week, then the longest unplayed until there is room. None: no room without
// one played today (a slideshow of many videos would make them again all day). files: name, bytes, seconds since it was played
fn clean(mut files: Vec<(String, u64, u64)>) -> Option<Vec<String>> {
    files.retain(|f| mine(&f.0)); files.sort_by_key(|f| std::cmp::Reverse(f.2));
    let mut sum: u64 = files.iter().map(|f| f.1).sum(); let mut gone = vec![];
    for (n, bytes, age) in files { if n.starts_with("part-") || age > 7 * DAY || sum + ONE > ALL && bytes > 0 && age > DAY { sum -= bytes; gone.push(n); } }
    (sum + ONE <= ALL).then_some(gone)
}
fn file(j: &Job) -> String { hub::data(&format!("smaller\\{}", name(j, crate::nwall::stamp(&j.0)))) }

// what to play for this video: its copy, or itself. (An empty file: a copy is not worth it, or did not work; it keeps its date and is tried again a week later, `there`)
pub fn pick(path: &str, w: u32, h: u32) -> String {
    if !hub::rooted() { return path.to_string(); } // (a snapshot run: no data\ of its own)
    let f = file(&(path.to_string(), w, h)); let Ok(m) = std::fs::metadata(&f) else { return path.to_string() }; if m.len() == 0 { return path.to_string(); }
    if let Ok(o) = std::fs::File::options().write(true).open(&f) { let _ = o.set_modified(SystemTime::now()); } // (played now: `clean`)
    f
}
fn age(m: &std::fs::Metadata) -> u64 { m.modified().ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs()) }
fn there(f: &str) -> bool { std::fs::metadata(f).is_ok_and(|m| m.len() > 0 || age(&m) < 7 * DAY) }
// once, a while after the start (the video in use has its new date by then): copies nothing played for a week, though no new one is wanted
pub fn tidy() {
    if !hub::rooted() { return; }
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(120)); for e in std::fs::read_dir(hub::data("smaller")).into_iter().flatten().flatten() { if mine(&e.file_name().to_string_lossy()) && e.metadata().is_ok_and(|m| age(&m) > 7 * DAY) { let _ = std::fs::remove_file(e.path()); } } });
}
// a copy that would not play: the original from now on
pub fn bad(path: &str, w: u32, h: u32) { let f = file(&(path.to_string(), w, h)); let _ = std::fs::remove_file(&f); let _ = std::fs::write(f, b""); }
// this slot plays the original: make its copy, in the background
pub fn make(slot: usize, path: &str, w: u32, h: u32) {
    if !hub::rooted() { return; }
    let j = (path.to_string(), w, h); let has = there(&file(&j)); *WANT[slot].lock().unwrap() = Some(j);
    if !has && !BUSY.swap(true, Relaxed) { std::thread::spawn(|| { work(); BUSY.store(false, Relaxed); }); }
}
// this slot shows something else now: a copy half made for it stops
pub fn stop(slot: usize, now: &str) { let mut w = WANT[slot].lock().unwrap(); if w.as_ref().is_some_and(|j| j.0 != now) { *w = None; } }
fn wanted(j: &Job) -> bool { WANT.iter().any(|w| w.lock().unwrap().as_ref() == Some(j)) }
fn wait() -> bool { crate::nwall::game() || crate::nwall::battery().1 } // (a full-screen game needs the graphics card)
fn work() {
    unsafe { crate::SetThreadPriority(crate::GetCurrentThread(), 0x10000); } // THREAD_MODE_BACKGROUND_BEGIN: processor and disk after everything else
    loop {
        std::thread::sleep(Duration::from_secs(10)); // (not while duskscape. starts, nor for a video only tried for a moment)
        let Some(j) = WANT.iter().find_map(|w| w.lock().unwrap().clone().filter(|j| !there(&file(j)))) else { return };
        if wait() { continue; }
        let dir = hub::data("smaller"); let _ = std::fs::create_dir_all(&dir);
        let old = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| { let m = e.metadata().ok()?; Some((e.file_name().to_string_lossy().into_owned(), m.len(), age(&m))) }).collect();
        let Some(gone) = clean(old) else { return }; for f in gone { let _ = std::fs::remove_file(format!("{dir}\\{f}")); }
        if hub::system::disk_free(&dir) < FREE { return; }
        let to = file(&j); let part = to.replace("\\smaller\\", "\\smaller\\part-");
        let made = unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            if MFStartup(MF_VERSION, MFSTARTUP_LITE).is_err() { return; }
            let r = copy(&j, &part).filter(|whole| !whole || crate::nwall::same(&j.0, &part, j.1, j.2)); let _ = MFShutdown(); r }; // (an encoder can be poor or get the colours wrong: checked)
        match made {
            Some(true) if file(&j) == to => { if std::fs::rename(&part, &to).is_err() { std::thread::sleep(Duration::from_secs(2)); if std::fs::rename(&part, &to).is_err() { return; } } } // (held by a virus scanner: once more, then left for another day, or it would be made over and over)
            // (the original may have been saved again meanwhile)
            Some(_) => { let _ = std::fs::remove_file(&part); }
            None => { let _ = std::fs::remove_file(&part); let _ = std::fs::write(&to, b""); }
        }
    }
}
// true: whole; false: stopped (a game, the battery, another video); None: it can't be, or is not worth it
unsafe fn copy(j: &Job, part: &str) -> Option<bool> {
    // a graphics device of its own: nwall.rs's belongs to the player, and Windows uses this one from many threads at once
    use windows::Win32::Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*};
    let mut dev = None; D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, None, D3D11_SDK_VERSION, Some(&mut dev), None, None).ok()?;
    let dev: ID3D11Device = dev?; let _ = dev.cast::<ID3D11Multithread>().ok()?.SetMultithreadProtected(true);
    let (mut token, mut card) = (0u32, None); MFCreateDXGIDeviceManager(&mut token, &mut card).ok()?; let card: IMFDXGIDeviceManager = card?; card.ResetDevice(&dev, token).ok()?;
    let mut at = None; MFCreateAttributes(&mut at, 4).ok()?; let at: IMFAttributes = at?;
    at.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).ok()?; at.SetUINT32(&MF_LOW_LATENCY, 1).ok()?; at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).ok()?; at.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &card).ok()?;
    let r = MFCreateSourceReaderFromURL(PCWSTR(crate::wide(&j.0).as_ptr()), &at).ok()?;
    r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).ok()?; r.SetStreamSelection(V, true).ok()?;
    let own = r.GetNativeMediaType(V, 0).ok()?;
    let sz = own.GetUINT64(&MF_MT_FRAME_SIZE).ok()?; let (vw, vh) = ((sz >> 32) as u32, sz as u32); if vw < 2 || vh < 2 { return None; }
    // HDR, turned on its side or with pixels that are not square: those play as they are
    let has = |k, ok: &[u32]| own.GetUINT32(k).map_or(true, |v| ok.contains(&v));
    if !has(&MF_MT_TRANSFER_FUNCTION, &[0, 4, 5, 6, 7]) || !has(&MF_MT_VIDEO_ROTATION, &[0]) || own.GetUINT64(&MF_MT_PIXEL_ASPECT_RATIO).is_ok_and(|p| p >> 32 != p & 0xffff_ffff) { return None; }
    let (w, h) = size(vw, vh, j.1, j.2); if !worth(vw, vh, w, h) { return None; }
    let sz = (w as u64) << 32 | h as u64;
    let mt = MFCreateMediaType().ok()?; mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?; mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).ok()?; mt.SetUINT64(&MF_MT_FRAME_SIZE, sz).ok()?;
    let tell = |m: &IMFMediaType| { for (k, v) in [(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0), (&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0), (&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0), (&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0)] { m.SetUINT32(k, v as u32)?; } windows::core::Result::Ok(()) };
    tell(&mt).ok()?; // (how colours are stored, said at every step: left out, Windows guesses by size, another way for a small picture)
    r.SetCurrentMediaType(V, None, &mt).ok()?; let from = r.GetCurrentMediaType(V).ok()?; tell(&from).ok()?;
    // the file: H.264, as every PC can play it on its graphics card; the encoder is the graphics card's own where it has one
    let mut at = None; MFCreateAttributes(&mut at, 3).ok()?; let at: IMFAttributes = at?;
    at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).ok()?; at.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &card).ok()?; at.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4).ok()?;
    let out = MFCreateSinkWriterFromURL(PCWSTR(crate::wide(part).as_ptr()), None, &at).ok()?;
    let rate = own.GetUINT64(&MF_MT_FRAME_RATE).ok().filter(|r| r >> 32 != 0 && r & 0xffff_ffff != 0).unwrap_or(30 << 32 | 1); let fps = ((rate >> 32) / (rate & 0xffff_ffff)).clamp(1, 240);
    let to = MFCreateMediaType().ok()?; to.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?; to.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).ok()?;
    to.SetUINT64(&MF_MT_FRAME_SIZE, sz).ok()?; to.SetUINT64(&MF_MT_FRAME_RATE, rate).ok()?; to.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1).ok()?; to.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).ok()?;
    to.SetUINT32(&MF_MT_AVG_BITRATE, (w as u64 * h as u64 * fps * 2 / 5).clamp(4_000_000, 80_000_000) as u32).ok()?; to.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32).ok()?;
    tell(&to).ok()?; let n = out.AddStream(&to).ok()?;
    let mut how = None; MFCreateAttributes(&mut how, 5).ok()?; let how: IMFAttributes = how?;
    how.SetUINT32(&CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_Quality.0 as u32).ok()?; how.SetUINT32(&CODECAPI_AVEncCommonQuality, 100).ok()?; how.SetUINT64(&CODECAPI_AVEncVideoEncodeQP, 8).ok()?; how.SetUINT32(&CODECAPI_AVEncMPVGOPSize, fps as u32).ok()?; how.SetUINT32(&CODECAPI_AVEncMPVDefaultBPictureCount, 0).ok()?;
    out.SetInputMediaType(n, &from, &how).ok()?; out.BeginWriting().ok()?;
    let mut some = false;
    loop {
        if wait() || !wanted(j) { return Some(false); }
        let (mut flags, mut ts, mut s) = (0u32, 0i64, None::<IMFSample>); r.ReadSample(V, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut s)).ok()?;
        if flags & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_NATIVEMEDIATYPECHANGED.0) as u32 != 0 { return None; } // (joined clips of other sizes)
        if let Some(s) = s { out.WriteSample(n, &s).ok()?; some = true; }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { break; }
        let mut st = MF_SINK_WRITER_STATISTICS { cb: std::mem::size_of::<MF_SINK_WRITER_STATISTICS>() as u32, ..Default::default() }; if out.GetStatistics(n, &mut st).is_ok() && st.qwByteCountProcessed > ONE { return None; }
        std::thread::sleep(Duration::from_millis(4)); // (room for the video that plays, and for everything else)
    }
    out.Finalize().ok()?; some.then_some(true)
}
const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
// the size nwall.rs decodes this video to (its `open`): covers the screen once cropped
fn size(vw: u32, vh: u32, w: u32, h: u32) -> (u32, u32) { let sc = (w as f32 / vw as f32).max(h as f32 / vh as f32).min(1.0); (((vw as f32 * sc) as u32 & !1).max(2), ((vh as f32 * sc) as u32 & !1).max(2)) }
fn worth(vw: u32, vh: u32, w: u32, h: u32) -> bool { let n = vw as u64 * vh as u64; n >= 2_000_000 && n * 10 >= w as u64 * h as u64 * 17 } // (2560x1440 on 1920x1080 and up; one under 1920x1080 has little to give back)

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_copy_has_its_own_name() {
        let j = |p: &str, w, h| (p.to_string(), w, h); let n = name(&j("C:\\a.mp4", 1920, 1080), (5, 7));
        assert!(mine(&n) && mine(&format!("part-{n}")) && n.ends_with("-1920x1080.mp4")); assert_eq!(n, name(&j("c:\\A.mp4", 1920, 1080), (5, 7)));
        for other in [name(&j("C:\\b.mp4", 1920, 1080), (5, 7)), name(&j("C:\\a.mp4", 2560, 1440), (5, 7)), name(&j("C:\\a.mp4", 1920, 1080), (6, 7)), name(&j("C:\\a.mp4", 1920, 1080), (5, 8))] { assert_ne!(n, other); } // (another file, screen, or the same name saved again)
        for f in ["holiday.mp4", "0123456789.mp4", "0123456789-1920x1080.mkv", "0123456789-x.mp4", "0123456789-1920x1080 copy.mp4", "012345678Z-1920x1080.mp4", "", "part-"] { assert!(!mine(f), "{f}"); }
    }
    #[test]
    fn a_failed_copy_is_tried_again() {
        let p = std::env::temp_dir().join(format!("duskscape-copy-{}", std::process::id())); let f = p.to_string_lossy().into_owned();
        let old = |b: &[u8], days: u64| { std::fs::write(&p, b).unwrap(); std::fs::File::options().write(true).open(&p).unwrap().set_modified(SystemTime::now() - Duration::from_secs(days * DAY)).unwrap(); there(&f) };
        assert_eq!((old(b"", 1), old(b"", 8), old(b"film", 8)), (true, false, true)); let _ = std::fs::remove_file(&p); assert!(!there(&f));
    }
    #[test]
    fn only_a_much_bigger_video_is_copied() {
        let on = |vw, vh, w, h| { let (a, b) = size(vw, vh, w, h); worth(vw, vh, a, b) };
        assert_eq!((size(3840, 2160, 1920, 1080), size(4096, 2160, 1920, 1080), size(1280, 720, 1920, 1080)), ((1920, 1080), (2048, 1080), (1280, 720)));
        assert!(on(3840, 2160, 1920, 1080) && on(2560, 1440, 1920, 1080) && on(3840, 2160, 2560, 1440)); assert!(!on(1920, 1080, 1920, 1080) && !on(3840, 2160, 3840, 2160) && !on(1920, 1200, 1920, 1080));
        assert!(on(3840, 2160, 960, 540) && on(1920, 1080, 960, 540) && !on(1280, 720, 640, 360)); // (Size half, and letters everywhere)
    }
    // making a copy (DUSKSCAPE_VID, a big video of a few seconds) leaves nothing on the graphics card: cargo test --release a_copy_leaves_nothing -- --ignored --nocapture
    #[test] #[ignore]
    fn a_copy_leaves_nothing() {
        #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _win = crate::gfx::surface(unsafe { CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 64, 64, 0, 0, 0, std::ptr::null()) }, 64, 64, 1.0).unwrap(); // (`used` asks the windows' connection: without one it said 0.0 whatever was left)
        let vid = std::env::var("DUSKSCAPE_VID").unwrap().replace('/', "\\"); let part = format!("{}\\duskscape-copy-{}.mp4", std::env::temp_dir().display(), std::process::id()); let j: Job = (vid, 1920, 1080);
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let used = |what: &str| { std::thread::sleep(Duration::from_secs(1)); println!("{what}: {:.1} MB", crate::gfx::used()); crate::gfx::used() }; let first = used("before"); *WANT[0].lock().unwrap() = Some(j.clone());
        for n in 1..=3 { let k = (j.clone(), part.clone()); std::thread::spawn(move || unsafe { let (j, part) = k;
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
                let r = copy(&j, &part); let same = crate::nwall::same(&j.0, &part, j.1, j.2); println!("copied {r:?}, same {same}"); let _ = MFShutdown(); }).join().unwrap(); used(&format!("copy {n} over")); }
        let _ = std::fs::remove_file(&part); std::thread::sleep(Duration::from_secs(3)); assert!(first > 1.0 && used("at rest") < first + 5.0);
    }
    #[test]
    fn old_copies_go_and_nothing_else() {
        let f = |c: char, part: bool, mb: u64, days: u64| (format!("{}{}-1920x1080.mp4", if part { "part-" } else { "" }, c.to_string().repeat(10)), mb << 20, days * DAY + 5); let id = |v: Option<Vec<String>>| v.map(|v| v.iter().map(|n| n.replace("part-", "").as_bytes()[0] as char).collect::<String>());
        assert_eq!(id(clean(vec![f('a', false, 100, 0), f('b', true, 100, 0), f('c', false, 1, 8), f('d', false, 0, 2)])).as_deref(), Some("cb")); // (a half one, one unplayed for a week; not today's, nor a small "not worth it")
        assert_eq!(id(clean(vec![f('a', false, 400, 0), f('b', false, 400, 2), f('c', false, 200, 3)])).as_deref(), Some("cb")); // (room: the longest unplayed first)
        assert_eq!(id(clean(vec![f('a', false, 400, 0), f('b', false, 100, 2), f('c', false, 200, 3)])).as_deref(), Some("c")); // (no more than needed)
        assert_eq!(clean(vec![f('a', false, 400, 0), f('b', false, 400, 0)]), None); // (both played today: no room)
        assert_eq!(clean(vec![("my film.mp4".into(), 9 << 30, 900 * DAY)]), Some(vec![]));
    }
}
