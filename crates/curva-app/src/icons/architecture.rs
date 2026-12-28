//! Icons: architecture commands (the architecture stream's own file).

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn architecture(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "wall" => wall(pen),
        "door" => door(pen),
        "slab" => slab(pen),
        "roof"
        | "roofopening"
        | "roofchangeslopeangle"
        | "roofexplode"
        | "roofsubtract"
        | "roofadd"
        | "roofedge" => roof(pen),
        // A chair in plan: the seat square, the back across its far side, and the front edge.
        "furniture" => {
            pen.path(&[(5.0, 8.0), (17.0, 8.0), (17.0, 18.0), (5.0, 18.0)], true);
            pen.line((5.0, 6.0), (17.0, 6.0));
            pen.line_in((5.0, 18.0), (17.0, 18.0), pen.stroke());
        }
        // An element in plan: a tree's crown as a circle, with a short trunk and the turn tick.
        "element" => {
            pen.ellipse((5.0, 3.0, 12.0, 12.0));
            pen.line((11.0, 15.0), (11.0, 21.0));
            pen.line_in((11.0, 9.0), (17.0, 9.0), pen.stroke());
        }
        "window" => window(pen),
        "wallrectangle" => wall_rectangle(pen),
        "wallfromcurves" => wall_from_curves(pen),
        "wallsetpath" => wall_set_path(pen),
        "wallsplit" => wall_split(pen),
        "walljoin" => wall_join(pen),
        "walltrim" => wall_trim(pen),
        "wallextendto" => wall_extend_to(pen),
        "curtainwall" => curtain_wall(pen),
        "levels" => levels(pen),
        "column" => column(pen),
        "beam" => beam(pen),
        "renumbermarks" => renumber_marks(pen),
        "columnextend" => column_extend(pen, true),
        "unextendcolumns" => column_extend(pen, false),
        "beamcut" => beam_cut(pen),
        "joinbeams" => join_beams(pen),
        "profilefromcurve" => profile_from_curve(pen),
        "beamfromcurves" => beam_from_curves(pen),
        "selopenings" => sel_openings(pen),
        "opening" => opening(pen),
        _ => return false,
    }
    true
}

/// A wall in plan with a hole cut through it: the two ends of the wall and the opening between.
fn opening(pen: &Pen<'_>) {
    pen.line_in((2.0, 11.0), (7.0, 11.0), pen.stroke());
    pen.line_in((15.0, 11.0), (22.0, 11.0), pen.stroke());
    pen.path(&[(7.0, 8.0), (15.0, 8.0), (15.0, 14.0), (7.0, 14.0)], false);
}

/// The selection pointer with a door and a window beside it, for SelOpenings.
fn sel_openings(pen: &Pen<'_>) {
    pen.pointer();
    pen.path(
        &[(12.0, 6.0), (20.0, 6.0), (20.0, 20.0), (12.0, 20.0)],
        false,
    );
    pen.line_in((12.0, 13.0), (20.0, 13.0), pen.stroke());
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

/// A wall split in two: one line across, with the cut drawn as a tick at its middle.
fn wall_split(pen: &Pen<'_>) {
    pen.line_in((2.0, 11.0), (20.0, 11.0), pen.stroke());
    pen.line_in((11.0, 6.0), (11.0, 16.0), pen.stroke());
}

/// A wall joined to another at its middle, the two meeting.
fn wall_join(pen: &Pen<'_>) {
    pen.line_in((4.0, 11.0), (18.0, 11.0), pen.stroke());
    pen.line_in((11.0, 4.0), (11.0, 18.0), pen.stroke());
}

/// A wall with a gap cut in it by a line across it.
fn wall_trim(pen: &Pen<'_>) {
    pen.line_in((2.0, 11.0), (8.0, 11.0), pen.stroke());
    pen.line_in((14.0, 11.0), (20.0, 11.0), pen.stroke());
    pen.line_in((11.0, 4.0), (11.0, 18.0), pen.stroke());
}

/// A wall reaching a line at its end.
fn wall_extend_to(pen: &Pen<'_>) {
    pen.line_in((2.0, 11.0), (20.0, 11.0), pen.stroke());
    pen.line_in((20.0, 4.0), (20.0, 18.0), pen.stroke());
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

/// Numbered marks: a ring with a short stroke through it, then a second ring below.
fn renumber_marks(pen: &Pen<'_>) {
    pen.ring(8.0, 8.0);
    pen.ring(16.0, 16.0);
    pen.line_in((8.0, 4.0), (8.0, 12.0), pen.stroke());
}
/// A column in plan: a square, with its cross.
fn column(pen: &Pen<'_>) {
    pen.path(&[(6.0, 6.0), (16.0, 6.0), (16.0, 16.0), (6.0, 16.0)], true);
    pen.line((6.0, 6.0), (16.0, 16.0));
    pen.line((16.0, 6.0), (6.0, 16.0));
}

/// A beam in plan: a long bar.
fn beam(pen: &Pen<'_>) {
    pen.path(&[(2.0, 9.0), (20.0, 9.0), (20.0, 13.0), (2.0, 13.0)], true);
}

/// A closed profile, a diamond, centred.
fn profile_from_curve(pen: &Pen<'_>) {
    pen.path(
        &[(11.0, 3.0), (19.0, 11.0), (11.0, 19.0), (3.0, 11.0)],
        true,
    );
}

/// A beam with the curves it is drawn from, one above and one below.
fn beam_from_curves(pen: &Pen<'_>) {
    pen.path(&[(2.0, 9.0), (20.0, 9.0), (20.0, 13.0), (2.0, 13.0)], true);
    pen.line((2.0, 5.0), (20.0, 5.0));
    pen.line((2.0, 17.0), (20.0, 17.0));
}

/// A column with an arrow out of its top (`up`) or its bottom.
fn column_extend(pen: &Pen<'_>, up: bool) {
    pen.path(&[(7.0, 9.0), (15.0, 9.0), (15.0, 17.0), (7.0, 17.0)], true);
    let (tip, tail) = if up { (2.0, 9.0) } else { (20.0, 17.0) };
    pen.line((11.0, tail), (11.0, tip));
    let arrow = if up { 4.0 } else { -4.0 };
    pen.line((11.0, tip), (9.0, tip + arrow));
    pen.line((11.0, tip), (13.0, tip + arrow));
}

/// A beam with its end cut at an angle.
fn beam_cut(pen: &Pen<'_>) {
    pen.path(&[(2.0, 9.0), (16.0, 9.0), (20.0, 13.0), (2.0, 13.0)], true);
    pen.line((16.0, 9.0), (20.0, 13.0));
}

/// Two beams meeting at a corner in plan.
fn join_beams(pen: &Pen<'_>) {
    pen.path(
        &[
            (2.0, 9.0),
            (14.0, 9.0),
            (14.0, 2.0),
            (18.0, 2.0),
            (18.0, 13.0),
            (2.0, 13.0),
        ],
        true,
    );
}
fn roof(pen: &Pen<'_>) {
    pen.path(&[(2.0, 18.0), (11.0, 4.0), (20.0, 18.0)], false);
    pen.line((2.0, 18.0), (20.0, 18.0));
    pen.dot(11.0, 4.0);
}

