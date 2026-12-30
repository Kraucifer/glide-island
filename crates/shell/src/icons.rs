//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// The picture of whoever uses this computer: their own file and the one of the Windows account, see `me_key`.
pub const ME: &str = "me:";
/// Both files, the first that can be read is shown. No path has a `|` in it.
pub fn me_key(own: &str, account: &str) -> String {
    format!("{ME}{own}|{account}")
}
fn first_of<T>(both: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
    both.split('|').filter(|p| !p.is_empty()).find_map(read)
}

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// The cover of a game, by its number in Steam.
pub const COVER: &str = "cover:";

/// The picture behind the shadow samples in the settings, and the same seen through frosted glass.
pub const BACKDROP: &str = "asset:backdrop";
pub const BACKDROP_FROST: &str = "asset:backdrop-frost";
const BACKDROP_JPG: &[u8] = include_bytes!("../res/backdrop.jpg");

/// A sample of a shadow preset around a box: `shadow:<preset>:<w>x<h>:<radius>:<d|l>`, sizes in units.
pub fn shadow_key(p: smooth_core::config::Shadow, w: f32, h: f32, radius: f32, dark: bool) -> String {
    format!("shadow:{}:{}x{}:{}:{}", p as u8, w.round(), h.round(), radius.round(), if dark { 'd' } else { 'l' })
}
/// How much smaller than on the screen a shadow sample is, so that it fits its small box.
pub const SAMPLE: f32 = 0.7;
/// Pixels per unit of the samples: sharp enough on any screen.
const SAMPLE_PX: f32 = 2.0;
/// How far past its box the picture of a shadow sample goes, in units.
pub fn shadow_reach(p: smooth_core::config::Shadow) -> f32 {
    (crate::overlay::shadow_look(p, true).reach() * SAMPLE).ceil()
}
fn shadow_sample(spec: &str) -> Option<Pixels> {
    let mut it = spec.split(':');
    let p = smooth_core::config::Shadow::ALL.get(it.next()?.parse::<usize>().ok()?).copied()?;
    let (w, h) = it.next()?.split_once('x')?;
    let (w, h): (f32, f32) = (w.parse().ok()?, h.parse().ok()?);
    let radius: f32 = it.next()?.parse().ok()?;
    let dark = it.next()? == "d";
    let look = crate::overlay::shadow_look(p, dark);
    let k = SAMPLE_PX;
    let (w, h, bgra) = smooth_compose::glass::shadow_pixels(w * k, h * k, shadow_reach(p) * k, radius * k, &look.sized(SAMPLE * k));
    Some(Pixels { w, h, bgra })
}

/// Slow; runs on a worker thread.
pub fn load(key: &str) -> Option<Pixels> {
    if key == BACKDROP || key == BACKDROP_FROST {
        let mut p = image::decode(BACKDROP_JPG, 0).ok()?;
        if key == BACKDROP_FROST {
            p.blur(10);
        }
        return Some(p);
    }
    if let Some(spec) = key.strip_prefix("shadow:") {
        return shadow_sample(spec);
    }
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(app) = key.strip_prefix(COVER) {
        return apps::steam_cover(app, 360);
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if let Some(both) = key.strip_prefix(ME) {
        return first_of(both, |p| image::load(p, 240).ok());
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    apps::icon(key, SIZE.load(Relaxed)).or_else(|| apps::sender_icon(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_own_picture_then_the_one_of_windows_then_the_letter() {
        let shown = |own: &str, account: &str, there: &[&str]| first_of(me_key(own, account).strip_prefix(ME).unwrap(), |p| there.contains(&p).then(|| p.to_string()));
        let (own, account) = (r"C:\own.png", r"C:\account.jpg");
        assert_eq!(shown(own, account, &[own, account]).as_deref(), Some(own));
        assert_eq!(shown("", account, &[own, account]).as_deref(), Some(account), "nothing chosen");
        assert_eq!(shown(own, account, &[account]).as_deref(), Some(account), "the chosen file is gone");
        assert_eq!(shown(own, "", &[own]).as_deref(), Some(own));
        // Nothing to show: the letter stays.
        assert_eq!(shown(own, account, &[]), None);
        assert_eq!(shown("", "", &[]), None);
    }
    #[test]
    fn a_missing_file_gives_way_to_the_next() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let dir = std::env::temp_dir().join(format!("smooth-me-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (gone, broken, good) = (dir.join("gone.png"), dir.join("broken.png"), dir.join("good.png"));
        std::fs::write(&broken, b"not a picture").unwrap();
        image::save_png(&good, &Pixels { w: 2, h: 1, bgra: vec![255; 8] }).unwrap();
        let size = |own: &std::path::Path, account: &std::path::Path| load(&me_key(&own.to_string_lossy(), &account.to_string_lossy())).map(|p| (p.w, p.h));
        assert_eq!(size(&gone, &good), Some((2, 1)));
        assert_eq!(size(&broken, &good), Some((2, 1)));
        assert_eq!(size(&gone, &broken), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
