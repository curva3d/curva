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
