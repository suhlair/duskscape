// A small JSON reader for the hub's answers (settings, pins, the song, sound devices, menus). The hub only ever sends
// plain JSON it made itself, so this needs no more than the basics; anything it cannot read becomes Null.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum J { #[default] Null, Bool(bool), Num(f64), Str(String), Arr(Vec<J>), Obj(Vec<(String, J)>), File(Box<(String, u64)>) }   // (File: a file and its size, written as its bytes in base64 and read only then, a piece at a time: a theme's or a backup's pictures and video)

use std::io::Read as _;
static NULL: J = J::Null;
impl J {
    pub fn parse(text: &str) -> J { let b = text.as_bytes(); let mut i = 0; value(b, &mut i, false, 0).unwrap_or(J::Null) }
    // What JavaScript's JSON.parse takes, and nothing else (the hub's checks of what a window or a file sends): the whole
    // text, proper numbers and strings, a key given twice keeps its last value, whole-number keys come first.
    pub fn strict(text: &str) -> Option<J> { let b = text.as_bytes(); let mut i = 0; let v = value(b, &mut i, true, 0)?; ws(b, &mut i); (i == b.len()).then_some(v) }
    pub fn has(&self, key: &str) -> bool { matches!(self, J::Obj(v) if v.iter().any(|(k, _)| k == key)) }
    pub fn obj(&self) -> &[(String, J)] { if let J::Obj(v) = self { v } else { &[] } }
    pub fn is_str(&self) -> bool { matches!(self, J::Str(_)) }
    pub fn is_num(&self) -> bool { matches!(self, J::Num(n) if n.is_finite()) }
    pub fn is_arr(&self) -> bool { matches!(self, J::Arr(_)) }
    pub fn is_obj(&self) -> bool { matches!(self, J::Obj(_)) }
    pub fn s(s: &str) -> J { J::Str(s.to_string()) }
    // one field set in place (added at the end if missing), as JavaScript's o[key] = v
    pub fn put(&mut self, key: &str, v: J) { if let J::Obj(f) = self { match f.iter_mut().find(|(k, _)| k == key) { Some(e) => e.1 = v, None => f.push((key.to_string(), v)) } } }
    // as JSON text exactly as JavaScript's JSON.stringify writes it (the hub's answers and files: hub\), and with new
    // lines and `indent` spaces a level, as JSON.stringify(x, null, indent)
    pub fn js(&self) -> String { let mut out = String::new(); let _ = self.write(&mut out, 0, 0); out }
    pub fn pretty(&self, indent: usize) -> String { let mut out = String::new(); let _ = self.write(&mut out, indent, 0); out }
    // the same text straight into a file or a connection (one of a theme or a backup is tens of MB: never whole in memory); an error if a File in it changed size or is gone
    pub fn write_to(&self, to: &mut impl std::io::Write, indent: usize) -> std::io::Result<()> {
        struct Out<W: std::io::Write>(std::io::BufWriter<W>);
        impl<W: std::io::Write> std::fmt::Write for Out<W> { fn write_str(&mut self, s: &str) -> std::fmt::Result { std::io::Write::write_all(&mut self.0, s.as_bytes()).map_err(|_| std::fmt::Error) } }
        let mut out = Out(std::io::BufWriter::with_capacity(65536, to));
        self.write(&mut out, indent, 0).map_err(std::io::Error::other)?; std::io::Write::flush(&mut out.0)
    }
    pub fn file(path: &str) -> J { J::File(Box::new((path.to_string(), std::fs::metadata(path).map_or(0, |m| m.len())))) }
    fn write<W: std::fmt::Write>(&self, out: &mut W, indent: usize, level: usize) -> std::fmt::Result {
        let line = |out: &mut W, level: usize| if indent > 0 { write!(out, "\n{}", " ".repeat(indent * level)) } else { Ok(()) };
        match self {
            J::Null => out.write_str("null")?, J::Bool(b) => out.write_str(if *b { "true" } else { "false" })?, J::Num(n) => out.write_str(&js_num(*n))?, J::Str(s) => js_str(s, out)?,
            J::Arr(v) if v.is_empty() => out.write_str("[]")?, J::Obj(v) if v.is_empty() => out.write_str("{}")?,
            J::Arr(v) => {
                out.write_char('[')?;
                for (i, x) in v.iter().enumerate() { if i > 0 { out.write_char(',')?; } line(out, level + 1)?; x.write(out, indent, level + 1)?; }
                line(out, level)?; out.write_char(']')?;
            }
            J::Obj(v) => {
                out.write_char('{')?;
                for (i, (k, x)) in v.iter().enumerate() { if i > 0 { out.write_char(',')?; } line(out, level + 1)?; js_str(k, out)?; out.write_char(':')?; if indent > 0 { out.write_char(' ')?; } x.write(out, indent, level + 1)?; }
                line(out, level)?; out.write_char('}')?;
            }
            J::File(f) => {   // (48 KB at a time: three bytes make four letters, so each piece ends on a whole group)
                let size = f.1; let (mut f, mut b, mut read) = (std::fs::File::open(&f.0).map_err(|_| std::fmt::Error)?, Vec::with_capacity(49152), 0);
                out.write_char('"')?;
                loop { b.clear(); f.by_ref().take(49152).read_to_end(&mut b).map_err(|_| std::fmt::Error)?; if b.is_empty() { break; } read += b.len() as u64; out.write_str(&crate::hub::util::b64(&b))?; }
                if read != size { return Err(std::fmt::Error); }
                out.write_char('"')?;
            }
        }
        Ok(())
    }
    pub fn get(&self, key: &str) -> &J { if let J::Obj(v) = self { v.iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or(&NULL) } else { &NULL } }
    pub fn at(&self, i: usize) -> &J { if let J::Arr(v) = self { v.get(i).unwrap_or(&NULL) } else { &NULL } }
    pub fn arr(&self) -> &[J] { if let J::Arr(v) = self { v } else { &[] } }
    pub fn str(&self) -> &str { if let J::Str(s) = self { s } else { "" } }
    pub fn num(&self) -> f64 { if let J::Num(n) = self { *n } else { 0.0 } }
    pub fn truthy(&self) -> bool { match self { J::Bool(b) => *b, J::Num(n) => *n != 0.0, J::Str(s) => !s.is_empty(), J::Arr(_) | J::Obj(_) | J::File(..) => true, J::Null => false } }
    pub fn has_str(&self, s: &str) -> bool { self.arr().iter().any(|v| v.str() == s) }
    // a duskscape. file's mark ("duskscapeTheme": 1), or the one it had while duskscape. was called perch. ("perchTheme"): files saved then still open
    pub fn marked(&self, what: &str) -> bool { ["duskscape", "perch"].iter().any(|n| *self.get(&format!("{n}{what}")) == J::Num(1.0)) }
    // the same object with one field set (added if missing); anything else is returned as it is
    pub fn set(self, key: &str, v: J) -> J {
        match self { J::Obj(mut f) => { match f.iter_mut().find(|(k, _)| k == key) { Some(e) => e.1 = v, None => f.push((key.to_string(), v)) } J::Obj(f) } other => other }
    }
}

