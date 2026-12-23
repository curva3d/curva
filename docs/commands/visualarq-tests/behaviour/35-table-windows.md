# Windows for tables

From VisualARQ's public help, read on 15 December 2026. Placing a table and the tabs of its style were tried in VisualARQ 3.2 that
day, once. Points marked **(to confirm)** are our
reading. What a table shows, and how it counts, is in [18-tables.md](18-tables.md). This page is about choosing from
lists instead of typing codes.

## Placing a table

Command `Table` opens a window while it runs, as other commands do (description 25):

| Setting | Choices |
|---|---|
| Style | The table styles of the file |
| Objects | `Dynamic`, the start, as tried in VisualARQ 3.2: all objects of the types in the style, also later ones. Or `Pick`: the objects that the user selects. |
| Name, description | Free text. An empty name becomes that of the style. |
| Scale | Ours only, in the model: how many times larger than on paper |

The window of VisualARQ 3.2 has only the style and the choice of objects, and closes before the click. The rest is ours.

1. Choose. With `Pick`, select the objects and press Enter. Only objects of the types in the style can be selected.
2. Click the top left corner.

- The choices do not stay for the next table, as tried in VisualARQ 3.2: with Dynamic unticked, both after Esc at the corner point and after a table was really placed, the window opened again with Dynamic ticked. **Differs from what we had.**
- `New` in the panel opens the same window, without the click. The table is then only in the panel.
- The options on the command line stay.

## A placed table in the Properties panel

| Setting | Meaning |
|---|---|
| Name, description | Free text |
| Style | From the list |
| Dynamic | On or off. Turned off, the table keeps the objects it has now **(to confirm)**. As tried in VisualARQ 3.2, the object properties window of a placed table has only a Style tab with the list of table styles, so Dynamic cannot be changed there. Ours is our choice. |
| Scale | Ours only, in the model |

A change here also changes the table in the panel, since it is the same table. The drawing then shows the new content at once
**(to confirm)**. When objects in the model change, it still waits for `Update`.

## The panel

**Include and exclude.** Press the button, then pick objects in the model and press Enter. Objects selected before count at
once. Both buttons are off for a dynamic table.

**Filters.** From the help: they were not found in VisualARQ 3.2 by script, and need the mouse. A window with three lists: levels,
styles and layers.

- Each line has a box. A tick means that its objects are shown **(to confirm)**. All are ticked at the start.
- `Apply` shows the result and leaves the window open. `OK` applies and closes. `Cancel` goes back to the filters from before
  the window was opened **(to confirm)**.
- Levels, styles and layers that are added later are shown **(to confirm)**.

**Rows.** A click selects a cell, and a second click opens it. A value with fixed choices, such as the style, opens a list.
Others open a text box. Double-clicking an empty place clears the selection.

Right click on a row: insert table, export, add objects, remove objects, zoom to its objects, select them, unselect them,
clear the selection, edit the table style. Add and remove are off for a dynamic table.

`Styles` opens the window at the style of the chosen table.

## A new style, in steps

`New` in `TableStyles` asks, with Back and Next:

1. **Name.**
2. **Objects.** A list of types with boxes. At least one.
3. **Columns.** A list that starts empty **(to confirm)**. Add a column, type its title and choose its value.
4. **Quantity.** Whether there is a quantity column, and which columns must be equal for objects to share a row.

`Edit` in the right-click menu of a style goes through the same steps again, with what the style has. Duplicate, rename and
delete stay as they are.

## The style window

On the left are the styles, with their columns below them. A style has the tabs below.

| Tab | What is chosen |
|---|---|
| Attributes | Those of description 31 that fit: layer, visible, annotation style, colour, line type, print width, print colour |
| Types | A box for each type of object |
| Sort | `Add` puts a column in the list, with up or down. Arrows change the order. The first style of VisualARQ 3.2 for openings sorts by type, width and height, all up. |
| Grouping | A box for each column. Without a quantity column, the first tick asks whether to add one. No means that nothing is ticked. |
| Total | One switch for the last row with totals. On in that style. |

A column has these tabs:

| Tab | What is chosen |
|---|---|
| Value | A list of lines: type of object, style or `All styles`, value. `Add` makes a line for another type. |
| Units | Unit shown or not, point or comma. Only for numbers. |
| Total | None, sum, average or count, the text around it, and a border around that cell. Sum and average are off for text. |

- The value comes from a list with plain names, such as `Width`, and only has what that type has. The quantity column has no
  value to choose.
- The list starts with the values that all styles have. Values of one style only come after choosing that style. Own
  fields (description 32) are in the list too.
- Two lines for the same type: the one with a style wins over `All styles` **(to confirm)**.
- A type that is no longer ticked leaves the value lines, but a tick brings them back until the window closes. This is our
  choice.
- With Total off, the columns keep what was chosen for them **(to confirm)**.
- Columns are added, deleted and moved from the list on the left, with buttons and in the right-click menu.
- The text codes of styles from older files are read as before, and show as the lists.
- The number of decimals is that of the document. It is not in the style.

## Behaviour

Changes of a style show in the panel while the window is open. OK makes one undo step. Cancel puts all back.

## Later

Values from styles made with Grasshopper.

## Covers

- `17-tables.md`: "1. Put a table in the model or on a layout"; "2. New table in the panel"; "Command-line options and starting
  values" (style, objects); "The insert dialog"; "Settings in the properties panel"; "The Table Report panel"; "Style settings".
