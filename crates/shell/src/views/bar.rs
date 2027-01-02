//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::with_round;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, ChargeStyle, Count, Detail, DiskShows, Island, LayoutLetters, Rim};
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, tr, unit, weekday_short};
use smooth_core::store::Held;
use smooth_core::{rect, Rect};

/// Every island is as high as the pill, so that they line up.
pub const H: f32 = 44.0;
pub const PILL_H: f32 = 44.0;
/// The place of one icon.
pub fn slot() -> f32 {
    super::room(42.0)
}
/// The same for the programs of a screen, smaller when there are many and the user wants it so.
pub fn slot_on(st: &State, monitor: isize) -> f32 {
    slot() * tight(st, monitor)
}
fn tight(st: &State, monitor: isize) -> f32 {
    st.tight.borrow().get(&monitor).copied().unwrap_or(1.0)
}
/// A divider between two programs, with its room.
pub const BREAK: f32 = 18.0;
/// The room the dividers among these programs take.
pub fn dividers(st: &State, tasks: &[smooth_core::tasks::Task]) -> f32 {
    tasks.iter().skip(1).filter(|t| st.cfg.bar.breaks.contains(&t.id)).count() as f32 * BREAK
}
/// The line between Start and the apps, with its room.
pub const DIVIDER: f32 = 8.0;
/// The sprite of the mark, among those of the apps.
pub const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 28.0;
const SHOT_GAP: f32 = 8.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);
/// Two lines in the pill: a name and what goes with it, together in the middle.
const LINE1: f32 = PILL_H / 2.0 - 17.0;
const LINE2: f32 = PILL_H / 2.0;

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    /// Where the island begins that is drawn now, or the part of one.
    base: f32,
    h: f32,
    /// From top to bottom, at the left or the right of the screen; and how wide it is there, or has to be.
    down: bool,
    wide: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        self.put(w, w, f);
    }
    /// The same for what is not as high as wide; the height only counts from top to bottom.
    fn put(&mut self, w: f32, h: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = if self.down { rect(((self.wide - w) / 2.0).round(), self.x, w, h) } else { rect(self.x, 0.0, w, self.h) };
        match &mut self.ui {
            Some(ui) => f(ui, r),
            None => self.wide = self.wide.max(w),
        }
        self.x += if self.down { h } else { w };
    }
    /// A thin line between two things.
    fn line(&mut self, alpha: f32) {
        let (down, col) = (self.down, self.c.text.alpha(alpha));
        if down {
            self.put(16.0, 1.5, |ui, r| ui.p.fill(r, 0.75, col));
        } else {
            self.add(1.5, |ui, r| ui.p.fill(rect(r.x, r.cy() - 7.0, r.w, 14.0), 0.75, col));
        }
    }
    /// Room, as much as the user wants (Settings → Appearance → Airiness).
    fn gap(&mut self, w: f32) {
        self.x += super::air(w) * if self.down { 0.75 } else { 1.0 };
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        if self.down {
            // As large as fits: every upright island is as wide as the others.
            let mut size = size.min(12.5);
            let (lines, room) = (self.broken(s, size, weight), self.broken(like, size, weight));
            let widest = |size: f32| lines.iter().chain(&room).map(|l| self.sh.measure(l, size, weight, None).0).fold(0.0, f32::max);
            while size > 8.0 && widest(size) > H - 6.0 {
                size -= 0.5;
            }
            let w = widest(size).ceil() + 1.0;
            for n in 0..lines.len().max(room.len()) {
                self.put(w, (size * 1.35).round(), |ui, r| ui.center(lines.get(n).map_or("", |l| l), r, size, weight, col));
            }
            return;
        }
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    /// Words one under another where they would be wider than an upright island.
    fn broken(&self, s: &str, size: f32, weight: u16) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for w in s.split_whitespace() {
            match out.last_mut() {
                Some(l) if self.sh.measure(&format!("{l} {w}"), size, weight, None).0 <= H - 6.0 => *l += &format!(" {w}"),
                _ => out.push(w.into()),
            }
        }
        out
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st) } else { H };
    let down = st.cfg.bar.upright(i);
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, base: 0.0, h, down, wide: 0.0 };
    island(&mut f, st, ctx, i);
    if down {
        return if f.x > 0.0 { (H, f.x.ceil()) } else { (0.0, 0.0) };
    }
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 64.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, down) = (ui.st, ui.ctx, ui.c, ui.st.cfg.bar.upright(i));
    let (wide, h) = (ui.p.area().w, if down { H } else { ui.p.area().h });
    let sh = ui.p.shared();
    let all = st.cfg.bar.members(i);
    let parts = if all.len() < 2 { vec![] } else { places(st, sh, ctx, i) };
    if parts.is_empty() {
        let a = ui.p.area();
        cover(ui, i, a);
    }
    let along = |from: f32, to: f32| if down { rect(0.0, from, wide, to - from) } else { rect(from, 0.0, to - from, h) };
    for (p, from, to) in &parts {
        let a = along(*from, *to);
        if st.part == Some(*p) {
            let q = a.inset(3.0, 3.0);
            ui.p.fill(q, q.h.min(q.w) / 2.0, c.accent.alpha(0.24));
        }
        cover(ui, *p, a);
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, base: 0.0, h, down, wide }, st, ctx, i);
    // The dots at the beginning are the handle of the whole, and so are the lines between two: pulled they move them
    // all, clicked they say what can be done. The dots come under the pointer, and light up
    // while the button is down anywhere on it.
    let icons = parts.is_empty() && has_handle(st, i);
    let ends: Vec<f32> = if icons { vec![0.0] } else { parts.iter().map(|p| p.1).collect() };
    for (n, from) in ends.into_iter().enumerate() {
        let a = if n == 0 { along(2.0, 17.0) } else { along(from - SEAM / 2.0, from + SEAM / 2.0) };
        if n == 0 && (st.near == Some(i) || st.gripped == Some(i)) {
            let on = st.gripped == Some(i);
            let (col, q) = if on { (c.accent, 1.7) } else { (c.dim, 1.25) };
            for k in 0..6 {
                let (u, v) = ((k % 2) as f32 * 4.5 - 2.25, (k / 2) as f32 * 4.5 - 4.5);
                let (dx, dy) = if down { (v, u) } else { (u, v) };
                ui.p.circle(a.cx() + dx, a.cy() + dy, q, col);
            }
        }
        let round = a.w.min(a.h) / 2.0;
        let (name, menu) = if icons { (tr("Tray icons"), Menu::of(i)) } else { (tr("Islands put together"), Menu::Together(i)) };
        let s = ui.spot(if down { a.inset(6.0, 0.0) } else { a.inset(0.0, 6.0) }, name, round, Act::Open(What::Menu(menu)));
        s.alt = s.act.clone();
        s.tip = Some(format!("{name}\n{}", tr("Drag here to move them all")));
    }
    // Let go here, the dragged one goes into this.
    if st.join_into == Some(i) {
        let a = ui.p.area();
        let round = a.h.min(a.w) / 2.0;
        ui.p.fill(a, round, c.accent.alpha(0.22));
        ui.p.stroke(a.inset(1.0, 1.0), round - 1.0, 2.0, c.accent);
        // And on which side of what is there.
        let bar = match (down, st.join_first) {
            (false, true) => rect(a.x + 7.0, a.cy() - 9.0, 3.0, 18.0),
            (false, false) => rect(a.right() - 10.0, a.cy() - 9.0, 3.0, 18.0),
            (true, true) => rect(a.cx() - 9.0, a.y + 7.0, 18.0, 3.0),
            (true, false) => rect(a.cx() - 9.0, a.bottom() - 10.0, 18.0, 3.0),
        };
        ui.p.fill(bar, 1.5, c.accent);
    }
}
/// The room for the dots at the beginning of islands put together, by which all of them are moved. It is always there,
/// so that nothing moves when they come under the pointer.
const HANDLE: f32 = 6.0;
/// How wide the handle between two islands in one is.
const SEAM: f32 = 12.0;
/// What was put into one island: from where to where each of them is along it, from the middle of the line before it to
/// that of the next.
pub fn places(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> Vec<(Island, f32, f32)> {
    let (h, down) = (if i == Island::Pill { pill_height(st) } else { H }, st.cfg.bar.upright(i));
    let mut out: Vec<(Island, f32, f32)> = vec![];
    let mut x = HANDLE;
    for p in st.cfg.bar.members(i) {
        let mut own = Flow { ui: None, sh, c: st.pal, x: 0.0, base: 0.0, h, down, wide: 0.0 };
        alone(&mut own, st, ctx, p);
        // One with nothing to show has no place.
        if own.x <= 0.0 {
            continue;
        }
        let from = if let Some(last) = out.last_mut() {
            last.2 = x - close() + 0.75;
            x += 1.5 - 2.0 * close();
            last.2
        } else {
            HANDLE
        };
        x += own.x;
        out.push((p, from, x));
    }
    out
}
/// The whole of an island, or of a part of one, is one place to click.
fn cover(ui: &mut Ui, i: Island, a: Rect) {
    let st = ui.st;
    let Some(whole) = whole(st, i) else {
        // Its buttons are its own. Between them a part can be taken hold of, and has its menu.
        if grouped(st, i) {
            let s = ui.spot(a, &st.isle_name(i), 0.0, Act::None);
            (s.glow, s.alt, s.drag) = (None, Act::Open(What::Menu(Menu::of(i))), Some(part_key(i)));
        }
        return;
    };
    let s = ui.spot(a, &whole.0, a.h.min(a.w) / 2.0, whole.1);
    s.alt = Act::Open(What::Menu(Menu::of(i)));
    s.detail = detail(st, i);
    // Pulled by itself, a part comes out of the island it is in.
    s.drag = grouped(st, i).then(|| part_key(i));
    s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
    // Without words on it, it says them when pointed at.
    s.tip = match i {
        Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
        // Pointing at the language opens the list of layouts, as in Windows.
        Island::Layout => Some(String::new()),
        Island::Snip => Some(format!("{}\tWin+Shift+S", tr("Take a screenshot"))),
        Island::Air => Some(match (&st.air, st.cfg.weather.air_key.is_empty()) {
            (Some(_), _) => format!("{}: {}", tr("Air quality"), s.detail),
            (None, true) => format!("{}\n{}", tr("Air quality"), tr("Connect IQAir")),
            (None, false) => tr("Air quality").into(),
        }),
        // More of it than fits on the island.
        Island::Pill if st.pill() == Pill::Idle => match latest(st) {
            Some(Latest::Copied(i)) => Some(format!("{}\n{}", tr("What you copied"), unread(st, i.line()))),
            _ => None,
        },
        Island::Clip => Some(format!("{}\n{}\tWin+V", if s.detail.is_empty() { tr("Nothing here yet") } else { &s.detail }, tr("What you copied"))),
        _ if i.note().is_some() => Some([whole.0.as_str(), &s.detail].join("\n").trim_end().into()),
        _ if st.cfg.worded(i) == Some(false) => {
            let name = super::settings::island_name(i);
            Some(if s.detail.is_empty() { name.into() } else { format!("{name}: {}", s.detail) })
        }
        _ => None,
    };
}
/// Whether it has the dots that move all of it: one of several parts, and one of several icons of the tray, each of
/// which is taken by itself.
pub fn has_handle(st: &State, i: Island) -> bool {
    st.cfg.bar.members(i).len() > 1 || i.tray() && st.cfg.bar.host(i).is_none() && st.tray_on(i).len() > 1
}
/// Whether it was put together with another one.
fn grouped(st: &State, i: Island) -> bool {
    st.cfg.bar.host(i).is_some() || st.cfg.bar.members(i).len() > 1
}
/// What an island that is a part of another goes by while it is pulled out.
pub fn part_key(i: Island) -> String {
    format!("part:{i:?}")
}
/// How far from the left what an island says begins, after all that was put in front of it.
pub fn lead(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> f32 {
    let (h, down) = (if i == Island::Pill { pill_height(st) } else { H }, st.cfg.bar.upright(i));
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, base: 0.0, h, down, wide: 0.0 };
    let all = st.cfg.bar.members(i);
    f.x = if all.len() > 1 { HANDLE } else { 0.0 };
    for p in all.into_iter().take_while(|p| *p != i) {
        next(&mut f, st, ctx, p);
    }
    if f.x > HANDLE {
        f.x += 1.5 - 2.0 * close();
    }
    f.x
}
/// How much two neighbours in one island move together: the line between them is enough.
fn close() -> f32 {
    super::air(4.0)
}
/// An island with all that was put into it.
fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let all = st.cfg.bar.members(i);
    if all.len() < 2 {
        return alone(f, st, ctx, i);
    }
    f.x = HANDLE;
    for p in all {
        let from = f.ui.as_ref().map_or(0, |ui| ui.out.spots.len());
        next(f, st, ctx, p);
        // A part comes out by any of its buttons, but for those that are pulled for something else.
        if let Some(ui) = f.ui.as_mut() {
            ui.out.spots[from..].iter_mut().filter(|s| s.drag.is_none()).for_each(|s| s.drag = Some(part_key(p)));
        }
    }
    // None of them has anything to show.
    if f.x <= HANDLE {
        f.x = 0.0;
    }
}
/// One of those in an island, after what is there already.
fn next(f: &mut Flow, st: &State, ctx: Ctx, p: Island) {
    let mut own = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, base: 0.0, h: f.h, down: f.down, wide: 0.0 };
    alone(&mut own, st, ctx, p);
    // One with nothing to show has no line either.
    if own.x <= 0.0 {
        return;
    }
    if f.x > HANDLE {
        f.x -= close();
        f.line(0.18);
        f.x -= close();
    }
    f.base = f.x;
    alone(f, st, ctx, p);
    f.wide = f.wide.max(own.wide);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", load(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => load(s.cpu),
        Island::Disk => shown_disk(st).map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {} {}", d.letter, bytes(d.free), tr("free")),
            DiskShows::Activity => format!("{}: {} {}", d.letter, load(d.busy), tr("active")),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Charge => st.charged.iter().map(|d| format!("{} {}%", d.name, d.level)).collect::<Vec<_>>().join(", "),
        Island::Weather => st.weather.as_ref().map_or(String::new(), |w| match weather_air(st) {
            Some(a) => format!("{}, {} {}", degrees(st, w.temp), tr("Air quality"), a.aqi),
            None => degrees(st, w.temp),
        }),
        Island::Layout => st.layout.as_ref().map_or(String::new(), |l| l.name.clone()),
        Island::Air => st.air.as_ref().map_or(String::new(), |a| format!("{}, {}", a.aqi, super::widgets::air_name(a.level()))),
        Island::Clip => copied(st).map_or(String::new(), |t| short(&unread(st, t.line()), 160)),
        _ if i.note().is_some() => match st.bar_note(i).map(|n| &n.of) {
            Some(Held::Note(id)) => st.jots.iter().find(|j| j.id == *id).map_or(String::new(), |j| short(j.lines().0, 80)),
            Some(Held::List(l)) => format!("{}: {}", tr("Reminders"), st.todos.iter().filter(|t| t.list == *l && !t.done).count()),
            None => String::new(),
        },
        Island::System if st.cfg.bar.gauges.shown().next().is_none() => tr("Resources").into(),
        Island::System => st.cfg.bar.gauges.shown().map(|p| format!("{}: {}", super::settings::island_name(p), detail(st, p))).collect::<Vec<_>>().join("; "),
        _ => String::new(),
    }
}

