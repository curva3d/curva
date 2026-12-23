//! Curva's building model (milestone M4, decision 0042): walls, doors and other smart objects
//! made with OPO, Curva's object format (decision 0043). This is the only crate that calls the
//! OPO crates.
//!
//! Spec: `docs/specs/opo-walls-and-doors.md`.

pub mod builder;
pub mod convert;
mod corner_geometry;
mod corner_heights;
pub mod doors;
mod hatch_defs;
pub mod ifc;
mod ifc_fields;
#[cfg(test)]
mod ifc_fields_tests;
pub mod ifc_format;
mod ifc_members;
mod ifc_slabs;
mod ifc_spaces;
mod ifc_storeys;
mod joins;
pub mod levels;
pub mod member_cuts;
pub mod members;
pub mod roof_overhang;
pub mod roofs;
pub mod settings;
pub mod slab_layers;
pub mod slabs;
pub mod style;
pub mod wall_types;
pub mod walls;
pub mod windows;

#[cfg(test)]
mod conformance;
