# Custom mesh operations

Mesh work Curva does itself because its mesh libraries (manifold-rust, subdiv-kernels, quadrs) do not
do it yet (spec `docs/specs/mesh-and-subd.md` §3.4). Each row has a `// CUSTOM MESH OPERATION: <name>`
mark on the code that does it; a test (`custom_operations_match_their_list` in `curva-mesh`) fails if
a mark has no row or a row no mark.

**At each upgrade of a mesh library** (once per Curva release, spec §3.4): check each row against the
library's new version. Where the library now does the work as well (the row's tests pass on it),
switch to it, delete Curva's code and the row, and say so in the release notes. Then update
"Checked at".

| Operation | Code | Used by | The libraries today | Checked at |
|---|---|---|---|---|
| unify-normals | `curva-mesh/src/check.rs` (`Topology::orientation`) | `Check`, MeshRepair, UnifyMeshNormals | manifold-rust's `repair_orientation` turns whole closed shells, which Curva uses for that step; making the faces of a piece agree, and open meshes, are Curva's | manifold-rust 0.19.2 |
| cull-degenerate-faces | `curva-mesh/src/repair.rs` (`Mesh::without_degenerate_faces`) | MeshRepair, CullDegenerateMeshFaces | manifold-rust drops degenerate triangles only inside its own closed solids | manifold-rust 0.19.2 |
| cull-duplicate-faces | `curva-mesh/src/repair.rs` (`Mesh::without_duplicate_faces`) | MeshRepair | none | manifold-rust 0.19.2 |
| cull-unused-vertices | `curva-mesh/src/repair.rs` (`Mesh::without_unused_vertices`) | MeshRepair | none for Curva's meshes (polygons, data per corner) | manifold-rust 0.19.2 |
| weld-vertices | `curva-mesh/src/repair.rs` (`Mesh::welded`) | MeshRepair, Weld | `MeshGLP::merge` joins only the points on open edges of a triangle mesh, at its own tolerance, and does not take a distance | manifold-rust 0.19.2 |
| weld-by-angle | `curva-mesh/src/weld_angle.rs` (`Mesh::welded_by_angle`) | Weld | none for Curva's meshes (polygons, data per corner); `MeshGLP::merge` joins at a distance, not by the angle between faces | manifold-rust 0.19.2 |
| weld-picked-edges | `curva-mesh/src/weld_picked.rs` (`Mesh::with_edges_welded`) | WeldEdge, RemoveCrease (for meshes) | none for Curva's meshes (polygons, data per corner); `MeshGLP::merge` joins at a distance, not along picked edges | manifold-rust 0.19.2 |
| weld-picked-vertices | `curva-mesh/src/weld_picked.rs` (`Mesh::with_vertices_welded`) | WeldVertices | none for Curva's meshes (polygons, data per corner); `MeshGLP::merge` joins at a distance, not round picked points | manifold-rust 0.19.2 |
| rebuild-normals | `curva-mesh/src/repair.rs` (`Mesh::with_rebuilt_normals`) | MeshRepair, RebuildMeshNormals | manifold-rust works out normals only for its own smoothing, by angle, as extra properties | manifold-rust 0.19.2 |
| fill-holes | `curva-mesh/src/repair.rs` (`Mesh::with_holes_filled`), `curva-mesh/src/mesh_hole_fill.rs` (`Mesh::with_hole_filled`, `Mesh::hole_filling_mesh`) | MeshRepair, FillMeshHoles, FillMeshHole | none (manifold-rust only takes closed meshes); the triangles are spade's, as in mesh-polyline | manifold-rust 0.19.2, spade 2.15.1 |
| join-meshes | `curva-mesh/src/join.rs` (`Mesh::joined`) | Join (for meshes) | manifold-rust joins only by booleans, which weld and need closed triangle meshes; Rhino's Join keeps every point | manifold-rust 0.19.2 |
| explode-mesh | `curva-mesh/src/join.rs` (`Mesh::pieces`) | Explode (for meshes) | none for Curva's meshes (polygons, data per corner) | manifold-rust 0.19.2 |
| apply-mesh | `curva-mesh/src/mesh_apply.rs` (`Mesh::applied_to`) | ApplyMesh | none: no library wraps a mesh onto a surface by its texture coordinates | manifold-rust 0.19.2 |
| mesh-edge-runs | `curva-mesh/src/mesh_edge_runs.rs` (`Mesh::hole_boundary`, `Mesh::edge_run`) | DupMeshHoleBoundary, DupMeshEdge | none: no library follows a mesh's open or unwelded edges into polylines | none |
| mesh-edge-loops | `curva-mesh/src/edge_loops.rs` (`Mesh::edge_loop`, `SubD::edge_loop`) | Ctrl+Shift double-click on a mesh or SubD edge (#333) | none: no library walks a polygon mesh's edge loops or a SubD's crease chains | none |
| mesh-extract-part | `curva-mesh/src/mesh_extract_part.rs` (`Mesh::part_faces`) | `ExtractMeshPart` | none: a flood fill across welded edges is a few lines | none |
| mesh-extract-duplicate-faces | `curva-mesh/src/mesh_duplicate_faces.rs` (`Mesh::duplicate_copies_to_extract`, `Mesh::duplicate_faces_to_extract`) | ExtractDuplicateMeshFaces (`crates/curva-commands/src/commands/mesh/extract_duplicate_faces.rs`) | none: grouping faces by their corner places is a few lines | none |
| mesh-extract-non-manifold | `curva-mesh/src/mesh_extract_non_manifold.rs` (`Mesh::non_manifold_edge_faces`, `Mesh::crowded_edge_faces`) | ExtractNonManifoldMeshEdges (`crates/curva-commands/src/commands/mesh/extract_non_manifold.rs`) | none: the faces that use a non-manifold edge are a few lines over `Mesh::non_manifold_edges` | none |
| mesh-faces-by-aspect-ratio | `curva-mesh/src/mesh_faces_by_aspect_ratio.rs` (`Mesh::rhino_face_aspect_ratios`, `Mesh::faces_with_rhino_aspect_ratio_at_least`) | ExtractMeshFacesByAspectRatio | none: Rhino's ratio of a face is a few lines | none |
| mesh-faces-by-edge-length | `curva-mesh/src/mesh_faces_by_edge_length.rs` (`Mesh::face_edge_lengths`, `Mesh::faces_with_an_edge_at_most`, `Mesh::faces_with_an_edge_at_least`) | ExtractMeshFacesByEdgeLength (`crates/curva-commands/src/commands/mesh/extract_by_edge_length.rs`) | none: a face's edge lengths are a few lines | none |
| mesh-faces-by-area | `curva-mesh/src/mesh_faces_by_area.rs` (`Mesh::face_areas`, `Mesh::faces_with_area_between`) | ExtractMeshFacesByArea (`crates/curva-commands/src/commands/mesh/extract_by_area.rs`) | none: a face's area is a few lines | none |
| mesh-faces-by-draft-angle | `curva-mesh/src/mesh_faces_by_draft_angle.rs` (`Mesh::face_angles_from_camera`, `Mesh::faces_with_angle_from_camera_between`) | ExtractMeshFacesByDraftAngle | none: a face's angle from the camera is a few lines | none |
| mesh-extract-edges | `curva-mesh/src/mesh_extract_edges.rs` (`Mesh::extract_edges`) | `ExtractMeshEdges` (`curva-commands/src/commands/mesh/extract_edges.rs`) | none: the edge rules are a few lines over the places and face angles | none |
| mesh-from-lines | `curva-mesh/src/mesh_from_lines.rs` (`Mesh::from_line_loops`) | MeshFromLines | none: closed loops of three or four joined lines are a few lines | none |
| mesh-add-ngons | `curva-mesh/src/mesh_add_ngons.rs` (`Mesh::with_ngons_counted`) | AddNgonsToMesh | none: a seed-plane flood over shared edges, then each group's boundary loops: one loop becomes a polygon face; a ring (two or more loops) keeps its triangles, grouped with its outer and inner loops (`Mesh::ngon_groups`) | none |
| mesh-delete-ngons | `curva-mesh/src/mesh_delete_ngons.rs` (`Mesh::without_ngons`) | DeleteMeshNgons | none: a few lines over RebuildMesh's own split (`Mesh::without_large_faces`) | none |
| offset-mesh | `curva-mesh/src/mesh_offset.rs` (`Mesh::offset`) | OffsetMesh | none: no library offsets a polygon mesh along its vertex normals | manifold-rust 0.19.2 |
| offset-mesh-solid | `curva-mesh/src/mesh_offset.rs` (`Mesh::offset_solid`) | OffsetMesh (`Solid`) | none: manifold-rust has no offset or shell for meshes | manifold-rust 0.19.2 |
| unweld-by-angle | `curva-mesh/src/mesh_unweld_angle.rs` (`Mesh::unwelded_by_angle`) | Unweld | none for Curva's meshes (polygons, data per corner) | manifold-rust 0.19.2 |
| unweld-vertex | `curva-mesh/src/mesh_unweld_vertex.rs` (`Mesh::with_vertices_unwelded`) | UnweldVertex | none for Curva's meshes (polygons, data per corner) | manifold-rust 0.19.2 |
| split-disjoint-mesh | `curva-mesh/src/mesh_disjoint.rs` (`Mesh::disjoint_pieces`) | SplitDisjointMesh | none for Curva's meshes (polygons, data per corner) | manifold-rust 0.19.2 |
| connected-faces | `curva-mesh/src/mesh_connected.rs` (`Mesh::connected_faces`) | ExtractConnectedMeshFaces | none: no library spreads across a mesh's faces by the angle between them | manifold-rust 0.19.2 |
| face-set-border | `curva-mesh/src/mesh_connected.rs` (`Mesh::face_set_border`) | ExtractConnectedMeshFaces (`BorderOnly`) | none: no library follows the border of some of a mesh's faces into polylines | manifold-rust 0.19.2 |
| rebuild-mesh | `curva-mesh/src/mesh_rebuild.rs` (`Mesh::rebuilt_plain`) | RebuildMesh | none for Curva's meshes (polygons, data per corner) | manifold-rust 0.19.2 |
| mesh-polyline | `curva-mesh/src/mesh_polyline.rs` (`Mesh::from_polyline`) | MeshPolyline | spade makes the triangles; the order the points go in (Rhino's, so ties break as in Rhino), choosing those inside and sorting the points are Curva's | spade 2.15.1 |
| planar-mesh | `curva-mesh/src/mesh_planar.rs` (`Mesh::planar_from_polyline`) | PlanarMesh | the rectangle rule (four cells a side) is Curva's, measured in Rhino 8 on 13 December 2026 (squares, the 3 × 2 rectangle and strips 1 × 2 to 1 × 8 match; longer strips do not); the triangles on other outlines are MeshPolyline's fill (spade) | spade 2.15.1 |
| swap-mesh-edge | `curva-mesh/src/mesh_swap_edge.rs` (`Mesh::with_edge_swapped`) | SwapMeshEdge | none for Curva's meshes (polygons, data per corner) | manifold-rust 0.19.2 |
| collapse-mesh-edge | `curva-mesh/src/mesh_collapse_edge.rs` (`Mesh::with_edge_collapsed`) | CollapseMeshEdge | none for Curva's meshes (polygons, data per corner): manifold-rust collapses edges only inside its own simplify, on closed triangle meshes | manifold-rust 0.19.2 |
| split-mesh-edge | `curva-mesh/src/mesh_split_edge.rs` (`Mesh::with_edge_split`) | SplitMeshEdge | none for Curva's meshes (polygons, data per corner): no library splits a mesh edge at given points | manifold-rust 0.19.2 |
| collapse-mesh-vertex | `curva-mesh/src/mesh_collapse_vertex.rs` (`Mesh::with_vertex_collapsed`) | CollapseMeshVertex | none for Curva's meshes (polygons, data per corner): manifold-rust collapses edges only inside its own simplify, on closed triangle meshes, and does not choose Rhino's neighbour | manifold-rust 0.19.2 |
| collapse-mesh-face | `curva-mesh/src/mesh_collapse_face.rs` (`Mesh::with_face_collapsed`) | CollapseMeshFace | none for Curva's meshes (polygons, data per corner): manifold-rust collapses edges only inside its own simplify, on closed triangle meshes | manifold-rust 0.19.2 |
| collapse-mesh-faces-by-aspect-ratio | `curva-mesh/src/mesh_collapse_faces_by_aspect_ratio.rs` (`Mesh::with_faces_collapsed_by_aspect_ratio`) | CollapseMeshFacesByAspectRatio | none: an aspect-ratio test on each triangle and quad, from the last face to the first; a face that passes is closed up as `mesh_collapse_common.rs` describes, and when none is left there is no mesh (Rhino's measured results) | none |
| collapse-mesh-faces-by-edge-length | `curva-mesh/src/mesh_collapse_faces_by_edge_length.rs` (`Mesh::with_faces_collapsed_by_edge_length`) | CollapseMeshFacesByEdgeLength | none: a length test on each edge in the order of its point numbers; an edge that passes is collapsed onto one of its points, and faces left with fewer than three corners go (Rhino's measured rule; longer edges match it on about 7 meshes in 10) | none |
| collapse-mesh-faces-by-area | `curva-mesh/src/mesh_collapse_faces_by_area.rs` (`Mesh::with_faces_collapsed_by_area`) | CollapseMeshFacesByArea | none: a band test on each face's area, from the last face to the first; a face in the band is closed up as `mesh_collapse_common.rs` describes, and when none is left there is no mesh (Rhino's measured results) | none |
| mesh-patch | `curva-mesh/src/mesh_patch.rs` (`Mesh::patch_planar_boundary`) | MeshPatch | none for a planar outer boundary: ear clipping, then Lawson's flips to the Delaunay triangulation; inner curves, inner points, pullback and trimback not implemented | none |
| triangles-to-quads | `curva-mesh/src/convert.rs` (`Mesh::quadrangulated`) | QuadrangulateMesh | none | manifold-rust 0.19.2 |
| reduce-mesh | `curva-mesh/src/reduce.rs` (`Mesh::reduced`) | ReduceMesh | manifold-rust's `simplify` merges edges within a distance, on closed triangle meshes only, and takes no face count | manifold-rust 0.19.2 |
| subd-limit-fit | `curva-mesh/src/smooth.rs` (`SubD::fitted`) | SubDSphere, SubDTorus | subdiv-kernels' `InverseStencilMap` says which outputs a cage point moves, not where to put cage points so their limit points land on given places | subdiv-kernels 0.1.0 |
| subd-feature-patches | `curva-mesh/src/smooth.rs` (`SubD::bezier_patches`) | ToNURBS | subdiv-kernels gives exact bicubic patches only on regular quads; around star points, creases and borders it evaluates the surface but makes no patches | subdiv-kernels 0.1.0 |
| quad-remesh-onto-surface | `curva-mesh/src/quad_remesh.rs` (`onto_triangles`) | QuadRemesh | quadrs places its points by averaging and leaves them off a curved surface; Rhino's QuadRemesh leaves them on the original | quadrs 1.0.0 |
| quad-remesh-count | `curva-mesh/src/quad_remesh.rs` (`Mesh::quad_remeshed`) | QuadRemesh | quadrs' face count is rough (a fifth over is common, against the spec's 10%), so Curva runs it again with the request scaled, up to three tries | quadrs 1.0.0 |
| quad-remesh-hard-edges | `curva-mesh/src/quad_remesh.rs` (`onto_hard_edges`) | QuadRemesh (`DetectHardEdges`) | quadrs, with the `crease_angle` option Curva added to its copy, brings points within about a fifth of a quad of each hard edge; Rhino puts them exactly on, corners included | quadrs 1.0.0 |
| mesh-intersect | `curva-mesh/src/mesh_intersect.rs` (`intersect_meshes`), with `mesh_intersect_join.rs` and `mesh_overlap.rs` | MeshIntersect | none: manifold-rust joins and cuts closed solids, and gives no curves where meshes cross | manifold-rust 0.19.2 |
| mesh-split | `curva-mesh/src/mesh_split.rs` (`split_mesh`), with `mesh_split_cuts.rs`, `mesh_split_divide.rs` and `mesh_split_pieces.rs` | MeshSplit | spade divides each cut triangle along its cuts; finding the cuts, sharing points between faces and gathering the pieces are Curva's. manifold-rust cuts only closed solids by closed solids, into closed triangle meshes | spade 2.15.1, manifold-rust 0.19.2 |
| mesh-self-intersect | `curva-mesh/src/mesh_self_intersect.rs` (`Mesh::self_intersections`) | MeshSelfIntersect | manifold-rust says whether a mesh self-intersects (`has_self_intersections`) and tests one triangle pair (`robust::tri_tri::tri_tri_intersect`); it gives no list of cuts, so the pairing, the shared-edge rule and the chaining are Curva's | manifold-rust 0.19.2 |
| match-mesh-edges | `curva-mesh/src/mesh_match_edges.rs` (`Mesh::with_edges_matched_across`) | MatchMeshEdge | none found in the libraries Curva uses; rachet is not done (see the module notes) | none |
| split-mesh-with-curve | `curva-mesh/src/mesh_split_curve.rs` (`Mesh::split_with_polyline`) | SplitMeshWithCurve | the split of each quad along its shorter diagonal (the first to third corner when equal) before the cut is as Rhino measured on 13 December 2026; the crossings, the cut of each face, the triangles (ear clipping) and the grouping into pieces are Curva's; Rhino moves a cut's ends that lie outside the mesh to the nearest boundary point, which Curva does too (cases B, D and E, 13 December 2026) | none (no library) |

## Patched copies of libraries

A library Curva carries as a copy with a fix, because the released version gets something wrong
that Curva needs. The fix is offered to the library's author, and **when a release has it, Curva
goes back to the release and deletes its copy** (owner's decision 0036). Check each row at every
mesh library upgrade, like the operations above.

| Library | Copy | The fix | Offered | Go back when | Checked at |
|---|---|---|---|---|---|
| quadrs 1.0.0 | `crates/curva-mesh/vendor/quadrs` | ordered maps in four places (`graph.rs`, `extract.rs`, `hierarchy.rs`), and its seven sines, arc tangents and exponentials worked out by the `libm` crate, so the same mesh and seed give the same quads on every run and every system; and a `crease_angle` option that holds hard edges like borders (`boundary.rs`, `api.rs`) | [vidstige/quadrs#1](https://github.com/vidstige/quadrs/issues/1) | a quadrs release passes `the_same_seed_gives_the_same_quads` on every system and has a hard-edge option; steps in #349 (the hard-edge option is not offered to the author yet) | quadrs 1.0.0, 18 November 2026 |
