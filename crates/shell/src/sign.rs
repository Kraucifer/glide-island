//! The signs of Start that flow: a mountain, a strait, a surf. Their shapes were worked out on the design page
//! and are kept as key frames of outlines (`res/signs.bin`, made by `export-signs.cjs`); how they are painted is decided here.
use crate::state::State;
use smooth_compose::painter::{Blend, Shade};
use smooth_compose::Painter;
use smooth_core::color::{rgb, Color};
use smooth_core::config::StartSign;
use smooth_core::sign::{tones, Ground, Material, SignLook};
use smooth_core::{rect, Rect};

/// The side of the square the outlines are drawn on.
const SIDE: f32 = 700.0;
/// How much of its ground the sign takes, and how round that is.
const ON_GROUND: f32 = 0.72;
const CORNER: f32 = 0.26;
/// Up to this size the glass has one line for its edge: more would only blur.
const TINY: f32 = 48.0;
const BIN: &[u8] = include_bytes!("../res/signs.bin");

/// One of the movements of a sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reel {
    Appear,
    Hover,
    /// The finger comes down, and up again without opening anything.
    Press,
    /// Into the shape it has while Start is open.
    Open,
    /// The finger comes down and Start opens as it lifts.
    Click,
}

type Figures = Vec<Vec<(f32, f32)>>;
/// One part of a sign: how strong it is, its shape, and what bounds it.
#[derive(Clone, Default, Debug)]
struct Part {
    a: f32,
    shape: Figures,
    clip: Figures,
}
pub struct Frame(Vec<Part>);

struct Bytes<'a>(&'a [u8]);
impl Bytes<'_> {
    fn u8(&mut self) -> u8 {
        let (a, b) = self.0.split_first().map_or((0, self.0), |(a, b)| (*a, b));
        self.0 = b;
        a
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes([self.u8(), self.u8()])
    }
    fn u32(&mut self) -> usize {
        self.u16() as usize | (self.u16() as usize) << 16
    }
    /// Small numbers of either sign take one byte.
    fn number(&mut self) -> i32 {
        let (mut v, mut by) = (0u32, 0);
        loop {
            let b = self.u8();
            v |= ((b & 127) as u32) << by;
            by += 7;
            if b < 128 || by > 28 {
                break;
            }
        }
        if v & 1 == 1 {
            -((v / 2) as i32) - 1
        } else {
            (v / 2) as i32
        }
    }
}

