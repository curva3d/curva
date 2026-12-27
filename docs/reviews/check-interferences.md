# Review of check/interferences

Read origin/check/interferences at 874c0bde3 against origin/main; read-only, not built or tested.

## compile

- **compile**: `crates/curva-app/src/panels/properties/memory.rs:133-145` (`inputs_listed`). The `match input` covers only `LoftInput::Linked` and `LoftInput::Copied`; the new `LoftInput::Solid` variant makes it non-exhaustive (E0004). Fix: add a `LoftInput::Solid { .. }` arm, e.g. a row like the `Copied` one with a new en.txt key, or filter solids out before the match.
- **compile**: `crates/curva-commands/src/commands/nurbs/surfaces/loft.rs:190-193` (test code). The `match` on `LoftInput` has no `Solid` arm, so it does not compile (E0004). Fix: add `curva_document::LoftInput::Solid { .. } => panic!("linked to the curve"),`, or change the `Copied` arm to `_`.
- **compile**: `crates/curva-app/src/icons/architecture.rs:129-130` (`add_interferences`). `pen.accent()` does not exist; `Pen` in `crates/curva-app/src/icons.rs` has `stroke`, `width`, `line`, `line_in`, `path`, `path_in`, `dashed`, `dashed_in`, and no `accent`. Fix: use `pen.stroke()` or add an `accent()` method to `Pen`.

## signature

No findings. Every changed or moved signature has its callers updated (`solids::{touch, united, cut_in_turn, cut_through_grid, cutter_groups}`, `triangulated_face_set`, `Built`, `Wall`, `Edit`).

## icon

- **icon**: `crates/curva-app/src/icons/architecture.rs:7-19` (the `architecture` match). No arm for `addsolids`; every other architecture command (wall, door, slab, window, wallrectangle, wallfromcurves, wallsetpath, curtainwall, levels) has one, and the new `addinterferences` does too. Fix: add `"addsolids" => add_solids(pen),` and draw the icon in the file.
- **icon**: `crates/curva-app/src/icons/architecture.rs:7-19` (the `architecture` match). No arm for `subtractsolids`. Fix: add the arm and draw the icon.
- **icon**: `crates/curva-app/src/icons/architecture.rs:7-19` (the `architecture` match). No arm for `extractsolids`. Fix: add the arm and draw the icon.

## reference

- **reference**: `docs/commands/rhino-reference.md:644-645` (AddInterferences, RemoveInterferences rows). Each row has six cells against the five-column header (`Command | Rhino's steps | Rhino's options | In Curva | Status`): the second `none` is extra. Fix: delete one `none` from each row, so the options cell is `none` and the description is in the "In Curva" column.
- **reference**: `docs/commands/rhino-reference.md:641-645` (end of the table). No rows for `AddSolids`, `SubtractSolids` or `ExtractSolids`, though the branch registers them. Fix: add one row per command in the same five-column form, with status `partly`.

## locale

- **locale**: `crates/curva-commands/locales/en-about.txt` (after line 510). No `about.AddSolids`, `about.SubtractSolids` or `about.ExtractSolids` line. The `every_command_has_one_short_line_on_what_it_does` test in `crates/curva-commands/src/text.rs` fails for each of them. Fix: add one line per command, 60 characters or fewer, not ending in a full stop.
- **locale**: `crates/curva-commands/locales/en-about.txt:509`. `about.AddInterferences` is 66 characters, over the 60 the text test allows. Fix: shorten it, e.g. `about.AddInterferences = Cut walls by solids that cross them; the solids stay` (52 characters).

## size

- **size**: `crates/curva-architecture/src/builder.rs` (958 lines; main 782). Now over 800. Fix: move the solid-application code (`report_solids`, `grown_openings`, `solids_applied`, `with_solids`, lines about 180-330) into a new module such as `crates/curva-architecture/src/wall_solids.rs`.
- **size**: `crates/curva-architecture/src/builder_tests.rs` (1705 lines; main 1345). Fix: move the solids tests added on this branch (about 360 lines) into their own test module.
- **size**: `crates/curva-document/src/history.rs` (1675 lines; main 1503). Fix: move `solid_memory_tests` (about 90 lines, at the end) and the solids helpers into a separate module or test file.
- **size**: `crates/curva-architecture/src/ifc.rs` (1076 lines; main 962). Fix: move `outline_or_faces` and `faces_of` (about 65 lines) into a new module, or the IFC tests into a file of their own.
- **size**: `crates/curva-app/src/wall_edit.rs` (839 lines; main 820). Fix: move the `solids_off` count and warning (about 20 lines) into a helper in another module.
- **size**: `crates/curva-architecture/src/walls.rs` (1171 lines) and `crates/curva-document/src/lib.rs` (1131 lines). Both were already over 800 on main (1168 and 1125); the branch adds 3 and 6 lines. Not a new breach. Fix: none required for this branch; `kept_after` in lib.rs could move to history.rs.
- **size**: `crates/curva-architecture/src/builder.rs:432` (`rebuild_group`, 86 lines; about 66 on main). Fix: move the solids and plan-clip block (lines 464-494) into a helper.
- **size**: `crates/curva-architecture/src/builder.rs:99` (`rebuild`, 81 lines; 80 on main). The added `report_solids();` line is one over. Fix: fold `report_solids()` into `report_unjoined()` or call it from elsewhere.
- **size**: `crates/curva-commands/src/recipe/run.rs:537` (`apply`, 81 lines; 80 on main). The added `Edit::WallSolids` arm is one over. Fix: move the arm's body into a helper, or shorten another arm.

## other

- **other**: `crates/curva-commands/src/commands/architecture/extract_solids.rs:38`. `LoftInput::Solid { body, .. }` takes every solid, including `SolidRole::Interference` cuts. A solid that `AddInterferences` left in the model would be taken out too and duplicated. Fix: extract only `SolidRole::Added` and `SolidRole::Cut`, and keep `Interference` entries in `left`.
- **other**: `crates/curva-architecture/src/doors.rs:421-428`. The doc comment "The door's Curva copy in its frame..." now sits above `opening_of`, and `door_copy` (line 428) has no doc. Fix: move the first comment block back above `fn door_copy`.
- **other**: `crates/curva-document/src/history.rs:470-473`. The old line "Makes an object remember how it was made, if recording is on." now sits above `set_solids`'s doc, so the doc is wrong. Fix: put that line back above `record_recipe` (line 482) and keep only the `set_solids` description above `set_solids`.
- **other**: `docs/specs/architecture-solids.md:3`. The status line says "draft ... Not built", but the branch builds `AddSolids`, `SubtractSolids`, `ExtractSolids`, `AddInterferences` and `RemoveInterferences`. Fix: update the status line.
- **other**: formatting. About 30 added Rust lines exceed 100 characters (for example `builder.rs` lines about 111 wide, `interferences.rs:117` and `:120`, `plan_clip.rs`, `solids_tests.rs:104`). Fix: run `cargo fmt` (not run here, as the PC is not to build).
