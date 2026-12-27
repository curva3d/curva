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
        "addsolids" => add_solids(pen),
        "subtractsolids" => subtract_solids(pen),
        "extractsolids" => extract_solids(pen),
        "curtainwall" => curtain_wall(pen),
        "levels" => levels(pen),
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

/// A curtain wall in plan: the glass as a thin band, its mullions across it.
fn curtain_wall(pen: &Pen<'_>) {
    pen.path(&[(2.0, 9.0), (22.0, 9.0), (22.0, 15.0), (2.0, 15.0)], true);
    for x in [7.0, 12.0, 17.0] {
        pen.line_in((x, 9.0), (x, 15.0), pen.stroke());
    }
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

/// A wall in plan with a solid above it, to be added to the wall.
fn add_solids(pen: &Pen<'_>) {
    pen.path(
        &[(2.0, 14.0), (22.0, 14.0), (22.0, 19.0), (2.0, 19.0)],
        true,
    );
    pen.path(&[(8.0, 3.0), (16.0, 3.0), (16.0, 10.0), (8.0, 10.0)], true);
}

/// A wall in plan with a solid's outline dashed across it: the solid cut from the wall.
fn subtract_solids(pen: &Pen<'_>) {
    pen.path(
        &[(2.0, 14.0), (22.0, 14.0), (22.0, 19.0), (2.0, 19.0)],
        true,
    );
    pen.dashed(
        &[
            (8.0, 12.0),
            (16.0, 12.0),
            (16.0, 21.0),
            (8.0, 21.0),
            (8.0, 12.0),
        ],
        1.0,
    );
}

/// A wall in plan with a notch dashed in it and the solid lifted out above.
fn extract_solids(pen: &Pen<'_>) {
    pen.path(
        &[(2.0, 14.0), (22.0, 14.0), (22.0, 19.0), (2.0, 19.0)],
        true,
    );
    pen.dashed(&[(8.0, 14.0), (8.0, 19.0), (16.0, 19.0), (16.0, 14.0)], 1.0);
    pen.path(&[(8.0, 3.0), (16.0, 3.0), (16.0, 8.0), (8.0, 8.0)], true);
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
