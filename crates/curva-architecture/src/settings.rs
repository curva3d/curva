//! The settings of the built-in wall and door types, for the Properties panel (spec
//! `docs/specs/opo-walls-and-doors.md` §4): OPO's own parameters, in its order and grouped as OPO
//! groups them (Construction, Height, Data for a wall; Size, Frame, Leaf and so on for a door).

use crate::doors::{DOOR_TYPE, door_type, door_type_current};
use crate::library_versions::{CURRENT, VERSION_KEY};
use crate::ramp_object::RAMP_TYPE;
use crate::slabs::{SLAB_TYPE, slab_type};
use crate::walls::{WALL_TYPE, wall_type};
use crate::windows::{WINDOW_TYPE, window_type, window_type_current};
use curva_document::opo::OpoObject;
use serde_json::Value;

/// One setting of an object, for the settings panel: what OPO's engine says of its own objects'
/// settings, and what Curva says of the objects that are its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    /// The name used in values.
    pub name: String,
    /// The label for the user.
    pub label: String,
    /// The group in the panel.
    pub group: String,
    /// The kind: `length`, `angle`, `number`, `integer`, `boolean`, `choice`, `text`, `material`,
    /// `colour`, `layers`, `property_set` or `component`.
    pub kind: String,
    /// The default value.
    pub default: serde_json::Value,
    /// The choices of a `choice` setting.
    pub options: Vec<String>,
}

/// The settings of an OPO object, in its order.
pub(crate) fn engine_settings(object: &opo_engine::Object) -> Vec<Parameter> {
    let of = |p: opo_engine::Parameter| Parameter {
        name: p.name,
        label: p.label,
        group: p.group,
        kind: p.kind,
        default: p.default,
        options: p.options,
    };
    object.parameters().into_iter().map(of).collect()
}

/// The settings an object declares: the newest version's for an object built with it, the bundled
/// (older) version's for any other. The Properties panel and SetValue both read them from here.
#[must_use]
pub fn declared(opo: &OpoObject) -> Vec<Parameter> {
    let current = opo.values.get(VERSION_KEY).and_then(Value::as_str) == Some(CURRENT);
    if current {
        current_parameters(&opo.opo_type)
    } else {
        parameters(&opo.opo_type)
    }
}

/// The default of a setting for an object, or `None` when the object's type does not declare it.
#[must_use]
pub fn default_of(opo: &OpoObject, key: &str) -> Option<Value> {
    declared(opo)
        .into_iter()
        .find(|p| p.name == key)
        .map(|p| p.default)
}

/// The parameters of a built-in type's newest version, in OPO's order: what a new object is given.
/// Any other type has the same parameters as [`parameters`].
#[must_use]
pub fn current_parameters(opo_type: &str) -> Vec<Parameter> {
    let loaded = match opo_type {
        DOOR_TYPE => door_type_current(),
        WINDOW_TYPE => window_type_current(),
        _ => return parameters(opo_type),
    };
    loaded.map_or_else(|_| Vec::new(), |(_, object)| engine_settings(object))
}

/// The parameters of the newer slab object, which a new slab is made with: the edge cut among them.
#[must_use]
pub fn newer_slab_parameters() -> Vec<Parameter> {
    crate::slabs::slab_type_newer()
        .map_or_else(|_| Vec::new(), |(_, object)| engine_settings(object))
}

/// The parameters of a built-in type, in OPO's order. Empty for any other type.
#[must_use]
pub fn parameters(opo_type: &str) -> Vec<Parameter> {
    if crate::furniture::is_furniture(opo_type) {
        return crate::furniture::parameters_of(opo_type);
    }
    let loaded = match opo_type {
        WALL_TYPE => wall_type(),
        SLAB_TYPE => slab_type(),
        DOOR_TYPE => door_type(),
        WINDOW_TYPE => window_type(),
        RAMP_TYPE => return crate::ramp_object::parameters(),
        _ => return Vec::new(),
    };
    loaded.map_or_else(|_| Vec::new(), |(_, object)| engine_settings(object))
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
    fn another_type_has_no_settings() {
        assert!(parameters("SomeOtherType").is_empty());
    }
}
