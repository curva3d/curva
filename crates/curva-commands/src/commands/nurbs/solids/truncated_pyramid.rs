//! The `TruncatedPyramid` command: a pyramid on a regular polygon with its top cut off. The top
//! is a polygon of the same number of sides, set by the radius typed or picked there.

use super::pyramid::picked_frame;
use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Curve, Point, cross, dot, sub, unit};
use std::f64::consts::TAU;

const SOLID: &str = "Solid";
const DIRECTION_CONSTRAINT: &str = "DirectionConstraint";
/// The ways the height direction is set, as Rhino 8 lists them for `TruncatedPyramid`.
const DIRECTIONS: [&str; 3] = ["None", "Vertical", "AroundCurve"];

/// `TruncatedPyramid`: a pyramid's base as `Pyramid` takes it (its centre, a corner, `NumSides`,
/// `Circumscribed`), then its height and the radius of its top. `DirectionConstraint` sets the
/// way up as for `Pyramid`; `Solid` closes the top and base.
#[derive(Default)]
pub struct TruncatedPyramid;

fn around(cx: &Context<'_>) -> bool {
    cx.name(DIRECTION_CONSTRAINT) == "AroundCurve"
}

/// The base's centre and the way up: the picked point and the construction plane's normal, or
/// the picked curve's point and tangent with `AroundCurve`.
fn base_frame(cx: &Context<'_>) -> Option<(Point, Point)> {
    let at = point(cx, 0)?;
    if around(cx) {
        picked_frame(cx, at)
    } else {
        Some((at, up(cx)))
    }
}

/// The corners of a regular polygon on the plane through `centre` with normal `normal`, its
/// first corner towards `corner`, and the radius to those corners.
fn corners(
    centre: Point,
    normal: Point,
    corner: Point,
    sides: usize,
    circumscribed: bool,
) -> Result<(Vec<Point>, f64), Message> {
    let toward = sub(corner, centre);
    let flat = sub(toward, normal.map(|v| v * dot(toward, normal)));
    let x = unit(flat).ok_or_else(|| Message::new("error.reference_point"))?;
    let y = cross(normal, x);
    let step = TAU / sides as f64;
    let mut radius = dot(flat, flat).sqrt();
    let mut start = 0.0;
    if circumscribed {
        radius /= (step / 2.0).cos();
        start = step / 2.0;
    }
    let points = (0..sides)
        .map(|i| {
            let angle = start + step * i as f64;
            plus(
                plus(centre, x, radius * angle.cos()),
                y,
                radius * angle.sin(),
            )
        })
        .collect();
    Ok((points, radius))
}

/// The steps for `DirectionConstraint=AroundCurve`: a point on a curve, the corner, the height
/// along the tangent there, then the radius at the top.
fn around_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let mut steps = vec![StepDef::pick("prompt.round.curve")];
    let Some(at) = point(cx, 0) else {
        return steps;
    };
    steps.push(StepDef::point("prompt.pyramid.corner").from(at));
    if point(cx, 1).is_some() {
        if let Some((centre, tangent)) = picked_frame(cx, at) {
            steps.push(StepDef::along("prompt.pyramid.height", centre, tangent));
            if cx.values.len() >= 3 {
                steps.push(StepDef::number("prompt.truncatedpyramid.top"));
            }
        }
    }
    steps
}

impl Recipe for TruncatedPyramid {
    const NAME: &'static str = "truncatedpyramid";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(DIRECTION_CONSTRAINT, "None"),
        OptionDef::whole("NumSides", 5, 3, 100),
        OptionDef::toggle("Circumscribed", false),
        OptionDef::toggle(SOLID, true),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == DIRECTION_CONSTRAINT).then(|| DIRECTIONS.iter().map(|&c| c.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if around(cx) {
            return around_steps(cx);
        }
        let mut steps = vec![StepDef::point("prompt.pyramid.centre")];
        let Some(c) = point(cx, 0) else {
            return steps;
        };
        steps.push(StepDef::point("prompt.pyramid.corner").from(c));
        if point(cx, 1).is_some() {
            let normal = up(cx);
            steps.push(StepDef::along("prompt.pyramid.height", c, normal));
            if cx.values.len() >= 3 {
                let top = plus(c, normal, height(cx, c, normal).unwrap_or(0.0));
                steps.push(StepDef::number("prompt.truncatedpyramid.top").from(top));
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some((centre, normal)), Some(corner)) = (base_frame(cx), point(cx, 1)) else {
            return Ok(Made::default());
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let sides = cx.number("NumSides").round().max(3.0) as usize;
        let (base_points, radius) =
            corners(centre, normal, corner, sides, cx.toggle("Circumscribed"))?;
        let base = Curve::polyline(base_points.clone(), true).map_err(|e| failed(&e))?;
        let (Some(high), Some(top)) = (
            height(cx, centre, normal),
            cx.values.get(3).and_then(Value::number),
        ) else {
            return Ok(Made {
                guides: vec![base],
                ..Made::default()
            });
        };
        if high.abs() <= 1e-9 || radius <= 1e-9 || top <= 1e-9 {
            return Err(Message::new("error.bad_distance"));
        }
        // The top is the base scaled about the centre to the radius typed, and moved up.
        let scale = top / radius;
        let top_centre = plus(centre, normal, high);
        let top_points: Vec<Point> = base_points
            .iter()
            .map(|p| plus(top_centre, sub(*p, centre), scale))
            .collect();
        let upper = Curve::polyline(top_points, true).map_err(|e| failed(&e))?;
        let body = Body::lofted(&[base, upper], cx.toggle(SOLID)).map_err(|e| failed(&e))?;
        Ok(Made {
            add: vec![Shape::Body(body)],
            message: Some(Message::new("done.truncatedpyramid")),
            ..Made::default()
        })
    }
}

/// The height along `normal` from `centre`, as a typed distance or a picked point.
fn height(cx: &Context<'_>, centre: Point, normal: Point) -> Option<f64> {
    match cx.values.get(2)? {
        Value::Point(p) => Some(dot(sub(*p, centre), normal)),
        Value::Number(h) => Some(*h),
        _ => None,
    }
}

fn failed(error: &curva_kernel::KernelError) -> Message {
    Message::with("error.geometry", vec![error.to_string()])
}
#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_square_top_on_a_square_base() {
        // Base square of diagonal 2 (area 2), height 3, top radius 0.5 (area 0.5): the frustum
        // holds h / 3 (A + a + sqrt(A a)) = 3.5.
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "truncatedpyramid",
                "NumSides",
                "4",
                "0,0",
                "1,0",
                "3",
                "0.5",
            ],
        );
        let volume = doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 3.5).abs() < 1e-6, "{volume}");
    }
}
