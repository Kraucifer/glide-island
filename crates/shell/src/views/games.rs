//! The games: those installed through Steam and other launchers, and those added by hand, as covers or as a list. The two can share the
//! window or have a part of it each. Pinned ones come first; hidden ones are only there when asked for.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Config, GameSort, GameSplit, GameView, Island, Launcher};
use smooth_core::i18n::{tr, unit};
use smooth_core::search::fold;
use smooth_core::{rect, Rect};

const GAP: f32 = 12.0;
/// The narrowest a cover gets.
const COVER: f32 = 114.0;
const HEAD: f32 = 30.0;
/// The heading of a group of games, a plate across the window.
const PLATE: f32 = 40.0;
/// The name and the hours under a cover, and the room to the next row.
const NAME: f32 = 52.0;
const ROW: f32 = 52.0;
/// The tabs, with the room under them.
const TABS: f32 = 44.0;
/// The narrowest a cover gets in the panel of pinned games.
const SMALL: f32 = 96.0;
/// The top of that panel, and the room within it.
const TOP: f32 = 36.0;
const IN: f32 = 10.0;
/// The least the other games keep of the window.
const REST: f32 = 300.0;
/// Between the two parts of the window.
const PART: f32 = 20.0;

fn pad() -> f32 {
    super::air(16.0)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (w, h) = match st.cfg.library.split {
        GameSplit::Together => (680.0, 664.0),
        GameSplit::Side => (980.0, 664.0),
        GameSplit::Stacked => (680.0, 804.0),
    };
    // Room for the pinned games. Making their panel wider takes from the others, so that the window stays put.
    let w = if shelf(st) { w + smooth_core::config::Library::SHELF + PART } else { w };
    (f32::min(w, ctx.w - 24.0), f32::min(h, ctx.h - 90.0))
}

/// Which games a part of the window has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    All,
    /// Those of launchers, all of them or one.
    Stores,
    Of(Launcher),
    Own,
    /// Those in the panel of pinned games, while it is there; the other parts are without them then.
    Pinned,
    /// All of them whatever is searched for or stands apart: the panel of the island of pinned games.
    Every,
}

/// How games are laid out: as covers, no narrower than this, or as a list.
#[derive(Clone, Copy)]
struct Look {
    view: GameView,
    least: f32,
    /// Whether they are in groups: the pinned ones, and the others by size when sorted that way.
    groups: bool,
    /// Whether the size is shown where the hours are otherwise.
    sizes: bool,
}
fn usual(st: &State) -> Look {
    Look { view: st.cfg.library.view, least: COVER, groups: true, sizes: by_size(st) }
}
fn small(st: &State) -> Look {
    Look { view: st.cfg.library.shelf_view, least: SMALL, groups: false, sizes: by_size(st) }
}
fn by_size(st: &State) -> bool {
    st.cfg.library.sort == GameSort::Size
}
/// Whether pinned games stand apart, in a panel at a side of the window.
fn shelf(st: &State) -> bool {
    st.cfg.library.shelf && !st.cfg.library.pinned.is_empty() && all(st).iter().any(|i| i.pinned && (st.games_hidden || !i.hidden))
}
/// How wide that panel can be in a window this wide.
pub fn shelf_width(w: f32, all: f32) -> f32 {
    w.clamp(140.0, (all - 2.0 * pad() - PART - REST).max(140.0)).round()
}
/// The game Enter starts: the first there is, the pinned ones before the others.
pub fn first(st: &State) -> Option<String> {
    shown(st, Part::Pinned).into_iter().chain(shown(st, st.games_tab)).next().map(|i| i.id)
}

/// A game, wherever it comes from.
#[derive(Clone, Debug)]
pub struct Item {
    /// What the settings know it by: the link of its launcher, or the file it is started with.
    pub key: String,
    /// The app a click starts or goes to.
    pub id: String,
    pub name: String,
    /// The number Steam knows it by; none for one added by hand.
    pub steam: Option<String>,
    /// The launcher it comes from.
    pub from: Option<Launcher>,
    icon: IconRef,
    pub place: String,
    pub cover: Option<String>,
    pub played: i64,
    pub minutes: u64,
    pub size: u64,
    pub ready: bool,
    pub update: bool,
    pub pinned: bool,
    pub hidden: bool,
}

