// ---- the Tweaks page (a part of npages.rs, which draws it in its page area), laid out as Settings is (ncustom.rs): a short list, a
// click opens one group on a page of its own, the stronger tweaks are under "More" there. Every tweak is a switch and what it gives and
// costs; "Details", under the mouse, unfolds what it changes in Windows. "Check my PC" and a loaded file show their own list to tick.
// What each tweak is called and says comes from scripts\tweaks.ps1. ----
use super::ncustom::{IN, PAD, WIDE};
use super::*;

// the pages (`mode`): 0 the list, 1 startup apps, 2 remove apps, 3 advice, 4 save and undo (NAMES), then one for each group of tweaks
const STARTUP: usize = 1; const REMOVE: usize = 2; const ADVICE: usize = 3; const KEEP: usize = 4; const GROUPS: usize = 5;
const NAMES: [(&str, &str, &str); 4] = [("Startup apps", "M12 3v9M7 6a8 8 0 1 0 10 0", "open sign in start"), ("Remove built-in apps", "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5", "uninstall bloat preinstalled"),
    ("Advice for this PC", "M9 18h6M10 21h4M8.500 15a6 6 0 1 1 7 0v3h-7z", "bios memory drivers screen hardware"), ("Save and undo", "M9 14L4 9l5-5M4 9h10.500a5.500 5.500 0 0 1 0 11H11", "load file put back reset")]; // name, icon, more words the search finds it by
const CHECK: &str = "M4 4h16v12H4zM9 20h6M8.500 10l2.500 2.500 4.500-5";
const KINDS: [(&str, &str); 3] = [("do", "Worth doing"), ("care", "A real gain, but read it first"), ("info", "Good to know")];
fn icon(group: &str) -> &'static str {
    match group {
        "Faster games" => "M6 7h12a4 4 0 0 1 4 4v3a4 4 0 0 1-4 4H6a4 4 0 0 1-4-4v-3a4 4 0 0 1 4-4zM8 10v5M5.500 12.500h5M16 11v.5M18 14v.5",
        "Quicker PC" => "M13 3L5 14h6l-1 7 8-11h-6z",
        "Fewer ads" => "M3.500 12a8.500 8.500 0 1 0 17 0a8.500 8.500 0 1 0 -17 0M6 6l12 12",
        "More privacy" => "M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3",
        "Start and taskbar" => "M3 4h18v16H3zM3 15h18",
        "Quieter notifications" => "M6 17V11a6 6 0 0 1 12 0v6zM4 17h16M10 20h4",
        _ => "M4 7h16M4 12h11M4 17h6",
    }
}

