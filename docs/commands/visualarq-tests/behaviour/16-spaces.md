# Spaces

From VisualARQ's public help, read on 14 December 2026. What closes off a room, the area types and spaces from surfaces were tried in
VisualARQ 3.2 on 15 December. Points marked **(to confirm)** are our reading.

A space is a room or an area. It shows a hatch over its floor and a label with its name and area.

## Making one

Command `Space`. The panel asks for a name, an area type and a style. Then one of three ways:

- **Click inside a room.** The space fills the room. You can click more rooms; Enter finishes. The room is
  everything around the click that is closed off on all sides.
- **FromCurves.** One space for each closed, flat curve you select.
- **FromSurfaces.** One space for each flat surface you select, with its holes and at its height. Tried in VisualARQ 3.2 once.

While you move the mouse over a room, its outline shows **(to confirm)**.

### What closes off a room

- Walls, curtain walls and columns, on the same floor as the click. They can start at different heights.
- Anything else in the model that was set to do so with `SpatialElementSet`. `SpatialElementUnset` turns that
  off again. Spaces next to the object follow at once.
- Doors, windows and openings do not break the room: the wall goes on through them. Tried there with a door.
- A column or a closed ring of walls inside the room is left out of its usable area, and its outline counts in the perimeter. Tried
  there once each. The built area keeps the column in.

When the room is not closed, the space is still made. Its hatch is missing and its values show 0.

### Area type

| Type | What it measures |
|---|---|
| Usable | The floor inside the walls |
| Built | Up to the outer side of the walls around it, as tried there |

The area type cannot be changed afterwards. A new space has to be made for that.

## Settings

| Setting | Meaning |
|---|---|
| Name, description, tag, style | As for walls. The name is in the label. |
| Area type | Shown only |
| Height | Starts as the height of its level, or 3 m without levels. A space can have its own. |
| Elevation, Link to level | As for walls **(to confirm)** |
| Area, perimeter, volume | Shown, not typed |

## Styles

Command `SpaceStyles` opens the same window as `WallStyles`.

- The hatch: its pattern, scale, turn and colour, as for the cut fill of other styles.
- Show the outline in plan, and in other views. Two separate choices.
- The label: its text, text height, a border or not, and whether the hatch goes on below it.

The text of a label is typed with the values in it, such as `Area: %<area>% m²`. A space knows `name`,
`description`, `tag`, `area`, `perimeter`, `height`, `volume` and `style.name`. Numbers have as many decimals as
the model shows elsewhere. Something unknown between the signs stays as typed, so that it is easy to spot.

## Editing

- Two control points: one in the room and one on the label. Dragging the first into another room fills that
  room. Dragging the second moves only the label.
- Dragging or moving the whole space to another room does the same as dragging its first point.
- A space from a curve or a surface has the points of its outline instead of the one in the room.
- `UpdateSpaces` fills the rooms again after walls have changed. Spaces do not follow walls or columns by themselves, as tried there,
  except after `SpatialElementSet` and `SpatialElementUnset`.
- `SpaceSetOutline` gives a space another room, curve or surface. Everything else stays.
- Copying, undo, saving and units work as for walls. Layer: Spaces.

## In plans, sections and drawings

- A plan of its level shows the hatch and the label. So does a plan drawing. The hatch lies below everything
  else.
- A section does not show spaces **(to confirm)**.

## Later

Values made by the user, such as a floor finish, and a list of rooms with their areas.
