//! On-view dimensions of a column or a beam: each value's label sits 24 px above its grip. A click
//! opens the shared typed field in its place; Enter applies the typed millimetres through the value's
//! own write, as one undo step, and Escape leaves the dimension as it was.

use crate::dimension_edit::{Typing, typed_value, typing_field};
use crate::object_handles::ValueHandle;
use crate::*;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_document::opo::OpoObject;

/// How far above its grip a dimension's label sits.
const OFFSET_PX: f32 = 24.0;

/// The dimension being typed in: its pane, object, value and the text so far.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TypedDim {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) name: &'static str,
    pub(crate) text: String,
    /// Whether it is a turn in degrees, which may be negative, rather than a length.
    pub(crate) angle: bool,
}

/// The value typed in: millimetres for a length, degrees for a turn.
fn typed_entry(dim: &TypedDim) -> Option<f64> {
    if dim.angle {
        dim.text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    } else {
        typed_value(&dim.text)
    }
}

/// Whether a member's values show on view: only columns and beams.
pub(crate) fn is_member(object: &OpoObject) -> bool {
    object.opo_type == COLUMN_TYPE || object.opo_type == BEAM_TYPE
}

impl Curva {
    /// Draws the member's own dimension for this value, unless the value or its turn is being
    /// dragged or the object is not a column or beam.
    pub(crate) fn member_dimension_at(
        &mut self,
        ui: &egui::Ui,
        key: (usize, u64, usize),
        value: &ValueHandle,
        centre: egui::Pos2,
    ) {
        let (pane, object, index) = key;
        let dragging = self
            .frames
            .object_value_drag
            .as_ref()
            .is_some_and(|d| d.is(pane, object, index))
            || self
                .frames
                .object_angle_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == object && d.index == index);
        let object = object;
        if !dragging && self.doc.opo_object(object).is_some_and(is_member) {
            self.paint_member_dimension(ui, pane, object, value, centre);
        }
    }

    /// Draws one member value's label beside its grip, or the typed field in its place, and applies
    /// what is typed.
    pub(crate) fn paint_member_dimension(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        object: u64,
        value: &ValueHandle,
        grip: egui::Pos2,
    ) {
        let Some(stored) = self.doc.opo_object(object).map(|o| (value.read)(o)) else {
            return;
        };
        let at = egui::pos2(grip.x, grip.y - OFFSET_PX);
        let rect = egui::Rect::from_min_size(at, egui::vec2(120.0, 18.0));
        let open = self
            .frames
            .typed_dim
            .as_mut()
            .filter(|d| d.pane == pane && d.object == object && d.name == value.name);
        if let Some(dim) = open {
            let key = egui::Id::new(("member-dimension", object, value.name));
            match typing_field(ui, key, &mut dim.text, rect) {
                Typing::Pending => {}
                Typing::Cancel => self.frames.typed_dim = None,
                Typing::Apply => {
                    let typed = typed_entry(dim);
                    self.frames.typed_dim = None;
                    if let Some(mm) = typed {
                        self.doc.edit_opo(object, |o| (value.write)(o, mm));
                    }
                }
            }
            return;
        }
        let text = format!(
            "{} {:.*}{}",
            value.label, value.decimals, stored, value.unit
        );
        let response = ui.interact(
            rect,
            egui::Id::new(("member-dimension-click", object, value.name)),
            egui::Sense::click(),
        );
        ui.painter().text(
            at,
            egui::Align2::LEFT_TOP,
            text,
            egui::FontId::proportional(13.0),
            grips::dimension_colour(ui),
        );
        if response.clicked() {
            self.frames.typed_dim = Some(TypedDim {
                pane,
                object,
                name: value.name,
                text: format!("{stored:.*}", value.decimals),
                angle: value.angle,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A column is a member and a wall is not: only columns and beams show dimensions on view.
    #[test]
    fn only_columns_and_beams_show_dimensions_on_view() {
        assert!(is_member(&OpoObject::new(COLUMN_TYPE)));
        assert!(is_member(&OpoObject::new(BEAM_TYPE)));
        assert!(!is_member(&OpoObject::new("IfcWall")));
    }
}
