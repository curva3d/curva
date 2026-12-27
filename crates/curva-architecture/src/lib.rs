//! Curva's building model (milestone M4, decision 0042): walls, doors and other smart objects
//! made with OPO, Curva's object format (decision 0043). This is the only crate that calls the
//! OPO crates.
//!
//! Spec: `docs/specs/opo-walls-and-doors.md`.

pub mod builder;
pub mod convert;
mod corner_geometry;
mod corner_heights;
pub mod curtain_walls;
pub mod doors;
pub mod flat_roofs;
pub mod followers;
mod hatch_defs;
pub mod ifc;
pub mod ifc_format;
mod ifc_members;
mod ifc_slabs;
mod ifc_storeys;
mod joins;
pub use joins::{Followers, Mover, corner_drag, corner_rule, following_walls};
pub mod kinds;
pub mod levels;
pub mod library_inputs;
pub mod library_versions;
pub mod member_cuts;
pub mod members;
pub mod roof_overhang;
pub mod roof_cut;
pub mod roofs;
pub mod settings;
pub mod slab_spaces;
pub mod slab_walls;
pub mod slabs;
pub mod steel_sections;
pub mod steel_sections_he;
pub mod wall_cut;
pub mod wall_openings;
pub mod wall_types;
pub mod walls;
pub mod windows;

#[cfg(test)]
mod conformance;
