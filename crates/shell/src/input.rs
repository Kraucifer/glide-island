//! The mouse and the keyboard.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::overlay::{Cargo, Panel, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke};
use crate::ui::Role;
use crate::uia::Ask;
use crate::views::home::DIAL_ROW;
use crate::views::topic;
use crate::win::{self, Button, Ev};
use smooth_core::config::{Bar, Island, LiquidPreset, Rim};
use smooth_core::edit::{Move, TextBox};
use smooth_core::i18n::tr;
use smooth_core::layout::{drop_index, move_item};
use smooth_core::{rect, Rect};
use smooth_platform::{audio, clipboard, keys, util, wins};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What the held mouse button is doing. Screens are given by their input window.
pub enum Grab {
    None,
    /// Pressed on a place; it counts when released on the same one.
    Press {
        win: isize,
        slot: Slot,
        place: Place,
        label: String,
        button: Button,
        x: f32,
        y: f32,
        drag: Option<String>,
        take: Option<u64>,
    },
    /// The slider and its box, and whether it is one of the thick ones.
    Slide(Slide, Rect, bool),
    Text(Field, Slot),
    /// A wheel of the timer: which, where the pointer was and how far the wheel had turned then, and whether it has
    /// moved yet; then where and when the pointer was last, and how fast it goes.
    Dial {
        i: usize,
        y: f32,
        was: f32,
        moved: bool,
        last: (Instant, f32),
        speed: f32,
    },
    /// An app being moved along the bar.
    App(String, isize),
    /// A pin of Start being moved, on this surface; what and where are in the state.
    StartPin(Slot),
    Island(Island),
    /// A window hanging on the pointer by its picture.
    Window,
    /// Edges of Start being dragged: which, where the pointer was and how big Start was then.
    Resize {
        edge: u8,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    /// The settings held by their top: where the pointer was, where they were then, and whether they have moved yet.
    Settings {
        x: f32,
        y: f32,
        at: Rect,
        moved: bool,
    },
    /// A panel held by an empty part: the same, and which one it is once it is away from the bar.
    Panel {
        x: f32,
        y: f32,
        at: Rect,
        moved: bool,
        id: Option<u8>,
    },
    /// Edges of the one pulled away from the bar: which, where the pointer was and where the panel was then.
    Stretch {
        edge: u8,
        x: f32,
        y: f32,
        at: Rect,
        id: u8,
    },
    /// The panel of pinned games held by its top; with it the window of games.
    Shelf {
        x: f32,
        at: Rect,
        moved: bool,
    },
    /// Its edge: where the pointer was, how wide the panel was then and how wide the window is.
    ShelfEdge {
        x: f32,
        was: f32,
        all: f32,
    },
}

/// Pointer travel that turns a click into a drag.
const APP_DRAG: f32 = 5.0;
const ISLAND_DRAG: f32 = 9.0;
const TAKE_DRAG: f32 = 6.0;
/// A click on a preview may be a hurried one.
const WINDOW_DRAG: f32 = 14.0;
/// The settings stay put under a click on their top that shakes a little.
const SETTINGS_DRAG: f32 = 3.0;
/// How far one notch of the wheel scrolls.
const NOTCH: f32 = 92.0;

impl App {
    fn index(&self, win: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.input == win)
    }

    pub fn input(&mut self, e: Ev) {
        match e {
            Ev::Move(h, x, y) => self.moved(h, x, y),
            Ev::Leave(h) => {
                // Automatic checks only pretend to have a pointer, so Windows says it is not here.
                if matches!(self.grab, Grab::None) && !self.run.hands_off {
                    if let Some(n) = self.index(h) {
                        self.point(n, None);
                    }
                }
            }
            Ev::Press(h, b, x, y) => self.press(h, b, x, y),
            Ev::Release(h, b, x, y) => self.release(h, b, x, y),
            // Letting go ourselves also reports this, perhaps after the next press.
            Ev::Lost if !win::captured() => self.let_go(),
            Ev::Wheel(h, d, x, y) => self.wheel(h, d, x, y),
            Ev::Key(k) => self.key_down(k),
            Ev::Char(c) => self.typed(c),
            _ => {}
        }
    }

    // The mouse.

