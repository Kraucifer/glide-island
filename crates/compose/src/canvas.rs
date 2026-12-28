//! A window that is painted whole, as often as it changes: for the screenshot tool, where a frame is dragged over a
//! picture as large as the screen. It paints on the graphics card, so it belongs in a program that soon ends.
use crate::gfx::Gfx;
use crate::painter::Painter;
use std::cell::Cell;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::Matrix3x2;

pub struct Canvas {
    gfx: Rc<Gfx>,
    dc: ID2D1DeviceContext,
    swap: IDXGISwapChain1,
    size: Cell<(u32, u32)>,
}

impl Canvas {
    /// For a window `w`×`h` pixels large.
    pub fn new(gfx: &Rc<Gfx>, window: isize, w: u32, h: u32) -> Result<Canvas> {
        unsafe {
            let dc = gfx.context()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                ..Default::default()
            };
            let d3d = gfx.d3d();
            let factory: IDXGIFactory2 = d3d.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let swap = factory.CreateSwapChainForHwnd(&d3d, HWND(window as _), &desc, None, None)?;
            let _ = factory.MakeWindowAssociation(HWND(window as _), DXGI_MWA_NO_ALT_ENTER);
            Ok(Canvas { gfx: gfx.clone(), dc, swap, size: Cell::new((w, h)) })
        }
    }
    /// The window has another size now.
    pub fn resize(&self, w: u32, h: u32) -> Result<()> {
        if (w, h) == self.size.get() || w == 0 || h == 0 {
            return Ok(());
        }
        unsafe {
            // What was painted last may still hold on to the old one.
            self.dc.SetTarget(None);
            self.swap.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
        }
        self.size.set((w, h));
        Ok(())
    }
    /// Paint everything anew and show it. Waits for the screen, so it never runs faster than that.
    pub fn paint(&self, scale: f32, draw: impl FnOnce(&mut Painter)) -> Result<()> {
        unsafe {
            let back: IDXGISurface = self.swap.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target = self.dc.CreateBitmapFromDxgiSurface(&back, Some(&props))?;
            self.dc.SetTarget(&target);
            self.dc.BeginDraw();
            let base = Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: 0.0, M32: 0.0 };
            draw(&mut Painter::new(&self.dc, &self.gfx, base, scale, (self.size.get().0 as f32 / scale, self.size.get().1 as f32 / scale)));
            let ended = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            ended?;
            self.swap.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
}
