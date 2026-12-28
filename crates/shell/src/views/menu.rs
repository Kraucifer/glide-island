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
    /// A line with a box to tick.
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

fn height(i: &Option<Item>) -> f32 {
    match i {
        None => pad(),
        Some(i) if i.glyph == CAPTION => CAPTION_H,
        Some(_) => row(),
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
        MenuPart::Handy => &[Layout, Clip, Games, Shelf, Calculator, Snip, Wallpaper, Timer, Alarm],
        _ => &[],
    }
}
fn part_name(p: MenuPart) -> &'static str {
    match p {
        MenuPart::Computer => tr("Computer"),
        MenuPart::Facts => tr("Information"),
        MenuPart::Handy => tr("At hand"),
        MenuPart::Graphics => tr("Graphics card"),
        MenuPart::Tools => tr("Tools"),
        MenuPart::Panel => tr("Bar"),
        MenuPart::Power => tr("Power"),
        MenuPart::Screens(_) => tr("Screen"),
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
/// What any island can be told: which screens it is on, and to hide until its edge is touched.
fn about(st: &State, monitor: isize, i: Island) -> Vec<Option<Item>> {
    use std::rc::Rc;
    let mut v = vec![];
    if st.can_move(i) {
        v.push(Some(Item { glyph: g::SCREEN, label: tr("Screen").into(), act: Act::Open(What::Menu(Menu::Part(MenuPart::Screens(i)))), bad: false, on: None }));
    }
    let (nook, away) = (st.cfg.bar.nook(i), st.tucked_on(monitor));
    let (key, keys, on) = (st.screen_key(monitor).to_string(), st.bar_keys(), away.contains(&nook));
    let act = Act::Set(Rc::new(move |c: &mut Config| c.bar.tuck(&key, &keys, nook, !on)));
    v.push(Some(Item { glyph: g::CHECK, label: tr("Hide until the edge is touched").into(), act, bad: false, on: Some(on) }));
    v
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
            vec![i(g::WINDOW, if st.settings_shown { tr("Put away") } else { tr("Open") }, Act::App(id.clone())), None, i(g::CLOSE, tr("Close"), Act::CloseApp(id.clone()))]
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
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
            }
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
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
            let tick = |label: &str, on: bool, act: Act| Some(Item { glyph: g::CHECK, label: label.into(), act, bad: false, on: Some(on) });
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
            v.push(tick(tr("Pinned games apart"), l.shelf, Act::Set(Rc::new(|c: &mut Config| c.library.shelf ^= true))));
            v.push(tick(tr("Show hidden games"), st.games_hidden, Act::GamesHidden));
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
                None => super::start::pinned(st),
            };
            if list.iter().position(|p| p == id).is_some_and(|n| n > 0) {
                v.push(i(g::TO_FRONT, tr("Move to front"), Act::StartFront(id.clone())));
            }
            if folder.is_some() {
                v.push(i(g::UP, tr("Take out of the folder"), Act::OutOfFolder(id.clone())));
            }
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
                v = vec![i(g::DOWNLOAD, tr("Update Glide Island"), Act::Open(What::Update)), None];
            }
            // The islands, in groups; each opens a list of its own to tick them off in.
            v.push(Some(Item { glyph: CAPTION, label: tr("Islands").into(), act: Act::None, bad: false, on: None }));
            for (glyph, p) in [(g::SPEED, MenuPart::Computer), (g::INFO, MenuPart::Facts), (g::TILES, MenuPart::Handy)] {
                v.push(i(glyph, part_name(p), Act::Open(What::Menu(Menu::Part(p)))));
            }
            v.extend([None, i(g::SETTINGS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar)))]);
            v
        }
        Menu::Part(p) => {
            use std::rc::Rc;
            let tick = |label: &str, on: bool, act: Act| Some(Item { glyph: g::CHECK, label: label.into(), act, bad: false, on: Some(on) });
            let own = islands(*p);
            let back = match p {
                MenuPart::Screens(n) => Menu::of(*n),
                _ if own.is_empty() => Menu::StartButton,
                _ => Menu::Bar,
            };
            let name = if let MenuPart::Screens(n) = p { super::settings::island_name(*n) } else { part_name(*p) };
            let mut v = vec![i(g::BACK, name, Act::Open(What::Menu(back))), None];
            // The menu stays open for the next one.
            v.extend(own.iter().map(|n| tick(super::settings::island_name(*n), st.cfg.bar.order.contains(n), Act::Island(*n))));
            match p {
                MenuPart::Computer | MenuPart::Facts | MenuPart::Handy => {}
                MenuPart::Graphics => v.extend(graphics(st).into_iter().map(|(name, id)| i(g::SCREEN, name, Act::Launch(id)))),
                MenuPart::Tools => {
                    v.extend([i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())), i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer)]);
                }
                MenuPart::Panel => {
                    use smooth_core::config::Stand;
                    let b = &st.cfg.bar;
                    let pinned = b.pinned();
                    let one = |label: &str, on: bool, act: Act| Some(Item { glyph: ONE, label: label.into(), act, bad: false, on: Some(on) });
                    let stand = |label: &str, s: Stand| one(label, b.stand == s, Act::Set(Rc::new(move |c| c.bar.stand = s)));
                    v.extend([
                        Some(Item { glyph: CAPTION, label: tr("How the bar stands").into(), act: Act::None, bad: false, on: None }),
                        stand(tr("Separate islands"), Stand::Islands),
                        stand(tr("Dock, as on a Mac"), Stand::Dock),
                        stand(tr("Strip, as in Windows"), Stand::Strip),
                        None,
                        i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                        tick(tr("Pin the islands"), pinned, Act::Set(Rc::new(move |c| c.bar.pin(!pinned)))),
                        i(g::HIDE, if b.tucks.is_empty() { tr("Hide the islands") } else { tr("Show the islands") }, Act::Set(Rc::new(|c| c.bar.tuck_all()))),
                        None,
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
            }
            v
        }
        Menu::Isle(n) => {
            use std::rc::Rc;
            let n = *n;
            let mut v = vec![Some(Item { glyph: CAPTION, label: super::settings::island_name(n).into(), act: Act::None, bad: false, on: None })];
            let apart = st.cfg.bar.order.contains(&n);
            if Island::COUNTS.contains(&n) {
                if n == Island::Alarm {
                    if st.alarm.is_some() {
                        v.push(i(g::CLOSE, tr("Turn off the alarm"), Act::AlarmStop));
                    }
                } else if let Some(t) = &st.timer {
                    v.push(if t.paused.is_some() { i(g::PLAY, tr("Resume"), Act::TimerPause) } else { i(g::PAUSE, tr("Pause"), Act::TimerPause) });
                    v.push(i(g::STOP, tr("End"), Act::TimerStop));
                }
                if st.counting(n) {
                    v.push(None);
                }
                v.push(Some(Item {
                    glyph: g::CHECK,
                    label: tr("Show the icon").into(),
                    act: Act::Set(Rc::new(|c: &mut Config| c.bar.count_icon ^= true)),
                    bad: false,
                    on: Some(st.cfg.bar.count_icon),
                }));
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
                if !st.cfg.bar.order.contains(&Island::Layout) && st.layout.as_ref().is_some_and(|l| l.count > 1) {
                    v.push(i(g::LANGUAGE, tr("Language as its own island"), Act::Set(Rc::new(|c: &mut Config| c.bar.layout_apart(true)))));
                }
            }
            if n == Island::Games {
                v.push(i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(super::bar::GAMES.into())));
                v.push(None);
            }
            if apart || n.fixed() {
                v.extend(about(st, monitor, n));
            }
            // It never leaves the bar: without an island of its own it stands beside the clock, and the menu says so.
            if n == Island::Layout {
                v.push(i(g::PIN, tr("Keep beside the network and clock"), Act::Set(Rc::new(|c: &mut Config| c.bar.layout_apart(false)))));
            }
            // The icons of the tray come and go with what is pinned there.
            if !n.fixed() && !matches!(n, Island::Tray | Island::Layout) && !Island::COUNTS.contains(&n) {
                v.push(bad(g::CLOSE, tr("Remove from the bar"), Act::Set(Rc::new(move |c: &mut Config| c.bar.order.retain(|i| *i != n)))));
            }
            v.extend([None, i(g::TILES, tr("Islands"), Act::Open(What::Menu(Menu::Bar)))]);
            v
        }
        Menu::Clip => {
            use std::rc::Rc;
            let (worded, name) = (st.cfg.worded(Island::Clip) == Some(true), st.cfg.bar.clip_name);
            let tick = |label: &str, on: bool, text: bool, name: bool| {
                let act = Act::Set(Rc::new(move |c: &mut Config| {
                    c.word(Island::Clip, text);
                    c.bar.clip_name = name;
                }));
                Some(Item { glyph: ONE, label: label.into(), act, bad: false, on: Some(on) })
            };
            let mut v = vec![
                Some(Item { glyph: CAPTION, label: tr("Show on the island").into(), act: Act::None, bad: false, on: None }),
                tick(tr("The copied text"), worded && !name, true, false),
                tick(tr("Only the name"), worded && name, true, true),
                tick(tr("Only the icon"), !worded, false, name),
                None,
                Some(Item { glyph: g::CHECK, label: tr("Hide passwords").into(), act: Act::Set(Rc::new(|c: &mut Config| c.bar.clip_mask ^= true)), bad: false, on: Some(st.cfg.bar.clip_mask) }),
                None,
                i(g::PASTE, tr("What you copied"), Act::Open(What::Clips)),
                bad(g::CLOSE, tr("Remove from the bar"), Act::Set(Rc::new(|c: &mut Config| c.bar.order.retain(|i| *i != Island::Clip)))),
            ];
            let at = v.len() - 1;
            v.splice(at..at, about(st, monitor, Island::Clip));
            v
        }
        Menu::Charge => {
            let b = &st.cfg.bar;
            let tick = |label: &str, on: bool, n: u8| Some(Item { glyph: g::CHECK, label: label.into(), act: Act::ChargeShows(n), bad: false, on: Some(on) });
            let mut v = vec![
                Some(Item { glyph: CAPTION, label: tr("Show for each device").into(), act: Act::None, bad: false, on: None }),
                tick(tr("Name"), b.charge_name, 0),
                tick(tr("Icon"), b.charge_icon, 1),
                tick(tr("Percent inside the battery"), b.charge_percent, 2),
                None,
                i(g::BLUETOOTH, tr("Bluetooth and devices"), Act::Url("ms-settings:bluetooth".into())),
                bad(g::CLOSE, tr("Remove from the bar"), Act::ChargeShows(3)),
            ];
            let at = v.len() - 1;
            v.splice(at..at, about(st, monitor, Island::Charge));
            v
        }
        Menu::StartButton => {
            let into = |glyph, p| i(glyph, part_name(p), Act::Open(What::Menu(Menu::Part(p))));
            let mut v = vec![
                Some(Item { glyph: CAPTION, label: tr("Settings").into(), act: Act::None, bad: false, on: None }),
                i(g::SETTINGS, tr("Glide Island settings"), Act::Open(What::Settings(Page::General))),
                i(g::TILES, tr("Windows settings"), Act::Url("ms-settings:".into())),
                i(g::SLIDERS, tr("Control Panel"), Act::Url("control.exe".into())),
                None,
            ];
            let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            // At hand, not a list further.
            v.extend([
                i(g::TERMINAL, tr("Command Prompt (administrator)"), Act::Admin(format!(r"{root}\System32\cmd.exe"))),
                i(g::TERMINAL, tr("PowerShell (administrator)"), Act::Admin(format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe"))),
                None,
            ]);
            // One program needs no list.
            match &graphics(st)[..] {
                [] => {}
                [(name, id)] => v.push(i(g::SCREEN, name, Act::Launch(id.clone()))),
                _ => v.push(into(g::SCREEN, MenuPart::Graphics)),
            }
            v.extend([into(g::SPEED, MenuPart::Tools), into(g::TASKBAR, MenuPart::Panel), None, into(g::POWER, MenuPart::Power)]);
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::StartFolder(key) => {
            vec![i(g::FOLDER, tr("Open"), Act::StartFolder(Some(key.clone()))), i(g::RENAME, tr("Rename"), Act::RenameFolder(key.clone())), None, i(g::APPS, tr("Ungroup"), Act::Ungroup(key.clone()))]
        }
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![];
            // The program's own menu, which a right click opens among the other icons.
            if let Some(n) = st.tray.iter().position(|t| t.available() && t.pin_key == *key) {
                rows.push(i(g::MORE, tr("Program menu"), Act::TrayMenu(n)));
                rows.push(None);
            }
            rows.push(i(glyph, label, super::quick::toggle_pin(key.clone())));
            if let Some(pid) = pid {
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
        sh.measure(&i.label, 13.0, if bold { 600 } else { 400 }, None).0 + more - if i.glyph == QUESTION { 28.0 } else { 0.0 }
    });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 28.0 + 2.0 * side() + 2.0 * pad(), v.iter().map(height).sum::<f32>() + 2.0 * pad())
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
    for i in items(ui.st, ui.ctx.monitor, m) {
        let r = a.cut_top(height(&i));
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
        let (leads, back) = (leads(ui.st, &i.act), returns(m, &i.act));
        // One of several: the chosen one is a filled row. A box to tick is only for what is on or off by itself.
        let one = i.glyph == ONE;
        if one && i.on == Some(true) {
            ui.p.fill(r.inset(0.0, 1.0), 11.0, c.accent.alpha(0.24));
        }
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
        let place = q.cut_left(16.0);
        match i.on {
            // A box to tick, filled with the accent once ticked.
            Some(on) => {
                let b = place.center(16.0, 16.0);
                if on {
                    ui.p.fill(b, 5.0, c.accent);
                    ui.p.icon(g::CHECK, b, 10.0, c.on_accent);
                } else {
                    ui.p.stroke(b.inset(0.75, 0.75), 4.5, 1.5, c.faint);
                }
            }
            None => ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim }),
        }
        q.cut_left(12.0);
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
    fn every_island_is_in_one_part() {
        let all: Vec<_> = [MenuPart::Computer, MenuPart::Facts, MenuPart::Handy].into_iter().flat_map(islands).collect();
        for i in Island::ALL.iter().filter(|i| !i.fixed() && **i != Island::Tray) {
            assert_eq!(all.iter().filter(|x| **x == i).count(), 1, "{i:?}");
        }
        assert!(all.iter().all(|i| !i.fixed() && **i != Island::Tray));
    }
}
