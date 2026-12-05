//! Commands against Rhino 8 itself (#514, the owner's rule: Rhino is the standard). Each case was
//! run in Rhino 8 with the same typed inputs through its own command line (`_-Command ...`, by the
//! Rhino MCP), and every object it left was measured: its extent, and a curve's length and whether
//! it is closed, or a solid's volume. Curva runs the same inputs here and must leave the same.
//!
//! To add a case: run it in Rhino 8 the same way, measure it the same way, and add a row. A case
//! that fails is a difference from Rhino: fix the command, never the numbers.
//!
//! Rhino remembers each command's options between runs and sessions, so a case that depends on
//! an option sets it explicitly in Rhino (`_Solid=_Yes`) rather than trusting its current value.
//! Only objects that can be seen are compared: Curva's live booleans keep their inputs inside the
//! result, hidden, where Rhino deletes them; both show one solid.

use curva_commands::Processor;
use curva_document::{Document, Shape};
use curva_kernel::Curve;

/// What is in the model before the command: nothing, a line from (0,0) to (10,0), a closed
/// 10 × 10 square at the origin, or an open polyline (0,0), (10,0), (10,10); whatever is there
/// is selected.
#[derive(Clone, Copy)]
enum Start {
    Empty,
    Line,
    Square,
    OpenL,
    TwoLines,
    TwoCircles,
    TwoBoxes,
    /// A 10 × 5 × 3 box at the origin, selected.
    Box,
}

/// One object as Rhino measured it: its extent's size and lowest corner, and its length and
/// closedness if it is a curve, or its volume if it is a closed solid.
#[derive(Debug, Clone, Copy)]
struct Measured {
    size: [f64; 3],
    min: [f64; 3],
    length: Option<f64>,
    closed: Option<bool>,
    volume: Option<f64>,
}

const fn curve(size: [f64; 3], min: [f64; 3], length: f64, closed: bool) -> Measured {
    Measured {
        size,
        min,
        length: Some(length),
        closed: Some(closed),
        volume: None,
    }
}

const fn solid(size: [f64; 3], min: [f64; 3], volume: f64) -> Measured {
    Measured {
        size,
        min,
        length: None,
        closed: None,
        volume: Some(volume),
    }
}

const fn surface(size: [f64; 3], min: [f64; 3]) -> Measured {
    Measured {
        size,
        min,
        length: None,
        closed: None,
        volume: None,
    }
}

const L: Measured = curve([10.0, 0.0, 0.0], [0.0, 0.0, 0.0], 10.0, false);
const SQ: Measured = curve([10.0, 10.0, 0.0], [0.0, 0.0, 0.0], 40.0, true);

