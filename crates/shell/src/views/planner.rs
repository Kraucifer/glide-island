//! Notes and reminders: the pages on the left with the open one beside them, or what is to be done and when.
use super::home::ago;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Leaf, Look as Style, Shared};
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::BULLETS;
use smooth_core::i18n::{day_month, tr};
use smooth_core::marks::{moved, Look, Mark};
use smooth_core::store::{find_jots, BarNote, Every, Finish, Held, Jot, Then, Todo};
use smooth_core::{rect, Rect};

const W: f32 = 720.0;
const H: f32 = 480.0;
const TOP: f32 = 38.0;
const FIELD: f32 = 38.0;
const LIST: f32 = 220.0;
/// A note in the list.
const JOT: f32 = 58.0;
/// A reminder, and the name of a group of them.
const ROW: f32 = 42.0;
const HEAD: f32 = 32.0;
/// A step of a reminder, and a line in the column of lists.
const STEP: f32 = 34.0;
const SIDE: f32 = 32.0;
/// The size of the letters on a page.
pub const TEXT: f32 = 14.0;
/// A picture under a note, and how many there can be.
const THUMB: f32 = 62.0;
pub const PICTURES: usize = 12;

/// The colours a note can have on the bar.
pub const NOTE_COLORS: [Color; 7] = [rgb(0xF5C542), rgb(0x5AC8FA), rgb(0x63D471), rgb(0xFF8A5B), rgb(0xB18CFF), rgb(0xFF6B8B), rgb(0xA7ADB8)];
pub fn note_color(n: u8) -> Color {
    NOTE_COLORS[n as usize % NOTE_COLORS.len()]
}
/// The mark of a note on the bar: a small sheet in its colour.
pub fn note_mark(ui: &Ui, n: &BarNote, r: Rect) {
    ui.p.fill(r, r.h * 0.3, note_color(n.color));
    let glyph = if matches!(n.of, Held::List(_)) { g::BULLETS } else { g::NOTE };
    ui.p.icon(glyph, r, r.h * 0.6, Color::BLACK.alpha(0.72));
}

fn pad() -> f32 {
    super::air(16.0)
}
pub fn size(ctx: Ctx) -> (f32, f32) {
    (W.min(ctx.w - 24.0), H.min(ctx.h - 24.0))
}

/// The list on the left, and the box beside it.
fn halves(view: (f32, f32)) -> (Rect, Rect) {
    let mut a = rect(0.0, 0.0, view.0, view.1).inset(pad(), pad());
    a.cut_top(TOP + 12.0);
    let list = a.cut_left(LIST);
    a.cut_left(12.0);
    (list, a)
}
/// The open note.
pub fn open(st: &State) -> Option<&Jot> {
    st.jot.and_then(|id| st.jots.iter().find(|j| j.id == id))
}
/// Where the text of the open note is, in a panel of this size.
pub fn page(st: &State, view: (f32, f32)) -> Rect {
    let mut a = halves(view).1.inset(super::clear(16.0, 16.0, 200.0), 14.0);
    a.cut_bottom(34.0);
    if open(st).is_some_and(|j| !j.pictures.is_empty()) {
        a.cut_bottom(THUMB + 10.0);
    }
    a
}
/// The page as it is laid out, and what it says, with what is being put together at the caret.
pub fn leaf(st: &State, sh: &Shared, w: f32) -> (Leaf, String) {
    let empty = Default::default();
    let t = st.drafts.get(&Field::Jot).unwrap_or(&empty);
    let mut marks = open(st).map(|j| j.marks.clone()).unwrap_or_default();
    if let Some((from, to)) = t.composed_at() {
        moved(&mut marks, (from, 0, to - from));
    }
    let shown = t.shown();
    // The first line is the name of the note.
    let first = shown.chars().take_while(|c| *c != '\n').count();
    if first > 0 && !shown.starts_with(BULLETS) {
        marks.push(Mark { from: 0, to: first, look: Look::Title });
    }
    let looks: Vec<Style> = marks
        .iter()
        .map(|m| {
            let s = Style { from: m.from, to: m.to, ..Default::default() };
            match m.look {
                Look::Title => Style { size: Some(TEXT * 1.3), bold: true, ..s },
                Look::Bold => Style { bold: true, ..s },
                Look::Italic => Style { italic: true, ..s },
                Look::Underline => Style { underline: true, ..s },
                Look::Strike => Style { strike: true, ..s },
            }
        })
        .collect();
    // The boxes are drawn by hand, in the room of a letter of the same length.
    (sh.leaf(&shown.replace(['☐', '☑'], "\u{2003}"), TEXT, w, &looks), shown)
}
/// The boxes to tick: at which character, and whether it is ticked, with the end of the line.
fn ticks(text: &str) -> Vec<(usize, bool, usize)> {
    let mut at = 0;
    let mut v = vec![];
    for line in text.split('\n') {
        let n = line.chars().count();
        if line.starts_with(['☐', '☑']) {
            v.push((at, line.starts_with('☑'), at + n));
        }
        at += n + 1;
    }
    v
}
/// How far the open note can be scrolled down.
pub fn far(st: &State, sh: &Shared, view: (f32, f32)) -> f32 {
    let r = page(st, view);
    // One line more, for a break at the end.
    (leaf(st, sh, r.w).0.height() + TEXT * 1.4 - r.h).max(0.0)
}
/// The notes in the list, those with what is looked for in them.
pub fn jots(st: &State) -> Vec<u64> {
    find_jots(&st.jots, st.draft(Field::Jots), st.jots_in.as_deref())
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let all = ui.p.area();
    let mut top = all.inset(pad(), pad()).cut_top(TOP);
    let tabs: Vec<_> = [(PlannerTab::Notes, tr("Notes")), (PlannerTab::Reminders, tr("Reminders"))].map(|(t, name)| (name.to_string(), st.planner == t, Act::Planner(t))).into();
    let w: f32 = tabs.iter().map(|t| ui.p.measure(&t.0, 12.5, 600) + 32.0).fold(LIST / 2.0, f32::max) * 2.0;
    ui.segments(top.cut_left(w), &tabs);
    match st.planner {
        PlannerTab::Notes => {
            ui.icon_button(top.cut_right(TOP), g::ADD, tr("New note"), Act::JotNew).tip = Some(tr("New note").into());
            notes(ui, (all.w, all.h));
        }
        PlannerTab::Reminders => reminders(ui, (all.w, all.h)),
    }
}

