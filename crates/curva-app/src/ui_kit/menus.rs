//! What stands in a menu, a dropdown's list and every other list that opens: rows of one height
//! with nothing between them, a tick before the one in use, the keys that do the same at the
//! other end, a line between two kinds of things, and a quiet heading.

use super::{
    DOWN, FAINT, LINE, MENU_LINE_ROOM, MENU_LINE_SIDE, MENU_ROW, MENU_ROW_GAP, MENU_ROW_PAD,
    MENU_TICK, MENU_TICK_ROOM, MENU_WIDTH, colours,
};
use eframe::egui;

/// What a menu's row shows.
#[derive(Default)]
struct Row<'a> {
    /// Room for a tick before the words, and whether it is there.
    ticked: Option<bool>,
    /// What stands at its other end, quieter.
    end: &'a str,
    /// Whether it opens another menu beside it.
    opens: bool,
    /// Lit though the pointer is elsewhere, as the row the arrow keys are at.
    lit: bool,
    /// Whether it stands in a list of what was found.
    found: bool,
    dimmed: bool,
    danger: bool,
}

/// One row of a menu, across all of it, with nothing under it.
fn row(ui: &mut egui::Ui, words: &str, look: &Row<'_>) -> egui::Response {
    // Rows stand on one another, and their corners run beside the menu's.
    ui.spacing_mut().item_spacing.y = 0.0;
    let font = egui::TextStyle::Button.resolve(ui.style());
    // The kind of a found thing is smaller than the keys of an item.
    let end_font = if look.found {
        super::caption_font()
    } else {
        font.clone()
    };
    let ticks = if look.ticked.is_some() {
        MENU_TICK_ROOM + MENU_ROW_GAP
    } else {
        0.0
    };
    let end = if look.end.is_empty() && !look.opens {
        0.0
    } else {
        super::text_width(ui, look.end, &end_font).max(MENU_TICK) + 2.0 * MENU_ROW_GAP
    };
    let wide = 2.0 * MENU_ROW_PAD + ticks + super::text_width(ui, words, &font) + end;
    let size = egui::vec2(across(ui, wide), MENU_ROW);
    let response = ui.allocate_response(size, egui::Sense::click());
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return response;
    }
    if look.lit || response.hovered() {
        super::chosen_mark(ui.painter(), rect);
    }
    let ink = |colour: egui::Color32| {
        if look.dimmed {
            colour.gamma_multiply(FAINT)
        } else {
            colour
        }
    };
    let inside = rect.shrink2(egui::vec2(MENU_ROW_PAD, 0.0));
    if look.ticked == Some(true) {
        let at = inside.left_center() + egui::vec2(MENU_TICK / 2.0, 0.0);
        let at = egui::Rect::from_center_size(at, egui::Vec2::splat(MENU_TICK));
        crate::icons::paint_in(ui.painter(), at, "check", ink(colours::text()));
    }
    let start = inside.left_center() + egui::vec2(ticks, 0.0);
    let colour = if look.danger {
        colours::danger()
    } else {
        colours::text()
    };
    let left = egui::Align2::LEFT_CENTER;
    ui.painter().text(start, left, words, font, ink(colour));
    let quiet = ink(if look.lit {
        colours::text()
    } else {
        colours::quiet()
    });
    if look.opens {
        let at = inside.right_center() - egui::vec2(MENU_TICK / 2.0, 0.0);
        super::small_chevron(ui.painter(), at, egui::vec2(1.0, 0.0), MENU_TICK, quiet);
    } else {
        let right = egui::Align2::RIGHT_CENTER;
        ui.painter()
            .text(inside.right_center(), right, look.end, end_font, quiet);
    }
    response
}

/// An item in a menu: its words, and on the right, quieter, the keys that do the same. Dimmed
/// and inert while it cannot act, so people can still see it is there.
pub(crate) fn menu_item(
    ui: &mut egui::Ui,
    enabled: bool,
    word: impl AsRef<str>,
    keys: Option<&str>,
) -> egui::Response {
    let word = word.as_ref();
    least_width(ui);
    let look = Row {
        end: keys.unwrap_or_default(),
        dimmed: !enabled,
        ..Row::default()
    };
    let response = inert(ui, enabled, |ui| row(ui, word, &look));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, enabled, word));
    response
}

/// [`menu_item`], lit when it is the one the arrow keys or a held button are at.
pub(crate) fn menu_item_lit(
    ui: &mut egui::Ui,
    lit: bool,
    word: &str,
    keys: &str,
) -> egui::Response {
    let look = Row {
        end: keys,
        lit,
        ..Row::default()
    };
    let response = row(ui, word, &look);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, true, lit, word));
    response
}

/// A menu that stands at `at` in the window rather than at a button, as wide as an object's menu
/// and kept inside the window. Returns where it stands.
pub(crate) fn menu_at(
    ctx: &egui::Context,
    id: egui::Id,
    at: egui::Pos2,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Rect {
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(at + super::OBJECT_MENU_AT)
        .constrain_to(ctx.content_rect().shrink(super::GAP))
        .show(ctx, |ui| {
            let frame = super::popup_frame(ui);
            let inside = super::OBJECT_MENU - frame.total_margin().sum().x;
            frame.show(ui, |ui| {
                ui.set_width(inside);
                add(ui);
            });
        })
        .response
        .rect
}

/// An item that destroys something, such as Delete Layer: its words in red, so that it never
/// reads as the safe choice (Apple's guidelines; owner, 23 November 2026).
pub(crate) fn menu_danger(ui: &mut egui::Ui, word: impl AsRef<str>) -> egui::Response {
    let word = word.as_ref();
    least_width(ui);
    let look = Row {
        danger: true,
        ..Row::default()
    };
    let response = row(ui, word, &look);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, word));
    response
}

