//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AlertPlace, AppsOn, Config, Island, Nook, SettingsNav};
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
use smooth_platform::files::Only;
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
    /// Offline release history, independent of available updates.
    Changes,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The month and what is planned, from the date on the bar.
    Calendar,
    /// Notes and reminders.
    Planner,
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
    /// An icon of the tray, on its way to an island.
    Lifted(usize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    /// What can be set about one island, beside it.
    Tune(Island),
    Welcome(u8),
    /// A notification in a window of its own.
    Note,
    /// The list of them, from the bell beside the clock.
    Notes,
    /// That list on its way to its other place, and whether it is over it.
    Ferried(bool),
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
    /// Where the list of notifications is.
    Notes,
    /// What can be done with an island: which screens it is on, whether it hides.
    Isle(Island),
    /// Islands that were put together, as a whole: opened from the line between two of them.
    Together(Island),
    /// What the island of the text copied last shows.
    Clip,
    Power,
    /// What happens when this timer, alarm or reminder comes to its end.
    Finish(For),
    /// When a reminder comes, how often, and in which list it is.
    TodoWhen(usize),
    TodoEvery(usize),
    TodoList(usize),
    /// The folders of the notes, the folder of one note, and how its text can look.
    Folders,
    JotFolder(u64),
    JotLook,
    /// What was searched for lately.
    Searches,
    /// A list of reminders (`true`) or a folder of notes.
    Shelf(bool, String),
    /// Start's button: the power menu, with the settings and an administrator's command line on top.
    StartButton,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// The one line that stands over the menu a program has just opened for its icon: pins it or takes it off.
    Beside(String),
    /// A folder among the pins of Start.
    StartFolder(String),
    /// The groups of Start an app can go into.
    ToGroup(String),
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
    Logs,
    Terminals,
    Panel,
    Power,
    /// The screens an island is on.
    Screens(Island),
    /// What the island of the games wears.
    GameIcon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Start,
    Home,
    Keys,
    Data,
    About,
    // Each of these is inside one of those above.
    Islands,
    Games,
    Devices,
    Hotkeys,
    Layout,
    Feeds,
    Ai,
    Clean,
    Privacy,
}
impl Page {
    pub const ALL: [Page; 17] = [
        Page::General,
        Page::Look,
        Page::Bar,
        Page::Start,
        Page::Home,
        Page::Keys,
        Page::Data,
        Page::About,
        Page::Islands,
        Page::Games,
        Page::Devices,
        Page::Hotkeys,
        Page::Layout,
        Page::Feeds,
        Page::Ai,
        Page::Clean,
        Page::Privacy,
    ];
    /// The categories.
    pub const TOP: [Page; 7] = [Page::General, Page::Look, Page::Bar, Page::Start, Page::Home, Page::Keys, Page::Data];
    /// The same with what the program is.
    pub const TILES: [Page; 8] = [Page::General, Page::Look, Page::Bar, Page::Start, Page::Home, Page::Keys, Page::Data, Page::About];
    /// The page it is inside of.
    pub fn parent(self) -> Option<Page> {
        match self {
            Page::Islands | Page::Games | Page::Devices => Some(Page::Bar),
            Page::Hotkeys | Page::Layout => Some(Page::Keys),
            Page::Feeds | Page::Ai | Page::Clean | Page::Privacy => Some(Page::Data),
            _ => None,
        }
    }
    /// The category it belongs to.
    pub fn top(self) -> Page {
        self.parent().unwrap_or(self)
    }
    /// What it is called in the file of settings.
    pub fn name(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Notes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlannerTab {
    #[default]
    Notes,
    Reminders,
}
/// Which of the reminders are shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Todos {
    #[default]
    All,
    Today,
    Scheduled,
    Flagged,
    Done,
    List(String),
    /// In small letters.
    Tag(String),
}
/// A list or a folder being named: a new one, or one that `was` called otherwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Naming {
    /// Of reminders; or else a folder of notes.
    pub list: bool,
    pub was: Option<String>,
    /// Neither: what an island of a note is called.
    pub isle: Option<smooth_core::config::Island>,
}
/// When a reminder is to come instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Later {
    Minutes(i64),
    Evening,
    Tomorrow,
    NextWeek,
    Never,
}
/// What has an end to do something at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    Timer,
    Alarm,
    /// A reminder, by its place among the to-dos.
    Todo(usize),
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
    /// The page of a note.
    Jot,
    /// The search among the notes.
    Jots,
    /// A new reminder.
    Remind,
    /// The words of a reminder, its time, and a new step of it.
    TodoText,
    TodoWhen,
    Step,
    /// The name of a list or a folder.
    Shelf,
}
impl Field {
    /// Shown as dots, never copied out nor read aloud.
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::AirKey)
    }
}

fn shelf<'a>(own: &[String], used: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut v = own.to_vec();
    for x in used {
        if !x.is_empty() && !v.contains(x) {
            v.push(x.clone());
        }
    }
    v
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
    /// The look of the sign of Start: how clear it is, how strongly it glows, how large it is.
    Sign(u8),
    /// One part of liquid glass: refraction, depth, light angle, highlight, dispersion, frost.
    Liquid(u8),
    /// How round panels are, by hand.
    Radius,
    /// How much colour painted glass takes.
    Paint,
    /// How large the shaken pointer grows.
    Shake,
    /// The line of the next 24 hours the alarm is set on.
    Alarm,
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

