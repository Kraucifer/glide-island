//! Games of launchers other than Steam: read from what each of them leaves on this computer, nothing is asked over
//! the network.
use crate::apps::Game;
use crate::util::{reg_keys, reg_text, reg_u32};
use smooth_core::config::Launcher;
use smooth_core::feeds::{attr, epic, inside};
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::*;

const UNINSTALL: [&str; 2] = [r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"];

/// Launchers that are on this computer, whether they have games or not.
pub fn installed() -> Vec<Launcher> {
    let key = |k: &str, v: &str| reg_text(HKEY_LOCAL_MACHINE, k, v).is_some_and(|p| !p.is_empty());
    let there = |l: &Launcher| match l {
        Launcher::Steam => crate::apps::steam_exe().is_some(),
        Launcher::Epic => data("Epic/EpicGamesLauncher").is_dir(),
        Launcher::Xbox => reg_keys(HKEY_CURRENT_USER, FAMILIES).iter().any(|f| f.starts_with("Microsoft.GamingApp_")),
        Launcher::Gog => key(r"SOFTWARE\WOW6432Node\GOG.com\GalaxyClient\paths", "client") || !reg_keys(HKEY_LOCAL_MACHINE, GOG).is_empty(),
        Launcher::Ea => key(r"SOFTWARE\Electronic Arts\EA Desktop", "ClientPath"),
        Launcher::Ubisoft => key(r"SOFTWARE\WOW6432Node\Ubisoft\Launcher", "InstallDir"),
        Launcher::BattleNet => data("Battle.net/Agent").is_dir(),
        Launcher::Riot => data("Riot Games/RiotClientInstalls.json").is_file(),
        Launcher::Rockstar => key(r"SOFTWARE\WOW6432Node\Rockstar Games\Launcher", "InstallFolder"),
    };
    Launcher::ALL.iter().copied().filter(there).collect()
}
/// The games of all of them. Those that are switched off are left out where the games are shown.
pub fn games() -> Vec<Game> {
    let mut v: Vec<Game> =
        [epic_games(), xbox(), gog(), ea(), ubisoft(), of_publisher(Launcher::BattleNet, "Blizzard"), riot(), of_publisher(Launcher::Rockstar, "Rockstar Games")].into_iter().flatten().collect();
    v.retain(|g| !g.name.is_empty());
    let mut seen = std::collections::HashSet::new();
    v.retain(|g| seen.insert(g.id.clone()));
    v
}

fn data(below: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into())).join(below)
}
fn dir(p: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path())
}
fn shown(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\")
}

fn epic_games() -> Vec<Game> {
    let files = dir(&data("Epic/EpicGamesLauncher/Data/Manifests")).filter(|p| p.extension().is_some_and(|e| e == "item"));
    files
        .filter_map(|p| epic(&std::fs::read_to_string(p).ok()?))
        .filter(|e| Path::new(&e.place).is_dir())
        .map(|e| Game {
            from: Launcher::Epic,
            id: e.link,
            name: e.name,
            exe: shown(&Path::new(&e.place).join(&e.exe)),
            place: shown(Path::new(&e.place)),
            size: e.size,
            ready: e.ready,
            ..Default::default()
        })
        .collect()
}

