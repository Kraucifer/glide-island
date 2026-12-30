//! The sign of Start on the bar, for the signs that flow: which of its movements is seen, and how far it has got.
//! Each movement is painted when it is first needed (`Reel`); after that the compositor plays it alone.
use crate::sign::{self, Film, Paints, Reel as Way};
use smooth_compose::glass::fade;
use smooth_compose::reel::Reel;
use smooth_compose::{Gfx, Layer, Painter};
use smooth_core::config::StartSign;
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::Vector3;

/// Frames in a second: enough for the fastest screens.
const RATE: f32 = 120.0;
/// Shutting is a little quicker than opening.
const BACK: f32 = 1.22;
/// How long one movement takes over from another it does not follow from.
const MELT: f32 = 80.0;
/// How many frames are painted at once.
const FEW: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Show {
    /// At rest while Start is shut, or open.
    Still(bool),
    Play(Way),
}

/// What is seen, and from which moment of it to which it goes; in milliseconds of the movement.
#[derive(Clone, Copy, Debug)]
struct Run {
    show: Show,
    from: f32,
    to: f32,
    began: Instant,
    /// Before it sets out, and on its way.
    wait: Duration,
    time: Duration,
}
impl Run {
    fn still(open: bool) -> Run {
        Run { show: Show::Still(open), from: 0.0, to: 0.0, began: Instant::now(), wait: Duration::ZERO, time: Duration::ZERO }
    }
    fn at(&self, now: Instant) -> f32 {
        let gone = now.duration_since(self.began).saturating_sub(self.wait);
        let k = if self.time.is_zero() { 1.0 } else { (gone.as_secs_f32() / self.time.as_secs_f32()).min(1.0) };
        self.from + (self.to - self.from) * k
    }
    fn over(&self, now: Instant) -> bool {
        now.duration_since(self.began) >= self.wait + self.time
    }
}

/// What to do next: a movement, from where to where, how much of its time that takes, and whether it goes on
/// from what is seen, without a melt.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Next {
    way: Way,
    from: f32,
    to: f32,
    ms: f32,
    smooth: bool,
}
/// The lengths that decide it.
#[derive(Clone, Copy, Debug)]
struct Lengths {
    press: f32,
    hold: f32,
    /// When a click has let go of the sign, and when it ends.
    free: f32,
    open: f32,
}
/// Start opens or shuts while `show` has got to `at`. `rest`: it stands there.
fn turned(show: Show, at: f32, rest: bool, open: bool, l: Lengths) -> Next {
    let go = |way, from: f32, to: f32, smooth| Next { way, from, to, ms: (to - from).abs(), smooth };
    if open {
        return match show {
            // The finger is hardly up: it opens as it lifts, once it has given way.
            Show::Play(Way::Press) if at <= l.hold + 40.0 => go(Way::Click, at.min(l.hold), l.open + l.hold, true),
            Show::Play(Way::Open) => go(Way::Open, at, l.open, true),
            _ => go(Way::Open, 0.0, l.open, rest),
        };
    }
    let (from, smooth) = match show {
        Show::Play(Way::Open) => (at, true),
        Show::Play(Way::Click) => ((at - l.hold).max(0.0), at >= l.free),
        _ => (l.open, rest),
    };
    let n = go(Way::Open, from, 0.0, smooth);
    Next { ms: n.ms / BACK, ..n }
}
/// The finger comes down or goes up while Start is shut.
fn pressed(show: Show, at: f32, rest: bool, down: bool, l: Lengths) -> Option<Next> {
    let go = |from: f32, to: f32, smooth| Some(Next { way: Way::Press, from, to, ms: (to - from).abs(), smooth });
    match (show, down) {
        // Again before it was quite up: back down the same way.
        (Show::Play(Way::Press), true) if !rest => go(at, l.hold, true),
        (_, true) => go(0.0, l.hold, rest),
        (Show::Play(Way::Press), false) => go(at, l.press, true),
        _ => None,
    }
}

struct Track {
    body: Reel,
    /// The light, where it comes and goes.
    light: Option<Reel>,
    ms: f32,
}

