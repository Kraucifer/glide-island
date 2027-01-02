//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Screen, Thumbs};
use smooth_core::color::Color;
use smooth_core::config::{AlertPlace, Edge, Island, Nook, Rim, Stand, StartPlace, Stretch};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// Or an icon of the tray, which one.
    pub icon: Option<usize>,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
    /// Or the list of notifications, and whether it is over its other place.
    pub notes: Option<bool>,
    /// Where that is: on which screen, and where on the desktop.
    pub aim: Option<(isize, Rect)>,
}
impl Cargo {
    fn what(&self) -> What {
        match (self.notes, self.icon) {
            (Some(over), _) => What::Ferried(over),
            (_, Some(i)) => What::Lifted(i),
            _ => What::Carried(self.win),
        }
    }
    fn target(&self) -> Option<(isize, Rect)> {
        self.to.map(|l| (l.monitor, l.seen)).or(self.aim)
    }
}

/// Which island a panel grows out of, if it does: only when the user wants the islands dynamic. Otherwise every panel
/// pops up over the button that opened it, so the islands keep their size and place. Start grows only where it opens
/// at the bottom; at any other place it was put there on purpose.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    let b = &st.cfg.bar;
    panel_owner(w).filter(|i| b.dynamic && b.order.contains(i) && b.host(*i).is_none() && (*w != What::Start || b.start_place == StartPlace::Bottom))
}
/// A panel of an island that floats instead, beside the button that opened it.
pub fn floats(st: &State, w: &What) -> bool {
    panel_owner(w).is_some() && grows_from(st, w).is_none()
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Code | What::Clips | What::Shot | What::Update | What::Changes => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
/// The panels that can be pulled away from the bar, and stay where they are put.
pub fn roams(w: &What) -> bool {
    use What::*;
    matches!(w, Home | Start | Clips | Update | Quick(_) | Widget(_) | Weather | Calendar | Planner | Clock | Layouts)
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher | What::Picker)
}

/// Where a third of an edge `w` long begins and ends.
fn third(part: Stretch, w: f32) -> (f32, f32) {
    let k = match part {
        Stretch::Start => 0.0,
        Stretch::Middle => 1.0,
        Stretch::End => 2.0,
    };
    (w / 3.0 * k, w / 3.0 * (k + 1.0))
}
/// The part of an edge at `x`: where islands stand it is theirs, even if they reach into another third.
fn part_of(x: f32, w: f32, spans: &[(Stretch, Option<(f32, f32)>)]) -> Stretch {
    let on = spans.iter().find(|s| s.1.is_some_and(|(a, b)| x >= a && x <= b)).map(|s| s.0);
    on.unwrap_or(match x / w {
        k if k < 1.0 / 3.0 => Stretch::Start,
        k if k > 2.0 / 3.0 => Stretch::End,
        _ => Stretch::Middle,
    })
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    /// A list that opened beside a line of the menu, which is what it belongs to.
    pub side: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place; without `y` it stays in the row.
    pub held: Option<(Island, f32, Option<f32>)>,
    /// The line where it will be put, and on which screen.
    pub landing: Option<(isize, Rect)>,
    pub cargo: Option<Cargo>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The list beside a menu.
    Side,
    Menu,
    /// The notification in a window of its own.
    Note,
    Sheet,
    Pop,
    /// One pulled away from the bar, by its number.
    Loose(u8),
    Bar(Island),
}

/// A shadow preset as the glass draws it; lighter on light glass.
pub fn shadow_look(p: smooth_core::config::Shadow, dark: bool) -> smooth_compose::ShadowLook {
    let cast = |(y, blur, spread, dark)| smooth_compose::Cast { y, blur, spread, dark };
    smooth_compose::ShadowLook(p.shape().map(cast)).times(if dark { 1.0 } else { 0.6 })
}
/// The settings of liquid glass, for the compositor.
pub fn liquid(l: &smooth_core::config::Liquid) -> smooth_compose::Liquid {
    smooth_compose::Liquid { refraction: l.refraction, depth: l.depth, light_angle: l.light_angle, light: l.light, dispersion: l.dispersion, frost: l.frost }
}

