//! Where the panels of the screenshot tool are, and how it all looks.
use super::*;
use crate::ui::g;
use smooth_compose::painter::with_round;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::i18n::tr;

/// Everything on the panels that can be pressed or dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Tool(Tool),
    Undo,
    Redo,
    Read,
    Pop(Pop),
    Save,
    Copy,
    Close,
    Delete,
    Fill,
    /// One of the marks in the list of layers, by its number: take hold of it, raise it, lower it, take it away.
    Layer(usize),
    Raise(usize),
    Lower(usize),
    Drop(usize),
    Seek(Engine),
    Swatch([u8; 3]),
    /// Sliders: thickness, opacity, how far blurring goes, the hue, saturation and value together, and red, green or blue.
    Width,
    Alpha,
    Strength,
    Hue,
    Shade,
    Part(u8),
}
impl Do {
    /// The layer it belongs to.
    pub fn layer(self) -> Option<usize> {
        match self {
            Do::Layer(i) | Do::Raise(i) | Do::Lower(i) | Do::Drop(i) => Some(i),
            _ => None,
        }
    }
    pub fn slides(self) -> bool {
        matches!(self, Do::Width | Do::Alpha | Do::Strength | Do::Hue | Do::Shade | Do::Part(_))
    }
}

#[derive(Clone, Debug)]
pub struct Place {
    pub r: Rect,
    pub act: Do,
    pub tip: String,
}
#[derive(Default)]
pub struct Board {
    /// Each with the roundness of its corners. They never lie over each other.
    pub panels: Vec<(Rect, f32)>,
    pub places: Vec<Place>,
    /// Thin lines between groups of buttons.
    seams: Vec<Rect>,
    /// Where it says how the reading goes.
    says: Option<Rect>,
}

pub const TEXT_WEIGHT: u16 = 600;
/// Text on the picture breaks only where it was told to.
pub const ENDLESS: f32 = 10_000.0;
pub const SWATCHES: [[u8; 3]; 9] =
    [[0xff, 0x3b, 0x30], [0xff, 0x95, 0x00], [0xff, 0xd6, 0x0a], [0x34, 0xc7, 0x59], [0x0a, 0x84, 0xff], [0xaf, 0x52, 0xde], [0xff, 0xff, 0xff], [0x8e, 0x8e, 0x93], [0x00, 0x00, 0x00]];

const REDO: char = '\u{E7A6}';
const SAVE: char = '\u{E74E}';
const MOVE: char = '\u{E7C2}';
const PEN: char = '\u{E76D}';
const HIGHLIGHT: char = '\u{E7E6}';

const BAR: f32 = 48.0;
const LOOKS: f32 = 44.0;
const GAP: f32 = 8.0;
const AWAY: f32 = 12.0;
/// A row in the list of layers, and the most there are without scrolling.
const LAYER: f32 = 34.0;
const LAYERS: usize = 6;
const EDGE: f32 = 8.0;
/// What the panels take at the foot of the editor.
pub const FOOT: f32 = BAR + GAP + LOOKS + 2.0 * AWAY;

/// The middle of the dot on an edge or a corner.
pub fn dot(f: Rect, g: Grip) -> Point {
    (f.cx() + f.w / 2.0 * g.0 as f32, f.cy() + f.h / 2.0 * g.1 as f32)
}

