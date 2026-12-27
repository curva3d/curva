//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod door;
pub(crate) mod levels;
pub(crate) mod railing;
pub(crate) mod railing_gap;
pub(crate) mod slab;
pub(crate) mod slab_subtract_stair_clearance;
pub(crate) mod stair;
pub(crate) mod stair_clearance_contour;
pub(crate) mod wall;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod window;

pub(crate) use door::Door;
pub(crate) use levels::Levels;
pub(crate) use railing::Railing;
pub(crate) use railing_gap::RailingGap;
pub(crate) use slab::Slab;
pub(crate) use slab_subtract_stair_clearance::SlabSubtractStairClearance;
pub(crate) use stair::Stair;
pub(crate) use stair_clearance_contour::StairClearanceContour;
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
    recipe!("Stair", [], true, Stair),
    recipe!("StairClearanceContour", [], true, StairClearanceContour),
    recipe!(
        "SlabSubtractStairClearance",
        [],
        true,
        SlabSubtractStairClearance
    ),
    recipe!("Window", [], true, Window),
    recipe!("Railing", [], true, Railing),
    listed!("RailingGap", [], true, true, RailingGap),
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
];
/// Floors and roofs.
pub(crate) const FLOORS: &[&str] = &["Slab"];
/// Levels and stairs.
pub(crate) const LEVELS: &[&str] = &["Levels", "Stair"];

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod acceptance_tests;
#[cfg(test)]
#[path = "levels_tests.rs"]
mod levels_tests;
