//! What stands in the bars at the bottom's two ends: names that open a list, the pointer's
//! coordinates, and a switch that opens more.

use super::{
    CHEVRON_ROOM, CHIP_GAP, CHIP_RADIUS, CONTROL_PAD, COORDINATE_WIDTH, ITEM_GAP, LAYER_DOT,
    LAYER_DOT_ROOM, LINE, MARK, ROW, colours,
};
use eframe::egui;

/// How wide a name that opens a list is, whole, with a dot before it when `dotted`.
pub(crate) fn name_opener_width(ui: &egui::Ui, name: &str, dotted: bool) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let dot = if dotted { LAYER_DOT_ROOM } else { 0.0 };
    2.0 * CHIP_GAP + dot + super::text_width(ui, name, &font).ceil() + CHEVRON_ROOM
}

/// A name that opens a list, in `width`, shortened with dots when it is longer; before it a dot
/// in a layer's `colour`.
pub(crate) fn name_opener(
    ui: &mut egui::Ui,
    width: f32,
    name: &str,
    colour: Option<[f32; 3]>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW), egui::Sense::click());
    if response.hovered() {
        super::hover_wash_round(ui.painter(), rect);
    }
    let middle = rect.center().y;
    let mut left = rect.min.x + CHIP_GAP;
    if let Some(colour) = colour {
        let [r, g, b] = colour.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
        let centre = egui::pos2(left + LAYER_DOT, middle);
        let edge = egui::Stroke::new(LINE, colours::edge());
        ui.painter()
            .circle(centre, LAYER_DOT, egui::Color32::from_rgb(r, g, b), edge);
        left += LAYER_DOT_ROOM;
    }
    let right = rect.max.x - CHEVRON_ROOM;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_owned(), font, colours::text());
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - left).max(0.0));
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let corner = egui::pos2(left, middle - galley.size().y / 2.0);
    if right - left >= CHEVRON_ROOM {
        ui.painter().galley(corner, galley, colours::text());
    }
    let at = egui::pos2(rect.max.x - CHEVRON_ROOM / 2.0, middle);
    let stroke = colours::mark(MARK, response.hovered());
    super::chevron(ui.painter(), at, super::DOWN, stroke);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
    response
}

/// A quiet word at the end of a bar.
pub(crate) fn bar_caption(ui: &mut egui::Ui, words: &str) {
    let font = super::caption_font();
    let width = super::text_width(ui, words, &font) + 2.0 * CONTROL_PAD;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW), egui::Sense::hover());
    let middle = egui::Align2::CENTER_CENTER;
    ui.painter()
        .text(rect.center(), middle, words, font, colours::quiet());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

/// A small bar of its own at `rect`, beside a panel rather than one of them.
pub(crate) fn small_bar<R>(
    ctx: &egui::Context,
    id: &str,
    rect: egui::Rect,
    glass: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let radius = super::round_ends(super::NAVIGATION_HEIGHT);
    egui::Area::new(egui::Id::NULL.with(id))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ctx, |ui| {
            if glass {
                super::glass_backdrop(ui, rect, radius);
            }
            super::panel_frame_for(glass, 0.0)
                .corner_radius(radius)
                .inner_margin(super::NAVIGATION_PAD)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        add(ui)
                    })
                    .inner
                })
                .inner
        })
        .inner
}

/// A button that moves the view, clicked or dragged.
pub(crate) fn view_button(
    ui: &mut egui::Ui,
    enabled: bool,
    icon: crate::icons::panels::PanelIcon,
    about: super::Description,
) -> egui::Response {
    let size = egui::vec2(super::VIEW_BUTTON, ROW);
    let sense = if enabled {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if enabled && (response.hovered() || response.dragged()) {
        super::hover_wash_round(ui.painter(), rect);
    }
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, CHIP_RADIUS, colours::press());
    }
    let place = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(super::BAR_ICON));
    let ink = if enabled {
        colours::text()
    } else {
        colours::quiet()
    };
    crate::icons::panels::bar_icon(ui.painter(), place, icon, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &about.name));
    super::described(response, || about)
}

/// The least a name keeps: its dot and its chevron.
pub(crate) const fn name_opener_least() -> f32 {
    2.0 * CHIP_GAP + LAYER_DOT_ROOM + CHEVRON_ROOM
}

/// How wide a coordinate showing `value` is: the same for every number but the very long.
pub(crate) fn coordinate_width(ui: &egui::Ui, value: &str) -> f32 {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    (super::text_width(ui, value, &font) + ITEM_GAP + CONTROL_PAD).max(COORDINATE_WIDTH)
}

/// One of the pointer's coordinates in `width`: its letter, quiet, then its number.
pub(crate) fn coordinate(ui: &mut egui::Ui, width: f32, letter: char, value: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW), egui::Sense::hover());
    let middle = rect.center().y;
    let letters = egui::TextStyle::Body.resolve(ui.style());
    let numbers = egui::TextStyle::Monospace.resolve(ui.style());
    let align = egui::Align2::LEFT_CENTER;
    let at = egui::pos2(rect.min.x, middle);
    ui.painter()
        .text(at, align, letter, letters, colours::quiet());
    ui.painter().text(
        at + egui::vec2(ITEM_GAP + CHIP_GAP, 0.0),
        align,
        value,
        numbers,
        colours::text(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{letter} {value}"))
    });
}

/// A chip like [`super::toggle`], lit while `on`, that opens more rather than turning over, with
/// a chevron after its name.
pub(crate) fn opener_chip(ui: &mut egui::Ui, on: bool, name: &str) -> egui::Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words = super::text_width(ui, name, &font).ceil();
    let size = egui::vec2(words + CONTROL_PAD + CHEVRON_ROOM, ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let (ground, ink) = match (on, response.hovered()) {
        (true, _) => (colours::on(), colours::on_text()),
        (false, true) => (colours::hover(), colours::text()),
        (false, false) => (colours::control(), colours::text()),
    };
    ui.painter().rect_filled(rect, CHIP_RADIUS, ground);
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, CHIP_RADIUS, colours::press());
    }
    let middle = rect.center().y;
    let at = egui::pos2(rect.min.x + CONTROL_PAD, middle);
    ui.painter()
        .text(at, egui::Align2::LEFT_CENTER, name, font, ink);
    let at = egui::pos2(rect.max.x - CHEVRON_ROOM / 2.0, middle);
    super::chevron(ui.painter(), at, super::DOWN, egui::Stroke::new(MARK, ink));
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ComboBox, true, on, name));
    response
}
