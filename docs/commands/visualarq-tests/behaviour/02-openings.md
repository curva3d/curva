# Openings

How the `Opening` command and its objects behave. Cleared to build. Seen in VisualARQ 3.2 in an empty model
on 14 December 2026, and its starting values on 15 December. Points marked **(to confirm)** are not tested there
yet. Everything that is not written here works as for a door in [01-first-wall-and-door.md](01-first-wall-and-door.md).

An opening is a plain hole in a wall, with nothing in it: no frame and no leaf. A frame comes later, with
styles.

## Starting values

| Setting | Value |
|---|---|
| Shape | Rectangle |
| Width | 900 mm, as tried in VisualARQ 3.2 |
| Height | 1000 mm, as tried in VisualARQ 3.2 |
| Cut depth | Auto: through the whole wall |
| Alignment | Centre |
| Alignment offset | 0 |
| Horizontal alignment | Centre |
| Vertical alignment | Bottom |
| Elevation | 0 |
| Plan cut elevation | By level. Also middle. See description 31. |

All of these were tried in VisualARQ 3.2. The choices are those of a door.

It has no aperture. Name, description and tag are as for a door. It has no opening side either. VisualARQ 3.2 does ask for one
after each opening, in a wall and free, as tried more than five times. It changes nothing in an empty hole, so Curva Lite does not
ask for it, which is our choice.

## What the user does, and what happens

| Action | Result |
|---|---|
| Place it on a wall | It cuts the wall at once. |
| Move it along the wall | The hole moves with it. The old hole closes. |
| Move it up or down | The same. It need not touch the floor. |
| Delete it | The hole closes. One undo brings both back. |
| Delete the wall | The opening goes too. |
| Draw its control points | Both sides, top and bottom can be dragged **(to confirm)**. |

- New openings go on a layer called Openings.
- An empty hole must still be easy to see and select: its outline is drawn on both faces of the wall.
- It opens as a normal block in a Rhino without Curva Lite, as walls and doors do.
- Two openings, or an opening and a door, may overlap. The wall loses their shared area once.
