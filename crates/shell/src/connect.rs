//! Getting a key from IQAir: a window on its website, or the browser, and the key picked up when
//! the person copies it there. The window is a process of its own, so that nothing of a browser is
//! loaded into the shell. It is private: what was typed into the website is gone with it.
use crate::jobs::{Link, Msg};
use smooth_core::config::{Config, Maps};
use smooth_core::feeds::{self, AirTrouble, Town};
use smooth_core::i18n::{self, tr};
use smooth_platform::{self as os, util, wins};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::SetWindowTheme;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The website sends whoever is not signed in to its own login first.
const PAGE: &str = "https://dashboard.iqair.com/personal/api-keys";
const CLASS: PCWSTR = w!("SmoothConnect");
const FOLDER: &str = "iqair-";
/// The same for the maps: windows of other kinds, each with its own folders.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Map {
    Air,
    Rain,
    /// Streets and places, of Yandex or Google.
    Places,
}
impl Map {
    fn class(self) -> PCWSTR {
        match self {
            Map::Air => w!("SmoothAirMap"),
            Map::Rain => w!("SmoothRainMap"),
            Map::Places => w!("SmoothMaps"),
        }
    }
    fn folder(self) -> &'static str {
        match self {
            Map::Air => "airmap-",
            Map::Rain => "rainmap-",
            Map::Places => "maps-",
        }
    }
    fn option(self) -> &'static str {
        match self {
            Map::Air => "--air-map",
            Map::Rain => "--rain-map",
            Map::Places => "--maps",
        }
    }
    /// The name of the window, and the two lines over the website.
    fn says(self) -> [&'static str; 3] {
        match self {
            Map::Air => [tr("Map of the air"), tr("Stations and pollution around your town"), tr("This is IQAir's website. Nothing of it is kept once you close the window.")],
            Map::Rain => [tr("Rain map"), tr("Rain and snow around your town, now and in the coming days"), tr("This is Windy's website. Nothing of it is kept once you close the window.")],
            Map::Places => [tr("Maps"), tr("Places, addresses and routes"), tr("This is the website of the maps. Nothing of it is kept once you close the window.")],
        }
    }
    /// About a kilometre is as exact as a town needs to be.
    fn page(self, town: Option<&Town>, cfg: Maps, find: &str) -> String {
        match (self, town) {
            (Map::Places, t) => cfg.url(find, t.map(|t| (t.lat, t.lon))),
            (Map::Air, None) => "https://www.iqair.com/air-quality-map".into(),
            (Map::Air, Some(t)) => format!("https://www.iqair.com/air-quality-map?lat={:.2}&lng={:.2}&zoomLevel=10", t.lat, t.lon),
            (Map::Rain, t) => {
                let at = t.map_or("&zoom=3".into(), |t| format!("&zoom=7&marker=true&lat={:.2}&lon={:.2}", t.lat, t.lon));
                format!("https://embed.windy.com/embed.html?type=map&location=coordinates&metricRain=mm&metricWind=km%2Fh&overlay=rain&product=ecmwf&level=surface{at}")
            }
        }
    }
}
/// The window ended because the person would rather use the browser, or because it could not open.
const BROWSER: i32 = 2;
/// How long a copied key is waited for.
const WAIT: Duration = Duration::from_secs(15 * 60);
const BUTTON: usize = 1;
/// Above the website, at 96 dpi.
const HEAD: i32 = 64;

/// The one being waited for: a later request takes over from an earlier one.
static TURN: AtomicU32 = AtomicU32::new(0);

