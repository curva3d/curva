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
        "door" => {
            // A door in plan: the wall on each side of the opening, the leaf open square to it
            // and its swing.
            pen.path(&[(2.0, 15.0), (5.0, 15.0), (5.0, 19.0), (2.0, 19.0)], true);
            pen.path(
                &[(17.0, 15.0), (20.0, 15.0), (20.0, 19.0), (17.0, 19.0)],
                true,
            );
            pen.line((5.0, 15.0), (5.0, 3.0));
            pen.arc_in((-7.0, 3.0, 24.0, 24.0), 0.0, 90.0, pen.accent());
        }
        "slab" => slab(pen),
        "curtainwall" => {
            // A glazed wall in plan: the frames at each mullion, the glass between them accented.
            pen.path(&[(2.0, 8.0), (20.0, 8.0), (20.0, 14.0), (2.0, 14.0)], true);
            pen.line((8.0, 8.0), (8.0, 14.0));
            pen.line((14.0, 8.0), (14.0, 14.0));
            pen.line_in((8.0, 11.0), (14.0, 11.0), pen.accent());
        }
        "curtainpanel" => {
            // One glazed panel of a curtain wall in plan: its frame, and the glass between the two
            // mullions accented.
            pen.path(&[(2.0, 8.0), (20.0, 8.0), (20.0, 14.0), (2.0, 14.0)], true);
            pen.line_in((5.0, 11.0), (17.0, 11.0), pen.accent());
        }
        "window" => {
            // A window in plan: the wall on each side, the frame across and the glass line.
            pen.path(&[(2.0, 8.0), (5.0, 8.0), (5.0, 14.0), (2.0, 14.0)], true);
            pen.path(
                &[(17.0, 8.0), (20.0, 8.0), (20.0, 14.0), (17.0, 14.0)],
                true,
            );
            pen.line((5.0, 9.0), (17.0, 9.0));
            pen.line((5.0, 13.0), (17.0, 13.0));
            pen.line_in((5.0, 11.0), (17.0, 11.0), pen.accent());
        }
        "wallrectangle" => {
            // A room from above: thick walls all round, its two corners marked.
            pen.path(&[(2.0, 2.0), (20.0, 2.0), (20.0, 20.0), (2.0, 20.0)], true);
            pen.path(&[(6.0, 6.0), (16.0, 6.0), (16.0, 16.0), (6.0, 16.0)], true);
            pen.dot(2.0, 20.0);
            pen.dot(20.0, 2.0);
        }
        "wallfromcurves" => {
            // A thin polyline, dashed, with a thick wall laid along it.
            pen.dashed(&[(2.0, 6.0), (11.0, 6.0), (11.0, 16.0), (20.0, 16.0)], 1.0);
            pen.path_in(
                &[(2.0, 4.0), (13.0, 4.0), (13.0, 14.0), (20.0, 14.0)],
                false,
                pen.accent(),
            );
            pen.path_in(
                &[(2.0, 8.0), (9.0, 8.0), (9.0, 18.0), (20.0, 18.0)],
                false,
                pen.accent(),
            );
        }
        "wallsetpath" => {
            // A wall laid along a bent path: the dashed path it takes, its own thick wall on it.
            pen.dashed(&[(6.0, 20.0), (6.0, 6.0), (20.0, 6.0)], 1.0);
            pen.path_in(&[(2.0, 20.0), (2.0, 2.0), (20.0, 2.0)], false, pen.accent());
        }
        "levels" => {
            // Three floors seen from the side, the current one marked.
            pen.line((2.0, 5.0), (20.0, 5.0));
            pen.line_in((2.0, 11.0), (20.0, 11.0), pen.accent());
            pen.line((2.0, 17.0), (20.0, 17.0));
            pen.dot(2.0, 11.0);
        }
        _ => return false,
    }
    true
}

/// A floor seen from above and to one side: its top and the edge of its thickness.
fn slab(pen: &Pen<'_>) {
    pen.path(&[(2.0, 9.0), (10.0, 5.0), (20.0, 10.0), (12.0, 15.0)], true);
    pen.path(
        &[
            (2.0, 9.0),
            (2.0, 12.0),
            (12.0, 18.0),
            (20.0, 13.0),
            (20.0, 10.0),
        ],
        false,
    );
    pen.line_in((12.0, 15.0), (12.0, 18.0), pen.accent());
}
