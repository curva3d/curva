//! The wall types the Type option offers (spec `docs/specs/opo-walls-and-doors.md` §4): the five
//! examples in OPO's library (`assets/IfcWall/layers/types-examples.ifcx`), each with the values
//! it sets, and the default, which sets none: the built-in wall's own layers.

use serde_json::{Map, Value, json};

const TYPES: &[u8] = include_bytes!("../assets/IfcWall/layers/types-examples.ifcx");

/// The name the default wall type has in the Type option.
pub const DEFAULT_NAME: &str = "Default";

/// One wall type: its name and the values it sets on a wall (layers, `is_external`,
/// `load_bearing`, `location_line`), as OPO keeps them.
#[derive(Clone, Debug, PartialEq)]
pub struct WallType {
    /// The name the type has in the Type option.
    pub name: String,
    /// The values it sets; none for the default.
    pub values: Map<String, Value>,
}

/// The default first, then the library's example types in the file's order.
#[must_use]
pub fn wall_types() -> Vec<WallType> {
    let mut out = vec![WallType {
        name: DEFAULT_NAME.to_owned(),
        values: Map::new(),
    }];
    let Ok(file) = serde_json::from_slice::<Value>(TYPES) else {
        return out;
    };
    for entry in file["data"].as_array().into_iter().flatten() {
        let attributes = &entry["attributes"];
        let (Some(name), Some(values)) = (
            attributes["bsi::ifc::prop::TypeName"].as_str(),
            attributes["opo::values"].as_object(),
        ) else {
            continue;
        };
        out.push(WallType {
            name: name.to_owned(),
            values: values.clone(),
        });
    }
    out
}

/// The values a type named `name` sets, if there is one.
#[must_use]
pub fn wall_type_values(name: &str) -> Option<Map<String, Value>> {
    wall_types()
        .into_iter()
        .find(|t| t.name == name)
        .map(|t| t.values)
}

/// The build-up a wall has when it keeps none of its own: 15 mm plaster, 200 mm concrete block (core),
/// 15 mm plaster, 230 mm in all. This is the library default before #239. Curva keeps it, so that a
/// building does not change when Curva is updated.
#[must_use]
pub fn default_build_up() -> Value {
    serde_json::json!([
        {"material": "plaster", "thickness": 0.015, "function": "finish"},
        {"material": "concrete_block", "thickness": 0.2, "function": "structure", "core": true},
        {"material": "plaster", "thickness": 0.015, "function": "finish"}
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_types_with_the_default_first() {
        let types = wall_types();
        assert_eq!(
            types.len(),
            6,
            "{:?}",
            types.iter().map(|t| &t.name).collect::<Vec<_>>()
        );
        assert_eq!(types[0].name, DEFAULT_NAME);
        assert!(types[0].values.is_empty());
        assert!(types[1..].iter().all(|t| t.values.contains_key("layers")));
    }

    #[test]
    fn concrete_200_is_one_layer_of_200_mm() {
        let values = wall_type_values("Concrete 200").expect("a type");
        let layers = values["layers"].as_array().expect("layers");
        assert_eq!(layers.len(), 1);
        assert!((layers[0]["thickness"].as_f64().unwrap() - 0.2).abs() < 1e-12);
    }
}
