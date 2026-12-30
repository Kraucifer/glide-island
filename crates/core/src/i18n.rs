//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

pub const EN: u8 = 0;
pub const PL: u8 = 1;
pub const RU: u8 = 2;

/// Every language there is: its code, its own name for itself and its words, in the order of the numbers `lang` gives.
/// Dates and units of the ones after Russian stand in their files as `date: …`.
const TONGUES: [(&str, &str, &str); 18] = [
    ("en", "English", ""),
    ("pl", "Polski", include_str!("pl.txt")),
    ("ru", "Русский", include_str!("ru.txt")),
    ("es", "Español", include_str!("es.txt")),
    ("de", "Deutsch", include_str!("de.txt")),
    ("fr", "Français", include_str!("fr.txt")),
    ("pt", "Português (Brasil)", include_str!("pt.txt")),
    ("it", "Italiano", include_str!("it.txt")),
    ("tr", "Türkçe", include_str!("tr.txt")),
    ("uk", "Українська", include_str!("uk.txt")),
    ("uz", "O‘zbekcha", include_str!("uz.txt")),
    ("cs", "Čeština", include_str!("cs.txt")),
    ("hu", "Magyar", include_str!("hu.txt")),
    ("vi", "Tiếng Việt", include_str!("vi.txt")),
    ("ja", "日本語", include_str!("ja.txt")),
    ("ko", "한국어", include_str!("ko.txt")),
    ("zh-cn", "简体中文", include_str!("zh-cn.txt")),
    ("zh-tw", "繁體中文", include_str!("zh-tw.txt")),
];

/// How many of them, from the first, have every word there is.
const WHOLE: u8 = TONGUES.len() as u8;

static LANG: AtomicU8 = AtomicU8::new(EN);

pub fn set_lang(l: u8) {
    LANG.store(if (l as usize) < TONGUES.len() { l } else { EN }, Ordering::Relaxed);
}
pub fn lang() -> u8 {
    LANG.load(Ordering::Relaxed)
}
/// The language with this code, if Smooth speaks it.
pub fn find(code: &str) -> Option<u8> {
    TONGUES.iter().position(|t| t.0 == code).map(|i| i as u8)
}
/// `en`, `ru`, `de`…
pub fn code() -> &'static str {
    TONGUES[lang() as usize].0
}
/// What the speakers of a language call it.
pub fn name(l: u8) -> &'static str {
    TONGUES[l as usize].1
}
/// The language of Windows itself, from the number Windows gives it; English for one that Smooth does not speak.
pub fn of_windows(langid: u16) -> u8 {
    let code = match langid & 0x3ff {
        0x15 => "pl",
        0x19 => "ru",
        0x0a => "es",
        0x07 => "de",
        0x0c => "fr",
        0x16 => "pt",
        0x10 => "it",
        0x1f => "tr",
        0x22 => "uk",
        0x43 => "uz",
        0x05 => "cs",
        0x0e => "hu",
        0x2a => "vi",
        0x11 => "ja",
        0x12 => "ko",
        // Taiwan, Hong Kong and Macao write it the older way.
        0x04 if matches!(langid >> 10, 1 | 3 | 5 | 31) => "zh-tw",
        0x04 => "zh-cn",
        _ => "en",
    };
    find(code).unwrap_or(EN)
}
pub fn set_polish(on: bool) {
    set_lang(if on { PL } else { EN });
}
pub fn polish() -> bool {
    lang() == PL
}
pub fn russian() -> bool {
    lang() == RU
}
/// Whether numbers are written with a decimal comma.
pub fn comma() -> bool {
    !matches!(code(), "en" | "ja" | "ko" | "zh-cn" | "zh-tw")
}

type Table = HashMap<&'static str, &'static str>;
fn table(l: u8) -> &'static Table {
    static T: [OnceLock<Table>; TONGUES.len()] = [const { OnceLock::new() }; TONGUES.len()];
    T[l as usize].get_or_init(|| TONGUES[l as usize].2.lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    match lang() {
        EN => en,
        l => table(l).get(en).copied().unwrap_or(en),
    }
}
/// Whether every translation that is whole has this text.
pub fn known(en: &str) -> bool {
    (1..WHOLE).all(|l| table(l).contains_key(en))
}
/// Part `i` of a `|` list among the dates of a language.
fn date_part(l: u8, list: &str, i: usize) -> Option<&'static str> {
    table(l).get(format!("date: {list}").as_str())?.split('|').nth(i)
}

