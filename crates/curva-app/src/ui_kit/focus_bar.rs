//! The small bar of the Focus view, low in the middle of the window: words, round buttons with an
//! arrow, and a button with a word.

use super::{BAR_HEIGHT, BAR_RADIUS, CHIP_GAP, CONTROL_PAD, LINE, MARK, PAD, ROW, colours};
use eframe::egui;

/// The bar with the middle of its bottom edge at `foot`, `seen` from 0, not there, to 1. Returns
/// where it is and what `add` returns.
pub(crate) fn focus_bar<R>(
    ctx: &egui::Context,
    foot: egui::Pos2,
    glass: bool,
    seen: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::Rect, R) {
    let id = egui::Id::NULL.with("focus bar");
    let before = ctx.memory(|memory| memory.area_rect(id));
    let shown = egui::Area::new(id)
        .order(egui::Order::Middle)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(foot)
        .constrain(false)
        .show(ctx, |ui| {
            if let Some(rect) = before.filter(|_| glass && seen >= 1.0) {
                super::glass_backdrop(ui, rect, BAR_RADIUS);
            }
            ui.set_opacity(seen);
            super::panel_frame_for(glass, 0.0)
                .corner_radius(BAR_RADIUS)
                .inner_margin(PAD)
                .show(ui, |ui| {
                    ui.set_height(BAR_HEIGHT - 2.0 * PAD);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = CHIP_GAP;
                        add(ui)
                    })
                    .inner
                })
                .inner
        });
    (shown.response.rect, shown.inner)
}

/// How wide `words` are in the bar, with their room at both ends.
pub(crate) fn focus_words_width(ui: &egui::Ui, words: &str) -> f32 {
    super::words_width(ui, words).ceil() + 2.0 * CONTROL_PAD
}

/// Words in the middle of `width`, `quiet` or not, shortened with dots when they are longer.
pub(crate) fn focus_words(ui: &mut egui::Ui, words: &str, width: f32, quiet: bool) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW), egui::Sense::hover());
    let ink = if quiet {
        colours::quiet()
    } else {
        colours::text()
    };
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let corner = rect.center() - galley.size() / 2.0;
    ui.painter().galley(corner, galley, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

/// A round button with an arrow `towards` where it goes.
pub(crate) fn focus_arrow(
    ui: &mut egui::Ui,
    towards: egui::Vec2,
    about: super::Description,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(ROW), egui::Sense::click());
    if response.hovered() {
        super::hover_wash_round(ui.painter(), rect);
    }
    let stroke = colours::mark(MARK, response.hovered());
    super::chevron(ui.painter(), rect.center(), towards, stroke);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &about.name));
    super::described(response, || about)
}

/// A fine upright line between two parts of the bar.
pub(crate) fn focus_line(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(LINE, ROW), egui::Sense::hover());
    let line = rect.y_range().shrink(ROW / 4.0);
    let stroke = egui::Stroke::new(LINE, colours::edge());
    ui.painter().vline(rect.center().x, line, stroke);
}

/// A button with a word, round at its ends.
pub(crate) fn focus_button(ui: &mut egui::Ui, about: super::Description) -> egui::Response {
    let face = super::BarFace {
        words: Some(&about.name),
        ..Default::default()
    };
    let size = egui::vec2(super::bar_button_width(ui, face), ROW);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    super::bar_button(ui, rect, "focus done", face, about.clone())
}
