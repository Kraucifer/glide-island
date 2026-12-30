//! A movement drawn beforehand, frame by frame in one row, of which only one frame is seen. The compositor moves
//! the row along, so nothing is painted while it plays and nothing runs while it stands.
use crate::glass::span;
use crate::{Gfx, Layer, Painter};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The longest side of a surface.
const LONGEST: u32 = 16384;

pub struct Reel {
    pub visual: ContainerVisual,
    row: Layer,
    /// Which frame is seen.
    at: CompositionPropertySet,
    frames: u32,
    side: u32,
}
impl Reel {
    /// How many frames of `side` pixels a row can have, if `want` were best.
    pub fn fits(want: u32, side: u32) -> u32 {
        want.clamp(1, (LONGEST / side.max(1)).max(1))
    }
    /// `side` is that of a frame, in whole pixels; all of them are painted at once, one after another.
    pub fn new(gfx: &Rc<Gfx>, frames: u32, side: u32, scale: f32, draw: impl FnOnce(&mut Painter)) -> Result<Reel> {
        let c = &gfx.compositor;
        let (visual, row, at) = (c.CreateContainerVisual()?, gfx.layer()?, c.CreatePropertySet()?);
        // A little less than whole pixels, so that rounding up adds none.
        let long = |n: u32| (n as f32 - 0.01) / scale;
        row.paint(long(side * frames), long(side), scale, draw)?;
        visual.SetSize(Vector2 { X: side as f32, Y: side as f32 })?;
        visual.SetClip(&c.CreateInsetClip()?)?;
        visual.Children()?.InsertAtTop(&row.visual)?;
        at.InsertScalar(h!("n"), 0.0)?;
        if frames > 1 {
            let e = c.CreateExpressionAnimationWithExpression(h!("-Floor(p.n + 0.5) * side"))?;
            e.SetReferenceParameter(h!("p"), &at)?;
            e.SetScalarParameter(h!("side"), side as f32)?;
            row.visual.StartAnimation(h!("Offset.X"), &e)?;
        }
        Ok(Reel { visual, row, at, frames, side })
    }
    /// Of the whole row, in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.side * self.frames, self.side)
    }
    /// Lies under another by as much as its margin.
    pub fn place(&self, x: f32, y: f32) -> Result<()> {
        self.visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })
    }
    pub fn stale(&self) -> bool {
        self.row.stale()
    }
    /// Go evenly from one moment to another, both in 0..=1 of the whole.
    pub fn play(&self, from: f32, to: f32, time: Duration, after: Duration) -> Result<()> {
        if self.frames < 2 {
            return Ok(());
        }
        let (last, c) = ((self.frames - 1) as f32, self.at.Compositor()?);
        let a = c.CreateScalarKeyFrameAnimation()?;
        let even = c.CreateLinearEasingFunction()?;
        a.InsertKeyFrame(0.0, from * last)?;
        a.InsertKeyFrameWithEasingFunction(1.0, to * last, &even)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        if !after.is_zero() {
            a.SetDelayTime(span(after))?;
            a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        }
        self.at.StartAnimation(h!("n"), &a)
    }
}
