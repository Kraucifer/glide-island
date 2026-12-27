//! Liquid glass, after the glass effect of Figma: light that catches the edge, an edge that bends what is behind
//! it, colours that split there, and frost.
//!
//! The edge is drawn once for each corner size, as a picture that a nine-grid stretches to any piece of glass; its
//! straight parts only get longer. The bending is done by the compositor on the same backdrop as the rest of the
//! glass: a magnified copy of it shows near the edge and fades out towards the flat middle.
use std::f32::consts::PI;

/// All 0–1 except the angle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Liquid {
    pub refraction: f32,
    pub depth: f32,
    /// Degrees: 0 from above, -45 from the top left.
    pub light_angle: f32,
    pub light: f32,
    pub dispersion: f32,
    pub frost: f32,
}

impl Liquid {
    /// Nothing of it shows.
    pub fn off(&self) -> bool {
        [self.refraction, self.depth, self.light, self.dispersion, self.frost].iter().all(|v| *v <= 0.001)
    }
    /// Anything on the edge to draw.
    pub fn edged(&self) -> bool {
        [self.depth, self.light, self.dispersion].iter().any(|v| *v > 0.001)
    }
    /// A unit vector towards the light, y down.
    pub fn toward_light(&self) -> (f32, f32) {
        let a = self.light_angle * PI / 180.0;
        (a.sin(), -a.cos())
    }
    /// How far the very edge bends what is behind it, in pixels.
    pub fn bend(&self, scale: f32) -> f32 {
        if self.refraction <= 0.001 {
            0.0
        } else {
            (2.0 + 16.0 * self.refraction) * scale
        }
    }
    /// How far in from the edge the glass is thick: where it bends and where the light runs.
    pub fn band(&self, scale: f32) -> f32 {
        (5.0 + 19.0 * self.depth) * scale
    }
    /// Blur on top of what the backdrop has, as a standard deviation in pixels.
    pub fn blur(&self, scale: f32) -> f32 {
        16.0 * self.frost * scale
    }
}

/// The side of the square picture for corners of `radius` pixels, and the insets of its nine-grid: the corner and
/// the band along the edge are both inside them, so that stretching only makes the straight parts longer.
pub fn grid(radius: f32, band: f32) -> (u32, f32) {
    let inset = radius.max(band + 3.0).ceil().max(2.0);
    ((inset * 2.0) as u32 + 2, inset)
}

/// The distance from a point to the edge of a rounded `w`×`h` box with corners of `r`, negative inside, and the
/// outward normal of the edge nearest to it.
fn edge(x: f32, y: f32, w: f32, h: f32, r: f32) -> (f32, (f32, f32)) {
    let (hw, hh) = (w / 2.0, h / 2.0);
    let r = r.min(hw).min(hh);
    let (px, py) = (x - hw, y - hh);
    let (qx, qy) = (px.abs() - (hw - r), py.abs() - (hh - r));
    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    let normal = if qx > 0.0 && qy > 0.0 {
        let l = qx.hypot(qy).max(1e-4);
        (qx / l * px.signum(), qy / l * py.signum())
    } else if qx > qy {
        (px.signum(), 0.0)
    } else {
        (0.0, py.signum())
    };
    (d, normal)
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The light on the edge, `w`×`h` premultiplied BGRA: a bright line where the edge faces the light and a fainter one
/// opposite, a sheen running in from it, a shade on the far side for depth, and the colours that split at the rim,
/// warm towards the light and cool away from it.
pub fn skin(w: u32, h: u32, radius: f32, band: f32, l: &Liquid, scale: f32, dark: bool) -> Vec<u8> {
    let (lx, ly) = l.toward_light();
    let band = band.max(1.0);
    let s = scale.max(0.5);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (d, (nx, ny)) = edge(x as f32 + 0.5, y as f32 + 0.5, w as f32, h as f32, radius);
            let cover = (0.5 - d).clamp(0.0, 1.0);
            if cover <= 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let t = (-d).max(0.0);
            let facing = nx * lx + ny * ly;
            let (lit, far) = (facing.max(0.0), (-facing).max(0.0));
            // Nothing past the band: the middle of the picture is stretched over the whole of the glass.
            let k = ((t - band - 2.5) / (band * 0.5 - band - 2.5)).clamp(0.0, 1.0);
            let inside = k * k * (3.0 - 2.0 * k);
            let line = (-(t / (0.9 * s)).powi(2)).exp();
            let sheen = (-t / (band * 0.32)).exp() * inside;
            let thick = (-t / (band * 0.22)).exp() * inside;
            let mut white = l.light * (line * (0.9 * lit.powf(1.6) + 0.4 * far.powf(1.6)) + sheen * (0.3 * lit.powf(1.4) + 0.1 * far.powf(1.4))) + l.depth * 0.1 * thick;
            if !dark {
                white *= 0.85;
            }
            let shade = l.depth * (-t / (band * 0.5)).exp() * inside * far * if dark { 0.24 } else { 0.12 };
            let fringe = (-((t - 2.4 * s) / (1.2 * s)).powi(2)).exp() * l.dispersion * 0.6;
            let (warm, cool) = (fringe * lit, fringe * far);
            let a = (white + shade + warm + cool).min(1.0) * cover;
            let (r, g, b) = (white + warm + cool * 0.3, white + warm * 0.45 + cool * 0.55, white + warm * 0.25 + cool);
            let q = |v: f32| byte((v * cover).min(a));
            out.extend_from_slice(&[q(b), q(g), q(r), byte(a)]);
        }
    }
    out
}

