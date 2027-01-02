//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::{Config, Island};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
    /// Independent settings use a trailing switch. ONE marks mutually exclusive choices.
    on: Option<bool>,
}
/// A line of a menu, and the room around all of them, as airy as the user wants.
fn row() -> f32 {
    super::room(34.0)
}
fn pad() -> f32 {
    super::room(8.0)
}
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// One of several to choose from.
const ONE: char = '\u{2}';
/// Marks the small heading of a group.
const CAPTION: char = '\u{1}';
const CAPTION_H: f32 = 26.0;
/// Marks the place of the icons to choose from, four in a line.
const ICONS: char = '\u{4}';
/// Marks a line of colours for a note on the bar.
const COLORS: char = '\u{5}';
const TILE: f32 = 44.0;
const NO_ICON: char = '\0';
const SWITCH_WIDTH: f32 = 32.;
const SWITCH_GAP: f32 = 12.;

impl Item {
    fn switch(&self) -> Option<bool> {
        self.on.filter(|_| self.glyph != ONE)
    }
    fn leading(&self) -> f32 {
        if matches!(self.glyph, NO_ICON | QUESTION) {
            0.
        } else {
            28.
        }
    }
    fn trailing(&self) -> f32 {
        if self.switch().is_some() {
            SWITCH_WIDTH + SWITCH_GAP
        } else {
            0.
        }
    }
}
fn toggle(glyph: char, label: &str, on: bool, act: Act) -> Option<Item> {
    Some(Item { glyph, label: label.into(), act, bad: false, on: Some(on) })
}

fn height(i: &Option<Item>) -> f32 {
    match i {
        None => pad(),
        Some(i) if i.glyph == CAPTION => CAPTION_H,
        Some(i) if i.glyph == ICONS => 3.0 * TILE,
        Some(_) => row(),
    }
}

/// Keep the bottom commands reachable on short displays without changing the density preference.
fn system_row(m: &Menu, items: &[Option<Item>], available: f32) -> f32 {
    if !matches!(m, Menu::StartButton | Menu::Part(MenuPart::Tools | MenuPart::Panel | MenuPart::Logs | MenuPart::Terminals | MenuPart::Power)) {
        return row();
    }
    let count = items.iter().flatten().filter(|i| i.glyph != CAPTION).count().max(1) as f32;
    let overflow = (items.iter().map(height).sum::<f32>() - available).max(0.);
    (row() - overflow / count).max(24.).min(row())
}

fn line_height(i: &Option<Item>, line: f32) -> f32 {
    match i {
        Some(i) if !matches!(i.glyph, CAPTION | ICONS) => line,
        _ => height(i),
    }
}

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
/// The programs that set up the graphics card, those that are installed: what to call them and their ids.
fn graphics(st: &State) -> Vec<(&'static str, String)> {
    // Known by their id, or by a name for the versions that Windows lists under another id.
    const ALL: [(&str, &str, &[&str]); 6] = [
        ("NVIDIA App", "com.nvidia.nvapp", &["nvidia app"]),
        ("NVIDIA Control Panel", "nvidiacorp.nvidiacontrolpanel", &["nvidia control panel", "панель управления nvidia"]),
        ("GeForce Experience", "geforce experience", &["geforce experience"]),
        ("AMD Software", "cneventwindowclass", &["amd software", "amd radeon software"]),
        ("Intel Graphics Software", "intelgraphicssoftware", &["intel graphics software", "intel® graphics software"]),
        ("Intel Graphics Command Center", "intelgraphicsexperience", &["intel® graphics command center", "intel graphics command center"]),
    ];
    let of = |id: &str, names: &[&str]| {
        let by_id = st.apps.iter().find(|a| a.id.to_lowercase().contains(id));
        by_id.or_else(|| st.apps.iter().find(|a| names.iter().any(|n| a.name.to_lowercase().starts_with(n)))).map(|a| a.id.clone())
    };
    ALL.iter().filter_map(|(name, id, names)| Some((*name, of(id, names)?))).collect()
}
/// A language by its own name; the choice of Windows says which one that is.
pub fn language(st: &State, l: smooth_core::config::Lang) -> String {
    let name = smooth_core::i18n::name(l.id(st.look.lang));
    if l == Default::default() {
        format!("{}: {name}", tr("Like Windows"))
    } else {
        name.into()
    }
}
/// The islands of a part of the menu.
fn islands(p: MenuPart) -> &'static [Island] {
    use Island::*;
    match p {
        MenuPart::Computer => &[System, Cpu, Memory, Disk, Network, Clean],
        MenuPart::Facts => &[Weather, Air, Charge, Ai, Github, ScreenTime],
        MenuPart::Handy => &[Pill, Layout, Clip, Games, Shelf, Calculator, Snip, Maps, Wallpaper, Timer, Alarm],
        _ => &[],
    }
}
/// Keep the two Windows shells available even without the Terminal app alias.
fn windows_terminal() -> Option<String> {
    let alias = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WindowsApps\wt.exe");
    std::fs::symlink_metadata(&alias).ok().map(|_| alias.to_string_lossy().into_owned())
}

fn system_file(name: &str) -> String {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    std::path::PathBuf::from(root).join("System32").join(name).to_string_lossy().into_owned()
}

fn terminals(wt: Option<String>) -> Vec<Option<Item>> {
    let mut rows = Vec::new();
    let shells = [
        ("Windows Terminal", tr("Terminal (administrator)"), wt),
        ("PowerShell", tr("PowerShell (administrator)"), Some(system_file(r"WindowsPowerShell\v1.0\powershell.exe"))),
        (tr("Command Prompt"), tr("Command Prompt (administrator)"), Some(system_file("cmd.exe"))),
    ];
    for admin in [false, true] {
        if admin {
            rows.push(None);
        }
        for (name, elevated, path) in &shells {
            let Some(path) = path else { continue };
            let (glyph, label, act) = if admin { (g::SHIELD, *elevated, Act::Admin(path.clone())) } else { (g::TERMINAL, *name, Act::Url(path.clone())) };
            rows.push(Some(Item { glyph, label: label.into(), act, bad: false, on: None }));
        }
    }
    rows
}

