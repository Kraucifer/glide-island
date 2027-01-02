//! Windows pulled away from the bar: they stay where they are put, several at a time, and hold on to an edge or a
//! corner they are brought to. The cross, or a click on their island, puts them back.
use crate::app::App;
use crate::input::Grab;
use crate::overlay::{roams, Slot};
use crate::state::*;
use crate::views::topic;
use crate::win;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::{rect, Rect};
use smooth_platform::{util, wins};

/// One of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Loose {
    pub id: u8,
    pub what: What,
    pub monitor: isize,
    /// Its left top corner, in units of the interface of its screen.
    pub at: (f32, f32),
    /// The edges it holds on to: -1 the left or the top, 1 the right or the bottom, 0 neither. There it stays, whatever
    /// its size or that of the screen becomes.
    pub stuck: (i8, i8),
}

/// Whether two stand for the same window: the pages of Quick settings do.
pub fn same(a: &What, b: &What) -> bool {
    a == b || matches!((a, b), (What::Quick(_), What::Quick(_)))
}
/// Whether one opened from the other takes its place, as a page of it.
pub fn page_of(a: &What, b: &What) -> bool {
    let sky = |w: &What| matches!(w, What::Weather | What::Widget(Island::Air));
    let games = |w: &What| matches!(w, What::Widget(Island::Games | Island::Shelf));
    let gauges = |w: &What| matches!(w, What::Widget(Island::System | Island::Cpu | Island::Memory | Island::Disk | Island::Network));
    let days = |w: &What| matches!(w, What::Calendar | What::Clock);
    same(a, b) || [&sky as &dyn Fn(&What) -> bool, &games, &gauges, &days].iter().any(|f| f(a) && f(b))
}
/// The first number not taken.
fn free(all: &[Loose]) -> u8 {
    (0..u8::MAX).find(|i| all.iter().all(|l| l.id != *i)).unwrap_or(u8::MAX)
}

impl App {
    /// The one that shows this.
    pub fn loose_as(&self, w: &What) -> Option<u8> {
        self.st.loose.iter().find(|l| same(&l.what, w)).map(|l| l.id)
    }
    pub fn loose(&self, id: u8) -> Option<&Loose> {
        self.st.loose.iter().find(|l| l.id == id)
    }
    fn loose_mut(&mut self, id: u8) -> Option<&mut Loose> {
        self.st.loose.iter_mut().find(|l| l.id == id)
    }
    /// Everything that is open: the panel, then those pulled away, the front one first.
    pub fn open_ones(&self) -> impl Iterator<Item = &What> {
        self.shown.panel.iter().map(|p| &p.what).chain(self.st.loose.iter().rev().map(|l| &l.what))
    }
    pub fn seen(&self, w: &What) -> bool {
        self.open_ones().any(|o| o == w)
    }
    /// What the keyboard belongs to.
    pub fn at_hand(&self) -> Option<&What> {
        self.on.and_then(|id| self.loose(id)).map(|l| &l.what).or_else(|| self.panel())
    }

