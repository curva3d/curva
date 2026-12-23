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
use crate::roof_overhang;
use crate::slabs;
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

/// The least and most slope, in degrees, that OPO's roof takes: the limits of its `slope` input in
/// the asset (`assets/RoofPitched/object.ifcx`).
pub const MIN_SLOPE: f64 = 1.0;
/// See [`MIN_SLOPE`].
pub const MAX_SLOPE: f64 = 80.0;

/// The type a roof is given when none is typed.
pub const DEFAULT_TYPE: &str = "Default";

/// The library's pitched roof (class template `IfcRoof`, CC0-1.0), built in: version 0.3.0, which
/// takes no edge list. Roofs keep it until they are given an edge slope.
const ROOF_OBJECT: &[u8] = include_bytes!("../assets/RoofPitched/object.ifcx");

/// The folder the built-in roof is cached in, and the name it goes by.
const ROOF_NAME: &str = "RoofPitched";

/// `roof-pitched` 0.13.1, which takes an edge list (`edge_slopes`), built in beside 0.3.0.
const ROOF_OBJECT_013: &[u8] = include_bytes!("../assets/roof-pitched-0.13.1/object.ifcx");

/// The folder the 0.13.1 roof is cached in.
const ROOF_NAME_013: &str = "RoofPitched0131";

/// The settings key that names the object version a roof was made with. Not an OPO setting: it is
/// taken out before the roof is evaluated.
pub const OBJECT_KEY: &str = "object_version";

/// The version a roof takes once it has an edge slope.
pub const EDGE_VERSION: &str = "0.13.1";

/// The built-in roof a roof's settings name, loaded once per version: 0.3.0 unless the roof was
/// given an edge slope.
pub(crate) fn roof_type(values: &Values) -> Result<&'static (Library, Object), WallError> {
    static ROOF: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    static ROOF_013: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    if values.get(OBJECT_KEY).and_then(Value::as_str) == Some(EDGE_VERSION) {
        return cached(&ROOF_013, || built_in(ROOF_NAME_013, ROOF_OBJECT_013));
    }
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

/// Sets a roof's form to `form`: `shed`, `gable` or `hip`. Gable is the default, so it is left out
/// of the values. The slopes and the other settings stay as they are.
pub fn set_form(values: &mut Values, form: &str) {
    if form == "gable" {
        values.remove("form");
    } else {
        values.insert("form".to_owned(), json!(form));
    }
}

/// Sets a roof's slope to `slope` degrees and puts it back in angle mode: the ridge height that a
/// height-mode roof was given is dropped, so the slope is what decides the roof. Other settings
/// (form, reference, offsets, layers) stay as they are.
pub fn set_slope(values: &mut Values, slope: f64) {
    values.insert("slope".to_owned(), json!(slope));
    values.remove("slope_mode");
    values.remove("ridge_height");
}

/// Where a roof sits and how it stands, as the options give it. Each part is set only when given;
/// lengths are in metres and angles in degrees.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    /// The ridge's height above the boundary: the roof is then given by height, not by slope.
    pub ridge_height: Option<f64>,
    /// The `reference` of OPO's roof: `top`, `core_top`, `centre` or `bottom`.
    pub reference: Option<&'static str>,
    /// The offset from the storey's elevation.
    pub elevation_offset: Option<f64>,
    /// Whether the roof is load bearing; OPO's default is yes.
    pub load_bearing: bool,
    /// A gable's ridge: `x` (along the roof's own x axis), `y`, or `auto` (the longer side).
    pub ridge: Option<&'static str>,
}

