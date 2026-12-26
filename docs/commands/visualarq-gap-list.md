# VisualARQ gap list for Curva's architecture commands

The gap list posted in the project thread on 21 December 2026, worst first, with each item's status
as of 22 December 2026. It is measured against the capability list in `rhino-reference.md` (PR #1379)
and the per-command tests in `visualarq-documentation.md` (PR #1381). Items 10 to 14 belong to other
threads (openings, editing, columns and beams, railings, roofs) and are kept here for the record.

## Open, worst first

1. **Styles, shared by every object.** Curva has no style library: a wall's Type is only a name.
   Missing: create, duplicate, rename, delete unused, import, export, and an update that changes every
   object using a style. Also missing for all objects: attributes (layer, material, colour, print
   width, cut look), custom parameters, plan visibility, the insert dialog, select-by-type, and the
   Properties panel. Status: open; the shared-styles design belongs with the columns thread.

2. **Curtain wall.** Status: partly built on `check/curtain-plan-cut` and `check/curtain-curved-baseline`,
   not merged. One wall per run, OPO builds the corners, closed runs refused, `CurtainWallFromCurves`
   added. Missing: section drawing, arcs (waiting on the cloud check of OPO's corner posts), curtain
   styles, and windows in curtain walls.

3. **Plan view, section line and section view.** Status: open (step 3). Missing: live sections, jogs,
   reverse, depth, marks, and the drawings made from them.

4. **Levels.** Status: partly done. Missing: sub-levels, cut plane and offsets, hide and isolate, saved
   level states, linking objects to a level, building boundaries, several buildings, and the
   set-view-to-floor-plan command.

5. **Wall (main).** Status: layer data and core flags in PR #1390 (5 tests). Open: corners by style
   (mitre or butt, with a sort order), per-layer wrapping at ends and openings, `WallExtend`,
   `WallFromSolid`, `WallSetCustomSolid`, `WallSetPath` (curved path waits on opo-format/library#255),
   name, description, tag and load-bearing settings. Default height to confirm against the test notes.

6. **Door (main).** Status: open. One type only. Missing: swing and sliding styles, frame, stop,
   leaves, handles, glass and muntins, a free-standing door, alignment in the wall (interior, centre,
   exterior), horizontal and vertical alignment, elevation, aperture and maximum aperture, and lists of
   sizes. Defaults to confirm (900 by 2100 mm here; 700 by 2000 mm in Curva Lite's tests).

7. **Window (main).** Status: open. Curva has Fixed, Side and TiltTurn. Missing: sliding, hung, awning
   and hopper. The name TiltTurn is not VisualARQ's. Windows can't yet sit in curtain walls, slabs or
   roofs, and there is no elevation option.

8. **Slab (main).** Status: open. Only corner clicks or closed polylines. Missing: a rectangle, three
   points, a curve outline, a flat surface, a slab style, layers, and flat, plumb or square edges.
   Add and subtract are in PR #1370; stair clearance in PR #1354; thickness and alignment in PR #1348.

9. **Stairs (PR #1354).** Straight, L-shaped and walkline are in. Missing: spiral, balanced steps,
   straight flights with landings, the arrow and numbers in plan, and more styles than Default.

10. **Openings (PR #1369, draft).** Opening, array and FromCurves are in. Missing: opening styles, and
    the window types in item 7.

11. **Columns and beams (PR #1374).** Five profiles in. Missing: custom profiles, coating, insert marks,
    extend to geometry (`ColumnExtend`). Beams are missing end cuts, automatic joints and sloped members.

12. **Editing (PR #1370, draft).** Reverse, Flip, SlabAdd and SlabSubtract are in. Missing:
    `vaAddSolids`, `vaSubtractSolids`, `vaExtractSolids`, `vaAddInterferences` and
    `vaRemoveInterferences`. Split and Fillet are Rhino's own commands; their behaviour on walls and
    slabs still needs checking.

13. **Railings (PR #1359).** Height, post, rail and baluster options and FromCurves are in. Joints and
    spacing rules not checked yet.

14. **Roofs (PR #1365).** Roof command only; no roof styles, additions, subtractions, or slope per side.

15. **Not built at all.** Space, tag, table and schedules, annotation, guide and grid lines, opening
    elevation, furniture, element, custom blocks, DWG layout export, IFC in the VisualARQ form, clash
    checks, and Grasshopper.

## Five an architect would miss most

1. **Styles** (item 1): a change to a wall or slab type should update every object that uses it, as
   VisualARQ's style library does.
2. **Wall corners and wrapping** (item 5): a wall that meets another should join by its style, mitre
   or butt, and wrap at ends and openings per layer.
3. **Sections and plans** (item 3): a plan and a section should be live from the model, not drawn by hand.
4. **Levels** (item 4): objects should be linked to a level, with a cut plane and offsets, so that
   moving a level moves what sits on it.
5. **Curtain walls** (item 2): a glass wall with its frames, sections and windows in it, as VisualARQ builds it.
