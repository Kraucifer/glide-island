//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::{self, Effect};
use crate::gfx::{Gfx, Layer};
use crate::liquid::{self, Liquid};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    /// What is on the screen, captured as it changes: the size of the overlay, at its origin.
    Screen(CompositionDrawingSurface),
    Solid,
}

/// Where the backdrop of one piece of glass comes from.
enum Source {
    /// What is behind the window. The compositor will not move it about.
    Host(CompositionBrush),
    /// A picture of the whole overlay, and how many overlay pixels go to one of its own.
    Surface((ICompositionSurface, (f32, f32))),
}

/// One more use of the backdrop in an effect graph. The graph has to be a tree, so every use is a node of its own; and
/// a picture that is moved about may only be used once, so each use of a picture gets a source of its own.
fn take(src: &Source, names: &mut Vec<HSTRING>) -> Result<IGraphicsEffectSource> {
    let name = match src {
        Source::Host(_) => HSTRING::from("behind"),
        Source::Surface(_) => HSTRING::from(format!("s{}", names.len())),
    };
    let p = CompositionEffectSourceParameter::Create(&name)?;
    names.push(name);
    p.cast()
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    pub skins: Rc<Skins>,
}

/// One layer of a shadow, in units of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cast {
    /// How far down it falls.
    pub y: f32,
    /// How wide its edge is, both ways from where a sharp one would be.
    pub blur: f32,
    /// How much larger than the glass it is on every side; smaller when negative.
    pub spread: f32,
    pub dark: f32,
}
impl Cast {
    /// As it is `k` times larger.
    fn sized(self, k: f32) -> Cast {
        Cast { y: self.y * k, blur: self.blur * k, spread: self.spread * k, ..self }
    }
    /// How dark it is `d` past its own sharp edge.
    fn at(&self, d: f32) -> f32 {
        let t = ((self.blur - d) / (2.0 * self.blur.max(0.5))).clamp(0.0, 1.0);
        self.dark * t * t * (3.0 - 2.0 * t)
    }
}
/// How glass casts its shadow: from the light above, and as a halo all around.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShadowLook(pub [Cast; 2]);
impl ShadowLook {
    pub fn shown(&self) -> bool {
        self.0.iter().any(|c| c.dark > 0.001)
    }
    /// As dark as `k` of itself.
    pub fn times(self, k: f32) -> ShadowLook {
        ShadowLook(self.0.map(|c| Cast { dark: c.dark * k, ..c }))
    }
    /// The same `k` times larger.
    pub fn sized(self, k: f32) -> ShadowLook {
        ShadowLook(self.0.map(|c| c.sized(k)))
    }
    /// The furthest it gets from the glass.
    pub fn reach(&self) -> f32 {
        self.0.iter().filter(|c| c.dark > 0.0).map(|c| c.blur + c.spread + c.y.abs()).fold(0.0, f32::max)
    }
}

/// The edges of liquid glass, drawn once for each size of corner and kept.
pub struct Skins {
    gfx: Rc<Gfx>,
    pub liquid: Liquid,
    pub scale: f32,
    dark: bool,
    /// In pixels.
    shadow: ShadowLook,
    made: RefCell<HashMap<(u32, u32), Option<Edges>>>,
    /// The layers of the shadow for each size of corner.
    cast: RefCell<HashMap<u32, [Option<CompositionNineGridBrush>; 2]>>,
    layers: RefCell<Vec<Layer>>,
}

/// The light on the edge of a piece of glass, and how far in from the edge it bends what is behind it; both stretch
/// to any size.
#[derive(Clone)]
pub struct Edges {
    pub skin: CompositionNineGridBrush,
    pub ring: CompositionNineGridBrush,
}

