//! The value handles of a window: its sill and its top, both up from its host point on the wall.
//! The sill and height are kept in metres, so these handles read and write metres and show
//! millimetres; the top is the sill plus the height.

use crate::object_handles::{Anchor, ValueHandle};
use curva_document::opo::OpoObject;
use serde_json::{Value, json};

fn metres_mm(o: &OpoObject, key: &str) -> f64 {
    o.values.get(key).and_then(Value::as_f64).unwrap_or(0.0) * 1000.0
}

fn set_metres(o: &mut OpoObject, key: &str, mm: f64) {
    o.values.insert(key.to_owned(), json!(mm / 1000.0));
}

fn window_sill_mm(o: &OpoObject) -> f64 {
    metres_mm(o, "sill_height")
}

fn set_window_sill_mm(o: &mut OpoObject, mm: f64) {
    set_metres(o, "sill_height", mm);
}

/// The top of a window: its sill plus its height, in millimetres.
fn window_top_mm(o: &OpoObject) -> f64 {
    metres_mm(o, "sill_height") + metres_mm(o, "height")
}

/// Sets a window's top: its height becomes the top less the sill, and never less than nothing.
fn set_window_top_mm(o: &mut OpoObject, mm: f64) {
    let sill = metres_mm(o, "sill_height");
    set_metres(o, "height", (mm - sill).max(0.0));
}

/// A window's sill, dragged up from its host point on the wall, in millimetres.
pub(crate) const WINDOW_SILL: ValueHandle = ValueHandle {
    name: "window sill grip",
    label: "Sill",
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
    read: window_sill_mm,
    write: set_window_sill_mm,
    step: 10.0,
    min: 0.0,
    max: 10_000.0,
    refuse: None,
};

/// A window's top, dragged up from its host point on the wall, in millimetres.
pub(crate) const WINDOW_TOP: ValueHandle = ValueHandle {
    name: "window top grip",
    label: "Top",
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
    read: window_top_mm,
    write: set_window_top_mm,
    step: 10.0,
    min: 10.0,
    max: 100_000.0,
    refuse: None,
};

/// A door's height, dragged up from its host point on the wall, in millimetres. A door keeps no
/// sill, so its height runs from the floor at the host point.
pub(crate) const DOOR_HEIGHT: ValueHandle = ValueHandle {
    name: "door height grip",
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
    read: door_height_mm,
    write: set_door_height_mm,
    step: 10.0,
    min: 10.0,
    max: 100_000.0,
    refuse: None,
};

fn door_height_mm(o: &OpoObject) -> f64 {
    metres_mm(o, "height")
}

fn set_door_height_mm(o: &mut OpoObject, mm: f64) {
    set_metres(o, "height", mm);
}