/// Sets `placement` in `values` for a roof of `form`. The ridge applies to a gable only; a shed
/// and a hip have none, so it is left out for them.
pub fn place(form: &str, values: &mut Values, placement: &Placement) {
    if let Some(height) = placement.ridge_height {
        values.insert("slope_mode".to_owned(), json!("height"));
        values.insert("ridge_height".to_owned(), json!(height));
    }
    if let Some(reference) = placement.reference {
        values.insert("reference".to_owned(), json!(reference));
    }
    if let Some(offset) = placement.elevation_offset {
        values.insert("elevation_offset".to_owned(), json!(offset));
    }
    if !placement.load_bearing {
        values.insert("load_bearing".to_owned(), json!(false));
    }
    if let Some(along) = placement.ridge.filter(|_| form == "gable") {
        values.insert("ridge_along".to_owned(), json!(along));
    }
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

/// An outline turned into the frame `roof-pitched` takes: its first corner the origin, its first
/// side along x. Its points, and any hole's, are kept in that frame, in plan, in the model's unit.
struct Frame {
    origin: Point,
    cos: f64,
    sin: f64,
}

impl Frame {
    fn of(outline: &[Point]) -> Self {
        let p0 = outline[0];
        let (ex, ey) = (outline[1][0] - p0[0], outline[1][1] - p0[1]);
        let length = ex.hypot(ey);
        Self {
            origin: p0,
            cos: ex / length,
            sin: ey / length,
        }
    }

    /// A point of the plan in the frame: turned back by the frame's angle, from its origin.
    fn local(&self, p: Point) -> [f64; 2] {
        let (dx, dy) = (p[0] - self.origin[0], p[1] - self.origin[1]);
        [
            dx * self.cos + dy * self.sin,
            -dx * self.sin + dy * self.cos,
        ]
    }
}

/// OPO's roof for this outline, its holes and these settings, built in the frame `roof-pitched`
/// takes.
fn evaluate(
    outline: &[Point],
    holes: &[Vec<Point>],
    values: &Values,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    if outline.len() == 6
        && values
            .get("form")
            .and_then(Value::as_str)
            .unwrap_or("gable")
            != "hip"
    {
        return Err(WallError("an L-shaped roof is a hip".to_owned()));
    }
    let (library, roof) = roof_type(values)?;
    let frame = Frame::of(outline);
    let metres = |p: Point| {
        let q = frame.local(p);
        json!([q[0] * unit / MM, q[1] * unit / MM])
    };
    let mut inputs = Map::new();
    inputs.insert(
        BOUNDARY.to_owned(),
        Value::Array(outline.iter().map(|&p| metres(p)).collect()),
    );
    let holes: Vec<Value> = holes
        .iter()
        .map(|ring| Value::Array(ring.iter().map(|&p| metres(p)).collect()))
        .collect();
    inputs.insert("holes".to_owned(), Value::Array(holes));
    let mut settings = values.clone();
    settings.remove(OBJECT_KEY);
    settings.remove(roof_overhang::OVERHANG_KEY);
    roof.evaluate(library, &settings, &inputs, None)
        .map_err(failed)
}

/// The solids of a roof on `outline` (in plan, in the model's unit, at the height of its first
/// corner), with `holes` cut through every layer, and these settings. `unit` is the model's unit in
/// millimetres. The outline is a rectangle at any angle (four corners), or an L (six corners) for
/// a hip; OPO refuses any other shape.
///
/// # Errors
///
/// When the outline is neither, or OPO refuses the shape or the settings, or a solid cannot be made.
pub fn solids(
    outline: &[Point],
    holes: &[Vec<Point>],
    values: &Values,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let (moved, settings) = roof_overhang::overhung(outline, values, unit)?;
    let outline: &[Point] = &moved;
    let values: &Values = &settings;
    if outline.len() < 4 || (outline.len() == 4 && rectangle(outline).is_none()) {
        return Err(WallError(
            "a roof's outline is a rectangle, or an L for a hip".to_owned(),
        ));
    }
    let frame = Frame::of(outline);
    let evaluated = evaluate(outline, holes, values, unit)?;
    // OPO's solids come in millimetres, at height zero, in the frame. Turned back and lifted, they
    // are where the outline was drawn; the rows are the transform, as the slabs use them.
    let k = 1.0 / unit;
    let (c, s) = (frame.cos, frame.sin);
    let to_model = [
        [c * k, s * k, 0.0, 0.0],
        [-s * k, c * k, 0.0, 0.0],
        [0.0, 0.0, k, 0.0],
        [frame.origin[0], frame.origin[1], outline[0][2], 1.0],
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
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.inputs.get(&slabs::hole(n)).cloned())
        .collect();
    let built = object.values.clone();
    let (eaves, _) = roof_overhang::overhung(corners, &object.values, unit)?;
    let bodies = solids(corners, &holes, &built, unit)?;
    let ridges = ridge_edges(&bodies);
    let shapes = bodies.into_iter().map(Shape::Body).collect();
    Ok(Rebuilt {
        object: id,
        key: format!("roof {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: Some(plan_lines(&eaves, &holes, &ridges)),
    })
}

/// A roof's plan lines: its eaves (its outline, with any overhang), its holes and its ridges,
/// hips and valleys, each side a line between two corners, category `roof`. An L-shaped roof
/// keeps its inner corner, which a convex hull would lose.
fn plan_lines(
    eaves: &[Point],
    holes: &[Vec<Point>],
    ridges: &[(Point, Point)],
) -> curva_document::plan::PlanData {
    let rings = std::iter::once(eaves)
        .chain(holes.iter().map(Vec::as_slice))
        .flat_map(|ring| {
            let n = ring.len();
            (0..n).filter_map(move |i| curva_kernel::Curve::line(ring[i], ring[(i + 1) % n]).ok())
        });
    let ridge_lines = ridges
        .iter()
        .filter_map(|&(a, b)| curva_kernel::Curve::line(a, b).ok());
    let curves = rings
        .chain(ridge_lines)
        .map(|curve| curva_document::plan::PlanCurve {
            curve,
            role: curva_document::plan::PlanRole::Projected,
            category: "roof".to_owned(),
            level: curva_document::plan::Level::Medium,
            hatch: None,
        })
        .collect();
    curva_document::plan::PlanData {
        curves,
        ..curva_document::plan::PlanData::default()
    }
}

/// The roof's ridges, hips and valleys: the edges two sloping faces of the built roof share, where
/// their normals differ, seen from above. Faces that do not slope up (walls, the eaves' edges) are
/// left out, so an edge with only one sloping face beside it is not a ridge.
fn ridge_edges(bodies: &[Body]) -> Vec<(Point, Point)> {
    let mut edges: std::collections::BTreeMap<[i64; 6], Vec<(Point, Point, Point)>> =
        std::collections::BTreeMap::new();
    for body in bodies {
        let Ok(mesh) = body.mesh() else { continue };
        for tri in &mesh.triangles {
            let p = tri.map(|i| mesh.positions[i as usize]);
            let mut n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let len = dot(n, n).sqrt();
            if len < 1e-12 {
                continue;
            }
            let mut out = [0.0; 3];
            for &i in tri {
                let normal = mesh.normals[i as usize];
                out = [out[0] + normal[0], out[1] + normal[1], out[2] + normal[2]];
            }
            if dot(n, out) < 0.0 {
                n = [-n[0], -n[1], -n[2]];
            }
            let unit = [n[0] / len, n[1] / len, n[2] / len];
            if unit[2] <= 1e-9 {
                continue;
            }
            for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
                edges.entry(edge_key(a, b)).or_default().push((unit, a, b));
            }
        }
    }
    edges
        .values()
        .filter_map(|faces| match faces.as_slice() {
            [(n1, a, b), (n2, _, _)] if dot(*n1, *n2) < 1.0 - 1e-6 => {
                Some(([a[0], a[1], 0.0], [b[0], b[1], 0.0]))
            }
            _ => None,
        })
        .collect()
}

/// An edge's key: its two ends rounded to a micrometre, in either order.
fn edge_key(a: Point, b: Point) -> [i64; 6] {
    let round = |p: Point| p.map(|c| (c * 1e6).round() as i64);
    let (x, y) = (round(a), round(b));
    if x <= y {
        [x[0], x[1], x[2], y[0], y[1], y[2]]
    } else {
        [y[0], y[1], y[2], x[0], x[1], x[2]]
    }
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points at height 0 from plan pairs, in the order given.
    fn plan(points: &[[f64; 2]]) -> Vec<Point> {
        points.iter().map(|p| [p[0], p[1], 0.0]).collect()
    }

    /// The points turned by `angle_deg` about `origin`, in plan.
    fn turn(points: &[Point], origin: [f64; 2], angle_deg: f64) -> Vec<Point> {
        let (c, s) = (angle_deg.to_radians().cos(), angle_deg.to_radians().sin());
        points
            .iter()
            .map(|p| {
                [
                    origin[0] + p[0] * c - p[1] * s,
                    origin[1] + p[0] * s + p[1] * c,
                    p[2],
                ]
            })
            .collect()
    }

    /// A 10 by 6 metre rectangle turned by `angle_deg` about `origin`, in millimetres.
    fn rectangle_mm(origin: [f64; 2], angle_deg: f64) -> Vec<Point> {
        let rect = plan(&[[0.0, 0.0], [10000.0, 0.0], [10000.0, 6000.0], [0.0, 6000.0]]);
        turn(&rect, origin, angle_deg)
    }

    /// The library sheet's L: 10 by 10 m, arms 4 m wide, in metres.
    fn l_metres() -> Vec<Point> {
        plan(&[
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [4.0, 4.0],
            [4.0, 10.0],
            [0.0, 10.0],
        ])
    }

    fn number(roof: &Evaluated<'_>, expr: &str) -> f64 {
        roof.value(expr)
            .expect("evaluates")
            .as_f64()
            .expect("number")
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
        let rect = plan(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let roof = evaluate(&rect, &[], &values("gable", 30.0), 1000.0).expect("builds");
        assert!((number(&roof, "slopes_area") - 69.282).abs() < 1e-3);
        assert!((number(&roof, "ridge_length") - 10.0).abs() < 1e-6);
        assert!((number(&roof, "ridge_rise") - 1.732).abs() < 1e-3);
    }

    #[test]
    fn a_hip_at_30_degrees_has_a_ridge_four_metres_long() {
        let rect = plan(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let roof = evaluate(&rect, &[], &values("hip", 30.0), 1000.0).expect("builds");
        assert!((number(&roof, "ridge_length") - 4.0).abs() < 1e-6);
        assert!((number(&roof, "slopes_area") - 69.282).abs() < 1e-3);
    }

    #[test]
    fn an_l_hip_with_arms_of_4_metres_has_its_six_slopes_and_valley() {
        // The library sheet's L at 30 degrees: slopes together 73.901 m2, valley 2.828 m.
        let roof = evaluate(&l_metres(), &[], &values("hip", 30.0), 1000.0).expect("builds");
        assert!((number(&roof, "slopes_area") - 73.901).abs() < 1e-3);
        assert!((number(&roof, "valley_length") - 2.828).abs() < 1e-3);
    }

    #[test]
    fn an_l_that_is_not_a_hip_is_refused_by_opo() {
        assert!(evaluate(&l_metres(), &[], &values("gable", 30.0), 1000.0).is_err());
    }

    #[test]
    fn a_rectangle_is_one_with_right_angles_and_refused_otherwise() {
        let square = rectangle_mm([0.0, 0.0], 37.0);
        assert!(rectangle(&square).is_some());
        let skewed = plan(&[[0.0, 0.0], [10000.0, 0.0], [11000.0, 6000.0], [0.0, 6000.0]]);
        assert!(rectangle(&skewed).is_none());
        assert!(rectangle(&square[..3]).is_none(), "three corners");
    }

    #[test]
    fn a_roof_at_an_odd_angle_is_where_its_rectangle_was_drawn() {
        // A 10 by 6 m rectangle turned by 37 degrees about (2, 3) m: its roof's plan extent is the
        // rectangle's own corners, not the axis-aligned box around them.
        let corners = rectangle_mm([2000.0, 3000.0], 37.0);
        let solids = solids(&corners, &[], &values("gable", 30.0), 1.0).expect("builds");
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
        let axis = solids(
            &rectangle_mm([0.0, 0.0], 0.0),
            &[],
            &values("gable", 30.0),
            1.0,
        )
        .expect("builds");
        let turned = solids(
            &rectangle_mm([2000.0, 3000.0], 37.0),
            &[],
            &values("gable", 30.0),
            1.0,
        )
        .expect("builds");
        let (a, b) = (volume(&axis), volume(&turned));
        assert!((a - b).abs() / a < 1e-6, "{a} {b}");
    }

    #[test]
    fn an_l_at_an_odd_angle_is_where_it_was_drawn() {
        let corners = turn(
            &plan(&[
                [0.0, 0.0],
                [10000.0, 0.0],
                [10000.0, 4000.0],
                [4000.0, 4000.0],
                [4000.0, 10000.0],
                [0.0, 10000.0],
            ]),
            [2000.0, 3000.0],
            37.0,
        );
        let solids = solids(&corners, &[], &values("hip", 30.0), 1.0).expect("builds");
        let (low, high) = plan_extent(&solids);
        let xs: Vec<f64> = corners.iter().map(|p| p[0]).collect();
        let ys: Vec<f64> = corners.iter().map(|p| p[1]).collect();
        let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
        let max = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
        assert!((low[0] - min(&xs)).abs() < 1e-3 && (high[0] - max(&xs)).abs() < 1e-3);
        assert!((low[1] - min(&ys)).abs() < 1e-3 && (high[1] - max(&ys)).abs() < 1e-3);
    }

    #[test]
    fn a_hole_takes_its_area_out_of_every_layer() {
        // A 10 by 6 m rectangle with a 2 by 2 m hole: the net area is 56 m2 of the 60, so the
        // roof's volume is 56/60 of the same roof without the hole.
        let outline = rectangle_mm([0.0, 0.0], 0.0);
        let hole = plan(&[
            [4000.0, 2000.0],
            [6000.0, 2000.0],
            [6000.0, 4000.0],
            [4000.0, 4000.0],
        ]);
        let plain = solids(&outline, &[], &values("gable", 30.0), 1.0).expect("builds");
        let holed = solids(&outline, &[hole], &values("gable", 30.0), 1.0).expect("builds");
        let (a, b) = (volume(&plain), volume(&holed));
        assert!((b / a - 56.0 / 60.0).abs() < 1e-6, "{a} {b}");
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
    fn a_roof_object_in_a_document_is_built_with_its_holes() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let hole = plan(&[
            [4000.0, 2000.0],
            [6000.0, 2000.0],
            [6000.0, 4000.0],
            [4000.0, 4000.0],
        ]);
        let id = doc.add_opo(
            OpoObject::new(ROOF_TYPE)
                .with_input(BOUNDARY, rectangle_mm([0.0, 0.0], 0.0))
                .with_input(&slabs::hole(0), hole),
        );
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }

    #[test]
    fn a_shed_at_10_degrees_has_the_slope_the_sheet_gives() {
        // 60 m2 of boundary over cos 10 degrees: the sheet's 60.926 m2.
        let rect = plan(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let roof = evaluate(&rect, &[], &values("shed", 10.0), 1000.0).expect("builds");
        assert!((number(&roof, "slopes_area") - 60.926).abs() < 1e-3);
    }

    #[test]
    fn a_rectangle_turned_a_quarter_turn_gives_the_same_slope_area() {
        let axis = plan(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let quarter = plan(&[[0.0, 0.0], [0.0, 10.0], [-6.0, 10.0], [-6.0, 0.0]]);
        let a = evaluate(&axis, &[], &values("gable", 30.0), 1000.0).expect("builds");
        let b = evaluate(&quarter, &[], &values("gable", 30.0), 1000.0).expect("builds");
        assert!((number(&a, "slopes_area") - number(&b, "slopes_area")).abs() < 1e-6);
    }

    /// The lowest point of the solids, in millimetres (the test unit).
    fn lowest(solids: &[Body]) -> f64 {
        solids
            .iter()
            .flat_map(|body| body.mesh().expect("meshes").positions)
            .map(|p| p[2])
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_roof_on_an_upper_level_is_lifted_once_by_its_elevation_offset() {
        let outline: Vec<Point> = rectangle_mm([0.0, 0.0], 0.0)
            .iter()
            .map(|p| [p[0], p[1], 3000.0])
            .collect();
        let plain = solids(&outline, &[], &values("gable", 30.0), 1.0).expect("builds");
        let mut offset = values("gable", 30.0);
        offset.insert("elevation_offset".to_owned(), json!(0.5));
        let lifted = solids(&outline, &[], &offset, 1.0).expect("builds");
        let rise = lowest(&lifted) - lowest(&plain);
        assert!((rise - 500.0).abs() < 1.0, "lifted by {rise} mm, not 500");
    }
}

/// Gives edge `edge` (counted from 1 along the boundary) its own slope of `angle` degrees, 90 for a
/// gable edge. The roof becomes a slope for each edge (`by_edge`), and every other edge keeps its
/// own entry, or the roof's slope when it has none. An entry for this edge is replaced.
pub fn set_edge_slope(values: &mut Values, edge: u64, angle: f64) {
    values.insert("form".to_owned(), json!("by_edge"));
    let mut list: Vec<Value> = values
        .get("edge_slopes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    list.retain(|entry| entry.get(0).and_then(Value::as_u64) != Some(edge));
    list.push(json!([edge, angle]));
    values.insert("edge_slopes".to_owned(), Value::Array(list));
}

#[cfg(test)]
mod edge_slope_tests {
    use super::{set_edge_slope, values};
    use serde_json::json;

    #[test]
    fn an_edge_slope_makes_a_slope_for_each_edge_and_keeps_the_others() {
        let mut v = values("hip", 30.0);
        set_edge_slope(&mut v, 1, 45.0);
        set_edge_slope(&mut v, 3, 90.0);
        set_edge_slope(&mut v, 1, 40.0);
        assert_eq!(v["form"], "by_edge");
        assert_eq!(v["slope"], 30.0, "the roof's own slope stays");
        assert_eq!(v["edge_slopes"], json!([[3, 90.0], [1, 40.0]]));
    }
}

/// The gable ends of a gable roof on an axis-aligned rectangle, as edge numbers counted from 1
/// (edge n runs from point n to point n + 1, the last back to point 1). The ridge runs along `along`
/// (`x`, `y`, or `auto` for the longer side, as the object takes it), and the gable ends are the
/// edges at a right angle to it. `None` when the outline is not an axis-aligned rectangle.
#[must_use]
pub fn gable_ends(boundary: &[Point], along: &str) -> Option<Vec<u64>> {
    if boundary.len() != 4 {
        return None;
    }
    let (mut min_x, mut max_x) = (f64::MAX, f64::MIN);
    let (mut min_y, mut max_y) = (f64::MAX, f64::MIN);
    for p in boundary {
        min_x = min_x.min(p[0]);
        max_x = max_x.max(p[0]);
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
    }
    let along_x = match along {
        "x" => true,
        "y" => false,
        _ => max_x - min_x >= max_y - min_y,
    };
    let mut ends = Vec::new();
    for n in 0..4 {
        let (a, b) = (boundary[n], boundary[(n + 1) % 4]);
        let vertical = (a[0] - b[0]).abs() < 1e-9;
        let horizontal = (a[1] - b[1]).abs() < 1e-9;
        if !vertical && !horizontal {
            return None;
        }
        if (along_x && vertical) || (!along_x && horizontal) {
            ends.push(n as u64 + 1);
        }
    }
    Some(ends)
}

/// Why a roof cannot take one edge's own slope. Each has a message key in the locale file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeRefusal {
    /// The roof is set by its ridge height, not its slope.
    Height,
    /// A shed roof, whose edges are not yet written as a list.
    Shed,
    /// A gable on an outline that is not an axis-aligned rectangle.
    Rectangle,
}

impl EdgeRefusal {
    /// The message key of this refusal.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Height => "error.roofedge.height",
            Self::Shed => "error.roofedge.shed",
            Self::Rectangle => "error.roofedge.rectangle",
        }
    }
}

/// Gives boundary edge `edge` its own slope of `angle` degrees, 90 for a gable end, so only that
/// edge changes. A gable's two gable ends are written into the list first, so giving one side
/// another slope keeps the gables. A hip roof needs nothing more. A shed roof, and a roof set by
/// its ridge height, are refused, and nothing is written then.
///
/// # Errors
///
/// The [`EdgeRefusal`] that says why the roof refuses.
pub fn edge_slope(
    values: &mut Values,
    boundary: &[Point],
    edge: u64,
    angle: f64,
) -> Result<(), EdgeRefusal> {
    if values.get("slope_mode").and_then(Value::as_str) == Some("height") {
        return Err(EdgeRefusal::Height);
    }
    let form = values
        .get("form")
        .and_then(Value::as_str)
        .unwrap_or("gable")
        .to_owned();
    match form.as_str() {
        "shed" => Err(EdgeRefusal::Shed),
        "gable" => {
            let along = values
                .get("ridge_along")
                .and_then(Value::as_str)
                .unwrap_or("auto")
                .to_owned();
            let Some(ends) = gable_ends(boundary, &along) else {
                return Err(EdgeRefusal::Rectangle);
            };
            for end in ends.into_iter().filter(|end| *end != edge) {
                set_edge_slope(values, end, 90.0);
            }
            set_edge_slope(values, edge, angle);
            values.insert(OBJECT_KEY.to_owned(), json!(EDGE_VERSION));
            Ok(())
        }
        _ => {
            set_edge_slope(values, edge, angle);
            values.insert(OBJECT_KEY.to_owned(), json!(EDGE_VERSION));
            Ok(())
        }
    }
}

#[cfg(test)]
mod edge_rule_tests {
    use super::{edge_slope, gable_ends, values};
    use serde_json::json;

    const RECT: [[f64; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 6.0, 0.0],
        [0.0, 6.0, 0.0],
    ];

    #[test]
    fn a_gable_on_the_longer_side_has_its_ends_on_the_short_sides() {
        assert_eq!(gable_ends(&RECT, "auto"), Some(vec![2, 4]));
        assert_eq!(gable_ends(&RECT, "x"), Some(vec![2, 4]));
        assert_eq!(gable_ends(&RECT, "y"), Some(vec![1, 3]));
    }

    #[test]
    fn a_skew_outline_has_no_gable_ends() {
        let skew = [
            [0.0, 0.0, 0.0],
            [10.0, 1.0, 0.0],
            [10.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        assert_eq!(gable_ends(&skew, "auto"), None);
    }

    #[test]
    fn a_gable_keeps_its_ends_when_one_side_gets_its_own_slope() {
        let mut v = values("gable", 30.0);
        edge_slope(&mut v, &RECT, 1, 45.0).expect("a rectangle");
        assert_eq!(v["form"], "by_edge");
        assert_eq!(
            v["edge_slopes"],
            json!([[2, 90.0], [4, 90.0], [1, 45.0]]),
            "the ends first, then the picked side"
        );
    }

    #[test]
    fn a_hip_gets_only_the_picked_side() {
        let mut v = values("hip", 30.0);
        edge_slope(&mut v, &RECT, 3, 40.0).expect("a hip");
        assert_eq!(v["edge_slopes"], json!([[3, 40.0]]));
    }

    #[test]
    fn a_shed_is_refused_with_a_reason() {
        let mut v = values("shed", 10.0);
        assert!(edge_slope(&mut v, &RECT, 1, 30.0).is_err());
        assert!(v.get("edge_slopes").is_none(), "nothing written");
    }

    #[test]
    fn an_l_shaped_roof_is_drawn_with_its_inner_corner_in_plan() {
        // An L of 4 m by 4 m with a 2 m notch: six sides, perimeter 16 m. A convex hull of its
        // corners would be four sides, so six lines show the inner corner at (2, 2).
        let l = plan(&[
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 2.0],
            [2.0, 2.0],
            [2.0, 4.0],
            [0.0, 4.0],
        ]);
        let data = plan_lines(&l, &[], &[]);
        assert_eq!(data.curves.len(), 6, "six sides");
        let perimeter: f64 = data
            .curves
            .iter()
            .map(|line| line.curve.length().expect("a length"))
            .sum();
        assert!((perimeter - 16.0).abs() < 1e-6, "{perimeter}");
        assert!(data.curves.iter().all(|line| line.category == "roof"));
    }

    fn ridges_of(outline: &[Point], type_name: &str) -> Vec<(Point, Point)> {
        let bodies = solids(outline, &[], &values(type_name, 30.0), 1000.0).expect("builds");
        ridge_edges(&bodies)
    }

    fn plan_length(line: &(Point, Point)) -> f64 {
        let d = sub(line.1, line.0);
        dot(d, d).sqrt()
    }

    /// The longest and the shortest side of the rectangle `RECT`, in model units.
    fn rect_sides() -> (f64, f64) {
        let sides: Vec<f64> = (0..4)
            .map(|i| plan_length(&(RECT[i], RECT[(i + 1) % 4])))
            .collect();
        let longest = sides.iter().copied().fold(0.0, f64::max);
        let shortest = sides.iter().copied().fold(f64::MAX, f64::min);
        (longest, shortest)
    }

    #[test]
    fn a_gable_roof_has_one_ridge_the_length_of_its_longer_side() {
        let ridges = ridges_of(&RECT.to_vec(), "gable");
        assert_eq!(ridges.len(), 1, "{ridges:?}");
        let (longest, _) = rect_sides();
        assert!((plan_length(&ridges[0]) - longest).abs() < 1e-3 * longest);
    }

    #[test]
    fn a_hip_roof_on_a_rectangle_has_one_ridge_and_four_hips() {
        let ridges = ridges_of(&RECT.to_vec(), "hip");
        assert_eq!(ridges.len(), 5, "{ridges:?}");
        let (longest, shortest) = rect_sides();
        let ridge = ridges.iter().map(plan_length).fold(0.0, f64::max);
        assert!(
            (ridge - (longest - shortest)).abs() < 1e-3 * longest,
            "{ridge}"
        );
    }

    #[test]
    fn an_l_shaped_hip_roof_has_a_valley_at_its_inner_corner() {
        // The inner corner of an L of 4 m by 4 m with a 2 m notch is (2, 2), in model units.
        let l = plan(&[
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 2.0],
            [2.0, 2.0],
            [2.0, 4.0],
            [0.0, 4.0],
        ]);
        let ridges = ridges_of(&l, "hip");
        let at_corner = |p: Point| (p[0] - 2.0).abs() < 1e-3 && (p[1] - 2.0).abs() < 1e-3;
        assert!(
            ridges.iter().any(|(a, b)| at_corner(*a) || at_corner(*b)),
            "{ridges:?}"
        );
    }
}
#[cfg(test)]
#[path = "roofs_volume_tests.rs"]
mod roofs_volume_tests;