    /// The pointer moved on screen `n`; if the bar is away, see whether it is being called.
    fn at_the_edge(&mut self, n: usize) {
        // What is full screen has the edge to itself: a video has buttons there, and in a game the
        // pointer goes anywhere without being seen.
        if self.screens[n].side == Side::Here || self.waiting(Tick::Reveal) || self.covered.contains(&self.screens[n].m.id) {
            return;
        }
        let x = self.screens[n].point(self.last.0 - self.screens[n].m.x, 0).0;
        self.screens[n].touched(&self.st, self.motion, x);
        self.after(Tick::Reveal, 30);
    }
    fn moved(&mut self, h: isize, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let pos = (sx, sy);
        self.last = pos;
        if self.switch_cursor.is_some() && pointer_moved(&mut self.switch_cursor, pos) && matches!(self.hover, Some((_, Slot::Sheet, _))) {
            // Re-evaluate hover if a synthetic move already cached the spot under the still cursor.
            self.hover = None;
        }
        if matches!(self.grab, Grab::Window) {
            return self.haul();
        }
        self.at_the_edge(n);
        self.call_back(n);
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        match &self.grab {
            Grab::None => {
                self.point(n, Some((x, y)));
                self.point_clip();
            }
            Grab::Press { slot, place, x: px, y: py, take: Some(id), button: Button::Left, .. } => {
                if (x - px).hypot(y - py) > TAKE_DRAG {
                    let (id, slot, place, scale) = (*id, *slot, *place, self.screens[n].scale);
                    self.grab = Grab::None;
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                    self.point(n, None);
                    self.take_out(id, scale);
                }
            }
            Grab::Press { slot, place, x: px, y: py, drag, button, .. } => {
                let far = (x - px).hypot(y - py);
                if *button != Button::Left {
                    return;
                }
                match (slot, drag.clone()) {
                    // Start may have grown out of the apps, and taken their place: it comes first.
                    (s, Some(key)) if far > APP_DRAG && self.is_start(n, *s) => {
                        let (slot, place) = (*s, *place);
                        self.hide_tip();
                        self.feel(n, slot, place, None);
                        let order = crate::views::start::grid(&self.st);
                        if order.contains(&key) {
                            self.st.start_drag = Some(StartDrag { id: key, order, at: (x, y), into: None });
                            self.grab = Grab::StartPin(slot);
                            self.drag_start(n, slot, x, y);
                        }
                    }
                    (Slot::Bar(Island::Apps), Some(key)) if far > APP_DRAG => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Apps), place, None);
                        self.grab = Grab::App(key, h);
                        self.drag_app(n, x, y);
                    }
                    // A countdown pulled out of the pill is an island of its own from there on.
                    (Slot::Bar(Island::Pill), Some(key)) if far > ISLAND_DRAG && self.shown.panel.is_none() => {
                        let place = *place;
                        let Some(i) = Island::COUNTS.into_iter().find(|i| key == crate::views::bar::count_key(*i)) else { return };
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Pill), place, None);
                        self.set(|c| c.bar.pull_out(i));
                        self.grab = Grab::Island(i);
                        self.drag_island(n, i, x, y);
                    }
                    (Slot::Bar(i), None) if far > ISLAND_DRAG && self.shown.panel.is_none() => {
                        let i = *i;
                        let place = *place;
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(i), false);
                        self.feel(n, Slot::Bar(i), place, None);
                        self.grab = Grab::Island(i);
                        self.drag_island(n, i, x, y);
                    }
                    (Slot::Pop, None) if far > WINDOW_DRAG && matches!(self.panel(), Some(What::Windows(_))) => {
                        let (place, px, py) = (*place, *px, *py);
                        let Some((Act::Window(win), r)) = self.screens[n].spot(Slot::Pop, place).map(|(s, r)| (s.act.clone(), r)) else { return };
                        let home = self.screens[n].nest(&self.st).unwrap_or_default();
                        self.feel(n, Slot::Pop, place, None);
                        self.close(false);
                        self.point(n, None);
                        // An earlier press does not count.
                        util::pressed(VK_ESCAPE);
                        self.grab = Grab::Window;
                        self.shown.cargo = Some(Cargo { win, at: self.last, grip: (px - r.x, py - r.y), home, to: None });
                        self.haul();
                    }
                    _ => {}
                }
            }
            Grab::Slide(s, r, thick) => {
                let (s, r, thick) = (s.clone(), *r, *thick);
                self.slide(&s, r, thick, x);
            }
            Grab::Text(f, slot) => {
                let (f, slot) = (*f, *slot);
                self.place_caret(n, slot, f, x, true);
            }
            Grab::Dial { i, y: y0, was, moved, last, speed } => {
                let (i, y0, was, moved, last, speed) = (*i, *y0, *was, *moved, *last, *speed);
                if !moved && (y - y0).abs() < 3.0 {
                    return;
                }
                let dt = last.0.elapsed().as_secs_f32();
                // Moves come in bursts; only over some time do they say how fast it goes.
                let (last, speed) = if dt > 0.012 { ((Instant::now(), y), speed * 0.4 + (y - last.1) / dt * 0.6) } else { (last, speed) };
                self.grab = Grab::Dial { i, y: y0, was, moved: true, last, speed };
                if let Some(d) = &mut self.st.dial {
                    let at = was - (y - y0) / DIAL_ROW;
                    (d.at[i], d.to[i]) = (at, at);
                }
                self.dial_by_hand();
            }
            Grab::App(..) => self.drag_app(n, x, y),
            Grab::StartPin(slot) => {
                let slot = *slot;
                self.drag_start(n, slot, x, y);
            }
            Grab::Island(i) => {
                let i = *i;
                self.drag_island(n, i, x, y);
            }
            Grab::Window => {}
            Grab::Resize { edge, x: x0, y: y0, w, h } => {
                let (edge, dx, dy, w, h) = (*edge, x - x0, y - y0, *w, *h);
                self.resize_start(n, edge, dx, dy, w, h);
            }
            Grab::Shelf { x: x0, at, moved } => {
                let (x0, at, moved) = (*x0, *at, *moved);
                if moved || (x - x0).abs() > ISLAND_DRAG {
                    self.grab = Grab::Shelf { x: x0, at, moved: true };
                    // It changes sides as soon as the pointer is in the other half.
                    let left = x < at.cx();
                    self.set(|c| c.library.shelf_left = left);
                }
            }
            Grab::ShelfEdge { x: x0, was, all } => {
                let (dx, was, all) = (x - *x0, *was, *all);
                let w = if self.st.cfg.library.shelf_left { was + dx } else { was - dx };
                let w = crate::views::games::shelf_width(w, all);
                self.set(|c| c.library.shelf_w = w);
            }
            Grab::Panel { x: x0, y: y0, at, moved, id } => {
                let (x0, y0, at, moved, id) = (*x0, *y0, *at, *moved, *id);
                if moved || (x - x0).hypot(y - y0) > SETTINGS_DRAG {
                    self.move_panel(x0, y0, at, id);
                }
            }
            Grab::Stretch { edge, x: x0, y: y0, at, id } => {
                let (edge, d, at, id) = (*edge, (x - x0, y - y0), *at, *id);
                self.stretch(n, id, edge, d, at);
            }
            Grab::Settings { x: x0, y: y0, at, moved } => {
                let (x0, y0, at, moved) = (*x0, *y0, *at, *moved);
                if moved || (x - x0).hypot(y - y0) > SETTINGS_DRAG {
                    self.move_settings(n, x, y, x0, y0, at);
                }
            }
        }
    }

    /// The settings follow the pointer that holds them by the top, and never leave the screen or cover the bar.
    fn move_settings(&mut self, n: usize, x: f32, y: f32, x0: f32, y0: f32, at: Rect) {
        // Moving is not the first half of a double click.
        self.title_click = None;
        if !matches!(self.panel(), Some(What::Settings(_))) {
            self.grab = Grab::None;
            return;
        }
        if self.st.cfg.general.settings_big {
            // Pulled away from filling the screen: back to their size, held at the same place of their top.
            self.set(|c| c.general.settings_big = false);
            let ctx = self.screens[n].ctx;
            let what = What::Settings(self.st.settings_at.unwrap_or(Page::General));
            let (w, h) = crate::views::size(&self.st, &self.gfx.shared, ctx, &what);
            let nx = x - (x - at.x) / at.w.max(1.0) * w;
            let ny = y - (y - at.y).min(crate::views::settings::TITLE / 2.0);
            self.st.settings_moving = Some((nx, ny));
            self.grab = Grab::Settings { x, y, at: rect(nx, ny, w, h), moved: true };
            return;
        }
        self.st.settings_moving = Some((at.x + x - x0, at.y + y - y0));
        self.grab = Grab::Settings { x: x0, y: y0, at, moved: true };
        self.dirty |= topic::PLACE;
    }
    /// Let go of the settings: they remember where they were left, as a share of the screen.
    fn put_settings(&mut self, n: usize) {
        if self.st.settings_moving.is_none() {
            return;
        }
        let ctx = self.screens[n].ctx;
        let size = self.screens[n].surface(Slot::Sheet).filter(|s| matches!(s.what, What::Settings(_))).map(|s| (s.rect.w, s.rect.h));
        let place = size.map(|s| {
            let r = crate::layout::settings(&self.st, ctx, s);
            crate::layout::share_of(crate::layout::room(&self.st, ctx), r)
        });
        self.st.settings_moving = None;
        if let Some((fx, fy)) = place {
            self.set(move |c| (c.general.settings_x, c.general.settings_y) = (fx, fy));
        }
        self.dirty |= topic::PLACE;
    }

    /// Arrows that say which way an edge of Start goes.
    fn resize_pointer(&self, edge: u8) -> win::Pointer {
        use crate::views::start::{FAR, LEFT, NEAR, RIGHT};
        let side = edge & (LEFT | RIGHT);
        let end = edge & (FAR | NEAR);
        let pulled = self.panel().and_then(|w| crate::views::widgets::pulled(&self.st, w));
        let stands = pulled.map_or_else(|| crate::views::start::stands(&self.st), |p| self.st.cfg.bar.ground(p.0));
        let loose = matches!(self.hover, Some((_, Slot::Loose(_), _))) || matches!(self.grab, Grab::Stretch { .. });
        let bottom = loose || stands == smooth_core::config::Edge::Bottom;
        let top = (end == FAR) == bottom;
        match (side, end) {
            (0, _) => win::Pointer::Along,
            (_, 0) => win::Pointer::Across,
            (s, _) if (s == LEFT) == top => win::Pointer::Falling,
            _ => win::Pointer::Rising,
        }
    }
    /// Start follows its dragged edges. Where it stays in the middle of something, it grows on both sides.
    fn resize_start(&mut self, n: usize, edge: u8, dx: f32, dy: f32, w: f32, h: f32) {
        use crate::views::start::{FAR, LEFT, NEAR, RIGHT};
        use smooth_core::config::{Edge, StartPlace};
        if self.panel().is_some_and(|w| crate::views::widgets::pulled(&self.st, w).is_some()) {
            return self.resize_panel(n, edge, dx, dy, w, h);
        }
        let place = self.st.cfg.bar.start_place;
        let k = if matches!(place, StartPlace::Bottom | StartPlace::Middle | StartPlace::Button) { 2.0 } else { 1.0 };
        // Grown out of an island apart from the row, it keeps its place along the edge.
        let at = crate::overlay::grows_from(&self.st, &What::Start).and_then(|i| self.st.cfg.bar.dock(i)).filter(|d| !d.rim.side()).map(|d| d.at.clamp(0.0, 1.0));
        let (kl, kr) = at.map_or((k, k), |a| (1.0 / a.max(0.25), 1.0 / (1.0 - a).max(0.25)));
        // In the middle of the screen it is in the middle both ways.
        let kh = if place == StartPlace::Middle { 2.0 } else { 1.0 };
        let up = if crate::views::start::stands(&self.st) == Edge::Bottom { -dy } else { dy };
        let mut nw = w;
        if edge & LEFT != 0 {
            nw -= dx * kl;
        }
        if edge & RIGHT != 0 {
            nw += dx * kr;
        }
        let mut nh = h;
        if edge & FAR != 0 {
            nh += up * kh;
        }
        if edge & NEAR != 0 {
            nh -= up * kh;
        }
        let ctx = self.screens[n].ctx;
        let nw = nw.clamp(420.0, (ctx.w - 24.0).max(420.0)).round();
        let nh = nh.clamp(360.0, (ctx.h - 24.0).max(360.0)).round();
        if (nw, nh) != (self.st.cfg.bar.start_w, self.st.cfg.bar.start_h) {
            self.set(move |c| (c.bar.start_w, c.bar.start_h) = (nw, nh));
        }
    }

    /// The panel of the resources, of the weather or of the air follows its dragged edges. It stands over its island,
    /// so it grows on both sides, and up from the bar.
    fn resize_panel(&mut self, n: usize, edge: u8, dx: f32, dy: f32, w: f32, h: f32) {
        use crate::views::start::{FAR, LEFT, RIGHT};
        let Some(what) = self.panel().cloned() else { return };
        let Some((owner, least, most)) = crate::views::widgets::pulled(&self.st, &what) else { return };
        let up = if self.st.cfg.bar.ground(owner) == smooth_core::config::Edge::Bottom { -dy } else { dy };
        // Beside an island at the left or the right it grows up and down alike, and to one side only.
        let side = self.st.cfg.bar.rim(owner).side();
        let (kw, kh) = if side { (1.0, 2.0) } else { (2.0, 1.0) };
        let mut nw = w;
        if edge & LEFT != 0 {
            nw -= dx * kw;
        }
        if edge & RIGHT != 0 {
            nw += dx * kw;
        }
        let nh = if edge & FAR != 0 { h + up * kh } else { h };
        let ctx = self.screens[n].ctx;
        let nw = nw.clamp(least.0, (ctx.w - 24.0).min(most.0).max(least.0)).round();
        let nh = nh.clamp(least.1, (ctx.h - 90.0).min(most.1).max(least.1)).round();
        self.set(move |c| {
            let b = &mut c.bar;
            match what {
                What::Weather => (b.weather_w, b.weather_h) = (nw, nh),
                What::Widget(Island::Air) => (b.air_w, b.air_h) = (nw, nh),
                _ => (b.resources_w, b.resources_h) = (nw, nh),
            }
        });
    }

    /// The window on the pointer follows it, and where it would go is marked.
    pub fn haul(&mut self) {
        let Some(mut c) = self.shown.cargo else { return };
        // The keyboard belongs to another program, so nobody tells us about its keys.
        self.later(Tick::Haul, 60);
        if util::pressed(VK_ESCAPE) || !wins::exists(c.win) {
            win::capture(None);
            return self.let_go();
        }
        c.at = self.last;
        let (x, y) = c.at;
        let glass = |s: &crate::overlay::Overlay| {
            let (x, y) = s.point(x - s.m.x, y - s.m.y);
            s.hit(&self.st, x, y).is_some()
        };
        let back = c.home.contains(x as f32, y as f32) || self.screens.iter().any(glass);
        c.to = if back { None } else { wins::landing(c.win, x, y) };
        self.shown.cargo = Some(c);
        if self.dirty == 0 {
            // Nothing else has changed, so there is no need to look at everything.
            self.aside();
            for s in &mut self.screens {
                if s.haul(&self.st, self.motion, Some(&c), 0).is_err() {
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn drop_window(&mut self) {
        self.dirty |= topic::VIEW;
        let Some((win, to)) = self.shown.cargo.take().and_then(|c| Some((c.win, c.to?))) else { return };
        if wins::move_to(win, &to) {
            if !self.run.hands_off {
                wins::front(win);
            }
            self.after(Tick::Windows, 200);
        } else {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
    }

    /// The pointer is at a point of screen `n`, or has left it.
    pub fn point(&mut self, n: usize, at: Option<(f32, f32)>) {
        let win = self.screens[n].input;
        let hit = at.and_then(|(x, y)| self.screens[n].hit(&self.st, x, y)).map(|(s, p)| (win, s, p));
        self.pointer = at.map(|(x, y)| (win, x, y));
        let over_apps = matches!(hit, Some((_, Slot::Bar(Island::Apps), _)));
        if hit == self.hover {
            if let (true, Some((x, _))) = (over_apps, at) {
                self.screens[n].lens_to(x);
            }
            return;
        }
        let was = std::mem::replace(&mut self.hover, hit);
        // Another surface than before: that one loses its highlight.
        if let Some((w, slot, _)) = was.filter(|w| hit.is_none_or(|h| (h.0, h.1) != (w.0, w.1))) {
            if let Some(k) = self.index(w) {
                let _ = self.screens[k].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, None));
                if let Slot::Bar(i) = slot {
                    self.screens[k].lift(&self.st, i, false, self.motion);
                }
                if slot == Slot::Bar(Island::Apps) {
                    self.screens[k].magnify(None, self.motion);
                }
            }
        }
        if let Some((_, slot, place)) = hit {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
            if let (Slot::Bar(i), true) = (slot, was.is_none_or(|w| (w.0, w.1) != (win, slot))) {
                self.screens[n].lift(&self.st, i, true, self.motion);
            }
            if over_apps && !matches!(was, Some((w, Slot::Bar(Island::Apps), _)) if w == win) {
                self.screens[n].magnify(at.map(|a| a.0), self.motion);
            }
        }
        let spot = hit.and_then(|(_, s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| s.clone());
        let app = match (spot.as_ref().map(|s| &s.act), hit) {
            (Some(Act::App(id)), Some((_, Slot::Bar(Island::Apps), _))) => Some(id.clone()),
            _ => None,
        };
        // The cover under the pointer comes forward.
        let game = spot.as_ref().and_then(|s| match &s.alt {
            Act::Open(What::Menu(Menu::Game(key))) => Some(key.clone()),
            _ => None,
        });
        if game != self.st.game_over {
            self.st.game_was = std::mem::replace(&mut self.st.game_over, game);
            self.st.game_since = Some(Instant::now());
            self.later(Tick::Grow, 0);
        }
        // Where the app under the pointer is, at the bottom of all apps. The last one stays there between two of them.
        let over = spot.as_ref().and_then(|s| match (&s.alt, hit) {
            (Act::Open(What::Menu(Menu::StartApp(id))), Some((_, Slot::Pop | Slot::Loose(_), _))) => Some(id.clone()),
            _ => None,
        });
        if self.st.start_all && over != self.st.start_over {
            self.st.start_over = over;
            self.later(Tick::Grow, 0);
        }
        if app != self.hover_app {
            self.hover_icon(n, app);
        }
        win::pointer(match spot.as_ref() {
            Some(s) if s.role == Role::Field => win::Pointer::Text,
            Some(crate::ui::Spot { act: Act::ResizeStart(e), .. }) => self.resize_pointer(*e),
            Some(crate::ui::Spot { act: Act::ResizeShelf, .. }) => win::Pointer::Across,
            _ => win::Pointer::Arrow,
        });
        // Pointing chooses in the switcher only after the cursor has moved.
        if let (Some(What::Switcher), Some(Act::Window(w))) = (self.panel(), spot.as_ref().map(|s| &s.act)) {
            if self.switch_cursor.is_none() {
                if let Some(i) = self.st.switch.iter().position(|x| x == w).filter(|i| *i != self.st.selected) {
                    self.st.selected = i;
                    self.dirty |= topic::VIEW;
                }
            }
        }
        if let (Some(What::Picker), Some(Act::Language(i)), None) = (self.panel(), spot.as_ref().map(|s| &s.act), self.switch_cursor) {
            if self.st.language_at != *i {
                self.st.language_at = *i;
                self.dirty |= topic::VIEW;
            }
        }
        // Pointing chooses in the picker of layouts too, once the pointer has moved.
        if let (Some(What::Picker), Some(Act::Layout(h)), None) = (self.panel(), spot.as_ref().map(|s| &s.act), self.switch_cursor) {
            if self.st.layout_pick != Some(*h) {
                self.st.layout_pick = Some(*h);
                self.dirty |= topic::VIEW;
            }
        }
        self.previews(hit, spot.map(|s| (s.act, s.tip)));
    }
}

impl App {
    /// The icon under the pointer rises or swells, and the one it left settles back, as the user chose.
    fn hover_icon(&mut self, n: usize, app: Option<String>) {
        use crate::surface::Poke;
        use smooth_core::config::Hover;
        let old = std::mem::replace(&mut self.hover_app, app.clone());
        // What the icon does when the pointer comes, and when it leaves; the ones that follow the pointer all the
        // time do it by themselves.
        let (come, go) = match self.st.cfg.look.hover {
            Hover::Lift => (Poke::Rise(true), Some(Poke::Rise(false))),
            Hover::Sway => (Poke::Sway, None),
            Hover::Jelly => (Poke::Jelly, None),
            // Upright there is no lens along the icons: the one under the pointer rises.
            Hover::Magnify if self.st.cfg.bar.upright(Island::Apps) => (Poke::Rise(true), Some(Poke::Rise(false))),
            Hover::Magnify | Hover::Glow => return,
        };
        if let (Some(key), Some(go)) = (&old, go) {
            for k in 0..self.screens.len() {
                let _ = self.screens[k].with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, key, go));
            }
        }
        if let Some(key) = &app {
            let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, key, come));
        }
    }
}