/// A small button of the foot of a page, lit while what it does is on.
fn tool(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: bool, act: Act) {
    ui.p.icon(glyph, r, 15.0, if on { ui.c.accent } else { ui.c.dim });
    ui.spot(r, label, r.h / 2.0, act).tip = Some(label.into());
}

fn notes(ui: &mut Ui, view: (f32, f32)) {
    let (st, c) = (ui.st, ui.c);
    let (mut list, right) = halves(view);
    ui.field(list.cut_top(FIELD), Field::Jots, tr("Search"), Some(g::SEARCH), 13.0);
    list.cut_top(4.0);
    let mut r = list.cut_top(SIDE);
    if let Some(n) = st.naming.as_ref().filter(|n| !n.list) {
        let (glyph, hint) = if n.isle.is_some() { (g::RENAME, tr("Name on the bar")) } else { (g::FOLDER, tr("Name of the folder")) };
        ui.field(r, Field::Shelf, hint, Some(glyph), 13.0);
    } else {
        let name = st.jots_in.as_deref().unwrap_or(tr("All notes"));
        let s = ui.spot(r, name, 12.0, Act::Open(What::Menu(Menu::Folders)));
        s.tip = Some(tr("Folders").into());
        r.cut_left(14.0);
        ui.p.icon(g::FOLDER, r.cut_left(18.0), 14.0, if st.jots_in.is_some() { c.accent } else { c.dim });
        r.cut_left(8.0);
        ui.p.icon(g::DOWN, r.cut_right(34.0), 9.0, c.faint);
        ui.text(name, r, 12.5, 600, c.dim);
    }
    list.cut_top(4.0);
    if st.jot_gone.is_some() || st.picture_gone.is_some() {
        ui.button(list.cut_bottom(32.0), Some(g::UNDO), tr("Bring back"), Kind::Quiet, Act::JotBack);
        list.cut_bottom(8.0);
    }
    let shown = jots(st);
    if shown.is_empty() {
        let looking = !st.draft(Field::Jots).trim().is_empty();
        ui.empty(list, if looking { g::SEARCH } else { g::NOTE }, if looking { tr("Nothing found") } else { tr("No notes yet") }, "");
    } else {
        ui.out.body = Some((list, shown.len() as f32 * JOT));
    }

    ui.card(right);
    let mut foot = right.inset(super::clear(16.0, 16.0, 200.0), 8.0).cut_bottom(28.0);
    let jot = open(st);
    if let Some(j) = jot {
        tool(ui, foot.cut_right(28.0), g::DELETE, tr("Delete the note"), false, Act::JotDelete(j.id));
        tool(ui, foot.cut_right(28.0), if j.pinned { g::UNPIN } else { g::PIN }, if j.pinned { tr("Unpin") } else { tr("Pin on top") }, j.pinned, Act::JotPin(j.id));
        let held = Held::Note(j.id);
        let on = st.held_on(&held).is_some();
        tool(ui, foot.cut_right(28.0), g::TASKBAR, if on { tr("Unpin from the bar") } else { tr("Pin to the bar") }, on, Act::NoteOnBar(held));
        let folder = if j.folder.is_empty() { tr("Move to a folder").to_string() } else { format!("{}: {}", tr("Folder"), j.folder) };
        tool(ui, foot.cut_right(28.0), g::FOLDER, &folder, !j.folder.is_empty(), Act::Open(What::Menu(Menu::JotFolder(j.id))));
        foot.cut_right(10.0);
    }
    if jot.is_none_or(|j| j.pictures.len() < PICTURES) {
        tool(ui, foot.cut_right(28.0), g::PICTURE, tr("Add a picture"), false, Act::JotPicture);
    }
    tool(ui, foot.cut_right(28.0), g::TEXT, tr("Look of the text"), false, Act::Open(What::Menu(Menu::JotLook)));
    tool(ui, foot.cut_right(28.0), g::BULLETS, tr("List"), false, Act::JotList('•'));
    tool(ui, foot.cut_right(28.0), g::CHECKS, tr("Checklist"), false, Act::JotList('☐'));
    if let Some(j) = jot {
        ui.text(&ago(st, j.at), foot, 11.5, 400, c.faint);
    }
    let area = page(st, view);
    sheet(ui, area);
    if let Some(j) = jot {
        pictures(ui, j, rect(area.x, area.bottom() + 10.0, area.w, THUMB));
    }
}

