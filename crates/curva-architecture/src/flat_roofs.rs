//! The flat roof: OPO's `roof-flat` object (library 0.2.0). A deck over a closed boundary of straight
//! edges, with one plane of fall to a low edge, an optional parapet and upstand, and holes cut straight
//! down through the deck. It is built beside the pitched roof, which is unchanged.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_kernel::{Body, Point};
use opo_engine::{Library, Object};
use serde_json::{Map, Value, json};

/// The class of a flat roof, as the pitched roof's (`IfcRoof`).
pub const ROOF_TYPE: &str = "IfcRoof";

/// The library version of the flat roof that a new one is given.
pub const VERSION: &str = "0.2.0";

/// The OPO library's flat roof (`roof-flat`, version 0.2.0).
const ROOF_OBJECT: &[u8] = include_bytes!("../assets/roof-flat-0.2.0/object.ifcx");

/// The values that make a new flat roof use this object: its version, its fall and its parapet.
/// `fall` is rise per metre of run; `direction` is in degrees counter-clockwise from +x, towards the
/// low edge; the heights and thicknesses are in metres.
#[must_use]
pub fn new_values(
    fall: f64,
    direction: f64,
    parapet: bool,
    parapet_height: f64,
    parapet_thickness: f64,
) -> Map<String, Value> {
    let mut values = Map::new();
    values.insert(crate::library_versions::VERSION_KEY.into(), json!(VERSION));
    values.insert("fall".into(), json!(fall));
    values.insert("fall_direction".into(), json!(direction));
    values.insert("parapet".into(), json!(parapet));
    values.insert("parapet_height".into(), json!(parapet_height));
    values.insert("parapet_thickness".into(), json!(parapet_thickness));
    values
}

/// Whether a roof's values make it the flat roof: its `form` is `flat`.
pub fn is_flat(values: &Map<String, Value>) -> bool {
    values.get("form").and_then(Value::as_str) == Some("flat")
}

/// The built-in flat roof type, loaded once.
pub(crate) fn flat_type() -> Result<&'static (Library, Object), WallError> {
    static FLAT: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&FLAT, || built_in(ROOF_TYPE, ROOF_OBJECT))
}

/// A closed ring of points as OPO takes a boundary or a hole: in metres, the last point not repeated.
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

/// The solids of a flat roof over `outline`, with `holes` cut through its deck, in the model's unit.
/// `unit` is the model's unit in millimetres.
///
/// # Errors
///
/// When the outline is not one OPO accepts, or a solid cannot be made.
pub fn solids(
    outline: &[Point],
    holes: &[Vec<Point>],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    // A flat roof's eave, where it has one, runs round a courtyard too: it shrinks the opening the same way.
    let shrunk = crate::roof_overhang::holes_overhung(holes, values, unit)?;
    let holes: &[Vec<Point>] = &shrunk;
    let (library, object) = flat_type()?;
    let mut inputs = Map::new();
    inputs.insert("boundary".to_owned(), ring(outline, unit));
    inputs.insert(
        "holes".to_owned(),
        Value::Array(holes.iter().map(|hole| ring(hole, unit)).collect()),
    );
    let evaluated = object
        .evaluate(library, values, &inputs, None)
        .map_err(failed)?;
    // OPO's solids come in millimetres, with their reference face at height zero: scale them to the
    // model's unit and lift them to the outline's height (its level), as the pitched roof does.
    let lift = outline.first().map_or(0.0, |p| p[2]);
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, lift, 1.0];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_flat_roof_at_3000_mm_is_its_outline_area_times_its_thickness_on_the_level() {
        // By hand, in millimetres. The outline is 6000 by 4000, so its area is 24 000 000 mm². The
        // layers are 5 mm membrane, 160 mm insulation and 200 mm concrete: 365 mm in all. With no fall
        // and no parapet the deck is a prism: 24 000 000 x 365 = 8 760 000 000 mm³. Its top is the
        // reference face at the outline's level, 3000 mm, so it runs from 3000 - 365 = 2635 mm up to
        // 3000 mm.
        let outline: Vec<Point> = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]]
            .iter()
            .map(|p| [p[0], p[1], 3000.0])
            .collect();
        let values = new_values(0.0, 270.0, false, 0.3, 0.2);
        let bodies = solids(&outline, &[], &values, 1.0).expect("a flat roof");
        let volume: f64 = bodies.iter().map(|b| b.volume().expect("a solid")).sum();
        assert!((volume - 8.76e9).abs() < 1e-6 * 8.76e9, "{volume}");
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for body in &bodies {
            let (min, max) = body.bounds().expect("bounds");
            low = low.min(min[2]);
            high = high.max(max[2]);
        }
        assert!((low - 2635.0).abs() < 1e-3, "soffit at {low}");
        assert!((high - 3000.0).abs() < 1e-3, "top at {high}");
    }

    /// The test values of the object: a 6 by 4 m boundary, a 2 % fall towards -y, a parapet.
    fn roof_volume(unit: f64, scale: f64) -> f64 {
        let outline: Vec<Point> = [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]
            .iter()
            .map(|p| [p[0] * scale, p[1] * scale, 0.0])
            .collect();
        let values = new_values(0.02, 270.0, true, 0.3, 0.2);
        let bodies = solids(&outline, &[], &values, unit).expect("a flat roof");
        bodies.iter().map(|b| b.volume().expect("a solid")).sum()
    }

    #[test]
    fn a_flat_roof_has_the_same_volume_in_a_millimetre_and_a_metre_model() {
        let in_mm = roof_volume(1.0, 1000.0);
        let in_m = roof_volume(1000.0, 1.0);
        assert!(in_m > 0.0, "{in_m}");
        assert!((in_mm / 1e9 - in_m).abs() < in_m * 1e-6, "{in_mm} {in_m}");
    }
}
