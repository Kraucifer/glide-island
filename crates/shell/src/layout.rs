//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Dock, Edge, Island, Rim, Stand};
use smooth_core::layout::{along, fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;
/// The same at the left or the right, for islands that stand upright.
pub const SIDE: f32 = bar::H + MARGIN * 2.0 - 4.0;

/// Between the islands and the edge, when they lie on a plate that is fixed to it.
const PLATE: f32 = 4.0;

/// How far from its edge the bar is.
fn margin(st: &State) -> f32 {
    if st.cfg.bar.stand == Stand::Islands {
        MARGIN
    } else {
        PLATE
    }
}
/// The strip kept free for the bar as it stands.
pub fn strip(st: &State) -> f32 {
    if st.cfg.bar.stand == Stand::Islands {
        STRIP
    } else {
        bar::PILL_H + 2.0 * PLATE
    }
}
/// Whether an island lies on the plate of the bar.
pub fn on_plate(st: &State, i: Island) -> bool {
    match st.cfg.bar.stand {
        Stand::Islands => false,
        Stand::Dock => st.cfg.bar.dock(i).is_none(),
        Stand::Strip => st.cfg.bar.rim(i) == st.cfg.bar.edge.into(),
    }
}
/// The plate behind the islands, up to the edge of the screen.
pub fn plate(st: &State, ctx: Ctx, places: &[(Island, Rect)]) -> Option<Rect> {
    let row = places.iter().filter(|p| on_plate(st, p.0)).map(|p| p.1).reduce(|a, b| rect(a.x.min(b.x), a.y, a.right().max(b.right()) - a.x.min(b.x), a.h));
    let (x, w) = match st.cfg.bar.stand {
        Stand::Islands => return None,
        Stand::Dock => row.map(|r| (r.x - 6.0, r.w + 12.0))?,
        Stand::Strip => (0.0, ctx.w),
    };
    let h = strip(st);
    Some(rect(x, if st.cfg.bar.edge == Edge::Bottom { ctx.h - h } else { 0.0 }, w, h))
}
/// The glass of the plate and its corners: it goes on past the screen, so that it seems to come out of the edge.
pub fn plate_glass(st: &State, r: Rect) -> (Rect, f32) {
    const PAST: f32 = 40.0;
    let wide = if st.cfg.bar.stand == Stand::Strip { PAST } else { 0.0 };
    let y = if st.cfg.bar.edge == Edge::Bottom { r.y } else { r.y - PAST };
    let radius = if wide > 0.0 { 0.0 } else { crate::views::radius(&crate::state::What::Island(Island::Apps), r.h).min(22.0) };
    (rect(r.x - wide, y, r.w + 2.0 * wide, r.h + PAST), radius)
}

/// How many of `n` apps fit; the three dots for those put away take a place too.
fn fits(st: &State, n: usize, least: f32, room: f32) -> usize {
    fit_apps(n + !st.cfg.bar.hidden_apps.is_empty() as usize, bar::slot(), least, room).min(n)
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    crate::views::set_shape(&st.cfg);
    let gap = crate::views::air(GAP);
    let order = &st.order_on(ctx.monitor);
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let docks: Vec<Dock> = st.cfg.bar.docks.iter().filter(|d| order.contains(&d.island)).copied().collect();
    let apart = |i: Island| docks.iter().any(|d| d.island == i);
    if let Some(d) = docks.iter().find(|d| d.island == Island::Apps) {
        // Apps with a place of their own have that edge for themselves, but for what else is there.
        let others: f32 = docks.iter().filter(|o| o.rim == d.rim && o.island != Island::Apps).map(|o| length(st, sh, *ctx, o) + gap).sum();
        let all = edge_of(*ctx, d.rim);
        ctx.apps = fits(st, st.tasks_on(ctx.monitor).len(), 8.0 + bar::DIVIDER + bar::slot(), all.1 - all.0 - others);
        if st.cfg.bar.apps_most > 0 {
            ctx.apps = ctx.apps.min(st.cfg.bar.apps_most as usize);
        }
    }
    // What stands beside the row, at the same edge, takes room from it on both sides: the row stays in the middle.
    let own: Rim = st.cfg.bar.edge.into();
    let beside = |right: bool| -> f32 { docks.iter().filter(|d| d.rim == own && (d.at >= 0.5) == right).map(|d| length(st, sh, *ctx, d) + gap).sum() };
    let taken = beside(false).max(beside(true)) * 2.0;
    let mut items: Vec<_> = order.iter().filter(|i| !apart(**i)).map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed, or there is one layout only.
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Layout) || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (8.0 + bar::DIVIDER + bar::slot(), ctx.w - taken - MARGIN * 2.0 - others);
        if apart(Island::Apps) {
            if room >= 0.0 {
                break;
            }
            let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
            let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
            items.retain(|i| i.kind != out);
            continue;
        }
        ctx.apps = fits(st, n, least, room);
        // The user may want fewer at once, and the wheel for the rest.
        if st.cfg.bar.apps_most > 0 {
            ctx.apps = ctx.apps.min(st.cfg.bar.apps_most as usize);
        }
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, gap);
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, gap, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let near = margin(st);
    let line = if bottom { ctx.h - near - bar::PILL_H / 2.0 } else { near + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    let mut out: Vec<_> = placed.into_iter().map(place).collect();
    if !docks.is_empty() {
        let row = out.iter().map(|p| p.1).reduce(|a, b| rect(a.x, a.y, b.right() - a.x, a.h));
        docked(st, sh, *ctx, &docks, row, &mut out);
    }
    if let Some((i, s)) = grown {
        if let Some((d, p)) = docks.iter().find(|d| d.island == i).zip(out.iter_mut().find(|p| p.0 == i)) {
            p.1 = grown_at(*ctx, d, p.1, s);
            // Beside the apps, if there is room for it on that side.
            let apps = out.iter().find(|p| p.0 == Island::Apps).map(|p| p.1).filter(|_| !d.rim.side() && i != Island::Apps);
            if let (Some(a), Some(p)) = (apps, out.iter_mut().find(|p| p.0 == i)) {
                let r = p.1;
                if r.x < a.right() && a.x < r.right() && r.y < a.bottom() && a.y < r.bottom() {
                    let x = if r.cx() >= a.cx() { a.right() + gap } else { a.x - gap - r.w };
                    if x >= MARGIN && x + r.w <= ctx.w - MARGIN {
                        p.1.x = x.round();
                    }
                }
            }
        }
        // No closer to a neighbour than the islands are to each other.
        if let Some(r) = out.iter().find(|p| p.0 == i).map(|p| p.1).filter(|_| docks.iter().any(|d| d.island == i)) {
            let beside = |q: &&Rect| q.y < r.bottom() && r.y < q.bottom();
            let others = || out.iter().filter(|p| p.0 != i).map(|p| &p.1).filter(beside);
            let right = others().map(|q| q.x - r.right()).filter(|d| (0.0..gap).contains(d)).fold(gap, f32::min);
            let left = others().map(|q| r.x - q.right()).filter(|d| (0.0..gap).contains(d)).fold(gap, f32::min);
            let x = (r.x + (gap - left) - (gap - right)).clamp(MARGIN, (ctx.w - r.w - MARGIN).max(MARGIN));
            if let Some(p) = out.iter_mut().find(|p| p.0 == i) {
                p.1.x = x;
            }
        }
        // What it still lies over goes out of the way until it closes.
        if let Some(r) = out.iter().find(|p| p.0 == i).map(|p| p.1) {
            out.retain(|(o, q)| *o == i || q.x >= r.right() || q.right() <= r.x || q.y >= r.bottom() || q.bottom() <= r.y);
        }
    }
    out
}
/// An island apart from the row, turned into a panel: it stays at its edge, and grows away from the corner it is near.
fn grown_at(ctx: Ctx, d: &Dock, r: Rect, s: (f32, f32)) -> Rect {
    let x = match d.rim {
        Rim::Left => r.x,
        Rim::Right => r.right() - s.0,
        _ => r.x + (r.w - s.0) * d.at,
    };
    let y = match d.rim {
        Rim::Top => r.y,
        Rim::Bottom => r.bottom() - s.1,
        _ => r.y + (r.h - s.1) * d.at,
    };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)).round(), y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)).round(), s.0, s.1)
}
/// The corner on the right by the bar, for a notification in a window of its own.
pub fn corner(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    let r = room(st, ctx);
    stick(r, rect(0.0, 0.0, s.0, s.1), (1, if st.cfg.bar.edge == Edge::Bottom { 1 } else { -1 }))
}
/// The part of an edge where islands can be: the corners belong to the top and the bottom.
pub fn edge_of(ctx: Ctx, r: Rim) -> (f32, f32) {
    if r.side() {
        (STRIP + 4.0, ctx.h - STRIP - 4.0)
    } else {
        (MARGIN, ctx.w - MARGIN)
    }
}
/// How much of its edge an island takes.
fn length(st: &State, sh: &Shared, ctx: Ctx, d: &Dock) -> f32 {
    let (w, h) = bar::size(st, sh, ctx, d.island);
    if d.rim.side() {
        h
    } else {
        w
    }
}
/// The islands with a place of their own, where they were put, clear of each other and of the row.
fn docked(st: &State, sh: &Shared, ctx: Ctx, docks: &[Dock], row: Option<Rect>, out: &mut Vec<(Island, Rect)>) {
    let gap = crate::views::air(GAP);
    for rim in Rim::ALL.iter().copied() {
        let mut here: Vec<(&Dock, (f32, f32))> = docks.iter().filter(|d| d.rim == rim).map(|d| (d, bar::size(st, sh, ctx, d.island))).filter(|d| d.1 .0 > 0.0).collect();
        here.sort_by(|a, b| a.0.at.total_cmp(&b.0.at));
        let full = edge_of(ctx, rim);
        // The row, at its own edge, stands between what is on the left and what is on the right.
        let parts = match row.filter(|_| rim == st.cfg.bar.edge.into()) {
            Some(r) => {
                let right = here.split_off(here.partition_point(|d| d.0.at < 0.5));
                vec![(here, (full.0, r.x - gap)), (right, (r.right() + gap, full.1))]
            }
            None => vec![(here, full)],
        };
        for (list, room) in parts {
            let lens: Vec<_> = list.iter().map(|(d, s)| (if rim.side() { s.1 } else { s.0 }, d.at)).collect();
            for (x, (d, (w, h))) in along(&lens, full, room, gap).into_iter().zip(&list) {
                let near = if on_plate(st, d.island) { margin(st) } else { MARGIN };
                let r = match rim {
                    Rim::Left => rect(MARGIN, x, *w, *h),
                    Rim::Right => rect(ctx.w - MARGIN - w, x, *w, *h),
                    Rim::Top => rect(x, near, *w, *h),
                    Rim::Bottom => rect(x, ctx.h - near - h, *w, *h),
                };
                out.push((d.island, r));
            }
        }
    }
}
/// Which edge something on the bar, or on an island apart from it, belongs to.
pub fn rim_at(st: &State, ctx: Ctx, from: Rect) -> Rim {
    let own: Rim = st.cfg.bar.edge.into();
    let (x, y) = (from.cx(), from.cy());
    let near = |r: Rim| match r {
        Rim::Bottom => y > ctx.h - STRIP,
        Rim::Top => y < STRIP,
        Rim::Left => x < STRIP + 30.0,
        Rim::Right => x > ctx.w - STRIP - 30.0,
    };
    if near(own) {
        return own;
    }
    let here = st.order_on(ctx.monitor);
    st.cfg.bar.docks.iter().filter(|d| here.contains(&d.island)).map(|d| d.rim).find(|r| near(*r)).unwrap_or(own)
}
/// The point of a panel that stays while it grows: the middle of the side towards its edge.
pub fn anchor(r: Rim) -> (f32, f32) {
    match r {
        Rim::Bottom => (0.5, 1.0),
        Rim::Top => (0.5, 0.0),
        Rim::Left => (0.0, 0.5),
        Rim::Right => (1.0, 0.5),
    }
}
/// Beside an island at the left or the right.
fn beside(ctx: Ctx, rim: Rim, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = if rim == Rim::Left { from.right().max(MARGIN + bar::H - 4.0) + gap } else { from.x.min(ctx.w - MARGIN - bar::H + 4.0) - gap - s.0 };
    let y = (from.cy() - s.1 / 2.0).clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN));
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)).round(), y.round(), s.0, s.1)
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 8.0 };
    let rim = rim_at(st, ctx, from);
    if rim.side() {
        let s = (size.0.min(ctx.w - 2.0 * MARGIN - bar::H - 20.0).max(1.0), size.1.min(ctx.h - 2.0 * MARGIN).max(1.0));
        return beside(ctx, rim, from, s, 14.0);
    }
    let inset = MARGIN + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if rim == Rim::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let rim = rim_at(st, ctx, from);
    if rim.side() {
        return beside(ctx, rim, from, s, gap);
    }
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if rim == Rim::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// To the right of `from`, or to the left where there is no room: what is above and below stays in sight.
pub fn next_to(ctx: Ctx, from: Rect, s: (f32, f32)) -> Rect {
    let most = (ctx.w - s.0 - MARGIN).max(MARGIN);
    let (right, left) = (from.right() + 10.0, from.x - 10.0 - s.0);
    let x = if right <= most || left < MARGIN { right } else { left };
    rect(x.clamp(MARGIN, most), from.y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

/// The part of the screen the settings window moves in, and fills when it is made big: all but the bar.
pub fn room(st: &State, ctx: Ctx) -> Rect {
    let m = MARGIN * 1.5;
    let top = if st.cfg.bar.edge == Edge::Bottom { m } else { STRIP + m };
    rect(m, top, (ctx.w - 2.0 * m).max(1.0), (ctx.h - STRIP - 2.0 * m).max(1.0))
}
/// The settings window: filling the room, where it is being dragged, where it was left, or in the middle.
pub fn settings(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    let room = room(st, ctx);
    if st.cfg.general.settings_big {
        return rect(room.x, room.y, s.0, s.1);
    }
    if let Some((x, y)) = st.settings_moving {
        let r = keep_in(room, rect(x, y, s.0, s.1));
        return stick(room, r, near(room, r, SNAP));
    }
    let g = &st.cfg.general;
    if g.settings_x < 0.0 || g.settings_y < 0.0 {
        return middle(ctx, s);
    }
    let x = room.x + (room.w - s.0).max(0.0) * g.settings_x;
    let y = room.y + (room.h - s.1).max(0.0) * g.settings_y;
    rect(x.round(), y.round(), s.0, s.1)
}
/// How near an edge a window has to come to hold on to it.
pub const SNAP: f32 = 24.0;
/// The edges of the room a window is this near to, the nearer of two across from each other.
pub fn near(room: Rect, r: Rect, within: f32) -> (i8, i8) {
    let side = |low: f32, high: f32| match (low.abs(), high.abs()) {
        (a, b) if a <= within && a <= b => -1,
        (_, b) if b <= within => 1,
        _ => 0,
    };
    (side(r.x - room.x, room.right() - r.right()), side(r.y - room.y, room.bottom() - r.bottom()))
}
/// A window kept in its room, and at the edges it holds on to.
pub fn stick(room: Rect, r: Rect, stuck: (i8, i8)) -> Rect {
    let far = |k: i8, at: f32| match k {
        -1 => f32::MIN,
        1 => f32::MAX,
        _ => at,
    };
    keep_in(room, rect(far(stuck.0, r.x), far(stuck.1, r.y), r.w, r.h))
}
/// A panel pulled away from the bar.
pub fn loose(st: &State, ctx: Ctx, l: &crate::loose::Loose, s: (f32, f32)) -> Rect {
    stick(room(st, ctx), rect(l.at.0, l.at.1, s.0, s.1), l.stuck)
}
/// A window whose edges are dragged by `dx`, `dy`: the edges across from them stay, and it keeps to its room.
/// `held`: whether it is the left, the right, the top or the bottom one.
pub fn stretch(room: Rect, r: Rect, held: [bool; 4], (dx, dy): (f32, f32), least: (f32, f32), most: (f32, f32)) -> Rect {
    let along = |from: f32, len: f32, start: f32, end: f32, low: bool, high: bool, d: f32, least: f32, most: f32| {
        let (want, free) = match (low, high) {
            (true, _) => (len - d, from + len - start),
            (_, true) => (len + d, end - from),
            _ => return (from, len),
        };
        let len2 = want.min(free).min(most).max(least).round();
        (if low { from + len - len2 } else { from }, len2)
    };
    let (x, w) = along(r.x, r.w, room.x, room.right(), held[0], held[1], dx, least.0, most.0);
    let (y, h) = along(r.y, r.h, room.y, room.bottom(), held[2], held[3], dy, least.1, most.1);
    rect(x, y, w, h)
}
/// A window moved as far as it can go towards where it was put, and no further.
pub fn keep_in(room: Rect, r: Rect) -> Rect {
    let x = r.x.clamp(room.x, (room.right() - r.w).max(room.x));
    let y = r.y.clamp(room.y, (room.bottom() - r.h).max(room.y));
    rect(x.round(), y.round(), r.w, r.h)
}
/// How far across and down the room a window stands, 0 to 1: a screen of another size keeps it in the same place.
pub fn share_of(room: Rect, r: Rect) -> (f32, f32) {
    let r = keep_in(room, r);
    let part = |at: f32, free: f32| if free > 0.5 { (at / free).clamp(0.0, 1.0) } else { 0.5 };
    (part(r.x - room.x, room.w - r.w), part(r.y - room.y, room.h - r.h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    #[test]
    fn the_three_dots_have_room() {
        let mut st = screen(1920.0, 1080.0).1;
        let (least, room) = (10.0, 10.0 + bar::slot() * 5.0);
        assert_eq!((fits(&st, 5, least, room), fits(&st, 6, least, room)), (5, 4));
        st.cfg.bar.hidden_apps = vec!["a".into()];
        assert_eq!((fits(&st, 4, least, room), fits(&st, 5, least, room), fits(&st, 6, least, room)), (4, 4, 4));
    }
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        (Ctx { apps: 0, monitor: 0, w, h, loose: false }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn a_window_holds_on_to_what_it_comes_near() {
        let room = rect(12.0, 12.0, 1000.0, 700.0);
        let at = |x: f32, y: f32| rect(x, y, 300.0, 200.0);
        assert_eq!(near(room, at(400.0, 300.0), SNAP), (0, 0));
        assert_eq!(near(room, at(30.0, 300.0), SNAP), (-1, 0));
        assert_eq!(near(room, at(700.0, 500.0), SNAP), (1, 1));
        // In the corner it stays there when it grows or the screen is another one.
        let r = stick(room, at(700.0, 500.0), (1, 1));
        assert_eq!((r.right(), r.bottom()), (1012.0, 712.0));
        let big = stick(rect(12.0, 12.0, 1800.0, 900.0), rect(r.x, r.y, 500.0, 400.0), (1, 1));
        assert_eq!((big.right(), big.bottom()), (1812.0, 912.0));
        // Free, it stays where it is, but never leaves the screen.
        assert_eq!(stick(room, at(400.0, 300.0), (0, 0)), at(400.0, 300.0));
        assert_eq!(stick(room, at(-500.0, 9000.0), (0, 0)), at(12.0, 512.0));
        // As wide as the room, it is at the left.
        assert_eq!(near(room, rect(12.0, 300.0, 1000.0, 200.0), SNAP), (-1, 0));
    }
    #[test]
    fn a_window_grows_from_the_edge_that_is_held() {
        let (room, r) = (rect(10.0, 10.0, 1000.0, 700.0), rect(300.0, 200.0, 400.0, 300.0));
        let go = |held, d| stretch(room, r, held, d, (350.0, 250.0), (900.0, 600.0));
        assert_eq!(go([true, false, true, false], (-50.0, -20.0)), rect(250.0, 180.0, 450.0, 320.0));
        assert_eq!(go([false, true, false, true], (50.0, 20.0)), rect(300.0, 200.0, 450.0, 320.0));
        // Not past the room, nor smaller than it can be; the other side does not move.
        assert_eq!(go([true, false, false, false], (-900.0, 0.0)), rect(10.0, 200.0, 690.0, 300.0));
        assert_eq!(go([true, false, false, false], (900.0, 0.0)), rect(350.0, 200.0, 350.0, 300.0));
        assert_eq!(go([false, false, false, true], (0.0, 900.0)), rect(300.0, 200.0, 400.0, 510.0));
    }
    #[test]
    fn the_settings_stay_where_they_were_left_on_any_screen() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let s = (880.0, 620.0);
        // Never moved: in the middle, as before.
        assert_eq!(settings(&st, ctx, s), middle(ctx, s));
        let area = room(&st, ctx);
        // Dragged against the top left corner and past it.
        st.settings_moving = Some((-300.0, -300.0));
        let r = settings(&st, ctx, s);
        assert_eq!((r.x, r.y), (area.x, area.y));
        // Past the bottom right: it stops above the bar.
        st.settings_moving = Some((5000.0, 5000.0));
        let r = settings(&st, ctx, s);
        assert_eq!((r.right(), r.bottom()), (area.right(), area.bottom()));
        assert!(r.bottom() <= ctx.h - STRIP);
        // Let go a third of the way across: a bigger screen keeps it a third of the way across.
        let at = rect(area.x + (area.w - s.0) / 3.0, area.y, s.0, s.1);
        (st.cfg.general.settings_x, st.cfg.general.settings_y) = share_of(area, at);
        st.settings_moving = None;
        let r = settings(&st, ctx, s);
        assert!((r.x - at.x).abs() <= 0.5 && (r.y - at.y).abs() <= 0.5);
        let (big, _) = screen(3840.0, 2160.0);
        let wide = settings(&st, big, s);
        let far = room(&st, big);
        assert!(((wide.x - far.x) / (far.w - s.0) - 1.0 / 3.0).abs() < 0.01);
        // Made big: the whole room, whatever it was dragged to.
        st.cfg.general.settings_big = true;
        let s = crate::views::size(&st, &shared(), ctx, &crate::state::What::Settings(crate::state::Page::General));
        assert_eq!(settings(&st, ctx, s), area);
        // With the bar on top, the room starts under it.
        st.cfg.bar.edge = Edge::Top;
        assert!(room(&st, ctx).y >= STRIP);
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn an_island_of_one_icon_is_round() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        for i in Island::ALL.iter().copied().filter(|i| !matches!(i, Island::System | Island::Layout | Island::Ai)) {
            if st.cfg.worded(i).is_some() {
                st.cfg.word(i, false);
                assert_eq!(bar::size(&st, &sh, ctx, i), (bar::H, bar::H), "{i:?}");
                st.cfg.word(i, true);
                assert!(bar::size(&st, &sh, ctx, i).0 > bar::H, "{i:?}");
            }
        }
    }

    #[test]
    fn the_pill_is_as_long_as_the_last_song() {
        use smooth_core::config::PillSize;
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let mut long = |song: &str, size: PillSize| {
            st.last_song = Some((song.into(), String::new()));
            st.cfg.bar.pill = size;
            bar::size(&st, &sh, ctx, Island::Pill).0
        };
        let name = "A song with a name that goes on and on, longer than any pill there is";
        let [short, medium, longest] = [PillSize::Short, PillSize::Medium, PillSize::Long].map(|s| long(name, s));
        assert!(short < medium && medium < longest, "{short} {medium} {longest}");
        assert!(longest <= 1920.0 / 6.0, "never huge");
        assert!(long("Blinding Lights, live", PillSize::Long) < longest, "a short name does not fill the longest");
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn an_island_apart_from_the_row_grows_at_its_edge() {
        let sh = shared();
        for rim in Rim::ALL {
            for at in [0.0, 0.3, 0.87, 1.0] {
                let (mut ctx, mut st) = screen(1920.0, 1080.0);
                st.cfg.bar.put(Island::Pill, *rim, at);
                st.cfg.bar.put(Island::Weather, *rim, at);
                let was = islands(&st, &sh, &mut ctx, None).iter().find(|p| p.0 == Island::Pill).unwrap().1;
                let s = (836.0, 580.0);
                let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, s)));
                let r = v.iter().find(|p| p.0 == Island::Pill).unwrap().1;
                assert_eq!((r.w, r.h), s, "{rim:?} {at}");
                assert!(r.x >= 0.0 && r.right() <= 1920.0 && r.y >= 0.0 && r.bottom() <= 1080.0, "{r:?} {rim:?} {at}");
                match rim {
                    Rim::Bottom => assert_eq!(r.bottom().round(), was.bottom().round()),
                    Rim::Top => assert_eq!(r.y.round(), was.y.round()),
                    Rim::Left => assert_eq!(r.x.round(), was.x.round()),
                    Rim::Right => assert_eq!(r.right().round(), was.right().round()),
                }
            }
        }
    }
    #[test]
    fn islands_go_to_any_edge_and_meet_nobody() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0)] {
            let (mut ctx, mut st) = screen(w, h);
            st.tasks = (0..30).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![], pinned: true }).collect();
            for rim in Rim::ALL {
                for at in [0.0, 0.3, 0.5, 1.0] {
                    st.cfg.bar.docks.clear();
                    st.cfg.bar.put(Island::Weather, *rim, at);
                    st.cfg.bar.put(Island::Cpu, *rim, at);
                    st.cfg.bar.put(Island::Apps, Rim::Right, 0.5);
                    let v = islands(&st, &sh, &mut ctx, None);
                    assert!(ctx.apps > 5, "{}", ctx.apps);
                    for (n, (i, r)) in v.iter().enumerate() {
                        assert!(r.x >= MARGIN - 0.5 && r.right() <= w - MARGIN + 0.5 && r.y >= MARGIN - 0.5 && r.bottom() <= h - MARGIN + 0.5, "{i:?} {r:?} {rim:?} {at}");
                        for (j, q) in &v[n + 1..] {
                            assert!(r.right() <= q.x || q.right() <= r.x || r.bottom() <= q.y || q.bottom() <= r.y, "{i:?} {r:?} over {j:?} {q:?}, {rim:?} {at}");
                        }
                        // What opens from it stands beside it.
                        let p = popover(&st, ctx, *r, (384.0, 500.0));
                        assert!(p.x >= MARGIN && p.right() <= w - MARGIN && p.y >= MARGIN && p.bottom() <= h - MARGIN);
                        assert!(r.right() <= p.x || p.right() <= r.x || r.bottom() <= p.y || p.bottom() <= r.y, "{i:?} {r:?} under {p:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn a_plate_reaches_the_edge() {
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            st.cfg.bar.edge = edge;
            st.cfg.bar.stand = Stand::Islands;
            let all = islands(&st, &sh, &mut ctx, None);
            assert!(plate(&st, ctx, &all).is_none());
            for stand in [Stand::Dock, Stand::Strip] {
                st.cfg.bar.stand = stand;
                let all = islands(&st, &sh, &mut ctx, None);
                let p = plate(&st, ctx, &all).unwrap();
                assert!(if edge == Edge::Bottom { p.bottom() == ctx.h } else { p.y == 0.0 });
                assert!(stand == Stand::Dock || (p.x, p.w) == (0.0, ctx.w));
                assert!(all.iter().all(|(_, r)| r.x >= p.x && r.right() <= p.right() && r.y >= p.y && r.bottom() <= p.bottom()), "{edge:?} {stand:?}");
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 8.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn the_wheel_goes_through_the_apps_and_no_further() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.tasks = (0..9).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![], pinned: true }).collect();
        islands(&st, &sh, &mut ctx, None);
        assert_eq!(bar::apps_seen(&st, ctx, 9), 0..9);
        st.cfg.bar.apps_most = 4;
        islands(&st, &sh, &mut ctx, None);
        let wide = bar::size(&st, &sh, ctx, Island::Apps).0;
        for (from, seen) in [(0, 0..4), (3, 3..7), (5, 5..9), (50, 5..9)] {
            st.apps_from.insert(ctx.monitor, from);
            assert_eq!(bar::apps_seen(&st, ctx, 9), seen);
            // The island keeps its width all the way.
            assert_eq!(bar::size(&st, &sh, ctx, Island::Apps).0, wide);
        }
        // Apps that were closed leave no gap at the end.
        assert_eq!(bar::apps_seen(&st, ctx, 6), 2..6);
        assert_eq!(bar::apps_seen(&st, ctx, 2), 0..2);
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
