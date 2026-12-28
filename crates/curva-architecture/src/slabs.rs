//! Slabs (spec `docs/specs/slabs.md`): OPO's slab class template, a layered build-up from a
//! boundary with holes, built into Curva as the wall is.
//!
//! A slab's object keeps its outline as the input [`BOUNDARY`] and each hole as an input of its
//! own, [`hole`]. It is built where it stands: OPO works in plan at height zero, and the solids
//! are lifted to the height of the outline's first point.

use crate::convert::{self, MM, Report};
use crate::slab_loops;
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{Edge, OpoObject, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Curve, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

/// The type key of the built-in slab.
pub const SLAB_TYPE: &str = "IfcSlab";

pub use curva_document::opo::BOUNDARY;

/// The input that holds a slab's hole number `n`, from 0.
#[must_use]
pub fn hole(n: usize) -> String {
    format!("hole {n}")
}

/// The OPO library's slab (class template `IfcSlab`, CC0-1.0).
const SLAB_OBJECT: &[u8] = include_bytes!("../assets/IfcSlab/object.ifcx");

/// The newer slab object, built beside the present one: its edge cut (plumb, square or level) is
/// a choice. New slabs use it; a slab saved without the marker keeps the present one.
const SLAB_OBJECT_NEWER: &[u8] = include_bytes!("../assets/IfcSlab-newer/object.ifcx");

/// The settings key that says a slab is made with the newer object, and its value.
pub const NEWER_KEY: &str = "object_version";
/// The value of [`NEWER_KEY`] for a slab made with the newer object.
pub const NEWER: &str = "IfcSlab-newer";

/// Whether these settings make a slab with the newer object.
#[must_use]
pub fn is_newer(values: &Map<String, Value>) -> bool {
    values.get(NEWER_KEY).and_then(Value::as_str) == Some(NEWER)
}

/// The newer slab type, loaded once.
pub(crate) fn slab_type_newer() -> Result<&'static (Library, Object), WallError> {
    static SLAB_NEWER: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&SLAB_NEWER, || built_in(NEWER, SLAB_OBJECT_NEWER))
}

/// The built-in slab type, loaded once.
pub(crate) fn slab_type() -> Result<&'static (Library, Object), WallError> {
    static SLAB: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&SLAB, || built_in(SLAB_TYPE, SLAB_OBJECT))
}

/// A closed outline's corners as OPO takes them: in plan, in metres, the last not repeating the
/// first. `unit` is the model's unit in millimetres.
fn ring(points: &[Point], unit: f64) -> Value {
    let mut points = points.to_vec();
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    let metres = |v: f64| v * unit / MM;
    Value::Array(
        points
            .iter()
            .map(|p| json!([metres(p[0]), metres(p[1])]))
            .collect(),
    )
}

/// A slab's own settings.
pub type Values = Map<String, Value>;

/// The settings of a new slab: those of [`values`], made with the newer object.
#[must_use]
pub fn new_values(reference: &str, offset: f64) -> Values {
    let mut values = values(reference, offset);
    values.insert(NEWER_KEY.to_owned(), json!(NEWER));
    values
}

/// The settings of a slab whose `reference` face (`top`, `core_top` or `bottom`) sits `offset`
/// millimetres above the height it is drawn on: only what differs from the type's own.
#[must_use]
pub fn values(reference: &str, offset: f64) -> Values {
    let mut values = Map::new();
    if reference != "top" {
        values.insert("reference".to_owned(), json!(reference));
    }
    if offset.abs() > 1e-6 {
        values.insert("elevation_offset".to_owned(), json!(offset / MM));
    }
    values
}

/// A slab's settings for one structural concrete layer `thickness` metres thick, with its
/// `reference` face `offset` millimetres from the height it is drawn on: a slab with no finishes.
#[must_use]
pub fn bare_concrete(reference: &str, offset: f64, thickness: f64) -> Values {
    let mut values = values(reference, offset);
    values.insert(
        "layers".to_owned(),
        json!([{
            "material": "reinforced_concrete",
            "thickness": thickness,
            "function": "structure",
            "core": true
        }]),
    );
    values
}

