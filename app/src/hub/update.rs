// The Update button: only ever after a click, and only a file with the owner's stamp on it.
// Beside duskscape-setup.exe on the release page lies duskscape-update.txt (scripts\stamp-update.ps1 makes it): the version, the setup file's size and SHA-256, and a
// signature over those lines (ECDSA P-256) made with the secret key on the owner's USB stick. Its public half is update-key.txt, inside duskscape.exe. So whoever takes over
// the GitHub account can put another file there, but not one this accepts, nor an older version again. A stamp may carry several signatures, one a line, and one by this copy's
// own key is enough: that is how the key can be changed later (sign with the old and the new one) without anybody updating by hand. What was checked is what is written and opened: the setup file, with
// "--update" (ninstall.rs), which keeps data\ and config\apps.json. No key yet, or a copy that setup did not install: the button opens the release page, as before.
use super::{data, system::fetch_up_to, util::hex, J};
use std::sync::{Mutex, Once, OnceLock};
use windows::Win32::Security::Cryptography::{BCryptDestroyKey, BCryptHash, BCryptImportKeyPair, BCryptVerifySignature, BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCRYPT_SHA256_ALG_HANDLE};

const KEY: &str = include_str!("update-key.txt");
const SETUP: &str = "https://github.com/suhlair/duskscape/releases/latest/download/duskscape-setup.exe";
const STAMP: &str = "https://github.com/suhlair/duskscape/releases/latest/download/duskscape-update.txt";
const MOST: usize = 200 << 20;
static NOW: Mutex<&str> = Mutex::new("can"); // "can", "busy" (downloading) or "failed"

fn bytes(h: &str) -> Option<Vec<u8>> { let h = h.trim(); (h.len() % 2 == 0 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| (0..h.len()).step_by(2).filter_map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok()).collect()) }
fn sha256(b: &[u8]) -> Option<[u8; 32]> { let mut o = [0u8; 32]; unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o) }.is_ok().then_some(o) }
fn signed_by(key: &str, text: &[u8], signature: &[u8]) -> bool {
    let (Some(k), Some(sum)) = (bytes(key).filter(|k| k.len() == 64), sha256(text)) else { return false };
    let mut blob = b"ECS1\x20\0\0\0".to_vec(); blob.extend(k); // (Windows' layout of a P-256 public key: its mark, 32, x, y)
    let mut h = BCRYPT_KEY_HANDLE::default();
    unsafe {
        if signature.len() != 64 || BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut h, &blob, 0).is_err() { return false; }
        let ok = BCryptVerifySignature(h, None, &sum, signature, BCRYPT_FLAGS(0)).is_ok(); let _ = BCryptDestroyKey(h); ok
    }
}
// a stamp made with that key, for a newer version than `mine`: the setup file's size and SHA-256
fn check(stamp: &str, key: &str, mine: &str) -> Option<(usize, String)> {
    let (text, signatures) = stamp.split_at(stamp.find("signature ")?);
    if !signatures.lines().filter_map(|l| bytes(l.strip_prefix("signature ")?)).any(|s| signed_by(key, text.as_bytes(), &s)) { return None; }
    let l: Vec<&str> = text.lines().collect();
    let [first, version, size, sum] = l[..] else { return None };
    if first != "duskscape update 1" || super::system::version_of(version.strip_prefix("version ")?)? <= super::system::version_of(mine)? { return None; }
    Some((size.strip_prefix("size ")?.parse().ok().filter(|n| *n <= MOST)?, sum.strip_prefix("sha256 ")?.to_string()))
}
fn is_that(b: &[u8], size: usize, sum: &str) -> bool { b.len() == size && sha256(b).is_some_and(|s| hex(&s) == sum) }