fn plain(s: &str) -> String {
    s.chars().flat_map(|c| fold(c).to_lowercase()).collect()
}
fn all(st: &State) -> Vec<Item> {
    let l = &st.cfg.library;
    let stores = st.games.iter().flatten().filter(|g| l.launchers.contains(&g.from)).map(|g| Item {
        key: g.id.clone(),
        id: g.id.clone(),
        name: g.name.clone(),
        steam: (g.from == Launcher::Steam).then(|| g.app.clone()),
        from: Some(g.from),
        icon: if matches!(g.from, Launcher::Steam | Launcher::Xbox) { IconRef::App(g.id.clone()) } else { IconRef::File(g.exe.clone()) },
        place: g.place.clone(),
        cover: match l.covers.get(&g.id) {
            Some(own) => Some(format!("wall:{own}")),
            None if g.from == Launcher::Steam => Some(format!("{}{}", crate::icons::COVER, g.app)),
            None => (!g.cover.is_empty()).then(|| format!("wall:{}", g.cover)),
        },
        played: st.game_times.get(&g.id).map_or(0, |t| t.last).max(g.played),
        minutes: st.game_times.get(&g.id).map_or(0, |t| (t.secs.max(0) / 60) as u64).max(g.minutes as u64),
        size: g.size,
        ready: g.ready,
        update: g.update,
        pinned: l.pinned.contains(&g.id),
        hidden: l.hidden.contains(&g.id),
    });
    let own = l.own.iter().map(|o| {
        let t = st.game_times.get(&o.path).copied().unwrap_or_default();
        // Windows may know the program as an app: its windows go by that name then.
        let app = st.apps.iter().find(|a| !o.exe.is_empty() && a.target.eq_ignore_ascii_case(&o.exe));
        Item {
            key: o.path.clone(),
            id: app.map_or(&o.path, |a| &a.id).clone(),
            name: o.name.clone(),
            steam: None,
            from: None,
            icon: IconRef::File(if o.exe.is_empty() { o.path.clone() } else { o.exe.clone() }),
            place: if o.exe.is_empty() { o.path.clone() } else { o.exe.clone() },
            cover: (!o.cover.is_empty()).then(|| format!("wall:{}", o.cover)),
            played: t.last,
            minutes: (t.secs.max(0) / 60) as u64,
            size: 0,
            ready: true,
            update: false,
            pinned: l.pinned.contains(&o.path),
            hidden: l.hidden.contains(&o.path),
        }
    });
    stores.chain(own).collect()
}
/// The game whose time is counted here while the program `exe` of the app `id` is in front. Steam counts its own.
pub fn counted(st: &State, id: &str, exe: &str) -> Option<String> {
    let own = st.cfg.library.own.iter().find(|g| !g.exe.is_empty() && g.exe.eq_ignore_ascii_case(exe)).map(|g| g.path.clone());
    let exe = exe.to_lowercase();
    let within = |place: &str| !place.is_empty() && exe.strip_prefix(&place.to_lowercase()).is_some_and(|r| r.starts_with('\\'));
    own.or_else(|| st.games.iter().flatten().find(|g| g.from != Launcher::Steam && (g.id == id || within(&g.place))).map(|g| g.id.clone()))
}
pub fn find(st: &State, key: &str) -> Option<Item> {
    all(st).into_iter().find(|i| i.key == key)
}
/// What is to be seen, in order: pinned, the others, and hidden ones if they are to be seen at all.
pub fn shown(st: &State, part: Part) -> Vec<Item> {
    let q = if part == Part::Every { String::new() } else { plain(st.draft(Field::Games).trim()) };
    let mut v = all(st);
    v.retain(|i| match part {
        Part::All | Part::Every => true,
        Part::Stores => i.from.is_some(),
        Part::Of(l) => i.from == Some(l),
        Part::Own => i.from.is_none(),
        Part::Pinned => i.pinned,
    });
    if part == Part::Pinned || part != Part::Every && v.iter().any(|i| i.pinned) {
        let apart = shelf(st);
        v.retain(|i| if part == Part::Pinned { apart } else { !(apart && i.pinned) });
    }
    v.retain(|i| (st.games_hidden || !i.hidden) && q.split_whitespace().all(|w| plain(&i.name).contains(w)));
    let (sort, back) = (st.cfg.library.sort, st.cfg.library.back);
    // First by name, then by what was chosen: those alike stay in the order of their names.
    v.sort_by_cached_key(|i| plain(&i.name));
    if sort == GameSort::Name && back {
        v.reverse();
    }
    v.sort_by_key(|i| {
        let most = match sort {
            GameSort::Recent => i.played,
            GameSort::Name => 0,
            GameSort::Hours => i.minutes as i64,
            GameSort::Size => i.size as i64,
        };
        (i.hidden, !i.pinned, if back { most } else { -most })
    });
    v
}

/// The window under the search: the panel of pinned games, if there is one, and the rest.
fn sides(st: &State, size: (f32, f32)) -> (Option<Rect>, Rect) {
    let mut a = rect(0.0, 0.0, size.0, size.1).inset(pad(), pad());
    a.cut_top(46.0);
    if !shelf(st) {
        return (None, a);
    }
    let w = shelf_width(st.cfg.library.shelf_w, size.0);
    let s = if st.cfg.library.shelf_left { a.cut_left(w) } else { a.cut_right(w) };
    if st.cfg.library.shelf_left {
        a.cut_left(PART);
    } else {
        a.cut_right(PART);
    }
    (Some(s), a)
}
/// Where the games in the panel of pinned ones are.
fn within(mut s: Rect) -> Rect {
    s = s.inset(IN, 0.0);
    s.cut_top(TOP);
    s.cut_bottom(IN);
    s
}
/// The rest, cut in two when it is to be: what scrolls as usual, and the games added by hand, which scroll by
/// themselves.
fn parts(st: &State, size: (f32, f32)) -> (Rect, Option<Rect>) {
    let mut a = sides(st, size).1;
    a.cut_top(TABS);
    let own = match st.cfg.library.split {
        _ if st.games_tab != Part::All => return (a, None),
        GameSplit::Together => return (a, None),
        GameSplit::Side => {
            let own = a.cut_right(((a.w - PART) * 0.4).floor());
            a.cut_right(PART);
            own
        }
        GameSplit::Stacked => {
            let own = a.cut_bottom(((a.h - PART) * 0.4).floor());
            a.cut_bottom(PART);
            own
        }
    };
    a.cut_top(HEAD);
    (a, Some(own))
}
/// What scrolls by itself, besides the main part: the games added by hand and the pinned ones. Where, and how far.
pub fn rolls(st: &State, size: (f32, f32)) -> Vec<(Part, Rect, f32)> {
    let own = parts(st, size).1.map(|mut r| {
        r.cut_top(HEAD);
        (Part::Own, r, usual(st))
    });
    let pinned = sides(st, size).0.map(|r| (Part::Pinned, within(r), small(st)));
    own.into_iter().chain(pinned).map(|(p, r, k)| (p, r, (height(k, &shown(st, p), r.w) - r.h).max(0.0))).collect()
}

/// What can be looked at by itself: the launchers that are here and switched on, and the games added by hand.
pub fn tabs(st: &State) -> Vec<(Part, &'static str)> {
    let l = &st.cfg.library;
    let has = |x: &Launcher| st.launchers.contains(x) || st.games.iter().flatten().any(|g| g.from == *x);
    let stores = Launcher::ALL.into_iter().filter(|x| l.launchers.contains(x) && has(x)).map(|x| (Part::Of(x), x.name()));
    std::iter::once((Part::All, tr("All"))).chain(stores).chain([(Part::Own, tr("My own"))]).collect()
}

