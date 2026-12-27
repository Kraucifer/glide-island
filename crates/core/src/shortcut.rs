//! Shortcuts of the user's own: what they do, the keys for them as the settings write them (`Win+Alt+N`), and which
//! keys Windows or programs already use.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Keys pressed together: the virtual-key code in the low byte, then the modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Combo(pub u32);

pub const WIN: u32 = 1 << 8;
pub const CTRL: u32 = 1 << 9;
pub const ALT: u32 = 1 << 10;
pub const SHIFT: u32 = 1 << 11;
const MODS: u32 = WIN | CTRL | ALT | SHIFT;

const TAB: u8 = 0x09;
const ENTER: u8 = 0x0D;
const PAUSE: u8 = 0x13;
const ESC: u8 = 0x1B;
const SPACE: u8 = 0x20;
const HOME: u8 = 0x24;
const PRINT: u8 = 0x2C;
const DELETE: u8 = 0x2E;
const F1: u8 = 0x70;
const F4: u8 = 0x73;
const SCROLL: u8 = 0x91;

/// Every key a shortcut can end in, by the name it is written with. Modifiers, the volume keys (they have a switch
/// of their own) and Caps Lock are not among them.
const NAMES: &[(u8, &str)] = &[
    (0x08, "Backspace"),
    (TAB, "Tab"),
    (ENTER, "Enter"),
    (PAUSE, "Pause"),
    (ESC, "Esc"),
    (SPACE, "Space"),
    (0x21, "PgUp"),
    (0x22, "PgDn"),
    (0x23, "End"),
    (HOME, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (PRINT, "PrtScn"),
    (0x2D, "Insert"),
    (DELETE, "Delete"),
    (0x6A, "Num*"),
    (0x6B, "NumPlus"),
    (0x6D, "Num-"),
    (0x6E, "Num."),
    (0x6F, "Num/"),
    (SCROLL, "ScrollLock"),
    (0xB0, "NextTrack"),
    (0xB1, "PrevTrack"),
    (0xB2, "MediaStop"),
    (0xB3, "PlayPause"),
    (0xBA, ";"),
    (0xBB, "="),
    (0xBC, ","),
    (0xBD, "-"),
    (0xBE, "."),
    (0xBF, "/"),
    (0xC0, "`"),
    (0xDB, "["),
    (0xDC, "\\"),
    (0xDD, "]"),
    (0xDE, "'"),
];

fn key_name(vk: u8) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some((vk as char).to_string()),
        0x60..=0x69 => Some(format!("Num{}", vk - 0x60)),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        _ => NAMES.iter().find(|(k, _)| *k == vk).map(|(_, n)| n.to_string()),
    }
}
fn key_of(name: &str) -> Option<u8> {
    let up = name.to_ascii_uppercase();
    let b = up.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_digit() || b[0].is_ascii_uppercase()) {
        return Some(b[0]);
    }
    if let Some(n) = up.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(0x6F + n);
    }
    if let Some(n) = up.strip_prefix("NUM").and_then(|n| n.parse::<u8>().ok()).filter(|n| *n <= 9) {
        return Some(0x60 + n);
    }
    NAMES.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(k, _)| *k)
}

/// What else answers these keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    /// Windows has a shortcut of its own here: ours goes first while Smooth runs.
    Windows,
    /// Programs often use these keys for themselves.
    Programs,
    /// Ctrl+Alt is AltGr on many layouts: letters typed with it would be taken.
    AltGr,
}

