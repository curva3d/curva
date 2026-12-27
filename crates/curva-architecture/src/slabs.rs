//! Slabs (spec `docs/specs/slabs.md`): OPO's slab class template, a layered build-up from a
//! boundary with holes, built into Curva as the wall is.
//!
//! A slab's object keeps its outline as the input [`BOUNDARY`] and each hole as an input of its
//! own, [`hole`]. It is built where it stands: OPO works in plan at height zero, and the solids
//! are lifted to the height of the outline's first point.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

/// The slab's value that names the stair it was cut for, by id.
pub const STAIR_CUT: &str = "stair_cut";
/// The slab's value with the head room a stair is cut for, in the model's unit.
pub const STAIR_CLEARANCE: &str = "stair_clearance";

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

/// OPO's slab for this outline, these holes and these settings.
fn evaluate(
    outline: &[Point],
    holes: &[Vec<Point>],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, slab) = slab_type()?;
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
    // OPO's solids come in millimetres here, at height zero.
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, outline.first().map_or(0.0, |p| p[2]), 1.0];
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
        let made = doc
            .opo_object(id)
            .map(|object| rebuild(doc, id, object, unit));
        match made {
            Some(Ok(made)) => out.push(made),
            Some(Err(error)) => failed.push((vec![id], error.to_string())),
            None => {}
        }
    }
}

/// The holes a slab takes from the stair it was cut for, in the model's unit and at the slab's
/// height: worked out from the stair as it stands, so the hole follows the stair.
///
/// # Errors
///
/// As [`solids`] and the stair's outline.
pub fn stair_holes(
    doc: &Document,
    slab: &OpoObject,
    unit: f64,
) -> Result<Vec<Vec<Point>>, WallError> {
    let Some(stair) = slab
        .values
        .get(STAIR_CUT)
        .and_then(|id| id.as_u64())
        .and_then(|id| doc.opo_object(id))
    else {
        return Ok(Vec::new());
    };
    let clearance = slab
        .values
        .get(STAIR_CLEARANCE)
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0);
    let Some(outline) = slab.inputs.get(BOUNDARY) else {
        return Ok(Vec::new());
    };
    // The underside is the slab's lowest point, which its holes do not change.
    let underside = solids(outline, &[], &slab.values, unit)?
        .into_iter()
        .filter_map(|body| Shape::Body(body).bounds())
        .map(|bounds| bounds.0[2])
        .reduce(f64::min)
        .unwrap_or(0.0);
    let rings = crate::stair_clearance::footprint(stair, unit, underside, clearance)?;
    let mut openings = crate::stair_clearance::within(outline, &rings);
    for ring in &mut openings {
        ring.iter_mut().for_each(|p| p[2] = outline[0][2]);
    }
    Ok(openings)
}

/// The thickness of the slab cut for `stair` (its `stair_cut` is the stair), in millimetres: the height
/// of its solids. `None` when no slab is cut for it.
#[must_use]
pub fn thickness_of_stair_slab(doc: &Document, stair: u64, unit: f64) -> Option<f64> {
    doc.state().objects.iter().find_map(|o| {
        let slab = doc.opo_object(o.id)?;
        let cut = slab.values.get(STAIR_CUT).and_then(|id| id.as_u64())?;
        if slab.opo_type != SLAB_TYPE || cut != stair {
            return None;
        }
        let outline = slab.inputs.get(BOUNDARY)?;
        let (lo, hi) = solids(outline, &[], &slab.values, unit)
            .ok()?
            .into_iter()
            .filter_map(|body| Shape::Body(body).bounds())
            .fold((f64::MAX, f64::MIN), |(lo, hi), (a, b)| {
                (lo.min(a[2]), hi.max(b[2]))
            });
        (hi > lo).then_some(hi - lo)
    })
}

/// The slabs cut for the stair `stair`: they are built again when it changes.
pub(crate) fn cut_for(doc: &Document, stair: u64) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| {
            doc.opo_object(o.id).is_some_and(|slab| {
                slab.opo_type == SLAB_TYPE
                    && slab.values.get(STAIR_CUT).and_then(|id| id.as_u64()) == Some(stair)
            })
        })
        .map(|o| o.id)
        .collect()
}

/// A slab object's copy, as the document keeps it.
///
/// # Errors
///
/// When the object has no outline, or as [`solids`].
fn rebuild(doc: &Document, id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let outline = object
        .inputs
        .get(BOUNDARY)
        .filter(|outline| outline.len() >= 3)
        .ok_or_else(|| WallError(format!("slab {id} has no outline")))?;
    let mut holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.inputs.get(&hole(n)).cloned())
        .collect();
    holes.extend(stair_holes(doc, object, unit)?);
    let shapes = solids(outline, &holes, &object.values, unit)?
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

    #[test]
    fn a_slab_object_in_a_document_is_built() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let id = doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline(0.0)));
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }
}
