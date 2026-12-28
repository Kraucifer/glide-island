//! Batteries of wireless things by the known makers, asked through each maker's own channel. Only questions about
//! the charge are sent, never a setting, and only to the products they belong to.
//!
//! - Logitech: HID++ 2.0, the receivers (Lightspeed, Unifying, Bolt) and G headsets. (Protocol: Solaar.)
//! - SteelSeries: Arctis headsets (HeadsetControl), Aerox, Prime and Rival mice (rivalcfg).
//! - ASUS: ROG and TUF mice, keyboards and headsets. (G-Helper.)
//! - Razer: mice and keyboards. (OpenRazer.) The BlackShark V3 is in `dongles`.
//! - Corsair: Void headsets (HeadsetControl); Slipstream receivers and Virtuoso (ckb-next, OpenLinkHub).
//! - HyperX: Cloud headsets. (HeadsetControl.)
//! - Gamepads that speak XInput: Windows tells the charge in four steps.
use crate::charge::{Charged, Kind};
use crate::hid::{Coll, Dev};
use std::time::Duration;
use windows::Win32::UI::Input::XboxController::*;

const LOGITECH: u16 = 0x046D;
const STEELSERIES: u16 = 0x1038;
const ASUS: u16 = 0x0B05;
const RAZER: u16 = 0x1532;
const CORSAIR: u16 = 0x1B1C;
const HYPERX: u16 = 0x03F0;
const KINGSTON: u16 = 0x0951;

/// What the settings list as supported: the maker, then its products. Product names are the same in every language.
pub const SUPPORTED: [(&str, &str); 9] = [
    (
        "ASUS ROG / TUF",
        "Azoth, Chakram, Claymore II, Delta II, Falchion, Gladius II / III, Harpe Ace, Keris, Pelta, Pugio II, Scope II 96, Scope RX TKL, Spatha X, Strix Carry, Strix Impact II / III, TUF M4",
    ),
    ("AULA, MCHOSE, Redragon", "2.4G"),
    ("Corsair", "Dark Core, Darkstar, HS70, HS80 Max, Harpoon, Ironclaw, K57, K70, K100 Air, M55, M65, M75, Nightsabre, Sabre, Scimitar, Virtuoso, Void"),
    ("Elgato", "Key Light Mini"),
    ("HyperX", "Cloud II, Cloud III S, Cloud Alpha, Cloud Alpha 2, Cloud Flight"),
    ("LAMZU, Pulsar, ATK, VXE, Kysona, G-Wolves, Hitscan", "2.4G"),
    ("Logitech", "Lightspeed, Unifying, Bolt: G305, G502, G703, G903, G Pro, MX Master, MX Anywhere, MX Keys, G915; G533, G535, G733, G935, G Pro X"),
    ("Razer", "Atheris, Basilisk, BlackShark V3, BlackWidow, Cobra, DeathAdder, DeathStalker, Lancehead, Mamba, Naga, Orochi, Pro Click, Viper"),
    ("SteelSeries", "Arctis 1 / 7 / 9 / Pro, Arctis Nova 3 / 5 / 7 / Pro, GameBuds; Aerox 3 / 5 / 9, Prime, Rival 3 / 650"),
];

/// What a device said: its charge, that it is there but silent, or nothing understandable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    Level(u8, bool),
    Off,
}
use Said::*;

/// One answered question: the key it is remembered under, and the charge, or nothing while the device is off.
pub type Answer = (String, Option<Charged>);

const WAIT: Duration = Duration::from_millis(500);

/// Asks every known product among `colls`. `known` tells the names of the devices that answered before.
pub fn read(colls: &[Coll], known: &dyn Fn(&str) -> Option<Charged>) -> Vec<Answer> {
    let mut out = vec![];
    logitech(colls, known, &mut out);
    for c in colls {
        let one = match c.vid {
            STEELSERIES => steelseries(c),
            ASUS => asus(c),
            RAZER => razer(c),
            CORSAIR => corsair_void(c),
            HYPERX | KINGSTON => hyperx(c),
            _ => None,
        };
        if let Some((family, name, kind, said)) = one {
            push(&mut out, format!("{family}:{:04x}:{:04x}", c.vid, c.pid), name, kind, said);
        }
        if c.vid == CORSAIR {
            bragi(c, &mut out);
        }
    }
    out
}

fn push(out: &mut Vec<Answer>, key: String, name: String, kind: Kind, said: Said) {
    // A product may offer the channel twice: the answer with a charge wins.
    let found = match said {
        Level(level, charging) => Some(Charged { name, kind, level: level.min(100), charging, asleep: false }),
        Off => None,
    };
    match out.iter_mut().find(|a| a.0 == key) {
        Some(a) if a.1.is_none() => a.1 = found,
        Some(_) => {}
        None => out.push((key, found)),
    }
}

/// An unnumbered report comes with a zero in front, which the makers' protocols do not count.
fn bare(mut r: Vec<u8>) -> Vec<u8> {
    if r.first() == Some(&0) {
        r.remove(0);
    }
    r
}

fn ask(d: &Dev, request: &[u8], fits: impl Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    d.flush();
    d.write(request).then(|| d.read_until(WAIT, |r| fits(r))).flatten()
}

fn scale(v: u8, low: u8, high: u8) -> u8 {
    ((v.clamp(low, high) - low) as u32 * 100 / (high - low) as u32) as u8
}

// ---- Logitech -----------------------------------------------------------------------------------

/// Our mark on a question, so that the answers to G HUB are not taken for ours.
const MARK: u8 = 0x0B;

