# Guides

From VisualARQ's public help, read on 15 December 2026. Not tried out there yet. Points marked
**(to confirm)** are our reading.

A guide is a line with a label, such as a structural axis. Objects placed on it move along with it.

## Making them

- Command `Guide`: click the start and the end. `Label` sets the text. `FromCurves` makes one for each flat curve
  you select.
- Command `GuideGrid` starts with 4 rows and 6 columns, letters for the columns and numbers for the rows, as tried in VisualARQ 3.2.
  Click a corner, set the number of rows and columns and the first label of each, then click
  the other corner. The order of the labels follows the direction between the corners. Afterwards each guide is on
  its own.
- The next guide gets the next label by itself: 1, 2, 3 or A, B, C or G3, G4, G5.

## Settings

| Setting | Meaning |
|---|---|
| Name | Also the text of the label |
| Description, style | As for walls |
| Enabled | When on, objects on the guide move with it |
| Text direction | Horizontal, vertical, or along the guide |
| Text place | At both ends, at the start or at the end |
| Top elevation | How far up it shows in elevations. Starts 4 m above the highest level. |
| Bottom elevation | How far down. Starts 1 m below the lowest level. |

## Styles

Command `GuideStyles` opens the same window as `WallStyles`. A style has the text direction and place, the shape of
the label (none, rounded, rectangle or hexagon), which kinds of objects it holds, and where guides show: nowhere, on
every level, or only on the current construction plane. Guides can be drawn over objects that are in front of them.

## Objects on a guide

An object is on a guide when one of these lies on it, also when the guide is drawn after the object:

| Object | What has to lie on the guide |
|---|---|
| Wall | Its path, or a side of it |
| Curtain wall, beam, stair, railing | Its path |
| Slab | An edge or a corner |
| Column | Its point |
| Plain Rhino objects | An edge or a corner |

- When the guide moves, the object moves with it. Objects of Curva Lite that have only an end or an edge on it are
  stretched.
- Making a guide longer or shorter does not move anything **(to confirm: except what stands on that end)**.
- An object can be let go from its guides in its properties.

## How Curva moves what is on a guide

These are Curva's rules, not VisualARQ's. They are to be built after `check/guide-grips` has compiled and passed.

- **Enabled** is a setting of each guide, off by default. Turning it on ties the objects on the guide to it.
- Moving a guide moves what is tied to it, as one undo step. A tied point moves by the part of the guide's move that is square to the guide: sliding a guide along itself moves nothing.
- Dragging a guide's end only changes its line. Nothing tied moves.
- A point at the crossing of two guides is tied to both, and follows either.
- A wall with only one end tied stretches: the tied end moves and the other end stays.
- An object moved by hand lets go of its ties, as a dimension does.

## Editing

- Control points at both ends. Arrows change the top and the bottom elevation; they do not show from above.
- Copying, undo, saving and units work as for walls. Layer: Guides.

## In plans, sections and drawings

- From above and in 3D a guide lies flat on its level.
- In an elevation or a section, a guide that runs straight away from the viewer is a vertical line with its label,
  between its bottom and top elevation. Other guides do not show.
- Plan and section drawings show guides in the same way **(to confirm)**.
