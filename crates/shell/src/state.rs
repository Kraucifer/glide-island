//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island, Nook};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{Alarm, OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The month and what is planned, from the date on the bar.
    Calendar,
    /// A round clock face, from the time on the bar.
    Clock,
    /// The keyboard layouts to choose from, from the layout on the bar.
    Layouts,
    /// The keyboard layouts in the middle of the screen, called up by Win+Space when there are more than two.
    Picker,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
    /// A notification in a window of its own.
    Note,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    /// A second list, opened from the menu of the bar or of Start's button.
    Part(MenuPart),
    /// What can be done with an island: which screens it is on, whether it hides.
    Isle(Island),
    /// What the island of the text copied last shows.
    Clip,
    Power,
    /// Start's button: the power menu, with the settings and an administrator's command line on top.
    StartButton,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// A folder among the pins of Start.
    StartFolder(String),
    /// What the battery island shows.
    Charge,
    /// A game among the others.
    Game(String),
    /// How the games are sorted and laid out.
    Games,
    /// Asks whether all settings are really to be reset, in the middle of their window.
    Reset,
    /// The languages of the interface, each by its own name.
    Language,
}

impl Menu {
    /// The menu of an island.
    pub fn of(i: Island) -> Menu {
        match i {
            Island::Charge => Menu::Charge,
            Island::Clip => Menu::Clip,
            _ => Menu::Isle(i),
        }
    }
}

/// What goes into a list of its own, so that no menu is as high as the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPart {
    /// The islands about this computer, those that tell something else, and those to do something with.
    Computer,
    Facts,
    Handy,
    /// From Start's button: the programs of the graphics card, tools of Windows, the bar itself, and the power.
    Graphics,
    Tools,
    Panel,
    Power,
    /// The screens an island is on.
    Screens(Island),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Games,
    Home,
    Start,
    Search,
    Devices,
    Layout,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Clean,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 16] = [
        Page::General,
        Page::Look,
        Page::Bar,
        Page::Games,
        Page::Home,
        Page::Start,
        Page::Search,
        Page::Devices,
        Page::Layout,
        Page::Alerts,
        Page::Keys,
        Page::Ai,
        Page::Feeds,
        Page::Clean,
        Page::Privacy,
        Page::About,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The name of the folder of Start that is open.
    Folder,
    /// A new to-do or event in the calendar of the date on the bar.
    Plan,
    /// The name of the look of one's own of liquid glass that is on.
    LookName,
    /// The name of the profile of the look that is chosen.
    ProfileName,
    /// The search for a language in the picker of layouts.
    Language,
    /// The search among the programs in the small task manager.
    Processes,
    /// The key for IQAir.
    AirKey,
    /// The search among the games.
    Games,
    /// The new name of a game added by hand.
    GameName,
    /// The time of the alarm.
    Alarm,
    /// The search in the settings.
    Settings,
}
impl Field {
    /// Shown as dots, never copied out nor read aloud.
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::AirKey)
    }
}

/// When the search among the programs has grown out of its button far enough for its text.
pub const FIND_ROOM: Duration = Duration::from_millis(210);
/// How long a cover in the games takes to come forward.
pub const COVER_GROW: Duration = Duration::from_millis(160);
/// The most programs held on top of the small task manager at once.
pub const HELD_MOST: usize = 3;

