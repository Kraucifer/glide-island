//! A small screen with the bar on it, drawn as the settings would make it. The first steps show it above every choice;
//! beside a row of the settings it shows how things are now and how they will be after a click.
//! What is drawn comes as a list first, so that two settings that look the same are told apart from two that do not.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::with_round;
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::*;
use smooth_core::i18n::{tr, weekday_short};
use smooth_core::{rect, Rect};

/// What the picture is about: it decides what is open on the small screen, and what is ringed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// The bar alone.
    Bar,
    Home,
    Start,
    Note,
    /// An island, there or not.
    Isle(Island),
    /// The same, about what is on it: it is there in any case.
    Inside(Island),
    /// Several islands at once.
    Isles,
    /// A window that fills the screen.
    Window,
    /// The taskbar of Windows below.
    Taskbar,
    Shake,
    Volume,
    Shot,
    Label,
    Game,
    Shelf,
    Week,
    /// More programs than there usually is room for.
    Many,
    /// The home panel torn off.
    Torn,
}

/// The rows of the settings that have a picture, by page and by their English names.
pub const ROWS: &[(Page, &str, Show)] = &[
    (Page::General, "Size", Show::Bar),
    (Page::General, "Clock", Show::Inside(Island::Clock)),
    (Page::General, "Week starts on Monday", Show::Week),
    (Page::General, "Shake to find the pointer", Show::Shake),
    (Page::General, "What a shake shows", Show::Shake),
    (Page::General, "Replace the taskbar", Show::Taskbar),
    (Page::Look, "Theme", Show::Home),
    (Page::Look, "Airiness", Show::Home),
    (Page::Look, "Colour from the album cover", Show::Home),
    (Page::Bar, "Place on the screen", Show::Bar),
    (Page::Bar, "How the bar stands", Show::Bar),
    (Page::Bar, "Hide by itself", Show::Window),
    (Page::Bar, "Keep space for the bar", Show::Window),
    (Page::Bar, "Hide until the edge is touched", Show::Window),
    (Page::Islands, "Length of the pill", Show::Inside(Island::Pill)),
    (Page::Islands, "On the disk island", Show::Inside(Island::Disk)),
    (Page::Islands, "Hide passwords", Show::Inside(Island::Clip)),
    (Page::Bar, "Icons at once", Show::Inside(Island::Apps)),
    (Page::Bar, "When there are many icons", Show::Many),
    (Page::Bar, "Show names while pointing", Show::Label),
    (Page::Games, "Step aside for games", Show::Game),
    (Page::Games, "Pinned games apart", Show::Shelf),
    (Page::Games, "Side of the pinned games", Show::Shelf),
    (Page::Home, "Panels grow out of the islands", Show::Home),
    (Page::Home, "Music", Show::Home),
    (Page::Home, "Timer, focus and alarm", Show::Home),
    (Page::Home, "Stash", Show::Home),
    (Page::Home, "Notifications", Show::Home),
    (Page::Home, "Notes and reminders", Show::Home),
    (Page::Home, "Maps", Show::Home),
    (Page::Home, "Show desktop", Show::Home),
    (Page::Home, "Icon beside the countdown", Show::Inside(Island::Timer)),
    (Page::Start, "Icons in Start", Show::Start),
    (Page::Start, "Where Start opens", Show::Start),
    (Page::Start, "Fold the pinned apps", Show::Start),
    (Page::Start, "Rows while folded", Show::Start),
    (Page::Start, "Show recent files", Show::Start),
    (Page::Start, "Show all apps", Show::Start),
    (Page::Layout, "Where to show", Show::Inside(Island::Layout)),
    (Page::Layout, "Letters", Show::Inside(Island::Layout)),
    (Page::Layout, "Country flag", Show::Inside(Island::Layout)),
    (Page::Layout, "Always in Latin letters", Show::Inside(Island::Layout)),
    (Page::Devices, "Battery island on the bar", Show::Isle(Island::Charge)),
    (Page::Devices, "Look", Show::Inside(Island::Charge)),
    (Page::Devices, "Device names", Show::Inside(Island::Charge)),
    (Page::Devices, "Device icons", Show::Inside(Island::Charge)),
    (Page::Devices, "Percent inside the battery", Show::Inside(Island::Charge)),
    (Page::Devices, "Colour by charge", Show::Inside(Island::Charge)),
    (Page::Home, "Do not disturb", Show::Note),
    (Page::Home, "Where to show", Show::Note),
    (Page::Home, "Screenshots", Show::Shot),
    (Page::Keys, "Volume keys", Show::Volume),
    (Page::Ai, "Show this island", Show::Isle(Island::Ai)),
    (Page::Feeds, "Units", Show::Inside(Island::Weather)),
    (Page::Feeds, "Air on an island of its own", Show::Isle(Island::Air)),
    (Page::Feeds, "Air on the weather island", Show::Inside(Island::Weather)),
];
/// What to show beside a row, by its name in the language of the interface.
pub fn of(page: Page, title: &str) -> Option<Show> {
    ROWS.iter().find(|r| r.0 == page && tr(r.1) == title).map(|r| r.2)
}

/// What the picture beside a row shows: things as they are, and as a click makes them.
#[derive(Clone, Debug)]
pub struct Hint {
    pub show: Show,
    pub now: Config,
    pub after: Option<Config>,
    /// The choice under the pointer, where there are several.
    pub choice: String,
}
/// What the tooltip with a picture starts with; the rest tells one from another.
pub const TIP: &str = "show:";
/// The tooltip of a control in a row that has a picture.
pub fn tip(st: &State, page: Page, title: &str, choice: &str) -> Option<String> {
    st.cfg.general.hints.then(|| of(page, title)).flatten().map(|_| format!("{TIP}{page:?}\t{title}\t{choice}"))
}
/// The same for the switch of an island.
pub fn isle_tip(st: &State, i: Island) -> Option<String> {
    st.cfg.general.hints.then(|| format!("{TIP}{i:?}"))
}
pub fn hint(st: &State, tip: &str, act: &Act) -> Option<Hint> {
    let key = tip.strip_prefix(TIP)?;
    let mut parts = key.split('\t');
    let first = parts.next()?;
    let (title, choice) = (parts.next(), parts.next().unwrap_or(""));
    let show = match title {
        Some(t) => of(Page::ALL.into_iter().find(|p| format!("{p:?}") == first)?, t)?,
        None => Show::Isle(Island::ALL.iter().copied().find(|i| format!("{i:?}") == first)?),
    };
    let after = match act {
        Act::Set(f) => {
            let mut c = st.cfg.clone();
            f(&mut c);
            c.repair();
            let (r, u) = frame(show);
            let same = compose(st, &c, show, r, u) == compose(st, &st.cfg, show, r, u);
            (!same).then_some(c)
        }
        _ => None,
    };
    Some(Hint { show, now: st.cfg.clone(), after, choice: choice.into() })
}