/// How many magnified copies of the backdrop make the edge. Each is bent a step further than the one inside it and
/// takes over from it where the edge bends that much, so that what is behind bends more and more towards the rim.
pub const STEPS: usize = 3;

/// How much of the full bend each point of the edge has, `w`×`h` premultiplied white: all of it at the rim, none where
/// the glass is flat.
pub fn ring(w: u32, h: u32, radius: f32, band: f32) -> Vec<u8> {
    let band = band.max(1.0);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (d, _) = edge(x as f32 + 0.5, y as f32 + 0.5, w as f32, h as f32, radius);
            let cover = (0.5 - d).clamp(0.0, 1.0);
            let a = byte((1.0 - (-d).max(0.0) / band).clamp(0.0, 1.0).powf(1.5) * cover);
            out.extend_from_slice(&[a, a, a, a]);
        }
    }
    out
}

/// Where copy `step` shows, made from the ring by a colour matrix whose result is kept within 0–1: it takes over from
/// the copy inside it as the bend grows past its share.
pub fn step(step: usize) -> [f32; 20] {
    let mut m = [0.0; 20];
    m[15] = STEPS as f32;
    m[19] = -(step as f32);
    m
}

/// Where the glass is thick it gathers light: what is behind it looks brighter and stronger there. A colour matrix
/// for that, row by row, `amount` 0–1; grey stays grey.
pub fn vivid(amount: f32) -> [f32; 20] {
    let (s, b) = (1.0 + 0.7 * amount, 1.0 + 0.12 * amount);
    let luma = [0.2126, 0.7152, 0.0722];
    let mut m = [0.0; 20];
    for i in 0..3 {
        for j in 0..3 {
            m[i * 4 + j] = b * (luma[i] * (1.0 - s) + if i == j { s } else { 0.0 });
        }
    }
    m[15] = 1.0;
    m
}

/// What the compositor does to the backdrop in a piece of glass `w`×`h` to bend the edge by `bend` pixels: magnify
/// it about the middle, so that the edge shows what is that far in. Row by row, as `Matrix3x2` takes it.
pub fn magnify(w: f32, h: f32, bend: f32) -> [f32; 6] {
    let d = bend.min(w.min(h) * 0.22);
    let (mx, my) = (w / (w - 2.0 * d).max(1.0), h / (h - 2.0 * d).max(1.0));
    [mx, 0.0, 0.0, my, (1.0 - mx) * w * 0.5, (1.0 - my) * h * 0.5]
}
/// The same as a formula of the compositor, in which `g` is the shape.
pub fn magnify_expr(bend: f32) -> String {
    let d = format!("Min({bend}, Min(g.w, g.h) * 0.22)");
    let (mx, my) = (format!("(g.w / Max(g.w - 2 * {d}, 1))"), format!("(g.h / Max(g.h - 2 * {d}, 1))"));
    format!("Matrix3x2({mx}, 0, 0, {my}, (1 - {mx}) * g.w * 0.5, (1 - {my}) * g.h * 0.5)")
}

#[cfg(test)]
mod tests {
    use super::*;

