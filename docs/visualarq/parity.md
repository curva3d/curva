# VisualARQ parity: where Curva stands

Set beside every VisualARQ command and option in `docs/commands/visualarq-reference.md`, as found in the code and in the branches on 27 December 2026. The command-by-command table at the end was checked on 28 December 2026 against main at 206a6ca0f and every origin/check/ branch.

**Status, in order of certainty**

- **In main:** the command or option is in `origin/main` at b75ba21e.
- **Open PR #n:** it is in an open pull request (number given).
- **Branch `name`:** a branch exists with that name, but nothing is in main or an open PR for it. Its state is not checked; a branch name is not proof of working code.
- **Missing:** no code or branch found for it.
- **Left out:** not planned, with the reason.

Nothing here is run in the app. A status says where the code is, not that it works. Statuses come from the code on main, the open PR titles, and the remote branch names.

**Main today, for the architecture commands:** walls (`wall`, `wallrectangle`, `wallfromcurves`, `wallsetpath`), doors (`door`), windows (`window`), slabs (`slab`), levels (the document functions and the Levels panel).

---

## Shared by every object

| Capability | Status | Where |
|---|---|---|
| Styles (create, duplicate, rename, delete, import, export) | Open PR #1400, #1392, #1529 | styles-storage, styles-types, styles-main-2 |
| Insert dialog with preview | Missing | |
| Properties panel for objects | In main (the OPO properties panel) | `opo_properties.rs` |
| Control points (grips) | In main since #1629 for walls, slabs, doors and windows; branches for roofs, curtain walls, stairs, furniture and sections | |
| Attributes by object, parent or layer | Missing (layers only) | |
| Custom parameters | Missing | |
| Plan visibility (hidden, below cut, overhead) | Open PR #1665 | plan-heights |
| Custom blocks | Open PR #1669 (block names) | block-names |
| Grasshopper styles | Left out: Grasshopper is not part of Curva's plan; step 6 in the reference | |
| Units, metric and imperial, styles scaled with the unit | Open PR #1658 (door and window prompts); partly in main | |

Commands: `vaProperties` (in main as the panel), `vaStyleProperties` (missing), `vaUpdate` (missing), `vaProfiles` and `vaProfileFromCurve` (missing).

---

## Walls

| Command or option | Status | Where |
|---|---|---|
| `vaWall` (layered walls, straight) | In main | `wall` |
| `vaWall` from curves | In main | `wallfromcurves` |
| `vaWall` rectangle | In main | `wallrectangle` |
| `vaWallSetPath` | In main | `wallsetpath` |
| Automatic corners (none, miter, butt) and sort order | In main, partly; a sharp corner is a lane measurement | `joins.rs` |
| Core and normal layers, wrapping, top and bottom offsets per layer | Not checked | |
| `vaWallStyles` | Open PR #1392; otherwise missing | styles-types |
| `vaWallExtend` (extend up or down to geometry, and undo) | Open PR #1480 (extend up), #1460 (follow the object above); branch `check/wall-extend` | |
| `vaWallFromSolid` | Branch `check/wall-from-solid-box` (box only) | |
| `vaWallSetCustomSolid` | Missing | |
| Split, join, trim, extend picked on screen | Open PR #1668 | walls-pick-fix |
| Flip | Open PR #1485 | wall-flip-layers |
| Drag height and flip in the view | Open PR #1445 | wall-height-flip |
| Walls reaching a level | In main for walls; the reach rule for columns and curtain walls is on branch `check/reach-kept` | |

## Slabs

| Command or option | Status | Where |
|---|---|---|
| `vaSlab` from a rectangle | In main | `slab` |
| From curves, with holes (inside, side by side, island) | In main, from the branch `check/slab-curves`; refusals for self-crossing and touching outlines on `check/slabs-polish` | |
| From three points | Not checked | |
| From a flat surface | Branch `check/slabs-polish` (partly) | |
| `vaSlabStyles` | Missing | |
| `vaSlabAdd`, `vaSlabSubtract` | Missing | |
| `vaSlabSubtractStairClearance` | Missing (needs stairs) | |
| Flat, plumb or square edges | Branch `check/slab-edges`; Open PR #1661 (newer IfcSlab with its edge cut) | |
| Edges and corners dragged, corners added and removed | Open PR #1461 | slab-handles |
| Repeat until Enter | Open PR #1452 | slab-repeat |
| Side lengths shown and typed | Open PR #1674 | slab-sides-main |

