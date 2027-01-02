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
use smooth_core::config::{AlarmDial, Bar, Island, LiquidPreset, Rim};
use smooth_core::edit::{Move, TextBox};
use smooth_core::i18n::tr;
use smooth_core::layout::{drop_index, move_item};
use smooth_core::sign::SignLook;
use smooth_core::{rect, Rect};
use smooth_platform::{audio, clipboard, keys, util, wins};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What the held mouse button is doing. Screens are given by their input window.
pub enum Grab {
    None,
    /// An end of the programs on the bar.
    AppsEdge {
        right: bool,
    },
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
    /// An icon of the tray, by its key: whether it was taken from the bar, and what happens when it is let go now.
    Tray {
        key: String,
        bar: bool,
        to: TrayTo,
    },
    /// The list of notifications held by its heading: where the pointer was, and whether it is over its other place,
    /// once it has moved.
    Notes {
        x: f32,
        y: f32,
        over: Option<bool>,
    },
    /// A pin of Start being moved, on this surface; what and where are in the state.
    StartPin(Slot),
    Island(Island),
    /// One of those put together, while it is still among them: whose island that is, which one it is, and how far
    /// from its middle it is held.
    Part {
        host: Island,
        i: Island,
        off: f32,
    },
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

/// Whether a pointer is so far out of an island that what it holds comes out: a little farther than where letting go
/// would put it back in.
fn leaves(r: Rect, down: bool, x: f32, y: f32) -> bool {
    let (along, from, to, across, thick) = if down { (y, r.y, r.bottom(), x - r.cx(), r.w) } else { (x, r.x, r.right(), y - r.cy(), r.h) };
    across.abs() > thick * 0.8 || along < from - 20.0 || along > to + 20.0
}
/// The order of islands in one, each with its length, while the middle of one of them is held at `at`: where its place
/// would be the nearest. It does not depend on the order there is now, so nothing trembles between two places.
fn placed(all: &[(Island, f32)], i: Island, at: f32) -> Vec<Island> {
    let own = all.iter().find(|p| p.0 == i).map_or(0.0, |p| p.1);
    let mut order: Vec<Island> = all.iter().map(|p| p.0).filter(|p| *p != i).collect();
    let mut start = 0.0;
    let mut best = (0, f32::MAX);
    for (k, w) in all.iter().filter(|p| p.0 != i).map(|p| p.1).chain([0.0]).enumerate() {
        let far = (start + own / 2.0 - at).abs();
        if far < best.1 {
            best = (k, far);
        }
        start += w;
    }
    order.insert(best.0, i);
    order
}
/// How long an icon is held still, in milliseconds, before the row is torn there.
const TEAR: u64 = 420;
/// How near an island in the hand comes to one of the places of an edge to be drawn to it.
const PULL: f32 = 16.0;
/// A neighbour draws it from further than the places of the edge do, and comes before them.
const BESIDE: f32 = 26.0;
/// Pointer travel that turns a click into a drag.
const APP_DRAG: f32 = 5.0;
const ISLAND_DRAG: f32 = 9.0;
const TAKE_DRAG: f32 = 6.0;
/// What happens to an icon of the tray that is let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayTo {
    Stay,
    /// It stays on the island it is on, and only changes places with the others there.
    Bar,
    /// It alone goes into that island, in front of what is there or after it.
    Into(Island, bool),
    /// It gets an island of its own here, at this edge of the screen.
    Alone(smooth_core::config::Rim),
    Off,
}
/// `over` is the island under the pointer and which half of it, `own` the one this icon is on, if it is pinned.
/// `edge` is the edge of the screen it is at.
fn tray_to(over: Option<(Island, bool)>, own: Option<Island>, edge: Option<smooth_core::config::Rim>, panel: bool, from_bar: bool) -> TrayTo {
    match over {
        _ if panel && from_bar => TrayTo::Off,
        _ if panel => TrayTo::Stay,
        Some((i, _)) if own == Some(i) => TrayTo::Bar,
        // The row of programs takes nothing in: beside it then.
        Some((Island::Apps, _)) => TrayTo::Alone(edge.unwrap_or_default()),
        Some((i, first)) => TrayTo::Into(i, first),
        None => match edge {
            Some(r) => TrayTo::Alone(r),
            None if from_bar => TrayTo::Off,
            None => TrayTo::Stay,
        },
    }
}
/// The edge a place is at, if it is at one. In a corner that of the bar comes first.
fn edge_at(ctx: crate::ui::Ctx, own: smooth_core::config::Rim, x: f32, y: f32) -> Option<smooth_core::config::Rim> {
    use smooth_core::config::Rim;
    let far = |r: Rim| match r {
        Rim::Bottom => ctx.h - y,
        Rim::Top => y,
        Rim::Left => x,
        Rim::Right => ctx.w - x,
    };
    let near = |r: &Rim| far(*r) < crate::layout::STRIP;
    Some(own).filter(near).or_else(|| Rim::ALL.iter().copied().filter(near).min_by(|a, b| far(*a).total_cmp(&far(*b))))
}
/// Where along the bar an icon gets an island of its own: between the two it was let go at, or where there is room
/// right there. Over an island it goes to the nearer end of it.
fn tray_gap(all: &[(f32, f32)], x: f32) -> f32 {
    let x = match all.iter().find(|s| x >= s.0 && x <= s.1) {
        Some((a, b)) if x < (a + b) / 2.0 => a - 1.0,
        Some((_, b)) => b + 1.0,
        None => x,
    };
    let left = all.iter().map(|s| s.1).filter(|b| *b <= x).fold(f32::NEG_INFINITY, f32::max);
    let right = all.iter().map(|s| s.0).filter(|a| *a >= x).fold(f32::INFINITY, f32::min);
    if right - left < 48.0 {
        (left + right) / 2.0
    } else {
        x
    }
}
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
            Ev::Ime(i) => self.ime(i),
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
                        if let Some(d) = crate::views::start::lift(&self.st, &key) {
                            self.st.start_drag = Some(StartDrag { at: (x, y), ..d });
                            self.grab = Grab::StartPin(slot);
                            self.drag_start(n, slot, x, y);
                        }
                    }
                    (s, Some(key)) if far > APP_DRAG && key.starts_with(crate::views::quick::TRAY) => {
                        let (slot, place) = (*s, *place);
                        self.hide_tip();
                        self.feel(n, slot, place, None);
                        self.grab = Grab::Tray { key: key[crate::views::quick::TRAY.len()..].to_string(), bar: matches!(slot, Slot::Bar(_)), to: TrayTo::Stay };
                        self.drag_tray(n, x, y);
                    }
                    // Out of the panel of the three dots, or our settings, which are in the row by themselves at first.
                    (s, Some(key)) if far > APP_DRAG && (self.is_more(n, *s) || key == SETTINGS && *s == Slot::Bar(Island::Apps) && !self.st.pins().contains(&key)) => {
                        let (slot, place) = (*s, *place);
                        self.hide_tip();
                        self.feel(n, slot, place, None);
                        self.pull_app(n, &key, x, y);
                        self.grab = Grab::App(key, h);
                    }
                    (Slot::Bar(Island::Apps), Some(key)) if far > APP_DRAG => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Apps), place, None);
                        self.grab = Grab::App(key, h);
                        self.drag_app(n, x, y);
                    }
                    // A countdown pulled out of the pill is an island of its own from there on.
                    (Slot::Bar(Island::Pill), Some(key)) if far > ISLAND_DRAG && key.starts_with("count:") && self.is_island(n, Slot::Bar(Island::Pill)) => {
                        let place = *place;
                        let Some(i) = Island::COUNTS.into_iter().find(|i| key == crate::views::bar::count_key(*i)) else { return };
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Pill), place, None);
                        self.clear_the_way();
                        self.stand_still(n, None);
                        self.set(|c| c.bar.pull_out(i));
                        self.grip = None;
                        self.grab = Grab::Island(i);
                        self.drag_island(n, i, x, y);
                    }
                    (Slot::Bar(host), Some(key)) if far > ISLAND_DRAG && self.is_island(n, Slot::Bar(*host)) && key.starts_with("part:") => {
                        let (host, place) = (*host, *place);
                        let (px, py) = (*px, *py);
                        if let Some((i, r)) = self.screens[n].parts(&self.st, host).into_iter().find(|p| key == crate::views::bar::part_key(p.0)) {
                            self.hide_tip();
                            self.squeeze(n, Slot::Bar(host), false);
                            self.feel(n, Slot::Bar(host), place, None);
                            self.clear_the_way();
                            self.grip = Some(Grip::at(r, px, py));
                            let off = if self.st.cfg.bar.upright(host) { py - r.cy() } else { px - r.cx() };
                            self.st.part = Some(i);
                            self.dirty = topic::ALL;
                            self.grab = Grab::Part { host, i, off };
                            self.drag_part(n, host, i, off, x, y);
                            return;
                        }
                        // Beside the clock without having been put there: that is its place until it is pulled out.
                        let inside = !self.st.cfg.bar.order.contains(&Island::Layout);
                        let Some(i) = Some(Island::Layout).filter(|p| inside && key == crate::views::bar::part_key(*p)) else { return };
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(host), false);
                        self.feel(n, Slot::Bar(host), place, None);
                        self.clear_the_way();
                        self.stand_still(n, None);
                        self.set(|c| c.bar.layout_apart(true));
                        self.grip = None;
                        self.grab = Grab::Island(i);
                        self.drag_island(n, i, x, y);
                    }
                    (Slot::Bar(i), None) if far > ISLAND_DRAG && self.is_island(n, Slot::Bar(*i)) => {
                        let i = *i;
                        let place = *place;
                        self.grip = self.screens[n].island(i).map(|r| Grip::at(r, *px, *py));
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(i), false);
                        self.feel(n, Slot::Bar(i), place, None);
                        self.clear_the_way();
                        self.stand_still(n, Some(i));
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
                        self.shown.cargo = Some(Cargo { win, icon: None, at: self.last, grip: (px - r.x, py - r.y), home, to: None, notes: None, aim: None });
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
                self.place_caret(n, slot, f, (x, y), true);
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
            Grab::App(..) => {
                self.drag_app(n, x, y);
                // Held still away from its place, it tears the row there.
                if (sx - self.rested.0).abs().max((sy - self.rested.1).abs()) > 3 {
                    self.rested = (sx, sy);
                    self.later(Tick::Tear, TEAR);
                }
            }
            Grab::Tray { .. } => self.drag_tray(n, x, y),
            Grab::Notes { x: px, y: py, over } => {
                if over.is_some() || (x - px).hypot(y - py) > APP_DRAG {
                    self.drag_notes(n, x, y);
                }
            }
            Grab::StartPin(slot) => {
                let slot = *slot;
                self.drag_start(n, slot, x, y);
            }
            Grab::Island(i) => {
                let i = *i;
                self.drag_island(n, i, x, y);
            }
            Grab::Part { host, i, off } => {
                let (host, i, off) = (*host, *i, *off);
                self.drag_part(n, host, i, off, x, y);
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
            Grab::AppsEdge { right } => {
                let right = *right;
                let Some(r) = self.screens[n].island(Island::Apps) else { return };
                let id = self.screens[n].m.id;
                let out = if right { x - r.right() } else { r.x - x } / crate::views::bar::slot_on(&self.st, id);
                let (all, now) = (self.st.tasks_on(id).len(), self.screens[n].ctx.apps);
                let Some(k) = pulled_to(out, now, all, self.st.cfg.bar.apps_most as usize) else { return };
                let (wide, most) = (k as u8, k as u8);
                if (wide, most) != (self.st.cfg.bar.apps_wide, self.st.cfg.bar.apps_most) {
                    self.set(move |c| (c.bar.apps_wide, c.bar.apps_most) = (wide, most));
                }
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
            crate::layout::share_of(crate::layout::room_at(&self.st, ctx, r), r)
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
        let Some(mut c) = self.shown.cargo.filter(|c| c.icon.is_none() && c.notes.is_none()) else { return };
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
        self.show_cargo(c);
    }
    fn show_cargo(&mut self, c: Cargo) {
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
        let near = hit.and_then(|h| if let Slot::Bar(i) = h.1 { Some(i) } else { None }).filter(|i| self.is_island(n, Slot::Bar(*i)) && crate::views::bar::has_handle(&self.st, *i));
        if near != self.st.near {
            self.st.near = near;
            self.dirty |= topic::VIEW;
        }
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
            Some(crate::ui::Spot { act: Act::ResizeShelf | Act::ResizeApps(_), .. }) => win::Pointer::Across,
            Some(crate::ui::Spot { act: Act::Open(What::Menu(Menu::Together(_))), .. }) => win::Pointer::All,
            Some(crate::ui::Spot { act: Act::Open(What::Menu(Menu::Isle(i))), .. }) if i.tray() => win::Pointer::All,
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
        self.cancel(Tick::Jumps);
        if app.is_some() {
            self.after(Tick::Jumps, 120);
        }
        // The islands on Start have a way of their own, and the button stays where it is.
        let own = |k: &Option<String>| k.as_ref().is_some_and(|k| k.starts_with(crate::views::bar::START));
        let (mine, was_mine) = (own(&app), own(&old));
        if mine {
            let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.sail(cx));
        } else if was_mine {
            for s in &mut self.screens {
                let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.calm(cx));
            }
        }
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
        if let (Some(key), Some(go), false) = (&old, go, was_mine) {
            for k in 0..self.screens.len() {
                let _ = self.screens[k].with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, key, go));
            }
        }
        if let (Some(key), false) = (&app, mine) {
            let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, key, come));
        }
    }
}

