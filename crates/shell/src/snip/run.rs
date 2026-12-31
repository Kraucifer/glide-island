//! The windows of the screenshot tool, and what it does outside of them: the clipboard, files, the browser.
use super::*;
use crate::app;
use smooth_compose::{Canvas, Gfx};
use smooth_core::color::{readable, rgb, Color};
use smooth_core::config::{Config, Theme};
use smooth_core::i18n::{self, tr};
use smooth_core::store;
use smooth_platform::util::{self, hwnd, id, Monitor};
use smooth_platform::{clipboard, image, ocr, web, wins};
use std::cell::Cell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("SmoothSnip");
const EDITOR: PCWSTR = w!("SmoothSnipEditor");
/// The smallest the editor gets, in units: all its panels fit.
const LEAST: (f32, f32) = (690.0, 420.0);
/// The reading is done.
const READ: u32 = WM_APP + 1;
/// The words of the whole picture are there.
const SCANNED: u32 = WM_APP + 3;
/// Yandex has the picture, or does not want it.
const SENT: u32 = WM_APP + 2;
/// The colour of the interface, from the program that starts this one: it may come from the wallpaper.
const ACCENT: &str = "SMOOTH_ACCENT";
/// What the bar has on the screens, front to back: all of it is in one window as large as the screen.
const PLACES: &str = "SMOOTH_PLACES";
/// Pages for the browser that hand a picture to a search.
const SEEK: &str = "smooth-search-";
/// Searches look at no more than this, along the longer side.
const ENOUGH: u32 = 1600;

/// Open the tool from the bar, over the screen or for a picture in a file.
pub fn start(accent: Color, picture: Option<&str>, places: &[Rect]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    // It has to come to the front, and only who is there may let it.
    wins::let_forward();
    std::process::Command::new(exe).arg("--snip").args(picture).env(ACCENT, accent.hex()).env(PLACES, told(places)).spawn().is_ok()
}

fn told(places: &[Rect]) -> String {
    places.iter().map(|r| format!("{} {} {} {}", r.x, r.y, r.w, r.h)).collect::<Vec<_>>().join(";")
}
fn places(s: &str) -> Vec<Rect> {
    let one = |t: &str| {
        let v: Vec<f32> = t.split(' ').filter_map(|n| n.parse().ok()).filter(|n: &f32| n.is_finite()).collect();
        matches!(v[..], [_, _, w, h] if w > 0.0 && h > 0.0).then(|| rect(v[0], v[1], v[2], v[3]))
    };
    s.split(';').filter_map(one).collect()
}

thread_local! {
    static QUEUE: RefCell<VecDeque<(HWND, u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) };
    static CURSOR: Cell<PCWSTR> = const { Cell::new(IDC_CROSS) };
    /// Here, so that the editor can be painted while Windows is busy with one of its edges being dragged. Nothing may
    /// hold on to it while messages are handed out.
    static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) };
}
fn show_cursor() {
    unsafe {
        if let Ok(c) = LoadCursorW(None, CURSOR.get()) {
            SetCursor(Some(c));
        }
    }
}
fn is_editor(h: HWND) -> bool {
    unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) == 1 }
}
/// How large the editor is on the outside, in pixels, with that much room inside, in units.
fn outer(w: f32, h: f32, dpi: u32) -> (i32, i32) {
    let k = dpi as f32 / 96.0;
    let mut r = RECT { left: 0, top: 0, right: (w * k).ceil() as i32, bottom: (h * k).ceil() as i32 };
    let _ = unsafe { AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WS_EX_APPWINDOW, dpi) };
    (r.right - r.left, r.bottom - r.top)
}
/// Only writes down what happened, so that nothing is called in the middle of something else.
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_SETCURSOR if l.0 as u32 & 0xffff == HTCLIENT => {
                show_cursor();
                return LRESULT(1);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_SIZE if is_editor(h) => {
                DESK.with(|d| {
                    if let Ok(Some(d)) = d.try_borrow_mut().as_deref_mut().map(Option::as_mut) {
                        let _ = d.sized();
                    }
                });
                return LRESULT(0);
            }
            WM_DPICHANGED if is_editor(h) => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return LRESULT(0);
            }
            WM_GETMINMAXINFO if is_editor(h) => {
                let (w, hh) = outer(LEAST.0, LEAST.1, GetDpiForWindow(h));
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: w, y: hh };
                return LRESULT(0);
            }
            WM_PAINT => {
                let _ = ValidateRect(Some(h), None);
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_KEYDOWN | WM_KEYUP | WM_CHAR | WM_TIMER | WM_CLOSE | WM_DISPLAYCHANGE
            | WM_CAPTURECHANGED | READ | SCANNED | SENT | WM_SYSKEYDOWN | WM_SYSKEYUP => {
                QUEUE.with_borrow_mut(|q| {
                    if m == WM_MOUSEMOVE && q.back().is_some_and(|b| b.0 == h && b.1 == m) {
                        q.pop_back();
                    }
                    q.push_back((h, m, w, l));
                });
                // Alt by itself would open the menu of the window, which would take the next key.
                if !matches!(m, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP) || w.0 == VK_MENU.0 as usize {
                    return LRESULT(0);
                }
            }
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}