const FAMILIES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Families";
/// Games of the Xbox app and Game Pass: each drive has a folder for them, and each game a file about itself.
fn xbox() -> Vec<Game> {
    let families = reg_keys(HKEY_CURRENT_USER, FAMILIES);
    let mut out = vec![];
    for drive in crate::stats::fixed() {
        // The folder has another name when the user has chosen one.
        let named = std::fs::read(format!("{drive}:\\.GamingRoot")).ok().filter(|b| b.starts_with(b"RGBX") && b.len() > 8);
        let folder = named.map(|b| crate::util::text(&b[8..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())).filter(|f| !f.is_empty()).unwrap_or("XboxGames".into());
        for game in dir(&PathBuf::from(format!("{drive}:\\")).join(folder)) {
            let at = game.join("Content");
            let Ok(t) = std::fs::read_to_string(at.join("MicrosoftGame.config")) else { continue };
            let Some(family) = attr(&t, "Identity", "Name").and_then(|n| families.iter().find(|f| f.strip_prefix(&n).is_some_and(|r| r.starts_with('_') && !r[1..].contains('_')))) else { continue };
            let Some(app) = attr(&t, "Executable", "Id") else { continue };
            // A name can also be a reference to a list of translations.
            let name = attr(&t, "ShellVisuals", "DefaultDisplayName").filter(|n| !n.starts_with("ms-resource")).unwrap_or_else(|| game.file_name().unwrap_or_default().to_string_lossy().into_owned());
            let cover = ["Square480x480Logo", "Square150x150Logo"].iter().find_map(|k| attr(&t, "ShellVisuals", k)).map(|f| at.join(f)).filter(|f| f.is_file());
            out.push(Game {
                from: Launcher::Xbox,
                id: format!("{family}!{app}"),
                name,
                exe: attr(&t, "Executable", "Name").map(|e| shown(&at.join(e))).unwrap_or_default(),
                place: shown(&at),
                cover: cover.map(|c| shown(&c)).unwrap_or_default(),
                ready: true,
                ..Default::default()
            });
        }
    }
    out
}

const GOG: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";
fn gog() -> Vec<Game> {
    let one = |n: String| {
        let get = |v: &str| reg_text(HKEY_LOCAL_MACHINE, &format!("{GOG}\\{n}"), v).filter(|t| !t.is_empty());
        // An addition to another game.
        if get("dependsOn").is_some() {
            return None;
        }
        let exe = get("exe").filter(|e| Path::new(e).is_file())?;
        // The shortcut starts it the way its makers want it.
        let link = get("startMenuLink").map(|l| l + ".lnk").filter(|l| Path::new(l).is_file());
        Some(Game {
            from: Launcher::Gog,
            id: link.unwrap_or_else(|| exe.clone()),
            name: get("gameName")?,
            place: get("path").unwrap_or_default(),
            cover: galaxy("gog", &n),
            exe,
            ready: true,
            ..Default::default()
        })
    };
    reg_keys(HKEY_LOCAL_MACHINE, GOG).into_iter().filter_map(one).collect()
}
/// The upright cover GOG Galaxy keeps of a game, if it does.
fn galaxy(of: &str, id: &str) -> String {
    let found = dir(&data("GOG.com/Galaxy/webcache")).flat_map(|u| dir(&u.join(of).join(id)).collect::<Vec<_>>()).find(|f| f.to_string_lossy().ends_with("_glx_vertical_cover.webp"));
    found.map(|f| shown(&f)).unwrap_or_default()
}

/// What the list of installed programs says: its key, name and folder, and `get` for the rest.
fn programs() -> impl Iterator<Item = (String, String, impl Fn(&str) -> Option<String>)> {
    UNINSTALL.into_iter().flat_map(|root| {
        reg_keys(HKEY_LOCAL_MACHINE, root).into_iter().map(move |k| {
            let path = format!("{root}\\{k}");
            let get = {
                let path = path.clone();
                move |v: &str| reg_text(HKEY_LOCAL_MACHINE, &path, v).filter(|t| !t.is_empty())
            };
            (k, path, get)
        })
    })
}
/// `EstimatedSize` is in kilobytes.
fn size(path: &str) -> u64 {
    reg_u32(HKEY_LOCAL_MACHINE, path, "EstimatedSize").unwrap_or(0) as u64 * 1024
}
/// Every game of EA carries a file that says which one it is.
fn ea() -> Vec<Game> {
    programs()
        .filter_map(|(_, path, get)| {
            let place = get("InstallLocation")?;
            let about = std::fs::read(Path::new(&place).join(r"__Installer\installerdata.xml")).ok()?;
            let id = inside(&String::from_utf8_lossy(&about), "contentID")?;
            let exe = get("DisplayIcon").unwrap_or_default();
            Some(Game {
                from: Launcher::Ea,
                id: format!("origin2://game/launch?offerIds={id}"),
                name: get("DisplayName")?,
                place: place.trim_end_matches('\\').into(),
                exe: icon_file(&exe),
                size: size(&path),
                ready: true,
                ..Default::default()
            })
        })
        .collect()
}
fn ubisoft() -> Vec<Game> {
    programs()
        .filter_map(|(k, path, get)| {
            let id = k.strip_prefix("Uplay Install ")?;
            let place = get("InstallLocation").filter(|p| Path::new(p).is_dir())?;
            Some(Game {
                from: Launcher::Ubisoft,
                id: format!("uplay://launch/{id}/0"),
                name: get("DisplayName")?,
                place: shown(Path::new(place.trim_end_matches(['/', '\\']))),
                exe: icon_file(&get("DisplayIcon").unwrap_or_default()),
                cover: galaxy("uplay", id),
                size: size(&path),
                ready: true,
                ..Default::default()
            })
        })
        .collect()
}
/// Games whose own program is known: it starts them, through the launcher when that is needed.
fn of_publisher(from: Launcher, who: &str) -> Vec<Game> {
    programs()
        .filter_map(|(_, path, get)| {
            get("Publisher").filter(|p| p.starts_with(who))?;
            let name = get("DisplayName").filter(|n| !["Launcher", "Social Club", "Battle.net"].iter().any(|x| n.contains(x)))?;
            let place = get("InstallLocation").filter(|p| Path::new(p).is_dir())?;
            let exe = icon_file(&get("DisplayIcon")?);
            Path::new(&exe).is_file().then(|| Game { from, id: exe.clone(), name, place: place.trim_end_matches('\\').into(), exe, size: size(&path), ready: true, ..Default::default() })
        })
        .collect()
}
/// Riot starts its games by shortcuts that tell its client which one.
fn riot() -> Vec<Game> {
    let links = dir(&data("Microsoft/Windows/Start Menu/Programs/Riot Games")).filter(|p| p.extension().is_some_and(|e| e == "lnk"));
    links
        .filter(|p| !p.file_stem().is_some_and(|n| n.to_string_lossy().starts_with("Riot")))
        .map(|p| Game { from: Launcher::Riot, id: shown(&p), name: crate::util::file_stem(&shown(&p)), exe: shown(&p), ready: true, ..Default::default() })
        .collect()
}
/// `C:\x\y.exe,0` as the file alone.
fn icon_file(s: &str) -> String {
    let s = s.trim_matches('"');
    match s.rsplit_once(',') {
        Some((f, n)) if n.trim().parse::<i32>().is_ok() => f.trim_matches('"').into(),
        _ => s.into(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn icons_are_files() {
        for s in [r"C:\a\b.exe,0", r#""C:\a\b.exe",-3"#, r"C:\a\b.exe", r#""C:\a\b.exe""#] {
            assert_eq!(super::icon_file(s), r"C:\a\b.exe");
        }
    }
    /// What there is on this computer: `cargo test launchers -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn look() {
        println!("{:?}", super::installed());
        for g in super::games() {
            println!("{g:#?}");
        }
    }
}
