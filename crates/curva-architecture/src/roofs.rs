//! Roofs drawn in Curva, built by OPO's `roof-pitched` object (spec `docs/specs/roofs.md`, step 1).
//!
//! Step 1 is the object itself: it loads the library's `roof-pitched` (a shed, gable or hip on a
//! rectangle), evaluates it with a boundary and its own settings, and reads OPO's derived values
//! (the area of the slopes, the ridge, the volume). The Roof command comes in step 2.
//!
//! The asset `assets/RoofPitched/object.ifcx` is built from `opo-format/library` at
//! `objects/roof-pitched` with `opo build`, the way the wall and slab templates are built.

use crate::walls::{WallError, built_in, cached, failed};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value};

/// The library's `roof-pitched`, built in (see `assets/README.md`).
const ROOF_OBJECT: &[u8] = include_bytes!("../assets/RoofPitched/object.ifcx");

/// The folder the built-in roof is cached in, and the name it goes by.
const ROOF_NAME: &str = "RoofPitched";

/// The built-in roof, loaded once.
pub(crate) fn roof_type() -> Result<&'static (Library, Object), WallError> {
    static ROOF: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&ROOF, || built_in(ROOF_NAME, ROOF_OBJECT))
}

/// OPO's evaluation of a roof on `boundary` (its eaves outline, in metres, in the object's plane)
/// with `values` (its own settings: `form`, `slope_mode`, `slope`, `ridge_height`, and so on).
///
/// # Errors
///
/// When the built-in roof cannot be loaded, or OPO refuses the boundary or the settings.
pub fn evaluate(
    boundary: &[[f64; 2]],
    values: &Map<String, Value>,
) -> Result<Evaluated<'static>, WallError> {
    let (library, object) = roof_type()?;
    let mut inputs = Map::new();
    inputs.insert("boundary".to_owned(), serde_json::json!(boundary));
    object
        .evaluate(library, values, &inputs, None)
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A 10 by 6 metre rectangle, from the origin.
    const RECTANGLE: [[f64; 2]; 4] = [[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];

    fn settings(form: &str, slope: f64) -> Map<String, Value> {
        let mut values = Map::new();
        values.insert("form".into(), json!(form));
        values.insert("slope_mode".into(), json!("angle"));
        values.insert("slope".into(), json!(slope));
        values
    }

    fn number(evaluated: &Evaluated<'_>, expr: &str) -> f64 {
        evaluated
            .value(expr)
            .expect("evaluates")
            .as_f64()
            .unwrap_or_else(|| panic!("{expr} is a number"))
    }

    #[test]
    fn a_gable_at_30_degrees_has_its_slopes_ridge_and_rise_from_the_library_sheet() {
        // The library's test values for a 10 by 6 m boundary at 30 degrees.
        let roof = evaluate(&RECTANGLE, &settings("gable", 30.0)).expect("builds");
        assert!((number(&roof, "slopes_area") - 69.282).abs() < 1e-3);
        assert!((number(&roof, "ridge_length") - 10.0).abs() < 1e-6);
        assert!((number(&roof, "ridge_rise") - 1.732).abs() < 1e-3);
    }

    #[test]
    fn a_hip_at_30_degrees_has_a_ridge_four_metres_long() {
        let roof = evaluate(&RECTANGLE, &settings("hip", 30.0)).expect("builds");
        assert!((number(&roof, "slopes_area") - 69.282).abs() < 1e-3);
        assert!((number(&roof, "ridge_length") - 4.0).abs() < 1e-6);
        assert!((number(&roof, "ridge_rise") - 1.732).abs() < 1e-3);
    }

    #[test]
    fn a_shed_at_10_degrees_has_the_slope_the_sheet_gives() {
        // 60 m2 of boundary over cos 10 degrees: the sheet's 60.926 m2.
        let roof = evaluate(&RECTANGLE, &settings("shed", 10.0)).expect("builds");
        assert!((number(&roof, "slopes_area") - 60.926).abs() < 1e-3);
    }

    #[test]
    fn a_rectangle_turned_a_quarter_turn_gives_the_same_slope_area() {
        // The object takes axis-aligned boundaries only. A quarter turn keeps the rectangle
        // axis-aligned, so its slopes must come out the same. A drawn angle is placed by the
        // command (step 2), not checked here.
        let turned = [[0.0, 0.0], [0.0, 10.0], [-6.0, 10.0], [-6.0, 0.0]];
        let axis = evaluate(&RECTANGLE, &settings("gable", 30.0)).expect("builds");
        let quarter = evaluate(&turned, &settings("gable", 30.0)).expect("builds");
        assert!((number(&quarter, "slopes_area") - number(&axis, "slopes_area")).abs() < 1e-6);
    }
}
