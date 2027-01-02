//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::flow::Flow;
use crate::state::{Act, Field, State, What};
use crate::ui::{draw_sprite, Ctx, Drawn, Out, Spot, Sprite, Ui};
use crate::views;
use smooth_compose::glass::{fade, go, put, scale, zoom};
use smooth_compose::parts::{glide, soft_edges, soft_ends, Caret, Frame, Lens, LensShape, Marquee, Wave};
use smooth_compose::play;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_core::color::Color;
use smooth_core::config::{Edge, Hover, Island, Roll};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// What painting needs to know.
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
}

const TILE: f32 = 480.0;

/// How the icons near the pointer follow it, in units of the interface, for a bar along the bottom (negative rise
/// is up); `None` when only the one under it answers.
pub fn lens_units(h: Hover) -> Option<LensShape> {
    // Gaps of the bar stay open: the icon under the pointer and its neighbours grow by less than they step aside.
    (h == Hover::Magnify).then_some(LensShape { reach: 120.0, grow: 1.55, rise: 0.0, part: 5.0, part_reach: 170.0 })
}
/// The middle of something, `half` of it on either side, kept between 0 and `all`.
fn kept_in(at: f32, half: f32, all: f32) -> f32 {
    at.min(all - half).max(half)
}
#[cfg(test)]
#[test]
fn a_carried_icon_stays_on_its_island() {
    assert_eq!([-400.0, 5.0, 150.0, 295.0, 2000.0].map(|x| kept_in(x, 20.0, 300.0)), [20.0, 20.0, 150.0, 280.0, 280.0]);
}
/// `lens_units` in physical pixels, rising away from whichever edge the bar is on.
pub fn lens_shape(st: &State, k: f32) -> Option<LensShape> {
    let s = lens_units(st.cfg.look.hover)?;
    let up = if st.cfg.bar.ground(Island::Apps) == Edge::Bottom { k } else { -k };
    Some(LensShape { reach: s.reach * k, grow: s.grow, rise: s.rise * up, part: s.part * k, part_reach: s.part_reach * k })
}
/// How far above its place an icon under the pointer may reach, in units of the interface.
pub fn lens_height(st: &State) -> f32 {
    lens_units(st.cfg.look.hover).map_or(0.0, |s| st.cfg.bar.icon_size * (s.grow - 1.0) + s.rise.abs())
}

/// A corner drawn `q` round on `r`, as round as the interface is set to be: for what the compositor draws, as
/// the painter does for the rest.
fn rounded(q: f32, r: Rect) -> f32 {
    smooth_compose::painter::corner(q, r.w, r.h)
}

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
}

/// The scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    clip: ContainerVisual,
    scroller: ContainerVisual,
    strips: BTreeMap<i32, Layer>,
    hover: Frame,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    thumb: SpriteVisual,
    area: Rect,
    total: f32,
    scroll: f32,
    out: Out,
    /// What the list was picked by.
    stamp: String,
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, area: Rect, total: f32) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = Frame::new(cx.gfx, (a.w, total * k), 0.0, cx.st.pal.glow)?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.st.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        Ok(Body { clip, scroller, strips: BTreeMap::new(), hover, ring: None, focus: None, caret: None, thumb, area, total, scroll: 0.0, out: Out::default(), stamp: String::new() })
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool) -> Result<()> {
        let k = cx.scale;
        let last = ((self.total / TILE).ceil() as i32 - 1).max(0);
        let from = (((self.scroll - TILE * 0.5) / TILE).floor() as i32).clamp(0, last);
        let to = (((self.scroll + self.area.h + TILE * 0.5) / TILE).floor() as i32).clamp(0, last);
        let kids = self.scroller.Children()?;
        self.strips.retain(|i, l| {
            let keep = (from - !again as i32..=to + !again as i32).contains(i);
            if !keep {
                let _ = kids.Remove(&l.visual);
            }
            keep
        });
        for i in from..=to {
            if self.strips.contains_key(&i) && !again {
                continue;
            }
            let y = i as f32 * TILE;
            let h = TILE.min(self.total - y).max(1.0);
            let fresh = !self.strips.contains_key(&i);
            if fresh {
                self.strips.insert(i, cx.gfx.layer()?);
            }
            let l = &self.strips[&i];
            let out = &mut self.out;
            l.paint(self.area.w, h, k, |p| {
                p.inner(rect(0.0, -y, self.area.w, self.total), |p| {
                    let mut ui = Ui::new(p, cx.st, views::inside(cx.st, cx.ctx, w));
                    views::body(&mut ui, w);
                    *out = ui.out;
                })
            })?;
            if fresh {
                let top = (y * k).round();
                l.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
                if self.limit() > 0.0 {
                    soft_edges(cx.gfx, l, &self.scroller.cast()?, top, self.area.h * k, self.total * k, 26.0 * k)?;
                }
                kids.InsertAtBottom(&l.visual)?;
            }
        }
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, (self.area.w * k, self.total * k), (2.0 * k).round(), cx.st.pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), rounded(q, r) * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    kids.Remove(&f.visual)?;
                }
            }
        }
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.st.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    /// Put the mark on the right edge where the scrolling has got to.
    fn mark(&self, k: f32, spring: Option<Spring>) -> Result<()> {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        let y = (self.area.h - h) * self.scroll / self.limit().max(1.0);
        self.thumb.SetSize(Vector2 { X: (3.0 * k).round(), Y: h * k })?;
        glide(&self.thumb, ((self.area.w - 4.0) * k).round(), y * k, spring)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.scroll = to;
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        // Show for a moment where we are.
        self.mark(cx.scale, spring)?;
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
    /// Begin where the page before this one had got to.
    fn resume(&mut self, cx: &Cx, w: &What, at: f32) -> Result<()> {
        self.scroll = at.clamp(0.0, self.limit());
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(self.scroll * cx.scale).round(), None)?;
        self.mark(cx.scale, None)
    }
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
    /// The sign of Start, if it flows: inside the picture.
    flow: Option<RefCell<Flow>>,
}

