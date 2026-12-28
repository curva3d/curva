//! Walls on levels (spec `docs/specs/levels.md`). The wall object takes every storey to be 3 m
//! high (opo-format/opo-rs#66), so a wall reaching the level above gets its height worked out
//! here from the two levels, and is handed to it as its own height.

use crate::convert::MM;
use curva_document::levels::{Levels, OnLevel};
use serde_json::{Map, Value};

/// The values a wall is built from: its own, with its height replaced when it reaches the level
/// above and there is one. `base` is its path's height in millimetres, `unit_mm` the model's
/// unit. A wall whose base is at or above that level keeps its own height.
#[must_use]
pub fn values_on_level(
    levels: &Levels,
    unit_mm: f64,
    level: Option<OnLevel>,
    values: &Map<String, Value>,
    base: f64,
) -> Map<String, Value> {
    let mut built = values.clone();
    let Some(above) = level
        .filter(|level| level.reaches_above)
        .and_then(|level| levels.above(level.id))
    else {
        return built;
    };
    // The offsets are stored in metres.
    let offset = |name: &str| values.get(name).and_then(Value::as_f64).unwrap_or(0.0) * MM;
    let height = above.underside() * unit_mm + offset("top_offset") - base - offset("base_offset");
    if height >= 1.0 {
        built.insert("top_mode".into(), "unconnected".into());
        built.insert("unconnected_height".into(), (height / MM).into());
    }
    built
}
