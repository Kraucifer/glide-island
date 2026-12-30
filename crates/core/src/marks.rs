//! How parts of a note look: ranges of characters that move along as the text is written.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Look {
    Title,
    Italic,
    Underline,
    Strike,
    #[default]
    #[serde(other)]
    Bold,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub from: usize,
    pub to: usize,
    pub look: Look,
}

/// A change of a text: at which character, how many went and how many came.
pub type Change = (usize, usize, usize);

/// What has to change in `a` to make it `b`.
pub fn change(a: &str, b: &str) -> Change {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let most = a.len().min(b.len()) - head;
    let tail = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(x, y)| x == y).count();
    (head, a.len() - head - tail, b.len() - head - tail)
}

/// The marks after a change. What is written right behind a mark belongs to it, what is written in front does not.
pub fn moved(all: &mut Vec<Mark>, (at, gone, came): Change) {
    for m in all.iter_mut() {
        let end = at + gone;
        m.from = if m.from >= end { m.from - gone + came } else { m.from.min(at) };
        m.to = if m.to >= end { m.to - gone + came } else { m.to.min(at) };
    }
    all.retain(|m| m.from < m.to);
}

/// Whether all of a range looks like this.
pub fn covered(all: &[Mark], (from, to): (usize, usize), look: Look) -> bool {
    let mut at = from;
    while let Some(m) = all.iter().find(|m| m.look == look && m.from <= at && at < m.to) {
        at = m.to;
        if at >= to {
            return true;
        }
    }
    false
}

/// Make a range look like this, or no longer when all of it does already.
pub fn toggle(all: &mut Vec<Mark>, (from, to): (usize, usize), look: Look) {
    if from >= to {
        return;
    }
    let off = covered(all, (from, to), look);
    let (same, mut rest): (Vec<Mark>, Vec<Mark>) = all.iter().partition(|m| m.look == look);
    if off {
        for m in same {
            rest.extend([Mark { to: m.to.min(from), ..m }, Mark { from: m.from.max(to), ..m }].into_iter().filter(|m| m.from < m.to));
        }
    } else {
        let (mut a, mut b) = (from, to);
        for m in same {
            if m.to < a || m.from > b {
                rest.push(m);
            } else {
                (a, b) = (a.min(m.from), b.max(m.to));
            }
        }
        rest.push(Mark { from: a, to: b, look });
    }
    rest.sort_by_key(|m| (m.from, m.look));
    *all = rest;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(from: usize, to: usize) -> Mark {
        Mark { from, to, look: Look::Bold }
    }
    #[test]
    fn marks_follow_the_text() {
        let go = |c: Change| {
            let mut v = vec![m(3, 6)];
            moved(&mut v, c);
            v
        };
        assert_eq!(go((0, 0, 2)), [m(5, 8)], "written before it");
        assert_eq!(go((3, 0, 1)), [m(4, 7)], "right in front");
        assert_eq!(go((6, 0, 1)), [m(3, 7)], "right behind");
        assert_eq!(go((8, 0, 1)), [m(3, 6)]);
        assert_eq!(go((4, 1, 0)), [m(3, 5)]);
        assert_eq!(go((2, 2, 0)), [m(2, 4)]);
        assert_eq!(go((3, 3, 0)), []);
        assert_eq!(go((0, 9, 0)), []);
    }
    #[test]
    fn what_changed() {
        assert_eq!(change("abc", "abXc"), (2, 0, 1));
        assert_eq!(change("aaa", "aa"), (2, 1, 0));
        assert_eq!(change("", "ы"), (0, 0, 1));
        assert_eq!(change("same", "same"), (4, 0, 0));
    }
    #[test]
    fn a_look_goes_on_and_off() {
        let mut v = vec![];
        toggle(&mut v, (2, 5), Look::Bold);
        toggle(&mut v, (4, 8), Look::Bold);
        assert_eq!(v, [m(2, 8)], "they grow together");
        toggle(&mut v, (4, 5), Look::Bold);
        assert_eq!(v, [m(2, 4), m(5, 8)]);
        assert!(!covered(&v, (2, 8), Look::Bold) && covered(&v, (5, 8), Look::Bold));
        toggle(&mut v, (2, 8), Look::Italic);
        assert_eq!(v.len(), 3, "one look leaves the other alone");
        toggle(&mut v, (3, 3), Look::Bold);
        assert_eq!(v.len(), 3);
    }
}
