//! The wall types the Type option offers (spec `docs/specs/opo-walls-and-doors.md` §4): the five
//! examples in OPO's library (`assets/IfcWall/layers/types-examples.ifcx`), each with the values
//! it sets, and the default, which sets none: the built-in wall's own layers.

use serde_json::{Map, Value};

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

/// One layer of a wall's build-up, as OPO keeps it, from the inside of the list outwards.
#[derive(Clone, Debug, PartialEq)]
pub struct WallLayer {
    /// The thickness in metres.
    pub thickness: f64,
    /// OPO's function for the layer, such as `structure`, `insulation` or `finish`.
    pub function: String,
    /// Whether OPO marks the layer as the wall's core (structural or insulating core).
    pub core: bool,
}

/// The layers a type named `name` sets, from the inside outwards. `None` when the type is not
/// there, or sets no layers (the default, whose layers are the built-in wall's own).
#[must_use]
pub fn wall_type_layers(name: &str) -> Option<Vec<WallLayer>> {
    let values = wall_type_values(name)?;
    let layers = values.get("layers")?.as_array()?;
    Some(
        layers
            .iter()
            .map(|layer| WallLayer {
                thickness: layer["thickness"].as_f64().unwrap_or(0.0),
                function: layer["function"].as_str().unwrap_or("").to_owned(),
                core: layer["core"].as_bool().unwrap_or(false),
            })
            .collect(),
    )
}

/// The total thickness of a layer list, in metres.
#[must_use]
pub fn total_thickness(layers: &[WallLayer]) -> f64 {
    layers.iter().map(|l| l.thickness).sum()
}

/// The wall style a built-in type makes in a model the first time it is chosen: its layers, with
/// their materials, from the inside outwards. `None` when the type gives no layers.
#[must_use]
pub fn built_in_style(name: &str) -> Option<curva_document::ObjectStyle> {
    let layers = wall_type_layers(name)?;
    let values = wall_type_values(name)?;
    let json_layers = values.get("layers")?.as_array()?;
    let count = u32::try_from(layers.len()).ok()?;
    let layers = layers
        .into_iter()
        .enumerate()
        .map(|(i, layer)| curva_document::ObjectLayer {
            id: u32::try_from(i + 1).unwrap_or(u32::MAX),
            thickness: layer.thickness,
            function: layer.function,
            core: layer.core,
            material: json_layers
                .get(i)
                .and_then(|l| l.get("material"))
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
        .collect();
    Some(curva_document::ObjectStyle {
        kind: "wall".to_owned(),
        name: name.to_owned(),
        sizes: Vec::new(),
        layers,
        next_layer_id: count + 1,
        values: std::collections::BTreeMap::new(),
        extra: std::collections::BTreeMap::new(),
    })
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

    #[test]
    fn the_default_sets_no_layers_so_none_are_reported() {
        assert!(wall_type_layers(DEFAULT_NAME).is_none());
        assert!(wall_type_layers("No such type").is_none());
    }

    #[test]
    fn concrete_200_reports_one_core_layer_of_200_mm() {
        let layers = wall_type_layers("Concrete 200").expect("layers");
        assert_eq!(layers.len(), 1);
        assert!(layers[0].core);
        assert!((total_thickness(&layers) - 0.2).abs() < 1e-12);
    }

    #[test]
    fn every_example_type_has_a_core_and_its_layers_add_up() {
        for t in wall_types().iter().skip(1) {
            let layers = wall_type_layers(&t.name).expect("layers");
            assert!(
                layers.iter().any(|l| l.core),
                "{} has no core layer",
                t.name
            );
            assert!(total_thickness(&layers) > 0.0, "{} is empty", t.name);
        }
    }
}