/// The small screen in a tooltip.
const SCREEN: Rect = rect(0.0, 0.0, 320.0, 132.0);
const UNIT: f32 = 0.72;
/// What is about one island is seen closer: only the bar, and larger.
fn frame(show: Show) -> (Rect, f32) {
    match show {
        Show::Inside(_) | Show::Isle(_) | Show::Label | Show::Many | Show::Shot => (rect(0.0, 0.0, SCREEN.w, 70.0), 1.15),
        _ => (SCREEN, UNIT),
    }
}
const IN: f32 = 12.0;
const LINE: f32 = 24.0;

pub fn tip_size(st: &State) -> (f32, f32) {
    let n = if st.hint.as_ref().is_some_and(|h| h.after.is_some()) { 2.0 } else { 1.0 };
    let tall = st.hint.as_ref().map_or(SCREEN.h, |h| frame(h.show).0.h);
    (SCREEN.w + 2.0 * IN, n * (tall + LINE) + 2.0 * IN - 4.0)
}
pub fn draw_tip(ui: &mut Ui) {
    let st = ui.st;
    let Some(h) = &st.hint else { return };
    let mut a = ui.p.area().inset(IN, IN - 2.0);
    let after = if h.choice.is_empty() { tr("After a click").to_string() } else { format!("{}: {}", tr("After a click"), h.choice) };
    for (cfg, label) in [Some((&h.now, tr("Now").to_string())), h.after.as_ref().map(|c| (c, after))].into_iter().flatten() {
        let new = h.after.is_some() && !std::ptr::eq(cfg, &h.now);
        ui.text(&label, a.cut_top(LINE - 2.0), 12.0, 600, if new { ui.c.accent } else { ui.c.dim });
        let (screen, u) = frame(h.show);
        let r = a.cut_top(screen.h);
        a.cut_top(2.0);
        draw(ui, cfg, h.show, r, u);
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Box {
        r: Rect,
        q: f32,
        top: Color,
        foot: Color,
        clip: Option<Rect>,
    },
    Edge {
        r: Rect,
        q: f32,
        w: f32,
        c: Color,
    },
    Glyph(char, Rect, f32, Color),
    Text {
        s: String,
        r: Rect,
        size: f32,
        bold: bool,
        c: Color,
    },
    /// One of the programs on the bar.
    App(usize, Rect),
    /// Whether it has a ground, and whether the bar is dark.
    Sign(Rect, StartSign, bool),
    Pointer(f32, f32, f32),
    /// A dotted way from here to there.
    Way((f32, f32), (f32, f32)),
}

pub fn draw(ui: &mut Ui, cfg: &Config, show: Show, r: Rect, u: f32) {
    let shapes = compose(ui.st, cfg, show, r, u);
    // The corners are those of the picture, not of the interface around it.
    with_round(1.0, || shapes.iter().for_each(|s| paint(ui, s)));
}
fn paint(ui: &mut Ui, s: &Shape) {
    match s {
        Shape::Box { r, q, top, foot, clip } => {
            if let Some(c) = clip {
                ui.p.clip(*c);
            }
            ui.p.fill_gradient(*r, *q, &[(0.0, *top), (1.0, *foot)], false);
            if clip.is_some() {
                ui.p.unclip();
            }
        }
        Shape::Edge { r, q, w, c } => ui.p.stroke(*r, *q, *w, *c),
        Shape::Glyph(g, r, size, c) => ui.p.icon(*g, *r, *size, *c),
        Shape::Text { s, r, size, bold, c } => ui.center(s, r.inset(-4.0, 0.0), *size, if *bold { 600 } else { 400 }, *c),
        Shape::App(n, r) => match ui.st.tasks.iter().filter(|t| t.id != SETTINGS).nth(*n) {
            Some(t) => ui.picture(&IconRef::App(t.id.clone()), *r),
            None => ui.p.fill(*r, r.w * 0.26, tile(*n)),
        },
        Shape::Sign(r, sign, dark) => {
            let c = crate::sign::Paints::with(&ui.st.cfg.bar.start_look, ui.st.pal.accent, *dark);
            crate::sign::draw(ui.p, &c, &crate::sign::still(*sign, c.look(), false), *r, false)
        }
        Shape::Pointer(x, y, k) => {
            let arrow = [(0.0, 0.0), (0.0, 13.0), (3.2, 10.0), (5.6, 15.2), (7.6, 14.3), (5.3, 9.3), (9.6, 9.3)].map(|(a, b)| (x + a * k, y + b * k));
            ui.p.shape(&arrow, Color::WHITE, Some((1.0, Color::BLACK.alpha(0.75))));
        }
        Shape::Way((x0, y0), (x1, y1)) => {
            let n = ((x1 - x0).hypot(y1 - y0) / 5.0) as usize;
            for i in 0..=n {
                let t = i as f32 / n.max(1) as f32;
                ui.p.circle(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, 1.2, Color::WHITE.alpha(0.85));
            }
        }
    }
}
fn tile(n: usize) -> Color {
    rgb([0x5b8def, 0xf0b429, 0x4fc3a1, 0xe0709a, 0x9a7bea, 0xef7f55][n % 6])
}

/// A bit of what stands on an island.
enum Bit {
    Sign,
    App(usize),
    /// The same, smaller among many.
    Small(usize),
    Glyph(char, Color),
    Word(String, bool, Color),
    /// A battery: how full, how wide, its colour, the percent on it.
    Cell(f32, Color, Option<String>),
    /// A half ring stands for the other look of a battery.
    Ring(Color),
    /// A piece of a line: a slider or a picture.
    Block(f32, Color),
}

struct Scene<'a> {
    st: &'a State,
    cfg: &'a Config,
    pal: Palette,
    a: Rect,
    u: f32,
    out: Vec<Shape>,
}

/// Everything on the small screen at `a`, `u` times the size it has on a real one.
fn compose(st: &State, cfg: &Config, show: Show, a: Rect, u: f32) -> Vec<Shape> {
    let dark = match cfg.look.theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::Auto if st.cfg.look.theme == Theme::Auto => st.pal.dark,
        Theme::Auto => st.look.dark,
    };
    let size = match cfg.general.size {
        Size::Small => 0.88,
        Size::Normal => 1.0,
        Size::Large => 1.14,
        Size::Larger => 1.3,
    };
    let mut s = Scene { st, cfg, pal: Palette::new(dark, st.pal.accent, cfg.look.tint), a, u: u * size, out: vec![] };
    s.all(show, u);
    s.out
}

