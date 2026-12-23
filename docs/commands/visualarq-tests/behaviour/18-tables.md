# Tables

From VisualARQ's public help, read on 15 December 2026. Only making one table was tried in VisualARQ 3.2 (description 35). Points marked
**(to confirm)** are our reading. The windows are in [35-table-windows.md](35-table-windows.md).

A table lists objects of the model with their values, such as a door schedule or a list of rooms with areas. It
is in a panel, and can also be put in the model or on a layout as a drawing.

## The panel

Command `Tables` opens it. At the top are the tables of the model: name, style, and whether a table is dynamic.
Below are the rows of the chosen one. The rows are always up to date.

- Buttons: new, remove, put in the model, export, styles.
- **Dynamic:** on at the start, as tried in VisualARQ 3.2. The table takes every object of the types in its style, also those made later. When it is off,
  objects are added and taken out by hand.
- **Filters** leave out objects by level, style or layer. The button shows when a filter is on.
- Click a row to highlight its objects, double-click to zoom to them. Objects selected in the model highlight
  their rows.
- Click a column header to sort by it, and again to turn the order round.
- Values that can be typed in the properties, such as name, tag, style and height, can be typed in the row too.
  Areas and other calculated values cannot.

## In the model

Command `Table` asks for a style and for dynamic or picked objects, then for the place of the top left corner.
It works in the model and on a layout. It has one control point, at that corner. `UpdateTables` brings it up to
date after changes: it does not follow the model by itself, the same as drawings.

## Styles

Command `TableStyles`. A style has:

| Part | Meaning |
|---|---|
| Types | Which kinds of objects it lists |
| Columns | In order. Each has a title and the value it shows. That value can be another one for each type. |
| Units | For each column: show the unit or not, and a point or a comma |
| Sort | One or more columns, each up or down. The first one counts most. |
| Grouping | Columns that must be equal for objects to share a row. This needs a quantity column. |
| Totals | A last row. For each column: nothing, the sum, the average, or how many different values. Text can be added around it, such as `Total: %<sum>%`. |

- The quantity column shows how many objects share a row.
- In a shared row, lengths, areas and volumes are added up. Any other value shows only when it is the same for
  all.
- Text height and line colour are part of the style too.

Styles for doors, windows and rooms come with the plug-in.

## Export

Command `TableExport`, for a table in the panel or in the model. It asks for units or not, point or comma, and
a place. It writes an Excel file or a CSV file. The file does not change afterwards.

## Later

Values made by the user.
