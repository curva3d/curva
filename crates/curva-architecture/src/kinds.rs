//! The kinds of door and window the library makes. A kind is its own OPO object type, so the kind
//! picks the object: a double door is `door-double-swing`, a fixed window `window-fixed`. A kind is
//! offered when its built file is bundled (see `BUNDLED`); the others are listed so that they
//! appear once their files are bundled, without a change here.

use crate::doors::DOOR_TYPE;
use crate::library_inputs;
use crate::walls::{WallError, built_in};
use crate::windows::WINDOW_TYPE;
use curva_document::opo::OpoObject;
use opo_engine::{Library, Object, Parameter};
use std::sync::Mutex;

/// One kind: the label the user sees and its object type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindOf {
    /// The label in the Kind option and in Properties.
    pub label: &'static str,
    /// The object type a door or window of this kind is.
    pub opo_type: &'static str,
}

/// The object of a plain opening: a hole in a wall with no door or window in it.
pub const OPENING_NICHE: &str = "opening-niche";

/// The door kinds, in the order the library lists them.
const DOORS: &[KindOf] = &[
    KindOf {
        label: "Single",
        opo_type: DOOR_TYPE,
    },
    KindOf {
        label: "Double",
        opo_type: "door-double-swing",
    },
    KindOf {
        label: "Sliding",
        opo_type: "door-sliding",
    },
    KindOf {
        label: "Folding",
        opo_type: "door-folding",
    },
    KindOf {
        label: "Pocket",
        opo_type: "door-pocket",
    },
    KindOf {
        label: "Garage",
        opo_type: "door-garage",
    },
];

/// The window kinds, in the order the library lists them.
const WINDOWS: &[KindOf] = &[
    KindOf {
        label: "Casement",
        opo_type: WINDOW_TYPE,
    },
    KindOf {
        label: "Fixed",
        opo_type: "window-fixed",
    },
    KindOf {
        label: "Sliding",
        opo_type: "window-sliding",
    },
    KindOf {
        label: "Hung",
        opo_type: "window-hung",
    },
    KindOf {
        label: "Top and bottom hung",
        opo_type: "window-top-bottom-hung",
    },
    KindOf {
        label: "Roof",
        opo_type: "window-roof",
    },
];

/// The built files of the kinds beyond the single swing door and the casement window, which are
/// bundled in `doors` and `windows`: the object type, the name it is built under, and its file.
/// A kind with no entry here is not offered.
const BUNDLED: &[(&str, &str, &[u8])] = &[
    (
        "door-double-swing",
        "door-double-swing-0.5.1",
        include_bytes!("../assets/door-double-swing-0.5.1/object.ifcx"),
    ),
    (
        "door-sliding",
        "door-sliding-0.3.0",
        include_bytes!("../assets/door-sliding-0.3.0/object.ifcx"),
    ),
    (
        "door-folding",
        "door-folding-0.2.1",
        include_bytes!("../assets/door-folding-0.2.1/object.ifcx"),
    ),
    (
        "door-pocket",
        "door-pocket-0.1.0",
        include_bytes!("../assets/door-pocket-0.1.0/object.ifcx"),
    ),
    (
        "door-garage",
        "door-garage-0.1.0",
        include_bytes!("../assets/door-garage-0.1.0/object.ifcx"),
    ),
    (
        "window-fixed",
        "window-fixed-0.3.1",
        include_bytes!("../assets/window-fixed-0.3.1/object.ifcx"),
    ),
    (
        "window-sliding",
        "window-sliding-0.2.1",
        include_bytes!("../assets/window-sliding-0.2.1/object.ifcx"),
    ),
    (
        "window-hung",
        "window-hung-0.2.1",
        include_bytes!("../assets/window-hung-0.2.1/object.ifcx"),
    ),
    (
        "window-top-bottom-hung",
        "window-top-bottom-hung-0.2.1",
        include_bytes!("../assets/window-top-bottom-hung-0.2.1/object.ifcx"),
    ),
    (
        "opening-niche",
        "opening-niche-0.1.0",
        include_bytes!("../assets/opening-niche-0.1.0/object.ifcx"),
    ),
];

/// Every door kind, offered or not.
#[must_use]
pub fn door_kinds() -> &'static [KindOf] {
    DOORS
}

/// Every window kind, offered or not.
#[must_use]
pub fn window_kinds() -> &'static [KindOf] {
    WINDOWS
}

/// Whether a kind's object is offered: the single swing door and the casement window always are,
/// the others once their built file is bundled.
#[must_use]
pub fn is_offered(opo_type: &str) -> bool {
    opo_type == DOOR_TYPE
        || opo_type == WINDOW_TYPE
        || BUNDLED.iter().any(|(kind, _, _)| *kind == opo_type)
}

