# Layouts and views: what is missing

**Checked against:** `docs/specs/layouts-and-views-panels.md` (approved, with the owner's answers of 26 November 2026) and the Rhino expectations in the coordinator's list, by reading the code on `check/views-polish` at 155f9aa79. Not compiled or run. "Done" means the code path exists; "partly" means it exists and something on the list is not shown to hold; "missing" means no code.

Small things first.

## Small

1. **A locked view does not hold the viewport still.** The lock is stored and marked on the row (`panels/views.rs`, `lock_button`), but the viewport still moves a locked view. Spec §2.2 says a locked view cannot be orbited, panned or zoomed by accident. *Partly.*
2. **Copy a layout with its details.** The plain Copy (`copy_layout.rs`) and Duplicate (`duplicate_layout.rs`) give an empty sheet, as the spec asks for Duplicate. Duplicate with views (`duplicate_sheet_with_views`) keeps the details and gives each a copy of its view. The Rhino expectation "copy a layout with its details, the same views" is only met by Duplicate with views, and that also copies views. *Partly.*
3. **Detail scale by list.** The detail's Scale row exists (`ui.detail.scale`). Whether it offers a list as well as typing was not confirmed. The Views panel does have a list (`VIEW_SCALES`). *Partly.*
4. **Double-click in and out of a detail.** `inside_detail.rs` exists and the spec asks for it; the double-click handler was not traced. *Partly, to confirm.*
5. **Delete of a layout names its views.** Delete asks once (`Asked::Delete`), and the folder's delete warns that it keeps its contents, but the layout delete question was not seen naming the views it held. Spec §3. *Partly, to confirm.*
6. **Drag a view onto a layout's row in the Layouts panel.** The Views panel drags views to folders and places them with a sheet open (`DraggedView`). Dropping a view on a layout's row in the Layouts panel was not seen. Spec §6 decision 4. *Partly, to confirm.*
7. **Clone folders kept in step with the levels.** The clone controls exist (`clone_controls`). That a clone folder adds and removes views as levels are added was not confirmed. Owner answer 3. *Partly, to confirm.*
8. **One view on several layouts, and the marker's chosen placement.** Owner answer 2 allows a view on several layouts, with each marker pointing to one chosen placement. The Views panel marks placed views (`sheet_mark`, shows the sheet numbers). Whether a view may sit on more than one sheet and whether a chosen placement exists were not confirmed; no section or elevation marker exists yet to use it. *Partly.*

## Later (not in this branch)

9. **Dependent views** (one large plan over several sheets, spec §5 step 6). *Missing*, with the architecture specialisation.
10. **Drawing references** (section marks that know their sheet). *Missing*; the section line marks show no sheet number until a section view is on a sheet (`check/section-line-main`, 982ae886d).
11. **The section view itself**: a view made from a section line under Sections in the Views panel (step 3 of the section line). *Missing*, waiting for views in main.

## Done

- Views panel: list in folders, folder by kind, group by folder, kind or level, search, rename in place, drag between folders, place, duplicate, duplicate with annotation, delete (asks when placed), lock, scale list, clone folders (`panels/views.rs`, `view_folders.rs`, `view_browse.rs`).
- Layouts panel: numbers (`layout_folders::NUMBER`), folders, order by drag, new from title block templates with Portrait and Landscape, paper and turn from the row menu, copy, duplicate with views, use as template, print ticks, thumbnails (`panels/layouts.rs`, `sheet_thumbs`).
- Details show views: `detail_views` maps each frame to its view; placement and duplication keep it (`sheet_placement.rs`); older files get a view per detail on open (`detail_views_on_open.rs`); `.3dm` details and named views come in as views (`curva-3dm` import `views.rs`).
- Detail properties: projection, width, height, scale, display, locked, print frame, title, title number (`panels/properties.rs`).
- Detail's own hidden layers: set per detail in the layer table (`panels/layer_table.rs`) and used on the sheet (`sheets.rs`).
- Print: a print panel takes the ticked layouts (`panels/print.rs`).

## Not from the spec, from the list

- Panel looks are left to "Redesign Curva's interface".
