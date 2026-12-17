//! Mesh commands and the meshing they share (the mesh stream's folder, `AGENTS.md`).

pub(crate) mod add_ngons;
pub(crate) mod apply;
pub(crate) mod boolean;
pub(crate) mod check;
pub(crate) mod collapse_by_area;
pub(crate) mod collapse_by_aspect_ratio;
pub(crate) mod collapse_by_edge_length;
pub(crate) mod collapse_edge;
pub(crate) mod collapse_face;
pub(crate) mod collapse_vertex;
pub(crate) mod delete_ngons;
pub(crate) mod dup_edges;
pub(crate) mod ellipsoid;
pub(crate) mod extract_by_area;
pub(crate) mod extract_by_aspect_ratio;
pub(crate) mod extract_by_draft_angle;
pub(crate) mod extract_by_edge_length;
pub(crate) mod extract_connected;
pub(crate) mod extract_duplicate_faces;
pub(crate) mod extract_edges;
pub(crate) mod extract_non_manifold;
pub(crate) mod extract_part;
pub(crate) mod faces;
pub(crate) mod fill_hole;
pub(crate) mod from_lines;
pub(crate) mod intersect;
pub(crate) mod match_mesh_edge;
pub(crate) mod mesh_command;
pub mod meshing;
pub(crate) mod offset;
pub(crate) mod outline;
pub(crate) mod patch;
pub(crate) mod planar;
pub(crate) mod polyline;
pub(crate) mod primitives;
pub(crate) mod quad_remesh;
pub(crate) mod rebuild;
pub(crate) mod self_intersect;
pub(crate) mod split;
pub(crate) mod split_curve;
pub(crate) mod split_disjoint;
pub(crate) mod split_edge;
pub(crate) mod swap_edge;
pub(crate) mod unweld;
pub(crate) mod unweld_vertex;
pub(crate) mod weld;
pub(crate) mod weld_vertices;

