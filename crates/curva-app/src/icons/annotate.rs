//! Icons: annotation commands that label or list what the model holds (Tag, Space, Table).

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn annotate(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "tag" => tag(pen),
        "space" => space(pen),
        "table" => table(pen),
        _ => return false,
    }
    true
}

/// A price tag: a pointed label with its hole marked, the label's point in the accent.
fn tag(pen: &Pen<'_>) {
    pen.path(
        &[
            (3.0, 5.0),
            (11.0, 5.0),
            (19.0, 13.0),
            (13.0, 19.0),
            (3.0, 11.0),
        ],
        true,
    );
    pen.ellipse((6.0, 8.0, 3.0, 3.0));
    pen.line_in((13.0, 19.0), (19.0, 19.0), pen.accent());
}

/// A room: its outline with a hatch inside it in the accent.
fn space(pen: &Pen<'_>) {
    pen.path(&[(3.0, 3.0), (19.0, 3.0), (19.0, 19.0), (3.0, 19.0)], true);
    pen.line_in((3.0, 13.0), (9.0, 7.0), pen.accent());
    pen.line_in((3.0, 19.0), (15.0, 7.0), pen.accent());
    pen.line_in((9.0, 19.0), (19.0, 9.0), pen.accent());
}

/// A schedule: a grid of rows and columns, its header row in the accent.
fn table(pen: &Pen<'_>) {
    pen.path(&[(3.0, 3.0), (19.0, 3.0), (19.0, 19.0), (3.0, 19.0)], true);
    pen.line_in((3.0, 8.0), (19.0, 8.0), pen.accent());
    pen.line((3.0, 13.0), (19.0, 13.0));
    pen.line((9.0, 8.0), (9.0, 19.0));
    pen.line((14.0, 8.0), (14.0, 19.0));
}
