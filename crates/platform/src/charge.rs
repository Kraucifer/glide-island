//! How full the batteries of wireless things are: what Windows knows of Bluetooth devices, what the 2.4 GHz
//! dongles answer (see `dongles` and `brands`), and what Razer Synapse writes down about the rest.
use crate::Post;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::{BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationKind};
use windows::Foundation::{IPropertyValue, IReference, PropertyType};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, PartialOrd, Ord)]
pub enum Kind {
    Headset,
    Mouse,
    Keyboard,
    Gamepad,
    Phone,
    Speaker,
    #[default]
    Other,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Charged {
    pub name: String,
    pub kind: Kind,
    /// 0–100.
    pub level: u8,
    pub charging: bool,
    /// The device stopped answering (asleep, switched off): `level` is the last one it gave.
    pub asleep: bool,
}

/// Set by the shell while somebody looks at batteries.
pub static WANTED: AtomicBool = AtomicBool::new(false);

/// Everything there is to know right now, headsets first.
pub fn read() -> Vec<Charged> {
    let mut v = bluetooth();
    let asked = crate::dongles::read();
    for d in &asked {
        v.retain(|b| !same(&b.name, &d.name));
    }
    v.extend(asked.iter().cloned());
    // What Synapse writes down, for Razer things no dongle answered for.
    for r in razer().into_iter().filter(|r| !asked.iter().any(|d| same(&d.name, &r.name))) {
        // A headset paired by Bluetooth as well: the dongle knows better.
        v.retain(|b| !same(&b.name, &r.name));
        v.push(r);
    }
    v.extend(crate::elgato::read());
    // A gamepad on Bluetooth is there already, with a better number.
    if !v.iter().any(|c| c.kind == Kind::Gamepad) {
        v.extend(crate::brands::pads());
    }
    v.sort_by_key(|c| (c.kind, c.name.to_lowercase()));
    v
}

fn same(a: &str, b: &str) -> bool {
    let words = |s: &str| s.to_lowercase().replace("razer", "").replace(" bt", "").replace("white edition", "").split_whitespace().collect::<Vec<_>>().join(" ");
    let (a, b) = (words(a), words(b));
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

/// Looks again every minute while wanted; reports only changes.
pub fn watch(post: Post<Vec<Charged>>) {
    crate::util::thread("charge", move || {
        let mut was: Option<Vec<Charged>> = None;
        let mut read_at: Option<Instant> = None;
        loop {
            if WANTED.load(Relaxed) {
                // Every minute; every 15 seconds while a dozing mouse has not answered once.
                let every = Duration::from_secs(if crate::dongles::waiting() { 15 } else { 60 });
                if read_at.is_none_or(|t| t.elapsed() >= every) {
                    read_at = Some(Instant::now());
                    let now = read();
                    if was.as_ref() != Some(&now) {
                        post(now.clone());
                        was = Some(now);
                    }
                }
            } else {
                read_at = None;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

fn number(v: windows_core::IInspectable) -> Option<u32> {
    let p = v.cast::<IPropertyValue>().ok()?;
    Some(match p.Type().ok()? {
        PropertyType::UInt8 => p.GetUInt8().ok()? as u32,
        PropertyType::UInt16 => p.GetUInt16().ok()? as u32,
        PropertyType::UInt32 => p.GetUInt32().ok()?,
        PropertyType::Int16 => p.GetInt16().ok()?.max(0) as u32,
        PropertyType::Int32 => p.GetInt32().ok()?.max(0) as u32,
        _ => return None,
    })
}

/// What a device is: by its class (classic Bluetooth), its appearance (Bluetooth LE) or its name.
pub fn kind_of(major: Option<u32>, minor: Option<u32>, looks: Option<u32>, name: &str) -> Kind {
    match (major, minor) {
        (Some(4), Some(5)) => return Kind::Speaker,
        (Some(4), _) => return Kind::Headset,
        (Some(2), _) => return Kind::Phone,
        (Some(5), Some(m)) if m & 0x0f == 1 || m & 0x0f == 2 => return Kind::Gamepad,
        (Some(5), Some(m)) if (m >> 4) & 3 == 1 => return Kind::Keyboard,
        (Some(5), Some(m)) if (m >> 4) & 3 == 2 => return Kind::Mouse,
        _ => {}
    }
    // The category is the upper ten bits of the appearance.
    match looks.map(|a| (a >> 6, a & 0x3f)) {
        Some((15, 1)) => return Kind::Keyboard,
        Some((15, 2)) => return Kind::Mouse,
        Some((15, 3 | 4)) => return Kind::Gamepad,
        Some((1, _)) => return Kind::Phone,
        Some((37, _)) | Some((65, _)) => return Kind::Headset,
        _ => {}
    }
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&["mouse", "мыш", "viper", "deathadder", "basilisk", "g pro", "mx master", "mx anywhere"]) {
        Kind::Mouse
    } else if has(&["keyboard", "клав", "keys", "huntsman", "blackwidow", "mx keys"]) {
        Kind::Keyboard
    } else if has(&["controller", "gamepad", "геймпад", "xbox", "dualsense", "dualshock", "raikiri", "joy-con", "pad"]) {
        Kind::Gamepad
    } else if has(&["headset", "headphone", "наушник", "buds", "airpods", "earbuds", "blackshark", "kraken", "barracuda", "wh-", "wf-", "arctis"]) {
        Kind::Headset
    } else if has(&["speaker", "колонк", "jbl", "soundlink"]) {
        Kind::Speaker
    } else if has(&["phone", "mobile", "iphone", "galaxy", "pixel", "redmi", "xiaomi"]) {
        Kind::Phone
    } else {
        Kind::Other
    }
}

/// Connected Bluetooth devices that tell their battery to Windows.
fn bluetooth() -> Vec<Charged> {
    const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
    const MAJOR: &HSTRING = h!("System.Devices.Aep.Bluetooth.Cod.Major");
    const MINOR: &HSTRING = h!("System.Devices.Aep.Bluetooth.Cod.Minor");
    const LOOKS: &HSTRING = h!("System.Devices.Aep.Bluetooth.Le.Appearance");
    const BATTERY: &HSTRING = h!("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
    let ask = |selector: Result<HSTRING>, props: &[&HSTRING]| -> Result<Vec<(String, Kind)>> {
        let list: windows_collections::IIterable<HSTRING> = props.iter().map(|p| (*p).clone()).collect::<Vec<_>>().into();
        let all = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector?, &list)?.join()?;
        Ok(all
            .into_iter()
            .filter_map(|d| {
                let p = d.Properties().ok()?;
                let get = |k: &HSTRING| p.Lookup(k).ok();
                let on = get(CONNECTED).and_then(|v| v.cast::<IReference<bool>>().ok()?.Value().ok()).unwrap_or(false);
                let name = d.Name().ok()?.to_string();
                (on && !name.is_empty()).then(|| {
                    let kind = kind_of(get(MAJOR).and_then(number), get(MINOR).and_then(number), get(LOOKS).and_then(number), &name);
                    (name, kind)
                })
            })
            .collect())
    };
    let mut on = ask(BluetoothDevice::GetDeviceSelectorFromPairingState(true), &[CONNECTED, MAJOR, MINOR]).unwrap_or_default();
    for d in ask(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true), &[CONNECTED, LOOKS]).unwrap_or_default() {
        if !on.iter().any(|o| o.0 == d.0) {
            on.push(d);
        }
    }
    if on.is_empty() {
        return vec![];
    }
    // The levels hang on driver-level devices with a similar name.
    let levels = || -> Result<Vec<(String, u8)>> {
        let props: windows_collections::IIterable<HSTRING> = vec![BATTERY.clone()].into();
        let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(h!("System.Devices.DeviceInstanceId:~<\"BTH\""), &props, DeviceInformationKind::Device)?.join()?;
        Ok(all
            .into_iter()
            .filter_map(|d| {
                let v = d.Properties().ok()?.Lookup(BATTERY).ok()?.cast::<IReference<u8>>().ok()?.Value().ok()?;
                Some((d.Name().ok()?.to_string(), v))
            })
            .collect())
    };
    let levels = levels().unwrap_or_default();
    on.into_iter()
        .filter_map(|(name, kind)| {
            let level = levels.iter().find(|(n, _)| n.starts_with(&name)).map(|l| l.1.min(100))?;
            Some(Charged { name, kind, level, charging: false, asleep: false })
        })
        .collect()
}

fn running(exe: &str) -> bool {
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        let mut found = false;
        while more && !found {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            found = String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(exe);
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        found
    }
}

/// The end of a log, where the latest news is.
fn tail(p: &Path, bytes: u64) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(bytes))).ok()?;
    let mut b = vec![];
    f.read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

/// What Synapse last heard from each of its wireless products. While it is not running nobody
/// knows whether a headset is still on, so then there is nothing.
fn razer() -> Vec<Charged> {
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"Razer\RazerAppEngine\User Data\Logs")) else { return vec![] };
    if !running("RazerAppEngine.exe") {
        return vec![];
    }
    let Ok(entries) = std::fs::read_dir(&dir) else { return vec![] };
    // The newest log of each product: products_1401_mw {…}4.log
    let mut newest: Vec<(String, std::time::SystemTime, PathBuf)> = vec![];
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix("products_") else { continue };
        let Some((id, after)) = rest.split_once('_') else { continue };
        if !after.starts_with("mw") || !name.ends_with(".log") {
            continue;
        }
        let Ok(at) = e.metadata().and_then(|m| m.modified()) else { continue };
        match newest.iter_mut().find(|n| n.0 == id) {
            Some(n) if n.1 >= at => {}
            Some(n) => (n.1, n.2) = (at, e.path()),
            None => newest.push((id.to_string(), at, e.path())),
        }
    }
    newest.iter().filter_map(|(_, _, p)| parse_razer(&tail(p, 768 * 1024)?)).collect()
}

