# Plan and section drawings

Cleared to build. From VisualARQ's public help on plan views, read on 14 December 2026. Making a plan and a section was tried in
VisualARQ 3.2 on 15 December. Points marked **(to confirm)** are our reading.

A drawing is one flat object in the model: the linework and fills of a floor plan or a section, made from the
3D model. It can be placed anywhere, printed, and put in a layout. It is made once and then updated when asked,
so it is not a live view.

## Making one

- `PlanDrawing`: choose a level, give two corners of the area to include, then the point where the drawing goes.
- `SectionDrawing`: choose a section line, then the point where the drawing goes.
- The drawing lies flat on the construction plane, on the current layer, at true size.
- VisualARQ 3.2 asks for the style first, then in a second window for a floor or ceiling plan and the level, as tried once. No
  level is chosen there at the start. Ours starts with the current one, which is our choice.

## What it shows

- **Cut:** the outline of everything that is cut, with a heavier line, and a fill. Wall layers show as lines.
- **Beyond the cut:** the visible edges behind or below it, with a thinner line. Hidden edges are left out.
- Doors in a plan show their open leaf and swing. Openings show as a gap.
- Plain Rhino objects are drawn too. Objects that are hidden, or on a layer that is off or does not print, are
  left out.
- Other drawings and section lines are left out **(to confirm)**.
- The title is shown under the drawing. It starts as the name of the level. For a section with the reference A it starts as
  `A - A'`, as tried in VisualARQ 3.2 once. Ours was built with the reference alone.

| Setting | Meaning |
|---|---|
| Title, Name, Description | Text. |
| Level, or Section | What is drawn. It can be changed. |
| Cut plane height | Follows the level, or a height of its own. Plans only. |
| View depth | Plans only. Level: down to the level itself. Level below: one level further. Unlimited: everything below the cut. No projection: only what is cut. Starts at Unlimited, so that a plan drawing shows what the live floor plan shows. Our choice; where VisualARQ starts is **(to confirm)**. |
| Show boundary | Shows or hides the area of a plan. Starts on, as tried in VisualARQ 3.2 once. Ours was built with off. |

## Updating

- `UpdateDrawings` makes the selected drawings again, or all of them when none is selected. One undo step.
- A drawing that is out of date says so in its properties. It is never changed without being asked.
- Deleting a section line deletes its drawings too, as tried in VisualARQ 3.2 once. It is one undo step, and the command line says how
  many drawings went. Ours was built to keep them.
- A drawing whose level was deleted stays as it is and cannot be updated. A message says why. What VisualARQ does then
  **(to confirm)**.
- A plan does not follow a wall that changes, as tried there once.
- Control points: the corners of the area of a plan. After dragging one, that drawing is made again.
- Moving, rotating, copying, undo and saving work as for other objects. Without the plug-in a drawing opens as a
  normal block with lines and fills.
- Making a drawing of a large model can be cancelled with Esc, and then nothing changes.

## Later

Scale, ceiling plans, areas from a curve, styles for drawings, fills by material, automatic updates.