pub fn hidpp_frame(device: u8, feature: u8, function: u8, args: &[u8]) -> [u8; 20] {
    let mut b = [0u8; 20];
    (b[0], b[1], b[2], b[3]) = (0x11, device, feature, function << 4 | MARK);
    let n = args.len().min(16);
    b[4..4 + n].copy_from_slice(&args[..n]);
    b
}

fn hidpp(d: &Dev, device: u8, feature: u8, function: u8, args: &[u8]) -> Option<Vec<u8>> {
    let q = hidpp_frame(device, feature, function, args);
    let r = ask(d, &q, |r| r.len() >= 20 && r[0] == 0x11 && r[1] == device && (r[2..4] == q[2..4] || (r[2] == 0xFF && r[3..5] == q[2..4])))?;
    (r[2] != 0xFF || feature == 0xFF).then(|| r[4..].to_vec())
}

/// Millivolts of a lithium cell as a share of its charge.
pub fn cell(mv: u16) -> u8 {
    const T: [(u16, u8); 14] = [(4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50), (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3646, 5), (3579, 2), (3500, 0), (0, 0)];
    if mv >= T[0].0 {
        return 100;
    }
    for w in T.windows(2) {
        let ((high, more), (low, less)) = (w[0], w[1]);
        if mv >= low {
            return less + ((more - less) as u32 * (mv - low) as u32 / (high - low) as u32) as u8;
        }
    }
    0
}

/// The answer to a battery question of HID++, by the feature it was put to.
pub fn hidpp_battery(feature: u16, a: &[u8]) -> Option<Said> {
    let mv = u16::from_be_bytes([*a.first()?, *a.get(1)?]);
    let third = *a.get(2)?;
    Some(match feature {
        // Older ones know only the step: full, good, low, critical.
        0x1004 => {
            let level = match (a[0], a[1]) {
                (0, 8) => 100,
                (0, 4) => 60,
                (0, 2) => 20,
                (0, 1) => 5,
                (l, _) => l,
            };
            Level(level, (1..=2).contains(&third))
        }
        0x1000 if a[0] == 0 => return None,
        0x1000 => Level(a[0], matches!(third, 1 | 2 | 4)),
        0x1001 => Level(cell(mv), third & 0x80 != 0),
        // The headset is off until the first bit is set.
        0x1F20 if third & 1 == 0 => Off,
        0x1F20 => Level(cell(mv), third & 2 != 0),
        _ => return None,
    })
}

fn logitech(colls: &[Coll], known: &dyn Fn(&str) -> Option<Charged>, out: &mut Vec<Answer>) {
    for c in colls.iter().filter(|c| c.vid == LOGITECH && c.input == 20 && c.output == 20 && matches!((c.page, c.usage), (0xFF00, 2) | (0xFF43, 0x0202)) && c.path.to_lowercase().contains("vid_046d"))
    {
        let Some(d) = Dev::open(c) else { continue };
        // Behind a receiver there are up to six devices; a headset or a mouse on its cable answers as 0xFF.
        let receiver = c.product.to_lowercase().contains("receiver");
        let slots: &[u8] = if receiver { &[1, 2, 3, 4, 5, 6] } else { &[0xFF] };
        for &slot in slots {
            let key = format!("hidpp{slot:x}:{:04x}:{:04x}", c.vid, c.pid);
            let mut said = None;
            let mut there = true;
            for feature in [0x1004u16, 0x1000, 0x1001, 0x1F20] {
                let Some(at) = hidpp(&d, slot, 0, 0, &feature.to_be_bytes()) else {
                    there = false;
                    break;
                };
                if at[0] != 0 {
                    said = hidpp(&d, slot, at[0], (feature == 0x1004) as u8, &[]).and_then(|a| hidpp_battery(feature, &a));
                    break;
                }
            }
            if !there {
                // An empty slot is silent as well: only one that has answered before is worth remembering.
                if known(&key).is_some() {
                    out.push((key, None));
                }
                continue;
            }
            let Some(said) = said else { continue };
            let (name, kind) = match known(&key) {
                Some(k) if !receiver => (k.name, k.kind),
                _ => hidpp_name(&d, slot).unwrap_or_else(|| (if c.product.is_empty() || receiver { "Logitech".into() } else { c.product.clone() }, Kind::Other)),
            };
            push(out, key, name, kind, said);
        }
    }
}

fn hidpp_name(d: &Dev, slot: u8) -> Option<(String, Kind)> {
    let at = hidpp(d, slot, 0, 0, &[0, 5])?[0];
    if at == 0 {
        return None;
    }
    let len = hidpp(d, slot, at, 0, &[])?[0] as usize;
    let mut name = vec![];
    while name.len() < len.min(64) {
        name.extend_from_slice(&hidpp(d, slot, at, 1, &[name.len() as u8])?);
    }
    name.truncate(len);
    let name = String::from_utf8_lossy(&name).trim_matches(['\0', ' ']).to_string();
    let kind = match hidpp(d, slot, at, 2, &[]).map(|k| k[0]) {
        Some(0 | 2) => Kind::Keyboard,
        Some(3..=5) => Kind::Mouse,
        Some(8) => Kind::Headset,
        _ => crate::charge::kind_of(None, None, None, &name),
    };
    let name = if name.to_lowercase().starts_with("logi") { name } else { format!("Logitech {name}") };
    Some((name, kind))
}

// ---- SteelSeries --------------------------------------------------------------------------------