## Doors

| Command or option | Status | Where |
|---|---|---|
| `vaDoor` (swing, placed in a wall) | In main | `door` |
| Sliding doors | Not checked | |
| Frame, stop, leaves, handles, glass, muntins | Not checked | |
| Opening side, how far open | Branch `check/door-flips` | |
| `vaDoorStyles` | Missing; sizes on branch `check/door-size` | |
| Units in the prompts | Open PR #1658 | |

## Windows

| Command or option | Status | Where |
|---|---|---|
| `vaWindow` (placed in a wall) | In main | `window` |
| Window types (swing, sliding, hung, awning, hopper, fixed) | Not checked | |
| Sill and head | Branch `check/window-sill-head` | |
| `vaWindowStyles` | Missing | |
| Windows in curtain walls, slabs and roofs | Missing | |

## Openings

| Command or option | Status | Where |
|---|---|---|
| `vaOpening` | Branch `check/opening-command`; Open PR #1444 (alignment, offset, cut depth) | |
| `vaOpeningStyles` | Missing | |
| `vaOpeningArray` (along a wall and up it) | Open PR #1369 (draft, with door and window variants); branch `check/arraycrv-options` | |
| Opening gaps in model units | Open PR #1670 | |

## Columns

| Command or option | Status | Where |
|---|---|---|
| `vaColumn` (standard or custom profile) | Open PR #1374 (steps 1 and 2) | columns-and-beams-on-main |
| Covered columns and top | Branches `check/column-covered-options`, `check/column-covered-top` | |
| `vaColumnStyles` | Open PR #1410 (a named size from a style), #1503 (paste a style) | |
| `vaColumnExtend` | Branch `check/unextend-columns` (not checked) | |
| Columns cut walls | In branch `check/column-height` | |
| Columns in IFC | Open PR #1672 | |

## Beams

| Command or option | Status | Where |
|---|---|---|
| `vaBeam` (standard or custom profile) | Open PR #1374 (steps 1 and 2) | |
| End cuts and joints between beams | Open PR #1672 (beam cuts); branches `check/beam-meets-wall`, `check/beam-rows` | |
| `vaBeamStyles` | Open PR #1503 | |
| Beams on roofs | Branches `check/beams-on-roofs`, `check/beams-roofs` | |

## Stairs

| Command or option | Status | Where |
|---|---|---|
| `vaStair` (straight flights, landings) | Open PR #1549 (icon and reference row), #1443 (number of steps) | |
| Spiral and balanced steps | Branches `check/stair-spiral`, `check/stairs` | |
| Step-comfort rule, arrow and numbers in plan | Open PR #1489 (a stair's plan from above) | |
| `vaStairStyles` | Missing | |
| `vaStairClearanceContour` | Missing | |

## Railings

| Command or option | Status | Where |
|---|---|---|
| `vaRailing` (rails, posts, balusters) | Open PR #1359 (draft) | va-railing |
| Railing styles | Open PR #1448, #1449 | |
| Built from the library | Open PR #1447 | |
| Speed of the model | Open PR #1475 | |
| `vaRailingStyles` | Open PR #1448, #1449 | |
| Joints and spacing rules | Branches `check/railing-rows`, `check/railings-notes` | |

## Roofs

| Command or option | Status | Where |
|---|---|---|
| `vaRoof` (shed, gable, hip, from a surface) | Open PR #1417 (step 1), #1423 (a rectangle at any angle), #1427 (an L-shaped hip and holes): none is built locally yet | |
| `vaRoofStyles` | Open PR #1437 | roofs-style |
| `vaRoofAdd`, `vaRoofSubtract` | Missing (branch `check/roof-edit`) | |
| `vaRoofChangeSlopeAngle` | Missing | |
| `vaRoofExplode` | Missing | |
| Roofs in IFC | Open PR #1439 | |

## Curtain walls

| Command or option | Status | Where |
|---|---|---|
| `vaCurtainWall` from a straight line | Open PR #1425 | |
| From points, curves | Open PR #1401 (objects); branch `check/curtain-curves` | |
| From surfaces (a mode of the command; one wall per upright rectangle) | Branch `check/curtain-polish` (mine) | |
| Panels, count and size, lean, section drawing | Open PR #1530 | curtain-panels |
| `vaCurtainWallStyles` (frame profiles, spacing) | Open PR #1450 | |
| Nested grid divisions | Open PR #1530 (count and size); not checked further | |
| `vaCurtainWallExtend` | Branch `check/curtain-extend` (remote, not in a PR) | |

