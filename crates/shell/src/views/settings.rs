//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::shortcut::{Action, Clash};
use smooth_core::feeds::AirTrouble;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;
/// The top of the window, by which it is dragged.
pub const TITLE: f32 = 58.0;
/// A window that fills the screen keeps its rows this wide at most, so they stay easy to read.
const COLUMN: f32 = 1000.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Start => (g::TILES, tr("Start")),
        Page::Search => (g::SEARCH, tr("Search")),
        Page::Devices => (g::MOUSE, tr("Devices battery")),
        Page::Layout => (g::LANGUAGE, tr("Layout")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Clean => (g::BROOM, tr("Cleaning")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    // First, so that everything on it lies above.
    ui.spot(rect(a.x, a.y, a.w, TITLE), tr("Move"), 0.0, Act::MoveSettings).glow = None;
    let side = a.cut_left(NAV);
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(super::room(24.0), super::air(16.0));
    let mut head = a.cut_top(42.0);
    let big = ui.st.cfg.general.settings_big;
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(2.0);
    let (glyph, name) = if big { (g::RESTORE, tr("Restore")) } else { (g::MAXIMIZE, tr("Maximize")) };
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), glyph, name, Act::Maximize);
    head.cut_right(2.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::MINIMIZE, tr("Minimize"), Act::Minimize);
    if a.w > COLUMN {
        a = rect(a.x + ((a.w - COLUMN) / 2.0).floor(), a.y, COLUMN, a.h);
        head = rect(a.x, head.y, head.right() - a.x, head.h);
    }
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting; its sections become the branches of its item on the left.
    let (h, marks) = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, marks: vec![] };
        rows(&mut l, p);
        (1e5 - l.a.h, l.marks)
    };
    nav(ui, side, p, &marks, (h + 12.0 - a.h).max(0.0), a.h);
    ui.out.body = Some((a, h + 12.0));
}

/// The most sections a page has: the list on the left keeps room for them under any page.
const MOST_SECTIONS: f32 = 6.0;

