//! The Select tab's commands: picking by kind, name or layer, and hiding and showing.

pub(crate) mod clash;
pub(crate) mod hide;
pub(crate) mod hide_swap;
pub(crate) mod invert;
pub(crate) mod isolate;
pub(crate) mod sel_all;
pub(crate) mod sel_arc;
pub(crate) mod sel_bad;
pub(crate) mod sel_block_instance_named;
pub(crate) mod sel_body;
pub(crate) mod sel_boundary;
pub(crate) mod sel_chain;
pub(crate) mod sel_circle;
pub(crate) mod sel_closed_crv;
pub(crate) mod sel_color;
pub(crate) mod sel_crv;
pub(crate) mod sel_dup;
pub(crate) mod sel_filter;
pub(crate) mod sel_group;
pub(crate) mod sel_id;
pub(crate) mod sel_kinds;
pub(crate) mod sel_last;
pub(crate) mod sel_layer;
pub(crate) mod sel_line;
pub(crate) mod sel_linetype;
pub(crate) mod sel_name;
pub(crate) mod sel_none;
pub(crate) mod sel_open_crv;
pub(crate) mod sel_openings;
pub(crate) mod sel_polyline;
pub(crate) mod sel_prev;
pub(crate) mod sel_pt;
pub(crate) mod sel_related;
pub(crate) mod sel_same_walls;
pub(crate) mod sel_sizes;
pub(crate) mod sel_window;
pub(crate) mod show;
pub(crate) mod show_selected;
mod support;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    listed!("Hide", ["h"], true, true, hide::Hide),
    listed!("Show", ["unisolate"], true, true, show::Show),
    recipe!("ShowSelected", [], false, show_selected::ShowSelected),
    recipe!("Clash", [], false, clash::Clash),
    recipe!("ClashNext", [], false, clash::ClashNext),
    recipe!("ClashPrevious", [], false, clash::ClashPrevious),
    listed!("SelAll", ["sa"], false, false, sel_all::SelAll),
    listed!("SelNone", ["sn"], false, false, sel_none::SelNone),
    listed!("SelCrv", [], false, false, sel_crv::SelCrv),
    listed!("SelSrf", [], false, false, sel_body::SelSrf),
    // Rhino 8 runs SelPolysrf when SelSolid is typed (#851).
    listed!(
        "SelPolysrf",
        ["SelSolid"],
        false,
        false,
        sel_body::SelPolysrf
    ),
    listed!("SelClosedSrf", [], false, false, sel_body::SelClosedSrf),
    listed!("SelOpenSrf", [], false, false, sel_body::SelOpenSrf),
    listed!("SelPt", [], false, false, sel_pt::SelPt),
    listed!("SelName", [], false, false, sel_name::SelName),
    listed!("SelLayer", [], false, false, sel_layer::SelLayer),
    recipe!("SelDup", [], false, sel_dup::SelDup),
    recipe!("SelDupAll", [], false, sel_dup::SelDupAll),
    listed!("SelLast", [], false, false, sel_last::SelLast),
    listed!("SelBadObjects", [], false, false, sel_bad::SelBadObjects),
    listed!("SelPrev", [], false, false, sel_prev::SelPrev),
    listed!("SelFilter", [], false, false, sel_filter::SelFilter),
    listed!(
        "SelFilterToggle",
        [],
        false,
        false,
        sel_filter::SelFilterToggle
    ),
    listed!("Isolate", [], true, true, isolate::Isolate),
    listed!("Invert", [], false, false, invert::Invert),
    listed!("SelLine", [], false, false, sel_line::SelLine),
    listed!("SelPolyline", [], false, false, sel_polyline::SelPolyline),
    listed!("SelCircle", [], false, false, sel_circle::SelCircle),
    listed!("SelArc", [], false, false, sel_arc::SelArc),
    listed!(
        "SelClosedCrv",
        [],
        false,
        false,
        sel_closed_crv::SelClosedCrv
    ),
    listed!("SelOpenCrv", [], false, false, sel_open_crv::SelOpenCrv),
    listed!("HideSwap", [], true, true, hide_swap::HideSwap),
    recipe!("SelColor", [], false, sel_color::SelColor),
    recipe!(
        "SelectSameWalls",
        [],
        false,
        sel_same_walls::SelectSameWalls
    ),
    recipe!("SelClosedPolysrf", [], false, sel_kinds::SelClosedPolysrf),
    recipe!("SelOpenPolysrf", [], false, sel_kinds::SelOpenPolysrf),
    recipe!("SelTrimmedSrf", [], false, sel_kinds::SelTrimmedSrf),
    recipe!("SelUntrimmedSrf", [], false, sel_kinds::SelUntrimmedSrf),
    recipe!("SelPlanarSrf", [], false, sel_kinds::SelPlanarSrf),
    recipe!("SelDim", [], false, sel_kinds::SelDim),
    recipe!("SelText", [], false, sel_kinds::SelText),
    recipe!("SelLeader", [], false, sel_kinds::SelLeader),
    recipe!("SelHatch", [], false, sel_kinds::SelHatch),
    recipe!("SelDot", [], false, sel_kinds::SelDot),
    recipe!("SelClippingPlane", [], false, sel_kinds::SelClippingPlane),
    recipe!("SelBlockInstance", [], false, sel_kinds::SelBlockInstance),
    recipe!("SelShortCrv", [], false, sel_sizes::SelShortCrv),
    recipe!("SelSmall", [], false, sel_sizes::SelSmall),
    recipe!("SelPlanarCrv", [], false, sel_kinds::SelPlanarCrv),
    recipe!(
        "SelSelfIntersectingCrv",
        [],
        false,
        sel_kinds::SelSelfIntersectingCrv
    ),
    recipe!("SelLinetype", [], false, sel_linetype::SelLinetype),
    recipe!(
        "SelObjectsWithHistory",
        [],
        false,
        sel_kinds::SelObjectsWithHistory
    ),
    recipe!("SelMesh", [], false, sel_kinds::SelMesh),
    recipe!("SelOpenMesh", [], false, sel_kinds::SelOpenMesh),
    recipe!("SelClosedMesh", [], false, sel_kinds::SelClosedMesh),
    recipe!("SelSubD", [], false, sel_kinds::SelSubD),
    recipe!("SelWall", [], false, sel_kinds::SelWall),
    recipe!("SelSlab", [], false, sel_kinds::SelSlab),
    recipe!("SelBeam", [], false, sel_kinds::SelBeam),
    recipe!("SelColumn", [], false, sel_kinds::SelColumn),
    recipe!("SelGuides", [], false, sel_kinds::SelGuides),
    recipe!(
        "SelConnectedWalls",
        [],
        false,
        sel_related::SelConnectedWalls
    ),
    recipe!(
        "SelContainedDoors",
        [],
        false,
        sel_related::SelContainedDoors
    ),
    recipe!(
        "SelContainedWindows",
        [],
        false,
        sel_related::SelContainedWindows
    ),
    recipe!("SelID", [], false, sel_id::SelId),
    recipe!("SelGroup", [], false, sel_group::SelGroup),
    recipe!("SelChain", [], false, sel_chain::SelChain),
    recipe!("SelWindow", [], false, sel_window::SelWindow),
    recipe!("SelCrossing", [], false, sel_window::SelCrossing),
    recipe!("SelVisible", [], false, sel_window::SelVisible),
    recipe!("SelBoundary", [], false, sel_boundary::SelBoundary),
    listed!(
        "SelBlockInstanceNamed",
        [],
        false,
        false,
        sel_block_instance_named::SelBlockInstanceNamed
    ),
    listed!("SelOpenings", [], false, false, sel_openings::SelOpenings),
];

