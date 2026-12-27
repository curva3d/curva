# Curtain walls in a day: a reading of the code

Written by reading the code on `check/curtain-daily` (from `check/curtain-polish` at 47a2e2844). Nothing here was built or run:
the cloud lane compiles and tests. "Fixed" means a change and a test were made in this branch. "Gap" means the code does not do it
and the feature is not in this branch. "Not checked" means no reading was done.

Scenario: a 12 m facade over two storeys.

| # | Scenario | What the code does | Architect expects | Status |
|---|---|---|---|---|
| 1 | Bays by number of columns | `grid()` takes a fixed count of columns or rows in place of the spacing. | A set count of bays | Read: OK. |
| 2 | Bays by size | `DEFAULT_ACROSS` 1500 mm sets the spacing; the mullions divide the line into bays of about that module. | Bays of a set width | Read: OK. |
| 3 | A corner of 90 degrees | Each pair of corners makes its own curtain wall (a test says so). The two walls are separate sticks, with no join at the corner. | A mitred or joined corner | **Gap.** No corner join for curtain walls; the builder joins walls, not curtain walls. |
| 4 | A door in the facade | **Fixed in ddc7168c8.** A door clicked into a curtain wall is refused: "A door cannot go in a curtain wall yet: a curtain wall needs its own door library first." Test: no door is added. | Refused with a reason | Fixed. The windows are not refused yet, and the FromCurves door path is not checked. |
| 5 | Some panels solid, one left out | `PANEL` places the panel in the frame (Front, Inside, Centre, Outside). There is no per-panel solid or omitted panel. | A panel that is solid, or left out | **Gap.** Needs a design: a per-panel choice. |
| 6 | One mullion moved | No command moves one mullion; mullions are the stick's own members. | Moved, the bays either side follow | **Gap.** |
| 7 | One mullion removed | No command removes one mullion. | Removed, the bays either side join | **Gap.** |
| 8 | A wall turned into a curtain wall, and back | `CurtainWall` makes a curtain wall from a line, or from surfaces (`curtain_from_surface`). There is no command turning an existing wall into one, or back. | Both ways | **Gap.** |
| 9 | Height following the levels | The height is a fixed value (`height`); levels move walls by translation (`set_level_elevation`). Nothing in the curtain code reads the level above. | Top follows the next level when it should | Not checked; the height is fixed in the code read. |
| 10 | Trimmed under a sloping roof | `HEIGHT_BEFORE` ("height_before_extend") is defined, but nothing uses it: the extend and unextend commands are not there. | Trimmed to the roof, and restored | **Gap.** |
| 11 | Copied and mirrored | The copy and mirror are the generic OPO transforms; a curtain wall is an OPO object. | Copied and mirrored | Not checked here. |
| 12 | Plan at 1:50 | `plan_lines` (the frame at each mullion, the glass in each bay) exist. | Drawn at scale | Read: OK for the plan lines. The scale was not traced. |
| 13 | Elevation | No elevation drawing for curtain walls was found. | Elevation of the bays | **Gap.** |
| 14 | Schedule of panels | None on this branch. The schedule of openings is on `check/table-cells`. | A schedule of panels | **Gap** on this branch. |
| 15 | IFC | No IFC curtain wall was found in `ifc*.rs`. | IfcCurtainWall with its panels | **Gap.** |

## What changed in this branch

- A door clicked into a curtain wall is refused with the reason (ddc7168c8).

## Gaps that need a design first

- Corner joins for curtain walls (3).
- Per-panel choices: solid or left out (5).
- Moving and removing one mullion (6, 7).
- Turning a wall into a curtain wall and back (8).
- Extend and unextend to an object, such as a roof (10). `HEIGHT_BEFORE` is already there for it.
- Elevation (13), a schedule of panels (14), and IFC (15).

Each of these is a feature, not a small fix, so none is written here.

## Port onto the PR 1693 base (check/curtain-daily-1693, from 834e26ad4)

The compiled base is 834e26ad4 (PR 1693). check/curtain-polish is not built on it, so this work is ported onto it, not merged.

- Ported and kept: the door refusal (6f1db6932), the window refusal (66830ed63), and this report.
- Corners in one run and arcs (feature 1): ported in f01c417cd as one end state: curtain_walls.rs from check/curtain-curved-baseline, and the command settings adapted to its Bays, Rows and glazing. Not compiled. Two things to check: a typed count of mullions or transoms now ignores the Anchor option (the curved API applies anchors only to sizes), and the base tests in curtain_walls.rs were replaced by the curved-baseline tests.
- Not started: CurtainPanel (curtain-panels), height and roof (curtain-extend), mullion grips (curtain-grips-2), ConvertWall.
- Old branches fully used up: none yet.