impl Snip {
    pub fn place_of(&self, d: Do) -> Option<Rect> {
        self.board().places.iter().find(|p| p.act == d).map(|p| p.r)
    }
    pub fn spot_at(&self, at: Point) -> Option<Do> {
        self.board().places.iter().find(|p| p.r.contains(at.0, at.1)).map(|p| p.act)
    }
    pub fn on_panel(&self, at: Point) -> bool {
        self.board().panels.iter().any(|p| p.0.contains(at.0, at.1))
    }
    /// What stands in the place of the tool's looks while it is about text, and whether it is a button.
    fn says(&self) -> Option<(&'static str, bool)> {
        match &self.reading {
            Some(Reading::Wait) => Some((tr("Reading the text…"), false)),
            Some(Reading::Done(w, ..)) if w.is_empty() => Some((tr("No text found here"), false)),
            Some(Reading::Done(..)) => Some((tr("Copy the text"), true)),
            None => self.picked.map(|_| (tr("Copy the text"), true)),
        }
    }
    pub fn board(&self) -> Board {
        let mut b = Board::default();
        let Some(frame) = self.frame else { return b };
        if matches!(self.grab, Grab::Frame(..) | Grab::Pull(_) | Grab::Shift(..)) || self.waits() {
            return b;
        }
        let page = self.page();
        let f = page.to_page(frame);

        // The tools. There is always room for the second panel too, so that nothing jumps when it comes.
        let mut row = vec![];
        for t in Tool::ALL {
            row.push(Some((Do::Tool(t), tool_name(t).to_string())));
        }
        let key = |name: &str, keys: &str| format!("{name} · {keys}");
        row.extend([
            None,
            Some((Do::Undo, key(tr("Step back"), "Ctrl+Z"))),
            Some((Do::Redo, key(tr("Redo"), "Ctrl+Y"))),
            Some((Do::Pop(Pop::Layers), tr("Layers").to_string())),
            None,
            Some((Do::Read, tr("Recognise text").to_string())),
            Some((Do::Pop(Pop::Seek), tr("Search by picture").to_string())),
            None,
            Some((Do::Save, key(tr("Save"), "Ctrl+S"))),
            Some((Do::Copy, key(tr("Copy"), "Ctrl+C"))),
        ]);
        // A window has a button for that already.
        if !page.file {
            row.push(Some((Do::Close, key(tr("Close"), "Esc"))));
        }
        let w = row.iter().map(|x| if x.is_some() { 36.0 } else { 13.0 }).sum::<f32>() + 12.0;
        let both = BAR + GAP + LOOKS;
        // In the editor they always stay at its foot.
        let (y, down) = if page.file {
            (page.h - AWAY - both, true)
        } else if f.bottom() + AWAY + both <= page.h - EDGE {
            (f.bottom() + AWAY, true)
        } else if f.y - AWAY - both >= EDGE {
            (f.y - AWAY - BAR, false)
        } else {
            (f.bottom().min(page.h) - AWAY - BAR, false)
        };
        let across = |w: f32, mid: f32| (mid - w / 2.0).min(page.w - EDGE - w).max(EDGE).round();
        let bar = rect(across(w, if page.file { page.w / 2.0 } else { f.cx() }), y.clamp(EDGE + LOOKS + GAP, page.h - EDGE - BAR).round(), w, BAR);
        b.panels.push((bar, 16.0));
        let mut x = bar.x + 6.0;
        for r in row {
            match r {
                Some((act, tip)) => {
                    b.places.push(Place { r: rect(x, bar.y + 6.0, 36.0, 36.0), act, tip });
                    x += 36.0;
                }
                None => {
                    b.seams.push(rect(x + 6.0, bar.y + 14.0, 1.0, 20.0));
                    x += 13.0;
                }
            }
        }

        // How the tool draws, or how the reading goes.
        let next_y = |h: f32| if down { bar.bottom() + GAP } else { bar.y - GAP - h };
        let mut last = bar;
        if let Some((says, done)) = self.says() {
            let w = self.fonts.measure(says, 13.0, 600, None).0.ceil() + 32.0;
            let r = rect(across(w + 12.0, bar.cx()), next_y(LOOKS), w + 12.0, LOOKS);
            b.panels.push((r, 14.0));
            let inner = r.inset(6.0, 6.0);
            b.says = Some(inner);
            if done {
                b.places.push(Place { r: inner, act: Do::Copy, tip: String::new() });
            }
            last = r;
        } else if let Some((t, _)) = self.subject() {
            let mut parts: Vec<(Do, f32, &'static str)> = vec![];
            if t.colored() {
                parts.push((Do::Pop(Pop::Color), 32.0, tr("Colour")));
            }
            let width = match t {
                Tool::Text | Tool::Number => tr("Size"),
                _ => tr("Thickness"),
            };
            parts.push((Do::Width, 110.0, width));
            if t.colored() {
                parts.push((Do::Alpha, 96.0, tr("Opacity")));
            }
            if t == Tool::Blur {
                parts.push((Do::Strength, 96.0, tr("Strength")));
            }
            if t.fills() {
                parts.push((Do::Fill, 32.0, tr("Fill")));
            }
            if self.chosen.is_some() {
                parts.push((Do::Delete, 32.0, tr("Delete")));
            }
            // Next to a slider stands its number.
            let room = |d: Do, w: f32| if d.slides() { w + 14.0 + 42.0 } else { w };
            let w = parts.iter().map(|p| room(p.0, p.1)).sum::<f32>() + 6.0 * (parts.len() - 1) as f32 + 12.0 + if parts[0].0.slides() { 8.0 } else { 0.0 };
            let r = rect(across(w, bar.cx()), next_y(LOOKS), w, LOOKS);
            b.panels.push((r, 14.0));
            let mut x = r.x + 6.0 + if parts[0].0.slides() { 8.0 } else { 0.0 };
            for (act, w, tip) in parts {
                b.places.push(Place { r: rect(x, r.y + 6.0, w, 32.0), act, tip: tip.into() });
                x += room(act, w) + 6.0;
            }
            last = r;
        }

        let Some(pop) = self.pop else { return b };
        let from = b.places.iter().find(|p| p.act == Do::Pop(pop)).map_or(bar.cx(), |p| p.r.cx());
        // The list of layers stays where it is when the panel of a tool comes or goes.
        let (lowest, highest) = match pop {
            Pop::Layers if down => (bar.bottom() + GAP + LOOKS, bar.y),
            Pop::Layers => (bar.bottom(), bar.y - GAP - LOOKS),
            _ => (last.bottom().max(bar.bottom()), last.y.min(bar.y)),
        };
        let space = (page.h - EDGE - lowest - GAP).max(highest - GAP - EDGE);
        let rows = (((space - 12.0) / LAYER).floor() as usize).clamp(1, LAYERS).min(self.sketch.marks.len().max(1));
        let (w, h) = match pop {
            Pop::Layers => (300.0, 12.0 + LAYER * rows as f32),
            Pop::Color => (346.0, 182.0),
            Pop::Seek => (self.fonts.measure(tr("Google"), 13.0, 500, None).0.max(self.fonts.measure(tr("Yandex"), 13.0, 500, None).0).ceil() + 64.0, 84.0),
        };
        let x = across(w, if pop == Pop::Color { from + w / 2.0 - 22.0 } else { from });
        let (under, over) = (lowest + GAP, highest - GAP - h);
        let fits = (under + h <= page.h - EDGE, over >= EDGE);
        let y = if down && fits.0 || !fits.1 { under.min(page.h - EDGE - h) } else { over };
        let r = rect(x, y, w, h);
        b.panels.push((r, 16.0));
        match pop {
            Pop::Layers => {
                // The one on top first, as they lie.
                let n = self.sketch.marks.len();
                let from = self.layers_from.min(n.saturating_sub(rows));
                for (y, i) in (0..n).rev().skip(from).take(rows).enumerate() {
                    let r = rect(r.x + 6.0, r.y + 6.0 + LAYER * y as f32, r.w - 12.0, LAYER);
                    let b_ = |x: f32| rect(r.right() - x, r.y + 3.0, 28.0, 28.0);
                    b.places.push(Place { r: b_(32.0), act: Do::Drop(i), tip: tr("Delete").into() });
                    if i > 0 {
                        b.places.push(Place { r: b_(60.0), act: Do::Lower(i), tip: tr("Lower").into() });
                    }
                    if i + 1 < n {
                        b.places.push(Place { r: b_(88.0), act: Do::Raise(i), tip: tr("Raise").into() });
                    }
                    b.places.push(Place { r, act: Do::Layer(i), tip: String::new() });
                }
            }
            Pop::Seek => {
                for (i, e) in [Engine::Yandex, Engine::Google].into_iter().enumerate() {
                    b.places.push(Place { r: rect(r.x + 6.0, r.y + 6.0 + 36.0 * i as f32, r.w - 12.0, 36.0), act: Do::Seek(e), tip: String::new() });
                }
            }
            Pop::Color => {
                let mut put = |r: Rect, act: Do| b.places.push(Place { r, act, tip: String::new() });
                put(rect(r.x + 12.0, r.y + 12.0, 150.0, 100.0), Do::Shade);
                put(rect(r.x + 12.0, r.y + 120.0, 150.0, 16.0), Do::Hue);
                for i in 0..3 {
                    put(rect(r.x + 196.0, r.y + 12.0 + 31.0 * i as f32, 100.0, 28.0), Do::Part(i));
                }
                for (i, c) in SWATCHES.into_iter().enumerate() {
                    put(rect(r.x + 9.0 + 37.0 * i as f32, r.y + 144.0, 32.0, 28.0), Do::Swatch(c));
                }
            }
        }
        b
    }

    /// Everything that is seen of a page.
    pub fn paint(&self, p: &mut Painter, n: usize) {
        let page = &self.pages[n];
        let screen = rect(0.0, 0.0, page.w, page.h);
        let mine = n == self.on;
        if page.file {
            p.image_stretch(&page.desk, screen, 1.0);
        }
        p.zoomed(page.origin, page.k, |p| if mine { self.paint_picture(p, true) } else { p.image_stretch(&page.pic, page.room(), 1.0) });

        // What is not chosen steps back.
        let clear = if !mine {
            None
        } else {
            match (&self.grab, self.frame) {
                (Grab::Frame(from, true), _) => Some(whole(between(*from, self.point(), false), page.room())),
                (_, Some(f)) => Some(f),
                _ => Some(self.under()),
            }
        };
        let all = page.to_page(page.room());
        let dark = Color::BLACK.alpha(0.5);
        let Some(clear) = clear else { return p.fill(all, 0.0, dark) };
        let f = page.to_page(clear);
        for r in
            [rect(all.x, all.y, all.w, f.y - all.y), rect(all.x, f.bottom(), all.w, all.bottom() - f.bottom()), rect(all.x, f.y, f.x - all.x, f.h), rect(f.right(), f.y, all.right() - f.right(), f.h)]
        {
            p.fill(r, 0.0, dark);
        }
        with_round(1.0, || self.paint_frame(p, page, clear, f));
        if let Some(t) = &self.note {
            let w = p.measure(t, 14.0, 600) + 40.0;
            let r = rect((f.cx() - w / 2.0).clamp(EDGE, (page.w - EDGE - w).max(EDGE)), (f.cy() - 22.0).clamp(EDGE, page.h - 52.0), w, 44.0);
            self.glass(p, r, 22.0);
            p.text(t, r, style(14.0, 600, Align::Center, self.pal.text));
        }
        self.paint_board(p);
    }

    /// The letters of a word that are chosen, up to the next word if that is chosen too.
    fn paint_chosen(&self, p: &mut Painter, page: &Page, words: &[Word], i: usize, span: Span) {
        let some = reading::within(words, i, span);
        if some.is_empty() {
            return;
        }
        let on = !reading::within(words, (i + 1).min(words.len() - 1), span).is_empty() && i + 1 < words.len();
        let mut r = stripe(page, words, i, on);
        if some.len() < reading::letters(&words[i]) {
            let e = page.letters(&words[i]);
            let at = |n: usize| page.to_page(rect(e[n], 0.0, 0.0, 0.0)).x;
            let right = if some.end + 1 == e.len() { r.right() } else { at(some.end) };
            r = rect(at(some.start), r.y, right - at(some.start), r.h);
        }
        p.fill(rect(r.x, r.y - 2.0, r.w, r.h + 4.0), 0.0, self.pal.accent.alpha(0.42));
    }
    fn paint_frame(&self, p: &mut Painter, page: &Page, clear: Rect, f: Rect) {
        let c = self.pal.accent;
        p.stroke(f.inset(-1.5, -1.5), 0.0, 1.5, c);
        if let Some(Reading::Done(words, span)) = &self.reading {
            for i in 0..words.len() {
                let r = stripe(page, words, i, false);
                p.fill(rect(r.x, r.y - 2.0, r.w, r.h + 4.0), 3.0, c.alpha(0.14));
                self.paint_chosen(p, page, words, i, *span);
            }
            return;
        }
        // Text in the picture answers the pointer: its line lights up, and what is chosen is a stripe.
        if let (Some(words), Some(f)) = (&self.words, self.frame) {
            let none = ((0, 0), (0, 0));
            let span = self.picked.unwrap_or(none);
            let line = self.word_at(self.point()).filter(|_| matches!(self.grab, Grab::None) && self.cursor() == Cursor::Text).map(|i| words[i].line);
            for (i, w) in words.iter().enumerate().filter(|(_, w)| f.contains(w.at.cx(), w.at.cy())) {
                if line == Some(w.line) {
                    let r = stripe(page, words, i, true);
                    p.fill(rect(r.x, r.y - 2.0, r.w, r.h + 4.0), 0.0, c.alpha(0.14));
                }
                self.paint_chosen(p, page, words, i, span);
            }
        }
        let choosing = self.frame.is_none() || matches!(self.grab, Grab::Pull(_) | Grab::Frame(..));
        if choosing {
            let t = format!("{} × {}", clear.w.round(), clear.h.round());
            let w = p.measure(&t, 12.0, 600) + 20.0;
            let y = if f.y - 34.0 >= EDGE { f.y - 34.0 } else { f.y + 8.0 };
            let r = rect(f.x.clamp(EDGE, (page.w - EDGE - w).max(EDGE)), y, w, 26.0);
            self.glass(p, r, 13.0);
            p.text(&t, r, style(12.0, 600, Align::Center, self.pal.text));
        }
        if self.frame.is_none() {
            return;
        }
        for g in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            // On a small frame the corners are enough.
            if g.0 == 0 && f.w < 60.0 || g.1 == 0 && f.h < 60.0 {
                continue;
            }
            let (x, y) = dot(f, g);
            p.circle(x, y, 5.5, c);
            p.circle(x, y, 4.0, Color::WHITE);
        }
        // How much a thick brush covers.
        if matches!(self.tool, Tool::Brush | Tool::Marker | Tool::Blur) && self.cursor() == Cursor::Cross {
            let d = self.kit.style(self.tool).width;
            if d >= 8.0 {
                p.oval(rect(self.at.0 - d / 2.0, self.at.1 - d / 2.0, d, d), Some(2.5), Color::BLACK.alpha(0.3));
                p.oval(rect(self.at.0 - d / 2.0, self.at.1 - d / 2.0, d, d), Some(1.0), Color::WHITE);
            }
        }
        // Which one it is that the pointer is on in the list of layers.
        if let Some(m) = self.over.and_then(Do::layer).filter(|i| self.chosen != Some(*i)).and_then(|i| self.sketch.marks.get(i)) {
            p.stroke(page.to_page(m.bounds()).inset(-5.0, -5.0), 4.0, 1.5, c.alpha(0.55));
        }
        if let Some(m) = self.chosen.and_then(|i| self.sketch.marks.get(i)) {
            p.stroke(page.to_page(m.bounds()).inset(-5.0, -5.0), 4.0, 1.5, c);
        }
        if let Some(t) = &self.typing {
            let r = page.to_page(self.text_box(t.at, &t.text, t.style.width));
            p.stroke(rect(r.x - 8.0, r.y - 4.0, r.w.max(20.0) + 16.0, r.h + 8.0), 6.0, 1.0, c.alpha(0.8));
            if self.blink {
                let before: String = t.text.chars().take(t.caret).collect();
                let (start, line) = before.rsplit_once('\n').unwrap_or(("", before.as_str()));
                let one = self.text_box(t.at, "", t.style.width).h;
                let x = if line.is_empty() { 0.0 } else { self.fonts.measure(line, t.style.width, TEXT_WEIGHT, Some(ENDLESS)).0 };
                let top = if before.contains('\n') { self.text_box(t.at, &format!("{start}\n"), t.style.width).h - one } else { 0.0 };
                let r = page.to_page(rect(t.at.0 + x, t.at.1 + top, 0.0, one));
                p.fill(rect(r.x, r.y + r.h * 0.1, 2.0, r.h * 0.8), 1.0, c);
            }
        }
    }

