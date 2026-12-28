//! Batteries of wireless things on 2.4 GHz dongles, asked through the dongle's own vendor channel. Only battery
//! questions are sent, in the exact frames the makers' own programs send, and only to the devices they belong to.
//!
//! - Razer BlackShark V3 / V3 Pro: 64-byte output report on interface 5, class 21 = battery. The headset drops its
//!   radio link when asked every few seconds, so it is asked at most every five minutes.
//!   (Protocol: OpenRazer PR #2794, as used by BatteryHub.)
//! - Compx-based mice (LAMZU, Pulsar, ATK / VXE, Kysona, G-Wolves, Hitscan): 17-byte report 08, command 03 =
//!   online, 04 = battery. (Linux hid-kysona, as used by BatteryHub.)
//! - The products of the well-known makers are in `brands`.
//! - "BY" keyboard receivers (AULA, MCHOSE, Redragon): 20-byte report 13, command 4A = battery.
//!   (PyFlat/Device-Battery-Info, as used by BatteryHub.)
use crate::charge::{Charged, Kind};
use crate::hid::{self, Coll, Dev};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The BlackShark loses its link when asked too often.
const HEADSET_EVERY: Duration = Duration::from_secs(5 * 60);

struct Known {
    at: Instant,
    found: Charged,
}

/// Where the last answers are kept, so a device that sleeps through a restart of Smooth still shows.
fn store() -> std::path::PathBuf {
    crate::util::data_dir().join("batteries.txt")
}

fn load() -> HashMap<String, Known> {
    let long_ago = Instant::now().checked_sub(HEADSET_EVERY * 2).unwrap_or_else(Instant::now);
    let text = std::fs::read_to_string(store()).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(5, '\t');
            let (key, kind, level, charging, name) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
            let kind = match kind {
                "headset" => Kind::Headset,
                "mouse" => Kind::Mouse,
                "keyboard" => Kind::Keyboard,
                "other" => Kind::Other,
                _ => return None,
            };
            let level: u8 = level.parse().ok().filter(|l| *l <= 100)?;
            let found = Charged { name: name.into(), kind, level, charging: charging == "1", asleep: true };
            Some((key.to_string(), Known { at: long_ago, found }))
        })
        .collect()
}

fn save(known: &HashMap<String, Known>) {
    let mut lines: Vec<String> = known
        .iter()
        .map(|(k, v)| {
            let kind = match v.found.kind {
                Kind::Headset => "headset",
                Kind::Mouse => "mouse",
                Kind::Keyboard => "keyboard",
                _ => "other",
            };
            format!("{k}\t{kind}\t{}\t{}\t{}", v.found.level, v.found.charging as u8, v.found.name.replace(['\t', '\n'], " "))
        })
        .collect();
    lines.sort();
    let text = lines.join("\n");
    if std::fs::read_to_string(store()).ok().as_deref() != Some(text.as_str()) {
        let _ = std::fs::create_dir_all(crate::util::data_dir());
        let _ = std::fs::write(store(), text);
    }
}

static KNOWN: Mutex<Option<HashMap<String, Known>>> = Mutex::new(None);
/// A dongle answered that its device is asleep, and nothing is known of it yet: worth asking again soon.
static WAITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a device has yet to answer while its dongle is there. Mice doze off within seconds of being left alone.
pub fn waiting() -> bool {
    WAITING.load(std::sync::atomic::Ordering::Relaxed)
}

/// What the dongles plugged in now say. A device that stops answering keeps showing its last level, marked
/// `asleep`, for as long as its dongle stays plugged in; the last levels outlive a restart.
pub fn read() -> Vec<Charged> {
    let colls = hid::list();
    WAITING.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut fresh: Vec<(String, Charged)> = vec![];
    let mut missed: Vec<String> = vec![];
    blackshark(&colls, &mut fresh, &mut missed);
    mice(&colls, &mut fresh, &mut missed);
    keyboards(&colls, &mut fresh, &mut missed);
    for (key, said) in brands(&colls) {
        match said {
            Some(c) => fresh.push((key, c)),
            None => missed.push(key),
        }
    }
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let known = known.get_or_insert_with(load);
    let now = Instant::now();
    for (key, c) in &fresh {
        known.insert(key.clone(), Known { at: now, found: c.clone() });
    }
    for key in missed.iter().filter(|m| !fresh.iter().any(|f| f.0 == **m)) {
        if let Some(k) = known.get_mut(key) {
            k.found.asleep = true;
            k.found.charging = false;
        }
    }
    save(known);
    // A dongle that is not plugged in takes its device along (it stays on file for when it comes back).
    let present: Vec<String> = colls.iter().map(|c| format!("{:04x}:{:04x}", c.vid, c.pid)).collect();
    let mut out: Vec<Charged> = known.iter().filter(|(k, _)| present.iter().any(|p| k.ends_with(p.as_str()))).map(|(_, k)| k.found.clone()).collect();
    out.sort_by_key(|c| (c.kind, c.name.to_lowercase()));
    out
}

