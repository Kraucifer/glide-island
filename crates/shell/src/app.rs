//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::screen::Trouble;
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, Edge, Glass, Hide, Island, MotionSpeed, MotionStyle, Nook, Rim, Seat, StartPlace, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    /// The first steps come back after what was opened on the way.
    Guide,
    /// See what there is to know about the song: its words, and whether it is liked.
    Song,
    /// The alarm has rung long enough.
    Ring,
    /// A second less until the computer shuts down.
    Leave,
    Hidden,
    /// The wheels of the timer turn.
    Dial,
    /// The things kept scroll in the main panel.
    Stash,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// The sign on Start turns into what was chosen for it, and back.
    ShowTurn(bool),
    /// The icon in the hand has not moved for a moment.
    Tear,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Air,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// A new version waits until nobody is at the computer.
    Install,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    /// The icons show how they answer the pointer now, after another way was chosen.
    ShowHover,
    /// Nothing plays after all, and there is no cover to come.
    NoTrack,
    NoCover,
    /// The next movement of the sign of Start is painted ahead of time, one after another.
    Signs,
    /// A screenshot that was asked for a few seconds ago.
    Snip,
    /// The pointer rests on a line of a menu that has a list of its own; it has left it.
    Side,
    Aside,
    /// It rests on a program, whose menu may be asked for next.
    Jumps,
    /// The settings come out once more, in the way just chosen.
    ShowAppear,
    /// Is the graphics card still well under the glass that looks at the screen?
    Glass,
    /// Say that this glass was not turned on again after a bad end.
    GlassLeft,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// The search among the programs grows or shrinks: one more picture of it.
    Grow,
    /// Look for the menu of a tray icon, to put our line over it.
    Beside,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// Nothing was pressed for the shortcut being recorded.
    Record,
}

/// The menu a program opens for its icon in the tray, and our line over it.
pub struct Beside {
    key: String,
    /// Whose icon it is, unless that is the shell.
    pid: Option<u32>,
    monitor: isize,
    /// Where it was asked for, in units of the interface and on the desktop.
    at: (f32, f32),
    spot: (i32, i32),
    since: Instant,
    /// What was open before, and who had the keyboard before and after the click.
    before: Vec<(isize, Rect)>,
    front: isize,
    held: isize,
    popup: Option<(isize, Rect)>,
    /// How many times in a row it was not there any more.
    gone: u8,
}
/// The menu of an icon opens where the pointer was, or almost.
fn opened(before: &[(isize, Rect)], now: &[(isize, Rect)], at: (i32, i32)) -> Option<(isize, Rect)> {
    now.iter().find(|p| !before.contains(p) && p.1.inset(-48.0, -48.0).contains(at.0 as f32, at.1 as f32)).copied()
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// How often the graphics card is looked after, in milliseconds.
const GLASS: u64 = 2000;
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;
/// After this many seconds without a key or the mouse nobody is at the computer.
const AWAY: u32 = 5 * 60;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub jots: bool,
    pub shelves: bool,
    pub searches: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
pub struct Landing {
    pub id: String,
    pub monitor: isize,
    /// The windows it had before.
    pub known: Vec<isize>,
    pub since: Instant,
}
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub heart: Sender<os::heart::Ask>,
    pub net: Sender<net::Cmd>,
    pub notes: Sender<notify::Cmd>,
    pub light: Sender<power::Cmd>,
    pub stats: Sender<Option<os::stats::By>>,
    pub clips: Sender<()>,
    pub loader: Loader,
    pub worn: Sender<Vec<os::worn::Wearer>>,
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
    /// Started because the user signed in, and when.
    pub signing_in: Option<Instant>,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    /// The step of the first run to come back to.
    pub guide: Option<u8>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    /// What waits for the next frame, and who tells when it is there.
    framed: Vec<Tick>,
    pace: std::sync::mpsc::Sender<()>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// When everything was last laid out.
    drawn: Instant,
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// The window pulled away from the bar that has the keyboard.
    pub on: Option<u8>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    /// The tile of the settings to give the keyboard to after the next painting.
    pub focus_tile: Option<crate::state::Page>,
    /// The button that turns the tiles into the list was pressed from the keyboard: it stands elsewhere now.
    pub focus_turn: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    beside: Option<Beside>,
    passing: Option<Passing>,
    /// Where the pointer was when the icon in the hand last moved.
    pub rested: (i32, i32),
    /// What was started here, and the screen its window is to open on.
    pub landing: Option<Landing>,
    /// What the player said in between two songs, believed after a moment.
    next_track: Option<Option<smooth_platform::media::Track>>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// An edge that is put away, called back by the pointer for as long as it stays there.
    pub peek: Option<(isize, Nook)>,
    /// Edges that windows reach, on each screen: with the bar set to leave when it is in the way.
    reached_nooks: Vec<(isize, Nook)>,
    pub game: bool,
    visible: bool,
    listening: bool,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    /// The glass looks at the screen, and `fuse` knows.
    fused: bool,
    /// The version that was to be put in place unseen, and whether what is being fetched came that way.
    tried: Option<Version>,
    pub by_itself: bool,
    pub tray_click: Option<(usize, Instant)>,
    /// When and where the top of the settings was last pressed: a second press soon after is a double click.
    pub title_click: Option<(Instant, f32, f32)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    /// The apps whose icons are looked after, as they were told last.
    wearers: Vec<os::worn::Wearer>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What the open note said before, for Ctrl+Z, and when that was.
    pub jot_was: Vec<crate::planner::Was>,
    /// Looks for what is written next at this character.
    pub jot_next: (usize, Vec<smooth_core::marks::Look>),
    /// What was being set as a program was looked for among the files, which closes the panels.
    pub picking: (Option<Dial>, Option<String>),
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    /// Where to take the scrolled part of the front panel after the next painting.
    pub jump: Option<f32>,
    /// The section of the settings to jump to, by name; how far down it is shows once they are painted.
    /// A row of the settings to go down to.
    pub seek_row: Option<String>,
    /// Like `jump`, but moving there: to a section of the settings picked on the left.
    pub glide: Option<f32>,
    /// The window a layout chosen in the picker goes to: the one that had the keys before the picker took them.
    pub layout_for: isize,
    /// How many times Space went down with Win held since the picker opened. Letting Win go after more than one
    /// chooses, as Alt+Tab does; after one the picker stays for the arrows, the wheel or a click.
    pub picks_held: u32,
    /// Where the island that is being carried is held.
    pub grip: Option<crate::input::Grip>,
    /// Where the island that is carried goes once it is let go.
    pub plan: Option<crate::input::Plan>,
    /// The app on the bar under the pointer, for icons that rise or swell there.
    pub hover_app: Option<String>,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// The Start menu of Windows could not be read, as it cannot behind the lock screen: try again when it is gone.
    start_unread: bool,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
}

/// The settings as they were before all of them were reset.
pub const BEFORE_RESET: &str = "config.before-reset.toml";

