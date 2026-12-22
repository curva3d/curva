# Editing objects in the view

This page lists the handles and dimensions you can drag or type in the view, object by object. It
also says what the same keys do, and what each object does not have yet.

Some controls are on main today. Others are on branches waiting for review. Each entry says which.

## The keys

- **Drag a handle** to change its value. The object follows as you move. Letting go commits the
  change as one undo step.
- **Type while you hold a handle.** Digits set its value, in millimetres unless the entry says
  otherwise. Enter, or letting go, commits the typed value and ends the drag. Enter with nothing
  typed does nothing.
- **Escape** while you drag ends the drag and keeps the object as it was.
- **Alt** turns snapping off while you drag any handle that snaps: wall heights, the door and window
  slide, and beam ends.
- **Shift** keeps a beam's end on the beam's own axis.

All value handles share one look: a grey square that turns accent while you hover or drag it. Arrows
keep their own shape.

These keys and the shared look are on `check/shared-grips` until it merges. Slab corners and edges
keep their own drags, with the same keys: Escape during a drag cancels it, and a second Escape drops
the picked corner.

## Walls

- **Corners and edges** (on main): drag a corner to move it, or the middle of an edge to move its two
  corners together. Snapping applies.
- **Height** (`check/shared-grips`): a grip at the top of the wall. Drag it up or down, or type the
  height. A pointer on a snap point takes that point's height. Alt turns snapping off.
- **Length and down arrows** (`check/shared-grips`): the side arrows change the wall's length, and the
  down arrow lifts or lowers its base.
- **Flip** (`check/wall-selected-rows`): a ring beside the wall turns its layers over.

## Doors and windows

- **Slide** (`check/shared-grips`): a grip on the wall slides the opening along it. A pointer on a snap
  point takes that place. Alt turns snapping off.
- **Sill and head** (`check/shared-grips`): a window has a grip at its sill and one at its head. Each
  sets its own height.

## Slabs

- **Corners and edges** (on main): as the walls.
- **Side dimensions** (`check/dimension-edit`): the length of each side is shown and can be typed.

## Columns

- **Base and top** (`check/shared-grips`): a grip at each end sets its height. The base and the top
  stay at least 100 mm apart.
- **Width, depth and height** (`check/dimension-edit-members`): shown and typed in the Properties
  panel.

## Beams

- **Ends** (`check/shared-grips`): each end is a free grip. It follows the pointer on the beam's level,
  snapped to points in the scene. The length and the angle in plan are shown as you drag. A typed
  number sets the length along the current direction. Shift keeps the beam's axis, so the end slides
  only along the beam.
- **Width, depth and length** (`check/dimension-edit-members`): shown and typed in the Properties
  panel.

## Stairs

- **Points** (`check/stairs-above`): each point of the stair's path can be dragged.
- **Width** (`check/stair-grips`, which needs the stairs to merge first): a grip on the right side of
  the path sets the width.
- **Landing**: no grip yet.

## Curtain walls

- **Lean** (`check/curtain-lean-on-plan-cut`): a grip leans the wall. A wall with corners has no lean
  grip yet.
- **Mullions and rows**: no grip yet.

## Section lines

- **Ends** (on main, as the curve's points).
- **Depth** (`check/section-grips`): a grip out from the line, on the side the section looks to.
  Dragging sets how far the section sees, and a typed number sets it.
- **Flip** (`check/section-grips`): a ring at the line's middle turns the side the section looks to.

## Furniture

- **Rotate** (`check/furniture-grips`): a grip at the piece's turn point turns it about its base point,
  in 15 degree steps.
- **Distance to the nearest wall** (`check/furniture-grips`): a line is drawn from the piece to the
  nearest wall, with its length. Its grip moves the piece towards or away from the wall, and a typed
  number sets the distance in millimetres.

## Roofs

- **Slope** (`check/roof-grips`): one slope for the whole roof, shown at the eaves. Dragging up
  steepens it, and a typed number sets it in degrees.
- **Height** (`check/roof-grips`): shown only when the roof is given by height, at the ridge. Dragging
  up raises it, and a typed number sets it in millimetres.
- **Not in the library's pitched roof yet**: a slope for each side, and an overhang.

## What is not in the view yet

- Mullions and rows of a curtain wall.
- A stair's landing.
- A slope for each side of a roof, and a roof's overhang.
