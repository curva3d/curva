//! Icons: architecture commands (the architecture stream's own file).

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn architecture(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "wall" => wall(pen),
        "door" => door(pen),
        "slab" => slab(pen),
        "window" => window(pen),
        "wallrectangle" => wall_rectangle(pen),
        "wallfromcurves" => wall_from_curves(pen),
        "wallsetpath" => wall_set_path(pen),
        "levels" => levels(pen),
        "stair" => {
            // A stair from the side: four steps climbing right, the walking line accented.
            pen.path(
                &[
                    (2.0, 19.0),
                    (2.0, 15.0),
                    (7.0, 15.0),
                    (7.0, 11.0),
                    (12.0, 11.0),
                    (12.0, 7.0),
                    (17.0, 7.0),
                    (17.0, 3.0),
                    (20.0, 3.0),
                    (20.0, 19.0),
                ],
                true,
            );
            pen.line_in((4.0, 13.0), (17.0, 5.0), pen.accent());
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

/// A wall corner seen from above: an L of two thick walls, the mitre at the corner.
fn wall(pen: &Pen<'_>) {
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
    pen.line_in((2.0, 2.0), (7.0, 7.0), pen.stroke());
}

/// A door in plan: the wall on each side of the opening, the leaf open square to it
/// and its swing.
fn door(pen: &Pen<'_>) {
    pen.path(&[(2.0, 15.0), (5.0, 15.0), (5.0, 19.0), (2.0, 19.0)], true);
    pen.path(
        &[(17.0, 15.0), (20.0, 15.0), (20.0, 19.0), (17.0, 19.0)],
        true,
    );
    pen.line((5.0, 15.0), (5.0, 3.0));
    pen.arc_in((-7.0, 3.0, 24.0, 24.0), 0.0, 90.0, pen.stroke());
}

/// A window in plan: the wall on each side, the frame across and the glass line.
fn window(pen: &Pen<'_>) {
    pen.path(&[(2.0, 8.0), (5.0, 8.0), (5.0, 14.0), (2.0, 14.0)], true);
    pen.path(
        &[(17.0, 8.0), (20.0, 8.0), (20.0, 14.0), (17.0, 14.0)],
        true,
    );
    pen.line((5.0, 9.0), (17.0, 9.0));
    pen.line((5.0, 13.0), (17.0, 13.0));
    pen.line_in((5.0, 11.0), (17.0, 11.0), pen.stroke());
}

/// A room from above: thick walls all round, its two corners marked.
fn wall_rectangle(pen: &Pen<'_>) {
    pen.path(&[(2.0, 2.0), (20.0, 2.0), (20.0, 20.0), (2.0, 20.0)], true);
    pen.path(&[(6.0, 6.0), (16.0, 6.0), (16.0, 16.0), (6.0, 16.0)], true);
    pen.dot(2.0, 20.0);
    pen.dot(20.0, 2.0);
}

/// A thin polyline, dashed, with a thick wall laid along it.
fn wall_from_curves(pen: &Pen<'_>) {
    pen.dashed(&[(2.0, 6.0), (11.0, 6.0), (11.0, 16.0), (20.0, 16.0)], 1.0);
    pen.path_in(
        &[(2.0, 4.0), (13.0, 4.0), (13.0, 14.0), (20.0, 14.0)],
        false,
        pen.stroke(),
    );
    pen.path_in(
        &[(2.0, 8.0), (9.0, 8.0), (9.0, 18.0), (20.0, 18.0)],
        false,
        pen.stroke(),
    );
}

/// A wall laid along a bent path: the dashed path it takes, its own thick wall on it.
fn wall_set_path(pen: &Pen<'_>) {
    pen.dashed(&[(6.0, 20.0), (6.0, 6.0), (20.0, 6.0)], 1.0);
    pen.path_in(&[(2.0, 20.0), (2.0, 2.0), (20.0, 2.0)], false, pen.stroke());
}

/// Three floors seen from the side, the current one marked.
fn levels(pen: &Pen<'_>) {
    pen.line((2.0, 5.0), (20.0, 5.0));
    pen.line_in((2.0, 11.0), (20.0, 11.0), pen.stroke());
    pen.line((2.0, 17.0), (20.0, 17.0));
    pen.dot(2.0, 11.0);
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
    pen.line_in((12.0, 15.0), (12.0, 18.0), pen.stroke());
}