/// The screen as it is, without the pointer.
fn capture(m: &Monitor) -> Result<Pixels> {
    let (w, h, bgra) = smooth_compose::screen::snapshot((m.x, m.y, m.w, m.h))?;
    let mut p = Pixels { w, h, bgra };
    p.bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|q| q[3] = 255);
    Ok(p)
}
/// The screen and the same out of focus.
type Shot = (Pixels, Pixels);
fn frost(p: &Pixels) -> Pixels {
    let mut f = p.shrink(p.w / 10, p.h / 10);
    f.blur(5);
    f
}
fn bitmap(p: Pixels) -> Rc<Bitmap> {
    Bitmap::new(p.w, p.h, p.bgra)
}
fn page(m: &Monitor, (desk, frost): Shot, windows: &[Rect]) -> Page {
    let (w, h) = (m.w as f32 / m.scale, m.h as f32 / m.scale);
    let (desk, frost) = (bitmap(desk), bitmap(frost));
    let own = rect(m.x as f32, m.y as f32, m.w as f32, m.h as f32);
    let windows = windows.iter().filter(|r| r.x < own.right() && r.right() > own.x && r.y < own.bottom() && r.bottom() > own.y).map(|r| r.offset(-own.x, -own.y)).collect();
    Page { w, h, scale: m.scale, pic: desk.clone(), desk, frost, file: false, dense: m.scale, k: 1.0 / m.scale, origin: (0.0, 0.0), windows }
}

fn palette(cfg: &Config, sys: &util::SystemLook) -> Palette {
    let dark = match cfg.look.theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::Auto => sys.dark,
    };
    let own = match cfg.look.accent.as_str() {
        "windows" => sys.accent.map(|c| readable(rgb(c))),
        c => Color::parse(c),
    };
    let told = std::env::var(ACCENT).ok().and_then(|c| Color::parse(&c));
    Palette::new(dark, own.or(told).unwrap_or(rgb(0x7aa2f7)), cfg.look.tint)
}

struct Window {
    h: HWND,
    canvas: Canvas,
}

