# Layouts part 4 (printing), ported onto check/views-core-2

This records how PR #1715 (`check/layouts-4-printing`, on `check/layouts-3-numbering`) was brought onto
`check/views-core-2` (tip a6e263e98) as `check/layouts-3-main`. Nothing of the PR's history was merged or
cherry-picked: each feature still wanted was written fresh on this base.

## The PR's 14 commits

| Commit | Subject (short) | Decision | Reason |
|---|---|---|---|
| 6136f788e | Merge layouts-3-numbering into part 4 | skipped | merge of history |
| 16d182947 | Merge layouts part 3 into part 4 | skipped | merge of history |
| 6f4477b72 | Merge main into part 4, printing ported onto main's | skipped | an earlier port; superseded by this one |
| eb6f28a2d | Move the print and recovery intervals above the motion tests | written (d83f17c6f) | the named times in motion.rs |
| 458cfb828 | Follow-ups: Polyline's Line; empty prefix numbers from first; plain_parts/print split | written in part (dd60bec51, the empty prefix) | Polyline rows already on base (rhino-reference.md); plain_parts split not needed, it is 62 lines; the print split is in printing.rs, left out |
| 5cf1032df | Compile fixes: print arms, measure test import, test poll times, named times, NorthArrow line | written in part (d83f17c6f) | the poll times and recovery interval; the print arms and PRINT_POLL are in printing.rs, left out; NorthArrow line already on base |
| bc6166d89 | Merge commit b17a8237f | skipped | merge of history (adds one en.txt line, already on base) |
| 020fea63f | Merge layouts part 3 into part 4 | skipped | merge of history; its content is part 3, already on base |
| 44012e12c | Merge check/layouts-3-numbering | skipped | merge of history |
| a96b9507e | Delete method doc; locked-detail id uses scope id | already on base | `ui.scope_id()` is in inside_detail.rs; the doc wording is not a feature |
| e37310fb2 | Merge check/layouts-3-numbering | skipped | merge of history |
| 3a88ffe5e | Remove the second copy of the save-problem export | already on base | base has one `pub use save_problem`; the PR's add-then-remove nets to nothing |
| 3f17192a8 | Merge check/layouts-3-numbering | skipped | merge of history |
| 49acad93e | Printing: empty fields named; print jobs report when they end | split, see below | |

The content of 49acad93e, by part:

- Empty fields named after a print (`note_empty_fields`, `empty_fields`, `field_label`, and their tests):
  already on base in printing.rs. Left as it is.
- Print panel: all and none buttons, every layout ticked by default: already on base in panels/print.rs.
- NorthArrow in the 3dm sheet export, and the sheet index's Title, Scale and Date headings in its test:
  already on base in curva-3dm.
- Wording not double-encoded (text.rs test): already on base.
- Open point on a sheet larger than the printer's paper (drawing-output.md): already on base.
- Print command on its own thread, its outcome reported when it ends (`PendingPrint`, `report_prints`,
  `queued`, `send_to_printer` returning a result): **left out**. It changes printing.rs, print_to_printer and
  send_to_printer, which are reserved. Needs the reserved files released before it can be written.

## Written on check/layouts-3-main

- dd60bec51 NumberSheets: the empty-prefix arm is written once (the arm was written twice; the second was
  unreachable). Test: `an_empty_prefix_numbers_from_the_first_number` (existing).
- d83f17c6f Named ui kit times: `RECOVERY_INTERVAL` in motion.rs used by recovery.rs; test-only `POLL_FAST` and
  `POLL_SLOW` used by the measure and mesh-preview tests. Test added: `the_recovery_copy_is_taken_every_five_minutes`.

## Not touched (reserved)

printing.rs, print.rs, print/pieces.rs, sheet.rs.

## Open

- Print on its own thread with an outcome line (above). Needs printing.rs.
- en-about.txt: `about.NorthArrow` is present twice on base (lines 394 and 550, with different wording). Not
  changed here; one line should go.
