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
/// The timer, and the alarm under it.
const TIMER: f32 = 96.0;
/// A number on the wheels a time is set with.
pub const DIAL_ROW: f32 = 34.0;
/// The wheels, with the gap before them; the times most often wanted are under those of the timer.
const DIAL: f32 = 8.0 + 128.0;
const PRESETS: f32 = 8.0 + 32.0;
/// In minutes.
const TIMES: [i64; 7] = [1, 3, 5, 10, 15, 30, 60];

/// The wheels, unless what they are for is running already.
fn dial(st: &State) -> Option<&Dial> {
    st.dial.as_ref().filter(|d| if d.alarm { st.alarm.is_none() } else { st.timer.is_none() })
}
fn timer_h(st: &State) -> f32 {
    TIMER + dial(st).map_or(0.0, |d| DIAL + if d.alarm { 0.0 } else { PRESETS })
}
/// Notifications have a column of their own beside the rest, so that each is easier to take in.
const NOTES_W: f32 = 360.0;
const NOTES_MIN: f32 = 420.0;
/// How much of the things kept is seen at once: three, and the edge of the next, which says that there are more.
const STASH_SEEN: f32 = LIST - 28.0 - 8.0;

/// Where the things kept are in the panel, and how far their list can be scrolled down.
pub fn stash_at(st: &State) -> Option<(Rect, f32)> {
    let h = &st.cfg.home;
    let mut y = pad() + 50.0 + 12.0;
    if h.media && st.track.is_some() {
        y += 116.0 + super::room(8.0);
    }
    if h.timer {
        y += timer_h(st) + super::room(8.0);
    }
    let far = (st.stash.items.len() as f32 * row_height(Tab::Stash) - STASH_SEEN).max(0.0);
    h.stash.then_some((rect(pad(), y, W - 2.0 * pad(), 36.0 + 8.0 + LIST), far))
}
/// Where the column of notifications begins, if there is one.
pub fn notes_x(st: &State) -> Option<f32> {
    notes_column(st).then(|| W - pad() + super::air(16.0))
}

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
        y += timer_h(st) + gap;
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
        timer(ui, a.cut_top(timer_h(st)));
        a.cut_top(super::room(8.0));
    }
    if let Some((r, far)) = stash_at(st) {
        stash(ui, r, far);
    }
    if let Some(col) = notes {
        notifications(ui, col);
    }
}

/// What was copied lately, in a list of its own that scrolls; the clipboard panel has more room for it.
fn stash(ui: &mut Ui, mut a: Rect, far: f32) {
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
    let seen = a.cut_top(STASH_SEEN);
    let down = st.stash_down.0.clamp(0.0, far);
    ui.p.clip(seen);
    let first = ui.out.spots.len();
    for (n, i) in st.stash.items.iter().enumerate() {
        let y = n as f32 * h - down;
        if y > -h && y < seen.h {
            stash_row(ui, i, rect(seen.x, seen.y + y, seen.w, h), h);
        }
    }
    ui.p.unclip();
    // Nothing can be clicked where it does not show.
    let rows = ui.out.spots.split_off(first);
    ui.out.spots.extend(rows.into_iter().filter_map(|mut s| {
        let (y, b) = (s.r.y.max(seen.y), s.r.bottom().min(seen.bottom()));
        s.r = rect(s.r.x, y, s.r.w, b - y);
        (s.r.h > 1.0).then_some(s)
    }));
    if far > 0.0 {
        let t = (seen.h * seen.h / (seen.h + far)).max(24.0);
        ui.p.fill(rect(seen.right() + 3.0, seen.y + (seen.h - t) * down / far, 3.0, t), 1.5, c.faint);
    }
    let [more, clear] = a.cut_bottom(28.0).center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
    ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
    ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear).tip = Some(tr("What is kept stays").into());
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
        let w = (ui.p.measure(tr("Clear everything"), 13.0, 600).ceil() + 20.0).max(110.0);
        let b = head.cut_right(w).center(w, 28.0);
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
    let open = !t.app.is_empty();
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
    if open {
        let s = ui.spot(cover, tr("Open the player"), 13.0, Act::Player);
        (s.detail, s.tip) = (t.title.clone(), Some(tr("Open the player").into()));
    }
    a.cut_left(12.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open the player"), 8.0, Act::Player);
        s.detail = t.title.clone();
    }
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

