//! Flags of the countries keyboard layouts belong to. Windows has no colour flags in its emoji font, so each is
//! painted here from a few shapes, once, as a small picture; at the size of the bar the details would not show anyway.
use smooth_compose::{Bitmap, Painter};
use smooth_core::color::Palette;
use smooth_core::Rect;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::rc::Rc;

/// Width to height of every flag, whatever its real shape, so that they line up.
pub const RATIO: f32 = 10.0 / 7.0;
const W: u32 = 60;
const H: u32 = 42;
/// Samples along each side of a pixel, for smooth edges.
const SS: u32 = 4;
const WHITE: u32 = 0xFFFFFF;

thread_local! {
    static MADE: RefCell<HashMap<String, Option<Rc<Bitmap>>>> = RefCell::new(HashMap::new());
}

/// Before the program ends. Each picture holds on to the painting device it is on, and that cannot be taken apart any
/// more once Windows is closing the process: it would end in a crash, and the guard would start it again.
pub fn forget() {
    MADE.take();
}

/// Whether there is a flag for this country (two capital letters).
#[cfg(test)]
fn known(country: &str) -> bool {
    colour(country, 0.5, 0.5).is_some()
}

fn picture(country: &str) -> Option<Rc<Bitmap>> {
    MADE.with_borrow_mut(|m| m.entry(country.to_string()).or_insert_with(|| paint(country)).clone())
}

/// The flag inside `r`, with rounded corners and a hairline that keeps a white one apart from light glass; a plain
/// tile with a globe for a country without one.
pub fn draw(p: &Painter, c: &Palette, country: &str, r: Rect) {
    let radius = (r.h * 0.22).round().max(2.0);
    match picture(country) {
        Some(b) => {
            p.image(&b, r, radius, 1.0);
            p.stroke(r, radius, 1.0, c.text.alpha(0.14));
        }
        None => {
            p.fill(r, radius, c.track);
            p.icon(crate::ui::g::GLOBE, r, r.h * 0.72, c.dim);
        }
    }
}

fn paint(cc: &str) -> Option<Rc<Bitmap>> {
    colour(cc, 0.5, 0.5)?;
    let mut px = Vec::with_capacity((W * H * 4) as usize);
    let n = (SS * SS) as f32;
    for y in 0..H {
        for x in 0..W {
            let mut acc = [0.0f32; 3];
            for sy in 0..SS {
                for sx in 0..SS {
                    let u = (x as f32 + (sx as f32 + 0.5) / SS as f32) / W as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) / SS as f32) / H as f32;
                    let c = colour(cc, u, v).unwrap_or(WHITE);
                    acc[0] += ((c >> 16) & 255) as f32;
                    acc[1] += ((c >> 8) & 255) as f32;
                    acc[2] += (c & 255) as f32;
                }
            }
            px.extend([(acc[2] / n).round() as u8, (acc[1] / n).round() as u8, (acc[0] / n).round() as u8, 255]);
        }
    }
    Some(Bitmap::new(W, H, px))
}

