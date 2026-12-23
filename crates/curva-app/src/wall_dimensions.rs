//! The thickness of a selected wall, drawn in the view. Its length and height are the shared sizes
//! of [`crate::size_dimensions`], which a click types in. The thickness is the total of the wall's
//! layers, which a style may set, so it is not typed: a click on it brings Properties forward,
//! where the style is chosen. It is read from the wall and is temporary: drawn over the view and
//! never printed or saved.

use crate::grips;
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

impl Curva {
    /// Draws the thickness of the one selected wall at its end. Nothing for no selection, several
    /// objects, an object that is not a wall, or a wall too small on screen to show it.
    pub(crate) fn paint_wall_dimensions(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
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
        let Some(thickness) = wall
            .values
            .get("layers")
            .and_then(serde_json::Value::as_array)
            .map(|layers| thickness_mm(layers))
        else {
            return;
        };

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
        if !crate::dimension_layout::shows_handles(crate::dimension_layout::screen_extent(&[
            start, end,
        ])) {
            return;
        }
        // The thickness is not typed: a wall that follows a style takes it from the style. A click
        // on it brings Properties forward, where the style is chosen.
        let galley = grips::number_label(
            &painter,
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
