//! How a command looks: a button on the bar with its icon over its name, and a row in the sheet
//! the bar's dots open; and that sheet.

use super::{
    BAR_BUTTON, BAR_BUTTON_HEIGHT, COMMAND_BAR_RADIUS, COMMAND_ICON, COMMAND_NAME_PAD,
    COMMAND_RADIUS, CONTROL_PAD, CONTROL_RADIUS, GAP, SHEET_COLUMN, SHEET_COLUMN_GAP, SHEET_ICON,
    SHEET_ROW, SHEET_ROW_PAD, SHEET_SIDE, SLIDE_TIME, TIGHT_GAP, UNSAVED_DOT, colours,
};
use crate::icons::panels::{PanelIcon, bar_icon};
use eframe::egui;

/// How wide a command's button is with its name under the icon.
pub(crate) fn command_width(ui: &egui::Ui, name: &str) -> f32 {
    let words = super::text_width(ui, name, &super::caption_font());
    (words.ceil() + 2.0 * COMMAND_NAME_PAD).max(BAR_BUTTON)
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
            .rect_filled(rect, COMMAND_RADIUS, colours::tool());
        colours::tool_text()
    } else {
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, COMMAND_RADIUS, colours::control());
        }
        colours::text()
    };
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, COMMAND_RADIUS, colours::press());
    }
    paint_tile(ui, rect, name, named, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response
}

/// A command's icon in `rect` with, when `named` or when it has none, its name.
fn paint_tile(ui: &egui::Ui, rect: egui::Rect, name: &str, named: bool, ink: egui::Color32) {
    let words = super::caption_font();
    let icon = |centre| egui::Rect::from_center_size(centre, egui::Vec2::splat(COMMAND_ICON));
    let has_icon = crate::icons::has(name);
    if named || !has_icon {
        let line = rect.max.y - TIGHT_GAP - words.size / 2.0 - LINE_ROOM;
        let above = line - (COMMAND_ICON + words.size) / 2.0 - TIGHT_GAP - LINE_ROOM;
        let above = egui::pos2(rect.center().x, above);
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

/// The name under a group of commands, centred on it, in the bar's `room`.
pub(crate) fn command_group_name(ui: &egui::Ui, span: egui::Rangef, room: egui::Rect, name: &str) {
    let line = room.max.y - super::CAPTION_FONT / 2.0;
    ui.painter().text(
        egui::pos2(span.center(), line),
        egui::Align2::CENTER_CENTER,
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
    about: super::Description,
) -> egui::Response {
    let id = ui.scope_id().with(("command dots", id));
    let response = ui.interact(rect, id, egui::Sense::click());
    round_ground(ui, rect, open, response.hovered());
    let icon = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(super::BAR_ICON));
    bar_icon(
        ui.painter(),
        icon,
        crate::icons::panels::dots,
        if open || response.hovered() {
            colours::text()
        } else {
            colours::quiet()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &about.name));
    super::described(response, || about)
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
    about: super::Description,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::splat(super::SHEET_BUTTON), egui::Sense::click());
    round_ground(ui, rect, on, response.hovered());
    let place = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(super::BAR_ICON));
    bar_icon(ui.painter(), place, icon, colours::text());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &about.name));
    super::described(response, || about)
}

/// The sheet's top row: the search, what the sheet holds, then the pin and the cross.
pub(crate) fn sheet_head(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let side = super::PAD;
    sheet_line(ui, super::SHEET_HEAD, egui::vec2(side, side), add);
}

/// The sheet's bottom row.
pub(crate) fn sheet_foot(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let sides = egui::vec2(super::SHEET_FOOT_PAD, super::PAD);
    sheet_line(ui, super::SHEET_FOOT, sides, |ui| {
        ui.spacing_mut().button_padding.x = SHEET_SIDE;
        add(ui);
    });
}

/// A row across the sheet, `tall`, its contents clear of the left and right edges by `sides`.
fn sheet_line(ui: &mut egui::Ui, tall: f32, sides: egui::Vec2, add: impl FnOnce(&mut egui::Ui)) {
    let size = egui::vec2(ui.available_width(), tall);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let inside = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + sides.x, rect.min.y),
        egui::pos2(rect.max.x - sides.y, rect.max.y),
    );
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(inside).layout(layout));
    row.spacing_mut().item_spacing.x = super::DIALOG_BUTTON_GAP;
    let ends = &mut row.visuals_mut().widgets;
    for look in [
        &mut ends.inactive,
        &mut ends.hovered,
        &mut ends.active,
        &mut ends.noninteractive,
    ] {
        look.corner_radius = super::CHIP_RADIUS.into();
    }
    add(&mut row);
}

/// The box a command is searched for in, in the sheet's top row.
pub(crate) fn sheet_search(ui: &mut egui::Ui, id: egui::Id, typed: &mut String, hint: &str) {
    let pad = egui::Margin::symmetric(super::PANEL_SEARCH_PAD as i8, 0);
    let field = super::field(typed).id(id).hint_text(hint).margin(pad);
    ui.add_sized([super::SHEET_FIELD, super::PANEL_SEARCH], field);
}

