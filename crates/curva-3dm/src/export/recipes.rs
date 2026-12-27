//! An object's recipe as a record: how it was made from other objects, its inputs by their ids in
//! the file, and the fingerprints of the shapes it was made from, so a file opened later knows
//! what Rhino changed.

use super::objects::Tables;
use super::*;
use curva_document::Recipe;
use serde_json::{Value, json};

/// The recipe's record body: `{"recipe": ..., "prints": {input id: fingerprint}}`. The inputs
/// name their objects by the ids the file gives them. `None` when an input is not in the file.
pub(super) fn body(t: &Tables<'_>, recipe: &Recipe) -> Option<Vec<u8>> {
    let mut value = serde_json::to_value(recipe).ok()?;
    for input in value.get_mut("inputs")?.as_array_mut()? {
        if let Some(id) = input.get("Linked").and_then(Value::as_u64) {
            let uuid = t.object_uuids.get(&id)?;
            *input = json!({ "Linked": uuid.text() });
        }
    }
    serde_json::to_vec(&json!({ "recipe": value, "prints": {} })).ok()
}

/// Fills in each recipe record's fingerprints of its inputs, once every object is written.
pub(super) fn stamp_inputs(model: &mut Model) {
    let stamps: Vec<(usize, u64, Vec<u8>)> = model
        .objects
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            let (_, bytes) = (o.attributes.records.iter())
                .find(|(c, _)| *c == crate::own_record::RECIPE_CLASS)?;
            let crate::own_record::Decoded::Current { fingerprint, body } =
                crate::own_record::decode(bytes)
            else {
                return None;
            };
            let mut value: Value = serde_json::from_slice(&body).ok()?;
            let inputs: Vec<String> = value["recipe"]["inputs"]
                .as_array()?
                .iter()
                .filter_map(|input| {
                    input
                        .get("Linked")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .collect();
            let mut prints = serde_json::Map::new();
            for uuid in inputs {
                let found = model
                    .objects
                    .iter()
                    .find(|m| m.attributes.id.text() == uuid)?;
                prints.insert(uuid, json!(geometry_fingerprint([&found.geometry])));
            }
            value["prints"] = Value::Object(prints);
            let body = serde_json::to_vec(&value).ok()?;
            Some((i, fingerprint, body))
        })
        .collect();
    for (i, fingerprint, body) in stamps {
        let record = crate::own_record::encode(fingerprint, &body);
        let records = &mut model.objects[i].attributes.records;
        records.retain(|(c, _)| *c != crate::own_record::RECIPE_CLASS);
        records.push((crate::own_record::RECIPE_CLASS, record));
    }
}
