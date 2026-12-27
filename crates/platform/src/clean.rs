//! Clearing away what programs leave behind. Only the places named here are touched, links out of them are never
//! followed, and a file in use stays. What belongs to a browser waits until that browser is closed.
use smooth_core::config::{Cleaning, Litter};
use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::UI::Shell::*;

/// A temporary file younger than this may still be wanted.
const WEEK: Duration = Duration::from_secs(7 * 86400);

/// The folders everything is found under.
pub struct Places {
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub temp: PathBuf,
}
impl Places {
    pub fn own() -> Option<Places> {
        let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute() && p.is_dir());
        Some(Places { local: var("LOCALAPPDATA")?, roaming: var("APPDATA")?, temp: std::env::temp_dir() })
    }
}

/// How much there is, or how much is gone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub sizes: [u64; Litter::ALL.len()],
    /// Browsers that are open, and so were left alone.
    pub open: Vec<&'static str>,
}
impl Found {
    pub fn size(&self, l: Litter) -> u64 {
        self.sizes[l as usize]
    }
    /// All that the settings choose.
    pub fn chosen(&self, c: &Cleaning) -> u64 {
        Litter::ALL.iter().filter(|l| c.has(**l)).map(|l| self.size(*l)).sum()
    }
}

struct Browser {
    name: &'static str,
    exe: &'static str,
    /// Under the local folder, and for Opera under the roaming one as well.
    data: &'static str,
    /// Everything of the one profile may lie in the folder itself.
    flat: bool,
}
const CHROMIUM: &[Browser] = &[
    Browser { name: "Chrome", exe: "chrome.exe", data: r"Google\Chrome\User Data", flat: false },
    Browser { name: "Edge", exe: "msedge.exe", data: r"Microsoft\Edge\User Data", flat: false },
    Browser { name: "Brave", exe: "brave.exe", data: r"BraveSoftware\Brave-Browser\User Data", flat: false },
    Browser { name: "Vivaldi", exe: "vivaldi.exe", data: r"Vivaldi\User Data", flat: false },
    Browser { name: "Yandex", exe: "browser.exe", data: r"Yandex\YandexBrowser\User Data", flat: false },
    Browser { name: "Opera", exe: "opera.exe", data: r"Opera Software\Opera Stable", flat: true },
    Browser { name: "Opera GX", exe: "opera.exe", data: r"Opera Software\Opera GX Stable", flat: true },
];
const FIREFOX: (&str, &str) = ("Firefox", "firefox.exe");
const FIREFOX_DATA: &str = r"Mozilla\Firefox\Profiles";

/// What a browser makes again by itself. The storage of websites is not among it: pages may keep work there.
const CACHES: &[&str] = &["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache"];
const SHARED_CACHES: &[&str] = &["ShaderCache", "GrShaderCache", "GraphiteDawnCache"];
const COOKIES: &[&str] = &[r"Network\Cookies", r"Network\Cookies-journal", "Cookies", "Cookies-journal"];
const SHADERS: &[&str] = &["D3DSCache", r"NVIDIA\DXCache", r"NVIDIA\GLCache", r"AMD\DxCache", r"AMD\DxcCache", r"AMD\VkCache", r"AMD\GLCache"];
const CRASHES: &[&str] = &["CrashDumps", r"Microsoft\Windows\WER\ReportArchive", r"Microsoft\Windows\WER\ReportQueue"];

/// Only sizes: nothing is changed.
pub fn look() -> Found {
    let Some(p) = Places::own() else { return Found::default() };
    let mut f = go(&p, &Litter::ALL, false, &running);
    f.sizes[Litter::Bin as usize] = bin();
    f
}
/// Clear what the settings choose. The result is what is gone.
pub fn clean(c: &Cleaning) -> Found {
    let Some(p) = Places::own() else { return Found::default() };
    let chosen: Vec<Litter> = Litter::ALL.into_iter().filter(|l| c.has(*l)).collect();
    let mut f = go(&p, &chosen, true, &running);
    if c.has(Litter::Bin) {
        let was = bin();
        if was > 0 {
            let _ = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
        }
        f.sizes[Litter::Bin as usize] = was.saturating_sub(bin());
    }
    f
}

