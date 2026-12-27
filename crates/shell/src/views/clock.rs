//! The time on the bar, opened: a round clock face in the manner of a Mac, and the date below it.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::date::Date;
use smooth_core::i18n::{capital, long_date, tr};
use smooth_core::rect;

const FACE: f32 = 200.0;
fn pad() -> f32 {
    super::air(16.0)
}
pub fn size() -> (f32, f32) {
    (FACE + pad() * 2.0, pad() + FACE + 14.0 + 20.0 + 18.0 + pad())
}

/// Where a hand points, clockwise from twelve, in turns.
pub fn hands(local: i64) -> (f32, f32, f32) {
    let s = local.rem_euclid(86400) as f32;
    let sec = (s % 60.0) / 60.0;
    let min = (s % 3600.0) / 3600.0;
    let hour = (s % 43200.0) / 43200.0;
    (hour, min, sec)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let now = smooth_platform::util::local_now();
    let a = ui.p.area();
    let (cx, cy) = (a.cx(), pad() + FACE / 2.0);
    let ink = rgb(0x111114);
    ui.p.circle(cx, cy, FACE / 2.0 - 2.0, Color::WHITE);
    let at = |turn: f32, r: f32| {
        let (s, k) = (turn * std::f32::consts::TAU).sin_cos();
        (cx + r * s, cy - r * k)
    };
    for i in 0..60 {
        let t = i as f32 / 60.0;
        let hour = i % 5 == 0;
        let (from, to) = (at(t, 93.0), at(t, if hour { 86.0 } else { 88.0 }));
        ui.p.line(from, to, if hour { 2.0 } else { 1.2 }, if hour { rgb(0x8e929c) } else { rgb(0xb9bcc4) });
    }
    for n in 1..=12 {
        let (x, y) = at(n as f32 / 12.0, 74.0);
        ui.center(&n.to_string(), rect(x - 16.0, y - 12.0, 32.0, 24.0), 19.0, 600, ink);
    }
    let (h, m, s) = hands(now);
    let hand = |turn: f32, back: f32, reach: f32, width: f32, col: Color| ui.p.line(at(turn, -back), at(turn, reach), width, col);
    hand(h, 4.0, 48.0, 6.5, ink);
    hand(m, 6.0, 74.0, 4.5, ink);
    let orange = rgb(0xff9500);
    hand(s, 22.0, 82.0, 1.8, orange);
    ui.p.circle(cx, cy, 5.0, orange);
    ui.p.circle(cx, cy, 2.0, Color::WHITE);

    let day = Date::of(now);
    let mut b = rect(a.x + pad(), pad() + FACE + 14.0, a.w - pad() * 2.0, 20.0);
    ui.center(&capital(&long_date(day)), b, 14.0, 600, c.text);
    b.y += 20.0;
    let minute = now.rem_euclid(86400) / 60;
    let secs = if st.h24() { format!("{}:{:02}", st.clock(minute), now.rem_euclid(60)) } else { st.clock(minute) };
    ui.center(&secs, rect(b.x, b.y, b.w, 18.0), 12.5, 400, c.dim);
    ui.spot(rect(cx - FACE / 2.0, cy - FACE / 2.0, FACE, FACE), tr("Date and time settings"), FACE / 2.0, Act::Url("ms-settings:dateandtime".into()));
}

#[cfg(test)]
mod tests {
    #[test]
    fn hands_point_where_they_should() {
        let (h, m, s) = super::hands(3 * 3600 + 30 * 60 + 15);
        assert!((h - (3.0 + 30.25 / 60.0) / 12.0).abs() < 1e-4 && (m - (30.25 / 60.0)).abs() < 1e-4 && (s - 0.25).abs() < 1e-4);
        assert_eq!(super::hands(86400 + 60).2, 0.0);
    }
}