impl Skins {
    /// The corner and the thick band along the edge of a piece of glass, in whole pixels: the pictures are drawn
    /// for these. Small glass gets a narrower band, so that the picture still fits.
    pub fn key(&self, s: &Shape) -> (u32, u32) {
        let full = self.liquid.band(self.scale);
        let side = s.rect.w.min(s.rect.h);
        if side < 8.0 {
            // Not placed yet.
            return (s.radius.max(0.0).round() as u32, full.round().max(1.0) as u32);
        }
        (s.radius.clamp(0.0, side / 2.0).round() as u32, full.min(side * 0.3).round().max(1.0) as u32)
    }
    pub fn get(&self, key: (u32, u32)) -> Option<Edges> {
        if let Some(m) = self.made.borrow().get(&key) {
            return m.clone();
        }
        let made = self.make(key.0 as f32, key.1 as f32).ok();
        self.made.borrow_mut().insert(key, made.clone());
        made
    }
    /// A picture `n` pixels wide and high that keeps `inset` at its edges as it is and stretches the rest.
    fn nine(&self, n: u32, inset: f32, px: &[u8]) -> Result<CompositionNineGridBrush> {
        let layer = self.gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, px))?;
        layer.stretch()?;
        let b = self.gfx.compositor.CreateNineGridBrush()?;
        b.SetInsets(inset)?;
        b.SetSource(layer.brush())?;
        self.layers.borrow_mut().push(layer);
        Ok(b)
    }
    /// The layers of the shadow of glass with this corner, so that it is as round as the glass.
    fn cast(&self, corner: u32) -> [Option<CompositionNineGridBrush>; 2] {
        if let Some(m) = self.cast.borrow().get(&corner) {
            return m.clone();
        }
        let made = self.shadow.0.map(|c| {
            let corner = (corner as f32 + c.spread).max(0.0).round();
            let inset = c.blur + corner;
            let n = inset as u32 * 2 + 2;
            (c.dark > 0.001).then(|| self.nine(n, inset, &cast_pixels(n, corner, &c)).ok()).flatten()
        });
        self.cast.borrow_mut().insert(corner, made.clone());
        made
    }
    fn make(&self, radius: f32, band: f32) -> Result<Edges> {
        let (n, inset) = liquid::grid(radius, band);
        let nine = |px: Vec<u8>| self.nine(n, inset, &px);
        let skin = nine(liquid::skin(n, n, radius, band, &self.liquid, self.scale, self.dark))?;
        Ok(Edges { skin, ring: nine(liquid::ring(n, n, radius, band))? })
    }
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, shadow: ShadowLook, liquid: Liquid, dark: bool) -> Result<GlassStyle> {
        let whole = |c: Cast| Cast { y: c.y.round(), blur: c.blur.round(), spread: c.spread.round(), ..c };
        let shadow = ShadowLook(shadow.sized(scale).0.map(whole));
        let none = || RefCell::new(HashMap::new());
        let skins = Rc::new(Skins { gfx: gfx.clone(), liquid, scale, dark, shadow, made: RefCell::new(HashMap::new()), cast: none(), layers: RefCell::new(vec![]) });
        Ok(GlassStyle { backdrop, skins })
    }
}

