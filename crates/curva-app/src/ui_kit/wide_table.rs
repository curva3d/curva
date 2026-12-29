//! A table wider than its panel, as the Layers panel's: headings that sort, columns that scroll
//! sideways under the first with a shade where more is hidden, and cells that show their value
//! alone.

use super::{
    CELL_CHEVRON, CELL_MARK, CONTROL_PAD, LAYER_PAD, LINE, ROW, SIDE_SHADE, TIGHT_GAP, colours,
};
use eframe::egui;

/// A column's heading in `cell`, small and quiet, `centred` over marks and colours, with an arrow beside it when the rows are sorted
/// by it: up, or down when `sorted` says so.
pub(crate) fn heading_cell(
    ui: &egui::Ui,
    cell: egui::Rect,
    id: egui::Id,
    (words, centred): (&str, bool),
    sorted: Option<bool>,
) -> egui::Response {
    let response = ui.interact(cell, id, egui::Sense::click());
    let colour = if response.hovered() || sorted.is_some() {
        colours::text()
    } else {
        colours::quiet()
    };
    let font = super::caption_font();
    let painter = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
    let (at, anchor) = if centred {
        (cell.center(), egui::Align2::CENTER_CENTER)
    } else {
        let start = cell.left_center() + egui::vec2(LAYER_PAD, 0.0);
        (start, egui::Align2::LEFT_CENTER)
    };
    let drawn = painter.text(at, anchor, words, font, colour);
    if let Some(down) = sorted {
        let at = egui::pos2(drawn.max.x + CONTROL_PAD, cell.center().y);
        let way = egui::vec2(0.0, if down { 1.0 } else { -1.0 });
        super::small_chevron(&painter, at, way, CELL_CHEVRON, colour);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    response
}

/// A divider at rest: a short faint line, so the columns read as columns.
pub(crate) fn divider_faint(ui: &egui::Ui, x: f32, y: egui::Rangef) {
    ui.painter()
        .vline(x, y.shrink(LAYER_PAD), colours::strong_line(LINE));
}

/// The wash behind a row under the pointer.
pub(crate) fn hover_row(ui: &egui::Ui, rect: egui::Rect) {
    super::hover_wash(ui.painter(), rect);
}

/// A row's name, cut short where it does not fit, faint when what it names is not `shown`, firm
/// when it is the `current` one. Clicks go to the row.
pub(crate) fn row_name(ui: &mut egui::Ui, name: &str, shown: bool, current: bool) {
    let faint = if shown { 1.0 } else { 0.5 };
    let words = egui::RichText::new(name).color(colours::text().gamma_multiply(faint));
    let words = if current {
        words.font(super::semibold(body_font(ui).size))
    } else {
        words
    };
    ui.add(egui::Label::new(words).selectable(false).truncate());
}

/// The font of a row's words.
pub(crate) fn body_font(ui: &egui::Ui) -> egui::FontId {
    egui::TextStyle::Body.resolve(ui.style())
}

/// A mark that is on or off, as an eye or a lock: its `icon`, faint while it is off, named
/// `name` for screen readers. It cannot be changed unless `enabled`.
pub(crate) fn icon_switch(
    ui: &mut egui::Ui,
    enabled: bool,
    on: bool,
    icon: &str,
    name: &str,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(CELL_MARK), sense);
    if enabled && response.hovered() {
        ui.painter()
            .rect_filled(rect, super::CELL_RADIUS, colours::hover());
    }
    let ink = colours::text().gamma_multiply(if on && enabled { 1.0 } else { 0.38 });
    let inside = rect.shrink((CELL_MARK - super::CELL_ICON) / 2.0);
    crate::icons::paint_in(ui.painter(), inside, icon, ink);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, on, name));
    response
}

/// A colour in a cell, that opens a colour picker. Returns whether it changed.
pub(crate) fn cell_colour(ui: &mut egui::Ui, colour: &mut [f32; 3]) -> bool {
    let size = egui::Vec2::splat(super::CELL_COLOUR);
    super::colour_button(ui, colour, size, super::CELL_COLOUR_RADIUS)
}

/// Shows `add` faint while what it shows is taken from elsewhere.
pub(crate) fn faint_if<R>(
    ui: &mut egui::Ui,
    faint: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let shown = ui.scope(|ui| {
        if faint {
            ui.multiply_opacity(0.45);
        }
        add(ui)
    });
    shown.inner
}

/// A small cross that takes a cell's own value away, `name` on hover.
pub(crate) fn clear_mark(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let size = egui::Vec2::splat(CONTROL_PAD * 2.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let lit = response.hovered();
    super::cross(ui.painter(), rect.center(), colours::mark(LINE, lit));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    super::described(response, || name.to_owned().into())
}

/// Where a colour stands on the colour wheel, from 0 to 1, for sorting; greys come before every
/// hue, the dark ones first.
pub(crate) fn hue(colour: [f32; 3]) -> f32 {
    let hsva = egui::ecolor::Hsva::from_rgb(colour);
    if hsva.s < 0.05 { hsva.v - 2.0 } else { hsva.h }
}

/// How far the wheel turned sideways, taken so that nothing else scrolls by it.
pub(crate) fn take_sideways_wheel(ui: &egui::Ui) -> f32 {
    ui.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta.x))
}