/// OPO's slab for this outline, these holes and these settings.
fn evaluate(
    outline: &[Point],
    holes: &[Vec<Point>],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, slab) = if is_newer(values) {
        slab_type_newer()?
    } else {
        slab_type()?
    };
    let mut inputs = Map::new();
    inputs.insert(BOUNDARY.to_owned(), ring(outline, unit));
    let holes = holes.iter().map(|h| ring(h, unit)).collect();
    inputs.insert("holes".to_owned(), Value::Array(holes));
    slab.evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// One of the values of the slab so set, such as its layers.
pub(crate) fn value(
    outline: &[Point],
    values: &Map<String, Value>,
    unit: f64,
    name: &str,
) -> Result<Value, WallError> {
    evaluate(outline, &[], values, unit)?
        .value(name)
        .map_err(failed)
}

/// The solids of a slab, one for each layer, in the model's unit, where they stand. `values` are
/// the slab's own settings and `unit` the model's unit in millimetres.
///
/// # Errors
///
/// When the outline or a hole is not one OPO accepts, or a solid cannot be made.
pub fn solids(
    outline: &[Point],
    holes: &[Vec<Point>],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let evaluated = evaluate(outline, holes, values, unit)?;
    bodies(evaluated, outline.first().map_or(0.0, |p| p[2]), unit)
}

/// The solids of a slab whose outline or holes may have true curves, as `solids` does for points.
/// A curved loop goes to OPO as a curve value of the `IfcSlab-newer` object, so its sides are the
/// true curves; a slab without curves, or an older object, is solved from its sampled points.
///
/// # Errors
///
/// As [`solids`].
pub fn solids_of_loops(
    outline: &[Edge],
    holes: &[Vec<Edge>],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let curved = outline
        .iter()
        .chain(holes.iter().flatten())
        .any(|edge| matches!(edge, Edge::Curve(_)));
    if curved && is_newer(values) {
        let boundary = slab_loops::loop_value(outline, unit);
        let inner: Option<Vec<Value>> = holes
            .iter()
            .map(|hole| slab_loops::loop_value(hole, unit))
            .collect();
        if let (Some(boundary), Some(inner)) = (boundary, inner) {
            let (library, slab) = slab_type_newer()?;
            let mut inputs = Map::new();
            inputs.insert(BOUNDARY.to_owned(), boundary);
            inputs.insert("holes".to_owned(), Value::Array(inner));
            let evaluated = slab
                .evaluate(library, values, &inputs, None)
                .map_err(failed)?;
            let z0 = outline.first().map_or(0.0, |edge| edge_start(edge)[2]);
            return bodies(evaluated, z0, unit);
        }
    }
    let points: Vec<Point> = slab_loops::edge_points(outline);
    let inner: Vec<Vec<Point>> = holes
        .iter()
        .map(|hole| slab_loops::edge_points(hole))
        .collect();
    solids(&points, &inner, values, unit)
}

/// Where an edge starts.
fn edge_start(edge: &Edge) -> Point {
    match edge {
        Edge::Line(a, _) | Edge::Curve(Curve::Line { start: a, .. }) => *a,
        Edge::Curve(
            Curve::Arc {
                centre, radius, x, ..
            }
            | Curve::Circle {
                centre, radius, x, ..
            },
        ) => std::array::from_fn(|i| centre[i] + radius * x[i]),
        Edge::Curve(_) => [0.0; 3],
    }
}

