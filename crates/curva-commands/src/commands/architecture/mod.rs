//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod default_layer;
pub(crate) mod door;
pub(crate) mod levels;
pub(crate) mod member;
pub(crate) mod slab;
pub(crate) mod slab_cut;
pub(crate) mod slab_subtract;
pub(crate) mod wall;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod window;

pub(crate) use default_layer::SetDefaultLayer;
pub(crate) use door::Door;
pub(crate) use levels::Levels;
pub(crate) use member::{Beam, Column};
pub(crate) use slab::Slab;
pub(crate) use slab_subtract::{SlabAdd, SlabSubtract};
pub(crate) use wall::Wall;
pub(crate) use wall_path::WallSetPath;
pub(crate) use wall_shapes::{WallFromCurves, WallRectangle};
pub(crate) use window::Window;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    recipe!("Wall", [], true, Wall),
    recipe!("SetDefaultLayer", [], false, SetDefaultLayer),
    recipe!("WallRectangle", [], true, WallRectangle),
    recipe!("WallSetPath", [], true, WallSetPath),
    recipe!("WallFromCurves", [], true, WallFromCurves),
    recipe!("Door", [], true, Door),
    recipe!("Slab", [], true, Slab),
    recipe!("SlabSubtract", [], true, SlabSubtract),
    recipe!("SlabAdd", [], true, SlabAdd),
    recipe!("Window", [], true, Window),
    recipe!("Column", [], true, Column),
    recipe!("Beam", [], true, Beam),
    listed!("Levels", [], false, false, Levels),
];

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod acceptance_tests;
#[cfg(test)]
#[path = "levels_tests.rs"]
mod levels_tests;
