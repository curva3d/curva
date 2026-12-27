# Openings in a day: a reading of the code

Written by reading the code on `check/openings-daily` (from `check/openings-gaps` at 226997e17). Nothing here was built or run:
the cloud lane compiles and tests. "Read" means the code path was read and matches what an architect expects. "Gap" means it
does not, and says what was done. "Not checked" means no reading was done yet.

## Group 1: placing, changing, copying, refusing

| # | Check | What the code does | Architect expects | Status |
|---|---|---|---|---|
| 1 | Place by typed distance from a corner | `Host.distance` is measured along the wall path from its first point; a flipped wall measures from the other end. The value is to the middle of the opening (`evaluate`: `insertion = from_start - mid`). | The same, with a choice of jamb or centre | Read, but the value is to the centre, not a jamb. Not changed; say which convention the owner wants. |
| 2 | Change one's width, neighbour's distance stays | Each opening keeps its own `distance`; width changes keep the centre. A neighbour is not moved. | Neighbours unchanged | Read: OK. |
| 3 | Swap a door for another kind, keeping place and side | `switched` keeps the shared inputs; `Host` (distance, `hinge_flipped`, `swing_flipped`) stays on the object. | Same place and side | Read: OK. The flip flags were not traced through a swap. |
| 4 | Copy a window along the wall at equal distances | A copy moves with its translation; `follow_hosts` sees the origin moved and re-reads the distance along the same wall. | Equal spacing | Read: OK. |
| 5 | Move one into another wall | `follow_hosts` only re-reads the distance on the wall it is hosted by (`host.wall` is kept). A window dragged onto another wall stays in the first. | It moves into the other wall | **Gap, not fixed.** It needs a rule for the nearest wall within reach. |
| 6 | A window crossing a wall corner is refused | `doors_not_fitting` refuses on a wall path change. Placement keeps a door whole inside its wall (`host_at`); the window's own check was not traced. | Refused | Not fully checked. |
| 7 | Two overlapping refused | `check_opening` (new) refuses an opening whose span overlaps another door or window in the same wall. Touching is allowed. Message: "A door or window is already in that place." | Refused | **Fixed in 8774143e6.** The function was called by the door and window FromCurves paths but no commit had defined it, so the branch did not compile. |
| 8 | A door in a curved wall | A wall is split into straight pieces; `at` is measured along the chord of the piece the door is in. | The door sits on the arc | Read: a fine polyline is close. No test on an arc. Not changed. |
| 9 | Sill height from the floor after level moves | A level move translates walls and their openings by the same vector; the sill is from the wall's base. A test exists: "sill 0.9 m above the floor at 3 m". | Sill from the floor | Read: OK. |
| 10 | Style change for all windows of one kind | Not traced. | Changed for all of that kind | Not checked. |
| 11 | Numbers and a schedule | No schedule of doors or windows was found in the code (only a documentation page mentions the word). | A schedule per kind, with numbers | **Gap.** Not built here. |
| 12 | Delete the wall: what happens to its openings, and undo | `Delete` removed only the chosen ids, so openings stayed in no wall. | Openings go with the wall | **Fixed in 8306a0402.** Undo is covered by the new test. |
| 13 | Copy a wall with its openings to another storey | `copy_details` rehosts copies of openings to the copied wall. | Openings copied with the wall | Read: OK. The storey copy was not traced. |
| 14 | Plan and elevation at 1:50 | Not checked. | Drawn at scale | Not checked. |

## Summary

- Fixed: check 7 (and the branch did not compile without it), check 12.
- Gaps left open: check 5 (moving into another wall), check 11 (schedule), and checks 6, 10, 14 need a reading and a test.
- The convention in check 1 (centre or jamb) is for the owner to choose.
