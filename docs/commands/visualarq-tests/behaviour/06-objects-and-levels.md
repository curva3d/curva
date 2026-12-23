# Objects that follow levels, and hiding levels

Cleared to build. From VisualARQ's public help, read on 14 December 2026. Following was tried in VisualARQ 3.2
on 15 December, by moving a level. Hiding was not tried yet. Points marked **(to confirm)** are our reading.

## Objects that follow their level

- Each level has a switch, **Linked**, in the Levels panel. Each wall, door and opening has a switch,
  **Link to level**, in its properties. An object follows only when both are on.
- The switch of a level starts off, also for the level that comes with a new building, as tried in VisualARQ 3.2 with four
  buildings. Changing its elevation then moves nothing. This page said on before, and Curva Lite was built that way. The switch of
  an object starts on, as tried in VisualARQ 3.2 with a wall.
- The switch that counts is that of the level whose elevation changes. That of the level below has no effect, as tried there.
- An object belongs to the level whose elevation is at or below its base, and below the next level of that
  building. A base exactly at the elevation counts. A solid 40 mm below it did not move along, though the level had a bottom
  offset of -50 mm, so offsets do not count here. Tried there. An object below the lowest level belongs to none
  **(to confirm)**.
- When two levels have the same elevation, an object goes along with whichever of them is moved, as tried there.
- An object never moves twice with one change. VisualARQ 3.2 moves it twice as far when a linked level and its linked sub-level
  have the same elevation. That is a fault, and ours moves it once.
- When the elevation of a level or of its building changes, the objects on it move up or down with it. This
  also happens when the change comes from typing a height.
- Walls, columns, curtain walls and stairs whose top is exactly at the elevation of the level that changes get a new height, so
  that their top stays there. All others keep their height. Tried in VisualARQ 3.2. Whether the same holds for spaces
  **(to confirm)**.
- Doors and openings in a wall move with the wall. They are never moved twice.
- With several buildings, levels can overlap in height. An object that fits levels of more than one building
  follows the first building in the list **(to confirm)**.
- Plain Rhino solids and curves that stand on the level follow too, as tried there in two models. They are only moved, never
  stretched. Surfaces and blocks the same **(to confirm)**. They have no switch of their own **(to confirm)**.
- The change of the level and everything that moved with it are one undo step.
- Deleting a level moves nothing.
- A door or opening that no longer fits after its wall got lower is handled as when the wall is edited by hand.

## Hiding levels

- Each level has a switch, **Visible**. It works for the active view only.
- Hiding a level hides what lies between its elevation and that of the next level, also in plain Rhino objects.
  An object that crosses the border is shown only in part. The top level has no upper limit, and the lowest
  level of a building no lower limit **(to confirm)**.
- Objects are not changed, locked or put on another layer. Other views stay as they are.
- A hidden level cannot be the current level. Hiding the current level makes the level below current. If there
  is none, the construction plane stays.
- Double-clicking a level makes it visible, and also the levels above it in that building.
- **Isolate** shows one level, hides all others and makes it current. **Show all** shows everything and turns
  the cut off.
- What is hidden is kept with the view, like the cut.

## Later

Hiding by building boundary, saved level states, sub-levels. Top and bottom offsets are in
[36-more-on-levels.md](36-more-on-levels.md).

## Curva status (23 December 2026)

Compared with `check/slab-notes`, the base of this branch. The level rows are on `check/levels-notes` (03253c1), not on this
branch, so each one below says where it is.

| Row | Status | Where, or why |
|---|---|---|
| Level switch **Visible** (hiding) | Already there on `check/levels-notes` | `Level.hidden` |
| Isolate and show all | Already there on `check/levels-notes` | Right-click menu of a level |
| Double-click makes a level visible, with those above it | To check | Not read yet |
| Level switch **Linked** (objects follow the level) | Built on check/shared-settings, **different on purpose**: on by default, so objects follow their level as they do in Curva today. The note starts it off; the owner's decision keeps it on |
| Object switch **Moves with its level** | Built on check/shared-settings, different on purpose: on by default. Set in Properties for several selected objects. Turning it off or on moves nothing |
| An object follows only when both switches are on | Built on check/shared-settings (`Levels::moves_with_level` and `linked`) |
| Objects in a level by base height, not by offset | Partly there | `put_on_level` puts an object on a level; the band of heights is not checked |
| Doors and openings move with their wall, never twice | Already there | A door is hosted in its wall (`Host`) |
| The level change and everything that moved are one undo step | Already there | `SetLevel` and `put_many_on_level` make one step |
| Deleting a level moves nothing | To check | Not read yet |
| Plain Rhino objects follow a level | Missing | Not built |
| Hiding hides plain Rhino objects between two levels | Missing | Hiding works on the levels' objects only |
