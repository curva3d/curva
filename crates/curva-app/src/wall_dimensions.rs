//! The dimensions of a selected wall, drawn in the view: its length, its height and its thickness.
//! They are read from the wall and are temporary: they are drawn over the view and never printed
//! or saved. The length is the plan distance between the wall's two ends; the height is the
//! wall's own height; the thickness is the total of its layers, which a style may set.
//!
//! A click on the length or the height opens a field to type a new value in (Revit-style). For a
//! length, the end nearer the click moves and the other stays put; walls joined at the moving end
//! stay joined. Enter applies it as one undo step; Escape cancels. The thickness is not typed: a
//! wall that follows a style takes it from the style.

use crate::*;
use curva_architecture::walls::WALL_TYPE;
use curva_kernel::Point;

/// The plan length between a wall's two ends, in the model's unit (millimetres).
pub(crate) fn plan_length(a: Point, b: Point) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The total thickness of a wall's layers in millimetres, from the layers OPO keeps in metres.
pub(crate) fn thickness_mm(layers: &[serde_json::Value]) -> f64 {
    layers
        .iter()
        .filter_map(|layer| layer.get("thickness").and_then(serde_json::Value::as_f64))
        .sum::<f64>()
        * 1000.0
}

/// The dimension being typed in: which one, of which wall, and the text so far.
pub(crate) struct DimEdit {
    pub(crate) pane: usize,
    pub(crate) wall: u64,
    pub(crate) kind: DimKind,
    pub(crate) text: String,
    /// For a length: the end that moves (nearer the click) and the end that stays put.
    pub(crate) moving: Point,
    pub(crate) fixed: Point,
}

/// Which dimension a label shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DimKind {
    Length,
    Height,
}

/// Where a dimension's label is on screen, and what a click on it starts.
struct Label {
    kind: DimKind,
    text: String,
    hint: String,
    at: egui::Pos2,
    anchor: egui::Align2,
}

impl Curva {
    /// Draws the length, height and thickness of the one selected wall over the view, and takes
    /// the typed value when one is being typed in. Nothing is drawn for no selection, several
    /// objects or an object that is not a wall.
    pub(crate) fn paint_wall_dimensions(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
            self.frames.dimension_edit = None;
            return;
        };
        let Some(wall) = self.doc.opo_object(*only) else {
            return;
        };
        if wall.opo_type != WALL_TYPE {
            return;
        }
        let wall_id = *only;
        let ends = crate::wall_edit::corners(&self.doc, wall_id);
        let [a, b] = ends.as_slice() else {
            return;
        };
        let (a, b) = (*a, *b);
        let length = plan_length(a, b);
        let height = wall
            .values
            .get("unconnected_height")
            .and_then(serde_json::Value::as_f64)
            .map(|metres| metres * 1000.0);
        let thickness = wall
            .values
            .get("layers")
            .and_then(serde_json::Value::as_array)
            .map(|layers| thickness_mm(layers));

        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let (Some(start), Some(end)) = (screen(a), screen(b)) else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let font = grips::dimension_font();
        let panel = crate::ui_kit::colours::panel();
        // A wall too small on screen shows neither its dimensions nor its handles.
        if !dimension_layout::shows_handles(dimension_layout::screen_extent(&[start, end])) {
            return;
        }
        let top = height.and_then(|h| screen([a[0], a[1], a[2] + h]));

        let labels = dimension_labels(&painter, start, end, top, length, height, colour);
        if let Some(thickness) = thickness {
            self.paint_thickness(ui, &painter, wall_id, end, thickness);
        }

