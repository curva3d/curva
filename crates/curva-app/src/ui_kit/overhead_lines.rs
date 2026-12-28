//! The dashed lines of what lies above a plan's cut, drawn over a plan on screen.

use crate::egui;
use curva_kernel::Point;

/// Draws each line dashed, over the plan at `rect`, in the view's colour at a strength of 170 of 255.
/// `project` puts a model point on the screen, as the view's camera does.
pub(crate) fn dashed(
    ui: &egui::Ui,
    rect: egui::Rect,
    lines: &[Vec<Point>],
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    colour: [f32; 3],
) {
    let [red, green, blue] = colour;
    let colour = egui::Color32::from_rgba_unmultiplied(
        (red * 255.0) as u8,
        (green * 255.0) as u8,
        (blue * 255.0) as u8,
        170,
    );
    let stroke = egui::Stroke::new(1.0, colour);
    let painter = ui.painter_at(rect);
    for line in lines {
        let path: Vec<egui::Pos2> = line
            .iter()
            .filter_map(|at| project(*at))
            .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
            .collect();
        if path.len() >= 2 {
            painter.extend(egui::Shape::dashed_line(&path, stroke, 9.0, 6.0));
        }
    }
}