/// A movement as it is kept: its length and its key frames, between which every point goes straight.
pub struct Strip {
    pub ms: f32,
    /// How far a press goes while the finger is down.
    pub hold: f32,
    keys: Vec<(f32, Vec<Part>)>,
}
impl Strip {
    fn load(name: &str) -> Option<Strip> {
        let mut b = Bytes(BIN);
        for _ in 0..b.u16() {
            let n = b.u8() as usize;
            let found = b.0.get(..n)? == name.as_bytes();
            b.0 = b.0.get(n..)?;
            let len = b.u32();
            if found {
                return Some(Strip::read(Bytes(b.0.get(..len)?)));
            }
            b.0 = b.0.get(len..)?;
        }
        None
    }
    fn read(mut b: Bytes) -> Strip {
        let (ms, hold, parts, keys) = (b.u16() as f32, b.u16() as f32, b.u8() as usize, b.u16());
        // The numbers of the last key frame; what follows is written as the difference from them.
        let mut last: Vec<Vec<Vec<i32>>> = vec![vec![]; parts * 2];
        let keys = (0..keys)
            .map(|_| {
                let t = b.u16() as f32 / 10.0;
                let list = (0..parts)
                    .map(|n| {
                        let a = b.u8() as f32 / 255.0;
                        let mut path = |z: usize| -> Figures {
                            let was = &mut last[n * 2 + z];
                            let head = b.u8();
                            if head != 255 {
                                let alike = head & 128 != 0;
                                let count = (head & 127) as usize;
                                if !alike {
                                    *was = vec![vec![]; count];
                                }
                                for f in was.iter_mut() {
                                    if !alike {
                                        *f = vec![0; b.u16() as usize * 2];
                                    }
                                    let mut step = [0; 2];
                                    for (j, v) in f.iter_mut().enumerate() {
                                        step[j & 1] += b.number();
                                        *v += step[j & 1];
                                    }
                                }
                            }
                            was.iter().map(|f| f.as_chunks::<2>().0.iter().map(|p| (p[0] as f32 / 8.0, p[1] as f32 / 8.0)).collect()).collect()
                        };
                        Part { a, shape: path(0), clip: path(1) }
                    })
                    .collect();
                (t, list)
            })
            .collect();
        Strip { ms, hold, keys }
    }
    /// The shapes `t` milliseconds after the start.
    pub fn at(&self, t: f32) -> Frame {
        let i = self.keys.iter().rposition(|k| k.0 <= t + 1e-3).unwrap_or(0);
        let Some((from, a)) = self.keys.get(i) else { return Frame(vec![]) };
        let Some((to, b)) = self.keys.get(i + 1) else { return Frame(a.clone()) };
        let k = ((t - from) / (to - from).max(1e-3)).clamp(0.0, 1.0);
        let same = |a: &Figures, b: &Figures| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.len() == b.len());
        if a.iter().zip(b).any(|(a, b)| !same(&a.shape, &b.shape) || !same(&a.clip, &b.clip)) {
            // Cut into other pieces there: it is this one until then.
            return Frame(if k > 0.999 { b.clone() } else { a.clone() });
        }
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let path = |a: &Figures, b: &Figures| a.iter().zip(b).map(|(a, b)| a.iter().zip(b).map(|(p, q)| (mix(p.0, q.0), mix(p.1, q.1))).collect()).collect();
        Frame(a.iter().zip(b).map(|(a, b)| Part { a: mix(a.a, b.a), shape: path(&a.shape, &b.shape), clip: path(&a.clip, &b.clip) }).collect())
    }
}

/// A movement put together from what is kept of it.
pub struct Film {
    parts: Vec<(f32, Strip)>,
    pub ms: f32,
    /// Until when the finger is down, and when it has quite let go.
    pub hold: f32,
    pub free: f32,
}
/// Which of the shapes the sign turns into.
fn form(sign: StartSign, look: &SignLook) -> u8 {
    match sign {
        StartSign::Peak => look.peak,
        // The three other ways of the current stand behind the shapes.
        StartSign::Strait if look.strait == 0 && look.flow > 0 => 4 + look.flow,
        StartSign::Strait => look.strait,
        _ => look.surf,
    }
}
fn code(sign: StartSign) -> &'static str {
    match sign {
        StartSign::Peak => "H1",
        StartSign::Strait => "H2",
        _ => "H3",
    }
}
/// How many shapes each has to turn into.
#[cfg(test)]
const FORMS: u8 = 4;
impl Film {
    pub fn load(sign: StartSign, look: &SignLook, reel: Reel) -> Film {
        let (s, n) = (code(sign), form(sign, look));
        let get = |what: String| Strip::load(&format!("{s}.{what}"));
        let one = |what: String| get(what).map(|s| (0.0, s)).into_iter().collect::<Vec<_>>();
        let parts = match reel {
            Reel::Appear => one("appear".into()),
            Reel::Hover => one("hover".into()),
            Reel::Press => one("press".into()),
            Reel::Open => one(format!("open{n}")),
            Reel::Click => {
                let hold = get("press".into());
                let h = hold.as_ref().map_or(0.0, |s| s.hold);
                hold.map(|s| (0.0, s)).into_iter().chain(get(format!("tap{n}")).map(|s| (h, s))).chain(get(format!("open{n}")).map(|s| (h, s))).collect()
            }
        };
        let hold = parts.first().map_or(0.0, |p| p.1.hold);
        let ms = parts.last().map_or(0.0, |p| p.0 + p.1.ms);
        let free = parts.get(1).map_or(hold, |p| p.0 + p.1.ms);
        Film { parts, ms, hold, free }
    }
    pub fn at(&self, t: f32) -> Frame {
        match &self.parts[..] {
            [(_, press), (h, tap), (_, open)] => {
                if t < *h {
                    press.at(t)
                } else if t - h < tap.ms {
                    tap.at(t - h)
                } else {
                    open.at(t - h)
                }
            }
            [(_, s), ..] => s.at(t),
            [] => Frame(vec![]),
        }
    }
}
/// The sign as it is while Start is shut, or open.
pub fn still(sign: StartSign, look: &SignLook, open: bool) -> Frame {
    if open {
        let f = Film::load(sign, look, Reel::Open);
        return f.at(f.ms);
    }
    Strip::load(&format!("{}.rest", code(sign))).map_or(Frame(vec![]), |s| s.at(0.0))
}

