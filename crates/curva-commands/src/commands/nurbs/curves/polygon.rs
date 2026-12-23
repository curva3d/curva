//! The `Polygon` command, with Rhino 8's options as measured on 5 December 2026 (#931): `Mode`
//! circumscribed or inscribed, `Edge` from one side's two ends (with `Flip`), and `Star`.
//! `Vertical` (help: "Draws a polygon perpendicular to the construction plane.") stands the
//! polygon up through its centre and the corner's direction; `AroundCurve` (help: "Draws a polygon
//! perpendicular to a curve.") centres it on a picked point of a curve, then takes the radius.
//! Their steps are not confirmed in Rhino.

use super::support::*;
use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Curve, Point, cross, dot, sub, unit};
use std::f64::consts::{PI, TAU};

const SIDES: &str = "NumSides";
const MODE: &str = "Mode";
const CIRCUMSCRIBED: &str = "Circumscribed";
const INSCRIBED: &str = "Inscribed";
const EDGE: &str = "Edge";
const STAR: &str = "Star";
const FLIP: &str = "Flip";
const VERTICAL: &str = "Vertical";
const AROUND_CURVE: &str = "AroundCurve";

/// `Polygon`: a regular polygon from its centre and a corner (`Mode=Inscribed`) or the middle
/// of a side (`Mode=Circumscribed`); from one side's two ends (`Edge`); or a star (`Star`).
/// `NumSides` sets how many sides. Mode and NumSides are kept for the next run, Edge and Star
/// only for this one, as in Rhino.
#[derive(Default)]
pub struct Polygon;

/// How many sides, as set.
fn sides(cx: &Context<'_>) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let sides = cx.number(SIDES) as usize;
    sides
}

/// Whether `Mode` is circumscribed: the point picked is then the middle of a side.
fn circumscribed(cx: &Context<'_>) -> bool {
    cx.name(MODE).eq_ignore_ascii_case(CIRCUMSCRIBED)
}

/// The points answered so far, leaving out the Flips chosen between them.
fn points(cx: &Context<'_>) -> Vec<Point> {
    cx.values.iter().filter_map(Value::point).collect()
}

/// `count` corners around `c` in the drawing plane, `reach` from it, the first at `start` (an
/// angle from the plane's x direction), each `step` on from the last.
fn around(
    cx: &Context<'_>,
    c: Point,
    reach: f64,
    start: f64,
    step: f64,
    count: usize,
) -> Vec<Point> {
    around_on(c, cx.plane(), reach, start, step, count)
}

/// `count` corners around `c` in the plane with axes `[x, y]`, as `around`.
fn around_on(
    c: Point,
    [x, y]: [Point; 2],
    reach: f64,
    start: f64,
    step: f64,
    count: usize,
) -> Vec<Point> {
    (0..count)
        .map(|i| {
            let angle = start + step * i as f64;
            plus(plus(c, x, reach * angle.cos()), y, reach * angle.sin())
        })
        .collect()
}

/// How far `corner` is from `c` in the drawing plane, and at what angle from its x direction.
fn reach_and_angle(cx: &Context<'_>, c: Point, corner: Point) -> (f64, f64) {
    let [x, y] = cx.plane();
    let to = sub(corner, c);
    let (u, v) = (dot(to, x), dot(to, y));
    (u.hypot(v), v.atan2(u))
}

/// `Vertical`: the plane standing up through the centre and the corner's horizontal direction,
/// as axes `[across, up]`, with the corner's horizontal distance from the centre. `None` if the
/// corner is straight above the centre.
fn vertical_axes(cx: &Context<'_>, centre: Point, corner: Point) -> Option<([Point; 2], f64)> {
    let [x, y] = cx.plane();
    let up = cross(x, y);
    let to = sub(corner, centre);
    let height = dot(to, up);
    let flat = sub(to, std::array::from_fn(|i| up[i] * height));
    let reach = dot(flat, flat).sqrt();
    Some(([unit(flat)?, up], reach))
}

