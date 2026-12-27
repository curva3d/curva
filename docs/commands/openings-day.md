# Openings in a day: a reading of the code

Written by reading the code on `check/openings-daily` (from `check/openings-gaps` at 226997e17), then updated for the second round.
Nothing here was built or run: the cloud lane compiles and tests. "Read" means the code path was read and matches what an architect
expects. "Fixed" means a change and a hand-worked test were made in this branch. "Not checked" means no reading was done yet.

## Group 1: placing, changing, copying, refusing

| # | Check | What the code does | Architect expects | Status |
|---|---|---|---|---|
| 1 | Place by typed distance from a corner | `Host.distance` is measured along the wall path from its first point; a flipped wall measures from the other end. The value is to the middle of the opening by default. The `Horizontal` option (Left, Centre, Right; Centre by default) moves the typed point to the chosen edge (`aligned_distance`), so a distance can mean to the jamb. | The same, with a choice of jamb or centre | Read: OK. The option already exists and has tests; its names are kept. |
| 2 | Change one's width, neighbour's distance stays | Each opening keeps its own `distance`; width changes keep the centre. A neighbour is not moved. | Neighbours unchanged | Read: OK. |
| 3 | Swap a door for another kind, keeping place and side | `switched` keeps the shared inputs; `Host` (distance, `hinge_flipped`, `swing_flipped`) stays on the object. | Same place and side | Read: OK. The flip flags were not traced through a swap. |
| 4 | Copy a window along the wall at equal distances | A copy moves with its translation; `follow_hosts` sees the origin moved and re-reads the distance along the same wall. | Equal spacing | Read: OK. |
| 5 | Move one into another wall | The Move command and the gumball both call `openings_after_move`. An opening whose centre ends inside another wall's faces, plus 50 mm, is put into that wall (`rehost_opening`), keeping kind, size, sill and side; its old wall lets it go. One undo step. | It moves into the other wall | **Fixed in 4c6044800 and 59267a15e.** The first version used a fixed 300 mm reach; the second uses each wall's real half thickness from its layers, plus 50 mm. Tests: a door moved onto another wall is hosted by it; a 140 mm off a 200 mm wall is in it, 260 mm off is refused. |
| 6 | A window crossing a wall corner is refused | `within_path` refuses an opening that runs past either end of its wall's path, or spans a corner where the path turns by more than 15 degrees (`check_opening`, for doors and windows alike). Touching a corner is allowed. | Refused | **Fixed in 6bc8fa416.** Tests on an L wall; a curved wall's points turn less than 15 degrees, so an opening on an arc is not refused. |
| 7 | Two overlapping refused | `check_opening` refuses an opening whose span overlaps another door or window in the same wall. Touching is allowed. Message: "A door or window is already in that place." | Refused | **Fixed in 8774143e6.** The function was called by the door and window FromCurves paths but no commit had defined it, so the branch did not compile. |
| 8 | A door in a curved wall | `piece_at` takes the distance along the whole path to a straight piece and a position on it; `host_frame` squares the opening to that piece. | The door sits on the arc, square to it | **Read: OK, with a test (2b8bc77b6).** A radius-5 m arc: the centre at 3 m along is within 5 mm of the arc, and the opening is within 2.5 degrees of the tangent. |
| 9 | Sill height from the floor after level moves | A level move translates walls and their openings by the same vector; the sill is from the wall's base. A test exists: "sill 0.9 m above the floor at 3 m". | Sill from the floor | Read: OK. |
| 10 | Style change for all windows of one kind | `style` is a value that a kind change keeps. The coordinator says this is covered by the shared window and door styles on other branches, so nothing is written here. | Changed for all of that kind | Not written here, by decision. |
| 11 | Numbers and a schedule | The schedule is on `check/table-cells`. | A schedule per kind, with numbers | Not checked here, by decision. |
| 12 | Delete the wall: what happens to its openings, and undo | `Delete` now removes the wall's doors and windows with it (`hosted_by`). Undo restores both. | Openings go with the wall | **Fixed in 8306a0402.** Test covers undo. |
| 13 | Copy a wall with its openings to another storey | `copy_details` rehosts copies of openings to the copied wall. | Openings copied with the wall | Read: OK. The storey copy was not traced. |
| 14 | Plan and elevation at 1:50 | The plan pictures come from the cloud. | Drawn at scale | Not checked here, by decision. |

## What changed in this branch

- `check_opening` now exists (8774143e6). The branch did not compile without it.
- Delete takes a wall's openings with it (8306a0402).
- Move, and the gumball through the same function, put an opening into the wall it ends in, or refuse it when no wall is near (4c6044800, 59267a15e).
- Openings refuse to run past a wall's end or across a corner (6bc8fa416).
- A test that an opening on a radius-5 m arc is at its distance along the arc and square to it (2b8bc77b6).

## Open for the owner

- Check 1: the default for a typed distance is the centre, with `Horizontal` for the jamb. Kept as it is by decision.
- Check 3: the flip flags through a kind swap were not traced.
- Check 13: the storey copy was not traced.
- Checks 10, 11 and 14 are left to the other branches and the cloud, as decided.
