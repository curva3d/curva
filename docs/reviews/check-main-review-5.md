# Review: check/main-review-5 (a9ce8524f) against main

One compile error blocks this branch; it also has 4 size, 4 other and 1 reference finding. Read at commit a9ce8524f (merge base 206a6ca0), since the local ref origin/check/main-review-5 is absent.

## Findings

### 1. crates/curva-app/src/window_sill_head.rs:145-146 (compile)
`let at_height = |mm: f64| -> Point { height_point(base, mm, unit_mm) };` uses `unit_mm` on line 145, but `let unit_mm = self.doc.state().unit.millimetres();` is only defined on line 146. This is E0425 and the crate does not build.
Fix: move line 146 above line 145.

### 2. crates/curva-document/src/lib.rs:1181 (size)
The file is now 1181 lines, up from 1123 (+58), and it was already over 800. The branch added `drop_missing_selection` (line 635) and three tests (from line 810).
Fix: move the new tests (`undo_and_redo_never_select_a_locked_object`, `a_change_that_hides_a_selected_object...`, `locking_or_hiding_a_layer...`) into a sibling test module file, such as `selection_tests.rs`, and include it with `#[cfg(test)] mod`.

### 3. crates/curva-3dm/tests/exporting.rs:2150-2228 (size)
The file is now 2228 lines, up from 2150 (+78), and it was already over 800. The branch appended two tests here.
Fix: move `a_dimension_style_at_1_100_keeps_its_paper_size_and_draws_scaled` and `a_section_line_keeps_its_depth_flip_reference_and_marked_arrows_in_a_3dm_file` to a new file, such as `tests/annotation_scale.rs`.

### 4. crates/curva-dxf/src/lib.rs:1139-1186 (size)
The file is now 1276 lines, up from 1230 (+46), and it was already over 800. The new test `a_dimension_at_1_100_keeps_its_size_on_paper_and_in_the_model` is at line 1139.
Fix: move it into a separate test module file.

### 5. crates/curva-app/src/main.rs:534 (size)
The file is now 817 lines, up from 810, and it was already over 800. The grip-held guard was added in `keys_to_command_line`.
Fix: move the guard into a method on `Frames` (the `grip_held` check is already there) and keep only the early-return call in main.rs. Functions over 80 lines: none in changed code. The long functions in the touched test files (`sample()`, the exporting.rs tests, `obj.rs read`) were not edited by this branch.

### 6. crates/curva-3dm/src/export/objects.rs:256 (other)
`section_text` always writes `ARROWS_KEY = "marks"`. A section line record can have `arrows_stored == true`: `crates/curva-document/src/section_line.rs:467` tests an old record like that. Exporting such a line would make it re-import with `arrows_stored = false`, so its stored arrow curves would be drawn as marks too.
Fix: write the `ARROWS_KEY` entry only when `!line.arrows_stored`, and leave the rest of `section_text` as it is.

### 7. crates/curva-app/src/printing.rs:199-200 (other)
`write_beside` maps `raw_os_error` 5 (access denied) to "being used by another process", which `failure_key` then reports as "The PDF is open in another program". Error 5 is also raised for read-only folders and permission problems. The existing test at printing.rs:469-473 asserts that "Access is denied. (os error 5)" must stay `error.print_file_write`, so the new mapping contradicts it.
Fix: map only 32 and 33 to the open-file message. Leave 5 as the generic write error, and keep the test at line 471 as it is.

### 8. crates/curva-commands/src/recipe/run.rs:694-698 (other)
Stale doc comments. Line 694 ("Asks for a number to set the option to.") and lines 695-696 (describing the removed `value_suffix`) now sit above `value_text`, and `ask_number_option` (line 705) has no doc.
Fix: delete lines 695-696, put "Asks for a number to set the option to." directly above `ask_number_option`, and keep line 697 as the only doc on `value_text`.

### 9. crates/curva-commands/src/commands/mesh/extract_part.rs:175-180 (other)
The test `a_closed_box_with_every_face_picked_has_no_border_to_draw` calls `border_shapes` directly on an untouched closed box. It never runs the new `BorderOnly` branch in `make` (the `error.extractmeshborder_none` return), so that branch has no test.
Fix: test through `make`, or call `border_shapes` on the `out` mesh that `split_off` produces for every face, and assert that the error is returned.

### 10. docs/commands/rhino-reference.md:560 (reference)
This row is not from this branch's diff. It says "Not here yet: BorderOnly" for ExtractMeshFacesByArea, but the same row describes `BorderOnly` as a Curva option, and `crates/curva-commands/src/commands/mesh/extract_by_area.rs` emits `done.borderofmeshfacesbyarea`.
Fix: delete the "BorderOnly" item from the "Not here yet" list in that row.
The ExtractMeshPart row (line 558) now matches the code. No other reference rows describe the changed behaviour.

### Categories with nothing to report
- signature: none. Every caller was updated for `side_marks`, `keep_one_of_opposites`, `flip_point`, `pick_id` and `value_suffix`. Every `DimStyle {` literal has `scale`, or uses `..rhino_style(...)`.
- icon: none. The branch adds no command.
- locale: none. Every key used exists in en.txt, and each new key is used. The removed `done.print_printer` had no use in main.
