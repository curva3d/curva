# Editing objects in the view

This page lists the handles and dimensions you can drag or type in the view, object by object. It
also says what the same keys do everywhere, and what each object does not have yet.

Some of these controls are on main today. Others are on branches that are waiting for review. Each
entry says which.

## The keys, everywhere

- **Drag a handle** to change its value. The object follows as you move. Letting go commits the
  change as one undo step.
- **Type while you hold a handle.** Digits set its value, in millimetres unless the entry says
  otherwise. Letting go commits what you typed. Enter and Tab do not commit a grip value yet.
- **Escape** while you drag ends the drag and keeps the object as it was.
- **Alt** turns off snapping while you drag, where the handle snaps. It does not change what a
  handle does.
- **Shift**, where an entry says so, keeps the object's own line: a beam's end stays on the beam's
  axis.

## Walls

- **Corners and edges** (on main): drag a corner to move it. Drag the middle of an edge to move the
  two corners on it together. Snapping applies.
- **Height** (`check/shared-grips`, waiting for review): a grip at the top of the wall. Drag it up or
  down, or type the height. Snapping to other points sets the height too. Alt turns that off.
- **Length and down arrows** (`check/shared-grips`, waiting for review): the side arrows change the
  wall's length, and the down arrow lifts or lowers its base.
- **Flip** (`check/wall-selected-rows`, waiting for review): a ring beside the wall turns its layers
  over.

## Doors and windows

- **Slide** (`check/shared-grips`, waiting for review): a grip on the wall slides the opening along
  the wall. Its distance from the wall end is shown and can be typed. Snapping applies.
- **Sill and head** (`check/shared-grips`, waiting for review): a window has a grip at its sill and
  one at its head. Each sets its own height. The sill stays above the floor and the head stays below
  the wall's top.
- **Base grips** (`check/shared-grips`, waiting for review): the three base grips slide the opening
  along its wall, the same as the slide.
- Doors have the slide but no sill or head grips, because a door has no sill.

## Slabs and their outlines

- **Corners and edges** (on main): as the walls, a corner grip moves a corner and an edge grip moves
  its two corners together.
- **Adding and removing corners** (on main): a double click on an edge adds a corner. A double click
  on a corner removes it. A corner can also be picked and removed with Delete. An outline keeps at
  least three corners.
- **Dimensions of the sides** (`check/dimension-edit`, waiting for review): the length of each side
  is shown and can be typed.

## Columns

- **Base and top** (`check/shared-grips`, waiting for review): a grip at each end moves its height.
  The base and the top stay at least 100 mm apart.
- **Width, depth and height** (`check/dimension-edit-members`, waiting for review): these are shown
  and can be typed in the Properties panel.

## Beams

- **Ends** (`check/shared-grips`, waiting for review): each end is a free grip. It follows the
  pointer on the beam's level, snapped to points in the scene. The length and the angle in plan are
  shown as you drag. A typed number sets the length along the current direction. Shift keeps the
  beam's axis, so the end only slides along the beam. Alt turns snapping off.
- **Width, depth and length** (`check/dimension-edit-members`, waiting for review): shown and typed
  in the Properties panel.

## Stairs

- **Points** (`check/stairs-above`, waiting for review): each point of the stair's path can be
  dragged, as the corners of a wall.
- **Width** (`check/stair-grips`, waiting for review, needs the stairs to merge first): a grip on the
  right side of the path. Dragging across the stair sets its width, with the two sides taking half
  each.
- **Landing**: no grip yet.

## Curtain walls

- **Lean** (`check/curtain-lean-on-plan-cut`, waiting for review): a grip over the top of the wall
  leans it. The lean is in degrees and is shown. A typed number sets it in degrees. A wall with
  corners has no lean grip yet.
- **Mullions and rows**: no grip yet. They come with the work on several segments.

## Section lines

- **Points** (on main, as curves): the two ends of the line are its points.
- **Depth** (`check/section-grips`, waiting for review): a grip out from the line, on the side the
  section looks to. Dragging sets how far the section sees, and a typed number sets it.
- **Flip** (`check/section-grips`, waiting for review): an arrow on the line turns the side the
  section looks to.

## Furniture

- **Rotate** (`check/furniture-grips`, waiting for review): a grip at the piece's turn point. Dragging
  it turns the piece about its base point, held to 15 degree steps. Snapping to points applies.
- **Distance to the nearest wall** (`check/furniture-grips`, waiting for review): the line from the
  piece to the nearest wall face is drawn, with its length. Its grip drags the piece towards or away
  from the wall, and a typed number sets the distance in millimetres.

## Roofs

- **Slope** (`check/roof-grips`, waiting for review): one slope for the whole roof, shown at the
  eaves. Dragging up steepens it, and a typed number sets it in degrees.
- **Height** (`check/roof-grips`, waiting for review): shown only when the roof is given by height,
  at the ridge. Dragging up raises it, and a typed number sets it in millimetres.
- **Not in the library's pitched roof yet**: a slope for each side, and an overhang.

## What is not in the view yet

- Mullions and rows of a curtain wall.
- The landing of a stair.
- A slope for each side of a roof, and a roof's overhang.
- Typing that commits on Enter or Tab for grips. Dimension fields close on Enter or Escape today,
  so the two work differently.