/// How a SteelSeries product is asked and how its answer reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Steel {
    /// Arctis 7, Pro with a cable to the base.
    Plain,
    /// Arctis 1, 7X, 7P.
    One,
    /// Arctis 9.
    Nine,
    /// Arctis 7+: four steps.
    Plus,
    /// Arctis Nova 7, four steps or percent.
    Seven {
        steps: bool,
    },
    /// Arctis Nova 3 and 5.
    Five,
    NovaPro,
    Omni,
    ProWireless,
    Buds,
    /// Aerox and Prime over the air.
    Aerox,
    Rival,
}

/// The product by its number: the interface it answers on, how, and its name.
pub fn steel(pid: u16) -> Option<(u8, Steel, &'static str)> {
    use Steel::*;
    Some(match pid {
        0x1260 | 0x12AD => (5, Plain, "Arctis 7"),
        0x1252 | 0x1280 => (5, Plain, "Arctis Pro"),
        0x12B3 | 0x12B6 => (3, One, "Arctis 1"),
        0x12D7 => (3, One, "Arctis 7X"),
        0x12D5 => (3, One, "Arctis 7P"),
        0x12C2 | 0x12C4 => (0, Nine, "Arctis 9"),
        0x220E | 0x2212 | 0x2216 | 0x2236 => (3, Plus, "Arctis 7+"),
        0x2202 | 0x2206 | 0x223A | 0x227A | 0x22A4 => (3, Seven { steps: true }, "Arctis Nova 7"),
        0x220A => (3, Seven { steps: true }, "Arctis Nova 7P"),
        0x22A7 | 0x2298 => (3, Seven { steps: false }, "Arctis Nova 7P"),
        0x22A1 | 0x227E | 0x2258 | 0x229E | 0x22AD | 0x22A9 | 0x22A5 => (3, Seven { steps: false }, "Arctis Nova 7"),
        0x2232 | 0x2253 => (3, Five, "Arctis Nova 5"),
        0x2269 | 0x226D => (3, Five, "Arctis Nova 3"),
        0x12E0 | 0x12E5 => (4, NovaPro, "Arctis Nova Pro"),
        0x2290 => (3, Omni, "Arctis Nova Pro Omni"),
        0x1290 => (0, ProWireless, "Arctis Pro Wireless"),
        0x230A => (3, Buds, "Arctis GameBuds"),
        0x1838 | 0x1878 => (3, Aerox, "Aerox 3"),
        0x1852 | 0x185C | 0x1860 => (3, Aerox, "Aerox 5"),
        0x1858 | 0x1874 => (3, Aerox, "Aerox 9"),
        0x1840 => (3, Aerox, "Prime"),
        0x1848 => (3, Aerox, "Prime Mini"),
        0x1830 | 0x1872 => (3, Rival, "Rival 3"),
        0x172B | 0x1726 => (0, Rival, "Rival 650"),
        _ => return None,
    })
}

impl Steel {
    pub fn question(self) -> &'static [u8] {
        match self {
            Steel::Plain => &[0x06, 0x18],
            Steel::One => &[0x06, 0x12],
            Steel::Nine => &[0x00, 0x20],
            Steel::Plus | Steel::Seven { .. } | Steel::Five | Steel::Buds => &[0x00, 0xB0],
            Steel::NovaPro => &[0x06, 0xB0],
            Steel::Omni => &[0x01, 0xB0],
            Steel::ProWireless => &[0x40, 0xAA],
            Steel::Aerox => &[0x00, 0x92 | 0x40],
            Steel::Rival => &[0x00, 0xAA, 0x01],
        }
    }
    pub fn answer(self, r: &[u8]) -> Option<Said> {
        let at = |i: usize| r.get(i).copied();
        let percent = |v: u8, charging: bool| (v <= 100).then_some(Level(v, charging));
        match self {
            Steel::Plain => percent(at(2)?, false),
            Steel::One if at(2)? == 1 => Some(Off),
            Steel::One => percent(at(3)?, false),
            Steel::Nine => Some(Level(scale(at(3)?, 0x64, 0x9A), at(4)? == 1)),
            Steel::Plus if at(1)? == 1 => Some(Off),
            Steel::Plus => Some(Level(scale(at(2)?, 0, 4), at(3)? == 1)),
            Steel::Seven { .. } if at(3)? == 0 => Some(Off),
            Steel::Seven { steps: true } => Some(Level(scale(at(2)?, 0, 4), at(3)? <= 2)),
            Steel::Seven { steps: false } => percent(at(2)?, at(3)? <= 2),
            Steel::Five if at(1)? == 2 => Some(Off),
            Steel::Five => percent(at(3)?, at(4)? == 1),
            Steel::NovaPro | Steel::Omni if at(15)? == 1 => Some(Off),
            Steel::NovaPro => Some(Level(scale(at(6)?, 0, 8), at(15)? == 2)),
            Steel::Omni => percent(at(6)?, at(15)? == 2),
            Steel::ProWireless => Some(Level(scale(at(0)?, 0, 4), false)),
            // 3: out of the case. The emptier of the two counts.
            Steel::Buds => match [(3, 5), (4, 6)].iter().filter(|(s, _)| at(*s) == Some(3)).filter_map(|(_, l)| at(*l)).min() {
                Some(l) => percent(l, false),
                None => Some(Off),
            },
            // Steps of 5% counted from one, the upper bit is the cable.
            Steel::Aerox => match at(1)? & 0x7F {
                0 => Some(Off),
                n => percent((n - 1).checked_mul(5)?, at(1)? & 0x80 != 0),
            },
            Steel::Rival if at(0)? == 0 => Some(Off),
            Steel::Rival => percent(at(0)?, at(2)? != 0),
        }
    }
    /// Whether a report is the answer and not news of something else.
    fn fits(self, r: &[u8]) -> bool {
        match self {
            Steel::Plus | Steel::Seven { .. } | Steel::Five | Steel::Buds => r.first() == Some(&0xB0),
            Steel::NovaPro | Steel::Omni => r.get(1) == Some(&0xB0),
            Steel::Aerox => r.first() == Some(&0xD2),
            _ => true,
        }
    }
}