/// The pages on the left. The open one has its sections under it, like a folder with the folders in it: a click on
/// one goes down the page to it, a click on the page itself folds them away.
fn nav(ui: &mut Ui, side: Rect, p: Page, marks: &[(char, String, f32)], limit: f32, view: f32) {
    let (st, c) = (ui.st, ui.c);
    let mut nav = side.inset(12.0, 12.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(8.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(8.0);
    // Every page, and the sections of the one with the most, have to fit in the height of the panel.
    let pages = Page::ALL.len() as f32;
    let step = ((nav.h - MOST_SECTIONS * 24.0) / pages).floor().clamp(26.0, 40.0);
    let sub = ((nav.h - step * pages) / MOST_SECTIONS).floor().clamp(24.0, 32.0);
    // One section alone is the page itself.
    let has = marks.len() >= 2;
    let open = has && !st.settings_folded;
    // The section in view: the one picked, or else the last one that begins in the top quarter of what is seen or
    // above it; at the very bottom, the last one.
    let lit = st.settings_section.filter(|i| *i < marks.len()).unwrap_or_else(|| {
        let down = st.settings_scroll;
        if limit > 0.0 && down >= limit - 2.0 {
            marks.len().saturating_sub(1)
        } else {
            marks.iter().rposition(|m| m.2 <= down + (view / 4.0).max(24.0)).unwrap_or(0)
        }
    });
    for x in Page::ALL {
        let r = nav.cut_top(step).inset(0.0, 2.0);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        let act = if on && has { Act::FoldSettings } else { Act::Open(What::Settings(x)) };
        ui.spot(r, name, 12.0, act).role = Role::Radio(on);
        let mut q = r.inset(12.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(12.0);
        if on && has {
            ui.p.icon(if open { g::DOWN } else { g::RIGHT }, q.cut_right(12.0), 9.0, c.faint);
            q.cut_right(4.0);
        }
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
        if !(on && open) {
            continue;
        }
        let from = nav.y;
        for (i, (glyph, label, y)) in marks.iter().enumerate() {
            let r = nav.cut_top(sub).inset(0.0, 1.0);
            let here = i == lit;
            ui.spot(r, label, 10.0, Act::Section(p, i, *y)).role = Role::Radio(here);
            let mut q = rect(r.x + 40.0, r.y, r.w - 44.0, r.h);
            ui.p.icon(*glyph, q.cut_left(16.0), 13.0, if here { c.accent } else { c.faint });
            q.cut_left(10.0);
            ui.text(label, q, 12.5, if here { 600 } else { 400 }, if here { c.text } else { c.dim });
        }
        // A thin line down from the page to its sections, as from a folder to what is in it.
        ui.p.fill(rect(r.x + 20.5, from + 2.0, 1.0, nav.y - from - 6.0), 0.5, c.line);
    }
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false, marks: vec![] }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// The sections met while measuring: their icon, name and how far down the page they begin.
    marks: Vec<(char, String, f32)>,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, glyph: char, s: &str) {
        if self.dry {
            self.marks.push((glyph, s.to_string(), self.a.y));
        }
        self.a.cut_top(super::room(8.0));
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// A sign of its own after the name of the section just begun.
    fn sign(&mut self, s: &str, draw: impl FnOnce(&Ui, Rect)) {
        if !self.dry {
            let w = self.ui.p.measure(s, 12.5, 600);
            draw(self.ui, rect(self.a.x + 4.0 + w + 8.0, self.a.y - 28.0 + 5.0, 18.0, 18.0));
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let (gap, drawn) = (super::room(8.0), if sub.is_empty() { 44.0 } else { 56.0 });
        let r = self.a.cut_top(super::room(drawn) + gap).inset(0.0, gap / 2.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            let y = q.cy() - 19.0;
            self.ui.text(title, rect(q.x, y, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, y + 20.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    /// An island: whether it is on the bar, and as its icon alone or with text.
    fn island(&mut self, title: &str, sub: &str, i: Island, on: bool, act: Act) {
        let worded = self.ui.st.cfg.worded(i).filter(|_| on);
        // The text copied last can stay off the bar while its island still says what it is.
        let mut names = vec![(tr("Icon"), false, false), (tr("With text"), true, false)];
        if i == Island::Clip {
            names.insert(1, (tr("Name"), true, true));
        }
        let short = i == Island::Clip && self.ui.st.cfg.bar.clip_name;
        let w = if worded.is_some() { names.iter().map(|n| self.ui.p.measure(n.0, 12.5, 600)).fold(0.0, f32::max) * names.len() as f32 + 26.0 * names.len() as f32 } else { 0.0 };
        let Some(r) = self.card(title, sub, 44.0 + if w > 0.0 { w + 14.0 } else { 0.0 }) else { return };
        self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        if let Some(now) = worded {
            let v = names.into_iter().map(|(l, text, name)| {
                let act = Act::Set(Rc::new(move |c: &mut Config| {
                    c.word(i, text);
                    if i == Island::Clip {
                        c.bar.clip_name = name;
                    }
                }));
                (l.to_string(), now == text && (!text || short == name), act)
            });
            let v: Vec<_> = v.collect();
            let from = self.ui.out.spots.len();
            self.ui.segments(rect(r.right() - ROW_PAD - 56.0 - w, r.cy() - 16.0, w, 32.0), &v);
            self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice with too many answers for the side of a row: they go under the title, across the whole card.
    fn choices(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let (gap, drawn) = (super::room(8.0), if sub.is_empty() { 88.0 } else { 100.0 });
        let r = self.a.cut_top(super::room(drawn) + gap).inset(0.0, gap / 2.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        self.ui.text(title, rect(q.x, q.y + 10.0, q.w, 20.0), 13.5, 400, c.text);
        if !sub.is_empty() {
            self.ui.text(sub, rect(q.x, q.y + 30.0, q.w, 18.0), 12.0, 400, c.faint);
        }
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(rect(q.x, r.bottom() - 48.0, q.w, 34.0), &v);
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    /// A choice too long for a row: what is chosen now, and a click opens the rest as a menu.
    fn drop(&mut self, title: &str, now: &str, act: Act) {
        let w = self.ui.p.measure(now, 13.0, 600) + 32.0 + 22.0;
        let Some(q) = self.row(title, "", w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        let c = self.ui.c;
        self.ui.button(r, None, "", Kind::Normal, act);
        if let Some(s) = self.ui.out.spots.last_mut() {
            (s.label, s.detail) = (now.into(), title.into());
        }
        self.ui.text(now, rect(r.x + 16.0, r.y, w - 48.0, r.h), 13.0, 600, c.text);
        self.ui.p.icon(g::DOWN, rect(r.right() - 32.0, r.y, 20.0, r.h), 10.0, c.dim);
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

/// Liquid glass, in the section of the glass: a look to start from, and each part of it by hand.
fn liquid(l: &mut List) {
    let st = l.ui.st;
    let lq = &st.cfg.look.liquid;
    let preset = |p: LiquidPreset| -> Pick { (preset_name(p), lq.preset == p, Rc::new(move |c: &mut Config| c.look.liquid.apply(p))) };
    l.pick(tr("Liquid glass"), if lq.preset == LiquidPreset::Custom && lq.slot.is_none() { tr("Set by hand") } else { "" }, &LiquidPreset::ALL.map(preset));
    // Looks of one's own: up to three, put on with a click, the next one kept from what is set now.
    let names: Vec<String> = (0..lq.saved.len()).map(|i| look_name(lq, i)).collect();
    let mut mine: Vec<Pick> = names.iter().enumerate().map(|(i, n)| -> Pick { (n.as_str(), lq.slot == Some(i), Rc::new(move |c: &mut Config| c.look.liquid.take(i))) }).collect();
    let fresh = !lq.saved.iter().any(|v| *v == lq.values());
    if lq.saved.len() < LiquidPreset::SLOTS && fresh {
        mine.push((tr("+ Save current"), false, Rc::new(|c: &mut Config| {
            c.look.liquid.slot = None;
            c.look.liquid.keep();
        })));
    }
    let sub = if lq.saved.is_empty() { tr("Set the sliders, then keep the look") } else { "" };
    if !mine.is_empty() {
        l.pick(tr("My presets"), sub, &mine);
    }
    if let Some(s) = lq.slot {
        let n = &names[s];
        l.field(tr("Name"), "", Field::LookName, &tr("Mine {}").replace("{}", &(s + 1).to_string()));
        if fresh {
            l.button(&tr("{} was changed").replace("{}", n), "", tr("Save"), Act::Set(Rc::new(|c: &mut Config| c.look.liquid.keep())));
        }
        l.button(&tr("Remove {}").replace("{}", n), "", tr("Remove"), Act::Set(Rc::new(move |c: &mut Config| c.look.liquid.forget(s))));
    }
    let knobs = [
        (tr("Refraction"), tr("How much the edge bends what is behind it"), lq.refraction),
        (tr("Depth"), tr("How thick the edge looks"), lq.depth),
        (tr("Light angle"), tr("Where the light falls from"), (lq.light_angle + 180.0) / 360.0),
        (tr("Highlight"), tr("How brightly the edge catches the light"), lq.light),
        (tr("Dispersion"), tr("Colours splitting at the edge"), lq.dispersion),
        (tr("Frost"), tr("How much the glass blurs"), lq.frost),
    ];
    for (n, (title, sub, v)) in knobs.into_iter().enumerate() {
        if let Some(q) = l.row(title, sub, 230.0) {
            let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
            l.ui.slider(r, v, None, title, Slide::Liquid(n as u8));
        }
    }
    // Only what is behind the window can be looked at instead.
    if st.cfg.look.glass == Glass::Live {
        l.toggle(tr("Bend what is really behind"), tr("Sharp, from the screen; uses the graphics card"), lq.honest, |c| c.look.liquid.honest ^= true);
        if lq.honest && !lq.off() {
            l.note(if st.honest { tr("Smooth is now left out of screenshots and streams, so that the glass does not see itself.") } else { tr("The screen could not be looked at, so the glass only imitates it.") });
        }
    }
}

/// A screen in a few words: its name or, with `main` beside it, where it is, and how many pixels it has.
fn display(d: &smooth_platform::power::Display, n: usize, main: Option<&smooth_platform::power::Display>) -> String {
    let px = format!("{} × {}", d.size.0, d.size.1);
    let Some(m) = main else {
        return if d.name.is_empty() { format!("{} {n}, {px}", tr("Screen")) } else { format!("{}, {px}", d.name) };
    };
    let side = match () {
        _ if d.at.0 >= m.at.0 + m.size.0 => tr("Right"),
        _ if d.at.0 + d.size.0 <= m.at.0 => tr("Left"),
        _ if d.at.1 < m.at.1 => tr("Top"),
        _ => tr("Bottom"),
    };
    format!("{px} · {side}")
}
/// What the user called a look of their own of liquid glass, or the name it comes with.
fn look_name(lq: &Liquid, i: usize) -> String {
    lq.names.get(i).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| tr("Mine {}").replace("{}", &(i + 1).to_string()))
}
fn profile_name(p: &Profile, i: usize) -> String {
    if p.name.is_empty() { tr("Profile {}").replace("{}", &(i + 1).to_string()) } else { p.name.clone() }
}
fn part_name(p: Part) -> (&'static str, &'static str) {
    match p {
        Part::Look => (tr("Appearance"), tr("Theme, glass, liquid glass, shape, motion")),
        Part::Bar => (tr("Bar"), tr("Place, islands, icons, Start")),
        Part::Devices => (tr("Devices battery"), tr("Look, names, icons, percent")),
        Part::Layout => (tr("Keyboard layout"), tr("Letters, flag")),
    }
}

/// Profiles: all of how Smooth looks kept under a name, put on with one click; each keeps only the parts it is told to.
fn profiles(l: &mut List) {
    let st = l.ui.st;
    let pr = &st.cfg.profiles;
    l.section(g::PERSON, tr("Profiles"));
    let names: Vec<String> = pr.saved.iter().enumerate().map(|(i, p)| profile_name(p, i)).collect();
    let mut tabs: Vec<Pick> = names.iter().enumerate().map(|(i, n)| -> Pick { (n.as_str(), pr.on == Some(i), Rc::new(move |c: &mut Config| Profiles::wear(c, i))) }).collect();
    if pr.saved.len() < Profiles::MOST {
        tabs.push((tr("+ New"), false, Rc::new(|c: &mut Config| Profiles::add(c))));
    }
    l.pick(tr("My profiles"), if pr.saved.is_empty() { tr("All of how Smooth looks, put on with one click") } else { "" }, &tabs);
    let Some(i) = pr.on.filter(|i| *i < pr.saved.len()) else { return };
    let p = &pr.saved[i];
    l.field(tr("Name"), "", Field::ProfileName, &tr("Profile {}").replace("{}", &(i + 1).to_string()));
    for part in Part::ALL {
        let (title, sub) = part_name(part);
        let has = p.has(part);
        l.switch(title, sub, has, Act::Set(Rc::new(move |c: &mut Config| {
            let now = c.clone();
            if let Some(p) = c.profiles.saved.get_mut(i) {
                if has { p.drop_part(part) } else { p.keep(part, &now) }
            }
        })));
    }
    if !p.worn(&st.cfg) {
        let keep = Act::Set(Rc::new(move |c: &mut Config| {
            let now = c.clone();
            if let Some(p) = c.profiles.saved.get_mut(i) {
                p.keep_again(&now);
            }
        }));
        l.button(&tr("{} was changed").replace("{}", &names[i]), tr("Keep the settings as they are now"), tr("Save"), keep);
    }
    l.button(&tr("Remove {}").replace("{}", &names[i]), "", tr("Remove"), Act::Set(Rc::new(move |c: &mut Config| Profiles::forget(c, i))));
}

pub fn preset_name(p: LiquidPreset) -> &'static str {
    match p {
        LiquidPreset::Ios => tr("Default"),
        LiquidPreset::Soft => tr("Soft"),
        LiquidPreset::Frosted => tr("Frosted"),
        LiquidPreset::Off => tr("No effects"),
        LiquidPreset::Custom => tr("Set by hand"),
    }
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Charge => tr("Devices battery"),
        Island::Weather => tr("Weather"),
        Island::Layout => tr("Keyboard layout"),
        Island::System => tr("Resources"),
        Island::Clean => tr("Cleaning"),
        Island::Games => tr("Games"),
        Island::Shelf => tr("Pinned games"),
        Island::Calculator => tr("Calculator"),
        Island::Snip => tr("Screenshot"),
        Island::Clip => tr("Last copied text"),
        Island::Air => tr("Air quality"),
    }
}

/// The way to a key of IQAir in three small drawings. They show what to do, not what the website looks like.
fn air_steps(l: &mut List) {
    let gap = super::room(8.0);
    let r = l.a.cut_top(124.0 + gap).inset(0.0, gap / 2.0);
    if l.dry {
        return;
    }
    let (c, ui) = (l.ui.c, &*l.ui);
    ui.p.fill(r, ROW_RADIUS, c.card);
    let q = r.inset(ROW_PAD, 0.0);
    let (between, h) = (28.0, 70.0);
    let w = (q.w - 2.0 * between) / 3.0;
    for (i, label) in [tr("Sign in"), tr("Create a Community key"), tr("Press Copy")].into_iter().enumerate() {
        let m = rect(q.x + i as f32 * (w + between), q.y + 14.0, w, h);
        ui.p.fill(m, 8.0, c.line);
        ui.p.stroke(m, 8.0, 1.0, c.line);
        let line = |x: f32, y: f32, w: f32| ui.p.fill(rect(x, y, w, 5.0), 2.5, c.faint);
        let (cx, cy) = (m.x + m.w / 2.0, m.cy());
        match i {
            0 => {
                ui.p.icon(g::PERSON, rect(cx - 10.0, m.y + 7.0, 20.0, 18.0), 15.0, c.dim);
                line(cx - 32.0, m.y + 31.0, 64.0);
                line(cx - 32.0, m.y + 41.0, 64.0);
                ui.p.fill(rect(cx - 32.0, m.y + 51.0, 64.0, 11.0), 4.0, c.accent);
            }
            1 => {
                ui.p.fill(rect(cx - 15.0, cy - 15.0, 30.0, 30.0), 15.0, c.accent);
                ui.p.icon(g::ADD, rect(cx - 15.0, cy - 15.0, 30.0, 30.0), 13.0, c.on_accent);
            }
            _ => {
                let bar = rect(m.x + 12.0, cy - 13.0, m.w - 24.0, 26.0);
                ui.p.stroke(bar, 6.0, 1.0, c.faint);
                let copy = rect(bar.right() - 27.0, bar.y + 3.0, 24.0, 20.0);
                ui.p.fill(copy, 5.0, c.accent);
                ui.p.icon(g::COPY, copy, 11.0, c.on_accent);
                ui.p.icon(g::KEY, rect(bar.x + 6.0, bar.y, 16.0, bar.h), 11.0, c.dim);
                let mut x = bar.x + 29.0;
                while x < copy.x - 8.0 {
                    ui.p.circle(x, bar.cy(), 2.0, c.dim);
                    x += 8.0;
                }
            }
        }
        if i < 2 {
            ui.p.icon(g::RIGHT, rect(m.right(), m.y, between, h), 11.0, c.faint);
        }
        ui.center(&format!("{}. {label}", i + 1), rect(m.x - 12.0, m.bottom() + 9.0, w + 24.0, 18.0), 12.0, 400, c.dim);
    }
}

fn action_name(a: Action) -> &'static str {
    match a {
        Action::Start => tr("Start and search"),
        Action::Home => tr("Home panel"),
        Action::Quick => tr("Quick settings"),
        Action::Resources => tr("Resources"),
        Action::Calendar => tr("Calendar"),
        Action::Clock => tr("Clock"),
        Action::Weather => tr("Weather"),
        Action::Clips => tr("What you copied"),
        Action::Sound => tr("Sound output"),
        Action::Mic => tr("Microphone on or off"),
        Action::Layouts => tr("Keyboard layouts"),
        Action::Tray => tr("Apps in the background"),
        Action::PlayPause => tr("Play or pause"),
        Action::NextTrack => tr("Next track"),
        Action::PrevTrack => tr("Previous track"),
        Action::Games => tr("Games"),
        Action::Panels => tr("Hide or show the islands"),
        Action::PanelsPin => tr("Pin or unpin the islands"),
        Action::EdgeBottom => tr("Hide the bottom edge"),
        Action::EdgeTop => tr("Hide the top edge"),
        Action::EdgeLeft => tr("Hide the left edge"),
        Action::EdgeRight => tr("Hide the right edge"),
        Action::Settings => tr("Smooth settings"),
    }
}

/// Where on the screen a part of an edge is.
fn nook_name(n: Nook) -> &'static str {
    match (n.rim, n.part) {
        (Rim::Bottom, Stretch::Start) => tr("Bottom left"),
        (Rim::Bottom, Stretch::Middle) => tr("Bottom"),
        (Rim::Bottom, Stretch::End) => tr("Bottom right"),
        (Rim::Top, Stretch::Start) => tr("Top left"),
        (Rim::Top, Stretch::Middle) => tr("Top"),
        (Rim::Top, Stretch::End) => tr("Top right"),
        (Rim::Left, Stretch::Start) => tr("Left, high"),
        (Rim::Left, Stretch::Middle) => tr("Left"),
        (Rim::Left, Stretch::End) => tr("Left, low"),
        (Rim::Right, Stretch::Start) => tr("Right, high"),
        (Rim::Right, Stretch::Middle) => tr("Right"),
        (Rim::Right, Stretch::End) => tr("Right, low"),
    }
}

/// One shortcut of the user's own: its keys, which a click records anew, and a way back to the ones it came with.
fn shortcut(l: &mut List, a: Action) {
    let (cfg, recording) = (&l.ui.st.cfg.shortcuts, l.ui.st.recording == Some(a));
    let keys = cfg.get(a);
    let changed = keys != a.default_keys();
    let (title, shown) = (action_name(a), keys.map(|k| k.shown()));
    let sub = match keys.and_then(|k| k.clash()) {
        Some(Clash::Windows) => tr("Windows uses these keys too; Smooth goes first"),
        Some(Clash::Programs) => tr("Programs may use these keys; Smooth goes first"),
        Some(Clash::AltGr) => tr("On some layouts these keys type a letter"),
        None => "",
    };
    let label = if recording { tr("Press the keys…") } else { shown.as_deref().unwrap_or(tr("Not set")) };
    let w = l.ui.p.measure(label, 12.5, 600) + 24.0;
    let Some(mut q) = l.row(title, sub, w + 40.0) else { return };
    let c = l.ui.c;
    let r = rect(q.right() - w, q.cy() - 15.0, w, 30.0);
    l.ui.spot(r, &format!("{title}: {label}"), 9.0, Act::Record(Some(a)));
    l.ui.p.fill(r, 9.0, c.track);
    if recording {
        l.ui.p.stroke(r, 9.0, 1.5, c.accent);
    }
    l.ui.center(label, r, 12.5, 600, if recording { c.accent } else if keys.is_some() { c.text } else { c.faint });
    if changed && !recording {
        q.cut_right(w + 6.0);
        let name = tr("Back to default");
        let s = l.ui.icon_button(q.cut_right(30.0).center(28.0, 28.0), g::UNDO, name, Act::Set(Rc::new(move |c| c.shortcuts.reset(a))));
        s.tip = Some(name.into());
        s.detail = title.into();
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(g::SLIDERS, tr("Basics"));
            l.drop(tr("Language"), &super::menu::language(st, cfg.general.language), Act::Open(What::Menu(Menu::Language)));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Auto") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section(g::MOUSE, tr("Pointer"));
            let sub = match cfg.general.shake {
                Shake::Glass => tr("A magnifier opens and follows the pointer. It closes when the mouse rests or you click"),
                Shake::Pointer => tr("It grows while you shake the mouse, as on a Mac"),
            };
            l.toggle(tr("Shake to find the pointer"), sub, cfg.general.shake_pointer, |c| c.general.shake_pointer ^= true);
            if cfg.general.shake_pointer {
                l.pick(tr("What a shake shows"), "", picks!(cfg.general.shake, general.shake; tr("Magnifier") => Shake::Glass, tr("Large pointer") => Shake::Pointer));
                if let Some(q) = l.row(tr("How large it grows"), "", 284.0) {
                    let c = l.ui.c;
                    let value = rect(q.right() - 48.0, q.cy() - 10.0, 48.0, 20.0);
                    let r = rect(q.right() - 284.0, q.cy() - 15.0, 228.0, 30.0);
                    l.ui.slider(r, (cfg.general.shake_size - 1.5) / 3.5, None, tr("How large it grows"), Slide::Shake);
                    let n = format!("{:.2}", cfg.general.shake_size);
                    let n = n.trim_end_matches('0').trim_end_matches('.');
                    l.ui.right(&format!("\u{d7}{}", n.replace('.', ",")), value, 12.5, 400, c.text);
                }
            }
            l.section(g::SCREEN, "Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
            l.section(g::UNDO, tr("Defaults"));
            let title = tr("Reset all settings");
            let back = if st.reset_kept { tr("Puts everything back as it was before the reset") } else { tr("Works after a reset: puts everything back as it was") };
            let two = [
                (tr("Reset"), tr("Looks, bar, shortcuts and the rest become as at the first start"), Some(Act::Open(What::Menu(Menu::Reset)))),
                (tr("Bring back"), back, st.reset_kept.then_some(Act::ResetBack)),
            ];
            let wide = two.each_ref().map(|b| l.ui.p.measure(b.0, 13.0, 600) + 32.0);
            if let Some(q) = l.row(title, tr("Your name, pins, games, accounts and profiles stay"), wide[0] + wide[1] + 8.0) {
                let mut x = q.right() - wide[0] - wide[1] - 8.0;
                for ((label, tip, act), w) in two.into_iter().zip(wide) {
                    let r = rect(x, q.cy() - 16.0, w, 32.0);
                    x += w + 8.0;
                    let s = match act {
                        Some(act) => l.ui.button(r, None, label, Kind::Normal, act),
                        // Nothing was reset yet, so there is nothing to bring back; pointing at it says so.
                        None => {
                            l.ui.center(label, r, 13.0, 600, l.ui.c.faint);
                            let s = l.ui.spot(r, label, 14.0, Act::None);
                            s.glow = None;
                            s
                        }
                    };
                    (s.detail, s.tip) = (tip.into(), Some(tip.into()));
                }
            }
        }
        Page::Look => {
            profiles(l);
            l.section(g::THEME, tr("Theme and font"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            // Glass and liquid glass are one thing: what the panels are made of.
            l.section(g::DROP, tr("Glass"));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            paint(l);
            liquid(l);
            l.section(g::SHAPE, tr("Shape"));
            l.pick(
                tr("Airiness"),
                tr("Room inside panels, islands and between them"),
                picks!(cfg.look.air, look.air; tr("Compact") => Air::Compact, tr("As usual") => Air::Normal, tr("Spacious") => Air::Airy),
            );
            roundness(l);
            l.section(g::LAYERS, tr("Shadow"));
            shadows(l);
            l.section(g::SPARKLE, tr("Motion"));
            l.choices(
                tr("Panels appear"),
                tr("How panels and pop-ups come out"),
                picks!(cfg.look.appear, look.appear; tr("Like iOS") => Appear::Ios, tr("Fade") => Appear::Fade, tr("Slide") => Appear::Slide, tr("Lamp") => Appear::Lamp),
            );
            hovers(l);
            l.choices(
                tr("Icons under the wheel"),
                tr("Turn the wheel over the apps on the bar when not all of them are shown"),
                picks!(cfg.look.roll, look.roll; tr("Ribbon") => Roll::Ribbon, tr("Drum") => Roll::Drum, tr("Flip") => Roll::Flip, tr("Melt") => Roll::Melt),
            );
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(g::TASKBAR, tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.choices(
                tr("How the bar stands"),
                "",
                picks!(cfg.bar.stand, bar.stand; tr("Separate islands") => Stand::Islands, tr("Dock, as on a Mac") => Stand::Dock, tr("Strip, as in Windows") => Stand::Strip),
            );
            // Which screens there are, and which of them have a bar too.
            let main = st.displays.first().map_or(String::new(), |d| format!("{}: {}", tr("Main screen"), display(d, 1, None)));
            l.toggle(tr("Duplicate on other screens"), &main, cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if let (true, [first, others @ ..]) = (cfg.bar.all_screens, &st.displays[..]) {
                for (n, d) in others.iter().enumerate() {
                    let key = d.key.clone();
                    let title = if d.name.is_empty() { format!("{} {}", tr("Screen"), n + 2) } else { d.name.clone() };
                    let sub = display(&smooth_platform::power::Display { name: String::new(), ..d.clone() }, n + 2, Some(first));
                    l.switch(&title, &sub, st.has_bar(d), Act::Set(Rc::new(move |c| {
                        let off = &mut c.bar.screens_off;
                        match off.iter().position(|k| *k == key) {
                            Some(at) => drop(off.remove(at)),
                            None => off.push(key.clone()),
                        }
                    })));
                }
            }
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.pick(
                tr("Hide by itself"),
                tr("Touch the edge of the screen to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            if cfg.bar.hide == Hide::Never && cfg.bar.rims().iter().any(|r| *r != cfg.bar.edge.into()) {
                let sub = if cfg.bar.docks_over { "" } else { tr("Maximised windows end beside them") };
                l.toggle(tr("Islands at the edges over windows"), sub, cfg.bar.docks_over, |c| c.bar.docks_over ^= true);
            }
            // Each corner and edge of each screen that has islands.
            let keys = st.bar_keys();
            let several = st.displays.len() > 1;
            for (n, d) in st.displays.iter().enumerate().filter(|(_, d)| st.has_bar(d)) {
                let away = st.tucked_on(d.monitor);
                let nooks = cfg.bar.nooks(&st.order_on(d.monitor));
                let pick = |k: Nook| -> Pick {
                    let (on, key, keys) = (away.contains(&k), d.key.clone(), keys.clone());
                    (nook_name(k), on, Rc::new(move |c| c.bar.tuck(&key, &keys, k, !on)))
                };
                let picks: Vec<Pick> = nooks.into_iter().map(pick).collect();
                let name = if several { display(d, n + 1, None) } else { tr("Windows go all the way there; touch the edge to look").into() };
                match &picks[..] {
                    [(_, on, change)] => l.switch(tr("Hide until the edge is touched"), &name, *on, Act::Set(change.clone())),
                    _ => l.choices(tr("Hide until the edge is touched"), &name, &picks),
                }
            }
            l.section(g::GRID, tr("Islands"));
            l.note(tr("Drag islands along the bar to arrange them, or away from it, to any edge of the screen."));
            l.pick(
                tr("Length of the pill"),
                tr("As the last song, but no longer than this"),
                picks!(cfg.bar.pill, bar.pill; tr("Short") => PillSize::Short, tr("Medium") => PillSize::Medium, tr("Long") => PillSize::Long),
            );
            if !cfg.bar.docks.is_empty() || !cfg.bar.homes.is_empty() {
                l.button(tr("Islands apart from the bar"), tr("And those on one screen only"), tr("Bring back"), Act::Set(Rc::new(|c| {
                    c.bar.docks.clear();
                    c.bar.homes.clear();
                })));
            }
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            let gauge = |i: &Island| Gauges::PARTS.contains(i) || *i == Island::System;
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray && !gauge(i)) {
                let on = cfg.bar.order.contains(&i);
                l.island(island_name(i), "", i, on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
                if on && i == Island::Clip {
                    l.toggle(tr("Hide passwords"), tr("What looks like a password or a key gets stars on the island"), cfg.bar.clip_mask, |c| c.bar.clip_mask ^= true);
                }
            }
            // Processor, memory, disks and network: four islands, or one with a small task manager.
            let merged = cfg.bar.merged();
            l.island(
                tr("Resources as one island"),
                tr("A click shows what loads the computer"),
                Island::System,
                merged,
                Act::Set(Rc::new(move |c| if merged { c.bar.split_gauges() } else { c.bar.merge_gauges() })),
            );
            for i in Gauges::PARTS {
                if merged {
                    l.switch(island_name(i), tr("On the resources island"), cfg.bar.gauges.has(i), Act::Set(Rc::new(move |c| c.bar.gauges.flip(i))));
                } else {
                    let on = cfg.bar.order.contains(&i);
                    l.island(island_name(i), "", i, on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
                }
            }
            if cfg.bar.order.contains(&Island::Disk) || merged && cfg.bar.gauges.disk {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            if cfg.bar.order.contains(&Island::Charge) {
                l.button(tr("Devices battery"), "", tr("Set up"), Act::Open(What::Settings(Page::Devices)));
            }
            l.button(tr("Keyboard layout"), "", tr("Set up"), Act::Open(What::Settings(Page::Layout)));
            l.section(g::GAMEPAD, tr("Games"));
            l.toggle(tr("Pinned games apart"), tr("In a panel of their own: drag its top to the other side, its edge to widen it"), cfg.library.shelf, |c| c.library.shelf ^= true);
            if cfg.library.shelf {
                l.pick(tr("Side of the pinned games"), "", picks!(cfg.library.shelf_left, library.shelf_left; tr("Left") => true, tr("Right") => false));
            }
            l.note(tr("Whose games the Games island shows. Only what the launchers keep on this computer is read."));
            for x in smooth_core::config::Launcher::ALL {
                let on = cfg.library.launchers.contains(&x);
                let there = st.games.is_none() || st.launchers.contains(&x);
                l.switch(
                    x.name(),
                    if there { "" } else { tr("Not found on this computer") },
                    on,
                    Act::Set(Rc::new(move |c| if on { c.library.launchers.retain(|l| *l != x) } else { c.library.launchers.push(x) })),
                );
            }
            l.section(g::APPS, tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.pick(
                tr("Icons at once"),
                tr("The wheel brings the others"),
                picks!(cfg.bar.apps_most, bar.apps_most; tr("All that fit") => 0, "4" => 4, "6" => 6, "8" => 8, "10" => 10, "12" => 12),
            );
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(g::HOME, tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.note(tr("The calendar and tasks are by the clock: point at the date, click it to write something down."));
            l.section(g::FOCUS, tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(g::SEARCH, tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(g::INFO, tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Start => {
            l.section(g::TILES, tr("Start"));
            l.pick(tr("Icons in Start"), "", picks!(cfg.bar.start_size, bar.start_size; tr("Small") => StartSize::Small, tr("Normal") => StartSize::Normal, tr("Large") => StartSize::Large));
            l.pick(
                tr("Where Start opens"),
                "",
                picks!(cfg.bar.start_place, bar.start_place; tr("At the bottom") => StartPlace::Bottom, tr("Centre") => StartPlace::Middle, tr("At the button") => StartPlace::Button, tr("Left") => StartPlace::Left, tr("Right") => StartPlace::Right),
            );
            if cfg.bar.start_w > 0.0 || cfg.bar.start_h > 0.0 {
                let size = format!("{} × {}", cfg.bar.start_w as u32, cfg.bar.start_h as u32);
                l.button(tr("Size of Start"), &size, tr("Reset"), Act::Set(Rc::new(|c| (c.bar.start_w, c.bar.start_h) = (0.0, 0.0))));
            } else {
                l.note(tr("Drag the edges or the corner of Start to make it as big as you like."));
            }
            l.toggle(tr("Fold the pinned apps"), tr("Only the first rows, like Windows; the rest one click away"), cfg.bar.start_folded, |c| c.bar.start_folded ^= true);
            l.pick(tr("Rows while folded"), tr("The button beside Pinned folds and unfolds them too"), picks!(cfg.bar.start_fold_rows, bar.start_fold_rows; "1" => 1, "2" => 2, "3" => 3, "4" => 4));
            l.toggle(tr("Show recent files"), tr("Files opened lately, under the pinned apps"), cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
        }
        Page::Layout => {
            let on = cfg.bar.order.contains(&Island::Layout);
            l.section(g::TASKBAR, tr("Bar"));
            l.switch(tr("Layout island on the bar"), tr("Otherwise it sits beside the clock"), on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Layout) } else { c.bar.order.push(Island::Layout) })));
            l.pick(tr("Letters"), "", picks!(cfg.bar.layout_letters, bar.layout_letters; tr("Three") => LayoutLetters::Three, tr("Two") => LayoutLetters::Two));
            l.toggle(tr("Country flag"), tr("Beside the letters"), cfg.bar.layout_flag, |c| c.bar.layout_flag ^= true);
            l.toggle(tr("Always in Latin letters"), tr("RUS instead of РУС"), cfg.bar.layout_latin, |c| c.bar.layout_latin ^= true);
            l.section(g::LANGUAGE, tr("Installed now"));
            let all: Vec<_> = if st.layouts.is_empty() { st.layout.iter().cloned().collect() } else { st.layouts.clone() };
            for k in &all {
                let flag = cfg.bar.layout_flag;
                if let Some(q) = l.row(&k.name, "", if flag { 92.0 } else { 56.0 }) {
                    let ui = &*l.ui;
                    let c = ui.c;
                    let chip = rect(q.right() - 46.0, q.cy() - 12.0, 46.0, 24.0);
                    ui.p.fill(chip, 7.0, c.track);
                    ui.center(&super::bar::layout_short(st, k), chip, 11.5, 700, c.text);
                    if flag {
                        let fl = rect(chip.x - 34.0, q.cy() - 8.5, 24.0, 17.0);
                        super::flags::draw(ui.p, &c, &k.country, fl);
                    }
                }
            }
            l.button(tr("Add a language"), tr("Search among all layouts Windows has"), tr("Find"), Act::FindLanguage);
            l.section(g::DOWNLOAD, tr("Windows language packs"));
            let mut tags: Vec<String> = vec![];
            for k in &all {
                let tag = smooth_platform::keyboard::tag(k.hkl);
                if tag.is_empty() || tags.contains(&tag) {
                    continue;
                }
                if st.packs.iter().any(|p| p.eq_ignore_ascii_case(&tag)) {
                    l.row(&k.name, tr("The pack is installed"), 0.0);
                } else {
                    l.button(&k.name, tr("Windows in this language, spelling and handwriting"), tr("Get the pack"), Act::LanguagePack(tag.clone()));
                }
                tags.push(tag);
            }
            l.note(tr("Windows downloads a pack itself and asks for administrator rights. The layout works without it."));
            l.button(tr("Language settings"), tr("Add or remove layouts in Windows"), tr("Open settings"), Act::Url("ms-settings:regionlanguage".into()));
            l.section(g::SWITCH, tr("Switching"));
            l.note(tr("Win+Space switches to the other layout. With more than two, a list opens in the middle of the screen: Space, the arrows or the wheel go through it, Enter, a digit or a click switches, Esc closes. Typing a name finds any other layout to add. Hold Win and press Space again and again to switch when Win is let go."));
        }
        Page::Devices => {
            let on = cfg.bar.order.contains(&Island::Charge);
            l.section(g::TASKBAR, tr("Bar"));
            l.switch(tr("Battery island on the bar"), tr("Headsets, mice and keyboards on Bluetooth or their own dongle"), on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Charge) } else { c.bar.order.push(Island::Charge) })));
            l.pick(tr("Look"), "", picks!(cfg.bar.charge_style, bar.charge_style; tr("Battery") => ChargeStyle::Battery, tr("Half ring") => ChargeStyle::Arc));
            l.toggle(tr("Device names"), tr("On the battery island"), cfg.bar.charge_name, |c| c.bar.charge_name ^= true);
            l.toggle(tr("Device icons"), tr("On the battery island"), cfg.bar.charge_icon, |c| c.bar.charge_icon ^= true);
            if cfg.bar.charge_style == ChargeStyle::Battery {
                l.toggle(tr("Percent inside the battery"), "", cfg.bar.charge_percent, |c| c.bar.charge_percent ^= true);
            }
            l.section(g::MOUSE, tr("Found now"));
            if st.charged.is_empty() {
                l.note(tr("No devices that report their battery"));
            }
            for d in &st.charged {
                let sub = match () {
                    _ if d.asleep => format!("{}% · {}", d.level, tr("Asleep, last known")),
                    _ if d.charging => format!("{}% · {}", d.level, tr("Charging")),
                    _ => format!("{}%", d.level),
                };
                l.row(&d.name, &sub, 0.0);
            }
            l.note(tr("A device that falls asleep keeps its last level, drawn faint, until it answers again."));
        }
        Page::Alerts => {
            l.section(g::BELL, tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(g::CODE, "T3 Code");
            // Under the title, across the card: beside it the explanation had no room.
            l.choices(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(g::MAIL, tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(g::KEY, tr("Your shortcuts"));
            for a in Action::ALL {
                shortcut(l, a);
            }
            l.note(tr("Click the keys and press new ones. Esc leaves them as they are, Backspace removes them."));
            l.section(g::SCREEN, tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(g::KEYBOARD, tr("Built in"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(g::REPORT, tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            if st.claude_ready {
                l.row("Claude Code", tr("Connected: limits update while you use it"), 0.0);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(g::PERSON, tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(g::TASKBAR, tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(g::BELL, tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(g::SUN, tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(g::LEAF, tr("Air quality"));
            let col = st.air.as_ref().map_or(l.ui.c.dim, |a| super::bar::air_color(a.level()));
            l.sign(tr("Air quality"), |ui, r| super::bar::gas_mask(ui, r, col));
            let sub = match (&st.air, st.air_trouble) {
                _ if cfg.weather.air_key.is_empty() => tr("A free key from your account at IQAir"),
                _ if cfg.weather.town.is_none() => tr("Choose a town above first"),
                (_, Some(AirTrouble::Key)) => tr("IQAir does not accept this key"),
                (_, Some(AirTrouble::Often)) => tr("The limit of the key is used up for now"),
                (_, Some(AirTrouble::Silent)) => tr("IQAir does not answer; trying again soon"),
                (Some(_), None) => tr("Connected; refreshes every half hour"),
                (None, None) => tr("Asking IQAir…"),
            };
            l.field(tr("IQAir key"), sub, Field::AirKey, tr("Paste the key"));
            if cfg.weather.air_key.is_empty() {
                air_steps(l);
                l.button(tr("Get a key"), tr("Sign in, copy the key, and it is filled in by itself"), tr("Connect IQAir"), Act::AirKey(true));
                l.button(tr("With Google, or already signed in"), tr("Copy the key there within 15 minutes"), tr("Open in the browser"), Act::AirKey(false));
            }
            l.button(tr("Map of the air"), tr("Stations and pollution around your town"), tr("Open"), Act::AirMap);
            let own = cfg.bar.order.contains(&Island::Air);
            l.switch(tr("Air on an island of its own"), "", own, Act::Set(Rc::new(move |c| c.bar.split_air(!own))));
            if !own && !cfg.weather.air_key.is_empty() {
                l.toggle(tr("Air on the weather island"), "", cfg.weather.air_bar, |c| c.weather.air_bar ^= true);
            }
            l.section(g::CALENDAR, tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(g::PERSON, tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Clean => {
            let (s, on) = (&st.clean, &cfg.cleaning);
            let ready = s.found.as_ref().map(|f| f.chosen(on));
            l.section(g::BROOM, tr("Disk space"));
            if s.busy {
                l.row(if s.found.is_some() { tr("Cleaning…") } else { tr("Counting…") }, tr("You can close this window"), 0.0);
            } else if s.sure {
                l.button(tr("Delete for good?"), tr("What is lost cannot be brought back"), tr("Delete"), Act::Clean);
                l.button(tr("Leave everything as it is"), "", tr("Cancel"), Act::CleanNot);
            } else {
                let n = ready.unwrap_or(0);
                let title = format!("{} {}", tr("Can be freed:"), bytes(n));
                let sub = s.gone.as_ref().map(|g| format!("{} {}", tr("Freed:"), bytes(g.sizes.iter().sum()))).unwrap_or_default();
                if n > 0 {
                    l.button(&title, &sub, tr("Clean"), Act::Clean);
                } else {
                    l.row(&title, &sub, 0.0);
                }
            }
            if let Some(f) = s.found.as_ref().filter(|f| !f.open.is_empty() && (on.browsers || on.cookies)) {
                l.note(&format!("{} {}. {}", tr("Open now:"), f.open.join(", "), tr("Close a browser to have it cleaned, or it is skipped.")));
            }
            let size = |x: Litter, about: &str| match &s.found {
                Some(f) => format!("{} · {about}", bytes(f.size(x))),
                None => about.to_string(),
            };
            l.section(g::CHECK, tr("Without loss"));
            l.toggle(tr("Browser cache"), &size(Litter::Browsers, tr("Copies of pages and pictures; sites load them again")), on.browsers, |c| c.cleaning.browsers ^= true);
            l.toggle(tr("Temporary files"), &size(Litter::Temp, tr("Only those older than a week")), on.temp, |c| c.cleaning.temp ^= true);
            l.toggle(tr("Shader cache"), &size(Litter::Shaders, tr("The first start of a game takes longer")), on.shaders, |c| c.cleaning.shaders ^= true);
            l.toggle(tr("Crash reports"), &size(Litter::Crashes, tr("What programs wrote down as they crashed")), on.crashes, |c| c.cleaning.crashes ^= true);
            l.section(g::SHIELD, tr("With a loss"));
            l.toggle(tr("Cookies"), &size(Litter::Cookies, tr("You will have to sign in to websites again")), on.cookies, |c| c.cleaning.cookies ^= true);
            l.toggle(tr("Recycle Bin"), &size(Litter::Bin, tr("Deleted files cannot be restored after that")), on.bin, |c| c.cleaning.bin ^= true);
            l.note(tr("Saved passwords, history and bookmarks are never touched."));
        }
        Page::Privacy => {
            l.section(g::LOCK, tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(g::GLOBE, tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), air quality (IQAir), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(g::INFO, smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

/// The colour the windows are painted, as Windows can paint its taskbar and Start, and how much of it.
fn paint(l: &mut List) {
    let st = l.ui.st;
    let look = &st.cfg.look;
    let cur = look.paint.clone();
    if let Some(q) = l.row(tr("Window colour"), tr("Like the taskbar in Windows"), 321.0) {
        let c = l.ui.c;
        let choices = ["", "accent", "windows", "#3b82f6", "#8b5cf6", "#ec4899", "#ef4444", "#f97316", "#22c55e", "#6b7280"];
        let mut x = q.right();
        for hex in choices.iter().rev() {
            let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
            x -= 31.0;
            let col = match *hex {
                "" => None,
                "windows" => Some(st.look.accent.map_or(st.pal.accent, smooth_core::color::rgb)),
                "accent" => Some(st.pal.accent),
                _ => smooth_core::color::Color::parse(hex),
            };
            match col {
                Some(col) => l.ui.p.circle(r.cx(), r.cy(), 10.0, col),
                // Not painted: an empty ring, struck through.
                None => {
                    l.ui.p.ring(r.cx(), r.cy(), 9.3, 1.4, 1.0, c.dim, c.dim);
                    l.ui.p.line((r.cx() - 6.2, r.cy() + 6.2), (r.cx() + 6.2, r.cy() - 6.2), 1.4, c.dim);
                }
            }
            let letter = match *hex {
                "accent" => "A",
                "windows" => "W",
                _ => "",
            };
            if let Some(col) = col.filter(|_| !letter.is_empty()) {
                let ink = if col.contrast(smooth_core::color::rgb(0x101014)) >= col.contrast(smooth_core::color::Color::WHITE) { smooth_core::color::rgb(0x101014) } else { smooth_core::color::Color::WHITE };
                l.ui.center(letter, r, 11.0, 600, ink);
            }
            if *hex == cur {
                l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
            }
            let v = hex.to_string();
            let name = match *hex {
                "" => tr("Not painted"),
                "accent" => tr("Accent"),
                "windows" => tr("As in Windows"),
                _ => hex,
            };
            l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.paint = v.clone()))).role = Role::Radio(*hex == cur);
        }
    }
    if cur.is_empty() {
        return;
    }
    if let Some(q) = l.row(tr("Fill"), tr("How much of the colour goes into the glass"), 284.0) {
        let c = l.ui.c;
        let value = rect(q.right() - 48.0, q.cy() - 10.0, 48.0, 20.0);
        let r = rect(q.right() - 284.0, q.cy() - 15.0, 228.0, 30.0);
        l.ui.slider(r, look.paint_amount, None, tr("Fill"), Slide::Paint);
        l.ui.right(&format!("{}%", (look.paint_amount * 100.0).round() as u32), value, 12.5, 400, c.text);
    }
    l.toggle(tr("Islands too"), tr("The islands on the bar, not only the panels"), look.paint_islands, |c| c.look.paint_islands ^= true);
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

fn shadow_name(p: Shadow) -> &'static str {
    match p {
        Shadow::None => tr("No shadow"),
        Shadow::Soft => tr("Soft shadow"),
        Shadow::Floating => tr("Floating"),
        Shadow::Deep => tr("Deep"),
        Shadow::Crisp => tr("Crisp"),
    }
}

/// What a roundness is called, and how round a panel is with it.
fn roundness_name(r: Roundness) -> (&'static str, &'static str) {
    match r {
        Roundness::Sharp => (tr("Strict"), "12 px"),
        Roundness::Neat => (tr("Neat"), "16 px"),
        Roundness::Soft => (tr("Soft corners"), "24 px"),
        Roundness::Round => (tr("Round"), "32 px"),
        Roundness::Capsule => (tr("Capsules"), "\u{221e}"),
    }
}

/// The roundnesses to choose from, each as a small panel with two rows, over an island, on the same bright picture.
/// The corners are worked out as the real ones are, at half the size. Under them a slider for any radius between.
fn roundness(l: &mut List) {
    const TILE: f32 = 122.0;
    const GAP: f32 = 8.0;
    const LABEL: f32 = 38.0;
    const HEAD: f32 = 60.0;
    const SLIDE: f32 = 44.0;
    let card = l.a.cut_top(HEAD + TILE + 14.0 + 8.0 + SLIDE).inset(0.0, 4.0);
    if l.dry {
        return;
    }
    let ui = &mut *l.ui;
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(card, ROW_RADIUS, c.card);
    let q = card.inset(ROW_PAD, 0.0);
    let title = tr("Roundness");
    ui.text(title, rect(q.x, q.y + 9.0, q.w, 20.0), 13.5, 400, c.text);
    ui.text(tr("Corners of panels, islands, buttons and cards"), rect(q.x, q.y + 29.0, q.w, 18.0), 12.0, 400, c.faint);
    let (bg, frost) = (st.icon(crate::icons::BACKDROP), st.icon(crate::icons::BACKDROP_FROST));
    let n = Roundness::ALL.len() as f32;
    let w = (q.w - GAP * (n - 1.0)) / n;
    for (i, p) in Roundness::ALL.into_iter().enumerate() {
        let r = rect(q.x + i as f32 * (w + GAP), card.y + HEAD, w, TILE);
        // A radius set by hand lights the ready one it equals, if any.
        let on = match st.cfg.look.radius {
            Some(px) => p.panel() == Some(px),
            None => st.cfg.look.roundness == p,
        };
        let pic = rect(r.x, r.y, r.w, r.h - LABEL);
        match &bg {
            Some(b) => ui.p.image(b, pic, 10.0, 1.0),
            None => ui.p.fill(pic, 10.0, c.track),
        }
        let k = p.factor();
        // Worked out as the real ones at twice the size, then halved.
        let inner_corner = |drawn: f32, w: f32, h: f32| smooth_compose::painter::corner_at(k, drawn * 2.0, w * 2.0, h * 2.0) / 2.0;
        smooth_compose::painter::with_round(1.0, || {
            ui.p.clip(pic);
            let panel = rect(pic.x + 10.0, pic.y + 9.0, pic.w - 20.0, 44.0);
            let pr = super::radius_at(k, &What::Home, panel.h * 2.0) / 2.0;
            if let Some(f) = &frost {
                ui.p.image_part(f, pic, panel, pr, 1.0);
            }
            let g = st.glass_pal(&What::Home);
            ui.p.fill_gradient(panel, pr, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
            ui.p.stroke(panel.inset(0.5, 0.5), (pr - 0.5).max(0.0), 1.0, c.rim);
            for (n, part) in [(0.0, 1.0), (1.0, 0.62)] {
                let row = rect(panel.x + 6.0, panel.y + 6.0 + n * 17.0, ((panel.w - 12.0) * part).round(), 13.0);
                ui.p.fill(row, inner_corner(7.0, row.w, row.h), c.text.alpha(0.13));
            }
            // A button at the end of the second row.
            let button = rect(panel.right() - 6.0 - 16.0, panel.y + 6.0 + 17.0 + 2.0, 16.0, 9.0);
            ui.p.fill(button, inner_corner(4.0, button.w, button.h), c.accent);
            let island = rect((pic.cx() - 26.0).round(), pic.bottom() - 19.0, 52.0, 13.0);
            let ir = super::radius_at(k, &What::Island(Island::Apps), island.h * 2.0) / 2.0;
            if let Some(f) = &frost {
                ui.p.image_part(f, pic, island, ir, 1.0);
            }
            let g = st.glass_pal(&What::Island(Island::Apps));
            ui.p.fill_gradient(island, ir, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
            ui.p.stroke(island.inset(0.5, 0.5), (ir - 0.5).max(0.0), 1.0, c.rim);
            ui.p.unclip();
        });
        let (name, size) = roundness_name(p);
        ui.center(name, rect(r.x + 2.0, pic.bottom() + 5.0, r.w - 4.0, 18.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.center(size, rect(r.x + 2.0, pic.bottom() + 22.0, r.w - 4.0, 14.0), 10.5, 400, c.faint);
        if on {
            ui.p.stroke(pic.inset(-1.5, -1.5), 11.5, 2.0, c.accent);
        }
        let s = ui.spot(r, name, 10.0, Act::Set(Rc::new(move |c: &mut Config| (c.look.roundness, c.look.radius) = (p, None))));
        s.role = Role::Radio(on);
        s.detail = title.into();
    }
    // Any radius from 4 to 44, in steps of 2 pixels; capsules sit at its far end. Over 32 only panels grow rounder:
    // what is inside them stops at `painter::MOST`.
    let mut row = rect(q.x, card.y + HEAD + TILE + 8.0, q.w, 36.0);
    let px = st.cfg.look.panel_radius();
    let name = tr("Radius");
    ui.text(name, row.cut_left(ui.p.measure(name, 13.5, 400).ceil() + 16.0), 13.5, 400, c.text);
    let value = row.cut_right(52.0);
    row.cut_right(8.0);
    let v = px.map_or(1.0, Look::radius_share);
    ui.slider(row.center(row.w, 28.0), v, None, name, Slide::Radius);
    let shown = px.map_or("\u{221e}".to_string(), |r| format!("{} px", r as u32));
    ui.right(&shown, value, 12.5, 400, c.text);
}

/// What a way of answering the pointer is called, and where it comes from.
fn hover_name(h: Hover) -> (&'static str, &'static str) {
    match h {
        Hover::Magnify => (tr("Magnify"), "macOS Dock"),
        Hover::Lift => (tr("Lift"), "Material Design"),
        Hover::Sway => (tr("Sway"), tr("iOS, arranging icons")),
        Hover::Jelly => (tr("Jelly"), "animate.css"),
        Hover::Glow => (tr("Light only"), "Windows 11"),
    }
}

/// The ways icons answer the pointer, each drawn as a moment of it: a small bar with the first apps on the same
/// bright picture, the pointer on the one in the middle. Choosing one shows it on the real bar too.
fn hovers(l: &mut List) {
    const COLS: usize = 3;
    const TILE: f32 = 124.0;
    const GAP: f32 = 10.0;
    const LABEL: f32 = 38.0;
    const HEAD: f32 = 60.0;
    const SLOT: f32 = 28.0;
    const ICON: f32 = 17.0;
    let rows = Hover::ALL.len().div_ceil(COLS) as f32;
    let card = l.a.cut_top(HEAD + rows * TILE + (rows - 1.0) * GAP + 14.0 + 8.0).inset(0.0, 4.0);
    if l.dry {
        return;
    }
    let ui = &mut *l.ui;
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(card, ROW_RADIUS, c.card);
    let q = card.inset(ROW_PAD, 0.0);
    let title = tr("Icons under the pointer");
    ui.text(title, rect(q.x, q.y + 9.0, q.w, 20.0), 13.5, 400, c.text);
    ui.text(tr("Apps on the bar. The chosen one shows itself there at once."), rect(q.x, q.y + 29.0, q.w, 18.0), 12.0, 400, c.faint);
    let (bg, frost) = (st.icon(crate::icons::BACKDROP), st.icon(crate::icons::BACKDROP_FROST));
    // The first apps of the bar; plain squares while their icons are not there.
    let pics: Vec<_> = st.tasks.iter().take(5).map(|t| st.icon(st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id))).collect();
    let squares = [0x5b8def, 0xf2994a, 0x27ae60, 0xeb5757, 0x9b51e0].map(smooth_core::color::rgb);
    let ratio = SLOT / super::bar::slot();
    let w = (q.w - GAP * (COLS - 1) as f32) / COLS as f32;
    for (n, h) in Hover::ALL.into_iter().enumerate() {
        let (col, row) = ((n % COLS) as f32, (n / COLS) as f32);
        // A last row that is not full stands in the middle.
        let short = (COLS - (Hover::ALL.len() - (n / COLS) * COLS).min(COLS)) as f32;
        let r = rect(q.x + (col + short / 2.0) * (w + GAP), card.y + HEAD + row * (TILE + GAP), w, TILE);
        let on = st.cfg.look.hover == h;
        let pic = rect(r.x, r.y, r.w, r.h - LABEL);
        match &bg {
            Some(b) => ui.p.image(b, pic, 10.0, 1.0),
            None => ui.p.fill(pic, 10.0, c.track),
        }
        ui.p.clip(pic);
        // A little bar of glass along the bottom of the picture.
        let (bw, bh) = (SLOT * 5.0 + 16.0, 29.0);
        let bar = rect((pic.cx() - bw / 2.0).round(), (pic.bottom() - bh - 8.0).round(), bw, bh);
        if let Some(f) = &frost {
            ui.p.image_part(f, pic, bar, bh / 2.0, 1.0);
        }
        let g = st.glass_pal(&What::Island(Island::Apps));
        ui.p.fill_gradient(bar, bh / 2.0, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
        ui.p.stroke(bar.inset(0.5, 0.5), bh / 2.0 - 0.5, 1.0, c.rim);
        let x_of = |i: usize| bar.x + 8.0 + SLOT * (i as f32 + 0.5);
        let ground = bar.cy() + ICON / 2.0;
        // The light under the pointer.
        let glow = if h == Hover::Glow { c.glow.alpha((c.glow.a * 2.4).min(0.6)) } else { c.glow };
        ui.p.fill(rect(x_of(2) - SLOT / 2.0 + 1.0, bar.y + 2.0, SLOT - 2.0, bh - 4.0), 8.0, glow);
        let lens = crate::surface::lens_units(h);
        for (i, square) in squares.into_iter().enumerate() {
            let x = x_of(i);
            let d = (i as f32 - 2.0) * SLOT;
            // How it stands: moved, grown, turned, squashed.
            let (mut dx, mut dy, mut grow, mut deg, mut squash) = (0.0, 0.0, 1.0, 0.0, (1.0, 1.0));
            if let Some(s) = lens {
                let (g, mx, my) = s.at(d / ratio);
                (grow, dx, dy) = (g, mx * ratio, my * ratio);
            } else if i == 2 {
                match h {
                    Hover::Lift => dy = -6.0,
                    Hover::Sway => deg = -14.0,
                    Hover::Jelly => squash = (1.28, 0.76),
                    _ => {}
                }
            }
            if h == Hover::Sway && i == 2 {
                let mark = c.text.alpha(0.5);
                ui.p.arc(x, ground, ICON + 4.0, 1.4, 0.89, 0.96, mark);
                ui.p.arc(x, ground, ICON + 4.0, 1.4, 0.04, 0.11, mark);
            }
            let base = rect(x + dx - ICON / 2.0, ground + dy - ICON, ICON, ICON);
            let pic = pics.get(i).cloned().flatten();
            ui.p.turned((x + dx, ground + dy), deg, (grow * squash.0, grow * squash.1), |p| match &pic {
                Some(b) => p.image_fit(b, base, 1.0),
                None => p.fill_gradient(base, 4.0, &[(0.0, square), (1.0, square.alpha(0.78))], false),
            });
        }
        // The pointer, its tip on the lower corner of the middle icon, so that the icon still shows.
        let (px, py) = (x_of(2) + ICON * 0.3, ground - 2.0);
        let arrow = [(0.0, 0.0), (0.0, 13.0), (3.2, 10.0), (5.6, 15.2), (7.6, 14.3), (5.3, 9.3), (9.6, 9.3)].map(|(x, y)| (px + x * 0.85, py + y * 0.85));
        ui.p.shape(&arrow, smooth_core::color::Color::WHITE, Some((1.0, smooth_core::color::Color::BLACK.alpha(0.75))));
        ui.p.unclip();
        let (name, from) = hover_name(h);
        ui.center(name, rect(r.x + 2.0, pic.bottom() + 5.0, r.w - 4.0, 18.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.center(from, rect(r.x + 2.0, pic.bottom() + 22.0, r.w - 4.0, 14.0), 10.5, 400, c.faint);
        if on {
            ui.p.stroke(pic.inset(-1.5, -1.5), 11.5, 2.0, c.accent);
        }
        let s = ui.spot(r, name, 10.0, Act::Set(Rc::new(move |c: &mut Config| c.look.hover = h)));
        s.role = Role::Radio(on);
        s.detail = title.into();
    }
}

/// The shadows to choose from, each under a small panel on the same bright picture, so that they can be compared.
fn shadows(l: &mut List) {
    const COLS: usize = 3;
    const TILE: f32 = 136.0;
    const LABEL: f32 = 28.0;
    let gap = super::room(8.0);
    let rows = Shadow::ALL.len().div_ceil(COLS) as f32;
    let block = l.a.cut_top(rows * TILE + (rows - 1.0) * gap + gap);
    if l.dry {
        return;
    }
    let ui = &mut *l.ui;
    let (st, c) = (ui.st, ui.c);
    let (bg, frost) = (st.icon(crate::icons::BACKDROP), st.icon(crate::icons::BACKDROP_FROST));
    let w = (block.w - gap * (COLS - 1) as f32) / COLS as f32;
    for (n, p) in Shadow::ALL.into_iter().enumerate() {
        let (col, row) = ((n % COLS) as f32, (n / COLS) as f32);
        let r = rect(block.x + col * (w + gap), block.y + gap / 2.0 + row * (TILE + gap), w, TILE);
        let on = st.cfg.look.shadow == p;
        ui.p.fill(r, ROW_RADIUS, c.card);
        let pic = rect(r.x + 8.0, r.y + 8.0, r.w - 16.0, r.h - 16.0 - LABEL + 8.0);
        match &bg {
            Some(b) => ui.p.image(b, pic, 10.0, 1.0),
            None => ui.p.fill(pic, 10.0, c.track),
        }
        // A small panel a little above the middle, so that a shadow falling down has room.
        let (fw, fh) = ((pic.w * 0.52).round(), (pic.h * 0.46).round());
        let frame = rect((pic.cx() - fw / 2.0).round(), (pic.cy() - fh / 2.0 - 4.0).round(), fw, fh);
        let round = smooth_compose::painter::corner(12.0, fw, fh);
        ui.p.clip(pic);
        if p != Shadow::None {
            if let Some(s) = st.icon(&crate::icons::shadow_key(p, fw, fh, round, c.dark)) {
                let reach = crate::icons::shadow_reach(p);
                ui.p.image_stretch(&s, rect(frame.x - reach, frame.y - reach, fw + 2.0 * reach, fh + 2.0 * reach), 1.0);
            }
        }
        // The glass: what is behind it frosted, tinted as the real one, and its rim.
        if let Some(f) = &frost {
            ui.p.image_part(f, pic, frame, 12.0, 1.0);
        }
        let g = st.glass_pal(&What::Home);
        ui.p.fill_gradient(frame, 12.0, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
        ui.p.stroke(frame.inset(0.5, 0.5), 11.5, 1.0, c.rim);
        let line = |ui: &mut Ui, y: f32, part: f32, a: f32| ui.p.fill(rect(frame.x + 10.0, frame.y + y, ((fw - 20.0) * part).round(), 4.0), 2.0, c.text.alpha(a));
        line(ui, 10.0, 0.7, 0.55);
        line(ui, 18.0, 0.45, 0.3);
        ui.p.unclip();
        let label = shadow_name(p);
        ui.center(label, rect(r.x + 4.0, pic.bottom() + 2.0, r.w - 8.0, r.bottom() - pic.bottom() - 4.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        if on {
            ui.p.stroke(r.inset(0.75, 0.75), ROW_RADIUS - 0.75, 1.5, c.accent);
        }
        let s = ui.spot(r, label, ROW_RADIUS, Act::Set(Rc::new(move |c: &mut Config| c.look.shadow = p)));
        s.role = Role::Radio(on);
        s.detail = tr("Shadow").into();
    }
}
