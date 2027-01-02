//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const SHUFFLE: char = '\u{E8B1}';
    pub const REPEAT_ONE: char = '\u{E8ED}';
    pub const HEART: char = '\u{EB51}';
    pub const HEART_FULL: char = '\u{EB52}';
    pub const WORDS: char = '\u{ED1E}';
    pub const BELL: char = '\u{EA8F}';
    pub const NOTE: char = '\u{E70B}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const BROOM: char = '\u{EA99}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    /// The cross of a window, as thin and as large as the signs beside it.
    pub const SHUT: char = '\u{E8BB}';
    /// The buttons in the corner of a window.
    pub const MINIMIZE: char = '\u{E921}';
    pub const MAXIMIZE: char = '\u{E922}';
    pub const RESTORE: char = '\u{E923}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    /// A blank page: a file of any kind.
    pub const PAGE: char = '\u{E7C3}';
    /// A page with words on it: a document.
    pub const ARTICLE: char = '\u{F000}';
    pub const VIDEO: char = '\u{E714}';
    pub const MUSIC: char = '\u{EC4F}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const STOPWATCH: char = '\u{E916}';
    pub const TIMER: char = smooth_compose::painter::HOURGLASS;
    pub const ALARM: char = smooth_compose::painter::ALARM;
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const TERMINAL: char = '\u{E756}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const UNDO: char = '\u{E7A7}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const MIC_OFF: char = '\u{F781}';
    pub const TO_FRONT: char = '\u{E898}';
    pub const TASKBAR: char = '\u{E75B}';
    pub const RENAME: char = '\u{E8AC}';
    pub const MOUSE: char = '\u{E962}';
    pub const FLAG: char = '\u{E7C1}';
    pub const REPEAT: char = '\u{E8EE}';
    pub const TAG: char = '\u{E8EC}';
    pub const BULLETS: char = '\u{E8FD}';
    pub const CHECKS: char = '\u{E9D5}';
    pub const SNOOZE: char = '\u{EC92}';
    /// Not a letter of the font: the sign of the program.
    pub const LOGO: char = '\u{3}';
    pub const GAMEPAD: char = '\u{E7FC}';
    pub const PHONE: char = '\u{E8EA}';
    pub const LIST: char = '\u{EA37}';
    pub const TILES: char = '\u{ECA5}';
    /// A character and the letter A: languages.
    pub const LANGUAGE: char = '\u{E775}';
    pub const POPOUT: char = '\u{E8A7}';
    pub const CUT: char = '\u{E8C6}';
    // The sections of the settings, in the list on the left.
    pub const THEME: char = '\u{E7A1}';
    pub const DROP: char = '\u{EB42}';
    pub const SHAPE: char = '\u{E7FB}';
    pub const LAYERS: char = '\u{E81E}';
    pub const SPARKLE: char = '\u{F4A5}';
    pub const SLIDERS: char = '\u{E9E9}';
    pub const GRIP: char = '\u{E76F}';
    pub const GRID: char = '\u{E8A9}';
    pub const REPORT: char = '\u{E9F9}';
    pub const MAIL: char = '\u{E715}';
    pub const SWITCH: char = '\u{E8CB}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// The sign of Start, which flows from shape to shape.
    Flow(Rc<crate::sign::Paints>, smooth_core::config::StartSign),
    /// The sign of the program.
    Logo,
    /// Our own settings among the apps.
    Gear,
    /// A sign of its own that glides from place to place: how large and of which colour.
    Glyph(char, f32, Color),
}
impl Drawn {
    /// Whether it is a part of the Start button.
    pub fn of_start(&self) -> bool {
        matches!(self, Drawn::Flow(..))
    }
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Glyph(a, x, c), Drawn::Glyph(b, y, d)) => a == b && x == y && c == d,
            (Drawn::Logo, Drawn::Logo) => true,
            (Drawn::Flow(a, x), Drawn::Flow(b, y)) => a == b && x == y,
            (Drawn::Gear, Drawn::Gear) => true,
            _ => false,
        }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    /// The ground of a field that opens out of a button: it lies under everything painted, and glides.
    pub pill: Option<(Rect, Color)>,
    /// The row of apps: which one comes first, and where the row is.
    pub rolled: Option<(usize, Rect)>,
    pub wave: Option<(Rect, Color)>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
    /// The rows of the open page of the settings, and how far down it they are.
    pub rows: Vec<(String, f32)>,
}

