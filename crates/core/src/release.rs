//! New versions: what GitHub says about the newest one, and what is remembered from one run to the next.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Where releases come from.
pub const REPO: &str = "Kraucifer/glide-island";
/// The file of a release that is the program.
const FILE: &str = "glide-island.exe";
/// Nothing this program has a reason to be bigger than.
pub const LARGEST: u64 = 64 << 20;

/// The version of Smooth this modification is made from. The second number of our own version counts the rounds of
/// changes made since.
pub const BASE: &str = "0.5.0";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);
impl Version {
    /// `0.2.0`, also with a `v` in front. A beta has more after that and is not for everybody, so it is none.
    pub fn parse(s: &str) -> Option<Version> {
        let mut n = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
        let v = Version(n.next()??, n.next()??, n.next()??);
        n.next().is_none().then_some(v)
    }
    /// The one that is running.
    pub fn own() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default()
    }
    /// For people: a last number of 0 goes without saying. Programs compare the whole of it.
    pub fn name(&self) -> String {
        match self.2 {
            0 => format!("{}.{}", self.0, self.1),
            _ => self.to_string(),
        }
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// The number of a version, where there are several.
    Version(String),
    Head(String),
    Item(String),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: Vec<Note>,
    /// Where the program can be fetched, and the same for somebody who has signed in.
    pub url: String,
    pub api: String,
    pub size: u64,
    /// SHA-256 in small hexadecimal letters.
    pub sum: String,
    pub page: String,
}

/// The answer of `/repos/…/releases/latest`. A release that lacks anything needed to check the file is none.
pub fn read(json: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if ["draft", "prerelease"].iter().any(|k| v.get(k).and_then(Value::as_bool).unwrap_or(false)) {
        return None;
    }
    let file = v.get("assets")?.as_array()?.iter().find(|a| text(a, "name") == FILE)?;
    let digest = text(file, "digest").to_lowercase();
    let r = Release {
        version: Version::parse(&text(&v, "tag_name"))?,
        notes: notes(&text(&v, "body")),
        url: text(file, "browser_download_url"),
        api: text(file, "url"),
        size: file.get("size")?.as_u64()?,
        sum: digest.strip_prefix("sha256:")?.into(),
        page: text(&v, "html_url"),
    };
    let ours = r.url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
        && r.api.starts_with(&format!("https://api.github.com/repos/{REPO}/releases/assets/"))
        && r.page.starts_with(&format!("https://github.com/{REPO}/releases/"));
    let whole = r.sum.len() == 64 && r.sum.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=LARGEST).contains(&r.size);
    (ours && whole).then_some(r)
}

/// What has changed, as it was when this program was made: in Russian and in English.
const LOGS: [(&str, &str, &str); 2] = [("ru", "docs/ru/CHANGELOG.md", include_str!("../../../docs/ru/CHANGELOG.md")), ("en", "CHANGELOG.md", include_str!("../../../CHANGELOG.md"))];
fn log(code: &str) -> &'static (&'static str, &'static str, &'static str) {
    LOGS.iter().find(|l| l.0 == code).unwrap_or(&LOGS[1])
}
/// Where the whole of it can be read.
pub fn log_page(code: &str) -> String {
    format!("https://github.com/{REPO}/blob/main/{}", log(code).1)
}
/// What is new in `own` for somebody who had `before`; without that, only what is new in `own` itself.
pub fn news(code: &str, before: Option<Version>, own: Version) -> Vec<Note> {
    let version = |s: &str| Version::parse(s).or_else(|| Version::parse(&format!("{}.0", s.trim())));
    let before = before.filter(|b| *b < own);
    let parts: Vec<(Version, &str)> = log(code)
        .2
        .split("\n## ")
        .skip(1)
        .filter_map(|p| {
            let (head, text) = p.split_once('\n')?;
            Some((version(head)?, text))
        })
        // What Smooth itself had to say of its versions is not news of this program.
        .filter(|(v, _)| v.0 > 0 && *v <= own && before.map_or(*v == own, |b| *v > b))
        .collect();
    let many = parts.len() > 1;
    parts.into_iter().flat_map(|(v, text)| many.then(|| Note::Version(v.name())).into_iter().chain(notes(text))).collect()
}

