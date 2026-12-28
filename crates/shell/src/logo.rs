//! The same three pieces make the still icon and the short entrance in the shell.
use crate::ui::{Drawn, Sprite, Ui};
use smooth_compose::{play, Bitmap, Painter};
use smooth_core::Rect;
use smooth_motion::Motion;
use std::cell::OnceCell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::{h, Result};
use windows::UI::Composition::Visual;

pub const NAME: &str = smooth_core::APP;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Crest,
    Wave,
    Island,
}

const PARTS: [Part; 3] = [Part::Crest, Part::Wave, Part::Island];

/// Keep the Direct2D bitmaps with the shell, so they are released before graphics shutdown.
#[derive(Default)]
pub struct Logo([OnceCell<Option<Rc<Bitmap>>>; 3]);

impl Logo {
    pub fn draw(&self, p: &Painter, r: Rect) {
        for part in PARTS {
            self.draw_part(part, p, r);
        }
    }

    pub fn draw_part(&self, part: Part, p: &Painter, r: Rect) {
        // All three pieces share a canvas, including the pivot and transparent margins.
        let image = self.0[part as usize].get_or_init(|| {
            let png: &[u8] = match part {
                Part::Crest => include_bytes!("../res/glide-crest.png"),
                Part::Wave => include_bytes!("../res/glide-wave.png"),
                Part::Island => include_bytes!("../res/glide-island.png"),
            };
            smooth_platform::image::decode(png, 0).ok().map(|p| Bitmap::new(p.w, p.h, p.bgra))
        });
        if let Some(image) = image {
            p.image_fit(image, r, 1.0);
        }
    }
}

pub fn reveal(ui: &mut Ui, r: Rect) {
    for part in PARTS {
        let key = match part {
            Part::Crest => "logo:crest",
            Part::Wave => "logo:wave",
            Part::Island => "logo:island",
        };
        ui.out.sprites.push(Sprite { key: key.into(), r, draw: Drawn::Logo(part), magnify: false });
    }
}

impl Part {
    /// Let the wave lift the island. Windows runs the tracks once, without a redraw timer.
    pub fn enter(self, v: &Visual, side: f32, motion: Motion) -> Result<()> {
        let time = motion.lasting(1120.0);
        if time.is_zero() {
            return Ok(());
        }
        let track = |name, keys: &[(f32, f32)]| play::through(v, name, keys, time, Duration::ZERO);
        match self {
            Part::Wave => {
                track(h!("Opacity"), &[(0.0, 0.0), (0.26, 1.0)])?;
                track(h!("Offset.Y"), &[(0.0, side * 0.19), (0.43, -side * 0.025), (0.72, 0.0)])?;
                track(h!("RotationAngleInDegrees"), &[(0.0, 31.0), (0.48, -4.0), (0.82, 0.0)])
            }
            Part::Crest => {
                track(h!("Opacity"), &[(0.0, 0.0), (0.09, 0.0), (0.36, 1.0)])?;
                track(h!("RotationAngleInDegrees"), &[(0.0, -50.0), (0.09, -50.0), (0.58, 3.0), (0.85, 0.0)])
            }
            Part::Island => {
                track(h!("Opacity"), &[(0.0, 0.0), (0.32, 0.0), (0.55, 1.0)])?;
                track(h!("Scale.X"), &[(0.0, 0.35), (0.32, 0.35), (0.71, 1.04), (0.94, 1.0)])?;
                track(h!("Offset.X"), &[(0.0, -side * 0.14), (0.32, -side * 0.14), (0.71, side * 0.015), (0.94, 0.0)])?;
                track(h!("Offset.Y"), &[(0.0, 0.0), (0.52, 0.0), (0.72, -side * 0.022), (1.0, 0.0)])
            }
        }
    }
}
