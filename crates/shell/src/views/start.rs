//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{folder_number, Edge, StartFolder, StartSize};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::apps::App;
use smooth_platform::files::Only;

/// Padding of the panel, with the room the user wants.
fn pad() -> f32 {
    super::air(16.0)
}
/// How the apps of Start are laid out at each size: tiles to a row, tile height, picture; list rows and pictures.
pub struct Sizes {
    pub cols: usize,
    pub tile: f32,
    pub icon: f32,
    pub list_row: f32,
    pub list_icon: f32,
    pub app_row: f32,
    pub app_icon: f32,
}
pub fn sizes(st: &State) -> Sizes {
    let mut z = match st.cfg.bar.start_size {
        StartSize::Small => Sizes { cols: 7, tile: 80.0, icon: 32.0, list_row: 44.0, list_icon: 24.0, app_row: 38.0, app_icon: 22.0 },
        StartSize::Normal => Sizes { cols: 6, tile: 92.0, icon: 40.0, list_row: 52.0, list_icon: 30.0, app_row: 44.0, app_icon: 26.0 },
        StartSize::Large => Sizes { cols: 5, tile: 108.0, icon: 52.0, list_row: 60.0, list_icon: 38.0, app_row: 52.0, app_icon: 32.0 },
    };
    // Dragged wider or narrower: as many more or fewer tiles to a row as fit.
    if st.cfg.bar.start_w > 0.0 {
        let more = ((st.cfg.bar.start_w - WIDTH) / z.tile).round() as isize;
        z.cols = (z.cols as isize + more).max(3) as usize;
    }
    z
}
/// How wide Start is unless dragged to another size.
const WIDTH: f32 = 640.0;
/// How thick the edges are that can be dragged.
const GRIP: f32 = 7.0;
/// Which edges of Start a drag moves.
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
/// The edge away from the bar.
pub const FAR: u8 = 4;
/// The edge towards the bar: only when Start is in the middle of the screen.
pub const NEAR: u8 = 8;
/// Pins as a list: two columns of rows, as in Windows.
const LIST_COLS: usize = 2;
/// All apps as a list: one column under their letters.
const LETTER: f32 = 40.0;
/// The letters to jump to.
const LETTER_COLS: usize = 7;
const LETTER_CELL: f32 = 56.0;
/// Fixed above the list: what it is and how it is shown, or the name of the open folder with the way back.
const HEADING: f32 = 46.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else what is pinned in the Start menu of Windows, or else the
/// taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None if !st.start_menu_pins.is_empty() => st.start_menu_pins.clone(),
        None => st.pins().iter().filter(|p| *p != crate::state::SETTINGS).cloned().collect(),
    }
}
/// The pins that are in no group.
pub fn loose(st: &State) -> Vec<String> {
    if st.cfg.bar.start_pins.is_some() {
        st.cfg.bar.loose_pins()
    } else {
        pinned(st)
    }
}
/// Above the apps of a group stands its name; under them there is a little room.
const PLATE_HEAD: f32 = 36.0;
const PLATE_FOOT: f32 = 6.0;
const PLATE_ROUND: f32 = 18.0;
/// The place to add a group, while they are changed.
const ADDER: f32 = 48.0;
fn plate_gap() -> f32 {
    super::room(10.0)
}
/// The colours a group can have: that of the theme, and those of the notes on the bar but for the grey one.
pub const GROUP_COLORS: u8 = 7;
pub fn group_color(c: &smooth_core::color::Palette, n: u8) -> smooth_core::color::Color {
    match n {
        0 => c.accent,
        n => super::planner::note_color((n - 1) % (GROUP_COLORS - 1)),
    }
}
/// The groups with their plates on a page `w` wide, and how high all of them are.
fn plates(st: &State, w: f32) -> (Vec<(String, bool, Rect)>, f32) {
    let all = st.cfg.bar.groups();
    let (z, gap) = (sizes(st), plate_gap());
    let counts: Vec<usize> = all.iter().map(|g| g.1.apps.len()).collect();
    let (v, h) = smooth_core::layout::bento(&counts, smooth_core::layout::Bento { cols: z.cols, tile: z.tile, head: PLATE_HEAD + PLATE_FOOT, gap });
    let half = (w - gap) / 2.0;
    let place = |p: &smooth_core::layout::Plate| rect(if p.right { half + gap } else { 0.0 }, p.y, if p.wide { w } else { half }, p.h);
    (all.into_iter().zip(&v).map(|((k, _), p)| (k, p.wide, place(p))).collect(), h)
}
/// How much of the page the groups take, with the place to add one and the room under them.
fn above(st: &State) -> f32 {
    if open_folder(st).is_some() {
        return 0.0;
    }
    let (h, adder) = (plates(st, 100.0).1, if adding(st) { ADDER } else { 0.0 });
    let rows = [h, adder].into_iter().filter(|h| *h > 0.0);
    rows.map(|h| h + plate_gap()).sum()
}
fn adding(st: &State) -> bool {
    st.start_edit && st.cfg.bar.groups().len() < smooth_core::config::Bar::GROUPS_MOST
}
/// Where the apps of a group lie on its plate: columns, and the part of the plate they have.
fn inside(st: &State, wide: bool, r: Rect) -> (usize, Rect) {
    let cols = sizes(st).cols;
    (if wide { cols } else { (cols / 2).max(1) }, rect(r.x + 6.0, r.y + PLATE_HEAD, r.w - 12.0, r.h - PLATE_HEAD - PLATE_FOOT))
}
/// What is picked up by its key: a pin, an app of a group, or a whole group.
pub fn lift(st: &State, key: &str) -> Option<StartDrag> {
    let b = &st.cfg.bar;
    let home = b.folder_of(key).filter(|k| open_folder(st).is_none() && b.is_group(k));
    let order = home.as_deref().and_then(|k| b.folder(k)).map_or_else(|| grid(st), |f| f.apps.clone());
    (b.is_group(key) || order.iter().any(|o| o == key)).then(|| StartDrag { id: key.into(), order, at: (0.0, 0.0), into: None, home, loose: None })
}
/// What is carried is over this point of the page now: over a group, or among the pins.
pub fn carry(st: &State, d: &mut StartDrag, w: f32, x: f32, y: f32) {
    d.at = (x, y);
    let top = above(st);
    let over = plates(st, w).0.into_iter().find(|p| open_folder(st).is_none() && p.2.contains(x, y));
    let to = |v: &mut Vec<String>, o: &Over, id: &str| {
        if let Some(from) = v.iter().position(|x| *x == id) {
            let to = place_to(from, o, v.len());
            smooth_core::layout::move_item(v, from, to);
        }
    };
    if st.cfg.bar.is_group(&d.id) {
        d.into = over.map(|p| p.0).filter(|k| *k != d.id);
        return;
    }
    if y < top {
        d.loose = None;
        // In its own group it changes places; another one takes it in, but no folder.
        let own = over.as_ref().filter(|p| Some(&p.0) == d.home.as_ref()).cloned();
        d.into = over.map(|p| p.0).filter(|k| Some(k) != d.home.as_ref() && folder_number(&d.id).is_none());
        if let Some((_, wide, r)) = own {
            let (cols, a) = inside(st, wide, r);
            let rows = d.order.len().div_ceil(cols).max(1);
            let o = place_in((cols, a.h / rows as f32), a.w, x - a.x, y - a.y, d.order.len());
            to(&mut d.order, &o, &d.id);
        }
        return;
    }
    let y = y - top;
    if d.home.is_some() {
        let id = d.id.clone();
        let mut v = d.loose.take().unwrap_or_else(|| loose(st).into_iter().chain([id.clone()]).collect());
        let o = grid_place(st, w, x, y, v.len());
        to(&mut v, &o, &id);
        (d.into, d.loose) = (None, Some(v));
        return;
    }
    let o = grid_place(st, w, x, y, d.order.len());
    // No folder goes into another, and nothing into a folder that is open: there it is only the order.
    let lone = st.start_folder.is_none() && folder_number(&d.id).is_none();
    d.into = d.order.get(o.i).filter(|t| o.middle && lone && **t != d.id).cloned();
    if d.into.is_none() {
        let id = d.id.clone();
        to(&mut d.order, &o, &id);
    }
}
/// Whether an app is pinned in Start, in a folder or not.
pub fn start_pinned(st: &State, id: &str) -> bool {
    pinned(st).iter().any(|p| p == id) || st.cfg.bar.folder_of(id).is_some()
}
/// The open folder, while it is there.
pub fn open_folder(st: &State) -> Option<(&str, &StartFolder)> {
    let key = st.start_folder.as_deref()?;
    Some((key, st.cfg.bar.folder(key)?))
}
/// What the grid shows: the pins or the open folder, in the order a pin being moved would make.
pub fn grid(st: &State) -> Vec<String> {
    match (&st.start_drag, open_folder(st)) {
        (Some(d), _) if d.home.is_none() => d.order.clone(),
        (Some(d), _) => d.loose.clone().unwrap_or_else(|| loose(st)),
        (None, Some((_, f))) => f.apps.clone(),
        (None, None) => loose(st),
    }
}
/// Whether only the first rows of the pins show: folded by the user, and more of them than fit there. Never while one
/// is carried or a folder is open.
pub fn folded(st: &State) -> bool {
    let b = &st.cfg.bar;
    b.start_folded && st.start_drag.is_none() && open_folder(st).is_none() && grid(st).len() > cells(st).0 * b.start_fold_rows as usize
}
/// The pins that show.
pub fn shown_pins(st: &State) -> Vec<String> {
    let mut v = grid(st);
    if folded(st) {
        v.truncate(cells(st).0 * st.cfg.bar.start_fold_rows as usize);
    }
    v
}
/// How the pins are laid out: so many to a row, each so high.
pub fn cells(st: &State) -> (usize, f32) {
    if st.cfg.bar.start_list {
        (LIST_COLS, sizes(st).list_row)
    } else {
        (sizes(st).cols, sizes(st).tile)
    }
}
/// What a carried tile is over, in a grid of `n`.
pub struct Over {
    /// The place in the grid, the last one when past the end.
    pub i: usize,
    /// Past the last tile.
    pub past: bool,
    /// In the middle of the tile there, where letting go makes a folder.
    pub middle: bool,
    /// In its left half: before it, not after it.
    pub left: bool,
}
/// What is under a point of the list, `w` wide.
pub fn grid_place(st: &State, w: f32, x: f32, y: f32, n: usize) -> Over {
    place_in(cells(st), w, x, y, n)
}
fn place_in((cols, h): (usize, f32), w: f32, x: f32, y: f32, n: usize) -> Over {
    let cw = w / cols as f32;
    let col = ((x / cw).floor().max(0.0) as usize).min(cols - 1);
    let row = (y / h).floor().max(0.0) as usize;
    let i = row * cols + col;
    let cell = rect(col as f32 * cw, row as f32 * h, cw, h);
    Over { i: i.min(n.saturating_sub(1)), past: i >= n, middle: i < n && cell.inset(cw * 0.24, h * 0.22).contains(x, y), left: x < cell.cx() }
}
/// Where the carried tile at `from` goes: before or after the one it is over. The one it is over
/// stays where it is, or moves out from under the pointer, so the two never chase each other.
pub fn place_to(from: usize, o: &Over, n: usize) -> usize {
    let c = o.i;
    if o.past {
        return n.saturating_sub(1);
    }
    if c == from {
        return from;
    }
    match (o.left, from < c) {
        (true, true) => c - 1,
        (true, false) | (false, true) => c,
        (false, false) => (c + 1).min(n.saturating_sub(1)),
    }
}
/// All apps, when they are to be had at all.
pub fn listed(st: &State) -> &[App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
/// The letter an app is found under: digits and signs under #.
pub fn letter(name: &str) -> char {
    match name.chars().find(|c| !c.is_whitespace()).map(smooth_core::search::fold) {
        Some('ё') => 'Е',
        Some(c) if c.is_alphabetic() => c.to_uppercase().next().unwrap_or(c),
        _ => '#',
    }
}
/// The apps under their letters, # first.
pub fn groups(apps: &[App]) -> Vec<(char, Vec<&App>)> {
    let mut v: Vec<(char, Vec<&App>)> = vec![];
    for a in apps {
        let l = letter(&a.name);
        match v.iter_mut().find(|g| g.0 == l) {
            Some(g) => g.1.push(a),
            None => v.push((l, vec![a])),
        }
    }
    v.sort_by_key(|g| (g.0 != '#', g.0));
    v
}
/// The letters on offer: # and the Latin ones always, the Russian ones when anything begins with one, and any
/// other that something begins with.
pub fn alphabet(have: &[char]) -> Vec<char> {
    let mut v: Vec<char> = std::iter::once('#').chain('A'..='Z').collect();
    if have.iter().any(|c| ('А'..='Я').contains(c)) {
        v.extend(('А'..='Я').filter(|c| !matches!(c, 'Ъ' | 'Ы' | 'Ь')));
    }
    for c in have {
        if !v.contains(c) {
            v.push(*c);
        }
    }
    v
}
/// Where the apps under a letter begin in the list of all apps. As tiles they are one grid, without letters.
pub fn letter_y(st: &State, l: char) -> Option<f32> {
    let mut y = 0.0;
    for (k, apps) in groups(listed(st)) {
        if k == l {
            return Some(y);
        }
        y += LETTER + apps.len() as f32 * sizes(st).app_row;
    }
    None
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}
fn recent_height(st: &State) -> f32 {
    match recent(st) {
        0 => 0.0,
        n => 34.0 + n.div_ceil(2) as f32 * 48.0,
    }
}
/// Rows of pins under the groups. With all of them in groups there are none, but for one to put them back into while
/// something is carried.
fn pin_rows(st: &State, cols: usize) -> usize {
    let rows = shown_pins(st).len().div_ceil(cols);
    let none = !st.cfg.bar.groups().is_empty() && st.start_drag.is_none() && open_folder(st).is_none();
    rows.max(!none as usize)
}
/// How tall the scrolled part is.
fn content(st: &State) -> f32 {
    let (cols, h) = cells(st);
    if open_folder(st).is_some() {
        return grid(st).len().div_ceil(cols).max(1) as f32 * h;
    }
    match (st.start_all, st.start_letters) {
        (true, true) => {
            let have: Vec<char> = groups(listed(st)).iter().map(|g| g.0).collect();
            alphabet(&have).len().div_ceil(LETTER_COLS) as f32 * LETTER_CELL
        }
        (true, false) if st.cfg.bar.all_tiles => listed(st).len().div_ceil(sizes(st).cols).max(1) as f32 * sizes(st).tile,
        (true, false) => groups(listed(st)).iter().map(|g| LETTER + g.1.len() as f32 * sizes(st).app_row).sum::<f32>().max(1.0),
        _ => above(st) + pin_rows(st, cols) as f32 * h + recent_height(st),
    }
}

/// How tall the results are.
pub fn results_height(st: &State) -> f32 {
    let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE).max(st.results_h);
    // Enough for any of them, so that it stays as it is while going through the list.
    st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = results_height(st);
        let (w, h) = (st.cfg.bar.start_w, st.cfg.bar.start_h);
        let w = if w > 0.0 { w } else { 800.0 }.min(ctx.w - 24.0);
        let kinds = if st.cfg.search.files && below(w) { 56.0 } else { 0.0 };
        let tall = pad() + 48.0 + kinds + 12.0 + list + 12.0 + 20.0 + pad();
        return (w, if h > 0.0 { h } else { tall });
    }
    // Fit the visible grid or list. Keep a usable viewport for the full application list.
    let z = sizes(st);
    let list = if st.start_all {
        4.0 * z.tile
    } else if open_folder(st).is_some() {
        content(st).min(4.0 * z.tile)
    } else {
        let (cols, row) = cells(st);
        let pins = above(st) + pin_rows(st, cols) as f32 * row;
        pins.min(5.5 * z.tile) + recent_height(st)
    };
    let (w, h) = (st.cfg.bar.start_w, st.cfg.bar.start_h);
    let tall = if h > 0.0 { h } else { pad() + 48.0 + 12.0 + HEADING + list + 8.0 + 40.0 + pad() };
    (if w > 0.0 { w } else { WIDTH }.min(ctx.w - 24.0), tall.min(ctx.h - 24.0))
}

