//! The Start button as an island over three ripples, in clear glass or in shades of one colour.
//! Nothing here moves by itself: the picture is drawn once and the compositor only shows it.
use crate::logo::Part;
use crate::state::State;
use smooth_compose::{Bitmap, Painter};
use smooth_core::color::Color;
use smooth_core::config::StartIcon;
use smooth_core::{rect, Rect};
use std::cell::OnceCell;
use std::rc::Rc;

/// The island on a square of 160: left, top, width, height. The glass pictures are drawn on the same square.
const ISLAND: (f32, f32, f32, f32) = (18.0, 21.0, 124.0, 52.0);
/// The ripples under it, and how strong each is.
const RIPPLES: [(f32, f32, f32, f32, f32); 3] = [(26.0, 89.0, 108.0, 12.0, 0.9), (42.0, 111.0, 76.0, 10.0, 0.6), (58.0, 130.0, 44.0, 8.0, 0.35)];

/// The glass, drawn ahead of time for a dark and a light bar: its highlights need filters a bar should not run.
/// Kept with the shell, so the bitmaps are released before graphics shutdown.
#[derive(Default)]
pub struct Glass([OnceCell<Option<Rc<Bitmap>>>; 2]);

impl Glass {
    fn draw(&self, p: &Painter, r: Rect, dark: bool) {
        let image = self.0[dark as usize].get_or_init(|| {
            let png: &[u8] = if dark { include_bytes!("../res/start-glass-dark.png") } else { include_bytes!("../res/start-glass-light.png") };
            smooth_platform::image::decode(png, 0).ok().map(|p| Bitmap::new(p.w, p.h, p.bgra))
        });
        if let Some(image) = image {
            p.image_fit(image, r, 1.0);
        }
    }
}

/// How much larger than its box the island is drawn: an app icon keeps a margin of its own, the island
/// fills the square less (its shadow and the ripples' ends reach out), so at the same size it looked smaller.
const GROW: f32 = 1.12;

/// The Start button drawn as `icon`: the one that is set, or another for a preview.
pub fn draw(st: &State, icon: StartIcon, p: &Painter, r: Rect) {
    let dark = st.pal.dark;
    let r = r.center(r.w * GROW, r.h * GROW);
    match icon {
        StartIcon::Glass => st.start_glass.draw(p, r, dark),
        StartIcon::Theme => tones(p, r, st.pal.accent, dark),
        StartIcon::Neutral => tones(p, r, st.pal.text, dark),
    }
}

/// Tells one look of the button from another, so that the bar draws it afresh when the choice, the theme or the accent changes.
pub fn key(st: &State) -> String {
    let icon = st.cfg.bar.start_icon;
    let c = match icon {
        StartIcon::Theme => st.pal.accent,
        StartIcon::Neutral => st.pal.text,
        _ => Color::BLACK,
    };
    format!("{icon:?}:{}:{:.3},{:.3},{:.3}", st.pal.dark, c.r, c.g, c.b)
}

/// Lighter at the top of the island and deeper at its foot; the ripples run from deep to light.
/// Mixed toward white and black as on the design board, so both look the same.
fn tones(p: &Painter, r: Rect, base: Color, dark: bool) {
    piece(p, r, base, dark, Part::Island);
    piece(p, r, base, dark, Part::Ripples);
}

/// The island alone, or the ripples alone.
pub fn piece(p: &Painter, r: Rect, base: Color, dark: bool, part: Part) {
    let (up, down) = if dark { (0.4, 0.14) } else { (0.16, 0.3) };
    let (hi, lo) = (base.mix(Color::WHITE, up), base.mix(Color::BLACK, down));
    let k = r.w.min(r.h) / 160.0;
    let (x0, y0) = (r.cx() - 80.0 * k, r.cy() - 80.0 * k);
    // On whole pixels, so that the thin ripples stay sharp on the bar.
    let s = p.scale.max(0.5);
    let snap = |v: f32| (v * s).round() / s;
    let at = |(x, y, w, h): (f32, f32, f32, f32)| {
        let (l, t) = (snap(x0 + x * k), snap(y0 + y * k));
        rect(l, t, snap(x0 + (x + w) * k) - l, (snap(y0 + (y + h) * k) - t).max(1.0 / s))
    };
    if part == Part::Island {
        let isle = at(ISLAND);
        p.fill_gradient(isle, isle.h / 2.0, &[(0.0, hi), (1.0, lo)], false);
        return;
    }
    for (x, y, w, h, a) in RIPPLES {
        let q = at((x, y, w, h));
        p.fill_gradient(q, q.h / 2.0, &[(0.0, lo.alpha(a)), (1.0, hi.alpha(a))], true);
    }
}
