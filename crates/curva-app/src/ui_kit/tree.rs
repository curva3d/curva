//! The parts of a list in folders, as the Views and the Layouts panels have (plan `ui-frame.md`
//! §7e): the search field with a plus beside it, a folder's row, the icons and marks in a row, and
//! what the pointer carries while a row is dragged.

use super::{
    ITEM_GAP, RING, ROW, SHEET_ARROW, TIGHT_GAP, TREE_ICON, TREE_ICON_ROOM, TREE_INDENT, colours,
};
use crate::icons::panels::{PanelIcon, bar_icon};
use eframe::egui;

/// The search field across the panel with a plus at its end, whose menu `add` fills. Escape
/// clears the field.
pub(crate) fn search_with_plus(
    ui: &mut egui::Ui,
    search: &mut String,
    hint: &str,
    name: &str,
    about: impl FnOnce() -> super::Description,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        tight_row(ui);
        let width = ui.available_width() - ROW - TIGHT_GAP;
        let field = ui.add(super::field(search).hint_text(hint).desired_width(width));
        if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            search.clear();
        }
        let (rect, plus) = ui.allocate_exact_size(egui::Vec2::splat(ROW), egui::Sense::click());
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&plus));
        if open {
            super::chosen_mark(ui.painter(), rect);
        } else if plus.hovered() {
            super::hover_wash_round(ui.painter(), rect);
        }
        icon_in(ui, rect, crate::icons::panels::plus, colours::text());
        plus.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        crate::ui_checks::note_spot(ui.ctx(), ("plus", "list"), rect);
        let plus = super::described(plus, about);
        egui::Popup::menu(&plus).show(add);
    });
}

fn tight_row(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = TIGHT_GAP;
}

fn icon_in(ui: &egui::Ui, rect: egui::Rect, icon: PanelIcon, colour: egui::Color32) {
    let at = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(TREE_ICON));
    bar_icon(ui.painter(), at, icon, colour);
}

/// An icon in a list's row.
pub(crate) fn tree_icon(ui: &mut egui::Ui, icon: PanelIcon) {
    let size = egui::vec2(TREE_ICON_ROOM, ROW);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    icon_in(ui, rect, icon, colours::quiet());
}

/// The room before a row that is `depth` folders in.
pub(crate) fn tree_indent(ui: &mut egui::Ui, depth: f32) {
    ui.add_space(TREE_INDENT * depth);
}

/// What a folder's row was asked.
pub(crate) struct FolderRow {
    pub(crate) row: egui::Response,
    /// Whether its arrow was pressed.
    pub(crate) turned: bool,
}

/// A folder's row: its arrow, its icon, its name in bold, and `tail` at the end. `renaming` draws
/// what is in place of the name while it is typed, and says whether it did.
pub(crate) fn folder_row(
    ui: &mut egui::Ui,
    (icon, name, tail): (PanelIcon, &str, &str),
    (picked, shut): (bool, bool),
    renaming: impl FnOnce(&mut egui::Ui) -> bool,
) -> FolderRow {
    let mut turned = false;
    let row = super::list_row(ui, picked, false, |ui| {
        super::tight(ui);
        turned = super::tree_arrow(ui, SHEET_ARROW, ROW, shut, true).clicked();
        tree_icon(ui, icon);
        if !renaming(ui) {
            row_marks(
                ui,
                |ui| super::row_words(ui, super::quiet(tail)),
                |ui| super::row_words(ui, super::strong(name)),
            );
        }
    });
    crate::ui_checks::note_spot(ui.ctx(), ("folder", name), row.rect);
    FolderRow { row, turned }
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
    super::tight(&mut end);
    end.add_space(ITEM_GAP);
    marks(&mut end);
    let left = (end.min_rect().left() - TIGHT_GAP).max(whole.left());
    let rest = whole.with_max_x(left);
    let from_left = egui::Layout::left_to_right(egui::Align::Center);
    let mut start = ui.new_child(egui::UiBuilder::new().max_rect(rest).layout(from_left));
    super::tight(&mut start);
    name(&mut start);
}

/// The field a row's name is typed in while it is renamed, whole across what is left of the row
/// and ready to type over once `begun` is set. Returns whether the typing is done.
pub(crate) fn rename_field(
    ui: &mut egui::Ui,
    (name, begun): (&mut String, &mut bool),
    width: f32,
) -> egui::Response {
    let id = ui.scope_id().with("renaming");
    let field = super::field(name).id(id).desired_width(width);
    let mut shown = field.show(ui);
    if !std::mem::replace(begun, true) {
        shown.response.request_focus();
        let end = egui::text::CCursor::new(name.chars().count());
        let all = egui::text::CCursorRange::two(egui::text::CCursor::default(), end);
        shown.state.cursor.set_char_range(Some(all));
        shown.state.store(ui.ctx(), id);
    }
    shown.response.response
}

/// The ring beside a view that is on no layout.
pub(crate) fn ring(ui: &mut egui::Ui) -> egui::Response {
    let size = egui::vec2(TREE_ICON, ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let stroke = egui::Stroke::new(1.2, colours::quiet());
    ui.painter().circle_stroke(rect.center(), RING, stroke);
    response
}

/// How many of something fold under a row, with the arrow that shows them. Returns the click.
pub(crate) fn fold_count(ui: &mut egui::Ui, count: usize, shut: bool) -> egui::Response {
    let galley = super::galley(ui, count.to_string(), super::caption_font());
    let size = egui::vec2(galley.size().x + SHEET_ARROW, ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let colour = if response.hovered() {
        colours::text()
    } else {
        colours::quiet()
    };
    let at = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter()
        .galley_with_override_text_color(at, galley, colour);
    let towards = if shut {
        egui::vec2(1.0, 0.0)
    } else {
        egui::vec2(0.0, 1.0)
    };
    let arrow = rect.right_center() - egui::vec2(SHEET_ARROW / 2.0, 0.0);
    super::arrow_head(ui.painter(), arrow, towards, colour);
    response
}

/// What the pointer carries while a row is dragged: its name, beside the pointer.
pub(crate) fn carried(ctx: &egui::Context, name: &str) {
    let Some(at) = ctx.pointer_latest_pos() else {
        return;
    };
    egui::Area::new(egui::Id::NULL.with("carried"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(at + egui::vec2(ITEM_GAP, -ROW / 2.0))
        .show(ctx, |ui| {
            super::popup_frame(ui).show(ui, |ui| ui.label(name));
        });
}
