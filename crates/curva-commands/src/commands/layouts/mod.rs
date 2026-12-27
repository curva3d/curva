//! Commands for layouts: paper sheets beside the model (spec `layouts.md`).

pub(crate) mod align_details;
pub(crate) mod clipping_plane;
pub(crate) mod copy_layout;
pub(crate) mod detail;
pub(crate) mod duplicate_layout;
pub(crate) mod layout;
pub(crate) mod layouts_panel;
pub(crate) mod make2d;
pub(crate) mod new_sheet;
pub(crate) mod north_arrow;
pub(crate) mod number_sheets;
pub(crate) mod print;
pub(crate) mod replace_title_block;
pub(crate) mod revision;
pub(crate) mod doc_revision;
pub(crate) mod revision_cloud;
pub(crate) mod scale_bar;
pub(crate) mod section_style;
pub(crate) mod sheet_index;
pub(crate) mod title_block;
pub use title_block::{Swap as TitleBlockSwap, swap_block as swap_title_block};
pub(crate) mod use_as_template;

#[cfg(test)]
mod sweep_tests;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    listed!("Layout", [], true, true, layout::Layout),
    listed!("CopyLayout", [], false, true, copy_layout::CopyLayout),
    listed!(
        "DuplicateLayout",
        [],
        false,
        true,
        duplicate_layout::DuplicateLayout
    ),
    listed!(
        "UseAsTemplate",
        [],
        false,
        true,
        use_as_template::UseAsTemplate
    ),
    listed!(
        "NewLayoutFromTemplate",
        [],
        false,
        true,
        new_sheet::NewLayoutFromTemplate
    ),
    listed!("Layouts", [], false, false, layouts_panel::Layouts),
    listed!("Detail", [], false, true, detail::Detail),
    listed!("AlignDetails", [], false, true, align_details::AlignDetails),
    listed!("Print", ["printsheets", "plot"], false, false, print::Print),
    listed!("ExportPDF", [], false, false, print::ExportPdf),
    listed!("Make2D", [], false, true, make2d::Make2D),
    listed!("TitleBlock", [], false, true, title_block::TitleBlock),
    listed!(
        "ReplaceTitleBlock",
        [],
        false,
        true,
        replace_title_block::ReplaceTitleBlock
    ),
    listed!("ScaleBar", [], true, true, scale_bar::ScaleBar),
    listed!("NorthArrow", [], true, true, north_arrow::NorthArrow),
    listed!("SheetIndex", [], false, true, sheet_index::SheetIndex),
    listed!("NumberSheets", [], false, true, number_sheets::NumberSheets),
    listed!("Revision", [], false, true, revision::Revision),
    listed!(
        "DocumentRevision",
        [],
        false,
        true,
        doc_revision::DocumentRevision
    ),
    listed!(
        "RevisionCloud",
        [],
        false,
        true,
        revision_cloud::RevisionCloud
    ),
    listed!(
        "ClippingPlane",
        [],
        true,
        true,
        clipping_plane::ClippingPlane
    ),
    listed!(
        "EnableClippingPlane",
        [],
        false,
        true,
        clipping_plane::EnableClippingPlane
    ),
    listed!(
        "DisableClippingPlane",
        [],
        false,
        true,
        clipping_plane::DisableClippingPlane
    ),
    recipe!(
        "SectionStyle",
        ["sectionhatch"],
        true,
        section_style::SectionStyle
    ),
];

/// The buttons of the Layouts tab, in order (spec `docs/specs/command-groups.md` §2).
pub(crate) const TAB: &[&str] = &[
    "Layout",
    "Detail",
    "TitleBlock",
    "ScaleBar",
    "NorthArrow",
    "SheetIndex",
    "Revision",
    "CopyLayout",
    "NumberSheets",
    "Make2D",
    "Print",
    "ExportPDF",
];
