//! The inputs of a bundled door or window that Curva offers as choices, with the group each sits
//! in, its label and its range (`docs/library/object-migration.md` has the old-name mapping). The
//! command and the Properties panel both read this table, so an input that differs in a newer
//! object is a one-line change here.
//!
//! Labels and ranges are the library's own (`object.yaml` at library `main`). Groups are Curva's:
//! Shape, Frame, Glass, Drawing, and More for every other input the object has. Only Shape is
//! open in Properties; the rest are folded.

use serde_json::{Map, Value, json};

/// The group an input sits in, in the order Properties shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// The shape of the opening.
    Shape,
    /// The frame and its profile.
    Frame,
    /// The glazing and its muntins.
    Glass,
    /// How it is drawn in plan.
    Drawing,
    /// Every other input.
    More,
}

impl Group {
    /// Whether Properties shows this group folded. Only the shape is open.
    #[must_use]
    pub fn folded(self) -> bool {
        self != Group::Shape
    }
}

/// What kind of value an input takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// A length, in metres, between `min` and `max`.
    Length {
        /// The least it can be.
        min: f64,
        /// The most it can be.
        max: f64,
    },
    /// An angle, in degrees, between `min` and `max`.
    Angle {
        /// The least it can be.
        min: f64,
        /// The most it can be.
        max: f64,
    },
    /// A whole number between `min` and `max`.
    Count {
        /// The least it can be.
        min: u32,
        /// The most it can be.
        max: u32,
    },
    /// One of these option values.
    Choice(&'static [&'static str]),
    /// On or off.
    Flag,
}

/// One input offered as a choice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input {
    /// The input's name in the object.
    pub name: &'static str,
    /// The group it sits in.
    pub group: Group,
    /// The label the user sees, as the library words it.
    pub label: &'static str,
    /// What kind of value it takes, and its range or options.
    pub kind: Kind,
}

/// The door's inputs offered as choices.
pub const DOOR: &[Input] = &[
    Input {
        name: "top_shape",
        group: Group::Shape,
        label: "Top of the opening",
        kind: Kind::Choice(&["flat", "arch", "pointed", "slanted"]),
    },
    Input {
        name: "frame_type",
        group: Group::Frame,
        label: "Frame type",
        kind: Kind::Choice(&["wrap_around", "block", "lining", "hollow_metal"]),
    },
    Input {
        name: "lining_profile_kind",
        group: Group::Frame,
        label: "Profile of the lining",
        kind: Kind::Choice(&["box", "drawn"]),
    },
    Input {
        name: "casing_profile_kind",
        group: Group::Frame,
        label: "Profile of the casing",
        kind: Kind::Choice(&["box", "drawn"]),
    },
    Input {
        name: "leaf_glazing",
        group: Group::Glass,
        label: "Glazing",
        kind: Kind::Choice(&["none", "full", "vision"]),
    },
    Input {
        name: "vision_width",
        group: Group::Glass,
        label: "Vision panel width",
        kind: Kind::Length {
            min: 0.05,
            max: 1.0,
        },
    },
    Input {
        name: "vision_height",
        group: Group::Glass,
        label: "Vision panel height",
        kind: Kind::Length {
            min: 0.05,
            max: 2.0,
        },
    },
    Input {
        name: "vision_x",
        group: Group::Glass,
        label: "Vision panel, across",
        kind: Kind::Length {
            min: -0.5,
            max: 0.5,
        },
    },
    Input {
        name: "vision_z",
        group: Group::Glass,
        label: "Vision panel, height",
        kind: Kind::Length { min: 0.0, max: 2.0 },
    },
    Input {
        name: "muntin_rows",
        group: Group::Glass,
        label: "Muntin rows",
        kind: Kind::Count { min: 0, max: 8 },
    },
    Input {
        name: "muntin_columns",
        group: Group::Glass,
        label: "Muntin columns",
        kind: Kind::Count { min: 0, max: 8 },
    },
    Input {
        name: "muntin_width",
        group: Group::Glass,
        label: "Muntin width",
        kind: Kind::Length {
            min: 0.01,
            max: 0.06,
        },
    },
    Input {
        name: "opening_angle",
        group: Group::Drawing,
        label: "Plan opening angle",
        kind: Kind::Angle {
            min: 0.0,
            max: 180.0,
        },
    },
    Input {
        name: "leaf_type",
        group: Group::More,
        label: "Leaf edge",
        kind: Kind::Choice(&["rebated", "flush"]),
    },
    Input {
        name: "handle_height",
        group: Group::More,
        label: "Handle height",
        kind: Kind::Length {
            min: 0.8,
            max: 1.25,
        },
    },
    Input {
        name: "backset",
        group: Group::More,
        label: "Backset",
        kind: Kind::Length {
            min: 0.04,
            max: 0.1,
        },
    },
];