fn columns(w: f32, least: f32) -> usize {
    (((w + GAP) / (least + GAP)) as usize).max(1)
}
fn cell(w: f32, least: f32) -> f32 {
    let n = columns(w, least) as f32;
    (w - GAP * (n - 1.0)) / n * 1.5 + NAME
}
fn height(k: Look, v: &[Item], w: f32) -> f32 {
    let rows = |n: usize| match k.view {
        GameView::Covers => n.div_ceil(columns(w, k.least)) as f32 * cell(w, k.least),
        GameView::List => n as f32 * ROW,
    };
    groups(k, v).iter().map(|(title, part)| if title.is_some() { PLATE } else { 0.0 } + rows(part.len())).sum()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Pinned,
    Rest,
    /// At least this many GB, up to the next of `STEPS`.
    From(u64),
    /// Nobody knows how big those added by hand are.
    Unknown,
    Hidden,
}
/// Where the groups by size begin, in GB.
const STEPS: [u64; 4] = [100, 50, 10, 0];

fn group(k: Look, i: &Item) -> Group {
    match () {
        _ if i.hidden => Group::Hidden,
        _ if !k.groups => Group::Rest,
        _ if i.pinned => Group::Pinned,
        _ if !k.sizes => Group::Rest,
        _ if i.size == 0 => Group::Unknown,
        _ => Group::From(STEPS.into_iter().find(|s| i.size >= s << 30).unwrap_or(0)),
    }
}
/// The games as they are divided, each part with its heading; a single part that would say nothing new has none.
fn groups(k: Look, v: &[Item]) -> Vec<(Option<String>, &[Item])> {
    let parts: Vec<_> = v.chunk_by(|a, b| group(k, a) == group(k, b)).map(|p| (group(k, &p[0]), p)).collect();
    let alone = parts.iter().filter(|p| p.0 != Group::Hidden).count() < 2;
    let title = |g| match g {
        Group::Hidden => Some(tr("Hidden").to_string()),
        Group::From(s) => Some(match STEPS.iter().position(|x| *x == s).unwrap_or(0) {
            0 => tr("Over {} GB").replace("{}", &s.to_string()),
            n if s == 0 => tr("Up to {} GB").replace("{}", &STEPS[n - 1].to_string()),
            n => format!("{s}–{} GB", STEPS[n - 1]),
        }),
        _ if alone => None,
        Group::Pinned => Some(tr("Pinned").into()),
        Group::Rest => Some(tr("Other games").into()),
        Group::Unknown => Some(tr("Size unknown").into()),
    };
    parts.into_iter().map(|(g, p)| (title(g), p)).collect()
}
/// The heading of a group: what is in it, how many and how much they take.
fn plate(ui: &Ui, mut r: Rect, title: &str, part: &[Item], sizes: bool) {
    let c = ui.c;
    r.cut_top(2.0);
    r.cut_bottom(10.0);
    ui.p.fill(r, 9.0, c.card);
    let mut r = r.inset(super::clear(12.0, 9.0, r.h), 0.0);
    let sum = part.iter().map(|i| i.size).sum::<u64>();
    let said = if sizes && sum > 0 { format!("{} · {}", part.len(), bytes(sum)) } else { part.len().to_string() };
    ui.right(&said, r.cut_right(ui.p.measure(&said, 12.0, 400).ceil() + 2.0), 12.0, 400, c.faint);
    ui.text(title, r, 12.5, 600, c.dim);
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let area = ui.p.area();
    let mut top = rect(pad(), pad(), area.w - 2.0 * pad(), 36.0);
    if st.game_rename.is_some() {
        ui.button(top.cut_right(110.0), None, tr("Done"), Kind::Primary, Act::Submit(Field::GameName));
        top.cut_right(8.0);
        ui.field(top, Field::GameName, tr("Name of the game"), Some(g::RENAME), 14.0);
    } else {
        let list = st.cfg.library.view == GameView::List;
        let (glyph, label, to) = if list { (g::TILES, tr("Show as covers"), GameView::Covers) } else { (g::LIST, tr("Show as a list"), GameView::List) };
        for (glyph, label, act) in [
            (g::SETTINGS, tr("Game settings"), Act::Open(What::Settings(Page::Games))),
            (g::SLIDERS, tr("Sorting and layout"), Act::Open(What::Menu(Menu::Games))),
            (glyph, label, Act::Set(std::rc::Rc::new(move |c: &mut Config| c.library.view = to))),
            (g::ADD, tr("Add a game…"), Act::GameAdd),
        ] {
            ui.icon_button(top.cut_right(36.0).center(34.0, 34.0), glyph, label, act).tip = Some(label.into());
        }
        top.cut_right(8.0);
        ui.field(top.cut_right(260.0f32.min(top.w * 0.6)), Field::Games, tr("Search games"), Some(g::SEARCH), 13.5);
        ui.text(tr("Games"), top, 17.0, 600, c.text);
    }

    let (pinned, rest) = sides(st, (area.w, area.h));
    if let Some(s) = pinned {
        apart(ui, s);
    }
    let row = rect(rest.x, rest.y, rest.w, 34.0);
    let list: Vec<_> = tabs(st).into_iter().map(|(p, t)| (t.to_string(), st.games_tab == p, Act::GamesTab(p))).collect();
    ui.segments(row, &list);
    let (a, own) = parts(st, (area.w, area.h));
    if let Some(own) = own {
        ui.text(tr("From launchers"), rect(a.x + 2.0, a.y - HEAD, a.w, HEAD - 6.0), 13.0, 600, c.dim);
        if st.cfg.library.split == GameSplit::Side {
            ui.p.fill(rect(own.x - PART / 2.0, own.y, 1.0, own.h), 0.0, c.line);
        } else {
            ui.p.fill(rect(own.x, own.y - PART / 2.0, own.w, 1.0), 0.0, c.line);
        }
        added(ui, own);
    }
    let part = if own.is_some() { Part::Stores } else { st.games_tab };
    let v = shown(st, part);
    if v.is_empty() {
        return nothing(ui, a, part);
    }
    ui.out.body = Some((a, height(usual(st), &v, a.w)));
}

