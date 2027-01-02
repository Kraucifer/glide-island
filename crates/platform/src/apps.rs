//! Installed apps, their icons, and what is pinned to the Windows taskbar.
use crate::image::{self, Pixels};
use crate::util::{reg_bytes, reg_keys, reg_text, reg_u32, take};
use crate::Post;
use smooth_core::removal::{self, Entries, Entry, Remove};
use smooth_core::tasks::Shortcut;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME};
use windows::Win32::Storage::Packaging::Appx::{GetStagedPackageOrigin, PackageOrigin, PackageOrigin_Inbox};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_NAME};
use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects, INFINITE};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    /// The name Windows knows it by, valid under `shell:AppsFolder`; a `steam:` link for games.
    pub id: String,
    pub name: String,
    /// The program behind the shortcut, if there is one.
    pub target: String,
    /// The folder of a package or a game.
    pub place: String,
    pub remove: Remove,
}

fn prop(i: &IShellItem2, k: &PROPERTYKEY) -> String {
    unsafe { i.GetString(k).map(take).unwrap_or_default() }
}

/// Known to Windows by these names, but not to the bindings.
const fn package(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid }
}
const PACKAGE_PLACE: PROPERTYKEY = package(15);
const PACKAGE_NAME: PROPERTYKEY = package(21);

/// Shortcuts that hand something to a common program, such as a prepared command prompt, must
/// not claim every window of that program. The flag says whether the shortcut has arguments.
fn own_targets(v: Vec<(App, bool)>) -> Vec<App> {
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    let plain: std::collections::HashSet<String> = v.iter().filter(|a| !a.1).map(|a| a.0.target.to_lowercase()).collect();
    v.into_iter()
        .map(|(mut a, args)| {
            let t = a.target.to_lowercase();
            if args && (t.starts_with(&windows) || plain.contains(&t)) {
                a.target.clear();
            }
            a
        })
        .collect()
}

/// Everything in the Start menu's app list.
pub fn installed() -> Vec<App> {
    let read = || -> Result<Vec<(App, bool)>> {
        unsafe {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut out = vec![];
            loop {
                let mut one = [None];
                let mut n = 0;
                if list.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(i) = one[0].take() else { break };
                let Ok(id) = i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else { continue };
                let Ok(name) = i.GetDisplayName(SIGDN_NORMALDISPLAY) else { continue };
                let i = i.cast::<IShellItem2>().ok();
                let get = |k| i.as_ref().map(|i| prop(i, k)).unwrap_or_default();
                let mut a = App { id: take(id), name: take(name), target: get(&PKEY_Link_TargetParsingPath), ..Default::default() };
                if a.id.contains('!') {
                    a.place = get(&PACKAGE_PLACE);
                    a.remove = removable(get(&PACKAGE_NAME));
                }
                out.push((a, !get(&PKEY_Link_Arguments).is_empty()));
            }
            Ok(out)
        }
    };
    let mut v = own_targets(read().unwrap_or_default());
    // Manuals and web links next to programs only get in the way.
    v.retain(|a| {
        let t = a.target.to_lowercase();
        !(t.starts_with("http") || a.id.starts_with("http") || [".url", ".chm", ".txt", ".pdf", ".html", ".htm", ".rtf"].iter().any(|e| t.ends_with(e)))
    });
    let entries = Entries::new(entries());
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase() + "\\";
    for a in v.iter_mut().filter(|a| !a.id.contains('!')) {
        // What only starts a part of Windows can still have been installed.
        let own = a.target.get(1..3) == Some(":\\") && !a.target.to_lowercase().starts_with(&windows);
        a.remove = match (a.id.strip_prefix(STEAM), entries.find(&a.name, if own { &a.target } else { "" })) {
            (Some(n), _) => Remove::Steam(n.into()),
            (_, Some(e)) => Remove::Entry(e.clone()),
            _ if own => Remove::List,
            _ => Remove::No,
        };
    }
    v
}
fn removable(full: String) -> Remove {
    // Windows says no to these, although they come from the Store.
    let needed = ["Microsoft.SecHealthUI_", "Microsoft.DesktopAppInstaller_"].iter().any(|n| full.starts_with(n));
    let mut from = PackageOrigin::default();
    let known = !full.is_empty() && unsafe { GetStagedPackageOrigin(&HSTRING::from(&full), &mut from) }.is_ok();
    if known && !needed && from != PackageOrigin_Inbox {
        Remove::Package(full)
    } else {
        Remove::No
    }
}

