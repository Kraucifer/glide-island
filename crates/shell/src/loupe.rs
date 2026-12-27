//! The magnifying glass that opens when the mouse is shaken: `platform` finds the shake, `compose` draws the glass.
use smooth_compose::Loupe;
use smooth_platform::shake::Glass;
use std::time::{Duration, Instant};

struct Lens(Loupe);

impl Glass for Lens {
    fn show(&mut self, x: i32, y: i32, k: f32, zoom: f32) -> bool {
        self.0.show(x, y, k, zoom).inspect_err(|e| eprintln!("the magnifier: {e}")).is_ok()
    }
    fn hide(&mut self) {
        self.0.hide();
    }
    fn pump(&mut self) {
        self.0.pump();
    }
}

pub fn make() -> Option<Box<dyn Glass>> {
    let l = Loupe::new().inspect_err(|e| eprintln!("the magnifier: {e}")).ok()?;
    Some(Box::new(Lens(l)))
}

/// For checking by hand: opens the glass at the pointer for a moment, says how quick it was, and keeps a picture of
/// it in `out`: `smooth --check-loupe out.png 3`.
pub fn check(out: &str, zoom: f32) -> windows::core::Result<()> {
    use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let t = Instant::now();
    let mut l = Loupe::new()?;
    println!("made in {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
    let t = Instant::now();
    let (mut first, mut turns) = (None, 0);
    let mut p = POINT::default();
    while t.elapsed() < Duration::from_millis(1500) {
        unsafe { GetCursorPos(&mut p)? };
        l.show(p.x, p.y, 1.0, zoom)?;
        l.pump();
        turns += 1;
        if first.is_none() && l.frames() > 0 {
            first = Some(t.elapsed());
        }
    }
    println!("first picture after {:?}, {} pictures, {turns} moves in 1.5 s", first, l.frames());
    // The glass is left out of pictures of the screen while it takes its own.
    l.freeze();
    for _ in 0..12 {
        l.show(p.x, p.y, 1.0, zoom)?;
        l.pump();
    }
    let (w, h, bgra) = smooth_compose::screen::snapshot((p.x, p.y, 0, 0))?;
    let bgra = bgra.chunks(4).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    smooth_platform::image::save_png(std::path::Path::new(out), &smooth_platform::image::Pixels { w, h, bgra })
}
