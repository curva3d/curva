//! Commands for the views: the standard views, zooming, construction planes and display modes.

pub(crate) mod cplane;
pub(crate) mod delete_view;
pub(crate) mod dependent_view;
pub(crate) mod duplicate_view;
pub(crate) mod duplicate_view_with_annotation;
pub(crate) mod floor_plan_per_level;
pub(crate) mod four_view;
pub(crate) mod front;
pub(crate) mod named_cplane;
pub(crate) mod named_view;
pub(crate) mod new_clone_view_folder;
pub(crate) mod new_elevation;
pub(crate) mod new_section;
pub(crate) mod new_view;
pub(crate) mod pan;
pub(crate) mod perspective;
pub(crate) mod place_view;
pub(crate) mod rename_view;
pub(crate) mod right;
pub(crate) mod set_display_mode;
mod styles;
mod support;
pub(crate) mod toggle_view_lock;
pub(crate) mod top;
pub(crate) mod update_view;
pub(crate) mod view_folder_new;
pub(crate) mod view_from_viewpoint;
pub(crate) mod view_history;
pub(crate) mod view_move_to_folder;
pub(crate) mod zoom;
pub(crate) mod zoom_extents;
pub(crate) mod zoom_selected;

/// The buttons of the Views group.
pub(crate) const TAB: &[&str] = &[
    "Top",
    "Perspective",
    "Front",
    "Right",
    "4View",
    "NamedView",
    "ZoomExtents",
    "ZoomSelected",
    "Zoom",
    "Pan",
    "UndoView",
    "RedoView",
    "SetDisplayMode",
    "Styles",
    "CPlane",
    "NamedCPlane",
];

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    listed!(
        "ZoomSelected",
        ["zs"],
        false,
        false,
        zoom_selected::ZoomSelected
    ),
    listed!(
        "ZoomExtents",
        ["ze", "zea"],
        false,
        false,
        zoom_extents::ZoomExtents
    ),
    listed!("4View", [], false, false, four_view::FourView),
    listed!("UndoView", [], false, false, view_history::UndoView),
    listed!("RedoView", [], false, false, view_history::RedoView),
    listed!("Top", [], false, false, top::Top),
    listed!("Front", [], false, false, front::Front),
    listed!("Right", [], false, false, right::Right),
    listed!("Perspective", [], false, false, perspective::Perspective),
    listed!("CPlane", [], false, false, cplane::SetCPlane),
    listed!("Zoom", [], false, false, zoom::Zoom),
    listed!("Pan", [], false, false, pan::Pan),
    listed!("NamedView", ["nv"], false, false, named_view::NamedView),
    listed!("NewView", [], false, false, new_view::NewView),
    listed!("NewSection", [], false, false, new_section::NewSection),
    listed!("UpdateView", [], false, false, update_view::UpdateView),
    listed!(
        "NewElevation",
        [],
        false,
        false,
        new_elevation::NewElevation
    ),
    listed!(
        "ViewFromViewpoint",
        [],
        false,
        false,
        view_from_viewpoint::ViewFromViewpoint
    ),
    listed!("RenameView", [], false, false, rename_view::RenameView),
    listed!(
        "DuplicateView",
        [],
        false,
        false,
        duplicate_view::DuplicateView
    ),
    listed!("DeleteView", [], false, false, delete_view::DeleteView),
    listed!(
        "DependentView",
        [],
        false,
        false,
        dependent_view::DependentView
    ),
    listed!("PlaceView", [], false, true, place_view::PlaceView),
    listed!(
        "DuplicateViewWithAnnotation",
        [],
        false,
        false,
        duplicate_view_with_annotation::DuplicateViewWithAnnotation
    ),
    listed!(
        "ToggleViewLock",
        [],
        false,
        false,
        toggle_view_lock::ToggleViewLock
    ),
    listed!(
        "FloorPlanPerLevel",
        [],
        false,
        false,
        floor_plan_per_level::FloorPlanPerLevel
    ),
    listed!(
        "NewCloneViewFolder",
        [],
        false,
        false,
        new_clone_view_folder::NewCloneViewFolder
    ),
    listed!(
        "ViewFolderNew",
        [],
        false,
        false,
        view_folder_new::ViewFolderNew
    ),
    listed!(
        "ViewMoveToFolder",
        [],
        false,
        false,
        view_move_to_folder::ViewMoveToFolder
    ),
    listed!(
        "NamedCPlane",
        ["ncp"],
        false,
        false,
        named_cplane::NamedCPlane
    ),
    listed!(
        "SetDisplayMode",
        [],
        false,
        false,
        set_display_mode::SetDisplayMode
    ),
    listed!("Styles", [], false, false, styles::Styles),
];
