# On-screen controls by object kind

What each kind of object can be changed by on screen, against VisualARQ, what main has, and what is
missing. Main references are `crates/curva-app/src/` files on `origin/main` at the time of writing.
VisualARQ references are the `Control points and arrows` and `Settings in the properties panel`
sections of `docs/commands/visualarq-tests/parity/`. "Open branch" lists a remote branch whose name
suggests the same control; those branches were not read in full, so treat them as leads only.

Legend: **main** = works on main now; **partly** = works for some cases; **missing** = not on main.

## Walls

| Control | VisualARQ | Main | Open branch | Missing |
|---|---|---|---|---|
| Move ends (start and end point) | stretch and turn, with corners and doors following | **main**: endpoints in `wall_edit.rs`, tests in `ChangingTests` | | curved paths (waits on OPO) |
| Slide (side arrows) | longer or shorter without turning | **main**: `wall_arrows.rs` `Arrow::Side` | | |
| Stretch height (top arrow) | height | **main**: `wall_handles.rs` `height_grip` (line ~263), `HeightDrag` | | |
| Lower arrow | moves the base up or down | **main**: `wall_arrows.rs` `Arrow::Down` | | |
| Flip | flips the wall's face | **main**: `wall_handles.rs` `flip_wall` (line ~161), `flip_handle` | `check/wall-flip-main`, `check/object-flips` | |
| Rotate | rotates the path | no on-screen grip; Rotate exists as a command only | | on-screen rotate for walls |
| Thickness | per layer in the properties | no on-screen control; `wall_dimensions.rs` shows it only | | thickness control (waits on OPO for per-layer offsets) |
| Sill | not for walls | n/a | | |
| Layers | the layer panel and the properties panel | **main**: `panels/layers.rs`, `panels/opo_properties.rs` | `check/annotation-grips` | a control on the object itself |
| Dimensions to click and type | the length and height shown, typed | **main**: `wall_dimensions.rs` `paint_wall_dimensions` (line ~29), `neighbour_dimensions.rs` | `check/dimension-chains` | typed length of a side in some cases |

## Doors and windows

| Control | VisualARQ | Main | Open branch | Missing |
|---|---|---|---|---|
| Move | by the position button or by dragging along the wall | **partly**: `opening_slide.rs` `commit_slide` (line ~9) slides it | | position button |
| Slide | along the wall, stopped by the wall's ends | **main**: `opening_slide.rs` | | |
| Stretch height | the profile's height | **partly**: sizes typed in `opening_dimensions.rs` (`Part::Width`, `Part::Sill`) | | a height grip |
| Flip | by the handle | **missing** on main | `check/object-flips` | |
| Rotate | n/a | n/a | | |
| Thickness | n/a for a door in this model; the frame and leaf sizes are in its style | | | cut depth (`docs/architecture.md`: "A door has no cut depth") |
| Sill (window) | the sill height | **main**: `window_sill_head.rs` `Grip` (line ~30), `sill_at`, `head_at` | | |
| Layers | as walls | **main**: panels | | |
| Dimensions to click and type | width, sill, distance to each end | **main**: `opening_dimensions.rs` `Part` (line ~19), `set_size`, `set_gap` | | "Elevation after placing" counts from the wall's base, not the world |

## Openings (no door or window)

| Control | VisualARQ | Main | Open branch | Missing |
|---|---|---|---|---|
| Move ends | the left, centre and right of the base | **partly**: middles of the four sides only, `opening_dimensions.rs` | | points of the base |
| Slide | yes | **main**: `opening_slide.rs` | | |
| Stretch height | the profile's height | **partly**: typed in `opening_dimensions.rs` | | a grip |
| Flip, rotate | not offered | | | |
| Thickness | n/a | | | |
| Sill | the opening's sill | **partly**: `window_sill_head.rs` for windows only | | sill grip for openings |
| Layers | as walls | **main**: panels | | |
| Dimensions | distance to ends, width, sill | **main**: `opening_dimensions.rs` | | "All of it" (the command) |

## Slabs

| Control | VisualARQ | Main | Open branch | Missing |
|---|---|---|---|---|
| Move ends (corners) | the corner moves | **main**: `slab_edit.rs` `move_corner` (line ~35) | | |
| Move edge | the edge moves | **main**: `slab_edit.rs` `move_edge` (line ~68) | | |
| Add or remove a corner | by the edge | **main**: `slab_edit.rs` `add_corner` (~101), `remove_corner` (~124) | | |
| Stretch height (thickness of the slab) | the thickness | no on-screen grip found; thickness is in the properties | | |
| Flip, rotate | not offered for slabs | | | |
| Sill | n/a | | | |
| Layers | as walls | **main**: panels | | |
| Dimensions to click and type | side lengths | **main**: `side_dimensions.rs` `side_length` (line ~25), `SideEdit` | | |

## Columns and beams

| Control | VisualARQ | Main | Open branch | Missing |
|---|---|---|---|---|
| Move ends | a beam's ends move; a column moves | **partly**: `a_beam_moves_or_is_stretched_and_a_column_moves` (tests, on main) | | end cut planes (waits on OPO, issue 55) |
| Slide | a beam along its own line | **missing** | | |
| Stretch height | the height | no grip found; height in the properties | `check/member-grips` | |
| Flip, rotate | not offered for these | | | |
| Thickness | profile sizes, typed `Width` and `Depth` only | **partly**: `Width` and `Depth` typed; web, flange and wall thickness not | | web and flange typed |
| Sill | n/a | | | |
| Layers | as walls | **main**: panels | | |
| Dimensions to click and type | the length, and the profile sizes | **partly** | `check/dimension-edit-members` | |

Column and beam controls are on `check/member-*` branches, which are not on main. Those branches
are the right base for the member controls.

## What is missing across the table

- Rotate on screen for any kind.
- Thickness on screen for walls and slabs.
- Flip for doors, openings, slabs and members (branches exist for some).
- Sill grip for openings.
- Stretch-height grip for columns, beams and slabs.
- Slide for beams.
- Typed profile sizes for web and flange.

Items marked waits on OPO depend on the object format and are not counted as missing work here.