/// The edge nearest to a point and how far along it that is, 0 to 1. The one it was at holds on a little.
/// How many programs the row shows at once when its end is pulled `out` of a place away from where it is: one more or
/// one fewer at a time, as the end comes after the pointer. 0 for as many as fit; `None` where it stays as it is.
fn pulled_to(out: f32, now: usize, all: usize, most: usize) -> Option<usize> {
    if out > 0.7 {
        // All of them, or there was no room for the one more that was asked for: no limit is left behind.
        let k = if now + 1 >= all || most > now { 0 } else { now + 1 };
        (most != 0).then_some(k)
    } else if out < -0.7 && now > 4 {
        Some(now - 1)
    } else {
        None
    }
}
/// Puts `id` in front of `next`, or at the end.
fn place_before(v: &mut Vec<String>, id: &str, next: Option<&str>) {
    v.retain(|x| x != id);
    let at = next.and_then(|k| v.iter().position(|x| x == k)).unwrap_or(v.len());
    v.insert(at, id.into());
}
/// Which divider comes or goes when an icon rests `off` of a place away from its own, to the right if more than 0.
/// `at`: whom a divider in front of it, and one behind it, belong to; none where the row ends.
fn torn(off: f32, at: (Option<String>, Option<String>), has: impl Fn(&Option<String>) -> bool) -> Option<(String, bool)> {
    if off.abs() < 0.32 {
        return None;
    }
    let (from, to) = if off > 0.0 { at } else { (at.1, at.0) };
    if has(&to) {
        return to.map(|k| (k, false));
    }
    from.filter(|k| !has(&Some(k.clone()))).map(|k| (k, true))
}
/// Where an island is held: how far from its nearer end along it, or from its middle, and how far from the line through
/// its middle. By that it hangs on the pointer, also when its length changes on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    /// 0 its beginning, 0.5 its middle, 1 its end.
    from: f32,
    along: f32,
    across: f32,
}
impl Grip {
    fn at(r: Rect, x: f32, y: f32) -> Grip {
        let (start, len, p, off) = if r.h > r.w { (r.y, r.h, y, x - r.cx()) } else { (r.x, r.w, x, y - r.cy()) };
        let from = match (p - start) / len.max(1.0) {
            t if t < 1.0 / 3.0 => 0.0,
            t if t > 2.0 / 3.0 => 1.0,
            _ => 0.5,
        };
        Grip { from, along: p - start - from * len, across: off }
    }
    /// The middle of an island of this size, held so by a pointer at `x`, `y`. The pointer never leaves it.
    fn middle(self, (w, h): (f32, f32), x: f32, y: f32) -> (f32, f32) {
        let (len, thick) = (w.max(h) / 2.0, w.min(h) / 2.0);
        let along = ((self.from * 2.0 - 1.0) * len + self.along).clamp(-len, len);
        let across = self.across.clamp(-thick, thick);
        if h > w {
            (x - across, y - along)
        } else {
            (x - along, y - across)
        }
    }
}

/// The place along an edge from `a` to `b` for an island `len` long whose middle is at `mid`, drawn to what is near: the
/// ends, the middle, the quarters, and `others` with a gap between. As a part of the way there is, which is how it is kept.
fn drawn_to(mid: f32, len: f32, (a, b): (f32, f32), others: &[(f32, f32)], gap: f32) -> f32 {
    let free = (b - a - len).max(1.0);
    let x = (mid - len / 2.0).clamp(a, a + free);
    let quarters = (0..=4).map(|q| a + free * q as f32 / 4.0);
    let beside = others.iter().flat_map(|(o, w)| [o - gap - len, o + w + gap]);
    let on = |p: f32| others.iter().any(|(o, w)| p < o + w && *o < p + len);
    let nearest = |v: &mut dyn Iterator<Item = f32>, pull: f32| {
        let near = v.filter(|p| (p - x).abs() < pull && *p >= a - 0.5 && *p <= a + free + 0.5 && !on(*p));
        near.min_by(|p, q| (p - x).abs().total_cmp(&(q - x).abs()))
    };
    let ends = [a, a + free];
    let x = nearest(&mut beside.chain(ends), BESIDE).or_else(|| nearest(&mut { quarters }, PULL)).unwrap_or(x);
    ((x - a) / free).clamp(0.0, 1.0)
}

/// Where an island that is carried goes once it is let go. Until then nothing else on the bar moves.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// To a place at an edge of the screen.
    Edge(smooth_core::config::Rim, f32),
    /// Into the row, which is then in this order.
    Row(Vec<Island>),
}
impl Plan {
    fn apply(&self, i: Island, bar: &mut smooth_core::config::Bar) {
        match self {
            Plan::Edge(rim, at) => bar.put(i, *rim, *at),
            Plan::Row(order) => {
                bar.undock(i);
                bar.order.clone_from(order);
            }
        }
    }
}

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