fn part_name(p: MenuPart) -> &'static str {
    match p {
        MenuPart::Computer => tr("Computer"),
        MenuPart::Facts => tr("Information"),
        MenuPart::Handy => tr("At hand"),
        MenuPart::Graphics => tr("Graphics card"),
        MenuPart::Tools => tr("Tools"),
        MenuPart::Logs => tr("Logs"),
        MenuPart::Terminals => tr("Terminals"),
        MenuPart::Panel => tr("Bar"),
        MenuPart::Power => tr("Power"),
        MenuPart::Screens(_) => tr("Screen"),
        MenuPart::GameIcon => tr("Icon"),
    }
}
/// What opens a second list, and how many of its islands are on the bar.
fn leads(st: &State, act: &Act) -> Option<String> {
    let Act::Open(What::Menu(Menu::Part(p))) = act else { return None };
    if let MenuPart::Screens(i) = p {
        let d = st.cfg.bar.home(*i).and_then(|h| st.displays.iter().find(|d| d.key == h));
        let main = st.displays.iter().find(|d| d.primary).filter(|_| !st.cfg.bar.all_screens);
        return Some(d.or(main).map_or(tr("On all screens").into(), |d| screen_name(st, d)));
    }
    let all = islands(*p);
    let on = all.iter().filter(|i| st.cfg.bar.order.contains(i)).count();
    Some(if all.is_empty() { String::new() } else { format!("{on}/{}", all.len()) })
}
/// A screen in a few words: the first ones of its name.
fn screen_name(st: &State, d: &smooth_platform::power::Display) -> String {
    let n = st.displays.iter().position(|x| x == d).unwrap_or(0) + 1;
    if d.name.is_empty() {
        format!("{} {n}", tr("Screen"))
    } else {
        d.name.chars().take(22).collect()
    }
}
/// The line that takes apart all that was put together with an island.
fn apart(st: &State, i: Island) -> Option<Item> {
    let host = st.cfg.bar.host(i).unwrap_or(i);
    Some(Item { glyph: g::CUT, label: tr("Take the whole island apart").into(), act: Act::Set(std::rc::Rc::new(move |c: &mut Config| c.bar.take_apart(host))), bad: false, on: None })
}
/// What any island can be told: which screens it is on, and to hide until its edge is touched.
fn about(st: &State, monitor: isize, i: Island) -> Vec<Option<Item>> {
    use std::rc::Rc;
    let mut v = vec![];
    let b = &st.cfg.bar;
    let all = b.members(b.host(i).unwrap_or(i)).len();
    if all > 1 {
        v.push(Some(Item { glyph: g::POPOUT, label: tr("Detach").into(), act: Act::Set(Rc::new(move |c: &mut Config| c.bar.pull(i))), bad: false, on: None }));
    }
    // Of two, one that goes leaves the other by itself.
    if all > 2 {
        v.push(apart(st, i));
    }
    // One inside another goes where that goes.
    if st.can_move(i) && b.host(i).is_none() {
        v.push(Some(Item { glyph: g::SCREEN, label: tr("Screen").into(), act: Act::Open(What::Menu(Menu::Part(MenuPart::Screens(i)))), bad: false, on: None }));
    }
    let (nook, away) = (st.cfg.bar.nook(i), st.tucked_on(monitor));
    let (key, keys, on) = (st.screen_key(monitor).to_string(), st.bar_keys(), away.contains(&nook));
    let act = Act::Set(Rc::new(move |c: &mut Config| c.bar.tuck(&key, &keys, nook, !on)));
    v.push(Some(Item { glyph: g::HIDE, label: tr("Hide until the edge is touched").into(), act, bad: false, on: Some(on) }));
    v
}
/// The line that puts a divider in front of a program in the row, or takes it away. The first one has nothing before it.
fn divider(st: &State, monitor: isize, id: &str) -> Option<Option<Item>> {
    st.tasks_on(monitor).iter().skip(1).any(|t| t.id == id).then(|| {
        let (on, id) = (st.cfg.bar.breaks.iter().any(|b| b == id), id.to_string());
        Some(Item { glyph: g::GRIP, label: tr("Divider before it").into(), act: Act::Set(std::rc::Rc::new(move |c: &mut Config| c.bar.split(&id, !on))), bad: false, on: Some(on) })
    })
}
/// Whether a line opens a list of its own.
pub fn opens_list(act: &Act) -> bool {
    matches!(act, Act::Open(What::Menu(Menu::Part(_))))
}
/// Whether this goes back to the first list.
fn returns(m: &Menu, act: &Act) -> bool {
    matches!((m, act), (Menu::Part(_), Act::Open(What::Menu(Menu::Bar | Menu::StartButton | Menu::Isle(_) | Menu::Charge | Menu::Clip))))
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false, on: None });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true, on: None });
    match m {
        Menu::App(id) if id == SETTINGS => {
            let mut v = vec![i(g::WINDOW, if st.settings_shown { tr("Put away") } else { tr("Open") }, Act::App(id.clone())), None];
            v.push(if st.pins().contains(id) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.extend(divider(st, monitor, id));
            if st.settings_at.is_some() {
                v.extend([None, i(g::CLOSE, tr("Close"), Act::CloseApp(id.clone()))]);
            }
            v
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if let Some(j) = st.jumps.get(id) {
                let caption = |t: &str| Some(Item { glyph: CAPTION, label: t.into(), act: Act::None, bad: false, on: None });
                if !j.files.is_empty() {
                    v.push(caption(tr("Recent files")));
                    v.extend(j.files.iter().map(|(name, path)| i(g::FILE, name, Act::Url(path.clone()))));
                }
                for (name, list) in &j.groups {
                    v.push(caption(name));
                    v.extend(list.iter().map(|t| i(g::CLOCK, &t.name, Act::Jump(t.clone()))));
                }
                if !j.tasks.is_empty() {
                    v.push(caption(tr("Actions")));
                    v.extend(j.tasks.iter().map(|t| i(g::BOLT, &t.name, Act::Jump(t.clone()))));
                }
                if !v.is_empty() {
                    v.push(None);
                }
            }
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.map_or_else(|| st.pins().contains(id), |t| t.pinned) {
                i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone()))
            } else {
                i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone()))
            });
            v.push(if super::start::start_pinned(st, id) {
                i(g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.clone(), false))
            } else {
                i(g::PIN, tr("Pin to Start"), Act::StartPin(id.clone(), true))
            });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            // It goes behind the three dots of the bar; the way back is the first thing in its menu there.
            if st.cfg.bar.hidden_apps.contains(id) {
                v.insert(0, i(g::UP, tr("Show again"), Act::ShowApp(id.clone())));
            } else {
                v.push(i(g::HIDE, tr("Move to “…”"), Act::HideApp(id.clone())));
                v.extend(divider(st, monitor, id));
            }
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    let count = st.task_processes(id).len();
                    let label = if count > 1 { tr("End all processes ({})").replace("{}", &count.to_string()) } else { tr("End task").to_string() };
                    v.push(bad(g::STOP, &label, Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::Game(key) => {
            use smooth_core::config::Library;
            use std::rc::Rc;
            let Some(x) = super::games::find(st, key) else { return vec![] };
            let (pin, hide) = (key.clone(), key.clone());
            let mut v = vec![
                i(g::PLAY, tr("Start the game"), Act::App(x.id.clone())),
                None,
                i(
                    if x.pinned { g::UNPIN } else { g::PIN },
                    if x.pinned { tr("Unpin from the games") } else { tr("Pin among the games") },
                    Act::Set(Rc::new(move |c| Library::flip(&mut c.library.pinned, &pin))),
                ),
            ];
            let known = st.app(&x.id).is_some() || x.steam.is_some();
            if known {
                v.push(if super::start::start_pinned(st, &x.id) {
                    i(g::UNPIN, tr("Unpin from Start"), Act::StartPin(x.id.clone(), false))
                } else {
                    i(g::PIN, tr("Pin to Start"), Act::StartPin(x.id.clone(), true))
                });
            }
            // The bar has no icon for a link of another launcher.
            if known || !x.id.contains("://") {
                v.push(if st.pins().contains(&x.id) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(x.id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(x.id.clone())) });
            }
            v.push(i(g::HIDE, if x.hidden { tr("Show among the games again") } else { tr("Hide from the games") }, Act::Set(Rc::new(move |c| Library::flip(&mut c.library.hidden, &hide)))));
            v.push(None);
            match &x.steam {
                Some(app) => {
                    v.push(i(g::INFO, tr("Show in Steam"), Act::Url(format!("steam://nav/games/details/{app}"))));
                    if !x.place.is_empty() {
                        v.push(i(g::FOLDER, tr("Open file location"), Act::Url(x.place.clone())));
                    }
                    v.push(None);
                    // Steam asks by itself.
                    v.push(bad(g::DELETE, tr("Uninstall…"), Act::Url(format!("steam://uninstall/{app}"))));
                }
                None if x.from.is_some() => {
                    v.push(i(g::PICTURE, tr("Choose a cover…"), Act::GameCover(key.clone())));
                    if !x.place.is_empty() {
                        v.push(i(g::FOLDER, tr("Open file location"), Act::Url(x.place.clone())));
                    }
                }
                None => {
                    v.push(i(g::RENAME, tr("Rename"), Act::GameRename(key.clone())));
                    v.push(i(g::PICTURE, tr("Choose a cover…"), Act::GameCover(key.clone())));
                    v.push(i(g::FOLDER, tr("Open file location"), Act::Reveal(x.place.clone())));
                    v.push(None);
                    // The game itself stays where it is.
                    v.push(i(g::CLOSE, tr("Take out of the list"), Act::GameForget(key.clone())));
                }
            }
            v
        }
        // Drawn by itself, see `ask`.
        Menu::Reset => vec![],
        Menu::Language => {
            use smooth_core::config::Lang;
            let line = |l: Lang| {
                let act = Act::Set(std::rc::Rc::new(move |c: &mut Config| c.general.language = l));
                Some(Item { glyph: ONE, label: language(st, l), act, bad: false, on: Some(st.cfg.general.language == l) })
            };
            let mut v: Vec<_> = Lang::ALL.iter().map(|l| line(*l)).collect();
            v.insert(1, None);
            v
        }
        Menu::Games => {
            use smooth_core::config::{GameSort, GameSplit};
            use std::rc::Rc;
            let l = &st.cfg.library;
            let caption = |t: &str| Some(Item { glyph: CAPTION, label: t.into(), act: Act::None, bad: false, on: None });
            let one = |label: &str, on: bool, act: Act| Some(Item { glyph: ONE, label: label.into(), act, bad: false, on: Some(on) });
            let mut v = vec![caption(tr("Sort by"))];
            for (s, t) in [(GameSort::Recent, tr("Played last")), (GameSort::Name, tr("Title")), (GameSort::Hours, tr("Hours played")), (GameSort::Size, tr("Size on disk"))] {
                v.push(one(
                    t,
                    l.sort == s,
                    Act::Set(Rc::new(move |c: &mut Config| {
                        if c.library.sort != s {
                            (c.library.sort, c.library.back) = (s, false);
                        }
                    })),
                ));
            }
            v.push(None);
            let (first, last) = match l.sort {
                GameSort::Name => (tr("From A to Z"), tr("From Z to A")),
                GameSort::Recent => (tr("Newest first"), tr("Oldest first")),
                GameSort::Hours => (tr("Most first"), tr("Least first")),
                GameSort::Size => (tr("Largest first"), tr("Smallest first")),
            };
            for (t, back) in [(first, false), (last, true)] {
                v.push(one(t, l.back == back, Act::Set(Rc::new(move |c: &mut Config| c.library.back = back))));
            }
            v.push(None);
            v.push(caption(tr("From launchers and your own")));
            for (s, t) in [(GameSplit::Together, tr("All together")), (GameSplit::Side, tr("Side by side")), (GameSplit::Stacked, tr("One above the other"))] {
                v.push(one(t, l.split == s, Act::Set(Rc::new(move |c: &mut Config| c.library.split = s))));
            }
            v.push(None);
            v.push(toggle(g::PIN, tr("Pinned games apart"), l.shelf, Act::Set(Rc::new(|c: &mut Config| c.library.shelf ^= true))));
            v.push(toggle(g::GAMEPAD, tr("Show hidden games"), st.games_hidden, Act::GamesHidden));
            v.push(i(g::SETTINGS, tr("Launchers…"), Act::Open(What::Settings(Page::Games))));
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            // As in Windows: the first place among the pins or in the folder, for one that is not there yet.
            let folder = st.cfg.bar.folder_of(id);
            let list = match folder.as_deref().and_then(|k| st.cfg.bar.folder(k)) {
                Some(f) => f.apps.clone(),
                None => super::start::loose(st),
            };
            if list.iter().position(|p| p == id).is_some_and(|n| n > 0) {
                v.push(i(g::TO_FRONT, tr("Move to front"), Act::StartFront(id.clone())));
            }
            if folder.is_some() {
                let group = folder.as_deref().is_some_and(|k| st.cfg.bar.is_group(k));
                v.push(i(g::UP, if group { tr("Take out of the group") } else { tr("Take out of the folder") }, Act::OutOfFolder(id.clone())));
            }
            v.push(i(g::TILES, tr("Into a group…"), Act::Open(What::Menu(Menu::ToGroup(id.clone())))));
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false, on: None };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::LOGO, tr("Update Glide Island"), Act::Open(What::Update)), None];
            }
            // The islands, in groups; each opens a list of its own to tick them off in.
            v.push(Some(Item { glyph: CAPTION, label: tr("Islands").into(), act: Act::None, bad: false, on: None }));
            for (glyph, p) in [(g::SPEED, MenuPart::Computer), (g::INFO, MenuPart::Facts), (g::TILES, MenuPart::Handy)] {
                v.push(i(glyph, part_name(p), Act::Open(What::Menu(Menu::Part(p)))));
            }
            v.extend([None, i(g::SETTINGS, tr("What is on the bar"), Act::Open(What::Settings(Page::Islands)))]);
            v
        }
        Menu::Part(p) => {
            use std::rc::Rc;
            let own = islands(*p);
            let back = match p {
                MenuPart::Screens(n) => Menu::of(*n),
                MenuPart::GameIcon => Menu::of(Island::Games),
                _ if own.is_empty() => Menu::StartButton,
                _ => Menu::Bar,
            };
            let name = if let MenuPart::Screens(n) = p { st.isle_name(*n) } else { part_name(*p).into() };
            // Beside the first list there is no need to go back to it.
            let mut v = if st.beside { vec![] } else { vec![i(g::BACK, &name, Act::Open(What::Menu(back))), None] };
            // The menu stays open for the next one.
            v.extend(own.iter().map(|n| toggle(NO_ICON, super::settings::island_name(*n), st.cfg.bar.order.contains(n), Act::Island(*n))));
            match p {
                MenuPart::Computer | MenuPart::Facts => {}
                // Also those that were taken off the bar: here is the way back.
                MenuPart::Handy => v.extend(Island::NOTES.iter().filter(|n| st.bar_note(**n).is_some()).map(|n| toggle(NO_ICON, &st.isle_name(*n), st.cfg.bar.order.contains(n), Act::Island(*n)))),
                MenuPart::Graphics => v.extend(graphics(st).into_iter().map(|(name, id)| i(g::SCREEN, name, Act::Launch(id)))),
                MenuPart::Tools => {
                    let go = |glyph, label: &str, to: &str| i(glyph, label, Act::Url(to.into()));
                    v.extend([
                        go(g::FOLDER, tr("File Explorer"), "explorer.exe"),
                        go(g::SEARCH, tr("Search"), "shell:::{2559a1f8-21d7-11d4-bdaf-00c04f60b9f0}"),
                        go(g::POPOUT, tr("Run…"), "shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}"),
                        None,
                        go(g::APPS, tr("Installed apps"), "ms-settings:appsfeatures"),
                        go(g::SPARKLE, tr("Startup apps"), "ms-settings:startupapps"),
                        go(g::CPU, tr("Device Manager"), &system_file("devmgmt.msc")),
                        go(g::DISK, tr("Disk Management"), &system_file("diskmgmt.msc")),
                        go(g::NETWORK, tr("Network connections"), "ms-settings:network-status"),
                        go(g::SCREEN, tr("Computer Management"), &system_file("compmgmt.msc")),
                        go(g::BOLT, tr("Power and sleep"), "ms-settings:powersleep"),
                    ]);
                    let mobility = system_file("mblctr.exe");
                    if std::path::Path::new(&mobility).is_file() {
                        v.push(go(g::CAST, tr("Mobility Center"), &mobility));
                    }
                    v.push(go(g::INFO, tr("About this PC"), "ms-settings:about"));
                }
                MenuPart::Terminals => v.extend(terminals(windows_terminal())),
                MenuPart::Logs => {
                    let caption = |title: &str| Some(Item { glyph: CAPTION, label: title.into(), act: Act::None, bad: false, on: None });
                    v.extend([caption(smooth_core::APP), i(g::ARTICLE, tr("Changelog"), Act::Open(What::Changes))]);
                    let data = smooth_platform::util::data_dir();
                    for (file, label, icon) in [("crash.txt", tr("Last crash"), g::REPORT), ("snip-crash.txt", tr("Screenshot errors"), g::CAMERA), ("startup.txt", tr("Startup log"), g::CLOCK)] {
                        let path = data.join(file);
                        if path.is_file() {
                            v.push(i(icon, label, Act::Url(path.to_string_lossy().into_owned())));
                        }
                    }
                    v.extend([
                        i(g::FOLDER, tr("Open folder"), Act::Url(data.to_string_lossy().into_owned())),
                        None,
                        caption("Windows"),
                        i(g::REFRESH, tr("Update history"), Act::Url("ms-settings:windowsupdate-history".into())),
                        i(g::REPORT, tr("Reliability Monitor"), Act::Reliability),
                    ]);
                }
                MenuPart::Panel => {
                    use smooth_core::config::Stand;
                    let b = &st.cfg.bar;
                    let pinned = b.pinned();
                    let one = |label: &str, on: bool, act: Act| Some(Item { glyph: ONE, label: label.into(), act, bad: false, on: Some(on) });
                    let stand = |label: &str, s: Stand| one(label, b.stand == s, Act::Set(Rc::new(move |c| c.bar.set_stand(s))));
                    v.extend([
                        Some(Item { glyph: CAPTION, label: tr("How the bar stands").into(), act: Act::None, bad: false, on: None }),
                        stand(tr("Separate islands"), Stand::Islands),
                        stand(tr("Dock, as on a Mac"), Stand::Dock),
                        stand(tr("Strip, as in Windows"), Stand::Strip),
                        None,
                        i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Islands))),
                        toggle(g::PIN, tr("Pin the islands"), pinned, Act::Set(Rc::new(move |c| c.bar.pin(!pinned)))),
                        i(g::HIDE, if b.tucks.is_empty() { tr("Hide the islands") } else { tr("Show the islands") }, Act::Set(Rc::new(|c| c.bar.tuck_all()))),
                        None,
                        i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                        i(g::TASKBAR, tr("Switch to the Windows taskbar"), Act::ToWindows),
                        i(g::CLOSE, tr("Quit"), Act::Quit),
                    ]);
                }
                MenuPart::Screens(n) => {
                    let (n, home) = (*n, st.cfg.bar.home(*n));
                    let one = |label: &str, on: bool, act: Act| Some(Item { glyph: ONE, label: label.into(), act, bad: false, on: Some(on) });
                    let doubled = st.cfg.bar.all_screens;
                    if doubled {
                        v.push(one(tr("On all screens"), home.is_none(), Act::Set(Rc::new(move |c| c.bar.house(n, None)))));
                    }
                    let known = home.is_some_and(|h| st.displays.iter().any(|d| d.key == h));
                    for d in &st.displays {
                        let on = if known { home == Some(d.key.as_str()) } else { !doubled && d.primary };
                        v.push(one(&screen_name(st, d), on, Act::Set(Rc::new(st.send_to(n, &d.key)))));
                    }
                }
                MenuPart::Power => v.extend(items(st, monitor, &Menu::Power)),
                MenuPart::GameIcon => v.extend([
                    Some(Item { glyph: ICONS, label: String::new(), act: Act::None, bad: false, on: None }),
                    None,
                    i(g::PICTURE, tr("Upload your own icon…"), Act::ChooseIcon(super::bar::GAMES.into())),
                ]),
            }
            v
        }
        Menu::Together(n) => {
            let caption = |label: &str| Some(Item { glyph: CAPTION, label: label.into(), act: Act::None, bad: false, on: None });
            let mut v = vec![caption(tr("Islands put together")), apart(st, *n), None, caption(tr("Detach"))];
            v.extend(st.cfg.bar.members(*n).into_iter().map(|p| i(g::POPOUT, &st.isle_name(p), Act::Set(std::rc::Rc::new(move |c: &mut Config| c.bar.pull(p))))));
            v
        }
        Menu::Isle(n) => {
            use std::rc::Rc;
            let n = *n;
            let mut v = vec![Some(Item { glyph: CAPTION, label: st.isle_name(n), act: Act::None, bad: false, on: None })];
            let apart = st.cfg.bar.order.contains(&n);
            if super::settings::tunable(st, n) {
                v.extend([i(g::SLIDERS, tr("Set up"), Act::Open(What::Tune(n))), None]);
            }
            if st.bar_note(n).is_some() {
                v.push(Some(Item { glyph: COLORS, label: String::new(), act: Act::None, bad: false, on: None }));
                v.push(i(g::RENAME, tr("Rename"), Act::NoteName(n)));
                v.push(None);
            }
            if Island::COUNTS.contains(&n) {
                if n == Island::Alarm {
                    if st.alarm.is_some() {
                        v.push(i(g::CLOSE, tr("Turn off the alarm"), Act::AlarmStop));
                    }
                } else if let Some(t) = &st.timer {
                    v.push(if t.paused.is_some() { i(g::PLAY, tr("Resume"), Act::TimerPause) } else { i(g::PAUSE, tr("Pause"), Act::TimerPause) });
                    v.push(i(g::STOP, tr("End"), Act::TimerStop));
                } else if let Some(w) = &st.stopwatch {
                    v.push(if w.since.is_none() { i(g::PLAY, tr("Resume"), Act::Stopwatch) } else { i(g::PAUSE, tr("Pause"), Act::Stopwatch) });
                    v.push(i(g::STOP, tr("End"), Act::StopwatchEnd));
                }
                if st.counting(n) {
                    v.push(None);
                }
                v.push(if apart {
                    i(g::PIN, tr("Back into the pill"), Act::Set(Rc::new(move |c: &mut Config| c.bar.order.retain(|i| *i != n))))
                } else {
                    i(g::POPOUT, tr("Keep it apart"), Act::Set(Rc::new(move |c: &mut Config| c.bar.pull_out(n))))
                });
            }
            if n == Island::Status {
                // Straight to what its icons stand for; the sound to the panel of old, which has all of it.
                v.push(if st.net.wifi.is_some() { i(g::WIFI[4], tr("Wi-Fi"), Act::Open(What::Quick(Quick::Wifi))) } else { i(g::ETHERNET, tr("Network"), Act::Url("ms-settings:network".into())) });
                if st.net.bluetooth.is_some() {
                    v.push(i(g::BLUETOOTH, "Bluetooth", Act::Open(What::Quick(Quick::Bluetooth))));
                }
                v.push(i(g::VOLUME[3], tr("Sound"), Act::Url("mmsys.cpl".into())));
                v.push(None);
                if st.cfg.bar.tray_inside && !st.tray_on(Island::Tray).is_empty() {
                    v.push(i(g::POPOUT, tr("Tray icons as their own island"), Act::Set(Rc::new(|c: &mut Config| c.bar.tray_inside = false))));
                }
                if !st.cfg.bar.order.contains(&Island::Layout) && st.layout.as_ref().is_some_and(|l| l.count > 1) {
                    v.push(i(g::LANGUAGE, tr("Language as its own island"), Act::Set(Rc::new(|c: &mut Config| c.bar.layout_apart(true)))));
                }
            }
            if matches!(n, Island::Pill | Island::Clock) && st.notes_aside() {
                // The bell is a part of it then. The way back, for whoever moved it by chance.
                let act = Act::Set(Rc::new(|c: &mut Config| c.notes_to(false)));
                v.push(Some(Item { glyph: g::BELL, label: tr("Notifications by the clock").into(), act, bad: false, on: Some(true) }));
            } else if matches!(n, Island::Pill | Island::Clock) && st.cfg.bar.order.contains(&Island::Pill) {
                let act = Act::Set(Rc::new(|c: &mut Config| c.bar.bell_aside ^= true));
                v.push(Some(Item { glyph: g::BELL, label: tr("Bell beside the clock").into(), act, bad: false, on: Some(st.cfg.bar.bell_aside) }));
            }
            if n == Island::Snip {
                v.push(Some(Item { glyph: CAPTION, label: tr("With open menus").into(), act: Act::None, bad: false, on: None }));
                v.extend([3, 5].map(|s| i(g::TIMER, &tr("In {} seconds").replace("{}", &s.to_string()), Act::SnipIn(s))));
                v.push(None);
            }
            if n == Island::Games {
                v.push(i(g::PICTURE, tr("Change icon…"), Act::Open(What::Menu(Menu::Part(MenuPart::GameIcon)))));
                v.push(None);
            }
            let host = |i: Island| st.cfg.bar.host(i).unwrap_or(i);
            if matches!(n, Island::Status | Island::Clock) && host(Island::Status) != host(Island::Clock) {
                v.push(i(g::PIN, tr("Put the network and the clock together"), Act::Set(Rc::new(|c: &mut Config| c.bar.join(Island::Status, Island::Clock, false)))));
            }
            if apart || n.fixed() {
                v.extend(about(st, monitor, n));
            }
            // It never leaves the bar: without an island of its own it stands beside the network, and the menu says so.
            if n == Island::Layout {
                v.push(i(g::PIN, tr("Keep beside the network"), Act::Set(Rc::new(|c: &mut Config| c.bar.layout_apart(false)))));
            }
            if n.tray() {
                v.push(i(g::PIN, tr("Keep beside the network"), Act::Set(Rc::new(move |c: &mut Config| c.bar.tray_home(n)))));
            }
            // The icons of the tray come and go with what is pinned there.
            if !n.stays() && !n.tray() && n != Island::Layout && !Island::COUNTS.contains(&n) {
                v.push(i(g::HIDE, tr("Hide"), Act::Hide(n)));
            }
            v.extend([None, i(g::TILES, tr("Islands"), Act::Open(What::Menu(Menu::Bar)))]);
            v
        }
        Menu::Clip => {
            let mut v = vec![
                Some(Item { glyph: CAPTION, label: st.isle_name(Island::Clip), act: Act::None, bad: false, on: None }),
                i(g::SLIDERS, tr("Set up"), Act::Open(What::Tune(Island::Clip))),
                None,
                i(g::PASTE, tr("What you copied"), Act::Open(What::Clips)),
                i(g::HIDE, tr("Hide"), Act::Hide(Island::Clip)),
            ];
            let at = v.len() - 1;
            v.splice(at..at, about(st, monitor, Island::Clip));
            v
        }
        Menu::Charge => {
            let mut v = vec![
                Some(Item { glyph: CAPTION, label: st.isle_name(Island::Charge), act: Act::None, bad: false, on: None }),
                i(g::SLIDERS, tr("Set up"), Act::Open(What::Tune(Island::Charge))),
                None,
                i(g::BLUETOOTH, tr("Bluetooth and devices"), Act::Url("ms-settings:bluetooth".into())),
                i(g::HIDE, tr("Hide"), Act::Hide(Island::Charge)),
            ];
            let at = v.len() - 1;
            v.splice(at..at, about(st, monitor, Island::Charge));
            v
        }
        Menu::StartButton => {
            let into = |glyph, p| i(glyph, part_name(p), Act::Open(What::Menu(Menu::Part(p))));
            let mut v = vec![
                i(g::LOGO, tr("Glide Island settings"), Act::Open(What::Settings(Page::General))),
                i(g::TILES, tr("Windows settings"), Act::Url("ms-settings:".into())),
                i(g::SLIDERS, tr("Control Panel"), Act::Url(system_file("control.exe"))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url(system_file("taskmgr.exe"))),
                i(g::REPORT, tr("Event Viewer"), Act::Url(system_file("eventvwr.msc"))),
                into(g::ARTICLE, MenuPart::Logs),
                into(g::TERMINAL, MenuPart::Terminals),
                into(g::SETTINGS, MenuPart::Tools),
            ];
            // One program needs no list.
            match &graphics(st)[..] {
                [] => {}
                [(name, id)] => v.push(i(g::SCREEN, name, Act::Launch(id.clone()))),
                _ => v.push(into(g::SCREEN, MenuPart::Graphics)),
            }
            v.extend([None, into(g::TASKBAR, MenuPart::Panel)]);
            if st.cfg.home.desktop {
                v.push(i(g::SCREEN, tr("Show desktop"), Act::Desktop));
            }
            v.push(into(g::POWER, MenuPart::Power));
            v
        }
        Menu::Finish(of) => {
            use smooth_core::store::{Finish, Then};
            let now = st.finish(*of);
            let caption = |t: &str| Some(Item { glyph: CAPTION, label: t.into(), act: Act::None, bad: false, on: None });
            let one = |f: Finish| Some(Item { glyph: ONE, label: super::planner::finish_name(st, &f), on: Some(*now == f), act: Act::Finish(*of, f), bad: false });
            let mut v = vec![caption(tr("When the time comes"))];
            v.extend([Then::Tell, Then::Restart, Then::ShutDown].map(|then| one(Finish { then, app: String::new() })));
            v.push(None);
            // The one that is chosen, then the programs of the bar.
            let chosen = (now.then == Then::Open).then_some(&now.app);
            v.extend(chosen.into_iter().chain(st.pins().iter().filter(|p| Some(*p) != chosen && *p != SETTINGS).take(8)).map(|id| one(Finish::open(id))));
            v.push(i(g::FOLDER, tr("Another program…"), Act::FinishPick(*of)));
            v
        }
        Menu::TodoWhen(n) => {
            let l = |glyph, name: &str, l| i(glyph, name, Act::TodoMove(*n, l));
            let mut v = vec![l(g::SNOOZE, &tr("In {} min").replace("{}", "10"), Later::Minutes(10)), l(g::SNOOZE, tr("In an hour"), Later::Minutes(60))];
            if smooth_core::date::minutes(st.now) < 18 * 60 + 30 {
                v.push(l(g::MOON, &format!("{}, {}", tr("This evening"), st.clock(19 * 60)), Later::Evening));
            }
            v.push(l(g::SUN, &format!("{}, {}", tr("Tomorrow"), st.clock(9 * 60)), Later::Tomorrow));
            v.push(l(g::CALENDAR, &format!("{}, {}", tr("In a week"), st.clock(9 * 60)), Later::NextWeek));
            v.extend([None, l(g::CLOSE, tr("Without a time"), Later::Never)]);
            v
        }
        Menu::TodoEvery(n) => {
            let now = st.todos.get(*n).map(|t| t.every);
            smooth_core::store::Every::ALL.map(|e| Some(Item { glyph: ONE, label: super::planner::every_name(e).into(), on: Some(now == Some(e)), act: Act::TodoEvery(*n, e), bad: false })).into()
        }
        Menu::TodoList(n) => {
            let now = st.todos.get(*n).map_or("", |t| &t.list);
            let one = |name: &str, l: &str| Some(Item { glyph: ONE, label: name.into(), on: Some(now == l), act: Act::TodoList(*n, l.into()), bad: false });
            let mut v = vec![one(tr("No list"), "")];
            v.extend(st.lists().iter().map(|l| one(l, l)));
            v.extend([None, i(g::ADD, tr("New list"), Act::ShelfName(true, None))]);
            v
        }
        Menu::Folders => {
            let one = |name: &str, f: Option<String>| Some(Item { glyph: ONE, label: name.into(), on: Some(st.jots_in == f), act: Act::JotsIn(f), bad: false });
            let mut v = vec![one(tr("All notes"), None)];
            v.extend(st.folders().into_iter().map(|f| one(&f.clone(), Some(f))));
            v.extend([None, i(g::ADD, tr("New folder"), Act::ShelfName(false, None))]);
            if let Some(f) = &st.jots_in {
                v.push(i(g::RENAME, tr("Rename"), Act::ShelfName(false, Some(f.clone()))));
                v.push(bad(g::DELETE, tr("Remove the folder, keep the notes"), Act::ShelfDelete(false, f.clone())));
            }
            v
        }
        Menu::JotFolder(id) => {
            let Some(j) = st.jots.iter().find(|j| j.id == *id) else { return vec![] };
            let one = |name: &str, f: &str| Some(Item { glyph: ONE, label: name.into(), on: Some(j.folder == f), act: Act::JotFolder(*id, f.into()), bad: false });
            let mut v = vec![Some(Item { glyph: CAPTION, label: tr("Folder").into(), act: Act::None, bad: false, on: None }), one(tr("No folder"), "")];
            v.extend(st.folders().iter().map(|f| one(f, f)));
            v.extend([None, i(g::ADD, tr("New folder"), Act::ShelfName(false, None)), None]);
            let held = smooth_core::store::Held::Note(*id);
            v.push(i(g::TASKBAR, if st.held_on(&held).is_some() { tr("Unpin from the bar") } else { tr("Pin to the bar") }, Act::NoteOnBar(held)));
            v.push(i(if j.pinned { g::UNPIN } else { g::PIN }, if j.pinned { tr("Unpin") } else { tr("Pin on top") }, Act::JotPin(*id)));
            v.push(bad(g::DELETE, tr("Delete the note"), Act::JotDelete(*id)));
            v
        }
        Menu::Notes => vec![i(g::POPOUT, super::home::other_place(st), Act::MoveNotes)],
        Menu::JotLook => {
            use smooth_core::marks::{covered, Look};
            let (from, to) = st.drafts.get(&Field::Jot).map(|t| t.selection()).unwrap_or_default();
            // Without a choice, what the letter before the caret looks like.
            let at = if from == to { (from.saturating_sub(1), to) } else { (from, to) };
            let marks = super::planner::open(st).map_or(&[][..], |j| &j.marks);
            [
                (Look::Title, tr("Heading"), ""),
                (Look::Bold, tr("Bold"), "Ctrl+B"),
                (Look::Italic, tr("Italic"), "Ctrl+I"),
                (Look::Underline, tr("Underlined"), "Ctrl+U"),
                (Look::Strike, tr("Struck through"), ""),
            ]
            .map(|(l, name, keys)| {
                let label = if keys.is_empty() { name.into() } else { format!("{name}  {keys}") };
                Some(Item { glyph: NO_ICON, label, on: Some(covered(marks, at, l)), act: Act::JotLook(l), bad: false })
            })
            .into()
        }
        Menu::Searches => {
            let short = |q: &str| if q.chars().count() > 40 { format!("{}…", q.chars().take(39).collect::<String>()) } else { q.to_string() };
            let mut v = vec![Some(Item { glyph: CAPTION, label: tr("Search history").into(), act: Act::None, bad: false, on: None })];
            v.extend(st.searches.iter().take(10).map(|q| i(g::CLOCK, &short(q), Act::SearchAgain(q.clone()))));
            v.extend([None, bad(g::DELETE, tr("Clear the history"), Act::SearchesClear)]);
            v
        }
        Menu::Shelf(list, name) => {
            let remove = if *list { tr("Remove the list, keep the reminders") } else { tr("Remove the folder, keep the notes") };
            let held = smooth_core::store::Held::List(name.clone());
            let bar = list.then(|| i(g::TASKBAR, if st.held_on(&held).is_some() { tr("Unpin from the bar") } else { tr("Pin to the bar") }, Act::NoteOnBar(held)));
            let first = vec![i(g::RENAME, tr("Rename"), Act::ShelfName(*list, Some(name.clone())))];
            first.into_iter().chain(bar).chain([bad(g::DELETE, remove, Act::ShelfDelete(*list, name.clone()))]).collect()
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::StartFolder(key) if st.cfg.bar.is_group(key) => vec![
            Some(Item { glyph: COLORS, label: String::new(), act: Act::None, bad: false, on: None }),
            i(g::RENAME, tr("Rename"), Act::RenameFolder(key.clone())),
            None,
            bad(g::DELETE, tr("Remove the group, keep the apps"), Act::Ungroup(key.clone())),
        ],
        Menu::ToGroup(id) => {
            let now = st.cfg.bar.folder_of(id);
            let mut v = vec![Some(Item { glyph: CAPTION, label: tr("Groups").into(), act: Act::None, bad: false, on: None })];
            v.extend(st.cfg.bar.groups().into_iter().map(|(k, f)| {
                let (label, on) = (super::start::folder_name(f).to_string(), now.as_deref() == Some(k.as_str()));
                Some(Item { glyph: ONE, label, on: Some(on), act: Act::GroupInto(id.clone(), k), bad: false })
            }));
            if st.cfg.bar.groups().len() < smooth_core::config::Bar::GROUPS_MOST {
                v.extend([None, i(g::ADD, tr("New group"), Act::GroupAdd(Some(id.clone())))]);
            }
            v
        }
        Menu::StartFolder(key) => {
            vec![i(g::FOLDER, tr("Open"), Act::StartFolder(Some(key.clone()))), i(g::RENAME, tr("Rename"), Act::RenameFolder(key.clone())), None, i(g::APPS, tr("Ungroup"), Act::Ungroup(key.clone()))]
        }
        Menu::Tray(_, key) | Menu::Beside(key) => {
            let pin = st.tray_pin(key);
            let (glyph, label) = if pin.is_some() { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(pin.unwrap_or_else(|| key.clone())))];
            if let Menu::Tray(Some(pid), _) = m {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    if *m == Menu::Reset {
        return (340.0, 168.0);
    }
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| {
        let bold = i.glyph == QUESTION || returns(m, &i.act);
        let more = leads(st, &i.act).map_or(0.0, |n| sh.measure(&n, 12.0, 400, None).0 + 34.0);
        sh.measure(&i.label, 13.0, if bold { 600 } else { 400 }, None).0 + more + i.leading() + i.trailing()
    });
    let w = w.fold(148.0, f32::max).min(348.0);
    let line = system_row(m, &v, ctx.h - 80. - 2. * pad());
    (w.ceil() + 2.0 * side() + 2.0 * pad(), v.iter().map(|i| line_height(i, line)).sum::<f32>() + 2.0 * pad())
}