const LISTS: [(HKEY, &str); 3] = [
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
];
/// What "Installed apps" in the settings of Windows lists, except packages.
fn entries() -> Vec<Entry> {
    let mut out = vec![];
    for (n, (root, list)) in LISTS.into_iter().enumerate() {
        for k in reg_keys(root, list) {
            let at = format!("{list}\\{k}");
            let text = |v| reg_text(root, &at, v).unwrap_or_default();
            let on = |v| reg_u32(root, &at, v) == Some(1);
            let name = text("DisplayName");
            if name.is_empty() || on("SystemComponent") || on("NoRemove") || !text("ParentKeyName").is_empty() {
                continue;
            }
            let mut command = removal::msi(&text("UninstallString"));
            if command.is_empty() && on("WindowsInstaller") {
                command = format!("MsiExec.exe /X{k}");
            }
            if !command.is_empty() {
                out.push(Entry { key: format!("{n}{k}"), name, place: text("InstallLocation"), icon: text("DisplayIcon"), command });
            }
        }
    }
    out
}
/// Whether an entry is still in the list.
pub fn listed(e: &Entry) -> bool {
    let list = e.key.get(..1).and_then(|n| LISTS.get(n.parse::<usize>().ok()?));
    list.is_some_and(|(root, list)| reg_text(*root, &format!("{list}\\{}", &e.key[1..]), "DisplayName").is_some())
}

/// Start whatever removes an app. `Ok(false)`: somebody has thought better of it.
/// A package is gone when this returns; everything else asks its own questions and takes its time.
pub fn uninstall(r: &Remove) -> std::result::Result<bool, String> {
    let (program, args) = match r {
        Remove::No | Remove::List => return Ok(false),
        Remove::Package(full) => {
            use windows::Management::Deployment::PackageManager;
            let gone = PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(full))).and_then(|o| o.join());
            let error = gone.and_then(|d| Ok((d.ExtendedErrorCode()?, d.ErrorText()?))).map_err(|e| e.message())?;
            return if error.0.is_ok() { Ok(true) } else { Err(Error::from(error.0).message()) };
        }
        Remove::Steam(n) => (format!("steam://uninstall/{n}"), String::new()),
        Remove::Entry(e) => removal::split(&e.command, |p| Path::new(p).is_file()),
    };
    if crate::util::run(&program, &args, false) {
        return Ok(true);
    }
    let e = Error::from_thread();
    if e.code() == ERROR_CANCELLED.to_hresult() {
        Ok(false)
    } else {
        Err(e.message())
    }
}