/// The cases: a name, what the model starts with, what is typed (the command first), and what
/// Rhino 8 left, measured 21 and 22 November 2026.
fn cases() -> Vec<(&'static str, Start, Vec<&'static str>, Vec<Measured>)> {
    use Start::{Box, Empty, Line, OpenL, Square, TwoBoxes, TwoCircles, TwoLines};
    vec![
        (
            "line",
            Empty,
            vec!["line", "0,0,0", "10,5,0"],
            vec![curve([10.0, 5.0, 0.0], [0.0; 3], 11.1803, false)],
        ),
        (
            "polyline",
            Empty,
            vec!["polyline", "0,0,0", "10,0,0", "10,5,0", ""],
            vec![curve([10.0, 5.0, 0.0], [0.0; 3], 15.0, false)],
        ),
        (
            "polyline close",
            Empty,
            vec!["polyline", "0,0,0", "10,0,0", "10,5,0", "close"],
            vec![curve([10.0, 5.0, 0.0], [0.0; 3], 26.1803, true)],
        ),
        (
            "rectangle corners",
            Empty,
            vec!["rectangle", "0,0,0", "4,3,0"],
            vec![curve([4.0, 3.0, 0.0], [0.0; 3], 14.0, true)],
        ),
        (
            "rectangle center",
            Empty,
            vec!["rectangle", "center", "0,0,0", "4,3,0"],
            vec![curve([8.0, 6.0, 0.0], [-4.0, -3.0, 0.0], 28.0, true)],
        ),
        (
            "rectangle length",
            Empty,
            vec!["rectangle", "0,0,0", "10", "3"],
            vec![curve([10.0, 3.0, 0.0], [0.0; 3], 26.0, true)],
        ),
        (
            "circle",
            Empty,
            vec!["circle", "0,0,0", "5"],
            vec![curve([10.0, 10.0, 0.0], [-5.0, -5.0, 0.0], 31.4159, true)],
        ),
        (
            "circle diameter",
            Empty,
            vec!["circle", "0,0,0", "diameter", "10"],
            vec![curve([10.0, 10.0, 0.0], [-5.0, -5.0, 0.0], 31.4159, true)],
        ),
        (
            "circle 2point",
            Empty,
            vec!["circle", "2point", "0,0,0", "10,0,0"],
            vec![curve([10.0, 10.0, 0.0], [0.0, -5.0, 0.0], 31.4159, true)],
        ),
        (
            "arc centre",
            Empty,
            vec!["arc", "0,0,0", "5,0,0", "0,5,0"],
            vec![curve([5.0, 5.0, 0.0], [0.0; 3], 7.854, false)],
        ),
        (
            "ellipse",
            Empty,
            vec!["ellipse", "0,0,0", "6,0,0", "0,2,0"],
            vec![curve([12.0, 4.0, 0.0], [-6.0, -2.0, 0.0], 26.7298, true)],
        ),
        (
            "polygon",
            Empty,
            vec!["polygon", "0,0,0", "5,0,0"],
            vec![curve(
                [9.0451, 9.5106, 0.0],
                [-4.0451, -4.7553, 0.0],
                29.3893,
                true,
            )],
        ),
        (
            "box corners",
            Empty,
            vec!["box", "0,0,0", "4,2,0", "3"],
            vec![solid([4.0, 2.0, 3.0], [0.0; 3], 24.0)],
        ),
        (
            "sphere",
            Empty,
            vec!["sphere", "0,0,0", "5"],
            vec![solid([10.0; 3], [-5.0; 3], 523.599)],
        ),
        (
            "cylinder",
            Empty,
            vec!["cylinder", "0,0,0", "2", "5"],
            vec![solid([4.0, 4.0, 5.0], [-2.0, -2.0, 0.0], 62.832)],
        ),
        (
            "cone",
            Empty,
            vec!["cone", "0,0,0", "2", "5"],
            vec![solid([4.0, 4.0, 5.0], [-2.0, -2.0, 0.0], 20.944)],
        ),
        (
            "sphere 3point",
            Empty,
            vec!["sphere", "3point", "0,0,0", "10,0,0", "5,5,0"],
            vec![solid([10.0; 3], [0.0, -5.0, -5.0], 523.599)],
        ),
        (
            "sphere 4point",
            Empty,
            vec!["sphere", "4point", "0,0,0", "10,0,0", "5,5,0", "5,2,4"],
            vec![solid([10.0778; 3], [-0.0389, -5.0389, -5.6639], 535.918)],
        ),
        (
            "cylinder 2point",
            Empty,
            vec!["cylinder", "2point", "0,0,0", "4,0,0", "5"],
            vec![solid([4.0, 4.0, 5.0], [0.0, -2.0, 0.0], 62.832)],
        ),
        (
            "cylinder 3point",
            Empty,
            vec!["cylinder", "3point", "0,0,0", "4,0,0", "2,2,0", "5"],
            vec![solid([4.0, 4.0, 5.0], [0.0, -2.0, 0.0], 62.832)],
        ),
        (
            "cone 2point",
            Empty,
            vec!["cone", "2point", "0,0,0", "4,0,0", "5"],
            vec![solid([4.0, 4.0, 5.0], [0.0, -2.0, 0.0], 20.944)],
        ),
        (
            "cone 3point",
            Empty,
            vec!["cone", "3point", "0,0,0", "4,0,0", "2,2,0", "5"],
            vec![solid([4.0, 4.0, 5.0], [0.0, -2.0, 0.0], 20.944)],
        ),
        (
            "torus",
            Empty,
            vec!["torus", "0,0,0", "10", "2"],
            vec![solid([24.0, 24.0, 4.0], [-12.0, -12.0, -2.0], 789.568)],
        ),
        (
            "torus 2point",
            Empty,
            vec!["torus", "2point", "0,0,0", "20,0,0", "2"],
            vec![solid([24.0, 24.0, 4.0], [-2.0, -12.0, -2.0], 789.568)],
        ),
        (
            "torus 3point",
            Empty,
            vec!["torus", "3point", "0,0,0", "20,0,0", "10,10,0", "2"],
            vec![solid([24.0, 24.0, 4.0], [-2.0, -12.0, -2.0], 789.568)],
        ),
        (
            "move",
            Line,
            vec!["move", "0,0,0", "5,5,0"],
            vec![curve([10.0, 0.0, 0.0], [5.0, 5.0, 0.0], 10.0, false)],
        ),
        (
            "copy",
            Line,
            vec!["copy", "0,0,0", "0,5,0", "0,10,0", ""],
            vec![
                L,
                curve([10.0, 0.0, 0.0], [0.0, 5.0, 0.0], 10.0, false),
                curve([10.0, 0.0, 0.0], [0.0, 10.0, 0.0], 10.0, false),
            ],
        ),
        (
            "rotate",
            Line,
            vec!["rotate", "0,0,0", "90"],
            vec![curve([0.0, 10.0, 0.0], [0.0; 3], 10.0, false)],
        ),
        (
            "scale",
            Line,
            vec!["scale", "0,0,0", "2"],
            vec![curve([20.0, 0.0, 0.0], [0.0; 3], 20.0, false)],
        ),
        (
            "mirror",
            Line,
            vec!["mirror", "0,0,0", "0,1,0"],
            vec![curve([10.0, 0.0, 0.0], [-10.0, 0.0, 0.0], 10.0, false), L],
        ),
        (
            "offset",
            Line,
            vec!["offset", "2", "5,5,0"],
            vec![L, curve([10.0, 0.0, 0.0], [0.0, 2.0, 0.0], 10.0, false)],
        ),
        (
            "offset closed",
            Square,
            vec!["offset", "2", "5,5,0"],
            vec![SQ, curve([6.0, 6.0, 0.0], [2.0, 2.0, 0.0], 24.0, true)],
        ),
        // Rhino run with _Solid=_Yes and _Solid=_No set explicitly (Rhino remembers options).
        (
            "extrudecrv solid",
            Square,
            vec!["extrudecrv", "5"],
            vec![SQ, solid([10.0, 10.0, 5.0], [0.0; 3], 500.0)],
        ),
        (
            "extrudecrv open",
            Square,
            vec!["extrudecrv", "solid", "5"],
            vec![SQ, surface([10.0, 10.0, 5.0], [0.0; 3])],
        ),
        (
            "arraylinear",
            Line,
            vec!["arraylinear", "3", "0,0,0", "0,5,0"],
            vec![
                L,
                curve([10.0, 0.0, 0.0], [0.0, 5.0, 0.0], 10.0, false),
                curve([10.0, 0.0, 0.0], [0.0, 10.0, 0.0], 10.0, false),
            ],
        ),
        (
            "filletcorners square",
            Square,
            vec!["filletcorners", "2"],
            vec![curve([10.0, 10.0, 0.0], [0.0; 3], 36.5664, true)],
        ),
        (
            "filletcorners open polyline",
            OpenL,
            vec!["filletcorners", "2"],
            vec![curve([10.0, 10.0, 0.0], [0.0; 3], 19.1416, false)],
        ),
        (
            "scale1d",
            Line,
            vec!["scale1d", "0,0,0", "2", "1,0,0"],
            vec![curve([20.0, 0.0, 0.0], [0.0; 3], 20.0, false)],
        ),
        (
            "scale2d",
            Square,
            vec!["scale2d", "0,0,0", "2"],
            vec![curve([20.0, 20.0, 0.0], [0.0; 3], 80.0, true)],
        ),
        (
            "box center",
            Empty,
            vec!["box", "center", "0,0,0", "2,1,0", "3"],
            vec![solid([4.0, 2.0, 3.0], [-2.0, -1.0, 0.0], 24.0)],
        ),
        (
            "circle 3point",
            Empty,
            vec!["circle", "3point", "0,0,0", "10,0,0", "5,5,0"],
            vec![curve([10.0, 10.0, 0.0], [0.0, -5.0, 0.0], 31.4159, true)],
        ),
        (
            "rectangle 3point",
            Empty,
            vec!["rectangle", "3point", "0,0,0", "4,0,0", "4,3,0"],
            vec![curve([4.0, 3.0, 0.0], [0.0; 3], 14.0, true)],
        ),
        (
            "arc startpoint",
            Empty,
            vec!["arc", "startpoint", "0,0,0", "10,0,0", "5,5,0"],
            vec![curve([10.0, 5.0, 0.0], [0.0; 3], 15.708, false)],
        ),
        (
            "join",
            TwoLines,
            vec!["join"],
            vec![curve([10.0, 10.0, 0.0], [0.0; 3], 20.0, false)],
        ),
        (
            "explode",
            OpenL,
            vec!["explode"],
            vec![L, curve([0.0, 10.0, 0.0], [10.0, 0.0, 0.0], 10.0, false)],
        ),
        (
            "arraypolar",
            Line,
            vec!["arraypolar", "0,0,0", "4", "360"],
            vec![
                curve([10.0, 0.0, 0.0], [-10.0, 0.0, 0.0], 10.0, false),
                curve([0.0, 10.0, 0.0], [0.0, -10.0, 0.0], 10.0, false),
                curve([0.0, 10.0, 0.0], [0.0; 3], 10.0, false),
                L,
            ],
        ),
        (
            "loft",
            TwoCircles,
            vec!["loft"],
            vec![
                curve([10.0, 10.0, 0.0], [-5.0, -5.0, 0.0], 31.4159, true),
                surface([10.0, 10.0, 10.0], [-5.0, -5.0, 0.0]),
                curve([6.0, 6.0, 0.0], [-3.0, -3.0, 10.0], 18.8496, true),
            ],
        ),
        (
            "booleanunion",
            TwoBoxes,
            vec!["booleanunion"],
            vec![solid([3.0; 3], [0.0; 3], 15.0)],
        ),
        (
            "revolve line",
            Line,
            vec!["revolve", "0,-1,0", "10,-1,0", "fullcircle"],
            vec![surface([10.0, 2.0, 2.0], [0.0, -2.0, -1.0]), L],
        ),
        (
            "revolve square",
            Square,
            vec!["revolve", "-5,0,0", "-5,10,0", "fullcircle"],
            vec![solid([30.0, 10.0, 30.0], [-20.0, 0.0, -15.0], 6283.185), SQ],
        ),
        (
            "planarsrf",
            Square,
            vec!["planarsrf"],
            vec![SQ, surface([10.0, 10.0, 0.0], [0.0; 3])],
        ),
        (
            "pipe",
            Line,
            vec!["pipe", "1"],
            vec![solid([10.0, 2.0, 2.0], [0.0, -1.0, -1.0], 31.416), L],
        ),
        (
            "shear",
            Square,
            vec!["shear", "0,0,0", "10,0,0", "45"],
            vec![curve([10.0, 20.0, 0.0], [0.0; 3], 48.2843, true)],
        ),
        (
            "arc startpoint",
            Empty,
            vec!["arc", "startpoint", "0,0,0", "10,0,0", "5,5,0"],
            vec![curve([10.0, 5.0, 0.0], [0.0; 3], 15.708, false)],
        ),
        (
            "ellipse diameter",
            Empty,
            vec!["ellipse", "diameter", "0,0,0", "10,0,0", "5,3,0"],
            vec![curve([10.0, 6.0, 0.0], [0.0, -3.0, 0.0], 25.527, true)],
        ),
        (
            "polygon 6 inscribed",
            Empty,
            vec!["polygon", "numsides", "6", "0,0,0", "5,0,0"],
            vec![curve([10.0, 8.6603, 0.0], [-5.0, -4.3301, 0.0], 30.0, true)],
        ),
        (
            "polygon 6 circumscribed",
            Empty,
            vec![
                "polygon",
                "numsides",
                "6",
                "mode",
                "circumscribed",
                "0,0,0",
                "5,0,0",
            ],
            vec![curve(
                [10.0, 11.547, 0.0],
                [-5.0, -5.7735, 0.0],
                34.641,
                true,
            )],
        ),
        (
            "extrudecrvtapered",
            Square,
            vec!["extrudecrvtapered", "5"],
            vec![SQ, solid([10.0, 10.0, 5.0], [0.0; 3], 457.531)],
        ),
        (
            "box diagonal",
            Empty,
            vec!["box", "diagonal", "0,0,0", "4,2,3"],
            vec![solid([4.0, 2.0, 3.0], [0.0; 3], 24.0)],
        ),
        (
            "box 3point",
            Empty,
            vec!["box", "3point", "0,0,0", "4,0,0", "4,2,0", "3"],
            vec![solid([4.0, 2.0, 3.0], [0.0; 3], 24.0)],
        ),
        (
            "box vertical",
            Empty,
            vec!["box", "vertical", "0,0,0", "4,0,0", "4,0,2", "3"],
            vec![solid([4.0, 3.0, 2.0], [0.0, -3.0, 0.0], 24.0)],
        ),
        // Measured by the testing stream, 25 November 2026 (the rows below, to the end).
        (
            "line bothsides",
            Empty,
            vec!["line", "bothsides", "0,0,0", "10,0,0"],
            vec![curve([20.0, 0.0, 0.0], [-10.0, 0.0, 0.0], 20.0, false)],
        ),
        (
            "curve control points",
            Empty,
            vec!["curve", "0,0,0", "5,5,0", "10,0,0", "15,5,0", ""],
            vec![curve([15.0, 5.0, 0.0], [0.0; 3], 16.3414, false)],
        ),
        (
            "arc angle",
            Empty,
            vec!["arc", "0,0,0", "5,0,0", "90"],
            vec![curve([5.0, 5.0, 0.0], [0.0; 3], 7.854, false)],
        ),
        (
            "box typed lengths",
            Empty,
            vec!["box", "0,0,0", "10", "5", "3"],
            vec![solid([10.0, 5.0, 3.0], [0.0; 3], 150.0)],
        ),
        (
            "box enter uses the width",
            Empty,
            vec!["box", "0,0,0", "10,5,0", ""],
            vec![solid([10.0, 5.0, 5.0], [0.0; 3], 250.0)],
        ),
        (
            "truncatedcone",
            Empty,
            vec!["truncatedcone", "0,0,0", "3", "10", "1"],
            vec![solid([6.0, 6.0, 10.0], [-3.0, -3.0, 0.0], 136.1357)],
        ),
        (
            "plane",
            Empty,
            vec!["plane", "0,0,0", "10,5,0"],
            vec![surface([10.0, 5.0, 0.0], [0.0; 3])],
        ),
        (
            "tube",
            Empty,
            vec!["tube", "0,0,0", "3", "2", "10"],
            vec![solid([6.0, 6.0, 10.0], [-3.0, -3.0, 0.0], 157.0796)],
        ),
        (
            "ellipsoid, third axis typed",
            Empty,
            vec!["ellipsoid", "0,0,0", "5,0,0", "0,3,0", "2"],
            vec![solid([10.0, 6.0, 4.0], [-5.0, -3.0, -2.0], 125.6637)],
        ),
        (
            "helix",
            Empty,
            vec!["helix", "0,0,0", "0,0,10", "3"],
            vec![curve([6.0, 6.0, 10.0], [-3.0, -3.0, 0.0], 188.7604, false)],
        ),
        (
            "srfpt",
            Empty,
            vec!["srfpt", "0,0,0", "10,0,0", "10,10,3", "0,10,0"],
            vec![surface([10.0, 10.0, 3.0], [0.0; 3])],
        ),
        (
            "rotate3d about x",
            Box,
            vec!["rotate3d", "0,0,0", "10,0,0", "90"],
            vec![solid([10.0, 3.0, 5.0], [0.0, -3.0, 0.0], 150.0)],
        ),
        (
            "orient two points",
            Box,
            vec!["orient", "0,0,0", "10,0,0", "20,0,0", "20,10,0"],
            vec![solid([5.0, 10.0, 3.0], [15.0, 0.0, 0.0], 150.0)],
        ),
        (
            "scalenu box",
            Box,
            vec!["scalenu", "0,0,0", "2", "3", "1"],
            vec![solid([20.0, 15.0, 3.0], [0.0; 3], 900.0)],
        ),
        (
            "spiral",
            Empty,
            vec!["spiral", "0,0,0", "0,0,10", "5", "2"],
            vec![curve(
                [9.85, 9.7, 10.0],
                [-4.85, -4.775, 0.0],
                220.1759,
                false,
            )],
        ),
        (
            "conic, rho typed",
            Empty,
            vec!["conic", "0,0,0", "10,0,0", "5,5,0", "0.5"],
            vec![curve([10.0, 2.5, 0.0], [0.0; 3], 11.4779, false)],
        ),
        (
            "pyramid, five sides",
            Empty,
            vec!["pyramid", "0,0,0", "5,0,0", "10"],
            vec![solid([9.045, 9.51, 10.0], [-4.045, -4.755, 0.0], 198.1368)],
        ),
        (
            // Rhino 8, 25 November 2026: a degree-3 piece with control points (0,0) (2,3) (8,-3)
            // (10,0); the second handle is mirrored through its point.
            "handlecurve, two points with handles",
            Empty,
            vec!["handlecurve", "0,0,0", "2,3,0", "10,0,0", "12,3,0", ""],
            vec![curve(
                [10.0, 1.732, 0.0],
                [0.0, -0.866, 0.0],
                10.8485,
                false,
            )],
        ),
    ]
}

