//! Icons: documentation commands (drawings and sections).

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn documentation(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "sectionline" => {
            // A section line in plan: a cut across the middle, an arrow-head at each end
            // showing the side the view looks towards.
            pen.line((2.0, 12.0), (22.0, 12.0));
            pen.line_in((2.0, 12.0), (5.0, 9.0), pen.stroke());
            pen.line_in((2.0, 12.0), (5.0, 15.0), pen.stroke());
            pen.line_in((22.0, 12.0), (19.0, 9.0), pen.stroke());
            pen.line_in((22.0, 12.0), (19.0, 15.0), pen.stroke());
        }
        "sectiondraw" => {
            // A section drawn: a sheet with its cut across the middle, the cut hatched.
            pen.path(&[(4.0, 3.0), (20.0, 3.0), (20.0, 21.0), (4.0, 21.0)], true);
            pen.line((4.0, 12.0), (20.0, 12.0));
            pen.line_in((8.0, 12.0), (8.0, 15.0), pen.stroke());
            pen.line_in((12.0, 12.0), (12.0, 15.0), pen.stroke());
            pen.line_in((16.0, 12.0), (16.0, 15.0), pen.stroke());
        }
        "levelmark" => {
            // A level mark: a level line, with a triangle pointing down to it.
            pen.line((2.0, 6.0), (22.0, 6.0));
            pen.path(&[(12.0, 9.0), (8.0, 17.0), (16.0, 17.0)], true);
        }
        "slopemark" => {
            // A slope mark: a sloping line, with an arrow down to it.
            pen.line((2.0, 8.0), (22.0, 18.0));
            pen.arrow((12.0, 2.0), (12.0, 12.5));
        }
        "findtext" => pen.magnifier(),
        "texthome" => {
            // A text "T" with a leader pulled back to its start point.
            pen.line((3.0, 5.0), (13.0, 5.0));
            pen.line((8.0, 5.0), (8.0, 17.0));
            pen.arrow((18.0, 18.0), (13.0, 13.0));
        }
        "aligntext" => {
            // Three lines of text sharing one left edge, with the edge drawn.
            pen.line((2.0, 3.0), (2.0, 21.0));
            pen.line((6.0, 6.0), (20.0, 6.0));
            pen.line((6.0, 11.0), (14.0, 11.0));
            pen.line((6.0, 16.0), (18.0, 16.0));
        }
        "dimjoin" => {
            // One dimension line from two: the ticks stay, the gap closes.
            pen.line((3.0, 8.0), (3.0, 16.0));
            pen.line((21.0, 8.0), (21.0, 16.0));
            pen.line_in((3.0, 12.0), (21.0, 12.0), pen.stroke());
        }
        "dimsplit" => {
            // One dimension line split in two, with a gap in the middle.
            pen.line((3.0, 8.0), (3.0, 16.0));
            pen.line((21.0, 8.0), (21.0, 16.0));
            pen.line_in((3.0, 12.0), (10.0, 12.0), pen.stroke());
            pen.line_in((14.0, 12.0), (21.0, 12.0), pen.stroke());
        }
        _ => return parameter(pen, key),
    }
    true
}

/// The icons of the custom-parameter commands (kept apart to keep `documentation` short).
fn parameter(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "addparameter" => {
            // A bracket with a plus: a value added to the list.
            pen.line((4.0, 4.0), (4.0, 20.0));
            pen.line((4.0, 20.0), (20.0, 20.0));
            pen.line((12.0, 8.0), (12.0, 16.0));
            pen.line((8.0, 12.0), (16.0, 12.0));
        }
        "renameparameter" => {
            // A tag with a pencil stroke beside it: the name changes, the value stays.
            pen.path(
                &[
                    (4.0, 4.0),
                    (14.0, 4.0),
                    (20.0, 12.0),
                    (14.0, 20.0),
                    (4.0, 20.0),
                ],
                true,
            );
            pen.line((8.0, 12.0), (14.0, 12.0));
        }
        "deleteparameter" => {
            // A bracket with a cross: a value taken out of the list.
            pen.line((4.0, 4.0), (4.0, 20.0));
            pen.line((4.0, 20.0), (20.0, 20.0));
            pen.line((10.0, 9.0), (16.0, 15.0));
            pen.line((16.0, 9.0), (10.0, 15.0));
        }
        _ => return false,
    }
    true
}