/// The buttons of the Select tab, in order (spec `docs/specs/command-groups.md` §2).
pub(crate) const TAB: &[&str] = &[
    "SelAll",
    "SelNone",
    "Invert",
    "SelLast",
    "SelPrev",
    "SelWindow",
    "SelCrossing",
    "SelBoundary",
    "SelVisible",
    "SelFilter",
    "SelFilterToggle",
    "SelCrv",
    "SelLine",
    "SelPolyline",
    "SelCircle",
    "SelArc",
    "SelClosedCrv",
    "SelOpenCrv",
    "SelPlanarCrv",
    "SelShortCrv",
    "SelSelfIntersectingCrv",
    "SelChain",
    "SelSrf",
    "SelOpenSrf",
    "SelClosedSrf",
    "SelPlanarSrf",
    "SelTrimmedSrf",
    "SelUntrimmedSrf",
    "SelPolysrf",
    "SelOpenPolysrf",
    "SelClosedPolysrf",
    "SelSubD",
    "SelMesh",
    "SelOpenMesh",
    "SelClosedMesh",
    "SelWall",
    "SelectSameWalls",
    "SelConnectedWalls",
    "SelContainedDoors",
    "SelContainedWindows",
    "SelOpenings",
    "SelSlab",
    "SelColumn",
    "SelBeam",
    "SelText",
    "SelDim",
    "SelLeader",
    "SelDot",
    "SelHatch",
    "SelBlockInstance",
    "SelBlockInstanceNamed",
    "SelClippingPlane",
    "SelGuides",
    "SelPt",
    "SelColor",
    "SelLayer",
    "SelLinetype",
    "SelName",
    "SelID",
    "SelGroup",
    "SelObjectsWithHistory",
    "SelSmall",
    "SelDup",
    "SelDupAll",
    "SelBadObjects",
    "Hide",
    "Isolate",
    "Show",
    "ShowSelected",
    "HideSwap",
];
