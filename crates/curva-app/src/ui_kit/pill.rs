//! What stands in the bars at the bottom's two ends: names that open a list, the pointer's
//! coordinates, and a switch that opens more.

use super::{
    CHEVRON_ROOM, CHIP_GAP, COORDINATE_WIDTH, CORNER_BUTTON, CORNER_BUTTON_PAD, LAYER_SWATCH,
    LAYER_SWATCH_RADIUS, LAYER_SWATCH_ROOM, MARK, ROW, colours,
};
use eframe::egui;

/// How a name that opens a list stands in its bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opener {
    /// Bare words, small, as the level and the layer.
    Words,
    /// Bare words with a square in the layer's colour before them.
    Layer,
    /// On a ground of its own as tall as a row, beside a view's name.
    Head,
    /// On a taller ground, as the display style and the unit.
    Button,
}

impl Opener {
    fn font(self, ui: &egui::Ui) -> egui::FontId {
        match self {
            Self::Words | Self::Layer => super::small_font(),
            Self::Head | Self::Button => egui::TextStyle::Button.resolve(ui.style()),
        }
    }

    fn height(self) -> f32 {
        if self == Self::Button {
            CORNER_BUTTON
        } else {
            ROW
        }
    }

    /// The room before the name.
    fn start(self) -> f32 {
        match self {
            Self::Words => CHIP_GAP,
            Self::Layer => CHIP_GAP + LAYER_SWATCH_ROOM,
            Self::Head => super::OPTION_PAD,
            Self::Button => CORNER_BUTTON_PAD,
        }
    }

    /// The room for the chevron after it.
    fn end(self) -> f32 {
        match self {
            Self::Words | Self::Layer => CHEVRON_ROOM,
            Self::Head | Self::Button => CHEVRON_ROOM + 2.0 * CHIP_GAP,
        }
    }
}

/// How wide a name that opens a list is, whole.
pub(crate) fn name_opener_width(ui: &egui::Ui, look: Opener, name: &str) -> f32 {
    let words = super::text_width(ui, name, &look.font(ui)).ceil();
    look.start() + words + look.end()
}

/// A name that opens a list, in `width`, shortened with dots when it is longer; before it a
/// square in a layer's `colour`.
pub(crate) fn name_opener(
    ui: &mut egui::Ui,
    look: Opener,
    width: f32,
    name: &str,
    colour: Option<[f32; 3]>,
) -> egui::Response {
    let size = egui::vec2(width, look.height());
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let grounded = matches!(look, Opener::Head | Opener::Button);
    let ground = match (grounded, response.hovered()) {
        (true, true) => colours::hover(),
        (true, false) | (false, true) => colours::control(),
        (false, false) => egui::Color32::TRANSPARENT,
    };
    let round = super::round_ends(look.height());
    ui.painter().rect_filled(rect, round, ground);
    let middle = rect.center().y;
    let left = rect.min.x + look.start();
    if let Some(colour) = colour {
        let [r, g, b] = colour.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
        let square = egui::Rect::from_center_size(
            egui::pos2(rect.min.x + CHIP_GAP + LAYER_SWATCH / 2.0, middle),
            egui::Vec2::splat(LAYER_SWATCH),
        );
        let colour = egui::Color32::from_rgb(r, g, b);
        ui.painter()
            .rect_filled(square, LAYER_SWATCH_RADIUS, colour);
    }
    let right = rect.max.x - look.end();
    let font = look.font(ui);
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_owned(), font, colours::text());
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - left).max(0.0));
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let corner = egui::pos2(left, middle - galley.size().y / 2.0);
    if right - left >= CHEVRON_ROOM {
        ui.painter().galley(corner, galley, colours::text());
    }
    let at = egui::pos2(right + CHEVRON_ROOM / 2.0 + super::LINE, middle);
    let stroke = colours::mark(MARK, response.hovered());
    super::chevron(ui.painter(), at, super::DOWN, stroke);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
    response
}

/// A quiet word at the end of a bar.
pub(crate) fn bar_caption(ui: &mut egui::Ui, words: &str) {
    let font = super::caption_font();
    let width = CHIP_GAP + super::text_width(ui, words, &font).ceil() + super::OPTION_PAD;
    let size = egui::vec2(width, CORNER_BUTTON);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let at = rect.left_center() + egui::vec2(CHIP_GAP, 0.0);
    ui.painter()
        .text(at, egui::Align2::LEFT_CENTER, words, font, colours::quiet());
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
            super::panel_frame_for(glass, 0.0)
                .corner_radius(radius)
                .inner_margin(super::NAVIGATION_PAD)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = super::TIGHT_GAP;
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
    let size = egui::Vec2::splat(super::VIEW_BUTTON);
    let round = super::round_ends(super::VIEW_BUTTON);
    let sense = if enabled {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if enabled && (response.hovered() || response.dragged()) {
        ui.painter().rect_filled(rect, round, colours::control());
    }
    if response.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, round, colours::press());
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

/// The least a name keeps: its square and its chevron.
pub(crate) const fn name_opener_least() -> f32 {
    2.0 * CHIP_GAP + LAYER_SWATCH_ROOM + CHEVRON_ROOM
}

/// How far a coordinate's number starts from its letter.
const NUMBER_AT: f32 = 10.0;

/// How wide a coordinate showing `value` is: the same for every number but the very long.
pub(crate) fn coordinate_width(ui: &egui::Ui, value: &str) -> f32 {
    let words = super::text_width(ui, value, &super::small_font()).ceil();
    (2.0 * CHIP_GAP + NUMBER_AT + words).max(COORDINATE_WIDTH)
}

/// One of the pointer's coordinates in `width`: its letter, quiet, then its number.
pub(crate) fn coordinate(ui: &mut egui::Ui, width: f32, letter: char, value: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW), egui::Sense::hover());
    let font = super::small_font();
    let align = egui::Align2::LEFT_CENTER;
    let at = rect.left_center() + egui::vec2(CHIP_GAP, 0.0);
    ui.painter()
        .text(at, align, letter, font.clone(), colours::quiet());
    let at = at + egui::vec2(NUMBER_AT, 0.0);
    ui.painter().text(at, align, value, font, colours::text());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{letter} {value}"))
    });
}
