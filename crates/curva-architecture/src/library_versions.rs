//! What an object saved before a newer library version keeps (`docs/library/object-migration.md`).
//!
//! A door or window saved before the newest library version has no `object_version` value. Its
//! values are given the old defaults the newer version changed, and a sill projection saved under
//! its old name is given the new names, so the object keeps the geometry it was saved with. A
//! value the object already has is never changed. An object that has `object_version` (from the
//! version it was built with) is taken as it is.

use crate::doors::DOOR_TYPE;
use crate::windows::WINDOW_TYPE;
use serde_json::{Map, Value, json};

/// The value that says which library version an object was built with.
pub const VERSION_KEY: &str = "object_version";

/// The library version the bundled door and window are built at, and the version new objects are
/// given.
pub const CURRENT: &str = "0.11.1";

/// The fit gap the door had before 0.11.1 (metres), now 0.
const OLD_DOOR_FIT_GAP: f64 = 0.005;

/// The window's fitting gap before 0.11.1 (metres), now 0.
const OLD_WINDOW_FITTING_GAP: f64 = 0.01;

/// Gives an object saved before the newest library version the values it had then, where the
/// newer version has changed a default or a name. `values` is the object's values as they are
/// stored; nothing already there is changed.
pub fn keep_old_meaning(opo_type: &str, values: &mut Map<String, Value>) {
    if values.contains_key(VERSION_KEY) {
        return;
    }
    write_old_meaning(opo_type, values);
}

/// Switches an object saved before versions to the newest library version: it keeps its old
/// meaning in its own values, and is then given the newest version, so the newest object takes
/// it from here. An object that already has a version is left as it is.
pub fn switch_to_current(opo_type: &str, values: &mut Map<String, Value>) {
    if values.contains_key(VERSION_KEY) {
        return;
    }
    write_old_meaning(opo_type, values);
    values.insert(VERSION_KEY.to_owned(), json!(CURRENT));
}

/// Writes the values the old version gave, where the object has none (see [`keep_old_meaning`]).
fn write_old_meaning(opo_type: &str, values: &mut Map<String, Value>) {
    if opo_type == DOOR_TYPE {
        for name in ["fit_gap", "fit_gap_top"] {
            values
                .entry(name.to_owned())
                .or_insert_with(|| json!(OLD_DOOR_FIT_GAP));
        }
    } else if opo_type == WINDOW_TYPE {
        // The old sill projection drove both sides of the sill, so both new names get its value.
        if let Some(old) = values.get("sill_projection").cloned() {
            for name in ["inner_sill_projection", "outer_sill_projection"] {
                values.entry(name.to_owned()).or_insert_with(|| old.clone());
            }
        }
        values
            .entry("fitting_gap".to_owned())
            .or_insert_with(|| json!(OLD_WINDOW_FITTING_GAP));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn an_old_door_keeps_the_fit_gap_it_was_drawn_with() {
        let mut values = map(json!({"nominal_width": 0.9, "nominal_height": 2.1}));
        keep_old_meaning(DOOR_TYPE, &mut values);
        assert_eq!(values["fit_gap"], json!(0.005));
        assert_eq!(values["fit_gap_top"], json!(0.005));
        assert_eq!(values["nominal_width"], json!(0.9));
    }

    #[test]
    fn a_fit_gap_the_door_already_has_is_kept() {
        let mut values = map(json!({"fit_gap": 0.002}));
        keep_old_meaning(DOOR_TYPE, &mut values);
        assert_eq!(values["fit_gap"], json!(0.002));
        assert_eq!(values["fit_gap_top"], json!(0.005));
    }

    #[test]
    fn an_old_window_sill_goes_to_both_sides() {
        let mut values = map(json!({"sill_projection": 0.10}));
        keep_old_meaning(WINDOW_TYPE, &mut values);
        assert_eq!(values["inner_sill_projection"], json!(0.10));
        assert_eq!(values["outer_sill_projection"], json!(0.10));
        assert_eq!(values["fitting_gap"], json!(0.01));
    }

    #[test]
    fn an_old_window_with_no_sill_value_gets_no_sill() {
        let mut values = map(json!({}));
        keep_old_meaning(WINDOW_TYPE, &mut values);
        assert!(!values.contains_key("inner_sill_projection"));
        assert!(!values.contains_key("outer_sill_projection"));
    }

    #[test]
    fn an_object_built_with_a_version_is_taken_as_it_is() {
        let mut values = map(json!({VERSION_KEY: "0.11.1", "sill_projection": 0.10}));
        keep_old_meaning(WINDOW_TYPE, &mut values);
        assert!(!values.contains_key("fitting_gap"));
        assert!(!values.contains_key("inner_sill_projection"));
        let mut door = map(json!({VERSION_KEY: "0.11.1"}));
        keep_old_meaning(DOOR_TYPE, &mut door);
        assert!(!door.contains_key("fit_gap"));
    }

    #[test]
    fn a_wall_is_never_changed_here() {
        let mut values = map(json!({"layers": []}));
        keep_old_meaning("IfcWall", &mut values);
        assert_eq!(values.len(), 1);
    }

    #[test]
    fn switching_an_old_door_keeps_its_meaning_and_takes_the_version() {
        let mut values = map(json!({"nominal_width": 0.9}));
        switch_to_current(DOOR_TYPE, &mut values);
        assert_eq!(values["fit_gap"], json!(0.005));
        assert_eq!(values["fit_gap_top"], json!(0.005));
        assert_eq!(values[VERSION_KEY], json!(CURRENT));
    }

    #[test]
    fn switching_an_old_window_gives_its_sill_to_both_sides() {
        let mut values = map(json!({"sill_projection": 0.02}));
        switch_to_current(WINDOW_TYPE, &mut values);
        assert_eq!(values["inner_sill_projection"], json!(0.02));
        assert_eq!(values["outer_sill_projection"], json!(0.02));
        assert_eq!(values["fitting_gap"], json!(0.01));
    }

    #[test]
    fn switching_a_versioned_object_changes_nothing() {
        let mut values = map(json!({VERSION_KEY: "0.11.1", "nominal_width": 0.9}));
        let before = values.clone();
        switch_to_current(DOOR_TYPE, &mut values);
        assert_eq!(values, before);
    }
}
