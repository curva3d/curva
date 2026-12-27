# Layouts and views: what was missing, and what is now done

**Checked against:** `docs/specs/layouts-and-views-panels.md` (approved, with the owner's answers of 26 November 2026) and the Rhino expectations in the coordinator's list. Read on `check/views-polish` at 155f9aa79, then fixed here. Not compiled or run.

## Fixed on this branch

1. **A locked view or detail refuses orbit, pan and zoom**, with one line: "This view is locked, so it stays put. Click Unlock in the Views panel to move it." (a detail says to untick Locked in Properties). Editing objects in it still works. (`navigation.rs`, `pan.rs`, `inside_detail.rs`; text in `en.txt`.)
2. **A plain Copy and Duplicate of a layout keep its details, each showing the same view.** Copies also keep each detail's title and its print setting. Only the template path still makes an empty sheet. Duplicate with views still makes new copies of the views. (`layouts.rs` `copy_layout`, `duplicate_layout.rs`.)
3. **Detail scale by list and by typing.** The list is 1:1, 1:2, 1:5 … 1:1000 and the enlargements 2:1, 5:1, 10:1. A typed scale takes `1:75` or `75`. (`properties.rs` `typed_scale`; `layouts.rs` `parse_typed_scale`.)
4. **Escape leaves a detail** when nothing is running and nothing typed; Escape clears the selection otherwise. A double-click on the paper leaves it too, as before. (`command_line.rs`.)
5. **Deleting a layout keeps its views.** No question is asked, since no view goes with it. Its details' links are removed, so the views stop counting as placed there. (`layouts.rs` `delete_layout`.)
6. **A view dropped on a layout's row** is placed at its own scale in the middle of the paper, or in the first free space if that spot is taken. (`panels/layouts.rs` `PlaceView`.)
7. **Clone folders follow the levels.** Read: `clone_folders.rs` `follow_levels` runs on every level change (`levels.rs`), and it puts a view away and brings it back as a level goes. Nothing to fix.
8. **A view on several layouts.** Read: placing does not refuse a view placed elsewhere, and the Views panel lists every sheet it is on (hover list, `+n`). The header of `sheet_placement.rs` still said one sheet, now corrected. *Not done:* a marker's chosen placement, since there are no section or elevation markers yet.

## Tests

- 2: `the_copy_keeps_its_details_each_showing_the_same_view_and_one_undo_removes_it` (`duplicate_layout.rs`); `a_plain_copy_keeps_each_detail_showing_the_same_view` (`sheet_placement.rs`).
- 3: `parse_typed_scale` in `layouts/tests.rs`.
- 5: `deleting_a_sheet_keeps_its_views_and_takes_off_their_placement` (`sheet_placement.rs`).
- 6: `a_view_dropped_on_a_sheet_goes_in_the_middle_at_its_own_scale` (`sheet_placement.rs`). The row drop itself is UI and has no test.
- 8: `a_view_may_sit_on_several_sheets_and_each_is_listed` (`sheet_placement.rs`).
- 1 and 4 are interface behaviour (the navigation gate, Escape, the drop on the row). They are not covered by a unit test; they need the app's interface to check, on a live display.

## Still open

- A marker's chosen placement (owner answer 2): waits for section and elevation markers.
- Dependent views (spec §5 step 6), drawing references that know their sheet, and the section view itself (section line step 3).
- The screen shows a section line's full length; only the paper shows dashes. The selection is not yet passed to the outline builder.

## Done before this branch

Views panel: folders, search, grouping, rename, drag between folders, place, duplicate, duplicate with annotation, delete (asks when placed), lock, scale list, clone folders. Layouts panel: numbers, folders, order by drag, templates with Portrait and Landscape, paper and turn from the row menu, copy, duplicate with views, print ticks, thumbnails. Details show views, `.3dm` details and named views come in as views, older files are read. Detail's own hidden layers in the layer table. Panel looks are left to "Redesign Curva's interface".