/// The edge nearest to a point and how far along it that is, 0 to 1. The one it was at holds on a little.
fn nearest_rim(ctx: crate::ui::Ctx, (x, y): (f32, f32), was: Option<smooth_core::config::Rim>) -> (smooth_core::config::Rim, f32) {
    use smooth_core::config::Rim;
    let far = |r: Rim| match r {
        Rim::Bottom => ctx.h - y,
        Rim::Top => y,
        Rim::Left => x,
        Rim::Right => ctx.w - x,
    } - if was == Some(r) { 30.0 } else { 0.0 };
    let rim = Rim::ALL.iter().copied().min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or_default();
    let (a, b) = crate::layout::edge_of(ctx, rim);
    (rim, ((if rim.side() { y } else { x } - a) / (b - a).max(1.0)).clamp(0.0, 1.0))
}

/// What pointing at a button of the bar opens by itself: the calendar at the date, the clock at the time, the
/// layouts at the language.
fn hover_panel(a: &Act) -> Option<What> {
    match a {
        Act::Toggle(w @ (What::Calendar | What::Clock)) => Some(w.clone()),
        Act::NextLayout => Some(What::Layouts),
        _ => None,
    }
}

fn field_of(w: &What) -> Option<Field> {
    match w {
        What::Start => Some(Field::Search),
        What::Clips => Some(Field::Clips),
        What::Picker => Some(Field::Language),
        What::Widget(Island::System) => Some(Field::Processes),
        What::Widget(Island::Games) => Some(Field::Games),
        What::Settings(_) => Some(Field::Settings),
        _ => None,
    }
}