/// The colours a sign is painted with.
#[derive(Clone, Debug, PartialEq)]
pub struct Paints {
    material: Material,
    /// Three shades of the colour, the five of glass, and those of the ground.
    on: [Color; 3],
    glass: [Color; 5],
    ground: [Color; 3],
    flat: Color,
    halo: Color,
    clear: f32,
    look: SignLook,
    dark: bool,
}
impl Paints {
    pub fn of(st: &State) -> Paints {
        Paints::with(&st.cfg.bar.start_look, st.pal.accent, st.pal.dark)
    }
    pub fn with(look: &SignLook, accent: Color, dark: bool) -> Paints {
        let own = (!look.follow).then(|| tones(&look.color)).flatten();
        let white = !look.follow && look.color == "white";
        let t = own.unwrap_or_else(|| smooth_core::sign::shades(accent));
        let colour = look.ground == Ground::Colour;
        let tint = |k: f32| Color::WHITE.mix(t.dark[0], k);
        let on = match (colour, dark) {
            (true, _) => [Color::WHITE, Color::WHITE, tint(0.5)],
            (_, true) => t.dark,
            _ => t.light,
        };
        let mut glass = match (colour, dark) {
            (true, _) => [Color::WHITE, Color::WHITE, tint(0.3), tint(0.65), Color::WHITE],
            (_, true) => t.glass,
            _ => [Color::WHITE, on[0], on[1], on[2], t.glass[4]],
        };
        if !look.shine {
            (glass[0], glass[4]) = if colour { (Color::WHITE, tint(0.65)) } else { (on[0], on[2]) };
        }
        Paints {
            material: look.material,
            on,
            glass,
            ground: if white { [rgb(0x5b5b69), rgb(0x3a3a45), rgb(0x22222a)] } else { t.light },
            flat: if white && !colour { on[0] } else { on[1] },
            halo: match (white, dark) {
                (true, true) => Color::WHITE,
                (true, false) => rgb(0x8f93a8),
                (_, true) => t.dark[1],
                _ => t.light[1],
            },
            clear: look.clear,
            look: look.clone(),
            dark,
        }
    }
    /// The light around something `size` large.
    fn glow(&self, size: f32) -> Vec<Shade> {
        let (u, p) = (size / 26.0, self.look.power);
        let one = |blur: f32, a: f32| Shade { down: 0.0, blur: blur * u, color: self.halo.alpha(a) };
        if self.look.glow {
            vec![one(1.0 + 2.0 * p, 0.35 + 0.55 * p), one(3.0 + 6.0 * p, 0.2 + 0.65 * p)]
        } else {
            vec![]
        }
    }
    fn shadow(&self, size: f32) -> Vec<Shade> {
        let u = size / 26.0;
        let one = Shade { down: 1.2 * u, blur: 1.6 * u, color: Color::BLACK.alpha(if self.dark { 0.47 } else { 0.27 }) };
        if self.look.shadow {
            vec![one]
        } else {
            vec![]
        }
    }
    pub fn look(&self) -> &SignLook {
        &self.look
    }
    /// Whether the ground shines, not the sign.
    pub fn ground_lit(&self) -> bool {
        self.look.glow && self.look.ground == Ground::Colour
    }
    pub fn on_ground(&self) -> bool {
        self.look.ground != Ground::None
    }
    /// How far the light and the shadow reach out of a sign `size` large.
    pub fn margin(&self, size: f32) -> f32 {
        self.glow(size).iter().chain(&self.shadow(size)).map(|s| s.blur * 2.6 + s.down).fold(0.0, f32::max) + size * 0.12
    }
    /// Whether the light comes and goes by itself.
    pub fn sometimes(&self) -> bool {
        self.look.glow && !self.look.always
    }
}