fn can() -> bool { static CAN: OnceLock<bool> = OnceLock::new(); super::rooted() && *CAN.get_or_init(|| KEY.trim().len() == 128 && crate::ninstall::installed(std::path::Path::new(super::root()))) }
fn now() -> &'static str { *NOW.lock().unwrap_or_else(|e| e.into_inner()) }
fn set(to: &'static str) { *NOW.lock().unwrap_or_else(|e| e.into_inner()) = to; super::tell("look"); }
// what the windows show ("updateHow"): "" (only the page), "can", "busy", "failed"
pub fn how() -> J { J::s(if can() { now() } else { "" }) }
// "Update now" was clicked
pub fn start() {
    { let mut n = NOW.lock().unwrap_or_else(|e| e.into_inner()); if !can() || *n == "busy" { return; } *n = "busy"; }
    super::tell("look");
    std::thread::spawn(|| if get().is_none() { set("failed"); } else { std::thread::sleep(std::time::Duration::from_secs(30)); set("can"); }); // (by then setup has closed this duskscape., or said why it could not)
}
fn get() -> Option<()> {
    let (size, sum) = check(&String::from_utf8(fetch_up_to(STAMP, 30, 2048)?).ok()?, KEY, env!("CARGO_PKG_VERSION"))?;
    let setup = fetch_up_to(SETUP, 1200, size).filter(|b| is_that(b, size, &sum))?;
    let dir = data("update"); std::fs::create_dir_all(&dir).ok()?;
    let exe = super::util::join(&[&dir, "duskscape-setup.exe"]); std::fs::write(&exe, setup).ok()?;
    std::process::Command::new(exe).arg("--update").spawn().ok().map(|_| ())
}
// a minute after the start: the setup file that brought this version has ended and can go
pub fn tidy() { static ONCE: Once = Once::new(); ONCE.call_once(|| if now() != "busy" { let _ = std::fs::remove_dir_all(data("update")); }); }

#[cfg(test)]
mod tests {
    use super::*;
    // made by scripts\stamp-update.ps1 with a key that was thrown away, for a "setup file" that says hello
    const TEST_KEY: &str = "9757370cab9b94407d74bc2388a7011e3c5677f020195880934b703d14bb914862424c7a22412a46658c1b4c862928bcc9e8cb7b95f21667919c5e6e2fff2d9a";
    const TEST_STAMP: &str = "duskscape update 1\nversion 9.0.0\nsize 5\nsha256 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824\nsignature ff717bdc4ca7b8a04df3737ba7b4b1e62664a053a298844ae3e164e129bf4d150146fd314636e8d268631a2b5219f6304ddf25094faad261ab4f16b4913a85e5\n";
    #[test]
    fn only_a_stamped_newer_version_is_taken() {
        let (size, sum) = check(TEST_STAMP, TEST_KEY, "1.1.0").expect("the real stamp");
        assert!(is_that(b"hello", size, &sum) && !is_that(b"hullo", size, &sum) && !is_that(b"hello!", size, &sum));
        assert!(check(TEST_STAMP, TEST_KEY, "9.0.0").is_none() && check(TEST_STAMP, TEST_KEY, "9.1.0").is_none(), "the same or an older version");
        assert!(check(&TEST_STAMP.replace("version 9", "version 8"), TEST_KEY, "1.1.0").is_none(), "changed after it was stamped");
        assert!(check(&TEST_STAMP.replace("size 5", "size 6"), TEST_KEY, "1.1.0").is_none());
        let other = if TEST_KEY.starts_with('0') { "1" } else { "0" }.to_string() + &TEST_KEY[1..];
        for key in ["", "zz", &other, &"0".repeat(128)] { assert!(check(TEST_STAMP, key, "1.1.0").is_none(), "{key}"); }
        for bad in ["", "signature ", "duskscape update 1\nsignature 00", &TEST_STAMP[..TEST_STAMP.len() - 10]] { assert!(check(bad, TEST_KEY, "1.1.0").is_none(), "{bad}"); }
    }
    // a release signed with the old and the new key is taken by copies that know either; a signature by somebody else adds nothing
    #[test]
    fn one_signature_by_our_own_key_is_enough() {
        let (text, ours) = TEST_STAMP.split_at(TEST_STAMP.find("signature ").unwrap()); let other = format!("signature {}\n", "1".repeat(128));
        for s in [format!("{text}{other}{ours}"), format!("{text}{ours}{other}"), format!("{text}signature zz\n{ours}")] { assert!(check(&s, TEST_KEY, "1.1.0").is_some(), "{s}"); }
        for s in [format!("{text}{other}"), format!("{text}{other}{other}"), format!("{text}size 9\n{ours}")] { assert!(check(&s, TEST_KEY, "1.1.0").is_none(), "{s}"); }
    }
    #[test]
    fn the_key_inside_is_none_or_whole() { let k = KEY.trim(); assert!(k.is_empty() || bytes(k).is_some_and(|b| b.len() == 64)); }
}
