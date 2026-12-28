//! The sign of the program: the island over its ripples, the same one Start wears, in the accent colour.
//! Two pieces make the still sign and its short entrance on a new page.
use crate::mark;
use crate::state::State;
use crate::ui::{Drawn, Sprite, Ui};
use smooth_compose::{play, Painter};
use smooth_core::Rect;
use smooth_motion::Motion;
use std::time::Duration;
use windows::core::{h, Result};
use windows::UI::Composition::Visual;

pub const NAME: &str = smooth_core::APP;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Ripples,
    Island,
}

const PARTS: [Part; 2] = [Part::Ripples, Part::Island];

pub fn draw(st: &State, p: &Painter, r: Rect) {
    for part in PARTS {
        draw_part(st, part, p, r);
    }
}

pub fn draw_part(st: &State, part: Part, p: &Painter, r: Rect) {
    mark::piece(p, r, st.pal.accent, st.pal.dark, part);
}

pub fn reveal(ui: &mut Ui, r: Rect) {
    for part in PARTS {
        let name = match part {
            Part::Ripples => "ripples",
            Part::Island => "island",
        };
        // With another accent or theme it is another picture.
        let c = ui.st.pal.accent;
        let key = format!("logo:{name}:{}:{:.3},{:.3},{:.3}", ui.st.pal.dark, c.r, c.g, c.b);
        ui.out.sprites.push(Sprite { key, r, draw: Drawn::Logo(part), magnify: false });
    }
}

impl Part {
    /// The island comes down on the water and the ripples answer. Windows runs the tracks once, without a redraw timer.
    pub fn enter(self, v: &Visual, side: f32, motion: Motion) -> Result<()> {
        let time = motion.lasting(1120.0);
        if time.is_zero() {
            return Ok(());
        }
        let track = |name, keys: &[(f32, f32)]| play::through(v, name, keys, time, Duration::ZERO);
        match self {
            Part::Island => {
                track(h!("Opacity"), &[(0.0, 0.0), (0.22, 1.0)])?;
                track(h!("Offset.Y"), &[(0.0, -side * 0.22), (0.4, side * 0.05), (0.68, -side * 0.015), (0.9, 0.0)])
            }
            Part::Ripples => {
                track(h!("Opacity"), &[(0.0, 0.0), (0.26, 0.0), (0.52, 1.0)])?;
                track(h!("Scale.X"), &[(0.0, 0.4), (0.26, 0.4), (0.62, 1.08), (0.9, 1.0)])
            }
        }
    }
}