impl Scene<'_> {
    fn fill(&mut self, r: Rect, q: f32, c: Color) {
        self.out.push(Shape::Box { r, q, top: c, foot: c, clip: None });
    }
    fn line(&mut self, x: f32, y: f32, w: f32, c: Color) {
        let h = 3.6 * self.u;
        self.fill(rect(x, y - h / 2.0, w, h), h / 2.0, c);
    }
    fn round(&self, drawn: f32, r: Rect) -> f32 {
        (drawn * self.cfg.look.round()).min(r.w.min(r.h) / 2.0)
    }
    /// The radius of a panel, never so round that it would cut into what is in it.
    fn soft(&self, r: Rect) -> f32 {
        self.round(12.0 * self.u, r).min(17.0 * self.u)
    }
    fn air(&self, v: f32) -> f32 {
        v * self.u * self.cfg.look.air.factor()
    }
    fn glass(&mut self, r: Rect, q: f32) {
        let u = self.u;
        let [cast, _] = self.cfg.look.shadow.shape();
        if cast.3 > 0.0 {
            for i in 0..6 {
                let d = (i as f32 + 0.5) * cast.1 * 0.035 * u;
                let s = rect(r.x - d, r.y - d + cast.0 * 0.3 * u, r.w + 2.0 * d, r.h + 2.0 * d);
                self.fill(s, q + d, Color::BLACK.alpha(cast.3 * 0.075));
            }
        }
        let base = if self.pal.dark { rgb(0x20202e) } else { rgb(0xf3f3f8) };
        self.fill(r, q, base.alpha(if self.cfg.look.glass == Glass::Solid { 1.0 } else { 0.55 + 0.4 * self.cfg.look.tint }));
        let (r, c) = (r.inset(0.5, 0.5), self.pal.rim);
        self.out.push(Shape::Edge { r, q: (q - 0.5).max(0.0), w: 1.0, c });
    }
    fn ring(&mut self, r: Rect, q: f32) {
        let d = 3.0 * self.u;
        let c = self.pal.accent;
        self.out.push(Shape::Edge { r: r.inset(-d, -d), q: q + d, w: 1.6, c });
    }
    fn glyph(&mut self, g: char, r: Rect, size: f32, c: Color) {
        self.out.push(Shape::Glyph(g, r, size * self.u, c));
    }

    /// What stands on an island.
    fn bits(&self, i: Island, show: Show) -> Vec<Bit> {
        let (c, b) = (&self.pal, &self.cfg.bar);
        let mut v = vec![];
        let word = |s: &str| Bit::Word(s.into(), true, c.text);
        let quiet = |s: &str| Bit::Word(s.into(), false, c.dim);
        let sign = |g: char| Bit::Glyph(g, c.text);
        let worded = self.cfg.worded(i).unwrap_or(true);
        let mut pair = |g: char, s: &str| {
            v.push(sign(g));
            if worded {
                v.push(word(s));
            }
        };
        match i {
            Island::Apps => {
                v.push(Bit::Sign);
                if show == Show::Many {
                    // Sixteen of them: all, but small, or as many as the row has room for.
                    if b.apps_fit == AppsFit::Shrink {
                        v.extend((0..16).map(Bit::Small));
                    } else {
                        v.extend((0..11).map(Bit::App));
                        v.push(Bit::Glyph(g::MORE, c.dim));
                    }
                    return v;
                }
                let n = if show != Show::Inside(Island::Apps) { 4 } else { if b.apps_most > 0 { b.apps_most as usize } else { 7 }.min(12) };
                v.extend((0..n).map(Bit::App));
            }
            Island::Pill if show == Show::Volume && self.cfg.general.media_keys => v.extend([sign(g::VOLUME[2]), Bit::Block(52.0, c.accent)]),
            Island::Pill if show == Show::Shot && self.cfg.alerts.shots => v.extend([Bit::Block(20.0, rgb(0x7fb2e8)), word(tr("Screenshot"))]),
            Island::Pill if show == Show::Note && self.told() && self.cfg.alerts.place == AlertPlace::Island => v.extend([Bit::Glyph(g::MAIL, c.accent), Bit::Block(92.0, c.track)]),
            Island::Pill => {
                let song = "Northern Lights and Quiet Hours";
                let n = if let Show::Inside(Island::Pill) = show {
                    match b.pill {
                        PillSize::Short => 8,
                        PillSize::Medium => 15,
                        PillSize::Long => 31,
                    }
                } else {
                    15
                };
                v.extend([sign(g::MUSIC), Bit::Word(format!("{}{}", song.chars().take(n).collect::<String>().trim_end(), if n == 8 { "…" } else { "" }), true, c.text)]);
            }
            Island::Status => {
                if show == Show::Inside(Island::Layout) && !b.order.contains(&Island::Layout) {
                    v.extend(self.letters());
                }
                v.extend([sign(g::WIFI[4]), sign(g::VOLUME[2])]);
                // In one island with it the clock has none of its own here.
                if b.host(Island::Clock) == Some(Island::Status) {
                    v.extend(self.bits(Island::Clock, show));
                }
            }
            Island::Clock => {
                let time = match self.cfg.general.clock {
                    Clock::H12 => "4:29 PM".to_string(),
                    Clock::Auto if self.st.cfg.general.clock == Clock::Auto => self.st.clock(989),
                    _ => "16:29".into(),
                };
                v.push(word(&time));
            }
            Island::Layout => v.extend(self.letters()),
            Island::Weather => {
                pair(g::SUN, if self.cfg.weather.units == Units::Fahrenheit { "63°" } else { "17°" });
                if show == Show::Inside(Island::Weather) && self.cfg.weather.air_bar {
                    v.extend([Bit::Glyph(g::LEAF, c.good), word("42")]);
                }
            }
            Island::Air => pair(g::LEAF, "42"),
            Island::System | Island::Cpu => pair(g::CPU, "41%"),
            Island::Memory => pair(g::MEMORY, "27"),
            Island::Disk => pair(g::DISK, if b.disk == DiskShows::Free { "296" } else { "23%" }),
            Island::Network => pair(g::NETWORK, "1,4"),
            Island::Clip => pair(g::PASTE, if b.clip_mask { "••••••" } else { "qwerty1" }),
            Island::Timer | Island::Alarm => {
                if b.count_icon {
                    v.push(sign(if i == Island::Timer { g::TIMER } else { g::ALARM }));
                }
                v.push(word(if i == Island::Timer { "24:59" } else { "7:30" }));
            }
            Island::Charge => {
                for (level, g, name) in [(0.82, g::HEADPHONES, "Buds"), (0.28, g::MOUSE, "Mouse")] {
                    let full = if !b.charge_color {
                        c.text
                    } else if level < 0.33 {
                        c.bad
                    } else {
                        c.good
                    };
                    if b.charge_icon {
                        v.push(sign(g));
                    }
                    if b.charge_name {
                        v.push(quiet(name));
                    }
                    let n = format!("{}", (level * 100.0) as u32);
                    match b.charge_style {
                        ChargeStyle::Arc => v.extend([Bit::Ring(full), word(&n)]),
                        ChargeStyle::Battery if b.charge_percent => v.push(Bit::Cell(level, full, Some(n))),
                        ChargeStyle::Battery => v.extend([Bit::Cell(level, full, None), word(&n)]),
                    }
                }
            }
            Island::Games | Island::Shelf => v.push(sign(g::GAMEPAD)),
            Island::Ai => pair(g::BOLT, "73%"),
            Island::Github => pair(g::CODE, "12"),
            Island::ScreenTime => pair(g::CLOCK, "3:20"),
            Island::Calculator => v.push(sign(g::CALC)),
            Island::Snip => v.push(sign(g::CAMERA)),
            Island::Maps => v.push(sign(g::GLOBE)),
            Island::Clean => v.push(sign(g::BROOM)),
            Island::Wallpaper => v.push(sign(g::PICTURE)),
            _ if i.tray() => v.push(sign(g::UP)),
            _ => v.push(sign(g::NOTE)),
        }
        v
    }
    /// The keyboard layout as the bar writes it.
    fn letters(&self) -> Vec<Bit> {
        let b = &self.cfg.bar;
        let s = match (b.layout_letters, b.layout_latin) {
            (LayoutLetters::Three, true) => "RUS",
            (LayoutLetters::Three, false) => "РУС",
            (LayoutLetters::Two, true) => "RU",
            (LayoutLetters::Two, false) => "РУ",
        };
        let mut v = vec![];
        if b.layout_flag {
            v.push(Bit::Glyph(g::FLAG, self.pal.text));
        }
        v.push(Bit::Word(s.into(), true, self.pal.text));
        v
    }
    fn wide(&self, b: &Bit) -> f32 {
        let u = self.u;
        match b {
            Bit::Sign | Bit::App(_) => 14.0 * u * (self.cfg.bar.icon_size / 26.0),
            Bit::Small(_) => 8.4 * u * (self.cfg.bar.icon_size / 26.0),
            Bit::Glyph(..) => 11.0 * u,
            Bit::Word(s, ..) => {
                s.chars()
                    .map(|c| {
                        if matches!(c, ':' | '.' | ' ' | 'i' | 'l' | 't' | ',') {
                            3.4
                        } else if c.is_uppercase() || c == '%' {
                            7.2
                        } else {
                            5.7
                        }
                    })
                    .sum::<f32>()
                    * u
            }
            Bit::Cell(_, _, n) => u * if n.is_some() { 20.0 } else { 15.0 },
            Bit::Ring(_) => 12.0 * u,
            Bit::Block(w, _) => w * u,
        }
    }
    fn island(&mut self, r: Rect, bits: &[Bit], bare: bool) {
        let u = self.u;
        if !bare {
            let q = self.round(r.h * 0.5, r);
            self.glass(r, q);
        }
        let gap = 4.5 * u;
        let all: f32 = bits.iter().map(|b| self.wide(b)).sum::<f32>() + gap * (bits.len() as f32 - 1.0).max(0.0);
        let mut x = r.cx() - all / 2.0;
        for b in bits {
            let w = self.wide(b);
            let at = rect(x, r.y, w, r.h);
            x += w + gap;
            match b {
                Bit::Sign => self.out.push(Shape::Sign(at.center(w, w), self.cfg.bar.start_sign, self.pal.dark)),
                Bit::App(n) | Bit::Small(n) => self.out.push(Shape::App(*n, at.center(w, w))),
                Bit::Glyph(g, c) => self.glyph(*g, at, 10.5, *c),
                Bit::Word(s, bold, c) => self.out.push(Shape::Text { s: s.clone(), r: at, size: 10.0 * u, bold: *bold, c: *c }),
                Bit::Cell(level, c, n) => {
                    let r = at.center(w, if n.is_some() { 11.0 } else { 8.5 } * u);
                    let q = self.round(3.0 * u, r).min(3.5 * u);
                    self.fill(r, q, self.pal.track);
                    self.fill(rect(r.x, r.y, r.w * level, r.h), q, c.alpha(if n.is_some() { 0.55 } else { 0.95 }));
                    let line = self.pal.dim;
                    self.out.push(Shape::Edge { r, q, w: 0.8, c: line });
                    if let Some(n) = n {
                        let c = self.pal.text;
                        self.out.push(Shape::Text { s: n.clone(), r, size: 8.0 * u, bold: true, c });
                    }
                }
                Bit::Ring(c) => {
                    let r = at.center(11.0 * u, 11.0 * u);
                    self.out.push(Shape::Edge { r, q: r.w / 2.0, w: 2.0 * u, c: *c });
                }
                Bit::Block(w, c) => {
                    let r = at.center(w * u, if *w < 30.0 { 12.0 } else { 5.0 } * u);
                    self.fill(r, if *w < 30.0 { 2.5 * u } else { r.h / 2.0 }, *c);
                }
            }
        }
    }

    /// Notifications are told somewhere at all.
    fn told(&self) -> bool {
        self.cfg.alerts.in_pill && !self.cfg.alerts.do_not_disturb
    }
    fn all(&mut self, show: Show, plain: f32) {
        let (st, cfg, a, u) = (self.st, self.cfg, self.a, self.u);
        let _ = st;
        let bottom = cfg.bar.edge == Edge::Bottom;
        self.out.push(Shape::Box { r: a, q: 14.0 * plain, top: rgb(0x55609c), foot: rgb(0xa9678c), clip: None });

        // Which islands there are: those in the middle of the row and the one it is about.
        let mut order: Vec<Island> = cfg.bar.order.iter().copied().filter(|i| cfg.bar.host(*i).is_none()).collect();
        let about = match show {
            Show::Isle(i) | Show::Inside(i) => Some(i),
            Show::Volume | Show::Shot => Some(Island::Pill),
            Show::Many => Some(Island::Apps),
            _ => None,
        };
        // Where the layout is without an island of its own, it is beside the clock.
        let about = if show == Show::Inside(Island::Layout) && !order.contains(&Island::Layout) { Some(Island::Status) } else { about };
        let about = about.map(|i| if i == Island::Clock { cfg.bar.host(i).unwrap_or(i) } else { i });
        if let (Show::Inside(_), Some(i)) = (show, about) {
            if !order.contains(&i) {
                order.push(i);
            }
        }
        let must = |i: Island| matches!(i, Island::Apps | Island::Pill | Island::Status | Island::Clock) || about == Some(i) || show == Show::Isles && LIKED.contains(&i);
        let (h, gap, pad) = (24.0 * u, self.air(5.0), self.air(9.0));
        let grown = (show == Show::Home && cfg.bar.dynamic).then(|| self.home_size());
        let mut row: Vec<(Island, Vec<Bit>, f32)> = order
            .into_iter()
            .map(|i| {
                let bits = self.bits(i, show);
                let w = bits.iter().map(|b| self.wide(b)).sum::<f32>() + 4.5 * u * (bits.len() as f32 - 1.0) + 2.0 * pad;
                (i, bits, if let (Island::Pill, Some(g)) = (i, grown) { g.0 } else { w.max(h) })
            })
            .collect();
        let total = |row: &[(Island, Vec<Bit>, f32)]| row.iter().map(|x| x.2).sum::<f32>() + gap * (row.len() as f32 - 1.0);
        // The small screen has not the room of a real one: the least of them give way.
        while total(&row) > a.w - 16.0 * u {
            let last = row.iter().rposition(|x| !must(x.0));
            let last = last.or_else(|| row.iter().rposition(|x| about.is_some_and(|i| i != x.0) && !matches!(x.0, Island::Status | Island::Clock)).filter(|_| row.len() > 1));
            match last {
                Some(k) => drop(row.remove(k)),
                None => break,
            }
        }
        let all = total(&row);
        // All of these have to be seen: everything is drawn smaller then.
        if all > a.w - 14.0 * u && self.u > 0.3 {
            self.u *= ((a.w - 16.0 * u) / all).clamp(0.5, 0.97);
            self.out.pop();
            return self.all(show, plain);
        }
        let strip = cfg.bar.stand == Stand::Strip;
        let margin = if strip { 3.0 * u } else { 7.0 * u };
        let mut lift = 0.0;
        if show == Show::Taskbar && !cfg.general.replace_taskbar {
            let t = rect(a.x, a.bottom() - 20.0 * u, a.w, 20.0 * u);
            let c = rgb(0x1c1d26).alpha(0.86);
            self.out.push(Shape::Box { r: a, q: 14.0 * plain, top: c, foot: c, clip: Some(t) });
            for i in 0..4 {
                let x = a.cx() + (i as f32 - 1.5) * 17.0 * u;
                let r = rect(x - 6.0 * u, t.cy() - 6.0 * u, 12.0 * u, 12.0 * u);
                if i == 0 {
                    for (dx, dy) in [(0.0, 0.0), (6.4, 0.0), (0.0, 6.4), (6.4, 6.4)] {
                        self.fill(rect(r.x + dx * u, r.y + dy * u, 5.6 * u, 5.6 * u), 0.6, rgb(0x6cc4ff));
                    }
                } else {
                    self.out.push(Shape::App(i - 1, r));
                }
            }
            if bottom {
                lift = 22.0 * u;
            }
        }
        let y = if bottom { a.bottom() - margin - h - lift } else { a.y + margin };
        // Whether the bar is out of the way.
        let nook = cfg.bar.row();
        let hidden = match show {
            Show::Window => cfg.bar.hide != Hide::Never || cfg.bar.tucks.iter().any(|t| t.nook() == nook),
            Show::Game => cfg.games.step_aside,
            _ => false,
        };
        if matches!(show, Show::Window | Show::Game) {
            self.window(show, hidden, y, h, margin, bottom, plain);
        }
        let mut x = a.cx() - all / 2.0;
        let mut at: Vec<(Island, Rect)> = vec![];
        for (i, _, w) in &row {
            at.push((*i, rect(x, y, *w, h)));
            x += w + gap;
        }
        if hidden {
            if show == Show::Window {
                // A line at the edge says where to touch it.
                let r = rect(a.cx() - 40.0 * u, if bottom { a.bottom() - 4.0 * u } else { a.y + u }, 80.0 * u, 3.0 * u);
                let c = self.pal.accent;
                self.fill(r, 1.5 * u, c);
                self.out.push(Shape::Pointer(a.cx() + 50.0 * u, if bottom { a.bottom() - 18.0 * u } else { a.y + 4.0 * u }, 0.9 * u));
            }
            return;
        }
        match cfg.bar.stand {
            Stand::Islands => {}
            Stand::Dock => {
                let r = rect(a.cx() - all / 2.0, y, all, h).inset(-4.0 * u, -3.0 * u);
                let q = self.round(r.h * 0.5, r);
                self.glass(r, q);
            }
            Stand::Strip => {
                let r = if bottom { rect(a.x, y - margin, a.w, a.bottom() - y + margin - lift) } else { rect(a.x, a.y, a.w, h + 2.0 * margin) };
                let base = if self.pal.dark { rgb(0x20202e) } else { rgb(0xf3f3f8) }.alpha(0.86);
                self.out.push(Shape::Box { r: a, q: 14.0 * plain, top: base, foot: base, clip: Some(r) });
            }
        }
        let bare = cfg.bar.stand != Stand::Islands;
        for ((i, bits, _), (_, r)) in row.iter().zip(&at) {
            if grown.is_some() && *i == Island::Pill {
                continue;
            }
            self.island(*r, bits, bare);
        }
        let place = |i: Island| at.iter().find(|p| p.0 == i).map(|p| p.1);
        if let Some(r) = about.and_then(place) {
            let q = self.round(r.h * 0.5, r);
            self.ring(r, q);
        }
        if show == Show::Isles {
            for i in LIKED {
                if let Some(r) = place(i) {
                    let q = self.round(r.h * 0.5, r);
                    self.ring(r, q);
                }
            }
        }
        let pill = place(Island::Pill).unwrap_or(rect(a.cx(), y, 0.0, h));
        // Beside the bar, over what opens it.
        let over = |s: (f32, f32), from: Rect| {
            let x = (from.cx() - s.0 / 2.0).clamp(a.x + 6.0 * u, (a.right() - s.0 - 6.0 * u).max(a.x + 6.0 * u));
            rect(x, if bottom { y - 6.0 * u - s.1 } else { y + h + 6.0 * u }, s.0, s.1)
        };
        match show {
            Show::Home => {
                let s = self.home_size();
                let r = match grown {
                    Some(_) => rect(pill.cx() - s.0 / 2.0, if bottom { y + h - s.1 } else { y }, s.0, s.1),
                    None => over(s, pill),
                };
                self.home(r);
            }
            Show::Torn => {
                let s = self.home_size();
                let r = rect(a.x + a.w * 0.2, a.y + 10.0 * u, s.0, s.1);
                self.home(r);
                let c = self.pal.text;
                self.out.push(Shape::Way((pill.cx() + 30.0 * u, y - 4.0 * u), (r.right() + 8.0 * u, r.bottom() - 14.0 * u)));
                self.glyph(g::CLOSE, rect(r.right() - 16.0 * u, r.y + 4.0 * u, 12.0 * u, 12.0 * u), 8.0, c);
                self.out.push(Shape::Pointer(r.x + 62.0 * u, r.y + 7.0 * u, u));
            }
            Show::Start => self.start(&at, y, h, bottom),
            Show::Note if self.told() && cfg.alerts.place != AlertPlace::Island => {
                let s = (132.0 * u, 32.0 * u);
                let up = over(s, if cfg.alerts.place == AlertPlace::Clock { place(Island::Clock).unwrap_or(pill) } else { pill });
                let r = if cfg.alerts.place != AlertPlace::Corner { up } else { rect(a.right() - s.0 - 7.0 * u, up.y, s.0, s.1) };
                let q = self.soft(r);
                self.glass(r, q);
                let (accent, on, text, faint) = (self.pal.accent, self.pal.on_accent, self.pal.dim, self.pal.faint);
                let face = rect(r.x + 9.0 * u, r.cy() - 8.0 * u, 16.0 * u, 16.0 * u);
                self.fill(face, 8.0 * u, accent);
                self.glyph(g::MAIL, face, 9.0, on);
                self.line(face.right() + 8.0 * u, r.cy() - 5.0 * u, 50.0 * u, text);
                self.line(face.right() + 8.0 * u, r.cy() + 5.0 * u, 78.0 * u, faint);
                self.ring(r, q);
            }
            Show::Note if self.told() => {
                let q = self.round(pill.h * 0.5, pill);
                self.ring(pill, q);
            }
            Show::Volume if !cfg.general.media_keys => {
                let r = over((104.0 * u, 20.0 * u), rect(a.cx(), y, 0.0, h));
                self.fill(r, 5.0 * u, rgb(0x2a2b33));
                self.glyph(g::VOLUME[2], rect(r.x + 6.0 * u, r.y, 12.0 * u, r.h), 9.5, Color::WHITE);
                self.line(r.x + 24.0 * u, r.cy(), 70.0 * u, Color::WHITE.alpha(0.3));
                self.line(r.x + 24.0 * u, r.cy(), 44.0 * u, rgb(0x6cc4ff));
            }
            Show::Label => {
                if let Some(r) = place(Island::Apps) {
                    let step = 14.0 * u * (cfg.bar.icon_size / 26.0) + 4.5 * u;
                    let x = r.x + pad + step * 2.0 + 7.0 * u;
                    if cfg.bar.labels {
                        let s = self.st.tasks.get(1).map_or(String::from("Edge"), |t| self.st.app_name(&t.id)).chars().take(18).collect::<String>();
                        let w = self.wide(&Bit::Word(s.clone(), true, Color::WHITE)) + 16.0 * u;
                        let t = over((w, 18.0 * u), rect(x, y, 0.0, h));
                        let (q, c) = (self.round(7.0 * u, t).min(9.0 * u), self.pal.text);
                        self.glass(t, q);
                        self.out.push(Shape::Text { s, r: t, size: 9.5 * u, bold: false, c });
                    }
                    self.out.push(Shape::Pointer(x, r.cy(), 0.9 * u));
                }
            }
            Show::Shake => {
                let (x, y) = (a.cx(), a.y + (if bottom { y - a.y } else { a.h + h }) / 2.0);
                let k = cfg.general.shake_size;
                match (cfg.general.shake_pointer, cfg.general.shake) {
                    (true, Shake::Pointer) => self.out.push(Shape::Pointer(x, y - 6.0 * u * k / 2.0, k * u * 0.8)),
                    (true, Shake::Glass) => {
                        let r = rect(x, y, 0.0, 0.0).inset(-30.0 * u, -30.0 * u);
                        self.fill(r, r.w / 2.0, Color::WHITE.alpha(0.16));
                        self.out.push(Shape::App(1, r.center(34.0 * u, 34.0 * u)));
                        self.out.push(Shape::Edge { r, q: r.w / 2.0, w: 2.0 * u, c: Color::WHITE.alpha(0.9) });
                    }
                    _ => self.out.push(Shape::Pointer(x, y, u)),
                }
            }
            Show::Shelf => self.shelf(y, h, bottom),
            Show::Week => {
                let from = place(Island::Clock).or_else(|| place(Island::Status)).unwrap_or(pill);
                let r = over((152.0 * u, 54.0 * u), from);
                let q = self.soft(r);
                self.glass(r, q);
                let first = if cfg.general.week_starts_monday { 0 } else { 6 };
                let cells = r.inset(8.0 * u, 7.0 * u).columns(7, 0.0);
                let (dim, text, accent) = (self.pal.dim, self.pal.text, self.pal.accent);
                for (n, cell) in cells.into_iter().enumerate() {
                    let day = (first + n) % 7;
                    let s: String = weekday_short(day).chars().take(2).collect();
                    let c = if day == 0 { accent } else { dim };
                    self.out.push(Shape::Text { s, r: rect(cell.x, cell.y, cell.w, 12.0 * u), size: 8.5 * u, bold: day == 0, c });
                    for w in 0..2 {
                        let d = (n + 7 * w + if first == 0 { 2 } else { 1 }).to_string();
                        self.out.push(Shape::Text { s: d, r: rect(cell.x, cell.y + (15.0 + 13.0 * w as f32) * u, cell.w, 12.0 * u), size: 9.0 * u, bold: false, c: text });
                    }
                }
            }
            _ => {}
        }
    }

    /// A window over the whole screen, or a game.
    #[allow(clippy::too_many_arguments)]
    fn window(&mut self, show: Show, hidden: bool, y: f32, h: f32, margin: f32, bottom: bool, plain: f32) {
        let (a, u, cfg) = (self.a, self.u, self.cfg);
        let game = show == Show::Game;
        let keeps = !game && !hidden && cfg.bar.reserve_space;
        let clip = match (keeps, bottom) {
            (false, _) => a,
            (true, true) => rect(a.x, a.y, a.w, y - margin - a.y),
            (true, false) => rect(a.x, y + h + margin, a.w, a.bottom() - y - h - margin),
        };
        let paper = if game {
            rgb(0x12141d)
        } else if self.pal.dark {
            rgb(0x2b2d39)
        } else {
            rgb(0xfafafc)
        };
        self.out.push(Shape::Box { r: a, q: 14.0 * plain, top: paper, foot: paper, clip: Some(clip) });
        if game {
            let c = Color::WHITE.alpha(0.5);
            return self.glyph(g::GAMEPAD, rect(a.x, a.y, a.w, a.h - 24.0 * u), 34.0, c);
        }
        let (faint, dim) = (self.pal.faint.alpha(0.35), self.pal.dim);
        for (n, g) in [g::SHUT, g::MAXIMIZE, g::MINIMIZE].into_iter().enumerate() {
            self.glyph(g, rect(a.right() - (20.0 + 18.0 * n as f32) * u, clip.y + 5.0 * u, 12.0 * u, 10.0 * u), 7.0, dim);
        }
        let mut at = clip.y + 14.0 * u;
        for (n, w) in [0.24, 0.62, 0.55, 0.66, 0.4, 0.6, 0.5].into_iter().enumerate() {
            if at > clip.bottom() - 6.0 * u {
                break;
            }
            self.line(a.x + 14.0 * u, at, a.w * w, if n == 0 { dim } else { faint });
            at += 11.0 * u;
        }
    }

    fn home_size(&self) -> (f32, f32) {
        let (h, gap, pad) = (&self.cfg.home, self.air(5.0), self.air(8.0));
        let u = self.u;
        let mut left = 12.0 * u;
        for (on, tall) in [(h.media, 26.0), (h.timer, 14.0), (h.stash, 18.0)] {
            if on {
                left += tall * u + gap;
            }
        }
        (if h.notifications { 196.0 } else { 124.0 } * u + 2.0 * pad, left.max(56.0 * u) + 2.0 * pad)
    }
    fn home(&mut self, r: Rect) {
        let (u, cfg) = (self.u, self.cfg);
        let (gap, pad) = (self.air(5.0), self.air(8.0));
        let q = self.soft(r);
        self.glass(r, q);
        let (text, dim, faint, card) = (self.pal.text, self.pal.dim, self.pal.faint, self.pal.card);
        let mut a = r.inset(pad, pad);
        let inner = |s: &Self, r: Rect| s.round(8.0 * u, r).min(11.0 * u);
        if cfg.home.notifications && !cfg.home.notes_aside {
            let side = a.cut_right(70.0 * u);
            a.cut_right(gap);
            let q = inner(self, side);
            self.fill(side, q, card);
            for n in 0..2 {
                let y = side.y + (10.0 + 19.0 * n as f32) * u;
                let c = tile(n + 2);
                self.fill(rect(side.x + 7.0 * u, y - 3.0 * u, 10.0 * u, 10.0 * u), 5.0 * u, c);
                self.line(side.x + 21.0 * u, y, 30.0 * u, dim);
                self.line(side.x + 21.0 * u, y + 6.5 * u, 41.0 * u, faint);
            }
        }
        let head = a.cut_top(12.0 * u);
        self.line(head.x, head.cy(), 40.0 * u, text);
        let mut x = head.right() - 10.0 * u;
        for (on, g) in [(cfg.home.desktop, g::SCREEN), (cfg.home.maps, g::PLACE), (cfg.home.planner, g::NOTE)] {
            if on {
                self.glyph(g, rect(x, head.y, 10.0 * u, head.h), 9.0, text);
                x -= 14.0 * u;
            }
        }
        a.cut_top(gap);
        if cfg.home.media {
            let m = a.cut_top(26.0 * u);
            a.cut_top(gap);
            let q = inner(self, m);
            let c = if cfg.look.album_colour { rgb(0xb5813f).alpha(0.62) } else { card };
            self.fill(m, q, c);
            let pic = rect(m.x + 4.0 * u, m.y + 4.0 * u, 18.0 * u, 18.0 * u);
            let pq = self.round(5.0 * u, pic).min(6.0 * u);
            self.out.push(Shape::Box { r: pic, q: pq, top: rgb(0xd98a5b), foot: rgb(0x8f9a5a), clip: None });
            self.line(pic.right() + 7.0 * u, m.cy() - 5.0 * u, 46.0 * u, text);
            self.line(pic.right() + 7.0 * u, m.cy() + 4.0 * u, m.w - 40.0 * u, dim.alpha(0.5));
        }
        if cfg.home.timer {
            let t = a.cut_top(14.0 * u);
            a.cut_top(gap);
            let q = inner(self, t);
            self.fill(t, q, card);
            for (glyph, r) in [g::TIMER, g::ALARM, g::STOPWATCH].into_iter().zip(t.columns(3, 0.0)) {
                self.glyph(glyph, r, 8.5, dim);
            }
        }
        if cfg.home.stash {
            for n in 0..2 {
                let y = a.y + (4.0 + 9.0 * n as f32) * u;
                self.fill(rect(a.x + u, y - 3.0 * u, 6.0 * u, 6.0 * u), 3.0 * u, dim);
                self.line(a.x + 12.0 * u, y, (64.0 - 18.0 * n as f32) * u, faint);
            }
        }
    }

    fn start(&mut self, at: &[(Island, Rect)], y: f32, h: f32, bottom: bool) {
        let (a, u, b) = (self.a, self.u, &self.cfg.bar);
        let (tile_side, step) = match b.start_size {
            StartSize::Small => (11.0, 16.0),
            StartSize::Normal => (14.0, 20.0),
            StartSize::Large => (18.0, 25.0),
        };
        let s = (190.0 * u, 100.0 * u);
        let pad = self.air(8.0).min(9.0 * u);
        let apps = at.iter().find(|p| p.0 == Island::Apps).map_or(a.cx(), |p| p.1.x);
        let edge = 7.0 * u;
        let x = match b.start_place {
            StartPlace::Bottom | StartPlace::Middle => a.cx() - s.0 / 2.0,
            StartPlace::Button => apps,
            StartPlace::Left => a.x + edge,
            StartPlace::Right => a.right() - edge - s.0,
        };
        let x = x.clamp(a.x + edge, (a.right() - edge - s.0).max(a.x + edge));
        let room = if bottom { y - a.y } else { a.bottom() - y - h };
        let tall = s.1.min(room - 12.0 * u);
        let top = match (b.start_place, bottom) {
            (StartPlace::Middle, _) => (a.cy() - tall / 2.0).max(a.y + 5.0 * u),
            (_, true) => y - 6.0 * u - tall,
            (_, false) => y + h + 6.0 * u,
        };
        let r = rect(x, top, s.0, tall);
        let q = self.soft(r);
        self.glass(r, q);
        let (dim, faint, well, track) = (self.pal.dim, self.pal.faint, self.pal.well, self.pal.track);
        let mut p = r.inset(pad, pad);
        let find = p.cut_top(13.0 * u);
        let q = self.round(6.0 * u, find);
        self.fill(find, q, well);
        self.glyph(g::SEARCH, rect(find.x + 4.0 * u, find.y, 9.0 * u, find.h), 7.5, dim);
        self.line(find.x + 17.0 * u, find.cy(), 60.0 * u, faint);
        p.cut_top(4.0 * u);
        let head = p.cut_top(8.0 * u);
        self.line(head.x + 2.0 * u, head.cy(), 34.0 * u, dim);
        if self.cfg.search.all_apps {
            let b = rect(head.right() - 40.0 * u, head.y, 40.0 * u, head.h);
            self.fill(b, b.h / 2.0, track);
            self.line(b.x + 8.0 * u, b.cy(), 24.0 * u, dim);
        }
        p.cut_top(4.0 * u);
        if self.cfg.search.recent {
            let low = p.cut_bottom(11.0 * u);
            for (n, half) in low.columns(2, 6.0 * u).into_iter().enumerate() {
                self.glyph(g::FILE, rect(half.x, half.y, 9.0 * u, half.h), 8.0, dim);
                self.line(half.x + 13.0 * u, half.cy(), (48.0 - 8.0 * n as f32) * u, faint);
            }
            p.cut_bottom(3.0 * u);
        }
        let cols = ((p.w / u) / step).floor().max(1.0) as usize;
        let fits = ((p.h / u + step - tile_side) / step).floor().max(1.0) as usize;
        let rows = if b.start_folded { fits.min(b.start_fold_rows as usize) } else { fits };
        let wide = p.w / cols as f32;
        for n in 0..cols * rows {
            // The last row is not full: nobody has pinned exactly that many.
            if rows > 1 && n >= cols * rows - 2 {
                break;
            }
            let c = rect(p.x + (n % cols) as f32 * wide, p.y + (n / cols) as f32 * step * u, wide, tile_side * u).center(tile_side * u, tile_side * u);
            let q = self.round(4.0 * u, c).min(5.0 * u);
            self.fill(c, q, tile(n * 5 + n / cols));
        }
    }

    fn shelf(&mut self, y: f32, h: f32, bottom: bool) {
        let (a, u) = (self.a, self.u);
        let s = (230.0 * u, 88.0 * u);
        let r = rect(a.cx() - s.0 / 2.0, if bottom { y - 6.0 * u - s.1 } else { y + h + 6.0 * u }, s.0, s.1);
        let q = self.soft(r);
        self.glass(r, q);
        let (card, accent) = (self.pal.card, self.pal.accent);
        let mut p = r.inset(8.0 * u, 8.0 * u);
        let l = &self.cfg.library;
        if l.shelf {
            let side = if l.shelf_left { p.cut_left(46.0 * u) } else { p.cut_right(46.0 * u) };
            if l.shelf_left {
                p.cut_left(6.0 * u)
            } else {
                p.cut_right(6.0 * u)
            };
            let q = self.round(7.0 * u, side).min(9.0 * u);
            self.fill(side, q, card);
            self.glyph(g::PIN, rect(side.x, side.y + 3.0 * u, side.w, 9.0 * u), 8.0, accent);
            for n in 0..2 {
                self.fill(rect(side.x + 8.0 * u, side.y + (16.0 + 28.0 * n as f32) * u, side.w - 16.0 * u, 24.0 * u), 4.0 * u, tile(n + 3));
            }
        }
        for (n, c) in p.columns(((p.w / u) / 34.0) as usize, 5.0 * u).into_iter().enumerate() {
            for k in 0..2 {
                self.fill(rect(c.x, c.y + 37.0 * u * k as f32, c.w, 33.0 * u), 4.0 * u, tile(n * 2 + k).alpha(0.8));
            }
        }
    }
}

