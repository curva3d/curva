//! The pieces of the row along the top: round buttons with an icon, words or both, the tabs with
//! the shape that slides to the chosen one, the file's name over its folder, and the list Search
//! opens. Each draws itself in the rectangle it is given; where they go is in `top_bar/places.rs`.

use super::{
    BAR_ICON, BAR_ICON_GAP, CHIP_RADIUS, LINE, MARK, MENU_GAP, MOST_SUGGESTIONS, OPENS_ROOM,
    PILL_PAD, ROW, SEARCH_WIDTH, SLIDE_TIME, UNSAVED_DOT, UNSAVED_ROOM, colours,
};
use crate::icons::panels::{PanelIcon, bar_icon};
use eframe::egui;

/// What a button in the row shows: an icon, words or both, and an arrow when it opens a menu.
#[derive(Clone, Copy, Default)]
pub(crate) struct BarFace<'a> {
    pub(crate) icon: Option<PanelIcon>,
    pub(crate) words: Option<&'a str>,
    /// Whether it opens a menu; the arrow shows only beside words.
    pub(crate) opens: bool,
    /// Whether something waits or works behind it: a small dot at its corner.
    pub(crate) dot: bool,
}

/// How wide a button showing `words`, or only an icon, is.
pub(crate) fn bar_button_width(ui: &egui::Ui, face: BarFace<'_>) -> f32 {
    let Some(words) = face.words else {
        return ROW;
    };
    let icon = face.icon.map_or(0.0, |_| BAR_ICON + BAR_ICON_GAP);
    let arrow = if face.opens { OPENS_ROOM } else { 0.0 };
    2.0 * PILL_PAD.x + icon + words_width(ui, words) + arrow
}

/// How wide `words` are in the row's text.
pub(crate) fn words_width(ui: &egui::Ui, words: &str) -> f32 {
    super::text_width(ui, words, &egui::TextStyle::Button.resolve(ui.style()))
}

/// A button in the row, round at its ends, that says what it does (`hint`) on hover.
pub(crate) fn bar_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: &str,
    face: BarFace<'_>,
    about: super::Description,
) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
    let ground = if response.hovered() {
        colours::hover()
    } else {
        colours::control()
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CHIP_RADIUS, ground);
    if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, CHIP_RADIUS, colours::press());
    }
    let icon_size = egui::Vec2::splat(BAR_ICON);
    if let Some(words) = face.words {
        let mut x = rect.min.x + PILL_PAD.x;
        if let Some(icon) = face.icon {
            let at = egui::pos2(x + BAR_ICON / 2.0, rect.center().y);
            let place = egui::Rect::from_center_size(at, icon_size);
            bar_icon(painter, place, icon, colours::text());
            x += BAR_ICON + BAR_ICON_GAP;
        }
        painter.text(
            egui::pos2(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            words,
            egui::TextStyle::Button.resolve(ui.style()),
            colours::text(),
        );
        if face.opens {
            let at = egui::pos2(rect.max.x - PILL_PAD.x - 2.0, rect.center().y);
            super::chevron(painter, at, super::DOWN, colours::mark(MARK, false));
        }
    } else if let Some(icon) = face.icon {
        let place = egui::Rect::from_center_size(rect.center(), icon_size);
        bar_icon(painter, place, icon, colours::text());
    }
    if face.dot {
        let at = rect.right_top() + egui::vec2(-UNSAVED_DOT, UNSAVED_DOT);
        painter.circle_filled(at, UNSAVED_DOT, colours::live());
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &about.name));
    if egui::Popup::is_any_open(ui.ctx()) {
        // What it does is said while choosing, not over the menu it opened.
        return response;
    }
    super::described(response, || about)
}

/// The menu a button in the row opens, just under the row.
pub(crate) fn bar_menu<R>(
    button: &egui::Response,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    egui::Popup::menu(button)
        .gap(MENU_GAP)
        .show(add)
        .map(|shown| shown.inner)
}

/// Buttons that show no ground until the pointer is over them, as a row of menus.
pub(crate) fn quiet_buttons(ui: &mut egui::Ui) {
    ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
}

/// Tabs side by side at `places`, the shape under the chosen one sliding from tab to tab.
/// Returns the one clicked.
pub(crate) fn bar_tabs(
    ui: &egui::Ui,
    places: &[egui::Rect],
    names: &[super::Description],
    chosen: usize,
) -> Option<usize> {
    let id = ui.scope_id().with("bar tabs");
    if let Some(at) = places.get(chosen) {
        let left = super::glide(ui.ctx(), id.with("left"), at.min.x, SLIDE_TIME);
        let right = super::glide(ui.ctx(), id.with("right"), at.max.x, SLIDE_TIME);
        let shape = egui::Rect::from_x_y_ranges(left..=right, at.y_range());
        ui.painter()
            .rect_filled(shape, CHIP_RADIUS, colours::chosen_fill());
    }
    let mut clicked = None;
    for (index, (place, about)) in places.iter().zip(names).enumerate() {
        let name = &about.name;
        let hit = ui.interact(*place, id.with(index), egui::Sense::click());
        if index != chosen && hit.hovered() {
            super::hover_wash_round(ui.painter(), *place);
        }
        ui.painter().text(
            place.center(),
            egui::Align2::CENTER_CENTER,
            name,
            egui::TextStyle::Button.resolve(ui.style()),
            colours::text(),
        );
        let lit = index == chosen;
        hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, lit, name));
        let hit = super::described(hit, || about.clone());
        if hit.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