const STEAM: &str = "steam://rungameid/";
fn steam_libs() -> Vec<PathBuf> {
    use smooth_core::feeds::vdf;
    let Some(root) = reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") else { return vec![] };
    let mut libs = vec![PathBuf::from(&root)];
    if let Ok(t) = std::fs::read_to_string(PathBuf::from(&root).join("steamapps/libraryfolders.vdf")) {
        libs.extend(vdf(&t, "path").into_iter().map(|p| PathBuf::from(p.replace("\\\\", "\\"))));
    }
    let mut seen = std::collections::HashSet::new();
    libs.retain(|p| seen.insert(p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()));
    libs
}
/// A game Steam or another launcher has installed, or is installing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub from: smooth_core::config::Launcher,
    /// The link that starts it, the same as among the apps.
    pub id: String,
    /// The number Steam knows it by; empty for the others.
    pub app: String,
    /// Not for Steam: the file its icon is in, and a cover, if there is one on this computer.
    pub exe: String,
    pub cover: String,
    pub name: String,
    pub place: String,
    /// When it was started last, in seconds; 0 if never.
    pub played: i64,
    /// How long it has been played in all.
    pub minutes: u32,
    pub size: u64,
    /// All of it is there.
    pub ready: bool,
    pub update: bool,
}
impl Game {
    /// From the file Steam keeps for each game in a library.
    fn read(manifest: &str, lib: &std::path::Path) -> Option<Game> {
        use smooth_core::feeds::vdf;
        let get = |k: &str| vdf(manifest, k).first().map(|v| v.to_string());
        let (app, name) = (get("appid")?, get("name")?);
        // Libraries that games share.
        if name.starts_with("Steamworks") || !app.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let flags = get("StateFlags").and_then(|f| f.parse::<u32>().ok()).unwrap_or(4);
        Some(Game {
            from: smooth_core::config::Launcher::Steam,
            exe: String::new(),
            cover: String::new(),
            id: format!("{STEAM}{app}"),
            place: get("installdir").map(|d| lib.join("steamapps/common").join(d).to_string_lossy().replace('/', "\\")).unwrap_or_default(),
            played: get("LastPlayed").and_then(|t| t.parse().ok()).unwrap_or(0),
            minutes: 0,
            size: get("SizeOnDisk").and_then(|t| t.parse().ok()).unwrap_or(0),
            ready: flags & 4 != 0,
            update: flags & 2 != 0,
            app,
            name,
        })
    }
}
pub fn games() -> Vec<Game> {
    let mut out: Vec<Game> = vec![];
    for l in steam_libs() {
        for f in std::fs::read_dir(l.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            if let Some(g) = std::fs::read_to_string(f.path()).ok().and_then(|t| Game::read(&t, &l)).filter(|g| out.iter().all(|o| o.id != g.id)) {
                out.push(g);
            }
        }
    }
    out
}
/// The games with the hours the user has played them.
pub fn games_played() -> Vec<Game> {
    let mut v = games();
    let times = steam_user().and_then(|p| std::fs::read(p).ok()).map(|b| smooth_core::feeds::playtimes(&String::from_utf8_lossy(&b))).unwrap_or_default();
    for g in &mut v {
        if let Some((last, minutes)) = times.get(&g.app) {
            (g.played, g.minutes) = (g.played.max(*last), *minutes);
        }
    }
    v
}
/// The file of the user signed in to Steam, or, while it is closed, of whoever was last.
fn steam_user() -> Option<PathBuf> {
    let dir = PathBuf::from(reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?).join("userdata");
    let file = |d: PathBuf| Some(d.join("config/localconfig.vdf")).filter(|f| f.is_file());
    let now = crate::util::reg_u32(HKEY_CURRENT_USER, r"Software\Valve\Steam\ActiveProcess", "ActiveUser").filter(|u| *u != 0);
    now.and_then(|u| file(dir.join(u.to_string()))).or_else(|| {
        let all = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|d| file(d.path()));
        all.max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok())
    })
}
/// Installed Steam games, as apps.
pub fn steam() -> Vec<App> {
    games().into_iter().map(|g| App { remove: Remove::Steam(g.app), id: g.id, name: g.name, place: g.place, ..Default::default() }).collect()
}
/// Steam itself.
pub fn steam_exe() -> Option<String> {
    let root = PathBuf::from(reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?);
    let exe = root.join("steam.exe");
    exe.is_file().then(|| exe.to_string_lossy().replace('/', "\\"))
}
/// The upright cover Steam keeps of a game, in its folder or in one with a hashed name below that.
pub fn steam_cover(app: &str, px: u32) -> Option<Pixels> {
    let root = PathBuf::from(reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?);
    let dir = root.join("appcache/librarycache").join(app);
    let below = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_dir());
    let file = std::iter::once(dir.clone()).chain(below).flat_map(|d| ["library_600x900.jpg", "library_capsule.jpg"].map(|n| d.join(n))).find(|p| p.is_file())?;
    image::load(&file.to_string_lossy(), px).ok()
}

fn item(id: &str) -> Result<IShellItem> {
    unsafe {
        let direct = id.contains(":\\") || id.starts_with("\\\\") || id.starts_with("::");
        let p = if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") };
        SHCreateItemFromParsingName(&HSTRING::from(p), None)
    }
}

