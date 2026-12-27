//! The controls: on/off chips, option chips, tabs, the group tabs, the pill of
//! choices, dropdowns, the opener with its chevron, and icon buttons. Stock egui buttons, fields
//! and sliders are themed by [`super::apply`] and used as they are.

use super::{
    AID_PAD, CHIP_GAP, CHIP_RADIUS, CONTROL_PAD, CONTROL_RADIUS, LINE, MARK, PART_LINE, ROW,
    SEGMENT_INSET, SEGMENT_RADIUS, TAB_PAD, TOP_GAP, colours,
};
use eframe::egui;

/// A named on/off chip: filled when on (see [`super::on_shape`]), like a control
/// at rest when off.
/// Clicking it turns it over; the response says `changed` when it did.
pub(crate) fn toggle(
    ui: &mut egui::Ui,
    on: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let galley = text.into().into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let size = egui::vec2(galley.size().x + 2.0 * CONTROL_PAD, ROW);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    ui.painter().add(chip_shape(rect, *on, response.hovered()));
    pressed_wash_inside(ui, &response, rect, CHIP_RADIUS);
    let name = galley.text().to_owned();
    let corner = rect.center() - galley.size() / 2.0;
    let words = if *on {
        colours::on_text()
    } else {
        colours::text()
    };
    // The words may bring a colour of their own from the style, so it is replaced, not a fallback.
    ui.painter()
        .galley_with_override_text_color(corner, galley, words);
    let shown = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, shown, &name));
    response
}

/// A darker wash over a control while it is pressed, so every click is answered (Apple's
/// guidelines: custom buttons always have a pressed state).
fn pressed_wash(ui: &egui::Ui, response: &egui::Response, rect: egui::Rect) {
    pressed_wash_inside(ui, response, rect, CONTROL_RADIUS);
}

/// [`pressed_wash`] over a control with corners of `radius`.
fn pressed_wash_inside(ui: &egui::Ui, response: &egui::Response, rect: egui::Rect, radius: u8) {
    if response.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, radius, colours::press());
    }
}

/// A [`toggle`] that can only be changed while `enabled`, greyed out otherwise, for a choice that
/// only means something with another one on.
pub(crate) fn toggle_when(
    ui: &mut egui::Ui,
    enabled: bool,
    on: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    // Not in a place of its own, so that it wraps in a row like any other chip.
    ui.add_enabled(enabled, |ui: &mut egui::Ui| toggle(ui, on, text))
}

/// A chip's ground: filled when on; the hover or rest colour when off.
fn chip_shape(rect: egui::Rect, on: bool, hovered: bool) -> egui::Shape {
    match (on, hovered) {
        (true, _) => super::on_shape(rect),
        (false, false) => egui::Shape::rect_filled(rect, CHIP_RADIUS, colours::control()),
        (false, true) => egui::Shape::rect_filled(rect, CHIP_RADIUS, colours::hover()),
    }
}

/// A run of chips side by side, [`CHIP_GAP`] apart, wrapping when the row is full.
pub(crate) fn chip_row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = CHIP_GAP;
        add(ui)
    })
    .inner
}

/// A run of chips on one row that never wraps, `gap` apart, for a bar that fits them. Returns how
/// wide it is.
pub(crate) fn chip_line(ui: &mut egui::Ui, gap: f32, add: impl FnOnce(&mut egui::Ui)) -> f32 {
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        add(ui);
    });
    row.response.rect.width()
}

/// Controls on one row with nothing between them but what they bring.
pub(crate) fn close_line(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        add(ui);
    });
}

/// What a click on `opener`, in a bar low in the window, opens above it, `width` wide.
pub(crate) fn popup_above(opener: &egui::Response, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::menu(opener)
        .align(egui::RectAlign::TOP_START)
        .gap(super::MENU_GAP)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(width);
            super::scroll_list(ui, super::SHEET_TALLEST, add);
        });
}

/// What a click on `opener` opens under it, as wide as a menu.
pub(crate) fn popup_below(opener: &egui::Response, add: &mut dyn FnMut(&mut egui::Ui)) {
    egui::Popup::menu(opener)
        .gap(super::MENU_GAP)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(super::MENU_WIDTH);
            super::scroll_list(ui, super::SHEET_TALLEST, add);
        });
}

