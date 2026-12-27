# VisualARQ reference for Curva's architecture commands

The reference the architecture commands are checked against, as `rhino-reference.md` is for Rhino's commands.
The list below is copied from Curva Lite's `docs/visualarq-capabilities.md` (curva3d/curva-lite, commit ad87ff2, 13 December 2026). Curva Lite wrote it in its own words from VisualARQ's public help (help.visualarq.com).

**What this file does not hold yet:** the detailed tests Curva Lite ran in VisualARQ 3.2 (each command's prompts, options and defaults). Those are kept in Curva Lite's working copy and are to be added here, command by command, as the architecture stream reaches each one.


This is the list Curva Lite works from to match VisualARQ. It is written in our own words from
VisualARQ's public help (https://help.visualarq.com), read on 13 December 2026.

**Limits of this list**

- The help says it is up to date for VisualARQ 3.0. Newer versions have added features since.
- Some help pages are mostly pictures, so a few commands are described only briefly here.
- Nothing has been checked in the installed program yet.

**Step** is the build step in the plan: 1 first wall and door, 2 walls and openings, 3 levels and
drawings, 4 the rest of the building, 5 documentation, 6 exchange and automation.

## Shared by every object

| Capability | What it does | Step |
|---|---|---|
| Styles | Every object has a style. Changing the style changes every object that uses it. Styles can be created, duplicated, renamed, deleted when unused, imported and exported. | 2 |
| Insert dialog | Pick a style and set values while placing, with a plan and 3D preview. | 2 |
| Properties panel | Edit the selected objects' values in Rhino's own Properties panel. | 1 |
| Control points | Drag points and arrows to stretch, raise or move an object. | 1 |
| Attributes | Layer, material, colour, linetype, print width, and how the object looks when cut. Set by object, by parent or by layer. | 2 |
| Custom parameters | Add your own fields to the document, a style or one object, filtered by object type or layer. | 5 |
| Plan visibility | Hidden, shown below the cut, or also shown when overhead. | 3 |
| Custom blocks | Use a 2D block for plan and a 3D block for the model. Offered for doors, windows, openings, columns, furniture, elements and annotations. | 4 |
| Grasshopper styles | A style driven by a Grasshopper definition, with its inputs shown as properties. | 6 |
| Units | Metric and imperial, scaling styles when the units change. | 2 |

Commands: `vaProperties`, `vaStyleProperties`, `vaUpdate`, `vaProfiles`, `vaProfileFromCurve`
(also written `vaProfileFromCurves`).

## Building objects

| Object | Commands | What it does | Step |
|---|---|---|---|
| Wall | `vaWall`, `vaWallStyles`, `vaWallExtend`, `vaWallFromSolid`, `vaWallSetCustomSolid`, `vaWallSetPath` | Layered walls, straight or from curves. Automatic corners (none, miter, butt) with a sort order. Core and normal layers, wrapping at ends and openings, top and bottom offsets per layer. Extend up or down to other geometry and undo it. | 1, 2 |
| Door | `vaDoor`, `vaDoorStyles` | Swing or sliding. Frame, stop, leaves, handles, glass, muntins. Snaps into a host and cuts the opening. Opening side, how far open it is, and lists of sizes. | 1, 2 |
| Window | `vaWindow`, `vaWindowStyles` | Swing, sliding, hung, awning, hopper, fixed. As doors, plus a sill. Can sit in walls, curtain walls, slabs and roofs. | 2 |
| Opening | `vaOpening`, `vaOpeningStyles`, `vaOpeningArray` | A plain hole with an optional frame. Array copies an opening along a wall and up it. | 2 |
| Slab | `vaSlab`, `vaSlabStyles`, `vaSlabAdd`, `vaSlabSubtract`, `vaSlabSubtractStairClearance` | Layered slabs from a rectangle, three points, curves or a flat surface. Add or cut areas, including headroom over a stair. Flat, plumb or square edges. | 4 |
| Roof | `vaRoof`, `vaRoofStyles`, `vaRoofAdd`, `vaRoofSubtract`, `vaRoofChangeSlopeAngle`, `vaRoofExplode` | Shed, gable, hip and from a surface. Slope for the whole roof or each side. | 4 |
| Stair | `vaStair`, `vaStairStyles`, `vaStairClearanceContour` | Straight flights with landings, spiral, balanced steps. Treads, risers, slab, a step-comfort rule, arrow and numbers in plan. | 4 |
| Railing | `vaRailing`, `vaRailingStyles` | Rails, posts and balusters along a path, with joints and spacing rules. | 4 |
| RailingGap | — | Makes a gap in a railing, or a gate in it, or removes one. Pick the railing, then two points on it. | 4 |
| Column | `vaColumn`, `vaColumnStyles`, `vaColumnExtend` | Standard or custom profile, optional coating, insert marks, extend to geometry. | 4 |
| Beam | `vaBeam`, `vaBeamStyles` | Standard or custom profile, end cuts, automatic joints between beams. | 4 |
| Curtain wall | `vaCurtainWall`, `vaCurtainWallStyles`, `vaCurtainWallExtend` | From points, curves or surfaces. Nested grid divisions, panels, frame, mullions, supports. | 4 |
| Furniture | `vaFurniture`, `vaFurnitureStyles` | Blocks or Grasshopper objects with scale, rotation and alignment. | 5 |
| Element | `vaElement`, `vaElementStyles` | The same, for anything without its own type. | 5 |

**How objects meet.** Columns always cut walls. Where walls, slabs, roofs and stairs overlap, core
layers win over normal layers. Layers that look the same when cut merge without a line between them.

## Editing

| Command | What it does | Step |
|---|---|---|
| `vaAddSolids`, `vaSubtractSolids`, `vaExtractSolids` | Add or cut a free shape on an object while keeping it editable, and take the shape out again. | 4 |
| `vaAddInterferences`, `vaRemoveInterferences` | Let one object cut another, and undo it. | 4 |
| `vaSplit` | Split objects at points or by curves. | 2 |
| `vaFillet` | Join two objects with a fillet or chamfer. | 4 |
| `vaFlip` | Reverse an object's direction. | 2 |

## Levels, plans and sections

| Object or panel | Commands | What it does | Step |
|---|---|---|---|
| Level manager | `vaLevels`, `vaSetView` | Buildings, levels and sub-levels with height, cut plane and offsets. Hide or isolate levels, save level states, link objects to a level, building boundaries, set a view to a floor or ceiling plan. | 3 |
| Plan view | `vaPlanView`, `vaPlanViewStyles` | A 2D floor or reflected ceiling plan placed in the model, with view depth, scale and automatic update. | 3 |
| Section line | `vaSection`, `vaSections`, `vaSectionStyles`, `vaSectionAddJog`, `vaSectionRemoveJog`, `vaSectionReverse` | A cutting line with jogs, depth and marks. Can cut the 3D model live. | 3 |
| Section view | `vaSectionView`, `vaSectionViewStyles` | The 2D drawing made from a section line. | 3 |

## Documentation

| Object | Commands | What it does | Step |
|---|---|---|---|
| Space | `vaSpace`, `vaSpaceStyles`, `vaSpaceSetContour`, `vaSpatialElementSet`, `vaSpatialElementUnset` | A room found from a point, curve or surface, with name, area, perimeter and volume in a label. | 5 |
| Tag | `vaTag`, `vaTagStyles` | A label that shows any property of an object and follows it. | 5 |
| Table | `vaTable`, `vaTables`, `vaTableStyles`, `vaTableExport` | Schedules with sorting, grouping, totals and filters. Edit some values in the panel. Export to CSV or XML. | 5 |
| Annotation | `vaAnnotation`, `vaAnnotationStyles` | 2D symbols from blocks or Grasshopper. | 5 |
| Guide | `vaGuide`, `vaGuideGrid`, `vaGuideStyles` | Named grid lines. Objects placed on a guide move with it. | 5 |
| GuideGrid | `vaGuideGrid` | Grid of guides from a base point and an angle; rows and columns as a count and one spacing, or as a list of gaps, in the document unit. Letters skip I and O (SkipIO on by default, differs from VisualARQ on purpose). One undo step. | 5 |
| Opening elevation | `vaOpeningElevation`, `vaOpeningElevationStyles` | Drawings of each door and window type for a schedule. | 5 |

## Selecting

All select by type, in the step where the type arrives: `vaSelAll`, `vaSelAnnotation`, `vaSelBeam`,
`vaSelColumn`, `vaSelCurtainWall`, `vaSelDoor`, `vaSelElement`, `vaSelFurniture`, `vaSelGuide`,
`vaSelOpeningElevation`, `vaSelPlanView`, `vaSelRailing`, `vaSelRoof`, `vaSelSection`,
`vaSelSectionView`, `vaSelSlab`, `vaSelSpace`, `vaSelStair`, `vaSelTable`, `vaSelTag`, `vaSelWall`,
`vaSelWindow`. Two more match the current object: `vaSelSameStyle`, `vaSelSameType`.

## Exchange and checking

| Capability | Commands | What it does | Step |
|---|---|---|---|
| IFC | `IfcExportOptionsDialog` | Import and export, an IFC type per object or layer, extra IFC fields. | 6 |
| DWG | `vaExportToDWG` | Export one or several layouts. | 6 |
| Clashes | `vaClashes`, `vaClashTests` | Find collisions and tight clearances between two sets of objects, with a report. | 6 |
| Grasshopper components | none | Create and read every object type from Grasshopper. | 6 |

## Program

`vaHelp` and `vaAbout` have equivalents in Curva Lite. `vaLicense` does not: Curva Lite is free.
