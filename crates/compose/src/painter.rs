//! A small vocabulary for drawing interface: rounded boxes, text, icons, rings, charts.
//! All coordinates are device-independent pixels.
use crate::gfx::Gfx;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};

const ICONS: &str = "Segoe Fluent Icons";

/// How round corners are, for the whole interface (Settings → Appearance → Roundness); 1 is as drawn.
static ROUND: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000);
pub fn set_round(k: f32) {
    ROUND.store(k.to_bits(), std::sync::atomic::Ordering::Relaxed);
}
pub fn round() -> f32 {
    f32::from_bits(ROUND.load(std::sync::atomic::Ordering::Relaxed))
}
/// Draw as if the interface were `k` times as round as drawn, then as round as before: corners that are already
/// worked out (pass 1), or pictures of another roundness.
pub fn with_round<R>(k: f32, f: impl FnOnce() -> R) -> R {
    let was = round();
    set_round(k);
    let r = f();
    set_round(was);
    r
}
/// A corner of `radius` on a box of `w`×`h`, as round as the interface is set to be. Whole pills and circles stay so;
/// a large box gets no rounder than `MOST`, or it would turn into a stadium.
pub fn corner(radius: f32, w: f32, h: f32) -> f32 {
    corner_at(round(), radius, w, h)
}
/// `corner`, with the interface `k` times as round as drawn.
pub fn corner_at(k: f32, radius: f32, w: f32, h: f32) -> f32 {
    let half = w.min(h) / 2.0;
    if radius <= 0.0 || radius >= half - 0.5 {
        return radius;
    }
    // A row or a button may be a pill.
    let most = if half <= PILL { half } else { MOST.max(radius) };
    (radius * k).min(most)
}
/// The roundest corner of a box inside a panel: less than that of the panel, which lies around it.
pub const MOST: f32 = 24.0;
/// Half the height of the highest row that still looks right as a pill.
const PILL: f32 = 30.0;
const ICONS_FALLBACK: &str = "Segoe MDL2 Assets";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub align: Align,
    pub color: Color,
    /// Break into lines instead of ending with an ellipsis.
    pub wrap: bool,
}

type Key = (u32, u16, Align, bool, bool);

/// Fonts; the same for every device.
pub struct Shared {
    dwrite: IDWriteFactory,
    formats: RefCell<HashMap<Key, IDWriteTextFormat>>,
    family: RefCell<(HSTRING, HSTRING)>,
    round: ID2D1StrokeStyle,
    /// Figures of equal width, so clocks and percentages do not wobble.
    tabular: IDWriteTypography,
    widths: RefCell<Widths>,
}

/// The size of a line of text, by its text, size and weight.
type Widths = HashMap<(String, u32, u16), (f32, f32)>;

/// How a range of characters of a page looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub from: usize,
    pub to: usize,
    pub size: Option<f32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}
/// A page of text as it is laid out. Positions count characters.
pub struct Leaf {
    l: Option<IDWriteTextLayout>,
    /// Where each character begins in UTF-16, and the end.
    units: Vec<u32>,
    line: f32,
}
impl Leaf {
    fn unit(&self, at: usize) -> u32 {
        self.units[at.min(self.units.len() - 1)]
    }
    fn range(&self, from: usize, to: usize) -> DWRITE_TEXT_RANGE {
        let a = self.unit(from);
        DWRITE_TEXT_RANGE { startPosition: a, length: self.unit(to).saturating_sub(a) }
    }
    pub fn height(&self) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        self.l.as_ref().map_or(0.0, |l| if unsafe { l.GetMetrics(&mut m) }.is_ok() { m.height } else { 0.0 })
    }
    /// Where a character is: its left edge, and the top and height of its line.
    pub fn spot(&self, at: usize) -> (f32, f32, f32) {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        match &self.l {
            Some(l) if unsafe { l.HitTestTextPosition(self.unit(at), false, &mut x, &mut y, &mut m) }.is_ok() => (x, y, m.height),
            _ => (0.0, 0.0, self.line),
        }
    }
    /// Which character is at a point.
    pub fn near(&self, (x, y): (f32, f32)) -> usize {
        let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        let Some(l) = &self.l else { return 0 };
        if unsafe { l.HitTestPoint(x, y, &mut trail, &mut inside, &mut m) }.is_err() {
            return 0;
        }
        let unit = m.textPosition + if trail.as_bool() { m.length } else { 0 };
        let at = self.units[1..].iter().take_while(|u| **u <= unit).count();
        // Past the end of a line means its end, not the beginning of the next one.
        if trail.as_bool() && at > 0 && self.spot(at).1 > m.top + 1.0 {
            at - 1
        } else {
            at
        }
    }
    /// The boxes that cover these characters, line by line.
    pub fn boxes(&self, (from, to): (usize, usize)) -> Vec<Rect> {
        let Some(l) = &self.l else { return vec![] };
        let at = self.range(from, to);
        let (mut m, mut n) = (vec![DWRITE_HIT_TEST_METRICS::default(); 16], 0);
        for _ in 0..2 {
            if unsafe { l.HitTestTextRange(at.startPosition, at.length, 0.0, 0.0, Some(&mut m), &mut n) }.is_ok() {
                m.truncate(n as usize);
                return m.iter().map(|m| rect(m.left, m.top, m.width, m.height)).collect();
            }
            m.resize(n as usize, DWRITE_HIT_TEST_METRICS::default());
        }
        vec![]
    }
}

