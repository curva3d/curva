# A frame in a day: a reading of the code

Written by reading the code on `check/frame-daily` (from `check/members-part2` at 1a438394a). Nothing here was built or run:
the cloud lane compiles and tests. "Read" means the code path was read and matches what an architect expects. "Fixed"
means a change and a hand-worked test were made here. "Open" means a design choice or a missing feature, not a small fix.
Own profiles (check/profiles) are left out, as asked.

Scenario: a grid of 4 by 3 axes at 6 m; columns on all crossings, one turned, one of another profile; beams between columns
on two storeys, a cantilever, a sloping beam, a beam meeting a beam; the grid's axis moved by 500; the storey raised; a
column under a wall and one inside a wall; a slab over the beams; a beam's profile changed for a whole storey; columns
numbered; a schedule with lengths and volumes; copied one storey up; plan with beams above the cut dashed; a section; IFC.

| # | Check | What the code does | Architect expects | Status |
|---|---|---|---|---|
| 1 | Columns on all crossings of a 4 by 3 grid at 6 m | `Column` places one column per click or point; the grid is an annotation (`GuideGrid`, `grid_command.rs`), not a set of members. | One column per crossing | Read: OK. Placing 12 columns is 12 clicks or a typed list. |
| 2 | One column turned | `roll` is an option of `Column`, per column (`member.rs`). | Turned in place | Read: OK. |
| 3 | One column of another profile | `profile` and sizes are per column (`Section::values`). | A different section | Read: OK. |
| 4 | Beams between columns on two storeys | `Beam` takes two points, and its level is set as the columns' are (`member.rs`). | Beams at each storey's height | Read: OK. |
| 5 | A cantilever | A beam is any two points; nothing checks that its ends are supported (`member.rs`). | Accepted, and drawn | Read: OK, no support check, as an architect expects. |
| 6 | A sloping beam | A beam's path is three-dimensional (`member.rs`, `members::path`). | Accepted | Read: OK. |
| 7 | A beam meeting a beam | `member_cuts.rs` mitres the two beams where they meet at a corner, and a beam through a joint is not cut (its doc says so). | Mitred joints | Read: OK for corners. A beam running through another's middle is not cut, which is what an architect expects. |
| 8 | Grid axis moved by 500 | Axes are annotation objects; members are separate objects and do not follow an axis. | Columns stay unless moved | Read: as expected. A moved axis does not move columns. Say so in the report to the owner, not a change. |
| 9 | Storey raised by 500 | `set_level_elevation` moves every object on the level (its walls, slabs, columns, beams and doors, which the name `walls_on_level` covers). | Members on the storey move with it | Read: OK. |
| 10 | A column reaching the level above, storey raised | A column's top was a path point, so raising its foot lifted its top above the roof. | The top stays on the roof | **Fixed in 919a49c35**, with a test: foot 3500, top 6000; then the roof to 6400, top follows. |
| 11 | A column under a wall, and one inside a wall (plan) | Each column has its own plan lines (`column_plan`); a wall's plan is its own. The two outlines overlap, and nothing merges them. | Drawn as one, the column inside the wall's outline | **Open.** Needs a plan rule for a member inside a wall's faces. Not done here: it changes the plan of two objects at once. |
| 12 | A slab over the beams | The slab is on its level, so it moves with the level (as 9). Its own plan and solids are separate. | Slab above, beams under it | Read: OK for moving. A slab does not cut the beams; neither does an architect expect it to. |
| 13 | A beam's profile changed for a whole storey at once | Properties edit the selected objects together (`edit_each`); selecting a storey's beams is the selection's job. | One change for all | Read: OK if the storey's beams are selected. How they are selected by storey was not traced. |
| 14 | Columns numbered | `renumber_marks.rs` numbers columns and beams by mark. | Numbers in order | Read: OK. |
| 15 | A schedule with lengths and volumes | None on this branch. The IFC writer has the quantities (`ifc_members.rs`), but there is no schedule of members. | A schedule of members with lengths and volumes | **Open.** The schedule is on check/table-cells. |
| 16 | Copied one storey up | A copy keeps its level; a copy to another storey is the generic copy. Not traced for members. | Copied to the storey above, raised by its height | Not checked. |
| 17 | Plan with beams above the cut dashed | `beam_plan` draws every beam with the role `Projected`, which is solid. The dashed role `Hidden` is for lines below the cut. Nothing decides a beam is above the cut. | Beams above the cut dashed | **Open.** It needs the plan's cut height for members, which the architecture code does not hold. Design choice: the cut height (today 1350 mm above the storey for the curtain plan). |
| 18 | A section | Sections are generic cuts of any object, and members are objects. | Cut and drawn | Read: OK. |
| 19 | IFC | `ifc_members.rs` writes columns and beams with their profiles and quantities; tests cover a column in metres and in millimetres, and an I-section beam. | IfcColumn and IfcBeam with quantities | Read: OK, with tests in the file. |

## Changes in this branch

- A column that reaches the level above keeps its top on it when either level moves (919a49c35, `levels.rs`, test
  `a_column_reaching_the_level_above_keeps_its_top_on_it_when_either_level_moves`).

## Open for the owner

- 11: how a column inside a wall shows in plan (merged outline, or hidden inside the wall).
- 15: the schedule of members (on check/table-cells).
- 17: the cut height for beams above the plan cut, and the dash for them.
- 16: a copy of members to another storey, not traced.
- 8: a moved axis does not move columns; say so to the owner, not a change.

## Second pass (coordinator's order: 16, then 11; push after each)

- 16, copy to another storey: `6be040466` (check/storeys-daily, "A copy moved to another storey belongs to that storey")
  is cherry-picked as `b32690f58`. Its relevel runs in `copy`, which now calls it (`copying.rs`). On top, a column copy that
  reaches the level above takes its top on the level above its new storey (`aa8f92158`). Tests: a column copied up a
  storey in millimetres (foot 3000, top 6500 with the roof at 6500) and in metres (3.0 to 6.5), and a beam copied up keeps
  its height on the new storey, both ends at 3000. Not run.
- 11, a column in a wall: the join rule from `check/section-join` (`6ee387693`, `9c5c6f6ef`) is cherry-picked as
  `4e94c35d9` and `00d4ecb4d`. On top, the column wins its area: each non-column cut face is trimmed by the columns' faces
  before it is drawn or joined (`join::cut_away`, `detail.rs` `fill_marks`, `is_column`). Hand test in paper millimetres:
  a 10 by 2 mm wall face (20 mm²) with a 2 by 2 mm column through it leaves 16 mm² in two pieces. Not run.
  Not done: (a) the wall's outline lines do not stop at the column (only its fill is trimmed); (b) the wall's hatch lines are
  not trimmed; (c) the quantities do not yet subtract the column's volume from the wall. These are the open parts of item 11.
- 8, a moved axis: check/columns-on-guides already makes columns follow the axes. Skipped here.
- 15, the member schedule: comes with the tables. Skipped here.
- 17, beams above the cut dashed: waits for the owner's answer on dashed overhead lines. Skipped here.

## Wall net volume: readers

- `quantities::walls::net_volume_m3` is the one place a wall's net volume is worked out (`8bead7aad`).
- Not connected yet: the readers that exist here (Properties and measuring) do not call it. A wall's built solid is a
  block in the document with its own placement, and the columns need the same treatment, so the bounding-box search and the
  intersection need that placement first. The value is also not cached yet.
- Schedules are connected when check/schedules merges: its `wall_figures` should call `net_volume_m3`.