/// The wheel has gone through the apps: what is on its way, and how. Physical pixels.
struct Rolling {
    /// How many places the row moves to the left.
    by: f32,
    row: Rect,
    slot: f32,
    how: Roll,
    /// The unit of time of it all.
    time: Duration,
}
impl Rolling {
    /// When a sprite sets out: by where it is on the row now, from the side everything moves to, so that none runs into the next.
    fn after(&self, x: f32) -> Duration {
        let far = if self.by > 0.0 { x - self.row.x } else { self.row.right() - x } / self.slot;
        let step = match self.how {
            Roll::Drum | Roll::Flip => 0.1,
            _ => 0.0,
        };
        self.time.mul_f32(step * far.clamp(0.0, 12.0))
    }
    /// The middle of the place from which a sprite comes to `r`.
    fn start(&self, r: Rect) -> f32 {
        r.cx() + if self.how.travels() { self.by * self.slot } else { 0.0 }
    }
    fn spring(&self, motion: &Motion) -> Option<Spring> {
        motion.follow().map(|s| Spring::new(s.omega * 0.8, 1.0))
    }
    /// A picture takes its place at `r`; `old` if it was in the row before.
    fn enter(&self, motion: &Motion, holder: &ContainerVisual, pic: &Visual, r: Rect, old: bool) -> Result<()> {
        let (after, on) = (self.after(self.start(r)), self.spring(motion));
        let up = self.by.signum() * r.h;
        if self.how.travels() {
            let from = (!old).then_some(r.x + self.by * self.slot);
            if let Some(x) = from {
                glide(holder, x, r.y, None)?;
            }
            soft_ends(pic, &holder.cast()?, r.w, self.row.x, self.row.right(), self.slot * 0.42)?;
            go(holder, h!("Offset.X"), from, r.x, on, after)?;
            return go(holder, h!("Offset.Y"), None, r.y, on, Duration::ZERO);
        }
        glide(holder, r.x, r.y, None)?;
        match self.how {
            Roll::Drum => {
                go(pic, h!("Offset.Y"), Some(up * 0.9), 0.0, on, after)?;
                go(pic, h!("Scale.Y"), Some(0.3), 1.0, on, after)?;
                fade(holder, Some(0.0), 1.0, self.time, after)
            }
            // The other side shows once the first one has turned away.
            Roll::Flip => go(pic, h!("Scale.X"), Some(0.0), 1.0, on.map(|s| Spring::new(s.omega * 1.4, 0.8)), after + self.time.mul_f32(0.75)),
            _ => {
                scale(pic, Some(1.18), 1.0, on, after)?;
                fade(holder, Some(0.0), 1.0, self.time.mul_f32(1.4), after)
            }
        }
    }
    /// A picture leaves the row from `r`. Returns how long that takes.
    fn leave(&self, motion: &Motion, holder: &ContainerVisual, pic: &Visual, r: Rect) -> Result<Duration> {
        let (after, on) = (self.after(r.cx()), self.spring(motion));
        match self.how {
            Roll::Drum => {
                go(pic, h!("Offset.Y"), None, -self.by.signum() * r.h * 0.9, on, after)?;
                go(pic, h!("Scale.Y"), None, 0.3, on, after)?;
                fade(holder, None, 0.0, self.time, after)?;
            }
            Roll::Flip => {
                go(pic, h!("Scale.X"), None, 0.0, motion.retreat().map(|s| Spring::new(s.omega * 2.2, 1.0)), after)?;
                fade(holder, None, 0.0, self.time.mul_f32(0.3), after + self.time.mul_f32(0.7))?;
            }
            Roll::Melt => {
                scale(pic, None, 0.72, on, after)?;
                fade(holder, None, 0.0, self.time, after)?;
            }
            _ => {
                soft_ends(pic, &holder.cast()?, r.w, self.row.x, self.row.right(), self.slot * 0.42)?;
                go(holder, h!("Offset.X"), None, r.x - self.by * self.slot, on, after)?;
                return Ok(after + self.time * 4);
            }
        }
        Ok(after + self.time * 2)
    }
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
    /// Rises a little under the pointer, or settles back.
    Rise(bool),
    /// Rocks to and fro once.
    Sway,
    /// Squashes and stretches once.
    Jelly,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// One content of the glass. Another panel is a new page fading in; another list under the
/// same chrome keeps this page and cross-fades only the list.
pub struct Page {
    root: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    size: Rect,
    body: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    pill: Option<(smooth_core::color::Color, Frame)>,
    sprites: HashMap<String, Live>,
    /// On their way out: from where to take them, and when.
    gone: Vec<(ContainerVisual, Visual, Instant)>,
    start_open: bool,
    /// Which app came first in the row, and the row whose ends the icons fade at.
    rolled: Option<usize>,
    ends: Option<Rect>,
    /// Until then the apps are on their way, and painting again must not send them off anew.
    rolling: Option<Instant>,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    pub out: Out,
}

impl Page {
    fn new(cx: &Cx, glass: &Glass) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        glass.content.Children()?.InsertAtTop(&root)?;
        glass.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            root,
            above,
            chrome,
            size: Rect::default(),
            body: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            pill: None,
            marquee: None,
            sprites: HashMap::new(),
            gone: vec![],
            start_open: false,
            rolled: None,
            ends: None,
            rolling: None,
            held: None,
            out: Out::default(),
        })
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The list that was there fades out under the new one, then goes.
    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = cx.motion.content_out();
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    /// `at`: the glass' target in units of the interface. `swap`: another list under the same
    /// chrome, so the list cross-fades and starts at its top, however alike the two lists are.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool) -> Result<()> {
        let k = cx.scale;
        let p = px(at, k);
        if (p.w, p.h) != (self.size.w, self.size.h) {
            self.size = p;
            glass.pin(&self.root, p.w, p.h)?;
            glass.pin(&self.above, p.w, p.h)?;
            // These are as large as the page.
            for f in [self.hover.take(), self.ring.take(), self.focus.take(), self.pill.take().map(|p| p.1)].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        let mut out = Out::default();
        self.chrome.paint(at.w, at.h, k, |p| {
            out = views::page(p, cx.st, cx.ctx, w);
        })?;
        self.out = out;
        self.parts(cx)?;
        self.sprites(cx)?;
        let (was_y, stamp_was) = self.body.as_ref().map(|b| (b.area.y, b.stamp.clone())).unzip();
        match self.out.body {
            Some((area, total)) => {
                if swap || self.body.as_ref().is_none_or(|b| b.area != area || b.total != total) {
                    let was = self.body.take();
                    let mut b = Body::new(cx, &self.root, area, total)?;
                    if swap {
                        b.scroll = 0.0;
                        fade(&b.clip, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        if let Some(old) = was {
                            self.retire(cx, old)?;
                        }
                    } else if let Some(old) = was {
                        self.drop_part(&old.clip);
                        b.scroll = old.scroll.clamp(0.0, b.limit());
                        glide(&b.scroller, 0.0, -(b.scroll * k).round(), None)?;
                    } else if matches!(w, What::Settings(_)) && cx.st.settings_down > 0.0 {
                        // Brought back from among the apps: where they were left.
                        b.scroll = cx.st.settings_down.clamp(0.0, b.limit());
                        glide(&b.scroller, 0.0, -(b.scroll * k).round(), None)?;
                    }
                    // It must be in its place before it is seen for the first time.
                    b.mark(k, None)?;
                    b.stamp = stamp_was.unwrap_or_default();
                    self.body = Some(b);
                }
                let b = self.body.as_mut().unwrap();
                b.paint(cx, w, true)?;
                // Other programs in the list because of what the user did: they come softly, and from where they were.
                let stamp = views::stamp(cx.st, w);
                if b.stamp != stamp {
                    let known = !std::mem::replace(&mut b.stamp, stamp).is_empty() || was_y.is_some();
                    if known && !swap {
                        fade(&b.clip, Some(0.25), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        let y = px(area, k).y;
                        if let Some(from) = was_y.map(|v| px(rect(0.0, v, 0.0, 0.0), k).y).filter(|v| *v != y) {
                            go(&b.clip, h!("Offset.Y"), Some(y + (from - y).clamp(-16.0 * k, 16.0 * k)), y, cx.motion.follow(), Duration::ZERO)?;
                        }
                    }
                }
            }
            None => {
                if let Some(b) = self.body.take() {
                    if swap {
                        self.retire(cx, b)?;
                    } else {
                        self.drop_part(&b.clip);
                    }
                }
            }
        }
        if swap {
            // Places have new numbers: no frame may stay on the place it had.
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        }
        Ok(())
    }

    fn parts(&mut self, cx: &Cx) -> Result<()> {
        let (k, pal, kids) = (cx.scale, &cx.st.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), rounded(q, r) * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.pill {
            Some((r, col)) => {
                let r = px(r, k);
                if self.pill.is_none() {
                    let f = Frame::new(cx.gfx, area, 0.0, col)?;
                    kids.InsertBelow(&f.visual, &self.chrome.visual)?;
                    self.pill = Some((col, f));
                }
                let (was, f) = self.pill.as_mut().unwrap();
                if *was != col {
                    *was = col;
                    f.color(cx.gfx, col)?;
                }
                f.go(r, r.h / 2.0, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some((_, f)) = self.pill.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.drop_part(&w.2.visual);
                        }
                        let w = Wave::new(cx.gfx, r, c)?;
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some(w) = self.wave.take() {
                    self.drop_part(&w.2.visual);
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.drop_part(&m.2.visual);
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s)?;
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.drop_part(&m.2.visual);
                }
            }
        }
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove.
    fn sprites(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        let was = std::mem::replace(&mut self.rolled, self.out.rolled.map(|r| r.0));
        let row = self.out.rolled.map(|r| px(r.1, k));
        let roll = match (was, self.rolled, row) {
            (Some(a), Some(b), Some(row)) if a != b && !first && !cx.motion.reduced && self.held.is_none() => {
                Some(Rolling { by: b as f32 - a as f32, row, slot: views::bar::slot_on(cx.st, cx.ctx.monitor) * k, how: cx.st.cfg.look.roll, time: cx.motion.content_in() })
            }
            _ => None,
        };
        if let Some(o) = &roll {
            self.rolling = Some(Instant::now() + o.time * 8);
        }
        let rolling = self.rolling.is_some_and(|t| Instant::now() < t);
        if roll.as_ref().is_some_and(|r| r.how.travels()) {
            self.ends = row;
        } else if self.ends.is_some() && self.ends != row {
            // The row has another place or length now: nothing may fade where its ends were.
            self.ends = None;
            for (_, l) in old.values().filter_map(|l| l.pic.as_ref()) {
                put(&l.visual, h!("Opacity"), 1.0)?;
            }
        }
        for s in &list {
            let r = px(s.r, k);
            // The mark of Start stays where it is.
            let roll = roll.as_ref().filter(|_| !s.draw.of_start());
            let was = if roll.is_some_and(|r| !r.how.travels()) { None } else { old.remove(&s.key) };
            let fresh = was.is_none();
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, dot: None, flow: None });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, (self.size.w * 4.0, self.size.h * 2.0), 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    match roll {
                        // A new one lights up when its icon is there.
                        Some(o) => d.go_after(r, q, o.spring(&cx.motion), o.time, o.after(o.start(r)) + if fresh { o.time } else { Duration::ZERO })?,
                        None => d.go(r, q, cx.motion.follow(), cx.motion.content_in())?,
                    }
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if let Drawn::Flow(paints, sign) = &s.draw {
                        if live.flow.as_ref().is_none_or(|f| changed || f.borrow().stale()) {
                            let f = Flow::new(cx.gfx, paints, *sign, s.r.w, k, self.start_open)?;
                            if l.stale() {
                                // Nothing of its own: it only holds the sign.
                                l.paint(1.0, 1.0, 1.0, |_| {})?;
                            }
                            for v in [&l.visual.cast::<Visual>()?, &holder.cast()?] {
                                v.SetSize(Vector2 { X: r.w, Y: r.h })?;
                            }
                            l.visual.Children()?.RemoveAll()?;
                            l.visual.Children()?.InsertAtTop(f.visual())?;
                            live.flow = Some(RefCell::new(f));
                        }
                    } else if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow.
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, cx.st, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if fresh {
                        // The app marks turn around their centre, other icons stand on the screen edge.
                        let (x, y) = match s.draw {
                            Drawn::Logo | Drawn::Flow(..) => (r.w / 2.0, r.h / 2.0),
                            _ => (r.w / 2.0, self.ground(cx, r.h)),
                        };
                        l.visual.SetCenterPoint(Vector3 { X: x, Y: y, Z: 0.0 })?;
                    }
                    if fresh && s.magnify {
                        holder.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: self.ground(cx, r.h), Z: 0.0 })?;
                        // Start stays as it is under the lens.
                        let lens = lens_shape(cx.st, k).filter(|_| !s.draw.of_start());
                        if let Some(shape) = lens.filter(|_| !cx.motion.reduced && !cx.st.cfg.bar.upright(Island::Apps)) {
                            cx.lens.attach(&holder.cast()?, shape)?;
                        }
                    }
                    if let Some(o) = roll {
                        o.enter(&cx.motion, holder, &l.visual.cast()?, r, !fresh)?;
                    } else if self.held.as_deref() != Some(&s.key) && !(rolling && !fresh && live.sprite.r == s.r) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh))?;
                    }
                    if fresh && !first && roll.is_none() {
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                    }
                    if let (Some(f), true) = (&live.flow, fresh && !first) {
                        f.borrow_mut().appear(cx.motion, Duration::ZERO)?;
                    } else if fresh && !first && roll.is_none() {
                        scale(&l.visual, Some(0.35), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                    }
                }
            }
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let out = cx.motion.popover();
        for (_, l) in old {
            if let (Some(o), Some((holder, p))) = (&roll, &l.pic) {
                let time = o.leave(&cx.motion, holder, &p.visual.cast()?, px(l.sprite.r, k))?;
                self.gone.push((self.above.clone(), holder.cast()?, Instant::now() + time));
                continue;
            }
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, l)), _) => {
                    zoom(&l.visual, None, 0.4, out)?;
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        Ok(())
    }
    /// Put a held sprite under the pointer.
    pub fn carry(&self, key: &str, at: f32, down: bool, k: f32) -> Result<()> {
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            if self.ends.is_some() {
                put(&l.1.visual, h!("Opacity"), 1.0)?;
            }
            // Over the end of the island nothing is painted: the icon stops there, however far it is pulled.
            let (half, all) = if down { (s.r.h / 2.0, self.size.h) } else { (s.r.w / 2.0, self.size.w) };
            let at = kept_in(at, half + 6.0, all);
            let (x, y) = if down { (s.r.x, at - s.r.h / 2.0) } else { (at - s.r.w / 2.0, s.r.y) };
            glide(&l.0, (x * k).round(), (y * k).round(), None)?;
        }
        Ok(())
    }

    /// The side of a picture that is towards the edge of the screen.
    fn ground(&self, cx: &Cx, h: f32) -> f32 {
        if cx.st.cfg.bar.ground(Island::Apps) == Edge::Bottom {
            h
        } else {
            0.0
        }
    }
    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        if key.starts_with(views::bar::START) && !key.contains('#') {
            // All its islands.
            let keys: Vec<_> = self.sprites.keys().filter(|k| k.strip_prefix(key).is_some_and(|k| k.starts_with('#'))).collect();
            return keys.into_iter().try_for_each(|k| self.poke(cx, k, p));
        }
        if let Some(f) = self.sprites.get(key).and_then(|l| l.flow.as_ref()) {
            // It gives way in its own shapes.
            return match p {
                Poke::Down | Poke::Up => f.borrow_mut().press(matches!(p, Poke::Down), cx.motion),
                _ => Ok(()),
            };
        }
        let Some((_, l)) = self.sprites.get(key).and_then(|l| l.pic.as_ref()) else { return Ok(()) };
        let up = if cx.st.cfg.bar.ground(Island::Apps) == Edge::Bottom { cx.scale } else { -cx.scale };
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, high * up, cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, 7.0 * up, cx.motion.bounce()),
            Poke::Rise(on) => go(&v, h!("Offset.Y"), None, if on { -5.0 * up } else { 0.0 }, cx.motion.bounce(), Duration::ZERO),
            Poke::Sway => play::rock(&v, 12.0, cx.motion.lasting(720.0), Duration::ZERO),
            Poke::Jelly => play::jelly(&v, cx.motion.lasting(760.0), Duration::ZERO),
        }
    }
    /// Show once how the icons answer the pointer, as if it went along them: right after another way was chosen.
    pub fn show_hover(&self, cx: &Cx) -> Result<()> {
        if cx.motion.reduced {
            return Ok(());
        }
        let k = cx.scale;
        let mut icons: Vec<(Rect, Visual, bool)> =
            self.sprites.values().filter(|l| l.sprite.magnify).filter_map(|l| Some((l.sprite.r, l.pic.as_ref()?.1.visual.cast().ok()?, l.sprite.draw.of_start()))).collect();
        icons.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let (Some(first), Some(last)) = (icons.first(), icons.last()) else { return Ok(()) };
        if lens_shape(cx.st, k).is_some() {
            return cx.lens.sweep((first.0.x - 20.0) * k, (last.0.right() + 20.0) * k, cx.motion.lasting(240.0 + 110.0 * icons.len() as f32));
        }
        let up = if cx.st.cfg.bar.ground(Island::Apps) == Edge::Bottom { k } else { -k };
        // The Start mark moves in its own way; the apps answer one after another.
        for (i, (_, v, _)) in icons.iter().filter(|i| !i.2).enumerate() {
            let after = cx.motion.lasting(90.0 * i as f32);
            match cx.st.cfg.look.hover {
                Hover::Lift => play::bump(v, h!("Offset.Y"), 0.0, -5.0 * up, cx.motion.lasting(560.0), after)?,
                Hover::Sway => play::rock(v, 12.0, cx.motion.lasting(720.0), after)?,
                Hover::Jelly => play::jelly(v, cx.motion.lasting(760.0), after)?,
                _ => {}
            }
        }
        Ok(())
    }
    /// The pictures come out one after another, starting at the pointer. `x` is where that is on the page.
    pub fn emerge(&self, cx: &Cx, x: f32, after: Duration) -> Result<()> {
        let down = if cx.st.cfg.bar.ground(Island::Apps) == Edge::Bottom { 30.0 } else { -30.0 } * cx.scale;
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let far = (l.sprite.r.cx() - x).abs();
            let after = after + cx.motion.wave(far * 2.2);
            if let Some(f) = &l.flow {
                f.borrow_mut().appear(cx.motion, after)?;
                continue;
            }
            let Some((_, p)) = &l.pic else { continue };
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            go(&p.visual, h!("Offset.Y"), on.map(|_| down), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    /// Called only for a new page. Repainting or changing the theme keeps the logo at rest.
    fn reveal_logo(&self, cx: &Cx) -> Result<()> {
        for live in self.sprites.values() {
            if let (Drawn::Logo, Some((_, picture))) = (&live.sprite.draw, &live.pic) {
                crate::logo::enter(&picture.visual.cast()?, cx.motion)?;
            }
        }
        Ok(())
    }

    fn flow(&self) -> Option<&RefCell<Flow>> {
        self.sprites.values().find_map(|l| l.flow.as_ref())
    }
    /// Paint the next movement of the mark before it is needed; false when nothing is left to paint.
    pub fn prepare(&self, cx: &Cx) -> Result<bool> {
        self.flow().map_or(Ok(false), |f| f.borrow_mut().prepare_next(cx.motion))
    }
    /// The pointer has left the mark.
    pub fn calm(&self, cx: &Cx) -> Result<()> {
        self.flow().map_or(Ok(()), |f| f.borrow_mut().hover(false, cx.motion))
    }
    /// The mark takes another shape while Start is open.
    pub fn opened(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.start_open, on) == on {
            return Ok(());
        }
        self.flow().map_or(Ok(()), |f| f.borrow_mut().opened(on, cx.motion))
    }
    /// The pointer has come to the mark.
    pub fn sail(&self, cx: &Cx) -> Result<()> {
        self.flow().map_or(Ok(()), |f| f.borrow_mut().hover(true, cx.motion))
    }

    /// A place gives way under the finger and lights up from there; `None` when it is let go.
    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            Place::Body(_) => self.body.as_ref().map(|b| &b.hover),
        };
        if let Some(f) = frame {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        let Some(((x, y), (r, q))) = at.zip(self.spot(p).and_then(|s| Some((s.r, rounded(s.glow?, s.r))))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = cx.st.pal.glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match (p, &self.body) {
            (Place::Body(_), Some(b)) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            _ => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        if let Some(b) = self.body.as_ref().filter(|b| b.area.contains(x, y)) {
            let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
            // Between the things of a list the window can be held, as anywhere else.
            let hold = || self.out.spots.iter().position(|s| matches!(s.act, Act::MovePanel)).map(Place::Chrome);
            return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(Place::Body).or_else(hold);
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) => self.body.as_ref()?.out.spots.get(i),
        }
    }
    /// A row of the settings by its name: how far down the page it is.
    pub fn row(&self, name: &str) -> Option<f32> {
        self.out.rows.iter().find(|r| r.0 == name).map(|r| r.1)
    }
    /// What the first row found in the settings does.
    pub fn found(&self) -> Option<crate::state::Act> {
        let spots = &self.body.as_ref()?.out.spots;
        spots.iter().find(|s| matches!(s.act, crate::state::Act::SettingsRow(..))).map(|s| s.act.clone())
    }
    /// How far down the list is.
    pub fn down(&self) -> f32 {
        self.body.as_ref().map_or(0.0, |b| b.scroll)
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(match (p, &self.body) {
            (Place::Body(_), Some(b)) => r.offset(b.area.x, b.area.y - b.scroll),
            _ => r,
        })
    }
    /// A point of the page in the terms of the scrolled part: from its top, scrolling included; and where
    /// that part is seen on the page.
    pub fn in_body(&self, x: f32, y: f32) -> Option<(f32, f32, Rect)> {
        let b = self.body.as_ref()?;
        Some((x - b.area.x, y - b.area.y + b.scroll, b.area))
    }
    /// Whether something in the scrolled part can be seen.
    pub fn in_view(&self, r: Rect) -> bool {
        self.body.as_ref().is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above the scrolled part, the part itself, the rest.
    pub fn order(&self) -> Vec<Place> {
        // The window itself is held by the pointer only.
        let chrome = (0..self.out.spots.len()).filter(|i| !matches!(self.out.spots[*i].act, Act::MovePanel)).map(Place::Chrome);
        let Some(b) = &self.body else { return chrome.collect() };
        let (top, bottom): (Vec<_>, Vec<_>) = chrome.partition(|p| matches!(p, Place::Chrome(i) if self.out.spots[*i].r.y < b.area.y));
        top.into_iter().chain((0..b.out.spots.len()).map(Place::Body)).chain(bottom).collect()
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.r, rounded(s.glow?, s.r)))));
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback());
        // A small icon on bare glass needs more light than a button to be seen under the pointer.
        let c = cx.st.pal.glow;
        let icon = p.and_then(|p| self.spot(p)).is_some_and(|s| matches!(s.act, Act::Tray(_)));
        let light = if icon { c.alpha((c.a * 2.8).min(0.5)) } else { c };
        // Within a list the highlight slides, across the page it does not.
        let near = |f: &Frame, r: Rect| {
            spring.filter(|_| {
                f.at().is_some_and(|a| (a.w - r.w).abs() < 1.0 && (a.cx() - r.cx()).abs().min((a.cy() - r.cy()).abs()) < 1.0 && (a.cx() - r.cx()).hypot(a.cy() - r.cy()) < r.w.max(r.h) * 1.6)
            })
        };
        let mut done = [false; 2];
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = Frame::new(cx.gfx, (self.size.w, self.size.h), 0.0, cx.st.pal.glow)?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.chrome.visual)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                f.color(cx.gfx, light)?;
                let r = px(r, k);
                f.go(r, q * k, near(f, r), time)?;
                done[0] = true;
            }
            Some((Place::Body(_), r, q)) => {
                if let Some(b) = &self.body {
                    let r = px(r, k);
                    b.hover.color(cx.gfx, light)?;
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                    done[1] = true;
                }
            }
            None => {}
        }
        if let Some(f) = self.hover.as_ref().filter(|_| !done[0]) {
            f.hide(time)?;
        }
        if let Some(b) = self.body.as_ref().filter(|_| !done[1]) {
            b.hover.hide(time)?;
        }
        Ok(())
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        if let Some(f) = self.body.as_ref().and_then(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, rounded(s.glow.unwrap_or(10.0), s.r)))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.st.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) => {
                let Some(b) = &mut self.body else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled part into view.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        match self.body.as_mut().and_then(|b| Some((b.out.ring?.0, b))) {
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    /// Go straight to `y` of the scrolled part, as far as it goes.
    pub fn scroll_to(&mut self, cx: &Cx, w: &What, y: f32) -> Result<()> {
        match self.body.as_mut() {
            Some(b) => b.resume(cx, w, y),
            None => Ok(()),
        }
    }
    /// Move to `y` of the scrolled part, as far as it goes.
    pub fn glide_to(&mut self, cx: &Cx, w: &What, y: f32) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        match self.body.as_mut() {
            Some(b) => b.go(cx, w, y, spring),
            None => Ok(()),
        }
    }
    /// Returns whether there was anything to scroll. The pointer may be anywhere on the page.
    pub fn scroll(&mut self, cx: &Cx, w: &What, by: f32) -> Result<bool> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        match self.body.as_mut().filter(|b| b.limit() > 0.0) {
            Some(b) => b.go(cx, w, b.scroll + by, spring).map(|_| true),
            None => Ok(false),
        }
    }

    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self, glass: &Glass) {
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        self.gone.iter().map(|g| g.2).min()
    }
}

