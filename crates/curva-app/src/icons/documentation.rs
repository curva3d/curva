//! Icons: documentation commands (drawings and sections).

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn documentation(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "sectionline" => {
            // A section line in plan: a cut across the middle, an arrow-head at each end
            // showing the side the view looks towards.
            pen.line((2.0, 12.0), (22.0, 12.0));
            pen.line_in((2.0, 12.0), (5.0, 9.0), pen.accent());
            pen.line_in((2.0, 12.0), (5.0, 15.0), pen.accent());
            pen.line_in((22.0, 12.0), (19.0, 9.0), pen.accent());
            pen.line_in((22.0, 12.0), (19.0, 15.0), pen.accent());
        }
        _ => return false,
    }
    true
}
