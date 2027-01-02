//! The first run, and the setup wizard afterwards: five short steps under a small screen that shows each choice at once.
use super::scene::{self, Show, LIKED};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (720.0, 632.0);
/// The last page, and the step where things are tried on the real bar.
pub const LAST: u8 = 6;
pub const TRY: u8 = 4;
const STEPS: u8 = 5;
const SCREEN: f32 = 208.0;
const ROW: f32 = 48.0;

type Pick = (&'static str, bool, Change);

pub fn draw(ui: &mut Ui, step: u8) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(32.0, 28.0);
    let screen = a.cut_top(SCREEN);
    let show = match step {
        1 => Show::Home,
        // What was chosen last is what the screen is about.
        2 if st.tried_notes => Show::Note,
        2 => Show::Home,
        3 => Show::Isles,
        TRY => Show::Torn,
        5 => Show::Taskbar,
        _ => Show::Bar,
    };
    scene::draw(ui, &st.cfg, show, screen, 1.12);
    if step > 0 && step < LAST {
        let r = rect(screen.right() - 38.0, screen.y + 8.0, 30.0, 30.0);
        ui.p.fill(r, 15.0, smooth_core::color::Color::BLACK.alpha(0.38));
        ui.p.icon(g::CLOSE, r, 12.0, smooth_core::color::Color::WHITE);
        ui.spot(r, tr("Close"), 15.0, Act::Close);
    }
    a.cut_top(20.0);
    let foot = a.cut_bottom(40.0);
    feet(ui, foot, step);
    let (title, sub) = match step {
        0 => (tr("Setting up Glide Island"), tr("Five steps, about a minute. Any of them can be skipped and changed later in the settings.")),
        1 => (tr("Appearance"), tr("Changes are seen on the bar at once.")),
        2 => (tr("Bar"), tr("Where it stands and how its windows open.")),
        3 => (tr("Islands"), tr("Apps, the dynamic island and the clock are always there. The rest is up to you.")),
        TRY => (tr("Handling"), tr("Try it on the bar itself. Each step ticks itself off.")),
        5 => (tr("Instead of the taskbar"), tr("When the program quits, everything is as it was.")),
        _ => (tr("Done"), tr("All of this can be changed at any time.")),
    };
    ui.text(title, a.cut_top(30.0), 21.0, 600, c.text);
    ui.text(sub, a.cut_top(22.0), 13.0, 400, c.dim);
    a.cut_top(14.0);
    match step {
        0 => {
            for (gl, t) in [
                (g::BRUSH, tr("Appearance: theme, corners, spacing")),
                (g::TASKBAR, tr("Bar: its place on the screen and the islands on it")),
                (g::MOUSE, tr("Handling: moving, menus, separate windows")),
                (g::UNDO, tr("The Windows taskbar can be brought back at any time")),
            ] {
                let mut r = a.cut_top(32.0);
                ui.p.icon(gl, r.cut_left(20.0), 15.0, c.accent);
                r.cut_left(12.0);
                ui.text(t, r, 13.5, 400, c.text);
            }
        }
        1 => {
            let l = &st.cfg.look;
            let theme = |t: Theme| -> Change { Rc::new(move |c| c.look.theme = t) };
            row(
                ui,
                &mut a,
                tr("Theme"),
                "",
                vec![
                    (tr("Dark"), l.theme == Theme::Dark, theme(Theme::Dark)),
                    (tr("Light"), l.theme == Theme::Light, theme(Theme::Light)),
                    (tr("Like Windows"), l.theme == Theme::Auto, theme(Theme::Auto)),
                ],
            );
            let round = Roundness::ALL
                .into_iter()
                .map(|r| -> Pick { (super::settings::roundness_name(r).0, l.radius.is_none() && l.roundness == r, Rc::new(move |c: &mut Config| (c.look.roundness, c.look.radius) = (r, None))) })
                .collect();
            row(ui, &mut a, tr("Corners"), "", round);
            let ready = std::iter::once(None)
                .chain(Ready::ALL.map(Some))
                .map(|r| -> Pick { (super::settings::ready_name(r).0, Ready::active(&st.cfg, r), Rc::new(move |c: &mut Config| Ready::wear(c, r))) })
                .collect();
            row(ui, &mut a, tr("Ready looks"), "", ready);
            let air = |x: Air| -> Change { Rc::new(move |c| c.look.air = x) };
            row(
                ui,
                &mut a,
                tr("Airiness"),
                "",
                vec![(tr("Compact"), l.air == Air::Compact, air(Air::Compact)), (tr("As usual"), l.air == Air::Normal, air(Air::Normal)), (tr("Spacious"), l.air == Air::Airy, air(Air::Airy))],
            );
        }
        2 => {
            let b = &st.cfg.bar;
            let edge = |e: Edge| -> Change { Rc::new(move |c| c.bar.move_to(e)) };
            row(ui, &mut a, tr("Place on the screen"), "", vec![(tr("Bottom"), b.edge == Edge::Bottom, edge(Edge::Bottom)), (tr("Top"), b.edge == Edge::Top, edge(Edge::Top))]);
            let grow = |on: bool| -> Change { Rc::new(move |c| c.bar.dynamic = on) };
            row(
                ui,
                &mut a,
                tr("Windows of the bar"),
                tr("Home panel, Start and quick settings"),
                vec![(tr("Above the island"), !b.dynamic, grow(false)), (tr("Out of the island"), b.dynamic, grow(true))],
            );
            let al = &st.cfg.alerts;
            let now = al.in_pill.then_some(al.place);
            let at = |p: AlertPlace| -> Change { Rc::new(move |c| (c.alerts.in_pill, c.alerts.place) = (true, p)) };
            row(
                ui,
                &mut a,
                tr("Notifications"),
                "",
                vec![
                    (tr("Above the island"), now == Some(AlertPlace::Above), at(AlertPlace::Above)),
                    (tr("On the island"), now == Some(AlertPlace::Island), at(AlertPlace::Island)),
                    (tr("In the corner"), now == Some(AlertPlace::Corner), at(AlertPlace::Corner)),
                    (tr("Do not show"), now.is_none(), Rc::new(|c| c.alerts.in_pill = false)),
                ],
            );
        }
        3 => {
            for pair in LIKED.chunks(4) {
                let line = a.cut_top(56.0);
                a.cut_top(10.0);
                for (i, r) in pair.iter().zip(line.columns(4, 10.0)) {
                    tile(ui, r, *i);
                }
            }
        }
        TRY => {
            let cards = [
                (tr("Move an island"), tr("Take an island with the mouse and carry it to another place or another edge.")),
                (tr("Open its menu"), tr("Right-click an island: set it up or hide it.")),
                (tr("Tear off a window"), tr("Open the home panel and pull it by an empty place. The cross puts it back.")),
            ];
            let next = st.tried.iter().position(|t| !t);
            for (n, (r, (name, how))) in a.cut_top(112.0).columns(3, 10.0).into_iter().zip(cards).enumerate() {
                let done = st.tried[n];
                ui.p.fill(r, 16.0, c.card);
                if next == Some(n) {
                    ui.p.stroke(r.inset(0.75, 0.75), 15.0, 1.5, c.accent);
                }
                let mut q = r.inset(super::clear(14.0, 16.0, r.h).max(16.0), 12.0);
                let mut head = q.cut_top(20.0);
                let dot = head.cut_left(18.0).center(18.0, 18.0);
                ui.p.fill(dot, 9.0, if done { c.accent } else { c.track });
                if done {
                    ui.p.icon(g::CHECK, dot, 9.0, c.on_accent);
                } else {
                    ui.center(&(n + 1).to_string(), dot, 10.5, 600, c.dim);
                }
                head.cut_left(8.0);
                let size = ui.fitted(name, head.w, 13.5, 600, 0.85);
                ui.text(name, head, size, 600, c.text);
                q.cut_top(5.0);
                ui.para(how, q, 12.0, c.dim);
            }
        }
        5 => {
            let on = &st.cfg.general;
            switch(ui, &mut a, tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), on.replace_taskbar, Act::Set(Rc::new(|c| c.general.replace_taskbar ^= true)));
            let keys = on.win_key && on.alt_tab;
            switch(
                ui,
                &mut a,
                tr("Windows key and Alt+Tab"),
                tr("Open Start and the window switcher from here"),
                keys,
                Act::Set(Rc::new(move |c| (c.general.win_key, c.general.alt_tab) = (!keys, !keys))),
            );
            switch(ui, &mut a, tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
        }
        _ => {
            for (keys, what) in [
                (vec!["Win"], tr("Start and search")),
                (vec![tr("Right click")], tr("Menu of an island and the settings")),
                (vec!["Win", "A"], tr("Quick settings")),
                (vec![tr("Settings"), tr("Basics")], tr("Go through the wizard again")),
            ] {
                let mut r = a.cut_top(34.0);
                let mut left = r.cut_left(250.0);
                for k in keys {
                    let w = ui.p.measure(k, 12.0, 600).ceil() + 20.0;
                    let q = left.cut_left(w).center(w, 24.0);
                    left.cut_left(6.0);
                    ui.p.fill(q, 7.0, c.track);
                    ui.center(k, q, 12.0, 600, c.text);
                }
                ui.text(what, r, 13.5, 400, c.text);
            }
        }
    }
}

