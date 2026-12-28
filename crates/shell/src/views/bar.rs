//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::with_round;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, ChargeStyle, Count, Detail, DiskShows, Island, LayoutLetters, Rim};
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, tr, unit, weekday_short};
use smooth_core::{rect, Rect};

/// Every island is as high as the pill, so that they line up.
pub const H: f32 = 44.0;
pub const PILL_H: f32 = 44.0;
/// The place of one icon.
pub fn slot() -> f32 {
    super::room(42.0)
}
/// The line between Start and the apps, with its room.
pub const DIVIDER: f32 = 8.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 28.0;
const SHOT_GAP: f32 = 8.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);
/// Two lines in the pill: a name and what goes with it, together in the middle.
const LINE1: f32 = PILL_H / 2.0 - 17.0;
const LINE2: f32 = PILL_H / 2.0;

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
    /// From top to bottom, at the left or the right of the screen; and how wide it is there, or has to be.
    down: bool,
    wide: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        self.put(w, w, f);
    }
    /// The same for what is not as high as wide; the height only counts from top to bottom.
    fn put(&mut self, w: f32, h: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = if self.down { rect(((self.wide - w) / 2.0).round(), self.x, w, h) } else { rect(self.x, 0.0, w, self.h) };
        match &mut self.ui {
            Some(ui) => f(ui, r),
            None => self.wide = self.wide.max(w),
        }
        self.x += if self.down { h } else { w };
    }
    /// A thin line between two things.
    fn line(&mut self, alpha: f32) {
        let (down, col) = (self.down, self.c.text.alpha(alpha));
        if down {
            self.put(16.0, 1.5, |ui, r| ui.p.fill(r, 0.75, col));
        } else {
            self.add(1.5, |ui, r| ui.p.fill(rect(r.x, r.cy() - 7.0, r.w, 14.0), 0.75, col));
        }
    }
    /// Room, as much as the user wants (Settings → Appearance → Airiness).
    fn gap(&mut self, w: f32) {
        self.x += super::air(w) * if self.down { 0.75 } else { 1.0 };
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        if self.down {
            // As large as fits: every upright island is as wide as the others.
            let mut size = size.min(12.5);
            let (lines, room) = (self.broken(s, size, weight), self.broken(like, size, weight));
            let widest = |size: f32| lines.iter().chain(&room).map(|l| self.sh.measure(l, size, weight, None).0).fold(0.0, f32::max);
            while size > 8.0 && widest(size) > H - 6.0 {
                size -= 0.5;
            }
            let w = widest(size).ceil() + 1.0;
            for n in 0..lines.len().max(room.len()) {
                self.put(w, (size * 1.35).round(), |ui, r| ui.center(lines.get(n).map_or("", |l| l), r, size, weight, col));
            }
            return;
        }
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    /// Words one under another where they would be wider than an upright island.
    fn broken(&self, s: &str, size: f32, weight: u16) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for w in s.split_whitespace() {
            match out.last_mut() {
                Some(l) if self.sh.measure(&format!("{l} {w}"), size, weight, None).0 <= H - 6.0 => *l += &format!(" {w}"),
                _ => out.push(w.into()),
            }
        }
        out
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st) } else { H };
    let down = st.cfg.bar.upright(i);
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h, down, wide: 0.0 };
    island(&mut f, st, ctx, i);
    if down {
        return if f.x > 0.0 { (H, f.x.ceil()) } else { (0.0, 0.0) };
    }
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 64.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, down) = (ui.st, ui.ctx, ui.c, ui.st.cfg.bar.upright(i));
    let (wide, h) = (ui.p.area().w, if down { H } else { ui.p.area().h });
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h.min(a.w) / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::of(i)));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            // Pointing at the language opens the list of layouts, as in Windows.
            Island::Layout => Some(String::new()),
            Island::Snip => Some(format!("{}\tWin+Shift+S", tr("Take a screenshot"))),
            Island::Air => Some(match (&st.air, st.cfg.weather.air_key.is_empty()) {
                (Some(_), _) => format!("{}: {}", tr("Air quality"), s.detail),
                (None, true) => format!("{}\n{}", tr("Air quality"), tr("Connect IQAir")),
                (None, false) => tr("Air quality").into(),
            }),
            // More of it than fits on the island.
            Island::Clip if st.cfg.bar.clip_name => Some(format!("{}\tWin+V", tr("What you copied"))),
            Island::Clip => Some(format!("{}\n{}\tWin+V", if s.detail.is_empty() { tr("Nothing here yet") } else { &s.detail }, tr("What you copied"))),
            _ if st.cfg.worded(i) == Some(false) => {
                let name = super::settings::island_name(i);
                Some(if s.detail.is_empty() { name.into() } else { format!("{name}: {}", s.detail) })
            }
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h, down, wide }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", load(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => load(s.cpu),
        Island::Disk => shown_disk(st).map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {} {}", d.letter, bytes(d.free), tr("free")),
            DiskShows::Activity => format!("{}: {} {}", d.letter, load(d.busy), tr("active")),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Charge => st.charged.iter().map(|d| format!("{} {}%", d.name, d.level)).collect::<Vec<_>>().join(", "),
        Island::Weather => st.weather.as_ref().map_or(String::new(), |w| match weather_air(st) {
            Some(a) => format!("{}, {} {}", degrees(st, w.temp), tr("Air quality"), a.aqi),
            None => degrees(st, w.temp),
        }),
        Island::Layout => st.layout.as_ref().map_or(String::new(), |l| l.name.clone()),
        Island::Air => st.air.as_ref().map_or(String::new(), |a| format!("{}, {}", a.aqi, super::widgets::air_name(a.level()))),
        Island::Clip if st.cfg.bar.clip_name => String::new(),
        Island::Clip => copied(st).map_or(String::new(), |t| short(&unread(st, t.line()), 160)),
        Island::System if st.cfg.bar.gauges.shown().next().is_none() => tr("Resources").into(),
        Island::System => st.cfg.bar.gauges.shown().map(|p| format!("{}: {}", super::settings::island_name(p), detail(st, p))).collect::<Vec<_>>().join("; "),
        _ => String::new(),
    }
}

