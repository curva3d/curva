//! The later icon curves, moved out of `curves.rs` to keep each file under the size limit.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn curves_9(pen: &Pen<'_>, key: &str) -> bool {
    let thin = |w: f32| pen.width(w);
    match key {
        "slot" => {
            pen.line((7.0, 7.0), (15.0, 7.0));
            pen.line((7.0, 15.0), (15.0, 15.0));
            pen.arc((11.0, 7.0, 8.0, 8.0), -90.0, 180.0);
            pen.arc((3.0, 7.0, 8.0, 8.0), 90.0, 180.0);
            pen.dot(7.0, 11.0);
            pen.dot(15.0, 11.0);
        }
        "dupedge" => {
            pen.cube(4.0, 6.0, 9.0);
            pen.line_in((15.5, 4.0), (15.5, 13.0), pen.stroke());
            pen.line_in((19.0, 2.0), (19.0, 11.0), pen.stroke());
        }
        "parabola" => {
            pen.quad((3.0, 3.0), (11.0, 30.0), (19.0, 3.0));
            pen.dot(11.0, 16.5);
            pen.dot(11.0, 11.0);
        }
        "changedegree" => {
            pen.cubic((3.0, 17.0), (7.0, 3.0), (15.0, 3.0), (19.0, 17.0));
            pen.line_in((14.0, 15.0), (18.0, 15.0), pen.stroke());
            pen.line_in((14.0, 18.5), (18.0, 18.5), pen.stroke());
        }
        "handlecurve" => {
            pen.cubic((3.0, 17.0), (6.0, 5.0), (14.0, 5.0), (19.0, 15.0));
            pen.line_in((2.0, 9.0), (10.0, 5.0), thin(1.2));
            pen.dot(6.0, 7.0);
            pen.ring(2.0, 9.0);
            pen.ring(10.0, 5.0);
        }
        "sketch" => {
            pen.path(
                &[
                    (3.0, 15.0),
                    (5.0, 11.0),
                    (7.0, 13.0),
                    (9.0, 8.0),
                    (12.0, 11.0),
                    (14.0, 6.0),
                    (17.0, 9.0),
                ],
                false,
            );
            pen.line_in((15.0, 15.0), (19.0, 11.0), pen.stroke());
            pen.line_in((19.0, 11.0), (20.0, 12.0), pen.stroke());
        }
        "conic" => {
            pen.dashed_in(&[(3.0, 18.0), (11.0, 3.0), (19.0, 18.0)], thin(1.2));
            pen.quad((3.0, 18.0), (11.0, 3.0), (19.0, 18.0));
            pen.dot(11.0, 3.0);
        }
        "hyperbola" => {
            pen.quad((18.0, 3.0), (6.0, 11.0), (18.0, 19.0));
            pen.line_in((4.0, 11.0), (20.0, 11.0), thin(1.0));
            pen.dot(9.0, 11.0);
        }
        _ => return false,
    }
    true
}

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn curves_10(pen: &Pen<'_>, key: &str) -> bool {
    let fill = pen.ink.gamma_multiply(0.27);
    let thin = |w: f32| pen.width(w);
    match key {
        "blendcrv" => {
            pen.line((2.0, 16.0), (8.0, 16.0));
            pen.line((14.0, 6.0), (20.0, 6.0));
            pen.cubic_in(
                (8.0, 16.0),
                (12.0, 16.0),
                (10.0, 6.0),
                (14.0, 6.0),
                pen.stroke(),
            );
        }
        "offsetmultiple" => {
            pen.quad((3.0, 18.0), (11.0, 10.0), (19.0, 14.0));
            pen.line((3.0, 8.0), (10.0, 4.0));
            pen.dashed_in(&[(3.0, 13.0), (11.0, 5.0), (19.0, 9.0)], thin(1.2));
            pen.dashed_in(&[(5.0, 11.0), (12.0, 7.0)], thin(1.2));
        }
        "dupborder" => {
            let outline = [(5.0, 5.0), (17.0, 4.0), (18.0, 17.0), (4.0, 18.0)];
            pen.filled(&outline, fill);
            pen.path_in(&outline, true, pen.stroke());
        }
        "extend" => {
            pen.line((3.0, 15.0), (11.0, 11.0));
            pen.dashed_in(&[(11.0, 11.0), (17.0, 8.0)], thin(1.4));
            pen.line_in((18.0, 3.0), (18.0, 19.0), pen.stroke());
        }
        "fair" => {
            pen.path_in(
                &[
                    (3.0, 13.0),
                    (6.0, 9.0),
                    (8.0, 14.0),
                    (11.0, 8.0),
                    (14.0, 14.0),
                    (19.0, 10.0),
                ],
                false,
                thin(1.0),
            );
            pen.quad_in((3.0, 13.0), (11.0, 7.0), (19.0, 10.0), pen.stroke());
        }
        "curveboolean" => {
            pen.rect(3.0, 3.0, 10.0, 10.0);
            pen.rect(9.0, 9.0, 10.0, 10.0);
            pen.filled(
                &[(9.0, 9.0), (13.0, 9.0), (13.0, 13.0), (9.0, 13.0)],
                pen.stroke().color,
            );
        }
        "match" => {
            pen.cubic((2.0, 17.0), (6.0, 6.0), (10.0, 12.0), (12.0, 9.0));
            pen.line_in((12.0, 9.0), (20.0, 9.0), pen.stroke());
            pen.dot(12.0, 9.0);
        }
        "simplifycrv" => {
            pen.line((3.0, 17.0), (9.0, 17.0));
            pen.arc((7.0, 7.0, 12.0, 20.0), 180.0, 90.0);
            pen.dot(9.0, 17.0);
        }
        _ => return false,
    }
    true
}

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn curves_11(pen: &Pen<'_>, key: &str) -> bool {
    let thin = |w: f32| pen.width(w);
    match key {
        "reparameterize" => {
            pen.line((3.0, 14.0), (19.0, 14.0));
            for x in [3.0, 8.0, 14.0, 19.0] {
                pen.line_in((x, 11.0), (x, 17.0), thin(1.2));
            }
            pen.line_in((3.0, 6.0), (19.0, 6.0), pen.stroke());
        }
        "makeuniform" => {
            pen.quad((3.0, 15.0), (11.0, 3.0), (19.0, 15.0));
            for x in [3.0, 7.0, 11.0, 15.0, 19.0] {
                pen.line_in((x, 18.0), (x, 20.0), pen.stroke());
            }
        }
        "weight" => {
            pen.dashed_in(&[(3.0, 18.0), (11.0, 3.0), (19.0, 18.0)], thin(1.0));
            pen.quad((3.0, 18.0), (11.0, 3.0), (19.0, 18.0));
            pen.filled(
                &[(9.0, 1.5), (13.0, 1.5), (14.0, 6.0), (8.0, 6.0)],
                pen.stroke().color,
            );
        }
        "section" | "contour" => {
            pen.cube(4.0, 6.0, 10.0);
            if key == "section" {
                pen.line_in((11.0, 2.0), (11.0, 20.0), pen.stroke());
            } else {
                for y in [8.0, 12.0, 16.0] {
                    pen.line_in((2.0, y), (20.0, y), pen.stroke());
                }
            }
        }
        "intersect" | "intersecttwosets" => {
            pen.ellipse((2.0, 5.0, 12.0, 12.0));
            pen.ellipse((8.0, 5.0, 12.0, 12.0));
            pen.line_in((11.0, 6.0), (11.0, 16.0), pen.stroke());
        }
        "pull" | "project" => {
            pen.line((4.0, 4.0), (18.0, 4.0));
            pen.arrow((11.0, 6.0), (11.0, 13.0));
            pen.quad((2.0, 18.0), (11.0, 13.0), (20.0, 18.0));
        }
        "interpcrvonsrf" | "offsetcrvonsrf" => {
            pen.path(
                &[(2.0, 15.0), (16.0, 15.0), (20.0, 20.0), (6.0, 20.0)],
                true,
            );
            pen.quad_in((5.0, 17.5), (11.0, 14.0), (17.0, 18.5), pen.stroke());
            if key == "offsetcrvonsrf" {
                pen.quad_in((6.0, 19.0), (12.0, 15.5), (18.0, 19.5), thin(1.0));
            }
            pen.dot(11.0, 6.0);
        }
        "silhouette" => {
            pen.ellipse((4.0, 4.0, 14.0, 14.0));
            pen.arc_in((4.0, 4.0, 14.0, 14.0), 0.0, 360.0, pen.stroke());
            pen.ellipse((8.0, 8.0, 6.0, 3.0));
        }
        "dupfaceborder" => {
            pen.cube(4.0, 6.0, 11.0);
            pen.path_in(
                &[(4.0, 6.0), (10.0, 2.0), (21.0, 2.0), (15.0, 6.0)],
                true,
                pen.stroke(),
            );
        }
        _ => return false,
    }
    true
}
