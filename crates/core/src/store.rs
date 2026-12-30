//! Things the user keeps: to-dos, notes, own events, screen time. Plain JSON files, written atomically.
use crate::date::Date;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// The text of a file, or `None` if there is no such file. What the program cannot read it would
/// replace with the next save, so a file that is busy is tried again, and one that is not proper
/// text is copied to `.bad` first.
pub fn read(path: &Path) -> Option<String> {
    for wait in [0, 50, 150, 400, 900] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        match std::fs::read(path) {
            Ok(b) => {
                if let Some(b) = b.strip_prefix(&[0xff, 0xfe]) {
                    // What Notepad calls Unicode.
                    return Some(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
                }
                let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b);
                if std::str::from_utf8(b).is_err() {
                    let _ = std::fs::copy(path, path.with_extension("bad"));
                }
                return Some(String::from_utf8_lossy(b).into_owned());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => {}
        }
    }
    let _ = std::fs::rename(path, path.with_extension("bad"));
    None
}

/// Reads a file, or gives the default. A file that makes no sense is kept as `.bad`.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Some(text) = read(path) else { return T::default() };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        let _ = std::fs::rename(path, path.with_extension("bad"));
        T::default()
    })
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    write_atomic(path, serde_json::to_string_pretty(value)?.as_bytes())
}

/// What is there already is not written again: that would only wear the disk.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|b| b == bytes) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    // Or a power cut could leave the new name with nothing behind it.
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// What a timer, an alarm or a reminder does when its time comes, besides telling about it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Then {
    Open,
    Restart,
    ShutDown,
    /// Also for whatever a newer version writes here.
    #[default]
    #[serde(other)]
    Tell,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finish {
    pub then: Then,
    /// The program to open.
    pub app: String,
}
impl Finish {
    /// So many seconds late it is only told about: nobody waits for it any more, and a computer that has just been
    /// switched on or woken up must not shut down.
    pub const LATE: i64 = 90;
    pub fn open(app: &str) -> Self {
        Self { then: Then::Open, app: app.into() }
    }
    pub fn due(&self, late: i64) -> Then {
        match self.then {
            _ if late > Self::LATE => Then::Tell,
            Then::Open if self.app.is_empty() => Then::Tell,
            t => t,
        }
    }
}

/// How often a reminder comes back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Every {
    Day,
    /// From Monday to Friday.
    Workday,
    Week,
    Month,
    Year,
    #[default]
    #[serde(other)]
    Never,
}
impl Every {
    pub const ALL: [Every; 6] = [Every::Never, Every::Day, Every::Workday, Every::Week, Every::Month, Every::Year];
    /// The next day after `day`. `of` is the day of the month it began on: the 31st comes back after February.
    fn after(self, day: Date, of: u8) -> Date {
        let months = |n| {
            let d = Date::new(day.y, day.m, 1).add_months(n);
            Date::new(d.y, d.m, of.max(1).min(d.month_len()))
        };
        match self {
            Every::Never => day,
            Every::Day => day.add(1),
            Every::Workday => (1..=3).map(|n| day.add(n)).find(|d| d.weekday() < 5).unwrap_or(day),
            Every::Week => day.add(7),
            Every::Month => months(1),
            Every::Year => months(12),
        }
    }
}
/// A step of a reminder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub text: String,
    pub done: bool,
}
/// The names the user gave to what holds reminders and notes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelves {
    pub lists: Vec<String>,
    pub folders: Vec<String>,
    /// What stands on the bar as an island of its own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub on_bar: Vec<BarNote>,
}
/// A note, or a list of reminders, that has an island on the bar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarNote {
    /// Which of `Island::NOTES` it is on.
    pub slot: usize,
    pub of: Held,
    /// What the user calls it there; empty for the usual name.
    pub name: String,
    pub color: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Held {
    Note(u64),
    List(String),
}
impl Default for Held {
    fn default() -> Self {
        Held::Note(0)
    }
}

/// A timer that outlives a restart of the program.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTimer {
    pub total: i64,
    /// Milliseconds that were left when it was written down.
    pub left: i64,
    /// That moment, in seconds since 1970.
    pub at: i64,
    pub paused: bool,
    pub focus: bool,
    pub finish: Finish,
}
impl KeptTimer {
    /// Milliseconds left now, if it still runs.
    pub fn now(&self, utc: i64) -> Option<i64> {
        let gone = if self.paused { 0 } else { (utc - self.at).max(0) * 1000 };
        Some(self.left - gone).filter(|l| self.total > 0 && *l > 0)
    }
}

