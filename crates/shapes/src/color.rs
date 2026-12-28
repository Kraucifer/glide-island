//! Colours: the accent taken from the wallpaper and the palettes built from it.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: ((hex >> 16) & 255) as f32 / 255.0, g: ((hex >> 8) & 255) as f32 / 255.0, b: (hex & 255) as f32 / 255.0, a: 1.0 }
}

impl Color {
    pub const WHITE: Color = rgb(0xffffff);
    pub const BLACK: Color = rgb(0);
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
    pub fn luminance(self) -> f32 {
        let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn hsl(self) -> (f32, f32, f32) {
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        let (l, d) = ((mx + mn) / 2.0, mx - mn);
        if d < 1e-5 {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let h = if mx == self.r {
            ((self.g - self.b) / d).rem_euclid(6.0)
        } else if mx == self.g {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };
        (h * 60.0, s.min(1.0), l)
    }
    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r, g, b) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        Color { r: r + m, g: g + m, b: b + m, a: 1.0 }
    }
    pub fn hex(self) -> String {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", q(self.r), q(self.g), q(self.b))
    }
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.trim().trim_start_matches('#');
        (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(rgb)
    }
}

/// The hue covering the most of an image, weighted towards colours that read as colours.
/// `None` for a grey image.
pub fn accent(rgba: &[u8]) -> Option<Color> {
    let mut w = [0f32; 36];
    let mut sum = [(0f32, 0f32, 0f32); 36];
    let mut n = 0f32;
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
        let c = Color { r: p[0] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[2] as f32 / 255.0, a: 1.0 };
        let (h, s, l) = c.hsl();
        n += 1.0;
        let k = s * (1.0 - (2.0 * l - 1.0).abs()).powf(0.7);
        if k < 0.06 {
            continue;
        }
        let i = (h / 10.0) as usize % 36;
        w[i] += k;
        sum[i].0 += c.r * k;
        sum[i].1 += c.g * k;
        sum[i].2 += c.b * k;
    }
    let smooth = |i: usize| w[i] + 0.6 * (w[(i + 1) % 36] + w[(i + 35) % 36]);
    let i = (0..36).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b)))?;
    if w[i] < n * 0.004 || w[i] == 0.0 {
        return None;
    }
    let c = Color { r: sum[i].0 / w[i], g: sum[i].1 / w[i], b: sum[i].2 / w[i], a: 1.0 };
    Some(vivid(c))
}

/// Same hue, in the range where it works as an accent on dark and light glass.
pub fn vivid(c: Color) -> Color {
    let (h, s, l) = c.hsl();
    readable(Color::from_hsl(h, s.clamp(0.55, 0.85), l.clamp(0.58, 0.68)))
}
/// Same colour, only lighter where it would be lost on dark glass. A grey one stays grey.
pub fn readable(mut out: Color) -> Color {
    // Blues and violets look darker than their lightness says.
    for _ in 0..8 {
        if out.contrast(rgb(0x131318)) >= 5.0 {
            break;
        }
        out = out.mix(Color::WHITE, 0.08);
    }
    out
}

/// The same hue and saturation, only as deep as white letters need to read well on it (4.5:1): for buttons that
/// always say what they do in white, whatever the accent is.
pub fn under_white(c: Color) -> Color {
    let (h, s, mut l) = c.hsl();
    let mut out = c;
    while Color::WHITE.contrast(out) < 4.5 && l > 0.0 {
        l = (l - 0.01).max(0.0);
        out = Color::from_hsl(h, s, l);
    }
    out.alpha(c.a)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub card: Color,
    /// Buttons and the empty part of sliders, rings and switches.
    pub track: Color,
    /// What fields and pickers sit in, and what lies on top there: the chosen item.
    pub well: Color,
    pub raised: Color,
    /// Under the pointer.
    pub glow: Color,
    pub line: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// Glass tint, top and bottom.
    pub tint: (Color, Color),
    /// How bright the glass lets white behind it be; 1: as it is.
    pub bright: f32,
    /// The opaque fallback when Windows' transparency effects are off.
    pub solid: Color,
    pub rim: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
}

