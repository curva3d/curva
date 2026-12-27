//! The icons as the owner's mockup draws them (27 December 2026): paths in a box of 24, written as
//! an SVG file writes them, drawn as fine lines with round corners and nothing filled. The bars,
//! the tabs and the commands the mockup shows take theirs from here; to change one, change its
//! path.

use eframe::egui::{Pos2, Shape, Stroke, pos2};
use kurbo::{BezPath, PathEl};

/// The box the paths are drawn in.
pub(super) const BOX: f32 = 24.0;
/// How wide their lines are in it.
pub(super) const LINE: f32 = 1.6;
/// How far a curve may stray from its lines, in the box: a tenth of a pixel in a button.
const STRAY: f64 = 0.1;

struct Drawing {
    /// A command in lower case, or a part of the window.
    name: &'static str,
    lines: &'static str,
    dashes: &'static str,
}

/// The shapes of the drawing `name` with lines of `stroke`, each point placed by `at`; nothing
/// when there is none of that name.
pub(super) fn shapes(name: &str, stroke: Stroke, at: impl Fn(f32, f32) -> Pos2) -> Vec<Shape> {
    let Some(drawing) = DRAWINGS.iter().find(|drawing| drawing.name == name) else {
        return Vec::new();
    };
    let mut shapes = Vec::new();
    for (points, closed) in runs(drawing.lines) {
        let points = points.into_iter().map(|p| at(p.x, p.y)).collect();
        shapes.push(if closed {
            Shape::closed_line(points, stroke)
        } else {
            Shape::line(points, stroke)
        });
    }
    let dash = at(2.0, 0.0) - at(0.0, 0.0);
    for (points, _) in runs(drawing.dashes) {
        let points: Vec<Pos2> = points.into_iter().map(|p| at(p.x, p.y)).collect();
        shapes.extend(Shape::dashed_line(&points, stroke, dash.x, dash.x));
    }
    shapes
}

/// The path `drawn` as runs of straight pieces, and whether each comes back to its start.
fn runs(drawn: &str) -> Vec<(Vec<Pos2>, bool)> {
    let path = BezPath::from_svg(drawn).unwrap_or_default();
    let mut runs: Vec<(Vec<Pos2>, bool)> = Vec::new();
    let point = |p: kurbo::Point| pos2(p.x as f32, p.y as f32);
    kurbo::flatten(&path, STRAY, |piece| match piece {
        PathEl::MoveTo(p) => runs.push((vec![point(p)], false)),
        PathEl::LineTo(p) => {
            if let Some((points, _)) = runs.last_mut() {
                points.push(point(p));
            }
        }
        PathEl::ClosePath => {
            if let Some((points, closed)) = runs.last_mut() {
                // Without the last point when it is the first again: two in one place draw a spike.
                let again =
                    points.len() > 1 && points[0].distance(points[points.len() - 1]) < STRAY as f32;
                if again {
                    points.pop();
                }
                *closed = true;
            }
        }
        // Flattening leaves only straight pieces.
        PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
    });
    runs
}