    /// The open panel comes away from the bar; whatever was going on in it goes on.
    fn pull_away(&mut self, at: Rect) -> Option<u8> {
        let p = self.shown.panel.clone().filter(|p| roams(&p.what))?;
        self.close_menu();
        self.shown.panel = None;
        self.shown.tip = None;
        self.st.tried[2] = true;
        if self.guide.is_some() {
            self.after(crate::app::Tick::Guide, 500);
        }
        let soft = std::mem::take(&mut self.soft);
        self.cancel(crate::app::Tick::Unhover);
        self.focus = None;
        let id = free(&self.st.loose);
        self.st.loose.push(Loose { id, what: p.what, monitor: p.monitor, at: (at.x, at.y), stuck: (0, 0) });
        self.on = None;
        self.hover = None;
        // One to type in keeps the keyboard, the others give it back.
        if !soft {
            self.on = Some(id);
            if self.st.field.is_none() && self.home_field().is_none() {
                self.let_be();
            }
        }
        self.dirty |= topic::VIEW;
        Some(id)
    }
    /// The held panel follows the pointer, to another screen too. Near an edge it holds on to it.
    pub fn move_panel(&mut self, x0: f32, y0: f32, at: Rect, id: Option<u8>) {
        self.title_click = None;
        let Some(id) = id.filter(|i| self.loose(*i).is_some()).or_else(|| self.pull_away(at)) else {
            self.grab = Grab::None;
            return;
        };
        let (sx, sy) = self.last;
        let under = util::monitor_at(sx, sy);
        // At the seam of two screens it holds on to the edge before it goes over.
        let kept = self.loose(id).and_then(|l| self.screen(l.monitor)).is_some_and(|s| crate::layout::held_by(&s.m, (sx, sy)).is_some());
        let known = !kept && self.screens.iter().any(|s| s.m.id == under);
        let Some(l) = self.loose_mut(id) else { return };
        let moved = known && l.monitor != under;
        if moved {
            l.monitor = under;
        }
        let on = l.monitor;
        let Some(s) = self.screens.iter().find(|s| s.m.id == on) else { return };
        let (px, py) = s.desktop_point(sx, sy);
        let to = (px - (x0 - at.x), py - (y0 - at.y));
        let what = self.loose(id).map(|l| l.what.clone()).unwrap_or(What::Home);
        let size = crate::views::size(&self.st, &self.gfx.shared, s.ctx.apart(), &what);
        let room = crate::layout::room_at(&self.st, s.ctx, rect(to.0, to.1, size.0, size.1));
        let stuck = crate::layout::near(room, crate::layout::keep_in(room, rect(to.0, to.1, size.0, size.1)), crate::layout::SNAP);
        if let Some(l) = self.loose_mut(id) {
            (l.at, l.stuck) = (to, stuck);
        }
        self.st.loose_held = Some(id);
        self.grab = Grab::Panel { x: x0, y: y0, at, moved: true, id: Some(id) };
        self.dirty |= if moved { topic::VIEW } else { topic::PLACE };
    }
    /// Let go of it: it is where it is seen, not where the pointer would have had it.
    pub fn put_panel(&mut self, stretched: bool) {
        self.dirty |= topic::PLACE;
        let Some(id) = self.st.loose_held.take() else { return };
        let Some(l) = self.loose(id) else { return };
        let Some(s) = self.screen(l.monitor) else { return };
        let Some(size) = s.surface(Slot::Loose(id)).map(|f| (f.rect.w, f.rect.h)) else { return };
        let r = crate::layout::loose(&self.st, s.ctx, l, size);
        let stuck = if stretched { crate::layout::near(crate::layout::room_at(&self.st, s.ctx, r), r, 2.0) } else { l.stuck };
        if let Some(l) = self.loose_mut(id) {
            (l.at, l.stuck) = ((r.x, r.y), stuck);
        }
    }
    /// One grows at the edges that are held; those across from them stay.
    pub fn stretch(&mut self, n: usize, id: u8, edge: u8, d: (f32, f32), at: Rect) {
        use crate::views::start::{FAR, LEFT, NEAR, RIGHT};
        let Some(what) = self.loose(id).map(|l| l.what.clone()) else { return };
        let Some((least, most)) = crate::views::stretches(&self.st, &what) else { return };
        let ctx = self.screens[n].ctx;
        let (room, top) = (crate::layout::room_at(&self.st, ctx, at), crate::views::top(&what));
        let inner = crate::views::inside(&self.st, ctx.apart(), &what);
        let far = if what == What::Start { 24.0 } else { 90.0 };
        let most = (most.0.min(ctx.w - 24.0), most.1.min(inner.h - far) + top);
        let r = crate::layout::stretch(room, at, [LEFT, RIGHT, FAR, NEAR].map(|e| edge & e != 0), d, (least.0, least.1 + top), most);
        if let Some(l) = self.loose_mut(id) {
            (l.at, l.stuck) = ((r.x, r.y), (0, 0));
        }
        self.st.loose_held = Some(id);
        self.dirty |= topic::PLACE;
        let (w, h) = (r.w, r.h - top);
        self.set(move |c| {
            let b = &mut c.bar;
            match what {
                What::Weather => (b.weather_w, b.weather_h) = (w, h),
                What::Widget(Island::Air) => (b.air_w, b.air_h) = (w, h),
                What::Start => (b.start_w, b.start_h) = (w, h),
                _ => (b.resources_w, b.resources_h) = (w, h),
            }
        });
    }

