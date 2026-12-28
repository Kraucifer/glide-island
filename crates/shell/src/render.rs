//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Island, Rim};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [pl|ru|de|…] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`; with an accent the
/// picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_lang(args.iter().skip(2).find_map(|a| smooth_core::i18n::find(a)).unwrap_or(smooth_core::i18n::EN));
        let gfx = Gfx::new()?;
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "pl" && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    // Grown out of its island, on the whole screen; with the islands apart from the row or in it.
    if let Some((name, apart)) = name.strip_suffix("-grown").map(|n| (n, false)).or(name.strip_suffix("-grown-apart").map(|n| (n, true))) {
        let list = pick(st, name)?;
        st.cfg.bar.dynamic = true;
        st.cfg.bar.docks.clear();
        if apart {
            for (i, at) in [(Island::Status, 0.78), (Island::Pill, 0.87), (Island::Memory, 0.28), (Island::Cpu, 0.1)] {
                st.cfg.bar.put(i, smooth_core::config::Rim::Bottom, at);
            }
        }
        return Some(list);
    }
    // Any panel as it is away from the bar.
    if let Some(name) = name.strip_suffix("-loose") {
        let list = pick(st, name)?;
        st.loose = list.iter().map(|w| crate::loose::Loose { id: 0, what: w.clone(), monitor: 1, at: (60.0, 40.0), stuck: (0, 0) }).collect();
        return Some(list);
    }
    // Samples of the shape settings: SMOOTH_AIR=compact|airy, SMOOTH_ROUND=less|more.
    match std::env::var("SMOOTH_AIR").as_deref() {
        Ok("compact") => st.cfg.look.air = smooth_core::config::Air::Compact,
        Ok("airy") => st.cfg.look.air = smooth_core::config::Air::Airy,
        _ => {}
    }
    if let Some(p) = std::env::var("SMOOTH_SHADOW").ok().and_then(|n| smooth_core::config::Shadow::ALL.get(n.parse::<usize>().ok()?).copied()) {
        st.cfg.look.shadow = p;
    }
    match std::env::var("SMOOTH_ROUND").as_deref() {
        Ok("less") | Ok("sharp") => st.cfg.look.roundness = smooth_core::config::Roundness::Sharp,
        Ok("neat") => st.cfg.look.roundness = smooth_core::config::Roundness::Neat,
        Ok("more") | Ok("round") => st.cfg.look.roundness = smooth_core::config::Roundness::Round,
        Ok("capsule") => st.cfg.look.roundness = smooth_core::config::Roundness::Capsule,
        _ => {}
    }
    // The settings filling a screen of 1920×1080: SMOOTH_BIG=1.
    if std::env::var("SMOOTH_BIG").is_ok() {
        st.cfg.general.settings_big = true;
    }
    // The list on the left follows SMOOTH_SCROLL; SMOOTH_FOLD folds the sections of the open page away.
    if let Some(down) = std::env::var("SMOOTH_SCROLL").ok().and_then(|s| s.parse::<f32>().ok()) {
        st.settings_scroll = down;
    }
    // SMOOTH_FIND looks for something in the settings, SMOOTH_GROUP=2 unfolds that group of islands.
    if let Ok(t) = std::env::var("SMOOTH_FIND") {
        st.drafts.insert(Field::Settings, TextBox::new(&t));
    }
    st.settings_group = std::env::var("SMOOTH_GROUP").ok().and_then(|n| n.parse().ok());
    if std::env::var("SMOOTH_FOLD").is_ok() {
        st.settings_folded = true;
    }
    // Painted glass: SMOOTH_PAINT=accent or #rrggbb, SMOOTH_PAINT_AMOUNT=0.6, SMOOTH_PAINT_BAR=0 for panels only.
    if let Ok(c) = std::env::var("SMOOTH_PAINT") {
        st.cfg.look.paint = c;
    }
    if let Some(v) = std::env::var("SMOOTH_PAINT_AMOUNT").ok().and_then(|s| s.parse::<f32>().ok()) {
        st.cfg.look.paint_amount = v;
    }
    if std::env::var("SMOOTH_PAINT_BAR").is_ok_and(|v| v == "0") {
        st.cfg.look.paint_islands = false;
    }
    st.paint = State::paint_of(&st.cfg.look.paint, st.pal.accent, None);
    // The Start button: SMOOTH_START_ICON=glass|theme|neutral.
    if let Some(i) = std::env::var("SMOOTH_START_ICON").ok().and_then(|s| smooth_core::config::StartIcon::ALL.into_iter().find(|i| format!("{i:?}").eq_ignore_ascii_case(&s))) {
        st.cfg.bar.start_icon = i;
    }
    // A radius set by hand: SMOOTH_RADIUS=20.
    if let Some(r) = std::env::var("SMOOTH_RADIUS").ok().and_then(|s| s.parse::<f32>().ok()) {
        st.cfg.look.radius = Some(r);
    }

    // SMOOTH_PILL=short,A long song shows how the pill does with that name.
    if let Some((size, song)) = std::env::var("SMOOTH_PILL").ok().as_deref().and_then(|s| s.split_once(',')) {
        use smooth_core::config::PillSize;
        st.cfg.bar.pill = PillSize::ALL.iter().copied().find(|p| format!("{p:?}").to_lowercase() == size).unwrap_or_default();
        st.code = None;
        if let Some(t) = &mut st.track {
            t.title = song.into();
            st.last_song = Some((t.title.clone(), t.artist.clone()));
        }
        if name == "bar-idle" {
            st.track = None;
        }
    }
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" | "bar-idle" => return Some(vec![]),
        // Islands at every edge of the screen.
        "bar-docked" | "bar-upright" => {
            let b = &mut st.cfg.bar;
            b.order = Island::ALL.iter().copied().filter(|i| !matches!(i, Island::System | Island::Tray)).collect();
            if name == "bar-upright" {
                b.order.push(Island::System);
                b.order.retain(|i| !matches!(i, Island::Cpu | Island::Memory | Island::Disk | Island::Network));
                b.put(Island::System, Rim::Left, 0.0);
                b.put(Island::Status, Rim::Left, 1.0);
                b.put(Island::Apps, Rim::Right, 0.5);
                b.put(Island::Pill, Rim::Top, 0.5);
            } else {
                for (i, rim, at) in [
                    (Island::Weather, Rim::Bottom, 0.0),
                    (Island::Games, Rim::Bottom, 1.0),
                    (Island::Clean, Rim::Bottom, 1.0),
                    (Island::Charge, Rim::Left, 0.5),
                    (Island::Network, Rim::Left, 0.2),
                    (Island::Github, Rim::Left, 0.9),
                    (Island::Cpu, Rim::Right, 0.1),
                    (Island::Memory, Rim::Right, 0.3),
                    (Island::Disk, Rim::Right, 0.4),
                    (Island::Ai, Rim::Right, 0.6),
                    (Island::ScreenTime, Rim::Right, 0.8),
                    (Island::Wallpaper, Rim::Right, 1.0),
                    (Island::Layout, Rim::Top, 1.0),
                ] {
                    b.put(i, rim, at);
                }
            }
            return Some(vec![]);
        }
        "bar-mine" => {
            st.cfg.bar.order = vec![Island::Tray, Island::Apps, Island::Weather, Island::Layout, Island::Status, Island::Charge, Island::Pill, Island::Ai];
            return Some(vec![]);
        }
        // The games of this PC, with the covers Steam has for them. SMOOTH_HIDE_GAMES=10,20 leaves some of them out.
        "games" | "games-list" | "games-size" | "games-size-list" | "games-size-shelf" | "games-shelf" | "games-shelf-list" | "games-shelf-wide" | "games-over" | "games-gog" | "games-side"
        | "games-stacked" | "games-hidden" | "menu-game" | "menu-games" | "menu-own-game" | "tip-game" | "bar-shelf" | "bar-shelf-none" | "widget-shelf" => {
            use smooth_core::config::{GameSplit, GameView, OwnGame};
            let leave = std::env::var("SMOOTH_HIDE_GAMES").unwrap_or_default();
            st.games = Some(os::apps::games_played().into_iter().chain(os::launchers::games()).filter(|g| g.app.is_empty() || !leave.split(',').any(|n| n == g.app)).collect());
            st.launchers = os::launchers::installed();
            st.cfg.library.launchers = smooth_core::config::Launcher::ALL.to_vec();
            if name == "games-over" {
                st.game_over = Some("steam://rungameid/1091500".into());
            }
            if name == "games-gog" {
                st.games_tab = views::games::Part::Of(smooth_core::config::Launcher::Gog);
            }
            let l = &mut st.cfg.library;
            for (n, p, secs) in [("Paint", r"C:\Windows\System32\mspaint.exe", 5400), ("Notepad", r"C:\Windows\notepad.exe", 1200), ("Explorer", r"C:\Windows\explorer.exe", 360_000)] {
                l.own.push(OwnGame { path: p.into(), exe: p.into(), name: n.into(), cover: String::new() });
                st.game_times.insert(p.into(), smooth_core::store::Played { secs, last: os::util::now() - secs });
            }
            l.own[0].cover = r"C:\Windows\Web\Screen\img105.jpg".into();
            l.pinned = vec!["steam://rungameid/1091500".into(), l.own[1].path.clone()];
            if name.starts_with("games-size") {
                l.sort = smooth_core::config::GameSort::Size;
                l.shelf = name == "games-size-shelf";
            }
            l.view = if matches!(name, "games-list" | "games-size-list") { GameView::List } else { GameView::Covers };
            l.split = match name {
                "games-side" => GameSplit::Side,
                "games-stacked" => GameSplit::Stacked,
                _ => GameSplit::Together,
            };
            if name.starts_with("games-shelf") {
                let more: Vec<_> = st.games.iter().flatten().take(5).map(|g| g.id.clone()).filter(|k| !l.pinned.contains(k)).collect();
                l.pinned.extend(more);
                l.shelf_left = name == "games-shelf-list";
                l.shelf_view = if name == "games-shelf-list" { GameView::List } else { GameView::Covers };
                l.shelf_w = if name == "games-shelf-wide" { 350.0 } else { l.shelf_w };
            }
            if name == "bar-shelf" {
                l.pinned = st.games.iter().flatten().take(5).map(|g| g.id.clone()).collect();
            }
            if name == "bar-shelf-none" {
                l.pinned.clear();
            }
            if name.starts_with("bar-shelf") {
                st.cfg.bar.order = vec![Island::Weather, Island::Shelf, Island::Apps, Island::Status, Island::Pill];
                return Some(vec![]);
            }
            if name == "widget-shelf" {
                return Some(vec![What::Widget(Island::Shelf)]);
            }
            if name == "games-hidden" {
                l.hidden = st.games.iter().flatten().skip(3).map(|g| g.id.clone()).collect();
                st.games_hidden = true;
            }
            st.drafts.insert(Field::Games, TextBox::default());
            match name {
                "menu-game" => What::Menu(Menu::Game("steam://rungameid/1091500".into())),
                "menu-own-game" => What::Menu(Menu::Game(st.cfg.library.own[0].path.clone())),
                "menu-games" => What::Menu(Menu::Games),
                "tip-game" => What::Tip(format!("{}steam://rungameid/1091500", crate::views::games::TIP)),
                _ => What::Widget(Island::Games),
            }
        }
        "bar-icons" | "bar-words" => {
            st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| !matches!(i, Island::System | Island::Tray | Island::Apps | Island::Status)).collect();
            for i in Island::ALL.iter().copied() {
                st.cfg.word(i, name == "bar-words");
            }
            return Some(vec![]);
        }
        "bar-system-icons" => {
            st.cfg.bar.order = vec![Island::System, Island::Apps, Island::Status, Island::Pill];
            st.cfg.word(Island::System, false);
            return Some(vec![]);
        }
        // As on the computer this was made for, with the text copied last.
        "bar-clip" | "bar-clip-icon" | "bar-clip-name" => {
            st.cfg.bar.clip_mask = true;
            st.cfg.bar.clip_name = name == "bar-clip-name";
            st.cfg.bar.order = vec![Island::Tray, Island::Weather, Island::Air, Island::Apps, Island::Layout, Island::Clip, Island::Status, Island::Pill];
            for i in [Island::Clip, Island::Air] {
                st.cfg.word(i, name != "bar-clip-icon");
            }
            return Some(vec![]);
        }
        "bar-dock" | "bar-strip" => {
            st.cfg.bar.stand = if name == "bar-dock" { smooth_core::config::Stand::Dock } else { smooth_core::config::Stand::Strip };
            st.cfg.bar.order = vec![Island::Tray, Island::Weather, Island::Apps, Island::Layout, Island::Status, Island::Pill];
            return Some(vec![]);
        }
        "bar-tools" => {
            st.cfg.bar.order = vec![Island::Tray, Island::Clean, Island::Calculator, Island::Snip, Island::Apps, Island::Status, Island::Pill];
            return Some(vec![]);
        }
        "bar-clean" => {
            st.cfg.bar.order = vec![Island::Tray, Island::System, Island::Clean, Island::Games, Island::Weather, Island::Apps, Island::Status, Island::Pill];
            return Some(vec![]);
        }
        // The row of apps cut short, at its beginning and moved on by the wheel.
        "bar-cut" | "bar-rolled" => {
            st.cfg.bar.apps_most = 4;
            if name == "bar-rolled" {
                st.apps_from.insert(1, 3);
            }
            return Some(vec![]);
        }
        "home" => What::Home,
        // Notifications in a window of their own: short, long, without words.
        "note" | "note-long" | "note-bare" => {
            st.cfg.alerts.apart = true;
            st.note_on = 1;
            let mut n = st.notes.first()?.clone();
            match name {
                "note-long" => n.body = "Shall we meet at the station at half past nine? The train leaves at ten, and I would like to get a coffee and the tickets before that. Write me when you are on your way, please, so that I do not wait outside.".into(),
                "note-bare" => n.body.clear(),
                _ => {}
            }
            st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(60), to: To::Sender });
            What::Note
        }
        "home-dial" | "home-dial-alarm" => {
            let alarm = name == "home-dial-alarm";
            st.dial = Some(Dial::new(alarm, if alarm { 27_000 } else { 5400 }));
            What::Home
        }
        "home-counts" | "menu-count" | "counts-apart" => {
            st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true });
            let now = os::util::local_now();
            st.alarm = Some(smooth_core::store::Alarm { at: now + 25_953, set: now - 3000 });
            match name {
                "menu-count" => What::Menu(Menu::Isle(Island::Timer)),
                "counts-apart" => {
                    st.cfg.bar.pull_out(Island::Alarm);
                    st.cfg.bar.pull_out(Island::Timer);
                    return Some(vec![What::Island(Island::Pill), What::Island(Island::Timer), What::Island(Island::Alarm)]);
                }
                _ => What::Home,
            }
        }
        "calendar" | "calendar-pinned" => {
            if name == "calendar-pinned" {
                st.field = Some(Field::Plan);
                st.drafts.insert(Field::Plan, TextBox::new("Dentist fri 9:30"));
            }
            What::Calendar
        }
        "clock" => What::Clock,
        "layouts" | "layouts-flags" | "picker" | "picker-flags" | "picker-find" | "picker-add" | "settings-layout" | "bar-layout-flags" | "bar-layout-two" => {
            let k = |hkl: isize, code: &str, short: &str, country: &str, name: &str, count| os::keyboard::Layout {
                hkl,
                code: code.into(),
                short: short.into(),
                country: country.into(),
                name: name.into(),
                count,
            };
            let many = name.starts_with("picker") || name == "settings-layout";
            let n = if many { 4 } else { 2 };
            st.layouts = vec![k(0x0409_0409, "eng", "en", "US", "English (United States)", n), k(0x0419_0419, "rus", "ru", "RU", "Русский (Россия)", n)];
            if many {
                st.layouts.push(k(0x0443_0443, "uzb", "uz", "UZ", "O‘zbek (Lotin, O‘zbekiston)", n));
                st.layouts.push(k(0x0809_0809, "eng", "en", "GB", "English (United Kingdom)", n));
            }
            st.layout = st.layouts.get(1).cloned();
            st.layout_pick = st.layouts.get(2).map(|l| l.hkl).filter(|_| many);
            st.layout_keys = vec!["Alt+Shift".into()];
            st.packs = vec!["ru-RU".into()];
            if matches!(name, "picker-find" | "picker-add") {
                st.languages = os::keyboard::known();
                st.layout_add = name == "picker-add";
                st.field = Some(Field::Language);
                if name == "picker-find" {
                    st.drafts.insert(Field::Language, TextBox::new("англ"));
                }
            }
            st.cfg.bar.layout_flag = name.ends_with("flags") || name == "settings-layout";
            if name == "bar-layout-two" {
                st.cfg.bar.layout_letters = smooth_core::config::LayoutLetters::Two;
            }
            match name {
                "bar-layout-flags" | "bar-layout-two" => {
                    st.cfg.bar.order = vec![Island::Apps, Island::Weather, Island::Layout, Island::Status, Island::Pill];
                    return Some(vec![]);
                }
                "settings-layout" => What::Settings(Page::Layout),
                _ if many => What::Picker,
                _ => What::Layouts,
            }
        }
        "charge" | "widget-charge" | "charge-names" | "menu-charge" | "charge-arc" | "charge-color" | "widget-charge-color" | "settings-devices-sample" => {
            use os::charge::{Charged, Kind};
            st.charged = vec![
                Charged { name: "Razer BlackShark V3".into(), kind: Kind::Headset, level: 65, charging: false, asleep: false },
                Charged { name: "MX Master 3S".into(), kind: Kind::Mouse, level: 18, charging: false, asleep: true },
                Charged { name: "Xbox Wireless Controller".into(), kind: Kind::Gamepad, level: 90, charging: true, asleep: false },
            ];
            st.cfg.bar.order = vec![Island::Apps, Island::Status, Island::Charge, Island::Pill];
            st.cfg.bar.charge_name = name == "charge-names";
            st.cfg.bar.charge_color = name.ends_with("-color");
            if name == "charge-arc" {
                st.cfg.bar.charge_style = smooth_core::config::ChargeStyle::Arc;
            }
            match name {
                "settings-devices-sample" => What::Settings(Page::Devices),
                "widget-charge" | "widget-charge-color" => What::Widget(Island::Charge),
                "menu-charge" => What::Menu(Menu::Charge),
                _ => return Some(vec![]),
            }
        }
        "tip-keyed" => What::Tip(format!("{}\n{}\tWin+Alt+K", tr("Microphone is on"), tr("Turn on or off"))),
        "start-list" | "start-all" | "start-all-tiles" | "start-letters" => {
            st.cfg.bar.start_list = name == "start-list";
            st.start_all = name != "start-list";
            st.cfg.bar.all_tiles = name == "start-all-tiles";
            st.start_letters = name == "start-letters";
            st.start_over = views::start::listed(st).iter().map(|a| a.id.clone()).nth(2);
            let over = st.start_over.clone();
            if let Some(a) = st.apps.iter_mut().find(|a| Some(&a.id) == over.as_ref()) {
                a.target = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".into();
            }
            What::Start
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "widget-system-end" => {
            st.cfg.bar.order = vec![Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps];
            st.cfg.bar.merge_gauges();
            for (p, name) in st.top.iter_mut().zip(["Code", "Telegram", "Figma"]) {
                p.exe = format!(r"C:\Program Files\{name}\{name}.exe");
            }
            st.ending = Some(st.top[1].exe.clone());
            What::Widget(Island::System)
        }
        "bar-system" | "widget-system" | "widget-system-two" | "widget-system-find" | "widget-system-mixed" | "widget-system-held" | "widget-system-big" => {
            st.cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Network, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk];
            st.cfg.bar.merge_gauges();
            if name == "widget-system-two" {
                (st.cfg.bar.gauges.disk, st.cfg.bar.gauges.by) = (false, smooth_core::config::TopBy::Memory);
            }
            if name == "widget-system-held" {
                for n in [0, 3] {
                    let p = &mut st.top[n];
                    p.exe = format!(r"C:\Program Files\{0}\{0}.exe", ["Opera", "", "", "Telegram"][n]);
                }
            }
            // Three of the programs have a window open; "mixed" lists them by what they take, wherever they are.
            for (n, p) in st.top.iter().enumerate().filter(|(n, _)| [1, 3, 9].contains(n)) {
                st.wins.push(os::wins::Win { hwnd: 900 + n as isize, title: "Window".into(), aumid: String::new(), exe: p.exe.clone(), pid: 1, minimized: false, monitor: 1 });
            }
            st.cfg.bar.gauges.open_first = name != "widget-system-mixed";
            if name == "widget-system-held" {
                st.held = vec![st.top[3].exe.clone(), st.top[0].exe.clone()];
            }
            if name == "widget-system-big" {
                (st.cfg.bar.resources_w, st.cfg.bar.resources_h) = (780.0, 980.0);
            }
            if name == "widget-system-find" {
                (st.field, st.find_open) = (Some(Field::Processes), true);
                st.drafts.insert(Field::Processes, TextBox::new("e"));
            }
            if name == "bar-system" {
                return Some(vec![]);
            }
            What::Widget(Island::System)
        }
        "start-folded" | "start-unfolded" => {
            st.cfg.bar.start_folded = name == "start-folded";
            st.cfg.bar.start_fold_rows = 1;
            st.cfg.bar.start_pins = Some(st.apps.iter().map(|a| a.id.clone()).collect());
            What::Start
        }
        "start-wide" => {
            (st.cfg.bar.start_w, st.cfg.bar.start_h) = (920.0, 480.0);
            What::Start
        }
        "start-small" | "start-large" => {
            st.cfg.bar.start_size = if name == "start-small" { smooth_core::config::StartSize::Small } else { smooth_core::config::StartSize::Large };
            What::Start
        }
        "start-folder" | "start-drag" => {
            let pins = crate::views::start::pinned(st);
            st.cfg.bar.start_pins = Some(pins.clone());
            let key = st.cfg.bar.new_folder(pins[1..4].to_vec(), "Work")?;
            let order = crate::views::start::pinned(st);
            if name == "start-folder" {
                st.start_folder = Some(key);
                st.drafts.insert(Field::Folder, TextBox::new("Work"));
            } else {
                st.start_drag = Some(StartDrag { id: order[0].clone(), order: order.clone(), at: (250.0, 95.0), into: Some(order[2].clone()) });
            }
            What::Start
        }
        "menu-bar" => What::Menu(Menu::Bar),
        "menu-clip" => What::Menu(Menu::Clip),
        "menu-part-handy" => What::Menu(Menu::Part(MenuPart::Handy)),
        "menu-part-panel" => What::Menu(Menu::Part(MenuPart::Panel)),
        "menu-part-power" => What::Menu(Menu::Part(MenuPart::Power)),
        // With the programs of this PC, for those of the graphics card.
        "menu-start-button" => {
            st.apps = os::apps::installed();
            What::Menu(Menu::StartButton)
        }
        "menu-folder" => {
            let pins = crate::views::start::pinned(st);
            st.cfg.bar.start_pins = Some(pins.clone());
            What::Menu(Menu::StartFolder(st.cfg.bar.new_folder(pins[1..4].to_vec(), "Work")?))
        }
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "weather-big" => {
            (st.cfg.bar.weather_w, st.cfg.bar.weather_h) = (820.0, 640.0);
            What::Weather
        }
        "weather-small" => {
            (st.cfg.bar.weather_w, st.cfg.bar.weather_h) = (1.0, 1.0);
            What::Weather
        }
        "weather-tall" => {
            (st.cfg.bar.weather_w, st.cfg.bar.weather_h) = (400.0, 860.0);
            What::Weather
        }
        "weather-wide" => {
            (st.cfg.bar.weather_w, st.cfg.bar.weather_h) = (1180.0, 760.0);
            What::Weather
        }
        "air" => What::Widget(Island::Air),
        "air-big" => {
            (st.cfg.bar.air_w, st.cfg.bar.air_h) = (620.0, 900.0);
            What::Widget(Island::Air)
        }
        "air-small" => {
            (st.cfg.bar.air_w, st.cfg.bar.air_h) = (1.0, 1.0);
            What::Widget(Island::Air)
        }
        "settings-screens" | "menu-isle" | "menu-isle-pill" | "menu-status" | "menu-layout" | "menu-screens" | "menu-clip-screens" => {
            let one = |n: isize, name: &str, x, size| os::power::Display { monitor: n, key: n.to_string(), name: name.into(), at: (x, 0), size, primary: n == 1 };
            st.displays = vec![one(1, "DELL U2723QE", 0, (3840, 2160)), one(2, "LG ULTRAGEAR", 3840, (2560, 1440)), one(3, "", -1920, (1920, 1080))];
            st.cfg.bar.screens_off = vec!["3".into()];
            for (i, rim, at) in [(Island::Weather, Rim::Top, 0.0), (Island::Ai, Rim::Top, 1.0), (Island::Github, Rim::Left, 0.5)] {
                st.cfg.bar.put(i, rim, at);
            }
            st.cfg.bar.house(Island::Github, Some("2"));
            let (keys, nook) = (st.bar_keys(), st.cfg.bar.nook(Island::Weather));
            st.cfg.bar.tuck("1", &keys, nook, true);
            match name {
                "menu-isle" => What::Menu(Menu::Isle(Island::Github)),
                "menu-layout" => What::Menu(Menu::Isle(Island::Layout)),
                "menu-status" => What::Menu(Menu::Isle(Island::Status)),
                "menu-isle-pill" => What::Menu(Menu::Isle(Island::Pill)),
                "menu-screens" => What::Menu(Menu::Part(MenuPart::Screens(Island::Github))),
                "menu-clip-screens" => What::Menu(Menu::Clip),
                _ => What::Settings(Page::Bar),
            }
        }
        "settings-reset" => {
            st.reset_kept = true;
            What::Settings(Page::General)
        }
        "tip-reset" => What::Tip(tr("Looks, bar, shortcuts and the rest become as at the first start").into()),
        "tip-snip" => What::Tip(format!("{}\tWin+Shift+S", tr("Take a screenshot"))),
        "tip-back" => What::Tip(tr("Works after a reset: puts everything back as it was").into()),
        "tip-back-kept" => What::Tip(tr("Puts everything back as it was before the reset").into()),
        "menu-reset" => What::Menu(Menu::Reset),
        "menu-language" => What::Menu(Menu::Language),
        "settings-clean" | "settings-clean-sure" => {
            use smooth_core::config::Litter;
            let mb = |n: u64| n << 20;
            let mut f = os::clean::Found { open: vec!["Chrome"], ..Default::default() };
            for (l, n) in Litter::ALL.into_iter().zip([mb(1840), mb(5200), mb(912), mb(64), mb(2300), mb(3)]) {
                f.sizes[l as usize] = n;
            }
            st.clean.found = Some(f);
            if name.ends_with("sure") {
                st.cfg.cleaning.cookies = true;
                st.clean.sure = true;
            }
            What::Settings(Page::Clean)
        }
        "home-pictures" => {
            copy(st);
            st.stash.items.retain(|i| matches!(i.kind, StashKind::Image(_)));
            What::Home
        }
        // Keys of every kind: being recorded, changed, taken by something else.
        "settings-keys-changed" => {
            use smooth_core::shortcut::{Action, Combo};
            for (a, k) in [(Action::Home, "Win+D"), (Action::Quick, "Ctrl+Alt+Q"), (Action::Calendar, "Alt+C"), (Action::Weather, "Win+Alt+F6")] {
                st.cfg.shortcuts.set(a, Combo::parse(k));
            }
            st.cfg.shortcuts.set(Action::Clips, None);
            st.recording = Some(Action::Resources);
            What::Settings(Page::Keys)
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "widget-apps" | "menu-away" | "bar-away" => {
            st.cfg.bar.hidden_apps = vec!["Notes".into(), "MSEdge".into(), "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into()];
            st.tasks.retain(|t| !st.cfg.bar.hidden_apps.contains(&t.id));
            match name {
                "widget-apps" => What::Widget(Island::Apps),
                "menu-away" => What::Menu(Menu::App("Notes".into())),
                _ => return Some(vec![]),
            }
        }
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if !mode.starts_with("music") {
                    st.track = None;
                }
                if mode == "music-app" {
                    st.cover = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "music-timer" | "timer-alarm" | "music-both" | "music-bare" => {
                        st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true });
                        let now = os::util::local_now();
                        st.alarm = (mode != "music-timer").then_some(smooth_core::store::Alarm { at: now + 25_953, set: now - 3000 });
                        st.cfg.bar.count_icon = mode != "music-bare";
                    }
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        views::set_shape(&st.cfg);
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, loose: false };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Glide Island updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