/// `AroundCurve`: a regular polygon centred on the picked point of the curve, perpendicular to the
/// curve there, its radius the number answered last.
fn around_made(cx: &Context<'_>, sides: usize) -> Result<Made, Message> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return Ok(Made::default());
    };
    let Some((_, curve)) = crate::commands::support::curves_of(cx.doc, ids)
        .into_iter()
        .next()
    else {
        return Ok(Made::default());
    };
    let (Some(at), Some(radius)) = (point(cx, 1), number(cx, 2)) else {
        return Ok(Made::default());
    };
    let Some((centre, axes)) = crate::commands::support::perpendicular_frame(&curve, at) else {
        return Err(Message::new("error.bad_radius"));
    };
    if radius <= 1e-9 {
        return Err(Message::new("error.bad_radius"));
    }
    let corners = around_on(centre, axes, radius, 0.0, TAU / sides as f64, sides);
    added(Curve::polyline(corners, true), "done.polygon")
}

/// The polygon on the side from `start` to `end`: its corners from `end` on, turning left in the
/// drawing plane (right with `flip`), the last being `start`, as Rhino's `Edge` makes them.
fn on_edge(
    cx: &Context<'_>,
    start: Point,
    end: Point,
    sides: usize,
    flip: bool,
) -> Option<Vec<Point>> {
    let side = sub(end, start);
    // Square to the side, in the drawing plane, as long as the side: a turn of a quarter.
    let left = cross(up(cx), side);
    let across = (dot(left, left) / dot(side, side)).sqrt();
    if !across.is_finite() || across <= 1e-9 {
        return None;
    }
    let left = left.map(|c| c / across);
    let turn = if flip { -TAU } else { TAU } / sides as f64;
    let mut corner = end;
    let mut corners = vec![end];
    for i in 1..sides {
        let angle = turn * i as f64;
        let step: Point = std::array::from_fn(|k| side[k] * angle.cos() + left[k] * angle.sin());
        corner = plus(corner, step, 1.0);
        corners.push(corner);
    }
    Some(corners)
}

/// The second radius Rhino gives a star when Enter is pressed, as a share of the first: the
/// corners of the regular star through every other corner (measured: 5 sides 0.381966, 6 sides
/// 0.57735, 7 sides 0.69202); a quarter for 3 and 4 sides, where that star does not exist.
pub(crate) fn automatic_star(sides: usize) -> f64 {
    if sides < 5 {
        0.25
    } else {
        (TAU / sides as f64).cos() / (PI / sides as f64).cos()
    }
}

