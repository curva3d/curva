//! The parts of the Properties panel: a title, filled rows with a quiet name at the left and the
//! value at the right, plain rows for what is only told, the kinds of a selection, and the two
//! buttons at the foot.

use super::{
    CHIP_GAP, CONTROL_RADIUS, FIELD, FIELD_NAME, FIELD_PAD, ITEM_GAP, ROW, ROW_COLOUR, TITLE_FIELD,
    colours,
};
use eframe::egui;

/// What the panel is about, with a quiet `note` at the row's end.
pub(crate) fn panel_title(ui: &mut egui::Ui, title: &str, note: &str) {
    let rect = whole_row(ui, TITLE_FIELD, egui::Sense::hover()).0;
    let noted = if note.is_empty() {
        0.0
    } else {
        value_text(ui, rect, note, colours::quiet()) + ITEM_GAP
    };
    let text = egui::RichText::new(title).font(super::title_bold());
    let room = rect.width() - 2.0 * FIELD_PAD - noted;
    name_text(ui, rect, text.color(colours::text()), room);
}

/// The name of a group of rows, over them and level with their names.
pub(crate) fn field_group(ui: &mut egui::Ui, name: &str) {
    ui.add_space(CHIP_GAP);
    let rect = whole_row(ui, ROW, egui::Sense::hover()).0;
    let text = egui::RichText::new(name).font(super::group_font());
    let room = rect.width() - 2.0 * FIELD_PAD;
    name_text(ui, rect, text.color(colours::quiet()), room);
}

/// [`field_group`] over [`linked_row`]s, with a quiet `note` on what they are for at its end.
pub(crate) fn linked_group(ui: &mut egui::Ui, name: &str, note: &str) {
    ui.add_space(ITEM_GAP);
    ui.spacing_mut().item_spacing.y = 0.0;
    let rect = whole_row(ui, super::LINKED_NAME, egui::Sense::hover()).0;
    let noted = end_note(ui, rect, note) + ITEM_GAP;
    let text = egui::RichText::new(name).font(super::group_font());
    let room = rect.width() - 2.0 * FIELD_PAD - noted;
    name_text(ui, rect, text.color(colours::quiet()), room);
}

/// An object another one is made from or used by: its `icon`, its name, and at the row's end,
/// quieter, what it is to it. It answers the pointer when it `goes` somewhere; `faint` when it is
/// no longer in the model.
pub(crate) fn linked_row(
    ui: &mut egui::Ui,
    icon: &str,
    name: &str,
    role: &str,
    (goes, faint): (bool, bool),
) -> egui::Response {
    let sense = if goes {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = whole_row(ui, ROW, sense);
    if goes && response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    let ink = if faint {
        colours::quiet()
    } else {
        colours::text()
    };
    let at = rect.left_center() + egui::vec2(FIELD_PAD + super::LINKED_ICON / 2.0, 0.0);
    let place = egui::Rect::from_center_size(at, egui::Vec2::splat(super::LINKED_ICON));
    crate::icons::paint_in(ui.painter(), place, icon, ink);
    let noted = end_note(ui, rect, role) + ITEM_GAP;
    let words = rect.with_min_x(place.max.x + ITEM_GAP - FIELD_PAD);
    let room = words.width() - 2.0 * FIELD_PAD - noted;
    name_text(ui, words, egui::RichText::new(name).color(ink), room);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, goes, name));
    response
}

/// Small quiet words at a row's right end; returns the width they took.
fn end_note(ui: &egui::Ui, row: egui::Rect, words: &str) -> f32 {
    let at = egui::pos2(row.max.x - FIELD_PAD, row.center().y);
    let middle = egui::Align2::RIGHT_CENTER;
    let font = super::caption_font();
    ui.painter()
        .text(at, middle, words, font, colours::quiet())
        .width()
}

/// [`field_group`] with rows that can be folded away: `more` at its right says what a click on the
/// row does, "More (3)" or "Less". Returns whether it was clicked.
pub(crate) fn field_group_with_more(ui: &mut egui::Ui, name: &str, more: &str) -> bool {
    ui.add_space(CHIP_GAP);
    let (rect, row) = whole_row(ui, ROW, egui::Sense::click());
    let text = egui::RichText::new(name).font(super::name_font());
    let room = rect.width() / 2.0 - FIELD_PAD;
    name_text(ui, rect, text.color(colours::quiet()), room);
    let colour = if row.hovered() || row.has_focus() {
        colours::text()
    } else {
        colours::quiet()
    };
    ui.painter().text(
        egui::pos2(rect.max.x - FIELD_PAD, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        more,
        super::caption_font(),
        colour,
    );
    let says = format!("{name}, {more}");
    row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &says));
    row.clicked()
}