    /// The picture with what is drawn on it, in its own pixels. `live` also shows what is still being drawn.
    pub fn paint_picture(&self, p: &mut Painter, live: bool) {
        let page = self.page();
        p.image_stretch(&page.pic, page.room(), 1.0);
        let Some(f) = self.frame else { return };
        p.clip(f);
        with_round(1.0, || {
            let hidden = self.typing.as_ref().and_then(|t| t.edits);
            for (_, m) in self.sketch.marks.iter().enumerate().filter(|m| Some(m.0) != hidden) {
                self.paint_mark(p, m);
            }
            if live {
                if let Some(m) = &self.draft {
                    self.paint_mark(p, m);
                }
                if let Some(t) = &self.typing {
                    self.paint_mark(p, &Mark { tool: Tool::Text, shape: Shape::Text(self.text_box(t.at, &t.text, t.style.width), t.text.clone()), style: t.style });
                }
            }
        });
        p.unclip();
    }
    fn paint_mark(&self, p: &mut Painter, m: &Mark) {
        let (s, col) = (m.style, m.style.paint());
        let on = if color(s.color).luminance() > 0.45 { Color::BLACK } else { Color::WHITE };
        match &m.shape {
            Shape::Path(v) if m.tool == Tool::Blur => p.scribble_image(v, s.width, &self.blurred(s.strength), self.page().room()),
            Shape::Path(v) => p.scribble(v, s.width, col),
            Shape::Line(a, b) => p.scribble(&[*a, *b], s.width, col),
            Shape::Arrow(a, b) => p.shape(&arrow(s.width, *a, *b), col, None),
            Shape::Box(r) if s.fill => p.fill(*r, 0.0, col),
            Shape::Box(r) => p.stroke(r.inset(-s.width / 2.0, -s.width / 2.0), s.width * 0.9, s.width, col),
            Shape::Oval(r) => p.oval(*r, (!s.fill).then_some(s.width), col),
            Shape::Text(r, t) => {
                if s.fill && !t.is_empty() {
                    let (x, y) = (s.width * 0.45, s.width * 0.18);
                    p.fill(r.inset(-x, -y), s.width * 0.35, col);
                }
                p.text(t, rect(r.x, r.y, ENDLESS, ENDLESS), TextStyle { size: s.width, weight: TEXT_WEIGHT, align: Align::Left, color: if s.fill { on } else { col }, wrap: true });
            }
            Shape::Number(c, n) => {
                p.circle(c.0, c.1, s.width / 2.0, col);
                let size = s.width * if *n > 99 { 0.38 } else { 0.54 };
                p.text(&n.to_string(), rect(c.0 - s.width, c.1 - s.width, s.width * 2.0, s.width * 2.0), style(size, 700, Align::Center, on));
            }
        }
    }