## Furniture and elements

| Command or option | Status | Where |
|---|---|---|
| `vaFurniture` (blocks, scale, rotation, alignment) | Branches `check/furniture-main`, `check/furniture-library` | |
| `vaFurnitureStyles` | Missing | |
| `vaElement`, `vaElementStyles` | Missing (one branch name only) | |

## Levels

| Command or option | Status | Where |
|---|---|---|
| Buildings, levels, sub-levels, height, cut plane and offsets | In main (the levels document and the Levels panel) | `levels.rs`, `panels/levels.rs` |
| Walls reaching the level above; kept when it goes | Branch `check/levels-polish` (frozen); `check/reach-kept` for columns and curtain walls | |
| Hide, isolate, show all | Open PR #1512 | levels-hide-isolate |
| Save level states | Branch `check/levels-main` (not in main) | |
| Buildings and boundaries | Branch `check/level-buildings` | |
| Link objects to a level | In main (`put_on_level`) | |
| `vaSetView` (floor or ceiling plan) | Missing | |
| Duplicate a level | Branch `check/level-duplicate` | |

## Sections and plans

| Command or option | Status | Where |
|---|---|---|
| `vaPlanView` (a 2D floor or reflected ceiling plan in the model) | Open PR #1667 (live plans), #1666 (plan defaults), #1665 (plan heights), #1660 (line kinds) | |
| `vaPlanViewStyles` | Missing | |
| `vaSection` (section line, jogs, depth, marks) | Open PR #1416 (viewing side, depth, reference, arrows: not built locally); branches `check/group-3-section-lines`, `check/live-sections` | |
| `vaSectionAddJog`, `vaSectionRemoveJog`, `vaSectionReverse` | Missing | |
| `vaSectionView` (the 2D drawing from a section line) | Open PR #1435 (cut outlines), #1440 (cut by layer and material); branch `check/make2d-section-view` | |
| Section cut live in the model | Branch `check/live-sections-view` | |
| `vaSectionStyles` | Missing | |

## Spaces

| Command or option | Status | Where |
|---|---|---|
| `vaSpace` (a room from a point, curve or surface) | Open PR #1617 | spaces-main |
| Name, area, perimeter and volume in a label | Open PR #1451 (for walls and slabs); branch `check/space-from-walls` | |
| `vaSpaceStyles`, `vaSpaceSetContour`, `vaSpatialElementSet`, `vaSpatialElementUnset` | Missing (space on a tag: branch `check/space-on-tag`) | |

## Tags

| Command or option | Status | Where |
|---|---|---|
| `vaTag` (a label that shows any property and follows its object) | Branches `check/tag-main`, `check/tags-main` | |
| `vaTagStyles` | Missing | |

## Tables

| Command or option | Status | Where |
|---|---|---|
| `vaTable` (schedules, sorting, grouping, totals, filters) | Branches `check/table-main`, `check/tables-main` | |
| Edit values in the panel | Branch `check/table-on-space` (not checked) | |
| `vaTables`, `vaTableStyles` | Missing | |
| `vaTableExport` (CSV or XML) | Missing | |

## Guides

| Command or option | Status | Where |
|---|---|---|
| `vaGuide` (named grid lines, objects move with them) | Branch `check/guides` | |
| `vaGuideGrid` (a grid from a base point and angle; letters skip I and O) | Branch `check/guides`; SkipIO on by default, which differs from VisualARQ on purpose | |
| `vaGuideStyles` | Missing | |
| `vaOpeningElevation`, `vaOpeningElevationStyles` (drawings of each door and window type) | Branch `check/opening-elevation` | |

## Annotation

| Command or option | Status | Where |
|---|---|---|
| `vaAnnotation` (2D symbols from blocks) | Open PR #1659 (annotation sized at a drawing scale) | |
| `vaAnnotationStyles` | Missing | |

## Grips and editing

| Command or option | Status | Where |
|---|---|---|
| `vaAddSolids`, `vaSubtractSolids`, `vaExtractSolids` | Missing | |
| `vaAddInterferences`, `vaRemoveInterferences` | Missing | |
| `vaSplit` | Open PR #1668 (walls) | |
| `vaFillet` | Branches `check/wall-fillet`, `check/fillet-timing` | |
| `vaFlip` | Open PR #1485 (walls) | |