// A number as JavaScript writes it: 5, 0.85, 1e+21, 1.5e-7; null for what JSON cannot hold
pub fn js_num(n: f64) -> String {
    if !n.is_finite() { return "null".into(); }
    if n == 0.0 { return "0".into(); }
    if n.abs() >= 1e21 { format!("{n:e}").replace('e', "e+") } else if n.abs() < 1e-6 { format!("{n:e}") } else { n.to_string() }
}
fn js_str(s: &str, out: &mut impl std::fmt::Write) -> std::fmt::Result {
    out.write_char('"')?;
    for c in s.chars() {
        match c {
            '"' => out.write_str("\\\"")?, '\\' => out.write_str("\\\\")?, '\n' => out.write_str("\\n")?, '\r' => out.write_str("\\r")?, '\t' => out.write_str("\\t")?,
            '\u{8}' => out.write_str("\\b")?, '\u{c}' => out.write_str("\\f")?,
            c if (c as u32) < 0x20 => out.write_str(&format!("\\u{:04x}", c as u32))?,
            c => out.write_char(c)?,
        }
    }
    out.write_char('"')
}

fn ws(b: &[u8], i: &mut usize) { while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r' | 0x0c) { *i += 1; } }
// -?(0|[1-9]digits)(.digits)?(e[+-]?digits)? : the only numbers JSON has
fn proper_number(t: &[u8]) -> bool {
    let mut i = usize::from(t.first() == Some(&b'-'));
    let digits = |i: &mut usize| { let from = *i; while t.get(*i).is_some_and(|c| c.is_ascii_digit()) { *i += 1; } *i > from };
    if t.get(i) == Some(&b'0') { i += 1; } else if !digits(&mut i) { return false; }
    if t.get(i) == Some(&b'.') { i += 1; if !digits(&mut i) { return false; } }
    if matches!(t.get(i), Some(b'e' | b'E')) { i += 1; if matches!(t.get(i), Some(b'+' | b'-')) { i += 1; } if !digits(&mut i) { return false; } }
    i == t.len()
}
// past 64 levels of [ and { it gives up (None): a file of thousands of brackets must not overflow the stack
fn value(b: &[u8], i: &mut usize, strict: bool, depth: usize) -> Option<J> {
    if depth > 64 { return None; }
    ws(b, i);
    match *b.get(*i)? {
        b'{' => {
            *i += 1; let mut v = Vec::new();
            loop {
                ws(b, i);
                if b.get(*i) == Some(&b'}') { *i += 1; return Some(J::Obj(v)); }
                let J::Str(k) = string(b, i, strict)? else { return None };
                ws(b, i); if b.get(*i) != Some(&b':') { return None; } *i += 1;
                let x = value(b, i, strict, depth + 1)?; ws(b, i);
                if strict && v.len() >= 20000 { return None; } // no file of duskscape.'s has that many
                v.push((k, x));
                match b.get(*i)? { b',' => { *i += 1; if strict { ws(b, i); if b.get(*i) == Some(&b'}') { return None; } } } b'}' => { *i += 1; if strict { v = last_of_each(v); number_keys_first(&mut v); } return Some(J::Obj(v)); } _ => return None }
            }
        }
        b'[' => {
            *i += 1; let mut v = Vec::new();
            loop {
                ws(b, i);
                if b.get(*i) == Some(&b']') { *i += 1; return Some(J::Arr(v)); }
                v.push(value(b, i, strict, depth + 1)?); ws(b, i);
                match b.get(*i)? { b',' => { *i += 1; if strict { ws(b, i); if b.get(*i) == Some(&b']') { return None; } } } b']' => { *i += 1; return Some(J::Arr(v)); } _ => return None }
            }
        }
        b'"' => string(b, i, strict),
        b't' if b[*i..].starts_with(b"true") => { *i += 4; Some(J::Bool(true)) }
        b'f' if b[*i..].starts_with(b"false") => { *i += 5; Some(J::Bool(false)) }
        b'n' if b[*i..].starts_with(b"null") => { *i += 4; Some(J::Null) }
        _ => {
            let start = *i;
            while *i < b.len() && (b[*i].is_ascii_digit() || b"+-.eE".contains(&b[*i])) { *i += 1; }
            if strict && !proper_number(&b[start..*i]) { return None; }
            std::str::from_utf8(&b[start..*i]).ok()?.parse().ok().map(J::Num)
        }
    }
}
// a key given twice keeps its first place and its last value (looked up in a map: comparing each key with all before it took 10 seconds on a crafted 10 MB file)
fn last_of_each(v: Vec<(String, J)>) -> Vec<(String, J)> {
    let (mut at, mut out) = (std::collections::HashMap::with_capacity(v.len()), Vec::with_capacity(v.len()));
    for (k, x) in v { match at.get(&k) { Some(&i) => { let e: &mut (String, J) = &mut out[i]; e.1 = x; } None => { at.insert(k.clone(), out.len()); out.push((k, x)); } } }
    out
}
// JavaScript lists an object's whole-number keys first, smallest first, then the rest as written
fn number_keys_first(v: &mut Vec<(String, J)>) {
    let n = |k: &str| if k == "0" || (!k.starts_with('0') && k.len() <= 10 && !k.is_empty() && k.bytes().all(|c| c.is_ascii_digit())) { k.parse::<u64>().ok().filter(|n| *n < 4294967295) } else { None };
    if v.iter().any(|e| n(&e.0).is_some()) { v.sort_by_key(|e| n(&e.0).map_or((1, 0), |n| (0, n))); }
}
fn string(b: &[u8], i: &mut usize, strict: bool) -> Option<J> {
    if b.get(*i) != Some(&b'"') { return None; }
    *i += 1;
    if let Some(n) = b[*i..].iter().position(|c| *c == b'"' || *c == b'\\' || *c < 0x20).filter(|n| b[*i + n] == b'"') { let s = String::from_utf8_lossy(&b[*i..*i + n]).into_owned(); *i += n + 1; return Some(J::Str(s)); } // (nothing to undo in it, as nearly always: one copy, not three; a theme's picture is one text of many MB)
    let mut out: Vec<u16> = Vec::new(); let mut raw: Vec<u8> = Vec::new();
    let flush = |raw: &mut Vec<u8>, out: &mut Vec<u16>| { out.extend(String::from_utf8_lossy(raw).encode_utf16()); raw.clear(); };
    loop {
        let c = *b.get(*i)?; *i += 1;
        match c {
            b'"' => { flush(&mut raw, &mut out); return Some(J::Str(String::from_utf16_lossy(&out))); }
            b'\\' => {
                let e = *b.get(*i)?; *i += 1;
                match e {
                    other if strict && !b"\"\\/".contains(&other) && !b"ntrbfu".contains(&other) => return None,
                    b'n' => raw.push(b'\n'), b't' => raw.push(b'\t'), b'r' => raw.push(b'\r'), b'b' => raw.push(8), b'f' => raw.push(12),
                    b'u' => { flush(&mut raw, &mut out); let h = std::str::from_utf8(b.get(*i..*i + 4)?).ok()?; if !h.bytes().all(|c| c.is_ascii_hexdigit()) { return None; } out.push(u16::from_str_radix(h, 16).ok()?); *i += 4; } // pairs of \u (emoji) join up in from_utf16
                    other => raw.push(other),
                }
            }
            other if strict && other < 0x20 => return None,
            other => raw.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::J;
    #[test]
    fn reads_what_the_hub_sends() {
        let j = J::parse(r#"{"a":[1,2.5,-3],"s":"x\"yé😀","t":true,"n":null,"o":{"k":"v"}}"#);
        assert_eq!(j.get("a").at(1).num(), 2.5);
        assert_eq!(j.get("s").str(), "x\"yé😀");
        assert!(j.get("t").truthy() && !j.get("n").truthy());
        assert_eq!(j.get("o").get("k").str(), "v");
        assert_eq!(J::parse("[]").arr().len(), 0);
        assert_eq!(J::parse("not json"), J::Null);
    }
    // a file inside a text comes out as its bytes in base64, whole or not at all
    #[test]
    fn a_file_written_into_a_text() {
        let p = std::env::temp_dir().join(format!("duskscape-json-{}", std::process::id())); let path = p.to_string_lossy().into_owned();
        for n in [0usize, 1, 49151, 49152, 49153, 150000] {
            let bytes: Vec<u8> = (0..n).map(|i| (i * 7 % 251) as u8).collect(); std::fs::write(&p, &bytes).unwrap();
            let j = J::Obj(vec![("a".into(), J::file(&path)), ("b".into(), J::Num(1.0))]); let mut out = vec![]; j.write_to(&mut out, 2).unwrap();
            assert_eq!(String::from_utf8(out).unwrap(), j.pretty(2)); assert_eq!(j.js(), format!("{{\"a\":\"{}\",\"b\":1}}", crate::hub::util::b64(&bytes)), "{n}");
        }
        let j = J::file(&path); std::fs::write(&p, b"changed since").unwrap(); assert!(j.write_to(&mut vec![], 0).is_err());
        std::fs::remove_file(&p).unwrap(); assert!(j.write_to(&mut vec![], 0).is_err());
    }
    #[test]
    fn strict_is_json_parse_and_js_is_json_stringify() {
        for bad in ["", "{", "[1,]", "{\"a\":1,}", "01", "1.", "+1", ".5", "[1] x", "\"a\nb\"", "\"\\x\"", "{a:1}", "nul", "'a'"] { assert_eq!(J::strict(bad), None, "{bad}"); }
        let j = J::strict(" {\"b\":1,\"a\":[true,null,-0.5,1e3,\"q\\\"\\u00e9\\n\"],\"10\":{},\"2\":[],\"b\":2} ").unwrap();
        assert_eq!(j.js(), "{\"2\":[],\"10\":{},\"b\":2,\"a\":[true,null,-0.5,1000,\"q\\\"é\\n\"]}");
        assert_eq!(J::strict("{\"a\":[1,{\"b\":[]}],\"c\":{}}").unwrap().pretty(2), "{\n  \"a\": [\n    1,\n    {\n      \"b\": []\n    }\n  ],\n  \"c\": {}\n}");
        assert_eq!([super::js_num(1e21), super::js_num(1.5e-7), super::js_num(0.85), super::js_num(-0.0), super::js_num(1765000000000.0), super::js_num(f64::NAN)], ["1e+21", "1.5e-7", "0.85", "0", "1765000000000", "null"]);
        assert_eq!(J::strict("[\"Grüße 😀\",\"\",\"a\\tß\"]").unwrap().js(), "[\"Grüße 😀\",\"\",\"a\\tß\"]"); assert_eq!((J::strict("\"ab"), J::parse("[\"a\tb\"]").at(0).str()), (None, "a\tb"));
        assert_eq!(J::s("a<\u{1}\u{2028}").js(), "\"a<\\u0001\u{2028}\"");
    }
    #[test]
    fn bad_unicode_escape_and_huge_objects_are_refused() {
        assert_eq!(J::strict("\"\\u+041\""), None);
        assert!(J::strict("\"\\u0041\"").is_some());
        let big = format!("{{{}}}", (0..20001).map(|i| format!("\"k{i}\":1")).collect::<Vec<_>>().join(","));
        assert_eq!(J::strict(&big), None);
        // objects of many keys, over and over: a moment, not a minute
        let (one, t) = (format!("{{{}}}", (0..15000).map(|i| format!("\"k{i}\":1")).collect::<Vec<_>>().join(",")), std::time::Instant::now());
        assert_eq!(J::strict(&format!("[{}]", vec![one; 60].join(","))).map(|j| j.arr().len()), Some(60));
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }
    #[test]
    fn deep_nesting_is_refused_not_a_crash() {
        assert_eq!(J::strict(&"[".repeat(10000)), None);
        assert_eq!(J::parse(&"[".repeat(10000)), J::Null);
        assert!(J::strict(&format!("{}{}", "[".repeat(60), "]".repeat(60))).is_some());
        assert_eq!(J::strict(&format!("{}{}", "[".repeat(100), "]".repeat(100))), None);
    }
}
