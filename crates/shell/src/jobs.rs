//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    /// Programs that wear another icon than their own, or no longer.
    Worn(Vec<os::worn::Worn>),
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Words((String, String), crate::state::Words),
    Liked(Option<bool>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    InUse(os::privacy::InUse),
    /// What is typed with now, and whether it was switched just now.
    Layout(Option<os::keyboard::Layout>, bool),
    /// Every layout that comes with Windows.
    Languages(Vec<os::keyboard::Known>),
    /// One was added to those switched between, or could not be; and the window it was chosen for.
    LayoutAdded(Box<os::keyboard::Known>, isize, bool),
    /// Devices that say how charged they are.
    Charged(Vec<os::charge::Charged>),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    /// The screen shows a new frame, as was asked for.
    Frame,
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    /// What is pinned in the Start menu of Windows.
    /// The pins of the Start menu of Windows; `None` when they could not be read.
    StartPins(Option<Vec<smooth_core::tasks::Shortcut>>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    /// What was asked for and narrowed to, what was found, and whether that is all.
    Files(String, os::files::Only, Vec<os::files::Hit>, bool),
    Weather(Option<Weather>),
    /// For which key and place it was asked, as either may have changed since.
    Air(String, (f64, f64), Result<feeds::Air, feeds::AirTrouble>),
    /// What is in it, for which place.
    AirMore((f64, f64), Option<feeds::AirMore>),
    /// The games of all launchers, and the launchers there are.
    Jumps(String, os::jumps::Jumps),
    Games(Vec<os::apps::Game>, Vec<smooth_core::config::Launcher>),
    GameAdded(smooth_core::config::OwnGame),
    /// A picture for a note, as a file among the notes.
    JotPicture(Option<u64>, String),
    /// The program to open at the end of a timer, an alarm or a reminder.
    FinishPicked(crate::state::For, String),
    /// The picture chosen for a game added by hand.
    GameCover(String, String),
    /// What could be cleared away; and, after a cleaning, what was.
    Cleaned(os::clean::Found, Option<os::clean::Found>),
    /// Copied by the person from the website of IQAir.
    AirKey(String),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// The picture beside the name in Start, unless the choice was dropped.
    ChosenMe(Option<String>),
    /// Profiles were written to this file, or why not; nothing if the choice was dropped.
    ProfilesOut(Option<Result<String, String>>),
    /// The profiles found in a file, the same way.
    ProfilesIn(Option<Vec<smooth_core::config::Profile>>),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Says when the next frame is there, once for each time it is asked; no more than some 75 times a second, which
/// is enough for what is painted again on every one of them.
pub fn pace(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("pace", move || {
        let mut last = Instant::now();
        while rx.recv().is_ok() {
            while rx.try_recv().is_ok() {}
            loop {
                if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
                    std::thread::sleep(Duration::from_millis(15));
                }
                if last.elapsed() >= Duration::from_millis(12) {
                    break;
                }
            }
            last = Instant::now();
            link.send(Msg::Frame);
        }
    });
    tx
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<String>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<String>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok(key) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String) {
        let _ = self.0.send(key);
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = os::clipboard::holds_shot() || is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => smooth_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// Measures the computer when asked; with `Some`, it also lists the hungriest programs by that measure.
pub fn stats(link: &Link) -> Sender<Option<os::stats::By>> {
    let (tx, rx) = channel::<Option<os::stats::By>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut top) = rx.recv() {
            while let Ok(t) = rx.try_recv() {
                top = t;
            }
            let now = s.sample();
            link.send(Msg::Stats(now, top.map(|m| s.all(m))));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Steam puts shortcuts of its own into the Start menu.
            if !v.iter().any(|a| a.name == g.name) {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) != turn {
            return;
        }
        link.send(Msg::Apps(v));
        // Takes a moment, as it asks PowerShell, and behind the lock screen up to its time limit: the apps, and
        // the pins of the bar that need them, do not wait for it.
        let start = os::apps::start_pins();
        if APPS.load(SeqCst) == turn {
            link.send(Msg::StartPins(start));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}

/// Unpins in the Start menu of Windows as well. Its menus want a thread of the kind Explorer has,
/// so this one gets its own.
pub fn windows_start_unpin(id: String) {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    let _ = std::thread::Builder::new().name("start pin".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        os::apps::unpin_from_start(&id);
        CoUninitialize();
    });
}
/// Reads the pins of the Start menu of Windows again whenever it keeps a change. It says nothing
/// itself, but it writes its file.
pub fn watch_start(link: &Link) {
    let link = link.clone();
    thread("start watch", move || {
        let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
        let dir = PathBuf::from(local).join(r"Packages\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\LocalState");
        let stamp = || ["start2.bin", "start.bin"].iter().filter_map(|f| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok()).max();
        let mut was = stamp();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let now = stamp();
            if now != was {
                // Several writes come close together.
                std::thread::sleep(Duration::from_millis(700));
                was = stamp();
                link.send(Msg::StartPins(os::apps::start_pins()));
            }
        }
    });
}
pub fn languages(link: &Link) {
    let link = link.clone();
    thread("languages", move || link.send(Msg::Languages(os::keyboard::known())));
}
pub fn add_layout(link: &Link, k: os::keyboard::Known, window: isize) {
    let link = link.clone();
    thread("add layout", move || {
        let ok = os::keyboard::add(&k);
        link.send(Msg::LayoutAdded(Box::new(k), window, ok));
    });
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String, only: os::files::Only) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        let mut hits = os::files::search(&query, only, MAX).unwrap_or_default();
        let full = hits.len() >= MAX;
        if current() {
            link.send(Msg::Files(query.clone(), only, hits.clone(), full));
        }
        if !full && current() {
            hits.extend(os::files::elsewhere(&query, only, MAX - hits.len()));
            if current() {
                link.send(Msg::Files(query, only, hits, true));
            }
        }
    });
}