/// How far along it is, and the ways on, back and past.
fn feet(ui: &mut Ui, mut foot: Rect, step: u8) {
    let c = ui.c;
    if (1..=STEPS).contains(&step) {
        let mut x = foot.x;
        for i in 1..=STEPS {
            let w = if i == step { 21.0 } else { 7.0 };
            ui.p.fill(
                rect(x, foot.cy() - 3.5, w, 7.0),
                3.5,
                if i == step {
                    c.accent
                } else if i < step {
                    c.accent.alpha(0.55)
                } else {
                    c.track
                },
            );
            x += w + 7.0;
        }
    }
    let to = |n: u8| Act::Open(What::Welcome(n));
    let (next, other, back) = match step {
        0 => ((tr("Begin"), to(1)), Some((tr("Skip the setup"), Act::Close)), None),
        LAST => ((tr("Close"), Act::Close), Some((tr("Open settings"), Act::Open(What::Settings(Page::General)))), None),
        n => ((tr("Continue"), to(n + 1)), Some((tr("Skip the step"), to(n + 1))), (n > 1).then(|| (tr("Back"), to(n - 1)))),
    };
    let wide = |ui: &Ui, s: &str| ui.p.measure(s, 13.0, 600).ceil() + 32.0;
    let w = wide(ui, next.0).max(140.0);
    ui.button(foot.cut_right(w), None, next.0, Kind::Primary, next.1);
    for (label, act) in [other, back].into_iter().flatten() {
        foot.cut_right(8.0);
        let w = wide(ui, label);
        ui.button(foot.cut_right(w), None, label, Kind::Quiet, act);
    }
}

