//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// One island of a row takes a different width and the others make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x -= gap + p.w;
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// Things with a length and a wish, 0 to 1 along `full`, put next to each other within `room`: each as near its wish
/// as the ones before it let it. They come sorted by the wish.
pub fn along(items: &[(f32, f32)], full: (f32, f32), room: (f32, f32), gap: f32) -> Vec<f32> {
    let mut out: Vec<f32> = vec![];
    let mut from = room.0;
    for (len, at) in items {
        let x = (full.0 + (full.1 - full.0 - len).max(0.0) * at).max(from);
        out.push(x);
        from = x + len + gap;
    }
    let mut to = room.1;
    for (x, (len, _)) in out.iter_mut().zip(items).rev() {
        *x = x.min(to - len).round();
        to = *x - gap;
    }
    out
}

/// The same for things of which some hang together: they go as one. Whether each hangs on the one before it and on the
/// one after it: both have to, and the first and the last hang on the ends of the room so.
pub fn along_together(items: &[(f32, f32)], hang: &[(bool, bool)], full: (f32, f32), room: (f32, f32), gap: f32) -> Vec<f32> {
    let mut groups: Vec<std::ops::Range<usize>> = vec![];
    for i in 0..items.len() {
        match groups.last_mut() {
            Some(g) if hang[i - 1].1 && hang[i].0 => g.end = i + 1,
            _ => groups.push(i..i + 1),
        }
    }
    let wish = |i: usize| full.0 + (full.1 - full.0 - items[i].0).max(0.0) * items[i].1;
    let whole = |g: &std::ops::Range<usize>| {
        let len = items[g.clone()].iter().map(|i| i.0 + gap).sum::<f32>() - gap;
        let (first, last) = (g.start, g.end - 1);
        // At an end it stays there; elsewhere each of them pulls it to its own place.
        let x = if first == 0 && hang[0].0 {
            room.0
        } else if last + 1 == items.len() && hang[last].1 {
            room.1 - len
        } else {
            let mut before = 0.0;
            let mut sum = 0.0;
            for i in g.clone() {
                sum += wish(i) - before;
                before += items[i].0 + gap;
            }
            sum / g.len() as f32
        };
        (len, ((x - full.0) / (full.1 - full.0 - len).max(1.0)).clamp(0.0, 1.0))
    };
    let wholes: Vec<_> = groups.iter().map(whole).collect();
    let mut out = vec![];
    for (g, start) in groups.into_iter().zip(along(&wholes, full, room, gap)) {
        let mut x = start;
        for i in g {
            out.push(x);
            x += items[i].0 + gap;
        }
    }
    out
}