/// One row to change: `name` at the left and, at the right, what `add` puts there from the right
/// edge inwards. Its controls show their value alone, with no ground of their own.
pub(crate) fn field_row<R>(
    ui: &mut egui::Ui,
    name: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let rect = whole_row(ui, FIELD, egui::Sense::hover()).0;
    ui.painter()
        .rect_filled(rect, CONTROL_RADIUS, colours::control());
    let text = egui::RichText::new(name).color(colours::quiet());
    let taken = name_text(ui, rect, text, rect.width() * FIELD_NAME);
    let room = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + FIELD_PAD + taken + ITEM_GAP, rect.min.y),
        egui::pos2(rect.max.x - FIELD_PAD, rect.max.y),
    );
    let inwards = egui::Layout::right_to_left(egui::Align::Center);
    let place = egui::UiBuilder::new().max_rect(room).layout(inwards);
    let mut inside = ui.new_child(place.id_salt(name));
    bare_controls(&mut inside);
    add(&mut inside)
}

/// What was done in a [`named_row`].
pub(crate) struct Named {
    /// The ring at its start, if it has one.
    pub(crate) ring: Option<egui::Response>,
    /// The name typed over the one it had.
    pub(crate) renamed: Option<String>,
}

/// The row of one thing in a list that has a name to type over, such as a level or a block: a
/// ring that says whether it is the current one, with what the ring does, if the list has such;
/// the name; and what `add` puts at the right, from the edge inwards.
pub(crate) fn named_row(
    ui: &mut egui::Ui,
    key: egui::Id,
    ring: Option<(bool, &str)>,
    name: &str,
    add: impl FnOnce(&mut egui::Ui),
) -> Named {
    let rect = whole_row(ui, FIELD, egui::Sense::hover()).0;
    ui.painter()
        .rect_filled(rect, CONTROL_RADIUS, colours::control());
    let room = rect.shrink2(egui::vec2(FIELD_PAD, 0.0));
    let inwards = egui::Layout::right_to_left(egui::Align::Center);
    let place = egui::UiBuilder::new().max_rect(room).layout(inwards);
    let mut inside = ui.new_child(place.id_salt(key));
    bare_controls(&mut inside);
    add(&mut inside);
    inside
        .with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let ring = ring.map(|(current, about)| super::current_ring(ui, current, about));
            let renamed = typed(ui, key, name, name_words).filter(|name| !name.is_empty());
            Named { ring, renamed }
        })
        .inner
}

/// A name to type over in a row, from its left.
fn name_words(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    super::field(text).desired_width(f32::INFINITY)
}

/// A row that is one of two things, saying which: a click anywhere on it turns it over. Returns
/// whether it did.
pub(crate) fn switch_row(
    ui: &mut egui::Ui,
    name: &str,
    on: &mut bool,
    [no, yes]: [&str; 2],
) -> bool {
    let (rect, response) = whole_row(ui, FIELD, egui::Sense::click());
    let clicked = response.clicked();
    if clicked {
        *on = !*on;
    }
    let fill = if response.hovered() {
        colours::hover()
    } else {
        colours::control()
    };
    ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
    let text = egui::RichText::new(name).color(colours::quiet());
    name_text(ui, rect, text, rect.width() * FIELD_NAME);
    value_text(ui, rect, if *on { yes } else { no }, colours::text());
    let now = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, now, name));
    clicked
}

/// A row that asks for something when clicked, showing the `value` it has now.
pub(crate) fn asking_row(ui: &mut egui::Ui, name: &str, value: &str) -> egui::Response {
    let (rect, response) = whole_row(ui, FIELD, egui::Sense::click());
    let fill = if response.hovered() {
        colours::hover()
    } else {
        colours::control()
    };
    ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
    let text = egui::RichText::new(name).color(colours::quiet());
    name_text(ui, rect, text, rect.width() * FIELD_NAME);
    value_text(ui, rect, value, colours::text());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response
}

/// One row that only tells: `name` and its `value`, with no ground, so it does not look like
/// something to change.
pub(crate) fn fact_row(ui: &mut egui::Ui, name: &str, value: &str) {
    let rect = whole_row(ui, FIELD, egui::Sense::hover()).0;
    let taken = value_text(ui, rect, value, colours::text());
    let text = egui::RichText::new(name).color(colours::quiet());
    name_text(
        ui,
        rect,
        text,
        rect.width() - 2.0 * FIELD_PAD - taken - ITEM_GAP,
    );
}

