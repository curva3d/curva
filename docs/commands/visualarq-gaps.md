# VisualARQ gaps: where each command stands

Checked on 27 December 2026 against `origin/main`, the open pull requests and every remote branch that
registers commands. Each command in [visualarq-reference.md](visualarq-reference.md) is listed once
with one status:

- **On main**: Curva registers a command of that name on `main`.
- **In an open PR**: the command's name, or the feature it names, is in an open pull request (the number is given).
- **On a check branch**: a branch that is not merged and not an open PR registers the name. Stale branches
  can still hold old copies, so this is evidence that the work was started, not that it is finished.
- **Not found**: no registered command has the name, and no open PR title or branch names the feature.

Names are matched exactly, as `recipe!("Name")`, and then by keyword in every recipe name across all
remote branches. Curva drops the `va` prefix (`vaWall` is `Wall`).

**Not checked:** the options of each command. The reference names the commands and what they do, but
not their options; those are in `docs/commands/visualarq-tests/`. An option-by-option check needs that
list, and is not in this file.

## On main

| VisualARQ | Curva | Note |
|---|---|---|
| vaWall, vaWallFromCurves | Wall, WallFromCurves, WallRectangle | |
| vaWallSetPath | WallSetPath | |
| vaDoor | Door | |
| vaWindow | Window | |
| vaSlab | Slab | |
| vaSection | Section | |
| vaSelWindow | SelWindow | |
| vaFillet | Fillet | Curves only: the architecture fillet of objects is not found. |
| vaSplit | Split | Rhino's split on main. Walls split is in #1668. |
| vaGuide | Guide | Merged in #1478 (a labelled reference line). |
| vaGuideGrid | GuideGrid | On main (annotate/guide_grid.rs). |
| vaPlanView, live plans | live plans | Live plans on main (curva-app plan_pages.rs, docs/specs/live-plans.md). The coordinator's mapping: a floor plan per level and saved views. |
| Styles panel and shared styles | Style panel | On main (curva-app style_panel). Per-kind styles are in the open PRs above. |

## In an open PR

| VisualARQ | Where | Note |
|---|---|---|
| vaWallExtend | #1480 (extend up), check/wall-top | |
| vaWallFromSolid | #1688 (walls from boxes) | |
| vaWallSplit, Join, Trim, Extend | #1668 | Walls: split, join, trim and extend pick walls on screen. |
| vaFlip | #1485 (WallFlip) | Walls only. |
| vaProperties | #1676 | The Properties panel: one row per value. |
| vaLevels | #1512 (hide and isolate), #1681 (cut height) | The level manager as a whole is not found. |
| Styles of walls, slabs, roofs | #1392, #1400, #1407, #1418, #1437, #1446 | |
| Styles of columns and beams | #1410, #1414, #1503 | |
| Styles of railings | #1448, #1449 | |
| Styles of curtain walls | #1450 | |
| Styles panel | #1420 (spec), #1421 (logic) | For every kind. |
| vaRoof | roofs-step-2, roofs-step3, roofs-style (#1437) | |
| vaStair, vaStairClearanceContour | #1549, #1489 | |
| vaRailing | va-railing (#1449) | |
| vaColumn, vaBeam | member PRs (#1503, #1414, #1410) | |
| vaCurtainWall | #1693, #1702, #1530 | |
| vaOpening, vaOpeningArray | va-openings | |
| vaSlabAdd, vaSlabSubtract | va-editing | |
| vaSelWall, vaSelBeam, vaSelColumn, vaSelSlab, vaSelDoor, vaSelStair | #1695 (select by type) | |
| vaSpace (rooms) | #1617 | Its other commands are not found. |
| vaIfcExport | #1686, #1691, #1672 | IFC import and export. No command named IfcExport. |
| vaSubtractSolids etc., see below | none | |

## On a check branch (no open PR)

| VisualARQ | Branch | Note |
|---|---|---|
| vaTable | check/area-plan, check/legend-on-tables, check/flat-schedule | Table on those branches. |
| vaTag | check/beam-cuts, check/height-marks | |
| vaSectionAddJog, vaSectionRemoveJog | check/section-lines, check/section-lines-2, check/section-line-grips | |
| vaRoofAdd, vaRoofSubtract, vaRoofChangeSlopeAngle, vaRoofExplode | check/beam-cuts, check/beam-meets-wall | Found by name only. |
| vaColumnExtend | check/column-height, check/beam-cuts | |
| vaSlabSubtractStairClearance | va-stair | |

## Not found

Each of these is not registered on main, not in an open PR title, and not registered on any remote branch
under this name or a keyword match.

**Styles of kinds without a PR:** vaDoorStyles, vaWindowStyles, vaOpeningStyles, vaStairStyles,
vaSpaceStyles, vaTagStyles, vaTableStyles, vaAnnotationStyles, vaGuideStyles, vaOpeningElevationStyles,
vaPlanViewStyles, vaSectionStyles, vaSectionViewStyles.

**Objects and their commands:** vaGuideStyles, vaSetView,
vaSection (plural: vaSections), vaSectionReverse, vaAnnotation, vaFurniture,
vaFurnitureStyles, vaElement, vaElementStyles, vaOpeningElevation, vaTable (plural), vaTableExport,
vaSpaceSetContour, vaSpatialElementSet, vaSpatialElementUnset, vaCurtainWallExtend, vaWallSetCustomSolid,
vaProfiles, vaProfileFromCurve, vaStyleProperties, vaUpdate.

**Solids and interferences:** vaAddSolids, vaSubtractSolids, vaExtractSolids, vaAddInterferences,
vaRemoveInterferences.

**Selecting:** vaSelAll, vaSelAnnotation, vaSelCurtainWall, vaSelElement, vaSelFurniture, vaSelGuide,
vaSelOpeningElevation, vaSelPlanView, vaSelRailing, vaSelRoof, vaSelSection, vaSelSectionView, vaSelSpace,
vaSelTable, vaSelTag, vaSelSameStyle, vaSelSameType.

**Exchange and checks:** vaExportToDWG, vaClashes, vaClashTests.

Corrections after the coordinator's note (27 December): guides and the guide grid are on main; plan views are live plans on main; styles have a panel on main. The coordinator also named these, but I have not confirmed them on main: a furniture command and library objects (#1693's thread), section views (SectionLine and check/section-view-app), and table export (CSV export and Tables). Until they are confirmed they stay here.

## Missing, by how often an architect would need them

1. Solids joined to architecture (vaAddSolids, vaSubtractSolids, vaExtractSolids) for walls, slabs, roofs and columns: the first to build, on check/arch-solids.
2. Clashes (vaClashes, vaClashTests): the second.
3. Furniture and elements (vaFurniture, vaElement): to confirm on main first.
4. Section views (vaSectionView): to confirm on main first.
5. Table export (vaTableExport): to confirm on main first.
6. Interferences (vaAddInterferences, vaRemoveInterferences).
7. Annotation symbols (vaAnnotation), and the selecting commands above.