    // The panels.

    fn glass(&self, p: &mut Painter, r: Rect, radius: f32) {
        let page = self.page();
        p.image_part(&page.frost, rect(0.0, 0.0, page.w, page.h), r, radius, 1.0);
        p.fill(r, radius, self.pal.solid.alpha(if self.pal.dark { 0.8 } else { 0.86 }));
        p.stroke(r, radius, 1.0, self.pal.rim);
    }
    fn paint_board(&self, p: &mut Painter) {
        let b = self.board();
        let c = self.pal;
        for (r, q) in &b.panels {
            self.glass(p, *r, *q);
        }
        for s in &b.seams {
            p.fill(*s, 0.0, c.line);
        }
        let look = self.subject();
        // The row under the pointer and the one that is held lie under their buttons.
        for x in b.places.iter().filter(|x| matches!(x.act, Do::Layer(_))) {
            let i = x.act.layer();
            if self.chosen == i || self.over.and_then(Do::layer) == i {
                p.fill(x.r, 10.0, if self.chosen == i { c.accent.alpha(0.24) } else { c.track });
            }
        }
        for x in &b.places {
            self.paint_place(p, x, look);
        }
        if let (Some(r), Some((says, button))) = (b.says, self.says()) {
            if button {
                p.fill(r, 10.0, c.accent);
            }
            p.text(says, r, style(13.0, 600, Align::Center, if button { c.on_accent } else { c.dim }));
        }
        if let (Some(Pop::Color), Some((r, _)), Some((_, s))) = (self.pop, b.panels.last(), look) {
            for (i, l) in ["R", "G", "B"].into_iter().enumerate() {
                let y = r.y + 12.0 + 31.0 * i as f32;
                p.text(l, rect(r.x + 176.0, y, 16.0, 28.0), style(12.0, 600, Align::Left, c.dim));
                p.text(&s.color[i].to_string(), rect(r.x + 300.0, y, 34.0, 28.0), style(12.0, 600, Align::Right, c.text));
            }
            p.text(&color(s.color).hex().to_uppercase(), rect(r.x + 176.0, r.y + 108.0, 158.0, 28.0), style(12.0, 600, Align::Right, c.dim));
        }
        // What the button under the pointer is called, where it covers nothing.
        if let Some((x, says)) = self.hint.and_then(|d| Some((b.places.iter().find(|x| x.act == d)?, help(d)?))) {
            return self.paint_help(p, &b, x, says);
        }
        let tip = b.places.iter().find(|x| Some(x.act) == self.over && !x.tip.is_empty()).filter(|_| matches!(self.grab, Grab::None));
        if let Some(x) = tip {
            let w = p.measure(&x.tip, 12.0, 500) + 20.0;
            let panel = b.panels.iter().find(|q| q.0.contains(x.r.cx(), x.r.cy())).map_or(x.r, |q| q.0);
            let (sw, sh) = (self.page().w, self.page().h);
            let at = |y: f32| rect((x.r.cx() - w / 2.0).clamp(EDGE, (sw - EDGE - w).max(EDGE)), y, w, 26.0);
            let free = |r: &Rect| r.y >= 2.0 && r.bottom() <= sh - 2.0 && b.panels.iter().all(|q| r.bottom() <= q.0.y || r.y >= q.0.bottom());
            if let Some(r) = [at(panel.y - 32.0), at(panel.bottom() + 6.0)].into_iter().find(free) {
                self.glass(p, r, 9.0);
                p.text(&x.tip, r, style(12.0, 500, Align::Center, c.text));
            }
        }
    }

