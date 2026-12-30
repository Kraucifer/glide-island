//! The sign of the program: the one Start wears, in the same material and colour.
use crate::state::State;
use crate::ui::{Drawn, Sprite, Ui};
use smooth_compose::{play, Painter};
use smooth_core::sign::{Ground, SignLook};
use smooth_core::Rect;
use smooth_motion::Motion;
use std::time::Duration;
use windows::core::{h, Result};
use windows::UI::Composition::Visual;

pub const NAME: &str = smooth_core::APP;

/// How much larger than its box a sign is drawn on the bar: the icon of an app keeps a margin of its own, a sign
/// fills the square less, so at the same size it looked smaller.
pub const GROW: f32 = 1.12;

pub fn draw(st: &State, p: &Painter, r: Rect) {
    // On no ground: it stands on the page.
    let look = SignLook { ground: Ground::None, shadow: false, ..st.cfg.bar.start_look.clone() };
    let c = crate::sign::Paints::with(&look, st.pal.accent, st.pal.dark);
    crate::sign::draw(p, &c, &crate::sign::still(st.cfg.bar.start_sign, &look, false), r.center(r.w / GROW, r.h / GROW), false);
}

pub fn reveal(ui: &mut Ui, r: Rect) {
    // With another sign, look, accent or theme it is another picture.
    let (b, c) = (&ui.st.cfg.bar, ui.st.pal.accent);
    let key = format!("logo:{:?}:{}:{:.3},{:.3},{:.3}{:?}", b.start_sign, ui.st.pal.dark, c.r, c.g, c.b, b.start_look);
    ui.out.sprites.push(Sprite { key, r, draw: Drawn::Logo, magnify: false });
}

/// It comes out on a new page. Windows runs the track once, without a redraw timer.
pub fn enter(v: &Visual, motion: Motion) -> Result<()> {
    let time = motion.lasting(1120.0);
    if time.is_zero() {
        return Ok(());
    }
    play::through(v, h!("Opacity"), &[(0.0, 0.0), (0.4, 1.0)], time, Duration::ZERO)
}