/// The panel of pinned games.
fn apart(ui: &mut Ui, s: Rect) {
    let (st, c) = (ui.st, ui.c);
    let l = &st.cfg.library;
    ui.p.fill(s, 14.0, c.card);
    // The edge to pull, in the gap beside it.
    let gap = rect(if l.shelf_left { s.right() } else { s.x - PART }, s.y, PART, s.h);
    ui.p.fill(gap.center(4.0, 36.0), 2.0, c.faint);
    ui.spot(gap, tr("Width of the pinned games"), 0.0, Act::ResizeShelf).glow = None;

    let mut top = rect(s.x, s.y, s.w, TOP);
    let list = l.shelf_view == GameView::List;
    let (glyph, label, to) = if list { (g::TILES, tr("Show as covers"), GameView::Covers) } else { (g::LIST, tr("Show as a list"), GameView::List) };
    let button = top.cut_right(38.0).center(28.0, 28.0);
    let grip = ui.spot(top, tr("Pinned"), 0.0, Act::MoveShelf);
    grip.glow = None;
    grip.tip = Some(tr("Drag to the other side").into());
    ui.icon_button(button, glyph, label, Act::Set(std::rc::Rc::new(move |c: &mut Config| c.library.shelf_view = to))).tip = Some(label.into());
    top.cut_left(super::clear(IN, 14.0, s.h));
    ui.p.icon(g::GRIP, top.cut_left(14.0), 12.0, c.faint);
    top.cut_left(6.0);
    ui.text(tr("Pinned"), top, 13.0, 600, c.dim);

    let a = within(s);
    let mut v = shown(st, Part::Pinned);
    if v.is_empty() {
        return ui.center(tr("Nothing found"), rect(a.x, a.y, a.w, 40.0), 12.5, 400, c.faint);
    }
    // All of them are: no need to say so on each.
    v.iter_mut().for_each(|i| i.pinned = false);
    roll(ui, &v, a, small(st), st.shelf_down);
}

/// The part of the window with the games added by hand. A window has one part that scrolls by itself, so this one is
/// drawn as far down as the wheel has taken it.
fn added(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.text(tr("Added by you"), rect(a.x + 2.0, a.y, a.w, HEAD - 6.0), 13.0, 600, c.dim);
    a.cut_top(HEAD);
    let v = shown(st, Part::Own);
    if v.is_empty() {
        return nothing(ui, a, Part::Own);
    }
    roll(ui, &v, a, usual(st), st.games_down);
}
/// Games in a place of their own that the wheel has taken this far down.
fn roll(ui: &mut Ui, v: &[Item], a: Rect, k: Look, down: f32) {
    let c = ui.c;
    let far = (height(k, v, a.w) - a.h).max(0.0);
    let down = down.clamp(0.0, far);
    ui.p.clip(a);
    let first = ui.out.spots.len();
    games(ui, v, rect(a.x, a.y - down, a.w, 1e5), k);
    ui.p.unclip();
    // Nothing can be clicked where it does not show.
    let rest = ui.out.spots.split_off(first);
    ui.out.spots.extend(rest.into_iter().filter_map(|mut s| {
        let (y, b) = (s.r.y.max(a.y), s.r.bottom().min(a.bottom()));
        s.r = rect(s.r.x, y, s.r.w, b - y);
        (s.r.h > 1.0).then_some(s)
    }));
    if far > 0.0 {
        let h = (a.h * a.h / (a.h + far)).max(24.0);
        ui.p.fill(rect(a.right() + 3.0, a.y + (a.h - h) * down / far, 3.0, h), 1.5, c.faint);
    }
}

fn nothing(ui: &mut Ui, a: Rect, part: Part) {
    let st = ui.st;
    let q = st.draft(Field::Games).trim();
    if !q.is_empty() {
        return ui.empty(a, g::SEARCH, tr("Nothing found"), q);
    }
    match part {
        Part::Own => {
            ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::GAMEPAD, tr("Nothing added yet"), tr("Games from other stores, or any program"));
            ui.button(rect(a.cx() - 85.0, a.cy() + 26.0, 170.0, 32.0), None, tr("Add a game…"), Kind::Normal, Act::GameAdd);
        }
        _ if shelf(st)
            && shown(st, Part::Pinned).iter().any(|i| match part {
                Part::Stores => i.from.is_some(),
                Part::Of(l) => i.from == Some(l),
                _ => true,
            }) =>
        {
            ui.empty(a, g::PIN, tr("Everything here is pinned"), "")
        }
        _ if st.games.is_none() => ui.empty(a, g::GAMEPAD, tr("Looking…"), ""),
        _ => ui.empty(a, g::GAMEPAD, tr("No games yet"), tr("Games installed through this launcher show up here")),
    }
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let v = shown(st, if st.games_tab == Part::All && st.cfg.library.split != GameSplit::Together { Part::Stores } else { st.games_tab });
    let a = ui.p.area();
    games(ui, &v, a, usual(st));
}

/// The most covers on the island of pinned games.
const KEPT: usize = 8;
/// The games on that island, in the order they were pinned.
pub fn kept(st: &State) -> Vec<Item> {
    let mut v = all(st);
    v.retain(|i| i.pinned && !i.hidden);
    v.sort_by_key(|i| st.cfg.library.pinned.iter().position(|p| *p == i.key));
    v.truncate(KEPT);
    v
}
/// A cover on the bar: a click starts the game.
pub fn small_cover(ui: &mut Ui, i: &Item, r: Rect) {
    let t = over(ui.st, &i.key);
    place(ui, i, r.inset(-2.0, -2.0)).glow = None;
    let q = r.inset(-1.5 * t, -1.5 * t);
    picture(ui, i, q, 6.0);
    if t > 0.0 {
        ui.p.stroke(q, 6.0, 2.0, ui.c.accent.alpha(t));
    }
}
fn every() -> Look {
    Look { view: GameView::Covers, least: SMALL, groups: true, sizes: false }
}
const EVERY: f32 = 560.0;
/// The panel over that island: every game there is.
pub fn every_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let v = shown(st, Part::Every);
    let h = if v.is_empty() { 160.0 } else { height(every(), &v, EVERY - 2.0 * pad()) };
    (EVERY, (h + 2.0 * pad() + 40.0).min(620.0).min(ctx.h - 90.0))
}
pub fn draw_every(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(pad(), pad());
    let mut top = a.cut_top(32.0);
    a.cut_top(8.0);
    for (glyph, label, act) in [(g::SETTINGS, tr("Game settings"), Act::Open(What::Settings(Page::Games))), (g::SEARCH, tr("Search games"), Act::Open(What::Widget(Island::Games)))] {
        ui.icon_button(top.cut_right(34.0).center(32.0, 32.0), glyph, label, act).tip = Some(label.into());
    }
    ui.text(tr("All games"), top, 16.0, 600, c.text);
    let v = shown(st, Part::Every);
    if v.is_empty() {
        return nothing(ui, a, Part::All);
    }
    ui.out.body = Some((a, height(every(), &v, a.w)));
}
pub fn every_body(ui: &mut Ui) {
    let v = shown(ui.st, Part::Every);
    let a = ui.p.area();
    games(ui, &v, a, every());
}