/// Where Back leads in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Above {
    /// Out of what was found, to where the search began.
    Unfound,
    /// Out of a category, to the tiles.
    Tiles,
    /// Out of a page, to the one it is inside of.
    Page(Page),
}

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
    /// The list of notifications, held by its heading; from the keyboard it goes to its other place at once.
    MoveNotes,
    /// Pressed on the top of the panel of pinned games: a drag takes it to the other side of the window.
    MoveShelf,
    /// Pressed on the edge of that panel: a drag makes it wider.
    ResizeShelf,
    /// The width of the programs on the bar, dragged by the right end or the left one.
    ResizeApps(bool),
    /// The settings, at a row found by the search: its page, the group it is folded into and its name.
    SettingsRow(Page, Option<u8>, usize, String),
    /// Another section of the category that was opened from its tile.
    SettingsPart(usize),
    WelcomeResources,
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
    /// Go into a category of the settings, from its tile.
    Category(Page),
    /// Back from what was found or from a category of the settings to their tiles.
    SettingsUp,
    /// The settings as tiles instead of the list, or the other way round.
    TurnSettings,
    /// Empty the search among the programs and fold it back into its button.
    CloseFind,
    /// Take a screenshot.
    Snip,
    /// The same in so many seconds, for menus that would close at a click.
    SnipIn(u8),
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
    Reliability,
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    /// First among the pins in Start, or in its folder.
    StartFront(String),
    /// Show what is in a folder of Start, or the pins again.
    StartFolder(Option<String>),
    RenameFolder(String),
    /// Change the groups of Start, or be done with it; a new one, with an app in it; an app into one; its colour.
    StartEdit(bool),
    GroupAdd(Option<String>),
    GroupInto(String, String),
    GroupColor(String, u8),
    /// Its apps back among the other pins, where it was.
    Ungroup(String),
    OutOfFolder(String),
    Uninstall(String),
    HideApp(String),
    /// An island leaves the bar, and comes back where it was.
    Hide(Island),
    Unhide,
    ShowApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    /// A picture of one's own beside the name in Start.
    ChooseMe,
    /// One profile into a file, or all of them.
    ExportProfiles(Option<usize>),
    ImportProfiles,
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
    /// The stopwatch: start it or stop it for now, the end of a lap, put it away.
    Stopwatch,
    /// Shows the stopwatch at zero, ready to be started.
    StopwatchOpen,
    Lap,
    StopwatchEnd,
    /// Like the song, or no longer.
    Like(bool),
    /// Show the words of the song, or hide them.
    Lyrics,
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
    /// Narrow the search of Start to one kind.
    Only(Only),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    /// Everything about a reminder, and back to the list.
    TodoOpen(Option<usize>),
    TodosIn(Todos),
    TodoFlag(usize),
    TodoMove(usize, Later),
    TodoEvery(usize, smooth_core::store::Every),
    TodoList(usize, String),
    StepDone(usize, usize),
    StepDelete(usize, usize),
    /// Name a new list or folder, or rename one; and take one away, not what is in it.
    ShelfName(bool, Option<String>),
    ShelfDelete(bool, String),
    /// What is told about at the moment is done, or is to be told again later.
    ToldDone,
    Snooze,
    JotsIn(Option<String>),
    JotFolder(u64, String),
    JotPin(u64),
    JotLook(smooth_core::marks::Look),
    /// Search for this once more; forget all that was searched for.
    SearchAgain(String),
    SearchesClear,
    /// Make the chosen lines a list with this sign.
    JotList(char),
    /// Tick the box at this character.
    JotCheck(usize),
    JotPicture,
    JotPictureDelete(u64, String),
    Planner(PlannerTab),
    /// Open a note, begin one, throw one away, and bring that back.
    Jot(u64),
    JotNew,
    /// Give a note or a list an island on the bar, or take it away; open it from there; its colour and its name.
    NoteOnBar(smooth_core::store::Held),
    BarNoteOpen(Island),
    NoteColor(Island, u8),
    NoteName(Island),
    JotDelete(u64),
    JotBack,
    /// What is to happen in the end.
    Finish(For, smooth_core::store::Finish),
    /// The same, with a program picked among the files.
    FinishPick(For),
    /// Not to shut down after all.
    Stay,
    /// All windows down, and back.
    Desktop,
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
    /// Something a program put into its menu.
    Jump(os::jumps::Task),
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
    /// The line in the menu of program files in Explorer.
    FileMenu(bool),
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
    pub finish: smooth_core::store::Finish,
}
/// What is known of the words of a song.
#[derive(Clone, Debug, PartialEq)]
pub enum Words {
    Asked,
    Found(smooth_core::lyrics::Lyrics),
    /// Nobody has written them down, or there are none.
    None,
    /// There was no answer.
    Silent,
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
    /// Set at once to so many minutes after midnight.
    pub fn put(&mut self, minutes: i64) {
        self.at = Self::split(minutes.rem_euclid(DAY) * 60).map(|v| v as f32);
        self.to = self.at;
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

/// Minutes in a day, and between the places the line of the alarm stops at.
const DAY: i64 = 1440;
const STEP: i64 = 5;
/// The time at a part of the line of the next 24 hours, on the nearest five minutes of the clock that are not over yet.
/// `now` in seconds, the time in minutes after midnight.
pub fn time_at(now: i64, part: f32) -> i64 {
    let now = now.div_euclid(60);
    let to = now + (part.clamp(0.0, 1.0) * DAY as f32).round() as i64;
    let first = now.div_euclid(STEP) + 1;
    let last = (now + DAY).div_euclid(STEP);
    ((to + STEP / 2).div_euclid(STEP).clamp(first, last) * STEP).rem_euclid(DAY)
}
/// In how many minutes the clock shows that time: more than none, a day at most.
pub fn wait(now: i64, minutes: i64) -> i64 {
    let now = now - now.rem_euclid(60);
    (Alarm::next(now, minutes).at - now) / 60
}
/// So many places of five minutes further along the line; from between two of them to the next one that way.
pub fn stepped(minutes: i64, by: i64) -> i64 {
    let at = if by > 0 { minutes.div_euclid(STEP) } else { (minutes + STEP - 1).div_euclid(STEP) };
    ((at + by) * STEP).rem_euclid(DAY)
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
    /// These, by their place among all.
    Reminders(Vec<usize>),
    /// It calls off the shutdown.
    Stay,
    /// An island was hidden: to where it can be shown again.
    Hidden,
    /// It brought a login code, which a click copies.
    Code,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
    /// The version before this one.
    pub before: Option<Version>,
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
    /// What is new in the version to come, or in this one if there is none.
    pub fn notes(&self) -> std::borrow::Cow<'_, [smooth_core::release::Note]> {
        match self.newer() {
            Some(r) => (&r.notes).into(),
            None => smooth_core::release::news(smooth_core::i18n::code(), self.before, Version::own()).into(),
        }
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
    /// What is typed with from now on.
    Layout,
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
    /// The group it is taken from; `order` is that of the group then, and this the pins with it among them, while it is
    /// over those.
    pub home: Option<String>,
    pub loose: Option<Vec<String>>,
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
    /// The picture of the Windows account, a file; empty without one.
    pub account: String,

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
    /// The glass Start button, drawn ahead of time.
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    /// The icons programs wear in place of their own.
    pub worn: HashMap<String, Rc<Bitmap>>,
    /// What Windows keeps for the menu of a program, as it was when that was open last.
    pub jumps: HashMap<String, os::jumps::Jumps>,
    /// The menu whose list is open beside another one.
    pub beside: bool,
    /// The island the dragged one goes into when it is let go now.
    pub join_into: Option<Island>,
    /// One that is being moved within the island it is in.
    pub part: Option<Island>,
    /// The button is down on islands that were put together: their handle shows where to take hold of all of them.
    pub gripped: Option<Island>,
    /// The pointer is over islands that were put together: only then their handle is there.
    pub near: Option<Island>,
    /// In front of what is there, not after it.
    pub join_first: bool,
    /// From where to where the islands at the edge of the bar reach, on each screen.
    pub taken: RefCell<HashMap<isize, (f32, f32)>>,
    /// How large the icons of the row are on each screen, a part of their usual size.
    pub tight: RefCell<HashMap<isize, f32>>,
    /// The room that is left beside the row on each screen, for a divider.
    pub spare: RefCell<HashMap<isize, f32>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    /// The notifications that came since the main panel was last open.
    pub missed: Vec<u32>,
    /// The home panel opened with a column for the notifications. It keeps its width until it is opened again.
    pub notes_wide: bool,
    /// Their list hangs on the pointer.
    pub notes_held: bool,
    pub players: Vec<os::media::Player>,
    /// The words of the song, and of which.
    pub words: Option<((String, String), Words)>,
    /// Whether the song is liked, as far as its player shows it.
    pub liked: Option<bool>,
    pub stopwatch: Option<smooth_core::store::Stopwatch>,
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
    /// The groups of Start are being changed, and the one that gets a name.
    pub start_edit: bool,
    pub start_naming: Option<String>,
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
    /// So long the pill names the keyboard layout that was switched to.
    pub layout_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub air: Option<smooth_core::feeds::Air>,
    pub air_more: Option<smooth_core::feeds::AirMore>,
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
    /// The stopwatch is out at zero, not started yet.
    pub watch: bool,
    /// What happens when the timer or the alarm that is being set comes to its end.
    pub finish: smooth_core::store::Finish,
    /// The computer shuts down or restarts then, unless somebody says no.
    pub leaving: Option<(Session, Instant)>,
    /// The island hidden last, its place in the order, and until when that is told.
    pub hidden: Option<(Island, usize, Instant)>,
    pub planner: PlannerTab,
    pub jots: Vec<smooth_core::store::Jot>,
    /// The open note; `None` for a page nothing was written on yet.
    pub jot: Option<u64>,
    /// The note deleted last.
    pub jot_gone: Option<smooth_core::store::Jot>,
    /// The picture taken off a note last.
    pub picture_gone: Option<(u64, String)>,
    /// The folder of notes that is shown; `None` for all.
    pub jots_in: Option<String>,
    pub todos_in: Todos,
    /// The reminder that is open.
    pub todo: Option<usize>,
    pub shelves: smooth_core::store::Shelves,
    /// What was searched for in Start, the latest first.
    pub searches: Vec<String>,
    /// The picture beside the row of the settings under the pointer.
    pub hint: Option<std::rc::Rc<crate::views::scene::Hint>>,
    /// What was tried of moving an island, opening its menu and tearing off a window, for the first steps.
    pub tried: [bool; 3],
    /// There, too, the place of the notifications was what was changed last.
    pub tried_notes: bool,
    pub hidden_resources: Vec<(usize, Island)>,
    pub naming: Option<Naming>,
    /// How far down the column of lists is scrolled.
    pub side_down: f32,
    /// How far down its page is scrolled.
    pub jot_down: f32,
    /// The alarm rings until then, unless it is told to stop.
    pub ringing: Option<Instant>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the search is narrowed to.
    pub only: Only,
    /// Files are still being looked for.
    pub finding: bool,
    /// The list of results is at least this tall, so that the kinds stay under the pointer that goes through them.
    pub results_h: f32,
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
    /// The section that is open in a category of the tiles.
    pub settings_part: usize,
    /// The sections of the open page are hidden in the list on the left.
    pub settings_folded: bool,
    /// The settings show the tiles of their categories, not one of them; ask `settings_home`.
    pub settings_top: bool,
    /// The next opening of the settings goes to its page itself, though a link to the first page means the tiles.
    pub settings_into: bool,
    /// The page of the settings that was open last, for the list when it takes the place of the tiles.
    pub settings_last: Option<Page>,
    /// How far down the tiles were when one of them was opened.
    pub settings_tiles_down: f32,
    /// How far down a page was when one inside it was opened.
    pub settings_over: f32,
    /// The group of islands that is unfolded in the settings.
    pub settings_group: Option<u8>,
    /// The row the search in the settings led to, lit until something else is opened.
    pub settings_found: Option<String>,
    /// The panel pulled away from the bar is being moved or stretched right now.
    pub loose_held: Option<u8>,
    /// Where the settings are while they are being dragged, in units of the interface of their screen.
    pub settings_moving: Option<(f32, f32)>,
    /// The screen an island is being carried over.
    pub carried: Option<isize>,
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
            account: String::new(),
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
            icons: Default::default(),
            worn: Default::default(),
            taken: Default::default(),
            tight: Default::default(),
            spare: Default::default(),
            jumps: Default::default(),
            beside: false,
            join_into: None,
            part: None,
            gripped: None,
            near: None,
            join_first: false,
            wanted: Default::default(),
            track: None,
            missed: vec![],
            notes_wide: false,
            notes_held: false,
            players: vec![],
            words: None,
            liked: None,
            stopwatch: None,
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            dial: None,
            watch: false,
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
            start_edit: false,
            start_naming: None,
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
            layout_until: None,
            tray: vec![],
            weather: None,
            air: None,
            air_more: None,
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
            finish: Default::default(),
            leaving: None,
            hidden: None,
            planner: PlannerTab::Notes,
            jots: vec![],
            jot: None,
            jot_gone: None,
            picture_gone: None,
            jots_in: None,
            todos_in: Default::default(),
            todo: None,
            shelves: Default::default(),
            searches: vec![],
            hint: None,
            tried: [false; 3],
            tried_notes: false,
            hidden_resources: vec![],
            naming: None,
            side_down: 0.0,
            jot_down: 0.0,
            tab: Tab::Stash,
            day: Date::of(now),
            drafts: Default::default(),
            field: None,
            results: vec![],
            only: Only::All,
            finding: false,
            results_h: 0.0,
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
            settings_part: 0,
            settings_folded: false,
            settings_top: false,
            settings_into: false,
            settings_last: None,
            settings_tiles_down: 0.0,
            settings_over: 0.0,
            settings_group: None,
            settings_found: None,
            loose_held: None,
            settings_moving: None,
            carried: None,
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
    /// The categories of the settings are tiles, and each is shown by itself.
    pub fn settings_tiled(&self) -> bool {
        self.cfg.general.settings_nav == SettingsNav::Tiles
    }
    /// The settings show the tiles themselves.
    pub fn settings_home(&self) -> bool {
        self.settings_tiled() && self.settings_top
    }
    /// The settings go to a page. With tiles a link to the first page means the settings as a whole, so it leads to the
    /// tiles, unless `settings_into` says otherwise. `settings_down` has to be how far down they are now.
    pub fn settings_to(&mut self, p: Page) {
        let into = std::mem::take(&mut self.settings_into);
        // As it was, even if the list has taken the place of the tiles since.
        let (was, top) = (self.settings_top, self.settings_tiled() && p == Page::General && !into);
        if self.settings_at.is_some() && was && !top {
            self.settings_tiles_down = self.settings_down;
        }
        let from = self.settings_at.replace(p);
        if from != Some(p) || was != top {
            let out = from.and_then(Page::parent) == Some(p);
            if p.parent().is_some() && from == p.parent() {
                self.settings_over = self.settings_down;
            }
            self.settings_down = match () {
                _ if top => self.settings_tiles_down,
                _ if out => std::mem::take(&mut self.settings_over),
                _ => 0.0,
            };
            self.settings_part = 0;
            self.settings_folded = false;
        }
        self.settings_top = top;
        if !top {
            self.settings_last = Some(p);
        }
        (self.settings_scroll, self.settings_section) = (self.settings_down, None);
    }
    /// The other way around the settings, and the page to open for it: from the tiles themselves the one that was open
    /// last. A page that is open stays as it is.
    pub fn settings_turned(&mut self) -> (SettingsNav, Option<Page>) {
        let to = if self.settings_tiled() { SettingsNav::List } else { SettingsNav::Tiles };
        if self.settings_home() {
            return (to, Some(self.settings_last.unwrap_or(Page::General)));
        }
        self.settings_top = false;
        (to, None)
    }
    /// What Back does in the settings: `None` where there is nothing above.
    pub fn settings_above(&self) -> Option<Above> {
        let inside = self.settings_at.and_then(Page::parent).filter(|_| !self.settings_top);
        match () {
            _ if !self.settings_tiled() => inside.map(Above::Page),
            _ if !self.draft(Field::Settings).trim().is_empty() => Some(Above::Unfound),
            _ if self.settings_top => None,
            _ if inside.is_some() => inside.map(Above::Page),
            _ => Some(Above::Tiles),
        }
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
    /// The apps on the bar with their programs and windows, to see what icons they wear.
    pub fn wearers(&self) -> Vec<os::worn::Wearer> {
        let one = |t: &smooth_core::tasks::Task| {
            let open = self.wins.iter().find(|w| t.windows.contains(&w.hwnd)).map(|w| w.exe.clone());
            let exe = open.or_else(|| self.app(&t.id).map(|a| a.target.clone())).unwrap_or_else(|| t.id.clone());
            os::worn::Wearer { id: t.id.clone(), exe, windows: t.windows.clone() }
        };
        self.tasks.iter().map(one).collect()
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        if let Some(i) = self.worn.get(key) {
            return Some(i.clone());
        }
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The picture of whoever uses this computer; without one their letter is shown.
    pub fn me(&self) -> Option<Rc<Bitmap>> {
        let own = &self.cfg.general.picture;
        (!own.is_empty() || !self.account.is_empty()).then(|| self.icon(&crate::icons::me_key(own, &self.account))).flatten()
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    /// What happens at the end of that timer, alarm or reminder.
    pub fn finish(&self, of: For) -> &smooth_core::store::Finish {
        match of {
            For::Timer => self.timer.as_ref().map(|t| &t.finish),
            For::Alarm => self.alarm.as_ref().map(|a| &a.finish),
            For::Todo(i) => self.todos.get(i).map(|t| &t.finish),
        }
        .unwrap_or(&self.finish)
    }
    /// The note or the list on one of the islands for them, if it is still there.
    pub fn bar_note(&self, i: Island) -> Option<&smooth_core::store::BarNote> {
        let slot = i.note()?;
        self.shelves.on_bar.iter().find(|n| n.slot == slot && self.has_held(&n.of))
    }
    pub fn has_held(&self, h: &smooth_core::store::Held) -> bool {
        use smooth_core::store::Held;
        match h {
            Held::Note(id) => self.jots.iter().any(|j| j.id == *id),
            Held::List(l) => self.shelves.lists.contains(l) || self.todos.iter().any(|t| t.list == *l),
        }
    }
    /// The island a note or a list has on the bar now.
    pub fn held_on(&self, h: &smooth_core::store::Held) -> Option<Island> {
        let n = self.shelves.on_bar.iter().find(|n| n.of == *h)?;
        Island::NOTES.get(n.slot).copied().filter(|i| self.cfg.bar.order.contains(i))
    }
    /// Where a hidden island is brought back from, by the names these places have.
    pub fn way_back(&self, i: Island) -> String {
        if i != Island::Pill {
            return tr("To bring it back: the “Islands” menu").into();
        }
        let way = format!("{} → {}, {} → {}", tr("Settings"), tr("Bar"), tr("Islands"), tr("At hand"));
        tr("You can always bring it back: {}").replace("{}", &way)
    }
    /// What an island is called, those of notes by what is on them.
    pub fn isle_name(&self, i: Island) -> String {
        use smooth_core::store::Held;
        match self.bar_note(i) {
            Some(n) if !n.name.is_empty() => n.name.clone(),
            Some(n) => match &n.of {
                Held::List(l) => l.clone(),
                Held::Note(_) => format!("{} {}", tr("Note"), n.slot + 1),
            },
            None => crate::views::settings::island_name(i).into(),
        }
    }
    /// The lists of reminders, also those only a reminder knows of.
    pub fn lists(&self) -> Vec<String> {
        shelf(&self.shelves.lists, self.todos.iter().map(|t| &t.list))
    }
    pub fn folders(&self) -> Vec<String> {
        shelf(&self.shelves.folders, self.jots.iter().map(|j| &j.folder))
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
        let mut v = self.cfg.bar.order_on(self.screen_key(monitor), &all, whole);
        // What was put into another island is drawn with it.
        v.retain(|i| self.cfg.bar.host(*i).is_none());
        // With the pill hidden, what counts down has an island of its own while it runs.
        if whole && !self.cfg.bar.order.contains(&Island::Pill) {
            v.extend(self.counts());
        }
        v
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
            match v.iter_mut().find(|t| t.id == SETTINGS) {
                // Unless they have a place among the pins.
                Some(t) => t.windows = vec![-1],
                None => v.push(Task { id: SETTINGS.into(), windows: vec![-1], pinned: false }),
            }
        }
        v
    }
    /// The pinned icons of the tray that are there: which pin, and which icon.
    pub fn tray_pinned(&self) -> Vec<(&str, usize)> {
        let there: Vec<(usize, &str)> = self.tray.iter().enumerate().filter(|(_, t)| t.available()).map(|(i, t)| (i, t.pin_key.as_str())).collect();
        let keys: Vec<&str> = there.iter().map(|t| t.1).collect();
        self.cfg.bar.tray_pinned(&keys).into_iter().map(|(p, l)| (self.cfg.bar.tray_pins[p].as_str(), there[l].0)).collect()
    }
    /// Those on one of the islands for them.
    pub fn tray_on(&self, group: Island) -> Vec<usize> {
        self.tray_pinned().into_iter().filter(|p| self.cfg.bar.tray_group(p.0) == group).map(|p| p.1).collect()
    }
    /// The pin of an icon of the tray, which may still have its number of an earlier day.
    pub fn tray_pin(&self, key: &str) -> Option<String> {
        self.tray_pinned().into_iter().find(|(_, i)| self.tray[*i].pin_key == key).map(|p| p.0.to_string())
    }
    /// The apps the user moved behind the three dots, open or not: nothing put away is ever lost.
    pub fn put_away(&self) -> Vec<Task> {
        let pins = self.pins();
        let task = |id: &String| Task { id: id.clone(), windows: self.wins.iter().filter(|w| self.owner.get(&w.hwnd) == Some(id)).map(|w| w.hwnd).collect(), pinned: pins.contains(id) };
        self.cfg.bar.hidden_apps.iter().map(task).collect()
    }
    /// Distinct processes behind the app across screens, shared by the caption and the action.
    pub fn task_processes(&self, id: &str) -> Vec<u32> {
        let mut pids: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.pid).collect();
        pids.sort_unstable();
        pids.dedup();
        pids
    }
    /// The windows on this screen, or all of them if there are none here.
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
            // The two share an island.
            Island::Timer => self.timer.is_some() || self.stopwatch.is_some(),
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
        // Nor does it fit in a pill that shares its island or its plate: it could only push the others aside.
        let shares = || self.cfg.bar.members(Island::Pill).len() > 1 || crate::layout::on_plate(self, Island::Pill);
        self.cfg.alerts.place != AlertPlace::Island || !self.cfg.bar.order.contains(&Island::Pill) || shares()
    }
    /// The bell of what was missed is beside the clock: as the user wants it, or because the pill is hidden.
    pub fn bell_aside(&self) -> bool {
        self.cfg.bar.bell_aside || !self.cfg.bar.order.contains(&Island::Pill) || self.notes_aside()
    }
    /// The list of notifications can be by the clock. Without the pill the bell is the only way to the home panel, so
    /// it stays that.
    pub fn notes_movable(&self) -> bool {
        [Island::Pill, Island::Clock].iter().all(|i| self.cfg.bar.order.contains(i))
    }
    /// And there it is.
    pub fn notes_aside(&self) -> bool {
        self.cfg.home.notes_aside && self.notes_movable()
    }
    /// What shows that list.
    pub fn notes_in(&self) -> What {
        if self.notes_aside() {
            What::Notes
        } else {
            What::Home
        }
    }
    /// The one in that window now, on this screen.
    pub fn note_apart(&self, monitor: isize) -> Option<&Toast> {
        self.toast.as_ref().filter(|t| self.apart() && self.note_on == monitor && t.until > Instant::now())
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().filter(|_| !self.apart()).map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.leaving.is_some() && toast.is_some() {
            // Nothing hides the way to stop it.
            Pill::Toast
        } else if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.layout.is_some() && self.layout_until.is_some_and(|t| t > now) {
            Pill::Layout
        } else if !self.apart() && self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else {
            self.pill_below()
        }
    }
    /// What stays in the pill when nothing in it is only for a moment.
    pub fn pill_below(&self) -> Pill {
        if self.track.as_ref().is_some_and(|t| t.playing) {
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
    /// The windows of a player whose heart can be pressed.
    pub fn heart(&self) -> Option<(os::heart::Service, Vec<isize>)> {
        let from = self.track.as_ref().map(|t| t.app.as_str()).filter(|a| !a.is_empty())?;
        let own = |w: &&os::wins::Win| w.aumid.eq_ignore_ascii_case(from) || smooth_core::tasks::plays(from, &w.exe);
        let all: Vec<_> = self.wins.iter().filter(own).collect();
        Some((all.iter().find_map(|w| os::heart::Service::of(&w.exe))?, all.iter().map(|w| w.hwnd).collect()))
    }
    /// The sound of the program whose song is shown, if Windows tells of one.
    pub fn player_sound(&self) -> Option<&os::audio::Session> {
        let from = self.track.as_ref().map(|t| t.app.as_str()).filter(|a| !a.is_empty())?;
        let all = &self.sound.sessions;
        all.iter().find(|s| smooth_core::tasks::plays(from, &s.exe)).or_else(|| {
            // Some go by a name that only their windows have.
            let exe = &self.wins.iter().find(|w| w.aumid.eq_ignore_ascii_case(from) && !w.exe.is_empty())?.exe;
            all.iter().find(|s| s.exe.eq_ignore_ascii_case(exe))
        })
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
        a.put(24 * 60 + 5);
        assert_eq!((a.secs(), a.at == a.to), (300, true));
    }

    #[test]
    fn an_alarm_is_set_on_the_line_of_a_day() {
        let day = Date::new(2026, 5, 14).at(0);
        let now = day + (16 * 60 + 29) * 60 + 40;
        // From the next five minutes to a day ahead, always on the five.
        assert_eq!((time_at(now, 0.0), time_at(now, -1.0)), (16 * 60 + 30, 16 * 60 + 30));
        assert_eq!((time_at(now, 1.0), time_at(now, 2.0)), (16 * 60 + 25, 16 * 60 + 25));
        assert_eq!(time_at(now, 0.5), 4 * 60 + 30);
        for i in 0..=1000 {
            let part = i as f32 / 1000.0;
            let m = time_at(now, part);
            assert!(m % 5 == 0 && (0..1440).contains(&m));
            // What is set stays where the pointer let it go.
            assert!((wait(now, m) as f32 / 1440.0 - part).abs() <= 5.0 / 1440.0, "{part}");
        }
        // On the five itself: now is over already, the end of the line is the same time tomorrow.
        let five = day + 7 * 3600;
        assert_eq!((time_at(five, 0.0), time_at(five, 1.0)), (7 * 60 + 5, 7 * 60));
        assert_eq!((wait(five, 7 * 60), wait(five + 30, 7 * 60), wait(five, 7 * 60 + 1)), (1440, 1440, 1));
        // The alarm itself rings when the line says.
        let m = time_at(now, 0.7);
        assert_eq!((Alarm::next(now, m).at - now + 40) / 60, wait(now, m));
        // By the wheel and the keys, over midnight too.
        assert_eq!((stepped(452, 1), stepped(452, -1), stepped(450, 1), stepped(450, -1)), (455, 450, 455, 445));
        assert_eq!((stepped(1435, 1), stepped(0, -1), stepped(1438, 1)), (0, 1435, 0));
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
        st.alarm = Some(Alarm { at: 100, ..Default::default() });
        assert_eq!((st.pill(), st.counts()), (Pill::Timer, vec![Island::Alarm]));
        st.timer = Some(Timer { total: 60, ends: Instant::now() + Duration::from_secs(60), paused: None, focus: false, finish: Default::default() });
        assert_eq!(st.counts(), [Island::Timer, Island::Alarm]);
        st.cfg.bar.pull_out(Island::Alarm);
        assert_eq!(st.counts(), [Island::Timer]);
        st.cfg.bar.pull_out(Island::Timer);
        assert_eq!((st.pill(), st.counts()), (Pill::Idle, vec![]));
        let at = |i| st.cfg.bar.order.iter().position(|o| *o == i).unwrap();
        assert_eq!((at(Island::Timer), at(Island::Alarm)), (at(Island::Pill) + 1, at(Island::Pill) + 2));
    }
    #[test]
    fn the_pill_names_a_new_layout_for_a_moment() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        let soon = Instant::now() + Duration::from_secs(60);
        st.layout_until = Some(soon);
        assert_eq!(st.pill(), Pill::Idle, "there is nothing to name");
        st.layout = Some(os::keyboard::Layout { name: "English".into(), ..Default::default() });
        assert_eq!(st.pill(), Pill::Layout);
        st.volume_until = Some(soon);
        assert_eq!(st.pill(), Pill::Volume);
        st.volume_until = None;
        st.layout_until = Some(Instant::now());
        assert_eq!(st.pill(), Pill::Idle, "its time is over");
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
        // Pinned, they have a place of their own, and their mark only while they are open.
        st.tasks.insert(0, Task { id: SETTINGS.into(), windows: vec![], pinned: true });
        assert_eq!(shown(&st), [SETTINGS, "pin"]);
        assert_eq!(st.tasks_on(1)[0].windows.len(), 1);
        st.settings_at = None;
        assert!(st.tasks_on(1)[0].windows.is_empty());
    }
    fn tiled() -> State {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None });
        st.cfg.general.settings_nav = SettingsNav::Tiles;
        st
    }
    #[test]
    fn a_tile_leads_into_its_category_and_back() {
        let mut st = tiled();
        st.settings_to(Page::General);
        assert!(st.settings_home() && st.settings_above().is_none());
        // Into a category: from its top. Back: to where the tiles were.
        st.settings_down = 80.0;
        st.settings_to(Page::Look);
        assert_eq!((st.settings_home(), st.settings_down, st.settings_above()), (false, 0.0, Some(Above::Tiles)));
        st.settings_down = 500.0;
        st.settings_to(Page::General);
        assert_eq!((st.settings_home(), st.settings_down, st.settings_scroll), (true, 80.0, 80.0));
        // The first category has a tile too, and only that goes into it.
        (st.settings_into, st.settings_down) = (true, 0.0);
        st.settings_to(Page::General);
        assert!(!st.settings_home() && !st.settings_into);
        assert_eq!(st.settings_above(), Some(Above::Tiles));
    }
    #[test]
    fn a_note_on_the_bar_is_there_while_the_note_is() {
        use smooth_core::store::{BarNote, Held, Jot};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None };
        let mut st = State::new(Default::default(), look);
        st.jots = vec![Jot { id: 7, text: "Milk".into(), ..Default::default() }];
        st.shelves.lists = vec!["Home".into()];
        let on = |slot, of| BarNote { slot, of, name: String::new(), color: 0 };
        st.shelves.on_bar = vec![on(0, Held::Note(7)), on(1, Held::List("Home".into()))];
        assert_eq!((st.isle_name(Island::Note1), st.isle_name(Island::Note2)), ("Note 1".into(), "Home".into()));
        assert_eq!(st.held_on(&Held::Note(7)), None, "not before it is among the islands");
        st.cfg.bar.order.push(Island::Note1);
        assert_eq!(st.held_on(&Held::Note(7)), Some(Island::Note1));
        st.shelves.on_bar[0].name = "Shopping".into();
        assert_eq!(st.isle_name(Island::Note1), "Shopping");
        st.jots.clear();
        assert!(st.bar_note(Island::Note1).is_none() && st.bar_note(Island::Note2).is_some() && st.bar_note(Island::Note3).is_none());
        // What is written down reads the same.
        let text = serde_json::to_string(&st.shelves).unwrap();
        assert_eq!(serde_json::from_str::<smooth_core::store::Shelves>(&text).unwrap(), st.shelves);
    }
    #[test]
    fn links_and_the_icon_of_the_settings_lead_where_they_should() {
        let mut st = tiled();
        // A link to a page skips the tiles.
        st.settings_to(Page::Games);
        assert!(!st.settings_home());
        // Put away and brought back, a page is where it was.
        st.settings_down = 300.0;
        st.settings_into = !st.settings_home();
        st.settings_to(Page::Games);
        assert_eq!((st.settings_home(), st.settings_down), (false, 300.0));
        // The search comes first on the way back.
        st.drafts.insert(Field::Settings, TextBox::new("shadow"));
        assert_eq!(st.settings_above(), Some(Above::Unfound));
    }
    #[test]
    fn a_page_inside_another_leads_back_to_where_that_was() {
        for nav in [SettingsNav::List, SettingsNav::Tiles] {
            let mut st = tiled();
            st.cfg.general.settings_nav = nav;
            st.settings_to(Page::Bar);
            st.settings_down = 120.0;
            st.settings_to(Page::Games);
            assert_eq!((st.settings_down, st.settings_above()), (0.0, Some(Above::Page(Page::Bar))));
            st.settings_to(Page::Bar);
            assert_eq!(st.settings_down, 120.0);
        }
    }
    #[test]
    fn turning_tiles_into_a_list_and_back_keeps_the_page() {
        let mut st = tiled();
        let turn = |st: &mut State| {
            let (to, page) = st.settings_turned();
            st.cfg.general.settings_nav = to;
            if let Some(p) = page {
                st.settings_into = true;
                st.settings_to(p);
            }
            page
        };
        // From a category to the list and back: the same page, as far down as it was.
        st.settings_to(Page::Look);
        st.settings_down = 240.0;
        for tiles in [false, true] {
            assert_eq!(turn(&mut st), None);
            assert_eq!((st.settings_tiled(), st.settings_home(), st.settings_at, st.settings_down), (tiles, false, Some(Page::Look), 240.0));
        }
        // From the tiles: the page open last, from its top.
        st.settings_to(Page::General);
        assert!(st.settings_home());
        st.settings_down = 60.0;
        assert_eq!(turn(&mut st), Some(Page::Look));
        assert_eq!((st.settings_tiled(), st.settings_at, st.settings_down), (false, Some(Page::Look), 0.0));
        // Nothing was open yet: the first page, not as far down as the tiles were.
        let mut st = tiled();
        st.settings_to(Page::General);
        st.settings_down = 60.0;
        assert_eq!(turn(&mut st), Some(Page::General));
        assert_eq!((st.settings_top, st.settings_down), (false, 0.0));
        turn(&mut st);
        assert_eq!((st.settings_home(), st.settings_above()), (false, Some(Above::Tiles)));
    }
    #[test]
    fn a_list_of_settings_has_no_levels() {
        let mut st = tiled();
        st.settings_to(Page::General);
        // Another way around was chosen meanwhile.
        st.cfg.general.settings_nav = SettingsNav::List;
        assert!(!st.settings_home() && st.settings_above().is_none());
        st.settings_to(Page::General);
        assert!(!st.settings_top);
        (st.settings_down, st.settings_folded) = (90.0, true);
        st.settings_to(Page::General);
        assert_eq!((st.settings_down, st.settings_folded), (90.0, true), "the same page stays where it was");
        st.settings_to(Page::Bar);
        assert_eq!((st.settings_down, st.settings_folded), (0.0, false));
        assert!(st.settings_above().is_none());
        // Chosen inside a page, the tiles leave it open.
        st.cfg.general.settings_nav = SettingsNav::Tiles;
        assert_eq!(st.settings_above(), Some(Above::Tiles));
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