    /// What a button is for: its name, and a line or two below.
    fn paint_help(&self, p: &mut Painter, b: &Board, x: &Place, says: &str) {
        let c = self.pal;
        let (tw, th) = self.fonts.measure(says, 12.5, 400, Some(260.0));
        let w = tw.max(p.measure(&x.tip, 13.0, 600)).ceil() + 2.0;
        let (w, h) = (w + 28.0, th.ceil() + 20.0 + 24.0);
        let page = self.page();
        let top = b.panels.iter().map(|q| q.0.y).fold(f32::MAX, f32::min);
        let foot = b.panels.iter().map(|q| q.0.bottom()).fold(0.0, f32::max);
        // Clear of all the panels, or else over what is above the button.
        let y = if top - h - 6.0 >= 2.0 {
            top - h - 6.0
        } else if foot + h + 6.0 <= page.h - 2.0 {
            foot + 6.0
        } else {
            (x.r.y - h - 10.0).max(2.0)
        };
        let r = rect((x.r.cx() - w / 2.0).clamp(EDGE, (page.w - EDGE - w).max(EDGE)).round(), y.round(), w, h);
        self.glass(p, r, 14.0);
        let mut q = r.inset(14.0, 12.0);
        p.text(&x.tip, q.cut_top(20.0), style(13.0, 600, Align::Left, c.text));
        p.text(says, q, TextStyle { wrap: true, ..style(12.5, 400, Align::Left, c.dim) });
    }