/// The icon of an app id or of any file. `px` is the wanted size in pixels.
pub fn icon(id: &str, px: i32) -> Option<Pixels> {
    if let Some(app) = id.strip_prefix(STEAM) {
        return steam_icon(app, px);
    }
    unsafe {
        let it = item(id).ok()?;
        // An old icon goes no further than 48 pixels. Asked for more, the shell puts it on a square with a frame
        // around it, so it is taken as it is.
        if let Some(p) = drawn(&it, px).or_else(|| drawn(&it, 48).filter(|_| px > 48)) {
            return Some(image::trim(p));
        }
        let f: IShellItemImageFactory = it.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY).ok()?;
        let p = image::from_hbitmap(b);
        let _ = DeleteObject(b.into());
        p.map(image::trim)
    }
}
/// The icon straight from the file it is in. The usual way leaves every icon it has touched in a
/// list of the shell's, at 256×256 and for as long as the process lives: 48 MB for all apps here.
fn drawn(it: &IShellItem, px: i32) -> Option<Pixels> {
    unsafe {
        let x: IExtractIconW = it.BindToHandler(None, &BHID_SFUIObject).ok()?;
        let (mut path, mut index, mut flags) = ([0u16; 1024], 0, 0);
        x.GetIconLocation(GIL_FORSHELL, &mut path, &mut index, &mut flags).ok()?;
        let mut h = HICON::default();
        if flags & GIL_NOTFILENAME == 0 {
            SHDefExtractIconW(PCWSTR(path.as_ptr()), index, 0, Some(&mut h), None, px as u32).ok().ok()?;
        } else {
            x.Extract(PCWSTR(path.as_ptr()), index as u32, Some(&mut h), None, px as u32).ok()?;
        }
        let p = image::from_hicon(h);
        let _ = DestroyIcon(h);
        p
    }
}
/// A small preview of a file: the picture itself, a page, a video frame, or else its icon.
pub fn preview(path: &str, px: i32) -> Option<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = item(path).ok()?.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_RESIZETOFIT).ok()?;
        let p = image::from_hbitmap(b);
        let _ = DeleteObject(b.into());
        p
    }
}
/// Open a picture where it can be drawn on: in the Snipping Tool, or in whatever edits pictures here.
pub fn draw_on(path: &str) -> bool {
    unsafe {
        let snip = || -> Result<u32> {
            let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
            let one: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item(path)?)?;
            m.ActivateForFile(w!("Microsoft.ScreenSketch_8wekyb3d8bbwe!App"), &one, w!("open"))
        };
        snip().is_ok() || crate::util::edit(path)
    }
}
/// What a program that sends notifications calls itself; empty if nobody knows.
pub fn sender_name(id: &str) -> String {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    let own = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "DisplayName"));
    own.filter(|n| !n.is_empty() && !n.starts_with("ms-resource:") && !n.starts_with('@')).or_else(|| unsafe { item(id).ok()?.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(take) }).unwrap_or_default()
}
/// The picture a program registered for its notifications, when it is no app Windows knows.
pub fn sender_icon(id: &str) -> Option<Pixels> {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    let path = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "IconUri"))?;
    image::load(&path, 128).ok()
}
fn steam_icon(app: &str, px: i32) -> Option<Pixels> {
    let root = PathBuf::from(reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?);
    let dir = root.join("appcache/librarycache").join(app);
    // Newer Steam keeps the square icon under a hashed name.
    let hashed = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "jpg") && p.file_stem().is_some_and(|s| s.len() == 40));
    let old = root.join(format!("appcache/librarycache/{app}_icon.jpg"));
    let file = hashed.or(old.exists().then_some(old));
    match file {
        Some(f) => image::load(&f.to_string_lossy(), px as u32).ok(),
        None => icon(&root.join("steam.exe").to_string_lossy().replace('/', "\\"), px),
    }
}

/// A line of a menu: its number, its name in no language, and its words.
type Line = (u32, String, String);

/// What the shell's own menu offers for an app, line by line.
fn shell_menu(id: &str) -> Result<(IContextMenu, Vec<Line>)> {
    use windows::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemID, GetMenuStringW, MF_BYPOSITION};
    unsafe {
        let cm: IContextMenu = item(id)?.BindToHandler(None, &BHID_SFUIObject)?;
        let menu = CreatePopupMenu()?;
        let mut out = vec![];
        if cm.QueryContextMenu(menu, 0, 1, 0x7fff, CMF_NORMAL).is_ok() {
            for i in 0..GetMenuItemCount(Some(menu)) {
                let cmd = GetMenuItemID(menu, i);
                // Lines between groups, and submenus.
                if cmd == 0 || cmd == u32::MAX {
                    continue;
                }
                let mut verb = [0u16; 128];
                let _ = cm.GetCommandString(cmd as usize - 1, GCS_VERBW, None, PSTR(verb.as_mut_ptr() as _), verb.len() as u32);
                let mut label = [0u16; 256];
                let n = GetMenuStringW(menu, i as u32, Some(&mut label), MF_BYPOSITION).max(0) as usize;
                out.push((cmd, crate::util::text(&verb), String::from_utf16_lossy(&label[..n.min(label.len())])));
            }
        }
        let _ = DestroyMenu(menu);
        Ok((cm, out))
    }
}

