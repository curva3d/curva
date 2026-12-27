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
        // A cloud round a box, with its small triangle on the top right.
        "revisioncloud" => {
            pen.rect(3.0, 6.0, 13.0, 9.0);
            pen.line((14.0, 4.0), (18.0, 4.0));
            pen.line((18.0, 4.0), (16.0, 2.0));
            pen.line((16.0, 2.0), (14.0, 4.0));
        }
        // A page with a line under a title, for an entry in the revision list.
        "documentrevision" => {
            pen.rect(4.0, 3.0, 13.0, 16.0);
            pen.line((7.0, 8.0), (14.0, 8.0));
            pen.line((7.0, 12.0), (14.0, 12.0));
        }
        // Sheets in a row, each with its number under it.
        "numbersheets" => {
            pen.rect(3.0, 6.0, 5.0, 10.0);
            pen.rect(9.0, 6.0, 5.0, 10.0);
            pen.rect(15.0, 6.0, 4.0, 10.0);
            pen.line((3.0, 18.0), (19.0, 18.0));
        }
        // A sheet with its title block at the bottom right, and an arrow turning the block over.
        "replacetitleblock" => {
            pen.rect(4.0, 3.0, 13.0, 16.0);
            pen.rect(11.0, 14.0, 6.0, 3.0);
            pen.line((7.0, 7.0), (14.0, 7.0));
            pen.line((7.0, 9.0), (12.0, 9.0));
            pen.line((17.0, 6.0), (20.0, 9.0));
            pen.line((20.0, 9.0), (17.0, 12.0));
        }
        _ => return false,
    }
    true
}
