# Object snaps on architecture objects: audit (check/snap-daily)

Status: reading of the code only. Nothing compiled or run on this PC. The last list needs the running app.

## Done on this branch

- **Plan snaps land on the base.** Looking straight down, a point and the one below it share a place on screen, and the snap took whichever came first in the model (a wall's top). `lowest_at_spot` in `curva-viewport/src/snap.rs` picks the lowest seen snap place on that spot, only in a parallel view looking along the world Z axis. Other views are unchanged. Tests: `a_plan_snap_on_a_wall_lands_on_its_base`, `a_plan_mid_on_a_wall_lands_on_its_base`, `a_perspective_snap_is_not_moved_to_the_base`.

## What the code shows

- Built walls, doors, slabs, columns and beams are instances. Their parts' edges become snap places through `body_sites` (ends, middles, circle centres and quarters), so a wall's corners and edge middles are places. A test already covers a block end (`an_end_of_a_block_instance_snaps_where_it_is`).
- Instance and OPO objects have their snap ties forgotten (`untie_unless_own` in `outlines.rs`), so a snap on architecture is not tied to the object for dimensions to follow. This follows #296; not checked for architecture.
- A wall's location line (its path) is an input of the OPO object, not an edge of its solid, so it gives no snap place. A snap to the middle of a wall's thickness is not offered.
- Ties at equal distance go to the first object in the model (`index.rs`, `places.rs`). The plan rule above resolves the top-and-base case in plan views only; in other views the first in the model still wins.
- Speed: snapping uses box trees (`snap/trees.rs`) and stops at the nearest place. The plan rule scans all places once, only when a plan snap has been found. Not measured with 800 walls.

## Not checked (needs the running app or more reading)

- Openings: jambs, centre and sill points on doors and windows.
- Slab holes and slab corners; columns' centre (a box prism has no centre place of its own).
- Beams and stairs; hatches, dimensions and imported references.
- Which snap wins when several are near (the plan rule is the only tie-break added).
- Hidden and locked objects: whether a locked layer's walls are offered as snaps.
- Tab lock and one-shot snaps with them.
- Speed with 800 walls.
