//! The drag of a grip that sets a value on the selected object: a square on the drawing, dragged
//! along the pointer's movement, typed over with digits while it is held, and ended by a release,
//! which commits, or by Escape, which does not. The sill and head grips, the wall arrows and the
//! opening slide all drag this way, so each one drags and types alike.

use eframe::egui;
use std::hash::Hash;

/// The side of a grip's square, in pixels.
pub(crate) use crate::ui_kit::GRIP_SIDE as GRIP;

/// A grip being dragged: which object and grip, the value it began at and the value now, the
/// pointer's movement so far and what is typed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drag<K> {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) key: K,
    pub(crate) start: f64,
    pub(crate) now: f64,
    pub(crate) offset: egui::Vec2,
    pub(crate) typed: String,
}

impl<K: Copy + PartialEq> Drag<K> {
    /// A drag that begins at `start`, with nothing moved and nothing typed.
    pub(crate) fn begin(pane: usize, object: u64, key: K, start: f64) -> Self {
        Self {
            pane,
            object,
            key,
            start,
            now: start,
            offset: egui::Vec2::ZERO,
            typed: String::new(),
        }
    }

    /// Whether this drag is of the given grip of the given object, in the given pane.
    pub(crate) fn is(&self, pane: usize, object: u64, key: K) -> bool {
        self.pane == pane && self.object == object && self.key == key
    }
}

/// One grip as it is drawn: its name for the interaction, which object and grip it is, where its
/// square is, how far 1000 mm moves it on screen, and its colour.
#[derive(Debug)]
pub(crate) struct GripSpot<K> {
    pub(crate) name: &'static str,
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) key: K,
    pub(crate) drawn: egui::Pos2,
    pub(crate) per_metre: egui::Vec2,
    pub(crate) colour: egui::Color32,
    /// Whether a minus sign may be typed, for a value that can go below zero.
    pub(crate) signed: bool,
    /// Whether it is drawn as a handle, as the opening slide draws its grips.
    pub(crate) handle: bool,
    /// Whether its value is written beside it while it is dragged.
    pub(crate) label: bool,
    /// The unit the value is shown and typed in. Millimetres for most grips; a section line's
    /// depth uses the model's unit.
    pub(crate) unit: curva_document::Unit,
}

/// The movement in millimetres a drag makes: the pointer's movement along `per_metre`, the screen
/// movement of 1000 mm. None when there is no length on screen.
pub(crate) fn dragged_mm(offset: egui::Vec2, per_metre: egui::Vec2) -> Option<f64> {
    let along = per_metre.length_sq();
    (along > f32::EPSILON).then(|| 1000.0 * f64::from(offset.dot(per_metre)) / f64::from(along))
}

/// A typed value in millimetres; None when it is not a finite number.
pub(crate) fn typed_mm(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|mm| mm.is_finite())
}

/// The digits and points typed while a grip is held, added to `current`; a minus sign too when
/// `signed`. Backspace takes one away.
pub(crate) fn typed_so_far(ui: &egui::Ui, current: &str, signed: bool) -> String {
    ui.input(|i| {
        let mut text = current.to_owned();
        for event in &i.events {
            match event {
                egui::Event::Text(s) => {
                    text.extend(
                        s.chars()
                            .filter(|c| c.is_ascii_digit() || *c == '.' || (signed && *c == '-')),
                    );
                }
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } => {
                    text.pop();
                }
                _ => {}
            }
        }
        text
    })
}

/// The value's label, drawn beside a grip while it is dragged: its value in `unit`.
pub(crate) fn value_label(
    painter: &egui::Painter,
    at: egui::Pos2,
    now: f64,
    colour: egui::Color32,
    unit: curva_document::Unit,
) {
    // Millimetres show whole; other units show three places.
    let decimals = if unit == curva_document::Unit::Millimetres {
        0
    } else {
        3
    };
    painter.text(
        at + egui::vec2(10.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        format!(
            "{:.*} {}",
            decimals,
            now / unit.millimetres(),
            unit.symbol()
        ),
        crate::ui_kit::dimension_font(),
        colour,
    );
}

/// The grip's own response to the pointer, which also marks the grip as under the pointer.
fn grip_response(ui: &egui::Ui, square: egui::Rect, key: egui::Id) -> egui::Response {
    let response = ui.interact(square.expand(4.0), key, egui::Sense::drag());
    if response.hovered() || response.dragged() {
        mark_hot(ui.ctx());
    }
    response
}

/// The id under which the last frame that a grip was under the pointer is kept.
fn hot_id() -> egui::Id {
    egui::Id::NULL.with("grip under the pointer")
}

/// Records that a grip is under the pointer in this frame, so the view leaves its press alone.
fn mark_hot(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.insert_temp(hot_id(), pass));
}

/// Whether a grip was under the pointer in this frame or the one before, so a press on it is the
/// grip's and not the view's: it must not clear the selection.
pub(crate) fn is_hot(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<u64>(hot_id()))
        .is_some_and(|last| last + 1 >= pass)
}