fn go(p: &Places, what: &[Litter], delete: bool, running: &dyn Fn(&str) -> bool) -> Found {
    let mut f = Found::default();
    let has = |l: Litter| what.contains(&l);
    let mut add = |l: Litter, n: u64| f.sizes[l as usize] += n;
    let mut open = vec![];
    if has(Litter::Browsers) || has(Litter::Cookies) {
        for b in CHROMIUM {
            let roots: Vec<PathBuf> = if b.flat { vec![p.local.join(b.data), p.roaming.join(b.data)] } else { vec![p.local.join(b.data)] };
            let roots: Vec<PathBuf> = roots.into_iter().filter(|r| real_dir(r)).collect();
            if roots.is_empty() {
                continue;
            }
            // Asked right before each one: it may have been opened since.
            if running(b.exe) {
                open.push(b.name);
                if delete {
                    continue;
                }
            }
            for root in roots {
                let mut profiles: Vec<PathBuf> = dirs(&root).into_iter().filter(|d| name(d).is_some_and(|n| n == "Default" || n == "Guest Profile" || n.starts_with("Profile "))).collect();
                if b.flat {
                    profiles.push(root.clone());
                }
                if has(Litter::Browsers) {
                    for d in profiles.iter().flat_map(|d| CACHES.iter().map(|c| d.join(c))).chain(SHARED_CACHES.iter().map(|c| root.join(c))) {
                        add(Litter::Browsers, tree(&d, None, delete));
                    }
                }
                if has(Litter::Cookies) {
                    for d in profiles.iter().flat_map(|d| COOKIES.iter().map(|c| d.join(c))) {
                        add(Litter::Cookies, one(&d, delete));
                    }
                }
            }
        }
        let (cache, data) = (dirs(&p.local.join(FIREFOX_DATA)), dirs(&p.roaming.join(FIREFOX_DATA)));
        if !(cache.is_empty() && data.is_empty()) {
            let busy = running(FIREFOX.1);
            if busy {
                open.push(FIREFOX.0);
            }
            if !(busy && delete) {
                if has(Litter::Browsers) {
                    for d in cache.iter().flat_map(|d| ["cache2", "startupCache"].map(|c| d.join(c))) {
                        add(Litter::Browsers, tree(&d, None, delete));
                    }
                }
                if has(Litter::Cookies) {
                    for d in data.iter().flat_map(|d| ["cookies.sqlite", "cookies.sqlite-wal", "cookies.sqlite-shm"].map(|c| d.join(c))) {
                        add(Litter::Cookies, one(&d, delete));
                    }
                }
            }
        }
    }
    if has(Litter::Temp) {
        // The variable can be set to anything: only a folder made for the purpose is cleared.
        if let Some(t) = p.temp.canonicalize().ok().filter(|t| temporary(t)) {
            add(Litter::Temp, tree(&t, Some(WEEK), delete));
        }
    }
    for (l, list) in [(Litter::Shaders, SHADERS), (Litter::Crashes, CRASHES)] {
        if has(l) {
            for d in list {
                add(l, tree(&p.local.join(d), None, delete));
            }
        }
    }
    f.open = open;
    f
}

fn name(p: &Path) -> Option<&str> {
    p.file_name()?.to_str()
}
fn temporary(p: &Path) -> bool {
    name(p).is_some_and(|n| n.eq_ignore_ascii_case("temp") || n.eq_ignore_ascii_case("tmp")) && p.components().count() > 3
}
/// Links, junctions, and files that live in a cloud.
fn elsewhere(m: &Metadata) -> bool {
    const REPARSE: u32 = 0x400;
    m.file_attributes() & REPARSE != 0
}
fn real_dir(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_dir() && !elsewhere(&m))
}
fn dirs(p: &Path) -> Vec<PathBuf> {
    if !real_dir(p) {
        return vec![];
    }
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| real_dir(p)).collect()
}
/// Neither made nor changed for that long. An unpacked file can be older than the unpacking.
fn old(m: &Metadata, age: Duration) -> bool {
    let long = |t: std::io::Result<SystemTime>| t.is_ok_and(|t| t.elapsed().is_ok_and(|e| e > age));
    long(m.modified()) && long(m.created())
}
fn one(p: &Path, delete: bool) -> u64 {
    match p.symlink_metadata() {
        Ok(m) if m.is_file() && !elsewhere(&m) && (!delete || std::fs::remove_file(p).is_ok()) => m.len(),
        _ => 0,
    }
}
/// What is in a folder, which itself stays.
fn tree(dir: &Path, age: Option<Duration>, delete: bool) -> u64 {
    if !real_dir(dir) {
        return 0;
    }
    let mut n = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let Ok(m) = p.symlink_metadata() else { continue };
        if elsewhere(&m) {
            continue;
        }
        // Looked at first: emptying a folder makes it new.
        let gone = age.is_none_or(|a| old(&m, a));
        if m.is_dir() {
            n += tree(&p, age, delete);
            if delete && gone {
                // Only an empty one goes.
                let _ = std::fs::remove_dir(&p);
            }
        } else if gone {
            n += one(&p, delete);
        }
    }
    n
}

fn bin() -> u64 {
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    match unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut i) } {
        Ok(()) => i.i64Size.max(0) as u64,
        Err(_) => 0,
    }
}

