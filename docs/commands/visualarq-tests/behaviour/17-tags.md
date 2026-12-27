# Tags

From VisualARQ's public help, read on 14 December 2026. The window of the tag styles, and one tag on a door, were tried in VisualARQ 3.2
on 15 December. Points marked **(to confirm)** are our reading.

A tag is a small label next to an object. It shows something about that object, such as `D3` or its width, and
changes when the object does.

## Making one

Command `Tag`. The panel asks for a style.

- Select objects. Each gets a tag beside it, at a distance that the command picks. Objects selected before the
  command count too.
- **Point.** Pick one object, then click where its tag goes. Repeat for more; Enter finishes.

Every object of Curva Lite can have a tag. An object can have more than one.

## Settings

| Setting | Meaning |
|---|---|
| Name, description, style | As for walls |
| Position | Shown and typed as X, Y and Z |
| Fixed position | Off at the start. When off, the tag moves with its object and keeps its distance. When on, it stays. |
| Orientation | Horizontal, vertical, or aligned with the object's path |
| Text | Starts as the style's text. A tag can have its own. |

## The text

Typed with the values in it, as in the label of a space. In the text of one tag, values of its object start with
`element.`, such as `Door %<element.tag>%`. In the style they are written without it, such as `%<width>%`. Both
forms work in both places. `\n` starts a new line.

| Value | For |
|---|---|
| `name`, `description`, `tag`, `style.name`, `elevation` | Every object |
| `height`, `width`, `length`, `area`, `volume` | Objects that have it |
| `profile.width`, `profile.height` | Columns and beams |
| `layerThicknesses[0]`, `layerTopOffsets[0]`, `layerBottomOffsets[0]` | Walls. The first layer is 0. |

A value that the object does not have, or that is empty, shows nothing.

## Styles

Command `TagStyles` opens the same window as `WallStyles`. A style has a text, a text height and a frame: none, rounded, rectangle
or hexagon, or a block. These are the five of VisualARQ 3.2, as tried, and rounded is the start. Its first style shows
`%<element.tag>%`. A style for doors and windows that shows `tag` comes with the plug-in.

A style also has a font, from the fonts of the computer (the start is Arial), and the alignment of its lines: left, centre or right. The centre is the start, as the lines were before.

**Frame from a block.** With `From block`, the style shows a list of the blocks in the file.

- The block is drawn flat around the text. The middle of the text is at the base point of the block **(to confirm)**.
- The block keeps the size it was drawn at, and does not grow with the text **(to confirm)**. The ready frames do grow.
- VisualARQ has a switch `Uniform scaling` below the block, which cannot be used with a rounded frame, as tried. What it does
  **(to confirm)**. Ours has a scale, which starts at 1.
- It turns with the orientation of the tag.
- The text of the tag comes on top. Text inside the block stays as drawn.
- Changing the block in Rhino changes all tags with it. When the block is gone, the tag has no frame.
- Only the lines, hatches and text of a block count. Solids in it are left out, which is our choice.
- The frame can only be chosen when the file has a block.

## Editing

- A tag has no control points. Moving it changes its place beside the object.
- Moving the object moves its tag, and deleting the object deletes its tag. Copying an object together with its tag gives a tag
  that belongs to the copy. A copy of the object alone has no tag. Tried in VisualARQ 3.2 with a door.
- Undo, saving and units work as for walls. Layer: Tags.

## In plans, sections and drawings

- Tags lie flat and can be read from above. Elevations and sections do not show them.
- A plan shows only the tags of objects on its level. So does a plan drawing.

## Later

Values made by the user.