pub struct Flow {
    gfx: Rc<Gfx>,
    root: ContainerVisual,
    paints: Rc<Paints>,
    sign: StartSign,
    /// The side of the sign in units of the interface, and pixels in each.
    side: f32,
    scale: f32,
    /// What it stands on, and the light around that.
    under: Vec<(Layer, bool)>,
    tracks: HashMap<Show, Track>,
    run: Run,
    open: bool,
    lit: bool,
    lengths: Lengths,
}
impl Flow {
    pub fn new(gfx: &Rc<Gfx>, paints: &Rc<Paints>, sign: StartSign, side: f32, scale: f32, open: bool) -> Result<Flow> {
        let (press, click, turn) = (Film::load(sign, paints.look(), Way::Press), Film::load(sign, paints.look(), Way::Click), Film::load(sign, paints.look(), Way::Open));
        let mut f = Flow {
            gfx: gfx.clone(),
            root: gfx.compositor.CreateContainerVisual()?,
            paints: paints.clone(),
            sign,
            side,
            scale,
            under: vec![],
            tracks: HashMap::new(),
            run: Run::still(open),
            open,
            lit: open || !paints.sometimes(),
            lengths: Lengths { press: press.ms, hold: press.hold, free: click.free, open: turn.ms },
        };
        f.ground()?;
        f.track(f.run.show)?;
        fade(&f.tracks[&f.run.show].body.visual, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        Ok(f)
    }
    pub fn visual(&self) -> &ContainerVisual {
        &self.root
    }
    pub fn stale(&self) -> bool {
        self.under.iter().any(|u| u.0.stale()) || self.tracks.values().any(|t| t.body.stale())
    }
    /// The margin around the sign in pixels, and a frame with it.
    fn frame(&self) -> (u32, u32) {
        let m = (self.paints.margin(self.side) * self.scale).ceil() as u32;
        (m, (self.side * self.scale).round() as u32 + 2 * m)
    }
    fn ground(&mut self) -> Result<()> {
        let (m, all) = self.frame();
        let (long, place) = ((all as f32 - 0.01) / self.scale, m as f32 / self.scale);
        let r = rect(place, place, self.side, self.side);
        for light in [true, false] {
            if !(if light { self.paints.ground_lit() } else { self.paints.on_ground() }) {
                continue;
            }
            let l = self.gfx.layer()?;
            l.paint(long, long, self.scale, |p| if light { sign::ground_light(p, &self.paints, r) } else { sign::ground(p, &self.paints, r) })?;
            l.visual.SetOffset(Vector3 { X: -(m as f32), Y: -(m as f32), Z: 0.0 })?;
            if light {
                l.visual.SetOpacity(if self.lit { 1.0 } else { 0.0 })?;
            }
            self.root.Children()?.InsertAtTop(&l.visual)?;
            self.under.push((l, light));
        }
        Ok(())
    }
    /// Paint a movement, if that has not been done.
    fn track(&mut self, show: Show) -> Result<()> {
        if self.tracks.contains_key(&show) {
            return Ok(());
        }
        let (m, side) = self.frame();
        let film = match show {
            Show::Still(_) => None,
            Show::Play(w) => Some(Film::load(self.sign, self.paints.look(), w)),
        };
        let ms = film.as_ref().map_or(0.0, |f| f.ms);
        let n = Reel::fits((ms * RATE / 1000.0).round() as u32 + 1, side);
        let frames: Vec<sign::Frame> = match (&film, show) {
            (Some(f), _) => (0..n).map(|i| f.at(ms * i as f32 / (n - 1).max(1) as f32)).collect(),
            (None, show) => vec![sign::still(self.sign, self.paints.look(), show == Show::Still(true))],
        };
        let k = self.scale;
        let c = &*self.paints;
        // A few at a time: a blur across the whole row takes far longer than one across each part.
        let few = |p: &Painter, paint: &dyn Fn(&Painter, sign::Frames, Rect)| {
            for (n, part) in frames.chunks(FEW).enumerate() {
                let each = |i: usize| rect(((n * FEW + i) as u32 * side + m) as f32 / k, m as f32 / k, self.side, self.side);
                let area = rect((n * FEW) as f32 * side as f32 / k, 0.0, (part.len() as u32 * side) as f32 / k, side as f32 / k);
                paint(p, &|p, one| part.iter().enumerate().for_each(|(i, f)| one(p, f, each(i))), area);
            }
        };
        let apart = c.sometimes() && sign::own_light(c);
        let body = Reel::new(&self.gfx, n, side, k, |p| few(p, &|p, all, area| sign::bodies(p, c, all, area, self.side, !apart)))?;
        let glow = if apart { Some(Reel::new(&self.gfx, n, side, k, |p| few(p, &|p, all, area| sign::light(p, c, all, area, self.side)))?) } else { None };
        body.visual.SetOpacity(0.0)?;
        body.place(-(m as f32), -(m as f32))?;
        if let Some(g) = &glow {
            // Inside the movement it belongs to, so that both are seen or not; the frame it is cut to is the same.
            body.visual.Children()?.InsertAtBottom(&g.visual)?;
            g.visual.SetOpacity(if self.lit { 1.0 } else { 0.0 })?;
        }
        self.root.Children()?.InsertAtTop(&body.visual)?;
        self.tracks.insert(show, Track { body, light: glow, ms });
        Ok(())
    }
    /// Paint one of those that are still missing; the likeliest first.
    pub fn prepare_next(&mut self, motion: Motion) -> Result<bool> {
        let next = [Way::Hover, Way::Press, Way::Click, Way::Open, Way::Appear].into_iter().find(|w| !self.tracks.contains_key(&Show::Play(*w)));
        match next {
            Some(w) if !self.calm(motion) => self.prepare(w, motion).map(|_| true),
            _ => Ok(false),
        }
    }
    /// Paint a movement ahead of time: how large it is, in pixels.
    pub fn prepare(&mut self, way: Way, motion: Motion) -> Result<(u32, u32)> {
        if self.calm(motion) {
            return Ok((0, 0));
        }
        self.track(Show::Play(way))?;
        Ok(self.tracks[&Show::Play(way)].body.size())
    }
    /// Let `show` be seen instead of what is.
    fn change(&mut self, show: Show, melt: Duration) -> Result<()> {
        self.track(show)?;
        let was = std::mem::replace(&mut self.run.show, show);
        if was != show {
            for (s, t) in &self.tracks {
                match *s {
                    s if s == show => fade(&t.body.visual, None, 1.0, melt, Duration::ZERO)?,
                    s if s == was => fade(&t.body.visual, None, 0.0, melt, melt / 2)?,
                    _ => fade(&t.body.visual, None, 0.0, Duration::ZERO, Duration::ZERO)?,
                }
            }
        }
        Ok(())
    }
    fn rest(&mut self) -> Result<()> {
        self.change(Show::Still(self.open), Duration::ZERO)?;
        self.run = Run::still(self.open);
        Ok(())
    }
    fn play(&mut self, n: Next, motion: Motion, wait: Duration) -> Result<()> {
        let time = motion.lasting(n.ms);
        if self.calm(motion) {
            return self.rest();
        }
        let show = Show::Play(n.way);
        // Painting it takes a moment, which must not count.
        self.track(show)?;
        let t = &self.tracks[&show];
        for r in [Some(&t.body), t.light.as_ref()].into_iter().flatten() {
            r.play(n.from / t.ms, n.to / t.ms, time, wait)?;
        }
        self.change(show, if n.smooth { Duration::ZERO } else { motion.lasting(MELT) })?;
        self.run = Run { show, from: n.from, to: n.to, began: Instant::now(), wait, time };
        Ok(())
    }
    /// Nothing is to move.
    fn calm(&self, motion: Motion) -> bool {
        !self.paints.look().moves || motion.lasting(100.0).is_zero()
    }
    fn now(&self) -> (Show, f32, bool) {
        let now = Instant::now();
        (self.run.show, self.run.at(now), self.run.over(now))
    }

    /// Start has opened, or shut.
    pub fn opened(&mut self, on: bool, motion: Motion) -> Result<()> {
        if std::mem::replace(&mut self.open, on) == on {
            return Ok(());
        }
        self.shine(on, motion)?;
        let (show, at, rest) = self.now();
        self.play(turned(show, at, rest, on, self.lengths), motion, Duration::ZERO)
    }
    /// The finger on the button. While Start is open the sign stays as it is.
    pub fn press(&mut self, down: bool, motion: Motion) -> Result<()> {
        let (show, at, rest) = self.now();
        match pressed(show, at, rest, down, self.lengths) {
            Some(n) if !self.open && !self.calm(motion) => self.play(n, motion, Duration::ZERO),
            _ => Ok(()),
        }
    }
    /// The pointer comes to it, or leaves.
    pub fn hover(&mut self, on: bool, motion: Motion) -> Result<()> {
        self.shine(on || self.open, motion)?;
        // On its way it is left to it.
        if !on || self.open || !self.now().2 || self.calm(motion) {
            return Ok(());
        }
        self.whole(Way::Hover, motion, Duration::ZERO)
    }
    /// It comes together out of nothing.
    pub fn appear(&mut self, motion: Motion, after: Duration) -> Result<()> {
        if self.open || self.calm(motion) {
            return Ok(());
        }
        self.whole(Way::Appear, motion, after)
    }
    fn whole(&mut self, way: Way, motion: Motion, after: Duration) -> Result<()> {
        self.track(Show::Play(way))?;
        let ms = self.tracks[&Show::Play(way)].ms;
        self.play(Next { way, from: 0.0, to: ms, ms, smooth: true }, motion, after)
    }
    fn shine(&mut self, on: bool, motion: Motion) -> Result<()> {
        if !self.paints.sometimes() || std::mem::replace(&mut self.lit, on) == on {
            return Ok(());
        }
        let (to, time) = (if on { 1.0 } else { 0.0 }, motion.lasting(260.0));
        for v in self.tracks.values().filter_map(|t| t.light.as_ref()) {
            fade(&v.visual, None, to, time, Duration::ZERO)?;
        }
        for (l, _) in self.under.iter().filter(|u| u.1) {
            fade(&l.visual, None, to, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// The square of the sign inside its place on the bar.
pub fn seat(slot: Rect, st: &crate::state::State) -> Rect {
    let own = st.cfg.bar.start_look.size;
    let side = if own > 0.0 { own } else { st.cfg.bar.icon_size };
    slot.center(side, side)
}

#[cfg(test)]
mod tests {
    use super::*;
    const L: Lengths = Lengths { press: 420.0, hold: 110.0, free: 420.0, open: 560.0 };

    #[test]
    fn a_click_opens_as_the_finger_lifts() {
        // Quick or slow, the sign goes on from where it is.
        for at in [0.0, 60.0, 110.0, 130.0] {
            let n = turned(Show::Play(Way::Press), at, false, true, L);
            assert_eq!((n.way, n.from, n.to, n.smooth), (Way::Click, at.min(110.0), 670.0, true));
        }
        // From the keyboard there was no finger.
        let n = turned(Show::Still(false), 0.0, true, true, L);
        assert_eq!((n.way, n.from, n.smooth), (Way::Open, 0.0, true));
        // In the middle of something else it melts.
        assert!(!turned(Show::Play(Way::Hover), 200.0, false, true, L).smooth);
    }
    #[test]
    fn it_shuts_the_way_it_opened() {
        let n = turned(Show::Play(Way::Click), 670.0, true, false, L);
        assert_eq!((n.way, n.from, n.to, n.smooth), (Way::Open, 560.0, 0.0, true));
        assert!(n.ms < 560.0);
        // Half way it turns back from there, and again.
        let n = turned(Show::Play(Way::Open), 300.0, false, false, L);
        assert_eq!((n.from, n.to), (300.0, 0.0));
        let n = turned(Show::Play(Way::Open), 100.0, false, true, L);
        assert_eq!((n.from, n.to, n.smooth), (100.0, 560.0, true));
    }
    #[test]
    fn a_press_goes_down_and_up() {
        let down = pressed(Show::Still(false), 0.0, true, true, L).unwrap();
        assert_eq!((down.from, down.to, down.smooth), (0.0, 110.0, true));
        let up = pressed(Show::Play(Way::Press), 110.0, true, false, L).unwrap();
        assert_eq!((up.from, up.to), (110.0, 420.0));
        // Pressed again after it was quite up, it starts anew.
        assert_eq!(pressed(Show::Play(Way::Press), 420.0, true, true, L).unwrap().from, 0.0);
        assert_eq!(pressed(Show::Play(Way::Press), 200.0, false, true, L).unwrap().from, 200.0);
        assert!(pressed(Show::Still(false), 0.0, true, false, L).is_none());
    }
}
