//! The marks the kit's controls are made of, each drawn one way everywhere: chevrons, crosses,
//! the mark of a chosen thing, glows, the fades at a strip's edges, washes behind chosen rows.

use super::{
    CHIP_RADIUS, CONTROL_RADIUS, ICON_BOX, ICON_LINE, MARK, PICTURE_HEIGHT, PICTURE_NARROWEST,
    PICTURE_WIDEST, colours,
};
use eframe::egui;

/// A small V in the colour of `stroke`, pointing along `towards` (a unit direction on screen),
/// centred on `centre`: what opens a list, folds a panel or steps through pages.
pub(crate) fn chevron(
    painter: &egui::Painter,
    centre: egui::Pos2,
    towards: egui::Vec2,
    stroke: egui::Stroke,
) {
    let scale = super::WORD_ICON / ICON_BOX;
    // One that opens a list is a little smaller than one that goes somewhere.
    let arm = if towards.y > 0.0 { 5.0 } else { 6.0 } * scale;
    let side = egui::vec2(-towards.y, towards.x) * arm;
    let tip = centre + towards * arm / 2.0;
    let back = centre - towards * arm / 2.0;
    let line = egui::Stroke::new(ICON_LINE * scale, stroke.color);
    painter.add(egui::Shape::line(vec![back + side, tip, back - side], line));
}

/// [`chevron`] drawn as an icon `size` big, as the arrow of a row or a cell.
pub(crate) fn small_chevron(
    painter: &egui::Painter,
    centre: egui::Pos2,
    towards: egui::Vec2,
    size: f32,
    colour: egui::Color32,
) {
    let scale = size / ICON_BOX;
    let arm = 5.0 * scale;
    let side = egui::vec2(-towards.y, towards.x) * arm;
    let (tip, back) = (centre + towards * arm / 2.0, centre - towards * arm / 2.0);
    let line = egui::Stroke::new(ICON_LINE * scale, colour);
    painter.add(egui::Shape::line(vec![back + side, tip, back - side], line));
}

/// A number on a round label, over the model: `words` set at a point by an anchor. Returns the
/// label's place, to be clicked.
pub(crate) fn number_pill(
    painter: &egui::Painter,
    (at, anchor): (egui::Pos2, egui::Align2),
    words: &str,
    font: egui::FontId,
    colour: egui::Color32,
) -> egui::Rect {
    let galley = painter.layout_no_wrap(words.to_owned(), font, colour);
    let size = egui::vec2(
        galley.size().x + 2.0 * super::PILL_LABEL_PAD,
        super::PILL_LABEL,
    );
    let place = anchor.anchor_size(at, size);
    painter.rect(
        place,
        super::PILL_LABEL / 2.0,
        solid(colours::panel()),
        egui::Stroke::new(super::LINE, colour.gamma_multiply(super::PILL_LABEL_EDGE)),
        egui::StrokeKind::Inside,
    );
    painter.galley(place.center() - galley.size() / 2.0, galley, colour);
    place
}

/// A page's edge.
const PAGE_EDGE: egui::Color32 = egui::Color32::from_rgb(20, 20, 22);

/// A page lying on the desk in the view `area`, all of it drawn as paper already: a wash over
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
        painter.rect_filled(*part, 0.0, crate::theme::current().desk);
    }
    let edge = egui::Stroke::new(1.0, PAGE_EDGE);
    painter.rect_stroke(page, 0.0, edge, egui::StrokeKind::Outside);
}

/// The way down, for a chevron that opens a list.
pub(crate) const DOWN: egui::Vec2 = egui::Vec2::DOWN;
/// Towards the left, for a chevron that goes back.
pub(crate) const LEFT: egui::Vec2 = egui::Vec2::LEFT;
/// Towards the right, for a chevron that goes on.
pub(crate) const RIGHT: egui::Vec2 = egui::Vec2::RIGHT;

/// An X centred on `centre`, as the close control draws it.
pub(crate) fn cross(painter: &egui::Painter, centre: egui::Pos2, stroke: egui::Stroke) {
    let scale = super::WORD_ICON / ICON_BOX;
    let arm = 5.0 * scale;
    let stroke = egui::Stroke::new(ICON_LINE * scale, stroke.color);
    for (a, b) in [((-arm, -arm), (arm, arm)), ((arm, -arm), (-arm, arm))] {
        painter.line_segment(
            [centre + egui::vec2(a.0, a.1), centre + egui::vec2(b.0, b.1)],
            stroke,
        );
    }
}

/// A tick centred on `centre`, as a ticked row draws it.
pub(crate) fn tick_mark(painter: &egui::Painter, centre: egui::Pos2, stroke: egui::Stroke) {
    let points = [(-3.5, 0.2), (-1.0, 2.7), (3.5, -2.5)].map(|(x, y)| centre + egui::vec2(x, y));
    painter.add(egui::Shape::line(points.to_vec(), stroke));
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

/// The wash under the pointer on something with no ground of its own.
pub(crate) fn hover_wash(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, CONTROL_RADIUS, colours::control());
}

/// [`hover_wash`] over something round at its ends.
pub(crate) fn hover_wash_round(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, super::CHIP_RADIUS, colours::control());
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

/// The dots of a drag grip, in a column of `rows` pairs centred on `centre`.
pub(crate) fn grip_dots(ui: &egui::Ui, centre: egui::Pos2, rows: usize) {
    let colour = colours::quiet();
    for row in 0..rows {
        let y = centre.y + (row as f32 - (rows as f32 - 1.0) / 2.0) * 4.0;
        for x in [centre.x - 2.0, centre.x + 2.0] {
            ui.painter().circle_filled(egui::pos2(x, y), 1.0, colour);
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
    if let Some(id) = picture {
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(id, rect, uv, egui::Color32::WHITE);
    }
    // White paper has an edge on a light panel too.
    let line = colours::strong_line(super::LINE);
    ui.painter()
        .rect_stroke(rect, 0.0, line, egui::StrokeKind::Inside);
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