    fn paint_place(&self, p: &mut Painter, x: &Place, look: Option<(Tool, Style)>) {
        let (c, r) = (self.pal, x.r);
        let (undo, redo) = self.sketch.can();
        let on = match x.act {
            Do::Tool(t) => t == self.tool && self.reading.is_none(),
            Do::Read => self.reading.is_some(),
            Do::Pop(q) => self.pop == Some(q),
            Do::Fill => look.is_some_and(|l| l.1.fill),
            _ => false,
        };
        let off = x.act == Do::Undo && !undo || x.act == Do::Redo && !redo || x.act == Do::Pop(Pop::Layers) && self.sketch.marks.is_empty();
        let strong = on && !matches!(x.act, Do::Pop(_));
        let ink = if strong {
            c.on_accent
        } else if off {
            c.faint.alpha(c.faint.a * 0.6)
        } else {
            c.text
        };
        let near = |i: usize| self.over.and_then(Do::layer) == Some(i);
        if x.act.slides() || matches!(x.act, Do::Swatch(_)) {
        } else if let Do::Raise(i) | Do::Lower(i) = x.act {
            // Only on the row the pointer is on.
            if !near(i) {
                return;
            }
            if self.over == Some(x.act) {
                p.fill(r, 8.0, c.raised);
            }
        } else if let Do::Layer(i) = x.act {
            // Painted after its buttons: only what stands left of them.
            let Some(m) = self.sketch.marks.get(i) else { return };
            tool_icon(p, m.tool, rect(r.x + 2.0, r.y - 1.0, 36.0, 36.0), if m.tool.colored() { color(m.style.color) } else { c.text });
            let name = match &m.shape {
                Shape::Text(_, t) => t.split_whitespace().collect::<Vec<_>>().join(" "),
                Shape::Number(_, n) => format!("{} {n}", tr("Number")),
                _ => tool_name(m.tool).to_string(),
            };
            let room = rect(r.x + 42.0, r.y, r.w - 42.0 - if near(i) { 92.0 } else { 36.0 }, r.h);
            return p.text_fade(&name, room, style(13.0, if self.chosen == Some(i) { 600 } else { 500 }, Align::Left, c.text));
        } else if strong {
            p.fill(r, 10.0, c.accent);
        } else if on {
            p.fill(r, 10.0, c.raised);
        } else if self.over == Some(x.act) && !off {
            p.fill(r, 10.0, c.track);
        }
        let Some((tool, s)) = look.or(Some((Tool::Move, Style::default()))) else { return };
        let (cx, cy) = r.center_point();
        let full = color(s.color);
        // A slider: its groove, painted by the caller, and the knob on it.
        let knob = |p: &mut Painter, x: f32, y: f32, col: Color| {
            p.circle(x, y, 8.0, Color::BLACK.alpha(0.25));
            p.circle(x, y, 7.0, Color::WHITE);
            p.circle(x, y, 5.0, col);
        };
        let number = |p: &mut Painter, t: String| p.text(&t, rect(r.right() + 14.0, r.y, 42.0, r.h), style(12.0, 600, Align::Left, c.dim));
        let groove = |h: f32| rect(r.x, cy - h / 2.0, r.w, h);
        match x.act {
            Do::Tool(t) => tool_icon(p, t, r, ink),
            Do::Raise(_) => p.icon(g::UP, r, 11.0, ink),
            Do::Lower(_) => p.icon(g::DOWN, r, 11.0, ink),
            Do::Drop(_) => p.icon(g::CLOSE, r, 11.0, c.dim),
            Do::Pop(Pop::Layers) => p.icon(g::LAYERS, r, 16.0, ink),
            Do::Layer(_) => {}
            Do::Undo => p.icon(g::UNDO, r, 15.0, ink),
            Do::Redo => p.icon(REDO, r, 15.0, ink),
            Do::Save => p.icon(SAVE, r, 16.0, ink),
            Do::Copy if r.w > 40.0 => {}
            Do::Copy => p.icon(g::COPY, r, 16.0, ink),
            Do::Close => p.icon(g::CLOSE, r, 14.0, ink),
            Do::Delete => p.icon(g::DELETE, r, 15.0, ink),
            Do::Read => {
                // A letter in the corners of a viewfinder.
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let (x, y) = (cx + 8.0 * sx, cy + 8.0 * sy);
                    p.line((x, y), (x - 3.5 * sx, y), 1.5, ink);
                    p.line((x, y), (x, y - 3.5 * sy), 1.5, ink);
                }
                p.line((cx - 3.5, cy - 4.0), (cx + 3.5, cy - 4.0), 1.5, ink);
                p.line((cx, cy - 4.0), (cx, cy + 4.0), 1.5, ink);
            }
            Do::Pop(Pop::Seek) => {
                // A picture under a glass.
                p.stroke(rect(cx - 8.5, cy - 7.5, 15.0, 13.0), 3.0, 1.5, ink);
                p.circle(cx - 4.0, cy - 3.0, 1.4, ink);
                let back = if on { c.solid.mix(Color::WHITE, 0.17) } else { c.solid };
                p.circle(cx + 4.5, cy + 4.0, 5.8, back.alpha(1.0));
                p.oval(rect(cx + 0.7, cy + 0.2, 7.0, 7.0), Some(1.5), ink);
                p.line((cx + 7.0, cy + 6.5), (cx + 9.2, cy + 8.7), 1.5, ink);
            }
            Do::Pop(Pop::Color) => {
                p.circle(cx, cy, 10.0, full);
                p.oval(rect(cx - 10.0, cy - 10.0, 20.0, 20.0), Some(1.5), c.dim);
            }
            Do::Fill => {
                let r = r.inset(8.5, 9.5);
                p.stroke(r, 3.0, 1.5, ink);
                p.fill(r.inset(3.5, 3.5), 1.0, ink);
            }
            Do::Seek(e) => {
                let (letter, col, name) = match e {
                    Engine::Yandex => ("Я", smooth_core::color::rgb(0xfc3f1d), tr("Yandex")),
                    Engine::Google => ("G", smooth_core::color::rgb(0x4285f4), tr("Google")),
                };
                p.circle(r.x + 20.0, cy, 10.0, col);
                p.text(letter, rect(r.x + 10.0, r.y, 20.0, r.h), style(12.0, 700, Align::Center, Color::WHITE));
                p.text(name, rect(r.x + 40.0, r.y, r.w - 46.0, r.h), style(13.0, 500, Align::Left, c.text));
            }
            Do::Swatch(q) => {
                if q == s.color {
                    p.oval(rect(cx - 12.0, cy - 12.0, 24.0, 24.0), Some(2.0), c.accent);
                }
                p.circle(cx, cy, 9.0, color(q));
                p.oval(rect(cx - 9.0, cy - 9.0, 18.0, 18.0), Some(1.0), c.rim);
            }
            Do::Width => {
                // From thin to thick, as what it draws.
                p.shape(&[(r.x, cy - 1.0), (r.right(), cy - 6.0), (r.right(), cy + 6.0), (r.x, cy + 1.0)], c.track, None);
                let (a, b) = tool.range();
                let v = ((s.width - a) / (b - a).max(0.1)).clamp(0.0, 1.0);
                knob(p, r.x + r.w * v.sqrt(), cy, if tool == Tool::Blur { c.accent } else { full });
                number(p, s.width.round().to_string());
            }
            Do::Strength => {
                p.fill(groove(6.0), 3.0, c.track);
                p.fill(rect(r.x, cy - 3.0, r.w * s.strength, 6.0), 3.0, c.accent);
                knob(p, r.x + r.w * (s.strength - 0.01) / 0.99, cy, c.accent);
                number(p, format!("{} %", (s.strength * 100.0).round()));
            }
            Do::Alpha => {
                let g = groove(10.0);
                p.fill(g, 5.0, c.track);
                p.fill_gradient(g, 5.0, &[(0.0, full.alpha(0.0)), (1.0, full)], true);
                knob(p, r.x + r.w * (s.alpha - 0.05) / 0.95, cy, full);
                number(p, format!("{} %", (s.alpha * 100.0).round()));
            }
            Do::Hue => {
                let stops: Vec<(f32, Color)> = (0..=6).map(|i| (i as f32 / 6.0, color(from_hsv(i as f32 * 60.0 % 360.0, 1.0, 1.0)))).collect();
                p.fill_gradient(groove(10.0), 5.0, &stops, true);
                knob(p, r.x + r.w * (self.pick.0 / 359.9).min(1.0), cy, color(from_hsv(self.pick.0, 1.0, 1.0)));
            }
            Do::Shade => {
                p.fill_gradient(r, 8.0, &[(0.0, Color::WHITE), (1.0, color(from_hsv(self.pick.0, 1.0, 1.0)))], true);
                p.fill_gradient(r, 8.0, &[(0.0, Color::BLACK.alpha(0.0)), (1.0, Color::BLACK)], false);
                knob(p, r.x + r.w * self.pick.1, r.y + r.h * (1.0 - self.pick.2), full);
            }
            Do::Part(i) => {
                let end = |v: u8| {
                    let mut c = s.color;
                    c[i as usize] = v;
                    color(c)
                };
                p.fill_gradient(groove(10.0), 5.0, &[(0.0, end(0)), (1.0, end(255))], true);
                p.stroke(groove(10.0), 5.0, 1.0, c.rim);
                knob(p, r.x + r.w * s.color[i as usize] as f32 / 255.0, cy, full);
            }
        }
    }
}