impl Shared {
    pub(crate) fn new(factory: &ID2D1Factory1) -> Result<Self> {
        unsafe {
            let cap = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() };
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let tabular = dwrite.CreateTypography()?;
            tabular.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
            Ok(Self {
                dwrite,
                tabular,
                widths: Default::default(),
                formats: Default::default(),
                family: RefCell::new(("Segoe UI Variable Text".into(), "Segoe UI Variable Display".into())),
                round: factory.cast::<ID2D1Factory>()?.CreateStrokeStyle(&cap, None)?,
            })
        }
    }
    /// Empty name: the system's own typeface.
    pub fn set_family(&self, name: &str) {
        let sys = name.is_empty() || !self.has_family(name);
        *self.family.borrow_mut() = if sys { ("Segoe UI Variable Text".into(), "Segoe UI Variable Display".into()) } else { (name.into(), name.into()) };
        self.formats.borrow_mut().clear();
        self.widths.borrow_mut().clear();
    }
    pub fn has_family(&self, name: &str) -> bool {
        unsafe {
            let mut c = None;
            let (mut i, mut ok) = (0, BOOL(0));
            self.dwrite.GetSystemFontCollection(&mut c, false).is_ok() && c.is_some_and(|c: IDWriteFontCollection| c.FindFamilyName(&HSTRING::from(name), &mut i, &mut ok).is_ok()) && ok.as_bool()
        }
    }
    fn format(&self, size: f32, weight: u16, align: Align, wrap: bool, icon: bool) -> Result<IDWriteTextFormat> {
        let key = ((size * 100.0) as u32, weight, align, wrap, icon);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        unsafe {
            let fam = self.family.borrow();
            let name = if icon {
                HSTRING::from(if self.has_family(ICONS) { ICONS } else { ICONS_FALLBACK })
            } else if size >= 18.0 {
                fam.1.clone()
            } else {
                fam.0.clone()
            };
            let f = self.dwrite.CreateTextFormat(&name, None, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))?;
            f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(if wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER })?;
            f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            if !icon {
                let dots = self.dwrite.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            }
            self.formats.borrow_mut().insert(key, f.clone());
            Ok(f)
        }
    }
    fn layout(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> Result<IDWriteTextLayout> {
        unsafe {
            let f = self.format(size, weight, Align::Left, wrap.is_some(), false)?;
            let l = self.dwrite.CreateTextLayout(&text.encode_utf16().collect::<Vec<_>>(), &f, wrap.unwrap_or(1e5), 1e5)?;
            l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX })?;
            Ok(l)
        }
    }
    /// Width and height of one line, or of a wrapped paragraph.
    pub fn measure(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> (f32, f32) {
        let key = (text.to_string(), (size * 100.0) as u32, weight);
        if let Some(m) = self.widths.borrow().get(&key).filter(|_| wrap.is_none()) {
            return *m;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        let Ok(()) = self.layout(text, size, weight, wrap).and_then(|l| unsafe { l.GetMetrics(&mut m) }) else { return (0.0, 0.0) };
        let out = (m.widthIncludingTrailingWhitespace, m.height);
        if wrap.is_none() {
            let mut w = self.widths.borrow_mut();
            if w.len() > 2000 {
                w.clear();
            }
            w.insert(key, out);
        }
        out
    }
    /// A text broken into lines of a width, parts of it with a look of their own.
    pub fn leaf(&self, text: &str, size: f32, w: f32, looks: &[Look]) -> Leaf {
        let mut units = vec![0];
        units.extend(text.chars().scan(0, |n, c| {
            *n += c.len_utf16() as u32;
            Some(*n)
        }));
        let leaf = Leaf { l: self.layout(text, size, 400, Some(w)).ok(), units, line: size * 1.4 };
        if let Some(l) = &leaf.l {
            for k in looks {
                let at = leaf.range(k.from, k.to);
                unsafe {
                    let _ = k.size.map(|s| l.SetFontSize(s, at));
                    let _ = k.bold.then(|| l.SetFontWeight(DWRITE_FONT_WEIGHT(600), at));
                    let _ = k.italic.then(|| l.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, at));
                    let _ = k.underline.then(|| l.SetUnderline(true, at));
                    let _ = k.strike.then(|| l.SetStrikethrough(true, at));
                }
            }
        }
        leaf
    }
    /// Which character is at `x`.
    pub fn char_at(&self, text: &str, size: f32, weight: u16, x: f32) -> usize {
        unsafe {
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            let Ok(l) = self.layout(text, size, weight, None) else { return 0 };
            if l.HitTestPoint(x, 1.0, &mut trail, &mut inside, &mut m).is_err() {
                return 0;
            }
            let u16s = m.textPosition as usize + if trail.as_bool() { m.length as usize } else { 0 };
            let mut n = 0;
            text.chars()
                .take_while(|c| {
                    n += c.len_utf16();
                    n <= u16s
                })
                .count()
        }
    }
}