/// The editor, in the middle of that screen, not shown yet: as large as the picture needs, if there is room.
fn editor(gfx: &Rc<Gfx>, pal: Palette, kit: Kit, pic: Pixels, m: &Monitor) -> Result<(Snip, Window)> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = LoadIconW(Some(hi), PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi, hIcon: icon, lpszClassName: EDITOR, ..Default::default() });
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(HMONITOR(m.id as _), &mut mi);
        let work = mi.rcWork;
        let (ww, wh) = (work.right - work.left, work.bottom - work.top);
        let room = |v: u32| v as f32 / m.scale;
        let (w, h) = outer((room(pic.w) + 2.0 * SIDE).max(LEAST.0), (room(pic.h) + SIDE + look::FOOT).max(LEAST.1), (m.scale * 96.0).round() as u32);
        let (w, h) = (w.min(ww * 9 / 10), h.min(wh * 9 / 10));
        let h = CreateWindowExW(WS_EX_APPWINDOW, EDITOR, &HSTRING::from(tr("Screenshot")), WS_OVERLAPPEDWINDOW, work.left + (ww - w) / 2, work.top + (wh - h) / 2, w, h, None, None, Some(hi), None)?;
        SetWindowLongPtrW(h, GWLP_USERDATA, 1);
        // The title bar is of one piece with the rest.
        let (dark, c) = (BOOL::from(pal.dark), pal.solid);
        let q = |v: f32| (v * 255.0).round() as u32;
        let c = q(c.b) << 16 | q(c.g) << 8 | q(c.r);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, &c as *const _ as _, 4);
        let (cw, ch) = inside(h);
        let mut page = Page::editor(bitmap(pic), pal.solid, m.scale);
        page.fit(cw.max(1), ch.max(1), m.scale);
        let canvas = Canvas::new(gfx, id(h), cw.max(1), ch.max(1))?;
        let mut s = Snip::new(gfx.shared.clone(), pal, vec![page], kit);
        s.jobs.push(Job::Scan(s.page().room()));
        Ok((s, Window { h, canvas }))
    }
}
fn inside(h: HWND) -> (u32, u32) {
    let mut r = RECT::default();
    let _ = unsafe { GetClientRect(h, &mut r) };
    (r.right as u32, r.bottom as u32)
}
/// Only one screenshot is taken at a time; editors there can be many.
struct One(HANDLE);
impl Drop for One {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Take a screenshot, or draw on the picture in a file. Comes back when it is done with.
pub fn run(picture: Option<&str>) -> Result<()> {
    unsafe {
        let one = match picture {
            Some(_) => None,
            None => {
                let h = CreateMutexW(None, true, w!("SmoothSnipOpen"))?;
                let there = GetLastError() == ERROR_ALREADY_EXISTS;
                let one = One(h);
                if there {
                    return Ok(());
                }
                Some(one)
            }
        };
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let monitors = util::monitors();
        // All screens at the same moment, before anything of ours is on them.
        let shots: Vec<Receiver<Result<Shot>>> = monitors
            .iter()
            .filter(|_| picture.is_none())
            .cloned()
            .map(|m| {
                let (tx, rx) = channel();
                util::thread("capture", move || {
                    let _ = tx.send(capture(&m).or_else(|_| image::screen(m.x, m.y, m.w, m.h).ok_or(Error::from(E_FAIL))).map(|p| (frost(&p), p)).map(|(f, p)| (p, f)));
                });
                rx
            })
            .collect();
        let mut frames = std::env::var(PLACES).map(|s| places(&s)).unwrap_or_default();
        frames.extend(wins::frames());
        let picture = picture.map(|p| image::load(p, 16_000)).transpose()?;
        clean();
        let sys = util::system_look();
        let cfg = Config::load(&app::file("config.toml"));
        i18n::set_lang(cfg.general.language.id(sys.lang));
        smooth_compose::painter::set_round(cfg.look.round());
        let gfx = Gfx::on_card()?;
        gfx.shared.set_family(&cfg.look.font);
        let pal = palette(&cfg, &sys);
        let kit: Kit = store::load(&app::file("snip.json"));
        let (x, y) = util::cursor();
        let here = util::monitor_at(x, y);
        let on = monitors.iter().position(|m| m.id == here).unwrap_or(0);

        let mut windows = vec![];
        let mut s;
        if let Some(pic) = picture {
            let w;
            (s, w) = editor(&gfx, pal, kit.clone(), pic, monitors.get(on).ok_or(E_FAIL)?)?;
            windows.push(w);
        } else {
            let mut pages = vec![];
            for (m, shot) in monitors.iter().zip(shots) {
                pages.push(page(m, shot.recv().map_err(|_| Error::from(E_FAIL))??, &frames));
            }
            s = Snip::new(gfx.shared.clone(), pal, pages, kit.clone());
            (s.on, s.window) = (on, cfg.general.snip_window);
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: CLASS, ..Default::default() });
            for m in &monitors {
                let title = HSTRING::from(tr("Screenshot"));
                let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, CLASS, &title, WS_POPUP, m.x, m.y, m.w, m.h, None, None, Some(hi), None)?;
                windows.push(Window { h, canvas: Canvas::new(&gfx, id(h), m.w as u32, m.h as u32)? });
            }
            let m = &monitors[on];
            s.moved(on, ((x - m.x) as f32 / m.scale, (y - m.y) as f32 / m.scale), false);
        }
        let d = Desk { gfx, windows, s, monitors, one, kept: kit, read: None, scan: None, sent: None, high: 0, until: None, linger: None };
        d.show()?;
        DESK.set(Some(d));
        let done = stay();
        let Some(mut d) = DESK.take() else { return done };
        // Closed for good, not only out of sight: a window that is merely hidden can stay on a taskbar.
        for w in std::mem::take(&mut d.windows) {
            drop(w.canvas);
            let _ = DestroyWindow(w.h);
        }
        d.keep();
        if let Some((page, given)) = d.linger.take() {
            // The browser is still to read the page; the next screenshot need not wait for that.
            drop(d);
            std::thread::sleep(Duration::from_secs(30).saturating_sub(given.elapsed()));
            let _ = std::fs::remove_file(page);
        }
        done
    }
}
fn stay() -> Result<()> {
    unsafe {
        let mut m = MSG::default();
        loop {
            if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                return Ok(());
            }
            loop {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
                if !PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    break;
                }
            }
            if DESK.with_borrow_mut(|d| d.as_mut().map_or(Ok(true), Desk::go_on))? {
                return Ok(());
            }
        }
    }
}

struct Desk {
    gfx: Rc<Gfx>,
    windows: Vec<Window>,
    s: Snip,
    /// The screens, in the order of the pages while there is no editor.
    monitors: Vec<Monitor>,
    one: Option<One>,
    /// The settings of the tools as they are in the file.
    kept: Kit,
    read: Option<Receiver<Vec<Word>>>,
    scan: Option<Receiver<Vec<Word>>>,
    /// The address of what was found.
    sent: Option<Receiver<Option<String>>>,
    /// The first half of a character that comes in two.
    high: u16,
    /// When a last word has been read and the window can go, or in the editor the word.
    until: Option<Instant>,
    /// The page that was given to the browser, and when.
    linger: Option<(PathBuf, Instant)>,
}

