# Levels (the floors of a building)

Status: **draft, waiting for the owner's approval.** No code until then.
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

A wall has its own height, 3 m as today. A second choice, **up to the level above**, makes the top
follow that level (plus a top offset). Raise the first floor and the ground floor walls grow.

The wall object (OPO) currently assumes every storey is 3 m high and cannot be told otherwise
(point 4 of the walls spec, `opo-format/opo-rs#66`). So "up to the level above" is built once OPO
takes the storey height. Everything else here does not wait for it.

## Models you already have

Nothing moves. A model with no levels behaves as today. Adding the first level does not move or
claim existing walls. To put walls on a level, select them and pick the level in Properties: their
height in the model stays the same, and the difference becomes their base offset.

## Files

- Levels are saved in `.curva` and come back from a `.3dm` Curva wrote.
- IFC export writes one building storey per level, with its walls and doors in it. Walls with no
  level go in the storey "Ground floor", as today.
- DXF and DWG are unchanged: they carry the geometry, not the levels.

## Not in this step

Windows, slabs, a plan view per level (the views spec already describes it), more than one
building in a model, and new walls snapping their top to a slab.

## Steps, each a small pull request

1. Levels in the model: add, rename, set height, delete, undo, saving.
2. Walls on a level: drawing on the current level, moving with it, Properties.
3. The Levels panel.
4. IFC storeys.
5. Up to the level above, when OPO allows it.

## Choices for the owner

1. **The first level.** Recommended: the model starts with no levels, and the panel offers
   "Add ground floor". The other way is every new model starting with a ground floor at 0.
2. **New walls when there is a level above.** Recommended: they keep their own 3 m height until
   you choose "up to the level above". The other way is to reach the level above by default.