## Selecting

| Command | Status | Where |
|---|---|---|
| `vaSelAll`, `vaSelWall`, `vaSelDoor`, `vaSelWindow`, `vaSelSlab` and the other select-by-type commands | Missing; Rhino's own selection is in main | |
| `vaSelSameStyle`, `vaSelSameType` | Missing | |

## Exchange and checking

| Capability | Status | Where |
|---|---|---|
| IFC export (an IFC type per object or layer) | Open PR #1672 (members), #1662 (flags), #1678 (crate split), #1661 (slab) | |
| IFC for roofs and any solid | Open PR #1439 (roofs), #1438 (faceted brep); not built locally | |
| DWG export of layouts | Open PR #1655 (dimension planes through DXF and DWG); spec in PR #1312 | |
| DXF and DWG version choice | Open PR #1312 (spec, draft) | |
| Sheet export | Branch `check/sheet-export-main` | |
| Clashes, with a report | Branch `check/clash` | |
| Grasshopper components | Left out: not planned for Curva (step 6) | |

## Program

| Command | Status | Where |
|---|---|---|
| `vaHelp`, `vaAbout` | Left out on purpose, as Curva has its own help and about (equivalents in Curva Lite) | |
| `vaLicense` | Left out on purpose: Curva is free, so there is no licence to manage | |

---

## Where Curva is missing or half there

Sorted by how much an architect would miss each item. Sizes are rough: S is a few days, M a week or two, L longer.

1. **Styles for every object** (walls, doors, windows, slabs, roofs, stairs, railings). Most are missing; open PRs #1392, #1400, #1437, #1450 cover some. Size L.
2. **Tables and tags**: schedules with totals and CSV export; tag styles. Branches only; export is missing. Size L.
3. **Spaces**: rooms from a point or curve, with area and perimeter. Open PR #1617; merge and check. Size S.
4. **Plan views and section views**: live plans, plan heights and the section views with jogs. Open PRs #1660, #1665, #1666, #1667, #1435, #1440; jogs missing. Size M.
5. **Roofs**: shed, gable, hip and from a surface, with add, subtract and slope change. Open PRs #1417, #1423, #1427, #1437, none built locally yet. Size L.
6. **Stairs**: flights with landings, spiral, balanced steps; styles and clearance contour missing. Open PRs #1549, #1443, #1489. Size M.
7. **Wall corners** (miter and butt) and per-layer offsets: partly in main; the sharp corner is a lane measurement. Size M.
8. **Slab add, subtract and styles**, including headroom over stairs. Missing. Size M.
9. **Attributes by object, parent or layer**, and custom parameters. Layers only in main. Size L.
10. **Select by type** (`vaSel…`). Missing. Size S.
11. **Insert dialog** with plan and 3D preview. Missing. Size M.
12. **Solids**: add, subtract and extract on an object. Missing. Size M.
13. **Railings**: draft PR #1359 plus style PRs #1448, #1449. Size M to merge.
14. **Curtain walls**: PRs #1401, #1425, #1450, #1530 open; extend on a remote branch. Size M to merge.
15. **Guides and guide grids**: branch `check/guides`. Size S.
16. **Clashes** with a report: branch `check/clash`. Size M.
17. **Export**: IFC PRs open; DWG layouts and version choice in PR #1655 and #1312. Size M.

---

## Command by command, against main and every check branch (28 December 2026)

One line per command in the reference. "In main" is registered on `origin/main` at 206a6ca0f. "On branch" names up to three `check/` branches that register it (several share one base, so a count is not a measure of work); "On a non-check branch" names the remote branch that holds it outside `check/`. "Missing" is on no remote branch at all. Options are **not checked** command by command in this pass: the option tables above are the record for options, and an option's status is not known from this table.

