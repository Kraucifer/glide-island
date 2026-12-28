//! A notification in a small window of its own, in the corner of the screen by the bar.
use crate::state::*;
use crate::ui::{g, Ui};
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const W: f32 = 380.0;
const FACE: f32 = 38.0;
/// Three lines at most.
const BODY: f32 = 54.0;

fn pad() -> f32 {
    super::air(14.0)
}
/// How wide the words can be.
fn words() -> f32 {
    W - 2.0 * pad() - FACE - 12.0 - 34.0
}
pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let body = st.toast.as_ref().map_or("", |t| t.note.body.trim());
    let h = if body.is_empty() { 18.0 } else { sh.measure(body, 12.5, 400, Some(words())).1.ceil().min(BODY) };
    (W, 2.0 * pad() + (20.0 + h).max(FACE))
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(Toast { note: n, .. }) = &st.toast else { return };
    let a = ui.p.area();
    if let Some((label, act)) = super::bar::toast(st) {
        ui.spot(a, &label, super::radius(&What::Note, a.h), act);
    }
    let mut a: Rect = a.inset(pad(), pad());
    let face = a.cut_left(FACE);
    ui.told_by(n, rect(face.x, face.y, FACE, FACE.min(face.h)), FACE);
    a.cut_left(12.0);
    let close = a.cut_right(28.0);
    ui.icon_button(rect(close.x, close.y - 4.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    a.cut_right(6.0);
    let body = n.body.trim();
    let (title, body) = if n.title.is_empty() { (n.app.as_str(), body) } else { (n.title.as_str(), if body.is_empty() { n.app.as_str() } else { body }) };
    ui.text(title, a.cut_top(20.0), 13.5, 600, c.text);
    ui.para(body, a, 12.5, c.dim);
}
