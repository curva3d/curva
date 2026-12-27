# Levels

Cleared to build. From VisualARQ's public help and its panel in version 3.2, read on 14 December 2026, and
tried there on 15 December. Points marked **(to confirm)** are our reading.

## What there is

- A file has buildings, and each building has levels.
- A **building** has a name and an elevation, measured from zero in the model.
- A **level** has a name, an elevation, a height and a cut plane height.
- The height of a level is the distance to the next level above. The top level has none.
- The cut plane height is measured from the level's own elevation.
- Buildings are listed by name, and the levels of a building by elevation.

A new file has one building, Building, with one level, Floor 1, at elevation 0 with its cut plane at 1.4 m.
Files from before levels show the same list, and opening one does not mark it as changed.

**Our choice.** A new model in VisualARQ 3.2 has no building and no level, as tried. Curva Lite keeps its first building and level,
as objects that are linked need a level.
A new building there comes with one level at elevation 0, with its cut plane at 1.4 m and a top offset of -350 mm. Only the
offset differs from ours (description 36).

## The Levels panel

A command, `Levels`, opens a panel that can be docked. It is one list with columns for the name, the current
level, elevation, height and cut plane height, and buttons above it.

| Action | Result |
|---|---|
| New building | Added with one level. |
| New level | Added to the selected building, 3 m above its highest level, as tried in VisualARQ 3.2. |
| Rename, or type an elevation or cut plane height | Changed at once. |
| Type a height | The levels above in that building move up or down by the difference. |
| Type the elevation of a building | Its levels keep their distance to it, so they move along. |
| Delete a level | It leaves the list at once, with its sub-levels, as tried in VisualARQ 3.2. Objects in the model stay as they are. |
| Delete a building | It asks first, as tried there. Then the building and its levels leave the list. Objects stay as they are. |
| Double-click a level | It becomes the current level of the active view: the construction plane goes to its elevation. |
| Cut plane on, for the selected level | The active view hides everything above the cut. Other views do not change. Pressing again turns it off. |
| Floor plan | The active view becomes a top view with the cut plane of the selected level on, zoomed to the model. |

- Each change is one undo step.
- Two levels of one building can have the same elevation, as tried in VisualARQ 3.2: a copy of a level keeps it, and new
  levels can land on old ones. Their order in the list, and the height then shown **(to confirm)**.
- The last level of a building and the last building can be deleted, as tried there. So a file can be without levels. New
  objects then stand on the construction plane, and nothing follows a level.
- New walls, doors and openings start at the construction plane, so they land on the current level. Nothing
  new is needed for that.
- The elevation shown for a level is measured from its building for now. VisualARQ 3.2 starts with elevations from zero, as tried:
  description 36.
- When the file's unit is changed, levels do what walls do: real sizes stay if the model is scaled, and the
  numbers stay if it is not.
- Solids cut by the floor plan cut look filled, in the same way as in a live section. The swing of a door and
  the layer lines of a wall stay readable on top.
- Levels are saved in the file. Which view has which cut is kept with the view as far as Rhino allows.

## Later

Sub-levels, building boundaries, saved level states and ceiling plans. Objects that move along and hiding levels are in
description 06, plan drawings in 08, and several levels at once, offsets and level marks in
[36-more-on-levels.md](36-more-on-levels.md).
