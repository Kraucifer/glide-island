//! What is on a screen, for glass that bends what is really behind it. The system captures the screen as it changes,
//! and each picture is copied on the graphics card into a surface the compositor shows; none of it passes through the
//! processor. Our own windows are left out of the capture, or the glass would show itself over and over; they are
//! then also left out of screenshots and streams.
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Win32::Foundation::{HMODULE, HWND, POINT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::WinRT::Composition::{ICompositionDrawingSurfaceInterop, ICompositorInterop};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};
use windows::UI::Composition::{CompositionDrawingSurface, CompositionGraphicsDevice, Compositor};

/// A device on the graphics card, only for copying pictures of the screen.
struct Card {
    d3d: ID3D11Device,
    context: ID3D11DeviceContext,
    device: IDirect3DDevice,
    surfaces: CompositionGraphicsDevice,
    /// Tells when the card is through with a copy, and since when it has been asked to be.
    done: ID3D11Query,
    asked: Cell<Option<Instant>>,
    /// How many looks in a row found it stuck.
    stuck: Cell<u32>,
}

/// Why the glass should stop looking at the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The driver was reset or taken away.
    Lost,
    /// The card has not finished one small copy for seconds.
    Slow,
}

/// A copy takes the card well under a millisecond. When it is this far behind, pictures are left out, so that no more
/// work piles up on it.
const BEHIND: Duration = Duration::from_millis(50);
/// This far behind, it is stuck.
const STUCK: Duration = Duration::from_secs(1);
/// At most some eighty pictures a second, whatever the screen can do; one of 60 or 75 Hz loses none. In units of 100 ns.
const PACE: TimeSpan = TimeSpan { Duration: 120_000 };

/// Whether everything given to the card before the question is done. "Not yet" is no error, so the answer itself counts.
fn through(context: &ID3D11DeviceContext, done: &ID3D11Query) -> bool {
    let mut yes = BOOL(0);
    let got = unsafe { context.GetData(done, Some(&mut yes as *mut BOOL as _), size_of::<BOOL>() as u32, 0) };
    got.is_ok() && yes.as_bool()
}

/// Stuck once may be the computer waking up; stuck twice in a row is trouble. Answers with the new count.
fn count(behind: Option<Duration>, before: u32) -> (u32, bool) {
    let now = if behind.is_some_and(|b| b > STUCK) { before + 1 } else { 0 };
    (now, now >= 2)
}

impl Card {
    fn new(compositor: &Compositor) -> Result<Card> {
        unsafe {
            let (mut d3d, mut context) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, Some(&mut context))?;
            let (d3d, context): (ID3D11Device, ID3D11DeviceContext) = (d3d.ok_or_else(Error::empty)?, context.ok_or_else(Error::empty)?);
            let device = CreateDirect3D11DeviceFromDXGIDevice(&d3d.cast::<IDXGIDevice>()?)?.cast()?;
            let surfaces = compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d3d)?;
            let mut done = None;
            d3d.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut done))?;
            let done = done.ok_or_else(Error::empty)?;
            Ok(Card { d3d, context, device, surfaces, done, asked: Cell::new(None), stuck: Cell::new(0) })
        }
    }
    /// How long the card has been busy with the last copy asked about; `None` when it is through.
    fn behind(&self) -> Option<Duration> {
        let since = self.asked.get()?;
        if through(&self.context, &self.done) {
            self.asked.set(None);
            return None;
        }
        Some(since.elapsed())
    }
    fn trouble(&self) -> Option<Trouble> {
        if unsafe { self.d3d.GetDeviceRemovedReason() }.is_err() {
            return Some(Trouble::Lost);
        }
        let (stuck, bad) = count(self.behind(), self.stuck.get());
        self.stuck.set(stuck);
        bad.then_some(Trouble::Slow)
    }
}

/// What the capture needs on each new picture. Pictures arrive on the thread that started the capture, through its
/// dispatcher queue, so nothing here is ever touched by another thread.
struct Copier {
    card: Rc<Card>,
    surface: CompositionDrawingSurface,
    frames: Rc<Cell<u64>>,
}
unsafe impl Send for Copier {}