/// What `opener` opens above it when it was just `asked`; asking again, a
/// click elsewhere or Escape closes it.
pub(crate) fn popup_above_when(
    opener: &egui::Response,
    asked: bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    egui::Popup::from_response(opener)
        .open_memory(asked.then_some(egui::SetOpenCommand::Toggle))
        .align(egui::RectAlign::TOP_START)
        .gap(super::MENU_GAP)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(super::MENU_WIDTH);
            super::scroll_list(ui, super::SHEET_TALLEST, add);
        });
}

/// A tab among others: lit when it is the one showing.
pub(crate) fn tab(
    ui: &mut egui::Ui,
    showing: bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    chosen_label(ui, showing, text)
}

/// An item in a list, as the command matches: marked as chosen when `chosen`.
pub(crate) fn list_item(
    ui: &mut egui::Ui,
    chosen: bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    chosen_label(ui, chosen, text)
}

/// Words that can be chosen among others, as a tab or a list's item: marked as chosen when
/// `chosen`, washed under the pointer otherwise.
fn chosen_label(
    ui: &mut egui::Ui,
    chosen: bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let galley = text.into().into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let size = egui::vec2(galley.size().x + 2.0 * CONTROL_PAD, ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if chosen {
        super::chosen_mark(ui.painter(), rect);
    } else if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    pressed_wash(ui, &response, rect);
    let corner = egui::pos2(
        rect.min.x + CONTROL_PAD,
        rect.center().y - galley.size().y / 2.0,
    );
    let name = galley.text().to_owned();
    ui.painter().galley(corner, galley, colours::text());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chosen, &name));
    response
}

/// The left and right edges of the top bar's tabs, for names `widths` wide, [`TOP_GAP`] apart
/// from `left`.
pub(crate) fn tab_segments(widths: &[f32], mut left: f32) -> Vec<(f32, f32)> {
    widths
        .iter()
        .map(|w| {
            let right = left + w + 2.0 * TAB_PAD;
            let segment = (left, right);
            left = right + TOP_GAP;
            segment
        })
        .collect()
}

/// The mark at the end of a dropdown.
pub(super) fn drop_icon(
    ui: &egui::Ui,
    rect: egui::Rect,
    look: &egui::style::WidgetVisuals,
    _open: bool,
) {
    let at = rect.right_center() - egui::vec2(super::DROP_MARK.x / 2.0, 0.0);
    super::drop_mark(ui.painter(), at, look.text_color());
}

/// A dropdown showing `selected`, its list made by `add`, as wide as the stock one.
pub(crate) fn dropdown<R>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    selected: impl Into<egui::WidgetText>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .icon(drop_icon)
        .show_ui(ui, add)
}

/// A dropdown `width` wide, for short choices.
pub(crate) fn dropdown_sized<R>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    selected: impl Into<egui::WidgetText>,
    width: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .width(width)
        .icon(drop_icon)
        .show_ui(ui, add)
}

/// A control that opens something, filling the row: a quiet `prefix`, the `name` it shows, and
/// a chevron at its end, filled so it reads as a button (#471).
pub(crate) fn opener(ui: &mut egui::Ui, prefix: &str, name: &str) -> egui::Response {
    let mut label = egui::text::LayoutJob::default();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let small = egui::FontId::proportional(font.size - 2.0);
    let format = |font_id, color| egui::TextFormat {
        font_id,
        color,
        valign: egui::Align::Center,
        ..Default::default()
    };
    label.append(prefix, 0.0, format(small, colours::quiet()));
    label.append(name, 4.0, format(font.clone(), colours::text()));
    // Room at the end for the chevron, so it never sits on the words.
    label.append(" ", 14.0, format(font, colours::text()));
    let button = ui.add_sized(
        [ui.available_width(), ROW + 2.0],
        egui::Button::new(label).fill(colours::control()),
    );
    let at = egui::pos2(button.rect.max.x - 12.0, button.rect.center().y);
    super::chevron(ui.painter(), at, super::DOWN, colours::mark(MARK, false));
    button
}

