//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod calendar;
pub mod clips;
pub mod clock;
pub mod flags;
pub mod games;
pub mod hints;
pub mod home;
pub mod menu;
pub mod note;
pub mod planner;
pub mod quick;
pub mod scene;
pub mod settings;
pub mod start;
pub mod switcher;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    pub const KEYBOARD: u32 = 1 << 25;
    /// The second hand of the clock face.
    pub const SECONDS: u32 = 1 << 26;
    pub const CHARGE: u32 = 1 << 27;
    /// Only where something is changed: nothing has to be painted again.
    pub const PLACE: u32 = 1 << 28;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Changes => tr("Changelog").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Calendar => tr("Calendar").into(),
        What::Planner => tr("Notes and reminders").into(),
        What::Clock => tr("Clock").into(),
        What::Note | What::Notes | What::Ferried(_) => tr("Notifications").into(),
        What::Layouts | What::Picker => tr("Keyboard layout").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Lifted(i) => st.tray.get(*i).map_or(String::new(), |t| t.tip.clone()),
        What::Settings(_) | What::Tune(_) => tr("Settings").into(),
        What::Welcome(_) => crate::logo::NAME.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(Menu::Reset) => tr("Are you sure?").into(),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => games::tipped(st, t).map_or_else(|| t.clone(), |(_, i)| i.name),
        What::Island(i) | What::Widget(i) => st.isle_name(*i),
    }
}

