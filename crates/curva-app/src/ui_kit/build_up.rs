//! The parts of the Styles panel: a build-up drawn to scale, each layer as wide as it is thick and
//! hatched as its material is on a plan, and the icons over and under a list.

use super::{
    BUILD_UP, CONTROL_PAD, CONTROL_RADIUS, FIELD, HATCH_STEP, ITEM_GAP, LINE, MARK, ROW, TIGHT_GAP,
    colours,
};
use eframe::egui;

/// How a layer is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fill {
    /// Nothing, as a thin finish.
    Plain,
    /// Lines one way, as brick.
    Lines,
    /// Lines both ways, as blockwork.
    Crossed,
    /// Close lines both ways, as insulation.
    Close,
    /// Dots, as concrete.
    Dots,
}

/// Where each of `parts` lies between 0 and 1, by its share of the whole.
fn spans(parts: &[f32]) -> Vec<egui::Rangef> {
    let whole: f32 = parts.iter().sum::<f32>().max(f32::MIN_POSITIVE);
    let mut from = 0.0;
    parts
        .iter()
        .map(|part| {
            let span = egui::Rangef::new(from, from + part / whole);
            from = span.max;
            span
        })
        .collect()
}

/// The section of `layers`, each with its thickness, from left to right across the panel, the one
/// at `picked` outlined, with what lies at its two `ends` under it. Returns the layer clicked.
pub(crate) fn build_up(
    ui: &mut egui::Ui,
    layers: &[(f32, Fill)],
    picked: Option<usize>,
    [left, right]: [&str; 2],
) -> Option<usize> {
    let size = egui::vec2(ui.available_width(), BUILD_UP);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CONTROL_RADIUS, colours::control());
    let thick: Vec<f32> = layers.iter().map(|(thick, _)| *thick).collect();
    let places: Vec<egui::Rect> = spans(&thick)
        .into_iter()
        .map(|span| {
            let at = |share: f32| egui::lerp(rect.x_range(), share);
            egui::Rect::from_x_y_ranges(at(span.min)..=at(span.max), rect.y_range())
        })
        .collect();
    let line = egui::Stroke::new(LINE, colours::quiet().gamma_multiply(0.6));
    for (index, (place, (_, fill))) in places.iter().zip(layers).enumerate() {
        hatch(&ui.painter_at(*place), *place, *fill);
        if index > 0 {
            painter.vline(place.min.x, rect.y_range(), line);
        }
    }
    let within = egui::StrokeKind::Inside;
    painter.rect_stroke(rect, CONTROL_RADIUS, line, within);
    if let Some(place) = picked.and_then(|index| places.get(index)) {
        let lit = colours::mark(MARK, true);
        painter.rect_stroke(place.expand2(egui::vec2(LINE, 0.0)), LINE, lit, within);
    }
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(size.x, ui.text_style_height(&egui::TextStyle::Body)),
        egui::Sense::hover(),
    );
    let font = super::caption_font();
    for (at, align, words) in [
        (
            row.left_center() + egui::vec2(CONTROL_PAD, 0.0),
            egui::Align2::LEFT_CENTER,
            left,
        ),
        (
            row.right_center() - egui::vec2(CONTROL_PAD, 0.0),
            egui::Align2::RIGHT_CENTER,
            right,
        ),
    ] {
        let text = ui.painter();
        text.text(at, align, words, font.clone(), colours::quiet());
    }
    let at = response
        .interact_pointer_pos()
        .filter(|_| response.clicked())?;
    places
        .iter()
        .position(|place| place.x_range().contains(at.x))
}

/// Icons that do something to a list, one after another: each by its name in `icons`, whether it
/// can be used now, and what it does. One that can't stays in its place, faint, and says why.
/// Returns the one clicked.
fn icons(ui: &mut egui::Ui, buttons: &[(&str, bool, String)]) -> Option<usize> {
    let mut clicked = None;
    for (at, (icon, usable, about)) in buttons.iter().enumerate() {
        let button = |ui: &mut egui::Ui| super::icon_button(ui, icon, ROW, about);
        let button = ui.add_enabled_ui(*usable, button).inner;
        crate::ui_checks::note_spot(ui.ctx(), ("list button", about), button.rect);
        if button.clicked() {
            clicked = Some(at);
        }
    }
    clicked
}

