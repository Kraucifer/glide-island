//! The screenshot tool: the screen stands still, a part of it is chosen, drawn on, read or searched for, and copied or
//! saved. It is a process of its own (`smooth --snip`), so the bar neither waits for it nor carries its memory. This
//! file knows what happens; `look` says where things are and paints them; `run` has the windows and the rest of Windows.
mod look;
pub mod run;

pub use run::{check, run, start};

use look::Do;
use smooth_compose::painter::Shared;
use smooth_compose::{Bitmap, Painter};
use smooth_core::color::{Color, Palette};
use smooth_core::reading::{self, Caret, Span, Word};
use smooth_core::sketch::*;
use smooth_core::{rect, Rect};
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// One screen, and the picture on it. Places on it are in units of the interface, places in the picture in its pixels.
struct Page {
    w: f32,
    h: f32,
    scale: f32,
    /// What the screen shows.
    desk: Rc<Bitmap>,
    /// The picture that is worked on: the same, or one from a file.
    pic: Rc<Bitmap>,
    /// The screen out of focus, for the glass of the panels.
    frost: Rc<Bitmap>,
    /// It is in the editor: a window of its own, with the whole picture in it. Otherwise it covers the screen.
    file: bool,
    /// How many pixels of the picture make a unit, as far as blurring goes. The window may grow, but not the blur.
    dense: f32,
    /// A pixel of the picture is this large, and the picture begins there.
    k: f32,
    origin: Point,
    /// The windows on it, front to back, in pixels of the picture.
    windows: Vec<Rect>,
}
impl Page {
    /// The editor for a picture; `fit` gives it its size.
    fn editor(pic: Rc<Bitmap>, back: Color, scale: f32) -> Page {
        let q = |v: f32| (v * 255.0).round() as u8;
        let plain = Bitmap::new(1, 1, vec![q(back.b), q(back.g), q(back.r), 255]);
        Page { w: 1.0, h: 1.0, scale, desk: plain.clone(), pic, frost: plain, file: true, dense: scale, k: 1.0, origin: (0.0, 0.0), windows: vec![] }
    }
    /// The window is this large now, in pixels: the picture as large as it gets above the panels, up to twice its size.
    fn fit(&mut self, w: u32, h: u32, scale: f32) {
        (self.w, self.h, self.scale) = (w as f32 / scale, h as f32 / scale, scale);
        let (pw, ph) = (self.pic.w as f32, self.pic.h as f32);
        let (rw, rh) = (self.w - 2.0 * SIDE, self.h - SIDE - look::FOOT);
        self.k = (rw / pw).min(rh / ph).min(2.0 / scale).max(0.01);
        self.origin = (SIDE + (rw - pw * self.k) / 2.0, SIDE + (rh - ph * self.k) / 2.0);
    }
    fn room(&self) -> Rect {
        rect(0.0, 0.0, self.pic.w as f32, self.pic.h as f32)
    }
    fn to_pic(&self, p: Point) -> Point {
        ((p.0 - self.origin.0) / self.k, (p.1 - self.origin.1) / self.k)
    }
    /// Where the letters of a word in the picture begin and end. A column of it is as full as the lightest and the
    /// darkest dot in it are apart.
    fn letters(&self, w: &Word) -> Vec<f32> {
        let pic = &self.pic;
        let (top, bottom) = (w.at.y.max(0.0) as u32, (w.at.bottom().max(0.0).ceil() as u32).min(pic.h));
        let apart = |x: i32| {
            if x < 0 || x as u32 >= pic.w {
                return 0.0;
            }
            let light = (top..bottom).filter_map(|y| {
                let i = (y * pic.w + x as u32) as usize * 4;
                pic.bgra.get(i..i + 3).map(|c| c[0] as f32 * 0.11 + c[1] as f32 * 0.59 + c[2] as f32 * 0.3)
            });
            let (low, high) = light.fold((f32::MAX, 0.0f32), |a, v| (a.0.min(v), a.1.max(v)));
            (high - low).max(0.0)
        };
        let from = w.at.x.floor() as i32;
        let ink: Vec<f32> = (from..=w.at.right().ceil() as i32).map(apart).collect();
        let most = ink.iter().copied().fold(1.0, f32::max);
        reading::edges(w, |x| ink.get((x - from) as usize).map_or(1.0, |v| v / most))
    }
    fn to_page(&self, r: Rect) -> Rect {
        rect(r.x * self.k + self.origin.0, r.y * self.k + self.origin.1, r.w * self.k, r.h * self.k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pop {
    Color,
    /// What is drawn, one mark over the other.
    Layers,
    Seek,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Yandex,
    Google,
}
/// What the mouse holds.
enum Grab {
    None,
    /// Choosing the part: from where, and whether it has gone anywhere yet.
    Frame(Point, bool),
    Pull(Grip),
    Shift(Point, Rect),
    Mark(usize, Point),
    Draw(Point),
    Slide(Do),
    Press(Do),
    Words(Pick),
    /// Over the words of the picture itself.
    Pick(Pick),
}
/// Choosing text: from which place in it, from where, and whether the pointer has gone anywhere yet.
#[derive(Clone, Copy)]
struct Pick {
    first: Caret,
    from: Point,
    moved: bool,
    /// By words, not by letters.
    whole: bool,
}
struct Typing {
    at: Point,
    text: String,
    /// Counted in characters.
    caret: usize,
    /// The mark that is written anew.
    edits: Option<usize>,
    style: Style,
}
enum Reading {
    Wait,
    /// The words, and what of them is chosen.
    Done(Vec<Word>, Span),
}
/// What the windows have to do next.
#[derive(Clone, Debug, PartialEq)]
enum Job {
    Copy,
    Save,
    Seek(Engine),
    /// Read this part of the picture.
    Read(Rect),
    /// Read this part without a word, so that its text can be chosen with the mouse.
    Scan(Rect),
    CopyText(String),
    Paste,
    /// This part of the screen goes to the editor.
    Open(Rect),
    Close,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cursor {
    Arrow,
    Hand,
    Cross,
    Text,
    Move,
    Edge(Grip),
}

type Blurs = HashMap<u32, Rc<Bitmap>>;

struct Snip {
    fonts: Rc<Shared>,
    pal: Palette,
    pages: Vec<Page>,
    /// The page the pointer is on, or the frame, once there is one.
    on: usize,
    frame: Option<Rect>,
    /// What is chosen opens in a window.
    window: bool,
    tool: Tool,
    kit: Kit,
    sketch: Sketch,
    draft: Option<Mark>,
    chosen: Option<usize>,
    /// The chosen mark as it was before a slider or the mouse took hold of it.
    before: Option<(usize, Rc<Mark>)>,
    typing: Option<Typing>,
    pop: Option<Pop>,
    /// How many layers the list is scrolled down by.
    layers_from: usize,
    /// The colour in the open panel, as hue, saturation and value: grey and black have no hue of their own to keep.
    pick: (f32, f32, f32),
    reading: Option<Reading>,
    /// The words of the picture, once they are read, and what of them is chosen.
    words: Option<Vec<Word>>,
    /// The part of the screen they are from, and the page and the part that are being read.
    seen: Option<Rect>,
    scanning: Option<(usize, Rect)>,
    picked: Option<Span>,
    note: Option<String>,
    /// It is only said in passing: the tools stay where they are and can be used.
    passing: bool,
    grab: Grab,
    at: Point,
    over: Option<Do>,
    /// The button that is being explained.
    hint: Option<Do>,
    /// The caret of the text shows at the moment.
    blink: bool,
    blurs: RefCell<Blurs>,
    jobs: Vec<Job>,
}

/// Around the picture in the editor.
const SIDE: f32 = 20.0;
/// How near an edge or a corner has to be, and how far the mouse has to go to have meant it.
const REACH: f32 = 7.0;
const MEANT: f32 = 4.0;

impl Snip {
    fn new(fonts: Rc<Shared>, pal: Palette, pages: Vec<Page>, kit: Kit) -> Snip {
        let on = pages.iter().position(|p| p.file).unwrap_or(0);
        let frame = pages.get(on).filter(|p| p.file).map(|p| p.room());
        Snip {
            fonts,
            pal,
            pages,
            on,
            frame,
            window: false,
            // Nothing is drawn by accident, and text can be taken from anywhere.
            tool: Tool::Move,
            kit,
            sketch: Sketch::default(),
            draft: None,
            chosen: None,
            before: None,
            typing: None,
            pop: None,
            layers_from: 0,
            pick: (0.0, 1.0, 1.0),
            reading: None,
            words: None,
            seen: None,
            scanning: None,
            picked: None,
            note: None,
            passing: false,
            grab: Grab::None,
            at: (-1.0, -1.0),
            over: None,
            hint: None,
            blink: true,
            blurs: Default::default(),
            jobs: vec![],
        }
    }
    fn page(&self) -> &Page {
        &self.pages[self.on]
    }
    /// The pointer, in the picture.
    fn point(&self) -> Point {
        self.page().to_pic(self.at)
    }
    /// What a width in the settings of a tool is in pixels of the picture.
    fn unit(&self) -> f32 {
        1.0 / self.page().k
    }
    /// This part it shall be.
    fn choose(&mut self, f: Rect) {
        if self.window && !self.page().file {
            self.jobs.push(Job::Open(f));
        } else {
            self.frame = Some(f);
        }
    }
    /// Whether the text in this part of the picture is known. The editor reads its whole picture at once.
    fn known(&self, f: Rect) -> bool {
        let within = |r: Rect| f.x >= r.x && f.y >= r.y && f.right() <= r.right() && f.bottom() <= r.bottom();
        self.words.is_some() && (self.page().file || self.seen.is_some_and(within))
    }
    /// Read what is in the frame on the screen, so that its text can be chosen; one part after the other.
    fn scan(&mut self) {
        let Some(f) = self.frame else { return };
        if self.page().file || self.scanning.is_some() || !matches!(self.grab, Grab::None) || self.known(f) {
            return;
        }
        self.scanning = Some((self.on, f));
        self.jobs.push(Job::Scan(f));
    }
    /// It has been read.
    fn scanned(&mut self, words: Vec<Word>) {
        let part = self.scanning.take();
        if !self.page().file {
            // Another part may have been chosen since, even on another screen.
            let Some((_, r)) = part.filter(|p| p.0 == self.on && self.frame.is_some()) else { return self.scan() };
            self.seen = Some(r);
        }
        self.words = Some(words);
        // The numbers of the words are others now.
        self.picked = None;
        if matches!(self.grab, Grab::Pick(..)) {
            self.grab = Grab::None;
        }
        self.scan();
    }
    fn style(&self, t: Tool) -> Style {
        let s = self.kit.style(t);
        Style { width: s.width * self.unit(), ..s }
    }
    /// The window under the pointer, or the whole screen.
    fn under(&self) -> Rect {
        let (p, room) = (self.point(), self.page().room());
        self.page().windows.iter().find(|w| w.contains(p.0, p.1)).map_or(room, |w| whole(*w, room))
    }
    /// The tool whose looks can be changed, and what they are: of the text being written, of the chosen mark, or of
    /// what will be drawn next.
    fn subject(&self) -> Option<(Tool, Style)> {
        if self.reading.is_some() {
            return None;
        }
        let (t, s) = match (&self.typing, self.chosen.and_then(|i| self.sketch.marks.get(i))) {
            (Some(t), _) => (Tool::Text, t.style),
            (_, Some(m)) => (m.tool, m.style),
            _ if self.tool == Tool::Move => return None,
            _ => (self.tool, self.style(self.tool)),
        };
        Some((t, Style { width: s.width / self.unit(), ..s }))
    }
    /// Change the looks of `subject`. A step back is only made by `settle`, when the slider is let go.
    fn alter(&mut self, f: impl FnOnce(&mut Style)) {
        let Some((t, mut s)) = self.subject() else { return };
        f(&mut s);
        self.kit.set(t, s);
        let s = self.style(t);
        if let Some(t) = &mut self.typing {
            t.style = s;
        } else if let Some(i) = self.chosen {
            let was = self.sketch.marks[i].clone();
            let mut m = Mark { style: s, ..(*was).clone() };
            if let Shape::Text(r, text) = &m.shape {
                m.shape = Shape::Text(self.text_box((r.x, r.y), text, s.width), text.clone());
            }
            self.before.get_or_insert((i, was));
            self.sketch.marks[i] = Rc::new(m);
        }
    }
    fn settle(&mut self) {
        if let Some((i, was)) = self.before.take() {
            let now = std::mem::replace(&mut self.sketch.marks[i], was);
            self.sketch.replace(i, (*now).clone());
        }
    }
    fn text_box(&self, at: Point, text: &str, size: f32) -> Rect {
        let (w, h) = self.fonts.measure(if text.is_empty() { " " } else { text }, size, look::TEXT_WEIGHT, Some(look::ENDLESS));
        // A line that has only begun is no lines high yet.
        let h = if text.ends_with('\n') { self.fonts.measure(&format!("{text} "), size, look::TEXT_WEIGHT, Some(look::ENDLESS)).1 } else { h };
        rect(at.0, at.1, w, h)
    }

    // The mouse.

    fn moved(&mut self, page: usize, at: Point, shift: bool) {
        if self.frame.is_none() && matches!(self.grab, Grab::None) {
            self.on = page;
        }
        if page != self.on {
            // Held over another screen: the picture ends here.
            if matches!(self.grab, Grab::None) {
                self.over = None;
            }
            return;
        }
        self.at = at;
        let (p, room) = (self.point(), self.page().room());
        let k = self.page().k;
        match &mut self.grab {
            Grab::None => {
                self.over = self.spot_at(at);
                self.hint = self.hint.filter(|h| Some(*h) == self.over);
            }
            Grab::Press(_) => self.over = self.spot_at(at),
            Grab::Frame(from, moved) => *moved |= (p.0 - from.0).hypot(p.1 - from.1) * k > MEANT,
            Grab::Pull(g) => {
                let g = *g;
                if let Some(f) = self.frame {
                    let new = pull(f, g, p, room);
                    // Pulled over the other side: that side is held now.
                    let turn = |g: i8, a: f32, b: f32, na: f32, nb: f32| if g == -1 && na >= b && nb > b || g == 1 && nb <= a && na < a { -g } else { g };
                    self.grab = Grab::Pull((turn(g.0, f.x, f.right(), new.x, new.right()), turn(g.1, f.y, f.bottom(), new.y, new.bottom())));
                    self.frame = Some(new);
                }
            }
            Grab::Shift(from, was) => self.frame = Some(whole(shift_by(*was, *from, p, room), room)),
            Grab::Mark(i, from) => {
                let (i, from) = (*i, *from);
                // With Shift only across or only down.
                let p = if !shift {
                    p
                } else if (p.0 - from.0).abs() >= (p.1 - from.1).abs() {
                    (p.0, from.1)
                } else {
                    (from.0, p.1)
                };
                if self.before.is_some() || (p.0 - from.0).hypot(p.1 - from.1) * k > MEANT {
                    let was = self.before.get_or_insert_with(|| (i, self.sketch.marks[i].clone())).1.clone();
                    self.sketch.marks[i] = Rc::new(was.moved(p.0 - from.0, p.1 - from.1));
                }
            }
            Grab::Draw(from) => {
                let from = *from;
                self.draw(from, p, shift);
            }
            Grab::Slide(d) => {
                let d = *d;
                self.slide(d);
            }
            Grab::Pick(g) | Grab::Words(g) => {
                g.moved |= (p.0 - g.from.0).hypot(p.1 - g.from.1) * k > MEANT;
                let g = *g;
                if g.moved {
                    self.choose_text(g, shift);
                }
            }
        }
    }
    /// The place between two letters that is nearest to a point.
    fn caret(&self, words: &[Word], p: Point) -> Option<Caret> {
        let i = reading::nearest(words, p.0, p.1)?;
        Some((i, reading::between(&self.page().letters(&words[i]), p.0)))
    }
    /// From where the drag began up to the pointer: by letters, or, with Shift and after a double click, by words.
    fn choose_text(&mut self, g: Pick, shift: bool) {
        let p = self.point();
        let Some(words) = (if let Some(Reading::Done(w, _)) = &self.reading { Some(w) } else { self.words.as_ref() }) else { return };
        let Some(to) = self.caret(words, p) else { return };
        let span = if g.whole || shift { reading::whole(words, g.first.0, to.0) } else { (g.first.min(to), g.first.max(to)) };
        let some = !reading::cut(words, span).is_empty();
        if let Some(Reading::Done(_, s)) = &mut self.reading {
            *s = span;
        } else {
            self.picked = some.then_some(span);
        }
    }
    fn draw(&mut self, a: Point, b: Point, shift: bool) {
        let Some(m) = &mut self.draft else { return };
        match &mut m.shape {
            Shape::Path(v) if shift => *v = vec![a, straight(a, b)],
            Shape::Path(v) => {
                if v.last().is_none_or(|l| (l.0 - b.0).hypot(l.1 - b.1) >= 1.5) {
                    v.push(b);
                }
            }
            Shape::Line(_, to) | Shape::Arrow(_, to) => *to = if shift { straight(a, b) } else { b },
            Shape::Box(r) | Shape::Oval(r) => *r = between(a, b, shift),
            Shape::Number(c, _) => *c = b,
            Shape::Text(..) => {}
        }
    }
    fn pressed(&mut self, page: usize, at: Point, shift: bool, twice: bool) {
        if self.frame.is_some() && page != self.on || self.waits() {
            return;
        }
        self.moved(page, at, shift);
        self.hint = None;
        let p = self.point();
        let Some(frame) = self.frame else {
            self.grab = Grab::Frame(p, false);
            return;
        };
        if let Some(d) = self.spot_at(at) {
            if d.slides() {
                self.grab = Grab::Slide(d);
                self.slide(d);
            } else {
                self.grab = Grab::Press(d);
            }
            return;
        }
        if self.pop.take().is_some() || self.on_panel(at) {
            return;
        }
        self.picked = None;
        if self.typing.is_some() {
            return self.write();
        }
        if let Some(r) = &self.reading {
            if let (Reading::Done(w, _), true) = (r, frame.contains(p.0, p.1)) {
                if let Some(first) = self.caret(w, p) {
                    // A click alone is the whole word.
                    let word = reading::whole(w, first.0, first.0);
                    self.grab = Grab::Words(Pick { first, from: p, moved: false, whole: twice });
                    if let Some(Reading::Done(_, s)) = &mut self.reading {
                        *s = word;
                    }
                }
            }
            return;
        }
        if let Some(g) = self.grip_at(p) {
            self.grab = Grab::Pull(g);
            return;
        }
        let slack = 3.0 / self.page().k;
        let inside = frame.contains(p.0, p.1);
        let hit = self.sketch.at(p, slack).filter(|_| inside);
        if self.tool == Tool::Move {
            self.chosen = hit;
            if let Some(i) = hit {
                if twice && matches!(self.sketch.marks[i].shape, Shape::Text(..)) {
                    return self.rewrite(i);
                }
                self.grab = Grab::Mark(i, p);
            } else if let Some(i) = self.word_at(p).filter(|_| !twice || self.page().file) {
                // On the screen twice still copies the picture, wherever it is.
                let words = self.words.as_deref().unwrap_or_default();
                let (word, first) = (reading::whole(words, i, i), self.caret(words, p).unwrap_or((i, 0)));
                self.picked = twice.then_some(word);
                self.grab = Grab::Pick(Pick { first, from: p, moved: false, whole: twice });
            } else if inside && twice {
                self.jobs.push(Job::Copy);
            } else if inside && !self.page().file {
                self.grab = Grab::Shift(p, frame);
            } else if self.sketch.marks.is_empty() && !self.page().file {
                // Nothing would be lost: choose another part.
                (self.frame, self.words, self.seen) = (None, None, None);
                self.grab = Grab::Frame(p, false);
            }
            return;
        }
        if !inside {
            return;
        }
        let style = self.style(self.tool);
        let zero = rect(p.0, p.1, 0.0, 0.0);
        let shape = match self.tool {
            Tool::Brush | Tool::Marker | Tool::Blur => Shape::Path(vec![p]),
            Tool::Line => Shape::Line(p, p),
            Tool::Arrow => Shape::Arrow(p, p),
            Tool::Box => Shape::Box(zero),
            Tool::Oval => Shape::Oval(zero),
            Tool::Number => Shape::Number(p, self.sketch.next_number()),
            Tool::Text => {
                if let Some(i) = hit.filter(|i| matches!(self.sketch.marks[*i].shape, Shape::Text(..))) {
                    return self.rewrite(i);
                }
                // The pointer is in the middle of the first line.
                let h = self.text_box(p, "", style.width).h;
                self.typing = Some(Typing { at: (p.0, p.1 - h / 2.0), text: String::new(), caret: 0, edits: None, style });
                self.blink = true;
                return;
            }
            Tool::Move => return,
        };
        self.draft = Some(Mark { tool: self.tool, shape, style });
        self.grab = Grab::Draw(p);
    }
    fn released(&mut self) {
        match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::Frame(from, moved) => {
                let room = self.page().room();
                let f = if moved { whole(between(from, self.point(), false), room) } else { self.under() };
                if f.w >= 2.0 && f.h >= 2.0 {
                    self.choose(f);
                }
            }
            Grab::Pull(_) => {
                let room = self.page().room();
                self.frame = self.frame.map(|f| whole(f, room)).map(|f| rect(f.x, f.y, f.w.max(2.0), f.h.max(2.0))).map(|f| shift(f, 0.0, 0.0, room));
            }
            Grab::Mark(..) | Grab::Slide(_) => self.settle(),
            Grab::Draw(_) => {
                let least = MEANT / self.page().k;
                if let Some(m) = self.draft.take().filter(|m| !m.slight(least)) {
                    self.sketch.add(m);
                }
            }
            Grab::Press(d) if self.spot_at(self.at) == Some(d) => self.act(d),
            _ => {}
        }
        self.over = self.spot_at(self.at);
        self.scan();
    }
    /// Whether something is being said that takes the place of the tools.
    fn waits(&self) -> bool {
        self.note.is_some() && !self.passing
    }
    /// The right button on a tool says what it is for. It closes nothing: that is easily pressed by mistake.
    fn explain(&mut self) {
        if matches!(self.grab, Grab::None) && !self.waits() {
            let d = self.spot_at(self.at).filter(|d| look::help(*d).is_some());
            self.hint = if self.hint == d { None } else { d };
        }
    }
    /// The wheel makes thicker or thinner what is drawn next.
    fn wheel(&mut self, up: bool) {
        if self.pop == Some(Pop::Layers) && self.on_panel(self.at) {
            let shown = self.board().places.iter().filter(|p| matches!(p.act, Do::Layer(_))).count();
            let most = self.sketch.marks.len().saturating_sub(shown);
            self.layers_from = if up { self.layers_from.min(most).saturating_sub(1) } else { (self.layers_from + 1).min(most) };
            self.over = self.spot_at(self.at);
            return;
        }
        let Some((t, _)) = self.subject() else { return };
        let (a, b) = t.range();
        self.alter(|s| s.width = (s.width + if up { 1.0 } else { -1.0 } * (s.width * 0.1).max(1.0).round()).round().clamp(a, b));
        self.settle();
    }
    /// The edge or corner under the pointer. While a tool is in hand only the dots count, or nothing could be drawn
    /// along an edge.
    fn grip_at(&self, p: Point) -> Option<Grip> {
        let (f, reach) = (self.frame?, REACH / self.page().k);
        let g = grip(f, p, reach)?;
        let dot = look::dot(f, g);
        (self.tool == Tool::Move || (p.0 - dot.0).hypot(p.1 - dot.1) <= reach).then_some(g)
    }
    /// The word under the pointer, a little beyond its edges too. Only Move chooses text: any other tool draws over it.
    fn word_at(&self, p: Point) -> Option<usize> {
        if self.tool != Tool::Move {
            return None;
        }
        let (words, frame) = (self.words.as_ref()?, self.frame?);
        let i = reading::nearest(words, p.0, p.1)?;
        let r = words[i].at;
        let area = r.inset(-0.4 * r.h, -0.25 * r.h);
        (frame.contains(p.0, p.1) && frame.contains(r.cx(), r.cy()) && area.contains(p.0, p.1)).then_some(i)
    }
    /// The words that are chosen in the picture itself, as text.
    fn picked_text(&self) -> Option<String> {
        let (words, frame) = (self.words.as_ref()?, self.frame?);
        let some: Vec<Word> = reading::cut(words, self.picked?).into_iter().filter(|w| frame.contains(w.at.cx(), w.at.cy())).collect();
        (!some.is_empty()).then(|| reading::text(&some))
    }
    fn cursor(&self) -> Cursor {
        let p = self.point();
        match (&self.grab, self.frame) {
            (Grab::Pull(g), _) => return Cursor::Edge(*g),
            (Grab::Shift(..) | Grab::Mark(..), _) => return Cursor::Move,
            (Grab::Slide(_) | Grab::Press(_), _) => return Cursor::Hand,
            (Grab::Draw(_) | Grab::Frame(..), _) | (_, None) => return Cursor::Cross,
            (Grab::Words(_) | Grab::Pick(_), _) => return Cursor::Text,
            _ => {}
        }
        let inside = self.frame.is_some_and(|f| f.contains(p.0, p.1));
        if self.over.is_some() {
            Cursor::Hand
        } else if self.on_panel(self.at) || self.pop.is_some() || self.typing.is_some() {
            Cursor::Arrow
        } else if self.reading.is_some() {
            if inside {
                Cursor::Text
            } else {
                Cursor::Arrow
            }
        } else if let Some(g) = self.grip_at(p) {
            Cursor::Edge(g)
        } else if !inside {
            if self.tool == Tool::Move && self.sketch.marks.is_empty() && !self.page().file {
                Cursor::Cross
            } else {
                Cursor::Arrow
            }
        } else if self.tool == Tool::Text {
            Cursor::Text
        } else if self.tool != Tool::Move {
            Cursor::Cross
        } else if self.sketch.at(p, 3.0 / self.page().k).is_some() {
            Cursor::Move
        } else if self.word_at(p).is_some() {
            Cursor::Text
        } else if self.page().file {
            Cursor::Arrow
        } else {
            Cursor::Move
        }
    }

    // The buttons.

    fn act(&mut self, d: Do) {
        if !matches!(d, Do::Pop(_) | Do::Swatch(_) | Do::Fill) {
            self.write();
            // The list of layers stays open while they are being put in order.
            let order = d.layer().is_some() || matches!(d, Do::Undo | Do::Redo | Do::Delete);
            self.pop = self.pop.filter(|p| *p == Pop::Layers && order);
        }
        if matches!(d, Do::Tool(_) | Do::Layer(_) | Do::Read) {
            self.picked = None;
        }
        match d {
            Do::Tool(t) => {
                (self.tool, self.chosen, self.reading) = (t, None, None);
            }
            Do::Undo | Do::Redo => {
                self.chosen = None;
                if d == Do::Undo {
                    self.sketch.undo()
                } else {
                    self.sketch.redo()
                };
            }
            Do::Delete => {
                if let Some(i) = self.chosen.take() {
                    self.sketch.remove(i);
                }
            }
            Do::Layer(i) => (self.tool, self.chosen, self.reading) = (Tool::Move, Some(i).filter(|i| *i < self.sketch.marks.len()), None),
            Do::Raise(i) | Do::Lower(i) => {
                let to = self.sketch.lift(i, matches!(d, Do::Raise(_)));
                // Whatever is held stays held.
                self.chosen = self.chosen.map(|c| {
                    if c == i {
                        to
                    } else if c == to {
                        i
                    } else {
                        c
                    }
                });
            }
            Do::Drop(i) => {
                self.sketch.remove(i);
                self.chosen = self.chosen.filter(|c| *c != i).map(|c| if c > i { c - 1 } else { c });
            }
            Do::Pop(Pop::Layers) if self.sketch.marks.is_empty() && self.typing.is_none() => {}
            Do::Read => {
                (self.chosen, self.tool) = (None, Tool::Move);
                self.reading = match (self.reading.take(), self.frame) {
                    // It has been read already.
                    (None, Some(f)) if self.known(f) => {
                        let words: Vec<Word> = self.words.iter().flatten().filter(|w| f.contains(w.at.cx(), w.at.cy())).cloned().collect();
                        let all = reading::whole(&words, 0, words.len().saturating_sub(1));
                        Some(Reading::Done(words, all))
                    }
                    (None, Some(f)) => {
                        self.jobs.push(Job::Read(f));
                        Some(Reading::Wait)
                    }
                    _ => None,
                };
            }
            Do::Pop(p) => {
                if p == Pop::Layers {
                    // What is being written is a layer too.
                    self.write();
                    self.layers_from = 0;
                }
                self.pop = (self.pop != Some(p)).then_some(p);
                if let Some((_, s)) = self.subject() {
                    self.pick = hsv(s.color);
                }
            }
            Do::Seek(e) => self.jobs.push(Job::Seek(e)),
            Do::Fill => {
                self.alter(|s| s.fill ^= true);
                self.settle();
            }
            Do::Swatch(c) => {
                self.pick = hsv(c);
                self.alter(|s| s.color = c);
                self.settle();
            }
            Do::Save => self.jobs.push(Job::Save),
            Do::Copy => self.copy(),
            Do::Close => self.jobs.push(Job::Close),
            Do::Width | Do::Alpha | Do::Strength | Do::Shade | Do::Hue | Do::Part(_) => {}
        }
        if self.pop == Some(Pop::Layers) && self.sketch.marks.is_empty() {
            self.pop = None;
        }
        self.over = self.spot_at(self.at);
    }
    /// The picture, or, where text was read, the words that are chosen.
    fn copy(&mut self) {
        if let Some(t) = self.picked_text() {
            return self.jobs.push(Job::CopyText(t));
        }
        match &self.reading {
            Some(Reading::Done(w, s)) if !w.is_empty() => {
                let some = reading::cut(w, *s);
                if !some.is_empty() {
                    self.jobs.push(Job::CopyText(reading::text(&some)));
                }
            }
            Some(Reading::Wait) => {}
            _ => self.jobs.push(Job::Copy),
        }
    }
    fn slide(&mut self, d: Do) {
        let Some(r) = self.place_of(d) else { return };
        let (x, y) = (((self.at.0 - r.x) / r.w).clamp(0.0, 1.0), ((self.at.1 - r.y) / r.h).clamp(0.0, 1.0));
        match d {
            Do::Width => self.alter_width(x),
            Do::Alpha => self.alter(|s| s.alpha = (0.05 + 0.95 * x).clamp(0.05, 1.0)),
            Do::Strength => self.alter(|s| s.strength = (0.01 + 0.99 * x).clamp(0.01, 1.0)),
            Do::Shade | Do::Hue => {
                self.pick = if d == Do::Hue { (x * 359.9, self.pick.1, self.pick.2) } else { (self.pick.0, x, 1.0 - y) };
                let c = from_hsv(self.pick.0, self.pick.1, self.pick.2);
                self.alter(|s| s.color = c);
            }
            Do::Part(i) => {
                let Some((_, s)) = self.subject() else { return };
                let mut c = s.color;
                c[i as usize] = (x * 255.0).round() as u8;
                let hue = self.pick.0;
                self.pick = hsv(c);
                if self.pick.1 == 0.0 {
                    self.pick.0 = hue;
                }
                self.alter(|s| s.color = c);
            }
            _ => {}
        }
    }
    fn alter_width(&mut self, x: f32) {
        let Some((t, _)) = self.subject() else { return };
        let (a, b) = t.range();
        // The thin ones are further apart: there every pixel counts.
        let v = a + (b - a) * x * x;
        self.alter(|s| s.width = v.round());
    }
    /// The words of the part have come, or none.
    fn read(&mut self, words: Vec<Word>) {
        if matches!(self.reading, Some(Reading::Wait)) {
            let all = reading::whole(&words, 0, words.len().saturating_sub(1));
            self.reading = Some(Reading::Done(words, all));
        }
    }

    // The keyboard.

    fn escape(&mut self) {
        if self.hint.take().is_some() || self.pop.take().is_some() {
        } else if self.typing.is_some() {
            self.write();
        } else if self.reading.take().is_some() || self.picked.take().is_some() || self.chosen.take().is_some() {
        } else if self.page().file && !self.sketch.marks.is_empty() {
            // The window has its own way to be closed; a key pressed once too often shall not take the work along.
        } else {
            self.jobs.push(Job::Close);
        }
    }
    fn key(&mut self, k: u16, ctrl: bool, shift: bool) {
        let k = VIRTUAL_KEY(k);
        if self.waits() {
            // It may take its time, but nobody has to wait for it.
            if k == VK_ESCAPE {
                self.jobs.push(Job::Close);
            }
            return;
        }
        if self.frame.is_none() {
            match k {
                VK_ESCAPE => self.jobs.push(Job::Close),
                VK_RETURN => self.choose(self.page().room()),
                VK_A if ctrl => self.choose(self.page().room()),
                _ => {}
            }
            return;
        }
        // Straight as soon as Shift goes down, not only when the mouse moves on.
        if k == VK_SHIFT && matches!(self.grab, Grab::Draw(_) | Grab::Mark(..) | Grab::Pick(_) | Grab::Words(_)) {
            return self.moved(self.on, self.at, shift);
        }
        // Ctrl+Z takes back the text that is being written, too: it becomes a mark first.
        if self.typing.is_some() && !(ctrl && matches!(k, VK_S | VK_Z | VK_Y)) {
            return self.type_key(k, ctrl, shift);
        }
        if !matches!(self.grab, Grab::None) {
            return;
        }
        match k {
            VK_ESCAPE => self.escape(),
            VK_RETURN => self.copy(),
            VK_C if ctrl => self.copy(),
            VK_S if ctrl => self.act(Do::Save),
            VK_Z if ctrl && shift => self.act(Do::Redo),
            VK_Y if ctrl => self.act(Do::Redo),
            VK_Z if ctrl => self.act(Do::Undo),
            VK_A if ctrl => {
                if let Some(Reading::Done(w, s)) = &mut self.reading {
                    *s = reading::whole(w, 0, w.len().saturating_sub(1));
                } else if let Some(w) = self.words.as_ref().filter(|w| self.tool == Tool::Move && !w.is_empty() && self.frame.is_some_and(|f| self.known(f))) {
                    (self.chosen, self.picked) = (None, Some(reading::whole(w, 0, w.len() - 1)));
                }
            }
            VK_DELETE | VK_BACK => self.act(Do::Delete),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
                let by = if shift { 10.0 } else { 1.0 };
                let (dx, dy) = match k {
                    VK_LEFT => (-by, 0.0),
                    VK_RIGHT => (by, 0.0),
                    VK_UP => (0.0, -by),
                    _ => (0.0, by),
                };
                let room = self.page().room();
                if let Some(i) = self.chosen {
                    self.sketch.replace(i, self.sketch.marks[i].moved(dx, dy));
                } else if self.tool == Tool::Move && !self.page().file && self.reading.is_none() {
                    self.frame = self.frame.map(|f| shift_by(f, (0.0, 0.0), (dx, dy), room));
                    self.scan();
                }
            }
            _ => {}
        }
    }
    fn type_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        let Some(t) = &mut self.typing else { return };
        let n = t.text.chars().count();
        let line = |t: &Typing, end: bool| {
            let c: Vec<char> = t.text.chars().collect();
            if end {
                c[t.caret..].iter().position(|c| *c == '\n').map_or(n, |i| t.caret + i)
            } else {
                c[..t.caret].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1)
            }
        };
        self.blink = true;
        match k {
            VK_ESCAPE => self.write(),
            VK_RETURN if ctrl => self.write(),
            VK_RETURN => self.type_text("\n"),
            VK_V if ctrl => self.jobs.push(Job::Paste),
            VK_INSERT if shift => self.jobs.push(Job::Paste),
            VK_LEFT => t.caret = t.caret.saturating_sub(1),
            VK_RIGHT => t.caret = (t.caret + 1).min(n),
            VK_HOME => t.caret = line(t, false),
            VK_END => t.caret = line(t, true),
            VK_BACK if t.caret > 0 => {
                t.caret -= 1;
                let at = t.caret;
                t.text = t.text.chars().enumerate().filter(|c| c.0 != at).map(|c| c.1).collect();
            }
            VK_DELETE => {
                let at = t.caret;
                t.text = t.text.chars().enumerate().filter(|c| c.0 != at).map(|c| c.1).collect();
            }
            _ => {}
        }
    }
    fn type_text(&mut self, s: &str) {
        let Some(t) = &mut self.typing else { return };
        let s: String = s.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || !c.is_control()).take(4000).collect();
        let i = t.text.char_indices().nth(t.caret).map_or(t.text.len(), |c| c.0);
        t.text.insert_str(i, &s);
        t.caret += s.chars().count();
        self.blink = true;
    }
    /// Go on with a text that is there.
    fn rewrite(&mut self, i: usize) {
        let m = self.sketch.marks[i].clone();
        if let Shape::Text(r, text) = &m.shape {
            self.typing = Some(Typing { at: (r.x, r.y), caret: text.chars().count(), text: text.clone(), edits: Some(i), style: m.style });
            (self.chosen, self.blink) = (None, true);
        }
    }
    /// The text is done.
    fn write(&mut self) {
        let Some(t) = self.typing.take() else { return };
        let empty = t.text.trim().is_empty();
        let m = Mark { tool: Tool::Text, shape: Shape::Text(self.text_box(t.at, &t.text, t.style.width), t.text), style: t.style };
        match t.edits {
            Some(i) if empty => self.sketch.remove(i),
            Some(i) => self.sketch.replace(i, m),
            None if empty => {}
            None => self.sketch.add(m),
        }
    }

    // The picture.

    /// The picture out of focus. It is made of a few large pixels: what they were cannot be told any more.
    fn blurred(&self, strength: f32) -> Rc<Bitmap> {
        let page = self.page();
        let n = grain(strength, page.dense);
        let mut all = self.blurs.borrow_mut();
        if all.len() > 12 {
            all.clear();
        }
        let make = || {
            let mut p = crop(&page.pic, page.room()).shrink(page.pic.w.div_ceil(n), page.pic.h.div_ceil(n));
            p.blur(1);
            Bitmap::new(p.w, p.h, p.bgra)
        };
        all.entry(n).or_insert_with(make).clone()
    }
    /// The chosen part with everything drawn on it.
    fn picture(&self, paint: impl FnOnce(u32, u32, &dyn Fn(&mut Painter)) -> windows::core::Result<Vec<u8>>) -> windows::core::Result<Pixels> {
        let page = self.page();
        let f = whole(self.frame.unwrap_or(page.room()), page.room());
        if self.sketch.marks.is_empty() {
            return Ok(crop(&page.pic, f));
        }
        let (w, h) = (f.w as u32, f.h as u32);
        let bgra = paint(w, h, &|p| p.zoomed((-f.x, -f.y), 1.0, |p| self.paint_picture(p, false)))?;
        Ok(Pixels { w, h, bgra })
    }
}