/// Unpins an app from the Start menu of Windows, as its own menu there would. `false` when
/// Windows offers no such thing for it, as for games of Steam, or does not allow it.
///
/// There is no pinning the other way: Windows answers "access denied" to anybody but the person
/// at the menu, even when Explorer is asked to choose the line itself (tried on Windows 11 26300).
pub fn unpin_from_start(id: &str) -> bool {
    if id.starts_with(STEAM) {
        return false;
    }
    let Ok((cm, lines)) = shell_menu(id) else { return false };
    let Some((cmd, ..)) = lines.iter().find(|l| ["unpinfromstartscreen", "unpintostartscreen"].iter().any(|w| l.1.eq_ignore_ascii_case(w))) else { return false };
    unsafe {
        let info = CMINVOKECOMMANDINFO {
            cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
            // The number of the line, as the shell expects it in place of a name.
            lpVerb: PCSTR((*cmd as usize - 1) as *const u8),
            nShow: windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL.0,
            ..Default::default()
        };
        cm.InvokeCommand(&info).is_ok()
    }
}

pub fn launch(id: &str, admin: bool) -> bool {
    if id.contains("://") {
        return crate::util::open(id);
    }
    let direct = id.contains(":\\");
    if admin && !direct {
        // Only a real program can be started as administrator.
        let target = item(id).ok().and_then(|i| i.cast::<IShellItem2>().ok()).map(|i| prop(&i, &PKEY_Link_TargetParsingPath)).unwrap_or_default();
        if !target.is_empty() {
            return crate::util::run(&target, "", true);
        }
        return crate::util::run(&format!("shell:AppsFolder\\{id}"), "", true);
    }
    crate::util::run(&if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") }, "", admin)
}

/// What is pinned to the Windows taskbar, in its order.
pub fn taskbar_pins() -> Vec<Shortcut> {
    let blob = reg_bytes(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband", "Favorites").unwrap_or_default();
    let mut out: Vec<Shortcut> = vec![];
    let mut at = 0;
    // Records of: one byte, a length, an item id list. 0xFF ends them.
    while at + 5 <= blob.len() && blob[at] != 0xFF {
        let n = u32::from_le_bytes(blob[at + 1..at + 5].try_into().unwrap()) as usize;
        let Some(list) = blob.get(at + 5..at + 5 + n) else { break };
        if let Some(p) = pin(list) {
            if !out.iter().any(|o| o.id == p.id) {
                out.push(p);
            }
        }
        at += 5 + n;
    }
    out
}
/// What is pinned in the Start menu of Windows, in its order; `None` when it could not be read, which is not the
/// same as nothing pinned. Windows keeps it in a file of its own format; `Export-StartLayout` is the documented
/// way to read it.
pub fn start_pins() -> Option<Vec<Shortcut>> {
    use std::os::windows::process::CommandExt;
    static CALL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let tmp = std::env::var_os("TEMP")?;
    // Two reads may overlap (the first one and a change seen in the meantime): each has its own file.
    let call = CALL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = PathBuf::from(tmp).join(format!("smooth-start-{}-{call}.json", std::process::id()));
    // After -Command the rest is more of the command, not its arguments: the path goes inside, quoted.
    let quoted = file.to_string_lossy().replace('\'', "''");
    let child = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &format!("Export-StartLayout -Path '{quoted}'")])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn();
    // Behind the lock screen the Start menu does not answer, and the export waits for it for good.
    let ok = child.is_ok_and(|mut c| finished(&mut c, std::time::Duration::from_secs(20)));
    let text = if ok { std::fs::read_to_string(&file).unwrap_or_default() } else { String::new() };
    let _ = std::fs::remove_file(&file);
    if !text.contains("\"pinnedList\"") {
        return None;
    }
    let mut out: Vec<Shortcut> = vec![];
    for (key, value) in start_layout(&text) {
        let p = match key {
            "packagedAppId" => Some(Shortcut { id: value, program: String::new(), file: String::new() }),
            "desktopAppId" => Some(desktop_app(&value)),
            _ => link(&expand(&value)),
        };
        if let Some(p) = p {
            if !out.iter().any(|o| o.id == p.id) {
                out.push(p);
            }
        }
    }
    Some(out)
}
/// A desktop app pinned by its app id: an AppUserModelID, or a known folder and the path of a program in it
/// (`{F38BF404-…}\\regedit.exe`), which Smooth knows by the program's full path.
fn desktop_app(value: &str) -> Shortcut {
    let path = value.strip_prefix('{').and_then(|v| v.split_once("}\\")).and_then(|(guid, rest)| {
        let guid = GUID::try_from(guid).ok()?;
        unsafe {
            let p = SHGetKnownFolderPath(&guid, KF_FLAG_DEFAULT, None).ok()?;
            let dir = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            Some(format!("{}\\{rest}", dir?))
        }
    });
    match path {
        Some(p) => Shortcut { id: p.clone(), program: p, file: String::new() },
        None => Shortcut { id: value.to_string(), program: String::new(), file: String::new() },
    }
}
/// Whether a program ended well within `time`. One that has not is stopped.
pub(crate) fn finished(c: &mut std::process::Child, time: std::time::Duration) -> bool {
    let until = std::time::Instant::now() + time;
    loop {
        match c.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if std::time::Instant::now() < until => std::thread::sleep(std::time::Duration::from_millis(100)),
            _ => {
                let _ = c.kill();
                let _ = c.wait();
                return false;
            }
        }
    }
}
/// The pins of an exported Start layout, in order: `desktopAppLink` or `packagedAppId`, and its value.
fn start_layout(text: &str) -> Vec<(&'static str, String)> {
    let keys = ["desktopAppLink", "packagedAppId", "desktopAppId"];
    let mut out = vec![];
    let mut rest = text;
    loop {
        let found = keys.iter().filter_map(|k| rest.find(&format!("\"{k}\"")).map(|i| (i, *k))).min();
        let Some((i, key)) = found else { break };
        rest = &rest[i + key.len() + 2..];
        let Some(open) = rest.find('"') else { break };
        rest = &rest[open + 1..];
        let (mut value, mut chars) = (String::new(), rest.char_indices());
        let mut end = rest.len();
        while let Some((at, c)) = chars.next() {
            match c {
                '"' => {
                    end = at + 1;
                    break;
                }
                '\\' => match chars.next() {
                    Some((_, 'u')) => {
                        let hex: String = (0..4).filter_map(|_| chars.next().map(|x| x.1)).collect();
                        value.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                    }
                    Some((_, 'n')) => value.push('\n'),
                    Some((_, 't')) => value.push('\t'),
                    Some((_, x)) => value.push(x),
                    None => {}
                },
                c => value.push(c),
            }
        }
        rest = &rest[end.min(rest.len())..];
        if !value.is_empty() {
            out.push((key, value));
        }
    }
    out
}
/// `%NAME%` replaced by the value of that variable.
fn expand(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(a) = rest.find('%') {
        let Some(b) = rest[a + 1..].find('%').map(|b| a + 1 + b) else { break };
        out.push_str(&rest[..a]);
        match std::env::var(&rest[a + 1..b]) {
            Ok(v) if b > a + 1 => {
                out.push_str(&v);
                rest = &rest[b + 1..];
            }
            _ => {
                out.push('%');
                rest = &rest[a + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}
/// A shortcut file, read like a pin on the taskbar.
pub fn link(path: &str) -> Option<Shortcut> {
    if !Path::new(path).is_file() {
        return None;
    }
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let mut target = prop(&i, &PKEY_Link_TargetParsingPath);
        // A shortcut to a folder of the shell, such as This PC, names it instead: the shortcut itself starts it.
        if !(target.get(1..3) == Some(":\\") || target.starts_with("\\\\")) {
            target.clear();
        }
        let mut id = prop(&i, &PKEY_AppUserModel_ID);
        if id.is_empty() {
            id = if target.is_empty() { path.to_string() } else { target.clone() };
        }
        let plain = prop(&i, &PKEY_Link_Arguments).is_empty();
        Some(Shortcut { id, program: if plain { target } else { String::new() }, file: path.to_string() })
    }
}

#[cfg(test)]
mod start_tests {
    use super::*;
    #[test]
    fn a_game_says_whether_it_is_all_there() {
        let read = |flags: u32| {
            Game::read(
                &format!(
                    "\"AppState\"\n{{\n\t\"appid\"\t\t\"500\"\n\t\"name\"\t\t\"Left 4 Dead\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"left 4 dead\"\n\t\"LastPlayed\"\t\t\"17\"\n}}"
                ),
                std::path::Path::new(r"D:\Lib"),
            )
            .unwrap()
        };
        let g = read(4);
        assert_eq!((g.id.as_str(), g.place.as_str(), g.played), ("steam://rungameid/500", r"D:\Lib\steamapps\common\left 4 dead", 17));
        assert_eq!([4, 6, 1026, 516].map(|f| (read(f).ready, read(f).update)), [(true, false), (true, true), (false, true), (true, false)]);
    }
    #[test]
    fn an_exported_layout_keeps_its_order() {
        let t = r#"{"pinnedList":[{"desktopAppLink":"%APPDATA%\\A\\b.lnk"},{"packagedAppId":"X_1!App"},{"desktopAppLink":"C:\\\u0418.lnk"}]}"#;
        let v = start_layout(t);
        assert_eq!(v, vec![("desktopAppLink", r"%APPDATA%\A\b.lnk".to_string()), ("packagedAppId", "X_1!App".into()), ("desktopAppLink", "C:\\И.lnk".into())]);
        assert!(start_layout("").is_empty());
        let w = start_layout(r#"{"pinnedList":[{"desktopAppId":"Microsoft.Windows.Explorer"}]}"#);
        assert_eq!(w, vec![("desktopAppId", "Microsoft.Windows.Explorer".to_string())]);
        assert_eq!(desktop_app("Microsoft.Windows.Explorer").id, "Microsoft.Windows.Explorer");
        let regedit = desktop_app(r"{F38BF404-1D43-42F2-9305-67DE0B28FC23}\regedit.exe");
        assert!(regedit.id.to_lowercase().ends_with(r"\windows\regedit.exe"), "{}", regedit.id);
        std::env::set_var("SMOOTH_T", "D:\\x");
        assert_eq!(expand(r"%SMOOTH_T%\y.lnk"), r"D:\x\y.lnk");
        assert_eq!(expand("50% off"), "50% off");
    }
    /// Reads this computer's Start menu: `cargo test -p smooth-platform -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn this_start_menu() {
        // As on the threads of the program.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let v = start_pins().expect("Start could be read");
        for p in &v {
            println!("{} | {} | {}", p.id, p.program, p.file);
        }
        assert!(!v.is_empty());
    }
    /// What the shell's menu offers for the first pin of Start, in an apartment as Explorer has.
    #[test]
    #[ignore]
    fn the_menu_of_a_pin() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let pins = start_pins().unwrap_or_default();
        for id in pins.iter().take(2).map(|p| p.id.clone()).chain(["Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_string()]) {
            println!("== {id}");
            for (cmd, verb, label) in shell_menu(&id).map(|m| m.1).unwrap_or_default() {
                println!("{cmd:>4} {verb:<28} {label}");
            }
        }
    }
}

fn pin(list: &[u8]) -> Option<Shortcut> {
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    // Check the chain of lengths before letting the shell walk it.
    let mut at = 0;
    loop {
        let n = u16::from_le_bytes(list.get(at..at + 2)?.try_into().ok()?) as usize;
        if n == 0 {
            break;
        }
        if n < 2 {
            return None;
        }
        at += n;
    }
    unsafe {
        let i: IShellItem2 = SHCreateItemFromIDList(list.as_ptr() as *const ITEMIDLIST).ok()?;
        let target = prop(&i, &PKEY_Link_TargetParsingPath);
        let mut id = prop(&i, &PKEY_AppUserModel_ID);
        if id.is_empty() {
            id = target.clone();
        }
        let file = i.GetDisplayName(SIGDN_FILESYSPATH).map(take).unwrap_or_default();
        if id.is_empty() {
            id = file.clone();
        }
        let plain = prop(&i, &PKEY_Link_Arguments).is_empty();
        (!id.is_empty()).then_some(Shortcut { id, program: if plain { target } else { String::new() }, file })
    }
}

/// Recently used documents, newest first: name and full path.
pub fn recent(max: usize) -> Vec<(String, String)> {
    let Some(dir) = std::env::var_os("APPDATA") else { return vec![] };
    let dir = PathBuf::from(dir).join(r"Microsoft\Windows\Recent");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "lnk"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut out: Vec<(String, String)> = vec![];
    for (_, p) in v.into_iter().take(max * 4) {
        if let Some(t) = link_target(&p.to_string_lossy()) {
            let path = Path::new(&t);
            // Do not wake a sleeping network share just to list it.
            if !t.starts_with("\\\\") && path.is_file() && !out.iter().any(|o| o.1 == t) {
                out.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), t));
            }
        }
        if out.len() == max {
            break;
        }
    }
    out
}
pub fn link_target(lnk: &str) -> Option<String> {
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(lnk), None).ok()?;
        Some(prop(&i, &PKEY_Link_TargetParsingPath)).filter(|t| !t.is_empty())
    }
}

