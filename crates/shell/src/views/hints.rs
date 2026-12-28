//! Small things that say how to do something: tooltips with keys in them, the list of keyboard layouts with the keys
//! that switch between them, and the same list in the middle of the screen to choose from with the keys.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const CAP_H: f32 = 20.0;
const CAP_PAD: f32 = 7.0;
const CAP_GAP: f32 = 4.0;
const LINE: f32 = 24.0;

/// A tip with keys: the first line says what it is, every other one `what it does \t Key+Key`.
pub fn keyed(t: &str) -> bool {
    t.contains('\n')
}
fn caps(keys: &str) -> Vec<&str> {
    keys.split('+').map(str::trim).filter(|k| !k.is_empty()).collect()
}
fn caps_width(sh: &Shared, keys: &str) -> f32 {
    caps(keys).iter().map(|k| sh.measure(k, 11.5, 600, None).0.ceil() + CAP_PAD * 2.0 + CAP_GAP).sum::<f32>() - CAP_GAP
}
/// Keys as little keycaps, ending at the right edge of `r`. Returns the room they took, with a gap before them.
pub fn draw_caps(ui: &Ui, r: Rect, keys: &str) -> f32 {
    let c = ui.c;
    let mut x = r.right();
    for k in caps(keys).into_iter().rev() {
        let w = ui.p.measure(k, 11.5, 600).ceil() + CAP_PAD * 2.0;
        x -= w;
        let q = rect(x, r.cy() - CAP_H / 2.0, w, CAP_H);
        ui.p.fill(q, 6.0, c.track);
        ui.p.fill(rect(q.x, q.bottom() - 2.0, q.w, 2.0), 1.0, c.line);
        ui.center(k, q, 11.5, 600, c.text);
        x -= CAP_GAP;
    }
    r.right() - x + 10.0
}

fn keyed_pad() -> f32 {
    super::clear(12.0, 9.0, 60.0).min(18.0)
}
pub fn keyed_size(sh: &Shared, t: &str) -> (f32, f32) {
    let mut lines = t.lines();
    let title = lines.next().unwrap_or("");
    let mut w = sh.measure(title, 12.5, 600, None).0;
    let mut n = 0.0;
    for l in lines {
        let (what, keys) = l.split_once('\t').unwrap_or((l, ""));
        w = w.max(sh.measure(what, 12.0, 400, None).0 + 16.0 + caps_width(sh, keys));
        n += 1.0;
    }
    ((w.min(420.0) + 2.0 * keyed_pad()).ceil(), 12.0 + 20.0 + n * LINE + 8.0)
}

pub fn draw_keyed(ui: &mut Ui, t: &str) {
    let c = ui.c;
    let mut a = ui.p.area().inset(keyed_pad(), 0.0);
    a.cut_top(8.0);
    let mut lines = t.lines();
    ui.text(lines.next().unwrap_or(""), a.cut_top(20.0), 12.5, 600, c.text);
    a.cut_top(4.0);
    for l in lines {
        let r = a.cut_top(LINE);
        let (what, keys) = l.split_once('\t').unwrap_or((l, ""));
        let w = draw_caps(ui, r, keys);
        ui.text(what, rect(r.x, r.y, r.w - w, r.h), 12.0, 400, c.dim);
    }
}

const LW: f32 = 352.0;
/// Padding of the panel, with the room the user wants.
fn pad() -> f32 {
    super::air(8.0)
}
const ROW: f32 = 40.0;

fn shown(st: &State) -> Vec<smooth_platform::keyboard::Layout> {
    if st.layouts.is_empty() {
        st.layout.iter().cloned().collect()
    } else {
        st.layouts.clone()
    }
}
/// The keys that switch, besides clicking: ours first.
fn switch_keys(st: &State) -> Vec<(String, &'static str)> {
    let mut v = vec![(format!("Win+{}", tr("Space")), tr("Next layout"))];
    if st.cfg.general.win_key {
        v.push((format!("Win+Shift+{}", tr("Space")), tr("Previous layout")));
    }
    v.extend(st.layout_keys.iter().map(|k| (k.clone(), tr("Windows shortcut"))));
    v
}

pub fn layouts_size(st: &State) -> (f32, f32) {
    let n = shown(st).len() as f32;
    (LW, pad() + n * ROW + 8.0 + switch_keys(st).len() as f32 * 28.0 + 8.0 + 2.0 * 38.0 + pad())
}

