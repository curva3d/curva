//! The saved form of a recipe. Its inputs are read one by one: when one is a kind this build
//! does not know, the whole list is kept as it was written and written back unchanged.

use super::{LoftInput, Recipe};
use serde::{Deserialize, Serialize};

/// A recipe as it is saved.
#[derive(Serialize, Deserialize)]
pub(crate) struct RecipeRecord {
    maker: String,
    version: u32,
    #[serde(default)]
    options: serde_json::Value,
    inputs: Vec<serde_json::Value>,
}

impl From<RecipeRecord> for Recipe {
    fn from(record: RecipeRecord) -> Self {
        let parsed: Result<Vec<LoftInput>, _> = record
            .inputs
            .iter()
            .cloned()
            .map(serde_json::from_value)
            .collect();
        match parsed {
            Ok(inputs) => Self {
                maker: record.maker,
                version: record.version,
                options: record.options,
                inputs,
                unknown_inputs: None,
            },
            Err(_) => Self {
                maker: record.maker,
                version: record.version,
                options: record.options,
                inputs: Vec::new(),
                unknown_inputs: Some(record.inputs),
            },
        }
    }
}

impl From<Recipe> for RecipeRecord {
    fn from(recipe: Recipe) -> Self {
        let inputs = match recipe.unknown_inputs {
            Some(raw) => raw,
            None => recipe
                .inputs
                .iter()
                .map(|input| serde_json::to_value(input).unwrap_or_default())
                .collect(),
        };
        Self {
            maker: recipe.maker,
            version: recipe.version,
            options: recipe.options,
            inputs,
        }
    }
}
