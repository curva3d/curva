# Curved walls and wall joints

From VisualARQ's public help, what descriptions 01, 03 and 04 saw there, and what was tried in VisualARQ 3.2 on
15 December 2026. Points marked **(to confirm)** are our reading. What is not written here works as for straight walls.

**OPO.** Its walls have straight paths only. Curved walls wait on opo issue 70. The wall joints below do not need curved
walls, and OPO takes the kind of joint since its issue 69. The command `WallJoint` sets it: select the walls that meet, then `Kind` and `SortOrder`. Each wall keeps its choices in `joints` (`joint_choice.rs`), one for each corner, named by the set of walls.

## Making them

Curved walls come from curves, not from clicking. `Wall`, option `FromCurves`, in three steps: choose the settings,
select the curves, press Enter. The settings can also be changed after the curves are selected.

| Curve | Result |
|---|---|
| Arc | One curved wall |
| Free curve, part of an ellipse | One curved wall |
| Polyline with arcs | One wall for each piece, straight or curved, as tried in VisualARQ 3.2 |
| Circle | One wall that closes on itself, without ends, as tried in VisualARQ 3.2 |
| Ellipse, closed free curve | The same **(to confirm)** |
| One single straight line | One straight wall, which is an addition of ours (description 04) |
| Curve that is not level | No wall, as in description 04. The help asks only that a curve is flat **(to confirm)** |

An arc that bends more tightly than half the wall is thick still gives a wall, as tried in VisualARQ 3.2. What the inner
side then looks like **(to confirm)**, and what a free curve with such a bend gives too **(to confirm)**.

`WallSetPath` (description 23) and the arc of `FilletObjects` (description 22) make curved walls too.

## Shape and sizes

- The faces and the lines between layers run at a fixed distance from the path. Each layer has the same thickness
  everywhere.
- Left and right, and so the order of the layers, are seen along the direction of the curve.
- Length and area are measured along the middle of the wall, whatever its alignment.
- Wrapping at ends and openings works as for a straight wall.
- In plans a curved wall shows as true curves, not as short straight pieces **(to confirm)**.

## Control points and arrows

| Point | What it does |
|---|---|
| Start and end | Moves that end. The other points of the curve stay **(to confirm)**. |
| Points of the curve | Change its shape. An arc has the points that Rhino gives an arc **(to confirm)**. |
| Arrow up, arrow down | Height, and the height of the path |
| Side arrows | None: only straight walls have them |

## Doors, windows and openings

- They snap to the curved path within one wall thickness, as for straight walls, and slide along it.
- They stay straight, and lie on the chord: both ends of the door's width are on the path, and its middle is a little
  nearer to the centre of the arc. A door of 900 mm in a wall with a radius of 2000 mm has its middle at 1949 mm from the
  centre. Tried in VisualARQ 3.2, once, with a door made from curves. The same for a door that is clicked, and for windows
  and openings **(to confirm)**.
- The hole has straight, parallel sides, as tried there. With an automatic cut depth it goes right through, so it is
  deeper than the wall is thick.
- The alignment (interior, centre, exterior) and its offset are measured from that chord **(to confirm)**.
- When the wall gets another path, a door goes to the nearest point of it, as tried in VisualARQ 3.2. What no longer fits
  behaves as past the end of a straight wall.
- A door can be wider than the wall is curved: its frame then sticks out at one side. That is not an error.

## Corners

- Cleanup radius and maximum extension work as for straight walls, measured from the ends of the curve.
- To meet another wall, an arc goes on along its own circle and a free curve goes on straight **(to confirm)**.
- A mitre between a curved and a straight wall runs from the crossing of the inner faces to the crossing of the outer
  faces.
- Two walls that go over into each other smoothly, as in a polyline with arcs, meet square to the path. Walls of the
  same style show no line there.
- Another wall can end against a curved one, or cross it, at any place.

## The kind of joint

Where walls meet, their joint has one of these kinds:

| Kind | Result |
|---|---|
| None | The walls are not joined there. Each ends at the end of its own line. |
| Mitre | Both are cut along the line between the crossings of their faces |
| Butt | One runs through. The other stops at its face. The sort order says which. |
| Automatic, the start | Mitre between walls of the same style, butt between walls of different styles. Tried in VisualARQ 3.2 |

All four were tried there with two walls of the same style.

To change it: select all the walls that meet. The Properties panel then has a page for the joint, with its kind and its sort order.
The help names no command for it.

- The choice belongs to that corner. The other ends of these walls do not change **(to confirm)**.
- It stays after saving, undo and moving the walls together. It is also kept when the walls are moved apart and come back, as tried
  there once.
- With a butt, one wall runs through, layer by layer: each layer of the other stops at the matching layer of the first, so core
  still meets core. A wall with a core goes before one without, then the thicker one, then the one drawn first. Tried in
  VisualARQ 3.2, see description 03.
- **Sort order.** One number for the whole joint, not one for each wall. It starts at 1 and goes through all orders in which the walls
  can be joined: 2 for two walls, 6 for three, 120 for five. With a butt of two walls, 1 and 2 change which one runs through. With
  three walls it also changes which two meet in the mitre. Tried there.
- Between two layers that touch, a line shows when their hatches differ and none when they are the same. Until layers
  have hatches of their own (description 31), the same style counts as the same hatch.

## Later

Curved curtain walls, beams and railings. They follow the same rules for curves, points and arrows.

## Covers

- `01-walls.md`: "2. From curves" (arcs, circles, ellipses, free curves); "Geometry" (sort order); "Wall joint button"; "Control
  points and arrows" (points of a curved path); "Other walls" (line between layers with the same hatch).
- `08-common.md`: "Fillet" (it needs curved walls).
- `10-beams.md`, `12-railings.md`, `13-curtain-walls.md`: "Ways of making it", arcs and free curves, only as far as "Later" says.
