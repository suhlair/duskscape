// ---- Small jobs for the hub (these were PowerShell scripts started per request: 0.3-0.5 s and ~40 MB each time) ----
// Each answers as JSON text. The thread that asks must have said it uses COM (hub::com).
//   devices(capture, id)     the plugged-in outputs (or microphones) as [{id,name,active}]. With an id that is one of
//                            them, that one becomes the default first (as picking it in Settings does)
//   recycle_bin(empty)       the Recycle Bin as {count,bytes}; empty: emptied for good first
//   storage(d)               what fills that drive, as a tree of the big folders (and big files) with their sizes
//   procs()                  the file names of the programs running now, in lower case (the hub's playtime count)
use windows::core::{Interface, GUID, HRESULT, IUnknown, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{eCapture, eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

pub fn procs() -> Vec<String> { let mut n: Vec<String> = crate::processes().into_iter().map(|p| p.1).collect(); n.sort(); n.dedup(); n }

// The device's two names, as Windows' own sound settings show them: what it is ("Headphones") - what it is part of ("Realtek(R) Audio").
const DESC: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 2 };
const PART: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb3f8fa53_0004_438e_9003_51a46e139bfc), pid: 6 };

pub fn devices(capture: bool, set: Option<&str>) -> String {
    let flow = if capture { eCapture } else { eRender };
    let mut list: Vec<(String, String)> = vec![];
    let Ok(e) = (unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) }) else { return "[]".into() };
    unsafe {
        if let Ok(all) = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) {
            for i in 0..all.GetCount().unwrap_or(0) {
                let Ok(d) = all.Item(i) else { continue };
                let Some(id) = d.GetId().ok().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }) else { continue };
                let names = d.OpenPropertyStore(STGM_READ).ok().map(|st| {
                    let get = |k: &PROPERTYKEY| st.GetValue(k).map(|v| v.to_string()).unwrap_or_default();
                    format!("{} - {}", get(&DESC), get(&PART))
                }).unwrap_or_default();
                list.push((id, names));
            }
        }
    }
    list.sort_by_key(|d| d.0.to_lowercase()); // a steady order, the same as the old script's
    if let Some(want) = set { if list.iter().any(|d| d.0 == want) { make_default(want); } } // only ever one of the plugged-in devices
    let current = unsafe { e.GetDefaultAudioEndpoint(flow, eConsole) }.ok()
        .and_then(|d| unsafe { d.GetId() }.ok().map(|p| { let s = unsafe { p.to_string() }.unwrap_or_default(); unsafe { CoTaskMemFree(Some(p.0 as _)) }; s }))
        .unwrap_or_default();
    let items: Vec<String> = list.iter().map(|(id, name)| format!("{{\"id\":{},\"name\":{},\"active\":{}}}", crate::json_text(id), crate::json_text(name), *id == current)).collect();
    format!("[{}]", items.join(","))
}

// Windows has no official "set the default device" call; this is the one its own Settings uses (IPolicyConfig). Its
// SetDefaultEndpoint is the 11th call after the three every COM object has, so it is called by its place in the table.
fn make_default(id: &str) {
    const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    unsafe {
        let Ok(unknown) = CoCreateInstance::<_, IUnknown>(&POLICY_CONFIG, None, CLSCTX_ALL) else { return };
        let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
        if unknown.query(&IPOLICY_CONFIG, &mut p).is_err() || p.is_null() { return; }
        let policy = IUnknown::from_raw(p); // let go of it when done
        let table = *(p as *const *const usize);
        let set: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16, i32) -> HRESULT = std::mem::transmute(*table.add(13));
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        for role in 0..3 { let _ = set(policy.as_raw(), wide.as_ptr(), role); } // console, multimedia, communications
    }
}