/// An image in main memory; uploaded once per device.
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    /// Premultiplied BGRA.
    pub bgra: Vec<u8>,
    gpu: RefCell<Option<(u64, ID2D1Bitmap1)>>,
    extent: std::cell::Cell<Option<f32>>,
}

impl Bitmap {
    /// How much of its box the picture reaches, along its longer side: 1 for one that touches its edges, about 0.85
    /// for an app icon drawn with the usual margin.
    pub fn extent(&self) -> f32 {
        if let Some(e) = self.extent.get() {
            return e;
        }
        let (w, h) = (self.w as usize, self.h as usize);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if self.bgra.get((y * w + x) * 4 + 3).is_some_and(|a| *a > 40) {
                    (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
                }
            }
        }
        let e = if x1 < x0 { 1.0 } else { (x1 - x0 + 1).max(y1 - y0 + 1) as f32 / w.max(h).max(1) as f32 };
        self.extent.set(Some(e));
        e
    }
    pub fn new(w: u32, h: u32, bgra: Vec<u8>) -> Rc<Bitmap> {
        assert_eq!(bgra.len(), (w * h * 4) as usize);
        Rc::new(Bitmap { w, h, bgra, gpu: RefCell::new(None), extent: Default::default() })
    }
}

pub struct Painter<'a> {
    dc: &'a ID2D1DeviceContext,
    gfx: &'a Gfx,
    base: Matrix3x2,
    pub scale: f32,
    pub size: (f32, f32),
    /// What can be seen of the area; anything outside is not worth drawing.
    seen: Rect,
    clips: Vec<Rect>,
}

fn c(v: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: v.r, g: v.g, b: v.b, a: v.a }
}
fn r(v: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: v.x, top: v.y, right: v.right(), bottom: v.bottom() }
}
fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

/// Icons that the font of Windows does not have: an alarm clock, which is no bell, and an hourglass, which is no
/// stopwatch.
pub const ALARM: char = '\u{10F001}';
pub const HOURGLASS: char = '\u{10F002}';
type Stroke = ((f32, f32), (f32, f32));
/// Their lines, from the middle, for an icon of the size 1.
fn drawn(glyph: char) -> Option<&'static [Stroke]> {
    const CLOCK: &[Stroke] =
        &[((0.0, -0.17), (0.0, 0.07)), ((0.0, 0.07), (0.15, 0.07)), ((-0.45, -0.27), (-0.26, -0.44)), ((0.45, -0.27), (0.26, -0.44)), ((-0.26, 0.36), (-0.36, 0.46)), ((0.26, 0.36), (0.36, 0.46))];
    const SAND: &[Stroke] = &[
        ((-0.33, -0.45), (0.33, -0.45)),
        ((-0.33, 0.45), (0.33, 0.45)),
        ((-0.25, -0.45), (-0.25, -0.27)),
        ((-0.25, -0.27), (0.0, 0.0)),
        ((0.0, 0.0), (-0.25, 0.27)),
        ((-0.25, 0.27), (-0.25, 0.45)),
        ((0.25, -0.45), (0.25, -0.27)),
        ((0.25, -0.27), (0.0, 0.0)),
        ((0.0, 0.0), (0.25, 0.27)),
        ((0.25, 0.27), (0.25, 0.45)),
        ((-0.1, 0.29), (0.1, 0.29)),
    ];
    match glyph {
        ALARM => Some(CLOCK),
        HOURGLASS => Some(SAND),
        _ => None,
    }
}

