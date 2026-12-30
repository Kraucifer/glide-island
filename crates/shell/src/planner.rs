//! Notes and reminders, and what a timer, an alarm or a reminder does when its time comes.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::{planner, topic};
use smooth_core::config::Island;
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::marks::{change, moved, toggle, Change, Look, Mark};
use smooth_core::store::{Alarm, BarNote, Every, Finish, Held, Jot, Then, Todo};
use smooth_platform::util;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONASTERISK, MB_ICONWARNING, MESSAGEBOX_STYLE};

/// How long there is to say no before the computer shuts down or restarts.
const LEAVING: Duration = Duration::from_secs(60);
/// So long after its end a countdown means nothing any more: the computer slept in between.
const MISSED: Duration = Duration::from_secs(5);
/// A reminder stays longer than other words of ours.
const REMIND: Duration = Duration::from_secs(30);
/// Typing without a break comes back in pieces of this length.
const PIECE: Duration = Duration::from_millis(1200);
const UNDO: usize = 200;
/// Put off by so much, in seconds.
const SNOOZE: i64 = 600;

/// A note as it was: its text, its looks, and until when it was so.
pub type Was = (String, Vec<Mark>, Instant);
/// The time that is meant, for a reminder now.
fn later(l: Later, now: i64) -> (Date, Option<i64>) {
    let today = Date::of(now);
    let at = match l {
        Later::Minutes(m) => now + m * 60,
        Later::Evening => today.at(19 * 60),
        Later::Tomorrow => today.add(1).at(9 * 60),
        Later::NextWeek => today.add(7).at(9 * 60),
        Later::Never => return (today, None),
    };
    (Date::of(at), Some(at))
}

pub fn beep(how: MESSAGEBOX_STYLE) {
    unsafe {
        let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(how);
    }
}

/// The island for a note or a list: the one it had, or the first that nothing is on. None is left when all are taken.
fn free_slot(st: &State, h: &Held) -> Option<usize> {
    let all = &st.shelves.on_bar;
    let had = all.iter().find(|n| n.of == *h).map(|n| n.slot);
    let mut slots = 0..Island::NOTES.len();
    let empty = |s: &usize| !all.iter().any(|n| n.slot == *s && st.has_held(&n.of));
    // One that was taken off the bar gives way when there is no other.
    had.or_else(|| slots.clone().find(empty)).or_else(|| slots.find(|s| !st.cfg.bar.order.contains(&Island::NOTES[*s])))
}

/// What a countdown has come to.
#[derive(Debug, PartialEq)]
enum Count {
    Left(u64),
    Now,
    Missed,
}
fn count(end: Instant, now: Instant) -> Count {
    match end.checked_duration_since(now) {
        Some(d) if !d.is_zero() => Count::Left(d.as_millis().div_ceil(1000) as u64),
        _ if now.duration_since(end) > MISSED => Count::Missed,
        _ => Count::Now,
    }
}

impl App {
    // When the time comes.