impl Combo {
    pub fn new(vk: u8, mods: u32) -> Combo {
        Combo(vk as u32 | (mods & MODS))
    }
    pub fn vk(self) -> u8 {
        self.0 as u8
    }
    pub fn mods(self) -> u32 {
        self.0 & MODS
    }
    pub fn parse(s: &str) -> Option<Combo> {
        let mut mods = 0;
        let mut key = None;
        for t in s.split('+').map(str::trim) {
            let m = match t.to_ascii_lowercase().as_str() {
                "win" | "windows" | "meta" => WIN,
                "ctrl" | "control" => CTRL,
                "alt" => ALT,
                "shift" => SHIFT,
                _ => 0,
            };
            if m != 0 {
                mods |= m;
            } else if key.is_none() {
                key = Some(key_of(t)?);
            } else {
                return None;
            }
        }
        Some(Combo::new(key?, mods))
    }
    fn parts(self) -> Vec<String> {
        let mut out: Vec<String> = [(WIN, "Win"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")].iter().filter(|(m, _)| self.0 & m != 0).map(|(_, n)| n.to_string()).collect();
        out.push(key_name(self.vk()).unwrap_or_else(|| format!("#{}", self.vk())));
        out
    }
    /// As the settings file has it.
    pub fn text(self) -> String {
        self.parts().join("+")
    }
    /// As it is shown, the arrows as arrows.
    pub fn shown(self) -> String {
        self.parts()
            .into_iter()
            .map(|p| match p.as_str() {
                "Left" => "\u{2190}".into(),
                "Up" => "\u{2191}".into(),
                "Right" => "\u{2192}".into(),
                "Down" => "\u{2193}".into(),
                "Enter" => "\u{21b5}".into(),
                _ => p,
            })
            .collect::<Vec<_>>()
            .join(" + ")
    }
    /// Can be a shortcut: a key there is a name for, held with Win, Ctrl or Alt, or one no program types with;
    /// and not one Windows never lets go of or that Smooth itself needs.
    pub fn usable(self) -> bool {
        let (k, m) = (self.vk(), self.mods());
        let lone = matches!(k, 0x7C..=0x87 | PAUSE | SCROLL | 0xB0..=0xB3);
        let held = m & (WIN | CTRL | ALT) != 0;
        let never = match k {
            DELETE => m & (CTRL | ALT) == CTRL | ALT,
            0x4C => m & WIN != 0 && m & (CTRL | ALT | SHIFT) == 0,
            TAB => m & (ALT | WIN | CTRL) == ALT,
            ESC => m == CTRL | SHIFT,
            _ => false,
        };
        key_name(k).is_some() && (held || lone) && !never
    }
    /// Who else answers these keys, if anyone does.
    pub fn clash(self) -> Option<Clash> {
        let (k, m) = (self.vk(), self.mods());
        let letter = k.is_ascii_uppercase();
        let digit = k.is_ascii_digit();
        let arrow = (0x25..=0x28).contains(&k);
        let windows = match m {
            WIN => letter || digit || arrow || matches!(k, TAB | SPACE | ESC | HOME | PAUSE | PRINT | F1 | 0xBB | 0xBD | 0xBC | 0xBE | 0xBA | 0xBF | 0x6B | 0x6D),
            m if m == WIN | SHIFT => digit || arrow || matches!(k, b'S' | b'M' | b'C' | b'R' | b'V' | ENTER | SPACE),
            m if m == WIN | CTRL => digit || matches!(k, 0x25 | 0x27 | b'D' | F4 | ENTER | b'C' | b'N' | b'S' | b'O' | b'Q' | b'V' | b'M' | b'F' | SPACE),
            m if m == WIN | ALT => digit || matches!(k, b'B' | b'D' | b'G' | b'H' | b'K' | b'M' | b'R' | b'T' | 0x26 | 0x28 | ENTER | PRINT),
            m if m == WIN | CTRL | SHIFT => digit || k == b'B',
            m if m == WIN | ALT | SHIFT => digit,
            ALT => matches!(k, TAB | F4 | ESC | SPACE | PRINT),
            CTRL => k == ESC,
            m if m == CTRL | SHIFT => k == ESC,
            m if m == CTRL | ALT => k == TAB,
            0 => k == PRINT,
            _ => false,
        };
        if windows {
            return Some(Clash::Windows);
        }
        if m & WIN == 0 && m & CTRL != 0 && m & ALT != 0 && (letter || digit || k >= 0xBA) {
            return Some(Clash::AltGr);
        }
        if m & WIN == 0 && m & (CTRL | ALT) != 0 {
            return Some(Clash::Programs);
        }
        None
    }
}

/// What an own shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Start,
    Home,
    Quick,
    Resources,
    Calendar,
    Clock,
    Weather,
    Clips,
    Sound,
    Mic,
    Layouts,
    Tray,
    PlayPause,
    NextTrack,
    PrevTrack,
    Games,
    /// Put all the islands away, or have them back; and those of one edge.
    Panels,
    PanelsPin,
    EdgeBottom,
    EdgeTop,
    EdgeLeft,
    EdgeRight,
    Settings,
}

impl Action {
    pub const ALL: [Action; 23] = [
        Action::Start,
        Action::Home,
        Action::Quick,
        Action::Resources,
        Action::Calendar,
        Action::Clock,
        Action::Weather,
        Action::Clips,
        Action::Sound,
        Action::Mic,
        Action::Layouts,
        Action::Tray,
        Action::PlayPause,
        Action::NextTrack,
        Action::PrevTrack,
        Action::Games,
        Action::Panels,
        Action::PanelsPin,
        Action::EdgeBottom,
        Action::EdgeTop,
        Action::EdgeLeft,
        Action::EdgeRight,
        Action::Settings,
    ];
    /// Its name in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Action::Start => "start",
            Action::Home => "home",
            Action::Quick => "quick",
            Action::Resources => "resources",
            Action::Calendar => "calendar",
            Action::Clock => "clock",
            Action::Weather => "weather",
            Action::Clips => "clips",
            Action::Sound => "sound",
            Action::Mic => "mic",
            Action::Layouts => "layouts",
            Action::Tray => "tray",
            Action::PlayPause => "play-pause",
            Action::NextTrack => "next-track",
            Action::PrevTrack => "prev-track",
            Action::Games => "games",
            Action::Panels => "panels",
            Action::PanelsPin => "panels-pin",
            Action::EdgeBottom => "edge-bottom",
            Action::EdgeTop => "edge-top",
            Action::EdgeLeft => "edge-left",
            Action::EdgeRight => "edge-right",
            Action::Settings => "settings",
        }
    }
    /// The keys it comes with: Win+Alt and a letter that says what it is, among those Windows leaves alone.
    pub fn default_keys(self) -> Option<Combo> {
        // An arrow points at the edge it is about.
        let arrow = match self {
            Action::EdgeLeft => Some(0x25),
            Action::EdgeTop => Some(0x26),
            Action::EdgeRight => Some(0x27),
            Action::EdgeBottom => Some(0x28),
            _ => None,
        };
        if let Some(k) = arrow {
            return Some(Combo::new(k, WIN | ALT | SHIFT));
        }
        let k = match self {
            Action::Start => b'S',
            Action::Home => b'N',
            Action::Quick => b'Q',
            Action::Resources => b'P',
            Action::Calendar => b'C',
            Action::Weather => b'W',
            Action::Clips => b'V',
            Action::Sound => b'A',
            Action::Layouts => b'L',
            Action::Games => b'J',
            Action::Panels => b'X',
            Action::PanelsPin => b'Z',
            Action::Settings => b'I',
            _ => return None,
        };
        Some(Combo::new(k, WIN | ALT))
    }
}