/// Around a panel, enough for its shadow.
const ROOM: f32 = 56.0;
fn glass(p: &mut Painter, st: &State, what: &What, r: Rect, radius: f32) {
    // The shadow as the compositor puts it together.
    let look = crate::overlay::shadow_look(st.cfg.look.shadow, st.pal.dark);
    if look.shown() {
        let m = look.reach().ceil();
        let (w, h, px) = smooth_compose::glass::shadow_pixels(r.w, r.h, m, radius, &look);
        p.image_stretch(&Bitmap::new(w, h, px), rect(r.x - m, r.y - m, r.w + 2.0 * m, r.h + 2.0 * m), 1.0);
    }
    // The painter would round this corner by the settings once more; it has been through that already.
    smooth_compose::painter::with_round(1.0, || {
        let pal = st.glass_pal(what);
        p.fill_gradient(r, radius, &[(0.0, pal.tint.0), (1.0, pal.tint.1)], false);
        p.stroke(r, radius, 1.0, pal.rim);
    });
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        out = views::page(p, st, ctx, w);
        if let Some((r, c)) = out.pill {
            p.fill(r, r.h / 2.0, c);
        }
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, st, &s.draw, s.r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text_fade(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            // SMOOTH_SCROLL=400 shows a long page further down.
            let down = std::env::var("SMOOTH_SCROLL").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            let down = down.clamp(0.0, (h - r.h).max(0.0));
            p.clip(r);
            p.inner(rect(r.x, r.y - down, r.w, h), |p| {
                let mut ui = Ui::new(p, st, views::inside(st, ctx, w));
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    views::set_shape(&st.cfg);
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, loose: !st.loose.is_empty() };
    let grown = list.first().and_then(|w| Some((crate::overlay::grows_from(st, w)?, w)));
    let (w, h) = match list.first().filter(|_| grown.is_none()) {
        None if grown.is_some() => (ctx.w, ctx.h),
        None if !st.cfg.bar.docks.is_empty() => (ctx.w, ctx.h),
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 2.0 * ROOM, s.1 + 2.0 * ROOM)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first().filter(|_| grown.is_none()) {
            None => {
                let grows = grown.map(|(i, w)| (i, views::size(st, sh, ctx, w)));
                let mut all = layout::islands(st, sh, &mut ctx, grows);
                // The panel lies above the others.
                all.sort_by_key(|p| grown.is_some_and(|g| g.0 == p.0));
                if let Some(r) = layout::plate(st, ctx, &all) {
                    let (r, q) = layout::plate_glass(st, r);
                    glass(p, st, &What::Island(Island::Apps), r.offset(0.0, h - ctx.h), q);
                }
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = grown.filter(|g| g.0 == i).map_or(What::Island(i), |g| g.1.clone());
                    if !layout::on_plate(st, i) || !matches!(what, What::Island(_)) {
                        glass(p, st, &what, r, views::radius(&what, r.h.min(r.w)));
                    }
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(ROOM, ROOM, w - 2.0 * ROOM, h - 2.0 * ROOM);
                glass(p, st, x, r, views::radius(x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    st.paint = State::paint_of(&st.cfg.look.paint, st.pal.accent, None);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
        input: "m".into(),
        inputs: vec![dev("m", "Microphone", false), dev("v", "Voicemeeter Out B1", false)],
        mic_muted: false,
    };
    let (hkl, code, short, country, name) = if smooth_core::i18n::russian() { (0x0419_0419, "rus", "ru", "RU", "Русский") } else { (0x0409_0409, "eng", "en", "US", "English") };
    st.layout = Some(os::keyboard::Layout { hkl, code: code.into(), short: short.into(), country: country.into(), name: name.into(), count: 2 });
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    // Every program that runs, as the sampler gives them: the hungriest first, and many small ones after.
    let small = ["svchost", "dwm", "csrss", "lsass", "fontdrvhost", "sihost", "ctfmon", "taskhostw", "SearchHost", "StartMenuExperienceHost", "RuntimeBroker", "TextInputHost", "audiodg", "spoolsv"];
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80), ("winhlp32", 0.0, 60), ("bfsvc", 0.0, 40)]
        .into_iter()
        .chain(small.iter().enumerate().map(|(i, n)| (*n, 0.006 - i as f32 * 0.0004, 640 - i as u64 * 40)))
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20, io: (p.2 as f64 * 1700.0) % 3.1e6 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30), timed: true }];
    st.air = Some(smooth_core::feeds::Air { aqi: 128, main: "PM2.5", city: "Krakow".into(), at: utc - 1500 });
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
        rain: (0..7).map(|i| [(40.0, 2.4), (85.0, 11.0), (0.0, 0.0)][i % 3]).collect(),
        more: Some(smooth_core::feeds::More { gusts: 31.0, from: 290.0, pressure: 991.0, sea: 1017.0, clouds: 70.0, dew: 9.4, sight: 23260.0, uv: 4.2, sunrise: 478, sunset: 964 }),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), own: vec![] };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}

