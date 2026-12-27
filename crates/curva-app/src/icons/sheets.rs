//! Icons: the sheet commands.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn sheets(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        // An arrow up from its base, with its head, and an N above it.
        "northarrow" => {
            pen.line((11.0, 19.0), (11.0, 9.0));
            pen.line((7.0, 13.0), (11.0, 9.0));
            pen.line((15.0, 13.0), (11.0, 9.0));
            pen.line((8.0, 6.0), (8.0, 2.0));
            pen.line((8.0, 2.0), (11.0, 5.0));
            pen.line((11.0, 5.0), (11.0, 2.0));
        }
        // Sheets in a row, each with its number under it.
        "numbersheets" => {
            pen.rect(3.0, 6.0, 5.0, 10.0);
            pen.rect(9.0, 6.0, 5.0, 10.0);
            pen.rect(15.0, 6.0, 4.0, 10.0);
            pen.line((3.0, 18.0), (19.0, 18.0));
        }
        _ => return false,
    }
    true
}
