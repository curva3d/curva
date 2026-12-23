# Status of `layouts-and-views-panels.md`, point by point

Checked against `origin/main` at 024253d4 (23 December 2026) and the branches named below.

**Status values:**
- **Main**: on main now.
- **Branch**: written on a check branch, not yet in main. Named in the row.
- **Waits #1533**: written on `check/pane-scenes-refresh` (#1533 merged with main), so it goes in with the pane-scenes pull request.
- **Missing**: not written anywhere.
- **Building**: being written now, on its own branch from main.

## 0 to 2.2: the Views panel

| Point | Status | Where / note |
|---|---|---|
| Saved view: name, kind, camera or cut, style, layers, sun, lock (§2.1) | Main | `views.rs` on main. No id, scale or folder on main yet. |
| Saved view: scale and folder (§2.1) | Waits #1533 | `SavedView` on the refresh branch has `scale` and `folder`. |
| View ids that survive a rename | Waits #1533 | Refresh branch. |
| Views list: rename, delete, duplicate, update (§2.2) | Branch | `check/views-panel-small` (on the refresh branch, so waits #1533). |
| Folders: list, create, rename, delete, drag in and out (§2.2) | Branch | `check/views-panel-small`. Waits #1533. |
| Place on layout at the view's scale, first free spot | Waits #1533 | The search is `place_view_in_free_space` on `check/views-tidy`. Not ported yet. |
| Drag a view from the panel onto a layout (§2.2, §4) | Missing | The panel has a Place button, not a drag onto the sheet. |
| Picture beside each view (thumbnail) | Missing | |
| Layout number beside a placed view; hollow dot when not placed (§2.2) | Missing | |
| Viewpoints tab (§2.2) | Missing | |
| Lock button and right-click menu (§2.2) | Missing | `locked` is saved on main, but there's no button. |
| Click shows the view; double-click opens it full size (§2.2) | Missing | |
| New view from the viewport, New plan, New section, New elevation (§2.2) | Missing | Partly on `check/views-tidy`. |
| Duplicate with annotation (§2.2, §2.2a) | Waits #1533 | `annotation_views.rs` on the refresh branch. |
| Annotation belongs to its view (§2.2a) | Waits #1533 | Refresh branch. The plan-path filter is fixed there. |
| Live drawings: a view is the live drawing (§2.3) | Main partly | Live plans on main (`plan_pages`). A view-owned drawing waits #1533. |

## 3: the Layouts panel

| Point | Status | Where / note |
|---|---|---|
| Number and name per layout (§3) | Main | `layout_folders::NUMBER` and the rename field. |
| Folders (subsets) in the panel (§3) | Main | `layout_folders` and the panel. |
| Sheet index: number, name, title (§3) | Main | `SheetIndex` in `curva-commands`. |
| Sheet index: scale and date columns | Building | Scale from the sheet's details if they share one; date from its latest revision. |
| Numbering in one go with a prefix | Building | A new command. |
| New layout from a title-block template (§3) | Branch | `check/layout-from-template-main` (e83b484c). Not in main. |
| Duplicate (§3) | Branch | `check/duplicate-layout-main` (74eaeb9c). Not in main. |
| Duplicate with views (§3) | Missing | Needs the views model: waits #1533. |
| Delete says which views the sheet held (§3) | Missing | `sheets_using_view` on the refresh branch can supply it. Waits #1533. |
| Print from the panel (§3) | Main | Print button in the layouts panel. |
| Thumbnails, drawn on another thread (§3) | Branch | `check/layout-thumbnails-main` (8e04e285). Not in main. |

## 4: details show views

| Point | Status | Where / note |
|---|---|---|
| A detail holds the view it shows (§4) | Waits #1533 | `detail_views` on the refresh branch. |
| Drag a view onto a layout to place it (§4) | Missing | See the Views panel row above. |
| Entering a detail changes its view; locks refuse (§4) | Waits #1533 | `inside_detail.rs` on the refresh branch. |
| One view on one layout (§4) | Waits #1533 | `place_view_on_layout` refuses a second placement on the refresh branch. |
| `.3dm` details and named views become views (§4) | Waits #1533 | `curva-3dm` import on the refresh branch. |
| Older Curva files: each detail's camera becomes a view (§4) | Waits #1533 | `detail_views_on_open.rs` on the refresh branch. |
| Detail frame keeps its own scale override (§4) | Main partly | A detail on main has its scale. |
| Copy and paste of a detail to another sheet, Alt-drag (queued for PR #1543) | Missing | Waits for #1543 to reach main. |

## 5: steps

| Step | Status |
|---|---|
| 1. Views as saved items, with the panel | Branch (`check/views-panel-small`), waits #1533 |
| 2. Details show views | Waits #1533 |
| 3. Layouts panel: numbers, folders, Duplicate and with views, Print | Partly on main; Duplicate on a branch; Duplicate with views waits #1533 |
| 4. Title-block templates for New layout | Branch (`check/layout-from-template-main`) |
| 5. Folders and the Viewpoints tab | Folders on a branch, waits #1533; Viewpoints missing |
| 6. Dependent views and drawing references (architecture) | Missing (later) |

## What goes in next, and what waits

- **Building now, from main, no #1533 needed:** the sheet index's scale and date columns, and a numbering command with a prefix.
- **Waits for the branches already written:** Duplicate, title-block templates and thumbnails each go in as their own branch from main.
- **Waits for #1533:** everything that needs a detail to hold a view (§4), the views' scale and folders, and Duplicate with views.
- **Waits for #1543:** Alt-drag and copy and paste of a detail.
- **Missing and not started:** the view picture, the number beside a placed view, the Viewpoints tab, and the lock button.
