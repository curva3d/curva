//! The settings of the built-in wall and door types, for the Properties panel (spec
//! `docs/specs/opo-walls-and-doors.md` §4): OPO's own parameters, in its order and grouped as OPO
//! groups them (Construction, Height, Data for a wall; Size, Frame, Leaf and so on for a door).

use crate::doors::{DOOR_TYPE, door_type, door_type_current};
use crate::library_versions::{CURRENT, VERSION_KEY};
use crate::slabs::{SLAB_TYPE, slab_type};
use crate::walls::{WALL_TYPE, wall_type};
use crate::windows::{WINDOW_TYPE, window_type, window_type_current};
use curva_document::opo::OpoObject;
use serde_json::Value;

pub use opo_engine::Parameter;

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
    loaded.map_or_else(|_| Vec::new(), |(_, object)| object.parameters())
}

/// The parameters of the newer slab object, which a new slab is made with: the edge cut among them.
#[must_use]
pub fn newer_slab_parameters() -> Vec<Parameter> {
    crate::slabs::slab_type_newer().map_or_else(|_| Vec::new(), |(_, object)| object.parameters())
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
        // A roof's settings are the built-in pitched roof's parameters (slope, overhang and so on).
        crate::roofs::ROOF_TYPE => crate::roofs::roof_type(&Default::default()),
        _ => return Vec::new(),
    };
    loaded.map_or_else(|_| Vec::new(), |(_, object)| object.parameters())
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

/// The parameters of the built-in flat roof, which a flat roof is built with: its fall, its
/// parapet and their sizes, not the pitched roof's slope and overhang.
#[must_use]
pub fn flat_roof_parameters() -> Vec<Parameter> {
    crate::flat_roofs::flat_type().map_or_else(|_| Vec::new(), |(_, object)| object.parameters())
}
