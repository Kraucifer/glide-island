//! Words read from a picture: putting together what several languages made of it, and choosing among them.
use crate::Rect;

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub at: Rect,
    pub line: usize,
}

/// A letter of another alphabet than the Latin one.
fn foreign(c: char) -> bool {
    c.is_alphabetic() && c > '\u{24F}'
}
fn latin(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_alphabetic())
}

/// Every language reads the whole picture, and makes nonsense of the words of the others. The one with an alphabet of
/// its own goes first; the words without a letter of that alphabet are taken from the Latin reading, if there is one.
pub fn merge(all: Vec<(String, Vec<Word>)>) -> Vec<Word> {
    let count = |w: &[Word]| w.iter().map(|w| w.text.chars().filter(|c| foreign(*c)).count()).sum::<usize>();
    let own = all.iter().enumerate().map(|(i, a)| (count(&a.1), i)).filter(|c| c.0 > 0).max_by_key(|c| (c.0, usize::MAX - c.1)).map(|c| c.1);
    let plain = all.iter().position(|a| count(&a.1) == 0 && !a.1.is_empty());
    let (Some(own), Some(plain)) = (own, plain) else {
        return own.or(plain).and_then(|i| all.into_iter().nth(i)).map(|a| a.1).unwrap_or_default();
    };
    let other = &all[plain].1;
    let mut used = vec![false; other.len()];
    let base = &all[own].1;
    let keep: Vec<bool> = base.iter().map(|w| w.text.chars().any(foreign) && !latin(&w.text)).collect();
    let mut out = vec![];
    for (w, good) in base.iter().zip(&keep) {
        if *good {
            out.push(w.clone());
            continue;
        }
        let inside = |a: &Word, b: &Word| b.at.contains(a.at.cx(), a.at.cy());
        // The words it was read as there: parts of it, or one that takes in more than it.
        let found: Vec<usize> = (0..other.len()).filter(|i| inside(&other[*i], w) || inside(w, &other[*i])).collect();
        let theirs = |i: &usize| base.iter().zip(&keep).any(|(b, k)| *k && (inside(&other[*i], b) || inside(b, &other[*i])));
        if found.is_empty() || found.iter().any(theirs) {
            out.push(w.clone());
            continue;
        }
        for i in found {
            if !std::mem::replace(&mut used[i], true) {
                out.push(Word { line: w.line, ..other[i].clone() });
            }
        }
    }
    out
}

/// The words as text: a space between them, a new line where one begins.
pub fn text(words: &[Word]) -> String {
    let mut out = String::new();
    let mut line = None;
    for w in words {
        if let Some(l) = line {
            out.push(if l == w.line { ' ' } else { '\n' });
        }
        out += &w.text;
        line = Some(w.line);
    }
    out
}

/// The word nearest to a point, as dragging over text goes: first its line, then the word in it.
pub fn nearest(words: &[Word], x: f32, y: f32) -> Option<usize> {
    let off = |v: f32, a: f32, b: f32| (a - v).max(v - b).max(0.0);
    let far = |w: &Word| (off(y, w.at.y, w.at.bottom()) * 4.0 + off(x, w.at.x, w.at.right()), (w.at.cx() - x).abs());
    (0..words.len()).min_by(|a, b| far(&words[*a]).partial_cmp(&far(&words[*b])).unwrap_or(std::cmp::Ordering::Equal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect;
    fn line(n: usize, words: &[(&str, f32, f32)]) -> Vec<Word> {
        words.iter().map(|w| Word { text: w.0.into(), at: rect(w.1, n as f32 * 20.0, w.2, 14.0), line: n }).collect()
    }
    #[test]
    fn each_word_from_the_language_that_can_read_it() {
        let ru = [
            line(0, &[("для", 0.0, 30.0), ("VisuaI", 40.0, 50.0), ("Studio", 100.0, 50.0)]),
            line(1, &[("The", 0.0, 30.0), ("foxjumps", 40.0, 80.0)]),
            line(2, &[("файл", 0.0, 30.0), ("conf19.toml", 40.0, 80.0)]),
        ]
        .concat();
        let en = [
            line(0, &[("ang", 0.0, 30.0), ("Visual", 40.0, 50.0), ("Studio", 100.0, 50.0)]),
            line(1, &[("The", 0.0, 30.0), ("fox", 40.0, 30.0), ("jumps", 75.0, 45.0)]),
            line(2, &[("Qarn", 0.0, 30.0), ("config.toml", 40.0, 80.0)]),
        ]
        .concat();
        for all in [vec![("en-US".to_string(), en.clone()), ("ru".to_string(), ru.clone())], vec![("ru".into(), ru.clone()), ("en-US".into(), en.clone())]] {
            assert_eq!(text(&merge(all)), "для Visual Studio\nThe fox jumps\nфайл config.toml");
        }
        // Alone, or with nothing in another alphabet, a reading stays as it is.
        assert_eq!(merge(vec![("ru".into(), ru.clone())]), ru);
        assert_eq!(merge(vec![("en-US".into(), en.clone()), ("de".into(), line(0, &[("x", 0.0, 9.0)]))]), en);
        assert!(merge(vec![]).is_empty() && merge(vec![("en".into(), vec![])]).is_empty());
    }
    #[test]
    fn a_word_that_takes_in_two() {
        let ru = line(0, &[("код", 0.0, 30.0), ("/", 40.0, 6.0), ("/", 47.0, 6.0)]);
        let en = line(0, &[("koa", 0.0, 30.0), ("//", 40.0, 13.0)]);
        assert_eq!(text(&merge(vec![("en".into(), en), ("ru".into(), ru.clone())])), "код //");
        // One that takes in a word that was read well does not count.
        let en = line(0, &[("koa//", 0.0, 53.0)]);
        assert_eq!(text(&merge(vec![("en".into(), en), ("ru".into(), ru)])), "код / /");
    }
    #[test]
    fn the_word_under_the_pointer() {
        let w = [line(0, &[("a", 0.0, 30.0), ("b", 40.0, 30.0)]), line(1, &[("c", 0.0, 30.0)])].concat();
        assert_eq!([(5.0, 5.0), (200.0, 6.0), (60.0, 24.0), (-9.0, 90.0)].map(|p| nearest(&w, p.0, p.1)), [Some(0), Some(1), Some(2), Some(2)]);
        assert_eq!(nearest(&[], 0.0, 0.0), None);
    }
}
