# Curtain walls

Cleared to build after railings. From VisualARQ's public help, read on 14 December 2026. Not tried out there
yet, unless the text says so. Points marked **(to confirm)** are our reading.

A curtain wall is a grid of panels along a straight line, with a frame around it and mullions between the
panels.

## Making one

Command `CurtainWall`.

1. Click the start.
2. Click the end. The length shows while you move, and can be typed.
3. The command asks for the next start, until Enter. The walls do not follow on from each other by themselves.

`FromCurves` makes a curtain wall for each straight piece of the flat curves you select.

## Settings

| Setting | Meaning |
|---|---|
| Name, description, tag, style | As for walls |
| Height | Starts as the style's height, which is 2700 mm in VisualARQ 3.2, as tried. A curtain wall can have its own. |
| Cleanup radius | Starts as automatic, which was 25 mm there, as tried. It works as for walls **(to confirm)**. |
| Alignment | Left, centre or right of the line, seen along its direction. Starts at the centre, as tried there. |
| Alignment offset | Moves the curtain wall sideways from the line. Starts at 0, as tried there. |
| Elevation, Link to level | As for walls. The elevation starts at 0, as tried there. |
| Length, area, thickness, volume | Shown, not typed. The area is length times height. |

## Styles

Command `CurtainWallStyles` opens the same window as `WallStyles`. A style has a height and these parts.

**Grid.** One of:

- A fixed number of columns and rows.
- A fixed width and height of the cells. Either can be off, which gives one cell in that direction. The grid
  starts from the start, the middle or the end. What is left over at the end is either a smaller cell, or is
  added to the last one. VisualARQ 3.2 has both choices, for rows and columns apart, and starts with the smaller cell, as tried.
- One cell.

**Panels.** A material and a thickness, or empty. A gap between panels. They sit on the inner side, the middle
or the outer side of the frame.

**Frame.** Around the edge. One profile for the top and bottom, another for the sides. Can be left out.

**Mullions.** Between the cells. One profile for the horizontal ones, another for the vertical ones. Can be left
out.

Profiles are those of columns and beams. We offer what OPO's curtain wall offers, and ask OPO for the parts
above that it lacks. For comparison, the first style of VisualARQ 3.2 has a frame of 20 x 50 mm and one flat panel in each cell. Tried
once.

## Another material for one cell

In VisualARQ 3.2 a style has one part for all its cells, with one material, as tried once. The help names no way to change one cell
of one curtain wall, and neither the Properties panel nor the window of its properties has one, as tried. So this is an addition of
ours. Curva Lite starts with that, since OPO can do it, and
it needs no cells in the style:

1. Select one curtain wall. In its properties, press `Cell material`.
2. Click one or more cells in the model. The cell under the cursor lights up. Enter.
3. Choose a material from Rhino's list, or `As style`.

- It counts for that curtain wall only. The glass gets the material; in an opaque panel the part behind the glass can have one
  too.
- The cell is remembered by its column and row, counted from the start and from below. When the grid gets fewer cells, the choice
  for a lost cell is kept and comes back with it.
- The properties show how many cells differ, with a button that sets all back.
- Copying, undo and saving keep it. Another style keeps it too, for cells that are there.
- Each change is one undo step.

## Joining

Where two curtain walls end in one point, their horizontal frames meet in a mitre, and the upright ones stay whole. Tried in VisualARQ 3.2 once.
OPO has no mitre yet and makes a corner post, so that is what we show.

A curtain wall and a wall, slab, beam or column that cross both stay whole, as tried in VisualARQ 3.2 on 15 December.

## Editing

- Control points at the start and the end. Arrows at the top and both ends stretch it.
  The arrow at the bottom moves the whole curtain wall up or down.
- Moving, rotating, copying, undo, saving and units work as for walls. Layer: Curtain walls.

## In plans, sections and drawings

A plan and a section show the frame, mullions and panels they cut, filled. A section shows the rest as seen
**(to confirm)**.

## Later

Curved and leaning curtain walls, curtain walls from surfaces, cells divided again, a style inside a cell,
supports behind the panels, doors in a curtain wall, and extending one to a slab or roof.
