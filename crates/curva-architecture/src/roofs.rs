//! Roofs drawn in Curva, built by OPO's `roof-pitched` object (spec `docs/specs/roofs.md`, steps 1
//! and 2).
//!
//! `roof-pitched` takes a rectangle with its sides along x and y. A rectangle drawn at any angle is
//! turned into that frame, built there, and turned back where it was drawn, the way a slab is
//! built where it stands. Each roof keeps its corners as its boundary.
//!
//! The asset `assets/RoofPitched/object.ifcx` is built from `opo-format/library` at
//! `objects/roof-pitched` with `opo build`, the way the wall and slab templates are built.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{BOUNDARY, OpoObject, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

/// The type key of a roof.
pub const ROOF_TYPE: &str = "IfcRoof";

/// The slope a new roof starts with, in degrees, as VisualARQ 3.2 starts it. The library's own
/// starting slope is 30.
pub const DEFAULT_SLOPE: f64 = 32.66;

/// The library's pitched roof (class template `IfcRoof`, CC0-1.0), built in.
const ROOF_OBJECT: &[u8] = include_bytes!("../assets/RoofPitched/object.ifcx");

/// The folder the built-in roof is cached in, and the name it goes by.
const ROOF_NAME: &str = "RoofPitched";

/// The built-in roof, loaded once.
pub(crate) fn roof_type() -> Result<&'static (Library, Object), WallError> {
    static ROOF: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&ROOF, || built_in(ROOF_NAME, ROOF_OBJECT))
}

/// A roof's own settings.
pub type Values = Map<String, Value>;

/// The settings of a roof of `form` (`shed`, `gable` or `hip`) at `slope` degrees: only what
/// differs from the type's own. The form is kept when it is not the type's gable; the slope is
/// always kept, since the type starts at 30 degrees.
#[must_use]
pub fn values(form: &str, slope: f64) -> Values {
    let mut values = Map::new();
    if form != "gable" {
        values.insert("form".to_owned(), json!(form));
    }
    values.insert("slope".to_owned(), json!(slope));
    values
}

/// The four corners of a rectangle at any angle, in plan, when `points` are four corners of one:
/// each side at a right angle to the next, and the figure with area. The corners keep their
/// order and their height, which must be the same for all four.
#[must_use]
pub fn rectangle(points: &[Point]) -> Option<[Point; 4]> {
    if points.len() != 4 {
        return None;
    }
    let [p0, p1, p2, p3] = [points[0], points[1], points[2], points[3]];
    if points.iter().any(|p| (p[2] - p0[2]).abs() > 1e-9) {
        return None;
    }
    let e1 = [p1[0] - p0[0], p1[1] - p0[1]];
    let e2 = [p3[0] - p0[0], p3[1] - p0[1]];
    let (l1, l2) = (e1[0].hypot(e1[1]), e2[0].hypot(e2[1]));
    if l1 < 1e-9 || l2 < 1e-9 {
        return None;
    }
    let square = (e1[0] * e2[0] + e1[1] * e2[1]).abs() <= 1e-6 * l1 * l2;
    let closes = (p2[0] - (p1[0] + e2[0])).hypot(p2[1] - (p1[1] + e2[1])) <= 1e-6 * (l1 + l2);
    (square && closes).then_some([p0, p1, p2, p3])
}

/// A rectangle turned into the frame `roof-pitched` takes: its first corner the origin, its first
/// side along x, and its corners in that frame, in plan, in the model's unit.
struct Frame {
    origin: Point,
    cos: f64,
    sin: f64,
    local: [[f64; 2]; 4],
}

impl Frame {
    fn of(corners: &[Point; 4]) -> Self {
        let p0 = corners[0];
        let (ex, ey) = (corners[1][0] - p0[0], corners[1][1] - p0[1]);
        let length = ex.hypot(ey);
        let (cos, sin) = (ex / length, ey / length);
        let local = corners.map(|p| {
            let (dx, dy) = (p[0] - p0[0], p[1] - p0[1]);
            [dx * cos + dy * sin, -dx * sin + dy * cos]
        });
        Self {
            origin: p0,
            cos,
            sin,
            local,
        }
    }
}

