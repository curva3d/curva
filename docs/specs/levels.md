# Levels (the floors of a building)

Status: **approved by the owner, 14 December 2026** (choices at the end).
Milestone M4 (`docs/architecture.md`). Follows `opo-walls-and-doors.md`.

## What a level is

A level is a named floor with one number: its height above the model's zero. "Ground floor, 0",
"First floor, 3000", "Roof, 6000". Walls sit on a level, and doors come with their wall.
Revit, Archicad and VisualARQ all work this way (from general knowledge, not yet measured side by
side; VisualARQ's level manager is checked before the panel is built).

## What you do

- A **Levels** panel lists the levels, highest at the top. Add one, rename it, type its height,
  delete it, and click one to make it current.
- A new level is offered 3 m above the highest one.
- **New walls are drawn on the current level**, at its height, whatever height the points you
  click have.
- **Changing a level's height moves everything on it** (walls, their doors and openings) in one
  undo step.
- Deleting a level that has walls on it is refused, and says how many there are.
- A wall's Properties shows its level. Changing it moves the wall to that level.
- The wall keeps its **base offset**, now measured from its level.

## Wall height

**A new wall reaches the level above** (the owner's choice). Its top follows that level, plus a top
offset, so raising the first floor makes the ground floor walls grow. With no level above, it is
3 m high, and it starts following as soon as a level is added above. In Properties you can switch
a wall to its own height instead.

The wall object (OPO) assumes every storey is 3 m high (point 4 of the walls spec,
`opo-format/opo-rs#66`). Until it can be told the real height, Curva works the height out from the
two levels itself and hands it to the wall, so this does not wait for OPO.

## Models you already have

Nothing moves. A model with no levels behaves as today. Adding the first level does not move or
claim existing walls. To put walls on a level, select them and pick the level in Properties: their
height in the model stays the same, and the difference becomes their base offset.

## Files

- Levels are saved in `.curva`. A `.3dm` Curva writes does **not** carry them yet, and opening one
  gives a model with no levels (checked 22 December 2026: nothing in `curva-3dm` reads or writes
  levels). Writing and reading them in `.3dm` is a piece of work of its own.
- IFC export writes one building storey per level, with its walls and doors in it. Walls with no
  level go in the storey "Ground floor", as today.
- DXF and DWG are unchanged: they carry the geometry, not the levels.

## Not in this step

Windows, slabs, a plan view per level (the views spec already describes it), more than one
building in a model, and new walls snapping their top to a slab.

## Steps, each a small pull request

1. Levels in the model: add, rename, set height, delete, undo, saving.
2. Walls on a level: drawing on the current level, reaching the level above, moving with it,
   Properties.
3. The Levels panel.
4. IFC storeys.

## The owner's choices (14 December 2026)

1. **The first level:** the model starts with no levels, and the panel offers "Add ground floor".
2. **New walls when there is a level above:** they reach it by default.
