//! What is drawn over a screenshot: the marks, how they look, taking them back, and the frame around the part that is
//! kept. Places are in the pixels of the picture. Nothing here draws.
use crate::color::Color;
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

pub type Point = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tool {
    /// Takes hold of marks and of the frame.
    Move,
    Brush,
    Marker,
    /// A brush that puts the picture under it out of focus.
    Blur,
    Line,
    Arrow,
    Box,
    Oval,
    Text,
    Number,
}
impl Tool {
    pub const ALL: [Tool; 10] = [Tool::Move, Tool::Brush, Tool::Marker, Tool::Blur, Tool::Line, Tool::Arrow, Tool::Box, Tool::Oval, Tool::Text, Tool::Number];
    /// The thinnest and the thickest. For text its size, for a number its circle.
    pub fn range(self) -> (f32, f32) {
        match self {
            Tool::Move => (0.0, 0.0),
            Tool::Brush => (1.0, 60.0),
            Tool::Marker => (6.0, 80.0),
            Tool::Arrow => (2.0, 24.0),
            Tool::Line | Tool::Box | Tool::Oval => (1.0, 24.0),
            Tool::Text => (10.0, 96.0),
            Tool::Number => (18.0, 80.0),
            Tool::Blur => (8.0, 120.0),
        }
    }
    pub fn colored(self) -> bool {
        !matches!(self, Tool::Move | Tool::Blur)
    }
    /// Can be filled, or in the case of text written on a plate.
    pub fn fills(self) -> bool {
        matches!(self, Tool::Box | Tool::Oval | Tool::Text)
    }
}

/// What a tool draws with; every tool remembers its own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub color: [u8; 3],
    /// See `Tool::range`; in units of the interface.
    pub width: f32,
    /// 0.05 to 1.
    pub alpha: f32,
    pub fill: bool,
    /// How far blurring goes, 0.01 to 1.
    pub strength: f32,
}
impl Default for Style {
    fn default() -> Self {
        Style { color: [0xff, 0x3b, 0x30], width: 4.0, alpha: 1.0, fill: false, strength: 0.4 }
    }
}
impl Style {
    pub fn paint(&self) -> Color {
        color(self.color).alpha(self.alpha)
    }
    pub fn first(t: Tool) -> Style {
        let s = Style::default();
        match t {
            Tool::Marker => Style { color: [0xff, 0xd6, 0x0a], width: 24.0, alpha: 0.4, ..s },
            Tool::Arrow => Style { width: 5.0, ..s },
            Tool::Text => Style { width: 22.0, ..s },
            Tool::Number => Style { width: 30.0, ..s },
            Tool::Blur => Style { width: 40.0, ..s },
            _ => s,
        }
    }
}
pub fn color(c: [u8; 3]) -> Color {
    let q = |v: u8| v as f32 / 255.0;
    Color { r: q(c[0]), g: q(c[1]), b: q(c[2]), a: 1.0 }
}

