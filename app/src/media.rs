// ---- music and sound, for the hub (this used to be scripts\media.ps1, a PowerShell kept running: ~80 MB) ----
// Talks to Windows' own "now playing" system (the one the volume pop-up uses), so it works with Spotify, browsers and
// anything else that shows up there, and reads/sets the PC's volume, mic mute and each program's own volume.
//
// The hub (hub\, in this same program) calls cmd() with the same lines media.ps1 took:
//   get            -> one line of JSON: title, artist, album, playing, pos, dur, art, canSeek, app, vol, muted, micMuted
//   toggle | next | prev | seek <seconds>      press that on the current player
//   vol <0-100> | mute | micmute               the PC's main volume / mute, the microphone's mute
//   apps           -> {"apps":[{name,vol,muted}]}  one entry per program that makes sound
//   appvol <0-100> <program> | appmute <program>
// The album cover is saved to data\nowplaying.img whenever the song changes ("art" is when, for the page's cache).
// (This was a line on 127.0.0.1:4778 with a key, while the hub was a separate Node program.)
// Waits for a Windows call for at most 2 s, then cancels it and answers Err: a hung Spotify must not freeze every media call.
// (A macro because the async types live in a crate this program does not name.)
macro_rules! wait {
    ($op:expr) => {{
        let op = $op;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let mut r = Ok(());
        while r.is_ok() && op.Status().map_or(1, |s| s.0) == 0 { // 0 = still running
            if std::time::Instant::now() >= end { let _ = op.Cancel(); r = Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL)); }
            else { std::thread::sleep(std::time::Duration::from_millis(5)); }
        }
        r.and_then(|_| op.GetResults())
    }};
}

use windows::core::Interface;
use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};
use windows::Storage::Streams::DataReader;
use crate::hub::util::now_ms;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCapture, eCommunications, eMultimedia, eRender, IAudioCaptureClient, IAudioClient, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

// One command, answered (or None for those that only do something). The song state is shared, one at a time. The thread
// that asks must have said it uses COM (hub::com).
pub fn cmd(line: &str) -> Option<String> {
    static STATE: std::sync::Mutex<Option<State>> = std::sync::Mutex::new(None);
    // volume, mute and the mixer never take STATE: a slow Spotify read holds it for seconds, and the slider must not wait for it
    let line = line.trim();
    let (c, arg) = line.split_once(' ').unwrap_or((line, ""));
    if matches!(c, "vol" | "pcvol" | "volstep" | "mute" | "micmute") { VOLS_STALE.store(true, Ordering::Relaxed); }
    match c {
        // (Spotify playing: its own loudness in Windows' mixer, the rest of the PC left alone; anything else, and "pcvol", the taskbar's "^" panel, always: the PC's volume)
        "vol" if SPOT.load(Ordering::Relaxed) && spotify_vol(Some((arg.parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0)) / 100.0)).is_some() => { unmute_if_loud(arg); return None }
        "vol" | "pcvol" => { let _ = volume(false).map(|v| unsafe { v.SetMasterVolumeLevelScalar((arg.parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0) / 100.0) as f32, std::ptr::null()) }); unmute_if_loud(arg); return None }
        "volstep" => { let _ = volume(false).map(|v| unsafe { let to = (v.GetMasterVolumeLevelScalar().unwrap_or(0.0) + arg.parse::<f32>().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0); let _ = v.SetMasterVolumeLevelScalar(to, std::ptr::null()); if !arg.starts_with('-') { unmute_if_loud(&format!("{}", to * 100.0)); } }); return None } // (the wheel over the taskbar, in points up or down)
        "mute" => { let _ = volume(false).map(|v| unsafe { let m = v.GetMute().map(|b| b.as_bool()).unwrap_or(false); v.SetMute(!m, std::ptr::null()) }); return None }
        "micmute" => { let _ = volume(true).map(|v| unsafe { let m = v.GetMute().map(|b| b.as_bool()).unwrap_or(false); v.SetMute(!m, std::ptr::null()) }); return None }
        "apps" => return Some(apps_json()),
        "appvol" => { let (v, app) = arg.split_once(' ').unwrap_or(("0", "")); let level = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;
                      sessions(|name, s, _| if name == app { unsafe { let _ = s.SetMasterVolume(level, std::ptr::null()); } }); return None }
        "appmute" => { let mut to = None; // (decided once, from the first session, the one the mixer shows: each flipped by itself, a program with one of two muted could never be silenced)
                       sessions(|name, s, _| if name == arg { unsafe { let m: bool = *to.get_or_insert_with(|| !s.GetMute().map(|b| b.as_bool()).unwrap_or(false)); let _ = s.SetMute(m, std::ptr::null()); } }); return None }
        _ => {}
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.get_or_insert_with(|| State { manager: None, last_key: String::new(), art_v: 0, art_hash: 0, art_until: std::time::Instant::now(), last_good: None, vols: None, name: None }).handle(line)
}