/// The id our own settings go by among the apps.
pub const SETTINGS: &str = "smooth:settings";

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
    /// One part of liquid glass: refraction, depth, light angle, highlight, dispersion, frost.
    Liquid(u8),
    /// How round panels are, by hand.
    Radius,
    /// How much colour painted glass takes.
    Paint,
    /// How large the shaken pointer grows.
    Shake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    /// Pressed on these edges of Start or of the resources panel (see `views::start::LEFT`, `RIGHT`, `FAR`, `NEAR`):
    /// a drag resizes it.
    ResizeStart(u8),
    /// Pressed on the top of the settings: a drag moves them, a double click makes them fill the screen.
    MoveSettings,
    /// The privacy policy, in the browser.
    Policy,
    /// A panel that can be pulled away from the bar, held by an empty part of it.
    MovePanel,
    /// Pressed on the top of the panel of pinned games: a drag takes it to the other side of the window.
    MoveShelf,
    /// Pressed on the edge of that panel: a drag makes it wider.
    ResizeShelf,
    /// The settings, at a row found by the search: its page, the group it is folded into and its name.
    SettingsRow(Page, Option<u8>, String),
    /// Unfold a group of islands in the settings, or fold it.
    Group(u8),
    /// The maps in a window, with what to look for there.
    Maps(String),
    /// Put the settings away to their icon among the apps.
    Minimize,
    /// The settings fill the screen above the bar, or go back to their size.
    Maximize,
    /// A section of a page of the settings, from the list on the left: its page, its number there and how far down
    /// the page it begins.
    Section(Page, usize, f32),
    /// Hide or show the sections of the open page in the list on the left.
    FoldSettings,
    /// Empty the search among the programs and fold it back into its button.
    CloseFind,
    /// Take a screenshot.
    Snip,
    /// Hold a program on top of the small task manager, or let it go.
    Hold(String),
    /// Take the next keys pressed as the shortcut for this, or stop.
    Record(Option<smooth_core::shortcut::Action>),
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    /// First among the pins in Start, or in its folder.
    StartFront(String),
    /// Show what is in a folder of Start, or the pins again.
    StartFolder(Option<String>),
    RenameFolder(String),
    /// Its apps back among the other pins, where it was.
    Ungroup(String),
    OutOfFolder(String),
    Uninstall(String),
    HideApp(String),
    ShowApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    /// The small task manager asks first: the program, by its file, whose end is offered; `None` takes it back.
    EndAsk(Option<String>),
    /// Every process of a program, by its file.
    EndExe(String),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    /// An alarm at so many minutes after midnight, the next time it is that late.
    Alarm(i64),
    /// Not to ring, or to be quiet.
    AlarmStop,
    /// One of the wheels a time is set with: hours, minutes or seconds.
    Dial(usize),
    DialClose,
    /// The program the music comes from.
    Player,
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    /// The microphone everything records from.
    Input(String),
    Mixer,
    Mute,
    MuteMic,
    /// The next keyboard layout, in whatever is typed into.
    NextLayout,
    /// That keyboard layout.
    Layout(isize),
    /// The battery island shows names (0), icons (1) or numbers (2), or stops.
    ChargeShows(u8),
    /// Start shows its pins as a list, or as tiles.
    StartList(bool),
    /// All apps instead of the pins, and back.
    AllApps(bool),
    /// All apps as tiles, or as one list under letters.
    AllTiles(bool),
    /// The letters to jump to in all apps, and a jump to one.
    Letters(bool),
    Letter(char),
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    /// Clear away what the settings choose; asks once more before what cannot be brought back.
    Clean,
    CleanNot,
    /// All settings as Smooth comes; `Menu::Reset` asks first.
    Reset,
    /// The settings as they were before the reset.
    ResetBack,
    GameAdd,
    /// Only the games of one place, or all.
    GamesTab(crate::views::games::Part),
    GameCover(String),
    GameRename(String),
    GameForget(String),
    /// Show the hidden games too, until the window is opened again.
    GamesHidden,
    /// A key from the website of IQAir: in a window of its own, or in the browser.
    AirKey(bool),
    /// Forget the key for IQAir.
    AirOut,
    /// The map of the air on the website of IQAir, in a window of its own.
    AirMap,
    /// The map of rain and snow on the website of Windy, the same way.
    RainMap,
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    ClaudeSetup,
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    /// One of the layouts found by the search in the picker.
    Language(usize),
    /// The picker with every layout there is.
    FindLanguage,
    /// Have Windows download the pack of a language: de-DE.
    LanguagePack(String),
    Quit,
    /// Give the bar back to Windows until the icon in its notification area is clicked.
    ToWindows,
    /// Put an island on the bar or take it off.
    Island(smooth_core::config::Island),
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// The wheels a time is set with, as on a phone: how far each has turned, and where it is going to stop.
/// They go round without end, so neither is held to the numbers there are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    pub alarm: bool,
    pub at: [f32; 3],
    pub to: [f32; 3],
}
impl Dial {
    /// Numbers on each wheel.
    pub const ROUND: [i64; 3] = [24, 60, 60];
    /// `secs`: how long, or since midnight.
    pub fn new(alarm: bool, secs: i64) -> Self {
        let at = Self::split(secs).map(|v| v as f32);
        Self { alarm, at, to: at }
    }
    fn split(secs: i64) -> [i64; 3] {
        [secs / 3600 % 24, secs / 60 % 60, secs % 60]
    }
    /// An alarm is set to the minute.
    pub fn wheels(&self) -> usize {
        if self.alarm {
            2
        } else {
            3
        }
    }
    pub fn value(&self, i: usize) -> i64 {
        (self.to[i].round() as i64).rem_euclid(Self::ROUND[i])
    }
    pub fn secs(&self) -> i64 {
        self.value(0) * 3600 + self.value(1) * 60 + if self.alarm { 0 } else { self.value(2) }
    }
    pub fn turn(&mut self, i: usize, by: i64) {
        self.to[i] = self.to[i].round() + by as f32;
    }
    /// Turn to a time that was typed, each wheel the shorter way round.
    pub fn show(&mut self, secs: i64) {
        for (i, v) in Self::split(secs).into_iter().enumerate() {
            let n = Self::ROUND[i];
            let by = (v - self.value(i)).rem_euclid(n);
            self.turn(i, if by > n / 2 { by - n } else { by });
        }
    }
    /// One frame closer to where they stop; `false` when they are there.
    pub fn step(&mut self) -> bool {
        let mut going = false;
        for (at, to) in self.at.iter_mut().zip(self.to) {
            let d = to - *at;
            if d.abs() < 0.01 {
                *at = to;
            } else {
                *at += d * 0.24;
                going = true;
            }
        }
        going
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// How far a cleaning is.
#[derive(Clone, Debug, Default)]
pub struct Clean {
    pub busy: bool,
    /// Asked whether it is really meant.
    pub sure: bool,
    pub found: Option<smooth_platform::clean::Found>,
    pub gone: Option<smooth_platform::clean::Found>,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(usize),
    Idle,
}

/// A pin of Start on its way to another place: which one, the order it would make, where the pointer is in
/// the list, and the pin it would make a folder with when let go right there.
#[derive(Clone, Debug, PartialEq)]
pub struct StartDrag {
    pub id: String,
    pub order: Vec<String>,
    pub at: (f32, f32),
    pub into: Option<String>,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// The colour the glass is painted, when it is.
    pub paint: Option<Color>,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    /// What is pinned in the Start menu of Windows, and those pins as Windows keeps them.
    pub start_menu_pins: Vec<String>,
    pub start_shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub logo: crate::logo::Logo,
    /// The glass Start button, drawn ahead of time.
    pub start_glass: crate::mark::Glass,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    /// The title and the artist of the song that played last: the pill stays as long as it was with it.
    pub last_song: Option<(String, String)>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    /// The keyboard layout of what is typed into.
    pub layout: Option<os::keyboard::Layout>,
    /// All of them, for the list to choose from, and the one chosen last by Win+Space.
    pub layouts: Vec<os::keyboard::Layout>,
    pub layout_pick: Option<isize>,
    /// Every layout that comes with Windows, once somebody looks for one; the picker shows them all, not only those in
    /// use; and which of those found is chosen, and which is the first on the screen.
    pub languages: Vec<os::keyboard::Known>,
    pub layout_add: bool,
    pub language_at: usize,
    pub language_from: usize,
    /// The languages Windows itself can be shown in.
    pub packs: Vec<String>,
    /// How many apps the wheel has gone past on the bar of each screen.
    pub apps_from: HashMap<isize, usize>,
    /// What the keys of Windows itself switch layouts with, in words.
    pub layout_keys: Vec<String>,
    /// Wireless things and how full their batteries are.
    pub charged: Vec<os::charge::Charged>,
    /// A pin of Start being moved, and the folder of Start that is open.
    pub start_drag: Option<StartDrag>,
    pub start_folder: Option<String>,
    /// Start shows all apps instead of the pins, and the letters to jump to.
    pub start_all: bool,
    pub start_letters: bool,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    /// Every program that runs, the hungriest first, while the small task manager or a panel of one part is open.
    pub top: Vec<os::stats::Process>,
    /// The search among the programs is open, and since when it has been growing or shrinking.
    pub find_open: bool,
    pub find_since: Option<Instant>,
    /// The programs held on top of the small task manager, the one held last first; and when it was.
    pub held: Vec<String>,
    /// The shortcut whose keys are being recorded.
    pub recording: Option<smooth_core::shortcut::Action>,
    /// What the user's own shortcuts do, in the order the key hook counts them.
    pub binds: Vec<smooth_core::shortcut::Action>,
    /// The program the small task manager offers to end, after a first click.
    pub ending: Option<String>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The screen notifications have a window on.
    pub note_on: isize,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub air: Option<smooth_core::feeds::Air>,
    /// Why IQAir did not answer the last time.
    pub air_trouble: Option<smooth_core::feeds::AirTrouble>,
    pub towns: Vec<Town>,
    pub clean: Clean,
    /// The settings from before a reset are kept and can be brought back.
    pub reset_kept: bool,
    /// Those installed through Steam, once looked for.
    pub games: Option<Vec<os::apps::Game>>,
    /// How long those added by hand were played, by their file.
    pub game_times: std::collections::BTreeMap<String, smooth_core::store::Played>,
    /// The launchers on this computer.
    pub launchers: Vec<smooth_core::config::Launcher>,
    pub games_tab: crate::views::games::Part,
    pub games_hidden: bool,
    /// How far down the part with those added by hand is.
    pub games_down: f32,
    /// How far the things kept in the main panel are scrolled down, and where they are going to stop.
    pub stash_down: (f32, f32),
    /// The same for the panel of pinned games.
    pub shelf_down: f32,
    /// The game under the pointer, the one it has just left, and since when.
    pub game_over: Option<String>,
    pub game_was: Option<String>,
    pub game_since: Option<Instant>,
    pub game_rename: Option<String>,
    /// The app under the pointer in Start.
    pub start_over: Option<String>,
    /// The program of Steam, whose icon the island of games has.
    pub steam: Option<String>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    pub alarm: Option<Alarm>,
    /// The wheels under the field of the timer or of the alarm.
    pub dial: Option<Dial>,
    /// The alarm rings until then, unless it is told to stop.
    pub ringing: Option<Instant>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// All screens there are, with a bar or not.
    pub displays: Vec<os::power::Display>,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
    /// The page of the settings, open or put away: until they are closed they have an icon among the apps.
    pub settings_at: Option<Page>,
    /// They are on the screen right now.
    pub settings_shown: bool,
    /// How far down that page was when they were put away.
    pub settings_down: f32,
    /// How far down the open page is now, for the list on the left to show which section is in view.
    pub settings_scroll: f32,
    /// The section picked in the list on the left, until the page is scrolled by hand.
    pub settings_section: Option<usize>,
    /// The sections of the open page are hidden in the list on the left.
    pub settings_folded: bool,
    /// The group of islands that is unfolded in the settings.
    pub settings_group: Option<u8>,
    /// The row the search in the settings led to, lit until something else is opened.
    pub settings_found: Option<String>,
    /// The panel pulled away from the bar is being moved or stretched right now.
    pub loose_held: Option<u8>,
    /// Where the settings are while they are being dragged, in units of the interface of their screen.
    pub settings_moving: Option<(f32, f32)>,
    /// The panels pulled away from the bar, the front one last.
    pub loose: Vec<crate::loose::Loose>,
    /// Where the wheel had got to among the apps before the row went on to the icon of the settings.
    pub apps_were: Option<HashMap<isize, usize>>,
    /// Liquid glass is looking at the screen to bend what is really behind it.
    pub honest: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            paint: None,
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            start_menu_pins: vec![],
            start_shortcuts: vec![],
            logo: Default::default(),
            start_glass: Default::default(),
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            last_song: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            dial: None,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            layout: None,
            layouts: vec![],
            layout_pick: None,
            languages: vec![],
            layout_add: false,
            language_at: 0,
            language_from: 0,
            packs: vec![],
            apps_from: HashMap::new(),
            layout_keys: vec![],
            charged: vec![],
            start_drag: None,
            start_folder: None,
            start_all: false,
            start_letters: false,
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            ending: None,
            find_open: false,
            find_since: None,
            held: vec![],
            recording: None,
            binds: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            note_on: 0,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            air: None,
            air_trouble: None,
            clean: Default::default(),
            reset_kept: false,
            games: None,
            game_times: Default::default(),
            launchers: vec![],
            games_tab: crate::views::games::Part::All,
            games_hidden: false,
            games_down: 0.0,
            stash_down: (0.0, 0.0),
            shelf_down: 0.0,
            game_over: None,
            start_over: None,
            game_was: None,
            game_since: None,
            game_rename: None,
            steam: os::apps::steam_exe(),
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            alarm: None,
            ringing: None,
            tab: Tab::Stash,
            day: Date::of(now),
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            displays: vec![],
            main: 0,
            claude_ready: false,
            autostart: false,
            settings_at: None,
            settings_shown: false,
            settings_down: 0.0,
            settings_scroll: 0.0,
            settings_section: None,
            settings_folded: false,
            settings_group: None,
            settings_found: None,
            loose_held: None,
            settings_moving: None,
            loose: vec![],
            apps_were: None,
            honest: false,
        }
    }
    /// The colours of the glass of `what`: painted, when the windows are, and the islands too if they are asked to be.
    pub fn glass_pal(&self, what: &What) -> Palette {
        let island = matches!(what, What::Island(_));
        let pal = match self.paint {
            Some(c) if self.cfg.look.paint_islands || !island => self.pal.painted(c, self.cfg.look.paint_amount),
            _ => self.pal,
        };
        // Panels are full of small text, and can be over a white window.
        if island {
            pal
        } else {
            pal.sheltered()
        }
    }
    /// The colour `look.paint` names: the accent, the accent of Windows (`windows`, 0xrrggbb) or its own.
    pub fn paint_of(paint: &str, accent: Color, windows: Option<u32>) -> Option<Color> {
        match paint {
            "" => None,
            "accent" => Some(accent),
            "windows" => Some(windows.map_or(accent, smooth_core::color::rgb)),
            c => Color::parse(c),
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    /// The settings stay where they are when another program is clicked, as a window does. Filling the screen they are
    /// put away: they lie above every program and would hide the one that was clicked.
    pub fn settings_stay(&self) -> bool {
        self.settings_shown && !self.cfg.general.settings_big
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if id == SETTINGS {
            return tr("Glide Island settings").into();
        }
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether a screen is to have the whole bar: the main one, and those it is doubled on.
    pub fn whole_bar(&self, d: &os::power::Display) -> bool {
        d.primary || self.cfg.bar.all_screens && !self.cfg.bar.screens_off.contains(&d.key)
    }
    /// Whether a screen is to have a bar, be it for a single island that lives there.
    pub fn has_bar(&self, d: &os::power::Display) -> bool {
        let b = &self.cfg.bar;
        self.whole_bar(d) || b.order.iter().any(|i| b.settles(*i) && b.home(*i) == Some(d.key.as_str()))
    }
    /// Whether an island can be sent to another screen.
    pub fn can_move(&self, i: Island) -> bool {
        self.displays.len() > 1 && self.cfg.bar.settles(i)
    }
    /// Have an island on that screen alone. While the bar is not doubled, the main screen is where all of them are
    /// unless told otherwise.
    pub fn send_to(&self, i: Island, key: &str) -> impl Fn(&mut Config) + 'static {
        let key = key.to_string();
        let plain = !self.cfg.bar.all_screens && self.displays.iter().any(|d| d.primary && d.key == key);
        move |c| c.bar.house(i, (!plain).then_some(key.as_str()))
    }
    /// What the settings know a screen by; empty for one that is not known.
    pub fn screen_key(&self, monitor: isize) -> &str {
        self.displays.iter().find(|d| d.monitor == monitor).map_or("", |d| d.key.as_str())
    }
    /// The same of all screens with a bar.
    pub fn bar_keys(&self) -> Vec<String> {
        self.displays.iter().filter(|d| self.has_bar(d)).map(|d| d.key.clone()).collect()
    }
    /// The islands of one screen, in order.
    pub fn order_on(&self, monitor: isize) -> Vec<Island> {
        let all: Vec<_> = self.displays.iter().map(|d| d.key.clone()).collect();
        let whole = self.displays.iter().find(|d| d.monitor == monitor).is_none_or(|d| self.whole_bar(d));
        self.cfg.bar.order_on(self.screen_key(monitor), &all, whole)
    }
    /// The parts of its edges that are put away.
    pub fn tucked_on(&self, monitor: isize) -> Vec<Nook> {
        self.cfg.bar.tucked_on(self.screen_key(monitor))
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        // What is on a screen without a bar has to be somewhere: on the main one.
        let rest = || monitor == self.main && self.displays.iter().any(|d| !self.whole_bar(d));
        b.all_screens && (b.apps_on == AppsOn::Own && !rest() || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let mut v =
            if !self.own_only(monitor) { self.tasks.clone() } else { smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor)) };
        // Our own settings come last, as a program just started would.
        if self.settings_at.is_some() {
            v.push(Task { id: SETTINGS.into(), windows: vec![-1], pinned: false });
        }
        v
    }
    /// The apps the user moved behind the three dots, open or not: nothing put away is ever lost.
    pub fn put_away(&self) -> Vec<Task> {
        let pins = self.pins();
        let task = |id: &String| Task { id: id.clone(), windows: self.wins.iter().filter(|w| self.owner.get(&w.hwnd) == Some(id)).map(|w| w.hwnd).collect(), pinned: pins.contains(id) };
        self.cfg.bar.hidden_apps.iter().map(task).collect()
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// Whether the timer or the alarm runs.
    pub fn counting(&self, i: Island) -> bool {
        match i {
            Island::Timer => self.timer.is_some(),
            Island::Alarm => self.alarm.is_some(),
            _ => false,
        }
    }
    /// What counts down inside the pill: all that runs and was not pulled out of it.
    pub fn counts(&self) -> Vec<Island> {
        Island::COUNTS.into_iter().filter(|i| self.counting(*i) && !self.cfg.bar.order.contains(i)).collect()
    }
    /// Notifications have a window of their own.
    pub fn apart(&self) -> bool {
        self.cfg.alerts.in_pill && self.cfg.alerts.apart
    }
    /// The one in that window now, on this screen.
    pub fn note_apart(&self, monitor: isize) -> Option<&Toast> {
        self.toast.as_ref().filter(|t| self.apart() && self.note_on == monitor && t.until > Instant::now())
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().filter(|_| !self.apart()).map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            // What counts down stands beside these two, see `counts`.
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.counts().is_empty() {
            Pill::Timer
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        // One of ours without a time lasts the day; with one (00:00 too) it is a moment. Those written down before
        // times were told apart have only midnight to go by.
        let whole = |e: &OwnEvent| !e.timed && e.start == day.at(0);
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, if whole(e) { b } else { e.start }, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheels_go_round_and_stop_on_a_number() {
        let mut d = Dial::new(false, 5 * 60);
        d.turn(1, -6);
        assert_eq!((d.value(1), d.secs()), (59, 59 * 60));
        d.turn(0, -1);
        assert_eq!(d.secs(), 23 * 3600 + 59 * 60);
        // The shorter way: from 59 to 1 are two steps on.
        d.show(3600 + 61);
        assert_eq!(d.secs(), 3661);
        assert_eq!(d.to, [1.0, 1.0, 1.0]);
        for _ in 0..200 {
            d.step();
        }
        assert!(!d.step() && d.at == d.to);
        let mut a = Dial::new(true, 7 * 3600 + 30 * 60 + 12);
        assert_eq!((a.wheels(), a.secs()), (2, 7 * 3600 + 30 * 60));
        a.turn(1, 30);
        assert_eq!(a.secs(), 7 * 3600);
    }

    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn what_counts_down_stays_in_the_pill_until_pulled_out() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        assert_eq!((st.pill(), st.counts()), (Pill::Idle, vec![]));
        st.alarm = Some(Alarm { at: 100, set: 0 });
        assert_eq!((st.pill(), st.counts()), (Pill::Timer, vec![Island::Alarm]));
        st.timer = Some(Timer { total: 60, ends: Instant::now() + Duration::from_secs(60), paused: None, focus: false });
        assert_eq!(st.counts(), [Island::Timer, Island::Alarm]);
        st.cfg.bar.pull_out(Island::Alarm);
        assert_eq!(st.counts(), [Island::Timer]);
        st.cfg.bar.pull_out(Island::Timer);
        assert_eq!((st.pill(), st.counts()), (Pill::Idle, vec![]));
        let at = |i| st.cfg.bar.order.iter().position(|o| *o == i).unwrap();
        assert_eq!((at(Island::Timer), at(Island::Alarm)), (at(Island::Pill) + 1, at(Island::Pill) + 2));
    }
    #[test]
    fn settings_stand_among_the_apps_until_closed() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        st.tasks = vec![Task { id: "pin".into(), windows: vec![], pinned: true }];
        // Put away, an app is still found, whether or not it is open.
        st.cfg.bar.hidden_apps = vec!["gone".into()];
        assert_eq!(st.put_away().iter().map(|t| (t.id.as_str(), t.windows.len())).collect::<Vec<_>>(), [("gone", 0)]);
        st.cfg.bar.hidden_apps.clear();
        let shown = |st: &State| st.tasks_on(1).iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(shown(&st), ["pin"]);
        st.settings_at = Some(Page::Look);
        assert_eq!(shown(&st), ["pin", SETTINGS]);
    }
    #[test]
    fn only_a_settings_window_stays_open_beside_other_programs() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        assert!(!st.settings_stay());
        st.settings_shown = true;
        assert!(st.settings_stay());
        // Filling the screen they would hide whatever was clicked.
        st.cfg.general.settings_big = true;
        assert!(!st.settings_stay());
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn our_midnight_plan_keeps_its_time() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        let d = Date::new(2026, 12, 24);
        st.own = vec![OwnEvent { title: "Pickup".into(), start: d.at(0), timed: true }, OwnEvent { title: "Birthday".into(), start: d.at(0), timed: false }];
        let v = st.agenda(d);
        let span = |t: &str| v.iter().find(|e| e.2 == t).map(|e| e.1 - e.0).unwrap();
        assert_eq!((span("Pickup"), span("Birthday")), (0, 86400));
    }
}
