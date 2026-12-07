//! Icons: architecture commands (the architecture stream's own file).

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn architecture(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "wall" => {
            // A wall corner seen from above: an L of two thick walls, the mitre at the corner.
            pen.path(
                &[
                    (2.0, 2.0),
                    (20.0, 2.0),
                    (20.0, 7.0),
                    (7.0, 7.0),
                    (7.0, 20.0),
                    (2.0, 20.0),
                ],
                true,
            );
            pen.line_in((2.0, 2.0), (7.0, 7.0), pen.accent());
        }
        _ => return false,
    }
    true
}
