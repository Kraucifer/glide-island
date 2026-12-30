//! A text field without the drawing. Positions count characters, not bytes.

/// What a line of a list on a page begins with, before a space: a box, a ticked box, a dot.
pub const BULLETS: [char; 3] = ['☐', '☑', '•'];

/// Text an input method is still putting together, shown at the caret.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preedit {
    pub text: String,
    /// The caret inside of it.
    pub cursor: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBox {
    pub text: String,
    pub caret: usize,
    /// The other end of the selection.
    pub anchor: usize,
    /// Not yet part of `text`.
    pub preedit: Option<Preedit>,
    /// A page rather than a line: breaks stay.
    pub page: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}

impl TextBox {
    pub fn new(text: &str) -> Self {
        let n = text.chars().count();
        Self { text: text.into(), caret: n, anchor: n, ..Self::default() }
    }
    /// With as many lines as there are.
    pub fn page(text: &str) -> Self {
        Self { page: true, ..Self::new(text) }
    }
    fn composed(&self) -> Option<&Preedit> {
        self.preedit.as_ref().filter(|p| !p.text.is_empty())
    }
    pub fn composing(&self) -> bool {
        self.composed().is_some()
    }
    /// The text as it is drawn, with what is being put together at the caret.
    pub fn shown(&self) -> String {
        match self.composed() {
            Some(p) => self.before(self.caret) + &p.text + &self.text.chars().skip(self.caret).collect::<String>(),
            None => self.text.clone(),
        }
    }
    /// The caret in `shown`.
    pub fn shown_caret(&self) -> usize {
        self.caret + self.composed().map_or(0, |p| p.cursor)
    }
    /// What is being put together, as a range in `shown`.
    pub fn composed_at(&self) -> Option<(usize, usize)> {
        self.composed().map(|p| (self.caret, self.caret + p.text.chars().count()))
    }
    /// An empty text takes it back.
    pub fn compose(&mut self, s: &str, cursor: usize) {
        let text: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        if text.is_empty() {
            self.preedit = None;
            return;
        }
        let (a, b) = self.selection();
        if a != b {
            self.replace(a, b, "");
        }
        let cursor = cursor.min(text.chars().count());
        self.preedit = Some(Preedit { text, cursor });
    }
    /// The input method is done, with this.
    pub fn commit(&mut self, s: &str) {
        self.preedit = None;
        if !s.is_empty() {
            self.insert(s);
        }
    }
    pub fn len(&self) -> usize {
        self.text.chars().count()
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
    pub fn set(&mut self, text: &str) {
        *self = Self { page: self.page, ..Self::new(text) };
    }
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    pub fn selected(&self) -> String {
        let (a, b) = self.selection();
        self.text.chars().skip(a).take(b - a).collect()
    }
    /// The text before a position, for measuring.
    pub fn before(&self, at: usize) -> String {
        self.text.chars().take(at).collect()
    }
    fn replace(&mut self, a: usize, b: usize, with: &str) {
        self.preedit = None;
        let tail: String = self.text.chars().skip(b).collect();
        self.text = self.before(a) + with + &tail;
        self.caret = a + with.chars().count();
        self.anchor = self.caret;
    }
    pub fn insert(&mut self, s: &str) {
        let clean: String = if self.page {
            s.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ").chars().filter(|c| *c == '\n' || !c.is_control()).collect()
        } else {
            // One line only: pasted line breaks become spaces.
            s.trim_end_matches(['\r', '\n']).replace("\r\n", " ").chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
        };
        let (a, b) = self.selection();
        // Nothing that is typed here is longer; a whole log pasted by mistake is.
        let most: usize = if self.page { 20_000 } else { 2000 };
        let clean: String = clean.chars().take(most.saturating_sub(self.len() - (b - a))).collect();
        self.replace(a, b, &clean);
    }
    /// Where the line of a character begins and ends.
    fn line(&self, at: usize) -> (usize, usize) {
        let c: Vec<char> = self.text.chars().collect();
        let from = c[..at.min(c.len())].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
        (from, c[from..].iter().position(|c| *c == '\n').map_or(c.len(), |i| from + i))
    }
    fn bullet(&self, from: usize) -> Option<char> {
        let mut c = self.text.chars().skip(from);
        c.next().filter(|b| BULLETS.contains(b) && c.next() == Some(' '))
    }
    /// The lines a selection touches, each from its beginning to its end.
    pub fn lines(&self) -> Vec<(usize, usize)> {
        let (a, b) = self.selection();
        let mut v = vec![self.line(a)];
        while let Some(l) = v.last().filter(|l| l.1 < b).map(|l| self.line(l.1 + 1)) {
            v.push(l);
        }
        v
    }
    /// Enter: a list goes on with its next line, and ends at an empty one.
    pub fn enter(&mut self) {
        let (from, to) = self.line(self.selection().0);
        match self.bullet(from) {
            Some(_) if to == from + 2 => self.replace(from, to, ""),
            Some(b) if self.selection().0 >= from + 2 => self.insert(if b == '•' { "\n• " } else { "\n☐ " }),
            _ => self.insert("\n"),
        }
    }
    /// After a space: `- ` and `[] ` at the beginning of a line begin a list.
    pub fn begin_list(&mut self) -> bool {
        let (from, _) = self.line(self.caret);
        let typed: String = self.text.chars().skip(from).take(self.caret.saturating_sub(from)).collect();
        let with = match typed.as_str() {
            "- " | "* " => "• ",
            "[] " | "[ ] " => "☐ ",
            _ => return false,
        };
        self.replace(from, self.caret, with);
        true
    }
    /// Backspace right after the sign of a list takes the whole sign.
    pub fn end_list(&mut self) -> bool {
        let (from, _) = self.line(self.caret);
        let hit = self.caret == self.anchor && self.caret == from + 2 && self.bullet(from).is_some();
        if hit {
            self.replace(from, from + 2, "");
        }
        hit
    }
    /// Make the chosen lines a list with this sign, or plain again. Tells each change, in the order they were made.
    pub fn list(&mut self, sign: char) -> Vec<crate::marks::Change> {
        let like = |b: Option<char>| b.is_some_and(|b| (b == '•') == (sign == '•'));
        let lines = self.lines();
        let off = lines.iter().all(|l| like(self.bullet(l.0)));
        let (mut caret, mut anchor, mut made) = (self.caret, self.anchor, vec![]);
        // From the last, so that the places of the others stay right.
        for (from, _) in lines.into_iter().rev() {
            let has = self.bullet(from);
            if !off && like(has) {
                continue;
            }
            let (gone, new) = (if has.is_some() { 2 } else { 0 }, if off { String::new() } else { format!("{sign} ") });
            let came = new.chars().count();
            self.replace(from, from + gone, &new);
            for at in [&mut caret, &mut anchor] {
                if *at >= from + gone {
                    *at = *at - gone + came;
                } else if *at > from {
                    *at = from + came;
                }
            }
            made.push((from, gone, came));
        }
        (self.caret, self.anchor) = (caret, anchor);
        made
    }
    /// Tick the box at a character, or untick it.
    pub fn check(&mut self, at: usize) {
        let mut c: Vec<char> = self.text.chars().collect();
        match c.get_mut(at) {
            Some(b @ '☐') => *b = '☑',
            Some(b @ '☑') => *b = '☐',
            _ => return,
        }
        self.text = c.into_iter().collect();
    }
    fn to(&self, m: Move) -> usize {
        let c: Vec<char> = self.text.chars().collect();
        let mut i = self.caret;
        match m {
            Move::Left => i.saturating_sub(1),
            Move::Right => (i + 1).min(c.len()),
            Move::Start => 0,
            Move::End => c.len(),
            Move::WordLeft => {
                while i > 0 && c[i - 1].is_whitespace() {
                    i -= 1;
                }
                while i > 0 && !c[i - 1].is_whitespace() {
                    i -= 1;
                }
                i
            }
            Move::WordRight => {
                while i < c.len() && !c[i].is_whitespace() {
                    i += 1;
                }
                while i < c.len() && c[i].is_whitespace() {
                    i += 1;
                }
                i
            }
        }
    }
    pub fn go(&mut self, m: Move, select: bool) {
        self.preedit = None;
        let (a, b) = self.selection();
        self.caret = match m {
            // Arrow keys drop a selection at its edge.
            Move::Left if !select && a != b => a,
            Move::Right if !select && a != b => b,
            _ => self.to(m),
        };
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn place(&mut self, at: usize, select: bool) {
        self.preedit = None;
        self.caret = at.min(self.len());
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.len());
    }
    /// Delete the selection, or what `m` jumps over.
    pub fn delete(&mut self, m: Move) {
        let (a, b) = self.selection();
        if a != b {
            return self.replace(a, b, "");
        }
        let t = self.to(m);
        self.replace(t.min(self.caret), t.max(self.caret), "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_on_a_page() {
        let mut t = TextBox::page("");
        for c in "- milk".chars() {
            t.insert(&c.to_string());
            if c == ' ' {
                t.begin_list();
            }
        }
        t.enter();
        assert_eq!(t.text, "• milk\n• ");
        t.enter();
        assert_eq!(t.text, "• milk\n", "an empty line ends the list");
        t.insert("[] ");
        assert!(t.begin_list());
        t.insert("tea");
        t.check(7);
        assert_eq!(t.text, "• milk\n☑ tea");
        t.enter();
        assert_eq!(t.text, "• milk\n☑ tea\n☐ ", "the next box is empty");
        assert!(t.end_list() && !t.end_list());
        assert_eq!(t.text, "• milk\n☑ tea\n");
        let mut t = TextBox::page("one\ntwo\nthree");
        (t.anchor, t.caret) = (1, 5);
        assert_eq!(t.list('☐'), [(4, 0, 2), (0, 0, 2)]);
        assert_eq!((t.text.as_str(), t.selected().as_str()), ("☐ one\n☐ two\nthree", "ne\n☐ t"));
        t.list('•');
        assert_eq!(t.text, "• one\n• two\nthree");
        t.list('•');
        assert_eq!((t.text.as_str(), t.anchor, t.caret), ("one\ntwo\nthree", 1, 5));
        // In the middle of a word nothing begins.
        let mut t = TextBox::page("a- ");
        assert!(!t.begin_list());
    }
    #[test]
    fn typing_and_deleting_polish() {
        let mut t = TextBox::default();
        for s in ["ż", "ó", "ł", "w", "\n"] {
            t.insert(s);
        }
        assert_eq!((t.text.as_str(), t.caret), ("żółw", 4));
        t.delete(Move::Left);
        t.go(Move::Start, false);
        t.delete(Move::Right);
        assert_eq!((t.text.as_str(), t.caret), ("ół", 0));
    }
    #[test]
    fn a_page_keeps_its_lines() {
        let mut t = TextBox::page("one");
        t.insert("\r\ntwo\r\n");
        assert_eq!((t.text.as_str(), t.caret), ("one\ntwo\n", 8));
        t.set("x");
        t.insert("\n\u{7}y");
        assert_eq!(t.text, "x\ny");
    }
    #[test]
    fn input_methods_write_in_the_field() {
        let mut t = TextBox::new("ab cd");
        t.place(2, false);
        t.compose("xia'wu", 6);
        assert!(t.composing());
        assert_eq!((t.text.as_str(), t.shown().as_str(), t.shown_caret(), t.composed_at()), ("ab cd", "abxia'wu cd", 8, Some((2, 8))));
        t.commit("下午");
        assert_eq!((t.text.as_str(), t.caret, t.composing()), ("ab下午 cd", 4, false));
        t.select_all();
        t.compose("shi", 1);
        assert_eq!((t.text.as_str(), t.shown().as_str(), t.shown_caret()), ("", "shi", 1), "it takes the place of what is chosen");
        t.compose("", 0);
        assert!(!t.composing() && t.shown().is_empty());
    }
    #[test]
    fn selections() {
        let mut t = TextBox::new("one two three");
        t.go(Move::WordLeft, true);
        assert_eq!(t.selected(), "three");
        t.insert("3");
        assert_eq!(t.text, "one two 3");
        t.select_all();
        t.go(Move::Left, false);
        assert_eq!((t.caret, t.selected().as_str()), (0, ""));
        t.go(Move::WordRight, false);
        assert_eq!(t.caret, 4);
        t.delete(Move::WordRight);
        assert_eq!(t.text, "one 3");
        t.insert("a\r\nb");
        assert_eq!(t.text, "one a b3");
    }
}
