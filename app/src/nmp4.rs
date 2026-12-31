// An MP4 file's H.264 pictures read straight from the file, one at a time as they are shown: Windows' own reader keeps some 6 MB of the file in memory ahead of the picture, and threads of its own for it.
// It answers as that reader does (IMFSourceReader), so the video player (nwall.rs) and the decoder (nh264.rs) don't know which one they ask. Only the plain kind of file, whole and with its pictures stored in the order they are shown;
// anything else: `None`, and Windows reads it. `reads_as_windows_does` checks that every picture, time and colour comes out the same.
use std::{cell::{Cell, RefCell}, fs::File, os::windows::fs::{FileExt, OpenOptionsExt}};
use windows::core::{implement, OutRef, Ref, Result, BOOL, GUID};
use windows::Win32::{Foundation::{E_FAIL, E_NOTIMPL}, Media::MediaFoundation::*, System::Com::StructuredStorage::PROPVARIANT};
use crate::nwall::mf::{MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample}; // (over the ones of the same name above: nwall.rs `mf` says why)

#[derive(Clone, Copy)] struct Pic { at: u64, time: u32, len: u32 } // (len: its top bit says one can start from this picture)
const KEY: u32 = 1 << 31;
struct Film { pics: Vec<Pic>, scale: u32, size: (u32, u32), rate: (u32, u32), head: Vec<u8>, says: Vec<(GUID, u32)>, most: u32 }
fn be(b: &[u8], at: usize) -> Option<u32> { Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?)) }
// the boxes in a box: what each is called, and what is in it
fn boxes(mut b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> { std::iter::from_fn(move || { let n = be(b, 0)? as usize; let (h, n) = if n == 1 { (16, (be(b, 8)? as usize) << 32 | be(b, 12)? as usize) } else { (8, if n == 0 { b.len() } else { n }) }; let one = (b.get(4..8)?, b.get(h..n)?); b = &b[n..]; Some(one) }) }
fn find<'a>(b: &'a [u8], name: &[u8]) -> Option<&'a [u8]> { boxes(b).find(|x| x.0 == name).map(|x| x.1) }
fn read(moov: &[u8], file: u64) -> Option<Film> {
    if find(moov, b"mvex").is_some() { return None; } // (in pieces, the rest of the list comes later)
    let mut films = boxes(moov).filter(|x| x.0 == b"trak").map(|x| x.1).filter(|t| find(t, b"mdia").and_then(|m| find(m, b"hdlr")).is_some_and(|h| h.get(8..12) == Some(b"vide"))); let trak = films.next()?; if films.next().is_some() { return None; }
    let tkhd = find(trak, b"tkhd")?; let m = if *tkhd.first()? == 1 { 52 } else { 40 }; for i in 0..9 { if be(tkhd, m + i * 4)? != [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000][i] { return None; } } // (turned or moved)
    if let Some(e) = find(trak, b"edts").and_then(|e| find(e, b"elst")) { let new = *e.first()? == 1; if be(e, 4)? != 1 || (if new { be(e, 16)? | be(e, 20)? } else { be(e, 12)? }) != 0 || be(e, if new { 24 } else { 16 })? != 0x10000 { return None; } } // (cut, or begins later)
    let mdia = find(trak, b"mdia")?; let mdhd = find(mdia, b"mdhd")?; let scale = be(mdhd, if *mdhd.first()? == 1 { 20 } else { 12 })?; if scale == 0 { return None; } let stbl = find(find(mdia, b"minf")?, b"stbl")?; if find(stbl, b"ctts").is_some() { return None; }
    let stsd = find(stbl, b"stsd")?; if be(stsd, 4)? != 1 { return None; } let (kind, one) = boxes(stsd.get(8..)?).next()?; if kind != b"avc1" { return None; } let inside = one.get(78..)?;
    let c = find(inside, b"avcC")?; if c.get(4)? & 3 != 3 || c.get(5)? & 31 != 1 { return None; } // (each piece's length in 4 bytes, one of each header)
    let two = |at: usize| Some(u16::from_be_bytes(c.get(at..at + 2)?.try_into().ok()?) as usize); let n = two(6)?; let sps = c.get(8..8 + n)?; if *c.get(8 + n)? != 1 { return None; } let m = two(9 + n)?; let pps = c.get(11 + n..11 + n + m)?;
    let mut head = vec![0, 0, 1]; head.extend_from_slice(sps); head.extend_from_slice(&[0, 0, 1]); head.extend_from_slice(pps);
    let size = be(one, 24)?; let size = (size >> 16, size & 0xffff);
    if find(inside, b"pasp").is_some_and(|p| be(p, 0) != be(p, 4)) || find(inside, b"clap").is_some() { return None; }
    let mut says = vec![(MF_MT_VIDEO_ROTATION, 0)];
    if let Some(p) = find(inside, b"colr") { let kind = p.get(..4)?; if kind != b"nclx" && kind != b"nclc" { return None; } // (colours by a table of their own: Windows knows best)
        match *p.get(9)? { 1 => says.push((MF_MT_YUV_MATRIX, 1)), 5 | 6 => says.push((MF_MT_YUV_MATRIX, 2)), 2 => {} _ => return None } match *p.get(7)? { 1 | 6 => says.push((MF_MT_TRANSFER_FUNCTION, 5)), 2 => {} _ => return None }
        if kind == b"nclx" { says.push((MF_MT_VIDEO_NOMINAL_RANGE, if p.get(10)? & 128 != 0 { 1 } else { 2 })); } }
    let stsz = find(stbl, b"stsz")?; let (all, count) = (be(stsz, 4)?, be(stsz, 8)? as usize); if count == 0 || all == 0 && stsz.len() < 12 + count * 4 || count > 4_000_000 { return None; }
    let (long, starts) = match find(stbl, b"stco") { Some(b) => (false, b), None => (true, find(stbl, b"co64")?) }; let start = |i: usize| if long { Some((be(starts, 8 + i * 8)? as u64) << 32 | be(starts, 12 + i * 8)? as u64) } else { be(starts, 8 + i * 4).map(u64::from) };
    let (stsc, stts) = (find(stbl, b"stsc")?, find(stbl, b"stts")?); let mut pics = Vec::with_capacity(count); let mut most = 0;
    let (mut group, groups) = (0usize, be(stsc, 4)? as usize);
    'all: for chunk in 0..be(starts, 4)? as usize { while group + 1 < groups && be(stsc, 8 + (group + 1) * 12)? as usize <= chunk + 1 { group += 1; }
        let mut at = start(chunk)?; for _ in 0..be(stsc, 12 + group * 12)? { if pics.len() == count { break 'all; } let len = if all > 0 { all } else { be(stsz, 12 + pics.len() * 4)? }; if len == 0 || len > 32 << 20 || at.checked_add(len as u64)? > file { return None; } most = most.max(len); pics.push(Pic { at, time: 0, len }); at += len as u64; } }
    if pics.len() != count { return None; }
    let (mut n, mut time) = (0usize, 0u32); for i in 0..be(stts, 4)? as usize { let step = be(stts, 12 + i * 8)?; for _ in 0..be(stts, 8 + i * 8)? { if n == count { break; } pics[n].time = time; time = time.checked_add(step)?; n += 1; } } if n != count || time == 0 { return None; }
    match find(stbl, b"stss") { Some(b) => for i in 0..be(b, 4)? as usize { pics.get_mut((be(b, 8 + i * 4)? as usize).checked_sub(1)?)?.len |= KEY; }, None => for p in &mut pics { p.len |= KEY; } } if pics[0].len & KEY == 0 { return None; }
    let (mut a, mut b) = (scale as u64 * count as u64, time as u64); while a > u32::MAX as u64 || b > u32::MAX as u64 { a /= 2; b /= 2; } // (frames a second, as a fraction)
    Some(Film { pics, scale, size, rate: (a as u32, b.max(1) as u32), head, says, most })
}

#[implement(IMFSourceReader)] struct Reader { file: File, film: Film, next: Cell<usize>, room: RefCell<Option<IMFMediaBuffer>> } // (room: one picture's bytes, used again for the next: whoever asked has decoded it by then)
fn time(f: &Film, i: usize) -> i64 { (f.pics[i].time as u64 * 10_000_000 / f.scale as u64) as i64 }
pub fn open(path: &str) -> Option<IMFSourceReader> {
    let file = std::fs::OpenOptions::new().read(true).custom_flags(0x0800_0000).open(path).ok()?; let end = file.metadata().ok()?.len(); let mut at = 0u64; // (read from start to end: Windows reads a little ahead by itself)
    let moov = loop { let mut h = [0u8; 16]; file.seek_read(&mut h, at).ok().filter(|n| *n == 16)?; if at == 0 && &h[4..8] != b"ftyp" { return None; } let n = match be(&h, 0)? { 0 => end - at, 1 => (be(&h, 8)? as u64) << 32 | be(&h, 12)? as u64, n => n as u64 }; if n < 8 { return None; }
        if &h[4..8] == b"moov" { if n > 64 << 20 { return None; } let mut b = vec![0u8; n as usize - 8]; let mut got = 0; while got < b.len() { match file.seek_read(&mut b[got..], at + 8 + got as u64) { Ok(n) if n > 0 => got += n, _ => return None } } break b; } at = at.checked_add(n)?; };
    let film = read(&moov, end)?; Some(Reader { file, film, next: Cell::new(0), room: RefCell::new(None) }.into())
}
impl IMFSourceReader_Impl for Reader_Impl {
    fn GetStreamSelection(&self, _: u32) -> Result<BOOL> { Ok(true.into()) }
    fn SetStreamSelection(&self, _: u32, _: BOOL) -> Result<()> { Ok(()) }
    fn GetNativeMediaType(&self, _: u32, _: u32) -> Result<IMFMediaType> { unsafe {
        let (t, f) = (MFCreateMediaType()?, &self.film); t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?; t.SetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &f.head)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, (f.size.0 as u64) << 32 | f.size.1 as u64)?; t.SetUINT64(&MF_MT_FRAME_RATE, (f.rate.0 as u64) << 32 | f.rate.1 as u64)?; for (k, v) in &f.says { t.SetUINT32(k, *v)?; } Ok(t)
    } }
    fn GetCurrentMediaType(&self, s: u32) -> Result<IMFMediaType> { self.GetNativeMediaType(s, 0) }
    fn SetCurrentMediaType(&self, _: u32, _: *const u32, _: Ref<IMFMediaType>) -> Result<()> { Err(E_NOTIMPL.into()) }
    // on from the last picture at or before this time that one can start from
    fn SetCurrentPosition(&self, _: *const GUID, to: *const PROPVARIANT) -> Result<()> { let to = unsafe { (*(*to).Anonymous.Anonymous).Anonymous.hVal }; let p = &self.film.pics; self.next.set((0..p.len()).rev().find(|i| p[*i].len & KEY != 0 && time(&self.film, *i) <= to).unwrap_or(0)); Ok(()) }
    fn ReadSample(&self, _: u32, _: u32, _: *mut u32, flags: *mut u32, at: *mut i64, sample: OutRef<IMFSample>) -> Result<()> { unsafe {
        let i = self.next.get(); let Some(p) = self.film.pics.get(i) else { if !flags.is_null() { *flags = MF_SOURCE_READERF_ENDOFSTREAM.0 as u32; } return sample.write(None); };
        let (mut room, len) = (self.room.borrow_mut(), (p.len & !KEY) as usize); if room.is_none() { *room = Some(MFCreateMemoryBuffer(self.film.most)?); } let buf = room.as_ref().unwrap();
        let (mut b, mut got) = (std::ptr::null_mut(), 0); buf.Lock(&mut b, None, None)?; let b = std::slice::from_raw_parts_mut(b, len);
        while got < len { match self.file.seek_read(&mut b[got..], p.at + got as u64) { Ok(n) if n > 0 => got += n, _ => break } }
        let mut n = 0; while n + 4 <= got { let next = be(b, n).map_or(0, |x| x as usize); b[n..n + 4].copy_from_slice(&[0, 0, 0, 1]); n = n.saturating_add(4).saturating_add(next); } // (each piece begins with its length: with the mark a decoder looks for instead)
        buf.Unlock()?; if got < len || n != len { return Err(E_FAIL.into()); } buf.SetCurrentLength(len as u32)?;
        let s = MFCreateSample()?; s.AddBuffer(buf)?; let t = time(&self.film, i); s.SetSampleTime(t)?; if !flags.is_null() { *flags = 0; } if !at.is_null() { *at = t; } self.next.set(i + 1); sample.write(Some(s))
    } }
    fn Flush(&self, _: u32) -> Result<()> { Ok(()) }
    fn GetServiceForStream(&self, _: u32, _: *const GUID, _: *const GUID, _: *mut *mut core::ffi::c_void) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn GetPresentationAttribute(&self, _: u32, _: *const GUID) -> Result<PROPVARIANT> { Err(E_NOTIMPL.into()) }
}