/// Makes liquid glass of every kind on the live backdrop and says what the compositor took of it, without showing
/// anything: `smooth --check-glass`.
pub fn check_glass(look: &str) -> Result<()> {
    use smooth_compose::{Backdrop, Glass, GlassStyle, Shape};
    use smooth_core::config::{Liquid, LiquidPreset};
    use windows::core::Interface;
    use windows::UI::Composition::{CompositionBrush, CompositionDrawingSurface};
    // The queue has to live as long as the compositor.
    let _queue = unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?
    };
    let gfx = Gfx::new()?;
    if let Some(out) = look.strip_prefix("lens:") {
        return look_at_lens(&gfx, out);
    }
    if !look.is_empty() {
        return look_at_glass(&gfx, look);
    }
    let st = demo(true, None, None);
    // A picture to stand for the wallpaper and for the screen.
    let picture = gfx.layer()?;
    picture.paint(600.0, 200.0, 1.0, |p| p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true))?;
    picture.stretch()?;
    let wall: CompositionBrush = picture.brush().cast()?;
    let screen: CompositionDrawingSurface = picture.brush().Surface()?.cast()?;
    let kinds = [("live", Backdrop::Live), ("wallpaper", Backdrop::Wallpaper(wall)), ("screen", Backdrop::Screen(screen))];
    for (kind, backdrop) in kinds {
        for preset in LiquidPreset::ALL {
            let mut l = Liquid::default();
            l.apply(preset);
            let style = GlassStyle::new(&gfx, backdrop.clone(), 1.25, Default::default(), crate::overlay::liquid(&l), true)?;
            let g = Glass::new(&gfx, (1200.0, 400.0))?;
            g.move_to(Shape { rect: rect(100.0, 300.0, 420.0, 52.0), radius: 26.0 }, None)?;
            g.style(&style, &st.pal)?;
            let first = g.made();
            // Another shape, so that the edge is drawn again and handed to the backdrop.
            g.move_to(Shape { rect: rect(100.0, 40.0, 380.0, 240.0), radius: 18.0 }, None)?;
            println!("{kind} {preset:?}: {first}");
        }
    }
    // The real screen, for a moment.
    let m = os::util::monitors().into_iter().next();
    match m.map(|m| smooth_compose::Screen::new(&gfx.compositor, (m.x, m.y, m.w, m.h), &[])) {
        Some(Ok(screen)) => {
            let until = Instant::now() + Duration::from_millis(1500);
            while Instant::now() < until {
                unsafe {
                    use windows::Win32::UI::WindowsAndMessaging::*;
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let s = screen.surface.SizeInt32()?;
            println!("screen {}x{}: {} pictures in 1.5 s", s.Width, s.Height, screen.frames());
        }
        Some(Err(e)) => println!("screen: {} {:?}", e.message(), e.code()),
        None => println!("screen: no monitor"),
    }
    Ok(())
}

/// A picture of the first screen as it is, Smooth included: `smooth --shot out.png`.
pub fn shot(out: &str, window: bool) -> Result<()> {
    let m = os::util::monitors().into_iter().next().ok_or_else(windows::core::Error::empty)?;
    let (w, h, bgra) = if window {
        // The window the running copy shows itself in: the one without a title.
        use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
        let found = unsafe { FindWindowExW(None, None, crate::win::CLASS, windows::core::w!("")) }?;
        smooth_compose::screen::snapshot_window(found.0 as isize)?
    } else {
        smooth_compose::screen::snapshot((m.x, m.y, m.w, m.h))?
    };
    // A screen has no see-through parts.
    let bgra = bgra.chunks(4).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    os::image::save_png(std::path::Path::new(out), &Pixels { w, h, bgra })
}

/// Liquid glass of each kind over the real screen, in a window of its own, captured into `out`: to look at the glass
/// that bends what is behind it without the running copy.
fn look_at_glass(gfx: &Rc<Gfx>, out: &str) -> Result<()> {
    use smooth_compose::{Backdrop, Glass, GlassStyle, Screen, Shape};
    use smooth_core::config::{Liquid, LiquidPreset};
    use windows::core::{w, Interface};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let m = os::util::monitors().into_iter().next().ok_or_else(windows::core::Error::empty)?;
    let st = demo(true, None, None);
    let c = &gfx.compositor;
    let (ww, wh) = (1180, 560);
    let window = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!(""),
            WS_POPUP | WS_VISIBLE,
            m.x,
            m.y,
            ww,
            wh,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?
    };
    let shown = (|| -> Result<()> {
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(window, false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let screen = Screen::new(c, (m.x, m.y, m.w, m.h), &[])?;
        let overlay = (m.w as f32, m.h as f32);
        let mut kept = vec![];
        let pieces = [
            (rect(40.0, 40.0, 560.0, 64.0), 32.0, LiquidPreset::Ios),
            (rect(40.0, 140.0, 520.0, 380.0), 26.0, LiquidPreset::Ios),
            (rect(620.0, 40.0, 240.0, 220.0), 22.0, LiquidPreset::Frosted),
            (rect(900.0, 40.0, 240.0, 220.0), 22.0, LiquidPreset::Soft),
            (rect(620.0, 300.0, 520.0, 64.0), 32.0, LiquidPreset::Off),
            (rect(620.0, 400.0, 520.0, 120.0), 28.0, LiquidPreset::Frosted),
        ];
        for (r, radius, preset) in pieces {
            let mut l = Liquid::default();
            l.apply(preset);
            let style = GlassStyle::new(gfx, Backdrop::Screen(screen.surface.clone()), 1.25, Default::default(), crate::overlay::liquid(&l), true)?;
            let g = Glass::new(gfx, overlay)?;
            g.move_to(Shape { rect: r, radius }, None)?;
            g.style(&style, &st.pal)?;
            g.show()?;
            root.Children()?.InsertAtTop(&g.root)?;
            println!("{preset:?}: {}", g.made());
            kept.push((g, style));
        }
        let until = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < until {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        println!("{} pictures of the screen", screen.frames());
        let (w, h, bgra) = smooth_compose::screen::snapshot_window(window.0 as isize)?;
        let bgra = bgra.chunks(4).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        os::image::save_png(std::path::Path::new(out), &Pixels { w, h, bgra })
    })();
    unsafe {
        let _ = DestroyWindow(window);
    }
    shown
}

/// Rows of squares that follow a pointer standing still in the middle, one row for each way that follows it, and
/// rows caught in the middle of what the others do, in a window of their own captured into `out`:
/// `smooth --check-glass lens:out.png`. The compositor refuses an expression it cannot read, so this also checks them.
fn look_at_lens(gfx: &Rc<Gfx>, out: &str) -> Result<()> {
    use smooth_compose::parts::Lens;
    use smooth_core::config::Hover;
    use windows::core::{h, w, Interface};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::UI::Composition::Visual;
    use windows_numerics::{Vector2, Vector3};
    let m = os::util::monitors().into_iter().next().ok_or_else(windows::core::Error::empty)?;
    let c = &gfx.compositor;
    let (ww, wh) = (760, 4 * 90 + 40);
    let window = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!(""),
            WS_POPUP | WS_VISIBLE,
            m.x,
            m.y,
            ww,
            wh,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?
    };
    let shown = (|| -> Result<()> {
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(window, false)? };
        let root = c.CreateSpriteVisual()?;
        root.SetSize(Vector2 { X: ww as f32, Y: wh as f32 })?;
        root.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 255, R: 238, G: 240, B: 246 })?)?;
        target.SetRoot(&root)?;
        let lens = Lens::new(gfx)?;
        let (icon, slot, n) = (40.0, 66.0, 9);
        let left = (ww as f32 - slot * n as f32) / 2.0;
        lens.follow(left + slot * 4.5)?;
        lens.props.InsertScalar(h!("k"), 1.0)?;
        let colours = [(91, 141, 239), (242, 153, 74), (39, 174, 96), (235, 87, 87), (155, 81, 224)];
        let styles = [Hover::Magnify, Hover::Lift, Hover::Sway, Hover::Jelly];
        let mut kept = vec![];
        for (row, style) in styles.into_iter().enumerate() {
            let ground = 30.0 + row as f32 * 90.0 + 70.0;
            let line = c.CreateSpriteVisual()?;
            line.SetOffset(Vector3 { X: left, Y: ground + 2.0, Z: 0.0 })?;
            line.SetSize(Vector2 { X: slot * n as f32, Y: 2.0 })?;
            line.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 60, R: 0, G: 0, B: 0 })?)?;
            root.Children()?.InsertAtTop(&line)?;
            for i in 0..n {
                let holder = c.CreateContainerVisual()?;
                holder.SetOffset(Vector3 { X: left + slot * (i as f32 + 0.5) - icon / 2.0, Y: ground - icon, Z: 0.0 })?;
                holder.SetSize(Vector2 { X: icon, Y: icon })?;
                holder.SetCenterPoint(Vector3 { X: icon / 2.0, Y: icon, Z: 0.0 })?;
                let pic = c.CreateSpriteVisual()?;
                pic.SetSize(Vector2 { X: icon, Y: icon })?;
                pic.SetCenterPoint(Vector3 { X: icon / 2.0, Y: icon, Z: 0.0 })?;
                let (r, g, b) = colours[i % colours.len()];
                pic.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 255, R: r, G: g, B: b })?)?;
                holder.Children()?.InsertAtTop(&pic)?;
                root.Children()?.InsertAtTop(&holder)?;
                if let Some(s) = crate::surface::lens_units(style) {
                    lens.attach(&holder.cast()?, s)?;
                } else if i == 4 {
                    let v: Visual = pic.cast()?;
                    let long = Duration::from_millis(1200);
                    match style {
                        Hover::Lift => smooth_compose::play::bump(&v, h!("Offset.Y"), 0.0, -5.0, long * 2, Duration::ZERO)?,
                        Hover::Sway => smooth_compose::play::rock(&v, 12.0, long * 2, Duration::ZERO)?,
                        Hover::Jelly => smooth_compose::play::jelly(&v, long * 2, Duration::ZERO)?,
                        _ => {}
                    }
                }
                kept.push(holder);
            }
            println!("{style:?}: started");
        }
        let until = Instant::now() + Duration::from_millis(560);
        while Instant::now() < until {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let (w, h, bgra) = smooth_compose::screen::snapshot_window(window.0 as isize)?;
        let bgra = bgra.chunks(4).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        os::image::save_png(std::path::Path::new(out), &Pixels { w, h, bgra })
    })();
    unsafe {
        let _ = DestroyWindow(window);
    }
    shown
}