/// A square button `size` across showing the icon `name`, centred on its ink, with a wash under
/// the pointer and the name on hover. Draws the name instead where there is no icon yet.
pub(crate) fn icon_button(ui: &mut egui::Ui, name: &str, size: f32, hint: &str) -> egui::Response {
    if !crate::icons::has(name) {
        return super::described(ui.button(name), || hint.to_owned().into());
    }
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::click());
    if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    pressed_wash(ui, &response, rect);
    crate::icons::paint(ui.painter(), rect.shrink(size * 0.15), name);
    // Named for screen readers by what it does, as its tooltip says.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    super::described(response, || hint.to_owned().into())
}

/// A button of a panel's toolbar: the icon `name`, faint while it can do nothing (not `ready`), on
/// a ground while it is `lit`, `hint` on hover.
pub(crate) fn tool_button(
    ui: &mut egui::Ui,
    name: &str,
    hint: &str,
    ready: bool,
    lit: bool,
) -> egui::Response {
    let size = egui::Vec2::splat(super::TOOL_BUTTON);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if lit {
        super::chosen_wash(ui.painter(), rect);
    } else if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    pressed_wash(ui, &response, rect);
    let ink = colours::text().gamma_multiply(if ready { 1.0 } else { 0.4 });
    let inside = rect.shrink((super::TOOL_BUTTON - super::TOOL_ICON) / 2.0);
    crate::icons::paint_in(ui.painter(), inside, name, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ready, hint));
    super::described(response, || hint.to_owned().into())
}

/// The search box at the top of a panel, as wide as it.
pub(crate) fn panel_search(ui: &mut egui::Ui, typed: &mut String, hint: &str) -> egui::Response {
    let size = egui::vec2(ui.available_width(), super::PANEL_SEARCH);
    let pad = egui::Margin::symmetric(super::PANEL_SEARCH_PAD as i8, 0);
    ui.add_sized(size, super::field(typed).hint_text(hint).margin(pad))
}

/// A small control drawn as a mark, such as a panel's hide or close: a clickable area at `rect`
/// with `mark` drawn in the quiet colour, firmer under the pointer. It shows only while
/// the pointer is `near` (over its panel), fading in, so resting panels stay quiet (Apple's
/// guidelines: controls appear when wanted), unless it is always `near`.
pub(crate) fn mark_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    about: super::Description,
    near: bool,
    mark: impl FnOnce(&egui::Painter, egui::Pos2, egui::Stroke),
) -> egui::Response {
    let id = ui.scope_id().with(id);
    let shown = super::fade(ui.ctx(), id.with("shown"), near);
    let response = ui.interact(rect, id, egui::Sense::click());
    if shown <= 0.0 {
        return response;
    }
    let response = super::described(response, || about);
    let stroke = colours::mark(MARK, response.hovered());
    let stroke = egui::Stroke::new(stroke.width, stroke.color.gamma_multiply(shown));
    mark(ui.painter(), rect.center(), stroke);
    response
}

/// Closely related choices side by side in one control, the chosen one marked: Apple's segmented
/// control, for the command groups and for settings such as Theme and Units. Returns the one
/// clicked, if another.
pub(crate) fn segmented(ui: &mut egui::Ui, names: &[String], chosen: usize) -> Option<usize> {
    let mut clicked = None;
    egui::Frame::new()
        .fill(colours::hover())
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(SEGMENT_INSET)
        .show(ui, |ui| {
            super::with_gap(ui, 0.0, |ui| {
                ui.horizontal(|ui| {
                    for (index, name) in names.iter().enumerate() {
                        let response = segment(ui, index == chosen, name);
                        if response.clicked() && index != chosen {
                            clicked = Some(index);
                        }
                    }
                });
            });
        });
    clicked
}

/// One segment of a [`segmented`] control.
fn segment(ui: &mut egui::Ui, chosen: bool, name: &str) -> egui::Response {
    let galley = super::galley(ui, name.to_owned(), super::small_font());
    let size = egui::vec2(galley.size().x + 2.0 * TAB_PAD, super::SEGMENT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if chosen {
        ui.painter()
            .rect_filled(rect, SEGMENT_RADIUS, colours::on());
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, SEGMENT_RADIUS, colours::control());
    }
    pressed_wash_inside(ui, &response, rect, SEGMENT_RADIUS);
    let at = rect.center() - galley.size() / 2.0;
    let words = if chosen {
        colours::on_text()
    } else {
        colours::text()
    };
    ui.painter()
        .galley_with_override_text_color(at, galley, words);
    let named = name.to_owned();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chosen, &named));
    response
}

