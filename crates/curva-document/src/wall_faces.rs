//! Where a wall's faces lie from its path. The IFC export and the room finder both use these, so a
//! room and the wall beside it can never disagree about where a face is.

use serde_json::{Map, Value};

/// Millimetres in a metre, as a wall's layers are given in metres.
pub const METRE: f64 = 1000.0;

/// The total thickness of a wall's layers, in millimetres: OPO's `sum(layers.thickness)`. None
/// when the wall keeps no layers.
#[must_use]
pub fn total_thickness_mm(values: &Map<String, Value>) -> Option<f64> {
    let layers = values.get("layers")?.as_array()?;
    let metres: f64 = layers
        .iter()
        .filter_map(|layer| layer.get("thickness")?.as_f64())
        .sum();
    Some(metres * METRE)
}

/// The distance in millimetres from the wall's path to its front face (the left face as drawn),
/// positive to the left, for the wall's location line. The layers run from the front face toward
/// the right. A core line needs the type's core layer (the first with `core`) to place it; without
/// one, or for a line that is not known, there is no offset (`None`): the wall then gets no layer
/// set usage rather than a guessed one.
#[must_use]
pub fn front_offset(values: &Map<String, Value>, thickness: f64) -> Option<f64> {
    let core = || -> Option<(f64, f64)> {
        let mut before = 0.0;
        for layer in values.get("layers")?.as_array()? {
            let t = layer.get("thickness")?.as_f64()? * METRE;
            if layer.get("core").and_then(Value::as_bool) == Some(true) {
                return Some((before, t));
            }
            before += t;
        }
        None
    };
    match values.get("location_line")?.as_str()? {
        "wall_centre" => Some(thickness / 2.0),
        "finish_left" => Some(0.0),
        "finish_right" => Some(thickness),
        "core_centre" => core().map(|(before, t)| before + t / 2.0),
        "core_left" => core().map(|(before, _)| before),
        "core_right" => core().map(|(before, t)| before + t),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{front_offset, total_thickness_mm};
    use serde_json::{Map, Value, json};

    fn values(line: &str) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("location_line".into(), json!(line));
        m.insert(
            "layers".into(),
            json!([
                {"thickness": 0.02},
                {"thickness": 0.2, "core": true},
                {"thickness": 0.03}
            ]),
        );
        m
    }

    #[test]
    fn the_total_is_the_sum_of_the_layers_in_millimetres() {
        assert_eq!(total_thickness_mm(&values("wall_centre")), Some(250.0));
    }

    #[test]
    fn a_core_line_is_placed_on_the_core_layer() {
        assert_eq!(front_offset(&values("core_left"), 250.0), Some(20.0));
        assert_eq!(front_offset(&values("core_right"), 250.0), Some(220.0));
        assert_eq!(front_offset(&values("core_centre"), 250.0), Some(120.0));
    }

    #[test]
    fn a_finish_line_is_at_a_face_and_a_centre_line_at_half() {
        assert_eq!(front_offset(&values("finish_left"), 250.0), Some(0.0));
        assert_eq!(front_offset(&values("finish_right"), 250.0), Some(250.0));
        assert_eq!(front_offset(&values("wall_centre"), 250.0), Some(125.0));
    }
}