fn pictures(ui: &mut Ui, j: &Jot, a: Rect) {
    let c = ui.c;
    let w = ((a.w + 8.0) / j.pictures.len().max(1) as f32 - 8.0).min(THUMB);
    for (i, p) in j.pictures.iter().enumerate() {
        let r = rect(a.x + i as f32 * (w + 8.0), a.y, w, a.h);
        match ui.st.icon(&format!("preview:{p}")) {
            Some(b) => ui.p.image(&b, r, 10.0, 1.0),
            None => ui.p.fill(r, 10.0, c.track),
        }
        ui.p.stroke(r, 10.0, 1.0, c.line);
        ui.spot(r, tr("Open the picture"), 10.0, Act::Url(p.clone())).tip = Some(tr("Open the picture").into());
        let x = rect(r.right() - 20.0, r.y + 2.0, 18.0, 18.0);
        ui.p.fill(x, 9.0, Color::BLACK.alpha(0.55));
        ui.p.icon(g::CLOSE, x, 8.0, Color::WHITE);
        ui.spot(x, tr("Remove the picture"), 9.0, Act::JotPictureDelete(j.id, p.clone())).tip = Some(tr("Remove the picture").into());
    }
}

/// The page to write on.
fn sheet(ui: &mut Ui, a: Rect) {
    let (st, c, down) = (ui.st, ui.c, ui.st.jot_down);
    let empty = Default::default();
    let t = st.drafts.get(&Field::Jot).unwrap_or(&empty);
    let on = st.field == Some(Field::Jot);
    let s = ui.spot(a.inset(-8.0, -6.0), tr("Write something down…"), 0.0, Act::Field(Field::Jot));
    s.role = Role::Field;
    s.glow = None;
    let (leaf, shown) = leaf(st, ui.p.shared(), a.w);
    let h = leaf.height();
    ui.out.edits.push((Field::Jot, rect(a.x, a.y - down, a.w, h.max(a.h)), TEXT));
    let ticks = ticks(&shown);
    ui.p.clip(rect(a.x - 1.0, a.y, a.w + 3.0, a.h));
    if shown.is_empty() {
        ui.p.text(tr("Write something down…"), a, TextStyle { size: TEXT, weight: 400, align: Align::Left, color: c.faint, wrap: true });
    }
    let (from, to) = t.selection();
    if on && from != to {
        for b in leaf.boxes((from, to)) {
            // A break that is chosen has no width of its own.
            ui.p.fill(rect(a.x + b.x, a.y + b.y - down, b.w.max(4.0), b.h), 3.0, c.accent.alpha(0.35));
        }
    }
    let done: Vec<_> = ticks.iter().filter(|t| t.1).map(|t| (t.0, t.2)).collect();
    ui.p.leaf(&leaf, (a.x, a.y - down), c.text, &done, c.faint);
    let mut boxes = vec![];
    for (at, ticked, _) in &ticks {
        let (x, y, h) = leaf.spot(*at);
        let b = rect(a.x + x, a.y + y - down + (h - 15.0) / 2.0, 15.0, 15.0);
        ring(ui, b, *ticked);
        if b.y > a.y - 4.0 && b.bottom() < a.bottom() + 4.0 {
            boxes.push((*at, *ticked, b));
        }
    }
    if let Some(range) = t.composed_at().filter(|_| on) {
        for b in leaf.boxes(range) {
            ui.p.fill(rect(a.x + b.x, a.y + b.bottom() - down - 1.5, b.w, 1.5), 0.75, c.accent);
        }
    }
    ui.p.unclip();
    for (at, ticked, b) in boxes {
        ui.spot(b.inset(-2.0, -2.0), tr("Checklist"), 9.5, Act::JotCheck(at)).role = Role::Toggle(ticked);
    }
    if h > a.h {
        let far = h + TEXT * 1.4 - a.h;
        let bar = (a.h * a.h / (a.h + far)).max(24.0);
        ui.p.fill(rect(a.right() + 6.0, a.y + (a.h - bar) * (down / far).min(1.0), 3.0, bar), 1.5, c.faint);
    }
    if on {
        let (x, y, h) = leaf.spot(t.shown_caret());
        let r = rect(a.x + x, a.y + y - down, 1.6, h);
        // Scrolled out of sight there is none.
        ui.out.caret = (r.y > a.y - 2.0 && r.bottom() < a.bottom() + 2.0).then_some(r);
    }
}
/// The circle that says whether something is done.
fn ring(ui: &Ui, b: Rect, done: bool) {
    if done {
        ui.p.fill(b, b.h / 2.0, ui.c.accent);
        ui.p.icon(g::CHECK, b, b.h * 0.55, ui.c.on_accent);
    } else {
        ui.p.stroke(b.inset(0.75, 0.75), b.h / 2.0, 1.5, ui.c.faint);
    }
}