impl<'a> Painter<'a> {
    pub(crate) fn new(dc: &'a ID2D1DeviceContext, gfx: &'a Gfx, base: Matrix3x2, scale: f32, size: (f32, f32)) -> Self {
        unsafe {
            dc.SetTransform(&base);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        Self { dc, gfx, base, scale, size, seen: rect(0.0, 0.0, size.0, size.1), clips: vec![] }
    }
    pub fn shared(&self) -> &'a Shared {
        &self.gfx.shared
    }
    pub fn area(&self) -> Rect {
        rect(0.0, 0.0, self.size.0, self.size.1)
    }
    /// Whether any of `a` shows.
    pub fn sees(&self, a: Rect) -> bool {
        a.x < self.seen.right() && a.right() > self.seen.x && a.y < self.seen.bottom() && a.bottom() > self.seen.y
    }
    fn brush(&self, col: Color) -> Option<ID2D1SolidColorBrush> {
        unsafe { self.dc.CreateSolidColorBrush(&c(col), None).ok() }
    }
    fn gradient(&self, stops: &[(f32, Color)], a: (f32, f32), b: (f32, f32)) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let s: Vec<_> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: c(s.1) }).collect();
            let col = self.dc.cast::<ID2D1RenderTarget>().ok()?.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            self.dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(a.0, a.1), endPoint: v2(b.0, b.1) }, None, &col).ok()
        }
    }
    pub fn fill(&self, a: Rect, radius: f32, col: Color) {
        if col.a <= 0.0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let q = corner(radius, a.w, a.h).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b) }
        }
    }
    pub fn fill_gradient(&self, a: Rect, radius: f32, stops: &[(f32, Color)], horizontal: bool) {
        let q = corner(radius, a.w, a.h).min(a.w / 2.0).min(a.h / 2.0);
        let end = if horizontal { (a.right(), a.y) } else { (a.x, a.bottom()) };
        if let Some(b) = self.gradient(stops, (a.x, a.y), end) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b) }
        }
    }
    pub fn stroke(&self, a: Rect, radius: f32, width: f32, col: Color) {
        let radius = corner(radius, a.w, a.h);
        let a = a.inset(width / 2.0, width / 2.0);
        let q = (radius - width / 2.0).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b, width, None) }
        }
    }
    pub fn circle(&self, x: f32, y: f32, radius: f32, col: Color) {
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: radius, radiusY: radius }, &b) }
        }
    }
    /// A straight line with round ends.
    pub fn line(&self, a: (f32, f32), b: (f32, f32), width: f32, col: Color) {
        if let Some(br) = self.brush(col) {
            unsafe { self.dc.DrawLine(v2(a.0, a.1), v2(b.0, b.1), &br, width, &self.gfx.shared.round) }
        }
    }
    fn path(&self, build: impl FnOnce(&ID2D1GeometrySink)) -> Option<ID2D1PathGeometry1> {
        unsafe {
            let g = self.gfx.factory.CreatePathGeometry().ok()?;
            let s = g.Open().ok()?;
            build(&s);
            s.Close().ok()?;
            Some(g)
        }
    }
    /// An arc from twelve o'clock, clockwise; `from` and `to` in 0..=1.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&self, x: f32, y: f32, radius: f32, width: f32, from: f32, to: f32, col: Color) {
        let len = (to - from).clamp(0.0, 1.0);
        if len <= 0.002 {
            return;
        }
        if len >= 0.999 {
            if let Some(b) = self.brush(col) {
                unsafe { self.dc.DrawEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: radius, radiusY: radius }, &b, width, None) }
            }
            return;
        }
        let at = |t: f32| {
            let (s, c) = (t * std::f32::consts::TAU).sin_cos();
            v2(x + radius * s, y - radius * c)
        };
        let g = self.path(|s| unsafe {
            s.BeginFigure(at(from), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: at(from + len),
                size: D2D_SIZE_F { width: radius, height: radius },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if len > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
            });
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe { self.dc.DrawGeometry(&g, &b, width, &self.gfx.shared.round) }
        }
    }
    /// A closed shape through `points`, filled, with an optional edge of that width and colour.
    pub fn shape(&self, points: &[(f32, f32)], fill: Color, edge: Option<(f32, Color)>) {
        let Some((first, rest)) = points.split_first() else { return };
        let g = self.path(|s| unsafe {
            s.BeginFigure(v2(first.0, first.1), D2D1_FIGURE_BEGIN_FILLED);
            for p in rest {
                s.AddLine(v2(p.0, p.1));
            }
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        });
        let Some(g) = g else { return };
        if let Some(b) = self.brush(fill) {
            unsafe { self.dc.FillGeometry(&g, &b, None) }
        }
        if let Some((w, col)) = edge {
            if let Some(b) = self.brush(col) {
                unsafe { self.dc.DrawGeometry(&g, &b, w, &self.gfx.shared.round) }
            }
        }
    }
    /// A line drawn by hand through `points`, its corners rounded off; one point is a dot.
    pub fn scribble(&self, points: &[(f32, f32)], width: f32, col: Color) {
        if let Some(b) = self.brush(col) {
            self.trace(points, width, &b);
        }
    }
    /// The same line, but it uncovers the image that is stretched over `cover`.
    pub fn scribble_image(&self, points: &[(f32, f32)], width: f32, b: &Bitmap, cover: Rect) {
        let Some(img) = self.upload(b) else { return };
        let m = Matrix3x2 { M11: cover.w / b.w as f32, M12: 0.0, M21: 0.0, M22: cover.h / b.h as f32, M31: cover.x, M32: cover.y };
        let props = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
        if let Ok(b) = unsafe { self.dc.CreateBitmapBrush(&img, Some(&props), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: m })) } {
            self.trace(points, width, &b);
        }
    }
    fn trace(&self, points: &[(f32, f32)], width: f32, b: &ID2D1Brush) {
        let Some(&first) = points.first() else { return };
        let last = points[points.len() - 1];
        if points.iter().all(|p| *p == first) {
            let dot = D2D1_ELLIPSE { point: v2(first.0, first.1), radiusX: width / 2.0, radiusY: width / 2.0 };
            return unsafe { self.dc.FillEllipse(&dot, b) };
        }
        let g = self.path(|s| unsafe {
            s.BeginFigure(v2(first.0, first.1), D2D1_FIGURE_BEGIN_HOLLOW);
            for w in points.windows(2).skip(1) {
                // From the middle of one step to the middle of the next, bent towards the point between them.
                let (a, b) = (w[0], w[1]);
                s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v2(a.0, a.1), point2: v2((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0) });
            }
            s.AddLine(v2(last.0, last.1));
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        });
        if let Some(g) = g {
            unsafe { self.dc.DrawGeometry(&g, b, width, &self.gfx.shared.round) }
        }
    }
    /// An oval that fills `a`; with a width only its line, half of it outside.
    pub fn oval(&self, a: Rect, width: Option<f32>, col: Color) {
        let e = D2D1_ELLIPSE { point: v2(a.cx(), a.cy()), radiusX: a.w / 2.0, radiusY: a.h / 2.0 };
        if let Some(b) = self.brush(col) {
            unsafe {
                match width {
                    Some(w) => self.dc.DrawEllipse(&e, &b, w, None),
                    None => self.dc.FillEllipse(&e, &b),
                }
            }
        }
    }
    /// Draw in other units: 0, 0 lies at `origin`, and a step there is `k` here.
    pub fn zoomed(&mut self, origin: (f32, f32), k: f32, draw: impl FnOnce(&mut Painter)) {
        let b = self.base;
        let base = Matrix3x2 { M11: b.M11 * k, M12: b.M12 * k, M21: b.M21 * k, M22: b.M22 * k, M31: origin.0 * b.M11 + origin.1 * b.M21 + b.M31, M32: origin.0 * b.M12 + origin.1 * b.M22 + b.M32 };
        let mut p = Painter::new(self.dc, self.gfx, base, self.scale * k, (self.size.0 / k, self.size.1 / k));
        p.seen = self.seen.offset(-origin.0, -origin.1).scale(1.0 / k);
        draw(&mut p);
        drop(p);
        unsafe { self.dc.SetTransform(&self.base) }
    }
    /// Draw turned by `deg` degrees clockwise and stretched by `scale` around `about`, then carry on as before.
    pub fn turned(&mut self, about: (f32, f32), deg: f32, scale: (f32, f32), draw: impl FnOnce(&mut Painter)) {
        let (s, c) = deg.to_radians().sin_cos();
        let (sx, sy) = scale;
        let (x, y) = about;
        // Around the point: move it to the origin, stretch, turn, move it back.
        let m = Matrix3x2 { M11: sx * c, M12: sx * s, M21: -sy * s, M22: sy * c, M31: 0.0, M32: 0.0 };
        let m = Matrix3x2 { M31: x - (x * m.M11 + y * m.M21), M32: y - (x * m.M12 + y * m.M22), ..m };
        let b = self.base;
        let base = Matrix3x2 {
            M11: m.M11 * b.M11 + m.M12 * b.M21,
            M12: m.M11 * b.M12 + m.M12 * b.M22,
            M21: m.M21 * b.M11 + m.M22 * b.M21,
            M22: m.M21 * b.M12 + m.M22 * b.M22,
            M31: m.M31 * b.M11 + m.M32 * b.M21 + b.M31,
            M32: m.M31 * b.M12 + m.M32 * b.M22 + b.M32,
        };
        let mut p = Painter::new(self.dc, self.gfx, base, self.scale, self.size);
        p.seen = self.seen;
        draw(&mut p);
        drop(p);
        unsafe { self.dc.SetTransform(&self.base) }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&self, x: f32, y: f32, radius: f32, width: f32, value: f32, col: Color, track: Color) {
        self.arc(x, y, radius, width, 0.0, 1.0, track);
        self.arc(x, y, radius, width, 0.0, value.clamp(0.0, 1.0), col);
    }
    /// A smooth line through `values` (0..=1, left to right), optionally with a soft fill below.
    pub fn chart(&self, a: Rect, values: &[f32], width: f32, col: Color, fill: bool) {
        if values.len() < 2 {
            return;
        }
        let step = a.w / (values.len() - 1) as f32;
        let p = |i: usize| (a.x + i as f32 * step, a.bottom() - values[i].clamp(0.0, 1.0) * a.h);
        let curve = |s: &ID2D1GeometrySink| unsafe {
            for i in 1..values.len() {
                let (p0, p1) = (p(i - 1), p(i));
                let mx = (p0.0 + p1.0) / 2.0;
                s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(mx, p0.1), point2: v2(mx, p1.1), point3: v2(p1.0, p1.1) });
            }
        };
        if fill {
            let g = self.path(|s| unsafe {
                s.BeginFigure(v2(a.x, a.bottom()), D2D1_FIGURE_BEGIN_FILLED);
                s.AddLine(v2(p(0).0, p(0).1));
                curve(s);
                s.AddLine(v2(a.right(), a.bottom()));
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
            });
            if let (Some(g), Some(b)) = (g, self.gradient(&[(0.0, col.alpha(col.a * 0.35)), (1.0, col.alpha(0.0))], (a.x, a.y), (a.x, a.bottom()))) {
                unsafe { self.dc.FillGeometry(&g, &b, None) }
            }
        }
        let g = self.path(|s| unsafe {
            s.BeginFigure(v2(p(0).0, p(0).1), D2D1_FIGURE_BEGIN_HOLLOW);
            curve(s);
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe { self.dc.DrawGeometry(&g, &b, width, &self.gfx.shared.round) }
        }
    }
    /// One line, vertically centred in `a`, ending with an ellipsis when it does not fit.
    pub fn text(&self, s: &str, a: Rect, t: TextStyle) {
        if s.is_empty() || a.w <= 0.0 || !self.sees(a) {
            return;
        }
        let Some(b) = self.brush(t.color) else { return };
        unsafe {
            let sh = &self.gfx.shared;
            let Ok(f) = sh.format(t.size, t.weight, t.align, t.wrap, false) else { return };
            let utf: Vec<u16> = s.encode_utf16().collect();
            let Ok(l) = sh.dwrite.CreateTextLayout(&utf, &f, a.w, a.h) else { return };
            let _ = l.SetTypography(&sh.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: utf.len() as u32 });
            self.dc.DrawTextLayout(v2(a.x, a.y), &l, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }
    /// A page of text, some of it in another colour.
    pub fn leaf(&self, leaf: &Leaf, (x, y): (f32, f32), col: Color, others: &[(usize, usize)], other: Color) {
        let (Some(l), Some(b), Some(o)) = (&leaf.l, self.brush(col), self.brush(other)) else { return };
        unsafe {
            for (from, to) in others {
                let _ = l.SetDrawingEffect(&o, leaf.range(*from, *to));
            }
            self.dc.DrawTextLayout(v2(x, y), l, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
    }
    /// One line that fades out at its end instead of ending with an ellipsis, when it does not fit.
    pub fn text_fade(&self, s: &str, a: Rect, t: TextStyle) {
        if s.is_empty() || a.w <= 0.0 || !self.sees(a) {
            return;
        }
        if self.measure(s, t.size, t.weight) <= a.w {
            return self.text(s, a, t);
        }
        let fade = 20.0f32.min(a.w / 2.0);
        let Some(b) = self.gradient(&[(0.0, t.color), (1.0, t.color.alpha(0.0))], (a.right() - fade, a.y), (a.right(), a.y)) else { return };
        unsafe {
            let sh = &self.gfx.shared;
            let Ok(f) = sh.format(t.size, t.weight, Align::Left, false, false) else { return };
            let utf: Vec<u16> = s.encode_utf16().collect();
            let Ok(l) = sh.dwrite.CreateTextLayout(&utf, &f, a.w, a.h) else { return };
            let _ = l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_NONE, ..Default::default() }, None);
            let _ = l.SetTypography(&sh.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: utf.len() as u32 });
            self.dc.DrawTextLayout(v2(a.x, a.y), &l, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }
    pub fn measure(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.gfx.shared.measure(s, size, weight, None).0
    }
    /// How high the text gets when it is broken into lines of this width.
    pub fn height(&self, s: &str, size: f32, weight: u16, w: f32) -> f32 {
        self.gfx.shared.measure(s, size, weight, Some(w)).1
    }
    /// A glyph from the system icon font, centred in `a`.
    pub fn icon(&self, glyph: char, a: Rect, size: f32, col: Color) {
        if !self.sees(a) {
            return;
        }
        if let Some(lines) = drawn(glyph) {
            let at = |p: (f32, f32)| (a.cx() + p.0 * size, a.cy() + p.1 * size);
            let width = (size * 0.07).max(1.0);
            if glyph == ALARM {
                let r = 0.39 * size;
                let (x, y) = at((0.0, 0.05));
                self.stroke(Rect { x: x - r, y: y - r, w: 2.0 * r, h: 2.0 * r }, r, width, col);
            }
            return lines.iter().for_each(|l| self.line(at(l.0), at(l.1), width, col));
        }
        let Some(b) = self.brush(col) else { return };
        unsafe {
            let Ok(f) = self.gfx.shared.format(size, 400, Align::Center, false, true) else { return };
            let mut buf = [0u16; 2];
            let grow = a.inset(-size, -size);
            self.dc.DrawText(glyph.encode_utf16(&mut buf), &f, &r(grow), &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }
    fn upload(&self, b: &Bitmap) -> Option<ID2D1Bitmap1> {
        let gen = self.gfx.generation();
        if let Some((g, x)) = b.gpu.borrow().as_ref() {
            if *g == gen {
                return Some(x.clone());
            }
        }
        let made = unsafe {
            self.dc.CreateBitmap(
                D2D_SIZE_U { width: b.w, height: b.h },
                Some(b.bgra.as_ptr() as _),
                b.w * 4,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                },
            )
        }
        .ok()?;
        *b.gpu.borrow_mut() = Some((gen, made.clone()));
        Some(made)
    }
    /// The image covering `a` (cropped, never stretched), with rounded corners.
    pub fn image(&self, b: &Bitmap, a: Rect, radius: f32, opacity: f32) {
        self.image_part(b, a, a, radius, opacity);
    }
    /// The image laid over `cover` as `image` would, but only the part of it inside `a`: what glass there shows.
    pub fn image_part(&self, b: &Bitmap, cover: Rect, a: Rect, radius: f32, opacity: f32) {
        if !self.sees(a) {
            return;
        }
        let radius = corner(radius, a.w, a.h);
        let Some(img) = self.upload(b) else { return };
        let k = (cover.w / b.w as f32).max(cover.h / b.h as f32);
        let (w, h) = (b.w as f32 * k, b.h as f32 * k);
        let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cover.cx() - w / 2.0, M32: cover.cy() - h / 2.0 };
        unsafe {
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
            let bp = D2D1_BRUSH_PROPERTIES { opacity, transform: m };
            if let Ok(br) = self.dc.CreateBitmapBrush(&img, Some(&props), Some(&bp)) {
                self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: radius, radiusY: radius }, &br);
            }
        }
    }
    /// The whole image stretched over `a`.
    pub fn image_stretch(&self, b: &Bitmap, a: Rect, opacity: f32) {
        if !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(b) else { return };
        unsafe { self.dc.DrawBitmap(&img, Some(&r(a)), opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) }
    }
    /// The whole image inside `a`, keeping its shape.
    pub fn image_fit(&self, b: &Bitmap, a: Rect, opacity: f32) {
        if !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(b) else { return };
        let k = (a.w / b.w as f32).min(a.h / b.h as f32);
        let to = r(a.center(b.w as f32 * k, b.h as f32 * k));
        unsafe { self.dc.DrawBitmap(&img, Some(&to), opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) }
    }
    /// Draw inside `r` as if it were a painter of its own.
    pub fn inner(&mut self, r: Rect, draw: impl FnOnce(&mut Painter)) {
        let base = Matrix3x2 { M31: self.base.M31 + r.x * self.scale, M32: self.base.M32 + r.y * self.scale, ..self.base };
        let mut p = Painter::new(self.dc, self.gfx, base, self.scale, (r.w, r.h));
        // Things may stick out of `r`, so only the outer limits count.
        p.seen = self.seen.offset(-r.x, -r.y);
        draw(&mut p);
        drop(p);
        unsafe { self.dc.SetTransform(&self.base) }
    }
    pub fn clip(&mut self, a: Rect) {
        unsafe { self.dc.PushAxisAlignedClip(&r(a), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) }
        self.clips.push(self.seen);
        let s = self.seen;
        let (x, y) = (s.x.max(a.x), s.y.max(a.y));
        self.seen = rect(x, y, (s.right().min(a.right()) - x).max(0.0), (s.bottom().min(a.bottom()) - y).max(0.0));
    }
    pub fn unclip(&mut self) {
        if let Some(s) = self.clips.pop() {
            self.seen = s;
            unsafe { self.dc.PopAxisAlignedClip() }
        }
    }
    /// Black pixels of a rounded, blurred box: the shadow texture.
    pub(crate) fn raw(&self, w: u32, h: u32, bgra: &[u8]) {
        let b = Bitmap { w, h, bgra: bgra.to_vec(), gpu: RefCell::new(None), extent: Default::default() };
        if let Some(img) = self.upload(&b) {
            unsafe { self.dc.DrawBitmap(&img, Some(&r(rect(0.0, 0.0, w as f32 / self.scale, h as f32 / self.scale))), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None) }
        }
    }
}

