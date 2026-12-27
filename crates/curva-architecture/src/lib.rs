//! Curva's building model (milestone M4, decision 0042): walls, doors and other smart objects
//! made with OPO, Curva's object format (decision 0043). This is the only crate that calls the
//! OPO crates.
//!
//! Spec: `docs/specs/opo-walls-and-doors.md`.

pub mod builder;
mod circles;
pub mod convert;
mod corner_geometry;
mod corner_heights;
pub mod doors;
mod hatch_defs;
pub mod ifc;
pub mod ifc_format;
mod ifc_slabs;
mod ifc_stairs;
mod ifc_storeys;
mod joins;
pub mod kinds;
pub mod levels;
pub mod library_inputs;
pub mod library_versions;
pub mod railing_gaps;
pub mod railings;
mod mitre;
pub mod settings;
pub mod slabs;
pub mod stair_clearance;
pub mod stairs;
pub mod wall_types;
pub mod walls;
pub mod windows;

#[cfg(test)]
mod conformance;
