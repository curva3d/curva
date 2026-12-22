//! The parts of the Properties panel: a title, filled rows with a quiet name at the left and the
//! value at the right, plain rows for what is only told, the kinds of a selection, and the two
//! buttons at the foot.

use super::{
    CHIP_GAP, CONTROL_PAD, CONTROL_RADIUS, FIELD, FIELD_NAME, ITEM_GAP, LINE, ROW, ROW_COLOUR,
    ROW_GAP, colours,
};
use eframe::egui;

/// What the panel is about, with a quiet `note` at the row's end.
pub(crate) fn panel_title(ui: &mut egui::Ui, title: &str, note: &str) {
    let rect = whole_row(ui, ROW, egui::Sense::hover()).0;
    let noted = if note.is_empty() {
        0.0
    } else {
        value_text(ui, rect, note, colours::quiet()) + ITEM_GAP
    };
    let text = egui::RichText::new(title).font(super::title_bold());
    let room = rect.width() - 2.0 * CONTROL_PAD - noted;
    name_text(ui, rect, text.color(colours::text()), room);
}

/// The name of a group of rows, over them and level with their names.
pub(crate) fn field_group(ui: &mut egui::Ui, name: &str) {
    ui.add_space(CHIP_GAP);
    let rect = whole_row(ui, ROW, egui::Sense::hover()).0;
    let text = egui::RichText::new(name).font(super::name_font());
    let room = rect.width() - 2.0 * CONTROL_PAD;
    name_text(ui, rect, text.color(colours::text()), room);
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
        egui::pos2(rect.min.x + CONTROL_PAD + taken + ITEM_GAP, rect.min.y),
        egui::pos2(rect.max.x - CONTROL_PAD, rect.max.y),
    );
    let inwards = egui::Layout::right_to_left(egui::Align::Center);
    let place = egui::UiBuilder::new().max_rect(room).layout(inwards);
    let mut inside = ui.new_child(place.id_salt(name));
    bare_controls(&mut inside);
    add(&mut inside)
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
        rect.width() - 2.0 * CONTROL_PAD - taken - ITEM_GAP,
    );
}

/// Words to click, such as the kinds a selection holds, as chips that wrap; returns the one
/// clicked.
pub(crate) fn kind_chips(ui: &mut egui::Ui, kinds: &[String]) -> Option<usize> {
    let mut clicked = None;
    super::chip_row(ui, |ui| {
        for (index, kind) in kinds.iter().enumerate() {
            let chip = super::toggle(ui, &mut false, kind.as_str());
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
    let whole = whole_row(ui, FIELD, egui::Sense::hover()).0;
    let half = (whole.width() - CHIP_GAP) / 2.0;
    let mut clicked = None;
    for (index, name) in names.into_iter().enumerate() {
        let left = whole.min.x + index as f32 * (half + CHIP_GAP);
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
        let radius = super::round_ends(FIELD);
        ui.painter().rect_filled(place, radius, fill);
        if response.is_pointer_button_down_on() {
            ui.painter().rect_filled(place, radius, colours::press());
        }
        let font = egui::TextStyle::Button.resolve(ui.style());
        let middle = egui::Align2::CENTER_CENTER;
        ui.painter().text(place.center(), middle, name, font, words);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        crate::ui_checks::note_spot(ui.ctx(), ("foot", ["first", "second"][index]), place);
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
    colour_button(ui, colour, ROW_COLOUR)
}

/// A colour `size` big that opens a colour picker, outlined, so white shows on light glass and a
/// dark colour on dark. Returns whether it changed.
pub(super) fn colour_button(ui: &mut egui::Ui, colour: &mut [f32; 3], size: egui::Vec2) -> bool {
    let before = ui.spacing().interact_size;
    ui.spacing_mut().interact_size = size;
    let radius = egui::CornerRadius::same(super::SWATCH_RADIUS);
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.inactive.corner_radius = radius;
    widgets.hovered.corner_radius = radius;
    widgets.active.corner_radius = radius;
    widgets.open.corner_radius = radius;
    let well = ui.color_edit_button_rgb(colour);
    ui.spacing_mut().interact_size = before;
    let edge = colours::strong_line(super::LINE);
    let within = egui::StrokeKind::Inside;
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
    typed(ui, key, shown, egui::Align2::RIGHT_CENTER)
}

/// As [`typed_value`], from the left, as a name stands.
pub(crate) fn typed_name(ui: &mut egui::Ui, key: egui::Id, shown: &str) -> Option<String> {
    typed(ui, key, shown, egui::Align2::LEFT_CENTER)
}

fn typed(ui: &mut egui::Ui, key: egui::Id, shown: &str, align: egui::Align2) -> Option<String> {
    let held = ui.data(|data| data.get_temp::<String>(key));
    let mut text = held.unwrap_or_else(|| shown.to_owned());
    let field = value_field(&mut text).align(align);
    let mut shows = field.id(key.with("field")).show(ui);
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

/// A [`panel_title`] whose words are typed over: returns what was typed once done.
pub(crate) fn titled_field(
    ui: &mut egui::Ui,
    key: egui::Id,
    title: &str,
    note: &str,
) -> Option<String> {
    let rect = whole_row(ui, ROW, egui::Sense::hover()).0;
    let noted = value_text(ui, rect, note, colours::quiet()) + ITEM_GAP;
    let room = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + CONTROL_PAD, rect.min.y),
        egui::pos2(rect.max.x - CONTROL_PAD - noted, rect.max.y),
    );
    let from_left = egui::Layout::left_to_right(egui::Align::Center);
    let place = egui::UiBuilder::new().max_rect(room).layout(from_left);
    let mut inside = ui.new_child(place.id_salt(key));
    bare_controls(&mut inside);
    let body = egui::TextStyle::Body;
    let styles = &mut inside.style_mut().text_styles;
    styles.insert(body, super::title_bold());
    crate::ui_checks::note_spot(ui.ctx(), ("title", title), rect);
    typed_name(&mut inside, key, title)
}

/// A faint line across, between two parts of a panel.
pub(crate) fn rule(ui: &mut egui::Ui) {
    let rect = whole_row(ui, ROW_GAP, egui::Sense::hover()).0;
    let line = egui::Stroke::new(LINE, colours::edge());
    ui.painter().hline(rect.x_range(), rect.center().y, line);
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
    let at = egui::pos2(row.min.x + CONTROL_PAD, row.center().y - size.y / 2.0);
    ui.painter().galley(at, galley, colours::text());
    size.x
}

/// Draws a row's value at its right end; returns the width it took.
fn value_text(ui: &egui::Ui, row: egui::Rect, words: &str, colour: egui::Color32) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let at = egui::pos2(row.max.x - CONTROL_PAD, row.center().y);
    let middle = egui::Align2::RIGHT_CENTER;
    ui.painter().text(at, middle, words, font, colour).width()
}

/// Takes the ground and outline off the controls `ui` draws: the row they stand in has one.
pub(crate) fn bare_controls(ui: &mut egui::Ui) {
    ui.spacing_mut().combo_width = 0.0;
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