/// The Markdown of a release as plain lines.
fn notes(md: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    // Whether the next line still belongs to the last one.
    let mut on = false;
    for l in md.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("<!--") {
            on = false;
        } else if l.starts_with('#') {
            v.push(Note::Head(plain(l.trim_start_matches('#'))));
            on = false;
        } else if let Some(t) = l.strip_prefix("- ").or(l.strip_prefix("* ")) {
            v.push(Note::Item(plain(t)));
            on = true;
        } else if let (true, Some(Note::Item(t) | Note::Text(t))) = (on, v.last_mut()) {
            *t = format!("{t} {}", plain(l));
        } else {
            v.push(Note::Text(plain(l)));
            on = true;
        }
    }
    v.retain(|n| !matches!(n, Note::Version(t) | Note::Head(t) | Note::Item(t) | Note::Text(t) if t.is_empty()));
    v.truncate(60);
    v
}
/// Without the signs that make words bold, and with links reduced to their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let Some((b, c)) = rest[a..].find("](").and_then(|b| Some((a + b, a + b + rest[a + b..].find(')')?))) else { break };
        out += &rest[..a];
        out += &rest[a + 1..b];
        rest = &rest[c + 1..];
    }
    out += rest;
    out.replace("**", "").replace('`', "").trim().chars().take(400).collect()
}

/// How long a word about a new version is enough for, in seconds.
const AGAIN: i64 = 3 * 24 * 60 * 60;

/// Kept in `update.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The version that ran last.
    pub ran: String,
    /// The one before the last update.
    pub before: String,
    /// The newest one the user was told about, and when.
    pub told: String,
    pub told_at: i64,
    /// One that did not start and was taken back.
    pub failed: String,
    /// The same, kept: it is never put in place again without being asked for.
    pub bad: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Updated,
    Failed(String),
}
impl Memory {
    /// Called once at every start: is there something to say about the version now running?
    pub fn begin(&mut self, own: Version) -> Option<News> {
        let was = Version::parse(&std::mem::replace(&mut self.ran, own.to_string()));
        match std::mem::take(&mut self.failed) {
            f if !f.is_empty() => {
                self.bad = f.clone();
                Some(News::Failed(f))
            }
            _ => was.filter(|w| *w < own).map(|w| {
                self.before = w.to_string();
                News::Updated
            }),
        }
    }
    /// Whether to tell about this version now: once in three days, for as long as it is not in place.
    pub fn tell(&mut self, v: Version, now: i64) -> bool {
        // A clock that was set back does not silence it for longer.
        let due = self.told.is_empty() || !(0..AGAIN).contains(&(now - self.told_at));
        if due {
            self.seen(v, now);
        }
        due
    }
    /// The user has it before their eyes.
    pub fn seen(&mut self, v: Version, now: i64) {
        (self.told, self.told_at) = (v.to_string(), now);
    }
    /// Whether it may be put in place by itself.
    pub fn trusts(&self, v: Version) -> bool {
        Version::parse(&self.bad) != Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = serde_json::json!({
            "tag_name": "v0.3.0", "draft": false, "prerelease": false, "html_url": "https://github.com/Kraucifer/glide-island/releases/tag/v0.3.0",
            "body": "## New\r\n\r\n- **Updates** from the [program](https://x.y/z) itself,\r\n  with `notes`\r\n* Second\r\n\r\nThanks!\r\n",
            "assets": [{
                "name": "glide-island.exe", "size": 3000000, "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
                "url": "https://api.github.com/repos/Kraucifer/glide-island/releases/assets/1",
                "browser_download_url": "https://github.com/Kraucifer/glide-island/releases/download/v0.3.0/glide-island.exe",
            }],
        });
        change(&mut v);
        read(&v.to_string())
    }