fn spotify_of(m: &Manager) -> Option<Session> { m.GetSessions().ok()?.into_iter().find(|s| s.SourceAppUserModelId().is_ok_and(|a| a.to_string().to_lowercase().contains("spotify"))) }

// Windows says the moment Spotify's song, or its playing / paused, changes: `wake` is nudged then (from a Windows thread),
// so the hub reads the song at once instead of at its next once-a-second look. Follows Spotify as it opens and closes.
// Keep the answer: the hooks last as long as it does.
pub fn watch(wake: std::sync::mpsc::Sender<()>) -> Option<Manager> {
    use windows::Foundation::TypedEventHandler;
    static HOOKED: std::sync::Mutex<Option<(Session, i64, i64)>> = std::sync::Mutex::new(None); // (the session hooked, and its two hooks)
    fn hook(m: &Manager, wake: &std::sync::mpsc::Sender<()>) {
        let mut h = HOOKED.lock().unwrap_or_else(|e| e.into_inner());
        let spot = spotify_of(m);
        if h.as_ref().map(|x| &x.0) == spot.as_ref() { return; } // (another program's player came or went: Spotify's is hooked already)
        EARS.store(false, Ordering::Relaxed); if let Some((s, a, b)) = h.take() { let _ = s.RemoveMediaPropertiesChanged(a); let _ = s.RemovePlaybackInfoChanged(b); }
        let Some(s) = spot else { return };
        let (w1, w2) = (wake.clone(), wake.clone());
        let a = s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { news(); let _ = w1.send(()); Ok(()) }));
        let b = s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { news(); let _ = w2.send(()); Ok(()) }));
        if let (Ok(a), Ok(b)) = (a, b) { *h = Some((s, a, b)); news(); EARS.store(true, Ordering::Relaxed); }
    }
    let m = wait!(Manager::RequestAsync().ok()?).ok()?;
    hook(&m, &wake);
    m.SessionsChanged(&TypedEventHandler::new(move |m: windows::core::Ref<Manager>, _| { if let Some(m) = m.as_ref() { hook(m, &wake); } let _ = wake.send(()); Ok(()) })).ok()?;
    Some(m)
}

// last_good: the last song read properly, and when. See song_json.
// SPOT: Spotify is the player now (the volume bar is then Spotify's own loudness); VOLS_STALE: a volume change, or another sound device (hub\routes.rs), asks for a fresh read
use std::sync::atomic::{AtomicBool, Ordering};
static SPOT: AtomicBool = AtomicBool::new(false);
pub static VOLS_STALE: AtomicBool = AtomicBool::new(false);
// Windows hands over a song's name only together with its whole cover (200 KB, copied three times), so not at every second's look: only for 3 s after Windows says something changed (Spotify can say so before the new name is there), when the song is another length, and every 30 s to be sure.
// EARS: Windows does say so (`watch`); without that, at every look
static EARS: AtomicBool = AtomicBool::new(false);
static NEWS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn news() { NEWS.store(now_ms(), Ordering::Relaxed); }
fn same_song(ears: bool, since_news: u64, since_read: u64, dur: (f64, f64)) -> bool { ears && since_news > 3000 && since_read < 30_000 && dur.0 == dur.1 }
#[test] fn a_songs_name_is_asked_for_when_it_may_have_changed() { assert!(same_song(true, 4000, 5000, (200.0, 200.0))); for (e, n, r, d) in [(false, 4000, 5000, 200.0), (true, 100, 50, 200.0), (true, 40_000, 31_000, 200.0), (true, 4000, 5000, 180.0)] { assert!(!same_song(e, n, r, (200.0, d))); } }
struct State { manager: Option<Manager>, last_key: String, art_v: u64, art_hash: u64, art_until: std::time::Instant, last_good: Option<(Vec<String>, std::time::Instant)>, vols: Option<(Vec<String>, std::time::Instant)>, name: Option<([String; 3], f64, u64)> } // name: the song's title, artist and album as last read, its length then, and when (`same_song`); vols: the volume/mute parts, read at most every 3s (walking every audio session is dear); cleared when duskscape. changes the volume

