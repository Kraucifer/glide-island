//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{AppsFit, Bar, Dock, Edge, Island, Rim, Stand};
use smooth_core::layout::{along_together, fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;
/// The same at the left or the right, for islands that stand upright.
pub const SIDE: f32 = bar::H + MARGIN * 2.0 - 4.0;

/// Between the islands and the rim of the plate they lie on.
const PLATE: f32 = 4.0;
/// Between a dock and the edge of the screen: it floats, as the islands do.
const FLOAT: f32 = 6.0;
/// Between the islands of a dock: a thin line stands there instead of an empty gap.
const TIGHT: f32 = 4.0;

/// How high the plate is.
const PLATE_H: f32 = bar::PILL_H + 2.0 * PLATE;

/// How far from its edge the bar is.
fn margin(st: &State) -> f32 {
    match st.cfg.bar.stand {
        Stand::Islands => MARGIN,
        Stand::Dock => FLOAT + PLATE,
        Stand::Strip => PLATE,
    }
}
/// The strip kept free for the bar as it stands.
pub fn strip(st: &State) -> f32 {
    match st.cfg.bar.stand {
        Stand::Islands => STRIP,
        Stand::Dock => PLATE_H + FLOAT + 4.0,
        Stand::Strip => PLATE_H,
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
/// The plate behind the islands: that of a dock floats, a strip fills its edge.
pub fn plate(st: &State, ctx: Ctx, places: &[(Island, Rect)]) -> Option<Rect> {
    let row = places.iter().filter(|p| on_plate(st, p.0)).map(|p| p.1).reduce(|a, b| rect(a.x.min(b.x), a.y, a.right().max(b.right()) - a.x.min(b.x), a.h));
    let (x, w) = match st.cfg.bar.stand {
        Stand::Islands => return None,
        Stand::Dock => row.map(|r| (r.x - PLATE, r.w + 2.0 * PLATE))?,
        Stand::Strip => (0.0, ctx.w),
    };
    let from = margin(st) - PLATE;
    Some(rect(x, if st.cfg.bar.edge == Edge::Bottom { ctx.h - from - PLATE_H } else { from }, w, PLATE_H))
}
/// The glass of the plate and its corners: that of a strip goes on past the screen, so that it seems to come out of the edge.
pub fn plate_glass(st: &State, r: Rect) -> (Rect, f32) {
    const PAST: f32 = 40.0;
    if st.cfg.bar.stand == Stand::Dock {
        return (r, crate::views::radius(&crate::state::What::Island(Island::Apps), r.h));
    }
    let y = if st.cfg.bar.edge == Edge::Bottom { r.y } else { r.y - PAST };
    (rect(r.x - PAST, y, r.w + 2.0 * PAST, r.h + PAST), 0.0)
}
/// The thin lines between the islands of a dock.
pub fn seams(st: &State, places: &[(Island, Rect)]) -> Vec<Rect> {
    if st.cfg.bar.stand != Stand::Dock {
        return vec![];
    }
    let mut all: Vec<Rect> = places.iter().filter(|p| on_plate(st, p.0) && p.1.h <= bar::PILL_H + 1.0).map(|p| p.1).collect();
    all.sort_by(|a, b| a.x.total_cmp(&b.x));
    // One that spreads over its neighbours for a moment has no line beside it.
    let near = all.windows(2).filter(|w| (0.0..=2.0 * TIGHT).contains(&(w[1].x - w[0].right())));
    near.map(|w| rect((w[0].right() + w[1].x) / 2.0 - 0.75, w[0].cy() - 10.0, 1.5, 20.0)).collect()
}

/// The least part of their size the icons shrink to when there are many.
const SMALLEST: f32 = 0.6;
/// How near an island may stand to its neighbour, or to the end of its edge, without touching it.
const MAGNET: f32 = 22.0;

/// Keeps for a screen how large the icons are, and what room is left beside them.
fn note_row(st: &State, monitor: isize, tasks: &[smooth_core::tasks::Task], (n, k): (usize, f32), least: f32, room: f32) {
    let dots = n < tasks.len() || !st.cfg.bar.hidden_apps.is_empty();
    let used = least + bar::dividers(st, tasks) + (n + dots as usize) as f32 * bar::slot() * k;
    st.spare.borrow_mut().insert(monitor, room - used);
    st.tight.borrow_mut().insert(monitor, k);
}

/// How many of the programs of a screen fit, and how large they are then: a part of the usual size. The three dots for
/// those put away take a place too.
fn fits(st: &State, tasks: &[smooth_core::tasks::Task], least: f32, room: f32) -> (usize, f32) {
    let (b, n) = (&st.cfg.bar, tasks.len());
    let shrink = b.apps_fit == AppsFit::Shrink;
    let most = match b.apps_most {
        0 if shrink => 40,
        0 => Bar::APPS_MOST,
        n => n as usize,
    };
    let room = room - bar::dividers(st, tasks);
    let dots = !b.hidden_apps.is_empty() as usize;
    let slot = bar::slot();
    let k = if shrink {
        let places = n.min(most) + (dots == 1 || n > most) as usize;
        // In whole steps, so that a neighbour a little wider than before does not change them all.
        (((room - least) / places.max(1) as f32 / 2.0).floor() * 2.0 / slot).clamp(SMALLEST, 1.0)
    } else {
        1.0
    };
    (fit_apps(n + dots, slot * k, least, room).min(n).min(most), k)
}

/// Makes the pill as much shorter as the programs lack in `room`, and says how much it gave.
fn slim(st: &State, sh: &Shared, ctx: &mut Ctx, tasks: &[smooth_core::tasks::Task], least: f32, room: f32) -> f32 {
    let b = &st.cfg.bar;
    let most = if b.apps_most == 0 { Bar::APPS_MOST } else { b.apps_most as usize };
    let dots = tasks.len() > most || !b.hidden_apps.is_empty();
    let need = least + bar::dividers(st, tasks) + (tasks.len().min(most) + dots as usize) as f32 * bar::slot() - room;
    let whole = bar::size(st, sh, *ctx, Island::Pill).0;
    let mut gave = 0.0;
    // What it says may be shorter than the most it can be, so it is tried until there is enough.
    while gave < need && ctx.slim < SLIMMEST {
        ctx.slim = (ctx.slim + (need - gave).max(4.0)).min(SLIMMEST);
        gave = whole - bar::size(st, sh, *ctx, Island::Pill).0;
    }
    gave
}
/// The most the pill gives up of what it says.
const SLIMMEST: f32 = 180.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    crate::views::set_shape(&st.cfg);
    let gap = if st.cfg.bar.stand == Stand::Dock { TIGHT } else { crate::views::air(GAP) };
    let order = &st.order_on(ctx.monitor);
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let docks: Vec<Dock> = st.cfg.bar.docks.iter().filter(|d| order.contains(&d.island)).copied().collect();
    let apart = |i: Island| docks.iter().any(|d| d.island == i);
    let own: Rim = st.cfg.bar.edge.into();
    ctx.slim = 0.0;
    if let Some(d) = docks.iter().find(|d| d.island == Island::Apps) {
        // Apps with a place of their own have that edge for themselves, but for what else is there.
        let others: f32 = docks.iter().filter(|o| o.rim == d.rim && o.island != Island::Apps).map(|o| length(st, sh, *ctx, o) + gap).sum();
        // So does the row, at the edge it is at.
        let inline: f32 = order.iter().filter(|i| d.rim == own && !apart(**i)).map(|i| bar::size(st, sh, *ctx, *i).0).filter(|w| *w > 0.0).map(|w| w + gap).sum();
        let all = edge_of(*ctx, d.rim);
        let (tasks, least, mut room) = (st.tasks_on(ctx.monitor), 8.0 + bar::DIVIDER + bar::slot(), all.1 - all.0 - others - inline);
        if order.contains(&Island::Pill) && docks.iter().find(|p| p.island == Island::Pill).map_or(own, |p| p.rim) == d.rim && !d.rim.side() {
            room += slim(st, sh, ctx, &tasks, least, room);
        }
        let row = fits(st, &tasks, least, room);
        ctx.apps = row.0;
        note_row(st, ctx.monitor, &tasks, row, least, room);
    }
    // What stands beside the row, at the same edge, takes room from it. The row stays in the middle while it can.
    if !apart(Island::Apps) && order.contains(&Island::Apps) && order.contains(&Island::Pill) && docks.iter().find(|p| p.island == Island::Pill).is_none_or(|p| p.rim == own) {
        let row: f32 = order.iter().filter(|i| !apart(**i) && **i != Island::Apps).map(|i| bar::size(st, sh, *ctx, *i).0).filter(|w| *w > 0.0).map(|w| w + gap).sum();
        let others: f32 = docks.iter().filter(|d| d.rim == own).map(|d| length(st, sh, *ctx, d) + gap).sum();
        slim(st, sh, ctx, &st.tasks_on(ctx.monitor), 8.0 + bar::DIVIDER + bar::slot(), ctx.w - MARGIN * 2.0 - row - others);
    }
    let beside = |right: bool| -> f32 { docks.iter().filter(|d| d.rim == own && (d.at >= 0.5) == right).map(|d| length(st, sh, *ctx, d) + gap).sum() };
    let (left, right) = (beside(false), beside(true));
    let taken = left + right;
    let mut items: Vec<_> = order.iter().filter(|i| !apart(**i)).map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed, or there is one layout only.
    items.retain(|i| !(i.kind.tray() || matches!(i.kind, Island::Layout | Island::Clip)) && i.kind.note().is_none() || i.w > 0.0);
    // The apps take what the others leave.
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (8.0 + bar::DIVIDER + bar::slot(), ctx.w - taken - MARGIN * 2.0 - others);
        if apart(Island::Apps) {
            // One gap fewer than there are islands: the last one has nothing after it. The programs and the pill have
            // given way by just as much as was needed, so a gap too many would leave no room for what they gave way to.
            if room + gap >= -0.5 {
                break;
            }
            // The icons of the tray were pinned one by one: they never go.
            let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
            let Some(out) = items.iter().filter(|i| !i.kind.fixed() && !i.kind.tray()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
            items.retain(|i| i.kind != out);
            continue;
        }
        // The user may want fewer at once, and the wheel for the rest.
        let row = fits(st, &tasks, least, room);
        ctx.apps = row.0;
        note_row(st, ctx.monitor, &tasks, row, least, room);
        if ctx.apps >= n.min((st.cfg.bar.apps_wide as usize).max(4)) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first. The icons of the
        // tray were pinned one by one, so they go only when there is no room at all.
        let far = |i: &Item<Island>| (!i.kind.tray(), order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid));
        if room >= least && items.iter().all(|i| i.kind.fixed() || i.kind.tray()) {
            break;
        }
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, gap);
    // Out of the middle only as far as the longer side beside it asks for.
    if let (Some(a), Some(b)) = (placed.first().map(|p| p.x), placed.last().map(|p| p.x + p.w)) {
        let by = (ctx.w - MARGIN - right - b).min(0.0).max(MARGIN + left - a).round();
        if by != 0.0 && b - a <= ctx.w - taken - 2.0 * MARGIN + 1.0 {
            placed.iter_mut().for_each(|p| p.x += by);
        }
    }
    // A little more, where that closes a small gap to what stands beside it.
    if let (Some(a), Some(b)) = (placed.first().map(|p| p.x), placed.last().map(|p| p.x + p.w)) {
        // The small gaps on the left and on the right of the row, were it moved by `by`.
        let gaps = |by: f32| {
            let mut near = vec![];
            docked(st, sh, *ctx, &docks, Some(rect(a + by, 0.0, b - a, bar::H)), &mut near);
            let mut all: Vec<_> = near.iter().filter(|p| st.cfg.bar.rim(p.0) == own).map(|p| (p.1.x, p.1.right())).collect();
            all.push((a + by, b + by));
            all.sort_by(|p, q| p.0.total_cmp(&q.0));
            let small = all.windows(2).map(|w| (w[0].0 < a + by, w[1].0 - w[0].1 - gap)).filter(|g| g.1 > 0.5 && g.1 < MAGNET);
            small.collect::<Vec<_>>()
        };
        let mut by = 0.0;
        let mut left = gaps(by);
        for _ in 0..4 {
            let Some((before, d)) = left.first().copied() else { break };
            let next = if before { by - d } else { by + d };
            let then = gaps(next);
            if then.len() >= left.len() {
                break;
            }
            (by, left) = (next, then);
        }
        placed.iter_mut().for_each(|p| p.x += by);
    }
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
    } else {
        let there = out.iter().filter(|p| if bottom { p.1.bottom() > ctx.h - STRIP } else { p.1.y < STRIP });
        let whole = st.cfg.bar.stand == Stand::Strip;
        let taken = if whole { (0.0, ctx.w) } else { there.fold((f32::MAX, f32::MIN), |t, p| (t.0.min(p.1.x), t.1.max(p.1.right()))) };
        st.taken.borrow_mut().insert(ctx.monitor, taken);
    }
    // What the pill says for a moment may take more than its place. It lies over its neighbours then: nothing that comes and
    // goes in it moves them.
    if let Some((_, r)) = out.iter_mut().find(|p| p.0 == Island::Pill && grown.is_none_or(|g| g.0 != Island::Pill)) {
        let w = bar::pill_spread(sh, st, ctx.slim);
        if w > r.w + 1.0 {
            let at = docks.iter().find(|d| d.island == Island::Pill).map_or(0.5, |d| match d.rim {
                Rim::Left => 0.0,
                Rim::Right => 1.0,
                _ => d.at,
            });
            let x = (r.x + (r.w - w) * at).round().clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
            *r = rect(x, r.y, w, r.h);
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
            let hang: Vec<_> = list.iter().map(|(d, _)| (d.to_prev, d.to_next)).collect();
            let mut places = along_together(&lens, &hang, full, room, gap);
            smooth_core::layout::settle(&mut places, &lens.iter().map(|l| l.0).collect::<Vec<_>>(), room, gap, MAGNET);
            for (x, (d, (w, h))) in places.into_iter().zip(&list) {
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
/// The islands apart from the row as they stand on a screen: each wishes to be where it is, and hangs on what it touches.
/// Without this one that was only pushed aside would slide back as soon as it can.
pub fn as_they_stand(st: &State, ctx: Ctx, places: &[(Island, Rect)]) -> Vec<Dock> {
    let gap = crate::views::air(GAP);
    let own: Rim = st.cfg.bar.edge.into();
    let place = |i: Island| places.iter().find(|p| p.0 == i).map(|p| p.1);
    let row = places.iter().filter(|p| st.cfg.bar.dock(p.0).is_none()).map(|p| (p.1.x, p.1.right())).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
    let mut docks = st.cfg.bar.docks.clone();
    for d in &mut docks {
        let Some(r) = place(d.island) else { continue };
        let span = |r: Rect| if d.rim.side() { (r.y, r.bottom()) } else { (r.x, r.right()) };
        let (a, b) = span(r);
        let (from, to) = edge_of(ctx, d.rim);
        d.at = ((a - from) / (to - from - (b - a)).max(1.0)).clamp(0.0, 1.0);
        let row = row.filter(|_| d.rim == own);
        if let Some(row) = row {
            d.at = beside_row(d.at, a + b > row.0 + row.1);
        }
        let others = st.cfg.bar.docks.iter().filter(|o| o.rim == d.rim && o.island != d.island).filter_map(|o| place(o.island)).map(span).chain(row);
        let others: Vec<_> = others.collect();
        // Rounded places may be a pixel off.
        d.to_prev = a - from <= 1.0 || others.iter().any(|o| (a - gap - o.1).abs() <= 1.5);
        d.to_next = to - b <= 1.0 || others.iter().any(|o| (o.0 - gap - b).abs() <= 1.5);
    }
    docks
}
/// The line that shows where a carried island will be: between the two that will make room for it, or, where there is
/// room already, along the whole of its place. `after` is how all of them will stand, `still` how the others do now.
pub fn landing(land: Rect, after: &[(Island, Rect)], still: &[(Island, Rect)], rim: Rim) -> Rect {
    const LINE: f32 = 3.0;
    let side = rim.side();
    let span = |r: Rect| if side { (r.y, r.bottom()) } else { (r.x, r.right()) };
    let across = |r: Rect| if side { (r.x, r.right()) } else { (r.y, r.bottom()) };
    let meet = |a: (f32, f32), b: (f32, f32)| a.0 + 2.0 < b.1 && b.0 + 2.0 < a.1;
    let mid = |r: Rect| (span(r).0 + span(r).1) / 2.0;
    let near: Vec<(f32, (f32, f32))> = still.iter().filter(|s| meet(across(s.1), across(land))).filter_map(|s| Some((mid(after.iter().find(|a| a.0 == s.0)?.1), span(s.1)))).collect();
    let ((a, b), (c, d)) = (span(land), across(land));
    if !near.iter().any(|n| meet(n.1, (a, b))) {
        let e = if matches!(rim, Rim::Bottom | Rim::Right) { d - LINE - 1.0 } else { c + 1.0 };
        let (from, len) = (a + 12.0, (b - a - 24.0).max(LINE));
        return if side { rect(e, from, LINE, len) } else { rect(from, e, len, LINE) };
    }
    let gap = crate::views::air(GAP) / 2.0;
    let before = near.iter().filter(|n| n.0 <= mid(land)).map(|n| n.1 .1).reduce(f32::max);
    let next = near.iter().filter(|n| n.0 > mid(land)).map(|n| n.1 .0).reduce(f32::min);
    let at = match (before, next) {
        (Some(p), Some(n)) => (p + n) / 2.0,
        (Some(p), None) => p + gap,
        (None, Some(n)) => n - gap,
        (None, None) => mid(land),
    } - LINE / 2.0;
    if side {
        rect(c + 4.0, at, d - c - 8.0, LINE)
    } else {
        rect(at, c + 4.0, LINE, d - c - 8.0)
    }
}
/// What stands beside the row is on the side its place says: before the middle, or after it.
pub fn beside_row(at: f32, right: bool) -> f32 {
    if right {
        at.max(0.5)
    } else {
        at.min(0.4999)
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
/// Beside the window `w`, as high as the row `from` of it; where neither side has the room, under the row or over it.
pub fn by_window(ctx: Ctx, w: Rect, from: Rect, s: (f32, f32)) -> Rect {
    if w.right() + 10.0 + s.0 + MARGIN <= ctx.w || w.x - 10.0 - s.0 >= MARGIN {
        return next_to(ctx, rect(w.x, from.cy() - s.1 / 2.0, w.w, from.h), s);
    }
    let y = if from.bottom() + 8.0 + s.1 + MARGIN <= ctx.h { from.bottom() + 8.0 } else { from.y - 8.0 - s.1 };
    rect((from.right() - s.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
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
/// Over a menu of another program that is open at `of`, so that both can be seen; under it where there is no room above.
pub fn over(ctx: Ctx, of: Rect, s: (f32, f32)) -> Rect {
    let most = (ctx.h - s.1 - MARGIN).max(MARGIN);
    let (up, down) = (of.y - 6.0 - s.1, of.bottom() + 6.0);
    let x = of.x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    if up < MARGIN && down > most {
        return next_to(ctx, of, s);
    }
    rect(x.round(), if up >= MARGIN { up } else { down }.round(), s.0, s.1)
}
/// The list that belongs to the line `of` of a menu: to its right, or to its left where there is no room.
pub fn next_list(ctx: Ctx, of: Rect, s: (f32, f32)) -> Rect {
    let x = if of.right() + 6.0 + s.0 <= ctx.w - MARGIN { of.right() + 6.0 } else { of.x - 6.0 - s.0 };
    rect(x.max(MARGIN).round(), (of.y - 8.0).clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)).round(), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

/// The part of the screen the settings window moves in, and fills when it is made big: all but the bar.
pub fn room(st: &State, ctx: Ctx) -> Rect {
    let m = MARGIN;
    let top = if st.cfg.bar.edge == Edge::Bottom { m } else { STRIP + m };
    rect(m, top, (ctx.w - 2.0 * m).max(1.0), (ctx.h - STRIP - 2.0 * m).max(1.0))
}
/// The room for a window that stands at `r`: beside the islands, not only above them, it reaches the very corner.
pub fn room_at(st: &State, ctx: Ctx, r: Rect) -> Rect {
    let room = room(st, ctx);
    let x = keep_in(room, r).x;
    match st.taken.borrow().get(&ctx.monitor) {
        Some((from, to)) if x + r.w + GAP <= *from || x - GAP >= *to => rect(room.x, MARGIN, room.w, (ctx.h - 2.0 * MARGIN).max(1.0)),
        _ => room,
    }
}
/// The settings window: filling the room, where it is being dragged, where it was left, or in the middle.
pub fn settings(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    let room = room(st, ctx);
    if st.cfg.general.settings_big {
        return rect(room.x, room.y, s.0, s.1);
    }
    if let Some((x, y)) = st.settings_moving {
        let room = room_at(st, ctx, rect(x, y, s.0, s.1));
        let r = keep_in(room, rect(x, y, s.0, s.1));
        return stick(room, r, near(room, r, SNAP));
    }
    let g = &st.cfg.general;
    if g.settings_x < 0.0 || g.settings_y < 0.0 {
        return middle(ctx, s);
    }
    let x = room.x + (room.w - s.0).max(0.0) * g.settings_x;
    let room = room_at(st, ctx, rect(x, room.y, s.0, s.1));
    let y = room.y + (room.h - s.1).max(0.0) * g.settings_y;
    rect(x.round(), y.round(), s.0, s.1)
}
/// How near an edge a window has to come to hold on to it.
pub const SNAP: f32 = 24.0;
/// How far past the seam of two screens the pointer goes before what it carries leaves the first of them. Nothing
/// stops the pointer there, as the outer edges do, so without it that edge could not be reached.
pub const SEAM: f32 = 110.0;
/// Where the pointer is for something carried on this screen: also a little past its edge, at that very edge.
/// `None` once it has gone to another one.
pub fn held_by(m: &smooth_platform::util::Monitor, (x, y): (i32, i32)) -> Option<(i32, i32)> {
    let at = (x.clamp(m.x, m.x + (m.w - 1).max(0)), y.clamp(m.y, m.y + (m.h - 1).max(0)));
    let past = (x - at.0).abs().max((y - at.1).abs());
    (past as f32 <= SEAM * m.scale).then_some(at)
}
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
    let r = rect(l.at.0, l.at.1, s.0, s.1);
    let x = stick(room(st, ctx), r, l.stuck).x;
    stick(room_at(st, ctx, rect(x, r.y, r.w, r.h)), r, l.stuck)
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
        let some = |n: usize| (0..n).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![], pinned: true }).collect::<Vec<_>>();
        let fit = |st: &State, n: usize| fits(st, &some(n), least, room).0;
        assert_eq!((fit(&st, 5), fit(&st, 6)), (5, 4));
        st.cfg.bar.hidden_apps = vec!["a".into()];
        assert_eq!((fit(&st, 4), fit(&st, 5), fit(&st, 6)), (4, 4, 4));
        st.cfg.bar.hidden_apps.clear();
        // The row grows to sixteen; or the icons shrink, and only what is too many even then goes behind the dots.
        assert_eq!(fits(&st, &some(30), least, 5000.0), (16, 1.0));
        st.cfg.bar.apps_fit = AppsFit::Shrink;
        let (n, k) = fits(&st, &some(7), least, room);
        assert!(n == 7 && (SMALLEST..1.0).contains(&k), "{n} {k}");
        assert_eq!(fits(&st, &some(4), least, room), (4, 1.0));
        let (n, k) = fits(&st, &some(20), least, room);
        assert!(k == SMALLEST && (6..9).contains(&n), "{n} {k}");
        // A divider takes room.
        st.cfg.bar.apps_fit = AppsFit::Grow;
        st.cfg.bar.split("app2", true);
        assert_eq!(fit(&st, 5), 3);
    }
    #[test]
    fn the_row_grows_until_it_meets_an_island_and_none_goes_for_it() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1600.0, 900.0);
        st.cfg.bar.order = vec![Island::Weather, Island::Cpu, Island::Apps, Island::Status, Island::Pill];
        for (i, at) in [(Island::Status, 0.7), (Island::Pill, 0.9), (Island::Cpu, 0.0)] {
            st.cfg.bar.put(i, Rim::Bottom, at);
        }
        st.tasks = (0..30).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![], pinned: true }).collect();
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!(v.len(), 5, "all of them stay");
        let mut r: Vec<Rect> = v.iter().map(|p| p.1).collect();
        r.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert!(r[0].x >= MARGIN && r[4].right() <= ctx.w - MARGIN);
        assert!(r.windows(2).all(|p| p[0].right() < p[1].x), "{r:?}");
        let apps = v.iter().find(|p| p.0 == Island::Apps).unwrap().1;
        let next = v.iter().find(|p| p.0 == Island::Status).unwrap().1;
        assert!(next.x - apps.right() < bar::slot() + 12.0, "up to the next one: {apps:?} {next:?}");
    }
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        (Ctx { apps: 0, monitor: 0, w, h, loose: false, slim: 0.0 }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    /// Everything at the lower edge has a place of its own but the clock, as after moving the islands by hand.
    fn apart_but_the_clock() -> (Ctx, State) {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Island::Clean, Island::Games, Island::Apps, Island::Status, Island::Clock, Island::Pill];
        for (i, at) in [(Island::Clean, 0.0), (Island::Games, 0.03), (Island::Apps, 0.45), (Island::Pill, 0.9)] {
            st.cfg.bar.put(i, Rim::Bottom, at);
        }
        (ctx, st)
    }
    fn pins(st: &mut State, n: usize) {
        st.tasks = (0..n).map(|i| smooth_core::tasks::Task { id: format!("app{i}"), windows: vec![], pinned: true }).collect();
    }
    #[test]
    fn a_line_shows_where_an_island_will_be() {
        let at = |x: f32, w: f32| rect(x, 800.0, w, 44.0);
        let still = [(Island::Weather, at(100.0, 100.0)), (Island::Clock, at(208.0, 100.0))];
        // Between the two, which will make room.
        let after = [(Island::Weather, at(50.0, 100.0)), (Island::Games, at(158.0, 80.0)), (Island::Clock, at(246.0, 100.0))];
        let l = landing(after[1].1, &after, &still, Rim::Bottom);
        assert!(l.cx() > 200.0 && l.cx() < 208.0 && l.h > l.w, "{l:?}");
        // Before the first and after the last.
        let after = [(Island::Games, at(100.0, 80.0)), (Island::Weather, at(188.0, 100.0)), (Island::Clock, at(296.0, 100.0))];
        assert!(landing(after[0].1, &after, &still, Rim::Bottom).right() <= 100.0);
        let after = [(Island::Weather, at(20.0, 100.0)), (Island::Clock, at(128.0, 100.0)), (Island::Games, at(236.0, 80.0))];
        assert!(landing(after[2].1, &after, &still, Rim::Bottom).x >= 308.0);
        // Where there is room it lies along the place, and one at another edge does not count.
        let after = [still[0], still[1], (Island::Games, at(600.0, 80.0))];
        let l = landing(after[2].1, &after, &still, Rim::Bottom);
        assert!(l.w > l.h && l.x >= 600.0 && l.right() <= 680.0, "{l:?}");
        let up = rect(100.0, 8.0, 80.0, 44.0);
        let l = landing(up, &[still[0], still[1], (Island::Games, up)], &still, Rim::Top);
        assert!(l.w > l.h && l.y < 14.0, "{l:?}");
    }
    #[test]
    fn no_small_gap_is_left_beside_the_clock() {
        let sh = shared();
        for n in 6..16 {
            for at in 0..40 {
                let (mut ctx, mut st) = apart_but_the_clock();
                pins(&mut st, n);
                st.cfg.bar.put(Island::Apps, Rim::Bottom, at as f32 / 100.0);
                let mut v: Vec<_> = islands(&st, &sh, &mut ctx, None).into_iter().map(|p| p.1).collect();
                v.sort_by(|a, b| a.x.total_cmp(&b.x));
                let gap = crate::views::air(GAP);
                for p in v.windows(2) {
                    let d = p[1].x - p[0].right() - gap;
                    assert!(d.abs() <= 1.0 || d >= MAGNET - 1.0, "{n} programs at {at}: {d} too much, {v:?}");
                }
            }
        }
    }
    #[test]
    fn islands_put_together_stay_together() {
        let sh = shared();
        let (mut ctx, mut st) = apart_but_the_clock();
        pins(&mut st, 8);
        // Two that wish to be at one place: the one behind was only pushed aside.
        st.cfg.bar.put(Island::Apps, Rim::Bottom, 0.3);
        st.cfg.bar.put(Island::Games, Rim::Bottom, 0.3);
        let gap = crate::views::air(GAP);
        let at = |v: &[(Island, Rect)], i: Island| v.iter().find(|p| p.0 == i).unwrap().1;
        let was = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.docks = as_they_stand(&st, ctx, &was);
        let now = islands(&st, &sh, &mut ctx, None);
        for (i, r) in &was {
            assert!((at(&now, *i).x - r.x).abs() <= 1.0, "{i:?} moves by itself: {r:?} {:?}", at(&now, *i));
        }
        // More programs, or fewer: still side by side.
        for n in [3, 6, 11, 5] {
            pins(&mut st, n);
            let v = islands(&st, &sh, &mut ctx, None);
            let (a, b) = (at(&v, Island::Apps), at(&v, Island::Games));
            let (l, r) = if a.x < b.x { (a, b) } else { (b, a) };
            assert!((r.x - l.right() - gap).abs() <= 1.0, "{n}: {l:?} {r:?}");
        }
        // The other one is taken away: this one does not slide back.
        pins(&mut st, 8);
        let v = islands(&st, &sh, &mut ctx, None);
        let games = at(&v, Island::Games);
        st.cfg.bar.order.retain(|i| *i != Island::Apps);
        assert!((at(&islands(&st, &sh, &mut ctx, None), Island::Games).x - games.x).abs() <= 2.0);
    }
    /// A bar from before, with the network against the pill in the corner: the clock comes between them, and nothing else moves.
    #[test]
    fn the_clock_comes_out_right_beside_the_network() {
        let sh = shared();
        let (mut ctx, mut st) = screen(2048.0, 1152.0);
        st.cfg.bar.order = vec![Island::Clean, Island::Pill, Island::Weather, Island::Layout, Island::Status, Island::Apps];
        for (i, at) in [(Island::Clean, 0.0), (Island::Weather, 0.226), (Island::Apps, 0.5), (Island::Layout, 0.77), (Island::Status, 0.829), (Island::Pill, 1.0)] {
            st.cfg.bar.put(i, Rim::Bottom, at);
        }
        for d in st.cfg.bar.docks.iter_mut().filter(|d| matches!(d.island, Island::Status | Island::Pill)) {
            (d.to_prev, d.to_next) = (d.island == Island::Pill, true);
        }
        let at = |v: &[(Island, Rect)], i: Island| v.iter().find(|p| p.0 == i).unwrap().1;
        let was = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.with_clock();
        let now = islands(&st, &sh, &mut ctx, None);
        for i in [Island::Clean, Island::Weather, Island::Apps, Island::Pill] {
            assert_eq!(at(&was, i), at(&now, i), "{i:?}");
        }
        let gap = crate::views::air(GAP);
        let (net, clock, pill) = (at(&now, Island::Status), at(&now, Island::Clock), at(&now, Island::Pill));
        assert!((clock.x - net.right() - gap).abs() <= 1.0 && (pill.x - clock.right() - gap).abs() <= 1.0, "{net:?} {clock:?} {pill:?}");
        // Together again the whole is where the network was.
        st.cfg.bar.join(Island::Status, Island::Clock, false);
        let one = at(&islands(&st, &sh, &mut ctx, None), Island::Status);
        assert!((pill.x - one.right() - gap).abs() <= 1.0, "{one:?} {pill:?}");
    }
    #[test]
    fn the_pill_gives_room_to_the_programs() {
        let sh = shared();
        for docked in [true, false] {
            let mut last = (0, f32::MAX);
            let mut widths = vec![];
            for n in 8..=16 {
                let (mut ctx, mut st) = if docked { apart_but_the_clock() } else { screen(1300.0, 1080.0) };
                (ctx.w, st.cfg.bar.pill) = (1300.0, smooth_core::config::PillSize::Long);
                pins(&mut st, n);
                let v = islands(&st, &sh, &mut ctx, None);
                let r = v.iter().find(|p| p.0 == Island::Pill).unwrap().1;
                assert!(ctx.apps >= last.0 && r.w <= last.1 + 0.5, "{n}: {} programs, the pill {}", ctx.apps, r.w);
                assert!(ctx.apps == n || ctx.slim >= SLIMMEST, "{n}: the pill gives way before a program does");
                assert_eq!(bar::size(&st, &sh, ctx, Island::Pill).0, r.w);
                for (i, q) in &v {
                    assert!(*i == Island::Pill || q.right() <= r.x || q.x >= r.right(), "{i:?} under the pill");
                }
                last = (ctx.apps, r.w);
                widths.push(r.w);
            }
            assert!(!docked || widths[0] > widths[8], "{widths:?}");
        }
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
    fn the_edge_between_two_screens_holds_too() {
        let m = |x, scale| smooth_platform::util::Monitor { id: x as isize, name: String::new(), x, y: 0, w: 2560, h: 1440, scale, primary: x == 0 };
        let (one, two) = (m(0, 1.25), m(2560, 1.25));
        assert_eq!(held_by(&one, (900, 700)), Some((900, 700)));
        // A little past the seam it is still at the edge of its own screen, whichever side it came from.
        assert_eq!(held_by(&one, (2560 + 100, 700)), Some((2559, 700)));
        assert_eq!(held_by(&two, (2560 - 100, 700)), Some((2560, 700)));
        // Further on it goes over; on a denser screen that is as far to the eye.
        assert_eq!(held_by(&one, (2560 + 140, 700)), None);
        assert_eq!(held_by(&m(0, 2.0), (2560 + 140, 700)), Some((2559, 700)));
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
    fn our_line_never_covers_the_menu_of_a_program() {
        let (ctx, _) = screen(1920.0, 1080.0);
        let s = (200.0, 44.0);
        for of in [rect(1700.0, 700.0, 260.0, 340.0), rect(300.0, 10.0, 240.0, 300.0), rect(900.0, 0.0, 240.0, 1080.0), rect(-20.0, 500.0, 200.0, 560.0)] {
            let r = over(ctx, of, s);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() <= ctx.h - MARGIN, "{of:?} {r:?}");
            assert!(r.right() <= of.x || r.x >= of.right() || r.bottom() <= of.y || r.y >= of.bottom(), "{of:?} {r:?}");
        }
        assert_eq!(over(ctx, rect(600.0, 700.0, 260.0, 340.0), s), rect(600.0, 650.0, 200.0, 44.0));
    }
    #[test]
    fn pinned_tray_icons_are_always_there() {
        let sh = shared();
        for w in (1280..2060).step_by(43).map(|w| w as f32) {
            for tasks in 4..=20 {
                for n in 1..=6 {
                    let (mut ctx, mut st) = screen(w, 1080.0);
                    // All but the tray were moved by hand.
                    let others = [(Island::Clean, 0.0), (Island::Games, 0.03), (Island::Weather, 0.1), (Island::Apps, 0.45), (Island::Status, 0.8), (Island::Pill, 1.0)];
                    st.cfg.bar.order = others.iter().map(|o| o.0).chain([Island::Clock]).collect();
                    for (i, at) in others {
                        st.cfg.bar.put(i, Rim::Bottom, at);
                    }
                    st.cfg.bar.join(Island::Status, Island::Clock, false);
                    st.track = Some(smooth_platform::media::Track {
                        app: "a".into(),
                        title: "A rather long name of a song".into(),
                        artist: "Somebody".into(),
                        cover: None,
                        playing: true,
                        position: 0.0,
                        duration: 200.0,
                        at: std::time::Instant::now(),
                        can_next: true,
                        can_prev: true,
                        can_seek: true,
                        shuffle: None,
                        repeat: None,
                        sources: 1,
                    });
                    pins(&mut st, tasks);
                    for i in 0..n {
                        let mut icon = smooth_platform::tray::Icon::default();
                        icon.pin_key = format!("app:chat{i}:1");
                        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
                        st.cfg.bar.pin_tray(&icon.pin_key, usize::MAX);
                        st.tray.push(icon);
                    }
                    let mut all: Vec<_> = islands(&st, &sh, &mut ctx, None).into_iter().filter(|i| i.1.w > 0.0).collect();
                    assert!(all.iter().any(|i| i.0 == Island::Tray), "{w} {tasks} {n}: {all:?}");
                    all.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
                    assert!(all.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 1.0), "{w} {tasks} {n}: {all:?}");
                    assert!(all[0].1.x >= 0.0 && all[all.len() - 1].1.right() <= w, "{w} {tasks} {n}: {all:?}");
                }
            }
        }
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
        assert_eq!(bar::size(&st, &sh, ctx, Island::Tray), (bar::H, bar::H), "one icon is round");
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
        assert!(bar::has_handle(&st, Island::Tray), "more than one: there is something to take them all by");
        let told = crate::views::topics_of(&st, &crate::state::What::Island(Island::Tray));
        assert!(told & crate::views::topic::VIEW != 0, "the dots come with the pointer, not with the next change of an icon");
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn an_island_of_one_icon_is_round() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        // That of the clipboard is not there while nothing is copied.
        for i in Island::ALL.iter().copied().filter(|i| !matches!(i, Island::System | Island::Layout | Island::Ai | Island::Clip) && i.note().is_none()) {
            if st.cfg.worded(i).is_some() {
                st.cfg.word(i, false);
                assert_eq!(bar::size(&st, &sh, ctx, i), (bar::H, bar::H), "{i:?}");
                st.cfg.word(i, true);
                assert!(bar::size(&st, &sh, ctx, i).0 > bar::H, "{i:?}");
            }
        }
    }

    #[test]
    fn the_pill_is_as_long_for_every_song() {
        use smooth_core::config::PillSize;
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let mut long = |song: &str, size: PillSize| {
            st.track = Some(playing(song, true));
            st.cfg.bar.pill = size;
            bar::size(&st, &sh, ctx, Island::Pill).0
        };
        let name = "A song with a name that goes on and on, longer than any pill there is";
        let [short, medium, longest] = [PillSize::Short, PillSize::Medium, PillSize::Long].map(|s| long(name, s));
        assert!(short < medium && medium < longest, "{short} {medium} {longest}");
        assert!(longest <= 1920.0 / 6.0, "never huge");
        assert_eq!(long("Yes", PillSize::Long), longest, "the next song moves nothing on the bar");
    }

    fn playing(song: &str, playing: bool) -> smooth_platform::media::Track {
        smooth_platform::media::Track {
            app: String::new(),
            title: song.into(),
            artist: "Somebody".into(),
            cover: None,
            playing,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            shuffle: None,
            repeat: None,
            sources: 1,
        }
    }
    #[test]
    fn the_bell_beside_the_clock_is_always_as_wide() {
        let sh = shared();
        for side in [false, true] {
            let (ctx, mut st) = screen(1920.0, 1080.0);
            if side {
                st.cfg.bar.put(Island::Clock, Rim::Left, 0.5);
            }
            let without = bar::size(&st, &sh, ctx, Island::Clock);
            st.cfg.bar.bell_aside = true;
            let none = bar::size(&st, &sh, ctx, Island::Clock);
            assert_ne!(none, without, "it is there without anything new");
            for n in [1, 9, 10, 99, 250] {
                st.missed = (0..n).collect();
                assert_eq!(bar::size(&st, &sh, ctx, Island::Clock), none, "{n} at the side: {side}");
            }
        }
    }
    /// Whatever comes and goes in the pill, the other islands stay where they are.
    #[test]
    fn nothing_in_the_pill_moves_its_neighbours() {
        use crate::state::{Pill, Timer, To, Toast};
        use smooth_core::config::{AlertPlace, PillSize};
        use std::time::{Duration, Instant};
        type Change = (&'static str, fn(&mut State));
        let sh = shared();
        let soon = || Instant::now() + Duration::from_secs(600);
        const LONG: &str = "A name that goes on and on, longer than any pill there is and then some more";
        fn event(st: &mut State, minutes: i64) {
            st.now = 1_000_000;
            let start = st.now + minutes * 60;
            st.events = vec![smooth_core::ics::Event { title: LONG.into(), place: String::new(), start, end: start + 3600, all_day: false }];
        }
        // One of what stays, with what counts down, and with one of what is there for a moment.
        let stays: [Change; 9] = [
            ("nothing", |_| ()),
            ("the last notification", |st| {
                st.cfg.bar.pill_latest = true;
                st.notes = vec![smooth_platform::notify::Note { id: 7, app: "App".into(), aumid: "app".into(), title: LONG.into(), body: LONG.into(), at: 5, face: None, link: None }];
            }),
            ("the last short notification", |st| {
                st.cfg.bar.pill_latest = true;
                st.notes = vec![smooth_platform::notify::Note { id: 7, app: "App".into(), aumid: "app".into(), title: "A".into(), body: "+".into(), at: 5, face: None, link: None }];
            }),
            ("a song", |st| st.track = Some(playing("Yes", true))),
            ("a long song", |st| st.track = Some(playing(LONG, false))),
            ("an event", |st| event(st, 0)),
            ("an event soon", |st| event(st, 9)),
            ("an event later", |st| event(st, 59)),
            ("an agent", |st| {
                let phase = smooth_core::agents::Phase::Question;
                st.agents = Some(vec![smooth_core::agents::Agent { id: "a".into(), title: LONG.into(), project: "Notes".into(), run: String::new(), phase }]);
            }),
        ];
        fn timer(st: &mut State) {
            st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(600), paused: None, focus: true, finish: Default::default() });
        }
        let counts: [Change; 3] = [
            ("nothing counts", |_| ()),
            ("a timer", timer),
            ("a timer and an alarm", |st| {
                let now = smooth_platform::util::local_now();
                timer(st);
                st.alarm = Some(smooth_core::store::Alarm { at: now + 25_953, set: now - 3000, ..Default::default() });
            }),
        ];
        let passes: [Change; 7] = [
            ("nothing", |_| ()),
            ("missed", |st| st.missed = (0..42).collect()),
            ("a layout", |_| ()),
            ("the volume", |_| ()),
            ("a code", |_| ()),
            ("a toast", |_| ()),
            ("a toast with a layout", |_| ()),
        ];
        let note = smooth_platform::notify::Note { id: 1, app: "App".into(), aumid: "app".into(), title: LONG.into(), body: LONG.into(), at: 0, face: None, link: None };
        let mut bad = vec![];
        for size in [PillSize::Short, PillSize::Medium, PillSize::Long] {
            let bars = [(AlertPlace::Island, false, false), (AlertPlace::Island, false, true), (AlertPlace::Above, false, true), (AlertPlace::Island, true, true)];
            // On a wide screen, and where the programs leave it as little as they may.
            for ((place, joined, docked), full) in bars.into_iter().flat_map(|b| [(b, false), (b, true)]) {
                let mut was: Option<Vec<(Island, Rect)>> = None;
                for ((a, stay), (k, count)) in stays.into_iter().flat_map(|s| counts.into_iter().map(move |c| (s, c))) {
                    for (b, pass) in passes {
                        let (mut ctx, mut st) = if docked { apart_but_the_clock() } else { screen(1920.0, 1080.0) };
                        if joined {
                            st.cfg.bar.join(Island::Pill, Island::Clean, false);
                        }
                        (st.cfg.bar.pill, st.cfg.alerts.place) = (size, place);
                        st.cfg.general.name = "Somebody".into();
                        // The same day for all: some dates are longer than others.
                        st.now = 1_000_000;
                        pins(&mut st, if full { 40 } else { 6 });
                        if full {
                            ctx.w = 1000.0;
                        }
                        stay(&mut st);
                        count(&mut st);
                        pass(&mut st);
                        match b {
                            "a layout" => {
                                st.layout = Some(smooth_platform::keyboard::Layout { name: "Português".into(), ..Default::default() });
                                st.layout_until = Some(soon());
                            }
                            "the volume" => st.volume_until = Some(soon()),
                            "a code" => st.code = Some(crate::state::Code { digits: "482913".into(), from: String::new(), until: soon(), copied: false }),
                            "a toast" | "a toast with a layout" => st.toast = Some(Toast { note: note.clone(), until: soon(), to: To::Sender }),
                            _ => {}
                        }
                        let mut v = islands(&st, &sh, &mut ctx, None);
                        assert!(!full || ctx.slim >= if size == PillSize::Short { 40.0 } else { 100.0 }, "{size:?} docked {docked}: {}", ctx.slim);
                        let name = format!("{size:?} {place:?} joined {joined} docked {docked} full {full}: {a}, {k}, {b}");
                        let pill = v.iter().find(|p| p.0 == Island::Pill).unwrap().1;
                        assert!(pill.x >= MARGIN && pill.right() <= ctx.w - MARGIN + 0.5, "{name}: {pill:?} is off the screen");
                        assert_eq!(st.pill() == Pill::Toast, b.starts_with("a toast") && place == AlertPlace::Island && !joined, "{name}");
                        // Only a notification may lie over the others.
                        if st.pill() == Pill::Toast {
                            v.retain(|p| p.0 != Island::Pill);
                        }
                        v.sort_by_key(|p| p.0 as u8);
                        let mut then = was.get_or_insert_with(|| v.clone()).clone();
                        if st.pill() == Pill::Toast {
                            then.retain(|p| p.0 != Island::Pill);
                        }
                        if then != v {
                            bad.push(format!("{name}: {} for {}", pill.w, was.as_ref().unwrap().iter().find(|p| p.0 == Island::Pill).unwrap().1.w));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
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
    fn a_dock_holds_all_that_was_put_by_hand() {
        let (mut ctx, mut st) = screen(2048.0, 1152.0);
        let sh = shared();
        for (n, i) in st.cfg.bar.order.clone().into_iter().enumerate() {
            st.cfg.bar.put(i, Rim::Bottom, n as f32 / 8.0);
        }
        let apart = islands(&st, &sh, &mut ctx, None);
        for edge in [Edge::Top, Edge::Bottom] {
            st.cfg.bar.move_to(edge);
            let all = islands(&st, &sh, &mut ctx, None);
            assert!(all.iter().all(|p| if edge == Edge::Top { p.1.bottom() < 60.0 } else { p.1.y > ctx.h - 60.0 }));
            st.cfg.bar.set_stand(Stand::Dock);
            let mut all = islands(&st, &sh, &mut ctx, None);
            assert_eq!(all.len(), apart.len());
            let p = plate(&st, ctx, &all).unwrap();
            assert!((p.cx() - ctx.w / 2.0).abs() < 2.0, "{p:?}");
            assert!(all.iter().all(|(_, r)| r.x >= p.x && r.right() <= p.right() && r.y >= p.y && r.bottom() <= p.bottom()));
            assert_eq!(seams(&st, &all).len(), all.len() - 1);
            all.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
            let mut was = apart.clone();
            was.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
            assert_eq!(all.iter().map(|p| p.0).collect::<Vec<_>>(), was.iter().map(|p| p.0).collect::<Vec<_>>());
            st.cfg.bar.set_stand(Stand::Islands);
        }
        assert_eq!(islands(&st, &sh, &mut ctx, None), apart);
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
                let float = if stand == Stand::Dock { FLOAT } else { 0.0 };
                assert_eq!(if edge == Edge::Bottom { ctx.h - p.bottom() } else { p.y }, float);
                // Windows end short of it.
                assert!(strip(&st) >= float + p.h);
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
            for must in [Island::Pill, Island::Status, Island::Clock, Island::Apps] {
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
