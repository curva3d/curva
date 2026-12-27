# Layouts and views: parity with the approved plan

**Checks:** `docs/specs/layouts-and-views-panels.md`, point by point, against the code on this branch
(`check/sheets-parity`, from `dc6c69e53`) and on the lines it can be checked against:

- #1684 (`check/layouts-1-thumbs`): its own commits are already in this branch (`1ff9473d9`); the
  remote head `2d33c1f83` adds only merges of main.
- #1714 (`check/layouts-3-numbering`, head `8aec198d5`) and #1715 (`check/layouts-4-printing`, head
  `6136f788e`, based on #1714): both already in this branch.
- The views line: `check/views-words`, commit `c4680cc61` (it contains `check/views-joined`; the
  Views panel, saved views on details and the older-file reading are on it). `check/revisions`
  (`4bc52206e`) was not needed.

**Status** is whether the point is in the code at all: *there*, *partly there*, or *missing*, in
this branch or on the views line. **Needs the views line** is *yes* when the point depends on saved
views or the Views panel, whether or not they are already in this branch.

| Spec point | Status | Where (file or commit) | Needs the views line |
|---|---|---|---|
| §2.1 A view keeps its name, kind, camera or cut, style, own layers, sun and lock | there | `crates/curva-document/src/views.rs` (`SavedView`) | no |
| §2.1 A view keeps its scale and a folder | there | views line: `views.rs` (`scale`, `folder`) | yes |
| §2.1 / §2.3 A 2D view is a live drawing; placing it places the same drawing | partly | `crates/curva-viewport/src/print/plan.rs`; views line: `panels/new_plan.rs` | yes |
| §2.2 One Views panel: a tree grouped by the user's folders; no Viewpoints tab (owner §6.3) | there | views line: `crates/curva-app/src/panels/views.rs` (`folder_rows`, `grouped_rows`) | yes |
| §2.2 Default folders by kind (3D, Plans, Sections, Elevations, Details) | partly | views line: `new_plan.rs:86` ("Plans"), `panels/views/creating.rs:128` ("Elevations") | yes |
| §2.2 Group by folder, level or kind; search (owner §6.3) | there | views line: `ui.views.by_folder`, `by_kind`, `by_level`, `ui.views.search` | yes |
| §2.2 Clone folders: one set-up view, levels, add or remove as levels change (owner §6.3) | there | views line: `crates/curva-document/src/clone_folders.rs`, `panels/views/clone_change.rs` | yes |
| §2.2 Clone folder: place each view on its own layout (owner §6.3) | missing | none | yes |
| §2.2 Hollow dot for a view not yet on a layout; the layout's number beside a placed view | partly | views line: `ui.views.not_placed`; no number beside the row | yes |
| §2.2 Row: picture, name, scale, lock; rename in place by slow double-click | partly | views line: lock, rename and scale exist; no picture or slow double-click found | yes |
| §2.2 Click shows the view in the active viewport; double-click opens it full size | partly | views line: `ui.view.alone` ("Open on its own") | yes |
| §2.2 New view; New plan, New section, New elevation | there | views line: `ui.views.new_view`, `new_plan`, `new_section`, `new_elevation` | yes |
| §2.2 Duplicate; Duplicate with annotation | there | views line: `ui.views.duplicate`, `duplicate_annotation` | yes |
| §2.2 Delete asks only when placed, and says on which sheets | there | views line: `ui.views.delete_placed`, `delete_title` | yes |
| §2.2 Lock | there | views line: `ui.views.lock`; `ui.view.locked_moved` | yes |
| §2.2 Place on layout (button, or drag the row onto a layout) | there | views line: `ui.views.place`; `DraggedView` in `panels/layouts.rs` | yes |
| §2.2 Update, for a plan or section waiting for it | there | views line: `ui.views.update` | yes |
| §2.2 Folder: new folder, move, drag between folders | there | views line: `panels/views.rs` (`DraggedView` onto folder headers) | yes |
| §3 Layouts: number and name per layout | there | `crates/curva-document/src/layout_folders.rs` (`NUMBER`); `ui.layouts.number` | no |
| §3 Numbers and names read by the title block; sheet index stays right | there | `crates/curva-commands/src/commands/layouts/sheet_index.rs`, `title_block.rs` | no |
| §3 Folders (subsets); a new layout goes in the selected folder | partly | folders: `layout_folders.rs`, `ui.layouts.new_folder`; new sheets join the open sheet's folder (`new_sheet.rs`, `make_from_name`), not the folder picked in the panel | no |
| §3 Numbering can follow the folder (A-1xx, A-2xx) | missing | `number_sheets.rs` numbers in panel order (`number_in_panel_order`) | no |
| §3 New layout with a title block template: paper, orientation, title block and margins in one choice | partly | `new_sheet.rs`; panel dialog `ui.layouts.title_block`, `no_block`, `with_block` (None or Standard only); no margins | no |
| §3 New from template…: the model's own and Curva's standard ones | there | `new_sheet.rs` (`NewLayoutFromTemplate`); `ui.layouts.from_template` | no |
| §3 Duplicate: the layout with its title block and annotation, no details | there | `crates/curva-commands/src/commands/layouts/duplicate_layout.rs` | no |
| §3 Duplicate with views: new copies of its views, so the copy can change on its own | partly | `copy_layout.rs` (`CopyLayout`, "Copy with views") keeps details showing the same view; views line: `duplicate_layout.rs` | yes |
| §3 Copy, and Paste to another model | there | `crates/curva-app/src/panels/layouts/sheet_clip.rs`; `ui.layouts.copy_sheet`, `paste_sheet`; "Paste: a sheet from another file keeps its details" (`29d6f7b8e`) | no |
| §3 Delete asks once | there | `crates/curva-app/src/panels/layouts.rs` (`Asked::Delete`) | no |
| §3 Delete says which views the layout held (the views stay in the panel) | there | views line: `panels/layouts/delete.rs`; `crates/curva-document/src/layout_views.rs` (`views_on_layout`) | yes |
| §3 Print from the panel | there | `panels/layouts.rs` (`Asked::Print`); `ui.layouts.print` | no |
| §3 Thumbnails, drawn on another thread and kept until the layout changes | there | `d54052bb4`, `dc6c69e53` ("Layout text: a change bumps the document revision"); #1684 (`1ff9473d9`) | no |
| §3 Reorder: move up, move down, drag | there | `panels/layouts.rs` (`Move up`, `Move down`, drag by row) | no |
| §4 A detail holds the view it shows | there | views line: `crates/curva-document/src/layout_views.rs`, `view_folders.rs` (`detail_view`), `detail_views` in state | yes |
| §4 A detail may override the scale only; scale, style and layers come from the view | partly | `crates/curva-document/src/layouts.rs` (`Detail.scale`, `display`, `hidden_layers`); view link on the views line | yes |
| §4 Placing: Detail asks for a view ("New view from these settings" by default) | missing | none (`en.txt` has no such prompt) | yes |
| §4 Drag a view from the Views panel onto a layout, placed at its own scale | there | views line: `panels/layouts.rs` (`DraggedView`, "placed at its own scale in the paper's middle") | yes |
| §4 / §6.4 A view dropped on a layout's row lands in its first free space | partly | views line: placed in the paper's middle, not the first free space | yes |
| §4 Entering a detail and orbiting changes its view, unless the view or detail is locked | partly | `detail.rs` (`Enable`, `Locked`); view lock on views line (`ui.view.locked_moved`) | yes |
| §6.2 (owner) A view can sit on several layouts; the Views panel shows every layout it is on | missing | none (no placement list in the views line) | yes |
| §6.2 (owner) A section, elevation or detail marker points to one chosen placement, changeable in its properties | missing | views line: `0bad2673b` shows the sheet number under a mark; no placement choice | yes |
| §4 Files from Rhino: each .3dm detail becomes a view in a folder named after its layout; Named views become a "Named views" folder | partly | `crates/curva-3dm/src/import/views.rs` (detail outline and camera only); views line: named views folder (`import/views.rs:119`) | yes |
| §4 Older Curva files: each detail's own camera becomes a view when the file opens | there | views line: `crates/curva-document/src/detail_views_on_open.rs` | yes |
| §6.3 (owner) Cameras are saved positions, as Rhino's named views | there | `crates/curva-document/src/views.rs` (`SavedView`); `crates/curva-app/src/named_views.rs` | no |
| §5 step 6: dependent views (one plan over several sheets) | missing | none | yes |
| §5 step 6: drawing references (section marks know their sheet) | partly | views line: `0bad2673b`, `a4f7c9641` (callout and mark text from views and sheets) | yes |

