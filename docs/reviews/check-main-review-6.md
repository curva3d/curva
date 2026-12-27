# Review: origin/check/main-review-6 (c242d3adb) against main

33 files, +880 / -78 against main (ac24af7d). Reviewed the local commit c242d3adb against the local origin/main ref (no fetch was run; the branch ref is not in the local clone). Totals: compile 1, signature 0, icon 0, reference 1, locale 0, size 7, other 3.

- **compile** `crates/curva-app/src/window_sill_head.rs` line 145-146: the `at_height` closure uses `unit_mm`, but `let unit_mm = self.doc.state().unit.millimetres();` is only declared on line 146, after the closure. Rust rejects this (E0425, cannot find value `unit_mm`). Fix: move line 146 above line 145.

- **reference** `docs/commands/rhino-reference.md` line 302 (SectionLine row): it says the typed `Depth` is in `(mm)`. The branch changes the prompt to "Depth of the section, in the model's unit" (`crates/curva-commands/locales/en.txt` line 2349). Fix: change "`Depth` (mm)" to "`Depth` (in the model's unit; millimetres in a millimetre model)". The "3000 mm at first" wording stays correct.

- **size** `crates/curva-app/src/main.rs` (817 lines; 728 on main): this branch takes it over 800. The new `keys_to_command_line` impl block (line 529-541) and its doc comment are the added lines. Fix: move that `impl Curva` block to `crates/curva-app/src/command_line.rs` (438 lines).

- **size** `crates/curva-3dm/tests/exporting.rs` (2286 lines; 2154 on main): three new tests added at lines 2151-2286. The file was already over 800. Fix: move the new tests into a sibling test file, such as `crates/curva-3dm/tests/annotation_scales.rs`.

- **size** `crates/curva-dxf/src/lib.rs` (1276 lines; 1230 on main): new test `a_dimension_at_1_100_keeps_its_size_on_paper_and_in_the_model` at line 1526. Already over 800. Fix: move it to a test module file.

- **size** `crates/curva-dxf/src/export.rs` (902 lines; 858 on main): new `left_out_of_sheet` at line 796 and the `sheet_dot_tests` module at line 1458. Already over 800. Fix: move `sheet_dot_tests` to a separate test file.

- **size** `crates/curva-document/src/lib.rs` (1181 lines; 1125 on main): new selection tests at lines 806-852, plus the longer `drop_missing_selection` (line 635). Already over 800. Fix: move the new tests to a test module file.

- **size** `crates/curva-document/src/history.rs` (1504 lines; 1503 on main): one line added (line 589, `self.drop_missing_selection();`). Already over 800. Fix: no split needed for this change alone; it should be done with the existing file's split.

- **size** `crates/curva-document/src/blocks.rs` (825 lines; 824 on main): one line added (line 499, `self.drop_missing_selection();`). Already over 800. Fix: as for history.rs.

- **other** `crates/curva-commands/src/recipe/run.rs` lines 694-697: the old doc comments for `value_suffix` (including "Asks for a number to set the option to.", which belongs on `ask_number_option`) now sit above the new `value_text`. Fix: delete the stale lines 694-696 and keep one doc comment on `value_text`; put "Asks for a number to set the option to." on `ask_number_option`.

- **other** `crates/curva-app/src/printing.rs` line 88: the comment is 112 characters and the surrounding comments wrap at 100. Fix: wrap it onto two lines.

- **other** `crates/curva-commands/src/commands/mesh/extract_part.rs` lines 82-88 and test at line 175: the new BorderOnly branch that returns `error.extractmeshborder_none` is not exercised. The test named "every face picked" calls `border_shapes` on the whole box, not on a picked set, and never calls `make`, so the error branch and its message are untested. Fix: add a test that runs the command path with every face picked and asserts the error key, or move the branch into a helper that can be tested directly.

Checked, no findings:
- signature: all callers of `side_marks`, `keep_one_of_opposites`, `flip_point`, `pick_id`, `value_text` and `drop_missing_selection` are updated; every struct literal of `model::DimStyle` gets `scale` (the `export/mod.rs` one uses `..rhino_style(...)`).
- icon: no new command, menu item or icon; the recovery "Later" choice is a text button.
- locale: every key added or used in the diff exists exactly once in `en.txt`; no added key is unused; `done.print_printer` has no remaining reference.
- size, functions: no changed function is over 80 lines (longest changed: `paint_wall_handles` and `print`, both 79).