type One = Option<(&'static str, String, Kind, Said)>;

fn steelseries(c: &Coll) -> One {
    let (iface, how, name) = steel(c.pid)?;
    if c.iface.unwrap_or(0) != iface || c.page < 0xFF00 || c.output == 0 || c.input == 0 {
        return None;
    }
    let d = Dev::open(c)?;
    let kind = if matches!(how, Steel::Aerox | Steel::Rival) { Kind::Mouse } else { Kind::Headset };
    let name = format!("SteelSeries {name}");
    if how == Steel::ProWireless && bare(ask(&d, &[0x41, 0xAA], |_| true)?).first() == Some(&2) {
        return Some(("steel", name, kind, Off));
    }
    let r = ask(&d, how.question(), |r| how.fits(&bare(r.to_vec())));
    // The channel is right, the device behind the dongle keeps silent.
    let said = r.and_then(|r| how.answer(&bare(r))).unwrap_or(Off);
    Some(("steel", name, kind, said))
}

// ---- ASUS ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asus {
    /// A mouse; `steps`: the charge in quarters, and the byte it is in.
    Mouse {
        steps: bool,
        at: u8,
    },
    Keyboard,
    Headset,
}

/// The product by its number: the interface, the report it speaks in, how, and its name.
pub fn asus_product(pid: u16) -> Option<(u8, u8, Asus, &'static str)> {
    let mouse = |iface, steps, name| Some((iface, 0, Asus::Mouse { steps, at: 5 }, name));
    match pid {
        0x18E5 => mouse(0, true, "ROG Chakram"),
        0x1A1A => mouse(0, false, "ROG Chakram X"),
        0x1A72 | 0x1B0C => mouse(0, false, "ROG Gladius III Aimpoint"),
        0x197F => mouse(0, false, "ROG Gladius III"),
        0x18A0 => mouse(2, true, "ROG Gladius II"),
        0x1A94 => mouse(0, false, "ROG Harpe Ace"),
        0x1960 | 0x1A59 => mouse(0, true, "ROG Keris"),
        0x1A68 => mouse(0, false, "ROG Keris Aimpoint"),
        0x1908 => mouse(0, true, "ROG Pugio II"),
        0x1979 => mouse(0, false, "ROG Spatha X"),
        0x18B4 => Some((1, 0, Asus::Mouse { steps: true, at: 7 }, "ROG Strix Carry")),
        0x1949 => mouse(0, true, "ROG Strix Impact II"),
        0x19F4 | 0x1A8D => mouse(0, false, "TUF Gaming M4"),
        0x1A24 => mouse(2, false, "ASUS MD200"),
        0x1CD3 => mouse(3, false, "ProArt MD301"),
        0x1A85 => Some((1, 0, Asus::Keyboard, "ROG Azoth")),
        0x1C25 => Some((1, 0, Asus::Keyboard, "ROG Azoth X")),
        0x193E => Some((1, 0, Asus::Keyboard, "ROG Falchion")),
        0x1AAE | 0x1B78 => Some((1, 0, Asus::Keyboard, "ROG Strix Scope II 96")),
        0x1A07 => Some((1, 0, Asus::Keyboard, "ROG Strix Scope RX TKL")),
        0x196B => Some((1, 0, Asus::Keyboard, "ROG Claymore II")),
        0x1AFA | 0x1D41 => Some((0xFF, 0xCC, Asus::Headset, "ROG Delta II")),
        0x1B84 => Some((0xFF, 0xCC, Asus::Headset, "ROG Pelta")),
        0x18D6 => Some((0xFF, 0xCC, Asus::Headset, "ROG Strix Go 2.4")),
        _ => None,
    }
}

/// The ROG Omni receivers carry a mouse in report 3 and a keyboard in report 2.
fn omni(c: &Coll) -> Option<(u8, Asus, &'static str)> {
    if !matches!(c.pid, 0x1ACE | 0x1AD0) || c.iface != Some(2) {
        return None;
    }
    let path = c.path.to_lowercase();
    if path.contains("&col03") {
        Some((3, Asus::Mouse { steps: false, at: 5 }, if c.pid == 0x1AD0 { "ROG Harpe II Ace" } else { "ROG Omni mouse" }))
    } else if path.contains("&col02") && c.pid == 0x1ACE {
        Some((2, Asus::Keyboard, "ROG Omni keyboard"))
    } else {
        None
    }
}

impl Asus {
    pub fn question(self, report: u8) -> [u8; 3] {
        [report, 0x12, if self == Asus::Keyboard { 0x01 } else { 0x07 }]
    }
    /// `r` with its report number in front.
    pub fn answer(self, r: &[u8]) -> Option<Said> {
        let at = |i: usize| r.get(i).copied();
        let (level, charging) = match self {
            Asus::Mouse { steps, at: i } => (at(i as usize)?.checked_mul(if steps { 25 } else { 1 })?, at(10)? > 0),
            Asus::Keyboard => (at(6)?, at(9)? == 1),
            Asus::Headset => (at(6)?, false),
        };
        // A mouse out of reach reads as zero.
        match level {
            0 => Some(Off),
            1..=100 => Some(Level(level, charging)),
            _ => None,
        }
    }
}