/// What the bar would make of the pins and windows as they are now: `smooth --check-tasks`. A pin and a window of
/// the same app have to come out under one name, or the app stands on the bar twice.
pub fn check_tasks() {
    // As on the thread the running copy reads them on.
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let shortcuts = os::apps::taskbar_pins();
    let apps = os::apps::installed();
    let list: Vec<(&str, &str)> = apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let ids: Vec<String> = shortcuts.iter().map(|s| s.id.clone()).collect();
    let pins = smooth_core::tasks::mend(&ids, &shortcuts, &list);
    println!("{} apps, {} pins", apps.len(), shortcuts.len());
    for (s, p) in shortcuts.iter().zip(&pins) {
        println!("pin {:?}\n    program {:?}\n    file {:?}\n    -> {p:?}", s.id, s.program, s.file);
    }
    for w in os::wins::Lister::default().list() {
        let own = smooth_core::tasks::own_shortcut(&w.aumid, &shortcuts, &list).map(str::to_string);
        let app = smooth_core::tasks::match_app(&w.aumid, &w.exe, &list).map(|i| apps[i].id.clone());
        let id = own.clone().or(app.clone()).unwrap_or_else(|| if w.exe.is_empty() { w.aumid.clone() } else { w.exe.clone() });
        let mark = if pins.contains(&id) { "pinned" } else { "NOT A PIN" };
        println!("window {:?}\n    aumid {:?}\n    exe {:?}\n    own {own:?} app {app:?}\n    -> {id:?} ({mark})", w.title, w.aumid, w.exe);
    }
    let t = Instant::now();
    match os::apps::start_pins() {
        Some(start) => println!("{} pins in Start, read in {:.1} s", start.len(), t.elapsed().as_secs_f32()),
        None => println!("the pins of Start could not be read ({:.1} s)", t.elapsed().as_secs_f32()),
    }
}