impl Recipe for Polygon {
    const NAME: &'static str = "polygon";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::whole(SIDES, 5, 3, 100),
        OptionDef::name(MODE, INSCRIBED),
        OptionDef::mode(EDGE),
        OptionDef::mode(STAR),
        OptionDef::mode(VERTICAL),
        OptionDef::mode(AROUND_CURVE),
        OptionDef::act(FLIP),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == MODE).then(|| vec![CIRCUMSCRIBED.to_owned(), INSCRIBED.to_owned()])
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let at = point(cx, 0);
        match cx.mode {
            Some(AROUND_CURVE) => {
                let mut steps = vec![StepDef::objects("prompt.polygon.around").curves().one()];
                let Some(Value::Objects(ids)) = cx.values.first() else {
                    return steps;
                };
                let Some((_, curve)) = crate::commands::support::curves_of(cx.doc, ids)
                    .into_iter()
                    .next()
                else {
                    return steps;
                };
                steps.push(StepDef::point("prompt.polygon.around_point"));
                if let Some(at) = point(cx, 1) {
                    let centre = crate::commands::support::perpendicular_frame(&curve, at)
                        .map_or(at, |(centre, _)| centre);
                    steps.push(StepDef::number("prompt.polygon.radius").from(centre));
                }
                steps
            }
            Some(EDGE) => {
                let mut steps =
                    vec![StepDef::point("prompt.polygon.edge_start").offering(&[SIDES])];
                if let Some(start) = at {
                    // One end step for each Flip chosen, which answers it, and one for the end.
                    let end = || {
                        StepDef::point("prompt.polygon.edge_end")
                            .from(start)
                            .offering(&[SIDES, FLIP])
                    };
                    let flips = cx
                        .values
                        .iter()
                        .filter(|v| **v == Value::Word(FLIP))
                        .count();
                    steps.extend((0..=flips).map(|_| end()));
                }
                steps
            }
            Some(STAR) => {
                let mut steps =
                    vec![StepDef::point("prompt.polygon.star_centre").offering(&[SIDES])];
                if let Some(c) = at {
                    steps.push(
                        StepDef::point("prompt.polygon.star_corner")
                            .from(c)
                            .offering(&[SIDES]),
                    );
                    steps.push(
                        StepDef::number("prompt.polygon.star_radius")
                            .from(c)
                            .optional()
                            .offering(&[SIDES]),
                    );
                }
                steps
            }
            _ => {
                let (centre, second) = if circumscribed(cx) {
                    (
                        "prompt.polygon.centre_circumscribed",
                        "prompt.polygon.edge_middle",
                    )
                } else {
                    ("prompt.polygon.centre_inscribed", "prompt.polygon.corner")
                };
                let mut steps = vec![StepDef::point(centre).offering(&[
                    SIDES,
                    MODE,
                    EDGE,
                    STAR,
                    VERTICAL,
                    AROUND_CURVE,
                ])];
                steps.extend(at.map(|c| StepDef::point(second).from(c).offering(&[SIDES, MODE])));
                steps
            }
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let sides = sides(cx);
        if cx.mode == Some(AROUND_CURVE) {
            return around_made(cx, sides);
        }
        let points = points(cx);
        let (Some(&first), Some(&second)) = (points.first(), points.get(1)) else {
            return Ok(Made::default());
        };
        let corners = match cx.mode {
            Some(EDGE) => {
                let flips = cx
                    .values
                    .iter()
                    .filter(|v| **v == Value::Word(FLIP))
                    .count();
                on_edge(cx, first, second, sides, flips % 2 == 1)
                    .ok_or_else(|| Message::new("error.bad_radius"))?
            }
            Some(STAR) => {
                let (reach, start) = reach_and_angle(cx, first, second);
                // Typed, or picked or a position typed (its distance from the centre, as
                // Rhino), or Enter for the automatic one.
                let inner = number(cx, 2).unwrap_or(reach * automatic_star(sides));
                if reach <= 1e-9 || inner <= 1e-9 {
                    return Err(Message::new("error.bad_radius"));
                }
                let step = TAU / sides as f64;
                let outer = around(cx, first, reach, start, step, sides);
                let between = around(cx, first, inner, start + step / 2.0, step, sides);
                outer
                    .into_iter()
                    .zip(between)
                    .flat_map(|(a, b)| [a, b])
                    .collect()
            }
            _ => {
                let (axes, mut reach, mut start) = if cx.mode == Some(VERTICAL) {
                    let (axes, reach) = vertical_axes(cx, first, second)
                        .ok_or_else(|| Message::new("error.bad_radius"))?;
                    (axes, reach, 0.0)
                } else {
                    let (reach, start) = reach_and_angle(cx, first, second);
                    (cx.plane(), reach, start)
                };
                if circumscribed(cx) {
                    // The point picked is the middle of a side.
                    reach /= (PI / sides as f64).cos();
                    start += PI / sides as f64;
                }
                if reach <= 1e-9 {
                    return Err(Message::new("error.bad_radius"));
                }
                around_on(first, axes, reach, start, TAU / sides as f64, sides)
            }
        };
        added(Curve::polyline(corners, true), "done.polygon")
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;
    use std::f64::consts::PI;

    /// The corners of the polygon `steps` make, rounded to four places.
    fn corners(steps: &[&str]) -> Vec<[f64; 2]> {
        let mut doc = Document::default();
        run(&mut doc, steps);
        let Some(Curve::Polyline {
            points,
            closed: true,
        }) = doc.state().objects.last().and_then(|o| o.curve())
        else {
            panic!("no polygon from {steps:?}");
        };
        points
            .iter()
            .map(|p| [(p[0] * 1e4).round() / 1e4, (p[1] * 1e4).round() / 1e4])
            .map(|p| p.map(|c| if c == 0.0 { 0.0 } else { c }))
            .collect()
    }

    fn assert_corners(steps: &[&str], want: &[[f64; 2]]) {
        let got = corners(steps);
        assert_eq!(got.len(), want.len(), "{steps:?}: {got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!(
                (g[0] - w[0]).abs() < 1e-3 && (g[1] - w[1]).abs() < 1e-3,
                "{steps:?}: {got:?}"
            );
        }
    }

    /// Rhino 8, `_Polygon`, 5 December 2026 (#931): circumscribed from the middle of a side,
    /// inscribed from a corner, each corner in Rhino's order.
    #[test]
    fn circumscribed_and_inscribed_are_rhinos() {
        assert_corners(
            &[
                "polygon",
                "numsides",
                "6",
                "mode",
                "circumscribed",
                "0,0",
                "5,0",
            ],
            &[
                [5.0, 2.8868],
                [0.0, 5.7735],
                [-5.0, 2.8868],
                [-5.0, -2.8868],
                [0.0, -5.7735],
                [5.0, -2.8868],
            ],
        );
        assert_corners(
            &[
                "polygon",
                "numsides",
                "6",
                "mode",
                "inscribed",
                "0,0",
                "5,0",
            ],
            &[
                [5.0, 0.0],
                [2.5, 4.3301],
                [-2.5, 4.3301],
                [-5.0, 0.0],
                [-2.5, -4.3301],
                [2.5, -4.3301],
            ],
        );
        assert_corners(
            &[
                "polygon",
                "numsides",
                "5",
                "mode",
                "inscribed",
                "1,1",
                "4,3",
            ],
            &[
                [4.0, 3.0],
                [0.0249, 4.4712],
                [-2.6026, 1.1453],
                [-0.2515, -2.3814],
                [3.8292, -1.2351],
            ],
        );
    }

    /// Rhino 8, `_Polygon _Edge`, 5 December 2026 (#931): from the end, turning left of the side,
    /// or right after `Flip`.
    #[test]
    fn a_polygon_on_an_edge_is_rhinos() {
        assert_corners(
            &["polygon", "numsides", "6", "edge", "0,0", "5,0"],
            &[
                [5.0, 0.0],
                [7.5, 4.3301],
                [5.0, 8.6603],
                [0.0, 8.6603],
                [-2.5, 4.3301],
                [0.0, 0.0],
            ],
        );
        assert_corners(
            &["polygon", "numsides", "6", "edge", "0,0", "flip", "5,0"],
            &[
                [5.0, 0.0],
                [7.5, -4.3301],
                [5.0, -8.6603],
                [0.0, -8.6603],
                [-2.5, -4.3301],
                [0.0, 0.0],
            ],
        );
        assert_corners(
            &["polygon", "numsides", "5", "edge", "1,1", "4,5"],
            &[
                [4.0, 5.0],
                [1.1228, 9.0892],
                [-3.6554, 7.6165],
                [-3.7313, 2.6171],
                [1.0, 1.0],
            ],
        );
    }

    /// Rhino 8, `_Polygon _Star`, 5 December 2026 (#931): a typed second radius, a picked one
    /// (its distance only), and Enter for the automatic one.
    #[test]
    fn stars_are_rhinos() {
        assert_corners(
            &["polygon", "numsides", "5", "star", "0,0", "5,0", "2"],
            &[
                [5.0, 0.0],
                [1.618, 1.1756],
                [1.5451, 4.7553],
                [-0.618, 1.9021],
                [-4.0451, 2.9389],
                [-2.0, 0.0],
                [-4.0451, -2.9389],
                [-0.618, -1.9021],
                [1.5451, -4.7553],
                [1.618, -1.1756],
            ],
        );
        assert_corners(
            &["polygon", "numsides", "5", "star", "0,0", "5,0", "0,3"],
            &[
                [5.0, 0.0],
                [2.4271, 1.7634],
                [1.5451, 4.7553],
                [-0.9271, 2.8532],
                [-4.0451, 2.9389],
                [-3.0, 0.0],
                [-4.0451, -2.9389],
                [-0.9271, -2.8532],
                [1.5451, -4.7553],
                [2.4271, -1.7634],
            ],
        );
        assert_corners(
            &["polygon", "numsides", "5", "star", "0,0", "5,0", ""],
            &[
                [5.0, 0.0],
                [1.5451, 1.1226],
                [1.5451, 4.7553],
                [-0.5902, 1.8164],
                [-4.0451, 2.9389],
                [-1.9098, 0.0],
                [-4.0451, -2.9389],
                [-0.5902, -1.8164],
                [1.5451, -4.7553],
                [1.5451, -1.1226],
            ],
        );
        for (sides, inner) in [("3", 1.25), ("4", 1.25), ("6", 2.8868)] {
            let got = corners(&["polygon", "numsides", sides, "star", "0,0", "5,0", ""]);
            let r = got[1][0].hypot(got[1][1]);
            assert!((r - inner).abs() < 1e-3, "{sides} sides: {got:?}");
        }
    }

    #[test]
    fn edge_and_star_are_for_one_run_and_mode_is_kept() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "polygon",
                "numsides",
                "6",
                "mode",
                "circumscribed",
                "star",
                "0,0",
                "5,0",
                "",
            ],
        );
        run(&mut doc, &["polygon", "0,0", "5,0"]);
        let Some(Curve::Polyline { points, .. }) =
            doc.state().objects.last().and_then(|o| o.curve())
        else {
            panic!("no polygon");
        };
        // A hexagon again, circumscribed: the star was for its own run only.
        assert_eq!(points.len(), 6);
        assert!((points[0][1] - 2.8868).abs() < 1e-3, "{points:?}");
    }

    #[test]
    fn polygon_helix_and_spiral() {
        let mut doc = Document::default();
        run(&mut doc, &["polygon", "numsides", "6", "0,0", "10,0"]);
        let Some(Curve::Polyline {
            points,
            closed: true,
        }) = doc.state().objects[0].curve()
        else {
            panic!("no polygon");
        };
        assert_eq!(points.len(), 6);
        let mut doc = Document::default();
        run(&mut doc, &["helix", "0,0,0", "0,0,10", "3"]);
        let sample = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(sample.iter().all(|p| (p[0].hypot(p[1]) - 3.0).abs() < 0.2));
        let mut doc = Document::default();
        run(&mut doc, &["spiral", "flat", "0,0,0", "0,0,10", "1", "5"]);
        assert!(
            doc.state().objects[0]
                .curve()
                .unwrap()
                .sample()
                .unwrap()
                .iter()
                .all(|p| p[2].abs() < 1e-6)
        );
    }

    #[test]
    fn vertical_stands_up_through_the_corners_direction() {
        // a pentagon of radius 3 standing up in the XZ plane: its corners lie in y = 0
        let mut doc = Document::default();
        run(&mut doc, &["polygon", "vertical", "0,0,0", "3,0,0"]);
        let curve = doc.state().objects[0].curve().unwrap();
        assert!((curve.length().unwrap() - 10.0 * 3.0 * (PI / 5.0).sin()).abs() < 1e-6);
        assert!(curve.sample().unwrap().iter().all(|p| p[1].abs() < 1e-9));
    }

    #[test]
    fn around_a_curve_stands_perpendicular_with_its_centre_on_it() {
        // a circle of radius 5 in XY: at (5,0,0) it runs along Y, so the pentagon of radius 2
        // lies in the XZ plane, centred there
        let mut doc = Document::default();
        let ring = doc.add(
            curva_kernel::Curve::circle_on([0.0; 3], 5.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
                .unwrap(),
        );
        doc.select(&[ring]);
        run(&mut doc, &["polygon", "AroundCurve", "", "5,0,0", "2"]);
        let curve = doc.state().objects.last().unwrap().curve().unwrap();
        assert!((curve.length().unwrap() - 20.0 * (PI / 5.0).sin()).abs() < 1e-3);
        assert!(curve.sample().unwrap().iter().all(|p| p[1].abs() < 1e-3));
    }
}
