# Parity: on-screen controls by kind, in Curva main

Checked by reading the code of `origin/main` at 683d3c956 (flips, #1742), not by running it. Where the earlier notes
in this folder say a control is done, they mean Curva Lite, the Rhino plugin; this page is about Curva itself. Other
branches are named only where they hold code for the same control. They were not read in full.

Statuses: **main** (works on main), **partly** (some cases only), **branch** (on a branch, not main), **missing**,
**waits on OPO** (depends on the object format), **n/a**. Railings and stairs are left out: that code is being re-cut.

The earlier table on `check/controls-table` (docs/commands/on-screen-controls.md) was a lead. Corrections from the code:
door flip is on main (hinge and swing arrows, `wall_edit.rs`); curtain walls and spaces have no on-screen controls on main;
roofs have no object on main at all.

## Walls

| Control | VisualARQ | Curva main | Where | Missing |
|---|---|---|---|---|
| Ends (start and end of the path) | stretch and turn, joined walls follow | **main** | `wall_edit.rs` `corners`, `move_corner_in_doc` | |
| Side arrows (slide) | longer or shorter, no turn | **main** | `wall_arrows.rs` `Arrow::Side` | |
| Down arrow (base) | base up or down | **main** | `wall_arrows.rs` `Arrow::Down` | |
| Top grip (height) | height | **main**, not for a wall whose top a level sets | `wall_handles.rs` `height_grip` | |
| Flip arrow | flips the face | **main** | `wall_handles.rs` `flip_handle`, `flip_wall` | |
| Thickness on screen | per layer | **branch** `check/thickness-grip` (34eac3a0b). Main shows it only as a label | `wall_dimensions.rs` | on main |
| Rotate the path | rotates | **missing**. The rotate grip (check/rotate-grip) leaves walls out: joined walls need the corner move | | yes |
| Curved path | curve | **waits on OPO** | | |

## Doors

| Control | VisualARQ | Curva main | Where | Missing |
|---|---|---|---|---|
| Hinge and swing arrows | the side of the leaf | **main** | `wall_edit.rs` `flip_door`, `DoorSide` | |
| Slide along the wall | along the wall, stopped by its ends | **main** | `opening_slide_grip.rs` `paint_opening_slide` | |
| Position button, pick another point | yes | **missing** | | yes |
| Height on screen | the profile's height | **branch** `check/door-head` (0cc1dc676): a head grip. Typed in `opening_dimensions.rs` | | |
| Cut depth | none, a depth, or automatic | **missing** on screen; the model says a door has no cut depth | `docs/architecture.md` | |

## Windows

| Control | VisualARQ | Curva main | Where | Missing |
|---|---|---|---|---|
| Sill grip | sill height | **main** | `window_sill_head.rs` `paint_sill_head`, `Grip::Sill` | |
| Head grip | head height | **main** | `window_sill_head.rs`, `Grip::Head` | |
| Slide | along the wall | **main** | `opening_slide_grip.rs` | |
| Flip | by the handle | **partly**: the Flip command flips windows (#1742); no flip arrow on screen for them | `flip.rs`, `wall_flip.rs` | arrow on screen |
| Sizes typed | width, sill, distance to ends | **main** | `opening_dimensions.rs` `Part` | |

## Openings (no door or window)

| Control | VisualARQ | Curva main | Where | Missing |
|---|---|---|---|---|
| Points of the base (left, centre, right) | move the base | **missing**. Only the middle of each side changes the size, by typing | `opening_dimensions.rs` | yes |
| Slide | along the wall | **main** | `opening_slide_grip.rs` | |
| Height grip | the profile's height | **missing** on screen | | yes |
| Sill grip | the sill | **missing**: only windows have one | `window_sill_head.rs` is for windows | yes |

## Slabs

| Control | VisualARQ | Curva main | Where | Missing |
|---|---|---|---|---|
| Corners | a corner moves | **main** | `outline_handles.rs` `paint_corner_grips`, `slab_edit.rs` `move_corner` | |
| Edges | an edge moves | **main** | `outline_handles.rs` `paint_edge_grips`, `slab_edit.rs` `move_edge` | |
| Add or remove a corner | by the edge | **main** (commands) | `slab_edit.rs` `add_corner`, `remove_corner` | |
| Thickness on screen | the thickness | **missing** (typed in the panel, layers in `slab_layers.rs`) | | yes |
| Elevation on screen | the level | **missing** | | yes |
| Sizes typed | side lengths | **main** | `side_dimensions.rs` | |

## Roofs

No roof object exists on main: no roof type in the code. Every roof control is **missing** until a roof exists.
The roof control points of VisualARQ (corners, ridge, gable, holes, height arrow) are all **waits on OPO** or depend on roofs first.

## Columns and beams

Not kinds on main. Their controls are on `check/member-grips-part2` (74c1acd00): column base and top, beam ends, typed
height, snaps to beam ends and column heights. Those branch commits were replayed from `check/member-grips` and not built.
Still **missing** on main: the slide of a beam along its line, the stretch height grip, the typed web and flange sizes.

## Curtain walls

An object on main (`curva-architecture/src/curtain_walls.rs`, `IfcCurtainWall`, height in `values["height"]` in
millimetres). No on-screen control on main: the wall handles and arrows are for `IfcWall` only.

| Control | VisualARQ | Curva main | Where | Missing |
|---|---|---|---|---|
| Start and end points | change length and direction | **missing** | | yes |
| Side arrows, longer or shorter | yes | **missing** | | yes |
| Height arrow (up) | the height | **branch** `check/curtain-height` (a93e1877b) | | |
| Elevation arrow (down) | the path's elevation | **missing** | | yes |

## Spaces

No space object on main. `flat_space.rs` is the 2D flat space for layouts, not a room. Every space control is **missing**.

## Sections

A section line is a curve object on main (`curva-document/src/section_line.rs`), so its ends and jogs are the curve's own points.

| Control | VisualARQ | Curva main | Where | Missing |
|---|---|---|---|---|
| Both ends and jogs | move | **main**, as a curve's points | generic curve grips | |
| Depth | how far it sees | **branch** `check/section-depth` (cf8771eb6): a grip on screen. Set in the panel on main | `panels/properties/annotations.rs` `set_section_line_depth` | |
| Viewing direction (arrow) | which side it looks to | **missing** on screen; flip in the panel | `annotations.rs` `flip_section_line` | yes |
| Reference text place | where the reference shows | **missing** on screen; set in the panel | `annotations.rs` `set_section_line_reference` | yes |
| Add or remove a jog | by the line | **main** (command and button) | `section_line.rs` | |

## Stairs and railings

Not written here: that code is being re-cut.

## Missing, in order of use

Branches written from this inventory, each from main, not built or run:
- `check/curtain-height`: the curtain wall height arrow.
- `check/section-depth`: the section depth grip.
- `check/door-head`: the head grip of a door.

Still missing, in order of use:
1. Curtain walls: the side arrows and the start and end points.
2. Openings that are neither doors nor windows: the height grip and the points of the base.
3. Slabs: the thickness grip.
4. Walls: rotate the path, which needs the joined-corner move. The rotate grip on `check/rotate-grip` leaves walls out.
5. Windows: a flip arrow on screen. The Flip command already flips them.
6. Doors: the position button.
7. Roofs and spaces: no object on main yet.
8. Columns and beams: their controls are on `check/member-grips-part2`; merge them after that branch is reviewed.