/// What a reminder stands under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Overdue,
    Today,
    Tomorrow,
    Later,
    Done,
}
fn group(t: &Todo, now: i64) -> Group {
    let today = Date::of(now);
    match t.day.days() - today.days() {
        _ if t.done => Group::Done,
        d if d < 0 || t.at.is_some_and(|a| a < now - 60) => Group::Overdue,
        0 => Group::Today,
        1 => Group::Tomorrow,
        _ => Group::Later,
    }
}
fn group_name(g: Group) -> &'static str {
    match g {
        Group::Overdue => tr("Overdue"),
        Group::Today => tr("Today"),
        Group::Tomorrow => tr("Tomorrow"),
        Group::Later => tr("Later"),
        Group::Done => tr("Done"),
    }
}
/// Whether a reminder belongs to what is shown. Those done on earlier days are only among the done ones.
pub fn belongs(v: &Todos, t: &Todo, today: Date) -> bool {
    let fresh = !t.done || t.day.days() >= today.days();
    match v {
        Todos::All => fresh,
        Todos::Today => fresh && t.day.days() <= today.days(),
        Todos::Scheduled => !t.done && (t.at.is_some() || t.day.days() > today.days()),
        Todos::Flagged => !t.done && t.flag,
        Todos::Done => t.done,
        Todos::List(l) => fresh && t.list == *l,
        Todos::Tag(g) => fresh && t.tags().any(|x| x.to_lowercase() == *g),
    }
}
/// The reminders by their groups, and in each by their time; those of a day without a time come last.
fn sorted(st: &State) -> Vec<(Group, usize)> {
    let today = Date::of(st.now);
    let mut v: Vec<_> = st.todos.iter().enumerate().filter(|(_, t)| belongs(&st.todos_in, t, today)).map(|(i, t)| (group(t, st.now), i)).collect();
    v.sort_by_key(|(g, i)| (*g, st.todos[*i].day.days(), st.todos[*i].at.unwrap_or(i64::MAX), *i));
    v
}
fn height(all: &[(Group, usize)]) -> f32 {
    let mut heads: Vec<_> = all.iter().map(|x| x.0).collect();
    heads.dedup();
    all.len() as f32 * ROW + heads.len() as f32 * HEAD
}

