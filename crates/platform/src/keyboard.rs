//! The keyboard layout of whatever is typed into, and switching to the next one.
use crate::Post;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub hkl: isize,
    /// The language in three letters, small: eng, rus, deu.
    pub code: String,
    /// The language in two letters, small: en, ru, de.
    pub short: String,
    /// Where it is spoken, in two capital letters: US, RU, DE; empty when Windows does not say.
    pub country: String,
    /// The name of the language in itself: English, русский.
    pub name: String,
    /// How many there are to switch between.
    pub count: usize,
}

/// The window that gets the keys: the focused one of the thread in front, which for a store app
/// lives in another process than its frame.
fn typed_into() -> HWND {
    unsafe {
        let front = GetForegroundWindow();
        if front.0.is_null() {
            return front;
        }
        let thread = GetWindowThreadProcessId(front, None);
        let mut gui = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if GetGUIThreadInfo(thread, &mut gui).is_ok() && !gui.hwndFocus.0.is_null() {
            gui.hwndFocus
        } else {
            front
        }
    }
}

fn locale(lang: u16, what: u32) -> String {
    let mut buf = [0u16; 85];
    let n = unsafe { GetLocaleInfoW(lang as u32, what, Some(&mut buf)) } as usize;
    String::from_utf16_lossy(&buf[..n.saturating_sub(1).min(buf.len())])
}

fn list() -> Vec<HKL> {
    unsafe {
        let n = GetKeyboardLayoutList(None).max(0) as usize;
        let mut v = vec![HKL::default(); n];
        let got = GetKeyboardLayoutList(Some(&mut v)).max(0) as usize;
        v.truncate(got);
        v
    }
}

pub fn current() -> Option<Layout> {
    typing().1
}
/// The thread that gets the keys, and what it types with.
fn typing() -> (u32, Option<Layout>) {
    unsafe {
        let w = typed_into();
        let thread = if w.0.is_null() { 0 } else { GetWindowThreadProcessId(w, None) };
        let hkl = GetKeyboardLayout(thread);
        (thread, (!hkl.0.is_null()).then(|| describe(hkl.0 as isize, LOCALE_SNATIVELANGUAGENAME, list().len())))
    }
}
/// Another program may well type with another layout. That is no news, only a change within one is.
fn switched(was: &(u32, Option<Layout>), now: &(u32, Option<Layout>)) -> bool {
    was.0 != 0 && was.0 == now.0 && matches!((&was.1, &now.1), (Some(a), Some(b)) if a.hkl != b.hkl)
}

fn capital(s: String) -> String {
    match s.chars().next() {
        Some(first) => first.to_uppercase().collect::<String>() + &s[first.len_utf8()..],
        None => s,
    }
}
fn describe(hkl: isize, name: u32, count: usize) -> Layout {
    let lang = (hkl as usize & 0xffff) as u16;
    Layout {
        hkl,
        code: locale(lang, LOCALE_SISO639LANGNAME2).to_lowercase(),
        short: locale(lang, LOCALE_SISO639LANGNAME).to_lowercase(),
        country: locale(lang, LOCALE_SISO3166CTRYNAME).to_uppercase(),
        name: capital(locale(lang, name)),
        count,
    }
}

/// Every layout there is to switch to, in the order Windows goes through them, with the
/// language in itself and where it is spoken: English (United States).
pub fn all() -> Vec<Layout> {
    let v = list();
    v.iter().map(|h| describe(h.0 as isize, LOCALE_SNATIVEDISPLAYNAME, v.len())).collect()
}

/// Asks the window that gets the keys to take this layout.
pub fn choose(hkl: isize) {
    choose_for(0, hkl);
}

/// The window that gets the keys now, to be asked later, after something of ours had them for a while; 0 for none.
pub fn target() -> isize {
    typed_into().0 as isize
}

