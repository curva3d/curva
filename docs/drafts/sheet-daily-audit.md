# Sheet daily-use audit

Branch `check/sheet-daily`, from `check/layouts-gaps` 347528525. Read by hand, not run. Line numbers are on this branch.

## 1. Placing

| Item | What exists | Gap |
|---|---|---|
| New detail for a view at a standard scale | `Detail` command, `crates/curva-commands/src/commands/layouts/detail.rs:250`, with `Scale` option (`:11`, `:173`) and the four projections (`:17`) | None found by reading |
| Moving a detail | Details are frames; moved with the gumball like other objects | To check on a build that the frame moves its detail's view with it |
| Resizing by corners, scale kept | `Size` command (`:14`) and `resize_detail` (`crates/curva-document/src/layouts.rs:637`) | Corner resize by pointer not confirmed; `Size` is typed |
| Copying a detail | `copy_detail_links` (`crates/curva-document/src/layouts/sheet_links.rs:12`) and `copy_details` (`crates/curva-document/src/copying.rs:50`) | To check that a copied frame gets its own view link |
| Aligning two details so plans line up | Nothing found | **Missing.** No align command or function |
| Deleting with undo | Undo covers the layout state (`lib.rs` `record_change`) | To check on a build |

## 2. Working inside a detail

| Item | What exists | Gap |
|---|---|---|
| Double-click in; Escape or double-click outside to leave | `inside_detail` and `leave_detail` used by the command line Escape (`crates/curva-app/src/command_line.rs`) | To check the double-click path on a build |
| Pan without losing the scale | Not checked | To check |
| Lock | `Lock`/`Unlock` (`detail.rs:12-13`) | None found by reading |
| Typed scale | `Scale` (`detail.rs:11`, `scale_row` in `panels/detail_properties.rs`) | None found by reading |

## 3. Text, dimensions and lines on the sheet

| Item | What exists | Gap |
|---|---|---|
| Text and lines in paper millimetres | Sheet annotations are stored on the layout (`layouts.rs`) | To check units on a build |
| Dimension on the sheet measuring through a detail shows the real length | Not checked | **Unverified.** Needs a read of the dimension path for sheets |

## 4. Copying, renumbering, paper size

| Item | What exists | Gap |
|---|---|---|
| Copying a sheet with its details | `CopyLayout` (`crates/curva-commands/src/commands/layouts/copy_layout.rs`), `duplicate_layout` (`crates/curva-document/src/layouts.rs:527`) | To check that details are copied with the sheet |
| Renumbering when a sheet moves | `NumberSheets` (`crates/curva-commands/src/commands/layouts/number_sheets.rs`) | To check it runs on a move |
| Paper size changed afterwards | Paper is set when the sheet is made (`layout.rs:41`); no setter found in the document | **Missing.** No way to change a sheet's paper after it is made |
| Title block follows the new paper | Title block code in `title_block.rs` | Follows only if the paper changes; that change is missing |

## 5. Silent endings and prompts

| Item | What exists | Gap |
|---|---|---|
| No command ends silently | `Step::Failed` carries a message for refusals (layouts `detail.rs` reports `error.detail_locked` and similar) | To check each layouts command on a build |
| Prompts follow Curva's usual form | Prompts are locale keys (`prompt.*`) | To check on a build |

## Missing, in order of use

1. Align two details so their plans line up (item 1).
2. Change a sheet's paper after it is made, with the title block following (item 4).
3. Dimension through a detail reads the real length on the sheet (item 3).