const DRAWINGS: &[Drawing] = &[
    Drawing {
        name: "panel",
        lines: "M6 4h12a3 3 0 0 1 3 3v10a3 3 0 0 1 -3 3h-12a3 3 0 0 1 -3 -3v-10a3 3 0 0 1 3 -3zM15 4v16",
        dashes: "",
    },
    Drawing {
        name: "select",
        lines: "M5 3l12 8.5-5.2 1 2.6 5.8-2.3 1-2.6-5.7L5 18z",
        dashes: "",
    },
    Drawing {
        name: "arc",
        lines: "M4 18a12 12 0 0 1 16-10",
        dashes: "",
    },
    Drawing {
        name: "beam",
        lines: "M3 9h18v6H3z",
        dashes: "",
    },
    Drawing {
        name: "box",
        lines: "M4 8h10v10h-10zM4 8l4-4h10l-4 4M14 8v10",
        dashes: "",
    },
    Drawing {
        name: "check",
        lines: "M5 12l4 4 8-9",
        dashes: "",
    },
    Drawing {
        name: "column",
        lines: "M9 3h6v18h-6z",
        dashes: "",
    },
    Drawing {
        name: "contour",
        lines: "M3 8c4-3 6 3 10 0s5-2 8 0M3 14c4-3 6 3 10 0s5-2 8 0",
        dashes: "",
    },
    Drawing {
        name: "copy",
        lines: "M10 8h8a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-8a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2zM16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3",
        dashes: "",
    },
    Drawing {
        name: "cross",
        lines: "M6 6l12 12M18 6L6 18",
        dashes: "",
    },
    Drawing {
        name: "cube",
        lines: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9",
        dashes: "",
    },
    Drawing {
        name: "curtainwall",
        lines: "M4 3h16v18h-16zM9 3v18M15 3v18",
        dashes: "",
    },
    Drawing {
        name: "curve",
        lines: "M3 17C7 3 14 21 21 6",
        dashes: "",
    },
    Drawing {
        name: "dim",
        lines: "M3 12h18M3 8v8M21 8v8",
        dashes: "",
    },
    Drawing {
        name: "distance",
        lines: "M3 17L17 3l4 4L7 21zM8 12l2 2M11 9l2 2M14 6l2 2",
        dashes: "",
    },
    Drawing {
        name: "door",
        lines: "M4 20h16M6 20V6h10M6 6a14 14 0 0 1 10 14",
        dashes: "",
    },
    Drawing {
        name: "extrudecrv",
        lines: "M4 11h10v9h-10zM4 11l4-4h10v9l-4 4M14 11l4-4",
        dashes: "",
    },
    Drawing {
        name: "eye",
        lines: "M2 12s4-6 10-6 10 6 10 6-4 6-10 6S2 12 2 12zM9.5 12a2.5 2.5 0 1 0 5.0 0a2.5 2.5 0 1 0 -5.0 0z",
        dashes: "",
    },
    Drawing {
        name: "fillet",
        lines: "M4 20V8a4 4 0 0 1 4-4h12",
        dashes: "",
    },
    Drawing {
        name: "fit",
        lines: "M4 9V5.5A1.5 1.5 0 0 1 5.5 4H9M15 4h3.5A1.5 1.5 0 0 1 20 5.5V9M20 15v3.5a1.5 1.5 0 0 1-1.5 1.5H15M9 20H5.5A1.5 1.5 0 0 1 4 18.5V15M10 9h4a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-4a1 1 0 0 1 1 -1z",
        dashes: "",
    },
    Drawing {
        name: "focus",
        lines: "M4 9V5.5A1.5 1.5 0 0 1 5.5 4H9M15 4h3.5A1.5 1.5 0 0 1 20 5.5V9M20 15v3.5a1.5 1.5 0 0 1-1.5 1.5H15M9 20H5.5A1.5 1.5 0 0 1 4 18.5V15",
        dashes: "",
    },
    Drawing {
        name: "home",
        lines: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
        dashes: "",
    },
    Drawing {
        name: "layer",
        lines: "M12 3l9 5-9 5-9-5zM3 13l9 5 9-5",
        dashes: "",
    },
    Drawing {
        name: "layer.change_object_layer",
        lines: "M5.5 4h5.0a1.5 1.5 0 0 1 1.5 1.5v5.0a1.5 1.5 0 0 1 -1.5 1.5h-5.0a1.5 1.5 0 0 1 -1.5 -1.5v-5.0a1.5 1.5 0 0 1 1.5 -1.5zM15 12.5l5 2.7-5 2.7-5-2.7zM15 5h3v4M16 7.5l2 2 2-2",
        dashes: "",
    },
    Drawing {
        name: "layer.copy_to_layer",
        lines: "M5.5 4h4.0a1.5 1.5 0 0 1 1.5 1.5v4.0a1.5 1.5 0 0 1 -1.5 1.5h-4.0a1.5 1.5 0 0 1 -1.5 -1.5v-4.0a1.5 1.5 0 0 1 1.5 -1.5zM14 7h5M16.5 4.5v5M14 13l6 3.2-6 3.2-6-3.2z",
        dashes: "",
    },
    Drawing {
        name: "layer.delete",
        lines: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
        dashes: "",
    },
    Drawing {
        name: "layer.filters",
        lines: "M4 6h16l-6.3 7v5.5l-3.4-1.8V13z",
        dashes: "",
    },
    Drawing {
        name: "layer.move_down",
        lines: "M12 5v13M6.5 12.5L12 18l5.5-5.5",
        dashes: "",
    },
    Drawing {
        name: "layer.move_up",
        lines: "M12 19V6M6.5 11.5L12 6l5.5 5.5",
        dashes: "",
    },
    Drawing {
        name: "layer.new",
        lines: "M11 5l7 3.8-7 3.8-7-3.8zM4 14l7 3.8M18 14v6M15 17h6",
        dashes: "",
    },
    Drawing {
        name: "layer.new_sublayer",
        lines: "M5 4v11h5M15 5l5 2.6-5 2.6-5-2.6zM17 13v6M14 16h6",
        dashes: "",
    },
    Drawing {
        name: "layer.tools",
        lines: "M4.3 12a0.7 0.7 0 1 0 1.4 0a0.7 0.7 0 1 0 -1.4 0zM11.3 12a0.7 0.7 0 1 0 1.4 0a0.7 0.7 0 1 0 -1.4 0zM18.3 12a0.7 0.7 0 1 0 1.4 0a0.7 0.7 0 1 0 -1.4 0z",
        dashes: "",
    },
    Drawing {
        name: "layer.up_one_parent",
        lines: "M19 18H9V7M5 11l4-4 4 4",
        dashes: "",
    },
    Drawing {
        name: "layouts.copy",
        lines: "M10 8h8a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-8a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2zM16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3",
        dashes: "",
    },
    Drawing {
        name: "layouts.new",
        lines: "M12 5v14M5 12h14",
        dashes: "",
    },
    Drawing {
        name: "layouts.new_folder",
        lines: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v3M3 7v10a2 2 0 0 0 2 2h7M18 14v6M15 17h6",
        dashes: "",
    },
    Drawing {
        name: "layouts.pictures",
        lines: "M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2zM3 16l5-5 4 4 3-3 6 5M14.5 9a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z",
        dashes: "",
    },
    Drawing {
        name: "line",
        lines: "M4 20L20 4M2.5 20a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0zM18.5 4a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
        dashes: "",
    },
    Drawing {
        name: "lock",
        lines: "M7 11h10a2 2 0 0 1 2 2v5a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-5a2 2 0 0 1 2 -2zM8 11V8a4 4 0 0 1 8 0v3",
        dashes: "",
    },
    Drawing {
        name: "mirror",
        lines: "M4 7v10l6-5zM20 7v10l-6-5z",
        dashes: "M12 3v18",
    },
    Drawing {
        name: "move",
        lines: "M12 3v18M3 12h18M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3",
        dashes: "",
    },
    Drawing {
        name: "offset",
        lines: "M7 7h10v10h-10z",
        dashes: "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2z",
    },
    Drawing {
        name: "orbit",
        lines: "M12 2.5l5 2.8v5.7l-5 2.8-5-2.8V5.3zM7 5.3l5 2.8 5-2.8M12 8.1v5.7M3 14.5c1 3.2 4.6 5 9 5s8-1.8 9-5M21.5 18.5l-.5-4-4 .8",
        dashes: "",
    },
    Drawing {
        name: "pin",
        lines: "M9 4h6l-1 6 3 3H7l3-3zM12 13v7",
        dashes: "",
    },
    Drawing {
        name: "plan",
        lines: "M4 4h16v16h-16zM4 12h8M12 4v8",
        dashes: "",
    },
    Drawing {
        name: "plus",
        lines: "M12 5v14M5 12h14",
        dashes: "",
    },
    Drawing {
        name: "print",
        lines: "M7 9V3h10v6M6 9h12a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2zM7 14h10v7H7z",
        dashes: "",
    },
    Drawing {
        name: "props",
        lines: "M4 7h9M17 7h3M4 17h3M11 17h9M13 7a2 2 0 1 0 4 0a2 2 0 1 0 -4 0zM7 17a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z",
        dashes: "",
    },
    Drawing {
        name: "railing",
        lines: "M4 18h16M4 14h16M6 18v-8M12 18v-8M18 18v-8M4 10h16",
        dashes: "",
    },
    Drawing {
        name: "rectangle",
        lines: "M4 6h16v12h-16z",
        dashes: "",
    },
    Drawing {
        name: "roof",
        lines: "M3 13L12 5l9 8M5 11v9h14v-9",
        dashes: "",
    },
    Drawing {
        name: "rotate",
        lines: "M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5",
        dashes: "",
    },
    Drawing {
        name: "scale",
        lines: "M4 14v6h6M20 10V4h-6M20 4l-7 7M4 20l7-7",
        dashes: "",
    },
    Drawing {
        name: "sheet",
        lines: "M6 3h9l4 4v14H6zM9 13h7M9 17h5",
        dashes: "",
    },
    Drawing {
        name: "slab",
        lines: "M3 14l9-5 9 5-9 5zM3 18l9 5 9-5",
        dashes: "",
    },
    Drawing {
        name: "spark",
        lines: "M12 3.5l2.2 6.3 6.3 2.2-6.3 2.2L12 20.5l-2.2-6.3L3.5 12l6.3-2.2z",
        dashes: "",
    },
    Drawing {
        name: "sphere",
        lines: "M4 12a8 8 0 1 0 16 0a8 8 0 1 0 -16 0zM4 12h16",
        dashes: "",
    },
    Drawing {
        name: "stair",
        lines: "M4 20h4v-4h4v-4h4V8h4",
        dashes: "",
    },
    Drawing {
        name: "text",
        lines: "M5 6V4h14v2M12 4v16M9 20h6",
        dashes: "",
    },
    Drawing {
        name: "trim",
        lines: "M4 4l16 16M4 20h6M14 4h6",
        dashes: "",
    },
    Drawing {
        name: "wall",
        lines: "M3 8h18M3 16h18M3 8v8M21 8v8",
        dashes: "",
    },
    Drawing {
        name: "window",
        lines: "M3 7h18v10h-18zM12 7v10M3 12h18",
        dashes: "",
    },
    Drawing {
        name: "workspaces",
        lines: "M4.5 3h5a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1 -1.5 1.5h-5a1.5 1.5 0 0 1 -1.5 -1.5v-5a1.5 1.5 0 0 1 1.5 -1.5zM14.5 3h5a1.5 1.5 0 0 1 1.5 1.5v2a1.5 1.5 0 0 1 -1.5 1.5h-5a1.5 1.5 0 0 1 -1.5 -1.5v-2a1.5 1.5 0 0 1 1.5 -1.5zM14.5 10h5a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1 -1.5 1.5h-5a1.5 1.5 0 0 1 -1.5 -1.5v-8a1.5 1.5 0 0 1 1.5 -1.5zM4.5 13h5a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1 -1.5 1.5h-5a1.5 1.5 0 0 1 -1.5 -1.5v-5a1.5 1.5 0 0 1 1.5 -1.5z",
        dashes: "",
    },
    Drawing {
        name: "zoom",
        lines: "M4 10.5a6.5 6.5 0 1 0 13 0a6.5 6.5 0 1 0 -13 0zM16 16l5 5",
        dashes: "",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_reads_and_stays_in_its_box() {
        for drawing in DRAWINGS {
            for path in [drawing.lines, drawing.dashes] {
                assert!(BezPath::from_svg(path).is_ok(), "{}", drawing.name);
                for (points, _) in runs(path) {
                    assert!(points.len() > 1, "{}", drawing.name);
                    let inside = |p: &Pos2| p.x.min(p.y) >= 1.0 && p.x.max(p.y) <= BOX - 1.0;
                    assert!(points.iter().all(inside), "{}: {points:?}", drawing.name);
                }
            }
        }
    }
}
