//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod door;
pub(crate) mod element;
pub(crate) mod furniture;
pub(crate) mod levels;
pub(crate) mod slab;
pub(crate) mod wall;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod window;

pub(crate) use door::Door;
pub(crate) use element::Element;
pub(crate) use furniture::Furniture;
pub(crate) use levels::Levels;
pub(crate) use opening::Opening;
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
    recipe!("Opening", [], true, Opening),
    listed!("Element", [], true, true, Element),
    listed!("Furniture", [], true, true, Furniture),
    listed!("Levels", [], false, false, Levels),
];

mod acceptance_tests;
#[cfg(test)]
#[path = "levels_tests.rs"]
mod levels_tests;
#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod opening;
