//! On-view dimensions of a stair or a railing: each value's label sits 24 px above its grip. A click
//! opens the shared typed field in its place; Enter applies the typed millimetres through the value's
//! own write, as one undo step, and Escape leaves the dimension as it was.

use crate::dimension_edit::{Typing, typed_value, typing_field};
use crate::object_handles::ValueHandle;
use crate::*;
use curva_architecture::railings::RAILING_TYPE;
use curva_architecture::roofs::ROOF_TYPE;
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
    /// Whether a typed zero is a value here.
    pub(crate) zero: bool,
}

/// The value typed in: zero only where zero means something.
fn typed_entry(dim: &TypedDim) -> Option<f64> {
    let value = dim
        .text
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())?;
    if dim.zero {
        (value >= 0.0).then_some(value)
    } else {
        typed_value(&dim.text)
    }
}

/// Whether an object's values show on view: stairs, railings and roofs.
pub(crate) fn shows_dimensions(object: &OpoObject) -> bool {
    curva_architecture::stairs::is_stair(&object.opo_type)
        || object.opo_type.starts_with(RAILING_TYPE)
        || object.opo_type == ROOF_TYPE
}

impl Curva {
    /// Draws one value's label beside its grip, or the typed field in its place, and applies what is
    /// typed.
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
                zero: value.zero_allowed,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A railing shows its dimensions on view and a wall does not.
    #[test]
    fn a_railing_shows_dimensions_and_a_wall_does_not() {
        assert!(shows_dimensions(&OpoObject::new(RAILING_TYPE)));
        assert!(!shows_dimensions(&OpoObject::new("IfcWall")));
    }
}