    /// Do what was asked for, so many seconds after the time it was asked for.
    pub fn finish(&mut self, f: &Finish, late: i64) {
        let s = match f.due(late) {
            Then::Tell => return,
            Then::Open => {
                // Automatic checks start nothing.
                if !self.run.hands_off {
                    let id = f.app.clone();
                    util::thread("launch", move || {
                        smooth_platform::apps::launch(&id, false);
                    });
                }
                return;
            }
            Then::Restart => Session::Restart,
            Then::ShutDown => Session::ShutDown,
        };
        if self.st.leaving.is_none() {
            self.st.leaving = Some((s, Instant::now() + LEAVING));
            beep(MB_ICONWARNING);
            self.count_down();
            crate::uia::announce(self, &self.st.toast.as_ref().map(|t| format!("{} {}", t.note.title, t.note.body)).unwrap_or_default());
        }
    }
    /// Another second of the time left to say no.
    pub fn count_down(&mut self) {
        let Some((s, end)) = self.st.leaving else { return };
        match count(end, Instant::now()) {
            Count::Left(left) => {
                let title = if s == Session::Restart { tr("Restart in {} s") } else { tr("Shutdown in {} s") };
                self.tell(&title.replace("{}", &left.to_string()), tr("Click to cancel"), To::Stay, Duration::from_secs(left + 2));
                self.later(Tick::Leave, 1000);
            }
            Count::Missed => drop(self.stay()),
            Count::Now => {
                self.stay();
                self.close(false);
                self.save();
                // A copy for trying things out never does it.
                if self.run.hands_off || self.run.trial {
                    return;
                }
                match s {
                    Session::Restart => util::session::restart(),
                    _ => util::session::shut_down(),
                }
            }
        }
    }
    /// Not to shut down after all; tells whether it was about to.
    pub fn stay(&mut self) -> bool {
        if self.st.leaving.take().is_none() {
            return false;
        }
        self.st.toast = None;
        self.dirty |= topic::NOTES;
        true
    }
    /// A program was picked among the files.
    pub fn finish_picked(&mut self, of: For, path: &str) {
        let (dial, todo) = std::mem::take(&mut self.picking);
        let mut to = of;
        match of {
            // The list may have changed in the meantime.
            For::Todo(i) if self.st.todos.get(i).map(|t| &t.text) != todo.as_ref() => match self.st.todos.iter().position(|t| Some(&t.text) == todo.as_ref()) {
                Some(i) => to = For::Todo(i),
                None => return,
            },
            // Back to the wheels as they were left.
            For::Timer if self.st.timer.is_none() && self.st.dial.is_none() => self.open_with(dial),
            For::Alarm if self.st.alarm.is_none() && self.st.dial.is_none() => self.open_with(dial),
            _ => {}
        }
        self.set_finish(to, Finish::open(path));
    }
    fn open_with(&mut self, dial: Option<Dial>) {
        if !self.seen(&What::Home) {
            self.open(What::Home, None, None);
        }
        self.st.dial = dial;
        self.dirty |= topic::VIEW;
    }
    pub fn set_finish(&mut self, of: For, f: Finish) {
        match of {
            For::Timer if self.st.timer.is_some() => self.st.timer.iter_mut().for_each(|t| t.finish = f.clone()),
            For::Alarm if self.st.alarm.is_some() => {
                self.st.alarm = self.st.alarm.take().map(|a| Alarm { finish: f, ..a });
                self.alarm_changed();
            }
            For::Timer | For::Alarm => self.st.finish = f,
            For::Todo(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.finish = f;
                }
                self.todos_changed();
            }
        }
        self.dirty |= topic::TIMER | topic::VIEW;
    }

    /// Tell about the reminders whose time has come.
    pub fn remind(&mut self) {
        // What rings or counts down keeps its place; they come a minute later.
        if self.st.ringing.is_some() || self.st.leaving.is_some() {
            return;
        }
        let now = util::local_now();
        let mut places = vec![];
        let mut due: Vec<Todo> = vec![];
        for (i, t) in self.st.todos.iter_mut().enumerate() {
            t.again(now);
            if t.due(now) {
                t.told = true;
                places.push(i);
                due.push(t.clone());
            }
        }
        let Some(first) = due.first() else { return };
        self.todos_changed();
        let mut when = self.st.clock(smooth_core::date::minutes(first.at.unwrap_or(now)));
        if due.len() > 1 {
            when += &format!(" · +{}", due.len() - 1);
        }
        beep(MB_ICONASTERISK);
        let words = first.words();
        self.tell(&words, &format!("{} · {when}", tr("Reminder")), To::Reminders(places), REMIND);
        crate::uia::announce(self, &words);
        for t in &due {
            self.finish(&t.finish, now - t.at.unwrap_or(now));
        }
    }
    pub fn add_reminder(&mut self, text: &str) -> bool {
        let now = util::local_now();
        let Some(mut t) = smooth_core::quickadd::todo(text, now) else { return false };
        // It belongs to what is being looked at.
        match &self.st.todos_in {
            Todos::List(l) => t.list = l.clone(),
            Todos::Flagged => t.flag = true,
            Todos::Tag(g) if !t.tags().any(|x| x.to_lowercase() == *g) => t.text += &format!(" #{g}"),
            _ => {}
        }
        if !planner::belongs(&self.st.todos_in, &t, Date::of(now)) {
            self.st.todos_in = Todos::All;
        }
        self.st.todos.push(t);
        self.todos_changed();
        self.dirty |= topic::VIEW;
        true
    }
    /// Change a reminder.
    pub fn todo(&mut self, i: usize, f: impl FnOnce(&mut Todo)) {
        if let Some(t) = self.st.todos.get_mut(i) {
            f(t);
            self.todos_changed();
            self.dirty |= topic::VIEW | topic::EDIT;
        }
    }
    pub fn open_todo(&mut self, i: Option<usize>) {
        // What was typed belongs to the one that was open.
        self.set_field(None);
        self.st.todo = i.filter(|i| *i < self.st.todos.len());
        let text = self.st.todo.map(|i| self.st.todos[i].text.clone()).unwrap_or_default();
        self.st.drafts.insert(Field::TodoText, TextBox::new(&text));
        for f in [Field::TodoWhen, Field::Step] {
            self.st.drafts.insert(f, TextBox::default());
        }
        self.set_field(self.home_field());
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    pub fn show_todos(&mut self, v: Todos) {
        self.open_todo(None);
        self.st.todos_in = v;
    }
    pub fn delete_todo(&mut self, i: usize) {
        if i >= self.st.todos.len() {
            return;
        }
        self.places_changed();
        self.st.todos.remove(i);
        self.todos_changed();
        self.dirty |= topic::VIEW;
    }
    /// Reminders are no longer where they were among all: what pointed at one lets go of it.
    pub fn places_changed(&mut self) {
        if self.st.todo.is_some() {
            self.open_todo(None);
        }
        if self.st.toast.as_ref().is_some_and(|t| matches!(t.to, To::Reminders(_))) {
            self.st.toast = None;
            self.dirty |= topic::NOTES;
        }
    }
    pub fn move_todo(&mut self, i: usize, l: Later) {
        let (day, at) = later(l, util::local_now());
        self.todo(i, |t| match at {
            // One that comes back is only put off for once.
            Some(at) if t.every != Every::Never && t.at.is_some() => t.put_off(at),
            _ => t.move_to(day, at),
        });
    }
    fn told(&mut self) -> Vec<usize> {
        let Some(To::Reminders(v)) = self.st.toast.as_ref().map(|t| t.to.clone()) else { return vec![] };
        self.st.toast = None;
        self.dirty |= topic::NOTES;
        v
    }
    pub fn told_done(&mut self) {
        let now = util::local_now();
        for i in self.told() {
            self.todo(i, |t| t.tick(now));
        }
    }
    /// Whatever rings or was told about comes again in ten minutes.
    pub fn snooze(&mut self) {
        let to = util::local_now() + SNOOZE;
        if self.hush() {
            // What it was to do in the end is done already.
            self.st.alarm = Some(Alarm { at: to, set: util::local_now(), ..Default::default() });
            return self.alarm_changed();
        }
        for i in self.told() {
            self.todo(i, |t| t.put_off(to));
        }
    }

    // Lists and folders.

    pub fn name_shelf(&mut self, list: bool, was: Option<String>) {
        self.set_field(None);
        self.st.drafts.insert(Field::Shelf, TextBox::new(was.as_deref().unwrap_or("")));
        self.st.naming = Some(Naming { list, was, isle: None });
        self.set_field(Some(Field::Shelf));
        self.dirty |= topic::VIEW;
    }
    pub fn shelf_named(&mut self, name: &str) {
        let Some(n) = self.st.naming.take() else { return };
        self.dirty |= topic::VIEW;
        let name: String = name.chars().take(40).collect();
        if let Some(slot) = n.isle.and_then(|i| i.note()) {
            // Without a name it goes by the usual one again.
            self.st.shelves.on_bar.iter_mut().filter(|b| b.slot == slot).for_each(|b| b.name = name.trim().into());
            return self.bar_notes_changed();
        }
        if name.is_empty() || n.was.as_ref() == Some(&name) {
            return;
        }
        let all = if n.list { &mut self.st.shelves.lists } else { &mut self.st.shelves.folders };
        match all.iter().position(|x| Some(x) == n.was.as_ref()) {
            Some(i) if !all.contains(&name) => all[i] = name.clone(),
            Some(i) => drop(all.remove(i)),
            None if !all.contains(&name) => all.push(name.clone()),
            None => {}
        }
        self.unsaved.shelves = true;
        match (n.list, n.was) {
            (true, Some(was)) => {
                self.st.shelves.on_bar.iter_mut().filter(|b| b.of == Held::List(was.clone())).for_each(|b| b.of = Held::List(name.clone()));
                self.st.todos.iter_mut().filter(|t| t.list == was).for_each(|t| t.list = name.clone());
                if self.st.todos_in == Todos::List(was) {
                    self.st.todos_in = Todos::List(name);
                }
                self.todos_changed();
            }
            (false, Some(was)) => {
                self.st.jots.iter_mut().filter(|j| j.folder == was).for_each(|j| j.folder = name.clone());
                if self.st.jots_in == Some(was) {
                    self.st.jots_in = Some(name);
                }
                self.jots_changed();
            }
            // A new one takes what is open, or is shown.
            (true, None) => match self.st.todo {
                Some(i) => self.todo(i, |t| t.list = name),
                None => self.st.todos_in = Todos::List(name),
            },
            (false, None) => match self.st.jot.filter(|_| self.st.jots_in.is_none()) {
                Some(id) => self.jot(id, |j| j.folder = name),
                None => self.st.jots_in = Some(name),
            },
        }
        self.after(Tick::Save, 500);
    }
    /// Only the name goes; what was in it stays.
    pub fn delete_shelf(&mut self, list: bool, name: &str) {
        if list {
            self.st.shelves.lists.retain(|l| l != name);
            self.st.todos.iter_mut().filter(|t| t.list == name).for_each(|t| t.list.clear());
            if self.st.todos_in == Todos::List(name.into()) {
                self.st.todos_in = Todos::All;
            }
            self.todos_changed();
        } else {
            self.st.shelves.folders.retain(|l| l != name);
            self.st.jots.iter_mut().filter(|j| j.folder == name).for_each(|j| j.folder.clear());
            if self.st.jots_in.as_deref() == Some(name) {
                self.st.jots_in = None;
            }
            self.jots_changed();
        }
        self.unsaved.shelves = true;
        self.dirty |= topic::VIEW;
        self.tidy_bar_notes();
    }

    // Notes on the bar.

    fn bar_notes_changed(&mut self) {
        self.unsaved.shelves = true;
        self.after(Tick::Save, 500);
        self.dirty = topic::ALL;
    }
    /// What was deleted for good leaves the bar, or a new note could take its place there.
    fn tidy_bar_notes(&mut self) {
        let gone = self.st.jot_gone.as_ref().map(|j| Held::Note(j.id));
        let dead: Vec<usize> = self.st.shelves.on_bar.iter().filter(|n| !self.st.has_held(&n.of) && Some(&n.of) != gone.as_ref()).map(|n| n.slot).collect();
        if dead.is_empty() {
            return;
        }
        self.st.shelves.on_bar.retain(|n| !dead.contains(&n.slot));
        self.set(move |c| c.bar.order.retain(|i| i.note().is_none_or(|n| !dead.contains(&n))));
        self.bar_notes_changed();
    }
    /// Give a note or a list an island, or take the one it has.
    pub fn note_on_bar(&mut self, h: Held) {
        if let Some(i) = self.st.held_on(&h) {
            return self.set(move |c| c.bar.order.retain(|x| *x != i));
        }
        let Some(slot) = free_slot(&self.st, &h) else { return };
        let all = &mut self.st.shelves.on_bar;
        if !all.iter().any(|n| n.slot == slot && n.of == h) {
            all.retain(|n| n.slot != slot);
            all.push(BarNote { slot, of: h, name: String::new(), color: (slot % planner::NOTE_COLORS.len()) as u8 });
        }
        self.bar_notes_changed();
        let i = Island::NOTES[slot];
        self.set(move |c| c.bar.order.push(i));
    }
    /// Open what an island of a note stands for, or put it away when it is what is open.
    pub fn open_bar_note(&mut self, i: Island, at: At) {
        let Some(of) = self.st.bar_note(i).map(|n| n.of.clone()) else { return };
        let there = self.seen(&What::Planner);
        let same = match &of {
            Held::Note(id) => self.st.planner == PlannerTab::Notes && self.st.jot == Some(*id),
            Held::List(l) => self.st.planner == PlannerTab::Reminders && self.st.todos_in == Todos::List(l.clone()),
        };
        if there && same {
            return self.act(Act::Toggle(What::Planner), at);
        }
        if there {
            self.set_field(None);
        }
        self.st.planner = if matches!(of, Held::Note(_)) { PlannerTab::Notes } else { PlannerTab::Reminders };
        if let Held::Note(id) = of {
            self.st.jot = Some(id);
        }
        if !there {
            self.open(What::Planner, Some(at.monitor), None);
        }
        match of {
            Held::Note(id) if there => self.open_jot(Some(id)),
            Held::Note(_) => {}
            Held::List(l) => self.show_todos(Todos::List(l)),
        }
    }
    pub fn color_bar_note(&mut self, i: Island, color: u8) {
        self.st.shelves.on_bar.iter_mut().filter(|n| Some(n.slot) == i.note()).for_each(|n| n.color = color);
        self.bar_notes_changed();
    }
    /// A list goes by its own name; a note gets one for the bar.
    pub fn name_bar_note(&mut self, i: Island, at: At) {
        let Some(n) = self.st.bar_note(i).cloned() else { return };
        let open = match &n.of {
            Held::Note(id) => self.st.planner == PlannerTab::Notes && self.st.jot == Some(*id),
            Held::List(_) => self.st.planner == PlannerTab::Reminders,
        };
        if !(self.seen(&What::Planner) && open) {
            self.open_bar_note(i, at);
        }
        if let Held::List(l) = n.of {
            return self.name_shelf(true, Some(l));
        }
        self.name_shelf(false, Some(self.st.isle_name(i)));
        if let Some(n) = &mut self.st.naming {
            n.isle = Some(i);
        }
    }

    // Notes.

    pub fn open_planner(&mut self) {
        self.st.now = util::local_now();
        self.forget_gone();
        (self.st.naming, self.st.todo) = (None, None);
        self.st.drafts.insert(Field::Jots, TextBox::default());
        let open = self.st.jot.filter(|id| self.st.jots.iter().any(|j| j.id == *id)).or_else(|| planner::jots(&self.st).first().copied());
        self.load_jot(open);
        if !self.soft {
            self.set_field(self.home_field());
        }
    }
    pub fn planner_tab(&mut self, t: PlannerTab) {
        self.open_todo(None);
        self.st.planner = t;
        self.dirty |= topic::VIEW;
        if self.seen(&What::Planner) {
            self.set_field(self.home_field());
        }
    }
    /// Lay a note on the page, or an empty sheet.
    fn load_jot(&mut self, id: Option<u64>) {
        // One with nothing in it is not kept.
        let n = self.st.jots.len();
        self.st.jots.retain(|j| !j.is_empty() || Some(j.id) == id);
        if self.st.jots.len() != n {
            self.jots_changed();
        }
        let text = id.and_then(|id| self.st.jots.iter().find(|j| j.id == id)).map_or("", |j| j.text.as_str());
        let page = TextBox::page(text);
        self.st.drafts.insert(Field::Jot, page);
        self.st.jot = id;
        self.st.jot_down = 0.0;
        self.jot_next.1.clear();
        self.jot_was.clear();
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    pub fn open_jot(&mut self, id: Option<u64>) {
        self.load_jot(id);
        self.set_field(Some(Field::Jot));
        self.follow_caret();
    }
    pub fn delete_jot(&mut self, id: u64) {
        let Some(i) = self.st.jots.iter().position(|j| j.id == id) else { return };
        self.forget_gone();
        self.st.jot_gone = Some(self.st.jots.remove(i)).filter(|j| !j.is_empty());
        self.jots_changed();
        if self.st.jot == Some(id) {
            let next = planner::jots(&self.st).first().copied();
            self.load_jot(next);
        }
    }
    pub fn jot_back(&mut self) {
        if let Some((id, p)) = self.st.picture_gone.take() {
            return self.jot(id, |j| j.pictures.push(p));
        }
        if let Some(j) = self.st.jot_gone.take() {
            let id = j.id;
            if self.st.jots_in.as_ref().is_some_and(|f| *f != j.folder) {
                self.st.jots_in = None;
            }
            self.st.jots.push(j);
            self.jots_changed();
            self.open_jot(Some(id));
        }
    }
    /// What was deleted last is gone for good, with its pictures.
    pub fn forget_gone(&mut self) {
        let pictures = self.st.jot_gone.take().map(|j| j.pictures).unwrap_or_default();
        for p in pictures.into_iter().chain(self.st.picture_gone.take().map(|p| p.1)) {
            let path = std::path::Path::new(&p);
            // Only our own copies.
            if path.starts_with(crate::app::file("notes")) {
                let _ = std::fs::remove_file(path);
            }
            self.st.icons.borrow_mut().remove(&format!("preview:{p}"));
        }
    }
    pub fn drop_picture(&mut self, id: u64, p: String) {
        self.forget_gone();
        self.jot(id, |j| j.pictures.retain(|x| *x != p));
        self.st.picture_gone = Some((id, p));
    }
    pub fn add_picture(&mut self, id: Option<u64>, p: String) {
        let id = match id {
            Some(id) => id,
            // Onto a page with nothing on it yet; the next ones go to the same.
            None => self.begin_jot(),
        };
        match self.st.jots.iter().find(|j| j.id == id) {
            Some(j) if j.pictures.len() < planner::PICTURES => self.jot(id, |j| j.pictures.push(p)),
            _ => drop(std::fs::remove_file(p)),
        }
    }
    /// The note of the open page, which begins with the first thing on it.
    fn begin_jot(&mut self) -> u64 {
        if let Some(id) = self.st.jot.filter(|id| self.st.jots.iter().any(|j| j.id == *id)) {
            return id;
        }
        let id = self.st.jots.iter().chain(&self.st.jot_gone).map(|j| j.id).max().unwrap_or(0) + 1;
        self.st.jots.push(Jot { id, folder: self.st.jots_in.clone().unwrap_or_default(), at: util::now(), ..Jot::default() });
        self.st.jot = Some(id);
        id
    }
    /// Change something about a note that is not its text.
    pub fn jot(&mut self, id: u64, f: impl FnOnce(&mut Jot)) {
        if let Some(j) = self.st.jots.iter_mut().find(|j| j.id == id) {
            f(j);
            self.jots_changed();
            self.dirty |= topic::EDIT;
        }
    }
    pub fn show_jots(&mut self, f: Option<String>) {
        self.st.jots_in = f;
        let first = planner::jots(&self.st).first().copied();
        self.load_jot(first);
    }
    /// Give the chosen words a look, or what is written next.
    pub fn jot_look(&mut self, look: Look) {
        let Some(t) = self.st.drafts.get(&Field::Jot) else { return };
        let mut at = t.selection();
        if look == Look::Title {
            let lines = t.lines();
            at = (lines[0].0, lines[lines.len() - 1].1);
        }
        if at.0 == at.1 {
            if self.jot_next.0 != at.0 {
                self.jot_next = (at.0, vec![]);
            }
            match self.jot_next.1.iter().position(|l| *l == look) {
                Some(i) => drop(self.jot_next.1.remove(i)),
                None => self.jot_next.1.push(look),
            }
            return;
        }
        let id = self.begin_jot();
        if let Some(j) = self.st.jots.iter().find(|j| j.id == id) {
            self.jot_was.push((j.text.clone(), j.marks.clone(), Instant::now() - PIECE));
        }
        self.jot(id, |j| toggle(&mut j.marks, at, look));
        self.follow_caret();
    }
    pub fn jot_list(&mut self, sign: char) {
        let t = self.st.drafts.entry(Field::Jot).or_insert_with(|| TextBox::page(""));
        let made = t.list(sign);
        self.jot_write(&made);
        self.set_field(Some(Field::Jot));
    }
    pub fn jot_check(&mut self, at: usize) {
        if let Some(t) = self.st.drafts.get_mut(&Field::Jot) {
            t.check(at);
            self.jot_edited();
        }
    }
    fn jots_changed(&mut self) {
        self.tidy_bar_notes();
        self.unsaved.jots = true;
        self.after(Tick::Save, 700);
        self.dirty |= topic::LISTS | topic::VIEW;
    }
    /// The page was written on.
    pub fn jot_edited(&mut self) {
        let was = planner::open(&self.st).map_or("", |j| j.text.as_str());
        let made = change(was, self.st.draft(Field::Jot));
        self.jot_write(&[made]);
    }
    /// Keep what the page says now, after these changes in turn.
    fn jot_write(&mut self, made: &[Change]) {
        let text = self.st.draft(Field::Jot).to_string();
        if planner::open(&self.st).is_none() && text.trim().is_empty() {
            return;
        }
        let id = self.begin_jot();
        let Some(j) = self.st.jots.iter_mut().find(|j| j.id == id).filter(|j| j.text != text) else { return };
        let looks = j.marks.clone();
        for &(at, gone, came) in made {
            moved(&mut j.marks, (at, gone, came));
            // What follows a heading is no longer one.
            let broken = came > 0 && text.chars().skip(at).take(came).any(|c| c == '\n');
            if broken {
                j.marks.iter_mut().filter(|m| m.look == Look::Title && m.from < at && m.to == at + came).for_each(|m| m.to = at);
            }
            let (next, looks) = &mut self.jot_next;
            if *next == at && came > 0 {
                looks.drain(..).for_each(|l| toggle(&mut j.marks, (at, at + came), l));
            }
        }
        self.jot_next.1.clear();
        let was = std::mem::replace(&mut j.text, text);
        j.at = util::now();
        let much = was.len().abs_diff(j.text.len()) > 4;
        if much || self.jot_was.last().is_none_or(|w| w.2.elapsed() > PIECE) {
            self.jot_was.push((was, looks, Instant::now()));
            if self.jot_was.len() > UNDO {
                self.jot_was.remove(0);
            }
        }
        self.jots_changed();
        self.follow_caret();
    }
    pub fn undo_jot(&mut self) {
        let Some((was, looks, _)) = self.jot_was.pop() else { return };
        let now = self.st.draft(Field::Jot);
        // The caret goes to the end of what came back.
        let tail = was.chars().rev().zip(now.chars().rev()).take_while(|(a, b)| a == b).count();
        let mut t = TextBox::page(&was);
        t.place(t.len() - tail.min(t.len()), false);
        self.st.drafts.insert(Field::Jot, t);
        if let Some(j) = self.st.jots.iter_mut().find(|j| Some(j.id) == self.st.jot) {
            (j.text, j.marks, j.at) = (was, looks, util::now());
        }
        self.jots_changed();
        self.dirty |= topic::EDIT;
        self.follow_caret();
    }
    /// The size of the panel the notes are in, if they are open.
    fn planner_view(&self) -> Option<(f32, f32)> {
        let (n, slot) = self.front()?;
        self.screens[n].surface(slot).filter(|s| s.what == What::Planner).map(|s| s.view())
    }
    pub fn scroll_jot(&mut self, view: (f32, f32), by: f32) {
        let far = planner::far(&self.st, &self.gfx.shared, view);
        self.st.jot_down = (self.st.jot_down + by).clamp(0.0, far);
        self.dirty |= topic::EDIT;
    }
    /// Scroll the page so that the caret can be seen.
    pub fn follow_caret(&mut self) {
        let Some(view) = self.planner_view() else { return };
        let r = planner::page(&self.st, view);
        let Some(t) = self.st.drafts.get(&Field::Jot) else { return };
        let (_, y, h) = planner::leaf(&self.st, &self.gfx.shared, r.w).0.spot(t.shown_caret());
        let down = self.st.jot_down.min(y).max(y + h - r.h);
        self.st.jot_down = down;
        self.scroll_jot(view, 0.0);
    }
    /// The caret so many lines further down, or to an end of its line.
    pub fn walk(&mut self, how: Walk, select: bool) {
        let Some(view) = self.planner_view() else { return };
        let r = planner::page(&self.st, view);
        let leaf = planner::leaf(&self.st, &self.gfx.shared, r.w).0;
        let Some(t) = self.st.drafts.get_mut(&Field::Jot) else { return };
        let (x, y, h) = leaf.spot(t.caret);
        let to = match how {
            Walk::Lines(n) => {
                let to = y + h / 2.0 + n as f32 * h;
                if to < 0.0 {
                    0
                } else if to > leaf.height().max(h) {
                    t.len()
                } else {
                    leaf.near((x, to))
                }
            }
            Walk::Start => leaf.near((0.0, y + h / 2.0)),
            Walk::End => leaf.near((r.w + 1000.0, y + h / 2.0)),
        };
        t.place(to, select);
        self.dirty |= topic::EDIT;
        self.follow_caret();
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Walk {
    Lines(i32),
    Start,
    End,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_countdown_that_was_slept_through_does_nothing() {
        let t = Instant::now();
        let end = t + LEAVING;
        assert_eq!((count(end, t), count(end, t + Duration::from_millis(59_500))), (Count::Left(60), Count::Left(1)));
        assert_eq!((count(end, end), count(end, end + Duration::from_secs(4))), (Count::Now, Count::Now));
        assert_eq!(count(end, end + Duration::from_secs(3600)), Count::Missed);
    }
    #[test]
    fn the_caret_finds_its_way_on_a_page() {
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let (text, w) = ("one two three four five six\nseven\n", 90.0);
        let leaf = sh.leaf(text, 14.0, w, &[]);
        let at = |n| leaf.spot(n);
        let end = text.chars().count();
        assert!(at(26).1 > at(0).1, "it wraps");
        assert!(at(28).1 > at(27).1 && at(end).1 > at(28).1 && at(end).0 < 2.0, "after the last break is a new line: {:?} {:?}", at(28), at(end));
        for n in 0..end {
            let (x, y, h) = at(n);
            assert_eq!(leaf.near((x + 0.1, y + h / 2.0)), n, "a click where a letter is finds it");
        }
        // Far to the right of the first line is its end, on that line still.
        let e = leaf.near((900.0, 5.0));
        assert!(e > 0 && (at(e).1 - at(0).1).abs() < 1.0);
        let b = leaf.boxes((0, 30));
        assert!(b.len() >= 3 && b.iter().all(|r| r.w >= 0.0 && r.h > 10.0), "{b:?}");
    }
}
