//! "Dentist tomorrow 3pm" / "Dentysta jutro 15:30" → a title, a day and maybe a time.
use crate::date::Date;
use crate::store::{Every, Todo};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "poniedziałek", "poniedzialek", "pon", "понедельник", "пн"],
    &["tuesday", "tue", "wtorek", "wt", "вторник", "вт"],
    &["wednesday", "wed", "środa", "środę", "sroda", "srode", "śr", "среда", "среду", "ср"],
    &["thursday", "thu", "czwartek", "czw", "четверг", "чт"],
    &["friday", "fri", "piątek", "piatek", "pt", "пятница", "пятницу", "пт"],
    &["saturday", "sat", "sobota", "sobotę", "sobote", "sob", "суббота", "субботу", "сб"],
    &["sunday", "sun", "niedziela", "niedzielę", "niedziele", "nd", "воскресенье", "вс"],
];

fn time(tok: &str) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// A time of the day for an alarm: `7:30`, `7.30`, `7 30`, `730`, `7`, `7 pm` → minutes after midnight.
pub fn clock(text: &str) -> Option<i64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() || words.len() > 3 {
        return None;
    }
    if let Some(m) = time(&words.concat()) {
        return Some(m);
    }
    let digits = |s: &str| (!s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i64>().ok()).flatten();
    let (h, m) = match words[..] {
        [h, m] if m.len() == 2 => (digits(h)?, digits(m)?),
        [n] if n.len() > 2 => (digits(n)? / 100, digits(n)? % 100),
        [h] => (digits(h)?, 0),
        _ => return None,
    };
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    let mut day = today;
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = raw.trim_matches([',', ';']).to_lowercase();
        i += 1;
        if minutes.is_none() {
            // "3 pm"
            if let Some(next) = toks.get(i).map(|t| t.to_lowercase()).filter(|t| t == "pm" || t == "am") {
                if let Some(m) = time(&format!("{low}{next}")) {
                    minutes = Some(m);
                    i += 1;
                    drop_joiner(&mut words);
                    continue;
                }
            }
            if let Some(m) = time(&low) {
                minutes = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        if day == today {
            let hit = match low.as_str() {
                "today" | "dzisiaj" | "dziś" | "dzis" | "сегодня" => Some(today),
                "tomorrow" | "jutro" | "завтра" | "morgen" | "demain" | "mañana" | "amanhã" | "domani" | "yarın" | "ertaga" | "zítra" | "holnap" => Some(today.add(1)),
                "pojutrze" | "послезавтра" => Some(today.add(2)),
                _ => DAYS.iter().position(|n| n.contains(&low.as_str())).map(|wd| {
                    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
                    today.add(if ahead == 0 { 7 } else { ahead })
                }),
            };
            if let Some(d) = hit {
                day = d;
                drop_joiner(&mut words);
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

/// How often: "every day", "каждую пятницу", "по будням". Gives the text without it; the name of a day stays in it.
pub fn every(text: &str) -> (String, Every) {
    let toks: Vec<&str> = text.split_whitespace().collect();
    let low: Vec<String> = toks.iter().map(|t| t.trim_matches([',', ';']).to_lowercase()).collect();
    for i in 0..low.len() {
        let one = match low[i].as_str() {
            "daily" | "ежедневно" | "codziennie" | "щодня" | "täglich" => Every::Day,
            "weekdays" => Every::Workday,
            "weekly" | "еженедельно" | "щотижня" | "wöchentlich" => Every::Week,
            "monthly" | "ежемесячно" | "щомісяця" | "monatlich" => Every::Month,
            "yearly" | "ежегодно" | "щороку" | "jährlich" => Every::Year,
            _ => Every::Never,
        };
        let two = match (low[i].as_str(), low.get(i + 1).map(String::as_str)) {
            ("по", Some("будням")) | ("w", Some("dni")) => Every::Workday,
            ("every" | "каждый" | "каждую" | "каждое" | "co" | "каждые" | "кожен" | "кожну" | "jeden" | "jede", Some(what)) => match what {
                "day" | "день" | "dzień" | "tag" => Every::Day,
                "weekday" | "workday" => Every::Workday,
                "week" | "неделю" | "tydzień" | "тиждень" | "woche" => Every::Week,
                "month" | "месяц" | "miesiąc" | "місяць" | "monat" => Every::Month,
                "year" | "год" | "rok" | "рік" | "jahr" => Every::Year,
                d if DAYS.iter().any(|n| n.contains(&d)) => {
                    let rest = [&toks[..i], &toks[i + 1..]].concat().join(" ");
                    return (rest, Every::Week);
                }
                _ => Every::Never,
            },
            _ => Every::Never,
        };
        let (n, e) = if two != Every::Never { (2, two) } else { (1, one) };
        if e != Every::Never {
            return ([&toks[..i], &toks[i + n..]].concat().join(" "), e);
        }
    }
    (text.to_string(), Every::Never)
}

/// Only a time, with nothing else said: "tomorrow 15:00".
pub fn when(text: &str, now: i64) -> Option<(Date, Option<i64>)> {
    // With one word in front that means nothing, whatever is left over is not a time.
    let (rest, day, at) = remind(&format!("· {text}"), now)?;
    (rest == "·" && !text.trim().is_empty()).then_some((day, at))
}

/// A whole reminder out of a line: with how often it comes, and a flag for a `!` at the end.
pub fn todo(text: &str, now: i64) -> Option<Todo> {
    let bare = text.trim().trim_end_matches('!');
    let flag = bare.len() < text.trim().len();
    let (rest, every) = every(bare);
    let (what, day, at) = remind(&rest, now)?;
    let mut t = at.map_or_else(|| Todo::new(&what, day), |at| Todo::remind(&what, at));
    (t.every, t.flag) = (every, flag);
    // "On workdays", written down on a Saturday.
    if every == Every::Workday && t.day.weekday() > 4 {
        t.roll(now);
    }
    Some(t)
}

/// Something to remind of: what, on which day, and at which second of local time when a time was named. "In 20 min"
/// counts from now, and a time that is over today means tomorrow.
pub fn remind(text: &str, now: i64) -> Option<(String, Date, Option<i64>)> {
    let toks: Vec<&str> = text.split_whitespace().collect();
    for (i, t) in toks.iter().enumerate() {
        if !["in", "через", "za", "en", "dans", "em", "tra", "fra"].contains(&t.to_lowercase().as_str()) {
            continue;
        }
        // The longest that makes sense: "1 h 30 min" before "1 h".
        for n in (1..=4).rev() {
            let Some(part) = toks.get(i + 1..=i + n) else { continue };
            let part = part.join(" ");
            // A bare number may be anything; "in an hour" has none.
            let part = if part.contains(|c: char| c.is_ascii_digit()) { part } else { format!("1 {part}") };
            if !part.contains(char::is_alphabetic) {
                continue;
            }
            if let Some(s) = duration(&part) {
                let title = [&toks[..i], &toks[i + n + 1..]].concat().join(" ").trim_matches([',', ' ']).to_string();
                let at = now + s;
                return (!title.is_empty()).then(|| (title, Date::of(at), Some(at)));
            }
        }
    }
    let today = Date::of(now);
    let e = parse(text, today)?;
    let at = e.minutes.map(|m| e.day.at(m)).map(|at| if at <= now && e.day == today { at + 86400 } else { at });
    Some((e.title, at.map_or(e.day, Date::of), at))
}

fn drop_joiner(words: &mut Vec<&str>) {
    if words.last().is_some_and(|w| ["at", "on", "o", "w", "we", "na", "@", "в", "во"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hour" | "hours" | "godz" | "g" | "ч" | "час" | "часа" | "часов" | "г" | "год" | "sa" | "saat" | "soat" | "std" | "ó" | "óra" | "giờ" | "時間" | "시간" | "小时" | "小時" => {
                3600
            }
            "m" | "min" | "mins" | "minutes" | "minut" | "м" | "мин" | "минута" | "минуты" | "минут" | "хв" | "dk" | "daq" | "perc" | "phút" | "分" | "分钟" | "分鐘" | "분" => {
                60
            }
            "s" | "sec" | "secs" | "sek" | "с" | "сек" | "секунд" | "секунды" | "sn" | "son" | "mp" | "giây" | "秒" | "초" => 1,
            // "1h 30": what comes after whole hours are minutes.
            "" if total > 0 && total % 3600 == 0 && num.len() < 3 => 60,
            _ => return None,
        };
        let secs = (num.replace(',', ".").parse::<f64>().ok()? * k as f64).round();
        if !(0.0..=DAY_MAX as f64).contains(&secs) {
            return None;
        }
        total = total.checked_add(secs as i64)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if matches!(c, '.' | ',') && !num.is_empty() && unit.is_empty() {
            // "1.5h", or "2,5 min" the way it is written in Polish.
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_time_for_an_alarm() {
        let all = ["7:30", "7.30", "7 30", "730", "0730", "7", "7 pm", "7:30 pm", "00:00", "24", "7:3", "760", "soon", "", "7 30 15"];
        assert_eq!(all.map(clock), [Some(450), Some(450), Some(450), Some(450), Some(450), Some(420), Some(1140), Some(1170), Some(0), None, None, None, None, None, None]);
    }
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Dentysta jutro o 15:30"), Some(("Dentysta".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Obiad w czwartek 12.00"), Some(("Obiad".into(), t.add(7), Some(720))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("  "), None);
    }
    #[test]
    fn how_often() {
        let now = Date::new(2026, 12, 24).at(12 * 60); // Thursday
        let r = |s: &str| todo(s, now).map(|t| (t.text.clone(), t.every, t.day.days() - Date::of(now).days(), t.at.map(crate::date::minutes), t.flag));
        assert_eq!(r("Зарядка каждый день 8:00"), Some(("Зарядка".into(), Every::Day, 1, Some(480), false)));
        assert_eq!(r("Bins every friday 7pm!"), Some(("Bins".into(), Every::Week, 1, Some(1140), true)));
        assert_eq!(r("отчёт по будням 18:00"), Some(("отчёт".into(), Every::Workday, 0, Some(1080), false)));
        assert_eq!(r("Rent monthly #home"), Some(("Rent #home".into(), Every::Month, 0, None, false)));
        assert_eq!(r("Weekly"), None);
        assert_eq!(r("Read every page"), Some(("Read every page".into(), Every::Never, 0, None, false)));
        let d = Date::of(now);
        assert_eq!(when("tomorrow 15:00", now), Some((d.add(1), Some(d.add(1).at(900)))));
        assert_eq!(when("завтра", now), Some((d.add(1), None)));
        assert_eq!((when("blah", now), when("", now), when("milk 15:00", now)), (None, None, None));
        let sat = Date::new(2026, 12, 26);
        assert_eq!(todo("Bus weekdays 8:00", sat.at(60)).unwrap().day, sat.add(2));
    }
    #[test]
    fn reminders() {
        let t = Date::new(2026, 12, 24); // Thursday
        let now = t.at(12 * 60);
        let r = |s: &str| remind(s, now);
        assert_eq!(r("Call the bank in 20 min"), Some(("Call the bank".into(), t, Some(now + 1200))));
        assert_eq!(r("Через 1 ч 30 мин выключить духовку"), Some(("выключить духовку".into(), t, Some(now + 5400))));
        assert_eq!(r("чай через час"), Some(("чай".into(), t, Some(now + 3600))));
        assert_eq!(r("Walk in 13h"), Some(("Walk".into(), t.add(1), Some(now + 13 * 3600))));
        assert_eq!(r("Позвонить завтра в 9:00"), Some(("Позвонить".into(), t.add(1), Some(t.add(1).at(540)))));
        assert_eq!(r("Позвонить 9:00"), Some(("Позвонить".into(), t.add(1), Some(t.add(1).at(540)))), "nine has passed today");
        assert_eq!(r("Bank anrufen morgen 15:00"), Some(("Bank anrufen".into(), t.add(1), Some(t.add(1).at(900)))));
        assert_eq!(r("Tea 15:00"), Some(("Tea".into(), t, Some(t.at(900)))));
        assert_eq!(r("Live in 3 rooms"), Some(("Live in 3 rooms".into(), t, None)));
        assert_eq!((r("in 5 min"), r("")), (None, None));
    }
    #[test]
    fn durations() {
        for (s, v) in [
            ("25", 1500),
            ("10m", 600),
            ("1h 30m", 5400),
            ("1h30", 5400),
            ("1 ч 30", 5400),
            ("1時間30分", 5400),
            ("1시간 30분", 5400),
            ("1h 5m 30", 0),
            ("10m 30", 0),
            ("90s", 90),
            ("1:30", 90),
            ("5 min", 300),
            ("0", 0),
            ("abc", 0),
            ("99999999999999999999h", 0),
            ("1.5h", 5400),
            ("2,5 min", 150),
            ("0.5 h 10m", 2400),
            ("1..5h", 0),
            ("1.5", 0),
        ] {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