pub(crate) use add_ngons::AddNgonsToMesh;
pub(crate) use apply::ApplyMesh;
pub(crate) use boolean::{
    MeshBooleanDifference, MeshBooleanIntersection, MeshBooleanSplit, MeshBooleanUnion,
};
pub(crate) use check::{
    Check, CullDegenerateMeshFaces, FillMeshHoles, MeshRepair, RebuildMeshNormals, UnifyMeshNormals,
};
pub(crate) use collapse_by_area::CollapseMeshFacesByArea;
pub(crate) use collapse_by_aspect_ratio::CollapseMeshFacesByAspectRatio;
pub(crate) use collapse_by_edge_length::CollapseMeshFacesByEdgeLength;
pub(crate) use collapse_edge::CollapseMeshEdge;
pub(crate) use collapse_face::CollapseMeshFace;
pub(crate) use collapse_vertex::CollapseMeshVertex;
pub(crate) use delete_ngons::DeleteMeshNgons;
pub(crate) use dup_edges::{DupMeshEdge, DupMeshHoleBoundary};
pub(crate) use ellipsoid::{MeshEllipsoid, MeshTruncatedCone};
pub(crate) use extract_by_area::ExtractMeshFacesByArea;
pub(crate) use extract_by_aspect_ratio::ExtractMeshFacesByAspectRatio;
pub(crate) use extract_by_draft_angle::ExtractMeshFacesByDraftAngle;
pub(crate) use extract_by_edge_length::ExtractMeshFacesByEdgeLength;
pub(crate) use extract_connected::ExtractConnectedMeshFaces;
pub(crate) use extract_duplicate_faces::ExtractDuplicateMeshFaces;
pub(crate) use extract_edges::ExtractMeshEdges;
pub(crate) use extract_non_manifold::ExtractNonManifoldMeshEdges;
pub(crate) use extract_part::ExtractMeshPart;
pub(crate) use faces::{
    ExtractMeshFaces, MeshToNurb, QuadrangulateMesh, ReduceMesh, TriangulateMesh,
};
pub(crate) use fill_hole::FillMeshHole;
pub(crate) use from_lines::MeshFromLines;
pub(crate) use intersect::MeshIntersect;
pub(crate) use match_mesh_edge::MatchMeshEdge;
pub(crate) use mesh_command::MeshCommand;
pub(crate) use offset::OffsetMesh;
pub(crate) use outline::MeshOutline;
pub(crate) use patch::MeshPatch;
pub(crate) use planar::PlanarMesh;
pub(crate) use polyline::MeshPolyline;
pub(crate) use primitives::{MeshBox, MeshCone, MeshCylinder, MeshPlane, MeshSphere, MeshTorus};
pub(crate) use quad_remesh::QuadRemesh;
pub(crate) use rebuild::RebuildMesh;
pub(crate) use self_intersect::MeshSelfIntersect;
pub(crate) use split::MeshSplit;
pub(crate) use split_curve::SplitMeshWithCurve;
pub(crate) use split_disjoint::SplitDisjointMesh;
pub(crate) use split_edge::SplitMeshEdge;
pub(crate) use swap_edge::SwapMeshEdge;
pub(crate) use unweld::Unweld;
pub(crate) use unweld_vertex::UnweldVertex;
pub(crate) use weld::Weld;
pub(crate) use weld_vertices::WeldVertices;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    recipe!("Mesh", [], true, MeshCommand),
    recipe!("MeshBox", [], true, MeshBox),
    recipe!("MeshPlane", [], true, MeshPlane),
    recipe!("MeshSphere", [], true, MeshSphere),
    recipe!("MeshCylinder", [], true, MeshCylinder),
    recipe!("MeshCone", [], true, MeshCone),
    recipe!("MeshTruncatedCone", [], true, MeshTruncatedCone),
    recipe!("MeshEllipsoid", [], true, MeshEllipsoid),
    recipe!("MeshTorus", [], true, MeshTorus),
    recipe!("Check", [], true, Check),
    recipe!("MeshRepair", [], true, MeshRepair),
    recipe!("UnifyMeshNormals", [], true, UnifyMeshNormals),
    recipe!("FillMeshHoles", [], true, FillMeshHoles),
    recipe!("FillMeshHole", [], true, FillMeshHole),
    recipe!("CullDegenerateMeshFaces", [], true, CullDegenerateMeshFaces),
    recipe!("RebuildMeshNormals", [], true, RebuildMeshNormals),
    recipe!("ReduceMesh", [], true, ReduceMesh),
    recipe!("TriangulateMesh", [], true, TriangulateMesh),
    recipe!("QuadrangulateMesh", [], true, QuadrangulateMesh),
    recipe!("ExtractMeshFaces", [], true, ExtractMeshFaces),
    recipe!("ExtractMeshPart", [], true, ExtractMeshPart),
    recipe!(
        "ExtractConnectedMeshFaces",
        [],
        true,
        ExtractConnectedMeshFaces
    ),
    recipe!("ExtractMeshFacesByArea", [], true, ExtractMeshFacesByArea),
    recipe!(
        "ExtractMeshFacesByAspectRatio",
        [],
        true,
        ExtractMeshFacesByAspectRatio
    ),
    recipe!(
        "ExtractMeshFacesByDraftAngle",
        [],
        true,
        ExtractMeshFacesByDraftAngle
    ),
    recipe!(
        "ExtractMeshFacesByEdgeLength",
        [],
        true,
        ExtractMeshFacesByEdgeLength
    ),
    recipe!(
        "ExtractDuplicateMeshFaces",
        [],
        true,
        ExtractDuplicateMeshFaces
    ),
    recipe!("ExtractMeshEdges", [], true, ExtractMeshEdges),
    recipe!(
        "ExtractNonManifoldMeshEdges",
        [],
        true,
        ExtractNonManifoldMeshEdges
    ),
    recipe!("MeshToNURB", [], true, MeshToNurb),
    recipe!("MeshBooleanUnion", [], true, MeshBooleanUnion),
    recipe!("MeshBooleanDifference", [], true, MeshBooleanDifference),
    recipe!("MeshBooleanIntersection", [], true, MeshBooleanIntersection),
    recipe!("MeshBooleanSplit", [], true, MeshBooleanSplit),
    recipe!("MeshIntersect", [], true, MeshIntersect),
    recipe!("MeshSelfIntersect", [], true, MeshSelfIntersect),
    recipe!("MeshSplit", [], true, MeshSplit),
    recipe!("SplitMeshWithCurve", [], true, SplitMeshWithCurve),
    recipe!("QuadRemesh", [], true, QuadRemesh),
    recipe!("ApplyMesh", [], true, ApplyMesh),
    recipe!("OffsetMesh", [], true, OffsetMesh),
    recipe!("Unweld", [], true, Unweld),
    recipe!("Weld", [], true, Weld),
    recipe!("WeldVertices", [], true, WeldVertices),
    recipe!("SplitDisjointMesh", [], true, SplitDisjointMesh),
    recipe!("RebuildMesh", [], true, RebuildMesh),
    recipe!("AddNgonsToMesh", [], true, AddNgonsToMesh),
    recipe!("DeleteMeshNgons", [], true, DeleteMeshNgons),
    recipe!("MeshPolyline", [], true, MeshPolyline),
    recipe!("MeshFromLines", [], true, MeshFromLines),
    recipe!("PlanarMesh", [], true, PlanarMesh),
    recipe!("MeshPatch", [], true, MeshPatch),
    recipe!("DupMeshEdge", [], true, DupMeshEdge),
    recipe!("DupMeshHoleBoundary", [], true, DupMeshHoleBoundary),
    recipe!("SwapMeshEdge", [], true, SwapMeshEdge),
    recipe!("CollapseMeshEdge", [], true, CollapseMeshEdge),
    recipe!("SplitMeshEdge", [], true, SplitMeshEdge),
    recipe!("MatchMeshEdge", [], true, MatchMeshEdge),
    recipe!("CollapseMeshVertex", [], true, CollapseMeshVertex),
    recipe!("CollapseMeshFace", [], true, CollapseMeshFace),
    recipe!("CollapseMeshFacesByArea", [], true, CollapseMeshFacesByArea),
    recipe!(
        "CollapseMeshFacesByAspectRatio",
        [],
        true,
        CollapseMeshFacesByAspectRatio
    ),
    recipe!(
        "CollapseMeshFacesByEdgeLength",
        [],
        true,
        CollapseMeshFacesByEdgeLength
    ),
    recipe!("UnweldVertex", [], true, UnweldVertex),
    recipe!("MeshOutline", [], true, MeshOutline),
];

