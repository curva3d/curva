//! More curve icons, moved from curves.rs so that file stays under the size limit.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn curves_11(pen: &Pen<'_>, key: &str) -> bool {
    let thin = |w: f32| pen.width(w);
    match key {
        "reparameterize" => {
            pen.line((3.0, 14.0), (19.0, 14.0));
            for x in [3.0, 8.0, 14.0, 19.0] {
                pen.line_in((x, 11.0), (x, 17.0), thin(1.2));
            }
            pen.line_in((3.0, 6.0), (19.0, 6.0), pen.accent());
        }
        "makeuniform" => {
            pen.quad((3.0, 15.0), (11.0, 3.0), (19.0, 15.0));
            for x in [3.0, 7.0, 11.0, 15.0, 19.0] {
                pen.line_in((x, 18.0), (x, 20.0), pen.accent());
            }
        }
        "weight" => {
            pen.dashed_in(&[(3.0, 18.0), (11.0, 3.0), (19.0, 18.0)], thin(1.0));
            pen.quad((3.0, 18.0), (11.0, 3.0), (19.0, 18.0));
            pen.filled(
                &[(9.0, 1.5), (13.0, 1.5), (14.0, 6.0), (8.0, 6.0)],
                pen.accent().color,
            );
        }
        "section" | "contour" => {
            pen.cube(4.0, 6.0, 10.0);
            if key == "section" {
                pen.line_in((11.0, 2.0), (11.0, 20.0), pen.accent());
            } else {
                for y in [8.0, 12.0, 16.0] {
                    pen.line_in((2.0, y), (20.0, y), pen.accent());
                }
            }
        }
        "intersect" | "intersecttwosets" => {
            pen.ellipse((2.0, 5.0, 12.0, 12.0));
            pen.ellipse((8.0, 5.0, 12.0, 12.0));
            pen.line_in((11.0, 6.0), (11.0, 16.0), pen.accent());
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
            pen.quad_in((5.0, 17.5), (11.0, 14.0), (17.0, 18.5), pen.accent());
            if key == "offsetcrvonsrf" {
                pen.quad_in((6.0, 19.0), (12.0, 15.5), (18.0, 19.5), thin(1.0));
            }
            pen.dot(11.0, 6.0);
        }
        "silhouette" => {
            pen.ellipse((4.0, 4.0, 14.0, 14.0));
            pen.arc_in((4.0, 4.0, 14.0, 14.0), 0.0, 360.0, pen.accent());
            pen.ellipse((8.0, 8.0, 6.0, 3.0));
        }
        "dupfaceborder" => {
            pen.cube(4.0, 6.0, 11.0);
            pen.path_in(
                &[(4.0, 6.0), (10.0, 2.0), (21.0, 2.0), (15.0, 6.0)],
                true,
                pen.accent(),
            );
        }
        _ => return false,
    }
    true
}