fn asus(c: &Coll) -> One {
    let (family, report, how, name) = match omni(c) {
        Some((report, how, name)) => (if how == Asus::Keyboard { "asusk" } else { "asusm" }, report, how, name),
        None => {
            let (iface, report, how, name) = asus_product(c.pid)?;
            if iface != 0xFF && c.iface.unwrap_or(0) != iface {
                return None;
            }
            ("asus", report, how, name)
        }
    };
    if c.page < 0xFF00 || c.output < 64 || c.input < 11 {
        return None;
    }
    let d = Dev::open(c)?;
    let kind = match how {
        Asus::Mouse { .. } => Kind::Mouse,
        Asus::Keyboard => Kind::Keyboard,
        Asus::Headset => Kind::Headset,
    };
    let q = how.question(report);
    // Every question comes back with its answer; FF AA is a refusal.
    let r = ask(&d, &q, |r| r.len() > 2 && (r[1..3] == q[1..3] || r[1..3] == [0xFF, 0xAA])).filter(|r| r[1] != 0xFF);
    let mut said = r.and_then(|r| how.answer(&r)).unwrap_or(Off);
    if let (Asus::Headset, Level(l, _)) = (how, said) {
        said = Level(l, ask(&d, &[report, 0x12, 0x08], |r| r.len() > 5 && r[1..3] == [0x12, 0x08]).is_some_and(|r| r[5] == 1));
    }
    Some((family, name.to_string(), kind, said))
}

// ---- Razer --------------------------------------------------------------------------------------

/// The product by its number: the mark its questions carry, and its name.
pub fn razer_product(pid: u16) -> Option<(u8, Kind, &'static str)> {
    let mouse = |mark, name| Some((mark, Kind::Mouse, name));
    let keys = |name| Some((0x9F, Kind::Keyboard, name));
    match pid {
        0x0025 | 0x0045 => mouse(0xFF, "Mamba"),
        0x0072 => mouse(0x3F, "Mamba Wireless"),
        0x005A => mouse(0x3F, "Lancehead"),
        0x006F => mouse(0x1F, "Lancehead Wireless"),
        0x0062 => mouse(0x1F, "Atheris"),
        0x0077 => mouse(0x1F, "Pro Click"),
        0x009A => mouse(0x1F, "Pro Click Mini"),
        0x00C8 | 0x00D1 => mouse(0x1F, "Pro Click V2"),
        0x007B => mouse(0xFF, "Viper Ultimate"),
        0x009F => mouse(0x1F, "Viper Mini SE"),
        0x00A6 => mouse(0x1F, "Viper V2 Pro"),
        0x00B8 => mouse(0x1F, "Viper V3 HyperSpeed"),
        0x00C1 | 0x00DF => mouse(0x1F, "Viper V3 Pro"),
        0x00E6 => mouse(0x1F, "Viper V4 Pro"),
        0x007D => mouse(0x3F, "DeathAdder V2 Pro"),
        0x009C => mouse(0x1F, "DeathAdder V2 X HyperSpeed"),
        0x00B7 | 0x00C3 => mouse(0x1F, "DeathAdder V3 Pro"),
        0x00C5 => mouse(0x1F, "DeathAdder V3 HyperSpeed"),
        0x00BF => mouse(0x1F, "DeathAdder V4 Pro"),
        0x0083 => mouse(0xFF, "Basilisk X HyperSpeed"),
        0x0088 => mouse(0x1F, "Basilisk Ultimate"),
        0x00AB | 0x00CD | 0x00D7 => mouse(0x1F, "Basilisk V3 Pro"),
        0x00B9 => mouse(0x1F, "Basilisk V3 X HyperSpeed"),
        0x00D4 => mouse(0x1F, "Basilisk Mobile"),
        0x0090 => mouse(0x1F, "Naga Pro"),
        0x00A8 => mouse(0x1F, "Naga V2 Pro"),
        0x00B4 => mouse(0x1F, "Naga V2 HyperSpeed"),
        0x0094 | 0x00E0 => mouse(0x1F, "Orochi V2"),
        0x00B0 => mouse(0x1F, "Cobra Pro"),
        0x00DB => mouse(0x1F, "Cobra HyperSpeed"),
        0x00B3 => mouse(0x1F, "HyperPolling mouse"),
        0x025C => keys("BlackWidow V3 Pro"),
        0x0271 => keys("BlackWidow V3 Mini"),
        0x02BA => keys("BlackWidow V4 Mini"),
        0x02D2 | 0x02D5 => keys("BlackWidow V4 TKL"),
        0x0290 => keys("DeathStalker V2 Pro"),
        0x0296 => keys("DeathStalker V2 Pro TKL"),
        _ => None,
    }
}

/// A question of class 7 (power) with the zero report number in front.
pub fn razer_report(mark: u8, command: u8) -> [u8; 91] {
    let mut b = [0u8; 91];
    b[2] = mark;
    (b[6], b[7], b[8]) = (2, 0x07, command);
    b[89] = b[3..89].iter().fold(0, |x, y| x ^ y);
    b
}

/// The value in an answer, or the reason there is none.
pub fn razer_value(r: &[u8], command: u8) -> std::result::Result<u8, bool> {
    // 2: done, 1: still busy, 4: the device does not answer.
    if r.len() < 91 || r[7] != 0x07 || r[8] != command || r[1] == 1 {
        return Err(true);
    }
    if r[1] == 2 {
        Ok(r[10])
    } else {
        Err(false)
    }
}