/// Whether a program of this file name runs. When that cannot be told, it does.
fn running(exe: &str) -> bool {
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return true };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let (mut more, mut found) = (Process32FirstW(s, &mut e).is_ok(), false);
        while more && !found {
            found = crate::util::text(&e.szExeFile).eq_ignore_ascii_case(exe);
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn put(p: &Path, days: u64) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"0123456789").unwrap();
        let t = SystemTime::now() - Duration::from_secs(days * 86400);
        let times = std::os::windows::fs::FileTimesExt::set_created(fs::FileTimes::new().set_modified(t), t);
        fs::File::options().write(true).open(p).unwrap().set_times(times).unwrap();
    }
    fn scene(tag: &str) -> (PathBuf, Places) {
        let root = std::env::temp_dir().join(format!("smooth-clean-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let p = Places { local: root.join("Local"), roaming: root.join("Roaming"), temp: root.join("Local").join("Temp") };
        let chrome = p.local.join(r"Google\Chrome\User Data");
        for f in [r"Default\Cache\Cache_Data\f_1", r"Default\Network\Cookies", r"Default\Login Data", r"Default\Bookmarks", r"Profile 1\Code Cache\js\x", r"ShaderCache\data"] {
            put(&chrome.join(f), 1);
        }
        put(&p.local.join(r"Mozilla\Firefox\Profiles\a.default\cache2\entries\1"), 1);
        for f in ["cookies.sqlite", "logins.json", "places.sqlite"] {
            put(&p.roaming.join(r"Mozilla\Firefox\Profiles\a.default").join(f), 1);
        }
        put(&p.temp.join("old.tmp"), 30);
        put(&p.temp.join("new.tmp"), 1);
        put(&p.temp.join(r"dir\new.tmp"), 1);
        put(&p.temp.join(r"dir\old.tmp"), 30);
        put(&p.local.join(r"CrashDumps\a.dmp"), 1);
        put(&p.local.join(r"D3DSCache\1\a"), 1);
        (root, p)
    }

    #[test]
    fn looking_changes_nothing_and_the_defaults_keep_logins() {
        let (root, p) = scene("defaults");
        let seen = go(&p, &Litter::ALL, false, &|_| false);
        assert_eq!(seen.sizes, [40, 20, 10, 10, 0, 20]);
        assert_eq!(go(&p, &Litter::ALL, false, &|_| false), seen);
        let chosen: Vec<Litter> = Litter::ALL.into_iter().filter(|l| Cleaning::default().has(*l)).collect();
        let gone = go(&p, &chosen, true, &|_| false);
        assert_eq!(gone.sizes, [40, 20, 10, 10, 0, 0]);
        let chrome = p.local.join(r"Google\Chrome\User Data\Default");
        for f in [chrome.join(r"Network\Cookies"), chrome.join("Login Data"), chrome.join("Bookmarks"), p.temp.join("new.tmp"), p.temp.join(r"dir\new.tmp")] {
            assert!(f.exists(), "{f:?}");
        }
        assert!(!p.temp.join("old.tmp").exists() && !p.temp.join(r"dir\old.tmp").exists());
        // Cookies only when asked for, and nothing but them.
        assert_eq!(go(&p, &[Litter::Cookies], true, &|_| false).size(Litter::Cookies), 20);
        let fox = p.roaming.join(r"Mozilla\Firefox\Profiles\a.default");
        assert!(!chrome.join(r"Network\Cookies").exists() && chrome.join("Login Data").exists());
        assert!(!fox.join("cookies.sqlite").exists() && fox.join("logins.json").exists() && fox.join("places.sqlite").exists());
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn an_open_browser_is_left_alone() {
        let (root, p) = scene("open");
        let gone = go(&p, &[Litter::Browsers, Litter::Cookies], true, &|e| e == "chrome.exe");
        assert_eq!((gone.open, gone.sizes[0], gone.sizes[5]), (vec!["Chrome"], 10, 10));
        assert!(p.local.join(r"Google\Chrome\User Data\Default\Cache\Cache_Data\f_1").exists());
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn links_are_not_followed() {
        let (root, p) = scene("links");
        let kept = root.join("Documents");
        put(&kept.join("letter.txt"), 30);
        let link = p.temp.join("link");
        let made = std::process::Command::new("cmd").arg("/c").arg("mklink").arg("/J").arg(&link).arg(&kept).output().unwrap();
        assert!(made.status.success());
        go(&p, &Litter::ALL, true, &|_| false);
        assert!(kept.join("letter.txt").exists() && link.exists());
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn only_a_folder_for_temporary_files_is_one() {
        assert!(temporary(Path::new(r"C:\Users\a\AppData\Local\Temp")));
        for no in [r"C:\", r"C:\Users\a\Documents", r"C:\Temp"] {
            assert!(!temporary(Path::new(no)), "{no}");
        }
    }
}
