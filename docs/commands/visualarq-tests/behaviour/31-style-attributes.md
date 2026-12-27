# Style attributes

From VisualARQ's public help, read on 15 December 2026. The choices and starting values of the attributes were looked up
in VisualARQ 3.2 that day. Points marked **(to confirm)** are our reading.

Attributes say how an object looks: its layer, material, lines and hatch. A style has them, and so has each of its parts: a
layer of a wall, the frame of a door, the rail of a railing. In the window of every style they are on a tab `Attributes`.

## The attributes

| Group | Attribute | For |
|---|---|---|
| Basic | Layer | All |
| | Visible | All |
| Render | Material | Objects of the building |
| Seen | Colour | All |
| | Line type, and its scale | All |
| | Print colour | All |
| | Print width | All |
| Cut | Section style | Objects of the building |
| Hatch | Pattern, turn, scale, colour | Spaces only |
| Text | Annotation style, model scale, font, text height, alignment | Tags, guides, sections, tables and the like |

"Seen" is for lines in view. "Cut" is for what a plan or a section cuts through.

## The section style

It is Rhino's own section style, so a style can also take what Rhino offers:

- Hatch: pattern, scale, turn, colour, and the colour behind it **(to confirm)**.
- Outline: shown or not, its colour, line type and print width.

The user sets it in Rhino's own window for section styles.

Where it shows: floor plans with their cut on, live sections, plan and section drawings, and Rhino's own clipping planes. The
first three were tried in VisualARQ 3.2 with a wall of three layers, a slab and a column: each layer had its own hatch, and the
drawing looked as the view.
Between parts with the same hatch the line can go (description 27).

## Where a value comes from

Each attribute has its own value, or takes one from elsewhere:

| Choice | The value is that of |
|---|---|
| By object | The object in the model: what the user gave it in Rhino's Properties panel |
| By parent | What the part belongs to: for a layer its wall, for a handle its leaf. A layer of a wall then takes the section style of the Rhino layer of the wall, or the wall's own, as tried |
| By layer | The Rhino layer on which the part or object is |
| By material, by display | What Rhino means by them: the colour of the material, or the colour on the screen |
| By clipping plane | The clipping plane or section that cuts the object. When that has none, a drawing has no hatch there; the floor plan showed the hatch of the wall. Tried once |
| By projection | The attributes under "Seen". For lines that are cut **(to confirm)** |
| Its own | A value chosen here |

Not every choice is there for every attribute. This is the list for a style, as tried in VisualARQ 3.2:

| Attribute | Choices |
|---|---|
| Layer | By object, or a layer |
| Visible | By layer, by object, hidden |
| Material | By layer, by object, or a material |
| Colour | By layer, by object, by material, or a colour |
| Print colour | By layer, by object, by material, by display, or a colour |
| Line type | By object, by layer, or a line type |
| Scale of the line type | By object, or a number |
| Print width | By layer, by object, default, hairline, a width, no print |
| Section style | By layer, by object, by clipping plane, or one of its own (`Custom`) |

- A style starts with "by object" everywhere, as tried there.
- A layer of a wall or a slab also has "by parent", and starts with it. Only its material starts "by object". Tried for both. Parts of
  other styles work the same way **(to confirm)**.
- So nothing changes for existing models: an object looks like its layer, as it does now.

## Layers of parts

- A part can be on another Rhino layer than its object. It then takes the colour, the hatch and the rest from that layer, where the
  attribute says "by layer", as tried. Turning that layer off hides the part only. The wall stays, and
  still cuts and joins.
- The object itself stays on the layer where the user put it.
- A layer that does not exist yet is made when it is first needed, as in description 01. Deleting a layer that a style
  names is prevented **(to confirm)**.
- `Visible` set to hidden hides a part everywhere, such as the cavity of a wall.

## One object

- Colour, print width, material and section style of one object are set on Rhino's own pages of the Properties panel. They
  count for every part that says "by object", or "by parent" up to an object.
- One object can also have a section style of its own, on Rhino's page. It was tried with a wall, a column and a slab: it counts in
  views and drawings, for a wall for every layer that says "by parent".