impl State {
    fn session(&mut self) -> Option<Session> {
        if self.manager.is_none() { self.manager = Manager::RequestAsync().ok().and_then(|op| wait!(op).ok()); }
        let m = self.manager.as_ref()?;
        // Spotify only (the user's wish): Windows' "current" player jumps to whatever made sound last, a YouTube tab say,
        // and that is never shown or controlled. No Spotify open: "Nothing playing".
        spotify_of(m)
    }

    fn handle(&mut self, line: &str) -> Option<String> {
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
        match cmd {
            "toggle" | "next" | "prev" | "seek" => {
                if let Some(s) = self.session() {
                    let _ = match cmd {
                        "toggle" => s.TryTogglePlayPauseAsync().and_then(|o| wait!(o)),
                        "next" => s.TrySkipNextAsync().and_then(|o| wait!(o)),
                        "prev" => s.TrySkipPreviousAsync().and_then(|o| wait!(o)),
                        _ => s.TryChangePlaybackPositionAsync((arg.parse::<f64>().unwrap_or(0.0) * 10_000_000.0) as i64).and_then(|o| wait!(o)),
                    };
                }
                None
            }
            "get" => Some(self.song_json()),
            _ => None,
        }
    }

    fn song_json(&mut self) -> String {
        let mut parts: Vec<String> = Vec::new();
        // While a player switches songs, Windows can say "no player" or fail one read for a moment. Passing that on made
        // the page flash "Nothing playing" and the Home player vanish for a second. So a miss within 4 seconds of a good
        // read repeats that good read, and the next read starts from a fresh connection to Windows' player list.
        let mut song = self.session().and_then(|s| self.read_song(&s));
        if song.is_none() && self.last_good.as_ref().is_some_and(|(_, at)| at.elapsed() < std::time::Duration::from_secs(4)) { // (no Spotify at all: don't rebuild the manager every poll)
            self.manager = None;
            song = self.session().and_then(|s| self.read_song(&s));   // one immediate retry on the fresh connection
        }
        match song {
            Some(p) => { self.last_good = Some((p.clone(), std::time::Instant::now())); parts.extend(p) }
            None => match &self.last_good {
                Some((p, at)) if at.elapsed() < std::time::Duration::from_secs(4) => parts.extend(p.iter().cloned()),
                _ => parts.push("\"none\":true".into()),
            },
        }
        if VOLS_STALE.swap(false, Ordering::Relaxed) { self.vols = None; }
        if !self.vols.as_ref().is_some_and(|(_, at)| at.elapsed() < std::time::Duration::from_secs(3)) {
            let mut vp: Vec<String> = Vec::new();
            if let Ok(v) = volume(false) { unsafe {
                let own = if SPOT.load(Ordering::Relaxed) { spotify_vol(None) } else { None }; // (the bar shows what it changes: Spotify's own loudness while Spotify plays)
                let pc = v.GetMasterVolumeLevelScalar().ok();
                for (k, l) in [("vol", own.or(pc)), ("pcVol", pc)] { if let Some(l) = l { vp.push(format!("\"{k}\":{}", (l * 100.0).round() as i32)); } }
                if let Ok(m) = v.GetMute() { vp.push(format!("\"muted\":{}", m.as_bool())); }
            } }
            if let Ok(v) = volume(true) { if let Ok(m) = unsafe { v.GetMute() } { vp.push(format!("\"micMuted\":{}", m.as_bool())); } }
            self.vols = Some((vp, std::time::Instant::now()));
        }
        if let Some((vp, _)) = &self.vols { parts.extend(vp.iter().cloned()); }
        format!("{{{}}}", parts.join(","))
    }

