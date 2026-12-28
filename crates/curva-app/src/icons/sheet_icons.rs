//! Icons: sheets and their series, moves and numbers.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn sheet_icons(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        // A detail on a sheet, with an arrow taking it to the next sheet.
        "movedetail" => {
            pen.rect(2.0, 4.0, 10.0, 12.0);
            pen.rect(13.0, 4.0, 7.0, 12.0);
            pen.line_in((6.0, 10.0), (9.0, 10.0), pen.stroke());
            pen.arrow_head((8.0, 10.0), (12.0, 10.0), pen.stroke());
        }
        // Three folders' worth of sheets in a numbered series: a bar with the first number marked.
        "folderseries" => {
            pen.rect(3.0, 3.0, 16.0, 16.0);
            pen.line_in((3.0, 8.0), (19.0, 8.0), pen.stroke());
            pen.line_in((7.0, 8.0), (7.0, 19.0), pen.stroke());
            pen.dot(5.0, 13.0);
        }
        _ => return false,
    }
    true
}