fn card(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str, ctl: f32) -> (Rect, f32) {
    let r = a.cut_top(ROW);
    a.cut_top(10.0);
    ui.p.fill(r, 16.0, ui.c.card);
    let pad = super::clear(16.0, 16.0, r.h).max(18.0);
    let q = r.inset(pad, 0.0);
    let w = q.w - ctl - 12.0;
    let y = if sub.is_empty() { q.y } else { q.cy() - 18.0 };
    let size = ui.fitted(title, w, 13.5, 600, 0.85);
    ui.text(title, rect(q.x, y, w, if sub.is_empty() { q.h } else { 19.0 }), size, 600, ui.c.text);
    if !sub.is_empty() {
        let size = ui.fitted(sub, w, 12.0, 400, 0.85);
        ui.text(sub, rect(q.x, y + 18.0, w, 17.0), size, 400, ui.c.dim);
    }
    (r, pad)
}
fn row(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str, items: Vec<Pick>) {
    let need: f32 = items.iter().map(|i| ui.p.measure(i.0, 12.5, 600).ceil() + 24.0).sum::<f32>() + 6.0;
    let w = need.min(a.w * 0.72);
    let (r, _) = card(ui, a, title, sub, w);
    let v: Vec<_> = items.into_iter().map(|(l, on, f)| (l.to_string(), on, Act::Set(f))).collect();
    let from = ui.out.spots.len();
    ui.segments(rect(r.right() - 7.0 - w, r.y + 7.0, w, r.h - 14.0), &v);
    ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
}
fn switch(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str, on: bool, act: Act) {
    let (r, pad) = card(ui, a, title, sub, 44.0);
    ui.toggle(r, pad, 16.0, on, title, act);
}
/// Toggling the tile twice must not merge independent gauges or move them to the front.
pub fn toggle_resources(b: &mut Bar, saved: &mut Vec<(usize, Island)>) {
    let resource = |i: Island| i == Island::System || Gauges::PARTS.contains(&i);
    if b.order.iter().any(|i| resource(*i)) {
        *saved = b.order.iter().copied().enumerate().filter(|(_, i)| resource(*i)).collect();
        b.order.retain(|i| !resource(*i));
    } else if saved.is_empty() {
        b.merge_gauges();
    } else {
        for (at, i) in saved.drain(..) {
            b.order.insert(at.min(b.order.len()), i);
        }
    }
}
#[test]
fn resources_restore_split_order() {
    let mut c = Config::default();
    let mut saved = vec![];
    for order in [vec![Island::Apps, Island::Cpu, Island::Status, Island::Memory, Island::Clock], vec![Island::Apps, Island::System, Island::Status, Island::Clock]] {
        c.bar.order = order.clone();
        toggle_resources(&mut c.bar, &mut saved);
        c.repair();
        assert_eq!(c.bar.order, vec![Island::Apps, Island::Status, Island::Clock]);
        toggle_resources(&mut c.bar, &mut saved);
        c.repair();
        assert_eq!(c.bar.order, order);
    }
}
/// An island to have on the bar or not.
fn tile(ui: &mut Ui, r: Rect, i: Island) {
    let (st, c) = (ui.st, ui.c);
    let has = |x: &Island| st.cfg.bar.order.contains(x);
    // The resources are one island or four.
    let on = has(&i) || i == Island::System && Gauges::PARTS.iter().any(has);
    let glyph = match i {
        Island::Weather => g::SUN,
        Island::System => g::CPU,
        Island::Clip => g::PASTE,
        Island::Charge => g::BATTERY[8],
        Island::Games => g::GAMEPAD,
        Island::Ai => g::BOLT,
        Island::Calculator => g::CALC,
        _ => g::CAMERA,
    };
    ui.p.fill(r, 16.0, if on { c.accent.alpha(0.18) } else { c.card });
    if on {
        ui.p.stroke(r.inset(0.75, 0.75), 15.0, 1.5, c.accent);
    }
    let mut q = r.inset(super::clear(14.0, 16.0, r.h).max(14.0), 6.0);
    ui.p.icon(glyph, q.cut_left(18.0), 16.0, if on { c.accent } else { c.dim });
    q.cut_left(10.0);
    let name = if i == Island::Clip { tr("Clipboard") } else { super::settings::island_name(i) };
    if ui.p.measure(name, 13.0, 600) <= q.w {
        ui.text(name, q, 13.0, 600, c.text);
    } else {
        let h = ui.p.height(name, 12.0, 400, q.w).min(q.h);
        ui.para(name, rect(q.x, q.cy() - h / 2.0, q.w, h + 2.0), 12.0, c.text);
    }
    let act = if i == Island::System { Act::WelcomeResources } else { Act::Set(Rc::new(move |c: &mut Config| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })) };
    ui.spot(r, name, 16.0, act).role = Role::Toggle(on);
}
