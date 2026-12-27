//! Settings laid out as a form: a quiet label on the left and its control beside it, sections
//! with a More switch for their less used settings, sliders, colour wells and list rows with a
//! small swatch, as the Style panel uses them.

use super::{CONTROL_RADIUS, ITEM_GAP, LABEL_WIDTH, ROW, colours};
use eframe::egui;

/// One row of a form: `label` in the label column, then what `add` puts beside it.
pub(crate) fn form_row<R>(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.horizontal(|ui| {
        let text = egui::RichText::new(label.into()).color(colours::quiet());
        let left = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(egui::vec2(LABEL_WIDTH, ROW), left, |ui| {
            ui.set_width(LABEL_WIDTH);
            ui.add(egui::Label::new(text).truncate());
        });
        add(ui)
    })
    .inner
}

/// A section's heading with, on the right, a small switch to show or hide its other settings:
/// `more` is its words ("More (3)" or "Less"), or `None` for a section with nothing more.
/// Returns whether the switch was clicked.
pub(crate) fn section_with_more(
    ui: &mut egui::Ui,
    title: impl Into<String>,
    more: Option<String>,
) -> bool {
    ui.add_space(ITEM_GAP / 2.0);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title.into()).strong());
        let Some(words) = more else {
            return false;
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::Button::new(egui::RichText::new(words).color(colours::quiet())).frame(false),
            )
            .clicked()
        })
        .inner
    })
    .inner
}

/// A slider for `value` between the ends of `range`, its number shown with `suffix`. Returns
/// whether it changed; it changes while being dragged, not only when let go.
pub(crate) fn slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    suffix: &str,
) -> bool {
    ui.add(
        egui::Slider::new(value, range)
            .step_by(f64::from(step))
            .fixed_decimals(decimals(step))
            .suffix(suffix),
    )
    .changed()
}

/// A colour well: a small swatch of `colour` that opens a colour picker. Returns whether it
/// changed.
pub(crate) fn colour_well(ui: &mut egui::Ui, colour: &mut [u8; 3]) -> bool {
    ui.color_edit_button_srgb(colour).changed()
}

/// A row in a list marked as chosen when `chosen`, with a small swatch shading from `top` to
/// `bottom` before its words, as each style in the Style panel shows its background.
pub(crate) fn swatch_item(
    ui: &mut egui::Ui,
    chosen: bool,
    (top, bottom): ([u8; 3], [u8; 3]),
    text: impl Into<String>,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ROW + 2.0), egui::Sense::click());
    let painter = ui.painter();
    if chosen {
        super::chosen_mark(painter, rect);
    } else if response.hovered() {
        super::hover_wash(painter, rect);
    }
    let side = ROW - 6.0;
    let swatch = egui::Rect::from_min_size(
        egui::pos2(rect.min.x + 6.0, rect.center().y - side / 2.0),
        egui::vec2(side, side),
    );
    let colour = |[r, g, b]: [u8; 3]| egui::Color32::from_rgb(r, g, b);
    let (upper, lower) = swatch.split_top_bottom_at_fraction(0.5);
    let round = CONTROL_RADIUS / 2;
    painter.rect_filled(
        upper,
        egui::CornerRadius {
            nw: round,
            ne: round,
            sw: 0,
            se: 0,
        },
        colour(top),
    );
    painter.rect_filled(
        lower,
        egui::CornerRadius {
            nw: 0,
            ne: 0,
            sw: round,
            se: round,
        },
        colour(bottom),
    );
    painter.rect_stroke(
        swatch,
        round,
        colours::strong_line(super::LINE),
        egui::StrokeKind::Inside,
    );
    let text = text.into();
    let galley = super::galley(ui, text.clone(), egui::TextStyle::Body.resolve(ui.style()));
    let at = egui::pos2(swatch.max.x + 8.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, colours::text());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, &text));
    response
}

/// How many decimals a number changed in steps of `step` shows: none for whole steps.
fn decimals(step: f32) -> usize {
    match step {
        s if s >= 1.0 => 0,
        s if s >= 0.1 => 1,
        _ => 2,
    }
}
/// A field of one line to type in, its words in the middle of its height.
pub(crate) fn field(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).align(egui::Align2::LEFT_CENTER)
}

/// Gives a text field the keyboard for as long as it is shown. It asks only when the field hasn't
/// got it: egui restarts the system's text entry at each ask, so one in every frame kept Curva
/// drawing without a pause and left no turn for the mouse and the keys. The memory is asked, as
/// `Response::has_focus` is false for as long as the window itself is not in front.
pub(crate) fn keep_keys(field: &egui::Response) {
    if !field.ctx.memory(|memory| memory.has_focus(field.id)) {
        field.request_focus();
    }
}

/// The name a dialog asks for, whole across it: ready to type over from the start. Returns whether
/// Return was pressed.
pub(crate) fn name_field(ui: &mut egui::Ui, name: &mut String) -> bool {
    let id = ui.scope_id().with("name");
    let new = ui.memory(|memory| memory.focused()) != Some(id);
    let field = field(name).id(id).desired_width(f32::INFINITY);
    let mut shown = field.show(ui);
    let entered =
        shown.response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    if new && !entered {
        shown.response.request_focus();
        let end = egui::text::CCursor::new(name.chars().count());
        let all = egui::text::CCursorRange::two(egui::text::CCursor::default(), end);
        shown.state.cursor.set_char_range(Some(all));
        shown.state.store(ui.ctx(), id);
    }
    entered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_that_keeps_the_keyboard_does_not_restart_text_entry_in_every_frame() {
        // In front, and behind another window.
        for focused in [true, false] {
            let ctx = egui::Context::default();
            let mut words = String::new();
            let mut restarts = Vec::new();
            for _ in 0..4 {
                let input = egui::RawInput {
                    focused,
                    ..Default::default()
                };
                let output = ctx.run_ui(input, |ui| keep_keys(&ui.add(field(&mut words))));
                let ime = output.platform_output.ime.as_ref();
                restarts.push(ime.is_some_and(|ime| ime.should_interrupt_composition));
                output.drop_without_applying_deltas();
            }
            assert_eq!(restarts[2..], [false, false], "in front: {focused}");
        }
    }
}
