# Files

## Curva's own file

A model is saved as a `.curva` file. It keeps the objects, layers, levels, styles, views and sheets. Open it with **Open**.

## What comes in

- **.3dm** (Rhino), **DXF**, **DWG**, **IFC** and **SketchUp .skp** (read only): **Import** reads them. Check what came in, since some kinds of object may not come through yet.

## What goes out

- **.3dm**, **DXF**, **DWG**, **IFC**, **STEP** (.stp), **STL**, **OBJ**, **PLY** and **SVG**: **Export** writes them. A DWG asks which AutoCAD version to write, from 2000 to 2018. **ExportSelected** writes only the chosen objects. DXF text on sheets is being checked in this version.
- **PDF**: **ExportPDF** writes sheets and views.

## What does not go through

Some things do not survive a trip between formats, such as a Curva style or a sheet's layout. Check the result after an export. A file made by a newer Curva may open with a note that some of it is not known to this version.

> [Picture: the Import and Export dialogs, with the formats listed.]
