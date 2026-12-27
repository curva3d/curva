//! The IFC4X3 entity each kind of object is written as, by the class its object carries (its object
//! type, such as `IfcRoof`). These entities have the same nine attributes as a proxy, so a body can
//! be written as one of them by changing only its entity. `IfcSpace` has attributes of its own and
//! waits for its writer; a kind with no body yet is left out with a line saying so.

/// Each kind's object type, with the entity it is written as.
pub const KINDS: [(&str, &str); 5] = [
    ("IfcRoof", "IFCROOF"),
    ("IfcStair", "IFCSTAIR"),
    ("IfcRailing", "IFCRAILING"),
    ("IfcCurtainWall", "IFCCURTAINWALL"),
    ("IfcFurniture", "IFCFURNITURE"),
];

/// The IFC4X3 entity for an object type, if it is one of these kinds.
#[must_use]
pub fn entity_of(opo_type: &str) -> Option<&'static str> {
    KINDS
        .iter()
        .find(|(kind, _)| *kind == opo_type)
        .map(|(_, entity)| *entity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_written_as_its_own_ifc_entity() {
        assert_eq!(entity_of("IfcRoof"), Some("IFCROOF"));
        assert_eq!(entity_of("IfcCurtainWall"), Some("IFCCURTAINWALL"));
        assert_eq!(entity_of("IfcFurniture"), Some("IFCFURNITURE"));
    }

    #[test]
    fn walls_slabs_openings_and_spaces_are_not_in_the_table() {
        // Walls, slabs, doors and windows have writers of their own; a space has attributes of its own.
        for other in [
            "IfcWall",
            "IfcSlab",
            "door-single-swing",
            "window-casement",
            "IfcSpace",
        ] {
            assert_eq!(entity_of(other), None, "{other}");
        }
    }

    #[test]
    fn every_entity_is_an_upper_case_ifc_name() {
        for (kind, entity) in KINDS {
            assert!(kind.starts_with("Ifc"), "{kind}");
            assert!(
                entity.starts_with("IFC") && entity == entity.to_uppercase(),
                "{entity}"
            );
        }
    }
}
