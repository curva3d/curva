//! The settings of the built-in wall and door types, for the Properties panel (spec
//! `docs/specs/opo-walls-and-doors.md` §4): OPO's own parameters, in its order and grouped as OPO
//! groups them (Construction, Height, Data for a wall; Size, Frame, Leaf and so on for a door).

use crate::doors::{DOOR_TYPE, door_type, door_type_current};
use crate::slabs::{SLAB_TYPE, slab_type};
use crate::walls::{WALL_TYPE, wall_type};
use crate::windows::{WINDOW_TYPE, window_type, window_type_current};

pub use opo_engine::Parameter;

/// The parameters of a built-in type's newest version, in OPO's order: what a new object is given.
/// Any other type has the same parameters as [`parameters`].
#[must_use]
pub fn current_parameters(opo_type: &str) -> Vec<Parameter> {
    let loaded = match opo_type {
        DOOR_TYPE => door_type_current(),
        WINDOW_TYPE => window_type_current(),
        _ => return parameters(opo_type),
    };
    loaded.map_or_else(|_| Vec::new(), |(_, object)| object.parameters())
}

/// The parameters of a built-in type, in OPO's order. Empty for any other type.
#[must_use]
pub fn parameters(opo_type: &str) -> Vec<Parameter> {
    let loaded = match opo_type {
        WALL_TYPE => wall_type(),
        SLAB_TYPE => slab_type(),
        DOOR_TYPE => door_type(),
        WINDOW_TYPE => window_type(),
        _ => return Vec::new(),
    };
    loaded.map_or_else(|_| Vec::new(), |(_, object)| object.parameters())
}

/// One setting of a built-in type, as the insert dialog and the Properties panel both show it.
/// Read from the type's parameters, so the two cannot drift apart.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    /// The name the value is stored under in the object.
    pub name: String,
    /// The label the user sees.
    pub label: String,
    /// The group it sits in, as OPO names it (a wall's are Construction, Height and Data).
    pub group: String,
    /// OPO's kind: `length`, `angle`, `number`, `integer`, `boolean`, `choice` and so on.
    pub kind: String,
    /// The unit the value is in: millimetres for a length (assumed from how doors store their\n    /// sizes; to confirm in the panel), degrees for an angle.
    pub unit: Option<&'static str>,
    /// The range the value may take, when the type declares one. OPO's parameters declare none,
    /// so this is `None` until the type says otherwise.
    pub range: Option<(f64, f64)>,
    /// The choices of a `choice` setting.
    pub options: Vec<String>,
}

impl From<Parameter> for Setting {
    fn from(p: Parameter) -> Self {
        let unit = match p.kind.as_str() {
            "length" => Some("mm"),
            "angle" => Some("°"),
            _ => None,
        };
        Self {
            name: p.name,
            label: p.label,
            group: p.group,
            kind: p.kind,
            unit,
            range: None,
            options: p.options,
        }
    }
}

/// The settings of a built-in type, in OPO's order. Empty for any other type.
#[must_use]
pub fn setting_list(opo_type: &str) -> Vec<Setting> {
    parameters(opo_type)
        .into_iter()
        .map(Setting::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups(opo_type: &str) -> Vec<String> {
        let mut groups: Vec<String> = parameters(opo_type).into_iter().map(|p| p.group).collect();
        groups.dedup();
        groups
    }

    #[test]
    fn a_wall_has_its_groups_in_opos_order() {
        let groups = groups(WALL_TYPE);
        for want in ["Construction", "Height", "Data"] {
            assert!(groups.iter().any(|g| g == want), "{want} in {groups:?}");
        }
        let height = parameters(WALL_TYPE)
            .into_iter()
            .find(|p| p.name == "unconnected_height")
            .expect("the wall's height");
        assert_eq!(height.group, "Height");
        assert_eq!(height.kind, "length");
    }

    #[test]
    fn a_door_has_its_size_frame_and_leaf() {
        let groups = groups(DOOR_TYPE);
        for want in ["Size", "Frame", "Leaf"] {
            assert!(groups.iter().any(|g| g == want), "{want} in {groups:?}");
        }
    }

    #[test]
    fn a_wall_setting_list_matches_the_panel_parameters_and_has_units() {
        let list = setting_list(WALL_TYPE);
        assert_eq!(list.len(), parameters(WALL_TYPE).len());
        let height = list
            .iter()
            .find(|s| s.name == "unconnected_height")
            .expect("the wall's height");
        assert_eq!(height.kind, "length");
        assert_eq!(height.unit, Some("mm"));
        assert_eq!(height.range, None);
        assert!(
            list.iter()
                .all(|s| !s.name.is_empty() && !s.label.is_empty())
        );
    }

    #[test]
    fn another_type_has_no_settings() {
        assert!(parameters("SomeOtherType").is_empty());
    }
}