/// Opens the website, in a window or in the browser, and waits for a key to be copied from it.
pub fn begin(link: &Link, town: Option<&Town>, window: bool) {
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    let (link, at) = (link.clone(), town.map(|t| (t.lat, t.lon)));
    util::thread("connect", move || {
        let mut seen = unsafe { GetClipboardSequenceNumber() };
        let mut child = if window { start() } else { None };
        if child.is_none() {
            util::open(PAGE);
        }
        let from = Instant::now();
        while TURN.load(SeqCst) == turn && from.elapsed() < WAIT {
            std::thread::sleep(Duration::from_millis(250));
            if let Some(code) = child.as_mut().and_then(|c| c.try_wait().ok().flatten()) {
                if code.code() != Some(BROWSER) {
                    return;
                }
                child = None;
                util::open(PAGE);
            }
            let now = unsafe { GetClipboardSequenceNumber() };
            if now == seen {
                continue;
            }
            // While the window is there, only what is copied in it counts.
            let ours = child.as_ref().is_none_or(|c| wins::pid(util::hwnd(wins::foreground())) == c.id());
            // Someone may be holding it: looked at again in a moment.
            let Some(text) = os::clipboard::plain_text() else { continue };
            seen = now;
            let Some(key) = text.as_deref().filter(|_| ours).and_then(feeds::air_key) else { continue };
            // Other things look like a key as well. Only a refusal says that it is not one.
            if !matches!(crate::jobs::ask_air(at, &key), Err(AirTrouble::Key)) {
                link.send(Msg::AirKey(key));
                break;
            }
        }
        if let Some(c) = child {
            close(c);
        }
    });
}

/// A map around the town, in a window; one that is open already comes to the front.
pub fn map(map: Map, town: Option<&Town>) {
    window_of(map, map.page(town, Maps::Yandex, ""), String::new());
}
/// The maps, at what is looked for there.
pub fn places(page: String, find: &str) {
    window_of(Map::Places, page, find.into());
}
fn window_of(map: Map, page: String, find: String) {
    util::thread("map", move || unsafe {
        let open = FindWindowW(map.class(), None).ok();
        // Something else to look for needs a new page.
        if let Some(h) = open.filter(|_| !find.is_empty()) {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        } else if let Some(h) = open {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
            return;
        }
        let child = std::env::current_exe().ok().and_then(|e| {
            let mut c = Command::new(e);
            c.arg(map.option());
            if !find.is_empty() {
                c.arg(&find);
            }
            c.spawn().ok()
        });
        if let Some(c) = &child {
            // It may come to the front, as we were just clicked.
            let _ = AllowSetForegroundWindow(c.id());
        }
        if child.and_then(|mut c| c.wait().ok()).and_then(|c| c.code()) != Some(0) {
            util::open(&page);
        }
    });
}

fn start() -> Option<Child> {
    Command::new(std::env::current_exe().ok()?).arg("--iqair").spawn().ok()
}

