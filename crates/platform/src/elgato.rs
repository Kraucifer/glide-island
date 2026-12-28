//! The battery of an Elgato Key Light Mini. It has no dongle: it answers on the local network, where Windows finds
//! it by its announcement (`_elg._tcp`). Looked for only where Elgato's own program is installed, and asked only at
//! an address of the local network. (Protocol: python-elgato.) Nothing else Elgato makes has a battery.
use crate::charge::{Charged, Kind};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationKind};
use windows::Foundation::IReferenceArray;

const EVERY: Duration = Duration::from_secs(10 * 60);
const PORT: u16 = 9123;

static FOUND: Mutex<(Option<Instant>, Vec<Charged>)> = Mutex::new((None, vec![]));
static BUSY: AtomicBool = AtomicBool::new(false);

/// What the lamps said last. Asks again in the background: a network may be slow.
pub fn read() -> Vec<Charged> {
    let last = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if last.0.is_none_or(|t| t.elapsed() >= EVERY) && installed() && !BUSY.swap(true, Relaxed) {
        crate::util::thread("elgato", || {
            let lamps = look().unwrap_or_default();
            *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = (Some(Instant::now()), lamps);
            BUSY.store(false, Relaxed);
        });
    }
    last.1.clone()
}

fn installed() -> bool {
    std::env::var_os("ProgramFiles").is_some_and(|p| std::path::Path::new(&p).join("Elgato").is_dir())
}

fn look() -> Result<Vec<Charged>> {
    const ADDRESS: &HSTRING = h!("System.Devices.IpAddress");
    let query = h!("System.Devices.AepService.ProtocolId:={4526e8c1-8aac-4153-9b16-55e86ada0e54} AND System.Devices.Dnssd.Domain:=\"local\" AND System.Devices.Dnssd.ServiceName:=\"_elg._tcp\"");
    let props: windows_collections::IIterable<HSTRING> = vec![ADDRESS.clone()].into();
    let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(query, &props, DeviceInformationKind::AssociationEndpointService)?.join()?;
    let mut out = vec![];
    for d in all {
        let ips = d.Properties()?.Lookup(ADDRESS).and_then(|v| v.cast::<IReferenceArray<HSTRING>>()).and_then(|v| v.Value());
        let Some(ip) = ips.ok().and_then(|v| v.iter().find_map(|a| a.to_string().parse::<Ipv4Addr>().ok()).filter(near)) else { continue };
        let Some((level, charging)) = crate::web::at_home(ip, PORT, "/elgato/battery-info").ok().and_then(|t| parse(&t)) else { continue };
        let name = d.Name()?.to_string();
        let name = if name.to_lowercase().starts_with("elgato") { name } else { format!("Elgato {name}") };
        out.push(Charged { name, kind: Kind::Other, level, charging, asleep: false });
    }
    Ok(out)
}

/// An address of the local network and no other.
pub fn near(ip: &Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local()
}

/// `{"powerSource":2,"level":78.57,"status":0,…}`; status 2 is charging. A lamp without a battery says nothing of the kind.
pub fn parse(text: &str) -> Option<(u8, bool)> {
    let after = |key: &str| {
        let rest = text[text.find(key)? + key.len()..].trim_start_matches([' ', ':']);
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
        rest[..end].parse::<f32>().ok()
    };
    let level = after("\"level\"").filter(|l| (0.0..=100.0).contains(l))?;
    Some((level.round() as u8, after("\"status\"") == Some(2.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_a_lamp_says() {
        assert_eq!(parse(r#"{"powerSource":1,"level":78.57,"status":2,"currentBatteryVoltage":3894}"#), Some((79, true)));
        assert_eq!(parse(r#"{ "level" : 5, "status": 0 }"#), Some((5, false)));
        assert_eq!(parse("not found"), None);
        assert_eq!(parse(r#"{"level":170}"#), None);
    }
    #[test]
    fn only_the_local_network() {
        assert!(near(&Ipv4Addr::new(192, 168, 1, 20)) && near(&Ipv4Addr::new(10, 0, 0, 4)));
        assert!(!near(&Ipv4Addr::new(8, 8, 8, 8)) && !near(&Ipv4Addr::LOCALHOST));
    }
}