/// The box around a shape.
fn bounds(f: &Figures) -> Rect {
    let all = || f.iter().flatten();
    let (x0, y0) = all().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
    let (x1, y1) = all().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
    rect(x0, y0, x1 - x0, y1 - y0)
}
/// Hands over signs to paint, each with its place.
pub type Frames<'a> = &'a dyn Fn(&Painter, &dyn Fn(&Painter, &Frame, Rect));
/// The shapes alone, on a sign in the square `r`.
fn shapes(p: &Painter, c: &Paints, f: &Frame, r: Rect) {
    let size = r.w.min(r.h);
    let k = size * if c.on_ground() { ON_GROUND } else { crate::logo::GROW } / SIDE;
    let (x, y) = (r.cx() - SIDE / 2.0 * k, r.cy() - SIDE / 2.0 * k);
    let put = |f: &Figures| -> Figures { f.iter().map(|f| f.iter().map(|p| (x + p.0 * k, y + p.1 * k)).collect()).collect() };
    let [g0, g1, g2, g3, g4] = c.glass;
    let [c0, c1, c2] = c.on;
    for part in f.0.iter().filter(|q| q.a > 0.004 && !q.shape.is_empty()) {
        let shape = put(&part.shape);
        let b = bounds(&shape);
        let Some(o) = p.outline(&shape) else { continue };
        let faded = |stops: &[(f32, Color, f32)], a: f32| stops.iter().map(|s| (s.0, s.1.alpha(s.2 * a * part.a))).collect::<Vec<_>>();
        let down = |stops: &[(f32, Color)]| -> Vec<(f32, Color)> { stops.to_vec() };
        let draw = |p: &Painter| {
            let (top, foot) = ((b.x, b.y), (b.x, b.bottom()));
            match c.material {
                Material::Flat => p.fill_outline(&o, &Blend { stops: &down(&[(0.0, c.flat.alpha(part.a)), (1.0, c.flat.alpha(part.a))]), from: top, to: foot }),
                Material::Gradient => {
                    let stops = faded(&[(0.0, c0, 1.0), (0.5, c1, 1.0), (1.0, c2, 1.0)], 1.0);
                    p.fill_outline(&o, &Blend { stops: &stops, from: (x + 150.0 * k, y + 40.0 * k), to: (x + 540.0 * k, y + 650.0 * k) })
                }
                Material::Glass => {
                    let small = size <= TINY;
                    let body = if small {
                        faded(&[(0.0, g0, 1.0), (0.2, c0, 1.0), (0.5, c1, 1.0), (0.84, c2, 1.0), (1.0, g4, 1.0)], 1.0 - c.clear)
                    } else {
                        faded(&[(0.0, g1, 1.0), (0.42, g2, 1.0), (0.74, g3, 1.0), (1.0, g1, 1.0)], (0.89 - c.clear).max(0.25))
                    };
                    p.fill_outline(&o, &Blend { stops: &body, from: top, to: foot });
                    let rim = |a: f32| faded(&[(0.0, g0, 0.95), (0.3, g1, 0.55), (0.65, g1, 0.5), (1.0, g4, 1.0)], a);
                    // Lines along the edge, half of each cut off by it.
                    p.within(&o, || {
                        if small {
                            return p.stroke_outline(&o, &Blend { stops: &rim(0.35), from: top, to: foot }, 64.0 * k);
                        }
                        for (w, a) in [(110.0, 0.07), (84.0, 0.08), (62.0, 0.1), (44.0, 0.12), (28.0, 0.16), (15.0, 0.24), (5.0, 0.95)] {
                            p.stroke_outline(&o, &Blend { stops: &rim(a), from: top, to: foot }, w * k);
                        }
                        if c.look.shine {
                            for (w, a) in [(70.0, 0.07), (54.0, 0.08), (40.0, 0.1), (27.0, 0.13), (16.0, 0.2), (7.0, 0.5)] {
                                let light = faded(&[(0.0, Color::WHITE, 0.95), (0.45, Color::WHITE, 0.5), (1.0, Color::WHITE, 0.0)], a);
                                p.stroke_outline(&o, &Blend { stops: &light, from: top, to: slant(b) }, w * k);
                            }
                        }
                    });
                }
            }
        };
        match (!part.clip.is_empty()).then(|| p.outline(&put(&part.clip))).flatten() {
            Some(edge) => p.within(&edge, || draw(p)),
            None => draw(p),
        }
    }
}
/// Where light from the upper left corner of `b` ends, as on the design page: there the gradient is drawn on a unit
/// square and stretched with it.
fn slant(b: Rect) -> (f32, f32) {
    let (dx, dy) = (0.5, 0.62);
    // The line across the gradient stays across it in the stretched box.
    let (nx, ny) = (dx / b.w.max(0.01), dy / b.h.max(0.01));
    let k = (dx * dx + dy * dy) / (nx * nx + ny * ny);
    (b.x + nx * k, b.y + ny * k)
}

