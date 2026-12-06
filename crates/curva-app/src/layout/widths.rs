//! The widths panels open at (#488): a few standard ones that panels follow, wider than before,
//! each still resizable, and remembered with the rest of the layout.

/// The narrowest the Display panel opens at: its two halves, the display mode and the view,
/// each wide enough for the longest name, "View: Perspective" and its arrow (#470, #471).
pub const DISPLAY_WIDTH: f32 = 290.0;

/// The width of the Layers and Properties column in the standard layout, which the agent panel
/// below it shares so their edges line up (spec `feedback-0.4.2.md` §5). Wider than the 325 it
/// was, which left long layer names hard to read (#488).
pub const SIDE_WIDTH: f32 = 400.0;

/// How wide the Style panel opens.
pub const STYLES_WIDTH: f32 = 440.0;

/// The standard widths, narrow to wide.
pub const PANEL_WIDTHS: [f32; 3] = [DISPLAY_WIDTH, SIDE_WIDTH, STYLES_WIDTH];

/// The side column's width in layouts saved before #488, which is taken as never resized.
pub(super) const OLD_SIDE_WIDTH: f32 = 325.0;

/// The standard width a panel docked on a side opens at, from the width it had: the narrowest
/// one at least as wide, or the widest.
#[must_use]
pub fn standard_width(width: f32) -> f32 {
    PANEL_WIDTHS
        .into_iter()
        .find(|w| *w >= width)
        .unwrap_or(STYLES_WIDTH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_takes_the_narrowest_standard_width_it_fits() {
        assert_eq!(standard_width(120.0), DISPLAY_WIDTH);
        assert_eq!(standard_width(DISPLAY_WIDTH), DISPLAY_WIDTH);
        assert_eq!(standard_width(300.0), SIDE_WIDTH);
        assert_eq!(standard_width(420.0), STYLES_WIDTH);
        assert_eq!(standard_width(900.0), STYLES_WIDTH);
    }
}
