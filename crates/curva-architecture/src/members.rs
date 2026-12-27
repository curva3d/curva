//! Columns and beams (spec `docs/specs/columns-and-beams.md`): OPO's `IfcColumn` and `IfcBeam`
//! class templates, one profile along an axis of two points, built into Curva as the slab is.
//!
//! A member's object keeps its axis as the input [`PATH`]: the points in the model's unit. OPO
//! takes metres and gives the solids where they stand, in millimetres.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, PATH, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

/// The type key of the built-in column.
pub const COLUMN_TYPE: &str = "IfcColumn";

/// The type key of the built-in beam.
pub const BEAM_TYPE: &str = "IfcBeam";

/// Whether this type is a column or a beam.
#[must_use]
pub fn is_member(opo_type: &str) -> bool {
    opo_type == COLUMN_TYPE || opo_type == BEAM_TYPE
}

/// OPO's column and beam (class templates, CC0-1.0).
const COLUMN_OBJECT: &[u8] = include_bytes!("../assets/IfcColumn/object.ifcx");
const BEAM_OBJECT: &[u8] = include_bytes!("../assets/IfcBeam/object.ifcx");

/// The built-in column type, loaded once.
pub(crate) fn column_type() -> Result<&'static (Library, Object), WallError> {
    static COLUMN: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&COLUMN, || built_in(COLUMN_TYPE, COLUMN_OBJECT))
}

/// The built-in beam type, loaded once.
pub(crate) fn beam_type() -> Result<&'static (Library, Object), WallError> {
    static BEAM: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&BEAM, || built_in(BEAM_TYPE, BEAM_OBJECT))
}

/// The axis in metres, as OPO takes it.
fn axis(path: &[Point], unit: f64) -> Value {
    let metres = |v: f64| v * unit / MM;
    Value::Array(
        path.iter()
            .map(|p| json!([metres(p[0]), metres(p[1]), metres(p[2])]))
            .collect(),
    )
}

/// OPO's member of this type for this axis and these settings.
fn evaluate(
    opo_type: &str,
    path: &[Point],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, member) = if opo_type == BEAM_TYPE {
        beam_type()?
    } else {
        column_type()?
    };
    let mut inputs = Map::new();
    inputs.insert(PATH.to_owned(), axis(path, unit));
    member
        .evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// The solid of a column or beam, in the model's unit, where it stands. `values` are its own
/// settings and `unit` the model's unit in millimetres.
///
/// # Errors
///
/// When the axis is not one OPO accepts, or the solid cannot be made.
pub fn solids(
    opo_type: &str,
    path: &[Point],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let evaluated = evaluate(opo_type, path, values, unit)?;
    // OPO's solids come in millimetres, at the height the axis has.
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate() {
        row[i] = if i < 3 { 1.0 / unit } else { 1.0 };
    }
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// Rebuilds each member of `ids`, adding its copy to `out`, or its id and the reason to `failed`.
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

/// A member object's copy, as the document keeps it.
///
/// # Errors
///
/// When the object has no axis of two points, or as [`solids`].
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let path = object
        .inputs
        .get(PATH)
        .filter(|path| path.len() >= 2)
        .ok_or_else(|| WallError(format!("member {id} has no axis")))?;
    let shapes = solids(&object.opo_type, path, &object.values, unit)?
        .into_iter()
        .map(Shape::Body)
        .collect();
    Ok(Rebuilt {
        object: id,
        key: format!("member {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The volume of a member's solids, and the lowest and highest point of its height.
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

    fn upright(height: f64) -> Vec<Point> {
        vec![[1000.0, 2000.0, 500.0], [1000.0, 2000.0, 500.0 + height]]
    }

    #[test]
    fn a_column_stands_on_its_base_and_rises_to_its_top() {
        let solids = solids(COLUMN_TYPE, &upright(3000.0), &Map::new(), 1.0).expect("builds");
        let (volume, low, high) = measured(&solids);
        assert!((volume - 300.0 * 300.0 * 3000.0).abs() < 1e4, "{volume}");
        assert!(
            (low - 500.0).abs() < 1e-6 && (high - 3500.0).abs() < 1e-6,
            "{low} {high}"
        );
    }

    #[test]
    fn a_round_column_has_the_area_of_its_circle() {
        let mut values = Map::new();
        values.insert("profile_kind".into(), json!("circle"));
        values.insert("width".into(), json!(0.4));
        let solids = solids(COLUMN_TYPE, &upright(3000.0), &values, 1.0).expect("builds");
        let (volume, _, _) = measured(&solids);
        let circle = std::f64::consts::PI * 200.0 * 200.0 * 3000.0;
        assert!(
            (volume - circle).abs() / circle < 0.01,
            "{volume} against {circle}"
        );
    }

    #[test]
    fn a_beam_runs_from_end_to_end() {
        let path = vec![[0.0, 0.0, 3000.0], [5000.0, 0.0, 3000.0]];
        let solids = solids(BEAM_TYPE, &path, &Map::new(), 1.0).expect("builds");
        let (volume, low, high) = measured(&solids);
        assert!((volume - 250.0 * 500.0 * 5000.0).abs() < 1e4, "{volume}");
        assert!(
            (low - 2500.0).abs() < 1e-6 && (high - 3000.0).abs() < 1e-6,
            "{low} {high}"
        );
    }

    #[test]
    fn justification_moves_the_section_off_the_axis() {
        let path = vec![[0.0, 0.0, 3000.0], [5000.0, 0.0, 3000.0]];
        let mut values = Map::new();
        values.insert("justification_v".into(), json!("top"));
        let solids = solids(BEAM_TYPE, &path, &values, 1.0).expect("builds");
        let (_, low, high) = measured(&solids);
        // A beam hung from its top face: the section lies below the axis.
        assert!(high <= 3000.0 + 1e-6 && low < 2750.0, "{low} {high}");
    }

    #[test]
    fn a_member_in_metres_comes_back_in_metres() {
        let path = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]];
        let solids = solids(COLUMN_TYPE, &path, &Map::new(), 1000.0).expect("builds");
        let (volume, _, high) = measured(&solids);
        assert!(
            (volume - 0.27).abs() < 1e-6 && (high - 3.0).abs() < 1e-9,
            "{volume} {high}"
        );
    }

    #[test]
    fn a_member_object_in_a_document_is_built() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let id = doc.add_opo(OpoObject::new(COLUMN_TYPE).with_input(PATH, upright(3000.0)));
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }
}