/// Where a word is on the page, as high as its line whatever letters it has. `on`: up to the next word of the line, so
/// that what is chosen is one stripe.
fn stripe(page: &Page, words: &[Word], i: usize, on: bool) -> Rect {
    let w = &words[i];
    let line = words.iter().filter(|n| n.line == w.line).map(|n| n.at);
    let (top, bottom) = line.fold((w.at.y, w.at.bottom()), |a, n| (a.0.min(n.y), a.1.max(n.bottom())));
    let mut r = page.to_page(rect(w.at.x, top, w.at.w, bottom - top));
    if let Some(next) = words.get(i + 1).filter(|n| on && n.line == w.line && n.at.x > w.at.x) {
        r.w = (page.to_page(next.at).x - r.x).max(r.w);
    }
    r
}
fn style(size: f32, weight: u16, align: Align, color: Color) -> TextStyle {
    TextStyle { size, weight, align, color, wrap: false }
}
/// What a button does, for those whose name does not say it all.
pub fn help(d: Do) -> Option<&'static str> {
    Some(match d {
        Do::Tool(t) => match t {
            Tool::Move => tr("Moves and selects what is drawn. It also selects text right in the picture, by letters or, with Shift, by words."),
            Tool::Brush => tr("Draws freely by hand. With Shift the line is straight."),
            Tool::Marker => tr("Marks what matters with a see-through line. With Shift it is straight."),
            Tool::Line => tr("A straight line from point to point. With Shift it keeps to even angles."),
            Tool::Arrow => tr("Points at something: drag towards it. With Shift it keeps to even angles."),
            Tool::Box => tr("A frame around what matters. With Shift it is a square."),
            Tool::Oval => tr("An oval around what matters. With Shift it is a circle."),
            Tool::Text => tr("Click the place for the words and type."),
            Tool::Number => tr("Each click puts the next number: handy for steps."),
            Tool::Blur => tr("Brush over what others should not see: names, passwords, faces."),
        },
        Do::Read => tr("Finds the text in the picture so that you can copy it."),
        Do::Pop(Pop::Seek) => tr("Finds the same or a similar picture on the internet."),
        Do::Pop(Pop::Layers) => tr("Everything drawn, as a list: select, reorder or delete."),
        _ => return None,
    })
}
fn tool_name(t: Tool) -> &'static str {
    match t {
        Tool::Move => tr("Move and select"),
        Tool::Brush => tr("Brush"),
        Tool::Marker => tr("Highlighter"),
        Tool::Line => tr("Line"),
        Tool::Arrow => tr("Arrow"),
        Tool::Box => tr("Rectangle"),
        Tool::Oval => tr("Ellipse"),
        Tool::Text => tr("Text"),
        Tool::Number => tr("Number in a circle"),
        Tool::Blur => tr("Blur"),
    }
}
/// The sign of a tool, on its button and in the list of layers.
fn tool_icon(p: &Painter, t: Tool, r: Rect, ink: Color) {
    let (cx, cy) = r.center_point();
    match t {
        Tool::Move => p.icon(MOVE, r, 16.0, ink),
        Tool::Brush => p.icon(PEN, r, 16.0, ink),
        Tool::Marker => p.icon(HIGHLIGHT, r, 16.0, ink),
        Tool::Text => p.icon(g::TEXT, r, 16.0, ink),
        Tool::Blur => p.icon(g::DROP, r, 16.0, ink),
        Tool::Line => p.line((cx - 6.5, cy + 6.5), (cx + 6.5, cy - 6.5), 1.5, ink),
        Tool::Arrow => {
            p.line((cx - 6.5, cy + 6.5), (cx + 6.0, cy - 6.0), 1.5, ink);
            p.line((cx - 1.0, cy - 6.5), (cx + 6.5, cy - 6.5), 1.5, ink);
            p.line((cx + 6.5, cy + 1.0), (cx + 6.5, cy - 6.5), 1.5, ink);
        }
        Tool::Box => p.stroke(r.inset(10.5, 11.5), 2.5, 1.5, ink),
        Tool::Oval => p.oval(r.inset(10.5, 10.5), Some(1.5), ink),
        Tool::Number => {
            p.oval(r.inset(10.0, 10.0), Some(1.5), ink);
            p.text("1", r, style(10.5, 700, Align::Center, ink));
        }
    }
}
