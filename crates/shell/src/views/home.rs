//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{countdown, minutes};
use smooth_core::i18n::{capital, long_date, tr, unit};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
/// Padding of the panel, with the room the user wants.
fn pad() -> f32 {
    super::air(16.0)
}
const LIST: f32 = 186.0;
/// Notifications have a column of their own beside the rest, so that each is easier to take in.
const NOTES_W: f32 = 360.0;
const NOTES_MIN: f32 = 420.0;
/// The things kept that fit beside the buttons under them; all of them are a click away.
const STASH_ROWS: usize = 3;

fn notes_column(st: &State) -> bool {
    st.cfg.home.notifications
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let h = &st.cfg.home;
    let gap = super::room(8.0);
    let mut y = pad() + 50.0 + 12.0;
    if h.media && st.track.is_some() {
        y += 116.0 + gap;
    }
    if h.timer {
        y += 52.0 + gap;
    }
    if h.stash {
        y += 36.0 + 8.0 + LIST + gap;
    }
    if notes_column(st) {
        let gap = super::air(16.0);
        return (W + gap + NOTES_W, y.max(NOTES_MIN).min(ctx.h - 24.0));
    }
    (W, y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(pad(), pad());
    let notes = notes_column(st).then(|| {
        let col = a.cut_right(NOTES_W);
        a.cut_right(super::air(16.0));
        col
    });
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(8.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && st.track.is_some() {
        media(ui, a.cut_top(116.0));
        a.cut_top(super::room(8.0));
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(super::room(8.0));
    }
    if h.stash {
        stash(ui, a.cut_top(36.0 + 8.0 + LIST));
    }
    if let Some(col) = notes {
        notifications(ui, col);
    }
}

/// What was copied lately, the newest few; everything else is in the clipboard panel.
fn stash(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut head = a.cut_top(36.0);
    a.cut_top(8.0);
    let n = st.stash.items.len();
    let title = if n > 0 { format!("{}  {n}", tr("Stash")) } else { tr("Stash").to_string() };
    head.cut_left(8.0);
    ui.text(&title, head, 14.0, 600, c.text);
    if n == 0 {
        return ui.empty(a, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you"));
    }
    let h = row_height(Tab::Stash);
    for i in st.stash.items.iter().take(STASH_ROWS) {
        stash_row(ui, i, a.cut_top(h), h);
    }
    let [more, clear] = a.cut_bottom(28.0).center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
    ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
    ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
}

/// The notifications, in a column of their own that scrolls.
fn notifications(ui: &mut Ui, col: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(col);
    let mut a = col.inset(8.0, 8.0);
    let mut head = a.cut_top(36.0);
    a.cut_top(4.0);
    let n = st.unread();
    if n > 0 {
        let b = head.cut_right(110.0).center(110.0, 28.0);
        ui.button(b, None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
    }
    head.cut_left(8.0);
    let title = if n > 0 { format!("{}  {n}", tr("Notifications")) } else { tr("Notifications").to_string() };
    ui.text(&title, head, 14.0, 600, c.text);
    if n == 0 {
        if st.notes_denied {
            ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
            let b = rect(a.cx() - 80.0, a.bottom() - 44.0, 160.0, 32.0);
            ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
        } else {
            ui.empty(a, g::BELL, tr("No notifications"), tr("Enjoy the quiet"));
        }
        return;
    }
    ui.out.body = Some((a, n as f32 * row_height(Tab::Notes)));
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    a.cut_left(12.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(8.0, 8.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(8.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::White, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", unit("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), unit("min"));
        a.cut_right(8.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(8.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, unit("min")),
        3600..=86399 => format!("{} {}", s / 3600, unit("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days", ["dzień", "dni", "dni"]),
    }
}

/// One thing kept: what it is, how long ago, and a way to delete it.
fn stash_row(ui: &mut Ui, i: &smooth_core::stash::StashItem, mut r: Rect, h: f32) {
    let (st, c) = (ui.st, ui.c);
    let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
    let title = super::clips::title(i);
    let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
    // A picture is looked at first; what else can be done with it is beside it.
    let picture = if let StashKind::Image(p) = &i.kind { Some(p) } else { None };
    let (verb, act) = picture.map_or((tr("Copy"), Act::StashCopy(i.id)), |p| (tr("Open"), if i.shot() { Act::Edit(p.clone()) } else { Act::Url(p.clone()) }));
    let s = ui.spot(hit, &format!("{verb}: {title}"), 12.0, act);
    s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
    s.take = Some(i.id);
    r.cut_left(8.0);
    super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
    r.cut_left(8.0);
    ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
    if let Some(p) = picture {
        // A screenshot opens where it can be drawn on anyway.
        let edit = (!i.shot()).then(|| (g::EDIT, tr("Edit"), Act::Edit(p.clone())));
        for (glyph, label, act) in edit.into_iter().chain([(g::COPY, tr("Copy"), Act::StashCopy(i.id))]) {
            ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), glyph, label, act).tip = Some(label.into());
        }
    }
    if i.pinned {
        ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
    }
    ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
    r.cut_right(8.0);
    if sub.is_empty() {
        ui.text(&title, r, 13.0, 400, c.text);
    } else {
        ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
        ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    if !notes_column(st) {
        return;
    }
    let mut a = ui.p.area();
    let h = row_height(Tab::Notes);
    for n in &st.notes {
        let mut r = a.cut_top(h);
        let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
        ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
        r.cut_left(8.0);
        ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
        r.cut_left(8.0);
        ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
        ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
        ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
        let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
        ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    }
}
