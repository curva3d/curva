//! Icons: sheet symbols.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn sheet_symbols(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        // Two boxes, one above the other, with a line through a point in each.
        "lineupdetails" => {
            pen.rect(2.0, 3.0, 8.0, 6.0);
            pen.rect(12.0, 11.0, 8.0, 6.0);
            pen.line((6.0, 9.0), (16.0, 9.0));
        }
        // An arrow with its head at the top, for north.
        "northarrow" => {
            pen.line((11.0, 8.0), (11.0, 20.0));
            pen.filled(&[(11.0, 3.0), (7.0, 9.0), (15.0, 9.0)], pen.ink);
        }
        _ => return false,
    }
    true
}
