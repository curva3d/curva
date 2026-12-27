# Review: check/opening-parts

Read-only review of origin/check/opening-parts at head 7e7e23d67 against origin/main (4 files changed: library_inputs.rs, door.rs, window.rs, docs/library/opening-parts-request.md).

- **reference** — `docs/commands/rhino-reference.md:642` (Door row). The Curva options cell does not list the four new options: `Leaf edge` (Rebated, Flush; default Rebated), `Handle height` (1000 mm), `Backset` (55 mm), `Plan angle` (90°). Fix: add them to the options cell, in the order the command offers them.

- **reference** — `docs/commands/rhino-reference.md:645` (Window row). The Curva options cell does not list the seven new options: `Bar rows` (0 to 8), `Bar columns` (0 to 8), `Inside sill` and `Outside sill` (off), `Inner projection` and `Outer projection` (0 mm), `Plan angle` (90°). Fix: add them to the options cell. Also check the cell's `Panels (1 to 3)` against the command's range of 1 to 8 while editing the row.

- **reference** — `docs/commands/visualarq-tests/parity/03-windows.md:223` (candidate, not confirmed). "Sill sizes: thickness, extension, inside and outside apart (library 151)" may now be partly met, since `Inner projection` and `Outer projection` are offered on this branch. Check the status line near it and update the wording if it says the projections are missing. Left unchanged because the surrounding status lines were not read in full.

- **other** — `crates/curva-commands/src/commands/architecture/window.rs:68-72` (new option defaults). The defaults `Inside sill` false, `Outside sill` false, `Inner projection` 0 mm and `Outer projection` 0 mm differ from the bundled object's defaults (`interior_sill` true, `exterior_sill` true, projections 0.04 m, in `window-casement-0.11.1/object.ifcx`). `set_values` stores any value that differs from the object's default, so every new window now writes `interior_sill: false`, `exterior_sill: false`, and both projections as 0. Before this branch, new windows got the library's sills. Fix: either set the toggle defaults to true and the projection defaults to 40 mm so new windows match the object, or state in the reference row and the commit that new windows now have no sills, and confirm that is intended.

- **other** — `crates/curva-commands/src/commands/architecture/door.rs:148` (`door_choices`) and `window.rs:174` (`window_choices`). Neither new function has a test. The only new tests (`library_inputs.rs:533-548`) cover `set_values` and `same_value`. Fix: add a test that a door made with non-default `Leaf edge`, `Handle height`, `Backset` and `Plan angle` gets those values in its choices, and a window test for the sill toggles and projections (which would catch the default change above).

- **compile** — no findings. Checked by reading: every new call matches its signature (`OptionDef::size`, `whole`, `number`, `toggle`; `Context::number`, `toggle`; `Parameter.default` is a `serde_json::Value`; `DoorSize.choices` is `serde_json::Map`). `json` is imported in both command files; `Map`, `Value` and `json` are in scope in `library_inputs.rs`, and its tests reach them through `use super::*`. No existing signature changed (`picks`, `size`, `picked_values`, `choice_labels`, `value_of_label`). New functions have one caller each, and the names are unique in the crate. Build not run, per instructions.

- **signature** — no findings. No changed function signatures and no caller to update. `set_values` and `same_value` are new and private or new-public with no other callers.

- **icon** — no findings. No new command was added; only options on the existing Door and Window commands.

- **locale** — no findings. The new option names are string literals in code, like the existing `Top`, `Frame` and `Glazing`, and none of those are in `en.txt`. No new `prompt.`, `error.` or `done.` key is used. No key is unused.

- **size** — no findings. `door.rs` 375 lines, `window.rs` 371 lines, `library_inputs.rs` 548 lines, all under 800. No function in the three changed Rust files is over 60 lines (measured by brace matching); `door_choices`, `window_choices` and `set_values` are each under 25.