/// Whether the list of notifications, let go at this point, goes to the island at `r`: on it or near it, unless the
/// point is `still` on the panel the list came from.
fn notes_land(r: Rect, still: bool, x: f32, y: f32) -> bool {
    !still && r.inset(-80.0, -140.0).contains(x, y)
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
        // A line of a menu with a list of its own opens it by itself, and another line closes it: a little later,
        // for the pointer may be on its way to that list across the lines between.
        if self.shown.menu.is_some() {
            self.cancel(Tick::Side);
            self.cancel(Tick::Aside);
            let leads = spot.as_ref().is_some_and(|s| crate::views::menu::opens_list(&s.0));
            match hit {
                Some((_, Slot::Menu, Some(_))) if leads => self.after(Tick::Side, if self.shown.side.is_some() { 200 } else { 110 }),
                Some((_, Slot::Menu, _)) if self.shown.side.is_some() => self.after(Tick::Aside, 280),
                _ => {}
            }
        }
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
    pub fn hide_tip(&mut self) {
        self.cancel(Tick::Tip);
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    pub fn hovered_app(&self) -> Option<String> {
        self.hover_app.clone()
    }
    /// The list of the line under the pointer, beside the menu.
    pub fn show_side(&mut self) {
        let Some((win, Slot::Menu, Some(place))) = self.hover else { return };
        let Some(n) = self.index(win).filter(|_| self.shown.menu.is_some()) else { return };
        let Some((s, r)) = self.screens[n].spot(Slot::Menu, place) else { return };
        let (Act::Open(w), Some(m)) = (&s.act, self.screens[n].surface(Slot::Menu)) else { return };
        if !crate::views::menu::opens_list(&s.act) {
            return;
        }
        let from = rect(m.rect.x, r.y, m.rect.w, r.h);
        self.shown.side = Some(Panel { what: w.clone(), monitor: self.screens[n].m.id, from });
        self.st.beside = true;
        self.dirty |= topic::VIEW;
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
            if t.starts_with(crate::views::scene::TIP) {
                let Some(h) = crate::views::scene::hint(&self.st, &t, &s.act) else { return };
                self.st.hint = Some(std::rc::Rc::new(h));
            }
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
        if self.shown.menu.is_some() && !matches!(hit, Some((Slot::Menu | Slot::Side, _))) {
            let mine = self.shown.menu.as_ref().map(|m| m.what.clone());
            self.end_beside();
            self.close_menu();
            // On the bar the click counts at once: Start opens, an island can be carried away. What opened the menu only
            // shuts it, and elsewhere the menu was in the way of whatever is under it.
            let act = hit.and_then(|(s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| s.act.clone());
            let shuts = button == Button::Left && matches!((&act, &mine), (Some(Act::Open(w) | Act::Toggle(w)), Some(m)) if w == m);
            if shuts || !hit.is_some_and(|h| self.is_island(n, h.0)) {
                return;
            }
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
        if self.soft && button == Button::Left && matches!(spot.act, Act::Field(_) | Act::StopwatchOpen | Act::Dial(_) | Act::Slide(Slide::Alarm)) {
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
                if button == Button::Left && (home || matches!(spot.act, Act::Field(_) | Act::Dial(_) | Act::Slide(Slide::Alarm))) {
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
            (Act::MoveNotes, Button::Left) if !matches!(slot, Slot::Menu | Slot::Side) => {
                self.hide_tip();
                Grab::Notes { x, y, over: None }
            }
            (Act::ResizeShelf, Button::Left) => {
                let all = self.screens[n].surface(slot).map_or(900.0, |s| s.rect.w);
                self.hide_tip();
                Grab::ShelfEdge { x, was: crate::views::games::shelf_width(self.st.cfg.library.shelf_w, all), all }
            }
            (Act::ResizeApps(right), Button::Left) => {
                self.hide_tip();
                Grab::AppsEdge { right: *right }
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
            // Numbers without wheels: the time is typed instead.
            (Act::Dial(_), Button::Left) if self.day_line() => {
                self.set_field(Some(Field::Alarm));
                Grab::None
            }
            (Act::Dial(i), Button::Left) => {
                self.hide_tip();
                let was = self.st.dial.map_or(0.0, |d| d.at[*i]);
                Grab::Dial { i: *i, y, was, moved: false, last: (Instant::now(), y), speed: 0.0 }
            }
            (Act::Field(f), Button::Left) => {
                self.set_field(Some(*f));
                self.place_caret(n, slot, *f, (x, y), win::held(VK_SHIFT));
                Grab::Text(*f, slot)
            }
            _ => {
                if button == Button::Left && matches!(slot, Slot::Bar(_)) {
                    if let Slot::Bar(i) = slot {
                        self.st.gripped = Some(i).filter(|i| self.is_island(n, slot) && crate::views::bar::has_handle(&self.st, *i));
                        self.dirty |= if self.st.gripped.is_some() { topic::ALL } else { 0 };
                    }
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
        // It is let go where the pointer is now, not where it was at the last movement.
        if matches!(self.grab, Grab::Window | Grab::Island(_) | Grab::Part { .. }) {
            self.moved(h, sx, sy);
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let monitor = self.screens[n].m.id;
        self.ungrip();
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
                            // The program's own menu opens, with our line over it. With Shift only ours.
                            (Act::TrayMenu(i), _) if win::held(VK_SHIFT) => {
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
            Grab::Tray { key, to, .. } => self.drop_tray(n, &key, to, x, y),
            Grab::Notes { over, .. } => {
                self.lay_notes();
                if over == Some(true) {
                    self.move_notes(!self.st.notes_aside(), monitor);
                }
            }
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
            Grab::Part { .. } => self.drop_part(),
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
        self.ungrip();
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
            Grab::StartPin(..) => {
                // Taken away in the middle of it: nothing is put together that was not let go.
                if let Some(d) = &mut self.st.start_drag {
                    d.into = None;
                }
                self.drop_start()
            }
            Grab::Island(i) => {
                // Nor does it go anywhere: it is back where it was.
                self.st.join_into = None;
                self.plan = None;
                self.drop_island(i)
            }
            Grab::Part { .. } => self.drop_part(),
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
            // Nothing is pinned, and nothing taken off, that was not let go.
            Grab::Tray { .. } => {
                self.lay_down();
                self.shut_spare();
            }
            Grab::Notes { .. } => self.lay_notes(),
            Grab::Text(..) | Grab::Resize { .. } | Grab::Shelf { .. } | Grab::ShelfEdge { .. } | Grab::AppsEdge { .. } | Grab::Settings { .. } => {}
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
                    (x.volume, x.muted) = (v, false);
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
            Slide::Alarm => self.put_alarm(time_at(self.st.now, v)),
            Slide::Tint => self.set(|c| c.look.tint = 0.3 + 0.65 * v),
            // In whole percents, as it is shown.
            Slide::Paint => self.set(|c| c.look.paint_amount = (v * 100.0).round() / 100.0),
            // In quarters, as the settings keep it.
            Slide::Shake => self.set(|c| c.general.shake_size = 1.5 + 3.5 * v),
            // In steps of 2 pixels, as the settings keep it.
            Slide::Radius => self.set(|c| c.look.radius = Some(smooth_core::config::Look::radius_at(v))),
            Slide::IconSize => self.set(|c| c.bar.icon_size = (Bar::ICON_SIZE_MIN + (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN) * v).round()),
            Slide::Sign(n) => self.set(|c| {
                let l = &mut c.bar.start_look;
                let percent = |a: f32, b: f32| ((a + (b - a) * v) * 100.0).round() / 100.0;
                match n {
                    0 => l.clear = percent(0.0, SignLook::CLEAR_MAX),
                    1 => l.power = percent(SignLook::POWER_MIN, 1.0),
                    _ => l.size = (SignLook::SIZE_MIN + (SignLook::SIZE_MAX - SignLook::SIZE_MIN) * v).round(),
                }
            }),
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
                // A divider stays where it is when the one behind it is taken away.
                if self.st.cfg.bar.breaks.contains(&id) {
                    let next = centres.get(from + 1).map(|c| c.0.clone());
                    self.set(|c| {
                        c.bar.split(&id, false);
                        if let Some(k) = next {
                            c.bar.split(&k, true);
                        }
                    });
                }
                move_item(&mut self.st.order, a, b);
                self.windows();
            }
        }
    }
    /// Whether that is the panel with the programs that did not fit.
    fn is_more(&self, n: usize, slot: Slot) -> bool {
        matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Widget(Island::Apps)))
    }
    /// A program from behind the three dots goes into the row, to where the pointer is, and stays there: it is pinned.
    fn pull_app(&mut self, n: usize, id: &str, x: f32, y: f32) {
        self.close(false);
        let mut pins = self.st.pins().to_vec();
        if !pins.iter().any(|p| p == id) {
            pins.push(id.into());
        }
        let key = id.to_string();
        self.set(move |c| {
            c.bar.hidden_apps.retain(|h| *h != key);
            c.bar.pins = Some(pins);
        });
        self.windows();
        let down = self.st.cfg.bar.upright(Island::Apps);
        let at = if down { y } else { x };
        let seen: Vec<(String, f32)> = self.screens[n].surface(Slot::Bar(Island::Apps)).map_or(vec![], |s| {
            let mid = |p: &crate::ui::Spot| if down { p.r.cy() + s.rect.y } else { p.r.cx() + s.rect.x };
            s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone().filter(|d| d != id)?, mid(p)))).collect()
        });
        // In front of the first one after the pointer. Past the last one it takes the place of that, for behind it
        // there may be no room.
        let all = seen.len() >= self.st.tasks_on(self.screens[n].m.id).len().saturating_sub(1);
        let next = seen.iter().find(|s| s.1 > at).or(if all { None } else { seen.last() }).map(|s| s.0.clone());
        place_before(&mut self.st.order, id, next.as_deref());
        self.windows();
        self.dirty |= topic::APPS | topic::VIEW;
    }
    /// The held icon has rested away from its place: the row parts from the neighbour it was pulled from, or closes
    /// again where it was pushed over a divider.
    pub fn tear(&mut self) {
        let Grab::App(id, win) = &self.grab else { return };
        let (id, Some(n)) = (id.clone(), self.index(*win)) else { return };
        let down = self.st.cfg.bar.upright(Island::Apps);
        let (x, y) = self.screens[n].desktop_point(self.last.0, self.last.1);
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return };
        let spots: Vec<(String, f32)> = s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone()?, if down { p.r.cy() + s.rect.y } else { p.r.cx() + s.rect.x }))).collect();
        let Some(i) = spots.iter().position(|p| p.0 == id) else { return };
        let off = (if down { y } else { x } - spots[i].1) / crate::views::bar::slot_on(&self.st, self.screens[n].m.id);
        let before = |k: usize| spots.get(k).filter(|_| k > 0).map(|p| p.0.clone());
        let has = |k: &Option<String>| k.as_ref().is_some_and(|k| self.st.cfg.bar.breaks.contains(k));
        if let Some((key, on)) = torn(off, (before(i), before(i + 1)), has) {
            // Without room for it, it would push an icon out of the row, and that may be the one in the hand.
            let room = self.st.spare.borrow().get(&self.screens[n].m.id).copied().unwrap_or(0.0);
            if on && room < crate::views::bar::BREAK {
                return;
            }
            self.set(|c| c.bar.split(&key, on));
            self.dirty |= topic::APPS;
        }
    }
    /// An icon of the tray hangs on the pointer, and what it is over shows that it takes it. Nothing on the bar moves
    /// before it is let go, but for the pinned icons themselves, which change places.
    fn drag_tray(&mut self, n: usize, x: f32, y: f32) {
        let Grab::Tray { key, bar, .. } = &self.grab else { return };
        let (key, bar) = (key.clone(), *bar);
        let (n, x, y) = self.tray_over(n, x, y);
        let Some(icon) = self.st.tray.iter().position(|t| t.pin_key == key) else {
            // Its program was closed.
            win::capture(None);
            return self.let_go();
        };
        let pin = self.st.tray_pin(&key);
        let own = pin.as_ref().map(|p| self.tray_isle(p));
        let ctx = self.screens[n].ctx;
        let edge = edge_at(ctx, self.st.cfg.bar.edge.into(), x, y);
        let panel = self.screens[n].hit(&self.st, x, y).is_some_and(|h| !matches!(h.0, Slot::Bar(_)));
        let over = self.screens[n].bar.iter().filter(|b| matches!(b.1.what, What::Island(_)) && b.1.rect.inset(-4.0, -4.0).contains(x, y)).map(|b| (b.0, b.1.rect)).next_back();
        let over = over.map(|(i, r)| (i, if self.st.cfg.bar.upright(i) { y < r.cy() } else { x < r.cx() }));
        // The row of programs may be at another edge.
        let edge = over.filter(|o| o.0 == Island::Apps).map(|o| self.rim_of(o.0)).or(edge);
        let to = tray_to(over, own, edge, panel, bar);
        if let (TrayTo::Bar, Some(own)) = (to, own) {
            let pins = self.tray_order(n, &key, own, x, y);
            if pins != self.st.cfg.bar.tray_pins {
                self.set(|c| c.bar.tray_pins = pins);
                self.dirty |= topic::TRAY | topic::VIEW;
            }
        }
        let into = match to {
            TrayTo::Into(i, first) => (Some(i), first),
            _ => (None, false),
        };
        if into != (self.st.join_into, self.st.join_first) {
            (self.st.join_into, self.st.join_first) = into;
            self.dirty = topic::ALL;
        }
        if let Grab::Tray { to: t, .. } = &mut self.grab {
            *t = to;
        }
        // A line where it gets an island of its own, as for an island that is carried.
        let line = match to {
            TrayTo::Alone(rim) => {
                use smooth_core::config::Rim;
                let h = crate::views::bar::H;
                let at = tray_gap(&self.tray_row(n, rim), if rim.side() { y } else { x }) - 1.5;
                let near = match rim {
                    Rim::Bottom => ctx.h - crate::layout::MARGIN - h,
                    Rim::Right => ctx.w - crate::layout::MARGIN - h,
                    Rim::Top | Rim::Left => crate::layout::MARGIN,
                } + 6.0;
                let (across, line) = (h - 12.0, 3.0);
                Some((self.screens[n].m.id, if rim.side() { rect(near, at, across, line) } else { rect(at, near, line, across) }))
            }
            _ => None,
        };
        if line != self.shown.landing {
            self.shown.landing = line;
            self.dirty |= topic::VIEW;
        }
        let m = &self.screens[n].m;
        let at = (self.last.0.clamp(m.x, m.x + m.w - 1), self.last.1.clamp(m.y, m.y + m.h - 1));
        let (w, h) = crate::views::quick::LIFTED;
        self.show_cargo(Cargo { win: 0, icon: Some(icon), at, grip: (w / 2.0, h / 2.0), home: Rect::default(), to: None, notes: None, aim: None });
    }
    /// The list of notifications hangs on the pointer; it has one other place to go to.
    fn drag_notes(&mut self, n: usize, x: f32, y: f32) {
        let s = &self.screens[n];
        let aside = self.st.notes_aside();
        let to = if aside { Island::Pill } else { Island::Clock };
        let isle = s.island(self.st.cfg.bar.host(to).unwrap_or(to));
        // The panel it was taken from may cover that place.
        let from = self.st.notes_in();
        let still = s.hit(&self.st, x, y).and_then(|h| s.surface(h.0)).is_some_and(|f| f.what == from);
        let over = isle.is_some_and(|r| notes_land(r, still, x, y));
        let k = s.scale;
        let aim = isle.map(|r| {
            let r = r.inset(-5.0, -5.0);
            (s.m.id, rect(r.x * k + s.m.x as f32, r.y * k + s.m.y as f32, r.w * k, r.h * k))
        });
        // It stays on this screen.
        let m = &s.m;
        let at = (self.last.0.clamp(m.x, m.x + m.w - 1), self.last.1.clamp(m.y, m.y + m.h - 1));
        if let Grab::Notes { over: o, .. } = &mut self.grab {
            *o = Some(over);
        }
        if !self.st.notes_held {
            self.st.notes_held = true;
            self.dirty |= topic::NOTES | topic::VIEW;
        }
        self.show_cargo(Cargo { win: 0, icon: None, at, grip: (40.0, 24.0), home: Rect::default(), to: None, notes: Some(over), aim });
    }
    fn lay_notes(&mut self) {
        self.shown.cargo = None;
        self.st.notes_held = false;
        self.dirty |= topic::NOTES | topic::VIEW;
    }
    /// Put the list of notifications by the clock or back into the home panel, and show it there.
    pub fn move_notes(&mut self, clock: bool, monitor: isize) {
        if !self.st.notes_movable() {
            return;
        }
        self.set(|c| c.notes_to(clock));
        let w = self.st.notes_in();
        self.open(w, Some(monitor), None);
    }
    /// The screen an icon is carried over, and where on it. At the seam of two it holds on to the one it came from.
    fn tray_over(&mut self, n: usize, x: f32, y: f32) -> (usize, f32, f32) {
        let (gx, gy) = self.last;
        if let Some(at) = crate::layout::held_by(&self.screens[n].m, (gx, gy)) {
            let (x, y) = self.screens[n].desktop_point(at.0, at.1);
            return (n, x, y);
        }
        self.open_screen(gx, gy);
        let Some(to) = self.screens.iter().position(|s| s.m.holds(gx, gy)) else { return (n, x, y) };
        let (x, y) = self.screens[to].desktop_point(gx, gy);
        (to, x, y)
    }
    /// A screen that was only opened because an icon came over it goes again.
    fn shut_spare(&mut self) {
        if self.screens.len() != self.monitors().len() {
            self.fit_screens();
        }
    }
    /// The island a pinned icon is seen on.
    fn tray_isle(&self, pin: &str) -> Island {
        let b = &self.st.cfg.bar;
        let isle = match b.tray_group(pin) {
            Island::Tray if b.tray_inside => Island::Status,
            g => g,
        };
        b.host(isle).unwrap_or(isle)
    }
    /// From where to where the islands at an edge are, along it.
    fn tray_row(&self, n: usize, rim: smooth_core::config::Rim) -> Vec<(f32, f32)> {
        let here = self.screens[n].bar.iter().filter(|i| self.st.cfg.bar.rim(i.0) == rim).map(|i| i.1.rect).filter(|r| r.w > 0.0);
        here.map(|r| if rim.side() { (r.y, r.bottom()) } else { (r.x, r.right()) }).collect()
    }
    /// The pins, with this icon where the pointer is among those on that island.
    fn tray_order(&self, n: usize, key: &str, host: Island, x: f32, y: f32) -> Vec<String> {
        let down = self.st.cfg.bar.upright(host);
        let next = self.screens[n].surface(Slot::Bar(host)).and_then(|s| {
            let mid = |p: &crate::ui::Spot| if down { p.r.cy() + s.rect.y } else { p.r.cx() + s.rect.x };
            let others = s.page.out.spots.iter().filter_map(|p| Some((p.drag.as_ref()?.strip_prefix(crate::views::quick::TRAY)?, mid(p))));
            others.filter(|o| o.0 != key && o.1 > if down { y } else { x }).min_by(|a, b| a.1.total_cmp(&b.1)).and_then(|o| self.st.tray_pin(o.0))
        });
        let mut pins = self.st.cfg.bar.tray_pins.clone();
        place_before(&mut pins, &self.st.tray_pin(key).unwrap_or(key.into()), next.as_deref());
        pins
    }
    fn drop_tray(&mut self, n: usize, key: &str, to: TrayTo, x: f32, y: f32) {
        let was = n;
        let (n, x, y) = self.tray_over(n, x, y);
        self.lay_down();
        let me = self.st.tray_pin(key).unwrap_or(key.into());
        match to {
            TrayTo::Stay => {}
            TrayTo::Off => self.set(|c| c.bar.unpin_tray(&me)),
            // It has changed places already.
            TrayTo::Bar => {}
            TrayTo::Into(host, first) => {
                let at = self.tray_order(n, key, host, x, y).iter().position(|p| *p == me).unwrap_or(usize::MAX);
                self.set(|c| c.bar.tray_into(&me, at, host, first));
            }
            TrayTo::Alone(rim) => {
                let x = tray_gap(&self.tray_row(n, rim), if rim.side() { y } else { x });
                // The others stand where they are, and it goes between them.
                self.stand_still(n, None);
                let (from, to) = crate::layout::edge_of(self.screens[n].ctx, rim);
                let w = crate::views::bar::H;
                let at = ((x - w / 2.0 - from) / (to - from - w).max(1.0)).clamp(0.0, 1.0);
                let mut isle = Island::Tray;
                self.set(|c| {
                    isle = c.bar.tray_alone(&me, usize::MAX);
                    c.bar.put(isle, rim, at);
                });
                let m = self.screens[n].m.id;
                if n != was || !self.st.order_on(m).contains(&isle) {
                    let send = self.st.send_to(isle, self.st.screen_key(m));
                    self.set(send);
                }
            }
        }
        self.shut_spare();
    }
    /// Nothing hangs on the pointer any more.
    fn lay_down(&mut self) {
        self.shown.cargo = None;
        self.shown.landing = None;
        self.st.join_into = None;
        self.dirty = topic::ALL;
    }
    fn drop_app(&mut self, n: usize, _id: &str) {
        self.cancel(Tick::Tear);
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
        let Some((bx, by, area)) = s.page.in_body(x - s.rect.x, y - s.rect.y) else {
            // Off the grid it is over nothing any more.
            if let Some(d) = &mut self.st.start_drag {
                d.into = None;
            }
            return;
        };
        let seen_y = y - s.rect.y - area.y;
        let Some(mut d) = self.st.start_drag.take() else { return };
        crate::views::start::carry(&self.st, &mut d, area.w, bx, by);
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
        let group = |k: &str| self.st.cfg.bar.is_group(k);
        match (d.into, self.st.start_folder.clone()) {
            // Onto a group: into it, or another group to its place.
            (Some(target), _) if group(&target) => {
                let whole = group(&d.id);
                self.set(|c| if whole { c.bar.move_group(&d.id, &target) } else { c.bar.into_group(&d.id, &target) });
            }
            (None, _) if group(&d.id) => {}
            (None, _) if d.home.is_some() => {
                let home = d.home.unwrap_or_default();
                self.set(|c| {
                    let Some(f) = c.bar.folder_mut(&home) else { return };
                    match d.loose {
                        // Out of the group, among the other pins.
                        Some(v) => {
                            f.apps.retain(|a| *a != d.id);
                            c.bar.set_loose(v);
                        }
                        None => f.apps = d.order,
                    }
                });
            }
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
                if d.order != crate::views::start::loose(&self.st) {
                    self.set(|c| c.bar.set_loose(d.order));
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
            self.st.carried = None;
            return (n, x, y);
        }
        // At the seam of two screens it holds on to the edge of the one it is on before it goes over.
        let has = |s: &crate::overlay::Overlay| self.st.order_on(s.m.id).contains(&i);
        let on = if has(&self.screens[n]) { Some(n) } else { self.screens.iter().position(has) };
        if let Some((on, at)) = on.and_then(|on| Some((on, crate::layout::held_by(&self.screens[on].m, (gx, gy))?))) {
            let s = &self.screens[on];
            let ((x, y), id) = (s.desktop_point(at.0, at.1), s.m.id);
            self.st.carried = Some(id);
            return (on, x, y);
        }
        self.open_screen(gx, gy);
        let Some(to) = self.screens.iter().position(|s| s.m.holds(gx, gy)) else { return (n, x, y) };
        self.st.carried = Some(self.screens[to].m.id);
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
        self.shown.landing = None;
        let plan = self.plan.take();
        let carried = self.st.carried.take();
        if let Some(host) = self.st.join_into.take() {
            self.dirty = topic::ALL;
            let first = self.st.join_first;
            self.set(move |c| match i {
                Island::Tray if host == Island::Status => c.bar.tray_inside = true,
                // A countdown is a part of the pill as it is.
                Island::Timer | Island::Alarm if host == Island::Pill && c.bar.parts(i).is_empty() => c.bar.order.retain(|o| *o != i),
                Island::Layout if host == Island::Status => c.bar.layout_apart(false),
                _ => c.bar.join(host, i, first),
            });
            return;
        }
        self.dirty |= topic::VIEW;
        if let Some(p) = plan {
            self.set(move |c| p.apply(i, &mut c.bar));
        }
        self.st.tried[0] = true;
        // Where it was put by hand it is meant to be seen.
        let (gx, gy) = self.last;
        let over = carried.unwrap_or_else(|| util::monitor_at(gx, gy));
        let m = if self.screens.iter().any(|s| s.m.id == over) { over } else { self.st.monitor };
        let (key, keys, nook) = (self.st.screen_key(m).to_string(), self.st.bar_keys(), self.st.cfg.bar.nook(i));
        self.set(|c| c.bar.tuck(&key, &keys, nook, false));
        if let Some(n) = self.screens.iter().position(|s| s.m.id == m) {
            self.stand_still(n, None);
        }
        self.fit_screens();
    }
    fn rim_of(&self, i: Island) -> smooth_core::config::Rim {
        self.st.cfg.bar.dock(i).map_or(self.st.cfg.bar.edge.into(), |d| d.rim)
    }
    /// Every island on a screen is meant to be where it stands now, but for one that is being carried: nothing hangs on it.
    fn stand_still(&mut self, n: usize, carried: Option<Island>) {
        let places = self.screens[n].at_rest(&self.st);
        let mut docks = crate::layout::as_they_stand(&self.st, self.screens[n].ctx, &places);
        if let Some(i) = carried {
            // As if it were not there.
            let mut st_order = self.st.cfg.bar.order.clone();
            std::mem::swap(&mut self.st.cfg.bar.order, &mut st_order);
            self.st.cfg.bar.order.retain(|o| *o != i);
            let left: Vec<_> = places.into_iter().filter(|p| p.0 != i).collect();
            let docked = self.st.cfg.bar.docks.clone();
            self.st.cfg.bar.docks.retain(|d| d.island != i);
            let others = crate::layout::as_they_stand(&self.st, self.screens[n].ctx, &left);
            self.st.cfg.bar.docks = docked;
            self.st.cfg.bar.order = st_order;
            docks.retain(|d| d.island == i);
            docks.iter_mut().for_each(|d| (d.to_prev, d.to_next) = (false, false));
            docks.extend(others);
        }
        if docks != self.st.cfg.bar.docks {
            self.set(move |c| c.bar.docks = docks);
        }
    }
    /// The other islands of a screen while one is carried. They stand still until it is let go.
    fn others(&self, n: usize, i: Island) -> Vec<(Island, Rect)> {
        self.screens[n].bar.iter().filter(|b| b.0 != i && matches!(b.1.what, What::Island(_))).map(|b| (b.0, b.1.rect)).collect()
    }
    /// Remembers where the carried island will go, and shows it with a line.
    fn aim(&mut self, n: usize, i: Island, plan: Plan) {
        if self.plan.as_ref() == Some(&plan) && self.shown.landing.is_some_and(|l| l.0 == self.screens[n].m.id) {
            return;
        }
        let was = self.st.cfg.bar.clone();
        plan.apply(i, &mut self.st.cfg.bar);
        let (after, rim) = (self.screens[n].at_rest(&self.st), self.st.cfg.bar.rim(i));
        self.st.cfg.bar = was;
        let line = after.iter().find(|p| p.0 == i).map(|p| crate::layout::landing(p.1, &after, &self.others(n, i), rim));
        self.shown.landing = line.map(|r| (self.screens[n].m.id, r));
        self.plan = Some(plan);
    }
    /// An island is being carried away: what hangs on the bar closes, windows in the middle of the screen stay.
    fn clear_the_way(&mut self) {
        if self.shown.panel.as_ref().is_some_and(|p| !crate::overlay::in_the_middle(&p.what)) {
            self.close(false);
        }
    }
    fn ungrip(&mut self) {
        if self.st.gripped.take().is_some() {
            self.dirty = topic::ALL;
        }
    }
    fn drop_part(&mut self) {
        self.st.part = None;
        self.dirty = topic::ALL;
    }
    /// Within the island it changes places with the others; past its edge it comes out, and is an island of its own.
    fn drag_part(&mut self, n: usize, host: Island, i: Island, off: f32, x: f32, y: f32) {
        let down = self.st.cfg.bar.upright(host);
        let parts = self.screens[n].parts(&self.st, host);
        let Some(whole) = self.screens[n].island(host).filter(|_| parts.iter().any(|p| p.0 == i)) else {
            self.grab = Grab::None;
            return self.drop_part();
        };
        if !leaves(whole, down, x, y) {
            let span = |r: Rect| if down { (r.y, r.h) } else { (r.x, r.w) };
            let seen: Vec<(Island, f32)> = parts.iter().map(|p| (p.0, span(p.1).1)).collect();
            let seen = placed(&seen, i, if down { y } else { x } - off - span(parts[0].1).0);
            // One with nothing to show keeps to the one before it.
            let mut all = seen.clone();
            let now = self.st.cfg.bar.members(host);
            for (k, m) in now.iter().enumerate().filter(|m| !seen.contains(m.1)) {
                let at = k.checked_sub(1).and_then(|b| all.iter().position(|a| *a == now[b])).map_or(0, |a| a + 1);
                all.insert(at, *m);
            }
            if all != now {
                self.dirty = topic::ALL;
                self.set(move |c| c.bar.arrange(host, &all));
            }
            return;
        }
        self.drop_part();
        self.stand_still(n, None);
        self.set(|c| c.bar.pull(i));
        self.grab = Grab::Island(i);
        self.drag_island(n, i, x, y);
    }
    fn drag_island(&mut self, n: usize, i: Island, x: f32, y: f32) {
        self.dirty |= topic::VIEW;
        let (n, x, y) = self.carried_to(n, i, x, y);
        // Over the middle of another one it goes into it; nearer to its ends the two change places.
        let over = |r: Rect| (x - r.cx()).abs() < (r.w * 0.28).max(8.0) && (y - r.cy()).abs() < r.h * 0.75;
        let into = self.screens[n].bar.iter().filter(|b| b.0 != i && matches!(b.1.what, What::Island(_)) && over(b.1.rect)).map(|b| (b.0, b.1.rect));
        // Everything goes into everything but the row of programs.
        let into = into.filter(|b| b.0 != Island::Apps && i != Island::Apps).last();
        let first = into.is_some_and(|(b, r)| if self.st.cfg.bar.upright(b) { y < r.cy() } else { x < r.cx() });
        let into = into.map(|b| b.0);
        if (into, first) != (self.st.join_into, self.st.join_first) {
            (self.st.join_into, self.st.join_first) = (into, first);
            self.dirty = topic::ALL;
        }
        // It hangs on the pointer by the place it was taken at. What is said of its place is said of its middle.
        let (cx, cy) = self.grip.zip(self.screens[n].island(i)).map_or((x, y), |(g, r)| g.middle((r.w, r.h), x, y));
        self.shown.held = Some((i, cx, Some(cy)));
        if into.is_some() {
            (self.plan, self.shown.landing) = (None, None);
            return;
        }
        // Near the row it is one of the row; pulled away from it, it goes to whichever edge is the nearest.
        let (ctx, docked) = (self.screens[n].ctx, self.plan.as_ref().map_or(self.st.cfg.bar.dock(i).is_some(), |p| matches!(p, Plan::Edge(..))));
        let row = self.screens[n].bar.iter().filter(|b| b.0 != i && self.st.cfg.bar.dock(b.0).is_none()).map(|b| b.1.rect);
        let span = row.reduce(|a, b| rect(a.x.min(b.x), a.y, a.right().max(b.right()) - a.x.min(b.x), a.h));
        let depth = if self.st.cfg.bar.edge == smooth_core::config::Edge::Bottom { ctx.h - y } else { y };
        let half = self.screens[n].island(i).map_or(0.0, |r| r.w / 2.0);
        let (deep, wide) = if docked { (crate::layout::STRIP, 10.0) } else { (crate::layout::STRIP + 60.0, half + 90.0) };
        // The last one of the row has nothing to line up with, and moves as freely as the others.
        // On a dock all of the edge is the row.
        let whole = self.st.cfg.bar.stand == smooth_core::config::Stand::Dock;
        let within = whole || span.is_some_and(|s| cx > s.x - wide && cx < s.right() + wide);
        let was = match &self.plan {
            Some(Plan::Edge(rim, _)) => Some(*rim),
            Some(Plan::Row(_)) => None,
            None => self.st.cfg.bar.dock(i).map(|d| d.rim),
        };
        let (rim, at) = nearest_rim(ctx, (x, y), was);
        if (depth > deep || !within) && !(whole && rim == self.st.cfg.bar.edge.into()) {
            let len = self.screens[n].island(i).map_or(0.0, |r| if rim.side() == (r.h > r.w) { r.w.max(r.h) } else { r.w.min(r.h) });
            let still = self.others(n, i);
            let row = still.iter().filter(|b| self.st.cfg.bar.dock(b.0).is_none()).map(|b| (b.1.x, b.1.right())).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
            let others: Vec<(f32, f32)> = still.iter().filter(|b| self.rim_of(b.0) == rim).map(|b| b.1).map(|r| if rim.side() { (r.y, r.h) } else { (r.x, r.w) }).collect();
            let at = if len > 0.0 { drawn_to(if rim.side() { cy } else { cx }, len, crate::layout::edge_of(ctx, rim), &others, crate::views::air(crate::layout::GAP)) } else { at };
            let at = row.filter(|_| rim == self.st.cfg.bar.edge.into()).map_or(at, |r| crate::layout::beside_row(at, cx * 2.0 > r.0 + r.1));
            return self.aim(n, i, Plan::Edge(rim, at));
        }
        // The first island to the right of its middle comes after it.
        let next = self.screens[n].bar.iter().filter(|b| b.0 != i && self.st.cfg.bar.dock(b.0).is_none() && b.1.rect.cx() > cx).min_by(|a, b| a.1.rect.x.total_cmp(&b.1.rect.x)).map(|b| b.0);
        let mut order = self.st.cfg.bar.order.clone();
        order.retain(|o| *o != i);
        let at = next.and_then(|k| order.iter().position(|o| *o == k)).unwrap_or(order.len());
        order.insert(at, i);
        self.aim(n, i, Plan::Row(order));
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
                self.turn_dial(i, if self.day_line() { steps } else { -steps } as i64);
            }
            return;
        }
        // So does the line of the day, by five minutes.
        if let Some(Act::Slide(Slide::Alarm)) = spot.map(|s| s.0.act.clone()) {
            self.turned += delta;
            let steps = self.turned / 120;
            if steps != 0 && !matches!(self.grab, Grab::Slide(..)) {
                self.turned -= steps * 120;
                self.step_alarm(steps as i64);
            }
            return;
        }
        // Over the volume of the player it turns that up and down.
        if let Some(Act::Slide(Slide::App(exe)) | Act::MuteApp(exe, _)) = spot.map(|s| s.0.act.clone()).filter(|_| matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Home))) {
            if let Some(v) = self.st.sound.sessions.iter().find(|x| x.exe == exe).map(|x| if x.muted { 0.0 } else { x.volume }) {
                self.slide_to(&Slide::App(exe), (v + delta as f32 / 120.0 * 0.02).clamp(0.0, 1.0));
            }
            return;
        }
        // In the main panel the things kept scroll under the pointer, and the notifications only under it too.
        if let Some(lx) = self.screens[n].surface(slot).filter(|s| s.what == What::Home).and_then(|s| s.within(x, y)) {
            let h = self.screens[n].surface(slot).map_or(0.0, |s| s.rect.h);
            if let Some((_, far)) = crate::views::home::stash_at(&self.st, h).filter(|(r, _)| r.contains(lx.0, lx.1)) {
                self.st.stash_down.1 = (self.st.stash_down.1.min(far) - delta as f32 / 120.0 * NOTCH).clamp(0.0, far);
                self.hide_tip();
                return self.roll_stash();
            }
            if crate::views::home::notes_at(&self.st, h).is_some_and(|r| !r.contains(lx.0, lx.1)) {
                return;
            }
        }
        // The page of a note scrolls apart from the list beside it.
        if let Some(s) = self.screens[n].surface(slot).filter(|s| s.what == What::Planner && self.st.planner == PlannerTab::Notes) {
            let view = s.view();
            if s.within(x, y).is_some_and(|p| p.0 > crate::views::planner::page(&self.st, view).x - 16.0) {
                self.hide_tip();
                return self.scroll_jot(view, -delta as f32 / 120.0 * NOTCH);
            }
        }
        // So does the column of lists beside the reminders.
        if let Some(s) = self.screens[n].surface(slot).filter(|s| s.what == What::Planner && self.st.planner == PlannerTab::Reminders) {
            let view = s.view();
            if s.within(x, y).is_some_and(|p| p.0 < crate::views::planner::page(&self.st, view).x - 28.0) {
                let far = crate::views::planner::side_far(&self.st, view);
                self.st.side_down = (self.st.side_down.min(far) - delta as f32 / 120.0 * NOTCH).clamp(0.0, far);
                self.hide_tip();
                self.dirty |= topic::VIEW;
                return;
            }
        }
        let bar = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(Island::Pill | Island::Status | Island::Clock)));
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
        match self.at_hand()? {
            What::Planner if self.st.planner == PlannerTab::Notes => Some(Field::Jot),
            What::Planner if self.st.todo.is_some() => Some(Field::Step),
            What::Planner => Some(Field::Remind),
            w => field_of(w),
        }
    }
    /// An input method is putting a word together.
    fn composing(&self) -> bool {
        self.st.field.and_then(|f| self.st.drafts.get(&f)).is_some_and(TextBox::composing)
    }
    fn cancel_ime(&mut self) {
        if !self.composing() {
            return;
        }
        if let Some(t) = self.st.field.and_then(|f| self.st.drafts.get_mut(&f)) {
            t.preedit = None;
        }
        self.dirty |= topic::EDIT;
        if let Some((n, _)) = self.front() {
            win::cancel_ime(self.screens[n].input);
        }
    }
    fn ime(&mut self, i: win::Ime) {
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        let t = self.st.drafts.entry(f).or_default();
        let was = t.text.clone();
        match i {
            win::Ime::Compose(s, at) => t.compose(&s, at),
            win::Ime::Commit(s) => t.commit(&s),
            win::Ime::End => t.preedit = None,
        }
        let changed = t.text != was;
        self.dirty |= topic::EDIT;
        if changed {
            self.edited(f);
        }
    }
    pub fn set_field(&mut self, f: Option<Field>) {
        if self.st.field == f {
            return;
        }
        self.cancel_ime();
        self.commit_field();
        self.st.field = f;
        if let Some(f) = f {
            self.st.drafts.entry(f).or_insert_with(|| if f == Field::Jot { TextBox::page("") } else { TextBox::default() });
        }
        if matches!(f, Some(Field::Timer | Field::Alarm)) {
            self.open_dial(f == Some(Field::Alarm));
        }
        self.dirty |= topic::EDIT;
    }
    fn place_caret(&mut self, n: usize, slot: Slot, f: Field, (x, y): (f32, f32), select: bool) {
        self.cancel_ime();
        let Some((r, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.offset(s.rect.x, s.rect.y), q))) else { return };
        let sh = self.gfx.shared.clone();
        let near = (f == Field::Jot).then(|| crate::views::planner::leaf(&self.st, &sh, r.w).0.near((x - r.x, y - r.y)));
        let Some(t) = self.st.drafts.get_mut(&f) else { return };
        let shown = if f.secret() { "•".repeat(t.len()) } else { t.text.clone() };
        let at = near.unwrap_or_else(|| sh.char_at(&shown, size, 400, x - r.x));
        t.place(at, select);
        self.dirty |= topic::EDIT;
        if f == Field::Jot {
            self.follow_caret();
        }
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
    /// The keys of a page: it has lines to go through, and Enter begins one.
    fn page_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        use crate::planner::Walk;
        use smooth_core::marks::Look;
        match k {
            VK_RETURN => {
                self.st.drafts.entry(Field::Jot).or_insert_with(|| TextBox::page("")).enter();
                self.dirty |= topic::EDIT;
                self.edited(Field::Jot);
            }
            VK_UP => self.walk(Walk::Lines(-1), shift),
            VK_DOWN => self.walk(Walk::Lines(1), shift),
            VK_PRIOR => self.walk(Walk::Lines(-12), shift),
            VK_NEXT => self.walk(Walk::Lines(12), shift),
            VK_HOME if !ctrl => self.walk(Walk::Start, shift),
            VK_END if !ctrl => self.walk(Walk::End, shift),
            VK_Z if ctrl => self.undo_jot(),
            VK_N if ctrl => self.open_jot(None),
            VK_B if ctrl => self.jot_look(Look::Bold),
            VK_I if ctrl => self.jot_look(Look::Italic),
            VK_U if ctrl => self.jot_look(Look::Underline),
            VK_BACK if !ctrl && self.st.drafts.get_mut(&Field::Jot).is_some_and(|t| t.end_list()) => {
                self.dirty |= topic::EDIT;
                self.edited(Field::Jot);
            }
            // A picture goes under the note.
            VK_V if ctrl => match clipboard::read(self.link_host()) {
                Some(clipboard::Clip::Text(s)) => {
                    self.st.drafts.entry(Field::Jot).or_insert_with(|| TextBox::page("")).insert(&s);
                    self.dirty |= topic::EDIT;
                    self.edited(Field::Jot);
                }
                Some(c) => crate::jobs::note_picture(&self.link, self.st.jot, Some(c)),
                None => {}
            },
            _ => return false,
        }
        true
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
        let t = self.st.drafts.entry(f).or_default();
        t.insert(c.encode_utf8(&mut [0; 4]));
        if f == Field::Jot && c == ' ' {
            t.begin_list();
        }
        self.dirty |= topic::EDIT;
        self.edited(f);
    }
    /// Show only one kind of what the search finds.
    pub fn narrow(&mut self, only: smooth_platform::files::Only) {
        if self.st.only == only {
            return;
        }
        self.st.results_h = crate::views::start::results_height(&self.st);
        self.st.only = only;
        let q = self.st.draft(Field::Search).to_string();
        (self.st.results, self.st.selected) = (crate::search::refresh(&self.st, &q, &self.st.results), 0);
        self.st.finding = crate::search::wants_files(&self.st, q.trim());
        self.later(Tick::Files, 0);
        self.dirty |= topic::SEARCH;
    }
    /// The text of a field is different now.
    pub fn edited(&mut self, f: Field) {
        match f {
            Field::Search => {
                (self.st.results, self.st.selected) = (crate::search::results(&self.st, self.st.draft(f)), 0);
                (self.st.finding, self.st.results_h) = (crate::search::wants_files(&self.st, self.st.draft(f).trim()), 0.0);
                self.later(Tick::Files, 120);
                self.dirty |= topic::SEARCH;
            }
            Field::Town => self.later(Tick::Towns, 350),
            Field::Filter => self.filter_switcher(),
            Field::Clips => self.first_clip(),
            Field::Jot => self.jot_edited(),
            Field::Jots => self.dirty |= topic::VIEW,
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
        // It has the keys for as long as it chooses.
        if self.composing() {
            return;
        }
        // It stays where it was.
        if k == VK_ESCAPE && matches!(self.grab, Grab::Notes { over: Some(_), .. }) {
            win::capture(None);
            return self.let_go();
        }
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if self.at_hand().is_none() && self.shown.menu.is_none() {
            return;
        }
        let menu = self.shown.menu.is_some();
        if !menu && self.st.field == Some(Field::Jot) && self.focus.is_none() && self.page_key(k, ctrl, shift) {
            return;
        }
        if self.panel() == Some(&What::Picker) && !menu {
            return self.picker_key(k, ctrl, shift);
        }
        let searching = self.at_hand() == Some(&What::Start) && !self.st.draft(Field::Search).trim().is_empty();
        match k {
            VK_ESCAPE if menu => return self.close_menu(),
            VK_ESCAPE => {
                match self.st.field {
                    Some(f)
                        if !self.st.draft(f).is_empty()
                            && matches!(
                                f,
                                Field::Search
                                    | Field::Filter
                                    | Field::Clips
                                    | Field::Processes
                                    | Field::Games
                                    | Field::Settings
                                    | Field::Jots
                                    | Field::Remind
                                    | Field::Shelf
                                    | Field::Step
                                    | Field::TodoWhen
                            ) =>
                    {
                        self.st.drafts.insert(f, TextBox::default());
                        self.dirty |= topic::EDIT;
                        self.edited(f);
                    }
                    Some(Field::Shelf) => self.set_field(self.home_field()),
                    // Out of a reminder first.
                    _ if self.st.todo.is_some() && self.at_hand() == Some(&What::Planner) => self.open_todo(None),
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
                    // The name of a group first, then the changing of them.
                    _ if self.st.start_naming.is_some() && self.at_hand() == Some(&What::Start) => self.set_field(Some(Field::Search)),
                    _ if self.st.start_edit && self.at_hand() == Some(&What::Start) => self.act(Act::StartEdit(false), self.keyboard()),
                    // Out of a folder first, as in Windows; the name typed so far is kept.
                    _ if self.st.start_folder.is_some() && self.at_hand() == Some(&What::Start) => self.open_start_folder(None),
                    // From the letters to all apps, and from there to the pins.
                    _ if self.st.start_all && self.at_hand() == Some(&What::Start) => {
                        let a = if self.st.start_letters { Act::Letters(false) } else { Act::AllApps(false) };
                        self.act(a, self.keyboard());
                    }
                    // One pulled away stays: only the cross and its island put it back.
                    _ if self.on.is_some() => self.let_be(),
                    // Out of a category of the settings first.
                    _ if self.st.settings_above().is_some() && matches!(self.panel(), Some(What::Settings(_))) => {
                        self.settings_up(true);
                    }
                    _ if matches!(self.panel(), Some(What::Settings(_))) => self.close_settings(),
                    _ => self.close(true),
                }
                return;
            }
            // Not in the search or another field, where it deletes.
            VK_BACK if !menu && self.on.is_none() && self.st.field.is_none() && self.settings_up(true) => return,
            _ if self.clips_key(k, ctrl) => return,
            VK_TAB if ctrl && searching && !menu && self.st.cfg.search.files => return self.narrow(crate::search::next_only(self.st.only, shift)),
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
                        self.searched(&h);
                        let admin = h.more.iter().find(|m| ctrl && matches!(m.2, Act::Admin(_))).map(|m| m.2.clone());
                        self.act(admin.unwrap_or(h.act), self.keyboard());
                    }
                } else if let Some(f) = self.st.field {
                    self.submit(f);
                } else if let Some(What::Welcome(n)) = self.at_hand() {
                    let next = if *n < crate::views::welcome::LAST { Act::Open(What::Welcome(n + 1)) } else { Act::Close };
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
            } else if f == Field::Jot {
                self.follow_caret();
            }
            if !matches!(k, VK_UP | VK_DOWN) {
                return;
            }
        }
        match k {
            VK_LEFT | VK_RIGHT if self.nudge(if k == VK_LEFT { -0.05 } else { 0.05 }) => {}
            VK_UP | VK_DOWN if self.on_dial() && self.nudge(if (k == VK_UP) != self.day_line() { -1.0 } else { 1.0 }) => {}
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
                // Among the tiles of the settings the arrows begin with the first of them.
                None if self.st.settings_shown && self.st.settings_home() && self.reach(|a| matches!(a, Act::Category(_))) => return,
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
    /// Give the keyboard to the first place in front that does this. Returns whether there is one.
    fn reach(&mut self, does: impl Fn(&Act) -> bool) -> bool {
        let Some((n, slot)) = self.front() else { return false };
        let Some(s) = self.screens[n].surface(slot) else { return false };
        let tile = s.page.order().into_iter().find(|p| s.page.spot(*p).is_some_and(|s| does(&s.act)));
        if let Some(p) = tile {
            self.focus_on(n, slot, p);
        }
        tile.is_some()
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
        self.st.watch = false;
        if self.st.dial.is_some_and(|d| d.alarm == alarm) {
            return;
        }
        // The alarm starts from the next five minutes, the timer from five.
        let next = (util::local_now().rem_euclid(86400) / 300 + 1) * 300 % 86400;
        self.st.dial = Some(Dial::new(alarm, if alarm { next } else { 300 }));
        self.st.finish = Default::default();
        self.edited(if alarm { Field::Alarm } else { Field::Timer });
        self.dirty |= topic::VIEW;
    }
    /// `alarm`: only the wheels of the alarm, or of the timer.
    pub fn close_dial(&mut self, alarm: Option<bool>) {
        if self.st.dial.is_none_or(|d| alarm.is_some_and(|a| a != d.alarm)) {
            return;
        }
        self.st.dial = None;
        self.st.finish = Default::default();
        self.cancel(Tick::Dial);
        if matches!(self.st.field, Some(Field::Timer | Field::Alarm)) {
            self.set_field(None);
        }
        self.dirty |= topic::VIEW;
    }
    /// The alarm is being set on the line of the day, not with the wheels.
    fn day_line(&self) -> bool {
        self.st.cfg.home.alarm == AlarmDial::Day && self.st.dial.is_some_and(|d| d.alarm)
    }
    fn put_alarm(&mut self, minutes: i64) {
        if let Some(d) = self.st.dial.as_mut().filter(|d| d.alarm) {
            d.put(minutes);
            self.dial_by_hand();
        }
    }
    fn step_alarm(&mut self, by: i64) {
        if let Some(d) = self.st.dial {
            self.put_alarm(stepped(d.secs() / 60, by));
        }
    }
    fn turn_dial(&mut self, i: usize, by: i64) {
        // On the line the minutes carry over into the hours.
        if let Some(d) = self.st.dial.filter(|_| self.day_line()) {
            return self.put_alarm(d.secs() / 60 + by * if i == 0 { 60 } else { 1 });
        }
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
        if let Some(Act::Slide(Slide::Alarm)) = self.screens[n].spot(slot, p).map(|s| s.0.act.clone()) {
            self.step_alarm(by.signum() as i64);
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
        } else if let Some(page) = self.focus_tile.take().filter(|_| self.st.settings_home() && self.shown.menu.is_none()) {
            self.reach(|a| matches!(a, Act::Category(p) if *p == page));
        } else if std::mem::take(&mut self.focus_turn) {
            self.reach(|a| matches!(a, Act::TurnSettings));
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
            Key::Notifications => {
                let w = self.st.notes_in();
                toggle(self, w)
            }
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
    fn the_list_of_notifications_lands_by_its_other_place_only() {
        let clock = rect(1500.0, 1030.0, 120.0, 44.0);
        assert!(notes_land(clock, false, 1560.0, 1050.0), "on it");
        assert!(notes_land(clock, false, 1560.0, 920.0), "over it");
        assert!(!notes_land(clock, false, 1200.0, 1050.0), "elsewhere on the bar");
        assert!(!notes_land(clock, false, 1560.0, 400.0), "in the middle of the screen");
        // The home panel may reach over the clock: what has not left it yet stays.
        assert!(!notes_land(clock, true, 1560.0, 920.0));
    }

    #[test]
    fn islands_in_one_change_places_without_trembling() {
        use Island::*;
        let row = [(Layout, 60.0), (Status, 100.0), (Clock, 90.0), (Pill, 300.0)];
        // However it is carried along, each step gives the order the next one would give too.
        for held in row {
            let mut now = row.to_vec();
            let mut last = 0;
            for at in 0..=55 {
                let at = at as f32 * 10.0;
                let next = placed(&now, held.0, at);
                now = next.iter().map(|i| *row.iter().find(|r| r.0 == *i).unwrap()).collect();
                assert_eq!(placed(&now, held.0, at), next, "{:?} at {at}", held.0);
                let k = next.iter().position(|i| *i == held.0).unwrap();
                assert!(k >= last, "{:?} went back at {at}", held.0);
                last = k;
            }
            assert_eq!((last, now.len()), (3, 4), "{:?}", held.0);
        }
        // Held where it stands it stays there.
        assert_eq!(placed(&row, Clock, 205.0), [Layout, Status, Clock, Pill]);
        let r = rect(100.0, 1100.0, 550.0, 44.0);
        assert!(!leaves(r, false, 300.0, 1100.0) && !leaves(r, false, 660.0, 1120.0));
        assert!(leaves(r, false, 300.0, 1080.0) && leaves(r, false, 680.0, 1120.0));
        assert!(leaves(rect(0.0, 100.0, 44.0, 400.0), true, 70.0, 300.0));
    }
    /// One island carried along the whole edge past others that stand here and there, as `drag_island` does it.
    #[test]
    fn a_carried_island_touches_or_keeps_away() {
        use crate::layout::{as_they_stand, beside_row, edge_of, islands, GAP};
        use smooth_core::config::{Island, Rim};
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        let mut ctx = crate::ui::Ctx { apps: 0, monitor: 0, w: 2048.0, h: 1152.0, loose: false, slim: 0.0 };
        st.tasks = (0..8).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![], pinned: true }).collect();
        st.cfg.bar.order = vec![Island::Games, Island::Clean, Island::Pill, Island::Weather, Island::Status, Island::Apps, Island::Snip];
        for (i, at) in [(Island::Clean, 0.0), (Island::Pill, 0.93345904), (Island::Apps, 0.43876603), (Island::Status, 0.75), (Island::Weather, 0.22597602), (Island::Snip, 0.0983612)] {
            st.cfg.bar.put(i, Rim::Bottom, at);
        }
        let gap = crate::views::air(GAP);
        let i = Island::Snip;
        st.cfg.bar.order.retain(|o| *o != i);
        let still = islands(&st, &sh, &mut ctx, None);
        let carried = st.cfg.bar.docks.iter().find(|d| d.island == i).cloned().unwrap();
        st.cfg.bar.docks.retain(|d| d.island != i);
        st.cfg.bar.docks = as_they_stand(&st, ctx, &still);
        st.cfg.bar.docks.push(carried);
        st.cfg.bar.order.push(i);
        let len = crate::views::bar::size(&st, &sh, ctx, i).0;
        let others: Vec<_> = still.iter().map(|p| (p.1.x, p.1.w)).collect();
        let row = still.iter().find(|p| p.0 == Island::Games).unwrap().1;
        let (mut touched, mut shut) = (0, vec![]);
        for x in (20..2030).step_by(3) {
            let mid = x as f32;
            // Over another one it goes into it or pushes it; between them is what this is about.
            if others.iter().any(|(o, w)| mid + len / 2.0 > *o && mid - len / 2.0 < o + w) {
                continue;
            }
            let at = beside_row(drawn_to(mid, len, edge_of(ctx, Rim::Bottom), &others, gap), mid > row.cx());
            st.cfg.bar.put(i, Rim::Bottom, at);
            let mut v = islands(&st, &sh, &mut ctx, None);
            v.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
            let n = v.iter().position(|p| p.0 == i).unwrap();
            let beside = |a: usize, b: usize| v.get(a).zip(v.get(b)).is_some_and(|(a, b)| (b.1.x - a.1.right() - gap).abs() <= 1.5);
            // A place hardly wider than the island closes around it: then a neighbour may come nearer, by less than such a gap.
            let filled = n > 0 && beside(n - 1, n) && beside(n, n + 1);
            for (k, r) in &still {
                let now = v.iter().find(|p| p.0 == *k).unwrap().1;
                if (now.x - r.x).abs() > if filled { 22.0 } else { 1.5 } {
                    shut.push((x, *k, now.x - r.x));
                }
            }
            for p in v.windows(2).filter(|p| p[0].0 == i || p[1].0 == i) {
                let d = p[1].1.x - p[0].1.right() - gap;
                touched += (d.abs() <= 1.5) as usize;
                if d > 1.5 && d < 20.0 {
                    shut.push((x, p[0].0, d));
                }
            }
        }
        assert!(touched > 20, "{touched}");
        assert!(shut.is_empty(), "{shut:?}");
    }
    #[test]
    fn an_icon_held_away_from_its_place_tears_the_row() {
        let k = |s: &str| Some(s.to_string());
        let none = |_: &Option<String>| false;
        // Near its place it is only being moved.
        assert_eq!(torn(0.2, (k("me"), k("next")), none), None);
        // Pulled to the right it parts from the one on the left, and the other way round.
        assert_eq!(torn(0.6, (k("me"), k("next")), none), Some(("me".into(), true)));
        assert_eq!(torn(-0.6, (k("me"), k("next")), none), Some(("next".into(), true)));
        // Pushed over a divider that goes; the ends have none.
        assert_eq!(torn(0.6, (k("me"), k("next")), |x| *x == k("next")), Some(("next".into(), false)));
        assert_eq!(torn(0.6, (None, k("next")), none), None);
        assert_eq!(torn(0.6, (k("me"), k("next")), |x| *x == k("me")), None);
    }
    #[test]
    fn an_island_hangs_on_the_pointer_where_it_was_taken() {
        let r = rect(100.0, 1000.0, 600.0, 60.0);
        for (x, y) in [(130.0, 1050.0), (400.0, 1030.0), (680.0, 1010.0)] {
            let g = Grip::at(r, x, y);
            assert_eq!(g.middle((r.w, r.h), x, y), (r.cx(), r.cy()), "it does not jump when taken");
            assert_eq!(g.middle((r.w, r.h), x + 50.0, y - 9.0), (r.cx() + 50.0, r.cy() - 9.0));
        }
        // Taken by Start it stays under the pointer when the island gets longer.
        assert_eq!(Grip::at(r, 130.0, 1030.0).middle((900.0, 60.0), 130.0, 1030.0), (550.0, 1030.0));
        // Upright at a side it is held as far from its upper end.
        assert_eq!(Grip::at(r, 130.0, 1030.0).middle((60.0, 600.0), 40.0, 230.0), (40.0, 500.0));
        // Much shorter, it is still under the pointer.
        assert_eq!(Grip::at(r, 290.0, 1030.0).middle((100.0, 60.0), 290.0, 1030.0), (240.0, 1030.0));
    }
    #[test]
    fn a_tray_icon_goes_where_it_is_let_go() {
        use smooth_core::config::Rim;
        let to = |over, edge, panel, bar| tray_to(over, Some(Island::Tray), edge, panel, bar);
        assert_eq!(to(Some((Island::Weather, true)), Some(Rim::Bottom), false, false), TrayTo::Into(Island::Weather, true));
        assert_eq!(to(Some((Island::Weather, false)), None, false, true), TrayTo::Into(Island::Weather, false), "wherever that stands");
        assert_eq!(to(Some((Island::Tray, true)), Some(Rim::Bottom), false, false), TrayTo::Bar);
        assert_eq!(tray_to(Some((Island::Tray, true)), None, Some(Rim::Bottom), false, false), TrayTo::Into(Island::Tray, true), "not pinned yet");
        assert_eq!(to(Some((Island::Apps, true)), Some(Rim::Bottom), false, false), TrayTo::Alone(Rim::Bottom), "nothing goes into the row of programs");
        assert_eq!(to(None, Some(Rim::Bottom), false, false), TrayTo::Alone(Rim::Bottom));
        let row = [(8.0, 200.0), (208.0, 600.0), (900.0, 1200.0)];
        assert_eq!(tray_gap(&row, 190.0), 204.0);
        assert_eq!(tray_gap(&row, 210.0), 204.0);
        assert_eq!(tray_gap(&row, 700.0), 700.0);
        assert_eq!(tray_gap(&row, 1190.0), 1201.0);
        // Back in the panel nothing has happened; away from the bar it is taken off, if it was there.
        assert_eq!(to(None, None, true, false), TrayTo::Stay);
        assert_eq!(to(None, None, false, false), TrayTo::Stay);
        assert_eq!(to(None, None, false, true), TrayTo::Off);
        // Any edge of the screen will do; only in the middle of it there is none.
        for rim in Rim::ALL.iter().copied() {
            assert_eq!(to(None, Some(rim), false, true), TrayTo::Alone(rim));
        }
        let ctx = crate::ui::Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0, loose: false, slim: 0.0 };
        let at = |x, y| edge_at(ctx, Rim::Bottom, x, y);
        assert_eq!([at(900.0, 10.0), at(10.0, 500.0), at(1910.0, 500.0), at(900.0, 1070.0)], [Rim::Top, Rim::Left, Rim::Right, Rim::Bottom].map(Some));
        assert_eq!(at(3.0, 1070.0), Some(Rim::Bottom), "the bar has the corner");
        assert_eq!(at(900.0, 500.0), None);
    }
    #[test]
    fn an_island_is_drawn_to_the_places_of_an_edge() {
        let at = |mid: f32, others: &[(f32, f32)]| 8.0 + drawn_to(mid, 100.0, (8.0, 1108.0), others, 8.0) * 1000.0;
        assert_eq!(at(65.0, &[]), 8.0);
        assert_eq!(at(1051.0, &[]), 1008.0);
        assert_eq!(at(566.0, &[]), 508.0);
        assert!((at(400.0, &[]) - 350.0).abs() < 0.01, "free in between");
        // A neighbour comes before the middle of the edge, and draws from further.
        assert!((at(552.0, &[(300.0, 180.0)]) - 488.0).abs() < 0.01);
        assert!((at(385.0, &[(152.0, 160.0)]) - 320.0).abs() < 0.01);
        // Beside a neighbour, with the usual gap on either side of it.
        assert!((at(360.0, &[(152.0, 160.0)]) - 320.0).abs() < 0.01);
        assert!((at(700.0, &[(760.0, 160.0)]) - 652.0).abs() < 0.01);
    }
    #[test]
    fn the_end_of_the_row_follows_the_pointer() {
        assert_eq!(pulled_to(0.5, 8, 12, 8), None);
        assert_eq!(pulled_to(0.8, 8, 12, 8), Some(9));
        // One at a time, however far it is pulled, and never fewer than four.
        assert_eq!(pulled_to(-6.0, 8, 12, 0), Some(7));
        assert_eq!(pulled_to(-6.0, 4, 12, 4), None);
        // Outwards no limit appears where there was none, and one that has no room goes.
        assert_eq!(pulled_to(6.0, 8, 12, 0), None);
        assert_eq!(pulled_to(6.0, 8, 12, 9), Some(0));
        assert_eq!(pulled_to(6.0, 11, 12, 11), Some(0));
    }
    #[test]
    fn something_goes_in_front_of_another() {
        let mut v = ["a", "b", "c"].map(String::from).to_vec();
        place_before(&mut v, "c", Some("a"));
        assert_eq!(v, ["c", "a", "b"]);
        place_before(&mut v, "new", Some("gone"));
        assert_eq!(v, ["c", "a", "b", "new"]);
    }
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
