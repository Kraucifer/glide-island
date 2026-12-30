//! Icons that programs change while they run or for good, such as a browser that takes the colour of its theme. They hang
//! them on their windows or put them on the pinned shortcut, and the program file keeps the one it came with.
use crate::image::{from_hicon, trim, Pixels};
use crate::util::hwnd;
use crate::Post;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// An app on the bar: what it is called there, its program, and its windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Wearer {
    pub id: String,
    pub exe: String,
    pub windows: Vec<isize>,
}

/// For an app the icon it wears now, or nothing when it is the usual one again.
pub type Worn = (String, Option<Pixels>);

/// How often to look when nothing else says that something changed.
const AGAIN: Duration = Duration::from_secs(15);
/// Icons differ when their pixels do by this much on average. The same one in another size stays far below it.
const OTHER: f32 = 0.05;

/// Tells which apps wear another icon than their own whenever that changes. It is sent the apps there are.
pub fn start(size: fn() -> i32, post: Post<Vec<Worn>>) -> Sender<Vec<Wearer>> {
    let (tx, rx) = channel::<Vec<Wearer>>();
    crate::util::thread("worn icons", move || {
        let (mut apps, mut seen, mut looker) = (vec![], HashMap::<String, u64>::new(), Looker::default());
        loop {
            match rx.recv_timeout(AGAIN) {
                Ok(v) => {
                    // A program that has just opened its window may change the icon a little later.
                    std::thread::sleep(Duration::from_millis(400));
                    apps = rx.try_iter().last().unwrap_or(v);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            let mut news = vec![];
            for a in &apps {
                let p = looker.worn(a, size());
                let sum = p.as_ref().map_or(0, sum);
                if seen.get(&a.id).copied().unwrap_or(0) != sum {
                    seen.insert(a.id.clone(), sum);
                    news.push((a.id.clone(), p));
                }
            }
            if !news.is_empty() {
                post(news);
            }
        }
    });
    tx
}

fn sum(p: &Pixels) -> u64 {
    let all = p.bgra.as_chunks::<4>().0.iter();
    all.fold(p.w as u64 * 31 + 1, |h, c| (h.rotate_left(5) ^ u32::from_le_bytes(*c) as u64).wrapping_mul(0x517c_c1b7_2722_0a95)).max(1)
}

/// A shortcut as it was at some time: the program and the place of the icon.
type Link = (SystemTime, Option<(String, String, i32)>);

#[derive(Default)]
pub struct Looker {
    /// The usual icon of an app, small.
    usual: HashMap<String, Option<Pixels>>,
    links: HashMap<PathBuf, Link>,
}
impl Looker {
    /// The icon an app wears in place of its own.
    pub fn worn(&mut self, a: &Wearer, px: i32) -> Option<Pixels> {
        let exe = a.exe.to_lowercase();
        // Apps from the store are known by the icon of their package, and folders each have one of their own.
        if exe.is_empty() || exe.contains("\\windowsapps\\") || exe.ends_with("\\explorer.exe") || exe.ends_with("\\applicationframehost.exe") || a.id.contains('!') {
            return None;
        }
        let first = a.windows.iter().min().copied();
        let named = first.and_then(relaunch_icon);
        let file = named.or_else(|| self.pinned(&exe)).and_then(|(path, i)| from_file(&path, i, px));
        let p = file.or_else(|| first.and_then(window_icon))?;
        let usual = self.usual.entry(a.id.clone()).or_insert_with(|| crate::apps::icon(&a.id, 32).map(|p| face(&p)));
        // Without anything to compare it with it is better than nothing.
        usual.as_ref().is_none_or(|u| apart(u, &face(&p)) > OTHER).then_some(p)
    }
    /// The icon given to the shortcut on the taskbar that leads to a program.
    fn pinned(&mut self, exe: &str) -> Option<(String, i32)> {
        let dir = PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
        for f in std::fs::read_dir(dir).ok()?.flatten() {
            let (path, Ok(time)) = (f.path(), f.metadata().and_then(|m| m.modified())) else { continue };
            if self.links.get(&path).is_none_or(|l| l.0 != time) {
                self.links.insert(path.clone(), (time, read_link(&path)));
            }
            if let Some((target, icon, i)) = &self.links[&path].1 {
                if target.to_lowercase() == exe && !icon.is_empty() && icon.to_lowercase() != exe {
                    return Some((icon.clone(), *i));
                }
            }
        }
        None
    }
}

fn read_link(path: &Path) -> Option<(String, String, i32)> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path.as_os_str()), STGM_READ).ok()?;
        let (mut target, mut icon, mut i) = ([0u16; 1024], [0u16; 1024], 0);
        l.GetPath(&mut target, std::ptr::null_mut(), 0).ok()?;
        l.GetIconLocation(&mut icon, &mut i).ok()?;
        Some((crate::util::text(&target), crate::util::text(&icon), i))
    }
}
/// The icon a window asks for when it is pinned: a file and a number after a comma.
fn relaunch_icon(h: isize) -> Option<(String, i32)> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(hwnd(h)).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_RelaunchIconResource).ok()?.to_string();
        let (path, i) = v.rsplit_once(',')?;
        Some((path.trim_matches('"').to_string(), i.trim().parse().ok()?)).filter(|p| !p.0.is_empty())
    }
}
fn from_file(path: &str, i: i32, px: i32) -> Option<Pixels> {
    unsafe {
        let mut full = [0u16; 1024];
        windows::Win32::System::Environment::ExpandEnvironmentStringsW(&HSTRING::from(path), Some(&mut full));
        let mut h = HICON::default();
        SHDefExtractIconW(PCWSTR(full.as_ptr()), i, 0, Some(&mut h), None, px as u32).ok().ok()?;
        let p = from_hicon(h);
        let _ = DestroyIcon(h);
        p.map(trim)
    }
}
/// The large icon a window shows. A program that does not answer has none.
fn window_icon(h: isize) -> Option<Pixels> {
    unsafe {
        let mut r = 0usize;
        let ok = SendMessageTimeoutW(hwnd(h), WM_GETICON, WPARAM(ICON_BIG as usize), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 100, Some(&mut r));
        // It belongs to the program.
        let p = (ok.0 != 0 && r != 0).then(|| from_hicon(HICON(r as _))).flatten().filter(|p| p.w >= 24)?;
        Some(trim(p))
    }
}