/// The text that was copied last. A picture copied since is no text, and leaves it there.
fn copied(st: &State) -> Option<&smooth_core::stash::StashItem> {
    // Codes to log in with are nobody's business on a bar that is always in sight.
    st.stash.items.iter().filter(|i| matches!(i.kind, smooth_core::stash::StashKind::Text(_)) && !i.line().is_empty()).max_by_key(|i| i.at)
}
/// A copied text as the bar may say it.
fn unread(st: &State, s: String) -> String {
    if st.cfg.bar.clip_mask {
        smooth_core::stash::masked(&s)
    } else {
        s
    }
}
/// The air as the island of the weather says it: not when the air has an island of its own.
fn weather_air(st: &State) -> Option<&smooth_core::feeds::Air> {
    st.air.as_ref().filter(|_| st.cfg.weather.air_bar && !st.cfg.bar.order.contains(&Island::Air))
}
/// No more than `n` characters of it.
fn short(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some((at, _)) => format!("{}…", s[..at].trim_end()),
        None => s.into(),
    }
}

/// What the notification says, and what a click on it does.
pub fn toast(st: &State) -> Option<(String, Act)> {
    let t = st.toast.as_ref()?;
    let act = match &t.to {
        To::Sender => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::Update => Act::Open(What::Update),
    };
    Some((format!("{}: {}. {}", t.note.app, t.note.title, t.note.body), act))
}
/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => toast(st)?,
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Timer | Island::Alarm => Some((super::settings::island_name(i).to_string(), Act::Toggle(What::Home))),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Games => w("Games"),
        Island::Charge => w("Devices battery"),
        Island::System => w("Resources"),
        Island::Weather => Some((tr("Weather").to_string(), Act::Toggle(What::Weather))),
        Island::Layout => Some((tr("Keyboard layout").to_string(), Act::NextLayout)),
        Island::Calculator => Some((tr("Calculator").to_string(), Act::Url("calc.exe".into()))),
        Island::Snip => Some((tr("Take a screenshot").to_string(), Act::Snip)),
        Island::Clip => Some((tr("What you copied").to_string(), Act::Toggle(What::Clips))),
        // Without a key or a town there is nothing to show yet, but a place to set them.
        Island::Air => Some((tr("Air quality").to_string(), if st.air.is_some() { Act::Toggle(What::Widget(Island::Air)) } else { Act::Open(What::Settings(crate::state::Page::Feeds)) })),
        Island::Clean => Some((tr("Cleaning").to_string(), Act::Open(What::Settings(crate::state::Page::Clean)))),
        Island::Status | Island::Apps | Island::Tray | Island::Shelf => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