fn games(ui: &mut Ui, v: &[Item], mut a: Rect, k: Look) {
    for (title, part) in groups(k, v) {
        if let Some(t) = title {
            plate(ui, a.cut_top(PLATE), &t, part, k.sizes);
        }
        match k.view {
            GameView::Covers => {
                let (n, h) = (columns(a.w, k.least), cell(a.w, k.least));
                for row in part.chunks(n) {
                    for (i, r) in row.iter().zip(a.cut_top(h).columns(n, GAP)) {
                        cover(ui, i, r, (a.x, a.w), k.sizes);
                    }
                }
            }
            GameView::List => part.iter().for_each(|i| line(ui, i, a.cut_top(ROW), k.sizes)),
        }
    }
}

/// `12 min`, `7.5 h`, `288 h`, as Steam has it.
fn hours(minutes: u64) -> String {
    match minutes {
        0 => String::new(),
        1..=59 => format!("{minutes} {}", unit("min")),
        60..=5999 if minutes % 60 >= 6 => {
            let s = format!("{}.{}", minutes / 60, minutes % 60 / 6);
            format!("{} {}", if smooth_core::i18n::comma() { s.replace('.', ",") } else { s }, unit("h"))
        }
        _ => format!("{} {}", minutes / 60, unit("h")),
    }
}

/// The size on disk; nothing when it is not known.
fn weight(i: &Item) -> String {
    if i.size > 0 {
        bytes(i.size)
    } else {
        String::new()
    }
}

/// Its place answers the pointer; says what cannot be seen from the picture alone.
fn place<'u>(ui: &'u mut Ui, i: &Item, r: Rect) -> &'u mut crate::ui::Spot {
    let mut said = i.name.clone();
    if !i.ready {
        said += &format!(", {}", tr("not downloaded yet"));
    } else if i.update {
        said += &format!(", {}", tr("has an update"));
    }
    let s = ui.spot(r, &said, 12.0, Act::App(i.id.clone()));
    s.alt = Act::Open(What::Menu(Menu::Game(i.key.clone())));
    s.detail = hours(i.minutes);
    s.tip = Some(format!("{TIP}{}", i.key));
    s
}
/// What the tooltip of a game starts with; the rest is what the settings know the game by.
pub const TIP: &str = "game:";
pub fn tipped<'a>(st: &State, tip: &'a str) -> Option<(&'a str, Item)> {
    let key = tip.strip_prefix(TIP)?;
    Some((key, find(st, key)?))
}
const TIP_W: f32 = 348.0;
const TIP_IN: f32 = 12.0;
const TIP_COVER: (f32, f32) = (76.0, 114.0);
const TIP_TEXT: f32 = TIP_W - TIP_IN * 3.0 - TIP_COVER.0;
const TIP_LINE: f32 = 22.0;
/// The sign of a line, and the gap after it.
const TIP_SIGN: f32 = 22.0;

