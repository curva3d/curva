# VisualARQ gap list for Curva's architecture commands

The gap list posted in the project thread on 21 December 2026, worst first. Each item says where it stands:
**on main**, **on branch** `name` (not merged), or **open** (no code yet, or a PR still open). Updated 23 December 2026.
Measured against the capability list in `rhino-reference.md` and the per-command tests in `visualarq-reference.md`.
Items 10 to 14 belong to other threads (openings, editing, columns and beams, railings, roofs) and are kept here for the record.

## Open, worst first

1. **Styles, shared by every object.** Open. Curva has no style library: a wall's Type is only a name.
   Missing: create, duplicate, rename, delete unused, import, export, and an update that changes every
   object using a style. Also missing for all objects: attributes (layer, material, colour, print width,
   cut look), custom parameters, plan visibility, the insert dialog, select-by-type, and the Properties panel.
   Matching a wall's or door's own settings to others of its type is on `check/match-architecture` (not merged).
   The shared-styles design belongs with the columns thread.

2. **Curtain wall.** Partly. On `check/curtain-steps-2-5` (not merged; it contains `check/curtain-plan-cut`,
   which passes the cloud run except for its icon, waiting on #1506): one wall per run, OPO builds the corners,
   closed runs refused, `CurtainWallFromCurves`, arc joints (untested). Its icon is on
   `check/icons-split-join-curtain`. Missing: section drawing, curtain styles, and windows in curtain walls.

3. **Plan view, section line and section view.** Open (step 3). Missing: live sections, jogs, reverse, depth,
   marks, and the drawings made from them.

4. **Levels.** Partly. On `check/levels-hide-isolate` (not merged): hide, isolate and show all, with the
   current level always shown. On `check/levels-floor-plan` (not merged): a Floor plan button per level, a plain
   top view for each; a level's own saved view waits for `check/views-tidy`. On `check/level-cut` (not merged):
   the cut field, which does nothing until the view cut lands. Missing: sub-levels, offsets, saved level states,
   linking objects to a level, building boundaries, several buildings.

5. **Wall (main).** Partly. On main: `WallSetPath` (the curved path waits on opo-format/library#255). Open PR #1390
   (layer data and core flags, 5 tests) is not merged. On `check/wall-split` (not merged): `WallSplit`
   and `WallJoin`, with tests for openings, undo and the round trip; they were written without a build on this PC.
   Open PRs, blocked: #1480 (extend up to the level above, and unextend) and #1485 (Flip, and the layer list's
   inside and outside). Missing: corners by style (mitre or butt, with a sort order), per-layer wrapping at ends
   and openings, `WallExtend` (waits for #1480), `WallFromSolid`, `WallSetCustomSolid`, name, description, tag
   and load-bearing settings. Default height to confirm against the test notes.
   **Waiting for OPO:** corners by style and per-layer wrapping (opo-format/library#275, open); `WallFromSolid` and
   `WallSetCustomSolid` (a body input on IfcWall; the request is drafted at `docs/opo-requests/wall-from-solid.md` on
   `check/wall-from-solid`, not filed, waiting for the owner). **Waiting for a PR:** `WallExtend` (#1480).

6. **Door (main).** Open. One type only. Matching a door's size to another door is on `check/match-architecture`,
   refused where it would not fit its wall. Missing: swing and sliding styles, frame, stop, leaves, handles, glass
   and muntins, a free-standing door, alignment in the wall (interior, centre, exterior), horizontal and vertical
   alignment, elevation, aperture and maximum aperture, and lists of sizes. Defaults to confirm (900 by 2100 mm
   here; 700 by 2000 mm in Curva Lite's tests).

7. **Window (main).** Open. Curva has Fixed, Side and TiltTurn. Missing: sliding, hung, awning and hopper. The name
   TiltTurn is not VisualARQ's. Windows can't yet sit in curtain walls, slabs or roofs, and there is no elevation option.

8. **Slab (main).** Open. Only corner clicks or closed polylines. Open PR #1461 (drag an edge, add and remove corners;
   unstable). True curved edges are not started. `check/slab-curved-boundary` (96-side sampling) will not go in.
   Missing: a rectangle, three points, a curve outline, a flat surface, a slab style, layers, and flat, plumb or square
   edges. Add and subtract are in PR #1370 (open, draft); thickness and alignment in PR #1348 (open).
   **Waiting for OPO:** flat, plumb or square edges (opo-format/library#599, open; #145 closed for sloped slabs).
   Curved edges: no OPO issue found yet for a curved slab boundary, so this needs a check before any work.

9. **Stairs.** Not on main. PR #1354 (straight, L-shaped and walkline stairs) was closed without merging on
   22 December 2026. Open PRs: #1443 (a number of steps, 15 at first) and #1489 (a stair's plan from above).
   #1394 is the OPO engine bump, not stairs. Missing: spiral, balanced steps, straight flights with landings,
   the arrow and numbers in plan, and styles.

10. **Openings (PR #1369, open, draft).** Opening, array and FromCurves are in the PR. Missing: opening styles, and
    the window types in item 7.

11. **Columns and beams (PR #1374, open).** Five profiles in the PR. Missing: custom profiles, coating, insert marks,
    extend to geometry (`ColumnExtend`). Beams are missing end cuts, automatic joints and sloped members.

12. **Editing (PR #1370, open, draft).** Reverse, Flip, SlabAdd and SlabSubtract are in the PR. Missing:
    `vaAddSolids`, `vaSubtractSolids`, `vaExtractSolids`, `vaAddInterferences` and `vaRemoveInterferences`.
    Split and Fillet are Rhino's own commands; their behaviour on walls and slabs still needs checking.

13. **Railings (PR #1359, open, draft).** Height, post, rail and baluster options and FromCurves are in the PR. Joints
    and spacing rules not checked yet.

14. **Roofs (PR #1365, open, draft).** Roof command only; no roof styles, additions, subtractions, or slope per side.

15. **Not built at all.** Space, tag, table and schedules, annotation, guide and grid lines, opening elevation,
    furniture, element, custom blocks, DWG layout export, IFC in the VisualARQ form, clash checks, and Grasshopper.

## Five an architect would miss most

1. **Styles** (item 1): a change to a wall or slab type should update every object that uses it, as VisualARQ's style library does.
2. **Wall corners and wrapping** (item 5): a wall that meets another should join by its style, mitre or butt, and wrap at ends and openings per layer.
3. **Sections and plans** (item 3): a plan and a section should be live from the model, not drawn by hand.
4. **Levels** (item 4): objects should be linked to a level, with a cut plane and offsets, so that moving a level moves what sits on it.
5. **Curtain walls** (item 2): a glass wall with its frames, sections and windows in it, as VisualARQ builds it.