/// OPO's roof for this rectangle and these settings, built in the frame `roof-pitched` takes.
fn evaluate(frame: &Frame, values: &Values, unit: f64) -> Result<Evaluated<'static>, WallError> {
    let (library, roof) = roof_type()?;
    let boundary: Vec<Value> = frame
        .local
        .iter()
        .map(|q| json!([q[0] * unit / MM, q[1] * unit / MM]))
        .collect();
    let mut inputs = Map::new();
    inputs.insert(BOUNDARY.to_owned(), Value::Array(boundary));
    roof.evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// The solids of a roof on the rectangle `corners` (in plan, in the model's unit, at the height of
/// its corners) with these settings. `unit` is the model's unit in millimetres.
///
/// # Errors
///
/// When the corners are not a rectangle, or OPO refuses the settings, or a solid cannot be made.
pub fn solids(corners: &[Point], values: &Values, unit: f64) -> Result<Vec<Body>, WallError> {
    let corners = rectangle(corners)
        .ok_or_else(|| WallError("a roof's outline is a rectangle".to_owned()))?;
    let frame = Frame::of(&corners);
    let evaluated = evaluate(&frame, values, unit)?;
    // OPO's solids come in millimetres, at height zero, in the frame. Turned back and lifted, they
    // are where the rectangle was drawn; the rows are the transform, as the slabs use them.
    let k = 1.0 / unit;
    let (c, s) = (frame.cos, frame.sin);
    let to_model = [
        [c * k, s * k, 0.0, 0.0],
        [-s * k, c * k, 0.0, 0.0],
        [0.0, 0.0, k, 0.0],
        [frame.origin[0], frame.origin[1], corners[0][2], 1.0],
    ];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// Rebuilds each roof of `ids`, adding its copy to `out`, or its id and the reason to `failed`.
pub(crate) fn rebuild_each(
    doc: &Document,
    ids: &[u64],
    unit: f64,
    out: &mut Vec<Rebuilt>,
    failed: &mut Vec<(Vec<u64>, String)>,
) {
    for &id in ids {
        let made = doc.opo_object(id).map(|object| rebuild(id, object, unit));
        match made {
            Some(Ok(made)) => out.push(made),
            Some(Err(error)) => failed.push((vec![id], error.to_string())),
            None => {}
        }
    }
}

/// A roof object's copy, as the document keeps it.
///
/// # Errors
///
/// When the object has no rectangle, or as [`solids`].
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let corners = object
        .inputs
        .get(BOUNDARY)
        .ok_or_else(|| WallError(format!("roof {id} has no outline")))?;
    let shapes = solids(corners, &object.values, unit)?
        .into_iter()
        .map(Shape::Body)
        .collect();
    Ok(Rebuilt {
        object: id,
        key: format!("roof {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 10 by 6 metre rectangle turned by `angle_deg` about `origin`, in millimetres, at height 0.
    fn rectangle_mm(origin: [f64; 2], angle_deg: f64) -> Vec<Point> {
        let (c, s) = (angle_deg.to_radians().cos(), angle_deg.to_radians().sin());
        let at = |x: f64, y: f64| [origin[0] + x * c - y * s, origin[1] + x * s + y * c, 0.0];
        vec![
            at(0.0, 0.0),
            at(10000.0, 0.0),
            at(10000.0, 6000.0),
            at(0.0, 6000.0),
        ]
    }

    fn volume(solids: &[Body]) -> f64 {
        solids.iter().map(|b| b.volume().expect("a solid")).sum()
    }

    /// The plan extent of the solids: low and high corners.
    fn plan_extent(solids: &[Body]) -> ([f64; 2], [f64; 2]) {
        let bounds: Vec<_> = solids
            .iter()
            .filter_map(|b| curva_document::Shape::Body(b.clone()).bounds())
            .collect();
        let low = std::array::from_fn(|k| bounds.iter().map(|b| b.0[k]).fold(f64::MAX, f64::min));
        let high = std::array::from_fn(|k| bounds.iter().map(|b| b.1[k]).fold(f64::MIN, f64::max));
        (low, high)
    }

    #[test]
    fn a_gable_at_30_degrees_has_its_slopes_ridge_and_rise_from_the_library_sheet() {
        // The library's test values for a 10 by 6 m boundary at 30 degrees, with metres as the unit.
        let frame = Frame::of(&[
            [0.0; 3],
            [10.0, 0.0, 0.0],
            [10.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ]);
        let roof = evaluate(&frame, &values("gable", 30.0), 1000.0).expect("builds");
        let number = |expr: &str| {
            roof.value(expr)
                .expect("evaluates")
                .as_f64()
                .expect("number")
        };
        assert!((number("slopes_area") - 69.282).abs() < 1e-3);
        assert!((number("ridge_length") - 10.0).abs() < 1e-6);
        assert!((number("ridge_rise") - 1.732).abs() < 1e-3);
    }

    #[test]
    fn a_hip_at_30_degrees_has_a_ridge_four_metres_long() {
        let frame = Frame::of(&[
            [0.0; 3],
            [10.0, 0.0, 0.0],
            [10.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ]);
        let roof = evaluate(&frame, &values("hip", 30.0), 1000.0).expect("builds");
        let number = |expr: &str| {
            roof.value(expr)
                .expect("evaluates")
                .as_f64()
                .expect("number")
        };
        assert!((number("ridge_length") - 4.0).abs() < 1e-6);
        assert!((number("slopes_area") - 69.282).abs() < 1e-3);
    }

    #[test]
    fn a_rectangle_is_one_with_right_angles_and_refused_otherwise() {
        let square = rectangle_mm([0.0, 0.0], 37.0);
        assert!(rectangle(&square).is_some());
        let skewed = [
            [0.0, 0.0, 0.0],
            [10000.0, 0.0, 0.0],
            [11000.0, 6000.0, 0.0],
            [0.0, 6000.0, 0.0],
        ];
        assert!(rectangle(&skewed).is_none());
        assert!(rectangle(&square[..3]).is_none(), "three corners");
    }

    #[test]
    fn a_roof_at_an_odd_angle_is_where_its_rectangle_was_drawn() {
        // A 10 by 6 m rectangle turned by 37 degrees about (2, 3) m: its roof's plan extent is the
        // rectangle's own corners, not the axis-aligned box around them.
        let corners = rectangle_mm([2000.0, 3000.0], 37.0);
        let solids = solids(&corners, &values("gable", 30.0), 1.0).expect("builds");
        let (low, high) = plan_extent(&solids);
        let xs: Vec<f64> = corners.iter().map(|p| p[0]).collect();
        let ys: Vec<f64> = corners.iter().map(|p| p[1]).collect();
        let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
        let max = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
        assert!((low[0] - min(&xs)).abs() < 1e-3, "{low:?} {xs:?}");
        assert!((low[1] - min(&ys)).abs() < 1e-3, "{low:?} {ys:?}");
        assert!((high[0] - max(&xs)).abs() < 1e-3, "{high:?} {xs:?}");
        assert!((high[1] - max(&ys)).abs() < 1e-3, "{high:?} {ys:?}");
    }

    #[test]
    fn a_roof_at_an_odd_angle_has_the_volume_of_the_same_roof_on_the_axes() {
        let axis =
            solids(&rectangle_mm([0.0, 0.0], 0.0), &values("gable", 30.0), 1.0).expect("builds");
        let turned = solids(
            &rectangle_mm([2000.0, 3000.0], 37.0),
            &values("gable", 30.0),
            1.0,
        )
        .expect("builds");
        let (a, b) = (volume(&axis), volume(&turned));
        assert!((a - b).abs() / a < 1e-6, "{a} {b}");
    }

    #[test]
    fn a_roof_object_in_a_document_is_built() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let id = doc.add_opo(
            OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, rectangle_mm([0.0, 0.0], 37.0)),
        );
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }

    #[test]
    fn a_shed_at_10_degrees_has_the_slope_the_sheet_gives() {
        // A shed turned 10 degrees has the volume of the same shed on the axes.
        let axis =
            solids(&rectangle_mm([0.0, 0.0], 0.0), &values("shed", 10.0), 1.0).expect("builds");
        let turned =
            solids(&rectangle_mm([0.0, 0.0], 10.0), &values("shed", 10.0), 1.0).expect("builds");
        let (a, b) = (volume(&axis), volume(&turned));
        assert!((a - b).abs() / a < 1e-6, "{a} {b}");
    }

    #[test]
    fn a_rectangle_turned_a_quarter_turn_gives_the_same_slope_area() {
        // A gable turned a quarter turn is the same roof: the same volume.
        let axis =
            solids(&rectangle_mm([0.0, 0.0], 0.0), &values("gable", 30.0), 1.0).expect("builds");
        let quarter =
            solids(&rectangle_mm([0.0, 0.0], 90.0), &values("gable", 30.0), 1.0).expect("builds");
        let (a, b) = (volume(&axis), volume(&quarter));
        assert!((a - b).abs() / a < 1e-6, "{a} {b}");
    }
}
