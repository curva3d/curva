//! How a command looks: a button on the bar with its icon over its name, and a row in the sheet
//! the bar's dots open; and that sheet.

use super::{
    BAR_BUTTON, BAR_BUTTON_HEIGHT, COMMAND_ICON, CONTROL_PAD, CONTROL_RADIUS, GAP, MENU_GAP,
    PANEL_RADIUS, ROW, SHEET_COLUMN, SHEET_ICON, SHEET_WIDEST, SLIDE_TIME, TIGHT_GAP, UNSAVED_DOT,
    colours,
};
use crate::icons::panels::{PanelIcon, bar_icon};
use eframe::egui;

/// How wide a command's button is with its name under the icon.
pub(crate) fn command_width(ui: &egui::Ui, name: &str) -> f32 {
    let words = super::text_width(ui, name, &super::caption_font());
    (words + 2.0 * CONTROL_PAD).max(BAR_BUTTON)
}

/// A command on the bar, in `rect`: its icon with, when `named`, its name under it. While it
/// `runs` it is filled in the accent, as the tool in use.
pub(crate) fn command_tile(
    ui: &egui::Ui,
    rect: egui::Rect,
    name: &str,
    named: bool,
    runs: bool,
) -> egui::Response {
    let id = ui.scope_id().with(("command", name));
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    let ink = if runs {
        ui.painter()
            .rect_filled(rect, CONTROL_RADIUS, colours::tool());
        colours::tool_text()
    } else {
        if response.hovered() {
            super::hover_wash(ui.painter(), rect);
        }
        colours::text()
    };
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, CONTROL_RADIUS, colours::press());
    }
    paint_tile(ui, rect, name, named, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if named {
        response
    } else {
        response.on_hover_text(name)
    }
}

/// A command's icon in `rect` with, when `named` or when it has none, its name.
fn paint_tile(ui: &egui::Ui, rect: egui::Rect, name: &str, named: bool, ink: egui::Color32) {
    let words = super::caption_font();
    let icon = |centre| egui::Rect::from_center_size(centre, egui::Vec2::splat(COMMAND_ICON));
    let has_icon = crate::icons::has(name);
    if named || !has_icon {
        let line = rect.max.y - TIGHT_GAP - words.size / 2.0 - LINE_ROOM;
        let above = egui::pos2(
            rect.center().x,
            (rect.min.y + line - words.size / 2.0) / 2.0,
        );
        crate::icons::paint_in(ui.painter(), icon(above), name, ink);
        let at = egui::pos2(
            rect.center().x,
            if has_icon { line } else { rect.center().y },
        );
        // A name too long for its button is cut at its edges.
        ui.painter_at(rect)
            .text(at, egui::Align2::CENTER_CENTER, name, words, ink);
    } else {
        crate::icons::paint_in(ui.painter(), icon(rect.center()), name, ink);
    }
}

/// Between a name under an icon and its button's edge.
const LINE_ROOM: f32 = super::LINE;

/// The name under a group of commands, centred on it.
pub(crate) fn command_group_name(ui: &egui::Ui, span: egui::Rangef, top: f32, name: &str) {
    ui.painter().text(
        egui::pos2(span.center(), top),
        egui::Align2::CENTER_TOP,
        name,
        super::caption_font(),
        colours::quiet(),
    );
}

/// The dots after a group of commands, filled while what they open is open.
pub(crate) fn command_dots(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: usize,
    open: bool,
    hint: &str,
) -> egui::Response {
    let id = ui.scope_id().with(("command dots", id));
    let response = ui.interact(rect, id, egui::Sense::click());
    round_ground(ui, rect, open, response.hovered());
    let icon = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(super::BAR_ICON));
    bar_icon(
        ui.painter(),
        icon,
        crate::icons::panels::dots,
        colours::text(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

/// The round ground of a bare icon: marked when chosen, washed under the pointer.
fn round_ground(ui: &egui::Ui, rect: egui::Rect, chosen: bool, hovered: bool) {
    if chosen {
        ui.painter()
            .rect_filled(rect, super::CHIP_RADIUS, colours::chosen_fill());
    } else if hovered {
        super::hover_wash_round(ui.painter(), rect);
    }
}

/// A bare icon in the sheet's head, as its pin.
pub(crate) fn sheet_button(
    ui: &mut egui::Ui,
    icon: PanelIcon,
    on: bool,
    hint: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(ROW), egui::Sense::click());
    round_ground(ui, rect, on, response.hovered());
    let place = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(super::BAR_ICON));
    bar_icon(ui.painter(), place, icon, colours::text());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, hint));
    response.on_hover_text(hint)
}