/// A shape of curves, ready to be painted.
pub struct Outline(ID2D1PathGeometry1);
/// Colours that change along a line, from one point to another.
pub struct Blend<'a> {
    pub stops: &'a [(f32, Color)],
    pub from: (f32, f32),
    pub to: (f32, f32),
}
/// A blurred copy of a picture in one colour, that lies under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    pub down: f32,
    pub blur: f32,
    pub color: Color,
}

impl Painter<'_> {
    /// Closed figures, each a point and then three for every curve.
    pub fn outline(&self, figures: &[Vec<(f32, f32)>]) -> Option<Outline> {
        let v = |p: &(f32, f32)| v2(p.0, p.1);
        self.path(|s| unsafe {
            s.SetFillMode(D2D1_FILL_MODE_WINDING);
            for f in figures.iter().filter(|f| f.len() > 3) {
                s.BeginFigure(v(&f[0]), D2D1_FIGURE_BEGIN_FILLED);
                let curves: Vec<_> = f[1..].as_chunks::<3>().0.iter().map(|[a, b, c]| D2D1_BEZIER_SEGMENT { point1: v(a), point2: v(b), point3: v(c) }).collect();
                s.AddBeziers(&curves);
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
        })
        .map(Outline)
    }
    pub fn fill_outline(&self, o: &Outline, b: &Blend) {
        if let Some(b) = self.gradient(b.stops, b.from, b.to) {
            unsafe { self.dc.FillGeometry(&o.0, &b, None) }
        }
    }
    /// Its edge, `width` wide, half of it outside.
    pub fn stroke_outline(&self, o: &Outline, b: &Blend, width: f32) {
        if let Some(b) = self.gradient(b.stops, b.from, b.to) {
            unsafe { self.dc.DrawGeometry(&o.0, &b, width, &self.gfx.shared.round) }
        }
    }
    /// Only what lies inside the shape is seen of what is drawn.
    pub fn within(&self, o: &Outline, draw: impl FnOnce()) {
        self.masked(&o.0, draw)
    }
    /// Only what lies outside a rounded box is seen of what is drawn.
    pub fn outside(&self, a: Rect, radius: f32, draw: impl FnOnce()) {
        let far = 4.0 * a.w.max(a.h);
        let group = unsafe {
            let hole = self.gfx.factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: radius, radiusY: radius });
            let all = self.gfx.factory.CreateRectangleGeometry(&r(a.inset(-far, -far)));
            match (hole, all) {
                (Ok(h), Ok(a)) => match (h.cast(), a.cast()) {
                    (Ok(h), Ok(a)) => self.gfx.factory.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &[Some(h), Some(a)]).ok(),
                    _ => None,
                },
                _ => None,
            }
        };
        if let Some(g) = group {
            self.masked(&g, draw)
        }
    }
    /// A rounded box with colours that change along any line.
    pub fn fill_blend(&self, a: Rect, radius: f32, b: &Blend) {
        let q = corner(radius, a.w, a.h).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.gradient(b.stops, b.from, b.to) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b) }
        }
    }
    fn masked(&self, g: &impl Interface, draw: impl FnOnce()) {
        let Ok(g) = g.cast::<ID2D1Geometry>() else { return };
        unsafe {
            let all = D2D_RECT_F { left: f32::MIN, top: f32::MIN, right: f32::MAX, bottom: f32::MAX };
            let mut l = D2D1_LAYER_PARAMETERS1 {
                contentBounds: all,
                geometricMask: std::mem::ManuallyDrop::new(Some(g)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            self.dc.PushLayer(&l, None);
            std::mem::ManuallyDrop::drop(&mut l.geometricMask);
            draw();
            self.dc.PopLayer();
        }
    }
    /// Lay blurred copies of what is drawn under it, each made of the picture with those before it. All of it
    /// lies inside `area`. Without `whole` only the copies are painted.
    pub fn lit(&self, area: Rect, shades: &[Shade], whole: bool, draw: impl Fn(&Painter)) {
        let done = !shades.is_empty() && self.shaded(area, shades, whole, &draw).is_ok();
        if !done && whole {
            draw(self);
        }
    }
    fn shaded(&self, area: Rect, shades: &[Shade], whole: bool, draw: &impl Fn(&Painter)) -> Result<()> {
        // In whole pixels of the surface.
        let (x, y) = ((self.base.M31 + area.x * self.scale).floor(), (self.base.M32 + area.y * self.scale).floor());
        let (w, h) = ((area.w * self.scale).ceil() as u32 + 1, (area.h * self.scale).ceil() as u32 + 1);
        unsafe {
            let dc = self.gfx.context()?;
            let format = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
            let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: format, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() };
            let sheet = |paint: &dyn Fn()| -> Result<ID2D1Bitmap1> {
                let b = dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props)?;
                dc.SetTarget(&b);
                dc.BeginDraw();
                dc.SetTransform(&Matrix3x2::identity());
                dc.Clear(None);
                paint();
                dc.EndDraw(None, None)?;
                dc.SetTarget(None);
                Ok(b)
            };
            let base = Matrix3x2 { M31: self.base.M31 - x, M32: self.base.M32 - y, ..self.base };
            let mut all = sheet(&|| {
                dc.SetTransform(&base);
                let mut p = Painter::new(&dc, self.gfx, base, self.scale, self.size);
                p.seen = area;
                draw(&p)
            })?;
            let put = |dc: &ID2D1DeviceContext, i: &ID2D1Image, at: Vector2| dc.DrawImage(i, Some(&at), None, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            let mut copies = vec![];
            for (n, s) in shades.iter().enumerate() {
                let e = self.dc.CreateEffect(&CLSID_D2D1Shadow)?;
                e.SetInput(0, &all, true);
                let c = [s.color.r, s.color.g, s.color.b, s.color.a].map(f32::to_ne_bytes).concat();
                e.SetValue(D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &(s.blur * self.scale).to_ne_bytes())?;
                e.SetValue(D2D1_SHADOW_PROP_COLOR.0 as u32, D2D1_PROPERTY_TYPE_VECTOR4, &c)?;
                let (copy, at) = (e.GetOutput()?, v2(0.0, s.down * self.scale));
                if whole || n + 1 < shades.len() {
                    let under: ID2D1Image = all.cast()?;
                    all = sheet(&|| {
                        put(&dc, &copy, at);
                        put(&dc, &under, v2(0.0, 0.0));
                    })?;
                }
                copies.push((copy, at));
            }
            self.dc.SetTransform(&Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: x, M32: y });
            if whole {
                put(self.dc, &all.cast()?, v2(0.0, 0.0));
            } else {
                copies.iter().rev().for_each(|(copy, at)| put(self.dc, copy, *at));
            }
            self.dc.SetTransform(&self.base);
            Ok(())
        }
    }
}

impl Drop for Painter<'_> {
    fn drop(&mut self) {
        while !self.clips.is_empty() {
            self.unclip();
        }
    }
}