/// A row with `start` in the room that `buttons`, at its end, leave. Returns the one clicked.
pub(crate) fn end_icons(
    ui: &mut egui::Ui,
    buttons: &[(&str, bool, String)],
    start: impl FnOnce(&mut egui::Ui),
) -> Option<usize> {
    let across = ui.available_width();
    let (row, _) = ui.allocate_exact_size(egui::vec2(across, FIELD), egui::Sense::hover());
    let taken = buttons.len() as f32 * (ROW + TIGHT_GAP);
    let (left, right) = row.split_left_right_at_x(row.max.x - taken);
    let middle = egui::Layout::left_to_right(egui::Align::Center);
    let place = |rect| egui::UiBuilder::new().max_rect(rect).layout(middle);
    start(&mut ui.new_child(place(left.with_max_x(left.max.x - ITEM_GAP)).id_salt("start")));
    let mut ends = ui.new_child(place(right).id_salt("end"));
    super::tight(&mut ends);
    icons(&mut ends, buttons)
}

/// The foot of a list: `buttons` from the left and quiet `words` at the right. Returns the one
/// clicked.
pub(crate) fn foot_icons(
    ui: &mut egui::Ui,
    buttons: &[(&str, bool, String)],
    words: &str,
) -> Option<usize> {
    ui.horizontal(|ui| {
        super::tight(ui);
        let clicked = icons(ui, buttons);
        super::cell_end(ui, |ui| {
            ui.add_space(CONTROL_PAD);
            super::row_words(ui, super::quiet(words));
        });
        clicked
    })
    .inner
}

/// Fills `place` as `fill` says, in faint lines.
fn hatch(painter: &egui::Painter, place: egui::Rect, fill: Fill) {
    let stroke = egui::Stroke::new(LINE, colours::quiet().gamma_multiply(0.35));
    let slanted = |step: f32, down: bool| {
        let height = place.height();
        let mut x = place.min.x - height;
        // In step with the window, so the hatches of two layers meet.
        x -= x.rem_euclid(step);
        while x < place.max.x {
            let (from, to) = if down { (0.0, height) } else { (height, 0.0) };
            let top = egui::pos2(x + from, place.min.y);
            painter.line_segment([top, egui::pos2(x + to, place.max.y)], stroke);
            x += step;
        }
    };
    match fill {
        Fill::Plain => {}
        Fill::Lines => slanted(HATCH_STEP, false),
        Fill::Crossed => {
            slanted(HATCH_STEP, false);
            slanted(HATCH_STEP, true);
        }
        Fill::Close => {
            slanted(HATCH_STEP / 2.0, false);
            slanted(HATCH_STEP / 2.0, true);
        }
        Fill::Dots => {
            let rows = (place.height() / HATCH_STEP) as usize;
            let columns = (place.width() / HATCH_STEP) as usize;
            for (row, column) in (0..=rows).flat_map(|row| (0..=columns).map(move |c| (row, c))) {
                let shift = if row % 2 == 0 { 0.25 } else { 0.75 };
                let along = egui::vec2(column as f32 + shift, row as f32 + 0.5) * HATCH_STEP;
                painter.circle_filled(place.min + along, LINE, stroke.color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_lie_side_by_side_by_their_thickness() {
        let places = spans(&[1.0, 2.0, 1.0]);
        let ends: Vec<(f32, f32)> = places.iter().map(|span| (span.min, span.max)).collect();
        assert_eq!(ends, [(0.0, 0.25), (0.25, 0.75), (0.75, 1.0)]);
        assert!(spans(&[]).is_empty());
    }
}
