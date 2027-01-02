//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
pub mod agents;
pub mod apps;
pub mod audio;
pub mod banners;
pub mod brands;
pub mod charge;
pub mod clean;
pub mod clipboard;
pub mod dongles;
pub mod elgato;
pub mod files;
pub mod heart;
pub mod hid;
pub mod image;
pub mod jumps;
pub mod keyboard;
pub mod keys;
pub mod launchers;
pub mod media;
pub mod net;
pub mod notify;
pub mod ocr;
pub mod power;
pub mod privacy;
pub mod shake;
pub mod sqlite;
pub mod stats;
pub mod taskbar;
pub mod tray;
pub mod util;
pub mod wallpaper;
pub mod web;
pub mod wins;
pub mod worn;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