/// Equal stripes across, from the top.
fn h(v: f32, c: &[u32]) -> u32 {
    c[((v * c.len() as f32) as usize).min(c.len() - 1)]
}
/// Stripes across of different heights.
fn hw(v: f32, c: &[(f32, u32)]) -> u32 {
    let mut at = v * c.iter().map(|p| p.0).sum::<f32>();
    for &(w, col) in c {
        if at < w {
            return col;
        }
        at -= w;
    }
    c[c.len() - 1].1
}
fn disk(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    (x - cx).powi(2) + (y - cy).powi(2) < r * r
}
fn ring(x: f32, y: f32, cx: f32, cy: f32, inner: f32, outer: f32) -> bool {
    disk(x, y, cx, cy, outer) && !disk(x, y, cx, cy, inner)
}
fn poly(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let ((xi, yi), (xj, yj)) = (pts[i], pts[j]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}
/// A five-pointed star, one point at `turn` radians from straight up, clockwise.
fn star(x: f32, y: f32, cx: f32, cy: f32, r: f32, turn: f32) -> bool {
    if !disk(x, y, cx, cy, r) {
        return false;
    }
    let pts: [(f32, f32); 10] = std::array::from_fn(|i| {
        let a = turn + i as f32 * PI / 5.0 - PI / 2.0;
        let rr = if i % 2 == 0 { r } else { r * 0.382 };
        (cx + rr * a.cos(), cy + rr * a.sin())
    });
    poly(x, y, &pts)
}
fn seg(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt()
}
/// A crescent: a disk without another one moved aside.
fn crescent(x: f32, y: f32, c: (f32, f32), r: f32, inner: (f32, f32), r2: f32) -> bool {
    disk(x, y, c.0, c.1, r) && !disk(x, y, inner.0, inner.1, r2)
}

/// The colour of the flag at `u`, `v` (0–1 across and down), or None for a country without a flag here.
fn colour(cc: &str, u: f32, v: f32) -> Option<u32> {
    let a = RATIO;
    // In heights of the flag, so that circles stay round.
    let (x, y) = (u * a, v);
    Some(match cc {
        "RU" => h(v, &[WHITE, 0x0039A6, 0xD52B1E]),
        "UA" => h(v, &[0x0057B7, 0xFFD700]),
        "BY" => belarus(x, y),
        "KZ" => kazakhstan(x, y),
        "UZ" => uzbekistan(x, y),
        "KG" => kyrgyzstan(x, y),
        "TJ" => tajikistan(x, y),
        "TM" => turkmenistan(x, y),
        "AZ" => azerbaijan(x, y),
        "AM" => h(v, &[0xD90012, 0x0033A0, 0xF2A800]),
        "GE" => georgia(x, y),
        "MD" if disk(x, y, a / 2.0, 0.5, 0.12) => 0xB07E28,
        "MD" => h(u, &[0x0046AE, 0xFFD200, 0xCC092F]),
        "US" => states(u, v),
        "GB" => union(x, y, a),
        "AU" | "NZ" => southern(cc, x, y),
        "IE" => h(u, &[0x169B62, WHITE, 0xFF883E]),
        "CA" => canada(x, y, u),
        "DE" => h(v, &[0x000000, 0xDD0000, 0xFFCE00]),
        "AT" => h(v, &[0xED2939, WHITE, 0xED2939]),
        "CH" => {
            let (dx, dy) = ((x - a / 2.0).abs(), (y - 0.5).abs());
            if dx < 0.1 && dy < 0.32 || dy < 0.1 && dx < 0.32 {
                WHITE
            } else {
                0xDA291C
            }
        }
        "FR" => h(u, &[0x0055A4, WHITE, 0xEF4135]),
        "BE" => h(u, &[0x000000, 0xFAE042, 0xED2939]),
        "NL" => h(v, &[0xAE1C28, WHITE, 0x21468B]),
        "LU" => h(v, &[0xEF3340, WHITE, 0x00A3E0]),
        "IT" => h(u, &[0x009246, WHITE, 0xCE2B37]),
        "ES" => hw(v, &[(1.0, 0xAA151B), (2.0, 0xF1BF00), (1.0, 0xAA151B)]),
        "PT" => portugal(x, y, u),
        "PL" => h(v, &[WHITE, 0xDC143C]),
        "CZ" if u < 0.5 * (1.0 - (2.0 * v - 1.0).abs()) => 0x11457E,
        "CZ" => h(v, &[WHITE, 0xD7141A]),
        "SK" => slovakia(x, y),
        "HU" => h(v, &[0xCD2A3E, WHITE, 0x436F4D]),
        "RO" => h(u, &[0x002B7F, 0xFCD116, 0xCE1126]),
        "BG" => h(v, &[WHITE, 0x00966E, 0xD62612]),
        "RS" => h(v, &[0xC6363C, 0x0C4076, WHITE]),
        "HR" => croatia(x, y),
        "SI" => h(v, &[WHITE, 0x005DA4, 0xED1C24]),
        "LT" => h(v, &[0xFDB913, 0x006A44, 0xC1272D]),
        "LV" => hw(v, &[(2.0, 0x9E3039), (1.0, WHITE), (2.0, 0x9E3039)]),
        "EE" => h(v, &[0x0072CE, 0x000000, WHITE]),
        "FI" => nordic(x, y, 0.361, 0.136, WHITE, 0x002F6C, None),
        "SE" => nordic(x, y, 0.375, 0.1, 0x006AA7, 0xFECC00, None),
        "NO" => nordic(x, y, 0.364, 0.0625, 0xBA0C2F, 0x00205B, Some((0.125, WHITE))),
        "DK" => nordic(x, y, 0.378, 0.071, 0xC8102E, WHITE, None),
        "IS" => nordic(x, y, 0.36, 0.056, 0x02529C, 0xDC1E35, Some((0.111, WHITE))),
        "GR" => greece(x, y),
        "TR" => turkey(x, y),
        "IL" => israel(x, y),
        "JP" if disk(x, y, a / 2.0, 0.5, 0.3) => 0xBC002D,
        "JP" => WHITE,
        "KR" => korea(x, y),
        "CN" => china(x, y),
        "VN" if star(x, y, a / 2.0, 0.52, 0.3, 0.0) => 0xFFFF00,
        "VN" => 0xDA251D,
        "TH" => hw(v, &[(1.0, 0xA51931), (1.0, WHITE), (2.0, 0x2D2A4A), (1.0, WHITE), (1.0, 0xA51931)]),
        "ID" => h(v, &[0xFF0000, WHITE]),
        "IN" => india(x, y),
        "PK" => pakistan(x, y, u),
        "IR" if ring(x, y, a / 2.0, 0.5, 0.045, 0.085) => 0xDA0000,
        "IR" => h(v, &[0x239F40, WHITE, 0xDA0000]),
        "SA" => saudi(u, v),
        "AE" if u < 0.25 => 0xFF0000,
        "AE" => h(v, &[0x00732F, WHITE, 0x000000]),
        "EG" if disk(x, y, a / 2.0, 0.5, 0.09) => 0xC09300,
        "EG" => h(v, &[0xCE1126, WHITE, 0x000000]),
        "BR" => brazil(x, y),
        "AR" if disk(x, y, a / 2.0, 0.5, 0.08) => 0xF6B40E,
        "AR" => h(v, &[0x74ACDF, WHITE, 0x74ACDF]),
        "MX" if disk(x, y, a / 2.0, 0.5, 0.1) => 0x8C5A2B,
        "MX" => h(u, &[0x006847, WHITE, 0xCE1126]),
        "CO" => hw(v, &[(2.0, 0xFCD116), (1.0, 0x003893), (1.0, 0xCE1126)]),
        "CL" if v >= 0.5 => 0xD52B1E,
        "CL" if u < 1.0 / 3.0 && star(x, y, a / 6.0, 0.25, 0.1, 0.0) => WHITE,
        "CL" if u < 1.0 / 3.0 => 0x0039A6,
        "CL" => WHITE,
        "PE" => h(u, &[0xD91023, WHITE, 0xD91023]),
        "MN" => mongolia(x, y, u),
        _ => return None,
    })
}

fn belarus(x: f32, y: f32) -> u32 {
    let strip = RATIO / 9.0;
    if x < strip {
        // The ornament at the staff: red diamonds on white.
        let p = 1.0 / 6.0;
        let dy = ((y / p).fract() - 0.5) * p;
        let d = (x - strip / 2.0).abs() / (strip * 0.45) + dy.abs() / (p * 0.45);
        return if d < 1.0 && d > 0.5 || d < 0.2 { 0xC8313E } else { WHITE };
    }
    if y < 2.0 / 3.0 {
        0xC8313E
    } else {
        0x4AA657
    }
}
fn kazakhstan(x: f32, y: f32) -> u32 {
    const GOLD: u32 = 0xFEC50C;
    let (cx, cy) = (RATIO / 2.0, 0.42);
    let ang = (y - cy).atan2(x - cx);
    let sun = disk(x, y, cx, cy, 0.13) || ring(x, y, cx, cy, 0.155, 0.22) && (ang * 16.0 / PI).rem_euclid(1.0) < 0.5;
    // The eagle under the sun, as wings.
    let wings = (y - 0.7).abs() < 0.028 + 0.03 * (1.0 - ((x - cx).abs() / 0.24)).max(0.0) && (x - cx).abs() < 0.24;
    let ornament = (0.06..0.11).contains(&x) && (y * 14.0).fract() < 0.6;
    if sun || wings || ornament {
        GOLD
    } else {
        0x00AFCA
    }
}
fn uzbekistan(x: f32, y: f32) -> u32 {
    if y < 10.0 / 32.0 {
        if crescent(x, y, (0.2, 0.155), 0.11, (0.237, 0.155), 0.098) {
            return WHITE;
        }
        // Twelve stars in three rows: three, four, five.
        for (row, n) in [(0.065, 3), (0.155, 4), (0.245, 5)] {
            for i in 0..n {
                if disk(x, y, 0.64 - i as f32 * 0.068, row, 0.016) {
                    return WHITE;
                }
            }
        }
        return 0x0099B5;
    }
    hw(y, &[(10.0, 0x0099B5), (1.0, 0xCE1126), (10.0, WHITE), (1.0, 0xCE1126), (10.0, 0x1EB53A)])
}
fn kyrgyzstan(x: f32, y: f32) -> u32 {
    let (cx, cy) = (RATIO / 2.0, 0.5);
    let ang = (y - cy).atan2(x - cx);
    if ring(x, y, cx, cy, 0.09, 0.11) {
        return 0xE8112D;
    }
    if disk(x, y, cx, cy, 0.15) || ring(x, y, cx, cy, 0.15, 0.28) && (ang * 20.0 / PI).rem_euclid(1.0) < 0.5 {
        return 0xFFEF00;
    }
    0xE8112D
}
fn tajikistan(x: f32, y: f32) -> u32 {
    const GOLD: u32 = 0xF8C300;
    let cx = RATIO / 2.0;
    if (x - cx).abs() < 0.06 && (0.47..0.53).contains(&y) {
        return GOLD;
    }
    for i in 0..7 {
        let a = PI * (1.1 + 0.8 * i as f32 / 6.0);
        if disk(x, y, cx + 0.15 * a.cos(), 0.56 + 0.15 * a.sin(), 0.02) {
            return GOLD;
        }
    }
    hw(y, &[(2.0, 0xCC0000), (3.0, WHITE), (2.0, 0x006600)])
}
fn turkmenistan(x: f32, y: f32) -> u32 {
    if (0.12..0.33).contains(&x) {
        let dy = ((y * 5.0).fract() - 0.5) / 5.0;
        return if (x - 0.225).abs() / 0.07 + dy.abs() / 0.07 < 1.0 { 0xF9B000 } else { 0xD22630 };
    }
    if crescent(x, y, (0.55, 0.24), 0.12, (0.585, 0.22), 0.11) {
        return WHITE;
    }
    for (sx, sy) in [(0.64, 0.12), (0.7, 0.18), (0.72, 0.27), (0.64, 0.33), (0.7, 0.36)] {
        if disk(x, y, sx, sy, 0.017) {
            return WHITE;
        }
    }
    0x00843D
}
fn azerbaijan(x: f32, y: f32) -> u32 {
    let cx = RATIO / 2.0;
    if crescent(x, y, (cx - 0.03, 0.5), 0.12, (cx, 0.5), 0.1) || star(x, y, cx + 0.08, 0.5, 0.055, 0.0) {
        return WHITE;
    }
    h(y, &[0x0092BC, 0xE4002B, 0x00AF66])
}
fn georgia(x: f32, y: f32) -> u32 {
    let cross = |dx: f32, dy: f32, arm: f32, half: f32| dx.abs() < half && dy.abs() < arm || dy.abs() < half && dx.abs() < arm;
    if cross(x - RATIO / 2.0, y - 0.5, 1.0, 0.1) {
        return 0xFF0000;
    }
    for (qx, qy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
        if cross(x - RATIO * qx, y - qy, 0.09, 0.025) {
            return 0xFF0000;
        }
    }
    WHITE
}
fn states(u: f32, v: f32) -> u32 {
    if u < 0.4 && v < 7.0 / 13.0 {
        let (x, y) = (u * RATIO, v);
        let cw = 0.4 * RATIO;
        for row in 0..9 {
            let sy = (row + 1) as f32 / 10.0 * (7.0 / 13.0);
            let (n, off) = if row % 2 == 0 { (6, 1.0) } else { (5, 2.0) };
            for i in 0..n {
                if disk(x, y, (2.0 * i as f32 + off) / 12.0 * cw, sy, 0.016) {
                    return WHITE;
                }
            }
        }
        return 0x3C3B6E;
    }
    if (v * 13.0) as u32 % 2 == 0 {
        0xB22234
    } else {
        WHITE
    }
}
/// The Union Flag in a box `w` heights wide and one high.
fn union(x: f32, y: f32, w: f32) -> u32 {
    let (dx, dy) = ((x - w / 2.0).abs(), (y - 0.5).abs());
    if dx < 0.1 || dy < 0.1 {
        return 0xC8102E;
    }
    if dx < 1.0 / 6.0 || dy < 1.0 / 6.0 {
        return WHITE;
    }
    let norm = (1.0 + w * w).sqrt();
    let d = (x - y * w).abs().min((x - (1.0 - y) * w).abs()) / norm;
    if d < 0.034 {
        0xC8102E
    } else if d < 0.1 {
        WHITE
    } else {
        0x012169
    }
}
fn southern(cc: &str, x: f32, y: f32) -> u32 {
    if x < RATIO / 2.0 && y < 0.5 {
        return union(x * 2.0, y * 2.0, RATIO);
    }
    let red = cc == "NZ";
    let stars: &[(f32, f32, f32)] = if red {
        &[(0.75, 0.2, 0.05), (0.64, 0.46, 0.05), (0.87, 0.4, 0.045), (0.75, 0.8, 0.055)]
    } else {
        &[(0.25, 0.76, 0.1), (0.75, 0.2, 0.05), (0.63, 0.46, 0.05), (0.88, 0.4, 0.05), (0.75, 0.83, 0.055), (0.81, 0.57, 0.03)]
    };
    for &(sx, sy, r) in stars {
        if star(x, y, sx * RATIO, sy, r * 1.4, 0.0) {
            return if red && star(x, y, sx * RATIO, sy, r, 0.0) { 0xC8102E } else { WHITE };
        }
    }
    0x012169
}
fn canada(x: f32, y: f32, u: f32) -> u32 {
    if !(0.25..0.75).contains(&u) {
        return 0xD80621;
    }
    const LEAF: [(f32, f32); 25] = [
        (0.0, -0.95),
        (0.15, -0.65),
        (0.35, -0.75),
        (0.28, -0.3),
        (0.6, -0.5),
        (0.55, -0.35),
        (0.85, -0.3),
        (0.7, -0.05),
        (0.8, 0.05),
        (0.35, 0.35),
        (0.4, 0.5),
        (0.05, 0.45),
        (0.05, 0.85),
        (-0.05, 0.85),
        (-0.05, 0.45),
        (-0.4, 0.5),
        (-0.35, 0.35),
        (-0.8, 0.05),
        (-0.7, -0.05),
        (-0.85, -0.3),
        (-0.55, -0.35),
        (-0.6, -0.5),
        (-0.28, -0.3),
        (-0.35, -0.75),
        (-0.15, -0.65),
    ];
    if poly((x - RATIO / 2.0) / 0.3, (y - 0.5) / 0.3, &LEAF) {
        0xD80621
    } else {
        WHITE
    }
}
fn portugal(x: f32, y: f32, u: f32) -> u32 {
    let (cx, cy) = (0.4 * RATIO, 0.5);
    let (dx, dy) = (x - cx, y - cy);
    if dx.abs() < 0.085 && (-0.1..0.12).contains(&dy) {
        return if dx.abs() < 0.055 && (-0.07..0.09).contains(&dy) { WHITE } else { 0xFF0000 };
    }
    if ring(x, y, cx, cy, 0.19, 0.24) {
        return 0xFFE900;
    }
    if u < 0.4 {
        0x006600
    } else {
        0xFF0000
    }
}
fn slovakia(x: f32, y: f32) -> u32 {
    let (cx, top) = (0.32 * RATIO, 0.24);
    let shield = |grow: f32| {
        let (dx, dy) = ((x - cx).abs(), y - top);
        dx < 0.17 + grow && dy > -grow && (dy < 0.3 || disk(dx, dy, 0.0, 0.3, 0.17 + grow))
    };
    if shield(0.025) {
        if !shield(0.0) {
            return WHITE;
        }
        let (dx, dy) = ((x - cx).abs(), y - top);
        if dy > 0.36 {
            return 0x0B4EA2;
        }
        let bar = |at: f32, half: f32| (dy - at).abs() < 0.022 && dx < half;
        if dx < 0.022 && (0.06..0.38).contains(&dy) || bar(0.14, 0.08) || bar(0.24, 0.11) {
            return WHITE;
        }
        return 0xEE1C25;
    }
    h(y, &[WHITE, 0x0B4EA2, 0xEE1C25])
}
fn croatia(x: f32, y: f32) -> u32 {
    let (dx, dy) = (x - RATIO / 2.0, y - 0.46);
    if dx.abs() < 0.13 && dy > -0.16 && (dy < 0.08 || disk(dx, dy, 0.0, 0.08, 0.13)) {
        let cell = 0.052;
        return if ((dx / cell).floor() + (dy / cell).floor()) as i32 % 2 == 0 { 0xFF0000 } else { WHITE };
    }
    h(y, &[0xFF0000, WHITE, 0x171796])
}
/// A cross set towards the staff; `border`: a second colour around it, as Norway's.
fn nordic(x: f32, y: f32, at: f32, half: f32, bg: u32, cross: u32, border: Option<(f32, u32)>) -> u32 {
    let d = (x - at * RATIO).abs().min((y - 0.5).abs());
    match border {
        _ if d < half => cross,
        Some((b, col)) if d < b => col,
        _ => bg,
    }
}
fn greece(x: f32, y: f32) -> u32 {
    const BLUE: u32 = 0x0D5EAF;
    if x < 5.0 / 9.0 && y < 5.0 / 9.0 {
        return if (x - 5.0 / 18.0).abs() < 1.0 / 18.0 || (y - 5.0 / 18.0).abs() < 1.0 / 18.0 { WHITE } else { BLUE };
    }
    if (y * 9.0) as u32 % 2 == 0 {
        BLUE
    } else {
        WHITE
    }
}
fn turkey(x: f32, y: f32) -> u32 {
    if crescent(x, y, (0.5, 0.5), 0.25, (0.5625, 0.5), 0.2) || star(x, y, 0.8, 0.5, 0.125, -PI / 2.0) {
        WHITE
    } else {
        0xE30A17
    }
}
fn israel(x: f32, y: f32) -> u32 {
    const BLUE: u32 = 0x0038B8;
    if (0.1..0.24).contains(&y) || (0.76..0.9).contains(&y) {
        return BLUE;
    }
    let (cx, cy, r) = (RATIO / 2.0, 0.5, 0.19);
    let corner = |k: f32| (cx + r * (k * PI / 3.0 - PI / 2.0).cos(), cy + r * (k * PI / 3.0 - PI / 2.0).sin());
    for start in [0.0, 1.0] {
        let t = [corner(start), corner(start + 2.0), corner(start + 4.0)];
        if (0..3).any(|i| seg(x, y, t[i], t[(i + 1) % 3]) < 0.022) {
            return BLUE;
        }
    }
    WHITE
}
fn korea(x: f32, y: f32) -> u32 {
    let (cx, cy, r) = (RATIO / 2.0, 0.5, 0.25);
    if disk(x, y, cx, cy, r) {
        if disk(x, y, cx - r / 2.0, cy, r / 2.0) {
            return 0xCD2E3A;
        }
        if disk(x, y, cx + r / 2.0, cy, r / 2.0) {
            return 0x0047A0;
        }
        return if y < cy { 0xCD2E3A } else { 0x0047A0 };
    }
    // The four trigrams, as three bars each, across the diagonals.
    for k in 0..4 {
        let a = PI / 4.0 + k as f32 * PI / 2.0;
        let (rx, ry) = (a.cos(), a.sin());
        let (gx, gy) = (cx + 0.37 * rx, cy + 0.37 * ry);
        let (s, q) = ((x - gx) * rx + (y - gy) * ry, -(x - gx) * ry + (y - gy) * rx);
        if q.abs() < 0.085 && [-0.055, 0.0, 0.055].iter().any(|b| (s - b).abs() < 0.018) {
            return 0x000000;
        }
    }
    WHITE
}
fn china(x: f32, y: f32) -> u32 {
    const GOLD: u32 = 0xFFDE00;
    if star(x, y, 0.25, 0.25, 0.15, 0.0) {
        return GOLD;
    }
    for (sx, sy) in [(0.5, 0.1), (0.6, 0.2), (0.6, 0.35), (0.5, 0.45)] {
        if star(x, y, sx, sy, 0.05, 0.0) {
            return GOLD;
        }
    }
    0xEE1C25
}
fn india(x: f32, y: f32) -> u32 {
    const NAVY: u32 = 0x000080;
    let (cx, cy) = (RATIO / 2.0, 0.5);
    if disk(x, y, cx, cy, 0.14) {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        let spoke = ((y - cy).atan2(x - cx) * 12.0 / PI).rem_euclid(1.0);
        if d > 0.12 || d < 0.03 || spoke < 0.15 || spoke > 0.85 {
            return NAVY;
        }
        return WHITE;
    }
    h(y, &[0xFF9933, WHITE, 0x138808])
}
fn pakistan(x: f32, y: f32, u: f32) -> u32 {
    if u < 0.25 {
        return WHITE;
    }
    let cx = 0.625 * RATIO;
    if crescent(x, y, (cx, 0.52), 0.28, (cx + 0.07, 0.46), 0.25) || star(x, y, cx + 0.12, 0.38, 0.08, 0.6) {
        return WHITE;
    }
    0x01411C
}
fn saudi(u: f32, v: f32) -> u32 {
    let script = (0.3..0.45).contains(&v) && (0.22..0.78).contains(&u) && (u * 30.0).fract() < 0.6;
    let sword = (0.6..0.64).contains(&v) && (0.25..0.78).contains(&u) || (0.22..0.26).contains(&u) && (0.57..0.67).contains(&v);
    if script || sword {
        WHITE
    } else {
        0x006C35
    }
}
fn brazil(x: f32, y: f32) -> u32 {
    let (cx, cy) = (RATIO / 2.0, 0.5);
    let (dx, dy) = ((x - cx).abs(), (y - cy).abs());
    if disk(x, y, cx, cy, 0.25) {
        return if ring(x, y, cx - 0.2, 1.3, 0.86, 0.9) { WHITE } else { 0x002776 };
    }
    if dx / (cx - 0.085) + dy / (0.5 - 0.085) < 1.0 {
        0xFFDF00
    } else {
        0x009C3B
    }
}
fn mongolia(x: f32, y: f32, u: f32) -> u32 {
    let cx = RATIO / 6.0;
    let dx = (x - cx).abs();
    let soyombo =
        disk(x, y, cx, 0.3, 0.05) || disk(x, y, cx, 0.6, 0.045) || dx < 0.07 && ((0.44..0.47).contains(&y) || (0.74..0.77).contains(&y)) || (dx - 0.09).abs() < 0.012 && (0.44..0.77).contains(&y);
    if u < 1.0 / 3.0 && soyombo {
        return 0xF9CF02;
    }
    h(u, &[0xC4272F, 0x015197, 0xC4272F])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flags_of_the_usual_layouts() {
        for cc in ["RU", "US", "GB", "UA", "UZ", "KZ", "DE", "FR", "TR", "JP", "KR", "CN", "BY", "PL"] {
            assert!(known(cc), "{cc}");
        }
        assert!(!known("") && !known("XX"));
        // Russia: white, blue, red from the top.
        assert_eq!([0.1, 0.5, 0.9].map(|v| colour("RU", 0.5, v).unwrap()), [WHITE, 0x0039A6, 0xD52B1E]);
        // Stripes and the blue corner of the United States.
        assert_eq!(colour("US", 0.9, 0.02), Some(0xB22234));
        assert_eq!(colour("US", 0.05, 0.02), Some(0x3C3B6E));
    }
}
