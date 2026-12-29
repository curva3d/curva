//! How the command line looks: a past line, the row being typed in and its buttons, and where a
//! command's options go.

use super::{
    CHIP_RADIUS, ITEM_GAP, MARK, OPTION_HEIGHT, OPTION_PAD, OPTION_ROW, PAST_LINE, PAST_TEXT_AT,
    SLIDE_TIME, colours,
};
use eframe::egui;

/// One past line, as it is shown.
#[derive(Clone, Copy, Default)]
pub(crate) struct PastLook<'a> {
    /// The command, or what it asked; empty for a line that is one text.
    pub(crate) head: &'a str,
    pub(crate) text: &'a str,
    /// The newest line stands out from the older ones.
    pub(crate) newest: bool,
    pub(crate) error: bool,
    /// Whether a click does something.
    pub(crate) acts: bool,
    /// How strongly it still glows, just after it came (1 to 0).
    pub(crate) glow: f32,
}

/// A past line in `rect`: the command, then what it made in a column of its own, cut short with
/// dots at the end when it is too long.
pub(crate) fn past_line(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: usize,
    look: PastLook<'_>,
) -> egui::Response {
    let id = ui.scope_id().with(("past line", id));
    let sense = if look.acts {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let response = ui.interact(rect.intersect(ui.clip_rect()), id, sense);
    let lit = look.newest || (look.acts && response.hovered());
    let ink = match (look.error, lit) {
        (true, _) => colours::danger(),
        (false, true) => colours::text(),
        (false, false) => colours::quiet(),
    };
    let ink = colours::mix(ink, colours::quiet(), look.glow);
    let text_at = rect.min.x + PAST_TEXT_AT;
    let column = |words: &str, from: f32, to: f32| {
        let font = if from < text_at && !look.head.is_empty() {
            super::medium(super::SMALL_FONT)
        } else {
            super::small_font()
        };
        let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), font, ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((to - from).max(0.0));
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
        let at = egui::pos2(from, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley.clone(), ink);
        galley.elided
    };
    let cut = if look.head.is_empty() {
        column(look.text, rect.min.x, rect.max.x)
    } else {
        // A question longer than its column has the whole line when there is nothing beside it.
        let head_to = if look.text.is_empty() {
            rect.max.x
        } else {
            text_at - ITEM_GAP
        };
        let head = column(look.head, rect.min.x, head_to);
        column(look.text, text_at, rect.max.x) || head
    };
    let whole = [look.head, look.text].join("  ").trim().to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &whole));
    if cut {
        super::whole_text(response, whole)
    } else {
        response
    }
}

/// A notice wrapped over the rows of `rect`, its lines centred there, so its whole text shows
/// (#1783). A notice that acts can be clicked.
pub(crate) fn notice_lines(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: usize,
    look: PastLook<'_>,
) -> egui::Response {
    let id = ui.scope_id().with(("past line", id));
    let sense = if look.acts {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let visible = rect.intersect(ui.clip_rect());
    let response = ui.interact(visible, id, sense);
    let lit = look.newest || (look.acts && response.hovered());
    let ink = if lit {
        colours::text()
    } else {
        colours::quiet()
    };
    let ink = colours::mix(ink, colours::quiet(), look.glow);
    let galley = notice_galley(ui, look.text, ink, rect.width());
    let at = egui::pos2(rect.min.x, rect.center().y - galley.size().y / 2.0);
    ui.painter().with_clip_rect(visible).galley(at, galley, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, look.text));
    response
}

/// `text` wrapped to `width` in the past's small font: a notice is never cut short.
fn notice_galley(
    ui: &egui::Ui,
    text: &str,
    ink: egui::Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let font = super::small_font();
    let job = egui::text::LayoutJob::simple(text.to_owned(), font, ink, width);
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// How many rows a notice of `text` takes wrapped to `width`, as [`notice_lines`] draws it.
pub(crate) fn notice_rows(ui: &egui::Ui, text: &str, width: f32) -> usize {
    notice_galley(ui, text, colours::quiet(), width)
        .rows
        .len()
        .max(1)
}

/// How far the past lines still have to roll up after a new one came, given how many there are.
pub(crate) fn rolled(ui: &egui::Ui, count: usize) -> f32 {
    let id = ui.scope_id().with("past lines roll");
    let count = count as f32;
    let shown = super::glide(ui.ctx(), id, count, SLIDE_TIME);
    ((count - shown) * PAST_LINE).clamp(0.0, PAST_LINE)
}

/// The mark at the start of the row being typed in.
pub(crate) fn prompt_mark(ui: &egui::Ui, at: egui::Pos2) {
    let stroke = colours::mark(MARK, true);
    let points = [(-2.0, -4.0), (2.0, 0.0), (-2.0, 4.0)].map(|(x, y)| at + egui::vec2(x, y));
    ui.painter().add(egui::Shape::line(points.to_vec(), stroke));
}

/// Words in the row, `ink` their colour and `strong` for the command's name, from `left` and no
/// further than `right`. Returns where they end.
pub(crate) fn typing_words(
    ui: &egui::Ui,
    words: &str,
    strong: bool,
    left: egui::Pos2,
    right: f32,
) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let font = if strong {
        super::semibold(font.size)
    } else {
        font
    };
    let ink = if strong {
        colours::text()
    } else {
        colours::quiet()
    };
    let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - left.x).max(0.0));
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let end = left.x + galley.size().x;
    let corner = left - egui::vec2(0.0, galley.size().y / 2.0);
    ui.painter().galley(corner, galley, ink);
    end
}