/// Asks `window` (from `target`, or 0 for whatever gets the keys now) to take this layout.
pub fn choose_for(window: isize, hkl: isize) {
    let w = if window == 0 || !unsafe { IsWindow(Some(HWND(window as _))) }.as_bool() { typed_into() } else { HWND(window as _) };
    unsafe {
        let _ = PostMessageW(Some(w), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(hkl));
    }
}

/// How many layouts there are to switch between.
pub fn count() -> usize {
    list().len()
}

/// The one after `from` (or after the one in use), as Alt+Shift would go; backwards with `back`.
pub fn after(from: Option<isize>, back: bool) -> Option<isize> {
    let all = list();
    if all.len() < 2 {
        return None;
    }
    let now = from.or_else(|| current().map(|l| l.hkl)).unwrap_or(0);
    let n = all.len();
    let i = all.iter().position(|h| h.0 as isize == now).map_or(0, |i| if back { (i + n - 1) % n } else { (i + 1) % n });
    Some(all[i].0 as isize)
}

/// Asks the window that gets the keys to take the next layout, as Alt+Shift would.
pub fn next() {
    if let Some(h) = after(None, false) {
        choose(h);
    }
}

/// The keys Windows itself switches layouts with, besides Win+Space: Alt+Shift, Ctrl+Shift or Ё.
pub fn windows_keys() -> Vec<&'static str> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    const TOGGLE: &str = r"Keyboard Layout\Toggle";
    let read = |name: &str| crate::util::reg_text(HKEY_CURRENT_USER, TOGGLE, name);
    let named = |v: Option<String>, default: &str| match v.as_deref().unwrap_or(default).trim() {
        "1" => Some("Alt+Shift"),
        "2" => Some("Ctrl+Shift"),
        "4" => Some("Ё"),
        _ => None,
    };
    // Without the value Windows goes by Alt+Shift between languages.
    named(read("Language Hotkey").or_else(|| read("Hotkey")), "1").into_iter().collect()
}