/// One of several choices in a menu, ticked when it is the one `chosen`.
pub(crate) fn menu_choice(ui: &mut egui::Ui, chosen: bool, word: &str) -> egui::Response {
    least_width(ui);
    choice(ui, chosen, word)
}

/// One item in a dropdown's list, ticked when it is the one chosen.
pub(crate) fn choice(ui: &mut egui::Ui, chosen: bool, word: impl AsRef<str>) -> egui::Response {
    let word = word.as_ref();
    let look = Row {
        ticked: Some(chosen),
        ..Row::default()
    };
    let response = row(ui, word, &look);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItemRadio, true, chosen, word));
    response
}

/// One item in a dropdown's list that sets `current` to `value` when clicked, ticked while it is
/// the one set.
pub(crate) fn pick<T: PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    value: T,
    word: impl AsRef<str>,
) -> egui::Response {
    let mut response = choice(ui, *current == value, word);
    if response.clicked() && *current != value {
        *current = value;
        response.mark_changed();
    }
    response
}

/// A switch in a menu, ticked while it is `on`, greyed while it is not `enabled`.
pub(crate) fn menu_switch(
    ui: &mut egui::Ui,
    enabled: bool,
    on: &mut bool,
    word: impl AsRef<str>,
) -> egui::Response {
    let word = word.as_ref();
    let look = Row {
        ticked: Some(*on),
        dimmed: !enabled,
        ..Row::default()
    };
    let mut response = inert(ui, enabled, |ui| row(ui, word, &look));
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let now = *on;
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::MenuItemCheckBox, enabled, now, word)
    });
    response
}

/// A name in a list worked with the arrow keys, `lit` while they are at it, with `end` quieter
/// at its other end.
pub(crate) fn match_row(ui: &mut egui::Ui, lit: bool, name: &str, end: &str) -> egui::Response {
    let look = Row {
        lit,
        end,
        found: true,
        ..Row::default()
    };
    let response = row(ui, name, &look);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, lit, name));
    response
}

/// An item that opens another menu beside this one.
pub(crate) fn submenu<R>(
    ui: &mut egui::Ui,
    word: impl AsRef<str>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let word = word.as_ref();
    least_width(ui);
    let look = Row {
        opens: true,
        ..Row::default()
    };
    let response = row(ui, word, &look);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, word));
    egui::containers::menu::SubMenu::new()
        .show(ui, &response, add)
        .map(|shown| shown.inner)
}

/// The line between two kinds of things in a menu.
pub(crate) fn menu_line(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let size = egui::vec2(across(ui, 0.0), 2.0 * MENU_LINE_ROOM + LINE);
    let rect = ui.allocate_response(size, egui::Sense::hover()).rect;
    ui.painter().hline(
        rect.shrink2(egui::vec2(MENU_LINE_SIDE, 0.0)).x_range(),
        rect.center().y,
        egui::Stroke::new(LINE, colours::edge()),
    );
}

/// What a part of a menu holds, or a word on it, quieter than what can be chosen.
pub(crate) fn menu_heading(ui: &mut egui::Ui, words: &str) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let wide = super::text_width(ui, words, &font) + 2.0 * MENU_ROW_PAD;
    let size = egui::vec2(wide, MENU_ROW);
    let rect = ui.allocate_response(size, egui::Sense::hover()).rect;
    let at = rect.left_center() + egui::vec2(MENU_ROW_PAD, 0.0);
    let left = egui::Align2::LEFT_CENTER;
    ui.painter().text(at, left, words, font, colours::quiet());
}

/// How wide a row is that needs `wide`: the menu's whole width, once that is known.
fn across(ui: &egui::Ui, wide: f32) -> f32 {
    if ui.is_sizing_pass() {
        wide
    } else {
        ui.available_width().max(wide)
    }
}

/// The triangle at the end of a dropdown, pointing at the list it opens.
pub(crate) fn drop_mark(painter: &egui::Painter, centre: egui::Pos2, colour: egui::Color32) {
    let half = super::DROP_MARK / 2.0;
    let points = vec![
        centre - half,
        centre + egui::vec2(half.x, -half.y),
        centre + egui::vec2(0.0, half.y) * DOWN,
    ];
    painter.add(egui::Shape::convex_polygon(
        points,
        colour,
        egui::Stroke::NONE,
    ));
}

/// Menus of items are as wide as one another.
fn least_width(ui: &mut egui::Ui) {
    ui.set_min_width(MENU_WIDTH.min(ui.available_width()));
}

/// What `add` draws, which answers to nothing unless `enabled`.
fn inert(
    ui: &mut egui::Ui,
    enabled: bool,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    if enabled {
        return add(ui);
    }
    // The row dims itself, so egui must not dim it once more.
    ui.scope(|ui| {
        ui.disable();
        ui.set_opacity(1.0);
        add(ui)
    })
    .inner
}