fn razer(c: &Coll) -> One {
    let (mark, kind, name) = razer_product(c.pid)?;
    if c.feature != 91 {
        return None;
    }
    // Windows keeps the mouse itself to itself, but lets the settings channel be asked.
    let d = Dev::beside(c)?;
    let get = |command: u8| {
        if !d.set_feature(&razer_report(mark, command)) {
            return None;
        }
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(40));
            match razer_value(&d.feature(0)?, command) {
                Ok(v) => return Some(v),
                Err(true) => {}
                Err(false) => return None,
            }
        }
        None
    };
    let said = match get(0x80) {
        Some(v) if v > 0 => Level((v as u32 * 100).div_ceil(255) as u8, get(0x84) == Some(1)),
        _ => Off,
    };
    Some(("razer", format!("Razer {name}"), kind, said))
}

// ---- Corsair ------------------------------------------------------------------------------------

const VOID: [u16; 17] = [0x1B27, 0x0A14, 0x0A16, 0x0A17, 0x0A1D, 0x0A1A, 0x1B2A, 0x1B23, 0x1B29, 0x0A55, 0x0A51, 0x0A52, 0x0A38, 0x0A4F, 0x0A2B, 0x0A75, 0x0A56];

pub fn void_answer(r: &[u8]) -> Option<Said> {
    if r.len() < 5 {
        return None;
    }
    // The upper bit of the level is the raised microphone.
    match r[4] {
        0 => Some(Off),
        s @ (1 | 2 | 4 | 5) => Some(Level((r[2] & 0x7F).min(100), s >= 4)),
        _ => None,
    }
}

fn corsair_void(c: &Coll) -> One {
    if !VOID.contains(&c.pid) || c.page != 0xFFC5 || c.usage != 1 {
        return None;
    }
    let d = Dev::open(c)?;
    let said = ask(&d, &[0xC9, 0x64], |r| r[0] == 0x64).and_then(|r| void_answer(&r)).unwrap_or(Off);
    let name = if c.product.is_empty() { "Corsair Void".to_string() } else { corsair_name(&c.product) };
    Some(("void", name, Kind::Headset, said))
}

fn corsair_name(product: &str) -> String {
    let n = product.trim();
    let n = ["Wireless Gaming Dongle", "Gaming Dongle", "Wireless Gaming Receiver", "USB Receiver", "Gaming Headset", "Dongle", "Receiver"].iter().find_map(|s| n.strip_suffix(s)).unwrap_or(n).trim();
    if n.to_lowercase().starts_with("corsair") {
        n.to_string()
    } else {
        format!("Corsair {n}")
    }
}

/// Slipstream receivers and the headsets that speak the same language (Bragi).
const SLIPSTREAM: [u16; 6] = [0x1B65, 0x1B7F, 0x1B81, 0x1BA6, 0x1BDC, 0x2B00];
const BRAGI_HEADSETS: [(u16, &str); 5] = [(0x0A64, "Virtuoso XT"), (0x0A3E, "Virtuoso SE"), (0x2A08, "Void V2"), (0x2A02, "Virtuoso Max"), (0x0A97, "HS80 Max")];

/// What is paired, by the product number the receiver tells.
fn bragi_product(pid: u16) -> (Kind, &'static str) {
    match pid {
        7163 => (Kind::Mouse, "M55"),
        7131 | 11042 => (Kind::Mouse, "Scimitar"),
        7096 => (Kind::Mouse, "Nightsabre"),
        7083 => (Kind::Keyboard, "K100 Air"),
        6988 | 11058 => (Kind::Mouse, "Ironclaw"),
        7038 | 7040 => (Kind::Mouse, "Dark Core"),
        7153 | 11016 => (Kind::Mouse, "M75"),
        7154 => (Kind::Mouse, "M75 Air"),
        7006 | 11054 => (Kind::Mouse, "Harpoon"),
        7090 => (Kind::Mouse, "Darkstar"),
        7064 => (Kind::Mouse, "Sabre"),
        11010 => (Kind::Keyboard, "K70 Core TKL"),
        7094 => (Kind::Keyboard, "K70 Pro Mini"),
        11012 => (Kind::Keyboard, "MAKR 75"),
        7022 => (Kind::Keyboard, "K57"),
        _ => (Kind::Other, "Slipstream"),
    }
}

/// The value of a property: the third byte tells whether there is one.
pub fn bragi_value(r: &[u8]) -> Option<u16> {
    (r.len() >= 6 && r[2] == 0x02 && r[3] == 0).then(|| u16::from_le_bytes([r[4], r[5]]))
}

fn bragi(c: &Coll, out: &mut Vec<Answer>) {
    let headset = BRAGI_HEADSETS.iter().find(|h| h.0 == c.pid);
    if c.page != 0xFF42 || c.usage != 1 || c.output < 8 || c.input < 6 || (headset.is_none() && !SLIPSTREAM.contains(&c.pid)) {
        return;
    }
    let Some(d) = Dev::open(c) else { return };
    let report = if headset.is_some() { 2 } else { 0 };
    let targets: &[u8] = if headset.is_some() { &[0x09] } else { &[0x09, 0x0A] };
    for &target in targets {
        let get = |property: u8| ask(&d, &[report, target, 0x02, property], |r| r.len() >= 6 && r[2] == 0x02).and_then(|r| bragi_value(&r));
        let level = get(0x0F).filter(|v| (1..=1000).contains(v));
        let (kind, name) = match (headset, level) {
            (Some(h), _) => (Kind::Headset, h.1),
            (None, None) => (Kind::Other, "Slipstream"),
            (None, Some(_)) => get(0x12).map_or((Kind::Other, "Slipstream"), bragi_product),
        };
        let said = level.map_or(Off, |v| Level((v / 10).max(1) as u8, get(0x10) == Some(1)));
        push(out, format!("bragi{target:x}:{:04x}:{:04x}", c.vid, c.pid), format!("Corsair {name}"), kind, said);
    }
}

