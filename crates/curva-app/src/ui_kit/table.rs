//! The parts of a table or tree, as the Layers panel's: header text, the chosen row's wash,
//! where a dragged row would land, column dividers, a tree's arrows and drag grips, and plain
//! fields and ticks for cells.

use super::{CONTROL_PAD, ITEM_GAP, ROW, TIGHT_GAP, colours};
use eframe::egui;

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
            super::CONTROL_RADIUS,
            colours::strong_line(super::MARK),
            egui::StrokeKind::Inside,
        );
    }
}

/// What was let go on `response`, when it is a `T`: something else dragged there is left for
/// whoever takes it.
pub(crate) fn dropped<T: std::any::Any + Send + Sync>(
    response: &egui::Response,
) -> Option<std::sync::Arc<T>> {
    if !egui::DragAndDrop::has_payload_of_type::<T>(&response.ctx) {
        return None;
    }
    response.dnd_release_payload::<T>()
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

/// The cells of a [`list_row`]: the first takes what the others, each as wide as `widths` says,
/// leave. Each is drawn by `cell`, by its number, from its left.
pub(crate) fn row_cells(
    ui: &mut egui::Ui,
    widths: &[f32],
    mut cell: impl FnMut(&mut egui::Ui, usize),
) {
    let whole = ui.available_rect_before_wrap();
    let whole = whole.shrink2(egui::vec2(CONTROL_PAD, 0.0));
    let taken: f32 = widths.iter().map(|width| width + ITEM_GAP).sum();
    let mut left = whole.min.x;
    let first = (whole.width() - taken).max(0.0);
    for (at, width) in std::iter::once(&first).chain(widths).enumerate() {
        let place = egui::Rect::from_x_y_ranges(left..=left + width, whole.y_range());
        let from_left = egui::Layout::left_to_right(egui::Align::Center);
        let look = egui::UiBuilder::new().max_rect(place).layout(from_left);
        let mut inside = ui.new_child(look.id_salt(at));
        super::bare_controls(&mut inside);
        inside.spacing_mut().item_spacing.x = 0.0;
        cell(&mut inside, at);
        left += width + ITEM_GAP;
    }
}

/// The quiet heads over the cells of [`row_cells`]: the first from the left, a head as wide as a
/// number's cell against its right.
pub(crate) fn cell_heads(ui: &mut egui::Ui, widths: &[f32], heads: &[String]) {
    let size = egui::vec2(ui.available_width(), ROW);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let inside = egui::UiBuilder::new()
        .max_rect(rect)
        .layout(egui::Layout::left_to_right(egui::Align::Center));
    ui.scope_builder(inside, |ui| {
        ui.set_min_height(rect.height());
        row_cells(ui, widths, |ui, at| {
            let Some(head) = heads.get(at) else {
                return;
            };
            let words = super::caption(head.as_str());
            if at + 1 == heads.len() || widths.first() == widths.get(1) && at > 0 {
                cell_end(ui, |ui| row_words(ui, words));
            } else {
                row_words(ui, words);
            }
        });
    });
}

/// What [`row_cells`] shows against the right edge of its cell, as numbers stand.
pub(crate) fn cell_end<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let inwards = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(inwards, add).inner
}

/// Whether a click landed anywhere on `row`, also on a control in it.
pub(crate) fn row_pressed(ui: &egui::Ui, row: &egui::Response) -> bool {
    let clicked = ui.input(|input| input.pointer.primary_clicked());
    row.clicked() || clicked && ui.rect_contains_pointer(row.rect)
}

/// Words in a [`list_row`], cut short where they do not fit.
pub(crate) fn row_words(ui: &mut egui::Ui, words: impl Into<egui::WidgetText>) {
    ui.add(egui::Label::new(words).selectable(false).truncate());
}

/// Things in this row sit tight together, as a tree's arrow, grip and name.
pub(crate) fn tight(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = TIGHT_GAP;
}

/// The soft wash behind a row related to what is chosen, such as the layer a selected object is
/// on (owner, 23 November 2026): fainter than [`chosen_row`], with no edge.
pub(crate) fn related_row(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter()
        .rect_filled(rect, super::CONTROL_RADIUS, colours::related_fill());
}
