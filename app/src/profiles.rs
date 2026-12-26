// ---- Per-game profiles (Settings > Features > Game profiles; the hub's settings.gameProfiles) ----
// By the game's program name ("valorant.exe", lower case): whose taskbar shows while it runs, whether the Windows-key
// listener is taken away the whole time it runs, and what Game mode closes for it. The tick in main.rs asks here.
use crate::json::J;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

// What ships: Valorant (its anti-cheat, its own fullscreen) gets Windows' own taskbar and no Windows-key listener.
// Also what counts until the settings arrive, and with a hub that sends no profiles: Valorant is never left without it.
const BUILT_IN: &str = r#"{"valorant-win64-shipping.exe":{"name":"Valorant","bar":"windows","winkey":"off","close":[],"closeGlobal":true},"valorant.exe":{"name":"Valorant (launcher)","bar":"windows","winkey":"off","close":[],"closeGlobal":true},"league of legends.exe":{"name":"League of Legends","bar":"windows","winkey":"off","close":[],"closeGlobal":true}}"#;

#[derive(Clone, Debug, PartialEq)]
pub struct Profile { pub exe: String, pub bar: String, pub key_off: bool, pub close: Vec<String>, pub close_global: bool }
// what the profiled games running right now ask for: bar "windows" or "none" ("" = duskscape.'s as usual), no Windows-key listener
#[derive(Default, Debug, PartialEq)]
pub struct Open { pub bar: &'static str, pub key_off: bool }

static LIST: Mutex<Option<Vec<Profile>>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);

// the profiles in these settings, as the hub keeps them: {"game.exe": {name, bar, winkey, close, closeGlobal}}
pub fn saved(s: &J) -> J { match s.get("gameProfiles") { J::Obj(o) => J::Obj(o.clone()), _ => J::parse(BUILT_IN) } }
fn parse(j: &J) -> Vec<Profile> {
    let J::Obj(o) = j else { return vec![] };
    o.iter().map(|(exe, p)| Profile { exe: exe.to_lowercase(), bar: p.get("bar").str().to_string(), key_off: p.get("winkey").str() == "off",        close: p.get("close").arr().iter().map(|n| n.str().to_lowercase()).filter(|n| !n.is_empty()).collect(), close_global: p.get("closeGlobal") != &J::Bool(false) }).collect()
}
fn list() -> Vec<Profile> { LIST.lock().unwrap().clone().unwrap_or_else(|| parse(&J::parse(BUILT_IN))) }
// the settings arrived or changed (nhome.rs send_prefs)
pub fn set(s: &J) { *LIST.lock().unwrap() = Some(parse(&saved(s))); CHANGED.store(true, Relaxed); }
// ...so the tick looks at once at what is running, not at its next slow turn (no moment with the listener on by mistake)
pub fn changed() -> bool { CHANGED.swap(false, Relaxed) }
// this program's profile, if it has one (its full path or just its file name)
pub fn of(exe: &str) -> Option<Profile> { let name = exe.rsplit('\\').next().unwrap_or("").to_lowercase(); list().into_iter().find(|p| p.exe == name) }
// What the profiled games running right now, in front or not, ask for. Windows' taskbar wins over none.
pub fn open() -> Open {
    let list = list();
    if list.is_empty() { return Open::default(); }
    let procs = crate::running_names();
    asked(&list, |exe| procs.iter().any(|e| e == exe))
}
fn asked(list: &[Profile], running: impl Fn(&str) -> bool) -> Open {
    let mut o = Open::default();
    for p in list.iter().filter(|p| running(&p.exe)) {
        o.key_off |= p.key_off;
        if p.bar == "windows" { o.bar = "windows"; } else if p.bar == "none" && o.bar.is_empty() { o.bar = "none"; }
    }
    o
}
// what Game mode closes for the game in front: the list for every game (unless its profile says not) and its own
pub fn closes(p: Option<&Profile>, global: &[String]) -> Vec<String> {
    let mut v = if p.is_none_or(|p| p.close_global) { global.to_vec() } else { vec![] };
    if let Some(p) = p { v.extend(p.close.iter().cloned()); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles() {
        // no profiles in the settings (an older hub): Valorant's built-in ones
        let v = parse(&saved(&J::parse("{}")));
        assert_eq!(v.len(), 3);
        assert_eq!(asked(&v, |e| e == "leagueclientux.exe"), Open::default()); // (the League client stays running in the background: never profiled)
        assert_eq!(asked(&v, |e| e == "league of legends.exe"), Open { bar: "windows", key_off: true });
        assert!(v.iter().all(|p| p.key_off && p.bar == "windows" && p.close_global));
        assert_eq!(asked(&v, |e| e == "valorant.exe"), Open { bar: "windows", key_off: true });
        assert_eq!(asked(&v, |_| false), Open::default());
        // the user's own: an empty list stays empty, names and programs are lower case
        assert!(parse(&saved(&J::parse(r#"{"gameProfiles":{}}"#))).is_empty());
        let v = parse(&saved(&J::parse(r#"{"gameProfiles":{"CS2.exe":{"bar":"none","winkey":"on","close":["Discord"],"closeGlobal":false},"a.exe":{"bar":"windows","winkey":"default"}}}"#)));
        assert_eq!(v[0], Profile { exe: "cs2.exe".into(), bar: "none".into(), key_off: false, close: vec!["discord".into()], close_global: false });
        assert_eq!(asked(&v, |e| e == "cs2.exe"), Open { bar: "none", key_off: false });
        assert_eq!(asked(&v, |_| true).bar, "windows");
        let global = vec!["chrome".to_string()];
        assert_eq!(closes(Some(&v[0]), &global), vec!["discord"]);
        assert_eq!(closes(Some(&v[1]), &global), vec!["chrome"]);
        assert_eq!(closes(None, &global), vec!["chrome"]);
    }
}
