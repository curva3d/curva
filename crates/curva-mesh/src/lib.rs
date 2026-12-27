//! Curva's mesh and SubD objects (spec `docs/specs/mesh-and-subd.md`).
//!
//! This crate is the mesh stream's: it holds Curva's own polygon mesh and SubD cage, and it is the
//! only place that calls the outside mesh libraries (manifold-rust, subdiv-kernels, quadrs), so an
//! upgrade or a swap touches nothing else (decision 0032).

mod body_grid;
mod body_quads;
pub mod boolean;
mod box_tree;
mod check;
mod convert;
mod edge_loops;
mod ellipsoid;
mod fill;
mod from_body;
mod insert_edge;
mod insert_point;
mod join;
mod measure;
mod mesh;
mod mesh_add_ngons;
mod mesh_apply;
mod mesh_bevel;
mod mesh_collapse_common;
mod mesh_collapse_edge;
mod mesh_collapse_face;
mod mesh_collapse_faces_by_area;
mod mesh_collapse_faces_by_aspect_ratio;
mod mesh_collapse_faces_by_edge_length;
mod mesh_collapse_vertex;
mod mesh_connected;
mod mesh_delete_ngons;
mod mesh_disjoint;
mod mesh_duplicate_faces;
mod mesh_edge_runs;
mod mesh_extract_edges;
mod mesh_extract_non_manifold;
mod mesh_extract_part;
mod mesh_extrude;
mod mesh_faces_by_area;
mod mesh_faces_by_aspect_ratio;
mod mesh_faces_by_draft_angle;
mod mesh_faces_by_edge_length;
mod mesh_from_lines;
mod mesh_hole_fill;
mod mesh_intersect;
mod mesh_intersect_join;
mod mesh_match_edges;
mod mesh_ngon_groups;
mod mesh_offset;
mod mesh_outline;
mod mesh_overlap;
mod mesh_patch;
mod mesh_planar;
mod mesh_polyline;
mod mesh_rebuild;
mod mesh_self_intersect;
mod mesh_split;
mod mesh_split_curve;
mod mesh_split_cuts;
mod mesh_split_divide;
mod mesh_split_edge;
mod mesh_split_pieces;
mod mesh_swap_edge;
mod mesh_unweld;
mod mesh_unweld_angle;
mod mesh_unweld_vertex;
mod nurbs;
mod pack;
mod primitives;
mod quad_remesh;
mod quad_symmetry;
mod reduce;
mod repair;
mod rhino_points;
mod settings;
mod smooth;
mod subd;
mod subd_bevel;
mod subd_bevel_creases;
mod subd_bridge;
mod subd_edit;
mod subd_from_body;
mod subd_loft;
mod subd_merge;
mod subd_offset;
mod subd_parts;
mod subd_pipe;
mod subd_pipe_curve;
mod subd_pipe_net;
mod subd_pipe_node;
mod subd_primitives;
mod surface_grid;
mod to_nurbs;
mod to_subd;
mod transform;
mod triangulate;
mod truncated_cone;
mod weld_angle;
mod weld_picked;

pub use check::MeshCheck;
pub use curva_kernel::Point;
pub use edge_loops::EdgeLoop;
pub use from_body::density_tolerances;
pub use insert_edge::{InsertAmount, InsertSide};
pub use mesh::{Attribute, Mesh, MeshError};
pub use mesh_collapse_edge::CollapseRefusal;
pub use mesh_extract_edges::{EdgeChain, EdgeRule};
pub use mesh_intersect::{CoplanarFaces, MeshIntersections, intersect_meshes};
pub use mesh_ngon_groups::{NgonGroup, boundary_loops};
pub use mesh_offset::OffsetDirection;
pub use mesh_outline::OutlineLoop;
pub use mesh_split::{SplitOptions, split_mesh};
pub use mesh_split_curve::SplitCurveError;
pub use mesh_split_edge::SplitRefusal;
pub use nurbs::MeshToNurbOptions;
pub use primitives::{Frame, SphereStyle};
pub use quad_remesh::{HARD_EDGE_ANGLE, QuadRemeshError, QuadRemeshOptions, QuadTarget};
pub use rhino_points::RhinoPoints;
pub use settings::{DEFAULT_SUBD_LEVEL, MOST_SUBD_LEVEL, MeshPreset, MeshSettings};
pub use smooth::{LiveSurface, MAX_LEVELS, Patch, SmoothError};
pub use subd::{Sharpness, SubD, SubDDisplay, VertexTag};
pub use subd_bevel::BevelAmount;
pub use subd_edit::{FillStyle, StitchAt};
pub use subd_loft::loft_ring;
pub use subd_pipe::PipeOptions;
pub use subd_pipe_curve::pipe_corners;
pub use to_nurbs::ToNurbsError;
pub use to_subd::ToSubdOptions;
pub use triangulate::Triangles;
pub use triangulate::polygon_triangles;

#[cfg(test)]
mod tests {
    /// Every `CUSTOM MESH OPERATION` mark in this crate has a row in
    /// `docs/mesh/custom-operations.md`, and every row a mark (spec `mesh-and-subd.md` §3.4).
    #[test]
    fn custom_operations_match_their_list() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let list =
            std::fs::read_to_string(root.join("../../docs/mesh/custom-operations.md")).unwrap();
        let rows: std::collections::BTreeSet<String> = list
            .lines()
            .skip_while(|line| !line.starts_with("| Operation"))
            .skip(2)
            .take_while(|line| line.starts_with("| "))
            .map(|line| line.split('|').nth(1).unwrap().trim().to_owned())
            .collect();
        let mut marks = std::collections::BTreeSet::new();
        let mut files = Vec::new();
        let mut folders = vec![root.join("src")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    files.push(path);
                }
            }
        }
        for path in files {
            let text = std::fs::read_to_string(path).unwrap();
            for line in text.lines() {
                if let Some(name) = line.trim().strip_prefix("// CUSTOM MESH OPERATION: ") {
                    marks.insert(name.trim().to_owned());
                }
            }
        }
        assert_eq!(marks, rows, "marks in the code and rows in the list differ");
    }
}
