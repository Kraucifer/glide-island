//! A line in the menu that Windows shows for a program file: pin it to the bar. Windows starts this program with the
//! path, and that leaves it in a file for the running copy, or for the next one. Start needs no line of its own:
//! what Windows pins there, Smooth's Start follows.
use smooth_core::i18n::tr;
use smooth_core::tasks::Shortcut;
use smooth_core::APP;
use smooth_platform::{apps, util};
use std::io::Write;
use std::path::PathBuf;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

/// Shortcuts to programs show what is here as well.
const KEY: &str = r"Software\Classes\exefile\shell\GlideIsland.Pin";
pub const FLAG: &str = "--pin";

fn command() -> String {
    format!("\"{}\" {FLAG} \"%1\"", std::env::current_exe().unwrap_or_default().display())
}
/// Have the line in the menu, or not.
pub fn set(on: bool) -> windows::core::Result<()> {
    if !on {
        util::reg_delete_tree(HKEY_CURRENT_USER, KEY);
        return Ok(());
    }
    let (run, inner) = (command(), format!("{KEY}\\command"));
    let icon = format!("\"{}\"", std::env::current_exe().unwrap_or_default().display());
    let title = format!("{} ({APP})", tr("Pin to the bar"));
    for (key, name, value) in [(KEY, "MUIVerb", title.as_str()), (KEY, "Icon", &icon), (KEY, "MultiSelectModel", "Single"), (&inner, "", &run)] {
        if util::reg_text(HKEY_CURRENT_USER, key, name).as_deref() != Some(value) {
            util::reg_set_text(HKEY_CURRENT_USER, key, name, value)?;
        }
    }
    Ok(())
}

fn file() -> PathBuf {
    util::data_dir().join("pin.txt")
}
fn line(s: &Shortcut) -> String {
    format!("{}\t{}\t{}\n", s.id, s.program, s.file)
}
fn read(text: &str) -> Vec<Shortcut> {
    let one = |l: &str| {
        let mut p = l.split('\t').map(str::to_string);
        Some(Shortcut { id: p.next().filter(|i| !i.is_empty())?, program: p.next()?, file: p.next()? })
    };
    text.lines().filter_map(one).collect()
}
/// What was chosen in the menu of a file.
pub fn leave(path: &str) {
    let s = if path.to_lowercase().ends_with(".lnk") {
        // Shortcuts are read by a COM object.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        apps::link(path)
    } else {
        std::path::Path::new(path).is_file().then(|| Shortcut { id: path.into(), program: path.into(), file: String::new() })
    };
    let Some(s) = s else { return };
    let to = std::fs::OpenOptions::new().create(true).append(true).open(file());
    if to.and_then(|mut f| f.write_all(line(&s).as_bytes())).is_ok() {
        crate::win::call(crate::win::Call::Pins);
    }
}
/// What is waiting to be pinned; it waits no longer.
pub fn take() -> Vec<Shortcut> {
    let mine = file().with_extension("taken");
    if std::fs::rename(file(), &mine).is_err() {
        return vec![];
    }
    let text = std::fs::read_to_string(&mine).unwrap_or_default();
    let _ = std::fs::remove_file(mine);
    read(&text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_left_is_read_again() {
        let plain = Shortcut { id: r"C:\Мои программы\a b.exe".into(), program: r"C:\Мои программы\a b.exe".into(), file: String::new() };
        let other = Shortcut { id: "Some.App".into(), program: String::new(), file: r"C:\x\y.lnk".into() };
        assert_eq!(read(&(line(&plain) + &line(&other) + "\nbroken\n")), [plain, other]);
    }
}
