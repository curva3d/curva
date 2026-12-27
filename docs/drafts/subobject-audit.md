# Sub-object picking and editing: audit (check/subobject-daily, from main)

Read from the code, not run. Nothing here has been compiled or tried in the running app.
Status words: **exists** (command or pick is there), **right** (the code does what Rhino does, as far
as read), **says why** (a refusal gives a reason), **needs solidcore** (the kernel op is missing),
**needs app** (only the running app can show it).

| Expectation | Status | Notes |
|---|---|---|
| Ctrl+Shift click on a face, edge or vertex of a solid | exists, needs app | `mouse.rs` (Ctrl+Shift = parts; `part_picking.rs`), `doc.face_selection`, `edge_selection`, `corner_selection`. |
| Several at once, with boxes | needs app | Box selection of parts: not read in this pass. |
| Highlight what will be picked | needs app | Viewport hover code not read. |
| Gumball on a face, an edge or a vertex | exists, needs app | `grips.rs` uses the face and edge selections; `has_picked_parts` routes transforms to parts. |
| Delete on a face | **done** on check/subobject-daily-2 | Takes the picked faces off in one undo step, as ExtractSrf does without keeping the piece; the last face removes the object; the result says the solid is now open. Bodies only. |
| Delete on a hole's faces | exists in the same step | A hole is faces of the solid; it works as any face. Not tested on a real hole in the running app. |
| Extruding a face with Ctrl on the gumball | needs app | `ExtrudeFace` exists (`nurbs/solids`); the gumball path not read. |
| MoveFace | exists | `nurbs/solids`, moves the picked face and the solid follows (test `a_picked_face_moves_and_the_solid_follows`). |
| MoveEdge | **missing** | Not registered. Needs solidcore (edge move with neighbour faces). |
| MoveHole | **missing** | Not registered. Needs solidcore. |
| MoveFace/MoveEdge/MoveHole with a preselected part | MoveFace only | `doc.has_picked_parts()` in the transform path. |
| PointsOn for curves | exists, right | `nurbs/points/points_on.rs`; a point-less object is refused with a reason (`error.no_points`). |
| PointsOn for surfaces, meshes, SubD | exists, needs app | Shown by `points_on`; not traced per kind. |
| PointsOn: several points, Shift for more, Escape to leave | needs app | PointsOn is one step (selects nothing and ends); the multi-pick is in the viewport code, not traced. |
| SelU, SelV | **not done** | Needs the control-point grid of a surface with row and column indices; the kernel exposes control points only as a flat list. Needs solidcore or a kernel grid accessor. |
| SelNaked | **done** on check/subobject-daily-2 | Selects open objects: a body with an edge only one face uses (`Body::naked_edges`). Test: a cube with a face taken off. |
| Similar: SelFace, SelEdge, SelVertex | **missing** | No such commands; picking parts is the way to choose them today. |
| Editing one element of a group | needs app | Group edit not traced. |
| Editing one element of a mesh | exists | Mesh part commands (`mesh/`), open PRs 1647 and 1574 touch the same code. |
| Undo after each | partly | Part moves are tested for their effect; undo of the new refusal is none (nothing changes). |

## Changed on this branch

- `edit/delete.rs`: when only edges, corners or points are picked, Delete refuses with
  `error.delete_parts` instead of asking for whole objects.
- `edit/delete.rs`: Delete with picked faces takes them off in one undo step (ExtractSrf without the
  piece). Last face removes the object. An open result says so. Tests in the same file.
- `select/sel_naked.rs`: SelNaked selects open bodies (an edge with one face). Test with a face taken off a cube.

## Needs solidcore or the running app

- MoveEdge, MoveHole, SelU, SelV: solidcore operations. MoveHole needs a flat face rebuilt with moved inner loops; no existing function does that. Add to the solidcore draft with MoveEdge.
- Mesh and SubD face delete: not done; the mesh has `split_off` but mesh face picks are a different selection, so it needs its own step.
- Highlight, multi-pick with Shift and Escape, box picks of parts, Ctrl gumball extrude, group and
  mesh element editing: must be checked in the running app.

## Overlap with open PRs (not touched)

- 1647 `mesh/pick-face-range`, 1574 `mesh-1360-one-part`: mesh part picking.
- 1461 `check/slab-handles`: slab edges and corners.
- 1496 `1349-stretched-edges`: `Body::edge_curves`.
- 1408 `claude/detail-select-handles`: detail frames.
- Branches `check/gumball-gaps` (1eae0118) and `check/annotation-grips` (6dfccb22): not merged here.