/// The known makers' products are asked every two minutes, and at once when something is plugged in or out.
fn brands(colls: &[Coll]) -> Vec<crate::brands::Answer> {
    static ASKED: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    let here: Vec<String> = colls.iter().map(|c| c.path.clone()).collect();
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if asked.as_ref().is_some_and(|(at, were)| at.elapsed() < Duration::from_secs(120) && *were == here) {
        return vec![];
    }
    *asked = Some((Instant::now(), here));
    crate::brands::read(colls, &|key| last(key).map(|l| l.1))
}

fn last(key: &str) -> Option<(Instant, Charged)> {
    let known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.as_ref()?.get(key).map(|k| (k.at, k.found.clone()))
}

fn key(family: &str, c: &Coll) -> String {
    format!("{family}:{:04x}:{:04x}", c.vid, c.pid)
}

// ---- Razer BlackShark V3 ------------------------------------------------------------------------

const RAZER: u16 = 0x1532;
const BLACKSHARK_V3: [u16; 11] = [0x0576, 0x0577, 0x0579, 0x057A, 0x0A4E, 0x0A55, 0x101B, 0x0A51, 0x0A58, 0x101C, 0x101E];

pub fn razer_frame(dir: u8, class: u8) -> [u8; 64] {
    let mut b = [0u8; 64];
    b[0] = 0x02;
    b[2] = 0x60;
    b[6] = 0x04;
    b[9] = dir;
    b[10] = class;
    b[62] = b[..62].iter().fold(0, |x, y| x ^ y);
    b
}

fn razer_get(d: &Dev, class: u8) -> Option<Vec<u8>> {
    if !d.write(&razer_frame(0x80, class)) {
        return None;
    }
    d.read_until(Duration::from_millis(600), |r| r.len() >= 15 && r[0] == 0x02 && r[2] == 0x60 && r[10] == class)
}

fn blackshark(colls: &[Coll], fresh: &mut Vec<(String, Charged)>, missed: &mut Vec<String>) {
    for &pid in &BLACKSHARK_V3 {
        let Some(c) = colls.iter().find(|c| c.vid == RAZER && c.pid == pid && c.iface == Some(5) && c.output >= 64 && c.input >= 15) else { continue };
        let key = key("blackshark", c);
        if last(&key).is_some_and(|(at, _)| at.elapsed() < HEADSET_EVERY) {
            continue;
        }
        let Some(d) = Dev::open(c) else { continue };
        // The handshake the headset expects before it answers.
        d.write(&razer_frame(0x00, 0x02));
        d.write(&razer_frame(0x00, 0x2A));
        d.write(&razer_frame(0x80, 0x2A));
        std::thread::sleep(Duration::from_millis(250));
        d.flush();
        // 0xFF: the dongle is there, the headset is off.
        let Some(r) = razer_get(&d, 0x21).filter(|r| r[13] <= 100) else {
            missed.push(key);
            continue;
        };
        let cable = razer_get(&d, 0x2A).is_some_and(|c| c[13] == 1);
        let pro = matches!(pid, 0x0576 | 0x0577 | 0x0A4E | 0x0A55 | 0x101B | 0x101C);
        let name = if pro { "Razer BlackShark V3 Pro" } else { "Razer BlackShark V3" };
        fresh.push((key, Charged { name: name.into(), kind: Kind::Headset, level: r[13], charging: r[14] != 0 || cable, asleep: false }));
    }
}

// ---- Compx mice ---------------------------------------------------------------------------------

const MOUSE_VENDORS: [u16; 5] = [0x3554, 0x373B, 0x3770, 0x33E4, 0x3710];

pub fn compx_frame(cmd: u8) -> [u8; 17] {
    let mut b = [0u8; 17];
    b[0] = 0x08;
    b[1] = cmd;
    b[16] = compx_sum(&b);
    b
}

fn compx_sum(b: &[u8]) -> u8 {
    0x55u8.wrapping_sub(b[..16].iter().fold(0u8, |x, y| x.wrapping_add(*y)))
}

fn compx_get(d: &Dev, cmd: u8) -> Option<Vec<u8>> {
    d.flush();
    if !d.write(&compx_frame(cmd)) {
        return None;
    }
    d.read_until(Duration::from_millis(500), |r| r.len() >= 17 && r[0] == 0x08 && r[1] == cmd && r[16] == compx_sum(r))
}

fn is_by_receiver(c: &Coll) -> bool {
    matches!((c.vid, c.pid), (0x3554, 0xFA09) | (0x3554, 0xFA08) | (0x3554, 0xFB40) | (0x41E4, 0x2001) | (0x41E4, 0x2004))
}

fn short(product: &str) -> String {
    let mut n = product.trim().to_string();
    for s in [" Wireless Receiver", " Receiver", " Dongle", " 2.4G"] {
        if let Some(x) = n.strip_suffix(s) {
            n = x.trim().to_string();
        }
    }
    n
}