/// Reports the layout whenever it changes. Windows says nothing when another program switches
/// it, so it is looked at a few times a second: three cheap calls. Also whether somebody switched it,
/// and not only went to a program that types with another one.
pub fn watch(post: Post<(Option<Layout>, bool)>) {
    crate::util::thread("keyboard", move || {
        let mut was = (0, None);
        loop {
            let now = typing();
            if now.1 != was.1 {
                post((now.1.clone(), switched(&was, &now)));
            }
            was = now;
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

/// A layout Windows knows, whether it is switched to or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// Eight digits, as Windows names it: 00000407.
    pub klid: String,
    /// The language in itself and where it is spoken, with its codes; `hkl` is what it is once added.
    pub layout: Layout,
    /// The language in the language of Windows, and the layout: `немецкий (Германия)`, `Немецкая`.
    pub local: String,
    pub kind: String,
    /// All it can be found by, small.
    hay: String,
}
impl Known {
    /// How well it answers what was typed: 0 is best, `None` not at all. Every word has to be in it somewhere.
    pub fn answers(&self, query: &str) -> Option<u8> {
        answers(&self.hay, &self.layout.short, &self.layout.code, query)
    }
}
fn answers(hay: &str, short: &str, code: &str, query: &str) -> Option<u8> {
    let q = query.trim().to_lowercase();
    if !q.split_whitespace().all(|w| hay.contains(w)) {
        return None;
    }
    // Its code or the start of its name, then the start of any word, then anywhere.
    let starts = |s: &str| s.split([' ', '(', ')', '-', '\n', ',']).any(|w| w.starts_with(&q));
    Some(if q == short || q == code || hay.split('\n').any(|l| l.starts_with(&q)) {
        0
    } else if starts(hay) {
        1
    } else {
        2
    })
}

const LAYOUTS: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";

/// `de-DE`: the language of a layout as Windows names it.
pub fn tag(hkl: isize) -> String {
    let mut buf = [0u16; 85];
    let n = unsafe { LCIDToLocaleName((hkl as usize & 0xffff) as u32, Some(&mut buf), 0) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n.saturating_sub(1).min(buf.len())])
}
/// The one the layout `klid` is for once it is loaded: the language below, and above it the layout or its number.
fn loaded(klid: u32, id: Option<u32>) -> isize {
    let lang = klid & 0xffff;
    let above = id.map_or(lang, |i| 0xF000 | i & 0xfff);
    (above << 16 | lang) as i32 as isize
}

/// Every layout that comes with Windows, by the name of its language. Reads the registry two hundred times: not for
/// the thread that draws.
pub fn known() -> Vec<Known> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let mut out = vec![];
    for klid in crate::util::reg_keys(HKEY_LOCAL_MACHINE, LAYOUTS) {
        let Ok(n) = u32::from_str_radix(&klid, 16) else { continue };
        let lang = (n & 0xffff) as u16;
        let path = format!("{LAYOUTS}\\{klid}");
        let read = |name: &str| crate::util::reg_text(HKEY_LOCAL_MACHINE, &path, name);
        let id = read("Layout Id").and_then(|i| u32::from_str_radix(i.trim(), 16).ok());
        let layout = describe(loaded(n, id), LOCALE_SNATIVEDISPLAYNAME, 0);
        // Layouts of no particular place have no language to be found by.
        if layout.name.is_empty() || layout.short.is_empty() || lang & 0x3ff == 0 || tag(lang as isize).is_empty() {
            continue;
        }
        let text = read("Layout Text").unwrap_or_default();
        let kind = read("Layout Display Name").and_then(|s| indirect(&s)).unwrap_or_else(|| text.clone());
        let local = capital(locale(lang, LOCALE_SLOCALIZEDDISPLAYNAME));
        let english = locale(lang, LOCALE_SENGLISHDISPLAYNAME);
        let hay = [&local, &layout.name, &english, &kind, &text, &layout.short, &layout.code, &tag(lang as isize)].map(|s| s.to_lowercase()).join("\n");
        out.push(Known { klid, layout, local, kind, hay });
    }
    // The usual layout of a language before its variants.
    out.sort_by_cached_key(|k| (k.local.to_lowercase(), !k.klid.starts_with("0000"), k.klid.clone()));
    out
}
/// `@file,-5092`: a text kept in a library, in the language of Windows.
fn indirect(s: &str) -> Option<String> {
    let mut buf = [0u16; 200];
    unsafe { windows::Win32::UI::Shell::SHLoadIndirectString(&windows::core::HSTRING::from(s), &mut buf, None) }.ok()?;
    let n = buf.iter().position(|c| *c == 0)?;
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n]))
}

/// What adds a layout to the languages of the user, as the settings of Windows do. What is there stays as it is, and
/// without a list to add to nothing is written. A language that is typed with more than a layout keeps its own way.
fn adding(klid: &str, tag: &str) -> String {
    let lang = &klid[4..];
    let own_way = matches!(u32::from_str_radix(lang, 16).unwrap_or(0) & 0x3ff, 0x04 | 0x11 | 0x12);
    let tips = if own_way { String::new() } else { format!("$n.InputMethodTips.Clear(); $n.InputMethodTips.Add('{lang}:{klid}'); ") };
    format!(
        "$ErrorActionPreference='Stop'; $l=Get-WinUserLanguageList; if(-not $l -or $l.Count -eq 0){{exit 3}}; \
         $x=$l | Where-Object {{ $_.LanguageTag -eq '{tag}' -or ($_.InputMethodTips -like '{lang}:*') }} | Select-Object -First 1; \
         if($x){{ if($x.InputMethodTips -notcontains '{lang}:{klid}'){{ $x.InputMethodTips.Add('{lang}:{klid}') }} }} \
         else {{ $n=(New-WinUserLanguageList '{tag}')[0]; {tips}$l.Add($n) }}; \
         Set-WinUserLanguageList $l -Force"
    )
}
/// Adds a layout to those that are switched between; takes a few seconds. `true` when it is there afterwards.
pub fn add(k: &Known) -> bool {
    use std::os::windows::process::CommandExt;
    let child = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &adding(&k.klid, &tag(k.layout.hkl))])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn();
    if !child.is_ok_and(|mut c| crate::apps::finished(&mut c, Duration::from_secs(40))) {
        return false;
    }
    // Windows loads it a moment later.
    let there = || list().iter().any(|h| h.0 as usize as u32 & 0xffff == k.layout.hkl as usize as u32 & 0xffff);
    (0..20).any(|_| {
        let t = there();
        if !t {
            std::thread::sleep(Duration::from_millis(150));
        }
        t
    })
}