/// A line of the column on the left.
enum Line {
    Show(char, String, Todos),
    Head(&'static str, bool),
    Name,
}
fn side(st: &State) -> Vec<Line> {
    let mut v: Vec<Line> = [
        (g::CLOCK, tr("Today"), Todos::Today),
        (g::CALENDAR, tr("Scheduled"), Todos::Scheduled),
        (g::BELL, tr("All"), Todos::All),
        (g::FLAG, tr("Flagged"), Todos::Flagged),
        (g::CHECK, tr("Done"), Todos::Done),
    ]
    .map(|(gl, n, t)| Line::Show(gl, n.into(), t))
    .into();
    v.push(Line::Head(tr("Lists"), true));
    let naming = st.naming.as_ref().filter(|n| n.list);
    for l in st.lists() {
        v.push(if naming.is_some_and(|n| n.was.as_ref() == Some(&l)) { Line::Name } else { Line::Show(g::BULLETS, l.clone(), Todos::List(l)) });
    }
    if naming.is_some_and(|n| n.was.is_none()) {
        v.push(Line::Name);
    }
    let mut tags: Vec<String> = st.todos.iter().filter(|t| !t.done).flat_map(|t| t.tags().map(str::to_lowercase).collect::<Vec<_>>()).collect();
    tags.sort();
    tags.dedup();
    if !tags.is_empty() {
        v.push(Line::Head(tr("Tags"), false));
        v.extend(tags.into_iter().map(|t| Line::Show(g::TAG, t.clone(), Todos::Tag(t))));
    }
    v
}
/// How far the column on the left can be scrolled.
pub fn side_far(st: &State, view: (f32, f32)) -> f32 {
    (side(st).len() as f32 * SIDE - halves(view).0.h).max(0.0)
}

fn column(ui: &mut Ui, a: Rect, far: f32) {
    let (st, c) = (ui.st, ui.c);
    let today = Date::of(st.now);
    let mut y = a.y - st.side_down.min(far);
    ui.p.clip(a);
    let mut late = vec![];
    for l in side(st) {
        let r = rect(a.x, y, a.w, SIDE);
        y += SIDE;
        if r.bottom() <= a.y + 1.0 || r.y >= a.bottom() - 1.0 {
            continue;
        }
        // Only what can be seen can be clicked.
        let seen = rect(r.x, r.y.max(a.y), r.w, r.bottom().min(a.bottom()) - r.y.max(a.y)).inset(0.0, 1.0);
        let mut q = r.inset(14.0, 0.0);
        match l {
            Line::Head(name, more) => {
                q.cut_top(6.0);
                if more {
                    let b = rect(r.right() - 34.0, r.y + 5.0, 26.0, 26.0);
                    ui.p.icon(g::ADD, b, 11.0, c.dim);
                    if b.bottom() < a.bottom() + 4.0 && b.y > a.y - 4.0 {
                        ui.spot(b, tr("New list"), 13.0, Act::ShelfName(true, None)).tip = Some(tr("New list").into());
                    }
                }
                ui.text(name, q, 11.5, 600, c.faint);
            }
            Line::Name => late.push(r),
            Line::Show(glyph, name, t) => {
                let on = st.todos_in == t;
                if on {
                    ui.p.fill(r.inset(0.0, 1.0), 11.0, c.accent.alpha(0.24));
                }
                let n = st.todos.iter().filter(|x| (!x.done || t == Todos::Done) && belongs(&t, x, today)).count();
                let s = ui.spot(seen, &name, 11.0, Act::TodosIn(t.clone()));
                s.role = Role::Radio(on);
                s.detail = n.to_string();
                if let Todos::List(l) = &t {
                    s.alt = Act::Open(What::Menu(Menu::Shelf(true, l.clone())));
                }
                ui.p.icon(glyph, q.cut_left(16.0), 13.0, if on { c.accent } else { c.dim });
                q.cut_left(10.0);
                if n > 0 {
                    let n = n.to_string();
                    let w = ui.p.measure(&n, 12.0, 400).ceil() + 2.0;
                    ui.right(&n, q.cut_right(w), 12.0, 400, c.faint);
                    q.cut_right(6.0);
                }
                ui.text(&name, q, 13.0, if on { 600 } else { 400 }, c.text);
            }
        }
    }
    ui.p.unclip();
    for r in late {
        ui.field(r.inset(0.0, 1.0), Field::Shelf, tr("Name of the list"), Some(g::BULLETS), 13.0);
    }
}

fn reminders(ui: &mut Ui, view: (f32, f32)) {
    let st = ui.st;
    let (left, mut a) = halves(view);
    column(ui, left, side_far(st, view));
    if let Some(i) = st.todo.filter(|i| *i < st.todos.len()) {
        return details(ui, a, i);
    }
    ui.field(a.cut_top(FIELD), Field::Remind, tr("Call the bank tomorrow 15:00"), Some(g::ADD), 14.0);
    a.cut_top(8.0);
    let v = sorted(st);
    if v.is_empty() {
        return ui.empty(a, g::BELL, tr("Nothing planned"), tr("With a time you will be reminded, without one it is just a list"));
    }
    ui.out.body = Some((a, height(&v)));
}

pub fn every_name(e: Every) -> &'static str {
    match e {
        Every::Never => tr("Does not repeat"),
        Every::Day => tr("Every day"),
        Every::Workday => tr("On workdays"),
        Every::Week => tr("Every week"),
        Every::Month => tr("Every month"),
        Every::Year => tr("Every year"),
    }
}
/// When a reminder comes, in words.
fn when(st: &State, t: &Todo) -> String {
    let day = match t.day.days() - Date::of(st.now).days() {
        0 => tr("Today").to_string(),
        1 => tr("Tomorrow").to_string(),
        _ => day_month(t.day),
    };
    match t.at {
        Some(a) => format!("{day}, {}", st.clock(minutes(a))),
        None => day,
    }
}