/// A group's name in the sheet, with room above it.
pub(crate) fn sheet_heading(ui: &mut egui::Ui, name: String) -> egui::Response {
    if ui.min_rect().height() > 0.0 {
        ui.add_space(super::ITEM_GAP);
    }
    let size = egui::vec2(ui.available_width(), ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().text(
        rect.left_center() + egui::vec2(CONTROL_PAD, 0.0),
        egui::Align2::LEFT_CENTER,
        name,
        super::small_font(),
        colours::quiet(),
    );
    response
}

/// How many columns of commands fit in a sheet `width` wide.
pub(crate) fn sheet_columns(width: f32) -> usize {
    ((width / SHEET_COLUMN) as usize).max(1)
}

/// The places of a row of `columns` commands, taking the row.
pub(crate) fn sheet_places(ui: &mut egui::Ui, columns: usize) -> Vec<egui::Rect> {
    let size = egui::vec2(ui.available_width(), ROW);
    let (row, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let width = row.width() / columns as f32;
    (0..columns)
        .map(|index| {
            let left = row.min.x + width * index as f32;
            egui::Rect::from_min_size(
                egui::pos2(left, row.min.y),
                egui::vec2(width - TIGHT_GAP, row.height()),
            )
        })
        .collect()
}

/// A command in the sheet: its icon, its full name and, when it is on the bar, a small dot.
pub(crate) fn sheet_command(
    ui: &egui::Ui,
    rect: egui::Rect,
    name: &str,
    on_bar: bool,
) -> egui::Response {
    let id = ui.scope_id().with(("sheet command", name));
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, CONTROL_RADIUS, colours::press());
    }
    let middle = rect.center().y;
    let icon = egui::pos2(rect.min.x + CONTROL_PAD + SHEET_ICON / 2.0, middle);
    let icon = egui::Rect::from_center_size(icon, egui::Vec2::splat(SHEET_ICON));
    crate::icons::paint_in(ui.painter(), icon, name, colours::text());
    ui.painter_at(rect).text(
        egui::pos2(icon.max.x + CONTROL_PAD, middle),
        egui::Align2::LEFT_CENTER,
        name,
        egui::TextStyle::Button.resolve(ui.style()),
        colours::text(),
    );
    if on_bar {
        let at = egui::pos2(rect.max.x - CONTROL_PAD - UNSAVED_DOT, middle);
        ui.painter()
            .circle_filled(at, UNSAVED_DOT, colours::quiet());
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response
}

/// The mark between two buttons where a dragged command would go, `y` tall.
pub(crate) fn landing_mark(ui: &egui::Ui, x: f32, y: egui::Rangef) {
    ui.painter()
        .vline(x, y, egui::Stroke::new(super::MARK, colours::tool()));
}

/// A command being dragged, beside the pointer `at`: faint where letting go would not put it on
/// the bar.
pub(crate) fn carried_command(ctx: &egui::Context, at: egui::Pos2, name: &str, lands: bool) {
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    egui::Area::new(egui::Id::NULL.with("carried command"))
        .order(egui::Order::Tooltip)
        .fixed_pos(at + egui::Vec2::splat(CONTROL_PAD))
        .interactable(false)
        .show(ctx, |ui| {
            if !lands {
                ui.multiply_opacity(super::FAINT);
            }
            egui::Frame::popup(ui.style())
                .corner_radius(CONTROL_RADIUS)
                .inner_margin(TIGHT_GAP)
                .show(ui, |ui| {
                    let size = egui::vec2(command_width(ui, name), BAR_BUTTON_HEIGHT);
                    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    paint_tile(ui, rect, name, true, colours::text());
                });
        });
}

/// A sheet that unrolls from the bar at `bar`, under it or, when the bar is low in the `window`,
/// over it, as tall as what it holds up to the window's edge.
pub(crate) fn sheet(
    ctx: &egui::Context,
    id: &str,
    bar: egui::Rect,
    window: egui::Rect,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let id = egui::Id::NULL.with(id);
    let below = bar.center().y < window.center().y;
    let (at, pivot, room) = if below {
        let top = bar.max.y + MENU_GAP - super::PAD;
        (
            egui::pos2(bar.min.x, top),
            egui::Align2::LEFT_TOP,
            window.max.y - GAP - top,
        )
    } else {
        let bottom = bar.min.y - MENU_GAP + super::PAD;
        (
            egui::pos2(bar.min.x, bottom),
            egui::Align2::LEFT_BOTTOM,
            bottom - window.min.y - GAP,
        )
    };
    let room = room.min(super::SHEET_TALLEST);
    let width = bar.width().min(SHEET_WIDEST);
    // It starts rolled up the first time it is seen, and what was not shown starts afresh.
    let pass = ctx.cumulative_pass_nr();
    let seen = ctx.data(|data| data.get_temp::<u64>(id));
    let first = seen.is_none_or(|seen| pass > seen + 2);
    ctx.data_mut(|data| data.insert_temp(id, pass));
    let unrolled = super::glide(
        ctx,
        id.with("unrolls"),
        if first { 0.0 } else { 1.0 },
        SLIDE_TIME,
    );
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .pivot(pivot)
        .constrain(false)
        .show(ctx, |ui| {
            let mut clip = ui.clip_rect();
            if unrolled < 1.0 && below {
                clip.max.y = at.y + room * unrolled;
            }
            ui.set_clip_rect(clip);
            ui.multiply_opacity(unrolled);
            egui::Frame::popup(ui.style())
                .corner_radius(PANEL_RADIUS)
                .inner_margin(super::PAD)
                .show(ui, |ui| {
                    ui.set_width(width - 2.0 * super::PAD);
                    ui.set_max_height(room - 2.0 * super::PAD);
                    add(ui);
                });
        })
        .response
}

/// The height of the bar's contents: its buttons and the groups' names under them.
pub(crate) fn command_bar_height(ui: &egui::Ui) -> f32 {
    let name = ui.fonts_mut(|fonts| fonts.row_height(&super::caption_font()));
    BAR_BUTTON_HEIGHT + TIGHT_GAP + name
}