impl Palette {
    pub fn new(dark: bool, accent: Color, strength: f32) -> Self {
        let (h, _, _) = accent.hsl();
        let strength = strength.clamp(0.3, 0.95);
        let on_accent = if accent.contrast(rgb(0x101014)) >= accent.contrast(Color::WHITE) { rgb(0x101014) } else { Color::WHITE };
        if dark {
            let base = Color::from_hsl(h, 0.16, 0.075);
            let deep = Color::from_hsl(h, 0.20, 0.055);
            Self {
                dark,
                text: rgb(0xf6f6f8),
                dim: Color::WHITE.alpha(0.66),
                faint: Color::WHITE.alpha(0.42),
                card: Color::WHITE.alpha(0.065),
                track: Color::WHITE.alpha(0.12),
                well: Color::WHITE.alpha(0.065),
                raised: Color::WHITE.alpha(0.17),
                glow: Color::WHITE.alpha(0.065),
                line: Color::WHITE.alpha(0.09),
                accent,
                on_accent,
                tint: (base.alpha(strength), deep.alpha((strength + 0.08).min(0.97))),
                bright: 1.0,
                solid: Color::from_hsl(h, 0.10, 0.09),
                rim: Color::WHITE.alpha(0.16),
                good: rgb(0x4ade80),
                warn: rgb(0xfbbf24),
                bad: rgb(0xf87171),
            }
        } else {
            // White glass needs more body than black, or a dark wallpaper makes it look dirty.
            let strength = 1.0 - (1.0 - strength) * 0.62;
            let base = Color::from_hsl(h, 0.30, 0.97);
            let mut accent = accent;
            while accent.contrast(Color::WHITE) < 4.5 {
                accent = accent.mix(Color::BLACK, 0.06);
            }
            Self {
                dark,
                text: rgb(0x16161a),
                dim: Color::BLACK.alpha(0.62),
                faint: Color::BLACK.alpha(0.44),
                card: Color::WHITE.alpha(0.46),
                track: Color::BLACK.alpha(0.08),
                well: Color::BLACK.alpha(0.055),
                raised: Color::WHITE.alpha(0.88),
                glow: Color::BLACK.alpha(0.045),
                line: Color::BLACK.alpha(0.08),
                accent,
                on_accent: Color::WHITE,
                tint: (base.alpha(strength), base.mix(Color::from_hsl(h, 0.35, 0.9), 0.6).alpha((strength + 0.06).min(0.97))),
                bright: 1.0,
                solid: Color::from_hsl(h, 0.16, 0.95),
                rim: Color::WHITE.alpha(0.7),
                good: rgb(0x16a34a),
                warn: rgb(0xb45309),
                bad: rgb(0xdc2626),
            }
        }
    }
    /// The same palette with dark glass that holds back what is bright behind it, as far as the dim text on a card
    /// needs to be read (4.5:1). The thinner the tint, the more; glass with enough body stays as it is.
    pub fn sheltered(self) -> Self {
        if !self.dark {
            return self;
        }
        let over = |c: Color, on: Color| on.mix(c.alpha(1.0), c.a);
        let reads = |v: f32| {
            let grey = Color { r: v, g: v, b: v, a: 1.0 };
            [self.tint.0, self.tint.1].into_iter().all(|t| {
                let card = over(self.card, over(t, grey));
                over(self.dim, card).contrast(card) >= 4.5
            })
        };
        let bright = (20..=100).rev().map(|v| v as f32 / 100.0).find(|v| reads(*v)).unwrap_or(0.2);
        Self { bright, ..self }
    }
    /// The same palette with its glass coloured `c` by `amount` (0–1), as Windows paints its taskbar in the accent:
    /// dark enough under white text, light enough under black. A grey colour paints grey.
    pub fn painted(self, c: Color, amount: f32) -> Self {
        let t = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
        if t == 0.0 {
            return self;
        }
        let (h, s, _) = c.hsl();
        let s = s.min(0.8);
        let (top, bottom, solid) = if self.dark {
            (Color::from_hsl(h, s, 0.2), Color::from_hsl(h, s, 0.14), Color::from_hsl(h, s * 0.8, 0.16))
        } else {
            (Color::from_hsl(h, s, 0.87), Color::from_hsl(h, s, 0.8), Color::from_hsl(h, s * 0.8, 0.88))
        };
        // A little more body too, or a bright wallpaper washes the colour out.
        let mix = |was: Color, to: Color| was.alpha(1.0).mix(to, t).alpha(was.a + (0.97 - was.a).max(0.0) * t * 0.3);
        Self { tint: (mix(self.tint.0, top), mix(self.tint.1, bottom)), solid: self.solid.mix(solid, t), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hsl_round_trip() {
        for c in [0x336699, 0xffcc00, 0x10ff80, 0x7f7f7f, 0xd76689] {
            let (h, s, l) = rgb(c).hsl();
            assert_eq!(Color::from_hsl(h, s, l).hex(), rgb(c).hex());
        }
    }
    #[test]
    fn a_dull_colour_becomes_readable_and_keeps_its_hue() {
        let c = readable(rgb(0x7b797d));
        assert!(c.contrast(rgb(0x131318)) >= 5.0);
        assert!(c.hsl().1 < 0.1, "grey stays grey");
        assert_eq!(readable(Color::WHITE), Color::WHITE);
    }
    #[test]
    fn accent_follows_the_image() {
        let img = |hex: u32, n: usize| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255].repeat(n);
        let mut px = img(0x808080, 600);
        px.extend(img(0xd05070, 300));
        px.extend(img(0x3060c0, 100));
        let (h, ..) = accent(&px).unwrap().hsl();
        assert!(!(20.0..=330.0).contains(&h), "{h}");
        assert_eq!(accent(&img(0x404040, 100)), None);
        assert_eq!(accent(&[]), None);
    }
    #[test]
    fn white_letters_read_on_every_accent() {
        for h in (0..360).step_by(10) {
            for (s, l) in [(0.9, 0.62), (0.6, 0.75), (0.3, 0.5), (0.0, 0.8)] {
                let c = vivid(Color::from_hsl(h as f32, s, l));
                let deep = under_white(c);
                assert!(Color::WHITE.contrast(deep) >= 4.5, "{h} {s} {l}");
                if c.hsl().1 > 0.2 {
                    let d = (deep.hsl().0 - c.hsl().0).abs();
                    assert!(d.min(360.0 - d) < 4.0, "the hue stays: {h}");
                }
            }
        }
        // Deep enough already: left as it is.
        assert_eq!(under_white(rgb(0x4c1d95)), rgb(0x4c1d95));
    }
    #[test]
    fn painted_glass_takes_the_colour_and_keeps_the_text_readable() {
        for h in (0..360).step_by(20) {
            let c = Color::from_hsl(h as f32, 0.9, 0.55);
            for dark in [true, false] {
                let p = Palette::new(dark, vivid(c), 0.62);
                assert_eq!(p.painted(c, 0.0), p);
                assert_eq!(p.painted(c, f32::NAN), p);
                let full = p.painted(c, 1.0);
                for g in [full.tint.0, full.tint.1, full.solid] {
                    let (gh, gs, _) = g.hsl();
                    assert!(gs > 0.3, "{h} {dark}: {gs}");
                    assert!((gh - h as f32).abs().min(360.0 - (gh - h as f32).abs()) < 3.0, "{h} {dark}: {gh}");
                    assert!(full.text.contrast(g.alpha(1.0)) >= 6.5, "{h} {dark}");
                }
                assert!(full.tint.0.a >= p.tint.0.a && full.tint.0.a <= 0.97);
                let half = p.painted(c, 0.5);
                assert!(half.tint.0.hsl().1 < full.tint.0.hsl().1);
            }
        }
        let grey = Palette::new(true, vivid(rgb(0x7aa2f7)), 0.62).painted(rgb(0x808080), 1.0);
        assert!(grey.tint.0.hsl().1 < 0.05);
    }
    #[test]
    fn thin_glass_holds_back_white_and_thick_glass_need_not() {
        let at = |s: f32| Palette::new(true, rgb(0xa78bfa), s).sheltered().bright;
        assert!(at(0.3) < at(0.5) && at(0.5) < at(0.7), "{} {} {}", at(0.3), at(0.5), at(0.7));
        assert!((0.25..0.5).contains(&at(0.3)));
        assert_eq!(at(0.95), 1.0);
        assert_eq!(Palette::new(false, rgb(0xa78bfa), 0.3).sheltered().bright, 1.0);
    }
    #[test]
    fn text_is_readable_on_every_accent() {
        for h in (0..360).step_by(15) {
            for dark in [true, false] {
                let p = Palette::new(dark, vivid(Color::from_hsl(h as f32, 0.9, 0.4)), 0.7);
                assert!(p.text.contrast(p.solid) > 7.0);
                assert!(p.on_accent.contrast(p.accent) > 3.0, "hue {h} dark {dark}: {}", p.on_accent.contrast(p.accent));
            }
        }
    }
}