impl App {
    /// Tooltips, and pictures of an app's windows when pointing at it.
    fn previews(&mut self, hit: Option<(isize, Slot, Option<Place>)>, spot: Option<(Act, Option<String>)>) {
        self.hide_tip();
        // Whoever has just called the bar is still looking for something, not pointing at it.
        let calling = self.revealed.is_some() && self.screens.iter().any(|s| self.at_edge(s));
        let opens = spot.as_ref().and_then(|s| hover_panel(&s.0)).filter(|_| matches!(hit, Some((_, Slot::Bar(_), _))));
        // What opens by pointing comes a little sooner than a tooltip.
        let rest = if calling {
            1000
        } else if opens.is_some() {
            320
        } else {
            450
        };
        let windows = match &spot {
            Some((Act::App(id), _)) if matches!(hit, Some((_, Slot::Bar(_), _))) => self.st.tasks.iter().find(|t| t.id == *id).filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()),
            _ => None,
        };
        if self.soft {
            let over_it = matches!(hit, Some((_, s, _)) if s == Slot::Pop || matches!(s, Slot::Bar(i) if self.panel().and_then(crate::overlay::panel_owner) == Some(i)));
            match (&windows, &opens, self.panel()) {
                (Some(a), _, Some(What::Windows(b))) if a == b => self.cancel(Tick::Unhover),
                // From one app to the next without waiting.
                (Some(_), _, Some(What::Windows(_))) => {
                    self.cancel(Tick::Unhover);
                    self.after(Tick::Tip, 60);
                }
                // Back on what opened it.
                (_, Some(w), Some(p)) if w == p => self.cancel(Tick::Unhover),
                // From the date to the clock, or to the language, without waiting.
                (_, Some(_), Some(What::Calendar | What::Clock | What::Layouts)) => {
                    self.cancel(Tick::Unhover);
                    self.after(Tick::Tip, 60);
                }
                _ if over_it => self.cancel(Tick::Unhover),
                _ => self.after(Tick::Unhover, 260),
            }
            if windows.is_none() && spot.as_ref().is_some_and(|s| s.1.is_some()) {
                self.after(Tick::Tip, rest);
            }
        } else if self.shown.panel.is_none() && matches!(spot, Some((Act::Open(What::Shot), _))) {
            // Long enough for a pointer that only passes by.
            self.after(Tick::Tip, 140);
        } else if windows.is_some() && self.shown.panel.is_none() || windows.is_none() && spot.is_some_and(|s| s.1.is_some()) {
            self.after(Tick::Tip, rest);
        }
    }
    fn hide_tip(&mut self) {
        self.cancel(Tick::Tip);
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    /// The pointer has rested on something long enough.
    pub fn show_tip(&mut self) {
        let Some((win, slot, Some(place))) = self.hover else { return };
        let Some(n) = self.index(win) else { return };
        if !matches!(self.grab, Grab::None) || self.shown.menu.is_some() {
            return;
        }
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        let mon = self.screens[n].m.id;
        if let (Act::App(id), Slot::Bar(_)) = (&s.act, slot) {
            if self.st.tasks.iter().any(|t| t.id == *id && !t.windows.is_empty()) {
                if self.soft || self.shown.panel.is_none() {
                    self.open_soft(What::Windows(id.clone()), mon, r);
                }
                return;
            }
        }
        if matches!(s.act, Act::Open(What::Shot)) && self.shown.panel.is_none() {
            return self.open_soft(What::Shot, mon, r);
        }
        if let Some(w) = hover_panel(&s.act).filter(|_| matches!(slot, Slot::Bar(_))) {
            // A panel that was clicked open stays; one that came by pointing gives way.
            if self.panel() != Some(&w) && (self.soft || self.shown.panel.is_none()) {
                self.open_soft(w, mon, r);
            }
            return;
        }
        if let Some(t) = s.tip.filter(|t| !t.is_empty()) {
            if self.soft {
                self.close(false);
            }
            self.shown.tip = Some(Panel { what: What::Tip(t), monitor: mon, from: r });
            self.dirty |= topic::VIEW;
        }
    }

    fn press(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            // Any other button means "never mind".
            win::capture(None);
            return self.let_go();
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        self.point(n, Some((x, y)));
        self.hide_tip();
        self.show_focus(None);
        let hit = self.screens[n].hit(&self.st, x, y);
        if self.shown.menu.is_some() && !matches!(hit, Some((Slot::Menu, _))) {
            self.close_menu();
            // The menu was in the way of whatever is under it: this click only closed it.
            return;
        }
        let Some((slot, place)) = hit else {
            // Between the islands, on the plate they lie on.
            if button == Button::Right && self.screens[n].on_plate(x, y) {
                self.open_menu(What::Menu(Menu::Bar), self.screens[n].m.id, x, y);
            }
            return;
        };
        let Some((spot, r)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|(s, r)| (s.clone(), r)) else {
            // On an empty part of the bar the right button still means the bar's menu.
            if self.is_island(n, slot) && button == Button::Right {
                let menu = self.isle(slot);
                self.open_menu(What::Menu(menu), self.screens[n].m.id, x, y);
            } else {
                self.set_field(self.home_field());
            }
            return;
        };
        let place = place.unwrap();
        // A tray right-click hands focus over on release, after the click is confirmed.
        if button != Button::Right || !matches!(spot.alt, Act::TrayMenu(_)) {
            self.resume_tray_input(h);
        }
        // The settings were left open beside another program: used again, they have the keyboard again.
        if self.settings_idle() && matches!(slot, Slot::Sheet) && !self.run.hands_off {
            self.before = smooth_platform::wins::foreground();
            win::focus(h);
        }
        // Using a panel that opened by itself makes it stay, and gives it the keyboard.
        if self.soft && button == Button::Left && matches!(spot.act, Act::Field(_) | Act::Dial(_)) {
            self.keep_open(h);
        }
        match slot {
            Slot::Loose(id) => {
                // The popover gives way, as to a click anywhere else.
                if self.shown.panel.is_some() {
                    self.step_back();
                }
                self.raise(id);
                let home = matches!(spot.act, Act::MovePanel) && self.loose(id).is_some_and(|l| field_of(&l.what).is_some());
                if button == Button::Left && (home || matches!(spot.act, Act::Field(_) | Act::Dial(_))) {
                    self.take_up(id);
                }
            }
            Slot::Pop | Slot::Sheet if self.on.take().is_some() => self.set_field(self.home_field()),
            _ => {}
        }
        win::capture(Some(h));
        self.grab = match (&spot.act, button) {
            (Act::ResizeStart(edge), Button::Left) => {
                let now = self.screens[n].surface(slot).map_or(rect(0.0, 0.0, 640.0, 600.0), |s| s.rect);
                self.hide_tip();
                if let Slot::Loose(id) = slot {
                    Grab::Stretch { edge: *edge, x, y, at: now, id }
                } else {
                    Grab::Resize { edge: *edge, x, y, w: now.w, h: now.h }
                }
            }
            (Act::MoveShelf, Button::Left) => {
                let at = self.screens[n].surface(slot).map_or(rect(x, y, 1.0, 1.0), |s| s.rect);
                self.hide_tip();
                Grab::Shelf { x, at, moved: false }
            }
            (Act::ResizeShelf, Button::Left) => {
                let all = self.screens[n].surface(slot).map_or(900.0, |s| s.rect.w);
                self.hide_tip();
                Grab::ShelfEdge { x, was: crate::views::games::shelf_width(self.st.cfg.library.shelf_w, all), all }
            }
            (Act::MovePanel, Button::Left) => {
                let now = self.screens[n].surface(slot).map_or(rect(x, y, 1.0, 1.0), |s| s.rect);
                self.hide_tip();
                let quick = smooth_platform::tray::double_click_time();
                let again = self.title_click.take().is_some_and(|(t, px, py)| t.elapsed() < quick && (x - px).hypot(y - py) < 6.0);
                let id = if let Slot::Loose(id) = slot { Some(id) } else { None };
                match id.and_then(|i| self.loose(i)).cloned().filter(|_| again) {
                    // Clicked twice: back over its island.
                    Some(l) => {
                        self.close_loose(l.id);
                        self.open(l.what, Some(l.monitor), None);
                        Grab::None
                    }
                    None => {
                        self.title_click = Some((Instant::now(), x, y));
                        Grab::Panel { x, y, at: now, moved: false, id }
                    }
                }
            }
            (Act::MoveSettings, Button::Left) => {
                let now = self.screens[n].surface(slot).map_or(rect(x, y, 1.0, 1.0), |s| s.rect);
                self.hide_tip();
                let quick = smooth_platform::tray::double_click_time();
                let again = self.title_click.take().is_some_and(|(t, px, py)| t.elapsed() < quick && (x - px).hypot(y - py) < 6.0);
                if again {
                    self.set(|c| c.general.settings_big = !c.general.settings_big);
                    Grab::None
                } else {
                    self.title_click = Some((Instant::now(), x, y));
                    Grab::Settings { x, y, at: now, moved: false }
                }
            }
            (Act::Slide(s), Button::Left) => {
                let thick = spot.r.h > 26.0;
                self.slide(s, r, thick, x);
                Grab::Slide(s.clone(), r, thick)
            }
            (Act::Dial(i), Button::Left) => {
                self.hide_tip();
                let was = self.st.dial.map_or(0.0, |d| d.at[*i]);
                Grab::Dial { i: *i, y, was, moved: false, last: (Instant::now(), y), speed: 0.0 }
            }
            (Act::Field(f), Button::Left) => {
                self.set_field(Some(*f));
                self.place_caret(n, slot, *f, x, win::held(VK_SHIFT));
                Grab::Text(*f, slot)
            }
            _ => {
                if button == Button::Left && matches!(slot, Slot::Bar(_)) {
                    self.squeeze(n, slot, true);
                }
                self.feel(n, slot, place, Some((x, y)));
                Grab::Press { win: h, slot, place, label: spot.label.clone(), button, x, y, drag: spot.drag.clone(), take: spot.take }
            }
        };
    }
    /// What was pressed gives way and lights up at that point; `None` when it is let go.
    fn feel(&mut self, n: usize, slot: Slot, place: Place, at: Option<(f32, f32)>) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            s.page.press(cx, place, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y)))?;
            match s.page.spot(place).and_then(|p| p.pic.as_ref()) {
                Some(key) => s.page.poke(cx, key, if at.is_some() { Poke::Down } else { Poke::Up }),
                None => Ok(()),
            }
        });
    }
    /// A panel that has grown out of an island takes its place, but is not the bar.
    /// The menu of an island.
    fn isle(&self, slot: Slot) -> Menu {
        match slot {
            Slot::Bar(i) => Menu::of(i),
            _ => Menu::Bar,
        }
    }
    fn is_island(&self, n: usize, slot: Slot) -> bool {
        matches!(slot, Slot::Bar(_)) && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(_)))
    }
    /// The glass gives way a little under the finger.
    fn squeeze(&mut self, n: usize, slot: Slot, down: bool) {
        let on = if down { self.motion.feedback() } else { self.motion.bounce() };
        let island = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(i)) if *i != Island::Apps);
        // Letting go always counts, whatever the island has become since.
        if !down || island && !self.motion.reduced {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |_, s| s.glass.press(down, on));
        }
    }

    fn release(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            self.moved(h, sx, sy);
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let monitor = self.screens[n].m.id;
        let grab = std::mem::replace(&mut self.grab, Grab::None);
        win::capture(None);
        match grab {
            Grab::Press { win, slot, place, label, button: b, .. } if win == h && b == button => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
                let hit = self.screens[n].hit(&self.st, x, y);
                let Some((spot, from)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
                // The page may have changed in the meantime; then this is a different button.
                if hit != Some((slot, Some(place))) || spot.label != label {
                    return;
                }
                let at = At { monitor, slot, from, x, y };
                match button {
                    Button::Left => {
                        let was = (self.st.field, self.panel().cloned());
                        self.act(spot.act, at);
                        // It asks for something to be typed.
                        if let Slot::Loose(id) = slot {
                            let asks = self.st.field.is_some() && self.st.field != was.0 && self.panel() == was.1.as_ref();
                            if asks && self.on != Some(id) && self.loose(id).is_some() {
                                self.focus_loose(id);
                            }
                        }
                    }
                    Button::Right => {
                        // The menu is about this one, so the card next to the results should be too.
                        if let Act::Result(i) = spot.act {
                            self.st.selected = i;
                            self.dirty |= topic::SEARCH;
                        }
                        let act = match (&spot.alt, slot) {
                            (Act::None, _) if self.is_island(n, slot) => Act::Open(What::Menu(self.isle(slot))),
                            // Our menu, to unpin it among other things: on the bar at once, among the other icons with
                            // Shift. The program's own menu is the other way round.
                            (Act::TrayMenu(i), _) if win::held(VK_SHIFT) != (slot == Slot::Bar(Island::Tray)) => {
                                let Some(icon) = self.st.tray.get(*i) else { return };
                                let pid = smooth_platform::tray::owner_pid(icon);
                                let end = (pid != 0 && !wins::is_shell(pid)).then_some(pid);
                                Act::Open(What::Menu(Menu::Tray(end, icon.pin_key.clone())))
                            }
                            _ => spot.alt,
                        };
                        self.act(act, at);
                    }
                    Button::Middle => match spot.act {
                        Act::App(id) if slot == Slot::Bar(Island::Apps) && self.st.cfg.bar.middle_click_closes => self.act(Act::CloseApp(id), at),
                        Act::App(id) => self.act(Act::NewWindow(id), at),
                        Act::Window(w) => self.act(Act::CloseWindow(w), at),
                        _ => {}
                    },
                }
            }
            Grab::Press { slot, place, .. } => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, _) => self.drop_app(n, &id),
            Grab::Dial { i, moved, last, speed, .. } => {
                let row = self.screens[n]
                    .hit(&self.st, x, y)
                    .and_then(|(slot, p)| self.screens[n].spot(slot, p?))
                    .filter(|(s, _)| matches!(s.act, Act::Dial(k) if k == i))
                    .map(|(_, r)| ((y - r.cy()) / DIAL_ROW).round() as i64);
                if let Some(d) = &mut self.st.dial {
                    if moved {
                        // Let go on the move, it runs on for a while; held still first, it stays.
                        let on = if last.0.elapsed() < Duration::from_millis(60) { (speed * 0.16 / DIAL_ROW).clamp(-20.0, 20.0) } else { 0.0 };
                        d.to[i] = (d.at[i] - on).round();
                    } else {
                        // A click on another number brings it to the middle.
                        d.turn(i, row.unwrap_or(0));
                    }
                }
                self.dial_by_hand();
            }
            Grab::StartPin(..) => self.drop_start(),
            Grab::Island(i) => self.drop_island(i),
            Grab::Window => self.drop_window(),
            Grab::Settings { moved: true, .. } => self.put_settings(n),
            Grab::Panel { moved: true, .. } => self.put_panel(false),
            Grab::Stretch { .. } => self.put_panel(true),
            // Only a click on an empty place: the caret goes back to where it was at first.
            Grab::Panel { id: None, .. } => self.set_field(self.home_field()),
            _ => {}
        }
        // What was pressed may have taken the bar off this screen.
        if let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) {
            self.point(n, Some((x, y)));
        }
    }
    /// The button was released where we could not see it.
    pub fn let_go(&mut self) {
        match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::None => {}
            Grab::Press { win, slot, place, .. } => {
                if let Some(n) = self.index(win) {
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                }
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, win) => {
                if let Some(n) = self.index(win) {
                    self.drop_app(n, &id);
                }
            }
            Grab::StartPin(..) => self.drop_start(),
            Grab::Island(i) => self.drop_island(i),
            Grab::Window => {
                self.shown.cargo = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Settings { moved: true, .. } => {
                if let Some(n) = self.screens.iter().position(|s| s.m.id == self.st.monitor) {
                    self.put_settings(n);
                } else {
                    self.st.settings_moving = None;
                }
            }
            Grab::Dial { i, .. } => {
                if let Some(d) = &mut self.st.dial {
                    d.turn(i, 0);
                }
                self.roll_dial();
            }
            Grab::Text(..) | Grab::Resize { .. } | Grab::Shelf { .. } | Grab::ShelfEdge { .. } | Grab::Settings { .. } => {}
            Grab::Panel { .. } => self.put_panel(false),
            Grab::Stretch { .. } => self.put_panel(true),
        }
    }

    fn slide(&mut self, s: &Slide, r: Rect, thick: bool, x: f32) {
        let v = if thick { (x - r.x - r.h / 2.0) / (r.w - r.h) } else { (x - r.x) / r.w };
        self.slide_to(s, v.clamp(0.0, 1.0));
    }
    pub fn slide_to(&mut self, s: &Slide, v: f32) {
        match s {
            Slide::Volume => {
                if self.st.sound.muted && v > 0.0 {
                    let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                }
                (self.st.sound.volume, self.st.sound.muted) = (v, false);
                let _ = self.to.audio.send(audio::Cmd::Volume(v));
                self.dirty |= topic::SOUND;
            }
            Slide::App(exe) => {
                for x in self.st.sound.sessions.iter_mut().filter(|x| x.exe == *exe) {
                    x.volume = v;
                }
                let _ = self.to.audio.send(audio::Cmd::Session(exe.clone(), v));
                self.dirty |= topic::SOUND;
            }
            Slide::Brightness(m) => {
                for x in self.st.screens.iter_mut().filter(|x| x.monitor == *m) {
                    x.level = v;
                }
                let _ = self.to.light.send(smooth_platform::power::Cmd::Set(*m, v));
                self.dirty |= topic::SOUND;
            }
            Slide::Seek => {
                if let Some(t) = &mut self.st.track {
                    (t.position, t.at) = (t.duration * v as f64, Instant::now());
                    self.dirty |= topic::MEDIA;
                }
            }
            Slide::Tint => self.set(|c| c.look.tint = 0.3 + 0.65 * v),
            // In whole percents, as it is shown.
            Slide::Paint => self.set(|c| c.look.paint_amount = (v * 100.0).round() / 100.0),
            // In quarters, as the settings keep it.
            Slide::Shake => self.set(|c| c.general.shake_size = 1.5 + 3.5 * v),
            // In steps of 2 pixels, as the settings keep it.
            Slide::Radius => self.set(|c| c.look.radius = Some(smooth_core::config::Look::radius_at(v))),
            Slide::IconSize => self.set(|c| c.bar.icon_size = (Bar::ICON_SIZE_MIN + (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN) * v).round()),
            Slide::Liquid(n) => self.set(|c| {
                let l = &mut c.look.liquid;
                match n {
                    0 => l.refraction = v,
                    1 => l.depth = v,
                    2 => l.light_angle = v * 360.0 - 180.0,
                    3 => l.light = v,
                    4 => l.dispersion = v,
                    _ => l.frost = v,
                }
                l.preset = LiquidPreset::Custom;
            }),
        }
    }
    fn slide_end(&mut self, s: &Slide) {
        // A song is moved once, when the finger lifts.
        if let (Slide::Seek, Some(t)) = (s, &self.st.track) {
            let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(t.position));
        }
    }

    fn drag_app(&mut self, n: usize, x: f32, y: f32) {
        let down = self.st.cfg.bar.upright(Island::Apps);
        let Grab::App(id, _) = &self.grab else { return };
        let id = id.clone();
        let scale = self.screens[n].scale;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| {
            s.page.held = Some(id.clone());
            s.page.carry(&id, if down { y - s.rect.y } else { x - s.rect.x }, down, scale)
        });
        // The others make room.
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return };
        let centres: Vec<(String, f32)> = s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone()?, if down { p.r.cy() + s.rect.y } else { p.r.cx() + s.rect.x }))).collect();
        let Some(from) = centres.iter().position(|c| c.0 == id) else { return };
        let to = drop_index(&centres.iter().map(|c| c.1).collect::<Vec<_>>(), from, if down { y } else { x });
        if to != from {
            let place = |st: &State, k: &str| st.order.iter().position(|o| o == k);
            if let (Some(a), Some(b)) = (place(&self.st, &id), place(&self.st, &centres[to].0)) {
                move_item(&mut self.st.order, a, b);
                self.windows();
            }
        }
    }
    fn drop_app(&mut self, n: usize, _id: &str) {
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| s.page.held = None);
        self.dirty |= topic::APPS;
        let pins: Vec<String> = self.st.order.iter().filter(|o| self.st.pins().contains(o)).cloned().collect();
        if pins != self.st.pins() {
            self.set(|c| c.bar.pins = Some(pins));
        }
    }
    fn is_start(&self, n: usize, slot: Slot) -> bool {
        matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Start))
    }
    /// A pin of Start follows the pointer; the others make room, or the one under it offers to make a folder.
    fn drag_start(&mut self, n: usize, slot: Slot, x: f32, y: f32) {
        let Some(s) = self.screens[n].surface(slot) else { return };
        let Some((bx, by, area)) = s.page.in_body(x - s.rect.x, y - s.rect.y) else { return };
        let seen_y = y - s.rect.y - area.y;
        let Some(mut d) = self.st.start_drag.take() else { return };
        let o = crate::views::start::grid_place(&self.st, area.w, bx, by, d.order.len());
        // No folder goes into another, and nothing into a folder that is open: there it is only the order.
        let lone = self.st.start_folder.is_none() && smooth_core::config::folder_number(&d.id).is_none();
        d.into = d.order.get(o.i).filter(|t| o.middle && lone && **t != d.id).cloned();
        if d.into.is_none() {
            if let Some(from) = d.order.iter().position(|x| *x == d.id) {
                let to = crate::views::start::place_to(from, &o, d.order.len());
                move_item(&mut d.order, from, to);
            }
        }
        d.at = (bx, by);
        self.st.start_drag = Some(d);
        self.dirty |= topic::SEARCH;
        // At the top or the bottom of what is seen, the list moves along.
        let step = if seen_y < 30.0 {
            -16.0
        } else if seen_y > area.h - 30.0 {
            16.0
        } else {
            0.0
        };
        if step != 0.0 {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                let what = s.what.clone();
                s.page.scroll(cx, &what, step)
            });
        }
    }
    fn drop_start(&mut self) {
        let Some(d) = self.st.start_drag.take() else { return };
        self.dirty |= topic::SEARCH;
        let pinned = crate::views::start::pinned(&self.st);
        match (d.into, self.st.start_folder.clone()) {
            (Some(target), _) => {
                let name = tr("Folder").to_string();
                self.set(|c| {
                    if c.bar.start_pins.is_none() {
                        c.bar.start_pins = Some(pinned);
                    }
                    if c.bar.folder(&target).is_some() {
                        // Onto a folder: into it, last.
                        if let Some(p) = c.bar.start_pins.as_mut() {
                            p.retain(|x| *x != d.id);
                        }
                        if let Some(f) = c.bar.folder_mut(&target) {
                            f.apps.push(d.id.clone());
                        }
                    } else {
                        c.bar.new_folder(vec![target.clone(), d.id.clone()], &name);
                    }
                });
            }
            (None, Some(key)) => self.set(|c| {
                if let Some(f) = c.bar.folder_mut(&key) {
                    f.apps = d.order;
                }
            }),
            (None, None) => {
                if d.order != pinned {
                    self.set(|c| c.bar.start_pins = Some(d.order));
                }
            }
        }
    }
    /// Put the islands of an edge away on the screen the pointer is on, or have them back once all are away.
    fn tuck(&mut self, r: Rim) {
        let m = self.here();
        let (key, keys, away) = (self.st.screen_key(m).to_string(), self.st.bar_keys(), self.st.tucked_on(m));
        let all: Vec<_> = self.st.cfg.bar.nooks(&self.st.order_on(m)).into_iter().filter(|n| n.rim == r).collect();
        let on = all.iter().any(|n| !away.contains(n));
        self.peek = None;
        self.set(|c| all.iter().for_each(|n| c.bar.tuck(&key, &keys, *n, on)));
    }
    /// The screen an island is carried over, and where on it. From then on it is on that screen alone; while the bar
    /// is doubled, the pill, the apps and the status belong to every one of them, and stay.
    fn carried_to(&mut self, n: usize, i: Island, x: f32, y: f32) -> (usize, f32, f32) {
        let (gx, gy) = self.last;
        if !self.st.cfg.bar.settles(i) {
            return (n, x, y);
        }
        self.open_screen(gx, gy);
        let Some(to) = self.screens.iter().position(|s| s.m.holds(gx, gy)) else { return (n, x, y) };
        let key = self.st.screen_key(self.screens[to].m.id).to_string();
        let has = self.st.order_on(self.screens[to].m.id).contains(&i);
        if !key.is_empty() && (!has || to != n && self.st.cfg.bar.home(i) != Some(key.as_str())) {
            let send = self.st.send_to(i, &key);
            self.set(send);
        }
        let s = &self.screens[to];
        let (x, y) = s.point(gx - s.m.x, gy - s.m.y);
        (to, x, y)
    }
    fn drop_island(&mut self, i: Island) {
        self.shown.held = None;
        self.dirty |= topic::VIEW;
        // Where it was put by hand it is meant to be seen.
        let (gx, gy) = self.last;
        let over = util::monitor_at(gx, gy);
        let m = if self.screens.iter().any(|s| s.m.id == over) { over } else { self.st.monitor };
        let (key, keys, nook) = (self.st.screen_key(m).to_string(), self.st.bar_keys(), self.st.cfg.bar.nook(i));
        self.set(|c| c.bar.tuck(&key, &keys, nook, false));
        self.fit_screens();
    }
    fn drag_island(&mut self, n: usize, i: Island, x: f32, y: f32) {
        self.dirty |= topic::VIEW;
        let (n, x, y) = self.carried_to(n, i, x, y);
        // Near the row it is one of the row; pulled away from it, it goes to whichever edge is the nearest.
        let (ctx, docked) = (self.screens[n].ctx, self.st.cfg.bar.dock(i).is_some());
        let row = self.screens[n].bar.iter().filter(|b| b.0 != i && self.st.cfg.bar.dock(b.0).is_none()).map(|b| b.1.rect);
        let span = row.reduce(|a, b| rect(a.x.min(b.x), a.y, a.right().max(b.right()) - a.x.min(b.x), a.h));
        let depth = if self.st.cfg.bar.edge == smooth_core::config::Edge::Bottom { ctx.h - y } else { y };
        let half = self.screens[n].island(i).map_or(0.0, |r| r.w / 2.0);
        let (deep, wide) = if docked { (crate::layout::STRIP, 10.0) } else { (crate::layout::STRIP + 60.0, half + 90.0) };
        let within = span.is_none_or(|s| x > s.x - wide && x < s.right() + wide);
        if depth > deep || !within {
            let was = self.st.cfg.bar.dock(i).map(|d| d.rim);
            let (rim, at) = nearest_rim(ctx, (x, y), was);
            self.shown.held = Some((i, x, Some(y)));
            self.set(move |c| c.bar.put(i, rim, at));
            return;
        }
        if docked {
            self.set(move |c| c.bar.undock(i));
        }
        self.shown.held = Some((i, x, None));
        // The first island to the right of the pointer comes after it.
        let next = self.screens[n].bar.iter().filter(|b| b.0 != i && self.st.cfg.bar.dock(b.0).is_none() && b.1.rect.cx() > x).min_by(|a, b| a.1.rect.x.total_cmp(&b.1.rect.x)).map(|b| b.0);
        let mut order = self.st.cfg.bar.order.clone();
        order.retain(|o| *o != i);
        let at = next.and_then(|k| order.iter().position(|o| *o == k)).unwrap_or(order.len());
        order.insert(at, i);
        if order != self.st.cfg.bar.order {
            self.set(|c| c.bar.order = order);
        }
    }

    fn wheel(&mut self, h: isize, delta: i32, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let Some((slot, _)) = self.screens[n].hit(&self.st, x, y) else { return };
        // The wheel goes through the layouts in the picker, a notch at a time.
        if matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Picker)) {
            self.turned += delta;
            let steps = self.turned / 120;
            if steps != 0 {
                self.turned -= steps * 120;
                self.move_pick(-steps as isize);
            }
            return;
        }
        if matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(Island::Apps))) {
            return self.roll_apps(n, delta);
        }
        // The games added by hand and the pinned ones scroll apart from the rest.
        if let Some(s) = self.screens[n].surface(slot).filter(|s| s.what == What::Widget(Island::Games)) {
            let parts = crate::views::games::rolls(&self.st, s.view());
            if let Some((lx, ly)) = s.within(x, y) {
                if let Some((part, _, far)) = parts.into_iter().find(|p| p.1.contains(lx, ly)) {
                    let down = if part == crate::views::games::Part::Pinned { &mut self.st.shelf_down } else { &mut self.st.games_down };
                    *down = (*down - delta as f32 / 120.0 * NOTCH).clamp(0.0, far);
                    self.hide_tip();
                    self.hover = None;
                    self.dirty |= topic::VIEW;
                    return;
                }
            }
        }
        // A wheel under the pointer turns by one number to a notch, unless it is held.
        let spot = self.screens[n].hit(&self.st, x, y).and_then(|(s, p)| self.screens[n].spot(s, p?));
        if let Some(Act::Dial(i)) = spot.map(|s| s.0.act.clone()) {
            self.turned += delta;
            let steps = self.turned / 120;
            if steps != 0 && !matches!(self.grab, Grab::Dial { .. }) {
                self.turned -= steps * 120;
                self.turn_dial(i, -steps as i64);
            }
            return;
        }
        // In the main panel the things kept scroll under the pointer, and the notifications only under it too.
        if let Some(lx) = self.screens[n].surface(slot).filter(|s| s.what == What::Home).and_then(|s| s.within(x, y)) {
            if let Some((_, far)) = crate::views::home::stash_at(&self.st).filter(|(r, _)| r.contains(lx.0, lx.1)) {
                self.st.stash_down.1 = (self.st.stash_down.1.min(far) - delta as f32 / 120.0 * NOTCH).clamp(0.0, far);
                self.hide_tip();
                return self.roll_stash();
            }
            if crate::views::home::notes_x(&self.st).is_some_and(|c| lx.0 < c) {
                return;
            }
        }
        let bar = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(Island::Pill | Island::Status)));
        if bar {
            // Fine wheels send many small steps.
            self.turned += delta;
            let steps = self.turned / 60;
            if steps != 0 {
                self.turned -= steps * 60;
                self.volume(steps);
            }
            return;
        }
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.scroll(cx, &what, -delta as f32 / 120.0 * NOTCH)
        });
        // Scrolled by hand: the list on the left follows what is in view.
        if self.st.settings_shown {
            let was = self.st.settings_scroll;
            self.settings_scrolled();
            if self.st.settings_scroll != was {
                self.st.settings_section = None;
            }
        }
        self.hover = None;
        self.point(n, Some((x, y)));
        self.point_clip();
    }
    /// One frame closer to where the things kept stop.
    pub fn roll_stash(&mut self) {
        let (at, to) = self.st.stash_down;
        let near = self.motion.reduced || (to - at).abs() < 0.5;
        self.st.stash_down.0 = if near { to } else { at + (to - at) * 0.3 };
        if !near {
            self.frame(Tick::Stash);
        }
        // Another one is under the pointer now, though the place has the same number.
        self.hover = None;
        self.dirty |= topic::LISTS;
    }
    /// The wheel goes through the apps that do not fit on the bar, three to a notch.
    fn roll_apps(&mut self, n: usize, delta: i32) {
        // Not under an app that is being dragged or pressed.
        if !matches!(self.grab, Grab::None) {
            return;
        }
        // Turning the other way starts afresh.
        if self.turned.signum() == -delta.signum() {
            self.turned = 0;
        }
        self.turned += delta;
        let steps = self.turned / 40;
        self.turned -= steps * 40;
        let ctx = self.screens[n].ctx;
        let all = self.st.tasks_on(ctx.monitor).len();
        let seen = crate::views::bar::apps_seen(&self.st, ctx, all);
        let to = (seen.start as i32 - steps).clamp(0, (all - seen.len()) as i32) as usize;
        if to == seen.start {
            return;
        }
        self.st.apps_from.insert(ctx.monitor, to);
        self.hide_tip();
        // Another app is under the pointer now, though the place has the same number.
        self.hover = None;
        self.dirty |= topic::APPS;
    }
    /// Louder or quieter, and show how much.
    pub fn volume(&mut self, steps: i32) {
        let _ = self.to.audio.send(audio::Cmd::Step(steps));
        self.st.sound.volume = (self.st.sound.volume + steps as f32 / 100.0).clamp(0.0, 1.0);
        if steps > 0 {
            self.st.sound.muted = false;
        }
        self.volume_shown();
    }
    fn volume_shown(&mut self) {
        self.st.volume_until = Some(Instant::now() + Duration::from_millis(1500));
        self.dirty |= topic::SOUND | topic::PILL;
    }

    // Text.

    /// The field that has the caret when nothing else does.
    pub fn home_field(&self) -> Option<Field> {
        self.at_hand().and_then(field_of)
    }
    pub fn set_field(&mut self, f: Option<Field>) {
        if self.st.field == f {
            return;
        }
        self.commit_field();
        self.st.field = f;
        if let Some(f) = f {
            self.st.drafts.entry(f).or_default();
        }
        if matches!(f, Some(Field::Timer | Field::Alarm)) {
            self.open_dial(f == Some(Field::Alarm));
        }
        self.dirty |= topic::EDIT;
    }
    fn place_caret(&mut self, n: usize, slot: Slot, f: Field, x: f32, select: bool) {
        let Some((left, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.x + s.rect.x, q))) else { return };
        let sh = self.gfx.shared.clone();
        let Some(t) = self.st.drafts.get_mut(&f) else { return };
        let shown = if f.secret() { "•".repeat(t.len()) } else { t.text.clone() };
        t.place(sh.char_at(&shown, size, 400, x - left), select);
        self.dirty |= topic::EDIT;
    }
    /// Typing into a field; `true` when it changed the text.
    fn edit_key(&mut self, f: Field, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let host = self.link_host();
        let t = self.st.drafts.entry(f).or_default();
        let before = t.text.clone();
        match k {
            VK_LEFT => t.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => t.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => t.go(Move::Start, shift),
            VK_END => t.go(Move::End, shift),
            VK_BACK => t.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => t.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => t.select_all(),
            VK_C | VK_X | VK_INSERT if ctrl => {
                let s = t.selected();
                // A password is never copied out.
                if !s.is_empty() && !f.secret() {
                    clipboard::write(host, &clipboard::Clip::Text(s));
                    if k == VK_X {
                        t.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::read(host) {
                    t.insert(&s);
                }
            }
            _ => return false,
        }
        self.dirty |= topic::EDIT;
        self.st.drafts[&f].text != before
    }
    pub fn typed(&mut self, c: char) {
        if c.is_control() || win::held(VK_CONTROL) && !win::held(VK_MENU) {
            return;
        }
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        // Until a name is being typed, Space goes on to the next layout and a digit chooses one.
        if f == Field::Language && self.st.draft(f).is_empty() && (c == ' ' || c.is_ascii_digit()) {
            return;
        }
        self.show_focus(None);
        self.st.drafts.entry(f).or_default().insert(c.encode_utf8(&mut [0; 4]));
        self.dirty |= topic::EDIT;
        self.edited(f);
    }
    /// The text of a field is different now.
    pub fn edited(&mut self, f: Field) {
        match f {
            Field::Search => {
                (self.st.results, self.st.selected) = (crate::search::results(&self.st, self.st.draft(f)), 0);
                self.later(Tick::Files, 120);
                self.dirty |= topic::SEARCH;
            }
            Field::Town => self.later(Tick::Towns, 350),
            Field::Filter => self.filter_switcher(),
            Field::Clips => self.first_clip(),
            Field::Games => {
                (self.st.games_down, self.st.shelf_down) = (0.0, 0.0);
                self.dirty |= topic::VIEW;
            }
            Field::Processes => self.dirty |= topic::VIEW,
            Field::Settings => {
                self.st.settings_found = None;
                self.dirty |= topic::VIEW;
            }
            // The wheels turn to what is typed.
            Field::Timer | Field::Alarm => {
                let text = self.st.draft(f);
                let secs = if f == Field::Timer { smooth_core::quickadd::duration(text) } else { smooth_core::quickadd::clock(text).map(|m| m * 60) };
                if let (Some(d), Some(s)) = (self.st.dial.as_mut(), secs) {
                    d.show(s);
                    self.roll_dial();
                }
            }
            Field::Language => {
                (self.st.language_at, self.st.language_from) = (0, 0);
                self.want_languages();
                self.dirty |= topic::VIEW;
            }
            _ => {}
        }
    }

    // The keyboard.

    fn key_down(&mut self, k: u16) {
        let k = VIRTUAL_KEY(k);
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if self.at_hand().is_none() && self.shown.menu.is_none() {
            return;
        }
        let menu = self.shown.menu.is_some();
        if self.panel() == Some(&What::Picker) && !menu {
            return self.picker_key(k, ctrl, shift);
        }
        let searching = self.at_hand() == Some(&What::Start) && !self.st.draft(Field::Search).trim().is_empty();
        match k {
            VK_ESCAPE if menu => return self.close_menu(),
            VK_ESCAPE => {
                match self.st.field {
                    Some(f) if !self.st.draft(f).is_empty() && matches!(f, Field::Search | Field::Filter | Field::Clips | Field::Processes | Field::Games | Field::Settings) => {
                        self.st.drafts.insert(f, TextBox::default());
                        self.dirty |= topic::EDIT;
                        self.edited(f);
                    }
                    // An empty search among the programs folds before the panel closes.
                    Some(Field::Processes) => {
                        self.set_field(None);
                        self.dirty |= topic::VIEW;
                    }
                    Some(Field::WifiPassword) => {
                        self.set_field(None);
                        self.forget_password();
                        self.dirty |= topic::VIEW;
                    }
                    // Out of a folder first, as in Windows; the name typed so far is kept.
                    _ if self.st.start_folder.is_some() && self.at_hand() == Some(&What::Start) => self.open_start_folder(None),
                    // From the letters to all apps, and from there to the pins.
                    _ if self.st.start_all && self.at_hand() == Some(&What::Start) => {
                        let a = if self.st.start_letters { Act::Letters(false) } else { Act::AllApps(false) };
                        self.act(a, self.keyboard());
                    }
                    // One pulled away stays: only the cross and its island put it back.
                    _ if self.on.is_some() => self.let_be(),
                    _ if matches!(self.panel(), Some(What::Settings(_))) => self.close_settings(),
                    _ => self.close(true),
                }
                return;
            }
            _ if self.clips_key(k, ctrl) => return,
            VK_TAB => return self.step(if shift { -1 } else { 1 }),
            VK_UP | VK_DOWN if menu => return self.step(if k == VK_UP { -1 } else { 1 }),
            VK_UP | VK_DOWN if searching && self.focus.is_none() => {
                let n = self.st.results.len().min(crate::views::start::ROWS);
                if n > 0 {
                    self.st.selected = (self.st.selected + if k == VK_UP { n - 1 } else { 1 }) % n;
                    self.dirty |= topic::SEARCH;
                }
                return;
            }
            VK_RETURN if self.focus.is_none() => {
                if searching {
                    let hit = self.st.results.get(self.st.selected).cloned();
                    if let Some(h) = hit {
                        let admin = h.more.iter().find(|m| ctrl && matches!(m.2, Act::Admin(_))).map(|m| m.2.clone());
                        self.act(admin.unwrap_or(h.act), self.keyboard());
                    }
                } else if let Some(f) = self.st.field {
                    self.submit(f);
                } else if let Some(What::Welcome(n)) = self.at_hand() {
                    let next = if *n < 2 { Act::Open(What::Welcome(n + 1)) } else { Act::Close };
                    self.act(next, self.keyboard());
                }
                return;
            }
            VK_RETURN | VK_SPACE if self.focus.is_some() => return self.press_focus(false),
            VK_APPS | VK_F10 if (k == VK_APPS || shift) && !menu => return self.press_focus(true),
            _ => {}
        }
        if let (Some(f), None) = (self.st.field, self.focus) {
            if self.edit_key(f, k, ctrl, shift) {
                self.edited(f);
            }
            if !matches!(k, VK_UP | VK_DOWN) {
                return;
            }
        }
        match k {
            VK_LEFT | VK_RIGHT if self.nudge(if k == VK_LEFT { -0.05 } else { 0.05 }) => {}
            VK_UP | VK_DOWN if self.on_dial() && self.nudge(if k == VK_UP { -1.0 } else { 1.0 }) => {}
            VK_LEFT => self.go(-1.0, 0.0),
            VK_RIGHT => self.go(1.0, 0.0),
            VK_UP => self.go(0.0, -1.0),
            VK_DOWN => self.go(0.0, 1.0),
            _ => {}
        }
    }
    fn on_dial(&self) -> bool {
        self.focus.is_some_and(|(w, slot, p)| self.index(w).and_then(|n| self.screens[n].spot(slot, p)).is_some_and(|s| matches!(s.0.act, Act::Dial(_))))
    }
    /// An action started from the keyboard happens on the open panel.
    pub fn keyboard(&self) -> At {
        let on = self.on.and_then(|id| self.loose(id));
        let monitor = on.map(|l| l.monitor).or(self.shown.panel.as_ref().map(|p| p.monitor)).unwrap_or(self.st.monitor);
        let slot = on.map_or(Slot::Pop, |l| Slot::Loose(l.id));
        let r = self.screens.iter().find(|s| s.m.id == monitor).and_then(|s| s.island(Island::Pill)).unwrap_or_default();
        At { monitor, slot, from: r, x: r.cx(), y: r.y }
    }
    /// The surface that has the keyboard.
    pub fn front(&self) -> Option<(usize, Slot)> {
        if let (None, Some(l)) = (&self.shown.menu, self.on.and_then(|id| self.loose(id))) {
            return Some((self.screens.iter().position(|s| s.m.id == l.monitor)?, Slot::Loose(l.id)));
        }
        let p = self.shown.menu.as_ref().or(self.shown.panel.as_ref())?;
        let n = self.screens.iter().position(|s| s.m.id == p.monitor)?;
        let slot = [Slot::Menu, Slot::Sheet, Slot::Pop].into_iter().find(|s| self.screens[n].surface(*s).is_some());
        Some((n, slot.or_else(|| crate::overlay::grows_from(&self.st, &p.what).map(Slot::Bar))?))
    }
    /// Move the focus along the reading order.
    fn step(&mut self, by: isize) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all = s.page.order();
        if all.is_empty() {
            return;
        }
        let now = self.focus.filter(|f| f.1 == slot).and_then(|f| all.iter().position(|p| *p == f.2));
        let next = match now {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            // From a field to what comes after it.
            None => {
                let field = self.st.field.and_then(|f| all.iter().position(|p| matches!(s.page.spot(*p).map(|s| &s.act), Some(Act::Field(g)) if *g == f)));
                field.map_or(0, |i| (i + 1) % all.len())
            }
        };
        self.focus_on(n, slot, all[next]);
    }
    /// Move the focus to the nearest place in a direction.
    fn go(&mut self, dx: f32, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all: Vec<(Place, Rect)> = s.page.order().into_iter().filter_map(|p| Some((p, s.page.place(p)?))).collect();
        let here = match self.focus.filter(|f| f.1 == slot).and_then(|f| s.page.place(f.2)) {
            Some(r) => r,
            None => match self.st.field.and_then(|f| s.page.edit(f)) {
                Some((r, _)) => r,
                None => return self.step(1),
            },
        };
        let best = all
            .into_iter()
            .filter_map(|(p, r)| {
                let (ox, oy) = (r.cx() - here.cx(), r.cy() - here.cy());
                let (along, across) = if dx != 0.0 { (ox * dx, (oy.abs() - (r.h + here.h) / 2.0).max(0.0)) } else { (oy * dy, (ox.abs() - (r.w + here.w) / 2.0).max(0.0)) };
                let edge = if dx != 0.0 { along - (r.w + here.w) / 2.0 } else { along - (r.h + here.h) / 2.0 };
                (edge > -4.0 && along > 1.0).then(|| (p, edge.max(0.0) + across * 3.0 + if dx != 0.0 { oy.abs() } else { ox.abs() } * 0.2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((p, _)) = best {
            self.focus_on(n, slot, p);
        }
    }
    fn focus_on(&mut self, n: usize, slot: Slot, p: Place) {
        let act = self.screens[n].spot(slot, p).map(|s| s.0.act.clone());
        if let Some(Act::Field(f)) = act {
            // A field shows its own caret.
            self.show_focus(None);
            self.set_field(Some(f));
            return;
        }
        if self.st.field.is_some() && self.st.field != self.home_field() {
            self.set_field(None);
        }
        self.show_focus(Some((self.screens[n].input, slot, p)));
    }
    pub fn show_focus(&mut self, f: Option<(isize, Slot, Place)>) {
        if f.is_none() && self.focus.is_none() {
            return;
        }
        if let Some((w, slot, _)) = self.focus.filter(|o| f.is_none_or(|n| (n.0, n.1) != (o.0, o.1))) {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), None));
            }
        }
        self.focus = f;
        if let Some((w, slot, p)) = f {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), Some(p)));
                self.focus_name = self.screens[n].spot(slot, p).map(|s| s.0.label.clone()).unwrap_or_default();
            }
        }
        crate::uia::focused(self);
    }
    fn press_focus(&mut self, menu: bool) {
        let Some((w, slot, p)) = self.focus else { return };
        let Some(n) = self.index(w) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, p).map(|(s, r)| (s.clone(), r)) else { return };
        // Shift+F10 opens the normal menu, never the Shift+right click action (End task).
        let act = if menu { s.alt } else { s.act };
        let (x, y) = if matches!(act, Act::Tray(_) | Act::TrayMenu(_)) { r.center_point() } else { (r.x, r.bottom()) };
        self.act(act, At { monitor: self.screens[n].m.id, slot, from: r, x, y });
    }
    /// The wheels for the timer or the alarm come out under its field.
    fn open_dial(&mut self, alarm: bool) {
        if self.st.dial.is_some_and(|d| d.alarm == alarm) {
            return;
        }
        // The alarm starts from the next five minutes, the timer from five.
        let next = (util::local_now().rem_euclid(86400) / 300 + 1) * 300 % 86400;
        self.st.dial = Some(Dial::new(alarm, if alarm { next } else { 300 }));
        self.edited(if alarm { Field::Alarm } else { Field::Timer });
        self.dirty |= topic::VIEW;
    }
    /// `alarm`: only the wheels of the alarm, or of the timer.
    pub fn close_dial(&mut self, alarm: Option<bool>) {
        if self.st.dial.is_none_or(|d| alarm.is_some_and(|a| a != d.alarm)) {
            return;
        }
        self.st.dial = None;
        self.cancel(Tick::Dial);
        if matches!(self.st.field, Some(Field::Timer | Field::Alarm)) {
            self.set_field(None);
        }
        self.dirty |= topic::VIEW;
    }
    fn turn_dial(&mut self, i: usize, by: i64) {
        if let Some(d) = &mut self.st.dial {
            d.turn(i, by);
        }
        self.dial_by_hand();
    }
    /// The wheels were turned: what was typed before no longer counts.
    fn dial_by_hand(&mut self) {
        let Some(d) = self.st.dial else { return };
        self.st.drafts.insert(if d.alarm { Field::Alarm } else { Field::Timer }, TextBox::default());
        self.dirty |= topic::EDIT;
        self.roll_dial();
    }
    pub fn roll_dial(&mut self) {
        let Some(d) = &mut self.st.dial else { return };
        if self.motion.reduced {
            d.at = d.to;
        }
        if d.step() {
            self.frame(Tick::Dial);
        }
        self.dirty |= topic::TIMER;
    }
    /// Arrow keys on a slider change it, and turn a wheel of the timer.
    fn nudge(&mut self, by: f32) -> bool {
        let Some((w, slot, p)) = self.focus else { return false };
        let Some(n) = self.index(w) else { return false };
        if let Some(Act::Dial(i)) = self.screens[n].spot(slot, p).map(|s| s.0.act.clone()) {
            self.turn_dial(i, by.signum() as i64);
            return true;
        }
        let Some((Act::Slide(s), v)) = self.screens[n].spot(slot, p).map(|(s, _)| (s.act.clone(), s.value)) else { return false };
        self.slide_to(&s, (v + by).clamp(0.0, 1.0));
        self.slide_end(&s);
        true
    }
    /// After repainting: places have new numbers or are gone, and pages may be new.
    pub fn check_focus(&mut self) {
        // A list changed under its chrome: a place kept by number would be another control.
        let swapped: Vec<(isize, Slot)> = self.screens.iter_mut().flat_map(|s| s.swapped().into_iter().map(move |slot| (s.input, slot))).collect();
        if let Some((w, slot, p)) = self.focus.filter(|f| swapped.contains(&(f.0, f.1))) {
            // The tab that was pressed is still there, and the keyboard goes on from it.
            let name = self.index(w).and_then(|n| self.screens[n].spot(slot, p)).map(|s| s.0.label.as_str());
            if name != Some(self.focus_name.as_str()) {
                self.show_focus(None);
            }
        }
        if self.hover.is_some_and(|h| swapped.contains(&(h.0, h.1))) {
            self.hover = None;
        }
        if std::mem::take(&mut self.focus_tray) && self.at_hand() == Some(&What::Quick(Quick::Main)) && self.shown.menu.is_none() {
            if let Some((n, slot)) = self.front() {
                let p = self.screens[n].surface(slot).and_then(|s| first_tray(s.page.order().into_iter().filter_map(|p| Some((p, &s.page.spot(p)?.act)))));
                if let Some(p) = p {
                    self.focus_on(n, slot, p);
                }
            }
        } else if let Some((w, slot, p)) = self.focus {
            let there = self.index(w).is_some_and(|n| self.screens[n].spot(slot, p).is_some());
            self.show_focus(there.then_some((w, slot, p)));
        }
        if let (Some((w, x, y)), Grab::None) = (self.pointer, &self.grab) {
            if let Some(n) = self.index(w) {
                let over = self.hover;
                let hit = self.screens[n].hit(&self.st, x, y).map(|(s, p)| (w, s, p));
                if hit == over {
                    if let Some((_, slot, place)) = over {
                        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
                    }
                } else {
                    self.point(n, Some((x, y)));
                }
            }
        }
        if self.st.field.is_some() {
            if let Some((n, slot)) = self.front() {
                let s = &self.screens[n];
                if let Some(r) = s.surface(slot).and_then(|f| Some(f.page.caret()?.offset(f.rect.x, f.rect.y))) {
                    let r = crate::surface::px(r, s.scale);
                    win::caret(s.input, r.x as i32 - s.input_bounds.0, r.y as i32 - s.input_bounds.1, r.h as i32);
                }
            }
        }
    }

    // Keys pressed anywhere, from the hook.

    pub fn key(&mut self, k: keys::Key) {
        use keys::Key;
        let toggle = |a: &mut App, w: What| {
            if a.on.is_some() && a.on == a.loose_as(&w) {
                a.let_be()
            } else if a.panel() == Some(&w) && !a.soft {
                a.close(true)
            } else {
                a.open(w, Some(a.here()), None)
            }
        };
        match k {
            Key::Win => {
                if self.shown.panel.is_some() && !self.soft && !self.settings_idle() && self.panel() != Some(&What::Start) {
                    self.close(true)
                } else {
                    toggle(self, What::Start)
                }
            }
            Key::Search => toggle(self, What::Start),
            Key::Clips => toggle(self, What::Clips),
            // At once: what is open at the moment may be what is wanted in the picture.
            Key::Snip => self.snip(Duration::ZERO),
            Key::Quick => toggle(self, What::Quick(Quick::Main)),
            Key::Notifications => toggle(self, What::Home),
            Key::Tray => {
                self.open(What::Quick(Quick::Main), Some(self.here()), None);
                // The icons only have places once Quick settings has been painted.
                self.focus_tray = true;
            }
            Key::App(n, new) => {
                // Counted along the bar of the main screen, whatever the others show.
                let at = At { monitor: self.st.main, ..self.keyboard() };
                if let Some(id) = self.st.tasks_on(at.monitor).get(n).map(|t| t.id.clone()) {
                    self.act(if new { Act::NewWindow(id) } else { Act::App(id) }, at);
                }
            }
            Key::VolumeUp => self.volume(2),
            Key::VolumeDown => self.volume(-2),
            Key::Mute => {
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.st.sound.muted ^= true;
                self.volume_shown();
            }
            Key::Switch(back) => {
                if self.st.switch.is_empty() {
                    self.windows();
                    self.switch_all = self.st.wins.iter().map(|w| w.hwnd).collect();
                    self.st.switch = self.switch_all.clone();
                    self.st.selected = 0;
                    self.st.drafts.remove(&Field::Filter);
                    // A quick press switches at once, without showing anything.
                    self.after(Tick::Switcher, 90);
                }
                self.choose(if back { -1 } else { 1 });
            }
            Key::SwitchKey(k) => self.switch_key(VIRTUAL_KEY(k)),
            // Win+Space: with two layouts straight to the other one. With more, the list of them in the middle of the
            // screen, to go through with Space, the arrows or the wheel, and to choose from with Enter or a click.
            Key::Layouts(back) => {
                let by = if back { -1 } else { 1 };
                if self.panel() == Some(&What::Picker) {
                    self.picks_held += 1;
                    return self.move_pick(by);
                }
                let all = smooth_platform::keyboard::all();
                if all.len() > 2 {
                    return self.open_picker(all, by);
                }
                let now = self.st.layout_pick.or(self.st.layout.as_ref().map(|l| l.hkl));
                if let Some(h) = smooth_platform::keyboard::after(now, back) {
                    smooth_platform::keyboard::choose(h);
                    self.st.layout_pick = Some(h);
                }
                self.dirty |= topic::KEYBOARD;
            }
            Key::LayoutsDone => {
                if self.panel() == Some(&What::Picker) {
                    // Space pressed again and again with Win held: letting go chooses, as with Alt+Tab.
                    if std::mem::take(&mut self.picks_held) > 1 {
                        self.commit_pick();
                    }
                } else {
                    self.st.layout_pick = None;
                }
                self.dirty |= topic::KEYBOARD;
            }
            Key::MicMute => {
                self.act(Act::MuteMic, self.keyboard());
                let title = if self.st.sound.mic_muted { tr("Microphone is off") } else { tr("Microphone is on") };
                self.say(title, "Win+Alt+K");
            }
            Key::Sound => toggle(self, What::Quick(Quick::Sound)),
            Key::Recorded(bits) => self.recorded(bits),
            Key::Own(i) => {
                use smooth_core::shortcut::Action as A;
                let Some(a) = self.st.binds.get(i).copied() else { return };
                match a {
                    A::Start => toggle(self, What::Start),
                    A::Home => toggle(self, What::Home),
                    A::Quick => toggle(self, What::Quick(Quick::Main)),
                    A::Games => toggle(self, What::Widget(Island::Games)),
                    A::Resources => toggle(self, What::Widget(Island::System)),
                    A::Calendar => toggle(self, What::Calendar),
                    A::Clock => toggle(self, What::Clock),
                    A::Weather => toggle(self, What::Weather),
                    A::Clips => toggle(self, What::Clips),
                    A::Sound => toggle(self, What::Quick(Quick::Sound)),
                    A::Layouts => toggle(self, What::Layouts),
                    A::Tray => self.key(Key::Tray),
                    A::Mic => {
                        self.act(Act::MuteMic, self.keyboard());
                        let title = if self.st.sound.mic_muted { tr("Microphone is off") } else { tr("Microphone is on") };
                        let keys = self.st.cfg.shortcuts.get(a).map(|c| c.shown()).unwrap_or_default();
                        self.say(title, &keys);
                    }
                    A::Panels => self.set(|c| c.bar.tuck_all()),
                    A::PanelsPin => {
                        let on = !self.st.cfg.bar.pinned();
                        self.set(|c| c.bar.pin(on));
                    }
                    A::EdgeBottom => self.tuck(Rim::Bottom),
                    A::EdgeTop => self.tuck(Rim::Top),
                    A::EdgeLeft => self.tuck(Rim::Left),
                    A::EdgeRight => self.tuck(Rim::Right),
                    A::PlayPause => self.act(Act::Media(smooth_platform::media::Cmd::Toggle), self.keyboard()),
                    A::NextTrack => self.act(Act::Media(smooth_platform::media::Cmd::Next), self.keyboard()),
                    A::PrevTrack => self.act(Act::Media(smooth_platform::media::Cmd::Prev), self.keyboard()),
                    A::Settings => self.act(Act::App(SETTINGS.into()), self.keyboard()),
                }
            }
            Key::SwitchDone => {
                let to = self.st.switch.get(self.st.selected).copied();
                self.end_switch();
                if let Some(h) = to {
                    wins::activate(h);
                }
            }
        }
    }
    /// The layouts in the middle of the screen, the one after the layout in use chosen.
    fn open_picker(&mut self, all: Vec<smooth_platform::keyboard::Layout>, by: isize) {
        let now = self.st.layout.as_ref().map(|l| l.hkl).or_else(|| smooth_platform::keyboard::current().map(|l| l.hkl));
        let n = all.len() as isize;
        let i = all.iter().position(|l| Some(l.hkl) == now).map_or(0, |i| (i as isize + by).rem_euclid(n) as usize);
        self.st.layout_pick = Some(all[i].hkl);
        self.st.layouts = all;
        // Before the picker takes the keys.
        self.layout_for = smooth_platform::keyboard::target();
        self.picks_held = 1;
        self.show_picker(false);
    }
    fn show_picker(&mut self, add: bool) {
        self.st.drafts.insert(Field::Language, TextBox::default());
        (self.st.layout_add, self.st.language_at, self.st.language_from) = (add, 0, 0);
        self.open(What::Picker, Some(self.here()), None);
        self.set_field(Some(Field::Language));
        self.dirty |= topic::KEYBOARD;
    }
    /// The picker with every layout there is, to find one by name and add it.
    pub fn find_language(&mut self) {
        self.st.layouts = smooth_platform::keyboard::all();
        // From the settings or the list on the bar the keys are ours already: whoever had them before gets the layout.
        self.layout_for = if self.before != 0 { self.before } else { smooth_platform::keyboard::target() };
        self.picks_held = 0;
        self.want_languages();
        self.show_picker(true);
    }
    fn want_languages(&mut self) {
        if self.st.languages.is_empty() {
            crate::jobs::languages(&self.link);
        }
    }
    /// What was found and chosen: switched to when it is in use, else added first.
    pub fn commit_language(&mut self, i: usize) {
        use crate::views::hints::Found;
        match crate::views::hints::found(&self.st).into_iter().nth(i) {
            Some(Found::Have(l)) => {
                self.st.layout_pick = Some(l.hkl);
                self.commit_pick();
            }
            Some(Found::Add(k)) => {
                let k = k.clone();
                let window = std::mem::take(&mut self.layout_for);
                self.close(true);
                self.say(tr("Adding a layout…"), &k.local);
                crate::jobs::add_layout(&self.link, k, window);
            }
            None => {}
        }
    }
    /// Another layout chosen in the picker, not switched to yet.
    pub fn move_pick(&mut self, by: isize) {
        if crate::views::hints::searching(&self.st) {
            let n = crate::views::hints::found(&self.st).len();
            if n > 0 {
                let i = (self.st.language_at as isize + by).rem_euclid(n as isize) as usize;
                self.st.language_at = i;
                // As little as it takes to see it.
                let most = crate::views::hints::FOUND;
                self.st.language_from = self.st.language_from.clamp((i + 1).saturating_sub(most), i);
                self.dirty |= topic::VIEW;
            }
            return;
        }
        let v = &self.st.layouts;
        if v.is_empty() {
            return;
        }
        let n = v.len() as isize;
        let i = v.iter().position(|l| Some(l.hkl) == self.st.layout_pick).map_or(0, |i| (i as isize + by).rem_euclid(n) as usize);
        self.st.layout_pick = Some(v[i].hkl);
        self.dirty |= topic::VIEW | topic::KEYBOARD;
    }
    /// Switches to the layout chosen in the picker, in the window that had the keys, and closes it.
    pub fn commit_pick(&mut self) {
        let to = self.st.layout_pick.take();
        let window = std::mem::take(&mut self.layout_for);
        if self.panel() == Some(&What::Picker) {
            self.close(true);
        }
        if let Some(h) = to {
            smooth_platform::keyboard::choose_for(window, h);
        }
        self.dirty |= topic::KEYBOARD;
    }
    fn picker_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        if crate::views::hints::searching(&self.st) {
            match k {
                // First what was typed goes, then the picker.
                VK_ESCAPE if !self.st.draft(Field::Language).is_empty() => {
                    self.st.drafts.insert(Field::Language, TextBox::default());
                    self.dirty |= topic::EDIT;
                    self.edited(Field::Language);
                }
                VK_ESCAPE => self.close(true),
                VK_RETURN => self.commit_language(self.st.language_at),
                VK_UP => self.move_pick(-1),
                VK_DOWN => self.move_pick(1),
                VK_TAB => self.move_pick(if shift { -1 } else { 1 }),
                _ => {
                    if self.edit_key(Field::Language, k, ctrl, shift) {
                        self.edited(Field::Language);
                    }
                }
            }
            return;
        }
        let last = self.st.layouts.len().saturating_sub(1) as isize;
        let at = self.st.layouts.iter().position(|l| Some(l.hkl) == self.st.layout_pick).unwrap_or(0) as isize;
        match k {
            VK_ESCAPE => self.close(true),
            VK_RETURN => self.commit_pick(),
            VK_UP | VK_LEFT => self.move_pick(-1),
            VK_DOWN | VK_RIGHT => self.move_pick(1),
            VK_TAB | VK_SPACE => self.move_pick(if shift { -1 } else { 1 }),
            VK_HOME => self.move_pick(-at),
            VK_END => self.move_pick(last - at),
            VIRTUAL_KEY(0x31..=0x39) | VIRTUAL_KEY(0x61..=0x69) => {
                let i = (k.0 - if k.0 >= 0x61 { 0x61 } else { 0x31 }) as usize;
                if let Some(h) = self.st.layouts.get(i).map(|l| l.hkl) {
                    self.st.layout_pick = Some(h);
                    self.commit_pick();
                }
            }
            // Pasting a name is a search too.
            _ if ctrl => {
                if self.edit_key(Field::Language, k, ctrl, shift) {
                    self.edited(Field::Language);
                }
            }
            _ => {}
        }
    }
    fn choose(&mut self, by: isize) {
        let n = self.st.switch.len();
        if n > 0 {
            self.st.selected = (self.st.selected as isize + by).rem_euclid(n as isize) as usize;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_switcher(&mut self) {
        if keys::SWITCHING.load(Relaxed) && !self.switch_all.is_empty() {
            self.open(What::Switcher, Some(self.here()), None);
        }
    }
    pub fn end_switch(&mut self) {
        self.cancel(Tick::Switcher);
        keys::SWITCHING.store(false, Relaxed);
        self.st.switch.clear();
        self.switch_all.clear();
        if self.panel() == Some(&What::Switcher) {
            self.close(false);
        }
    }
    fn switch_key(&mut self, k: VIRTUAL_KEY) {
        let filter = !self.st.draft(Field::Filter).is_empty();
        match k {
            VK_ESCAPE => return self.end_switch(),
            VK_LEFT => return self.choose(-1),
            VK_RIGHT => return self.choose(1),
            VK_UP | VK_DOWN => return self.go_switcher(if k == VK_UP { -1.0 } else { 1.0 }),
            VK_DELETE => {
                if let Some(h) = self.st.switch.get(self.st.selected).copied() {
                    wins::close(h);
                    self.st.switch.retain(|x| *x != h);
                    self.switch_all.retain(|x| *x != h);
                    self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                    self.dirty |= topic::VIEW;
                }
                return;
            }
            VK_RETURN => return self.key(keys::Key::SwitchDone),
            VIRTUAL_KEY(0x31..=0x39) if !filter => {
                let i = (k.0 - VK_1.0) as usize;
                if i < self.st.switch.len() {
                    self.st.selected = i;
                    self.key(keys::Key::SwitchDone);
                }
                return;
            }
            VK_BACK => self.st.drafts.entry(Field::Filter).or_default().delete(Move::Left),
            _ => {
                let c = unsafe { char::from_u32(MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) & 0xffff) };
                let Some(c) = c.filter(|c| c.is_alphanumeric() || *c == ' ') else { return };
                self.st.drafts.entry(Field::Filter).or_default().insert(&c.to_lowercase().to_string());
            }
        }
        self.filter_switcher();
    }
    /// One row up or down.
    fn go_switcher(&mut self, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let Some(here) = s.page.out.spots.get(self.st.selected).map(|s| s.r) else { return };
        let best = s.page.out.spots.iter().enumerate().filter(|(_, s)| (s.r.y - here.y) * dy > 1.0).min_by(|a, b| {
            let d = |r: &Rect| (r.y - here.y).abs() * 10.0 + (r.cx() - here.cx()).abs();
            d(&a.1.r).total_cmp(&d(&b.1.r))
        });
        if let Some((i, _)) = best {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }
    fn filter_switcher(&mut self) {
        let q = self.st.draft(Field::Filter).trim().to_string();
        let st = &self.st;
        let fits = |h: &isize| {
            let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) else { return false };
            let app = st.owner.get(h).map(|o| st.app_name(o)).unwrap_or_default();
            q.is_empty() || smooth_core::search::score(&q, &app).max(smooth_core::search::score(&q, &w.title)).is_some()
        };
        let v: Vec<isize> = self.switch_all.iter().filter(|h| fits(h)).copied().collect();
        self.st.switch = v;
        self.st.selected = 0;
        self.dirty |= topic::VIEW | topic::EDIT;
        if self.waiting(Tick::Switcher) {
            self.later(Tick::Switcher, 0);
        }
    }

    /// Put a panel that opened by itself under the user's control.
    fn keep_open(&mut self, h: isize) {
        self.soft = false;
        self.cancel(Tick::Unhover);
        if !self.run.hands_off {
            win::focus(h);
        }
    }

    // Dragging from other programs.

    pub fn dragged(&mut self, h: isize, at: Option<(i32, i32)>) {
        let Some(n) = self.index(h) else { return };
        match at {
            Some((sx, sy)) => {
                self.last = (sx, sy);
                self.at_the_edge(n);
                let (x, y) = self.screens[n].desktop_point(sx, sy);
                let on_pill = matches!(self.screens[n].hit(&self.st, x, y), Some((Slot::Bar(Island::Pill), _)));
                if on_pill && self.shown.panel.is_none() && self.st.cfg.home.stash {
                    (self.st.tab, self.st.day) = (Tab::Stash, self.st.today());
                    if let (m, Some(r)) = (self.screens[n].m.id, self.screens[n].island(Island::Pill)) {
                        self.open_soft(What::Home, m, r);
                    }
                }
                self.cancel(Tick::Unhover);
            }
            None => self.after(Tick::Unhover, 350),
        }
    }
    pub fn dropped(&mut self, _h: isize, files: Vec<String>, text: Option<String>) {
        use smooth_core::stash::StashKind;
        if !files.is_empty() {
            self.keep(StashKind::Files(files));
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            self.keep(StashKind::Text(t));
        }
        self.after(Tick::Unhover, 1200);
    }
    /// Asked for by a screen reader.
    pub fn asked(&mut self, h: isize, id: usize, what: Ask) {
        let Some((slot, place)) = crate::uia::decode(id) else { return };
        let Some(n) = self.index(h) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        match (what, &s.act) {
            (Ask::Focus, _) => self.focus_on(n, slot, place),
            (Ask::Value(v), Act::Slide(x)) => {
                self.slide_to(x, v);
                self.slide_end(x);
            }
            (Ask::Text(t), Act::Field(f)) => {
                self.set_field(Some(*f));
                self.st.drafts.insert(*f, TextBox::new(&t));
                self.dirty |= topic::EDIT;
                self.edited(*f);
            }
            _ => self.act(s.act, At { monitor: self.screens[n].m.id, slot, from: r, x: r.x, y: r.bottom() }),
        }
    }

    /// Beside the pointer, far enough for its shadow not to change the colour being picked.
    pub fn cursor_tip(&mut self, text: String, x: i32, y: i32) {
        let id = util::monitor_at(x, y);
        let Some(s) = self.screens.iter().find(|s| s.m.id == id) else { return };
        let (ux, uy) = s.point(x - s.m.x, y - s.m.y);
        let side = if ux + 180.0 > s.ctx.w { -90.0 } else { 90.0 };
        self.shown.picker = Some(Panel { what: What::Tip(text), monitor: id, from: rect(ux + side - 20.0, uy + 10.0, 40.0, 20.0) });
        self.dirty |= topic::VIEW;
    }
}

