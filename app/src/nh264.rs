// A plain H.264 video decoded on the graphics card without Windows' own decoder in between: that one keeps five pictures more than the video needs (six of 3 MB at 1920x1080 where two do).
// Only what our own copies are (ncopy.rs) and many downloaded ones: whole frames, 8 bits, 4:2:0, shown in the order they are stored (picture order type 2), the last few looked back at. Anything else,
// also partway: `None`, and Windows' decoder plays it (nwall.rs). The graphics card does the decoding; here only the few numbers it asks for are read (ITU-T H.264; Microsoft's "DXVA for H.264").
use windows::core::{Interface, PCWSTR};
use windows::Win32::Graphics::{Direct3D11::*, Dxgi::{Common::*, IDXGIDevice, DXGI_ADAPTER_DESC, DXGI_ERROR_WAS_STILL_DRAWING}};
use windows::Win32::Media::MediaFoundation::*;
use crate::nwall::mf::{MFCreateDXGISurfaceBuffer, MFCreateSample, MFCreateSourceReaderFromURL}; // (over the ones of the same name above: nwall.rs `mf` says why)

// the numbers in a video's headers, bit by bit (the byte 3 that keeps 0 0 0..3 out of the data taken out first)
struct Bits { b: Vec<u8>, at: usize }
impl Bits {
    fn of(nal: &[u8]) -> Bits { let mut b = Vec::with_capacity(nal.len()); let mut z = 0; for &x in nal { if z >= 2 && x == 3 { z = 0; continue; } z = if x == 0 { z + 1 } else { 0 }; b.push(x); } Bits { b, at: 8 } } // (after the byte that says its kind)
    fn n(&mut self, n: u32) -> Option<u32> { let mut v = 0; for _ in 0..n { v = v << 1 | (*self.b.get(self.at / 8)? >> (7 - self.at % 8) & 1) as u32; self.at += 1; } Some(v) }
    fn on(&mut self) -> Option<bool> { Some(self.n(1)? == 1) }
    fn ue(&mut self) -> Option<u32> { let mut z = 0; while !self.on()? { z += 1; if z > 31 { return None; } } Some((1u32 << z) - 1 + self.n(z)?) }
    fn se(&mut self) -> Option<i32> { let v = self.ue()?; Some(if v & 1 == 1 { (v / 2 + 1) as i32 } else { -((v / 2) as i32) }) }
}
#[derive(Debug, PartialEq, Clone)] struct Sps { level: u32, id: u32, num_bits: u32, refs: u32, mbs: (u32, u32), size: (u32, u32), d8: bool, hd: Option<bool>, full: Option<bool> }
fn sps(nal: &[u8]) -> Option<Sps> {
    let mut b = Bits::of(nal); let profile = b.n(8)?; b.n(8)?; let level = b.n(8)?; let id = b.ue()?;
    match profile { 66 | 77 => {} 100 => { if b.ue()? != 1 || b.ue()? != 0 || b.ue()? != 0 || b.on()? || b.on()? { return None; } } _ => return None } // (High: 4:2:0, 8 bits, no tables of its own)
    let num_bits = b.ue()?; if num_bits > 12 || b.ue()? != 2 { return None; }
    let refs = b.ue()?; if refs > 4 || b.on()? { return None; } let mbs = (b.ue()?.checked_add(1)?, b.ue()?.checked_add(1)?); if !b.on()? || !(11..=256).contains(&mbs.0) || !(9..=256).contains(&mbs.1) || mbs.0 * mbs.1 > 36864 { return None; } let d8 = b.on()?; // (more than 4 to look back at: little to win over Windows' own. Smaller than what `proven` tries, or past 4096x2304, the most H.264 has at level 5.2: cards differ there)
    let mut size = (mbs.0 * 16, mbs.1 * 16); if b.on()? { let (l, r, t, u) = (b.ue()?, b.ue()?, b.ue()?, b.ue()?); if l != 0 || t != 0 || r > 8 || u > 8 { return None; } size = (size.0.checked_sub(r * 2)?, size.1.checked_sub(u * 2)?); }
    let (mut hd, mut full) = (None, None);
    if b.on()? { if b.on()? && b.n(8)? != 1 { return None; } if b.on()? { b.on()?; } // (pixels must be square)
        if b.on()? { b.n(3)?; full = Some(b.on()?); if b.on()? { b.n(8)?; if !matches!(b.n(8)?, 1 | 2 | 6) { return None; } hd = match b.n(8)? { 1 => Some(true), 5 | 6 => Some(false), 2 => None, _ => return None }; } } }
    Some(Sps { level, id, num_bits: num_bits + 4, refs, mbs, size, d8, hd, full })
}
#[derive(Debug, PartialEq, Clone)] struct Pps { id: u32, cabac: bool, order: bool, act: [u32; 2], qp: i32, qs: i32, chroma: [i32; 2], deblock: bool, intra: bool, t8: bool }
fn pps(nal: &[u8], s: &Sps) -> Option<Pps> {
    let mut b = Bits::of(nal); let id = b.ue()?; if b.ue()? != s.id { return None; } let (cabac, order) = (b.on()?, b.on()?); if b.ue()? != 0 { return None; }
    let act = [b.ue()?, b.ue()?]; if b.on()? { return None; } b.n(2)?; let (qp, qs, c, deblock, intra) = (b.se()?, b.se()?, b.se()?, b.on()?, b.on()?); if b.on()? { return None; } // (weighted, or parts stored twice: no)
    let end = b.b.len() * 8 - 1 - b.b.iter().rev().position(|x| *x != 0).map(|z| z * 8 + b.b[b.b.len() - 1 - z].trailing_zeros() as usize)?; // (its last 1 only marks the end)
    let (t8, c2) = if b.at < end { let t = b.on()?; if b.on()? { return None; } (t, b.se()?) } else { (false, c) };
    if act.iter().any(|a| *a > 15) || !(-26..=25).contains(&qp) || !(-26..=25).contains(&qs) || [c, c2].iter().any(|c| !(-12..=12).contains(c)) { return None; } // (the graphics driver is only ever told what the standard allows)
    Some(Pps { id, cabac, order, act, qp, qs, chroma: [c, c2], deblock, intra, t8 })
}
// one slice's: whether the picture stands alone, is looked back at later, its number, whether it only looks at itself, the block it starts at, how many pictures it may look back at
#[derive(Debug, PartialEq, Clone, Copy)] struct Slice { idr: bool, kept: bool, num: u32, own: bool, first: u32, asks: u32 }
fn slice(nal: &[u8], s: &Sps, p: &Pps) -> Option<Slice> {
    let (idr, kept) = (nal[0] & 31 == 5, nal[0] >> 5 & 3 != 0); let mut b = Bits::of(&nal[..nal.len().min(96)]);
    let first = b.ue()?; let kind = b.ue()? % 5; if !matches!(kind, 0 | 2) || b.ue()? != p.id { return None; } let num = b.n(s.num_bits)?; if idr { b.ue()?; if num != 0 || kind != 2 { return None; } }
    let mut asks = 0; if kind == 0 { asks = p.act[0] + 1; if b.on()? { asks = b.ue()?.checked_add(1)?; } if b.on()? { loop { match b.ue()? { 0 | 1 => { b.ue()?; } 3 => break, _ => return None } } } }
    if kept { if idr { b.on()?; } if b.on()? { return None; } } // (kept for long, or let go out of turn: no)
    Some(Slice { idr, kept, num, own: kind == 2, first, asks })
}
// the pieces of one stored picture: where each starts (its 0 0 1) and ends
pub fn nals(b: &[u8]) -> Vec<(usize, usize)> {
    let mut at: Vec<usize> = vec![]; let mut i = 0; while i + 3 < b.len() { if b[i + 2] > 1 { i += 3; } else if b[i] == 0 && b[i + 1] == 0 && b[i + 2] == 1 { at.push(i); i += 3; } else { i += 1; } }
    (0..at.len()).map(|n| { let mut e = at.get(n + 1).copied().unwrap_or(b.len()); while e > at[n] + 4 && b[e - 1] == 0 { e -= 1; } (at[n], e) }).filter(|(a, e)| *e > a + 3).collect() // (two starts in a row, in a damaged file: nothing between them)
}