/// Draws one grip and runs its drag. `slot` holds the drag in progress for the whole view, and
/// `value` is the object's value for this grip when no drag runs. `clamp` keeps a dragged value
/// within its limits, and `snap`, when given, takes the value from a snap point under the pointer,
/// as long as nothing is typed. Returns the value a drag set when it ended with a change: the
/// caller commits it as one undo step.
pub(crate) fn run_grip<K: Copy + PartialEq + Hash + std::fmt::Debug>(
    ui: &egui::Ui,
    painter: &egui::Painter,
    slot: &mut Option<Drag<K>>,
    spot: &GripSpot<K>,
    value: f64,
    clamp: &dyn Fn(f64) -> f64,
    snap: Option<&dyn Fn(egui::Pos2) -> Option<f64>>,
) -> Option<f64> {
    crate::grip_places::note(ui, spot.pane, spot.drawn);
    let square = egui::Rect::from_center_size(spot.drawn, egui::Vec2::splat(GRIP));
    let key = ui.scope_id().with((spot.name, spot.object, spot.key));
    let response = grip_response(ui, square, key);
    if spot.handle {
        let lit = response.hovered() || response.dragged();
        let colour = if lit {
            crate::theme::HANDLE
        } else {
            crate::theme::GRIP_COLOUR
        };
        crate::grips::handle_square_in(painter, spot.drawn, GRIP, colour);
    }
    let (pane, object, grip) = (spot.pane, spot.object, spot.key);
    if ui.input(|i| i.key_pressed(egui::Key::Escape))
        && slot.as_ref().is_some_and(|d| d.is(pane, object, grip))
    {
        *slot = None;
        return None;
    }
    if response.drag_started() {
        *slot = Some(Drag::begin(pane, object, grip, value));
    }
    if response.dragged()
        && let Some(mut current) = slot.clone()
        && current.is(pane, object, grip)
    {
        current.offset += response.drag_delta();
        if current.typed.is_empty()
            && let Some(mm) = dragged_mm(current.offset, spot.per_metre)
        {
            current.now = clamp(current.start + mm);
        }
        if current.typed.is_empty()
            && let Some(snap) = snap
            && !ui.input(|i| i.modifiers.alt)
            && let Some(cursor) = ui.input(|i| i.pointer.interact_pos())
            && let Some(mm) = snap(cursor)
        {
            current.now = mm;
        }
        let typed = typed_so_far(ui, &current.typed, spot.signed);
        if typed != current.typed {
            current.typed = typed;
            // A typed value is in the grip's unit, as the label shows it.
            if let Some(typed) = typed_mm(&current.typed) {
                current.now = clamp(typed * spot.unit.millimetres());
            }
        }
        *slot = Some(current);
    }
    let mut committed = None;
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter))
        && slot
            .as_ref()
            .is_some_and(|d| d.is(pane, object, grip) && !d.typed.is_empty());
    if (response.drag_stopped() || enter)
        && slot.as_ref().is_some_and(|d| d.is(pane, object, grip))
        && let Some(done) = slot.take()
        && (done.now - done.start).abs() > f64::EPSILON
    {
        committed = Some(done.now);
    }
    if spot.label
        && let Some(drag) = slot.as_ref().filter(|d| d.is(pane, object, grip))
    {
        value_label(painter, spot.drawn, drag.now, spot.colour, spot.unit);
    }
    committed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kinds of grip a view draws: a test key for each, as the real grips have their own.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    enum Kind {
        Height,
        Thickness,
        Rotate,
    }

    /// Runs one frame with the pointer at `at`, drawing a grip of `kind` there, and returns
    /// whether the grip marked itself as under the pointer.
    fn hovered_grip_marks_itself(kind: Kind, at: egui::Pos2, pointer: egui::Pos2) -> bool {
        let ctx = egui::Context::default();
        let mut slot: Option<Drag<Kind>> = None;
        let mut frame = |ctx: &egui::Context, pointer: Option<egui::Pos2>| {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                ..Default::default()
            };
            if let Some(p) = pointer {
                input.events.push(egui::Event::PointerMoved(p));
            }
            let mut out = ctx.run_ui(input, |ui| {
                let spot = GripSpot {
                    name: "test grip",
                    pane: 0,
                    object: 1,
                    key: kind,
                    drawn: at,
                    per_metre: egui::Vec2::splat(1000.0),
                    colour: egui::Color32::WHITE,
                    signed: false,
                    handle: false,
                    label: false,
                    unit: curva_document::Unit::default(),
                };
                let painter = ui.painter().clone();
                run_grip(ui, &painter, &mut slot, &spot, 0.0, &|v| v, None);
            });
            out.textures_delta.clear();
        };
        frame(&ctx, Some(pointer));
        frame(&ctx, Some(pointer));
        is_hot(&ctx)
    }

    /// Every grip is drawn through `run_grip`, so a grip under the pointer marks itself hot and
    /// a press on it is kept from clearing the selection. A new grip that does not go through
    /// `run_grip` would have to add its own test here.
    #[test]
    fn every_kind_of_grip_marks_itself_under_the_pointer() {
        for kind in [Kind::Height, Kind::Thickness, Kind::Rotate] {
            assert!(
                hovered_grip_marks_itself(kind, egui::pos2(400.0, 300.0), egui::pos2(400.0, 300.0)),
                "{kind:?} grip did not mark itself under the pointer"
            );
        }
    }

    /// Away from every grip nothing is marked, so the view keeps its own clicks.
    #[test]
    fn a_pointer_away_from_the_grips_marks_none() {
        assert!(!hovered_grip_marks_itself(
            Kind::Height,
            egui::pos2(400.0, 300.0),
            egui::pos2(20.0, 20.0)
        ));
    }
}
