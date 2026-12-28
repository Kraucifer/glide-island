//! Shake the mouse to find the pointer: a magnifying glass opens around it and goes with it, or, as on a Mac, the
//! pointer itself grows while the mouse is shaken and shrinks back after.
//! A thread of its own looks where the pointer is; Windows is asked for bigger pointers only while it grows.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

static ON: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// How many times larger the pointer gets, in hundredths.
static MOST: AtomicU32 = AtomicU32::new(300);
/// Hold back, for instance while a game runs: nothing grows, and a grown pointer goes back at once.
static PAUSED: AtomicBool = AtomicBool::new(false);
/// A magnifying glass opens, rather than the pointer growing.
static GLASS: AtomicBool = AtomicBool::new(false);
/// Makes the glass, on the thread that looks at the mouse. Set by the part of the program that can draw.
static MAKER: OnceLock<Maker> = OnceLock::new();

/// A magnifying glass around the pointer.
pub trait Glass {
    /// The pointer is at `x`, `y`; `k` is how far the glass is open, 0 to 1. False when it cannot be shown.
    fn show(&mut self, x: i32, y: i32, k: f32, zoom: f32) -> bool;
    fn hide(&mut self);
    /// Called all the time; while the glass is open it waits for the next picture of the screen.
    fn pump(&mut self);
}
pub type Maker = fn() -> Option<Box<dyn Glass>>;
pub fn glass_by(make: Maker) {
    let _ = MAKER.set(make);
}

/// How long the glass stays once the mouse rests: long enough to read what is in it.
const REST: u64 = 1500;

/// How far back the movements are looked at.
const WINDOW: u64 = 600;

/// Tells a shake from moving the pointer somewhere, however fast. Points in pixels, times in milliseconds.
#[derive(Debug, Default)]
pub struct Shaker {
    pts: VecDeque<(u64, i32, i32)>,
}

impl Shaker {
    /// The pointer is at `x`, `y` at `t`. True while the latest movements are a shake: the pointer goes back and forth
    /// along one direction, a good way each time, quickly, and ends up about where it began. `scale` is the size of
    /// the screen's pixels against 96 dpi.
    pub fn push(&mut self, t: u64, x: i32, y: i32, scale: f32) -> bool {
        if self.pts.back().is_some_and(|p| (p.1, p.2) == (x, y)) {
            // Standing still is not shaking, and keeps nothing.
            self.pts.retain(|p| t.saturating_sub(p.0) <= WINDOW);
            return false;
        }
        self.pts.push_back((t, x, y));
        while self.pts.front().is_some_and(|p| t.saturating_sub(p.0) > WINDOW) {
            self.pts.pop_front();
        }
        if self.pts.len() < 5 {
            return false;
        }
        let swing = 40.0 * scale;
        // Long strokes along one axis that turn back.
        let strokes = |along: fn(&(u64, i32, i32)) -> i32| {
            let (mut n, mut dir, mut run) = (0, 0, 0.0);
            for w in self.pts.iter().collect::<Vec<_>>().windows(2) {
                let d = along(w[1]) - along(w[0]);
                if d == 0 {
                    continue;
                }
                if d.signum() != dir {
                    if run >= swing {
                        n += 1;
                    }
                    (dir, run) = (d.signum(), 0.0);
                }
                run += d.abs() as f32;
            }
            n + (run >= swing) as i32
        };
        let path: f32 = self.pts.iter().collect::<Vec<_>>().windows(2).map(|w| ((w[1].1 - w[0].1) as f32).hypot((w[1].2 - w[0].2) as f32)).sum();
        let (a, b) = (self.pts.front().unwrap(), self.pts.back().unwrap());
        let net = ((b.1 - a.1) as f32).hypot((b.2 - a.2) as f32);
        strokes(|p| p.1).max(strokes(|p| p.2)) >= 4 && path >= 900.0 * scale && net < path * 0.35
    }
    pub fn forget(&mut self) {
        self.pts.clear();
    }
    /// Whether the pointer went a good way in the last moments: a shake makes some 2000 pixels a second.
    fn fast(&self, t: u64, scale: f32) -> bool {
        let mut way = 0.0;
        for w in self.pts.iter().collect::<Vec<_>>().windows(2).rev().take_while(|w| t.saturating_sub(w[1].0) <= 120) {
            way += ((w[1].1 - w[0].1) as f32).hypot((w[1].2 - w[0].2) as f32);
        }
        way >= 90.0 * scale
    }
}