    const IOS: Liquid = Liquid { refraction: 0.55, depth: 0.5, light_angle: -45.0, light: 0.75, dispersion: 0.25, frost: 0.08 };

    #[test]
    fn the_edge_is_where_it_should_be() {
        let (d, n) = edge(0.5, 50.0, 100.0, 100.0, 20.0);
        assert!((d + 0.5).abs() < 1e-4 && n == (-1.0, 0.0));
        let (d, n) = edge(50.0, 50.0, 100.0, 100.0, 20.0);
        assert!((d + 50.0).abs() < 1e-4 && n.1.abs() == 1.0 || n.0.abs() == 1.0);
        // Out in the corner, past the curve.
        let (d, n) = edge(1.0, 1.0, 100.0, 100.0, 20.0);
        assert!(d > 0.0 && (n.0 + std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);
    }

    #[test]
    fn the_light_falls_on_the_side_it_comes_from() {
        let (n, inset) = grid(20.0, IOS.band(1.0));
        assert!(inset >= 20.0 && n as f32 == inset * 2.0 + 2.0);
        let px = skin(n, n, 20.0, IOS.band(1.0), &IOS, 1.0, true);
        let alpha = |x: u32, y: u32| px[((y * n + x) * 4 + 3) as usize];
        let mid = n / 2;
        // The top edge faces the light from the top left more than the bottom edge does.
        assert!(alpha(mid, 0) > alpha(mid, n - 1));
        assert!(alpha(0, mid) > alpha(n - 1, mid));
        // The middle, where the glass is flat, stays clear.
        assert_eq!(alpha(mid, mid), 0);
        // Premultiplied: no colour brighter than its alpha.
        assert!(px.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        let off = Liquid { light_angle: -45.0, ..Default::default() };
        assert!(skin(n, n, 20.0, off.band(1.0), &off, 1.0, true).iter().all(|b| *b == 0));
    }

    #[test]
    fn the_ring_fades_from_the_edge_to_the_middle() {
        let (n, _) = grid(24.0, IOS.band(1.0));
        let px = ring(n, n, 24.0, IOS.band(1.0));
        let a = |x: u32, y: u32| px[((y * n + x) * 4 + 3) as usize];
        let mid = n / 2;
        assert!(a(mid, 1) > a(mid, 6) && a(mid, 6) > a(mid, 14));
        assert_eq!(a(mid, mid), 0);
        // The copies bent further show nearer the rim: each covers no more than the one inside it, the first all of
        // the rim and the last only a little of what the first covers.
        let shows = |s: usize, alpha: u8| -> f32 { (alpha as f32 / 255.0 * step(s)[15] + step(s)[19]).clamp(0.0, 1.0) };
        for y in 0..n / 2 {
            for s in 1..STEPS {
                assert!(shows(s, a(mid, y)) <= shows(s - 1, a(mid, y)));
            }
        }
        assert_eq!(shows(0, a(mid, 1)), 1.0);
        assert!(shows(STEPS - 1, a(mid, 0)) > 0.5 && shows(STEPS - 1, a(mid, 8)) == 0.0);
    }

    #[test]
    fn the_thick_edge_brightens_colour_but_keeps_grey() {
        let m = vivid(1.0);
        let apply = |p: [f32; 3]| -> [f32; 3] { [0, 1, 2].map(|j| (0..3).map(|i| p[i] * m[i * 4 + j]).sum::<f32>()) };
        let grey = apply([0.4, 0.4, 0.4]);
        assert!(grey.iter().all(|v| (v - 0.4 * 1.12).abs() < 1e-4));
        let red = apply([0.6, 0.2, 0.2]);
        assert!(red[0] - red[1] > 0.4 && m[15] == 1.0);
        assert_eq!(vivid(0.0)[0], 1.0);
    }

    #[test]
    fn magnifying_moves_the_edge_inwards_by_the_bend() {
        let m = magnify(400.0, 60.0, 8.0);
        // Where the right edge samples from: 8 pixels in.
        let x = (400.0 - m[4]) / m[0];
        assert!((x - 392.0).abs() < 1e-3);
        let y = (60.0 - m[5]) / m[3];
        assert!((y - 52.0).abs() < 1e-3);
        // The middle stays.
        assert!((200.0 * m[0] + m[4] - 200.0).abs() < 1e-3);
        assert!(magnify_expr(8.0).starts_with("Matrix3x2("));
    }
}