fn mice(colls: &[Coll], fresh: &mut Vec<(String, Charged)>, missed: &mut Vec<String>) {
    let mut done: Vec<(u16, u16)> = vec![];
    // The battery channel is FF02:0002 where there is one.
    let mut cands: Vec<&Coll> = colls.iter().filter(|c| MOUSE_VENDORS.contains(&c.vid) && !is_by_receiver(c) && c.page >= 0xFF00 && c.input == 17 && c.output == 17).collect();
    cands.sort_by_key(|c| !(c.page == 0xFF02 && c.usage == 2));
    for c in cands {
        if done.contains(&(c.vid, c.pid)) {
            continue;
        }
        let Some(d) = Dev::open(c) else { continue };
        let key = key("mouse", c);
        let online = compx_get(&d, 0x03).map(|r| r[6] != 0);
        let battery = if online != Some(false) { compx_get(&d, 0x04) } else { None };
        if online.is_none() && battery.is_none() {
            continue;
        }
        done.push((c.vid, c.pid));
        if battery.is_none() && last(&key).is_none() {
            WAITING.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let Some(r) = battery.filter(|r| r[6] <= 100) else {
            missed.push(key);
            continue;
        };
        let name = match short(&c.product) {
            n if n.is_empty() => "Wireless mouse".to_string(),
            n => n,
        };
        fresh.push((key, Charged { name, kind: Kind::Mouse, level: r[6], charging: r[7] != 0, asleep: false }));
    }
}

// ---- "BY" keyboard receivers --------------------------------------------------------------------

pub fn by_frame(cmd: u8, packets: u8) -> [u8; 20] {
    let mut b = [0u8; 20];
    b[0] = 0x13;
    b[1] = cmd;
    b[2] = packets;
    b[19] = b[..19].iter().fold(0u8, |x, y| x.wrapping_add(*y));
    b
}

fn by_reply(r: &[u8], cmd: u8) -> bool {
    if r.len() < 20 || r[0] != 0x13 || r[1] & 0x7F != cmd || r[4..19].iter().all(|b| *b == 0) {
        return false;
    }
    let sum = r[..19].iter().fold(0u8, |x, y| x.wrapping_add(*y));
    // MCHOSE leaves the trailer at 0 on single-packet frames.
    r[19] == sum || (r[19] == 0 && r[2] == 1 && r[3] == 0)
}

/// A dozing keyboard misses the first request, so it is sent again every 1.3 s for up to 4 s.
fn by_get(d: &Dev, cmd: u8) -> Option<Vec<u8>> {
    d.flush();
    let end = Instant::now() + Duration::from_secs(4);
    let mut sent = 0u8;
    while Instant::now() < end {
        if !d.write(&by_frame(cmd, sent & 1)) {
            return None;
        }
        sent += 1;
        let wait = Duration::from_millis(1300).min(end.saturating_duration_since(Instant::now()));
        if let Some(r) = d.read_until(wait, |r| by_reply(r, cmd)) {
            return Some(r);
        }
    }
    None
}

fn keyboards(colls: &[Coll], fresh: &mut Vec<(String, Charged)>, missed: &mut Vec<String>) {
    let mut done: Vec<(u16, u16)> = vec![];
    for c in colls.iter().filter(|c| is_by_receiver(c) && (c.page == 0xFF02 || c.page == 0xFF04) && c.usage == 2 && c.input >= 20 && c.output >= 20) {
        if done.contains(&(c.vid, c.pid)) {
            continue;
        }
        let Some(d) = Dev::open(c) else { continue };
        let key = key("keyboard", c);
        let Some(r) = by_get(&d, 0x4A).filter(|r| (1..=100).contains(&r[5])) else {
            missed.push(key);
            continue;
        };
        let level = r[5];
        done.push((c.vid, c.pid));
        let charging = r[6] >> 4 == 1;
        let name = match c.vid {
            0x41E4 => "MCHOSE keyboard",
            _ => "AULA keyboard",
        };
        // With the cable in, the level stays where it was when charging began: the last real one is kept.
        let level = if charging && level != 100 { last(&key).map_or(level, |(_, k)| k.level) } else { level };
        fresh.push((key, Charged { name: name.into(), kind: Kind::Keyboard, level, charging, asleep: false }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_carry_their_checks() {
        let r = razer_frame(0x80, 0x21);
        assert_eq!((r[0], r[2], r[6], r[9], r[10]), (2, 0x60, 4, 0x80, 0x21));
        assert_eq!(r[62], 2 ^ 0x60 ^ 4 ^ 0x80 ^ 0x21);
        let m = compx_frame(4);
        assert_eq!(m[16], 0x55u8.wrapping_sub(8 + 4));
        let k = by_frame(0x4A, 1);
        assert_eq!(k[19], 0x13 + 0x4A + 1);
        let mut reply = [0u8; 20];
        reply[..7].copy_from_slice(&[0x13, 0xCA, 0, 0, 0, 75, 0x10]);
        reply[19] = reply[..19].iter().fold(0u8, |x, y| x.wrapping_add(*y));
        assert!(by_reply(&reply, 0x4A));
        assert!(!by_reply(&by_frame(0x4A, 0), 0x4A), "an echo of the request is not the answer");
    }
}