/// The islands offered at the first start.
pub const LIKED: [Island; 8] = [Island::Weather, Island::System, Island::Clip, Island::Charge, Island::Games, Island::Ai, Island::Calculator, Island::Snip];

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State::new(Config::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, lang: smooth_core::i18n::EN, accent: None })
    }
    #[test]
    fn a_picture_shows_what_changes() {
        let st = state();
        let look = |c: &Config, s| compose(&st, c, s, SCREEN, UNIT);
        let base = Config::default();
        type Change = (Show, fn(&mut Config));
        let all: &[Change] = &[
            (Show::Bar, |c| c.bar.edge = Edge::Top),
            (Show::Bar, |c| c.bar.stand = Stand::Dock),
            (Show::Bar, |c| c.bar.stand = Stand::Strip),
            (Show::Bar, |c| c.general.size = Size::Large),
            (Show::Home, |c| c.look.theme = if c.look.theme == Theme::Light { Theme::Dark } else { Theme::Light }),
            (Show::Home, |c| c.look.air = Air::Airy),
            (Show::Home, |c| c.look.roundness = Roundness::Sharp),
            (Show::Home, |c| c.look.album_colour ^= true),
            (Show::Home, |c| c.bar.dynamic ^= true),
            (Show::Home, |c| c.home.media ^= true),
            (Show::Home, |c| c.home.timer ^= true),
            (Show::Home, |c| c.home.stash ^= true),
            (Show::Home, |c| c.home.notifications ^= true),
            (Show::Home, |c| c.notes_to(true)),
            (Show::Note, |c| c.notes_to(true)),
            (Show::Home, |c| c.home.planner ^= true),
            (Show::Home, |c| c.home.maps ^= true),
            (Show::Home, |c| c.home.desktop ^= true),
            (Show::Window, |c| c.bar.hide = Hide::Always),
            (Show::Window, |c| c.bar.reserve_space ^= true),
            (Show::Inside(Island::Pill), |c| c.bar.pill = PillSize::Long),
            (Show::Inside(Island::Apps), |c| c.bar.apps_most = 10),
            (Show::Inside(Island::Clip), |c| c.bar.clip_mask ^= true),
            (Show::Inside(Island::Disk), |c| c.bar.disk = DiskShows::Activity),
            (Show::Inside(Island::Timer), |c| c.bar.count_icon ^= true),
            (Show::Inside(Island::Clock), |c| c.general.clock = Clock::H12),
            (Show::Inside(Island::Weather), |c| c.weather.units = Units::Fahrenheit),
            (Show::Inside(Island::Weather), |c| c.weather.air_bar ^= true),
            (Show::Inside(Island::Layout), |c| c.bar.layout_flag ^= true),
            (Show::Inside(Island::Layout), |c| c.bar.layout_latin ^= true),
            (Show::Inside(Island::Layout), |c| c.bar.layout_letters = LayoutLetters::Two),
            (Show::Inside(Island::Layout), |c| c.bar.layout_apart(!c.bar.order.contains(&Island::Layout))),
            (Show::Inside(Island::Charge), |c| c.bar.charge_name ^= true),
            (Show::Inside(Island::Charge), |c| c.bar.charge_icon ^= true),
            (Show::Inside(Island::Charge), |c| c.bar.charge_percent ^= true),
            (Show::Inside(Island::Charge), |c| c.bar.charge_color ^= true),
            (Show::Inside(Island::Charge), |c| c.bar.charge_style = ChargeStyle::Arc),
            (Show::Isle(Island::Calculator), |c| c.bar.order.push(Island::Calculator)),
            (Show::Label, |c| c.bar.labels ^= true),
            (Show::Many, |c| c.bar.apps_fit = AppsFit::Shrink),
            (Show::Game, |c| c.games.step_aside ^= true),
            (Show::Shelf, |c| c.library.shelf ^= true),
            (Show::Start, |c| c.bar.start_size = StartSize::Large),
            (Show::Start, |c| c.bar.start_place = StartPlace::Right),
            (Show::Start, |c| c.search.recent ^= true),
            (Show::Start, |c| c.search.all_apps ^= true),
            (Show::Note, |c| c.alerts.place = AlertPlace::Corner),
            (Show::Note, |c| c.alerts.place = AlertPlace::Island),
            (Show::Note, |c| c.alerts.do_not_disturb ^= true),
            (Show::Shot, |c| c.alerts.shots ^= true),
            (Show::Volume, |c| c.general.media_keys ^= true),
            (Show::Week, |c| c.general.week_starts_monday ^= true),
            (Show::Shake, |c| c.general.shake_pointer ^= true),
            (Show::Taskbar, |c| c.general.replace_taskbar ^= true),
        ];
        for (n, (show, change)) in all.iter().enumerate() {
            let mut c = base.clone();
            change(&mut c);
            assert!(look(&base, *show) != look(&c, *show), "{n}: {show:?} looks the same");
        }
    }
    #[test]
    fn the_picture_stays_on_its_screen() {
        let st = state();
        let mut c = Config::default();
        c.bar.order = Island::ALL.to_vec();
        for size in [Size::Small, Size::Larger] {
            c.general.size = size;
            for show in [Show::Bar, Show::Isles, Show::Isle(Island::Snip), Show::Inside(Island::Charge)] {
                for s in compose(&st, &c, show, SCREEN, UNIT) {
                    if let Shape::Text { r, s, .. } = s {
                        assert!(r.x >= SCREEN.x - 1.0 && r.right() <= SCREEN.right() + 1.0, "{show:?} {size:?} {s} {r:?}");
                    }
                }
            }
        }
    }
}
