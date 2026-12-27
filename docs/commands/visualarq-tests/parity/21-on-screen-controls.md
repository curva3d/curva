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
| Position button, pick another point | yes | **branch** `check/door-position` (ac2294ad3): a Position button that starts Move | `opo_properties.rs` `door_sides` | |
| Height on screen | the profile's height | **branch** `check/door-head` (0cc1dc676): a head grip. Typed in `opening_dimensions.rs` | | |
| Cut depth | none, a depth, or automatic | **missing** on screen; the model says a door has no cut depth | `docs/architecture.md` | |

## Windows

| Control | VisualARQ | Curva main | Where | Missing |
|---|---|---|---|---|
| Sill grip | sill height | **main**; in a metre model the grips stood a thousand times too high: **branch** `check/window-head-units` (88ab352c0) | `window_sill_head.rs` `paint_sill_head`, `Grip::Sill` | |
| Head grip | head height | **main** | `window_sill_head.rs`, `Grip::Head` | |
| Slide | along the wall | **main** | `opening_slide_grip.rs` | |
| Flip | by the handle | **main**: the flip arrows take any opening (`wall_edit.rs` `door_arrows` uses `is_opening`), and the Flip command | `wall_edit.rs` | |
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
| Start and end points | change length and direction | **branch** `check/curtain-ends` (38574c7a7): squares that move each end in plan | | |
| Side arrows, longer or shorter | yes | **branch** `check/curtain-ends` (38574c7a7): arrows beyond each end, along the wall, 100 mm least | | |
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
- `check/curtain-height`: the curtain wall height arrow (a93e1877b).
- `check/section-depth`: the section depth grip (cf8771eb6).
- `check/door-head`: the head grip of a door (0cc1dc676).
- `check/window-head-units`: the window sill and head grips in a metre model (88ab352c0).
- `check/curtain-ends`: the curtain wall end squares and end arrows (38574c7a7).
- `check/door-position`: the door Position button (ac2294ad3).

Still missing, in order of use:
1. Openings that are neither doors nor windows: main has no such object (`is_opening` covers only doors and windows), so the height and base-point rows wait for one.
2. Walls: rotate the path. Not built; see below.
3. Roofs and spaces: no object on main yet.
4. Columns and beams: their controls are on `check/member-grips-part2`.

Not counted as missing: slab thickness, which is on `check/thickness-grip` and `slab-thickness` (8f1bf5137).

## How wall rotate works (built on check/wall-rotate, 6c303b7e2 and f4b281305)

Turn the wall's path about the middle of its path by the angle dragged or typed, as one undo step. Each end point
goes to its turned place. Each end is moved with `move_corner_in_doc` (`wall_edit.rs`), which carries the walls
joined there, so joined walls follow as Move does. The handle sits a fixed screen distance from the middle, on the
side of the wall away from the flip arrow, and is dragged round the way the rotate grip on `check/rotate-grip` is;
the plan view and drag angle are shared. The gumball and the wall's own grips are fixed handles, and
`handle_layout::settle` pushes the wall's handle out along its side until it is clear of them. The angle snaps to
15 degrees unless Alt is held. Escape leaves the wall as it was. A locked wall, or one joined to a locked wall, is
refused with a reason. Curved paths are left out until OPO allows them.