/// Where the size of the pointer is going, 0 (as it is) to 1 (as large as it gets).
#[derive(Debug, Default)]
struct Grow {
    level: f32,
    /// When the mouse was last found shaking.
    shook: Option<u64>,
}
impl Grow {
    /// Up in a sixth of a second while shaking; held a little after, and for as long as `keep` says, then down in a
    /// third of a second.
    fn step(&mut self, t: u64, shaking: bool, keep: bool, dt: f32) -> f32 {
        if shaking {
            self.shook = Some(t);
        }
        let held = self.shook.is_some_and(|s| keep || t.saturating_sub(s) < 280);
        self.level = if held { (self.level + dt / 0.16).min(1.0) } else { (self.level - dt / 0.32).max(0.0) };
        if self.level == 0.0 {
            self.shook = None;
        }
        // Eased both ways, so that it swells and settles rather than jumps.
        let k = self.level;
        k * k * (3.0 - 2.0 * k)
    }
    /// Go back now, whatever the mouse does, until it is shaken again.
    fn end(&mut self) {
        self.shook = None;
    }
}

/// How long the mouse goes slowly, or rests, between one shake and the next.
const PAUSE: u64 = 200;

/// Tells one shake from the next: the first opens the glass, another one shuts it.
#[derive(Debug, Default)]
struct Turns {
    /// When the mouse last went as fast as in a shake; none between two shakes.
    last: Option<u64>,
    /// When the mouse was last looked at.
    seen: u64,
    /// This shake has shut the glass, or a click has: the rest of it does not open it again.
    shut: bool,
}
#[derive(Debug, PartialEq)]
enum Turn {
    Open,
    Shut,
    Nothing,
    /// The shake is over: what was seen of it must not count for the next.
    Over,
}
impl Turns {
    /// `fast`: the mouse goes quickly, whether or not that looks like a shake at this moment: turning about, a shake
    /// may not for a while.
    fn step(&mut self, t: u64, shaking: bool, fast: bool, open: bool) -> Turn {
        // Opening the glass takes a moment in which nobody looks at the mouse: that is no pause.
        if t.saturating_sub(self.seen) > 100 && self.last.is_some() {
            self.last = Some(t);
        }
        self.seen = t;
        // What was a shake goes on looking like one for a while, however slow the mouse is by then.
        if !(shaking && fast) {
            if fast && self.last.is_some() {
                self.last = Some(t);
            }
            if self.last.is_some_and(|l| t.saturating_sub(l) > PAUSE) {
                *self = Turns { seen: t, ..Default::default() };
                return Turn::Over;
            }
            return Turn::Nothing;
        }
        let another = self.last.replace(t).is_none();
        if another && open {
            self.shut = true;
            return Turn::Shut;
        }
        if self.shut {
            Turn::Nothing
        } else {
            Turn::Open
        }
    }
}

/// A click or Esc: the user has seen enough, or goes on working.
fn pressed() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_ESCAPE].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// The pointers that grow: the arrow, the text beam and the hand over links.
const KINDS: [(SYSTEM_CURSOR_ID, &str, &str); 3] = [(OCR_NORMAL, "Arrow", "aero_arrow.cur"), (OCR_IBEAM, "IBeam", ""), (OCR_HAND, "Hand", "aero_link.cur")];