/// The same things with the small gaps closed that nobody means: what nearly touches its neighbour or an end of the
/// room does touch it. `out` are the places `along` gave.
pub fn settle(out: &mut [f32], lens: &[f32], room: (f32, f32), gap: f32, near: f32) {
    let small = |d: f32| d > 0.0 && d < near;
    // Those that hang together, and whether the first of them is at the start of the room.
    let mut groups: Vec<(usize, bool)> = vec![];
    let mut from = room.0;
    // What stands close together up to the end of the room is held there.
    let after = |out: &[f32], i: usize| out.get(i + 1).map_or(room.1, |x| x - gap) - out[i] - lens[i];
    let held_from = (0..out.len()).rev().take_while(|i| after(out, *i) <= 0.5).last().unwrap_or(out.len());
    for i in 0..out.len() {
        let (d, after) = (out[i] - from, after(out, i));
        // Nearer to one that is held there, it is that one it is meant to touch.
        let onward = i + 1 >= held_from && after < d;
        if small(d) && i < held_from && !onward {
            out[i] = from;
        }
        let touches = out[i] - from <= 0.5;
        if i == 0 || !touches {
            groups.push((i, i == 0 && touches));
        }
        from = out[i] + lens[i] + gap;
    }
    let mut to = room.1 + gap;
    let mut end = out.len();
    for (i, held) in groups.into_iter().rev() {
        let d = to - gap - (out[end - 1] + lens[end - 1]);
        if !held && small(d) {
            out[i..end].iter_mut().for_each(|x| *x += d);
        }
        (to, end) = (out[i], i);
    }
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

/// Where a group lies on the grid of Start: at the left or the right half, or as wide as both.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plate {
    pub right: bool,
    pub wide: bool,
    pub y: f32,
    pub h: f32,
}
/// What the grid is measured by: tiles to a whole row, the height of a tile, of the name with the room under the
/// tiles, and the room between two plates.
#[derive(Clone, Copy, Debug)]
pub struct Bento {
    pub cols: usize,
    pub tile: f32,
    pub head: f32,
    pub gap: f32,
}
/// The groups of Start as a bento grid, by how many apps each has. The rules:
/// 1. there are two columns, equally wide;
/// 2. a group that fits in one row of a half is one step high, in two rows two steps; a bigger one takes both columns
///    and as many rows as it needs;
/// 3. they go in the order of the user, but one that fits into a hole goes there before one that does not;
/// 4. there are no holes: what nothing fits into goes to the plate above it, and one alone beside nothing takes both
///    columns.
///
/// Says how high all of it is, too.
pub fn bento(counts: &[usize], m: Bento) -> (Vec<Plate>, f32) {
    let (half, one) = (m.cols / 2, m.head + m.tile);
    // A narrow Start has no room for two beside one another.
    let steps = |i: usize| match counts[i] {
        _ if half < 2 => 3,
        n if n <= half => 1,
        n if n <= 2 * half => 2,
        _ => 3,
    };
    let full = |i: usize| m.head + counts[i].max(1).div_ceil(m.cols.max(1)) as f32 * m.tile;
    let high = |n: usize| n as f32 * (one + m.gap) - m.gap;
    let mut out = vec![Plate::default(); counts.len()];
    let mut left: Vec<usize> = (0..counts.len()).collect();
    let mut y = 0.0;
    while !left.is_empty() {
        let i = left.remove(0);
        let mate = left.iter().position(|k| steps(*k) < 3).filter(|_| steps(i) < 3);
        let Some(mate) = mate else {
            out[i] = Plate { right: false, wide: true, y, h: full(i) };
            y += out[i].h + m.gap;
            continue;
        };
        let k = left.remove(mate);
        out[i] = Plate { right: false, wide: false, y, h: high(steps(i)) };
        out[k] = Plate { right: true, wide: false, y, h: high(steps(k)) };
        // Now both columns are one or two steps high, so what is missing is one step at the most.
        let (a, b) = (steps(i), steps(k));
        if a != b {
            let (low, right) = if a < b { (i, false) } else { (k, true) };
            match left.iter().position(|n| steps(*n) == 1) {
                Some(n) => out[left.remove(n)] = Plate { right, wide: false, y: y + one + m.gap, h: one },
                None => out[low].h = high(2),
            }
        }
        y += high(a.max(b)) + m.gap;
    }
    (out, (y - m.gap).max(0.0))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_bento_grid_has_no_holes() {
        use super::{bento, Bento, Plate};
        let m = Bento { cols: 6, tile: 92.0, head: 40.0, gap: 10.0 };
        let (one, two) = (132.0, 274.0);
        assert_eq!(bento(&[], m), (vec![], 0.0));
        let of = |right, wide, y, h| Plate { right, wide, y, h };
        assert_eq!(bento(&[2], m), (vec![of(false, true, 0.0, one)], one), "alone it takes both columns");
        assert_eq!(bento(&[2, 3], m).0, [of(false, false, 0.0, one), of(true, false, 0.0, one)]);
        // Two small ones beside a tall one, though a wide one was before the second.
        assert_eq!(bento(&[1, 5, 9, 2], m).0, [of(false, false, 0.0, one), of(true, false, 0.0, two), of(false, true, two + 10.0, 224.0), of(false, false, one + 10.0, one)]);
        assert_eq!(bento(&[1, 5], m).0[0].h, two, "what nothing fits into goes to the plate above");
        // Whatever they are: every plate has its place, none lies on another, and nothing is left over.
        for cols in [3, 4, 5, 6, 7, 9] {
            let m = Bento { cols, ..m };
            for seed in 0..4000usize {
                let counts: Vec<usize> = (0..1 + seed % 6).map(|k| (seed / 7usize.pow(k as u32)) % (cols + 3)).collect();
                let (v, h) = bento(&counts, m);
                let mut lines: Vec<f32> = v.iter().flat_map(|p| [p.y, p.y + p.h]).collect();
                lines.sort_by(f32::total_cmp);
                for w in lines.windows(2).filter(|w| w[1] - w[0] > 0.5) {
                    let at = (w[0] + w[1]) / 2.0;
                    let on = |right: bool| v.iter().filter(|p| (p.wide || p.right == right) && p.y < at && at < p.y + p.h).count();
                    let between =
                        |right: bool| v.iter().any(|p| (p.wide || p.right == right) && (p.y - at).abs() < 10.0) && v.iter().any(|p| (p.wide || p.right == right) && (at - p.y - p.h).abs() < 10.0);
                    for right in [false, true] {
                        assert!(on(right) == 1 || on(right) == 0 && between(right), "{counts:?} in {cols}, {right} at {at}: {v:?}");
                    }
                }
                assert!((lines.last().unwrap() - h).abs() < 0.01);
                for (p, n) in v.iter().zip(&counts) {
                    let wide = if p.wide { cols } else { cols / 2 };
                    assert!(m.head + n.max(&1).div_ceil(wide) as f32 * m.tile <= p.h + 0.01, "{n} apps in {p:?}");
                }
            }
        }
    }
    #[test]
    fn small_gaps_close() {
        let lens = [100.0, 50.0, 50.0, 80.0];
        let mut x = [5.0, 120.0, 400.0, 915.0];
        super::settle(&mut x, &lens, (0.0, 1000.0), 8.0, 22.0);
        assert_eq!(x, [0.0, 108.0, 400.0, 920.0]);
        // A group moves as one; what is held at the start stays there.
        let mut x = [300.0, 420.0, 460.0];
        super::settle(&mut x, &[100.0, 30.0, 30.0], (0.0, 490.0), 8.0, 22.0);
        assert!((x[2] + 30.0 - 490.0).abs() < 0.01 && (x[1] - x[0] - 108.0).abs() < 0.01);
        // Between two neighbours it goes to the nearer one.
        for (at, to) in [(115.0, 108.0), (122.0, 129.0)] {
            let mut x = [0.0, at, 187.0];
            super::settle(&mut x, &[100.0, 50.0, 300.0], (0.0, 487.0), 8.0, 22.0);
            assert_eq!(x, [0.0, to, 187.0]);
        }
        let mut none: [f32; 0] = [];
        super::settle(&mut none, &[], (0.0, 500.0), 8.0, 22.0);
    }
    #[test]
    fn what_hangs_together_stays_so() {
        let all = (0.0, 1000.0);
        let (no, both) = ((false, false), (true, true));
        let put = |lens: [f32; 3], hang: [(bool, bool); 3]| super::along_together(&[(lens[0], 0.2), (lens[1], 0.4), (lens[2], 0.9)], &hang, all, all, 8.0);
        assert_eq!(put([100.0; 3], [no; 3]), super::along(&[(100.0, 0.2), (100.0, 0.4), (100.0, 0.9)], all, all, 8.0));
        for mid in [40.0, 100.0, 300.0] {
            let x = put([100.0, mid, 100.0], [(false, true), (true, false), no]);
            assert!((x[1] - x[0] - 108.0).abs() < 0.01 && x[2] == 810.0, "{x:?}");
        }
        // One of the two is not enough.
        assert_eq!(put([100.0; 3], [(false, true), no, no]), put([100.0; 3], [no; 3]));
        // At the ends of the room they stay there.
        let x = put([100.0, 60.0, 90.0], [both; 3]);
        assert_eq!(x, [0.0, 108.0, 176.0]);
        let x = put([100.0, 60.0, 90.0], [no, (false, true), both]);
        assert_eq!((x[1], x[2]), (842.0, 910.0));
    }
    #[test]
    fn things_along_an_edge_do_not_overlap() {
        let all = (0.0, 1000.0);
        assert_eq!(super::along(&[(100.0, 0.0), (100.0, 0.5), (100.0, 1.0)], all, all, 8.0), [0.0, 450.0, 900.0]);
        assert_eq!(super::along(&[(100.0, 0.5), (100.0, 0.5)], all, all, 8.0), [450.0, 558.0]);
        assert_eq!(super::along(&[(100.0, 1.0), (100.0, 1.0)], all, all, 8.0), [792.0, 900.0]);
        // Something else has the middle.
        assert_eq!(super::along(&[(100.0, 0.4)], all, (0.0, 300.0), 8.0), [200.0]);
        assert_eq!(super::along(&[(100.0, 0.6)], all, (700.0, 1000.0), 8.0), [700.0]);
    }
    use super::*;
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