/// The user's own keys for each action, written only where they differ from what it comes with; an empty value is
/// no keys at all. Each is read on its own, so one typed wrong only goes back to its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Shortcuts(pub BTreeMap<String, String>);

impl Shortcuts {
    pub fn get(&self, a: Action) -> Option<Combo> {
        match self.0.get(a.id()) {
            Some(s) if s.trim().is_empty() => None,
            Some(s) => Combo::parse(s).filter(|c| c.usable()).or(a.default_keys()),
            None => a.default_keys(),
        }
    }
    /// Give `a` these keys, taken away from any other action that had them.
    pub fn set(&mut self, a: Action, c: Option<Combo>) {
        if let Some(c) = c {
            let had: Vec<Action> = Action::ALL.into_iter().filter(|o| *o != a && self.get(*o) == Some(c)).collect();
            for o in had {
                self.put(o, None);
            }
        }
        self.put(a, c);
    }
    fn put(&mut self, a: Action, c: Option<Combo>) {
        if c == a.default_keys() {
            self.0.remove(a.id());
        } else {
            self.0.insert(a.id().into(), c.map_or(String::new(), Combo::text));
        }
    }
    pub fn reset(&mut self, a: Action) {
        self.set(a, a.default_keys());
    }
    /// Every action that has keys, and the keys; never two with the same.
    pub fn all(&self) -> Vec<(Action, Combo)> {
        let mut out: Vec<(Action, Combo)> = vec![];
        for a in Action::ALL {
            if let Some(c) = self.get(a).filter(|c| out.iter().all(|(_, o)| o != c)) {
                out.push((a, c));
            }
        }
        out
    }
    /// Forget names nothing answers to and keys that cannot be used; written again in the one way.
    pub fn repair(&mut self) {
        let mut fresh = Shortcuts::default();
        for a in Action::ALL {
            match self.0.get(a.id()) {
                Some(s) if s.trim().is_empty() => fresh.put(a, None),
                Some(s) => fresh.put(a, Combo::parse(s).filter(|c| c.usable()).or(a.default_keys())),
                None => {}
            }
        }
        *self = fresh;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_written_and_read_back_the_same() {
        for s in ["Win+Alt+N", "Ctrl+Shift+F5", "Win+Ctrl+Alt+Shift+Space", "Alt+Num7", "Win+Left", "Ctrl+Alt+'", "Win+Alt+NumPlus", "F13", "Win+`"] {
            let c = Combo::parse(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!(c.text(), s);
        }
        // Any order and case, spaces too.
        assert_eq!(Combo::parse(" alt + win + n "), Combo::parse("Win+Alt+N"));
        assert_eq!(Combo::parse("Win+Alt+N").unwrap().shown(), "Win + Alt + N");
        assert_eq!(Combo::parse("Win+Up").unwrap().shown(), "Win + \u{2191}");
        for bad in ["", "Win+Alt", "Win+Alt+N+M", "Win+Ą", "Hyper+N", "F25"] {
            assert_eq!(Combo::parse(bad), None, "{bad}");
        }
    }
    #[test]
    fn only_keys_that_leave_typing_alone() {
        let ok = |s: &str| Combo::parse(s).unwrap().usable();
        assert!(ok("Win+Alt+N") && ok("Ctrl+Alt+F5") && ok("F13") && ok("Pause") && ok("PlayPause"));
        assert!(!ok("N") && !ok("Shift+N") && !ok("F5") && !ok("Space"), "typing and keys programs need alone");
        assert!(!ok("Ctrl+Alt+Delete") && !ok("Win+L") && !ok("Alt+Tab") && !ok("Alt+Shift+Tab") && !ok("Ctrl+Shift+Esc"), "Windows never lets go of these, or Smooth needs them");
    }
    #[test]
    fn the_keys_it_comes_with_are_free_in_windows() {
        let mut seen = vec![];
        for a in Action::ALL {
            if let Some(c) = a.default_keys() {
                assert!(c.usable(), "{a:?}");
                assert_eq!(c.clash(), None, "{a:?} {}", c.text());
                assert!(!seen.contains(&c), "{a:?} twice");
                seen.push(c);
            }
        }
        assert!(seen.len() >= 8);
        let clash = |s: &str| Combo::parse(s).unwrap().clash();
        assert_eq!(clash("Win+A"), Some(Clash::Windows));
        assert_eq!(clash("Win+Alt+K"), Some(Clash::Windows));
        assert_eq!(clash("Win+Ctrl+D"), Some(Clash::Windows));
        assert_eq!(clash("Ctrl+Alt+E"), Some(Clash::AltGr));
        assert_eq!(clash("Ctrl+Shift+N"), Some(Clash::Programs));
        assert_eq!(clash("Win+Shift+J"), None);
    }
    #[test]
    fn own_keys_go_over_the_defaults_and_never_twice() {
        let mut s = Shortcuts::default();
        assert_eq!(s.get(Action::Home), Combo::parse("Win+Alt+N"));
        assert_eq!(s.get(Action::Clock), None);
        // Keys another action had move over to this one.
        s.set(Action::Clock, Combo::parse("Win+Alt+N"));
        assert_eq!((s.get(Action::Clock), s.get(Action::Home)), (Combo::parse("Win+Alt+N"), None));
        assert_eq!(s.0.get("home").map(String::as_str), Some(""), "taken away is written as none");
        s.reset(Action::Home);
        assert_eq!((s.get(Action::Home), s.get(Action::Clock)), (Combo::parse("Win+Alt+N"), None));
        assert!(s.0.is_empty(), "back to how it came: nothing written");
        s.set(Action::Start, None);
        assert!(s.all().iter().all(|(a, _)| *a != Action::Start));
        // Typed by hand: a slip goes back to the default, a name nothing answers to is forgotten.
        s.0.insert("weather".into(), "Win+Alt+Ж".into());
        s.0.insert("calendar".into(), "ctrl + shift + f9".into());
        s.0.insert("dance".into(), "Win+Alt+D".into());
        s.repair();
        assert_eq!(s.get(Action::Weather), Action::Weather.default_keys());
        assert_eq!(s.0.get("calendar").map(String::as_str), Some("Ctrl+Shift+F9"));
        assert!(!s.0.contains_key("dance") && !s.0.contains_key("weather"));
        let all = s.all();
        let mut keys: Vec<_> = all.iter().map(|(_, c)| *c).collect();
        keys.dedup();
        assert_eq!(keys.len(), all.len());
    }
}
