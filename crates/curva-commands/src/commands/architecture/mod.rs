//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod convert_wall;
pub(crate) mod curtain_panel;
pub(crate) mod curtain_wall;
pub(crate) mod door;
pub(crate) mod levels;
pub(crate) mod slab;
pub(crate) mod wall;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod window;

pub(crate) use convert_wall::ConvertWall;
pub(crate) use curtain_panel::CurtainPanel;
pub(crate) use curtain_wall::CurtainWall;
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
    recipe!("CurtainWall", [], true, CurtainWall),
    listed!("CurtainPanel", [], true, true, CurtainPanel),
    listed!("ConvertWall", [], true, true, ConvertWall),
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
    "CurtainWall",
    "CurtainPanel",
    "ConvertWall",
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
