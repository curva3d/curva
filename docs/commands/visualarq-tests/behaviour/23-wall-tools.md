# Wall tools

From VisualARQ's public help, read on 15 December 2026. Extending and setting a path were tried in VisualARQ 3.2 that day, the
rest not yet. Points marked **(to confirm)** are our reading.

## Extending up or down

Commands `WallExtend`, `ColumnExtend` and `CurtainWallExtend` work the same way.

1. Select the objects.
2. Choose `Top` or `Bottom`, or `Unextend`. Enter takes `Top`, as tried in VisualARQ 3.2 for walls and columns.
3. Select what they reach: surfaces, solids, walls, stairs, slabs or roofs.

- The top (or bottom) follows the shape of what is above (or below) it, such as a sloping slab.
- Where that does not cover the object, the object keeps its own height. Where it covers part of it, only that part
  changes, with a step at the edge. Tried with walls, columns and a curtain wall.
- Several at different heights: each part of the wall goes to the one above it. Where two lie above each other, it goes to the
  lower one. Tried.
- Extending again to something else adds it. What was reached before stays.
- It can also make the object shorter: a slab lower than its top cuts it off there. With a slab that comes below its foot, that part
  has its own height again. Tried with a wall.
- When what it reaches changes, the object follows at once. Tried with walls, columns and a curtain wall. No `Update` is needed.
- When it is deleted, they go back to their own height there. Tried.

**Unextend.** The `Unextend` option of the same command, for the selected objects and either all they reach (its
option `All`) or the ones picked, which was tried. A wall that was extended also gets an arrow, pointing down at the middle of its top.
Dragging it gives back the wall's own height.

## Giving a wall another path

Command `WallSetPath`: select a wall, then a flat curve. The wall takes the shape and place of the curve. As tried in VisualARQ 3.2:

- It takes open and closed curves without a kink, such as a free curve or a circle. A polyline with a corner is refused with a
  message. A straight line cannot be selected, in four tries. Ours also takes a line, which is our choice: without curved walls
  it is all that ours can take.
- The direction of the curve counts, so the first layer is on its right.
- Doors and windows go to the point of the new path that is nearest to where they were. So their distance from the start
  is not kept. Tried with a curve and a circle.
- On a path far shorter than the old one they stayed where they were, beside the wall, and no longer cut it. Tried once. Ours does the
  same and says so.
- The curve stays in the model.

## Walls from solids

- `WallFromSolid`: select a closed Rhino solid, then a flat open curve drawn beforehand. The solid becomes a wall. Doors
  and windows go along that curve and cut the solid.
- `WallSetCustomSolid`: select a wall, then a closed Rhino solid. The wall takes that shape and keeps its own path for
  its doors and windows.
- Such a wall keeps the shape it was given. Its arrows and path points stretch that shape, but its settings such as
  thickness and height no longer change it.

## Later

Curved paths, where Curva Lite does not have them yet.
