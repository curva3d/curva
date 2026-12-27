# Plans, sections and sheets

## Make2D: flat drawings

Type **Make2D** to draw the model as a flat view, such as a plan or an elevation, as the view sees it. The result is lines you can place on a sheet.

## Sections

Type **SectionLine** and draw a line across the model on the plan. The line makes a section view. Click the line's direction to choose which side is kept. **Section** cuts surfaces and solids with an upright plane, and **SectionDraw** draws what the section line sees, cut and beyond.

## Sheets

A sheet is a sheet of paper beside the model. Type **Layout** to add one: choose the paper, such as A3, and its orientation. A sheet can hold **Details**, each a window that shows the model at a scale such as 1:50.

- **Detail**: draw a frame on a sheet, then choose the view and its scale.
- **TitleBlock**: place the title block on a sheet.
- **ScaleBar**: show the scale of a detail.
- **NorthArrow**: show north.
- **SheetIndex**: list the sheets.
- **NumberSheets**: number all the sheets at once, from a prefix and a first number.
- **Layouts**: open the Layouts panel to order and rename sheets.

> [Picture: a sheet in the Layouts panel with two details, a scale bar and a title block.]

## Printing and PDF

Type **Print** to open the Print panel, and choose the sheets. Each detail prints at its own scale, and each sheet at its paper size. Type **ExportPDF** to save the chosen sheets or views as one PDF.

## Dimensions on a sheet

A dimension placed on a sheet measures through a detail when both its points are in one parallel detail. It then shows the length of the model, not the length on the paper. A dimension over empty paper shows paper millimeters.

## DXF

Type **Export** to write the model in another format, including DXF. Use **ExportSelected** to write only the chosen objects.