| Command | Reference section | Where it stands | Options |
|---|---|---|---|
| `vaAbout` | Not in a reference row | Missing | Options not checked |
| `vaAddInterferences` | Editing | Missing | Options not checked |
| `vaAddSolids` | Editing | On branch: check/arch-solids, check/arch-solids-2, check/arch-solids-review | Options not checked |
| `vaAnnotation` | Documentation | Missing | Options not checked |
| `vaAnnotationStyles` | Documentation | Missing | Options not checked |
| `vaBeam` | Building objects | On branch: check/beam-cuts, check/beam-cuts-fixes, check/beam-meets-wall, and 172 more | Options not checked |
| `vaBeamStyles` | Building objects | On a non-check branch: ui-step7d-styles | Options not checked |
| `vaClashTests` | Exchange and checking | Missing | Options not checked |
| `vaClashes` | Exchange and checking | Missing | Options not checked |
| `vaColumn` | Building objects | On branch: check/beam-cuts, check/beam-cuts-fixes, check/beam-meets-wall, and 172 more | Options not checked |
| `vaColumnExtend` | Building objects | On branch: check/beam-cuts, check/beam-cuts-fixes, check/column-height, and 23 more | Options not checked |
| `vaColumnStyles` | Building objects | On a non-check branch: ui-step7d-styles | Options not checked |
| `vaCurtainWall` | Building objects | In main | Options not checked |
| `vaCurtainWallExtend` | Building objects | Missing | Options not checked |
| `vaCurtainWallStyles` | Building objects | Missing | Options not checked |
| `vaDoor` | Building objects | In main | Options not checked |
| `vaDoorStyles` | Building objects | On a non-check branch: ui-step7d-styles | Options not checked |
| `vaElement` | Building objects | On branch: check/dimension-paper-size, check/element, check/fill-rule, and 19 more | Options not checked |
| `vaElementStyles` | Building objects | Missing | Options not checked |
| `vaExportToDWG` | Exchange and checking | Missing | Options not checked |
| `vaExtractSolids` | Editing | On branch: check/arch-solids, check/arch-solids-2, check/arch-solids-review | Options not checked |
| `vaFillet` | Editing | In main | Options not checked |
| `vaFlip` | Editing | In main | Options not checked |
| `vaFurniture` | Building objects | On branch: check/dimension-paper-size, check/fill-rule, check/furniture, and 18 more | Options not checked |
| `vaFurnitureStyles` | Building objects | Missing | Options not checked |
| `vaGuide` | Documentation | Missing | Options not checked |
| `vaGuideGrid` | Documentation | Missing | Options not checked |
| `vaGuideStyles` | Documentation | Missing | Options not checked |
| `vaHelp` | Not in a reference row | Missing | Options not checked |
| `vaLevels` | Levels, plans and sections | In main | Options not checked |
| `vaLicense` | Not in a reference row | Missing | Options not checked |
| `vaOpening` | Building objects | On branch: check/controls-railing, check/door-kind, check/furniture-main, and 28 more | Options not checked |
| `vaOpeningArray` | Building objects | On branch: check/old-visualarq-openings, check/openings-options-main, check/small-tools, and 1 more | Options not checked |
| `vaOpeningElevation` | Documentation | On branch: check/controls-railing, check/elevation-fixes, check/elevation-prompts, and 12 more | Options not checked |
| `vaOpeningElevationStyles` | Documentation | Missing | Options not checked |
| `vaOpeningStyles` | Building objects | Missing | Options not checked |
| `vaPlanView` | Levels, plans and sections | Missing | Options not checked |
| `vaPlanViewStyles` | Levels, plans and sections | Missing | Options not checked |
| `vaProfileFromCurve` | Not in a reference row | On branch: check/profiles, check/profiles-2, check/profiles-3, and 1 more | Options not checked |
| `vaProfileFromCurves` | Not in a reference row | Missing | Options not checked |
| `vaProfiles` | Not in a reference row | Missing | Options not checked |
| `vaProperties` | Not in a reference row | In main as the Properties panel (not a command) | Options not checked |
| `vaRailing` | Building objects | On branch: check/controls-railing, check/ifc-railings, check/ifc-railings-main, and 22 more | Options not checked |
| `vaRailingStyles` | Building objects | Missing | Options not checked |
| `vaRemoveInterferences` | Editing | Missing | Options not checked |
| `vaRoof` | Building objects | On branch: check/beam-cuts, check/beam-cuts-fixes, check/beam-meets-wall, and 106 more | Options not checked |
| `vaRoofAdd` | Building objects | On branch: check/beam-cuts, check/beam-cuts-fixes, check/beam-meets-wall, and 100 more | Options not checked |
| `vaRoofChangeSlopeAngle` | Building objects | On branch: check/beam-cuts, check/beam-cuts-fixes, check/beam-meets-wall, and 100 more | Options not checked |
| `vaRoofExplode` | Building objects | On branch: check/beam-cuts, check/beam-cuts-fixes, check/beam-meets-wall, and 100 more | Options not checked |
| `vaRoofStyles` | Building objects | Missing | Options not checked |
| `vaRoofSubtract` | Building objects | On branch: check/beam-cuts, check/beam-cuts-fixes, check/beam-meets-wall, and 100 more | Options not checked |
| `vaSection` | Levels, plans and sections | In main | Options not checked |
| `vaSectionAddJog` | Levels, plans and sections | On branch: check/section-line-grips, check/section-lines, check/section-lines-2, and 1 more | Options not checked |
| `vaSectionRemoveJog` | Levels, plans and sections | On branch: check/section-line-grips, check/section-lines, check/section-lines-2, and 1 more | Options not checked |
| `vaSectionReverse` | Levels, plans and sections | Missing | Options not checked |
| `vaSectionStyles` | Levels, plans and sections | Missing | Options not checked |
| `vaSectionView` | Levels, plans and sections | Missing | Options not checked |
| `vaSectionViewStyles` | Levels, plans and sections | Missing | Options not checked |
| `vaSections` | Levels, plans and sections | Missing | Options not checked |
| `vaSelAll` | Not in a reference row | In main | Options not checked |
| `vaSelAnnotation` | Not in a reference row | Missing | Options not checked |
| `vaSelBeam` | Not in a reference row | In main | Options not checked |
| `vaSelColumn` | Not in a reference row | In main | Options not checked |
| `vaSelCurtainWall` | Not in a reference row | Missing | Options not checked |
| `vaSelDoor` | Not in a reference row | On branch: check/select-by-type | Options not checked |
| `vaSelElement` | Not in a reference row | Missing | Options not checked |
| `vaSelFurniture` | Not in a reference row | Missing | Options not checked |
| `vaSelGuide` | Not in a reference row | Missing | Options not checked |
| `vaSelOpeningElevation` | Not in a reference row | Missing | Options not checked |
| `vaSelPlanView` | Not in a reference row | Missing | Options not checked |
| `vaSelRailing` | Not in a reference row | Missing | Options not checked |
| `vaSelRoof` | Not in a reference row | Missing | Options not checked |
| `vaSelSameStyle` | Not in a reference row | Missing | Options not checked |
| `vaSelSameType` | Not in a reference row | Missing | Options not checked |
| `vaSelSection` | Not in a reference row | Missing | Options not checked |
| `vaSelSectionView` | Not in a reference row | Missing | Options not checked |
| `vaSelSlab` | Not in a reference row | In main | Options not checked |
| `vaSelSpace` | Not in a reference row | Missing | Options not checked |
| `vaSelStair` | Not in a reference row | On branch: check/select-by-type | Options not checked |
| `vaSelTable` | Not in a reference row | Missing | Options not checked |
| `vaSelTag` | Not in a reference row | Missing | Options not checked |
| `vaSelWall` | Not in a reference row | In main | Options not checked |
| `vaSelWindow` | Not in a reference row | In main | Options not checked |
| `vaSetView` | Levels, plans and sections | Missing | Options not checked |
| `vaSlab` | Building objects | In main | Options not checked |
| `vaSlabAdd` | Building objects | On branch: check/old-visualarq-editing, check/shared-settings, check/slab-notes, and 6 more | Options not checked |
| `vaSlabStyles` | Building objects | On a non-check branch: ui-step7d-styles | Options not checked |
| `vaSlabSubtract` | Building objects | On branch: check/old-visualarq-editing, check/shared-settings, check/slab-notes, and 6 more | Options not checked |
| `vaSlabSubtractStairClearance` | Building objects | On branch: check/drag-refusals, check/ifc-stairs, check/ifc-stairs-main, and 59 more | Options not checked |
| `vaSpace` | Documentation | On branch: check/area-plan, check/area-plan-review, check/beam-meets-wall, and 105 more | Options not checked |
| `vaSpaceSetContour` | Documentation | On branch: check/space-edit, check/space-edit-review | Options not checked |
| `vaSpaceStyles` | Documentation | Missing | Options not checked |
| `vaSpatialElementSet` | Documentation | Missing | Options not checked |
| `vaSpatialElementUnset` | Documentation | Missing | Options not checked |
| `vaSplit` | Editing | In main | Options not checked |
| `vaStair` | Building objects | On branch: check/drag-refusals, check/ifc-stairs, check/ifc-stairs-main, and 60 more | Options not checked |
| `vaStairClearanceContour` | Building objects | On branch: check/drag-refusals, check/ifc-stairs, check/ifc-stairs-main, and 60 more | Options not checked |
| `vaStairStyles` | Building objects | Missing | Options not checked |
| `vaStyleProperties` | Not in a reference row | Missing | Options not checked |
| `vaSubtractSolids` | Editing | On branch: check/arch-solids, check/arch-solids-2, check/arch-solids-review | Options not checked |
| `vaTable` | Documentation | On branch: check/area-plan, check/area-plan-review, check/beam-meets-wall, and 66 more | Options not checked |
| `vaTableExport` | Documentation | On branch: check/beam-meets-wall, check/beams-cols, check/beams-notes, and 22 more | Options not checked |
| `vaTableStyles` | Documentation | Missing | Options not checked |
| `vaTables` | Documentation | Missing | Options not checked |
| `vaTag` | Documentation | On branch: check/beam-cuts, check/beam-cuts-fixes, check/beam-meets-wall, and 58 more | Options not checked |
| `vaTagStyles` | Documentation | Missing | Options not checked |
| `vaUpdate` | Not in a reference row | Missing | Options not checked |
| `vaWall` | Building objects | In main | Options not checked |
| `vaWallExtend` | Building objects | On branch: check/curtain-extend, check/wall-top | Options not checked |
| `vaWallFromSolid` | Building objects | On branch: check/slab-shape, check/slab-shape-review, check/slab-wall-group-build, and 4 more | Options not checked |
| `vaWallSetCustomSolid` | Building objects | Missing | Options not checked |
| `vaWallSetPath` | Building objects | In main | Options not checked |
| `vaWallStyles` | Building objects | On a non-check branch: ui-step7d-styles | Options not checked |
| `vaWindow` | Building objects | In main | Options not checked |
| `vaWindowStyles` | Building objects | On a non-check branch: ui-step7d-styles | Options not checked |

