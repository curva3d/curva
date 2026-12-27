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
use curva_document::{Document, ObjectStyle, Shape};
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

/// The name of the style that is the template's own layers, when the document holds no style of
/// that name: a slab that uses it keeps the layers it was saved with.
pub const DEFAULT_STYLE: &str = "Default";

/// The key of a slab's own thicknesses (an object of layer id to metres).
pub const OWN_KEY: &str = "own_thicknesses";
/// The key of a slab's load-bearing flag.
pub const LOAD_BEARING_KEY: &str = "load_bearing";

/// A slab's style settings: the style's name, its own thicknesses, and whether it is load bearing.
/// A slab from a file before styles has none of them (`style` is `None`, and `load_bearing` is
/// `None`: IFC then writes no property).
///
/// The keys of a slab's style settings, kept with its values: its own thicknesses by layer id
/// (metres), and whether it is load bearing. The style it uses is the object's `style`
/// ([`OpoObject::style`]), as columns and beams keep theirs, so that a renamed style finds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleSettings {
    /// The name of the style the slab uses, from the object's `style`; `None` for a slab from
    /// before styles. Not kept in the values (see [`style_values`]).
    pub style: Option<String>,
    /// Own thicknesses in metres, by the style's layer id.
    pub own: crate::slab_layers::Overrides,
    /// Whether the slab is load bearing; `None` when the file did not say.
    pub load_bearing: Option<bool>,
}

/// The style settings as slab values: only what the slab sets. The style's name is not among
/// them; it goes in the object's `style`.
#[must_use]
pub fn style_values(settings: &StyleSettings) -> Values {
    let mut values = Map::new();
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
        style: None,
        own,
        load_bearing: values.get(LOAD_BEARING_KEY).and_then(Value::as_bool),
    }
}
/// The material of a style layer that has none yet. The styles window shows it as "No material".
pub const NEUTRAL_MATERIAL: &str = "neutral";

/// The layers a slab is built from, as OPO's `layers` setting, when its style is in the document:
/// the style's layers, each with the slab's own thickness where it has one. `None` when the slab
/// has no style or the document does not hold it, so the slab keeps the layers it was saved with.
///
/// A layer without a material is built with [`NEUTRAL_MATERIAL`].
pub fn style_layers(
    styles: &[ObjectStyle],
    settings: &StyleSettings,
) -> Result<Option<Value>, WallError> {
    let Some(name) = &settings.style else {
        return Ok(None);
    };
    let Some(style) = styles.iter().find(|s| s.kind == "slab" && &s.name == name) else {
        return Ok(None);
    };
    Ok(Some(layers_of(style, &settings.own)))
}