pub fn layouts(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(pad(), pad());
    let now = st.layout_pick.or(st.layout.as_ref().map(|l| l.hkl));
    for l in shown(st) {
        let r = a.cut_top(ROW);
        let on = Some(l.hkl) == now;
        if on {
            ui.p.fill(r.inset(0.0, 2.0), 11.0, c.accent.alpha(0.16));
        }
        let s = ui.spot(r.inset(0.0, 2.0), &l.name, 11.0, Act::Layout(l.hkl));
        s.role = Role::Radio(on);
        layout_row(ui, &l, r, on, on);
    }
    a.cut_top(4.0);
    ui.p.fill(rect(a.x + 6.0, a.y, a.w - 12.0, 1.0), 0.0, c.line);
    a.cut_top(4.0);
    for (keys, what) in switch_keys(st) {
        let r = a.cut_top(28.0).inset(8.0, 0.0);
        let w = draw_caps(ui, r, &keys);
        ui.text(what, rect(r.x, r.y, r.w - w, r.h), 12.0, 400, c.dim);
    }
    a.cut_top(8.0);
    let lines = [(g::ADD, tr("Add a language"), Act::FindLanguage), (g::SETTINGS, tr("Language settings"), Act::Url("ms-settings:regionlanguage".into()))];
    for (glyph, label, act) in lines {
        let b = a.cut_top(38.0);
        let s = ui.spot(b, label, 11.0, act);
        s.glow = Some(11.0);
        let mut q = b.inset(8.0, 0.0);
        ui.p.icon(glyph, q.cut_left(18.0), 14.0, c.dim);
        q.cut_left(8.0);
        ui.p.icon(g::RIGHT, q.cut_right(16.0), 10.0, c.faint);
        ui.text(label, q, 13.0, 400, c.text);
    }
}

/// One layout in a list: the flag of its country if the bar shows flags, its letters on a chip (coloured when `lit`),
/// its name, and a tick when it is the one in use.
fn layout_row(ui: &mut Ui, l: &smooth_platform::keyboard::Layout, r: Rect, lit: bool, ticked: bool) {
    let mut r = layout_chip(ui, l, r, lit);
    let c = ui.c;
    if ticked {
        ui.p.icon(g::CHECK, r.cut_right(30.0), 12.0, c.accent);
    }
    ui.text(&l.name, r, 13.0, if lit { 600 } else { 400 }, c.text);
}
/// The flag and the letters of a layout; the room left beside them.
fn layout_chip(ui: &mut Ui, l: &smooth_platform::keyboard::Layout, mut r: Rect, lit: bool) -> Rect {
    let (st, c) = (ui.st, ui.c);
    if st.cfg.bar.layout_flag {
        r.cut_left(super::clear(8.0, 12.0, 40.0));
        let fl = r.cut_left(24.0).center(24.0, (24.0 / super::flags::RATIO).round());
        super::flags::draw(ui.p, &c, &l.country, fl);
        r.cut_left(10.0);
    } else {
        r.cut_left(8.0);
    }
    let chip = r.cut_left(46.0).center(46.0, 24.0);
    ui.p.fill(chip, 7.0, if lit { c.accent } else { c.track });
    ui.center(&super::bar::layout_short(st, l), chip, 11.5, 700, if lit { c.on_accent } else { c.text });
    r.cut_left(12.0);
    r
}

const PICK_W: f32 = 400.0;
const PICK_ROW: f32 = 44.0;
const PICK_FIELD: f32 = 40.0;
const PICK_FOOT: f32 = 36.0;
/// How many of those found are on the screen at once; the rest are under them.
pub const FOUND: usize = 7;

/// What the search in the picker has found.
pub enum Found<'a> {
    /// In use already.
    Have(smooth_platform::keyboard::Layout),
    Add(&'a smooth_platform::keyboard::Known),
}
/// The picker shows what it found rather than the layouts in use.
pub fn searching(st: &State) -> bool {
    st.layout_add || !st.draft(Field::Language).trim().is_empty()
}
/// The layouts that answer what was typed: those in use first, then the ones that can be added, the best at the top.
pub fn found(st: &State) -> Vec<Found<'_>> {
    let q = st.draft(Field::Language);
    let same = |a: isize, b: isize| a as u32 == b as u32;
    let mut hits: Vec<_> = st.languages.iter().filter_map(|k| Some((k.answers(q)?, k))).collect();
    // The order of the names stays among equals.
    hits.sort_by_key(|h| h.0);
    let in_use = |k: &smooth_platform::keyboard::Known| st.layouts.iter().find(|l| same(l.hkl, k.layout.hkl));
    let mut out: Vec<_> = if q.trim().is_empty() { vec![] } else { hits.iter().filter_map(|h| in_use(h.1)).map(|l| Found::Have(l.clone())).collect() };
    out.extend(hits.iter().filter(|h| in_use(h.1).is_none()).map(|h| Found::Add(h.1)));
    out
}