/// The question before all settings are reset.
fn ask(ui: &mut Ui) {
    let c = ui.c;
    let mut a = ui.p.area().inset(20.0, 20.0);
    ui.center(tr("Are you sure?"), a.cut_top(24.0), 16.0, 600, c.text);
    a.cut_top(6.0);
    ui.center(tr("All settings go back to the default."), a.cut_top(20.0), 13.0, 400, c.dim);
    ui.center(tr("What you added yourself stays."), a.cut_top(20.0), 13.0, 400, c.dim);
    let mut row = rect(a.x, a.bottom() - 36.0, a.w, 36.0);
    let half = (row.w - 8.0) / 2.0;
    ui.button(row.cut_left(half), None, tr("Cancel"), Kind::Normal, Act::None);
    row.cut_left(8.0);
    ui.button(row, None, tr("Reset"), Kind::Primary, Act::Reset);
}

/// The room beside what a line says.
fn side() -> f32 {
    super::clear(12.0, 11.0, 36.0)
}
pub fn draw(ui: &mut Ui, m: &Menu) {
    if *m == Menu::Reset {
        return ask(ui);
    }
    let c = ui.c;
    let mut a = ui.p.area().inset(pad(), pad());
    let rows = items(ui.st, ui.ctx.monitor, m);
    let line = system_row(m, &rows, a.h);
    for i in rows {
        let r = a.cut_top(line_height(&i, line));
        let Some(i) = i else {
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(side(), 0.0), 13.0, 600, c.text);
            continue;
        }
        if i.glyph == CAPTION {
            ui.text(&i.label, rect(r.x + side(), r.y + 8.0, r.w - 2.0 * side(), r.h - 8.0), 11.5, 600, c.faint);
            continue;
        }
        if i.glyph == COLORS {
            let now = match m {
                Menu::Isle(n) => ui.st.bar_note(*n).map(|b| b.color),
                Menu::StartFolder(key) => ui.st.cfg.bar.folder(key).map(|f| f.color),
                _ => None,
            };
            let all: Vec<_> = if let Menu::StartFolder(_) = m { (0..super::start::GROUP_COLORS).map(|n| super::start::group_color(&c, n)).collect() } else { super::planner::NOTE_COLORS.to_vec() };
            let a = r.inset(side(), 0.0);
            let w = a.w / all.len() as f32;
            for (k, col) in all.into_iter().enumerate() {
                let act = match m {
                    Menu::Isle(n) => Act::NoteColor(*n, k as u8),
                    Menu::StartFolder(key) => Act::GroupColor(key.clone(), k as u8),
                    _ => Act::None,
                };
                let q = rect(a.x + k as f32 * w, a.y, w, a.h).center(18.0, 18.0);
                ui.p.fill(q, 9.0, col);
                let on = now == Some(k as u8);
                if on {
                    ui.p.stroke(q.inset(-3.5, -3.5), 12.5, 1.5, c.text);
                }
                ui.spot(q.inset(-3.0, -3.0), &format!("{} {}", tr("Colour"), k + 1), 12.0, act).role = Role::Radio(on);
            }
            continue;
        }
        if i.glyph == ICONS {
            for (n, (icon, on, act)) in super::bar::game_icons(ui.st).into_iter().enumerate() {
                let w = r.w / 4.0;
                let q = rect(r.x + (n % 4) as f32 * w, r.y + (n / 4) as f32 * TILE, w, TILE).center(w - 4.0, TILE - 4.0);
                if on {
                    ui.p.fill(q, 11.0, c.accent.alpha(0.24));
                }
                match &icon {
                    IconRef::Glyph(s) => ui.p.icon(*s, q, 18.0, c.text),
                    file => ui.picture(file, q.center(22.0, 22.0)),
                }
                ui.spot(q, &format!("{} {}", tr("Icon"), n + 1), 11.0, act).role = Role::Radio(on);
            }
            continue;
        }
        let (leads, back) = (leads(ui.st, &i.act), returns(m, &i.act));
        // One of several: the chosen one is a filled row. Independent settings keep the whole row as their target.
        let one = i.glyph == ONE;
        if one && i.on == Some(true) {
            ui.p.fill(r.inset(0.0, 1.0), 11.0, c.accent.alpha(0.24));
        }
        let trailing = i.trailing();
        let s = ui.spot(r, &i.label, 11.0, i.act);
        if let Some(on) = i.on {
            s.role = if one { Role::Radio(on) } else { Role::Toggle(on) };
        }
        let mut q = r.inset(side(), 0.0);
        let col = if i.bad { c.bad } else { c.text };
        if one {
            ui.text(&i.label, q, 13.0, if i.on == Some(true) { 600 } else { 400 }, col);
            continue;
        }
        if i.glyph != NO_ICON {
            ui.glyph(i.glyph, q.cut_left(16.), 14., if i.bad { c.bad } else { c.dim });
            q.cut_left(12.);
        }
        if let Some(on) = i.on {
            let track = q.cut_right(trailing).cut_right(SWITCH_WIDTH).center(SWITCH_WIDTH, 18.);
            ui.p.fill(track, 9., if on { c.accent } else { c.track });
            let x = if on { track.right() - 9. } else { track.x + 9. };
            ui.p.circle(x, track.cy(), 6., if on { c.on_accent } else { c.text });
        }
        if let Some(n) = leads {
            ui.p.icon(g::RIGHT, q.cut_right(12.0), 10.0, c.faint);
            q.cut_right(6.0);
            ui.right(&n, q.cut_right(ui.p.measure(&n, 12.0, 400).ceil() + 1.0), 12.0, 400, c.faint);
        }
        ui.text(&i.label, q, 13.0, if back { 600 } else { 400 }, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_keep_their_width_and_single_choices_have_no_track() {
        let mut i = toggle(g::HIDE, "Hide", false, Act::None).unwrap();
        let width = i.leading() + i.trailing();
        assert_eq!(i.switch(), Some(false));
        i.on = Some(true);
        assert_eq!(i.switch(), Some(true));
        assert_eq!(width, i.leading() + i.trailing());
        assert_eq!(i.trailing(), SWITCH_WIDTH + SWITCH_GAP);
        i.glyph = ONE;
        assert_eq!(i.switch(), None);
        assert_eq!(i.trailing(), 0.);
        i.glyph = NO_ICON;
        assert_eq!(i.leading(), 0.);
        assert_eq!(i.switch(), Some(true));
    }

    #[test]
    fn menu_counts_distinct_processes_not_windows() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: 0, accent: None };
        let mut st = State::new(Config::default(), look);
        for (hwnd, pid) in [(1, 17), (2, 17), (3, 42)] {
            st.owner.insert(hwnd, "demo".into());
            st.wins.push(smooth_platform::wins::Win { hwnd, pid, monitor: 1, minimized: false, exe: String::new(), title: String::new(), aumid: String::new() });
        }
        assert_eq!(st.task_processes("demo"), vec![17, 42]);
        let rows = items(&st, 1, &Menu::App("demo".into()));
        assert!(rows.iter().flatten().any(|i| matches!(i.act, Act::EndTask(_)) && i.label.contains("(2)")));
    }
    #[test]
    fn the_games_wear_the_icon_that_was_chosen() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Config::default(), look);
        for steam in [None, Some(r"C:\Demo\steam.exe".to_string())] {
            st.steam = steam;
            for n in 0..12 {
                let all = super::super::bar::game_icons(&st);
                assert_eq!(all.len(), 12);
                let Act::Set(f) = &all[n].2 else { panic!("{n} cannot be chosen") };
                f(&mut st.cfg);
                let on: Vec<_> = super::super::bar::game_icons(&st).iter().map(|i| i.1).collect();
                assert_eq!((on.iter().filter(|o| **o).count(), on[n]), (1, true));
            }
        }
        // A picture of one's own is among them, until another is chosen.
        st.cfg.bar.icons.insert(super::super::bar::GAMES.into(), r"C:\Demo\own.png".into());
        let all = super::super::bar::game_icons(&st);
        assert!(all.len() == 12 && all[2].1 && all.iter().filter(|i| i.1).count() == 1);
    }
    #[test]
    fn regular_shells_and_admin_shells_are_separate() {
        for (wt, n) in [(None, 2), (Some("wt.exe".to_string()), 3)] {
            let v = terminals(wt);
            assert_eq!(v.len(), n * 2 + 1);
            assert!(v[n].is_none());
            for j in 0..n {
                let Act::Url(regular) = &v[j].as_ref().unwrap().act else { panic!() };
                let Act::Admin(admin) = &v[n + 1 + j].as_ref().unwrap().act else { panic!() };
                assert_eq!(regular, admin);
            }
        }
    }

    #[test]
    fn system_menu_keeps_custom_preferences_and_windows_shortcuts() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        for show in [false, true] {
            st.cfg.home.desktop = show;
            let root = items(&st, 1, &Menu::StartButton);
            assert_eq!(root.iter().flatten().any(|i| matches!(i.act, Act::Desktop)), show);
            for target in ["control.exe", "taskmgr.exe", "eventvwr.msc", "ms-settings:"] {
                assert!(root.iter().flatten().any(|i| matches!(&i.act, Act::Url(u) if u.ends_with(target))));
            }
        }
        let tools = Menu::Part(MenuPart::Tools);
        let rows = items(&st, 1, &tools);
        for target in ["explorer.exe", "2559a1f8", "2559a1f3", "appsfeatures", "devmgmt.msc", "diskmgmt.msc", "network-status", "compmgmt.msc", "powersleep", "ms-settings:about"] {
            assert!(rows.iter().flatten().any(|i| matches!(&i.act, Act::Url(u) if u.contains(target))), "{target}");
        }
        let line = system_row(&tools, &rows, 400.);
        assert!(rows.iter().map(|i| line_height(i, line)).sum::<f32>() <= 400.1);
        assert_eq!(system_row(&tools, &rows, 1200.), row());
        let logs = items(&st, 1, &Menu::Part(MenuPart::Logs));
        assert!(logs.iter().flatten().any(|i| matches!(i.act, Act::Open(What::Changes))));
        assert!(logs.iter().flatten().any(|i| matches!(i.act, Act::Reliability)));
        assert!(logs.iter().flatten().any(|i| matches!(&i.act,Act::Url(u) if u=="ms-settings:windowsupdate-history")));
    }

    #[test]
    fn the_menu_of_start_says_nothing_twice() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let st = State::new(Default::default(), look);
        let lists = [Menu::StartButton, Menu::Part(MenuPart::Logs), Menu::Part(MenuPart::Terminals), Menu::Part(MenuPart::Tools), Menu::Part(MenuPart::Panel), Menu::Part(MenuPart::Power)];
        let mut all: Vec<(char, String)> = lists
            .iter()
            .flat_map(|m| items(&st, 1, m))
            .flatten()
            .filter(|i| i.glyph != CAPTION && !matches!(&i.act, Act::Open(What::Menu(Menu::StartButton | Menu::Part(_)))))
            .map(|i| (i.glyph, i.label))
            .collect();
        let n = all.len();
        all.sort_by(|a, b| a.1.cmp(&b.1));
        all.dedup_by(|a, b| a.1 == b.1);
        assert_eq!(all.len(), n);
        assert!(items(&st, 1, &Menu::StartButton).len() <= 13, "the first list stays short");
    }
    #[test]
    fn every_island_is_in_one_part() {
        let all: Vec<_> = [MenuPart::Computer, MenuPart::Facts, MenuPart::Handy].into_iter().flat_map(islands).collect();
        for i in Island::ALL.iter().filter(|i| !i.stays() && !i.tray() && i.note().is_none()) {
            assert_eq!(all.iter().filter(|x| **x == i).count(), 1, "{i:?}");
        }
        assert!(all.iter().all(|i| !i.stays() && !i.tray()));
    }
}