/// Which live pictures of windows are to be seen, and when: not before the glass under them has arrived.
#[derive(Default)]
struct Pictures {
    of: Vec<(isize, Rect)>,
    at: Option<Instant>,
}
impl Pictures {
    /// Whether these are others than before. The same ones keep their time: whatever else is drawn meanwhile does not
    /// put them off. `all`: every one of them is there already.
    fn want(&mut self, list: Vec<(isize, Rect)>, all: bool, at: Instant) -> bool {
        let same = self.of == list;
        if same && (all || self.at.is_some()) {
            return false;
        }
        *self = Pictures { of: list, at: Some(at) };
        !same
    }
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    /// What is on the screen, for liquid glass that bends what is really behind it.
    screen: Option<Screen>,
    lens: Lens,
    thumbs: Thumbs,
    pictures: Pictures,
    strip: Option<Strip>,
    /// The strips at the other edges, for the islands there, each with its window.
    sides: Vec<(Rim, Strip, isize)>,
    pub bar: Vec<(Island, Surface)>,
    /// The glass behind them, when they are not to float, what takes it over the edge, where it is and whether it is there.
    plate: Option<(Glass, Carrier, Rect, bool)>,
    /// The lines on it between the islands, where they are and of which colour.
    seams: Option<(Layer, Vec<Rect>, Color)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    /// Those pulled away from the bar, by their numbers, the front one last.
    loose: Vec<(u8, Surface)>,
    sheet: Option<Surface>,
    note: Option<Surface>,
    menu: Option<Surface>,
    submenu: Option<Surface>,
    tip: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    /// The line where a carried island will be put.
    landing: Option<Frame>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// Parts of edges whose islands are away while the others stay, and the islands that are out of sight now.
    tucked: Vec<Nook>,
    gone: Vec<Island>,
    /// The pill has something to say, wherever it is.
    news: bool,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale, loose: false, slim: 0.0 },
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st), Self::liquid(st), st.pal.dark)?,
            wall: None,
            screen: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            pictures: Pictures::default(),
            strip: None,
            sides: vec![],
            bar: vec![],
            plate: None,
            seams: None,
            carriers: vec![],
            pop: None,
            loose: vec![],
            sheet: None,
            note: None,
            menu: None,
            submenu: None,
            tip: None,
            cargo: None,
            target: None,
            landing: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: Side::Here,
            tucked: vec![],
            gone: vec![],
            news: false,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> smooth_compose::ShadowLook {
        shadow_look(st.cfg.look.shadow, st.pal.dark)
    }
    fn liquid(st: &State) -> smooth_compose::Liquid {
        liquid(&st.cfg.look.liquid)
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        // Liquid glass that bends what is really behind it looks at the screen; only while it is wanted.
        let liquid = &st.cfg.look.liquid;
        if !(liquid.honest && !liquid.off() && !solid && wall.is_none()) {
            self.screen = None;
        } else if self.screen.is_none() {
            let m = &self.m;
            self.screen = Screen::new(&self.gfx.compositor, (m.x, m.y, m.w, m.h), &[self.show, self.input]).ok();
        }
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => match &self.screen {
                Some(s) => Backdrop::Screen(s.surface.clone()),
                None => Backdrop::Live,
            },
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st), Self::liquid(st), st.pal.dark)?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.note, &mut self.menu, &mut self.submenu, &mut self.tip, &mut self.cargo].into_iter().flatten())
        {
            s.redo(&cx, &self.style)?;
        }
        let cx = Cx { ctx: self.ctx.apart(), ..cx };
        for (_, s) in &mut self.loose {
            s.redo(&cx, &self.style)?;
        }
        if let Some(p) = &self.plate {
            p.0.style(&self.style, &st.glass_pal(&What::Island(Island::Apps)))?;
        }
        self.target = None;
        if let Some(f) = self.landing.take() {
            self.panels.Children()?.Remove(&f.visual)?;
        }
        Ok(())
    }
    /// The line where a carried island will be put, above everything on the bar.
    fn show_landing(&mut self, st: &State, motion: Motion, to: Option<Rect>) -> Result<()> {
        let k = self.scale;
        match (to, &self.landing) {
            (Some(r), f) => {
                if f.is_none() {
                    let f = Frame::new(&self.gfx, (self.m.w as f32, self.m.h as f32), 0.0, st.pal.accent)?;
                    self.panels.Children()?.InsertAtTop(&f.visual)?;
                    self.landing = Some(f);
                }
                let r = px(r, k);
                self.landing.iter().try_for_each(|f| f.go(r, r.w.min(r.h) / 2.0, motion.follow(), motion.popover()))
            }
            (None, Some(f)) if f.at().is_some() => f.hide(motion.popover()),
            _ => Ok(()),
        }
    }

    /// Liquid glass here looks at the screen.
    pub fn seeing(&self) -> bool {
        self.screen.is_some()
    }
    /// The graphics card cannot keep up with that, or its driver is gone.
    pub fn trouble(&self) -> Option<smooth_compose::screen::Trouble> {
        self.screen.as_ref()?.trouble()
    }
    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool, sides: &[Rim]) {
        self.reserve_sides(sides);
        if !on {
            self.strip = None;
            return;
        }
        let height = (layout::strip(st) * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.cfg.bar.edge.into(), height);
    }
    /// Keep maximised windows off the islands at the other edges.
    fn reserve_sides(&mut self, rims: &[Rim]) {
        let (gone, kept) = std::mem::take(&mut self.sides).into_iter().partition(|s: &(Rim, Strip, isize)| !rims.contains(&s.0));
        self.sides = kept;
        let_go(gone);
        for r in rims.iter().copied() {
            if !self.sides.iter().any(|s| s.0 == r) {
                let Ok(h) = win::anchor() else { continue };
                self.sides.push((r, Strip::new(h, win::STRIP), h));
            }
            let deep = if r.side() { layout::SIDE } else { layout::STRIP };
            if let Some(s) = self.sides.iter().find(|s| s.0 == r) {
                s.1.set(&self.m, r, (deep * self.scale).round() as i32);
            }
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::strip(st) + if st.cfg.bar.stand == Stand::Islands { 4.0 - layout::MARGIN } else { 0.0 }) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        let_go(std::mem::take(&mut self.sides));
    }

    /// Bring everything on this screen in line with the state.
    /// A window is held and only its place changed: it goes there at once, and nothing else is looked at.
    fn follow(&mut self, st: &State, motion: Motion) -> Result<bool> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let (s, to) = if st.settings_moving.is_some() {
            let Some(s) = self.sheet.as_mut().filter(|s| matches!(s.what, What::Settings(_))) else { return Ok(false) };
            let size = views::size(st, &self.gfx.shared, self.ctx, &s.what);
            (s, layout::settings(st, self.ctx, size))
        } else {
            let Some(l) = st.loose.iter().find(|l| Some(l.id) == st.loose_held && l.monitor == self.m.id) else { return Ok(false) };
            let Some((_, s)) = self.loose.iter_mut().find(|s| s.0 == l.id && s.1.what == l.what) else { return Ok(false) };
            let size = views::size(st, &self.gfx.shared, self.ctx.apart(), &s.what);
            (s, layout::loose(st, self.ctx, l, size))
        };
        if (s.rect.w, s.rect.h) != (to.w, to.h) {
            return Ok(false);
        }
        s.put(&cx, to)?;
        Ok(true)
    }
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let held = st.settings_moving.is_some() || st.loose_held.is_some();
        if held && dirty == views::topic::PLACE && self.follow(st, motion)? {
            return Ok(());
        }
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, side, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.side), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let here = st.order_on(self.m.id);
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what).filter(|i| here.contains(i))?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        // While one is carried the others stay where they are, whatever room it will need.
        if let Some(h) = shown.held {
            for (i, r) in places.iter_mut().filter(|p| p.0 != h.0) {
                let now = self.bar.iter().find(|b| b.0 == *i && matches!(b.1.what, What::Island(_))).map(|b| b.1.rect);
                if let Some(now) = now.filter(|n| (n.w - r.w).abs() < 0.5 && (n.h - r.h).abs() < 0.5) {
                    *r = now;
                }
            }
        }
        self.show_landing(st, motion, shown.landing.filter(|l| l.0 == self.m.id).map(|l| l.1))?;
        self.lay_plate(st, motion, &places)?;
        let apart = shown.held.filter(|h| h.2.is_some()).map(|h| h.0);
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        if self.alone && st.cfg.bar.dock(Island::Pill).is_none() {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x, y)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
                if let Some(y) = y {
                    p.1.y = y - p.1.h / 2.0;
                }
            }
        }
        let ctx = self.ctx;
        let rim = |p: &Option<Panel>| p.as_ref().map_or(st.cfg.bar.edge.into(), |p| layout::rim_at(st, ctx, p.from));
        let (pop_rim, tip_rim) = (rim(&panel), rim(&tip));
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    let shuts = !matches!(s.what, What::Island(_)) && matches!(what, What::Island(_));
                    // Only the way of the iPhone grows out of the island; the others take its place.
                    let whole = (opens || shuts) && !held && !unseen && st.cfg.look.appear != smooth_core::config::Appear::Ios;
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen || whole => None,
                        _ if opens => motion.unfold(),
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    let a = layout::anchor(st.cfg.bar.rim(*i));
                    s.glass.set_anchor(a.0, a.1)?;
                    s.update(&cx, &what, *r, dirty, spring)?;
                    // So does the pill where it has more to say than its place holds.
                    let over = *i == Island::Pill && places.iter().any(|(o, q)| o != i && q.x < r.right() && r.x < q.right() && q.y < r.bottom() && r.y < q.bottom());
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                    }
                    if opens || held || over {
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if whole && opens {
                        let from = (r.x + r.w * a.0, if st.cfg.bar.rim(*i) == Rim::Top { r.y } else { r.bottom() });
                        s.glass.pop_in((from.0 * self.scale, from.1 * self.scale), motion.popover())?;
                    } else if whole {
                        s.glass.renew(motion.popover())?;
                    }
                    if *i == Island::Apps {
                        s.page.opened(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, layout::anchor(st.cfg.bar.rim(*i)))?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if !self.wants(st, *i) {
                        self.gone.push(*i);
                    }
                    if first || self.gone.contains(i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            self.gone.retain(|g| *g != i);
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        self.settle(st, motion, apart);
        if first {
            self.carry(st, motion, None, |i| self.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                What::Settings(_) => layout::settings(st, cx.ctx, s),
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Start if st.cfg.bar.start_place == StartPlace::Middle => layout::middle(cx.ctx, s),
                What::Menu(Menu::Reset) => {
                    let window = What::Settings(crate::state::Page::General);
                    layout::settings(st, cx.ctx, views::size(st, &sh, cx.ctx, &window)).center(s.0, s.1)
                }
                What::Menu(Menu::Beside(_)) if p.from.w > 0.0 => layout::over(cx.ctx, p.from, s),
                What::Menu(_) if p.from.w > 0.0 => layout::next_list(cx.ctx, p.from, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                What::Tip(t) if t.starts_with(views::games::TIP) && !places.iter().any(|q| q.1.contains(p.from.cx(), p.from.cy())) => layout::next_to(cx.ctx, p.from, s),
                // A picture of what a row of the settings does goes beside their window, and covers nothing in it.
                What::Tip(t) if t.starts_with(views::scene::TIP) => {
                    let page = What::Settings(crate::state::Page::General);
                    let w = layout::settings(st, cx.ctx, views::size(st, &sh, cx.ctx, &page));
                    layout::by_window(cx.ctx, w, p.from, s)
                }
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 9.0 + crate::surface::lens_height(st) } else { 9.0 }),
                w if floats(st, w) => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        // A notification stands above the pill or the clock, or in the corner while something else is open there.
        let isle = |i: Island| places.iter().find(|p| p.0 == st.cfg.bar.host(i).unwrap_or(i)).map(|p| p.1);
        let pill = match st.cfg.alerts.place {
            AlertPlace::Corner => None,
            AlertPlace::Clock => isle(Island::Clock).or_else(|| isle(Island::Pill)),
            _ => places.iter().find(|i| i.0 == Island::Pill).map(|i| i.1),
        };
        let busy: Vec<Rect> = places.iter().map(|i| i.1).chain(floating(&panel, false).or_else(|| floating(&panel, true)).map(|p| rect_of(&p))).collect();
        let note_at = || {
            let s = views::size(st, &sh, cx.ctx, &What::Note);
            let above = pill.map(|p| layout::above(st, cx.ctx, p, s, 10.0));
            above.filter(|r| !busy.iter().any(|b| b.x < r.right() && r.x < b.right() && b.y < r.bottom() && r.y < b.bottom())).unwrap_or_else(|| layout::corner(st, cx.ctx, s))
        };
        // Pulled away from the bar, or put back: the same surface goes on.
        let loose: Vec<&crate::loose::Loose> = st.loose.iter().filter(|l| l.monitor == self.m.id && !self.kept_off).collect();
        let order: Vec<u8> = self.loose.iter().map(|l| l.0).collect();
        let opens = |w: &What| panel.as_ref().is_some_and(|p| p.what == *w);
        for l in &loose {
            let known = self.loose.iter().any(|s| s.0 == l.id);
            if !known && !opens(&l.what) && self.pop.as_ref().is_some_and(|s| s.what == l.what) {
                let s = self.pop.take().unwrap();
                s.glass.set_anchor(0.5, 0.5)?;
                self.loose.push((l.id, s));
            }
        }
        let mut k = 0;
        while k < self.loose.len() {
            if loose.iter().any(|l| l.id == self.loose[k].0) {
                k += 1;
                continue;
            }
            let (_, s) = self.loose.remove(k);
            if self.pop.is_none() && opens(&s.what) {
                let (x, y) = layout::anchor(pop_rim);
                s.glass.set_anchor(x, y)?;
                self.pop = Some(s);
            } else {
                s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                self.leaving.push((s, None));
            }
        }
        {
            let cx = Cx { ctx: cx.ctx.apart(), ..cx };
            for l in &loose {
                let r = layout::loose(st, cx.ctx, l, views::size(st, &sh, cx.ctx, &l.what));
                match self.loose.iter_mut().find(|s| s.0 == l.id) {
                    Some((_, s)) => {
                        let on = if st.loose_held == Some(l.id) { None } else { motion.follow().filter(|_| s.what == l.what).or(motion.panel()) };
                        s.update(&cx, &l.what, r, dirty, on)?;
                    }
                    None => {
                        let s = Surface::new(&cx, &self.style, size, &l.what, r, (0.5, 0.5))?;
                        self.panels.Children()?.InsertAtBottom(&s.glass.root)?;
                        s.glass.pop_in((r.cx() * self.scale, r.cy() * self.scale), motion.popover())?;
                        self.loose.push((l.id, s));
                    }
                }
            }
        }
        self.loose.sort_by_key(|s| loose.iter().position(|l| l.id == s.0));
        // The front one lies above the others, and all of them below what the bar opens.
        if self.loose.len() > 1 && !self.loose.iter().map(|l| l.0).eq(order.iter().copied()) {
            let kids = self.panels.Children()?;
            for (_, s) in self.loose.iter().rev() {
                kids.Remove(&s.glass.root)?;
                kids.InsertAtBottom(&s.glass.root)?;
            }
        }
        let note = st.note_apart(self.m.id).filter(|_| !self.kept_off).map(|_| Panel { what: What::Note, monitor: self.m.id, from: rect(0.0, 0.0, 0.0, 0.0) });
        let slots = [
            (&mut self.pop, floating(&panel, false), layout::anchor(pop_rim)),
            (&mut self.sheet, floating(&panel, true), (0.5, 0.5)),
            (&mut self.note, note, (0.5, 0.5)),
            (&mut self.menu, menu, (0.0, 0.0)),
            (&mut self.submenu, side, (0.0, 0.0)),
            (&mut self.tip, tip, layout::anchor(tip_rim)),
        ];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = if p.what == What::Note { note_at() } else { rect_of(&p) };
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what || st.settings_moving.is_some() && matches!(p.what, What::Settings(_));
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| s.what == p.what).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = if p.what == What::Note { note_at() } else { rect_of(&p) };
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(Menu::Reset) => (r.cx(), r.cy()),
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ if anchor == layout::anchor(Rim::Bottom) => (p.from.cx(), r.bottom()),
                        _ if anchor == layout::anchor(Rim::Top) => (p.from.cx(), r.y),
                        _ => (r.x + r.w * anchor.0, p.from.cy()),
                    };
                    s.glass.little(matches!(p.what, What::Menu(_) | What::Tip(_)));
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.6) } else { motion.popover() };
                    s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time)?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = match c.what() {
            What::Ferried(_) => views::home::FERRIED,
            What::Lifted(_) => views::quick::LIFTED,
            _ => views::widgets::PREVIEW,
        };
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.target().is_some_and(|t| t.0 == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((c.what(), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.pictures = Pictures::default();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0, self.scale);
            self.pictures = Pictures { of: list, at: None };
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.target()).filter(|t| t.0 == self.m.id).map(|t| t.1.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = match st.cfg.bar.rim(Island::Apps) {
            Rim::Bottom => rect(r.x, r.y, r.w, self.ctx.h - r.y),
            Rim::Top => rect(r.x, 0.0, r.w, r.bottom()),
            Rim::Left => rect(0.0, r.y, r.right(), r.h),
            Rim::Right => rect(r.x, r.y, self.ctx.w - r.x, r.h),
        };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// The islands that were put into one, and where each of them is on the desktop.
    pub fn parts(&self, st: &State, host: Island) -> Vec<(Island, Rect)> {
        let Some(r) = self.island(host) else { return vec![] };
        let down = st.cfg.bar.upright(host);
        let all = views::bar::places(st, &self.gfx.shared, self.ctx, host);
        all.into_iter().map(|(i, a, b)| (i, if down { rect(r.x, r.y + a, r.w, b - a) } else { rect(r.x + a, r.y, b - a, r.h) })).collect()
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs.clear();
            self.pictures = Pictures::default();
        } else {
            let after = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().mul_f32(1.4) };
            let all = self.thumbs.count() == list.len();
            if self.pictures.want(list, all, Instant::now() + after) {
                // Those of another program do not wait for the new ones: the glass is on its way already.
                self.thumbs.keep(&self.pictures.of);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// The plate behind the islands: made, moved or taken away.
    fn lay_plate(&mut self, st: &State, motion: Motion, places: &[(Island, Rect)]) -> Result<()> {
        let Some(r) = layout::plate(st, self.ctx, places) else {
            self.seams = None;
            if let Some(p) = self.plate.take() {
                self.bars.Children()?.Remove(&p.1.visual)?;
                for (_, s) in &self.bar {
                    s.glass.bare(false)?;
                }
            }
            return Ok(());
        };
        let (at, radius) = layout::plate_glass(st, r);
        let shape = smooth_compose::glass::Shape { rect: px(at, self.scale), radius: radius * self.scale };
        let a = layout::anchor(st.cfg.bar.edge.into());
        if let Some(p) = &mut self.plate {
            p.0.set_anchor(a.0, a.1)?;
            if p.0.target() != shape {
                p.0.move_to(shape, motion.retreat())?;
            }
            p.2 = r;
            return self.lay_seams(st, motion, r, places);
        }
        let g = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
        g.set_anchor(a.0, a.1)?;
        g.move_to(shape, None)?;
        g.style(&self.style, &st.glass_pal(&What::Island(Island::Apps)))?;
        let c = Carrier::new(&self.gfx, &g)?;
        self.bars.Children()?.InsertAtBottom(&c.visual)?;
        c.stow()?;
        g.show()?;
        self.plate = Some((g, c, r, false));
        self.lay_seams(st, motion, r, places)
    }
    /// The thin lines between the islands on the plate. Painted only when one of them has moved.
    fn lay_seams(&mut self, st: &State, motion: Motion, plate: Rect, places: &[(Island, Rect)]) -> Result<()> {
        let Some((glass, ..)) = &self.plate else { return Ok(()) };
        let (all, c) = (layout::seams(st, places), st.pal.text.alpha(0.22));
        let here: Vec<Rect> = all.iter().map(|r| r.offset(-plate.x, -plate.y)).collect();
        if self.seams.as_ref().is_some_and(|s| s.1 == here && s.2 == c && !s.0.stale()) || self.seams.is_none() && here.is_empty() {
            return Ok(());
        }
        if self.seams.is_none() {
            let l = self.gfx.layer()?;
            glass.content.Children()?.InsertAtTop(&l.visual)?;
            self.seams = Some((l, vec![], c));
        }
        let Some((l, was, colour)) = &mut self.seams else { return Ok(()) };
        l.paint(plate.w, plate.h, self.scale, |p| here.iter().for_each(|r| p.fill(*r, 0.75, c)))?;
        // Tied to where the plate rests, as all that lies in glass.
        glass.pin(&l.visual.cast()?, (plate.w * self.scale).ceil(), (plate.h * self.scale).ceil())?;
        (*was, *colour) = (here, c);
        // They come while the islands are on their way to their places.
        smooth_compose::glass::fade(&l.visual, Some(0.0), 1.0, motion.content_in(), Duration::ZERO)
    }
    /// The plate comes and goes with the row, and the islands on it have no glass of their own. One that is carried
    /// away from it, or shows by itself, or is higher than the plate does.
    fn settle(&mut self, st: &State, motion: Motion, apart: Option<Island>) {
        let on = self.side == Side::Here && !self.tucked.contains(&st.cfg.bar.row());
        let Some((_, c, r, was)) = &mut self.plate else { return };
        if on != std::mem::replace(was, on) {
            let away = Away { x: 0.0, y: if st.cfg.bar.edge == Edge::Bottom { self.ctx.h - r.y } else { -r.bottom() } * self.scale, scale: 1.0 };
            let _ = if on { c.enter(away, motion.retreat(), Duration::ZERO, motion.content_out()) } else { c.leave(away, motion.sink(), Duration::ZERO, motion.popover()) };
        }
        for (i, s) in self.bar.iter().filter(|b| on || !self.gone.contains(&b.0)) {
            let _ = s.glass.bare(on && layout::on_plate(st, *i) && apart != Some(*i) && s.rect.h <= views::bar::PILL_H + 1.0);
        }
    }
    /// Whether a point is on the plate behind the islands.
    pub fn on_plate(&self, x: f32, y: f32) -> bool {
        self.plate.as_ref().is_some_and(|p| p.3 && p.2.contains(x, y))
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        } else if !self.kept_off {
            // And one along the islands of each edge that is put away: no longer than they are, the rest of that edge
            // belongs to the windows.
            for (_, r) in self.threads(st) {
                let r = px(r, k);
                v.push((r.x as i32, r.y as i32, r.right().ceil() as i32, r.bottom().ceil() as i32, 0));
            }
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        if let Some(p) = self.plate.as_ref().filter(|p| p.3) {
            let r = px(p.2, k);
            v.push((r.x as i32, r.y as i32, r.right().ceil() as i32, r.bottom().ceil() as i32, 0));
        }
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self
            .bar
            .iter()
            .filter(|b| self.shows(b.0))
            .map(|b| &b.1)
            .chain(self.loose.iter().map(|l| &l.1))
            .chain([&self.pop, &self.sheet, &self.note, &self.menu, &self.submenu].into_iter().flatten())
        {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(&s.what, s.rect.h.min(s.rect.w)) * k) as i32));
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    /// Whether a part of an edge is put away now.
    pub fn hides(&self, n: Nook) -> bool {
        self.tucked.contains(&n)
    }
    /// Whether an island is in sight.
    pub fn shows(&self, i: Island) -> bool {
        !self.gone.contains(&i)
    }
    /// Whether it should be.
    fn wants(&self, st: &State, i: Island) -> bool {
        self.side.shows(i) && (!self.tucked.contains(&st.cfg.bar.nook(i)) || i == Island::Pill && (self.news || self.side == Side::Pill))
    }
    /// The part of an edge a thing on the bar belongs to, by where it is.
    pub fn nook_at(&self, st: &State, from: Rect) -> Nook {
        let rim = layout::rim_at(st, self.ctx, from);
        let far = |r: Rect| (r.cx() - from.cx()).hypot(r.cy() - from.cy());
        let near = self.bar.iter().filter(|b| st.cfg.bar.rim(b.0) == rim);
        // On it, or else beside the one whose middle is the nearest.
        let on = near.clone().find(|b| b.1.rect.inset(-2.0, -2.0).contains(from.cx(), from.cy()));
        on.or_else(|| near.min_by(|a, b| far(a.1.rect).total_cmp(&far(b.1.rect)))).map_or(st.cfg.bar.row(), |b| st.cfg.bar.nook(b.0))
    }
    /// Where the islands of a part of an edge are, in sight or not.
    pub fn along(&self, st: &State, n: Nook) -> Option<Rect> {
        let all = self.bar.iter().filter(|b| st.cfg.bar.nook(b.0) == n).map(|b| b.1.rect);
        all.reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        })
    }
    /// Where the islands belong here now, whatever is open or being carried.
    pub fn at_rest(&self, st: &State) -> Vec<(Island, Rect)> {
        layout::islands(st, &self.gfx.shared, &mut self.ctx.clone(), None)
    }
    /// The part of the edge of the bar at a point along it: that of the islands there, or else the corner or the middle
    /// the point is in.
    pub fn part_at(&self, st: &State, x: f32) -> Nook {
        let rim = st.cfg.bar.edge.into();
        let spans = [Stretch::Start, Stretch::Middle, Stretch::End].map(|part| (part, self.along(st, Nook { rim, part }).map(|r| (r.x, r.right()))));
        Nook { rim, part: part_of(x, self.ctx.w, &spans) }
    }
    /// Lines at the very edge of the screen that bring back what is put away there. At the edge of the bar each reaches
    /// over its whole third of the screen.
    fn threads(&self, st: &State) -> Vec<(Nook, Rect)> {
        let w = 2.0;
        let line = |n: Nook| {
            let mut q = self.along(st, n)?;
            if n.rim == st.cfg.bar.edge.into() {
                let (a, b) = third(n.part, self.ctx.w);
                let (l, r) = (q.x.min(a), q.right().max(b));
                (q.x, q.w) = (l, r - l);
            }
            Some((
                n,
                match n.rim {
                    Rim::Bottom => rect(q.x, self.ctx.h - w, q.w, w),
                    Rim::Top => rect(q.x, 0.0, q.w, w),
                    Rim::Left => rect(0.0, q.y, w, q.h),
                    Rim::Right => rect(self.ctx.w - w, q.y, w, q.h),
                },
            ))
        };
        self.tucked.iter().filter_map(|n| line(*n)).collect()
    }
    /// The part of an edge put away that a point touches.
    pub fn touching(&self, st: &State, x: f32, y: f32) -> Option<Nook> {
        let here = self.part_at(st, x);
        let mine = |n: Nook| n.rim != here.rim || n == here;
        self.threads(st).into_iter().find(|(n, r)| mine(*n) && r.inset(-1.5, -1.5).contains(x, y)).map(|t| t.0)
    }
    /// The part of the monitor the islands of a part of an edge need: `left, top, right, bottom` on the desktop.
    pub fn area_of(&self, st: &State, n: Nook) -> Option<(i32, i32, i32, i32)> {
        if n == st.cfg.bar.row() && self.bar.iter().any(|b| st.cfg.bar.dock(b.0).is_none()) {
            return Some(self.area(st));
        }
        let q = px(self.along(st, n)?, self.scale).offset(self.m.x as f32, self.m.y as f32);
        Some((q.x as i32, q.y as i32, q.right() as i32, q.bottom() as i32))
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        match st.cfg.bar.rim(i) {
            Rim::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Rim::Top => rect(r.x, 0.0, r.w, r.cy()),
            Rim::Left => rect(0.0, r.y, r.cx(), r.h),
            Rim::Right => rect(r.cx(), r.y, self.ctx.w - r.cx(), r.h),
        }
    }

    /// Everything that is seen here, front to back, in pixels of the desktop.
    pub fn places(&self) -> Vec<Rect> {
        let slots = [Slot::Side, Slot::Menu, Slot::Note, Slot::Sheet, Slot::Pop].into_iter().chain(self.loose_slots());
        let all = slots.chain(self.bar.iter().filter(|b| self.shows(b.0)).map(|b| Slot::Bar(b.0)));
        all.filter_map(|s| Some(crate::surface::px(self.surface(s)?.rect, self.scale).offset(self.m.x as f32, self.m.y as f32))).collect()
    }
    /// Stop looking at the screen, if it does.
    pub fn look_away(&mut self) -> bool {
        self.screen.take().is_some()
    }
    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (id, s) in &mut self.loose {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Loose(*id));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Note, &mut self.note), (Slot::Menu, &mut self.menu), (Slot::Side, &mut self.submenu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Side => self.submenu.as_ref(),
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Note => self.note.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Loose(id) => self.loose.iter().find(|l| l.0 == id).map(|l| &l.1),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let ctx = if matches!(s, Slot::Loose(_)) { self.ctx.apart() } else { self.ctx };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Side => self.submenu.as_mut(),
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Note => self.note.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Loose(id) => self.loose.iter_mut().find(|l| l.0 == id).map(|l| &mut l.1),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// Those pulled away from the bar, the front one first.
    pub fn loose_slots(&self) -> impl Iterator<Item = Slot> + '_ {
        self.loose.iter().rev().map(|l| Slot::Loose(l.0))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Side, Slot::Menu, Slot::Note, Slot::Sheet, Slot::Pop];
        slots.extend(self.loose_slots());
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        // So does the pill, for a moment.
        let (pill, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|b| b.0 == Island::Pill);
        slots.extend(open.into_iter().chain(pill).chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                let on = self.to_the_edge(st, i, f.rect).contains(x, y);
                on.then(|| if st.cfg.bar.rim(i).side() { (f.rect.w / 2.0, y - f.rect.y) } else { (x - f.rect.x, f.rect.h / 2.0) })
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    /// Whether a point is on an island that is not in the row.
    pub fn on_dock(&self, st: &State, x: f32, y: f32) -> bool {
        self.bar.iter().any(|(i, s)| st.cfg.bar.dock(*i).is_some() && s.rect.inset(-24.0, -24.0).contains(x, y))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            let rim = st.cfg.bar.rim(i);
            let over = (if rim.side() { s.rect.w } else { 44.0 } + 32.0) * self.scale;
            // Over its own edge.
            let (dx, dy) = match rim {
                Rim::Bottom => (0.0, over),
                Rim::Top => (0.0, -over),
                Rim::Left => (-over, 0.0),
                Rim::Right => (over, 0.0),
            };
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone || rim != st.cfg.bar.edge.into() { dx } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps && !rim.side() {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: if rim.side() { dx } else { pull * 0.6 }, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    /// `tucked`: the parts of edges that are away while the rest stays. Tells whether anything has changed.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, tucked: Vec<Nook>, news: bool, from: Option<f32>) -> bool {
        let hidden = !self.shows(Island::Pill);
        let was = std::mem::replace(&mut self.side, side);
        let other = std::mem::replace(&mut self.tucked, tucked) != self.tucked;
        self.news = news;
        if was != side && side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= hidden && self.alone != alone;
            self.alone = alone;
        }
        let turn: Vec<(Island, bool)> = self.bar.iter().map(|b| (b.0, self.wants(st, b.0))).filter(|(i, on)| *on != self.shows(*i)).collect();
        if was == side && turn.is_empty() {
            if other {
                self.settle(st, motion, None);
                self.mask(st);
            }
            return other;
        }
        for (i, on) in &turn {
            self.gone.retain(|g| g != i);
            if !on {
                self.gone.push(*i);
            }
        }
        self.settle(st, motion, None);
        let time = self.carry(st, motion, from, |i| turn.iter().find(|t| t.0 == i).map(|t| t.1));
        if was == side {
            self.mask(st);
            return true;
        }
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
        true
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && !st.cfg.bar.rim(i).side() && (!up || matches!(s.what, What::Island(_)))) else { return };
        if layout::on_plate(st, i) {
            return;
        }
        let dy = if st.cfg.bar.rim(i) == Rim::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let lead = views::bar::lead(st, &self.gfx.shared, self.ctx, Island::Pill);
        let to = px(views::bar::shot_place(st)?.offset(pill.x + lead, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self
            .bar
            .iter_mut()
            .map(|b| &mut b.1)
            .chain(self.loose.iter_mut().map(|l| &mut l.1))
            .chain([&mut self.pop, &mut self.sheet, &mut self.note, &mut self.menu, &mut self.submenu, &mut self.tip, &mut self.cargo].into_iter().flatten())
        {
            soon(s.tick(now));
        }
        soon(self.plate.as_ref().and_then(|p| p.0.tick(now).ok().flatten()));
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.pictures.at.is_some_and(|t| now >= t) {
            let list = self.wanted_pictures();
            self.pictures = Pictures { of: list.clone(), at: None };
            self.thumbs.show(&list, 9.0, self.scale);
        }
        soon(self.pictures.at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

/// Give strips back, and then their windows.
fn let_go(strips: Vec<(Rim, Strip, isize)>) {
    for (_, strip, window) in strips {
        drop(strip);
        win::destroy(window);
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        let_go(std::mem::take(&mut self.sides));
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_of_windows_come_in_time() {
        let (t, ms) = (Instant::now(), Duration::from_millis);
        let one = |h: isize, x: f32| vec![(h, rect(x, 0.0, 300.0, 180.0))];
        let mut p = Pictures::default();
        assert!(p.want(one(1, 0.0), false, t));
        // The bar is drawn again and again meanwhile.
        for n in 1..9 {
            assert!(!p.want(one(1, 0.0), false, t + ms(50 * n)));
            assert_eq!(p.at, Some(t), "put off");
        }
        // Shown by now: nothing more to do.
        p.at = None;
        assert!(!p.want(one(1, 0.0), true, t + ms(500)) && p.at.is_none());
        // On to the next program, and the next.
        assert!(p.want(one(2, 80.0), true, t + ms(600)) && p.at == Some(t + ms(600)));
        assert!(p.want(one(3, 160.0), false, t + ms(700)) && p.at == Some(t + ms(700)));
        // One that did not come is tried again.
        p.at = None;
        assert!(!p.want(one(3, 160.0), false, t + ms(900)) && p.at.is_some());
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        {
            assert_eq!(grows_from(&st, &What::Start), None, "Start always floats in the middle");
            for what in [What::Home, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), None, "the pill opens a popup, it does not stretch");
                assert!(floats(&st, &what));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), None, "the quick settings always pop up");
            assert!(floats(&st, &What::Quick(Quick::Main)));
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
        // Dynamic, as at first: out of the island they belong to.
        st.cfg.bar.dynamic = true;
        for what in [What::Home, What::Start, What::Clips, What::Code, What::Shot, What::Update] {
            assert_eq!(grows_from(&st, &what), Some(Island::Pill));
            assert!(!floats(&st, &what));
        }
        assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), Some(Island::Status));
        assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        st.cfg.bar.start_place = StartPlace::Middle;
        assert_eq!(grows_from(&st, &What::Start), None, "it was put there on purpose");
        st.cfg.bar.order.retain(|i| *i != Island::Status);
        assert!(floats(&st, &What::Quick(Quick::Main)), "nothing to grow out of");
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
    #[test]
    fn the_edge_is_in_three_parts() {
        use Stretch::*;
        let none = [(Start, None), (Middle, None), (End, None)];
        let at = |x: f32, spans: &[(Stretch, Option<(f32, f32)>)]| part_of(x, 900.0, spans);
        assert_eq!([0.0, 299.0, 301.0, 450.0, 599.0, 601.0, 900.0].map(|x| at(x, &none)), [Start, Start, Middle, Middle, Middle, End, End]);
        // Islands of the middle that reach into a corner still belong to the middle.
        let wide = [(Start, Some((0.0, 90.0))), (Middle, Some((200.0, 640.0))), (End, None)];
        assert_eq!([50.0, 150.0, 250.0, 630.0, 700.0].map(|x| at(x, &wide)), [Start, Start, Middle, Middle, End]);
        assert_eq!((third(Start, 900.0), third(End, 900.0)), ((0.0, 300.0), (600.0, 900.0)));
    }
}
