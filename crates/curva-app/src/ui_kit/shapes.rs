//! The marks the kit's controls are made of, each drawn one way everywhere: chevrons, crosses,
//! the mark of a chosen thing, glows, the fades at a strip's edges, washes behind chosen rows.

use super::{
    CHIP_RADIUS, CONTROL_RADIUS, MARK, PICTURE_HEIGHT, PICTURE_NARROWEST, PICTURE_WIDEST, colours,
};
use eframe::egui;

/// A V pointing along `towards` (a unit direction on screen), centred on `centre`, as the hide
/// control, the focus tab and the view picker draw it.
pub(crate) fn chevron(
    painter: &egui::Painter,
    centre: egui::Pos2,
    towards: egui::Vec2,
    stroke: egui::Stroke,
) {
    let side = egui::vec2(-towards.y, towards.x);
    let tip = centre + towards * 2.5;
    let back = centre - towards * 2.5;
    painter.line_segment([back + side * 4.5, tip], stroke);
    painter.line_segment([tip, back - side * 4.5], stroke);
}

/// Laid over paper it gives Rhino 8's grey around a layout's page (157, 163, 170, measured), and
/// leaves dark lines dark.
const DESK_WASH: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(18, 33, 52, 102);
/// A page's edge.
const PAGE_EDGE: egui::Color32 = egui::Color32::from_rgb(20, 20, 22);

/// A page lying on the desk in the view `area`, all of it drawn as paper already: a grey wash over
/// `around`, the parts of the view the page leaves, through which everything beside the page goes on
/// showing, and the page's edge.
pub(crate) fn page_on_desk(
    ui: &egui::Ui,
    area: egui::Rect,
    page: egui::Rect,
    around: &[egui::Rect],
) {
    let painter = ui.painter_at(area);
    for part in around {
        painter.rect_filled(*part, 0.0, DESK_WASH);
    }
    let edge = egui::Stroke::new(1.0, PAGE_EDGE);
    painter.rect_stroke(page, 0.0, edge, egui::StrokeKind::Outside);
}

/// The way down, for a chevron that opens a list.
pub(crate) const DOWN: egui::Vec2 = egui::Vec2::DOWN;
/// The way up.
pub(crate) const UP: egui::Vec2 = egui::Vec2::UP;
/// Towards the left, for a chevron that goes back.
pub(crate) const LEFT: egui::Vec2 = egui::Vec2::LEFT;
/// Towards the right, for a chevron that goes on.
pub(crate) const RIGHT: egui::Vec2 = egui::Vec2::RIGHT;

/// An X centred on `centre`, as the close control draws it.
pub(crate) fn cross(painter: &egui::Painter, centre: egui::Pos2, stroke: egui::Stroke) {
    let arm = 3.5;
    for (a, b) in [((-arm, -arm), (arm, arm)), ((arm, -arm), (-arm, arm))] {
        painter.line_segment(
            [centre + egui::vec2(a.0, a.1), centre + egui::vec2(b.0, b.1)],
            stroke,
        );
    }
}

/// How a chosen thing is marked everywhere: a neutral wash behind words in the text colour, with no
/// edge (owner, 22 December 2026: orange is for the model's selection and the tool in use only).
pub(crate) fn chosen_shape(rect: egui::Rect) -> egui::Shape {
    egui::Shape::rect_filled(rect, CONTROL_RADIUS, colours::chosen_fill())
}

/// How something switched on is marked everywhere, as Ortho: filled in the text colour, its words
/// in [`colours::on_text`], so on and off never rest on colour alone.
pub(crate) fn on_shape(rect: egui::Rect) -> egui::Shape {
    egui::Shape::rect_filled(rect, CHIP_RADIUS, colours::on())
}

/// Marks `rect` as chosen; see [`chosen_shape`].
pub(crate) fn chosen_mark(painter: &egui::Painter, rect: egui::Rect) {
    painter.add(chosen_shape(rect));
}

/// Marks `rect` as chosen with corners of `radius`, for a part inside a rounded control.
pub(crate) fn chosen_mark_inside(painter: &egui::Painter, rect: egui::Rect, radius: u8) {
    painter.rect_filled(rect, radius, colours::chosen_fill());
}

/// `colour` with nothing showing through it.
pub(crate) fn solid(colour: egui::Color32) -> egui::Color32 {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    egui::Color32::from_rgb(r, g, b)
}

/// The wash behind a chosen row of a list or table.
pub(crate) fn chosen_wash(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, CONTROL_RADIUS, colours::chosen_fill());
}

/// A control's ground under the pointer.
pub(crate) fn hover_wash(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, CONTROL_RADIUS, colours::hover());
}

/// [`hover_wash`] over something round at its ends.
pub(crate) fn hover_wash_round(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, super::CHIP_RADIUS, colours::hover());
}

/// A glow round `rect` at `strength` (0 to 1), as after copying the file's path.
pub(crate) fn glow_outline(painter: &egui::Painter, rect: egui::Rect, strength: f32) {
    painter.rect_filled(rect, CONTROL_RADIUS, colours::glow_at(0.22 * strength));
    painter.rect_stroke(
        rect,
        CONTROL_RADIUS,
        egui::Stroke::new(MARK, colours::glow_at(strength)),
        egui::StrokeKind::Outside,
    );
}

/// A small filled triangle pointing along `towards`, as a tree's open and shut arrows.
pub(crate) fn arrow_head(
    painter: &egui::Painter,
    centre: egui::Pos2,
    towards: egui::Vec2,
    colour: egui::Color32,
) {
    let side = egui::vec2(-towards.y, towards.x);
    let tip = centre + towards * 3.5;
    let back = centre - towards * 2.5;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, back + side * 3.5, back - side * 3.5],
        colour,
        egui::Stroke::NONE,
    ));
}

/// The dots of a drag grip, in a column of `rows` pairs centred on `centre`.
pub(crate) fn grip_dots(painter: &egui::Painter, centre: egui::Pos2, rows: usize) {
    let colour = colours::quiet();
    for row in 0..rows {
        let y = centre.y + (row as f32 - (rows as f32 - 1.0) / 2.0) * 4.0;
        for x in [centre.x - 2.0, centre.x + 2.0] {
            painter.circle_filled(egui::pos2(x, y), 1.0, colour);
        }
    }
}

/// A painter for drawing inside `rect` only, such as a pane's dimensions and handles.
pub(crate) fn clipped_painter(ui: &egui::Ui, rect: egui::Rect) -> egui::Painter {
    ui.painter_at(rect)
}

/// The outline stroke of a small drawn control, such as the plus of a dimension's button.
pub(crate) fn line_stroke(colour: egui::Color32) -> egui::Stroke {
    egui::Stroke::new(1.0, colour)
}

/// A sheet's picture in a row of the Layouts panel: the picture once it is ready, or the sheet's outline at its
/// proportions until then. `ratio` is the sheet's width over its height.
pub(crate) fn sheet_picture(ui: &mut egui::Ui, ratio: f32, picture: Option<egui::TextureId>) {
    let width = (PICTURE_HEIGHT * ratio).clamp(PICTURE_NARROWEST, PICTURE_WIDEST);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, PICTURE_HEIGHT), egui::Sense::hover());
    match picture {
        Some(id) => {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, uv, egui::Color32::WHITE);
        }
        None => {
            let stroke = ui.visuals().widgets.noninteractive.fg_stroke;
            ui.painter()
                .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
        }
    }
}