/// Signs with their own shadows, but without their light and ground: all those `frames` hands over.
/// With `lit` their light comes too.
pub fn bodies(p: &Painter, c: &Paints, frames: Frames, area: Rect, size: f32, lit: bool) {
    let mut shades = if c.on_ground() { vec![] } else { c.shadow(size) };
    if lit && own_light(c) {
        shades.splice(0..0, c.glow(size));
    }
    p.lit(area, &shades, true, |p| frames(p, &|p, f, r| shapes(p, c, f, r)));
}
/// Only their light.
pub fn light(p: &Painter, c: &Paints, frames: Frames, area: Rect, size: f32) {
    p.lit(area, &c.glow(size), false, |p| frames(p, &|p, f, r| shapes(p, c, f, r)));
}
/// Whether the light is that of the shapes, not of the ground.
pub fn own_light(c: &Paints) -> bool {
    c.look.glow && c.look.ground != Ground::Colour
}
fn corner(c: &Paints, r: Rect) -> f32 {
    r.w * if c.look.round { 0.5 } else { CORNER }
}
/// The light of a coloured ground.
pub fn ground_light(p: &Painter, c: &Paints, r: Rect) {
    if c.look.ground == Ground::Colour {
        let q = corner(c, r);
        p.lit(r.inset(-c.margin(r.w), -c.margin(r.w)), &c.glow(r.w), false, |p| smooth_compose::painter::with_round(1.0, || p.fill(r, q, Color::BLACK)));
    }
}
/// What the sign stands on, with its shadow.
pub fn ground(p: &Painter, c: &Paints, r: Rect) {
    if !c.on_ground() {
        return;
    }
    let q = corner(c, r);
    let shade = c.shadow(r.w);
    smooth_compose::painter::with_round(1.0, || {
        // Glass lets see what is under it: the shadow lies only around it.
        p.outside(r, q, || p.lit(r.inset(-c.margin(r.w), -c.margin(r.w)), &shade, false, |p| p.fill(r, q, Color::BLACK)));
        let line = 1.0 / p.scale.max(0.5);
        if c.look.ground == Ground::Colour {
            let [a, b, d] = c.ground;
            p.fill_blend(r, q, &Blend { stops: &[(0.0, a), (0.55, b), (1.0, d)], from: (r.cx() - r.w * 0.22, r.cy() - r.h * 0.6), to: (r.cx() + r.w * 0.22, r.cy() + r.h * 0.6) });
        } else {
            let (hi, lo, edge) = if c.dark { (0.24, 0.08, Color::WHITE.alpha(0.22)) } else { (0.85, 0.45, Color::BLACK.alpha(0.1)) };
            p.fill_gradient(r, q, &[(0.0, Color::WHITE.alpha(hi)), (1.0, Color::WHITE.alpha(lo))], false);
            p.stroke(r, q, line, edge);
        }
    });
}

