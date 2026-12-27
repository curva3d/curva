//! Slabs (spec `docs/specs/slabs.md`): OPO's slab class template, a layered build-up from a
//! boundary with holes, built into Curva as the wall is.
//!
//! A slab's object keeps its outline as the input [`BOUNDARY`] and each hole as an input of its
//! own, [`hole`]. It is built where it stands: OPO works in plan at height zero, and the solids
//! are lifted to the height of the outline's first point.

use crate::convert::{self, MM, Report};
use crate::slab_layers;
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, Rebuilt};
use curva_document::plan::{Level, PlanCurve, PlanData, PlanRole};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};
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
    // The slab's own thicknesses are Curva's, not OPO's: its layers carry them instead.
    let mut settings = values.clone();
    settings.remove(slab_layers::OVERRIDES_KEY);
    slab.evaluate(library, &settings, &inputs, None)
        .map_err(failed)
}

/// The slab's settings with its layers as they stand: the built-in layers, each with the slab's own
/// thickness where it has one. Without own thicknesses the settings are the slab's as they are.
fn with_own_layers(
    outline: &[Point],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Values, WallError> {
    let own = slab_layers::overrides(values);
    let mut built = values.clone();
    if own.is_empty() {
        return Ok(built);
    }
    let Value::Array(template) = value(outline, values, unit, "layers")? else {
        return Err(WallError("the slab's layers are not a list".to_owned()));
    };
    let style: Vec<(u32, Value)> = template
        .into_iter()
        .enumerate()
        .map(|(index, layer)| (slab_layers::id_at(index), layer))
        .collect();
    let layers = slab_layers::built_layers(&style, &own);
    built.insert("layers".to_owned(), Value::Array(layers));
    Ok(built)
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
    let built = with_own_layers(outline, values, unit)?;
    let evaluated = evaluate(outline, holes, &built, unit)?;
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
    let outline = object
        .inputs
        .get(BOUNDARY)
        .filter(|outline| outline.len() >= 3)
        .ok_or_else(|| WallError(format!("slab {id} has no outline")))?;
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.inputs.get(&hole(n)).cloned())
        .collect();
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
        plan: Some(slab_plan(outline, &holes)),
    })
}

/// A slab's plan lines: its outline and each opening seen from above, as projected lines of the
/// category `slab`, so a floor plan shows the edges of a slab below the cut.
fn slab_plan(outline: &[Point], holes: &[Vec<Point>]) -> PlanData {
    let rings = std::iter::once(outline).chain(holes.iter().map(Vec::as_slice));
    let curves = rings
        .flat_map(|ring| {
            let n = ring.len();
            (0..n).filter_map(move |i| {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                curva_kernel::Curve::line([a[0], a[1], 0.0], [b[0], b[1], 0.0]).ok()
            })
        })
        .map(|curve| PlanCurve {
            curve,
            role: PlanRole::Projected,
            category: "slab".to_owned(),
            level: Level::Medium,
            hatch: None,
        })
        .collect();
    PlanData {
        curves,
        ..PlanData::default()
    }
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
    fn an_own_thickness_changes_the_volume_as_its_layer_does() {
        let mut values = Map::new();
        slab_layers::set_thickness(&mut values, 2, 0.050);
        let solids = solids(&outline(0.0), &[], &values, 1.0).expect("builds");
        let (volume, _, _) = measured(&solids);
        // The insulation is 50 mm, not 30 mm: 6 m by 4 m by 20 mm more.
        assert!((volume - 6000.0 * 4000.0 * 310.0).abs() < 1e4, "{volume}");
    }

    #[test]
    fn a_style_change_drops_the_own_thickness_so_the_slab_is_the_style_again() {
        let mut values = Map::new();
        slab_layers::set_thickness(&mut values, 2, 0.050);
        slab_layers::on_style_change(&mut values);
        let solids = solids(&outline(0.0), &[], &values, 1.0).expect("builds");
        let (volume, _, _) = measured(&solids);
        assert!((volume - 6000.0 * 4000.0 * 290.0).abs() < 1e4, "{volume}");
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

    #[test]
    fn a_slab_with_an_opening_gives_both_loops_in_plan() {
        let opening = vec![
            [1000.0, 1000.0, 0.0],
            [2000.0, 1000.0, 0.0],
            [2000.0, 2000.0, 0.0],
            [1000.0, 2000.0, 0.0],
        ];
        let object = OpoObject::new(SLAB_TYPE)
            .with_input(BOUNDARY, outline(0.0))
            .with_input(&hole(0), opening);
        let built = rebuild(1, &object, 1.0).expect("builds");
        let plan = built.plan.expect("a plan");
        assert_eq!(
            plan.curves.len(),
            8,
            "four edges of the outline and four of the opening"
        );
        assert!(
            plan.curves
                .iter()
                .all(|c| c.role == PlanRole::Projected && c.category == "slab")
        );
    }
}