/// The labels of the offered kinds of a family, in order.
#[must_use]
pub fn offered_labels(family: &[KindOf]) -> Vec<String> {
    family
        .iter()
        .filter(|kind| is_offered(kind.opo_type))
        .map(|kind| kind.label.to_owned())
        .collect()
}

/// The object type of the offered kind of a family with this label; `None` for a kind not offered
/// or no label of the family.
#[must_use]
pub fn type_of_label(family: &[KindOf], label: &str) -> Option<&'static str> {
    family
        .iter()
        .find(|kind| is_offered(kind.opo_type) && kind.label == label)
        .map(|kind| kind.opo_type)
}

/// The label of a kind of this family; `None` for a type the family does not list.
#[must_use]
pub fn label_of(family: &[KindOf], opo_type: &str) -> Option<&'static str> {
    family
        .iter()
        .find(|kind| kind.opo_type == opo_type)
        .map(|kind| kind.label)
}

/// Whether `opo_type` is a door kind.
#[must_use]
pub fn is_door_type(opo_type: &str) -> bool {
    DOORS.iter().any(|kind| kind.opo_type == opo_type)
}

/// Whether `opo_type` is a window kind.
#[must_use]
pub fn is_window_type(opo_type: &str) -> bool {
    WINDOWS.iter().any(|kind| kind.opo_type == opo_type)
}

/// Whether `opo_type` is an opening's type: a door or a window kind, wherever it is in a wall.
#[must_use]
pub fn is_opening_type(opo_type: &str) -> bool {
    is_door_type(opo_type) || is_window_type(opo_type) || opo_type == OPENING_NICHE
}

/// The built library object of a bundled kind, loaded once: its library and its object.
pub(crate) fn kind_object(opo_type: &str) -> Result<&'static (Library, Object), WallError> {
    static LOADED: Mutex<Vec<(&'static str, &'static (Library, Object))>> = Mutex::new(Vec::new());
    let Some(&(kind, name, bytes)) = BUNDLED.iter().find(|(known, _, _)| *known == opo_type) else {
        return Err(WallError(format!("no built file for {opo_type}")));
    };
    let mut loaded = LOADED
        .lock()
        .map_err(|_| WallError("the library lock is poisoned".to_owned()))?;
    if let Some(&(_, object)) = loaded.iter().find(|(known, _)| *known == kind) {
        return Ok(object);
    }
    let object: &'static (Library, Object) = Box::leak(Box::new(built_in(name, bytes)?));
    loaded.push((kind, object));
    Ok(object)
}

/// The parameters of a bundled kind, in the library's order; empty for any other type.
#[must_use]
pub fn kind_parameters(opo_type: &str) -> Vec<Parameter> {
    kind_object(opo_type).map_or_else(|_| Vec::new(), |(_, object)| object.parameters())
}

/// The values every object keeps when its kind changes: its size, its sill and its style.
const KEPT: &[&str] = &["width", "height", "sill", "style"];

/// `object` changed to be of `to_type`: the same object, of another kind. The values and inputs
/// it shares with the new kind stay: its size, sill and style, and every input whose name the new
/// kind declares. The rest are dropped. Its built copy is made again.
#[must_use]
pub fn switched(object: &OpoObject, to_type: &str) -> OpoObject {
    let declared: Vec<String> = library_inputs::of(to_type)
        .iter()
        .map(|input| input.name.to_owned())
        .chain(kind_parameters(to_type).into_iter().map(|p| p.name))
        .collect();
    let keep = |name: &str| KEPT.contains(&name) || declared.iter().any(|d| d == name);
    let mut next = object.clone();
    next.opo_type = to_type.to_owned();
    next.values.retain(|name, _| keep(name));
    next.inputs.retain(|name, _| keep(name));
    next.built = None;
    next
}

/// The values of an opening niche of these sizes, in millimetres, as the library's object takes
/// them: its width, height and sill height in metres.
#[must_use]
pub fn niche_values(
    width_mm: f64,
    height_mm: f64,
    sill_mm: f64,
) -> serde_json::Map<String, serde_json::Value> {
    let mut values = serde_json::Map::new();
    values.insert("width".to_owned(), serde_json::json!(width_mm / 1000.0));
    values.insert("height".to_owned(), serde_json::json!(height_mm / 1000.0));
    values.insert(
        "sill_height".to_owned(),
        serde_json::json!(sill_mm / 1000.0),
    );
    values
}