/// Which of the three Russian forms goes with `n`: `1 файл`, `2 файла`, `5 файлов`.
fn russian_form(n: u64) -> usize {
    match (n % 10, n % 100) {
        (1, t) if t != 11 => 0,
        (2..=4, t) if !(12..=14).contains(&t) => 1,
        _ => 2,
    }
}
/// And which of the Czech ones: `1 soubor`, `2 soubory`, `5 souborů`, `22 souborů`.
fn czech_form(n: u64) -> usize {
    match n {
        1 => 0,
        2..=4 => 1,
        _ => 2,
    }
}
/// A counted word, kept in the file of the language as `plural: <English plural> = one|many`, or `one|few|many`
/// for the languages that count like Russian.
fn counted(l: u8, n: u64, many: &str) -> Option<&'static str> {
    let v: Vec<&'static str> = table(l).get(format!("plural: {many}").as_str())?.split('|').collect();
    let one = n == 1 || n == 0 && matches!(TONGUES[l as usize].0, "fr" | "pt");
    v.get(if TONGUES[l as usize].0 == "cs" {
        czech_form(n)
    } else if v.len() == 3 {
        russian_form(n)
    } else {
        usize::from(!one)
    })
    .copied()
}

/// `n` of something, with Polish plural forms: `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"])`.
/// The forms of the other languages are looked up by the English plural.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3]) -> String {
    let english = if n == 1 { one } else { many };
    let word = match lang() {
        PL => match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        },
        EN => english,
        l => counted(l, n, many).unwrap_or(english),
    };
    // Some languages put the number inside.
    if word.contains("{}") {
        word.replace("{}", &n.to_string())
    } else {
        format!("{n} {word}")
    }
}