/// How long an alarm rings when nobody silences it.
const RING: Duration = Duration::from_secs(60);

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.account = util::account_picture().unwrap_or_default();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        // Those an older version wrote down.
        let codes = st.cfg.feeds.forget_codes && st.stash.forget_codes();
        st.jots = store::load(&file("notes.json"));
        st.shelves = store::load(&file("lists.json"));
        st.searches = store::load(&file("searches.json"));
        st.screen = store::load(&file("screen.json"));
        st.game_times = store::load(&file("games.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            heart: os::heart::start(link.post(Msg::Liked)),
            net: net::start(link.post(Msg::Net)),
            notes: notify::start(link.post(Msg::Notes)),
            light: power::brightness(link.post(Msg::Screens)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
            worn: os::worn::start(|| crate::icons::SIZE.load(Relaxed), link.post(Msg::Worn)),
        };
        let pace = jobs::pace(&link);
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            framed: vec![],
            pace,
            unsaved: Unsaved { stash: codes, ..Default::default() },
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            drawn: Instant::now(),
            switch_cursor: None,
            on: None,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus_tile: None,
            focus_turn: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            rested: (0, 0),
            landing: None,
            next_track: None,
            active: false,
            tray_menu: None,
            beside: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            peek: None,
            reached_nooks: vec![],
            game: false,
            visible: true,
            listening: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            fused: false,
            tried: None,
            by_itself: false,
            tray_click: None,
            title_click: None,
            starting: vec![],
            wearers: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            sketch: None,
            jot_was: vec![],
            jot_next: (0, vec![]),
            picking: Default::default(),
            taking: None,
            reveal: false,
            jump: None,
            seek_row: None,
            glide: None,
            layout_for: 0,
            picks_held: 0,
            grip: None,
            plan: None,
            hover_app: None,
            apps_at: None,
            apps_again: vec![],
            start_unread: false,
            guide: None,
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
        };
        if crate::fuse::blown() && a.st.cfg.look.liquid.honest {
            a.st.cfg.look.liquid.honest = false;
            a.unsaved.config = true;
            a.save();
            a.after(Tick::GlassLeft, 6000);
        }
        a.tidy();
        a.look();
        a.windows();
        a.build()?;
        a.take_over();
        // Left large by a copy that crashed while it was growing.
        smooth_platform::shake::restore_if_left();
        a.shake_pointer();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::keyboard::watch(a.link.post(|(l, switched)| Msg::Layout(l, switched)));
        os::charge::watch(a.link.post(Msg::Charged));
        jobs::watch_start(&a.link);
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        if a.st.cfg.bar.order.contains(&Island::Shelf) {
            jobs::games(&a.link);
        }
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Air, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    /// Do this with the next frame of the screen. The timers of Windows go by steps of 16 ms and miss every other one.
    pub fn frame(&mut self, t: Tick) {
        // Should the frames stop coming, it still goes on.
        self.later(t, 60);
        if !self.framed.contains(&t) {
            self.framed.push(t);
        }
        let _ = self.pace.send(());
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        // A mouse may report thousands of times a second. While an island is carried, both screens are laid out anew
        // for each report, and the graphics card has to have done one before it gets the next.
        const FRAME: Duration = Duration::from_millis(8);
        let wait = self.carrying().then(|| self.drawn + FRAME).filter(|t| *t > Instant::now());
        if self.dirty != 0 && wait.is_none() {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
            self.drawn = Instant::now();
        }
        let now = Instant::now();
        let mut next = wait.filter(|_| self.dirty != 0);
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    /// Whether an island is in the user's hand.
    fn carrying(&self) -> bool {
        matches!(self.grab, crate::input::Grab::Island(..))
    }
    fn refresh(&mut self, dirty: u32) {
        // The search among the programs is open while it has the caret or anything typed in it.
        let finding = self.seen(&What::Widget(Island::System)) && (self.st.field == Some(Field::Processes) || !self.st.draft(Field::Processes).is_empty());
        if finding != self.st.find_open {
            (self.st.find_open, self.st.find_since) = (finding, Some(Instant::now()));
            self.later(Tick::Grow, FIND_ROOM.as_millis() as u64);
        }
        self.st.note_on = self.screens.iter().map(|s| s.m.id).find(|m| *m == self.st.main).or(self.screens.first().map(|s| s.m.id)).unwrap_or(0);
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if let Some(name) = self.seek_row.take() {
            let found = self.front().and_then(|(n, slot)| self.screens[n].surface(slot)?.page.row(&name));
            if let Some(y) = found {
                self.jump = Some((y - 60.0).max(0.0));
                self.dirty |= topic::VIEW;
            }
        }
        if let Some(y) = self.jump.take() {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.scroll_to(cx, &what, y)
                });
            }
            self.settings_scrolled();
        }
        if let Some(y) = self.glide.take() {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.glide_to(cx, &what, y)
                });
            }
            self.settings_scrolled();
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                self.to.loader.load(k);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widgets: Vec<Island> = self.open_ones().filter_map(|w| if let What::Widget(i) = w { Some(*i) } else { None }).collect();
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::System);
        let shown = widgets.iter().any(measured);
        let stats = shown || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if shown {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.seen(&What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if self.st.alarm.is_some() {
            // An alarm goes by the clock, not by how long it has been.
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis()) as u64;
            self.after(Tick::Second, 1002 - ms);
        }
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing {
            self.after(Tick::Second, 1000);
        }
        if let (true, true, Some((_, Words::Found(l))), Some(t)) = (home && self.st.cfg.home.lyrics, playing, &self.st.words, &self.st.track) {
            // The next line comes when it is sung.
            if let Some(left) = l.next(t.now()).filter(|l| *l < 1.0) {
                self.after(Tick::Second, (left * 1000.0) as u64 + 5);
            }
        }
        if let Some(w) = self.st.stopwatch.as_ref().filter(|w| w.since.is_some()) {
            let ms = w.now(util::now_ms()).rem_euclid(1000) as u64;
            self.after(Tick::Second, 1002 - ms);
        }
        // The clock by the time ticks with the seconds of the computer.
        if self.seen(&What::Clock) {
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis()) as u64;
            self.after(Tick::Second, 1005 - ms);
        }
        // Batteries are read only while they are on show.
        let charge = bar && self.st.cfg.bar.order.contains(&Island::Charge) || widgets.contains(&Island::Charge);
        os::charge::WANTED.store(charge, std::sync::atomic::Ordering::Relaxed);
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.layout_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        if dance != self.listening {
            self.listening = dance;
            if dance {
                audio::listen(self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                for s in &self.screens {
                    s.levels(&[0.0; 5], Duration::from_millis(250));
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.remind();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Song => self.song(),
            Tick::Ring => drop(self.hush()),
            Tick::Leave => self.count_down(),
            Tick::Hidden => self.tell_hidden(),
            Tick::Dial => self.roll_dial(),
            Tick::Stash => self.roll_stash(),
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                if self.st.alarm.as_ref().is_some_and(|a| util::local_now() >= a.at) {
                    self.ring();
                }
                self.dirty |= topic::TIMER | if self.seen(&What::Home) { topic::MEDIA } else { 0 };
                if self.seen(&What::Clock) {
                    self.st.now = util::local_now();
                    self.dirty |= topic::SECONDS;
                }
            }
            Tick::Stats => {
                let top = self.open_ones().find_map(|w| match w {
                    What::Widget(Island::Memory) => Some(os::stats::By::Memory),
                    What::Widget(Island::Cpu) => Some(os::stats::By::Cpu),
                    What::Widget(Island::System) => Some(match self.st.cfg.bar.gauges.by {
                        smooth_core::config::TopBy::Cpu => os::stats::By::Cpu,
                        smooth_core::config::TopBy::Memory => os::stats::By::Memory,
                        smooth_core::config::TopBy::Disk => os::stats::By::Disk,
                    }),
                    _ => None,
                });
                let _ = self.to.stats.send(top);
            }
            Tick::Pill => {
                let now = Instant::now();
                // In its own window it waits while the pointer is on it.
                let read = matches!(self.hover, Some((_, Slot::Note, _)));
                if let Some(t) = self.st.toast.as_mut().filter(|t| t.until <= now) {
                    if read {
                        t.until = now + Duration::from_millis(1500);
                    } else {
                        self.st.toast = None;
                    }
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Tear => self.tear(),
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover(),
            Tick::Tip => self.show_tip(),
            Tick::Side => self.show_side(),
            Tick::Snip => self.snip(Duration::ZERO),
            Tick::Aside => self.close_side(),
            Tick::Jumps => {
                if let Some(id) = self.hovered_app() {
                    self.jumps(id);
                }
            }
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if crate::search::wants_files(&self.st, &q) {
                    jobs::files(&self.link, q, self.st.only);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = self.open_ones().find_map(|w| match w {
                    What::Quick(Quick::Wifi) => Some(net::Cmd::Scan),
                    What::Quick(Quick::Bluetooth) => Some(net::Cmd::Devices),
                    _ => None,
                });
                let Some(cmd) = cmd else { return };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Air => {
                let w = &self.st.cfg.weather;
                if let Some(t) = w.town.as_ref().filter(|_| !w.air_key.is_empty()) {
                    jobs::air(&self.link, t, &w.air_key);
                    self.later(Tick::Air, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 30_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if self.checks_updates() && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Install => self.install_unseen(),
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Record => self.record(None),
            Tick::Grow => {
                self.dirty |= topic::VIEW;
                if self.st.game_since.is_some_and(|t| t.elapsed() < COVER_GROW) {
                    self.frame(Tick::Grow);
                }
            }
            Tick::NoTrack => {
                if let Some(t) = self.next_track.take() {
                    self.st.track = t;
                    if self.st.track.is_none() {
                        self.st.cover = None;
                    }
                    self.dirty |= topic::MEDIA;
                }
            }
            Tick::NoCover => {
                if self.st.track.as_ref().is_none_or(|t| t.cover.is_none()) {
                    self.st.cover = None;
                    self.dirty |= topic::MEDIA;
                }
            }
            Tick::ShowAppear => {
                let time = self.motion.popover();
                for s in self.screens.iter().filter_map(|s| s.surface(Slot::Sheet)).filter(|s| matches!(s.what, What::Settings(_))) {
                    let r = s.glass.target().rect;
                    let _ = s.glass.pop_in((r.cx(), r.bottom()), time);
                }
            }
            Tick::ShowHover => {
                for s in &mut self.screens {
                    let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, f| f.page.show_hover(cx));
                }
            }
            Tick::ShowTurn(on) => {
                let open = self.panel() == Some(&What::Start);
                for s in &mut self.screens {
                    let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, f| f.page.opened(cx, on || open));
                }
            }
            Tick::Signs => {
                let mut more = false;
                for s in &mut self.screens {
                    more |= s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, f| f.page.prepare(cx).unwrap_or(false)).unwrap_or(false);
                }
                if more {
                    self.after(Tick::Signs, 40);
                }
            }
            Tick::Glass => self.watch_glass(),
            Tick::GlassLeft => self.tell(
                tr("Bending the real background is off"),
                tr("Last time the program was cut off while it was on. It can be turned on again in the settings."),
                To::Sender,
                Duration::from_secs(15),
            ),
            Tick::Display => self.rebuild(),
            Tick::Guide => {
                let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
                match self.guide {
                    Some(_) if busy => self.later(Tick::Guide, 400),
                    Some(n) => self.open(What::Welcome(n), None, None),
                    None => {}
                }
            }
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => self.tray_click = None,
            Tick::Beside => self.look_beside(),
            Tick::TrayMenu => self.tray_foreground(true),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // One pulled away stays; only the keyboard goes.
                if !on && !self.screens.iter().any(|s| s.input == wins::foreground()) {
                    self.rest();
                }
                if !on && self.st.settings_stay() {
                    return self.step_back();
                }
                // Clicking anywhere else closes what is open.
                if !on && !self.soft && self.shown.panel.is_some() && !matches!(self.panel(), Some(What::Switcher | What::Welcome(_))) {
                    self.close(false);
                } else if !on {
                    self.close_menu();
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Air, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                if on && self.start_unread {
                    self.apps_at = None;
                    self.later(Tick::Apps, 3000);
                }
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => self.power(),
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Pins) => self.pin_waiting(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => self.track(t),
            Msg::Words(of, w) => {
                if st.words.as_ref().is_some_and(|x| x.0 == of) {
                    st.words = Some((of, w));
                    self.dirty |= topic::MEDIA;
                }
            }
            Msg::Liked(on) => {
                if st.liked != on {
                    st.liked = on;
                    self.dirty |= topic::MEDIA;
                }
            }
            Msg::Levels(v) => {
                st.levels = v;
                for s in self.screens.iter().filter(|s| s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Layout(l, switched) => {
                // A layout added or taken away in Windows: the bar keeps room for the widest of them.
                if l.as_ref().map(|l| l.count) != Some(st.layouts.len()) {
                    st.layouts = os::keyboard::all();
                }
                st.layout = l;
                if switched && st.cfg.bar.layout_told {
                    st.layout_until = Some(Instant::now() + Duration::from_millis(1500));
                    self.dirty |= topic::PILL;
                }
                self.dirty |= topic::KEYBOARD;
            }
            Msg::Charged(v) => {
                st.charged = v;
                self.dirty |= topic::CHARGE;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Frame => {
                for t in std::mem::take(&mut self.framed) {
                    // Unless it was called off meanwhile.
                    if self.waiting(t) {
                        self.later(t, 0);
                    }
                }
            }
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => self.tray_foreground(false),
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                    // A program that has ended is held no more.
                    let top = &st.top;
                    st.held.retain(|e| top.iter().any(|p| p.exe == *e));
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Worn(v) => {
                for (id, p) in v {
                    match p {
                        Some(p) => st.worn.insert(id, Bitmap::new(p.w, p.h, p.bgra)),
                        None => st.worn.remove(&id),
                    };
                }
                self.dirty |= topic::ICONS;
            }
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.pin_waiting();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::StartPins(None) => self.start_unread = true,
            Msg::StartPins(Some(v)) => {
                self.start_unread = false;
                st.start_menu_pins = v.iter().map(|p| p.id.clone()).collect();
                st.start_shortcuts = v;
                self.mend_pins();
                self.follow_windows_start();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
            }
            Msg::Languages(v) => {
                st.languages = v;
                self.dirty |= topic::VIEW;
            }
            Msg::LayoutAdded(k, window, ok) => {
                st.layouts = os::keyboard::all();
                if ok {
                    os::keyboard::choose_for(window, k.layout.hkl);
                }
                self.say(if ok { tr("Layout added") } else { tr("Windows did not add the layout") }, &k.local);
                self.dirty |= topic::KEYBOARD | topic::VIEW;
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, only, v, all) => {
                if st.draft(Field::Search).trim() == q && st.only == only {
                    st.finding = !all;
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Air(key, at, r) => {
                let w = &st.cfg.weather;
                if w.air_key == key && w.town.as_ref().map(|t| (t.lat, t.lon)) == Some(at) {
                    st.air_trouble = r.as_ref().err().copied();
                    match r {
                        Ok(a) => st.air = Some(a),
                        Err(smooth_core::feeds::AirTrouble::Key) => st.air = None,
                        // The last answer stays, with its age, and the next is asked for sooner.
                        Err(smooth_core::feeds::AirTrouble::Silent) => self.later(Tick::Air, 5 * 60_000),
                        Err(smooth_core::feeds::AirTrouble::Often) => {}
                    }
                    self.dirty |= topic::WEATHER | topic::VIEW;
                }
            }
            Msg::AirMore(at, more) => {
                // Without an answer the numbers go: they would say nothing of when they are from.
                if st.cfg.weather.town.as_ref().map(|t| (t.lat, t.lon)) == Some(at) {
                    st.air_more = more;
                    self.dirty |= topic::WEATHER | topic::VIEW;
                }
            }
            Msg::JotPicture(id, path) => self.add_picture(id, path),
            Msg::FinishPicked(of, path) => self.finish_picked(of, &path),
            Msg::GameAdded(g) => {
                self.set(|c| c.library.add(g));
                self.open(What::Widget(Island::Games), None, None);
            }
            Msg::GameCover(key, path) => {
                self.set(|c| match c.library.own.iter_mut().find(|g| g.path == key) {
                    Some(g) => g.cover = path,
                    None => drop(c.library.covers.insert(key, path)),
                });
                self.open(What::Widget(Island::Games), None, None);
            }
            Msg::Jumps(id, j) => {
                if st.jumps.get(&id) != Some(&j) {
                    st.jumps.insert(id, j);
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Games(v, there) => {
                (st.games, st.launchers) = (Some(v), there);
                self.dirty |= topic::VIEW;
            }
            Msg::Cleaned(found, gone) => {
                let after = gone.is_some();
                st.clean = crate::state::Clean { busy: false, sure: false, found: Some(found), gone: gone.or(st.clean.gone.take()) };
                self.dirty |= topic::VIEW;
                // It can take a while: said aloud when the page is no longer there to see.
                if after && self.panel() != Some(&What::Settings(crate::state::Page::Clean)) {
                    if let Some(g) = &self.st.clean.gone {
                        let n = crate::ui::bytes(g.sizes.iter().sum());
                        self.say(tr("Cleaned up"), &format!("{} {n}", tr("Freed:")));
                    }
                }
            }
            Msg::AirKey(key) => {
                self.set(|c| c.weather.air_key = key);
                let next = if self.st.cfg.weather.town.is_some() { "" } else { tr("Now choose a town in the weather settings") };
                self.say(tr("IQAir is connected"), next);
            }
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if !self.seen(&What::Update) && !self.by_itself {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::ProfilesOut(done) => {
                self.open(What::Settings(Page::Look), None, None);
                match done {
                    Some(Ok(path)) => self.say(tr("Saved to a file"), &path),
                    Some(Err(e)) => self.say(tr("That did not work"), &e),
                    None => {}
                }
            }
            Msg::ProfilesIn(list) => {
                if let Some(list) = list {
                    self.import_profiles(list);
                }
                self.open(What::Settings(Page::Look), None, None);
            }
            Msg::ChosenMe(p) => {
                if let Some(p) = p {
                    self.set(|c| c.general.picture = p);
                }
                // Back to where it was chosen, where it shows.
                self.open(What::Settings(Page::General), None, None);
            }
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_lang(cfg.general.language.id(sys.lang));
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
        self.st.paint = State::paint_of(&cfg.look.paint, accent, sys.accent);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        self.later(Tick::Signs, 700);
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.st.honest = !self.screens.is_empty() && self.screens.iter().all(|s| s.seeing());
        self.dirty = topic::ALL;
        let on = self.screens.iter().any(|s| s.seeing());
        if on != self.fused {
            self.fused = on;
            if on {
                crate::fuse::arm();
                self.later(Tick::Glass, GLASS);
            } else {
                crate::fuse::disarm();
                self.cancel(Tick::Glass);
            }
        }
    }
    /// Glass that looks at the screen is turned off at the first sign that the graphics card does not bear it.
    fn watch_glass(&mut self) {
        let Some(t) = self.screens.iter().find_map(|s| s.trouble()) else {
            if self.fused {
                self.after(Tick::Glass, GLASS);
            }
            return;
        };
        self.set(|c| c.look.liquid.honest = false);
        // Let go of the card now, and have it on the disk before anything else goes wrong.
        self.restyle();
        self.save();
        let why = match t {
            Trouble::Lost => tr("The graphics driver failed. It can be turned on again in the settings."),
            Trouble::Slow => tr("The graphics card could not keep up. It can be turned on again in the settings."),
        };
        self.tell(tr("Bending the real background is off"), why, To::Sender, Duration::from_secs(15));
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    pub fn monitors(&mut self) -> Vec<util::Monitor> {
        let all = util::monitors();
        let now = power::displays();
        if now != self.st.displays {
            self.st.displays = now;
            self.dirty |= topic::VIEW;
        }
        // One that Windows says nothing about gets what every other screen gets.
        let has = |m: &util::Monitor| self.st.displays.iter().find(|d| d.monitor == m.id).map_or(self.st.cfg.bar.all_screens, |d| self.st.has_bar(d));
        match self.run.screens {
            0 => all.into_iter().enumerate().filter(|(n, m)| *n == 0 || has(m)).map(|m| m.1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        self.reserve();
        Ok(())
    }
    /// Have an overlay on each of these screens that has none yet.
    fn add_screens(&mut self, all: Vec<util::Monitor>) {
        let before = self.screens.len();
        for m in all {
            if self.screens.iter().any(|s| s.m.id == m.id) {
                continue;
            }
            if let Ok(o) = Overlay::new(&self.gfx, &self.st, &m) {
                crate::drop::accept(o.input);
                self.screens.push(o);
            }
        }
        if self.screens.len() != before {
            self.restyle();
            self.wallpaper();
        }
    }
    /// An island is carried to a screen without a bar: it gets one now, and keeps it if the island stays.
    pub fn open_screen(&mut self, x: i32, y: i32) {
        if self.run.screens == 0 && !self.screens.iter().any(|s| s.m.holds(x, y)) {
            self.add_screens(util::monitors().into_iter().filter(|m| m.holds(x, y)).collect());
        }
    }
    /// The screens that have a bar now, after an island went to live elsewhere.
    pub fn fit_screens(&mut self) {
        let want = self.monitors();
        let gone = |s: &Overlay| !want.iter().any(|m| m.id == s.m.id);
        if self.screens.iter().any(gone) {
            let lost = |p: &Option<Panel>| p.as_ref().is_some_and(|p| !want.iter().any(|m| m.id == p.monitor));
            if lost(&self.shown.panel) {
                self.close(false);
            }
            if lost(&self.shown.menu) {
                self.close_menu();
            }
            (self.hover, self.pointer) = (None, None);
            self.shown.tip = None;
            self.screens.retain(|s| want.iter().any(|m| m.id == s.m.id));
        }
        self.add_screens(want);
        self.reserve();
        self.look_around();
        self.dirty |= topic::ALL;
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            // Those an island was carried to came last.
            now.len() == self.screens.len() && now.first() == self.screens.first().map(|s| &s.m) && now.iter().all(|m| self.screens.iter().any(|s| s.m == *m))
        };
        if same {
            if self.gfx.recover() {
                self.restyle();
            }
            return;
        }
        self.start_over();
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        (self.on, self.st.loose_held, self.st.notes_held) = (None, None, false);
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
        self.later(Tick::Signs, 1200);
    }

    /// The key hook, while anything needs it: keys taken over from Windows, the user's own shortcuts, or one being
    /// recorded.
    pub fn keys(&mut self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::ALT_TAB.store(on && g.alt_tab, Relaxed);
        // Without the pill there is nothing of ours to show the volume: then Windows does it.
        keys::VOLUME.store(on && g.media_keys && self.st.cfg.bar.order.contains(&Island::Pill), Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::SHOTS.store(on && g.snip, Relaxed);
        keys::NOTES.store(on && g.win_key && (self.st.cfg.home.notifications || self.st.notes_aside()), Relaxed);
        let own = self.st.cfg.shortcuts.all();
        let wanted = g.win_key || g.alt_tab || g.media_keys || clips || g.snip || !own.is_empty() || self.st.recording.is_some();
        self.st.binds = own.iter().map(|(a, _)| *a).collect();
        keys::bind(own.iter().map(|(_, c)| c.0).collect());
        if on && !self.game && wanted {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// What shaking the mouse does, as the settings say.
    pub fn shake_pointer(&self) {
        let g = &self.st.cfg.general;
        smooth_platform::shake::glass_by(crate::loupe::make);
        smooth_platform::shake::set(g.shake_pointer && !self.run.trial, g.shake == smooth_core::config::Shake::Glass, g.shake_size);
    }
    /// Take the next keys pressed as the shortcut for `a`; `None` stops.
    pub fn record(&mut self, a: Option<smooth_core::shortcut::Action>) {
        if self.st.recording == a {
            return;
        }
        self.st.recording = a;
        keys::record(a.is_some());
        self.keys();
        if a.is_some() {
            self.later(Tick::Record, 20_000);
        } else {
            self.cancel(Tick::Record);
        }
        self.dirty |= topic::VIEW;
    }
    /// Keys pressed for the shortcut being recorded: Esc gives up, Backspace or Delete leaves it without keys.
    pub fn recorded(&mut self, bits: u32) {
        use smooth_core::shortcut::Combo;
        let Some(a) = self.st.recording else { return };
        let c = Combo(bits);
        match (c.vk(), c.mods()) {
            (0x1B, 0) => {}
            (0x08 | 0x2E, 0) => self.set(|cfg| cfg.shortcuts.set(a, None)),
            _ if c.usable() => self.set(|cfg| cfg.shortcuts.set(a, Some(c))),
            // Not something that can be a shortcut: keep listening, and say why.
            _ => {
                self.say(tr("These keys cannot be a shortcut"), tr("Hold Win, Ctrl or Alt with a key"));
                self.later(Tick::Record, 20_000);
                return;
            }
        }
        self.record(None);
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    /// Whether maximised windows are to end above the bar.
    fn reserving(&self) -> bool {
        self.screens.iter().any(|s| self.reserving_on(s.m.id))
    }
    fn reserving_on(&self, monitor: isize) -> bool {
        let c = &self.st.cfg;
        c.bar.reserve_space
            && c.bar.hide == Hide::Never
            && !self.st.tucked_on(monitor).contains(&c.bar.row())
            && self.st.cfg.bar.nooks(&self.st.order_on(monitor)).iter().any(|n| n.rim == c.bar.row().rim)
            && c.general.replace_taskbar
            && !self.run.trial
    }
    fn reserve(&mut self) {
        wins::FOLLOW.store(self.st.cfg.bar.hide == Hide::Covered, Relaxed);
        let ours = self.st.cfg.general.replace_taskbar && !self.run.trial;
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let on = self.reserving_on(id);
            let sides = if ours { self.st.cfg.bar.held(&self.st.order_on(id), &self.st.tucked_on(id)) } else { vec![] };
            self.screens[n].reserve(&self.st, on, &sides);
        }
    }

    /// A panel opens with the search among the programs folded and empty.
    pub fn forget_find(&mut self) {
        self.st.drafts.remove(&Field::Processes);
        (self.st.find_open, self.st.find_since) = (false, None);
    }
    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if !self.seen(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        let folders: Vec<_> = st.cfg.bar.start_folders.iter().map(|f| smooth_core::config::StartFolder { apps: mend(&f.apps), ..f.clone() }).collect();
        st.taskbar_pins = mend(&st.taskbar_pins);
        st.start_menu_pins = smooth_core::tasks::mend(&st.start_menu_pins, &st.start_shortcuts, &apps);
        self.set(|c| (c.bar.pins, c.bar.start_pins, c.bar.start_folders) = (bar, start, folders));
    }
    /// Pin what was chosen in the menu of Explorer. Until the apps are known it waits.
    fn pin_waiting(&mut self) {
        if self.st.apps.is_empty() {
            return;
        }
        for s in crate::filemenu::take() {
            let apps: Vec<(&str, &str)> = self.st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
            let ids = smooth_core::tasks::mend(std::slice::from_ref(&s.id), std::slice::from_ref(&s), &apps);
            ids.into_iter().for_each(|id| self.pin(id));
        }
    }
    /// What was pinned or unpinned in the Start menu of Windows since it was seen last happens in Smooth too.
    /// Its order stays Smooth's own: new pins come last.
    fn follow_windows_start(&mut self) {
        // Only a layout that was read comes here, so an empty one means everything was unpinned.
        let now = self.st.start_menu_pins.clone();
        let seen = self.st.cfg.bar.start_seen.clone();
        self.set(|c| {
            if let (false, Some(mine)) = (seen.is_empty(), c.bar.start_pins.as_mut()) {
                let gone: Vec<&String> = seen.iter().filter(|p| !now.contains(p)).collect();
                mine.retain(|p| !gone.contains(&p));
                for f in &mut c.bar.start_folders {
                    f.apps.retain(|a| !gone.contains(&a));
                }
                for p in now.iter().filter(|p| !seen.contains(p)) {
                    if !mine.contains(p) && !c.bar.start_folders.iter().any(|f| f.apps.contains(p)) {
                        mine.push(p.clone());
                    }
                }
            }
            c.bar.start_seen = now;
        });
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        let wearers = st.wearers();
        if wearers != self.wearers {
            self.wearers.clone_from(&wearers);
            let _ = self.to.worn.send(wearers);
        }
        self.activated();
        self.bring_here();
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// The first new window of a program started here comes to the screen where it was started. Programs open where they
    /// were closed last, which may be another one.
    fn bring_here(&mut self) {
        let Some(l) = &self.landing else { return };
        if l.since.elapsed() > Duration::from_secs(20) {
            self.landing = None;
            return;
        }
        let Some(w) = self.st.wins.iter().find(|w| !w.minimized && !l.known.contains(&w.hwnd) && self.st.owner.get(&w.hwnd) == Some(&l.id)) else { return };
        let (h, away, to) = (w.hwnd, w.monitor != l.monitor, l.monitor);
        self.landing = None;
        let Some(m) = util::monitors().into_iter().find(|m| m.id == to).filter(|_| away && !self.run.hands_off) else { return };
        if wins::fullscreen(h).is_some() {
            return;
        }
        if let Some(l) = wins::landing(h, m.x + m.w / 2, m.y + m.h / 2) {
            wins::move_to(h, &l);
            self.after(Tick::Windows, 200);
        }
    }

    /// Step aside on screens where something covers everything; let go of the keys during games.
    pub fn look_around(&mut self) {
        let front = wins::foreground();
        if self.reserving() && !self.game {
            for w in self.st.wins.iter().filter(|w| !w.minimized) {
                wins::fit_zoomed(w.hwnd);
            }
        }
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        self.reached_nooks.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            if self.st.cfg.bar.hide == Hide::Covered && self.several(s.m.id) {
                for r in self.st.cfg.bar.nooks(&self.st.order_on(s.m.id)) {
                    let reaches = |w: &wins::Win| !w.minimized && s.area_of(&self.st, r).is_some_and(|a| wins::reaches(w.hwnd, s.m.id, a));
                    if self.st.wins.iter().any(reaches) {
                        self.reached_nooks.push((s.m.id, r));
                    }
                }
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let game = self.st.cfg.games.step_aside && !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        if game != self.game {
            self.game = game;
            smooth_platform::shake::pause(game);
            if game {
                self.close(false);
                keys::stop();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() && !self.settings_idle() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        if let Some((m, r)) = self.peek {
            let near = !covered.contains(&m) && self.screen(m).is_some_and(|s| self.near_nook(s, r));
            let busy = self.shown.panel.as_ref().is_some_and(|p| p.monitor == m) && !self.settings_idle() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
            if near || busy {
                self.after(Tick::Look, 400);
            } else {
                self.peek = None;
            }
        }
        if !self.st.loose.is_empty() && self.covered != covered {
            self.dirty |= topic::VIEW;
        }
        self.covered = covered;
        // Nothing of ours belongs over a film.
        if self.settings_idle() && self.shown.panel.as_ref().is_some_and(|p| self.covered.contains(&p.monitor)) {
            self.close(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        self.rescue();
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id);
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            // With islands at several edges each edge leaves for itself; with the row alone, the bar does.
            let several = self.several(id);
            // An island is being carried: wherever it goes, the others are there.
            let carried = self.carrying();
            let away = full || !several && !carried && (self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id));
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = (s.side == Side::Pill || self.st.tucked_on(id).contains(&self.st.cfg.bar.nook(Island::Pill))) && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true)
                    || cargo
                    || !full && (self.st.loose.iter().any(|l| l.monitor == id) || self.st.note_apart(id).is_some())
                    || self.st.leaving.is_some() && self.st.note_apart(id).is_some()
                    || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full),
            });
            let tucked = self.tucked_on(n, several);
            let (news, from) = (pointed || self.news(full), self.along(&self.screens[n]));
            if self.screens[n].step_aside(&self.st, self.motion, side, tucked, news, from) {
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Whether a screen has islands apart from the row.
    fn several(&self, monitor: isize) -> bool {
        self.st.order_on(monitor).iter().any(|i| self.st.cfg.bar.dock(*i).is_some())
    }
    /// The parts of the edges of a screen whose islands are to be out of sight now.
    fn tucked_on(&mut self, n: usize, several: bool) -> Vec<Nook> {
        // While islands are being arranged, all of them are there.
        if matches!(self.grab, crate::input::Grab::Island(..)) {
            return vec![];
        }
        let (bar, id) = (&self.st.cfg.bar, self.screens[n].m.id);
        // The Win key brings all of them, for as long as Start is open.
        if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Start && (p.monitor == id || !self.covered.contains(&id))) {
            return vec![];
        }
        let mut out = self.st.tucked_on(id);
        if several && bar.hide != Hide::Never {
            for r in bar.nooks(&self.st.order_on(id)) {
                if out.contains(&r) || bar.hide == Hide::Covered && !self.reached_nooks.contains(&(id, r)) {
                    continue;
                }
                // Not from under the pointer.
                if self.peek.is_none() && !self.screens[n].hides(r) && self.near_nook(&self.screens[n], r) {
                    self.peek = Some((id, r));
                    self.after(Tick::Look, 400);
                    return self.tucked_on(n, several);
                }
                out.push(r);
            }
        }
        // What is open belongs to an island, and that one stays with it.
        let open = |p: &Option<Panel>| {
            p.as_ref().filter(|p| p.monitor == id && !in_the_middle(&p.what) && p.what != What::Shot).map(|p| match crate::overlay::grows_from(&self.st, &p.what) {
                Some(i) => self.st.cfg.bar.nook(i),
                None => self.screens[n].nook_at(&self.st, p.from),
            })
        };
        let (panel, menu) = (open(&self.shown.panel), open(&self.shown.menu));
        out.retain(|r| self.peek != Some((id, *r)) && panel != Some(*r) && menu != Some(*r));
        out
    }
    /// Whether the pointer is at an edge or on its islands.
    fn near_nook(&self, s: &Overlay, n: Nook) -> bool {
        let r = n.rim;
        let (x, y) = self.pointer();
        if util::monitor_at(x, y) != s.m.id {
            return false;
        }
        let (x, y) = s.point(x - s.m.x, y - s.m.y);
        // At the edge of the bar the whole third belongs to them, also where none of them stands.
        let depth = if r == Rim::Top { y } else { s.ctx.h - y };
        if r == self.st.cfg.bar.edge.into() && depth < crate::layout::STRIP && s.part_at(&self.st, x) == n {
            return s.along(&self.st, n).is_some();
        }
        s.along(&self.st, n).is_some_and(|q| {
            let q = q.inset(-24.0, -24.0);
            // As far as the edge of the screen itself.
            let (l, t) = (if r == Rim::Left { -9.0 } else { q.x }, if r == Rim::Top { -9.0 } else { q.y });
            let (e, b) = (if r == Rim::Right { s.ctx.w + 9.0 } else { q.right() }, if r == Rim::Bottom { s.ctx.h + 9.0 } else { q.bottom() });
            x >= l && x <= e && y >= t && y <= b
        })
    }
    /// The pointer touches an edge that is put away.
    pub fn call_back(&mut self, n: usize) {
        let s = &self.screens[n];
        let (x, y) = s.point(self.last.0 - s.m.x, self.last.1 - s.m.y);
        if self.covered.contains(&s.m.id) || !matches!(self.grab, crate::input::Grab::None) {
            return;
        }
        if let Some(r) = s.touching(&self.st, x, y) {
            self.peek = Some((s.m.id, r));
            self.aside();
            self.after(Tick::Look, 400);
        }
    }

    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = !st.apart() && st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now) || st.pill() == Pill::Layout && st.cfg.bar.order.contains(&Island::Pill);
        st.volume_until.is_some_and(|t| t > now) || st.leaving.is_some() || !full && (shot || !st.apart() && st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        let (x, y) = self.pointer();
        let (px, py) = s.point(x - s.m.x, y - s.m.y);
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale) || util::monitor_at(x, y) == s.m.id && s.on_dock(&self.st, px, py)
    }

    fn power(&mut self) {
        let b = power::battery();
        if b != self.st.battery {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            // Steam counts its own; these have nobody else to.
            if self.st.games.is_none() && self.st.cfg.bar.order.iter().any(|i| matches!(i, Island::Games | Island::Shelf)) {
                jobs::games(&self.link);
            }
            let exe = self.st.app(&id).map(|a| a.target.clone()).filter(|t| !t.is_empty()).unwrap_or(id.clone());
            if let Some(key) = crate::views::games::counted(&self.st, &id, &exe) {
                let t = self.st.game_times.entry(key).or_default();
                (t.secs, t.last) = (t.secs + secs, now);
            }
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        // Trying things out in the first steps opens other panels; the step waits until they are gone.
        self.guide = match (self.panel(), &what) {
            (_, What::Welcome(_)) | (_, What::Settings(_)) => None,
            (Some(What::Welcome(n)), _) if *n == crate::views::welcome::TRY => Some(*n),
            _ => self.guide,
        };
        if matches!(what, What::Start | What::Settings(_)) {
            // Windows keeps a new picture of the account under a new name.
            self.st.account = util::account_picture().unwrap_or_default();
        }
        if matches!(what, What::Settings(_)) && !self.st.cfg.general.picture.is_empty() {
            // The file may have changed, or gone, since it was read; what is shown stays until the answer comes.
            self.to.loader.load(crate::icons::me_key(&self.st.cfg.general.picture, &self.st.account));
        }
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        // One that stands by itself already comes to the front.
        if let Some(id) = self.loose_as(&what) {
            return self.show_loose(id, what);
        }
        // From here on the keyboard belongs to what opens.
        self.on = None;
        let floats = crate::overlay::floats(&self.st, &what);
        // Where the bar is not whole, what belongs to it opens on the screen that has its island.
        let owner = match &what {
            What::Home | What::Clips | What::Code | What::Update | What::Changes => Some(Island::Pill),
            What::Quick(_) => Some(Island::Status),
            What::Calendar | What::Clock | What::Notes => Some(Island::Clock),
            What::Start | What::Windows(_) => Some(Island::Apps),
            _ => None,
        };
        // One inside another is where that is.
        let within = |i: Island| self.st.cfg.bar.host(i).unwrap_or(i);
        let has = |m: isize| owner.is_none_or(|i| self.st.order_on(m).contains(&within(i)));
        let monitor = if from.is_some() || has(monitor) { monitor } else { self.screens.iter().map(|s| s.m.id).find(|m| has(*m)).unwrap_or(monitor) };
        let there = self.st.order_on(monitor);
        let here = |i: Island| there.contains(&within(i)) && self.st.cfg.bar.order.contains(&i);
        let island = match &what {
            // Disks or network opened from the resources island open above it.
            What::Widget(i) if smooth_core::config::Gauges::PARTS.contains(i) && !self.st.cfg.bar.order.contains(i) && self.st.cfg.bar.merged() => Island::System,
            // Without an island of its own the air is opened from the weather, and stands where that does.
            What::Widget(Island::Air) if !here(Island::Air) => {
                if here(Island::Weather) {
                    Island::Weather
                } else {
                    Island::Status
                }
            }
            What::Widget(i) | What::Tune(i) => *i,
            What::Weather if here(Island::Weather) => Island::Weather,
            What::Weather if here(Island::Air) => Island::Air,
            What::Layouts if here(Island::Layout) => Island::Layout,
            What::Calendar | What::Clock | What::Notes => Island::Clock,
            What::Weather | What::Quick(_) | What::Layouts => Island::Status,
            What::Start if floats => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        // While the pill is hidden, what it opens is opened from the clock, where the bell is.
        let island = if island == Island::Pill && !self.st.cfg.bar.order.contains(&island) { Island::Clock } else { island };
        let island = within(island);
        let from = from.or_else(|| {
            let button = matches!(what, What::Calendar | What::Clock | What::Layouts | What::Notes);
            if !floats && !button {
                let s = self.screen(monitor)?;
                return s.island(island).or_else(|| s.island(Island::Pill)).or_else(|| s.island(Island::Status));
            }
            self.opener(monitor, &what, island)
        });
        // Start opens where it was told to: in the middle of the screen, over its button, or at a side.
        let from = match (&what, from, self.screen(monitor)) {
            (What::Start, r, Some(s)) => {
                let r = r.unwrap_or(rect(s.ctx.w / 2.0, s.ctx.h, 0.0, 0.0));
                let x = match self.st.cfg.bar.start_place {
                    StartPlace::Bottom | StartPlace::Middle => s.ctx.w / 2.0 - r.w / 2.0,
                    StartPlace::Button => r.x,
                    // The popover keeps it on the screen, against the side.
                    StartPlace::Left => -s.ctx.w,
                    StartPlace::Right => s.ctx.w * 2.0,
                };
                Some(rect(x, r.y, r.w, r.h))
            }
            (_, from, _) => from,
        };
        let fresh = self.panel() != Some(&what);
        self.leave_settings();
        if let What::Settings(p) = &what {
            self.st.drafts.remove(&Field::Settings);
            self.st.settings_found = None;
            self.st.settings_to(*p);
            self.st.settings_shown = true;
            // Their icon is the last one: when not all fit, the row goes on to it.
            if self.st.apps_were.is_none() {
                self.st.apps_were = Some(self.st.apps_from.clone());
                self.st.apps_from.extend(self.screens.iter().map(|s| (s.m.id, 10_000)));
            }
            self.dirty |= topic::APPS;
        }
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        if fresh {
            if self.loose_as(&What::Widget(Island::System)).is_none() {
                self.forget_find();
            }
            self.record(None);
        }
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher | What::Picker).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        if what != What::Switcher && !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
    }
    /// Where the button that opens `what` is on the bar of a screen; keyboard shortcuts and deeper pages of Quick
    /// settings use the same button as a click.
    pub fn opener(&self, monitor: isize, what: &What, island: Island) -> Option<Rect> {
        let s = self.screen(monitor)?;
        let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
        let opens = |a: &Act| match a {
            Act::Toggle(w) => w == what || matches!((w, what), (What::Quick(_), What::Quick(_))),
            // The layout opens its list only by pointing; a click goes to the next one.
            Act::NextLayout => *what == What::Layouts,
            _ => false,
        };
        let button = bar.page.out.spots.iter().find(|b| opens(&b.act));
        Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        if self.loose_as(&what).is_some() {
            return;
        }
        let fresh = self.panel() != Some(&what);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from });
        self.shown.tip = None;
        self.soft = true;
        if fresh {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
    }
    /// Another song, or none.
    fn track(&mut self, t: Option<smooth_platform::media::Track>) {
        self.cancel(Tick::NoTrack);
        // Between two songs a player tells for a moment that there is none, or none with a name.
        let none = t.as_ref().is_none_or(|t| t.title.is_empty());
        if none && self.st.track.as_ref().is_some_and(|t| !t.title.is_empty()) {
            self.next_track = Some(t);
            return self.later(Tick::NoTrack, 900);
        }
        let new = t.as_ref().and_then(|t| t.cover.clone());
        if new.is_some() {
            self.cancel(Tick::NoCover);
        }
        match new {
            Some(p) => {
                if !self.st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    self.st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                }
            }
            // The cover comes after the name: until then the one before stays.
            None if self.st.cover.is_some() && !none => self.after(Tick::NoCover, 1200),
            None => self.st.cover = None,
        }
        let name = |t: &Option<smooth_platform::media::Track>| t.as_ref().map(|t| (t.app.clone(), t.title.clone(), t.artist.clone()));
        if name(&t) != name(&self.st.track) {
            self.st.liked = None;
            // The length of a song comes after its name, and whoever skips through several wants none of them.
            self.later(Tick::Song, 900);
        }
        self.st.track = t;
        self.dirty |= topic::MEDIA;
    }
    /// Only while somebody looks at the player: nothing is asked behind their back.
    fn song(&mut self) {
        if !self.seen(&What::Home) || !self.st.cfg.home.media || self.run.hands_off {
            return;
        }
        let Some(t) = self.st.track.as_ref().filter(|t| !t.title.is_empty()) else { return };
        if self.st.cfg.home.lyrics && !t.artist.is_empty() {
            let of = (t.title.clone(), t.artist.clone());
            if self.st.words.as_ref().is_none_or(|w| w.0 != of || w.1 == Words::Silent) {
                jobs::words(&self.link, &of.0, &of.1, t.duration);
                self.st.words = Some((of, Words::Asked));
                self.dirty |= topic::MEDIA;
            }
        }
        if self.st.cfg.home.heart {
            if let Some((service, windows)) = self.st.heart() {
                let _ = self.to.heart.send(os::heart::Ask { service, windows, want: None });
            }
        }
    }
    /// Follow the sound of every program while it is shown somewhere, or about to be.
    pub fn hear(&self, coming: Option<&What>) {
        let on = self.st.mixer || self.open_ones().chain(coming).any(|w| matches!(w, What::Home | What::Quick(Quick::Sound)));
        let _ = self.to.audio.send(audio::Cmd::Watch(on));
    }
    /// Have ready what a panel is going to show.
    pub fn prepare(&mut self, w: &What) {
        // What goes on in a window that stands by itself goes on.
        if *w == What::Home || self.loose_as(&What::Home).is_none() {
            self.st.dial = None;
            self.st.watch = false;
            self.st.finish = Default::default();
            self.st.stash_down = (0.0, 0.0);
        }
        if matches!(w, What::Quick(_)) || self.loose_as(&What::Quick(Quick::Main)).is_none() {
            self.st.mixer = false;
        }
        if *w == What::Home {
            self.later(Tick::Song, 250);
            let h = self.screen(self.st.monitor).map_or(f32::MAX, |s| s.ctx.h);
            self.st.notes_wide = crate::views::home::wants_column(&self.st, h);
        }
        if *w == self.st.notes_in() {
            self.st.missed.clear();
        }
        self.hear(Some(w));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                (self.st.only, self.st.finding, self.st.results_h) = (Default::default(), false, 0.0);
                // Start opens on its pins, not in the folder it was left in.
                (self.st.start_folder, self.st.start_drag, self.st.start_over) = (None, None, None);
                (self.st.start_edit, self.st.start_naming) = (false, None);
                (self.st.start_all, self.st.start_letters) = (false, false);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Calendar => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
                // Pinned by a click, it is for writing down what is to be done.
                if !self.soft {
                    self.set_field(Some(Field::Plan));
                }
            }
            What::Clock => self.st.now = util::local_now(),
            What::Planner => self.open_planner(),
            What::Layouts => {
                self.st.layouts = os::keyboard::all();
                self.st.layout_keys = os::keyboard::windows_keys().into_iter().map(String::from).collect();
            }
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                self.st.mode = power::mode();
                self.st.plans = power::plans();
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() && self.checks_updates() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::Games) => {
                self.st.drafts.insert(Field::Games, TextBox::default());
                (self.st.games_hidden, self.st.games_down, self.st.shelf_down, self.st.game_rename) = (false, 0.0, 0.0, None);
                (self.st.game_over, self.st.game_was) = (None, None);
                self.set_field(Some(Field::Games));
                // The last list is there at once; what has changed since comes a moment later.
                jobs::games(&self.link);
            }
            What::Widget(Island::Shelf) => {
                (self.st.game_over, self.st.game_was) = (None, None);
                jobs::games(&self.link);
            }
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::System) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(p) => {
                if *p == crate::state::Page::Clean && !self.st.clean.busy {
                    self.st.clean = crate::state::Clean { busy: true, ..Default::default() };
                    jobs::clean(&self.link, None);
                }
                self.st.reset_kept = file(BEFORE_RESET).exists();
                self.drafts();
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
                self.st.layouts = os::keyboard::all();
                self.st.packs = os::keyboard::packs();
            }
            _ => {}
        }
    }
    /// What stands in the fields of the settings is what is set.
    pub fn drafts(&mut self) {
        let c = &self.st.cfg;
        for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github), (Field::AirKey, &c.weather.air_key)] {
            self.st.drafts.insert(f, TextBox::new(t));
        }
        self.dirty |= topic::EDIT;
        self.name_drafts();
    }
    /// The names that can be typed in the settings follow what is chosen there: the look of one's own of liquid glass
    /// that is on, and the profile chosen. The one being typed into stays as typed.
    pub fn name_drafts(&mut self) {
        let c = &self.st.cfg;
        let look = c.look.liquid.slot.and_then(|s| c.look.liquid.names.get(s)).cloned().unwrap_or_default();
        let profile = c.profiles.on.and_then(|i| c.profiles.saved.get(i)).map(|p| p.name.clone()).unwrap_or_default();
        for (f, t) in [(Field::LookName, look), (Field::ProfileName, profile)] {
            if self.st.field != Some(f) && self.st.drafts.get(&f).is_none_or(|d| d.text != t) {
                self.st.drafts.insert(f, TextBox::new(&t));
                self.dirty |= topic::EDIT;
            }
        }
    }
    /// Another program is wanted: close what is open, but leave the settings window where it is.
    pub fn step_back(&mut self) {
        if !self.st.settings_stay() {
            return self.close(false);
        }
        self.close_menu();
        self.shown.tip = None;
        self.focus = None;
        self.set_field(None);
        self.before = 0;
        self.dirty |= topic::VIEW;
    }
    /// The settings window is open, and the keyboard is with another program.
    pub fn settings_idle(&self) -> bool {
        self.st.settings_stay() && !self.active
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        self.leave_settings();
        let Some(p) = self.shown.panel.take() else { return self.rest() };
        // One that came by pointing takes nothing from the window that is being typed in.
        let typing = self.soft && self.on.is_some();
        if p.what == What::Picker {
            (self.st.layout_pick, self.picks_held, self.layout_for) = (None, 0, 0);
        }
        self.st.ending = None;
        self.record(None);
        if !typing {
            self.on = None;
            self.commit_field();
            self.set_field(None);
        }
        self.wind_up(&p.what);
        if self.guide.is_some() {
            self.after(Tick::Guide, 350);
        }
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
    }
    /// The settings are about to leave the screen, though not the bar: remember how far down they were.
    /// Keep up with how far down the settings are, so that the list on the left lights the section in view.
    pub fn settings_scrolled(&mut self) {
        let Some((n, slot)) = self.front() else { return };
        let down = self.screens[n].with(&self.st, self.motion, slot, |_, s| matches!(s.what, What::Settings(_)).then(|| s.page.down())).flatten();
        if let Some(d) = down.filter(|d| (*d - self.st.settings_scroll).abs() > 0.5) {
            self.st.settings_scroll = d;
            self.dirty |= topic::VIEW;
        }
    }
    fn leave_settings(&mut self) {
        if !std::mem::take(&mut self.st.settings_shown) {
            return;
        }
        let at = self.shown.panel.as_ref().map(|p| p.monitor);
        if let Some(s) = at.and_then(|m| self.screen(m)).and_then(|s| s.surface(Slot::Sheet)) {
            self.st.settings_down = s.page.down();
        }
        self.dirty |= topic::APPS;
    }
    /// The settings at a page itself, though they may have tiles that lead to it.
    pub fn open_page(&mut self, p: crate::state::Page) {
        self.st.settings_into = true;
        self.open(What::Settings(p), None, None);
    }
    /// One level up in the settings. `keys`: the keyboard goes on from the tile one was in. Returns
    /// whether there was anything above.
    pub fn settings_up(&mut self, keys: bool) -> bool {
        use crate::state::Above;
        if !matches!(self.panel(), Some(What::Settings(_))) {
            return false;
        }
        match self.st.settings_above() {
            None => return false,
            Some(Above::Unfound) => {
                self.st.drafts.insert(Field::Settings, TextBox::default());
                self.dirty |= topic::EDIT;
                self.edited(Field::Settings);
            }
            Some(Above::Page(p)) => self.open_page(p),
            Some(Above::Tiles) => {
                self.focus_tile = self.st.settings_at.filter(|_| keys);
                self.open(What::Settings(crate::state::Page::General), None, None);
            }
        }
        true
    }
    /// Close the settings for good, on the screen or put away.
    pub fn close_settings(&mut self) {
        if self.st.settings_shown {
            self.close(true);
        }
        (self.st.settings_at, self.st.settings_down, self.st.settings_moving) = (None, 0.0, None);
        (self.st.settings_tiles_down, self.st.settings_last) = (0.0, None);
        if let Some(v) = self.st.apps_were.take() {
            self.st.apps_from = v;
        }
        self.dirty |= topic::APPS;
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        self.beside = None;
        self.cancel(Tick::Beside);
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
        self.close_side();
    }
    fn jumps(&self, id: String) {
        let mine = self.st.tasks.iter().find(|t| t.id == id).map_or(&[][..], |t| &t.windows);
        let mut others: Vec<String> = self.st.wins.iter().filter(|w| mine.contains(&w.hwnd) && !w.aumid.is_empty() && w.aumid != id).map(|w| w.aumid.clone()).collect();
        others.dedup();
        others.truncate(3);
        jobs::jumps(&self.link, id, others);
    }
    pub fn close_side(&mut self) {
        self.cancel(Tick::Side);
        self.cancel(Tick::Aside);
        if self.shown.side.take().is_some() {
            self.st.beside = false;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.close_side();
        if matches!(&what, What::Menu(Menu::Isle(_) | Menu::Clip | Menu::Charge | Menu::Bar | Menu::App(_) | Menu::StartButton)) {
            self.st.tried[1] = true;
        }
        if let What::Menu(Menu::App(id)) = &what {
            self.jumps(id.clone());
        }
        self.clear_tray_menu();
        self.beside = None;
        self.cancel(Tick::Beside);
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        match e {
            notify::Event::Denied => {
                self.st.notes_denied = true;
                self.banners();
            }
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                self.banners();
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                let seen = self.seen(&self.st.notes_in());
                let there = &self.st.notes;
                self.st.missed.retain(|id| there.iter().any(|n| n.id == *id));
                if !seen {
                    self.st.missed.extend(fresh.iter().map(|n| n.id));
                }
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    /// Windows keeps its banners to itself for as long as notifications are told here.
    fn banners(&self) {
        if self.run.trial || self.run.hands_off {
            return;
        }
        let a = &self.st.cfg.alerts;
        if a.alone && a.in_pill && !self.st.notes_denied {
            smooth_platform::banners::hush(self.st.notes.iter().map(|n| n.aumid.as_str()));
        } else {
            smooth_platform::banners::give_back();
        }
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // Nothing may take the place of what silences the alarm. The notification waits in the list.
        if self.st.ringing.is_some() || self.st.leaving.is_some() {
            return;
        }
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                let apart = self.st.apart();
                self.st.code = Some(Code { digits: d.clone(), from: from.clone(), copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                if apart {
                    let note = notify::Note { title: crate::views::bar::spaced(&d), body: format!("{} {from}", tr("Code from")), ..n };
                    self.st.toast = Some(Toast { note, until: Instant::now() + secs.max(CODE / 3), to: To::Code });
                    self.dirty |= topic::NOTES;
                }
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None };
        // Nor of what stops the shutdown.
        if self.st.leaving.is_none() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        }
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// The same without reading it out, for so long, and with somewhere to go.
    pub fn tell(&mut self, title: &str, body: &str, to: To, time: Duration) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + time, to });
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.at_hand() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    /// A program is about to open the menu of its icon: ours, with the line that pins the icon or takes it off, stands
    /// over it as soon as it is there.
    pub fn begin_beside(&mut self, t: &tray::Icon, at: crate::acts::At, spot: (i32, i32)) {
        if self.run.hands_off {
            return;
        }
        let pid = tray::owner_pid(t);
        let front = self.tray_menu.as_ref().map_or(0, |m| m.input);
        let held = wins::foreground();
        self.beside = Some(Beside {
            key: t.pin_key.clone(),
            pid: (pid != 0 && !wins::is_shell(pid)).then_some(pid),
            monitor: at.monitor,
            at: (at.x, at.y),
            spot,
            since: Instant::now(),
            before: wins::popups(),
            front: if held == front { 0 } else { held },
            held,
            popup: None,
            gone: 0,
        });
        self.later(Tick::Beside, 40);
    }
    fn look_beside(&mut self) {
        let Some(mut b) = self.beside.take() else { return };
        let now = wins::popups();
        let free = matches!(self.grab, crate::input::Grab::None);
        match b.popup {
            None => {
                b.popup = opened(&b.before, &now, b.spot);
                if b.popup.is_some() {
                    self.show_beside(&b);
                } else if b.since.elapsed() > Duration::from_millis(1200) {
                    // It has none, or cannot be asked: then ours, with all there is in it. A window it has opened
                    // instead is left alone.
                    if free && self.shown.menu.is_none() && wins::foreground() == b.held {
                        self.open_menu(What::Menu(Menu::Tray(b.pid, b.key)), b.monitor, b.at.0, b.at.1);
                    }
                    return;
                }
            }
            Some((h, was)) => match now.iter().find(|p| p.0 == h) {
                Some(p) => {
                    b.gone = 0;
                    if p.1 != was {
                        b.popup = Some(*p);
                        self.show_beside(&b);
                    }
                }
                // Being clicked, the line stays until the button is let go.
                None if !free => {}
                None if b.gone > 0 => return self.close_menu(),
                None => b.gone += 1,
            },
        }
        self.beside = Some(b);
        self.later(Tick::Beside, 50);
    }
    fn show_beside(&mut self, b: &Beside) {
        let Some((_, r)) = b.popup else { return };
        let Some(s) = self.screen(b.monitor) else { return };
        let ((x, y), k) = (s.desktop_point(r.x as i32, r.y as i32), s.scale);
        self.hide_tip();
        self.focus = None;
        // The keyboard stays with the program, or its menu would close.
        self.shown.menu = Some(Panel { what: What::Menu(Menu::Beside(b.key.clone())), monitor: b.monitor, from: rect(x, y, r.w / k, r.h / k) });
        self.dirty |= topic::VIEW;
    }
    /// Something else was clicked, or our line: the menu of the program goes too.
    pub fn end_beside(&mut self) {
        let Some(b) = self.beside.take() else { return };
        self.cancel(Tick::Beside);
        let Some((h, _)) = b.popup else { return };
        let gone = wins::cancel_menu(h);
        let panel = self.tray_in_panel();
        self.clear_tray_menu();
        // Menus that programs draw themselves close when the keyboard goes elsewhere.
        if panel || !gone {
            if let Some(input) = self.screen(b.monitor).map(|s| s.input) {
                win::focus(input);
            }
        }
        if !panel && b.front != 0 && wins::exists(b.front) {
            wins::activate(b.front);
        }
    }

    fn tray_foreground(&mut self, settled: bool) {
        // Our line over the menu is being clicked: that comes first.
        if self.beside.is_some() && !matches!(self.grab, crate::input::Grab::None) {
            return self.later(Tick::TrayMenu, 120);
        }
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}, {} {}", limit(w.used), tr("resets in"), smooth_core::date::span(w.resets_at - now)))
                    }
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus, finish: t.finish });
            }
        }
        if file("stopwatch.json").exists() {
            let w: smooth_core::store::Stopwatch = store::load(&file("stopwatch.json"));
            self.st.stopwatch = (w != Default::default()).then_some(w);
        }
        let alarm: smooth_core::store::Alarm = if file("alarm.json").exists() { store::load(&file("alarm.json")) } else { Default::default() };
        // One that was missed by more than a while has nothing to say any more.
        if alarm.at > util::local_now() - 600 {
            self.st.alarm = Some(alarm);
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        self.st.update.before = Version::parse(&self.memory.before);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.name();
        match news {
            // Put in place unseen, and nobody wants to hear of versions.
            Some(News::Updated) if self.st.cfg.general.auto_update && !self.st.cfg.general.updates => {}
            Some(News::Updated) => self.say_update(&tr("Glide Island is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Glide Island {} did not start").replace("{}", &Version::parse(&v).map_or(v, |v| v.name())), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    /// Profiles from a file: added to the others, and the user is told what came of it.
    fn import_profiles(&mut self, list: Vec<smooth_core::config::Profile>) {
        use smooth_core::config::Profiles;
        if list.is_empty() {
            return self.say(tr("There are no profiles in this file"), "");
        }
        let mut got = (vec![], false);
        self.set(|c| got = Profiles::take(c, list));
        let (names, full) = (got.0.join(", "), tr("There can be {} profiles at most. Remove one first").replace("{}", &Profiles::MOST.to_string()));
        match (got.0.is_empty(), got.1) {
            (true, true) => self.say(tr("That did not work"), &full),
            (true, false) => self.say(tr("This profile is here already"), ""),
            (false, true) => self.say(tr("Profile added"), &format!("{names}. {full}")),
            (false, false) => self.say(tr("Profile added"), &names),
        }
    }
    fn checks_updates(&self) -> bool {
        self.st.cfg.general.updates || self.st.cfg.general.auto_update
    }
    /// Once for each version while this copy runs: what went wrong would go wrong again.
    fn may_install(&self, v: Version) -> bool {
        self.st.cfg.general.auto_update && !self.run.trial && !self.run.hands_off && self.memory.trusts(v) && self.tried != Some(v)
    }
    /// The bar is gone for a moment then, so not under anybody's hands, nor while a film is on or something is counted down.
    fn install_unseen(&mut self) {
        let Some(v) = self.st.update.newer().map(|r| r.version).filter(|v| self.may_install(*v)) else { return };
        if self.st.update.busy() {
            return;
        }
        let away = !self.visible || util::idle_seconds() >= AWAY;
        let busy = self.game || !self.covered.is_empty() || self.st.timer.is_some() || self.st.alarm.is_some() || self.st.ringing.is_some() || self.st.leaving.is_some();
        if !away || busy {
            return self.later(Tick::Install, 60_000);
        }
        (self.tried, self.by_itself) = (Some(v), true);
        self.fetch_update();
    }
    /// Fetch the new version and put it in place.
    pub fn fetch_update(&mut self) {
        if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
            self.st.update.stage = Stage::Fetching(0.0);
            self.dirty |= topic::UPDATE;
            crate::update::fetch(&self.link, r, self.run.trial);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        if asked || self.seen(&What::Update) {
            self.memory.seen(v, util::now());
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        } else if self.may_install(v) {
            // It tells once it is in place.
            self.later(Tick::Install, 0);
        } else if self.st.cfg.general.updates && !self.quiet() && !self.game && self.memory.tell(v, util::now()) {
            // Not while somebody wants quiet. A later look tells it then.
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            self.say_update(&tr("Glide Island {} is here").replace("{}", &v.name()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus, finish: t.finish.clone() };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    /// So does the stopwatch.
    pub fn stopwatch_changed(&mut self) {
        let kept = file("stopwatch.json");
        match &self.st.stopwatch {
            Some(w) => drop(store::save(&kept, w)),
            None => drop(std::fs::remove_file(kept)),
        }
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER | topic::VIEW;
    }
    /// An alarm outlives a restart, of the program or of the computer.
    pub fn alarm_changed(&mut self) {
        let kept = file("alarm.json");
        match &self.st.alarm {
            Some(a) => drop(store::save(&kept, a)),
            None => drop(std::fs::remove_file(kept)),
        }
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
    }
    /// The alarm rings, whatever is quiet otherwise, until it is clicked or a minute is over.
    fn ring(&mut self) {
        let Some(a) = self.st.alarm.take() else { return };
        self.alarm_changed();
        let late = util::local_now() - a.at;
        self.finish(&a.finish, late);
        // The countdown to a shutdown says enough.
        if self.st.leaving.is_some() {
            return;
        }
        self.say(tr("Alarm"), &self.st.clock(smooth_core::date::minutes(a.at)));
        let until = Instant::now() + RING;
        if let Some(t) = &mut self.st.toast {
            t.until = until;
        }
        self.st.ringing = Some(until);
        self.later(Tick::Ring, RING.as_millis() as u64);
        if !self.run.hands_off {
            smooth_platform::audio::ring(true);
        }
    }
    /// Silences the alarm; tells whether it was ringing.
    pub fn hush(&mut self) -> bool {
        if self.st.ringing.take().is_none() {
            return false;
        }
        smooth_platform::audio::ring(false);
        self.cancel(Tick::Ring);
        self.st.toast = None;
        self.dirty |= topic::NOTES;
        true
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        crate::planner::beep(MB_ICONASTERISK);
        let len = smooth_core::date::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.finish(&t.finish, Instant::now().saturating_duration_since(t.ends).as_secs() as i64);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.st.tried_notes = was.alerts != now.alerts;
        if (was.alerts.alone, was.alerts.in_pill) != (now.alerts.alone, now.alerts.in_pill) {
            self.banners();
        }
        // What is already written down goes, or is written after all.
        self.unsaved.stash |= was.feeds.forget_codes != now.feeds.forget_codes;
        self.after(Tick::Save, 400);
        self.name_drafts();
        // The small task manager lists by the other measure at once.
        if was.bar.gauges.by != now.bar.gauges.by {
            self.later(Tick::Stats, 0);
        }
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens || was.bar.screens_off != now.bar.screens_off {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        } else if (&was.bar.homes, &was.bar.order) != (&now.bar.homes, &now.bar.order) && !matches!(self.grab, crate::input::Grab::Island(..)) {
            self.fit_screens();
        }
        let g = |c: &Config| {
            let g = &c.general;
            (
                g.replace_taskbar,
                g.win_key,
                g.alt_tab,
                g.media_keys && c.bar.order.contains(&Island::Pill),
                g.clips_key && c.feeds.clipboard,
                g.snip,
                c.home.notifications || c.home.notes_aside,
                c.bar.reserve_space,
                c.bar.hide,
            )
        };
        // What windows make room for on each screen.
        let room = |b: &smooth_core::config::Bar| {
            let all: Vec<_> = self.st.displays.iter().map(|d| d.key.clone()).collect();
            let whole = |m: isize| self.st.displays.iter().find(|d| d.monitor == m).is_none_or(|d| self.st.whole_bar(d));
            let on = |s: &Overlay| {
                let key = self.st.screen_key(s.m.id);
                let away = b.tucked_on(key);
                (b.held(&b.order_on(key, &all, whole(s.m.id)), &away), away)
            };
            self.screens.iter().map(on).collect::<Vec<_>>()
        };
        // Every change of the room resizes all maximised windows, on each screen. An island on its way to another one
        // goes past several edges, so that waits until it is let go: see `fit_screens`.
        if g(&was) == g(&now) && !self.carrying() && (room(&was.bar) != room(&now.bar) || was.bar.stand != now.bar.stand) {
            self.reserve();
            self.look_around();
        }
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        } else if was.shortcuts != now.shortcuts {
            self.keys();
        }
        if (was.general.shake_pointer, was.general.shake, was.general.shake_size) != (now.general.shake_pointer, now.general.shake, now.general.shake_size) {
            self.shake_pointer();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if self.st.games.is_none() && now.bar.order.contains(&Island::Shelf) && !was.bar.order.contains(&Island::Shelf) {
            jobs::games(&self.link);
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.weather.town != now.weather.town || was.weather.air_key != now.weather.air_key {
            (self.st.air, self.st.air_more, self.st.air_trouble) = (None, None, None);
            self.later(Tick::Air, 0);
        }
        if was.weather != now.weather {
            self.dirty |= topic::WEATHER;
        }
        if was.cleaning != now.cleaning {
            // What was agreed to is no longer what would be done.
            self.st.clean.sure = false;
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates || now.general.auto_update && !was.general.auto_update {
            // Not as if asked for: then it would only be shown, and not put in place.
            self.later(Tick::Update, 0);
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
            // The three dots come and go with them, also for one that is neither open nor pinned.
            self.dirty |= topic::APPS;
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size || was.look.hover != now.look.hover {
            self.after(Tick::Restyle, 0);
        }
        if was.look.appear != now.look.appear {
            // Show at once what it looks like.
            self.later(Tick::ShowAppear, 60);
        }
        if was.look.appear_small != now.look.appear_small {
            // The tip of the choice comes out anew.
            self.shown.tip = None;
            self.dirty |= topic::VIEW;
            self.later(Tick::Tip, 280);
        }
        // Another sign shows itself as it comes; another shape of the same one is shown.
        let forms = |b: &smooth_core::config::Bar| (b.start_look.peak, b.start_look.strait, b.start_look.surf, b.start_look.flow);
        if forms(&was.bar) != forms(&now.bar) && was.bar.start_sign == now.bar.start_sign {
            self.after(Tick::ShowTurn(true), 350);
            self.after(Tick::ShowTurn(false), 1500);
        }
        if was.look.hover != now.look.hover {
            self.later(Tick::ShowHover, 260);
        }
        self.later(Tick::Signs, 700);
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            let kept = if st.cfg.feeds.forget_codes { st.stash.lasting() } else { std::borrow::Cow::Borrowed(&st.stash) };
            ok &= store::save(&file("stash.json"), &*kept).is_ok();
        }
        if u.jots {
            ok &= store::save(&file("notes.json"), &st.jots).is_ok();
        }
        if u.shelves {
            ok &= store::save(&file("lists.json"), &st.shelves).is_ok();
        }
        if u.searches {
            ok &= store::save(&file("searches.json"), &st.searches).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
            ok &= store::save(&file("games.json"), &st.game_times).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.screen_time();
        self.keep_timer();
        self.forget_gone();
        self.save();
        audio::stop_listening();
        keys::stop();
        smooth_platform::shake::set(false, false, self.st.cfg.general.shake_size);
        smooth_platform::shake::restore_if_left();
        tray::stop();
        if !self.run.trial && !self.run.hands_off {
            smooth_platform::banners::give_back();
        }
        self.screens.clear();
        crate::fuse::disarm();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    let mut app = App::new(run)?;
    if let Some(since) = run.signing_in {
        // How long it took from the start of the program until the bar was there.
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(file("startup.txt")) {
            let _ = std::io::Write::write_all(&mut f, format!("ready after {} ms\n", since.elapsed().as_millis()).as_bytes());
        }
    }
    app.main_loop();
    Ok(())
}