/// How wide a file's `name` is, with room for the dot before it.
pub(crate) fn file_name_width(ui: &egui::Ui, name: &str) -> f32 {
    super::text_width(ui, name, &super::name_font()) + 2.0 * UNSAVED_ROOM
}

/// A file's name with its folder under it, quieter and smaller, both centred in `rect`; a dot
/// before the name when it has `changes` not saved. A name too long is cut with an ellipsis.
/// `glow` (0 to 1) lights it, as after copying its path.
pub(crate) fn name_over_folder(
    ui: &egui::Ui,
    rect: egui::Rect,
    (name, folder): (&str, Option<&str>),
    changes: bool,
    glow: Option<f32>,
) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with("file"), egui::Sense::click());
    let painter = ui.painter_at(rect);
    if response.hovered() {
        super::hover_wash_round(&painter, rect);
    }
    if let Some(strength) = glow {
        super::glow_outline(&painter, rect.shrink(LINE), strength);
    }
    let words = egui::WidgetText::from(egui::RichText::new(name).font(super::name_font()));
    let room = (rect.width() - 2.0 * UNSAVED_ROOM).max(0.0);
    let galley = words.into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        room,
        egui::TextStyle::Body,
    );
    // Without a folder the name stands in the middle of the row.
    let folder_font = super::caption_font();
    let (name_y, folder_y) = if folder.is_some() {
        let above = galley.size().y;
        let both = above + ui.fonts_mut(|fonts| fonts.row_height(&folder_font));
        let top = rect.center().y - both / 2.0;
        (top + above / 2.0, top + (above + both) / 2.0)
    } else {
        (rect.center().y, rect.center().y)
    };
    let at = egui::pos2(rect.center().x, name_y) - galley.size() / 2.0;
    if changes {
        let dot = egui::pos2(at.x - UNSAVED_ROOM / 2.0 - LINE, name_y);
        painter.circle_filled(dot, UNSAVED_DOT, colours::text());
    }
    painter.galley(at, galley, colours::text());
    if let Some(folder) = folder {
        painter.text(
            egui::pos2(rect.center().x, folder_y),
            egui::Align2::CENTER_CENTER,
            folder,
            folder_font,
            colours::quiet(),
        );
    }
    let said = name.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &said));
    response
}

/// The box Search is typed in, round at its ends, in `rect`.
pub(crate) fn search_field(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    typed: &mut String,
    hint: &str,
) -> egui::Response {
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let round = &mut inner.visuals_mut().widgets;
    for look in [&mut round.inactive, &mut round.hovered, &mut round.active] {
        look.corner_radius = CHIP_RADIUS.into();
    }
    inner.add_sized(
        rect.size(),
        super::field(typed)
            .id(id)
            .hint_text(hint)
            .margin(egui::Margin::symmetric(PILL_PAD.x as i8, 0)),
    )
}

/// What opens under Search, its right top corner at `at`, [`SEARCH_WIDTH`] wide inside.
pub(crate) fn search_popup<R>(
    ctx: &egui::Context,
    at: egui::Pos2,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Area::new(egui::Id::NULL.with("search list"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .pivot(egui::Align2::RIGHT_TOP)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| {
                    ui.set_width(SEARCH_WIDTH);
                    add(ui)
                })
                .inner
        })
}

/// The names found, one per row with its keys at the end, the one at `highlight` marked and,
/// with `follow`, scrolled to. Returns the one clicked.
pub(crate) fn found_list(
    ui: &mut egui::Ui,
    rows: &[super::Description],
    highlight: usize,
    follow: bool,
) -> Option<usize> {
    let mut clicked = None;
    let row = ROW + ui.spacing().item_spacing.y;
    super::scroll_list(ui, row * MOST_SUGGESTIONS, |ui| {
        for (index, about) in rows.iter().enumerate() {
            let (name, keys) = (&about.name, &about.keys);
            let size = egui::vec2(ui.available_width(), ROW);
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            if index == highlight {
                super::chosen_mark(ui.painter(), rect);
            } else if response.hovered() {
                super::hover_wash(ui.painter(), rect);
            }
            let inside = rect.shrink2(egui::vec2(super::CONTROL_PAD, 0.0));
            ui.painter().text(
                inside.left_center(),
                egui::Align2::LEFT_CENTER,
                name,
                egui::TextStyle::Button.resolve(ui.style()),
                colours::text(),
            );
            ui.painter().text(
                inside.right_center(),
                egui::Align2::RIGHT_CENTER,
                keys,
                super::small_font(),
                colours::quiet(),
            );
            let lit = index == highlight;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, lit, name)
            });
            if follow && lit {
                response.scroll_to_me(None);
            }
            let response = super::described_beside(response, || about.clone());
            if response.clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
}