fn start(kind: Start) -> Document {
    let mut doc = Document::default();
    let add_all = |doc: &mut Document, shapes: Vec<Shape>| {
        let ids: Vec<u64> = shapes.into_iter().map(|s| doc.add_shape(s)).collect();
        doc.select(&ids);
    };
    match kind {
        Start::TwoLines => {
            add_all(
                &mut doc,
                vec![
                    Shape::Curve(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap()),
                    Shape::Curve(Curve::line([10.0, 0.0, 0.0], [10.0, 10.0, 0.0]).unwrap()),
                ],
            );
            return doc;
        }
        Start::TwoCircles => {
            add_all(
                &mut doc,
                vec![
                    Shape::Curve(Curve::circle([0.0; 3], 5.0).unwrap()),
                    Shape::Curve(Curve::circle([0.0, 0.0, 10.0], 3.0).unwrap()),
                ],
            );
            return doc;
        }
        Start::Box => {
            let body = curva_kernel::Body::cuboid([0.0; 3], [10.0, 5.0, 3.0]).unwrap();
            add_all(&mut doc, vec![Shape::Body(body)]);
            return doc;
        }
        Start::TwoBoxes => {
            add_all(
                &mut doc,
                vec![
                    Shape::Body(curva_kernel::Body::cuboid([0.0; 3], [2.0; 3]).unwrap()),
                    Shape::Body(curva_kernel::Body::cuboid([1.0; 3], [2.0; 3]).unwrap()),
                ],
            );
            return doc;
        }
        _ => {}
    }
    let shape = match kind {
        Start::Empty | Start::TwoLines | Start::TwoCircles | Start::TwoBoxes | Start::Box => {
            return doc;
        }
        Start::Line => Curve::line([0.0; 3], [10.0, 0.0, 0.0]),
        Start::Square => Curve::polyline(
            vec![
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
            ],
            true,
        ),
        Start::OpenL => Curve::polyline(vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]], false),
    };
    let id = doc.add(shape.unwrap());
    doc.select(&[id]);
    doc
}