/// The batteries as the charge island would show them, and the HID collections of the dongles: `smooth --check-charge`.
pub fn check_charge() {
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    // Every HID device, with the vendor channels a battery question could go to.
    let all = os::hid::list();
    let mut devices: Vec<(u16, u16, String)> = all.iter().map(|c| (c.vid, c.pid, c.product.clone())).collect();
    devices.sort();
    devices.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    for (vid, pid, product) in &devices {
        println!("{vid:04x}:{pid:04x} {product:?}");
        for c in all.iter().filter(|c| c.vid == *vid && c.pid == *pid && c.page >= 0xFF00) {
            println!("    if {:?} {:04x}:{:04x} in {} out {} feat {}", c.iface, c.page, c.usage, c.input, c.output, c.feature);
        }
    }
    println!();
    let t = Instant::now();
    for c in os::charge::read() {
        println!("{:?} {:?} {}%{}", c.kind, c.name, c.level, if c.charging { " charging" } else { "" });
    }
    println!("read in {:.1} s", t.elapsed().as_secs_f32());
}

/// An app's icon as the bar gets it, written to a picture: `smooth --check-icon <app id or path> out.png`.
pub fn check_icon(key: &str, out: &str) {
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    if let Some(px) = std::env::var("SMOOTH_ICON_PX").ok().and_then(|v| v.parse().ok()) {
        crate::icons::SIZE.store(px, std::sync::atomic::Ordering::Relaxed);
    }
    match crate::icons::load(key) {
        Some(p) => {
            println!("{}x{}", p.w, p.h);
            if let Err(e) = os::image::save_png(std::path::Path::new(out), &p) {
                println!("{e}");
            }
        }
        None => println!("no icon"),
    }
}