/// The solids of an evaluated slab, in the model's unit, at height `z0`.
fn bodies(evaluated: Evaluated<'static>, z0: f64, unit: f64) -> Result<Vec<Body>, WallError> {
    // OPO's solids come in millimetres here, at height zero.
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, z0, 1.0];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        let body = convert::body(&part.body, &mut report).map_err(failed)?;
        if let Some(body) = body {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// Rebuilds each slab of `ids`, adding its copy to `out`, or its id and the reason to `failed`.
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

/// A slab object's copy, as the document keeps it.
///
/// # Errors
///
/// When the object has no outline, or as [`solids`].
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    if object
        .slot_points(BOUNDARY)
        .is_none_or(|outline| outline.len() < 3)
    {
        return Err(WallError(format!("slab {id} has no outline")));
    }
    let loops = object.slot_edges(BOUNDARY, true);
    let inner: Vec<Vec<Edge>> = (0..)
        .map_while(|n| Some(object.slot_edges(&hole(n), true)).filter(|e| !e.is_empty()))
        .collect();
    let shapes = solids_of_loops(&loops, &inner, &object.values, unit)?
        .into_iter()
        .map(Shape::Body)
        .collect();
    Ok(Rebuilt {
        object: id,
        key: format!("slab {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    /// A 6 m by 4 m outline, in millimetres, at `z`.
    fn outline(z: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, z],
            [6000.0, 0.0, z],
            [6000.0, 4000.0, z],
            [0.0, 4000.0, z],
        ]
    }

    fn measured(solids: &[Body]) -> (f64, f64, f64) {
        let volume = solids.iter().map(|b| b.volume().expect("a solid")).sum();
        let bounds: Vec<_> = solids
            .iter()
            .filter_map(|b| Shape::Body(b.clone()).bounds())
            .collect();
        let low = bounds.iter().map(|b| b.0[2]).fold(f64::MAX, f64::min);
        let high = bounds.iter().map(|b| b.1[2]).fold(f64::MIN, f64::max);
        (volume, low, high)
    }

    #[test]
    fn a_slab_is_its_layers_with_its_top_at_the_outline() {
        let solids = solids(&outline(3000.0), &[], &Map::new(), 1.0).expect("builds");
        assert_eq!(solids.len(), 3, "screed, insulation and concrete");
        let (volume, low, high) = measured(&solids);
        assert!((volume - 6000.0 * 4000.0 * 290.0).abs() < 1e4, "{volume}");
        assert!(
            (low - 2710.0).abs() < 1e-6 && (high - 3000.0).abs() < 1e-6,
            "{low} {high}"
        );
    }

    #[test]
    fn a_hole_is_cut_through_every_layer() {
        let hole = vec![
            [1000.0, 1000.0, 0.0],
            [2000.0, 1000.0, 0.0],
            [2000.0, 2000.0, 0.0],
            [1000.0, 2000.0, 0.0],
        ];
        let solids = solids(&outline(0.0), &[hole], &Map::new(), 1.0).expect("builds");
        let (volume, _, _) = measured(&solids);
        assert!((volume - (24.0e6 - 1.0e6) * 290.0).abs() < 1e4, "{volume}");
    }

    /// A 20 degree slope on the 6 m by 4 m outline, with the edge cut `edge`.
    fn sloped(edge: &str) -> Map<String, Value> {
        let mut values = new_values("top", 0.0);
        values.insert("slope_angle".to_owned(), json!(20.0));
        values.insert("edge".to_owned(), json!(edge));
        values
    }

    #[test]
    fn a_new_plain_slab_is_the_same_solid_as_the_present_object() {
        let present = measured(&solids(&outline(3000.0), &[], &Map::new(), 1.0).expect("builds"));
        let newer =
            measured(&solids(&outline(3000.0), &[], &new_values("top", 0.0), 1.0).expect("builds"));
        assert!((present.0 - newer.0).abs() < 1e4, "{present:?} {newer:?}");
        assert!(
            (present.1 - newer.1).abs() < 1e-6 && (present.2 - newer.2).abs() < 1e-6,
            "{present:?} {newer:?}"
        );
    }

    #[test]
    fn a_sloped_slab_takes_each_edge_cut_as_its_own_edge() {
        let plumb = measured(&solids(&outline(0.0), &[], &sloped("plumb"), 1.0).expect("plumb"));
        let square = measured(&solids(&outline(0.0), &[], &sloped("square"), 1.0).expect("square"));
        let level = measured(&solids(&outline(0.0), &[], &sloped("level"), 1.0).expect("level"));
        // Each cut gives a different edge: a different volume or a different lowest point.
        let differs = |a: (f64, f64, f64), b: (f64, f64, f64)| {
            (a.0 - b.0).abs() > 1e3 || (a.1 - b.1).abs() > 1.0
        };
        assert!(differs(plumb, square), "{plumb:?} {square:?}");
        assert!(differs(square, level), "{square:?} {level:?}");
        assert!(differs(plumb, level), "{plumb:?} {level:?}");
        // Plumb and square have the same volume, by the formula: plan area x thickness / cos(slope).
        let formula = 6000.0 * 4000.0 * 290.0 / 20f64.to_radians().cos();
        assert!(
            (plumb.0 - formula).abs() / formula < 1e-6,
            "{plumb:?} {formula}"
        );
        assert!(
            (square.0 - formula).abs() / formula < 1e-6,
            "{square:?} {formula}"
        );
        // Level cuts the edge flat at the ground: its lowest point is the outline's own height.
        assert!(level.1.abs() < 1e-6, "{level:?}");
    }

    #[test]
    fn a_slab_object_in_a_document_is_built() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let id = doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline(0.0)));
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }
}

