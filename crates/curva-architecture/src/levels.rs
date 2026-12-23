//! Walls on levels (spec `docs/specs/levels.md`). The wall object takes every storey to be 3 m
//! high (opo-format/opo-rs#66), so a wall reaching the level above gets its height worked out
//! here from the two levels, and is handed to it as its own height.

use crate::convert::MM;
use curva_document::levels::{Levels, OnLevel};
use serde_json::{Map, Value};

/// The values a wall is built from. Its top follows the level above when it reaches it, and its
/// bottom the level below when it reaches that; otherwise each keeps its own. `base` is its path's
/// height in millimetres, `unit_mm` the model's unit. The offsets and heights are stored in metres.
#[must_use]
pub fn values_on_level(
    levels: &Levels,
    unit_mm: f64,
    level: Option<OnLevel>,
    values: &Map<String, Value>,
    base: f64,
) -> Map<String, Value> {
    let mut built = values.clone();
    let Some(level) = level else {
        return built;
    };
    let above = level
        .reaches_above
        .then(|| levels.above(level.id))
        .flatten();
    let below = level
        .reaches_below
        .then(|| levels.below(level.id))
        .flatten();
    if above.is_none() && below.is_none() {
        return built;
    }
    // The offsets are stored in metres.
    let offset = |name: &str| values.get(name).and_then(Value::as_f64).unwrap_or(0.0) * MM;
    let own_base = base + offset("base_offset");
    let bottom = below.map_or(own_base, |below| {
        below.elevation * unit_mm + offset("bottom_offset")
    });
    let top = match above {
        Some(above) => above.elevation * unit_mm + offset("top_offset"),
        None => own_base + offset("unconnected_height"),
    };
    let height = top - bottom;
    if height >= 1.0 {
        built.insert("top_mode".into(), "unconnected".into());
        built.insert("base_offset".into(), ((bottom - base) / MM).into());
        built.insert("unconnected_height".into(), (height / MM).into());
    }
    built
}
