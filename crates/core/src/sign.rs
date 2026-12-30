//! How the flowing signs of Start look: their colours, material, ground and light.
use crate::color::{rgb, Color};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Material {
    Gradient,
    Flat,
    #[default]
    #[serde(other)]
    Glass,
}
/// What the sign stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ground {
    Glass,
    Colour,
    #[default]
    #[serde(other)]
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SignLook {
    /// What each of the three signs turns into while Start is open.
    pub peak: u8,
    pub strait: u8,
    pub surf: u8,
    /// How the strait gets into its current: 0 evenly, 1 funnel, 2 depth, 3 drops.
    pub flow: u8,
    pub moves: bool,
    /// In points; 0 is as large as the icons of the apps.
    pub size: f32,
    pub material: Material,
    /// Takes the accent of the theme instead of `color`.
    pub follow: bool,
    /// A name from `NAMED`, or `#rrggbb`.
    pub color: String,
    /// How clear the glass is, 0..=0.6.
    pub clear: f32,
    pub shine: bool,
    pub ground: Ground,
    pub round: bool,
    pub glow: bool,
    /// It glows all the time, not only under the pointer and while Start is open.
    pub always: bool,
    pub power: f32,
    pub shadow: bool,
}
impl Default for SignLook {
    fn default() -> Self {
        SignLook {
            peak: 0,
            strait: 0,
            surf: 0,
            flow: 0,
            moves: true,
            size: 0.0,
            material: Material::Glass,
            follow: true,
            color: "violet".into(),
            clear: 0.15,
            shine: true,
            ground: Ground::None,
            round: false,
            glow: true,
            always: true,
            power: 0.75,
            shadow: false,
        }
    }
}
impl SignLook {
    pub const SIZE_MIN: f32 = 16.0;
    pub const SIZE_MAX: f32 = 32.0;
    pub const CLEAR_MAX: f32 = 0.6;
    pub const POWER_MIN: f32 = 0.1;
    /// Puts right what was written by hand.
    pub fn mend(&mut self) {
        let within = |v: f32, a: f32, b: f32, usual: f32| if v.is_finite() { v.clamp(a, b) } else { usual };
        (self.peak, self.strait, self.surf, self.flow) = (self.peak.min(3), if self.strait > 3 { 0 } else { self.strait }, self.surf.min(3), self.flow.min(3));
        self.size = if self.size > 0.0 { within(self.size, Self::SIZE_MIN, Self::SIZE_MAX, 0.0).round() } else { 0.0 };
        self.clear = within(self.clear, 0.0, Self::CLEAR_MAX, 0.15);
        self.power = within(self.power, Self::POWER_MIN, 1.0, 0.75);
        if tones(&self.color).is_none() {
            self.color = "violet".into();
        }
    }
}

