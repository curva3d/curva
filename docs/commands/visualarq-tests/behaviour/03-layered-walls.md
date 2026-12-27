# Layered walls and wall styles

Cleared to build. Measured in VisualARQ 3.2 in empty models on 14 December 2026, with a wall of six layers.
Points marked **(to confirm)** are not tested there yet. What is not written here works as in
[01-first-wall-and-door.md](01-first-wall-and-door.md).

## What is built first

This page describes VisualARQ. OPO's decision 0028 says that a wall is one solid in 3D and that its layers are
drawn where it is cut. The owner is asked which of the two Curva Lite follows. Until then:

- Build: styles, and the wall's thickness from its style.
- Build: the layers as lines in plan, as OPO gives them, on top of the one solid.
- Separate solids for layers, and wrapping round ends and openings: built, see "Ends and openings" below.
- Core to core at T joints and crossings: OPO has it since opo-rs 89. It comes with the newer engine, so it does not
  wait on OPO.

## Styles

- Every wall has a style. The style gives its layers, and so its thickness.
- A layer has a name, a thickness, and a kind: **core** (what carries the wall) or **finish**.
- Each finish layer can wrap round the wall's ends, round openings, both or neither.
- Changing a style changes every wall that uses it, as one undo step.
- Styles are saved in the file. A style comes along when its walls are copied to another file. If that file
  has a style with the same name but other layers, both are kept and the new one gets a number after its
  name **(to confirm)**.
- A command, `WallStyles`, opens a window with the list of styles. The user can make a new one, duplicate,
  rename and delete. A style that a wall uses cannot be deleted.
- The panel of a wall, and of the `Wall` command, has a list to choose the style.

Styles of our own in every file: **Generic 300 mm**, one core layer, which stays the starting style; and two
layered ones with plain names and round thicknesses: an outside wall and a partition. They are not copied
from VisualARQ.

## The solids

- Each layer is its own solid. All layers together fill exactly the space of a one-layer wall of the same
  thickness, and they share no space with each other.
- The first layer in the list is on the wall's **right**, seen from its start to its end, and the last one on its left. So the
  list runs from the inside to the outside. Drawing the wall the other way puts it on the other side. Tried in VisualARQ 3.2
  with 11 walls: each alignment drawn both ways, walls along and across, walls from a polyline, and after moving a layer in
  the list. Ours was built with the first layer on the left.
- With alignment left, the path is the left face and the wall lies to its right. With right it is the other way round.
- Walls from files without styles get Generic 300 mm and do not change.

## Ends and openings

- A layer that wraps round ends covers the ends of the layers inside it. With wrapping layers of 10 and
  15 mm, the core stops 25 mm before the end of the wall.
- VisualARQ's first style starts as `Exterior` for wrapping, both at ends and at openings, as tried in VisualARQ 3.2.
  Ours: each layer of a style says where it wraps (`none`, `openings`, `ends`, `both`); our starting styles do not wrap.
  OPO draws what wraps round the ends; we draw the strips round openings (`wrap_openings.rs`, only for holes with straight sides).
- Round openings it is the same on all four sides of the hole: the core is cut back by 25 mm, and the
  wrapping layers line the hole.
- The size of the hole and the length of the wall do not change.

## Where walls meet

| Place | Result |
|---|---|
| Corner | Each layer meets the same layer of the other wall in a mitre, so every layer runs round the corner. Nothing wraps there. |
| Corner of walls whose layers are in opposite order, as when both are drawn towards it | The core of the wall drawn first runs through to the far side of the other core, and the other core stops against it. The outer finish of the first wall runs on to the outer corner, and that of the second stops at it. **Tried** |
| T joint | The core of the side wall runs through the finish layers on that side of the other wall and stops at its core. Those finish layers are interrupted there, and meet the finish layers of the side wall. The finish on the far side runs on. |
| Crossing, walls of one style | The core of the wall drawn first runs through. The core of the later wall stops on both sides of it. The finish layers of both walls stop at the corners, and meet there. |

**Walls with different styles** meet with a butt, at corners and at crossings. Each layer of the wall that stops ends at the
matching layer of the one that runs through, so core meets core. Which wall runs through, as tried in VisualARQ 3.2:

1. The one with a core, when the middle layer of the other is a finish layer. Also when the other is thicker, and whichever was
   drawn first. Tried at a corner, a crossing and a T.
2. Otherwise the thicker wall, all layers together, whichever was drawn first. The thickness of the core does not count: a wall of
   210 with a core of 90 ran through one of 170 with a core of 100. Tried six times.
3. With the same thickness, the wall drawn first. Tried three times.

A finish layer without a partner in the other wall runs on to the outer face of that wall at a corner. At a T and a crossing it
stops, or is interrupted, as the others. Tried once each.

Walls of different styles meet with a butt as described, since the pin of OPO of 20 December (opo issue 69, closed): `meetings.rs` puts the walls in the order of the three rules and asks OPO for a butt at each end that meets a wall of another style. A choice of none, mitre or butt for one corner waits on a setting of our own.
## The values of one wall

In the Properties panel, under Geometry. From VisualARQ's public help, read on 15 December 2026.

**Shown, not typed.** They follow every change at once.

| Value | How it is measured |
|---|---|
| Length | Along the middle of the wall, whatever its alignment |
| Area | One upright face along the middle of the wall: length times height, without the holes of doors and windows. Tried in VisualARQ 3.2 with a door. |
| Volume | Of the wall as it stands, without its holes and with its joints |
| Thickness | All layers together |

- At a corner, the length stays that of the line as drawn, also when the body reaches further. Tried there once.
- With several walls, length, area and volume are added up. Other values show when they are the same for all, and are empty otherwise. Tried there.
- Tags and tables show the same numbers.

**Thickness of one layer.** Below the thickness is the list of layers of the style, each with its thickness. A thickness typed
there counts for this wall only.

- The rest is as for one slab (description 28): an empty field takes the style's again, the limits are those of the style, and a
  change of style drops what no longer fits.
- The alignment stays on the path, so the faces move.
- Doors and windows with an automatic cut depth follow the new thickness.
- Where it meets a wall of the same style, layers still meet their own partner. The mitre then runs between the crossings of the
  real faces **(to confirm)**.

**Top and bottom offset of one layer.** How much lower or higher a layer ends than the wall, such as a plaster that stops
100 mm above the floor. The style has them for each layer, and one wall can have its own, as with the thickness. They start at 0.

- A positive number moves that end up, a negative one down, at the top and at the bottom, as tried in VisualARQ 3.2 on one wall
  with four values. So a positive one makes the layer longer at the top and shorter at the bottom.
- The height of the wall does not change, and holes stay where they are.
- OPO has no such offset, so this part waits on library issue 154. The thickness does not.

## Looks

- Each layer's outline shows in plan, also in the preview while drawing.
- All layers are on the wall's layer in Rhino for now. Colours and materials per layer come later.