    fn read_song(&mut self, s: &Session) -> Option<Vec<String>> {
        let pb = s.GetPlaybackInfo().ok()?;
        let playing = pb.PlaybackStatus().map(|st| st == Status::Playing).unwrap_or(false);
        let can_seek = pb.Controls().and_then(|c| c.IsPlaybackPositionEnabled()).unwrap_or(false);
        let tl = s.GetTimelineProperties().ok()?;
        let dur = tl.EndTime().map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0);
        let mut pos = tl.Position().map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0);
        if playing && dur > 0.0 {   // players only report their position now and then: add the time since
            if let Ok(at) = tl.LastUpdatedTime() { pos += (now_filetime() - at.UniversalTime) as f64 / 1e7; }
        }
        let now = now_ms(); let known = self.name.as_ref().filter(|n| self.art_v != 0 && std::time::Instant::now() >= self.art_until && same_song(EARS.load(Ordering::Relaxed), now.saturating_sub(NEWS.load(Ordering::Relaxed)), now.saturating_sub(n.2), (n.1, dur)));
        let ([title, artist, album], thumb) = if let Some(n) = known { (n.0.clone(), None) } else {
            let p = wait!(s.TryGetMediaPropertiesAsync().ok()?).ok()?;
            ([p.Title(), p.Artist(), p.AlbumTitle()].map(|t| t.map(|t| t.to_string()).unwrap_or_default()), p.Thumbnail().ok())
        };
        let key = if known.is_some() { self.last_key.clone() } else { format!("{title}|{artist}|{album}|{}", thumb.is_some()) };
        if known.is_none() { self.name = Some(([title.clone(), artist.clone(), album.clone()], dur, now)); }
        if key != self.last_key {   // new song (or its cover just arrived)
            self.last_key = key;
            self.art_v = 0; self.art_hash = 0;
            self.art_until = std::time::Instant::now() + std::time::Duration::from_secs(6);
        }
        // Spotify often still hands over the last song's cover for a moment after the title changes, so for 6s after a
        // change the cover is read again on every check and saved (with a new "art") whenever it is a different picture.
        if self.art_v == 0 || std::time::Instant::now() < self.art_until {
            if let Some(h) = thumb.and_then(|t| save_cover(&t, self.art_hash)) { self.art_hash = h; self.art_v = now_ms(); }
        }
        let app = s.SourceAppUserModelId().map(|t| t.to_string()).unwrap_or_default();
        if let Ok(mut a) = APP.lock() { if *a != app { a.clone_from(&app); } }
        let spot = app.to_lowercase().contains("spotify");
        if spot != SPOT.swap(spot, Ordering::Relaxed) { self.vols = None; }   // (the volume bar shows another player's loudness now)
        Some(vec![
            format!("\"title\":{}", crate::json_text(&title)), format!("\"artist\":{}", crate::json_text(&artist)),
            format!("\"album\":{}", crate::json_text(&album)), format!("\"playing\":{playing}"),
            format!("\"pos\":{}", pos.min(dur).max(0.0)), format!("\"dur\":{dur}"), format!("\"art\":{}", self.art_v),
            format!("\"canSeek\":{can_seek}"), format!("\"app\":{}", crate::json_text(&app)),
        ])
    }
}

// saved only if it differs from the picture with hash `old`: its hash, or None (the same picture, or unreadable)
fn save_cover(t: &windows::Storage::Streams::IRandomAccessStreamReference, old: u64) -> Option<u64> {
    let stream = wait!(t.OpenReadAsync().ok()?).ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 20_000_000 { return None; }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    wait!(reader.LoadAsync(size).ok()?).ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    use std::hash::{Hash, Hasher};
    let mut hs = std::collections::hash_map::DefaultHasher::new(); buf.hash(&mut hs); let h = hs.finish().max(1);
    if h == old { return None; }
    // written beside it, then swapped in: the hub (and through it the taskbar) never reads half a picture
    let (f, tmp) = (art_file()?, art_file()?.with_extension("tmp"));
    if std::fs::write(&tmp, &buf).and_then(|_| std::fs::rename(&tmp, &f)).is_err() { std::fs::write(&f, &buf).ok()?; }
    Some(h)
}
// data\nowplaying.img (the hub serves it as /art)
fn art_file() -> Option<std::path::PathBuf> { Some(crate::hub::data("nowplaying.img").into()) }

// Windows' own clock: 100-nanosecond steps since 1601
fn now_filetime() -> i64 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    (d.as_nanos() / 100) as i64 + 116_444_736_000_000_000
}

// The default speakers/headset (or microphone), looked up fresh each time so it follows you when you switch devices.
fn volume(mic: bool) -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let d = if mic { e.GetDefaultAudioEndpoint(eCapture, eCommunications)? } else { e.GetDefaultAudioEndpoint(eRender, eMultimedia)? };
        d.Activate(CLSCTX_ALL, None)
    }
}