### Missing from every branch, in the order an architect would miss them

1. `vaPlanView`, `vaPlanViewStyles`: plan views placed in the model, with view depth, scale and automatic update.
2. `vaSectionView`, `vaSectionViewStyles`: the 2D drawing made from a section line.
3. `vaGuide`, `vaGuideGrid`, `vaGuideStyles`: named grid lines that placed objects move with.
4. `vaSetView`: levels and sub-levels, hiding and isolating levels, saved level states.
5. `vaExportToDWG`: export of one or several layouts (DWG is a required round trip; see the interoperability rule).
6. `vaTables`, `vaTableStyles`: schedules. (`Table` itself is on branches; the plural and the styles are not.)
7. `vaSpaceStyles`, `vaSpatialElementSet`, `vaSpatialElementUnset`: rooms from a contour, with name and area.
8. `vaTagStyles`, `vaAnnotation`, `vaAnnotationStyles`: tags that follow an object, and 2D symbols.
9. `vaSections`, `vaSectionReverse`, `vaSectionStyles`: the section line as a whole, reversing it, and its style (jogs are on branches).
10. `vaClashes`, `vaClashTests`, `vaAddInterferences`, `vaRemoveInterferences`: clashes and tight clearances, with a report.
11. `vaWallSetCustomSolid`: a wall from a custom solid.
12. `vaCurtainWallExtend`, `vaCurtainWallStyles`: curtain wall extension and styles.
13. Style managers: `vaRoofStyles`, `vaStairStyles`, `vaRailingStyles`, `vaElementStyles`, `vaFurnitureStyles`, `vaOpeningStyles`, `vaOpeningElevationStyles`, `vaAnnotationStyles`, `vaSectionViewStyles`. (Wall, door, window, column, beam and slab styles are on non-check branches.)
14. `vaProfiles`, `vaProfileFromCurves`: custom profiles for beams and columns.
15. Selection by type: `vaSelAnnotation`, `vaSelCurtainWall`, `vaSelElement`, `vaSelFurniture`, `vaSelGuide`, `vaSelOpeningElevation`, `vaSelPlanView`, `vaSelRailing`, `vaSelRoof`, `vaSelSameStyle`, `vaSelSameType`, `vaSelSection`, `vaSelSectionView`, `vaSelSpace`, `vaSelTable`, `vaSelTag`.
16. Program and UI: `vaStyleProperties`, `vaUpdate`, `vaHelp`, `vaAbout`, `vaLicense`. These may be left out; the Properties panel is in main.
