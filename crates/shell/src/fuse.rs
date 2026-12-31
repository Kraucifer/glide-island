//! A fuse for the glass that looks at the screen: the one thing here that keeps the graphics card busy all the time.
//! While it is on, a small file says so, and a proper end takes the file away. A file still there at the next start
//! means the computer froze, lost its power or the program was cut off, and then the glass stays off until the user
//! turns it on again. That way a card that cannot bear it does not freeze the computer at every sign-in.
use crate::app::file;
use std::path::{Path, PathBuf};

fn place() -> PathBuf {
    file("glass.on")
}
fn put(at: &Path) {
    // Written through to the disk at once: after a freeze nothing else would be.
    if let Ok(mut f) = std::fs::File::create(at) {
        let _ = std::io::Write::write_all(&mut f, b"The glass is looking at the screen. This file goes when it stops.\n");
        let _ = f.sync_all();
    }
}
/// Whether it was there; it is gone afterwards.
fn take(at: &Path) -> bool {
    std::fs::remove_file(at).is_ok()
}

/// The glass has begun to look at the screen.
pub fn arm() {
    put(&place());
}
/// It has stopped, or the program or Windows ends as it should.
pub fn disarm() {
    take(&place());
}
/// At the start: the last time ended badly while the glass was on.
pub fn blown() -> bool {
    take(&place())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_bad_end_leaves_a_trace_and_only_once() {
        let at = std::env::temp_dir().join(format!("glide-fuse-{}", std::process::id()));
        assert!(!take(&at), "nothing was on");
        put(&at);
        put(&at);
        assert!(take(&at), "cut off while it was on");
        assert!(!take(&at), "told once, not at every start");
        put(&at);
        take(&at);
        assert!(!take(&at), "a proper end");
    }
}
