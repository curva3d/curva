# Review: origin/check/opening-array (head f6b1bde5c)

Read-only strict review of the 7-file diff against origin/main (OpeningArray command, icon, locale lines, rhino reference row). No build or tests were run.

- **compile**: none found. Every imported symbol and method used by the new code was checked against its definition on the branch (Host is Copy, Point is [f64; 3], Made/Message/Context/point_run/OptionDef::whole/StepDef::objects/at_least, Document::hosted_by/add_opo/opo_object/select, Unit::millimetres, WALL_TYPE/DOOR_TYPE/WINDOW_TYPE/PATH, Pen::path/line in icons.rs). Test helper `run` is private to commands/mod.rs but reachable from the child test module.
- **signature**: none found. No existing function signature changed; only new items were added.
- **icon**: none found. `openingarray` icon arm is in icons/architecture.rs:8 and matches the lower-case command name.
- **reference**: 2 findings.
- **locale**: 2 findings.
- **size**: none found. `make` is 71 lines (opening_array.rs:107-177); the file is 228 lines.
- **other**: 4 findings, two of which make existing tests fail.

## Findings

1. **reference**: `docs/commands/rhino-reference.md` line 647. The Rhino-steps cell reads `(VisualARQ, opening array)` and the Rhino-options cell reads `(VisualARQ) none`. Every other row names the VisualARQ command in backticks, for example `(VisualARQ `vaDoor`)` on line 642, and `vaOpeningArray` is already listed in `docs/commands/visualarq-reference.md` line 46. Fix: change the cell to `(VisualARQ `vaOpeningArray`) Pick the doors or windows; a base point; a second point`.

2. **reference**: `docs/commands/visualarq-tests/parity/02-doors.md` lines 16 and 194, `03-windows.md` lines 16 and 197, and `04-openings.md` line 16. These mark Opening array **done** and cite `HoleStyleTests.OpeningArrayCopiesAlongTheWallInOneUndoStep` and `hole_styles.rs a_window_array_makes_copies`. Neither test exists on this branch, and the branch's own tests are named `a_door_copies_along_its_wall_by_the_spacing_from_the_base` and `a_copy_that_would_land_on_another_door_is_left_out` (opening_array.rs:207, 218). The new rhino row says `partly`, so the docs disagree. Fix: either cite the branch's test names, or change the status to match the rhino row. This was already on main, but the branch is what makes it true or false.

3. **locale**: `crates/curva-commands/locales/en-about.txt` line 512. `about.OpeningArray` is appended after `about.ui.divider` at the end of the file, while the command lines sit together at lines 427-435 (`about.Door` at 432, `about.Window` at 434). Fix: move the line to after `about.Window = …` at line 434 so the command block stays together.

4. **locale**: `crates/curva-commands/locales/en.txt` line 2383, `done.openingarray = {0} copy(ies) placed along the wall, {1} left out`. The `copy(ies)` pattern is not the file's convention; plurals use `.one` / `.many` keys (`kind.door.one` / `kind.door.many`, lines 2124-2125). Fix: reword without a plural marker, for example `Placed {0} along the wall, {1} left out.`, or split into `done.openingarray.one` and `done.openingarray.many`.

5. **other** (failing test): `crates/curva-commands/src/commands/mod.rs`, test `every_command_that_changes_geometry_is_listed_for_a_preview` (line 718). `OpeningArray` is `records_undo` and changes geometry, but it is in none of `NOTHING_TO_PREVIEW`, `PREVIEW_TESTED_ELSEWHERE` (line 609) or `PREVIEW_STEPS`. The branch does not touch this file, so the test fails. Fix: add `"OpeningArray"` to `PREVIEW_TESTED_ELSEWHERE` next to `"Door"` and `"Window"` (around line 613-619), with a comment such as `// Needs a door or window in a wall, tested in its own file.`

6. **other** (failing test): `crates/curva-commands/src/commands/mod.rs`, test asserting `architecture::COMMANDS` each have a button (line 265, `"{} has no button"`). `OpeningArray` is not in `architecture::WALLS` (`crates/curva-commands/src/commands/architecture/mod.rs` lines 41-47). Fix: add `"OpeningArray",` after `"Window",` (line 44). Optional: `crates/curva-app/src/command_bar/architecture.rs` line 23 has a `first:` list (`"Wall", "Door", "Window"`) that the command could join.

7. **other** (formatting): `crates/curva-commands/src/commands/architecture/mod.rs` line 6, `pub(crate) mod opening_array;` sits before `pub(crate) mod levels;`. The module declarations are alphabetical, and rustfmt reorders them, so `cargo fmt --check` would fail. Fix: move the line below `pub(crate) mod levels;` (line 7).

8. **other** (reuse): `crates/curva-commands/src/commands/architecture/opening_array.rs` lines 33-37 (`is_opening`) and line 23 (`DOOR_WIDTH_MM`). `curva_architecture::doors::is_opening(opo_type)` (doors.rs:30) already exists and is used by `curva-app/src/neighbour_dimensions.rs`, and `curva_architecture::doors::FIT_WIDTH_MM` (doors.rs:638) is the same 900 mm door default. Fix: write `doc.opo_object(id).is_some_and(|o| o.host.is_some() && curva_architecture::doors::is_opening(&o.opo_type))`, and use `FIT_WIDTH_MM` for the door fallback. `WINDOW_WIDTH_MM` has no shared constant, so it can stay.
