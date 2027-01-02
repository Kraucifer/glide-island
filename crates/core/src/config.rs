//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use crate::sign::SignLook;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// A side of the screen an island can be kept at.
    Rim { Bottom, Top, Left, Right }
);
impl Rim {
    /// Islands there stand upright.
    pub fn side(self) -> bool {
        matches!(self, Rim::Left | Rim::Right)
    }
}
impl From<Edge> for Rim {
    fn from(e: Edge) -> Rim {
        match e {
            Edge::Bottom => Rim::Bottom,
            Edge::Top => Rim::Top,
        }
    }
}
/// An island taken off the bar, to a place of its own at an edge of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dock {
    pub island: Island,
    pub rim: Rim,
    /// How far along that edge, 0 to 1.
    pub at: f32,
    /// It was put right beside what comes before it, or after it, and stays there when either gets longer or shorter.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub to_prev: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub to_next: bool,
}
choice!(
    /// A third of an edge: its middle, or the corner it begins or ends with, from the left or from the top.
    Stretch { Middle, Start, End }
);
/// A part of an edge whose islands come and go together. The row of the bar is the middle of its own edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nook {
    pub rim: Rim,
    pub part: Stretch,
}
/// Islands of a part of an edge that are put away until the pointer touches it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tuck {
    /// The path of the screen's device; empty for every screen.
    #[serde(default)]
    pub screen: String,
    pub rim: Rim,
    #[serde(default)]
    pub part: Stretch,
}
impl Tuck {
    pub fn nook(&self) -> Nook {
        Nook { rim: self.rim, part: self.part }
    }
}
/// The only screen an island is on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lives {
    pub island: Island,
    pub screen: String,
}
choice!(
    /// How long the pill may get. It is as long as the name of the song that played last, up to this much of it.
    PillSize { Short, Medium, Long }
);
impl PillSize {
    /// The most room the name gets, in points: about 12, 21 and 33 letters. The pill around it is 88 longer, so the
    /// longest takes a sixth of a screen 1920 wide.
    pub fn text(self) -> f32 {
        match self {
            PillSize::Short => 80.0,
            PillSize::Medium => 140.0,
            PillSize::Long => 220.0,
        }
    }
}
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
/// Where a notification is told. Above the island nothing on the bar has to move for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlertPlace {
    Island,
    Corner,
    /// Above the clock, where the list of them is.
    Clock,
    #[default]
    #[serde(other)]
    Above,
}
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Auto, En, Cs, De, Es, Fr, It, Hu, Pl, Pt, Tr, Uz, Vi, Ru, Uk, Ja, Ko, ZhCn, ZhTw });
impl Lang {
    /// Its number in `i18n`; `system` is the one of Windows.
    pub fn id(self, system: u8) -> u8 {
        let code = match self {
            Lang::Auto => return system,
            Lang::En => "en",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::It => "it",
            Lang::Pl => "pl",
            Lang::Pt => "pt",
            Lang::Tr => "tr",
            Lang::Uk => "uk",
            Lang::Ru => "ru",
            Lang::Uz => "uz",
            Lang::Cs => "cs",
            Lang::Hu => "hu",
            Lang::Vi => "vi",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::ZhCn => "zh-cn",
            Lang::ZhTw => "zh-tw",
        };
        crate::i18n::find(code).unwrap_or(crate::i18n::EN)
    }
}
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave, Yandex });
choice!(Maps { Yandex, Google });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
            Engine::Yandex => "https://yandex.ru/search/?text=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
            Engine::Yandex => "Yandex",
        }
    }
}
impl Maps {
    pub fn name(self) -> &'static str {
        match self {
            Maps::Yandex => "Yandex Maps",
            Maps::Google => "Google Maps",
        }
    }
    /// The page with what is looked for, or around the town. About a kilometre is as exact as a town needs to be.
    pub fn url(self, find: &str, at: Option<(f64, f64)>) -> String {
        let find = crate::search::encode(find.trim());
        match (self, at) {
            (Maps::Yandex, at) => {
                let at = at.map_or(String::new(), |(lat, lon)| format!("ll={lon:.2}%2C{lat:.2}&z=11&"));
                let text = if find.is_empty() { String::new() } else { format!("text={find}") };
                format!("https://yandex.ru/maps/?{at}{text}").trim_end_matches(['?', '&']).to_string()
            }
            (Maps::Google, at) => {
                let at = at.map_or(String::new(), |(lat, lon)| format!("@{lat:.2},{lon:.2},11z"));
                let find = if find.is_empty() { String::new() } else { format!("search/{find}/") };
                format!("https://www.google.com/maps/{find}{at}")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    /// The network and the sound, with what else the computer has to say of itself.
    Status,
    /// The date and the time, beside the network or in one island with it.
    Clock,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    /// How full the batteries of wireless things are.
    Charge,
    /// The weather where the user is, apart from the clock and the switches.
    Weather,
    /// The keyboard layout (РУС / ENG), apart from the clock; shown only when there is another one to switch to.
    Layout,
    /// Processor, memory, disks and network on one island, which opens a small task manager.
    System,
    /// A small icon that opens the cleaning.
    Clean,
    /// The icon of Steam, which opens the games installed through it.
    Games,
    /// The pinned games as covers, whichever launcher they are from, and all the others a click further.
    Shelf,
    /// A button that starts the calculator of Windows.
    Calculator,
    /// A button that takes a picture of the screen, as Win+Shift+S does.
    Snip,
    /// A button that opens the maps.
    Maps,
    /// The text copied last, which opens everything that was copied.
    Clip,
    /// The quality of the air, apart from the weather.
    Air,
    /// What counts down, pulled out of the pill; there only while it runs. See `COUNTS`.
    Timer,
    Alarm,
    /// Notes and lists the user put on the bar, each on an island of its own. Which it is says `store::BarNote`.
    Note1,
    Note2,
    Note3,
    Note4,
    Note5,
    Note6,
    Note7,
    Note8,
    /// Icons of the tray that were put somewhere by themselves, apart from the rest of them on `Tray`.
    Icons1,
    Icons2,
    Icons3,
    Icons4,
    Icons5,
    Icons6,
    Icons7,
    Icons8,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Clock,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::Charge,
        Island::Weather,
        Island::Layout,
        Island::System,
        Island::Clean,
        Island::Games,
        Island::Shelf,
        Island::Calculator,
        Island::Snip,
        Island::Maps,
        Island::Clip,
        Island::Air,
        Island::Timer,
        Island::Alarm,
        Island::Note1,
        Island::Note2,
        Island::Note3,
        Island::Note4,
        Island::Note5,
        Island::Note6,
        Island::Note7,
        Island::Note8,
        Island::Icons1,
        Island::Icons2,
        Island::Icons3,
        Island::Icons4,
        Island::Icons5,
        Island::Icons6,
        Island::Icons7,
        Island::Icons8,
    ];
    pub const ICONS: [Island; 8] = [Island::Icons1, Island::Icons2, Island::Icons3, Island::Icons4, Island::Icons5, Island::Icons6, Island::Icons7, Island::Icons8];
    /// Whether it is nothing but pinned icons of the tray.
    pub fn tray(self) -> bool {
        self == Island::Tray || Island::ICONS.contains(&self)
    }
    pub const NOTES: [Island; 8] = [Island::Note1, Island::Note2, Island::Note3, Island::Note4, Island::Note5, Island::Note6, Island::Note7, Island::Note8];
    /// Which of the notes on the bar it is.
    pub fn note(self) -> Option<usize> {
        Island::NOTES.iter().position(|n| *n == self)
    }
    /// They live in the pill until they are pulled out of it.
    pub const COUNTS: [Island; 2] = [Island::Timer, Island::Alarm];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::Clock)
    }
    /// Those the bar cannot be without: there the programs start, and the settings of Windows.
    pub fn stays(self) -> bool {
        matches!(self, Island::Apps | Island::Status | Island::Clock)
    }
}

/// An icon of the tray that is not among the others, by its pin, and the island that holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrayApart {
    pub key: String,
    pub island: Island,
}

/// What the resources island shows: each part can be switched off.
/// An island put into another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Joined {
    pub host: Island,
    pub part: Island,
    /// In front of the one it was put into, not after it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub before: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gauges {
    pub cpu: bool,
    pub memory: bool,
    pub disk: bool,
    pub network: bool,
    /// What the programs in the small task manager are listed by.
    pub by: TopBy,
    /// Programs with a window open come before those that only run in the background.
    pub open_first: bool,
}
impl Default for Gauges {
    fn default() -> Self {
        Gauges { cpu: true, memory: true, disk: true, network: true, by: TopBy::Cpu, open_first: true }
    }
}
/// What the small task manager lists the programs by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TopBy {
    #[default]
    Cpu,
    Memory,
    Disk,
}
impl Gauges {
    /// The islands that can go together, in the order they are shown.
    pub const PARTS: [Island; 4] = [Island::Cpu, Island::Memory, Island::Disk, Island::Network];
    pub fn has(&self, i: Island) -> bool {
        match i {
            Island::Cpu => self.cpu,
            Island::Memory => self.memory,
            Island::Disk => self.disk,
            Island::Network => self.network,
            _ => false,
        }
    }
    /// Switches a part on or off. With none left, the island is a mere meter that opens the panel.
    pub fn flip(&mut self, i: Island) {
        match i {
            Island::Cpu => self.cpu ^= true,
            Island::Memory => self.memory ^= true,
            Island::Disk => self.disk ^= true,
            Island::Network => self.network ^= true,
            _ => {}
        }
    }
    pub fn shown(&self) -> impl Iterator<Item = Island> + '_ {
        Self::PARTS.into_iter().filter(|i| self.has(*i))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    /// Looks of the user's own, each kept under a name, for all the settings of how things look at once.
    pub profiles: Profiles,
    /// Keys of the user's own for what Smooth does.
    pub shortcuts: crate::shortcut::Shortcuts,
    pub cleaning: Cleaning,
    pub library: Library,
}

/// How the games are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameView {
    #[default]
    Covers,
    List,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameSort {
    /// Those played last first.
    #[default]
    Recent,
    Name,
    Hours,
    Size,
}
/// Games of Steam and those added by hand: all in one, next to each other, or one above the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameSplit {
    #[default]
    Together,
    Side,
    Stacked,
}
/// Where games come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Launcher {
    #[default]
    Steam,
    Epic,
    Xbox,
    Gog,
    Ea,
    Ubisoft,
    BattleNet,
    Riot,
    Rockstar,
}
impl Launcher {
    pub const ALL: [Launcher; 9] = [Launcher::Steam, Launcher::Epic, Launcher::Xbox, Launcher::Gog, Launcher::Ea, Launcher::Ubisoft, Launcher::BattleNet, Launcher::Riot, Launcher::Rockstar];
    pub fn name(self) -> &'static str {
        match self {
            Launcher::Steam => "Steam",
            Launcher::Epic => "Epic",
            Launcher::Xbox => "Xbox",
            Launcher::Gog => "GOG",
            Launcher::Ea => "EA",
            Launcher::Ubisoft => "Ubisoft",
            Launcher::BattleNet => "Battle.net",
            Launcher::Riot => "Riot",
            Launcher::Rockstar => "Rockstar",
        }
    }
}
/// A game added by hand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnGame {
    /// The file that starts it: a program or a shortcut.
    pub path: String,
    /// The program itself, by which the time played is counted; empty when a shortcut does not say.
    pub exe: String,
    pub name: String,
    /// A picture chosen for it.
    pub cover: String,
}
/// The window of games.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub view: GameView,
    pub sort: GameSort,
    /// The other way round: from Z to A, the least first.
    pub back: bool,
    pub split: GameSplit,
    /// Pinned games stand apart, in a panel at a side of the window: whether they do, at which side, how they are
    /// shown there and how wide it is.
    pub shelf: bool,
    pub shelf_left: bool,
    pub shelf_view: GameView,
    pub shelf_w: f32,
    /// By the link of Steam or the path of the file.
    pub pinned: Vec<String>,
    pub hidden: Vec<String>,
    /// Whose games are shown, besides those added by hand.
    pub launchers: Vec<Launcher>,
    pub own: Vec<OwnGame>,
    /// Pictures chosen for games of launchers.
    pub covers: BTreeMap<String, String>,
    /// The island of games wears the icon of Steam instead of a gamepad. One chosen by hand goes before both.
    pub steam_icon: bool,
}
impl Default for Library {
    fn default() -> Self {
        Library {
            view: GameView::Covers,
            sort: GameSort::Recent,
            back: false,
            split: GameSplit::Together,
            shelf: true,
            shelf_left: false,
            shelf_view: GameView::Covers,
            shelf_w: Library::SHELF,
            pinned: vec![],
            hidden: vec![],
            launchers: vec![Launcher::Steam, Launcher::Epic, Launcher::Xbox],
            own: vec![],
            covers: BTreeMap::new(),
            steam_icon: false,
        }
    }
}
impl Library {
    /// How wide the panel of pinned games is at first: two covers.
    pub const SHELF: f32 = 252.0;
    /// In the list if it was not, out of it if it was.
    pub fn flip(list: &mut Vec<String>, key: &str) {
        let n = list.len();
        list.retain(|k| k != key);
        if list.len() == n {
            list.push(key.into());
        }
    }
    /// Add one, unless it is there already.
    pub fn add(&mut self, g: OwnGame) {
        if self.own.iter().all(|o| !o.path.eq_ignore_ascii_case(&g.path)) {
            self.own.push(g);
        }
    }
    pub fn forget(&mut self, path: &str) {
        self.own.retain(|o| o.path != path);
        self.pinned.retain(|k| k != path);
        self.hidden.retain(|k| k != path);
    }
}

/// What programs leave behind and can be cleared away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Litter {
    /// The caches of browsers.
    Browsers,
    Temp,
    Shaders,
    Crashes,
    /// The recycle bin.
    Bin,
    Cookies,
}
impl Litter {
    pub const ALL: [Litter; 6] = [Litter::Browsers, Litter::Temp, Litter::Shaders, Litter::Crashes, Litter::Bin, Litter::Cookies];
    /// Clearing it loses something of the user's: files, or being signed in.
    pub fn dear(self) -> bool {
        matches!(self, Litter::Bin | Litter::Cookies)
    }
}

/// Which of it a cleaning takes. Nothing that would be missed, unless the user says so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cleaning {
    pub browsers: bool,
    pub temp: bool,
    pub shaders: bool,
    pub crashes: bool,
    pub bin: bool,
    pub cookies: bool,
}
impl Default for Cleaning {
    fn default() -> Self {
        Self { browsers: true, temp: true, shaders: true, crashes: true, bin: false, cookies: false }
    }
}
impl Cleaning {
    pub fn has(&self, l: Litter) -> bool {
        match l {
            Litter::Browsers => self.browsers,
            Litter::Temp => self.temp,
            Litter::Shaders => self.shaders,
            Litter::Crashes => self.crashes,
            Litter::Bin => self.bin,
            Litter::Cookies => self.cookies,
        }
    }
}

/// How each device's battery is drawn on the battery island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChargeStyle {
    /// A battery that fills up.
    #[default]
    Battery,
    /// A half ring with the percent inside.
    Arc,
}

/// How panels and pop-ups come out, after the shells they are known from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appear {
    /// Grow out of what opened them, softly.
    #[default]
    Ios,
    /// Fade in, barely growing: GNOME, Windows. Steam's settling from a little larger looked the same.
    #[serde(alias = "steam")]
    Fade,
    /// Rise a little from the bar: KDE's sliding popups, the flyouts of Windows 11.
    Slide,
    /// Unfold from the edge, narrow and flat at first: the magic lamp.
    Lamp,
    /// Swing between tall and wide.
    Jelly,
    /// Open to both sides from the middle.
    Curtain,
    /// Jump out from small, past their size and back: the pop of Hyprland, and what `Ios` was at first.
    Spring,
}
impl Appear {
    pub const ALL: [Appear; 7] = [Appear::Spring, Appear::Ios, Appear::Fade, Appear::Slide, Appear::Lamp, Appear::Jelly, Appear::Curtain];
}

/// How one gets around the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SettingsNav {
    /// Tiles of categories; a click goes into one, and only it is shown.
    Tiles,
    /// All pages in a list on the left, with the sections of the open one. A name it does not know reads as this
    /// (serde wants that variant last).
    #[default]
    #[serde(other)]
    List,
}

/// What shaking the mouse does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shake {
    /// A magnifying glass opens around the pointer and goes with it.
    #[default]
    Glass,
    /// The pointer grows, as on a Mac.
    Pointer,
}

/// What an app icon on the bar does under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Hover {
    /// The icons near the pointer grow and the neighbours step aside a little, as in the Dock of macOS. Latte
    /// Dock's parabola, Cairo-Dock's wave and one icon swelling looked the same, and are read as this.
    #[default]
    #[serde(alias = "parabolic", alias = "wave", alias = "swell")]
    Magnify,
    /// The icon rises a little, as raised things do in Material. A single hop looked the same.
    #[serde(alias = "hop")]
    Lift,
    /// The icon rocks to and fro, as on the home screen of iOS while it is being arranged.
    Sway,
    /// The icon squashes and stretches like rubber: rubberBand of animate.css.
    Jelly,
    /// Only the light under the pointer, as on the taskbar of Windows 11.
    Glow,
}
impl Hover {
    pub const ALL: [Hover; 5] = [Hover::Magnify, Hover::Lift, Hover::Sway, Hover::Jelly, Hover::Glow];
    /// The icons near the pointer follow it all the time, not only the one under it; they reach above the bar.
    pub fn follows(self) -> bool {
        self == Hover::Magnify
    }
}

