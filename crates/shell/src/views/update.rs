//! A new version: what is new in it, and the button that brings it.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::release::{self, Note, Version};
use smooth_core::{rect, Rect};

const W: f32 = 440.0;
/// Padding of the panel, with the room the user wants.
fn pad() -> f32 {
    super::air(24.0)
}
const HEAD: f32 = 46.0;
const FOOT: f32 = 38.0;
/// The notes scroll when there are more than fit in here.
const NOTES: f32 = 280.0;

/// Each note with its place in a column of this width, and the height of them all.
fn places<'a>(sh: &Shared, notes: &'a [Note], w: f32) -> (Vec<(&'a Note, Rect)>, f32) {
    let mut y = 0.0;
    let list = notes.iter().enumerate().map(|(i, n)| {
        let (text, x, size, weight, gap) = match n {
            Note::Version(t) => (t, 0.0, 15.0, 600, if i > 0 { 20.0 } else { 0.0 }),
            Note::Head(t) => (t, 0.0, 12.5, 600, if i > 0 { 12.0 } else { 0.0 }),
            Note::Item(t) => (t, 16.0, 13.0, 400, 7.0),
            Note::Text(t) => (t, 0.0, 13.0, 400, 7.0),
        };
        let h = sh.measure(text, size, weight, Some(w - x)).1.ceil();
        y += if i > 0 { gap } else { 0.0 };
        let at = rect(x, y, w - x, h);
        y += h;
        (n, at)
    });
    (list.collect(), y)
}
/// Room for what went wrong, if something did.
fn trouble(st: &State, sh: &Shared) -> f32 {
    match &st.update.stage {
        Stage::Failed(e) => 16.0 + sh.measure(e, 12.5, 400, Some(W - 2.0 * pad())).1.ceil().min(68.0),
        _ => 0.0,
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let notes = places(sh, &st.update.notes(), W - 2.0 * pad()).1;
    let notes = if notes > 0.0 { notes.min(NOTES) + 16.0 } else { 0.0 };
    (W, (pad() + HEAD + notes + trouble(st, sh) + 16.0 + FOOT + pad() - 4.0).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let u = &st.update;
    let mut a = ui.p.area().inset(pad(), pad());
    a.h += 4.0;
    let mut head = a.cut_top(HEAD);
    ui.icon_button(rect(head.right() - 26.0, head.y - 4.0, 30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(34.0);
    crate::logo::draw(st, ui.p, head.cut_left(40.0).center(44.0, 44.0));
    head.cut_left(12.0);
    let own = Version::own();
    let newer = u.newer().is_some();
    let shown = u.newer().map_or(own, |r| r.version);
    ui.text(&format!("{} {}", crate::logo::NAME, shown.name()), rect(head.x, head.y + 1.0, head.w, 25.0), 19.0, 600, c.text);
    let sub = match (&u.stage, newer) {
        (_, true) => tr("You have {}").replace("{}", &own.name()),
        (Stage::Looking, _) => tr("Looking for a new version…").into(),
        _ if u.looked.is_some() => tr("This is the newest version").into(),
        // Nobody has asked GitHub, so there is nothing to say about others.
        _ => tr("Changes in this version").into(),
    };
    ui.text(&sub, rect(head.x, head.y + 26.0, head.w, 18.0), 12.5, 400, c.dim);

    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(16.0);
    if let Stage::Failed(e) = &u.stage {
        let r = a.cut_bottom(trouble(st, ui.p.shared()));
        ui.para(e, rect(r.x, r.y + 16.0, r.w, r.h - 16.0), 12.5, c.bad);
    }
    a.cut_top(16.0);
    let h = places(ui.p.shared(), &u.notes(), a.w).1;
    if h > 0.0 {
        ui.out.body = Some((a, h));
        if !u.busy() {
            let label = tr("All changes");
            let w = ui.p.measure(label, 13.0, 600) + 26.0;
            // The words, not the invisible button, line up with what is above.
            foot.x -= 13.0;
            foot.w += 13.0;
            ui.button(foot.cut_left(w), None, label, Kind::Quiet, Act::Url(u.newer().map_or_else(|| release::log_page(smooth_core::i18n::code()), |r| r.page.clone())));
        }
    }
    let part = match u.stage {
        Stage::Fetching(v) => Some((v, tr("Fetching the new version"))),
        Stage::Ready => Some((1.0, tr("Starting it"))),
        _ => None,
    };
    if let Some((v, label)) = part {
        // The button has become as wide as the work is long, and fills up.
        let r = foot;
        let done = r.w * v;
        for (x, w, back, ink) in [(done, r.w - done, c.track, c.text), (0.0, done, c.accent, c.on_accent)] {
            ui.p.clip(rect(r.x + x, r.y, w, r.h));
            ui.p.fill(r, 14.0, back);
            ui.center(label, r, 13.0, 600, ink);
            ui.p.unclip();
        }
        ui.spot(r, label, 14.0, Act::None).glow = None;
        return;
    }
    let mut last = |label: &str, kind, act| {
        let w = (ui.p.measure(label, 13.0, 600) + 36.0).max(92.0);
        ui.button(foot.cut_right(w), None, label, kind, act);
        foot.cut_right(8.0);
    };
    if newer {
        last(if matches!(u.stage, Stage::Failed(_)) { tr("Try again") } else { tr("Update now") }, Kind::Primary, Act::Update);
        last(tr("Later"), Kind::Quiet, Act::Close);
    } else {
        last(tr("Close"), Kind::Normal, Act::Close);
    }
}

pub fn body(ui: &mut Ui) {
    render_notes(ui, &ui.st.update.notes());
}

fn archive() -> Vec<Note> {
    release::news(smooth_core::i18n::code(), Some(Version(0, 0, 0)), Version::own())
}

pub fn history(ui: &mut Ui) {
    let mut a = ui.p.area().inset(pad(), pad());
    let mut header = a.cut_top(38.);
    ui.icon_button(header.cut_right(30.).center(30., 30.), g::CLOSE, tr("Close"), Act::Close);
    ui.text(tr("Changelog"), header, 19., 600, ui.c.text);
    ui.p.fill(a.cut_top(1.), 0., ui.c.line);
    a.cut_top(14.);
    ui.out.body = Some((a, places(ui.p.shared(), &archive(), a.w).1));
}

pub fn history_body(ui: &mut Ui) {
    render_notes(ui, &archive());
}

fn render_notes(ui: &mut Ui, notes: &[Note]) {
    let (c, w) = (ui.c, ui.p.area().w);
    for (n, at) in places(ui.p.shared(), notes, w).0 {
        match n {
            Note::Version(t) => ui.text(t, at, 15.0, 600, c.text),
            Note::Head(t) => ui.text(t, at, 12.5, 600, c.dim),
            Note::Text(t) => drop(ui.para(t, at, 13.0, c.text)),
            Note::Item(t) => {
                ui.p.circle(5.0, at.y + 9.0, 2.2, c.accent);
                ui.para(t, at, 13.0, c.text);
            }
        }
    }
}

#[test]
fn offline_history_includes_earlier_releases() {
    let v = archive();
    assert!(matches!(v.first(), Some(Note::Version(name)) if *name == Version::own().name()));
    assert!(v.iter().filter(|n| matches!(n, Note::Version(_))).count() > 1);
}