/// The words of a song: of that recording, or else of one like it.
pub fn words(link: &Link, title: &str, artist: &str, secs: f64) {
    use crate::state::Words;
    use smooth_core::lyrics;
    let (link, title, artist) = (link.clone(), title.to_string(), artist.to_string());
    thread("words", move || {
        let ask = |url: &str| match os::web::get(url) {
            Ok(j) => Ok(serde_json::from_str::<serde_json::Value>(&j).unwrap_or_default()),
            Err(e) if os::web::missing(&e) => Ok(Default::default()),
            Err(e) => Err(e),
        };
        let found = ask(&lyrics::exact(&title, &artist, secs)).and_then(|v| match lyrics::read(&v) {
            Some(l) => Ok(Some(l)),
            // Known, and without words.
            None if v["instrumental"].as_bool() == Some(true) => Ok(None),
            None => ask(&lyrics::similar(&title, &artist)).map(|v| lyrics::best(&v, secs)),
        });
        let w = match found {
            Ok(Some(l)) => Words::Found(l),
            Ok(None) => Words::None,
            Err(_) => Words::Silent,
        };
        link.send(Msg::Words((title, artist), w));
    });
}
pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day,wind_gusts_10m,wind_direction_10m,surface_pressure,pressure_msl,cloud_cover,dew_point_2m,visibility&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,uv_index_max,sunrise,sunset&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn air(link: &Link, t: &Town, key: &str) {
    let (link, key, at) = (link.clone(), key.to_string(), (t.lat, t.lon));
    thread("air", move || {
        let r = ask_air(Some(at), &key);
        let there = r.is_ok();
        link.send(Msg::Air(key, at, r));
        if there {
            let url = format!(
                "https://air-quality-api.open-meteo.com/v1/air-quality?latitude={:.3}&longitude={:.3}&current=pm2_5,pm10,ozone,nitrogen_dioxide,sulphur_dioxide,carbon_monoxide&hourly=us_aqi&timezone=auto&past_days=1&forecast_days=1",
                at.0, at.1
            );
            link.send(Msg::AirMore(at, os::web::get(&url).ok().and_then(|j| feeds::air_more(&j))));
        }
    });
}
/// Without a place IQAir answers for wherever the connection seems to be.
pub fn ask_air(at: Option<(f64, f64)>, key: &str) -> Result<feeds::Air, feeds::AirTrouble> {
    let at = at.map(|(lat, lon)| format!("lat={lat:.3}&lon={lon:.3}&")).unwrap_or_default();
    match os::web::get(&format!("https://api.airvisual.com/v2/nearest_city?{at}key={}", smooth_core::search::encode(key))) {
        Ok(j) => feeds::air(&j).ok_or(feeds::AirTrouble::Silent),
        Err(e) => Err(feeds::AirTrouble::of(os::web::refused(&e))),
    }
}
/// The files last opened in a program and what it offers, for its menu.
pub fn jumps(link: &Link, id: String, others: Vec<String>) {
    let link = link.clone();
    thread("jumps", move || {
        let j = os::jumps::of(&[vec![id.clone()], others].concat());
        link.send(Msg::Jumps(id, j));
    });
}
pub fn games(link: &Link) {
    let link = link.clone();
    thread("games", move || {
        let mut v = os::apps::games_played();
        v.extend(os::launchers::games());
        let there = os::launchers::installed();
        // Some launchers do not say how big a game is. Counting takes a while, so once is enough while the program runs.
        static SIZES: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
        let known = |v: &mut Vec<os::apps::Game>| {
            let sizes = SIZES.lock().unwrap_or_else(|e| e.into_inner());
            v.iter_mut().filter(|g| g.size == 0).for_each(|g| g.size = sizes.get(&g.place).copied().unwrap_or(0));
        };
        known(&mut v);
        link.send(Msg::Games(v.clone(), there.clone()));
        let unknown: Vec<_> = v.iter().filter(|g| g.size == 0 && !g.place.is_empty()).map(|g| g.place.clone()).collect();
        let mut more = false;
        for place in unknown {
            let size = os::files::weight(std::path::Path::new(&place));
            more |= size > 0;
            SIZES.lock().unwrap_or_else(|e| e.into_inner()).insert(place, size);
        }
        if more {
            known(&mut v);
            link.send(Msg::Games(v, there));
        }
    });
}
pub fn add_game(link: &Link) {
    let link = link.clone();
    thread("add game", move || {
        if let Some(g) = crate::pick::game() {
            link.send(Msg::GameAdded(g));
        }
    });
}
pub fn finish_program(link: &Link, of: crate::state::For) {
    let link = link.clone();
    thread("pick program", move || {
        if let Some(g) = crate::pick::game() {
            link.send(Msg::FinishPicked(of, g.path));
        }
    });
}
/// A picture for a note: one that was copied, or one to pick. It is kept as a file of its own.
pub fn note_picture(link: &Link, id: Option<u64>, from: Option<os::clipboard::Clip>) {
    use os::clipboard::Clip;
    let link = link.clone();
    thread("note picture", move || {
        let paths = match from {
            None => crate::pick::file().into_iter().collect(),
            Some(Clip::Files(f)) => f,
            Some(Clip::Image(p)) => {
                if let Some(p) = os::image::png(&p).ok().and_then(|b| kept(&b, "png")) {
                    link.send(Msg::JotPicture(id, p));
                }
                return;
            }
            Some(Clip::Png(b)) => {
                if let Some(p) = kept(&b, "png") {
                    link.send(Msg::JotPicture(id, p));
                }
                return;
            }
            Some(Clip::Text(_)) => return,
        };
        for p in paths {
            let kind = std::path::Path::new(&p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !["png", "jpg", "jpeg", "webp", "bmp", "gif"].contains(&kind.as_str()) {
                continue;
            }
            if let Some(p) = std::fs::read(&p).ok().and_then(|b| kept(&b, &kind)) {
                link.send(Msg::JotPicture(id, p));
            }
        }
    });
}
fn kept(bytes: &[u8], kind: &str) -> Option<String> {
    let dir = crate::app::file("notes");
    std::fs::create_dir_all(&dir).ok()?;
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_micros();
    let path = dir.join(format!("{at}.{kind}"));
    smooth_core::store::write_atomic(&path, bytes).ok()?;
    Some(path.to_string_lossy().into_owned())
}
pub fn game_cover(link: &Link, key: String) {
    let link = link.clone();
    thread("game cover", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::GameCover(key, p));
        }
    });
}
/// Look at what could be cleared away, after clearing what `first` chooses.
pub fn clean(link: &Link, first: Option<smooth_core::config::Cleaning>) {
    let link = link.clone();
    thread("clean", move || {
        let gone = first.map(|c| os::clean::clean(&c));
        link.send(Msg::Cleaned(os::clean::look(), gone));
    });
}
pub fn towns(link: &Link, name: &str) {
    let lang = smooth_core::i18n::code();
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
/// The file where Claude Code keeps its state, the limits it last saw among it.
fn claude_state() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(d) => PathBuf::from(d).join(".claude.json"),
        None => PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".claude.json"),
    }
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let f = claude_file();
        let mut all: Vec<Plan> = std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, age(&f)?)).into_iter().collect();
        // What Claude Code keeps itself; `merge` below keeps whichever of the two is newer.
        all.extend(std::fs::read_to_string(claude_state()).ok().and_then(|t| usage::claude_cache(&t)));
        if let Some(s) = claude_stop() {
            all.iter_mut().for_each(|p| usage::stopped(p, s));
        }
        if cfg.codex {
            all.extend(codex());
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { t3: files.map(|_| t3.len()), own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        link.send(Msg::Limits(all, found));
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
/// The end of a file: what the tools write is repeated or comes last.
fn tail(f: &std::path::Path, most: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(f).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(most))).ok()?;
    let mut b = vec![];
    f.take(most).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}