fn shift_by(r: Rect, from: Point, to: Point, room: Rect) -> Rect {
    shift(r, to.0 - from.0, to.1 - from.1, room)
}
fn crop(b: &Bitmap, r: Rect) -> Pixels {
    // Without copying the whole picture first.
    let (x, y, w, h) = (r.x as usize, r.y as usize, r.w as usize, r.h as usize);
    let row = |y: usize| (y * b.w as usize + x) * 4;
    Pixels { w: w as u32, h: h as u32, bgra: (y..y + h).flat_map(|y| &b.bgra[row(y)..row(y) + w * 4]).copied().collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::color::rgb;
    fn page(file: bool) -> Page {
        let b = Bitmap::new(1000, 600, (0..1000 * 600).flat_map(|i| [(i % 251) as u8, (i / 1000 % 256) as u8, 90, 255]).collect());
        let (k, origin) = if file { (0.5, (100.0, 50.0)) } else { (0.8, (0.0, 0.0)) };
        Page { w: 800.0, h: 480.0, scale: 1.25, desk: b.clone(), pic: b.clone(), frost: b, file, dense: 1.25, k, origin, windows: vec![rect(100.0, 100.0, 300.0, 200.0)] }
    }
    fn snip(file: bool) -> Snip {
        Snip::new(Rc::new(smooth_compose::Gfx::fonts().unwrap()), Palette::new(true, rgb(0x7aa2f7), 0.7), vec![page(file)], Kit::default())
    }
    /// From one place on the screen to another, in units.
    fn drag(s: &mut Snip, a: Point, b: Point) {
        s.pressed(0, a, false, false);
        s.moved(0, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), false);
        s.moved(0, b, false);
        s.released();
    }
    fn press(s: &mut Snip, d: Do) {
        let r = s.place_of(d).unwrap_or_else(|| panic!("no {d:?}"));
        drag(s, r.center_point(), r.center_point());
    }
    fn framed() -> Snip {
        let mut s = snip(false);
        drag(&mut s, (80.0, 40.0), (480.0, 240.0));
        // Its text is read at once.
        assert_eq!(std::mem::take(&mut s.jobs), [Job::Scan(rect(100.0, 50.0, 500.0, 250.0))]);
        s
    }
    #[test]
    fn only_move_chooses_text() {
        let mut s = framed();
        // Nothing is in hand at first; a tool has to be taken.
        assert_eq!((s.tool, snip(true).tool), (Tool::Move, Tool::Move));
        let word = |text: &str, x| Word { text: text.into(), at: rect(x, 100.0, 50.0, 20.0), line: 0 };
        s.scanned(vec![word("one", 200.0), word("two", 260.0), word("three", 320.0)]);
        let (first, second) = ((180.0, 88.0), (228.0, 88.0));
        for (n, t) in [Tool::Brush, Tool::Marker, Tool::Blur, Tool::Line, Tool::Arrow, Tool::Box].into_iter().enumerate() {
            s.act(Do::Tool(t));
            s.moved(0, first, false);
            assert_eq!((s.cursor(), s.word_at(s.point())), (Cursor::Cross, None), "{t:?}");
            // Shapes have to have a height.
            drag(&mut s, first, (second.0, second.1 + 12.0));
            assert_eq!((s.picked, s.sketch.marks.len()), (None, n + 1), "{t:?}");
            s.key(VK_A.0, true, false);
            assert_eq!(s.picked, None, "{t:?}");
        }
        // Without a tool in hand it can be chosen again.
        while !s.sketch.marks.is_empty() {
            s.act(Do::Undo);
        }
        s.act(Do::Tool(Tool::Move));
        s.moved(0, first, false);
        assert_eq!(s.cursor(), Cursor::Text);
        drag(&mut s, (162.0, 88.0), (246.0, 88.0));
        assert_eq!(s.picked_text().as_deref(), Some("one two"));
    }
    #[test]
    fn choosing_text_in_the_frame_on_the_screen() {
        let mut s = framed();
        s.act(Do::Tool(Tool::Move));
        let k = s.pages[0].k;
        let on = |x: f32, y: f32| (x * k, y * k);
        let word = |t: &str, x: f32| Word { text: t.into(), at: rect(x, 100.0, 50.0, 20.0), line: 0 };
        s.moved(0, on(225.0, 110.0), false);
        assert_eq!(s.cursor(), Cursor::Move, "nothing has been read yet");
        s.scanned(vec![word("one", 200.0), word("two", 260.0), word("far", 700.0)]);
        assert_eq!((s.cursor(), s.jobs.len()), (Cursor::Text, 0));
        // Over text a drag chooses it, and the frame stays.
        let was = s.frame;
        drag(&mut s, on(203.0, 110.0), on(308.0, 110.0));
        assert_eq!((s.frame, s.picked_text().as_deref()), (was, Some("one two")));
        s.key(VK_C.0, true, false);
        assert_eq!(std::mem::take(&mut s.jobs), [Job::CopyText("one two".into())]);
        // The button knows them already.
        press(&mut s, Do::Read);
        assert!(s.jobs.is_empty() && matches!(&s.reading, Some(Reading::Done(w, ..)) if w.len() == 2));
        press(&mut s, Do::Read);
        // Twice copies the picture, even on a word.
        s.pressed(0, on(225.0, 110.0), false, true);
        s.released();
        assert_eq!(std::mem::take(&mut s.jobs), [Job::Copy]);
        // Beside the text it moves the frame, and what is new in it is read, one part at a time.
        drag(&mut s, on(400.0, 200.0), on(440.0, 200.0));
        assert!(s.frame != was && s.picked.is_none());
        assert!(matches!(s.jobs[..], [Job::Scan(r)] if Some(r) == s.frame));
        s.jobs.clear();
        drag(&mut s, on(400.0, 200.0), on(440.0, 200.0));
        assert!(s.jobs.is_empty(), "the last part is still being read");
        s.scanned(vec![word("two", 260.0)]);
        assert!(matches!(s.jobs[..], [Job::Scan(r)] if Some(r) == s.frame));
        // Another part: the old words are not in it.
        s.jobs.clear();
        s.pressed(0, on(20.0, 20.0), false, false);
        assert!(s.frame.is_none() && s.words.is_none());
    }
    #[test]
    fn choosing_a_part() {
        assert_eq!(framed().frame, Some(rect(100.0, 50.0, 500.0, 250.0)));
        // A click takes the window, and next to it the whole screen.
        for (at, want) in [((160.0, 160.0), rect(100.0, 100.0, 300.0, 200.0)), ((700.0, 400.0), rect(0.0, 0.0, 1000.0, 600.0))] {
            let mut s = snip(false);
            drag(&mut s, at, at);
            assert_eq!(s.frame, Some(want));
        }
        let mut s = framed();
        drag(&mut s, (480.0, 240.0), (400.0, 160.0));
        assert_eq!(s.frame, Some(rect(100.0, 50.0, 400.0, 150.0)), "by a corner");
        assert!(s.sketch.marks.is_empty());
        s.act(Do::Tool(Tool::Move));
        drag(&mut s, (200.0, 100.0), (0.0, 100.0));
        assert_eq!(s.frame, Some(rect(0.0, 50.0, 400.0, 150.0)), "moved, but not off the screen");
        // A picture from a file is there whole.
        assert_eq!(snip(true).frame, Some(rect(0.0, 0.0, 1000.0, 600.0)));
    }
    #[test]
    fn every_tool_leaves_its_mark() {
        let mut s = framed();
        for (n, t) in Tool::ALL.into_iter().filter(|t| !matches!(t, Tool::Move | Tool::Text)).enumerate() {
            press(&mut s, Do::Tool(t));
            drag(&mut s, (150.0, 100.0), (300.0, 180.0));
            assert_eq!((s.sketch.marks.len(), s.sketch.marks[n].tool), (n + 1, t));
        }
        let n = s.sketch.marks.len();
        assert_eq!(s.sketch.marks.iter().filter(|m| matches!(m.shape, Shape::Line(..))).count(), 1);
        s.key(VK_Z.0, true, false);
        s.key(VK_Z.0, true, false);
        s.key(VK_Y.0, true, false);
        assert_eq!(s.sketch.marks.len(), n - 1);
        // A click with a tool that has to be dragged leaves nothing.
        press(&mut s, Do::Tool(Tool::Arrow));
        drag(&mut s, (200.0, 200.0), (200.0, 200.0));
        assert_eq!(s.sketch.marks.len(), n - 1);
        assert_eq!(s.frame, Some(rect(100.0, 50.0, 500.0, 250.0)));
    }
    #[test]
    fn layers() {
        let mut s = framed();
        s.act(Do::Pop(Pop::Layers));
        assert_eq!(s.pop, None, "there is nothing to list yet");
        for (n, t) in [Tool::Line, Tool::Box, Tool::Oval].into_iter().enumerate() {
            press(&mut s, Do::Tool(t));
            drag(&mut s, (120.0 + 60.0 * n as f32, 100.0), (160.0 + 60.0 * n as f32, 140.0));
        }
        let tools = |s: &Snip| s.sketch.marks.iter().map(|m| m.tool).collect::<Vec<_>>();
        press(&mut s, Do::Pop(Pop::Layers));
        press(&mut s, Do::Layer(0));
        assert_eq!((s.pop, s.chosen, s.tool), (Some(Pop::Layers), Some(0), Tool::Move));
        press(&mut s, Do::Raise(0));
        assert_eq!((tools(&s), s.chosen), (vec![Tool::Box, Tool::Line, Tool::Oval], Some(1)));
        press(&mut s, Do::Drop(0));
        assert_eq!((tools(&s), s.chosen), (vec![Tool::Line, Tool::Oval], Some(0)));
        press(&mut s, Do::Undo);
        press(&mut s, Do::Undo);
        assert_eq!((tools(&s), s.pop), (vec![Tool::Line, Tool::Box, Tool::Oval], Some(Pop::Layers)));
        (0..3).for_each(|_| press(&mut s, Do::Drop(0)));
        assert_eq!((s.sketch.marks.len(), s.pop), (0, None));
        // More than fit: the wheel goes through them, and no further.
        for i in 0..9 {
            s.sketch.add(Mark { tool: Tool::Number, shape: Shape::Number((200.0 + 20.0 * i as f32, 100.0), i + 1), style: Style::default() });
        }
        press(&mut s, Do::Pop(Pop::Layers));
        assert!(s.place_of(Do::Layer(8)).is_some() && s.place_of(Do::Layer(0)).is_none());
        s.at = s.place_of(Do::Layer(8)).unwrap().center_point();
        (0..20).for_each(|_| s.wheel(false));
        assert!(s.place_of(Do::Layer(0)).is_some() && s.place_of(Do::Layer(8)).is_none());
        s.wheel(true);
        assert!(s.place_of(Do::Layer(0)).is_none());
    }
    #[test]
    fn the_right_button_explains_and_closes_nothing() {
        let mut s = framed();
        let frame = s.frame;
        let at = |s: &Snip, d: Do| s.place_of(d).unwrap().center_point();
        let brush = Do::Tool(Tool::Brush);
        let p = at(&s, brush);
        s.moved(0, p, false);
        s.explain();
        assert_eq!(s.hint, Some(brush));
        // Escape takes only that away, and so does another button under the pointer.
        s.key(VK_ESCAPE.0, false, false);
        assert_eq!((s.hint, s.frame), (None, frame));
        s.explain();
        let p = at(&s, Do::Read);
        s.moved(0, p, false);
        assert_eq!(s.hint, None);
        for p in [(300.0, 150.0), (5.0, 5.0)] {
            s.moved(0, p, false);
            (0..5).for_each(|_| s.explain());
        }
        assert!(s.hint.is_none() && s.frame == frame && !s.jobs.iter().any(|j| matches!(j, Job::Close)));
        assert!(Tool::ALL.into_iter().all(|t| look::help(Do::Tool(t)).is_some()));
    }
    #[test]
    fn said_in_passing() {
        let mut s = framed();
        s.note = Some("Copied".into());
        assert!(s.place_of(Do::Copy).is_none(), "there is nothing to do meanwhile");
        s.passing = true;
        press(&mut s, Do::Tool(Tool::Line));
        drag(&mut s, (120.0, 100.0), (200.0, 140.0));
        assert_eq!(s.sketch.marks.len(), 1);
    }
    #[test]
    fn shift_and_a_step_back() {
        let mut s = framed();
        press(&mut s, Do::Tool(Tool::Line));
        s.pressed(0, (120.0, 100.0), false, false);
        s.moved(0, (240.0, 108.0), false);
        // Straight at once, and as it was when Shift is let go.
        let end = |s: &Snip| if let Some(Shape::Line(a, b)) = s.draft.as_ref().map(|m| m.shape.clone()) { b.1 - a.1 } else { panic!() };
        s.key(VK_SHIFT.0, false, true);
        assert!(end(&s).abs() < 0.01);
        s.moved(0, (240.0, 108.0), false);
        assert!(end(&s) > 9.0);
        s.moved(0, (240.0, 108.0), true);
        s.released();
        s.act(Do::Tool(Tool::Move));
        s.pressed(0, (180.0, 100.0), false, false);
        s.moved(0, (190.0, 140.0), true);
        s.released();
        assert_eq!(s.sketch.marks[0].bounds().cx(), s.page().to_pic((180.0, 0.0)).0, "with Shift it only goes down");
        // Ctrl+Z in the middle of a text takes the text back, not what was before it.
        s.act(Do::Tool(Tool::Text));
        drag(&mut s, (300.0, 200.0), (300.0, 200.0));
        s.type_text("oops");
        s.key(VK_Z.0, true, false);
        assert!(s.typing.is_none() && s.sketch.marks.len() == 1);
        s.key(VK_Z.0, true, false);
        s.key(VK_Z.0, true, false);
        assert!(s.sketch.marks.is_empty());
    }
    #[test]
    fn writing_and_writing_again() {
        let mut s = framed();
        press(&mut s, Do::Tool(Tool::Text));
        drag(&mut s, (200.0, 100.0), (200.0, 100.0));
        s.type_text("Привт");
        s.key(VK_LEFT.0, false, false);
        s.type_text("е");
        s.key(VK_END.0, false, false);
        s.key(VK_RETURN.0, false, false);
        s.type_text("ок");
        s.key(VK_HOME.0, false, false);
        s.key(VK_DELETE.0, false, false);
        s.key(VK_ESCAPE.0, false, false);
        assert!(s.jobs.is_empty());
        let text = |s: &Snip| if let Shape::Text(r, t) = &s.sketch.marks[0].shape { (*r, t.clone()) } else { panic!() };
        let (r, t) = text(&s);
        assert_eq!(t, "Привет\nк");
        assert!(r.h > s.style(Tool::Text).width * 2.0 && r.w > 30.0, "{r:?}");
        // A click on it goes on with it, and larger letters take more room.
        let at = s.page().to_page(r).center_point();
        drag(&mut s, at, at);
        assert_eq!(s.typing.as_ref().and_then(|t| t.edits), Some(0));
        s.wheel(true);
        s.key(VK_ESCAPE.0, false, false);
        assert!(s.sketch.marks.len() == 1 && text(&s).0.w > r.w);
        // Emptied, it is gone.
        drag(&mut s, at, at);
        (0..20).for_each(|_| s.key(VK_BACK.0, false, false));
        s.key(VK_ESCAPE.0, false, false);
        assert!(s.sketch.marks.is_empty() && s.sketch.undo() && s.sketch.marks.len() == 1);
    }
    #[test]
    fn changing_what_is_there() {
        let mut s = framed();
        press(&mut s, Do::Tool(Tool::Box));
        drag(&mut s, (150.0, 100.0), (300.0, 180.0));
        press(&mut s, Do::Tool(Tool::Move));
        assert!(s.subject().is_none());
        drag(&mut s, (150.0, 140.0), (170.0, 150.0));
        assert_eq!((s.chosen, &s.sketch.marks[0].shape), (Some(0), &Shape::Box(rect(212.5, 137.5, 187.5, 100.0))));
        press(&mut s, Do::Pop(Pop::Color));
        press(&mut s, Do::Swatch(look::SWATCHES[4]));
        assert_eq!(s.sketch.marks[0].style.color, look::SWATCHES[4]);
        let r = s.place_of(Do::Part(0)).unwrap();
        drag(&mut s, (r.x, r.cy()), (r.right(), r.cy()));
        assert_eq!(s.sketch.marks[0].style.color[0], 255);
        // One step back for a whole drag of the slider.
        s.act(Do::Undo);
        assert_eq!(s.sketch.marks[0].style.color, look::SWATCHES[4]);
        // The next one is drawn as this one was.
        assert_eq!(s.kit.style(Tool::Box).color[0], 255);
    }
    #[test]
    fn reading_and_leaving() {
        let mut s = framed();
        press(&mut s, Do::Read);
        assert_eq!(s.jobs, [Job::Read(rect(100.0, 50.0, 500.0, 250.0))]);
        s.key(VK_RETURN.0, false, false);
        assert_eq!(s.jobs.len(), 1, "nothing is copied before it has been read");
        s.read(["one", "two", "three"].iter().enumerate().map(|(i, t)| Word { text: t.to_string(), at: rect(200.0 + 60.0 * i as f32, 100.0, 50.0, 20.0), line: 0 }).collect());
        s.jobs.clear();
        press(&mut s, Do::Copy);
        assert_eq!(s.jobs, [Job::CopyText("one two three".into())]);
        // A click is a word, a drag some letters.
        drag(&mut s, (228.0, 88.0), (228.0, 88.0));
        s.jobs.clear();
        s.key(VK_C.0, true, false);
        assert_eq!(s.jobs, [Job::CopyText("two".into())]);
        drag(&mut s, (209.0, 88.0), (294.0, 88.0));
        s.jobs.clear();
        s.key(VK_C.0, true, false);
        assert_eq!(s.jobs, [Job::CopyText("two three".into())]);
        s.jobs.clear();
        s.key(VK_ESCAPE.0, false, false);
        assert!(s.jobs.is_empty() && s.reading.is_none());
        s.key(VK_ESCAPE.0, false, false);
        assert_eq!(s.jobs, [Job::Close]);
    }
    #[test]
    fn choosing_text_in_the_picture_itself() {
        let mut s = snip(true);
        s.act(Do::Tool(Tool::Move));
        let word = |t: &str, x: f32, line: usize| Word { text: t.into(), at: rect(x, 200.0 + 40.0 * line as f32, 50.0, 20.0), line };
        // The page shows the picture at a half, moved by 100 and 50.
        let on = |x: f32, y: f32| (100.0 + x / 2.0, 50.0 + y / 2.0);
        s.moved(0, on(225.0, 210.0), false);
        assert_eq!(s.cursor(), Cursor::Arrow, "nothing has been read yet");
        s.words = Some(vec![word("one", 200.0, 0), word("two", 260.0, 0), word("three", 200.0, 1)]);
        assert_eq!(s.cursor(), Cursor::Text);
        // A click alone chooses nothing; a drag does, over the end of a line too.
        drag(&mut s, on(225.0, 210.0), on(225.0, 210.0));
        assert_eq!(s.picked, None);
        drag(&mut s, on(262.0, 210.0), on(248.0, 250.0));
        s.key(VK_C.0, true, false);
        assert_eq!(s.jobs, [Job::CopyText("two\nthree".into())]);
        s.jobs.clear();
        press(&mut s, Do::Copy);
        assert_eq!(s.jobs, [Job::CopyText("two\nthree".into())]);
        s.jobs.clear();
        // Beside the text the choice ends, and what is copied is the picture again.
        drag(&mut s, on(600.0, 400.0), on(600.0, 400.0));
        s.key(VK_C.0, true, false);
        assert_eq!((s.picked, s.jobs.as_slice()), (None, [Job::Copy].as_slice()));
        s.jobs.clear();
        // Twice on a word is that word; Escape lets go of it and leaves the window alone.
        s.pressed(0, on(285.0, 210.0), false, true);
        s.released();
        assert_eq!(s.picked_text().as_deref(), Some("two"));
        // From there on it goes by words, as a drag with Shift does.
        s.pressed(0, on(285.0, 210.0), false, true);
        s.moved(0, on(212.0, 210.0), false);
        s.released();
        assert_eq!(s.picked_text().as_deref(), Some("one two"));
        s.pressed(0, on(236.0, 210.0), false, false);
        s.moved(0, on(290.0, 210.0), true);
        assert_eq!(s.picked_text().as_deref(), Some("one two"));
        s.moved(0, on(290.0, 210.0), false);
        s.released();
        assert_eq!(s.picked_text().as_deref(), Some("e tw"));
        // Two letters in the middle, backwards too.
        drag(&mut s, on(240.0, 250.0), on(218.0, 250.0));
        assert_eq!(s.picked_text().as_deref(), Some("re"));
        s.key(VK_ESCAPE.0, false, false);
        assert!(s.picked.is_none() && s.jobs.is_empty());
        // With a tool in hand the text is a picture like any other.
        press(&mut s, Do::Tool(Tool::Box));
        drag(&mut s, on(200.0, 200.0), on(400.0, 300.0));
        assert!(s.picked.is_none() && s.sketch.marks.len() == 1);
        // The button has no need to read it again.
        press(&mut s, Do::Read);
        assert!(s.jobs.is_empty() && matches!(&s.reading, Some(Reading::Done(w, ((0, 0), (2, 5)))) if w.len() == 3));
    }
    #[test]
    fn a_blurred_part_cannot_be_read_back() {
        for k in [0.5, 0.8, 2.0] {
            let mut s = snip(true);
            s.pages[0].k = k;
            let b = s.blurred(0.01);
            assert!(b.w * 7 <= 1007 && b.h * 7 <= 607, "{}x{} at {k}", b.w, b.h);
        }
        // It is a brush: a stroke, as wide as it is set to.
        let mut s = framed();
        press(&mut s, Do::Tool(Tool::Blur));
        drag(&mut s, (150.0, 100.0), (300.0, 180.0));
        let m = s.sketch.marks[0].clone();
        assert!(matches!(&m.shape, Shape::Path(v) if v.len() == 3) && m.style.width == 40.0 / 0.8);
        let r = s.place_of(Do::Strength).unwrap();
        drag(&mut s, (r.x, r.cy()), (r.right(), r.cy()));
        assert_eq!((s.kit.style(Tool::Blur).strength, s.kit.style(Tool::Blur).width), (1.0, 40.0));
    }
    #[test]
    fn the_editor() {
        // What is chosen goes to the window, dragged, clicked or with a key.
        let mut s = snip(false);
        s.window = true;
        drag(&mut s, (80.0, 40.0), (480.0, 240.0));
        drag(&mut s, (160.0, 160.0), (160.0, 160.0));
        s.key(VK_RETURN.0, false, false);
        assert_eq!(s.jobs, [Job::Open(rect(100.0, 50.0, 500.0, 250.0)), Job::Open(rect(100.0, 100.0, 300.0, 200.0)), Job::Open(rect(0.0, 0.0, 1000.0, 600.0))]);
        assert_eq!(s.frame, None);
        // However large the window is, the picture lies above the panels, and those are inside.
        for (w, h) in [(850, 600), (1500, 700), (2560, 1400), (900, 1400)] {
            let mut s = snip(true);
            s.pages[0].fit(w, h, 1.25);
            let (w, h) = (w as f32 / 1.25, h as f32 / 1.25);
            for t in [Tool::Move, Tool::Box, Tool::Blur] {
                s.act(Do::Tool(t));
                for pop in [None, Some(Pop::Color), Some(Pop::Seek), Some(Pop::Layers)] {
                    if pop == Some(Pop::Color) && !t.colored() {
                        continue;
                    }
                    s.pop = pop;
                    let b = s.board();
                    let pic = s.page().to_page(s.page().room());
                    assert!(pic.x >= 0.0 && pic.y >= 0.0 && pic.right() <= w && pic.bottom() <= b.panels[0].0.y, "{pic:?}");
                    assert!(b.panels.iter().all(|(r, _)| r.x >= 0.0 && r.y >= 0.0 && r.right() <= w && r.bottom() <= h), "{w}x{h} {t:?} {pop:?}");
                }
            }
        }
        // Esc leaves, but not with something drawn.
        let mut s = snip(true);
        s.key(VK_ESCAPE.0, false, false);
        assert_eq!(s.jobs, [Job::Close]);
        s.jobs.clear();
        s.act(Do::Tool(Tool::Brush));
        drag(&mut s, (200.0, 100.0), (300.0, 150.0));
        s.key(VK_ESCAPE.0, false, false);
        assert!(s.jobs.is_empty() && s.sketch.marks.len() == 1);
    }
    #[test]
    fn the_panels_stay_on_the_screen() {
        for (a, b) in [((80.0, 40.0), (480.0, 240.0)), ((2.0, 2.0), (30.0, 30.0)), ((780.0, 460.0), (799.0, 479.0)), ((0.0, 0.0), (799.0, 479.0)), ((300.0, 300.0), (500.0, 470.0))] {
            let mut s = snip(false);
            drag(&mut s, a, b);
            assert!(s.frame.is_some());
            for t in [Tool::Move, Tool::Box, Tool::Blur] {
                s.act(Do::Tool(t));
                for pop in [None, Some(Pop::Color), Some(Pop::Seek), Some(Pop::Layers)] {
                    if pop == Some(Pop::Color) && !t.colored() {
                        continue;
                    }
                    s.pop = pop;
                    let board = s.board();
                    for (r, _) in &board.panels {
                        assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= 800.0 && r.bottom() <= 480.0, "{t:?} {pop:?} {a:?}: {r:?}");
                    }
                    for (i, x) in board.panels.iter().enumerate() {
                        for y in &board.panels[..i] {
                            assert!(x.0.x >= y.0.right() || y.0.x >= x.0.right() || x.0.y >= y.0.bottom() || y.0.y >= x.0.bottom(), "{t:?} {pop:?} {a:?}: {x:?} over {y:?}");
                        }
                    }
                }
            }
        }
    }
}