// The sound bars' input: a copy of what the speakers play (WASAPI loopback, read straight from Windows' mixer; no thread, no
// extra device), opened only while the bars are on screen and let go by tap_stop. Polled once a frame from the window's thread.
struct Tap { app: String, pid: u32, client: IAudioClient, cap: IAudioCaptureClient, ch: usize, float: bool, rate: f32, ring: Vec<f32>, at: usize, dev: String, checked: std::time::Instant, no: u32 } // no: the music program whose own sound could not be had (all the speakers play is heard instead)
thread_local! { static TAP: std::cell::RefCell<Option<Tap>> = const { std::cell::RefCell::new(None) }; static FAILED: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) }; } // FAILED: no copy at all could be opened: when to try again
const FFT: usize = 2048; // the last 2048 samples (about 43ms) are looked at each frame: fine enough to tell 25 Hz apart, short enough to follow the beat
fn default_out() -> windows::core::Result<windows::Win32::Media::Audio::IMMDevice> { unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.GetDefaultAudioEndpoint(eRender, eMultimedia) } }
fn dev_id(d: &windows::Win32::Media::Audio::IMMDevice) -> String { unsafe { d.GetId().ok().and_then(|p| { let s = p.to_string().ok(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() } }
// The program whose song is shown now ("Spotify.exe", as Windows' now playing names it; handle() keeps it up to date), and which of the programs making sound that is: 0 = can't tell
static APP: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
fn music_app() -> String { APP.lock().map(|a| a.clone()).unwrap_or_default() }
fn music_pid(app: &str) -> u32 { let (app, mut got) = (app.to_lowercase(), 0); if !app.is_empty() { sessions(|name, _, pid| if got == 0 && pid != 0 && name.len() > 2 && app.contains(&name.to_lowercase()) { got = pid; }); } got }
// Only that program's sound (Windows 10 2004 and later), so a game's shots or a voice call don't move the rings and bars. The answer comes on a thread of Windows' own: waited for, half a second at most
fn only_from(pid: u32) -> windows::core::Result<IAudioClient> {
    use windows::Win32::Media::Audio::*;
    #[windows::core::implement(IActivateAudioInterfaceCompletionHandler)]
    struct Done(std::sync::mpsc::Sender<()>);
    impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl { fn ActivateCompleted(&self, _: windows::core::Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> { let _ = self.0.send(()); Ok(()) } }
    #[repr(C)] struct Blob { vt: u16, pad: [u16; 3], len: u32, p: *const AUDIOCLIENT_ACTIVATION_PARAMS } // (a PROPVARIANT holding the settings, by hand: the real one would free them when dropped)
    unsafe {
        let mut a = AUDIOCLIENT_ACTIVATION_PARAMS { ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, ..Default::default() };
        a.Anonymous.ProcessLoopbackParams = AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE };
        let b = Blob { vt: 65, pad: [0; 3], len: std::mem::size_of_val(&a) as u32, p: &a }; // (65: VT_BLOB)
        let (tx, rx) = std::sync::mpsc::channel(); let done: IActivateAudioInterfaceCompletionHandler = Done(tx).into();
        let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&b as *const Blob as _), &done)?;
        if rx.recv_timeout(std::time::Duration::from_millis(500)).is_err() { return Err(windows::core::Error::empty()); }
        let (mut hr, mut got) = (windows::core::HRESULT(0), None);
        op.GetActivateResult(&mut hr, &mut got)?; hr.ok()?;
        got.ok_or_else(windows::core::Error::empty)?.cast()
    }
}
// the music program's own sound; where that can't be had (not known, an older Windows), all the speakers play
fn open_tap() -> windows::core::Result<Tap> { let app = music_app(); match music_pid(&app) { 0 => open_from(app, 0), pid => open_from(app.clone(), pid).or_else(|_| open_from(app, 0).map(|t| Tap { no: pid, ..t })) } }
fn open_from(app: String, pid: u32) -> windows::core::Result<Tap> {
    unsafe {
        let d = default_out()?;
        let all: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = all.GetMixFormat()?; // (the speakers' own format for both: the same loudness and detail either way)
        let client = if pid == 0 { all } else { match only_from(pid) { Ok(c) => c, Err(e) => { windows::Win32::System::Com::CoTaskMemFree(Some(f as _)); return Err(e); } } };
        let (ch, bits, rate) = ((*f).nChannels as usize, (*f).wBitsPerSample, (*f).nSamplesPerSec as f32);
        let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, f, None); // (a 0.2s buffer: plenty between two frames)
        windows::Win32::System::Com::CoTaskMemFree(Some(f as _));
        r?;
        if bits != 32 && bits != 16 { return Err(windows::core::Error::empty()); } // shortcut: shared-mode mixes are 32-bit float in practice; 24-bit is not read
        let cap: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        Ok(Tap { app, pid, client, cap, ch: ch.max(1), float: bits == 32, rate, ring: vec![0.0; FFT], at: 0, dev: dev_id(&d), checked: std::time::Instant::now(), no: 0 })
    }
}
// What is playing now, split by pitch the way music players' visualizers do: the newest sound (FFT of the last 2048 samples,
// Hann window) in `n` bands spaced evenly by octave from 40 Hz to 16 kHz, bass first. Each 0..1 on a fixed scale (-64..-30 dB,
// highs lifted 4.5 dB an octave, as analysers do, else they never show), so a band's height means the same all song long.
// Empty: no sound copy could be opened.
pub fn spectrum(n: usize) -> Vec<f32> { levels(n, false).into_iter().map(|v| v.min(1.0)).collect() }
// the same without the top cut off (a loud song's bass is past 1 all the time: the music rings still want its beat)
// new: leaning on the newest sound (for the music rings: a hit shows in it about 15ms sooner)
pub fn levels(n: usize, new: bool) -> Vec<f32> {
    hear(|tp| {
        // no new sound since the last frame (it comes about every 10ms, frames every 4ms at 240 Hz): the same bands as then, not worked out again
        // (kept for each band count asked this frame: the sound bars' 64 and the pulse's 16 no longer throw each other's away)
        thread_local! { static LAST: std::cell::RefCell<(usize, Vec<((usize, bool), Vec<f32>)>)> = const { std::cell::RefCell::new((usize::MAX, Vec::new())) }; }
        LAST.with(|l| { let mut l = l.borrow_mut(); if l.0 != tp.at { l.0 = tp.at; l.1.clear(); } if let Some(c) = l.1.iter().find(|c| c.0 == (n, new)) { return c.1.clone(); } let b = bands(&tp.ring, tp.at, tp.rate, n, new); l.1.push(((n, new), b.clone())); b })
    }).unwrap_or_default()
}
// the sound since the last look read in, then `f` with it; None: no sound copy could be opened
fn hear<T>(f: impl FnOnce(&mut Tap) -> T) -> Option<T> {
    TAP.with(|t| {
        let mut t = t.borrow_mut();
        // the default speakers changed (headphones plugged in), or the music comes from another program, or that one was started again: listen to the new ones. shortcut: a music program that is never found (Firefox names itself by a code) is looked for each time, about 9ms; do that on another thread if it shows
        if t.as_ref().is_some_and(|tp| tp.checked.elapsed().as_secs() >= 3) { let now = default_out().map(|d| dev_id(&d)).unwrap_or_default(); if t.as_ref().is_some_and(|tp| tp.dev != now || tp.app != music_app() || if tp.pid == 0 { let p = music_pid(&tp.app); p != 0 && p != tp.no } else { process_name(tp.pid).is_none() }) { tap_drop(&mut t); } else if let Some(tp) = t.as_mut() { tp.checked = std::time::Instant::now(); } }
        if t.is_none() {
            let t0 = std::time::Instant::now(); if FAILED.get().is_some_and(|at| t0 < at) { return None; }
            *t = open_tap().ok(); FAILED.set(t.is_none().then(|| std::time::Instant::now() + t0.elapsed() * 6)); // (a try that took half a second: the next in 3; one that failed at once, as while Windows changes speakers: in a few ms)
        }
        let tp = t.as_mut()?;
        let mut bad = false;
        unsafe { loop {
            match tp.cap.GetNextPacketSize() { Ok(0) => break, Ok(_) => {} Err(_) => { bad = true; break } }
            let (mut p, mut fr, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
            if tp.cap.GetBuffer(&mut p, &mut fr, &mut fl, None, None).is_err() { bad = true; break; }
            let silent = fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
            for i in 0..fr as usize {
                let mut m = 0.0;
                if !silent { for c in 0..tp.ch { let k = i * tp.ch + c; m += if tp.float { *(p as *const f32).add(k) } else { *(p as *const i16).add(k) as f32 / 32768.0 }; } }
                m /= tp.ch as f32; tp.ring[tp.at] = m; tp.at = (tp.at + 1) % FFT;
            }
            let _ = tp.cap.ReleaseBuffer(fr);
        } }
        if bad { tap_drop(&mut t); return None; } // (the device went away: opened again next frame)
        t.as_mut().map(f)
    })
}
// the ring (oldest sample at `at`) cut into n bands: see spectrum
pub(crate) fn bands(ring: &[f32], at: usize, rate: f32, n: usize, new: bool) -> Vec<f32> {
    thread_local! { static WIN: [Vec<f32>; 2] = [FFT / 2, FFT - 384].map(|top| (0..FFT).map(|i| { let u = if i < top { i as f32 / top as f32 } else { (FFT - i) as f32 / (FFT - top) as f32 }; 0.5 - 0.5 * (std::f32::consts::PI * u).cos() }).collect()); } // (the windows, worked out once: Hann, and one that is loudest 8ms ago instead of 21)
    let mut re: Vec<f32> = WIN.with(|w| (0..FFT).map(|i| ring[(at + i) % FFT] * w[new as usize][i]).collect());
    let mut im = vec![0.0f32; FFT];
    fft(&mut re, &mut im);
    let hz = rate / FFT as f32; // one bin's width
    let (lo, hi) = (40.0f32, 16000.0f32.min(rate / 2.0));
    (0..n).map(|b| {
        let (f0, f1) = (lo * (hi / lo).powf(b as f32 / n as f32), lo * (hi / lo).powf((b + 1) as f32 / n as f32));
        let (k0, k1) = (((f0 / hz).round() as usize).max(1), ((f1 / hz).round() as usize).min(FFT / 2 - 1));
        let amp = (k0..=k1.max(k0)).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).fold(0.0, f32::max) * 4.0 / FFT as f32; // (a full-scale sine: 1)
        let db = 20.0 * amp.max(1e-9).log10() + 4.5 * ((f0 * f1).sqrt() / 1000.0).log2();
        ((db + 64.0) / 34.0).max(0.0)
    }).collect()
}
// in-place radix-2 FFT (length a power of two)
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    // the turns (cos, sin of -TAU k / n), worked out once per length: 11,000 of them each frame were most of the visualizer's cost
    thread_local! { static TW: std::cell::RefCell<(usize, Vec<(f32, f32)>)> = const { std::cell::RefCell::new((0, Vec::new())) }; }
    let tw = TW.with(|t| { let mut t = t.borrow_mut(); if t.0 != n { *t = (n, (0..n / 2).map(|k| { let a = -std::f32::consts::TAU * k as f32 / n as f32; (a.cos(), a.sin()) }).collect()); } t.1.clone() });
    let mut len = 2;
    while len <= n {
        let step = n / len;
        for s in (0..n).step_by(len) { for k in 0..len / 2 {
            let (c, si) = tw[k * step];
            let (u, v) = (s + k, s + k + len / 2);
            let (tr, ti) = (re[v] * c - im[v] * si, re[v] * si + im[v] * c);
            re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti;
        } }
        len <<= 1;
    }
}
fn tap_drop(t: &mut Option<Tap>) { if let Some(tp) = t.take() { unsafe { let _ = tp.client.Stop(); } } }
pub fn tap_stop() { TAP.with(|t| if let Ok(mut t) = t.try_borrow_mut() { tap_drop(&mut t); }); }