/// The drive working the hardest, the one Windows is on when none works harder.
pub fn busiest_disk(st: &State) -> Option<&smooth_platform::stats::Disk> {
    let system = std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).unwrap_or('C').to_ascii_uppercase();
    st.stats.disks.iter().max_by(|a, b| a.busy.total_cmp(&b.busy).then((a.letter.to_ascii_uppercase() == system).cmp(&(b.letter.to_ascii_uppercase() == system))))
}
/// The drive the disk island speaks of: the first for its free space, the busiest for how hard it works.
fn shown_disk(st: &State) -> Option<&smooth_platform::stats::Disk> {
    match st.cfg.bar.disk {
        DiskShows::Free => st.stats.disks.first(),
        DiskShows::Activity => busiest_disk(st),
    }
}
pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
/// How hard a part of the computer works, with its tenth: 41,3%.
pub fn load(v: f32) -> String {
    let s = format!("{:.1}%", v.clamp(0.0, 1.0) * 100.0);
    if smooth_core::i18n::comma() {
        s.replace('.', ",")
    } else {
        s
    }
}
/// As wide as a load can be, for the room it takes on the bar.
const LOAD_WIDE: &str = "88,8%";
/// A gas mask, for the quality of the air: a head with two glasses, a filter in front and one on each side.
pub fn gas_mask(ui: &Ui, r: Rect, col: Color) {
    let k = r.w.min(r.h) / 16.0;
    let at = |x: f32, y: f32, q: f32, col: Color| ui.p.circle(r.cx() + (x - 8.0) * k, r.cy() + (y - 8.0) * k, q * k, col);
    let dark = smooth_core::color::rgb(0x101014);
    for x in [2.7, 13.3] {
        at(x, 11.4, 2.5, col);
    }
    at(8.0, 6.6, 6.1, col);
    at(8.0, 11.6, 4.0, col);
    for x in [5.4, 10.6] {
        at(x, 6.2, 2.0, dark);
    }
    // The filter in front, seen as a ring.
    at(8.0, 11.9, 2.3, dark);
    at(8.0, 11.9, 1.2, col);
}
/// The colours the index of the air is known by.
pub fn air_color(level: usize) -> Color {
    smooth_core::color::rgb([0x4ade80, 0xfacc15, 0xfb923c, 0xf87171, 0xa78bfa, 0xbe4b6c][level.min(5)])
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
/// Some players send their own logo where the cover goes: a shape on nothing, see-through in the corners.
fn logo_like(p: &smooth_platform::image::Pixels) -> bool {
    let (w, h) = (p.w as usize, p.h as usize);
    if w < 2 || h < 2 || p.bgra.len() < w * h * 4 {
        return false;
    }
    let alpha = |x: usize, y: usize| p.bgra[(y * w + x) * 4 + 3];
    [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().filter(|&&(x, y)| alpha(x, y) < 128).count() >= 3
}
/// The layout as the user wants it written (Settings → Keyboard layout).
pub fn layout_short(st: &State, l: &smooth_platform::keyboard::Layout) -> String {
    layout_text(l, st.cfg.bar.layout_letters, st.cfg.bar.layout_latin)
}
/// Three letters as the Windows taskbar shows them, ENG and in Russian or Ukrainian РУС, or two: EN, РУ; with `latin` RUS and RU.
pub fn layout_text(l: &smooth_platform::keyboard::Layout, letters: LayoutLetters, latin: bool) -> String {
    use smooth_core::i18n::code;
    let two = letters == LayoutLetters::Two;
    let native = match l.code.as_str() {
        "rus" => Some(("РУС", "РУ")),
        "ukr" => Some(("УКР", "УК")),
        "bel" => Some(("БЕЛ", "БЕ")),
        _ => None,
    };
    match native.filter(|_| !latin && matches!(code(), "ru" | "uk")) {
        Some((three, short)) => if two { short } else { three }.into(),
        None if l.code.is_empty() => "?".into(),
        None if two && !l.short.is_empty() => l.short.to_uppercase(),
        None if two => l.code.chars().take(2).collect::<String>().to_uppercase(),
        None => l.code.to_uppercase(),
    }
}
/// Room for the widest of the layouts there are, so that switching moves nothing on the bar.
fn layout_room(sh: &Shared, st: &State, size: f32) -> f32 {
    let usual: &[&str] = if st.cfg.bar.layout_letters == LayoutLetters::Two { &["РУ", "EN"] } else { &["РУС", "ENG"] };
    let mut w = usual.iter().map(|s| sh.measure(s, size, 600, None).0).fold(0.0, f32::max);
    for l in st.layouts.iter().chain(st.layout.iter()) {
        w = w.max(sh.measure(&layout_short(st, l), size, 600, None).0);
    }
    w.ceil() + 2.0
}
/// The flag of the layout's country if the user wants it, and its letters.
fn layout_mark(f: &mut Flow, st: &State, l: &smooth_platform::keyboard::Layout, size: f32) {
    if st.cfg.bar.layout_flag {
        let (h, w) = (14.0, (14.0 * super::flags::RATIO).round());
        f.add(w, |ui, r| super::flags::draw(ui.p, &ui.c, &l.country, r.center(w, h)));
        f.gap(8.0);
    }
    let short = layout_short(st, l);
    let (w, col) = (layout_room(f.sh, st, size), f.c.text);
    f.add(w, |ui, r| ui.center(&short, r, size, 600, col));
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

/// A glyph for each kind of device.
pub fn device_glyph(k: smooth_platform::charge::Kind) -> char {
    use smooth_platform::charge::Kind;
    match k {
        Kind::Headset => g::HEADPHONES,
        Kind::Mouse => g::MOUSE,
        Kind::Keyboard => g::KEYBOARD,
        Kind::Gamepad => g::GAMEPAD,
        Kind::Phone => g::PHONE,
        Kind::Speaker => g::SPEAKER,
        Kind::Other => g::BLUETOOTH,
    }
}

/// A battery as on a Mac: it fills up, and may say how full it is inside.
pub fn battery(ui: &Ui, r: Rect, level: u8, charging: bool, digits: bool) {
    battery_as(ui, r, level, charging, digits, false)
}

/// The three states of a battery, for those who want them in colour.
fn by_level(c: Palette, level: u8) -> Color {
    match level {
        0..=32 => c.bad,
        33..=65 => c.warn,
        _ => c.good,
    }
}
/// How full a level looks: green while charging, red and amber when low; grey when the device sleeps.
fn charge_color(ui: &Ui, level: u8, charging: bool, asleep: bool) -> Color {
    let c = ui.c;
    match level {
        _ if asleep => c.text.alpha(0.38),
        _ if ui.st.cfg.bar.charge_color => by_level(c, level),
        _ if charging => c.good,
        0..=10 => c.bad,
        11..=20 => c.warn,
        _ => c.text.alpha(0.92),
    }
}

/// A battery; one that sleeps (its last known level) is drawn faint.
pub fn battery_as(ui: &Ui, r: Rect, level: u8, charging: bool, digits: bool, asleep: bool) {
    let c = ui.c;
    let v = level.min(100) as f32 / 100.0;
    let body = rect(r.x, r.y, r.w - 3.0, r.h);
    let col = charge_color(ui, level, charging, asleep);
    let edge = c.text.alpha(if asleep { 0.42 } else { 0.95 });
    // A battery has its own shape, however round the interface is: with round ends it looks like a sausage.
    with_round(1.0, || {
        ui.p.stroke(body, 3.5, 1.2, edge);
        ui.p.fill(rect(body.right() + 0.8, body.cy() - 2.5, 2.2, 5.0), 1.1, edge);
    });
    let inner = body.inset(2.0, 2.0);
    // Behind a number the filling steps back, or its edge would cut through the digits.
    let col = match level {
        _ if !digits => col,
        _ if !asleep && (charging || level <= 20 || ui.st.cfg.bar.charge_color) => col.alpha(0.5),
        _ => col.alpha(0.3),
    };
    if v > 0.0 {
        with_round(1.0, || ui.p.fill(rect(inner.x, inner.y, (inner.w * v).max(2.5), inner.h), 1.8, col));
    }
    if digits {
        let ink = if asleep { c.dim } else { c.text };
        ui.center(&level.to_string(), rect(body.x, body.y - 0.5, body.w, body.h), (r.h * 0.66).min(10.5), 700, ink);
    }
    if charging {
        ui.p.icon(g::BOLT, rect(body.right() - 9.0, body.y - 7.0, 10.0, 10.0), 8.0, c.good);
    }
}

/// The other look: half a ring that fills from left to right, with the percent in its bowl.
pub fn half_ring(ui: &Ui, r: Rect, level: u8, charging: bool, asleep: bool) {
    let c = ui.c;
    let v = level.min(100) as f32 / 100.0;
    let radius = (r.w / 2.0 - 1.5).min(r.h * 0.55);
    let (x, y) = (r.cx(), r.cy() + radius * 0.5);
    let width = 2.2;
    ui.p.arc(x, y, radius, width, 0.75, 1.25, c.text.alpha(0.16));
    if v > 0.0 {
        ui.p.arc(x, y, radius, width, 0.75, 0.75 + 0.5 * v.max(0.03), charge_color(ui, level, charging, asleep));
    }
    let ink = if asleep { c.dim } else { c.text };
    let size = if level >= 100 { 8.0 } else { 9.5 };
    ui.center(&level.to_string(), rect(r.x, y - size - 1.0, r.w, size + 2.0), size, 700, ink);
    if charging {
        ui.p.icon(g::BOLT, rect(x - 3.5, y + 0.5, 7.0, 7.0), 6.5, c.good);
    }
}

/// The room at the ends of an island whose content is nearly as high as it is.
fn ends(v: f32) -> f32 {
    super::clear(v, 14.0, 42.0)
}
fn charge(f: &mut Flow, st: &State) {
    let (c, b) = (f.c, &st.cfg.bar);
    // Names are too long for an upright island; the icon tells the device there.
    let (name, icon) = (b.charge_name && !f.down, b.charge_icon || b.charge_name && f.down);
    f.gap(ends(12.0));
    if st.charged.is_empty() {
        f.add(30.0, |ui, r| battery(ui, r.center(30.0, 15.0), 0, false, false));
        f.gap(ends(12.0));
        return;
    }
    for (n, d) in st.charged.iter().enumerate() {
        if n > 0 {
            f.gap(12.0);
        }
        if icon || !name && !b.charge_percent {
            let ink = match d.asleep {
                true => c.dim,
                false if b.charge_color => by_level(c, d.level),
                false => c.text,
            };
            f.icon(device_glyph(d.kind), 14.0, ink);
            f.gap(4.0);
        }
        if name {
            f.text(&short_name(&d.name), 12.5, 500, if d.asleep { c.dim } else { c.text });
            f.gap(8.0);
        }
        let (level, charging, digits, asleep) = (d.level, d.charging, b.charge_percent, d.asleep);
        match b.charge_style {
            ChargeStyle::Arc => f.add(28.0, |ui, r| half_ring(ui, r.center(28.0, 26.0), level, charging, asleep)),
            ChargeStyle::Battery => f.add(if digits { 31.0 } else { 26.0 }, |ui, r| battery_as(ui, r.center(r.w, if digits { 15.0 } else { 13.0 }), level, charging, digits, asleep)),
        }
    }
    f.gap(ends(12.0));
}
/// The pinned games as covers, and the way to all of them.
fn shelf(f: &mut Flow, st: &State) {
    let v = super::games::kept(st);
    f.gap(ends(8.0));
    for i in &v {
        // Upright islands have their covers one under another.
        f.put(30.0, 40.0, |ui, r| super::games::small_cover(ui, i, r.center(26.0, 37.0)));
    }
    if !v.is_empty() {
        f.gap(4.0);
    }
    let up = match (st.cfg.bar.rim(Island::Shelf), v.is_empty()) {
        (_, true) => g::GAMEPAD,
        (Rim::Bottom, _) => g::UP,
        (Rim::Top, _) => g::DOWN,
        (Rim::Left, _) => g::RIGHT,
        (Rim::Right, _) => g::LEFT,
    };
    f.put(28.0, 30.0, |ui, r| {
        let q = r.center(28.0, 30.0);
        ui.p.icon(up, q, if up == g::GAMEPAD { 16.0 } else { 11.0 }, ui.c.dim);
        ui.spot(q, tr("All games"), 10.0, Act::Toggle(What::Widget(Island::Shelf))).tip = Some(tr("All games").into());
    });
    f.gap(8.0);
}

/// Names of devices are long; the bar has room for the part that tells them apart.
fn short_name(n: &str) -> String {
    let n = n.trim_start_matches("Razer ").trim_start_matches("ROG ").trim_end_matches(" White Edition");
    n.chars().take(16).collect()
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(4.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(4.0);
}

/// An island as nothing but its icon, which still says the most of it: how full, how warm, whether anything goes on.
fn mark(f: &mut Flow, st: &State, i: Island) {
    let (c, s) = (f.c, &st.stats);
    match i {
        Island::Memory => gauge(f, if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 }, g::MEMORY),
        Island::Cpu => gauge(f, s.cpu, g::CPU),
        Island::Disk => {
            let d = shown_disk(st).cloned().unwrap_or_default();
            let free = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
            gauge(f, if st.cfg.bar.disk == DiskShows::Free { free } else { d.busy }, g::DISK);
        }
        Island::Network => {
            // An arrow lights up while something really comes or goes.
            let lit = |v: f64| if v > 50_000.0 { c.accent } else { c.dim };
            let (down, up) = (lit(s.down), lit(s.up));
            f.add(24.0, |ui, r| {
                ui.center("↓", rect(r.x, r.y, 12.0, r.h), 15.0, 600, down);
                ui.center("↑", rect(r.x + 12.0, r.y, 12.0, r.h), 15.0, 600, up);
            });
        }
        Island::Weather => {
            let (sky, col) = st.weather.as_ref().map_or((sky_glyph(Sky::Cloudy, true), c.dim), |w| (sky_glyph(w.sky, w.day), c.text));
            f.add(24.0, |ui, r| ui.center(sky, r, 17.0, 400, col));
        }
        Island::Air => {
            let col = st.air.as_ref().map_or(c.dim, |a| air_color(a.level()));
            f.add(24.0, |ui, r| gas_mask(ui, r.center(20.0, 20.0), col));
        }
        Island::Layout => {
            if let Some(l) = &st.layout {
                let (h, w) = (16.0, (16.0 * super::flags::RATIO).round());
                f.add(24.0, |ui, r| super::flags::draw(ui.p, &ui.c, &l.country, r.center(w, h)));
            }
        }
        Island::Games => f.add(24.0, |ui, r| {
            let icon = games_icon(st);
            ui.picture(&icon, r.center(24.0, 24.0));
        }),
        _ => {
            let glyph = match i {
                Island::Github => g::CODE,
                Island::ScreenTime => g::TIMER,
                Island::Calculator => g::CALC,
                Island::Snip => g::CROP,
                Island::Clip => g::PASTE,
                _ => g::BROOM,
            };
            f.add(24.0, |ui, r| ui.p.icon(glyph, r, 16.0, c.text));
        }
    }
}
/// Round, and the icon as far from every side.
fn iconic(f: &mut Flow, st: &State, i: Island) {
    let shown: Vec<Island> = if i == Island::System { st.cfg.bar.gauges.shown().collect() } else { vec![i] };
    let side = (H - 24.0) / 2.0;
    f.x = side;
    match i {
        Island::Charge => {
            // One icon for each device, in the colour of its battery.
            for (n, d) in st.charged.iter().enumerate() {
                f.x += if n > 0 { 4.0 } else { 0.0 };
                f.add(24.0, |ui, r| ui.p.icon(device_glyph(d.kind), r, 16.0, charge_color(ui, d.level, d.charging, d.asleep)));
            }
            if st.charged.is_empty() {
                f.add(24.0, |ui, r| battery(ui, r.center(24.0, 13.0), 0, false, false));
            }
        }
        _ if shown.is_empty() => {
            let c = f.c;
            f.add(24.0, |ui, r| ui.p.icon(g::SPEED, r, 16.0, c.dim));
        }
        _ => {
            for (n, p) in shown.into_iter().enumerate() {
                f.x += if n > 0 { 8.0 } else { 0.0 };
                mark(f, st, p);
            }
        }
    }
    f.x += side;
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    // The rings of the AI limits are drawn with the rest of them, below.
    if st.cfg.worded(i) == Some(false) && i != Island::Ai {
        if i == Island::Layout && st.layout.as_ref().is_none_or(|l| l.count < 2) {
            return;
        }
        return iconic(f, st, i);
    }
    spelled(f, st, ctx, i)
}
/// An island with all it says.
fn spelled(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Charge => return charge(f, st),
        Island::Layout => return layout(f, st),
        Island::System => return gauges(f, st, ctx),
        Island::Shelf => return shelf(f, st),
        Island::Timer | Island::Alarm => {
            f.gap(12.0);
            if st.counting(i) {
                count(f, st, i);
            } else {
                ready(f, st, i);
            }
            f.gap(8.0);
            return;
        }
        Island::Status => {
            f.gap(4.0);
            // Each thing its own button, as in Windows; pointing at one says what its keys are.
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, tip: Option<String>, pad: (f32, f32), draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(pad.0);
                draw(f);
                f.gap(pad.1);
                let r = if f.down { rect(4.0, from, f.wide - 8.0, f.x - from) } else { rect(from, 4.0, f.x - from, f.h - 8.0) };
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Isle(Island::Status)));
                    s.detail = detail;
                    s.tip = tip;
                }
            };
            let wide = (8.0, 8.0);
            let icon = (4.0, 4.0);
            // As in Windows: only when there is another layout to switch to. Pointing opens the list. With an island
            // of its own, it is there instead.
            if let Some(l) = st.layout.as_ref().filter(|l| l.count > 1 && !st.cfg.bar.order.contains(&Island::Layout)) {
                // Every layout takes the same room, so switching does not move the clock.
                chunk(f, tr("Keyboard layout"), l.name.clone(), Act::NextLayout, Some(String::new()), wide, &mut |f| layout_mark(f, st, l, 12.0));
            }
            if let Some(app) = st.in_use.camera.first() {
                let who = tr("Camera in use: {}").replace("{}", &st.app_name(app));
                chunk(f, tr("Camera"), who.clone(), Act::Url("ms-settings:privacy-webcam".into()), Some(who), icon, &mut |f| f.icon(g::CAMERA, 13.0, c.good));
            }
            // Microphone, network and sound in one button that opens the quick settings, as before.
            let mic = !st.sound.input.is_empty() || !st.in_use.microphone.is_empty();
            let off = st.sound.mic_muted && !st.sound.input.is_empty();
            let listening = st.in_use.microphone.first().map(|a| st.app_name(a));
            let name = if st.net.name.is_empty() { tr("Not connected").to_string() } else { st.net.name.clone() };
            let out = st.sound.devices.iter().find(|d| d.id == st.sound.device).map_or(tr("Sound"), |d| d.name.as_str());
            let level = if st.sound.muted { tr("Off").to_string() } else { percent(st.sound.volume) };
            let mut head = format!("{name}\n{out}: {level}");
            if mic {
                let state = if off { tr("Microphone is off").to_string() } else { tr("Microphone is on").to_string() };
                head += &match &listening {
                    Some(app) if !off => format!("\n{state} · {}", tr("Listening: {}").replace("{}", app)),
                    _ => format!("\n{state}"),
                };
            }
            let mut tip = format!("{head}\n{}\tWin+A\n{}\t{}", tr("Quick settings"), tr("Volume"), tr("Mouse wheel"));
            if mic {
                tip += &format!("\n{}\tWin+Alt+K", tr("Microphone"));
            }
            chunk(f, tr("Quick settings"), format!("{name}, {level}"), Act::Toggle(What::Quick(Quick::Main)), Some(tip), wide, &mut |f| {
                if mic {
                    // Switched off: worth seeing, so nobody talks into a dead microphone.
                    let col = match () {
                        _ if off => c.bad.mix(c.dim, 0.35),
                        _ if listening.is_some() => c.warn,
                        _ => c.text,
                    };
                    f.icon(if off { g::MIC_OFF } else { g::MIC }, 14.0, col);
                    f.gap(8.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
            });
            if let Some(b) = &st.battery {
                let says = format!("{}: {}%", tr("Battery"), b.percent);
                chunk(f, tr("Battery"), says.clone(), Act::Toggle(What::Quick(Quick::Power)), Some(says), icon, &mut |f| {
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(4.0);
                    f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
                });
            }
            // Date and time in one button: pointing opens the calendar, a click keeps it open.
            let when = format!("{}, {}", smooth_core::i18n::long_date(day), st.clock(minutes(st.now)));
            chunk(f, tr("Calendar"), when, Act::Toggle(What::Calendar), Some(String::new()), wide, &mut |f| {
                // The day of the week quiet, the date clear, then a thin line before the time.
                f.text(weekday_short(day.weekday()), 12.5, 500, c.dim);
                f.gap(4.0);
                f.text(&day.d.to_string(), 13.0, 600, c.text);
                f.gap(8.0);
                f.line(0.24);
                f.gap(8.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(4.0);
            return;
        }
        _ => {}
    }
    f.gap(12.0);
    match i {
        Island::Weather => match &st.weather {
            Some(w) => {
                f.text(sky_glyph(w.sky, w.day), 15.0, 400, c.text);
                f.gap(8.0);
                f.sized(&degrees(st, w.temp), "-88°", 13.0, 600, c.text);
                if let Some(a) = weather_air(st) {
                    f.gap(8.0);
                    f.add(17.0, |ui, r| gas_mask(ui, r.center(17.0, 17.0), air_color(a.level())));
                    f.gap(5.0);
                    f.sized(&a.aqi.to_string(), "88", 13.0, 600, c.text);
                }
            }
            None => {
                f.text(sky_glyph(Sky::Cloudy, true), 15.0, 400, c.dim);
                f.gap(8.0);
                f.text("—", 13.0, 600, c.dim);
            }
        },
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&load(v), LOAD_WIDE, 13.0, 600, c.text);
            f.gap(4.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(8.0);
            f.sized(&load(v), LOAD_WIDE, 13.0, 600, c.text);
            f.gap(8.0);
            let (w, tall, over) = if f.down { (32.0, 24.0, 2.0) } else { (52.0, H, 11.0) };
            f.put(w, tall, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, r.y + over, r.w, r.h - 2.0 * over), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = shown_disk(st).cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    if !f.down {
                        f.gap(4.0);
                        f.text(tr("free"), 12.5, 400, c.dim);
                    }
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&load(d.busy), LOAD_WIDE, 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(8.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(4.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(8.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            if !f.down {
                f.gap(4.0);
                f.text(tr("today"), 12.5, 400, c.dim);
            }
            f.gap(12.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 4.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(4.0);
            }
            f.gap(4.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Games | Island::Clean | Island::Calculator | Island::Snip => {
            // A name would not fit across an upright island.
            if f.down {
                f.x = 0.0;
                return iconic(f, st, i);
            }
            mark(f, st, i);
            f.gap(8.0);
            f.text(super::settings::island_name(i), 13.0, 600, c.text);
        }
        Island::Air => {
            let col = st.air.as_ref().map_or(c.dim, |a| air_color(a.level()));
            f.add(20.0, |ui, r| gas_mask(ui, r.center(19.0, 19.0), col));
            f.gap(7.0);
            match &st.air {
                Some(a) => f.sized(&a.aqi.to_string(), "88", 13.0, 600, c.text),
                None => f.text("—", 13.0, 600, c.dim),
            }
        }
        Island::Clip => {
            if f.down {
                f.x = 0.0;
                return iconic(f, st, i);
            }
            if st.cfg.bar.clip_name {
                f.text(tr("Clipboard"), 13.0, 600, c.text);
                return f.gap(12.0);
            }
            let t = copied(st);
            let (line, col) = t.map_or((tr("Nothing here yet").to_string(), c.dim), |t| (unread(st, super::clips::title(t)), c.text));
            // A colour or a link says what it is by itself.
            f.add(20.0, |ui, r| match t.and_then(|t| t.color()) {
                Some(col) => ui.p.fill(r.center(16.0, 16.0), 5.0, col),
                None => ui.p.icon(if t.is_some_and(|t| t.link().is_some()) { g::LINK } else { g::PASTE }, r, 15.0, c.dim),
            });
            f.gap(8.0);
            // Always as long, or the bar would move with everything that is copied.
            f.add(132.0, |ui, r| ui.text(&line, r, 13.0, 500, col));
        }
        Island::Wallpaper => {
            f.x = 4.0;
            let (w, down) = (if f.down { 36.0 } else { 76.0 }, f.down);
            f.put(w, 72.0, |ui, r| {
                let r = if down { r } else { r.inset(0.0, 4.0) };
                let round = r.h.min(r.w) / 2.0;
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, round, 1.0),
                    None => ui.p.fill(r, round, c.track),
                }
            });
            f.gap(4.0);
            return;
        }
        _ => {}
    }
    f.gap(12.0);
}

/// Processor, memory, disks and network on one island, a thin line between them. With all of them switched off, a
/// meter is left to open the small task manager by.
fn gauges(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let parts: Vec<Island> = st.cfg.bar.gauges.shown().collect();
    if parts.is_empty() {
        f.gap(12.0);
        f.icon(g::SPEED, 15.0, c.dim);
        f.gap(12.0);
        return;
    }
    for (n, p) in parts.into_iter().enumerate() {
        if n > 0 {
            f.x -= super::air(4.0);
            f.line(0.18);
            f.x -= super::air(4.0);
        }
        spelled(f, st, ctx, p);
    }
}

/// The keyboard layout on an island of its own: only when there is another one to switch to.
fn layout(f: &mut Flow, st: &State) {
    let Some(l) = st.layout.as_ref().filter(|l| l.count > 1) else { return };
    f.gap(12.0);
    layout_mark(f, st, l, 12.5);
    f.gap(12.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// Which of the `n` apps of a screen are on its bar: as many as fit, from where the wheel has got to.
pub fn apps_seen(st: &State, ctx: Ctx, n: usize) -> std::ops::Range<usize> {
    let fit = ctx.apps.min(n);
    let from = st.apps_from.get(&ctx.monitor).map_or(0, |f| (*f).min(n - fit));
    from..from + fit
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let icon = st.cfg.bar.icon_size;
    f.gap(4.0);
    f.add(slot(), |ui, r| {
        let a = r.center(36.0, 32.0);
        // The key changes with the look, so a new choice, theme or accent is drawn afresh.
        let key = format!("{START}{}", crate::mark::key(st));
        ui.out.sprites.push(Sprite { key: key.clone(), r: a.center(icon, icon), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::StartButton));
        s.pic = Some(key);
    });
    let tasks = st.tasks_on(ctx.monitor);
    let seen = apps_seen(st, ctx, tasks.len());
    let n = seen.len();
    // A thin line between Start and the apps, as between the date and the time.
    if n > 0 {
        let down = f.down;
        f.put(if down { 20.0 } else { DIVIDER }, DIVIDER, |ui, r| {
            let line = if down { r.center(20.0, 1.5) } else { r.center(1.5, 20.0) };
            ui.p.fill(line, 0.75, c.text.alpha(0.22))
        });
    }
    let row = rect(f.x, 0.0, slot() * n as f32, f.h);
    if let Some(ui) = &mut f.ui {
        // Upright, the others just take their places.
        ui.out.rolled = (!f.down).then_some((seen.start, row));
        // The others need their pictures too, before the wheel brings them: one that arrives on the way would jump.
        for t in tasks.iter().filter(|t| t.id != SETTINGS) {
            ui.st.icon(st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id));
        }
    }
    for t in &tasks[seen.clone()] {
        f.add(slot(), |ui, r| {
            let name = st.app_name(&t.id);
            let ours = t.id == SETTINGS;
            let on = if ours { st.settings_shown } else { t.windows.contains(&st.active) };
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows", ["okno", "okna", "okien"])) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            // Our settings are not a program: there is nothing to pin or to move.
            s.drag = (!ours).then(|| t.id.clone());
            s.pic = Some(t.id.clone());
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let pic = if ours { None } else { ui.st.icon(key) };
            // An icon without the usual margin is drawn a little smaller, so that all look the same size.
            let icon = icon * pic.as_deref().map_or(1.0, optical);
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let draw = match pic {
                Some(b) => Drawn::Icon(b, 1.0),
                None if ours => Drawn::Gear,
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() || !st.cfg.bar.hidden_apps.is_empty() {
        f.add(slot(), |ui, r| {
            let alert = tasks.iter().enumerate().any(|(i, t)| !seen.contains(&i) && st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(4.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// The room a song gets: as much as its longer line, and no more than the user allows.
fn song(sh: &Shared, st: &State, title: &str, artist: &str) -> f32 {
    let w = sh.measure(title, 13.0, 600, None).0.max(sh.measure(artist, 11.5, 400, None).0).ceil() + 2.0;
    w.clamp(40.0, st.cfg.bar.pill.text())
}
/// The pill. It stays as long as it was with the last song, whatever it says, unless that takes more: a bar that
/// changes its length with every little thing moves all that is on it.
fn pill(f: &mut Flow, st: &State) {
    let mut own = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, h: f.h, down: false, wide: 0.0 };
    says(&mut own, st, 0.0);
    let keep = st.last_song.as_ref().map_or(0.0, |(title, artist)| super::air(8.0 + 8.0 + 8.0 + 12.0) + 28.0 + 24.0 + song(f.sh, st, title, artist));
    let more = (keep - own.x).max(0.0);
    if matches!(st.pill(), Pill::Idle | Pill::Timer | Pill::Code) {
        // Nothing in it can be longer, so it stays in the middle.
        f.x += more / 2.0;
        says(f, st, 0.0);
        f.x += more / 2.0;
    } else {
        says(f, st, more);
        // What counts down keeps its place beside the music, an event or the agents.
        if !matches!(st.pill(), Pill::Toast | Pill::Shot) {
            for i in st.counts() {
                f.line(0.18);
                f.gap(8.0);
                held(f, st, i);
                f.gap(8.0);
            }
        }
    }
}
/// What the pill knows a countdown by that is pulled out of it.
pub fn count_key(i: Island) -> &'static str {
    if i == Island::Alarm {
        "count:alarm"
    } else {
        "count:timer"
    }
}
/// A countdown inside the pill: a part of its own, that can be pulled out.
fn held(f: &mut Flow, st: &State, i: Island) {
    let mut own = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, h: f.h, down: false, wide: 0.0 };
    count(&mut own, st, i);
    let r = rect(f.x - 4.0, 5.0, own.x + 8.0, f.h - 10.0);
    if let Some(ui) = &mut f.ui {
        let name = super::settings::island_name(i);
        let s = ui.spot(r, name, r.h / 2.0, Act::Toggle(What::Home));
        s.alt = Act::Open(What::Menu(Menu::of(i)));
        s.drag = Some(count_key(i).into());
        s.tip = Some(match &st.alarm {
            Some(a) if i == Island::Alarm => format!("{name}: {}\n{}", st.clock(minutes(a.at)), tr("Pull it out to keep it apart")),
            _ => format!("{name}\n{}", tr("Pull it out to keep it apart")),
        });
    }
    count(f, st, i);
}
/// The island of the timer or of the alarm while nothing runs: the timer starts the focus, a click elsewhere opens the
/// home panel, where both are set.
fn ready(f: &mut Flow, st: &State, i: Island) {
    let c = f.c;
    let glyph = if i == Island::Alarm { g::BELL } else { g::FOCUS };
    f.add(24.0, |ui, r| ui.p.icon(glyph, r, 15.0, c.dim));
    if i == Island::Alarm {
        return f.gap(4.0);
    }
    f.gap(8.0);
    let t = countdown(st.cfg.home.focus_minutes * 60);
    f.sized(&t, &t, 15.0, 600, c.dim);
    f.gap(4.0);
    f.put(28.0, 28.0, |ui, r| {
        ui.icon_button(r.center(28.0, 28.0), g::PLAY, tr("Focus"), Act::Focus).tip = Some(tr("Focus").into());
    });
}
/// What stands for the games: a picture chosen by hand, Steam, or a gamepad.
fn games_icon(st: &State) -> IconRef {
    let own = st.cfg.bar.icons.get(GAMES).cloned();
    own.or_else(|| st.steam.clone().filter(|_| st.cfg.library.steam_icon)).map_or(IconRef::Glyph(g::GAMEPAD), IconRef::File)
}
/// The name the picture chosen for the island of games is kept under.
pub const GAMES: &str = "island:games";
/// The time that is left, always to the second, with a ring around its icon and what stops it.
fn count(f: &mut Flow, st: &State, i: Island) {
    let c = f.c;
    let (left, total, glyph, paused) = match (i, &st.timer, &st.alarm) {
        (Island::Timer, Some(t), _) => (t.left().as_secs_f32(), t.total, if t.focus { g::FOCUS } else { g::TIMER }, t.paused.is_some()),
        (Island::Alarm, _, Some(a)) => ((a.at - smooth_platform::util::local_now()).max(0) as f32, a.at - a.set, g::BELL, false),
        _ => return,
    };
    if st.cfg.bar.count_icon {
        f.put(28.0, 28.0, |ui, r| {
            ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / total.max(1) as f32, c.accent, c.track);
            ui.p.icon(glyph, r, 11.0, c.dim);
        });
        f.gap(8.0);
    }
    f.sized(&countdown(left.ceil() as i64), &countdown(total), 15.0, 600, if paused { c.dim } else { c.text });
    f.gap(4.0);
    f.put(28.0, 28.0, |ui, r| {
        let (glyph, label, act) = match i {
            Island::Alarm => (g::CLOSE, tr("Turn off the alarm"), Act::AlarmStop),
            _ if paused => (g::PLAY, tr("Resume"), Act::TimerPause),
            _ => (g::PAUSE, tr("Pause"), Act::TimerPause),
        };
        ui.icon_button(r.center(28.0, 28.0), glyph, label, act).tip = Some(label.into());
    });
}
/// What the pill says, with its text `more` longer than it has to be.
fn says(f: &mut Flow, st: &State, more: f32) {
    let c = f.c;
    // Names of other things may take more than a song: there is no running along for them.
    let most = 210.0;
    match st.pill() {
        Pill::Idle => {
            f.gap(16.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(8.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(12.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(8.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you", ["agent czeka na Ciebie", "agenci czekają na Ciebie", "agentów czeka na Ciebie"]),
                _ => plural(n, "agent at work", "agents at work", ["agent pracuje", "agenci pracują", "agentów pracuje"]),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, most) + more, |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, LINE1, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, LINE2, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(16.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            // Short, as on an iPhone: the cover, a little of the name, and the sound only while there is some.
            f.gap(8.0);
            f.add(28.0, |ui, r| match &st.cover {
                // A cover is a picture with room around it; a logo has none and looks bigger, so it is drawn smaller.
                Some(k) if !logo_like(&k.0) => ui.p.image(&k.1, r.center(28.0, 28.0), 8.0, 1.0),
                Some(k) => ui.p.image(&k.1, r.center(20.0, 20.0), 0.0, 1.0),
                None => ui.picture(&IconRef::App(t.app.clone()), r.center(24.0, 24.0)),
            });
            f.gap(8.0);
            f.add(song(f.sh, st, &t.title, &t.artist) + more, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, LINE1, r.w, 18.0), Some(rect(r.x, LINE2, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                // A long name runs along; without motion it fades out at the end, never with dots.
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text_fade(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.p.text_fade(&t.artist, a, Ui::style(11.5, 400, c.dim, Align::Left));
                }
            });
            if t.playing {
                f.gap(8.0);
                f.add(24.0, |ui, r| ui.out.wave = Some((r.center(24.0, 20.0), music_color(st))));
                f.gap(12.0);
            } else {
                f.gap(16.0);
            }
        }
        Pill::Timer => {
            f.gap(12.0);
            for (n, i) in st.counts().into_iter().enumerate() {
                if n > 0 {
                    f.line(0.18);
                    f.gap(8.0);
                }
                held(f, st, i);
                f.gap(8.0);
            }
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| ui.told_by(n, r, 34.0));
            f.gap(12.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w + more, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 12.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 32.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(12.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w + more, |ui, r| {
                ui.text(title, rect(r.x, LINE1, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, LINE2, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(16.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(8.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(8.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(16.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0 + more, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let min = (e.start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(8.0);
            let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(most).ceil() + 1.0;
            f.add(w + more, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} {}", tr("in"), unit("min")) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(16.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(24.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 8.0).min(48.0), 8.0, 16.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