/// `sign` as it is set, without its light: for the settings.
pub fn show(st: &State, sign: StartSign, p: &Painter, r: Rect, open: bool) {
    let c = Paints::of(st);
    draw(p, &c, &still(sign, &c.look, open), r, false);
}
/// All of it at once: for the settings, and wherever it does not move.
pub fn draw(p: &Painter, c: &Paints, f: &Frame, r: Rect, lit: bool) {
    if lit {
        ground_light(p, c, r);
    }
    ground(p, c, r);
    let m = c.margin(r.w);
    bodies(p, c, &|p, one| one(p, f, r), r.inset(-m, -m), r.w, lit);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looks(sign: StartSign) -> Vec<SignLook> {
        let mut v: Vec<_> = (0..FORMS).map(|n| SignLook { peak: n, strait: n, surf: n, ..Default::default() }).collect();
        if sign == StartSign::Strait {
            v.extend((1..4).map(|flow| SignLook { flow, ..Default::default() }));
        }
        v
    }
    /// The furthest any point of the outline is from the nearest one of the other.
    fn apart(a: &Frame, b: &Frame) -> f32 {
        let points = |f: &Frame| f.0.iter().filter(|p| p.a > 0.0).flat_map(|p| p.shape.iter().flatten().copied().collect::<Vec<_>>()).collect::<Vec<_>>();
        let (a, b) = (points(a), points(b));
        a.iter().map(|p| b.iter().map(|q| (p.0 - q.0).hypot(p.1 - q.1)).fold(f32::MAX, f32::min)).fold(0.0, f32::max)
    }
    #[test]
    fn every_movement_is_there() {
        for sign in StartSign::ALL {
            for look in looks(sign) {
                for reel in [Reel::Appear, Reel::Hover, Reel::Press, Reel::Open, Reel::Click] {
                    let f = Film::load(sign, &look, reel);
                    assert!(f.ms > 300.0 && f.ms < 1000.0, "{sign:?} {reel:?} {}", f.ms);
                    let mut t = 0.0;
                    while t <= f.ms {
                        let now = f.at(t);
                        assert!(!now.0.is_empty());
                        let ok = |f: &Figures| f.iter().all(|f| f.len() % 3 == 1 && f.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
                        assert!(now.0.iter().all(|p| ok(&p.shape) && ok(&p.clip)), "{sign:?} {reel:?} {t}");
                        t += 1000.0 / 120.0;
                    }
                }
            }
        }
    }
    #[test]
    fn movements_begin_and_end_at_rest() {
        for sign in StartSign::ALL {
            for look in looks(sign) {
                let rest = still(sign, &look, false);
                for reel in [Reel::Hover, Reel::Press] {
                    let f = Film::load(sign, &look, reel);
                    assert!(apart(&rest, &f.at(0.0)) < 2.5 && apart(&rest, &f.at(f.ms)) < 2.5, "{sign:?} {reel:?}");
                }
                // A click ends where opening without one does, and a release goes on from where the press stopped.
                let (open, click) = (Film::load(sign, &look, Reel::Open), Film::load(sign, &look, Reel::Click));
                assert!(apart(&open.at(open.ms), &click.at(click.ms)) < 0.2, "{sign:?}");
                assert_eq!(click.ms, open.ms + click.hold);
            }
        }
    }
}
