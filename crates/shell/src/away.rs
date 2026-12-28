//! While the Windows taskbar is back: an icon in its notification area that brings Smooth back.
//! It is a process of its own, started by Smooth on its way out, and it ends once Smooth runs.
use crate::guard;
use smooth_core::config::Config;
use smooth_core::i18n::{self, tr};
use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CALLBACK: u32 = WM_APP + 7;
const ID: u32 = 1;
/// Whether Smooth has come back by some other way.
const LOOK: usize = 1;
/// Whether Windows has made a place for the icon in its settings yet.
const PROMOTE: usize = 2;
const BACK: usize = 10;
const HIDE: usize = 11;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
/// Where Windows keeps whether each icon of the notification area is shown or hidden behind the arrow.
const ICONS: &str = r"Control Panel\NotifyIconSettings";
static TRIES: AtomicU32 = AtomicU32::new(0);
/// A double click selects twice; Smooth is started once.
static GONE: AtomicBool = AtomicBool::new(false);

/// Starts the icon, which outlives the process that asks for it.
pub fn leave() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).arg("--tray").creation_flags((CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS).0).spawn();
    }
}

fn mutex() -> HSTRING {
    HSTRING::from(format!("{}-away", guard::name()))
}

pub fn run() {
    let cfg = Config::load(&util::data_dir().join("config.toml"));
    i18n::set_lang(cfg.general.language.id(util::system_look().lang));
    unsafe {
        // One icon is enough. The handle stays open until the process ends.
        let Ok(_one) = CreateMutexW(None, false, &mutex()) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }
    // Smooth may still be on its way out, and the taskbar on its way back.
    for _ in 0..100 {
        if !guard::running() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    for _ in 0..50 {
        if !taskbar::hidden() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = window();
}

fn window() -> Result<()> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let class = w!("SmoothAway");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        // Not a message-only window: those never hear that the taskbar was made again.
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("Glide Island"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None)?;
        add(h);
        SetTimer(Some(h), LOOK, 1500, None);
        SetTimer(Some(h), PROMOTE, 1500, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        Ok(())
    }
}

fn data(h: HWND) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: ID, ..Default::default() };
    d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    d
}

fn add(h: HWND) {
    unsafe {
        let mut d = data(h);
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = CALLBACK;
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        // The program's own icon, the first one in its resources.
        if let Ok(icon) = LoadImageW(GetModuleHandleW(None).ok().map(HINSTANCE::from), PCWSTR(1 as _), IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR) {
            d.hIcon = HICON(icon.0);
        }
        let tip: Vec<u16> = tr("Back to Glide Island").encode_utf16().take(d.szTip.len() - 1).collect();
        d.szTip[..tip.len()].copy_from_slice(&tip);
        let _ = Shell_NotifyIconW(NIM_ADD, &d);
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
    }
}
fn remove(h: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(h));
    }
}

/// Smooth again, in place of this icon.
fn back(h: HWND) {
    if GONE.swap(true, Relaxed) {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).creation_flags((CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS).0).spawn();
    }
    end(h);
}
fn end(h: HWND) {
    remove(h);
    unsafe { PostQuitMessage(0) };
}

/// Windows 11 puts new icons behind the arrow. This one is there to be clicked, so it asks to be
/// shown, once Windows has written down that it exists. `None` until then; whether it changed.
fn promote() -> Option<bool> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.to_string_lossy().to_lowercase();
    for key in util::reg_keys(HKEY_CURRENT_USER, ICONS) {
        let path = format!(r"{ICONS}\{key}");
        let Some(p) = util::reg_text(HKEY_CURRENT_USER, &path, "ExecutablePath") else { continue };
        let p = p.to_lowercase();
        // Known folders are written as their id: {374DE290-…}\Smooth\smooth.exe.
        let same = match p.strip_prefix('{').and_then(|r| r.split_once('}')) {
            Some((_, rest)) => !rest.is_empty() && exe.ends_with(rest),
            None => p == exe,
        };
        if same {
            if util::reg_u32(HKEY_CURRENT_USER, &path, "IsPromoted") == Some(1) {
                return Some(false);
            }
            let one = 1u32;
            let set = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(path), w!("IsPromoted"), REG_DWORD.0, Some(&one as *const u32 as _), 4) };
            return Some(set.is_ok());
        }
    }
    None
}

fn menu(h: HWND, x: i32, y: i32) {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(m, MF_STRING, BACK, &HSTRING::from(tr("Back to Glide Island")));
        let _ = AppendMenuW(m, MF_STRING, HIDE, &HSTRING::from(tr("Hide this icon")));
        let _ = SetMenuDefaultItem(m, BACK as u32, 0);
        // Without this the menu would not close when clicking elsewhere.
        let _ = SetForegroundWindow(h);
        let _ = TrackPopupMenu(m, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, x, y, None, h, None);
        let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
    }
}

fn taskbar_created() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            CALLBACK => match (l.0 & 0xffff) as u32 {
                NIN_SELECT | NIN_KEYSELECT => back(h),
                WM_CONTEXTMENU => menu(h, (w.0 & 0xffff) as i16 as i32, (w.0 >> 16 & 0xffff) as i16 as i32),
                _ => {}
            },
            WM_TIMER if w.0 == LOOK => {
                if guard::running() {
                    end(h);
                }
            }
            WM_TIMER if w.0 == PROMOTE => {
                let done = promote();
                if done.is_some() || TRIES.fetch_add(1, Relaxed) > 8 {
                    let _ = KillTimer(Some(h), PROMOTE);
                }
                if done == Some(true) {
                    // Shown again, so that Windows reads the new setting.
                    remove(h);
                    add(h);
                }
            }
            WM_COMMAND if w.0 & 0xffff == BACK => back(h),
            WM_COMMAND if w.0 & 0xffff == HIDE => end(h),
            _ if m == taskbar_created() => add(h),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
