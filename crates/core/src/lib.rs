//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod lyrics;
pub mod marks;
pub mod quickadd;
pub mod reading;
pub mod release;
pub mod removal;
pub mod search;
pub mod shortcut;
pub mod sign;
pub mod sketch;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Glide Island";
/// The program this one was made from. Its name is still on the data folder of those who had it before the change.
pub const ORIGIN: &str = "Smooth";