// what the graphics card is told of each picture (DXVA_PicParams_H264)
#[repr(C, packed)] #[derive(Clone, Copy)]
struct Pic { mbs: [u16; 2], cur: u8, refs: u8, bits: u16, depth: [u8; 2], r16: u16, report: u32, list: [u8; 16], order: [i32; 2], orders: [[i32; 2]; 16], qs: i8, chroma: [i8; 2], go_on: u8, qp: i8, act: [u8; 2], r8a: u8, nums: [u16; 16], used: u32, missing: u16, num: u16,
    num_bits4: u8, order_type: u8, lsb4: u8, zero: u8, d8: u8, cabac: u8, order_there: u8, groups: u8, group_type: u8, deblock: u8, twice: u8, r8b: u8, change: u16, map: [u8; 810] }
const _: () = assert!(std::mem::size_of::<Pic>() == 1040);

// a plain video as far as it was read, with nothing of the graphics card in it: a file may come from anyone, so all of its checks are here, where a test can feed it broken ones
struct Plain { heads: (Vec<u8>, Vec<u8>), s: Sps, p: Pps, back: Vec<(usize, u32, i32)>, num: u32, turns: i32, n: u32, shown: Option<usize> } // (back: the pictures looked back at: where, number, order. shown: the one the windows draw, never decoded over)
struct Told { at: usize, pic: Pic, cuts: Vec<u8>, data: Vec<u8> } // one picture for the card: which of ours it goes into, its numbers, where its slices are, the slices
pub struct Own { pub pics: ID3D11Texture2D, pub hd: Option<bool>, pub full: Option<bool>, vc: ID3D11VideoContext, dec: ID3D11VideoDecoder, to: Vec<ID3D11VideoDecoderOutputView>, v: Plain, pub drawable: bool, pub at: usize } // (drawable: the windows can draw from its pictures where they are; at: the one decoded last)
static LOST: std::sync::Mutex<(u32, Option<std::time::Instant>)> = std::sync::Mutex::new((0, None)); // (how often the graphics card was reset under a video decoded here, each within ten minutes of the last, and when: were that our doing, it would go on for ever)
fn lost_again(n: u32, since: Option<std::time::Duration>) -> u32 { match since.map(|s| s.as_millis()) { Some(0..=999) => n, Some(1000..=600_000) => n + 1, _ => 1 } } // (two videos lost at once: one reset)
impl Drop for Own { fn drop(&mut self) { if self.lost() { let mut l = LOST.lock().unwrap_or_else(|e| e.into_inner()); let n = lost_again(l.0, l.1.map(|t| t.elapsed())); if n != l.0 || n == 1 && l.1.is_none_or(|t| t.elapsed().as_secs() > 600) { *l = (n, Some(std::time::Instant::now())); } } } }
impl Plain {
    fn of(h: &[u8]) -> Option<Plain> {
        let head = |k: u8| { let mut it = nals(h).into_iter().map(|(a, e)| h[a + 3..e].to_vec()).filter(|n| n[0] & 31 == k); it.next().filter(|_| it.next().is_none()) }; let heads = (head(7)?, head(8)?); let s = sps(&heads.0)?; let p = pps(&heads.1, &s)?;
        Some(Plain { heads, s, p, back: vec![], num: 0, turns: 0, n: 0, shown: None })
    }
    // the next stored picture. None: not of the plain kind after all, or broken
    fn next(&mut self, b: &[u8]) -> Option<Told> {
        let (mut data, mut cuts, mut head) = (Vec::with_capacity(b.len() + 128), vec![], None::<Slice>);
        for (a, e) in nals(b) { let n = &b[a + 3..e]; match n[0] & 31 {
            7 if n != self.heads.0 => return None, 8 if n != self.heads.1 => return None, 2..=4 => return None, // (other headers partway: another video joined on)
            1 | 5 => { let s = slice(n, &self.s, &self.p)?; if head.map_or(s.first != 0, |h| (h.idr, h.kept, h.num) != (s.idr, s.kept, s.num) || s.first <= h.first) || s.first >= self.s.mbs.0 * self.s.mbs.1 { return None; } head = Some(Slice { own: s.own && head.map_or(true, |h| h.own), asks: s.asks.max(head.map_or(0, |h| h.asks)), ..s }); cuts.push((data.len() as u32, (e - a) as u32)); data.extend_from_slice(&b[a..e]); }
            _ => {} } }
        let h = head?; while data.len() % 128 != 0 { data.push(0); } let full = data.len() as u32; if let Some(c) = cuts.last_mut() { c.1 = full - c.0; } // (the card reads in steps of 128)
        let round = 1u32 << self.s.num_bits;
        if h.idr { self.back.clear(); self.turns = 0; } else { if h.num != self.num && h.num != (self.num + 1) % round { self.back.clear(); } if self.back.is_empty() && !h.own { return None; } if h.num < self.num { self.turns += round as i32; } if h.asks as usize > self.back.len() || self.turns > 1 << 28 { return None; } } // (one missing: only a picture that looks at itself can go on from there. One that may look at pictures that aren't there: Windows knows what to show then)
        self.num = h.num; let order = (2 * (self.turns + h.num as i32) - !h.kept as i32).max(0); let at = (0..=self.s.refs as usize).find(|i| self.shown != Some(*i) && self.back.iter().all(|b| b.0 != *i))?; self.n = self.n.wrapping_add(1).max(1);
        let (s, p) = (&self.s, &self.p); let mut pic: Pic = unsafe { std::mem::zeroed() };
        pic.mbs = [s.mbs.0 as u16 - 1, s.mbs.1 as u16 - 1]; pic.cur = at as u8; pic.refs = s.refs as u8; pic.r16 = 3; pic.report = self.n; pic.list = [255; 16]; pic.order = [order; 2]; pic.go_on = 1;
        pic.bits = 1 << 4 | (h.kept as u16) << 6 | (p.intra as u16) << 7 | 1 << 11 | 1 << 12 | (p.t8 as u16) << 13 | ((s.level >= 31) as u16) << 14 | (h.own as u16) << 15;
        for (i, b) in self.back.iter().rev().enumerate() { pic.list[i] = b.0 as u8; let (mut o, mut n) = (pic.orders, pic.nums); o[i] = [b.2; 2]; n[i] = b.1 as u16; (pic.orders, pic.nums) = (o, n); pic.used |= 3 << (2 * i); }
        pic.qs = p.qs as i8; pic.qp = p.qp as i8; pic.chroma = p.chroma.map(|c| c as i8); pic.act = p.act.map(|a| a as u8); pic.num = h.num as u16; pic.num_bits4 = s.num_bits as u8 - 4; pic.order_type = 2; pic.d8 = s.d8 as u8; pic.cabac = p.cabac as u8; pic.order_there = p.order as u8; pic.deblock = p.deblock as u8;
        let mut told = Vec::with_capacity(cuts.len() * 10); for c in &cuts { told.extend_from_slice(&c.0.to_le_bytes()); told.extend_from_slice(&c.1.to_le_bytes()); told.extend_from_slice(&[0, 0]); } // (DXVA_Slice_H264_Short)
        if h.kept { self.back.push((at, h.num, order)); if self.back.len() > self.s.refs as usize { self.back.remove(0); } }
        Some(Told { at, pic, cuts: told, data })
    }
}
const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
// how the card is to decode, of the ways it offers: it reads the slices itself (2), and they come to it as they are, not scrambled as a protected film's (a driver lists both, in any order)
pub unsafe fn way(vd: &ID3D11VideoDevice, of: &D3D11_VIDEO_DECODER_DESC) -> Option<D3D11_VIDEO_DECODER_CONFIG> {
    (0..vd.GetVideoDecoderConfigCount(of).ok()?).find_map(|i| { let mut c = D3D11_VIDEO_DECODER_CONFIG::default(); vd.GetVideoDecoderConfig(of, i, &mut c).ok()?; (c.ConfigBitstreamRaw == 2 && c.guidConfigBitstreamEncryption == DXVA2_NoEncrypt).then_some(c) })
}
impl Own {
    // the video, its stored pictures read one by one, and what decodes them
    pub unsafe fn open(path: &str, drawable: bool, card: impl FnOnce() -> Option<ID3D11Device>) -> Option<(IMFSourceReader, Own)> {
        if LOST.lock().unwrap_or_else(|e| e.into_inner()).0 > 2 { return None; } let (r, v) = Own::read(path)?; let dev = card()?; if !proven(&dev) { return None; } Some((r, Own::on(&dev, v, drawable)?))
    }
    unsafe fn read(path: &str) -> Option<(IMFSourceReader, Plain)> {
        let r = match crate::nmp4::open(path) { Some(r) => r, None => MFCreateSourceReaderFromURL(PCWSTR(crate::wide(path).as_ptr()), None).ok()? }; r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).ok()?; r.SetStreamSelection(V, true).ok()?;
        let own = r.GetNativeMediaType(V, 0).ok()?; if own.GetGUID(&MF_MT_SUBTYPE).ok()? != MFVideoFormat_H264 { return None; }
        let mut h = vec![0u8; own.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).ok()? as usize]; own.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut h, None).ok()?;
        let v = Plain::of(&h)?; (own.GetUINT64(&MF_MT_FRAME_SIZE).ok()? == (v.s.size.0 as u64) << 32 | v.s.size.1 as u64).then_some((r, v))
    }
    unsafe fn on(dev: &ID3D11Device, v: Plain, drawable: bool) -> Option<Own> {
        let s = &v.s; let vd: ID3D11VideoDevice = dev.cast().ok()?; let guid = D3D11_DECODER_PROFILE_H264_VLD_NOFGT; let (w, h) = (s.mbs.0 * 16, s.mbs.1 * 16); if !vd.CheckVideoDecoderFormat(&guid, DXGI_FORMAT_NV12).ok()?.as_bool() { return None; }
        let desc = D3D11_VIDEO_DECODER_DESC { Guid: guid, SampleWidth: w, SampleHeight: h, OutputFormat: DXGI_FORMAT_NV12 };
        let how = way(&vd, &desc)?;
        let n = s.refs + 1; let d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: n, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_DECODER.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, CPUAccessFlags: 0, MiscFlags: 0 };
        let mut t = None; let drawable = drawable && dev.CreateTexture2D(&d, None, Some(&mut t)).is_ok(); if !drawable { t = None; dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { BindFlags: D3D11_BIND_DECODER.0 as u32, ..d }, None, Some(&mut t)).ok()?; } let pics = t?; // (not every card can)
        let to = (0..n).map(|i| { let mut v = None; let mut d = D3D11_VIDEO_DECODER_OUTPUT_VIEW_DESC { DecodeProfile: guid, ViewDimension: D3D11_VDOV_DIMENSION_TEXTURE2D, ..Default::default() }; d.Anonymous.Texture2D.ArraySlice = i; vd.CreateVideoDecoderOutputView(&pics, &d, Some(&mut v)).ok()?; v }).collect::<Option<Vec<_>>>()?;
        let dec = vd.CreateVideoDecoder(&desc, &how).ok()?; let vc = dev.GetImmediateContext().ok()?.cast().ok()?;
        Some(Own { pics, hd: s.hd, full: s.full, vc, dec, to, v, drawable, at: 0 })
    }
    // one stored picture decoded, handed on as Windows' decoder would: a sample that is a place on the graphics card. None: not of the plain kind after all, or the card failed
    pub unsafe fn decode(&mut self, from: &IMFSample) -> Option<IMFSample> {
        let buf = from.ConvertToContiguousBuffer().ok()?; let (mut p, mut len) = (std::ptr::null_mut(), 0u32); buf.Lock(&mut p, None, Some(&mut len)).ok()?;
        let at = if p.is_null() { None } else { self.picture(std::slice::from_raw_parts(p, len as usize)) }; let _ = buf.Unlock(); self.at = at?;
        let s = MFCreateSample().ok()?; s.AddBuffer(&MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, &self.pics, self.at as u32, false).ok()?).ok()?; Some(s)
    }
    // the next picture may have nowhere to go: all are looked back at, or shown (as when some are decoded and passed over)
    pub fn full(&self) -> bool { self.v.shown.is_some() && (0..self.to.len()).all(|i| self.v.shown == Some(i) || self.v.back.iter().any(|b| b.0 == i)) }
    pub fn show(&mut self, at: Option<usize>) { self.v.shown = at; }
    pub fn lost(&self) -> bool { unsafe { self.pics.GetDevice().map_or(true, |d| d.GetDeviceRemovedReason().is_err()) } }
    unsafe fn picture(&mut self, b: &[u8]) -> Option<usize> {
        let t = self.v.next(b)?; let (at, pic) = (t.at, &t.pic);
        let mut tries = 0; while let Err(e) = self.vc.DecoderBeginFrame(&self.dec, &self.to[at], 0, None) { tries += 1; if tries > 50 || !matches!(e.code().0 as u32, 0x8000000A | 0x887A000A) { return None; } std::thread::sleep(std::time::Duration::from_millis(1)); } // (still busy with the ones before)
        let give = |kind, b: &[u8]| -> Option<D3D11_VIDEO_DECODER_BUFFER_DESC> { let (mut size, mut p) = (0u32, std::ptr::null_mut()); self.vc.GetDecoderBuffer(&self.dec, kind, &mut size, &mut p).ok()?; let fits = !p.is_null() && size as usize >= b.len(); if fits { std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); }
            self.vc.ReleaseDecoderBuffer(&self.dec, kind).ok()?; fits.then(|| D3D11_VIDEO_DECODER_BUFFER_DESC { BufferType: kind, DataSize: b.len() as u32, ..Default::default() }) };
        let mbs = self.v.s.mbs.0 * self.v.s.mbs.1; let bufs = (|| { let mut v = [give(D3D11_VIDEO_DECODER_BUFFER_PICTURE_PARAMETERS, std::slice::from_raw_parts(pic as *const Pic as *const u8, std::mem::size_of::<Pic>()))?, give(D3D11_VIDEO_DECODER_BUFFER_INVERSE_QUANTIZATION_MATRIX, &[16; 224])?,
            give(D3D11_VIDEO_DECODER_BUFFER_SLICE_CONTROL, &t.cuts)?, give(D3D11_VIDEO_DECODER_BUFFER_BITSTREAM, &t.data)?]; v[2].NumMBsInBuffer = mbs; v[3].NumMBsInBuffer = mbs; Some(v) })();
        let sent = bufs.is_some_and(|v| self.vc.SubmitDecoderBuffers(&self.dec, &v).is_ok()); if self.vc.DecoderEndFrame(&self.dec).is_err() || !sent { return None; }
        Some(at)
    }
}