/// What the time of the alarm is set with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlarmDial {
    /// The next 24 hours in one line, from now on.
    Day,
    /// Wheels of numbers, as for the timer. A name it does not know reads as this (serde wants that variant last).
    #[default]
    #[serde(other)]
    Wheels,
}

/// How the app icons change places when the wheel goes through them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Roll {
    /// The whole row moves along, and fades at its ends. Moving one icon after another, or swinging past the
    /// place, looked the same, and is read as this.
    #[default]
    #[serde(alias = "wave", alias = "spring")]
    Ribbon,
    /// Each place turns like the drum of a slot machine.
    Drum,
    /// Each icon turns over like a card.
    Flip,
    /// The old icons melt away under the new ones.
    Melt,
}
impl Roll {
    pub const ALL: [Roll; 4] = [Roll::Ribbon, Roll::Drum, Roll::Flip, Roll::Melt];
    /// The icons travel to their new places, instead of being exchanged where they are.
    pub fn travels(self) -> bool {
        self == Roll::Ribbon
    }
}

/// How many letters name the keyboard layout on the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutLetters {
    /// РУС, ENG, as on the Windows taskbar.
    #[default]
    Three,
    /// РУ, EN.
    Two,
}

/// Where Start opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartPlace {
    /// Next to the bar, in the middle of it.
    #[default]
    #[serde(alias = "center")]
    Bottom,
    /// In the very middle of the screen; dragging an edge grows it on both sides.
    Middle,
    /// Over the button that opens it.
    Button,
    Left,
    Right,
}

/// The sign on the Start button: shapes that flow into each other (`SignLook`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartSign {
    /// A mountain over its ripples.
    Peak,
    /// Mountains over waves.
    Surf,
    /// Two mountains and the water between them. Also what a name it does not know reads as, such as those of the
    /// signs there were before.
    #[default]
    #[serde(other)]
    Strait,
}
impl StartSign {
    pub const ALL: [StartSign; 3] = [StartSign::Peak, StartSign::Strait, StartSign::Surf];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    /// The picture beside the name in Start: a file; empty takes the one of the Windows account.
    pub picture: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Screenshots are taken, and drawn on, with our own tool; otherwise with the Snipping Tool.
    pub snip: bool,
    /// What was chosen on the screen opens in a window of its own; otherwise it is drawn on where it is.
    pub snip_window: bool,
    pub clock: Clock,
    /// The time on the bar stands over the whole date, as on the taskbar of Windows.
    pub date_below: bool,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Tell about new versions. GitHub is asked for them if this or `auto_update` is on.
    pub updates: bool,
    /// Put a new version in place without being asked, while nobody is at the computer.
    pub auto_update: bool,
    /// Where the settings window was dragged to: how far across and down the room it has, 0 to 1.
    /// Below 0 it stays in the middle of the screen.
    pub settings_x: f32,
    pub settings_y: f32,
    /// The settings window fills the screen above the bar.
    pub settings_big: bool,
    /// Tiles of categories, or a list on the left.
    pub settings_nav: SettingsNav,
    /// Shaking the mouse shows where the pointer is.
    pub shake_pointer: bool,
    pub shake: Shake,
    /// How many times larger the pointer gets, or what is under it, 1.5–5.
    pub shake_size: f32,
    /// Small pictures beside the rows of the settings: what a row changes.
    pub hints: bool,
    /// A line in the menu of program files in Explorer pins them to the bar.
    pub file_menu: bool,
    /// The pages of the settings whose rarer rows are unfolded.
    pub unfolded: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    /// The colour the glass of panels is painted, as Windows can paint its taskbar: empty leaves it as it is,
    /// `accent` takes the accent, `windows` the accent of Windows, otherwise `#rrggbb`.
    pub paint: String,
    /// How much of that colour goes into the glass, 0–1.
    pub paint_amount: f32,
    /// The islands on the bar are painted too, not only the panels.
    pub paint_islands: bool,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    pub liquid: Liquid,
    /// How much room things leave around them.
    pub air: Air,
    /// How round the corners are.
    pub roundness: Roundness,
    /// How round a panel is, in pixels, when set by hand; otherwise the roundness above says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
    /// The shadow under panels and islands.
    pub shadow: Shadow,
    /// How panels and pop-ups come out.
    pub appear: Appear,
    /// The same for menus and tips.
    pub appear_small: Appear,
    /// What an app icon on the bar does under the pointer.
    pub hover: Hover,
    /// How the app icons move under the wheel.
    pub roll: Roll,
}

/// The shadow under panels and islands: a few ready looks, not every knob.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shadow {
    None,
    #[default]
    #[serde(alias = "faint")]
    Soft,
    Floating,
    Deep,
    Crisp,
}
impl Shadow {
    pub const ALL: [Shadow; 5] = [Shadow::None, Shadow::Soft, Shadow::Floating, Shadow::Deep, Shadow::Crisp];
    /// The shadow the light casts and the halo all around, each as designers write them: how far down it falls, its
    /// blur, how much larger than the glass it is (units of the interface), and how dark.
    pub fn shape(self) -> [(f32, f32, f32, f32); 2] {
        match self {
            Shadow::None => [(0.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0)],
            // A wide even haze with no edge to be seen.
            Shadow::Soft => [(4.0, 44.0, 0.0, 0.50), (0.0, 0.0, 0.0, 0.0)],
            // Light above, a pool well below: the glass hangs in the air.
            Shadow::Floating => [(22.0, 28.0, -10.0, 0.85), (0.0, 18.0, 0.0, 0.24)],
            // Dark on every side, and darker below.
            Shadow::Deep => [(12.0, 48.0, 0.0, 0.85), (0.0, 18.0, 0.0, 0.70)],
            // A short one with an edge, as from a hard light.
            Shadow::Crisp => [(6.0, 3.0, 0.0, 0.70), (0.0, 0.0, 0.0, 0.0)],
        }
    }
}

/// How much room things leave around them: the padding of panels, inside and between the islands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Air {
    Compact,
    #[default]
    Normal,
    Airy,
}
impl Air {
    /// What spacing is multiplied by; the result is kept on the 4-pixel grid.
    pub fn factor(self) -> f32 {
        match self {
            Air::Compact => 0.75,
            Air::Normal => 1.0,
            Air::Airy => 1.25,
        }
    }
}

/// How round corners are; whole pills and circles stay so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Roundness {
    /// Panels 12 pixels round.
    #[serde(alias = "less")]
    Sharp,
    /// 16.
    Neat,
    /// 24.
    #[default]
    #[serde(alias = "normal")]
    Soft,
    /// 32.
    #[serde(alias = "more")]
    Round,
    /// As round as anything can be: buttons, rows and islands are pills, panels as round as they can be and still
    /// show their content.
    Capsule,
}
impl Roundness {
    pub const ALL: [Roundness; 5] = [Roundness::Sharp, Roundness::Neat, Roundness::Soft, Roundness::Round, Roundness::Capsule];
    /// How round a panel is, in pixels; `None` for as round as it gets.
    pub fn panel(self) -> Option<f32> {
        match self {
            Roundness::Sharp => Some(12.0),
            Roundness::Neat => Some(16.0),
            Roundness::Soft => Some(24.0),
            Roundness::Round => Some(32.0),
            Roundness::Capsule => None,
        }
    }
    /// Every corner as drawn, times this: panels are drawn 28 round.
    pub fn factor(self) -> f32 {
        self.panel().map_or(100.0, |r| r / 28.0)
    }
}

impl Look {
    /// The roundest a panel can be set by hand; past it only capsules.
    pub const RADIUS_MOST: f32 = 36.0;
    /// The least: with none at all glass loses its edge, and every row and button turns into a hard box.
    pub const RADIUS_LEAST: f32 = 4.0;
    /// Where a radius sits on the slider, 0–1.
    pub fn radius_share(r: f32) -> f32 {
        ((r - Self::RADIUS_LEAST) / (Self::RADIUS_MOST - Self::RADIUS_LEAST)).clamp(0.0, 1.0)
    }
    /// The radius at a place on the slider, in steps of 2 pixels.
    pub fn radius_at(v: f32) -> f32 {
        ((Self::RADIUS_LEAST + (Self::RADIUS_MOST - Self::RADIUS_LEAST) * v.clamp(0.0, 1.0)) / 2.0).round() * 2.0
    }
    /// How round a panel is, in pixels; `None` for as round as it gets.
    pub fn panel_radius(&self) -> Option<f32> {
        self.radius.or(self.roundness.panel())
    }
    /// Every corner as drawn, times this: panels are drawn 28 round.
    pub fn round(&self) -> f32 {
        self.radius.map_or(self.roundness.factor(), |r| r / 28.0)
    }
    /// A radius set by hand in whole steps of 2 pixels, so that each makes one shadow, not a new one at every pixel.
    fn repair_radius(&mut self) {
        self.radius = self.radius.filter(|r| r.is_finite()).map(|r| (r.clamp(Self::RADIUS_LEAST, Self::RADIUS_MOST) / 2.0).round() * 2.0);
    }
    fn repair_paint(&mut self) {
        if !matches!(self.paint.as_str(), "" | "accent" | "windows") && Color::parse(&self.paint).is_none() {
            self.paint.clear();
        }
        self.paint_amount = if self.paint_amount.is_finite() { self.paint_amount.clamp(0.0, 1.0) } else { 0.6 };
    }
}

/// How liquid the glass is, after the glass effect of Figma: light that catches the edge, an edge that bends what is
/// behind it, colours that split there, and frost. All 0–1 except the angle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Liquid {
    pub preset: LiquidPreset,
    /// Bend what is really behind the glass, sharp. Smooth then looks at the screen, and is left out of screenshots
    /// and streams so as not to see itself.
    pub honest: bool,
    pub refraction: f32,
    pub depth: f32,
    /// Where the light comes from, in degrees: 0 from above, -45 from the top left.
    pub light_angle: f32,
    pub light: f32,
    pub dispersion: f32,
    pub frost: f32,
    /// Up to three looks of the user's own: refraction, depth, light angle, light, dispersion and frost.
    pub saved: Vec<[f32; 6]>,
    /// What the user called them, in the same order; empty for the name they come with.
    pub names: Vec<String>,
    /// Which of them is on, while nothing was moved since.
    pub slot: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LiquidPreset {
    /// The look Smooth comes with. Figma, a preset of old, is this one now.
    #[default]
    #[serde(alias = "figma")]
    Ios,
    Soft,
    Frosted,
    Off,
    /// Moved by hand.
    Custom,
}

impl LiquidPreset {
    pub const ALL: [LiquidPreset; 4] = [LiquidPreset::Ios, LiquidPreset::Soft, LiquidPreset::Frosted, LiquidPreset::Off];
    /// How many looks of one's own are kept.
    pub const SLOTS: usize = 3;
    /// Refraction, depth, light angle, light, dispersion and frost.
    pub fn values(self) -> Option<[f32; 6]> {
        Some(match self {
            LiquidPreset::Ios => [0.55, 0.5, -45.0, 0.75, 0.25, 0.08],
            LiquidPreset::Soft => [0.3, 0.7, -60.0, 0.45, 0.1, 0.45],
            LiquidPreset::Frosted => [0.2, 0.3, -45.0, 0.4, 0.05, 0.85],
            LiquidPreset::Off => [0.0, 0.0, -45.0, 0.0, 0.0, 0.0],
            LiquidPreset::Custom => return None,
        })
    }
}

impl Default for Liquid {
    fn default() -> Self {
        let mut l =
            Liquid { preset: LiquidPreset::Ios, honest: false, refraction: 0.0, depth: 0.0, light_angle: -45.0, light: 0.0, dispersion: 0.0, frost: 0.0, saved: vec![], names: vec![], slot: None };
        l.apply(LiquidPreset::Ios);
        l
    }
}

impl Liquid {
    pub fn apply(&mut self, p: LiquidPreset) {
        if let Some(v) = p.values() {
            self.set(v);
        }
        (self.preset, self.slot) = (p, None);
    }
    pub fn values(&self) -> [f32; 6] {
        [self.refraction, self.depth, self.light_angle, self.light, self.dispersion, self.frost]
    }
    fn set(&mut self, [r, d, a, l, s, f]: [f32; 6]) {
        (self.refraction, self.depth, self.light_angle, self.light, self.dispersion, self.frost) = (r, d, a, l, s, f);
    }
    /// Puts on a look of one's own.
    pub fn take(&mut self, slot: usize) {
        if let Some(&v) = self.saved.get(slot) {
            self.set(v);
            (self.preset, self.slot) = (LiquidPreset::Custom, Some(slot));
        }
    }
    /// Keeps the look as it is now as one's own: in its own place again if it came from one, else in the next free one.
    pub fn keep(&mut self) {
        let v = self.values();
        match self.slot {
            Some(s) if s < self.saved.len() => self.saved[s] = v,
            _ if self.saved.len() < LiquidPreset::SLOTS => {
                self.saved.push(v);
                self.names.resize(self.saved.len(), String::new());
                self.slot = Some(self.saved.len() - 1);
            }
            _ => return,
        }
        self.preset = LiquidPreset::Custom;
    }
    /// Gives up a look of one's own.
    pub fn forget(&mut self, slot: usize) {
        if slot < self.saved.len() {
            self.saved.remove(slot);
            if slot < self.names.len() {
                self.names.remove(slot);
            }
            self.slot = None;
        }
    }
    /// Nothing of it shows.
    pub fn off(&self) -> bool {
        [self.refraction, self.depth, self.light, self.dispersion, self.frost].iter().all(|v| *v <= 0.001)
    }
    fn repair(&mut self) {
        for v in [&mut self.refraction, &mut self.depth, &mut self.light, &mut self.dispersion, &mut self.frost] {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        }
        self.light_angle = if self.light_angle.is_finite() { (self.light_angle + 180.0).rem_euclid(360.0) - 180.0 } else { -45.0 };
        // A name goes with its look, also when one is thrown out.
        self.names.resize(self.saved.len(), String::new());
        let kept: Vec<_> = self.saved.iter().zip(&self.names).filter(|(v, _)| v.iter().all(|x| x.is_finite())).take(LiquidPreset::SLOTS).map(|(v, n)| (*v, clip_name(n))).collect();
        (self.saved, self.names) = kept.into_iter().unzip();
        self.slot = self.slot.filter(|s| *s < self.saved.len());
    }
}

/// A name typed by the user, short enough for a tab.
pub fn clip_name(s: &str) -> String {
    s.trim().chars().take(24).collect()
}

/// How the bar stands at its edge: islands that float above it, one plate behind all of them that is fixed to the
/// edge as the Dock of a Mac was, or a strip along the whole edge as in Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stand {
    #[default]
    Islands,
    Dock,
    Strip,
}

/// How the bar looks: where it is, which islands in which order, the icons, and how Start shows its apps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarLook {
    pub edge: Edge,
    pub stand: Stand,
    pub order: Vec<Island>,
    pub icon_size: f32,
    pub pill: PillSize,
    pub icon_only: Vec<Island>,
    pub magnify: bool,
    pub labels: bool,
    pub disk: DiskShows,
    pub start_size: StartSize,
    pub start_list: bool,
    pub all_tiles: bool,
    pub start_place: StartPlace,
    pub gauges: Gauges,
    pub apps_most: u8,
    pub apps_wide: u8,
    pub apps_fit: AppsFit,
    /// Not in those kept by older versions: then the islands stay where they are.
    pub docks: Option<Vec<Dock>>,
    pub stood: Vec<Dock>,
}
// Its defaults are those of the bar, not of the types.
#[allow(clippy::derivable_impls)]
impl Default for BarLook {
    fn default() -> Self {
        BarLook { docks: None, ..BarLook::of(&Bar::default()) }
    }
}
impl BarLook {
    pub fn of(b: &Bar) -> Self {
        BarLook {
            edge: b.edge,
            stand: b.stand,
            order: b.order.clone(),
            icon_size: b.icon_size,
            pill: b.pill,
            icon_only: b.icon_only.clone(),
            magnify: b.magnify,
            labels: b.labels,
            disk: b.disk,
            start_size: b.start_size,
            start_list: b.start_list,
            all_tiles: b.all_tiles,
            start_place: b.start_place,
            gauges: b.gauges,
            apps_most: b.apps_most,
            apps_wide: b.apps_wide,
            apps_fit: b.apps_fit,
            docks: Some(b.docks.clone()),
            stood: b.stood.clone(),
        }
    }
    fn put(&self, b: &mut Bar) {
        b.stand = self.stand;
        (b.edge, b.order, b.icon_size, b.magnify, b.labels) = (self.edge, self.order.clone(), self.icon_size, self.magnify, self.labels);
        (b.disk, b.start_size, b.start_list, b.all_tiles, b.start_place) = (self.disk, self.start_size, self.start_list, self.all_tiles, self.start_place);
        (b.gauges, b.apps_most, b.pill, b.icon_only) = (self.gauges, self.apps_most, self.pill, self.icon_only.clone());
        (b.apps_wide, b.apps_fit) = (if self.apps_most > 0 { self.apps_most.max(self.apps_wide) } else { 0 }, self.apps_fit);
        if let Some(d) = &self.docks {
            b.docks.clone_from(d);
            b.stood.clone_from(&self.stood);
        }
        b.with_clock();
        b.gather();
        b.tidy_tray();
    }
}

