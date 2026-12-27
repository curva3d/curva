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
| Delete on a face | **fixed**, refuses with a reason | `edit/delete.rs`: with only parts picked, Delete used to ask for whole objects and never removed a face. It now says why. Removing a face needs `needs solidcore`. |
| Delete on a hole's faces | needs solidcore | Same as above. |
| Extruding a face with Ctrl on the gumball | needs app | `ExtrudeFace` exists (`nurbs/solids`); the gumball path not read. |
| MoveFace | exists | `nurbs/solids`, moves the picked face and the solid follows (test `a_picked_face_moves_and_the_solid_follows`). |
| MoveEdge | **missing** | Not registered. Needs solidcore (edge move with neighbour faces). |
| MoveHole | **missing** | Not registered. Needs solidcore. |
| MoveFace/MoveEdge/MoveHole with a preselected part | MoveFace only | `doc.has_picked_parts()` in the transform path. |
| PointsOn for curves | exists, right | `nurbs/points/points_on.rs`; a point-less object is refused with a reason (`error.no_points`). |
| PointsOn for surfaces, meshes, SubD | exists, needs app | Shown by `points_on`; not traced per kind. |
| PointsOn: several points, Shift for more, Escape to leave | needs app | PointsOn is one step (selects nothing and ends); the multi-pick is in the viewport code, not traced. |
| SelU, SelV | **missing** | Not registered. Needs an isocurve selection on surfaces (kernel or solidcore). |
| SelNaked | **missing** | Not registered. Needs boundary-edge topology; solidcore likely has it. |
| Similar: SelFace, SelEdge, SelVertex | **missing** | No such commands; picking parts is the way to choose them today. |
| Editing one element of a group | needs app | Group edit not traced. |
| Editing one element of a mesh | exists | Mesh part commands (`mesh/`), open PRs 1647 and 1574 touch the same code. |
| Undo after each | partly | Part moves are tested for their effect; undo of the new refusal is none (nothing changes). |

## Changed on this branch

- `edit/delete.rs`: Delete with only faces, edges or points picked now refuses with
  `error.delete_parts` instead of asking for whole objects. Test
  `a_picked_face_is_not_deleted_with_its_whole_object`.

## Needs solidcore or the running app

- Delete of a face or a hole's faces, MoveEdge, MoveHole, SelU, SelV: solidcore operations.
- SelNaked: check whether solidcore has boundary edges before building it.
- Highlight, multi-pick with Shift and Escape, box picks of parts, Ctrl gumball extrude, group and
  mesh element editing: must be checked in the running app.

## Overlap with open PRs (not touched)

- 1647 `mesh/pick-face-range`, 1574 `mesh-1360-one-part`: mesh part picking.
- 1461 `check/slab-handles`: slab edges and corners.
- 1496 `1349-stretched-edges`: `Body::edge_curves`.
- 1408 `claude/detail-select-handles`: detail frames.
- Branches `check/gumball-gaps` (1eae0118) and `check/annotation-grips` (6dfccb22): not merged here.
