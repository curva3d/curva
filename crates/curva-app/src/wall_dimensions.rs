//! The dimensions of a selected wall, drawn in the view: its length, its height and its thickness.
//! They are read from the wall and are temporary: they are drawn over the view and never printed
//! or saved. The length is the plan distance between the wall's two ends; the height is the
//! wall's own height; the thickness is the total of its layers, which a style may set.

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
    /// Draws the length, height and thickness of the one selected wall over the view. Nothing is
    /// drawn for no selection, several objects or an object that is not a wall.
    pub(crate) fn paint_wall_dimensions(
        &self,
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
        let ends = crate::wall_edit::corners(&self.doc, *only);
        let [a, b] = ends.as_slice() else {
            return;
        };
        let length = plan_length(*a, *b);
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
        let (Some(start), Some(end)) = (screen(*a), screen(*b)) else {
            return;
        };
        let painter = ui.painter_at(rect);
        let colour = ui.visuals().text_color();
        let font = egui::FontId::proportional(13.0);
        let line = egui::Stroke::new(1.0, colour);
        painter.line_segment([start, end], line);
        let middle = egui::pos2((start.x + end.x) / 2.0, (start.y + end.y) / 2.0);
        painter.text(
            middle + egui::vec2(0.0, -6.0),
            egui::Align2::CENTER_BOTTOM,
            format!("Length {:.0} mm", length),
            font.clone(),
            colour,
        );
        if let Some(height) = height {
            painter.text(
                start + egui::vec2(0.0, -6.0),
                egui::Align2::LEFT_BOTTOM,
                format!("Height {:.0} mm", height),
                font.clone(),
                colour,
            );
        }
        if let Some(thickness) = thickness {
            painter.text(
                end + egui::vec2(0.0, 8.0),
                egui::Align2::LEFT_TOP,
                format!("Thickness {:.0} mm", thickness),
                font,
                colour,
            );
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
