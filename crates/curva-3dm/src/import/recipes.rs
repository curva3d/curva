//! Objects' recipes from their records: an object keeps its memory of how it was made when the
//! shape it was made from, and its inputs, are still as the record saw them. Otherwise the object
//! stays as drawn, and the report says why.

use super::*;
use crate::archive::Uuid;
use crate::own_record::{Decoded, RECIPE_CLASS, decode};
use curva_document::Recipe;
use serde_json::Value;

/// Restores the recipes of the objects that have one, with their inputs linked by their new ids.
pub(super) fn recipes_in(
    model: &Model,
    state: &mut State,
    report: &mut Report,
    numbers: &BTreeMap<Uuid, u64>,
) {
    for object in &model.objects {
        let Some((_, bytes)) = (object.attributes.records.iter()).find(|(c, _)| *c == RECIPE_CLASS)
        else {
            continue;
        };
        let Some(&id) = numbers.get(&object.attributes.id) else {
            continue;
        };
        let Decoded::Current { fingerprint, body } = decode(bytes) else {
            continue;
        };
        if crate::export::geometry_fingerprint([&object.geometry]) != fingerprint {
            report.notes.push("an object whose shape changed in another program: kept as drawn, its recipe left out".to_owned());
            continue;
        }
        let Ok(value) = serde_json::from_slice::<Value>(&body) else {
            continue;
        };
        if let Some(reason) = input_changed(model, &value) {
            report.notes.push(format!(
                "{reason}: kept as drawn, it can be remade from its inputs"
            ));
            continue;
        }
        let Some(recipe) = relinked(&value["recipe"], numbers) else {
            report.notes.push(
                "an object whose inputs are not in the file: kept as drawn, its recipe left out"
                    .to_owned(),
            );
            continue;
        };
        if let Some(slot) = state.objects.iter_mut().find(|o| o.id == id) {
            std::sync::Arc::make_mut(slot).recipe = Some(recipe);
        }
    }
}

/// A reason the object's inputs changed in the other program, if they did.
fn input_changed(model: &Model, value: &Value) -> Option<String> {
    let prints = value["prints"].as_object()?;
    for (uuid, print) in prints {
        let found = model
            .objects
            .iter()
            .find(|m| m.attributes.id.text() == *uuid);
        let same = found.is_some_and(|m| {
            print.as_u64() == Some(crate::export::geometry_fingerprint([&m.geometry]))
        });
        if !same {
            return Some("an input changed in another program".to_owned());
        }
    }
    None
}

/// The recipe with its linked inputs set to the ids they have now; `None` if one is not in the file.
fn relinked(recipe: &Value, numbers: &BTreeMap<Uuid, u64>) -> Option<Recipe> {
    let mut recipe = recipe.clone();
    for input in recipe.get_mut("inputs")?.as_array_mut()? {
        if let Some(uuid) = input.get("Linked").and_then(Value::as_str) {
            let id = *numbers.get(&Uuid::parse(uuid))?;
            *input = serde_json::json!({ "Linked": id });
        }
    }
    serde_json::from_value(recipe).ok()
}