#[repr(C)]
struct BinInfo { size: u32, bytes: i64, items: i64 }
#[link(name = "shell32", kind = "raw-dylib")]
extern "system" {
    fn SHQueryRecycleBinW(root: *const u16, info: *mut BinInfo) -> i32;
    fn SHEmptyRecycleBinW(hwnd: isize, root: *const u16, flags: u32) -> i32;
}
use crate::{GetCurrentThread, SetThreadPriority};
// The thread that holds this walks the drive at below-normal priority, and goes back to normal when it is dropped (hub threads may be reused).
pub struct BelowNormal;
impl BelowNormal { pub fn new() -> BelowNormal { unsafe { SetThreadPriority(GetCurrentThread(), -1); } BelowNormal } }
impl Drop for BelowNormal { fn drop(&mut self) { unsafe { SetThreadPriority(GetCurrentThread(), 0); } } }
// One file to the Recycle Bin. Windows deletes a file the bin can't take (too big, or the bin is off for that drive) for good
// and says nothing, unless told to warn: 0x4000. 0x4 no progress window, 0x10 no "are you sure", 0x40 the bin. True: the person said no to that warning.
pub fn recycle(file: &str) -> bool {
    use windows::Win32::UI::Shell::{SHFileOperationW, SHFILEOPSTRUCTW};
    let from: Vec<u16> = file.encode_utf16().chain([0, 0]).collect(); // (a list of names, ended by an empty one)
    let mut op = SHFILEOPSTRUCTW { wFunc: 3, pFrom: PCWSTR(from.as_ptr()), fFlags: 0x4 | 0x10 | 0x40 | 0x4000, ..Default::default() }; // 3: delete
    let r = unsafe { SHFileOperationW(&mut op) };
    op.fAnyOperationsAborted.as_bool() || r == 1223 || r == 0x75 // (the two "cancelled" codes)
}
pub fn recycle_bin(empty: bool) -> String {
    unsafe {
        let done = if empty { SHEmptyRecycleBinW(0, std::ptr::null(), 0x7) } else { 0 }; // all drives, no "are you sure", no progress window, no sound (the page asked twice already)
        let mut info = BinInfo { size: std::mem::size_of::<BinInfo>() as u32, bytes: 0, items: 0 };
        SHQueryRecycleBinW(std::ptr::null(), &mut info);
        // emptying: "ok" says whether Windows did it (an already empty bin answers E_UNEXPECTED: that is fine)
        format!("{{\"count\":{},\"bytes\":{}{}}}", info.items, info.bytes, if empty { format!(",\"ok\":{}", done >= 0 || done as u32 == 0x8000FFFF) } else { String::new() })
    }
}

// What fills a drive (System page > Storage > View storage). Every folder's size counts everything inside it, all the way down;
// the answer keeps only folders and files of 256 MB and up, the 14 biggest in each folder, 7 levels deep (the smaller ones
// still count towards their folder's size). Links and junctions to other folders are not followed, so nothing is counted
// twice; folders Windows won't let us read are skipped. read_dir on Windows hands over each entry's size with the name,
// so this is one pass over the drive with no extra look per file (a few seconds to a minute on a full drive).
const BIG: u64 = 256 << 20;
struct Node { name: String, size: u64, file: bool, kids: Vec<Node> }
fn walk(dir: &std::path::Path, name: String, depth: u32) -> Node {
    let (mut size, mut kids) = (0u64, vec![]);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() { continue; }
            if ft.is_dir() {
                let k = walk(&e.path(), e.file_name().to_string_lossy().into_owned(), depth + 1);
                size += k.size;
                if k.size >= BIG && depth < 7 { kids.push(k); }
            } else if let Ok(m) = e.metadata() {
                use std::os::windows::fs::MetadataExt;
                if m.file_attributes() & 0x441000 != 0 { continue; }   // (0x4000 is "encrypted", not a cloud flag) OneDrive online-only files are not on this drive
                size += m.len();
                if m.len() >= BIG { kids.push(Node { name: e.file_name().to_string_lossy().into_owned(), size: m.len(), file: true, kids: vec![] }); }
            }
        }
    }
    kids.sort_by(|a, b| b.size.cmp(&a.size));
    kids.truncate(14);
    Node { name, size, file: false, kids }
}
fn node_json(n: &Node, out: &mut String) {
    out.push_str(&format!("{{\"n\":{},\"s\":{}{}", crate::json_text(&n.name), n.size, if n.file { ",\"f\":1" } else { "" }));
    if !n.kids.is_empty() {
        out.push_str(",\"c\":[");
        for (i, k) in n.kids.iter().enumerate() { if i > 0 { out.push(','); } node_json(k, out); }
        out.push(']');
    }
    out.push('}');
}
pub fn storage(d: char) -> String {
    let _low = BelowNormal::new();
    let root = walk(std::path::Path::new(&format!("{d}:\\")), format!("{d}:"), 0);
    let mut out = String::new();
    node_json(&root, &mut out);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn storage_tree_json() {
        let n = super::Node { name: "C:".into(), size: 5, file: false, kids: vec![super::Node { name: "a\"b".into(), size: 3, file: true, kids: vec![] }] };
        let mut s = String::new(); super::node_json(&n, &mut s);
        assert_eq!(s, r#"{"n":"C:","s":5,"c":[{"n":"a\"b","s":3,"f":1}]}"#);
    }
}