/// Words to click, such as the kinds a selection holds, as chips that wrap; returns the one
/// clicked.
pub(crate) fn kind_chips(ui: &mut egui::Ui, kinds: &[String]) -> Option<usize> {
    let mut clicked = None;
    super::chip_row(ui, |ui| {
        for (index, kind) in kinds.iter().enumerate() {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let wide = super::text_width(ui, kind, &font) + 2.0 * super::KIND_PAD;
            let chip = ui.allocate_response(egui::vec2(wide, ROW), egui::Sense::click());
            let painter = ui.painter();
            painter.rect_filled(chip.rect, super::CHIP_RADIUS, colours::hover());
            let middle = egui::Align2::CENTER_CENTER;
            painter.text(chip.rect.center(), middle, kind, font, colours::text());
            chip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, kind));
            crate::ui_checks::note_spot(ui.ctx(), ("kind", kind), chip.rect);
            if chip.clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
}

/// The two buttons at the panel's foot, half its width each, the second filled when it is `firm`,
/// the answer most likely wanted. Returns the one clicked.
pub(crate) fn foot_buttons(ui: &mut egui::Ui, names: [&str; 2], firm: bool) -> Option<usize> {
    ui.add_space(ITEM_GAP);
    let whole = whole_row(ui, super::FOOT_BUTTON, egui::Sense::hover()).0;
    let half = (whole.width() - super::FOOT_GAP) / 2.0;
    let mut clicked = None;
    for (index, name) in names.into_iter().enumerate() {
        let left = whole.min.x + index as f32 * (half + super::FOOT_GAP);
        let place = egui::Rect::from_min_size(
            egui::pos2(left, whole.min.y),
            egui::vec2(half, whole.height()),
        );
        let id = ui.scope_id().with(("foot", index));
        let response = ui.interact(place, id, egui::Sense::click());
        let filled = firm && index == 1;
        let (fill, words) = match (filled, response.hovered()) {
            (true, _) => (colours::on(), colours::on_text()),
            (false, true) => (colours::hover(), colours::text()),
            (false, false) => (colours::control(), colours::text()),
        };
        let radius = super::round_ends(super::FOOT_BUTTON);
        ui.painter().rect_filled(place, radius, fill);
        if response.is_pointer_button_down_on() {
            ui.painter().rect_filled(place, radius, colours::press());
        }
        let font = egui::TextStyle::Button.resolve(ui.style());
        let middle = egui::Align2::CENTER_CENTER;
        ui.painter().text(place.center(), middle, name, font, words);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        crate::ui_checks::note_spot(ui.ctx(), ("foot", ["first", "second"][index]), place);
        crate::ui_checks::note_spot(ui.ctx(), ("foot named", name), place);
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

/// A number to drag or type in, no wider than what it shows, with no more decimals than it needs.
/// `None` shows `varies` until one is typed. Several objects' numbers cannot be dragged together,
/// having no one place to start from.
pub(crate) fn number_or(number: &mut f64, known: bool, varies: String) -> egui::DragValue<'_> {
    if known {
        return egui::DragValue::new(number).max_decimals(3);
    }
    *number = f64::INFINITY;
    egui::DragValue::new(number)
        .speed(0.0)
        .clamp_existing_to_range(false)
        .custom_formatter(move |shown, _| {
            if shown.is_finite() {
                shown.to_string()
            } else {
                varies.clone()
            }
        })
}

/// A colour in a row, that opens a colour picker. Returns whether it changed.
pub(crate) fn row_colour(ui: &mut egui::Ui, colour: &mut [f32; 3]) -> bool {
    colour_button(ui, colour, ROW_COLOUR, super::SWATCH_RADIUS)
}

/// A colour `size` big, its corners of `radius`, that opens a colour picker, outlined, so white
/// shows on a light panel and a dark colour on a dark one. Returns whether it changed.
pub(super) fn colour_button(
    ui: &mut egui::Ui,
    colour: &mut [f32; 3],
    size: egui::Vec2,
    radius: u8,
) -> bool {
    let before = ui.spacing().interact_size;
    ui.spacing_mut().interact_size = size;
    let radius = egui::CornerRadius::same(radius);
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.inactive.corner_radius = radius;
    widgets.hovered.corner_radius = radius;
    widgets.active.corner_radius = radius;
    widgets.open.corner_radius = radius;
    // Colours are kept as they show on screen.
    let mut shown = colour.map(|part| (part * 255.0).round() as u8);
    let well = ui.color_edit_button_srgb(&mut shown);
    if well.changed() {
        *colour = shown.map(|part| f32::from(part) / 255.0);
    }
    ui.spacing_mut().interact_size = before;
    let [r, g, b] = shown;
    let (edge, within) = (colours::strong_line(super::LINE), egui::StrokeKind::Inside);
    let fill = egui::Color32::from_rgb(r, g, b);
    ui.painter().rect_filled(well.rect, radius, fill);
    ui.painter().rect_stroke(well.rect, radius, edge, within);
    well.changed()
}

/// Words to type at the end of a row, against its right edge.
pub(crate) fn value_field(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    super::field(text)
        .align(egui::Align2::RIGHT_CENTER)
        .desired_width(f32::INFINITY)
}

/// A value to type over: what is typed waits until Enter or a click elsewhere, and is returned
/// once then, if it is another than `shown`. Escape leaves it as it was.
pub(crate) fn typed_value(ui: &mut egui::Ui, key: egui::Id, shown: &str) -> Option<String> {
    typed(ui, key, shown, value_field)
}

/// [`typed_value`] in a field of the caller's own making.
fn typed(
    ui: &mut egui::Ui,
    key: egui::Id,
    shown: &str,
    field: fn(&mut dyn egui::TextBuffer) -> egui::TextEdit<'_>,
) -> Option<String> {
    let held = ui.data(|data| data.get_temp::<String>(key));
    let mut text = held.unwrap_or_else(|| shown.to_owned());
    let mut shows = field(&mut text).id(key.with("field")).show(ui);
    choose_all_once(ui, key, &mut shows);
    let response = shows.response.response;
    // Asked of the memory: `has_focus` is false while another window is in front, and what was typed
    // is still there on coming back.
    if ui.memory(|memory| memory.has_focus(response.id)) {
        ui.data_mut(|data| data.insert_temp(key, text));
        return None;
    }
    ui.data_mut(|data| data.remove::<String>(key));
    let left = ui.input(|input| input.key_pressed(egui::Key::Escape));
    let done = response.lost_focus() && !left;
    (done && text.trim() != shown).then(|| text.trim().to_owned())
}

/// Chooses all a field holds when a click or Tab comes to it, so that typing replaces it; a part
/// dragged over stays chosen instead.
fn choose_all_once(ui: &egui::Ui, key: egui::Id, field: &mut egui::text_edit::TextEditOutput) {
    use egui::text::{CCursor, CCursorRange};
    let id = field.response.response.id;
    let (come, came) = (key.with("come to"), field.response.response.gained_focus());
    let waiting = came || ui.data(|data| data.get_temp(come).unwrap_or(false));
    let pressed = ui.input(|input| input.pointer.any_down());
    ui.data_mut(|data| data.insert_temp(come, waiting && pressed));
    let part = field
        .state
        .cursor
        .char_range()
        .is_some_and(|range| !range.is_empty());
    if waiting && !pressed && !part {
        let end = CCursor::new(field.galley.text().chars().count());
        let all = CCursorRange::two(CCursor::default(), end);
        field.state.cursor.set_char_range(Some(all));
        field.state.clone().store(ui.ctx(), id);
    }
}

/// A row across the panel, `height` tall.
fn whole_row(ui: &mut egui::Ui, height: f32, sense: egui::Sense) -> (egui::Rect, egui::Response) {
    ui.allocate_exact_size(egui::vec2(ui.available_width(), height), sense)
}

/// Draws a row's name, shortened with dots past `room`; returns the width it took.
fn name_text(ui: &egui::Ui, row: egui::Rect, text: egui::RichText, room: f32) -> f32 {
    crate::ui_checks::note_spot(ui.ctx(), ("field", text.text()), row);
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        room.max(0.0),
        egui::TextStyle::Body,
    );
    let size = galley.size();
    let at = egui::pos2(row.min.x + FIELD_PAD, row.center().y - size.y / 2.0);
    ui.painter().galley(at, galley, colours::text());
    size.x
}

/// Draws a row's value at its right end; returns the width it took.
fn value_text(ui: &egui::Ui, row: egui::Rect, words: &str, colour: egui::Color32) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let at = egui::pos2(row.max.x - FIELD_PAD, row.center().y);
    let middle = egui::Align2::RIGHT_CENTER;
    ui.painter().text(at, middle, words, font, colour).width()
}

/// Takes the ground and outline off the controls `ui` draws: the row they stand in has one.
pub(crate) fn bare_controls(ui: &mut egui::Ui) {
    ui.spacing_mut().combo_width = 0.0;
    ui.spacing_mut().icon_width = super::DROP_MARK.x;
    ui.spacing_mut().icon_spacing = super::DROP_MARK_GAP;
    // A short number would stand in the middle of a control as wide as a button.
    ui.spacing_mut().interact_size.x = 0.0;
    ui.spacing_mut().button_padding.x = 0.0;
    let visuals = ui.visuals_mut();
    visuals.text_edit_bg_color = Some(egui::Color32::TRANSPARENT);
    let widgets = &mut visuals.widgets;
    for widget in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.weak_bg_fill = egui::Color32::TRANSPARENT;
        widget.bg_fill = egui::Color32::TRANSPARENT;
        widget.bg_stroke = egui::Stroke::NONE;
        widget.expansion = 0.0;
    }
}