/// Where it is, short enough for three lines: the ends of a path say the most.
fn whereabouts(place: &str) -> String {
    let n = place.chars().count();
    if n <= 100 {
        return place.into();
    }
    let (a, b): (String, String) = (place.chars().take(40).collect(), place.chars().skip(n - 58).collect());
    format!("{a}…{b}")
}
/// The day a game was started last, with the year only when it is another one.
fn last_day(utc: i64, today: i64) -> String {
    use smooth_core::date::{Date, DAY};
    if utc <= 0 {
        return String::new();
    }
    let (day, now) = (Date::from_days(utc.div_euclid(DAY)), Date::from_days(today.div_euclid(DAY)));
    match now.days() - day.days() {
        i64::MIN..=0 => tr("Today").into(),
        1 => tr("Yesterday").into(),
        _ if day.y == now.y => smooth_core::i18n::day_month(day),
        _ => format!("{} {}", smooth_core::i18n::day_month(day), day.y),
    }
}
/// The same in little room, after something else.
fn last_short(utc: i64, today: i64) -> String {
    use smooth_core::date::{Date, DAY};
    if utc <= 0 {
        return String::new();
    }
    let (day, now) = (Date::from_days(utc.div_euclid(DAY)), Date::from_days(today.div_euclid(DAY)));
    match now.days() - day.days() {
        i64::MIN..=1 => last_day(utc, today).to_lowercase(),
        _ => smooth_core::i18n::day_short(day, now),
    }
}
/// What stands under the name of a cover: the size when they are sorted by it, else the hours, and with those
/// played last in front also when that was. Without room for both the day stays, as they are in its order.
fn below(ui: &Ui, i: &Item, w: f32, sizes: bool) -> String {
    if sizes {
        return weight(i);
    }
    let h = hours(i.minutes);
    if ui.st.cfg.library.sort != GameSort::Recent || i.played <= 0 {
        return h;
    }
    let day = last_short(smooth_platform::util::to_local(i.played), smooth_platform::util::local_now());
    let both = format!("{h} · {day}");
    if !h.is_empty() && ui.p.shared().measure(&both, 11.0, 400, None).0 <= w {
        both
    } else {
        smooth_core::i18n::capital(&day)
    }
}
/// The lines under the name: hours, the last start, size, and what is still to be downloaded. What is not known is left out.
fn facts(i: &Item) -> Vec<(char, String)> {
    let state = if !i.ready {
        tr("not downloaded yet")
    } else if i.update {
        tr("has an update")
    } else {
        ""
    };
    let last = if i.played > 0 { smooth_platform::util::to_local(i.played) } else { 0 };
    let last = last_day(last, smooth_platform::util::local_now());
    let last = if last.is_empty() { last } else { format!("{}: {last}", tr("Last played")) };
    let all = [(g::CLOCK, hours(i.minutes)), (g::CALENDAR, last), (g::DISK, weight(i)), (g::DOWNLOAD, state.to_string())];
    all.into_iter().filter(|l| !l.1.is_empty()).collect()
}
fn path_height(sh: &smooth_compose::painter::Shared, i: &Item) -> f32 {
    if i.place.is_empty() {
        0.0
    } else {
        sh.measure(&whereabouts(&i.place), 11.5, 400, Some(TIP_TEXT - TIP_SIGN)).1.ceil() + 4.0
    }
}
pub fn tip_size(sh: &smooth_compose::painter::Shared, i: &Item) -> (f32, f32) {
    let text = 24.0 + facts(i).len() as f32 * TIP_LINE + path_height(sh, i);
    (TIP_W, text.max(TIP_COVER.1) + TIP_IN * 2.0)
}
/// A closer look at the game under the pointer.
pub fn draw_tip(ui: &mut Ui, i: &Item) {
    let c = ui.c;
    let mut a = ui.p.area().inset(TIP_IN, TIP_IN);
    let left = a.cut_left(TIP_COVER.0);
    picture(ui, i, rect(left.x, left.y, TIP_COVER.0, TIP_COVER.1), 8.0);
    a.cut_left(TIP_IN);
    ui.text(&i.name, a.cut_top(24.0), 13.5, 600, c.text);
    for (glyph, text) in facts(i) {
        let mut r = a.cut_top(TIP_LINE);
        ui.p.icon(glyph, r.cut_left(14.0), 13.0, c.dim);
        r.cut_left(TIP_SIGN - 14.0);
        ui.text(&text, r, 12.5, 400, c.text);
    }
    if !i.place.is_empty() {
        a.cut_top(4.0);
        let sign = a.cut_left(TIP_SIGN);
        ui.p.icon(g::FOLDER, rect(sign.x, sign.y, 14.0, 16.0), 13.0, c.dim);
        ui.para(&whereabouts(&i.place), a, 11.5, c.dim);
    }
}
fn picture(ui: &Ui, i: &Item, q: Rect, radius: f32) {
    use smooth_compose::painter::{round, with_round};
    // As a pill a small cover would lose its corners, and with them what tells it from others.
    let k = if q.w < 40.0 { round().min(1.4) } else { round() };
    with_round(k, || pictured(ui, i, q, radius));
}
fn pictured(ui: &Ui, i: &Item, q: Rect, radius: f32) {
    let faint = if i.ready && !i.hidden { 1.0 } else { 0.35 };
    ui.p.fill(q, radius, ui.c.card);
    match i.cover.as_ref().and_then(|k| ui.st.icon(k)) {
        Some(b) => ui.p.image(&b, q, radius, faint),
        None => {
            let s = (q.w * 0.5).clamp(22.0, 56.0);
            ui.picture(&i.icon, q.center(s, s));
        }
    }
    ui.p.stroke(q, radius, 1.0, ui.c.line);
}
/// How far a game has come forward under the pointer, 0 to 1.
fn over(st: &State, key: &str) -> f32 {
    let t = if st.look.animations { st.game_since.map_or(1.0, |t| (t.elapsed().as_secs_f32() / 0.16).min(1.0)) } else { 1.0 };
    let t = 1.0 - (1.0 - t).powi(3);
    match () {
        _ if st.game_over.as_deref() == Some(key) => t,
        _ if st.game_was.as_deref() == Some(key) => 1.0 - t,
        _ => 0.0,
    }
}
/// The sign that a click starts it, or has it downloaded, over its picture.
fn go_sign(ui: &Ui, i: &Item, q: Rect, size: f32, t: f32) {
    let s = size * (0.7 + 0.3 * t);
    let b = q.center(s, s);
    ui.p.fill(b, s / 2.0, ui.c.accent.alpha(t));
    ui.p.icon(if i.ready { g::PLAY } else { g::DOWNLOAD }, b, s * 0.42, ui.c.on_accent.alpha(t));
}
fn cover(ui: &mut Ui, i: &Item, r: Rect, (left, wide): (f32, f32), sizes: bool) {
    let c = ui.c;
    let q = rect(r.x, r.y, r.w, r.h - NAME);
    place(ui, i, rect(r.x, r.y, r.w, r.h - 8.0)).glow = None;
    if !ui.p.sees(r) {
        return;
    }
    let t = over(ui.st, &i.key);
    // It grows into the gaps around it, down more than up: above the first row there is no room.
    // Those at the sides grow inwards, where they are not cut off.
    let (from, to) = (r.x - left, r.right() - left);
    let near = rect(
        q.x - if from < 1.0 {
            0.0
        } else if to > wide - 1.0 {
            8.0 * t
        } else {
            4.0 * t
        },
        q.y,
        q.w + 8.0 * t,
        q.h + 6.0 * t,
    );
    picture(ui, i, near, 10.0);
    if t > 0.0 {
        ui.p.fill(near, 10.0, smooth_core::color::rgb(0).alpha(0.38 * t));
        go_sign(ui, i, near, 46.0, t);
        ui.p.stroke(near, 10.0, 2.0, c.accent.alpha(t));
    }
    // Clear of the bend of the cover.
    let side = super::clear(6.0, 10.0, near.h);
    let badge = |x: f32, glyph: char| {
        let b = rect(x, near.y + side, 22.0, 22.0);
        ui.p.fill(b, 11.0, c.accent);
        ui.p.icon(glyph, b, 11.0, c.on_accent);
    };
    if i.pinned {
        badge(near.x + side, g::PIN);
    }
    if i.update || !i.ready {
        badge(near.right() - side - 22.0, g::DOWNLOAD);
    }
    ui.center(&i.name, rect(r.x, q.bottom() + 5.0 + 4.0 * t, r.w, 18.0), 12.0, 400, if i.ready { c.text } else { c.faint });
    ui.center(&below(ui, i, r.w, sizes), rect(r.x, q.bottom() + 22.0 + 4.0 * t, r.w, 16.0), 11.0, 400, c.faint);
}
fn line(ui: &mut Ui, i: &Item, r: Rect, sizes: bool) {
    let (st, c) = (ui.st, ui.c);
    let q = r.inset(0.0, 1.0);
    place(ui, i, q);
    if !ui.p.sees(q) {
        return;
    }
    let mut r = q.inset(6.0, 0.0);
    let thumb = r.cut_left(28.0).center(28.0, 42.0);
    picture(ui, i, thumb, 5.0);
    let t = over(st, &i.key);
    if t > 0.0 {
        ui.p.fill(thumb, 5.0, smooth_core::color::rgb(0).alpha(0.38 * t));
        go_sign(ui, i, thumb, 22.0, t);
    }
    r.cut_left(12.0);
    // What they are sorted by, the size or else the hours, stays when there is less room.
    let (main, other) = if sizes { (weight(i), hours(i.minutes)) } else { (hours(i.minutes), weight(i)) };
    if r.w > 460.0 {
        ui.right(&other, r.cut_right(74.0), 12.0, 400, c.faint);
        ui.right(&if i.played > 0 { super::home::ago(st, i.played) } else { String::new() }, r.cut_right(92.0), 12.0, 400, c.faint);
    }
    // In a narrow panel it goes under the name.
    let narrow = r.w < 260.0 && !main.is_empty();
    if !narrow && !main.is_empty() {
        ui.right(&main, r.cut_right(74.0), 12.5, 400, c.dim);
        r.cut_right(8.0);
    }
    for (on, glyph) in [(i.update || !i.ready, g::DOWNLOAD), (i.pinned, g::PIN)] {
        if on {
            ui.p.icon(glyph, r.cut_right(20.0), 12.0, c.accent);
        }
    }
    if narrow {
        ui.text(&main, rect(r.x, r.cy() + 1.0, r.w, 16.0), 11.5, 400, c.faint);
        r = rect(r.x, r.cy() - 18.0, r.w, 18.0);
    }
    ui.text(&i.name, r, 13.5, 400, if i.ready { c.text } else { c.faint });
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::OwnGame;
    use smooth_core::edit::TextBox;
    use smooth_platform::apps::Game;

    fn example() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        let game = |n: u8, played, minutes, size| Game {
            id: format!("steam://rungameid/{n}"),
            app: n.to_string(),
            name: format!("Game {}", (b'a' + n) as char),
            played,
            minutes,
            size,
            ready: true,
            ..Default::default()
        };
        st.games = Some(vec![game(1, 0, 900, 5), game(2, 50, 10, 7), game(3, 70, 0, 6)]);
        st.cfg.library.own = vec![OwnGame { path: r"D:\own.exe".into(), exe: r"D:\own.exe".into(), name: "Game own".into(), cover: String::new() }];
        st.game_times.insert(r"D:\own.exe".into(), smooth_core::store::Played { secs: 36_000, last: 60 });
        st
    }
    fn names(st: &State, p: Part) -> String {
        shown(st, p).iter().map(|i| i.name[5..].to_string()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn games_are_sorted_pinned_hidden_and_found() {
        let mut st = example();
        assert_eq!(names(&st, Part::All), "d own c b");
        for (by, want) in [(GameSort::Name, "b c d own"), (GameSort::Hours, "b own c d"), (GameSort::Size, "c d b own")] {
            st.cfg.library.sort = by;
            assert_eq!(names(&st, Part::All), want, "{by:?}");
        }
        // The other way round; those pinned stay in front whichever way it is.
        for (by, want) in [(GameSort::Name, "own d c b"), (GameSort::Hours, "d c own b"), (GameSort::Size, "own b d c")] {
            (st.cfg.library.sort, st.cfg.library.back) = (by, true);
            assert_eq!(names(&st, Part::All), want, "{by:?} back");
        }
        st.cfg.library.back = false;
        assert_eq!((names(&st, Part::Stores).as_str(), names(&st, Part::Own).as_str()), ("c d b", "own"));
        st.cfg.library.shelf = false;
        st.cfg.library.pinned = vec![r"D:\own.exe".into()];
        st.cfg.library.hidden = vec!["steam://rungameid/2".into()];
        assert_eq!(names(&st, Part::All), "own d b");
        st.games_hidden = true;
        assert_eq!(names(&st, Part::All), "own d b c");
        st.drafts.insert(Field::Games, TextBox::new("GAME C"));
        assert_eq!(names(&st, Part::All), "c");
    }
    #[test]
    fn launchers_are_shown_when_switched_on() {
        let mut st = example();
        let gog = Game { from: Launcher::Gog, id: r"C:\menu\e.lnk".into(), name: "Game e".into(), place: r"A:\E".into(), ready: true, ..Default::default() };
        st.games.as_mut().unwrap().push(gog);
        let parts = |st: &State| tabs(st).into_iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!(parts(&st), [Part::All, Part::Of(Launcher::Steam), Part::Own]);
        assert!(!names(&st, Part::All).contains('e'));
        st.cfg.library.launchers.push(Launcher::Gog);
        assert_eq!(parts(&st), [Part::All, Part::Of(Launcher::Steam), Part::Of(Launcher::Gog), Part::Own]);
        assert_eq!(names(&st, Part::Of(Launcher::Gog)), "e");
        // Its time is counted by the folder it is in, that of Steam is not.
        assert_eq!(counted(&st, "x", r"a:\e\bin\e.exe").as_deref(), Some(r"C:\menu\e.lnk"));
        assert_eq!(counted(&st, "x", r"A:\Else\e.exe"), None);
        assert_eq!(counted(&st, "x", r"d:\OWN.exe").as_deref(), Some(r"D:\own.exe"));
        assert_eq!(counted(&st, "steam://rungameid/1", r"C:\b.exe"), None);
    }
    #[test]
    fn pinned_games_stand_apart() {
        let mut st = example();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0, loose: false, slim: 0.0 };
        // Without any there is no panel.
        let plain = size(&st, ctx);
        assert!(sides(&st, plain).0.is_none() && rolls(&st, plain).is_empty());
        st.cfg.library.pinned = vec!["steam://rungameid/1".into()];
        assert_eq!((names(&st, Part::Pinned).as_str(), names(&st, Part::All).as_str()), ("b", "d own c"));
        assert_eq!(first(&st).as_deref(), Some("steam://rungameid/1"));
        let all = size(&st, ctx);
        assert!(all.0 > plain.0);
        for (left, w) in [(false, 140.0), (true, 252.0), (false, 5000.0), (true, 5000.0)] {
            (st.cfg.library.shelf_left, st.cfg.library.shelf_w) = (left, w);
            let (s, rest) = sides(&st, all);
            let s = s.unwrap();
            assert!(if left { s.right() < rest.x } else { rest.right() < s.x }, "{left} {w}");
            assert!(rest.w >= REST && s.w >= 140.0 && s.x >= pad() && s.right() <= all.0 - pad());
            assert_eq!(rolls(&st, all)[0].0, Part::Pinned);
        }
        // Two covers side by side at first, three when it is pulled wider.
        assert_eq!([252.0, 340.0].map(|w| columns(w - 2.0 * IN, SMALL)), [2, 3]);
        // Switched off, they come first among the others again.
        st.cfg.library.shelf = false;
        assert_eq!((names(&st, Part::Pinned).as_str(), names(&st, Part::All).as_str()), ("", "b d own c"));
    }
    #[test]
    fn the_island_keeps_the_pinned_ones() {
        let mut st = example();
        assert!(kept(&st).is_empty());
        st.cfg.library.pinned = vec!["steam://rungameid/3".into(), "gone".into(), r"D:\own.exe".into(), "steam://rungameid/1".into()];
        st.cfg.library.hidden = vec!["steam://rungameid/1".into()];
        let on = kept(&st).iter().map(|i| i.name[5..].to_string()).collect::<Vec<_>>();
        assert_eq!(on, ["d", "own"], "as they were pinned");
        // Its panel has all of them, whatever is typed in the window or stands apart there.
        st.drafts.insert(Field::Games, TextBox::new("game c"));
        assert_eq!(names(&st, Part::Every), "d own c");
    }
    #[test]
    fn games_are_grouped() {
        let mut st = example();
        for (g, gb) in st.games.as_mut().unwrap().iter_mut().zip([120, 50, 3]) {
            g.size = gb << 30;
        }
        let parts = |st: &State| {
            let v = shown(st, Part::All);
            let k = usual(st);
            let all: Vec<_> = groups(k, &v).into_iter().map(|(t, p)| (t, p.len())).collect();
            let rows = all.iter().map(|g| g.1.div_ceil(columns(648.0, COVER))).sum::<usize>() as f32;
            let plates = all.iter().filter(|g| g.0.is_some()).count() as f32;
            assert!((height(k, &v, 648.0) - rows * cell(648.0, COVER) - plates * PLATE).abs() < 0.1);
            all
        };
        let t = |s: &str| Some(s.to_string());
        assert_eq!(parts(&st), [(None, 4)]);
        st.cfg.library.sort = GameSort::Size;
        let (over, upto) = (t(&tr("Over {} GB").replace("{}", "100")), t(&tr("Up to {} GB").replace("{}", "10")));
        assert_eq!(parts(&st), [(over.clone(), 1), (t("50–100 GB"), 1), (upto.clone(), 1), (t(tr("Size unknown")), 1)]);
        st.cfg.library.back = true;
        assert_eq!(parts(&st), [(t(tr("Size unknown")), 1), (upto, 1), (t("50–100 GB"), 1), (over, 1)]);
        // Pinned ones among the others, not in a panel of their own.
        st.cfg.library.shelf = false;
        st.cfg.library.sort = GameSort::Name;
        st.cfg.library.pinned = vec!["steam://rungameid/1".into()];
        st.cfg.library.hidden = vec!["steam://rungameid/2".into()];
        st.games_hidden = true;
        assert_eq!(parts(&st), [(t(tr("Pinned")), 1), (t(tr("Other games")), 2), (t(tr("Hidden")), 1)]);
    }
    #[test]
    fn the_window_is_cut_in_two() {
        let mut st = example();
        assert!(rolls(&st, (680.0, 620.0)).is_empty());
        for split in [GameSplit::Side, GameSplit::Stacked] {
            st.cfg.library.split = split;
            let all = size(&st, Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0, loose: false, slim: 0.0 });
            let (a, own) = parts(&st, all);
            let own = own.unwrap();
            assert!(a.right() < own.x || a.bottom() < own.y, "{split:?}");
            assert_eq!(rolls(&st, all)[0].2, 0.0, "one row needs no scrolling");
        }
    }
    #[test]
    fn a_tip_says_what_is_known() {
        let mut st = example();
        let (key, i) = tipped(&st, "game:steam://rungameid/1").unwrap();
        assert_eq!((key, i.name.as_str()), ("steam://rungameid/1", "Game b"));
        assert_eq!(facts(&i).iter().map(|f| f.0).collect::<Vec<_>>(), [g::CLOCK, g::DISK]);
        // Never played, and nobody knows how big it is.
        st.games.as_mut().unwrap()[0] = Game { id: "x".into(), name: "Game x".into(), ready: true, ..Default::default() };
        assert!(facts(&tipped(&st, "game:x").unwrap().1).is_empty());
        assert!(tipped(&st, "game:gone").is_none() && tipped(&st, "Game b").is_none());
        let far = whereabouts(&format!(r"D:\{}\game.exe", "я".repeat(300)));
        assert!(far.chars().count() == 99 && far.starts_with(r"D:\") && far.ends_with(r"\game.exe"));
    }
    #[test]
    fn the_last_start_has_a_year_only_when_it_is_another() {
        let day = |y, m, d| smooth_core::date::Date::new(y, m, d).days() * smooth_core::date::DAY + 3600;
        let now = day(2026, 12, 28);
        assert_eq!(last_day(0, now), "");
        assert_eq!([last_day(now - 60, now), last_day(day(2026, 12, 27), now)], ["Today", "Yesterday"]);
        assert!(last_day(day(2026, 5, 14), now).contains("14") && !last_day(day(2026, 5, 14), now).contains("2026"));
        assert!(last_day(day(2024, 5, 14), now).contains("2024"));
        assert_eq!([last_short(0, now), last_short(now - 60, now), last_short(day(2026, 12, 27), now)], ["", "today", "yesterday"]);
        assert_eq!([last_short(day(2026, 11, 1), now), last_short(day(2024, 9, 4), now)], ["Nov 1", "Sep 2024"]);
    }
    #[test]
    fn hours_are_short() {
        let n = |m| hours(m).split(' ').next().unwrap().replace(',', ".");
        assert_eq!([0, 5, 60, 65, 450, 17327].map(n), ["", "5", "1", "1", "7.5", "288"]);
    }
}