/// The languages Windows itself can be shown in: de-DE.
pub fn packs() -> Vec<String> {
    crate::util::reg_keys(windows::Win32::System::Registry::HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\MUI\UILanguages")
}
/// Has Windows download the pack of a language: its own texts, spelling and handwriting. Windows asks for the rights
/// of an administrator, and the window that opens shows how far it is. `said` is what it says: at the start, when all
/// went well, when not, and how to close it.
pub fn download_pack(tag: &str, said: [&str; 4]) -> bool {
    if tag.is_empty() || !tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return false;
    }
    let [start, done, failed, close] = said.map(|s| s.replace('\'', "''").replace('"', ""));
    let script = format!(
        "Write-Host '{start}'; try {{ Install-Language -Language {tag} -ErrorAction Stop | Out-Host; Write-Host '{done}' -ForegroundColor Green }} \
         catch {{ Write-Host '{failed}' -ForegroundColor Yellow; Write-Host $_.Exception.Message }}; Read-Host '{close}'"
    );
    crate::util::run("powershell.exe", &format!("-NoProfile -Command \"{script}\""), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_switch_is_news() {
        let at = |thread, hkl, count| (thread, Some(Layout { hkl, count, ..Default::default() }));
        assert!(switched(&at(7, 1, 2), &at(7, 2, 2)));
        assert!(!switched(&at(7, 1, 2), &at(8, 2, 2)), "another program");
        assert!(!switched(&at(7, 1, 2), &at(7, 1, 3)), "one more to choose from");
        assert!(!switched(&(0, None), &at(7, 1, 2)), "the first look");
        assert!(!switched(&at(7, 1, 2), &(7, None)));
    }
    #[test]
    fn layouts_are_found_by_any_of_their_names() {
        let hay = "немецкий (германия)\ndeutsch (deutschland)\ngerman (germany)\nнемецкая\ngerman\nde\ndeu\nde-de";
        let q = |s: &str| answers(hay, "de", "deu", s);
        assert_eq!((q("нем"), q("Deutsch"), q("de"), q("германия"), q("рман")), (Some(0), Some(0), Some(0), Some(1), Some(2)));
        assert_eq!((q("фра"), q("german germany")), (None, Some(2)));
    }
    #[test]
    fn a_layout_is_known_by_its_number_once_loaded() {
        assert_eq!(loaded(0x0000_0407, None) as u32, 0x0407_0407);
        assert_eq!(loaded(0x0001_0409, Some(2)) as u32, 0xF002_0409);
    }
    #[test]
    fn windows_has_layouts_to_offer() {
        let v = known();
        assert!(v.len() > 100, "{}", v.len());
        let best = |q: &str| v.iter().filter_map(|k| Some((k.answers(q)?, k))).min_by_key(|k| k.0).map(|k| k.1.layout.short.clone());
        assert_eq!((best("deutsch"), best("french"), best("українська")), (Some("de".into()), Some("fr".into()), Some("uk".into())));
        assert!(v.iter().all(|k| !k.kind.is_empty() && !k.local.is_empty()));
    }
    #[test]
    fn adding_keeps_what_is_there() {
        let s = adding("00000407", "de-DE");
        assert!(s.contains("Get-WinUserLanguageList") && s.contains("'0407:00000407'") && s.contains("$l.Add($n)") && !s.contains('"'));
        assert!(!adding("00000411", "ja-JP").contains("Clear()"));
    }
}
