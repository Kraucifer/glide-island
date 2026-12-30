//! A round magnifying glass that goes with the pointer: what is under it, drawn larger. The compositor enlarges the
//! picture of the screen that `Screen` keeps, so moving the glass costs nothing but two numbers. Clicks go through it.
use crate::screen::Screen;
use std::time::Instant;
use windows::core::*;
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The windows of the program stay below those of this class.
pub const CLASS: PCWSTR = w!("SmoothLoupe");
/// How often the glass goes back over whatever has come to the front meanwhile, in milliseconds.
const OVER: u128 = 100;

/// How wide the glass is on a screen `h` pixels high.
pub fn side(h: i32) -> f32 {
    (h as f32 * 0.32).clamp(240.0, 760.0).round()
}
/// Where the enlarged picture of the screen starts inside a glass `side` wide, so that the pixel `at` of the screen is
/// in the middle: the pointer points at what it would point at without the glass.
pub fn offset(side: f32, at: f32, zoom: f32) -> f32 {
    side * 0.5 - (at + 0.5) * zoom
}

/// The glass on one screen.
struct Open {
    window: HWND,
    /// Keeps the visuals on the window.
    _target: DesktopWindowTarget,
    screen: Option<Screen>,
    monitor: isize,
    area: RECT,
    lens: ContainerVisual,
    picture: SpriteVisual,
    side: f32,
    /// When the first picture of the screen came. Before that there is nothing to show.
    since: Option<Instant>,
    /// When it was last put over everything.
    over: Instant,
}
impl Drop for Open {
    fn drop(&mut self) {
        self.screen = None;
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

/// Belongs to the thread that made it, which has to call `pump` now and then.
pub struct Loupe {
    open: Option<Open>,
    compositor: Compositor,
    _queue: DispatcherQueueController,
}

impl Loupe {
    /// The calling thread must not have a dispatcher queue yet.
    pub fn new() -> Result<Loupe> {
        unsafe {
            let queue =
                CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
            let hi = GetModuleHandleW(None)?;
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, ..Default::default() };
            // A second time it is there already.
            RegisterClassW(&wc);
            Ok(Loupe { open: None, compositor: Compositor::new()?, _queue: queue })
        }
    }

    /// Show what is at `x`, `y` of the desktop `zoom` times larger. `k` is how far the glass is open, 0 to 1.
    pub fn show(&mut self, x: i32, y: i32, k: f32, zoom: f32) -> Result<()> {
        let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
        if self.open.as_ref().is_none_or(|o| o.monitor != monitor.0 as isize) {
            // Gone from the screen it was on, before it opens on the next.
            self.open = None;
            self.open = Some(self.make(monitor)?);
        }
        let Some(o) = self.open.as_mut() else { return Ok(()) };
        if o.since.is_none() && o.screen.as_ref().is_some_and(|s| s.frames() > 0) {
            o.since = Some(Instant::now());
        }
        if o.over.elapsed().as_millis() >= OVER {
            o.over = Instant::now();
            unsafe {
                let _ = SetWindowPos(o.window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING);
            }
        }
        // The first picture may come later than the shake: then it opens from there, instead of jumping out whole.
        let ready = o.since.map_or(0.0, |s| s.elapsed().as_secs_f32() / 0.16);
        let k = k.min(ready).clamp(0.0, 1.0);
        let zoom = 1.0 + (zoom - 1.0) * k;
        let (px, py) = ((x - o.area.left) as f32, (y - o.area.top) as f32);
        o.picture.SetScale(Vector3 { X: zoom, Y: zoom, Z: 1.0 })?;
        o.picture.SetOffset(Vector3 { X: offset(o.side, px, zoom), Y: offset(o.side, py, zoom), Z: 0.0 })?;
        let grown = 0.4 + 0.6 * k;
        o.lens.SetScale(Vector3 { X: grown, Y: grown, Z: 1.0 })?;
        o.lens.SetOffset(Vector3 { X: px + 0.5 - o.side * 0.5, Y: py + 0.5 - o.side * 0.5, Z: 0.0 })?;
        o.lens.SetOpacity((k * 3.0).min(1.0))
    }
    pub fn hide(&mut self) {
        self.open = None;
    }
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
    /// Let the pictures of the screen come in, and what was set go out. While the glass is open this also waits for
    /// the screen to be drawn, so that it moves with every picture and no more often.
    pub fn pump(&self) {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if self.open.is_some() && DwmFlush().is_err() {
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
        }
    }
    /// Stop taking pictures and keep the last one: then the glass itself can be photographed.
    pub fn freeze(&mut self) {
        if let Some(o) = &mut self.open {
            o.screen = None;
        }
    }
    /// How many pictures of the screen have come.
    pub fn frames(&self) -> u64 {
        self.open.as_ref().and_then(|o| o.screen.as_ref()).map_or(0, |s| s.frames())
    }

    fn make(&self, monitor: HMONITOR) -> Result<Open> {
        let c = &self.compositor;
        unsafe {
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let area = info.rcMonitor;
            let (w, h) = (area.right - area.left, area.bottom - area.top);
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED;
            let window = CreateWindowExW(ex, CLASS, w!(""), WS_POPUP, area.left, area.top, w, h, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            let made = (|| -> Result<Open> {
                SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA)?;
                let target = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(window, true)?;
                let side = side(h);
                let screen = Screen::new(c, (area.left, area.top, w, h), &[window.0 as isize])?;
                let (lens, picture) = dress(c, side)?;
                let size = screen.surface.SizeInt32()?;
                picture.SetSize(Vector2 { X: size.Width as f32, Y: size.Height as f32 })?;
                picture.SetBrush(&c.CreateSurfaceBrushWithSurface(&screen.surface)?)?;
                let root = c.CreateContainerVisual()?;
                root.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
                root.Children()?.InsertAtTop(&lens)?;
                target.SetRoot(&root)?;
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
                Ok(Open { window, _target: target, screen: Some(screen), monitor: monitor.0 as isize, area, lens, picture, side, since: None, over: Instant::now() })
            })();
            if made.is_err() {
                let _ = DestroyWindow(window);
            }
            made
        }
    }
}

fn grey(a: u8, v: u8) -> Color {
    Color { A: a, R: v, G: v, B: v }
}

/// The glass without a picture: its shadow, a dark ground for what lies past the edge of the screen, and its rim.
fn dress(c: &Compositor, side: f32) -> Result<(ContainerVisual, SpriteVisual)> {
    let whole = Vector2 { X: side, Y: side };
    let half = Vector2 { X: side * 0.5, Y: side * 0.5 };
    let lens = c.CreateContainerVisual()?;
    lens.SetSize(whole)?;
    lens.SetCenterPoint(Vector3 { X: half.X, Y: half.Y, Z: 0.0 })?;
    lens.SetOpacity(0.0)?;
    let kids = lens.Children()?;

    const SPREAD: f32 = 1.24;
    let shadow = c.CreateSpriteVisual()?;
    shadow.SetSize(Vector2 { X: side * SPREAD, Y: side * SPREAD })?;
    // A little lower than the glass, as if the light came from above.
    shadow.SetOffset(Vector3 { X: side * (1.0 - SPREAD) * 0.5, Y: side * (1.0 - SPREAD) * 0.5 + side * 0.02, Z: 0.0 })?;
    let soft = c.CreateRadialGradientBrush()?;
    for (at, a) in [(0.0, 110), (0.96 / SPREAD, 110), (1.06 / SPREAD, 44), (1.0, 0)] {
        soft.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, grey(a, 0))?)?;
    }
    shadow.SetBrush(&soft)?;
    kids.InsertAtTop(&shadow)?;

    let disc = c.CreateContainerVisual()?;
    disc.SetSize(whole)?;
    let round = c.CreateEllipseGeometry()?;
    round.SetCenter(half)?;
    round.SetRadius(half)?;
    disc.SetClip(&c.CreateGeometricClipWithGeometry(&round)?)?;
    let ground = c.CreateSpriteVisual()?;
    ground.SetSize(whole)?;
    ground.SetBrush(&c.CreateColorBrushWithColor(grey(255, 24))?)?;
    disc.Children()?.InsertAtTop(&ground)?;
    let picture = c.CreateSpriteVisual()?;
    disc.Children()?.InsertAtTop(&picture)?;
    kids.InsertAtTop(&disc)?;

    // Dark outside and light inside: seen on a page of any colour.
    let rim = c.CreateShapeVisual()?;
    rim.SetSize(whole)?;
    let line = (side / 160.0).clamp(1.5, 4.0);
    for (inset, width, color) in [(line * 0.25, line * 0.5, grey(120, 0)), (line, line, grey(225, 255))] {
        let g = c.CreateEllipseGeometry()?;
        g.SetCenter(half)?;
        g.SetRadius(Vector2 { X: half.X - inset, Y: half.Y - inset })?;
        let s = c.CreateSpriteShapeWithGeometry(&g)?;
        s.SetStrokeBrush(&c.CreateColorBrushWithColor(color)?)?;
        s.SetStrokeThickness(width)?;
        rim.Shapes()?.Append(&s)?;
    }
    kids.InsertAtTop(&rim)?;
    Ok((lens, picture))
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_points_at_the_same_thing() {
        for (at, zoom) in [(0.0, 3.0), (700.0, 1.5), (2559.0, 5.0)] {
            let from = offset(460.0, at, zoom);
            // The middle of that pixel of the screen, enlarged, is the middle of the glass.
            assert!((from + (at + 0.5) * zoom - 230.0).abs() < 0.01);
        }
    }
    #[test]
    fn the_glass_fits_the_screen() {
        assert_eq!(side(1440), 461.0);
        assert_eq!((side(600), side(4320)), (240.0, 760.0));
    }
}
