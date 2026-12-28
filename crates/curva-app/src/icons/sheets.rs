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
        // A closed run of bumps, as a revision cloud's outline is drawn.
        "revisioncloud" => {
            pen.path(
                &[
                    (3.0, 8.0),
                    (5.0, 4.0),
                    (9.0, 4.0),
                    (11.0, 2.0),
                    (15.0, 4.0),
                    (19.0, 6.0),
                    (19.0, 12.0),
                    (16.0, 14.0),
                    (12.0, 14.0),
                    (9.0, 17.0),
                    (5.0, 14.0),
                    (3.0, 12.0),
                ],
                true,
            );
        }
        // Sheets in a row, each with its number under it.
        "numbersheets" => {
            pen.rect(3.0, 6.0, 5.0, 10.0);
            pen.rect(9.0, 6.0, 5.0, 10.0);
            pen.rect(15.0, 6.0, 4.0, 10.0);
            pen.line((3.0, 18.0), (19.0, 18.0));
        }
        // Two sheets, the copy in front and offset, for a copy of a sheet.
        "duplicatelayout" => {
            pen.rect(3.0, 3.0, 11.0, 14.0);
            pen.rect(7.0, 6.0, 11.0, 14.0);
        }
        // A sheet with a tick beside it: a sheet kept as a template.
        "useastemplate" => {
            pen.rect(4.0, 3.0, 13.0, 16.0);
            pen.line((7.0, 9.0), (10.0, 12.0));
            pen.line((10.0, 12.0), (15.0, 7.0));
        }
        // A sheet with a plus, for a new sheet made from a template.
        "newlayoutfromtemplate" => {
            pen.rect(4.0, 3.0, 13.0, 16.0);
            pen.line((9.0, 9.0), (9.0, 15.0));
            pen.line((6.0, 12.0), (12.0, 12.0));
        }
        _ => return false,
    }
    true
}