impl Desk {
    fn show(&self) -> Result<()> {
        self.paint()?;
        unsafe {
            for w in &self.windows {
                if self.editor() {
                    let _ = ShowWindow(w.h, SW_SHOWNORMAL);
                } else {
                    // Over all that came to the front since the screen was taken.
                    let _ = SetWindowPos(w.h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
            }
            let front = self.windows[self.s.on].h;
            wins::front(id(front));
            SetTimer(Some(front), 1, 530, None);
        }
        Ok(())
    }
    fn paint(&self) -> Result<()> {
        for (n, w) in self.windows.iter().enumerate() {
            w.canvas.paint(self.s.pages[n].scale, |p| self.s.paint(p, n))?;
        }
        Ok(())
    }
    fn editor(&self) -> bool {
        self.s.page().file
    }
    /// The editor may have another size.
    fn sized(&mut self) -> Result<()> {
        let w = &self.windows[0];
        let (cw, ch) = inside(w.h);
        // There is nothing of it while it is minimised.
        if cw == 0 || ch == 0 {
            return Ok(());
        }
        w.canvas.resize(cw, ch)?;
        self.s.pages[0].fit(cw, ch, unsafe { GetDpiForWindow(w.h) } as f32 / 96.0);
        self.paint()
    }
    fn keep(&mut self) {
        if self.s.kit != self.kept && store::save(&app::file("snip.json"), &self.s.kit).is_ok() {
            self.kept = self.s.kit.clone();
        }
    }
    /// See to all that has happened; `true` when there is nothing left to do.
    fn go_on(&mut self) -> Result<bool> {
        let mut any = false;
        while let Some((h, m, w, l)) = QUEUE.with_borrow_mut(|q| q.pop_front()) {
            any |= self.message(h, m, w, l);
            for j in std::mem::take(&mut self.s.jobs) {
                any = true;
                if self.job(j) {
                    return Ok(true);
                }
            }
        }
        if self.until.is_some_and(|u| u <= Instant::now()) {
            if !self.editor() {
                return Ok(true);
            }
            (self.until, self.s.note, self.s.passing, any) = (None, None, false, true);
            let _ = unsafe { KillTimer(Some(self.windows[0].h), 2) };
        }
        if any {
            self.point_out();
            if matches!(self.s.grab, Grab::None) {
                self.keep();
            }
            if self.editor() {
                self.sized()?
            } else {
                self.paint()?
            }
        }
        Ok(false)
    }
    /// What was chosen leaves the screen for a window of its own.
    fn open(&mut self, r: Rect) -> Result<()> {
        let pic = crop(&self.s.page().pic, r);
        // As it was chosen it can be pasted at once; what is drawn on it is only copied with the button.
        let copy = image::png(&pic);
        let (s, w) = editor(&self.gfx, self.s.pal, self.s.kit.clone(), pic, &self.monitors[self.s.on])?;
        let old = std::mem::replace(&mut self.windows, vec![w]);
        self.s = s;
        self.show()?;
        // The window it was chosen in goes away: the new one owns what is copied.
        if copy.is_ok_and(|b| clipboard::write_shot(id(self.windows[0].h), b)) {
            (self.s.note, self.s.passing) = (Some(tr("Copied").into()), true);
            self.end_in(700);
            self.paint()?;
        }
        for w in old {
            drop(w.canvas);
            let _ = unsafe { DestroyWindow(w.h) };
        }
        // The next screenshot can be taken while this one is worked on.
        self.one = None;
        Ok(())
    }
    /// It is done: the screen is free again, and the editor says so.
    fn done(&mut self, say: String) -> bool {
        if self.editor() {
            self.s.note = Some(say);
            self.end_in(900);
        }
        !self.editor()
    }
    /// Whether anything looks different now.
    fn message(&mut self, h: HWND, m: u32, w: WPARAM, l: LPARAM) -> bool {
        let Some(n) = self.windows.iter().position(|w| w.h == h) else { return false };
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let (ctrl, shift) = (held(VK_CONTROL), held(VK_SHIFT));
        let scale = self.s.pages[n].scale;
        let at = ((l.0 & 0xffff) as i16 as f32 / scale, (l.0 >> 16 & 0xffff) as i16 as f32 / scale);
        let s = &mut self.s;
        match m {
            WM_SYSKEYDOWN | WM_SYSKEYUP | WM_KEYUP if w.0 == VK_MENU.0 as usize => {}
            WM_MOUSEMOVE => s.moved(n, at, shift),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                unsafe { SetCapture(h) };
                s.pressed(n, at, shift, m == WM_LBUTTONDBLCLK);
            }
            WM_LBUTTONUP => {
                s.moved(n, at, shift);
                s.released();
                let _ = unsafe { ReleaseCapture() };
            }
            // Something else took the mouse in the middle of a drag.
            WM_CAPTURECHANGED if !matches!(s.grab, Grab::None) => s.released(),
            WM_RBUTTONUP => s.explain(),
            WM_MOUSEWHEEL => s.wheel((w.0 >> 16) as i16 > 0),
            WM_KEYDOWN => s.key(w.0 as u16, ctrl, shift),
            // Let go, it is no longer straight.
            WM_KEYUP if w.0 == VK_SHIFT.0 as usize => s.key(w.0 as u16, ctrl, shift),
            WM_CHAR => {
                let c = w.0 as u16;
                let units = match c {
                    0xD800..=0xDBFF => {
                        self.high = c;
                        return false;
                    }
                    0xDC00..=0xDFFF => vec![std::mem::take(&mut self.high), c],
                    _ => vec![c],
                };
                let t = String::from_utf16_lossy(&units);
                // Enter and Backspace have already been seen to as keys.
                if t.chars().any(char::is_control) {
                    return false;
                }
                s.type_text(&t);
            }
            WM_TIMER if w.0 == 1 => {
                s.blink ^= true;
                return s.typing.is_some();
            }
            READ => {
                if let Some(words) = self.read.take().and_then(|r| r.recv().ok()) {
                    s.read(words);
                }
            }
            SCANNED => s.scanned(self.scan.take().and_then(|r| r.recv().ok()).unwrap_or_default()),
            SENT => {
                s.note = None;
                match self.sent.take().and_then(|r| r.recv().ok()).flatten() {
                    Some(url) => {
                        wins::let_forward();
                        util::open(&url);
                        if !self.editor() {
                            self.s.jobs.push(Job::Close);
                        }
                    }
                    None => {
                        self.sorry();
                    }
                }
            }
            // The screens are no longer those in the picture.
            WM_DISPLAYCHANGE if s.page().file => return false,
            WM_CLOSE | WM_DISPLAYCHANGE => s.jobs.push(Job::Close),
            _ => return false,
        }
        true
    }
    fn point_out(&self) {
        let id = match self.s.cursor() {
            Cursor::Arrow => IDC_ARROW,
            Cursor::Hand => IDC_HAND,
            Cursor::Cross => IDC_CROSS,
            Cursor::Text => IDC_IBEAM,
            Cursor::Move => IDC_SIZEALL,
            Cursor::Edge((_, 0)) => IDC_SIZEWE,
            Cursor::Edge((0, _)) => IDC_SIZENS,
            Cursor::Edge((a, b)) if a == b => IDC_SIZENWSE,
            Cursor::Edge(_) => IDC_SIZENESW,
        };
        if CURSOR.replace(id) != id {
            show_cursor();
        }
    }

    /// Do it; `true` when the tool is no longer needed after that.
    fn job(&mut self, j: Job) -> bool {
        let owner = id(self.windows[0].h);
        match j {
            Job::Close => return true,
            Job::Copy => {
                self.s.write();
                let done = self.picture().and_then(|p| image::png(&p)).is_ok_and(|b| clipboard::write_shot(owner, b));
                return if done { self.done(tr("Copied").into()) } else { self.sorry() };
            }
            Job::CopyText(t) => {
                let done = clipboard::write(owner, &clipboard::Clip::Text(t));
                return if done { self.done(tr("Copied").into()) } else { self.sorry() };
            }
            Job::Open(r) => {
                if self.open(r).is_err() {
                    self.sorry();
                }
            }
            Job::Save => {
                self.s.write();
                let Some(path) = self.picture().ok().and_then(|p| save(&p)) else { return self.sorry() };
                self.s.note = Some(format!("{}: {}", tr("Saved"), path.file_name().unwrap_or_default().to_string_lossy()));
                self.end_in(1100);
            }
            Job::Seek(e) => {
                let Ok(png) = self.picture().and_then(|p| seen(&p)) else { return self.sorry() };
                if e == Engine::Yandex {
                    let (tx, rx) = channel();
                    self.sent = Some(rx);
                    (self.until, self.s.passing) = (None, false);
                    self.s.note = Some(tr("Sending the picture…").into());
                    util::thread("send", move || {
                        let _ = tx.send(ask_yandex(&png, i18n::code()));
                        let _ = unsafe { PostMessageW(Some(hwnd(owner)), SENT, WPARAM(0), LPARAM(0)) };
                    });
                    return false;
                }
                let page = std::env::temp_dir().join(format!("{SEEK}{}.html", std::process::id()));
                if std::fs::write(&page, seek_page(&png, i18n::code())).is_err() {
                    return self.sorry();
                }
                wins::let_forward();
                let open = util::browse(&page);
                self.linger = Some((page, Instant::now()));
                return if open { !self.editor() } else { self.sorry() };
            }
            Job::Paste => {
                if let Some(Some(t)) = clipboard::plain_text() {
                    self.s.type_text(&t);
                }
            }
            Job::Read(r) => self.read = Some(read(owner, crop(&self.s.page().pic, r), r, READ)),
            Job::Scan(r) => self.scan = Some(read(owner, crop(&self.s.page().pic, r), r, SCANNED)),
        }
        false
    }
    fn picture(&self) -> Result<Pixels> {
        let gfx = &self.gfx;
        self.s.picture(|w, h, draw| gfx.offscreen(w, h, 1.0, draw))
    }
    /// It did not work. What was drawn stays, so that it can be tried again.
    fn sorry(&mut self) -> bool {
        unsafe {
            let _ = MessageBoxW(Some(self.windows[self.s.on].h), &HSTRING::from(tr("That did not work. Please try again.")), &HSTRING::from(tr("Screenshot")), MB_ICONWARNING);
        }
        false
    }
    fn end_in(&mut self, ms: u32) {
        self.until = Some(Instant::now() + Duration::from_millis(ms as u64));
        unsafe { SetTimer(Some(self.windows[0].h), 2, ms + 10, None) };
    }
}

/// Into the folder where Windows keeps its own, under a name that is free.
/// Reads a part of the picture on a thread of its own, and tells the window with `done`.
fn read(owner: isize, part: Pixels, r: Rect, done: u32) -> Receiver<Vec<Word>> {
    let (tx, rx) = channel();
    util::thread("read", move || {
        let mut words = ocr::read(&part).unwrap_or_default();
        words.iter_mut().for_each(|w| w.at = w.at.offset(r.x, r.y));
        let _ = tx.send(words);
        let _ = unsafe { PostMessageW(Some(hwnd(owner)), done, WPARAM(0), LPARAM(0)) };
    });
    rx
}
fn save(p: &Pixels) -> Option<PathBuf> {
    let dir = util::screenshots()?;
    let name = format!("{} {}", tr("Screenshot"), smooth_core::date::stamp(util::local_now()));
    let path = (1..100).map(|n| dir.join(if n == 1 { format!("{name}.png") } else { format!("{name} ({n}).png") })).find(|p| !p.exists())?;
    image::save_png(&path, p).ok()?;
    Some(path)
}

/// The picture as a search gets it.
fn seen(p: &Pixels) -> Result<Vec<u8>> {
    let most = p.w.max(p.h);
    let less = |v: u32| (v as u64 * ENOUGH as u64 / most as u64).max(1) as u32;
    if most > ENOUGH {
        image::png(&p.shrink(less(p.w), less(p.h)))
    } else {
        image::png(p)
    }
}
/// Yandex takes the picture from us and says what it calls it; its results are a link then. The part of the address
/// after `request` asks for that answer instead of a page.
fn ask_yandex(png: &[u8], lang: &str) -> Option<String> {
    const TO: &str = "https://yandex.com/images/search?rpt=imageview&format=json&request=%7B%22blocks%22%3A%5B%7B%22block%22%3A%22b-page_type_search-by-image__link%22%7D%5D%7D";
    results(&web::send_file(TO, "upfile", "image.png", "image/png", png).ok()?, lang)
}
fn results(answer: &str, lang: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(answer).ok()?;
    let name = v["blocks"].as_array()?.iter().find_map(|b| b["params"]["cbirId"].as_str())?;
    // It becomes a part of an address: nothing but what such names are made of.
    if name.is_empty() || name.len() > 200 || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_')) {
        return None;
    }
    let name = name.replace('/', "%2F");
    let land = if lang == "ru" { "ru" } else { "com" };
    Some(format!("https://yandex.{land}/images/search?rpt=imageview&cbir_id={name}&url=https%3A%2F%2Favatars.mds.yandex.net%2Fget-images-cbir%2F{name}%2Forig"))
}
/// A page that hands the picture to Google as soon as the browser opens it: its results are only for the browser that
/// has asked.
fn seek_page(png: &[u8], lang: &str) -> String {
    format!(
        r#"<!doctype html><meta charset="utf-8"><title>{title}</title><style>body{{background:#17171b;color:#aaa;font:16px system-ui;display:grid;place-items:center;height:90vh}}</style>
<p>{title}…</p><form method="post" enctype="multipart/form-data" action="https://lens.google.com/v3/upload?ep=gsbubb&hl={lang}"><input type="file" name="encoded_image" hidden></form>
<script>const b=Uint8Array.from(atob("{data}"),c=>c.charCodeAt(0)),d=new DataTransfer(),f=document.forms[0];d.items.add(new File([b],"image.png",{{type:"image/png"}}));f[0].files=d.files;f.submit()</script>"#,
        title = tr("Search by picture"),
        data = base64(png),
    )
}
fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        for i in 0..4 {
            out.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
/// Pages that were left because the computer was switched off, or the like.
fn clean() {
    let old = |p: &Path| p.metadata().and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d > Duration::from_secs(120)));
    for f in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if name.starts_with(SEEK) && name.ends_with(".html") && old(&f.path()) {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// For looking at it without the screen: paints the tool in the state `how` over a picture file, into `out`:
/// `smooth --check-snip out.png picture.png colour ru`. With `now` as the picture it only says how long a real
/// screenshot takes, and keeps it nowhere.
pub fn check(out: &str, picture: &str, how: &str, lang: &str) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        if let Some(l) = i18n::find(lang) {
            i18n::set_lang(l);
        }
        if picture == "now" {
            for m in util::monitors() {
                let t = Instant::now();
                let p = capture(&m)?;
                let a = t.elapsed();
                frost(&p);
                println!("{}x{} in {:.0} ms, frost {:.0} ms", p.w, p.h, a.as_secs_f32() * 1e3, (t.elapsed() - a).as_secs_f32() * 1e3);
            }
            let t = Instant::now();
            Gfx::on_card()?;
            println!("graphics card in {:.0} ms", t.elapsed().as_secs_f32() * 1e3);
            return Ok(());
        }
        let desk = image::load(picture, 0)?;
        if how == "page" {
            // What the searches get. Yandex really is asked.
            println!("{:?}", ask_yandex(&seen(&desk)?, i18n::code()));
            return std::fs::write(out, seek_page(&seen(&desk)?, i18n::code())).map_err(|_| Error::from(E_FAIL));
        }
        // `big` paints twice as fine; `file-124` leaves these marks alone: the film shows them one by one.
        let big = if how.contains("big") { 2 } else { 1 };
        let scale = 1.25 * big as f32;
        let file = how.starts_with("file");
        let only: Option<String> = how.strip_prefix("file-").map(|n| n.chars().take_while(char::is_ascii_digit).collect());
        let wanted = |i: usize| only.as_ref().is_none_or(|o| o.contains(&i.to_string()));
        let size = if file { (1200 * big, 860 * big) } else { (desk.w as i32, desk.h as i32) };
        let m = Monitor { id: 1, name: String::new(), x: 0, y: 0, w: size.0, h: size.1, scale, primary: true };
        let gfx = Gfx::on_card()?;
        let window = rect(desk.w as f32 * 0.2, desk.h as f32 * 0.15, desk.w as f32 * 0.45, desk.h as f32 * 0.5);
        let light = how.contains("light");
        let pal = Palette::new(!light, rgb(0x7aa2f7), 0.7);
        let page = if file {
            let mut p = Page::editor(bitmap(desk.crop(400, 150, desk.w / 2, desk.h * 45 / 100)), pal.solid, scale);
            p.fit(m.w as u32, m.h as u32, scale);
            p
        } else {
            page(&m, (desk.clone(), frost(&desk)), &[window])
        };
        let mut s = Snip::new(gfx.shared.clone(), pal, vec![page], Kit::default());
        let (w, h) = (s.pages[0].w, s.pages[0].h);
        let at = |x: f32, y: f32| (w * x, h * y);
        let drag = |s: &mut Snip, a: Point, b: Point| {
            s.pressed(0, a, false, false);
            for i in 1..=20 {
                let t = i as f32 / 20.0;
                s.moved(0, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t + (t * 12.0).sin() * 6.0 * (1.0 - t)), false);
            }
            s.released();
        };
        s.moved(0, at(0.3, 0.3), false);
        if !how.contains("choose") {
            if !file {
                let full = how.contains("full");
                drag(&mut s, at(if full { 0.0 } else { 0.12 }, if full { 0.0 } else { 0.08 }), at(if full { 1.0 } else { 0.88 }, if full { 1.0 } else { 0.72 }));
            }
            if how.contains("marks") || file {
                for (i, t) in [Tool::Brush, Tool::Marker, Tool::Arrow, Tool::Box, Tool::Oval, Tool::Number, Tool::Blur, Tool::Line].into_iter().enumerate().filter(|m| wanted(m.0)) {
                    s.act(Do::Tool(t));
                    let (x, y) = (0.18 + 0.23 * (i % 3) as f32, 0.16 + 0.18 * (i / 3) as f32);
                    drag(&mut s, at(x, y), at(x + 0.17, y + if matches!(t, Tool::Marker | Tool::Blur) { 0.0 } else { 0.12 }));
                }
                if wanted(8) {
                    s.act(Do::Tool(Tool::Text));
                    drag(&mut s, at(0.5, 0.6), at(0.5, 0.6));
                    s.type_text(if i18n::russian() { "Смотри сюда" } else { "Look here" });
                }
            }
            for (word, d) in [
                ("brush", Do::Tool(Tool::Brush)),
                ("blur", Do::Tool(Tool::Blur)),
                ("box", Do::Tool(Tool::Box)),
                ("colour", Do::Pop(Pop::Color)),
                ("seek", Do::Pop(Pop::Seek)),
                ("layers", Do::Pop(Pop::Layers)),
                ("layer3", Do::Layer(3)),
            ] {
                if how.contains(word) {
                    s.act(d);
                }
            }
            if how.contains("read") || how.contains("pick") {
                s.act(Do::Read);
                let r = whole(s.frame.unwrap_or_default(), s.page().room());
                let part = crop(&s.page().pic, r);
                let (tx, rx) = channel();
                util::thread("read", move || drop(tx.send(ocr::read(&part))));
                let mut words = rx.recv().map_err(|_| Error::from(E_FAIL))??;
                words.iter_mut().for_each(|w| w.at = w.at.offset(r.x, r.y));
                if how.contains("pick") {
                    // Text chosen with the mouse, without the button.
                    s.act(Do::Tool(Tool::Move));
                    // `letters`: from a quarter of the one word to three quarters of the other.
                    let r = |i: usize, side: f32| {
                        let r = s.page().to_page(words[i].at);
                        (r.cx() + if how.contains("letters") { side * r.w / 4.0 } else { side * (r.w / 2.0 - 1.0) }, r.cy())
                    };
                    // `words-Paid-Sent`: from the one to the other, for the film.
                    let find = |n: usize| how.split("words-").nth(1).and_then(|h| h.split(',').next()?.split('-').nth(n)).and_then(|t| words.iter().position(|w| w.text == t));
                    let (a, b) = (find(0).unwrap_or(words.len() / 3), find(1).unwrap_or(words.len() / 2));
                    let (a, b, over) = (r(a, -1.0), r(b, 1.0), r(find(0).unwrap_or(1), 0.0));
                    println!("{a:?} {b:?}");
                    s.scanned(words);
                    if how.contains("over") {
                        s.moved(0, over, false);
                    } else {
                        drag(&mut s, a, b);
                    }
                    println!("{:?} {:?}", s.cursor(), s.picked_text());
                    return image::save_png(Path::new(out), &Pixels { w: m.w as u32, h: m.h as u32, bgra: gfx.offscreen(m.w as u32, m.h as u32, scale, |p| s.paint(p, 0))? });
                }
                s.read(words);
                if let Some(Reading::Done(w, span)) = &mut s.reading {
                    *span = smooth_core::reading::whole(w, 0, w.len() / 2);
                }
            }
            s.moved(0, s.place_of(Do::Read).map_or((0.0, 0.0), |r| r.center_point()), false);
            if how.contains("hint") {
                let of = if how.contains("hint-blur") { Do::Tool(Tool::Blur) } else { Do::Tool(Tool::Move) };
                s.moved(0, s.place_of(of).map_or((0.0, 0.0), |r| r.center_point()), false);
                s.explain();
            }
        }
        let bgra = if how.contains("result") {
            s.write();
            let p = s.picture(|w, h, draw| gfx.offscreen(w, h, 1.0, draw))?;
            return image::save_png(Path::new(out), &p);
        } else {
            gfx.offscreen(m.w as u32, m.h as u32, scale, |p| s.paint(p, 0))?
        };
        image::save_png(Path::new(out), &Pixels { w: m.w as u32, h: m.h as u32, bgra })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_for_the_searches() {
        for (b, want) in [(&b""[..], ""), (b"f", "Zg=="), (b"fo", "Zm8="), (b"foo", "Zm9v"), (b"\xff\xfe\xfd\xfc", "//79/A==")] {
            assert_eq!(base64(b), want);
        }
        let g = seek_page(b"foo", "de");
        assert!(g.contains("https://lens.google.com/v3/upload?ep=gsbubb&hl=de") && g.contains("name=\"encoded_image\"") && g.contains("atob(\"Zm9v\")"));
        let answer = |n: &str| format!(r#"{{"blocks":[{{"name":{{}}}},{{"params":{{"cbirId":"{n}"}}}}]}}"#);
        assert_eq!(
            results(&answer("64/Ab-c_9"), "ru").as_deref(),
            Some("https://yandex.ru/images/search?rpt=imageview&cbir_id=64%2FAb-c_9&url=https%3A%2F%2Favatars.mds.yandex.net%2Fget-images-cbir%2F64%2FAb-c_9%2Forig")
        );
        assert!(results(&answer("64/Ab"), "de").unwrap().starts_with("https://yandex.com/"));
        for bad in [answer("a&b=c"), answer(""), "<html>".into(), "{}".into(), r#"{"captcha":1}"#.into()] {
            assert_eq!(results(&bad, "ru"), None, "{bad}");
        }
    }
}
