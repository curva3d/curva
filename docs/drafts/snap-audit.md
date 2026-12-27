# Object snaps on architecture objects: audit (check/snap-daily)

Status: reading of the code only. Nothing compiled or run on this PC. The last list needs the running app.

## Done on this branch

- **Plan snaps land on the base.** Looking straight down, a point and the one below it share a place on screen, and the snap took whichever came first in the model (a wall's top). `nearest_level_at_spot` in `curva-viewport/src/snap.rs` picks, among the seen snap places on that spot, the one nearest the work plane's height (round 2), the lower on a tie; it applies only in a parallel view looking along the world Z axis. Other views are unchanged. Tests: `a_plan_snap_on_a_wall_lands_on_its_base`, `a_plan_mid_on_a_wall_lands_on_its_base`, `a_perspective_snap_is_not_moved_to_the_base`.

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

## Round 2

- Work-plane height: where plan places stack, the place nearest `SnapSet::level` wins, the lower on a tie. The app passes the plane's height (mouse.rs, wall_edit.rs). Tests: walls at 0 and 3000 give 3000 upstairs and 0 on the ground.
- Named places of architecture objects (`curva-document/src/snap_places.rs`): a wall's path ends and middles; a door or window's jambs, centre and sill (nominal width, default 900 mm); a beam's path ends and middle; a slab's corners, edge middles and holes. Added to Outlines as snap places only. Tests by position in snap_places.rs and one snap test on a wall's path end.
- Equal distance: End, then Mid, then Cen, then the rest, before model order (`snap/places.rs`). Intersections are not in the place trees, so they still lose a tie to a place.

## Still open

- Columns: no column type is created anywhere in the Rust code (the IfcColumn asset is not wired), so there is no axis to read. Not done.
- Location lines for Near, Perp and Int: snap_places returns the lines, but the search does not read them yet.
- Intersections at equal distance against a place are not ranked as End, Int, Mid, Cen, Near; only the places are ranked.
- Caching: the places are computed each time Outlines is built, not cached per object revision. Not measured.
- Timing with 800 walls: left for the thread that builds it.
- Hidden and locked: hidden objects never snap (of_object returns early); locked objects do. Read from the code, not tested in the app.

## Round 3

- Location lines of walls and beams are searched for Near, Perpendicular and Intersection, including a meeting with a plain curve. They are not drawn. Test: two location lines meet at 2500, 0; Near finds the point on a line.
- At equal distance: End, then Intersection, then Mid, then Cen, then the rest (`kind_rank` in snap.rs; places.rs ranks End, Mid, Cen among the place trees).
- Architecture objects' snap places are cached per object in the mesh cache, read again only when the object or the unit changes.
- Still open: columns (no type in the Rust code); the 800-wall timing test, for the thread that builds it.
