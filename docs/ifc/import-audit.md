# IFC import: what main does with an IFC file

Read on `main` (b26927e1e). Checked: `crates/curva-architecture/src/ifc_format.rs` (its header says
"IFC is an export only: nothing opens or imports an `.ifc` file"), `crates/curva-commands/src/commands/files/import_export.rs`
(its header lists the formats `Open` and `Import` read: `.3dm`, `.dxf`, `.dwg` and `.skp`), and
`crates/curva-ifc/src` (the STEP writer only; there is no STEP reader).

## Finding

Main has no IFC importer. An `.ifc` file from Revit, Archicad or any other program cannot become
Curva objects: no class is read, nothing is placed, no units are converted, no storeys become levels,
and no property set or type is kept. I did not trace the exact message an unlisted extension gets
when it is opened; the import list in `import_export.rs` does not contain `.ifc`, so it is refused
there rather than read.

Nothing is dropped silently by an import, because no import happens. The gap is the other way round:
the user gets no model from the file at all.

## What an importer would meet (to design it, not yet built)

| Item | What Revit and Archicad files carry | What Curva would need |
|---|---|---|
| Classes | `IfcWall`, `IfcWallStandardCase`, `IfcSlab`, `IfcDoor`, `IfcWindow`, `IfcColumn`, `IfcBeam`, `IfcRoof`, `IfcStair`, `IfcRailing`, `IfcCurtainWall`, `IfcSpace`, `IfcFurniture`, `IfcBuildingElementProxy`, `IfcOpeningElement` | a map from each class to a Curva kind; a proxy becomes a plain solid, and every class with no map is reported |
| Walls and slabs as objects | a wall's path and its extrusion, or its swept solid; a slab's profile with voids | a wall or slab object, with its size and type, not a plain solid; this needs the path recovered from the geometry |
| Doors and windows | `IfcOpeningElement` filled by `IfcDoor` or `IfcWindow` | the opening cut in its wall, the door or window placed in it, with its size and type |
| Units | `IfcSIUNIT` with prefixes; `IfcConversionBasedUnit` (feet, inches) from some exports | convert every length to the model's unit; report the file's unit |
| Storeys | `IfcBuildingStorey` with an elevation; `IfcRelAggregates` for site and building | one level per storey, at its elevation |
| Placement | `IfcLocalPlacement` chains; `IfcMapConversion` for a georeferenced file, far from the origin | resolve the chain; bring the model near the origin and say by how much it moved |
| Colours | `IfcStyledItem`, `IfcSurfaceStyle`, `IfcColourRgb` | object colour, where the class maps |
| Types | `IfcWallType`, `IfcDoorType`, `IfcRelDefinesByType` | the Curva type, by name |
| Property sets and quantities | `IfcPropertySet`, `IfcElementQuantity` | kept as user text, or read for the schedule |

## Lost without a word

Everything in the file: no import takes place, so nothing is listed as left out. Once an importer
exists, each class it does not map, and each set it does not read, must be counted in the import
report, as the export already lists what it leaves out.

## Faults to fix

None: there is no importer to fault. The first job is the importer itself, which is a larger
piece of work (a STEP reader, then the mapping above). The export's test files are the natural
starting fixtures.
