//! The drawing side of the shell. Containers live in the system compositor, which animates
//! them on its own; what is inside them is painted with Direct2D only when it changes.
pub mod canvas;
pub mod effect;
pub mod gfx;
pub mod glass;
pub mod liquid;
pub mod loupe;
pub mod painter;
pub mod parts;
pub mod play;
pub mod reel;
pub mod screen;
pub mod thumbs;

pub use canvas::Canvas;
pub use gfx::{Gfx, Layer};
pub use glass::{Backdrop, Cast, Glass, GlassStyle, ShadowLook, Shape};
pub use liquid::Liquid;
pub use loupe::Loupe;
pub use painter::{Align, Bitmap, Painter, TextStyle};
pub use screen::Screen;
pub use thumbs::Thumbs;
