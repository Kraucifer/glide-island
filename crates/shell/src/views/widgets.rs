//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Count, Island, Seat};
use smooth_core::date::{span, Date, DAY};
use smooth_core::i18n::{capital, plural, tr, weekday, weekday_short};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::wins::Win;

/// Padding of the panel, with the room the user wants.
fn pad() -> f32 {
    super::air(16.0)
}
const TOP: usize = 6;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => dragged(st, ctx, w, (st.cfg.bar.weather_w, st.cfg.bar.weather_h), (400.0, weather_height(st, DAY_ROW, 5))),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory | Island::Cpu => (340.0, pad() * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            // As it was dragged to, or else as wide as it needs and tall enough for nine programs.
            Island::System => {
                let (w, h) = (st.cfg.bar.resources_w, st.cfg.bar.resources_h);
                let w = if w > 0.0 { w } else { 560.0 };
                // Dragged small, it still has room for the cards held on top and two programs under them.
                let h = if h > 0.0 { h.max(system_height(st, 2)) } else { system_height(st, smooth_platform::stats::ROWS + 1) };
                (w.min(ctx.w - 24.0), h.min(max))
            }
            Island::Air => dragged(st, ctx, w, (st.cfg.bar.air_w, st.cfg.bar.air_h), (400.0, air_height(LEVEL_ROW))),
            Island::Network => (340.0, pad() * 2.0 + 30.0 + 150.0 + 66.0),
            Island::Disk => (330.0, pad() * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::Ai => (404.0, (pad() * 2.0 + 34.0 + if plans(st).next().is_none() { 210.0 } else { plans_height(st) - 8.0 }).min(max).min(620.0)),
            Island::Github => (400.0, 260.0),
            Island::Charge => (330.0, pad() * 2.0 + 30.0 + st.charged.len().max(1) as f32 * 56.0 + 8.0 + 34.0),
            Island::ScreenTime => (350.0, pad() * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Apps => {
                let n = (st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps) + st.cfg.bar.hidden_apps.len()).max(1);
                let across = more_across(n, max);
                (n.min(across) as f32 * 84.0 + 24.0, (n.div_ceil(across) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

/// How many of the `n` programs that did not fit stand side by side: five, or more where they would be too many rows for `high`.
fn more_across(n: usize, high: f32) -> usize {
    n.div_ceil((((high - 24.0) / 86.0 + 0.01) as usize).max(1)).max(5)
}

type Size = (f32, f32);
/// The panels that can be dragged bigger or smaller, besides Start: the island they stand over, and the least and the
/// most they can be.
pub fn pulled(st: &State, w: &What) -> Option<(Island, Size, Size)> {
    Some(match w {
        What::Widget(Island::System) => (Island::System, SYSTEM_LEAST, (f32::MAX, f32::MAX)),
        What::Widget(Island::Air) => (sky_owner(st, Island::Air), (320.0, air_height(0.0)), (980.0, air_height(LEVEL_ROW * 1.8))),
        What::Weather => (sky_owner(st, Island::Weather), (372.0, weather_height(st, DAY_ROW, 2)), (f32::MAX, f32::MAX)),
        _ => return None,
    })
}
/// The island the weather or the air stands over: its own, or else that of the other, or the one with the clock.
fn sky_owner(st: &State, own: Island) -> Island {
    [own, Island::Weather, Island::Air].into_iter().find(|i| st.cfg.bar.order.contains(i)).unwrap_or(Island::Status)
}
/// The size a panel was dragged to, or else its usual one.
fn dragged(st: &State, ctx: Ctx, w: &What, was: (f32, f32), usual: (f32, f32)) -> (f32, f32) {
    let Some((_, least, most)) = pulled(st, w) else { return usual };
    let pick = |was: f32, usual: f32, least: f32, most: f32| if was > 0.0 { was.clamp(least, most) } else { usual };
    (pick(was.0, usual.0, least.0, most.0).min(ctx.w - 24.0), pick(was.1, usual.1, least.1, most.1).min(ctx.h - 90.0))
}

fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(8.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(pad(), pad());
    let i = match w {
        What::Weather => {
            grips(ui, w);
            return weather(ui, a);
        }
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            top(ui, a, true);
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), "");
            let mut r = a.cut_top(80.0);
            a.cut_top(12.0);
            ui.card(r);
            r = r.inset(12.0, 12.0);
            ui.text(&load(st.stats.cpu), r.cut_left(100.0), 26.0, 600, c.text);
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            ui.p.chart(r, &h, 2.0, load_color(&c, st.stats.cpu), true);
            top(ui, a, false);
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(12.0, 12.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} {} · {} {}", load(d.busy), tr("active"), bytes(d.free), tr("free")), t.cut_right(196.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.p.fill(b, 3.5, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(7.0), b.h), 3.5, load_color(&c, v));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(8.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => limits(ui, a),
        Island::System => {
            // First, so that everything inside lies above its edges.
            grips(ui, w);
            system(ui, a)
        }
        Island::Air => {
            grips(ui, w);
            air_panel(ui, a)
        }
        Island::Github => github(ui, a),
        Island::Charge => {
            title(ui, &mut a, tr("Devices battery"), "");
            if st.charged.is_empty() {
                ui.text(tr("No devices that report their battery"), a.cut_top(56.0).inset(4.0, 0.0), 13.0, 400, c.dim);
            }
            for d in &st.charged {
                let mut r = a.cut_top(56.0).inset(0.0, 4.0);
                ui.card(r);
                r = r.inset(12.0, 0.0);
                let i = r.cut_left(34.0).center(34.0, 34.0);
                ui.p.circle(i.cx(), i.cy(), 17.0, c.track);
                ui.p.icon(device_glyph(d.kind), i, 15.0, c.text);
                r.cut_left(12.0);
                // The number is under the name already.
                super::bar::battery_as(ui, r.cut_right(40.0).center(36.0, 16.0), d.level, d.charging, false, d.asleep);
                r.cut_right(8.0);
                let sub = match () {
                    _ if d.asleep => format!("{}% · {}", d.level, tr("Asleep, last known")),
                    _ if d.charging => format!("{}% · {}", d.level, tr("Charging")),
                    _ => format!("{}%", d.level),
                };
                ui.text(&d.name, rect(r.x, r.cy() - 18.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(&sub, rect(r.x, r.cy() + 1.0, r.w, 16.0), 11.5, 400, c.dim);
            }
            a.cut_top(8.0);
            ui.button(a.cut_top(34.0), None, tr("Bluetooth and devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
        }
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(8.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let tasks = st.tasks_on(ui.ctx.monitor);
            let seen = super::bar::apps_seen(st, ui.ctx, tasks.len());
            // Those that do not fit, then those the user put away, open or not.
            let away = st.put_away();
            let across = more_across(tasks.len() - seen.len() + away.len(), ui.p.area().h);
            for (n, t) in tasks[..seen.start].iter().chain(&tasks[seen.end..]).chain(&away).enumerate() {
                let r = rect(12.0 + (n % across) as f32 * 84.0, 12.0 + (n / across) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

/// The edges to drag, under everything else. Away from the bar the window has its own.
fn grips(ui: &mut Ui, w: &What) {
    if ui.ctx.loose {
        return;
    }
    if let Some((owner, ..)) = pulled(ui.st, w) {
        super::start::edges(ui, tr("Size of the panel"), false, ui.st.cfg.bar.ground(owner));
    }
}

const TILE: f32 = 100.0;
const ROW: f32 = 36.0;
const GAP: f32 = 8.0;
/// The names of the columns of the small task manager, and how wide each is.
const COLUMNS: f32 = 22.0;
const CELL: f32 = 80.0;
/// How wide each column of numbers is in a list `w` wide: wider as the panel is dragged wider, so that the bars
/// grow and the names keep at least 200 points.
fn cell_w(w: f32) -> f32 {
    ((w - 34.0 - 28.0 - 200.0) / 3.0 - 12.0).clamp(CELL, 150.0).floor()
}
/// The line over the programs: their name, whether open ones go first, the search.
const TOOLS: f32 = 28.0;
/// The least the resources panel can be made: the cards two by two, and two programs under them.
pub const SYSTEM_LEAST: (f32, f32) = (480.0, 500.0);
/// How tall the resources panel is with room for `rows` programs; those held on top add their cards.
fn system_height(st: &State, rows: usize) -> f32 {
    let held = held(st).len() as f32 * (HELD + 8.0);
    pad() * 2.0 + 28.0 + 12.0 + 28.0 + 16.0 + TILE * 2.0 + GAP + 16.0 + TOOLS + 8.0 + COLUMNS + held + rows as f32 * ROW
}
/// Whether the search has grown far enough out of its button for what stands in it.
fn grown(st: &State) -> bool {
    st.find_open && (st.find_since.is_none_or(|t| t.elapsed() >= FIND_ROOM) || !st.draft(Field::Processes).is_empty())
}
/// Whether a program goes by these letters: its name as shown, or the name of its file.
fn found(st: &State, p: &smooth_platform::stats::Process, q: &str) -> bool {
    st.app_name(&p.exe).to_lowercase().contains(q) || p.exe.rsplit('\\').next().is_some_and(|f| f.to_lowercase().contains(q))
}
/// The name of the list of programs; to its right a tick that puts those with a window first, and the search: a
/// round button that grows into a field.
fn tools(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let title = tr("What loads it");
    let tw = ui.p.measure(title, 13.0, 600).ceil();
    ui.text(title, r.cut_left(tw), 13.0, 600, c.text);
    r.cut_left(16.0);
    let label = tr("Show running");
    let chip_w = 12.0 + 14.0 + 8.0 + ui.p.measure(label, 12.0, 600).ceil() + 14.0;
    let wide = (r.w - chip_w - 8.0).clamp(TOOLS, 280.0);
    // The tick stays where it is; the search grows into the room kept beside it.
    let mut room = r.cut_right(wide);
    let find = room.cut_right(if st.find_open { wide } else { TOOLS });
    r.cut_right(8.0);
    let chip = r.cut_right(chip_w);
    let on = st.cfg.bar.gauges.open_first;
    ui.p.fill(chip, 14.0, if on { c.accent.alpha(0.2) } else { c.track });
    let mut q = chip.inset(12.0, 0.0);
    let tick = q.cut_left(14.0).center(14.0, 14.0);
    if on {
        ui.p.fill(tick, 4.0, c.accent);
        ui.p.icon(g::CHECK, tick, 9.0, c.on_accent);
    } else {
        ui.p.stroke(tick.inset(0.75, 0.75), 3.25, 1.5, c.dim);
    }
    q.cut_left(8.0);
    ui.text(label, q, 12.0, 600, if on { c.text } else { c.dim });
    let s = ui.spot(chip, label, 14.0, Act::Set(std::rc::Rc::new(|c: &mut smooth_core::config::Config| c.bar.gauges.open_first ^= true)));
    s.role = Role::Toggle(on);
    s.detail = tr("Programs with a window open come before those in the background").into();
    // The search: a round button, and once open a field with a cross that empties and folds it.
    let focused = st.field == Some(Field::Processes);
    let fr = find.h / 2.0;
    // Its ground and the lens glide by themselves: nothing else has to be painted on the way.
    ui.out.pill = Some((find, if focused { c.raised } else { c.track }));
    let mut q = find;
    let lens = Drawn::Glyph(g::SEARCH, 12.0, if focused { c.text } else { c.dim });
    ui.out.sprites.push(Sprite { key: "find".into(), r: q.cut_left(TOOLS), draw: lens, magnify: false });
    if !st.find_open {
        let s = ui.spot(find, tr("Search programs"), fr, Act::Field(Field::Processes));
        s.glow = None;
        return;
    }
    let close = q.cut_right(TOOLS);
    let s = ui.spot(find, tr("Search programs"), fr, Act::Field(Field::Processes));
    s.role = Role::Field;
    s.glow = None;
    if grown(st) {
        ui.edit(q, Field::Processes, tr("Search programs"), 12.5);
        ui.p.icon(g::CLOSE, close.center(20.0, 20.0), 9.0, c.dim);
        ui.spot(close.center(24.0, 24.0), tr("Close search"), 12.0, Act::CloseFind);
    }
}
fn sort_by(b: smooth_core::config::TopBy) -> Act {
    Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.bar.gauges.by = b))
}
fn platform_by(b: smooth_core::config::TopBy) -> smooth_platform::stats::By {
    use smooth_core::config::TopBy;
    use smooth_platform::stats::By;
    match b {
        TopBy::Cpu => By::Cpu,
        TopBy::Memory => By::Memory,
        TopBy::Disk => By::Disk,
    }
}

/// The small task manager: which parts the island shows, how hard each works now, and the programs that make it.
fn system(ui: &mut Ui, mut a: Rect) {
    use smooth_core::config::TopBy;
    let (st, c) = (ui.st, ui.c);
    let gs = st.cfg.bar.gauges;
    // The name, and the real Task Manager a click away for the rest.
    let mut h = a.cut_top(28.0);
    a.cut_top(12.0);
    let more = tr("Task Manager");
    let w = ui.p.measure(more, 12.5, 600).ceil() + 42.0;
    let b = h.cut_right(w);
    ui.p.fill(b, 14.0, c.track);
    let mut q = b.inset(12.0, 0.0);
    ui.p.icon(g::POPOUT, q.cut_right(12.0), 11.0, c.dim);
    q.cut_right(6.0);
    ui.text(more, q, 12.5, 600, c.text);
    ui.spot(b, more, 14.0, Act::Url("taskmgr.exe".into()));
    ui.text(tr("Resources"), h, 16.0, 600, c.text);
    // What the island on the bar shows; here everything is seen all the time.
    chips(ui, a.cut_top(28.0));
    a.cut_top(16.0);
    let area = a.cut_top(TILE * 2.0 + GAP);
    a.cut_top(16.0);
    let half = ((area.w - GAP) / 2.0).floor();
    for (k, p) in smooth_core::config::Gauges::PARTS.into_iter().enumerate() {
        let x = if k % 2 == 0 { area.x } else { area.right() - half };
        tile(ui, p, rect(x, area.y + (k / 2) as f32 * (TILE + GAP), half, TILE));
    }
    // The programs, each with all that it takes. A column's name puts the hungriest by it on top.
    tools(ui, a.cut_top(TOOLS));
    a.cut_top(8.0);
    let mut h = a.cut_top(COLUMNS);
    h.cut_right(28.0);
    let mut heads = [Rect::default(); 3];
    for k in [2, 1, 0] {
        heads[k] = h.cut_right(cell_w(a.w));
        h.cut_right(12.0);
    }
    ui.text(tr("Name"), h, 12.0, 400, c.dim);
    for (r, (b, name)) in heads.into_iter().zip([(TopBy::Cpu, tr("CPU")), (TopBy::Memory, tr("Memory")), (TopBy::Disk, tr("Disk"))]) {
        let on = gs.by == b;
        ui.text(name, r, 12.0, if on { 600 } else { 400 }, if on { c.accent } else { c.dim });
        if on {
            let w = ui.p.measure(name, 12.0, 600).ceil();
            ui.p.icon(g::DOWN, rect(r.x + w + 5.0, r.y, 10.0, r.h), 8.0, c.accent);
        }
        ui.spot(r.inset(-6.0, 2.0), name, 8.0, sort_by(b)).role = Role::Radio(on);
    }
    // Those held on top, each in a card of its own; under them all the others, scrolled.
    let held = held(st);
    for p in &held {
        let r = a.cut_top(HELD);
        a.cut_top(8.0);
        held_card(ui, rect(r.x - 8.0, r.y, r.w + 16.0, HELD), p);
    }
    let (list, rest, _) = listed(st);
    if list.is_empty() && rest.is_none() {
        let text = if !st.draft(Field::Processes).trim().is_empty() {
            tr("Nothing found")
        } else if held.is_empty() {
            tr("Looking…")
        } else {
            return;
        };
        ui.text(text, a.cut_top(ROW).inset(4.0, 0.0), 13.0, 400, c.dim);
        return;
    }
    ui.out.body = Some((a, lines(st).iter().map(Line::height).sum()));
}
/// A line of the scrolled list: the name of a group with how many are in it, or a program and whether it has a
/// window open, or all those past the end added together.
enum Line {
    Group(&'static str, usize),
    Program(smooth_platform::stats::Process, bool),
    Rest(smooth_platform::stats::Process),
}
/// How tall the name of a group is.
const GROUP: f32 = 30.0;
impl Line {
    fn height(&self) -> f32 {
        match self {
            Line::Group(..) => GROUP,
            _ => ROW,
        }
    }
}
/// The list as it is shown: with running programs shown apart, their group first under its name, then the one of
/// those in the background under its own.
fn lines(st: &State) -> Vec<Line> {
    let (list, rest, all) = listed(st);
    let open = open_exes(st);
    let here = |p: &smooth_platform::stats::Process| open.contains(&p.exe.to_lowercase());
    let mut out = vec![];
    if st.cfg.bar.gauges.open_first {
        let running = list.iter().filter(|p| here(p)).count();
        if running > 0 {
            out.push(Line::Group(tr("Running"), running));
        }
        for (n, p) in list.into_iter().enumerate() {
            if n == running {
                out.push(Line::Group(tr("In the background"), all - running));
            }
            out.push(Line::Program(p, n < running));
        }
    } else {
        out.extend(list.into_iter().map(|p| {
            let open = here(&p);
            Line::Program(p, open)
        }));
    }
    out.extend(rest.map(Line::Rest));
    out
}
/// How tall the card of a program held on top is.
const HELD: f32 = 76.0;
/// The most programs the list goes through; those after them go together into one row at its end.
const LISTED: usize = 60;
/// The programs with a window open, by the path of their file in small letters.
fn open_exes(st: &State) -> std::collections::HashSet<String> {
    st.wins.iter().map(|w| w.exe.to_lowercase()).filter(|e| !e.is_empty()).collect()
}
/// The programs held on top that still run, the one held last first.
fn held(st: &State) -> Vec<smooth_platform::stats::Process> {
    st.held.iter().filter_map(|e| st.top.iter().find(|p| p.exe == *e).cloned()).collect()
}
/// The others that go by what is typed, the hungriest first, those with a window before the rest when asked; past
/// `LISTED`, all added together. Last, how many there are in all.
fn listed(st: &State) -> (Vec<smooth_platform::stats::Process>, Option<smooth_platform::stats::Process>, usize) {
    let gs = st.cfg.bar.gauges;
    let q = st.draft(Field::Processes).trim().to_lowercase();
    let open = open_exes(st);
    let mut list: Vec<_> = st.top.iter().filter(|p| !p.exe.is_empty() && !st.held.contains(&p.exe) && (q.is_empty() || found(st, p, &q))).cloned().collect();
    smooth_platform::stats::sort(&mut list, platform_by(gs.by));
    if gs.open_first {
        list.sort_by_key(|p| !open.contains(&p.exe.to_lowercase()));
    }
    let all = list.len();
    let rest = (list.len() > LISTED).then(|| {
        let mut o = smooth_platform::stats::Process { exe: String::new(), cpu: 0.0, memory: 0, io: 0.0 };
        list.drain(LISTED..).for_each(|p| o.add(&p));
        o
    });
    (list, rest, all)
}
/// The scrolled list of the small task manager.
fn programs(ui: &mut Ui) {
    let c = ui.c;
    let mut a = ui.p.area();
    for (n, line) in lines(ui.st).into_iter().enumerate() {
        let r = a.cut_top(line.height());
        match line {
            // The name of a group, how many, and a line from them to the edge that keeps it apart from the one above.
            Line::Group(name, count) => {
                let mut q = rect(r.x, r.y + if n == 0 { 4.0 } else { 10.0 }, r.w, 20.0);
                let w = ui.p.measure(name, 12.0, 600).ceil();
                ui.text(name, q.cut_left(w), 12.0, 600, c.dim);
                q.cut_left(6.0);
                let count = count.to_string();
                let cw = ui.p.measure(&count, 11.5, 600).ceil() + 12.0;
                let pill = q.cut_left(cw).center(cw, 18.0);
                ui.p.fill(pill, 9.0, c.track);
                ui.center(&count, pill, 11.5, 600, c.dim);
                q.cut_left(10.0);
                ui.p.fill(rect(q.x, q.cy(), q.w, 1.0), 0.0, c.line);
            }
            Line::Program(p, open) => program_row(ui, r, &p, open),
            Line::Rest(p) => program_row(ui, r, &p, false),
        }
    }
}
/// The three numbers of a program, each with a bar of how much of the whole computer it takes, right to left.
fn numbers(ui: &mut Ui, r: &mut Rect, p: &smooth_platform::stats::Process, w: f32) {
    use smooth_core::config::TopBy;
    let st = ui.st;
    let mem = p.memory as f64 / st.stats.mem_total.max(1) as f64;
    for (k, (v, value)) in [(p.cpu as f64, share(p.cpu)), (mem, bytes(p.memory)), (p.io / DISK_FULL, speed(p.io))].into_iter().enumerate().rev() {
        let cell = r.cut_right(cell_w(w));
        r.cut_right(12.0);
        cell_of(ui, cell, v as f32, &value, [TopBy::Cpu, TopBy::Memory, TopBy::Disk][k] == st.cfg.bar.gauges.by);
    }
}
/// One program in the list. A click holds it on top; the cross, then the red button in place of the numbers, ends it.
fn program_row(ui: &mut Ui, mut r: Rect, p: &smooth_platform::stats::Process, open: bool) {
    let (st, c) = (ui.st, ui.c);
    let others = p.exe.is_empty();
    let name = match () {
        _ if !others => st.app_name(&p.exe),
        _ if st.draft(Field::Processes).trim().is_empty() => tr("All the others").to_string(),
        _ => tr("The other matches").to_string(),
    };
    if !others {
        let s = ui.spot(r, &name, 10.0, Act::Hold(p.exe.clone()));
        s.detail = tr("Hold on top").into();
    }
    let pic = r.cut_left(24.0);
    r.cut_left(10.0);
    if others {
        ui.p.icon(g::MORE, pic.center(22.0, 22.0), 13.0, c.dim);
    } else {
        ui.picture(&IconRef::App(p.exe.clone()), pic.center(22.0, 22.0));
    }
    // Under a program with a window, the same mark as under an open app on the bar.
    if open {
        ui.p.fill(rect(pic.cx() - 3.0, pic.cy() + 13.0, 6.0, 3.0), 1.5, c.accent);
    }
    // Parts of Windows and Smooth itself have no cross.
    let end = r.cut_right(28.0);
    let asked = !others && st.ending.as_deref() == Some(p.exe.as_str());
    if smooth_platform::stats::endable(&p.exe) {
        let b = end.center(26.0, 26.0);
        let (col, act, label) = if asked { (c.dim, Act::EndAsk(None), tr("Cancel")) } else { (c.faint, Act::EndAsk(Some(p.exe.clone())), tr("End task")) };
        ui.p.icon(g::CLOSE, b, 10.0, col);
        ui.spot(b, label, 13.0, act).detail = name.clone();
    }
    if asked {
        let b = r.cut_right(132.0).center(132.0, 28.0);
        end_button(ui, b, p, &name);
        r.cut_right(12.0);
    } else {
        numbers(ui, &mut r, p, ui.p.area().w);
    }
    ui.text(&name, r, 13.0, 400, if others { c.dim } else { c.text });
}
/// The red button that ends a program; a shade deeper, so the white words stand out on dark glass too.
fn end_button(ui: &mut Ui, b: Rect, p: &smooth_platform::stats::Process, name: &str) {
    ui.p.fill(b, 14.0, ui.c.bad.mix(smooth_core::color::Color::BLACK, 0.2));
    ui.center(tr("End task"), b, 12.5, 600, smooth_core::color::Color::WHITE);
    ui.spot(b, tr("End task"), 14.0, Act::EndExe(p.exe.clone())).detail = name.into();
}
/// A program held on top: its name and whether it has a window on the first line, with a button to let it go and
/// one to end it; its numbers under them, in the columns of the list.
fn held_card(ui: &mut Ui, card: Rect, p: &smooth_platform::stats::Process) {
    let (st, c) = (ui.st, ui.c);
    let name = st.app_name(&p.exe);
    ui.card(card);
    ui.p.stroke(card.inset(0.75, 0.75), 15.25, 1.5, c.accent.alpha(0.55));
    ui.spot(card, &name, 16.0, Act::Hold(p.exe.clone())).detail = tr("Let go").into();
    // The same columns as the list under it: the card reaches 8 past it on each side.
    let mut q = rect(card.x + 8.0, card.y + 10.0, card.w - 16.0, card.h - 20.0);
    let mut top = q.cut_top(28.0);
    q.cut_top(2.0);
    let pic = top.cut_left(24.0);
    ui.picture(&IconRef::App(p.exe.clone()), pic.center(24.0, 24.0));
    top.cut_left(10.0);
    if smooth_platform::stats::endable(&p.exe) {
        let b = top.cut_right(124.0);
        end_button(ui, b, p, &name);
        top.cut_right(8.0);
    }
    let go = top.cut_right(28.0);
    ui.p.fill(go, 14.0, c.track);
    ui.p.icon(g::UNPIN, go, 12.0, c.dim);
    ui.spot(go, tr("Let go"), 14.0, Act::Hold(p.exe.clone())).detail = name.clone();
    top.cut_right(8.0);
    ui.text(&name, top, 14.0, 600, c.text);
    let mut low = q;
    low.cut_left(34.0);
    low.cut_right(28.0);
    numbers(ui, &mut low, p, card.w - 16.0);
    let open = open_exes(st).contains(&p.exe.to_lowercase());
    let (dot, what) = if open { (c.accent, tr("Has a window open")) } else { (c.faint, tr("In the background")) };
    ui.p.circle(low.x + 3.0, low.cy(), 3.0, dot);
    low.cut_left(12.0);
    ui.text(what, low, 12.0, 400, c.dim);
}
/// What counts as a disk at full work for one program, bytes a second.
const DISK_FULL: f64 = 200.0 * 1024.0 * 1024.0;
/// How long the bar is for a part of the whole computer. A quarter of it already fills half of the bar, so that small
/// loads can be told apart, and none looks full until it is.
fn stretch(v: f32) -> f32 {
    v.clamp(0.0, 1.0).sqrt()
}
/// One number of a program, with a bar under it: how much of the whole computer that is.
fn cell_of(ui: &mut Ui, r: Rect, v: f32, value: &str, by: bool) {
    let c = ui.c;
    ui.text(value, rect(r.x, r.cy() - 14.0, r.w, 18.0), 12.0, if by { 600 } else { 400 }, if by { c.text } else { c.dim });
    let bar = rect(r.x, r.cy() + 7.0, r.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    if v > 0.0005 {
        ui.p.fill(rect(bar.x, bar.y, (bar.w * stretch(v)).max(4.0), bar.h), 2.0, load_color(&c, v));
    }
}
/// Which parts the island shows, as switches: each chip as wide as its words, the room left shared out, with a tick
/// when there is room for it.
fn chips(ui: &mut Ui, mut f: Rect) {
    let (st, c) = (ui.st, ui.c);
    let gs = st.cfg.bar.gauges;
    let label = tr("On the bar");
    let lw = ui.p.measure(label, 12.0, 400).ceil() + 12.0;
    ui.text(label, f.cut_left(lw), 12.0, 400, c.dim);
    let names = smooth_core::config::Gauges::PARTS.map(|p| match p {
        Island::Cpu => tr("CPU"),
        Island::Memory => tr("Memory"),
        Island::Disk => tr("Disks"),
        _ => tr("Network"),
    });
    let words: Vec<f32> = names.iter().map(|n| ui.p.measure(n, 12.0, 600).ceil()).collect();
    let gaps = 3.0 * 6.0;
    let ticks = words.iter().sum::<f32>() + 4.0 * (24.0 + 18.0) + gaps <= f.w;
    let natural: Vec<f32> = words.iter().map(|w| w + 24.0 + if ticks { 18.0 } else { 0.0 }).collect();
    let extra = ((f.w - gaps - natural.iter().sum::<f32>()) / 4.0).max(0.0);
    let mut x = f.x;
    for (k, p) in smooth_core::config::Gauges::PARTS.into_iter().enumerate() {
        let r = rect(x, f.y, natural[k] + extra, f.h);
        x = r.right() + 6.0;
        let on = gs.has(p);
        ui.p.fill(r, 14.0, if on { c.accent.alpha(0.2) } else { c.track });
        let mut q = r.center((words[k] + if ticks { 18.0 } else { 0.0 }).min(r.w - 8.0), r.h);
        if ticks {
            ui.p.icon(if on { g::CHECK } else { gauge_glyph(st, p) }, q.cut_left(12.0), 10.0, if on { c.accent } else { c.faint });
            q.cut_left(6.0);
        }
        ui.text(names[k], q, 12.0, 600, if on { c.text } else { c.dim });
        let s = ui.spot(r, super::settings::island_name(p), 14.0, Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.bar.gauges.flip(p))));
        s.role = Role::Toggle(on);
    }
}
fn gauge_glyph(st: &State, p: Island) -> char {
    match p {
        Island::Cpu => g::CPU,
        Island::Memory => g::MEMORY,
        Island::Disk => g::DISK,
        _ => net_glyph(st),
    }
}
/// One part of the computer. The same shape for each: its name on top; at the bottom how much of it is used, big,
/// with a line of detail under it on the left and a picture of it on the right.
fn tile(ui: &mut Ui, p: Island, r: Rect) {
    use smooth_core::config::TopBy;
    let (st, c) = (ui.st, ui.c);
    let s = &st.stats;
    let gs = st.cfg.bar.gauges;
    ui.card(r);
    if matches!((p, gs.by), (Island::Cpu, TopBy::Cpu) | (Island::Memory, TopBy::Memory) | (Island::Disk, TopBy::Disk)) {
        ui.p.stroke(r.inset(0.75, 0.75), 15.25, 1.5, c.accent.alpha(0.6));
    }
    let mut q = r.inset(super::clear(14.0, 16.0, r.h), 14.0);
    let disk = busiest_disk(st).cloned().unwrap_or_default();
    let name = match p {
        Island::Disk if disk.letter.is_ascii_alphabetic() => format!("{} {}:", tr("Disk"), disk.letter),
        _ => super::settings::island_name(p).to_string(),
    };
    let mut head = q.cut_top(16.0);
    ui.p.icon(gauge_glyph(st, p), head.cut_left(14.0), 11.0, c.dim);
    head.cut_left(6.0);
    ui.text(&name, head, 12.0, 500, c.dim);
    let sub = q.cut_bottom(16.0);
    q.cut_bottom(2.0);
    let value = q.cut_bottom(28.0);
    let block = rect(value.x, value.y, value.w, sub.bottom() - value.y);
    // The picture: a line of the last minute for what changes, a ring for what fills up.
    let ring = |ui: &mut Ui, v: f32| {
        ui.p.ring(block.right() - 21.0, block.cy(), 18.0, 5.0, v, load_color(&c, v), c.track);
        44.0
    };
    let chart = |ui: &mut Ui, part: f32, lines: &[(Vec<f32>, smooth_core::color::Color, bool)]| {
        let w = (block.w * part).clamp(48.0, 200.0);
        let box_ = rect(block.right() - w, block.y + 6.0, w, block.h - 8.0);
        for (h, col, fill) in lines {
            let mut h = h.clone();
            while h.len() < 40 {
                h.insert(0, 0.0);
            }
            ui.p.chart(box_, &h[h.len() - 40..], 1.5, *col, *fill);
        }
        w
    };
    let (big, small, room, act) = match p {
        Island::Cpu => {
            let threads = std::thread::available_parallelism().map_or(0, |n| n.get());
            let room = chart(ui, 0.42, &[(st.cpu.iter().copied().collect(), load_color(&c, s.cpu), true)]);
            (load(s.cpu), tr("Threads: {}").replace("{}", &threads.to_string()), room, sort_by(TopBy::Cpu))
        }
        Island::Memory => {
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            (load(v), format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)), ring(ui, v), sort_by(TopBy::Memory))
        }
        Island::Disk => (load(disk.busy), format!("{} {}", bytes(disk.free), tr("free")), ring(ui, disk.busy), sort_by(TopBy::Disk)),
        _ => {
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            let down = st.traffic.iter().map(|t| t.0 / peak).collect();
            let up = st.traffic.iter().map(|t| t.1 / peak).collect();
            // Speeds are long words: the picture leaves them more room.
            let room = chart(ui, 0.34, &[(down, c.accent, true), (up, c.good, false)]);
            (format!("↓ {}", speed(s.down)), format!("↑ {}", speed(s.up)), room, Act::Open(What::Widget(Island::Network)))
        }
    };
    // The number as big as there is room for, so long speeds fit beside the picture.
    let left = block.w - room - 10.0;
    let size = (24.0 * left / ui.p.measure(&big, 24.0, 600).max(1.0)).floor().clamp(14.0, 24.0);
    ui.text(&big, rect(value.x, value.y, left, value.h), size, 600, c.text);
    ui.text(&small, rect(sub.x, sub.y, left, sub.h), 11.5, 400, c.dim);
    ui.spot(r, &name, 16.0, act);
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&load(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// A program's share, always with its tenth.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = format!("{p:.1}%");
    if smooth_core::i18n::comma() {
        s.replace('.', ",")
    } else {
        s
    }
}
fn top(ui: &mut Ui, mut a: Rect, memory: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.text(if memory { tr("Takes the most memory") } else { tr("Works the hardest") }, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(8.0);
    for p in st.top.iter().filter(|p| !p.exe.is_empty()).take(TOP) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(8.0);
        ui.right(&if memory { bytes(p.memory) } else { share(p.cpu) }, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

const AIR: f32 = 56.0;
pub fn air_name(level: usize) -> &'static str {
    match level {
        0 => tr("Good air"),
        1 => tr("Moderate air"),
        2 => tr("Unhealthy for sensitive people"),
        3 => tr("Unhealthy air"),
        4 => tr("Very unhealthy air"),
        _ => tr("Hazardous air"),
    }
}
/// The way to the map with the stations, at the foot of a panel.
const MAP: f32 = 34.0;
fn map_button(ui: &mut Ui, r: Rect) {
    ui.button(r, Some(g::GLOBE), tr("Map of the air"), Kind::Normal, Act::AirMap);
}
const LEVEL_ROW: f32 = 26.0;
const LEVELS: [&str; 6] = ["0–50", "51–100", "101–150", "151–200", "201–300", "301+"];
/// How tall the panel of the air is with rows this high for what the numbers mean.
fn air_height(row: f32) -> f32 {
    2.0 * pad() + 32.0 + AIR + 8.0 + 24.0 + if row > 0.0 { 6.0 * row + 8.0 } else { 0.0 } + MAP
}
/// The air by itself: what it is now, where that is on the scale, and what the scale says.
fn air_panel(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut head = rect(a.x, a.y, a.w, 32.0);
    // Opened from the weather, it leads back there.
    if st.weather.is_some() && !st.cfg.bar.order.contains(&Island::Air) {
        ui.icon_button(head.cut_left(26.0).offset(-4.0, -4.0).center(30.0, 30.0), g::BACK, tr("Weather"), Act::Open(What::Weather));
        head.cut_left(4.0);
    }
    title(ui, &mut head, tr("Air quality"), st.air.as_ref().map_or("", |x| x.city.as_str()));
    a.cut_top(32.0);
    let foot = a.cut_bottom(MAP);
    map_button(ui, foot);
    let Some(x) = &st.air else {
        return ui.text(tr("Connect IQAir"), a.cut_top(AIR), 13.0, 400, c.dim);
    };
    // A wide panel says beside it what the air is made of.
    if a.w >= AIR_WIDE {
        let mut side = a.cut_right((a.w * 0.5).round());
        side.cut_left(12.0);
        side.cut_bottom(8.0);
        air_details(ui, side, x);
    }
    air(ui, a.cut_top(AIR), x);
    a.cut_top(8.0);
    // Six equal parts, though the numbers in them are not: the marker goes by its part and its place in it.
    let bar = a.cut_top(16.0);
    let level = x.level().min(5);
    let parts = rect(bar.x, bar.cy() - 3.0, bar.w, 6.0).columns(6, 3.0);
    for (n, r) in parts.iter().enumerate() {
        ui.p.fill(*r, 3.0, air_color(n).alpha(if n == level { 1.0 } else { 0.45 }));
    }
    let (from, to) = [(0.0, 50.0), (50.0, 100.0), (100.0, 150.0), (150.0, 200.0), (200.0, 300.0), (300.0, 500.0)][level];
    let at = parts[level].x + parts[level].w * ((x.aqi as f32 - from) / (to - from)).clamp(0.0, 1.0);
    ui.p.circle(at, bar.cy(), 7.0, c.text);
    ui.p.circle(at, bar.cy(), 4.5, air_color(level));
    a.cut_top(8.0);
    a.cut_bottom(8.0);
    let row = a.h / 6.0;
    if row < 20.0 {
        return;
    }
    for (n, says) in LEVELS.iter().enumerate() {
        let r = a.cut_top(row);
        let now = n == level;
        if now {
            ui.p.fill(r.inset(0.0, 1.0), 9.0, c.card);
        }
        let mut q = r.inset(12.0, 0.0);
        ui.p.circle(q.x + 5.0, q.cy(), 5.0, air_color(n));
        q.cut_left(20.0);
        ui.right(says, q.cut_right(64.0), 12.0, 600, if now { c.text } else { c.dim });
        let weight = if now { 600 } else { 400 };
        ui.text(air_name(n), q, ui.fitted(air_name(n), q.w, 12.5, weight, 0.85), weight, if now { c.text } else { c.dim });
    }
}
/// From this width on the panel of the air has two halves.
const AIR_WIDE: f32 = 560.0;
/// The numbers beside the scale: the city, the last day, and what is in the air against what the WHO advises.
fn air_details(ui: &mut Ui, mut a: Rect, x: &smooth_core::feeds::Air) {
    use smooth_core::feeds::AirMore;
    let c = ui.c;
    let index = |aqi: u32| Some(air_color(smooth_core::feeds::Air { aqi, main: "", city: String::new(), at: 0 }.level()));
    let mut all = vec![(tr("Across the city").to_string(), x.aqi.to_string(), "IQAir".to_string(), index(x.aqi))];
    if let Some(m) = &ui.st.air_more {
        if let Some(d) = m.day {
            all.push((tr("Average in 24 hours").into(), d.to_string(), "AQI".into(), index(d)));
        }
        for ((name, part), norm) in AirMore::NAMES.into_iter().zip(m.parts).zip(AirMore::NORMS) {
            let Some(v) = part else { continue };
            let v_text = if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") };
            let v_text = if smooth_core::i18n::comma() { v_text.replace('.', ",") } else { v_text };
            all.push((format!("{name}, {}", tr("µg/m³")), v_text, format!("{} {norm:.0}", tr("norm")), (v > norm).then_some(c.warn)));
        }
        let note = a.cut_bottom(18.0);
        a.cut_bottom(4.0);
        let says = tr("Substances: Open-Meteo's estimate, norms of the WHO");
        ui.text(says, note, ui.fitted(says, note.w, 11.0, 400, 0.85), 400, c.faint);
    }
    let gap = 8.0;
    let rows = (((a.h + gap) / (50.0 + gap) + 0.02) as usize).min(all.len().div_ceil(2));
    if rows == 0 {
        return;
    }
    let (wide, high) = ((a.w - gap) / 2.0, ((a.h + gap) / rows as f32 - gap).min(92.0));
    for (n, (name, value, sub, mark)) in all.into_iter().take(rows * 2).enumerate() {
        let r = rect(a.x + (n % 2) as f32 * (wide + gap), a.y + (n / 2) as f32 * (high + gap), wide, high);
        ui.card(r);
        let q = r.inset(super::clear(12.0, 16.0, r.h), 0.0);
        ui.text(&name, rect(q.x, q.cy() - 20.0, q.w, 17.0), 11.5, 400, c.faint);
        let line = rect(q.x, q.cy() - 2.0, q.w, 22.0);
        // The colours of the index are too pale for words on a light panel: a dot has them.
        let dot = if n == 0 || sub == "AQI" { mark } else { None };
        ui.text(&value, line, 15.5, 600, mark.filter(|_| dot.is_none()).unwrap_or(c.text));
        let mut used = ui.p.measure(&value, 15.5, 600) + 10.0;
        if let Some(col) = dot {
            ui.p.circle(line.x + used + 1.0, line.cy(), 4.0, col);
            used += 12.0;
        }
        ui.right(&sub, rect(line.x + used, line.y + 1.0, (line.w - used).max(0.0), line.h), 12.0, 400, c.dim);
    }
}
/// How clean the air is: the index, what it means, what there is the most of, and who measured it when.
fn air(ui: &mut Ui, r: Rect, x: &smooth_core::feeds::Air) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut q = r.inset(12.0, 8.0);
    let col = air_color(x.level());
    let badge = q.cut_left(48.0).center(48.0, 32.0);
    ui.p.fill(badge, 10.0, col);
    ui.center(&x.aqi.to_string(), badge, 16.0, 600, smooth_core::color::rgb(0x101014));
    let name = air_name(x.level());
    q.cut_left(12.0);
    // The words matter more than the mask: in a narrow panel it makes way for them.
    if ui.p.measure(name, 12.0, 600) <= q.w - 38.0 {
        super::bar::gas_mask(ui, q.cut_right(30.0).center(28.0, 28.0), col);
        q.cut_right(8.0);
    }
    ui.text(name, rect(q.x, q.cy() - 19.0, q.w, 20.0), ui.fitted(name, q.w, 13.5, 600, 0.8), 600, c.text);
    let age = super::home::ago(st, x.at);
    let join = |v: &[&str]| v.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" \u{b7} ");
    let whole = join(&["AQI", x.main, "IQAir", &x.city, &age]);
    // The town is over the panel already.
    let sub = if ui.p.measure(&whole, 12.0, 400) <= q.w { whole } else { join(&["AQI", x.main, "IQAir", &age]) };
    ui.text(&sub, rect(q.x, q.cy() + 1.0, q.w, 18.0), 12.0, 400, c.dim);
}
/// The height of a day, and of the weather with this many of them.
const DAY_ROW: f32 = 27.0;
fn weather_height(st: &State, row: f32, days: usize) -> f32 {
    2.0 * pad() + 204.0 + if st.air.is_some() { AIR + 8.0 } else { 0.0 } + row * days as f32 + 8.0 + MAP
}
fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))), (tr("Humidity"), format!("{:.0}%", w.humidity))]) {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    let foot = a.cut_bottom(MAP);
    a.cut_bottom(8.0);
    let [rain, stations] = foot.columns(2, 8.0)[..] else { return };
    ui.button(rain, Some(g::GLOBE), tr("Rain map"), Kind::Normal, Act::RainMap);
    map_button(ui, stations);
    a.cut_top(8.0);
    if let Some(x) = &st.air {
        let r = a.cut_top(AIR);
        air(ui, r, x);
        ui.spot(r, tr("Air quality"), 14.0, Act::Open(What::Widget(Island::Air)));
        a.cut_top(8.0);
    }
    let hours = a.cut_top(92.0);
    ui.card(hours);
    // Every other hour; a wide panel has room for each.
    let most = (hours.w / 52.0).floor().max(1.0) as usize;
    let (step, n) = if most >= w.hours.len() { (1, w.hours.len()) } else { (2, most.min(w.hours.len().div_ceil(2))) };
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(n.max(1), 0.0).into_iter().zip(w.hours.iter().step_by(step)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { format!("{rain:.0}%") } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(8.0);
    // What a larger panel has room for: beside the days when it is wide, under them when it is tall.
    if let Some(m) = &w.more {
        if a.w >= 600.0 {
            let mut side = a.cut_right((a.w * 0.5).round());
            side.cut_left(12.0);
            details(ui, side, w, m);
        } else {
            let spare = a.h - w.days.len() as f32 * DAY_ROW - 8.0;
            if spare >= TILE_LEAST {
                let r = a.cut_bottom(spare);
                a.cut_bottom(8.0);
                details(ui, r, w, m);
            }
        }
    }
    // As many days as fit, and what is left over spread among them.
    let days = ((a.h / DAY_ROW + 0.05) as usize).clamp(1, w.days.len().max(1));
    let each = (a.h / days as f32).clamp(DAY_ROW - 1.0, DAY_ROW * 1.8);
    let (lo, hi) = w.days.iter().take(days).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(days).enumerate() {
        let mut r = a.cut_top(each);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        if r.w >= 260.0 {
            let chance = w.rain.get(n).map_or(0.0, |x| x.0);
            ui.right(&if chance >= 10.0 { format!("{chance:.0}%") } else { String::new() }, r.cut_left(44.0), 12.0, 400, c.accent);
        }
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
const TILE_LEAST: f32 = 58.0;
/// The numbers beside the forecast, the more telling ones first: as many as there is room for.
fn details(ui: &mut Ui, a: Rect, w: &smooth_core::feeds::Weather, m: &smooth_core::feeds::More) {
    let (st, c) = (ui.st, ui.c);
    let gap = 8.0;
    // The countries that read a barometer in millimetres of mercury read it for the height they live at.
    let pressure = if matches!(smooth_core::i18n::code(), "ru" | "uk" | "uz") { format!("{:.0} {}", m.pressure * 0.750_062, tr("mmHg")) } else { format!("{:.0} {}", m.sea, tr("hPa")) };
    let (chance, mm) = w.rain.first().copied().unwrap_or_default();
    let fall = if mm > 0.0 && mm < 10.0 { format!("{mm:.1}") } else { format!("{mm:.0}") };
    let fall = if smooth_core::i18n::comma() { fall.replace('.', ",") } else { fall };
    let uv = [tr("Low"), tr("Moderate"), tr("High"), tr("Very high")][m.uv_level()];
    let sight = if m.sight < 1000.0 { format!("{:.1}", m.sight / 1000.0) } else { format!("{:.0}", m.sight / 1000.0) };
    let mut all = vec![
        (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h")), format!("{}  {} {:.0}", m.arrow(), tr("gusts"), m.gusts)),
        (tr("Rain and snow today"), format!("{fall} {}", tr("mm")), format!("{chance:.0}%")),
        (tr("Pressure"), pressure, String::new()),
        (tr("UV index"), format!("{:.0}", m.uv), uv.to_string()),
        (tr("Visibility"), format!("{sight} {}", tr("km")), String::new()),
        (tr("Dew point"), degrees(st, m.dew), String::new()),
        (tr("Cloud cover"), format!("{:.0}%", m.clouds), String::new()),
    ];
    if m.sunrise != m.sunset {
        all.insert(4, (tr("Sunrise and sunset"), format!("{} \u{2013} {}", st.clock(m.sunrise as i64), st.clock(m.sunset as i64)), String::new()));
    }
    let cols = ((a.w + gap) / 185.0).floor() as usize;
    // Two or four beside each other: with three the last row would have a hole.
    let cols = [1, 1, 2, 2, 4][cols.min(4)];
    let rows = (((a.h + gap) / (TILE_LEAST + gap) + 0.02) as usize).min(all.len().div_ceil(cols));
    if rows == 0 {
        return;
    }
    let high = ((a.h + gap) / rows as f32 - gap).min(92.0);
    for (n, (name, value, sub)) in all.into_iter().take(rows * cols).enumerate() {
        let wide = (a.w - gap * (cols - 1) as f32) / cols as f32;
        let r = rect(a.x + (n % cols) as f32 * (wide + gap), a.y + (n / cols) as f32 * (high + gap), wide, high);
        ui.card(r);
        let q = r.inset(super::clear(12.0, 16.0, r.h), 0.0);
        ui.text(name, rect(q.x, q.cy() - 21.0, q.w, 17.0), 11.5, 400, c.faint);
        let line = rect(q.x, q.cy() - 2.0, q.w, 22.0);
        ui.text(&value, line, 15.5, 600, c.text);
        if !sub.is_empty() {
            let used = ui.p.measure(&value, 15.5, 600) + 10.0;
            ui.right(&sub, rect(line.x + used, line.y + 1.0, (line.w - used).max(0.0), line.h), 12.0, 400, c.dim);
        }
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {} {}", window_name(w), tr("at this pace runs out in"), span(s)))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE + 8.0
}
fn plans_height(st: &State) -> f32 {
    plans(st).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(16.0, 12.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(&p.maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(8.0);
    if now - p.seen > 600 {
        let old = format!("{} {}", tr("Last seen"), span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => format!("{} {}", tr("resets in"), span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.p.fill(bar, 3.5, load_track(&c, v));
        if shown > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(7.0), 7.0), 3.5, load_color(&c, v));
        }
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(
            &plural(p.spare as u64, "reset left to use", "resets left to use", ["reset do wykorzystania", "resety do wykorzystania", "resetów do wykorzystania"]),
            q.cut_top(LINE),
            12.0,
            400,
            c.dim,
        );
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        let side = super::clear(13.0, 16.0, r.h);
        ui.text(&v.to_string(), rect(r.x + side, r.y + 7.0, r.w - side - 7.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + side, r.y + 31.0, r.w - side - 7.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(8.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(8.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    // One that is carried fills its surface, which is rounder than the box around one of several.
    let side = if closes { super::clear(10.0, 15.0, r.h) } else { super::clear_of(&What::Carried(w.hwnd), 10.0, r.h) };
    let mut h = rect(r.x + side, r.y + 4.0, r.w - side - 4.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, 9.0, ui.c.card);
    ui.out.thumbs.push((w.hwnd, shot));
    // Windows keeps the last picture of one that is minimised. Where it has none, this is seen instead.
    if !w.minimized {
        return;
    }
    if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, 9.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        for p in &all {
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, rect(r.x, r.y, r.w, r.h - 10.0), p);
        }
        return;
    }
    if *w == What::Widget(Island::System) {
        return programs(ui);
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn the_small_task_manager_holds_finds_and_puts_open_programs_first() {
        let mut st = example();
        let exe = |n: usize| format!(r"C:\Apps\App{n}.exe");
        // 70 programs, the hungriest first; the last one has a window open.
        st.top = (0..70).map(|n| smooth_platform::stats::Process { exe: exe(n), cpu: 1.0 - n as f32 / 100.0, memory: 1, io: 0.0 }).collect();
        st.wins[0].exe = exe(69);
        let (list, rest, all) = listed(&st);
        assert_eq!((list.len(), all, list[0].exe.as_str()), (LISTED, 70, exe(69).as_str()));
        assert_eq!(list[1].exe, exe(0));
        // Nothing is lost: what does not fit is added up at the end.
        assert!((list.iter().chain(&rest).map(|p| p.cpu).sum::<f32>() - st.top.iter().map(|p| p.cpu).sum::<f32>()).abs() < 1e-3);
        // Running ones under a name of their own, then a divider with how many run in the background.
        let names: Vec<_> = lines(&st).iter().filter_map(|l| if let Line::Group(n, c) = l { Some((*n, *c)) } else { None }).collect();
        assert_eq!(names, vec![(tr("Running"), 1), (tr("In the background"), 69)]);
        assert!(matches!(&lines(&st)[1], Line::Program(p, true) if p.exe == exe(69)));
        st.cfg.bar.gauges.open_first = false;
        assert_eq!(listed(&st).0[0].exe, exe(0));
        assert!(!lines(&st).iter().any(|l| matches!(l, Line::Group(..))));
        // One held is on top and out of the list; held ones that have ended are gone.
        st.held = vec![exe(5), exe(99)];
        assert_eq!(held(&st).iter().map(|p| p.exe.clone()).collect::<Vec<_>>(), vec![exe(5)]);
        assert!(!listed(&st).0.iter().any(|p| p.exe == exe(5)));
        // Typing finds by the name of the file; what is left of the finds goes together, not everything else.
        st.drafts.insert(Field::Processes, smooth_core::edit::TextBox::new("app6"));
        let (list, rest, _) = listed(&st);
        assert_eq!(list.iter().map(|p| p.exe.clone()).collect::<Vec<_>>(), std::iter::once(6).chain(60..70).map(exe).collect::<Vec<_>>());
        assert!(rest.is_none());
    }
    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1, loose: false, slim: 0.0 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }
}
