# Columns and beams

Cleared to build. From VisualARQ's public help, read on 14 December 2026. How they meet other objects in 3D and their
starting values were tried
in VisualARQ 3.2, on 15 December. Points marked **(to confirm)** are our reading.

A column stands at a point. A beam runs between two points. Both have a style with a profile, such as a
rectangle, a circle or an I section.

## Making a column

Command `Column`.

1. Click the point where it stands.
2. Turn it with the cursor and click again.
3. Carry on placing columns. Enter or Esc finishes.

It stands at the height of the construction plane.

## Making a beam

Command `Beam`.

1. Click the start point, then the end point. The points can have different heights, so a beam can slope.
2. Carry on drawing beams. Each starts at a new point, not at the end of the last one. Enter or Esc finishes.

`FromCurves` makes one beam from each line, and one from each piece of a polyline. The curves stay. Arcs and
other curves are skipped with one message, as for walls.

## Settings

| Setting | Column | Beam |
|---|---|---|
| Name, description, tag | Yes | Yes |
| Style | Yes | Yes |
| Load bearing | Yes, starts on | Yes, starts on |
| Profile size | From the style. One object can have its own. | The same |
| Height | From the style, which is 2700 mm in VisualARQ 3.2, as tried. One column can have its own. | No |
| Alignment | Nine places: left, centre or right, with top, middle or bottom. Starts at the centre, as tried there. | The same. Starts at the centre, as tried there. |
| Alignment offset | Two distances in the plane of the profile | The same |
| Rotation | Around its insertion point. Starts at 0, as tried there. | Roll: around its line. Starts at 0, as tried there. |
| Mirrored | Yes, starts off, as tried there | Yes |
| Elevation, Link to level | As for walls | As for walls. The elevation is that of its lower end. The windows for a new column and beam in VisualARQ 3.2 have no elevation, as tried, so that is our choice. |
| Shown, not typed | Volume | Volume, length |

## Styles

Commands `ColumnStyles` and `BeamStyles` open the same window as `WallStyles`.

- A style has a name, a kind of profile, its sizes, a material, and for columns a height.
- The kinds are those of OPO: rectangle, I section, circle, and rectangular and circular hollow section. Beams
  also have channel and angle. The window only shows the sizes that the kind uses.
- The first styles come from OPO: its default, and its examples where it has them.
- A size that is impossible, such as walls thicker than half the profile, is refused with a message.

## Editing

- Column: one control point at its insertion point, and an arrow at its top that changes its height.
- Beam: a control point at each end that moves that end, and an arrow at each end that only makes the beam
  longer or shorter.
- Moving, rotating, copying, mirroring, undo, saving and units work as for walls. Layers: Columns and Beams.
- A column stays upright. Rotating it out of the vertical does what it does for walls.

## In plans, sections and drawings

- A column that is cut shows filled. Where it stands in a wall, the wall's lines inside the column are left
  out in floor plans and plan drawings.
- A beam above the cut shows as a dash-dot line along its line. A beam that is cut shows filled.
- In sections both show like walls.
- The line between two beams of the same style that join is left out, as for walls.

## With other objects

Tried in VisualARQ 3.2, in 3D: a column cuts a wall, through all its layers. A column leaves slabs, beams, stairs and curtain
walls whole, and a beam leaves walls and slabs whole. The first version cuts nothing in 3D. See
[27-how-objects-cut-each-other.md](27-how-objects-cut-each-other.md).

## Where beams meet

VisualARQ cuts beams to fit each other when their ends are at the same place. OPO has no cut ends for beams
yet, so **the first version ends every beam square.** In VisualARQ 3.2 the cut planes start as `Auto` and the maximum extension
as 1000 mm, as tried.

## Later

Coatings, extending columns to a slab or roof, our own profiles drawn as curves, styles made of blocks, marks
at the insertion point (a triangle at the start in VisualARQ 3.2, as tried), cut ends and joints of beams, curved beams,
and columns cutting walls in 3D.