/// How the batteries of devices are drawn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DevicesLook {
    pub style: ChargeStyle,
    pub name: bool,
    pub icon: bool,
    pub percent: bool,
    pub color: bool,
}
impl DevicesLook {
    pub fn of(b: &Bar) -> Self {
        DevicesLook { style: b.charge_style, name: b.charge_name, icon: b.charge_icon, percent: b.charge_percent, color: b.charge_color }
    }
    fn put(&self, b: &mut Bar) {
        (b.charge_style, b.charge_name, b.charge_icon, b.charge_percent, b.charge_color) = (self.style, self.name, self.icon, self.percent, self.color);
    }
}

/// How the keyboard layout is written.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutLook {
    pub letters: LayoutLetters,
    pub flag: bool,
    pub latin: bool,
}
impl LayoutLook {
    pub fn of(b: &Bar) -> Self {
        LayoutLook { letters: b.layout_letters, flag: b.layout_flag, latin: b.layout_latin }
    }
    fn put(&self, b: &mut Bar) {
        (b.layout_letters, b.layout_flag, b.layout_latin) = (self.letters, self.flag, self.latin);
    }
}

/// The parts of the settings a look of one's own can keep, each of them only if the user wants it to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    /// Theme, glass, liquid glass, shape and motion.
    Look,
    Bar,
    Devices,
    #[default]
    #[serde(other)]
    Layout,
}
impl Part {
    pub const ALL: [Part; 4] = [Part::Look, Part::Bar, Part::Devices, Part::Layout];
}

/// A look of the user's own across the settings, kept under a name. What it does not keep stays as it is when it is
/// put on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub look: Option<Look>,
    pub bar: Option<BarLook>,
    pub devices: Option<DevicesLook>,
    pub layout: Option<LayoutLook>,
    /// Parts it still has, but is not to change for now.
    pub without: Vec<Part>,
}
impl Profile {
    /// Everything as it is now.
    pub fn of(c: &Config) -> Self {
        let mut p = Profile::default();
        for part in Part::ALL {
            p.keep(part, c);
        }
        p
    }
    pub fn has(&self, part: Part) -> bool {
        !self.without.contains(&part) && self.kept(part)
    }
    fn kept(&self, part: Part) -> bool {
        match part {
            Part::Look => self.look.is_some(),
            Part::Bar => self.bar.is_some(),
            Part::Devices => self.devices.is_some(),
            Part::Layout => self.layout.is_some(),
        }
    }
    /// Keeps this part of the settings as it is now.
    pub fn keep(&mut self, part: Part, c: &Config) {
        match part {
            // Its own looks of liquid glass belong to the user, not to the profile.
            Part::Look => self.look = Some(Look { liquid: Liquid { saved: vec![], names: vec![], slot: None, ..c.look.liquid.clone() }, ..c.look.clone() }),
            Part::Bar => self.bar = Some(BarLook::of(&c.bar)),
            Part::Devices => self.devices = Some(DevicesLook::of(&c.bar)),
            Part::Layout => self.layout = Some(LayoutLook::of(&c.bar)),
        }
    }
    /// Whether it is to change this part. What it keeps of it stays kept; a part it never had is as it is now.
    pub fn change(&mut self, part: Part, on: bool, c: &Config) {
        self.without.retain(|p| *p != part);
        if !on {
            self.without.push(part);
        } else if !self.kept(part) {
            self.keep(part, c);
        }
    }
    /// Again what was kept, wherever it was kept.
    pub fn keep_again(&mut self, c: &Config) {
        for part in Part::ALL {
            if self.has(part) {
                self.keep(part, c);
            }
        }
    }
    /// Puts on what it keeps.
    pub fn put(&self, c: &mut Config) {
        if let Some(l) = self.look.as_ref().filter(|_| self.has(Part::Look)) {
            let mine = std::mem::take(&mut c.look.liquid);
            c.look = l.clone();
            (c.look.liquid.saved, c.look.liquid.names) = (mine.saved, mine.names);
            c.look.liquid.slot = None;
        }
        if let Some(b) = self.bar.as_ref().filter(|_| self.has(Part::Bar)) {
            b.put(&mut c.bar);
        }
        if let Some(d) = self.devices.as_ref().filter(|_| self.has(Part::Devices)) {
            d.put(&mut c.bar);
        }
        if let Some(l) = self.layout.as_ref().filter(|_| self.has(Part::Layout)) {
            l.put(&mut c.bar);
        }
    }
    /// Whether the settings are as it keeps them.
    pub fn worn(&self, c: &Config) -> bool {
        let mut now = c.clone();
        self.put(&mut now);
        now.look.liquid.slot = c.look.liquid.slot;
        now == *c
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profiles {
    pub saved: Vec<Profile>,
    /// The one put on last; stays chosen when something is changed afterwards, to be kept again or renamed.
    pub on: Option<usize>,
    /// The ready look that is on, if any.
    pub ready: Option<Ready>,
    /// How it looked before the first of them was put on. Only what they change is taken back from it.
    pub mine: Option<Look>,
}

/// A whole look put on with one click: the glass, the shadow, the corners and the motion. The theme, the colours,
/// the font and the room between things stay as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ready {
    Calm,
    Lively,
    /// Nothing is blurred live, so it asks little of the graphics card.
    Light,
}
impl Ready {
    pub const ALL: [Ready; 3] = [Ready::Calm, Ready::Lively, Ready::Light];
    /// Manual edits can diverge from a preset without discarding the user's saved look.
    pub fn active(c: &Config, choice: Option<Self>) -> bool {
        c.profiles.ready == choice && choice.is_none_or(|r| r.over(&c.look) == c.look)
    }
    /// This look over what is set now.
    pub fn over(self, now: &Look) -> Look {
        let mut l = now.clone();
        let (glass, liquid, shadow, round, moves) = match self {
            Ready::Calm => (Glass::Live, LiquidPreset::Soft, Shadow::Soft, Roundness::Soft, Moves::Calm),
            Ready::Lively => (Glass::Live, LiquidPreset::Ios, Shadow::Floating, Roundness::Round, Moves::Lively),
            Ready::Light => (Glass::Wallpaper, LiquidPreset::Off, Shadow::None, Roundness::Neat, Moves::Quick),
        };
        (l.glass, l.shadow, l.roundness, l.radius, l.liquid.honest) = (glass, shadow, round, None, false);
        l.liquid.apply(liquid);
        l.go(moves);
        l
    }
    /// Puts a ready look on, or with `None` the user's own again.
    pub fn wear(c: &mut Config, to: Option<Ready>) {
        let p = &mut c.profiles;
        if p.ready.is_none() && to.is_none() {
            return;
        }
        if p.ready.is_none() {
            p.mine = Some(c.look.clone());
        }
        p.ready = to;
        match (to, p.mine.take()) {
            (Some(r), mine) => {
                p.mine = mine;
                c.look = r.over(&c.look);
            }
            (None, Some(m)) => c.look.take_back(m),
            (None, None) => {}
        }
    }
}

/// How everything moves, as one choice instead of six.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    Calm,
    Lively,
    Quick,
}
impl Moves {
    pub const ALL: [Moves; 3] = [Moves::Calm, Moves::Lively, Moves::Quick];
    fn parts(self) -> (Appear, Appear, Hover, Roll, MotionStyle, MotionSpeed) {
        match self {
            Moves::Calm => (Appear::Ios, Appear::Fade, Hover::Lift, Roll::Ribbon, MotionStyle::Calm, MotionSpeed::Relaxed),
            Moves::Lively => (Appear::Spring, Appear::Ios, Hover::Magnify, Roll::Drum, MotionStyle::Springy, MotionSpeed::Normal),
            Moves::Quick => (Appear::Fade, Appear::Fade, Hover::Glow, Roll::Ribbon, MotionStyle::Calm, MotionSpeed::Snappy),
        }
    }
}
impl Look {
    pub fn go(&mut self, m: Moves) {
        (self.appear, self.appear_small, self.hover, self.roll, self.style, self.speed) = m.parts();
    }
    /// Which of them it is, if it was not put together by hand.
    pub fn moves(&self) -> Option<Moves> {
        Moves::ALL.into_iter().find(|m| m.parts() == (self.appear, self.appear_small, self.hover, self.roll, self.style, self.speed))
    }
    /// What a ready look changes, as it is in `m`. Looks of liquid glass kept meanwhile stay.
    fn take_back(&mut self, m: Look) {
        (self.glass, self.shadow, self.roundness, self.radius) = (m.glass, m.shadow, m.roundness, m.radius);
        (self.appear, self.appear_small, self.hover, self.roll, self.style, self.speed) = (m.appear, m.appear_small, m.hover, m.roll, m.style, m.speed);
        let (saved, names) = (std::mem::take(&mut self.liquid.saved), std::mem::take(&mut self.liquid.names));
        let slot = m.liquid.slot.filter(|s| *s < saved.len());
        self.liquid = Liquid { saved, names, slot, ..m.liquid };
    }
}
impl Profiles {
    pub const MOST: usize = 4;
    /// Keeps everything as it is now under a new name, and chooses it.
    pub fn add(c: &mut Config) {
        if c.profiles.saved.len() < Profiles::MOST {
            let p = Profile::of(c);
            c.profiles.saved.push(p);
            c.profiles.on = Some(c.profiles.saved.len() - 1);
        }
    }
    pub fn wear(c: &mut Config, i: usize) {
        if let Some(p) = c.profiles.saved.get(i).cloned() {
            p.put(c);
            (c.profiles.on, c.profiles.ready) = (Some(i), None);
        }
    }
    /// Whether a profile changes a part of the settings; at once, if it is the one that is on.
    pub fn change(c: &mut Config, i: usize, part: Part, on: bool) {
        let now = c.clone();
        let Some(p) = c.profiles.saved.get_mut(i) else { return };
        p.change(part, on, &now);
        if on && c.profiles.on == Some(i) {
            Profiles::wear(c, i);
        }
    }
    pub fn forget(c: &mut Config, i: usize) {
        if i < c.profiles.saved.len() {
            c.profiles.saved.remove(i);
            c.profiles.on = None;
        }
    }
    /// These profiles as a file for another computer. Only what each is told to change goes along, and nothing in them
    /// says who made them: no accounts, keys, towns or programs.
    pub fn export(list: &[Profile]) -> String {
        #[derive(Serialize)]
        struct File {
            glide_island_profiles: u32,
            profile: Vec<Profile>,
        }
        let profile = list
            .iter()
            .map(|p| {
                let mut p = p.clone();
                (p.look, p.bar, p.devices, p.layout) = (
                    p.look.take().filter(|_| !p.without.contains(&Part::Look)),
                    p.bar.take().filter(|_| !p.without.contains(&Part::Bar)),
                    p.devices.take().filter(|_| !p.without.contains(&Part::Devices)),
                    p.layout.take().filter(|_| !p.without.contains(&Part::Layout)),
                );
                p.without.clear();
                p
            })
            .collect();
        toml::to_string_pretty(&File { glide_island_profiles: 1, profile }).unwrap_or_default()
    }
    /// The profiles in such a file. It may come from anybody, so what cannot be read is left out, and the rest is put in
    /// order as the settings are. Nothing, if it is not such a file.
    pub fn import(text: &str) -> Vec<Profile> {
        let Ok(t) = text.trim_start_matches('\u{feff}').parse::<toml::Table>() else { return vec![] };
        if !t.contains_key("glide_island_profiles") {
            return vec![];
        }
        fn part<T: serde::de::DeserializeOwned>(p: &toml::Table, name: &str) -> Option<T> {
            p.get(name)?.clone().try_into().ok()
        }
        let list = t.get("profile").and_then(|p| p.as_array()).map_or(&[][..], |a| a);
        list.iter()
            .filter_map(|p| p.as_table())
            .take(Profiles::MOST)
            .map(|p| {
                let name = clip_name(p.get("name").and_then(|n| n.as_str()).unwrap_or_default());
                let mut new = Profile { name, look: part(p, "look"), bar: part(p, "bar"), devices: part(p, "devices"), layout: part(p, "layout"), without: vec![] };
                let placed = new.bar.as_ref().is_some_and(|b| b.docks.is_some());
                let mut c = Config::default();
                new.put(&mut c);
                c.repair();
                new.keep_again(&c);
                if let Some(b) = new.bar.as_mut().filter(|_| !placed) {
                    (b.docks, b.stood) = (None, vec![]);
                }
                new
            })
            .filter(|p| Part::ALL.iter().any(|x| p.has(*x)))
            .collect()
    }
    /// Adds profiles from a file to those here, without putting any of them on: the names of those added, and whether
    /// there was no room for others. One that is here already is not added twice.
    pub fn take(c: &mut Config, list: Vec<Profile>) -> (Vec<String>, bool) {
        let (mut added, mut full) = (vec![], false);
        for mut p in list {
            let saved = &mut c.profiles.saved;
            if saved.contains(&p) {
                continue;
            }
            if saved.len() >= Profiles::MOST {
                full = true;
                continue;
            }
            let name = p.name.clone();
            let mut n = 2;
            while !name.is_empty() && saved.iter().any(|s| s.name == p.name) {
                p.name = format!("{} {n}", name.chars().take(21).collect::<String>().trim_end());
                n += 1;
            }
            added.push(p.name.clone());
            saved.push(p);
        }
        (added, full)
    }
    fn repair(&mut self) {
        self.saved.truncate(Profiles::MOST);
        for p in &mut self.saved {
            p.name = clip_name(&p.name);
            if let Some(l) = &mut p.look {
                l.liquid.repair();
                l.repair_radius();
                l.repair_paint();
            }
        }
        self.on = self.on.filter(|i| *i < self.saved.len());
    }
}

/// What the row of programs does when there are many of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppsFit {
    /// The icons get smaller, so that more of them fit.
    Shrink,
    /// The row gets longer, up to the next island.
    #[default]
    #[serde(other)]
    Grow,
}

/// The size of the apps in Start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartSize {
    Small,
    #[default]
    Normal,
    Large,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    /// How the bar stands at its edge.
    pub stand: Stand,
    pub order: Vec<Island>,
    /// Those of them that are not in the row, but somewhere else at the edges.
    pub docks: Vec<Dock>,
    /// Where the islands at the edge of the bar stood before it became a dock: they go back there when it is one no more.
    pub stood: Vec<Dock>,
    /// They lie over windows, instead of windows ending beside them.
    pub docks_over: bool,
    /// Parts of edges whose islands are put away until the pointer touches them; windows go all the way there.
    pub tucks: Vec<Tuck>,
    /// Islands that are on one screen only; the others are on every screen with a bar.
    pub homes: Vec<Lives>,
    /// Islands put into others. Both stay in the order, and one whose host is not on the bar stands by itself.
    pub joined: Vec<Joined>,
    /// How many programs the bar keeps room for, at the cost of the smaller islands; 0 for the usual few.
    pub apps_wide: u8,
    pub apps_fit: AppsFit,
    /// Programs with a divider in front of them in the row.
    pub breaks: Vec<String>,
    /// The pinned icons of the tray stand beside the network instead of on an island of their own.
    pub tray_inside: bool,
    /// The microphone beside the network and the sound.
    pub mic: bool,
    /// A program started from here opens its window on the screen where that was clicked.
    pub open_here: bool,
    pub all_screens: bool,
    /// Those that are to have none all the same, by the path of their device. Never the main one.
    pub screens_off: Vec<String>,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    /// Panels grow out of their islands, as they did in Smooth at first; otherwise they open over them.
    pub dynamic: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    /// How long the pill may get.
    pub pill: PillSize,
    /// With nothing going on the pill says what came last instead of a greeting: a notification, or what was copied.
    pub pill_latest: bool,
    /// Islands that are nothing but their icon; the others say something beside it. See `Config::worded`.
    pub icon_only: Vec<Island>,
    /// No more app icons at once than this, the wheel brings the others; 0: as many as fit.
    pub apps_most: u8,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// What the resources island shows, when processor, memory, disks and network are one island.
    pub gauges: Gauges,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// Those of them that were put somewhere by themselves.
    pub tray_apart: Vec<TrayApart>,
    /// What was pinned in the Start menu of Windows when last looked at, to tell what changed there since.
    pub start_seen: Vec<String>,
    /// Folders among the pins of Start; in `start_pins` each stands as `folder:` and its number.
    pub start_folders: Vec<StartFolder>,
    /// Start shows its pins as a list in two columns instead of tiles.
    pub start_list: bool,
    /// How big the apps are in Start.
    pub start_size: StartSize,
    /// Where Start opens.
    pub start_place: StartPlace,
    /// What the Start button shows.
    pub start_sign: StartSign,
    /// How it looks.
    pub start_look: SignLook,
    /// The size Start was dragged to, in points; 0 keeps the size it picks itself.
    pub start_w: f32,
    pub start_h: f32,
    /// The size the resources panel was dragged to, in points; 0 keeps the size it picks itself.
    pub resources_w: f32,
    pub resources_h: f32,
    /// The same for the weather and for the air.
    pub weather_w: f32,
    pub weather_h: f32,
    pub air_w: f32,
    pub air_h: f32,
    /// All apps as tiles instead of one list under letters.
    pub all_tiles: bool,
    /// Start shows only the first rows of its pins, like Windows, until the rest are asked for.
    pub start_folded: bool,
    /// How many rows of pins show while they are folded.
    pub start_fold_rows: u8,
    /// What the battery island shows of each device besides the battery itself.
    pub charge_name: bool,
    /// Of old: the island of the text copied last said only what it is. Read as its icon alone.
    #[serde(skip_serializing)]
    pub clip_name: bool,
    /// Its text has what looks like a password hidden behind stars.
    pub clip_mask: bool,
    /// How many notifications there are stands beside the clock, not in the pill.
    pub bell_aside: bool,
    /// The pill names the keyboard layout for a moment when it was switched.
    pub layout_told: bool,
    /// The timer and the alarm have their icon beside the time that is left.
    pub count_icon: bool,
    pub charge_icon: bool,
    pub charge_percent: bool,
    /// Green, amber and red by how full a device is, rather than white until it is nearly empty.
    pub charge_color: bool,
    pub charge_style: ChargeStyle,
    /// How the keyboard layout is written: three letters or two; the flag of its country beside them; Latin letters
    /// even where the language has others.
    pub layout_letters: LayoutLetters,
    pub layout_flag: bool,
    pub layout_latin: bool,
}

