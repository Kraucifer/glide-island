//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::feeds::AirTrouble;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::shortcut::{Action, Clash};
use smooth_core::sign::{Ground, Material, SignLook};
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}
macro_rules! flip {
    ($($p:ident).+) => {
        Flip { get: |c| c.$($p).+, set: |c| c.$($p).+ ^= true }
    };
}

pub const W: f32 = 904.0;
pub const H: f32 = 680.0;
const NAV: f32 = 240.0;
/// The list of the sections of a category opened from its tile.
const PARTS: f32 = 208.0;
/// The room beside what a row says; all rows the same, high or low, so that their words begin on one line.
fn row_pad() -> f32 {
    super::clear(16.0, ROW_RADIUS, 60.0)
}
const ROW_RADIUS: f32 = 14.0;
/// The top of the window, by which it is dragged.
pub const TITLE: f32 = 58.0;
/// A window that fills the screen keeps its rows this wide at most, so they stay easy to read.
const COLUMN: f32 = 1000.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("Basics")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::TASKBAR, tr("Bar and islands")),
        Page::Islands => (g::GRID, tr("Islands")),
        Page::Games => (g::GAMEPAD, tr("Games")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Start => (g::TILES, tr("Start and search")),
        Page::Devices => (g::MOUSE, tr("Devices battery")),
        Page::Layout => (g::LANGUAGE, tr("Keyboard layout")),
        Page::Keys => (g::KEYBOARD, tr("Keys and languages")),
        Page::Hotkeys => (g::KEY, tr("Your shortcuts")),
        Page::Data => (g::PERSON, tr("Accounts and data")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Clean => (g::BROOM, tr("Cleaning")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

/// What is looked for in the settings, in small letters.
pub fn query(st: &State) -> String {
    plain(st.draft(Field::Settings).trim())
}
fn plain(s: &str) -> String {
    s.to_lowercase().replace('ё', "е")
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    // First, so that everything on it lies above.
    ui.spot(rect(a.x, a.y, a.w, TITLE), tr("Move"), 0.0, Act::MoveSettings).glow = None;
    window_buttons(ui, a);
    let (tiled, home) = (ui.st.settings_tiled(), ui.st.settings_home());
    let buttons = a.right() - 12.0 - 3.0 * BUTTON.0;
    let side = a.cut_left(if tiled { 0.0 } else { NAV });
    if !tiled {
        ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    }
    let mut a = a.inset(super::room(24.0), super::air(16.0));
    let mut head = a.cut_top(42.0);
    if a.w > COLUMN {
        a = rect(a.x + ((a.w - COLUMN) / 2.0).floor(), a.y, COLUMN, a.h);
        head = rect(a.x, head.y, a.w, head.h);
    }
    let found = (!query(ui.st).is_empty()).then(|| search(ui, a.w));
    if tiled {
        head.w = head.w.min(buttons - 12.0 - head.x);
        above(ui, &mut head);
    } else {
        head.cut_right(3.0 * BUTTON.0);
        // Out of a page inside another.
        if found.is_none() && ui.st.settings_above().is_some() {
            back(ui, &mut head);
        }
    }
    let parted = tiled && !home && found.is_none();
    // Before the page is measured: how wide the page is tells how high its rows are.
    let list = if parted { a.cut_left(PARTS) } else { a };
    if parted {
        a.cut_left(super::room(20.0));
    }
    let title = match found {
        Some(_) => tr("Search"),
        None if home => tr("Settings"),
        None => page(p).1,
    };
    ui.text(title, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    if home && found.is_none() {
        // The tiles have no heading over them to keep them off the search.
        a.cut_top(8.0);
        ui.out.body = Some((a, tiles_high(a.w, a.h)));
        return;
    }
    // Measure the page by laying it out without painting; its sections become the branches of its item on the left.
    let (h, marks, hits) = {
        let mut l = List::new(ui, rect(0.0, 0.0, a.w, 1e5), true, p);
        match &found {
            Some(f) => results(&mut l, f),
            None => rows(&mut l, p),
        }
        (1e5 - l.a.h, l.marks, l.hits)
    };
    if parted {
        let (part, (y, end)) = section_of(ui.st, &marks, h);
        ui.out.rows = hits.into_iter().filter(|r| (y..end).contains(&r.y)).map(|r| (r.title, r.y - y)).collect();
        parts(ui, rect(list.x, a.y, list.w, a.h), p, &marks, part);
        ui.out.body = Some((a, end - y + 12.0));
        return;
    }
    ui.out.rows = hits.into_iter().map(|h| (h.title, h.y)).collect();
    if !tiled {
        nav(ui, side, p, &marks, (h + 12.0 - a.h).max(0.0), a.h);
    }
    ui.out.body = Some((a, h + 12.0));
}

/// Which section of a category is open, and from where to where it goes on the whole page of `h`. What comes before
/// the first one belongs to that.
fn section_of(st: &State, marks: &[(char, String, f32)], h: f32) -> (usize, (f32, f32)) {
    let i = st.settings_part.min(marks.len().saturating_sub(1));
    let from = if i == 0 { 0.0 } else { marks[i].2 };
    (i, (from, marks.get(i + 1).map_or(h, |m| m.2)))
}
/// The sections of a category on the left, each opened by itself.
fn parts(ui: &mut Ui, side: Rect, p: Page, marks: &[(char, String, f32)], open: usize) {
    let c = ui.c;
    let mut list = side;
    let step = ((list.h - 8.0) / marks.len().max(1) as f32).floor().clamp(24.0, 42.0);
    for (i, (glyph, label, _)) in marks.iter().enumerate() {
        let r = list.cut_top(step).inset(0.0, 1.0);
        let on = i == open;
        if on {
            ui.p.fill(r, 12.0, c.accent.alpha(0.24));
        }
        ui.spot(r, label, 12.0, Act::SettingsPart(i)).role = Role::Radio(on);
        let mut q = r.inset(super::clear(12.0, 12.0, r.h), 0.0);
        ui.glyph(*glyph, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(10.0);
        let weight = if on { 600 } else { 400 };
        let size = ui.fitted(label, q.w, 13.0, weight, 0.86);
        ui.text(label, q, size, weight, c.text);
    }
    // A page without sections is one of its own.
    if marks.is_empty() {
        let r = list.cut_top(42.0).inset(0.0, 1.0);
        ui.p.fill(r, 12.0, c.accent.alpha(0.24));
        let mut q = r.inset(super::clear(12.0, 12.0, r.h), 0.0);
        ui.p.icon(page(p).0, q.cut_left(18.0), 15.0, c.accent);
        q.cut_left(10.0);
        ui.text(page(p).1, q, 13.0, 600, c.text);
    }
}

/// The top of the settings with tiles: the way back, where there is one, the way to the list and the search. The name goes between them.
fn above(ui: &mut Ui, head: &mut Rect) {
    let find = head.cut_right((head.w * 0.42).min(260.0));
    ui.field(rect(find.x, find.cy() - 17.0, find.w, 34.0), Field::Settings, tr("Find a setting"), Some(g::SEARCH), 13.0);
    head.cut_right(4.0);
    turn(ui, head.cut_right(34.0).center(34.0, 34.0));
    head.cut_right(8.0);
    if ui.st.settings_above().is_some() {
        back(ui, head);
    }
}
fn back(ui: &mut Ui, head: &mut Rect) {
    let r = head.cut_left(34.0).center(34.0, 34.0);
    ui.p.fill(r, 17.0, ui.c.card);
    ui.p.icon(g::BACK, r, 14.0, ui.c.text);
    ui.spot(r, tr("Back"), 17.0, Act::SettingsUp);
    head.cut_left(14.0);
}

/// Between the tiles.
const TILE_GAP: f32 = 10.0;
const TILE_RADIUS: f32 = 18.0;
/// The least height of a tile: the icon and three lines.
const TILE_LEAST: f32 = 128.0;
/// How many tiles stand side by side, and how many rows of them there are.
fn tiles_grid(w: f32) -> (usize, usize) {
    let n = ((w + TILE_GAP) / (180.0 + TILE_GAP)).floor().clamp(2.0, 4.0) as usize;
    (n, Page::TILES.len().div_ceil(n))
}
/// The height of all tiles in a place this wide and high: they fill it, within reason, or else are scrolled.
fn tiles_high(w: f32, view: f32) -> f32 {
    let rows = tiles_grid(w).1 as f32;
    let gaps = (rows - 1.0) * TILE_GAP + 12.0;
    ((view - gaps) / rows).floor().clamp(TILE_LEAST, 200.0) * rows + gaps
}
/// A tile for each category: its name and what is in it.
fn tiles(ui: &mut Ui) {
    let (c, a) = (ui.c, ui.p.area());
    let (across, rows) = tiles_grid(a.w);
    let h = (a.h - 12.0 + TILE_GAP) / rows as f32 - TILE_GAP;
    let w = (a.w - (across as f32 - 1.0) * TILE_GAP) / across as f32;
    let pad = super::clear(18.0, TILE_RADIUS, h);
    for (i, p) in Page::TILES.into_iter().enumerate() {
        let r = rect(a.x + (i % across) as f32 * (w + TILE_GAP), a.y + (i / across) as f32 * (h + TILE_GAP), w, h);
        let (glyph, name) = page(p);
        ui.p.fill(r, TILE_RADIUS, c.card);
        let q = r.inset(pad, pad.min(20.0));
        ui.p.icon(glyph, rect(q.x, q.y, 24.0, 24.0), 20.0, c.accent);
        // Three lines at most: the name on one, or on two where that is too short, and under it what is inside.
        let line = |size: f32, weight: u16| ui.p.height("A", size, weight, q.w).ceil();
        let style = |size: f32, weight: u16, color| smooth_compose::TextStyle { size, weight, align: smooth_compose::Align::Left, color, wrap: true };
        let (big, small) = (line(14.0, 600), line(12.0, 400));
        let long = ui.p.height(name, 14.0, 600, q.w) > big * 1.5;
        let (named, told) = if long { (2.0 * big, small) } else { (big, 2.0 * small) };
        let y = q.bottom() - big - 2.0 * small - 2.0 - if long { big - small } else { 0.0 };
        ui.p.text(name, rect(q.x, y, q.w, named + 1.0), style(14.0, 600, c.text));
        let sub = inside(p);
        ui.p.text(&sub, rect(q.x, y + named + 2.0, q.w, told + 1.0), style(12.0, 400, c.faint));
        let cut = ui.p.height(&sub, 12.0, 400, q.w) > told + 1.0;
        if p == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(q.right() - 4.0, q.y + 12.0, 4.0, c.accent);
        }
        let s = ui.spot(r, name, TILE_RADIUS, Act::Category(p));
        (s.tip, s.detail) = (cut.then(|| sub.clone()), sub);
    }
}
/// What is inside a category, in a few of its own words.
fn inside(p: Page) -> String {
    let v: &[&str] = match p {
        Page::General => &[tr("Language"), tr("Size"), tr("Clock"), tr("Pointer")],
        Page::Look => &[tr("Theme"), tr("Glass"), tr("Roundness"), tr("Shadow"), tr("Motion")],
        Page::Bar => &[tr("Position"), tr("Islands"), tr("Apps"), tr("Games")],
        Page::Islands => &[tr("Resources"), tr("Weather and air"), tr("Tools")],
        Page::Games => &[tr("Pinned games"), tr("Launchers")],
        Page::Home => &[tr("Notifications"), tr("Dynamic island"), tr("Focus")],
        Page::Start => &[tr("Start button"), tr("Search"), tr("Files"), tr("Maps")],
        Page::Devices => &[tr("Mouse"), tr("Keyboard"), tr("Gamepad")],
        Page::Layout => &[tr("Windows language packs"), tr("Switching")],
        Page::Keys => &[tr("Your shortcuts"), tr("Keyboard layout")],
        Page::Hotkeys => &[tr("Your shortcuts"), tr("Built in")],
        Page::Data => &[tr("Weather"), tr("AI limits"), tr("Cleaning")],
        Page::Ai => &[tr("Where the numbers come from"), tr("Notifications")],
        Page::Feeds => &[tr("Weather"), tr("Air quality"), tr("Calendars"), "GitHub"],
        Page::Clean => &[tr("Temporary files"), tr("Browser cache")],
        Page::Privacy => &[tr("What stays here"), tr("What goes online")],
        Page::About => &[tr("Version"), tr("Authors")],
    };
    v.iter().enumerate().map(|(i, s)| if i == 0 { s.to_string() } else { amid(s) }).collect::<Vec<_>>().join(", ")
}
/// A name in the middle of a list: with a small letter, except for names of their own and in German.
fn amid(s: &str) -> String {
    let mut c = s.chars();
    let (Some(first), next) = (c.next(), c.clone().next()) else { return String::new() };
    let code = smooth_core::i18n::code();
    if code == "de" || next.is_some_and(char::is_uppercase) || ["Windows", "GitHub"].iter().any(|n| s.starts_with(n)) {
        return s.into();
    }
    let small = match first {
        'I' if code == "tr" => "ı".into(),
        'İ' => "i".into(),
        f => f.to_lowercase().to_string(),
    };
    small + c.as_str()
}
/// From the tiles to the list or back.
fn turn(ui: &mut Ui, r: Rect) {
    let (glyph, name) = if ui.st.settings_tiled() { (g::LIST, tr("Show as a list")) } else { (g::GRID, tr("Show as tiles")) };
    ui.icon_button(r, glyph, name, Act::TurnSettings).tip = Some(name.into());
}

/// A button of the window: as wide and as high as this.
const BUTTON: (f32, f32) = (40.0, 32.0);
/// Minimize, maximize and close, in the corner where windows have them, with signs of one size and one weight.
fn window_buttons(ui: &mut Ui, a: Rect) {
    let big = ui.st.cfg.general.settings_big;
    let (glyph, name) = if big { (g::RESTORE, tr("Restore")) } else { (g::MAXIMIZE, tr("Maximize")) };
    let three = [(g::MINIMIZE, tr("Minimize"), Act::Minimize), (glyph, name, Act::Maximize), (g::SHUT, tr("Close"), Act::Close)];
    let mut row = rect(a.right() - 12.0 - 3.0 * BUTTON.0, a.y + 12.0, 3.0 * BUTTON.0, BUTTON.1);
    for (glyph, name, act) in three {
        let r = row.cut_left(BUTTON.0);
        ui.p.icon(glyph, r, 10.0, ui.c.text);
        ui.spot(r, name, 10.0, act);
    }
}

/// A row of the settings, as the search knows it.
#[derive(Clone)]
struct Hit {
    page: Page,
    /// The group it is folded into.
    group: Option<u8>,
    /// Which section of the page it is in.
    part: usize,
    section: String,
    title: String,
    sub: String,
    y: f32,
}
/// The most rows the search shows.
const FOUND: usize = 40;
/// The rows of all pages that have every word looked for; those with the words in their name come first.
fn search(ui: &mut Ui, w: f32) -> Vec<Hit> {
    let q = query(ui.st);
    // Common names people use before they know the label of a setting.
    let q = match q.as_str() {
        "горячие клавиши" | "шорткаты" | "хоткеи" => plain(tr("Your shortcuts")),
        "виджеты" | "виджет" => plain(tr("Islands")),
        "автозагрузка" | "автозапуск" => plain(tr("Start with Windows")),
        "автоскрытие" => plain(tr("Hide by itself")),
        _ => q,
    };
    // Without its ending a word is found in its other forms too.
    let stem = |w: &str| {
        let n = w.chars().count();
        w.chars().take(n - if n > 6 { 2 } else { (n > 3) as usize }).collect::<String>()
    };
    let words: Vec<String> = q.split_whitespace().map(stem).collect();
    let mut v: Vec<(u8, Hit)> = vec![];
    for p in Page::ALL {
        let mut l = List::new(ui, rect(0.0, 0.0, w, 1e5), true, p);
        l.every = true;
        rows(&mut l, p);
        for h in l.hits {
            let title = plain(&h.title);
            let all = plain(&format!("{} {} {} {} {}", h.title, h.sub, h.section, page(p).1, page(p.top()).1));
            if !words.iter().all(|w| all.contains(w.as_str())) || v.iter().any(|(_, o)| o.page == p && o.title == h.title) {
                continue;
            }
            let rank = match () {
                _ if title.starts_with(&q) => 0,
                _ if words.iter().all(|w| title.contains(w.as_str())) => 1,
                _ => 2,
            };
            v.push((rank, h));
        }
    }
    v.sort_by_key(|h| h.0);
    v.into_iter().take(FOUND).map(|h| h.1).collect()
}
/// What was found: each row says where it is, and a click goes there.
fn results(l: &mut List, found: &[Hit]) {
    if found.is_empty() {
        return l.note(tr("Nothing found"));
    }
    for h in found {
        let mut path = page(h.page).1.to_string();
        match h.page {
            Page::Games => path = format!("{} › {} › {path}", page(Page::Bar).1, page(Page::Islands).1),
            Page::Devices => path = format!("{} › {} › {} › {path}", page(Page::Bar).1, page(Page::Islands).1, tr("Devices and layout")),
            _ => {
                if let Some(p) = h.page.parent() {
                    path = format!("{} › {path}", page(p).1);
                }
            }
        }
        if h.group == Some(MORE) {
            path = format!("{path} › {}", tr("More settings"));
        }
        if !h.section.is_empty() && h.section != page(h.page).1 {
            path = format!("{path} › {}", h.section);
        }
        if let Some(r) = l.card(&h.title, &path, 20.0) {
            l.ui.p.icon(g::RIGHT, rect(r.right() - row_pad() - 12.0, r.y, 12.0, r.h), 10.0, l.ui.c.faint);
            l.ui.spot(r, &h.title, ROW_RADIUS, Act::SettingsRow(h.page, h.group, h.part, h.title.clone())).detail = path;
        }
    }
}

/// The pages on the left. The open one has its sections under it, like a folder with the folders in it: a click on
/// one goes down the page to it, a click on the page itself folds them away.
fn nav(ui: &mut Ui, side: Rect, p: Page, marks: &[(char, String, f32)], limit: f32, view: f32) {
    let (st, c) = (ui.st, ui.c);
    let mut nav = side.inset(12.0, 12.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    crate::logo::reveal(ui, top.cut_left(28.0).center(32.0, 32.0));
    top.cut_left(8.0);
    turn(ui, top.cut_right(34.0).center(34.0, 34.0));
    ui.text(crate::logo::NAME, top, 15.0, 600, c.text);
    ui.field(nav.cut_top(34.0), Field::Settings, tr("Find a setting"), Some(g::SEARCH), 13.0);
    nav.cut_top(10.0);
    let looking = !query(st).is_empty();
    // What the program is stands apart, at the bottom.
    let foot = nav.cut_bottom(36.0);
    // Every page, and the sections of the open one, have to fit in the height of the panel.
    let (pages, most) = (Page::TOP.len() as f32, marks.len().max(6) as f32);
    let step = ((nav.h - most * 24.0) / pages).floor().clamp(28.0, 40.0);
    let sub = ((nav.h - step * pages) / most).floor().clamp(20.0, 32.0);
    // One section alone is the page itself.
    let has = marks.len() >= 2;
    let open = has && !st.settings_folded;
    // The section in view: the one picked, or else the last one that begins in the top quarter of what is seen or
    // above it; at the very bottom, the last one.
    let lit = st.settings_section.filter(|i| *i < marks.len()).unwrap_or_else(|| {
        let down = st.settings_scroll;
        if limit > 0.0 && down >= limit - 2.0 {
            marks.len().saturating_sub(1)
        } else {
            marks.iter().rposition(|m| m.2 <= down + (view / 4.0).max(24.0)).unwrap_or(0)
        }
    });
    for x in Page::TOP.into_iter().chain([Page::About]) {
        let r = if x == Page::About { foot } else { nav.cut_top(step) }.inset(0.0, 1.0);
        let on = x == p.top() && !looking;
        let (gl, name) = page(x);
        if on {
            ui.p.fill(r, 10.0, c.accent.alpha(0.24));
        }
        let act = if x == p && on && has { Act::FoldSettings } else { Act::Open(What::Settings(x)) };
        ui.spot(r, name, 12.0, act).role = Role::Radio(on);
        let mut q = r.inset(super::clear(12.0, 10.0, r.h), 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(12.0);
        if on && has && x != Page::About {
            ui.p.icon(if open { g::DOWN } else { g::RIGHT }, q.cut_right(12.0), 9.0, c.faint);
            q.cut_right(4.0);
        }
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
        if !(on && open) || x == Page::About {
            continue;
        }
        let from = nav.y;
        for (i, (glyph, label, y)) in marks.iter().enumerate() {
            let r = nav.cut_top(sub).inset(0.0, 1.0);
            let here = i == lit;
            ui.spot(r, label, 10.0, Act::Section(p, i, *y)).role = Role::Radio(here);
            let mut q = rect(r.x + 40.0, r.y, r.w - 44.0, r.h);
            ui.glyph(*glyph, q.cut_left(16.0), 13.0, if here { c.accent } else { c.faint });
            q.cut_left(10.0);
            let size = ui.fitted(label, q.w, 12.5, if here { 600 } else { 400 }, 0.86);
            ui.text(label, q, size, if here { 600 } else { 400 }, if here { c.text } else { c.dim });
        }
        // A thin line down from the page to its sections, as from a folder to what is in it.
        ui.p.fill(rect(r.x + 20.5, from + 2.0, 1.0, nav.y - from - 6.0), 0.5, c.line);
    }
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    let found = (!query(ui.st).is_empty()).then(|| search(ui, a.w));
    if ui.st.settings_home() && found.is_none() {
        return tiles(ui);
    }
    if ui.st.settings_tiled() && found.is_none() {
        return section(ui, a, p);
    }
    let mut l = List::new(ui, a, false, p);
    match found {
        Some(f) => results(&mut l, &f),
        None => rows(&mut l, p),
    }
}
/// Only the open section of a page: the whole is laid out so that this one is in its place, and the rest is left out.
fn section(ui: &mut Ui, a: Rect, p: Page) {
    let mut l = List::new(ui, rect(0.0, 0.0, a.w, 1e5), true, p);
    rows(&mut l, p);
    let (h, marks) = (1e5 - l.a.h, l.marks);
    let (y, end) = section_of(ui.st, &marks, h).1;
    let seen = rect(a.x, a.y, a.w, end - y);
    ui.p.clip(rect(a.x - 40.0, a.y - 4.0, a.w + 80.0, end - y + 4.0));
    let mut l = List::new(ui, rect(a.x, a.y - y, a.w, h + 12.0), false, p);
    rows(&mut l, p);
    ui.p.unclip();
    ui.out.keep(seen);
}

/// One thing to set in the small window of an island.
enum Line {
    Turn(&'static str, Flip),
    /// A switch that is more than one field.
    Act(&'static str, bool, Act),
    Pick(&'static str, Vec<Pick<'static>>),
    /// The same with the answers under the name.
    Wide(&'static str, Vec<Pick<'static>>),
}
/// What can be set about an island right beside it, and the page with the rest. Nothing for those that have only a name.
fn tuned(st: &State, i: Island) -> (Vec<Line>, Page) {
    use Line::*;
    let (cfg, b) = (&st.cfg, &st.cfg.bar);
    let mut v = vec![];
    if let Some(now) = cfg.worded(i) {
        v.push(Pick(tr("Show on the island"), [(tr("Icon"), false), (tr("With text"), true)].map(|(n, text)| (n, now == text, Rc::new(move |c: &mut Config| c.word(i, text)) as Change)).into()));
    }
    let page = match i {
        Island::Pill => {
            v.push(Wide(tr("Length of the pill"), picks!(b.pill, bar.pill; tr("Short") => PillSize::Short, tr("Medium") => PillSize::Medium, tr("Long") => PillSize::Long).to_vec()));
            v.push(Turn(tr("The latest instead of a greeting"), flip!(bar.pill_latest)));
            if b.pill_latest && !b.order.contains(&Island::Clip) {
                v.push(Turn(tr("Hide passwords"), flip!(bar.clip_mask)));
            }
            v.push(Turn(tr("Offer login codes"), flip!(alerts.codes)));
            v.push(Turn(tr("Screenshots"), flip!(alerts.shots)));
            v.push(Turn(tr("Panels grow out of the islands"), flip!(bar.dynamic)));
            Page::Home
        }
        Island::Clock => {
            v.push(Pick(tr("Clock"), picks!(cfg.general.clock, general.clock; tr("Auto") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12).to_vec()));
            // Upright at a side there is no room for the whole date.
            if !b.upright(i) {
                v.push(Turn(tr("Date under the time"), flip!(general.date_below)));
            }
            v.push(Turn(tr("Week starts on Monday"), flip!(general.week_starts_monday)));
            Page::General
        }
        Island::Status => {
            v.push(Turn(tr("Microphone"), flip!(bar.mic)));
            v.push(Pick(tr("Pinned tray icons"), picks!(b.tray_inside, bar.tray_inside; tr("Own island") => false, tr("Beside the network") => true).to_vec()));
            Page::Islands
        }
        Island::Charge => {
            v.push(Pick(tr("Look"), picks!(b.charge_style, bar.charge_style; tr("Battery") => ChargeStyle::Battery, tr("Half ring") => ChargeStyle::Arc).to_vec()));
            v.push(Turn(tr("Device names"), flip!(bar.charge_name)));
            v.push(Turn(tr("Device icons"), flip!(bar.charge_icon)));
            if b.charge_style == ChargeStyle::Battery {
                v.push(Turn(tr("Percent inside the battery"), flip!(bar.charge_percent)));
            }
            v.push(Turn(tr("Colour by charge"), flip!(bar.charge_color)));
            Page::Devices
        }
        Island::Layout => {
            v.push(Pick(tr("Letters"), picks!(b.layout_letters, bar.layout_letters; tr("Three") => LayoutLetters::Three, tr("Two") => LayoutLetters::Two).to_vec()));
            v.push(Turn(tr("Country flag"), flip!(bar.layout_flag)));
            v.push(Turn(tr("Always in Latin letters"), flip!(bar.layout_latin)));
            Page::Layout
        }
        Island::Weather | Island::Air => {
            let own = b.order.contains(&Island::Air);
            v.push(Pick(tr("Units"), picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit).to_vec()));
            v.push(Act(tr("Air on an island of its own"), own, crate::state::Act::Set(Rc::new(move |c| c.bar.split_air(!own)))));
            if !own && !cfg.weather.air_key.is_empty() {
                v.push(Turn(tr("Air on the weather island"), flip!(weather.air_bar)));
            }
            Page::Feeds
        }
        Island::System | Island::Cpu | Island::Memory | Island::Disk | Island::Network => {
            let merged = b.merged();
            let set = Rc::new(move |c: &mut Config| if merged { c.bar.split_gauges() } else { c.bar.merge_gauges() });
            v.push(Act(tr("Resources as one island"), merged, crate::state::Act::Set(set)));
            if merged {
                v.extend(Gauges::PARTS.map(|i| Act(island_name(i), b.gauges.has(i), crate::state::Act::Set(Rc::new(move |c: &mut Config| c.bar.gauges.flip(i))))));
            }
            if i == Island::Disk || merged && b.gauges.disk {
                v.push(Pick(tr("On the disk island"), picks!(b.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity).to_vec()));
            }
            Page::Islands
        }
        Island::Clip => {
            v.push(Turn(tr("Hide passwords"), flip!(bar.clip_mask)));
            v.push(Turn(tr("Remember what I copy"), flip!(feeds.clipboard)));
            Page::Islands
        }
        Island::Ai => {
            v.push(Wide(tr("How much to show"), picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names).to_vec()));
            v.push(Wide(tr("Numbers and rings show"), picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used).to_vec()));
            v.push(Wide(tr("Which limit"), picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week).to_vec()));
            v.push(Turn(tr("Tell me about my limits"), flip!(ai.warn)));
            Page::Ai
        }
        Island::Games | Island::Shelf => {
            v.push(Turn(tr("Step aside for games"), flip!(games.step_aside)));
            v.push(Turn(tr("Pinned games apart"), flip!(library.shelf)));
            Page::Games
        }
        Island::Timer | Island::Alarm => {
            v.push(Turn(tr("Icon beside the countdown"), flip!(bar.count_icon)));
            v.push(Wide(tr("Set the alarm with"), picks!(cfg.home.alarm, home.alarm; tr("Wheels") => AlarmDial::Wheels, tr("Line of the day") => AlarmDial::Day).to_vec()));
            Page::Home
        }
        _ => Page::Islands,
    };
    (v, page)
}
/// Whether an island has anything of its own to set.
pub fn tunable(st: &State, i: Island) -> bool {
    !tuned(st, i).0.is_empty()
}
const TUNE_HEAD: f32 = 40.0;
const TUNE_FOOT: f32 = 46.0;
/// The small window with what can be set about one island.
pub fn tune_size(st: &State, i: Island) -> (f32, f32) {
    let rows: f32 = tuned(st, i).0.iter().map(|l| super::room(if matches!(l, Line::Wide(..)) { 88.0 } else { 44.0 }) + super::room(8.0)).sum();
    (480.0, TUNE_HEAD + rows + TUNE_FOOT + 2.0 * super::air(20.0))
}
pub fn tune(ui: &mut Ui, i: Island) {
    let (v, page) = tuned(ui.st, i);
    let c = ui.c;
    let pad = super::air(20.0);
    let mut a = ui.p.area().inset(pad, pad);
    let mut head = a.cut_top(TUNE_HEAD);
    let foot = a.cut_bottom(TUNE_FOOT);
    head.h -= 8.0;
    ui.icon_button(head.cut_right(30.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_left(4.0);
    ui.text(&ui.st.isle_name(i), head, 16.0, 600, c.text);
    let mut l = List::new(ui, a, false, page);
    for x in &v {
        match x {
            Line::Turn(t, f) => l.toggle(t, "", Flip { ..*f }),
            Line::Act(t, on, act) => drop(l.switch(t, "", *on, act.clone())),
            Line::Pick(t, p) => l.pick(t, "", p),
            Line::Wide(t, p) => l.choices(t, "", p),
        }
    }
    let all = tr("All settings");
    let w = ui.p.measure(all, 13.0, 600).ceil() + 36.0;
    ui.button(rect(foot.x, foot.bottom() - 34.0, w, 34.0), None, all, Kind::Normal, Act::Category(page));
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// The sections met while measuring: their icon, name and how far down the page they begin.
    marks: Vec<(char, String, f32)>,
    /// For the search: every group is unfolded.
    every: bool,
    page: Page,
    /// The group of islands the rows are in now.
    group: Option<u8>,
    /// The rows met while measuring.
    hits: Vec<Hit>,
    /// The next choice is not one to be taken back: it has nothing it came with.
    quiet: bool,
}

/// The number of the rarer rows of a page among the groups.
pub const MORE: u8 = 100;

/// A switch: how it is read, and how it is turned.
struct Flip {
    get: fn(&Config) -> bool,
    set: fn(&mut Config),
}
/// The settings as they come.
fn fresh() -> &'static Config {
    static IT: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
    IT.get_or_init(Config::default)
}
/// What takes a choice back to what it came with, if it is another one now.
fn unchosen(items: &[Pick]) -> Option<Change> {
    let (_, on, f) = items.iter().find(|i| {
        let mut c = fresh().clone();
        (i.2)(&mut c);
        c == *fresh()
    })?;
    (!on).then(|| f.clone())
}

/// How far the rows of a group stand in.
const INDENT: f32 = 18.0;
/// The groups of islands: all of them but the games, which have a page of their own.
const GROUPS: [&[Island]; 6] = [
    &[Island::System, Island::Cpu, Island::Memory, Island::Disk, Island::Network],
    &[Island::Weather, Island::Air],
    &[Island::Timer, Island::Alarm],
    &[Island::Clip, Island::Snip, Island::Maps, Island::Calculator, Island::Clean, Island::Wallpaper],
    &[Island::Ai, Island::Github, Island::ScreenTime],
    &[Island::Charge, Island::Layout],
];

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool, page: Page) -> Self {
        List { ui, a, dry, marks: vec![], every: false, page, group: None, hits: vec![], quiet: false }
    }
    /// The rarer rows, folded behind one that says how many they are. With tiles each section is a page of its own, so
    /// there they are as any other.
    fn more(&mut self, f: impl Fn(&mut List<'_, 'a, 'p>)) {
        if self.ui.st.settings_tiled() {
            return f(self);
        }
        let name = self.page.name();
        let open = self.ui.st.cfg.general.unfolded.contains(&name);
        if !self.every {
            self.a.cut_top(super::room(8.0));
            let gap = super::room(8.0);
            let r = self.a.cut_top(super::room(44.0) + gap).inset(0.0, gap / 2.0);
            if !self.dry {
                let n = {
                    let mut l = List::new(&mut *self.ui, rect(0.0, 0.0, self.a.w, 1e5), true, self.page);
                    l.every = true;
                    f(&mut l);
                    l.hits.len()
                };
                let (c, title) = (self.ui.c, tr("More settings"));
                self.ui.p.fill(r, ROW_RADIUS, c.card);
                let mut q = r.inset(row_pad(), 0.0);
                self.ui.p.icon(if open { g::DOWN } else { g::RIGHT }, q.cut_right(14.0), 10.0, c.dim);
                q.cut_right(10.0);
                self.ui.text(title, q, 13.5, 600, c.text);
                let sub = tr("{} more").replace("{}", &n.to_string());
                if !open {
                    self.ui.right(&sub, q, 12.5, 400, c.faint);
                }
                let s = self.ui.spot(r, title, ROW_RADIUS, Act::Group(MORE));
                (s.role, s.detail) = (Role::Toggle(open), sub);
            }
        }
        if open || self.every {
            self.group = Some(MORE);
            f(self);
            self.group = None;
        }
    }
}
impl List<'_, '_, '_> {
    fn quiet(&mut self) -> &mut Self {
        self.quiet = true;
        self
    }
    /// A mark beside a row that is not as it came; a click on it puts that back.
    fn changed(&mut self, r: Rect, y: f32, title: &str, back: Option<Change>) {
        let Some(f) = back else { return };
        let w = row_pad().min(22.0);
        let q = rect(r.x + (row_pad() - w) / 2.0, y - 11.0, w, 22.0);
        self.ui.p.circle(q.cx(), q.cy(), 2.5, self.ui.c.accent);
        let s = self.ui.spot(q, tr("Changed. A click puts it back as it came"), 9.0, Act::Set(f));
        (s.tip, s.detail) = (Some(tr("Changed. A click puts it back as it came").into()), title.into());
    }
    /// A page of its own behind a row.
    fn link(&mut self, glyph: char, title: &str, sub: &str, to: Page) {
        if let Some(r) = self.card_from(title, sub, 20.0, 34.0) {
            let c = self.ui.c;
            self.ui.p.icon(glyph, rect(r.x + row_pad(), r.y, 20.0, r.h), 16.0, c.accent);
            self.ui.p.icon(g::RIGHT, rect(r.right() - row_pad() - 14.0, r.y, 14.0, r.h), 10.0, c.dim);
            self.ui.spot(r, title, ROW_RADIUS, Act::Category(to)).detail = sub.into();
        }
    }
    /// A row begins here: the search finds it by its name and by what is said under it.
    fn met(&mut self, title: &str, sub: &str) {
        if self.dry {
            // The first search hit for an expandable island group is its heading.
            let group = self.group.filter(|_| self.page == Page::Islands).and_then(|n| self.hits.iter().find(|h| h.group == Some(n)));
            let section = match group {
                Some(h) => h.title.clone(),
                None => self.marks.last().map_or(String::new(), |m| m.1.clone()),
            };
            self.hits.push(Hit { page: self.page, group: self.group, part: self.marks.len().saturating_sub(1), section, title: title.into(), sub: sub.into(), y: self.a.y });
        }
    }
    /// The card of a row. The one the search led to is lit.
    fn back(&self, r: Rect, title: &str) {
        self.ui.p.fill(r, ROW_RADIUS, self.ui.c.card);
        if self.ui.st.settings_found.as_deref() == Some(title) {
            self.ui.p.fill(r, ROW_RADIUS, self.ui.c.accent.alpha(0.2));
        }
    }
    /// Islands of one kind behind one row: what of them is on the bar, and a click unfolds them.
    fn unfold(&mut self, n: u8, glyph: char, title: &str, on: Vec<&str>) -> bool {
        let open = self.every || self.ui.st.settings_group == Some(n);
        let sub = if on.is_empty() { tr("Not on the bar").to_string() } else { on.join(", ") };
        // Found by the search, it is unfolded.
        self.group = Some(n);
        self.met(title, &sub);
        self.group = None;
        let gap = super::room(8.0);
        let r = self.a.cut_top(super::room(56.0) + gap).inset(0.0, gap / 2.0);
        if !self.dry {
            let c = self.ui.c;
            self.back(r, title);
            let mut q = r.inset(row_pad(), 0.0);
            self.ui.p.icon(glyph, q.cut_left(20.0), 16.0, if on.is_empty() { c.dim } else { c.accent });
            q.cut_left(14.0);
            self.ui.p.icon(if open { g::DOWN } else { g::RIGHT }, q.cut_right(14.0), 10.0, c.dim);
            q.cut_right(8.0);
            let y = q.cy() - 19.0;
            self.ui.text(title, rect(q.x, y, q.w, 20.0), 13.5, 400, c.text);
            self.ui.text(&sub, rect(q.x, y + 20.0, q.w, 18.0), 12.0, 400, c.faint);
            let s = self.ui.spot(r, title, ROW_RADIUS, Act::Group(n));
            s.role = Role::Toggle(open);
            s.detail = sub;
        }
        if open {
            self.group = Some(n);
            self.a.cut_left(INDENT);
        }
        open
    }
    fn folded(&mut self) {
        self.group = None;
        self.a = rect(self.a.x - INDENT, self.a.y, self.a.w + INDENT, self.a.h);
    }
    /// Switches for some islands.
    fn islands(&mut self, list: &[(Island, &str)]) {
        for &(i, sub) in list {
            let on = self.ui.st.cfg.bar.order.contains(&i);
            self.island(island_name(i), sub, i, on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
        }
    }
    fn section(&mut self, glyph: char, s: &str) {
        if self.dry {
            self.marks.push((glyph, s.to_string(), self.a.y));
        }
        self.a.cut_top(super::room(8.0));
        let r = self.a.cut_top(28.0);
        if !self.dry {
            let mut q = r.inset(4.0, 0.0);
            if glyph == g::LOGO {
                self.ui.glyph(glyph, q.cut_left(18.0), 15.0, self.ui.c.dim);
                q.cut_left(8.0);
            }
            self.ui.text(s, q, 12.5, 600, self.ui.c.dim);
        }
    }
    /// A sign of its own after the name of the section just begun.
    fn sign(&mut self, s: &str, draw: impl FnOnce(&Ui, Rect)) {
        if !self.dry {
            let w = self.ui.p.measure(s, 12.5, 600);
            draw(self.ui, rect(self.a.x + 4.0 + w + 8.0, self.a.y - 28.0 + 5.0, 18.0, 18.0));
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(row_pad(), 0.0))
    }
    /// How much more than one line takes what is said under a name, where it is as wide as `w`.
    fn longer(&self, sub: &str, w: f32) -> f32 {
        if sub.is_empty() || w <= 0.0 || self.ui.fitted(sub, w, 12.0, 400, 0.93) < 12.0 || self.ui.p.measure(sub, 12.0, 400) <= w {
            return 0.0;
        }
        let line = self.ui.p.shared().measure("A", 12.0, 400, Some(w)).1;
        // Three lines are the most: more would be a page of its own.
        (self.ui.p.shared().measure(sub, 12.0, 400, Some(w)).1 - line).clamp(0.0, 2.0 * line).ceil()
    }
    /// What is said under a name, on as many lines as `longer` made room for.
    fn under(&self, sub: &str, r: Rect, more: f32) {
        let c = self.ui.c.faint;
        if more > 0.0 {
            self.ui.para(sub, rect(r.x, r.y + 1.0, r.w, r.h + more), 12.0, c);
        } else {
            self.ui.text(sub, r, 12.0, 400, c);
        }
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card_from(title, sub, ctl, 0.0)
    }
    /// The same with room for something in front of the words.
    fn card_from(&mut self, title: &str, sub: &str, ctl: f32, lead: f32) -> Option<Rect> {
        self.met(title, sub);
        let (gap, drawn) = (super::room(8.0), if sub.is_empty() { 44.0 } else { 56.0 });
        let more = self.longer(sub, self.a.w - 2.0 * row_pad() - ctl - 14.0 - lead);
        let r = self.a.cut_top(super::room(drawn) + more + gap).inset(0.0, gap / 2.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.back(r, title);
        let mut q = r.inset(row_pad(), 0.0);
        q.cut_left(lead);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            let y = q.cy() - 19.0 - more / 2.0;
            self.ui.text(title, rect(q.x, y, w, 20.0), 13.5, 400, c.text);
            self.under(sub, rect(q.x, y + 20.0, w, 18.0), more);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, f: Flip) {
        let on = (f.get)(&self.ui.st.cfg);
        let set: Change = Rc::new(f.set);
        if let Some(r) = self.switch(title, sub, on, Act::Set(set.clone())) {
            self.changed(r, r.cy(), title, (on != (f.get)(fresh())).then_some(set));
        }
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) -> Option<Rect> {
        let r = self.card(title, sub, 44.0)?;
        let from = self.ui.out.spots.len();
        self.ui.toggle(r, row_pad(), ROW_RADIUS, on, title, act);
        self.picture(from, title);
        Some(r)
    }
    /// An island: whether it is on the bar, and as its icon alone or with text.
    fn island(&mut self, title: &str, sub: &str, i: Island, on: bool, act: Act) {
        let worded = self.ui.st.cfg.worded(i).filter(|_| on);
        let names = [(tr("Icon"), false), (tr("With text"), true)];
        let w = if worded.is_some() { names.iter().map(|n| self.ui.p.measure(n.0, 12.5, 600)).fold(0.0, f32::max) * names.len() as f32 + 26.0 * names.len() as f32 } else { 0.0 };
        let Some(r) = self.card(title, sub, 44.0 + if w > 0.0 { w + 14.0 } else { 0.0 }) else { return };
        self.ui.toggle(r, row_pad(), ROW_RADIUS, on, title, act);
        let tip = super::scene::isle_tip(self.ui.st, i);
        if let Some(s) = self.ui.out.spots.last_mut() {
            s.tip = tip.clone();
        }
        if let Some(now) = worded {
            let v = names.map(|(l, text)| (l.to_string(), now == text, Act::Set(Rc::new(move |c: &mut Config| c.word(i, text)))));
            let from = self.ui.out.spots.len();
            self.ui.segments(rect(r.right() - row_pad() - 56.0 - w, r.cy() - 16.0, w, 32.0), &v);
            self.ui.out.spots[from..].iter_mut().for_each(|s| (s.detail, s.tip) = (title.into(), tip.clone()));
        }
    }
    /// What the controls drawn since `from` change is shown in a small picture beside the row.
    fn picture(&mut self, from: usize, title: &str) {
        let (st, page) = (self.ui.st, self.page);
        for s in &mut self.ui.out.spots[from..] {
            let choice = if s.label == title { "" } else { &s.label };
            s.tip = super::scene::tip(st, page, title, choice);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let quiet = std::mem::take(&mut self.quiet);
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 32.0) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
        self.picture(from, title);
        if !quiet {
            self.changed(rect(q.x - row_pad(), q.y, q.w, q.h), q.cy(), title, unchosen(items));
        }
    }
    /// A choice with too many answers for the side of a row: they go under the title, across the whole card.
    fn choices(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let quiet = std::mem::take(&mut self.quiet);
        self.met(title, sub);
        let (gap, drawn) = (super::room(8.0), if sub.is_empty() { 88.0 } else { 100.0 });
        let more = self.longer(sub, self.a.w - 2.0 * row_pad());
        let r = self.a.cut_top(super::room(drawn) + more + gap).inset(0.0, gap / 2.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        self.back(r, title);
        let q = r.inset(row_pad(), 0.0);
        self.ui.text(title, rect(q.x, q.y + 10.0, q.w, 20.0), 13.5, 400, c.text);
        if !sub.is_empty() {
            self.under(sub, rect(q.x, q.y + 30.0, q.w, 18.0), more);
        }
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(rect(q.x, r.bottom() - 48.0, q.w, 34.0), &v);
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
        self.picture(from, title);
        if !quiet {
            self.changed(r, q.y + 20.0, title, unchosen(items));
        }
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    /// A choice too long for a row: what is chosen now, and a click opens the rest as a menu.
    fn drop(&mut self, title: &str, now: &str, act: Act) {
        let w = self.ui.p.measure(now, 13.0, 600) + 32.0 + 22.0;
        let Some(q) = self.row(title, "", w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        let c = self.ui.c;
        self.ui.button(r, None, "", Kind::Normal, act);
        if let Some(s) = self.ui.out.spots.last_mut() {
            (s.label, s.detail) = (now.into(), title.into());
        }
        self.ui.text(now, rect(r.x + 16.0, r.y, w - 48.0, r.h), 13.0, 600, c.text);
        self.ui.p.icon(g::DOWN, rect(r.right() - 32.0, r.y, 20.0, r.h), 10.0, c.dim);
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * row_pad()) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

/// Liquid glass, in the section of the glass: a look to start from, and each part of it by hand.
fn liquid(l: &mut List) {
    let st = l.ui.st;
    let lq = &st.cfg.look.liquid;
    let preset = |p: LiquidPreset| -> Pick { (preset_name(p), lq.preset == p, Rc::new(move |c: &mut Config| c.look.liquid.apply(p))) };
    l.pick(tr("Liquid glass"), if lq.preset == LiquidPreset::Custom && lq.slot.is_none() { tr("Set by hand") } else { "" }, &LiquidPreset::ALL.map(preset));
    if !lq.off() {
        l.note(&tr("Liquid glass asks more of the graphics card than plain glass. If things stutter, choose “{}”.").replace("{}", tr("No effects")));
    }
    // Looks of one's own: up to three, put on with a click, the next one kept from what is set now.
    let names: Vec<String> = (0..lq.saved.len()).map(|i| look_name(lq, i)).collect();
    let mut mine: Vec<Pick> = names.iter().enumerate().map(|(i, n)| -> Pick { (n.as_str(), lq.slot == Some(i), Rc::new(move |c: &mut Config| c.look.liquid.take(i))) }).collect();
    let fresh = !lq.saved.iter().any(|v| *v == lq.values());
    if lq.saved.len() < LiquidPreset::SLOTS && fresh {
        mine.push((
            tr("+ Save current"),
            false,
            Rc::new(|c: &mut Config| {
                c.look.liquid.slot = None;
                c.look.liquid.keep();
            }),
        ));
    }
    let sub = if lq.saved.is_empty() { tr("Set the sliders, then keep the look") } else { "" };
    if !mine.is_empty() {
        l.quiet().pick(tr("My presets"), sub, &mine);
    }
    if let Some(s) = lq.slot {
        let n = &names[s];
        l.field(tr("Name"), "", Field::LookName, &tr("Mine {}").replace("{}", &(s + 1).to_string()));
        if fresh {
            l.button(&tr("{} was changed").replace("{}", n), "", tr("Save"), Act::Set(Rc::new(|c: &mut Config| c.look.liquid.keep())));
        }
        l.button(&tr("Remove {}").replace("{}", n), "", tr("Remove"), Act::Set(Rc::new(move |c: &mut Config| c.look.liquid.forget(s))));
    }
    let knobs = [
        (tr("Refraction"), tr("How much the edge bends what is behind it"), lq.refraction),
        (tr("Depth"), tr("How thick the edge looks"), lq.depth),
        (tr("Light angle"), tr("Where the light falls from"), (lq.light_angle + 180.0) / 360.0),
        (tr("Highlight"), tr("How brightly the edge catches the light"), lq.light),
        (tr("Dispersion"), tr("Colours splitting at the edge"), lq.dispersion),
        (tr("Frost"), tr("How much the glass blurs"), lq.frost),
    ];
    for (n, (title, sub, v)) in knobs.into_iter().enumerate() {
        if let Some(q) = l.row(title, sub, 230.0) {
            let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
            l.ui.slider(r, v, None, title, Slide::Liquid(n as u8));
        }
    }
    // Only what is behind the window can be looked at instead.
    if st.cfg.look.glass == Glass::Live {
        l.toggle(tr("Bend what is really behind"), tr("Sharp, from the screen. The heaviest load on the graphics card: not for weak or overclocked ones"), flip!(look.liquid.honest));
        if lq.honest && !lq.off() {
            l.note(if st.honest {
                tr("Glide Island is now left out of screenshots and streams, so that the glass does not see itself.")
            } else {
                tr("The screen could not be looked at, so the glass only imitates it.")
            });
        }
    }
}

/// A screen in a few words: its name or, with `main` beside it, where it is, and how many pixels it has.
fn display(d: &smooth_platform::power::Display, n: usize, main: Option<&smooth_platform::power::Display>) -> String {
    let px = format!("{} × {}", d.size.0, d.size.1);
    let Some(m) = main else {
        return if d.name.is_empty() { format!("{} {n}, {px}", tr("Screen")) } else { format!("{}, {px}", d.name) };
    };
    let side = match () {
        _ if d.at.0 >= m.at.0 + m.size.0 => tr("Right"),
        _ if d.at.0 + d.size.0 <= m.at.0 => tr("Left"),
        _ if d.at.1 < m.at.1 => tr("Top"),
        _ => tr("Bottom"),
    };
    format!("{px} · {side}")
}
/// What the user called a look of their own of liquid glass, or the name it comes with.
fn look_name(lq: &Liquid, i: usize) -> String {
    lq.names.get(i).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| tr("Mine {}").replace("{}", &(i + 1).to_string()))
}
pub fn profile_name(p: &Profile, i: usize) -> String {
    if p.name.is_empty() {
        tr("Profile {}").replace("{}", &(i + 1).to_string())
    } else {
        p.name.clone()
    }
}
fn part_name(p: Part) -> (&'static str, &'static str) {
    match p {
        Part::Look => (tr("Appearance"), tr("Theme, glass, liquid glass, shape, motion")),
        Part::Bar => (tr("Bar"), tr("Place, islands, icons, Start")),
        Part::Devices => (tr("Devices battery"), tr("Look, names, icons, percent")),
        Part::Layout => (tr("Keyboard layout"), tr("Letters, flag")),
    }
}

/// Profiles: all of how Smooth looks kept under a name, put on with one click; each keeps only the parts it is told to.
fn profiles(l: &mut List) {
    let st = l.ui.st;
    let pr = &st.cfg.profiles;
    l.section(g::PERSON, tr("Profiles"));
    let names: Vec<String> = pr.saved.iter().enumerate().map(|(i, p)| profile_name(p, i)).collect();
    let mut tabs: Vec<Pick> = names.iter().enumerate().map(|(i, n)| -> Pick { (n.as_str(), pr.on == Some(i), Rc::new(move |c: &mut Config| Profiles::wear(c, i))) }).collect();
    if pr.saved.len() < Profiles::MOST {
        tabs.push((tr("+ New"), false, Rc::new(|c: &mut Config| Profiles::add(c))));
    }
    l.quiet().pick(tr("My profiles"), if pr.saved.is_empty() { tr("All of how Glide Island looks, put on with one click") } else { "" }, &tabs);
    let on = pr.on.filter(|i| *i < pr.saved.len());
    profile_files(l, on);
    let Some(i) = on else { return };
    let p = &pr.saved[i];
    l.field(tr("Name"), "", Field::ProfileName, &tr("Profile {}").replace("{}", &(i + 1).to_string()));
    l.note(tr("What putting on the profile changes. A part that is off stays as it is now."));
    for part in Part::ALL {
        let (title, sub) = part_name(part);
        let has = p.has(part);
        l.switch(title, sub, has, Act::Set(Rc::new(move |c: &mut Config| Profiles::change(c, i, part, !has))));
    }
    if !p.worn(&st.cfg) {
        let keep = Act::Set(Rc::new(move |c: &mut Config| {
            let now = c.clone();
            if let Some(p) = c.profiles.saved.get_mut(i) {
                p.keep_again(&now);
            }
        }));
        l.button(&tr("{} was changed").replace("{}", &names[i]), tr("Keep the settings as they are now"), tr("Save"), keep);
    }
    l.button(&tr("Remove {}").replace("{}", &names[i]), "", tr("Remove"), Act::Set(Rc::new(move |c: &mut Config| Profiles::forget(c, i))));
}

/// To a file and from one.
fn profile_files(l: &mut List, on: Option<usize>) {
    let many = l.ui.st.cfg.profiles.saved.len();
    let mut all = vec![(tr("Import"), Act::ImportProfiles)];
    if let Some(i) = on {
        all.push((tr("Export"), Act::ExportProfiles(Some(i))));
    }
    if many > 1 || many == 1 && on.is_none() {
        all.push((tr("Export all"), Act::ExportProfiles(None)));
    }
    let wide: Vec<f32> = all.iter().map(|b| l.ui.p.measure(b.0, 13.0, 600) + 32.0).collect();
    let w = wide.iter().sum::<f32>() + 8.0 * (all.len() - 1) as f32;
    let title = tr("Profiles in a file");
    if let Some(q) = l.row(title, tr("For another computer or a friend. Without accounts and keys"), w) {
        let mut x = q.right() - w;
        for ((label, act), w) in all.into_iter().zip(wide) {
            l.ui.button(rect(x, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail = title.into();
            x += w + 8.0;
        }
    }
}

pub fn preset_name(p: LiquidPreset) -> &'static str {
    match p {
        LiquidPreset::Ios => tr("Default"),
        LiquidPreset::Soft => tr("Soft"),
        LiquidPreset::Frosted => tr("Frosted"),
        LiquidPreset::Off => tr("No effects"),
        LiquidPreset::Custom => tr("Set by hand"),
    }
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Network and sound"),
        Island::Clock => tr("Date and time"),
        _ if i.tray() => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Charge => tr("Devices battery"),
        Island::Weather => tr("Weather"),
        Island::Layout => tr("Keyboard layout"),
        Island::System => tr("Resources"),
        Island::Clean => tr("Cleaning"),
        Island::Games => tr("Games"),
        Island::Shelf => tr("Pinned games"),
        Island::Calculator => tr("Calculator"),
        Island::Snip => tr("Screenshot"),
        Island::Maps => tr("Maps"),
        Island::Clip => tr("Last copied text"),
        Island::Air => tr("Air quality"),
        Island::Timer => tr("Timer and focus"),
        Island::Alarm => tr("Alarm"),
        _ => tr("Note"),
    }
}

/// The way to a key of IQAir in three small drawings. They show what to do, not what the website looks like.
fn air_steps(l: &mut List) {
    let gap = super::room(8.0);
    let r = l.a.cut_top(124.0 + gap).inset(0.0, gap / 2.0);
    if l.dry {
        return;
    }
    let (c, ui) = (l.ui.c, &*l.ui);
    ui.p.fill(r, ROW_RADIUS, c.card);
    let q = r.inset(row_pad(), 0.0);
    let (between, h) = (28.0, 70.0);
    let w = (q.w - 2.0 * between) / 3.0;
    for (i, label) in [tr("Sign in"), tr("Create a Community key"), tr("Press Copy")].into_iter().enumerate() {
        let m = rect(q.x + i as f32 * (w + between), q.y + 14.0, w, h);
        ui.p.fill(m, 8.0, c.line);
        ui.p.stroke(m, 8.0, 1.0, c.line);
        let line = |x: f32, y: f32, w: f32| ui.p.fill(rect(x, y, w, 5.0), 2.5, c.faint);
        let (cx, cy) = (m.x + m.w / 2.0, m.cy());
        match i {
            0 => {
                ui.p.icon(g::PERSON, rect(cx - 10.0, m.y + 7.0, 20.0, 18.0), 15.0, c.dim);
                line(cx - 32.0, m.y + 31.0, 64.0);
                line(cx - 32.0, m.y + 41.0, 64.0);
                ui.p.fill(rect(cx - 32.0, m.y + 51.0, 64.0, 11.0), 4.0, c.accent);
            }
            1 => {
                ui.p.fill(rect(cx - 15.0, cy - 15.0, 30.0, 30.0), 15.0, c.accent);
                ui.p.icon(g::ADD, rect(cx - 15.0, cy - 15.0, 30.0, 30.0), 13.0, c.on_accent);
            }
            _ => {
                let bar = rect(m.x + 12.0, cy - 13.0, m.w - 24.0, 26.0);
                ui.p.stroke(bar, 6.0, 1.0, c.faint);
                let copy = rect(bar.right() - 27.0, bar.y + 3.0, 24.0, 20.0);
                ui.p.fill(copy, 5.0, c.accent);
                ui.p.icon(g::COPY, copy, 11.0, c.on_accent);
                ui.p.icon(g::KEY, rect(bar.x + 6.0, bar.y, 16.0, bar.h), 11.0, c.dim);
                let mut x = bar.x + 29.0;
                while x < copy.x - 8.0 {
                    ui.p.circle(x, bar.cy(), 2.0, c.dim);
                    x += 8.0;
                }
            }
        }
        if i < 2 {
            ui.p.icon(g::RIGHT, rect(m.right(), m.y, between, h), 11.0, c.faint);
        }
        ui.center(&format!("{}. {label}", i + 1), rect(m.x - 12.0, m.bottom() + 9.0, w + 24.0, 18.0), 12.0, 400, c.dim);
    }
}

fn action_name(a: Action) -> &'static str {
    match a {
        Action::Start => tr("Start and search"),
        Action::Home => tr("Home panel"),
        Action::Quick => tr("Quick settings"),
        Action::Resources => tr("Resources"),
        Action::Calendar => tr("Calendar"),
        Action::Clock => tr("Clock"),
        Action::Weather => tr("Weather"),
        Action::Clips => tr("What you copied"),
        Action::Sound => tr("Sound output"),
        Action::Mic => tr("Microphone on or off"),
        Action::Layouts => tr("Keyboard layouts"),
        Action::Tray => tr("Apps in the background"),
        Action::PlayPause => tr("Play or pause"),
        Action::NextTrack => tr("Next track"),
        Action::PrevTrack => tr("Previous track"),
        Action::Games => tr("Games"),
        Action::Panels => tr("Hide or show the islands"),
        Action::PanelsPin => tr("Pin or unpin the islands"),
        Action::EdgeBottom => tr("Hide the bottom edge"),
        Action::EdgeTop => tr("Hide the top edge"),
        Action::EdgeLeft => tr("Hide the left edge"),
        Action::EdgeRight => tr("Hide the right edge"),
        Action::Settings => tr("Glide Island settings"),
    }
}

/// Where on the screen a part of an edge is.
fn nook_name(n: Nook) -> &'static str {
    match (n.rim, n.part) {
        (Rim::Bottom, Stretch::Start) => tr("Bottom left"),
        (Rim::Bottom, Stretch::Middle) => tr("Bottom"),
        (Rim::Bottom, Stretch::End) => tr("Bottom right"),
        (Rim::Top, Stretch::Start) => tr("Top left"),
        (Rim::Top, Stretch::Middle) => tr("Top"),
        (Rim::Top, Stretch::End) => tr("Top right"),
        (Rim::Left, Stretch::Start) => tr("Left, high"),
        (Rim::Left, Stretch::Middle) => tr("Left"),
        (Rim::Left, Stretch::End) => tr("Left, low"),
        (Rim::Right, Stretch::Start) => tr("Right, high"),
        (Rim::Right, Stretch::Middle) => tr("Right"),
        (Rim::Right, Stretch::End) => tr("Right, low"),
    }
}

/// One shortcut of the user's own: its keys, which a click records anew, and a way back to the ones it came with.
fn shortcut(l: &mut List, a: Action) {
    let (cfg, recording) = (&l.ui.st.cfg.shortcuts, l.ui.st.recording == Some(a));
    let keys = cfg.get(a);
    let changed = keys != a.default_keys();
    let (title, shown) = (action_name(a), keys.map(|k| k.shown()));
    let sub = match keys.and_then(|k| k.clash()) {
        Some(Clash::Windows) => tr("Windows uses these keys too; Glide Island goes first"),
        Some(Clash::Programs) => tr("Programs may use these keys; Glide Island goes first"),
        Some(Clash::AltGr) => tr("On some layouts these keys type a letter"),
        None => "",
    };
    let label = if recording { tr("Press the keys…") } else { shown.as_deref().unwrap_or(tr("Not set")) };
    let w = l.ui.p.measure(label, 12.5, 600) + 24.0;
    let Some(mut q) = l.row(title, sub, w + 40.0) else { return };
    let c = l.ui.c;
    let r = rect(q.right() - w, q.cy() - 15.0, w, 30.0);
    l.ui.spot(r, &format!("{title}: {label}"), 9.0, Act::Record(Some(a)));
    l.ui.p.fill(r, 9.0, c.track);
    if recording {
        l.ui.p.stroke(r, 9.0, 1.5, c.accent);
    }
    l.ui.center(
        label,
        r,
        12.5,
        600,
        if recording {
            c.accent
        } else if keys.is_some() {
            c.text
        } else {
            c.faint
        },
    );
    if changed && !recording {
        q.cut_right(w + 6.0);
        let name = tr("Back to default");
        let s = l.ui.icon_button(q.cut_right(30.0).center(28.0, 28.0), g::UNDO, name, Act::Set(Rc::new(move |c| c.shortcuts.reset(a))));
        s.tip = Some(name.into());
        s.detail = title.into();
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            if st.settings_tiled() {
                l.section(g::SLIDERS, tr("Basics"));
            }
            l.drop(tr("Language"), &super::menu::language(st, cfg.general.language), Act::Open(What::Menu(Menu::Language)));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Auto") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Date under the time"), tr("With the year, as in Windows"), flip!(general.date_below));
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), flip!(general.replace_taskbar));
            let sub = match cfg.general.shake {
                Shake::Glass => tr("A magnifier opens and follows the pointer. It closes when the mouse rests or you click"),
                Shake::Pointer => tr("It grows while you shake the mouse, as on a Mac"),
            };
            l.toggle(tr("Shake to find the pointer"), sub, flip!(general.shake_pointer));
            l.more(|l| {
                l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
                me(l);
                l.toggle(tr("Week starts on Monday"), "", flip!(general.week_starts_monday));
                l.pick(tr("Navigation in the settings"), "", picks!(cfg.general.settings_nav, general.settings_nav; tr("List") => SettingsNav::List, tr("Tiles") => SettingsNav::Tiles));
                l.toggle(tr("Pictures beside the settings"), tr("Point at a row to see what it changes"), flip!(general.hints));
                l.button(tr("Setup wizard"), tr("Appearance, bar and first steps"), tr("Open"), Act::Open(What::Welcome(0)));
                if cfg.general.shake_pointer {
                    l.section(g::MOUSE, tr("Pointer"));
                }
                if cfg.general.shake_pointer {
                    l.pick(tr("What a shake shows"), "", picks!(cfg.general.shake, general.shake; tr("Magnifier") => Shake::Glass, tr("Large pointer") => Shake::Pointer));
                    if let Some(q) = l.row(tr("How large it grows"), "", 284.0) {
                        let c = l.ui.c;
                        let value = rect(q.right() - 48.0, q.cy() - 10.0, 48.0, 20.0);
                        let r = rect(q.right() - 284.0, q.cy() - 15.0, 228.0, 30.0);
                        l.ui.slider(r, (cfg.general.shake_size - 1.5) / 3.5, None, tr("How large it grows"), Slide::Shake);
                        let n = format!("{:.2}", cfg.general.shake_size);
                        let n = n.trim_end_matches('0').trim_end_matches('.');
                        l.ui.right(&format!("\u{d7}{}", n.replace('.', ",")), value, 12.5, 400, c.text);
                    }
                }
                l.section(g::SCREEN, "Windows");
                l.switch(tr("Pin from Explorer"), tr("In the menu of a program, under Show more options"), cfg.general.file_menu, Act::FileMenu(!cfg.general.file_menu));
                l.section(g::UNDO, tr("Defaults"));
                let title = tr("Reset all settings");
                let back = if st.reset_kept { tr("Puts everything back as it was before the reset") } else { tr("Works after a reset: puts everything back as it was") };
                let two = [
                    (tr("Reset"), tr("Looks, bar, shortcuts and the rest become as at the first start"), Some(Act::Open(What::Menu(Menu::Reset)))),
                    (tr("Bring back"), back, st.reset_kept.then_some(Act::ResetBack)),
                ];
                let wide = two.each_ref().map(|b| l.ui.p.measure(b.0, 13.0, 600) + 32.0);
                if let Some(q) = l.row(title, tr("Your name, pins, games, accounts and profiles stay"), wide[0] + wide[1] + 8.0) {
                    let mut x = q.right() - wide[0] - wide[1] - 8.0;
                    for ((label, tip, act), w) in two.into_iter().zip(wide) {
                        let r = rect(x, q.cy() - 16.0, w, 32.0);
                        x += w + 8.0;
                        let s = match act {
                            Some(act) => l.ui.button(r, None, label, Kind::Normal, act),
                            // Nothing was reset yet, so there is nothing to bring back; pointing at it says so.
                            None => {
                                l.ui.center(label, r, 13.0, 600, l.ui.c.faint);
                                let s = l.ui.spot(r, label, 14.0, Act::None);
                                s.glow = None;
                                s
                            }
                        };
                        (s.detail, s.tip) = (tip.into(), Some(tip.into()));
                    }
                }
            });
        }
        Page::Look => {
            l.section(g::THEME, tr("Ready looks"));
            ready(l);
            l.section(g::BRUSH, tr("Theme"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            accent(l);
            roundness(l);
            let moves = |label: &'static str, m: Moves| -> Pick { (label, cfg.look.moves() == Some(m), Rc::new(move |c: &mut Config| c.look.go(m))) };
            let sub = if cfg.look.moves().is_none() { tr("Set by hand") } else { "" };
            l.quiet().pick(tr("Motion"), sub, &[moves(tr("Gentle"), Moves::Calm), moves(tr("Lively"), Moves::Lively), moves(tr("Quick"), Moves::Quick)]);
            l.more(|l| {
                profiles(l);
                // Glass and liquid glass are one thing: what the panels are made of.
                l.section(g::DROP, tr("Glass"));
                l.pick(
                    tr("Background"),
                    tr("Live blurs what is behind; wallpaper costs less"),
                    picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
                );
                if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
                }
                paint(l);
                liquid(l);
                l.section(g::SHAPE, tr("Shape"));
                l.pick(
                    tr("Airiness"),
                    tr("Room inside panels, islands and between them"),
                    picks!(cfg.look.air, look.air; tr("Compact") => Air::Compact, tr("As usual") => Air::Normal, tr("Spacious") => Air::Airy),
                );
                l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
                l.section(g::LAYERS, tr("Shadow"));
                shadows(l);
                l.section(g::SPARKLE, tr("Motion"));
                l.choices(
                    tr("Panels appear"),
                    tr("How panels and pop-ups come out"),
                    picks!(cfg.look.appear, look.appear; tr("Springy") => Appear::Spring, tr("Like iOS") => Appear::Ios, tr("Fade") => Appear::Fade, tr("Slide") => Appear::Slide, tr("Lamp") => Appear::Lamp, tr("Jelly") => Appear::Jelly, tr("Curtain") => Appear::Curtain),
                );
                let from = l.ui.out.spots.len();
                l.choices(
                    tr("Menus and tips appear"),
                    tr("Point at a choice and click it to see a tip come out that way"),
                    picks!(cfg.look.appear_small, look.appear_small; tr("Springy") => Appear::Spring, tr("Like iOS") => Appear::Ios, tr("Fade") => Appear::Fade, tr("Slide") => Appear::Slide, tr("Lamp") => Appear::Lamp, tr("Jelly") => Appear::Jelly, tr("Curtain") => Appear::Curtain),
                );
                for s in &mut l.ui.out.spots[from..] {
                    s.tip = Some(tr("This is how tips and menus come out").into());
                }
                hovers(l);
                l.choices(
                    tr("Icons under the wheel"),
                    tr("Turn the wheel over the apps on the bar when not all of them are shown"),
                    picks!(cfg.look.roll, look.roll; tr("Ribbon") => Roll::Ribbon, tr("Drum") => Roll::Drum, tr("Flip") => Roll::Flip, tr("Melt") => Roll::Melt),
                );
                l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
                l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
                l.toggle(tr("Scroll long titles"), "", flip!(look.marquee));
                l.toggle(tr("Colour from the album cover"), "", flip!(look.album_colour));
                if !st.look.animations {
                    l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
                }
            });
        }
        Page::Bar => {
            l.section(g::TASKBAR, tr("Position"));
            let edge = |label: &'static str, e: Edge| -> Pick { (label, cfg.bar.edge == e, Rc::new(move |c: &mut Config| c.bar.move_to(e))) };
            l.pick(tr("Place on the screen"), "", &[edge(tr("Bottom"), Edge::Bottom), edge(tr("Top"), Edge::Top)]);
            let stand = |label: &'static str, s: Stand| -> Pick { (label, cfg.bar.stand == s, Rc::new(move |c: &mut Config| c.bar.set_stand(s))) };
            l.choices(tr("How the bar stands"), "", &[stand(tr("Separate islands"), Stand::Islands), stand(tr("Dock, as on a Mac"), Stand::Dock), stand(tr("Strip, as in Windows"), Stand::Strip)]);
            l.pick(
                tr("Hide by itself"),
                tr("Touch a corner or the middle of the edge: the islands there come out. Win shows all of them."),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => {}
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            let shown = Island::ALL.iter().filter(|i| cfg.bar.order.contains(i) && !i.tray()).count();
            l.link(g::GRID, tr("Islands"), &tr("On the bar: {}").replace("{}", &shown.to_string()), Page::Islands);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
            l.more(|l| {
                l.section(g::SCREEN, tr("Screens"));
                // Which screens there are, and which of them have a bar too.
                let main = st.displays.first().map_or(String::new(), |d| format!("{}: {}", tr("Main screen"), display(d, 1, None)));
                l.toggle(tr("Duplicate on other screens"), &main, flip!(bar.all_screens));
                if let (true, [first, others @ ..]) = (cfg.bar.all_screens, &st.displays[..]) {
                    for (n, d) in others.iter().enumerate() {
                        let key = d.key.clone();
                        let title = if d.name.is_empty() { format!("{} {}", tr("Screen"), n + 2) } else { d.name.clone() };
                        let sub = display(&smooth_platform::power::Display { name: String::new(), ..d.clone() }, n + 2, Some(first));
                        l.switch(
                            &title,
                            &sub,
                            st.whole_bar(d),
                            Act::Set(Rc::new(move |c| {
                                let off = &mut c.bar.screens_off;
                                match off.iter().position(|k| *k == key) {
                                    Some(at) => drop(off.remove(at)),
                                    None => off.push(key.clone()),
                                }
                            })),
                        );
                    }
                }
                if cfg.bar.all_screens {
                    l.pick(
                        tr("Open apps"),
                        tr("On the bar of each screen"),
                        picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                    );
                }
                if cfg.bar.hide == Hide::Never {
                    l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), flip!(bar.reserve_space));
                }
                if cfg.bar.hide == Hide::Never && cfg.bar.rims().iter().any(|r| *r != cfg.bar.edge.into()) {
                    let sub = if cfg.bar.docks_over { "" } else { tr("Maximised windows end beside them") };
                    l.toggle(tr("Islands at the edges over windows"), sub, flip!(bar.docks_over));
                }
                // Each corner and edge of each screen that has islands.
                let keys = st.bar_keys();
                let several = st.displays.len() > 1;
                for (n, d) in st.displays.iter().enumerate().filter(|(_, d)| st.has_bar(d)) {
                    let away = st.tucked_on(d.monitor);
                    let nooks = cfg.bar.nooks(&st.order_on(d.monitor));
                    let pick = |k: Nook| -> Pick {
                        let (on, key, keys) = (away.contains(&k), d.key.clone(), keys.clone());
                        (nook_name(k), on, Rc::new(move |c| c.bar.tuck(&key, &keys, k, !on)))
                    };
                    let picks: Vec<Pick> = nooks.into_iter().map(pick).collect();
                    let name = if several { display(d, n + 1, None) } else { tr("Windows go all the way there; touch the edge to look").into() };
                    match &picks[..] {
                        [(_, on, change)] => drop(l.switch(tr("Hide until the edge is touched"), &name, *on, Act::Set(change.clone()))),
                        _ => l.quiet().choices(tr("Hide until the edge is touched"), &name, &picks),
                    }
                }
                l.section(g::APPS, tr("Apps"));
                l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), flip!(bar.middle_click_closes));
                let b = &cfg.bar;
                let some = |l: &'static str, n: u8| -> Pick { (l, b.apps_most == n && n > 0, Rc::new(move |c: &mut Config| (c.bar.apps_most, c.bar.apps_wide) = (n, n)) as Change) };
                l.pick(
                    tr("Icons at once"),
                    tr("Or drag an end of their island; smaller islands make room"),
                    &[(tr("Auto"), b.apps_most == 0, Rc::new(|c: &mut Config| (c.bar.apps_most, c.bar.apps_wide) = (0, 0)) as Change), some("6", 6), some("8", 8), some("10", 10), some("12", 12)],
                );
                l.pick(
                    tr("When there are many icons"),
                    if b.apps_fit == AppsFit::Shrink {
                        tr("The icons get smaller, so that more of them fit")
                    } else {
                        tr("The row gets longer up to the next island, to 16 icons; the rest is behind “…”")
                    },
                    picks!(cfg.bar.apps_fit, bar.apps_fit; tr("Longer row") => AppsFit::Grow, tr("Smaller icons") => AppsFit::Shrink),
                );
                if st.displays.len() > 1 {
                    l.toggle(tr("Open windows where you clicked"), tr("Programs started from the bar open on the same screen"), flip!(bar.open_here));
                }
                l.toggle(tr("Show names while pointing"), "", flip!(bar.labels));
            });
        }
        Page::Islands => {
            l.note(tr("Drag islands along the bar to arrange them, or away from it, to any edge of the screen."));
            l.islands(&[(Island::Pill, tr("Music, notifications and what is going on now"))]);
            l.pick(
                tr("Length of the pill"),
                tr("As the last song, but no longer than this"),
                picks!(cfg.bar.pill, bar.pill; tr("Short") => PillSize::Short, tr("Medium") => PillSize::Medium, tr("Long") => PillSize::Long),
            );
            l.toggle(tr("The latest instead of a greeting"), tr("The last notification or copied text, while nothing else goes on"), flip!(bar.pill_latest));
            if !cfg.bar.docks.is_empty() || !cfg.bar.homes.is_empty() {
                l.button(
                    tr("Islands apart from the bar"),
                    tr("And those on one screen only"),
                    tr("Bring back"),
                    Act::Set(Rc::new(|c| {
                        c.bar.docks.clear();
                        c.bar.stood.clear();
                        c.bar.homes.clear();
                    })),
                );
            }
            let shown = |n: usize| -> Vec<&'static str> { GROUPS[n].iter().filter(|i| cfg.bar.order.contains(i)).map(|i| island_name(*i)).collect() };
            // Processor, memory, disks and network: four islands, or one with a small task manager.
            let merged = cfg.bar.merged();
            let parts = if merged { Gauges::PARTS.into_iter().filter(|i| cfg.bar.gauges.has(*i)).map(island_name).collect() } else { shown(0) };
            let parts = if merged && parts.is_empty() { vec![tr("As one island")] } else { parts };
            if l.unfold(0, g::SPEED, tr("Resources"), parts) {
                l.island(
                    tr("Resources as one island"),
                    tr("A click shows what loads the computer"),
                    Island::System,
                    merged,
                    Act::Set(Rc::new(move |c| if merged { c.bar.split_gauges() } else { c.bar.merge_gauges() })),
                );
                for i in Gauges::PARTS {
                    if merged {
                        l.island(island_name(i), tr("On the resources island"), i, cfg.bar.gauges.has(i), Act::Set(Rc::new(move |c| c.bar.gauges.flip(i))));
                    } else {
                        l.islands(&[(i, "")]);
                    }
                }
                if cfg.bar.order.contains(&Island::Disk) || merged && cfg.bar.gauges.disk {
                    l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
                }
                l.folded();
            }
            if l.unfold(1, g::SUN, tr("Weather and air"), shown(1)) {
                l.islands(&[(Island::Weather, ""), (Island::Air, "")]);
                l.button(tr("Weather and accounts"), "", tr("Set up"), Act::Open(What::Settings(Page::Feeds)));
                l.folded();
            }
            if l.unfold(2, g::TIMER, tr("Timer, focus and alarm"), shown(2)) {
                l.islands(&[(Island::Timer, tr("Always on the bar; one click starts the focus")), (Island::Alarm, tr("Always on the bar; a click opens the home panel"))]);
                l.folded();
            }
            if l.unfold(3, g::TILES, tr("Tools"), shown(3)) {
                l.islands(&[(Island::Clip, tr("There only while something is copied"))]);
                // Both the dedicated island and the dynamic one can display a copied line.
                l.toggle(tr("Hide passwords"), tr("What looks like a password or a key gets stars on the island"), flip!(bar.clip_mask));
                l.islands(&[(Island::Snip, ""), (Island::Maps, ""), (Island::Calculator, ""), (Island::Clean, ""), (Island::Wallpaper, "")]);
                l.folded();
            }
            if l.unfold(4, g::REPORT, tr("Information"), shown(4)) {
                l.islands(&[(Island::Ai, ""), (Island::Github, ""), (Island::ScreenTime, "")]);
                l.folded();
            }
            if l.unfold(5, g::MOUSE, tr("Devices and layout"), shown(5)) {
                l.islands(&[(Island::Charge, "")]);
                l.button(tr("Devices battery"), "", tr("Set up"), Act::Open(What::Settings(Page::Devices)));
                l.islands(&[(Island::Layout, "")]);
                l.button(tr("Keyboard layout"), "", tr("Set up"), Act::Open(What::Settings(Page::Layout)));
                l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
                l.pick(tr("Pinned tray icons"), tr("Drag an icon onto the bar to pin it"), picks!(cfg.bar.tray_inside, bar.tray_inside; tr("Own island") => false, tr("Beside the network") => true));
                l.toggle(tr("Microphone"), tr("Beside the network and sound"), flip!(bar.mic));
                l.folded();
            }
            let games: Vec<&str> = [Island::Games, Island::Shelf].into_iter().filter(|i| cfg.bar.order.contains(i)).map(island_name).collect();
            l.link(g::GAMEPAD, tr("Games"), &if games.is_empty() { tr("Not on the bar").to_string() } else { games.join(", ") }, Page::Games);
        }
        Page::Games => {
            l.section(g::GAMEPAD, tr("Games"));
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), flip!(games.step_aside));
            l.islands(&[(Island::Games, tr("Opens the library of games"))]);
            games_icon(l);
            l.section(g::PIN, tr("Pinned games"));
            l.islands(&[(Island::Shelf, tr("Pinned games right on the bar"))]);
            l.toggle(tr("Pinned games apart"), tr("In a panel of their own: drag its top to the other side, its edge to widen it"), flip!(library.shelf));
            if cfg.library.shelf {
                l.pick(tr("Side of the pinned games"), "", picks!(cfg.library.shelf_left, library.shelf_left; tr("Left") => true, tr("Right") => false));
            }
            l.section(g::APPS, tr("Launchers"));
            l.note(tr("Whose games the Games island shows. Only what the launchers keep on this computer is read."));
            for x in smooth_core::config::Launcher::ALL {
                let on = cfg.library.launchers.contains(&x);
                let there = st.games.is_none() || st.launchers.contains(&x);
                l.switch(
                    x.name(),
                    if there { "" } else { tr("Not found on this computer") },
                    on,
                    Act::Set(Rc::new(move |c| if on { c.library.launchers.retain(|l| *l != x) } else { c.library.launchers.push(x) })),
                );
            }
        }
        Page::Home => {
            l.section(g::BELL, tr("Notifications"));
            let aside = st.notes_aside();
            l.toggle(tr("Do not disturb"), if aside { "" } else { tr("New ones wait quietly in the home panel") }, flip!(alerts.do_not_disturb));
            let now = cfg.alerts.in_pill.then_some(cfg.alerts.place);
            let at = |p: AlertPlace| -> (bool, Change) { (now == Some(p), Rc::new(move |c: &mut Config| (c.alerts.in_pill, c.alerts.place) = (true, p))) };
            let ((above, a), (isle, i), (corner, k)) = (at(AlertPlace::Above), at(AlertPlace::Island), at(AlertPlace::Corner));
            if st.notes_movable() {
                let to = |clock: bool| -> Change { Rc::new(move |c: &mut Config| c.notes_to(clock)) };
                l.pick(tr("List of notifications"), "", &[(tr("In the home panel"), !aside, to(false)), (tr("By the clock"), aside, to(true))]);
            }
            let mut places = vec![(tr("Above the island"), above, a), (tr("On the island"), isle, i), (tr("In the corner"), corner, k)];
            if aside {
                let (on, clock) = at(AlertPlace::Clock);
                places.insert(0, (tr("By the clock"), on, clock));
            }
            places.push((tr("Do not show"), now.is_none(), Rc::new(|c: &mut Config| c.alerts.in_pill = false)));
            l.choices(tr("Where to show"), if aside { "" } else { tr("Hidden ones stay in the list of the home panel") }, &places);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            if cfg.alerts.in_pill {
                l.toggle(tr("Without the banners of Windows"), tr("Calls and alarms stay"), flip!(alerts.alone));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.section(g::HOME, tr("What the pill opens"));
            l.toggle(tr("Music"), "", flip!(home.media));
            l.toggle(tr("Timer, focus and alarm"), "", flip!(home.timer));
            l.toggle(tr("Stash"), tr("Remembers what you copied"), flip!(home.stash));
            if !st.notes_aside() {
                l.toggle(tr("Notifications"), "", flip!(home.notifications));
            }
            l.section(g::FOCUS, tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
            l.more(|l| {
                l.section(g::HOME, tr("Dynamic island"));
                l.toggle(tr("Panels grow out of the islands"), tr("The home panel, Start and quick settings open out of their island. Off: in a window over it"), flip!(bar.dynamic));
                l.toggle(tr("Show the language when it is switched"), tr("For a moment, also while the bar is hidden"), flip!(bar.layout_told));
                // Without the pill it has no other place, nor while it opens their list.
                if !aside && cfg.bar.order.contains(&Island::Pill) {
                    l.toggle(tr("Bell beside the clock"), tr("Always there, with the number of new ones"), flip!(bar.bell_aside));
                }
                l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), flip!(alerts.codes));
                l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), flip!(alerts.shots));
                l.toggle(tr("When an island is hidden"), tr("5 seconds to bring it back"), flip!(alerts.hiding));
                l.section(g::APPS, tr("Buttons at the top"));
                l.toggle(tr("Notes and reminders"), "", flip!(home.planner));
                l.toggle(tr("Maps"), "", flip!(home.maps));
                l.toggle(tr("Show desktop"), tr("Hides all windows, the second click brings them back"), flip!(home.desktop));
                l.note(tr("The calendar and tasks are by the clock: point at the date, click it to write something down."));
                l.section(g::TIMER, tr("Timer, focus and alarm"));
                if cfg.home.timer {
                    l.pick(tr("Set the alarm with"), "", picks!(cfg.home.alarm, home.alarm; tr("Wheels") => AlarmDial::Wheels, tr("Line of the day") => AlarmDial::Day));
                }
                l.toggle(tr("Icon beside the countdown"), tr("On the timer, the focus and the alarm"), flip!(bar.count_icon));
                l.section(g::CODE, "T3 Code");
                // Under the title, across the card: beside it the explanation had no room.
                l.choices(
                    tr("Agents"),
                    if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                    picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
                );
                if !cfg.alerts.muted.is_empty() {
                    l.section(g::MAIL, tr("From other programs"));
                }
                for id in &cfg.alerts.muted {
                    let k = id.clone();
                    l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
                }
            });
        }
        Page::Start => {
            l.section(g::BRUSH, tr("Start button"));
            start_signs(l);
            l.section(g::TILES, tr("Start"));
            l.pick(tr("Icons in Start"), "", picks!(cfg.bar.start_size, bar.start_size; tr("Small") => StartSize::Small, tr("Normal") => StartSize::Normal, tr("Large") => StartSize::Large));
            l.pick(
                tr("Where Start opens"),
                "",
                picks!(cfg.bar.start_place, bar.start_place; tr("At the bottom") => StartPlace::Bottom, tr("Centre") => StartPlace::Middle, tr("At the button") => StartPlace::Button, tr("Left") => StartPlace::Left, tr("Right") => StartPlace::Right),
            );
            l.section(g::SEARCH, tr("Search"));
            l.choices(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, tr("Yandex") => Engine::Yandex, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), flip!(search.files));
            l.pick(tr("Open maps with"), tr("In a window of Glide Island, around your town"), picks!(cfg.search.maps, search.maps; tr("Yandex") => Maps::Yandex, "Google" => Maps::Google));
            l.more(|l| {
                l.section(g::BRUSH, tr("Look"));
                sign_forms(l);
                sign_look(l);
                l.section(g::TILES, tr("Pinned apps"));
                if cfg.bar.start_w > 0.0 || cfg.bar.start_h > 0.0 {
                    let size = format!("{} × {}", cfg.bar.start_w as u32, cfg.bar.start_h as u32);
                    l.button(tr("Size of Start"), &size, tr("Reset"), Act::Set(Rc::new(|c| (c.bar.start_w, c.bar.start_h) = (0.0, 0.0))));
                } else {
                    l.note(tr("Drag the edges or the corner of Start to make it as big as you like."));
                }
                l.toggle(tr("Fold the pinned apps"), tr("Only the first rows, like Windows; the rest one click away"), flip!(bar.start_folded));
                l.pick(
                    tr("Rows while folded"),
                    tr("The button beside Pinned folds and unfolds them too"),
                    picks!(cfg.bar.start_fold_rows, bar.start_fold_rows; "1" => 1, "2" => 2, "3" => 3, "4" => 4),
                );
                l.toggle(tr("Show recent files"), tr("Files opened lately, under the pinned apps"), flip!(search.recent));
                l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), flip!(search.all_apps));
                l.section(g::CLOCK, tr("Search history"));
                l.toggle(tr("Search history"), tr("The clock in the search field of Start. Stays on this computer"), flip!(search.history));
                if !l.ui.st.searches.is_empty() {
                    let last: Vec<_> = l.ui.st.searches.iter().take(3).cloned().collect();
                    l.button(tr("Clear the history"), &last.join(", "), tr("Delete"), Act::SearchesClear);
                }
                l.section(g::GLOBE, tr("Maps"));
                l.button(tr("Maps"), tr("Also in Start: “maps” and a place"), tr("Open"), Act::Maps(String::new()));
                l.section(g::INFO, tr("Good to know"));
                l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
            });
        }
        Page::Layout => {
            let on = cfg.bar.order.contains(&Island::Layout);
            l.section(g::TASKBAR, tr("Bar"));
            l.pick(
                tr("Where to show"),
                "",
                &[(tr("Own island"), on, Rc::new(|c: &mut Config| c.bar.layout_apart(true)) as Change), (tr("Beside the network"), !on, Rc::new(|c: &mut Config| c.bar.layout_apart(false)))],
            );
            l.pick(tr("Letters"), "", picks!(cfg.bar.layout_letters, bar.layout_letters; tr("Three") => LayoutLetters::Three, tr("Two") => LayoutLetters::Two));
            l.toggle(tr("Country flag"), tr("Beside the letters"), flip!(bar.layout_flag));
            l.toggle(tr("Always in Latin letters"), tr("RUS instead of РУС"), flip!(bar.layout_latin));
            l.section(g::LANGUAGE, tr("Installed now"));
            let all: Vec<_> = if st.layouts.is_empty() { st.layout.iter().cloned().collect() } else { st.layouts.clone() };
            for k in &all {
                let flag = cfg.bar.layout_flag;
                if let Some(q) = l.row(&k.name, "", if flag { 92.0 } else { 56.0 }) {
                    let ui = &*l.ui;
                    let c = ui.c;
                    let chip = rect(q.right() - 46.0, q.cy() - 12.0, 46.0, 24.0);
                    ui.p.fill(chip, 7.0, c.track);
                    ui.center(&super::bar::layout_short(st, k), chip, 11.5, 700, c.text);
                    if flag {
                        let fl = rect(chip.x - 34.0, q.cy() - 8.5, 24.0, 17.0);
                        super::flags::draw(ui.p, &c, &k.country, fl);
                    }
                }
            }
            l.button(tr("Add a language"), tr("Search among all layouts Windows has"), tr("Find"), Act::FindLanguage);
            l.section(g::DOWNLOAD, tr("Windows language packs"));
            let mut tags: Vec<String> = vec![];
            for k in &all {
                let tag = smooth_platform::keyboard::tag(k.hkl);
                if tag.is_empty() || tags.contains(&tag) {
                    continue;
                }
                if st.packs.iter().any(|p| p.eq_ignore_ascii_case(&tag)) {
                    l.row(&k.name, tr("The pack is installed"), 0.0);
                } else {
                    l.button(&k.name, tr("Windows in this language, spelling and handwriting"), tr("Get the pack"), Act::LanguagePack(tag.clone()));
                }
                tags.push(tag);
            }
            l.note(tr("Windows downloads a pack itself and asks for administrator rights. The layout works without it."));
            l.button(tr("Language settings"), tr("Add or remove layouts in Windows"), tr("Open settings"), Act::Url("ms-settings:regionlanguage".into()));
            l.section(g::SWITCH, tr("Switching"));
            l.note(tr("Win+Space switches to the other layout. With more than two, a list opens in the middle of the screen: Space, the arrows or the wheel go through it, Enter, a digit or a click switches, Esc closes. Typing a name finds any other layout to add. Hold Win and press Space again and again to switch when Win is let go."));
        }
        Page::Devices => {
            let on = cfg.bar.order.contains(&Island::Charge);
            l.section(g::TASKBAR, tr("Bar"));
            l.switch(
                tr("Battery island on the bar"),
                tr("Headsets, mice and keyboards on Bluetooth or their own dongle"),
                on,
                Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Charge) } else { c.bar.order.push(Island::Charge) })),
            );
            l.pick(tr("Look"), "", picks!(cfg.bar.charge_style, bar.charge_style; tr("Battery") => ChargeStyle::Battery, tr("Half ring") => ChargeStyle::Arc));
            l.toggle(tr("Device names"), tr("On the battery island"), flip!(bar.charge_name));
            l.toggle(tr("Device icons"), tr("On the battery island"), flip!(bar.charge_icon));
            if cfg.bar.charge_style == ChargeStyle::Battery {
                l.toggle(tr("Percent inside the battery"), "", flip!(bar.charge_percent));
            }
            l.toggle(tr("Colour by charge"), tr("Red below 33%, yellow below 66%, green above"), flip!(bar.charge_color));
            l.section(g::MOUSE, tr("Found now"));
            if st.charged.is_empty() {
                l.note(tr("No devices that report their battery"));
            }
            for d in &st.charged {
                let sub = match () {
                    _ if d.asleep => format!("{}% · {}", d.level, tr("Asleep, last known")),
                    _ if d.charging => format!("{}% · {}", d.level, tr("Charging")),
                    _ => format!("{}%", d.level),
                };
                l.row(&d.name, &sub, 0.0);
            }
            l.note(tr("A device that falls asleep keeps its last level, drawn faint, until it answers again."));
            l.section(g::INFO, tr("Supported devices"));
            for (maker, products) in smooth_platform::brands::SUPPORTED {
                // Names are the same in every language; what they are is told after them.
                let sub = if products == "2.4G" { tr("Mice and keyboards on a 2.4 GHz receiver").to_string() } else { products.to_string() };
                l.row(maker, &sub, 0.0);
            }
            l.row("Xbox", tr("Gamepads on a wireless adapter, in steps of about a third"), 0.0);
            l.row("Bluetooth", tr("Any device whose charge Windows shows"), 0.0);
            l.note(tr("Other devices appear by themselves if they report their charge over Bluetooth. Wired devices have no battery, so they are not listed."));
        }
        Page::Keys => {
            l.link(g::KEY, tr("Your shortcuts"), tr("And those built in"), Page::Hotkeys);
            l.link(g::LANGUAGE, tr("Keyboard layout"), &inside(Page::Layout), Page::Layout);
            l.section(g::SCREEN, tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), flip!(general.win_key));
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), flip!(general.alt_tab));
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), flip!(general.media_keys));
            l.toggle("Win+V", if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") }, flip!(general.clips_key));
            l.toggle("Win+Shift+S, Print Screen", tr("Glide Island’s own screenshot tool instead of the Snipping Tool"), flip!(general.snip));
            if cfg.general.snip {
                l.toggle(tr("Open screenshots in a window"), tr("Choose a part and it opens in the editor. Off: draw right on the screen"), flip!(general.snip_window));
            }
        }
        Page::Hotkeys => {
            l.section(g::KEY, tr("Your shortcuts"));
            for a in Action::ALL {
                shortcut(l, a);
            }
            l.note(tr("Click the keys and press new ones. Esc leaves them as they are, Backspace removes them."));
            l.section(g::KEYBOARD, tr("Built in"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Data => {
            for p in [Page::Feeds, Page::Ai, Page::Clean, Page::Privacy] {
                l.link(page(p).0, page(p).1, &inside(p), p);
            }
        }
        Page::Ai => {
            l.section(g::REPORT, tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]));
                    l.toggle("T3 Code", &sub, flip!(ai.t3))
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            if st.claude_ready {
                l.row("Claude Code", tr("Connected: limits update while you use it"), 0.0);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), flip!(ai.codex));
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(g::PERSON, tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(g::TASKBAR, tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(g::BELL, tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), flip!(ai.warn));
        }
        Page::Feeds => {
            l.section(g::SUN, tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(g::LEAF, tr("Air quality"));
            let col = st.air.as_ref().map_or(l.ui.c.dim, |a| super::bar::air_color(a.level()));
            l.sign(tr("Air quality"), |ui, r| super::bar::gas_mask(ui, r, col));
            let sub = match (&st.air, st.air_trouble) {
                _ if cfg.weather.air_key.is_empty() => tr("A free key from your account at IQAir"),
                _ if cfg.weather.town.is_none() => tr("Choose a town above first"),
                (_, Some(AirTrouble::Key)) => tr("IQAir does not accept this key"),
                (_, Some(AirTrouble::Often)) => tr("The limit of the key is used up for now"),
                (_, Some(AirTrouble::Silent)) => tr("IQAir does not answer; trying again soon"),
                (Some(_), None) => tr("Connected; refreshes every half hour"),
                (None, None) => tr("Asking IQAir…"),
            };
            l.field(tr("IQAir key"), sub, Field::AirKey, tr("Paste the key"));
            if cfg.weather.air_key.is_empty() {
                air_steps(l);
                l.button(tr("Get a key"), tr("Sign in, copy the key, and it is filled in by itself"), tr("Connect IQAir"), Act::AirKey(true));
                l.button(tr("With Google, or already signed in"), tr("Copy the key there within 15 minutes"), tr("Open in the browser"), Act::AirKey(false));
            } else {
                l.button(tr("IQAir account"), tr("Removes the key from this computer and turns air quality off"), tr("Log out"), Act::AirOut);
            }
            l.button(tr("Map of the air"), tr("Stations and pollution around your town"), tr("Open"), Act::AirMap);
            let own = cfg.bar.order.contains(&Island::Air);
            l.switch(tr("Air on an island of its own"), "", own, Act::Set(Rc::new(move |c| c.bar.split_air(!own))));
            if !own && !cfg.weather.air_key.is_empty() {
                l.toggle(tr("Air on the weather island"), "", flip!(weather.air_bar));
            }
            l.section(g::CALENDAR, tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(g::PERSON, tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Clean => {
            let (s, on) = (&st.clean, &cfg.cleaning);
            let ready = s.found.as_ref().map(|f| f.chosen(on));
            l.section(g::BROOM, tr("Disk space"));
            if s.busy {
                l.row(if s.found.is_some() { tr("Cleaning…") } else { tr("Counting…") }, tr("You can close this window"), 0.0);
            } else if s.sure {
                l.button(tr("Delete for good?"), tr("What is lost cannot be brought back"), tr("Delete"), Act::Clean);
                l.button(tr("Leave everything as it is"), "", tr("Cancel"), Act::CleanNot);
            } else {
                let n = ready.unwrap_or(0);
                let title = format!("{} {}", tr("Can be freed:"), bytes(n));
                let sub = s.gone.as_ref().map(|g| format!("{} {}", tr("Freed:"), bytes(g.sizes.iter().sum()))).unwrap_or_default();
                if n > 0 {
                    l.button(&title, &sub, tr("Clean"), Act::Clean);
                } else {
                    l.row(&title, &sub, 0.0);
                }
            }
            if let Some(f) = s.found.as_ref().filter(|f| !f.open.is_empty() && (on.browsers || on.cookies)) {
                l.note(&format!("{} {}. {}", tr("Open now:"), f.open.join(", "), tr("Close a browser to have it cleaned, or it is skipped.")));
            }
            let size = |x: Litter, about: &str| match &s.found {
                Some(f) => format!("{} · {about}", bytes(f.size(x))),
                None => about.to_string(),
            };
            l.section(g::CHECK, tr("Without loss"));
            l.toggle(tr("Browser cache"), &size(Litter::Browsers, tr("Copies of pages and pictures; sites load them again")), flip!(cleaning.browsers));
            l.toggle(tr("Temporary files"), &size(Litter::Temp, tr("Only those older than a week")), flip!(cleaning.temp));
            l.toggle(tr("Shader cache"), &size(Litter::Shaders, tr("The first start of a game takes longer")), flip!(cleaning.shaders));
            l.toggle(tr("Crash reports"), &size(Litter::Crashes, tr("What programs wrote down as they crashed")), flip!(cleaning.crashes));
            l.section(g::SHIELD, tr("With a loss"));
            l.toggle(tr("Cookies"), &size(Litter::Cookies, tr("You will have to sign in to websites again")), flip!(cleaning.cookies));
            l.toggle(tr("Recycle Bin"), &size(Litter::Bin, tr("Deleted files cannot be restored after that")), flip!(cleaning.bin));
            l.note(tr("Saved passwords, history and bookmarks are never touched."));
        }
        Page::Privacy => {
            l.section(g::LOCK, tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), flip!(feeds.clipboard));
            l.toggle(tr("Do not save login codes"), tr("They stay in the list only until the program is closed"), flip!(feeds.forget_codes));
            l.section(g::GLOBE, tr("What goes online"));
            l.note(tr("The author of this modification has no servers and receives nothing. A request goes straight to the service, and only while its function is switched on."));
            for (what, goes) in [
                (tr("New versions"), tr("GitHub sees your address and the name of the program")),
                (tr("Weather"), tr("Open-Meteo: the town you look for, then its coordinates")),
                (tr("Air quality"), tr("IQAir: your key and the coordinates of the town")),
                (tr("Maps"), tr("Windy, IQAir, Yandex or Google: the coordinates of the town and what you look for there")),
                (tr("Search by picture"), tr("Yandex or Google: the part of the screenshot you chose, when you press the button")),
                ("GitHub", tr("The user name you entered")),
                (tr("Calendars"), tr("Only the addresses you added")),
                (tr("AI limits"), tr("Only the addresses you added")),
                (tr("Search"), tr("The engine you chose, in your browser")),
            ] {
                l.row(what, goes, 0.0);
            }
            l.button(tr("Privacy policy"), tr("The whole text, in the browser"), tr("Read"), Act::Policy);
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(g::LOGO, crate::logo::NAME);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own().name());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Glide Island {} is here").replace("{}", &r.version.name()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() && u.release.is_none() => {
                    l.button(&title, &format!("{} · {}", tr("No releases on GitHub yet"), last()), tr("Look again"), Act::LookForUpdate)
                }
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Update automatically"), tr("A new version from GitHub is installed while you are away"), flip!(general.auto_update));
            l.toggle(tr("Tell me about updates"), tr("A notification at most once in 3 days"), flip!(general.updates));
            if u.newer().is_none() {
                let made = tr("Based on Smooth {}, round of changes {}").replacen("{}", smooth_core::release::BASE, 1).replacen("{}", &Version::own().1.to_string(), 1);
                l.button(tr("Changes in this version"), &made, tr("See what is new"), Act::Open(What::Update));
            }
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
            l.section(g::PERSON, tr("Authors"));
            l.button("Kraucifer", tr("Author of this modification"), "GitHub", Act::Url("https://github.com/Kraucifer".into()));
            l.button("fursonek", tr("Author of Smooth, the program this one is made from"), "GitHub", Act::Url("https://github.com/fursonek/smooth".into()));
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

/// The picture beside the name in Start: what it is now, a file of one's own, and the way back.
fn me(l: &mut List) {
    let st = l.ui.st;
    let own = std::path::Path::new(&st.cfg.general.picture).file_name().map(|n| n.to_string_lossy().into_owned());
    let sub = match &own {
        Some(n) => n,
        None if st.account.is_empty() => tr("The first letter of your name"),
        None => tr("From your Microsoft account"),
    };
    let (title, label) = (tr("Profile picture"), tr("Choose"));
    let w = l.ui.p.measure(label, 13.0, 600) + 32.0;
    let back = if own.is_some() { 36.0 } else { 0.0 };
    let Some(mut q) = l.row(title, sub, w + back + 46.0) else { return };
    l.ui.button(q.cut_right(w).center(w, 32.0), None, label, Kind::Normal, Act::ChooseMe).detail = title.into();
    if own.is_some() {
        q.cut_right(6.0);
        let name = tr("Back to the Microsoft picture");
        let s = l.ui.icon_button(q.cut_right(30.0).center(28.0, 28.0), g::UNDO, name, Act::Set(Rc::new(|c| c.general.picture.clear())));
        (s.tip, s.detail) = (Some(name.into()), title.into());
    }
    q.cut_right(10.0);
    l.ui.me(q.cut_right(36.0).center(36.0, 36.0));
}

/// What the island of games wears: a gamepad, Steam, or a picture from the disk.
fn games_icon(l: &mut List) {
    const KEY: &str = super::bar::GAMES;
    let st = l.ui.st;
    let own = st.cfg.bar.icons.contains_key(KEY);
    let steam = st.cfg.library.steam_icon;
    let to = |steam: bool| {
        Act::Set(Rc::new(move |c: &mut Config| {
            c.library.steam_icon = steam;
            c.bar.icons.remove(KEY);
        }))
    };
    let mut v = vec![(tr("Gamepad").to_string(), !own && !steam, to(false))];
    if st.steam.is_some() {
        v.push(("Steam".into(), !own && steam, to(true)));
    }
    v.push((tr("Own…").into(), own, Act::ChooseIcon(KEY.into())));
    let title = tr("Icon of the games island");
    let w = (v.iter().map(|i| l.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0) * v.len() as f32;
    let Some(q) = l.row(title, tr("A picture, an icon or a program of your own"), w) else { return };
    let from = l.ui.out.spots.len();
    l.ui.segments(rect(q.right() - w, q.cy() - 17.0, w, 34.0), &v);
    l.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
}

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

/// The colour the windows are painted, as Windows can paint its taskbar and Start, and how much of it.
fn paint(l: &mut List) {
    let st = l.ui.st;
    let look = &st.cfg.look;
    let cur = look.paint.clone();
    if let Some(q) = l.row(tr("Window colour"), tr("Like the taskbar in Windows"), 321.0) {
        let c = l.ui.c;
        let choices = ["", "accent", "windows", "#3b82f6", "#8b5cf6", "#ec4899", "#ef4444", "#f97316", "#22c55e", "#6b7280"];
        let mut x = q.right();
        for hex in choices.iter().rev() {
            let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
            x -= 31.0;
            let col = match *hex {
                "" => None,
                "windows" => Some(st.look.accent.map_or(st.pal.accent, smooth_core::color::rgb)),
                "accent" => Some(st.pal.accent),
                _ => smooth_core::color::Color::parse(hex),
            };
            match col {
                Some(col) => l.ui.p.circle(r.cx(), r.cy(), 10.0, col),
                // Not painted: an empty ring, struck through.
                None => {
                    l.ui.p.ring(r.cx(), r.cy(), 9.3, 1.4, 1.0, c.dim, c.dim);
                    l.ui.p.line((r.cx() - 6.2, r.cy() + 6.2), (r.cx() + 6.2, r.cy() - 6.2), 1.4, c.dim);
                }
            }
            let letter = match *hex {
                "accent" => "A",
                "windows" => "W",
                _ => "",
            };
            if let Some(col) = col.filter(|_| !letter.is_empty()) {
                let ink = if col.contrast(smooth_core::color::rgb(0x101014)) >= col.contrast(smooth_core::color::Color::WHITE) {
                    smooth_core::color::rgb(0x101014)
                } else {
                    smooth_core::color::Color::WHITE
                };
                l.ui.center(letter, r, 11.0, 600, ink);
            }
            if *hex == cur {
                l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
            }
            let v = hex.to_string();
            let name = match *hex {
                "" => tr("Not painted"),
                "accent" => tr("Accent"),
                "windows" => tr("As in Windows"),
                _ => hex,
            };
            l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.paint = v.clone()))).role = Role::Radio(*hex == cur);
        }
    }
    if cur.is_empty() {
        return;
    }
    if let Some(q) = l.row(tr("Fill"), tr("How much of the colour goes into the glass"), 284.0) {
        let c = l.ui.c;
        let value = rect(q.right() - 48.0, q.cy() - 10.0, 48.0, 20.0);
        let r = rect(q.right() - 284.0, q.cy() - 15.0, 228.0, 30.0);
        l.ui.slider(r, look.paint_amount, None, tr("Fill"), Slide::Paint);
        l.ui.right(&format!("{}%", (look.paint_amount * 100.0).round() as u32), value, 12.5, 400, c.text);
    }
    l.toggle(tr("Islands too"), tr("The islands on the bar, not only the panels"), flip!(look.paint_islands));
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

fn shadow_name(p: Shadow) -> &'static str {
    match p {
        Shadow::None => tr("No shadow"),
        Shadow::Soft => tr("Soft shadow"),
        Shadow::Floating => tr("Floating"),
        Shadow::Deep => tr("Deep"),
        Shadow::Crisp => tr("Crisp"),
    }
}

/// What a roundness is called, and how round a panel is with it.
pub fn roundness_name(r: Roundness) -> (&'static str, &'static str) {
    match r {
        Roundness::Sharp => (tr("Strict"), "12 px"),
        Roundness::Neat => (tr("Neat"), "16 px"),
        Roundness::Soft => (tr("Soft corners"), "24 px"),
        Roundness::Round => (tr("Round"), "32 px"),
        Roundness::Capsule => (tr("Capsules"), "\u{221e}"),
    }
}

/// The roundnesses to choose from, each as a small panel with two rows, over an island, on the same bright picture.
/// The corners are worked out as the real ones are, at half the size. Under them a slider for any radius between.
/// The user's own look and the ready ones, each as a small panel over an island made that way.
fn ready(l: &mut List) {
    const TILE: f32 = 128.0;
    const GAP: f32 = 8.0;
    const LABEL: f32 = 40.0;
    let title = tr("Ready looks");
    l.met(title, tr("Glass, shadow, corners and motion at once"));
    let card = l.a.cut_top(TILE + 28.0 + 8.0).inset(0.0, 4.0);
    if l.dry {
        return;
    }
    let ui = &mut *l.ui;
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(card, ROW_RADIUS, c.card);
    let q = card.inset(row_pad(), 14.0);
    let (bg, frost) = (st.icon(crate::icons::BACKDROP), st.icon(crate::icons::BACKDROP_FROST));
    let (now, pr) = (&st.cfg.look, &st.cfg.profiles);
    let all = [None, Some(Ready::Calm), Some(Ready::Lively), Some(Ready::Light)];
    let w = (q.w - GAP * 3.0) / 4.0;
    for (i, x) in all.into_iter().enumerate() {
        let r = rect(q.x + i as f32 * (w + GAP), q.y, w, TILE);
        let on = Ready::active(&st.cfg, x);
        if on {
            ui.p.fill(r.inset(-4.0, -4.0), 13.0, c.accent.alpha(0.3));
        }
        let look = match x {
            Some(x) => x.over(now),
            None if pr.ready.is_none() => now.clone(),
            None => pr.mine.clone().unwrap_or_else(|| now.clone()),
        };
        let pic = rect(r.x, r.y, r.w, r.h - LABEL);
        match &bg {
            Some(b) => ui.p.image(b, pic, 10.0, 1.0),
            None => ui.p.fill(pic, 10.0, c.track),
        }
        let k = look.round();
        smooth_compose::painter::with_round(1.0, || {
            ui.p.clip(pic);
            let panel = rect(pic.x + 12.0, pic.y + 11.0, pic.w - 24.0, 42.0);
            let island = rect((pic.cx() - 28.0).round(), pic.bottom() - 21.0, 56.0, 13.0);
            for (m, what) in [(panel, What::Home), (island, What::Island(Island::Apps))] {
                let q = super::radius_at(k, &what, m.h * 2.0) / 2.0;
                let [cast, _] = look.shadow.shape();
                for i in 0..if cast.3 > 0.0 { 6 } else { 0 } {
                    let d = (i as f32 + 0.5) * cast.1 * 0.03;
                    ui.p.fill(rect(m.x - d, m.y - d + cast.0 * 0.25, m.w + 2.0 * d, m.h + 2.0 * d), q + d, smooth_core::color::Color::BLACK.alpha(cast.3 * 0.08));
                }
                if let Some(f) = frost.as_ref().filter(|_| look.glass != Glass::Solid) {
                    ui.p.image_part(f, pic, m, q, 1.0);
                }
                let g = st.glass_pal(&what);
                ui.p.fill_gradient(m, q, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
                // Plain glass is flat; the brighter the liquid one, the more its edge shines.
                let shine = look.liquid.light;
                ui.p.stroke(m.inset(0.5, 0.5), (q - 0.5).max(0.0), 1.0, c.text.alpha(0.1 + 0.45 * shine));
            }
            for (n, part) in [(0.0, 0.7), (1.0, 0.45)] {
                let row = rect(panel.x + 12.0, panel.y + 13.0 + n * 10.0, ((panel.w - 24.0) * part).round(), 5.0);
                ui.p.fill(row, 2.5, c.text.alpha(0.5 - 0.2 * n));
            }
            ui.p.unclip();
        });
        let (name, sub) = ready_name(x);
        let line = |ui: &Ui, s: &str, y: f32, size: f32, weight: u16, col| ui.center(s, rect(r.x + 2.0, pic.bottom() + y, r.w - 4.0, 18.0), ui.fitted(s, r.w - 4.0, size, weight, 0.85), weight, col);
        line(ui, name, 5.0, 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        line(ui, sub, 21.0, 10.5, 400, c.faint);
        let s = ui.spot(r, name, 10.0, Act::Set(Rc::new(move |c: &mut Config| Ready::wear(c, x))));
        (s.role, s.detail) = (Role::Radio(on), title.into());
    }
}
pub fn ready_name(x: Option<Ready>) -> (&'static str, &'static str) {
    match x {
        None => (tr("Mine"), tr("As set by hand")),
        Some(Ready::Calm) => (tr("Calm"), tr("Soft glass")),
        Some(Ready::Lively) => (tr("Living"), tr("Bright glass, springs")),
        Some(Ready::Light) => (tr("Lightweight"), tr("Less load")),
    }
}

/// The corners of everything, each as a small panel over an island.
fn roundness(l: &mut List) {
    const TILE: f32 = 122.0;
    const GAP: f32 = 8.0;
    const LABEL: f32 = 38.0;
    const HEAD: f32 = 60.0;
    const SLIDE: f32 = 44.0;
    l.met(tr("Roundness"), tr("Corners of panels, islands, buttons and cards"));
    let card = l.a.cut_top(HEAD + TILE + 14.0 + 8.0 + SLIDE).inset(0.0, 4.0);
    if l.dry {
        return;
    }
    let ui = &mut *l.ui;
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(card, ROW_RADIUS, c.card);
    let q = card.inset(row_pad(), 0.0);
    let title = tr("Roundness");
    ui.text(title, rect(q.x, q.y + 9.0, q.w, 20.0), 13.5, 400, c.text);
    ui.text(tr("Corners of panels, islands, buttons and cards"), rect(q.x, q.y + 29.0, q.w, 18.0), 12.0, 400, c.faint);
    let (bg, frost) = (st.icon(crate::icons::BACKDROP), st.icon(crate::icons::BACKDROP_FROST));
    let n = Roundness::ALL.len() as f32;
    let w = (q.w - GAP * (n - 1.0)) / n;
    for (i, p) in Roundness::ALL.into_iter().enumerate() {
        let r = rect(q.x + i as f32 * (w + GAP), card.y + HEAD, w, TILE);
        // A radius set by hand lights the ready one it equals, if any.
        let on = match st.cfg.look.radius {
            Some(px) => p.panel() == Some(px),
            None => st.cfg.look.roundness == p,
        };
        if on {
            ui.p.fill(r.inset(-4.0, -4.0), 13.0, c.accent.alpha(0.3));
        }
        let pic = rect(r.x, r.y, r.w, r.h - LABEL);
        match &bg {
            Some(b) => ui.p.image(b, pic, 10.0, 1.0),
            None => ui.p.fill(pic, 10.0, c.track),
        }
        let k = p.factor();
        // Worked out as the real ones at twice the size, then halved.
        let inner_corner = |drawn: f32, w: f32, h: f32| smooth_compose::painter::corner_at(k, drawn * 2.0, w * 2.0, h * 2.0) / 2.0;
        smooth_compose::painter::with_round(1.0, || {
            ui.p.clip(pic);
            let panel = rect(pic.x + 10.0, pic.y + 9.0, pic.w - 20.0, 44.0);
            let pr = super::radius_at(k, &What::Home, panel.h * 2.0) / 2.0;
            if let Some(f) = &frost {
                ui.p.image_part(f, pic, panel, pr, 1.0);
            }
            let g = st.glass_pal(&What::Home);
            ui.p.fill_gradient(panel, pr, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
            ui.p.stroke(panel.inset(0.5, 0.5), (pr - 0.5).max(0.0), 1.0, c.rim);
            for (n, part) in [(0.0, 1.0), (1.0, 0.62)] {
                let row = rect(panel.x + 6.0, panel.y + 6.0 + n * 17.0, ((panel.w - 12.0) * part).round(), 13.0);
                ui.p.fill(row, inner_corner(7.0, row.w, row.h), c.text.alpha(0.13));
            }
            // A button at the end of the second row.
            let button = rect(panel.right() - 6.0 - 16.0, panel.y + 6.0 + 17.0 + 2.0, 16.0, 9.0);
            ui.p.fill(button, inner_corner(4.0, button.w, button.h), c.accent);
            let island = rect((pic.cx() - 26.0).round(), pic.bottom() - 19.0, 52.0, 13.0);
            let ir = super::radius_at(k, &What::Island(Island::Apps), island.h * 2.0) / 2.0;
            if let Some(f) = &frost {
                ui.p.image_part(f, pic, island, ir, 1.0);
            }
            let g = st.glass_pal(&What::Island(Island::Apps));
            ui.p.fill_gradient(island, ir, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
            ui.p.stroke(island.inset(0.5, 0.5), (ir - 0.5).max(0.0), 1.0, c.rim);
            ui.p.unclip();
        });
        let (name, size) = roundness_name(p);
        ui.center(name, rect(r.x + 2.0, pic.bottom() + 5.0, r.w - 4.0, 18.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.center(size, rect(r.x + 2.0, pic.bottom() + 22.0, r.w - 4.0, 14.0), 10.5, 400, c.faint);
        let s = ui.spot(r, name, 10.0, Act::Set(Rc::new(move |c: &mut Config| (c.look.roundness, c.look.radius) = (p, None))));
        s.role = Role::Radio(on);
        s.detail = title.into();
    }
    // Any radius from 4 to 36, in steps of 2 pixels; capsules sit at its far end. Over 32 only panels grow rounder:
    // what is inside them stops at `painter::MOST`.
    let mut row = rect(q.x, card.y + HEAD + TILE + 8.0, q.w, 36.0);
    let px = st.cfg.look.panel_radius();
    let name = tr("Radius");
    ui.text(name, row.cut_left(ui.p.measure(name, 13.5, 400).ceil() + 16.0), 13.5, 400, c.text);
    let value = row.cut_right(52.0);
    row.cut_right(8.0);
    let v = px.map_or(1.0, Look::radius_share);
    ui.slider(row.center(row.w, 28.0), v, None, name, Slide::Radius);
    let shown = px.map_or("\u{221e}".to_string(), |r| format!("{} px", r as u32));
    ui.right(&shown, value, 12.5, 400, c.text);
}

/// What a way of answering the pointer is called, and where it comes from.
fn hover_name(h: Hover) -> (&'static str, &'static str) {
    match h {
        Hover::Magnify => (tr("Magnify"), "macOS Dock"),
        Hover::Lift => (tr("Lift"), "Material Design"),
        Hover::Sway => (tr("Sway"), tr("iOS, arranging icons")),
        Hover::Jelly => (tr("Jelly"), "animate.css"),
        Hover::Glow => (tr("Light only"), "Windows 11"),
    }
}

/// The ways icons answer the pointer, each drawn as a moment of it: a small bar with the first apps on the same
/// bright picture, the pointer on the one in the middle. Choosing one shows it on the real bar too.
fn hovers(l: &mut List) {
    const COLS: usize = 3;
    const TILE: f32 = 124.0;
    const GAP: f32 = 10.0;
    const LABEL: f32 = 38.0;
    const HEAD: f32 = 60.0;
    const SLOT: f32 = 28.0;
    const ICON: f32 = 17.0;
    let rows = Hover::ALL.len().div_ceil(COLS) as f32;
    l.met(tr("Icons under the pointer"), "");
    let card = l.a.cut_top(HEAD + rows * TILE + (rows - 1.0) * GAP + 14.0 + 8.0).inset(0.0, 4.0);
    if l.dry {
        return;
    }
    let ui = &mut *l.ui;
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(card, ROW_RADIUS, c.card);
    let q = card.inset(row_pad(), 0.0);
    let title = tr("Icons under the pointer");
    ui.text(title, rect(q.x, q.y + 9.0, q.w, 20.0), 13.5, 400, c.text);
    ui.text(tr("Apps on the bar. The chosen one shows itself there at once."), rect(q.x, q.y + 29.0, q.w, 18.0), 12.0, 400, c.faint);
    let (bg, frost) = (st.icon(crate::icons::BACKDROP), st.icon(crate::icons::BACKDROP_FROST));
    // The first apps of the bar; plain squares while their icons are not there.
    let pics: Vec<_> = st.tasks.iter().take(5).map(|t| st.icon(st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id))).collect();
    let squares = [0x5b8def, 0xf2994a, 0x27ae60, 0xeb5757, 0x9b51e0].map(smooth_core::color::rgb);
    let ratio = SLOT / super::bar::slot();
    let w = (q.w - GAP * (COLS - 1) as f32) / COLS as f32;
    for (n, h) in Hover::ALL.into_iter().enumerate() {
        let (col, row) = ((n % COLS) as f32, (n / COLS) as f32);
        // A last row that is not full stands in the middle.
        let short = (COLS - (Hover::ALL.len() - (n / COLS) * COLS).min(COLS)) as f32;
        let r = rect(q.x + (col + short / 2.0) * (w + GAP), card.y + HEAD + row * (TILE + GAP), w, TILE);
        let on = st.cfg.look.hover == h;
        if on {
            ui.p.fill(r.inset(-4.0, -4.0), 13.0, c.accent.alpha(0.3));
        }
        let pic = rect(r.x, r.y, r.w, r.h - LABEL);
        match &bg {
            Some(b) => ui.p.image(b, pic, 10.0, 1.0),
            None => ui.p.fill(pic, 10.0, c.track),
        }
        ui.p.clip(pic);
        // A little bar of glass along the bottom of the picture.
        let (bw, bh) = (SLOT * 5.0 + 16.0, 29.0);
        let bar = rect((pic.cx() - bw / 2.0).round(), (pic.bottom() - bh - 8.0).round(), bw, bh);
        if let Some(f) = &frost {
            ui.p.image_part(f, pic, bar, bh / 2.0, 1.0);
        }
        let g = st.glass_pal(&What::Island(Island::Apps));
        ui.p.fill_gradient(bar, bh / 2.0, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
        ui.p.stroke(bar.inset(0.5, 0.5), bh / 2.0 - 0.5, 1.0, c.rim);
        let x_of = |i: usize| bar.x + 8.0 + SLOT * (i as f32 + 0.5);
        let ground = bar.cy() + ICON / 2.0;
        // The light under the pointer.
        let glow = if h == Hover::Glow { c.glow.alpha((c.glow.a * 2.4).min(0.6)) } else { c.glow };
        ui.p.fill(rect(x_of(2) - SLOT / 2.0 + 1.0, bar.y + 2.0, SLOT - 2.0, bh - 4.0), 8.0, glow);
        let lens = crate::surface::lens_units(h);
        for (i, square) in squares.into_iter().enumerate() {
            let x = x_of(i);
            let d = (i as f32 - 2.0) * SLOT;
            // How it stands: moved, grown, turned, squashed.
            let (mut dx, mut dy, mut grow, mut deg, mut squash) = (0.0, 0.0, 1.0, 0.0, (1.0, 1.0));
            if let Some(s) = lens {
                let (g, mx, my) = s.at(d / ratio);
                (grow, dx, dy) = (g, mx * ratio, my * ratio);
            } else if i == 2 {
                match h {
                    Hover::Lift => dy = -6.0,
                    Hover::Sway => deg = -14.0,
                    Hover::Jelly => squash = (1.28, 0.76),
                    _ => {}
                }
            }
            if h == Hover::Sway && i == 2 {
                let mark = c.text.alpha(0.5);
                ui.p.arc(x, ground, ICON + 4.0, 1.4, 0.89, 0.96, mark);
                ui.p.arc(x, ground, ICON + 4.0, 1.4, 0.04, 0.11, mark);
            }
            let base = rect(x + dx - ICON / 2.0, ground + dy - ICON, ICON, ICON);
            let pic = pics.get(i).cloned().flatten();
            ui.p.turned((x + dx, ground + dy), deg, (grow * squash.0, grow * squash.1), |p| match &pic {
                Some(b) => p.image_fit(b, base, 1.0),
                None => p.fill_gradient(base, 4.0, &[(0.0, square), (1.0, square.alpha(0.78))], false),
            });
        }
        // The pointer, its tip on the lower corner of the middle icon, so that the icon still shows.
        let (px, py) = (x_of(2) + ICON * 0.3, ground - 2.0);
        let arrow = [(0.0, 0.0), (0.0, 13.0), (3.2, 10.0), (5.6, 15.2), (7.6, 14.3), (5.3, 9.3), (9.6, 9.3)].map(|(x, y)| (px + x * 0.85, py + y * 0.85));
        ui.p.shape(&arrow, smooth_core::color::Color::WHITE, Some((1.0, smooth_core::color::Color::BLACK.alpha(0.75))));
        ui.p.unclip();
        let (name, from) = hover_name(h);
        ui.center(name, rect(r.x + 2.0, pic.bottom() + 5.0, r.w - 4.0, 18.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.center(from, rect(r.x + 2.0, pic.bottom() + 22.0, r.w - 4.0, 14.0), 10.5, 400, c.faint);
        let s = ui.spot(r, name, 10.0, Act::Set(Rc::new(move |c: &mut Config| c.look.hover = h)));
        s.role = Role::Radio(on);
        s.detail = title.into();
    }
}

/// The signs for the Start button, each in the colours that are chosen.
fn start_signs(l: &mut List) {
    const TILE: f32 = 92.0;
    const LABEL: f32 = 26.0;
    let gap = super::room(8.0);
    let title = tr("Icon");
    l.met(title, "");
    let block = l.a.cut_top(TILE + gap);
    if l.dry {
        return;
    }
    let ui = &mut *l.ui;
    let (st, c) = (ui.st, ui.c);
    let n = StartSign::ALL.len() as f32;
    let w = (block.w - gap * (n - 1.0)) / n;
    for (i, sign) in StartSign::ALL.into_iter().enumerate() {
        let r = rect(block.x + i as f32 * (w + gap), block.y + gap / 2.0, w, TILE);
        let on = st.cfg.bar.start_sign == sign;
        ui.p.fill(r, ROW_RADIUS, if on { c.accent.alpha(0.3) } else { c.card });
        let pic = rect(r.x, r.y + 8.0, r.w, r.h - 8.0 - LABEL);
        crate::sign::show(st, sign, ui.p, pic.center(46.0, 46.0), false);
        let label = match sign {
            StartSign::Peak => tr("Peak"),
            StartSign::Strait => tr("Strait"),
            StartSign::Surf => tr("Surf"),
        };
        ui.center(label, rect(r.x + 4.0, pic.bottom(), r.w - 8.0, LABEL - 6.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let s = ui.spot(r, label, ROW_RADIUS, Act::Set(Rc::new(move |c: &mut Config| c.bar.start_sign = sign)));
        s.role = Role::Radio(on);
        s.detail = title.into();
    }
}

/// The shapes the sign can take while Start is open, each as it would look.
fn sign_forms(l: &mut List) {
    const TILE: f32 = 92.0;
    const LABEL: f32 = 28.0;
    let gap = super::room(8.0);
    let title = tr("When Start opens");
    l.met(title, tr("What the icon turns into"));
    let head = l.a.cut_top(super::room(24.0));
    let block = l.a.cut_top(TILE + gap);
    let b = &l.ui.st.cfg.bar;
    let (sign, look) = (b.start_sign, &b.start_look);
    let names: &[&'static str] = match sign {
        StartSign::Peak => &[tr("Current"), tr("Diamonds"), tr("Cube"), tr("Rows")],
        StartSign::Strait => &[tr("Current"), tr("Isle"), tr("Harbour"), tr("River")],
        _ => &[tr("Current"), tr("Shell"), tr("Waves"), tr("Drops")],
    };
    if !l.dry {
        let ui = &mut *l.ui;
        let (st, c) = (ui.st, ui.c);
        ui.text(title, head.inset(4.0, 0.0), 12.5, 600, c.dim);
        let now = match sign {
            StartSign::Peak => look.peak,
            StartSign::Strait => look.strait,
            _ => look.surf,
        };
        let w = (block.w - gap * (names.len() as f32 - 1.0)) / names.len() as f32;
        for (i, label) in names.iter().enumerate() {
            let n = i as u8;
            let r = rect(block.x + i as f32 * (w + gap), block.y + gap / 2.0, w, TILE);
            let on = now == n;
            ui.p.fill(r, ROW_RADIUS, if on { c.accent.alpha(0.3) } else { c.card });
            let pic = rect(r.x, r.y + 8.0, r.w, r.h - 8.0 - LABEL).center(42.0, 42.0);
            let put = move |l: &mut SignLook| match sign {
                StartSign::Peak => l.peak = n,
                StartSign::Strait => l.strait = n,
                _ => l.surf = n,
            };
            let mut then = look.clone();
            put(&mut then);
            crate::sign::draw(ui.p, &crate::sign::Paints::with(&then, st.pal.accent, st.pal.dark), &crate::sign::still(sign, &then, true), pic, false);
            let q = rect(r.x + 4.0, r.bottom() - LABEL, r.w - 8.0, LABEL - 6.0);
            let size = ui.fitted(label, q.w, 12.5, if on { 600 } else { 400 }, 0.84);
            ui.center(label, q, size, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            let s = ui.spot(r, label, ROW_RADIUS, Act::Set(Rc::new(move |c: &mut Config| put(&mut c.bar.start_look))));
            s.role = Role::Radio(on);
            s.detail = title.into();
        }
    }
    if sign == StartSign::Strait && look.strait == 0 {
        let way = |label: &'static str, n: u8| -> Pick { (label, look.flow == n, Rc::new(move |c: &mut Config| c.bar.start_look.flow = n)) };
        l.pick(tr("How the current gathers"), "", &[way(tr("Evenly"), 0), way(tr("Funnel"), 1), way(tr("Depth"), 2), way(tr("Drops"), 3)]);
    }
}

/// Material, colour, ground and light of a sign that flows.
fn sign_look(l: &mut List) {
    let look = &l.ui.st.cfg.bar.start_look;
    macro_rules! of {
        ($field:ident; $($label:expr => $val:expr),+ $(,)?) => {
            &[$(($label, look.$field == $val, Rc::new(|c: &mut Config| c.bar.start_look.$field = $val) as Change)),+]
        };
    }
    l.pick(tr("Material"), "", of!(material; tr("Glass") => Material::Glass, tr("Gradient") => Material::Gradient, tr("Plain colour") => Material::Flat));
    l.toggle(tr("Use the accent colour"), tr("The icon changes with the theme"), flip!(bar.start_look.follow));
    if !look.follow {
        sign_colours(l);
    }
    let range = |v: f32, a: f32, b: f32| (v - a) / (b - a);
    let percent = |v: f32| format!("{}%", (v * 100.0).round() as u32);
    if look.material == Material::Glass {
        measure(l, tr("Transparency"), range(look.clear, 0.0, SignLook::CLEAR_MAX), &percent(look.clear), Slide::Sign(0));
        l.toggle(tr("Highlight"), "", flip!(bar.start_look.shine));
    }
    l.pick(tr("Background of the icon"), "", of!(ground; tr("No background") => Ground::None, tr("Glass") => Ground::Glass, tr("Colour") => Ground::Colour));
    if look.ground != Ground::None {
        l.pick(tr("Shape of the background"), "", of!(round; tr("Rounded square") => false, tr("Circle") => true));
    }
    l.toggle(tr("Glow"), tr("Soft light around the icon"), flip!(bar.start_look.glow));
    if look.glow {
        l.pick(tr("When it glows"), "", of!(always; tr("Always") => true, tr("Under the pointer") => false));
        measure(l, tr("Strength of the glow"), range(look.power, SignLook::POWER_MIN, 1.0), &percent(look.power), Slide::Sign(1));
    }
    l.toggle(tr("Shadow of the icon"), "", flip!(bar.start_look.shadow));
    let size = if look.size > 0.0 { look.size } else { l.ui.st.cfg.bar.icon_size };
    measure(l, tr("Size of the icon"), range(size, SignLook::SIZE_MIN, SignLook::SIZE_MAX), &format!("{} px", size as u32), Slide::Sign(2));
    l.toggle(tr("Movement of the icon"), tr("Under the pointer and when Start opens"), flip!(bar.start_look.moves));
    if *look != (SignLook { peak: look.peak, strait: look.strait, surf: look.surf, flow: look.flow, ..Default::default() }) {
        let reset = |c: &mut Config| {
            let l = &c.bar.start_look;
            c.bar.start_look = SignLook { peak: l.peak, strait: l.strait, surf: l.surf, flow: l.flow, ..Default::default() };
        };
        l.button(tr("Look of the icon"), "", tr("As it was"), Act::Set(Rc::new(reset)));
    }
}
/// A row with a slider and what it is set to.
fn measure(l: &mut List, title: &'static str, v: f32, said: &str, slide: Slide) {
    if let Some(q) = l.row(title, "", 250.0) {
        l.ui.slider(rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0), v, None, title, slide);
        let color = l.ui.c.text;
        l.ui.right(said, rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
    }
}
/// The colours for it: those of several shades first, then the accents.
fn sign_colours(l: &mut List) {
    let title = tr("Colour of the icon");
    let names: Vec<&str> = smooth_core::sign::NAMED.iter().map(|n| n.0).chain(smooth_core::sign::ACCENTS).collect();
    let Some(q) = l.row(title, "", 31.0 * names.len() as f32) else { return };
    let c = l.ui.c;
    let cur = l.ui.st.cfg.bar.start_look.color.clone();
    let mut x = q.right() - 31.0 * names.len() as f32 + 3.0;
    for name in names {
        let Some(t) = smooth_core::sign::tones(name) else { continue };
        let r = rect(x, q.cy() - 13.0, 26.0, 26.0);
        x += 31.0;
        let [a, b, d] = if name.starts_with('#') { [t.dark[1]; 3] } else { t.dark };
        smooth_compose::painter::with_round(1.0, || l.ui.p.fill_gradient(r.inset(3.0, 3.0), 10.0, &[(0.0, a), (0.5, b), (1.0, d)], false));
        if name == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let label = match name {
            "white" => tr("White"),
            "violet" => tr("Violet"),
            "dusk" => tr("Dusk"),
            "ocean" => tr("Ocean"),
            "sunset" => tr("Sunset"),
            "mint" => tr("Mint"),
            _ => name,
        };
        let s = l.ui.spot(r, label, 13.0, Act::Set(Rc::new(move |c: &mut Config| c.bar.start_look.color = name.into())));
        s.role = Role::Radio(name == cur);
        s.detail = title.into();
    }
}

/// The shadows to choose from, each under a small panel on the same bright picture, so that they can be compared.
fn shadows(l: &mut List) {
    const COLS: usize = 3;
    const TILE: f32 = 136.0;
    const LABEL: f32 = 28.0;
    let gap = super::room(8.0);
    let rows = Shadow::ALL.len().div_ceil(COLS) as f32;
    l.met(tr("Shadow"), "");
    let block = l.a.cut_top(rows * TILE + (rows - 1.0) * gap + gap);
    if l.dry {
        return;
    }
    let ui = &mut *l.ui;
    let (st, c) = (ui.st, ui.c);
    let (bg, frost) = (st.icon(crate::icons::BACKDROP), st.icon(crate::icons::BACKDROP_FROST));
    let w = (block.w - gap * (COLS - 1) as f32) / COLS as f32;
    for (n, p) in Shadow::ALL.into_iter().enumerate() {
        let (col, row) = ((n % COLS) as f32, (n / COLS) as f32);
        let r = rect(block.x + col * (w + gap), block.y + gap / 2.0 + row * (TILE + gap), w, TILE);
        let on = st.cfg.look.shadow == p;
        ui.p.fill(r, ROW_RADIUS, if on { c.accent.alpha(0.3) } else { c.card });
        let pic = rect(r.x + 8.0, r.y + 8.0, r.w - 16.0, r.h - 16.0 - LABEL + 8.0);
        match &bg {
            Some(b) => ui.p.image(b, pic, 10.0, 1.0),
            None => ui.p.fill(pic, 10.0, c.track),
        }
        // A small panel a little above the middle, so that a shadow falling down has room.
        let (fw, fh) = ((pic.w * 0.52).round(), (pic.h * 0.46).round());
        let frame = rect((pic.cx() - fw / 2.0).round(), (pic.cy() - fh / 2.0 - 4.0).round(), fw, fh);
        let round = smooth_compose::painter::corner(12.0, fw, fh);
        ui.p.clip(pic);
        if p != Shadow::None {
            if let Some(s) = st.icon(&crate::icons::shadow_key(p, fw, fh, round, c.dark)) {
                let reach = crate::icons::shadow_reach(p);
                ui.p.image_stretch(&s, rect(frame.x - reach, frame.y - reach, fw + 2.0 * reach, fh + 2.0 * reach), 1.0);
            }
        }
        // The glass: what is behind it frosted, tinted as the real one, and its rim.
        if let Some(f) = &frost {
            ui.p.image_part(f, pic, frame, 12.0, 1.0);
        }
        let g = st.glass_pal(&What::Home);
        ui.p.fill_gradient(frame, 12.0, &[(0.0, g.tint.0), (1.0, g.tint.1)], false);
        ui.p.stroke(frame.inset(0.5, 0.5), 11.5, 1.0, c.rim);
        let line = |ui: &mut Ui, y: f32, part: f32, a: f32| ui.p.fill(rect(frame.x + 10.0, frame.y + y, ((fw - 20.0) * part).round(), 4.0), 2.0, c.text.alpha(a));
        line(ui, 10.0, 0.7, 0.55);
        line(ui, 18.0, 0.45, 0.3);
        ui.p.unclip();
        let label = shadow_name(p);
        ui.center(label, rect(r.x + 4.0, pic.bottom() + 2.0, r.w - 8.0, r.bottom() - pic.bottom() - 4.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let s = ui.spot(r, label, ROW_RADIUS, Act::Set(Rc::new(move |c: &mut Config| c.look.shadow = p)));
        s.role = Role::Radio(on);
        s.detail = tr("Shadow").into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_goes_on_in_small_letters() {
        assert_eq!(
            ["Glass", "Стекло", "İkonlar", "GitHub", "USB", "Windows language packs", "言語", ""].map(amid),
            ["glass", "стекло", "ikonlar", "GitHub", "USB", "Windows language packs", "言語", ""]
        );
    }
    #[test]
    fn all_tiles_fit_the_window_and_scroll_only_in_a_small_one() {
        let (w, h) = (W - 48.0, H - 82.0);
        assert_eq!(tiles_grid(w), (4, 2));
        assert!(tiles_high(w, h) <= h);
        for w in [300.0, 520.0, 700.0, COLUMN] {
            let (across, rows) = tiles_grid(w);
            assert!(across * rows >= Page::TILES.len() && (across - 1) * rows < Page::TILES.len() + rows, "{w}");
            // Never so low that the icon and the words meet.
            let gaps = (rows as f32 - 1.0) * TILE_GAP + 12.0;
            assert!((tiles_high(w, 200.0) - gaps) / rows as f32 >= TILE_LEAST, "{w}");
        }
    }
    #[test]
    fn a_switch_knows_what_it_came_with() {
        let f = flip!(bar.mic);
        let mut c = Config::default();
        assert_eq!((f.get)(&c), (f.get)(fresh()));
        (f.set)(&mut c);
        assert_ne!((f.get)(&c), (f.get)(fresh()));
        // Another choice than the one it came with has a way back, and that leads there.
        c.bar.hide = Hide::Always;
        let back = unchosen(picks!(c.bar.hide, bar.hide; "a" => Hide::Never, "b" => Hide::Covered, "c" => Hide::Always)).unwrap();
        back(&mut c);
        assert_eq!(c.bar.hide, Hide::default());
        assert!(unchosen(picks!(c.bar.hide, bar.hide; "a" => Hide::Never, "b" => Hide::Covered, "c" => Hide::Always)).is_none());
    }
    #[test]
    fn every_page_can_be_reached() {
        for p in Page::ALL {
            assert!(Page::TILES.contains(&p.top()), "{p:?}");
            assert!(p.parent().is_none_or(|q| q.parent().is_none()), "{p:?}");
        }
    }
    #[test]
    fn every_island_is_in_one_group() {
        for i in Island::ALL.iter().filter(|i| !i.fixed() && i.note().is_none()) {
            let n = GROUPS.iter().filter(|g| g.contains(i)).count();
            // The games have a page, the tray a list of its own.
            assert_eq!(n, !(i.tray() || matches!(i, Island::Games | Island::Shelf)) as usize, "{i:?}");
        }
    }
}
