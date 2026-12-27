# Sections

Cleared to build. From VisualARQ's public help, read on 14 December 2026. Only drawing a section line was tried in
VisualARQ 3.2, on 15 December. Points marked **(to confirm)** are our reading.

## The section line

A section line is a flat line in the model that stands for a vertical cut. It says where the cut is, which way
you look and how far you see.

- Command: `SectionLine`, because Rhino already has `Section`.
- Steps: first point, next points, Enter. Then move the cursor to the side to look towards and click; the
  distance from the line is the depth. Then type the reference text. The suggested text is the next free one:
  S1, S2 and so on. VisualARQ 3.2 asks in this order too, after a window for the style, and looks towards the click, as tried twice.
  The help says the opposite. It offers no text for the reference.
- Two points give a straight section. More points give a section with jogs. **The first version is straight
  only:** it takes two points.
- It is drawn at the height of the construction plane, on a layer of its own, Sections. It shows the line, an
  arrow at both ends in the viewing direction, and the reference text at both ends. VisualARQ 3.2 draws reference A
  as A at one end and A' at the other, as tried. Ours shows the same text at both until description 37 is built.
- The line, arrows and text use our own simple shapes.

| Setting | Meaning |
|---|---|
| Reference | The text at the ends. |
| Name, Description | Free text. |
| Elevation | Height of the line itself in the model. It does not change the cut. |
| Depth | How far you see behind the line. |

- Control points: both ends, the depth, and one on the arrow that turns the viewing direction around.
- Moving, rotating, copying, undo and saving work as for walls. A copy gets the next free reference
  **(to confirm)**. Without the plug-in it opens as a normal block.
- Command `ReverseSection` turns the viewing direction around.

## The Sections panel

Command `Sections` opens a panel that can be docked, with the list of sections ordered by reference.

| Action | Result |
|---|---|
| New | Starts `SectionLine`. |
| Delete | Deletes the section line and its drawings (description 08). |
| Live section, or double-click | The active view shows the model cut at the line. Pressing again turns it off. |
| Align | The active view looks straight at the section, with the live section on. |
| Set | As Align, also zoomed to the width of the section and the height of the model. The floor plan cut of that view is turned off. |

- Selecting a row highlights the line in the model, and selecting a line highlights its row.
- The live section hides what is in front of the line, what is beyond the depth, and what is past its two ends.
  It follows at once when the line or the model changes.
- It works for one view. Other views do not change.
- Cut solids look filled, also plain closed Rhino objects.
- Section lines themselves are not shown in a live section **(to confirm)**.
- What a live section hides cannot be selected in that view, as with levels.
- Which section a view shows is kept with the view, like the floor plan cut.
- Deleting a section turns its live section off.

## Later

Live sections in layouts. Jogs and styles are in [37-section-line-styles.md](37-section-line-styles.md), section drawings in
description 08, and fills in 31.
