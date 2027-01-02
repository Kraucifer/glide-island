//! The banners of Windows, switched off for one program after another while the shell tells of notifications itself. This
//! is what "Show notification banners" in the settings of Windows does: the notifications still reach its list, where
//! they are read from. What was there before is kept in a file, and comes back when the shell ends.
use crate::util;
use std::io::Write;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const NAME: &str = "ShowBanner";

fn file() -> PathBuf {
    util::data_dir().join("banners.txt")
}
/// Those with buttons nobody else has: to take a call, and to silence an alarm.
fn needed(sender: &str) -> bool {
    let s = sender.to_lowercase();
    s.starts_with("microsoft.windowsalarms_") || s.contains("systemtoast.calling") || s.starts_with("microsoft.yourphone_") && s.ends_with("!app")
}
/// What was changed, and what had been there: nothing, or a number.
fn read(text: &str) -> Vec<(String, Option<u32>)> {
    text.lines().filter_map(|l| l.split_once('\t')).filter(|l| !l.0.is_empty()).map(|(s, v)| (s.to_string(), v.parse().ok())).collect()
}

/// No banners from any program Windows knows of, nor from these senders.
pub fn hush<'a>(senders: impl Iterator<Item = &'a str>) {
    hush_in(KEY, &file(), util::reg_keys(HKEY_CURRENT_USER, KEY).into_iter().chain(senders.map(str::to_string)));
}
/// As it was before.
pub fn give_back() {
    give_back_in(KEY, &file());
}
fn hush_in(key: &str, file: &Path, senders: impl Iterator<Item = String>) {
    let known = read(&std::fs::read_to_string(file).unwrap_or_default());
    for s in senders.filter(|s| !s.is_empty() && !s.contains(['\t', '\n']) && !needed(s)) {
        let path = format!("{key}\\{s}");
        let was = util::reg_u32(HKEY_CURRENT_USER, &path, NAME);
        if was == Some(0) {
            continue;
        }
        // Written down first: what is not known cannot be given back.
        if !known.iter().any(|k| k.0 == s) {
            let line = format!("{s}\t{}\n", was.map(|v| v.to_string()).unwrap_or_default());
            let to = std::fs::OpenOptions::new().create(true).append(true).open(file);
            if to.and_then(|mut f| f.write_all(line.as_bytes())).is_err() {
                return;
            }
        }
        let _ = util::reg_set_u32(HKEY_CURRENT_USER, &path, NAME, 0);
    }
}
fn give_back_in(key: &str, file: &Path) {
    let Ok(text) = std::fs::read_to_string(file) else { return };
    for (s, was) in read(&text) {
        let path = format!("{key}\\{s}");
        // Changed in the settings of Windows since then: that counts.
        if util::reg_u32(HKEY_CURRENT_USER, &path, NAME) != Some(0) {
            continue;
        }
        match was {
            Some(v) => drop(util::reg_set_u32(HKEY_CURRENT_USER, &path, NAME, v)),
            None => util::reg_delete(HKEY_CURRENT_USER, &path, NAME),
        }
    }
    let _ = std::fs::remove_file(file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banners_come_back_as_they_were() {
        let key = format!(r"Software\GlideIsland.Test{}", std::process::id());
        let file = std::env::temp_dir().join(format!("glide-banners-{}.txt", std::process::id()));
        let at = |s: &str| util::reg_u32(HKEY_CURRENT_USER, &format!("{key}\\{s}"), NAME);
        util::reg_set_u32(HKEY_CURRENT_USER, &format!("{key}\\On"), NAME, 1).unwrap();
        util::reg_set_u32(HKEY_CURRENT_USER, &format!("{key}\\Off"), NAME, 0).unwrap();
        let all = ["On", "Off", "New", r"{1}\Dir\app.exe", "Microsoft.WindowsAlarms_x!App"];
        for _ in 0..2 {
            hush_in(&key, &file, all.iter().map(|s| s.to_string()));
            assert_eq!(all.map(at), [Some(0), Some(0), Some(0), Some(0), None], "an alarm keeps its buttons");
        }
        give_back_in(&key, &file);
        assert_eq!(all.map(at), [Some(1), Some(0), None, None, None], "what the user had switched off stays off");
        assert!(!file.exists());
        util::reg_delete_tree(HKEY_CURRENT_USER, &key);
    }
}
