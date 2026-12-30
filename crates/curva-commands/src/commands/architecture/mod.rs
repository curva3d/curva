//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

mod curtain_from_curve;
pub(crate) mod curtain_from_surface;
pub(crate) mod curtain_wall;
pub(crate) mod custom_parameter;
pub(crate) mod door;
pub(crate) mod element;
pub(crate) mod furniture;
pub(crate) mod levels;
pub(crate) mod member;
mod opening;
pub(crate) mod slab;
pub(crate) mod wall;
pub(crate) mod wall_corner;
pub(crate) mod wall_join;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod wall_split;
pub(crate) mod window;

pub(crate) use curtain_wall::CurtainWall;
pub(crate) use door::Door;
pub(crate) use element::Element;
pub(crate) use furniture::Furniture;
pub(crate) use levels::Levels;
pub(crate) use member::{Beam, Column};
pub(crate) use opening::Opening;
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
    recipe!("AddParameter", [], true, custom_parameter::AddParameter),
    recipe!(
        "RenameParameter",
        [],
        true,
        custom_parameter::RenameParameter
    ),
    recipe!(
        "DeleteParameter",
        [],
        true,
        custom_parameter::DeleteParameter
    ),
    recipe!("CurtainWall", [], true, CurtainWall),
    recipe!("Window", [], true, Window),
    recipe!("Column", [], true, Column),
    recipe!("Beam", [], true, Beam),
    recipe!("Opening", [], true, Opening),
    listed!("Element", [], true, true, Element),
    listed!("Furniture", [], true, true, Furniture),
    listed!("Levels", [], false, false, Levels),
];

/// The buttons of the Architecture tab, a list for each group (spec `ui-frame.md`, step 4). A new
/// command gets its button with one line here; a new group is one more list, and a place in
/// `command_bar/architecture.rs`.
pub(crate) const WALLS: &[&str] = &[
    "Wall",
    "Door",
    "Window",
    "Opening",
    "WallRectangle",
    "WallFromCurves",
    "WallSetPath",
    "Column",
    "Beam",
    "WallSplit",
    "WallJoin",
    "WallTrim",
    "WallExtendTo",
    "AddParameter",
    "RenameParameter",
    "DeleteParameter",
    "CurtainWall",
];
/// Floors and roofs.
pub(crate) const FLOORS: &[&str] = &["Slab"];
/// Levels and stairs.
pub(crate) const LEVELS: &[&str] = &["Levels", "LevelMark"];
/// Placed objects: elements and furniture.
pub(crate) const OBJECTS: &[&str] = &["Element", "Furniture"];

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod acceptance_tests;
#[cfg(test)]
#[path = "levels_tests.rs"]
mod levels_tests;
#[cfg(test)]
mod wall_thickness_tests;
