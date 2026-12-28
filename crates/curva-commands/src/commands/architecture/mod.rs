//! Architecture commands: walls, doors and other OPO objects (the architecture stream's folder,
//! `AGENTS.md`; spec `docs/specs/opo-walls-and-doors.md`).

pub(crate) mod beam_curves;
pub(crate) mod beam_cut;
pub(crate) mod column_extend;
mod curtain_from_curve;
pub(crate) mod curtain_from_surface;
pub(crate) mod curtain_wall;
pub(crate) mod door;
pub(crate) mod element;
pub(crate) mod furniture;
pub(crate) mod join_beams;
pub(crate) mod levels;
pub(crate) mod member;
#[cfg(test)]
mod member_command_tests;
pub(crate) mod profile_from_curve;
pub(crate) mod renumber_marks;
pub(crate) mod roof_reach;
pub(crate) mod slab;
pub(crate) mod wall;
pub(crate) mod wall_corner;
pub(crate) mod column_follow;
pub(crate) mod wall_follow;
pub(crate) mod wall_join;
pub(crate) mod wall_path;
pub(crate) mod wall_shapes;
pub(crate) mod wall_split;
pub(crate) mod window;

pub(crate) use beam_curves::BeamFromCurves;
pub(crate) use beam_cut::BeamCut;
pub(crate) use column_extend::{ColumnExtend, UnextendColumns};
pub(crate) use curtain_wall::CurtainWall;
pub(crate) use door::Door;
pub(crate) use element::Element;
pub(crate) use furniture::Furniture;
pub(crate) use join_beams::JoinBeams;
pub(crate) use levels::Levels;
pub(crate) use member::{Beam, Column};
pub(crate) use profile_from_curve::ProfileFromCurve;
pub(crate) use renumber_marks::RenumberMarks;
pub(crate) use roof_reach::RoofReach;
pub(crate) use slab::Slab;
pub(crate) use wall::Wall;
pub(crate) use column_follow::{ColumnFollow, ColumnUnfollow};
pub(crate) use wall_follow::{WallExtend, WallUnextend};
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
    recipe!("Column", [], true, Column),
    recipe!("Beam", [], true, Beam),
    recipe!("ColumnExtend", [], true, ColumnExtend),
    recipe!("UnextendColumns", [], true, UnextendColumns),
    recipe!("BeamCut", [], true, BeamCut),
    recipe!("JoinBeams", [], true, JoinBeams),
    recipe!("BeamFromCurves", [], true, BeamFromCurves),
    listed!("RenumberMarks", [], false, false, RenumberMarks),
    recipe!("WallExtend", [], true, WallExtend),
    recipe!("WallUnextend", [], true, WallUnextend),
    recipe!("ColumnFollow", [], true, ColumnFollow),
    recipe!("ColumnUnfollow", [], true, ColumnUnfollow),
    recipe!("RoofReach", [], true, RoofReach),
    recipe!("WallFromCurves", [], true, WallFromCurves),
    recipe!("ProfileFromCurve", [], true, ProfileFromCurve),
    recipe!("Door", [], true, Door),
    recipe!("Slab", [], true, Slab),
    recipe!("CurtainWall", [], true, CurtainWall),
    recipe!("Window", [], true, Window),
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
    "WallRectangle",
    "WallFromCurves",
    "WallSetPath",
    "WallSplit",
    "WallJoin",
    "WallTrim",
    "WallExtendTo",
    "WallExtend",
    "WallUnextend",
    "CurtainWall",
];
/// Floors and roofs.
pub(crate) const FLOORS: &[&str] = &[
    "Slab",
    "Column",
    "ColumnExtend",
    "UnextendColumns",
    "Beam",
    "BeamCut",
    "JoinBeams",
    "BeamFromCurves",
    "ProfileFromCurve",
    "ColumnFollow",
    "ColumnUnfollow",
    "RoofReach",
];
/// Levels and stairs.
pub(crate) const LEVELS: &[&str] = &["Levels"];
/// Placed objects: elements and furniture.
pub(crate) const OBJECTS: &[&str] = &["Element", "Furniture"];

#[cfg(test)]
#[path = "acceptance_tests.rs"]
mod acceptance_tests;
#[cfg(test)]
#[path = "levels_tests.rs"]
mod levels_tests;

#[cfg(test)]
#[path = "profile_from_curve_tests.rs"]
mod profile_from_curve_tests;
#[cfg(test)]
mod wall_thickness_tests;
