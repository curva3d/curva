# First wall and door

**Status:** cleared to build. The owner decided on 13 December 2026 that Curva Lite does what VisualARQ
does. Sources: VisualARQ's public help (pages and pictures), public forum answers, and about 45 cases
tried in VisualARQ 3.2 in an empty model on 13 December 2026, with more on 15 December. Points marked
**(to confirm)** are not settled by any of these.

This is step 1 of the plan. It proves that Curva Lite objects behave properly inside Rhino before
anything else is built. It is small on purpose.

## Drawing a wall

1. Type `Wall`. A panel shows the wall's settings before you start.
2. Click the start point, then the next points. You see the real wall, with its thickness, and a live
   dimension with its length.
3. Typed coordinates, lengths and angles, object snaps and Ortho work as in Rhino's own commands.
4. Each click adds the next wall from the end of the last one. The first Enter ends the run and asks
   for a new start point. A second Enter ends the command. From the third point on, the option `Close` draws
   the last wall back to the start and ends the command, as does a click on the start. `Undo` takes back the last point **(to confirm)**. VisualARQ 3.2 has both
   options, as tried.
5. Each straight piece is its own wall. Walls already drawn stay when you press Esc.
6. One undo takes back every wall drawn in that command.

`FromCurves` comes in step 2, with curved walls and more styles.

### Settings

| Setting | Starts as |
|---|---|
| Name, description, tag | Empty |
| Style | Generic 300 mm: one layer, 300 mm thick |
| Load bearing | Yes |
| Height | From the style: 2.7 m. Each wall can have its own. |
| Elevation | 0 |
| Alignment | Centre. Left and right are measured looking along the wall's direction. |
| Alignment offset | 0 |
| Cleanup radius | Automatic (`Auto`): half the wall's thickness, so 150 mm |
| Maximum extension | 1 m |

In a file that uses other units, the real size stays the same. When the file's unit is changed, walls and
doors do what the user tells Rhino: scale with the model, or keep their numbers. In millimetres a wall of
9000 becomes 9 metres in the first case, and 9000 metres in the second.

Elevation is measured from the construction plane, so a wall drawn on a raised one starts at its height.
A free-standing door does the same **(to confirm)**.

The panel starts with these values the first time. After that it keeps the last values for the next command,
as tried in VisualARQ 3.2. After a restart of Rhino it has its starting values again, as tried there twice. Ours also has them again
in a new model.

The style is our own. VisualARQ's first one has layers of 100, 50 and 100 mm, and its other starting values are
those above.

### Corners

- Each wall has its own cleanup radius. A wall's end joins another wall when the distance from that end
  to the other wall's line is no more than the two radii added together. Two 300 mm walls join across
  a gap of up to 300 mm. The wall is lengthened or shortened to meet the other, by no more than the
  maximum extension.
- The line you drew does not move. Only the wall's shape changes.
- Walls of the same style meet with a mitre, and walls of different styles with a butt, where the wall drawn
  first runs through. Tried in VisualARQ 3.2; see [26-curved-walls.md](26-curved-walls.md). The butt waits on
  opo issue 69. Until then every corner is a mitre.
- A wall that ends against the side of another stops at its face.
- Walls join only when they overlap in height. Lifting a wall clear of the other undoes the corner.

## Placing a door

1. Type `Door`. A panel shows the door's settings, and a door follows the cursor.
2. Within one wall thickness of a wall's line, it snaps into the wall, turns with it and shows the
   opening it will cut.
   Click to place it, then click the side it opens to.
3. Away from any wall, click to place it, then click a second point for the direction of its width, then its opening side. It
   stands free and cuts nothing.
4. Carry on placing doors. Enter or Esc finishes.

VisualARQ 3.2 asks for that second point with the same words as for the first, but it gives the direction, as tried with two doors.
It asks for it in a wall too, where it has no use. Curva Lite does not ask for it there, which is our choice.

### Settings

