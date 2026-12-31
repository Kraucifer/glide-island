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

/// A place between two letters: the word, and how many of its letters stand before it.
pub type Caret = (usize, usize);
/// What is chosen: from one such place up to another.
pub type Span = (Caret, Caret);

pub fn letters(w: &Word) -> usize {
    w.text.chars().count()
}
/// Whole words, from one to another, whichever comes first.
pub fn whole(words: &[Word], a: usize, b: usize) -> Span {
    let (a, b) = (a.min(b), a.max(b));
    ((a, 0), (b, words.get(b).map_or(0, letters)))
}
/// Which letters of a word are in it.
pub fn within(words: &[Word], i: usize, (a, b): Span) -> std::ops::Range<usize> {
    if i < a.0 || i > b.0 {
        return 0..0;
    }
    let n = letters(&words[i]);
    let (from, to) = (if i == a.0 { a.1.min(n) } else { 0 }, if i == b.0 { b.1.min(n) } else { n });
    from..to.max(from)
}
/// The words with only the letters that are chosen; a word none of whose letters are is left out.
pub fn cut(words: &[Word], span: Span) -> Vec<Word> {
    let some = |i: usize| {
        let r = within(words, i, span);
        (!r.is_empty()).then(|| Word { text: words[i].text.chars().skip(r.start).take(r.len()).collect(), ..words[i].clone() })
    };
    (0..words.len()).filter_map(some).collect()
}

/// About how wide a letter is beside the others.
fn wide(c: char) -> f32 {
    match c {
        'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | '`' | '’' | 'і' | 'ї' | 'І' | 'Ї' => 0.5,
        'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '-' | '"' | '“' | '”' | '*' | '°' => 0.65,
        'm' | 'w' | 'ш' | 'щ' | 'ж' | 'м' | 'ю' | 'ы' | 'ф' | '—' => 1.45,
        'W' | 'M' | 'Ш' | 'Щ' | 'Ж' | 'Ю' | 'Ф' | 'Ы' | '@' | '%' | '…' => 1.75,
        c if c > '\u{2E80}' => 2.0,
        c if c.is_uppercase() => 1.25,
        _ => 1.0,
    }
}
/// Where the letters of a word begin and end, from its left edge to its right one. Only the word as a whole was
/// found in the picture, so its letters are guessed from their widths, and each border goes to the emptiest column
/// near it. `ink` says how much there is in a column of the picture, from 0 to 1.
pub fn edges(w: &Word, ink: impl Fn(i32) -> f32) -> Vec<f32> {
    let sizes: Vec<f32> = w.text.chars().map(wide).collect();
    let mut left: f32 = sizes.iter().sum();
    let (mut x, end) = (w.at.x, w.at.right());
    let mut out = vec![x];
    for (i, s) in sizes.iter().enumerate() {
        if i + 1 == sizes.len() {
            out.push(end);
            break;
        }
        let unit = (end - x) / left;
        let (guess, reach) = (x + s * unit, 0.5 * unit * s.min(sizes[i + 1]).max(0.7));
        // The middle of a column is half a pixel further.
        let cost = |c: i32| ink(c) + 0.35 * (c as f32 + 0.5 - guess).abs() / reach.max(0.5);
        let (from, to) = ((guess - reach).max(x + 0.5).floor() as i32, (guess + reach).min(end - 0.5).floor() as i32);
        let at = (from..=to).filter(|c| *c as f32 + 0.5 > x).min_by(|a, b| cost(*a).total_cmp(&cost(*b)));
        x = at.map_or(guess, |c| c as f32 + 0.5);
        left -= s;
        out.push(x);
    }
    out
}
/// The place between letters nearest to `x`.
pub fn between(edges: &[f32], x: f32) -> usize {
    (0..edges.len()).min_by(|a, b| (edges[*a] - x).abs().total_cmp(&(edges[*b] - x).abs())).unwrap_or(0)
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
    fn some_letters_of_a_word() {
        let w = [line(0, &[("Привет", 0.0, 60.0), ("мир", 70.0, 30.0)]), line(1, &[("c", 0.0, 30.0)])].concat();
        let some = |a, b| text(&cut(&w, (a, b)));
        assert_eq!([some((0, 1), (0, 3)), some((0, 4), (1, 2)), some((1, 1), (2, 1)), some((0, 6), (1, 0))], ["ри", "ет ми", "ир\nc", ""]);
        assert_eq!((text(&cut(&w, whole(&w, 1, 0))), cut(&w, whole(&w, 0, 2))), ("Привет мир".into(), w.clone()));
        assert!(cut(&[], whole(&[], 0, 0)).is_empty());
    }
    #[test]
    fn the_borders_of_letters() {
        // With nothing to see they stand as wide as such letters are; of two columns as near it is the first.
        let w = line(0, &[("aila", 10.0, 60.0)]).remove(0);
        assert_eq!(edges(&w, |_| 0.0), [10.0, 29.5, 39.5, 49.5, 70.0]);
        // Gaps at 27 and 45 are found, though the guess was beside them.
        let e = edges(&w, |c| if matches!(c, 27 | 41 | 52) { 0.0 } else { 1.0 });
        assert_eq!(e, [10.0, 27.5, 41.5, 52.5, 70.0]);
        assert_eq!([0.0, 20.0, 40.0, 90.0].map(|x| between(&e, x)), [0, 1, 2, 4]);
        // One letter, none, and more letters than pixels.
        assert_eq!(edges(&Word { text: "x".into(), ..w.clone() }, |_| 0.0), [10.0, 70.0]);
        assert_eq!(edges(&Word { text: String::new(), ..w.clone() }, |_| 0.0), [10.0]);
        let e = edges(&Word { text: "crowded".into(), at: rect(5.0, 0.0, 3.0, 9.0), line: 0 }, |_| 1.0);
        assert!(e.len() == 8 && e.windows(2).all(|p| p[0] <= p[1]) && e[7] == 8.0, "{e:?}");
    }
    #[test]
    fn the_word_under_the_pointer() {
        let w = [line(0, &[("a", 0.0, 30.0), ("b", 40.0, 30.0)]), line(1, &[("c", 0.0, 30.0)])].concat();
        assert_eq!([(5.0, 5.0), (200.0, 6.0), (60.0, 24.0), (-9.0, 90.0)].map(|p| nearest(&w, p.0, p.1)), [Some(0), Some(1), Some(2), Some(2)]);
        assert_eq!(nearest(&[], 0.0, 0.0), None);
    }
}