/// The shades of one colour: on a dark bar, on a light one, and of glass (highlight, top, middle, foot, rim).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tones {
    pub dark: [Color; 3],
    pub light: [Color; 3],
    pub glass: [Color; 5],
}
type Hexes = ([u32; 3], [u32; 3], [u32; 5]);
/// Drawn by hand: several colours in one.
pub const NAMED: [(&str, Hexes); 6] = [
    ("white", ([0xffffff, 0xdcdde6, 0xa9abba], [0x4a4a57, 0x2a2a33, 0x121217], [0xffffff, 0x8b8e9f, 0x34363f, 0x1d1e25, 0xd5d9ee])),
    ("violet", ([0xe4d8ff, 0xb795ff, 0x7f4df0], [0xa283ff, 0x7443e0, 0x4a1fb0], [0xf6eeff, 0x8a5fd6, 0x38206a, 0x2a114f, 0xd58bff])),
    ("dusk", ([0xa690ff, 0xe08ad6, 0xffb795], [0x6b46e2, 0xbd3f9c, 0xe56b4c], [0xfff0fb, 0x7d5fe0, 0x6b2a78, 0x5a1c4c, 0xff9fb0])),
    ("ocean", ([0xa5edff, 0x56a0ff, 0x6f62ff], [0x16a3cc, 0x2566e4, 0x4934c6], [0xeefbff, 0x3f97d8, 0x173f8f, 0x1a1f66, 0x7fb0ff])),
    ("sunset", ([0xffdc93, 0xff8f62, 0xe25aa2], [0xee9026, 0xe05440, 0xa52d77], [0xfff6e6, 0xe08a45, 0x8c2f34, 0x5a1840, 0xff9a8a])),
    ("mint", ([0xd6ffe2, 0x66e3b5, 0x35adc0], [0x28b080, 0x0f8880, 0x0d5d84], [0xf0fff7, 0x3fb693, 0x125c5c, 0x0b3a4c, 0x86ffd9])),
];
/// The accents of the settings.
pub const ACCENTS: [&str; 8] = ["#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];

pub fn tones(name: &str) -> Option<Tones> {
    match NAMED.iter().find(|n| n.0 == name) {
        Some((_, (a, b, c))) => Some(Tones { dark: a.map(rgb), light: b.map(rgb), glass: c.map(rgb) }),
        None => Color::parse(name).map(shades),
    }
}

/// Lightness, chroma and hue as the eye sees them (OKLCH).
fn lch(c: Color) -> (f32, f32, f32) {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (f(c.r), f(c.g), f(c.b));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let (x, y) = (1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s);
    (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, x.hypot(y), y.atan2(x))
}
/// Back again, with as much colour as a screen can show.
fn from_lch(l: f32, mut c: f32, h: f32) -> Color {
    loop {
        let (a, b) = (c * h.cos(), c * h.sin());
        let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        let v = [4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z, -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z, -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z];
        if c < 0.004 || v.iter().all(|v| (-0.002..1.002).contains(v)) {
            let [r, g, b] = v.map(|v| {
                let v = v.clamp(0.0, 1.0);
                if v <= 0.003_130_8 {
                    12.92 * v
                } else {
                    1.055 * v.powf(1.0 / 2.4) - 0.055
                }
            });
            return Color { r, g, b, a: 1.0 };
        }
        c *= 0.96;
    }
}
/// All the shades from one colour. Deep yellow and orange go towards amber, or they would turn to mud.
pub fn shades(base: Color) -> Tones {
    let (light, chroma, hue) = lch(base);
    // Red has a hue on either side of nought.
    let warm = hue > 0.8 && hue < 1.75 && chroma > 0.03;
    let up = if warm { (light - 0.68).max(0.0) } else { 0.0 };
    let at = |l: f32, k: f32, turn: f32| from_lch(l, chroma * k, if warm { hue - (light - l).max(0.0) * (hue - 0.72) * 2.0 } else { hue } + turn);
    Tones {
        dark: [at(0.91, 0.45, 0.0), base, at(light - 0.15, 1.15, 0.0)],
        light: [at(0.69 + up * 0.7, 1.1, 0.0), at(0.56 + up * 0.75, 1.3, 0.0), at(0.42 + up * 0.8, 1.1, 0.0)],
        glass: [
            at(0.975, 0.15, 0.0),
            at(0.64 + up * 0.8, 1.0, 0.0),
            at(0.36 + up * 0.8, 0.8 + up * 2.0, 0.0),
            at(0.27 + up * 0.6, 0.6 + up * 2.0, 0.0),
            at(0.82 + up * 0.4, 0.9, if warm { 0.08 } else { 0.25 }),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_those_of_the_design() {
        // What the page the signs were chosen on makes of the same accents.
        for (hex, want) in [
            ("#a78bfa", ["#e2dcff", "#a78bfa", "#7c57d3", "#a282fc", "#7f50df", "#562da1", "#f7f5ff", "#9276e2", "#422a78", "#2a1950", "#d9b0ff"]),
            ("#facc15", ["#f4e0a6", "#facc15", "#d59300", "#efbb1d", "#d08e0f", "#ab6000", "#fdf7e4", "#e8ae0a", "#984e01", "#712600", "#f9db50"]),
            ("#4ade80", ["#b9f2c7", "#4ade80", "#07ab57", "#18b960", "#0c8b46", "#005e2b", "#eafcee", "#08a855", "#004b21", "#003111", "#26e5ac"]),
            ("#fb7185", ["#ffd5d8", "#fb7185", "#d03055", "#f86079", "#d60c4d", "#930030", "#fff4f4", "#df586e", "#730a28", "#4c0417", "#ffaba0"]),
        ] {
            let t = tones(hex).unwrap();
            for (c, w) in t.dark.iter().chain(&t.light).chain(&t.glass).zip(want) {
                let w = Color::parse(w).unwrap();
                assert!((c.r - w.r).abs().max((c.g - w.g).abs()).max((c.b - w.b).abs()) < 0.012, "{hex}: {} is not {}", c.hex(), w.hex());
            }
        }
    }
    #[test]
    fn every_colour_has_shades() {
        for name in NAMED.iter().map(|n| n.0).chain(ACCENTS).chain(["#000000", "#ffffff", "#808080", "#ff0000"]) {
            let t = tones(name).unwrap();
            assert!(t.dark.iter().chain(&t.light).chain(&t.glass).all(|c| [c.r, c.g, c.b].iter().all(|v| (0.0..=1.0).contains(v))), "{name}");
        }
        assert!(tones("no such").is_none());
    }
    #[test]
    fn what_is_written_by_hand_is_mended() {
        let mut l = SignLook { strait: 9, flow: 200, size: 400.0, clear: f32::NAN, power: -3.0, color: "mud".into(), ..Default::default() };
        l.mend();
        assert_eq!((l.strait, l.flow, l.size, l.clear, l.power, l.color.as_str()), (0, 3, 32.0, 0.15, 0.1, "violet"));
    }
}