/// How far the signs of the timer and the alarm move in from the bend of their card.
fn bend() -> f32 {
    2.0 * super::clear(0.0, 16.0, 96.0)
}
fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut all = r.inset(8.0, 8.0);
    let mut a = all.cut_top(36.0);
    a.cut_left(bend());
    match dial(st) {
        Some(d) if d.alarm => {
            wheels(ui, all.cut_bottom(DIAL), d);
            alarm(ui, all.cut_bottom(36.0));
        }
        d => {
            alarm(ui, all.cut_bottom(36.0));
            if let Some(d) = d {
                all.cut_bottom(8.0);
                presets(ui, all.cut_bottom(32.0));
                wheels(ui, all.cut_top(DIAL), d);
            }
        }
    }
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, ring, 12.0, c.dim);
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
    let open = dial(st).filter(|d| !d.alarm);
    if let Some(d) = open {
        // What is typed counts first; with neither there is nothing to start.
        let ready = d.secs() > 0 || !st.draft(Field::Timer).is_empty();
        let label = tr("Start the timer");
        let w = ui.p.measure(label, 13.0, 600) + 28.0;
        ui.button(a.cut_right(w), None, label, if ready { Kind::Primary } else { Kind::Normal }, if ready { Act::Submit(Field::Timer) } else { Act::None });
        a.cut_right(8.0);
    }
    for n in if open.is_some() { &[][..] } else { &[15, 5] } {
        ui.button(a.cut_right(if *n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", unit("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), unit("min"));
        a.cut_right(8.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(8.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

/// The times most often wanted, started at once.
fn presets(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    for (n, r) in TIMES.into_iter().zip(r.columns(TIMES.len(), 6.0)) {
        let name = if n < 60 { format!("{n} {}", unit("min")) } else { format!("{} {}", n / 60, unit("h")) };
        ui.p.fill(r, 12.0, c.track);
        ui.center(&name, r.inset(2.0, 0.0), 12.0, 600, c.text);
        ui.spot(r, &format!("{} {name}", tr("Timer")), 12.0, Act::Timer(n * 60));
    }
}

/// Wheels of numbers that turn under the pointer, as on a phone; the time is what is in the middle.
fn wheels(ui: &mut Ui, mut r: Rect, d: &Dial) {
    let c = ui.c;
    r.cut_top(8.0);
    // A box in a card in a panel: each of them less round than the one around it.
    use smooth_compose::painter::{round, with_round};
    with_round(round().min(1.15), || {
        ui.p.fill(r, 14.0, c.card);
        ui.p.fill(rect(r.x + 6.0, r.cy() - DIAL_ROW / 2.0, r.w - 12.0, DIAL_ROW), 9.0, c.track);
    });
    let n = d.wheels();
    let names = [tr("Hours"), tr("Minutes"), tr("Seconds")];
    let units = ["h", "min", "s"].map(unit);
    let cols = r.center(if d.alarm { 200.0 } else { 330.0 }, r.h).columns(n, 0.0);
    ui.p.clip(r);
    for (i, col) in cols.iter().copied().enumerate() {
        // The number is in the middle for an alarm, and leaves room for the unit beside it for a timer.
        let num = if d.alarm { col } else { rect(col.x, col.y, col.w - 38.0, col.h) };
        let first = d.at[i].floor() as i64;
        for k in first - 2..=first + 3 {
            let off = k as f32 - d.at[i];
            let near = 1.0 - (off.abs() / 2.3).min(1.0);
            if near <= 0.0 {
                continue;
            }
            // Further from the middle the wheel turns away: the numbers are smaller, closer and paler.
            let y = r.cy() + DIAL_ROW * 1.9 * (off / 1.9).sin();
            let size = 15.0 + 7.0 * (1.0 - off.abs()).max(0.0);
            let v = k.rem_euclid(Dial::ROUND[i]);
            let text = if d.alarm || i > 0 { format!("{v:02}") } else { v.to_string() };
            let row = rect(num.x, y - DIAL_ROW / 2.0, num.w, DIAL_ROW);
            let ink = c.text.alpha(if off.abs() < 0.5 { 1.0 } else { 0.15 + 0.6 * near });
            if d.alarm {
                ui.center(&text, row, size, 600, ink);
            } else {
                ui.right(&text, row, size, 600, ink);
            }
        }
        if !d.alarm {
            ui.text(units[i], rect(num.right() + 6.0, r.cy() - 9.0, 32.0, 20.0), 12.5, 400, c.dim);
        }
    }
    if d.alarm {
        ui.center(":", rect(r.cx() - 10.0, r.cy() - DIAL_ROW / 2.0 - 1.0, 20.0, DIAL_ROW), 20.0, 600, c.dim);
    }
    ui.p.unclip();
    for (i, col) in cols.into_iter().enumerate() {
        ui.spot(col, &format!("{}: {}", names[i], d.value(i)), 12.0, Act::Dial(i)).glow = None;
    }
    let shut = tr("Hide the wheels");
    ui.icon_button(rect(r.right() - 34.0, r.y + 4.0, 30.0, 30.0), g::UP, shut, Act::DialClose).tip = Some(shut.into());
}

/// The alarm: when it rings and how long that is, or a field to set it.
fn alarm(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    a.cut_left(bend());
    if let Some(k) = &st.alarm {
        let left = (k.at - smooth_platform::util::local_now()).max(0);
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left as f32 / (k.at - k.set).max(1) as f32, c.accent, c.track);
        ui.p.icon(g::BELL, ring, 12.0, c.dim);
        a.cut_left(8.0);
        ui.text(&countdown(left), a.cut_left(96.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("Turn off the alarm"), Act::AlarmStop);
        ui.text(&format!("{}: {}", tr("Alarm"), st.clock(minutes(k.at))), a, 12.5, 400, c.dim);
        return;
    }
    let w = ui.p.measure(tr("Set the alarm"), 13.0, 600) + 28.0;
    ui.button(a.cut_right(w), None, tr("Set the alarm"), if dial(st).is_some_and(|d| d.alarm) { Kind::Primary } else { Kind::Normal }, Act::Submit(Field::Alarm));
    a.cut_right(8.0);
    ui.spot(a, tr("Alarm"), 10.0, Act::Field(Field::Alarm)).role = Role::Field;
    ui.p.icon(g::BELL, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(8.0);
    ui.edit(a, Field::Alarm, tr("Alarm: 7:30…"), 13.0);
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