/// A choice between two, as a segmented control: `words[0]` when `on` is false, `words[1]` when
/// true. Returns whether it changed.
pub(crate) fn either(ui: &mut egui::Ui, on: &mut bool, words: [String; 2]) -> bool {
    match segmented(ui, &words, usize::from(*on)) {
        Some(index) => {
            *on = index == 1;
            true
        }
        None => false,
    }
}

/// A short upright line between the parts of a bar, with room either side.
pub(crate) fn divider(ui: &mut egui::Ui) {
    let size = egui::vec2(PART_LINE.x, ROW);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let line = egui::Rect::from_center_size(rect.center(), PART_LINE);
    ui.painter()
        .vline(line.center().x, line.y_range(), colours::strong_line(LINE));
}

/// A drawing aid: a small chip, outlined and quiet while off, filled while on, with a chevron
/// after its name when it `opens` a list.
pub(crate) fn aid_chip(ui: &mut egui::Ui, on: bool, opens: bool, name: &str) -> egui::Response {
    let font = super::medium(super::CAPTION_FONT);
    let galley = super::galley(ui, name.to_owned(), font);
    let arrow = if opens {
        super::BAR_ICON_GAP * 2.0
    } else {
        0.0
    };
    let size = egui::vec2(galley.size().x.ceil() + 2.0 * AID_PAD + arrow, ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    ui.painter().add(aid_shape(rect, on, response.hovered()));
    pressed_wash_inside(ui, &response, rect, CHIP_RADIUS);
    let ink = if on {
        colours::on_text()
    } else {
        colours::quiet()
    };
    let at = egui::pos2(
        rect.min.x + AID_PAD,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter()
        .galley_with_override_text_color(at, galley, ink);
    if opens {
        let at = egui::pos2(rect.max.x - AID_PAD - arrow / 2.0 + LINE, rect.center().y);
        super::chevron(ui.painter(), at, super::DOWN, egui::Stroke::new(MARK, ink));
    }
    let role = if opens {
        egui::Role::ComboBox
    } else {
        egui::Role::CheckBox
    };
    response.widget_info(|| egui::WidgetInfo::selected(role, true, on, name));
    response
}

/// An aid's ground: filled when on; an outline when off, with a wash under the pointer.
fn aid_shape(rect: egui::Rect, on: bool, hovered: bool) -> egui::Shape {
    if on {
        return super::on_shape(rect);
    }
    let ground = if hovered {
        colours::control()
    } else {
        egui::Color32::TRANSPARENT
    };
    egui::epaint::RectShape::new(
        rect,
        CHIP_RADIUS,
        ground,
        egui::Stroke::new(LINE, colours::edge()),
        egui::StrokeKind::Inside,
    )
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_shows_on_in_the_accent_and_off_like_a_control() {
        // (Named when on was marked in the accent; a renamed test reads as a deleted one.)
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(40.0, ROW));
        // On: filled, never in the accent (owner, 22 December 2026).
        assert_eq!(chip_shape(rect, true, false), super::super::on_shape(rect));
        assert_ne!(colours::on(), crate::theme::ACCENT);
        let off = |fill| egui::Shape::rect_filled(rect, CHIP_RADIUS, fill);
        assert_eq!(chip_shape(rect, false, false), off(colours::control()));
        assert_eq!(chip_shape(rect, false, true), off(colours::hover()));
    }

    #[test]
    fn a_tab_tells_screen_readers_its_name_and_whether_it_is_chosen() {
        use egui::accesskit::Toggled;
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            chosen_label(ui, true, "General");
            chosen_label(ui, false, "About");
        });
        let update = output.platform_output.accesskit_update.take();
        output.drop_without_applying_deltas();
        let update = update.expect("accesskit is on");
        let tab = |name: &str| {
            update
                .nodes
                .iter()
                .map(|(_, node)| node)
                .find(|node| {
                    node.role() == egui::accesskit::Role::Tab && node.label() == Some(name)
                })
                .unwrap_or_else(|| panic!("no tab named {name}"))
        };
        assert_eq!(tab("General").toggled(), Some(Toggled::True));
        assert_eq!(tab("About").toggled(), Some(Toggled::False));
    }
}