// ---- HyperX -------------------------------------------------------------------------------------

/// Cloud Flight tells the voltage; the curve is the one HeadsetControl measured.
pub fn flight(mv: u16) -> Said {
    if mv > 0x100B {
        return Level(100, true);
    }
    let v = mv as f64;
    let p = match mv {
        0..=3648 => 0.00125 * v,
        3976.. => 100.0,
        _ => 0.00000002547505 * v.powi(4) - 0.0003900299 * v.powi(3) + 2.238321 * v.powi(2) - 5706.256 * v + 5452299.0,
    };
    Level(p.round().clamp(1.0, 100.0) as u8, false)
}

fn hyperx(c: &Coll) -> One {
    if c.output == 0 || c.input == 0 {
        return None;
    }
    let percent = |v: u8, charging: bool| if (1..=100).contains(&v) { Level(v, charging) } else { Off };
    let done = |name: &str, said: Option<Said>| Some(("hyperx", format!("HyperX {name}"), Kind::Headset, said.unwrap_or(Off)));
    match (c.vid, c.pid) {
        (HYPERX, 0x0696 | 0x018B) if (c.page, c.usage) == (0xFF90, 0x0303) => {
            let d = Dev::open(c)?;
            let get = |command: u8| ask(&d, &[0x06, 0xFF, 0xBB, command], |r| r.len() > 7 && r[3] == command);
            let level = get(2).map(|r| r[7]);
            done("Cloud II", level.map(|l| percent(l, get(3).is_some_and(|r| r[4] == 1))))
        }
        (HYPERX, 0x098D) if c.page >= 0xFF00 => {
            let d = Dev::open(c)?;
            let get = |command: u8| ask(&d, &[0x21, 0xBB, command], |r| r.len() > 3 && r[0] == 0x21 && r[2] == command).map(|r| r[3]);
            let on = get(0x03).is_some_and(|v| v != 1);
            done("Cloud Alpha", on.then(|| get(0x0B).map(|l| percent(l, get(0x0C) == Some(1)))).flatten())
        }
        (HYPERX, 0x02CC) if (c.page, c.usage) == (0x01C0, 1) => {
            let d = Dev::open(c)?;
            let get = |command: u8| ask(&d, &[0x0C, 0x02, 0x03, 0x01, 0x00, command], |r| r.len() > 6 && r[0] == 0x0C && r[3] == 1 && r[5] == command).map(|r| r[6]);
            let on = get(0x02) == Some(2);
            done("Cloud III S", on.then(|| get(0x06).map(|l| percent(l, get(0x48) == Some(1)))).flatten())
        }
        (HYPERX, 0x08BE) if (c.page, c.usage) == (0xFF13, 0xFF00) => {
            let d = Dev::open(c)?;
            let get = |command: u8, sub: u8| ask(&d, &[command, sub], |r| r.len() > 3 && r[0] == command + 1);
            let on = get(0x52, 0x01).is_some_and(|r| r[2] != 0);
            done("Cloud Alpha 2", on.then(|| get(0x50, 0x02).map(|r| percent(r[2], r[3] == 1))).flatten())
        }
        (KINGSTON, 0x16C4 | 0x1723) if c.page >= 0xFF00 && c.input >= 15 => {
            let d = Dev::open(c)?;
            done("Cloud Flight", ask(&d, &[0x21, 0xFF, 0x05], |r| r.len() >= 15 && r[0] == 0x21).map(|r| u16::from_be_bytes([r[3], r[4]])).filter(|v| *v > 3000).map(flight))
        }
        _ => None,
    }
}

// ---- Gamepads -----------------------------------------------------------------------------------

/// XInput knows four steps.
pub fn pad_level(level: u8) -> u8 {
    match level {
        0 => 5,
        1 => 30,
        2 => 60,
        _ => 100,
    }
}

