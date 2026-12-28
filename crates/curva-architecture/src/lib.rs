//! Curva's building model (milestone M4, decision 0042): walls, doors and other smart objects
//! made with OPO, Curva's object format (decision 0043). This is the only crate that calls the
//! OPO crates.
//!
//! Spec: `docs/specs/opo-walls-and-doors.md`.

pub mod builder;
mod builder_steps;
pub mod convert;
pub mod column_follow;
pub mod top_line;
pub mod wall_follow;
mod corner_geometry;
mod corner_heights;
pub mod curtain_walls;
pub mod doors;
pub mod furniture;
mod hatch_defs;
pub mod ifc;
mod ifc_faces;
pub mod ifc_format;
mod ifc_members;
mod ifc_objects;
mod ifc_slabs;
mod ifc_storeys;
mod joins;
pub mod kinds;
pub mod levels;
pub mod library_inputs;
pub mod library_versions;
pub mod links;
pub mod member_cuts;
pub mod members;
pub mod own_body;
pub mod own_outline;
pub mod own_profile;
pub mod settings;
pub mod flat_roofs;
pub mod roof_cut;
pub mod roof_overhang;
pub mod roof_square;
pub mod roofs;
pub mod slabs;
pub mod steel_sections;
pub mod steel_sections_he;
pub mod wall_flip;
pub mod wall_thickness;
pub mod wall_types;
pub mod walls;
pub mod windows;

#[cfg(test)]
mod conformance;
#[cfg(test)]
mod follow_pass_tests;
