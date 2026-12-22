//! The widths panels open at (#488): a few standard ones that panels follow, wider than before,
//! each still resizable, and remembered with the rest of the layout.

use crate::ui_kit::{DISPLAY_WIDTH, SIDE_WIDTH, STYLES_WIDTH};

/// The standard widths, narrow to wide.
pub const PANEL_WIDTHS: [f32; 3] = [DISPLAY_WIDTH, SIDE_WIDTH, STYLES_WIDTH];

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
