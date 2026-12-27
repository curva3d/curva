//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod beam_curves;
pub(crate) mod door;
pub(crate) mod levels;
pub(crate) mod member;
pub(crate) mod renumber_marks;
pub(crate) mod slab;
pub(crate) mod style_from_object;
pub(crate) mod style_option;
pub(crate) mod wall;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod window;

pub(crate) use beam_curves::BeamFromCurves;
pub(crate) use door::Door;
pub(crate) use levels::Levels;
pub(crate) use member::{Beam, Column};
pub(crate) use renumber_marks::RenumberMarks;
pub(crate) use slab::Slab;
pub(crate) use style_from_object::StyleFromObject;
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
    recipe!("Column", [], true, Column),
    recipe!("Beam", [], true, Beam),
    recipe!("BeamFromCurves", [], true, BeamFromCurves),
    listed!("RenumberMarks", [], false, false, RenumberMarks),
    recipe!("WallFromCurves", [], true, WallFromCurves),
    recipe!("Door", [], true, Door),
    recipe!("Slab", [], true, Slab),
    recipe!("Window", [], true, Window),
    recipe!("Column", [], true, Column),
    recipe!("Beam", [], true, Beam),
    listed!("Levels", [], false, false, Levels),
    listed!("StyleFromObject", [], false, false, StyleFromObject),
];

/// The buttons of the Architecture tab, a list for each group (spec `ui-frame.md`, step 4). A new
/// command gets its button with one line here; a new group is one more list, and a place in
/// `command_bar/architecture.rs`.
pub(crate) const WALLS: &[&str] = &[
    "Wall",
    "Door",
    "Window",
    "WallRectangle",
    "WallFromCurves",
    "WallSetPath",
];
/// Floors and roofs.
pub(crate) const FLOORS: &[&str] = &["Slab"];
/// Levels and stairs.
pub(crate) const LEVELS: &[&str] = &["Levels"];

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod acceptance_tests;
#[cfg(test)]
#[path = "levels_tests.rs"]
mod levels_tests;
