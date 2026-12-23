//! Icons: the SubD editing commands (the mesh stream's own file).

use super::mesh::grid;
use super::*;

/// The SubD editing commands: a cage of four faces, with what each does drawn in the accent
/// colour.
pub(super) fn subd_edit(pen: &Pen<'_>, key: &str) {
    if subd_edit_later(pen, key) {
        return;
    }
    match key {
        "stitch" => {
            // Two points of a cage pulled into one.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(
                &[(2.0, 20.0), (11.0, 14.0), (20.0, 20.0)],
                false,
                pen.stroke(),
            );
        }
        "crease" => {
            // A cage with one edge made sharp.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(11.0, 2.0), (11.0, 20.0)], false, pen.stroke());
        }
        "fill" => {
            // A cage with its hole closed by new faces.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(
                &[(6.0, 6.0), (16.0, 6.0), (16.0, 16.0), (6.0, 16.0)],
                true,
                pen.stroke(),
            );
        }
        "unweldedge" => {
            // A cage cut open along its middle edge.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(10.0, 2.0), (10.0, 20.0)], false, pen.stroke());
            pen.path_in(&[(12.0, 2.0), (12.0, 20.0)], false, pen.stroke());
        }
        "weldedge" => {
            // Two cage halves joined along their middle edge.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(11.0, 2.0), (11.0, 20.0)], false, pen.stroke());
            pen.path_in(&[(8.0, 11.0), (14.0, 11.0)], false, pen.stroke());
        }
        "removecrease" => {
            // A cage whose middle edge is smoothed into a curve.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(
                &[(11.0, 2.0), (14.0, 8.0), (14.0, 14.0), (11.0, 20.0)],
                false,
                pen.stroke(),
            );
        }
        _ => {}
    }
}

/// The later SubD editing commands' icons, drawn as `subd_edit` draws the first; whether `key` is one.
fn subd_edit_later(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "multipipe" => {
            // A pipe's cage round a bent line.
            pen.path_in(&[(3.0, 19.0), (3.0, 7.0), (19.0, 7.0)], false, pen.stroke());
            grid(pen, (1.0, 5.0), (21.0, 9.0), 2);
            grid(pen, (1.0, 9.0), (5.0, 21.0), 2);
        }
        "subdloft" => {
            // Two curves joined by a cage between them.
            grid(pen, (2.0, 5.0), (20.0, 17.0), 2);
            pen.path_in(&[(2.0, 5.0), (20.0, 5.0)], false, pen.stroke());
            pen.path_in(&[(2.0, 17.0), (20.0, 17.0)], false, pen.stroke());
        }
        "bevel" => {
            // A cage edge split into a narrow strip.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(9.5, 2.0), (9.5, 20.0)], false, pen.stroke());
            pen.path_in(&[(12.5, 2.0), (12.5, 20.0)], false, pen.stroke());
        }
        "offsetsubd" => {
            // A cage and a copy moved off it.
            grid(pen, (2.0, 8.0), (14.0, 20.0), 2);
            pen.path_in(
                &[(8.0, 2.0), (20.0, 2.0), (20.0, 14.0)],
                false,
                pen.stroke(),
            );
        }
        "insertpoint" => {
            // A cage with two new points on its edges, joined across a face.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(6.5, 2.0), (6.5, 11.0)], false, pen.stroke());
            pen.dot(6.5, 2.0);
            pen.dot(6.5, 11.0);
        }
        "mergefaces" => {
            // Two cage faces drawn as one.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(
                &[(2.0, 11.0), (20.0, 11.0), (20.0, 20.0), (2.0, 20.0)],
                true,
                pen.stroke(),
            );
        }
        "insertedge" => {
            // A cage with a new run of edges beside its middle one.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(14.0, 2.0), (14.0, 20.0)], false, pen.stroke());
        }
        "bridge" => {
            // Two cage strips joined by a row of faces.
            grid(pen, (2.0, 2.0), (20.0, 7.0), 2);
            grid(pen, (2.0, 15.0), (20.0, 20.0), 2);
            pen.path_in(&[(2.0, 7.0), (2.0, 15.0)], false, pen.stroke());
            pen.path_in(&[(20.0, 7.0), (20.0, 15.0)], false, pen.stroke());
        }
        _ => return false,
    }
    true
}