/// The number after `key` in `line`, as in `"level":72`.
fn number_after(line: &str, key: &str) -> Option<u32> {
    let at = line.find(key)? + key.len();
    let digits: String = line[at..].chars().skip_while(|c| *c == ' ').take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}
fn text_after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let at = line.find(key)? + key.len();
    let rest = &line[at..];
    Some(&rest[..rest.find('"')?])
}

/// Reads the lines Synapse writes about one product, oldest first, and keeps the latest of each.
pub fn parse_razer(log: &str) -> Option<Charged> {
    let (mut level, mut charging, mut connected, mut name) = (None, false, None, None::<String>);
    for line in log.lines() {
        if line.contains("BATTERY_STATUS") || line.contains("BATTERY STATUS") || line.contains("Get Battery Status") {
            if let Some(v) = number_after(line, "\"level\":") {
                level = Some(v.min(100) as u8);
            }
        }
        if let Some(s) = text_after(line, "\"chargingStatus\":\"") {
            charging = s.to_lowercase().starts_with("charging");
        }
        if line.contains("WIRELESS_CONNECTION_STATUS") {
            if let Some(d) = text_after(line, "\"eventIdDesc\":\"") {
                connected = Some(d.eq_ignore_ascii_case("connected"));
            }
        } else if line.contains("getWirelessConnectionStatus") {
            if let Some(d) = text_after(line, "\"statusEnum\":\"") {
                connected = Some(d.eq_ignore_ascii_case("connected"));
            }
        }
        if let Some(n) = text_after(line, "\"productName\":\"").filter(|n| !n.is_empty()) {
            name = Some(n.to_string());
        }
    }
    if connected == Some(false) {
        return None;
    }
    let name = name.map_or("Razer".to_string(), |n| if n.to_lowercase().starts_with("razer") { n } else { format!("Razer {n}") });
    let kind = if log.contains("Audio") {
        Kind::Headset
    } else if log.contains("Mouse") {
        Kind::Mouse
    } else if log.contains("Keyboard") {
        Kind::Keyboard
    } else {
        kind_of(None, None, None, &name)
    };
    Some(Charged { name, kind, level: level?, charging, asleep: false })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_synapse_says_about_a_headset() {
        let log = r#"[2026/12/26 14:23:23.410] warn: [!] registeredEvent {"rawBuffer":[2,2,96],"recordIdDesc":"WIRELESS_CONNECTION_STATUS","data":{"eventId":1,"eventIdDesc":"Connected"},"productId":1402,"productName":"BlackShark V3","serialNumber":""}
[2026/12/26 14:23:27.514] info: protocolAudio.getBatteryStatus r-> {"status":"SUCCESS","data":[72],"jsonData":{"level":72},"command":[33,0,0],"commandDesc":"Get Battery Status"}
[2026/12/26 14:23:27.516] warn: [!] BATTERY STATUS {"chargingStatus":"NoCharge_BatteryFull","level":72}
[2026/12/26 17:28:22.665] info: rzHardwareEventsAudioValkyrieParser.parse() parseDataFinal:  {"rawBuffer":[2,2,96,0,0,0,5,0,0,0,33,2,1,65],"recordId":33,"recordIdDesc":"BATTERY_STATUS","data":{"level":65}}"#;
        let c = parse_razer(log).unwrap();
        assert_eq!((c.name.as_str(), c.kind, c.level, c.charging), ("Razer BlackShark V3", Kind::Headset, 65, false));
        let off = format!("{log}\n[x] parseDataFinal: {{\"recordIdDesc\":\"WIRELESS_CONNECTION_STATUS\",\"data\":{{\"eventId\":0,\"eventIdDesc\":\"Disconnected\"}}}}");
        assert!(parse_razer(&off).is_none(), "a headset that went off shows nothing");
        let charging = format!("{log}\n[x] warn: [!] BATTERY STATUS {{\"chargingStatus\":\"Charging\",\"level\":66}}");
        assert_eq!(parse_razer(&charging).map(|c| (c.level, c.charging)), Some((66, true)));
        assert!(parse_razer("nothing useful").is_none());
    }
    #[test]
    #[ignore = "reads this computer"]
    fn what_is_here() {
        println!("{:#?}", read());
    }
    #[test]
    fn kinds() {
        assert_eq!(kind_of(Some(4), Some(1), None, "x"), Kind::Headset);
        assert_eq!(kind_of(Some(5), Some(0x20), None, "x"), Kind::Mouse);
        assert_eq!(kind_of(Some(5), Some(0x02), None, "x"), Kind::Gamepad);
        assert_eq!(kind_of(None, None, Some(15 << 6 | 4), "x"), Kind::Gamepad);
        assert_eq!(kind_of(None, None, None, "ROG RAIKIRI PRO"), Kind::Gamepad);
        assert_eq!(kind_of(None, None, None, "Galaxy Mobile"), Kind::Phone);
        assert!(same("BlackShark V3 BT", "Razer BlackShark V3"));
        assert!(!same("ROG RAIKIRI PRO", "Razer BlackShark V3"));
    }
}
