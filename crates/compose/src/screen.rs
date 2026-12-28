//! What is on a screen, for glass that bends what is really behind it. The system captures the screen as it changes,
//! and each picture is copied on the graphics card into a surface the compositor shows; none of it passes through the
//! processor. Our own windows are left out of the capture, or the glass would show itself over and over; they are
//! then also left out of screenshots and streams.
use std::cell::Cell;
use std::rc::Rc;
use windows::core::*;
use windows::Foundation::TypedEventHandler;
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
    _d3d: ID3D11Device,
    context: ID3D11DeviceContext,
    device: IDirect3DDevice,
    surfaces: CompositionGraphicsDevice,
}

impl Card {
    fn new(compositor: &Compositor) -> Result<Card> {
        unsafe {
            let (mut d3d, mut context) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, Some(&mut context))?;
            let (d3d, context): (ID3D11Device, ID3D11DeviceContext) = (d3d.ok_or_else(Error::empty)?, context.ok_or_else(Error::empty)?);
            let device = CreateDirect3D11DeviceFromDXGIDevice(&d3d.cast::<IDXGIDevice>()?)?.cast()?;
            let surfaces = compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d3d)?;
            Ok(Card { _d3d: d3d, context, device, surfaces })
        }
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
            let frames = Rc::new(Cell::new(0));
            let copier = Copier { card, surface: surface.clone(), frames: frames.clone() };
            let token = pool.FrameArrived(&TypedEventHandler::new(move |pool: Ref<Direct3D11CaptureFramePool>, _| {
                if let Some(pool) = pool.as_ref() {
                    // A picture that cannot be copied is skipped; the next one may do.
                    let _ = copier.copy(pool);
                }
                Ok(())
            }))?;
            session.StartCapture()?;
            Ok(Screen { surface, pool, session, token, hidden: vec![], frames })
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