/// A button with a choice behind it, which says what is chosen.
fn chip(ui: &mut Ui, r: Rect, glyph: char, text: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, c.well);
    ui.spot(r, text, 12.0, act);
    let mut q = r.inset(14.0, 0.0);
    ui.p.icon(glyph, q.cut_left(18.0), 14.0, if on { c.accent } else { c.dim });
    q.cut_left(8.0);
    ui.p.icon(g::DOWN, q.cut_right(12.0), 9.0, c.faint);
    q.cut_right(6.0);
    ui.text(text, q, 13.0, 400, if on { c.text } else { c.dim });
}

/// Everything about one reminder.
fn details(ui: &mut Ui, mut a: Rect, i: usize) {
    let (st, c) = (ui.st, ui.c);
    let t = &st.todos[i];
    let mut top = a.cut_top(FIELD);
    ui.icon_button(top.cut_left(32.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::TodoOpen(None)).tip = Some(tr("Back").into());
    top.cut_left(6.0);
    let b = top.cut_right(32.0).center(30.0, 30.0);
    ui.icon_button(b, g::DELETE, tr("Delete"), Act::TodoDelete(i)).tip = Some(tr("Delete").into());
    let b = top.cut_right(32.0).center(30.0, 30.0);
    ui.p.icon(g::FLAG, b, 15.0, if t.flag { c.warn } else { c.dim });
    let s = ui.spot(b, tr("Flag"), 15.0, Act::TodoFlag(i));
    (s.role, s.tip) = (Role::Toggle(t.flag), Some(tr("Flag").into()));
    top.cut_right(6.0);
    ui.field(top, Field::TodoText, tr("What to remind of"), None, 14.0);
    a.cut_top(8.0);
    for line in 0..2 {
        let mut r = a.cut_top(36.0);
        a.cut_top(8.0);
        let left = r.cut_left((r.w - 8.0) / 2.0);
        r.cut_left(8.0);
        if line == 0 {
            // A time is typed, or picked from the usual ones.
            ui.field(left, Field::TodoWhen, &when(st, t), Some(g::CLOCK), 13.0);
            let b = rect(left.right() - 34.0, left.y, 30.0, left.h).center(28.0, 28.0);
            ui.p.icon(g::DOWN, b, 9.0, c.faint);
            ui.spot(b, tr("When"), 14.0, Act::Open(What::Menu(Menu::TodoWhen(i)))).tip = Some(tr("When").into());
            chip(ui, r, g::REPEAT, every_name(t.every), t.every != Every::Never, Act::Open(What::Menu(Menu::TodoEvery(i))));
        } else {
            let name = if t.list.is_empty() { tr("No list") } else { &t.list };
            chip(ui, left, g::BULLETS, name, !t.list.is_empty(), Act::Open(What::Menu(Menu::TodoList(i))));
            let plan = t.finish.then != Then::Tell;
            chip(ui, r, finish_glyph(&t.finish), &finish_name(st, &t.finish), plan, Act::Open(What::Menu(Menu::Finish(For::Todo(i)))));
        }
    }
    a.cut_top(4.0);
    ui.field(a.cut_top(36.0), Field::Step, tr("Add a step"), Some(g::ADD), 13.0);
    a.cut_top(6.0);
    if !t.steps.is_empty() {
        ui.out.body = Some((a, t.steps.len() as f32 * STEP));
    }
}

pub fn finish_glyph(f: &Finish) -> char {
    match f.then {
        Then::Tell => g::BELL,
        Then::Open => g::WINDOW,
        Then::Restart => g::RESTART,
        Then::ShutDown => g::POWER,
    }
}
pub fn finish_name(st: &State, f: &Finish) -> String {
    match f.then {
        Then::Tell => tr("Only notify").into(),
        Then::Open => format!("{}: {}", tr("Open"), st.app_name(&f.app)),
        Then::Restart => tr("Restart the PC").into(),
        Then::ShutDown => tr("Shut down the PC").into(),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    if st.planner == PlannerTab::Notes {
        for id in jots(st) {
            let Some(j) = st.jots.iter().find(|j| j.id == id) else { continue };
            let r = a.cut_top(JOT).inset(0.0, 2.0);
            let on = st.jot == Some(id);
            if on {
                ui.p.fill(r, 12.0, c.accent.alpha(0.24));
            }
            let (title, more) = j.lines();
            let title: String = if title.is_empty() { tr("Picture").into() } else { title.chars().take(80).collect() };
            let s = ui.spot(r, &title, 12.0, Act::Jot(id));
            s.role = Role::Radio(on);
            s.alt = Act::Open(What::Menu(Menu::JotFolder(id)));
            let r = r.inset(super::clear(12.0, 12.0, r.h), 0.0);
            let mut line = rect(r.x, r.y + 8.0, r.w, 19.0);
            if j.pinned {
                ui.p.icon(g::PIN, line.cut_right(14.0), 11.0, c.accent);
                line.cut_right(4.0);
            }
            ui.text(&title, line, 13.0, 600, c.text);
            let more = if more.is_empty() { ago(st, j.at) } else { more.chars().take(80).collect() };
            ui.text(&more, rect(r.x, r.y + 28.0, r.w, 17.0), 11.5, 400, c.dim);
        }
        return;
    }
    if let Some(i) = st.todo.filter(|i| *i < st.todos.len()) {
        for (k, s) in st.todos[i].steps.iter().enumerate() {
            let r = a.cut_top(STEP);
            ui.spot(r.inset(0.0, 1.0), &s.text, 11.0, Act::StepDone(i, k)).role = Role::Toggle(s.done);
            let mut r = r.inset(14.0, 0.0);
            ring(ui, r.cut_left(18.0).center(16.0, 16.0), s.done);
            r.cut_left(8.0);
            ui.icon_button(r.cut_right(26.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::StepDelete(i, k));
            ui.text(&s.text, r, 13.0, 400, if s.done { c.faint } else { c.text });
        }
        return;
    }
    let mut last = None;
    for (group, i) in sorted(st) {
        if last.replace(group) != Some(group) {
            let r = a.cut_top(HEAD);
            ui.text(group_name(group), rect(r.x + 8.0, r.y + 8.0, r.w - 8.0, r.h - 8.0), 12.0, 600, if group == Group::Overdue { c.warn } else { c.faint });
        }
        let t = &st.todos[i];
        let r = a.cut_top(ROW);
        ui.spot(r.inset(0.0, 1.0), &t.text, 12.0, Act::TodoOpen(Some(i)));
        let mut r = r.inset(super::clear(8.0, 12.0, ROW), 0.0);
        let b = r.cut_left(20.0).center(18.0, 18.0);
        ring(ui, b, t.done);
        // Easier to hit than it looks.
        ui.spot(b.inset(-5.0, -5.0), &format!("{}: {}", tr("Done"), t.text), 14.0, Act::TodoDone(i)).role = Role::Toggle(t.done);
        r.cut_left(12.0);
        ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
        let mut sign = |glyph, col| {
            ui.p.icon(glyph, r.cut_right(20.0), 12.0, col);
        };
        if t.flag {
            sign(g::FLAG, c.warn);
        }
        if t.finish.then != Then::Tell && !t.done {
            sign(finish_glyph(&t.finish), c.accent);
        }
        if t.every != Every::Never {
            sign(g::REPEAT, c.dim);
        }
        let clock = t.at.map(|a| st.clock(minutes(a)));
        let when = match (group, clock) {
            (Group::Today | Group::Tomorrow, clock) => clock.unwrap_or_default(),
            (_, Some(clock)) => format!("{}, {clock}", day_month(t.day)),
            _ => day_month(t.day),
        };
        r.cut_right(6.0);
        let w = ui.p.measure(&when, 12.0, 400).ceil() + 2.0;
        ui.right(&when, r.cut_right(w), 12.0, 400, if group == Group::Overdue { c.warn } else { c.dim });
        r.cut_right(10.0);
        if !t.steps.is_empty() {
            let n = format!("{}/{}", t.steps.iter().filter(|s| s.done).count(), t.steps.len());
            let w = ui.p.measure(&n, 12.0, 400).ceil() + 2.0;
            ui.right(&n, r.cut_right(w), 12.0, 400, c.faint);
            r.cut_right(8.0);
        }
        let words = t.words();
        let w = ui.p.measure(&words, 13.5, 400).ceil() + 2.0;
        ui.text(&words, rect(r.x, r.y, w.min(r.w), r.h), 13.5, 400, if t.done { c.faint } else { c.text });
        r.cut_left(w + 8.0);
        let tags = t.tags().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" ");
        if words != t.text && r.w > 24.0 {
            ui.text(&tags, r, 12.0, 400, c.accent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reminders_stand_in_the_order_they_come() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        let day = Date::new(2026, 12, 24);
        st.now = day.at(12 * 60);
        let done = Todo { done: true, ..Todo::new("done", day) };
        st.todos = vec![
            Todo::new("some time today", day),
            Todo::remind("tomorrow", day.add(1).at(60)),
            done,
            Todo::remind("soon", day.at(13 * 60)),
            Todo::remind("missed", day.at(9 * 60)),
            Todo::new("next week", day.add(7)),
            Todo::new("old", day.add(-3)),
        ];
        let v = sorted(&st);
        assert_eq!(v.iter().map(|x| st.todos[x.1].text.as_str()).collect::<Vec<_>>(), ["old", "missed", "soon", "some time today", "tomorrow", "next week", "done"]);
        assert_eq!(height(&v), 7.0 * ROW + 5.0 * HEAD);
    }
    #[test]
    fn the_page_lies_in_its_half() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        for view in [(W, H), (420.0, 300.0)] {
            let (list, right) = halves(view);
            let p = page(&st, view);
            st.jots = vec![Jot { id: 1, pictures: vec!["a.png".into()], ..Default::default() }];
            st.jot = Some(1);
            assert!(p.h - page(&st, view).h > THUMB);
            st.jot = None;
            assert!(list.right() < right.x && p.x > right.x && p.right() < right.right() && p.bottom() < right.bottom() - 28.0 && p.w > 60.0, "{view:?}: {p:?}");
        }
    }
    #[test]
    fn what_is_shown() {
        let today = Date::new(2026, 12, 24);
        let old = Todo { done: true, ..Todo::new("old", today.add(-3)) };
        let t = Todo { flag: true, list: "Home".into(), ..Todo::new("Paint #Wall", today.add(2)) };
        let on = |t: &Todo| -> Vec<bool> {
            [Todos::All, Todos::Today, Todos::Scheduled, Todos::Flagged, Todos::Done, Todos::List("Home".into()), Todos::Tag("wall".into())].iter().map(|v| belongs(v, t, today)).collect()
        };
        assert_eq!(on(&t), [true, false, true, true, false, true, true]);
        assert_eq!(on(&old), [false, false, false, false, true, false, false]);
    }
    #[test]
    fn boxes_on_a_page() {
        assert_eq!(ticks("List\n☐ a\n☑ bc\n• d"), [(5, false, 8), (9, true, 13)]);
    }
}