/// Put a shortcut to a program in a folder.
pub fn write_link(at: &Path, exe: &str, args: &str, about: &str) -> Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?;
        l.SetArguments(&HSTRING::from(args))?;
        l.SetDescription(&HSTRING::from(about))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)
    }
}

enum Source {
    Dir(HANDLE),
    Reg(HKEY, HANDLE),
}
impl Source {
    fn dir(path: &Path, subtree: bool) -> Option<Source> {
        let h = unsafe { FindFirstChangeNotificationW(&HSTRING::from(path.as_os_str()), subtree, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME) }.ok()?;
        (!h.is_invalid()).then_some(Source::Dir(h))
    }
    fn reg(root: HKEY, path: &str) -> Option<Source> {
        unsafe {
            let mut key = HKEY::default();
            RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_NOTIFY | KEY_READ, &mut key).ok().ok()?;
            let Ok(event) = CreateEventW(None, false, false, None) else {
                let _ = RegCloseKey(key);
                return None;
            };
            let s = Source::Reg(key, event);
            s.arm().then_some(s)
        }
    }
    fn handle(&self) -> HANDLE {
        match *self {
            Source::Dir(h) | Source::Reg(_, h) => h,
        }
    }
    fn arm(&self) -> bool {
        unsafe {
            match *self {
                Source::Dir(h) => FindNextChangeNotification(h).is_ok(),
                Source::Reg(key, event) => RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_NAME, Some(event), true).is_ok(),
            }
        }
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        unsafe {
            match *self {
                Source::Dir(h) => {
                    let _ = FindCloseChangeNotification(h);
                }
                Source::Reg(key, event) => {
                    // Cancel any pending notification on the key before closing its event handle.
                    let _ = RegCloseKey(key);
                    let _ = CloseHandle(event);
                }
            }
        }
    }
}

