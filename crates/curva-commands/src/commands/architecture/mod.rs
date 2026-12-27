//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod beam_curves;
pub(crate) mod curtain_from_surface;
pub(crate) mod curtain_wall;
pub(crate) mod door;
pub(crate) mod levels;
pub(crate) mod member;
pub(crate) mod renumber_marks;
pub(crate) mod roof;
pub(crate) mod roof_boolean;
pub(crate) mod roof_edge;
pub(crate) mod roof_explode;
pub(crate) mod roof_opening;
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
pub(crate) use curtain_wall::CurtainWall;
pub(crate) use door::Door;
pub(crate) use levels::Levels;
pub(crate) use member::{Beam, Column};
pub(crate) use renumber_marks::RenumberMarks;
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
    recipe!("Roof", [], true, Roof),
    recipe!("RoofOpening", [], true, RoofOpening),
    recipe!("RoofChangeSlopeAngle", [], true, RoofChangeSlopeAngle),
    recipe!("RoofExplode", [], true, RoofExplode),
    recipe!("RoofSubtract", [], true, RoofSubtract),
    recipe!("RoofAdd", [], true, RoofAdd),
    recipe!("RoofEdge", [], true, RoofEdge),
    recipe!("Column", [], true, Column),
    recipe!("Beam", [], true, Beam),
    recipe!("BeamFromCurves", [], true, BeamFromCurves),
    listed!("RenumberMarks", [], false, false, RenumberMarks),
    recipe!("WallSplit", [], true, WallSplit),
    recipe!("WallTrim", [], false, wall_corner::WallTrim),
    recipe!("WallExtendTo", [], false, wall_corner::WallExtendTo),
    recipe!("WallJoin", [], true, WallJoin),
    recipe!("WallFromCurves", [], true, WallFromCurves),
    recipe!("Door", [], true, Door),
    recipe!("Slab", [], true, Slab),
    recipe!("CurtainWall", [], true, CurtainWall),
    recipe!("Window", [], true, Window),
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
    "CurtainWall",
];
/// Floors and roofs.
pub(crate) const FLOORS: &[&str] = &[
    "Slab",
    "Roof",
    "RoofEdge",
    "RoofOpening",
    "RoofChangeSlopeAngle",
    "RoofExplode",
    "RoofSubtract",
    "RoofAdd",
];
/// Levels and stairs.
pub(crate) const LEVELS: &[&str] = &["Levels"];

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod acceptance_tests;
#[cfg(test)]
#[path = "levels_tests.rs"]
mod levels_tests;
#[cfg(test)]
mod wall_thickness_tests;
