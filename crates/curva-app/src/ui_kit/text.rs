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
        ui.add_space(super::ITEM_GAP);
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

/// The font for a sheet's number, before its name: a little heavier.
pub(crate) fn sheet_number_font() -> egui::FontId {
    medium(super::BODY_FONT)
}

/// The font for the file's name in the top bar, over its folder: small, a little heavier.
pub(crate) fn name_font() -> egui::FontId {
    medium(SMALL_FONT)
}

/// Words a little heavier than the rest, `size` tall.
pub(crate) fn medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("Medium".into()))
}

/// Words heavier still, `size` tall, for names over a line or a list.
pub(crate) fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("SemiBold".into()))
}

/// The font for the name of a group of rows.
pub(crate) fn group_font() -> egui::FontId {
    semibold(CAPTION_FONT)
}

/// The font for what a panel is about: a title's size, heavier.
pub(crate) fn title_bold() -> egui::FontId {
    semibold(TITLE_FONT)
}

/// An error's words, in red.
pub(crate) fn error(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).color(colours::danger())
}

/// The font of a dimension's numbers, in the kit's dimension size.
pub(crate) fn dimension_font() -> egui::FontId {
    medium(super::DIMENSION_FONT)
}