#[cfg(test)]
mod curved_tests {
    use super::*;
    use curva_kernel::Curve;

    fn newer() -> Map<String, Value> {
        let mut values = Map::new();
        values.insert(NEWER_KEY.to_owned(), json!(NEWER));
        values
    }

    #[test]
    fn a_round_slab_is_solved_from_its_true_circle_and_is_as_wide_as_the_circle() {
        let circle = Curve::circle([0.0, 0.0, 0.0], 1000.0).expect("a circle");
        let bodies = solids_of_loops(&[Edge::Curve(circle)], &[], &newer(), MM)
            .expect("a round slab solves");
        let (low, high) = bodies.iter().filter_map(|body| body.bounds().ok()).fold(
            ([f64::MAX; 3], [f64::MIN; 3]),
            |(lo, hi), (l, h)| {
                (
                    std::array::from_fn(|i| lo[i].min(l[i])),
                    std::array::from_fn(|i| hi[i].max(h[i])),
                )
            },
        );
        assert!(
            (high[0] - low[0] - 2000.0).abs() < 1.0,
            "as wide as the circle"
        );
    }

    #[test]
    fn a_round_slab_has_one_curved_side_and_the_volume_of_its_disc() {
        let circle = Curve::circle([0.0, 0.0, 0.0], 1000.0).expect("a circle");
        let bodies = solids_of_loops(&[Edge::Curve(circle)], &[], &newer(), MM)
            .expect("a round slab solves");
        let body = &bodies[0];
        let (low, high) = body.bounds().expect("bounds");
        let thickness = high[2] - low[2];
        let volume = body.volume().expect("a volume");
        let disc = std::f64::consts::PI * 1000.0 * 1000.0 * thickness;
        assert!(
            (volume - disc).abs() / disc < 1e-4,
            "volume {volume} is the disc {disc}"
        );
        let faces = body.face_count().expect("faces");
        assert!(
            faces <= 4,
            "a round slab is top, bottom and one curved side, not {faces} faces"
        );
    }

    #[test]
    fn a_straight_slab_solves_to_the_same_volume_either_way() {
        let square = vec![
            Edge::Line([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]),
            Edge::Line([4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]),
            Edge::Line([4000.0, 3000.0, 0.0], [0.0, 3000.0, 0.0]),
            Edge::Line([0.0, 3000.0, 0.0], [0.0, 0.0, 0.0]),
        ];
        let volume = |values: &Map<String, Value>| {
            solids_of_loops(&square, &[], values, MM)
                .expect("a straight slab solves")
                .iter()
                .map(|body| body.volume().expect("a volume"))
                .sum::<f64>()
        };
        let library = volume(&Map::new());
        let newer = volume(&newer());
        assert!(
            (library - newer).abs() / library < 1e-6,
            "{library} against {newer}"
        );
    }

    #[test]
    fn a_slab_without_curves_still_solves_from_its_points() {
        let square = vec![
            Edge::Line([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]),
            Edge::Line([1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]),
            Edge::Line([1000.0, 1000.0, 0.0], [0.0, 1000.0, 0.0]),
            Edge::Line([0.0, 1000.0, 0.0], [0.0, 0.0, 0.0]),
        ];
        assert!(solids_of_loops(&square, &[], &newer(), MM).is_ok());
    }
}
