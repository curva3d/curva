# Edit tools

From VisualARQ's public help, read on 15 December 2026. Subtracting, interferences, the options of the fillet, splitting and
flipping walls were tried in VisualARQ 3.2 that day, the rest not yet. Points marked **(to confirm)** are our reading.

These commands change objects of Curva Lite in ways that their settings cannot. After each, the object keeps all
its settings and can still be edited as before. Each undoes in one step.

## Adding and subtracting solids

- `AddSolids`: select objects of Curva Lite, then closed Rhino solids that touch or cross them. Each solid becomes
  part of the object: its volume is added to the object's body.
- `SubtractSolids`: the same, but the volume is taken away.
- The solid is taken into the object; it is no longer a Rhino object of its own, as tried in VisualARQ 3.2 once with
  subtracting. It has one control
  point in its middle, to move it. Moving or editing the object takes the solid along **(to confirm)**.
- `ExtractSolids`: select an object, then its added or subtracted solids, or `All`. They become ordinary Rhino solids
  again, where they were.
- Plans, sections, volumes and drawings include the result.

## Interferences

- `AddInterferences`: select objects of Curva Lite, then closed Rhino solids or other objects of Curva Lite that
  cross them. The first objects lose the volume they share with the second ones.
- The second objects stay where and what they are. They are not taken in and do not move with the first. When they
  move, the cut follows. When they are deleted, the hole stays. Both tried in VisualARQ 3.2 twice. How such a hole is then
  removed **(to confirm)**.
- `RemoveInterferences`: select an object, then the objects that cut it.

## Splitting

Command `SplitObjects` (Rhino has `Split`). Select objects, then:

- **Point**: click points along the path of walls, curtain walls, beams and railings. Each point divides them. In VisualARQ 3.2 this
  did not work in five tries with a wall and a beam: nothing was divided. Ours follows the help.
- Or select curves. Where a curve seems to cross the path of a wall, curtain wall, beam or railing, or the outline of a
  slab, as seen in the current view, the object is divided. The curve does not have to touch it in 3D.

Several curves at once give several parts. Each part is a full object with the settings of the original. Tried in VisualARQ 3.2:

- All parts of a wall keep its name, description, tag, style, own height and alignment. The part at the start stays the
  same object, the others are new.
- The cut is square to the path, where the curve crosses it, also when the curve is not.
- A door or window goes with the part that has its middle. With the cut exactly through its middle, it goes with the part
  at the start. It stays whole, and cuts both parts as long as they touch. Tried at three places.
- Walls, curtain walls, beams, railings and slabs were each split once by one line.
- The command line says in how many parts they were divided.

## Fillet

Command `FilletObjects` (Rhino has `Fillet`). For walls, curtain walls, beams and railings with flat paths in one
plane.

1. Pick the first object near the end to join.
2. Pick the second one, near its end.

A new object of the same kind fills the gap along an arc that touches both paths. Both are cut back or extended to
meet the arc. Options:

| Option | Meaning | Starts as, tried in VisualARQ 3.2 |
|---|---|---|
| Radius | Of the arc. 0 gives a sharp corner **(to confirm)**. | 1 |
| Join | Yes: the three become one object with one path. No: the arc is a new object of its own. | No |
| Trim | Cut off what goes past the meeting points | Yes |
| ExtendArcsBy | Where a curved path has to be made longer: along its own arc, or with a straight piece | Arc |

The new object takes the settings of the first one picked.

## Flip

Command `FlipDirection` (Rhino has `Flip`). For walls, curtain walls, beams, railings, doors and windows. The start
becomes the end and the inside becomes the outside.

Tried with walls in VisualARQ 3.2:

- The wall stays where it is, and its layers change places. For that, alignment left becomes right, and an alignment offset changes its
  sign. Centre stays.
- Doors and windows do not change at all: not their place, nor their side, nor the way they open.
- Flipping twice gives the first wall again.

A door flipped by itself turns half around in its place, as tried there: the leaf goes to the other side of the wall and the hinges
to the other end. Its settings stay the same, and flipping twice gives the first door again. A window was not tried.

## Later

Curved paths, where Curva Lite does not have them yet.