/// A question's words, wrapped `width` wide.
fn asked_words(ui: &egui::Ui, question: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let words = question.to_owned();
    ui.fonts_mut(|fonts| fonts.layout(words, font, colours::text(), width))
}

/// How tall a question is, wrapped `width` wide above the row.
pub(crate) fn asked_height(ui: &egui::Ui, question: &str, width: f32) -> f32 {
    asked_words(ui, question, width).size().y
}

/// Draws a question wrapped along the bottom of `place`. Returns where it starts.
pub(crate) fn asked_above(ui: &egui::Ui, question: &str, place: egui::Rect) -> f32 {
    let words = asked_words(ui, question, place.width());
    let top = place.max.y - words.size().y;
    ui.painter_at(place)
        .galley(egui::pos2(place.min.x, top), words, colours::text());
    top
}

/// The box typed into, bare in the row: no edge or ground of its own. `hint` shows while it is
/// empty.
pub(crate) fn bare_field<'a>(text: &'a mut String, hint: String) -> egui::TextEdit<'a> {
    super::field(text)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .hint_text(hint)
}

/// A round button at the end of the row, `lead` the one Enter does.
pub(crate) fn row_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    lead: bool,
    about: super::Description,
    mark: impl FnOnce(&egui::Painter, egui::Pos2, egui::Stroke),
) -> egui::Response {
    let id = ui.scope_id().with(("row button", &about.name));
    let response = ui.interact(rect, id, egui::Sense::click());
    let ground = match (lead, response.hovered()) {
        (true, _) => colours::on(),
        (false, true) => colours::hover(),
        (false, false) => colours::control(),
    };
    ui.painter().rect_filled(rect, CHIP_RADIUS, ground);
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, CHIP_RADIUS, colours::press());
    }
    let ink = if lead {
        colours::on_text()
    } else {
        colours::text()
    };
    mark(ui.painter(), rect.center(), egui::Stroke::new(MARK, ink));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &about.name));
    super::described(response, || about)
}

/// A tick, for done.
pub(crate) fn done_mark(painter: &egui::Painter, centre: egui::Pos2, stroke: egui::Stroke) {
    icon_mark(painter, centre, "check", stroke.color);
}

/// A cross, for stopping.
pub(crate) fn stop_mark(painter: &egui::Painter, centre: egui::Pos2, stroke: egui::Stroke) {
    icon_mark(painter, centre, "cross", stroke.color);
}

fn icon_mark(painter: &egui::Painter, centre: egui::Pos2, name: &str, ink: egui::Color32) {
    let place = egui::Rect::from_center_size(centre, egui::Vec2::splat(super::BAR_ICON));
    crate::icons::paint_in(painter, place, name, ink);
}

/// How wide each option's button is.
pub(crate) fn option_widths(ui: &egui::Ui, labels: &[&str]) -> Vec<f32> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    labels
        .iter()
        .map(|label| super::text_width(ui, label, &font) + 2.0 * OPTION_PAD)
        .collect()
}

/// Where buttons of `widths` go in a `room` wide: each one's row and how far along it, filling
/// one row after another.
pub(crate) fn option_places(widths: &[f32], room: f32) -> Vec<(usize, f32)> {
    let (mut row, mut along) = (0, 0.0);
    widths
        .iter()
        .map(|width| {
            if along > 0.0 && along + width > room {
                (row, along) = (row + 1, 0.0);
            }
            let place = (row, along);
            along += width + super::CHIP_GAP;
            place
        })
        .collect()
}

/// A command's option at `row` and `along` from `corner`, `width` wide: a neutral ground, as
/// the accent marks only what is chosen (owner, 23 November 2026).
pub(crate) fn option_chip(
    ui: &egui::Ui,
    corner: egui::Pos2,
    (row, along): (usize, f32),
    width: f32,
    text: &str,
) -> egui::Response {
    let corner = corner + egui::vec2(along, row as f32 * OPTION_ROW);
    let rect = egui::Rect::from_min_size(corner, egui::vec2(width, OPTION_HEIGHT));
    let response = ui.interact(
        rect,
        ui.scope_id().with(("option", text)),
        egui::Sense::click(),
    );
    let ground = if response.is_pointer_button_down_on() {
        colours::press()
    } else if response.hovered() {
        colours::hover()
    } else {
        colours::control()
    };
    ui.painter().rect_filled(rect, CHIP_RADIUS, ground);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::TextStyle::Button.resolve(ui.style()),
        colours::text(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    response
}

/// What stands in `rect`, scrolling along or down when it needs `size`.
pub(crate) fn scroll_in(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    size: egui::Vec2,
    add: impl FnOnce(&mut egui::Ui, egui::Pos2),
) {
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    egui::ScrollArea::both()
        .id_salt("command options")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .min_scrolled_height(0.0)
        .min_scrolled_width(0.0)
        .auto_shrink([false, false])
        .show(&mut inside, |ui| {
            let (space, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            add(ui, space.min);
        });
}

#[cfg(test)]
mod tests {
    use super::option_places;

    #[test]
    fn options_fill_one_row_after_another() {
        let places = option_places(&[40.0, 40.0, 40.0], 100.0);
        assert_eq!(places, [(0, 0.0), (0, 44.0), (1, 0.0)]);
        // One wider than the room has a row of its own rather than none.
        assert_eq!(option_places(&[300.0, 40.0], 100.0), [(0, 0.0), (1, 0.0)]);
    }
}
