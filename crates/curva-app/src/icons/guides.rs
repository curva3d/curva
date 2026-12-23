//! Icons: guides.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn guide_icons(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        // A reference line across, with a tick at each end and its label above.
        "guide" => {
            pen.line((2.0, 14.0), (20.0, 14.0));
            pen.line((2.0, 10.0), (2.0, 18.0));
            pen.line((20.0, 10.0), (20.0, 18.0));
            pen.line((9.0, 5.0), (13.0, 5.0));
        }
        // A grid of reference lines, both ways.
        "guidegrid" => {
            for x in [4.0, 12.0, 20.0] {
                pen.line((x, 4.0), (x, 20.0));
            }
            for y in [4.0, 12.0, 20.0] {
                pen.line((2.0, y), (22.0, y));
            }
        }
        _ => return false,
    }
    true
}
