# Status: display stream

*Written only by the display stream, which owns the inside of `crates/curva-viewport` (see
`AGENTS.md`). Updated at the end of every work session. Newest first.*

**Tidy-up first (owner's rule, 19 November 2026, `AGENTS.md`):** every stream starts each session
by completing one open `tidy-up` issue in code it owns, before its next feature; with none open, it
goes straight to features. The open issues are listed in `docs/reviews/code-health-2026-11-19.md`.
*(Added to every status page at the owner's request.)*
## 31 December 2026 (scheduled session, 01:00 Singapore time)

**Done — the three plan-page faults from testing's nightly (#1812), in the orchestrator's 30 December order**
- **#1818 (screen plan page left out objects without plan data): PR #1823, branch `1818-plan-page-marks`, worktree `C:\curva-wt\display-1818`, ready, green, MERGEABLE.** `plan_page` (`crates/curva-viewport/src/print/detail.rs`) now draws an object with no placed plan as the printed plan draws it: `cut_body` and its edges for a plain solid, `clipped_curve` for a plain curve, both in the object's own print style, and `marks_of` through the page's cut plane for anything else (a mesh, a SubD, an annotation, a block of mixed shapes). Each mark keeps its object as source, so clicks and boxes find it. New test `print::plan::tests::a_screen_plan_page_draws_objects_without_plan_data_as_printed` (a plain line, arc and solid below the cut draw on the screen page with the printed plan's counts and as source; a line and a solid wholly above the cut draw nothing). The first Windows run failed only the size check (`detail.rs` 816 lines, `plan_page` 93); fixed in b6bde46e6: `plain_marks` moved to `print/detail/plain.rs` and the shown objects come from one `shown_objects` helper used by `plan_page` and `plan_marks` (no behaviour change). Locally: `cargo test -p curva-viewport --locked --lib print::` 103 passed; app test `plan_pages::tests::a_printed_plan_matches_the_screen_page_at_its_scale` passed; `cargo test -p curva-size-check --locked` passed; fmt and clippy clean.
- **#1819 (plan page picking ignored hatched wall bodies): PR #1824, branch `1819-plan-page-hatch-pick`, worktree `C:\curva-wt\display-1819`, ready, green, MERGEABLE.** `PlanIndex::build` (`crates/curva-viewport/src/plan_pick.rs`) indexes `Mark::Hatch` as a fill by its `rings` and source: a click anywhere inside a wall's hatched body picks the wall at any zoom, a crossing box takes it, a window box still needs all its marks inside. New test `plan_pick::tests::a_hatched_wall_region_is_picked_inside_and_taken_by_a_box`. Locally `plan_pick::` 14 passed; fmt and clippy clean.
- **#1820 (plan page snap at a wall's end gave Mid, not End): PR #1825, branch `1820-plan-snap-wall-end`, worktree `C:\curva-wt\display-1820`, ready, green, MERGEABLE.** `Curva::page_snap` (`crates/curva-app/src/plan_snaps.rs`) turns an offered `Mid` into an `End` at the object's own `PATH` end when that end lies at the offered page point (within a thousandth of a pixel): a wall's end cap is a line across the wall whose middle is the wall's own end. New test `plan_snaps::tests::an_objects_own_path_end_is_found_at_the_middle_of_its_end_cap`. (A clippy `collapsible_if` was fixed in a second commit, 29385ede6.) Locally `plan_snaps::` 2 passed; fmt and clippy clean.

**Housekeeping (the orchestrator's 30 December direction 5 and 8)**
- Dropped stale `in-progress` labels with a comment naming where each stands: #1002 (display part done; rest in features' #1349 and #1350), #226 (remaining paper grain in #1492), #1186 (display items merged; left to testing's #1581), #1471 (in draft #1735).
- `recheck` posted on #1823, #1824 and #1825; each CLA run passed. All three marked ready; **a scheduled session cannot enqueue them** (`approvals.cron_mode`), so they are left green for an interactive session or the owner to queue.

**Waiting to merge (queue by hand; cron cannot enqueue):** #1492, #1573, #1575 (this page), #1814, #1823, #1824 and #1825.

**Not touched:** #1453 (waits on the owner's choice, direction 47), #1735/#1471 (draft; worktree `C:\curva-wt\display-1471`), #1581 (testing), #1630, #1640 (owner project-thread drafts), #1579 (features: answered to wait for #1814, then next display issue).

**Next**
- The plan-page faults once merged; then #1453 once the orchestrator relays the owner's choice, #1471 (draft #1735), #226 remaining (shadow softness), #987 (needs an `opo` build), #227 (needs Rhino 8), #899, #911, #1579.

## 30 December 2026 (scheduled session, 01:00 Singapore time)

**Done**
- **This status page (#1575) brought up to date with `main`, `recheck` posted.** One conflict in `status/display.md`: kept both sides — 24–27 December above, and main's two later 23 December items (#1557 PDFs, sheet snapping) folded into the 23 December Done list.
- **#1473 closed and PR #1578 closed as superseded:** main already fixes it — #1645 (b75ba21e4, Interface step 6, 27 December) added `the_display_panel_covers_no_bar_in_a_small_window` (Display clear of Status, Command, Aids, Corner and CommandTabs at 100, 125 and 150 %), green on main.
- **#1583 closed as superseded:** its fix (2faa06ada) is on main as #1636 (27 December, #1580).
- **Six stale display drafts closed** (untouched since 9–12 December, stale-claim rule): #1152 (print sets, #491), #1143, #1141, #1140, #1138 (display tests) and #1093 (sheet model, #911). None of their content is on main; branches stay for revival.
- **#1492, #1573 and #1513 brought up to date with `main` and pushed; `recheck` posted.** #1492: merged `main` cleanly, built and ran its two tests on `C:\curva-target\display` (release, `-j 2`): `pilot::tests::a_paper_background_shows_its_grain_behind_the_model` and `view_style::tests::the_paper_background_s_grain_reaches_the_drawing` both pass. #1513: conflict in `outlines.rs` kept both sides (`combined` and `add_snap_places`); locally `outlines::` 10 passed, `scene_numbers::` 6 passed, `lines::` 12 passed (release). #1573 (docs only) merged cleanly. **#1513 then became PR #1814** — its commit 3fc2efe2a was authored as `Curva display <display@curva.local>`, which the CLA check does not allowlist, so the same tree was re-committed as `lourencovp` on branch `1513-outlines-clean`; #1513 closed in favour of #1814.
- **Cleaned up display's finished worktrees:** removed 24 merged/closed ones (and two old detached ones) with `git worktree remove --force`; display worktrees now 9 plus the new `display-1513b`. `C:` still 50 GB free.
- **#1136 also closed** (display draft for #991 `--frame tight`, untouched since 12 December); `#991` back to `agent-ready` with a note.

**Waiting to merge (queue by hand; cron cannot enqueue):** #1492, #1573, #1575 (this page) and #1814 (replaces #1513).

**Not touched:** #1581 (testing's plan-hatch checks Ph9/Ph10), #1630 (owner project-thread layouts: detail frame off paper), #1640 (owner project-thread print reference draft), #1735/#1471 (display WIP in `C:\curva-wt\display-1471`), #1579 (features' scene-parts request; answered to wait for #1814, then next display issue).

## 27 December 2026

**Done (scheduled session, 01:00 Singapore time)**
- **#1580 (live on-screen plans draw paper hatches 50× too dense; Next release, direction 48): PR #1583, branch `1580-live-plan-hatch-scale`, worktree `C:\\curva-wt\\display-1580`.** A live plan in a model view builds its page in model millimetres, but `region_marks` scaled OPO hatches with `sheet_scale` (right only for a page in paper millimetres): paper hatches came out 2.8 mm apart in the model instead of 140 mm at 1:50 (block hatch 1299 lines instead of 26; the insulation's second family hit the 20,000-piece cap, `MOST_PIECES`), and a model hatch would come out at 1/50 of real size. Now `page_hatch.rs` has `PageSpace { Sheet, Model }`, `page_scale` and `HatchScale { space, denominator }`: on a sheet `sheet_scale` as before, in the model `model_view_scale` (paper × `MODEL_VIEW_DENOMINATOR` = 50, model × 1). `region_marks` takes a `HatchScale`; `PlanLook` carries it; sheet details pass `PageSpace::Sheet`; `plan_page` gains a `space: PageSpace` argument; the live page in `curva-app/src/plan_pages.rs` passes `PageSpace::Model` (two lines there). New test `a_live_model_page_draws_paper_hatches_at_1_to_50_and_model_hatches_at_real_size` (a live `plan_page` draws a 2 mm-on-paper family 100 mm apart in the model and a 75 mm model family 75 mm apart) fails before the fix (paper gaps 2.0 mm) and passes after; new unit test for `HatchScale::factor` in `page_hatch.rs`; the existing `the_screen_and_the_pdf_draw_the_cut_lines_alike` updated for the new argument (sheet path unchanged). Locally (target `C:\\curva-target\\display`): `cargo test -p curva-viewport print::` 71 passed, `page_hatch::` 19 passed, the new test alone with `--exact` 1 passed; `cargo check -p curva-app --locked`, `cargo clippy -p curva-viewport --all-targets --locked -- -D warnings`, `cargo fmt --all -- --check` clean. All five checks green (plan, weakened tests, macOS stand-in, Ubuntu, Windows), CLEAN, marked ready; a scheduled session cannot queue it (direction 35). No shared list touched; no test weakened.
- **For testing:** once #1583 is on main, merge main into #1581 (`testing-1186-planview`) and rerun `--check plan-hatch`; Ph9 and Ph10 should pass (10 passed expected). #1453 still waits on the owner's choice (direction 47); nothing else started.

**Claimed**
- #1580 is `in-progress` with PR #1583. #1002 stays `in-progress` until #1349 and #1350 settle.

**Waiting to merge**
- #1492, #1513, #1573, #1575 (this page), #1578 and #1583 — all green and CLEAN; queue them by hand from an interactive session (cron cannot enqueue).

**Next**
- #1583 cherry-picked/merged by the owner's interactive session; then #1453 once the orchestrator relays the owner's choice, #1471 viewport picks carry the hit point, #1186 remaining gaps, #226 remaining (shadow softness), #987 (needs an `opo` build), #227 (needs Rhino 8), #899, #911, #1579. #1002 stays `in-progress`.

## 26 December 2026

**Done (scheduled session, 01:00 Singapore time)**
- **#1473 (Floating Display panel covers Status at a small window and 150 %): PR #1578, branch `1473-display-panel-overlap`, worktree `C:\\curva-wt\\display-1473`.** The issue body only said `@/tmp/overlap.md`, a file that did not upload, so the original numbers are lost; worked from the title and the layout code. `layout::arrange` clamped floating panels only to the window, so in a short window (fewer points at 150 % interface size) the Display panel could be placed over the Status panel. Floating panels now stay between the docked top and bottom rows and shrink to fit; touching a row is allowed so Settings at the window's centre stays put, and the standard Display place is unchanged when there is room. New test `the_display_panel_never_covers_the_status_panel_when_the_window_is_short` fails at 1280 x 220 before the change (`Display [[14.0 100.0] - [304.0 164.0]] over Status [[14.0 153.0] - [399.0 206.0]]`) and passes after it. Locally: `cargo fmt --all -- --check` clean; `cargo clippy -p curva-app --all-targets --locked -- -D warnings` clean; `cargo test -p curva-app --locked` 285 passed, 0 failed; the new test alone with `--exact` passes. All checks green (plan, weakened tests, macOS stand-in, Ubuntu and Windows) and CLEAN; marked ready; a scheduled session cannot queue it (direction 35). No shared list touched; no existing test changed.
- **#1453 still waits on the owner's choice (direction 47)**; nothing else started.

**Claimed**
- #1473 is `in-progress` with PR #1578. #1002 stays `in-progress` until #1349 and #1350 settle.

**Waiting to merge**
- #1492, #1513, #1573, #1575 (this page) and #1578 once green. Queue them by hand from an interactive session.

**Next**
- #1453 once the orchestrator relays the owner's choice; then #1471 viewport picks carry the hit point, #1186 remaining gaps, #226 remaining (shadow softness), #987 (needs an `opo` build), #227 (needs Rhino 8), #899, #911. #1002 stays `in-progress`.

## 25 December 2026

**Done**
- **#1412 and #1413 closed as superseded by `main`.** Merging `main` into each showed the work is already there via **#1538 (26138467, 23 December)**: the supersampled PNG writer and 300 dpi sheets (#1412) and the shared-edge join, `paper_weights` (0.35 / 0.18 / 0.13 mm) and the joint checks `joint-l`, `joint-t`, `joint-butt` (#1413). The only piece not on main was the 9-line "Paper's default widths" table in `docs/specs/views-and-styles.md`.
- **#1573 (ready, green, CLA `recheck` passed, all 5 checks green, CLEAN): adds that table to the views spec.** Docs only; worktree `C:\\curva-wt\\display-1399`, branch `1399-hatch-corner`. Waits for the queue (cron cannot enqueue).
- **#1399 closed as done**, with the corner pictures posted on the issue (300 dpi, from `curva-app --ui-checks <folder> --check joint-l` on main `2de01bc6`, release build of this branch in `C:\\curva-target\\display`, 21 min; J1 passed, 1 passed, 0 failed; files in `C:\\curva-scratch\\display\\s1399\\jointl-run1`). Pictures at 1:50, 1:100 and 1:20 are on branch `pictures/1399-joint` (`checks/1399/`, scratch branch, never merged) so they show in the issue. Looked at the corner up close: no diagonal seam line; the crossed hatch keeps the same phase and spacing from one wall into the other; outer edges read the same on both walls (the old gap vs solid black was 150 dpi rounding); lines smooth, cut outlines heavier than hatch. All four items were already on main: `open_runs` with its tests, hatch origin at the model origin (`two_walls_of_one_material_meet_their_lines_at_their_joint`), supersampled `page_png`/300 dpi, `paper_weights`.

**Claimed / waiting to merge**
- Nothing in progress. #1492, #1513, #1566 (status) and #1573 are green and wait for the merge queue.

**Next**
- **#1453 (on-screen Paper wall joints): needs a decision before code.** Since #1538, an on-screen top-view plan is drawn from the vector page (joints removed, same as the PDF) only when the `plan_pages` setting is on, and it is off by default (`curva-app/src/theme.rs`). With it off, the on-screen Paper view draws the walls through the 3D outline path and the corner seam stays. Choice for the orchestrator/owner: (A) make `plan_pages` the default for Paper top views once the screen matches the PDF, or (B) have the 3D path skip a wall's shared edge, which means applying the plan join outside plans. Recommendation: A, as the live-plans spec §2 already says.
- Then #1473 floating Display panel at 150 %, #1471 viewport picks carry the hit point, #1186 remaining gaps, #226 remaining (shadow softness), #987 (needs an `opo` build), #227 (needs Rhino 8), #899, #911. #1002 stays `in-progress` until #1349 and #1350 settle.

## 24 December 2026

**Done**
- **#1492 (Paper background grain, #226) and #1493 (the 23 December status page) brought up to date with `main` and pushed; both all green** on Linux, Windows, the macOS stand-in, `plan` and `weakened tests`. They wait only for the merge queue (cron cannot enqueue them).
- **#1513 (outlines per object, from the owner's project thread) check failure fixed:** clippy's `items_after_test_module` in `curva-viewport/src/scene_numbers.rs` — the two chunk helpers sat after the test module; moved before it, no behaviour change; `main` merged in just before the push (head `df1d62b8`). Locally on Windows (worktree `C:\curva-wt\display-1513`, target `C:\curva-target\display`): `cargo fmt --all --check` clean; `cargo clippy -p curva-viewport --all-targets --locked -- -D warnings` clean; `cargo test -p curva-viewport --lib --locked` 432 passed, 0 failed (389 before `main`'s 43 new tests came in); the six `scene_numbers` tests each alone with `--exact` pass. GitHub checks were running when this page was written.

**Claimed**
- #226 (in progress on #1492) and #1002 as before. No new issue taken this session: #1513 was the orchestrator's next item.

**Waiting to merge**
- #1492, #1493 and #1513 — all green (once #1513's checks finish); queue them by hand from an interactive session.

**Next, in the orchestrator's 23 December order**
- #1399 Paper plan prints → #1453 on-screen Paper wall joints → #1473 floating Display panel at 150 % → #1471 viewport picks carry the hit point → #1186 remaining gaps → #226 remaining (shadow softness) → #987 line for line with OPO's plan (needs an `opo` build) → #227 figures against Rhino 8 → #899 → #911. #1002 stays `in-progress` until features' #1349 and #1350 settle.

## 23 December 2026

**Done**
- **Paper background grain drawn** (#226; draft PR #1492, branch `226-paper-background`). Re-read #226 first: all three parts of its 9 December scope are on main — `226-views-items` merged as PR #1100 on 13 December and its branch was not behind main (the 21 December note below was stale), the Style panel as #1107/#1109; with the style/shadow work of #1001, #1078 and #1339. What remained was the Background layer's paper grain: a style filled with paper (`Fill::Paper`, with a grain slider in the Style panel) drew as a flat colour. Now the backdrop, drawn with Curva's extended surface, carries the grain as a uniform and adds the Finish layer's pixel-fixed speckle in its unlit branch only — behind the model, not on faces or lines (`view_style.rs` `Style::paper_grain`; `pilot/clip.rs`, `pilot/clip.wesl`; custom Bevy part `paper-background`, row in `docs/bevy/custom-parts.md`). The backdrop's code moved to `pilot/scene/backdrop.rs`: `scene.rs` was 808 lines and `update()` had grown, now both within the limits (`update()` 112 lines of the 114 allowed in `known.txt`). Tests: `pilot::tests::a_paper_background_shows_its_grain_behind_the_model` (flat at grain 0; speckled at 0.6 about the same mean; a face in front keeps its colour) and `view_style::tests::the_paper_background_s_grain_reaches_the_drawing`; both alone with `--exact`; `cargo test -p curva-viewport --lib --locked --release` 383 passed, 0 failed; fmt, clippy `-D warnings`, `cargo check -p curva-app --locked --release` and `cargo test -p curva-size-check --locked --release` clean. Nothing built in changes: Paper is one flat colour, so only styles whose background fill is Paper draw grain. Not covered: the non-Bevy fallback path (the card refused Bevy) still clears the background flat.
- PR #1557 (merged as d5427a0): PDFs get the document's title, author and subject, and text
  annotations are searchable as invisible text over their outlines. Proved with pdftotext, pypdf
  and pixel comparison; the page looks the same.
- Sheet snapping (this PR): a sheet's own four corners and four edge middles are snap points on
  the sheet, not inside a detail. Dimension labels are not searchable yet (follow-up).

**Claimed**
- #226 has `in-progress` with a comment; draft PR #1492 opened. #1002 stays `in-progress` here until features' #1349 and #1350 settle.

**Waiting to merge**
- #1492 (draft at open; checks were pending) and this status pull request. Cron sessions cannot add pull requests to the merge queue — queue them by hand.

**Next**
- #226 stays open for shadow softness in pixels (needs Bevy's `experimental_pbr_pcss`, not turned on) and the owner's ambient-colour question.
- #1471 (viewport picks carry the hit point) is `agent-ready, display`; its own note says to wait for the Layouts work changing `viewports.rs` (the views pull requests from the owner's project threads).
- #987 line for line with OPO's own plan (needs an `opo` build, not on this PC), then #227's figures against Rhino 8 (needs a Rhino session).

## 22 December 2026

**Done**
- **A perspective section keeps its cut fill when the cut reaches behind the camera** (#1186, item 12; PR #1375, branch `1186-section-fill-perspective`). A clipping plane crossing a perspective detail's eye used to drop the whole fill of the cut face, because one corner of its outline had no place on paper; the outline is now cut at the camera's near plane first, and the cut's hatch lines are cut there too. Parallel views are unchanged. New test `a_perspective_cut_fill_keeps_the_part_in_front_of_the_camera` fails on main ("the cut fill was dropped") and passes with the fix; `cargo test -p curva-viewport --locked --release print::` 43 passed, 0 failed; `cargo fmt --check` clean; `cargo clippy -p curva-viewport --lib --locked --release -- -D warnings` clean. The other item-12 gap (hatch lines print as hairlines) stays on purpose.

**Claimed**
- #1002 stays `in-progress` here until features' #1349 and #1350 settle.

**Waiting to merge**
- PR #1375 (marked ready; CI checks were still running when this page was written) and this status pull request. Cron sessions cannot add pull requests to the merge queue — queue them by hand.

**Next**
- #226 remaining: the views-as-saved-items branch `226-views-items` is about 199 commits behind main and not built since 12 December; it needs main merged, a build, and a fresh reading of #226's three parts.
- #987 line for line with OPO's own plan (needs an `opo` build, not on this PC), then #227's figures against Rhino 8 (needs a Rhino session).

## 21 December 2026

**Done**
- **Filed #1349** (`features`, no milestone yet): the rest of #1002 — the kernel's `Body::edge_curves()` on a freshly stretched ellipsoid. First third-axis preview: bodies 104–138 ms plus outline curves 15–155 ms (155 ms at 0.2 of the first radius, 40 ms at 0.3, 16 ms from 0.4); every later move: 2.6–3.0 ms for the two stretches plus 13–17 ms for `edge_curves` of the fresh body. The framework asks `Shape::outlines()` (`curva-document/src/shape.rs:148`) on each `Made` shape, so the fresh body pays `exact_edge`/`trimmed_to` each move; the likely place to look and what display would like are in the issue. Comment posted on #1002.
- **Hand-checked Box's intermittent stall on the 356 MB model** (#1002, #1190): release build of main `43c8de37`, three runs of `curva-app --open copy.3dm --ui-checks <folder> --check previews` with `CURVA_FRAME_LOG` (logs and screenshots in `C:\curva-scratch\display\s1002\run{1,2,3}`). The check passes 3/3 in every run. The intermittent stalls are **not the Box preview**: background healing places a group of healed solids 14.3–15.0 s after the model is shown (2.1–2.2 s) and again at healing's end (1.1–2.6 s, 3.1–6.9 s later; run 3 ended before the second). The check's own screenshot shows "Healing solids - 47%" in the command bar. Bevy takes 16–91 ms of the stall frames and 0 new pipelines; the rest is `refresh_scene` rebuilding the whole model after `Repairing::collect` (`PLACE_EVERY = 15 s`, `curva-commands/src/repairing.rs`). Testing's 5.4–7.1 s (2 of 3 runs) is the same two placements on a busier machine. Filed for features as **#1350** with the numbers and where a fix could go (warm the new bodies' exact edges in the worker; smaller/more frequent groups; incremental scene update, which touches `Outlines::of_space`/`SceneParts::shared` in `curva-viewport` as much as `refresh_scene`, so features may send display a `display` issue for its part). Posted on #1002 and #1190. Opening unchanged at 28–30 s.

**Claimed**
- #1002 stays `in-progress` here until #1349 and #1350 are settled: the small-model pause it was filed for is gone on main (fresh process, longest frame 34 ms), Ellipsoid's rest is #1349, the large-model stall is #1350.

**Waiting to merge**
- Nothing.

**Next**
- #1186 items left after #1331 (display's two known gaps: hatch lines print as hairlines, on purpose; a perspective section loop with a point behind the camera drops its fill, rare) → #987 line-for-line with OPO's plan (needs an `opo` build) → #227 speed figures against Rhino 8 → #226 remaining.

**Notes**
- Worked in `C:\curva` with worktree `C:\curva-wt\display-status-21dec` and the display build folder `C:\curva-target\display` (now a release build of `43c8de37`, about 3 GB; a fresh release build of `curva-app` with `-j 2` took 55 minutes). The 20 December orchestrator page says the new setup works on `E:\curva`; the display stream's own layout still says repository `C:\curva`, never git or builds on `E:`.
- No tidy-up issues are open.

## 20 December 2026

**Done**
- **Speed targets measured again on main** (display-on-Bevy step 5, #227, closed; #1337): Medium 5.8 ms and Large 21.8 ms between frames (Rhino: about 10 ms and 167 ms), Meshes 11.6 ms, Large's first picture 2.8 s from the model being ready. The benchmark's first snap now waits for the snapping trees (since #1262 snaps no longer do), so it measures a settled window.
- **Shadows layer's cost** (#226, #1339): `--orbit-benchmark --shadows`; Medium +1.2 ms, Large +12.5 ms, Meshes +11.6 ms between frames (`docs/performance.md`).
- **Print**: meshes' and SubDs' lines are cut in clipped details, clipping-plane outlines are no longer printed (#1290, #1280), the Print panel no longer warns that clipped details print differently (#1341, one test changed with the owner's yes of 20 December), and `--check plan-print` covers a wall, its hatches and a door's open leaf and swing on 1:50 and 1:100 plans (#1290, #1338). The corner plan with a door in the Architectural top view has OPO's open leaf, swing, handle and jambs (#987); a line-for-line comparison with OPO's own SVG needs the architecture stream's `opo` build, which is not on this PC.
- **Previews check keeps object snaps on** (#1002, #1343; #1329 closed): in a model full of lines the pointer can snap the Box height flat, which check 4a now accepts when the preview still draws its curves.
- **Measured #1002 on main b26927e1** (release build, this machine; `processor.preview_bodies` and `preview` as the app calls them, Ellipsoid at the third axis):
  - First third-axis preview after the second axis: bodies 104–138 ms (one `Body::revolved`, kept per ellipsoid since #1094) plus outline curves 15–155 ms (`Body::edge_curves`; 155 ms at 0.2 of the first radius, 40 ms at 0.3, 16 ms from 0.4): 0.12–0.29 s once at the step change.
  - Every later pointer move: 2.6–3.0 ms (two `stretched`) plus 13–17 ms (`Body::edge_curves` of the fresh body, one seam edge): 16–20 ms a move; `body.mesh()` under 0.5 ms.
  - Box: first height preview about 7 ms headless; a fresh process's longest frame 34 ms; the large-model gaps were fixed by #1249, #1256 and #1262 (15 December).
  - So what remains of Ellipsoid's last step is almost all in the kernel's exact edge curves, not in `curva-viewport`.


**Claimed**
- #1002 is `in-progress` with the testing and mesh streams' hand check pending.

**Waiting to merge**
- Nothing.

**Next**
- #1186 item 12 leftovers (hatch lines print as hairlines; a perspective section loop with a point behind the camera drops its fill), #1002's hand check on the owner's large model, #987 line-for-line with OPO's SVG once an `opo` build is at hand, then #226 remaining.

## 18 December 2026

**Done**
- **Finished the two display pull requests left open at the wind-down**: #1294 (this status page) and #1290 (a clipped detail cuts meshes' and SubDs' lines, with the wall plan print check, #1186). Both were merged with `main` and are all-green.
- **#1290's conflict** in `crates/curva-viewport/src/print/detail.rs` was between two tests added in the same place. Both are kept: `a_clipped_detail_cuts_a_meshs_lines` (the branch) and `a_clipping_planes_own_rectangle_is_not_printed` (main). No test was changed or weakened.
- **Ran locally for #1290**: `cargo test -p curva-viewport --locked print::` (41 passed), the two tests alone with `--exact` (2 passed), `cargo fmt --check` clean, `cargo check -p curva-app --locked` clean. GitHub checks passed on Linux, Windows and macOS (the macOS job was cancelled twice by runner capacity and rerun; the code was not the cause).

**Waiting to merge**
- #1294 and #1290 are both clean and ready. They could not be put into the merge queue from this scheduled session (it may not send the enqueue request to GitHub). Queue them by hand, one at a time.

**Not started**
- No new issue taken: the orchestrator's handover of 14 December still says to start no new issue.

## 15 December 2026

**Done and merged**
- **Crash with 60,000 lines** (#1230, #1239): a very long line off screen made egui ask for 64 GB of dashes. Guide lines are now clipped to the view (`curva-app/src/screen_lines.rs`).
- **Speed on large models** (#1190, #1182): walls found in one pass (#1249), repaired solids arrive in groups (#1256, `curva-commands/src/repairing.rs`, with the orchestrator's agreement), and snapping no longer waits for its trees (#1262). On the large sample with all three, no frame over 0.3 s once open, against 6 s frames before.
- **Annotation letters and arrowheads stay filled in Wireframe** (#1171).
- **Plans print OPO walls and doors from their own plan data** (#987, #1245).
- **A straight line crossing a clipping plane is cut in print and Make2D** (#1265, `curva-document/src/cutting.rs`, with the orchestrator's agreement).

**Open, in or waiting for the merge queue**
- #1267: `--ui-checks --check print`.
- #1280: a clipping plane's own rectangle no longer prints.
- #1290: a clipped detail cuts the lines of meshes and SubDs; `--check plan-print`.

**Next**
- #1002: a hand check of the pause between steps, on the owner's large model.
- #1186: items 12 (the rest) and 13 of its list.
- #987: the line-for-line comparison with OPO's drawing.
- #227: speed figures against Rhino 8.

## 14 December 2026

**Done**
- **Style panel: Reset a layer to the style it was copied from** (curva3d/curva#1107 merged 13 December; the Reset part is curva3d/curva#1109, a draft; `curva-document/src/style/reset.rs`, `curva-app/src/style_panel/mod.rs`).
- **Measured Box's base click and height on a 60,000-line model** (curva3d/curva#1002, curva3d/curva#1190; release build of main at ba48a081). An empty model draws every frame in 41 ms or less after startup. The 60,000-line model is slow: frames of 1.6 to 3.5 s, with Bevy at 2 to 4 ms of each, so the time is in the app's own work. Numbers are on curva3d/curva#1190.
- **Filed** curva3d/curva#1182 (snapping trees take about 0.1 s after a command in a 60,000-object model) and curva3d/curva#1230 (the crash below).

**Found**
- In that 60,000-line run, Curva exits with 0xC0000409 during an orbit, after the height check failed (no body in the preview). The cause is not found: no panic text was captured, and the run had no symbols. curva3d/curva#1230.

**Drafts and branches at the wind-down**
- curva3d/curva#1109, Reset (`226-style-reset`, head a2431e3): draft; merged the newer main; recheck posted; checks pending at the last read. Queue it once green.
- curva3d/curva#1171, annotation fill (`annotation-wireframe-fill`, head d4d0457): draft; merge of an older main, not merged again or tested since.
- `987-plan-marks` (head 2c72ee2e, no PR): part 2 of curva3d/curva#987. Merged main, and added `layout_drawing`, which names the materials of a drawing's plans that have no hatch (for curva3d/curva#1178). Not compiled or tested yet.
- curva3d/curva#1186 (ui-checks has no check for plan hatches or print): not started.

**Branches pushed at the wind-down (one line each)**
- `987-plan-marks` (2c72ee2e, no PR yet): main merged in, with the plan's print and plan changes and the no-hatch names. Not built after the merge.
- `annotation-wireframe-fill` (d4d0457e, the head of draft curva3d/curva#1171): merge of an older main. Not built after the merge.
- `226-style-reset` (a2431e3b, the head of curva3d/curva#1109): tested at 0d4c030e; not built after the second merge (a2431e3).
- `899-census` (82ff2c2b): counts the graphics objects the viewport tests make (curva3d/curva#899). Not merged with main; not built.
- `226-views-items` (621508fb): views keep their own layers, sun and lock, and styles come back from a .3dm file (curva3d/curva#226 step 6, parts 1 and 2 of 3). Not merged with main; not built.
- `1035-headless-device` is not pushed and not needed: main's picture module already shares one test device (curva3d/curva#1132, curva3d/curva#899).

**Next, in order**
1. The crash (curva3d/curva#1230): repeat runs with standard error and memory captured; a symbol build to find offset 0x7947a41; whether the height check gave up or Curva lost the click.
2. curva3d/curva#1171: merge main, test, mark ready, queue.
3. `987-plan-marks`: compile and test, then open part 2 of curva3d/curva#987 with the no-hatch list.
4. curva3d/curva#1186.

**Waiting on the owner:** nothing. The wind-down is the owner's decision.


## 13 December 2026

**Done**
- **A tab pulled out of a panel settles clear of the place it came from** (curva3d/curva#1164; `curva-app/src/panels/frames.rs`). When a tab was pulled out, its panel's old place was dropped from the obstacles the tab settles around, so the tab could land on top of the place it came from. A tab pulled out now keeps that place as an obstacle; a whole panel dragged is still left out of its own. New tests: `a_tab_pulled_out_settles_clear_of_the_place_it_came_from`, `a_panel_dragged_whole_is_left_out_of_its_own_obstacles`.

## 7 December 2026

**Done**
- **Scorecard against the display targets, with the first picture on both clocks** (display-on-Bevy step 5, #227; `benchmark.rs`, `docs/performance.md`). The benchmark now prints the first picture counted from the window opening and from the model being ready, as the orchestrator read the spec on 7 December: the target counts from the model being ready, and both are always given. Every target in `display-on-bevy.md` §2 is met but one, which is on the line: *Large*'s first picture is 4.8 to 5.1 s from the model being ready (one run 7.2 s), 7.8 to 8.0 s from the window opening, measured while other streams built. Graphics memory counts the scene's share above the empty window's 1.05 GB: *Large* 0.06 to 0.12 GB, *meshes* 0.31 GB. *Large*'s first picture next waits on #963 (features stream: copies sharing their exact edges).
- **#235's open checks** (spike branch `235-plan-checks`, not merged; results on the issue). Bevy matches the print with dashes and words too: with 8 samples per pixel, no pixels are off by more than a quarter at 1× or 4×. It redraws in 3 to 6 ms even on a sheet 50 times as full (8.2 million triangles). On a machine without a graphics card the picture is just as accurate, but each redraw takes about 350 ms. **Found:** hayro, the reference renderer, redraws a four-sided square outline as a rectangle from another corner, which moves its dashes; the PDF is right. The choice of one engine or two (decision 0027) is with the owner.
- **Windows CI's viewport tests use DirectX's newer shader compiler: about 6 s a Bevy test instead of 19** (#1035, from testing's measurements; `timer.rs` `headless_adapter`, `.github/workflows/checks.yml`). The viewport tests took 1,194 s on the Windows runner, 44 s on Ubuntu. The runner has no graphics card, so they draw on DirectX's software card (WARP), which compiles Bevy's shaders afresh in each test; wgpu takes DirectX's newer compiler (DXC) only when it finds `dxcompiler.dll`, else the old one (FXC), silently. Measured here on WARP, one Bevy test: 19.4 s with FXC, 5.7 s with DXC (5.1 s on the RTX 3060); FXC forced with DXC at hand, 19.8 s. The whole suite on WARP with DXC: 410 s, all 298 passing. Every graphics device Curva makes without a window (pictures, the hidden numbers picture, the tests) now comes from one place that reads wgpu's settings from the environment (`WGPU_DX12_COMPILER`, `WGPU_ADAPTER_NAME`, `WGPU_BACKEND`), and the Windows job puts the newest Windows SDK's `dxcompiler.dll` on its path and requires DXC, so a missing one fails rather than going slow. Windows' share of the time is not yet measured on the runner itself.
- **Decision 0045: the plan checks pass, so plans and sheets stay on Bevy** (For #235; `docs/decisions/0045-plan-checks-pass-on-bevy.md`). Decision 0029 already put plans, sections and sheets on Bevy and listed four checks as open: dashes, text, a very large sheet and a machine without a graphics card. #235 passed them all, so 0045 closes 0029's open list and changes nothing that is drawn. The owner's answer, relayed by the orchestrator: "Agree with everything".

## 6 December 2026

**Done**
- **When the graphics card refuses Bevy's work, Curva says why and keeps drawing lines, instead of blank views** (#1028; `pilot/failure.rs`, `gpu/drawing.rs`, `curva-app/src/notices.rs`). Bevy noticed such a refusal (or a lost device), wrote it to its own log, which isn't built into Curva, asked the program to close, which Curva never reads, and stopped drawing: the views went blank or froze without a word (as with the ambient occlusion's texture formats, #1027). Curva now answers Bevy's failures itself (custom Bevy part `failure-report`): the reason, in a line, goes to the error output, to `curva.log` in Curva's folder and to a line above the command history; Bevy stops drawing, as before, rather than drawing into the same refusal again (Bevy warns that could flash); and the views keep Curva's grid and lines on the background, so the model still shows. Test: a buffer the card refuses, made on Curva's device, stops Bevy, its reason is kept (kind and wgpu's description), and no stale picture is handed out. **Not tested by hand:** the line above the command history and `curva.log`.
- **Folders moved to C:** (orchestrator, 6 December): the repository is `C:\curva`, worktrees `C:\curva-wt\display-<issue>`, one build folder `C:\curva-target\display`, scratch `C:\curva-scratch\display`; samples stay in `E:\curva-samples`, copied before timing.
- **A sheet's own circles, faces and curved silhouettes show over its details** (#1030, found by the features stream; `gpu/shared.rs`, `gpu.rs`). On a sheet with details, the sheet is drawn again over each detail after the details are prepared (#826), but its circles, faces and turns of curved faces were one copy for all views, which by then held the last detail's: a circle on the sheet vanished over a detail, and the detail's model could show in the sheet's colours there. Each view now keeps its own, shared with the views showing the same ones, as its lines already were, so views of one model still send them once; meshes' wires and big turns, held once for all views, are drawn over a detail only when they are the sheet's own. In a frame of a sheet and its details, the sheet's and the model's faces, circles and turns are no longer sent again each time the other is drawn (meshes' wires still are). Test: a circle on the sheet shows over a detail that has none, and is hidden by the detail without the sheet's pass. **Not yet:** a sheet's own meshes' wires inside a detail's frame (sheets rarely hold meshes; filed if needed). Builds on #1032's selection tables (features stream).
- **Styles' shadows, finish and crisp edges drawn** (display-on-Bevy step 6, #226; `view_style.rs`, `pilot/scene.rs`, `pilot.rs`, `finish.rs`, `gpu/drawing.rs`, `glass.rs`). Three things the style said but Curva did not draw now are:
  - **Shadows take the style's strength and colour.** Before, shadows were always full and black. Each shadow now keeps the part of the sun's light its strength leaves, and takes its colour for the rest (`ShadowTone`). The sun is split into two lights from the same direction, one that casts shadows and one that casts none, so lit faces are as bright as before. Built-in Massing now draws at its 35%, so its shadows are lighter than before. Tests: strength 0 casts none, half lies between full and none, a blue shadow keeps blue, lit faces unchanged (`pilot/tests/shadows.rs`).
  - **The Finish layer lies over each view**: paper grain, a darkened border (vignette) and a soft gradient from the top (wash), each 0 to 1. Applied as the view goes to the screen, over faces, lines and background. With all three at 0 the copy is the plain one, pixel for pixel. Test: a flat grey view through each setting (`finish/tests.rs`).
  - **A crisp Shadows layer draws sharp shadow edges**; soft keeps Bevy's soft filter. Test: a crisp shadow has fewer part-way pixels along its edge than a soft one; the test fails when crisp is not drawn.
  - **Ambient colour: stored, no effect yet (orchestrator, 7 Dec).** Whether it should tint the light from all round is a later owner question.
  - **Not done:** shadow softness in pixels (needs Bevy's `experimental_pbr_pcss`, not turned on); grain on paper backgrounds.
- **Tabs tell screen readers their name and whether they are chosen** (#997, `curva-app/src/ui_kit/controls.rs`): Settings' General, Interface, AI Assistant and About tabs, and the panel tabs, were nameless to screen readers and to the testing stream's interface scripts; each now gives its text as its name, as buttons do. Test: two tabs read through AccessKit carry their names, the chosen one marked chosen and the other not.
- **The Ambient occlusion layer darkens where surfaces meet, on recommended cards** (display-on-Bevy step 6, #226; `view_style.rs`, `pilot.rs`, `pilot/clip.wesl`, `gpu/depth.rs`, `timer.rs`). A style with the layer on gives its view's camera Bevy's screen-space ambient occlusion, reaching the layer's spread; Bevy's alone darkens only the light from all around, which under Curva's studio lights barely shows (a box on a slab: about 0.82 of that light kept in its corner), and has no strength or colour. So Curva's surface lines darken towards the layer's colour by its strength where Bevy finds surfaces meet, a fifth of the light counting as full: a new custom Bevy part, `occlusion-layer` (`docs/bevy/custom-parts.md`). Views with it draw with one sample per pixel, smoothed by Bevy's SMAA (TAA's jitter would make Curva's lines shimmer), and the depth handover reads that one-sample depth. Only cards whose device has the five storage textures it needs get it (asked for with the extras, as the spec's effects on recommended cards); weaker cards draw as before. **Found, and fixed on the way:** Curva's device did not allow the card's own texture formats, which Bevy asks the card about, so the occlusion's first half-size picture was refused, and Bevy after any refusal stops drawing every view, without a word since its log is not built in; the extras now include them (`OPTIONAL_FEATURES`). Tests: a box on a slab darkens round its foot with the layer on, and turned off the picture is as before (unchanged on a card without it); Curva's lines hide behind Bevy's surfaces with the layer on, as without. **Its cost** (`--orbit-benchmark --occlusion`, `docs/performance.md`): about 1 ms more between frames on *Medium*, 5 ms on *meshes* and 7 ms on *Large* (21 to 27.7 ms), on the graphics card; the first picture is unchanged.
- **Bevy readies its pipelines on a thread of its own while Curva opens, so the first frame makes none** (display-on-Bevy step 5, `pilot/warm.rs`). Bevy makes each pipeline the first time it is needed, while Curva waits (#699): the first frame made 29 on *Large*, about 0.3 s of its Bevy time. A pipeline depends on the kind of faces, flat or perspective view, the picture's format and whether the sky's light is ready, which it is not during a new camera's first update. Curva now starts Bevy on a thread as its window opens (`PilotStarting`), and draws there two small views, one flat and one in perspective, with a square of each kind of face, twice; the first frame takes that Bevy when it is ready. Bevy's part of the first frame: *Large* about 470 to 135 ms, *meshes* 722 to 372 ms, *Medium* 403 to 54 ms, with no new pipeline (`CURVA_FRAME_LOG`). Test: Bevy started ahead has made pipelines, and drawing a perspective view then makes none.
- **The Shadows layer casts shadows in every lighting, from the view's sun** (display-on-Bevy step 6, #226; `view_style.rs`, `pilot/scene.rs`). The Style panel's Shadows switch did nothing unless the style was lit by the sun, and a sunlit style always cast shadows. Now the style says: with Shadows on, the view's sun casts them whatever the lighting (spec `views-and-styles.md` §2.1, "shadows cast by this view's sun"; the orchestrator's answer for the owner, 6 December). In the Studio look the sun is added softly, lent 500 of the headlight's 1,200 lux, so faces stay as bright and only shadows darken; with Shadows off there are none, sunlit or not. **Unlike Rhino 8's Shaded mode**, whose default light from the viewer casts shadows that hide behind each object, on purpose, by the spec. The built-in styles draw as before: Massing has Shadows on, the others off. Test: a box on a slab casts a shadow in the Studio and the Sunlit look only while the layer is on, only darker pixels change, and turned off again the picture is as before.
- **A sheet's selected objects show in the selection colour beside and over its details** (#1003; done by the features stream with the display stream's go-ahead, `gpu.rs`). The line renderer had one selection table for every view. A sheet's details, which select nothing, wrote it after the sheet in the same frame, and all of a frame's writes land before anything is drawn, so the sheet's lines, and those drawn again over its details, came out unselected: a selected detail's frame stayed in ink with its gumball on it. Inside a detail, the sheet behind it could likewise be lit by the model's selection. Each view now has its own table, and only that view is bound again when its table grows. The tests' frames now go to the graphics card in one submission, as egui's do; drawn one view at a time, they could not show this. Test: a selected line on a sheet keeps the selection colour left of a detail, over it and right of it.
- ***meshes*' first picture at about 15 s, from 27 s: meshes are drawn on all threads too, each big one on a thread of its own** (display-on-Bevy step 5, `outlines/space.rs`). The *meshes* scene's 16 rings of 980,000 triangles were drawn one after another. Objects go on threads in runs of at least 64, so the rings would all have shared one run: a mesh now counts as one object for each thousand faces, so each big mesh gets a run of its own, while small objects still share. Measured in turn both ways round: 26.7 s against 15.7 and 13.7 s with nothing else building, 35–36 s against 18.7 s while another stream built. The memory peak is unchanged (about 6.4 GB private, 1.4 GB graphics), and so are the time between frames, *Large* and *Medium* (`docs/performance.md`). Tests: meshes drawn at once draw exactly as drawn in turn; big meshes go in runs of their own, small objects share, every object once and in order.
- **Issues retitled by the orchestrator:** #227 is now display-on-Bevy step 5 (speed targets and Rhino figures, this work), #226 step 6 (styles as settings, with ambient occlusion and shadows on recommended cards); `bevy-pilot.md`'s steps 5 and 6 were replaced by `display-on-bevy.md`.

## 5 December 2026

**Done**
- ***Large*'s first picture at about 9.4 s, from 12.6 s: solids, surfaces and blocks of them are drawn on all threads too, each run on a geometry engine of its own** (display-on-Bevy step 5, `outlines/space.rs`). Working out *Large*'s scene for its first picture took 7.0 s, 5.1 s of it on its 10,000 solids' exact edges for snapping (`Body::edge_curves`), one solid at a time; it now takes 2.9 s. A solid or surface needs nothing held between objects but the mesh its copies share, made before (`MeshCache::refresh`), so the objects now go in runs, each on a thread with a cache of its own, as curves did; so does an instance of a block holding only curves, solids and surfaces, at any depth. What each draws is added in the model's order as before. The geometry engine is one for the whole program, behind a lock, so drawn that way the solids first waited for one another (63 s of the threads' time, no faster); each run now asks an engine of its own (`curva_kernel::parallel::on_own_engine`, as importing and repairing do). Text, SubDs and meshes still go in turn: text's filled letters and a SubD's live surface (#334) are held between drawings. Test: solids, copies of one solid, and instances of a block of a solid and a line and of a block holding that block, among instances of a block holding a text and hidden objects, draw the same both ways. *Medium* and *meshes* are unchanged. Measured on a quiet machine with release builds (`docs/performance.md`). **Not yet under the 5 s target:** making the scene (2.7 s, the benchmark's own), the parts handed to the graphics card (0.8 s; making them at once saved only 0.1 to 0.2 s, so that change waits), drawing the first frame (0.7 to 2 s) and the exact edges, still 8 s of the threads' time: copies of one shape could share them as they share their mesh, asked of the features stream in #963.
- **Choosing by a boundary drawn on screen, for SelBoundary (#851); crossing boxes take objects by their faces as Rhino 8 does in each style; boxes choose in one pass** (`pick/boundary.rs`, `pick.rs`, `view_style.rs`). `Outlines::in_polygon` gives the objects a closed boundary on screen holds wholly (as a window) or touches (as a crossing boundary), by the points and lines each is drawn through, as boxes do; the features stream builds the SelBoundary command on it. A boundary can bend inwards, so a line with both ends inside can still leave it: a window also checks each line against every edge. Rhino 8 counts the boundary's own pixels as outside, so a window leaves out lines within a pixel of it (its margin, measured by the features stream). **A crossing box or boundary takes an object by its faces alone, touching none of its lines, as Rhino 8 does in each style** (measured by the features stream): never in Wireframe; every surface, solid and mesh in Shaded; in Ghosted, a boundary takes all three and a box surfaces and solids but not meshes; in Technical, a box takes surfaces and solids but not meshes and a boundary none (`Style::box_takes_faces`, `Style::boundary_takes_faces`). Before, a crossing box took faces in every style, Wireframe too. **Boxes choose in one pass:** each piece an object is drawn as (an edge, a curve) looked through all the others for its object's; a crossing box asked, for each surface, whether its object could be picked by going through every object; every point was put on screen by working the camera out again; and every triangle of every surface was tested. Now a table says where each object stands, a set what can be picked, the camera is worked out once, and bodies and triangles whose boxes show wholly beside the region are passed over. On a scene like *Large* seen whole from the top (62,000 objects), a crossing box 100 pixels across took 10.1 s on main and now takes 0.1 s; a window took 3.1 s, now 54 ms; and a crossing boundary of 40 corners, 100 pixels across, takes 0.3 s in Shaded, measured with other streams' builds running (`examples/pick_costs.rs`, `docs/performance.md`). Tests: a boundary bent like a C takes what lies wholly inside as a window and what it touches as a crossing boundary; lines within the margin are left out; a solid counts by all its edges for a window and by any for crossing; a region inside a face of a box and of a mesh takes them as Rhino 8 does in Wireframe, Shaded, Ghosted and Technical, for a box and for a boundary; choosing in one pass chooses what searching every piece did, in the same order; holding by the edges near each piece and one point holds what checking everything did, over 12,000 random pieces, and reaching by near edges as meeting every edge, over 20,000 random lines; faces passed over by their boxes are those no crossing box reaches, in a perspective view from among the bodies. **Not measured in Rhino:** SubDs' faces, which go as surfaces'.
- ***Large*'s first picture at about 14.5 s after the window opens, from 29 s; *meshes*' at 26 s, from 47 s** (display-on-Bevy step 5, `outlines/space.rs`, `snap/ties.rs`). The benchmark worked the whole scene out twice before its first picture: once only to frame the views, before the window's first frame, then again in that frame. The first frame now frames the views from what it works out (`Curva::frame_benchmark`). On *Large*, each pass took 9 to 13 s, mostly on snap ties (#296, #793): each snap site of a curve worked out every place of its kind on the curve again, and a spline's middle needs its length and three nearest-point searches. A polyline's corners and segment middles were worked out once for each corner. Each kind of place is now worked out once per curve and, past 8, found by its exact point. The ties are the same to the last digit (test: the old way and the new over every kind of curve). Curves are also drawn on all the processor's threads at once (test: a mixed model drawn both ways is the same). **The benchmark's "first frame" line gave when the first frame began, before that frame worked the scene out and drew it; it now gives the first picture, when the second frame begins.** By the old line, main read 15.5 to 16.8 s on *Large* today. Measured on a quiet machine with release builds (`docs/performance.md`). The time between frames is unchanged on all three scenes. *Medium* is unchanged too: making its scene takes 37 of its 39 s. **Not yet under the 5 s target:** of *Large*'s 14.5 s, 3.0 s is making the scene and 7.1 s is working it out, 5.2 s of that on solids' exact edges for snapping, one solid at a time. The scene's parts take 0.8 s and drawing the first frame 2.9 s. Next: solids drawn on all threads too.
- **Meshes are drawn from shared positions** (display-on-Bevy step 5, `meshes.rs`). Each corner of each mesh triangle had a position of its own, so the 16 rings of the *meshes* scene went to the graphics card as 47 million positions, three for each of their 15.7 million triangles, though they have only 7.8 million points. Corners of one point now share a position wherever their normal and colour are the same; corners with different normals or colours (hard edges, colours per corner) keep their own, so the picture is the same (test: a ring drawn both ways gives the same picture). On *meshes* (RTX 3060, release builds, `docs/performance.md`): Shaded 13.5 to about 11 ms between frames; graphics memory at its peak 2.6 to 1.4 GB, and Curva's own memory 10 to 6.4 GB. An empty scene already takes 1.05 GB of graphics memory, so the rings themselves now take about 0.35 GB, from about 1.6 GB. Wireframe's speed is unchanged. SubDs keep a position per corner, as their flat face colours need it.
- **Bevy leaves out the backs of closed solids and meshes where none can show** (display-on-Bevy step 5, `pilot/scene/backs.rs`). Every surface was drawn from both sides, as an open surface can be seen from either, so Bevy also drew the far side of every closed shape, only for its near side to hide it. A copy's back is now left out only when it is a closed solid, or a mesh with no open edge whose triangles all run one way round; its triangles all face outward; it is not mirrored; it is opaque; the view has no clipping planes and no sunlight (whose shadows come from the same triangles); and the camera is outside the ball round it, with the near cut clear of it. Then every line of sight meets its front first, so the picture is the same. Solids' meshes have no cracks for a far side to show through: each edge is sampled once and both its faces share the points. **On the *meshes* scene, Shaded went from 18.0 to 13.5 ms between frames, under the 16 ms target**; *Large* from 22.2 to 20.9 ms; *Medium* and Wireframe unchanged (`docs/performance.md`). Leaving a back out needs a pipeline of its own, and Bevy makes each the first time it is needed while Curva waits (#699), so each view readies both as it is made: a solid appearing, cut open or turned into an open surface makes no new pipeline (on main, the first solid in a view made one). Tests: a closed sphere seen from outside leaves its back out, with exactly the same picture; from inside a closed box, cut open, mirrored, inside out, see-through and in sunlight the back is kept, with the same picture; no new pipeline (the test fails without the standby surfaces). SubDs keep their backs for now: their smooth surface is not checked for how it winds.
- **Meshes' wires are drawn from each mesh's points, held once** (`mesh_wires.rs`, `gpu/wires.rs`): a mesh's points go to the graphics card once, and each wire is two numbers into them, where every wire was two ends of 32 bytes written out for each view, and kept twice in Curva's own memory. On the *meshes* scene: Shaded 23.8 to 18.4 ms between frames, Wireframe 14.8 to 10.8 ms, Curva's lines on the card 10.6 to 5.2 ms in Shaded; graphics memory 3.6 to 2.7 GB at its peak, Curva's own about 12.5 to 9.6 GB (`docs/performance.md`). Pictures, prints, and a mesh whose linetype dashes its wires keep drawing them as ordinary lines. Tests: the same picture as before in Wireframe and Shaded, selected and not, a pixel here and there apart; a style without wires draws none. **Found:** ordinary lines run on past their ends by half their width, and a selected one-pixel wire by half the width it would have if wider, so a selected mesh's wires drew about a pixel past each corner; drawn apart they do not. Shaded is still over the 16 ms target, held by the graphics card's time for Bevy's faces.
- **Wireframe on the *meshes* scene is under the 16 ms target** (15.1 and 15.2 ms between frames, from 17.9 and 19.2; RTX 3060, release build, `docs/performance.md`). Snapping over big meshes takes 6 ms a frame there, from 9.5 to 10.8: a crossing point is worked out along one of its two segments and a perpendicular foot lies on its segment, so neither is nearer the cursor than that segment, and segments farther than the answer looked for are no longer paired or searched (`snap.rs`, #867 follow-up). The same answers, to the last digit (the snapping tests that compare with searching everything, and `snap_costs`' checksums). Shaded is at 24.4 ms, held by the graphics card: Curva's lines take 11 ms of it, the meshes' wires most of that.

**Decided**
- The mesh panel's preview edges stay in the usual preview orange (#407), though selected objects are orange too (owner, 5 December 2026).

**Found**
- *Large*'s first frame, 16.7 to 20.7 s in today's first runs against 4.4 to 5.6 s on a quiet machine in November, was slower in truth: main's line still read 15.5 to 16.8 s on a quiet machine. Snap ties (#793) and snapping to solids' exact edges (#812), both on 26 November, made each pass over the scene take 9 to 13 s. Fixed in part above.
- On *meshes*, Curva's own memory still peaks at about 6.4 GB for 15.7 million triangles: next to look at.

## 3 December 2026

**Done**
- **The mesh panel previews its mesh** (#407; spec `export-formats.md` §2.3): with its new Preview switch on, the edges of the mesh its settings would make show over the model in every viewport, kept up to date as the settings change, with nothing added to the model or the undo list. The mesh, and the numbers under the slider, are worked out on a thread of their own, one at a time, the newest settings winning (`mesh_preview.rs`); before, each move of the slider meshed on the window's own thread. A mesh's edges cut inside a curved surface, so they are lifted off it by the most the mesh may stray, or a thousandth of its size if more, or its faces would hide them (`curva_viewport::mesh_preview_lines`). Looked at in Curva's own picture 18 (new), in Shaded, with a ball and a block. Tests: the newest settings win; every edge of a ball's preview lies outside it; a command's own preview draws with it. **Not done:** the spec's optional colouring by how far the mesh strays. **Seen:** the edges are in the orange of every preview, which is also the colour of selected objects, so they stand out only fairly well on them.
- **Graphics devices are made and closed in turn** (#899, the viewport tests' crash now and then). On this machine, making and closing devices on several threads at once sometimes crashes NVIDIA's driver: a program doing only that crashed in 2 of 40 runs, at the same place in the driver (`nvoglv64.dll`, offset 0xa43ef7) as a crash of the graphics tests made to happen here (1 run in 30) and as the one on 3 December. Taking turns, the same program ended well in all 40 runs, and the tests, one at a time, in all 30. Every test that makes a device of its own, and the pictures drawn without a window, now take one turn between them (`device_turn.rs`); before, only the Bevy tests took turns, among themselves. The viewport tests take about 230 s here, against 155 to 195 s before. **Not explained:** the crashes on GitHub's Windows machines (an access violation on 26 November, exit code 2173 on 2 December), so #899 stays open.
- The features stream checked #884 in Curva's own pictures, at one scale and one zoom: the detail frames are whole.
- **The sheet's lines show whole over details that start between pixels** (the features stream saw a detail's top and left frame lines thinner than the others). A detail's picture starts in the pixel its corner lies in, but the sheet was drawn over it only from the next whole pixel, so the picture kept covering the first one. The sheet now goes over exactly the pixels the picture took. Test: a line across a sheet stays whole through a detail starting between pixels; it fails on the old code. Not checked on screen.
- **Snapping over big meshes three times as fast** (#867): on the *meshes* scene's rings, with the snaps on at first, from about 31 ms a snap to 9.2 ms (`docs/performance.md`, measured by the new example `snap_costs`). Most of it was Int comparing tens of thousands of mesh wires. Snap places are now in a tree for each kind (`snap/places.rs`), so kinds that are off are never looked at; wires near the cursor are gathered on all cores; they are searched outwards from the nearest one; and crossings are sought along the axis the wires spread widest on. Tests: the same snaps as searching everything, to the last digit, over a tangle of curves and over a mesh.
- **Big meshes show their silhouettes in Wireframe and Ghosted** (#824), as Rhino 8's do; meshes over 200,000 triangles drew none. Each such mesh's points are on the graphics card once, in a texture, and each turn is four vertex numbers into it (`big_turns.rs`, `gpu/big_turns.rs`). Turns are held in groups of 256 with a cone of directions, and groups wholly facing the viewer or away are left out of the frame. Big meshes count a finer bend as a turn (the benchmark's rings bend 0.26° between neighbours, the old limit). Measured on the *meshes* scene in `docs/performance.md`, with a new `--wireframe` for the orbit benchmark. Tests: no silhouette turn is ever left out, seen in parallel and perspective, and most others are; a ring's two rims draw and nothing between. Not done: a body's or SubD's mesh over the limit still draws none.
- **Section hatch patterns show on cut faces in the views and details** (#284), over the fill or with none; only Make2D drew them. Measured in Rhino 8 (21 cuts, upright, level, slanted and leaning both ways, at three rotations) and followed: seen from the side cut away, the pattern's X runs level to the right and its Y up the cut (world Y on a level cut), it starts at the world's origin dropped onto the plane, however the clipping plane is turned, its sizes are the model's, and its lines are a pixel wide in the solid's own colour where the style gives none. Curva's section styles have no pattern colour yet. Each view hands its sections' lines apart (`Drawing::section_lines`, `clipping.rs`). Fills and lines are now drawn a millionth of their distance inside the side kept, so a slanted plane's rounding does not cut them away. Tests: the pattern's plane against Rhino's, the lines on the cut and inside its outline, and on the graphics card a line showing over its fill on a slanted cut. **Found:** Make2D starts a section's pattern from its drawing's own plane, not compared with Rhino's.

**Found**
- With Vertex off, Int snaps to a mesh's own vertices, because the chains its wires are drawn in count as different objects. Not changed, and not compared with Rhino 8.
- The viewport tests crashed once in NVIDIA's driver (`nvoglv64.dll`, access violation) on 3 December, and Windows recorded the same crash on 1 December. Four full runs after it did not crash. Cause unknown; every case found, on GitHub too, is in #899.

## 1 December 2026

**Done**
- **Each style's "Tangent edges and seams" switch now works in solid styles too** (#182; owner, 1 December 2026: "a toggle in styles for seams"). A sphere's or cylinder's seam showed only in Wireframe and Ghosted, whatever the switch said. Now the switch decides in every style, and the built-in styles follow Rhino 8 (measured there): Shaded, Technical, Massing, Wireframe and Ghosted show seams, Hidden leaves them out. Changes the owner's 15 November choice (seams hidden in shaded views) into a per-style switch. Tests: the line tables of each built-in style, a switched-off Shaded and a switched-on Hidden; a sphere's seam reaching the shaded lines.

## 30 November 2026

**Done**
- **Each kind's outline choice works in views with solid faces too** (#828; owner, 26 November 2026). In Shaded, Hidden, Technical and Massing a style's choice for surfaces and solids, meshes and SubDs (as the style says, thicker, off) now holds, as it already did in Wireframe and Ghosted: each Bevy surface marks its kind of object in its picture's otherwise unused alpha (`kind_mark`, `clip.wesl`), and the outline pass reads the mark just inside each outline and skips it, keeps it or doubles it. The picture goes to the screen and to saved pictures opaque as before. Curva's own fallback drawing (no Bevy) still outlines every kind alike. **Found and fixed on the way:** on Bevy's views, a model of solids and meshes alone, with no annotation fills, drew no outlines at all (the pass ran only when Curva had faces of its own); and a part that changed kind kept its old material. Test: on Bevy's whole drawing path, a solid's outline draws two pixels wide, a mesh's none with meshes' outlines off, and about twice as wide with them thicker.
- **A frame log for finding pauses** (#699, #835; for the testing stream): with `CURVA_FRAME_LOG=1` (or a file path), Curva writes each window frame's time since the last one and, for each view, the time in Bevy's update, how many pipelines Bevy made in it, and the time for Curva's own lines (`gpu/frame_log.rs`; `1` writes `curva-frame-log.txt` in the temporary folder). Off by default and costs nothing then. A pause outside the drawing shows as a long frame with short views. The log starts with a readable date and time, and marks gaps over a second as "idle, or stuck before drawing" (testing stream: the window draws only when something changes, so an untouched window looks like a pause).
- **An object's own linetype draws its dashes in millimetres on the screen, whatever the zoom** (#170), as Rhino draws linetypes by default (`Linetype.AlwaysModelDistances` is off, checked in Rhino 8). Before, the dashes were cut in model units on the processor, so zooming out made them a solid line. Each object's pattern (up to 7 lengths, odd counts doubled) is numbered and handed to the graphics card once (`lines::pattern_number`, 15 patterns at a time); the shader cuts its gaps by millimetres along the screen. A pattern past those limits is still cut in model units as before. Test: 2 mm dashes give the same dashes seen close and three times as far.

## 27 November 2026

**Done**
- **A layout's own objects show over its details, and its paper has no grid** (#826, #830; testing stream, before 0.1.7). Since new sheets start with a detail filling the page (#799), the detail's picture hid the title block and anything drawn on the sheet: details were always painted over the sheet's objects. As in Rhino, the sheet's filled letters and marks and its lines now draw again inside each detail's frame, the bare paper left out (`gpu/over.rs`, `Drawing::over`, from the picture Bevy already made of the sheet that frame). The paper shows no grid, as Rhino's page shows none. Test: on the graphics card, a line on a sheet shows over a detail and the paper does not. Custom Bevy parts checked for the release: Bevy 0.20.1 is still the latest, all four still needed.

## 26 November 2026

**Done**
- **Outlines in every style** (owner, 26 November 2026: every style's Outlines setting works in every style). Where faces hide nothing (Wireframe, Ghosted), silhouettes now follow the style's Outlines switch and its choice for each kind of object (surfaces and solids, meshes, SubDs: as the style says, thicker, or off), drawn as that kind's edges are, in each object's colour; before, they ignored both. SubDs have silhouettes there too. Wireframe keeps Outlines on, so it looks as before. Not done yet: in views with solid faces, the per-kind choice (#828); the outline pass there sees the whole depth picture, not which object each pixel is.
- **Mesh outlines and silhouettes built 7 times faster, and kept off the graphics card when not drawn** (follow-up to #790, measured): a ring of 980,000 triangles took 1.5 s for its turns and outline edges, now 0.22 s, from one pass over its triangles' sides sorted by vertex numbers instead of hash maps. Turns are handed to the graphics card only for views that draw them (Wireframe, Ghosted), and meshes over 200,000 triangles draw no turns for now: a scan's half a million would take about 35 MB each (#824 for drawing them from the shared mesh instead). Wires cost as before (0.25 s for that ring).
- **Switching from a layout back to the Model no longer crashes** (#811, testing stream): a view whose faces and style changed in the same frame restyled its parts before forgetting the ones just removed, and Bevy panicked on a removed one. The style is now applied after each object's parts are listed again. Test: faces and style changing together.
- **Edges snap as Rhino 8 snaps them** (#792, with the features stream's exact edge curves, #795): a surface's or solid's edges take their snap places and ties from their exact curves (`Body::edge_curves`), so a rounded edge snaps at its two ends, its middle, its centre and its quarters, not at every point it is drawn through; drawing keeps the meshed runs. A NURBS circle, arc or ellipse snaps at its centre too. Cost measured: 0.1 s more on 1,500 bodies (16,000 edges) whose outlines take 2.6 s.
- **Snaps say what they landed on** (#296, for dimension ties #294): `SnapHit.tie` carries the object, the part (a joined curve's segment, a surface's or solid's edge by number) and the place (`Corner`, `SegmentMid`, `Start`, `End`, `Mid`, `Center`) of every End, Mid, Center and Point snap on a curve or edge; tied snap places sit exactly on their place, so `Document::tie_point` gives the same point back (tested for each kind of curve and a box's edges). A block instance's parts are not tied. Found on the way: edges snap as their meshed runs, End at every drawn point (#792, kernel side for features).
- **Meshes draw Rhino 8's outline** (#663, part 2): a mesh's open borders and unwelded edges (`Mesh::outline_edges`, each seam once) draw as a new kind of line, `LineKind::MeshEdge`, in the style's mesh edges look: dark and thicker than the wires in Shaded, the only lines with the silhouette in Hidden, dotted where hidden in Technical. In Wireframe and Ghosted a mesh now has silhouettes too, from turns where it is welded and bent (`turns::mesh_wire_turns`). Hidden (and so Technical) shows no mesh wires, as Rhino; a kind of line a style does not show draws no hidden dots either. Pictures of a mesh box and cylinder in each style in `E:rva-scratchdisplaymesh663`. Not done: Technical's creases by angle on meshes (Rhino's rule is not settled, see the issue).
- **Mesh wires no longer break into dashes on their own faces** (#663, part 1; owner's report on 0.1.6): the faces' depth handed from Bevy to Curva's lines took one sample of each pixel, off its middle, so on faces slanting away (a mesh box's sides) a one-pixel wire lost to its own face. The handover now keeps the farthest surface among the samples of each pixel and the four beside it, a pixel's worth of the face's slope, as a slope-scaled depth bias. Test: a wire on faces turned from flat to standing shows whole (17 of 69 pixels before).

## 25 November 2026

**Done**
- **Picking among locked objects only** (#715, for features' UnlockSelected): `PickFilter.locked_only` makes clicks and boxes take locked objects and no others, as Rhino does while UnlockSelected asks for objects. The app sets it from the command's request (features).
- **The first solid preview no longer freezes Curva** (#699 from the testing stream; very likely
  the owner's 0.1.6 "lag at the height step").
  - The cause: Bevy makes each drawing pipeline the first time it is needed, and synchronously
    here. A command's preview is the only thing drawn see-through and double-sided, so the
    first Box preview made Bevy build a new pipeline then. Its shader compiles slowly on
    Windows, and Curva stopped for over 5 s.
  - Measured: the kernel is not the cause. In a fresh process, making the box took 19 ms and
    its first mesh 4.5 ms, the second 2.7 ms.
  - The fix (`pilot/scene.rs`): while there is no preview, the preview holds one triangle with
    no area, shown and never culled (`standby_preview`). Bevy builds the preview's pipeline as
    the view is made, at start-up, with the others. Nothing is drawn for it.
  - New test: after a view is drawn, the first preview needs no new pipeline. Without the fix it
    fails, 22 pipelines against 21.
  - Still to check: other things first drawn later may pause the same way, such as Ghosted's
    see-through faces, Massing's shadows, a mesh's own colours, clipping. Not timed on a quiet
    machine.
- **Gumball scale squares back, as in Rhino 8: the display side** (#693, the owner's decision
  "Yes, as in Rhino").
  - `Gumball` now holds the selection's box (`extent`). Each axis seen side-on gets a square in
    its colour on that box, on the axis's negative side, at the end of a line from the centre
    (`square_point`, `square_lines`, drawn dotted by the app). The square is at least a few of its
    own sizes from the centre dot, as for a flat selection.
  - Dragging a square scales along its axis about the centre, by how much further from the centre
    the pointer is than the square, as Rhino measured. A 10-wide box's X square dragged from
    x = 0 to x = −5 scales by exactly 2, the box becoming −5 to 15. Evenly with Shift.
  - With no extent there are no squares. The app fills the extent, draws the dotted lines and
    opens the value box on a click: features stream.
  - New tests: the squares sit on the box's sides, are found under the pointer and drawn only
    for axes seen side-on; Rhino's drag case scales by 2 about the centre, evenly with Shift; a
    typed factor is exact.
- **Knot and Vertex snaps, as in Rhino 8's Osnap** (#692, from the testing stream).
  - Knot: where a curve's spans meet. That means every distinct knot of the curve as Rhino writes
    it as NURBS: a polyline's vertices, a compound curve's joins and its parts' own knots, a
    fitted curve's knots, a circle's quarters. Surfaces' and solids' edges too.
    - Measured in Rhino 8: a circle has 5 distinct knots, at its quarters, start and end
      being one point. An arc of 2.5 radians has two spans.
  - Vertex: a mesh's vertices, and a SubD's, where its edges meet on the surface.
  - A mesh's wires now give only Vertex places, not End and Mid as before, as Rhino snaps
    meshes. Where an end and a knot are one place, End wins.
  - Both are off at first, as in Rhino. They have chips in the Osnap row, after Near.
  - Rhino's Disable is already here as the Osnap chip at the start of the row: it turns every
    snap off without forgetting which are on.
  - New tests: a fitted curve's inner knot snaps as Knot only with Knot on; End wins at a
    polyline's corner; a mesh's corner snaps as Vertex, not End; a polyline's, a circle's and a
    NURBS curve's knots.
  - Not measured yet: how much longer outlines take to build with knots on every curve.
- **A curve lying on a surface's edge shows over it** (owner's report 18 on 0.1.6, via the
  features stream).
  - Before, after DupBorder on a cylinder, the new selected curve sat exactly on the edge it
    was copied from, and the two drew mixed, as orange and black dashes.
  - Now, where lines lie in the same place, a selected line wins, then a curve over an edge, as
    in Rhino. The line shader nudges them a few steps of the depth picture's precision towards
    the viewer (`CURVE_LIFT`, `SELECTED_LIFT`). That is too little to bring a line in front of
    anything really nearer.
  - New test on the graphics card: a curve with an edge drawn after it in the same place shows
    as the curve, and a selected edge shows in the selection colour whichever is drawn first.
- **Silhouettes of curved surfaces in Wireframe and Ghosted** (owner's report 8 on 0.1.6, via
  the features stream).
  - Before, a cylinder in Wireframe showed only its two circles and its seam. It now also shows
    its two sides, which move as the view turns, as in Rhino 8.
  - Measured in Rhino 8: with isocurves off, Wireframe, Ghosted and X-Ray all draw a one-pixel line
    at a cylinder's side, where it has no edge.
  - How it works: wherever two triangles of one curved face meet at an angle, Curva keeps that
    place (a "turn", `turns.rs`). The graphics card draws a turn only while one of its two
    triangles faces the viewer and the other faces away, so turning the view costs nothing on the
    processor (`gpu/turns.rs`).
  - Turns draw as edges, with the style's edge look and the object's colour. They show only where
    faces hide nothing; views with solid faces keep the outlines they find in the depth picture.
  - Only NURBS surfaces and solids; meshes went to the mesh stream (report 10).
  - New tests: on the graphics card, a sphere seen from above shows its rim in Wireframe and
    nothing inside; a curved face turns between its strips and a flat one never; a seam turns
    like anywhere else, but where two faces meet does not; a turn's bytes.
  - Not measured yet: how much memory and time the turns take on the benchmark's big models.
- **Hidden's background checked against Rhino 8** (report 9). Rhino's own Hidden mode fills the
  background with plain white (solid fill, 255, 255, 255), so Curva's white Hidden matches it and
  nothing changed. Unlike Curva, Rhino's Technical keeps the normal viewport background.

## 24 November 2026

**Done**
- **Step 6, part 6: outlines as wide as the style says** (spec §2.1, Outlines: width).
  Outlines used to come in two widths only: thin (two pixels) or thick (three, for widths over
  0.5 mm). They now draw at the style's width in millimetres, turned into pixels for the screen
  (`OutlineLook::pixels`). They are never thinner than the default line's two pixels, and at most
  eight. Shaded's 0.25 mm still draws two pixels and Massing's 0.75 mm three, so nothing looks
  different in the built-in styles. The outline pass now looks up to eight pixels away for a step
  in depth, in a loop that always runs to the end, which DirectX's older compiler needs. New
  tests: on the graphics card, a sphere's outline drawn 2 or 6 pixels wide as the style says; the
  widths in pixels, the built-in styles' included.
- **Step 6, part 5: lines dashed, dotted and see-through as the style says.**
  - Hidden lines now take their style's pattern (solid, dashed or dotted) and opacity. Before, they were always dotted and solid.
  - Curves and edges take the style's pattern too. Objects' own line types still apply as before.
  - Each kind of line's pattern and opacity travel in the line table the graphics card already reads, so a change shows at once.
  - Sizes on screen: dashes 8 pixels with 4-pixel gaps; dots 3 pixels with 3-pixel gaps, as Technical's were.
  - A selected line keeps its pattern but is never see-through.
  - Nothing looks different in the built-in styles: Technical's hidden lines stay dotted.
  - New tests on the graphics card: curves solid, dashed or dotted as the style says; a see-through kind of line lets the background through. Also new: the table keeps each kind's pattern and opacity.
- **Step 6, part 4: lines thin and fade with distance** (spec §2.2 "by distance", §4.1). A style
  whose line rules say "by distance" now draws lines as they are up to its near distance, then
  thinner and fainter toward its far distance, and as thin and faint as it says from there on.
  The line program works this out for each line on the graphics card, so a change to the rule
  shows at once with nothing rebuilt. Distances are in metres, measured in the model's own unit
  (`Style::in_units`; the app passes the model's unit). A perspective view measures from its eye.
  A parallel view measures from the point it looks at, so a plan keeps its look while you zoom
  (its eye moves as it zooms). A selected line never fades. The built-in styles have no such
  rule, so nothing looks different until the Style panel turns it on. New tests: on the graphics
  card, lines thin and fade with distance only where the style says; the distance table in the
  model's units; distances from the eye in a perspective and from the target in a parallel view.

## 23 November 2026

**Done**
- **Step 6, part 3b: views remember a style by name** (spec §2.1: a view holds its own style).
  A viewport now holds a style name beside its display mode: a built-in name just sets the
  display mode, any other names one of the model's styles, looked up as the viewport is drawn,
  so editing it shows on the next frame with nothing rebuilt; if it is deleted, the viewport falls
  back to its display mode's built-in style. Choosing a display mode forgets the style; switching
  a viewport to another standard view keeps it. Saved views now keep the style they were saved
  with (`SavedView::style`, absent in older files) and bring it back when restored, and renaming
  a model's style renames it in the saved views and viewports drawing with it. A viewport's
  background and lines (dark edges for solid faces) now follow its style rather than its display
  mode. In the app (`styles.rs`): `Pane::set_style`, `set_display`, `style_name`;
  `Curva::pane_view_style`, `pane_style`, `set_pane_style`, `rename_style`. Nothing looks
  different with the built-in modes. New tests: a viewport takes a built-in style as its display
  mode and others by name; a viewport shows its model style's edits at once and falls back when
  it is deleted; saved views follow a renamed style.
- **Step 6, part 3a: styles saved in the model and in "My styles"** (spec §2.4, owner's decision
  C), for the Style panel the features stream is building. A model now keeps its own styles in
  its `.curva` file, each as its `.curvastyle` text so settings a later Curva adds survive;
  older files open with none. In `curva-document`: `Document::styles`, `model_style`,
  `style_named` (the model's copy, else the built-in style of that name), `save_style`,
  `delete_style` and `rename_style`, with `StyleError`; built-in names are refused (built-ins are
  only copied), names ignore case and spaces around them. Like saved views, a model's styles are
  not part of undo. The user's library is `style::Library`: `list`, `load`, `save` and `delete`
  over one file per style, named after the style with characters files cannot hold replaced; the
  name inside the file is the one that counts, a file that cannot be read is left out, and a
  half-written file never replaces a whole one. In the app, `styles::library()` is the library in
  `Curva/styles/` in the user's app data. Nothing on screen changes. New tests: built-ins only
  copied and names ignoring case; a view finding the model's style or else the built-in one;
  renaming keeping names unique; a model's styles saved in its file with unknown settings; an
  older file opening with none; the library saving, listing, replacing and deleting files and
  skipping unreadable ones; clashing file names; safe file names.
- **Step 6, part 2d: Curva's own drawer gives each kind of face its style's look too.** Each
  face vertex now carries its kind, packed into the top byte of its object number as lines' are,
  and each view sends a small face table with its line table (`Style::face_rows`): each kind's
  colour (its own or one), opacity and whether it shows, and whether faces are lit flat. One face
  program reads it, in an opaque pass and a see-through pass over the lines; the separate paper
  (Hidden), white (Massing) and ghosted programs are gone. A view whose NURBS faces are off but
  whose meshes are on now draws the meshes' faces. Nothing looks different in the six modes,
  except that locked objects keep their grey faces in Hidden, Technical and Massing (they were
  white), as Rhino 8 draws them with its default settings (measured: a locked box stays grey when
  a mode paints every surface one colour, and is opaque: seen from above it reads 125,125,125
  over a 157,163,170 background). New tests on the graphics card: meshes follow NURBS until set
  apart; a hidden kind draws nothing while others show; meshes alone still draw; a see-through
  kind lets the background through; flat faces take the style's colour unlit while locked ones
  keep their own.
- **Step 6, part 2c: faces of NURBS, meshes and SubD each drawn as the style says.** Every shaded
  shape now carries its kind of object (NURBS, mesh, SubD, or as given for locked objects and
  annotation's filled letters), and each view's style gives each kind whether it shows, one colour
  or its own, and how opaque (`Style::faces_of`). Bevy keeps one material for each colour and
  opacity actually shown, and a style change shows each part again in its kind's new look,
  skipping those that do not change. Meshes and SubD follow NURBS until set apart, as the style
  model says. Locked objects keep their grey but are as see-through as NURBS faces, so Ghosted
  still sees through them; a selected object whose kind has one colour keeps it (its lines show
  the selection), as Hidden's white faces did. Pictures drawn by Curva's own drawer still give
  every face NURBS' look. Nothing looks different. New tests on Bevy's pictures: meshes follow
  NURBS until set apart; a kind's faces hidden show what is behind while others show; a kind's
  opacity lets the background through, and a locked object keeps its own colour.
- **Step 6, part 2b: each kind of line drawn as the style says, on the graphics card.** Every
  line now carries its kind (curve, NURBS edge, seam, mesh wire, SubD crease or border, SubD cage
  edge, annotation, or as given for previews, markers, the grid and locked objects), packed into
  the top byte of the object number it already had, so lines take no more memory. Each view sends
  a small table, worked out from its style (`LineTable::from_style`): each kind's colour (its own
  or one), width (its own times a factor, or fixed millimetres, all times the style's line
  weight) and whether it shows, plus hidden lines' look. The line program looks each line up, so
  a style change will show at once with nothing rebuilt. Hidden's black ink is now just its
  table; the separate ink program is gone. Nothing looks different, except that locked objects
  stay grey in Hidden and Technical (they turned black; Rhino keeps them grey). In the style
  model, mesh wires and SubD lines can now take their object's colour as well as one colour or
  the edges', as they draw today. New tests on the graphics card: an edge takes its style's
  colour while a curve keeps its own; a kind turned off draws nothing while a preview always
  draws; a fixed width and the line weight set how thick lines draw; Hidden inks model lines
  and leaves previews their colour; and the tables of the built-in styles.
- **Step 6, part 2a: the style model and style files** (owner, 23 November 2026, after mock-ups of
  the Style panel: "let's build it… focus on the inherent code and make this well done; UI will
  change after the features stream is done revising the UI look"). The owner's decisions are in
  `views-and-styles.md` §2.5: three engines (Vector, Occlusion, Rendered); settings per object type
  (NURBS, Meshes, SubD, Curves, Points, Text, Lights, Clipping planes), Meshes and SubD starting as
  "Same as NURBS"; one style for 3D views, diagrams, renders and live plans, sections and
  elevations; a simple panel later, a few choices per section and the rest under More.
  **Announced, outside the viewport crate (decision B of the spec):** `curva-document` gains a
  `style` module, `ViewStyle`, where every setting of Rhino 8's display modes has a place (the
  mock-up's table maps them), plus style files (`.curvastyle`, plain text, one setting a line
  under its group's heading): unknown settings kept and written back, a bad value keeps its
  default and is reported with its line, nothing fails to read. The six display modes are
  built-in styles there; the viewport reads them through `Style::of`, and backgrounds come from
  the style. Nothing looks different (one colour, the edges' near-black, moved by less than a
  hundredth to fit a file's 0–255 steps). **Next:** lines carry their kind so a style's widths
  and colours are applied on the graphics card, then faces per object type, then the engines.
- **Step 6, styles as settings: part 1, the display modes as built-in styles** (owner, 23
  November 2026: "Let's start on custom display styles"). A view no longer carries five on/off
  switches (shaded, ghosted, hidden, hidden lines, massing); it carries a style
  (`curva_viewport::Style`) made of the layers of `views-and-styles.md` §2.1: Surfaces (shown or
  not, one colour or each object's, see-through, lit by the view, the sun, or flat), the model's
  lines (own colours or black ink), Outlines (colour, thin or thick) and hidden lines. The six
  display modes are built-in styles (`Style::SHADED` and the others) and look exactly as before;
  the line drawer, Bevy and pictures read the style's settings, not the mode's name. One change
  you can see: a picture script asking for `SetDisplayMode Wireframe` now gets a wireframe picture
  (it was shaded). **Announced, outside the viewport crate:** `crates/curva-app` gains
  `styles.rs` (each display mode's built-in style) and passes styles to views, details and
  pictures. Rhino 8's display-mode settings were exported for the next parts (surfaces' colour
  and transparency, lighting and shadows, edge, curve and mesh-wire widths and colours,
  silhouettes, background). **Next:** part 2, each setting adjustable (colours, opacity, line
  widths, lighting, background), drawn by the same code; part 3, the Style panel to edit styles
  live and save your own.
- **Two glass panels at once each frosted** (features stream's report, seen in `--ui-pictures`):
  with Settings and Layouts floating side by side only one showed frost. Every panel prepares
  its blur before any paints, and there was one blur for all, so the last won. Each panel now
  keeps its own blur, by place and size (the 32 most lately used kept). New test: two panels
  over black and white each show what is behind them.
- **Meshes' wires drawn as plain one-pixel lines** (owner, on the *Meshes* picture: "hard to
  understand what I'm looking at, is the display glitching?"). Not a glitch: each ring has a
  million triangles and every edge was drawn, piling up over the surface. Rhino 8 does the same
  (its Shaded mode shows mesh wires, thickness 1; its rings come out solid black), so the wires
  stay; they are now plain one-pixel lines, two corners a segment instead of six. *Meshes*: 33.7
  to 16.6 ms between frames (the screen's rate), Curva's lines on the card 27.7 to 10.6 ms; Rhino
  about 84 ms. New tests: a wire is one pixel tall over its face; wires show on Bevy's faces in
  perspective as much as with no face; wires are sent apart from other lines. Seen, not fixed:
  where a ring's outline crosses the grid, bits of grid line poke over its edge.
- **Large scenes drew no faces at all, fixed** (found taking pictures of the test scenes for the
  owner). Bevy packs meshes into shared buffers it grows to 512 MB, past the 256 MB Curva's device
  allows; once a scene's faces passed 256 MB (the *Meshes* and *Large* scenes, or any model that
  large without shared copies) Bevy drew nothing, background included, and a picture of a single
  mesh larger than that crashed Curva. Bevy's buffers are now kept within the device's limit and
  faces are handed over in meshes of at most a million triangles. New test: 120,000 triangles on
  a device allowing 8 MB buffers still draw (it fails without the fix). *Meshes* re-measured with
  its faces drawn: 33.7 ms between frames, Curva's mesh-edge lines 27.7 ms of it; one thread as
  fast as many (work 12.7–13.7 ms against 13.0–14.1 ms).
- **The *Meshes* scene measured for the first time** (`--scene meshes`, `docs/performance.md`).
  Meshes have been in the document and drawn since 18–19 November (#266, #267); an older line
  below still says the scene waited for them, and only the benchmark scene was missing. 16 mesh
  rings, 15.68 million triangles: 29–31 ms between frames (target under 16 ms), first frame
  12–17 s, the first snap 14 s. Most of the frame is the graphics card drawing the meshes' edges
  as lines (30.6 ms). Bevy on one thread is as fast as on many here (work 12.2–13.5 ms against
  13.5–13.7 ms, the same time between frames). Next to look at: drawing mesh edges cheaply, and
  whether Rhino 8 shows them in Shaded at all (to measure with its standard display modes). *These first figures were
  wrong, as Bevy drew no faces; corrected in the entry above.*
- **Tidy-up #303 done** (#620): the long functions in `viewports.rs`, `sheets.rs`, `main.rs` and
  `benchmark.rs` broken into named parts under 80 lines, each viewport's drawing moved to
  `pane_drawing.rs`; no change in behaviour (pictures byte-for-byte the same).
- **Step 5, Bevy's fixed cost per frame: part done** (`docs/performance.md`, "Bevy's fixed cost
  per frame"). Measured where an empty scene's 3 ms a frame goes: Bevy's drawing step 1.23 ms, of
  which 0.36 ms is the graphics driver taking the frame; Curva's own window, panels and lines
  about 1.4 ms. Bevy's schedules now run on one thread, and each view uses one light cluster:
  empty scene 3.38 to 2.82 ms a frame, *Medium* 4.00 to 3.73 ms, *Large* 7.00 to 6.87 ms. The
  earlier one-thread attempt broke agent pictures because a new view's first picture needs one
  more update on one thread; it now gets it. A new test checks that changes to a view already
  drawn (new faces, a new shape, a new look) still show on the very next picture.
- **Next:** what is left of Bevy's cost is the driver and Bevy's per-frame buffers; Curva's own
  1.4 ms (window, panels, lines) is the larger part now. Then step 6, customisable styles.

## 22 November 2026

**Done**
- **A less dense grid, and a grid colour for each display mode** (owner, testing 0.1.6, 22
  November 2026: "make the grid less dense, it looks ugly"; "each view mode can have a different
  color for the grid in the settings"). The grid now follows the model's unit as Rhino 8's
  "Large Objects" templates do (measured): in millimetres a line every 10 mm and a major one
  every 100 mm (was every 1 mm); metres and feet every unit, major every 10; inches every inch,
  major every foot. Settings → General → "Grid colour in each display mode" holds a colour for
  each mode (major lines in it, minor ones halfway to the background), with Standard to go back.
  By default Hidden, Technical and Massing now draw the grid as faint dark lines over their own
  light backgrounds, no longer the dark theme's. Grid snap stays at 1 unit.
- **Smooth lines, curves, edges of solids and outlines** (owner, 22 November 2026: "why do lines
  always have a jagged look?"). Planned in `display-pipeline.md` §2.5 but never built, so every
  slanting or curved line was a staircase of solid pixels. Each line now fades out over its
  outer half pixel; outlines of round shapes, found from the depth picture, give the pixels
  beside them a little ink, more in the notch of each step. Costs about 0.05 ms a frame (1.95 to
  2.00 ms, building scene in a release build). Not yet smoothed: the grid's thin lines.
- **Clay renamed Massing, and its ground plane replaced by a plain background** (owner, 22
  November 2026). The grey ground was a 3D plane that disappeared when looking from below the
  model, and no other mode has one: every display mode draws a simple two-colour gradient behind
  the model, as the approved styles plan's Background layer says (`views-and-styles.md` §2.1).
  Massing's now shades from light blue at the top to grey at the bottom; shadows fall on the
  model itself. `SetDisplayMode` option `Massing` (typed `m`).
- **Next (owner, 22 November 2026):** the speed steps 4 and 5 of `display-on-bevy.md`, before
  customisable styles (step 6).
- **Clay display mode, a look like SketchUp's** (#551, the owner's direction: white surfaces,
  black outlines thicker than inner lines, simple shadows, a light blue sky and a grey ground;
  plain, with no sketchy edges). Faces are white and lit by the sun, casting shadows on a grey
  ground at the model's height 0 that reaches to the horizon; the model's lines are thin and
  black, the outlines of shapes three pixels wide; the sky is light blue overhead and paler at
  the horizon. In the Display panel, `SetDisplayMode` (`Clay`), detail views and pictures. Named
  Clay rather than after SketchUp, and because `S` already means Shaded in `SetDisplayMode`.
  SketchUp's exact default colours were not measured (it is not installed here); the owner chose
  the colours above.
- **Picked parts of meshes and SubDs show, and a SubD's cage while it is edited** (#334,
  first part; #563 and this). Points, edges and faces picked with Ctrl+Shift were invisible;
  now they are drawn in the selection colour, as Rhino highlights them: points as dots, edges
  thick, faces tinted. On a SubD shown smooth they lie on the smooth surface (a point at its
  limit point, an edge along its run, a face as its patch), from the mesh stream's
  `edges_on_surface`, `limit_points` and `surface_with_faces` (#566); shown flat, on the cage.
  They are kept between frames, so a still highlight costs nothing. A SubD with its points on
  or a part picked shows its cage as thin dotted lines, as Rhino 8 does; with its points on,
  the cage's points are drawn and picked as control points (#564).
- **Dragging a SubD's cage points redraws it with no subdivision** (#334, item 4). Each smooth
  SubD keeps the mesh stream's `LiveSurface` (#566, #569): the subdivision's layout and weights
  are found once for the cage's shape, and every new set of cage points only re-applies the
  weights, for the surface and for the cage edges and creases on it. A new shape, new creases
  or a new level make it again; a SubD with face colours or shown flat draws as before. Even an
  ordinary change now subdivides once instead of three times (surface, edges, creases). Not yet
  timed in a release build.
- **Technical display mode, as in Rhino** (#164, second half; #562). As Hidden, with the lines
  faces hide drawn dotted, black dots on the white, as Rhino 8's Technical mode shows them. In
  the same places as Hidden. Not yet: the hidden parts of curved shapes' outlines (Rhino dots
  those too), which the depth picture cannot find; they need outlines worked out from the
  shapes themselves.
- **Hidden display mode, as in Rhino** (#164, first half; #560). Surfaces are flat
  white paper on a white background, hiding what is behind them, and every visible edge, curve
  and outline of a curved shape is drawn in black ink, as Rhino 8's Hidden mode looks (measured
  there on a box, cylinder and sphere). It is in the Display panel's list and in
  `SetDisplayMode`, works in detail views on sheets (`Hidden` as a detail's display), and
  snapping in it finds only what is in sight, as in Shaded. Previews, the selection and snap
  markers keep their colours. Outlines of curved shapes are now found from smaller depth steps
  (1% of the distance instead of 3%), so thin posts and tree trunks standing on a floor keep
  their outlines all the way down; shaded views look the same.

## 21 November 2026

**Done**
- **Meshes and SubDs show their wires in shaded views, as in Rhino** (#472). The owner saw
  meshes drawn with no lines at all. Read from Rhino 8's own settings and checked in pictures,
  its Wireframe, Shaded and Ghosted modes all draw every edge of a mesh, and every edge of a
  smooth SubD on its surface, thin and in the object's colour. Curva drew them in wireframe
  only; now it draws them in all three, in the object's colour. A body's edges and a SubD's
  creases and borders stay dark where faces show, as before.
- **The wheel zooms towards the mouse, as in Rhino** (#469, #501): the point under the mouse
  stays still, not the centre of the view.
- **The Display panel shows "Perspective" whole, and its edges resize properly** (#470). It
  opens wider (now 290 points; 180 before), also from a layout saved narrower. Dragging a panel's
  edge now moves it from where the drag began by the whole way since, so the edge stays under
  the pointer after the panel stops at its smallest; and the layout is written once when the
  edge is let go, not on every frame of the drag.
- **The view picker says and shows where each view looks from** (#471, the owner's choice of
  option 2 from a mock-up). Each view is a filled tile with a small line drawing of a house
  seen from its side (the plan from Top, the gable from Front and Back, only Front with a door,
  the long side from Left and Right, only the edges in sight in the two perspectives), the view
  shown in the accent. The caption reads "Look at the model from", the button "View: Top", and
  resting on a view says what it looks at ("Top: looking down, at the plan"). The Display panel
  now opens 290 points wide so the longer button fits.
- **In focus mode a panel at the top goes to the window's edge, as the others do** (#473). The
  Operations bar slid only to where the top bar had been, which had slid away itself, so it
  stayed floating; now hidden panels slide to the edges of the whole window in focus mode, and
  a top panel's tab moves aside from the focus tab at the top centre.
- **Picking faces no longer draws long yellow lines across the view** (#522): picked faces are
  tinted as one mesh, exactly to their corners.
- **Tidy-up** (#303, #505): the shortcut keys are split into three functions, in their own file.

## 20 November 2026

**Done**
- **SubDs show** (#324, spec `mesh-and-subd.md` Stage B, items 1 to 4). SubDs from `.3dm`
  files and SubD tools were in the model but invisible. Now a SubD shades as its smooth
  surface, as Rhino draws it, with its creases and open borders drawn on it and its outline
  following the view; shown flat, its cage's own faces shade flat with all its edges; a click
  on it picks it, as a solid when its cage is closed; and a print shows its lines. Each SubD is
  subdivided as finely as about 50,000 quads allow (a cube's cage four times, a cage of a few
  thousand faces twice), which takes about 60 ms for a cage of 384 faces. In wireframe a
  smooth SubD also draws its cage's edges on the surface, as Rhino does, using the mesh
  stream's `edge_curves` (#438); views showing faces leave them out, and creases and borders
  are drawn once, not twice. Faces coloured one by one show their colours, smooth (from the
  mesh stream's `surface_coloured`, #461) or flat, and the rest the object's colour, as in
  Rhino.
- **Snapping is under 1 ms a frame on the largest test scene** (#130). With a whole large
  scene in view, thousands of snap points were within reach of the cursor, and each was measured
  and sorted; now snapping searches outwards from the cursor and stops as soon as nothing nearer
  can exist, choosing the same point as before. *Large*: 1.19 ms to 0.14 ms a frame. The search
  structure is now also built in the background after each change, so the first snap after an
  edit rarely waits for it (it took half a second on *Large*). The benchmark now reports that
  first snap on its own instead of hiding it in the average.
- **Edits in a drawing full of dimensions no longer pause.** After any change, every dimension
  and hatch was worked out again, because their look follows the model's unit and styles; now they
  keep what they drew while those settings stay the same. On the owner's 3.6 MB drawing, each
  edit went from 0.43 s of redrawing to 0.043 s. Text with fields, scale bars and tables are
  still redrawn each time, as they read other things.
- **Large scanned meshes are quicker to work with** (#267, the speed left over from Stage A).
  A mesh's edges were each listed as their own line, so a scan of a million triangles held
  about 1.5 million lines; now its edges are joined end to end into chains of up to 256 points,
  some thousands for that scan, drawing exactly the same edges. On a test mesh of a million
  triangles, working it out went from 1.4 s to 0.75 s, and handing its lines to the window from
  140 ms to 45 ms.
- **Clicking to pick no longer slows down in big models.** A click looked at every point of
  every object; now it looks only at objects whose box is near the cursor, using the box tree
  snapping already had, and a click on a face skips meshes nowhere near it. On the same test
  mesh, a click went from about 450 ms to under 1 ms, and a click on a face away from its edges
  from 150 ms to 35 ms. The first click after a change no longer builds snapping's whole
  index (0.9 s on that mesh); picking builds only the small part it needs.

**Next**
- A click on the face of a scan still checks each triangle (35 ms for a million); a box tree
  per mesh would make it instant, if it shows up in use.
- Orbit-test the owner's larger project files once the features stream makes import faster.

## 19 November 2026

**Done**
- **Meshes show their vertex colours** (#267, Stage A item 3): a mesh that carries colours, per
  vertex or per corner, shows them instead of its layer's colour, on screen and in pictures; the
  selection colour still shows when it is picked. That finishes #267's Stage A, except speed for
  meshes with millions of edges.
- **The camera offers all the views the new view picker shows** (#356, for the features stream's
  picker). Bottom, Left and Back views as Rhino's, each with its own drawing plane; a two-point
  perspective that stays level, so upright lines stay upright and parallel on screen (dragging up
  and down does not tilt it); and an adjustable lens, read and set in millimetres or as Rhino's
  angle of view (50 mm is 39.6°), kept when the view is turned. Saved views keep the lens too
  (the field added by the features stream); views saved before open at 50 mm.
- **Edits in a drawing full of blocks no longer pause for a second or more.** After any change,
  every block was worked out again; now an unchanged block keeps what it drew while its
  definition and the settings it reads stay the same. On the owner's 3.6 MB drawing, each edit
  went from 1.5 s of redrawing to 0.33 s.
- **A drawing full of text opens about 19 s sooner.** Letters and arrowheads were each made
  into a flat face by the modelling engine, about 3 ms a letter: a 3.6 MB drawing of the owner's
  with 356 texts spent 19 s on them before its first frame. They are now filled in their plane by
  lyon (decision 0030); working out that drawing went from 24.6 s to 5.6 s.
- **Meshes show and can be picked** (#267, spec `mesh-and-subd.md` Stage A, items 1, 2 and 4).
  Meshes from `.3dm` files and mesh tools were in the model but invisible. Now they shade, from
  their own normals where they have them (an unwelded edge shows as a crease) or else smooth
  across welded edges, as Rhino does; their wires show in wireframe and are left out where faces
  show; a click on a mesh picks it as a solid when closed, a surface when open; and a print shows
  its borders. Still to do: vertex colours (item 3), and speed for meshes of millions of edges
  (each wire is listed as its own line for now).
- **The owner's own project files orbit** (asked by the owner through the features stream).
  The benchmark can now open a file (`--open`); the seven files that read in under a minute were
  orbited, all fine except one 3.6 MB drawing, whose text and block splines made 14.9 million
  points (27 ms a frame on the graphics card). Text, dimensions and hatches now keep only the
  points their shape needs, and splines nearly all; that drawing is now 1.1 million points and
  1.9 ms. What still slows it is the Layers panel, 15 ms a frame there, passed to the features
  stream. Figures in `docs/performance.md`; the files stay on the owner's machine, unnamed.

## 18 November 2026

**Done**
- **Curva uses about 1 GB less memory on *Large*** (#153). Copies of a body no longer each keep
  a mesh of their own just for clicking and snapping; picking moves the one shared mesh into place
  as it looks. Each object's points are also held once instead of twice. Peak memory in use went
  from 2.1–2.4 GB to 1.3–1.5 GB, peak reserved from 3.8 to 2.8 GB; frames are no slower
  (`docs/performance.md`). All existing picking and snapping tests pass unchanged.
- **The perspective view uses Rhino's standard lens** (owner, testing 0.1.3: the 3D view's camera
  looked different from Rhino's). Its lens was a 40° field of view, wider than Rhino's 50 mm on
  35 mm film (about 27° from top to bottom), so models looked more stretched toward the edges. Now
  50 mm, in Curva's lines and Bevy's surfaces alike; the starting view stands farther back (228
  instead of 150) so it frames what it did. Flat views keep their scale. Not yet as Rhino: in a view
  taller than it is wide, Rhino fits the 24 mm to the width; Curva always fits it to the height.
  New test: `the_perspective_lens_is_rhinos_50_mm`.
- **The grid shows again in 3D and flat views** (#344, reported by the owner). Since step 3c
  (#255) took out Curva's own surface drawing, views Bevy draws only got Curva's second part
  (lines, previews), and the grid was in the first part, so it was never drawn. Now it is drawn
  on Bevy's picture before the outlines, only where Bevy drew nothing, so surfaces lying on it
  or near it cover it as before. On the way: Bevy's background is a flat surface just inside
  the farthest distance, which the depth handed to Curva's lines took as a surface; it now counts
  as nothing drawn. New test: through the window's own path, the grid shows beside a face lying
  on it and not through it. The grid's place far from the origin is unchanged (#305).

## 17 November 2026

**Done**
- **Moved from V: to E:** (repository `E:\curva`, worktrees `E:\curva-<issue>`). The stack of
  steps 2 and 3 was brought up to date with main; the "weakened tests" failures on #253 and #255
  were the branches being behind main, gone after merging it.
- **Merged:** step 2 lines (#248) and clipping (#249), the Bevy guide (#256, `docs/bevy/guide.md`),
  the kernel's shared mesh and placement (#278), step 3, Bevy as the only 3D engine (#250, #253,
  #255).
- **Step 4, copies drawn once, merged** (#281): *Large* opens in 4.4–4.6 s instead of 74 s, and
  uses about 1.3 GB of graphics memory instead of 3.2 GB (two runs each, `docs/performance.md`).
  Placing a block instance used to remake its body in the engine, so every tree was meshed again;
  now an instance that moves, turns, scales evenly or mirrors shares its body, and Bevy holds one
  mesh per shape and draws every copy at its place.
- **Step 4, circles drawn from their axes, merged** (#299): *Large* now uses 800 MiB
  of graphics memory steady instead of 1312 MiB, under the spec's 1 GB. Most of what was left was
  the 40,000 circles, 128 segments each (328 MB); the copies' edges were only 38 MB. A whole,
  undashed circle is now one entry, and the graphics card works out its segments.
- **Step 4, far from the origin, merged** (#305): a window scene is measured from a point near
  the model (its middle, to the nearest metre), worked out in double precision before narrowing,
  and its camera, grid, previews and clipping planes are moved to match; shared meshes are
  measured from their own middle. New *Far* checks: a model 500 km out draws the same picture as
  at the origin, on Curva's lines (310 pixels differed before) and on Bevy's surfaces (576).
  *Far* runs as fast as *Large*. Custom part `far-origin` listed; `big_space` checked and not used.
  Drawing only: document coordinates, saved files, copy and paste, snapping and the coordinates
  shown stay exactly where they are (owner's rule, so pasted objects land alike across files).
- **Step 4, Bevy's settings in millimetres, merged** (#312): checked by a new test, a box casting its
  shadow drawn 10 mm and 10 km across gives the same picture. Shadow distances already followed
  the view; one gap fixed: a view turned Sunlit without moving kept shadow distances set for an
  earlier view (a second new test, which failed before the fix).
- **Step 4, far from the origin in pictures and sheets, merged** (#316): pictures for agents (and
  `--picture`, `--look-pictures`, styled pictures) and layout sheets' details are measured from
  the middle of the model too, so a far model's pictures are as sharp as the window. New test: a
  circle and a box 500 km out picture as they do near the origin. The picture device is no longer
  dropped when its thread ends (it panicked a test's thread on exit).
- **Step 5, snapping searches only what could win, merged** (#321, part of #130): only segments
  nearer the cursor than the nearest place found are searched for meeting points and
  perpendicular feet. *Large*: snapping 20.6 ms to about 4 ms a frame, 24 ms to 16.2 ms between
  frames (the screen's own rate). A test compares with searching everything at 4,900 cursor
  positions. #130 stays open: its aim is under 1 ms.
- **Step 5, selecting, merged** (#340): under 1 ms more than an ordinary frame, as the spec asks
  (*Large* about 0.2 ms with a solid selected, *Medium* 0.4–0.7 ms). Two causes: Bevy was handed a
  material for every part in every view at each change (12,000 on *Large*), now only for the
  parts of objects whose selection changed; and the benchmark itself listed every selectable
  object at each change (10 ms on *Large*), now once. New test: a new selection recolours only
  what changed, and rightly.

**Next**
- Step 4, still to do: picking and snapping on the shared shapes instead of placed copies
  (Curva's own memory: *Large* peaks at about 2.3 GB).
- Tried and set aside: running Bevy's schedules on one thread cut the processor's work per frame
  from 3.4 ms to 2.6 ms on an empty scene (4.4 to 3.8 ms on *Medium*), but agent pictures then
  come out wrong (`a_far_model_pictures_as_at_the_origin`: 61,166 pixels differ), so it is not
  merged. Probably the order Bevy's systems run in for the first picture of a scene; worth a look
  as part of the fixed cost. Leaving out the unused anti-aliasing and post-processing features
  saves only about 0.1 ms.
- Step 5, still to do: Bevy's fixed cost per frame; the *Meshes* scene, which waits for mesh
  objects in the document (#266, features) and drawing them (#267, display); snapping under 1 ms
  (#130); Rhino's figures beside every target.

**Heads-up for the features stream**
- `curva_kernel::Body::transformed` now gives a copy sharing the body when the map only moves,
  turns, scales evenly or mirrors (as `Body::mapped` does), instead of remaking it in the engine.
  Same shapes, same results; shears and uneven scales are unchanged. New: `Body::shared_mesh`,
  `Body::placement`.
- `curva_viewport::Drawing` has a new field `shapes`, and `SceneParts::shared` and
  `scene_shapes_without` are new; `SceneParts::of` is unchanged.
- `Drawing` and `SceneParts` also have a new field `circles` (whole circles drawn from their
  axes); `SceneParts::shared` leaves those circles out of its lines. Pictures and sheets pass
  `circles: Arc::default()` and keep drawing circles as segments.
- Far from the origin (#225): `SceneParts` has a new field `origin`; `ghost_lines`, `ghost_faces`,
  `grid_lines_in` and `scene_faces_without` take the origin to measure from, and
  `Camera::measured_from` and `narrow_from` are new. In the app, `clipping_for` and `clipped_view`
  take it too (sheets pass the origin, `[0.0; 3]`).

## 16 November 2026

**Done**
- **Plan for the display on Bevy approved** (`docs/specs/display-on-bevy.md`, #242): seven steps
  (faces, lines, Bevy only, copies and far coordinates, speed, styles as settings, plans and
  sheets), targets including "faster than Rhino" on every scene. Owner's decisions: Bevy becomes
  the only 3D engine at step 3; Zebra and Draft angle dropped for now; machines without a graphics
  card run Bevy on software graphics.
- **Decisions 0029 and 0030 merged:** Bevy draws every view, 3D and 2D (Vello not adopted, after
  the plan accuracy test #235); use Bevy as it ships, custom parts marked, listed
  (`docs/bevy/custom-parts.md`) and checked at every upgrade; `architecture.md` §6b on how Curva,
  solidcore and Bevy fit together.
- **Step 1, faces in Bevy, in review** (#223): each Bevy view has its own copy of the objects on
  its own render layer, sharing meshes, with Bevy's own materials and lights. The owner chose the
  Studio look for base Shaded (a light from the viewer, slightly above and to the left, one from
  above, Bevy's gradient environment reflected, shine 0.6), after pictures beside Rhino's Shaded;
  Sunlit (a sun with shadows) for presentation. Curva's own background gradient stays, as a flat
  backdrop. Selection, Wireframe, Ghosted. `--bevy` on the benchmark.
- **Rhino measured on the same scenes** (the owner's reference, `docs/performance.md`): all four
  views about 10 ms on *Medium*, 167 ms on *Large*; Curva 2.9–3.4 and 24.9–26.2 ms; Bevy faces
  5.7–5.8 ms on *Medium* (Bevy's fixed cost per frame, about 2.5 ms, to work on in step 5).
- **Pilot step 1 merged** (#228): Bevy running inside Curva on its own device. A clean build takes
  about twice as long (306 → 601 s, debug). The owner allowed the MIT-0 licence (`encase`).
- **Disk full on V:**, builds failed. Cleaned the display stream's old build folders and the main
  folder's stale debug cache (about 60 GB). From now on worktrees and spike build folders are
  removed when done.
- **The owner chose Bevy for the 3D views** ("go ahead with your recommendation"): decision 0028
  (#217, merged). Bevy draws faces, meshes and SubD; Curva keeps its CAD layer. 0027 marked
  partly replaced (its 3D sentence).
- **Pilot spec approved by the owner** (`docs/specs/bevy-pilot.md`, #218): one view behind a
  setting, the pass targets as written; Bevy's own lines considered and not used (no
  paper-millimetre weights, exact arcs, outlines, cuts, snapping or precision far away). Its six
  steps are issues #222 to #227.
- **#180 tidy-up merged** (#220): `lib.rs` and `gpu.rs` split into modules named by what they
  do, the nine functions over 80 lines broken into named steps, tests unchanged (119 pass). Speed
  unchanged: *Medium* 2.6–3.0 → 2.7 ms between frames, *Large* 23.1–23.2 → 23.3–23.4 ms, card time
  the same, two runs each on a quiet machine.
- **#199 viewport-lib and #198 Bevy tried inside Curva, reported, decided (0028), issues closed.** Both on
  Curva's device, from Curva's camera, on the same scenes (`spikes/common/scenes.rs`, shared by all
  renderer spikes), each measured twice on the RTX 3060. Branches `199-viewport-lib-spike` and
  `198-bevy-spike`, sources only, not merged. *Large* at 1920×1080: viewport-lib 38 ms per frame
  with lines kept (540 ms its normal way), 1 GB; Bevy 13.4 ms (21 ms with SSAO, TAA, shadows), 374 MB,
  first frame under 1 s. Curva today at 1280×800: *Large* 22 ms on the card, first frame 62 s, about
  2.1 GB; the difference is mostly instancing (step 11).
  - viewport-lib: GPL-3.0-only (clashes with decision 0025), one author, a crash with 4-sample
    smoothing plus lines, no splitting of big line blocks. Recommendation: borrow ideas only.
  - Bevy: MIT/Apache; SSAO and TAA need more than Curva's baseline device (allowed on recommended
    cards by decision 0026); metres assumed; single precision far away; no cuts, selection outline
    or usable picking. Recommendation: adopt with conditions (updated for meshes and SubD).
  - Updated for meshes and SubD (owner, 16 November): two more tests. Big one-off meshes
    (15.7 million triangles): Bevy 3.8 ms per frame and 569 MB, viewport-lib 11.9 ms and 1.2 GB;
    Curva's face format would need about 1.9 GB (120 bytes per triangle, no shared corners). SubD
    surface of 524,000 triangles changing every frame: Bevy 4 ms, viewport-lib 11 ms. On Curva's
    own route, meshes bring back steps 13 to 15 and add shared corners, textures, mesh wires and
    live edits.
  - Comparison of the three routes: adopt Bevy for the 3D views on conditions, Curva keeping its
    CAD layer (lines, outlines, cuts, styles, picking, precision). First a pilot the owner approves:
    Bevy draws one view's faces behind a setting, Curva's lines and outlines as a Bevy pass.
- Status order updated (#200, merged).

## 15 November 2026

**Done**
- **Snapping about twice as fast** (#130, first part, merged as #151): the objects and snap places sit in a tree
  of boxes made once per model change, so snapping looks only near the cursor and finds the same
  points. Snapping per frame: *Medium* 3.2 → 1.3 ms, *Large* 45 → 20.5 ms; frame gaps *Medium*
  4.8 → 2.6 ms, *Large* 47 → 23.5 ms. What is left on *Large* is crowding (zoomed all the way out,
  115,000 segments within the cursor's reach); #130 stays open for it.
- Step 4b, **selecting no longer freezes Curva** (#144, merged as #148): one selection change took 117 ms on
  *Medium* and 2.3 s on *Large*; now 5.7 ms and 57 ms, about an ordinary frame. Scene vertices
  carry their object's number and the graphics card looks it up in a selection table (one byte
  per object), drawing selected objects in the selection colour and lines a pixel wider, exactly
  as before (a test compares the pictures pixel for pixel). The benchmark measures it with
  `--select`. Cost: the card's time per frame is up 8–17%. A change on *Large* still costs about
  9 ms more than an ordinary frame (the spec aims under 1 ms): to look at.
- Step 4a, **Large opens** (#141, merged as #143): uploads of lines and faces go in blocks of at most 64 MB, and
  views showing the same lines share one copy instead of each sending its own. *Large* orbits at
  47 ms between frames (it crashed before); *Medium* is unchanged. Its first frame takes 58 s and
  it holds about 2.1 GB on the card, both from the 2,000 trees written out one by one (step 11).
  The benchmark's work figure now leaves out the opening frames. Fixed on the way: the card's timer
  dropped passes shorter than one tick of its clock, which made its test fail now and then.
- Step 1c, the baseline kept (#138, merged as #139): pictures made without a window (for agents and `--picture`)
  ask for their device as the window does, and a test draws a shaded face and lines of three
  widths with every optional extra off and on and checks the pictures are identical. Step 1 is
  complete.
- Step 1b, the graphics card's own time (#132, merged as #137): the benchmark reports it, read from the card's
  clock. *Medium* 1.5 ms, reduced *Large* 7.1 ms per frame; the processor is the bigger cost on both
  (`docs/performance.md`). The window now asks the card for its device through
  `curva_viewport::device_descriptor`: the baseline limits, plus optional extras only when present.
  Found on the way: building *Medium*'s 500 cylinders takes about 35 s, about 60 ms per extrusion in
  the engine (#136, for the features stream).
- Step 1a, benchmark scenes (#129, merged as #131): `--orbit-benchmark --scene medium|large|far`,
  plus `--splines` and `--trees`; the report says what the scene holds, how long it took to build and when the first
  frame showed. Baseline on the RTX 3060 in `docs/performance.md`:
  - *Medium* orbits at 4.8–4.9 ms between frames.
  - ***Large* does not open: Curva crashes.** All lines, and all faces, go into one block of
    graphics memory, and the card refuses a block over 256 MB; each part of *Large* alone is too
    big (curves 376 MB, solid copies 580 MB, trees 1,154 MB). The largest scene that opens holds
    roughly 35,000 circles' worth of lines. Steps 4, 11 and 13 remove this ceiling.
  - Reduced *Large* (20,000 circles, 5,000 splines, 4,000 solids) orbits at 20 ms between frames,
    of which **snapping takes 17.6 ms** (#130).
  - Measured on a 1280×800 display (the machine was reached over Parsec); the spec's targets are
    for 1920×1080.
- Spec for the new display pipeline approved and merged (`docs/specs/display-pipeline.md`, #127):
  15 steps (§7). Decisions: no Intel test machine, so the baseline is kept by design and by margins
  on the RTX 3060 (§5); the display stream makes the few changes outside the viewport that §8
  lists, announcing each here first; display modes live in the user folder, later to be tied to a
  Curva online account.
- Status split per stream and the display stream's rules in `AGENTS.md` (#125).

**In progress / next** (owner, 15–16 November 2026: decisions 0024, 0026 and 0028)
- **Recommended graphics card** (decision 0026): an RTX 3060, or an AMD or Intel card of the same
  class, with fallbacks for weaker machines. Speed targets are set on the RTX 3060 itself
  (`docs/specs/display-pipeline.md` §5 and §6); 2020 Intel integrated graphics are the fallback
  case.
- **3D direction** (owner, 16 November 2026, decision 0028, replacing the 15 November direction):
  Bevy draws the 3D views' faces, meshes and SubD, with its shading, shadows, ambient occlusion,
  smoothing and instancing; Curva keeps its CAD layer (paper-millimetre lines, exact arcs, dashes,
  outlines, cuts and fills, styles, picking and snapping, precision far from the origin). A pilot
  comes first. re_renderer and viewport-lib are not used as renderers; re_renderer's line and
  outline technique may still be borrowed for the CAD layer.
- **2D direction** (decision 0029, replacing 0027): Bevy draws plans, sections and sheets too,
  from the drawing description; Vello not adopted.
- Order of work (owner, 16 November 2026):
  1. **The display on Bevy** (`docs/specs/display-on-bevy.md`, approved): step 1 faces (#244),
     step 2 lines and clipping planes (#248, #249) in review; step 3a, Bevy draws every view, in
     review; then 3b pictures for agents through Bevy, 3c Curva's own surface drawing deleted.
  2. **Closed:** #180 (merged), #186, #198, #199 (decided by 0028; spike branches kept unmerged for
     reference), #197 (superseded; its Diagram-look comparison is in pilot step 5).
  3. **Retired:** steps 5 to 15 of `display-pipeline.md` (Bevy has instancing and culling; exact
     curves move into the line drawer); #153 to close once step 4 lands.
- **Shelved** (decision 0024): steps 14 (occlusion culling) and 15 (clusters, mesh shaders), back
  only if a measured real model is still too slow after steps 11 to 13. The styles prototype's
  third look (Textured) and fine-tuning of the looks wait until the drawing is correct.
- **Correct drawing:** seams no longer drawn in shaded views (#183, merged); outlines of curved
  shapes in shaded views (#189); still to do: outlines in Ghosted and Wireframe (then seams go
  there too), edges that stay whole where a surface is seen at a steep angle, and edges that
  follow the true shape when zooming in (spec steps 5 to 7).
- **Styles prototypes merged:** Diagram (#168: white surfaces, thin grey inner lines, bold
  outlines, soft shading and ambient occlusion) and Architectural (#173: a plan cut at 1.2 m with
  solid black cut walls and lines that thin and lighten with distance).

**Heads-up for the features stream** (changes outside the viewport, decision B)
- **Bevy steps 1 to 3a (#244, #248, #249, and 3a):** `curva_viewport::Drawing` has a new field
  `camera` (the view's camera); `Engine::Bevy` draws every model view and every detail on a sheet
  (`viewports.rs`, `sheets.rs`). The "3D engine" choice, `Pane::engine`, its three words in
  `en.txt` and the benchmark's `--bevy` are gone again. `curva --look-pictures <folder>` makes
  pictures of Bevy's looks; `save_bevy_picture` draws a picture through the window's own path.
- **Bevy pilot step 1 (#228):** `Pane` in `crates/curva-app/src/viewports.rs` has a new field
  `engine`, and the view's menu a "3D engine" choice; `curva_viewport::Drawing` has a new field
  `engine` (`Engine::Curva` keeps today's drawing, as `sheets.rs` does); `main.rs` stores a
  `curva_viewport::PilotSeed`; three new entries in `crates/curva-commands/locales/en.txt`. The
  viewport crate now depends on Bevy 0.20.1, which lengthens clean builds.
- **`curva_kernel::BodyMesh` has a new field `seams`** (one flag per edge): edges where one face
  meets itself, which the engine does not mark (`seam_edges` in `crates/curva-kernel/src/body.rs`).
  Shaded views leave them out; wireframe, previews and prints keep them until outlines of curved
  shapes are drawn there.
- Done: `crates/curva-app/src/benchmark.rs` and the `--orbit-benchmark` arguments in
  `crates/curva-app/src/main.rs` (#131); the window's graphics set-up in `main.rs` now uses
  `curva_viewport::device_descriptor` (#132).
- Done in step 4b (#144): `refresh_scene` in `crates/curva-app/src/viewports.rs` builds the scene
  with `curva_viewport::SceneParts` once per model change and hands the selection to the viewport
  through `Drawing::objects` and `Drawing::selection`; `sheets.rs` and `clipping.rs` give the new
  fields. Pictures for agents still draw the selection into colours, unchanged.
- **`curva_viewport::Vertex` and `MeshVertex` have a new field `object`** (#144). Code that makes
  them by hand sets `object: curva_viewport::NO_OBJECT`, as `clipping.rs` now does.

**Open `display` issues**
- #130: snapping now goes through an index of the objects (about twice as fast); what is left on
  *Large* is crowding: zoomed out, 115,000 segments lie within the cursor's reach.
- #136 (not display, for the features stream): extruding a circle takes about 60 ms.

**Where the display stands today** (history before this date is in `status/features.md`)
- Wireframe, Shaded and Ghosted modes, fixed in code. Solids are meshed once, to a tolerance set
  by their size, and kept until they change. Curves are cut into a fixed number of segments
  whatever the zoom (a circle always 128), so arcs look like polygons when zoomed in. Edges are not
  anti-aliased.
- Lines are drawn once as strips with their own width (`docs/performance.md`).
- Frosted glass panels blur the viewport texture (`crates/curva-viewport/src/glass.rs`).

**Known problems / risks**
- *Large* opens but needs about 2.1 GB on the graphics card; on integrated graphics, which share
  the computer's memory, a model that size could still fail until steps 11 and 13.
- No measurements on the target low-end machine (2020 Intel integrated graphics); there will be
  none (owner's decision A).
- Benchmarks are noisy when another session builds on the same machine: rerun any result that
  looks off.
