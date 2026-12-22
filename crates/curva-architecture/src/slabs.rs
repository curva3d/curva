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

/// The keys of a slab's style settings, kept with its values: the style it uses, its own
/// thicknesses by layer id (metres), and whether it is load bearing.
/// The key of the name of a slab's style.
pub const STYLE_KEY: &str = "style";
/// The key of a slab's own thicknesses (an object of layer id to metres).
pub const OWN_KEY: &str = "own_thicknesses";
/// The key of a slab's load-bearing flag.
pub const LOAD_BEARING_KEY: &str = "load_bearing";

/// A slab's style settings: the style's name, its own thicknesses, and whether it is load bearing.
/// A slab from a file before styles has none of them (`style` is `None`, and `load_bearing` is
/// `None`: IFC then writes no property).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleSettings {
    /// The name of the style the slab uses; `None` for a slab from before styles.
    pub style: Option<String>,
    /// Own thicknesses in metres, by the style's layer id.
    pub own: crate::slab_layers::Overrides,
    /// Whether the slab is load bearing; `None` when the file did not say.
    pub load_bearing: Option<bool>,
}

/// The style settings as slab values: only what the slab sets.
#[must_use]
pub fn style_values(settings: &StyleSettings) -> Values {
    let mut values = Map::new();
    if let Some(style) = &settings.style {
        values.insert(STYLE_KEY.to_owned(), json!(style));
    }
    if !settings.own.is_empty() {
        let own: Map<String, Value> = settings
            .own
            .iter()
            .map(|(id, t)| (id.to_string(), json!(t)))
            .collect();
        values.insert(OWN_KEY.to_owned(), Value::Object(own));
    }
    if let Some(load_bearing) = settings.load_bearing {
        values.insert(LOAD_BEARING_KEY.to_owned(), json!(load_bearing));
    }
    values
}

/// The style settings a slab's values hold. Keys it lacks are `None` or empty.
#[must_use]
pub fn read_style(values: &Values) -> StyleSettings {
    let own = values
        .get(OWN_KEY)
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(id, t)| Some((id.parse::<u32>().ok()?, t.as_f64()?)))
                .collect()
        })
        .unwrap_or_default();
    StyleSettings {
        style: values
            .get(STYLE_KEY)
            .and_then(Value::as_str)
            .map(str::to_owned),
        own,
        load_bearing: values.get(LOAD_BEARING_KEY).and_then(Value::as_bool),
    }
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

    fn square(metres_x: f64, metres_y: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [metres_x, 0.0, 0.0],
            [metres_x, metres_y, 0.0],
            [0.0, metres_y, 0.0],
        ]
    }

    #[test]
    fn a_slabs_style_settings_are_kept_with_it_and_read_back() {
        let settings = StyleSettings {
            style: Some("Default".into()),
            own: crate::slab_layers::Overrides::from([(2, 0.05)]),
            load_bearing: Some(true),
        };
        assert_eq!(read_style(&style_values(&settings)), settings);
    }

    #[test]
    fn a_slab_from_before_styles_reads_no_style_settings() {
        let old = values("top", 0.0);
        assert_eq!(read_style(&old), StyleSettings::default());
    }

    #[test]
    fn the_style_keys_do_not_change_what_a_slab_is_built_as() {
        // OPO ignores settings it does not know, so a slab with its style keys builds the same
        // solids as one without them. The layers come from the style in the next step.
        let outline = square(5000.0, 4000.0);
        let plain = solids(&outline, &[], &values("top", 0.0), 1.0).expect("builds");
        let mut with_style = values("top", 0.0);
        with_style.extend(style_values(&StyleSettings {
            style: Some("Default".into()),
            own: crate::slab_layers::Overrides::from([(2, 0.05)]),
            load_bearing: Some(true),
        }));
        let styled = solids(&outline, &[], &with_style, 1.0).expect("builds");
        assert_eq!(plain.len(), styled.len());
    }
}