        for label in labels {
            self.wall_label(
                ui,
                pane,
                rect,
                wall_id,
                (a, b, start, end),
                length,
                height,
                &font,
                colour,
                label,
            );
        }
    }

    /// One typed dimension: a click on its label opens the field, and Enter or Escape closes it.
    #[allow(clippy::too_many_arguments)]
    fn wall_label(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        wall: u64,
        ends: (Point, Point, egui::Pos2, egui::Pos2),
        length: f64,
        height: Option<f64>,
        font: &egui::FontId,
        colour: egui::Color32,
        label: Label,
    ) {
        let (a, b, start, end) = ends;
        let editing = self
            .frames
            .dimension_edit
            .as_ref()
            .filter(|e| e.pane == pane && e.wall == wall && e.kind == label.kind)
            .is_some();
        if editing {
            self.typed_dimension(ui, label.at, label.anchor);
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        let galley = grips::number_label(
            &painter,
            label.at,
            label.anchor,
            &label.text,
            font,
            colour,
            crate::ui_kit::colours::panel(),
        );
        let id = ui
            .scope_id()
            .with(("wall dimension", wall, label.kind == DimKind::Length));
        let response = ui
            .interact(galley, id, egui::Sense::click())
            .on_hover_text(&label.hint);
        if response.clicked() {
            let pointer = response.interact_pointer_pos().unwrap_or(label.at);
            // The end nearer the click moves; the other stays put.
            let near_start = pointer.distance(start) <= pointer.distance(end);
            let (moving, fixed) = if label.kind == DimKind::Length {
                if near_start { (a, b) } else { (b, a) }
            } else {
                (a, b)
            };
            let text = match label.kind {
                DimKind::Length => format!("{length:.0}"),
                DimKind::Height => format!("{:.0}", height.unwrap_or(0.0)),
            };
            self.frames.dimension_edit = Some(DimEdit {
                pane,
                wall,
                kind: label.kind,
                text,
                moving,
                fixed,
            });
        }
    }

    /// The field a dimension is typed in, at the label's place. Enter applies the value as one
    /// undo step; Escape leaves the dimension as it was.
    fn typed_dimension(&mut self, ui: &egui::Ui, at: egui::Pos2, anchor: egui::Align2) {
        let field = egui::Rect::from_min_size(
            if anchor == egui::Align2::CENTER_BOTTOM {
                at - egui::vec2(50.0, 16.0)
            } else {
                at - egui::vec2(0.0, 16.0)
            },
            egui::vec2(100.0, 18.0),
        );
        let Some(edit) = self.frames.dimension_edit.as_mut() else {
            return;
        };
        let response = egui::Area::new(ui.make_persistent_id(("wall dimension edit", edit.wall)))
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
            self.frames.dimension_edit = None;
        } else if enter && let Some(edit) = self.frames.dimension_edit.take() {
            self.apply_dimension(edit);
        }
    }

    /// Applies a typed dimension to the wall: a length moves the end that was nearer the click,
    /// and a height sets the wall's own height. Each is one undo step.
    fn apply_dimension(&mut self, edit: DimEdit) {
        let Ok(value) = edit.text.trim().parse::<f64>() else {
            return;
        };
        if !value.is_finite() || value <= 0.0 {
            return;
        }
        match edit.kind {
            DimKind::Length => {
                let (dx, dy) = (
                    edit.moving[0] - edit.fixed[0],
                    edit.moving[1] - edit.fixed[1],
                );
                let len = dx.hypot(dy);
                if len <= f64::EPSILON {
                    return;
                }
                let to = [
                    edit.fixed[0] + dx / len * value,
                    edit.fixed[1] + dy / len * value,
                    edit.moving[2],
                ];
                let mut drag = crate::wall_edit::CornerDrag::start(edit.moving);
                drag.drag_to(to);
                drag.commit(&mut self.doc);
            }
            DimKind::Height => {
                let metres = value / 1000.0;
                self.doc.edit_opo(edit.wall, |wall| {
                    wall.values
                        .insert("unconnected_height".to_owned(), serde_json::json!(metres));
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_length_is_the_plan_distance_between_the_ends() {
        assert_eq!(plan_length([0.0, 0.0, 0.0], [3000.0, 4000.0, 0.0]), 5000.0);
        assert_eq!(plan_length([1.0, 2.0, 9.0], [1.0, 2.0, 0.0]), 0.0);
    }

    #[test]
    fn the_thickness_is_the_sum_of_the_layers_in_millimetres() {
        let layers = [
            json!({"material": "brick", "thickness": 0.1}),
            json!({"material": "insulation", "thickness": 0.05}),
            json!({"material": "plaster"}),
        ];
        assert!((thickness_mm(&layers) - 150.0).abs() < 1e-9);
        assert_eq!(thickness_mm(&[]), 0.0);
    }
}

/// The length and height labels of a wall: their marks are drawn here, and the labels returned.
fn dimension_labels(
    painter: &egui::Painter,
    start: egui::Pos2,
    end: egui::Pos2,
    top: Option<egui::Pos2>,
    length: f64,
    height: Option<f64>,
    colour: egui::Color32,
) -> Vec<Label> {
    // Each dimension is drawn outside the wall: the length below its base, the height beside
    // its end. Only the number shows; its name and unit are in the hover hint.
    let mut labels = Vec::new();
    if let Some(place) = dimension_layout::place_dimension(start, end, egui::vec2(0.0, 1.0)) {
        grips::dimension_marks(painter, &place, colour);
        labels.push(Label {
            kind: DimKind::Length,
            text: format!("{length:.0}"),
            hint: format!("Length {length:.0} mm"),
            at: place.label,
            anchor: egui::Align2::CENTER_CENTER,
        });
    }
    if let (Some(height), Some(top)) = (height, top)
        && let Some(place) = dimension_layout::place_dimension(start, top, egui::vec2(-1.0, 0.0))
    {
        grips::dimension_marks(painter, &place, colour);
        labels.push(Label {
            kind: DimKind::Height,
            text: format!("{height:.0}"),
            hint: format!("Height {height:.0} mm"),
            at: place.label,
            anchor: egui::Align2::CENTER_CENTER,
        });
    }
    labels
}

impl Curva {
    /// The thickness, a click on it brings Properties forward, where the style is chosen.
    fn paint_thickness(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        wall_id: u64,
        end: egui::Pos2,
        thickness: f64,
    ) {
        let font = grips::dimension_font();
        let colour = grips::dimension_colour(ui);
        let panel = crate::ui_kit::colours::panel();
        let galley = grips::number_label(
            painter,
            end + egui::vec2(0.0, 8.0),
            egui::Align2::LEFT_TOP,
            &format!("{thickness:.0}"),
            &font,
            colour,
            panel,
        );
        let id = ui.scope_id().with(("wall thickness", wall_id));
        let response = ui
            .interact(galley, id, egui::Sense::click())
            .on_hover_text(format!(
                "Thickness {thickness:.0} mm. Click to choose its style in Properties"
            ));
        if response.clicked() {
            self.show_piece(crate::layout::Piece::Properties);
        }
    }
}
