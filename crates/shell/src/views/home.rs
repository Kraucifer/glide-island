//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::config::AlarmDial;
use smooth_core::date::{countdown, minutes, tenths};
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
const HALF: f32 = 40.0;
/// The room around what is in it.
const CARD: f32 = 8.0;
/// A number on the wheels a time is set with.
pub const DIAL_ROW: f32 = 36.0;
/// The wheels, with the gap before them.
const DIAL: f32 = 4.0 + 148.0;
/// The line of the day instead of the wheels: the time, the line and the hours under it, with the gaps before each.
const DAY: f32 = 8.0 + 36.0 + 8.0 + LINE + 4.0 + 16.0;
const LINE: f32 = 28.0;

/// The times most often wanted: for a timer in minutes, for an alarm in hours of the day.
const MINUTES: [i64; 6] = [1, 5, 10, 15, 30, 60];
const HOURS: [i64; 6] = [6, 7, 8, 9, 10, 12];
const CHIP: f32 = 32.0;

/// The wheels, unless what they are for is running already.
fn dial(st: &State) -> Option<&Dial> {
    st.dial.as_ref().filter(|d| if d.alarm { st.alarm.is_none() } else { st.timer.is_none() })
}
/// The stopwatch is out and waits to be started.
fn watch(st: &State) -> bool {
    st.watch && st.stopwatch.is_none()
}
fn day_line(st: &State, d: &Dial) -> bool {
    d.alarm && st.cfg.home.alarm == AlarmDial::Day
}
fn dial_h(st: &State, d: &Dial) -> f32 {
    if day_line(st, d) {
        DAY
    } else {
        DIAL
    }
}
/// The player, and under it the words of the song.
const PLAYER: f32 = 116.0;
const WORD: f32 = 26.0;
/// How many lines are seen at once; the one being sung is in the middle.
const WORDS: usize = 5;
fn media_h(st: &State) -> f32 {
    PLAYER + if st.cfg.home.lyrics { WORD * WORDS as f32 + 8.0 } else { 0.0 }
}
fn timer_h(st: &State) -> f32 {
    let on = [st.timer.is_some(), st.alarm.is_some(), st.stopwatch.is_some()].into_iter().filter(|o| *o).count();
    // What runs has a line of its own, under the names of the others.
    let lines = on + (on < 3) as usize;
    // And some room between the two.
    let gap = if (on > 0 && on < 3) || watch(st) { 8.0 } else { 0.0 };
    (lines + watch(st) as usize) as f32 * HALF + gap + 2.0 * CARD + dial(st).map_or(0.0, |d| 8.0 + CHIP + dial_h(st, d) + 8.0 + 36.0)
}
/// Notifications have a column of their own beside the rest, so that each is easier to take in.
const NOTES_W: f32 = 360.0;
const NOTES_MIN: f32 = 420.0;
const STASH_HEAD: f32 = 44.;
const STASH_FOOT: f32 = 36.;

/// A few notifications are among the rest, and no more than this many are seen there at once.
const FEW: usize = 2;
/// How the notifications are shown in the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Notes {
    No,
    Among,
    Column,
}
fn notes_form(st: &State) -> Notes {
    match () {
        _ if !st.cfg.home.notifications || st.notes_aside() => Notes::No,
        _ if st.notes_wide => Notes::Column,
        _ if st.notes.is_empty() && !st.notes_denied => Notes::No,
        _ => Notes::Among,
    }
}
/// Whether the panel needs a column for them, opened now on a screen `h` high: for more than a few, or where the rest
/// leaves them no room.
pub fn wants_column(st: &State, h: f32) -> bool {
    st.notes.len() > FEW || !st.notes.is_empty() && upper_h(st) + among_h(st) + super::room(8.0) + lower_h(st) > h - 24.0
}
fn among_h(st: &State) -> f32 {
    let rows = if st.notes.is_empty() { 64.0 } else { st.notes.len().min(FEW) as f32 * row_height(Tab::Notes) };
    8.0 + 36.0 + 4.0 + rows + 8.0
}
/// What is above them, and what is below.
fn upper_h(st: &State) -> f32 {
    let (h, gap) = (&st.cfg.home, super::room(8.0));
    let media = if h.media && st.track.is_some() { media_h(st) + gap } else { 0.0 };
    pad() + 50.0 + 12.0 + media + if h.timer { timer_h(st) + gap } else { 0.0 }
}
fn lower_h(st: &State) -> f32 {
    if st.cfg.home.stash {
        36.0 + 8.0 + LIST + super::room(8.0)
    } else {
        0.0
    }
}
/// Where the list of them is in the panel, which is this high: it scrolls only under the pointer.
pub fn notes_at(st: &State, h: f32) -> Option<Rect> {
    match notes_form(st) {
        Notes::No => None,
        Notes::Among => {
            let reserve = if st.cfg.home.stash { STASH_HEAD + STASH_FOOT + super::room(8.) } else { 0. };
            let room = (h - upper_h(st) - pad() - reserve).max(0.);
            let height = among_h(st).min(room);
            (height >= if st.notes_denied && st.notes.is_empty() { 120. } else { 80. }).then(|| rect(pad(), upper_h(st), W - 2. * pad(), height))
        }
        Notes::Column => Some(rect(W - pad() + super::air(16.0), 0.0, NOTES_W + pad(), h)),
    }
}