/// The sill an object stores for a typed sill above its level's floor, when its wall starts
/// `base_offset_mm` above that floor: the typed sill less the offset. A sill below the wall's base
/// is refused.
///
/// # Errors
///
/// When the sill is below the wall's base, with the reason in plain words.
pub fn stored_sill(typed_mm: f64, base_offset_mm: f64) -> Result<f64, &'static str> {
    let stored = typed_mm - base_offset_mm;
    if stored < 0.0 {
        Err("the sill is below the wall's base, so it cannot sit in the wall")
    } else {
        Ok(stored)
    }
}

/// The sill shown for a stored sill: the reverse of [`stored_sill`].
#[must_use]
pub fn shown_sill(stored_mm: f64, base_offset_mm: f64) -> f64 {
    stored_mm + base_offset_mm
}

#[cfg(test)]
mod sill_rule_tests {
    use super::{shown_sill, stored_sill};

    #[test]
    fn a_sill_on_a_level_with_no_offset_is_stored_as_typed() {
        assert_eq!(stored_sill(900.0, 0.0), Ok(900.0));
    }

    #[test]
    fn a_wall_200_mm_above_its_level_stores_700_for_a_typed_900() {
        assert_eq!(stored_sill(900.0, 200.0), Ok(700.0));
        assert_eq!(shown_sill(700.0, 200.0), 900.0);
    }

    #[test]
    fn a_sill_below_the_wall_base_is_refused() {
        assert!(stored_sill(100.0, 200.0).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_single_door_and_casement_are_offered_and_bundled_kinds_too() {
        assert_eq!(offered_labels(door_kinds()).len(), 6);
        assert_eq!(
            offered_labels(window_kinds()).len(),
            5,
            "roof is not bundled"
        );
        assert!(!is_offered("window-roof"));
        assert!(is_offered("door-double-swing"));
    }

    #[test]
    fn a_label_names_its_type_only_when_offered() {
        assert_eq!(type_of_label(door_kinds(), "Single"), Some(DOOR_TYPE));
        assert_eq!(
            type_of_label(door_kinds(), "Double"),
            Some("door-double-swing")
        );
        assert_eq!(type_of_label(window_kinds(), "Roof"), None);
    }

    #[test]
    fn each_bundled_kind_loads_with_its_parameters() {
        for (opo_type, _, _) in BUNDLED {
            assert!(
                !kind_parameters(opo_type).is_empty(),
                "{opo_type} has its parameters"
            );
        }
    }

    #[test]
    fn every_kind_is_an_opening() {
        for kind in door_kinds().iter().chain(window_kinds()) {
            assert!(is_opening_type(kind.opo_type), "{}", kind.label);
        }
        assert!(!is_opening_type("wall"));
    }

    #[test]
    fn a_change_of_kind_keeps_the_shared_inputs_and_the_size() {
        let shared = library_inputs::of(DOOR_TYPE)[0].name;
        let mut door = OpoObject::new(DOOR_TYPE);
        door.values.insert("width".into(), json!(900.0));
        door.values.insert(shared.into(), json!("kept"));
        door.values.insert("made_up_input".into(), json!("dropped"));
        let double = switched(&door, "door-double-swing");
        assert_eq!(double.opo_type, "door-double-swing");
        assert_eq!(double.values.get("width"), Some(&json!(900.0)));
        assert_eq!(double.values.get(shared), Some(&json!("kept")));
        assert!(!double.values.contains_key("made_up_input"));
        assert!(double.built.is_none(), "its built copy is made again");
    }

    #[test]
    fn a_door_input_the_window_does_not_declare_is_dropped_on_a_change_to_a_window() {
        let window_names: Vec<&str> = library_inputs::of(WINDOW_TYPE)
            .iter()
            .map(|i| i.name)
            .collect();
        let door_only = library_inputs::of(DOOR_TYPE)
            .iter()
            .find(|input| !window_names.contains(&input.name))
            .expect("a door input a window lacks")
            .name;
        let mut door = OpoObject::new(DOOR_TYPE);
        door.values.insert(door_only.into(), json!(1));
        door.values.insert("sill".into(), json!(900.0));
        let window = switched(&door, WINDOW_TYPE);
        assert!(!window.values.contains_key(door_only));
        assert_eq!(window.values.get("sill"), Some(&json!(900.0)));
    }
}

#[cfg(test)]
mod niche_tests {
    use super::niche_values;

    #[test]
    fn the_niche_takes_its_sill_in_metres() {
        let values = niche_values(900.0, 2100.0, 1000.0);
        assert_eq!(values["sill_height"], 1.0);
        assert_eq!(values["width"], 0.9);
        assert_eq!(values["height"], 2.1);
    }
}
