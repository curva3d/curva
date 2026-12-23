//! The parts of a table or tree, as the Layers panel's: header text, the chosen row's wash,
//! where a dragged row would land, column dividers, a tree's arrows and drag grips, and plain
//! fields and ticks for cells.

use super::{ITEM_GAP, ROW, TIGHT_GAP, colours};
use eframe::egui;

/// A header's words, small and quiet, starting at `at` (the middle of their left end).
pub(crate) fn header_text(ui: &egui::Ui, at: egui::Pos2, text: String) {
    let font = super::caption_font();
    ui.painter()
        .text(at, egui::Align2::LEFT_CENTER, text, font, colours::quiet());
}

/// A note in a header, small and in the text colour, as "In detail" over the detail's column.
pub(crate) fn header_note(ui: &egui::Ui, at: egui::Pos2, text: String) {
    let font = super::caption_font();
    ui.painter()
        .text(at, egui::Align2::LEFT_CENTER, text, font, colours::text());
}

/// The wash behind the chosen row at `rect`.
pub(crate) fn chosen_row(ui: &egui::Ui, rect: egui::Rect) {
    super::chosen_wash(ui.painter(), rect);
}

/// Outlines `rect` while something is dragged over `response`.
pub(crate) fn drop_outline<T: std::any::Any + Send + Sync>(
    ui: &egui::Ui,
    response: &egui::Response,
    rect: egui::Rect,
) {
    if response.dnd_hover_payload::<T>().is_some() {
        ui.painter().rect_stroke(
            rect,
            2.0,
            colours::strong_line(super::MARK),
            egui::StrokeKind::Inside,
        );
    }
}

/// The line of a column divider being dragged or pointed at.
pub(crate) fn divider_lit(ui: &egui::Ui, x: f32, y: egui::Rangef) {
    ui.painter().vline(x, y, colours::strong_line(super::MARK));
}

/// A tree's open or shut arrow, `width` wide and `height` tall, pointing right when shut and
/// down when open, quiet, firmer under the pointer; with nothing under it, only its
/// room is kept. Returns the click.
pub(crate) fn tree_arrow(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    shut: bool,
    shown: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if shown {
        let towards = if shut {
            egui::vec2(1.0, 0.0)
        } else {
            egui::vec2(0.0, 1.0)
        };
        let colour = if response.hovered() {
            colours::text()
        } else {
            colours::quiet()
        };
        super::arrow_head(ui.painter(), rect.center(), towards, colour);
    }
    response
}

/// A drag grip `width` wide and `height` tall: three rows of dots.
pub(crate) fn drag_grip(ui: &mut egui::Ui, width: f32, height: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    super::grip_dots(ui.painter(), rect.center(), 3);
    response
}

/// A field with no frame, `width` wide, for words in a cell that keep all their room.
pub(crate) fn plain_field(ui: &mut egui::Ui, text: &mut String, width: f32) -> egui::Response {
    ui.add(
        super::field(text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(2, 0))
            .desired_width(width),
    )
}

/// A list's row across the panel, laid out by `add`: washed when `picked`, marked as chosen when
/// `open` (the one being shown). Words in it ([`row_words`]) leave clicks to the row.
pub(crate) fn list_row(
    ui: &mut egui::Ui,
    picked: bool,
    open: bool,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let size = egui::vec2(ui.available_width(), ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if open {
        super::chosen_mark(ui.painter(), rect);
    } else if picked {
        super::chosen_wash(ui.painter(), rect);
    } else if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    let inside = egui::UiBuilder::new()
        .max_rect(rect)
        .layout(egui::Layout::left_to_right(egui::Align::Center));
    ui.scope_builder(inside, |ui| {
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        // As high as the row, however low its words are, so the next one starts below it.
        ui.set_min_height(rect.height());
        add(ui);
    });
    response
}

/// The rest of a list's row: what stands at its end, from the right, then its name in the room
/// that leaves.
pub(crate) fn row_marks(
    ui: &mut egui::Ui,
    marks: impl FnOnce(&mut egui::Ui),
    name: impl FnOnce(&mut egui::Ui),
) {
    let whole = ui.available_rect_before_wrap();
    let at_end = egui::Layout::right_to_left(egui::Align::Center);
    let mut end = ui.new_child(egui::UiBuilder::new().max_rect(whole).layout(at_end));
    tight(&mut end);
    end.add_space(ITEM_GAP);
    marks(&mut end);
    let left = (end.min_rect().left() - TIGHT_GAP).max(whole.left());
    let rest = whole.with_max_x(left);
    let from_left = egui::Layout::left_to_right(egui::Align::Center);
    let mut start = ui.new_child(egui::UiBuilder::new().max_rect(rest).layout(from_left));
    tight(&mut start);
    name(&mut start);
}

/// Words in a [`list_row`], cut short where they do not fit.
pub(crate) fn row_words(ui: &mut egui::Ui, words: impl Into<egui::WidgetText>) {
    ui.add(egui::Label::new(words).selectable(false).truncate());
}

/// Words at the right end of a [`list_row`], dropped when there is no room.
pub(crate) fn row_end(ui: &mut egui::Ui, words: impl Into<egui::WidgetText>) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add_space(ITEM_GAP);
        row_words(ui, words);
    });
}

/// A bare tick in a cell, with no name beside it.
pub(crate) fn tick(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    ui.checkbox(on, "")
}

/// Things in this row sit tight together, as a tree's arrow, grip and name.
pub(crate) fn tight(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = TIGHT_GAP;
}

/// A bare tick that can only be changed while `enabled`, greyed out otherwise, as a layer's On
/// under a layer that is off.
pub(crate) fn tick_when(ui: &mut egui::Ui, enabled: bool, on: &mut bool) -> egui::Response {
    ui.add_enabled(enabled, egui::Checkbox::without_text(on))
}

/// The soft wash behind a row related to what is chosen, such as the layer a selected object is
/// on (owner, 23 November 2026): fainter than [`chosen_row`], with no edge.
pub(crate) fn related_row(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter()
        .rect_filled(rect, super::CONTROL_RADIUS, colours::related_fill());
}
