//! The typed dimensions shared by the objects that show one on screen: a click on a dimension's
//! number opens a field in its place; Enter applies the typed value and Escape leaves the dimension
//! as it was. Each object says what its dimensions are and how a typed value changes it; this
//! module only does the field, its keys and the reading of the number.

use crate::*;
use curva_kernel::Point;

/// The dimension being typed in: which pane and object, which dimension, and the text so far.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DimEdit {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) kind: DimKind,
    pub(crate) text: String,
    /// For a length: the end that moves (nearer the click) and the end that stays put.
    pub(crate) moving: Point,
    pub(crate) fixed: Point,
}

/// Which dimension a label shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DimKind {
    Length,
    Height,
}

/// What the field did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Typing {
    /// Still being typed in.
    Pending,
    /// Escape: the dimension stays as it was.
    Cancel,
    /// Enter: the typed value is to be applied.
    Apply,
}

/// The number typed in, if it is a finite positive length; otherwise `None`, and nothing changes.
pub(crate) fn typed_value(text: &str) -> Option<f64> {
    let value = text.trim().parse::<f64>().ok()?;
    (value.is_finite() && value > 0.0).then_some(value)
}

/// The field a dimension is typed in, at the label's place. Its own id is kept per object, so two
/// open fields never share one.
pub(crate) fn typing_field(
    ui: &egui::Ui,
    edit: &mut DimEdit,
    at: egui::Pos2,
    anchor: egui::Align2,
) -> Typing {
    let field = egui::Rect::from_min_size(
        if anchor == egui::Align2::CENTER_BOTTOM {
            at - egui::vec2(50.0, 16.0)
        } else {
            at - egui::vec2(0.0, 16.0)
        },
        egui::vec2(100.0, 18.0),
    );
    let response = egui::Area::new(ui.make_persistent_id(("dimension edit", edit.object)))
        .order(egui::Order::Foreground)
        .fixed_pos(field.min)
        .show(ui.ctx(), |ui| {
            ui.add(egui::TextEdit::singleline(&mut edit.text).desired_width(field.width()))
        })
        .inner;
    response.request_focus();
    let (enter, escape) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if escape {
        Typing::Cancel
    } else if enter {
        Typing::Apply
    } else {
        Typing::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_value_is_a_finite_positive_number() {
        assert_eq!(typed_value(" 2400 "), Some(2400.0));
        assert_eq!(typed_value("0"), None);
        assert_eq!(typed_value("-3"), None);
        assert_eq!(typed_value("abc"), None);
        assert_eq!(typed_value("inf"), None);
    }
}
