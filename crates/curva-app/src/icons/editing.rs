//! Icons: visibility and editing.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn editing(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "hide" => pen.eye(false),
        "show" => pen.eye(true),
        // The selection pointer and a small open eye: what it picks is shown.
        "showselected" => {
            pen.pointer();
            pen.quad((8.0, 15.0), (14.0, 9.0), (20.0, 15.0));
            pen.quad((8.0, 15.0), (14.0, 21.0), (20.0, 15.0));
            pen.add(egui::Shape::circle_filled(
                pen.at((14.0, 15.0)),
                2.0 * pen.scale(),
                pen.ink,
            ));
        }
        "isolate" => {
            pen.eye(true);
            pen.dashed(
                &[
                    (2.0, 2.0),
                    (20.0, 2.0),
                    (20.0, 20.0),
                    (2.0, 20.0),
                    (2.0, 2.0),
                ],
                0.9,
            );
        }
        // A field with a caret: one value set for several objects.
        "setvalue" => {
            pen.rect(3.0, 7.0, 16.0, 8.0);
            pen.line_in((10.0, 11.0), (15.0, 11.0), pen.stroke());
        }
        "rename" => {
            pen.rect(3.0, 7.0, 16.0, 8.0);
            pen.line_in((14.0, 5.0), (14.0, 17.0), pen.stroke());
        }
        "history" => {
            pen.ellipse((4.0, 4.0, 14.0, 14.0));
            pen.line((11.0, 11.0), (11.0, 6.5));
            pen.line_in((11.0, 11.0), (14.5, 13.0), pen.stroke());
        }
        // A closed curve, the point it starts at, and the way it sets off.
        "crvseam" => {
            pen.ellipse((4.0, 4.0, 14.0, 14.0));
            pen.dot(18.0, 11.0);
            pen.arrow_head((16.0, 6.1), (17.7, 9.0), pen.stroke());
        }
        // The cross that Delete shares with DeleteLayout, which deletes a sheet.
        "delete" | "deletelayout" => {
            let taken = pen.faint();
            pen.line_in((6.0, 6.0), (16.0, 16.0), taken);
            pen.line_in((16.0, 6.0), (6.0, 16.0), taken);
        }
        "undo" | "redo" => {
            let back = key == "undo";
            let (start, tip) = if back { (0.0, 180.0) } else { (180.0, -180.0) };
            pen.arc((4.0, 6.0, 14.0, 12.0), start, tip);
            let end = if back { (4.0, 12.0) } else { (18.0, 12.0) };
            pen.arrow_head(end, (end.0, 8.0), pen.stroke());
        }
        "boundingbox" => {
            pen.dashed(
                &[
                    (3.0, 3.0),
                    (19.0, 3.0),
                    (19.0, 19.0),
                    (3.0, 19.0),
                    (3.0, 3.0),
                ],
                1.0,
            );
            pen.ellipse((6.0, 7.0, 10.0, 8.0));
            for (x, y) in [(3.0, 3.0), (19.0, 3.0), (19.0, 19.0), (3.0, 19.0)] {
                pen.dot(x, y);
            }
        }
        _ => return false,
    }
    true
}
