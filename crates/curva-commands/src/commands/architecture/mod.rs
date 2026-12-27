//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod beam_curves;
pub(crate) mod door;
pub(crate) mod level;
pub(crate) mod level_objects;
pub(crate) mod levels;
pub(crate) mod member;
pub(crate) mod roof;
pub(crate) mod roof_boolean;
pub(crate) mod roof_edge;
pub(crate) mod roof_explode;
mod roof_corners;
mod roof_flat;
mod roof_from_walls;
pub(crate) mod roof_opening;
mod roof_settings;
pub(crate) mod roof_slope;
pub(crate) mod slab;
pub(crate) mod wall;
pub(crate) mod wall_corner;
pub(crate) mod wall_join;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod wall_split;
pub(crate) mod window;

pub(crate) use beam_curves::BeamFromCurves;
pub(crate) use door::Door;
pub(crate) use level::Level;
pub(crate) use levels::Levels;
pub(crate) use level_objects::{DeleteObjects, MoveObjectsTo, SelectAbove};
pub(crate) use member::{Beam, Column};
pub(crate) use roof::Roof;
pub(crate) use roof_boolean::{RoofAdd, RoofSubtract};
pub(crate) use roof_edge::RoofEdge;
pub(crate) use roof_explode::RoofExplode;
pub(crate) use roof_opening::RoofOpening;
pub(crate) use roof_slope::RoofChangeSlopeAngle;
pub(crate) use slab::Slab;
pub(crate) use wall::Wall;
pub(crate) use wall_join::WallJoin;
pub(crate) use wall_path::WallSetPath;
pub(crate) use wall_shapes::{WallFromCurves, WallRectangle};
pub(crate) use wall_split::WallSplit;
pub(crate) use window::Window;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    recipe!("Wall", [], true, Wall),
    recipe!("WallRectangle", [], true, WallRectangle),
    recipe!("WallSetPath", [], true, WallSetPath),
    recipe!("WallSplit", [], true, WallSplit),
    recipe!("WallTrim", [], false, wall_corner::WallTrim),
    recipe!("WallExtendTo", [], false, wall_corner::WallExtendTo),
    recipe!("WallJoin", [], true, WallJoin),
    recipe!("WallFromCurves", [], true, WallFromCurves),
    recipe!("Door", [], true, Door),
    recipe!("Slab", [], true, Slab),
    recipe!("Roof", [], true, Roof),
    recipe!("RoofOpening", [], true, RoofOpening),
    recipe!("RoofChangeSlopeAngle", [], true, RoofChangeSlopeAngle),
    recipe!("RoofExplode", [], true, RoofExplode),
    recipe!("RoofSubtract", [], true, RoofSubtract),
    recipe!("RoofAdd", [], true, RoofAdd),
    recipe!("RoofEdge", [], true, RoofEdge),
    recipe!("Window", [], true, Window),
    recipe!("Column", [], true, Column),
    recipe!("Beam", [], true, Beam),
    recipe!("BeamFromCurves", [], true, BeamFromCurves),
    listed!("Level", [], false, false, Level),
    listed!("MoveObjectsTo", [], false, false, MoveObjectsTo),
    listed!("DeleteObjects", [], false, false, DeleteObjects),
    listed!("SelectAbove", [], false, false, SelectAbove),
    listed!("Levels", [], false, false, Levels),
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
    "WallSplit",
    "WallJoin",
    "WallTrim",
    "WallExtendTo",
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
