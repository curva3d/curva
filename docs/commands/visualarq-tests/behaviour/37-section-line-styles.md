# Section lines: jogs and styles

From VisualARQ's public help, read on 15 December 2026. Drawing a line, a drawing from a line with jogs, and the arrows were tried in
VisualARQ 3.2 that day. Points
marked **(to confirm)** are our reading. The straight section line and the panel are in [07-sections.md](07-sections.md).

## Jogs

A jog is a step in the section line, so that one section goes through two rooms that are not in line.

**While drawing.** `SectionLine` opens a window for the style, then takes two or more points. Enter ends the line. Then come one
click for the depth and the side, and the reference. This is the order of VisualARQ 3.2, as tried.

- The pieces can have any angle, as tried in VisualARQ 3.2. A line that crosses itself is refused, which is our choice.
- The viewing direction is square to the first piece **(to confirm)**.

**Adding one.** Command `SectionAddJog`, also in the right-click menu:

1. Select a section line.
2. Click near it. A new point comes at the nearest place on the line.

The line looks the same at first. The jog appears when its point is dragged. The help speaks of one click; whether the command
goes on until Enter: as tried in VisualARQ 3.2, the command asks for one point ("Select point") and ends after it. For the next
jog it is run again. A section line that is selected before the command is used at once. With nothing selected it asks for a
section, and the `_SelID` way of Rhino works there too.

**Removing one.** Command `SectionRemoveJog`: select a section line, then click near a point. The nearest one goes, and its
neighbours are joined by a straight line. The two ends cannot be removed **(to confirm)**.

**What is cut.**

- Each piece cuts the model upright along itself, between its two ends.
- Pieces that run in the viewing direction cut nothing to see. They only join the others, and no line is drawn there, as tried in
  VisualARQ 3.2 once.
- The depth is measured from the first piece, for all pieces **(to confirm)**.
- In a live section everything stays at its real place. In a section drawing the pieces are side by side as seen in the viewing
  direction, not unfolded, as tried there once.
- `Align` and `Set` look straight at the first piece.

## Control points

| Point | What it does |
|---|---|
| Each end and each jog | Moves that point. The others stay. |
| Depth | As before |
| Arrow | Turns the viewing direction around |
| Reference text, one at each end | Moves that text. It keeps its place beside the end when the line changes **(to confirm)**. |

## Styles

Every section line has a `Style`, in the window of `SectionLine` and in its properties. Command `SectionStyles` opens the same
window as `WallStyles`: new, duplicate, rename, and delete when no section line uses it. Section lines from older files get a
style that looks as they do now.

**Attributes.** Those of description 31 that fit: layer, visible, colour, line type and its scale, print colour, print width,
annotation style, text height and alignment.

**Arrow.** The same at both ends. VisualARQ 3.2 has these kinds, as tried, with two sorts of ribbon:

| Shape | Looks like |
|---|---|
| None | Only the line and the text |
| Triangle | A triangle pointing in the viewing direction. The start, as ours is now |
| Arrow | An open arrow **(to confirm)** |
| Ribbon, upright or level | A band with an arrow point. Which way each one lies **(to confirm)** |
| Line | A short line in the viewing direction |
| Circle | A circle at the end, for the text to stand in |
| Block | A block from the file |

| Setting | Meaning |
|---|---|
| Size | Of the arrow, in the units of the file. Starts at 500 mm. Both tried in VisualARQ 3.2. A triangle is twice as wide as high there. |
| Offset | The distance from the line to the arrow, square to the line. Starts at 500 mm. Both tried there. Only for triangle, arrow and ribbon |
| Filled | On or off. Not for `Line`, `None` and a block, as there |
| Mirrored | Only for a block: the one at the end of the line is the mirror image of the one at the start |

- A block stands with its base point at the end of the line. Its upward direction turns to the viewing direction
  **(to confirm)**. Size makes it larger or smaller; 1 is as drawn **(to confirm)**.
- A block that a style uses cannot be deleted in Rhino without a warning. If it is gone, a triangle shows. This is our choice.
- The shapes are drawn by us, not copied.

**Text.** One for the start and one for the end. The start has `%<referenceText>%`, which shows the reference. In the first
style the end has the same with a mark after it, `%<referenceText>%'`, so that reference A shows as A and A', as tried in
VisualARQ 3.2. Other text can
stand around it, such as `%<referenceText>% / A-201`. An empty text shows nothing at that end. Other values and own fields
(description 32) work too **(to confirm)**.

The texts can be read from above, whatever way the line runs **(to confirm)**.

## Later

Own fields on section lines come with step 28 of the build order.

## Covers

- `06-sections-and-drawings.md`, under "Section lines": "Commands and buttons" (styles, jogs); "Ways of making it" (more points);
  "The insert dialog" (style); "Settings in the properties panel" (style); "Style settings"; "Control points and arrows"; "Add a
  jog"; "Remove a jog"; "The section panel" (align with jogs).