/// Counts up from nothing. It goes by the clock, so it goes on while the program is not there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stopwatch {
    /// Since when it runs, in milliseconds since 1970; `None` while it stands.
    pub since: Option<i64>,
    /// Milliseconds from before that.
    pub gone: i64,
    /// What it showed at the end of each lap.
    pub laps: Vec<i64>,
}
impl Stopwatch {
    pub fn now(&self, ms: i64) -> i64 {
        self.gone + self.since.map_or(0, |s| (ms - s).max(0))
    }
    /// Stop it, or let it go on.
    pub fn toggle(&mut self, ms: i64) {
        self.gone = self.now(ms);
        self.since = if self.since.is_some() { None } else { Some(ms) };
    }
    pub fn lap(&mut self, ms: i64) {
        if self.since.is_some() && self.laps.len() < 99 {
            self.laps.push(self.now(ms));
        }
    }
    /// How long each lap was.
    pub fn each(&self) -> Vec<i64> {
        self.laps.iter().scan(0, |last, l| Some(l - std::mem::replace(last, *l))).collect()
    }
}

/// An alarm that is set: once, at that moment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alarm {
    /// Both in seconds of local time.
    pub at: i64,
    pub set: i64,
    pub finish: Finish,
}
impl Alarm {
    /// The next time the clock shows so many minutes after midnight.
    pub fn next(now: i64, minutes: i64) -> Alarm {
        let day = now - now.rem_euclid(86400);
        let at = day + minutes * 60;
        Alarm { at: if at > now { at } else { at + 86400 }, set: now, finish: Finish::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub done: bool,
    pub day: Date,
    /// When to remind of it, in seconds of local time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    /// It has been told about.
    #[serde(default)]
    pub told: bool,
    #[serde(default)]
    pub finish: Finish,
    #[serde(default)]
    pub every: Every,
    /// The day of the month it began on.
    #[serde(default)]
    pub of: u8,
    /// Its own time, while it is put off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<i64>,
    #[serde(default)]
    pub flag: bool,
    /// The list it is in; empty for none.
    #[serde(default)]
    pub list: String,
    #[serde(default)]
    pub steps: Vec<Step>,
}
impl Todo {
    pub fn new(text: &str, day: Date) -> Self {
        Self { text: text.into(), done: false, day, at: None, told: false, finish: Finish::default(), every: Every::Never, of: 0, own: None, flag: false, list: String::new(), steps: vec![] }
    }
    pub fn remind(text: &str, at: i64) -> Self {
        Self { at: Some(at), ..Self::new(text, Date::of(at)) }
    }
    /// Its moment has come and nothing was said yet.
    pub fn due(&self, now: i64) -> bool {
        !self.done && !self.told && self.at.is_some_and(|a| a <= now)
    }
    /// Another time, or only a day.
    pub fn move_to(&mut self, day: Date, at: Option<i64>) {
        (self.day, self.at, self.told, self.done, self.of, self.own) = (day, at, false, false, 0, None);
    }
    /// Remind of it at another time for once. One that comes back keeps its own for the next.
    pub fn put_off(&mut self, to: i64) {
        self.own = self.own.or(self.at).filter(|_| self.every != Every::Never);
        (self.day, self.at, self.told, self.done) = (Date::of(to), Some(to), false, false);
    }
    fn back_to_its_own(&mut self) {
        if let Some(at) = self.own.take() {
            (self.day, self.at) = (Date::of(at), Some(at));
        }
    }
    fn next(&self) -> (Date, Option<i64>) {
        let day = self.every.after(self.day, if self.of == 0 { self.day.d } else { self.of });
        (day, self.at.map(|a| day.at(0) + a.rem_euclid(86400)))
    }
    /// Go to the first time that is still to come. Nothing happens to one that does not come back.
    pub fn roll(&mut self, now: i64) {
        self.back_to_its_own();
        let of = if self.of == 0 { self.day.d } else { self.of };
        while self.every != Every::Never {
            (self.day, self.at) = self.next();
            if self.at.map_or(self.day.days() > Date::of(now).days(), |a| a > now) {
                break;
            }
        }
        (self.told, self.done, self.of) = (false, false, of);
        self.steps.iter_mut().for_each(|s| s.done = false);
    }
    /// Done, or not after all. One that comes back is done for this time only.
    pub fn tick(&mut self, now: i64) {
        if self.every != Every::Never && !self.done {
            self.roll(now);
        } else {
            self.done ^= true;
        }
    }
    /// One that was told about and left alone comes again at its next time.
    pub fn again(&mut self, now: i64) {
        if self.told && !self.done {
            self.back_to_its_own();
        }
        let of = if self.of == 0 { self.day.d } else { self.of };
        while self.every != Every::Never && self.told && !self.done {
            let (day, at) = self.next();
            if at.is_none_or(|a| a > now) {
                break;
            }
            (self.day, self.at, self.of) = (day, at, of);
            // The last of those that were missed is told about.
            let (_, later) = self.next();
            self.told = later.is_some_and(|a| a <= now);
        }
    }
    /// The words after a `#`.
    pub fn tags(&self) -> impl Iterator<Item = &str> {
        self.text.split_whitespace().filter_map(tag)
    }
    /// What it says without its tags.
    pub fn words(&self) -> String {
        let w: Vec<&str> = self.text.split_whitespace().filter(|w| tag(w).is_none()).collect();
        if w.is_empty() {
            self.text.clone()
        } else {
            w.join(" ")
        }
    }
}

fn tag(word: &str) -> Option<&str> {
    word.strip_prefix('#').map(|t| t.trim_end_matches([',', '.', ';'])).filter(|t| t.starts_with(char::is_alphabetic))
}

/// A note of the user's own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Jot {
    pub id: u64,
    pub text: String,
    /// When it was changed last, in seconds since 1970.
    pub at: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<crate::marks::Mark>,
    /// Files of pictures in the folder of the notes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
    /// The folder it is in; empty for none.
    pub folder: String,
    pub pinned: bool,
}
impl Jot {
    /// The first line that says something, and the one after it.
    pub fn lines(&self) -> (&str, &str) {
        let mut l = self.text.lines().map(|l| l.trim_start_matches(crate::edit::BULLETS).trim()).filter(|l| !l.is_empty());
        (l.next().unwrap_or(""), l.next().unwrap_or(""))
    }
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.pictures.is_empty()
    }
}
/// The notes of a folder, or of all, that hold every word of a query: pinned ones, then the one changed last.
pub fn find_jots(all: &[Jot], query: &str, folder: Option<&str>) -> Vec<u64> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut v: Vec<&Jot> = all
        .iter()
        .filter(|j| {
            let t = j.text.to_lowercase();
            folder.is_none_or(|f| f == j.folder) && words.iter().all(|w| t.contains(w.as_str()))
        })
        .collect();
    v.sort_by_key(|j| std::cmp::Reverse((j.pinned, j.at, j.id)));
    v.into_iter().map(|j| j.id).collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnEvent {
    pub title: String,
    pub start: i64,
    /// Written down with a time, even 00:00; without one it is for the whole day.
    #[serde(default)]
    pub timed: bool,
}