// Does this graphics card decode right with so few pictures? Only NVIDIA's could be tried. What an H.264 video looks like is laid down to the last bit, so two tiny made-up ones (10 pictures each; app\src\proof-*.h264, by x264 from ffmpeg's test picture:
// a as our own copies are, one picture looked back at; b the older kind, three, in several slices) must give the sums ffmpeg's own decoder gives. Asked by the player's thread, before its first video: 11 ms in all.
// It leaves 10 to 15 MB with the graphics driver, at the very moment a start needs most: so a yes is remembered (data\video-card.txt) until the card, its driver, the clips or duskscape. is another. A no, or no answer: asked again at the next start. No: Windows' decoder plays every video, as before
const CLIPS: [(&[u8], u64); 2] = [(include_bytes!("proof-a.h264"), 0x36828f0f974de824), (include_bytes!("proof-b.h264"), 0xd55615199c701844)];
static PROVEN: std::sync::Mutex<Vec<((u32, i32, i64), bool)>> = std::sync::Mutex::new(vec![]);
unsafe fn proven(dev: &ID3D11Device) -> bool {
    let Some((of, driver)) = (|| { let a = dev.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?; Some((a.GetDesc().ok()?, a.CheckInterfaceSupport(&IDXGIDevice::IID).unwrap_or(0))) })() else { return false }; let card = (of.AdapterLuid.LowPart, of.AdapterLuid.HighPart, driver);
    let mut known = PROVEN.lock().unwrap_or_else(|e| e.into_inner()); if let Some(k) = known.iter().find(|k| k.0 == card) { return k.1; } // (held meanwhile: a second video waits for the answer)
    let (file, yes) = ((driver != 0 && crate::hub::rooted() && !cfg!(test)).then(|| crate::hub::data("video-card.txt")), a_yes(&of, driver)); if file.as_ref().is_some_and(|f| said(f, &yes)) { known.push((card, true)); return true; } // (0: a driver that doesn't say which it is. Not rooted: a snapshot, which has no data folder)
    for c in CLIPS { match sum(dev, c.0) { Some(s) if s == c.1 => {} None => return false, _ => { known.push((card, false)); return false; } } } known.push((card, true)); if let Some(f) = file { crate::hub::util::write_safe_fast(&f, &yes); } true // (no answer, the card was busy or reset: asked again at the next video)
}
// what a yes was said to: the card, its driver, the sums and this version. Remembered only as exactly this text: anything else in the file is no answer
fn a_yes(c: &DXGI_ADAPTER_DESC, driver: i64) -> String { format!("{:x} {:x} {:x} {:x} driver {driver:x} sums {:x} {:x} version {}\n", c.VendorId, c.DeviceId, c.SubSysId, c.Revision, CLIPS[0].1, CLIPS[1].1, env!("CARGO_PKG_VERSION")) }
fn said(file: &str, yes: &str) -> bool { crate::hub::util::read_max(file, 500).is_some_and(|b| b == yes.as_bytes()) }
// every pixel of a clip's pictures as decoded on `dev`, in one number (FNV-1a)
unsafe fn sum(dev: &ID3D11Device, clip: &[u8]) -> Option<u64> {
    let mut o = Own::on(dev, Plain::of(clip)?, true)?; let (w, h) = o.v.s.size; let cx = dev.GetImmediateContext().ok()?;
    let mut from: Vec<usize> = nals(clip).into_iter().filter(|(a, e)| matches!(clip[a + 3] & 31, 1 | 5) && e - a > 4 && clip[a + 4] > 127).map(|n| n.0).collect(); *from.first_mut()? = 0; from.push(clip.len()); // (a slice from block 0 starts a picture)
    let d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0 };
    let mut out = vec![]; for c in from.windows(2) { let at = o.picture(&clip[c[0]..c[1]])?; let mut t = None; dev.CreateTexture2D(&d, None, Some(&mut t)).ok()?; let t = t?; cx.CopySubresourceRegion(&t, 0, 0, 0, 0, &o.pics, at as u32, None); out.push(t); } cx.Flush(); // (NV12 pictures to read back can't be made in one piece)
    let (mut all, end) = (0xcbf29ce484222325u64, std::time::Instant::now() + std::time::Duration::from_secs(2));
    for t in &out { let mut m = D3D11_MAPPED_SUBRESOURCE::default(); while let Err(e) = cx.Map(t, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut m)) { if e.code() != DXGI_ERROR_WAS_STILL_DRAWING || std::time::Instant::now() > end { return None; } std::thread::sleep(std::time::Duration::from_millis(1)); } // (never waited for inside the call: the windows draw on this connection too)
        for y in 0..(h * 3 / 2) as usize { for x in std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w as usize) { all = (all ^ *x as u64).wrapping_mul(0x100000001b3); } } cx.Unmap(t, 0); }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
    #[test]
    fn a_plain_videos_headers_are_read() { // (from a copy ncopy.rs made: 1920x1080, one picture looked back at, BT.709, 16..235)
        let s = sps(&hex("6764002aac2b403c0113f2e02d4040405000003e80001d4c00f1c2aa")).unwrap(); assert_eq!(s, Sps { level: 42, id: 0, num_bits: 8, refs: 1, mbs: (120, 68), size: (1920, 1080), d8: true, hd: Some(true), full: Some(false) });
        let p = pps(&hex("68ee3cb0"), &s).unwrap(); assert_eq!(p, Pps { id: 0, cabac: true, order: false, act: [0, 0], qp: 0, qs: 0, chroma: [0, 0], deblock: true, intra: false, t8: true });
        assert_eq!(slice(&hex("65b80404bfdbb56e62d6b14e8e555cf2"), &s, &p), Some(Slice { idr: true, kept: true, num: 0, own: true, first: 0, asks: 0 }));
        for (h, num) in [("61e022097ffea99c69e0f8ceaf5944dd", 1), ("61e042097ffea99754a9dd978a97a947", 2)] { assert_eq!(slice(&hex(h), &s, &p), Some(Slice { idr: false, kept: true, num, own: false, first: 0, asks: 1 })); }
        assert_eq!(sps(&hex("6764002aacd940780227e5c044000003000400000301e03c60c658")), None); // (its pictures stored in another order than shown)
        for n in 0..28 { let _ = sps(&hex("6764002aac2b403c0113f2e02d4040405000003e80001d4c00f1c2aa")[..n.max(1)]); }
        assert_eq!(pps(&hex("68ef03bcb0"), &sps(&hex("6764002aacb403c0113f2e02d4040405000003000100000300780f1832a0")).unwrap()), None); // (pictures weighted against each other)
    }
    #[test]
    fn a_stored_picture_falls_into_its_pieces() {
        let b = [0, 0, 0, 1, 9, 16, 0, 0, 0, 1, 0x67, 1, 0, 0, 3, 1, 0, 0, 1, 0x65, 7, 7]; let n: Vec<&[u8]> = nals(&b).into_iter().map(|(a, e)| &b[a + 3..e]).collect(); assert_eq!(n, [&[9u8, 16][..], &[0x67, 1, 0, 0, 3, 1], &[0x65, 7, 7]]);
        assert!(nals(&[]).is_empty() && nals(&[0, 0, 1]).is_empty()); assert_eq!(nals(&[0, 0, 1, 0, 0, 1, 0x65, 7]), [(3, 8)]); assert_eq!(Bits::of(&[0x67, 0, 0, 3, 1]).n(24), Some(1));
    }
    // only a yes to the very same question counts: not to another card, driver or its next version, nor a file that is damaged, cut short, too long or not there
    #[test]
    fn a_remembered_yes_is_for_this_card_only() {
        let c = DXGI_ADAPTER_DESC { VendorId: 0x10de, DeviceId: 0x2786, SubSysId: 7, Revision: 0xa1, ..Default::default() }; let yes = a_yes(&c, 5); assert!(yes.contains(env!("CARGO_PKG_VERSION")) && CLIPS.iter().all(|c| yes.contains(&format!("{:x}", c.1))));
        let p = std::env::temp_dir().join(format!("duskscape-t-card-{}.txt", std::process::id())); let f = p.to_string_lossy().into_owned(); let is = |b: &[u8]| { std::fs::write(&p, b).unwrap(); said(&f, &yes) };
        assert!(!said(&f, &yes)); assert!(crate::hub::util::write_safe_fast(&f, &yes) && said(&f, &yes)); let b = yes.as_bytes();
        for i in 0..b.len() { let mut x = b.to_vec(); x[i] ^= 1; assert!(!is(&x) && !is(&b[..i]), "{i}"); } assert!(!is(&[b, b"\0"].concat()) && !is(&[&[0xEF, 0xBB, 0xBF], b].concat()) && !is(&vec![0; b.len()]) && !is(&vec![b'a'; 1 << 20]) && is(b));
        for (d, driver) in [(DXGI_ADAPTER_DESC { VendorId: 0x1002, ..c }, 5), (DXGI_ADAPTER_DESC { DeviceId: 1, ..c }, 5), (DXGI_ADAPTER_DESC { SubSysId: 8, ..c }, 5), (DXGI_ADAPTER_DESC { Revision: 0, ..c }, 5), (c, 6)] { assert!(!said(&f, &a_yes(&d, driver))); } let _ = std::fs::remove_file(&p);
    }
    // the pictures of a clip, one by one
    fn pieces(clip: &[u8]) -> Vec<Vec<u8>> { let mut out: Vec<Vec<u8>> = vec![]; for (a, e) in nals(clip) { if matches!(clip[a + 3] & 31, 1 | 5) && clip[a + 4] > 127 || out.is_empty() { out.push(vec![]); } out.last_mut().unwrap().extend_from_slice(&clip[a..e]); } let first = out.remove(0); out[0].splice(0..0, first); out }
    // what the graphics driver would be told holds together, whatever the file said: it only ever points at pictures we have, and into the bytes that go with it
    fn sound(v: &Plain, t: &Told, given: usize) {
        let (p, have) = (t.pic, v.s.refs as u8); let (list, nums, order) = (p.list, p.nums, p.order); assert!(p.cur <= have && p.cur as usize == t.at && p.refs == have && have <= 4 && v.back.len() <= have as usize);
        for i in 0..16 { let there = p.used >> (2 * i) & 3 == 3; assert_eq!(there, list[i] != 255); if there { assert!(list[i] <= have && list[i] != p.cur && (nums[i] as u32) < 1 << (p.num_bits4 + 4)); } }
        let mbs = p.mbs; assert!((10..256).contains(&mbs[0]) && (8..256).contains(&mbs[1]) && p.num_bits4 <= 12 && (-26..=25).contains(&p.qp) && (-26..=25).contains(&p.qs) && p.chroma.iter().all(|c| (-12..=12).contains(c)) && p.act.iter().all(|a| *a < 16) && order[0] >= 0);
        assert!(t.data.len() % 128 == 0 && t.data.len() <= given + 128 && t.cuts.len() % 10 == 0 && t.cuts.len() / 10 <= v.s.mbs.0 as usize * v.s.mbs.1 as usize); let mut end = 0;
        for c in t.cuts.chunks(10) { let n = |i: usize| u32::from_le_bytes(c[i..i + 4].try_into().unwrap()) as usize; assert!(n(0) == end && n(4) > 4 && t.data[n(0)..n(0) + 3] == [0, 0, 1]); end = n(0) + n(4); } assert_eq!(end, t.data.len());
    }
    // broken and hostile videos: bits turned over, cut short, pieces doubled, swapped, left out, or nothing but noise. No panic, no hang, and nothing senseless for the driver (DUSKSCAPE_FUZZ: seconds, for a long one; every run of the same length is the same)
    #[test]
    fn broken_videos_do_no_harm() {
        let clips = CLIPS.map(|c| pieces(c.0)); let end = std::env::var("DUSKSCAPE_FUZZ").ok().and_then(|s| s.parse().ok()).map(|s: u64| std::time::Instant::now() + std::time::Duration::from_secs(s));
        let mut x = 0x9e3779b97f4a7c15u64; let mut any = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) as usize % n.max(1) }; let (mut turn, mut heads, mut told, mut slowest) = (0u64, 0u64, 0u64, 0.0f64);
        while end.map_or(turn < 20_000, |e| turn % 64 != 0 || std::time::Instant::now() < e) { turn += 1; let mut v: Vec<Vec<u8>> = clips[any(2)].clone(); let at = std::time::Instant::now();
            for _ in 0..any(4) + 1 { let i = if any(2) == 0 { 0 } else { any(v.len()) }; let n = v[i].len(); let near = if any(3) == 0 { n } else { 56.min(n) }; let j = any(near); // (mostly the headers: that is what is read here)
                match any(9) { 0..=2 if n > 0 => v[i][j] ^= 1 << any(8), 3 if n > 0 => v[i][j] = [0, 1, 3, 0x65, 0x67, 0x68, 0x80, 0xff][any(8)], 4 => v[i].truncate(j), 5 => { let k = any(v.len()); v.swap(i, k); } 6 => { let k = any(5) + 1; let y: Vec<u8> = (0..k).map(|_| [0, 0, 0, 1, 3, 255][any(6)]).collect(); v[i].splice(j..j, y); }
                    7 => { let e = (j + any(12)).min(n); v[i].drain(j..e); } _ => { let y: Vec<u8> = (0..any(400)).map(|_| any(256) as u8).collect(); if any(2) == 0 { v[i] = y } else { let k = v[i].len(); v[i].splice(j.min(k)..k, y); } } } }
            let Some(mut p) = Plain::of(&if any(3) == 0 { v.concat() } else { v[0].clone() }) else { continue }; heads += 1;
            for b in &v { let Some(t) = p.next(b) else { break }; sound(&p, &t, b.len()); told += 1; } slowest = slowest.max(at.elapsed().as_secs_f64()); }
        println!("{turn} videos, {heads} with headers that were taken, {told} pictures for the driver, the slowest {:.2} ms", slowest * 1000.0); assert!(heads > turn / 10 && told > turn / 10);
        for n in 0..3 { let b: Vec<u8> = [&[0u8, 0, 1][..], &[0, 0, 0], &[0, 0, 1, 1]][n].iter().copied().cycle().take(1 << 20).collect(); let mut p = Plain::of(CLIPS[0].0).unwrap(); let t = std::time::Instant::now(); assert!(p.next(&b).is_none() && t.elapsed().as_secs() < 2); } // (a megabyte of nothing but starts)
    }
    #[test]
    fn resets_far_apart_are_not_ours() { let s = |n| Some(std::time::Duration::from_millis(n)); assert_eq!([lost_again(0, None), lost_again(1, s(500)), lost_again(1, s(2500)), lost_again(2, s(60_000)), lost_again(2, s(5_000_000))], [1, 1, 2, 3, 1]); }
    #[test]
    fn numbers_out_of_range_are_left_to_windows() {
        struct W(Vec<bool>); impl W { fn n(&mut self, v: u32, n: u32) -> &mut W { for i in (0..n).rev() { self.0.push(v >> i & 1 == 1); } self } fn ue(&mut self, v: u32) -> &mut W { let l = 64 - (v as u64 + 1).leading_zeros() - 1; self.n(0, l).n(1, 1).n((v as u64 + 1 - (1u64 << l)) as u32, l) }
            fn nal(&mut self, k: u8) -> Vec<u8> { self.n(1, 1); let mut o = vec![k]; for c in self.0.chunks(8) { o.push(c.iter().enumerate().map(|(i, b)| (*b as u8) << (7 - i)).sum()); } let mut e = vec![]; let mut z = 0; for x in o { if z >= 2 && x < 4 { e.push(3); z = 0; } z = if x == 0 { z + 1 } else { 0 }; e.push(x); } e } }
        let sps_of = |bits: u32, refs: u32, w: u32, h: u32| { let mut b = W(vec![]); b.n(77, 8).n(0, 8).n(40, 8).ue(0).ue(bits).ue(2).ue(refs).n(0, 1).ue(w).ue(h).n(1, 1).n(1, 1).n(0, 1).n(0, 1); b.nal(0x67) };
        let s = sps(&sps_of(4, 1, 119, 67)).unwrap(); assert_eq!((s.num_bits, s.mbs, s.size), (8, (120, 68), (1920, 1088))); assert!(sps(&sps_of(0, 4, 255, 143)).is_some());
        for (bits, refs, w, h) in [(13, 1, 119, 67), (u32::MAX - 1, 1, 119, 67), (u32::MAX - 3, 1, 119, 67), (4, 5, 119, 67), (4, 1, u32::MAX - 1, 67), (4, 1, 65535, 65535), (4, 1, 255, 255), (4, 1, 119, 0), (4, 1, 3, 3)] { assert_eq!(sps(&sps_of(bits, refs, w, h)), None, "{bits} {refs} {w} {h}"); }
        let pps_of = |act: u32, qp: u32, c: u32| { let mut b = W(vec![]); b.ue(0).ue(0).n(0, 2).ue(0).ue(act).ue(0).n(0, 3).ue(qp).ue(0).ue(c).n(4, 3); b.nal(0x68) };
        assert!(pps(&pps_of(0, 0, 0), &s).is_some() && pps(&pps_of(15, 52, 24), &s).is_some()); for (a, q, c) in [(16, 0, 0), (256, 0, 0), (0, 53, 0), (0, 511, 0), (0, 0, 25), (0, 0, u32::MAX - 1)] { assert_eq!(pps(&pps_of(a, q, c), &s), None, "{a} {q} {c}"); }
    }
    // a picture that lost a slice's start, or may look at one that isn't there, is not ours; the clips are, whole
    #[test]
    fn a_picture_with_a_hole_is_left_to_windows() {
        for (c, slices) in [(CLIPS[0].0, 1), (CLIPS[1].0, 3)] { let v = pieces(c); let mut p = Plain::of(c).unwrap(); assert_eq!(v.len(), 10); for b in &v { assert_eq!(p.next(b).unwrap().cuts.len(), slices * 10); }
            let mut p = Plain::of(c).unwrap(); assert!(p.next(&v[1]).is_none()); p.next(&v[0]).unwrap(); assert!(p.next(&v[2]).is_none()); }
        let v = pieces(CLIPS[1].0); let n = nals(&v[1]); let some = |l: &[usize]| l.iter().flat_map(|i| v[1][n[*i].0..n[*i].1].to_vec()).collect::<Vec<u8>>(); for (l, ok) in [(&[0, 1, 2][..], true), (&[1, 2], false), (&[0, 2, 1], false), (&[0, 0, 1, 2], false)] { let mut p = Plain::of(CLIPS[1].0).unwrap(); p.next(&v[0]).unwrap(); assert_eq!(p.next(&some(l)).is_some(), ok, "{l:?}"); }
    }
    // whole video files broken here and there, read through Windows as a real one is, up to what the graphics driver would be told (it is told nothing); DUSKSCAPE_VID: small ones, ";" between; DUSKSCAPE_FUZZ: seconds
    #[test] #[ignore]
    fn broken_files_do_no_harm() { unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap(); let secs = std::env::var("DUSKSCAPE_FUZZ").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
        let files: Vec<Vec<u8>> = std::env::var("DUSKSCAPE_VID").unwrap().split(';').map(|f| std::fs::read(f).unwrap()).collect(); let to = std::env::temp_dir().join(format!("nh264-broken-{}.mp4", std::process::id())); let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        let mut x = 0x2545f4914f6cdd1du64; let mut any = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) as usize % n.max(1) }; let (mut all, mut ours, mut told, mut slowest) = (0, 0, 0u64, 0.0f64);
        while std::time::Instant::now() < end { let mut b = files[any(files.len())].clone(); let moov = b.windows(4).position(|w| w == b"moov").unwrap_or(0); let n = b.len(); // (its table of contents, with the headers in it, more often than the pictures)
            for _ in 0..any(6) + 1 { let j = if any(3) > 0 { moov + any(3000.min(n - moov)) } else { any(n) }; match any(4) { 0 => b[j] = [0, 1, 255, 127][any(4)], 1 => b[j] = any(256) as u8, _ => b[j] ^= 1 << any(8) } } if any(12) == 0 { b.truncate(any(n)); }
            std::fs::write(&to, &b).unwrap(); all += 1; let t = std::time::Instant::now();
            if let Some((r, mut v)) = Own::read(&to.to_string_lossy()) { ours += 1; for _ in 0..40 { let (mut fl, mut s) = (0u32, None::<IMFSample>); if r.ReadSample(V, 0, None, Some(&mut fl), None, Some(&mut s)).is_err() || fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { break; } let Some(s) = s else { continue };
                let Ok(b) = s.ConvertToContiguousBuffer() else { break }; let (mut p, mut len) = (std::ptr::null_mut(), 0u32); b.Lock(&mut p, None, Some(&mut len)).unwrap(); let ok = !p.is_null() && { let g = std::slice::from_raw_parts(p, len as usize); v.next(g).map(|t| sound(&v, &t, g.len())).is_some() }; let _ = b.Unlock(); if !ok { break; } told += 1; } }
            slowest = slowest.max(t.elapsed().as_secs_f64()); }
        let _ = std::fs::remove_file(&to); println!("{all} files, {ours} taken as ours, {told} pictures for the driver, the slowest {:.0} ms", slowest * 1000.0);
    } }
    // this PC's graphics card: what it says of its decoder, whether it decodes the two clips right, how long the question takes and what it leaves; and a card that decodes no video is a plain no
    #[test] #[ignore]
    fn this_card_decodes_right() { unsafe {
        use windows::Win32::Graphics::Direct3D::*; #[link(name = "user32")] extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *const u8) -> isize; }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); let win = crate::gfx::surface(CreateWindowExW(0, crate::wide("STATIC").as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 64, 64, 0, 0, 0, std::ptr::null()), 64, 64, 1.0).unwrap(); let used = || { std::thread::sleep(std::time::Duration::from_millis(300)); crate::gfx::used() };
        let make = |kind, more| { let mut d = None; D3D11CreateDevice(None, kind, Default::default(), more | D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None).unwrap(); d.unwrap() }; let ms = |d: &ID3D11Device| { let t = std::time::Instant::now(); let ok = proven(d); (ok, t.elapsed().as_secs_f64() * 1000.0) };
        let soft: ID3D11Device = make(D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_FLAG(0)); println!("no graphics card (WARP): {:?}", ms(&soft)); assert!(!proven(&soft)); let vd = soft.cast::<ID3D11VideoDevice>(); println!("...asked for video: {:?}, profiles {:?}", vd.is_ok(), vd.map(|v| v.GetVideoDecoderProfileCount())); let v = Plain::of(CLIPS[0].0).unwrap(); assert!(Own::on(&soft, v, true).is_none());
        let a = used(); crate::gfx::warm_video(); let b = used(); let d = crate::gfx::for_video().expect("no video on this card"); let first = ms(&d); let c = used(); crate::gfx::video_done(); let e = used(); println!("{first:?} ms, asked again {:?}; memory {a:.2}, made ready {b:.2}, after the question {c:.2}, tidied {e:.2}", ms(&d)); assert!(first.0);
        let vd: ID3D11VideoDevice = d.cast().unwrap(); for (w, h) in [(176, 144), (1920, 1088), (4096, 2304)] { let of = D3D11_VIDEO_DECODER_DESC { Guid: D3D11_DECODER_PROFILE_H264_VLD_NOFGT, SampleWidth: w, SampleHeight: h, OutputFormat: DXGI_FORMAT_NV12 }; for i in 0..vd.GetVideoDecoderConfigCount(&of).unwrap() { let mut c = D3D11_VIDEO_DECODER_CONFIG::default(); vd.GetVideoDecoderConfig(&of, i, &mut c).unwrap(); println!("{w}x{h}: way {}, open {}, more pictures wanted {}, its own bits {:#x}", c.ConfigBitstreamRaw, c.guidConfigBitstreamEncryption == DXVA2_NoEncrypt, c.ConfigMinRenderTargetBuffCount, c.ConfigDecoderSpecific); } }
        for i in 0..5 { let d: ID3D11Device = make(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT); let t = std::time::Instant::now(); let ok = CLIPS.iter().all(|c| sum(&d, c.0) == Some(c.1)); println!("a new connection, {i}: {ok}, {:.1} ms, once more {:.1}", t.elapsed().as_secs_f64() * 1000.0, { let t = std::time::Instant::now(); CLIPS.iter().for_each(|c| { sum(&d, c.0); }); t.elapsed().as_secs_f64() * 1000.0 }); assert!(ok); }
        let mut p = pieces(CLIPS[0].0); p.remove(9); let less = sum(&d, &p.concat()); assert!(less.is_some() && less != Some(CLIPS[0].1)); drop(win); // (a picture short: another sum)
    } }
}