fn close(mut c: Child) {
    unsafe {
        let mut h = HWND::default();
        while let Ok(next) = FindWindowExW(None, Some(h), CLASS, None) {
            if wins::pid(next) == c.id() {
                let _ = PostMessageW(Some(next), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            h = next;
        }
    }
    let _ = c.wait();
}

struct Page {
    controller: ICoreWebView2Controller,
    // Dropped after the controller.
    _view: ICoreWebView2,
}
thread_local! {
    static WEB: RefCell<Option<Page>> = const { RefCell::new(None) };
    /// The map and its page, in its process; nothing in that of the key.
    static MAP: RefCell<Option<(Map, String)>> = const { RefCell::new(None) };
    static LOOK: RefCell<(bool, HFONT, HWND)> = RefCell::new((false, HFONT::default(), HWND::default()));
}

/// The window with a map, until it is closed.
pub fn run_map(map: Map, find: &str) -> i32 {
    let cfg = Config::load(&util::data_dir().join("config.toml"));
    MAP.with(|m| *m.borrow_mut() = Some((map, map.page(cfg.weather.town.as_ref(), cfg.search.maps, find))));
    run()
}
fn mapping() -> Option<Map> {
    MAP.with(|m| m.borrow().as_ref().map(|m| m.0))
}
/// The window, until it is closed. The result is what the process ends with.
pub fn run() -> i32 {
    let data = util::data_dir();
    let cfg = Config::load(&data.join("config.toml"));
    i18n::set_lang(cfg.general.language.id(util::system_look().lang));
    let prefix = mapping().map_or(FOLDER, Map::folder);
    sweep(&data, prefix);
    let folder = data.join(format!("{prefix}{}", std::process::id()));
    let code = window(&folder).unwrap_or(BROWSER);
    WEB.with(|w| w.take());
    // The browser behind the window lets go of its files a moment after it.
    for _ in 0..50 {
        if !folder.exists() || std::fs::remove_dir_all(&folder).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    code
}

/// What an earlier window could not take away, for example because the PC was turned off.
fn sweep(data: &Path, prefix: &str) {
    let old = |p: &PathBuf| p.is_dir() && p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix(prefix)).is_some_and(|n| n.parse::<u32>().is_ok());
    for p in std::fs::read_dir(data).into_iter().flatten().flatten().map(|e| e.path()).filter(old) {
        let _ = std::fs::remove_dir_all(p);
    }
}

fn window(folder: &Path) -> Result<i32> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hi = GetModuleHandleW(None)?;
        let (class, name) = mapping().map_or((CLASS, tr("Connect IQAir")), |m| (m.class(), m.says()[0]));
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: hi.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(hi.into()), PCWSTR(1 as _)).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(WS_EX_APPWINDOW, class, &HSTRING::from(name), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 0, 0, 0, 0, None, None, Some(hi.into()), None)?;
        let dark = util::system_look().dark;
        let on = BOOL::from(dark);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as _, 4);
        let b = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            &HSTRING::from(tr("Open in the browser")),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            0,
            0,
            0,
            0,
            Some(h),
            Some(HMENU(BUTTON as _)),
            Some(hi.into()),
            None,
        )?;
        if dark {
            let _ = SetWindowTheme(b, w!("DarkMode_Explorer"), None);
        }
        LOOK.with(|l| *l.borrow_mut() = (dark, HFONT::default(), b));
        // In the middle of the screen the pointer is on, as large as fits.
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
        let r = mi.rcWork;
        SetWindowPos(h, None, r.left, r.top, 100, 100, SWP_NOZORDER | SWP_NOACTIVATE)?;
        font(h);
        let (cw, ch) = (px(h, 1240).min(r.right - r.left), px(h, 880).min(r.bottom - r.top));
        SetWindowPos(h, None, (r.left + r.right - cw) / 2, (r.top + r.bottom - ch) / 2, cw, ch, SWP_NOZORDER)?;
        let _ = ShowWindow(h, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(h);

        let page = page(h, folder)?;
        // It may have been closed while the website was being prepared.
        if !IsWindow(Some(h)).as_bool() {
            let _ = page.controller.Close();
            return Ok(0);
        }
        WEB.with(|w| *w.borrow_mut() = Some(page));
        lay(h);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        Ok(m.wParam.0 as i32)
    }
}

fn page(h: HWND, folder: &Path) -> Result<Page> {
    let failed = |_| Error::from(E_FAIL);
    unsafe {
        let (tx, rx) = channel();
        let folder = HSTRING::from(folder.as_os_str());
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |done| CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, None, &done).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |r, env| {
                r?;
                let _ = tx.send(env);
                Ok(())
            }),
        )
        .map_err(failed)?;
        // One that cannot be private is not used at all.
        let env: ICoreWebView2Environment10 = rx.recv().ok().flatten().ok_or(E_FAIL)?.cast()?;
        let options = env.CreateCoreWebView2ControllerOptions()?;
        options.SetIsInPrivateModeEnabled(true)?;
        let (tx, rx) = channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |done| env.CreateCoreWebView2ControllerWithOptions(h, &options, &done).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |r, c| {
                r?;
                let _ = tx.send(c);
                Ok(())
            }),
        )
        .map_err(failed)?;
        let controller = rx.recv().ok().flatten().ok_or(E_FAIL)?;
        let view = controller.CoreWebView2()?;
        let s = view.Settings()?;
        s.SetAreDevToolsEnabled(false)?;
        s.SetIsStatusBarEnabled(false)?;
        if let Ok(s) = s.cast::<ICoreWebView2Settings4>() {
            s.SetIsPasswordAutosaveEnabled(false)?;
            s.SetIsGeneralAutofillEnabled(false)?;
        }
        let to = MAP.with(|m| m.borrow().as_ref().map(|m| m.1.clone())).unwrap_or(PAGE.into());
        view.Navigate(&HSTRING::from(to))?;
        Ok(Page { controller, _view: view })
    }
}

