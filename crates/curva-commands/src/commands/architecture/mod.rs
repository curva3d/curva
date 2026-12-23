//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod door;
pub(crate) mod door_flip;
pub(crate) mod door_move;
pub(crate) mod duplicate;
pub(crate) mod levels;
pub(crate) mod slab;
pub(crate) mod wall;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod window;

pub(crate) use door::Door;
pub(crate) use levels::Levels;
pub(crate) use slab::Slab;
pub(crate) use wall::Wall;
pub(crate) use wall_path::WallSetPath;
pub(crate) use wall_shapes::{WallFromCurves, WallRectangle};
pub(crate) use window::Window;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    recipe!("Wall", [], true, Wall),
    recipe!("WallRectangle", [], true, WallRectangle),
    recipe!("WallSetPath", [], true, WallSetPath),
    recipe!("WallFromCurves", [], true, WallFromCurves),
    recipe!("Door", [], true, Door),
    recipe!("Slab", [], true, Slab),
    recipe!("Window", [], true, Window),
    listed!("Levels", [], false, false, Levels),
    listed!("DoorFlipHinge", [], false, false, door_flip::DoorFlipHinge),
    listed!("DoorFlipSwing", [], false, false, door_flip::DoorFlipSwing),
    listed!("WindowFlip", [], false, false, door_flip::WindowFlip),
    listed!("Duplicate", [], false, false, duplicate::Duplicate),
    listed!("DoorMove", [], false, false, door_move::DoorMove),
];

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod acceptance_tests;
#[cfg(test)]
#[path = "levels_tests.rs"]
mod levels_tests;
