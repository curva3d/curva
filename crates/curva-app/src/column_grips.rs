//! The value handles of a column: its turn, its height, and its width and depth. A column's path
//! and sizes are kept in metres, so these handles read and write metres, and show millimetres.
//! The width runs along the turn in plan, and the depth across it; a column's base is its first
//! face, so a width grip moves the face on its far side.

use crate::object_handles::{Anchor, ValueHandle};
use curva_document::opo::{OpoObject, PATH};
use serde_json::{Value, json};

/// A column's turn, in degrees, as its `roll` keeps it.
fn column_roll(o: &OpoObject) -> f64 {
    o.values.get("roll").and_then(Value::as_f64).unwrap_or(0.0)
}

fn set_column_roll(o: &mut OpoObject, degrees: f64) {
    o.values.insert("roll".to_owned(), json!(degrees));
}

/// A column's turn, dragged up or down at its top, in 15 degree steps.
pub(crate) const COLUMN_ROLL: ValueHandle = ValueHandle {
    name: "column turn grip",
    label: "Turn",
    unit: "°",
    decimals: 0,
    anchor: Anchor::First,
    up: false,
    tracks: false,
    centred: false,
    angle: true,
    plan_angle: Some(column_across as fn(&OpoObject) -> f64),
    offset_mm: 300.0,
    px_per_1000: Some(3000.0),
    read: column_roll,
    write: set_column_roll,
    step: 15.0,
    min: -360.0,
    max: 360.0,
    refuse: None,
};

fn column_height_mm(o: &OpoObject) -> f64 {
    match o.inputs.get(PATH).map(Vec::as_slice) {
        Some([base, top, ..]) => (top[2] - base[2]) * 1000.0,
        _ => 0.0,
    }
}

/// Sets the top of a column above its base: its path is kept in metres, so a height in millimetres
/// is divided by a thousand. A typed height is the column's own; it does not follow the level above.
fn set_column_height_mm(o: &mut OpoObject, mm: f64) {
    if let Some(points) = o.inputs.get_mut(PATH)
        && points.len() >= 2
    {
        points[1][2] = points[0][2] + mm / 1000.0;
    }
}

/// A column's height, dragged up from its base, in millimetres.
pub(crate) const COLUMN_HEIGHT: ValueHandle = ValueHandle {
    name: "column height grip",
    label: "Height",
    unit: " mm",
    decimals: 0,
    anchor: Anchor::First,
    up: true,
    tracks: true,
    centred: false,
    angle: false,
    plan_angle: None,
    offset_mm: 0.0,
    px_per_1000: None,
    read: column_height_mm,
    write: set_column_height_mm,
    step: 10.0,
    min: 10.0,
    max: 100_000.0,
    refuse: None,
};

/// A column's turn plus a quarter turn: the direction across it in plan.
fn column_across(o: &OpoObject) -> f64 {
    column_roll(o) + 90.0
}

/// A size kept in metres in the column's values, read in millimetres.
fn metres_mm(o: &OpoObject, key: &str) -> f64 {
    o.values.get(key).and_then(Value::as_f64).unwrap_or(0.0) * 1000.0
}

/// Sets a size kept in metres in the column's values, from millimetres.
fn set_metres(o: &mut OpoObject, key: &str, mm: f64) {
    o.values.insert(key.to_owned(), json!(mm / 1000.0));
}

fn column_width_mm(o: &OpoObject) -> f64 {
    metres_mm(o, "width")
}

fn set_column_width_mm(o: &mut OpoObject, mm: f64) {
    set_metres(o, "width", mm);
}

fn column_depth_mm(o: &OpoObject) -> f64 {
    metres_mm(o, "depth")
}

fn set_column_depth_mm(o: &mut OpoObject, mm: f64) {
    set_metres(o, "depth", mm);
}

/// A column's width, dragged or typed from its base along its turn, in millimetres.
pub(crate) const COLUMN_WIDTH: ValueHandle = ValueHandle {
    name: "column width grip",
    label: "Width",
    unit: " mm",
    decimals: 0,
    anchor: Anchor::First,
    up: false,
    tracks: true,
    centred: true,
    angle: false,
    plan_angle: Some(column_roll as fn(&OpoObject) -> f64),
    offset_mm: 0.0,
    px_per_1000: None,
    read: column_width_mm,
    write: set_column_width_mm,
    step: 10.0,
    min: 10.0,
    max: 100_000.0,
    refuse: None,
};

/// A column's depth, dragged or typed from its base across its turn, in millimetres.
pub(crate) const COLUMN_DEPTH: ValueHandle = ValueHandle {
    name: "column depth grip",
    label: "Depth",
    unit: " mm",
    decimals: 0,
    anchor: Anchor::First,
    up: false,
    tracks: true,
    centred: true,
    angle: false,
    plan_angle: Some(column_across as fn(&OpoObject) -> f64),
    offset_mm: 0.0,
    px_per_1000: None,
    read: column_depth_mm,
    write: set_column_depth_mm,
    step: 10.0,
    min: 10.0,
    max: 100_000.0,
    refuse: None,
};
