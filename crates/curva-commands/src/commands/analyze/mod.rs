//! The Analyze tab's commands.

pub(crate) mod angle;
pub(crate) mod area;
pub(crate) mod area_centroid;
pub(crate) mod audit;
pub(crate) mod bounding_box;
pub(crate) mod contour;
pub(crate) mod count;
pub(crate) mod curvature_graph;
pub(crate) mod diameter;
pub(crate) mod dir;
pub(crate) mod distance;
pub(crate) mod draft_analysis;
pub(crate) mod evaluate_pt;
pub(crate) mod intersect;
pub(crate) mod intersect_two_sets;
pub(crate) mod length;
pub(crate) mod list;
mod mesh_centre;
pub(crate) mod plan;
pub(crate) mod radius;
pub(crate) mod section;
pub(crate) mod show_edges;
pub(crate) mod silhouette;
mod support;
pub(crate) mod volume_centroid;
pub(crate) mod what;
pub(crate) mod zebra;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    listed!("Dir", [], true, true, dir::Dir),
    listed!(
        "BoundingBox",
        ["bb"],
        true,
        false,
        bounding_box::BoundingBox
    ),
    listed!("Distance", ["dist"], true, false, distance::Distance),
    listed!("Length", ["len"], true, false, length::Length),
    listed!("List", [], false, false, list::List),
    listed!("Area", [], true, false, area::Area),
    recipe!("Angle", [], true, angle::Angle),
    recipe!("EvaluatePt", [], true, evaluate_pt::EvaluatePt),
    recipe!("Radius", [], true, radius::Radius),
    recipe!("Diameter", [], true, diameter::Diameter),
    recipe!("What", [], true, what::What),
    recipe!("AreaCentroid", [], true, area_centroid::AreaCentroid),
    recipe!("VolumeCentroid", [], true, volume_centroid::VolumeCentroid),
    recipe!("ShowEdges", [], true, show_edges::ShowEdges),
    recipe!("Plan", [], false, plan::Plan),
    listed!("Zebra", [], false, false, zebra::Zebra),
    listed!("Count", [], false, false, count::Count),
    listed!("Audit", [], false, false, audit::Audit),
    listed!(
        "DraftAnalysis",
        [],
        false,
        false,
        draft_analysis::DraftAnalysis
    ),
    recipe!("Section", [], true, section::Section),
    recipe!("Contour", [], true, contour::Contour),
    recipe!("Intersect", [], true, intersect::Intersect),
    recipe!(
        "IntersectTwoSets",
        [],
        true,
        intersect_two_sets::IntersectTwoSets
    ),
    recipe!("CurvatureGraph", [], true, curvature_graph::CurvatureGraph),
    recipe!("Silhouette", [], true, silhouette::Silhouette),
];

/// The buttons of the Analyze tab, in order (spec `docs/specs/command-groups.md` §2).
pub(crate) const TAB: &[&str] = &[
    "Distance",
    "Length",
    "List",
    "Area",
    "Volume",
    "Angle",
    "Radius",
    "Diameter",
    "EvaluatePt",
    "What",
    "BoundingBox",
    "AreaCentroid",
    "VolumeCentroid",
    "ShowEdges",
    "CurvatureGraph",
    "Section",
    "Contour",
    "ClippingPlane",
    "EnableClippingPlane",
    "DisableClippingPlane",
    "SectionStyle",
    "Intersect",
    "IntersectTwoSets",
    "Silhouette",
    "Clash",
    "ClashNext",
    "ClashPrevious",
    "Count",
    "Audit",
    "Plan",
];