/// The text that was copied last. A picture copied since is no text, and leaves it there.
fn copied(st: &State) -> Option<&smooth_core::stash::StashItem> {
    // Codes to log in with are nobody's business on a bar that is always in sight.
    st.stash.items.iter().filter(|i| matches!(i.kind, smooth_core::stash::StashKind::Text(_)) && !i.line().is_empty()).max_by_key(|i| i.at)
}
/// What came last, for a pill that has nothing else to say.
enum Latest<'a> {
    Note(&'a smooth_platform::notify::Note),
    Copied(&'a smooth_core::stash::StashItem),
}
fn latest(st: &State) -> Option<Latest<'_>> {
    if !st.cfg.bar.pill_latest {
        return None;
    }
    let a = &st.cfg.alerts;
    // Not where they are told of somewhere else, or not at all.
    let told = a.in_pill && !a.do_not_disturb && !st.notes_aside();
    let note = st.notes.iter().filter(|n| told && !a.muted.contains(&n.aumid) && !n.title.is_empty()).max_by_key(|n| n.at);
    // The island of the clipboard says that already.
    let copied = copied(st).filter(|_| !st.cfg.bar.order.contains(&Island::Clip));
    match (note, copied) {
        (Some(n), Some(c)) if c.at > n.at => Some(Latest::Copied(c)),
        (Some(n), _) => Some(Latest::Note(n)),
        (None, c) => c.map(Latest::Copied),
    }
}
/// A copied text as the bar may say it.
fn unread(st: &State, s: String) -> String {
    if st.cfg.bar.clip_mask {
        smooth_core::stash::masked(&s)
    } else {
        s
    }
}
/// Longest fitting prefix, expressed as a UTF-8 byte offset.
fn fitting_end(text: &str, fits: impl Fn(&str) -> bool) -> usize {
    let end = |n| text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
    let (mut lo, mut hi) = (0, text.chars().count());
    while lo < hi {
        let n = (lo + hi).div_ceil(2);
        if fits(&text[..end(n)]) {
            lo = n;
        } else {
            hi = n - 1;
        }
    }
    end(lo)
}
/// Work with the already masked line only. Never look up clipboard paths on disk.
fn copy_lines(line: &str, fits: impl Fn(&str, bool) -> bool) -> (String, String) {
    let clean = line.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(line);
    let path = std::path::Path::new(clean);
    let leaf = path.file_name().and_then(|n| n.to_str()).zip(path.parent().and_then(|p| p.to_str()));
    if let Some((name, parent)) = leaf.filter(|_| path.is_absolute() && !clean.contains(['\n', '\r', '|', '<', '>', '*', '?'])) {
        let mut title = name.to_owned();
        if let Some((stem, ext)) = name.rsplit_once('.').filter(|_| !fits(name, true)) {
            // Keep the extension even if a long filename alone is wider than the pill.
            let suffix = format!("…\u{2009}.{ext}");
            let end = fitting_end(stem, |s| fits(&format!("{s}{suffix}"), true));
            if end > 0 {
                title = format!("{}{suffix}", &stem[..end]);
            }
        }
        let folder = super::start::shortened(&parent.replace('/', "\\"), |s| fits(s, false));
        return (title, folder);
    }
    let title = short(line, 160);
    if fits(&title, true) {
        let label = tr("What you copied");
        return (title, if fits(label, false) { label.into() } else { String::new() });
    }
    // Use the second line for content instead of repeating the clipboard icon.
    let end = fitting_end(&title, |s| fits(s, true));
    let cut = title[..end].rfind(' ').filter(|&i| i > end / 2).unwrap_or(end);
    if cut == 0 {
        return (title, String::new());
    }
    (title[..cut].trim_end().into(), title[cut..].trim_start().into())
}

/// The air as the island of the weather says it: not when the air has an island of its own.
fn weather_air(st: &State) -> Option<&smooth_core::feeds::Air> {
    st.air.as_ref().filter(|_| st.cfg.weather.air_bar && !st.cfg.bar.order.contains(&Island::Air))
}
/// No more than `n` characters of it.
fn short(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some((at, _)) => format!("{}…", s[..at].trim_end()),
        None => s.into(),
    }
}

