# Review: origin/check/sheets-day (b51c79c9f) against origin/main

Read-only review of the 53-file diff (commit b51c79c9f, merge-base a09d23c1). The ref `origin/check/sheets-day` is not in the local clone, so the commit was read by hash. Two compile errors block the test build, and the locale, reference and size items need fixing before merge.

## Findings

**compile**

- `crates/curva-app/src/panels/properties/annotations.rs:161-169`: the second `match dimension` (`let value = match dimension {`) has no wildcard arm and does not list `Annotation::NorthArrow`. This is E0004, non-exhaustive patterns. Fix: add `| Annotation::NorthArrow(_)` next to `| Annotation::Table(_)` at line 167.
- `crates/curva-app/src/printing.rs:730` (test `a_folder_that_is_gone_is_named_in_plain_words`): calls `super::write_reason`, which is defined nowhere on the branch (`git grep` finds only the call), so the test module does not compile. Fix: add `fn write_reason(file: &Path) -> Option<&'static str>` that returns `Some("error.print_folder_gone")` when the file's parent folder is missing, and use it in `write_failure` before `failure_key`; or delete the test.

**signature**

- No findings. Changed signatures checked: `rename_layout` now returns `bool` (callers ignore it, which is fine); `paste_sheet`, `paste_sheet_after`, `duplicate_sheet_after`, `sheet_copy` callers match; `page_png` is unchanged, `page_rgb` is new and its caller matches; `print_to_printer` became a method and its only caller was updated.

**icon**

- No findings. `duplicatelayout`, `useastemplate`, `newlayoutfromtemplate` (`icons/layout_copies.rs`), `northarrow` and `numbersheets` (`icons/sheets.rs`) are all registered in the `draw` groups in `icons.rs`.

**reference**

- `docs/commands/rhino-reference.md:60, 217, 219, 241, 245, 275, 276`: unrelated rows were rewritten on this branch (Array, TruncatedCone, Tube, Ellipsoid, Paraboloid, Pyramid, TruncatedPyramid), and none of these commands is touched by the branch. Fix: restore those rows from origin/main, or move the edits to their own branch.
- `docs/commands/rhino-reference.md`, the GuideGrid row (line 445 on main, deleted on the branch): GuideGrid still exists (`crates/curva-commands/src/commands/annotate/grid_command.rs`, `commands/mod.rs`, `order.rs`, `en-about.txt`). Fix: restore the row.
- `docs/commands/rhino-reference.md:378` (Layouts row, last column): says the panel has "New, Open, Copy, Delete, Move Up/Down, drag, rename, size and orientation". The panel now also has Copy sheet, Paste sheet, Use as template, New from template, Renumber and Pictures. Fix: update the cell.
- `docs/specs/command-groups.md:43` (Layouts group): omits DuplicateLayout, UseAsTemplate, NewLayoutFromTemplate, NorthArrow and NumberSheets. Fix: add them to the list.

**locale**

- `crates/curva-commands/locales/en.txt:1737-1740`: `error.print_in_use`, `error.print_read_only`, `error.print_disk_full` and `error.print_network_lost` are never referenced. `printing.rs` `failure_key` (about line 272) only returns `error.print_file_open` or `error.print_file_write`. Fix: map the OS error text to these keys in `failure_key`, or delete the four lines.
- `crates/curva-commands/locales/en.txt:1741`: `error.print_folder_gone` is used only by the broken test (see compile, printing.rs:730). Fix: wire it up as described there, or delete the line.
- `crates/curva-commands/locales/en.txt:1742`: `error.layout_name` is unused. Fix: use it in the Layouts panel's name check (`panels/layouts.rs` near line 668, which uses `error.layout_number_taken`), or delete the line.
- `crates/curva-commands/locales/en.txt:1806-1807`: `prompt.titleblock.project` and `prompt.titleblock.title` are unused; `title_block.rs` uses only the `titleblock.*` labels. Fix: delete both lines.
- `crates/curva-app/src/panels/properties/object.rs:146-151` (`annotation_kind`): no `NorthArrow` arm, so a north arrow is labelled "ui.dimension". The key `ui.kind.north_arrow` does not exist. Fix: add `Annotation::NorthArrow(_) => "ui.kind.north_arrow",` and add `ui.kind.north_arrow = North arrow` to `en.txt` next to `ui.kind.scale_bar` (line 480).

**size**

- `crates/curva-app/src/printing.rs`: 919 lines (590 on main), over 800. Fix: move the file-naming helpers (`file_name_of`, `unused_name`, `write_each_sheet`) or the printer-send helpers (`send_to_printer`, `queued`, `clear_old_print_files`) into a submodule.
- `crates/curva-app/src/printing.rs:14` (`print`): 103 lines, over 80. Fix: move the per-layout loop and the report `match` into helper functions.
- `crates/curva-app/src/main.rs`: 815 lines (728 on main), now over 800. Fix: move some existing code out to a module.
- `crates/curva-document/src/layouts/tests.rs`: 979 lines, a new file over 800. Fix: split it by topic (numbering, templates and paste, details and views).
- `crates/curva-app/src/panels/layouts.rs:491` (`layouts_asked`): 90 lines, new. Fix: split by `Asked` variant.
- `crates/curva-app/src/panels/print.rs:188` (`print_panel`): 86 lines, new. Fix: extract the sheet-list and changed-only block.
- `crates/curva-document/src/templates.rs:292` (test `six_sheets_from_a_template_are_numbered_named_and_filled_from_the_project`): 138 lines, new. Fix: split into two or three tests, or move them to a test file.
- Files already over 800 that grew: `crates/curva-document/src/annotation/mod.rs` (816 to 831), `crates/curva-document/src/lib.rs` (1125 to 1128), `crates/curva-3dm/tests/exporting.rs` (2154 to 2164; `scale_bars_and_tables_go_out_as_their_plain_drawing` 101 to 108 lines, `layouts_come_back_with_their_details_and_sheet_drawing` 138 to 140 lines). Fix: keep new code and tests in their own modules rather than adding here.

**other**

- `crates/curva-document/src/layouts/tests.rs:343` and `:364`: `a_detail_is_flat_by_its_scale_once_it_looks_its_own_way` and `a_way_of_looking_finds_its_flat_view_within_a_degree` are duplicated in `crates/curva-document/src/layouts.rs:742-779` (`mod flat_view_tests`). Fix: delete one copy, most likely the one in `layouts.rs`.
- `crates/curva-app/src/printing.rs:266`: the doc line "The text key for a failed write, by its kind..." sits above `fn failed` (line 268) instead of `fn failure_key` (line 272). Fix: move it down to `failure_key`.