/// What Curva left, measured as Rhino's objects were, in the same order (by lowest corner, then
/// size).
fn measured(doc: &Document) -> Vec<Measured> {
    let mut found: Vec<Measured> = doc
        .state()
        .objects
        .iter()
        // What can be seen, as Rhino's objects are: a live boolean's inputs stay inside it, hidden.
        .filter(|object| !object.hidden)
        .filter_map(|object| {
            let (lo, hi) = object.shape.bounds()?;
            let mut m = surface(std::array::from_fn(|i| hi[i] - lo[i]), lo);
            match &object.shape {
                Shape::Curve(curve) => {
                    m.length = curve.length().ok();
                    m.closed = curve.is_closed().ok();
                }
                Shape::Body(body) if body.is_solid() => m.volume = body.volume().ok(),
                _ => {}
            }
            Some(m)
        })
        .collect();
    let key = |m: &Measured| (m.min.map(round), m.size.map(round));
    found.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap());
    found
}

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Whether two measurements agree: extents within 0.01 (curves are measured by their samples),
/// lengths and volumes within 0.1%.
fn agrees(a: &Measured, b: &Measured) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() <= 1e-2;
    let close = |x: Option<f64>, y: Option<f64>| match (x, y) {
        (Some(x), Some(y)) => (x - y).abs() <= 1e-3 * y.abs().max(1.0),
        (None, None) => true,
        _ => false,
    };
    (0..3).all(|i| near(a.size[i], b.size[i]) && near(a.min[i], b.min[i]))
        && close(a.length, b.length)
        && a.closed == b.closed
        && close(a.volume, b.volume)
}

#[test]
fn commands_leave_what_rhino_8_leaves() {
    let mut differences = Vec::new();
    for (name, from, typed, rhino) in cases() {
        let mut doc = start(from);
        let mut processor = Processor::default();
        for line in &typed {
            processor.submit(&mut doc, line);
        }
        if processor.is_running() {
            processor.submit(&mut doc, "");
        }
        let curva = measured(&doc);
        let same =
            curva.len() == rhino.len() && curva.iter().zip(&rhino).all(|(c, r)| agrees(c, r));
        if !same {
            differences.push(format!(
                "{name} ({}):\n  Rhino 8: {rhino:?}\n  Curva:   {curva:?}",
                typed.join(" ")
            ));
        }
    }
    assert!(
        differences.is_empty(),
        "{} of {} cases differ from Rhino 8:\n{}",
        differences.len(),
        cases().len(),
        differences.join("\n")
    );
}