/// The edges and corners that make Start bigger or smaller, and a handle on the far edge that says so.
fn grips(ui: &mut Ui) {
    // Away from the bar the window has its own.
    if ui.ctx.loose {
        return;
    }
    let middle = ui.st.cfg.bar.start_place == smooth_core::config::StartPlace::Middle;
    edges(ui, tr("Size of Start"), middle, stands(ui.st));
}
/// The short line that says a panel can be held there.
pub fn handle(ui: &mut Ui, y: f32) {
    let r = rect(ui.p.area().cx() - 18.0, y, 36.0, 4.0);
    ui.p.fill(r, 2.0, ui.c.text.alpha(0.18));
}
/// The edge Start grows away from.
pub fn stands(st: &State) -> Edge {
    if st.cfg.bar.start_place == smooth_core::config::StartPlace::Button {
        st.cfg.bar.ground(smooth_core::config::Island::Apps)
    } else if crate::overlay::grows_from(st, &What::Start).is_some() {
        st.cfg.bar.ground(smooth_core::config::Island::Pill)
    } else {
        st.cfg.bar.edge
    }
}
/// The edges and corners that make a panel bigger or smaller: the sides and the edge away from the bar, and with
/// `near` the one by the bar too; a handle on the far edge says so.
pub fn edges(ui: &mut Ui, size: &str, near: bool, edge: Edge) {
    let a = ui.p.area();
    let bottom = edge == Edge::Bottom;
    let far = if bottom { rect(a.x, a.y, a.w, GRIP) } else { rect(a.x, a.bottom() - GRIP, a.w, GRIP) };
    handle(ui, if bottom { a.y + 6.0 } else { a.bottom() - 10.0 });
    let grip = |ui: &mut Ui, r: Rect, edge: u8| ui.spot(r, size, 0.0, Act::ResizeStart(edge)).glow = None;
    grip(ui, rect(a.x, a.y, GRIP, a.h), LEFT);
    grip(ui, rect(a.right() - GRIP, a.y, GRIP, a.h), RIGHT);
    grip(ui, far, FAR);
    let corner = 16.0;
    let cy = if bottom { a.y } else { a.bottom() - corner };
    grip(ui, rect(a.x, cy, corner, corner), LEFT | FAR);
    grip(ui, rect(a.right() - corner, cy, corner, corner), RIGHT | FAR);
    if near {
        let near = if bottom { rect(a.x, a.bottom() - GRIP, a.w, GRIP) } else { rect(a.x, a.y, a.w, GRIP) };
        grip(ui, near, NEAR);
        let cy = if bottom { a.bottom() - corner } else { a.y };
        grip(ui, rect(a.x, cy, corner, corner), LEFT | NEAR);
        grip(ui, rect(a.right() - corner, cy, corner, corner), RIGHT | NEAR);
    }
}

