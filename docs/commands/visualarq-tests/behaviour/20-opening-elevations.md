# Opening elevations

From VisualARQ's public help, read on 15 December 2026. Not tried out there yet. Points marked
**(to confirm)** are our reading.

An opening elevation is a 2D drawing of a door or a window as seen from the front, with its sizes, for a door and
window schedule.

## Making them

Command `OpeningElevation`.

1. Select doors and windows. Other objects in the selection are left out.
2. Click a start point and an end point. The drawings are placed side by side along that line **(to confirm)**.

- Doors and windows that are the same (style, sizes, height above the floor and opening side) share one
  drawing.
- Each drawing has a reference under it: the tag of the door or window. Doors and windows without a tag get one,
  such as `D1`, `W1`, so that the drawing and the plan match **(to confirm)**.
- The plan shows the same references, as tags on the doors and windows. They are ordinary tags, and are on the
  layer Documentation. Turning that layer off hides them.
- Each drawing has its width and height dimensioned.

## Settings

| Setting | Meaning |
|---|---|
| Name, description, style | As for walls |

## Styles

Command `OpeningElevationStyles` opens the same window as `WallStyles`. A style has the line colours, widths and
text height of the drawing **(to confirm)**.

## Editing

- One control point, at the bottom middle of each drawing.
- A drawing changes with its doors and windows after `UpdateDrawings`, as plans and sections do **(to confirm)**.
- Copying, undo, saving and units work as for other drawings. Layer: Documentation.

## Later

Values made by the user.