/// The window's inputs offered as choices.
pub const WINDOW: &[Input] = &[
    Input {
        name: "outline_mode",
        group: Group::Shape,
        label: "Shape",
        kind: Kind::Choice(&["rectangle", "round", "arch", "custom"]),
    },
    Input {
        name: "panels",
        group: Group::Shape,
        label: "Panels",
        kind: Kind::Count { min: 1, max: 8 },
    },
    Input {
        name: "interior_sill",
        group: Group::Frame,
        label: "Interior sill board",
        kind: Kind::Flag,
    },
    Input {
        name: "exterior_sill",
        group: Group::Frame,
        label: "Exterior sill",
        kind: Kind::Flag,
    },
    Input {
        name: "inner_sill_projection",
        group: Group::Frame,
        label: "Inner sill: projection beyond the wall face",
        kind: Kind::Length {
            min: 0.0,
            max: 0.15,
        },
    },
    Input {
        name: "outer_sill_projection",
        group: Group::Frame,
        label: "Outer sill: projection beyond the wall face",
        kind: Kind::Length {
            min: 0.0,
            max: 0.15,
        },
    },
    Input {
        name: "bar_rows",
        group: Group::Glass,
        label: "Glazing bar rows",
        kind: Kind::Count { min: 0, max: 8 },
    },
    Input {
        name: "bar_columns",
        group: Group::Glass,
        label: "Glazing bar columns (per panel)",
        kind: Kind::Count { min: 0, max: 8 },
    },
    Input {
        name: "bar_width",
        group: Group::Glass,
        label: "Glazing bar width",
        kind: Kind::Length {
            min: 0.01,
            max: 0.06,
        },
    },
    Input {
        name: "opening_angle",
        group: Group::Drawing,
        label: "Plan opening angle",
        kind: Kind::Angle {
            min: 0.0,
            max: 120.0,
        },
    },
];

/// The input of this name, in the door or the window table.
fn find(name: &str) -> Option<&'static Input> {
    DOOR.iter().chain(WINDOW).find(|input| input.name == name)
}

/// The labels a choice input offers, in the library's order: "wrap_around" is "Wrap around". None
/// for an input that is not a choice.
#[must_use]
pub fn choice_labels(name: &str) -> Option<Vec<String>> {
    match find(name)?.kind {
        Kind::Choice(values) => Some(values.iter().map(|value| label_of(value)).collect()),
        _ => None,
    }
}