fn known_dir(id: &GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(take).filter(|p| !p.is_empty()).map(PathBuf::from) }
}
fn steam_dirs() -> Vec<PathBuf> {
    steam_libs().into_iter().map(|l| l.join("steamapps")).filter(|d| d.is_dir()).take(8).collect()
}

fn wait_loop(mut sources: Vec<Source>, stop: Option<HANDLE>, post: Post<()>) {
    while !sources.is_empty() {
        let mut handles: Vec<HANDLE> = sources.iter().map(Source::handle).collect();
        if let Some(s) = stop {
            handles.push(s);
        }
        let r = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
        if i >= sources.len() {
            break;
        }
        if !sources[i].arm() {
            sources.remove(i);
        }
        post(());
    }
}

/// Reports whenever apps are installed or removed; sleeps in between.
pub fn watch(post: Post<()>) {
    crate::util::thread("apps-watch", move || {
        let mut sources = vec![];
        for id in [&FOLDERID_StartMenu, &FOLDERID_CommonStartMenu] {
            if let Some(dir) = known_dir(id) {
                sources.extend(Source::dir(&dir, true));
            }
        }
        for dir in steam_dirs() {
            sources.extend(Source::dir(&dir, false));
        }
        const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
        for (root, path) in [(HKEY_CURRENT_USER, PACKAGES)].into_iter().chain(LISTS) {
            sources.extend(Source::reg(root, path));
        }
        wait_loop(sources, None, post);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_shortcut_with_arguments_does_not_own_the_program() {
        let a = |n: &str, t: &str| App { id: n.into(), name: n.into(), target: t.into(), ..Default::default() };
        let cmd = format!("{}\\system32\\cmd.exe", std::env::var("SystemRoot").unwrap());
        let v = own_targets(vec![(a("Build prompt", &cmd), true), (a("Mail", r"C:\B\brave.exe"), true), (a("Brave", r"C:\B\brave.exe"), false), (a("Discord", r"C:\D\Update.exe"), true)]);
        assert_eq!(v.iter().map(|a| a.target.is_empty()).collect::<Vec<_>>(), [true, true, false, false]);
    }
    #[test]
    fn dir_watcher_hears_added_and_removed_shortcuts() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        use windows::Win32::System::Threading::SetEvent;
        let dir = std::env::temp_dir().join(format!("smooth-apps-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stop = unsafe { CreateEventW(None, true, false, None) }.unwrap();
        let stop_raw = stop.0 as isize;
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let watch_dir = dir.clone();
        let handle = std::thread::spawn(move || {
            let src = Source::dir(&watch_dir, true).unwrap();
            let _ = ready_tx.send(());
            wait_loop(
                vec![src],
                Some(HANDLE(stop_raw as _)),
                std::sync::Arc::new(move |()| {
                    let _ = tx.send(());
                }),
            );
        });
        ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let file = dir.join("demo.lnk");
        std::fs::write(&file, b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_ok(), "adding a shortcut notifies");
        while rx.try_recv().is_ok() {}
        std::fs::remove_file(&file).unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_ok(), "removing a shortcut notifies");
        unsafe {
            let _ = SetEvent(stop);
        }
        handle.join().unwrap();
        unsafe {
            let _ = CloseHandle(stop);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