fn first_tray<'a>(mut spots: impl Iterator<Item = (Place, &'a Act)>) -> Option<Place> {
    spots.find_map(|(p, a)| matches!(a, Act::Tray(_)).then_some(p))
}

fn pointer_moved(origin: &mut Option<(i32, i32)>, at: (i32, i32)) -> bool {
    match *origin {
        Some(start) if (at.0 - start.0).abs().max((at.1 - start.1).abs()) <= 4 => false,
        Some(_) => {
            *origin = None;
            true
        }
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_b_skips_controls_and_hidden_icons() {
        let controls = [(Place::Chrome(0), &Act::Wifi(true))];
        assert_eq!(first_tray(controls.into_iter()), None);
        let icons = [(Place::Chrome(1), &Act::Tray(3)), (Place::Chrome(2), &Act::Tray(6))];
        assert_eq!(first_tray(controls.into_iter().chain(icons)), Some(Place::Chrome(1)));
    }

    #[test]
    fn switcher_ignores_still_cursor_until_it_moves() {
        let mut origin = Some((500, 300));
        assert!(!pointer_moved(&mut origin, (500, 300)));
        assert!(!pointer_moved(&mut origin, (504, 297)));
        assert_eq!(origin, Some((500, 300)));
        assert!(pointer_moved(&mut origin, (505, 300)));
        assert_eq!(origin, None);
        assert!(pointer_moved(&mut origin, (500, 300)));
    }
}