/// How far a point is from a rounded box around the origin; negative inside.
fn past(x: f32, y: f32, hw: f32, hh: f32, corner: f32) -> f32 {
    let corner = corner.clamp(0.0, hw.min(hh).max(0.0));
    let (qx, qy) = (x.abs() - hw + corner, y.abs() - hh + corner);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner
}
fn black(w: u32, h: u32, a: impl Fn(f32, f32) -> f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let a = a(x as f32 + 0.5 - w as f32 / 2.0, y as f32 + 0.5 - h as f32 / 2.0);
            out.extend_from_slice(&[0, 0, 0, (a.clamp(0.0, 1.0) * 255.0).round() as u8]);
        }
    }
    out
}
/// One layer of a shadow as a picture `n` pixels wide and high, to be stretched to any size from its middle.
fn cast_pixels(n: u32, corner: f32, c: &Cast) -> Vec<u8> {
    let half = n as f32 / 2.0 - c.blur;
    black(n, n, |x, y| c.at(past(x, y, half, half, corner)))
}
/// The whole shadow of a box `w`×`h` pixels, with `margin` of room on every side; black, premultiplied. What the
/// compositor puts together from its layers, for pictures of it. Nothing under the box itself: glass hides that.
pub fn shadow_pixels(w: f32, h: f32, margin: f32, corner: f32, s: &ShadowLook) -> (u32, u32, Vec<u8>) {
    let (pw, ph) = ((w + 2.0 * margin).round() as u32, (h + 2.0 * margin).round() as u32);
    let shown = |x: f32, y: f32| (past(x, y, w / 2.0, h / 2.0, corner) + 1.0).clamp(0.0, 1.0);
    let px = black(pw, ph, |x, y| shown(x, y) * (1.0 - s.0.iter().map(|c| 1.0 - c.at(past(x, y - c.y, w / 2.0 + c.spread, h / 2.0 + c.spread, corner + c.spread))).product::<f32>()));
    (pw, ph, px)
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    /// The layers of the shadow: from the light above, and the halo over it.
    shadow: [SpriteVisual; 2],
    /// The corner their pictures are drawn for.
    round: Cell<u32>,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    little: Cell<bool>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    /// The light on the edge of liquid glass, over the tint and under the content.
    skin: SpriteVisual,
    /// The bent copies of the backdrop near the edge, over it: the compositor takes only so much in one brush.
    lenses: [SpriteVisual; 2],
    skins: RefCell<Option<Rc<Skins>>>,
    /// The brushes of liquid glass that need the ring of the edge.
    bent: RefCell<Vec<CompositionEffectBrush>>,
    /// The corner and the band, in pixels, the edge pictures are drawn for.
    corner: Cell<(u32, u32)>,
    made: Cell<&'static str>,
    /// How it was made, to make it again in other colours.
    behind: RefCell<Option<Backdrop>>,
    /// How bright white behind it may be.
    bright: Cell<f32>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, g.h / 2), Min(g.r, g.h / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = [c.CreateSpriteVisual()?, c.CreateSpriteVisual()?];
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint, skin) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        let lenses = [c.CreateSpriteVisual()?, c.CreateSpriteVisual()?];
        for v in [&skin, &lenses[0], &lenses[1]] {
            v.SetIsVisible(false)?;
        }
        for v in [&backdrop, &lenses[0], &lenses[1], &tint, &skin] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Min(g.r, g.h / 2) - 0.5, Min(g.r, g.h / 2) - 0.5)"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        for v in &shadow {
            kids.InsertAtTop(v)?;
        }
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            shadow,
            round: Cell::new(0),
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            little: Cell::new(false),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            skin,
            lenses,
            skins: RefCell::new(None),
            bent: RefCell::new(vec![]),
            corner: Cell::new((0, 0)),
            made: Cell::new("plain"),
            behind: RefCell::new(None),
            bright: Cell::new(1.0),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.lenses[1])?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        let skins = &s.skins;
        let key = skins.key(&self.target());
        let edges = if skins.liquid.off() { None } else { skins.get(key) };
        self.corner.set(key);
        self.skins.replace(Some(skins.clone()));
        self.bent.borrow_mut().clear();
        self.behind.replace(Some(s.backdrop.clone()));
        self.bright.set(p.bright);
        // Raw blur washes colours out; put some life back.
        let sat = if p.dark { 1.55 } else { 1.35 };
        let solid = || -> Result<CompositionBrush> { c.CreateColorBrushWithColor(ui_color(p.solid))?.cast() };
        // The brush, the bent copies over it, what it was made of, and whether it covers the whole overlay rather than
        // the glass.
        let (brush, lenses, made, whole): (CompositionBrush, Vec<CompositionEffectBrush>, &str, bool) = match &s.backdrop {
            Backdrop::Live => match c.CreateHostBackdropBrush() {
                Ok(b) => match self.liquid(skins, &Source::Host(b.cast()?), Some(sat), edges.as_ref()) {
                    Ok((brush, lenses, made)) => (brush.cast()?, lenses, made, false),
                    Err(_) => (solid()?, vec![], "solid", false),
                },
                Err(_) => (solid()?, vec![], "solid", false),
            },
            Backdrop::Wallpaper(b) => match b.cast::<CompositionSurfaceBrush>().ok().and_then(|b| b.Surface().ok()).and_then(|sf| self.fit(sf)).filter(|_| !skins.liquid.off()) {
                Some(pic) => match self.liquid(skins, &Source::Surface(pic), None, edges.as_ref()) {
                    Ok((brush, lenses, made)) => (brush.cast()?, lenses, made, false),
                    Err(_) => (b.clone(), vec![], "wallpaper", true),
                },
                None => (b.clone(), vec![], "wallpaper", true),
            },
            Backdrop::Screen(sf) => match sf.cast().ok().and_then(|sf| self.fit(sf)).map(|pic| self.liquid(skins, &Source::Surface(pic), Some(sat), edges.as_ref())) {
                Some(Ok((brush, lenses, made))) => (brush.cast()?, lenses, made, false),
                _ => (solid()?, vec![], "solid", false),
            },
            Backdrop::Solid => (solid()?, vec![], "solid", false),
        };
        self.backdrop.SetBrush(&brush)?;
        for (i, v) in self.lenses.iter().enumerate() {
            match lenses.get(i) {
                Some(b) => {
                    v.SetBrush(b)?;
                    v.SetIsVisible(true)?;
                }
                None => v.SetIsVisible(false)?,
            }
        }
        self.made.set(made);
        if let Some(f) = &*self.frost.borrow() {
            // Our own window is never in the backdrop, so what other glass shows underneath has to be added.
            let live = matches!(s.backdrop, Backdrop::Live | Backdrop::Screen(_));
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, (20.0 * s.skins.scale).round()))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        let expr = |e: &HSTRING| self.expr(e);
        if whole {
            // The wallpaper is drawn as if the sprite were the whole screen.
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        self.tint(p, false)?;

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.alpha(p.rim.a * 0.3)))?)?;
        self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;

        for (v, l) in self.shadow.iter().zip(&skins.shadow.0) {
            let r = l.blur + l.spread;
            v.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - ({r}), g.py - g.h * g.ay - ({r}) + {}, 0)", l.y)))?)?;
            v.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(Max(g.w + ({}), 0), Max(g.h + ({}), 0))", r * 2.0, r * 2.0)))?)?;
        }
        self.round.set(key.0);
        self.cast(skins, key.0)?;
        match edges.filter(|_| skins.liquid.edged()) {
            Some(e) => {
                self.skin.SetBrush(&e.skin)?;
                self.skin.SetIsVisible(true)
            }
            None => self.skin.SetIsVisible(false),
        }
    }

    /// Without the glass itself, only what is on it: for islands that lie on a plate of their own glass.
    pub fn bare(&self, on: bool) -> Result<()> {
        let k = if on { 0.0 } else { 1.0 };
        for v in self.shadow.iter().chain(&self.lenses).chain([&self.backdrop, &self.tint, &self.skin]) {
            v.SetOpacity(k)?;
        }
        self.rim.SetOpacity(k)
    }
    /// In the colours of `p`, made again only if other light has to come through.
    pub fn recolour(&self, p: &Palette) -> Result<()> {
        let was = (self.behind.borrow().clone(), self.skins.borrow().clone());
        match was {
            (Some(backdrop), Some(skins)) if self.bright.get() != p.bright => self.style(&GlassStyle { backdrop, skins }, p),
            _ => self.tint(p, true),
        }
    }
    /// Colour the glass again, keeping how it is made: when it is painted, or no longer. `solid`: the opaque fallback
    /// is shown, and takes the colour too.
    pub fn tint(&self, p: &Palette, solid: bool) -> Result<()> {
        let c = &self.gfx.compositor;
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;
        self.tint.SetBrush(&tint)?;
        if solid && self.made.get() == "solid" {
            self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
        }
        Ok(())
    }

    /// The backdrop of liquid glass, the bent copies of it that go over it, and what it was made of. Frosted, and
    /// thick at the edge: there a picture that can be moved about is magnified more and more towards the rim, so that
    /// the edge seems to bend what is behind it, the red a little more than the rest when the colours split. What is
    /// behind the window cannot be moved, so there the edge only gathers light. Smaller graphs are tried when the
    /// compositor does not take a larger one; the last is glass as it always was.
    fn liquid(&self, skins: &Skins, src: &Source, sat: Option<f32>, edges: Option<&Edges>) -> Result<(CompositionEffectBrush, Vec<CompositionEffectBrush>, &'static str)> {
        let made = self.liquid_as(skins, src, sat, edges);
        if made.is_err() && self.bright.get() < 1.0 {
            // Bright glass is better than none.
            self.bright.set(1.0);
            return self.liquid_as(skins, src, sat, edges);
        }
        made
    }
    fn liquid_as(&self, skins: &Skins, src: &Source, sat: Option<f32>, edges: Option<&Edges>) -> Result<(CompositionEffectBrush, Vec<CompositionEffectBrush>, &'static str)> {
        let l = &skins.liquid;
        let frosted = if l.blur(skins.scale) >= 0.5 { "frost" } else { "plain" };
        match (src, edges) {
            (Source::Surface(_), Some(e)) if l.bend(skins.scale) > 0.0 => {
                let base = self.base(skins, src, sat, None)?;
                let split = l.dispersion > 0.03;
                // Two brushes, for the compositor takes no more than four sources in one: the gentler steps, and the
                // last one at the rim, where the colours split.
                let inner = self.bend(skins, src, sat, &e.ring, 0..liquid::STEPS - 1, false);
                let outer = if split { self.bend(skins, src, sat, &e.ring, liquid::STEPS - 1..liquid::STEPS, true).ok() } else { None };
                let (outer, made) = match outer {
                    Some(b) => (Ok(b), "split"),
                    None => (self.bend(skins, src, sat, &e.ring, liquid::STEPS - 1..liquid::STEPS, false), "bent"),
                };
                match (inner, outer) {
                    (Ok(a), Ok(b)) => {
                        self.bent.borrow_mut().extend([a.clone(), b.clone()]);
                        Ok((base, vec![a, b], made))
                    }
                    _ => Ok((base, vec![], frosted)),
                }
            }
            (Source::Host(_), Some(e)) if l.refraction > 0.001 => match self.base(skins, src, sat, Some(&e.ring)) {
                Ok(b) => {
                    self.bent.borrow_mut().push(b.clone());
                    Ok((b, vec![], "edge"))
                }
                Err(_) => Ok((self.base(skins, src, sat, None)?, vec![], frosted)),
            },
            _ => Ok((self.base(skins, src, sat, None)?, vec![], frosted)),
        }
    }
    /// What the backdrop was made of, for looking into it: `split`, `bent`, `edge`, `frost`, `plain`, `wallpaper` or
    /// `solid`.
    pub fn made(&self) -> &'static str {
        self.made.get()
    }
    /// The frosted backdrop; with a ring, also the thick edge that gathers light.
    fn base(&self, skins: &Skins, src: &Source, sat: Option<f32>, ring: Option<&CompositionNineGridBrush>) -> Result<CompositionEffectBrush> {
        let l = &skins.liquid;
        let mut names = vec![];
        let seen: IGraphicsEffectSource = match ring {
            Some(_) => {
                // A wider blur stands for what the thick edge gathers from further in.
                let copy: IGraphicsEffectSource = Effect::blur(take(src, &mut names)?, (l.bend(skins.scale) * 0.6).max(1.0)).cast()?;
                let copy = if l.refraction > 0.01 { Effect::color_matrix(copy, liquid::vivid(l.refraction)).cast()? } else { copy };
                let edge = Effect::alpha_mask(copy, CompositionEffectSourceParameter::Create(h!("ring"))?.cast()?);
                Effect::composite(effect::SOURCE_OVER, vec![take(src, &mut names)?, edge.cast()?]).cast()?
            }
            None => take(src, &mut names)?,
        };
        self.brush(self.finish(skins, seen, sat)?, &names, &[], src, ring)
    }
    /// Copies `steps` of the backdrop, each magnified a step more and showing where the edge bends that much; clear
    /// everywhere else.
    #[allow(clippy::too_many_arguments)]
    fn bend(&self, skins: &Skins, src: &Source, sat: Option<f32>, ring: &CompositionNineGridBrush, steps: std::ops::Range<usize>, split: bool) -> Result<CompositionEffectBrush> {
        let l = &skins.liquid;
        let t = self.target();
        let (w, h) = (t.rect.w.max(1.0), t.rect.h.max(1.0));
        let mut names = vec![];
        let mut lenses: Vec<(String, f32)> = vec![];
        let mut layers = vec![];
        for step in steps {
            let b = l.bend(skins.scale) * (step + 1) as f32 / liquid::STEPS as f32;
            let mut lens = |name: String, bend: f32, names: &mut Vec<HSTRING>| -> Result<IGraphicsEffectSource> {
                let fx = Effect::transform(&name, take(src, names)?, liquid::magnify(w, h, bend));
                lenses.push((name, bend));
                fx.cast()
            };
            let copy: IGraphicsEffectSource = if split {
                let spread = 0.35 * l.dispersion;
                let red = Effect::color_matrix(lens(format!("r{step}"), b * (1.0 + spread), &mut names)?, effect::ONLY_RED);
                let rest = Effect::color_matrix(lens(format!("b{step}"), b * (1.0 - spread), &mut names)?, effect::NOT_RED);
                Effect::composite(effect::PLUS, vec![red.cast()?, rest.cast()?]).cast()?
            } else {
                lens(format!("r{step}"), b, &mut names)?
            };
            let vivid = 0.4 * l.refraction * (step + 1) as f32 / liquid::STEPS as f32;
            let copy = if vivid > 0.01 { Effect::color_matrix(copy, liquid::vivid(vivid)).cast()? } else { copy };
            let shows = Effect::color_matrix_clamped(CompositionEffectSourceParameter::Create(h!("ring"))?.cast()?, liquid::step(step));
            layers.push(Effect::alpha_mask(copy, shows.cast()?).cast()?);
        }
        let seen = if layers.len() == 1 { layers.remove(0) } else { Effect::composite(effect::SOURCE_OVER, layers).cast()? };
        self.brush(self.finish(skins, seen, sat)?, &names, &lenses, src, Some(ring))
    }
    /// Frost, which scatters all of it, the bent edge too, and colour.
    fn finish(&self, skins: &Skins, seen: IGraphicsEffectSource, sat: Option<f32>) -> Result<windows::Graphics::Effects::IGraphicsEffect> {
        let blur = skins.liquid.blur(skins.scale);
        let frosted = if blur >= 0.5 { Effect::blur(seen, blur).cast()? } else { seen };
        let most = self.bright.get();
        let frosted = if most < 1.0 { Effect::hold_back(frosted, most).cast()? } else { frosted };
        Ok(Effect::saturation(frosted, sat.unwrap_or(1.0)))
    }
    /// A brush for an effect, with its sources put in.
    fn brush(
        &self,
        fx: windows::Graphics::Effects::IGraphicsEffect,
        names: &[HSTRING],
        lenses: &[(String, f32)],
        src: &Source,
        ring: Option<&CompositionNineGridBrush>,
    ) -> Result<CompositionEffectBrush> {
        let c = &self.gfx.compositor;
        // Each magnified copy is moved by the compositor as the glass changes shape.
        let matrices: Vec<HSTRING> = lenses.iter().map(|l| HSTRING::from(format!("{}.TransformMatrix", l.0))).collect();
        let factory = if matrices.is_empty() { c.CreateEffectFactory(&fx)? } else { c.CreateEffectFactoryWithProperties(&fx, &windows_collections::IIterable::<HSTRING>::from(matrices.clone()))? };
        if !matches!(factory.LoadStatus()?, CompositionEffectFactoryLoadStatus::Success | CompositionEffectFactoryLoadStatus::Pending) {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        let brush = factory.CreateBrush()?;
        match src {
            Source::Host(b) => brush.SetSourceParameter(h!("behind"), b)?,
            Source::Surface((sf, k)) => {
                for n in names {
                    brush.SetSourceParameter(n, &self.aligned(sf, *k)?)?;
                }
            }
        }
        if let Some(r) = ring {
            brush.SetSourceParameter(h!("ring"), r)?;
        }
        for ((_, bend), m) in lenses.iter().zip(&matrices) {
            brush.StartAnimation(m, &self.expr(&HSTRING::from(liquid::magnify_expr(*bend)))?)?;
        }
        Ok(brush)
    }
    /// A picture of the whole overlay, and how many overlay pixels go to one of its own.
    fn fit(&self, sf: ICompositionSurface) -> Option<(ICompositionSurface, (f32, f32))> {
        let size = sf.cast::<CompositionDrawingSurface>().ok()?.Size().ok()?;
        let o = self.rim.Size().ok()?;
        (size.Width > 0.0 && size.Height > 0.0).then_some((sf, (o.X / size.Width, o.Y / size.Height)))
    }
    /// A brush for a picture of the whole overlay, placed so that the glass shows its own part of it.
    fn aligned(&self, sf: &ICompositionSurface, k: (f32, f32)) -> Result<CompositionSurfaceBrush> {
        let b = self.gfx.compositor.CreateSurfaceBrushWithSurface(sf)?;
        b.SetStretch(CompositionStretch::None)?;
        b.SetHorizontalAlignmentRatio(0.0)?;
        b.SetVerticalAlignmentRatio(0.0)?;
        let m = format!("Matrix3x2({}, 0, 0, {}, g.w * g.ax - g.px, g.h * g.ay - g.py)", k.0, k.1);
        b.StartAnimation(h!("TransformMatrix"), &self.expr(&HSTRING::from(m))?)?;
        Ok(b)
    }

    /// The shadow for this corner.
    fn cast(&self, skins: &Skins, corner: u32) -> Result<()> {
        for (v, b) in self.shadow.iter().zip(skins.cast(corner)) {
            v.SetIsVisible(b.is_some())?;
            if let Some(b) = b {
                v.SetBrush(&b)?;
            }
        }
        Ok(())
    }
    /// Put on the edge pictures for the shape the glass is heading for.
    fn dress(&self) -> Result<()> {
        let Some(skins) = self.skins.borrow().clone() else { return Ok(()) };
        let key = skins.key(&self.target());
        if self.round.replace(key.0) != key.0 {
            self.cast(&skins, key.0)?;
        }
        if skins.liquid.off() {
            return Ok(());
        }
        if self.corner.replace(key) == key {
            return Ok(());
        }
        let Some(e) = skins.get(key) else { return Ok(()) };
        if skins.liquid.edged() {
            self.skin.SetBrush(&e.skin)?;
            self.skin.SetIsVisible(true)?;
        }
        for b in self.bent.borrow().iter() {
            b.SetSourceParameter(h!("ring"), &e.ring)?;
        }
        Ok(())
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        for (i, a) in self.values.borrow_mut().iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        self.dress()
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Comes out of `from`, in the way chosen with `set_pop`.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        // Let go by now: the finger coming up would stop what starts here.
        self.pressed.set(false);
        if time.is_zero() {
            return Ok(());
        }
        let r = &self.root;
        let at = |x: f32, y: f32| r.SetCenterPoint(Vector3 { X: x, Y: y, Z: 0.0 });
        let mine = self.target().rect;
        let low = from.1 > mine.cy();
        let edge = if low { mine.bottom() } else { mine.y };
        let little = self.little.get();
        let (way, calm) = pop(little);
        let brisk = 140.0 / time.as_millis().max(1) as f32;
        // A spring sets out from rest and lands without a jolt. The larger the glass, the slower it goes.
        let spring = |zeta: f32| Some(Spring::new(if little { 25.0 } else { 18.0 } * brisk, if calm { zeta.max(1.0) } else { zeta }));
        let of = |small: f32, large: f32| if little { small } else { large };
        let shown = time.mul_f32(of(1.1, 1.5));
        // Scale.Y alone, and Offset.Y, are moved by some of the ways; each starts from where it should be.
        put(r, h!("Scale.X"), 1.0)?;
        put(r, h!("Scale.Y"), 1.0)?;
        put(r, h!("Offset.Y"), self.lifted.get())?;
        soften(r, Some(0.0), 1.0, shown)?;
        match way {
            Pop::Spring => {
                at(from.0, from.1)?;
                fade(r, Some(0.0), 1.0, time.mul_f32(0.8), Duration::ZERO)?;
                scale(r, Some(0.4), 1.0, Some(Spring::new(24.0 * brisk, 0.66)), Duration::ZERO)
            }
            Pop::Zoom => {
                at(from.0, from.1)?;
                scale(r, Some(of(0.82, 0.74)), 1.0, spring(0.8), Duration::ZERO)
            }
            Pop::Fade => {
                at(mine.cx(), mine.cy())?;
                scale(r, Some(0.97), 1.0, spring(1.0), Duration::ZERO)
            }
            Pop::Slide => {
                at(from.0, from.1)?;
                // Rises from the side it came from: up from the bar at the bottom, down from it at the top.
                let far = (mine.h * 0.2).clamp(12.0, of(22.0, 72.0));
                let y = self.lifted.get();
                go(r, h!("Offset.Y"), Some(y + if low { far } else { -far }), y, spring(0.95), Duration::ZERO)
            }
            Pop::Lamp => {
                // Unfolds out of the edge nearest to what opened it: narrower and flat at first.
                at(from.0, edge)?;
                go(r, h!("Scale.X"), Some(of(0.86, 0.6)), 1.0, spring(1.0), Duration::ZERO)?;
                go(r, h!("Scale.Y"), Some(of(0.45, 0.25)), 1.0, spring(0.9), Duration::ZERO)
            }
            Pop::Jelly => {
                // Tall and thin, then low and wide, until it has calmed down. Who asks for jelly gets some, calm or not.
                at(mine.cx(), edge)?;
                let sway = |omega: f32, zeta: f32| Some(Spring::new(of(1.2, 1.0) * omega * brisk, if calm { zeta + 0.2 } else { zeta }));
                go(r, h!("Scale.X"), Some(of(0.92, 0.88)), 1.0, sway(20.0, 0.42), Duration::ZERO)?;
                go(r, h!("Scale.Y"), Some(of(0.8, 0.7)), 1.0, sway(16.0, 0.48), Duration::ZERO)
            }
            Pop::Curtain => {
                // Opens to both sides from its middle.
                at(mine.cx(), mine.cy())?;
                go(r, h!("Scale.X"), Some(of(0.6, 0.4)), 1.0, spring(1.0), Duration::ZERO)
            }
        }
    }
    /// A menu or a tip: it comes out the way chosen for those, and not as far.
    pub fn little(&self, on: bool) {
        self.little.set(on);
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        let r = &self.root;
        soften(r, None, 0.0, time)?;
        match pop(self.little.get()).0 {
            Pop::Spring => {
                fade(r, None, 0.0, time, Duration::ZERO)?;
                zoom(r, None, 0.88, time)
            }
            Pop::Zoom => zoom(r, None, 0.93, time),
            Pop::Fade => zoom(r, None, 0.985, time),
            Pop::Slide => {
                let y = self.lifted.get();
                let far = if self.little.get() { 10.0 } else { 24.0 };
                slide(r, y, y + if r.CenterPoint()?.Y > self.target().rect.cy() { far } else { -far }, time)
            }
            Pop::Lamp | Pop::Jelly => stretch_to(r, h!("Scale.Y"), 0.75, time),
            Pop::Curtain => stretch_to(r, h!("Scale.X"), 0.75, time),
        }
    }
    /// Another shape was put in its place at once: it only fades in.
    pub fn renew(&self, time: Duration) -> Result<()> {
        if self.visible() && !time.is_zero() {
            fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// How panels come out and go away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pop {
    /// Grows out of what opened it, a little past its size and back, as apps open on iOS.
    #[default]
    Zoom,
    /// Only fades in, barely growing: GNOME, Windows.
    Fade,
    /// Rises a little from the side of the bar: KDE's sliding popups, the flyouts of Windows 11.
    Slide,
    /// Unfolds from the edge, narrow and flat at first: the magic lamp of KDE and macOS.
    Lamp,
    /// Swings between tall and wide like jelly.
    Jelly,
    /// Opens to both sides from the middle.
    Curtain,
    /// Jumps out from small, past its size and back.
    Spring,
}
/// The way of panels, the way of menus and tips, and whether springs are not to swing.
static POPS: [std::sync::atomic::AtomicU8; 3] = [const { std::sync::atomic::AtomicU8::new(0) }; 3];
/// The way every panel comes out from now on, and every menu and tip. `calm`: without going past their size.
pub fn set_pop(panels: Pop, little: Pop, calm: bool) {
    for (to, v) in POPS.iter().zip([panels as u8, little as u8, calm as u8]) {
        to.store(v, std::sync::atomic::Ordering::Relaxed);
    }
}
fn pop(little: bool) -> (Pop, bool) {
    let [panels, small, calm] = [0, 1, 2].map(|i: usize| POPS[i].load(std::sync::atomic::Ordering::Relaxed));
    let way = match if little { small } else { panels } {
        1 => Pop::Fade,
        2 => Pop::Slide,
        3 => Pop::Lamp,
        4 => Pop::Jelly,
        5 => Pop::Curtain,
        6 => Pop::Spring,
        _ => Pop::Zoom,
    };
    (way, calm != 0)
}
/// Fade evenly, without the quick start of `fade`: a whole panel would seem to flash.
fn soften(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    let even = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.33, Y: 0.0 }, Vector2 { X: 0.4, Y: 1.0 })?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &even)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    v.StartAnimation(h!("Opacity"), &a)
}
/// Up or down, from `from` to `to`, settling softly.
fn slide(v: &impl Interface, from: f32, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, from)?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    v.StartAnimation(h!("Offset.Y"), &a)
}
fn stretch_to(v: &impl Interface, side: &HSTRING, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    v.StartAnimation(side, &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}
