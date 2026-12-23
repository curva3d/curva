//! Icons: copies of sheets.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn layout_copies(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        // Two sheets, one behind the other.
        "duplicatelayout" => {
            pen.rect(3.0, 3.0, 11.0, 14.0);
            pen.rect(7.0, 6.0, 11.0, 14.0);
        }
        // A sheet with a tick mark beside it.
        "useastemplate" => {
            pen.rect(3.0, 3.0, 14.0, 14.0);
            pen.rect(6.0, 9.0, 3.0, 3.0);
        }
        // A sheet with a plus sign.
        "newlayoutfromtemplate" => {
            pen.rect(3.0, 3.0, 11.0, 14.0);
            pen.rect(8.0, 8.0, 8.0, 2.0);
            pen.rect(11.0, 5.0, 2.0, 8.0);
        }
        _ => return false,
    }
    true
}