// A volume above 0 while the PC is muted: unmute it, so the slider and the mute icon agree (Spotify's own loudness is set while it plays, but a muted PC would still be silent).
fn unmute_if_loud(arg: &str) {
    if arg.parse::<f64>().unwrap_or(0.0) <= 0.0 { return; }
    if let Ok(v) = volume(false) { unsafe { if v.GetMute().is_ok_and(|m| m.as_bool()) { let _ = v.SetMute(false, std::ptr::null()); } } }
}

// Runs f for each program with a sound "session" on the current output, by its program name ("System sounds" for Windows').
fn sessions(mut f: impl FnMut(&str, &ISimpleAudioVolume, u32)) {
    unsafe {
        let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        let Ok(d) = e.GetDefaultAudioEndpoint(eRender, eMultimedia) else { return };
        let Ok(m) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return };
        let Ok(list) = m.GetSessionEnumerator() else { return };
        for i in 0..list.GetCount().unwrap_or(0) {
            let Ok(s) = list.GetSession(i) else { continue };
            let (Ok(s2), Ok(v)) = (s.cast::<IAudioSessionControl2>(), s.cast::<ISimpleAudioVolume>()) else { continue };
            let pid = s2.GetProcessId().unwrap_or(0);
            let name = if pid == 0 { "System sounds".to_string() } else { match process_name(pid) { Some(n) => n, None => continue } };   // program already gone
            f(&name, &v, pid);
        }
    }
}
// Spotify's own loudness in Windows' mixer (0..1): set if asked, then read. None: Spotify has no sound session now.
fn spotify_vol(set: Option<f32>) -> Option<f32> {
    let mut got = None;
    sessions(|name, s, _| if name.eq_ignore_ascii_case("spotify") { unsafe {
        if let Some(v) = set { let _ = s.SetMasterVolume(v, std::ptr::null()); }
        if got.is_none() { got = s.GetMasterVolume().ok(); }
    } });
    got
}
fn apps_json() -> String {
    let mut seen: Vec<String> = Vec::new(); let mut out: Vec<String> = Vec::new();
    sessions(|name, v, _| unsafe {
        if seen.iter().any(|n| n == name) { return; }   // a program with several sessions is shown once
        seen.push(name.to_string());
        let level = v.GetMasterVolume().unwrap_or(1.0); let muted = v.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        out.push(format!("{{\"name\":{},\"vol\":{},\"muted\":{muted}}}", crate::json_text(name), (level * 100.0).round() as i32));
    });
    format!("{{\"apps\":[{}]}}", out.join(","))
}
// "C:\...\Spotify.exe" -> "Spotify" (the same name media.ps1 gave, so the page's per-app sliders keep working)
fn process_name(pid: u32) -> Option<String> {
    let path = crate::exe_of(pid)?;
    let file = path.rsplit('\\').next()?;
    Some(file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(file).to_string())
}