**Count:** there 26, partly there 13, missing 6 (45 points).

## Build next, no views line

1. **New layout goes in the folder selected in the Layouts panel** (§3). Today the new sheet takes the
   open sheet's folder (`make_from_name` in `new_sheet.rs`). The panel already keeps the picked row
   (`picked: Option<Row>`), so the folder can come from there. Needs a compile: the panel's new-sheet
   path runs through the processor, so the folder must be set inside the same undo step.
2. **Numbering can follow the folder, A-1xx and A-2xx** (§3). `NumberSheets` numbers in panel order
   only. The scheme (which folder gets which hundred) is not in the spec, so the owner should confirm
   it first.
3. **New layout with a title block template and margins** (§3). Only None and Standard exist, and
   margins are not in the model. Needs a decision on where margins are stored (a saved-file field).

## Wait for the views line

These depend on saved views and the Views panel, so they wait until `check/views-words` is merged:

1. Views keep a scale and a folder; 2D views as live drawings.
2. Views panel: default folders by kind, the number beside a placed view, row details, click and
   double-click.
3. Clone folders: place each on its own layout.
4. Duplicate with views, with new copies of the views.
5. Details hold their view; Detail asks for a view at placing.
6. A dropped view lands in the first free space; entering a detail and the lock.
7. One view on several layouts; the marker's chosen placement.
8. .3dm details and named views as views (the older-file reading is on the views line and is checked there).
9. Dependent views, and drawing references that know their sheet.

Nothing here is pushed. The views line is not merged into this branch.