/// The buttons of the Mesh tab, in order (spec `docs/specs/command-groups.md` §2).
pub(crate) const TAB: &[&str] = &[
    "Mesh",
    "MeshBox",
    "MeshSphere",
    "MeshCylinder",
    "MeshCone",
    "MeshTruncatedCone",
    "MeshEllipsoid",
    "MeshTorus",
    "MeshPlane",
    "MeshPolyline",
    "MeshFromLines",
    "PlanarMesh",
    "MeshPatch",
    "ReduceMesh",
    "TriangulateMesh",
    "QuadrangulateMesh",
    "QuadRemesh",
    "ApplyMesh",
    "OffsetMesh",
    "DupMeshEdge",
    "DupMeshHoleBoundary",
    "ExtractMeshFaces",
    "ExtractMeshPart",
    "ExtractConnectedMeshFaces",
    "ExtractMeshFacesByArea",
    "ExtractMeshFacesByAspectRatio",
    "ExtractMeshFacesByDraftAngle",
    "ExtractMeshFacesByEdgeLength",
    "ExtractDuplicateMeshFaces",
    "ExtractMeshEdges",
    "ExtractNonManifoldMeshEdges",
    "SplitDisjointMesh",
    "SwapMeshEdge",
    "CollapseMeshEdge",
    "SplitMeshEdge",
    "MatchMeshEdge",
    "CollapseMeshVertex",
    "CollapseMeshFace",
    "CollapseMeshFacesByArea",
    "CollapseMeshFacesByAspectRatio",
    "CollapseMeshFacesByEdgeLength",
    "UnweldVertex",
    "MeshBooleanUnion",
    "MeshBooleanDifference",
    "MeshBooleanIntersection",
    "MeshBooleanSplit",
    "MeshIntersect",
    "MeshSelfIntersect",
    "MeshSplit",
    "MeshOutline",
    "SplitMeshWithCurve",
    "Check",
    "MeshRepair",
    "FillMeshHoles",
    "FillMeshHole",
    "RebuildMesh",
    "AddNgonsToMesh",
    "DeleteMeshNgons",
    "Unweld",
    "Weld",
    "WeldVertices",
    "UnifyMeshNormals",
    "RebuildMeshNormals",
    "CullDegenerateMeshFaces",
    "MeshToNURB",
];