/// The bar that scrolls columns sideways, along `track`, for columns `whole` wide scrolled by
/// `offset`: faint, firmer under the pointer. Returns how far a drag moves the columns.
pub(crate) fn side_scroll_bar(
    ui: &egui::Ui,
    id: egui::Id,
    track: egui::Rect,
    (offset, whole): (f32, f32),
) -> f32 {
    let scale = track.width() / whole.max(1.0);
    let left = track.min.x + offset * scale;
    let handle = egui::Rect::from_min_size(
        egui::pos2(left, track.min.y),
        egui::vec2(track.width() * scale, track.height()),
    );
    let response = ui.interact(handle, id, egui::Sense::drag());
    let held = response.hovered() || response.dragged();
    let colour = if held {
        colours::quiet()
    } else {
        colours::edge()
    };
    let thin = handle.shrink2(egui::vec2(0.0, if held { 1.0 } else { 2.0 }));
    ui.painter().rect_filled(thin, thin.height() / 2.0, colour);
    crate::ui_checks::note_spot(ui.ctx(), ("table", "sideways"), handle);
    response.drag_delta().x / scale.max(1e-3)
}

/// A table in a panel, a little nearer its sides than what else is in it.
pub(crate) fn table_room(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let more = super::PAD - super::TABLE_SIDE;
    let sides = egui::Margin::symmetric(-more as i8, 0);
    egui::Frame::NONE.outer_margin(sides).show(ui, add);
}

/// The shade of the names' column of `rect` on the columns scrolled under it.
pub(crate) fn name_shade(ui: &egui::Ui, rect: egui::Rect) {
    let mut mesh = egui::Mesh::default();
    let dark = colours::side_shade();
    for (x, colour) in [
        (rect.min.x, dark),
        (rect.min.x + SIDE_SHADE, egui::Color32::TRANSPARENT),
    ] {
        mesh.colored_vertex(egui::pos2(x, rect.min.y), colour);
        mesh.colored_vertex(egui::pos2(x, rect.max.y), colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// A dropdown `width` wide in a cell: its value alone, with the arrow only under the pointer, so
/// a table of them stays quiet. The value does not move when the arrow shows.
pub(crate) fn dropdown_quiet<R>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    selected: impl Into<egui::WidgetText>,
    width: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    // Its arrow stands over the end of the value.
    ui.spacing_mut().icon_width = 0.0;
    ui.spacing_mut().icon_spacing = 0.0;
    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .width(width)
        .truncate()
        .icon(move |ui, rect, _, open| {
            let whole = rect
                .with_min_x(rect.max.x - width)
                .expand2(egui::vec2(LAYER_PAD - TIGHT_GAP, LAYER_PAD));
            if open || ui.rect_contains_pointer(whole) {
                let down = egui::vec2(0.0, 1.0);
                let at = rect.center() - egui::vec2(CELL_CHEVRON / 2.0, 0.0);
                super::small_chevron(ui.painter(), at, down, CELL_CHEVRON, colours::text());
            }
        })
        .show_ui(ui, add)
}

/// An item in a list of lines: a sample `thick` points thick, drawn and left out in turn for the
/// lengths of `dashes`, then its name.
pub(crate) fn line_choice(
    ui: &mut egui::Ui,
    chosen: bool,
    name: &str,
    thick: f32,
    dashes: &[f64],
) -> egui::Response {
    let sample = super::LINE_SAMPLE;
    let words = super::text_width(ui, name, &body_font(ui));
    let size = egui::vec2(sample + words + 3.0 * CONTROL_PAD, ROW);
    let size = egui::vec2(size.x.max(ui.available_width()), size.y);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if chosen {
        super::chosen_mark(ui.painter(), rect);
    } else if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    let from = egui::pos2(rect.min.x + CONTROL_PAD, rect.center().y);
    let to = from + egui::vec2(sample, 0.0);
    draw_sample(ui.painter(), from, to, thick, dashes);
    let at = egui::pos2(to.x + CONTROL_PAD, rect.center().y);
    let left = egui::Align2::LEFT_CENTER;
    ui.painter()
        .text(at, left, name, body_font(ui), colours::text());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, name));
    response
}

/// A line from `from` to `to`, with `dashes` in points drawn and left out in turn.
fn draw_sample(
    painter: &egui::Painter,
    from: egui::Pos2,
    to: egui::Pos2,
    thick: f32,
    dashes: &[f64],
) {
    let stroke = egui::Stroke::new(thick, colours::text());
    if dashes.iter().sum::<f64>() <= 0.0 {
        painter.line_segment([from, to], stroke);
        return;
    }
    let mut x = from.x;
    for (index, length) in dashes.iter().cycle().enumerate() {
        // A dot has no length of its own.
        let end = (x + (*length as f32).max(1.0)).min(to.x);
        if index % 2 == 0 {
            painter.line_segment([egui::pos2(x, from.y), egui::pos2(end, from.y)], stroke);
        }
        x = end;
        if x >= to.x {
            break;
        }
    }
}

/// A line's width in points for a print width in millimetres, thin enough to tell the common ones
/// apart.
pub(crate) fn sample_thickness(mm: Option<f64>) -> f32 {
    mm.map_or(LINE, |mm| (mm as f32 * 3.0).clamp(0.5, 6.0))
}
