# Object kinds and their handles

Survey of which handles each object kind has, and where. "main" is on `main`; a branch name
is on that branch, not yet merged; "—" means nothing was found. This is a survey of file names
and handle modules, not a test result. Keep it current as branches merge.

| Kind | Path points | Value grips | On-view dimensions (clickable) | Flip | Plan | 3D |
|---|---|---|---|---|---|---|
| Wall | main (corners in `wall_edit`) | height on `check/detail-grips-eight`, `check/grips-tidy` (`wall_handles`) | main (`wall_dimensions`, `size_dimensions`) | wall arrows on those branches | main | main |
| Slab | main (corners in `slab_edit`) | — | main (`size_dimensions`) | — | main | main |
| Roof | `check/roof-grips-2` | slope `check/roof-grips-2` | — | — | main | main |
| Column | `check/columns-*`, not checked in detail | — | — | — | main | main |
| Beam | — | — | — | — | main | main |
| Stair | `check/stair-railing-grips` | height, width `check/stair-railing-grips` | — | — | main | main |
| Railing | `check/stair-railing-grips` | height `check/stair-railing-grips` | — | — | main | main |
| Curtain wall | `check/curtain-grips-2` | height `check/curtain-grips-2` | — | — | main | main |
| Door | `check/opening-drag` (slide only) | sill via numbers on main | main (`opening_dimensions`) | `check/opening-drag` (hinge and swing) | main | main |
| Window | — | sill `window_sill_head` (branches) | main (`opening_dimensions`) | `check/opening-drag` | main | main |
| Opening (niche) | — | — | on `check/opening-1-command` | — | branch | branch |
| Space | `check/space-points` | — | — | — | main | main |
| Section line | `check/section-line-grips` | depth `check/section-line-grips` | — | — | main | main |
| Guide | guide ties `check/guide-ties` | — | — | — | main | main |
| Furniture | `check/furniture-grips` | `check/furniture-grips` | — | — | main | main |

## Notes for columns and beams

- A column stores its section (`width`, `depth`, in metres) and its roll; its height is not a
  stored value on the member. It comes from its level, so a height grip needs a decision first.
- A beam is a path of two points (`PATH`), from its first point to its second. Its ends can use
  the points mover once `is_path_object` in `curva-document/src/grips.rs` accepts `IfcBeam`.
- Columns and beams are on `check/members-placing`, not on `main`.

## Drag preview

- While a value grip or the turn is dragged, its value shows beside the pointer (in its label and
  unit). This is in place.
- The object's new outline during a drag is not drawn yet. #1651 holds a preview after an edit
  commits, so plans don't jump back; that is not a live drag outline. A live outline (rebuilding
  the object at each pointer move) is the expected end state, but it needs timing on a machine
  that compiles: the cloud thread measures one object's rebuild, and it is added only if that
  stays under a frame or two.

## Gesture check (code read, not run)

Each gesture by kind: **main** (on `main`), a branch name (on that branch, not merged), or
**missing**. Read from the code, not from notes. "Not checked" means the branch was not read.

| Kind | Points / corners | Value grips | Dimension on view | Flip | Plan and 3D |
|---|---|---|---|---|---|
| Wall | main (`wall_edit`) | height `object-handles-2` (`WALL_HEIGHT`) | main (`wall_dimensions`, `size_dimensions`) | arrows on `detail-grips-eight`, `grips-tidy` | main |
| Slab | main (`slab_edit`, corners) | thickness missing | main (`size_dimensions`) | missing | main |
| Roof | `roof-grips-2` (outline, corners refuse unbuildable moves) | slope `roof-grips-2` | missing | missing | main |
| Column | `object-handles-2` (base moves whole column, top none) | turn, height, width, depth `object-handles-2` | readout only while dragging | missing | main |
| Beam | `object-handles-2` (both ends) | missing | readout only while dragging | missing | main |
| Stair | `stair-railing-grips` | height, width `stair-railing-grips` | missing | missing | main |
| Railing | `stair-railing-grips` | height `stair-railing-grips` | missing | missing | main |
| Curtain wall | `curtain-grips-2` | height `curtain-grips-2` | missing | missing | main |
| Door | missing (no path; host point only) | height `object-handles-3` | main (`opening_dimensions`) | hinge, swing `object-handles-3` | main |
| Window | missing (host point only) | sill, top `object-handles-3` | main (`opening_dimensions`) | hinge, swing `object-handles-3` | main |
| Door/window width, both sides | missing (needs doc-aware handles) | missing | main (`opening_dimensions`) | n/a | main |
| Door/window slide along wall | `object-handles-3` (`opening_grips`, own module) | n/a | main (`opening_dimensions`) | n/a | main |
| Room | label grip main (`points_of`, text origin); corners need PointsOn | n/a | main | n/a | main |
| Room edge-middle and corner grips shown on selection | missing | n/a | n/a | n/a | n/a |
| Furniture | `furniture-grips` | `furniture-grips` (not checked in detail) | not checked | not checked | main |
| Section line | not checked (`section-line-grips` named in an earlier table) | not checked | not checked | n/a | main |
| Guide | not checked (`guide-ties` named earlier) | not checked | n/a | n/a | main |
| Annotations (text) | main (text origin grip, `points_of`) | n/a | main | n/a | main |

### Found in the read

- **Angle grip, no Escape**: the turn did not cancel on Escape, while the value grips do (via
  `grip_drag.rs`, `key_pressed(Escape)`). Fixed on `check/object-handles-2` at `7277ddcdb`
  (`angle_grip.rs`, the drag-stop block). `check/object-handles-3` is frozen and carries the old
  code at `angle_grip.rs` line 126 (before the fix).
- **Undo**: each drag writes once, on release: `object_handles.rs` (`member_mover`, `grips_mover`,
  value write at the release), `angle_grip.rs`, `opening_grips.rs` (`release_slide`,
  `move_to_wall`). Checked, no fault.
- **Minimum sizes**: column width, depth, height and top at 10 mm; window sill at 0 and top at
  10 mm; door height at 10 mm. Checked, no fault.
- **Hosted openings**: sill, top and door height move only the object's own values and do not
  change the host or the width, so they cannot strand an opening. The slide keeps the opening
  inside its wall and its neighbours (`opening_dimensions::bounds`). Checked, no fault.