impl Out {
    /// Forget all whose middle is above or below this place.
    pub fn keep(&mut self, a: Rect) {
        let there = |r: &Rect| r.cy() >= a.y && r.cy() <= a.bottom();
        let Out { spots, body: _, caret, ring, sprites, pill, rolled, wave, thumbs, marquee, edits, rows: _ } = self;
        spots.retain(|s| there(&s.r));
        sprites.retain(|s| there(&s.r));
        thumbs.retain(|t| there(&t.1));
        edits.retain(|e| there(&e.1));
        caret.take_if(|r| !there(r));
        ring.take_if(|r| !there(&r.0));
        pill.take_if(|r| !there(&r.0));
        rolled.take_if(|r| !there(&r.1));
        wave.take_if(|r| !there(&r.0));
        marquee.take_if(|r| !there(&r.0));
    }
    /// Everything `dy` further down.
    pub fn shift(&mut self, dy: f32) {
        let Out { spots, body, caret, ring, sprites, pill, rolled, wave, thumbs, marquee, edits, rows: _ } = self;
        let all = spots.iter_mut().map(|s| &mut s.r).chain(body.iter_mut().map(|b| &mut b.0)).chain(caret.iter_mut()).chain(ring.iter_mut().map(|r| &mut r.0));
        let all = all.chain(sprites.iter_mut().map(|s| &mut s.r)).chain(pill.iter_mut().map(|p| &mut p.0)).chain(rolled.iter_mut().map(|r| &mut r.1));
        let all = all.chain(wave.iter_mut().map(|w| &mut w.0)).chain(thumbs.iter_mut().map(|t| &mut t.1)).chain(marquee.iter_mut().map(|m| &mut m.0));
        for r in all.chain(edits.iter_mut().map(|e| &mut e.1)) {
            r.y += dy;
        }
    }
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
    /// The view is a window pulled away from the bar.
    pub loose: bool,
    /// How much of its longest name the pill gives up, so that the programs have room.
    pub slim: f32,
}
impl Ctx {
    /// For a window pulled away from the bar.
    pub fn apart(self) -> Ctx {
        Ctx { loose: true, ..self }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

/// How much smaller than asked a line may be set to fit.
const NEARLY: f32 = 0.93;

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    /// The size at which a line fits a width, not below `least` of what was asked.
    pub fn fitted(&self, s: &str, w: f32, size: f32, weight: u16, least: f32) -> f32 {
        let long = self.p.measure(s, size, weight);
        if long <= w || long <= 0.0 {
            return size;
        }
        // Rounded down, and a little less: letters do not shrink quite evenly.
        let to = (size * (w / long) * 10.0 - 0.5).floor() / 10.0;
        if to >= size * least {
            to
        } else {
            size
        }
    }
    // A line that is only a little too long is set a little smaller rather than cut.
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        let size = self.fitted(s, r.w, size, weight, NEARLY);
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        let size = self.fitted(s, r.w, size, weight, NEARLY);
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        let size = self.fitted(s, r.w, size, weight, NEARLY);
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.p.fill(r, 16.0, self.c.card);
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        self.p.fill(r, q, bg);
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&self, r: Rect, pad: f32, on: bool) {
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        self.p.fill(t, 12.0, if on { self.c.accent } else { self.c.track });
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        self.p.circle(x, t.cy(), 8.5, if on { self.c.on_accent } else { self.c.dim });
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.p.fill(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.p.fill(fill, q, self.c.accent);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.p.fill(r, 12.0, self.c.well);
        let inner = r.inset(3.0, 3.0);
        let mut cells = inner.columns(items.len(), 3.0);
        // As wide as each other, unless a long word needs some of the room of the short ones.
        let need: Vec<f32> = items.iter().map(|i| self.p.measure(&i.0, 12.5, 600).ceil() + 12.0).collect();
        if need.iter().zip(&cells).any(|(n, c)| *n > c.w) {
            let free = inner.w - 3.0 * (items.len() as f32 - 1.0);
            let all: f32 = need.iter().sum();
            let spare = (free - all) / items.len() as f32;
            let mut x = inner.x;
            for (n, c) in need.iter().zip(&mut cells) {
                let w = if spare >= 0.0 { n + spare } else { n * free / all };
                *c = rect(x, inner.y, w, inner.h);
                x += w + 3.0;
            }
        }
        for ((label, on, act), cell) in items.iter().zip(cells) {
            if *on {
                self.p.fill(cell, 9.5, self.c.raised);
            }
            self.center(
                label,
                cell.inset(((cell.w - self.p.measure(label, 12.5, 600).ceil()) / 2.0 - 1.0).clamp(4.0, crate::views::clear(4.0, 9.5, cell.h).max(4.0)), 0.0),
                12.5,
                if *on { 600 } else { 400 },
                if *on { self.c.text } else { self.c.dim },
            );
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        self.p.fill(r, (r.h / 2.0).min(14.0), if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f.secret();
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.shown() } else { t.text.clone() });
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let x = |at: usize| self.p.measure(&shown.chars().take(at).collect::<String>(), size, 400);
        let caret = x(if on { t.shown_caret() } else { t.caret });
        // What an input method is still putting together is underlined.
        let composed = t.composed_at().filter(|_| on).map(|(l, r)| (x(l), x(r)));
        let marked = t.selection();
        let marked = (marked.0 != marked.1 && composed.is_none()).then(|| (x(marked.0), x(marked.1)));
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        if let Some((l, r)) = composed {
            self.p.fill(rect(a.x + l - shift, a.cy() + size * 0.65, r - l, 1.5), 0.75, self.c.accent);
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// An icon of the font, or the sign of the program.
    pub fn glyph(&self, glyph: char, r: Rect, size: f32, col: Color) {
        if glyph == g::LOGO {
            crate::logo::draw(self.st, self.p, r.center(size * 1.4, size * 1.4));
        } else {
            self.p.icon(glyph, r, size, col);
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) if k == SETTINGS => draw_sprite(self.p, self.st, &Drawn::Gear, r),
            IconRef::App(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r.center(r.w * optical(&b), r.h * optical(&b)), 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
            IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Whoever uses this computer: their picture in a circle, or the first letter of their name.
    pub fn me(&self, r: Rect) {
        if let Some(b) = self.st.me() {
            return self.p.image(&b, r, r.h / 2.0, 1.0);
        }
        let name = if self.st.user.is_empty() { &self.st.cfg.general.name } else { &self.st.user };
        let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
        self.p.fill(r, r.h / 2.0, self.c.accent);
        self.center(&initial, r, r.h * 0.45, 600, self.c.on_accent);
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    /// Whoever a notification is from, `size` large; a colour that was picked shows itself.
    pub fn told_by(&mut self, n: &smooth_platform::notify::Note, r: Rect, size: f32) {
        let own = r.center(size - 4.0, size - 4.0);
        if let Some((_, _, end)) = self.st.hidden.filter(|_| crate::views::bar::agreed(self.st)) {
            // The seconds that are left to think better of it.
            let left = (end.saturating_duration_since(std::time::Instant::now()).as_millis().div_ceil(1000) as f32).max(1.0);
            self.p.ring(own.cx(), own.cy(), own.w.min(own.h) / 2.0 - 1.5, 3.0, left / crate::acts::HIDDEN.as_secs_f32(), self.c.accent, self.c.track);
            return self.center(&left.to_string(), own, 14.0, 600, self.c.text);
        }
        match Color::parse(&n.body) {
            _ if !n.aumid.is_empty() || n.face.is_some() => self.sender(n, r.center(size, size)),
            Some(picked) => self.p.fill(own, 9.0, picked),
            None if n.app == smooth_core::APP => crate::logo::draw(self.st, self.p, own),
            None => self.p.icon(g::BELL, r, 20.0, self.c.dim),
        }
    }
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

pub fn draw_sprite(p: &Painter, st: &State, d: &Drawn, r: Rect) {
    let c = &st.pal;
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Glyph(g, size, col) => p.icon(*g, r, *size, *col),
        Drawn::Gear => {
            let q = r.center(r.w * 0.9, r.h * 0.9);
            p.fill_gradient(q, q.h * 0.28, &[(0.0, c.accent.mix(Color::WHITE, 0.18)), (1.0, c.accent.mix(Color::BLACK, 0.22))], false);
            p.icon(g::SETTINGS, q, q.h * 0.62, Color::WHITE);
        }
        Drawn::Flow(paints, sign) => crate::sign::draw(p, paints, &crate::sign::still(*sign, paints.look(), false), r, true),
        Drawn::Logo => crate::logo::draw(st, p, r),
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {u}", if smooth_core::i18n::comma() { s.replace('.', ",") } else { s })
}

/// How much smaller to draw an app icon that reaches the edges of its picture (Opera's, for one), so that it looks
/// as big as those drawn with the usual margin.
pub fn optical(b: &smooth_compose::painter::Bitmap) -> f32 {
    const USUAL: f32 = 0.9;
    let e = b.extent();
    if e > USUAL {
        USUAL / e
    } else {
        1.0
    }
}