pub struct Surface {
    pub what: What,
    key: views::Key,
    /// The list under the chrome changed since anyone asked: places have new numbers.
    pub swapped: bool,
    pub glass: Glass,
    pub page: Page,
    old: Vec<(Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
    /// Where the view begins below the top of the glass.
    top: f32,
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows.
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32)) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_)) {
            glass.over()?;
        }
        glass.style(style, &cx.st.glass_pal(what))?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let mut s = Surface {
            what: what.clone(),
            key: views::key(cx.st, what),
            swapped: false,
            page: Page::new(cx, &glass)?,
            glass,
            old: vec![],
            rect: r,
            top: if cx.ctx.loose { views::top(what) } else { 0.0 },
        };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.page.paint(cx, &s.glass, what, r, false)?;
        s.page.reveal_logo(cx)?;
        Ok(s)
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: views::radius(&self.what, r.h.min(r.w)) * cx.scale }
    }
    /// To another place at once, as it is.
    pub fn put(&mut self, cx: &Cx, r: Rect) -> Result<()> {
        self.rect = r;
        self.glass.move_to(self.shape(cx, r), None)
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u32, spring: Option<Spring>) -> Result<()> {
        let key = views::key(cx.st, what);
        let mut change = views::change(&self.key, &key);
        let other = self.what != *what;
        if change == views::Change::InPlace && other && !views::flows(&self.what, what) {
            change = views::Change::Page;
        }
        // An island that opens into its panel where it stands becomes glass as panels have it.
        let (was, pal) = (cx.st.glass_pal(&self.what), cx.st.glass_pal(what));
        if other && (was.tint, was.bright) != (pal.tint, pal.bright) {
            self.glass.recolour(&pal)?;
        }
        self.what = what.clone();
        self.top = if cx.ctx.loose { views::top(what) } else { 0.0 };
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        if change == views::Change::Content {
            // The chrome is painted again where it stands; only the list cross-fades.
            self.key = key;
            self.swapped = true;
            self.page.paint(cx, &self.glass, what, r, true)?;
        } else if change == views::Change::Page {
            self.key = key;
            let ring = self.page.ring.as_ref().and_then(|f| f.at());
            let mut next = Page::new(cx, &self.glass)?;
            // The selection frame crosses over from the old page.
            if let Some(at) = ring {
                let f = Frame::new(cx.gfx, (px(r, cx.scale).w, px(r, cx.scale).h), (2.0 * cx.scale).round(), cx.st.pal.accent)?;
                f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
                next.root.Children()?.InsertAtTop(&f.visual)?;
                next.size = px(r, cx.scale);
                self.glass.pin(&next.root, next.size.w, next.size.h)?;
                self.glass.pin(&next.above, next.size.w, next.size.h)?;
                next.ring = Some(f);
            }
            next.paint(cx, &self.glass, what, r, false)?;
            next.reveal_logo(cx)?;
            let (out, into) = (cx.motion.content_out(), cx.motion.content_in());
            if !into.is_zero() {
                let (ax, ay) = self.glass.anchor();
                for v in [&next.root, &next.above] {
                    fade(v, Some(0.0), 1.0, into, out.mul_f32(0.5))?;
                    // It opens up together with the glass.
                    v.SetCenterPoint(Vector3 { X: next.size.w * ax, Y: next.size.h * ay, Z: 0.0 })?;
                    zoom(v, Some(0.97), 1.0, into * 2)?;
                }
            }
            let was = std::mem::replace(&mut self.page, next);
            was.leave(out)?;
            self.old.push((was, Instant::now() + out));
        } else if sized || other || dirty & views::topics_of(cx.st, what) != 0 {
            self.page.paint(cx, &self.glass, what, r, false)?;
        }
        self.rect = r;
        self.glass.move_to(self.shape(cx, r), spring)
    }
    /// Colours or sizes changed: start over, without a transition.
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, &cx.st.glass_pal(&self.what))?;
        for (p, _) in self.old.drain(..) {
            p.remove(&self.glass);
        }
        let mut next = Page::new(cx, &self.glass)?;
        next.paint(cx, &self.glass, &self.what, self.rect, false)?;
        if let (Some(b), Some(old)) = (&mut next.body, &self.page.body) {
            b.resume(cx, &self.what, old.scroll)?;
        }
        std::mem::replace(&mut self.page, next).remove(&self.glass);
        Ok(())
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    /// The same as a point of the view, whatever its window has around it.
    pub fn within(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.local(x, y).map(|(x, y)| (x, y - self.top))
    }
    /// The size of the view.
    pub fn view(&self) -> (f32, f32) {
        (self.rect.w, self.rect.h - self.top)
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let glass = &self.glass;
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove(glass);
            }
            now < *t
        });
        let a = self.glass.tick(now).ok().flatten();
        let b = self.page.tick(now);
        self.old.iter().map(|o| o.1).chain(a).chain(b).min()
    }
}
