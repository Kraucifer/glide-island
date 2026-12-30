//! The words of a song, as LRCLIB has them: lines with the time each is sung at, or only the lines.
use crate::search::encode;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    /// When each line begins, in seconds; empty when nobody has written that down.
    pub times: Vec<f64>,
    pub lines: Vec<String>,
}
impl Lyrics {
    /// The line being sung, if any has begun.
    pub fn at(&self, secs: f64) -> Option<usize> {
        self.times.partition_point(|t| *t <= secs).checked_sub(1)
    }
    /// How long it is until the next line, in seconds.
    pub fn next(&self, secs: f64) -> Option<f64> {
        self.times.get(self.times.partition_point(|t| *t <= secs)).map(|t| t - secs)
    }
}

const HOME: &str = "https://lrclib.net/api";

/// Where that very recording is asked for. Without a length it is any recording of the song.
pub fn exact(title: &str, artist: &str, secs: f64) -> String {
    let long = if (1.0..=3600.0).contains(&secs) { format!("&duration={}", secs.round()) } else { String::new() };
    format!("{HOME}/get?track_name={}&artist_name={}{long}", encode(title), encode(artist))
}
pub fn similar(title: &str, artist: &str) -> String {
    format!("{HOME}/search?track_name={}&artist_name={}", encode(title), encode(artist))
}

/// The words in one answer. None for a piece without words.
pub fn read(v: &Value) -> Option<Lyrics> {
    if let Some(l) = v["syncedLyrics"].as_str().map(timed).filter(|l| !l.lines.is_empty()) {
        return Some(l);
    }
    let lines: Vec<String> = v["plainLyrics"].as_str()?.trim().lines().map(|l| l.trim().to_string()).collect();
    lines.iter().any(|l| !l.is_empty()).then_some(Lyrics { times: vec![], lines })
}
/// Of several recordings the one closest in length, those with times first. One of quite another length is another song.
pub fn best(list: &Value, secs: f64) -> Option<Lyrics> {
    let off = |v: &Value| v["duration"].as_f64().filter(|_| secs > 0.0).map_or(0.0, |d| (d - secs).abs());
    let mut all: Vec<_> = list.as_array()?.iter().filter(|v| off(v) <= 10.0).filter_map(|v| Some((off(v), read(v)?))).collect();
    // Times fit only a recording that is as long.
    for (off, l) in &mut all {
        if *off > 3.0 {
            l.times.clear();
        }
    }
    all.sort_by(|a, b| a.1.times.is_empty().cmp(&b.1.times.is_empty()).then(a.0.total_cmp(&b.0)));
    Some(all.into_iter().next()?.1)
}

/// `[01:02.50]Words`; a line sung more than once may have several times.
fn timed(text: &str) -> Lyrics {
    let mut all = vec![];
    for line in text.lines() {
        let (mut rest, mut at) = (line.trim(), vec![]);
        while let Some((stamp, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(t) = time(stamp) else { break };
            at.push(t);
            rest = after.trim_start();
        }
        all.extend(at.into_iter().map(|t| (t, rest.to_string())));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    if all.iter().all(|l| l.1.is_empty()) {
        return Lyrics::default();
    }
    let (times, lines) = all.into_iter().unzip();
    Lyrics { times, lines }
}
fn time(s: &str) -> Option<f64> {
    let (m, s) = s.split_once(':')?;
    let (m, s) = (m.parse::<u32>().ok()?, s.parse::<f64>().ok()?);
    (0.0..60.0).contains(&s).then_some(m as f64 * 60.0 + s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_come_at_their_time() {
        let l = timed("[ar: Somebody]\n[00:10.00]One\n[00:20.5][00:40]Again\n\n[00:30.00]\nno time");
        assert_eq!((l.times.clone(), l.lines.clone()), (vec![10.0, 20.5, 30.0, 40.0], ["One", "Again", "", "Again"].map(String::from).to_vec()));
        assert_eq!((l.at(5.0), l.at(10.0), l.at(29.0), l.at(99.0)), (None, Some(0), Some(1), Some(3)));
        assert_eq!((l.next(5.0), l.next(99.0)), (Some(5.0), None));
        for odd in ["", "[", "[]", "[aa:bb]x", "[00:99]x", "[-1:00]x", "[00:nan]x", "[00:inf]x"] {
            assert_eq!(timed(odd), Lyrics::default(), "{odd}");
        }
    }
    #[test]
    fn the_right_recording_is_taken() {
        let v: Value = serde_json::from_str(
            r#"[{"duration":100,"plainLyrics":"far"},{"duration":201,"plainLyrics":"plain"},{"duration":207,"syncedLyrics":"[00:01]late"},
            {"duration":202,"syncedLyrics":"[00:01]near"},{"duration":200,"instrumental":true,"plainLyrics":null,"syncedLyrics":null}]"#,
        )
        .unwrap();
        assert_eq!(best(&v, 200.0).unwrap(), Lyrics { times: vec![1.0], lines: vec!["near".into()] });
        assert_eq!(best(&v, 211.0).unwrap(), Lyrics { times: vec![], lines: vec!["late".into()] }, "words yes, times no");
        assert_eq!((best(&v, 500.0), best(&Value::Null, 0.0)), (None, None));
        assert_eq!(read(&serde_json::json!({ "plainLyrics": " \n " })), None);
    }
    #[test]
    fn names_go_into_the_address_whole() {
        assert_eq!(exact("A & B", "Мы", 200.4), "https://lrclib.net/api/get?track_name=A%20%26%20B&artist_name=%D0%9C%D1%8B&duration=200");
        assert!(!exact("A", "B", 0.0).contains("duration") && !exact("A", "B", 4000.0).contains("duration"));
    }
}