/// How long a game added by hand has been in front, and when it was last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Played {
    pub secs: i64,
    pub last: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScreenTime {
    /// Day → app → seconds.
    pub days: BTreeMap<String, BTreeMap<String, i64>>,
}

impl ScreenTime {
    pub fn add(&mut self, day: Date, app: &str, secs: i64) {
        *self.days.entry(day.key()).or_default().entry(app.to_string()).or_default() += secs;
        let oldest = day.add(-60).key();
        self.days.retain(|k, _| *k >= oldest);
    }
    pub fn total(&self, day: Date) -> i64 {
        self.days.get(&day.key()).map_or(0, |d| d.values().sum())
    }
    pub fn top(&self, day: Date, n: usize) -> Vec<(String, i64)> {
        let mut v: Vec<_> = self.days.get(&day.key()).into_iter().flatten().map(|(a, s)| (a.clone(), *s)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_there_is_not_written_again() {
        let p = std::env::temp_dir().join(format!("glide-same-{}.json", std::process::id()));
        write_atomic(&p, b"one").unwrap();
        let long_ago = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(long_ago).unwrap();
        let written = || std::fs::metadata(&p).unwrap().modified().unwrap();
        write_atomic(&p, b"one").unwrap();
        assert_eq!(written(), long_ago);
        write_atomic(&p, b"two").unwrap();
        assert!(written() > long_ago && std::fs::read(&p).unwrap() == b"two");
        let _ = std::fs::remove_file(&p);
    }
    #[test]
    fn a_timer_goes_on() {
        let t = KeptTimer { total: 600, left: 90_000, at: 1000, paused: false, focus: true, finish: Finish::default() };
        assert_eq!((t.now(1002), t.now(990), t.now(1090)), (Some(88_000), Some(90_000), None));
        assert_eq!(KeptTimer { paused: true, ..t.clone() }.now(5000), Some(90_000));
        assert_eq!(KeptTimer::default().now(0), None);
    }
    #[test]
    fn a_stopwatch_stands_and_goes_on() {
        let mut w = Stopwatch::default();
        w.toggle(1000);
        w.lap(3500);
        w.lap(4000);
        assert_eq!((w.now(6000), w.now(500), w.each()), (5000, 0, vec![2500, 500]));
        w.toggle(6000);
        w.lap(7000);
        assert_eq!((w.now(90_000), w.laps.len()), (5000, 2), "nothing happens while it stands");
        w.toggle(100_000);
        assert_eq!(w.now(101_000), 6000);
    }
    #[test]
    fn an_alarm_is_never_in_the_past() {
        let day = 86400 * 20_000;
        assert_eq!(Alarm::next(day + 3600, 7 * 60 + 30).at, day + 7 * 3600 + 1800);
        assert_eq!(Alarm::next(day + 8 * 3600, 7 * 60 + 30).at, day + 86400 + 7 * 3600 + 1800, "tomorrow");
        assert_eq!(Alarm::next(day + 7 * 3600, 7 * 60).at, day + 86400 + 7 * 3600);
    }
    #[test]
    fn what_comes_late_is_only_told() {
        let off = Finish { then: Then::ShutDown, app: String::new() };
        assert_eq!((off.due(0), off.due(Finish::LATE), off.due(Finish::LATE + 1)), (Then::ShutDown, Then::ShutDown, Then::Tell));
        assert_eq!((Finish::open("x").due(5), Finish::open("").due(5), Finish::default().due(0)), (Then::Open, Then::Tell, Then::Tell));
    }
    #[test]
    fn reads_what_was_written_without_an_end() {
        let a: Alarm = serde_json::from_str(r#"{"at":5,"set":1}"#).unwrap();
        assert_eq!(a.finish, Finish::default());
        let a: Alarm = serde_json::from_str(r#"{"at":5,"set":1,"finish":{"then":"explode","app":""}}"#).unwrap();
        assert_eq!(a.finish.then, Then::Tell, "a word of a newer version does nothing");
        let kept = serde_json::to_string(&Finish { then: Then::ShutDown, app: String::new() }).unwrap();
        assert_eq!((kept.contains("shut-down"), serde_json::from_str::<Finish>(&kept).unwrap().then), (true, Then::ShutDown));
        let t: Todo = serde_json::from_str(r#"{"text":"old","done":false,"day":{"y":2026,"m":1,"d":2}}"#).unwrap();
        assert_eq!(t, Todo::new("old", Date::new(2026, 1, 2)));
    }
    #[test]
    fn reminders_come_back() {
        let day = Date::new(2027, 1, 29); // Friday
        let nine = |d: Date| d.at(540);
        let make = |every, d: Date| Todo { every, told: true, ..Todo::remind("Bins", nine(d)) };
        let mut t = make(Every::Workday, day);
        t.steps = vec![Step { text: "bag".into(), done: true }];
        t.tick(nine(day) + 60);
        assert_eq!((t.day, t.at, t.done, t.told, t.steps[0].done), (day.add(3), Some(nine(day.add(3))), false, false, false));
        // The 31st comes back after February.
        let mut t = make(Every::Month, Date::new(2027, 1, 31));
        t.tick(nine(t.day));
        assert_eq!(t.day, Date::new(2027, 2, 28));
        t.tick(nine(t.day));
        assert_eq!(t.day, Date::new(2027, 3, 31));
        // Done late, it goes to the next time that is still to come.
        let mut t = make(Every::Day, day);
        t.tick(nine(day.add(5)) + 1);
        assert_eq!(t.day, day.add(6));
        // Left alone, it comes again; those missed in between are told about once.
        let mut t = make(Every::Day, day);
        t.again(nine(day) + 3600);
        assert!(t.told && t.day == day);
        t.again(nine(day.add(3)) + 5);
        assert!(t.due(nine(day.add(3)) + 5) && t.day == day.add(3));
        // Once is once.
        let mut t = make(Every::Never, day);
        t.again(nine(day.add(9)));
        t.tick(nine(day));
        assert!(t.done && t.day == day);
        t.tick(nine(day));
        assert!(!t.done);
        // Put off, it keeps its own day and time for the next.
        let mut t = make(Every::Month, Date::new(2027, 1, 31));
        t.put_off(nine(t.day) + 90_000);
        t.put_off(nine(t.day) + 5400);
        assert!(!t.told && t.at != t.own);
        t.roll(nine(Date::new(2027, 2, 1)) + 5400);
        assert_eq!((t.at, t.own), (Some(nine(Date::new(2027, 2, 28))), None));
        // Also when nobody answers the second time.
        let mut t = make(Every::Day, day);
        t.put_off(nine(day) + 600);
        t.told = true;
        t.again(nine(day.add(1)));
        assert!(t.due(nine(day.add(1))) && t.at == Some(nine(day.add(1))));
    }
    #[test]
    fn tags_and_files_of_an_older_version() {
        let t = Todo::new("Milk #shop and #1 bread #Дом,", Date::new(2027, 1, 1));
        assert_eq!((t.tags().collect::<Vec<_>>(), t.words()), (vec!["shop", "Дом"], "Milk and #1 bread".to_string()));
        assert_eq!(Todo::new("#only", t.day).words(), "#only");
        let old: Vec<Todo> = serde_json::from_str(&format!(r#"[{{"text":"a","done":false,"day":{}}}]"#, serde_json::to_string(&t.day).unwrap())).unwrap();
        assert_eq!(old, [Todo::new("a", t.day)]);
        let j: Jot = serde_json::from_str(r#"{"id":3,"text":"☑ x","at":5}"#).unwrap();
        assert_eq!((j.lines().0, j.pinned, j.marks.len()), ("x", false, 0));
    }
    #[test]
    fn a_reminder_is_told_once() {
        let mut t = Todo::remind("call", 1000);
        assert_eq!((t.due(999), t.due(1000)), (false, true));
        t.told = true;
        assert!(!t.due(2000) && !Todo { done: true, told: false, ..t }.due(2000));
        assert!(!Todo::new("no time", Date::of(0)).due(1 << 40));
    }
    #[test]
    fn notes_are_found() {
        let j = |id, text: &str, at| Jot { id, text: text.into(), at, ..Jot::default() };
        let all = [j(1, "\n  Milk\n\nand bread", 5), j(2, "Молоко", 9), j(3, " \n", 1)];
        assert_eq!((all[0].lines(), all[2].lines(), all[2].is_empty()), (("Milk", "and bread"), ("", ""), true));
        assert_eq!((find_jots(&all, "", None), find_jots(&all, "bread MILK", None), find_jots(&all, "молоко", None)), (vec![2, 1, 3], vec![1], vec![2]));
    }
    #[test]
    fn broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-test-{}.json", std::process::id()));
        std::fs::write(&p, "{oops").unwrap();
        let v: Vec<Todo> = load(&p);
        assert!(v.is_empty() && p.with_extension("bad").exists());
        save(&p, &vec![Todo::new("x", Date::new(2026, 1, 2))]).unwrap();
        assert_eq!(load::<Vec<Todo>>(&p).len(), 1);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("bad"));
    }
    #[test]
    fn reads_what_editors_write() {
        let p = std::env::temp_dir().join(format!("smooth-read-{}.txt", std::process::id()));
        let bad = p.with_extension("bad");
        assert_eq!(read(&p), None);
        for (bytes, text, kept) in [(&b"\xef\xbb\xbf\xc5\xbb"[..], "Ż", false), (b"\xff\xfe\x7b\x01a\0", "Ża", false), (b"a = \xaf", "a = \u{fffd}", true)] {
            std::fs::write(&p, bytes).unwrap();
            assert_eq!((read(&p).as_deref(), bad.exists()), (Some(text), kept));
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&bad);
    }
    #[test]
    fn screen_time() {
        let mut s = ScreenTime::default();
        let d = Date::new(2026, 12, 24);
        s.add(d.add(-100), "Old", 5);
        s.add(d, "Edge", 60);
        s.add(d, "Notepad", 90);
        s.add(d, "Edge", 60);
        assert_eq!((s.total(d), s.top(d, 1)), (210, vec![("Edge".into(), 120)]));
        assert_eq!(s.days.len(), 1);
    }
}