enum Ctl { Go(&'static str, String, Hit), Switch(bool, Hit), Tick(bool, Hit), Btn(String, Hit, bool), None } // Go: its icon, how it stands now, what it opens
struct Row { name: String, help: String, detail: String, info: Option<Hit>, ctl: Ctl } // detail: unfolded under it; info: "Details" shows while the mouse is on it
struct Lay { name: Option<(Line, u32)>, help: Option<(Line, u32)>, det: Option<(Line, u32)>, text_h: f32, h: f32 }
type Card = (String, Vec<Row>);
fn row(name: &str, help: impl Into<String>, ctl: Ctl) -> Row { Row { name: name.into(), help: help.into(), detail: String::new(), info: None, ctl } }
fn lay(r: &Row, w: f32, f: &Fonts) -> Lay {
    let cw = match &r.ctl { Ctl::Go(i, now, _) => gfx::width(&f.row, now, 0.0) + 44.0 + if i.is_empty() { 0.0 } else { 44.0 }, Ctl::Switch(..) => 60.0, Ctl::Tick(..) => 38.0, Ctl::Btn(t, ..) => gfx::width(&f.b, t, 0.0) + 52.0, Ctl::None => 0.0 };
    let tw = w - cw - if r.info.is_some() { 60.0 } else { 0.0 };
    let some = |font: &Font, t: &str, w: f32, lh: f32, max: u32| if t.is_empty() { None } else { gfx::lines(font, t, w, lh, 0.0, max) };
    let (name, help, det) = (some(&f.row, &r.name, tw, lu(19.6), 3), some(&f.small, &r.help, tw, lu(16.8), 14), some(&f.cap_c, &r.detail, w, 15.0, 30));
    let text_h = name.as_ref().map_or(0.0, |l| l.1 as f32 * lu(19.6)) + help.as_ref().map_or(0.0, |l| 2.0 + l.1 as f32 * lu(16.8));
    let h = text_h.max(match r.ctl { Ctl::Btn(..) => 36.0, _ => 22.0 }) + det.as_ref().map_or(0.0, |l| 8.0 + l.1 as f32 * 15.0) + 2.0 * PAD;
    Lay { name, help, det, text_h, h }
}
// a tweak the search finds: every typed word somewhere in its name, its lines or its group
pub(super) fn tweak_has(t: &J, q: &str) -> bool { has_words(&["name", "gain", "cost", "group"].map(|k| t.get(k).str()).join(" "), q) }

impl Pages {
    fn groups(&self) -> Vec<String> { let mut v: Vec<String> = vec![]; for t in self.tweaks.arr() { let g = t.get("group").str(); if !v.iter().any(|x| x == g) { v.push(g.into()); } } v }
    // one page back (Esc, or the name at the top); false: this is the first
    pub fn tweaks_back(&mut self) -> bool {
        if !self.find.value.is_empty() { self.find.set(""); self.find_on = false; self.scroll = 0.0; return true; }
        if self.picks.is_arr() { self.picks = J::Null; self.scroll = 0.0; return true; }
        if self.mode == 0 { return false; }
        self.mode = 0; self.more = false; self.scroll = self.tw_at; self.sure = None; true
    }
    pub(super) fn tweaks_open(&mut self, n: usize) -> Vec<Action> {
        if self.mode == 0 { self.tw_at = if self.find.value.trim().is_empty() { self.scroll } else { 0.0 }; }
        self.mode = n; self.more = false; self.find.set(""); self.find_on = false; self.scroll = 0.0; self.sure = None; self.result.clear();
        if n == STARTUP { self.asked_start = false; }
        if n == REMOVE && self.apps == J::Bool(false) { self.apps = J::Null; self.asked_apps = false; } // (it could not be read: opened again, ask again)
        let mut out = vec![Action::Redraw];
        if n == ADVICE && self.pc.starts_with("Couldn't") { self.pc.clear(); out.push(Self::ask("advice", "/tweaks/advice")); }
        out
    }
    // a tweak's row. `why`: found by "Check my PC" or a file, so a box to tick and the reason
    fn tweak_row(&self, i: usize, t: &J, why: Option<&str>) -> Row {
        let (id, on) = (t.get("id").str(), t.get("on").truthy());
        let mut help = why.map_or(String::new(), |w| format!("{w} ")) + t.get("gain").str();
        let mut add = |s: &str| if !s.is_empty() { help.push(' '); help.push_str(s); };
        add(t.get("cost").str());
        if !(on && self.was_on.as_ref().is_some_and(|w| w.contains(id))) { add(match t.get("restart").str() { "restart" => "Needs a restart.", "signout" => "Needs a sign-out.", _ => "" }); } // (on since before the page opened: nothing left to do)
        if t.get("admin").truthy() { add("Windows asks for permission."); }
        let state = match t.get("by").str() { "you" => "Changed by you.\n", "windows" if on => "Windows comes with this on.\n", _ if on => "Was already set on this PC.\n", _ => "" };
        let detail = if self.open.contains(id) { format!("{state}What it changes in Windows:\n{}", t.get("detail").str()) } else { String::new() };
        let ctl = if why.is_some() { Ctl::Tick(!self.skip.contains(id), Hit::Want(i)) } else { Ctl::Switch(on, Hit::Tw(i)) };
        Row { detail, info: (!t.get("detail").str().is_empty()).then_some(Hit::Info(i)), ..row(t.get("name").str(), help, ctl) }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn tweaks_page(&mut self, rt: &ID2D1RenderTarget, x0: f32, y0: f32, cw: f32, view: D2D_RECT_F, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), edge: D2D1_COLOR_F, out: &mut Vec<Action>) -> f32 {
        let f = self.fonts.as_ref().unwrap() as *const Fonts; let f = unsafe { &*f };
        let base = { let mut b = gfx::Matrix3x2::default(); unsafe { rt.GetTransform(&mut b); } b }; let fly = self.fly; let shift = |dx: f32| unsafe { rt.SetTransform(&(gfx::Matrix3x2::translation(dx, 0.0) * base)) }; // (flyinpages, as in Settings)
        let found = self.picked(); let picking = !found.is_empty(); // (what "Check my PC" or a file picked: shown alone until it is switched on or put away)
        let q = if picking || self.mode != 0 { String::new() } else { self.find.value.trim().to_string() }; let finding = !q.is_empty();
        crate::anim::within(("tweaks", self.mode, picking, &q)); // (a switch at the same spot on another page is another switch)
        let colw = cw.min(WIDE); let x = x0 + (cw - colw) / 2.0;
        let groups = self.groups(); let all = self.tweaks.arr();
        let sure = |b: &'static str| self.sure.as_ref().is_some_and(|(h, _)| *h == Hit::Btn(b, 0));
        let mine = all.iter().filter(|t| t.get("by").str() == "you").count();
        let go = |n: usize| { let p = NAMES[n - 1]; row(p.0, "", Ctl::Go(p.1, String::new(), Hit::Mode(n))) };
        // what this page holds: a line under its name, its cards, if it has a "More", a button at the end
        let (mut say, mut cards, mut more, mut end): (Vec<(String, bool)>, Vec<Card>, bool, Vec<(String, &'static str, bool)>) = (vec![], vec![], false, vec![]); // (say: true = in yellow)
        let mut title = "Tweaks".to_string();
        if picking {
            title = "Worth switching on".into();
            if !self.note.is_empty() { say.push((self.note.clone(), true)); }
            cards.push((String::new(), found.iter().map(|(i, why)| self.tweak_row(*i, &all[*i], Some(why))).collect()));
            let want = found.iter().filter(|p| !self.skip.contains(all[p.0].get("id").str())).count();
            end = vec![(if want == 0 { "Tick at least one".into() } else if want == 1 { "Switch on 1".into() } else { format!("Switch on {want}") }, "pickgo", true), ("Not now".into(), "pickno", false)];
        } else if finding {
            for (i, t) in all.iter().enumerate().filter(|(_, t)| tweak_has(t, &q)) { let g = t.get("group").str(); if cards.last().is_none_or(|c| c.0 != g) { cards.push((g.into(), vec![])); } cards.last_mut().unwrap().1.push(self.tweak_row(i, t, None)); }
            let pages: Vec<Row> = (1..=NAMES.len()).filter(|n| has_words(&format!("{} {}", NAMES[n - 1].0, NAMES[n - 1].2), &q)).map(go).collect();
            if !pages.is_empty() { cards.push(("Pages".into(), pages)); }
            if cards.is_empty() { say.push(("Nothing found.".into(), false)); }
        } else { match self.mode {
            0 => {
                let back: Vec<&str> = self.back().iter().map(|t| t.get("name").str()).collect();
                if !back.is_empty() { // switched on here once, and off again without duskscape.
                    let help = format!("Windows or another program did this: {}.", back.join(", "));
                    cards.push((String::new(), vec![row(if back.len() == 1 { "A tweak was switched off again" } else { "Some tweaks were switched off again" }, help, Ctl::Btn("Switch on again".into(), Hit::Btn("again", 0), true)), row("Leave as it is now", "", Ctl::Btn("Leave off".into(), Hit::Btn("leave", 0), false))]));
                }
                cards.push((String::new(), vec![row("Check my PC", "Finds the tweaks worth having on this PC", Ctl::Go(CHECK, if self.picks == J::Null { String::new() } else { "Checking\u{2026}".into() }, Hit::Btn("check", 0)))]));
                if groups.is_empty() { say.push((if self.tweaks == J::Null { "Checking your settings\u{2026}" } else { "Couldn't read your settings, try again later." }.into(), false)); }
                else { cards.push((String::new(), groups.iter().enumerate().map(|(n, g)| { let on = all.iter().filter(|t| t.get("group").str() == g && t.get("on").truthy()).count(); row(g, "", Ctl::Go(icon(g), format!("{on} on"), Hit::Mode(GROUPS + n))) }).collect())); }
                cards.push((String::new(), (1..=NAMES.len()).map(go).collect()));
            }
            STARTUP => {
                title = NAMES[0].0.into();
                if !self.asked_start { self.asked_start = true; out.push(Self::ask("start", "/tweaks/startup")); }
                let list = self.start.arr();
                say.push((if self.start == J::Null { "Looking\u{2026}" } else if self.start == J::Bool(false) { "Couldn't read this, try again later." } else if list.is_empty() { "Nothing opens by itself on this PC." } else { "These open by themselves when you sign in. Fewer means a quicker start." }.into(), false));
                cards.push((String::new(), list.iter().enumerate().map(|(i, a)| row(a.get("name").str(), if a.get("admin").truthy() { "Windows asks for permission" } else { "" }, Ctl::Switch(a.get("on").truthy(), Hit::Start(i)))).collect()));
            }
            ADVICE => {
                title = NAMES[2].0.into();
                say.push((if self.pc.is_empty() { "Reading your PC's parts\u{2026}".into() } else { self.pc.clone() }, false));
                for (n, (_, name)) in KINDS.iter().enumerate() { // (a kind this version doesn't know: under the last)
                    cards.push((name.to_string(), self.tips.arr().iter().filter(|t| KINDS.iter().position(|k| k.0 == t.get("kind").str()).unwrap_or(2) == n).map(|t| row(t.get("title").str(), t.get("text").str(), Ctl::None)).collect()));
                }
            }
            REMOVE => {
                title = NAMES[1].0.into();
                if !self.asked_apps { self.asked_apps = true; out.push(Self::ask("apps", "/tweaks/apps")); }
                let list = self.apps.arr();
                if list.is_empty() { say.push((if self.apps == J::Null { "Looking\u{2026}" } else if self.apps == J::Bool(false) { "Couldn't read this, try again later." } else { "None of the usual built-in apps are on this PC." }.into(), false)); }
                else {
                    say.push(("This can't be undone here. The Microsoft Store has most of them if you want one back, but no longer Maps or 3D Viewer.".into(), true));
                    end.push((if sure("remove") { "Uninstall them? Click again".into() } else { "Remove the ticked apps".into() }, "remove", false));
                }
                cards.push((String::new(), list.iter().enumerate().map(|(i, a)| row(a.get("name").str(), "", Ctl::Tick(self.tick.contains(a.get("id").str()), Hit::App(i)))).collect()));
            }
            KEEP => {
                title = NAMES[3].0.into();
                let mut v = vec![row("Save my tweaks", "A small file, to keep or to use on another PC", Ctl::Btn("Save\u{2026}".into(), Hit::Btn("twsave", 0), false)), row("Load tweaks", "Shows you the list first, nothing changes until you say so", Ctl::Btn("Open\u{2026}".into(), Hit::Btn("twload", 0), false))];
                if mine > 0 { v.push(row("Undo everything", format!("Puts back the {} duskscape. changed", if mine == 1 { "one tweak".into() } else { format!("{mine} tweaks") }), Ctl::Btn(if sure("undoall") { "Click again" } else { "Undo" }.into(), Hit::Btn("undoall", 0), false))); }
                cards.push((String::new(), v));
            }
            n => if let Some(g) = groups.get(n - GROUPS) {
                title = g.clone();
                // (a stronger one that was on when the page opened is not hidden)
                let (strong, plain): (Vec<_>, Vec<_>) = all.iter().enumerate().filter(|(_, t)| t.get("group").str() == g).partition(|(_, t)| t.get("level").str() == "more" && !self.was_on.as_ref().is_some_and(|w| w.contains(t.get("id").str())));
                more = !strong.is_empty();
                cards.push((String::new(), plain.iter().map(|(i, t)| self.tweak_row(*i, t, None)).collect()));
                if self.more && more { cards.push(("Stronger: these change the whole PC or give something up".into(), strong.iter().map(|(i, t)| self.tweak_row(*i, t, None)).collect())); }
            } else { say.push(("Checking your settings\u{2026}".into(), false)); }
        } }
        cards.retain(|c| !c.1.is_empty());
        shift(-fly_page(fly, 0, x + colw + 60.0));
        let mut y = y0;
        let first = self.mode == 0 && !picking;
        self.top(rt, x, &mut y, colw, &title, if first { Some(("Home", "gohome")) } else if picking && self.mode != 0 { Some(("Back", "twback")) } else { Some(("Tweaks", "twback")) }, first, view, acc);
        if !self.result.is_empty() && !finding && matches!(self.mode, 0 | KEEP) { // how the last change went (not over a list of switches: they would move under the mouse; the toast says it there)
            if let Some((l, n)) = gfx::lines(&f.b, &self.result, colw - 16.0, lu(19.6), 0.0, 5) { let h = n as f32 * lu(19.6); gfx::fill(rt, rect(x, y + 2.0, 3.0, h - 4.0), 1.5, acc); gfx::text(rt, &l, x + 12.0, y, gfx::c_text()); y += h + 14.0; }
        }
        for (t, warn) in &say { if let Some((l, n)) = gfx::lines(&f.p, t, colw - 8.0, lu(18.2), 0.0, 5) { gfx::text(rt, &l, x + 4.0, y, if *warn { GOLD } else { gfx::c_dim() }); y += n as f32 * lu(18.2) + 14.0; } }
        for (n, (title, rows)) in cards.iter().enumerate() {
            shift(fly_page(fly, 1 + n.min(3), view.right - x + 60.0));
            if !title.is_empty() { if let Some(l) = gfx::line(&f.b, title, colw, lu(19.6), 0.0) { gfx::text(rt, &l, x + 4.0, y + 4.0, gfx::c_dim()); } y += lu(19.6) + 12.0; }
            let w = colw - 2.0 * IN;
            let lays: Vec<Lay> = rows.iter().map(|r| lay(r, w, f)).collect();
            let h = lays.iter().map(|l| l.h).sum::<f32>() + 8.0;
            let card = rect(x, y, colw, h);
            gfx::fill(rt, card, 16.0, D2D1_COLOR_F { a: 0.82, ..pill.0 }); gfx::border(rt, card, 16.0, mix(edge, 0.6));
            let mut ry = y + 4.0;
            for (n, (r, l)) in rows.iter().zip(&lays).enumerate() {
                let a = rect(x + IN, ry, w, l.h);
                let ind = if matches!(r.ctl, Ctl::Go(..)) { 44.0 } else { 0.0 };
                if n > 0 { gfx::fill(rt, rect(a.left + ind, ry, w - ind, 1.0), 0.0, hex("#ffffff12", 1.0)); }
                if a.bottom >= view.top && a.top <= view.bottom { self.tweaks_line(rt, r, l, a, ind, acc, pill, view, f); }
                ry += l.h;
            }
            y += h + 16.0;
        }
        if more { self.more_bar(rt, x, &mut y, colw, self.more, Hit::More, view, acc, pill, edge); }
        let mut bx = x;
        for (label, b, main) in &end { bx = self.button(rt, bx, y, label, Hit::Btn(b, 0), *main, view, acc, pill) + 8.0; }
        if !end.is_empty() { y += 36.0 + 16.0; }
        y - 16.0 - y0
    }

    // one row in `a`: its words (`ind` in, past the icon), its control at the right, its details under both
    #[allow(clippy::too_many_arguments)]
    fn tweaks_line(&mut self, rt: &ID2D1RenderTarget, r: &Row, l: &Lay, a: D2D_RECT_F, ind: f32, acc: D2D1_COLOR_F, pill: (D2D1_COLOR_F, D2D1_COLOR_F), view: D2D_RECT_F, f: &Fonts) {
        let (x, right) = (a.left, a.right);
        let line_h = l.h - l.det.as_ref().map_or(0.0, |d| 8.0 + d.1 as f32 * 15.0); // (the row without its details)
        let mid = a.top + line_h / 2.0; let line = rect(x, a.top, right - x, line_h);
        let hov = self.hover_at(&line, view);
        if let Ctl::Go(icon, now, hit) = &r.ctl { // (the whole row opens it)
            let whole = rect(x - IN + 5.0, a.top + 1.0, right - x + 2.0 * IN - 10.0, l.h - 2.0);
            if self.hover_at(&whole, view) { gfx::fill(rt, whole, 11.0, hex("#ffffff0f", 1.0)); }
            let b = rect(x, mid - 15.0, 30.0, 30.0); gfx::fill(rt, b, 8.0, acc); gfx::svg_stroke(rt, icon, b.left + 6.0, b.top + 6.0, 18.0, 2.0, crate::nsetup::on_accent(acc));
            if let Some(t) = gfx::line(&f.row, now, 200.0, lu(19.6), 0.0) { gfx::text(rt, &t, right - 24.0 - t.width, mid - lu(19.6) / 2.0, gfx::c_dim()); }
            gfx::svg_stroke(rt, "M9 5l7 7-7 7", right - 16.0, mid - 8.0, 16.0, 2.2, gfx::c_dim());
            self.spots.push((vis(whole, view), hit.clone()));
        }
        let mut ty = mid - l.text_h / 2.0;
        if let Some((t, n)) = &l.name { gfx::text(rt, t, x + ind, ty, gfx::c_text()); ty += *n as f32 * lu(19.6) + 2.0; }
        if let Some((t, _)) = &l.help { gfx::text(rt, t, x + ind, ty, gfx::c_dim()); }
        match &r.ctl {
            Ctl::Go(..) | Ctl::None => {}
            Ctl::Switch(on, hit) => { crate::ncontrols::switch(rt, rect(right - 40.0, mid - 11.0, 40.0, 22.0), *on, hov, acc); self.spots.push((vis(line, view), hit.clone())); } // (the whole row is the switch)
            Ctl::Tick(on, hit) => {
                let b = rect(right - 18.0, mid - 9.0, 18.0, 18.0);
                if *on { gfx::fill(rt, b, 5.0, acc); gfx::svg_stroke(rt, "M5 12l5 5 9-10", b.left + 2.0, b.top + 2.0, 14.0, 3.0, crate::nsetup::on_accent(acc)); } else { gfx::border(rt, b, 5.0, if hov { acc } else { gfx::c_dim() }); }
                self.spots.push((vis(line, view), hit.clone()));
            }
            Ctl::Btn(t, hit, main) => { let w = gfx::width(&f.b, t, 0.0) + 32.0; self.button(rt, right - w, mid - 18.0, t, hit.clone(), *main, view, acc, pill); }
        }
        if let (Some(hit), true) = (&r.info, hov || l.det.is_some()) {
            let edge = right - if matches!(r.ctl, Ctl::Tick(..)) { 32.0 } else { 54.0 };
            if let Some(t) = gfx::line(&f.small, if l.det.is_some() { "Hide" } else { "Details" }, 60.0, lu(16.8), 0.0) {
                let b = rect(edge - t.width - 6.0, mid - 13.0, t.width + 12.0, 26.0);
                gfx::text(rt, &t, edge - t.width, mid - lu(16.8) / 2.0, if self.hover_at(&b, view) { acc } else { gfx::c_dim() });
                self.spots.push((vis(b, view), hit.clone()));
            }
        }
        if let Some((t, _)) = &l.det { gfx::text(rt, t, x, a.top + line_h - PAD + 8.0, gfx::c_dim()); }
    }
}