/// The layers a style gives a member, from the inside out: each layer's material, thickness and
/// function, with the member's own thickness where it has one (metres, by layer id).
pub fn layers_of(style: &ObjectStyle, own: &crate::slab_layers::Overrides) -> Value {
    let mut layers = Vec::new();
    for layer in &style.layers {
        // A layer added before it has a material gets the neutral one, not an error.
        let material = layer
            .material
            .clone()
            .unwrap_or_else(|| NEUTRAL_MATERIAL.to_owned());
        let thickness = own
            .get(&layer.id)
            .copied()
            .unwrap_or(layer.thickness);
        let mut value = json!({
            "material": material,
            "thickness": thickness,
            "function": layer.function,
        });
        if layer.core {
            value["core"] = json!(true);
        }
        layers.push(value);
    }
    Value::Array(layers)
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
    let styles = doc.object_styles();
    for &id in ids {
        let made = doc
            .opo_object(id)
            .map(|object| rebuild(id, object, unit, styles));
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
fn rebuild(
    id: u64,
    object: &OpoObject,
    unit: f64,
    styles: &[ObjectStyle],
) -> Result<Rebuilt, WallError> {
    let outline = object
        .inputs
        .get(BOUNDARY)
        .filter(|outline| outline.len() >= 3)
        .ok_or_else(|| WallError(format!("slab {id} has no outline")))?;
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.inputs.get(&hole(n)).cloned())
        .collect();
    let mut values = object.values.clone();
    let settings = StyleSettings {
        style: object.style.as_ref().map(|style| style.name.clone()),
        ..read_style(&values)
    };
    if let Some(layers) = style_layers(styles, &settings)? {
        values.insert("layers".to_owned(), layers);
    }
    let shapes = solids(outline, &holes, &values, unit)?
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
        // The style's name is the object's, not the values', so it is not among what reads back.
        let settings = StyleSettings {
            style: None,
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

    fn slab_style(name: &str) -> ObjectStyle {
        let layer = |id: u32, thickness: f64, function: &str, core: bool, material: &str| {
            curva_document::ObjectLayer {
                id,
                thickness,
                function: function.into(),
                core,
                material: Some(material.into()),
            }
        };
        ObjectStyle {
            kind: "slab".into(),
            name: name.into(),
            sizes: Vec::new(),
            layers: vec![
                layer(1, 0.060, "finish", false, "cement_screed"),
                layer(2, 0.030, "insulation", false, "insulation"),
                layer(3, 0.200, "structure", true, "concrete"),
            ],
            next_layer_id: 4,
            extra: Default::default(),
        }
    }

    #[test]
    fn a_slab_with_no_style_in_the_document_keeps_its_saved_layers() {
        let settings = StyleSettings {
            style: Some("Default".into()),
            ..StyleSettings::default()
        };
        assert_eq!(style_layers(&[], &settings).expect("no error"), None);
        assert_eq!(
            style_layers(&[slab_style("Other")], &settings).expect("no error"),
            None
        );
    }

    #[test]
    fn a_slab_takes_its_style_layers_with_its_own_thickness_where_it_has_one() {
        let settings = StyleSettings {
            style: Some("Default".into()),
            own: crate::slab_layers::Overrides::from([(2, 0.05)]),
            load_bearing: None,
        };
        let layers = style_layers(&[slab_style("Default")], &settings)
            .expect("no error")
            .expect("the layers");
        let got: Vec<f64> = layers
            .as_array()
            .expect("a list")
            .iter()
            .map(|l| l["thickness"].as_f64().expect("a thickness"))
            .collect();
        assert_eq!(got, vec![0.060, 0.05, 0.200]);
        assert_eq!(layers[2]["core"], json!(true));
    }

    #[test]
    fn a_style_layer_without_a_material_is_built_as_neutral() {
        let mut style = slab_style("Default");
        style.layers[0].material = None;
        let settings = StyleSettings {
            style: Some("Default".into()),
            ..StyleSettings::default()
        };
        let layers = style_layers(&[style], &settings)
            .expect("no error")
            .expect("the layers");
        assert_eq!(layers[0]["material"], json!(NEUTRAL_MATERIAL));
        assert_eq!(layers[1]["material"], json!("insulation"));
    }

    #[test]
    fn an_own_thickness_changes_the_volume_of_the_slab_as_its_layer_does() {
        let outline = square(5000.0, 4000.0);
        let volume = |bodies: Vec<Body>| -> f64 {
            bodies.iter().map(|b| b.volume().expect("a volume")).sum()
        };
        let plain_settings = StyleSettings {
            style: Some("Default".into()),
            ..StyleSettings::default()
        };
        let own_settings = StyleSettings {
            own: crate::slab_layers::Overrides::from([(2, 0.05)]),
            ..plain_settings.clone()
        };
        let styles = [slab_style("Default")];
        let mut plain = values("top", 0.0);
        plain.insert(
            "layers".into(),
            style_layers(&styles, &plain_settings)
                .expect("no error")
                .expect("layers"),
        );
        let mut own = values("top", 0.0);
        own.insert(
            "layers".into(),
            style_layers(&styles, &own_settings)
                .expect("no error")
                .expect("layers"),
        );
        let before = volume(solids(&outline, &[], &plain, 1.0).expect("builds"));
        let after = volume(solids(&outline, &[], &own, 1.0).expect("builds"));
        // 290 mm before, 310 mm after: the slab is 310/290 times as much.
        assert!(
            (after / before - 310.0 / 290.0).abs() < 1e-6,
            "{after} vs {before}"
        );
    }

    #[test]
    fn the_style_keys_do_not_change_what_a_slab_is_built_as() {
        // OPO ignores settings it does not know, so a slab with its style keys builds the same
        // solids as one without them. The layers come from the document's style (see style_layers).
        let outline = square(5000.0, 4000.0);
        let plain = solids(&outline, &[], &values("top", 0.0), 1.0).expect("builds");
        let mut with_style = values("top", 0.0);
        with_style.extend(style_values(&StyleSettings {
            style: None,
            own: crate::slab_layers::Overrides::from([(2, 0.05)]),
            load_bearing: Some(true),
        }));
        let styled = solids(&outline, &[], &with_style, 1.0).expect("builds");
        assert_eq!(plain.len(), styled.len());
    }
}