/// The layouts in the middle of the screen: Win+Space with more than two of them. Typing looks for one among all that
/// Windows has.
pub fn picker_size(st: &State, _: &Shared) -> (f32, f32) {
    let p = super::air(12.0);
    let rows = if searching(st) { FOUND } else { shown(st).len() };
    (PICK_W, 2.0 * p + PICK_FIELD + super::room(8.0) + rows as f32 * super::room(PICK_ROW) + 9.0 + PICK_FOOT)
}

pub fn picker(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let p = super::air(12.0);
    let mut a = ui.p.area().inset(p, p);
    ui.field(a.cut_top(PICK_FIELD), Field::Language, tr("Find a language or layout"), Some(g::SEARCH), 14.0);
    a.cut_top(super::room(8.0));
    let foot = a.cut_bottom(PICK_FOOT + 9.0);
    let look = searching(st);
    if look {
        found_rows(ui, a);
    } else {
        let now = st.layout.as_ref().map(|l| l.hkl);
        for (i, l) in shown(st).into_iter().enumerate() {
            let r = a.cut_top(super::room(PICK_ROW)).inset(0.0, 2.0);
            let lit = Some(l.hkl) == st.layout_pick;
            pick_row(ui, r, &l.name, lit, Act::Layout(l.hkl));
            let mut row = r;
            // The digit picks it at once.
            if i < 9 {
                ui.center(&(i + 1).to_string(), row.cut_right(super::clear(26.0, 12.0, r.h) + 2.0), 11.5, 600, c.faint);
            }
            layout_row(ui, &l, row, lit, Some(l.hkl) == now);
        }
    }
    ui.p.fill(rect(foot.x + 6.0, foot.y + 4.0, foot.w - 12.0, 1.0), 0.0, c.line);
    let foot = rect(foot.x, foot.y + 9.0, foot.w, PICK_FOOT).inset(8.0, 0.0);
    let adds = look && matches!(found(st).get(st.language_at), Some(Found::Add(_)));
    let halves = foot.columns(2, 16.0);
    for (half, (keys, what)) in halves.into_iter().zip([("↑+↓", tr("Choose")), ("Enter", if adds { tr("Add") } else { tr("Switch") })]) {
        let w = draw_caps(ui, half, keys);
        ui.text(what, rect(half.x, half.y, half.w - w, half.h), 12.0, 400, c.dim);
    }
}
fn pick_row(ui: &mut Ui, r: Rect, name: &str, lit: bool, act: Act) {
    let c = ui.c;
    if lit {
        ui.p.fill(r, 12.0, c.accent.alpha(0.14));
        ui.out.ring = Some((r, 12.0));
    }
    let s = ui.spot(r, name, 12.0, act);
    s.role = Role::Radio(lit);
    s.glow = None;
}
fn found_rows(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let all = found(st);
    if all.is_empty() {
        let (title, sub) = if st.languages.is_empty() { (tr("Looking…"), "") } else { (tr("Nothing found"), st.draft(Field::Language)) };
        return ui.empty(a, g::LANGUAGE, title, sub);
    }
    for (i, f) in all.iter().enumerate().skip(st.language_from).take(FOUND) {
        let r = a.cut_top(super::room(PICK_ROW)).inset(0.0, 2.0);
        let lit = i == st.language_at;
        match f {
            Found::Have(l) => {
                pick_row(ui, r, &l.name, lit, Act::Language(i));
                layout_row(ui, l, r, lit, true);
            }
            Found::Add(k) => {
                pick_row(ui, r, &format!("{}: {}, {}", tr("Add"), k.local, k.kind), lit, Act::Language(i));
                let mut row = r;
                ui.p.icon(g::ADD, row.cut_right(36.0), 12.0, if lit { c.accent } else { c.faint });
                let row = layout_chip(ui, &k.layout, row, lit);
                ui.text(&k.local, rect(row.x, row.cy() - 17.0, row.w, 18.0), 13.0, if lit { 600 } else { 400 }, c.text);
                ui.text(&k.kind, rect(row.x, row.cy() + 1.0, row.w, 15.0), 11.5, 400, c.faint);
            }
        }
    }
}
