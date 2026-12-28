//! Colours by what they are for, from the theme in use. Code outside the kit asks for a role,
//! never a colour, so the two themes and any later ones stay whole.

use crate::theme;
use eframe::egui::{self, Color32};

/// Whether the theme in use is a dark one, for what comes in two versions, as Curva's mark.
pub(crate) fn dark() -> bool {
    theme::current().dark
}

/// Text.
pub(crate) fn text() -> Color32 {
    theme::current().text
}

/// Quieter text: titles, hints, folders, unchosen tabs.
pub(crate) fn quiet() -> Color32 {
    theme::current().quiet
}

/// A solid panel.
pub(crate) fn panel() -> Color32 {
    theme::current().panel
}

/// A fine line between parts of a panel, and the outline of a chip that is off.
pub(crate) fn edge() -> Color32 {
    theme::current().panel_edge
}

/// A control at rest.
pub(crate) fn control() -> Color32 {
    theme::current().control
}

/// A control with a ground of its own under the pointer; one without takes [`control`].
pub(crate) fn hover() -> Color32 {
    theme::current().hover
}

/// The wash behind a chosen tab, row or menu item: neutral, as the accent is kept for the model.
pub(crate) fn chosen_fill() -> Color32 {
    theme::current().chosen
}

/// Something switched on.
pub(crate) fn on() -> Color32 {
    theme::current().on
}

/// The words on something switched on.
pub(crate) fn on_text() -> Color32 {
    theme::current().on_text
}

/// A line that must be seen: where something would land, a box being typed in.
pub(crate) fn strong_line(width: f32) -> egui::Stroke {
    egui::Stroke::new(width, theme::current().line_strong)
}

/// The fill of where a dragged panel would dock.
pub(crate) fn dock_fill() -> Color32 {
    control()
}

/// The colour of a shadow, `strength` of black.
pub(crate) fn shadow(strength: f32) -> Color32 {
    Color32::from_black_alpha((255.0 * strength).round() as u8)
}

/// The text colour at `strength`, from nothing at 0 to full at 1, for glows that fade.
pub(crate) fn glow_at(strength: f32) -> Color32 {
    text().gamma_multiply(strength)
}

/// A line of `width` in the quiet colour, or the text's when `lit`.
pub(crate) fn mark(width: f32, lit: bool) -> egui::Stroke {
    egui::Stroke::new(width, if lit { text() } else { quiet() })
}

/// Something live and working, such as a connected agent.
pub(crate) fn live() -> Color32 {
    theme::current().live
}

/// `from` moved towards `to` by `amount` (0 to 1).
pub(crate) fn mix(from: Color32, to: Color32, amount: f32) -> Color32 {
    let blend =
        |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
    Color32::from_rgb(
        blend(from.r(), to.r()),
        blend(from.g(), to.g()),
        blend(from.b(), to.b()),
    )
}

/// The soft wash behind something related to what is chosen, such as the layer a selected object
/// is on: fainter than [`chosen_fill`].
pub(crate) fn related_fill() -> Color32 {
    theme::current().control
}

/// A control being pressed: a step stronger than [`hover`], so a click is always answered.
pub(crate) fn press() -> Color32 {
    theme::current().control
}

/// Errors and destructive actions: red, never the accent, so orange keeps one meaning
/// (Apple's guidelines; owner, 23 November 2026).
pub(crate) fn danger() -> Color32 {
    theme::current().danger
}

/// The shade a table's names cast on what is scrolled under them.
pub(crate) fn side_shade() -> Color32 {
    Color32::from_black_alpha(51)
}

/// The dim over the window behind a dialog.
pub(crate) fn backdrop() -> Color32 {
    if theme::current().dark {
        Color32::from_black_alpha(82)
    } else {
        Color32::from_black_alpha(46)
    }
}

/// The tool in use, on the command bar: the accent, which nothing else in the interface takes.
pub(crate) fn tool() -> Color32 {
    theme::TOOL
}

/// The icon and words on [`tool`].
pub(crate) fn tool_text() -> Color32 {
    theme::TOOL_TEXT
}