    #[test]
    fn versions() {
        let v = |s| Version::parse(s);
        assert_eq!(v("v0.2.10"), Some(Version(0, 2, 10)));
        assert!(v("0.2.10") > v("0.2.9") && v("1.0.0") > v("0.99.99"));
        for bad in ["", "v", "1.2", "1.2.3.4", "0.3.0-beta", "1.+2.3", "1.2.99999999999"] {
            assert_eq!(v(bad), None, "{bad}");
        }
        assert_eq!(Version::own().to_string(), env!("CARGO_PKG_VERSION"));
        assert!(Version::own() > v(BASE).unwrap());
        assert_eq!((v("1.77.0").unwrap().name(), v("1.77.2").unwrap().name()), ("1.77".into(), "1.77.2".into()));
    }
    #[test]
    fn a_release() {
        let r = answer(|_| {}).unwrap();
        assert_eq!((r.version, r.size), (Version(0, 3, 0), 3_000_000));
        assert!(r.sum.starts_with("ba7816bf"));
        assert_eq!(r.notes, [Note::Head("New".into()), Note::Item("Updates from the program itself, with notes".into()), Note::Item("Second".into()), Note::Text("Thanks!".into())]);
    }
    /// Whatever cannot be checked, or comes from somewhere else, is not offered.
    #[test]
    fn not_a_release() {
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["assets"][0]["name"] = "smooth-arm64.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = Value::Null), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = "sha256:12".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["size"] = (1u64 << 40).into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "https://github.com/Kraucifer/glide-island-shell/releases/download/v0.3.0/glide-island.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "http://github.com/Kraucifer/glide-island/releases/download/v0.3.0/glide-island.exe".into()), None);
        assert_eq!(read(r#"{"message": "Not Found"}"#), None);
    }
    #[test]
    fn told_once_in_three_days() {
        let (mut m, day) = (Memory::default(), 86_400);
        let (a, b, t) = (Version(0, 3, 0), Version(0, 3, 1), 1_800_000_000);
        assert!(m.tell(a, t) && !m.tell(a, t + 60) && !m.tell(a, t + 3 * day - 1));
        assert!(!m.tell(b, t + day), "a newer one waits its turn as well");
        assert!(m.tell(b, t + 3 * day) && !m.tell(b, t + 4 * day) && m.tell(b, t + 6 * day));
        m.seen(b, t + 7 * day);
        assert!(!m.tell(b, t + 9 * day), "seen in the settings");
        assert!(m.tell(b, t), "the clock was set back");
    }
    #[test]
    fn what_is_new() {
        let own = Version::own();
        for (code, name, text) in LOGS {
            assert!(text.contains(&format!("\n## {}\n", own.name())) || text.contains(&format!("\r\n## {}\r\n", own.name())), "{name} says nothing of this version");
            let one = news(code, None, own);
            assert!(one.iter().any(|n| matches!(n, Note::Item(_))) && !one.iter().any(|n| matches!(n, Note::Version(_))), "{name}");
            let all = news(code, Some(Version(0, 5, 0)), own);
            let seen: Vec<_> = all.iter().filter_map(|n| if let Note::Version(v) = n { Some(v.as_str()) } else { None }).collect();
            assert_eq!((seen.first().copied(), seen.last().copied()), (Some(own.name().as_str()), Some("1.77")), "newest first, and nothing of Smooth");
            assert_eq!(news(code, Some(own), own), one, "started again");
        }
        assert_eq!(news("de", None, own), news("en", None, own));
        assert!(log_page("ru").ends_with("/docs/ru/CHANGELOG.md") && log_page("fr").ends_with("/main/CHANGELOG.md"));
    }
    #[test]
    fn after_an_update() {
        let mut m = Memory::default();
        // The very first start is no update.
        assert_eq!(m.begin(Version(0, 2, 0)), None);
        assert_eq!(m.begin(Version(0, 3, 0)), Some(News::Updated));
        assert_eq!(m.begin(Version(0, 3, 0)), None);
        assert_eq!(m.before, "0.2.0", "for as long as this one runs");
        // Back to an old one by hand.
        assert_eq!(m.begin(Version(0, 2, 0)), None);
        m.failed = "0.3.1".into();
        assert_eq!(m.begin(Version(0, 2, 0)), Some(News::Failed("0.3.1".into())));
        assert!(!m.trusts(Version(0, 3, 1)) && m.trusts(Version(0, 3, 2)));
        assert_eq!(m.begin(Version(0, 2, 0)), None);
    }
}
