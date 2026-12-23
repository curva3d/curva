//! The hatch definitions of OPO's material tables (`opo::materials` and `opo::hatches` in the
//! built-in object files, OPO decision 0011): what each material's cut hatch draws, so a plan
//! carries the definition itself, not a pattern name (#987).
//!
//! The files give angles in degrees; a plan's line families are in radians, and every other
//! length stays in metres, as OPO gives it.

use curva_document::plan::{HatchDef, HatchSpec, LineFamily, ScaleMode};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The wall and door object files whose material tables the builder reads.
const FILES: &[&[u8]] = &[
    include_bytes!("../assets/IfcWall/object.ifcx"),
    include_bytes!("../assets/door-single-swing/object.ifcx"),
];

/// The material key → definition table of the built-in files, read once. A key without a cut
/// hatch, or whose hatch has no definition, has `spec: None`.
pub(crate) fn materials() -> &'static HashMap<String, HatchDef> {
    static TABLE: OnceLock<HashMap<String, HatchDef>> = OnceLock::new();
    TABLE.get_or_init(|| from_files(FILES))
}

/// The hatch definition of a material key in the built-in object files, as a plan draws it. `None` for a key
/// the table does not define, so a caller keeps its plain fill.
#[must_use]
pub fn hatch_of(key: &str) -> Option<HatchDef> {
    materials().get(key).cloned()
}

/// The material table of the given object files. The first file that defines a key wins.
pub(crate) fn from_files(files: &[&[u8]]) -> HashMap<String, HatchDef> {
    let mut hatches: HashMap<String, HatchSpec> = HashMap::new();
    let mut materials: Vec<(String, Option<String>)> = Vec::new();
    for file in files {
        let Ok(value) = serde_json::from_slice::<Value>(file) else {
            continue;
        };
        if let Some(table) = find(&value, "opo::hatches").and_then(Value::as_object) {
            for (name, def) in table {
                if let Some(spec) = spec_of(def) {
                    hatches.entry(name.clone()).or_insert(spec);
                }
            }
        }
        if let Some(table) = find(&value, "opo::materials").and_then(Value::as_object) {
            for (key, def) in table {
                let cut = def
                    .get("cut")
                    .and_then(|c| c.get("hatch"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                materials.push((key.clone(), cut));
            }
        }
    }
    let mut out = HashMap::new();
    for (key, cut) in materials {
        let spec = cut.and_then(|name| hatches.get(&name).cloned());
        out.entry(key.clone()).or_insert(HatchDef {
            material: key,
            spec,
        });
    }
    out
}

/// The first object under `key`, searched depth first.
fn find<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map
            .get(key)
            .or_else(|| map.values().find_map(|v| find(v, key))),
        Value::Array(items) => items.iter().find_map(|v| find(v, key)),
        _ => None,
    }
}

/// What a hatch definition draws: lines (in radians, metres) or a solid colour.
fn spec_of(def: &Value) -> Option<HatchSpec> {
    match def.get("kind")?.as_str()? {
        "solid" => Some(HatchSpec::Solid {
            colour: def.get("colour")?.as_str()?.to_owned(),
        }),
        "lines" => {
            let scale = match def.get("scale_mode").and_then(Value::as_str) {
                Some("model") => ScaleMode::Model,
                _ => ScaleMode::Paper,
            };
            let families = def
                .get("lines")?
                .as_array()?
                .iter()
                .map(family)
                .collect::<Option<Vec<_>>>()?;
            Some(HatchSpec::Lines { scale, families })
        }
        _ => None,
    }
}

fn family(line: &Value) -> Option<LineFamily> {
    Some(LineFamily {
        angle: line.get("angle")?.as_f64()?.to_radians(),
        origin: pair(line.get("origin")?)?,
        offset: pair(line.get("offset")?)?,
        dashes: match line.get("dashes") {
            Some(d) => d
                .as_array()?
                .iter()
                .map(Value::as_f64)
                .collect::<Option<Vec<_>>>()?,
            None => Vec::new(),
        },
    })
}

fn pair(value: &Value) -> Option<[f64; 2]> {
    let a = value.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_table_has_the_wall_and_door_materials() {
        let table = materials();
        // A block wall layer: a line hatch, its angles in radians.
        let block = table.get("concrete_block").expect("block is defined");
        match &block.spec {
            Some(HatchSpec::Lines { scale, families }) => {
                assert_eq!(*scale, ScaleMode::Paper);
                assert!((families[0].angle - 45f64.to_radians()).abs() < 1e-12);
            }
            other => panic!("block is lines, got {other:?}"),
        }
        // Light grey is a solid colour, kept as OPO's hex string.
        let light = table.get("plasterboard").expect("plasterboard is defined");
        assert_eq!(
            light.spec,
            Some(HatchSpec::Solid {
                colour: "#d4d4d4".to_owned()
            })
        );
        // The door's stainless steel fills solid dark.
        assert!(table.get("stainless_steel").expect("steel").spec.is_some());
    }

    #[test]
    fn a_material_without_a_definition_has_no_spec() {
        let text = br#"{"opo::materials":{"mystery":{"cut":{"hatch":"nothing_here"}}}}"#;
        let table = from_files(&[text]);
        let mystery = table.get("mystery").expect("the key is there");
        assert_eq!(mystery.material, "mystery");
        assert_eq!(mystery.spec, None);
    }
}
