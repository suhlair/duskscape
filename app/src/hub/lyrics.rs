// ---- the playing song's lyrics (extra "lyrics", off by default) ----
// Looked up on LRCLIB (lrclib.net: free, no account, no key): the song's title and first artist are sent there, nothing else, which is
// why it is its own switch. Many songs have a time for every word; the others one for each line, and the words are spread over it here.
// What was found is kept in data\lyrics, so a song is looked up once.
use super::*;
use super::util::*;
use crate::json::J;

pub struct Line { pub t: f64, pub e: f64, pub words: Vec<(f64, String)> } // (seconds; each word with when it starts, and the space after it)
const MOST: usize = 400; // songs kept: about 4 MB

// {"key":..,"lines":[[start, end, [[start,"word "],..]],..]}; no lines: LRCLIB does not have the song. None: it could not be asked
pub fn playing(song: &J) -> Option<J> {
    let (title, artist, dur) = (song.get("title").str(), song.get("artist").str(), song.get("dur").num());
    let key = format!("{title}\n{artist}");
    let out = |lines: &str| J::strict(lines).filter(|l| l.is_arr()).map(|l| J::Obj(vec![("key".into(), J::s(&key)), ("lines".into(), l)]));
    // (no song length: no telling which cut's times would fit, so none, and nothing is remembered)
    if title.is_empty() || dur <= 0.0 || !st().settings.get("extras").has_str("lyrics") { return out("[]"); }
    let dir = data("lyrics"); let file = join(&[&dir, &format!("{}.json", md5_10(format!("{key}\n{dur:.0}").as_bytes()))]);
    if let Some(j) = read_text(&file).and_then(|t| out(&t)) { return Some(j); }
    static NONE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]); // (not found: not asked again until duskscape. starts next)
    if NONE.lock().is_ok_and(|n| n.contains(&file)) { return out("[]"); }
    let first = js_trim(artist.split([',', ';']).next().unwrap_or("")).to_string();
    let find = |t: &str| super::system::fetch_json(&format!("https://lrclib.net/api/search?track_name={}&artist_name={}", crate::net::enc(t), crate::net::enc(&first)), 12).filter(|r| r.is_arr());
    let plain = super::system::plain_title(title); let plain = plain.split(" - ").next().unwrap_or("").trim(); // ("Song - 2011 Remaster", "Song (feat. X)")
    let mut got = best(&find(title)?, dur);
    if got.is_none() && !plain.is_empty() && plain != title { got = best(&find(plain)?, dur); }
    let Some(lines) = got else { if let Ok(mut n) = NONE.lock() { if n.len() > 500 { n.clear(); } n.push(file); } return out("[]") };
    let text = J::Arr(lines.iter().map(|l| J::Arr(vec![J::Num(l.t), J::Num(l.e), J::Arr(l.words.iter().map(|(t, w)| J::Arr(vec![J::Num(*t), J::s(w)])).collect())])).collect()).js();
    let _ = std::fs::create_dir_all(&dir); prune(&dir); write_safe(&file, &text);
    out(&text)
}
// (the ones looked up longest ago go)
fn prune(dir: &str) {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if all.len() < MOST { return; }
    all.sort(); for (_, p) in all.iter().take(all.len() + 1 - MOST) { let _ = std::fs::remove_file(p); }
}
// of LRCLIB's answers for the song: one as long as the song playing (another cut of it would run off), with a time for every word if there is one
fn best(list: &J, dur: f64) -> Option<Vec<Line>> {
    let off = |x: &J| if dur > 0.0 { (x.get("duration").num() - dur).abs() } else { 0.0 };
    let mut near: Vec<&J> = list.arr().iter().filter(|x| off(x) <= 3.0).collect();
    near.sort_by(|a, b| off(a).total_cmp(&off(b)));
    let fits = |l: &Vec<Line>| dur <= 0.0 || l.last().is_some_and(|l| l.t < dur + 1.0); // (some carry the times of a longer version: words past the end of the song)
    near.iter().filter(|x| x.get("hasWordSync").truthy()).find_map(|x| worded(x.get("lyricsfile").str()).filter(fits)).or_else(|| near.iter().find_map(|x| lined(x.get("syncedLyrics").str(), x.get("duration").num()).filter(fits)))
}
fn sane(mut l: Vec<Line>) -> Option<Vec<Line>> {
    l.retain(|l| l.t.is_finite() && l.t >= 0.0 && !l.words.is_empty()); l.truncate(600);
    l.sort_by(|a, b| a.t.total_cmp(&b.t));
    let next: Vec<f64> = l.iter().skip(1).map(|x| x.t).chain([f64::MAX]).collect();
    for (x, n) in l.iter_mut().zip(next) { // (a line ends by the time the next one starts; its words are in order inside it)
        x.e = x.e.min(n).max(x.t + 0.2); let mut at = x.t; x.words.truncate(80);
        for w in &mut x.words { w.0 = w.0.max(at).min(x.e); at = w.0; w.1 = w.1.chars().filter(|c| !c.is_control()).take(80).collect(); }
    }
    (l.len() > 1).then_some(l)
}
// ---- "lyricsfile": a small part of YAML, always in the same shape: `lines:`, then "- text: ..", "start_ms: ..", "end_ms: .." and `words:` with the same again, further in ----
fn worded(file: &str) -> Option<Vec<Line>> {
    let (mut out, mut on): (Vec<Line>, bool) = (vec![], false);
    for row in file.lines() {
        let text = row.trim_start(); let deep = row.len() - text.len();
        if deep == 0 && !text.starts_with('-') { on = text.trim_end() == "lines:"; continue; }
        if !on { continue; }
        let new = text.starts_with("- "); let text = text.trim_start_matches("- "); let word = deep + if new { 2 } else { 0 } > 2; // (a line's own fields are 2 in, its words' 4)
        let Some((k, v)) = text.split_once(':') else { continue }; let v = v.strip_prefix(' ').unwrap_or(v);
        if new && !word { out.push(Line { t: -1.0, e: f64::MAX, words: vec![] }); }
        let Some(l) = out.last_mut() else { continue };
        if new && word { l.words.push((-1.0, String::new())); }
        let ms = || v.trim().parse::<f64>().ok().map(|n| n / 1000.0);
        match (k, word) {
            ("text", true) => if let Some(w) = l.words.last_mut() { w.1 = unquote(v); },
            ("start_ms", true) => if let (Some(w), Some(t)) = (l.words.last_mut(), ms()) { w.0 = t; },
            ("start_ms", false) => l.t = ms().unwrap_or(-1.0), ("end_ms", false) => l.e = ms().unwrap_or(f64::MAX), _ => {}
        }
    }
    for l in &mut out { l.words.retain(|w| !w.1.trim().is_empty()); }
    if out.iter().any(|l| l.words.iter().any(|w| w.0 < 0.0)) { return None; }
    sane(out)
}
fn unquote(v: &str) -> String {
    if let Some(s) = v.trim_end().strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) { return s.replace("''", "'"); }
    if let Some(s) = v.trim_end().strip_prefix('"').and_then(|s| s.strip_suffix('"')) { return J::strict(&format!("\"{s}\"")).map_or_else(|| s.to_string(), |j| j.str().to_string()); }
    v.to_string()
}
// ---- the ordinary kind: "[01:23.45] the words"; an empty one ends the line before it ----
fn lined(text: &str, dur: f64) -> Option<Vec<Line>> {
    let mut at: Vec<(f64, &str)> = vec![];
    for row in text.lines() {
        let (mut row, mut times) = (row.trim(), vec![]);
        while let Some((t, rest)) = row.strip_prefix('[').and_then(|r| r.split_once(']')) { if let Some(t) = t.split_once(':').and_then(|(m, s)| Some(m.parse::<f64>().ok()? * 60.0 + s.parse::<f64>().ok()?)) { times.push(t); } row = rest.trim_start(); }
        at.extend(times.into_iter().map(|t| (t, row)));
    }
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    let end = |i: usize| at.get(i + 1).map_or(if dur > at[i].0 { dur } else { at[i].0 + 6.0 }, |n| n.0);
    sane(at.iter().enumerate().filter(|(_, l)| !l.1.is_empty()).map(|(i, l)| spread(l.0, end(i), l.1)).collect())
}
// words over a line's time by how long they are to say; no slower than people sing, so a line before a long pause does not crawl
fn spread(t: f64, end: f64, text: &str) -> Line {
    let words: Vec<&str> = text.split_whitespace().collect();
    let long = |w: &str| 0.14 + 0.06 * w.chars().count() as f64 + 0.14 * w.chars().filter(|c| alone(*c)).count() as f64; // (a Chinese or Japanese letter is said as slowly as a short word)
    let all: f64 = words.iter().map(|w| long(w)).sum(); let room = ((end - t) * 0.94).min(all * 1.5).max(0.2); let mut at = t;
    Line { t, e: t + room, words: words.iter().map(|w| { let s = at; at += long(w) / all * room; (s, format!("{w} ")) }).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_kinds_are_read() {
        let l = worded("version: '1.0'\nmetadata:\n  title: 'lines: a'\nlines:\n- text: It's all, but\n  start_ms: 1500\n  end_ms: 3000\n  words:\n  - text: 'It''s '\n    start_ms: 1500\n  - text: \"\\\"all\\\", \"\n    start_ms: 2000\n  - text: but\n    start_ms: 2500\n- text: No\n  start_ms: 2900\n  end_ms: 9000\n  words:\n  - text: No\n    start_ms: 2900\nother:\n- text: x\n").unwrap();
        assert_eq!((l.len(), l[0].t, l[0].e, l[1].e), (2, 1.5, 2.9, 9.0)); assert_eq!(l[0].words, vec![(1.5, "It's ".to_string()), (2.0, "\"all\", ".into()), (2.5, "but".into())]);
        let l = lined("[ar: x]\n[00:10.00] one two\n[00:14.00]\n[01:00.50][00:20] again now\n", 200.0).unwrap();
        assert_eq!(l.iter().map(|l| l.t).collect::<Vec<_>>(), vec![10.0, 20.0, 60.5]); assert!(l[0].e < 14.0 && l[2].e < 63.0 && l[0].words[1].0 > 10.0 && l[0].words[1].0 < l[0].e);
        let l = lined("[00:10.00] \u{541b}\u{304c}\u{597d}\u{304d}\u{3060}\u{3088}\n[00:20.00] abcdef", 200.0).unwrap(); assert!(l[0].e - l[0].t > 2.0 * (l[1].e - l[1].t)); // (six Japanese letters take longer than six of one English word)
        for bad in ["", "no times", "[00:10.00]", "[xx:yy] a\n[-1:00] b"] { assert!(lined(bad, 0.0).is_none(), "{bad}"); } assert!(worded("lines:\n- text: a\n  words:\n  - text: a\n").is_none() && worded("").is_none());
    }
    #[test]
    fn the_right_cut_is_picked() {
        let x = |d: f64, w: bool, t: &str| J::strict(&format!(r#"{{"duration":{d},"hasWordSync":{w},"lyricsfile":{},"syncedLyrics":"[00:01.00] {t} a\n[00:05.00] b"}}"#, if w { format!("\"lines:\\n- text: {t}\\n  start_ms: 1000\\n  end_ms: 2000\\n  words:\\n  - text: {t}\\n    start_ms: 1000\\n- text: z\\n  start_ms: 3000\\n  end_ms: 4000\\n  words:\\n  - text: z\\n    start_ms: 3000\"") } else { "null".into() })).unwrap();
        let first = |l: Vec<J>, d: f64| best(&J::Arr(l), d).map(|l| l[0].words[0].1.trim().to_string());
        assert_eq!(first(vec![x(300.0, true, "long"), x(201.0, false, "plain")], 200.0).as_deref(), Some("plain")); // (another length: not this recording)
        assert_eq!(first(vec![x(200.0, false, "plain"), x(202.0, true, "timed")], 200.0).as_deref(), Some("timed"));
        assert_eq!(first(vec![x(300.0, true, "long")], 200.0), None); assert_eq!(first(vec![x(3.0, false, "past")], 3.0), None); // (its second line starts at 5s)
        assert_eq!(first(vec![], 200.0), None);
    }
}