#[cfg(test)]
mod tests {
    // a 1 kHz tone lights the band holding 1 kHz, and the bands far from it stay low
    #[test]
    fn tone() {
        let ring: Vec<f32> = (0..super::FFT).map(|i| 0.5 * (std::f32::consts::TAU * 1000.0 * i as f32 / 48000.0).sin()).collect();
        let b = super::bands(&ring, 0, 48000.0, 48, false);
        let want = (48.0 * (1000.0f32 / 40.0).ln() / (16000.0f32 / 40.0).ln()) as usize;
        let top = (0..48).max_by(|&x, &y| b[x].total_cmp(&b[y])).unwrap();
        assert!(top.abs_diff(want) <= 1 && b[top] > 0.8 && b[0] < 0.1 && b[47] < 0.1, "{top} {want} {b:?}");
    }
    // needs DUSKSCAPE_APP, a program making sound now ("ffplay"): what is heard of it alone, of everything, and how long opening takes
    #[test] #[ignore]
    fn live_only() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let app = std::env::var("DUSKSCAPE_APP").unwrap(); let t = std::time::Instant::now(); let pid = super::music_pid(&app); println!("{app}: process {pid}, found in {:?}", t.elapsed());
        for p in [pid, 0] {
            let t = std::time::Instant::now(); let tap = super::open_from(app.clone(), p); println!("open {p}: {:?} {:?}", tap.as_ref().map(|t| (t.ch, t.rate, t.float)).map_err(|e| e.to_string()), t.elapsed());
            let Ok(mut tap) = tap else { continue }; tap.checked += std::time::Duration::from_secs(60); super::TAP.with(|t| *t.borrow_mut() = Some(tap)); // (not looked at again: DUSKSCAPE_APP is not what plays the song)
            for _ in 0..4 { std::thread::sleep(std::time::Duration::from_millis(100)); super::hear(|_| ()); }
            println!("  loudest bands {:?}", super::hear(|tp| { let mut re = tp.ring.clone(); let mut im = vec![0.0; super::FFT]; super::fft(&mut re, &mut im); let mut v: Vec<(i32, i32)> = (4..900).map(|k| ((k as f32 * tp.rate / super::FFT as f32) as i32, (20.0 * ((re[k] * re[k] + im[k] * im[k]).sqrt() * 2.0 / super::FFT as f32).max(1e-9).log10()) as i32)).collect(); v.sort_by_key(|x| -x.1); v.truncate(4); v }));
            super::tap_stop();
        }
    }
    // needs sound playing: cargo test --release live -- --ignored --nocapture
    #[test] #[ignore]
    fn live() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        for _ in 0..12 { std::thread::sleep(std::time::Duration::from_millis(40)); let b = super::spectrum(24); println!("{}", b.iter().map(|v| format!("{:.2}", v)).collect::<Vec<_>>().join(" ")); }
        super::tap_stop();
    }
}