/// What is kept between screenshots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kit {
    styles: Vec<(Tool, Style)>,
}
impl Default for Kit {
    fn default() -> Self {
        Kit { styles: Tool::ALL.iter().map(|t| (*t, Style::first(*t))).collect() }
    }
}
impl Kit {
    pub fn style(&self, t: Tool) -> Style {
        let mut s = self.styles.iter().find(|s| s.0 == t).map_or(Style::first(t), |s| s.1);
        // The file may have been written by hand.
        let (a, b) = t.range();
        s.width = if s.width.is_finite() { s.width.clamp(a, b) } else { Style::first(t).width };
        s.alpha = if s.alpha.is_finite() { s.alpha.clamp(0.05, 1.0) } else { 1.0 };
        s.strength = if s.strength.is_finite() { s.strength.clamp(0.01, 1.0) } else { 0.4 };
        s
    }
    pub fn set(&mut self, t: Tool, s: Style) {
        match self.styles.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = s,
            None => self.styles.push((t, s)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Path(Vec<Point>),
    Line(Point, Point),
    Arrow(Point, Point),
    Box(Rect),
    Oval(Rect),
    /// Where it begins, and how much room it takes.
    Text(Rect, String),
    /// Its middle.
    Number(Point, u32),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub tool: Tool,
    pub shape: Shape,
    /// The width is in pixels of the picture here.
    pub style: Style,
}

fn far(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = dx * dx + dy * dy;
    let t = if n > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / n).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}
fn grown(r: Rect, by: f32) -> Rect {
    rect(r.x - by, r.y - by, r.w + 2.0 * by, r.h + 2.0 * by)
}

impl Mark {
    /// Is it under this point, give or take `slack`?
    pub fn hit(&self, p: Point, slack: f32) -> bool {
        let near = slack + if self.tool == Tool::Text { 0.0 } else { self.style.width / 2.0 };
        match &self.shape {
            Shape::Path(v) if v.len() == 1 => far(p, v[0], v[0]) <= near,
            Shape::Path(v) => v.windows(2).any(|w| far(p, w[0], w[1]) <= near),
            Shape::Line(a, b) => far(p, *a, *b) <= near,
            Shape::Arrow(a, b) => far(p, *a, *b) <= near.max(slack + head(self.style.width, *a, *b).1),
            Shape::Text(r, _) => grown(*r, slack).contains(p.0, p.1),
            Shape::Number(c, _) => far(p, *c, *c) <= near,
            Shape::Box(r) => grown(*r, near).contains(p.0, p.1) && (self.style.fill || !grown(*r, -near).contains(p.0, p.1)),
            Shape::Oval(r) => {
                let at = |by: f32| {
                    let (a, b) = (r.w / 2.0 + by, r.h / 2.0 + by);
                    a > 0.0 && b > 0.0 && ((p.0 - r.cx()) / a).powi(2) + ((p.1 - r.cy()) / b).powi(2) <= 1.0
                };
                at(near) && (self.style.fill || !at(-near))
            }
        }
    }
    pub fn moved(&self, dx: f32, dy: f32) -> Mark {
        let q = |p: &Point| (p.0 + dx, p.1 + dy);
        let shape = match &self.shape {
            Shape::Path(v) => Shape::Path(v.iter().map(q).collect()),
            Shape::Line(a, b) => Shape::Line(q(a), q(b)),
            Shape::Arrow(a, b) => Shape::Arrow(q(a), q(b)),
            Shape::Box(r) => Shape::Box(r.offset(dx, dy)),
            Shape::Oval(r) => Shape::Oval(r.offset(dx, dy)),
            Shape::Text(r, t) => Shape::Text(r.offset(dx, dy), t.clone()),
            Shape::Number(c, n) => Shape::Number(q(c), *n),
        };
        Mark { shape, ..self.clone() }
    }
    /// The box around it.
    pub fn bounds(&self) -> Rect {
        let w = self.style.width / 2.0;
        match &self.shape {
            Shape::Path(v) => grown(around(v), w),
            Shape::Line(a, b) => grown(around(&[*a, *b]), w),
            Shape::Arrow(a, b) => grown(around(&[*a, *b]), head(self.style.width, *a, *b).1),
            Shape::Box(r) | Shape::Oval(r) => grown(*r, w),
            Shape::Text(r, _) => *r,
            Shape::Number(c, _) => grown(rect(c.0, c.1, 0.0, 0.0), w),
        }
    }
    /// Too small to be meant: a click with a tool that has to be dragged.
    pub fn slight(&self, least: f32) -> bool {
        match &self.shape {
            Shape::Path(v) => v.is_empty(),
            Shape::Line(a, b) | Shape::Arrow(a, b) => (a.0 - b.0).hypot(a.1 - b.1) < least,
            Shape::Box(r) | Shape::Oval(r) => r.w.max(r.h) < least,
            Shape::Text(_, t) => t.trim().is_empty(),
            Shape::Number(..) => false,
        }
    }
}
fn around(v: &[Point]) -> Rect {
    let f = |g: fn(f32, f32) -> f32, k: fn(&Point) -> f32| v.iter().map(k).reduce(g).unwrap_or(0.0);
    let (x, y) = (f(f32::min, |p| p.0), f(f32::min, |p| p.1));
    rect(x, y, f(f32::max, |p| p.0) - x, f(f32::max, |p| p.1) - y)
}

/// How long the head of an arrow is, and half as wide. A short arrow has a small one.
fn head(width: f32, a: Point, b: Point) -> (f32, f32) {
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    let long = (width * 2.6 + 8.0).min(len * 0.6);
    (long, long * 0.62)
}
/// The outline of an arrow, thin where it begins. One closed shape: a see-through arrow has no darker spots.
pub fn arrow(width: f32, a: Point, b: Point) -> Vec<Point> {
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    if len < 0.5 {
        return vec![];
    }
    let (ux, uy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    let at = |along: f32, side: f32| (a.0 + ux * along - uy * side, a.1 + uy * along + ux * side);
    let (long, half) = head(width, a, b);
    let (neck, thin, thick) = (len - long * 0.82, width * 0.22, (width * 0.5).min(half * 0.7));
    vec![at(0.0, thin), at(neck, thick), at(len - long, half), at(len, 0.0), at(len - long, -half), at(neck, -thick), at(0.0, -thin)]
}
/// The box between two corners; with `even` a square one.
pub fn between(a: Point, b: Point, even: bool) -> Rect {
    let (mut dx, mut dy) = (b.0 - a.0, b.1 - a.1);
    if even {
        let s = dx.abs().max(dy.abs());
        (dx, dy) = (s.copysign(dx), s.copysign(dy));
    }
    rect(a.0.min(a.0 + dx), a.1.min(a.1 + dy), dx.abs(), dy.abs())
}
/// `b`, brought to the nearest of eight directions from `a`.
pub fn straight(a: Point, b: Point) -> Point {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let step = std::f32::consts::FRAC_PI_4;
    let (s, c) = ((dy.atan2(dx) / step).round() * step).sin_cos();
    let along = dx * c + dy * s;
    (a.0 + c * along, a.1 + s * along)
}
/// How many pixels of the picture become one where it is blurred, for a strength up to 1. Even the weakest leaves no letter to be read back.
pub fn grain(strength: f32, scale: f32) -> u32 {
    ((6.0 + strength.clamp(0.0, 1.0) * 34.0) * scale).round().max(2.0) as u32
}

/// The marks, oldest first, and the way back.
#[derive(Default)]
pub struct Sketch {
    pub marks: Vec<Rc<Mark>>,
    past: Vec<Vec<Rc<Mark>>>,
    future: Vec<Vec<Rc<Mark>>>,
}
impl Sketch {
    fn keep(&mut self) {
        self.past.push(self.marks.clone());
        self.future.clear();
    }
    pub fn add(&mut self, m: Mark) {
        self.keep();
        self.marks.push(Rc::new(m));
    }
    pub fn remove(&mut self, i: usize) {
        if i < self.marks.len() {
            self.keep();
            self.marks.remove(i);
        }
    }
    pub fn replace(&mut self, i: usize, m: Mark) {
        if self.marks.get(i).is_some_and(|x| **x != m) {
            self.keep();
            self.marks[i] = Rc::new(m);
        }
    }
    /// One layer up or down; returns where it is then.
    pub fn lift(&mut self, i: usize, up: bool) -> usize {
        let to = if up { i + 1 } else { i.wrapping_sub(1) };
        if i >= self.marks.len() || to >= self.marks.len() {
            return i;
        }
        self.keep();
        self.marks.swap(i, to);
        to
    }
    pub fn undo(&mut self) -> bool {
        let Some(p) = self.past.pop() else { return false };
        self.future.push(std::mem::replace(&mut self.marks, p));
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(p) = self.future.pop() else { return false };
        self.past.push(std::mem::replace(&mut self.marks, p));
        true
    }
    pub fn can(&self) -> (bool, bool) {
        (!self.past.is_empty(), !self.future.is_empty())
    }
    /// The one on top at this point.
    pub fn at(&self, p: Point, slack: f32) -> Option<usize> {
        self.marks.iter().rposition(|m| m.hit(p, slack))
    }
    /// The number the next circle gets.
    pub fn next_number(&self) -> u32 {
        self.marks.iter().filter_map(|m| if let Shape::Number(_, n) = m.shape { Some(n) } else { None }).max().unwrap_or(0) + 1
    }
}

/// A corner or an edge of the frame: -1, 0 or 1 across and down.
pub type Grip = (i8, i8);
pub fn grip(r: Rect, p: Point, reach: f32) -> Option<Grip> {
    if !grown(r, reach).contains(p.0, p.1) {
        return None;
    }
    let side = |v: f32, a: f32, b: f32| {
        // On a small frame the nearer one counts.
        if (v - a).abs() <= reach && (v - a).abs() <= (v - b).abs() {
            -1
        } else if (v - b).abs() <= reach {
            1
        } else {
            0
        }
    };
    let g = (side(p.0, r.x, r.right()), side(p.1, r.y, r.bottom()));
    (g != (0, 0)).then_some(g)
}
/// The frame with that grip taken to `p`; past the other side it turns over.
pub fn pull(r: Rect, g: Grip, p: Point, room: Rect) -> Rect {
    let p = (p.0.clamp(room.x, room.right()), p.1.clamp(room.y, room.bottom()));
    let one = |g: i8, a: f32, b: f32, p: f32| match g {
        -1 => (p.min(b), p.max(b)),
        1 => (p.min(a), p.max(a)),
        _ => (a, b),
    };
    let ((x0, x1), (y0, y1)) = (one(g.0, r.x, r.right(), p.0), one(g.1, r.y, r.bottom(), p.1));
    rect(x0, y0, x1 - x0, y1 - y0)
}
/// The frame moved, kept inside the picture.
pub fn shift(r: Rect, dx: f32, dy: f32, room: Rect) -> Rect {
    rect((r.x + dx).clamp(room.x, (room.right() - r.w).max(room.x)), (r.y + dy).clamp(room.y, (room.bottom() - r.h).max(room.y)), r.w, r.h)
}
/// On whole pixels, inside the picture.
pub fn whole(r: Rect, room: Rect) -> Rect {
    let (x0, y0) = (r.x.round().max(room.x), r.y.round().max(room.y));
    let (x1, y1) = (r.right().round().min(room.right()), r.bottom().round().min(room.bottom()));
    rect(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

/// Hue 0–360, saturation and value 0–1.
pub fn hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let c = color(c);
    let (hi, lo) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    (c.hsl().0, if hi > 0.0 { (hi - lo) / hi } else { 0.0 }, hi)
}
pub fn from_hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    let f = |n: f32| {
        let k = (n + h / 60.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mark(tool: Tool, shape: Shape) -> Mark {
        Mark { tool, shape, style: Style { width: 4.0, ..Style::default() } }
    }
    #[test]
    fn taking_back_and_doing_again() {
        let mut s = Sketch::default();
        assert!(!s.undo() && !s.redo());
        s.add(mark(Tool::Number, Shape::Number((5.0, 5.0), s.next_number())));
        s.add(mark(Tool::Number, Shape::Number((50.0, 5.0), s.next_number())));
        assert_eq!((s.marks.len(), s.next_number()), (2, 3));
        s.replace(0, s.marks[0].moved(10.0, 0.0));
        s.replace(0, (*s.marks[0]).clone());
        assert_eq!(s.at((15.0, 5.0), 0.0), Some(0));
        assert!(s.undo(), "a change that changed nothing is not a step");
        assert_eq!(s.at((5.0, 5.0), 0.0), Some(0));
        s.remove(1);
        assert_eq!((s.marks.len(), s.can()), (1, (true, false)));
        assert!(s.undo() && s.undo() && s.undo() && !s.undo());
        assert!(s.marks.is_empty() && s.redo() && s.marks.len() == 1);
        s.add(mark(Tool::Line, Shape::Line((0.0, 0.0), (9.0, 0.0))));
        assert_eq!((s.lift(1, true), s.lift(0, false), s.can().0), (1, 0, true), "there is nothing above the top one, nor below the lowest");
        assert_eq!((s.lift(1, false), s.marks[0].tool), (0, Tool::Line));
        assert!(s.undo() && s.marks[1].tool == Tool::Line && s.undo());
        // Something new: what was taken back is gone.
        s.add(mark(Tool::Brush, Shape::Path(vec![(0.0, 0.0)])));
        assert!(!s.redo());
    }
    #[test]
    fn what_is_under_the_pointer() {
        let b = mark(Tool::Box, Shape::Box(rect(10.0, 10.0, 100.0, 60.0)));
        assert!(b.hit((10.0, 40.0), 2.0) && !b.hit((60.0, 40.0), 2.0) && !b.hit((0.0, 40.0), 2.0));
        assert!(Mark { style: Style { fill: true, ..b.style }, ..b.clone() }.hit((60.0, 40.0), 2.0));
        let o = mark(Tool::Oval, Shape::Oval(rect(10.0, 10.0, 100.0, 60.0)));
        assert!(o.hit((60.0, 10.0), 2.0) && !o.hit((60.0, 40.0), 2.0) && !o.hit((11.0, 11.0), 2.0));
        let p = mark(Tool::Brush, Shape::Path(vec![(0.0, 0.0), (100.0, 0.0)]));
        assert!(p.hit((50.0, 3.0), 2.0) && !p.hit((50.0, 9.0), 2.0) && !p.hit((120.0, 0.0), 2.0));
        assert!(mark(Tool::Text, Shape::Text(rect(0.0, 0.0, 9.0, 9.0), " \n".into())).slight(4.0));
    }
    #[test]
    fn arrows_point_where_they_should() {
        for (a, b) in [((0.0, 0.0), (100.0, 0.0)), ((50.0, 50.0), (10.0, 90.0)), ((0.0, 0.0), (6.0, 0.0))] {
            let v = arrow(6.0, a, b);
            assert!((v[3].0 - b.0).abs() < 0.01 && (v[3].1 - b.1).abs() < 0.01);
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            // Nothing sticks out behind it, not even on the shortest.
            assert!(v.iter().all(|p| (p.0 - b.0).hypot(p.1 - b.1) <= len * 1.1 + 2.0), "{v:?}");
        }
        assert!(arrow(6.0, (1.0, 1.0), (1.0, 1.0)).is_empty());
        let s = straight((0.0, 0.0), (100.0, 8.0));
        assert!(s.1.abs() < 0.01 && s.0 > 99.0);
        assert_eq!(between((10.0, 10.0), (0.0, 30.0), true), rect(-10.0, 10.0, 20.0, 20.0));
    }
    #[test]
    fn the_frame() {
        let (r, room) = (rect(10.0, 10.0, 100.0, 50.0), rect(0.0, 0.0, 200.0, 100.0));
        assert_eq!(grip(r, (11.0, 9.0), 5.0), Some((-1, -1)));
        assert_eq!(grip(r, (60.0, 61.0), 5.0), Some((0, 1)));
        assert_eq!((grip(r, (60.0, 30.0), 5.0), grip(r, (150.0, 30.0), 5.0)), (None, None));
        assert_eq!(pull(r, (1, 1), (150.0, 400.0), room), rect(10.0, 10.0, 140.0, 90.0));
        assert_eq!(pull(r, (-1, 0), (150.0, 0.0), room), rect(110.0, 10.0, 40.0, 50.0));
        assert_eq!(shift(r, 500.0, -500.0, room), rect(100.0, 0.0, 100.0, 50.0));
        assert_eq!(whole(rect(-3.0, 0.4, 10.2, 9.9), room), rect(0.0, 0.0, 7.0, 10.0));
    }
    #[test]
    fn colours_there_and_back() {
        for c in [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 59, 48], [18, 52, 86], [255, 255, 255], [0, 0, 0], [128, 128, 128]] {
            let (h, s, v) = hsv(c);
            let back = from_hsv(h, s, v);
            assert!(c.iter().zip(back).all(|(a, b)| a.abs_diff(b) <= 1), "{c:?} {back:?}");
        }
    }
    #[test]
    fn what_tools_remember() {
        let mut k = Kit::default();
        k.set(Tool::Brush, Style { width: 900.0, alpha: 0.0, ..Style::default() });
        assert_eq!((k.style(Tool::Brush).width, k.style(Tool::Brush).alpha), (60.0, 0.05));
        let back: Kit = serde_json::from_str(&serde_json::to_string(&k).unwrap()).unwrap();
        assert_eq!(back, k);
        // One that is missing in the file is as new.
        let few: Kit = serde_json::from_str(r#"{"styles":[]}"#).unwrap();
        assert_eq!(few.style(Tool::Marker), Style::first(Tool::Marker));
        assert!(grain(0.01, 1.0) >= 6 && grain(1.0, 1.25) > grain(0.4, 1.25));
    }
}