/// What the notification says, and what a click on it does.
pub fn toast(st: &State) -> Option<(String, Act)> {
    let t = st.toast.as_ref()?;
    let act = match &t.to {
        To::Sender => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::Update => Act::Open(What::Update),
        // One of them opens by itself.
        To::Reminders(v) => match v[..] {
            [i] => Act::TodoOpen(Some(i)),
            _ => Act::Planner(PlannerTab::Reminders),
        },
        To::Stay => Act::Stay,
        To::Hidden => Act::Open(What::Settings(crate::state::Page::Bar)),
        To::Code => Act::CopyCode,
    };
    Some((format!("{}: {}. {}", t.note.app, t.note.title, t.note.body), act))
}
/// Whether one of the answers already puts it away, so that it needs no cross.
pub fn agreed(st: &State) -> bool {
    st.toast.as_ref().is_some_and(|t| t.to == To::Hidden)
}
/// In place of an icon: the answer is written out.
const WORDS: char = '\0';
/// How wide the button of an answer is.
pub fn answer_width(sh: &Shared, (glyph, name, _): &(char, String, Act)) -> f32 {
    if *glyph == WORDS {
        sh.measure(name, 13.0, 600, None).0.ceil() + 28.0
    } else if *glyph == g::CLOSE {
        // Its ground needs a gap to the button beside it.
        34.0
    } else {
        28.0
    }
}
/// The button of an answer, 28 high, in the middle of `r`.
pub fn answer(ui: &mut Ui, r: Rect, (glyph, name, act): (char, String, Act)) {
    let mut r = r.center(r.w, 28.0);
    if glyph == g::CLOSE {
        r = r.cut_right(28.0);
    }
    if glyph == WORDS {
        ui.button(r, None, &name, crate::ui::Kind::Normal, act);
    } else if glyph == g::CLOSE {
        // Beside the one that takes it back: a little red.
        let (q, bad) = (r.center(28.0, 28.0), ui.c.bad);
        ui.p.fill(q, 14.0, bad.alpha(0.16));
        ui.p.icon(glyph, q, 12.0, bad);
        ui.spot(q, &name, 14.0, act).tip = Some(name.clone());
    } else {
        ui.icon_button(r, glyph, &name, act).tip = Some(name.clone());
    }
}
/// What can be answered to a reminder or an alarm right where it is told.
pub fn answers(st: &State) -> Vec<(char, String, Act)> {
    let later = || (g::SNOOZE, tr("In {} min").replace("{}", "10"), Act::Snooze);
    match st.toast.as_ref().map(|t| &t.to) {
        Some(To::Reminders(_)) => vec![(g::CHECK, tr("Done").into(), Act::ToldDone), later()],
        Some(To::Hidden) => vec![(WORDS, tr("Undo").into(), Act::Unhide), (g::CLOSE, tr("Close").into(), Act::NoteDismiss(0))],
        Some(To::Code) => vec![if st.code.as_ref().is_some_and(|c| c.copied) { (g::CHECK, tr("Copied").into(), Act::CopyCode) } else { (g::COPY, tr("Copy").into(), Act::CopyCode) }],
        Some(_) if st.ringing.is_some() => vec![later()],
        _ => vec![],
    }
}
/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => toast(st)?,
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Timer | Island::Alarm => Some((super::settings::island_name(i).to_string(), Act::Toggle(What::Home))),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Games => w("Games"),
        Island::Charge => w("Devices battery"),
        Island::System => w("Resources"),
        Island::Weather => Some((tr("Weather").to_string(), Act::Toggle(What::Weather))),
        Island::Layout => Some((tr("Keyboard layout").to_string(), Act::NextLayout)),
        Island::Calculator => Some((tr("Calculator").to_string(), Act::Url("calc.exe".into()))),
        Island::Snip => Some((tr("Take a screenshot").to_string(), Act::Snip)),
        Island::Maps => Some((tr("Maps").to_string(), Act::Maps(String::new()))),
        Island::Clip => Some((tr("What you copied").to_string(), Act::Toggle(What::Clips))),
        // Without a key or a town there is nothing to show yet, but a place to set them.
        Island::Air => Some((tr("Air quality").to_string(), if st.air.is_some() { Act::Toggle(What::Widget(Island::Air)) } else { Act::Open(What::Settings(crate::state::Page::Feeds)) })),
        Island::Clean => Some((tr("Cleaning").to_string(), Act::Open(What::Settings(crate::state::Page::Clean)))),
        Island::Status | Island::Clock | Island::Apps | Island::Tray | Island::Shelf => None,
        _ => st.bar_note(i).map(|_| (st.isle_name(i), Act::BarNoteOpen(i))),
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

