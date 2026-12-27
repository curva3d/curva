# A railing day: a reading of the code

Written on `check/railing-daily` (tip 56b248a6c). Read, not run: the cloud lane compiles and tests. "Works" means the code
path was read and fits what an architect expects. "Gap" means the feature is not there.

## Group 1: straight, and along a stair

- Straight run: a railing follows its path (`railings::solids`, `PATH` in the model's unit with a height per point). Test
  `a_railing_follows_its_path_and_stands_a_metre_high` covers it. Works.
- Along a stair: a stair's railing is a path the user gives, point by point, with the height of each point. The code has no
  link to the stair object, so the railing does not follow the stair by itself. Gap: a railing that follows a stair's
  nosing line is not offered. Recorded for the owner; not built here.
- Sloping run: the path's height at each point is kept (`evaluate` takes the path's z), so a sloping railing follows its
  points. No dedicated test for a slope was found. Open: a hand-worked slope test.

## Group 2: around a landing, and on a slab's edge

- Around a landing: a landing is a turn in the path. The path takes any number of points, so a turn is a corner point; how the
  two runs meet at it (a mitred or a butted join) was not found in the code. Open: a hand-worked corner test, and the join
  rule for an architect's expected mitre.
- On a slab's edge: no link to the slab. The railing takes the path the user gives, so a railing on a slab's edge follows
  only if the user draws its path there. Gap: a railing that picks up the slab's edge and its height is not offered.

## Group 3: gates, gaps and style

- Gates: none. The railing is one path with no opening in it. Gap: a gate is not offered.
- Gaps: a gap in a railing is two railings, drawn by hand. Gap: no command makes a gap in a path. Open for the owner.
- Style with posts and glass: works by reading. The infill offers Glass, Rails, Balusters, Mesh and Handrail (`Infill`), and
  the command has Posts, MiddleRail and TopRail options (`0c40668fd`). The glass infill with posts is the style asked for.
  No hand-worked test for the glass run was found.

## Group 4: following a changed stair, plan, elevation, lengths, IFC

- Following a changed stair: gap. A railing does not read its stair, so changing the stair does not move the railing. The
  path has to be drawn again by hand.
- Plan and elevation: gap. The railing builds its solids (`plan: None`), and no plan or elevation lines are drawn for it.
- Lengths: now works in the architecture crate: `railings::run_length_m` sums the path along the slope, in metres. Tests:
  3000 mm is 3 m, 3 m is 3 m, and 3 m across with 4 m up is 5 m. This is a second path-length sum, not the shared one: the
  shared `quantities::members::path_length_units` is on check/frame-daily and not in this branch. When the branches merge,
  point `run_length_m` at it, so there is one function. Schedules do not call it yet.
- IFC: gap. No IfcRailing is written; the railing object is OPO's and the IFC writer has no railing entity.

## Gap list on the joined base (check/railing-day-2)

Base: check/railing-hosts (b89bda1fd) with this day's four commits on top. Before: check/railing-daily (tip 56b248a6c)
is still an ancestor of the day's commits, so nothing was forced.

- Slab sides: works on this base. A railing follows a slab's outline, its corners, a 50 mm inset and the slab's level
  (`3006f9310`, `ffb4caa44`; tests `b89bda1fd`).
- Stairs: not on this base. check/railing-hosts-stairs (47c7ab3cb, f85e68452) has a railing on a stair's side. It is 93
  commits ahead of this base and 4 behind, so it is not merged here. Following a changed stair: unverified.
- Gates and gaps: not on this base. check/railings-gaps has three notes commits on gap checks, and no gap or gate command
  was found in them. Still missing.
- Plan and elevation lines: not on this base (`plan: None`). Not found on any branch read. Still missing.
- IFC railings: not on this base. check/ifc-railings (44 commits ahead, 82 behind) and check/ifc-kinds hold IFC work for
  other kinds. Not merged here. Still missing on this base.
- Glass with posts: works by reading; no test found.
- Run lengths: `railings::run_length_m`, from this day's group 4.

Order for building (per the coordinator): gates and gaps, plan and elevation, a changed stair, IFC. None is built on this
base yet: each needs its own branch merged or written, and the gates and gaps have no code to build on.
