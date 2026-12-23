//! The controls: on/off chips, option chips, tabs, the group tabs, the pill of
//! choices, dropdowns, the opener with its chevron, and icon buttons. Stock egui buttons, fields
//! and sliders are themed by [`super::apply`] and used as they are.

use super::{
    CHIP_GAP, CHIP_RADIUS, CONTROL_PAD, CONTROL_RADIUS, LINE, MARK, PILL_INSET, PILL_PAD, ROW,
    SEGMENT_INSET, SEGMENT_RADIUS, colours,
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
    ui.add_enabled_ui(enabled, |ui| toggle(ui, on, text)).inner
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

/// A small button, for an answer a click gives, such as a command's
/// options.
pub(crate) fn option_chip(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    // Outlined and neutral: the accent marks only what is chosen (owner, 23 November 2026).
    ui.add(
        egui::Button::new(egui::RichText::new(text))
            .small()
            .corner_radius(CHIP_RADIUS)
            .fill(egui::Color32::TRANSPARENT)
            .stroke(egui::Stroke::new(LINE, colours::edge())),
    )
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

/// The left and right edges of each part of a pill, for names `widths` wide, side by side and
/// centred on `centre`.
pub(crate) fn pill_segments(widths: &[f32], centre: f32) -> Vec<(f32, f32)> {
    let total: f32 = widths.iter().map(|w| w + 2.0 * PILL_PAD.x).sum();
    let mut left = centre - total / 2.0;
    widths
        .iter()
        .map(|w| {
            let right = left + w + 2.0 * PILL_PAD.x;
            let segment = (left, right);
            left = right;
            segment
        })
        .collect()
}

/// Choices side by side in one pill centred in `rect`, the chosen one marked, in bold
/// (the owner's choice E, 21 November 2026, #481). Returns the one clicked.
pub(crate) fn pill(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    names: &[String],
    chosen: usize,
) -> Option<usize> {
    let font = super::bold_font();
    let galleys: Vec<_> = names
        .iter()
        .map(|name| super::galley(ui, name.clone(), font.clone()))
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x).collect();
    let segments = pill_segments(&widths, rect.center().x);
    let height = galleys.first().map_or(16.0, |g| g.size().y) + 2.0 * PILL_PAD.y;
    let row = |(left, right): (f32, f32)| {
        egui::Rect::from_min_max(
            egui::pos2(left, rect.center().y - height / 2.0),
            egui::pos2(right, rect.center().y + height / 2.0),
        )
    };
    let (Some(first), Some(last)) = (segments.first(), segments.last()) else {
        return None;
    };
    let painter = ui.painter().clone();
    painter.rect_filled(
        row((first.0, last.1)).expand(PILL_INSET),
        height / 2.0 + PILL_INSET,
        colours::window(),
    );
    let mut clicked = None;
    for (index, (segment, galley)) in segments.iter().zip(galleys).enumerate() {
        let cell = row(*segment);
        let hit = ui.interact(
            cell,
            ui.scope_id().with(("pill", index)),
            egui::Sense::click(),
        );
        if index == chosen {
            painter.rect_filled(cell, height / 2.0, colours::chosen_fill());
        } else if hit.hovered() {
            painter.rect_filled(cell, height / 2.0, colours::hover());
        }
        let colour = if index == chosen {
            colours::text()
        } else {
            colours::quiet()
        };
        painter.galley(cell.center() - galley.size() / 2.0, galley, colour);
        if hit.clicked() {
            clicked = Some(index);
        }
    }
    clicked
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
        .show_ui(ui, add)
}

/// One item in a dropdown's or a menu's list, lit when it is the one chosen.
pub(crate) fn choice(
    ui: &mut egui::Ui,
    chosen: bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    chosen_label(ui, chosen, text)
}

/// One item in a dropdown's list that sets `current` to `value` when clicked, marked as chosen
/// while it is the one set.
pub(crate) fn pick<T: PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    value: T,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let mut response = chosen_label(ui, *current == value, text);
    if response.clicked() && *current != value {
        *current = value;
        response.mark_changed();
    }
    response
}

/// A dropdown with its name beside it.
pub(crate) fn labelled_dropdown<R>(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    selected: impl Into<egui::WidgetText>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    egui::ComboBox::from_label(label)
        .selected_text(selected)
        .show_ui(ui, add)
}

/// A control that opens something, filling the row: a quiet `prefix`, the `name` it shows, and
/// a chevron at its end, filled and outlined so it reads as a button (#471).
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
        egui::Button::new(label)
            .fill(colours::control())
            .stroke(egui::Stroke::new(LINE, colours::edge())),
    );
    let at = egui::pos2(button.rect.max.x - 12.0, button.rect.center().y);
    super::chevron(ui.painter(), at, super::DOWN, colours::mark(MARK, false));
    button
}

/// A square button `size` across showing the icon `name`, centred on its ink, with a wash under
/// the pointer and the name on hover. Draws the name instead where there is no icon yet.
pub(crate) fn icon_button(ui: &mut egui::Ui, name: &str, size: f32, hint: &str) -> egui::Response {
    if !crate::icons::has(name) {
        return ui.button(name).on_hover_text(hint);
    }
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::click());
    if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    pressed_wash(ui, &response, rect);
    crate::icons::paint(ui.painter(), rect.shrink(size * 0.15), name);
    // Named for screen readers by what it does, as its tooltip says.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

/// A small control drawn as a mark, such as a panel's hide or close: a clickable area at `rect`
/// with `mark` drawn in the quiet colour, firmer under the pointer. It shows only while
/// the pointer is `near` (over its panel), fading in, so resting panels stay quiet (Apple's
/// guidelines: controls appear when wanted).
pub(crate) fn mark_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    hint: String,
    near: bool,
    mark: impl FnOnce(&egui::Painter, egui::Pos2, egui::Stroke),
) -> egui::Response {
    let id = ui.scope_id().with(id);
    let shown = super::fade(ui.ctx(), id.with("shown"), near);
    let response = ui.interact(rect, id, egui::Sense::click());
    if shown <= 0.0 {
        return response;
    }
    let response = response.on_hover_text(hint);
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
        .fill(colours::control())
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(SEGMENT_INSET)
        .show(ui, |ui| {
            super::with_gap(ui, super::TIGHT_GAP, |ui| {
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
    let galley = super::galley(
        ui,
        name.to_owned(),
        egui::TextStyle::Button.resolve(ui.style()),
    );
    let size = egui::vec2(
        galley.size().x + 2.0 * CONTROL_PAD,
        ROW - 2.0 * SEGMENT_INSET,
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if chosen {
        super::chosen_mark_inside(ui.painter(), rect, SEGMENT_RADIUS);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, SEGMENT_RADIUS, colours::hover());
    }
    pressed_wash_inside(ui, &response, rect, SEGMENT_RADIUS);
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, colours::text());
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

/// A thin upright line between groups of controls in a row, such as the command groups.
pub(crate) fn divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(13.0, ROW), egui::Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.shrink2(egui::vec2(0.0, 3.0)).y_range(),
        egui::Stroke::new(LINE, colours::edge()),
    );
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