pub fn draw(ui: &mut Ui) {
    grips(ui);
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(pad(), pad());
    let mut top = a.cut_top(48.0);
    // Without files there is little to choose from.
    if searching(st) && st.cfg.search.files {
        if below(ui.p.area().w) {
            a.cut_top(8.0);
            kinds(ui, &mut a.cut_top(48.0));
        } else {
            kinds(ui, &mut top);
        }
    }
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    if !searching(st) && !st.searches.is_empty() {
        let label = tr("Search history");
        let r = rect(top.right() - 44.0, top.cy() - 16.0, 32.0, 32.0);
        ui.icon_button(r, g::CLOCK, label, Act::Open(What::Menu(Menu::Searches))).tip = Some(label.into());
    }
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(8.0);
    if st.start_all && !st.start_letters && open_folder(st).is_none() {
        let line = a.cut_bottom(PATH);
        if let Some(p) = st.start_over.as_deref().and_then(|id| whereabouts(st, id)) {
            let line = rect(line.x + 6.0, line.y + 6.0, line.w - 12.0, line.h - 6.0);
            let s = shortened(&p, |s| ui.p.measure(s, 11.5, 400) <= line.w);
            ui.text(&s, line, 11.5, 400, c.dim);
        }
    }
    heading(ui, a.cut_top(HEADING));
    ui.out.body = Some((a, content(st)));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.me(pic);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    // From the right: power, lock, the settings of Windows, those of Smooth, and the Windows taskbar.
    let items: [(Option<char>, &str, Act); 5] = [
        // Behind a menu, so that no single click turns the computer off.
        (Some(g::POWER), tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (Some(g::LOCK), tr("Lock"), Act::Session(Session::Lock)),
        (Some(g::SETTINGS), tr("Windows settings"), Act::Url("ms-settings:".into())),
        // The shell's settings use the same mark as the bar.
        (None, tr("Glide Island settings"), Act::Open(What::Settings(Page::General))),
        // Smooth steps aside; an icon by the Windows clock brings it back.
        (Some(g::TASKBAR), tr("Switch to the Windows taskbar"), Act::ToWindows),
    ];
    for (gl, l, act) in items {
        let b = foot.cut_right(40.0).center(36.0, 36.0);
        match gl {
            Some(gl) => ui.icon_button(b, gl, l, act).tip = Some(l.into()),
            None => {
                crate::logo::draw(st, ui.p, b.center(22.0, 22.0));
                let label = l.to_string();
                let spot = ui.spot(b, &label, 18.0, act);
                spot.tip = Some(label);
            }
        }
    }
}

/// The line under all apps that says where the one under the pointer is.
const PATH: f32 = 22.0;
/// The program an app starts, or the folder of a package or a game. Parts of Windows without a file have none.
fn whereabouts(st: &State, id: &str) -> Option<String> {
    let file = |s: &str| (s.get(1..3) == Some(r":\") || s.starts_with(r"\\")).then(|| s.to_string());
    let app = st.app(id)?;
    let game = || st.games.iter().flatten().find(|g| g.id == id).and_then(|g| file(&g.place));
    file(&app.target).or_else(|| file(&app.place)).or_else(game)
}
/// A path without some of the folders in its middle, if it does not fit: the drive and the end say the most.
pub(super) fn shortened(path: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(path) {
        return path.into();
    }
    let v: Vec<&str> = path.split('\\').collect();
    (2..v.len()).map(|n| format!(r"{}\…\{}", v[0], v[n..].join(r"\"))).find(|s| fits(s)).unwrap_or_else(|| v[v.len() - 1].into())
}

/// Fixed above the list: what it is, how it is shown, and the way to the rest.
fn heading(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut head = r.inset(2.0, 0.0);
    head.cut_bottom(8.0);
    if open_folder(st).is_some() {
        back(ui, &mut head, Act::StartFolder(None));
        ui.field(head.center(head.w, 36.0), Field::Folder, tr("Folder"), Some(g::RENAME), 14.0);
        return;
    }
    if !st.start_all {
        if !listed(st).is_empty() {
            let label = tr("All apps");
            let w = ui.p.measure(label, 12.5, 600).ceil() + 52.0;
            let b = head.cut_right(w).center(w, 32.0);
            ui.p.fill(b, 16.0, c.track);
            let mut t = b.inset(12.0, 0.0);
            ui.p.icon(g::RIGHT, t.cut_right(12.0), 10.0, c.dim);
            t.cut_right(4.0);
            ui.text(label, t, 12.5, 600, c.text);
            ui.spot(b, label, 16.0, Act::AllApps(true));
            head.cut_right(8.0);
        }
        view_switch(ui, head.cut_right(72.0).center(72.0, 32.0), st.cfg.bar.start_list, Act::StartList);
        // The pencil: groups are added, named, coloured and removed only while it is pressed.
        head.cut_right(8.0);
        let (b, on) = (head.cut_right(32.0).center(32.0, 32.0), st.start_edit);
        ui.p.fill(b, 16.0, if on { c.accent } else { c.track });
        ui.p.icon(if on { g::CHECK } else { g::EDIT }, b, 13.0, if on { c.on_accent } else { c.text });
        let label = if on { tr("Done") } else { tr("Edit groups") };
        let s = ui.spot(b, label, 16.0, Act::StartEdit(!on));
        s.role = Role::Toggle(on);
        s.tip = Some(if on { label.into() } else { format!("{label}\n{}", tr("Add, name, rename or remove a group, change its colour")) });
        // Fewer pins for less noise, as in Windows: the first rows, and the rest when asked for.
        let rows = st.cfg.bar.start_fold_rows as usize;
        let all = grid(st).len();
        if open_folder(st).is_none() && all > cells(st).0 * rows {
            let hidden = all - shown_pins(st).len();
            let label = if folded(st) { tr("Show all {}").replace("{}", &all.to_string()) } else { tr("Show less").to_string() };
            let w = ui.p.measure(&label, 12.5, 600).ceil() + 44.0;
            head.cut_right(8.0);
            let b = head.cut_right(w).center(w, 32.0);
            ui.p.fill(b, 16.0, c.track);
            let mut t = b.inset(12.0, 0.0);
            ui.p.icon(if hidden > 0 { g::DOWN } else { g::UP }, t.cut_right(12.0), 10.0, c.dim);
            t.cut_right(4.0);
            ui.text(&label, t, 12.5, 600, c.text);
            ui.spot(b, &label, 16.0, Act::Set(std::rc::Rc::new(|c: &mut smooth_core::config::Config| c.bar.start_folded ^= true)));
        }
        ui.text(tr("Pinned"), head.inset(4.0, 0.0), 14.0, 600, c.text);
        return;
    }
    back(ui, &mut head, if st.start_letters { Act::Letters(false) } else { Act::AllApps(false) });
    if !st.start_letters {
        view_switch(ui, head.cut_right(72.0).center(72.0, 32.0), !st.cfg.bar.all_tiles, |list| Act::AllTiles(!list));
    }
    ui.text(tr("All apps"), head, 14.0, 600, c.text);
}
fn back(ui: &mut Ui, head: &mut Rect, act: Act) {
    ui.icon_button(head.cut_left(34.0).center(34.0, 34.0), g::BACK, tr("Back"), act).tip = Some(tr("Back").into());
    head.cut_left(8.0);
}
/// Tiles or a list: two pictures side by side, the chosen one raised. `act` is told whether the list is chosen.
fn view_switch(ui: &mut Ui, r: Rect, list: bool, act: impl Fn(bool) -> Act) {
    let c = ui.c;
    ui.p.fill(r, r.h / 2.0, c.well);
    for (cell, (gl, l, wants_list)) in r.inset(3.0, 3.0).columns(2, 2.0).into_iter().zip([(g::TILES, tr("Tiles"), false), (g::LIST, tr("List"), true)]) {
        let on = list == wants_list;
        if on {
            ui.p.fill(cell, cell.h / 2.0, c.raised);
        }
        ui.p.icon(gl, cell, 13.0, if on { c.text } else { c.dim });
        let s = ui.spot(cell, l, cell.h / 2.0, act(wants_list));
        s.role = Role::Radio(on);
        s.tip = Some(l.into());
    }
}

/// An app. Pinned ones can be moved: `pinned`.
fn tile(ui: &mut Ui, r: Rect, id: &str, pinned: bool) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    let s = ui.spot(q, &name, 16.0, Act::Launch(id.into()));
    s.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    s.drag = pinned.then(|| id.to_string());
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    let i = sizes(ui.st).icon;
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - i / 2.0, q.y + 12.0, i, i));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}
/// An app as a row of a list: its picture, `pic` big, and its name.
fn row(ui: &mut Ui, r: Rect, id: &str, pinned: bool, pic: f32) {
    let name = ui.st.app_name(id);
    let q = r.inset(3.0, 2.0);
    let s = ui.spot(q, &name, 12.0, Act::Launch(id.into()));
    s.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    s.drag = pinned.then(|| id.to_string());
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    let mut a = q.inset(8.0, 0.0);
    ui.picture(&IconRef::App(key.into()), a.cut_left(pic).center(pic, pic));
    a.cut_left(12.0);
    ui.text(&name, a, 13.0, 400, ui.c.text);
}
pub fn folder_name(f: &StartFolder) -> &str {
    if f.name.trim().is_empty() {
        if f.group {
            tr("Group")
        } else {
            tr("Folder")
        }
    } else {
        &f.name
    }
}
/// Up to four of a folder's apps, small, in a square of glass `b`.
fn folder_face(ui: &Ui, b: Rect, f: &StartFolder) {
    let c = ui.c;
    let q = b.w * 0.28;
    ui.p.fill(b, q, c.track);
    ui.p.stroke(b.inset(0.5, 0.5), q - 0.5, 1.0, c.line);
    let pad = b.w * 0.11;
    let gap = b.w * 0.04;
    let s = (b.w - 2.0 * pad - gap) / 2.0;
    for (i, app) in f.apps.iter().take(4).enumerate() {
        let key = ui.st.cfg.bar.icons.get(app).map_or(app.as_str(), |s| s.as_str());
        let at = rect(b.x + pad + (i % 2) as f32 * (s + gap), b.y + pad + (i / 2) as f32 * (s + gap), s, s);
        ui.picture(&IconRef::App(key.into()), at);
    }
}
/// A folder: up to four of its apps, small, in a square of glass.
fn folder_tile(ui: &mut Ui, r: Rect, key: &str, f: &StartFolder) {
    let name = folder_name(f).to_string();
    let q = r.inset(4.0, 3.0);
    let s = ui.spot(q, &format!("{}: {name}", tr("Folder")), 16.0, Act::StartFolder(Some(key.into())));
    s.alt = Act::Open(What::Menu(Menu::StartFolder(key.into())));
    s.drag = Some(key.into());
    let i = sizes(ui.st).icon + 6.0;
    folder_face(ui, rect(q.cx() - i / 2.0, q.y + 9.0, i, i), f);
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}
/// A folder as a row of a list.
fn folder_row(ui: &mut Ui, r: Rect, key: &str, f: &StartFolder) {
    let c = ui.c;
    let name = folder_name(f).to_string();
    let q = r.inset(3.0, 2.0);
    let s = ui.spot(q, &format!("{}: {name}", tr("Folder")), 12.0, Act::StartFolder(Some(key.into())));
    s.alt = Act::Open(What::Menu(Menu::StartFolder(key.into())));
    s.drag = Some(key.into());
    let mut a = q.inset(8.0, 0.0);
    let i = sizes(ui.st).list_icon + 2.0;
    folder_face(ui, a.cut_left(i).center(i, i), f);
    a.cut_left(12.0);
    let n = f.apps.len().to_string();
    let w = ui.p.measure(&n, 11.5, 600) + 14.0;
    let count = a.cut_right(w).center(w, 20.0);
    ui.p.fill(count, 10.0, c.track);
    ui.center(&n, count, 11.5, 600, c.dim);
    a.cut_right(8.0);
    ui.text(&name, a, 13.0, 400, c.text);
}
/// The groups: plates in their colours, thin enough for the glass to show through.
fn groups_of(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let (all, high) = plates(st, a.w);
    if high > 0.0 {
        let area = a.cut_top(high);
        a.cut_top(plate_gap());
        for (key, wide, r) in all {
            plate(ui, &key, wide, r.offset(area.x, area.y));
        }
    }
    if adding(st) {
        let r = a.cut_top(ADDER);
        a.cut_top(plate_gap());
        let label = tr("Add a group");
        ui.p.fill(r, PLATE_ROUND, c.accent.alpha(0.05));
        ui.p.stroke(r.inset(0.5, 0.5), PLATE_ROUND - 0.5, 1.0, c.accent.alpha(0.35));
        let w = ui.p.measure(label, 13.0, 600).ceil() + 1.0;
        let mut line = r.center(w + 24.0, r.h);
        ui.p.icon(g::ADD, line.cut_left(16.0), 13.0, c.accent);
        line.cut_left(8.0);
        ui.text(label, line, 13.0, 600, c.text);
        ui.spot(r, label, PLATE_ROUND, Act::GroupAdd(None));
    }
}
fn plate(ui: &mut Ui, key: &str, wide: bool, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(f) = st.cfg.bar.folder(key) else { return };
    let (col, drag) = (group_color(&c, f.color), st.start_drag.as_ref());
    // Let go here, it goes in.
    let into = drag.is_some_and(|d| d.into.as_deref() == Some(key));
    let away = drag.is_some_and(|d| d.id == key);
    ui.p.fill(r, PLATE_ROUND, col.alpha(if into { 0.22 } else { 0.08 }));
    ui.p.stroke(r.inset(0.5, 0.5), PLATE_ROUND - 0.5, if into { 1.5 } else { 1.0 }, col.alpha(if into || away { 0.7 } else { 0.24 }));
    let name = folder_name(f).to_string();
    let s = ui.spot(r, &format!("{}: {name}", tr("Group")), 0.0, Act::None);
    (s.glow, s.alt, s.drag) = (None, Act::Open(What::Menu(Menu::StartFolder(key.into()))), Some(key.into()));
    let mut head = rect(r.x + 14.0, r.y + 4.0, r.w - 22.0, PLATE_HEAD - 6.0);
    if st.start_edit {
        let gone = tr("Remove the group, keep the apps");
        ui.icon_button(head.cut_right(28.0).center(28.0, 28.0), g::DELETE, gone, Act::Ungroup(key.into())).tip = Some(gone.into());
        let b = head.cut_right(28.0).center(28.0, 28.0);
        ui.p.fill(b.center(14.0, 14.0), 7.0, col);
        ui.p.stroke(b.center(18.0, 18.0), 9.0, 1.0, c.text.alpha(0.35));
        ui.spot(b, tr("Colour"), 14.0, Act::Open(What::Menu(Menu::StartFolder(key.into())))).tip = Some(tr("Colour").into());
        let b = head.cut_right(28.0).center(28.0, 28.0);
        ui.icon_button(b, g::RENAME, tr("Rename"), Act::RenameFolder(key.into())).tip = Some(tr("Rename").into());
        head.cut_right(6.0);
    }
    if st.start_naming.as_deref() == Some(key) {
        ui.field(rect(head.x - 6.0, head.cy() - 14.0, head.w + 6.0, 28.0), Field::Folder, tr("Group"), None, 13.0);
    } else {
        ui.p.circle(head.x + 4.0, head.cy(), 4.0, col);
        head.cut_left(16.0);
        ui.text(&name, head, 13.0, 600, c.text);
    }
    let (cols, mut a) = inside(st, wide, r);
    let mine = drag.filter(|d| d.home.as_deref() == Some(key));
    let apps = mine.map_or(&f.apps, |d| &d.order);
    if apps.is_empty() {
        ui.center(tr("Drag apps here"), a, 12.5, 400, c.faint);
        return;
    }
    let (high, tile_h) = (a.h / apps.len().div_ceil(cols) as f32, sizes(st).tile);
    for line in apps.chunks(cols) {
        for (id, q) in line.iter().zip(a.cut_top(high).columns(cols, 0.0)) {
            let q = q.center(q.w, tile_h.min(q.h));
            if drag.is_some_and(|d| d.id == *id) {
                // Its place, while it is over its own group.
                if mine.is_some_and(|d| d.into.is_none() && d.loose.is_none()) {
                    hole(ui, q, 16.0);
                }
                continue;
            }
            tile(ui, q, id, true);
        }
    }
}
/// Where a pin being moved is going to land.
fn hole(ui: &mut Ui, r: Rect, q: f32) {
    let c = ui.c;
    let r = r.inset(8.0, 4.0);
    ui.p.fill(r, q, c.accent.alpha(0.10));
    ui.p.stroke(r.inset(0.75, 0.75), q - 1.0, 1.5, c.accent.alpha(0.45));
}
/// The pin being moved, under the pointer and above everything.
fn carried(ui: &mut Ui, d: &StartDrag, w: f32) {
    let (st, c) = (ui.st, ui.c);
    let (cols, h) = cells(st);
    let cw = w / cols as f32;
    let list = st.cfg.bar.start_list;
    let r = rect(d.at.0 - cw / 2.0, d.at.1 - h / 2.0, cw, h).inset(if list { 3.0 } else { 4.0 }, if list { 2.0 } else { 3.0 });
    let q = if list { 12.0 } else { 16.0 };
    ui.p.fill(r, q, c.raised);
    ui.p.stroke(r.inset(0.5, 0.5), q - 0.5, 1.0, c.rim);
    let folder = st.cfg.bar.folder(&d.id);
    let name = folder.map_or_else(|| st.app_name(&d.id), |f| folder_name(f).to_string());
    let key = st.cfg.bar.icons.get(&d.id).map_or(d.id.as_str(), |s| s.as_str());
    if list {
        let mut a = r.inset(8.0, 0.0);
        let i = sizes(st).list_icon + 2.0;
        let pic = a.cut_left(i).center(i, i);
        match folder {
            Some(f) => folder_face(ui, pic, f),
            None => ui.picture(&IconRef::App(key.into()), pic.inset(1.0, 1.0)),
        }
        a.cut_left(12.0);
        ui.text(&name, a, 13.0, 400, c.text);
        return;
    }
    let i = sizes(st).icon + 2.0;
    let pic = rect(r.cx() - i / 2.0, r.y + 11.0, i, i);
    match folder {
        Some(f) => folder_face(ui, pic.inset(-2.0, -2.0), f),
        None => ui.picture(&IconRef::App(key.into()), pic),
    }
    ui.center(&name, rect(r.x + 5.0, r.bottom() - 28.0, r.w - 10.0, 20.0), 12.0, 400, c.text);
}
/// A letter over the apps under it; it opens all the letters, to jump to another.
fn letter_head(ui: &mut Ui, r: Rect, l: char) {
    let c = ui.c;
    let s = l.to_string();
    let w = (ui.p.measure(&s, 13.0, 600) + 18.0).max(30.0);
    let chip = rect(r.x + 6.0, r.bottom() - 32.0, w, 28.0);
    ui.p.fill(chip, 9.0, c.track);
    ui.center(&s, chip, 13.0, 600, c.text);
    ui.spot(chip, &s, 9.0, Act::Letters(true));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let w = a.w;
    if st.start_all && open_folder(st).is_none() {
        return all_apps(ui, a);
    }
    let (cols, h) = cells(st);
    let list = st.cfg.bar.start_list;
    if open_folder(st).is_none() {
        groups_of(ui, &mut a);
    }
    let pins = shown_pins(st);
    if pins.is_empty() && st.cfg.bar.groups().is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(h).inset(8.0, 0.0), 13.0, 400, c.faint);
    }
    for line in pins.chunks(cols) {
        for (key, r) in line.iter().zip(a.cut_top(h).columns(cols, 0.0)) {
            let drag = st.start_drag.as_ref();
            if drag.is_some_and(|d| d.id == *key) {
                hole(ui, r, if list { 12.0 } else { 16.0 });
                continue;
            }
            // Let go here, and the two become a folder.
            if drag.is_some_and(|d| d.into.as_deref() == Some(key)) {
                let q = if list { r.inset(3.0, 2.0) } else { r.inset(4.0, 3.0) };
                ui.p.fill(q, if list { 12.0 } else { 16.0 }, c.accent.alpha(0.22));
            }
            match (st.cfg.bar.folder(key).filter(|_| folder_number(key).is_some()), list) {
                (Some(f), false) => folder_tile(ui, r, key, f),
                (Some(f), true) => folder_row(ui, r, key, f),
                (None, false) => tile(ui, r, key, true),
                (None, true) => row(ui, r, key, true, sizes(st).list_icon),
            }
        }
    }
    if open_folder(st).is_none() && recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(8.0, 0.0), 13.0, 600, c.dim);
        for line in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in line.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(8.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    if let Some(d) = &st.start_drag {
        carried(ui, d, w);
    }
}
/// All apps under their letters, or the letters to jump to.
fn all_apps(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let groups = groups(listed(st));
    if st.start_letters {
        let have: Vec<char> = groups.iter().map(|g| g.0).collect();
        for line in alphabet(&have).chunks(LETTER_COLS) {
            for (&l, r) in line.iter().zip(a.cut_top(LETTER_CELL).columns(LETTER_COLS, 0.0)) {
                let q = r.inset(4.0, 4.0);
                let s = l.to_string();
                let on = have.contains(&l);
                if on {
                    ui.p.fill(q, 12.0, c.track);
                    ui.spot(q, &s, 12.0, Act::Letter(l));
                }
                ui.center(&s, q, 17.0, 600, if on { c.text } else { c.faint });
            }
        }
        return;
    }
    if groups.is_empty() {
        // The list takes a moment after the start.
        ui.text(tr("Loading apps…"), a.cut_top(sizes(st).app_row).inset(8.0, 0.0), 13.0, 400, c.faint);
    }
    // As tiles, one grid in the order of the alphabet, as in Windows.
    if st.cfg.bar.all_tiles {
        let z = sizes(st);
        for line in listed(st).chunks(z.cols) {
            for (app, r) in line.iter().zip(a.cut_top(z.tile).columns(z.cols, 0.0)) {
                tile(ui, r, &app.id, false);
            }
        }
        return;
    }
    for (l, apps) in groups {
        letter_head(ui, a.cut_top(LETTER), l);
        for app in apps {
            row(ui, a.cut_top(sizes(st).app_row), &app.id, false, sizes(st).app_icon);
        }
    }
}

/// Whether the kinds go under the field: a narrow Start keeps room for what is typed.
fn below(w: f32) -> bool {
    w < BESIDE + 2.0 * pad()
}
/// The width from which there is room for them beside the field.
const BESIDE: f32 = 540.0;

/// What the search is narrowed to, at the end of its field: signs, and the name of the chosen one.
fn kinds(ui: &mut Ui, top: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    const CELL: f32 = 34.0;
    const IN: f32 = 6.0;
    let n = Only::ALL.len() as f32;
    let side = super::clear(8.0, 10.0, CELL);
    let (all, _) = crate::search::only_name(Only::All);
    let (name, _) = crate::search::only_name(st.only);
    let all_w = ui.p.measure(all, 12.5, 600).ceil() + 2.0 * side;
    // The first has no sign, only its name.
    let name_w = if st.only == Only::All { 0.0 } else { ui.p.measure(name, 12.5, 600).ceil() + 6.0 + 2.0 * side + 16.0 - CELL };
    let bare = all_w + (n - 1.0) * CELL + 2.0 * IN;
    let named = bare + name_w <= if top.w < BESIDE { top.w } else { top.w - 188.0 };
    let w = if named { bare + name_w } else { bare };
    let mut r = if top.w < BESIDE { top.cut_left(w) } else { top.cut_right(w) };
    top.cut_right(8.0);
    ui.p.fill(r, 14.0, c.well);
    r = r.inset(IN, (r.h - CELL) / 2.0);
    for o in Only::ALL {
        let (label, sign) = crate::search::only_name(o);
        let on = o == st.only;
        let wide = on && named && o != Only::All;
        let cell = r.cut_left(match o {
            Only::All => all_w,
            _ if wide => CELL + name_w,
            _ => CELL,
        });
        if on {
            ui.p.fill(cell, 10.0, c.raised);
        }
        let ink = if on { c.text } else { c.dim };
        if o == Only::All {
            ui.center(label, cell, 12.5, if on { 600 } else { 400 }, ink);
        } else if wide {
            let mut x = cell.inset(side, 0.0);
            ui.p.icon(sign, x.cut_left(16.0), 15.0, ink);
            x.cut_left(6.0);
            ui.text(label, rect(x.x, x.y, x.w + 2.0, x.h), 12.5, 600, ink);
        } else {
            ui.p.icon(sign, cell, 15.0, ink);
        }
        let s = ui.spot(cell, label, 10.0, Act::Only(o));
        s.role = Role::Radio(on);
        if o != Only::All && !wide {
            s.tip = Some(label.to_string());
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    let mut keys = vec![("Enter", tr("Open"))];
    // Only a program can be run as one.
    if matches!(st.only, Only::All | Only::Apps) {
        keys.push(("Ctrl + Enter", tr("As administrator")));
    }
    keys.push(("↑ ↓", tr("Choose")));
    if st.cfg.search.files {
        keys.push(("Ctrl + Tab", tr("Filter")));
    }
    keys.push(("Esc", tr("Close")));
    for (key, what) in keys {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(8.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    if st.results.is_empty() {
        // Not before it is certain.
        if st.finding {
            return;
        }
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(12.0);
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(4.0 + super::clear(4.0, 13.0, q.h), 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(12.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(8.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(8.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(8.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_fits_visible_pins_and_respects_manual_size() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: 0, accent: None });
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920., h: 1080., loose: false, slim: 0. };
        st.cfg.bar.start_folded = false;
        st.cfg.bar.start_pins = Some(vec!["a".into()]);
        let h = size(&st, ctx).1;
        let n = cells(&st).0;
        st.cfg.bar.start_pins = Some((0..=n).map(|i| i.to_string()).collect());
        assert_eq!(size(&st, ctx).1, h + cells(&st).1);
        st.cfg.bar.start_h = 520.;
        assert_eq!(size(&st, ctx).1, 520.);
        st.start_all = true;
        assert_eq!(size(&st, ctx).1, 520.);
    }
    #[test]
    fn long_paths_lose_their_middle() {
        let p = r"C:\Program Files\Some Maker\App\bin\app.exe";
        let short = |n: usize| shortened(p, |s| s.chars().count() <= n);
        assert_eq!(short(80), p);
        assert_eq!(short(30), r"C:\…\App\bin\app.exe");
        assert_eq!(short(12), r"C:\…\app.exe");
        assert_eq!(short(3), "app.exe");
    }
    #[test]
    fn a_carried_tile_and_the_one_under_it_never_chase_each_other() {
        let n = 7;
        for from in 0..n {
            for c in 0..n {
                for left in [true, false] {
                    let o = Over { i: c, past: false, middle: false, left };
                    let to = place_to(from, &o, n);
                    assert!(to < n);
                    // The pointer has not moved: what it is over now asks for nothing more.
                    assert_eq!(place_to(to, &o, n), to, "from {from} over {c}, left {left}");
                }
            }
        }
        assert_eq!(place_to(0, &Over { i: 6, past: true, middle: false, left: true }, n), 6);
        // Before the second of three, coming from the first: it stays first.
        assert_eq!(place_to(0, &Over { i: 1, past: false, middle: false, left: true }, 3), 0);
        assert_eq!(place_to(0, &Over { i: 1, past: false, middle: false, left: false }, 3), 1);
    }

    #[test]
    fn an_app_goes_between_groups_and_pins() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.start_pins = Some(["a", "b", "c", "d", "e"].map(String::from).to_vec());
        let (one, two) = (st.cfg.bar.new_group("1").unwrap(), st.cfg.bar.new_group("2").unwrap());
        for a in ["a", "b"] {
            st.cfg.bar.into_group(a, &one);
        }
        let w = 600.0;
        let at = |st: &State, k: &str| plates(st, w).0.iter().find(|p| p.0 == k).unwrap().2;
        assert_eq!(loose(&st), ["c", "d", "e"]);
        // A pin over a group goes into it, and its folder-to-be is not made.
        let mut d = lift(&st, "c").unwrap();
        let r = at(&st, &two);
        carry(&st, &mut d, w, r.cx(), r.cy());
        assert_eq!((d.into.as_deref(), d.home.as_deref()), (Some(two.as_str()), None));
        // One of a group: within it only the order changes, among the pins it takes a place, back again it is home.
        let mut d = lift(&st, "a").unwrap();
        assert_eq!(d.home.as_deref(), Some(one.as_str()));
        let r = at(&st, &one);
        carry(&st, &mut d, w, r.right() - 10.0, r.cy());
        assert_eq!((d.order.clone(), d.into.clone(), d.loose.clone()), (vec!["b".to_string(), "a".into()], None, None));
        st.start_drag = Some(d.clone());
        carry(&st, &mut d, w, 5.0, above(&st) + 20.0);
        assert_eq!(d.loose.as_deref().unwrap(), ["a", "c", "d", "e"]);
        carry(&st, &mut d, w, r.cx(), r.cy());
        assert_eq!((d.loose.clone(), d.into.clone()), (None, None));
        st.start_drag = None;
        // A whole group: to the place of another one, and never into the pins.
        let mut d = lift(&st, &one).unwrap();
        let r = at(&st, &two);
        carry(&st, &mut d, w, r.cx(), r.cy());
        assert_eq!(d.into.as_deref(), Some(two.as_str()));
        carry(&st, &mut d, w, 5.0, above(&st) + 20.0);
        assert_eq!((d.into, d.loose), (None, None));
        assert!(lift(&st, "nothing").is_none());
    }
    #[test]
    fn apps_go_under_their_letters() {
        assert_eq!(letter("7-Zip"), '#');
        assert_eq!(letter("  notepad"), 'N');
        assert_eq!(letter("Ёлка"), 'Е');
        assert_eq!(letter("Яндекс Музыка"), 'Я');
        assert_eq!(letter("Édition"), 'E');
        let apps: Vec<App> = ["7-Zip", "Blender", "Яндекс", "adobe", "Edge", "Ёлка", "Елка"].iter().map(|n| App { id: n.to_string(), name: n.to_string(), ..Default::default() }).collect();
        let g = groups(&apps);
        let keys: Vec<char> = g.iter().map(|g| g.0).collect();
        assert_eq!(keys, ['#', 'A', 'B', 'E', 'Е', 'Я']);
        assert_eq!(g[4].1.len(), 2);
        // The Russian letters come along only when something begins with one.
        let ab = alphabet(&keys);
        assert_eq!(ab[0], '#');
        assert!(ab.contains(&'Б') && !ab.contains(&'Ъ'));
        assert!(!alphabet(&['#', 'A']).contains(&'Б'));
        assert_eq!(alphabet(&['Ω']).last(), Some(&'Ω'));
    }
}