impl Copier {
    fn copy(&self, pool: &Direct3D11CaptureFramePool) -> Result<()> {
        let frame = pool.TryGetNextFrame()?;
        let behind = self.card.behind();
        if behind.is_some_and(|b| b > BEHIND) {
            return frame.Close();
        }
        let size = frame.ContentSize()?;
        let have = self.surface.SizeInt32()?;
        let texture: ID3D11Texture2D = unsafe { frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        let interop: ICompositionDrawingSurfaceInterop = self.surface.cast()?;
        let mut at = POINT::default();
        unsafe {
            let target: ID3D11Texture2D = interop.BeginDraw(None, &mut at)?;
            let part = D3D11_BOX { left: 0, top: 0, front: 0, right: size.Width.min(have.Width).max(0) as u32, bottom: size.Height.min(have.Height).max(0) as u32, back: 1 };
            self.card.context.CopySubresourceRegion(&target, 0, at.x as u32, at.y as u32, 0, &texture, 0, Some(&part));
            interop.EndDraw()?;
            if behind.is_none() {
                self.card.context.End(&self.card.done);
                self.card.asked.set(Some(Instant::now()));
            }
        }
        self.frames.set(self.frames.get() + 1);
        frame.Close()
    }
}

pub struct Screen {
    /// The size of the monitor, in its pixels.
    pub surface: CompositionDrawingSurface,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    token: i64,
    hidden: Vec<isize>,
    frames: Rc<Cell<u64>>,
    card: Rc<Card>,
}

impl Screen {
    /// Capture the monitor that holds the middle of `area` (`x`, `y`, `w`, `h` in pixels), leaving out `ours`.
    pub fn new(compositor: &Compositor, area: (i32, i32, i32, i32), ours: &[isize]) -> Result<Screen> {
        // Left out first: one picture of the glass in the glass is one too many.
        for (n, &h) in ours.iter().enumerate() {
            if let Err(e) = unsafe { SetWindowDisplayAffinity(HWND(h as _), WDA_EXCLUDEFROMCAPTURE) } {
                // Those already left out are let back in: without a Screen nobody would.
                show(&ours[..n]);
                return Err(e);
            }
        }
        let hidden = ours.to_vec();
        let made = (|| -> Result<Screen> {
            let card = Rc::new(Card::new(compositor)?);
            let monitor = unsafe { MonitorFromPoint(POINT { x: area.0 + area.2 / 2, y: area.1 + area.3 / 2 }, MONITOR_DEFAULTTONEAREST) };
            let item: GraphicsCaptureItem = unsafe { factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(monitor)? };
            let size = item.Size()?;
            let surface = card.surfaces.CreateDrawingSurface2(size, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
            let pool = Direct3D11CaptureFramePool::Create(&card.device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            // A coloured frame around the whole screen would be worse than no glass at all.
            session.SetIsBorderRequired(false)?;
            let _ = session.SetIsCursorCaptureEnabled(false);
            // Not every Windows 11 can be asked for this.
            let _ = session.SetMinUpdateInterval(PACE);
            let frames = Rc::new(Cell::new(0));
            let copier = Copier { card: card.clone(), surface: surface.clone(), frames: frames.clone() };
            let token = pool.FrameArrived(&TypedEventHandler::new(move |pool: Ref<Direct3D11CaptureFramePool>, _| {
                if let Some(pool) = pool.as_ref() {
                    // A picture that cannot be copied is skipped; the next one may do.
                    let _ = copier.copy(pool);
                }
                Ok(())
            }))?;
            session.StartCapture()?;
            Ok(Screen { surface, pool, session, token, hidden: vec![], frames, card })
        })();
        match made {
            Ok(mut s) => {
                s.hidden = hidden;
                Ok(s)
            }
            Err(e) => {
                show(&hidden);
                Err(e)
            }
        }
    }
}

impl Screen {
    /// How many pictures of the screen have come so far.
    pub fn frames(&self) -> u64 {
        self.frames.get()
    }
    /// To be asked every other second or so.
    pub fn trouble(&self) -> Option<Trouble> {
        self.card.trouble()
    }
}

/// Back in screenshots and streams.
fn show(windows: &[isize]) {
    for &h in windows {
        let _ = unsafe { SetWindowDisplayAffinity(HWND(h as _), WDA_NONE) };
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.pool.RemoveFrameArrived(self.token);
        let _ = self.session.Close();
        let _ = self.pool.Close();
        show(&self.hidden);
    }
}

/// One picture of the monitor that holds the middle of `area`, as `w`, `h` and BGRA pixels: for looking at the glass
/// from here.
pub fn snapshot(area: (i32, i32, i32, i32)) -> Result<(u32, u32, Vec<u8>)> {
    let monitor = unsafe { MonitorFromPoint(POINT { x: area.0 + area.2 / 2, y: area.1 + area.3 / 2 }, MONITOR_DEFAULTTONEAREST) };
    grab(unsafe { factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(monitor)? })
}
/// One picture of a window, also while it is out of sight.
pub fn snapshot_window(window: isize) -> Result<(u32, u32, Vec<u8>)> {
    grab(unsafe { factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(HWND(window as _))? })
}
fn grab(item: GraphicsCaptureItem) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let (mut d3d, mut context) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, Some(&mut context))?;
        let (d3d, context): (ID3D11Device, ID3D11DeviceContext) = (d3d.ok_or_else(Error::empty)?, context.ok_or_else(Error::empty)?);
        let device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&d3d.cast::<IDXGIDevice>()?)?.cast()?;
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size)?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsBorderRequired(false);
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture()?;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let frame = loop {
            if let Ok(f) = pool.TryGetNextFrame() {
                break f;
            }
            if std::time::Instant::now() > until {
                return Err(Error::empty());
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        };
        let texture: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut desc);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        desc.MiscFlags = 0;
        let mut staging = None;
        d3d.CreateTexture2D(&desc, None, Some(&mut staging))?;
        let staging = staging.ok_or_else(Error::empty)?;
        context.CopyResource(&staging, &texture);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let (w, h) = (desc.Width, desc.Height);
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize {
            out.extend_from_slice(std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4));
        }
        context.Unmap(&staging, 0);
        let _ = frame.Close();
        let _ = session.Close();
        let _ = pool.Close();
        Ok((w, h, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
    #[test]
    fn a_card_is_given_up_only_when_it_stays_stuck() {
        let (ms, s) = (Duration::from_millis, Duration::from_secs);
        assert_eq!(count(None, 1), (0, false), "through with it");
        assert_eq!(count(Some(ms(300)), 1), (0, false), "busy with a game");
        assert_eq!(count(Some(s(3600)), 0), (1, false), "just woken from sleep");
        assert_eq!(count(Some(s(3)), 1), (2, true));
    }
    /// On the processor, so that no graphics card is needed.
    #[test]
    fn a_device_says_when_it_is_through() {
        let (mut d3d, mut context, mut done) = (None, None, None);
        unsafe {
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, Some(&mut context)).unwrap();
            d3d.unwrap().CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut done)).unwrap();
        }
        let (context, done): (ID3D11DeviceContext, ID3D11Query) = (context.unwrap(), done.unwrap());
        unsafe { context.End(&done) };
        let since = Instant::now();
        while !through(&context, &done) {
            assert!(since.elapsed() < Duration::from_secs(10), "it never answers");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