    /// Above the others.
    pub fn raise(&mut self, id: u8) {
        if self.st.loose.last().is_some_and(|l| l.id == id) {
            return;
        }
        if let Some(i) = self.st.loose.iter().position(|l| l.id == id) {
            let l = self.st.loose.remove(i);
            self.st.loose.push(l);
            self.dirty |= topic::VIEW;
        }
    }
    /// The keyboard goes to it.
    pub fn take_up(&mut self, id: u8) {
        self.focus_loose(id);
        self.show_focus(None);
        self.set_field(self.home_field());
    }
    /// The same, with the caret left where it is.
    pub fn focus_loose(&mut self, id: u8) {
        let Some(m) = self.loose(id).map(|l| l.monitor) else { return };
        self.on = Some(id);
        self.soft = false;
        let Some(h) = self.screen(m).map(|s| s.input).filter(|_| !self.run.hands_off) else { return };
        let front = wins::foreground();
        if front != h {
            if !self.screens.iter().any(|s| s.input == front) {
                self.before = front;
            }
            win::focus(h);
        }
    }
    /// It stays, and the keyboard goes back to whoever had it.
    pub fn let_be(&mut self) {
        self.rest();
        let mine = wins::foreground();
        if self.before != 0 && !self.run.hands_off && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
    }
    /// The keyboard is no longer with any of them.
    pub fn rest(&mut self) {
        let Some(id) = self.on.take() else { return };
        self.show_focus(None);
        self.set_field(None);
        // What was looked for has been found, or is not wanted any more.
        if self.loose(id).is_some_and(|l| l.what == What::Start) && !self.st.draft(Field::Search).is_empty() {
            self.st.drafts.insert(Field::Search, TextBox::default());
            (self.st.results, self.st.selected) = (vec![], 0);
            self.dirty |= topic::VIEW | topic::EDIT;
        }
    }
    /// Another page takes the place of the one a window shows.
    pub fn turn_loose(&mut self, id: u8, w: What) {
        let Some(l) = self.loose_mut(id) else { return };
        let was = std::mem::replace(&mut l.what, w.clone());
        if was != w {
            self.show_focus(None);
            self.prepare(&w);
            if self.on != Some(id) {
                self.set_field(None);
            }
            self.dirty |= topic::VIEW;
        }
    }
    /// Asked for once more: it comes to the front instead of opening twice.
    pub fn show_loose(&mut self, id: u8, w: What) {
        if self.shown.panel.is_some() {
            self.step_back();
        }
        self.raise(id);
        self.focus_loose(id);
        self.turn_loose(id, w);
        self.set_field(self.home_field());
    }
    /// Back into its island.
    pub fn close_loose(&mut self, id: u8) {
        if self.on == Some(id) {
            self.let_be();
        }
        let Some(i) = self.st.loose.iter().position(|l| l.id == id) else { return };
        let l = self.st.loose.remove(i);
        if self.st.loose_held == Some(id) {
            self.st.loose_held = None;
        }
        self.wind_up(&l.what);
        self.hover = None;
        self.dirty |= topic::VIEW;
    }
    /// A window is gone: forget what was going on in it, unless it goes on elsewhere.
    pub fn wind_up(&mut self, w: &What) {
        if self.open_ones().any(|o| same(o, w)) {
            return;
        }
        match w {
            What::Home => (self.st.dial, self.st.watch) = (None, false),
            What::Widget(Island::System) => self.forget_find(),
            What::Quick(_) => {
                self.forget_password();
                self.st.mixer = false;
            }
            _ => {}
        }
        self.hear(None);
    }
    /// A screen went away: what was on it moves to another one.
    pub fn rescue(&mut self) {
        let there: Vec<isize> = self.screens.iter().map(|s| s.m.id).collect();
        let Some(to) = there.iter().copied().find(|m| *m == self.st.main).or(there.first().copied()) else { return };
        for l in self.st.loose.iter_mut().filter(|l| !there.contains(&l.monitor)) {
            l.monitor = to;
            self.dirty |= topic::VIEW;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_are_used_again() {
        let l = |id| Loose { id, what: What::Home, monitor: 0, at: (0.0, 0.0), stuck: (0, 0) };
        assert_eq!(free(&[]), 0);
        assert_eq!(free(&[l(0), l(2)]), 1);
        assert_eq!(free(&[l(1), l(0)]), 2);
    }
    #[test]
    fn a_page_takes_the_place_of_its_own_window_only() {
        assert!(page_of(&What::Quick(Quick::Main), &What::Quick(Quick::Wifi)));
        assert!(page_of(&What::Weather, &What::Widget(Island::Air)));
        assert!(!page_of(&What::Home, &What::Start));
        assert!(!page_of(&What::Weather, &What::Widget(Island::System)));
        assert!(!same(&What::Weather, &What::Widget(Island::Air)));
    }
}