/// Gamepads on their own wireless adapter. Those on Bluetooth Windows tells about itself.
pub fn pads() -> Vec<Charged> {
    let mut out = vec![];
    for n in 0..4 {
        let mut b = XINPUT_BATTERY_INFORMATION::default();
        let ok = unsafe { XInputGetBatteryInformation(n, BATTERY_DEVTYPE_GAMEPAD, &mut b) } == 0;
        if ok && matches!(b.BatteryType, BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH) {
            let name = if n == 0 { "Xbox Wireless Controller".to_string() } else { format!("Xbox Wireless Controller {}", n + 1) };
            out.push(Charged { name, kind: Kind::Gamepad, level: pad_level(b.BatteryLevel.0), charging: false, asleep: false });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logitech_questions_and_answers() {
        let q = hidpp_frame(1, 0, 0, &0x1004u16.to_be_bytes());
        assert_eq!(q[..6], [0x11, 1, 0, MARK, 0x10, 0x04]);
        assert_eq!(hidpp_frame(1, 6, 1, &[])[3], 0x10 | MARK);
        assert_eq!(hidpp_battery(0x1004, &[87, 8, 0, 0]), Some(Level(87, false)));
        assert_eq!(hidpp_battery(0x1004, &[0, 4, 1, 0]), Some(Level(60, true)), "a device that knows only steps");
        assert_eq!(hidpp_battery(0x1000, &[50, 30, 1]), Some(Level(50, true)));
        assert_eq!(hidpp_battery(0x1001, &[0x0E, 0xE3, 0x80]), Some(Level(50, true)));
        assert_eq!(hidpp_battery(0x1F20, &[0x0E, 0xE3, 0]), Some(Off));
        assert_eq!(hidpp_battery(0x1F20, &[0x0E, 0xE3, 3]), Some(Level(50, true)));
        assert_eq!((cell(4300), cell(4186), cell(3500), cell(100)), (100, 100, 0, 0));
        assert!((3500..4200).collect::<Vec<u16>>().windows(2).all(|w| cell(w[0]) <= cell(w[1])));
    }

    #[test]
    fn steelseries_answers() {
        let pick = |pid| steel(pid).unwrap().1;
        assert_eq!(pick(0x12AD).answer(&[6, 0x18, 77, 0]), Some(Level(77, false)));
        assert_eq!(pick(0x12B3).answer(&[6, 0x12, 1, 0]), Some(Off));
        assert_eq!(pick(0x12C2).answer(&[0xAA, 0, 0, 0x9A, 1]), Some(Level(100, true)));
        assert_eq!(pick(0x220E).answer(&[0xB0, 0, 2, 1]), Some(Level(50, true)));
        assert_eq!(pick(0x2202).answer(&[0xB0, 0, 3, 3]), Some(Level(75, false)));
        assert_eq!(pick(0x227E).answer(&[0xB0, 0, 91, 1]), Some(Level(91, true)));
        assert_eq!(pick(0x2202).answer(&[0xB0, 0, 3, 0]), Some(Off));
        assert_eq!(pick(0x2232).answer(&[0xB0, 0, 0, 64, 1]), Some(Level(64, true)));
        let mut r = [0u8; 16];
        (r[0], r[1], r[6], r[15]) = (6, 0xB0, 4, 8);
        assert_eq!(pick(0x12E0).answer(&r), Some(Level(50, false)));
        assert_eq!(pick(0x230A).answer(&[0xB0, 0, 0, 3, 3, 80, 60]), Some(Level(60, false)));
        assert_eq!(pick(0x230A).answer(&[0xB0, 0, 0, 2, 2, 80, 60]), Some(Off));
        assert_eq!(pick(0x1838).question(), [0, 0xD2]);
        assert_eq!(pick(0x1838).answer(&[0xD2, 0x80 | 21]), Some(Level(100, true)));
        assert_eq!(pick(0x1838).answer(&[0xD2, 0]), Some(Off));
        assert_eq!(pick(0x1830).answer(&[45, 0, 0]), Some(Level(45, false)));
        assert_eq!(pick(0x2202).answer(&[0xB0]), None, "a cut answer is not a charge");
        assert_eq!(bare(vec![0, 0xB0, 1]), [0xB0, 1]);
    }

    #[test]
    fn asus_answers() {
        let mut r = [0u8; 65];
        (r[1], r[2], r[5]) = (0x12, 7, 3);
        assert_eq!(asus_product(0x18E5).unwrap().2.answer(&r), Some(Level(75, false)), "in quarters");
        (r[5], r[10]) = (88, 1);
        assert_eq!(asus_product(0x1A94).unwrap().2.answer(&r), Some(Level(88, true)));
        assert_eq!(asus_product(0x18E5).unwrap().2.answer(&r), None);
        assert_eq!(asus_product(0x1A85).unwrap().2.question(0), [0, 0x12, 1]);
        (r[6], r[9]) = (40, 1);
        assert_eq!(asus_product(0x1A85).unwrap().2.answer(&r), Some(Level(40, true)));
        let hub = Coll { vid: ASUS, pid: 0x1ACE, iface: Some(2), path: r"\\?\hid#vid_0b05&pid_1ace&mi_02&col03#x".into(), ..Default::default() };
        assert_eq!(omni(&hub).map(|o| o.0), Some(3));
    }

    #[test]
    fn razer_reports() {
        let q = razer_report(0x1F, 0x80);
        assert_eq!((q[0], q[2], q[6], q[7], q[8], q[89], q[90]), (0, 0x1F, 2, 7, 0x80, 2 ^ 7 ^ 0x80, 0));
        let mut r = q;
        (r[1], r[10]) = (2, 200);
        assert_eq!(razer_value(&r, 0x80), Ok(200));
        assert_eq!(razer_value(&r, 0x84), Err(true), "an answer to another question");
        r[1] = 4;
        assert_eq!(razer_value(&r, 0x80), Err(false), "asleep");
    }

    #[test]
    fn corsair_and_hyperx_answers() {
        assert_eq!(void_answer(&[0x64, 0, 0x80 | 60, 0, 1]), Some(Level(60, false)));
        assert_eq!(void_answer(&[0x64, 0, 60, 0, 5]), Some(Level(60, true)));
        assert_eq!(void_answer(&[0x64, 0, 0, 0, 0]), Some(Off));
        assert_eq!(bragi_value(&[0, 9, 2, 0, 0xE8, 3]), Some(1000));
        assert_eq!(bragi_value(&[0, 9, 2, 5, 0xE8, 3]), None);
        assert_eq!(corsair_name("CORSAIR HS70 Pro Wireless Gaming Headset"), "CORSAIR HS70 Pro Wireless");
        assert!(matches!(flight(3700), Level(5..=40, false)));
        assert_eq!(flight(3990), Level(100, false));
        assert_eq!([0, 1, 2, 3].map(pad_level), [5, 30, 60, 100]);
    }

    #[test]
    fn the_list_is_in_order() {
        assert!(SUPPORTED.windows(2).all(|w| w[0].0.to_lowercase() < w[1].0.to_lowercase()));
    }

    #[test]
    #[ignore = "asks this computer's devices"]
    fn what_is_here() {
        println!("{:#?}", read(&crate::hid::list(), &|_| None));
        println!("{:#?}", pads());
    }
}