/// An icon made small enough to compare it with one of another size.
fn face(p: &Pixels) -> Pixels {
    p.shrink(12, 12)
}
/// How far two of them are apart, 0 to 1.
fn apart(a: &Pixels, b: &Pixels) -> f32 {
    if (a.w, a.h) != (b.w, b.h) {
        return 1.0;
    }
    a.bgra.iter().zip(&b.bgra).map(|(a, b)| a.abs_diff(*b) as f32).sum::<f32>() / (a.bgra.len().max(1) as f32 * 255.0)
}

/// For a look from outside: how far the icon an app wears is from its own, and whether it counts as another one.
pub fn check(a: &Wearer, px: i32) -> (Option<f32>, Option<Pixels>) {
    let own = crate::apps::icon(&a.id, 32).map(|p| face(&p));
    let first = a.windows.iter().min().copied();
    let far = first.and_then(window_icon).zip(own).map(|(p, u)| apart(&u, &face(&p)));
    (far, Looker::default().worn(a, px))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disc(px: u32, bgr: [u8; 3]) -> Pixels {
        let r = px as f32 / 2.0;
        let at = |i: u32| ((i % px) as f32 + 0.5 - r, (i / px) as f32 + 0.5 - r);
        let inside = |i: u32| at(i).0.hypot(at(i).1) < r - 0.5;
        Pixels { w: px, h: px, bgra: (0..px * px).flat_map(|i| if inside(i) { [bgr[0], bgr[1], bgr[2], 255] } else { [0; 4] }).collect() }
    }
    #[test]
    fn another_colour_is_another_icon_and_another_size_is_not() {
        let red = face(&disc(32, [40, 30, 230]));
        assert!(apart(&red, &face(&disc(64, [40, 30, 230]))) < OTHER);
        assert!(apart(&red, &face(&disc(48, [230, 60, 140]))) > OTHER);
        assert_ne!(sum(&disc(32, [40, 30, 230])), sum(&disc(32, [41, 30, 230])));
    }
}
