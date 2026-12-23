# Live plans: status against `live-plans.md` (23 December 2026)

Checked by searching the branches named below. Nothing here is compiled or run by the author; the
cloud lane has to confirm each line.

| Spec point | Status | Where |
|---|---|---|
| §7.1 Fix #193 (moved cylinder's section) | **Missing.** Only a repro test, marked "not yet run". No fix on `main` or on the branches checked. | `c26dca75` on `live-plans-193` |
| §7.2 Marks carry their source object | **Done.** `Mark::Line` carries `source`; picking and snapping use it. | `check/live-sections-view`, `check/live-plans-main` |
| §7.3 Profile the plan build; numbers in `docs/performance.md` | **Done** for the test house (#203), with numbers in the doc. | `check/live-plans-main`, `docs/performance.md` |
| §7.4 Per-object results kept (§4.1) | **Done** on `check/live-plans-spec`. The kept sheet (`print/plan/keep.rs`) keeps each object's placed plan and remakes only the stale ones; `plan_pages.rs` keeps one keeper per page. The shape store is the one already on our branches; `live-plans-193`'s version was dropped in the merge. | `crates/curva-viewport/src/print/plan/keep.rs`, `crates/curva-document/src/shape_store.rs` |
| §7.4 Incremental hidden lines (§4.2) | **Done** for the plan lines, through the kept sheet's footprints. Kernel hidden lines still take the whole model's scene box (`c37e7d56`); that is speed only, not a spec gap. | `keep.rs` `update_footprints` and `make_stale` |
| §7.4 From-scratch comparison test (§5) | **Partly.** A kept-lines test exists on `live-plans-193`; the incremental-against-scratch test needs §4.2. | `live-plans-193` `821d67bc` |
| §7.5 Plans and sections shown in viewports from the page, kept current | **Done** on branches. | `plan_pages.rs`, `pane_drawing.rs` on `check/live-plans-main` |
| §7.6 Picking, selection and snapping on the page | **Done** on the picking branch; not yet on `check/live-plans-main`. | `plan_pick.rs`, `plan_snaps.rs` on `check/live-plans-main-picking` |
| §7.7 Edit's preview held until the update arrives; status-line marker | **Done** on branches (`held_preview.rs`, `updating`). Four finding fixes still open (findings 2 to 4). | `check/live-plans-main-picking` |
| §3, §6 Section page in viewports, one page per pane | **Done** in part. Millimetre placement, overlay and cut-plane test are written, not run. | `check/live-sections-view` `71ddd237` |
| §11 Crisp vector shadows in plans, sections and elevations | **Missing.** Shadows exist only as 3D pictures (`pilot`). No vector shadow shapes on the page. | none |
| §11 Soft shadows (picture) and the style's Shadows layer | **Partly.** The 3D shadow picture exists (`pilot/tests/shadows.rs`); not drawn under a plan page. | `check/live-sections-view` |
| §6 Screen against PDF, no pixel over a quarter of the range | **Not checked here.** | none |

## Next, in spec order

1. §7.1 #193: fix the moved cylinder's section, using the repro test on `live-plans-193` (`c26dca75`).
2. §7.4: incremental hidden lines, on top of the shape store on `live-plans-193`.
3. §11: crisp vector shadows, after steps 1 to 7.