fn expand(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('%') {
            Some(j) => {
                out.push_str(&std::env::var(&after[..j]).unwrap_or_default());
                rest = &after[j + 1..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out + rest
}

/// One pointer of the user's scheme at `size` pixels.
fn load(kind: usize, size: i32) -> Option<HCURSOR> {
    let (id, name, file) = KINDS[kind];
    let path = crate::util::reg_text(HKEY_CURRENT_USER, r"Control Panel\Cursors", name)
        .map(|s| expand(s.trim_end_matches('\0')))
        .filter(|s| !s.is_empty())
        .or_else(|| (!file.is_empty()).then(|| expand(&format!(r"%SystemRoot%\Cursors\{file}"))));
    unsafe {
        let h = match path {
            Some(p) => LoadImageW(None, &HSTRING::from(p), IMAGE_CURSOR, size, size, LR_LOADFROMFILE),
            None => LoadImageW(None, PCWSTR(id.0 as usize as *const u16), IMAGE_CURSOR, size, size, LR_DEFAULTCOLOR),
        };
        h.ok().map(|h| HCURSOR(h.0))
    }
}

/// The size the pointer has when nothing is grown, in pixels of this screen.
fn base() -> i32 {
    let size = crate::util::reg_u32(HKEY_CURRENT_USER, r"Control Panel\Cursors", "CursorBaseSize").unwrap_or(32).clamp(16, 256);
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    (size * dpi / 96) as i32
}

/// A file that says the pointer may be left large: then it is put back the next time Smooth starts.
fn mark() -> std::path::PathBuf {
    crate::util::data_dir().join("pointer-grown")
}

/// Put the pointers of the user's scheme back, as they were.
pub fn restore() {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    let _ = std::fs::remove_file(mark());
}
/// After a crash with the pointer large.
pub fn restore_if_left() {
    if mark().exists() {
        restore();
    }
}

/// For checking by hand: the base size, and for each pointer the size Windows really made at a few sizes asked for.
/// Changes nothing on the screen.
pub fn check() -> String {
    let base = base();
    let mut out = format!("base {base}px\n");
    for (kind, (_, name, _)) in KINDS.iter().enumerate() {
        out += &format!("{name}:");
        for k in [1.0, 2.0, 3.0, 5.0] {
            let size = ((base as f32 * k) as i32).min(256);
            let got = load(kind, size).map(|h| unsafe {
                let mut info = ICONINFO::default();
                let w = if GetIconInfo(HICON(h.0), &mut info).is_ok() {
                    let mut b = windows::Win32::Graphics::Gdi::BITMAP::default();
                    let bmp = if info.hbmColor.is_invalid() { info.hbmMask } else { info.hbmColor };
                    windows::Win32::Graphics::Gdi::GetObjectW(bmp.into(), size_of::<windows::Win32::Graphics::Gdi::BITMAP>() as i32, Some(&mut b as *mut _ as _));
                    let _ = windows::Win32::Graphics::Gdi::DeleteObject(info.hbmColor.into());
                    let _ = windows::Win32::Graphics::Gdi::DeleteObject(info.hbmMask.into());
                    b.bmWidth
                } else {
                    0
                };
                let _ = DestroyCursor(h);
                w
            });
            out += &format!(" {size}->{}", got.map_or("failed".into(), |w| w.to_string()));
        }
        out += "\n";
    }
    // What one step of growing costs: all three made at a new size.
    let t = std::time::Instant::now();
    for i in 0..10 {
        for kind in 0..KINDS.len() {
            if let Some(h) = load(kind, base * 2 + i) {
                unsafe {
                    let _ = DestroyCursor(h);
                }
            }
        }
    }
    out += &format!("one step: {:.1} ms\n", t.elapsed().as_secs_f32() * 100.0);
    out
}

/// Turn it on or off; `most` is how many times larger the pointer gets, or what is under it with `glass`.
pub fn set(on: bool, glass: bool, most: f32) {
    GLASS.store(glass, Relaxed);
    MOST.store((most.clamp(1.5, 6.0) * 100.0) as u32, Relaxed);
    ON.store(on, Relaxed);
    if on && !RUNNING.swap(true, Relaxed) {
        crate::util::thread("shake", run);
    }
}
pub fn pause(p: bool) {
    PAUSED.store(p, Relaxed);
}

fn run() {
    let mut shaker = Shaker::default();
    let mut grow = Grow::default();
    let mut shown = 0;
    let mut lens: Option<Box<dyn Glass>> = None;
    // Opened now; and whether it can be at all.
    let (mut open, mut able) = (false, true);
    let mut turns = Turns::default();
    let (mut moved_at, mut last_at) = (0, (0, 0));
    let (mut was, mut still) = (unsafe { GetTickCount64() }, 0u64);
    while ON.load(Relaxed) {
        let t = unsafe { GetTickCount64() };
        let dt = (t.saturating_sub(was) as f32 / 1000.0).min(0.1);
        was = t;
        let mut p = POINT::default();
        let at = unsafe { GetCursorPos(&mut p) }.is_ok();
        let paused = PAUSED.load(Relaxed);
        let scale = unsafe { GetDpiForSystem() }.max(96) as f32 / 96.0;
        let glass = able && GLASS.load(Relaxed);
        let mut shaking = at && !paused && shaker.push(t, p.x, p.y, scale);
        let moved = at && (p.x, p.y) != last_at;
        still = if moved { 0 } else { still + 1 };
        if moved {
            (moved_at, last_at) = (t, (p.x, p.y));
        }
        if glass {
            match turns.step(t, shaking, shaker.fast(t, scale), open) {
                Turn::Open => {}
                Turn::Shut => {
                    shaking = false;
                    grow.end();
                }
                Turn::Nothing => shaking = false,
                Turn::Over => shaker.forget(),
            }
            if (shaking || open) && pressed() {
                shaking = false;
                turns.shut = true;
                shaker.forget();
                grow.end();
            }
        }
        let keep = glass && t.saturating_sub(moved_at) < REST;
        let k = if paused {
            grow = Grow::default();
            0.0
        } else {
            grow.step(t, shaking, keep, dt)
        };
        let most = MOST.load(Relaxed) as f32 / 100.0;
        if glass && k > 0.0 && at {
            if lens.is_none() {
                lens = MAKER.get().and_then(|m| m());
            }
            open = lens.as_mut().is_some_and(|l| l.show(p.x, p.y, k, most));
            // Without a glass the pointer grows, which always works.
            able = open;
        } else if open {
            open = false;
        }
        if let Some(l) = &mut lens {
            if !open {
                l.hide();
            }
            l.pump();
        }
        // The pointer keeps its size in the glass.
        let k = if open { 0.0 } else { k };
        let base = base();
        // In steps of an eighth of the base, so that each size is made once.
        let step = (base as f32 / 8.0).max(2.0);
        let size = (((base as f32 * (1.0 + (most - 1.0) * k)) / step).round() * step).min(256.0) as i32;
        // As it is counts as 0: without that all pointers would be loaded again on every turn.
        let size = if size <= base { 0 } else { size };
        if size != shown {
            if size == 0 {
                restore();
                shown = 0;
            } else {
                if shown == 0 {
                    let _ = std::fs::write(mark(), b"");
                }
                // Made afresh each time: Windows keeps the one it is given and destroys it later, and a copy of an
                // animated pointer would stand still.
                for (kind, (id, ..)) in KINDS.iter().enumerate() {
                    if let Some(h) = load(kind, size) {
                        unsafe {
                            let _ = SetSystemCursor(h, *id);
                        }
                    }
                }
                shown = size;
            }
        }
        // Quick while the pointer moves or grows, slow while it stands still.
        let idle = shown == 0 && !open && still > 30;
        if !open {
            std::thread::sleep(std::time::Duration::from_millis(if idle { 50 } else { 10 }));
        }
    }
    if shown != 0 {
        restore();
    }
    RUNNING.store(false, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points every 15 ms along `f`.
    fn feed(s: &mut Shaker, from: u64, ms: u64, f: impl Fn(f32) -> (f32, f32)) -> Vec<bool> {
        (0..ms / 15)
            .map(|i| {
                let t = from + i * 15;
                let (x, y) = f(t as f32 / 1000.0);
                s.push(t, x as i32, y as i32, 1.0)
            })
            .collect()
    }

    #[test]
    fn a_shake_is_found_soon() {
        let mut s = Shaker::default();
        // 200 px either way, five times a second.
        let v = feed(&mut s, 0, 1200, |t| (800.0 + 200.0 * (t * 5.0 * std::f32::consts::TAU).sin(), 400.0));
        let first = v.iter().position(|b| *b).expect("found");
        assert!(first * 15 < 700, "after {} ms", first * 15);
        // Up and down works too.
        let mut s = Shaker::default();
        assert!(feed(&mut s, 0, 1200, |t| (500.0, 500.0 + 180.0 * (t * 5.0 * std::f32::consts::TAU).sin())).iter().any(|b| *b));
    }
    #[test]
    fn moving_somewhere_is_no_shake() {
        // Across the screen in a third of a second, and back in another: fast, but two strokes.
        let mut s = Shaker::default();
        let v = feed(&mut s, 0, 700, |t| (if t < 0.33 { t * 6000.0 } else { 2000.0 - (t - 0.33) * 6000.0 }, 300.0));
        assert!(v.iter().all(|b| !b));
        // Small trembling while aiming at a button.
        let mut s = Shaker::default();
        assert!(feed(&mut s, 0, 1500, |t| (600.0 + 12.0 * (t * 7.0 * std::f32::consts::TAU).sin(), 300.0)).iter().all(|b| !b));
        // A slow wave back and forth, reading along a line.
        let mut s = Shaker::default();
        assert!(feed(&mut s, 0, 3000, |t| (600.0 + 250.0 * (t * 0.7 * std::f32::consts::TAU).sin(), 300.0)).iter().all(|b| !b));
        // Circles drawn while dragging: the pointer goes round, not back and forth along a line... and ends far away.
        let mut s = Shaker::default();
        assert!(feed(&mut s, 0, 1200, |t| (t * 1500.0, 300.0 + 30.0 * (t * 4.0 * std::f32::consts::TAU).sin())).iter().all(|b| !b));
    }
    #[test]
    fn it_grows_while_shaken_and_settles_after() {
        let mut g = Grow::default();
        let mut t = 0;
        let mut k = 0.0;
        for _ in 0..20 {
            t += 10;
            k = g.step(t, true, false, 0.01);
        }
        assert!(k > 0.99, "full size in 200 ms: {k}");
        // Held a moment once the shaking stops, then back.
        t += 100;
        assert!(g.step(t, false, false, 0.1) > 0.9);
        for _ in 0..60 {
            t += 10;
            k = g.step(t, false, false, 0.01);
        }
        assert_eq!(k, 0.0);
        assert_eq!(g.shook, None);
    }
    #[test]
    fn the_glass_stays_until_the_mouse_rests_or_a_click() {
        let mut g = Grow::default();
        // Only a shake opens it, however long the mouse moves.
        assert_eq!(g.step(10, false, true, 0.1), 0.0);
        g.step(20, true, true, 0.1);
        g.step(30, true, true, 0.1);
        let mut t = 30;
        for _ in 0..500 {
            t += 10;
            assert_eq!(g.step(t, false, true, 0.01), 1.0);
        }
        g.end();
        for _ in 0..60 {
            t += 10;
            g.step(t, false, true, 0.01);
        }
        assert_eq!(g.level, 0.0);
    }
    #[test]
    fn another_shake_shuts_the_glass() {
        // Looked at often, and on a busy computer seldom.
        for (every, ahead) in [10, 16, 33, 50].into_iter().flat_map(|e| [(e, 0), (e, 7), (e, 23), (e, 41)]) {
            let (mut s, mut turns, mut open) = (Shaker::default(), Turns::default(), false);
            let mut said = vec![];
            let shakes = [(300, 1700), (2100, 3000), (3600, 4500)];
            let mut busy = 0;
            for t in (ahead..5500).step_by(every) {
                if t < busy {
                    continue;
                }
                let on = shakes.iter().any(|w| (w.0..w.1).contains(&t));
                // Between the shakes the glass is moved about slowly.
                let x = if on { 800.0 + 200.0 * (t as f32 / 1000.0 * 5.0 * std::f32::consts::TAU).sin() } else { 800.0 + (t / 40 % 20) as f32 };
                let shaking = s.push(t, x as i32, 400, 1.0);
                match turns.step(t, shaking, s.fast(t, 1.0), open) {
                    Turn::Open => {
                        // Making the glass takes this long.
                        if !open {
                            busy = t + 260;
                        }
                        open = true;
                    }
                    Turn::Shut => open = false,
                    Turn::Over => s.forget(),
                    Turn::Nothing => {}
                }
                if said.last().map_or(open, |l: &(u64, bool)| l.1 != open) {
                    said.push((t, open));
                }
            }
            // However long one goes on, it does one thing.
            assert_eq!(said.iter().map(|s| s.1).collect::<Vec<_>>(), [true, false, true], "every {every} from {ahead}: {said:?}");
            for (s, w) in said.iter().zip(shakes) {
                assert!((w.0..w.1).contains(&s.0), "{said:?}");
            }
        }
    }
    #[test]
    fn scheme_paths_are_expanded() {
        let root = std::env::var("SystemRoot").unwrap();
        assert_eq!(expand(r"%SystemRoot%\Cursors\aero_arrow.cur"), format!(r"{root}\Cursors\aero_arrow.cur"));
        assert_eq!(expand("plain"), "plain");
        assert_eq!(expand("50%"), "50%");
    }
}
