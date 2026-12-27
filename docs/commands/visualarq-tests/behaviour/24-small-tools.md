# Small tools

From VisualARQ's public help, read on 15 December 2026. The select commands and the prompts of
the array were tried in VisualARQ 3.2 that day, the rest not yet. Points marked **(to confirm)** are our reading.

## Selecting

| Command | Selects |
|---|---|
| `SelWalls`, `SelCurtainWalls`, `SelDoors`, `SelWindows`, `SelOpenings`, `SelSlabs`, `SelRoofs`, `SelColumns`, `SelBeams`, `SelStairs`, `SelRailings`, `SelSpaces`, `SelTags`, `SelTables`, `SelGuides`, `SelSectionLines`, `SelFurniture`, `SelElements`, `SelAnnotations` | All objects of that kind |
| `SelCurvaLite` | All objects of Curva Lite |
| `SelSameStyle` | Pick one object: all others of its kind with its style |
| `SelSameKind` | Pick one object: all others of its kind |

VisualARQ 3.2 has one for every kind, as tried. The one for walls has four options there, and so has `SelWalls`:

| Option | Selects |
|---|---|
| `All` | All walls |
| `ConnectedWalls` | The walls that join the picked ones **(to confirm)**. Whether also the walls that join those **(to confirm)** |
| `ContainedDoors` | The doors in the picked walls **(to confirm)** |
| `ContainedWindows` | The windows in the picked walls **(to confirm)** |

None of them selects hidden or locked objects, or objects inside blocks. Only kinds that Curva Lite has get a
command. Rhino's own names are checked first.

## Copies of doors and windows in a wall

Command `OpeningArray`.

1. Select doors, windows or openings, all in the same wall.
2. Type how many along the wall.
3. Type how many above each other.
4. Click a base point, then the distance along the wall.
5. With more than one above each other, the same for the distance upwards **(to confirm)**.

Steps 1 to 4 are in the order of VisualARQ 3.2, as tried. Both numbers are always asked for and have no starting value: Enter ends
the command there. Whether the number counts the one that is there already **(to confirm)**: the distance could only be given with
the mouse. The copies stand in the same wall, with the same settings. Undo removes them all at once.

## Profiles from curves

Command `ProfileFromCurve`: select a flat closed curve, type a name. The profile is added at the end of the list of
profiles for columns, beams, door and window frames and railing parts. It keeps the size it was drawn at. A name
that is taken asks whether to replace it.

`Profiles` opens a list of the profiles made this way, to rename them, give them another curve or delete one that
nothing uses.

## Update

Command `Update`, for selected objects of any kind: brings drawings, spaces, tables and anything else that does not
follow by itself up to date. With nothing selected, it asks for objects.

## Links to levels and guides

Every object has `Link to level` and `Link to guides` in its properties. Off means the object stays where it is when
a level or a guide moves. Objects only follow a level when that level allows it in `Levels`.

## Annotations

An annotation is a 2D symbol from a block, such as a north arrow or a section mark. It works like an element
(description 21) with a plan block only, without a scale in height: command `Annotation`, styles with
`AnnotationStyles`, position, rotation and the nine alignments. It shows only from above and in plan drawings.