/// Pins of Start put together, as in the Start menu of Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartFolder {
    pub id: u32,
    pub name: String,
    pub apps: Vec<String>,
    /// A group: it lies open, as a plate above the pins, and may be empty.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    /// The colour of its plate; 0 is that of the theme.
    #[serde(skip_serializing_if = "is_zero")]
    pub color: u8,
}
fn is_zero(n: &u8) -> bool {
    *n == 0
}
/// How a folder stands among the pins of Start.
pub const FOLDER: &str = "folder:";
pub fn folder_number(key: &str) -> Option<u32> {
    key.strip_prefix(FOLDER)?.parse().ok()
}

impl Bar {
    /// The clock is always there. On a bar from before it had an island of its own it stands right after the network.
    pub fn with_clock(&mut self) {
        if self.order.contains(&Island::Clock) {
            return;
        }
        let by = self.host(Island::Status).unwrap_or(Island::Status);
        if self.host(Island::Clock).is_some() {
            self.order.push(Island::Clock);
        } else {
            self.beside(Island::Clock, by, false);
        }
    }
    /// Right before or after another island: in the row, or at the edge where that one stands.
    pub fn beside(&mut self, i: Island, by: Island, before: bool) {
        self.order.retain(|o| *o != i);
        let at = self.order.iter().position(|o| *o == by).map_or(self.order.len(), |p| p + !before as usize);
        self.order.insert(at, i);
        let home = self.home(by).map(str::to_string);
        self.house(i, home.as_deref());
        self.undock(i);
        if let Some(n) = self.docks.iter().position(|d| d.island == by) {
            let d = self.docks[n];
            if before {
                self.docks[n].to_prev = true;
                self.docks.insert(n, Dock { island: i, to_next: true, ..d });
            } else {
                self.docks[n].to_next = true;
                self.docks.insert(n + 1, Dock { island: i, to_prev: true, ..d });
            }
        }
    }
    /// Out of the island it is in, or all out of it; each stays right beside where it was.
    pub fn take_apart(&mut self, i: Island) {
        let host = self.host(i).unwrap_or(i);
        let all = self.members(host);
        let at = all.iter().position(|m| *m == host).unwrap_or(0);
        self.part_with(i);
        let out = |m: &Island| i == host || *m == i;
        for m in all[..at].iter().copied().filter(out) {
            self.beside(m, host, true);
        }
        for m in all[at + 1..].iter().copied().filter(out).rev() {
            self.beside(m, host, false);
        }
    }
    /// One island out of those it was put together with, also the one that holds them: the others stay together where
    /// they are, and it stands right beside them, on the side it was nearer to.
    pub fn pull(&mut self, i: Island) {
        let host = self.host(i).unwrap_or(i);
        let all = self.members(host);
        let Some(at) = all.iter().position(|m| *m == i).filter(|_| all.len() > 1) else { return };
        let rest: Vec<Island> = all.iter().copied().filter(|m| *m != i).collect();
        let mut main = host;
        if host == i {
            main = rest.iter().copied().rev().max_by_key(|m| Self::rank(*m)).unwrap_or(rest[0]);
            self.undock(main);
            self.homes.retain(|h| h.island != main);
            self.docks.iter_mut().filter(|d| d.island == i).for_each(|d| d.island = main);
            self.homes.iter_mut().filter(|h| h.island == i).for_each(|h| h.island = main);
            self.order.retain(|o| *o != main);
            self.order.iter_mut().filter(|o| **o == i).for_each(|o| *o = main);
            // Out of a dock the others go back to where the whole of it stood.
            self.stood.retain(|d| d.island != main);
            self.stood.iter_mut().filter(|d| d.island == i).for_each(|d| d.island = main);
        }
        self.joined.retain(|j| !all.contains(&j.part));
        self.hold(main, &rest);
        self.beside(i, main, at * 2 < all.len());
    }
    /// These stand in `main` in this order.
    fn hold(&mut self, main: Island, all: &[Island]) {
        let at = all.iter().position(|i| *i == main).unwrap_or(0);
        self.joined.extend(all.iter().enumerate().filter(|p| *p.1 != main).map(|(n, p)| Joined { host: main, part: *p, before: n < at }));
    }
    /// The same islands within one in another order.
    pub fn arrange(&mut self, host: Island, all: &[Island]) {
        let now = self.members(host);
        if now.len() == all.len() && now.iter().all(|i| all.contains(i)) {
            self.joined.retain(|j| !now.contains(&j.part));
            self.hold(host, all);
        }
    }
    /// The keyboard layout as an island of its own, before the network, or inside the island of that.
    pub fn layout_apart(&mut self, apart: bool) {
        self.order.retain(|i| *i != Island::Layout);
        self.part_with(Island::Layout);
        if apart {
            let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(self.order.len());
            self.order.insert(at, Island::Layout);
        }
    }
    /// Takes a countdown out of the pill, to stand right after it.
    pub fn pull_out(&mut self, i: Island) {
        if !self.order.contains(&i) {
            let at = self.order.iter().position(|o| *o == Island::Pill).map_or(self.order.len(), |p| p + 1);
            self.order.insert(at, i);
        }
    }
    pub fn dock(&self, i: Island) -> Option<&Dock> {
        self.docks.iter().find(|d| d.island == i)
    }
    /// The side of the screen an island is at.
    pub fn rim(&self, i: Island) -> Rim {
        // One inside another is where that is.
        let i = self.host(i).unwrap_or(i);
        self.dock(i).map_or(self.edge.into(), |d| d.rim)
    }
    /// Whether it stands upright. The pill never does: it has things to say, and they take width.
    pub fn upright(&self, i: Island) -> bool {
        let i = self.host(i).unwrap_or(i);
        i != Island::Pill && self.rim(i).side()
    }
    /// Where the outer side of an island is, up or down; one at the left or the right stands as at the bottom.
    pub fn ground(&self, i: Island) -> Edge {
        if self.rim(i) == Rim::Top {
            Edge::Top
        } else {
            Edge::Bottom
        }
    }
    /// The edges that have islands.
    pub fn rims(&self) -> Vec<Rim> {
        Rim::ALL.iter().copied().filter(|r| self.order.iter().any(|i| self.rim(*i) == *r)).collect()
    }
    /// The part of an edge an island is at: one of the corners, or the middle between them, where the row is.
    pub fn nook(&self, i: Island) -> Nook {
        let i = self.host(i).unwrap_or(i);
        let part = match self.dock(i) {
            None => Stretch::Middle,
            Some(d) if d.at < 1.0 / 3.0 => Stretch::Start,
            Some(d) if d.at > 2.0 / 3.0 => Stretch::End,
            Some(_) => Stretch::Middle,
        };
        Nook { rim: self.rim(i), part }
    }
    /// Where the row of the bar is.
    pub fn row(&self) -> Nook {
        Nook { rim: self.edge.into(), part: Stretch::Middle }
    }
    /// The parts of edges these islands are at.
    pub fn nooks(&self, order: &[Island]) -> Vec<Nook> {
        let all = Rim::ALL.iter().flat_map(|r| [Stretch::Start, Stretch::Middle, Stretch::End].map(|part| Nook { rim: *r, part }));
        all.filter(|n| order.iter().any(|i| self.nook(*i) == *n)).collect()
    }
    /// What is put away on a screen.
    pub fn tucked_on(&self, screen: &str) -> Vec<Nook> {
        self.tucks.iter().filter(|t| t.screen.is_empty() || t.screen == screen).map(Tuck::nook).collect()
    }
    /// The screen an island is to be on alone.
    pub fn home(&self, i: Island) -> Option<&str> {
        self.homes.iter().find(|h| h.island == i).map(|h| h.screen.as_str())
    }
    /// The islands a screen has. `screens`: all that are connected; an island that lives on none of them is on every
    /// screen with the whole bar, or it would be lost while its screen is not connected. `whole`: this is one of those;
    /// any other has only what was put there.
    pub fn order_on(&self, screen: &str, screens: &[String], whole: bool) -> Vec<Island> {
        let here = |i: &Island| match self.home(*i).filter(|h| self.settles(*i) && screens.iter().any(|s| s == h)) {
            Some(h) => h == screen,
            None => whole,
        };
        self.order.iter().copied().filter(here).collect()
    }
    /// Whether an island can live on one screen alone. The bar itself is on each screen while it is doubled.
    pub fn settles(&self, i: Island) -> bool {
        !(i.fixed() && self.all_screens)
    }
    /// Keep an island on one screen, or have it on all of them.
    pub fn house(&mut self, island: Island, screen: Option<&str>) {
        self.homes.retain(|h| h.island != island);
        if let Some(s) = screen.filter(|s| !s.is_empty()) {
            self.homes.push(Lives { island, screen: s.into() });
        }
    }
    /// The edges beside that of the bar where windows are to make room for these islands, but for what is away. The
    /// pill stands across a side of the screen, and a strip as wide as it is would be a waste.
    pub fn held(&self, order: &[Island], away: &[Nook]) -> Vec<Rim> {
        if self.docks_over || self.hide != Hide::Never {
            return vec![];
        }
        let stands = |r: Rim| self.docks.iter().any(|d| d.rim == r && order.contains(&d.island) && !away.contains(&self.nook(d.island)) && !(r.side() && d.island == Island::Pill));
        Rim::ALL.iter().copied().filter(|r| *r != self.edge.into() && stands(*r)).collect()
    }
    /// Put the islands of a part of an edge away on one of the `screens`, or have them back there. The others stay
    /// as they are.
    pub fn tuck(&mut self, screen: &str, screens: &[String], n: Nook, away: bool) {
        let everywhere = self.tucks.iter().any(|t| t.screen.is_empty() && t.nook() == n);
        if away && everywhere {
            return;
        }
        self.tucks.retain(|t| t.nook() != n || !t.screen.is_empty() && t.screen != screen);
        let mut add = |s: &str| self.tucks.push(Tuck { screen: s.into(), rim: n.rim, part: n.part });
        if away {
            add(screen);
        } else if everywhere {
            screens.iter().filter(|s| *s != screen).for_each(|s| add(s));
        }
    }
    /// All of them at once: back as soon as any is away.
    pub fn tuck_all(&mut self) {
        self.tucks = if self.tucks.is_empty() { self.nooks(&self.order).into_iter().map(|n| Tuck { screen: String::new(), rim: n.rim, part: n.part }).collect() } else { vec![] };
    }
    /// Always there, with windows ending beside the bar.
    pub fn pinned(&self) -> bool {
        self.hide == Hide::Never && self.reserve_space && self.tucks.is_empty()
    }
    /// Pinned, or out of the way as soon as a window needs the place.
    pub fn pin(&mut self, on: bool) {
        self.hide = if on { Hide::Never } else { Hide::Covered };
        if on {
            self.reserve_space = true;
            self.tucks.clear();
        }
    }
    /// Keep an island at a place of its own.
    pub fn put(&mut self, island: Island, rim: Rim, at: f32) {
        self.docks.retain(|d| d.island != island);
        self.docks.push(Dock { island, rim, at, to_prev: false, to_next: false });
    }
    /// The quality of the air on an island of its own, beside the weather, or back on that of the weather.
    pub fn split_air(&mut self, on: bool) {
        self.order.retain(|i| *i != Island::Air);
        if on {
            let at = self.order.iter().position(|i| *i == Island::Weather).map_or(0, |i| i + 1);
            self.order.insert(at, Island::Air);
        }
    }
    /// The island this one is a part of.
    pub fn host(&self, i: Island) -> Option<Island> {
        self.joined.iter().find(|j| j.part == i && self.order.contains(&j.host)).map(|j| j.host)
    }
    /// What was put into an island, in the order it was.
    pub fn parts(&self, i: Island) -> Vec<Island> {
        self.members(i).into_iter().filter(|m| *m != i).collect()
    }
    /// An island and all that is in it, as they stand from the left to the right.
    pub fn members(&self, i: Island) -> Vec<Island> {
        let some = |before: bool| self.joined.iter().filter(move |j| j.host == i && j.before == before && self.order.contains(&j.part)).map(|j| j.part);
        some(true).chain([i]).chain(some(false)).collect()
    }
    /// Panels grow out of the pill and out of the island of the network, so these take the others in. The clock does
    /// too, for it never leaves the bar.
    fn rank(i: Island) -> u8 {
        match i {
            Island::Pill => 3,
            Island::Status => 2,
            Island::Clock => 1,
            _ => 0,
        }
    }
    /// Put `part`, with all that is in it, into `host`: in front of all that is there, or after it. Where the host
    /// stood, there is the whole then, whichever of them it belongs to.
    pub fn join(&mut self, host: Island, part: Island, before: bool) {
        let host = self.host(host).unwrap_or(host);
        if host == part || host == Island::Apps || part == Island::Apps || self.host(part) == Some(host) {
            return;
        }
        let (old, new) = (self.members(host), self.members(part));
        let all = if before { [new, old].concat() } else { [old, new].concat() };
        let main = if Self::rank(part) > Self::rank(host) { part } else { host };
        self.undock(part);
        self.homes.retain(|h| h.island != part);
        if main == part {
            self.docks.iter_mut().filter(|d| d.island == host).for_each(|d| d.island = part);
            self.homes.iter_mut().filter(|h| h.island == host).for_each(|h| h.island = part);
            self.order.retain(|o| *o != part);
            let at = self.order.iter().position(|o| *o == host).unwrap_or(self.order.len());
            self.order.insert(at, part);
        }
        self.joined.retain(|j| !all.contains(&j.part) && !all.contains(&j.host));
        let at = all.iter().position(|i| *i == main).unwrap_or(0);
        for (n, p) in all.into_iter().enumerate().filter(|p| p.1 != main) {
            self.undock(p);
            self.homes.retain(|h| h.island != p);
            self.joined.push(Joined { host: main, part: p, before: n < at });
        }
    }
    /// Which pin stands for which of the icons there are, by their keys. Some programs give their icon another number
    /// every time they start: a pin that finds nothing takes an icon of the same program that has no pin of its own.
    pub fn tray_pinned(&self, live: &[&str]) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = self.tray_pins.iter().enumerate().filter_map(|(p, k)| Some((p, live.iter().position(|l| l == k)?))).collect();
        let program = |k: &str| k.starts_with("app:").then(|| k.rsplit_once(':').map(|x| x.0.to_string())).flatten();
        for (p, k) in self.tray_pins.iter().enumerate() {
            let (false, Some(name)) = (out.iter().any(|o| o.0 == p), program(k)) else { continue };
            if let Some(l) = (0..live.len()).find(|l| !out.iter().any(|o| o.1 == *l) && program(live[*l]).as_ref() == Some(&name)) {
                out.push((p, l));
            }
        }
        out.sort_unstable();
        out
    }
    /// A divider in front of a program in the row, or none.
    pub fn split(&mut self, id: &str, on: bool) {
        self.breaks.retain(|b| b != id);
        if on {
            self.breaks.push(id.into());
        }
    }
    /// By itself again: one that is a part of another, or all that is in it.
    pub fn part_with(&mut self, i: Island) {
        self.joined.retain(|j| j.host != i && j.part != i);
    }
    /// The whole bar to the other edge: with the row goes all that was put at its edge by hand. What stood across from
    /// it comes here instead, so that nothing meets, and going back puts everything where it was. What is at the sides stays.
    pub fn move_to(&mut self, edge: Edge) {
        let (old, new): (Rim, Rim) = (self.edge.into(), edge.into());
        let here = |b: &Bar, r: Rim| b.order.iter().any(|i| b.host(*i).is_none() && b.rim(*i) == r);
        // Everything was carried across by hand already: only the name of the edge is behind.
        let moves = if old == new { !here(self, new) } else { here(self, old) };
        self.edge = edge;
        if moves {
            let across = |r: &mut Rim| {
                *r = match *r {
                    Rim::Top => Rim::Bottom,
                    Rim::Bottom => Rim::Top,
                    side => side,
                }
            };
            self.docks.iter_mut().for_each(|d| across(&mut d.rim));
            self.tucks.iter_mut().for_each(|t| across(&mut t.rim));
        }
        self.gather();
    }
    /// Another way to stand at the edge.
    pub fn set_stand(&mut self, stand: Stand) {
        if self.stand == Stand::Dock && stand != Stand::Dock {
            let rim = self.edge.into();
            for d in std::mem::take(&mut self.stood) {
                if self.order.contains(&d.island) && self.host(d.island).is_none() && self.dock(d.island).is_none() {
                    self.docks.push(Dock { rim, ..d });
                }
            }
        }
        self.stand = stand;
        self.gather();
    }
    /// In a dock all the islands of its edge lie on one plate, side by side: those with places of their own come into the
    /// row, in the order in which they stand. The places are kept for later.
    fn gather(&mut self) {
        let own: Rim = self.edge.into();
        if self.stand != Stand::Dock || !self.docks.iter().any(|d| d.rim == own) {
            return;
        }
        let (mut here, away): (Vec<_>, Vec<_>) = std::mem::take(&mut self.docks).into_iter().partition(|d| d.rim == own);
        self.docks = away;
        here.sort_by(|a, b| a.at.total_cmp(&b.at));
        here.retain(|d| self.order.contains(&d.island));
        let (left, right): (Vec<_>, Vec<_>) = here.iter().partition(|d| d.at < 0.5);
        let names = |v: Vec<&Dock>| v.into_iter().map(|d| d.island).collect::<Vec<_>>();
        let (left, right) = (names(left), names(right));
        self.order.retain(|i| !left.contains(i) && !right.contains(i));
        self.order = [left, std::mem::take(&mut self.order), right].concat();
        self.stood.retain(|d| !here.iter().any(|h| h.island == d.island));
        self.stood.extend(here);
    }
    /// Back into the row.
    pub fn undock(&mut self, i: Island) {
        self.docks.retain(|d| d.island != i);
    }
    /// The most programs in the row while no other number is set.
    pub const APPS_MOST: usize = 16;
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.unpin_tray(key);
        } else {
            self.pin_tray(key, usize::MAX);
        }
    }
    /// Where a pinned icon of the tray is: among the others, or on an island that is its own.
    pub fn tray_group(&self, pin: &str) -> Island {
        self.tray_apart.iter().find(|a| a.key == pin && self.order.contains(&a.island)).map_or(Island::Tray, |a| a.island)
    }
    /// One that no icon is on. With none left it goes among the others.
    fn spare_tray(&self) -> Island {
        Island::ICONS.into_iter().find(|g| !self.tray_apart.iter().any(|a| a.island == *g)).unwrap_or(Island::Tray)
    }
    fn tray_onto(&mut self, pin: &str, group: Island) {
        self.tray_apart.retain(|a| a.key != pin);
        if group != Island::Tray {
            self.tray_apart.push(TrayApart { key: pin.into(), island: group });
        }
        self.tidy_tray();
    }
    /// An island for icons that is there anew, with nothing left of where it was before.
    fn tray_anew(&mut self, group: Island) {
        if group == Island::Tray {
            return;
        }
        self.part_with(group);
        self.undock(group);
        self.homes.retain(|h| h.island != group);
        if !self.order.contains(&group) {
            self.order.push(group);
        }
    }
    /// This icon of the tray alone goes into that island, in front of what is there or after it; the others stay where
    /// they are. The row of programs takes nothing in.
    pub fn tray_into(&mut self, pin: &str, at: usize, host: Island, before: bool) {
        let host = self.host(host).unwrap_or(host);
        if host == Island::Apps {
            return;
        }
        self.pin_tray(pin, at);
        // To the icons that are on that side already, if there are any.
        let beside = self.joined.iter().find(|j| j.host == host && j.before == before && j.part.tray()).map(|j| j.part);
        let there = match () {
            _ if host.tray() => Some(host),
            _ if host == Island::Status && self.tray_inside && before => Some(Island::Tray),
            _ => beside,
        };
        if let Some(group) = there {
            return self.tray_onto(pin, group);
        }
        // Off the island it was on first, which may be free then.
        self.tray_apart.retain(|a| a.key != pin);
        let group = self.spare_tray();
        self.tray_anew(group);
        if group != Island::Tray {
            self.join(host, group, before);
        }
        self.tray_onto(pin, group);
    }
    /// This one gets an island of its own, and says which.
    pub fn tray_alone(&mut self, pin: &str, at: usize) -> Island {
        self.pin_tray(pin, at);
        self.tray_apart.retain(|a| a.key != pin);
        let group = self.spare_tray();
        self.tray_anew(group);
        self.tray_onto(pin, group);
        group
    }
    /// The icons of such an island go to the others, beside the network.
    pub fn tray_home(&mut self, group: Island) {
        self.tray_apart.retain(|a| a.island != group);
        self.tray_inside = true;
        self.tidy_tray();
    }
    pub fn unpin_tray(&mut self, pin: &str) {
        self.tray_pins.retain(|k| k != pin);
        self.tidy_tray();
    }
    /// No island of icons without an icon, and no icon without an island.
    fn tidy_tray(&mut self) {
        let mut seen = std::collections::HashSet::new();
        let pins = &self.tray_pins;
        self.tray_apart.retain(|a| a.island.tray() && a.island != Island::Tray && pins.contains(&a.key) && seen.insert(a.key.clone()));
        for g in Island::ICONS {
            if !self.tray_apart.iter().any(|a| a.island == g) && self.order.contains(&g) {
                // What was put into it stays where it stood.
                self.part_with(g);
                self.undock(g);
                self.homes.retain(|h| h.island != g);
                self.order.retain(|i| *i != g);
            }
        }
        if !self.order.contains(&Island::Tray) && self.tray_pins.iter().any(|p| self.tray_group(p) == Island::Tray) {
            let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
            self.order.insert(at, Island::Tray);
        }
    }
    /// Pins an icon of the tray at that place among the pinned ones, or moves it there.
    pub fn pin_tray(&mut self, key: &str, at: usize) {
        self.tray_pins.retain(|k| k != key);
        self.tray_pins.insert(at.min(self.tray_pins.len()), key.to_owned());
        {
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    /// Whether processor, memory, disks and network are one island.
    pub fn merged(&self) -> bool {
        self.order.contains(&Island::System)
    }
    /// Processor, memory, disks and network as one island, where the first of them was; it shows those that were on
    /// the bar.
    pub fn merge_gauges(&mut self) {
        let had: Vec<Island> = self.order.iter().copied().filter(|i| Gauges::PARTS.contains(i)).collect();
        if !had.is_empty() {
            for p in Gauges::PARTS {
                if self.gauges.has(p) != had.contains(&p) {
                    self.gauges.flip(p);
                }
            }
        }
        let at = self.order.iter().position(|i| Gauges::PARTS.contains(i) || *i == Island::System);
        self.order.retain(|i| !Gauges::PARTS.contains(i) && *i != Island::System);
        match at {
            Some(n) => self.order.insert(n.min(self.order.len()), Island::System),
            None => self.order.insert(0, Island::System),
        }
    }
    /// Back to an island for each part that was shown, in the same place.
    pub fn split_gauges(&mut self) {
        let Some(at) = self.order.iter().position(|i| *i == Island::System) else { return };
        self.order.remove(at);
        let parts: Vec<Island> = self.gauges.shown().filter(|p| !self.order.contains(p)).collect();
        for (k, p) in parts.into_iter().enumerate() {
            self.order.insert(at + k, p);
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;

    pub fn folder(&self, key: &str) -> Option<&StartFolder> {
        let n = folder_number(key)?;
        self.start_folders.iter().find(|f| f.id == n)
    }
    pub fn folder_mut(&mut self, key: &str) -> Option<&mut StartFolder> {
        let n = folder_number(key)?;
        self.start_folders.iter_mut().find(|f| f.id == n)
    }
    /// The folder an app of Start is in.
    pub fn folder_of(&self, app: &str) -> Option<String> {
        self.start_folders.iter().find(|f| f.apps.iter().any(|a| a == app)).map(|f| format!("{FOLDER}{}", f.id))
    }
    /// A new folder of these apps, at the place of the first of them. Its key.
    pub fn new_folder(&mut self, apps: Vec<String>, name: &str) -> Option<String> {
        let pins = self.start_pins.as_mut()?;
        let at = apps.iter().filter_map(|a| pins.iter().position(|p| p == a)).min()?;
        let id = (1..).find(|n| self.start_folders.iter().all(|f| f.id != *n))?;
        let key = format!("{FOLDER}{id}");
        pins.retain(|p| !apps.contains(p));
        pins.insert(at.min(pins.len()), key.clone());
        self.start_folders.push(StartFolder { id, name: name.into(), apps, ..Default::default() });
        Some(key)
    }
    /// The most groups Start has.
    pub const GROUPS_MOST: usize = 12;
    /// The groups of Start, in their order.
    pub fn groups(&self) -> Vec<(String, &StartFolder)> {
        self.start_pins.iter().flatten().filter_map(|k| Some((k.clone(), self.folder(k).filter(|f| f.group)?))).collect()
    }
    pub fn is_group(&self, key: &str) -> bool {
        self.folder(key).is_some_and(|f| f.group)
    }
    /// A new empty group after the others. Its key.
    pub fn new_group(&mut self, name: &str) -> Option<String> {
        let at = self.groups().len();
        if at >= Self::GROUPS_MOST {
            return None;
        }
        let id = (1..).find(|n| self.start_folders.iter().all(|f| f.id != *n))?;
        let key = format!("{FOLDER}{id}");
        self.set_loose(self.loose_pins());
        self.start_pins.as_mut()?.insert(at, key.clone());
        self.start_folders.push(StartFolder { id, name: name.into(), group: true, ..Default::default() });
        Some(key)
    }
    /// The pins that are in no group.
    pub fn loose_pins(&self) -> Vec<String> {
        self.start_pins.iter().flatten().filter(|k| !self.is_group(k)).cloned().collect()
    }
    /// The same in another order, behind the groups.
    pub fn set_loose(&mut self, v: Vec<String>) {
        let keys = self.groups().into_iter().map(|g| g.0).collect::<Vec<_>>();
        self.start_pins = Some(keys.into_iter().chain(v).collect());
    }
    /// An app into a group, from wherever it was.
    pub fn into_group(&mut self, app: &str, key: &str) {
        if !self.is_group(key) || folder_number(app).is_some() || self.folder_of(app).as_deref() == Some(key) {
            return;
        }
        if let Some(p) = &mut self.start_pins {
            p.retain(|x| x != app);
        }
        self.start_folders.iter_mut().for_each(|f| f.apps.retain(|a| a != app));
        if let Some(f) = self.folder_mut(key) {
            f.apps.push(app.into());
        }
    }
    /// A group to the place of another one.
    pub fn move_group(&mut self, key: &str, to: &str) {
        let Some(p) = &mut self.start_pins else { return };
        if let (Some(a), Some(b)) = (p.iter().position(|x| x == key), p.iter().position(|x| x == to)) {
            crate::layout::move_item(p, a, b);
        }
    }
    /// A folder of fewer than two is just its app again, and an app is pinned once.
    fn tidy_start(&mut self) {
        let Some(pins) = self.start_pins.take() else {
            self.start_folders.clear();
            return;
        };
        let mut seen = std::collections::HashSet::new();
        let mut out = vec![];
        for p in pins {
            match folder_number(&p).map(|n| self.start_folders.iter_mut().find(|f| f.id == n)) {
                Some(None) => {}
                Some(Some(f)) => {
                    f.apps.retain(|a| folder_number(a).is_none() && seen.insert(a.clone()));
                    if f.group || f.apps.len() >= 2 {
                        out.push(p);
                    } else {
                        out.append(&mut f.apps);
                    }
                }
                None => {
                    if seen.insert(p.clone()) {
                        out.push(p);
                    }
                }
            }
        }
        let used: Vec<u32> = out.iter().filter_map(|p| folder_number(p)).collect();
        self.start_folders.retain(|f| used.contains(&f.id));
        self.start_pins = Some(out);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    /// Their list opens from the bell beside the clock instead, as in Windows.
    pub notes_aside: bool,
    pub calendar: bool,
    /// Buttons at the top: notes and reminders, the maps, all windows down and back.
    pub planner: bool,
    pub maps: bool,
    pub desktop: bool,
    pub focus_minutes: i64,
    pub alarm: AlarmDial,
    /// The words of the song under it. They are looked up on the internet, so only if the user wants it.
    pub lyrics: bool,
    /// A heart that presses the one in the window of the player.
    pub heart: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
    /// The user's own key for the API of IQAir; without it nothing is asked about the air.
    pub air_key: String,
    /// The air is on the weather island too, not only in its panel.
    pub air_bar: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    /// Whose maps open in a window.
    pub maps: Maps,
    pub files: bool,
    pub recent: bool,
    /// What was found with the search is remembered on this computer.
    pub history: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    /// They are told at all; otherwise they only wait in the list.
    pub in_pill: bool,
    /// Without the banners of Windows: one notification is told once.
    pub alone: bool,
    pub place: AlertPlace,
    /// Where they were told before their list went to the clock, and they with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_was: Option<AlertPlace>,
    /// Of old: in the corner instead of on the island.
    #[serde(skip_serializing)]
    pub apart: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// An island that was just hidden can be brought back for a moment.
    pub hiding: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    /// Login codes are not written to the disk.
    pub forget_codes: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            picture: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            snip: true,
            snip_window: true,
            clock: Clock::Auto,
            date_below: false,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
            auto_update: false,
            settings_x: -1.0,
            settings_y: -1.0,
            settings_big: false,
            settings_nav: SettingsNav::List,
            shake_pointer: true,
            shake: Shake::Glass,
            shake_size: 3.0,
            hints: true,
            file_menu: true,
            unfolded: vec![],
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            paint: String::new(),
            paint_amount: 0.6,
            paint_islands: true,
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            liquid: Liquid::default(),
            air: Air::Normal,
            roundness: Roundness::Soft,
            radius: None,
            shadow: Shadow::Soft,
            appear: Appear::Ios,
            appear_small: Appear::Ios,
            hover: Hover::Magnify,
            roll: Roll::Ribbon,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            stand: Stand::Islands,
            order: vec![Disk, Memory, Cpu, Weather, Layout, Status, Clock, Pill, Apps, Ai],
            docks: vec![],
            stood: vec![],
            docks_over: false,
            tucks: vec![],
            homes: vec![],
            joined: vec![],
            apps_wide: 0,
            apps_fit: AppsFit::Grow,
            breaks: vec![],
            tray_inside: false,
            mic: true,
            open_here: true,
            all_screens: true,
            screens_off: vec![],
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            dynamic: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            pill: PillSize::Short,
            pill_latest: false,
            icon_only: vec![Games, Clean, Calculator, Snip, Maps],
            apps_most: 0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            gauges: Gauges::default(),
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            tray_apart: vec![],
            start_seen: vec![],
            start_folders: vec![],
            start_list: false,
            start_size: StartSize::Normal,
            start_place: StartPlace::Bottom,
            start_sign: StartSign::Strait,
            start_look: SignLook::default(),
            start_w: 0.0,
            start_h: 0.0,
            resources_w: 0.0,
            resources_h: 0.0,
            weather_w: 0.0,
            weather_h: 0.0,
            air_w: 0.0,
            air_h: 0.0,
            all_tiles: false,
            start_folded: false,
            start_fold_rows: 2,
            charge_name: false,
            clip_name: false,
            clip_mask: false,
            bell_aside: false,
            layout_told: true,
            count_icon: true,
            charge_icon: true,
            charge_percent: true,
            charge_color: false,
            charge_style: ChargeStyle::Battery,
            layout_letters: LayoutLetters::Three,
            layout_flag: false,
            layout_latin: false,
        }
    }
}
impl Config {
    /// Put the list of notifications by the clock or back into the home panel. What is told as it comes goes with it,
    /// and returns to where it was before.
    pub fn notes_to(&mut self, clock: bool) {
        if self.home.notes_aside == clock {
            return;
        }
        self.home.notes_aside = clock;
        if clock {
            self.alerts.place_was = Some(std::mem::replace(&mut self.alerts.place, AlertPlace::Clock));
            return;
        }
        self.home.notifications = true;
        let was = self.alerts.place_was.take().unwrap_or_default();
        if self.alerts.place == AlertPlace::Clock {
            self.alerts.place = was;
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            media: true,
            timer: true,
            stash: true,
            todo: true,
            notifications: true,
            notes_aside: false,
            calendar: true,
            planner: true,
            maps: true,
            desktop: true,
            focus_minutes: 25,
            alarm: AlarmDial::Wheels,
            lyrics: false,
            heart: true,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius, air_key: String::new(), air_bar: true }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, maps: Maps::Yandex, files: true, recent: false, history: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            in_pill: true,
            alone: false,
            place: AlertPlace::Above,
            place_was: None,
            apart: false,
            codes: true,
            seconds: 6,
            agents: Agents::Off,
            shots: true,
            hiding: true,
            muted: vec![],
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, forget_codes: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            profiles: section(&t, "profiles"),
            shortcuts: section(&t, "shortcuts"),
            cleaning: section(&t, "cleaning"),
            library: section(&t, "library"),
        };
        // Saved before icons had ways to answer the pointer: magnifying switched off meant only the light.
        if !c.bar.magnify && t.get("look").and_then(|l| l.get("hover")).is_none() {
            c.look.hover = Hover::Glow;
        }
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        seen.clear();
        self.bar.docks.retain(|d| seen.insert(d.island));
        for d in &mut self.bar.docks {
            d.at = if d.at.is_finite() { d.at.clamp(0.0, 1.0) } else { 0.5 };
        }
        self.bar.gather();
        // An edge that has nothing any more has nothing to hide either.
        let nooks = self.bar.nooks(&self.bar.order);
        self.bar.tucks.retain(|t| nooks.contains(&t.nook()));
        seen.clear();
        self.bar.homes.retain(|h| !h.screen.is_empty() && seen.insert(h.island));
        for (must, at) in [(Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.with_clock();
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.look.liquid.repair();
        self.look.repair_radius();
        self.look.repair_paint();
        self.general.shake_size = if self.general.shake_size.is_finite() { (self.general.shake_size.clamp(1.5, 5.0) * 4.0).round() / 4.0 } else { 3.0 };
        self.shortcuts.repair();
        self.profiles.repair();
        // Magnifying is one of the ways icons answer the pointer now; the old switch follows it.
        self.bar.magnify = self.look.hover.follows();
        self.bar.start_fold_rows = self.bar.start_fold_rows.clamp(1, 4);
        if self.bar.apps_most > 0 {
            self.bar.apps_most = self.bar.apps_most.clamp(4, 40);
        }
        // Without a number of their own the programs take the room there is, and no island makes way for them.
        self.bar.apps_wide = if self.bar.apps_most > 0 { self.bar.apps_wide.min(40) } else { 0 };
        let mut seen = std::collections::HashSet::new();
        self.bar.breaks.retain(|b| seen.insert(b.clone()));
        // Nothing is a part of two, nor a part and a host at once.
        let mut there: Vec<Joined> = vec![];
        for j in std::mem::take(&mut self.bar.joined) {
            let fits = j.host != Island::Apps && j.part != Island::Apps && (Bar::rank(j.part) == 0 || Bar::rank(j.host) > Bar::rank(j.part));
            if fits && j.host != j.part && !there.iter().any(|t| t.part == j.part || t.part == j.host || t.host == j.part) {
                there.push(j);
            }
        }
        self.bar.joined = there;
        // One island or four, never both.
        if self.bar.merged() {
            self.bar.order.retain(|i| !Gauges::PARTS.contains(i));
        }
        if std::mem::take(&mut self.alerts.apart) {
            self.alerts.place = AlertPlace::Corner;
        }
        if std::mem::take(&mut self.bar.clip_name) {
            self.bar.icon_only.push(Island::Clip);
        }
        // Its name says no more than its icon, so it comes without.
        if !self.bar.order.contains(&Island::Maps) {
            self.bar.icon_only.push(Island::Maps);
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.icon_only.retain(|i| seen.insert(*i));
        self.bar.start_look.mend();
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        for v in [
            &mut self.bar.start_w,
            &mut self.bar.start_h,
            &mut self.bar.resources_w,
            &mut self.bar.resources_h,
            &mut self.bar.weather_w,
            &mut self.bar.weather_h,
            &mut self.bar.air_w,
            &mut self.bar.air_h,
        ] {
            *v = if v.is_finite() && *v >= 200.0 { v.min(4000.0).round() } else { 0.0 };
        }
        let w = &mut self.library.shelf_w;
        *w = if w.is_finite() { w.clamp(140.0, 900.0).round() } else { Library::SHELF };
        // Both or neither: a window half in the middle has no place.
        let (x, y) = (&mut self.general.settings_x, &mut self.general.settings_y);
        if x.is_finite() && y.is_finite() && *x >= 0.0 && *y >= 0.0 {
            (*x, *y) = (x.min(1.0), y.min(1.0));
        } else {
            (*x, *y) = (-1.0, -1.0);
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.bar.tidy_tray();
        self.bar.tidy_start();
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    /// Whether an island has text beside its icon; `None` for those that are not an icon with a text.
    pub fn worded(&self, i: Island) -> Option<bool> {
        match i {
            Island::Pill | Island::Apps | Island::Status | Island::Clock | Island::Wallpaper | Island::Shelf | Island::Timer | Island::Alarm => None,
            _ if i.tray() => None,
            // Its rings are its icon, and have a choice of their own among the AI limits.
            Island::Ai => Some(self.ai.detail != Detail::Rings),
            _ => Some(!self.bar.icon_only.contains(&i)),
        }
    }
    pub fn word(&mut self, i: Island, on: bool) {
        if self.worded(i).is_none_or(|w| w == on) {
            return;
        }
        match i {
            Island::Ai => self.ai.detail = if on { Detail::Numbers } else { Detail::Rings },
            _ if on => self.bar.icon_only.retain(|x| *x != i),
            _ => self.bar.icon_only.push(i),
        }
    }
    /// What is in the file, or nothing when there is none or it cannot be read as settings.
    pub fn kept(path: &Path) -> Option<Config> {
        let t = crate::store::read(path)?;
        t.parse::<toml::Table>().ok().map(|_| Config::parse(&t))
    }
    /// Everything as Smooth comes, but for what the user brought into it: names, places, accounts, pins, games and
    /// saved looks. Whether it asks for new versions stays too: a build of one's own must not be replaced by a reset.
    pub fn fresh(&self) -> Config {
        let was = self.clone();
        let mut c = Config::default();
        let (g, w) = (&mut c.general, was.general);
        (g.language, g.name, g.picture, g.welcomed, g.updates, g.auto_update) = (w.language, w.name, w.picture, w.welcomed, w.updates, w.auto_update);
        (g.settings_x, g.settings_y, g.settings_big) = (w.settings_x, w.settings_y, w.settings_big);
        (c.look.liquid.saved, c.look.liquid.names) = (was.look.liquid.saved, was.look.liquid.names);
        let (b, w) = (&mut c.bar, was.bar);
        (b.pins, b.hidden_apps, b.icons, b.tray_pins, b.breaks) = (w.pins, w.hidden_apps, w.icons, w.tray_pins, w.breaks);
        (b.start_pins, b.start_seen, b.start_folders) = (w.start_pins, w.start_seen, w.start_folders);
        (c.weather.town, c.weather.air_key) = (was.weather.town, was.weather.air_key);
        c.games.exes = was.games.exes;
        (c.feeds.github, c.feeds.calendars) = (was.feeds.github, was.feeds.calendars);
        (c.ai.sources, c.ai.accounts) = (was.ai.sources, was.ai.accounts);
        c.profiles.saved = was.profiles.saved;
        let (l, w) = (&mut c.library, was.library);
        (l.pinned, l.hidden, l.own, l.covers) = (w.pinned, w.hidden, w.own, w.covers);
        c.repair();
        c
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notifications_go_to_the_clock_and_come_back_as_they_were() {
        for place in [AlertPlace::Island, AlertPlace::Corner, AlertPlace::Above] {
            let mut c = Config::default();
            c.alerts.place = place;
            let was = c.clone();
            c.notes_to(true);
            c.notes_to(true);
            assert!(c.home.notes_aside && c.alerts.place == AlertPlace::Clock);
            let back: Config = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
            assert_eq!(back, c, "it is the same after a restart");
            c.notes_to(false);
            assert_eq!(c, was);
        }
        // Told somewhere else since: that stays.
        let mut c = Config::default();
        c.notes_to(true);
        c.alerts.place = AlertPlace::Corner;
        c.notes_to(false);
        assert_eq!(c.alerts.place, AlertPlace::Corner);
    }
    #[test]
    fn islands_are_an_icon_or_have_words() {
        let mut c = Config::default();
        for i in Island::ALL.iter().copied() {
            let Some(was) = c.worded(i) else { continue };
            for on in [!was, !was, was] {
                c.word(i, on);
                assert_eq!(c.worded(i), Some(on), "{i:?}");
            }
        }
        assert!(!c.bar.order.contains(&Island::Calculator) && !c.bar.order.contains(&Island::Snip), "off until asked for");
        c.word(Island::Pill, false);
        assert_eq!(c.worded(Island::Pill), None);
    }
    #[test]
    fn windows_make_room_for_islands_at_other_edges() {
        let mut b = Bar { order: vec![Island::Weather, Island::Charge, Island::Apps, Island::Pill], ..Bar::default() };
        let held = |b: &Bar| b.held(&b.order, &b.tucked_on("a"));
        assert!(held(&b).is_empty(), "nothing is apart from the bar");
        b.put(Island::Weather, Rim::Left, 0.5);
        b.put(Island::Charge, b.edge.into(), 0.0);
        b.put(Island::Pill, Rim::Right, 0.5);
        // The bar's own edge has a strip already, and one that is off takes nothing.
        b.put(Island::Games, Rim::Top, 0.5);
        assert_eq!(held(&b), [Rim::Left]);
        assert!(b.held(&[Island::Apps], &[]).is_empty(), "nor does one on another screen");
        let left = Nook { rim: Rim::Left, part: Stretch::Middle };
        b.tuck("b", &[], left, true);
        assert_eq!(held(&b), [Rim::Left]);
        b.tuck("a", &[], left, true);
        assert!(held(&b).is_empty());
        b.tuck("a", &[], left, false);
        b.docks_over = true;
        assert!(held(&b).is_empty());
        (b.docks_over, b.hide) = (false, Hide::Always);
        assert!(held(&b).is_empty());
    }
    #[test]
    fn the_air_goes_beside_the_weather_and_back() {
        let mut b = Bar { order: vec![Island::Tray, Island::Weather, Island::Apps], ..Bar::default() };
        b.split_air(true);
        b.split_air(true);
        assert_eq!(b.order, [Island::Tray, Island::Weather, Island::Air, Island::Apps]);
        b.split_air(false);
        assert_eq!(b.order, [Island::Tray, Island::Weather, Island::Apps]);
    }
    #[test]
    fn a_profile_goes_to_another_computer_and_back() {
        let mut c = Config::default();
        c.general.name = "Ann".into();
        c.weather.air_key = "secret".into();
        (c.look.tint, c.look.roundness) = (0.4, Roundness::Capsule);
        c.look.liquid.apply(LiquidPreset::Frosted);
        c.bar.put(Island::Weather, Rim::Left, 0.2);
        c.repair();
        Profiles::add(&mut c);
        c.profiles.saved[0].name = "Night".into();
        let whole = c.profiles.saved[0].clone();
        let text = Profiles::export(&c.profiles.saved);
        assert!(!text.contains("secret") && !text.contains("Ann"), "nothing of the user goes along");
        assert_eq!(Profiles::import(&text), std::slice::from_ref(&whole));

        // On the other computer it is there, but not on until it is chosen.
        let mut d = Config::default();
        assert_eq!(Profiles::take(&mut d, Profiles::import(&text)), (vec!["Night".into()], false));
        assert!(d.profiles.on.is_none() && d.look.tint == Look::default().tint);
        Profiles::wear(&mut d, 0);
        assert_eq!((d.look.tint, d.look.roundness, &d.bar.docks), (0.4, Roundness::Capsule, &c.bar.docks));
        // The same once more is none; another of the same name gets a number; the fifth has no room.
        assert_eq!(Profiles::take(&mut d, vec![whole.clone()]), (vec![], false));
        let other = |tint| Profile { look: Some(Look { tint, ..Default::default() }), name: "Night".into(), ..Default::default() };
        assert_eq!(Profiles::take(&mut d, vec![other(0.5), other(0.6), other(0.7), other(0.8)]), (vec!["Night 2".into(), "Night 3".into(), "Night 4".into()], true));

        // A part that it is not to change stays at home.
        c.profiles.saved[0].change(Part::Bar, false, &Config::default());
        let sent = Profiles::import(&Profiles::export(&c.profiles.saved));
        assert!(sent[0].bar.is_none() && sent[0].has(Part::Look) && sent[0].without.is_empty());
    }
    #[test]
    fn a_strange_file_brings_no_harm() {
        for bad in ["", "nonsense", "tint = 1", "[look]\ntint = 0.5", "glide_island_profiles = 1", "glide_island_profiles = 1\nprofile = 3", "glide_island_profiles = 1\n[[profile]]\nname = \"empty\""]
        {
            assert_eq!(Profiles::import(bad), [], "{bad}");
        }
        let text = "\u{feff}glide_island_profiles = 9\n[[profile]]\nname = \"  A name much longer than any tab has room for \"\nlook = { tint = 99.0, paint = \"rubbish\", new_thing = 1 }\nbar = { stand = \"flying\" }\nlayout = { flag = true }\n";
        let got = Profiles::import(text);
        assert_eq!(got.len(), 1);
        assert!(got[0].name.chars().count() <= 24 && got[0].bar.is_none() && got[0].layout.as_ref().unwrap().flag);
        let l = got[0].look.as_ref().unwrap();
        assert!(l.tint <= 1.0 && l.paint.is_empty());
        assert_eq!(Profiles::import(&format!("glide_island_profiles = 1\n{}", "[[profile]]\nlayout = {}\n".repeat(50))).len(), Profiles::MOST);
    }
    #[test]
    fn a_reset_keeps_what_is_the_users_and_can_be_undone() {
        let mut c = Config::default();
        c.general.updates = false;
        c.general.welcomed = true;
        c.general.name = "Ann".into();
        c.general.picture = r"C:\ann.png".into();
        c.general.size = Size::Larger;
        c.look.tint = 0.4;
        c.weather.air_key = "key".into();
        c.bar.pins = Some(vec!["a.exe".into()]);
        c.bar.put(Island::Weather, Rim::Left, 0.2);
        c.library.hidden = vec!["steam://rungameid/1".into()];
        Profiles::add(&mut c);
        c.repair();
        let f = c.fresh();
        assert!(!f.general.updates && f.general.welcomed, "a build of one's own is not replaced");
        assert_eq!((f.general.name.as_str(), f.general.picture.as_str(), f.weather.air_key.as_str()), ("Ann", r"C:\ann.png", "key"));
        assert_eq!((&f.bar.pins, &f.library.hidden, &f.profiles.saved), (&c.bar.pins, &c.library.hidden, &c.profiles.saved));
        assert_eq!((f.general.size, f.look.tint, f.profiles.on), (Size::Normal, Look::default().tint, None));
        assert!(f.bar.docks.is_empty());
        assert_eq!(f.fresh(), f, "nothing is left to reset");

        let path = std::env::temp_dir().join(format!("smooth-reset-{}.toml", std::process::id()));
        c.save(&path).unwrap();
        assert_eq!(Config::kept(&path), Some(c));
        std::fs::write(&path, "= broken").unwrap();
        assert_eq!(Config::kept(&path), None, "a broken copy must not pass for the defaults");
        std::fs::remove_file(&path).unwrap();
    }
    #[test]
    fn edges_are_put_away_one_by_one() {
        let mut c = Config::default();
        assert!(c.bar.pinned() && c.bar.tucks.is_empty(), "everything is there from the start");
        let (row, left) = (c.bar.row(), Nook { rim: Rim::Left, part: Stretch::Start });
        let screens = ["a".to_string(), "b".to_string()];
        c.bar.put(Island::Weather, Rim::Left, 0.2);
        assert_eq!(c.bar.rims(), [Rim::Bottom, Rim::Left]);
        c.bar.tuck("a", &screens, left, true);
        c.repair();
        assert_eq!((c.bar.tucked_on("a"), c.bar.tucked_on("b")), (vec![left], vec![]));
        // Any that is away comes back first.
        c.bar.tuck_all();
        assert!(c.bar.tucks.is_empty());
        c.bar.tuck_all();
        assert_eq!(c.bar.tucked_on("b"), [row, left]);
        // Back on one screen, it stays away on the other.
        c.bar.tuck("a", &screens, left, false);
        assert_eq!((c.bar.tucked_on("a"), c.bar.tucked_on("b")), (vec![row], vec![row, left]));
        assert!(!c.bar.pinned());
        c.bar.undock(Island::Weather);
        c.repair();
        assert_eq!(c.bar.tucked_on("b"), [row], "nothing is left at the left");
        c.bar.pin(true);
        assert!(c.bar.pinned());
        c.bar.pin(false);
        assert!(!c.bar.pinned() && c.bar.hide == Hide::Covered);
    }

    #[test]
    fn every_corner_is_a_place_of_its_own() {
        let mut b = Bar { order: vec![Island::Weather, Island::Clip, Island::Cpu, Island::Pill], ..Default::default() };
        b.put(Island::Weather, Rim::Top, 0.0);
        b.put(Island::Clip, Rim::Top, 1.0);
        b.put(Island::Cpu, Rim::Bottom, 0.2);
        let at = |rim, part| Nook { rim, part };
        assert_eq!(b.nooks(&b.order), [at(Rim::Bottom, Stretch::Start), at(Rim::Bottom, Stretch::Middle), at(Rim::Top, Stretch::Start), at(Rim::Top, Stretch::End)]);
        assert_eq!(b.nooks(&[Island::Pill]), [b.row()]);
        // Near the middle it comes and goes with what is in the middle.
        for (x, part) in [(0.3, Stretch::Start), (0.45, Stretch::Middle), (0.6, Stretch::Middle), (0.75, Stretch::End)] {
            b.put(Island::Cpu, Rim::Bottom, x);
            assert_eq!(b.nook(Island::Cpu), at(Rim::Bottom, part));
        }
    }
    #[test]
    fn an_island_lives_on_one_screen() {
        let mut c = Config::default();
        c.bar.house(Island::Weather, Some("a"));
        c.bar.house(Island::Weather, Some("b"));
        c.bar.house(Island::Pill, Some("b"));
        c.repair();
        assert_eq!((c.bar.home(Island::Weather), c.bar.home(Island::Pill)), (Some("b"), Some("b")));
        let t = toml::to_string_pretty(&c).unwrap();
        assert_eq!(Config::parse(&t).bar.homes, c.bar.homes);
        c.bar.order = vec![Island::Weather, Island::Pill];
        let screens = ["a".to_string(), "b".to_string()];
        assert_eq!(c.bar.order_on("a", &screens, true), [Island::Pill], "the pill is on every screen while the bar is doubled");
        assert_eq!(c.bar.order_on("b", &screens, true).len(), 2);
        assert_eq!(c.bar.order_on("a", &screens[..1], true).len(), 2, "not lost with its screen");
        // Not doubled: each island is there once, wherever it was put.
        c.bar.all_screens = false;
        c.bar.order.push(Island::Status);
        assert_eq!(c.bar.order_on("a", &screens, true), [Island::Status]);
        assert_eq!(c.bar.order_on("b", &screens, false), [Island::Weather, Island::Pill]);
        c.bar.house(Island::Pill, None);
        c.bar.house(Island::Weather, None);
        assert!(c.bar.homes.is_empty());
    }

    #[test]
    fn resources_merge_and_split() {
        let mut b = Bar { order: vec![Island::Disk, Island::Memory, Island::Cpu, Island::Weather, Island::Status], ..Default::default() };
        b.merge_gauges();
        assert_eq!(b.order, vec![Island::System, Island::Weather, Island::Status]);
        assert!(b.gauges.cpu && b.gauges.memory && b.gauges.disk && !b.gauges.network);
        b.gauges.flip(Island::Disk);
        // The last part shown can be switched off as well, and on again.
        let mut g = Gauges { cpu: true, memory: false, disk: false, network: false, ..Default::default() };
        g.flip(Island::Cpu);
        assert_eq!(g.shown().count(), 0);
        g.flip(Island::Network);
        assert!(!g.cpu && g.network);
        b.split_gauges();
        assert_eq!(b.order, vec![Island::Cpu, Island::Memory, Island::Weather, Island::Status]);
        let mut c = Config::default();
        c.bar.order.push(Island::System);
        c.repair();
        assert!(!c.bar.order.iter().any(|i| Gauges::PARTS.contains(i)));
    }
    #[test]
    fn folders_of_start_survive_saving_and_fall_apart_when_one_is_left() {
        let mut c = Config::default();
        c.bar.start_pins = Some(["a", "b", "c", "d"].map(String::from).to_vec());
        let key = c.bar.new_folder(vec!["c".into(), "b".into()], "Work").unwrap();
        c.repair();
        assert_eq!(c.bar.start_pins.as_deref().unwrap(), ["a", key.as_str(), "d"]);
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved.bar.folder(&key).unwrap().apps, ["c", "b"]);
        assert_eq!(saved.bar.folder_of("b").as_deref(), Some(key.as_str()));
        // Taking one out leaves one: then it is no folder any more.
        c.bar.folder_mut(&key).unwrap().apps.retain(|a| a != "c");
        c.repair();
        assert_eq!(c.bar.start_pins.as_deref().unwrap(), ["a", "b", "d"]);
        assert!(c.bar.start_folders.is_empty());
    }
    #[test]
    fn groups_of_start_take_apps_in_and_give_them_back() {
        let mut c = Config::default();
        c.bar.start_pins = Some(["a", "b", "c", "d"].map(String::from).to_vec());
        let one = c.bar.new_group("Work").unwrap();
        let two = c.bar.new_group("Play").unwrap();
        c.repair();
        assert_eq!(c.bar.start_pins.as_deref().unwrap(), [one.as_str(), &two, "a", "b", "c", "d"], "an empty one stays");
        c.bar.into_group("b", &one);
        c.bar.into_group("c", &one);
        c.bar.into_group("b", &two);
        c.bar.into_group(&one, &two);
        c.repair();
        assert_eq!((c.bar.folder(&one).unwrap().apps.clone(), c.bar.folder(&two).unwrap().apps.clone()), (vec!["c".to_string()], vec!["b".to_string()]));
        assert_eq!(c.bar.loose_pins(), ["a", "d"]);
        c.bar.move_group(&two, &one);
        c.bar.folder_mut(&two).unwrap().color = 3;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved.bar.groups().iter().map(|g| (g.1.name.as_str(), g.1.color)).collect::<Vec<_>>(), [("Play", 3), ("Work", 0)]);
        for _ in 0..20 {
            c.bar.new_group("");
        }
        assert_eq!(c.bar.groups().len(), Bar::GROUPS_MOST);
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }
    #[test]
    fn only_the_ways_that_follow_the_pointer_reach_above_the_bar() {
        for h in Hover::ALL {
            let mut c = Config::default();
            c.look.hover = h;
            let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
            assert_eq!(saved.look.hover, h);
            assert_eq!(saved.bar.magnify, h == Hover::Magnify, "{h:?}");
        }
    }
    #[test]
    fn islands_go_into_others_and_come_out() {
        use Island::*;
        let mut b = Bar { order: vec![Cpu, Weather, Air, Clip, Pill], ..Default::default() };
        b.join(Weather, Air, false);
        b.join(Cpu, Weather, false);
        assert_eq!(b.parts(Cpu), [Weather, Air], "with all that was in it");
        assert_eq!((b.host(Air), b.host(Weather), b.host(Cpu)), (Some(Cpu), Some(Cpu), None));
        b.join(Air, Clip, false);
        assert_eq!(b.host(Clip), Some(Cpu), "onto a part: into the whole");
        b.part_with(Weather);
        assert_eq!(b.parts(Cpu), [Air, Clip]);
        b.order.retain(|i| *i != Cpu);
        assert_eq!((b.host(Air), b.host(Clip)), (None, None), "its host is gone, so it stands by itself");
        b.join(Clip, Clip, false);
        let c = Config::parse("[bar]\norder = [\"cpu\", \"air\", \"clip\"]\njoined = [{ host = \"cpu\", part = \"air\" }, { host = \"air\", part = \"cpu\" }, { host = \"cpu\", part = \"cpu\" }]");
        assert_eq!(c.bar.joined, [Joined { host: Cpu, part: Air, before: false }]);
    }
    #[test]
    fn any_island_goes_into_any_other_but_the_programs() {
        use Island::*;
        let mut b = Bar { order: vec![Weather, Cpu, Status, Apps, Pill, Layout], ..Default::default() };
        b.put(Weather, Rim::Left, 0.2);
        b.put(Status, Rim::Bottom, 0.9);
        b.join(Weather, Apps, false);
        b.join(Apps, Weather, false);
        assert!(b.joined.is_empty());
        // The one with the clock takes the weather in, and stands where that stood.
        b.join(Weather, Status, false);
        assert_eq!((b.members(Status), b.host(Weather), b.host(Status)), (vec![Weather, Status], Some(Status), None));
        assert_eq!((b.dock(Status).map(|d| (d.rim, d.at)), b.dock(Weather)), (Some((Rim::Left, 0.2)), None));
        assert!(b.upright(Weather) && b.rim(Weather) == Rim::Left);
        b.join(Status, Cpu, true);
        b.join(Weather, Layout, false);
        assert_eq!(b.members(Status), [Cpu, Weather, Status, Layout], "from the left to the right");
        // And the pill takes all of that, in the same order.
        b.join(Status, Pill, true);
        assert_eq!(b.members(Pill), [Pill, Cpu, Weather, Status, Layout]);
        assert_eq!((b.host(Status), b.rim(Status)), (Some(Pill), Rim::Left));
        assert!(!b.upright(Status), "the pill never stands upright, nor what is in it");
        b.part_with(Status);
        assert_eq!((b.members(Pill), b.members(Status)), (vec![Pill, Cpu, Weather, Layout], vec![Status]));
        let mut c = Config { bar: b, ..Default::default() };
        c.bar.joined.push(Joined { host: Weather, part: Pill, before: false });
        c.bar.joined.push(Joined { host: Apps, part: Air, before: false });
        c.repair();
        assert_eq!(c.bar.members(Pill), [Pill, Cpu, Weather, Layout], "what cannot be is dropped");
        let again = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(again.bar.joined, c.bar.joined);
    }
    #[test]
    fn ways_that_were_dropped_fold_into_their_look_alikes_and_keep_the_rest_of_the_look() {
        let old = |key: &str, value: &str| Config::parse(&format!("[look]\nair = \"airy\"\nshadow = \"crisp\"\n{key} = \"{value}\""));
        for (value, now) in [("spring", Appear::Spring), ("steam", Appear::Fade), ("lamp", Appear::Lamp), ("slide", Appear::Slide)] {
            let c = old("appear", value);
            assert_eq!((c.look.appear, c.look.air, c.look.shadow), (now, Air::Airy, Shadow::Crisp), "{value}");
        }
        for (value, now) in [("parabolic", Hover::Magnify), ("wave", Hover::Magnify), ("swell", Hover::Magnify), ("hop", Hover::Lift), ("sway", Hover::Sway)] {
            let c = old("hover", value);
            assert_eq!((c.look.hover, c.look.air), (now, Air::Airy), "{value}");
        }
        for (value, now) in [("wave", Roll::Ribbon), ("spring", Roll::Ribbon), ("drum", Roll::Drum)] {
            let c = old("roll", value);
            assert_eq!((c.look.roll, c.look.air), (now, Air::Airy), "{value}");
        }
        for (value, now) in [("less", Roundness::Sharp), ("normal", Roundness::Soft), ("more", Roundness::Round), ("capsule", Roundness::Capsule)] {
            let c = old("roundness", value);
            assert_eq!((c.look.roundness, c.look.air), (now, Air::Airy), "{value}");
        }
    }
    #[test]
    fn every_roundness_is_rounder_than_the_one_before() {
        let panels: Vec<f32> = Roundness::ALL.iter().map(|r| r.panel().unwrap_or(f32::MAX)).collect();
        assert!(panels.windows(2).all(|w| w[0] < w[1]), "{panels:?}");
        let factors: Vec<f32> = Roundness::ALL.iter().map(|r| r.factor()).collect();
        assert!(factors.windows(2).all(|w| w[0] < w[1]), "{factors:?}");
    }

    #[test]
    fn a_radius_set_by_hand_goes_over_the_preset_in_whole_steps() {
        let mut c = Config::default();
        assert_eq!((c.look.radius, c.look.panel_radius(), c.look.round()), (None, Some(24.0), Roundness::Soft.factor()));
        // Not written while the preset says.
        assert!(!toml::to_string_pretty(&c).unwrap().contains("radius"));
        c.look.roundness = Roundness::Capsule;
        c.look.radius = Some(19.3);
        c.repair();
        assert_eq!((c.look.radius, c.look.panel_radius()), (Some(20.0), Some(20.0)));
        assert!((c.look.round() - 20.0 / 28.0).abs() < 1e-6);
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((back.look.radius, back.look.roundness, back.look.shadow), (Some(20.0), Roundness::Capsule, c.look.shadow));
        assert_eq!((Look::radius_at(0.0), Look::radius_at(0.5), Look::radius_at(1.0)), (Look::RADIUS_LEAST, 20.0, Look::RADIUS_MOST));
        assert_eq!(Look::radius_at(Look::radius_share(16.0)), 16.0);
        for (hand, now) in [(-5.0, Some(Look::RADIUS_LEAST)), (90.0, Some(Look::RADIUS_MOST)), (f32::NAN, None)] {
            c.look.radius = Some(hand);
            c.repair();
            assert_eq!(c.look.radius, now, "{hand}");
        }
        // The resources panel keeps a size it was dragged to; nonsense goes back to its own size.
        (c.bar.resources_w, c.bar.resources_h) = (720.4, f32::INFINITY);
        c.repair();
        assert_eq!((c.bar.resources_w, c.bar.resources_h), (720.0, 0.0));
        // Programs with windows come first in the small task manager unless told otherwise, also in old configs.
        assert!(c.bar.gauges.open_first && Config::parse("[bar.gauges]\ncpu = false\n").bar.gauges.open_first);
    }
    #[test]
    fn the_shaken_pointer_grows_by_a_sane_amount() {
        let mut c = Config::default();
        assert!(c.general.shake_pointer && c.general.shake_size == 3.0);
        assert!(Config::parse("[general]\nupdates = false\n").general.shake_pointer, "on in configs from before it");
        assert_eq!(Config::parse("[general]\nshake_pointer = true\n").general.shake, Shake::Glass, "a glass in configs from before it");
        for (hand, now) in [(9.0, 5.0), (0.2, 1.5), (f32::NAN, 3.0), (2.6, 2.5)] {
            c.general.shake_size = hand;
            c.repair();
            assert_eq!(c.general.shake_size, now, "{hand}");
        }
    }
    #[test]
    fn own_shortcuts_survive_a_slip_typed_by_hand() {
        use crate::shortcut::Action;
        let c = Config::parse("[shortcuts]\nhome = \"Win+Alt+Ж\"\nclock = \"ctrl+shift+f9\"\nweather = 5\nsettings = \"\"\n");
        assert_eq!(c.shortcuts.get(Action::Home), Action::Home.default_keys(), "a slip goes back to its default");
        assert_eq!(c.shortcuts.get(Action::Clock).map(|k| k.text()), Some("Ctrl+Shift+F9".into()));
        assert_eq!(c.shortcuts.get(Action::Weather), Action::Weather.default_keys(), "not text: the rest stays");
        assert_eq!(c.shortcuts.get(Action::Settings), None, "empty is none");
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(back.shortcuts, c.shortcuts);
        assert!(!toml::to_string_pretty(&Config::default()).unwrap().contains("[shortcuts]\nhome"));
    }
    #[test]
    fn painted_glass_keeps_a_colour_it_can_use_and_an_amount_in_range() {
        let mut c = Config::default();
        assert_eq!((c.look.paint.as_str(), c.look.paint_amount, c.look.paint_islands), ("", 0.6, true));
        // A config from before painting keeps the rest of its look.
        let old = Config::parse("[look]\ntint = 0.8\nroundness = \"capsule\"\n");
        assert_eq!((old.look.paint.as_str(), old.look.tint, old.look.roundness), ("", 0.8, Roundness::Capsule));
        for (hand, kept) in [("accent", "accent"), ("windows", "windows"), ("#1E90FF", "#1E90FF"), ("blue", ""), ("#12345", "")] {
            c.look.paint = hand.into();
            c.repair();
            assert_eq!(c.look.paint, kept, "{hand}");
        }
        for (hand, now) in [(1.7, 1.0), (-0.2, 0.0), (f32::NAN, 0.6), (0.35, 0.35)] {
            c.look.paint_amount = hand;
            c.repair();
            assert_eq!(c.look.paint_amount, now, "{hand}");
        }
        c.look.paint = "#ff8800".into();
        c.look.paint_islands = false;
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((back.look.paint.as_str(), back.look.paint_amount, back.look.paint_islands), ("#ff8800", 0.35, false));
    }
    #[test]
    fn the_place_of_the_settings_window_survives_hand_edits() {
        let mut c = Config::default();
        assert!(c.general.settings_x < 0.0 && !c.general.settings_big);
        // A config from before the window could move keeps it in the middle.
        let old = Config::parse("[general]\nupdates = false\n");
        assert!(old.general.settings_x < 0.0 && old.general.settings_y < 0.0 && !old.general.updates);
        assert!(!old.general.auto_update, "who turned the search for versions off gets none by itself");
        for (x, y, want) in [(0.25, 0.75, (0.25, 0.75)), (3.0, 0.5, (1.0, 0.5)), (0.5, -2.0, (-1.0, -1.0)), (f32::NAN, 0.5, (-1.0, -1.0))] {
            (c.general.settings_x, c.general.settings_y) = (x, y);
            c.repair();
            assert_eq!((c.general.settings_x, c.general.settings_y), want, "{x} {y}");
        }
        c.general.settings_big = true;
        let back = Config::parse(&toml::to_string(&c).unwrap());
        assert!(back.general.settings_big);
    }
    #[test]
    fn the_way_around_the_settings_is_kept_and_an_unknown_one_is_the_list() {
        assert_eq!(Config::parse("[general]\nname = \"Ola\"\n").general.settings_nav, SettingsNav::List);
        let mut c = Config::default();
        c.general.settings_nav = SettingsNav::Tiles;
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).general.settings_nav, SettingsNav::Tiles);
        let odd = Config::parse("[general]\nname = \"Ola\"\nsettings_nav = \"wheel\"\n");
        assert_eq!((odd.general.settings_nav, odd.general.name.as_str()), (SettingsNav::List, "Ola"));
        assert!(odd.general.picture.is_empty(), "settings from before there was a picture");
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn a_tray_pin_finds_its_icon_after_a_restart() {
        let b = Bar { tray_pins: ["app:mixer:26744", "guid:22", "app:chat:1", "app:chat:2"].map(String::from).to_vec(), ..Default::default() };
        // The same number first, then the same program; never one icon for two pins, nor one of another program.
        assert_eq!(b.tray_pinned(&["app:chat:2", "app:mixer:991", "app:chat:7", "app:other:1"]), [(0, 1), (2, 2), (3, 0)]);
        assert_eq!(b.tray_pinned(&["app:chat:9"]), [(2, 0)]);
        assert!(b.tray_pinned(&["guid:23"]).is_empty());
    }
    #[test]
    fn a_manually_edited_preset_can_be_reapplied() {
        let mut c = Config::default();
        c.look.radius = Some(21.);
        let original = c.look.clone();
        Ready::wear(&mut c, Some(Ready::Calm));
        assert!(Ready::active(&c, Some(Ready::Calm)));
        c.look.shadow = Shadow::Deep;
        assert!(!Ready::active(&c, Some(Ready::Calm)));
        Ready::wear(&mut c, Some(Ready::Calm));
        assert_eq!(c.look.shadow, Shadow::Soft);
        Ready::wear(&mut c, None);
        assert_eq!(c.look, original);
    }
    #[test]
    fn a_ready_look_gives_back_the_users_own() {
        let mut c = Config::default();
        (c.look.theme, c.look.shadow, c.look.hover, c.look.radius) = (Theme::Dark, Shadow::Crisp, Hover::Sway, Some(20.0));
        c.look.liquid.refraction = 0.9;
        c.look.liquid.keep();
        let own = c.clone();
        for r in Ready::ALL {
            Ready::wear(&mut c, Some(r));
            assert_eq!((c.profiles.ready, c.look.theme), (Some(r), Theme::Dark));
            // Changed by hand meanwhile: the user's own look is still the one from before.
            c.look.shadow = Shadow::Deep;
        }
        let text = toml::to_string(&c).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), c);
        c.look.accent = "#4ade80".into();
        Ready::wear(&mut c, None);
        assert_eq!(c.look, Look { accent: "#4ade80".into(), ..own.look });
        assert!(Moves::ALL.into_iter().all(|m| {
            let mut l = Look::default();
            l.go(m);
            l.moves() == Some(m)
        }));
    }
    #[test]
    fn a_profile_keeps_what_it_is_not_to_change() {
        let mut c = Config::default();
        c.look.tint = 0.5;
        Profiles::add(&mut c);
        Profiles::change(&mut c, 0, Part::Look, false);
        c.look.tint = 0.9;
        Profiles::wear(&mut c, 0);
        assert_eq!(c.look.tint, 0.9, "left alone");
        Profiles::change(&mut c, 0, Part::Look, true);
        assert_eq!(c.look.tint, 0.5, "as it was kept, and at once");
        let text = toml::to_string(&c.profiles).unwrap();
        assert_eq!(toml::from_str::<Profiles>(&text).unwrap(), c.profiles);
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert!(!c.bar.order.contains(&Island::Pill), "that one may be hidden");
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn the_whole_bar_goes_to_the_other_edge() {
        let mut b = Bar { order: vec![Island::Weather, Island::Cpu, Island::Apps, Island::Status, Island::Clock, Island::Pill], ..Default::default() };
        for (i, at) in [(Island::Weather, 0.1), (Island::Apps, 0.5), (Island::Status, 0.8), (Island::Clock, 0.9), (Island::Pill, 1.0)] {
            b.put(i, Rim::Bottom, at);
        }
        b.put(Island::Cpu, Rim::Left, 0.3);
        let was = b.clone();
        b.move_to(Edge::Top);
        assert!(b.order.iter().all(|i| b.rim(*i) == if *i == Island::Cpu { Rim::Left } else { Rim::Top }));
        b.move_to(Edge::Top);
        assert_eq!(b.rim(Island::Apps), Rim::Top);
        b.move_to(Edge::Bottom);
        assert_eq!(b, was);
        // One across from the bar changes places with it.
        b.put(Island::Weather, Rim::Top, 0.1);
        b.move_to(Edge::Top);
        assert_eq!((b.rim(Island::Weather), b.rim(Island::Pill)), (Rim::Bottom, Rim::Top));
        // As the older versions left it: the edge was changed, and nothing went there.
        let mut b = Bar { edge: Edge::Top, order: vec![Island::Apps, Island::Status], ..Default::default() };
        b.put(Island::Apps, Rim::Bottom, 0.5);
        b.put(Island::Status, Rim::Bottom, 1.0);
        let stuck = b.clone();
        b.move_to(Edge::Bottom);
        assert!(b.order.iter().all(|i| b.rim(*i) == Rim::Bottom));
        let mut b = stuck;
        b.move_to(Edge::Top);
        assert!(b.order.iter().all(|i| b.rim(*i) == Rim::Top));
    }
    #[test]
    fn a_dock_gathers_the_islands_and_lets_them_go() {
        let mut b = Bar { order: vec![Island::Pill, Island::Games, Island::Weather, Island::Apps, Island::Status, Island::Clock, Island::Cpu], ..Default::default() };
        for (i, at) in [(Island::Clock, 0.85), (Island::Weather, 0.2), (Island::Apps, 0.49), (Island::Status, 0.75), (Island::Pill, 1.0)] {
            b.put(i, Rim::Bottom, at);
        }
        b.put(Island::Cpu, Rim::Right, 0.3);
        let was = b.clone();
        b.set_stand(Stand::Dock);
        assert_eq!(b.docks.iter().map(|d| d.island).collect::<Vec<_>>(), [Island::Cpu]);
        assert_eq!(b.order.iter().copied().filter(|i| *i != Island::Cpu).collect::<Vec<_>>(), [Island::Weather, Island::Apps, Island::Games, Island::Status, Island::Clock, Island::Pill]);
        // It is so after a restart, and at the other edge.
        let mut c = Config { bar: b.clone(), ..Default::default() };
        c.repair();
        assert_eq!((&c.bar.docks, &c.bar.order, &c.bar.stood), (&b.docks, &b.order, &b.stood));
        b.move_to(Edge::Top);
        b.set_stand(Stand::Islands);
        assert!(b.stood.is_empty());
        for d in was.docks.iter().filter(|d| d.island != Island::Cpu) {
            assert_eq!(b.dock(d.island), Some(&Dock { rim: Rim::Top, ..*d }));
        }
        // A strip leaves everyone in place.
        let mut b = was.clone();
        b.set_stand(Stand::Strip);
        assert_eq!(b.docks, was.docks);
    }
    #[test]
    fn signs_of_start_are_kept() {
        for sign in StartSign::ALL {
            let mut c = Config::default();
            c.bar.start_sign = sign;
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.start_sign, sign);
        }
        // Those there were before, and what went with them, leave the rest of the bar as it is.
        let c = Config::parse(
            "[bar]\nstart_sign = \"archipelago\"\nstart_move = \"trade\"\nstart_turn = \"burger\"\nstart_plate = true\nstart_icon = \"glass\"\nstart_place = \"left\"\n[bar.start_look]\nstrait = 4\n",
        );
        assert_eq!((c.bar.start_sign, c.bar.start_look.strait, c.bar.start_place), (StartSign::Strait, 0, StartPlace::Left));
    }
    #[test]
    fn the_clock_stands_by_itself_until_it_is_put_together() {
        let d = Config::default().bar;
        assert!(d.order.windows(2).any(|p| p == [Island::Status, Island::Clock]) && d.host(Island::Clock).is_none());
        // A bar from before: at the edge, touching the pill, on one screen.
        let old = "[bar]\norder = [\"weather\", \"pill\", \"status\", \"apps\"]\n[[bar.docks]]\nisland = \"pill\"\nrim = \"bottom\"\nat = 1.0\nto_prev = true\nto_next = true\n[[bar.docks]]\nisland = \"status\"\nrim = \"bottom\"\nat = 0.83\nto_next = true\n[[bar.homes]]\nisland = \"status\"\nscreen = \"a\"\n";
        let mut c = Config::parse(old);
        assert_eq!(c.bar.order, [Island::Weather, Island::Pill, Island::Status, Island::Clock, Island::Apps]);
        let dock = *c.bar.dock(Island::Clock).unwrap();
        assert_eq!((dock.at, dock.to_prev, dock.to_next, c.bar.home(Island::Clock)), (0.83, true, true, Some("a")));
        assert!(c.bar.docks.iter().position(|d| d.island == Island::Status) < c.bar.docks.iter().position(|d| d.island == Island::Clock));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c, "once");
        // Whichever is put onto the other, the whole is one, and stays so.
        for (host, part) in [(Island::Status, Island::Clock), (Island::Clock, Island::Status)] {
            let mut c = c.clone();
            c.bar.join(host, part, part == Island::Status);
            assert_eq!(c.bar.members(Island::Status), [Island::Status, Island::Clock]);
            assert!(c.bar.dock(Island::Clock).is_none() && c.bar.dock(Island::Status).is_some());
            let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
            assert_eq!(c.bar.host(Island::Clock), Some(Island::Status), "after a restart");
            for i in [Island::Status, Island::Clock] {
                let mut c = c.clone();
                c.bar.take_apart(i);
                assert!(c.bar.host(Island::Clock).is_none() && c.bar.dock(Island::Clock).is_some_and(|d| d.to_prev));
            }
            // It takes others in, and is never lost with one of them.
            c.bar.take_apart(Island::Clock);
            c.bar.join(Island::Weather, Island::Clock, false);
            assert_eq!(c.bar.host(Island::Weather), Some(Island::Clock));
        }
        // Within the pill the network is where that is.
        c = Config::parse("[bar]\norder = [\"status\", \"apps\", \"pill\"]\n[[bar.joined]]\nhost = \"pill\"\npart = \"status\"\n");
        assert_eq!(c.bar.order, [Island::Status, Island::Apps, Island::Pill, Island::Clock]);
    }
    #[test]
    fn taken_apart_they_stand_as_they_stood() {
        let mut b = Bar { order: vec![Island::Weather, Island::Clip, Island::Status, Island::Clock, Island::Charge, Island::Apps], ..Default::default() };
        b.put(Island::Status, Rim::Bottom, 0.9);
        b.join(Island::Status, Island::Clock, false);
        b.join(Island::Status, Island::Charge, false);
        b.join(Island::Status, Island::Clip, true);
        b.join(Island::Status, Island::Weather, true);
        let all = b.members(Island::Status);
        assert_eq!(all, [Island::Weather, Island::Clip, Island::Status, Island::Clock, Island::Charge]);
        b.take_apart(Island::Status);
        assert_eq!(b.docks.iter().map(|d| d.island).collect::<Vec<_>>(), all);
        assert_eq!(b.order[..5], all);
        assert!(b.joined.is_empty());
    }
    #[test]
    fn any_island_comes_out_and_the_others_stay_together() {
        use Island::*;
        let all = [Layout, Status, Clock, Pill];
        let mut whole = Bar { order: vec![Weather, Apps], ..Default::default() };
        whole.order.extend(all);
        whole.put(Status, Rim::Bottom, 0.8);
        [(Clock, false), (Layout, true), (Pill, false)].into_iter().for_each(|(i, first)| whole.join(Status, i, first));
        assert_eq!((whole.members(Pill), whole.host(Status)), (all.to_vec(), Some(Pill)));
        for i in all {
            let mut b = whole.clone();
            b.pull(i);
            let rest: Vec<_> = all.into_iter().filter(|o| *o != i).collect();
            let main = b.host(rest[0]).unwrap_or(rest[0]);
            assert_eq!(b.members(main), rest, "{i:?}");
            assert!(b.host(i).is_none() && b.parts(i).is_empty(), "{i:?}");
            // Side by side at the same place, and nothing twice.
            assert_eq!((b.dock(i).unwrap().at, b.dock(main).unwrap().at, b.docks.len()), (0.8, 0.8, 2), "{i:?}");
            assert_eq!((b.order.len(), all.iter().all(|o| b.order.contains(o))), (6, true), "{i:?}");
            let mut last = b.clone();
            rest.iter().take(2).for_each(|o| last.pull(*o));
            assert!(last.joined.is_empty() && last.order.len() == 6);
        }
        // In a dock too: the others are back at their place when it is one no more.
        let mut b = whole.clone();
        b.set_stand(Stand::Dock);
        b.pull(Pill);
        b.set_stand(Stand::Islands);
        assert_eq!((b.dock(Status).map(|d| d.at), b.members(Status)), (Some(0.8), vec![Layout, Status, Clock]));
        // Within it they change places, and the one that holds them stays that.
        for order in [[Pill, Layout, Status, Clock], [Clock, Pill, Status, Layout]] {
            whole.arrange(Pill, &order);
            assert_eq!(whole.members(Pill), order);
        }
        whole.arrange(Pill, &[Pill, Status]);
        assert_eq!(whole.members(Pill).len(), 4);
    }
    #[test]
    fn the_layout_goes_to_the_clock_and_back() {
        let mut b = Bar { order: vec![Island::Apps, Island::Status, Island::Pill, Island::Layout], ..Default::default() };
        b.layout_apart(false);
        assert_eq!(b.order, [Island::Apps, Island::Status, Island::Pill]);
        b.layout_apart(true);
        b.layout_apart(true);
        assert_eq!(b.order, [Island::Apps, Island::Layout, Island::Status, Island::Pill]);
        // Back beside the clock it takes nothing along that would be out of sight then.
        b.join(Island::Layout, Island::Clip, false);
        b.layout_apart(false);
        assert!(!b.order.contains(&Island::Layout) && b.host(Island::Clip).is_none());
        b.layout_apart(true);
    }
    #[test]
    fn a_tray_icon_goes_into_any_island_by_itself() {
        let mut b = Bar { order: vec![Island::Weather, Island::Apps, Island::Status, Island::Pill], ..Default::default() };
        for p in ["app:a:1", "app:b:1", "app:c:1"] {
            b.pin_tray(p, usize::MAX);
        }
        b.tray_inside = true;
        b.tray_into("app:a:1", 0, Island::Weather, false);
        let first = b.tray_group("app:a:1");
        assert_eq!(b.host(first), Some(Island::Weather));
        assert!(b.tray_inside && ["app:b:1", "app:c:1"].iter().all(|p| b.tray_group(p) == Island::Tray), "the others stay");
        // Each to another one; two on the same side of one are together.
        b.tray_into("app:b:1", 1, Island::Pill, true);
        assert_eq!(b.host(b.tray_group("app:b:1")), Some(Island::Pill));
        b.tray_into("app:c:1", 2, Island::Weather, false);
        assert_eq!(b.tray_group("app:c:1"), first);
        // In front of the network it is among the common ones, after it by itself.
        b.tray_into("app:c:1", 2, Island::Status, true);
        assert_eq!(b.tray_group("app:c:1"), Island::Tray);
        b.tray_into("app:c:1", 2, Island::Status, false);
        assert_eq!(b.host(b.tray_group("app:c:1")), Some(Island::Status));
        let was = b.clone();
        b.tray_into("app:c:1", 2, Island::Apps, true);
        assert_eq!(b, was, "the row of programs takes nothing in");
        // It is all there after a restart.
        let c = Config { bar: b.clone(), ..Default::default() };
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap()).bar;
        assert!(back.tray_apart == b.tray_apart && back.joined == b.joined);
    }
    #[test]
    fn a_tray_icon_can_have_an_island_of_its_own() {
        let mut b = Bar { order: vec![Island::Weather, Island::Apps, Island::Status, Island::Pill], tray_inside: true, ..Default::default() };
        b.pin_tray("app:a:1", 0);
        let g = b.tray_alone("app:b:1", 1);
        assert!(g != Island::Tray && b.order.contains(&g) && b.host(g).is_none());
        assert_eq!(b.tray_group("app:a:1"), Island::Tray);
        // Another one into it, and both off again: nothing is left of it.
        b.tray_into("app:a:1", 0, g, false);
        assert_eq!(b.tray_group("app:a:1"), g);
        b.unpin_tray("app:b:1");
        assert!(b.order.contains(&g));
        b.unpin_tray("app:a:1");
        assert!(!b.order.contains(&g) && b.tray_apart.is_empty());
        // More of them than there are islands: the rest are together, and none is lost.
        for i in 0..20 {
            b.tray_alone(&format!("app:{i}:1"), usize::MAX);
        }
        assert!(b.tray_pins.iter().all(|p| b.order.contains(&b.tray_group(p))));
        // A saved bar that knows nothing of them keeps them too.
        b.order = vec![Island::Apps, Island::Status, Island::Pill];
        b.tidy_tray();
        assert!(b.tray_pins.iter().all(|p| b.order.contains(&b.tray_group(p))));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