/// What the sheet says beside its buttons, small and quiet.
pub(crate) fn sheet_words(ui: &mut egui::Ui, words: &str) {
    let at = egui::pos2(ui.cursor().min.x, ui.max_rect().center().y);
    // After the search they stand a little further away.
    let at = if ui.min_rect().width() > 0.0 {
        at + egui::vec2(super::PAD, 0.0)
    } else {
        at
    };
    let left = egui::Align2::LEFT_CENTER;
    ui.painter()
        .text(at, left, words, super::small_font(), colours::quiet());
}

/// The groups of commands, between the sheet's top and bottom rows; it scrolls when they need
/// more room.
pub(crate) fn sheet_body(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let room = ui.available_height() - super::SHEET_FOOT;
    let sides = egui::Margin::symmetric(SHEET_SIDE as i8, 0);
    egui::Frame::NONE.inner_margin(sides).show(ui, |ui| {
        ui.set_width(ui.available_width());
        super::scroll_list(ui, room, add);
    });
}

/// The name over a group of commands in the sheet.
pub(crate) fn sheet_heading(ui: &mut egui::Ui, name: String) -> egui::Response {
    let size = egui::vec2(ui.available_width(), super::SHEET_NAME);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let at = rect.left_center() + egui::vec2(super::MENU_LINE_ROOM + LINE_ROOM, LINE_ROOM);
    let left = egui::Align2::LEFT_CENTER;
    ui.painter()
        .text(at, left, name, super::caption_font(), colours::quiet());
    response
}

/// How many columns of commands fit in a sheet `width` wide.
pub(crate) fn sheet_columns(width: f32) -> usize {
    let gap = SHEET_COLUMN_GAP;
    (((width + gap) / (SHEET_COLUMN + gap)) as usize).max(1)
}

/// The places of a row of `columns` commands, taking the row.
pub(crate) fn sheet_places(ui: &mut egui::Ui, columns: usize) -> Vec<egui::Rect> {
    let size = egui::vec2(ui.available_width(), SHEET_ROW);
    let (row, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let gap = SHEET_COLUMN_GAP;
    let width = (row.width() + gap) / columns as f32;
    (0..columns)
        .map(|index| {
            let left = row.min.x + width * index as f32;
            egui::Rect::from_min_size(
                egui::pos2(left, row.min.y),
                egui::vec2(width - gap, row.height()),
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
    let icon = egui::pos2(rect.min.x + SHEET_ROW_PAD + SHEET_ICON / 2.0, middle);
    let icon = egui::Rect::from_center_size(icon, egui::Vec2::splat(SHEET_ICON));
    crate::icons::paint_in(ui.painter(), icon, name, colours::text());
    // A name too long for its column ends in dots; its whole name is in what hovering shows.
    let left = icon.max.x + SHEET_ROW_PAD;
    let galley = egui::WidgetText::from(name).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        rect.max.x - left - SHEET_ROW_PAD,
        egui::TextStyle::Button,
    );
    let at = egui::pos2(left, middle - galley.size().y / 2.0);
    ui.painter().galley(at, galley, colours::text());
    if on_bar {
        let at = egui::pos2(rect.max.x - SHEET_ROW_PAD - UNSAVED_DOT, middle);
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

/// Between the bar and the sheet that unrolls from it.
const SHEET_GAP: f32 = super::MENU_GAP - super::PAD;

/// A sheet that unrolls from the bar at `bar`, under it or, when the bar is low in the `window`,
/// over it, as tall as what it holds up to the window's edge, and never over the bottom row.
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
        let top = bar.max.y + SHEET_GAP;
        (
            egui::pos2(bar.min.x, top),
            egui::Align2::LEFT_TOP,
            window.max.y - GAP - super::BAR_HEIGHT - GAP - top,
        )
    } else {
        let bottom = bar.min.y - SHEET_GAP;
        (
            egui::pos2(bar.min.x, bottom),
            egui::Align2::LEFT_BOTTOM,
            bottom - window.min.y - GAP,
        )
    };
    let room = room.min(super::SHEET_TALLEST);
    let width = bar.width();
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
                .corner_radius(COMMAND_BAR_RADIUS)
                .inner_margin(0.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_width(width);
                    ui.set_max_height(room);
                    add(ui);
                });
        })
        .response
}

/// Words in place of the bar's commands, in the middle of its height. Returns the room they take.
pub(crate) fn bar_note(ui: &mut egui::Ui, words: &str) -> egui::Rect {
    let words = super::galley(ui, words.to_owned(), super::title_font());
    let size = egui::vec2(words.size().x + 2.0 * SHEET_SIDE, super::COMMAND_ROOM);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let at = rect.center() - words.size() / 2.0;
    ui.painter().galley(at, words, colours::quiet());
    rect
}