- It can also come by layer, by parent or by clipping plane, as Rhino offers.
- `Clippable`: whether sections of Curva Lite cut this one object. Off means it is shown whole **(to confirm)**. Rhino's own
  clipping planes do not look at it.

## Plan visibility

A setting of each object of the building, in the group Display.

| Choice | In a floor plan with its cut on, the object |
|---|---|
| Hidden | Never shows. Tried for a beam, slabs and a window |
| Projection | Shows when it is cut or lies below the cut. This is what Curva Lite does now |
| Projection with overhead | Shows also above the cut, as long as it is inside the level. Tried for a beam, a slab and a window |

What an object starts with, as tried in VisualARQ 3.2: beams, slabs and stairs with "projection with overhead"; walls, columns, doors,
windows, openings, curtain walls and railings with "projection". Roofs start with "projection with overhead". Ours shows nothing
above the cut until this is built, so beams and slabs of plans that exist will then show more.

- What is above the cut shows as seen from above, as if it lay below, in its own lines: the `Overhead` attributes.
- Those are one set for the whole file, in Rhino's Document Properties: colour, line type, print colour, print width
  **(to confirm)**. In a new model of VisualARQ 3.2 these lines are thin, black and continuous, in the view and in the drawing. Ours
  start dashed, which is our choice.
- A slab below the level shows too, unless it is hidden.
- A window above the cut that shows "with overhead" gives only its outline, with sill and handle, over a wall that is drawn whole.
  It shows no swing. With "projection" it does not show at all.
- For beams, roofs, high cupboards and roof windows.
- A stair keeps its own rule: its upper part shows dashed (description 12).
- Plan drawings do the same.

Doors, windows and openings have one more:

| Plan cut elevation | Cut at |
|---|---|
| By level, the start, as tried in VisualARQ 3.2 | The height of the level's cut |
| Middle | The middle of its own height. So a high window shows in plan, with its swing. Tried |
| A height | The height that is typed, as a height in the model. Tried with 2000 for a window from 1800 to 2400 |

At that place the wall is drawn with the hole as well, as tried in a plan drawing.

The insert window of VisualARQ 3.2 offers only the first two, as tried. A height can be typed in the window of the properties.
Plan visibility and isocurves are not in the insert window for doors, windows and openings, as tried. They are
only in the properties.

## Isocurves

Two settings of each object of the building, in the group Display: show them or not, and how dense. They are Rhino's thin lines
on curved faces. When the view shows none, they only appear while the object is selected. They matter little for flat walls, and come
last.

## Drawings

Plan and section drawings have the same two groups once more, as overrides: one for what is seen, one for what is cut.
Each attribute starts as `No override`, and then keeps what the object has.

Parts of a drawing keep the layer, colour, line type and print width that they have in the model.

## Behaviour

- A change in a style shows in the model while the window is open. OK makes it one undo step. Cancel puts all back.
- Changes of looks do not work out any shape again, except where lines between parts come or go.
- Styles that travel to another file take their layers, materials, line types and hatches along.
- Without the plug-in the file keeps these looks.

## Later

Attributes from a Grasshopper style.

## Covers

- `08-common.md`: "Display settings of each object"; "Attributes of a style and of each part"; "Options" (look of what is above the
  cut); "In plans, sections and drawings".
- `01-walls.md`, `02-doors.md`, `03-windows.md`, `04-openings.md`, `07-slabs.md`: "Display", "The style" and "Each layer" where they name
  attributes, hatches, isocurves, plan visibility and plan cut elevation.
- `06-sections-and-drawings.md`: "Section styles of objects"; "Style settings" (overrides); "What the drawings show" (layers, hatches,
  above the cut).
- `09-columns.md` to `13-curtain-walls.md`, `14-roofs.md`: "Settings in the properties panel" (isocurves, plan visibility) and "Style
  settings" (attributes).
- `15-spaces.md`, `16-tags.md`, `17-tables.md`, `18-guides.md`: "Style settings" (attributes).