fn label_of(value: &str) -> String {
    let spaced = value.replace('_', " ");
    let mut chars = spaced.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The value a label stands for: "Wrap around" is "wrap_around".
#[must_use]
pub fn value_of_label(label: &str) -> String {
    label.trim().to_lowercase().replace(' ', "_")
}

/// The values the picks give an object of this type: each pick the bundled object declares and the
/// table offers as a choice. An input the bundled object does not declare is not set, so a pick
/// has no effect until an object that has that input is bundled.
#[must_use]
pub fn picked_values(opo_type: &str, picks: &[(&str, String)]) -> Map<String, Value> {
    let declared = crate::settings::current_parameters(opo_type);
    let offered = of(opo_type);
    let mut values = Map::new();
    for (name, value) in picks {
        let Some(parameter) = declared.iter().find(|p| p.name == *name) else {
            continue;
        };
        let is_offered = offered.iter().any(|input| input.name == *name);
        // A choice that is the object's own default is not stored: the object keeps only what
        // differs from its type.
        let differs = json!(value) != parameter.default;
        if is_offered && differs {
            values.insert((*name).to_owned(), json!(value));
        }
    }
    values
}

/// The values the options make besides the choices, each named input with its value in the
/// library's own units (metres, degrees, a count or a flag). A value is kept only when the object
/// declares the input, the table offers it, and it differs from the object's own default, so an
/// object keeps only what differs from its type, as [`picked_values`] does for choices.
#[must_use]
pub fn set_values(opo_type: &str, values: &[(&str, Value)]) -> Map<String, Value> {
    let declared = crate::settings::current_parameters(opo_type);
    let offered = of(opo_type);
    let mut stored = Map::new();
    for (name, value) in values {
        let Some(parameter) = declared.iter().find(|p| p.name == *name) else {
            continue;
        };
        let is_offered = offered.iter().any(|input| input.name == *name);
        if is_offered && !same_value(value, &parameter.default) {
            stored.insert((*name).to_owned(), value.clone());
        }
    }
    stored
}

/// Whether two values are the same: numbers by their value, so that `0` and `0.0` are alike.
fn same_value(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

/// The rows an object shows: the table's inputs for its type that the object declares, in table
/// order. An input the object does not declare (an older version's) is not shown, so an old door
/// keeps the rows it had.
#[must_use]
pub fn shown(opo_type: &str, declared: &[&str]) -> Vec<Input> {
    of(opo_type)
        .iter()
        .copied()
        .filter(|input| declared.contains(&input.name))
        .collect()
}

/// The inputs offered as choices for an object of this type; none for a type not listed.
#[must_use]
pub fn of(opo_type: &str) -> &'static [Input] {
    if opo_type == crate::doors::DOOR_TYPE {
        DOOR
    } else if opo_type == crate::windows::WINDOW_TYPE {
        WINDOW
    } else if opo_type == crate::slabs::SLAB_TYPE {
        SLAB
    } else {
        &[]
    }
}

/// The inputs of a slab: its edge cut, which shows only on a sloped slab. The newer slab object
/// declares it; until that object is the bundled one, a pick has no effect, as for any input the
/// bundled object does not declare.
pub const SLAB: &[Input] = &[Input {
    name: "edge",
    group: Group::Shape,
    label: "Edge cut",
    kind: Kind::Choice(&["plumb", "square", "level"]),
}];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slab_has_its_edge_cut_as_a_choice() {
        let edge = of(crate::slabs::SLAB_TYPE)
            .iter()
            .find(|input| input.name == "edge")
            .expect("an edge cut");
        assert_eq!(edge.kind, Kind::Choice(&["plumb", "square", "level"]));
    }

    #[test]
    fn every_door_input_is_named_once() {
        let mut names: Vec<&str> = DOOR.iter().map(|i| i.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
    }

    #[test]
    fn only_the_shape_group_is_open() {
        assert!(!Group::Shape.folded());
        assert!(Group::Frame.folded());
        assert!(Group::Glass.folded());
        assert!(Group::Drawing.folded());
        assert!(Group::More.folded());
    }

    #[test]
    fn a_door_and_a_window_list_their_inputs_and_no_other_type_does() {
        assert_eq!(of(crate::doors::DOOR_TYPE).len(), DOOR.len());
        assert_eq!(of(crate::windows::WINDOW_TYPE).len(), WINDOW.len());
        assert!(of("IfcWall").is_empty());
    }

    #[test]
    fn a_choice_has_options_and_a_range_is_ordered() {
        for input in DOOR.iter().chain(WINDOW) {
            match input.kind {
                Kind::Choice(options) => assert!(!options.is_empty(), "{}", input.name),
                Kind::Length { min, max } | Kind::Angle { min, max } => {
                    assert!(min < max, "{}", input.name);
                }
                Kind::Count { min, max } => assert!(min < max, "{}", input.name),
                Kind::Flag => {}
            }
        }
    }

    #[test]
    fn an_old_door_shows_only_the_rows_it_declares() {
        // The names the bundled 0.2.0 door declares that are in the table (from its file).
        let declared = [
            "nominal_width",
            "nominal_height",
            "frame_type",
            "opening_angle",
        ];
        let names: Vec<&str> = shown(crate::doors::DOOR_TYPE, &declared)
            .iter()
            .map(|i| i.name)
            .collect();
        assert_eq!(names, ["frame_type", "opening_angle"]);
    }

    #[test]
    fn an_old_window_shows_only_the_rows_it_declares() {
        // The names the bundled 0.1.0 window declares that are in the table (from its file).
        let declared = [
            "outline_mode",
            "panels",
            "interior_sill",
            "exterior_sill",
            "bar_rows",
            "bar_columns",
            "bar_width",
            "sill_projection",
        ];
        let names: Vec<&str> = shown(crate::windows::WINDOW_TYPE, &declared)
            .iter()
            .map(|i| i.name)
            .collect();
        assert_eq!(
            names,
            [
                "outline_mode",
                "panels",
                "interior_sill",
                "exterior_sill",
                "bar_rows",
                "bar_columns",
                "bar_width",
            ]
        );
    }

    #[test]
    fn a_new_object_shows_its_rows_in_table_order() {
        let every: Vec<&str> = DOOR.iter().map(|i| i.name).collect();
        assert_eq!(shown(crate::doors::DOOR_TYPE, &every), DOOR.to_vec());
    }

    #[test]
    fn a_choice_reads_as_its_labels_and_back() {
        assert_eq!(
            choice_labels("frame_type"),
            Some(vec![
                "Wrap around".to_owned(),
                "Block".to_owned(),
                "Lining".to_owned(),
                "Hollow metal".to_owned(),
            ])
        );
        assert_eq!(value_of_label("Hollow metal"), "hollow_metal");
        assert_eq!(choice_labels("opening_angle"), None);
    }

    #[test]
    fn a_pick_is_set_only_when_the_newest_object_declares_it() {
        // The newest door declares its table inputs; a name it does not declare, or the table does
        // not offer, is left out.
        let picks = [
            ("frame_type", "block".to_owned()),
            ("top_shape", "arch".to_owned()),
            ("nominal_width", "1".to_owned()),
        ];
        let values = picked_values(crate::doors::DOOR_TYPE, &picks);
        assert_eq!(values.get("frame_type"), Some(&json!("block")));
        assert_eq!(values.get("top_shape"), Some(&json!("arch")));
        assert!(!values.contains_key("nominal_width"));
    }

    #[test]
    fn a_window_input_name_is_not_repeated() {
        let mut names: Vec<&str> = WINDOW.iter().map(|i| i.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
    }

    #[test]
    fn set_values_keeps_only_what_differs_from_the_type() {
        let kept = set_values(
            crate::doors::DOOR_TYPE,
            &[("handle_height", json!(1.1)), ("backset", json!(0.055))],
        );
        assert_eq!(kept.get("handle_height"), Some(&json!(1.1)));
        assert!(!kept.contains_key("backset"));
    }

    #[test]
    fn set_values_takes_zero_and_zero_point_zero_as_the_same() {
        assert!(same_value(&json!(0), &json!(0.0)));
        assert!(!same_value(&json!(1), &json!(2.0)));
    }
}