fn px(h: HWND, n: i32) -> i32 {
    n * unsafe { GetDpiForWindow(h) }.max(96) as i32 / 96
}
fn font(h: HWND) {
    unsafe {
        let f = CreateFontW(-px(h, 14), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let (old, b) = LOOK.with(|l| {
            let mut l = l.borrow_mut();
            (std::mem::replace(&mut l.1, f), l.2)
        });
        SendMessageW(b, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
        if !old.is_invalid() {
            let _ = DeleteObject(old.into());
        }
    }
}
/// The width of the button, which holds a translated text.
fn button_width(h: HWND) -> i32 {
    unsafe {
        let dc = GetDC(Some(h));
        let old = SelectObject(dc, LOOK.with(|l| l.borrow().1).into());
        let t: Vec<u16> = tr("Open in the browser").encode_utf16().collect();
        let mut s = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &t, &mut s);
        SelectObject(dc, old);
        ReleaseDC(Some(h), dc);
        s.cx + px(h, 32)
    }
}
fn lay(h: HWND) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let b = LOOK.with(|l| l.borrow().2);
        let w = button_width(h);
        let _ = MoveWindow(b, r.right - w - px(h, 16), px(h, 16), w, px(h, 32), true);
        r.top = px(h, HEAD).min(r.bottom);
        let c = WEB.with(|w| w.borrow().as_ref().map(|p| p.controller.clone()));
        if let Some(c) = c {
            let _ = c.SetBounds(r);
        }
        let _ = InvalidateRect(Some(h), None, true);
    }
}
fn paint(h: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(h, &mut ps);
        let (dark, font, _) = LOOK.with(|l| *l.borrow());
        let (back, ink, faint) = if dark { (0x202020, 0xffffff, 0xb8b8b8) } else { (0xf3f3f3, 0x1a1a1a, 0x5c5c5c) };
        let brush = CreateSolidBrush(COLORREF(back));
        FillRect(dc, &ps.rcPaint, brush);
        let _ = DeleteObject(brush.into());
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let right = r.right - button_width(h) - px(h, 32);
        let lines = if let Some(m) = mapping() {
            [(m.says()[1], 11, ink), (m.says()[2], 32, faint)]
        } else {
            [
                (tr("Sign in to IQAir and copy your key: Glide Island picks it up by itself"), 11, ink),
                (tr("This is IQAir's website. Glide Island neither reads nor keeps your password, and the sign-in is forgotten once you close the window."), 32, faint),
            ]
        };
        for (text, y, col) in lines {
            SetTextColor(dc, COLORREF(col));
            let mut t: Vec<u16> = text.encode_utf16().collect();
            let mut at = RECT { left: px(h, 16), top: px(h, y), right, bottom: px(h, y + 22) };
            DrawTextW(dc, &mut t, &mut at, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
        SelectObject(dc, old);
        let _ = EndPaint(h, &ps);
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => paint(h),
            WM_ERASEBKGND => return LRESULT(1),
            WM_SIZE => lay(h),
            WM_MOVE => {
                if let Some(c) = WEB.with(|w| w.borrow().as_ref().map(|p| p.controller.clone())) {
                    let _ = c.NotifyParentWindowPositionChanged();
                }
            }
            WM_DPICHANGED => {
                font(h);
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            WM_COMMAND if w.0 & 0xffff == BUTTON => {
                SetWindowLongPtrW(h, GWLP_USERDATA, BROWSER as isize);
                let _ = DestroyWindow(h);
            }
            WM_DESTROY => {
                if let Some(p) = WEB.with(|w| w.borrow_mut().take()) {
                    let _ = p.controller.Close();
                }
                PostQuitMessage(GetWindowLongPtrW(h, GWLP_USERDATA) as i32);
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
