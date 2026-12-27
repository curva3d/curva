# Files

## Curva's own file

A model is saved as a `.curva` file. It keeps the objects, layers, levels, styles, views and sheets. Open it with **Open**.

## What comes in

- **.3dm** (Rhino): **Import** reads the objects, and layers, from a Rhino file.
- **DXF**: **Import** reads lines and curves.
- **DWG**: **Import** reads drawings when this version supports the file.
- **IFC**: **Import** reads an IFC model for its walls, slabs and similar objects.

## What goes out

- **.3dm**: **Export** writes the objects for Rhino.
- **DXF**: **Export** writes lines and curves, and the dimension text on sheets.
- **PDF**: **ExportPDF** writes sheets and views.
- **IFC**: **Export** writes an IFC model.

## What does not go through

Some things do not survive a trip between formats, such as a Curva style or a sheet's layout. Check the result after an export. A file made by a newer Curva may open with a note that some of it is not known to this version.

> [Picture: the Import and Export dialogs, with the formats listed.]