/// The drive working the hardest, the one Windows is on when none works harder.
pub fn busiest_disk(st: &State) -> Option<&smooth_platform::stats::Disk> {
    let system = std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).unwrap_or('C').to_ascii_uppercase();
    st.stats.disks.iter().max_by(|a, b| a.busy.total_cmp(&b.busy).then((a.letter.to_ascii_uppercase() == system).cmp(&(b.letter.to_ascii_uppercase() == system))))
}
/// The drive the disk island speaks of: the first for its free space, the busiest for how hard it works.
fn shown_disk(st: &State) -> Option<&smooth_platform::stats::Disk> {
    match st.cfg.bar.disk {
        DiskShows::Free => st.stats.disks.first(),
        DiskShows::Activity => busiest_disk(st),
    }
}
pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
/// How hard a part of the computer works, with its tenth: 41,3%.
pub fn load(v: f32) -> String {
    let s = format!("{:.1}%", v.clamp(0.0, 1.0) * 100.0);
    if smooth_core::i18n::comma() {
        s.replace('.', ",")
    } else {
        s
    }
}
/// As wide as a load can be, for the room it takes on the bar.
const LOAD_WIDE: &str = "88,8%";
/// A gas mask, for the quality of the air: a head with two glasses, a filter in front and one on each side.
pub fn gas_mask(ui: &Ui, r: Rect, col: Color) {
    let k = r.w.min(r.h) / 16.0;
    let at = |x: f32, y: f32, q: f32, col: Color| ui.p.circle(r.cx() + (x - 8.0) * k, r.cy() + (y - 8.0) * k, q * k, col);
    let dark = smooth_core::color::rgb(0x101014);
    for x in [2.7, 13.3] {
        at(x, 11.4, 2.5, col);
    }
    at(8.0, 6.6, 6.1, col);
    at(8.0, 11.6, 4.0, col);
    for x in [5.4, 10.6] {
        at(x, 6.2, 2.0, dark);
    }
    // The filter in front, seen as a ring.
    at(8.0, 11.9, 2.3, dark);
    at(8.0, 11.9, 1.2, col);
}
/// Taking a picture of the screen: the corners of a frame as in a camera, and an island in the middle of it.
pub fn snip_mark(ui: &Ui, r: Rect, col: Color) {
    let k = r.w.min(r.h) / 18.0;
    let at = |x: f32, y: f32| (r.cx() + (x - 9.0) * k, r.cy() + (y - 9.0) * k);
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let p = |x: f32, y: f32| at(9.0 + sx * (x - 9.0), 9.0 + sy * (y - 9.0));
        // A bend of a quarter of a circle, with a short straight end on both sides.
        let mut v = vec![p(1.2, 6.2)];
        v.extend((0..=6).map(|n| (n as f32 * 15.0).to_radians()).map(|a| p(4.4 - 3.2 * a.cos(), 4.4 - 3.2 * a.sin())));
        v.push(p(6.2, 1.2));
        ui.p.scribble(&v, 1.5 * k, col);
    }
    let (x, y) = at(4.6, 7.2);
    ui.p.fill(rect(x, y, 6.0 * k, 3.6 * k), 1.8 * k, col);
    let (x, y) = at(12.7, 9.0);
    ui.p.circle(x, y, 1.2 * k, col.alpha(0.7));
}
/// The colours the index of the air is known by.
pub fn air_color(level: usize) -> Color {
    smooth_core::color::rgb([0x4ade80, 0xfacc15, 0xfb923c, 0xf87171, 0xa78bfa, 0xbe4b6c][level.min(5)])
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
/// Some players send their own logo where the cover goes: a shape on nothing, see-through in the corners.
fn logo_like(p: &smooth_platform::image::Pixels) -> bool {
    let (w, h) = (p.w as usize, p.h as usize);
    if w < 2 || h < 2 || p.bgra.len() < w * h * 4 {
        return false;
    }
    let alpha = |x: usize, y: usize| p.bgra[(y * w + x) * 4 + 3];
    [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().filter(|&&(x, y)| alpha(x, y) < 128).count() >= 3
}
/// The layout as the user wants it written (Settings → Keyboard layout).
pub fn layout_short(st: &State, l: &smooth_platform::keyboard::Layout) -> String {
    let b = &st.cfg.bar;
    let label = layout_text(l, b.layout_letters, b.layout_latin);
    if !b.layout_flag && !l.country.is_empty() && st.layouts.iter().any(|o| o.country != l.country && layout_text(o, b.layout_letters, b.layout_latin) == label) {
        return format!("{label} {}", l.country);
    }
    label
}
/// Three letters as the Windows taskbar shows them, ENG and in Russian or Ukrainian РУС, or two: EN, РУ; with `latin` RUS and RU.
pub fn layout_text(l: &smooth_platform::keyboard::Layout, letters: LayoutLetters, latin: bool) -> String {
    use smooth_core::i18n::code;
    let two = letters == LayoutLetters::Two;
    let native = match l.code.as_str() {
        "rus" => Some(("РУС", "РУ")),
        "ukr" => Some(("УКР", "УК")),
        "bel" => Some(("БЕЛ", "БЕ")),
        _ => None,
    };
    match native.filter(|_| !latin && matches!(code(), "ru" | "uk")) {
        Some((three, short)) => if two { short } else { three }.into(),
        None if l.code.is_empty() => "?".into(),
        None if two && !l.short.is_empty() => l.short.to_uppercase(),
        None if two => l.code.chars().take(2).collect::<String>().to_uppercase(),
        None => l.code.to_uppercase(),
    }
}
/// Room for the widest of the layouts there are, so that switching moves nothing on the bar.
fn layout_room(sh: &Shared, st: &State, size: f32) -> f32 {
    let usual: &[&str] = if st.cfg.bar.layout_letters == LayoutLetters::Two { &["РУ", "EN"] } else { &["РУС", "ENG"] };
    let mut w = usual.iter().map(|s| sh.measure(s, size, 600, None).0).fold(0.0, f32::max);
    for l in st.layouts.iter().chain(st.layout.iter()) {
        w = w.max(sh.measure(&layout_short(st, l), size, 600, None).0);
    }
    w.ceil() + 2.0
}
/// The flag of the layout's country if the user wants it, and its letters.
fn layout_mark(f: &mut Flow, st: &State, l: &smooth_platform::keyboard::Layout, size: f32) {
    if st.cfg.bar.layout_flag {
        let (h, w) = (14.0, (14.0 * super::flags::RATIO).round());
        f.add(w, |ui, r| super::flags::draw(ui.p, &ui.c, &l.country, r.center(w, h)));
        f.gap(8.0);
    }
    let short = layout_short(st, l);
    let (w, col) = (layout_room(f.sh, st, size), f.c.text);
    f.add(w, |ui, r| ui.center(&short, r, size, 600, col));
}
pub fn volume_glyph(st: &State) -> char {
    loudness(st.sound.volume, st.sound.muted)
}
/// The sign of a volume: the louder, the more waves.
pub fn loudness(volume: f32, muted: bool) -> char {
    match (volume * 100.0) as u32 {
        _ if muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

/// A glyph for each kind of device.
pub fn device_glyph(k: smooth_platform::charge::Kind) -> char {
    use smooth_platform::charge::Kind;
    match k {
        Kind::Headset => g::HEADPHONES,
        Kind::Mouse => g::MOUSE,
        Kind::Keyboard => g::KEYBOARD,
        Kind::Gamepad => g::GAMEPAD,
        Kind::Phone => g::PHONE,
        Kind::Speaker => g::SPEAKER,
        Kind::Other => g::BLUETOOTH,
    }
}

/// A battery as on a Mac: it fills up, and may say how full it is inside.
pub fn battery(ui: &Ui, r: Rect, level: u8, charging: bool, digits: bool) {
    battery_as(ui, r, level, charging, digits, false)
}

/// The three states of a battery, for those who want them in colour.
fn by_level(c: Palette, level: u8) -> Color {
    match level {
        0..=32 => c.bad,
        33..=65 => c.warn,
        _ => c.good,
    }
}
/// How full a level looks: green while charging, red and amber when low; grey when the device sleeps.
fn charge_color(ui: &Ui, level: u8, charging: bool, asleep: bool) -> Color {
    let c = ui.c;
    match level {
        _ if asleep => c.text.alpha(0.38),
        _ if ui.st.cfg.bar.charge_color => by_level(c, level),
        _ if charging => c.good,
        0..=10 => c.bad,
        11..=20 => c.warn,
        _ => c.text.alpha(0.92),
    }
}

/// A battery; one that sleeps (its last known level) is drawn faint.
pub fn battery_as(ui: &Ui, r: Rect, level: u8, charging: bool, digits: bool, asleep: bool) {
    let c = ui.c;
    let v = level.min(100) as f32 / 100.0;
    let body = rect(r.x, r.y, r.w - 3.0, r.h);
    let col = charge_color(ui, level, charging, asleep);
    let edge = c.text.alpha(if asleep { 0.42 } else { 0.95 });
    // A battery has its own shape, however round the interface is: with round ends it looks like a sausage.
    with_round(1.0, || {
        ui.p.stroke(body, 3.5, 1.2, edge);
        ui.p.fill(rect(body.right() + 0.8, body.cy() - 2.5, 2.2, 5.0), 1.1, edge);
    });
    let inner = body.inset(2.0, 2.0);
    // Behind a number the filling steps back, or its edge would cut through the digits.
    let col = match level {
        _ if !digits => col,
        _ if !asleep && (charging || level <= 20 || ui.st.cfg.bar.charge_color) => col.alpha(0.5),
        _ => col.alpha(0.3),
    };
    if v > 0.0 {
        with_round(1.0, || ui.p.fill(rect(inner.x, inner.y, (inner.w * v).max(2.5), inner.h), 1.8, col));
    }
    if digits {
        let ink = if asleep { c.dim } else { c.text };
        ui.center(&level.to_string(), rect(body.x, body.y - 0.5, body.w, body.h), (r.h * 0.66).min(10.5), 700, ink);
    }
    if charging {
        ui.p.icon(g::BOLT, rect(body.right() - 9.0, body.y - 7.0, 10.0, 10.0), 8.0, c.good);
    }
}

/// The other look: half a ring that fills from left to right, with the percent in its bowl.
pub fn half_ring(ui: &Ui, r: Rect, level: u8, charging: bool, asleep: bool) {
    let c = ui.c;
    let v = level.min(100) as f32 / 100.0;
    let radius = (r.w / 2.0 - 1.5).min(r.h * 0.55);
    let (x, y) = (r.cx(), r.cy() + radius * 0.5);
    let width = 2.2;
    ui.p.arc(x, y, radius, width, 0.75, 1.25, c.text.alpha(0.16));
    if v > 0.0 {
        ui.p.arc(x, y, radius, width, 0.75, 0.75 + 0.5 * v.max(0.03), charge_color(ui, level, charging, asleep));
    }
    let ink = if asleep { c.dim } else { c.text };
    let size = if level >= 100 { 8.0 } else { 9.5 };
    ui.center(&level.to_string(), rect(r.x, y - size - 1.0, r.w, size + 2.0), size, 700, ink);
    if charging {
        ui.p.icon(g::BOLT, rect(x - 3.5, y + 0.5, 7.0, 7.0), 6.5, c.good);
    }
}

/// The room at the ends of an island whose content is nearly as high as it is.
fn ends(v: f32) -> f32 {
    super::clear(v, 14.0, 42.0)
}
fn charge(f: &mut Flow, st: &State) {
    let (c, b) = (f.c, &st.cfg.bar);
    // Names are too long for an upright island; the icon tells the device there.
    let (name, icon) = (b.charge_name && !f.down, b.charge_icon || b.charge_name && f.down);
    f.gap(ends(12.0));
    if st.charged.is_empty() {
        f.add(30.0, |ui, r| battery(ui, r.center(30.0, 15.0), 0, false, false));
        f.gap(ends(12.0));
        return;
    }
    for (n, d) in st.charged.iter().enumerate() {
        if n > 0 {
            f.gap(12.0);
        }
        if icon || !name && !b.charge_percent {
            let ink = match d.asleep {
                true => c.dim,
                false if b.charge_color => by_level(c, d.level),
                false => c.text,
            };
            f.icon(device_glyph(d.kind), 14.0, ink);
            f.gap(4.0);
        }
        if name {
            f.text(&short_name(&d.name), 12.5, 500, if d.asleep { c.dim } else { c.text });
            f.gap(8.0);
        }
        let (level, charging, digits, asleep) = (d.level, d.charging, b.charge_percent, d.asleep);
        match b.charge_style {
            ChargeStyle::Arc => f.add(28.0, |ui, r| half_ring(ui, r.center(28.0, 26.0), level, charging, asleep)),
            ChargeStyle::Battery => f.add(if digits { 31.0 } else { 26.0 }, |ui, r| battery_as(ui, r.center(r.w, if digits { 15.0 } else { 13.0 }), level, charging, digits, asleep)),
        }
    }
    f.gap(ends(12.0));
}
/// The pinned games as covers, and the way to all of them.
fn shelf(f: &mut Flow, st: &State) {
    let v = super::games::kept(st);
    f.gap(ends(8.0));
    for i in &v {
        // Upright islands have their covers one under another.
        f.put(30.0, 40.0, |ui, r| super::games::small_cover(ui, i, r.center(26.0, 37.0)));
    }
    if !v.is_empty() {
        f.gap(4.0);
    }
    let up = match (st.cfg.bar.rim(Island::Shelf), v.is_empty()) {
        (_, true) => g::GAMEPAD,
        (Rim::Bottom, _) => g::UP,
        (Rim::Top, _) => g::DOWN,
        (Rim::Left, _) => g::RIGHT,
        (Rim::Right, _) => g::LEFT,
    };
    f.put(28.0, 30.0, |ui, r| {
        let q = r.center(28.0, 30.0);
        ui.p.icon(up, q, if up == g::GAMEPAD { 16.0 } else { 11.0 }, ui.c.dim);
        ui.spot(q, tr("All games"), 10.0, Act::Toggle(What::Widget(Island::Shelf))).tip = Some(tr("All games").into());
    });
    f.gap(8.0);
}

/// Names of devices are long; the bar has room for the part that tells them apart.
fn short_name(n: &str) -> String {
    let n = n.trim_start_matches("Razer ").trim_start_matches("ROG ").trim_end_matches(" White Edition");
    n.chars().take(16).collect()
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx, group: Island) {
    let pins = st.tray_on(group);
    if pins.is_empty() {
        return;
    }
    // One with an island to itself: that is round, like every island of one icon.
    if let (&[i], false) = (&pins[..], grouped(st, group) || group == Island::Tray && st.cfg.bar.tray_inside) {
        return f.add(H, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    if has_handle(st, group) && !grouped(st, group) && !(group == Island::Tray && st.cfg.bar.tray_inside) {
        f.x += HANDLE;
    }
    f.gap(4.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(4.0);
}

/// An island as nothing but its icon, which still says the most of it: how full, how warm, whether anything goes on.
fn mark(f: &mut Flow, st: &State, i: Island) {
    let (c, s) = (f.c, &st.stats);
    match i {
        Island::Memory => gauge(f, if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 }, g::MEMORY),
        Island::Cpu => gauge(f, s.cpu, g::CPU),
        Island::Disk => {
            let d = shown_disk(st).cloned().unwrap_or_default();
            let free = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
            gauge(f, if st.cfg.bar.disk == DiskShows::Free { free } else { d.busy }, g::DISK);
        }
        Island::Network => {
            // An arrow lights up while something really comes or goes.
            let lit = |v: f64| if v > 50_000.0 { c.accent } else { c.dim };
            let (down, up) = (lit(s.down), lit(s.up));
            f.add(24.0, |ui, r| {
                ui.center("↓", rect(r.x, r.y, 12.0, r.h), 15.0, 600, down);
                ui.center("↑", rect(r.x + 12.0, r.y, 12.0, r.h), 15.0, 600, up);
            });
        }
        Island::Weather => {
            let (sky, col) = st.weather.as_ref().map_or((sky_glyph(Sky::Cloudy, true), c.dim), |w| (sky_glyph(w.sky, w.day), c.text));
            f.add(24.0, |ui, r| ui.center(sky, r, 17.0, 400, col));
        }
        Island::Air => {
            let col = st.air.as_ref().map_or(c.dim, |a| air_color(a.level()));
            f.add(24.0, |ui, r| gas_mask(ui, r.center(20.0, 20.0), col));
        }
        Island::Layout => {
            if let Some(l) = &st.layout {
                let (h, w) = (16.0, (16.0 * super::flags::RATIO).round());
                f.add(24.0, |ui, r| super::flags::draw(ui.p, &ui.c, &l.country, r.center(w, h)));
            }
        }
        Island::Games => f.add(24.0, |ui, r| {
            let icon = games_icon(st);
            ui.picture(&icon, r.center(24.0, 24.0));
        }),
        Island::Snip => f.add(24.0, |ui, r| snip_mark(ui, r.center(18.0, 18.0), c.text)),
        _ if i.note().is_some() => {
            if let Some(n) = st.bar_note(i) {
                f.add(24.0, |ui, r| super::planner::note_mark(ui, n, r.center(18.0, 18.0)));
            }
        }
        _ => {
            let glyph = match i {
                Island::Github => g::CODE,
                Island::ScreenTime => g::STOPWATCH,
                Island::Calculator => g::CALC,
                Island::Maps => g::PLACE,
                Island::Clip => g::PASTE,
                _ => g::BROOM,
            };
            f.add(24.0, |ui, r| ui.p.icon(glyph, r, 16.0, c.text));
        }
    }
}
/// Round, and the icon as far from every side.
fn iconic(f: &mut Flow, st: &State, i: Island) {
    let shown: Vec<Island> = if i == Island::System { st.cfg.bar.gauges.shown().collect() } else { vec![i] };
    let side = (H - 24.0) / 2.0;
    f.x = f.base + side;
    match i {
        Island::Charge => {
            // One icon for each device, in the colour of its battery.
            for (n, d) in st.charged.iter().enumerate() {
                f.x += if n > 0 { 4.0 } else { 0.0 };
                f.add(24.0, |ui, r| ui.p.icon(device_glyph(d.kind), r, 16.0, charge_color(ui, d.level, d.charging, d.asleep)));
            }
            if st.charged.is_empty() {
                f.add(24.0, |ui, r| battery(ui, r.center(24.0, 13.0), 0, false, false));
            }
        }
        _ if shown.is_empty() => {
            let c = f.c;
            f.add(24.0, |ui, r| ui.p.icon(g::SPEED, r, 16.0, c.dim));
        }
        _ => {
            for (n, p) in shown.into_iter().enumerate() {
                f.x += if n > 0 { 8.0 } else { 0.0 };
                mark(f, st, p);
            }
        }
    }
    f.x += side;
}

fn alone(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    // Nothing was copied, so there is nothing to open either.
    if i == Island::Clip && st.stash.items.is_empty() || i.note().is_some() && st.bar_note(i).is_none() {
        return;
    }
    // The rings of the AI limits are drawn with the rest of them, below.
    if st.cfg.worded(i) == Some(false) && i != Island::Ai {
        if i == Island::Layout && st.layout.as_ref().is_none_or(|l| l.count < 2) {
            return;
        }
        return iconic(f, st, i);
    }
    spelled(f, st, ctx, i)
}
/// An island with all it says.
fn spelled(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st, ctx.slim),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray if st.cfg.bar.tray_inside => return,
        _ if i.tray() => return tray(f, st, ctx, i),
        Island::Charge => return charge(f, st),
        Island::Layout => return layout(f, st),
        Island::System => return gauges(f, st, ctx),
        Island::Shelf => return shelf(f, st),
        Island::Timer | Island::Alarm => {
            f.gap(12.0);
            if st.counting(i) {
                count(f, st, i, 0);
            } else {
                ready(f, st, i);
            }
            f.gap(8.0);
            return;
        }
        Island::Status | Island::Clock => {
            f.gap(4.0);
            // Each thing its own button, as in Windows; pointing at one says what its keys are.
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, tip: Option<String>, pad: (f32, f32), draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(pad.0);
                draw(f);
                f.gap(pad.1);
                let r = if f.down { rect(4.0, from, f.wide - 8.0, f.x - from) } else { rect(from, 4.0, f.x - from, f.h - 8.0) };
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Isle(i)));
                    s.detail = detail;
                    s.tip = tip;
                    // The language can be pulled out, to stand by itself.
                    s.drag = matches!(s.act, Act::NextLayout).then(|| part_key(Island::Layout));
                }
            };
            let wide = (8.0, 8.0);
            let icon = (4.0, 4.0);
            if i == Island::Clock {
                // Date and time in one button: pointing opens the calendar, a click keeps it open.
                let when = format!("{}, {}", smooth_core::i18n::long_date(day), st.clock(minutes(st.now)));
                chunk(f, tr("Calendar"), when, Act::Toggle(What::Calendar), Some(String::new()), wide, &mut |f| {
                    // At the side of the screen there is no room for the year.
                    if st.cfg.general.date_below && !f.down {
                        let (time, date) = (st.clock(minutes(st.now)), smooth_platform::util::short_date(day.y, day.m, day.d));
                        let long = |s: &str, size: f32, weight: u16| f.sh.measure(s, size, weight, None).0;
                        // Two lines alike, as in Windows.
                        const SIZE: f32 = 12.5;
                        let w = long(&time, SIZE, 500).max(long(&st.clock(20 * 60), SIZE, 500)).max(long(&date, SIZE, 500)).ceil() + 1.0;
                        return f.add(w, |ui, r| {
                            ui.right(&time, rect(r.x, r.cy() - 16.5, r.w, 16.0), SIZE, 500, c.text);
                            ui.right(&date, rect(r.x, r.cy() + 0.5, r.w, 16.0), SIZE, 500, c.text);
                        });
                    }
                    // The day of the week quiet, the date clear, then a thin line before the time.
                    f.text(weekday_short(day.weekday()), 12.5, 500, c.dim);
                    f.gap(4.0);
                    f.text(&day.d.to_string(), 13.0, 600, c.text);
                    f.gap(8.0);
                    f.line(0.24);
                    f.gap(8.0);
                    f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
                });
                if st.bell_aside() {
                    f.line(0.24);
                    let n = st.missed.len();
                    let tip = if n > 0 { format!("{}: {n}", tr("Notifications")) } else { tr("Notifications").into() };
                    chunk(f, tr("Notifications"), n.to_string(), Act::Toggle(st.notes_in()), Some(tip), wide, &mut |f| still_bell(f, st));
                }
                f.gap(4.0);
                return;
            }
            if st.cfg.bar.tray_inside {
                tray(f, st, ctx, Island::Tray);
            }
            // As in Windows: only when there is another layout to switch to. Pointing opens the list. With an island
            // of its own, it is there instead.
            if let Some(l) = st.layout.as_ref().filter(|l| l.count > 1 && !st.cfg.bar.order.contains(&Island::Layout)) {
                // Every layout takes the same room, so switching does not move the clock.
                chunk(f, tr("Keyboard layout"), l.name.clone(), Act::NextLayout, Some(String::new()), wide, &mut |f| layout_mark(f, st, l, 12.0));
                f.line(0.24);
            }
            if let Some(app) = st.in_use.camera.first() {
                let who = tr("Camera in use: {}").replace("{}", &st.app_name(app));
                chunk(f, tr("Camera"), who.clone(), Act::Url("ms-settings:privacy-webcam".into()), Some(who), icon, &mut |f| f.icon(g::CAMERA, 13.0, c.good));
            }
            // Microphone, network and sound in one button that opens the quick settings, as before.
            let mic = !st.sound.input.is_empty() || !st.in_use.microphone.is_empty();
            let off = st.sound.mic_muted && !st.sound.input.is_empty();
            // Who listens, the tip says; the icon stays as the others are.
            let listening = st.in_use.microphone.first().map(|a| st.app_name(a));
            let name = if st.net.name.is_empty() { tr("Not connected").to_string() } else { st.net.name.clone() };
            let out = st.sound.devices.iter().find(|d| d.id == st.sound.device).map_or(tr("Sound"), |d| d.name.as_str());
            let level = if st.sound.muted { tr("Off").to_string() } else { percent(st.sound.volume) };
            let mut head = format!("{name}\n{out}: {level}");
            if mic {
                let state = if off { tr("Microphone is off").to_string() } else { tr("Microphone is on").to_string() };
                head += &match &listening {
                    Some(app) if !off => format!("\n{state} · {}", tr("Listening: {}").replace("{}", app)),
                    _ => format!("\n{state}"),
                };
            }
            let mut tip = format!("{head}\n{}\tWin+A\n{}\t{}", tr("Quick settings"), tr("Volume"), tr("Mouse wheel"));
            if mic {
                tip += &format!("\n{}\tWin+Alt+K", tr("Microphone"));
            }
            chunk(f, tr("Quick settings"), format!("{name}, {level}"), Act::Toggle(What::Quick(Quick::Main)), Some(tip), wide, &mut |f| {
                if mic && st.cfg.bar.mic {
                    // Switched off: worth seeing, so nobody talks into a dead microphone.
                    let col = match () {
                        _ if off => c.bad.mix(c.dim, 0.35),
                        _ => c.text,
                    };
                    f.icon(if off { g::MIC_OFF } else { g::MIC }, 14.0, col);
                    f.gap(8.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
            });
            if let Some(b) = &st.battery {
                let says = format!("{}: {}%", tr("Battery"), b.percent);
                f.line(0.24);
                chunk(f, tr("Battery"), says.clone(), Act::Toggle(What::Quick(Quick::Power)), Some(says), wide, &mut |f| {
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(4.0);
                    f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
                });
            }
            f.gap(4.0);
            return;
        }
        _ => {}
    }
    f.gap(12.0);
    match i {
        Island::Weather => match &st.weather {
            Some(w) => {
                f.text(sky_glyph(w.sky, w.day), 15.0, 400, c.text);
                f.gap(8.0);
                f.sized(&degrees(st, w.temp), "-88°", 13.0, 600, c.text);
                if let Some(a) = weather_air(st) {
                    f.gap(8.0);
                    f.add(17.0, |ui, r| gas_mask(ui, r.center(17.0, 17.0), air_color(a.level())));
                    f.gap(5.0);
                    f.sized(&a.aqi.to_string(), "88", 13.0, 600, c.text);
                }
            }
            None => {
                f.text(sky_glyph(Sky::Cloudy, true), 15.0, 400, c.dim);
                f.gap(8.0);
                f.text("—", 13.0, 600, c.dim);
            }
        },
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&load(v), LOAD_WIDE, 13.0, 600, c.text);
            f.gap(4.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(8.0);
            f.sized(&load(v), LOAD_WIDE, 13.0, 600, c.text);
            f.gap(8.0);
            let (w, tall, over) = if f.down { (32.0, 24.0, 2.0) } else { (52.0, H, 11.0) };
            f.put(w, tall, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, r.y + over, r.w, r.h - 2.0 * over), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = shown_disk(st).cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    if !f.down {
                        f.gap(4.0);
                        f.text(tr("free"), 12.5, 400, c.dim);
                    }
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&load(d.busy), LOAD_WIDE, 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = f.base + (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(8.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(4.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(8.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            if !f.down {
                f.gap(4.0);
                f.text(tr("today"), 12.5, 400, c.dim);
            }
            f.gap(12.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 4.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(4.0);
            }
            f.gap(4.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Games | Island::Clean | Island::Calculator | Island::Snip | Island::Maps => {
            // A name would not fit across an upright island.
            if f.down {
                f.x = f.base;
                return iconic(f, st, i);
            }
            mark(f, st, i);
            f.gap(8.0);
            f.text(super::settings::island_name(i), 13.0, 600, c.text);
        }
        _ if i.note().is_some() => {
            // A name would not fit across an upright island.
            if f.down {
                f.x = f.base;
                return iconic(f, st, i);
            }
            mark(f, st, i);
            f.gap(6.0);
            f.text(&short(&st.isle_name(i), 18), 13.0, 600, c.text);
        }
        Island::Air => {
            let col = st.air.as_ref().map_or(c.dim, |a| air_color(a.level()));
            f.add(20.0, |ui, r| gas_mask(ui, r.center(19.0, 19.0), col));
            f.gap(7.0);
            match &st.air {
                Some(a) => f.sized(&a.aqi.to_string(), "88", 13.0, 600, c.text),
                None => f.text("—", 13.0, 600, c.dim),
            }
        }
        Island::Clip => {
            if f.down {
                f.x = f.base;
                return iconic(f, st, i);
            }
            let Some(t) = copied(st) else {
                // Only a picture or a file: there is nothing to read.
                f.x = f.base;
                return iconic(f, st, i);
            };
            let line = unread(st, super::clips::title(t));
            mark(f, st, i);
            f.gap(8.0);
            // A colour is shown too. Always as long, or the bar would move with
            // everything that is copied.
            f.add(144.0, |ui, mut r| {
                if let Some(col) = t.color() {
                    ui.p.fill(r.cut_left(16.0).center(16.0, 16.0), 5.0, col);
                    r.cut_left(8.0);
                }
                ui.text(&line, r, 13.0, 500, c.text)
            });
        }
        Island::Wallpaper => {
            f.x = f.base + 4.0;
            let (w, down) = (if f.down { 36.0 } else { 76.0 }, f.down);
            f.put(w, 72.0, |ui, r| {
                let r = if down { r } else { r.inset(0.0, 4.0) };
                let round = r.h.min(r.w) / 2.0;
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, round, 1.0),
                    None => ui.p.fill(r, round, c.track),
                }
            });
            f.gap(4.0);
            return;
        }
        _ => {}
    }
    f.gap(12.0);
}

/// Processor, memory, disks and network on one island, a thin line between them. With all of them switched off, a
/// meter is left to open the small task manager by.
fn gauges(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let parts: Vec<Island> = st.cfg.bar.gauges.shown().collect();
    if parts.is_empty() {
        f.gap(12.0);
        f.icon(g::SPEED, 15.0, c.dim);
        f.gap(12.0);
        return;
    }
    for (n, p) in parts.into_iter().enumerate() {
        if n > 0 {
            f.x -= super::air(4.0);
            f.line(0.18);
            f.x -= super::air(4.0);
        }
        if st.cfg.worded(p) == Some(false) {
            f.gap(12.0);
            mark(f, st, p);
            f.gap(12.0);
        } else {
            spelled(f, st, ctx, p);
        }
    }
}

/// The keyboard layout on an island of its own: only when there is another one to switch to.
fn layout(f: &mut Flow, st: &State) {
    let Some(l) = st.layout.as_ref().filter(|l| l.count > 1) else { return };
    f.gap(12.0);
    layout_mark(f, st, l, 12.5);
    f.gap(12.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// Which of the `n` apps of a screen are on its bar: as many as fit, from where the wheel has got to.
pub fn apps_seen(st: &State, ctx: Ctx, n: usize) -> std::ops::Range<usize> {
    let fit = ctx.apps.min(n);
    let from = st.apps_from.get(&ctx.monitor).map_or(0, |f| (*f).min(n - fit));
    from..from + fit
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    f.gap(4.0);
    f.add(slot(), |ui, r| {
        let a = r.center(36.0, 32.0);
        // Another sign is another picture; the rest of its look changes in place.
        let sign = st.cfg.bar.start_sign;
        let key = format!("{START}{sign:?}");
        let draw = Drawn::Flow(std::rc::Rc::new(crate::sign::Paints::of(st)), sign);
        ui.out.sprites.push(Sprite { key: format!("{key}#flow"), r: crate::flow::seat(a, st), draw, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::StartButton));
        s.pic = Some(key);
    });
    let tasks = st.tasks_on(ctx.monitor);
    let seen = apps_seen(st, ctx, tasks.len());
    let n = seen.len();
    // A thin line between Start and the apps, as between the date and the time.
    if n > 0 {
        let down = f.down;
        f.put(if down { 20.0 } else { DIVIDER }, DIVIDER, |ui, r| {
            let line = if down { r.center(20.0, 1.5) } else { r.center(1.5, 20.0) };
            ui.p.fill(line, 0.75, c.text.alpha(0.22))
        });
    }
    let (k, slot_k) = (tight(st, ctx.monitor), slot_on(st, ctx.monitor));
    let icon = st.cfg.bar.icon_size * k;
    let broken = dividers(st, &tasks[seen.clone()]) > 0.0;
    let row = rect(f.x, 0.0, slot_k * n as f32, f.h);
    if let Some(ui) = &mut f.ui {
        // Upright, or with dividers among them, the others just take their places.
        ui.out.rolled = (!f.down && !broken).then_some((seen.start, row));
        // The others need their pictures too, before the wheel brings them: one that arrives on the way would jump.
        for t in tasks.iter().filter(|t| t.id != SETTINGS) {
            ui.st.icon(st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id));
        }
    }
    for (at, t) in tasks[seen.clone()].iter().enumerate() {
        if at > 0 && st.cfg.bar.breaks.contains(&t.id) {
            let down = f.down;
            f.put(if down { 20.0 } else { BREAK }, BREAK, |ui, r| {
                let line = if down { r.center(20.0, 1.5) } else { r.center(1.5, 20.0) };
                ui.p.fill(line, 0.75, c.text.alpha(0.22))
            });
        }
        f.add(slot_k, |ui, r| {
            let name = st.app_name(&t.id);
            let ours = t.id == SETTINGS;
            let on = if ours { st.settings_shown } else { t.windows.contains(&st.active) };
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows", ["okno", "okna", "okien"])) };
            let s = ui.spot(r.center(38.0 * k, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = Some(t.id.clone());
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let pic = if ours { None } else { ui.st.icon(key) };
            // An icon without the usual margin is drawn a little smaller, so that all look the same size.
            let icon = icon * pic.as_deref().map_or(1.0, optical);
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let draw = match pic {
                Some(b) => Drawn::Icon(b, 1.0),
                None if ours => Drawn::Gear,
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() || !st.cfg.bar.hidden_apps.is_empty() {
        f.add(slot(), |ui, r| {
            let alert = tasks.iter().enumerate().any(|(i, t)| !seen.contains(&i) && st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(4.0);
    // Dragged by an end it gets longer, and the smaller islands make room.
    if !f.down {
        let (end, h) = (f.x, f.h);
        if let Some(ui) = &mut f.ui {
            for (x, right) in [(0.0, false), (end - 7.0, true)] {
                ui.spot(rect(x, 0.0, 7.0, h), tr("How many programs fit"), 0.0, Act::ResizeApps(right)).glow = None;
            }
        }
    }
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
fn hello(st: &State) -> &'static str {
    match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = hello(st);
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

fn bell(f: &mut Flow, st: &State) {
    let c = f.c;
    f.icon(g::BELL, 12.0, c.accent);
    f.gap(4.0);
    f.text(&st.missed.len().min(99).to_string(), 12.0, 600, c.text);
}
/// The bell beside the clock: always there and always as wide, so that nothing moves when something comes. Grey while
/// there is nothing new.
fn still_bell(f: &mut Flow, st: &State) {
    let (c, n) = (f.c, st.missed.len().min(99));
    let number = if n > 0 { n.to_string() } else { String::new() };
    let col = if n > 0 { c.accent } else { c.dim };
    if f.down {
        f.icon(g::BELL, 14.0, col);
        return f.sized(&number, "88", 12.0, 600, c.text);
    }
    let wide = |s: &str| f.sh.measure(s, 12.0, 600, None).0.ceil() + 1.0;
    let (icon, gap) = (16.0, 4.0);
    let (all, now) = (icon + gap + wide("88"), if n > 0 { icon + gap + wide(&number) } else { icon });
    f.add(all, |ui, r| {
        let x = (r.cx() - now / 2.0).round();
        ui.p.icon(g::BELL, rect(x, r.y, icon, r.h), 14.0, col);
        if n > 0 {
            ui.text(&number, rect(x + icon + gap, r.y, now - icon - gap, r.h), 12.0, 600, c.text);
        }
    });
}
/// What came since the main panel was last open, beside the song: a notification itself is gone after a moment.
fn missed(f: &mut Flow, st: &State, tight: u8) {
    if st.missed.is_empty() || st.bell_aside() || tight > 3 {
        return;
    }
    bell(f, st);
    f.gap(12.0);
}
/// The least room for the name of a song, however many programs there are.
const SONG: f32 = 72.0;
/// How much of that the waves of the sound cover at its end while it plays.
const SOUND: f32 = 32.0;
/// The room a song gets: as much as its longer line, and no more than the user allows.
fn song(sh: &Shared, st: &State, title: &str, artist: &str, slim: f32) -> f32 {
    let w = sh.measure(title, 13.0, 600, None).0.max(sh.measure(artist, 11.5, 400, None).0).ceil() + 2.0;
    (w + SOUND).clamp(SONG, (st.cfg.bar.pill.text() + SOUND - slim).max(SONG))
}
/// How much the pill leaves out to keep within its room, step by step: the rings of what counts down, the name of the song
/// beside it, the buttons there, the bell, and in the end the cover of the song,
/// or beside anything else all that counts down. The last step is for a bar full of programs: a word or a sign is enough.
const TIGHT: std::ops::RangeInclusive<u8> = 0..=6;
/// The place the pill has among the other islands. It is always as long as songs may get, whatever is in it: a pill that
/// changes its length with every little thing moves all that is beside it.
fn pill_room(sh: &Shared, st: &State, slim: f32) -> f32 {
    let keep = super::air(8.0 + 8.0 + 16.0) + 28.0 + (st.cfg.bar.pill.text() + SOUND - slim).max(SONG);
    // Only what stays there, and cannot be any shorter, gets more.
    let below = st.pill_below();
    keep.max(pill_length(sh, st, &below, LEAST, slim, squeeze(sh, st, &below, slim, keep)))
}
/// How long the pill is on the screen. What is there for a moment and needs more room lies over the neighbours, which stay
/// where they are.
pub fn pill_spread(sh: &Shared, st: &State, slim: f32) -> f32 {
    let (what, room) = (st.pill(), pill_room(sh, st, slim));
    if st.cfg.bar.members(Island::Pill).len() > 1 {
        return room;
    }
    let more = if what == Pill::Toast { 0.0 } else { LEAST };
    room.max(pill_length(sh, st, &what, more, slim, squeeze(sh, st, &what, slim, room))).ceil()
}
/// For `more`: as short as it gets.
const LEAST: f32 = f32::MIN / 4.0;
fn pill_length(sh: &Shared, st: &State, what: &Pill, more: f32, slim: f32, tight: u8) -> f32 {
    let mut own = Flow { ui: None, sh, c: st.pal, x: 0.0, h: PILL_H, down: false, wide: 0.0, base: 0.0 };
    contents(&mut own, st, what, more, slim, tight);
    own.x
}
fn squeeze(sh: &Shared, st: &State, what: &Pill, slim: f32, room: f32) -> u8 {
    TIGHT.into_iter().find(|t| pill_length(sh, st, what, LEAST, slim, *t) <= room + 0.5).unwrap_or(*TIGHT.end())
}
fn pill(f: &mut Flow, st: &State, slim: f32) {
    let room = pill_room(f.sh, st, slim);
    if f.ui.is_none() {
        f.x += room;
        return;
    }
    let what = st.pill();
    let all = if st.cfg.bar.members(Island::Pill).len() > 1 { room } else { f.ui.as_ref().map_or(room, |ui| ui.p.area().w).max(room) };
    let (from, tight) = (f.x, squeeze(f.sh, st, &what, slim, all));
    let more = all - pill_length(f.sh, st, &what, 0.0, slim, tight);
    if matches!(what, Pill::Timer | Pill::Code) || (what == Pill::Idle && latest(st).is_none()) {
        // Nothing in it can be longer, so it stays in the middle.
        f.x += more.max(0.0) / 2.0;
        contents(f, st, &what, more.min(0.0), slim, tight);
    } else {
        contents(f, st, &what, more, slim, tight);
    }
    f.x = from + all;
}
/// What counts down in the pill; where there is hardly any room, only the first.
fn counted(st: &State, tight: u8) -> Vec<Island> {
    let mut all = st.counts();
    if tight > 5 {
        all.truncate(1);
    }
    all
}
fn contents(f: &mut Flow, st: &State, what: &Pill, more: f32, slim: f32, tight: u8) {
    says(f, st, what, more, slim, tight);
    // What counts down keeps its place beside the music, an event or the agents.
    let gives_way = tight > 4 && *what != Pill::Media;
    if !gives_way && !matches!(what, Pill::Idle | Pill::Timer | Pill::Code | Pill::Toast | Pill::Shot) {
        for i in counted(st, tight) {
            f.line(0.18);
            f.gap(8.0);
            held(f, st, i, tight);
            f.gap(8.0);
        }
    }
}
/// What the pill knows a countdown by that is pulled out of it.
pub fn count_key(i: Island) -> &'static str {
    if i == Island::Alarm {
        "count:alarm"
    } else {
        "count:timer"
    }
}
/// A countdown inside the pill: a part of its own, that can be pulled out.
fn held(f: &mut Flow, st: &State, i: Island, tight: u8) {
    let mut own = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, base: 0.0, h: f.h, down: false, wide: 0.0 };
    count(&mut own, st, i, tight);
    let r = rect(f.x - 4.0, 5.0, own.x + 8.0, f.h - 10.0);
    if let Some(ui) = &mut f.ui {
        let name = super::settings::island_name(i);
        let s = ui.spot(r, name, r.h / 2.0, Act::Toggle(What::Home));
        s.alt = Act::Open(What::Menu(Menu::of(i)));
        s.drag = Some(count_key(i).into());
        s.tip = Some(match &st.alarm {
            Some(a) if i == Island::Alarm => format!("{name}: {}\n{}", st.clock(minutes(a.at)), tr("Pull it out to keep it apart")),
            _ => format!("{name}\n{}", tr("Pull it out to keep it apart")),
        });
    }
    count(f, st, i, tight);
}
/// The island of the timer or of the alarm while nothing runs: the timer starts the focus, a click elsewhere opens the
/// home panel, where both are set.
fn ready(f: &mut Flow, st: &State, i: Island) {
    let c = f.c;
    let glyph = if i == Island::Alarm { g::ALARM } else { g::FOCUS };
    f.add(24.0, |ui, r| ui.p.icon(glyph, r, 15.0, c.dim));
    if i == Island::Alarm {
        return f.gap(4.0);
    }
    f.gap(8.0);
    let t = countdown(st.cfg.home.focus_minutes * 60);
    f.sized(&t, &t, 15.0, 600, c.dim);
    f.gap(4.0);
    f.put(28.0, 28.0, |ui, r| {
        ui.icon_button(r.center(28.0, 28.0), g::PLAY, tr("Focus"), Act::Focus).tip = Some(tr("Focus").into());
    });
}
/// What stands for the games: a picture chosen by hand, Steam, or a gamepad.
fn games_icon(st: &State) -> IconRef {
    let own = st.cfg.bar.icons.get(GAMES).cloned();
    if let Some(k) = own.as_ref().and_then(|p| p.strip_prefix(SIGN)) {
        return IconRef::Glyph(GAME_SIGNS.into_iter().find(|s| sign_key(*s) == k).unwrap_or(g::GAMEPAD));
    }
    own.or_else(|| st.steam.clone().filter(|_| st.cfg.library.steam_icon)).map_or(IconRef::Glyph(g::GAMEPAD), IconRef::File)
}
/// The signs to choose from for the island of games; the first is its own.
const GAME_SIGNS: [char; 12] = [g::GAMEPAD, g::PLACE, '\u{EB44}', '\u{EA86}', '\u{E99A}', g::BOLT, '\u{E734}', '\u{EB51}', g::SHIELD, g::FLAG, '\u{EBE8}', '\u{E804}'];
/// How such a sign is kept in the place of a file.
const SIGN: &str = "sign:";
fn sign_key(s: char) -> String {
    format!("{:X}", s as u32)
}
/// All the island of games can wear, whether it does, and what puts it on. Twelve at most.
pub fn game_icons(st: &State) -> Vec<(IconRef, bool, Act)> {
    let now = games_icon(st);
    let own = st.cfg.bar.icons.contains_key(GAMES);
    let wear = |icon: Option<String>, steam: bool| {
        Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| {
            c.library.steam_icon = steam;
            match &icon {
                Some(k) => c.bar.icons.insert(GAMES.into(), k.clone()),
                None => c.bar.icons.remove(GAMES),
            };
        }))
    };
    let mut v = vec![(IconRef::Glyph(g::GAMEPAD), matches!(now, IconRef::Glyph(g::GAMEPAD)), wear(None, false))];
    if let Some(s) = &st.steam {
        v.push((IconRef::File(s.clone()), !own && st.cfg.library.steam_icon, wear(None, true)));
    }
    // The picture from the disk, while it is worn.
    if let (true, IconRef::File(_)) = (own, &now) {
        v.push((now.clone(), true, Act::None));
    }
    let left = 12 - v.len();
    v.extend(GAME_SIGNS.into_iter().skip(1).take(left).map(|s| {
        let on = matches!(now, IconRef::Glyph(n) if n == s);
        (IconRef::Glyph(s), on, wear(Some(format!("{SIGN}{}", sign_key(s))), false))
    }));
    v
}
/// The name the picture chosen for the island of games is kept under.
pub const GAMES: &str = "island:games";
/// The time that is left, always to the second, with a ring around its icon and what stops it.
fn count(f: &mut Flow, st: &State, i: Island, tight: u8) {
    let c = f.c;
    let (ring, button) = (st.cfg.bar.count_icon && tight < 1, tight < 3);
    if let (Island::Timer, None, Some(w)) = (i, &st.timer, &st.stopwatch) {
        let secs = w.now(smooth_platform::util::now_ms()) / 1000;
        if ring {
            f.put(28.0, 28.0, |ui, r| ui.p.icon(g::STOPWATCH, r, 15.0, c.dim));
            f.gap(4.0);
        }
        let on = w.since.is_some();
        f.sized(&countdown(secs), &countdown(secs), 15.0, 600, if on { c.text } else { c.dim });
        if !button {
            return;
        }
        f.gap(4.0);
        f.put(28.0, 28.0, |ui, r| {
            let (glyph, label) = if on { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Resume")) };
            ui.icon_button(r.center(28.0, 28.0), glyph, label, Act::Stopwatch).tip = Some(label.into());
        });
        return;
    }
    let (left, total, glyph, paused) = match (i, &st.timer, &st.alarm) {
        (Island::Timer, Some(t), _) => (t.left().as_secs_f32(), t.total, if t.focus { g::FOCUS } else { g::TIMER }, t.paused.is_some()),
        (Island::Alarm, _, Some(a)) => ((a.at - smooth_platform::util::local_now()).max(0) as f32, a.at - a.set, g::ALARM, false),
        _ => return,
    };
    if ring {
        f.put(28.0, 28.0, |ui, r| {
            ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / total.max(1) as f32, c.accent, c.track);
            ui.p.icon(glyph, r, 11.0, c.dim);
        });
        f.gap(8.0);
    }
    f.sized(&countdown(left.ceil() as i64), &countdown(total), 15.0, 600, if paused { c.dim } else { c.text });
    if !button {
        return;
    }
    f.gap(4.0);
    f.put(28.0, 28.0, |ui, r| {
        let (glyph, label, act) = match i {
            Island::Alarm => (g::CLOSE, tr("Turn off the alarm"), Act::AlarmStop),
            _ if paused => (g::PLAY, tr("Resume"), Act::TimerPause),
            _ => (g::PAUSE, tr("Pause"), Act::TimerPause),
        };
        ui.icon_button(r.center(28.0, 28.0), glyph, label, act).tip = Some(label.into());
    });
}
/// What the pill says, with its text `more` longer than it has to be, or that much shorter.
fn says(f: &mut Flow, st: &State, what: &Pill, more: f32, slim: f32, tight: u8) {
    let c = f.c;
    let flex = |w: f32, least: f32| (w + more).max(least.min(w));
    // Names of other things may take more than a song: there is no running along for them.
    let most = (210.0 - slim).max(60.0);
    match *what {
        Pill::Idle if let Some(l) = latest(st) => {
            // The neighbours have already taken their share in pill_room. Give all
            // remaining space to the label, including the amount left by a hidden bell.
            let inset = super::air(12.).min(14.);
            f.x += inset;
            match &l {
                Latest::Note(n) => f.add(26., |ui, r| ui.sender(n, r.center(26., 26.))),
                Latest::Copied(_) => f.icon(g::PASTE, 16., c.accent),
            }
            f.gap(6.);
            f.add((40. + more).max(40.), |ui, r| {
                let (title, body) = match l {
                    Latest::Note(n) => (n.title.clone(), n.body.replace('\n', " · ")),
                    Latest::Copied(i) => {
                        let line = unread(st, i.line());
                        copy_lines(&line, |s, primary| {
                            let (size, weight) = if primary { (13., 600) } else { (11.5, 400) };
                            ui.p.measure(s, size, weight) + 2. <= r.w
                        })
                    }
                };
                if body.is_empty() {
                    return ui.text(&title, r, 13., 600, c.text);
                }
                let y = r.cy() - 17.;
                ui.text(&title, rect(r.x, y, r.w, 18.), 13., 600, c.text);
                ui.text(&body, rect(r.x, y + 17., r.w, 17.), 11.5, 400, c.dim);
            });
            f.x += inset;
            missed(f, st, tight);
        }
        Pill::Idle => {
            // With hardly any room the words come before the dot.
            if tight > 5 {
                f.gap(12.0);
            } else {
                f.gap(16.0);
                f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
                f.gap(8.0);
            }
            let (whole, short) = (greeting(st), hello(st));
            let wide = |s: &str| f.sh.measure(s, 13.5, 600, None).0.ceil() + 1.0;
            let (w, least) = (wide(&whole), wide(short));
            // Without the name, before any of it is cut short.
            f.add(flex(w, if tight > 5 { 0.0 } else { least }), |ui, r| {
                // It is never left without a word.
                ui.text(if r.w < w { short } else { &whole }, r, 13.5, 600, c.text);
            });
            f.gap(if tight > 5 || !st.missed.is_empty() && !st.bell_aside() && tight <= 3 { 12.0 } else { 20.0 });
            missed(f, st, tight);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(12.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(8.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you", ["agent czeka na Ciebie", "agenci czekają na Ciebie", "agentów czeka na Ciebie"]),
                _ => plural(n, "agent at work", "agents at work", ["agent pracuje", "agenci pracują", "agentów pracuje"]),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(flex(w.clamp(60.0, most), 40.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, LINE1, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, LINE2, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(16.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            // Short, as on an iPhone: the cover, a little of the name, and the sound only while there is some.
            f.gap(8.0);
            if tight < 5 {
                f.add(28.0, |ui, r| match &st.cover {
                    // A cover is a picture with room around it; a logo has none and looks bigger, so it is drawn smaller.
                    Some(k) if !logo_like(&k.0) => ui.p.image(&k.1, r.center(28.0, 28.0), 8.0, 1.0),
                    Some(k) => ui.p.image(&k.1, r.center(20.0, 20.0), 0.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r.center(24.0, 24.0)),
                });
                f.gap(8.0);
            }
            f.add(flex(song(f.sh, st, &t.title, &t.artist, slim), if tight < 2 { SONG } else { 0.0 }), |ui, mut r| {
                if r.w < SOUND {
                    return;
                }
                // The waves cover the end of the name: the island is as long with them as without.
                if t.playing {
                    ui.out.wave = Some((rect(r.right() - 24.0, r.cy() - 10.0, 24.0, 20.0), music_color(st)));
                    r.w -= SOUND;
                }
                // Too little for more than a letter or two.
                if r.w < 24.0 {
                    return;
                }
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, LINE1, r.w, 18.0), Some(rect(r.x, LINE2, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                // A long name runs along; without motion it fades out at the end, never with dots.
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text_fade(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.p.text_fade(&t.artist, a, Ui::style(11.5, 400, c.dim, Align::Left));
                }
            });
            f.gap(16.0);
            missed(f, st, tight);
        }
        Pill::Timer => {
            f.gap(12.0);
            for (n, i) in counted(st, tight).into_iter().enumerate() {
                if n > 0 {
                    f.line(0.18);
                    f.gap(8.0);
                }
                held(f, st, i, tight);
                f.gap(8.0);
            }
            missed(f, st, tight);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| ui.told_by(n, r, 34.0));
            f.gap(12.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, (330.0 - slim).max(150.0)).ceil() + 2.0;
            f.add(flex(w, 150.0), |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 12.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 32.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            for a in answers(st) {
                let w = answer_width(f.sh, &a);
                f.add(w + 2.0, |ui, r| answer(ui, r.center(w, r.h), a));
            }
            if !agreed(st) {
                f.add(30.0, |ui, r| {
                    ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                });
            }
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(12.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(flex(w, if tight > 5 { 0.0 } else { 40.0 }), |ui, r| {
                if r.w < 40.0 {
                    return;
                }
                ui.text(title, rect(r.x, LINE1, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, LINE2, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(16.0);
            if tight < 6 {
                f.icon(g::KEY, 14.0, c.dim);
                f.gap(8.0);
            }
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            if tight > 5 && !k.copied {
                return f.gap(16.0);
            }
            f.gap(8.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(16.0);
        }
        Pill::Layout => {
            let Some(l) = &st.layout else { return };
            f.gap(16.0);
            f.x += more.max(0.0) / 2.0;
            f.icon(g::KEYBOARD, 16.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&l.name, 13.5, 600, None).0.ceil() + 1.0;
            f.add((w + more.min(0.0)).max(w.min(30.0)), |ui, r| ui.text(&l.name, r, 13.5, 600, c.text));
            f.x += more.max(0.0) / 2.0;
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(flex(130.0, 30.0), |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            if tight < 6 {
                f.gap(12.0);
                f.sized(&percent(v), "100%", 13.0, 600, c.text);
            }
            f.gap(16.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let min = (e.start - st.now + 59) / 60;
            f.gap(16.0);
            if tight < 6 {
                f.icon(g::CALENDAR, 15.0, c.accent);
                f.gap(8.0);
            }
            let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(most).ceil() + 1.0;
            f.add(flex(w, 30.0), |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
            f.gap(8.0);
            let when = match min {
                1.. if tight > 0 => format!("{min} {}", unit("min")),
                1.. => format!("{} {min} {}", tr("in"), unit("min")),
                _ => tr("now").to_string(),
            };
            f.text(&when, 12.5, 400, c.dim);
            f.gap(16.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(24.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 8.0).min(48.0), 8.0, 16.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn copied_path_keeps_the_leaf_and_extension() {
        let fits = |s: &str, _: bool| s.chars().count() <= 16;
        let pair = super::copy_lines(r#""C:\Users\Demo\Design\Макеты\Настройки.toml""#, fits);
        assert_eq!(pair, ("Настройки.toml".into(), r"C:\…\Макеты".into()));
        let pair = super::copy_lines(r"\\server\share\Очень длинное имя проекта.fig", fits);
        assert!(pair.0.ends_with("…\u{2009}.fig") && fits(&pair.0, true));
        assert_eq!(super::copy_lines(r"C:\test.txt", fits).1, r"C:\");
    }

    #[test]
    fn long_clipboard_text_uses_both_lines() {
        let text = "Заметка для следующей встречи";
        let (a, b) = super::copy_lines(text, |s, _| s.chars().count() <= 14);
        assert_eq!(a, "Заметка для");
        assert_eq!(b, "следующей встречи");
        let (a, b) = super::copy_lines("https://site.org/folder/index.html", |_, _| true);
        assert!(a.starts_with("https://"));
        assert!(!b.starts_with("https://"));
        let (a, b) = super::copy_lines("12345", |s, _| s.len() <= 5);
        assert_eq!((a, b), ("12345".into(), String::new()));
    }
    #[test]
    fn country_is_added_only_for_conflicting_layouts_without_flags() {
        use smooth_platform::keyboard::Layout;
        let mut st = super::State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: 0, accent: None });
        let us = Layout { code: "eng".into(), short: "en".into(), country: "US".into(), ..Default::default() };
        let gb = Layout { country: "GB".into(), ..us.clone() };
        st.cfg.bar.layout_flag = false;
        st.cfg.bar.layout_letters = super::LayoutLetters::Three;
        st.layouts = vec![us.clone()];
        assert_eq!(super::layout_short(&st, &us), "ENG");
        st.layouts.push(gb.clone());
        assert_eq!(super::layout_short(&st, &us), "ENG US");
        assert_eq!(super::layout_short(&st, &gb), "ENG GB");
        st.cfg.bar.layout_flag = true;
        assert_eq!(super::layout_short(&st, &gb), "ENG");
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
