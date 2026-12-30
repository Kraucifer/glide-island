//! The date on the bar, opened: the month and what is planned for the chosen day, nothing else.
use crate::state::*;
use crate::ui::*;
use smooth_core::date::{clock, minutes, Date};
use smooth_core::i18n::{capital, day_month, long_date, month, tr, weekday_short};
use smooth_core::rect;

const W: f32 = 340.0;
/// Padding of the panel, with the room the user wants.
fn pad() -> f32 {
    super::air(16.0)
}
const CELL: f32 = 38.0;
const EVENT: f32 = 36.0;
const TODO: f32 = 32.0;
/// Rows on show before the list scrolls.
const ROWS: f32 = 170.0;

/// To-dos of a day. Today also gathers what was left undone before, so nothing is lost.
pub fn todos(st: &State, day: Date) -> Vec<usize> {
    let today = st.today();
    st.todos.iter().enumerate().filter(|(_, t)| t.day == day || day == today && t.day < today && !t.done).map(|(i, _)| i).collect()
}
fn busy(st: &State, d: Date) -> bool {
    !st.agenda(d).is_empty() || st.todos.iter().any(|t| t.day == d && !t.done)
}
fn list_height(st: &State) -> f32 {
    st.agenda(st.day).len() as f32 * EVENT + todos(st, st.day).len() as f32 * TODO
}
/// The weeks of the month on show: always six, so the panel keeps its size from month to month.
fn first(st: &State) -> Date {
    Date::new(st.day.y, st.day.m, 1).week_start(st.cfg.general.week_starts_monday)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let list = list_height(st).clamp(TODO, ROWS);
    let h = pad() + 32.0 + 8.0 + 20.0 + 6.0 * CELL + 8.0 + 1.0 + 12.0 + 20.0 + 8.0 + list + 8.0 + 38.0 + pad();
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let mut a = ui.p.area().inset(pad(), pad());

    let mut head = a.cut_top(32.0);
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::RIGHT, tr("Next month"), Act::Day(st.day.add_months(1)));
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::LEFT, tr("Previous month"), Act::Day(st.day.add_months(-1)));
    if st.day != today {
        let w = ui.p.measure(tr("Today"), 13.0, 600) + 24.0;
        ui.button(head.cut_right(w + 4.0).inset(2.0, 2.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let all = tr("Notes and reminders");
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::NOTE, all, Act::Planner(PlannerTab::Reminders)).tip = Some(all.into());
    ui.text(&format!("{} {}", month(st.day.m), st.day.y), head, 15.0, 600, c.text);
    a.cut_top(8.0);

    let start = first(st);
    for (i, r) in a.cut_top(20.0).columns(7, 0.0).into_iter().enumerate() {
        let d = start.add(i as i64);
        // The weekend a little quieter, as on a paper calendar.
        let col = if d.weekday() >= 5 { c.faint.mix(c.bad, 0.25) } else { c.faint };
        ui.center(weekday_short(d.weekday()).trim_end_matches('.'), r, 11.5, 500, col);
    }
    for week in 0..6 {
        for (i, r) in a.cut_top(CELL).columns(7, 0.0).into_iter().enumerate() {
            let d = start.add((week * 7 + i) as i64);
            let q = r.center(36.0, 34.0);
            let (on, now) = (d == st.day, d == today);
            if now {
                ui.p.fill(q, 11.0, c.accent);
            } else if on {
                ui.p.fill(q, 11.0, c.accent.alpha(0.22));
            }
            let col = match () {
                _ if now => c.on_accent,
                _ if d.m != st.day.m => c.faint,
                _ => c.text,
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 2.0, q.w, q.h - 4.0), 13.0, if on || now { 600 } else { 400 }, col);
            if busy(st, d) {
                ui.p.circle(q.cx(), q.bottom() - 6.0, 1.9, if now { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 11.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    a.cut_top(8.0);
    ui.p.fill(a.cut_top(1.0), 0.0, c.line);
    a.cut_top(12.0);
    let title = if st.day == today { format!("{}, {}", tr("Today"), day_month(st.day)) } else { capital(&long_date(st.day)) };
    ui.text(&title, a.cut_top(20.0), 12.5, 600, c.dim);
    a.cut_top(8.0);

    let field = a.cut_bottom(38.0);
    a.cut_bottom(8.0);
    let hint = format!("{} {}", tr("Add for"), day_month(st.day));
    ui.field(field, Field::Plan, &hint, Some(g::ADD), 13.0);
    if list_height(st) <= 0.0 {
        ui.text(tr("Nothing for this day"), a.inset(4.0, 0.0), 13.0, 400, c.dim);
    } else {
        ui.out.body = Some((a, list_height(st)));
    }
}

/// Events first, at their times, then the to-dos to tick off.
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let mut a = ui.p.area();
    for (start, end, title, place, own) in st.agenda(st.day) {
        let mut r = a.cut_top(EVENT).inset(0.0, 2.0);
        ui.p.fill(r, 10.0, c.card);
        let all_day = end - start >= 86400 || own.is_none() && minutes(start) == 0 && end > start && minutes(end) == 0;
        let past = if all_day { st.day < today } else { end.max(start) < st.now };
        let side = super::clear(8.0, 10.0, r.h);
        ui.p.fill(rect(r.x + side, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(side + 12.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(start), st.h24()) };
        ui.text(&when, r.cut_left(56.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(k));
        }
        let w = ui.p.measure(&title, 13.0, 400).min(r.w);
        ui.text(&title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(&place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    for i in todos(st, st.day) {
        let t = &st.todos[i];
        let mut r = a.cut_top(TODO);
        let s = ui.spot(rect(r.x, r.y + 1.0, r.w, TODO - 2.0), &t.text, 9.0, Act::TodoDone(i));
        s.role = Role::Toggle(t.done);
        r.cut_left(4.0);
        let b = r.cut_left(20.0).center(17.0, 17.0);
        if t.done {
            ui.p.fill(b, 5.5, c.accent);
            ui.p.icon(g::CHECK, b, 10.0, c.on_accent);
        } else {
            ui.p.stroke(b, 5.5, 1.5, c.faint);
        }
        r.cut_left(8.0);
        ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
        // Carried over from an earlier day: say from when.
        if t.day < st.day && !t.done {
            let since =
                format!("{} {}", t.day.d, smooth_core::i18n::month(t.day.m).to_lowercase().chars().take(if matches!(smooth_core::i18n::code(), "fr" | "uz") { 4 } else { 3 }).collect::<String>());
            let w = ui.p.measure(&since, 11.5, 400) + 8.0;
            ui.right(&since, r.cut_right(w), 11.5, 400, c.warn);
        }
        if let Some(at) = t.at {
            let at = st.clock(minutes(at));
            let w = ui.p.measure(&at, 12.0, 400) + 8.0;
            ui.right(&at, r.cut_right(w), 12.0, 400, c.dim);
        }
        ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
    }
}

/// Where a new line goes and what it becomes: with a time it is an event, without one a to-do,
/// on the day on show unless another is named.
pub fn day_for(shown: Date, today: Date, named: Date) -> Date {
    if named == today {
        shown
    } else {
        named
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undone_things_follow_to_today() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        let today = st.today();
        let todo = |text: &str, day, done| smooth_core::store::Todo { done, ..smooth_core::store::Todo::new(text, day) };
        st.todos = vec![todo("old", today.add(-2), false), todo("old done", today.add(-2), true), todo("now", today, false), todo("later", today.add(3), false)];
        assert_eq!(todos(&st, today), [0, 2]);
        assert_eq!(todos(&st, today.add(-2)), [0, 1]);
        assert_eq!(todos(&st, today.add(3)), [3]);
        assert!(busy(&st, today.add(3)) && !busy(&st, today.add(1)));
        assert_eq!(day_for(today.add(5), today, today), today.add(5));
        assert_eq!(day_for(today.add(5), today, today.add(1)), today.add(1));
    }
}