/// What was read out of files that only grow: those that did not are not read again.
type Read<T> = Mutex<Vec<(PathBuf, u64, Option<T>)>>;
fn grown<T: Clone>(kept: &Read<T>, files: Vec<PathBuf>, read: impl Fn(&std::path::Path) -> Option<T>) -> Vec<T> {
    let mut kept = kept.lock().unwrap();
    let mut now = vec![];
    for f in files {
        // Asked of the file itself: the folder may not know yet of what is being written.
        let Ok(len) = std::fs::metadata(&f).map(|m| m.len()) else { continue };
        let old = kept.iter().find(|k| k.0 == f && k.1 == len).map(|k| k.2.clone());
        let v = old.unwrap_or_else(|| read(&f));
        now.push((f, len, v));
    }
    *kept = now;
    kept.iter().filter_map(|k| k.2.clone()).collect()
}
/// The latest word of Claude Code that a limit is used up.
fn claude_stop() -> Option<usage::Stop> {
    static KEPT: Read<usage::Stop> = Mutex::new(vec![]);
    let root = claude_state().parent()?.to_path_buf();
    let root = if std::env::var_os("CLAUDE_CONFIG_DIR").is_some() { root } else { root.join(".claude") }.join("projects");
    let day = os::util::now() - 86400;
    let list = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten();
    let talks = list(root).flat_map(|d| list(d.path())).filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"));
    let mut files: Vec<_> = talks.filter_map(|e| Some((age(&e.path())?, e.path()))).filter(|f| f.0 > day).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    let files = files.into_iter().take(16).map(|f| f.1).collect();
    grown(&KEPT, files, |f| usage::claude_stop(&tail(f, 256 << 10)?)).into_iter().max_by_key(|s| s.at)
}
fn codex() -> Option<Plan> {
    static KEPT: Read<Plan> = Mutex::new(vec![]);
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r".codex\sessions");
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    let files = files.into_iter().take(24).map(|f| f.1).collect();
    usage::furthest(grown(&KEPT, files, |f| usage::codex(&tail(f, 1 << 20)?, age(f)?)))
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}
/// Nothing that is a file of profiles is larger.
const PROFILES: u64 = 256 << 10;
/// Let the user say where, and write the profiles there.
pub fn export_profiles(link: &Link, name: String, text: String) {
    let link = link.clone();
    thread("profiles", move || {
        let path = crate::pick::save_profiles(&name);
        link.send(Msg::ProfilesOut(path.map(|path| std::fs::write(&path, text).map(|()| path).map_err(|e| e.to_string()))));
    });
}
pub fn import_profiles(link: &Link) {
    let link = link.clone();
    thread("profiles", move || {
        link.send(Msg::ProfilesIn(crate::pick::profiles().map(|path| {
            let small = std::fs::metadata(&path).is_ok_and(|m| m.len() <= PROFILES);
            let text = if small { std::fs::read_to_string(&path).unwrap_or_default() } else { String::new() };
            smooth_core::config::Profiles::import(&text)
        })));
    });
}
pub fn choose_me(link: &Link) {
    let link = link.clone();
    thread("profile picture", move || link.send(Msg::ChosenMe(crate::pick::file())));
}

#[cfg(test)]
mod real {
    /// Prints what is read from the files of this computer: `cargo test -p smooth-shell limits_here -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn limits_here() {
        let t = std::time::Instant::now();
        println!("codex {:?} in {:?}", super::codex(), t.elapsed());
        let t = std::time::Instant::now();
        println!("claude stop {:?} in {:?}", super::claude_stop(), t.elapsed());
        let t = std::time::Instant::now();
        let _ = (super::codex(), super::claude_stop());
        println!("again in {:?}", t.elapsed());
    }
}
