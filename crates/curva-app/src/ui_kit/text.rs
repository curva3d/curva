//! Text: section headers, captions, quiet notes, and text painted at a point, in the kit's four
//! sizes and the theme's colours.

use super::{CAPTION_FONT, SMALL_FONT, TITLE_FONT, colours};
use eframe::egui;

/// The font for panel titles and tabs.
pub(crate) fn title_font() -> egui::FontId {
    egui::FontId::proportional(TITLE_FONT)
}

/// The font for smaller text.
pub(crate) fn small_font() -> egui::FontId {
    egui::FontId::proportional(SMALL_FONT)
}

/// The font for captions and table headers.
pub(crate) fn caption_font() -> egui::FontId {
    egui::FontId::proportional(CAPTION_FONT)
}

/// A section's header inside a panel: strong, on the left edge.
pub(crate) fn section(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    // A little room above, so sections stand apart; none at the very top.
    if ui.min_rect().height() > 0.0 {
        ui.add_space(super::ROW_GAP);
    }
    ui.label(egui::RichText::new(text).strong())
}

/// A question or a name that must stand out, such as a dialog's question.
pub(crate) fn strong(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).strong()
}

/// A caption: small and quiet, for what explains rather than says.
pub(crate) fn caption(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).small().weak()
}

/// Quiet text, at body size.
pub(crate) fn quiet(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).weak()
}

/// A heading, for the About page only.
pub(crate) fn heading(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.heading(text.into())
}

/// How wide `text` is in `font`.
pub(crate) fn text_width(ui: &egui::Ui, text: &str, font: &egui::FontId) -> f32 {
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font.clone(), colours::text())
            .size()
            .x
    })
}

/// Laid-out text, to measure before painting it. Painted in whatever
/// colour it is painted with.
pub(crate) fn galley(
    ui: &egui::Ui,
    text: String,
    font: egui::FontId,
) -> std::sync::Arc<egui::Galley> {
    ui.painter()
        .layout_no_wrap(text, font, egui::Color32::PLACEHOLDER)
}

/// The font for the file's name in the top bar: small and bold, over its folder.
pub(crate) fn name_font() -> egui::FontId {
    egui::FontId::new(SMALL_FONT, egui::FontFamily::Name("Bold".into()))
}

/// Text that comes in quiet and settles to plain text as `glow` falls from 1 to 0, as a new notice:
/// noticed without the accent, which is kept for the model.
pub(crate) fn fading_in(text: &str, glow: f32) -> egui::RichText {
    egui::RichText::new(text).color(colours::mix(colours::text(), colours::quiet(), glow))
}

/// An error's words, in red.
pub(crate) fn error(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).color(colours::danger())
}

/// Numbers that change as they are read, as the pointer's coordinates: in even-width figures,
/// so they do not shuffle about.
pub(crate) fn numbers(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).monospace()
}

/// The font of a dimension's numbers, in the kit's dimension size.
pub(crate) fn dimension_font() -> egui::FontId {
    egui::FontId::proportional(super::DIMENSION_FONT)
}