/// Where the things kept are in the panel, and how far their list can be scrolled down.
pub fn stash_at(st: &State, height: f32) -> Option<(Rect, f32)> {
    let h = &st.cfg.home;
    let mut y = upper_h(st);
    if notes_form(st) == Notes::Among {
        if let Some(r) = notes_at(st, height) {
            y = r.bottom() + super::room(8.);
        }
    }
    let room = (height - y - super::room(8.)).min(STASH_HEAD + LIST);
    let seen = (room - STASH_HEAD - STASH_FOOT).max(0.);
    let far = if seen >= 24. { (st.stash.items.len() as f32 * row_height(Tab::Stash) - seen).max(0.) } else { 0. };
    (h.stash && room >= 28.).then_some((rect(pad(), y, W - 2. * pad(), room), far))
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let form = notes_form(st);
    let y = upper_h(st) + if form == Notes::Among { among_h(st) + super::room(8.0) } else { 0.0 } + lower_h(st);
    if form == Notes::Column {
        let gap = super::air(16.0);
        return (W + gap + NOTES_W, y.max(NOTES_MIN).min(ctx.h - 24.0));
    }
    (W, y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(pad(), pad());
    let notes = (notes_form(st) == Notes::Column).then(|| {
        let col = a.cut_right(NOTES_W);
        a.cut_right(super::air(16.0));
        col
    });
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    // From the right; each can be switched off in the settings.
    for (on, glyph, name, act) in
        [(h.desktop, g::SCREEN, tr("Show desktop"), Act::Desktop), (h.maps, g::PLACE, tr("Maps"), Act::Maps(String::new())), (h.planner, g::NOTE, tr("Notes and reminders"), Act::Open(What::Planner))]
    {
        if on {
            ui.icon_button(head.cut_right(34.0).center(34.0, 34.0), glyph, name, act).tip = Some(name.into());
        }
    }
    head.cut_right(4.0);
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.name()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(8.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && st.track.is_some() {
        media(ui, a.cut_top(media_h(st)));
        a.cut_top(super::room(8.0));
    }
    if h.timer {
        timer(ui, a.cut_top(timer_h(st)));
        a.cut_top(super::room(8.0));
    }
    if notes_form(st) == Notes::Among {
        if let Some(r) = notes_at(st, ui.p.area().h) {
            notifications(ui, r, true);
        }
    }
    if let Some((r, far)) = stash_at(st, ui.p.area().h) {
        stash(ui, r, far);
    }
    if let Some(col) = notes {
        notifications(ui, col, true);
    }
}

/// What was copied lately, in a list of its own that scrolls; the clipboard panel has more room for it.
fn stash(ui: &mut Ui, mut a: Rect, far: f32) {
    let (st, c) = (ui.st, ui.c);
    if a.h < STASH_HEAD + STASH_FOOT + 24. {
        if a.h >= STASH_HEAD + STASH_FOOT {
            ui.text(tr("Stash"), a.cut_top(36.).inset(8., 0.), 14., 600, c.text);
        }
        stash_actions(ui, a);
        return;
    }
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
    let seen = a.cut_top(a.h - STASH_FOOT);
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
    stash_actions(ui, a);
}
fn stash_actions(ui: &mut Ui, mut a: Rect) {
    let [more, clear] = a.cut_bottom(28.0).center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
    ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
    ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear).tip = Some(tr("What is kept stays").into());
}

/// The list of notifications by the clock: as high as it needs to be, and no higher than this many of them.
pub fn notes_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let rows = if st.notes.is_empty() { 180.0 } else { st.notes.len().min(7) as f32 * row_height(Tab::Notes) };
    (NOTES_W + 2.0 * edge(), (2.0 * edge() + 8.0 + 36.0 + 4.0 + rows + 8.0).min(ctx.h - 24.0))
}
fn edge() -> f32 {
    super::air(8.0)
}
pub fn notes(ui: &mut Ui) {
    let a = ui.p.area().inset(edge(), edge());
    notifications(ui, a, false);
}
/// The same on its way to its other place: the heading, and what letting go does.
pub const FERRIED: (f32, f32) = (300.0, 64.0);
pub fn ferried(ui: &mut Ui, over: bool) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(super::clear(16.0, 15.0, FERRIED.1), 0.0);
    ui.p.icon(g::BELL, a.cut_left(24.0), 16.0, if over { c.accent } else { c.text });
    a.cut_left(10.0);
    let say = match (over, st.notes_aside()) {
        (true, _) => tr("Let go here"),
        (_, false) => tr("Drag to the clock"),
        (_, true) => tr("Drag to the dynamic island"),
    };
    ui.text(&notes_title(st), rect(a.x, a.cy() - 20.0, a.w, 20.0), 14.0, 600, c.text);
    ui.text(say, rect(a.x, a.cy() + 1.0, a.w, 18.0), 12.5, 400, if over { c.accent } else { c.dim });
}
fn notes_title(st: &State) -> String {
    match st.unread() {
        0 => tr("Notifications").to_string(),
        n => format!("{}  {n}", tr("Notifications")),
    }
}
/// What takes the list to its other place.
pub fn other_place(st: &State) -> &'static str {
    if st.notes_aside() {
        tr("Move to the home panel")
    } else {
        tr("Move to the clock")
    }
}