| Setting | Starts as |
|---|---|
| Name, description, tag | Empty |
| Style | Hinged: one swing leaf in a frame, with OPO's values |
| Size | 900 mm wide, 2000 mm high, as tried in VisualARQ 3.2 on 15 December. It was 700 mm wide there on 13 December. This is the size of the opening in the wall. |
| Profile | `Default`, as tried in VisualARQ 3.2: the name of the one size that the first style has |
| Cut depth | Automatic: enough to cut right through the wall. `None` makes no hole. A number cuts only that deep, in the middle of the door's depth, as tried there once with 100 mm. |
| Alignment in the wall | Centre. Also interior and exterior. |
| Alignment offset | 0 |
| Horizontal alignment | Centre. Also left and right. |
| Vertical alignment | Bottom. Also top. |
| Elevation | 0, measured from the bottom of the wall |
| Opening side | The side you clicked |
| Maximum aperture | 50% |
| Aperture | 0%, as tried in VisualARQ 3.2 on 15 December. This page said 50% before. 0% is closed and 100% is fully open. |
| Plan cut elevation | By level. Also middle. See description 31. |

The choices and starting values of the alignments, the offset, the elevation and the maximum aperture were tried there too.

## Changing them afterwards

| You do this | This happens |
|---|---|
| Select one wall or door | Its control points appear. |
| Drag a wall's start or end point | The wall stretches or turns. Corners and doors update. |
| Drag a wall's side arrow | The wall gets longer or shorter without turning. |
| Drag a wall's top arrow | The height changes. |
| Drag a wall's bottom arrow | The wall's line moves up or down. |
| Drag a door | It slides along its wall or jumps to another. The old opening closes. |
| Move a door less than one wall thickness off the wall's line | It snaps back into the wall. |
| Move a door further than that | It comes loose and stands free. The opening closes. |
| Move a door partly past the end of its wall | It stays in the wall and cuts what is left of it. |
| Move a door completely past the end | It comes loose and stands free. |
| Raise a door | It stays in the wall and its opening rises with it. Above the top of the wall, it cuts nothing. |
| Rotate a door in a wall | It turns back to line up with the wall. |
| Copy a door along its wall | The copy cuts its own opening. Doors may overlap. |
| Drag a free door to a wall | It snaps in and cuts its opening. |
| Drag a door's opening-side point across the wall | It opens to the other side. |
| Change a value in the Properties panel | The object updates at once. Several selected objects change together. |
| Move, copy, rotate or mirror a wall and its doors together | Everything stays as it was, in the new place. |
| Move, raise or rotate only a wall | Its doors go with it. |
| Copy only a wall | The copy has no doors and no openings. |
| Delete a door | The opening closes. |
| Delete a wall | Its doors are deleted too. One undo brings everything back. |
| Scale a wall | Its length and height change. Its thickness comes from the style and stays. Its doors keep their size, and their centres move in proportion along the wall. |
| Scale a wall and its door together | Both scale. The wall keeps its thickness. |
| Scale a door | Its width and height change. Scaling in one direction changes only that one **(to confirm)**. |
| Use a Rhino command that does not work on blocks, such as `Bend` | Nothing changes. |
| `Explode` a wall or door | It becomes ordinary Rhino solids and is no longer a wall or door. The solids of a wall keep their openings, and its doors are deleted. |
| Undo | One undo takes back one action, including every corner and opening it changed. |

Walls and doors affect each other even when their layer is turned off.

## Walls that cross

- Where two walls cross, their solids share no space. The wall that was drawn first runs through, and the
  later one is cut. This stays the same after saving, opening, undo and editing.
- With walls of several layers, VisualARQ decides this layer by layer. That waits until walls have layers.

## Layers

- New walls go on a layer called Walls and new doors on a layer called Doors, whatever layer is current.
- A layer that does not exist yet is made when the first object needs it. Existing layers are not changed.
- The user can move an object to any other layer. It stays there when it is edited.

## Saving and sharing

- Save, close and reopen: every wall and door is still editable.
- Without Curva Lite, each wall and door opens as a normal Rhino block with the right shape.
- Copy and paste between two files keeps walls and doors editable.

## Installing

A test package installs from Rhino's Package Manager, using a folder on this PC. Nothing is published
for other people in this step.

## How we know it is finished

- Every row in the table above has an automatic test inside Rhino 8.
- Changing one wall takes under 0.05 seconds in a model with 100 walls and 50 doors.
- The owner draws a small plan with it, following a short list, and says whether it feels right.
- The owner tries the same file on a Rhino without Curva Lite.

## Not in this step

Windows, curved walls, the style editor, door handles, levels, plan symbols, hatches and Rhino 9. They
come in later steps. Rhino 9 is checked once it is installed on this PC.