#[cfg(test)]
mod tests {
    use super::*; use windows::core::PCWSTR;
    const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    fn bx(name: &[u8], b: &[u8]) -> Vec<u8> { let mut v = (b.len() as u32 + 8).to_be_bytes().to_vec(); v.extend_from_slice(name); v.extend_from_slice(b); v }
    fn nums(n: &[u32]) -> Vec<u8> { n.iter().flat_map(|n| n.to_be_bytes()).collect() }
    // a small made-up film: 5 pictures of 10, 20.. bytes in two chunks (3 and 2), 60 a second, one can start from the 1st and 4th
    fn film(more: &[u8]) -> Vec<u8> {
        let avcc = bx(b"avcC", &[1, 100, 0, 42, 255, 225, 0, 2, 0x67, 1, 1, 0, 1, 0x68]); let mut one = vec![0u8; 78]; one[24..28].copy_from_slice(&[7, 128, 4, 56]); one.extend(avcc); one.extend(bx(b"colr", b"nclx\0\x01\0\x01\0\x01\0")); let mut stsd = nums(&[0, 1]); stsd.extend(bx(b"avc1", &one));
        let stbl = [bx(b"stsd", &stsd), bx(b"stts", &nums(&[0, 1, 5, 1000])), bx(b"stss", &nums(&[0, 2, 1, 4])), bx(b"stsc", &nums(&[0, 2, 1, 3, 1, 2, 2, 1])), bx(b"stsz", &nums(&[0, 0, 5, 10, 20, 30, 40, 50])), bx(b"stco", &nums(&[0, 2, 100, 500])), more.to_vec()].concat();
        let mdia = [bx(b"hdlr", b"\0\0\0\0\0\0\0\0vide"), bx(b"mdhd", &nums(&[0, 0, 0, 60000, 5000])), bx(b"minf", &bx(b"stbl", &stbl))].concat(); let mut tkhd = nums(&[0; 10]); tkhd.extend(nums(&[0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000, 0, 0]));
        bx(b"trak", &[bx(b"tkhd", &tkhd), bx(b"mdia", &mdia)].concat())
    }
    #[test]
    fn a_plain_films_list_is_read() {
        let f = read(&film(b""), 1000).unwrap(); let p: Vec<_> = f.pics.iter().map(|p| (p.at, p.len & !KEY, p.len & KEY != 0, p.time)).collect();
        assert_eq!(p, [(100, 10, true, 0), (110, 20, false, 1000), (130, 30, false, 2000), (500, 40, true, 3000), (540, 50, false, 4000)]);
        assert_eq!((f.size, f.rate, f.most, &f.head[..]), ((1920, 1080), (300000, 5000), 50, &[0, 0, 1, 0x67, 1, 0, 0, 1, 0x68][..])); assert_eq!(time(&f, 1), 166_666);
        assert!(read(&film(b""), 589).is_none()); assert!(read(&film(&bx(b"ctts", &nums(&[0, 0]))), 1000).is_none()); // (cut short; shown in another order than stored)
        let whole = film(b""); for n in 0..whole.len() { let _ = read(&whole[..n], 1000); let mut b = whole.clone(); b[n] ^= 0xff; let _ = read(&b, 1000); } // (a broken file never ends duskscape.)
    }
    // (Windows also puts the headers in front of some pictures again; the decoder knows them already)
    // every picture, its time, what is said of it, and where it goes on from: as Windows' own reader (DUSKSCAPE_VID: files, ";" between): cargo test --release reads_as_windows_does -- --ignored --nocapture
    #[test] #[ignore]
    fn reads_as_windows_does() { unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
        let next = |r: &IMFSourceReader| loop { let (mut fl, mut ts, mut s) = (0u32, 0i64, None::<IMFSample>); r.ReadSample(V, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s)).unwrap(); if fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { return None; }
            if let Some(s) = s { let b = s.ConvertToContiguousBuffer().unwrap(); let (mut p, mut n) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut n)).unwrap(); let v = std::slice::from_raw_parts(p, n as usize); let v: Vec<Vec<u8>> = crate::nh264::nals(v).into_iter().map(|(a, e)| v[a + 3..e].to_vec()).filter(|n| !matches!(n[0] & 31, 7 | 8)).collect(); b.Unlock().unwrap(); return Some((ts, v)); } };
        let mut read = 0; for f in std::env::var("DUSKSCAPE_VID").unwrap().split(';') { let name = f.rsplit(['/', '\\']).next().unwrap(); let Some(b) = open(f) else { println!("{name}: left to Windows' reader"); continue }; read += 1;
            let a = MFCreateSourceReaderFromURL(PCWSTR(crate::wide(f).as_ptr()), None).unwrap(); a.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).unwrap(); a.SetStreamSelection(V, true).unwrap(); let (x, y) = (a.GetNativeMediaType(V, 0).unwrap(), b.GetNativeMediaType(V, 0).unwrap());
            let blob = |t: &IMFMediaType| { let mut h = vec![0u8; t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).unwrap() as usize]; t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut h, None).unwrap(); h }; assert_eq!(blob(&x), blob(&y), "{name}: headers"); assert_eq!(x.GetUINT64(&MF_MT_FRAME_SIZE).unwrap(), y.GetUINT64(&MF_MT_FRAME_SIZE).unwrap());
            let rate = |t: &IMFMediaType| { let r = t.GetUINT64(&MF_MT_FRAME_RATE).unwrap(); (r >> 32) as f64 / (r as u32) as f64 }; let off = (rate(&x) / rate(&y) - 1.0).abs(); assert!(off < 0.01, "{name}: {} and {} a second", rate(&x), rate(&y));
            for (k, dull) in [(MF_MT_YUV_MATRIX, 0), (MF_MT_VIDEO_NOMINAL_RANGE, 0), (MF_MT_TRANSFER_FUNCTION, 0), (MF_MT_VIDEO_ROTATION, 0)] { assert_eq!(x.GetUINT32(&k).unwrap_or(dull), y.GetUINT32(&k).unwrap_or(dull), "{name}: {k:?}"); }
            let (mut n, end) = (0, Cell::new(0i64)); let mut same = |most: usize| for i in 0..most { let (p, q) = (next(&a), next(&b)); assert!(p.as_ref().map(|p| p.0) == q.as_ref().map(|q| q.0), "{name}: picture {i} at {:?} and {:?}", p.map(|p| p.0), q.map(|q| q.0)); assert!(p == q, "{name}: picture {i} is another"); let Some(p) = p else { break }; end.set(end.get().max(p.0)); n += 1; };
            same(usize::MAX); let end = end.get(); let to = |at: i64| { let mut v = PROPVARIANT::default(); (*v.Anonymous.Anonymous).vt = windows::Win32::System::Variant::VT_I8; (*v.Anonymous.Anonymous).Anonymous.hVal = at; v };
            for at in [0, end / 3, end / 7, end * 9 / 10, end] { for r in [&a, &b] { r.SetCurrentPosition(&GUID::zeroed(), &to(at)).unwrap(); } same(40); } println!("{name}: {n} pictures the same"); }
        assert!(read > 0);
    } }
}