/// The notifications, in a list of their own that scrolls.
fn notifications(ui: &mut Ui, col: Rect, card: bool) {
    let (st, c) = (ui.st, ui.c);
    if card {
        ui.card(col);
    }
    if st.notes_held {
        // It hangs on the pointer.
        return;
    }
    let mut a = col.inset(8.0, 8.0);
    let mut head = a.cut_top(36.0);
    a.cut_top(4.0);
    let n = st.unread();
    if st.notes_movable() {
        let s = ui.spot(head, other_place(st), 12.0, Act::MoveNotes);
        s.glow = None;
        s.alt = Act::Open(What::Menu(Menu::Notes));
        s.tip = Some(if st.notes_aside() { tr("Drag to the dynamic island") } else { tr("Drag to the clock") }.into());
    }
    if n > 0 {
        let w = (ui.p.measure(tr("Clear everything"), 13.0, 600).ceil() + 20.0).max(110.0);
        let b = head.cut_right(w).center(w, 28.0);
        ui.button(b, None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
    }
    head.cut_left(8.0);
    ui.text(&notes_title(st), head, 14.0, 600, c.text);
    if n == 0 {
        if st.notes_denied && a.h < 120.0 {
            ui.text(tr("Windows is not sharing notifications"), rect(a.x + 8.0, a.y, a.w - 16.0, 20.0), 12.5, 400, c.dim);
            let b = rect(a.x + 8.0, a.y + 26.0, 160.0, 32.0);
            ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
        } else if st.notes_denied {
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
    let mut words = r;
    let mut a = words.cut_top(PLAYER).inset(12.0, 12.0);
    if st.cfg.home.lyrics {
        words.cut_bottom(8.0);
        lyrics(ui, words.inset(16.0, 0.0), t);
    }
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
    let on = st.cfg.home.lyrics;
    let s = ui.icon_button(top.cut_right(28.0).center(28.0, 28.0), g::WORDS, tr("Song lyrics"), Act::Lyrics);
    s.role = Role::Toggle(on);
    // Before it is switched on for the first time it says what it does.
    s.tip = Some(if on { tr("Song lyrics").into() } else { format!("{}\n{}", tr("Song lyrics"), tr("Sends the title, artist and length of the song to lrclib.net")) });
    if on {
        ui.p.icon(g::WORDS, rect(top.right(), top.y, 28.0, top.h), 15.0, tint);
    }
    if let Some(on) = st.liked.filter(|_| st.cfg.home.heart) {
        let b = top.cut_right(28.0).center(28.0, 28.0);
        let both = st.heart().is_some_and(|h| h.0.both_ways());
        ui.p.icon(if on { g::HEART_FULL } else { g::HEART }, b, 15.0, if on { tint } else { c.dim });
        // Spotify takes a song back only through its own list.
        let label = match on {
            true if both => tr("Remove the like"),
            true => tr("Liked"),
            false => tr("Like"),
        };
        let s = ui.spot(b, label, 14.0, if on && !both { Act::Player } else { Act::Like(!on) });
        (s.role, s.tip) = (Role::Toggle(on), Some(label.into()));
    }
    top.cut_right(4.0);
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open the player"), 8.0, Act::Player);
        s.detail = t.title.clone();
    }
    let keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        // The line of the song between the time gone and the whole of it.
        let mut line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let (gone, whole) = (countdown(now as i64), countdown(t.duration as i64));
        // As wide as the longer of the two, so that the line stays still while the song goes on.
        let w = ui.p.measure(&whole, 11.5, 400).max(ui.p.measure(&gone, 11.5, 400)).ceil() + 2.0;
        ui.text(&gone, line.cut_left(w), 11.5, 400, c.dim);
        ui.right(&whole, line.cut_right(w), 11.5, 400, c.dim);
        let line = line.inset(10.0, 0.0);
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
    }
    use smooth_platform::media::{Cmd, Repeat};
    let mut left = rect(keys.x - 6.0, keys.y + 2.0, 84.0, 28.0);
    if t.sources > 1 {
        ui.icon_button(left.cut_left(28.0), g::CAST, tr("Another player"), Act::Media(Cmd::Other)).tip = Some(tr("Another player").into());
    }
    if let Some(on) = t.shuffle {
        let b = left.cut_left(28.0);
        ui.p.icon(g::SHUFFLE, b, 14.0, if on { tint } else { c.dim });
        let s = ui.spot(b, tr("Shuffle"), 14.0, Act::Media(Cmd::Shuffle(!on)));
        (s.role, s.tip) = (Role::Toggle(on), Some(tr("Shuffle").into()));
    }
    if let Some(now) = t.repeat {
        let b = left.cut_left(28.0);
        let (glyph, label) = match now {
            Repeat::Off => (g::REPEAT, tr("Repeat")),
            Repeat::All => (g::REPEAT, tr("Repeat everything")),
            Repeat::One => (g::REPEAT_ONE, tr("Repeat one song")),
        };
        let on = now != Repeat::Off;
        ui.p.icon(glyph, b, 14.0, if on { tint } else { c.dim });
        let s = ui.spot(b, label, 14.0, Act::Media(Cmd::Repeat(now.next())));
        (s.role, s.tip) = (Role::Toggle(on), Some(label.into()));
    }
    // How loud this program is, apart from the rest of the computer: quieter to the eye than the line of the song.
    if let Some(s) = st.player_sound() {
        let mut v = rect(keys.right() - 76.0, keys.y + 2.0, 76.0, 28.0);
        let (name, level) = (st.app_name(&s.exe), if s.muted { 0.0 } else { s.volume });
        let label = format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") });
        ui.icon_button(v.cut_left(28.0), super::bar::loudness(s.volume, s.muted), &label, Act::MuteApp(s.exe.clone(), !s.muted)).tip = Some(label.clone());
        v.cut_left(2.0);
        let bar = rect(v.x, v.cy() - 1.5, v.w, 3.0);
        ui.p.fill(bar, 1.5, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * level).max(3.0), 3.0), 1.5, c.dim);
        ui.p.circle((bar.x + bar.w * level).clamp(bar.x + 3.5, bar.right() - 3.5), bar.cy(), 3.5, c.text);
        let q = ui.spot(v.inset(0.0, 4.0), &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        (q.role, q.glow, q.value) = (Role::Slider, None, level);
        q.tip = Some(format!("{name}: {}", super::bar::percent(level)));
    }
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

/// A few lines of the song around the one being sung. A click goes to that line.
fn lyrics(ui: &mut Ui, r: Rect, t: &smooth_platform::media::Track) {
    let (st, c) = (ui.st, ui.c);
    let words = st.words.as_ref().filter(|w| w.0 .0 == t.title && w.0 .1 == t.artist).map(|w| &w.1);
    let l = match words {
        Some(Words::Found(l)) => l,
        Some(Words::Silent) => return ui.center(tr("The lyrics did not load"), r, 13.0, 400, c.dim),
        // Without an artist there is nothing to look for.
        Some(Words::None) => return ui.center(tr("No lyrics for this song"), r, 13.0, 400, c.dim),
        None if t.artist.is_empty() => return ui.center(tr("No lyrics for this song"), r, 13.0, 400, c.dim),
        Some(Words::Asked) | None => return ui.center(tr("Looking for the lyrics…"), r, 13.0, 400, c.dim),
    };
    let now = t.now();
    let sung = !l.times.is_empty();
    // Without times the lines pass as the song does.
    let at = if sung { l.at(now).map_or(-1, |i| i as i64) } else { (l.lines.len() as f64 * now / t.duration.max(1.0)) as i64 };
    let half = WORDS as i64 / 2;
    for k in 0..WORDS as i64 {
        let i = at - half + k;
        let Some(line) = usize::try_from(i).ok().and_then(|i| l.lines.get(i)) else { continue };
        let row = rect(r.x, r.y + k as f32 * WORD, r.w, WORD);
        let mid = sung && i == at;
        // A pause between the words.
        let line = if line.is_empty() && mid { "···" } else { line };
        let ink = if mid {
            c.text
        } else {
            if sung {
                c.text.alpha(0.85 - 0.25 * (i - at).abs() as f32)
            } else {
                c.dim
            }
        };
        ui.center(line, row, if mid { 15.0 } else { 13.0 }, if mid { 600 } else { 400 }, ink);
        if sung && t.can_seek && !line.is_empty() {
            ui.spot(row, line, 8.0, Act::Media(smooth_platform::media::Cmd::Seek(l.times[i as usize])));
        }
    }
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

/// From the end of the timer or the alarm to the middle of the sign there: as far as from the top, so that it sits in
/// the middle of the bend.
const END: f32 = HALF / 2.0;

/// What counts down, or can be made to: the timer and the alarm side by side, and below them the wheels of the one
/// that is being set.
fn timer(ui: &mut Ui, r: Rect) {
    ui.card(r);
    let mut all = r.inset(CARD, CARD);
    let st = ui.st;
    let open = dial(st).map(|d| d.alarm);
    let idle = [
        (st.timer.is_none(), g::TIMER, tr("Timer"), Act::Field(Field::Timer), open == Some(false)),
        (st.alarm.is_none(), g::ALARM, tr("Alarm"), Act::Field(Field::Alarm), open == Some(true)),
        (st.stopwatch.is_none(), g::STOPWATCH, tr("Stopwatch"), Act::StopwatchOpen, watch(st)),
    ];
    let idle: Vec<_> = idle.into_iter().filter(|i| i.0).collect();
    if !idle.is_empty() {
        let cells = all.cut_top(HALF).columns(idle.len(), 4.0);
        for ((_, glyph, name, act, on), r) in idle.into_iter().zip(cells) {
            starter(ui, r, glyph, name, act, on);
        }
    }
    if let Some(w) = &st.stopwatch {
        stopwatch(ui, all.cut_bottom(HALF), w);
    } else if watch(st) {
        let mut a = all.cut_bottom(HALF);
        let label = tr("Start the stopwatch");
        let w = ui.p.measure(label, 13.0, 600) + 32.0;
        ui.button(a.cut_right(w).center(w, 36.0), None, label, Kind::Primary, Act::Stopwatch);
        a.cut_left(END - 8.0);
        ui.p.icon(g::STOPWATCH, a.cut_left(16.0), 14.0, ui.c.accent);
        a.cut_left(8.0);
        ui.text(&countdown(0), a, 18.0, 600, ui.c.text);
    }
    if st.alarm.is_some() {
        counting(ui, all.cut_bottom(HALF), true);
    }
    if st.timer.is_some() {
        counting(ui, all.cut_bottom(HALF), false);
    }
    let Some(d) = dial(st) else { return };
    all.cut_top(8.0);
    chips(ui, all.cut_top(CHIP), d.alarm);
    let room = all.cut_top(dial_h(ui.st, d));
    if day_line(ui.st, d) {
        day(ui, room, d);
    } else {
        wheels(ui, room, d);
    }
    all.cut_top(8.0);
    // What is typed counts first; with neither there is nothing to start.
    let f = if d.alarm { Field::Alarm } else { Field::Timer };
    let ready = d.alarm || d.secs() > 0 || !ui.st.draft(f).is_empty();
    let label = if d.alarm { tr("Set the alarm") } else { tr("Start the timer") };
    let w = ui.p.measure(label, 13.0, 600) + 32.0;
    ui.button(all.cut_right(w), None, label, if ready { Kind::Primary } else { Kind::Normal }, if ready { Act::Submit(f) } else { Act::None });
    all.cut_right(8.0);
    ending(ui, all, if d.alarm { For::Alarm } else { For::Timer });
}

/// What can be started: its icon and its name. The one that is being set is lit.
fn starter(ui: &mut Ui, r: Rect, glyph: char, name: &str, act: Act, on: bool) {
    let c = ui.c;
    if on {
        ui.p.fill(r, r.h / 2.0, c.track);
    }
    ui.spot(r, name, r.h / 2.0, if on { Act::DialClose } else { act });
    const ICON: f32 = 16.0;
    const GAP: f32 = 7.0;
    let w = (ui.p.measure(name, 13.0, 600).ceil() + 1.0).min(r.w - ICON - GAP - 12.0);
    let mut a = r.center(ICON + GAP + w, r.h);
    ui.p.icon(glyph, a.cut_left(ICON), ICON, if on { c.accent } else { c.dim });
    a.cut_left(GAP);
    ui.text(name, a, 13.0, 600, c.text);
}

/// The times most often wanted, started at once, and after those of the timer the focus.
fn chips(ui: &mut Ui, r: Rect, alarm: bool) {
    let c = ui.c;
    let cells = r.columns(MINUTES.len() + !alarm as usize, 4.0);
    for (v, r) in if alarm { HOURS } else { MINUTES }.into_iter().zip(cells.iter().copied()) {
        let (name, act) = match v {
            _ if alarm => (ui.st.clock(v * 60), Act::Alarm(v * 60)),
            60 => (format!("1 {}", unit("h")), Act::Timer(3600)),
            _ => (format!("{v} {}", unit("min")), Act::Timer(v * 60)),
        };
        ui.p.fill(r, r.h / 2.0, c.track);
        ui.center(&name, r, 12.0, 600, c.text);
        ui.spot(r, &format!("{} {name}", if alarm { tr("Alarm") } else { tr("Timer") }), r.h / 2.0, act);
    }
    if let (false, Some(r)) = (alarm, cells.last().copied()) {
        let minutes = ui.st.cfg.home.focus_minutes;
        let name = format!("{}, {minutes} {}", tr("Focus"), unit("min"));
        ui.p.fill(r, r.h / 2.0, c.track);
        let w = ui.p.measure(&minutes.to_string(), 12.0, 600).ceil() + 1.0;
        let mut a = r.center(14.0 + 4.0 + w, r.h);
        ui.p.icon(g::FOCUS, a.cut_left(14.0), 13.0, c.accent);
        a.cut_left(4.0);
        ui.text(&minutes.to_string(), a, 12.0, 600, c.text);
        ui.spot(r, &name, r.h / 2.0, Act::Focus).tip = Some(name.clone());
    }
}

/// How long it has been, and the last lap.
fn stopwatch(ui: &mut Ui, r: Rect, w: &smooth_core::store::Stopwatch) {
    let c = ui.c;
    let ms = w.now(smooth_platform::util::now_ms());
    let on = w.since.is_some();
    let mut a = r;
    a.cut_left(END - 8.0);
    ui.p.icon(g::STOPWATCH, a.cut_left(16.0), 14.0, c.accent);
    a.cut_left(8.0);
    a.cut_right(END - 15.0);
    ui.icon_button(a.cut_right(30.0).center(30.0, 30.0), g::CLOSE, tr("End"), Act::StopwatchEnd).tip = Some(tr("End").into());
    let (glyph, label) = if on { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Resume")) };
    ui.icon_button(a.cut_right(30.0).center(30.0, 30.0), glyph, label, Act::Stopwatch).tip = Some(label.into());
    if on {
        ui.icon_button(a.cut_right(30.0).center(30.0, 30.0), g::FLAG, tr("Lap"), Act::Lap).tip = Some(tr("Lap").into());
    }
    // Tenths are worth reading only when they stand still.
    let time = if on { countdown(ms / 1000) } else { tenths(ms) };
    let wide = ui.p.measure(&time, 18.0, 600).ceil() + 2.0;
    ui.text(&time, a.cut_left(wide), 18.0, 600, c.text);
    let each = w.each();
    if let Some(last) = each.last() {
        a.cut_left(12.0);
        let name = |n: usize, ms: i64| format!("{} {n} · {}", tr("Lap"), tenths(ms));
        ui.text(&name(each.len(), *last), a, 13.0, 400, c.dim);
        let all: Vec<_> = each.iter().enumerate().rev().take(10).map(|(i, ms)| name(i + 1, *ms)).collect();
        ui.spot(a, tr("Laps"), 8.0, Act::None).tip = Some(all.join("\n"));
    }
}

/// What happens in the end, and the menu to choose it from.
fn ending(ui: &mut Ui, r: Rect, of: For) {
    let c = ui.c;
    let f = ui.st.finish(of);
    let (glyph, name) = (super::planner::finish_glyph(f), super::planner::finish_name(ui.st, f));
    let on = f.then != smooth_core::store::Then::Tell;
    ui.spot(r, &format!("{}: {name}", tr("When the time comes")), 12.0, Act::Open(What::Menu(Menu::Finish(of))));
    let mut a = r.inset(END - 8.0, 0.0);
    ui.p.icon(glyph, a.cut_left(16.0), 14.0, if on { c.accent } else { c.dim });
    a.cut_left(8.0);
    let w = ui.p.measure(&name, 13.0, 400).ceil().min(a.w - 18.0) + 1.0;
    ui.text(&name, a.cut_left(w), 13.0, 400, if on { c.text } else { c.dim });
    a.cut_left(6.0);
    ui.p.icon(g::DOWN, a.cut_left(12.0), 9.0, c.faint);
}

/// The timer or the alarm: how long it still is.
fn counting(ui: &mut Ui, r: Rect, alarm: bool) {
    let (st, c) = (ui.st, ui.c);
    let of = if alarm { For::Alarm } else { For::Timer };
    let now = if alarm {
        st.alarm.as_ref().map(|k| {
            let left = (k.at - smooth_platform::util::local_now()).max(0);
            (left, left as f32 / (k.at - k.set).max(1) as f32, format!("{}: {}", tr("Alarm"), st.clock(minutes(k.at))))
        })
    } else {
        st.timer.as_ref().map(|t| {
            let left = t.left().as_secs_f32();
            (left.ceil() as i64, left / t.total.max(1) as f32, if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }.to_string())
        })
    };
    let Some((left, part, name)) = now else { return };
    let mut a = r;
    let f = st.finish(of);
    let told = f.then == smooth_core::store::Then::Tell;
    let stop = if alarm { (tr("Turn off the alarm"), Act::AlarmStop) } else { (tr("End"), Act::TimerStop) };
    a.cut_right(END - 15.0);
    ui.icon_button(a.cut_right(30.0).center(30.0, 30.0), g::CLOSE, stop.0, stop.1);
    if let Some(t) = st.timer.as_ref().filter(|_| !alarm) {
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(30.0).center(30.0, 30.0), gl, l, Act::TimerPause);
    }
    // A click on the time changes what happens in the end.
    let name = if told { name } else { format!("{name} · {}", super::planner::finish_name(st, f)) };
    ui.spot(a, &name, 12.0, Act::Open(What::Menu(Menu::Finish(of)))).tip = Some(name.clone());
    let ring = a.cut_left(2.0 * END);
    ui.p.ring(ring.cx(), ring.cy(), 13.0, 2.6, part, c.accent, c.track);
    let glyph = match () {
        _ if !told => super::planner::finish_glyph(f),
        _ if alarm => g::ALARM,
        _ if st.timer.as_ref().is_some_and(|t| t.focus) => g::FOCUS,
        _ => g::TIMER,
    };
    ui.p.icon(glyph, ring, 11.0, if told { c.dim } else { c.accent });
    a.cut_left(4.0);
    let time = countdown(left);
    let wide = ui.p.measure(&time, 18.0, 600).ceil() + 2.0;
    ui.text(&time, a.cut_left(wide), 18.0, 600, c.text);
    a.cut_left(12.0);
    ui.text(&name, a, 13.0, 400, c.dim);
}

/// Wheels of numbers that turn under the pointer, as on a phone; the time is what is in the middle.
fn wheels(ui: &mut Ui, mut r: Rect, d: &Dial) {
    let c = ui.c;
    r.cut_top(4.0);
    // Only the row that counts is marked; the numbers above and below fade into the card.
    ui.p.fill(rect(r.x, r.cy() - DIAL_ROW / 2.0, r.w, DIAL_ROW), 12.0, c.track);
    let n = d.wheels();
    let names = [tr("Hours"), tr("Minutes"), tr("Seconds")];
    let units = ["h", "min", "s"].map(unit);
    let cols = r.center(if d.alarm { 128.0 } else { 288.0 }, r.h).columns(n, 0.0);
    ui.p.clip(r);
    for (i, col) in cols.iter().copied().enumerate() {
        // The number is in the middle for an alarm; for a timer it is in the middle together with its unit.
        let num = if d.alarm { col } else { rect(col.x, col.y, col.w / 2.0, col.h) };
        let first = d.at[i].floor() as i64;
        for k in first - 2..=first + 3 {
            let off = k as f32 - d.at[i];
            let near = 1.0 - (off.abs() / 2.6).min(1.0);
            if near <= 0.0 {
                continue;
            }
            // Further from the middle the wheel turns away: the numbers are smaller, closer and paler.
            let y = r.cy() + DIAL_ROW * 1.8 * (off / 1.8).sin();
            let size = 22.0 - 5.0 * off.abs().min(1.0) - 3.5 * (off.abs() - 1.0).clamp(0.0, 1.0);
            let v = k.rem_euclid(Dial::ROUND[i]);
            let text = if d.alarm || i > 0 { format!("{v:02}") } else { v.to_string() };
            let row = rect(num.x, y - DIAL_ROW / 2.0, num.w, DIAL_ROW);
            let ink = c.text.alpha((1.6 * near.powf(1.6)).min(1.0));
            if d.alarm {
                ui.center(&text, row, size, 600, ink);
            } else {
                ui.right(&text, row, size, 600, ink);
            }
        }
        if !d.alarm {
            ui.text(units[i], rect(num.right() + 5.0, r.cy() - 9.0, 40.0, 20.0), 13.0, 600, c.dim);
        }
    }
    if d.alarm {
        ui.center(":", rect(r.cx() - 10.0, r.cy() - DIAL_ROW / 2.0 - 1.0, 20.0, DIAL_ROW), 20.0, 600, c.dim);
    }
    ui.p.unclip();
    for (i, col) in cols.into_iter().enumerate() {
        ui.spot(col, &format!("{}: {}", names[i], d.value(i)), 12.0, Act::Dial(i)).glow = None;
    }
}

/// The next 24 hours in one line: from now at the left, filled up to the time the alarm rings. A time that is over is
/// not on it, and how long the fill is says how long it still is until then.
fn day(ui: &mut Ui, mut r: Rect, d: &Dial) {
    let (st, c) = (ui.st, ui.c);
    let now = st.now.div_euclid(60);
    let time = d.secs() / 60;
    let left = wait(st.now, time);
    r.cut_top(8.0);
    let mut head = r.cut_top(36.0).inset(END - 8.0, 0.0);
    // The hours and the minutes turn under the wheel, each by itself.
    let clock = st.clock(time);
    let w = ui.p.measure(&clock, 26.0, 600).ceil() + 2.0;
    let big = head.cut_left(w);
    ui.text(&clock, big, 26.0, 600, c.text);
    let hours = ui.p.measure(clock.split(':').next().unwrap_or(""), 26.0, 600) + 4.0;
    for (i, name, r) in [(0, tr("Hours"), rect(big.x - 6.0, big.y, hours + 6.0, big.h)), (1, tr("Minutes"), rect(big.x + hours, big.y, big.w - hours + 6.0, big.h))] {
        ui.spot(r, &format!("{name}: {}", d.value(i)), 10.0, Act::Dial(i));
    }
    let mut until = tr("in").to_string();
    if left >= 60 {
        until += &format!(" {} {}", left / 60, unit("h"));
    }
    if left % 60 > 0 {
        until += &format!(" {} {}", left % 60, unit("min"));
    }
    if (now + left).div_euclid(1440) > now.div_euclid(1440) {
        until = format!("{} · {until}", tr("Tomorrow"));
    }
    head.cut_left(16.0);
    ui.right(&until, head, 13.0, 400, c.dim);

    r.cut_top(8.0);
    let line = r.cut_top(LINE);
    let x = |after: i64| line.x + LINE / 2.0 + (line.w - LINE) * after as f32 / 1440.0;
    ui.p.fill(line, LINE / 2.0, c.track);
    ui.p.fill(rect(line.x, line.y, x(left) + LINE / 2.0 - line.x, LINE), LINE / 2.0, c.accent.alpha(0.35));
    r.cut_top(4.0);
    // With "AM" and "PM" there is room for half as many names.
    let every = if st.h24() { 3 } else { 6 };
    for hour in (now.div_euclid(60) + 1..=(now + 1440).div_euclid(60)).filter(|h| h.rem_euclid(3) == 0) {
        let at = x(hour * 60 - now);
        // The day changes where the mark is higher.
        let midnight = hour.rem_euclid(24) == 0;
        let h = if midnight { 14.0 } else { 6.0 };
        ui.p.fill(rect(at - 0.5, line.cy() - h / 2.0, 1.0, h), 0.5, if midnight { c.dim } else { c.faint });
        if hour.rem_euclid(every) == 0 && at > line.x + 18.0 && at < line.right() - 18.0 {
            ui.center(&st.clock(hour.rem_euclid(24) * 60), rect(at - 30.0, r.y, 60.0, 16.0), 11.0, 400, c.faint);
        }
    }
    ui.p.circle(x(left), line.cy(), LINE / 2.0 - 2.0, c.accent);
    ui.p.icon(g::ALARM, rect(x(left) - 12.0, line.cy() - 12.0, 24.0, 24.0), 12.0, c.on_accent);
    let s = ui.spot(line, &format!("{}: {clock}", tr("Alarm")), LINE / 2.0, Act::Slide(Slide::Alarm));
    s.role = Role::Slider;
    s.glow = None;
    s.value = left as f32 / 1440.0;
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
    if st.notes_held {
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

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::Island;

    fn with(n: u32) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        let note = |id| smooth_platform::notify::Note { id, app: "Mail".into(), aumid: String::new(), title: "Olek".into(), body: String::new(), at: 0, face: None, link: None };
        st.notes = (0..n).map(note).collect();
        st
    }
    fn open(st: &mut State, h: f32) -> (f32, f32) {
        st.notes_wide = wants_column(st, h);
        size(st, Ctx { apps: 0, monitor: 0, w: 1920.0, h, loose: false, slim: 0.0 })
    }

    #[test]
    fn a_few_notifications_need_no_column() {
        let none = open(&mut with(0), 1080.0);
        let two = open(&mut with(2), 1080.0);
        let three = open(&mut with(3), 1080.0);
        assert_eq!((none.0, two.0), (W, W));
        assert!(two.1 > none.1 && three.0 > W);
        // Where the rest leaves no room for them they get the column.
        assert!(open(&mut with(1), none.1 + 60.0).0 > W);
    }
    #[test]
    fn the_open_panel_keeps_its_width() {
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0, loose: false, slim: 0.0 };
        let mut st = with(1);
        let was = open(&mut st, 1080.0);
        st.notes = with(9).notes;
        assert_eq!(size(&st, ctx).0, was.0);
        let wide = open(&mut st, 1080.0);
        st.notes.clear();
        assert_eq!(size(&st, ctx), wide);
    }
    #[test]
    fn the_things_kept_make_way_for_the_list() {
        let mut st = with(2);
        let h = open(&mut st, 1080.0).1;
        let (notes, kept) = (notes_at(&st, h).unwrap(), stash_at(&st, h).unwrap().0);
        assert!(notes.bottom() < kept.y && kept.bottom() <= h);
    }
    #[test]
    fn stash_footer_fits_when_timer_expands() {
        for n in [0, 2, 4] {
            let mut st = with(n);
            st.cfg.home.timer = true;
            st.cfg.home.stash = true;
            st.dial = Some(Dial::new(false, 5400));
            for room in [600., 696., 776., 1056.] {
                let r = stash_at(&st, room).unwrap().0;
                assert!(r.bottom() <= room && r.h >= 28.);
                if notes_form(&st) == Notes::Among {
                    if let Some(q) = notes_at(&st, room) {
                        assert!(q.bottom() < r.y);
                    }
                }
            }
        }
    }
    #[test]
    fn the_list_is_in_one_place_only() {
        let mut st = with(5);
        st.cfg.notes_to(true);
        assert_eq!(open(&mut st, 1080.0).0, W);
        assert!(st.notes_in() == What::Notes && st.bell_aside() && notes_at(&st, 600.0).is_none());
        // Without the pill the bell opens the home panel, and the list is there.
        st.cfg.bar.order.retain(|i| *i != Island::Pill);
        assert!(st.notes_in() == What::Home && open(&mut st, 1080.0).0 > W);
    }
}