/// The same with what was put into an island.
pub fn topics_of(st: &State, w: &What) -> u32 {
    let parts = if let What::Island(i) = w { st.cfg.bar.parts(*i) } else { vec![] };
    // The icons of the tray may stand on the island of the network.
    let tray = if st.cfg.bar.tray_inside && *w == What::Island(smooth_core::config::Island::Status) { topic::TRAY | topic::ICONS } else { 0 };
    // What has a handle shows it as soon as the pointer comes: islands put together, and several icons of the tray.
    let handle = if matches!(w, What::Island(i) if bar::has_handle(st, *i)) { topic::VIEW } else { 0 };
    parts.into_iter().fold(topics(w) | tray | handle, |t, i| t | topics(&What::Island(i)))
}
pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Island(I::Status) => NET | SOUND | POWER | PRIVACY | KEYBOARD,
        What::Island(I::Clock) => CLOCK | NOTES,
        What::Island(i) if i.tray() => TRAY | ICONS,
        What::Island(I::Charge) => CHARGE,
        What::Island(I::Timer | I::Alarm) => TIMER,
        What::Island(I::Weather) => WEATHER | CLOCK,
        What::Island(I::Layout) => KEYBOARD,
        // The same whatever happens.
        What::Island(I::Clean | I::Calculator | I::Snip | I::Maps) => 0,
        What::Island(I::Games) => ICONS,
        What::Island(I::Shelf) | What::Widget(I::Shelf) => ICONS | VIEW,
        What::Widget(I::Air) => WEATHER | CLOCK | VIEW,
        What::Island(I::Clip) => LISTS,
        What::Island(I::Air) => WEATHER,
        What::Widget(I::Games) => ICONS | VIEW | EDIT,
        What::Widget(I::Charge) => CHARGE | VIEW,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory | I::Cpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::System) => STATS,
        What::Widget(I::System) => STATS | ICONS | NET | VIEW | EDIT,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        // Notes on the bar.
        What::Island(_) => LISTS | VIEW,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | SOUND | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Changes => VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER | VIEW,
        What::Calendar => AGENDA | LISTS | CLOCK | EDIT | VIEW,
        What::Planner => LISTS | CLOCK | EDIT | VIEW,
        What::Clock => CLOCK | SECONDS | VIEW,
        What::Note => NOTES | ICONS,
        What::Notes => NOTES | ICONS | CLOCK | VIEW,
        What::Ferried(_) => NOTES,
        What::Layouts => KEYBOARD | VIEW,
        What::Picker => KEYBOARD | VIEW | EDIT,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Lifted(_) => TRAY | ICONS,
        What::Menu(_) | What::Tune(_) => VIEW,
        What::Tip(t) if t.starts_with(games::TIP) || t.starts_with(scene::TIP) => ICONS | VIEW,
        What::Tip(_) => 0,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        // At another edge it is another page: icons stand on another ground there.
        What::Island(i) => (format!("{i:?}{:?}", st.cfg.bar.rim(*i)), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        What::Note => (st.toast.as_ref().map_or(String::new(), |t| format!("note{}{}", t.note.id, t.note.title)), String::new()),
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        What::Planner => (format!("planner{:?}", st.planner), String::new()),
        // The results are chrome, not a list, and the panel changes size: a page change.
        // Pins, all apps, the letters and a folder are lists under the same chrome.
        What::Start => {
            (format!("start{}", st.draft(Field::Search).is_empty()), format!("{}{}{}{}{}", st.start_all, st.start_letters, st.start_folder.is_some(), st.cfg.bar.start_list, st.cfg.bar.all_tiles))
        }
        What::Widget(I::Games) => {
            let l = &st.cfg.library;
            ("games".into(), format!("{:?}{:?}{}{:?}{:?}{}{}", l.view, l.sort, l.back, l.split, st.games_tab, l.shelf, l.shelf_left))
        }
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        // Into a category and back out to the tiles is a page change; the results are a list under the same chrome.
        What::Settings(p) => (format!("settings{}", st.settings_home()), format!("{p:?}{}{}", settings::query(st).is_empty(), if st.settings_tiled() { st.settings_part } else { 0 })),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// What the user picked the list in a panel by; with another one the list changes softly instead of at once.
pub fn stamp(st: &State, w: &What) -> String {
    match w {
        What::Widget(smooth_core::config::Island::System) => {
            let g = &st.cfg.bar.gauges;
            format!("{}|{:?}|{:?}{}", st.draft(crate::state::Field::Processes).trim().to_lowercase(), st.held, g.by, g.open_first)
        }
        _ => String::new(),
    }
}

/// How much further down the content of a window pulled away from the bar begins: over it are what it is held by and
/// the cross.
pub fn top(w: &What) -> f32 {
    let pad = if *w == What::Layouts { air(8.0) } else { air(16.0) };
    (38.0 - pad).max(16.0)
}
/// The screen as the content of such a window has it.
pub fn inside(st: &State, ctx: Ctx, w: &What) -> Ctx {
    if !ctx.loose {
        return ctx;
    }
    // Panels leave 24 free at least.
    Ctx { h: crate::layout::room(st, ctx).h - top(w) + 24.0, ..ctx }
}
/// The least and the most a window can be dragged to, if it can.
pub fn stretches(st: &State, w: &What) -> Option<((f32, f32), (f32, f32))> {
    if *w == What::Start {
        return Some(((420.0, 360.0), (f32::MAX, f32::MAX)));
    }
    widgets::pulled(st, w).map(|p| (p.1, p.2))
}
/// A view with all that belongs to its window: what it is moved by and, away from the bar, the cross.
pub fn page(p: &mut smooth_compose::painter::Painter, st: &State, ctx: Ctx, w: &What) -> crate::ui::Out {
    let a = p.area();
    let mut ui = Ui::new(p, st, ctx);
    if !crate::overlay::roams(w) {
        draw(&mut ui, w);
        return ui.out;
    }
    // Wherever there is nothing else. First, so that everything lies above it.
    ui.spot(a, smooth_core::i18n::tr("Move"), 0.0, Act::MovePanel).glow = None;
    if !ctx.loose {
        draw(&mut ui, w);
        return ui.out;
    }
    if stretches(st, w).is_some() {
        start::edges(&mut ui, smooth_core::i18n::tr("Size of the panel"), true, smooth_core::config::Edge::Bottom);
    } else {
        start::handle(&mut ui, 6.0);
    }
    let mut out = ui.out;
    let (down, ctx) = (top(w), inside(st, ctx, w));
    p.inner(smooth_core::rect(0.0, down, a.w, a.h - down), |p| {
        let mut ui = Ui::new(p, st, ctx);
        draw(&mut ui, w);
        ui.out.shift(down);
        let under = std::mem::replace(&mut out, ui.out);
        out.spots.splice(0..0, under.spots);
    });
    let mut ui = Ui::new(p, st, ctx);
    ui.icon_button(smooth_core::rect(a.w - 42.0, 8.0, 28.0, 28.0), crate::ui::g::CLOSE, smooth_core::i18n::tr("Close"), Act::Close);
    out.spots.append(&mut ui.out.spots);
    out
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    if ctx.loose {
        let s = size(st, sh, Ctx { loose: false, ..inside(st, ctx, w) }, w);
        return (s.0, s.1 + top(w));
    }
    match w {
        What::Island(smooth_core::config::Island::Pill) if st.cfg.bar.members(smooth_core::config::Island::Pill).len() < 2 => (bar::pill_spread(sh, st, ctx.slim), bar::pill_height(st)),
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Start => start::size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Changes => (520_f32.min(ctx.w - 32.), 510_f32.min(ctx.h - 48.)),
        What::Tune(i) => settings::tune_size(st, *i),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(smooth_core::config::Island::Games) => games::size(st, ctx),
        What::Widget(smooth_core::config::Island::Shelf) => games::every_size(st, ctx),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::size(st, ctx, w),
        What::Calendar => calendar::size(st, ctx),
        What::Planner => planner::size(ctx),
        What::Clock => clock::size(),
        What::Note => note::size(st, sh),
        What::Notes => home::notes_size(st, ctx),
        What::Ferried(_) => home::FERRIED,
        What::Layouts => hints::layouts_size(st),
        What::Picker => hints::picker_size(st, sh),
        What::Carried(_) => widgets::PREVIEW,
        What::Lifted(_) => quick::LIFTED,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) if t.starts_with(games::TIP) => games::tipped(st, t).map_or((1.0, 1.0), |(_, i)| games::tip_size(sh, &i)),
        What::Tip(t) if t.starts_with(scene::TIP) => scene::tip_size(st),
        What::Tip(t) if hints::keyed(t) => hints::keyed_size(sh, t),
        What::Tip(t) => {
            let w = sh.measure(t, 12.5, 400, None).0.ceil();
            let side = 2.0 * tip_pad();
            // A long one goes on more lines, not wider than is easy to read.
            if w > TIP_MOST {
                return (TIP_MOST + side, sh.measure(t, 12.5, 400, Some(TIP_MOST)).1.ceil() + 14.0);
            }
            (w + side + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0)
        }
        What::Settings(_) if st.cfg.general.settings_big => {
            let r = crate::layout::room(st, ctx);
            (r.w, r.h)
        }
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of the glass.
/// How much room things leave around them (Settings → Appearance), as a multiple of what is drawn.
static AIR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000);
/// Spacing of `v` with the room the user wants, kept on the 4-pixel grid.
pub fn air(v: f32) -> f32 {
    let k = f32::from_bits(AIR.load(std::sync::atomic::Ordering::Relaxed));
    if v <= 0.0 || k == 1.0 {
        return v;
    }
    ((v * k / 4.0).round() * 4.0).max(4.0)
}
/// A size of `v` that takes one step of the 4-pixel grid less or more with the room the user wants: rows, and the gaps
/// between them, where a share of so little would round to nothing.
pub fn room(v: f32) -> f32 {
    let k = f32::from_bits(AIR.load(std::sync::atomic::Ordering::Relaxed));
    (v + if k < 1.0 {
        -4.0
    } else if k > 1.0 {
        4.0
    } else {
        0.0
    })
    .max(4.0)
}
/// The room `v` between the side of a box and what is in it, wider where the box is rounder than drawn, so that the
/// content stays clear of the bend: `radius` is that of the box as drawn, `h` its height.
pub fn clear(v: f32, radius: f32, h: f32) -> f32 {
    beyond(v, radius, smooth_compose::painter::corner(radius, 1e4, h))
}
/// The same for what lies in the corner of a surface itself.
pub fn clear_of(w: &What, v: f32, h: f32) -> f32 {
    beyond(v, drawn_radius(w, h), radius(w, h))
}
fn beyond(v: f32, drawn: f32, now: f32) -> f32 {
    (v + 0.4 * (now - drawn).max(0.0)).round()
}
/// The longest line of a tip.
const TIP_MOST: f32 = 340.0;
/// The room beside the words of a tip.
fn tip_pad() -> f32 {
    clear(11.0, 11.0, 30.0)
}
/// Take the room and roundness from the settings; cheap, called before every layout.
pub fn set_shape(cfg: &smooth_core::config::Config) {
    AIR.store(cfg.look.air.factor().to_bits(), std::sync::atomic::Ordering::Relaxed);
    smooth_compose::painter::set_round(cfg.look.round());
    use smooth_compose::glass::{set_pop, Pop};
    use smooth_core::config::{Appear, MotionStyle};
    let way = |a: Appear| match a {
        Appear::Ios => Pop::Zoom,
        Appear::Fade => Pop::Fade,
        Appear::Slide => Pop::Slide,
        Appear::Lamp => Pop::Lamp,
        Appear::Jelly => Pop::Jelly,
        Appear::Curtain => Pop::Curtain,
        Appear::Spring => Pop::Spring,
    };
    set_pop(way(cfg.look.appear), way(cfg.look.appear_small), cfg.look.style == MotionStyle::Calm);
}

/// How round a surface is: as drawn, times the roundness set; never rounder than a pill, and a large panel never
/// so round that its corners would cut into what it shows.
pub fn radius(w: &What, h: f32) -> f32 {
    radius_at(smooth_compose::painter::round(), w, h)
}
/// `radius`, with the interface `k` times as round as drawn.
pub fn radius_at(k: f32, w: &What, h: f32) -> f32 {
    let drawn = drawn_radius(w, h);
    (drawn * k).min(h / 2.0).min(roundest(w).max(drawn))
}
/// The roundest a large panel gets.
pub const PANEL_MOST: f32 = 36.0;
/// The roundest each gets: the less room it leaves around its text, the less, or the corner would cut into it.
fn roundest(w: &What) -> f32 {
    match w {
        What::Tip(t) if t.starts_with(games::TIP) || t.starts_with(scene::TIP) => 22.0,
        What::Tip(_) => 18.0,
        What::Menu(_) => 28.0,
        What::Note => 26.0,
        What::Layouts | What::Picker => 32.0,
        _ => PANEL_MOST,
    }
}
fn drawn_radius(w: &What, h: f32) -> f32 {
    match w {
        What::Island(_) => (h / 2.0).min(24.0),
        What::Menu(_) => 18.0,
        What::Carried(_) | What::Lifted(_) | What::Ferried(_) => 15.0,
        What::Tip(t) if t.starts_with(games::TIP) || t.starts_with(scene::TIP) => 18.0,
        What::Tip(t) if hints::keyed(t) => 14.0,
        What::Tip(_) => 11.0,
        What::Layouts => 20.0,
        What::Picker => 24.0,
        What::Clock => 30.0,
        What::Note => 22.0,
        What::Widget(_) | What::Weather | What::Windows(_) | What::Tune(_) => 24.0,
        _ => 28.0,
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Start => start::draw(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Changes => update::history(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(smooth_core::config::Island::Games) => games::draw(ui),
        What::Widget(smooth_core::config::Island::Shelf) => games::draw_every(ui),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Lifted(i) => quick::lifted(ui, *i),
        What::Menu(m) => menu::draw(ui, m),
        What::Calendar => calendar::draw(ui),
        What::Planner => planner::draw(ui),
        What::Clock => clock::draw(ui),
        What::Note => note::draw(ui),
        What::Notes => home::notes(ui),
        What::Ferried(over) => home::ferried(ui, *over),
        What::Layouts => hints::layouts(ui),
        What::Picker => hints::picker(ui),
        What::Tip(t) if t.starts_with(games::TIP) => {
            if let Some((_, i)) = games::tipped(ui.st, t) {
                games::draw_tip(ui, &i)
            }
        }
        What::Tip(t) if t.starts_with(scene::TIP) => scene::draw_tip(ui),
        What::Tip(t) if hints::keyed(t) => hints::draw_keyed(ui, t),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(tip_pad() - 2.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            if a.h > 30.0 {
                let a = a.inset(tip_pad(), 7.0);
                ui.para(t, smooth_core::rect(a.x, a.y, a.w + 1.0, a.h + 2.0), 12.5, ui.c.text);
                return;
            }
            ui.center(t, a.inset(tip_pad() - 2.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Tune(i) => settings::tune(ui, *i),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home | What::Notes => home::body(ui),
        What::Calendar => calendar::body(ui),
        What::Planner => planner::body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Changes => update::history_body(ui),
        What::Widget(smooth_core::config::Island::Games) => games::body(ui),
        What::Widget(smooth_core::config::Island::Shelf) => games::every_body(ui),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_roundness_can_be_told_from_the_next() {
        use smooth_compose::painter::corner_at;
        use smooth_core::config::{Island, Roundness};
        let all = |f: &dyn Fn(f32) -> f32| Roundness::ALL.iter().map(|r| f(r.factor())).collect::<Vec<f32>>();
        let rising = |v: &[f32], by: f32| v.windows(2).all(|w| w[1] - w[0] >= by);
        // Panels and the rows and cards inside them: each step at least 2 pixels rounder; small buttons at least 1.
        for (what, v, by) in [
            ("panel", all(&|k| radius_at(k, &What::Home, 600.0)), 2.0),
            ("menu", all(&|k| radius_at(k, &What::Menu(crate::state::Menu::Power), 300.0)), 2.0),
            ("row", all(&|k| corner_at(k, 14.0, 520.0, 52.0)), 2.0),
            ("button", all(&|k| corner_at(k, 10.0, 120.0, 36.0)), 1.0),
        ] {
            assert!(rising(&v, by), "{what}: {v:?}");
        }
        assert_eq!(radius_at(Roundness::Soft.factor(), &What::Home, 600.0), 24.0);
        // Islands are pills unless the corners are smaller than that.
        let island = all(&|k| radius_at(k, &What::Island(Island::Apps), 44.0));
        assert!(island[0] < island[1] && island[1] < island[2] && island[3] == 22.0 && island[4] == 22.0, "{island:?}");
        // Nothing large turns into a stadium.
        assert!(radius_at(Roundness::Capsule.factor(), &What::Home, 600.0) <= PANEL_MOST);
        assert!(corner_at(Roundness::Capsule.factor(), 14.0, 520.0, 400.0) <= smooth_compose::painter::MOST);
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        st.tab = Tab::Stash;
        let home = key(&st, &What::Home);
        st.tab = Tab::Notes;
        let notes = key(&st, &What::Home);
        assert_eq!(change(&home, &notes), Change::Content);
        st.day = st.day.add(1);
        assert_eq!(change(&notes, &key(&st, &What::Home)), Change::InPlace);
        // The pins, all apps and the letters are lists under the same search field.
        let pins = key(&st, &What::Start);
        st.start_all = true;
        let all = key(&st, &What::Start);
        assert_eq!(change(&pins, &all), Change::Content);
        st.start_letters = true;
        assert_eq!(change(&all, &key(&st, &What::Start)), Change::Content);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        // From the tiles into a category the whole page changes, from one category to another found in it the list.
        st.cfg.general.settings_nav = smooth_core::config::SettingsNav::Tiles;
        st.settings_top = true;
        let tiles = key(&st, &What::Settings(Page::General));
        st.settings_top = false;
        let general = key(&st, &What::Settings(Page::General));
        assert_eq!(change(&tiles, &general), Change::Page);
        assert_eq!(change(&general, &key(&st, &What::Settings(Page::Look))), Change::Content);
        // Choosing between the list and the tiles leaves the page as far down as it was.
        st.cfg.general.settings_nav = smooth_core::config::SettingsNav::List;
        assert_eq!(change(&general, &key(&st, &What::Settings(Page::General))), Change::InPlace);
        let clips = key(&st, &What::Clips);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0)), &key(&st, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }
}