/// A short unit after a number: `d`, `h`, `m`, `s` or `min`.
pub fn unit(en: &'static str) -> &'static str {
    let l = lang();
    if l > RU {
        let i = ["d", "h", "m", "s", "min"].iter().position(|u| *u == en);
        return i.and_then(|i| date_part(l, "units", i)).unwrap_or(en);
    }
    if l != RU {
        return en;
    }
    match en {
        "d" => "д",
        "h" => "ч",
        "m" => "м",
        "s" => "с",
        "min" => "мин",
        _ => en,
    }
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const MONTHS_RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
const MONTHS_RU_NOM: [&str; 12] = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const DAYS_RU: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
const SHORT_RU: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];

pub fn weekday(w: usize) -> &'static str {
    match lang() {
        PL => DAYS_PL[w % 7],
        RU => DAYS_RU[w % 7],
        l => date_part(l, "days", w % 7).unwrap_or(DAYS[w % 7]),
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match lang() {
        PL => SHORT_PL[w % 7],
        RU => SHORT_RU[w % 7],
        l => date_part(l, "short days", w % 7).unwrap_or(&DAYS[w % 7][..3]),
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match lang() {
        PL => MONTHS_PL_NOM[i],
        RU => MONTHS_RU_NOM[i],
        l => date_part(l, "months", i).unwrap_or(MONTHS[i]),
    }
}
/// Many languages have names of days that are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// How a language puts a date: `{w}` the day of the week, `{d}` the day, `{m}` the month.
fn date_form() -> &'static str {
    match lang() {
        EN => "{w}, {m} {d}",
        PL | RU => "{w}, {d} {m}",
        l => table(l).get("date: long").copied().unwrap_or("{w}, {d} {m}"),
    }
}
fn fill(form: &str, d: crate::date::Date) -> String {
    fill_with(form, d, month_of(lang(), (d.m.max(1) as usize - 1) % 12))
}
fn fill_with(form: &str, d: crate::date::Date, month: &str) -> String {
    form.replace("{w}", weekday(d.weekday())).replace("{d}", &d.d.to_string()).replace("{m}", month)
}
/// A month as it is in a date.
fn month_of(l: u8, i: usize) -> &'static str {
    match l {
        PL => MONTHS_PL[i],
        RU => MONTHS_RU[i],
        l => date_part(l, "months of", i).unwrap_or(MONTHS[i]),
    }
}
/// Its first three letters, or as many as tell it from the others. Those that are numbers are short already.
fn month_short(l: u8, i: usize) -> &'static str {
    let m = month_of(l, i);
    if m.contains(|c: char| c.is_ascii_digit()) {
        return m;
    }
    let ends = m.char_indices().map(|(at, _)| at).skip(3).chain([m.len()]);
    ends.map(|e| &m[..e]).find(|s| (0..12).all(|k| k == i || !month_of(l, k).starts_with(s))).unwrap_or(m)
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `четверг, 24 декабря` / `24 Aralık Perşembe`.
pub fn long_date(d: crate::date::Date) -> String {
    fill(date_form(), d)
}
/// The same without the day of the week: `December 24`.
pub fn day_month(d: crate::date::Date) -> String {
    fill(day_form().trim_matches([',', ' ']), d)
}
fn day_form() -> String {
    date_form().replace("{w}", "")
}
/// The same in little room: `Dec 24`. Of a year other than `now` the month is enough: `Dec 2024`.
pub fn day_short(d: crate::date::Date, now: crate::date::Date) -> String {
    let m = month_short(lang(), (d.m.max(1) as usize - 1) % 12);
    if d.y == now.y {
        fill_with(day_form().trim_matches([',', ' ']), d, m)
    } else if m.contains(|c: char| c.is_ascii_digit()) {
        format!("{}/{}", d.m, d.y)
    } else {
        format!("{m} {}", d.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_polish(true);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set_polish(false);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
    #[test]
    fn months_get_short() {
        let all = |c: &str| (0..12).map(|i| month_short(find(c).unwrap(), i)).collect::<Vec<_>>().join(" ");
        assert_eq!(all("ru"), "янв фев мар апр мая июн июл авг сен окт ноя дек");
        assert_eq!(all("fr"), "jan fév mar avr mai juin juil aoû sep oct nov déc");
        assert!(all("cs").contains("červn červe") && all("ja").starts_with("1月 2月"), "{}", all("cs"));
        for l in 0..TONGUES.len() {
            let v: std::collections::HashSet<_> = (0..12).map(|i| month_short(l as u8, i)).collect();
            assert_eq!(v.len(), 12);
        }
    }
    // Without switching the language, which other tests running at the same time rely on.
    #[test]
    fn every_language_is_whole() {
        assert_eq!([1, 2, 5, 11, 12, 21, 22, 25, 101, 111].map(russian_form), [0, 1, 2, 2, 2, 0, 1, 2, 0, 2]);
        assert_eq!([1, 2, 5].map(|n| counted(RU, n, "windows")), ["окно", "окна", "окон"].map(Some));
        let l = |c| find(c).unwrap();
        assert_eq!([1, 3, 11].map(|n| counted(l("uk"), n, "days")), ["день", "дні", "днів"].map(Some));
        assert_eq!([0, 1, 2].map(|n| counted(l("fr"), n, "days")), ["jour", "jour", "jours"].map(Some));
        assert_eq!([0, 1, 2].map(|n| counted(l("de"), n, "days")), ["Tage", "Tag", "Tage"].map(Some));
        let missing: Vec<_> = table(PL).keys().filter(|k| !table(RU).contains_key(*k)).collect();
        assert!(missing.is_empty(), "not in ru.txt: {missing:?}");
        let counted_words: Vec<_> = table(RU).keys().filter(|k| k.starts_with("plural: ")).collect();
        for l in RU..TONGUES.len() as u8 {
            let (code, t) = (TONGUES[l as usize].0, table(l));
            let forms = if matches!(code, "ru" | "uk" | "cs") { 3 } else { 2 };
            for k in &counted_words {
                assert_eq!(t.get(*k).map(|v| v.split('|').count()), Some(forms), "{code}: {k}");
            }
            // What is filled in later must have its place, and nothing may be empty.
            for (k, v) in t.iter().filter(|(k, _)| !k.starts_with("date: ") && !k.starts_with("plural: ")) {
                assert!(!v.trim().is_empty() && k.matches("{}").count() == v.matches("{}").count(), "{code}: {k} = {v}");
            }
            if l > RU {
                for (list, n) in [("months", 12), ("months of", 12), ("days", 7), ("short days", 7), ("units", 5)] {
                    assert_eq!(t.get(format!("date: {list}").as_str()).map(|v| v.split('|').count()), Some(n), "{code}: {list}");
                }
                assert!(["{w}", "{d}", "{m}"].iter().all(|p| t["date: long"].contains(p)), "{code}");
            }
        }
    }
    #[test]
    fn the_language_of_windows() {
        let of = |id| TONGUES[of_windows(id) as usize].0;
        assert_eq!(
            [0x0419, 0x0409, 0x0416, 0x0816, 0x0c0a, 0x0443, 0x0422, 0x0411, 0x0804, 0x0404, 0x0c04, 0x0401].map(of),
            ["ru", "en", "pt", "pt", "es", "uz", "uk", "ja", "zh-cn", "zh-tw", "zh-tw", "en"]
        );
    }
}
