# Status: testing stream

*Written only by the testing stream, which tests Curva's commands and features against real Rhino 8
and turns every difference into a GitHub issue (label `rhino-parity` plus the owning stream's label:
`features`, `display` or `mesh`). It fixes nothing in code another stream owns; it may add tests that
pin Rhino-measured results. Newest first.*

## How the testing is done

- **Rhino 8** through the `rhino` MCP tools: each case is run with Rhino's own command (`_-Sweep1`,
  `_Box` and so on, with typed points) and the result measured with RhinoCommon (lengths, areas,
  volumes, face counts, extents). A watchdog in the helper cancels any scripted command still waiting
  after a few seconds, so a wrong macro no longer hangs Rhino.
- **Curva** through its command processor (the same code the command line drives), with a probe that
  types the same answers, clicks the same points, picks edges and faces, measures what was made and
  times each step and preview; and in the app itself with computer use (clicks, Ctrl+Shift, the
  gumball, snaps, layouts), side by side with Rhino 8 doing the same by hand.
- Scenario files, results and the probe live in `C:\curva-scratch\testing\` (on E: until 6 December 2026).
- **Same\*** means Curva's result equals the exact geometric answer for that case (which Rhino gives
  too), but the case has not been run in Rhino itself yet.

## Testing stream — 31 December 2026

**#1821 fixed: the three timing-brittle window checks** (from the nightly of #1812). Pull request **#1826** (branch `1821-timing-checks`, commit `ed79c1182`) on main `769946918`. Only `crates/curva-app/src/ui_checks/` changed; no app code, no shared list.

- **layout-names N6:** the check wheels the General page down first (pointer on the "Appearance" row, which is always in view) and then clicks Project. The field had sat at y 683 in a 680-high window, just below the Settings dialog.
- **object-menu:** a new step, `Step::WaitUntil(name, act, frames)` (`ui_checks/waiting.rs`), asks each frame until the menu is open instead of waiting 45 frames — the menu opens after `MENU_AFTER` 0.35 s of wall time, which was 89–100 frames here, so 45 was about 0.15 s. A right drag now moves on the frame after the press, so a slow Linux frame cannot outlast the 0.35 s and open the menu before the drag starts (M5).
- **plan-edit:** the harness notes the most previews held over the plans at any frame (`UiChecks::held_most`), reset just before the wall is made; the check reads that instead of one frame two frames after the commit, when the one-wall page has already caught up.
- **Checked on Windows (release build, `C:\curva-scratch\testing\checks-1821c`):** layout-names 7/7, object-menu 8/8, plan-edit 3/3. Regressions on the same build: previews 3/3, settings 7/7, panels 6/6, top-row 9/9, corner 4/4; `plan` 6/9 with the three known display failures (#1818–#1820). `cargo fmt`, `clippy -p curva-app --all-targets -- -D warnings` and `cargo test -p curva-size-check` pass (`ui_checks.rs` 792 lines).
- **#1826 checks:** plan, weakened tests, macOS, Ubuntu and Windows all green at 03:25; the CLA run from the `recheck` comment succeeded at 03:30. Marked ready (state CLEAN) for the queue — cron cannot enqueue.
- **New issue #1827 (features):** the `held_for_menu` hint in #1821 is a real app bug. After the object menu closes (an item clicked, slid onto, or Escape), the viewport ignores the mouse — left clicks select nothing, picks and drags do nothing — until the next right-button press, because `Mouse::held_for_menu` is cleared only on the next secondary press. Three temporary probe steps in `object-menu` (not committed): a click after M4 and after M6 selected 0 objects; after a quick right press, 1 (`C:\curva-scratch\testing\probe-1821c\object-menu\report.txt`). Cause and suggested fix are in the issue; a check step belongs in `object-menu` once features fixes it.

**#1581 brought up to date (ready; needs queueing).** Merged main `81a49ca9e` into `testing-1186-planview` (one conflict in `plan_hatch.rs`: both sides read hatch marks with `with_strokes`; kept ours with the import) and added commit `357854a16`: Ph10 on the merged main saw 54 live 45° lines against the printed 53 — the extra segment is a 0.0002 mm hatch sliver at the wall's end corner (the live page's coordinates are 32-bit), so `screen_segments` now ignores segments shorter than a micrometre (`SHORTEST = 1e-3`). No assertion changed. Windows, release build, `C:\curva-scratch\testing\checks-1581-31dec2`: **plan-hatch 10 passed, 0 failed** (Ph10 135° printed 26 / live 26, 45° printed 53 / live 53, spacing match); plan-print 5/5, paper-plan-print 5/5, plan-view 2/2, print 4/4, print-steps 9/9, joint-l/t/butt 1/1 each. Pushed and a standalone `recheck` commented at 03:35 (the first one was inside a longer comment, which the CLA job skips); plan, weakened tests and macOS green, Ubuntu and Windows running at 03:30.

**Waiting on a Rhino 8 session (no Rhino tools in the cron profile):** #1297, #733 and the sphere's bounding box (#1046). Nothing new queued for Rhino.

**Next here, in order:** self-checks on each new main → Rhino re-measurements when a session has Rhino → a check step for #1827 once features fixes it.

**For the orchestrator:** #1826 and #1581 are ready and green (see above) and want the queue — cron cannot enqueue. #1827 is new and needs `agent-ready` and a milestone (Backlog) if it should be worked. Disk: `C:` had 100 GB free at 03:30; builds were release in `C:\curva-target\testing` for both branches.
## Testing stream — 30 December 2026

**Nightly failures on main `769946918` triaged (#1812, run 52491237492).** Artifact in `C:\curva-scratch\testing\nightly-1812`; rebuilt `curva-app` release from `origin/main` in `C:\curva-wt\testing-nightly` (9 min 33 s, `C:\curva-target\testing`) and reran the five failing checks on Windows, idle 1280×680 window: `C:\curva-scratch\testing\nightly-1812-win`. **All fail on Windows too** (none is Linux-only):

| Check | Linux nightly | Windows rerun |
|---|---|---|
| layout-names | 6 passed, 1 failed (N6) | 6 passed, 1 failed (N6) |
| object-menu | 7 passed, 1 failed (M5) | 4 passed, 6 failed idle; **8 passed with CPU load** |
| plan-edit | 2 passed, 1 failed | 2 passed, 1 failed |
| plan | 6 passed, 3 failed | 5 passed, 4 failed |
| plan-far | 2 passed, 1 failed (Pf2) | 2 passed, 1 failed (Pf2) |

- **Real faults on main, filed for display:** **#1818** the screen plan page skips every object without OPO plan data (`plan_page` takes only `placed_plans_kept` results; `parts_of` needs a block plan) — the `plan` check's arc and locked line are drawn nowhere on the page, so both boxes select nothing; **#1819** `PlanIndex::build` indexes `Mark::Line`/`Mark::Fill` but walls draw as `Mark::Hatch`, so a click inside a 230 mm wall only picks when zoomed far enough out that 115 mm fits in `PICK_REACH` (6 px) — plan-far Pf2 at 7.5 mm/px misses, `plan`'s wall click passed on Linux (~22 mm/px) and missed on Windows; **#1820** a wall's end cap is a 230 mm line whose middle is the wall's end, so the page snap offers Mid at distance 0 and beats End — "wall 2 end: snapped as Mid, not End" on both.
- **Brittle checks, filed for testing (#1821):** layout-names N6 clicks the Project row at y 711 (Linux) / 683 (Windows), below the dialog since #1752 made the General page taller and the dialog does not grow with the window (typed name lands in the layout rename field, see `project.png`) — needs scrolling; object-menu holds 45 *frames* against the app's `MENU_AFTER = 0.35 s`, so on a fast machine the menu never opens (6 of 8 fail; 8/8 under load; Linux slow frames passed all but M5, a right-drag orbit not reproduced on Windows at either speed); plan-edit's hold lasts one frame and the one-wall page rebuilds in a millisecond, so `Wait(1)` then Check sees it released.
- **#1812** has the full triage as a comment. **#1571** (this page) was green and clean; queueing is blocked in cron (`approvals.cron_mode`), so the orchestrator queues it. **#1581** (ready, `testing-1186-planview`) is still `DIRTY` against main (conflicts) and still to bring up to date in a session with a build.

**Next here:** fix the three brittle checks in #1821 → bring #1581 up to date and rerun plan-hatch → self-checks on the next new `main` → Rhino items #1297, #733, #1046 when a session has Rhino.

## Testing stream — 28 December 2026

**Self-checks on main `1033701e1` (28 December, release build).** Main moved 104 commits since 24 December (`2de01bc6`). All 53 checks the nightly runs: **172 passed, 8 failed; 4 checks fail**: `options` (5 passed, 1 failed), `plan-hatch` (3 passed, 5 failed), `plan-print` (4 passed, 1 failed), `paper-plan-print` (4 passed, 1 failed). Reports: `C:\curva-scratch\testing\checks-1033701e1\`.

- **New issue #1748 (features):** clicking an option chip in the scrolling option bar above the command line does nothing. Circle's `2Point` does not react to a click (prompt stays "Center of circle"); typing `2Point` works, and Rectangle's `Center` chip in the row beside the field works. Since #1622 (Interface step 5) chips that do not fit sit in an `egui::ScrollArea` above the row. The `options` check 2b; reproduced twice.
- **plan-hatch / plan-print / paper-plan-print failed because the checks were stale, not the app:** since #1657/#1660 a hatched region is one `Mark::Hatch`; the check helpers read `page.marks` and knew only `Mark::Line`/`Mark::Fill`. The printed plan still draws its hatches (`plan-1-50.png`). Fixed in **#1581** (below).
- **Now passing on main:** `slabs` 2/2, `levels` 4/4, `windows` 2/2 (main's #1631 brought them up to date; **#1570 closed as superseded**), `dimensions` 3/3 from a fresh start too, and the checks new since 24 December: `layers` 5/5, `properties` 10/10, `open-views` 13/13, `side-by-side` 5/5, `command-line` 10/10, `corner` 4/4, `memory` 2/2, `print-steps` 9/9, `lengths` 1/1.
- **Build:** release build of `curva-app` from `1033701e1` in `C:\curva-wt\testing-main-28dec`, 21 min 31 s, `C:\curva-target\testing` (the solidcore and OPO revisions had moved, so dependencies recompiled); main moved twice while this ran (`5252a7833`, `eea396f0a`).

**#1581 ready (was draft): plan-hatch 10 passed, 0 failed.** #1580's fix is on main as **#1636** (a straight cherry-pick of #1583's `2faa06ad`), so #1583 is superseded (commented there). Merged `main` (`eea396f0a`) into `testing-1186-planview` and added a second commit: the mark readers in `plan_hatch.rs` and `printing.rs` now walk `with_strokes(&page.marks)` — the same lines the writers draw; no assertion changed. Ph1, Ph2, Ph4, Ph5, Ph7, Ph10, Pl1 and Pl4 are checks already on main: direction 29, so the owner's yes through the orchestrator if the weakened-tests check flags it. Release build of the merged branch, 7 min 42 s: `plan-hatch` 10/10 (Ph9 block 26 lines 140 mm apart, insulation 50 + 49; Ph10 printed 26 / live 26 and printed 53 / live 53), `plan-print` 5/5, `paper-plan-print` 5/5, `plan-view` 2/2, `print` 4/4, `print-steps` 9/9, `joint-l`/`joint-t`/`joint-butt` 1/1 each; fmt and clippy clean. Reports: `C:\curva-scratch\testing\checks-1186-planview-28dec-merged\`. Marked ready; on `0da8f072d` the plan check, the weakened-tests check and the CLA `recheck` run are green, and the three-system Checks run was still in progress at the end of the session. **Cron cannot queue it** (direction 35) — the orchestrator can queue it once green.

**Waiting on a Rhino 8 session (no Rhino tools in the cron profile):** #1297, #733 and the sphere's bounding box (#1046). Nothing new queued for Rhino.

**For the orchestrator:** #1583 (display) should be closed as superseded by #1636; #1570 was closed by testing as superseded by #1631; #1581 is ready and changes existing checks (same assertions, reading `Mark::Hatch`); #1748 filed for features. `C:` had 75 GB free at 02:45.

## Testing stream — 27 December 2026

**#1580's fix verified on its branch (open pull request #1583, `1580-live-plan-hatch-scale`, commit `2faa06ad`): plan-hatch Ph9 and Ph10 now pass.** No code changed here; #1581 stays draft until #1583 is merged into `main` (direction 48).

- Built `curva-app` in release from `2de01bc6` + #1583 (`2faa06ad`) + #1581 (`07bd61ac`) in a temporary worktree `C:\curva-wt\testing-1186-verify` (removed afterwards), `C:\curva-target\testing`, 8 min 26 s.
- **`--check plan-hatch`** (`C:\curva-scratch\testing\plan-hatch-1580verify\report.txt`): **10 passed, 0 failed**.
  - **Ph9:** block hatch 135° **26 lines 140 mm apart in the model**, 45° 25 lines 140 mm apart; insulation 50 lines at +51.34° and 49 at −51.34° (the second family is back).
  - **Ph10:** the 1:50 printed plan and the live plan match: 135° 26 printed / 26 live, 45° 53 printed / 53 live; spacing match.
  - Ph1–Ph8 unchanged.
- **Regressions on the same build:** `--check plan-view` 2/2, `plan-print` 5/5, `paper-plan-print` 5/5.
- **Self-checks:** not rerun; `main` is still `2de01bc6` (35 checks, 115 passed, 0 failed on 24 December).
- **Rhino 8:** none run (no Rhino tools in the cron profile); nothing queued for Rhino.
- Reported on #1583, #1580 and #1581.

**Next here, in order:** when #1583 merges, merge `main` into `testing-1186-planview`, rerun `--check plan-hatch` (want 10 passed) and mark #1581 ready → self-checks on each new main → Rhino 8 re-measurements when a session has Rhino.

## Testing stream — 26 December 2026

**Plan-hatch items 4 and 6 (#1186) are now checkable (display's live plans, #1538, behind the `plan_pages` setting), and the checks find a difference on main `2de01bc6`.** Draft PR **#1581** (branch `testing-1186-planview`) adds **Ph9** and **Ph10** to `crates/curva-app/src/ui_checks/checks/plan_hatch.rs`; no other file, no existing test changed.

- **Ph9 (item 4):** a live model view with no sheet in front draws its plan from its page; the block hatch's 2.8 mm on paper must be **140 mm in the model** at 1:50 (135° and 45° families), and the insulation's two families (±51.34°) must be drawn.
- **Ph10 (item 6):** the live plan's lines for a wall are the 1:50 printed plan's lines: the same count in each family, and the same spacing once the sheet's paper millimetres are read at ×50 as model millimetres.
- **On main `2de01bc6` (release build, `C:\curva-scratch\testing\plan-hatch-1186c\report.txt`): Ph1–Ph8 pass; Ph9 and Ph10 fail.**
  - Block hatch: **1299 lines 2.8 mm apart in the model** at 135° and 1298 at 45° (want 140 mm apart, 26 and 25 lines); the 1:50 print has 26 and 25 lines at 2.8 mm on paper. All 45° lines: 53 printed, 2650 live — exactly 50× the print's count.
  - Insulation: 19,995 dash pieces at +51.34° and **0** at −51.34°: with the 50× density the first family reaches `MOST_PIECES` (20,000) and the second is dropped.
  - Cause (in display's code), filed as **#1580**: `region_marks` (`curva-viewport/src/print/plan.rs`) scales OPO hatches with `sheet_scale`, which for a paper hatch is 1.0 at any denominator — right on a sheet page (paper mm) but 50× too small on the live model page (model mm, `plan_pages.rs`); `page_hatch::model_view_scale` is unused outside tests. Brickwork (model-scale hatch) would also draw at 1/50 of real size.
  - Reported on #1186 and #1580; **PR #1581 stays draft until #1580 is fixed.**
- **Regressions on the branch:** `--check plan-view` 2/2, `plan-print` 5/5, `paper-plan-print` 5/5; `cargo fmt --check` and `cargo clippy -p curva-app --all-targets -- -D warnings` clean.
- **Self-checks:** not rerun; main is unchanged since 24 December (`2de01bc6`: 35 checks, 115 passed, 0 failed).
- **Rhino 8:** none run (no Rhino tools in the cron profile); nothing queued for Rhino.

**Next here, in order:** when #1580 is fixed, merge `main` into `testing-1186-planview`, rerun `--check plan-hatch` (want 10 passed) → self-checks on each new main → Rhino 8 re-measurements when a session has Rhino.

## Testing stream — 25 December 2026

**Mesh volume of the 1.25e-3 body** (the tapered 597 × 20 × 753 mm panel from the large copy; work item 2 left on 14 December), on main `2de01bc6` with solidcore pinned at `57878b9` (since #1129, 20 December).

- **Body volume:** both readings now give the same volume, **8,973,968.06 mm³** (6 faces, 12 edges, 8 vertices; area 951,390.75 quick, 951,360.78 healed). Rhino 8's exact volume was **8,978,667.5** (measured 15 December), so both are **0.052 % below** it. On 14 December (solidcore `9342f32`) they were 8,989,003.5 quick (0.115 % above) and 8,977,728.2 healed (0.0105 % below): the solidcore bump (#1129) moved both readings and they now agree to the last digit. The body's six faces sit on 1 sum surface, 4 NURBS surfaces and 1 plane — a 597 × 20 × 753 mm panel whose bottom corners are shifted 0.5 mm in x.
- **Meshes at four densities — 0.2 (Coarse), 0.5 (default), 0.8 (Smooth) and 1.0 (finest)** — give the same triangles at every density, because the faces are flat or nearly so:
  - **quick reading:** 29 vertices, 22 triangles, closed; volume **8,976,474.79** (0.024 % below Rhino's exact; 0.028 % above its own body).
  - **healed reading:** 24 vertices, 12 triangles, closed; volume **8,978,981.53** (0.0035 % above Rhino's exact; 0.056 % above its own body).
  - Both meshes have area 951,741.49.
- **Which it tends to:** the healed body's 12-triangle mesh, within 314 mm³ of Rhino's exact volume; the quick body's 22-triangle mesh is 2,193 mm³ short. The B-rep volume routine is now the least exact of the four numbers: 4,699 mm³ low on both readings.
- **No issue filed:** the 15 December note left a 0.115 % volume difference unfiled, and the healed reading is now 0.052 % off (five times the 0.0105 % of 14 December). For the features stream (kernel pin owner): #1129's solidcore bump changed this body's volume by 0.125 % and made the quick and healed readings agree.
- **How:** a temporary test (`crates/curva-3dm/src/import/probe_vol125.rs`, never committed) in worktree `C:\curva-wt\testing-vol125` from `origin/main` reads the 356 MB copy (`C:\curva-scratch\testing\vol1190\copy.3dm`, 0.8 s), finds the body by its box and meshes both readings with `Mesh::from_body_with`. Log: `C:\curva-scratch\testing\vol125-run2.log`; probe copy `C:\curva-scratch\testing\vol125-probe.rs`. The release build in `C:\curva-target\testing` recompiled every solidcore crate because this session set `CARGO_INCREMENTAL=0` (about 27 min, `-j 2`); the worktree was removed afterwards.

**Self-checks:** not rerun; `main` is unchanged since the 24 December run (`2de01bc6`: 35 checks, 115 passed, 0 failed).

**Next here, in order:** self-checks on each new main → plan-hatch items 4 and 6 once display draws plans on screen → the Rhino 8 re-measurements (#1046, #1297, #733) when a session has Rhino.

## Testing stream — 24 December 2026

**Self-checks on main `2de01bc6` (24 December, release build).** Main moved 71 commits since 23 December's check (`344d08ff`). The checks grew from 18 to **35** (new: `layout-names`, `typeahead`, `typeahead-paused`, `top-row`, `specialization`, `command-bar`, `descriptions`, `start-box`, `closing-changed`, `plan-view`, `paper-plan-print`, `joint-l`, `joint-t`, `joint-butt`), and `plan-hatch` is now 8 checks. On first run 33 passed and 3 were stale after changes on 23 December: `slabs` (Slab now asks for each next outline and ends on a second Enter, #1482), `levels` (the new look moved the panel's rows and Add level button, #1459/#1531) and `windows` (new windows use library 0.11.1, #1551). Fixed in **PR #1570** and rerun alone: slabs 2/2, levels 4/4, windows 2/2. **All 35 checks pass: 115 passed, 0 failed** (`dimensions` with `details.3dm`: 3 passed, 0 failed; fresh start 3 passed, 1 failed — no sheet, as before). `start-box` is a picture only. Reports: `C:\curva-scratch\testing\checks-2de01bc6\` and `checks-2de01bc6-fixed\`; summary in `summary.txt` there.

- **Window opening changed with library 0.11.1 (#1551):** a new casement window cuts 377,295,000 mm³ from a 230 mm wall against the bundled older window's 372,600,000 (1200 × 1350 × 230); the extra 4,695,000 mm³ is its sill projections and lintel (the 0.11.1 void). The `windows` check now expects the new cut; architecture may want to confirm that is intended.
- **Build:** release build of `curva-app` from `origin/main` in worktree `C:\curva-wt\testing-main-24dec`, 17 min 16 s (target folder copied from the 23 December build and reused in `C:\curva-target\testing`, 5.3 GB; `C:` had 114 GB free). No other stream was building.
- **#1297 and #733 are both closed (22 December):** nothing left to re-measure for them.
- **Waiting on Rhino 8 (no Rhino tools in this cron profile):** nothing queued for Rhino right now; re-check when a session has Rhino.

**For the orchestrator:** PR #1570 changes three checks that are already on main (no assertion loosened; reason: the checks predate #1482, #1459/#1531 and #1551). It needs the owner's yes through the orchestrator before the queue per direction 29, and this cron session cannot add pull requests to the merge queue.

**Next here, in order:** self-checks on each new main → mesh volume of the 1.25e-3 body (needs the 356 MB large copy and a probe; not started) → plan-hatch items 4 and 6 once display draws plans on screen.

## Testing stream — 23 December 2026

**Self-checks on main `344d08ff` (23 December, release build).** Main moved 15 commits since the 0.2.0 check (`2d4eb4b8`): #810, #1486, #1465, #1466, #1470, #1403, #1397, #1393, #1363, #1092, #1326, #1352, #1381, #1373, #1379. All 18 `--ui-checks` checks pass: **60 passed, 0 failed** (dimensions run against `details.3dm`). Reports: `C:\curva-scratch\testing\checks-344d08ff\<check>\report.txt`; summary in `summary.txt` there.

| Check | Passed | Check | Passed |
|---|---|---|---|
| layouts | 4 | typing | 2 |
| options | 6 | escape | 3 |
| previews | 3 | snapping | 6 |
| fillet-edge | 2 | clipboard | 1 |
| closing | 3 | architecture | 2 |
| slabs | 2 | levels | 4 |
| windows | 2 | dimensions | 3 |
| panels | 5 | print | 4 |
| plan-print | 5 | gumball | 3 |

- **plan-print is now 5 checks** (was 4 on 22 December): Pl5, the two plans written as PNG pictures (#1373, merged 22 December), passes; Pl1–Pl4 unchanged.
- **Main moved once more while this session ran:** `f9231d89` (#1479), three new test files only (damaged files, random undo); the self-check build was `344d08ff`, one commit before it.
- `dimensions` on a fresh start still passes its three checks and fails its first step ("show the first sheet: no sheet in the model"); with `--open details.3dm` it is 3 passed, 0 failed, as on 22 December.
- **Build:** 7 min 25 s incremental release build of `curva-app` from origin/main in worktree `C:\curva-wt\testing-main-23dec` (all `.rs` and `Cargo.toml` touched first), reusing `E:\curva-scratch\testing\target-release`, because **`C:` had only 7.7 GB free of 476 GB (99 % used)** when the session started. `C:\curva-target\testing` does not exist (the orchestrator emptied it on 21 December). The build worktree was removed afterwards; no code was changed.

**Waiting on a Rhino 8 session (no Rhino tools in the cron profile):** re-measure #1297 and #733; confirm the sphere's bounding box in Rhino (#1046).

**Next here, in order:** mesh volume of the 1.25e-3 body (needs the 356 MB large copy and a probe; not started) → self-checks on each new main → re-measure #1297 and #733 in Rhino 8 when a session has Rhino.

**For the orchestrator:** `C:` was back at 7.7 GB free (99 %) at 03:30 on 23 December; `C:\curva-target\debug` 23 GB, `features` 17.5 GB, `display` 6 GB, `C:\curva-wt` 10 GB.

## Testing stream — 22 December 2026

**Self-checks on 0.2.0 (main `2d4eb4b8`, release build, 22 December).** All 18 `--ui-checks` checks pass: **59 passed, 0 failed** (with `dimensions` run against `details.3dm`). Reports: `C:\curva-scratch\testing\checks-2d4eb4b8\<check>\report.txt`.

| Check | Passed | Check | Passed |
|---|---|---|---|
| layouts | 4 | typing | 2 |
| options | 6 | escape | 3 |
| previews | 3 | snapping | 6 |
| fillet-edge | 2 | clipboard | 1 |
| closing | 3 | architecture | 2 |
| slabs | 2 | levels | 4 |
| windows | 2 | dimensions | 3 |
| panels | 5 | print | 4 |
| plan-print | 4 | gumball | 3 |

- `dimensions` on a fresh start still passes its three checks and fails its first step ("show the first sheet: no sheet in the model"); with `--open details.3dm` it is 3 passed, 0 failed, as on 18 December.
- The release notes of 0.2.0 said the in-app checks had not been run for that release. They are the eight the notes list (snapping, options, typing after a viewport click, previews, Escape, panels, gumball, clipboard), and all pass on this build.

**0.2.0's new items, checked without a screen or Rhino:**
- **Paper display style (#1366):** `SetDisplayMode` offers `Paper` and an unknown name lists it with the others. A headless picture (`curva-app --picture`, Paper in the script) of a 10 mm box shows a white background, black edges and outlines, no grid and no shadows; the faces are lit as Massing's (white lit, so they read light grey to dark grey): `C:\curva-scratch\testing\paper-020\paper-box.png`. Not seen in the app window (no screen this session).
- **Sphere bounding box after a .3dm round trip (#1046, #1355):** not re-measured; it needs Rhino 8 to read Curva's file back.

**Waiting on a Rhino 8 session (no Rhino tools in the cron profile):** re-measure #1297 and #733; confirm the sphere's bounding box in Rhino (#1046).

**Build:** 23 min 36 s release build of `curva-app` from main in worktree `E:\curva-wt\testing-main-22dec`, reusing `E:\curva-scratch\testing\target-release` (C: had 36 GB free). The worktree is removed afterwards; no code was changed.

**Next here, in order:** self-checks on each new main → re-measure #1297 and #733 in Rhino 8 (needs Rhino) → mesh volume of the 1.25e-3 body.

## Testing stream — 21 December 2026

**Plan-hatch self-check (#1186): #1331 now has eight checks.** Its branch was merged with main (43c8de37; the two conflicts in `ui_checks.rs` and `checks.rs` kept both `plan-hatch` and the new `plan-print`), and two checks were added. Release build (on `E:` because `C:` had 9.3 GB free), `C:\curva-scratch\testing\plan-hatch12\report.txt`: **8 passed, 0 failed**.

- **Ph7 (item 5):** a second wall of the same type, drawn by the `Wall` command, turns a corner at the first wall's end. On a 1:50 plan sheet centred on the corner, each wall's 45° and 135° block lines near the joint lie on one 2.8 mm paper lattice (45°: 6 lines each; 135°: 4 and 3): aligned true. Every plan hatch starts at the model origin, so the lines carry through the joint.
- **Ph8 (item 13):** the Print panel's notice is due only for shaded or ghosted details (after #1341). A clipped wireframe plan sheet gives no notice; a ghosted detail gives `ui.print.differs` ("Some details print differently from the screen: the print draws their visible edges, without shading."). The rule is one function, `panels::print::print_notice`, used by the panel and the check.
- Regressions: `--check print` 4/4, `--check plan-print` 4/4. `cargo fmt --check` and `cargo clippy -p curva-app --all-targets -- -D warnings` clean. No existing test changed.
- CI's Linux "Tests" step caught the tidy limit: `plan_hatch.rs` had grown to 959 lines (the limit is 800). Split into `plan_hatch.rs` (578 lines) and `plan_hatch/library.rs` (390); `cargo test -p curva-size-check` passes and `--check plan-hatch` was rerun: 8 passed, 0 failed (`plan-hatch13\report.txt`).
- **Items 4 and 6 wait on the screen drawing plans:** only the print path (`layout_drawing`, used by the PDF and the Print panel's preview) draws OPO plan hatches and plan symbols. A sheet detail on screen (`sheets.rs` → `Outlines::of_space`) draws the model's solids and curves only, and a model view has no plan marks; `page_hatch::model_view_scale` is called only from its own unit test. So there is no live model view with paper hatches at 1:50 to check (#987), and the screen cannot be compared with the print yet (#911) — both display's. Noted on #1186.
- **Queue:** cron cannot add pull requests to the merge queue. #1331 (head 559c6bcd) and #1332 (this page) have checks running; both need the orchestrator or an interactive session to queue.
- Build folder this session: `E:\curva-scratch\testing\target-release` (fresh release build, 55 min; `C:` was at 9.3 GB free). `C:\curva-target\testing` holds a 17 GB debug folder from 20 December.

**Next here, in order:** re-measure #1297 and #733 in Rhino 8 (needs a session with the Rhino tools) → mesh volume of the 1.25e-3 body → self-checks on each new main.

## Testing stream — 20 December 2026

**Plan-hatch self-check (#1186, part of #987): new `--check plan-hatch`, draft pull request #1331.** Six checks on main b26927e (release build), 6 passed, 0 failed; report in `C:\curva-scratch\testing\plan-hatch11\report.txt`.

- Ph1–Ph3: a cavity wall drawn with the `Wall` command, on plan sheets at 1:50 and 1:100. Its block hatch prints 2.8 mm apart on paper at both scales (135° family 26 lines at 1:50 and 13 at 1:100; 45° family 25 and 12). Its insulation prints at ±51.34° (50 + 50 lines at 1:50, 26 + 24 at 1:100). No material of the wall's plan is named without a hatch.
- Ph4: the library's paper hatches of `assets/IfcWall/object.ifcx` (block 2.8 mm, insulation 1.562 mm across and 3.202 mm dashes, plaster dots 1.3 mm along and 0.9 mm between rows, plasterboard solid #d4d4d4) measure the same on paper at 1:50 and 1:100.
- Ph5: real-size brickwork (75 mm courses, model scale) is 1.5 mm apart at 1:50 and 0.75 mm at 1:100; its 75 mm bricks turn 1.5 and 0.75 mm.
- Ph6: a material with no hatch definition is named once (`made_up_one`), draws its outline and no hatch, and has no fill.
- Not covered yet: item 4 (live model view with no sheet), item 5 (two walls meeting at their joint, at app level; the unit test in `page_hatch.rs` covers the rule), item 6 (screen against print), item 13 (the clipped-wireframe notice).
- Regression: `--check print` still 4 passed, 0 failed. `cargo fmt --check` and `cargo clippy -p curva-app --all-targets -- -D warnings` are clean. No existing test changed.
- Rhino 8 was not driven this session (no Rhino tools in the cron profile): #1297 and #733 re-measurements still wait for one.

**Next here, in order:** the four plan-hatch items left (4, 5, 6, 13) → re-measure #1297 and #733 in Rhino 8 → mesh volume of the 1.25e-3 body → self-checks on each new main.

## Testing stream — 19 December 2026

**#1190 (clicks stall in the large model), re-measured on main b26927e (15 December, the current main tip), release build.** The same 356 MB copy (6,148 objects, 23 sheets): `escape` three runs, `previews` three runs and `typing` once, with `CURVA_FRAME_LOG`; every check passed (3/3, 3/3, 2/2). Logs in `C:\curva-scratch\testing\s1190m\`; the table is posted as a comment on #1190.

| Check | Opening wait | Largest post-open gap, three runs | In #1190 (14 Dec) |
|---|---|---|---|
| escape (Copy) | 30.4 / 25.7 / 25.8 s | 1.01, 0.81, 0.93 s | 4.6, 4.1, 4.2 s |
| previews (Box) | 26.6 / 26.3 / 24.9 s | 7.08 s; none (0.16 s); 2.18 + 5.44 s | 6.7, 5.9, 5.9 s |
| typing (control) | 25.5 s | none (0.09 s) | none |

- Copy's stall is gone (about 1 s or less in all three runs). Box's stall remains intermittent: 2 of 3 runs, 5.4 to 7.1 s, mostly Curva's own work before drawing (Bevy 242 to 256 ms of the long frames, 0 new pipelines). For display, with #1002.
- The opening wait is about the same as before (25 to 30 s here; 27 to 46 s in the issue).

**Next here, in order:** #1186 remaining plan-hatch checks (waits on display's `987-plan-marks`) → re-measure #1297 and #733 in Rhino 8 → mesh volume of the 1.25e-3 body → self-checks on each new main.

## Testing stream — 18 December 2026

**Self-checks on main b26927e (15 December's last daily main; release build, 18 December).** All 17 `--ui-checks` checks pass: **55 passed, 0 failed**.

| Check | Passed | Check | Passed |
|---|---|---|---|
| layouts | 4 | architecture | 2 |
| typing | 2 | slabs | 2 |
| options | 6 | levels | 4 |
| escape | 3 | windows | 2 |
| previews | 3 | dimensions | 3 |
| snapping | 6 | panels | 5 |
| fillet-edge | 2 | print | 4 |
| clipboard | 1 | gumball | 3 |
| closing | 3 | | |

- Reports: `C:\curva-scratch\testing\checks-b26927e\<check>\report.txt`; build took 22 m 42 s (4 jobs, `C:\curva-target\testing`). Run script `C:\curva-scratch\testing\run-checks-b26927e.sh`.
- **`dimensions` needs a model with a sheet:** run with `--open details.3dm` (the copy from 15 December, now in `checks-b26927e\details.3dm`), or its first step fails ("show the first sheet: no sheet in the model") though its three checks pass. Checked both ways; the run with the opened model gives 3 passed, 0 failed.
- **The print check** (#1267, merged 15 December; answers part of #1186) runs Pr1–Pr4 and writes `print-details.pdf` into its folder: wireframe prints the line under the box, shaded hides the line the box hides, clipped keeps its side and fills the cut, and the three sheets print to a PDF.
- **#1186 updated** with this run: items 8–12 covered by `--check print`; items 1–7 (plan hatches) and 13 (the clipped-wireframe notice) still have no check.
- **Open `rhino-parity` issues with testing's part done:** #1297 (collapse by area/aspect ratio: the single-face case is exact; multi-face grids still differ, mesh stream's call), #733 (Mesh from NURBS quads; fixes #1292 and #1308 merged 15 December, not re-measured in Rhino yet).
- **No new issues filed** (the wind-down direction of 14 December still stands: start no new issue).

## Testing stream — 15 December 2026

**Extract commands (moved here from the mesh stream).** Four built as measured in Rhino 8: `ExtractNonManifoldMeshEdges` (#1244, merged), then `ExtractMeshFacesByEdgeLength`, `ByAspectRatio` and `ByDraftAngle` (#1269, merged).

- Rhino's face aspect ratio is not longest edge over shortest. For a triangle it is the longest edge squared over twice the area; a quad takes the larger of the two triangles about its shorter diagonal. Matched `GetFaceAspectRatio` on 900 random quads.
- The draft angle is measured from the reverse of the view direction, in parallel and perspective views alike.
- All four: one mesh; nothing happens, silently, when no face or every face fits; with `MakeCopy` the copy may be the whole mesh.
- Not built: `BorderOnly`, `SelectEdge`; Rhino selects the new mesh.

**The 1.25e-3 volume body** (a tapered 597 × 20 × 753 mm panel). Rhino 8 exact volume 8,978,667.5; Curva's quick reading is 0.115 % above, the healed one 0.0105 % below. Healing is closer; no issue filed.

**Coplanar faces left unmerged:** reported to solidcore, https://github.com/tangency-labs/solidcore/issues/3720 (owner's yes).

**Self-checks:** all 40 pass on main 53d8ee78 (release build).

## Testing stream — 14 December 2026 (wind-down)

The owner has asked to wind down the current setup: each stream finishes only the pull request it has open, starts no new issue, and updates its status page.

**Healing of large files (#1190).** Measured on the large model, 1,824 repaired bodies, two runs that agree:

- **126 cured:** read quickly as invalid, healed valid.
- **7 kept:** read quickly as valid, but healing made them invalid (a pcurve off its edge by up to 9.6 mm). The quick reading is now kept, and healing never sees them again (#1222, PR #1226).
- **147 still faulty after healing:** 132 pcurve lifts off its edge, 7 with no reading, 5 loop turns, 1 pcurve period, 1 empty loop, 1 edge that misses its end vertex.
- **Opening:** 44 s before #1205, 24 s on main (23.8 and 23.5 s). The later fixes were checked on the large copy and did not add time (run to run, 167 to 188 s).
- **Self-checks:** 25 of 25 ui-checks pass on main and on the merged branch.
- **No skipping, no sharing of heal work.** Skipping the heal for bodies that read as valid would save about 610 of 880 s, but 25 of those bodies change geometry, the largest by 1.25e-3 in volume (its healed tolerance goes above the engine's limit of 1), so validity alone is not safe. Sharing one heal per group of identical copies would save 19 %, with new risk. Both are refused for now.

**Open at wind-down**

- #1226 (keep a sound quick reading): queued at 54512067, waiting for the merge line.
- #1219 (ExtractDuplicateMeshFaces, mesh stream): merged at 09:25Z.

**Next work, in order (not started)**

1. **`Body::faces_merged` does not merge two coplanar touching faces.** The wall-and-wedge union (wall `cuboid([0,-115,0],[4000,230,2700])`, wedge `cuboid([3800,115,0],[300,100,500])`) stays at 11 faces, 26 edges, 17 vertices; a correct merge gives 9, 21, 14. The wrapper passes an empty keep list to solidcore, so the cause is in solidcore: its cover test refuses a coplanar edge when neither face's stored domain covers the other, and this is not Curva's code. The newest solidcore's cover code matches the pinned one, but the case was not run against it. Draft issue for solidcore in `merge-repro.md` (architecture), not posted.
2. **Mesh volume of the 1.25e-3 body.** Quick volume 8,989,003.5, healed 8,977,728.2 (a difference of 0.125 %); mesh volume at two finenesses for each, to see which the mesh tends to.
3. **ExtractNonManifoldMeshEdges** (mesh stream, moved from mesh).

**Waiting on the owner:** whether to post the solidcore issue in tangency-labs/solidcore.

## Testing stream — 7 December 2026

- **Round-trip sweep (decision 0023), Curva main dce6dcd against Rhino 8.** One model went both ways in each format. Rhino 8 save → Curva open → Curva save → Rhino 8 open, and Curva save → Rhino 8 open → Rhino 8 save → Curva open. Nine gaps were filed:
  - **.3dm (features):** dimensions have no text and no arrowheads in Rhino (#1045); a sphere's bounding box (#1046); an extrusion becomes a polysurface (#1047).
  - **All three formats (features):** unused block definitions are dropped (#1048).
  - **DXF/DWG:**
    - meshes are left out (#1049, mesh);
    - surfaces and solids are left out on save (#1050);
    - a leader's text is split off (#1051);
    - empty layers are dropped (#1052);
    - a pattern hatch's scale changes, 2 → 0.083 (#1055, architecture).
  - The full matrix is below.
- **Round-trip tests** (`curva-formats/tests/round_trip.rs`, PR after #1034) pin what passes today, using three small fixtures saved by Rhino 8. No Rhino is needed in CI.
- **#476 timings.** Curva opens a 231 MB, 2,015-polysurface .3dm in 3.66 s; Rhino takes 3.7–4.7 s. Healing afterwards takes 102 s on 12 cores. One 2,406-face plate heals in 38–41 s on the pinned solidcore and 20–23 s on solidcore main. Without the healer it takes about 0.1 s. Meshing: Curva 13.3 s on 12 threads, Rhino 34–39 s.
- **#136.** `Body::extruded` is 99% of ExtrudeCrv's time, inside solidcore's extrude. solidcore main extrudes 10× faster, but its `from_smb` is 13× slower, so the round trip through native text has to go with the bump.
- **Doors against VisualARQ** (on #1008). Architecture fixed two of three differences (the swing flip, and the missing leaf in Medium and High plans). The third (frame at z −1) comes from the OPO definition.
- **CI #1034.** Windows 59 → 37 min, Ubuntu 21 → 17, macOS 32 → 24 (before the cache warms). Display found why Windows' viewport tests are slow: FXC (#1035).
- **Also filed:** #1020 (Perspective lens), #1024 (Shear prompt), #1031 (Wall, for VisualARQ), #1039 (FilletEdge 6× slower).
- **Rhino's default template** has been "VisualARQ 3 - Meters" since at least 2 December. The test runs don't change it.

### Round-trip matrix (7 December 2026)

Model: curves (line, polyline, arc, circle, ellipse, NURBS, point), a plane surface, box, extrusion cylinder, sphere, a mesh, text, aligned and radial dimensions, a leader, solid and pattern hatches, a block with 2 instances, nested layers, and a layout with a detail and sheet text.
Directions: Rhino save → Curva open → Curva save → Rhino open, and Curva save → Rhino open → Rhino save → Curva open.

| Object | .3dm | DXF | DWG |
|---|---|---|---|
| Curves, points | kept (exact lengths) | kept; Rhino reads the same kinds | as DXF |
| Surfaces and solids | kept (area, volume); extrusion → polysurface #1047; sphere bounding box wrong in Rhino #1046 | left out on save #1050 (Rhino writes edges) | as DXF |
| Mesh | kept (vertex and face counts) | left out both ways #1049 (mesh stream) | as DXF |
| Text | kept (Inter written as Arial) | kept (TEXT, not MTEXT) | as DXF |
| Dimensions | no text and no arrowheads in Rhino #1045 | kept, values '10' and 'R2' | as DXF |
| Leader | kept | text split into a separate TEXT #1051 | as DXF |
| Hatches | kept (pattern, scale, angle, area) | pattern kept; a pattern hatch's scale changes (Rhino's Hatch1 at 2 opens at 0.083) #1055 | as DXF |
| Blocks | instances kept; unused definitions dropped #1048 | as .3dm | as DXF |
| Layers | kept with hierarchy and colours | empty layers dropped both ways #1052; nesting via '$' as Rhino | as DXF |
| Layout | page, detail and sheet text kept ('Page 1') | Rhino reads no paper space even from its own DXF, so this can't be judged through Rhino; Curva brings in AutoCAD's empty Layout1/Layout2 from Rhino's DXF | as DXF |


### 0.1.5 release audit (7 December 2026)

Milestone 0.1.5: 52 closed, 25 open. The open items are 24 issues and PR #1018. Queue positions are from the merge queue at about 03:20 on 7 December. This is input to the release plan; it decides nothing.

| Issue | What | Owner | State | What blocks it | Screen / owner |
|---|---|---|---|---|---|
| #1004 | Gumball Alt-drag copies | features | done, awaiting merge (#1017, queue 2) | the queue | screen to confirm |
| #329 | QuadRemesh part 1 | mesh | done, awaiting merge (#1018, queue 3) | the queue | — |
| #1003 | Layout detail highlight and clicks | features | done, awaiting merge (#1032, queue 6) | the queue | screen to confirm |
| #227 | Bevy step 5: speed | display | in progress (#1014, queue 9) | the queue, then the rest of step 5 | — |
| #226 | Bevy step 6: styles | display | in progress (#1027, queue 11, AO is part 2 of the step) | the queue, then the rest of step 6 | screen for the look |
| #1028 | Bevy errors stop every view | display | done, awaiting merge (#1038, queue 17) | the queue | — |
| #1005 | Tab cycles overlapping objects | features | done, PR #1022 green, not queued yet | #1007 merging first (features then rebases and queues #1022) | screen to confirm |
| #514 | Options audit against Rhino | features | in progress (#1036, auto-merge on, one check pending) | that check | — |
| #1035 | Viewport GPU tests 20 min on Windows CI | display | PR #1040, **weakened-tests check fails** | that check | — |
| #476 | .3dm opening faster than Rhino | features | in progress: opening is as fast as Rhino (3.7 s for 231 MB); healing afterwards takes 102 s on 12 cores | solidcore's healer (main is about 1.3–1.8× faster); solidcore bump | — |
| #136 | ExtrudeCrv 60 ms | features | measured, not fixed | solidcore bump: main extrudes 10× faster but from_smb is 13× slower, so the round trip through native text has to go; the 0037 patch question | — |
| #317 | Large scene's plan build | features | partly done (5 PRs merged, crossings 700 s → 2 s); no one on it now | the engine running one cut at a time (solidcore#3358, open since 19 Nov) | owner to be told how far from target |
| #203 | Live plans: profile the build | features | partly done (#309, #315); claim released 6 Dec | nothing; not picked up | — |
| #204 | Live plans step 4 | features | not started | #317 first (owner's order, 17 Nov) | — |
| #205 | Live plans display, steps 5–7 | display | not started | #204, and display-on-Bevy | screen |
| #333 | Picking mesh and SubD parts | mesh (moved from features) | mostly merged (7 PRs); claim released 6 Dec; what's left isn't written down | nothing; not picked up | — |
| #235 | Can Bevy draw plans as the print? | display | results posted 16 Nov; open | a decision on the result (0027 follow-up) | owner |
| #1002 | Two-step commands freeze before the next preview | display | not started (preview build times posted) | the on-screen pause hasn't been measured | screen |
| #475 | Selecting the house model freezes Curva | features | #499 fix merged; can't confirm | the owner's 483 MB file and a screen | owner and screen |
| #489 | Spec: shortcut and mouse profiles | features | not started (research and spec) | owner discussion of the spec | owner |
| #490 | Plan: Layouts and Views panels | features | plan in #492 merged; not started | owner review | owner |
| #491 | Plan: print panel | features | plan in #492 merged; not started | owner review | owner |
| #381 | Delete the patched solidcore-ops copy | features | done on features' solidcore bump branch | that bump merging | — |
| #349 | Back to quadrs from crates.io | mesh | blocked (#1018 queued, unrelated) | the quadrs author's release (external) | — |

**What stands between us and 0.1.5:**
- **Seven fixes are in the queue** (#1017, #1018, #1032, #1014, #1027, #1038, plus #1036 with auto-merge on).
- **Two PRs are outside it:** #1022 waits for #1007 to merge, and #1040 fails weakened-tests (the orchestrator has asked display about it).
- **Real work not done:** #136 and #476 (solidcore bump), #317, then #204 and #205 (live plans), #203, #333, #1002.
- **Waiting on the owner:** #235, #475, #489–#491.
- **Screen checks after merge:** #1003, #1004, #1005.

**Backlog candidates:**
- Blocked on outside projects: #349.
- Live plans chain, unlikely soon: #204 and #205 behind #317.
- Owner-only spec and plan work while the owner is away: #489, #490, #491.
- Possibly #235: it's a finished experiment waiting on a decision, not release work.

### Where the macOS CI time goes (7 December 2026, from logs only)

The `checks (macos-latest)` job runs on `macos-26-arm64`. I read the step times and logs of its successful runs on 6 December. The figures cover the job's own running time, not the time it waited for a Mac runner: #1034's merge-queue run waited 87 minutes before it started.

| Step | Before #1034 (runs 47690927020, 47690435536, 47662756692) | With #1034 (runs 47691377844, 47696152391) |
|---|---|---|
| Clippy | 5.0–5.5 min | 1.7–3.1 min |
| Build the tests | 15–16 min: about 12 min compiling, then about 3 min linking the test binaries with debug info | 2.6–5.9 min, with debug info off |
| Tests | 13 min | 6.6–7.9 min |
| Whole job | 30–34 min (30 runs averaged 28 min; the longest took 38) | 11.4 and 17.4 min |

**The tests step, by test binary.** Each figure is the old run, then the #1034 run.

| Test binary | Before #1034 | With #1034 |
|---|---|---|
| curva-mesh unit tests | 185 s | 106 s |
| curva-commands unit tests | 164 s | 76 s |
| curva-viewport unit tests | 157 s | 87 s |
| curva-kernel unit tests | 75 s | 38 s |
| `rhino_measured` | 54 s | 27 s |
| curva-3dm `reading` | 54 s | 20 s |
| `rhino_measured_sweeps` | 25 s | 11 s |
| curva-app unit tests | 25 s | 12 s |

Everything else takes under 11 s, and the doc-tests take 2–6 s in all. Two tests in curva-mesh's `to_nurbs` run for over 60 seconds each in a debug build: `faces_pack_as_rhinos_pack_faces` and `around_star_points_the_patches_stay_close_and_close_up`. They hold up the rest of curva-mesh's binary.

**What cuts it, without dropping a test:**

1. **#1034 as it stands.** The dependency cache and turning off debug info already take the job from about 32 minutes to 11–17 minutes:
   - The test build no longer recompiles every dependency (12 min down to under 3 min when the cache hits).
   - Linking without debug info saves about 3 minutes.

   The tests step also ran about 2× faster in the two runs with #1034. Two runs can't separate debug info from runner-to-runner variation.
2. **Run the test binaries side by side.** `cargo test` runs one binary at a time, so the step takes the sum of the binaries (397 s). With `cargo nextest run` plus a separate `cargo test --doc`, every test from every binary shares the runner's 3 cores. The step would then be bounded by the longest test (over 60 s) and the total work divided by the cores: about 2.5–3 min instead of 7. It needs nextest installed from a pinned, cached release. The doc-tests stay under `cargo test --doc`.
3. **Optimise the hot code under test.** Setting `[profile.test.package.curva-mesh] opt-level = 1` (and the same for solidcore, which curva-mesh calls) would speed up the two 60-second tests several times over. The cost is a slower build of those crates, which the cache absorbs. I haven't measured it, so it needs one trial run before we keep it.
4. **Nothing Mac-specific is worth doing.** Without debug info, linking is no longer a large share. The newer macOS linker is already in use, and there's no dsymutil step because debug info is off.

**Not a CI-speed problem.** The worst cost is waiting for a Mac runner: 87 minutes in the queue against an 11-minute job. The concurrency group in `testing-ci-concurrency` cancels superseded PR runs, so they free their Mac runners for the queue.

### Speed against Rhino 8 (6 December 2026)

Ten common modelling commands were timed on the same inputs. Curva was main 4d8218a, run headless in a release build through the command processor; Rhino 8 used RunScript with redraw off. Neither time includes display meshing. Curva's figure is the mean of 3 runs and Rhino's the mean of 2, on the same Windows machine.

| Command (input) | Curva | Rhino 8 | Curva ÷ Rhino |
|---|---|---|---|
| Box (10 × 10 × 10) | 3.8 ms | 10 ms | 0.4× |
| ExtrudeCrv (closed 10 × 5 rectangle, 10) | 16 ms | 6.0 ms | 2.7× |
| BooleanUnion (two overlapping boxes) | 77 ms | 75 ms | 1.0× |
| BooleanDifference (box minus a cylinder through it) | 190 ms | 86 ms | 2.2× |
| FilletEdge (all 12 box edges, r = 1)¹ | 920 ms | 153 ms | **6.0× → #1039** |
| Array (1 box → 10 × 10 × 10) | 2.5 ms | 1.17 s | 0.002× |
| Move (1,000 boxes) | 2.5 ms | 1.5 s | 0.002× |
| Copy (1,000 boxes) | 5.6 ms | 384 ms | 0.015× |
| Join (6 faces of an exploded box) | 4.6 ms | 86 ms | 0.05× |
| Offset (rectangle, 1) | 0.2 ms | 8.0 ms | 0.03× |
| Loft (3 circles; 9 runs for Curva) | 31 ms | 8.7 ms | 3.6× |
| Mesh (sphere r = 5, default settings, 2,048 faces in both) | 137 ms | 87 ms | 1.6× |
| ExtrudeCrv (200 circles, #136) | 20 s | 0.73 s | 27× (#136; solidcore main is 10× faster) |

¹ For FilletEdge, Rhino's time is `Brep.CreateFilletEdges`, because a scripted FilletEdge didn't take preselected edges.

Every result matched Rhino's in faces, solidity and volume. Curva's Array, Move and Copy share one body between copies and only change placements, which is why they take microseconds to milliseconds. Rhino copies the geometry.

## Testing stream — 6 December 2026 (evening)

- **Owner's hand checks, 6 December** (empty model): snapping, typing after a viewport click, Box's previews, the gumball move, orbiting during Box's preview, and copy and paste all **passed**. He found #1002, #1003, #1004 and #1005. Each now has a comment from me:
  - **#1002:** Box's height preview builds in 7 ms, so the 1 s pause is on the app side. Ellipsoid's last step costs 200–300 ms on every move.
  - **#1003:** working inside a detail came after 0.1.7 (#888, 3 December). On main the active detail has an orange outline and a double-click outside leaves it. Points 1, 4 and 5 still need a screen.
  - **#1004:** Alt held before the press never copies (copy only switches on Alt going down mid-drag), and there is no copy cursor.
  - **#1005:** Tab works only inside the menu a click opens. A click inside a face finds nothing, because picks look only at drawn edges.
- **#938:** SubDEllipsoid now starts at 3 × 4 and SubDTruncatedCone open at 2 × 4, as Rhino 8 does (after #961). The issue stays open for Rhino's other options.
- **Align: same.** All six options with Enter give Rhino 8's boxes. DimArcLength, ExtrudeFace and Count aren't Rhino 8 commands; their rows say so.
- **Rhino slots** couldn't start this afternoon: every new Rhino stopped at an "Autosave Recovery" dialog. The orchestrator moved the owner's project autosaves out of Rhino's AutoSave folder. From now on I list that folder before each spawn, and if anything there isn't "Untitled", I don't spawn. I never answer a recovery dialog.
- **Moved to C:** (the owner's decision, after E: stalled twice): worktrees in `C:\curva-wt\`, builds in `C:\curva-target\testing`, scratch in `C:\curva-scratch\testing\`.

## Testing stream — 6 December 2026 (morning)

- **DimCurveLength Same:** a circle of radius 5 gives a 31.42 leader in Rhino 8, the same as Curva (picks posted as clicks).
- **OffsetCrvOnSrf differs, #981 filed (features).** A line on a 10×10 plane, offset by 2: both put it at y=7. Rhino's command then extends it to the surface edges (length 10; Curva 8). Rhino takes the side from where the surface was picked, with a Flip option, and never asks `Side to offset`.
- **0.1.7 hand checks waiting for a screen** (orchestrator's choice (a)): snapping, typing after a viewport click, previews, gumball, and orbiting during Box's preview. The owner's desktop session is disconnected, so mouse input can't reach Curva; they run when the owner is back.
- **0.1.7 checks done without a screen** (accesskit build of main 53899ee, its own app-data folder, driven through UI Automation):
  - **Closing and restoring a panel passes.** The AI Assistant's close mark closes it, and Curva says where to bring it back. View → AI Assistant brings it back to the same place. Closed, it stays closed after a restart. Settings → Interface's switch brings it back too.
  - **Clipboard passes from the Edit menu.** A sphere, Edit → Copy, then Edit → Paste: Select All finds 2 objects. The menu path leaves the Windows clipboard alone. Ctrl+C, which writes Curva's mark there, waits for a screen.
- **#996 filed (features).** Closing the window with unsaved changes closes at once and loses them; the recovery copy is deleted too. Rhino 8 asks `Save changes to Untitled?` with Yes, No and Cancel (measured in a test Rhino).
- **#997 filed (display).** `ui_kit` tabs and list items have no accessible name: the Settings tabs read as blank tabs.

## Testing stream — 6 December 2026 (later)

- **Decision 0042 read.** The testing stream now reads `status/orchestrator.md` first each session. It follows the orchestrator's first direction for testing (#976).
- **#925 closed, fixed.** On main 74a7bce, with #928 and #929, `MeshBox 0,0,0 2,2,0 2` gives Volume 8, and VolumeCentroid and AreaCentroid both at 1,1,1, as Rhino 8. Two boxes joined into one mesh give Volume 16 and Area 48, as Rhino; VolumeCentroid is 2,1,1. Volume, VolumeCentroid and AreaCentroid are now Same.
- **#906 closed, fixed.** Closed `InterpCrv` matches Rhino 8 since #907, and stays the same after `Flip` (measured on main 81e8951).
- **Waiting:** #938 (after #961 merges) and #688 (after #725 merges).
- **Same\* rows rerun in a test Rhino 8** (spawned for this, settings unchanged but for command counts): DimArea (10×5 plane: Rhino's leader 50.00), DimVolume (10×5×3 box: 150.00), MoveFace and PushPull (top face up 2: volume 250, box to z=5), DupFaceBorder (top face: one curve of 30). Each matches Curva, so all five are now Same. Rhino 8 has no DimArcLength or ExtrudeFace command; DimCurveLength, OffsetCrvOnSrf, Check and Audit need a pick or open a window and wait for a screen.

## Testing stream — 6 December 2026 (headless, and a test Rhino)

- **Fillet and Chamfer on NURBS curves (#966, main a6c7568), against my own real commands:** a line into an InterpCrv through 0,0 3,2 6,1 9,4, picked at the same points. Fillet 1 gives 9.518216, 10.91339 and an arc of 0.872942; Chamfer 1,1 gives 9, 10.369643 and a line of 1.815185, the same as Rhino to six places. Both prompts now offer exactly Rhino's options (with ExtendOtherCurvesBy, and Dynamic for Fillet). Fillet and Chamfer are "same".
- **For the owner's return, on screen:** SelWindow, SelCrossing, SelVisible and SelBoundary (#965).
- **#946 fixed, rechecked on main 74a7bce (#957):** FillMeshHole and FillMeshHoles now give Rhino's triangles in both holes, MeshPolyline lays the U's tie as Rhino, and SwapMeshEdge refuses with Rhino's words, "Select a mesh edge shared by two triangles." FillMeshHole and FillMeshHoles are "same".

## Testing stream — 6 December 2026 (morning, headless, and a test Rhino)

- **SplitMeshEdge (#953, main 49337ee), against my own real command,** split at a point clicked on the edge (Rhino takes no typed point there): an inner edge of the quad plane (122 points, 104 faces), a border edge (122, 102) and a diagonal of the triangulated plane (122, 202). The prompts and the faces around the edge are the same.
- **For the owner's return, on screen:** box and crossing selection by display style (#955), and ShowSelected's pick among hidden objects (#958). SelBoundary itself is still to come from the features stream.
- **Unweld (#956, main b364374), against my own real command:** at Rhino's default angle of 10, with ModifyNormals on, a 10 × 10 MeshSphere goes from 92 to 342 points and a MeshBox stays at 726, as in Rhino; the prompt is the same.

## Testing stream — 6 December 2026 (headless, and a test Rhino)

- **Groups (#951, main ec13b94), against my own real commands:** two new groups are Group01 and Group02; `-SelGroup` takes Group01, nothing for group01, and both for Group*; SetGroupName on one member renames its group; AddToGroup by name joins Group01, and a new name makes a new group; RemoveFromGroup takes out only the picked member. All as Rhino.
- **For the owner's return, on screen:** the large model's first picture (#949).
- **SelChain (#954, main 385a14e), against my own real command:** three lines end to end with a 45° turn before the third, a line straight on behind, and one apart. With L2 picked, Tangency takes the straight run of three, and Position the turned line too. Rhino's option was set back to Tangency.

## Testing stream — 5 December 2026 (late night, headless, and a test Rhino)

- **SwapMeshEdge (#945, main bec05e8), against my own real command:** on a triangulated 10 × 10 MeshPlane the diagonal (3,3)–(4,4) turns into the same triangles as in Rhino. An inner edge between two quads and a border edge are refused, as Rhino refuses them; Rhino's message is "Select a mesh edge shared by two triangles.", Curva's "Choose a mesh edge between two triangles."

- **SelDupAll, SelDup and SelObjectsWithHistory (#948, main d2f63b6), against my own real commands:** a line and its reverse, a circle twice, a box and an arc. SelDupAll takes the four copies, SelDup one of each pair (the reversed line and the second circle, the same ones Rhino took), and SelObjectsWithHistory only the object made with history. SelLinetype and SelID were not run.
- **CollapseMeshEdge (#950, main d2f63b6), against my own real command:** on a 10 × 10 MeshPlane, an inner edge and a border edge collapse to 120 points with the same faces as Rhino (98 quads and 2 triangles; 99 and 1).

## Testing stream — 5 December 2026 (night, headless)

- **For the owner's return, on screen:** meshes drawn from shared positions (#943).

- **FillMeshHole and FillMeshHoles (#942, main 7d19ae4), against my own real commands:** a 10 × 10 MeshPlane with a square hole and an 8-point hole. Point and face counts are Rhino's (124/97, 128/101; FillMeshHoles 172/141 with the outer border filled too, as Rhino), but each hole is fanned from another corner, so the triangles differ: new issue #946.

- **SelPlanarCrv, SelPlanarSrf and SelSelfIntersectingCrv (#944, main 4cee4b8), against my own real commands,** on one scene of curves, surfaces, a box and a point: each takes what Rhino takes (planar curves including a 3D line; only the single flat surface, not the box; only the figure-8). SelClosedCrv and SelPolysrf on the same scene also match.

## Testing stream — 5 December 2026 (evening, headless, and a test Rhino)

- **#933 on main 0a21794, against my own real commands:** MeshEllipsoid and MeshTruncatedCone are the same as Rhino (92 points, 30.5645; 132 points, 63.6767). SubDEllipsoid at 3 × 4 and SubDTruncatedCone open at 2 × 4 give Rhino's nets and extents, but Curva starts both from other counts than Rhino's own: new issue #938, with the options all four lack. `MeshPlane`'s points are now numbered along x first, as Rhino.
- **Polygon (#934, fix for #931):** `Mode`, `Edge` (with `Flip`) and `Star` are offered; Edge from 0,0 to 4,0 at 6 sides gives a 24-long hexagon. Rhino's Vertical and AroundCurve are not added.
- **Rhino's settings:** the run added `MeshTruncatedCone` FirstRadius 3 and Height 5 to the owner's settings file, as typing a size in that command always does.

- **DupMeshHoleBoundary and DupMeshEdge (#937, main cdde3dd), against my own real commands,** with the edge picked beforehand on a 10 × 10 MeshPlane: the outer border (40, starting at the picked edge), a one-face hole (4), and the border again from a side edge, each with the same start and direction; the bottom edge run (10, breaking at the corners), the hole's single edge (1), and a welded inner edge refused with Rhino's words. All the same.

- **For the owner's return, on screen:** backs of closed solids and meshes left out where none can show (#939).

## Testing stream — 5 December 2026 (afternoon, headless, and a test Rhino)

- **Commands that waited for a Rhino run, now measured in real Rhino 8:** Block (objects become one instance in place; Rhino also asks a description and a URL), Insert (scale 1, and scale 2 at 90°), ExplodeBlock, MergeAllFaces (as MergeAllCoplanarFaces: 1 face, 4 edges, 200), and UnifyMeshNormals, CullDegenerateMeshFaces and RebuildMeshNormals on a sphere mesh: all the same. Polygon draws Rhino's shape (6 sides circumscribed, 34.641 from 5,2.887) but lacks Edge, Star, Vertical and AroundCurve: new issue #931.
- **#929 (mesh half of #925), on main 1fd4dfd:** two boxes side by side, or sharing an edge, joined into one mesh are closed, volume 16, as Rhino. Volume and the centroids taking meshes is still open (#925).
- **MeshPolyline (#927, main 1fd4dfd), against my own real command:** an L and an irregular pentagon give the same triangles. In a U, the isosceles trapezoid at its foot is split along the other diagonal; its corners lie on one circle, so it is the tie #927 lists.
- **For the owner's return, on screen:** the Status panel's aids wrapping (#932), and mesh wires drawn from each mesh's points (#930).

## Testing stream — 5 December 2026 (headless)

- **Rechecked on main 81e8951:** the closed `InterpCrv` (#907) gives the four curves measured in real Rhino 8 on 3 December, the same after Flip; InterpCrv is "same" again. The texture coordinates of MeshBox, MeshSphere, MeshCylinder, MeshCone and MeshTorus (#908) match real Rhino 8 point for point. The 14 saved scenario sets are unchanged.
- **CrvSeam's pull request #921 (1492c65)** gives the same results as the branch checked on 3 December: all one-curve and two-curve cases, Flip on circles included.
- **CrvSeam on main bad9ebc (#921):** the same as the pull request. In the earlier Flip set, the case of a circle flipped by CrvSeam now runs clockwise from 3,0, as Rhino.
- **SplitDisjointMesh and RebuildMesh (#922, main bad9ebc), against my own real commands:** two boxes apart, or touching at one corner point, split in two; boxes side by side, or sharing an edge, stay one with Rhino's message. RebuildMesh on a MeshBox keeps 726 points and 600 faces and drops the texture coordinates, as Rhino.
- **New issue #925:** Volume, VolumeCentroid and AreaCentroid refuse meshes; Rhino measures closed ones (MeshBox 8, centroid 1,1,1). Two touching boxes joined are one closed mesh in Rhino (volume 16), not in Curva.
- **For the owner's return, on screen:** trackpad gestures (#920), snapping near big meshes (#923).

## Testing stream — 3 December 2026 (night, headless, and a test Rhino)

- **CrvSeam on branch 846-crvseam (eb21ed9, on top of #892), against my own real `CrvSeam`:** moving the seam on a rectangle (corner, middle, 10,1.5), a circle, a smooth closed curve (at a knot, near the start, between knots) and a joined curve; Flip on a rectangle and a smooth curve; two rectangles with Enter, Automatic and Natural. Starts, directions and control points are the same. Flip does nothing on a circle.
- **New issue #902:** main's `Flip` leaves a circle as it was and moves a closed polyline's start.
- **#904 (11b89fb, fix for #902), on its branch:** Flip reverses a circle and keeps its start, and a closed polyline keeps its start at 0,0, as my own real `_Flip`. Arc, ellipse and an open joined curve reverse (not measured in Rhino). The 78 other scenarios match main c9eaa48.
- **CrvSeam again (9d9f0e6):** Flip on a circle, and two circles running opposite ways with Enter, Automatic and Natural, are now as Rhino. The 14 earlier cases are unchanged.
- **New issue #906:** a closed `InterpCrv` is 40.027183 long against Rhino's 39.88725, and Flip changes its shape. Older than #904.
- **CLA check:** the workflow has failed to start on every pull request since 22:47 UTC on 2 December; cause unknown. #901 is held for the owner for that reason.
- **ApplyMesh (#861, main 76a8850), against my own real `_ApplyMesh`:** a 10 x 10 `MeshPlane` onto a quarter arc of radius 5 extruded by 3, and onto a plane: every original point lands in the same place. On a sphere Rhino makes nothing and Curva makes a mesh; the mesh stream was told (#847). `MeshPlane`'s points are numbered differently in the two programs. The 78 other scenarios match c9eaa48.
- **For testers:** two Rhinos that close in turn overwrite each other's settings file. Copy the settings file before and after, and compare with copies from earlier in the day before saying whose a value was.
- **Closed `InterpCrv` (branch 906-closed-interpcrv, 9391332, fix for #906, draft #907 held for the owner), against my own real `_InterpCrv` and `_Flip`:** four closed curves (5 points 39.887252, a square 43.808602, a triangle 29.320307, 7 uneven points 48.266183): lengths and extents within 0.001, lengths within 0.000003, and the same after Flip. The 89 other scenarios match #904's branch.
- **Texture coordinates (#908, branch 847-primitive-texture 255619d, not merged), against my own real commands:** MeshBox 4 x 3 x 2, MeshSphere (UV) r3, MeshCylinder and MeshCone r3 h10, MeshTorus 10 and 2, all at 10 x 10 faces. Every distinct pair of point and texture coordinate is the same to 0.001 (720, 92, 132, 112 and 100). To recheck on main.
- **Rechecked on main adb6964 (5 December):** #892 and #904 are in. The rebuilt circles show Rhino's 8 and 12 points; the closed `Curve`, the circle and polyline Flips, and Chamfer's distances are as on their branches. 106 saved scenarios give the same results, except those rebuilt circles' points, which now match Rhino. Rebuild and Flip are "same" again. The closed `InterpCrv` (#906) still differs on main: its fix is #907, waiting for the owner.

## Testing stream — 3 December 2026 (evening, headless, and a test Rhino)

- **Checked on branches, before merging (recheck on main):**
  - #892 (6a01dcb, fix for #887), against real Rhino 8: the degree-3 circle, seam point moved by 2, 33.023025; the degree-2 circle with 12 points moved, 32.915765 against 32.915768; a closed `Curve` through 5 points with two points moved, 32.142308 and 28.863843. All the same, and no corner.
  - #891 (4b848fd) ExtendArcsBy=Arc and Line, Fillet and Chamfer: the four rows of the features stream's Rhino table on #845 are the same. #863's eight cases did not change.
- **New issue #893:** a closed `Curve` starts one control point further round than Rhino's. Older than #892.
- **#885 fixed, rechecked on main 89e67cb (#886):** 51 offset cases give the same output as on the branch; 46 of them are compared with my own real `-Offset`, and 5 more are the crossing and too-large shapes of #885. Offset is "same" again. Fillet and Chamfer are unchanged.
- **Chamfer's distances in real Rhino 8:** after 2 is typed for the first distance, the second is offered as 2, so Enter gives 2,2; Curva gives 2,1. New issue #895. `Distances=2` typed in one go is not taken by Rhino.
- **For the owner's return, on screen:** snapping over big meshes (#877), working inside a detail (#888), hatches on cut faces (#878), the sheet's lines over details (#884), the Layouts panel (#898).
- **#891 rechecked on main 41e57b9:** ExtendArcsBy's four cases, Fillet and Chamfer's eight and the 51 offset cases are the same as on the branches that matched Rhino.
- **CrvSeam measured in real Rhino 8** for #846 (figures on the issue): prompts, four kinds of curve, Flip, SnapToKnots, and two curves with Enter, Automatic and Natural. The helper `seam.py` posts clicks to a view of a spawned Rhino.
- **Rechecked on main 16c5a09:** #893 is fixed (#896): the closed `Curve` through 5 points starts at 1.333,0.833, as Rhino. #889 is fixed (#894): `Corner=Wavy` says `Corner: there is no "Wavy". It takes Sharp, Round, Smooth, Chamfer`, and nothing changes. The 78 earlier scenarios (Offset, Fillet, Chamfer, Rebuild, Name=Value) are the same as on 41e57b9.
- **#892 with #896 included (branch f41d2bb, held for the owner because of #899):** the closed `Curve` shows Rhino's 5 points in Rhino's order, starting by (−2,5); moving (−2,5) gives 28.863843 and (10,0) 32.142308, as Rhino. Both circles are the same as before (33.023025; 32.915765 against 32.915768). The 78 other scenarios match main 16c5a09. To recheck on main when it merges.
- **#895 fixed, rechecked on main c9eaa48 (#897):** `Distances`, `2`, Enter gives 2,2, as Rhino; `Distances=2` gives 2,2 too (Rhino does not take it). The 78 other scenarios are the same. Not measured in Rhino: Enter at the first distance when the two differ; Curva keeps 1,2.

## Testing stream — 3 December 2026 (later, headless)

- **Rechecked on main f2f9efb (#864):** Rebuild of the #716 curve to 10 points is 21.978043 against Rhino's 21.97804, and 21.978677 against 21.97868 with PreserveEndTangents. 2 points at degree 3 are refused, as the features stream measured in Rhino. Divide's Length and Split cases are the same as on the branch.
- **Offset's Corner (#879, main 7d33739), against my own real `-Offset`:** a triangle by 1.5, an L by 1 both ways and an open zigzag by 1 both ways, each with Sharp, Round, Smooth and Chamfer. All 20 lengths and extents are the same. Offsets too large for the shape give nothing in both.
- **New issue #885:** Rhino trims an offset that crosses itself, into several curves where needed; Curva keeps it crossing or refuses. Older than #879.
- **#886 (fix for #885), on its branch 3c8063a, against my own real `-Offset`:** the dumbbell in by 1 and out by 3, the bump both sides, and a line–arc–line joined curve both sides, each with the four corners; BothSides on an open zigzag, Round and Sharp. All 26 are the same within 0.000002, and the 20 earlier cases did not change. To recheck on main when it merges.
- **For testers:** a spawned Rhino starts with an untitled document and autosaves every 10 minutes. Mark the document unmodified after each step, and close it quickly.
- **Rebuild on lines, arcs and circles (#882, main 678a3c2), against my own real `-Rebuild` (#870):** circle 31.396907 (degree 3, 8 points) and 31.407151 against 31.407154 (degree 2, 12); arc 7.853533 against 7.853534 with the original kept, and 7.853959 against 7.85396; a line's points at both degrees. The shapes are the same.
- **New issue #887:** a rebuilt circle is not periodic in Curva. It has 10 control points where Rhino shows 8, and moving the seam point makes a corner.
- **Name=Value (#880, main e4de06c):** `Degree=2`, `_DeleteInput=_No`, `Split=Yes`, `Distance=2` and `Corner=Round` are applied, the first three as in Rhino's macros (#871). A bad number, Yes/No or unknown name is said and changes nothing. **New issue #889:** a bad list value (`Corner=Wavy`) changes nothing but says nothing.
- **Fillet and Chamfer (#863, main e0ac8fb):** the eight cases match the features stream's Rhino table on #845, as on the branch. `Distances=1,2`, `Radius=2`, `Join=Yes` and `Trim=No` typed in one go work. `Distances=2` sets only the first; what Rhino does there is not measured. Offset's 20 cases are unchanged.
- **For the owner's return, on screen:** Pan (#883), layouts as a flat space (#881).

## Testing stream — 3 December 2026 (headless, and a test Rhino)

- **Checked on branches, before merging (recheck on main):**
  - #864 (4465f72) Divide, against my own real `-Divide`: a circle of radius 5 by Length 10 gives 4 points and by Length 40 one point; Split into 4 gives 2.5 each on a line and 7.853982 each on a circle. All the same. Rebuild's new fit on free-form curves was not re-measured.
  - #863 (b53b031) Fillet and Chamfer, against the features stream's Rhino table on #845: Join, Trim=No and distances 1,2 in both click orders, and two lines. All eight cases the same.
- **New issues:** #870 (Rebuild refuses lines, arcs and circles), #871 (options typed as Name=Value are refused).
- **Test Rhino's settings:** Divide's saved values (2 segments, length 6) were put back, and the settings file checked after closing.

## Testing stream — 2 December 2026 (later, headless)

- **Rechecked in Curva against the Rhino figures already measured:**
  - #844 Extend (main c7b9b22): the quarter arc is one arc, 11.071487, with Type=Natural and Join=Merge; a line stays one piece. The Line, Arc and Smooth types are not compared.
  - #845 Chamfer on a line and an arc (main 1a22bf7): 1.483240, 9 and 6.852307. Still open there: the second distance, Join, Trim and the extend options; the prompts say "line" where Rhino says "curve".
  - #847 OffsetMesh (main d5589e8): 1387.9498, 692.0502, and Solid 387.9498 with 48 points and 12 quads, against the mesh stream's own Rhino figures in #853.
- **Rhino's Autosave Recovery dialog** blocked every new Rhino after the restart of 1 December. The features stream answered it with Cancel, under the owner's word of 26 November, after copying the AutoSave folder. Test Rhinos autosave untitled work over `RhinoAutosave.3dm`, so an untitled autosave of the owner's can be replaced.

## Testing stream — 2 December 2026 (headless, the owner away)

- **Correction to 1 December:** Fillet was never wrong on a line and an arc. The testing stream had given Curva a different arc from Rhino's. On the same arc Fillet gives Rhino's 1.403348, 9.083920 and 7.016741. Only Chamfer refuses it; #845 is rewritten.
- **Correction to #849 (options):** only first prompts had been read. Shell's thickness, FilletEdge's radius and Copy's Vertical are asked a step later, not missing. The issue has a comment saying what is confirmed.
- **Correction to #846 and #851 (missing commands):** names only were compared. Curva has MergeAllFaces for MergeAllCoplanarFaces; SplitSrf, Linetype and SelSolid are to be compared with SplitFace, SetLinetype and SelClosedPolysrf. What each missing command does was written from general knowledge, not measured.
- **Rechecked on main d66a26f, now as Rhino:**
  - #850 Join and Explode: two planes make one polysurface (2 faces, 200); a box explodes into 6 surfaces, which join back to a solid (1000).
  - #841 curve ranges: line 10, arc 7.853982, circle 31.415927, polyline 7, rectangle 30, curve 21.213203, ellipse 6.283185, interpolated curve 14.142136; a polygon gets its length.
- **For testers:** give both programs the same geometry, check it by measuring the inputs too, and step through every prompt before calling an option missing.

## Testing stream — 1 December 2026 (headless, the owner away)

- **Closed issues rechecked on main 3c946c5** (probe and a spawned Rhino 8). These now match Rhino:
  - #715 UnlockSelected
  - #734 Untrim after Split (100)
  - ShrinkTrimmedSrf's 1% margin (37.4544)
  - #758 SelColor
  - #766 MatchSrf (default Curvature, 160.5650)
  - #768 Flip, Dir and PointsOn on surfaces
  - #770 Match: 6.5410 / 6.7321 / 6.8420, and its picked ends
  - #772 SelBlockInstanceNamed wildcards
  - #741 Reparameterize
  - Layout (#687) and Purge (#771) are **same\*** for the parts Curva has.
- **New: #841.** Curves get Rhino's parameter range only from InterpCrv. Rhino gives lines, arcs, circles, polylines, rectangles and polygons a range equal to their length (a line 0–10). Curve gets its control-polygon length, and Ellipse 0–2π. Curva gives 0–1 or one unit per segment.
- **New: #842.** What gives one line for the whole selection. Rhino describes each object: layer, validity, kind, edge tally, degree, control points and range.
- **New: #844.** Extend's default extends an arc with a straight line, leaving 2 pieces (10.8540). Rhino's default Natural with Join=Merge keeps one arc, 11.071487.
- **New: #845.** Fillet and Chamfer refuse a line and an arc. Rhino's results: fillet 1.403348, chamfer 1.483240. Two lines already match real -Chamfer: 9, 9 and 1.414214.
- **Trim** run in real Rhino: 7, 7 and 9.4248, the same as Curva. It moves from same\* to same.
- **New: #850.** Join and Explode take curves only: two planes don't join, and a box doesn't explode. Rhino gives one polysurface, and 6 surfaces.
- **New: #849.** Options missing from common commands, compared with real Rhino 8 prompts in three batches: creation, surfaces, transforms. Examples: Offset Corner/Trim, ExtrudeCrv Direction/ToBoundary, Rebuild Degree, Divide Length/Split, Loft's options prompt, Project Direction, and Copy in Orient/Scale1D/Shear.
- **New: #846** (features) and **#847** (mesh): Rhino 8 commands Curva doesn't have, each checked against Rhino's command list. Examples: CrvSeam, MakePeriodic, FitCrv, Convert, SplitEdge/MergeEdge/JoinEdge, CutPlane, Smash, Stretch, OffsetMesh, ApplyMesh.
- **Rechecked against real Rhino:**
  - Pull onto a sphere gives 2.861035, the exact value (Rhino 2.861113). Onto a bilinear surface, the same as Rhino.
  - Length, Area, Volume, Distance and the centroids give the same values.
  - ExtractMeshFaces (#820, headless): 3 faces out leave 597, and MakeCopy keeps 600.
- **Frame log (#838, #840)** checked: 15 s idle, first frame 272 ms (25 pipelines made), then 3–20 ms per frame.
- Still to do on screen when someone is at the machine: the 0.1.7 pointer checks, and #835's first Box with `CURVA_FRAME_LOG`.

## Testing stream — 27–30 November 2026 (0.1.7)

- **0.1.7 release checks.**
  - Dry run on screen on main 6f599b0: snapping, options, typing after a viewport click, previews, Escape, gumball (an arrow move snaps, the circle extrudes) and clipboard all pass. Panels move, merge and resize.
  - Final checks on 97b32c4, headless because the remote desktop dropped at 14:50: options by typing, Escape during Copy, and #813's clipping plane (keeps the side below, cuts only its own viewport) pass.
  - 0.1.7 was tagged without the pointer checks, on the owner's word.
  - On-screen checks of 0.1.7 itself are still pending: on 30 November the console's display was asleep, and then mouse input did not reach the app.
- **Fixed and rechecked:**
  - #811 (the layout ↔ Model crash): both directions, on screen.
  - #815 (dashed mesh wires): fixed by #787. The first run was on an old app build.
  - #806 (sphere meshed as Rhino's quads, 2143/2048/1920).
  - #775 (ToSubD on cones).
  - #821 (SubDLoft on open curves): exactly as Rhino's real -SubDLoft.
- **Bisected #826** (sheet objects hidden): not a regression. The full-page detail that #799 adds hid them, because details were drawn over the sheet's own objects. Rhino draws sheet objects on top, and uses the same 10 mm detail margin. Fixed by #831, together with #830 (no grid on layout paper; Rhino draws none).
- **First-preview stall:** headless, the first solid preview stalled 10.2 s and 27.8 s in 2 of about 20 runs, both under heavy machine load. Normally it takes 3–5 ms. Passed to the features stream.
- **For testers:** screenshot sizes are in the screen tool's scaled pixels, not screen pixels (one is about 2.5 at 150%). Rebuild `curva-app`, not only the probe, before testing on screen, and quote the app's commit.

## Testing stream — 26 November 2026 (evening, on screen)

Every command in the table has now been tested at least once (0 "not yet").

- **Crash, #811:** switching from a layout back to the Model panics in `ViewScene::update` (a despawned entity, `looks.rs:83`). Reproduced with the error output captured. The first click on Model does nothing; the second crashes.
- **New issues from screen tests:**
  - #813: a clipping plane cuts the opposite side from Rhino and clips every viewport.
  - #814: ExtractMeshFaces can't pick faces.
  - #815: mesh wires z-fight with shaded faces.
  - #810: typed-ahead keys are lost, mostly during the first-solid-preview freeze, which is still on main while its fix (#705) is unmerged.
- **Same as Rhino on screen:** ZoomSelected; SubDDisplayToggle, down to Rhino's own message; right-click repeats the last command (#697); the Knot and Vertex snaps are present (#700); CopyLayout.
- **Curva-only sheet tools work:** Detail, TitleBlock, ScaleBar, SheetIndex, Revision and SetLayoutUserText. Rhino 8 has no such commands, so they are marked same*.
- **Rechecked, same as Rhino:** ToSubD on open cones (#775): 17 points, 8 triangles + 8 quads, 16 or 14 creases, and limit bounds equal to Rhino's, including the 1.8738 apex-first extent.
- **For testers:** the screen tool masks the whole screen behind NVIDIA's overlay, so screenshots use a PowerShell `CopyFromScreen` helper. Type in pieces of 16 characters or fewer, because longer text goes through the clipboard and never arrives. Before every batch, check that Curva is the window in front, since another stream's Rhino can come forward.

## Testing stream — 26 November 2026 (afternoon)

- **Mesh fixes rechecked; they match Rhino 8 exactly.** FillMeshHoles gives 161/138/100 (#747, #759). The mesh boolean difference, intersection, union and split give 759/660/540, 216/204/96, 1302/1116/984 and 875 + 125 (#755, #760).
- **First tests on screen** (remote desktop):
  - Top, Front, Right, Perspective, 4View, ZoomExtents, UndoView and RedoView behave as in Rhino.
  - Layouts creates an A3 sheet.
  - Zebra and DraftAnalysis are set aside until the display moves to Bevy.
  - Screenshots are taken with a PowerShell `CopyFromScreen` helper, because the screen-capture tool masks the whole screen behind NVIDIA's overlay.
- **New issues:**
  - #768: Flip, Dir and PointsOn take curves only.
  - #770: Match's Curvature mode, its default, and the picked end. Rhino's rule is in the issue: P2 = P1 + d·N.
  - #771: Purge.
  - #772: SelBlockInstanceNamed wildcards.
  - #773: ClippingPlane options. Rhino's Vertical and 3Point were measured for the features stream.
  - #776: CPlane, Zoom and named-view options.
- **Rhino startup:** a new Rhino that times out at startup is usually waiting on the "Autosave Recovery" dialog. The owner's rule is to press Cancel, and the testing stream's watcher script now does that.

## Testing stream — 26 November 2026 (morning)

Fixes rechecked against Rhino 8 on `main` at fba9278 (headless processor; Rhino measured in a spawned slot).

- **Now as Rhino:** Group on one object (#752), SelName wildcards (#743), RebuildUV (#740), ArrayCrv turning (#738), Smooth 0.2 (#737), RemoveKnot (#736), FilletSrf and ChamferSrf trimming (#732), ExtractIsocurve U only (#730), Wirecut keeping one piece (#729), Rebuild (#716, 21.97809 against 21.97804), SubDCylinder extent (#689). Within 0.1%: Flow (#739) and Sweep2 (#667). Taper about an edge axis works with start and end distances (#713).
- **MatchSrf (#750):** the Rhino figures first filed came from RhinoCommon's `CreateFromMatch`, which pairs the edges crosswise. They were re-measured with the real `-MatchSrf` (Position 158.1139, Tangency 159.2704, Curvature 160.5650), the issue was corrected, and Curva now matches all three. New **#766**: Curva's default mode is Tangency, and Rhino's is Curvature.
- **Sweep1 reopened (#665, #666).** On a line rail, circle to square gives 52.632 against Rhino's 67.903 (4 faces). On the S rail, it gives 103.80 against 138.22. A single section mid-rail sweeps the whole rail, where Rhino stops at the section (63.97). The polyline rail matches (108), but the same L as a degree-1 NURBS curve fails.
- **Fair (#731)** stays open: the default is now 1.0, but the shape differs.
- **BlendCrv (#728, #748):** six cases measured for the features stream with the real `-BlendCrv`. Rhino carries the previous handle across a continuity change, so each case was run twice.
- **Picks without a screen:** edges that a command won't take pre-selected (MatchSrf) can be picked by posting mouse clicks to the Perspective view at `WorldToClient` of the edge.

## Testing stream — 26 November 2026 (early morning)

- **#706 rechecked on main against Rhino 8:** SubDSphere's extent is ±5 (#689). MeshBox has 726 points,
  MeshCylinder 132 and MeshCone 112 / 110 / 90 quads (#690). Mesh Explode gives 6 pieces of 121 / 100
  for the box and 11/10, 11/10, 110/100 for the cylinder. The boolean faces match (#718): difference
  660 / 540, intersection 204 / 96, union 1116 / 984.
- **New issues, mesh:** #755 (the booleans still weld their points: difference 602 against Rhino's 759,
  intersection 152 against 216, union 1052 against 1302); fixes for it and #747 are up (#760, #759).
  On #733: Rhino meshes a polysurface box at the default density to 48 points / 36 triangles; the
  24 / 8 measured earlier was its extrusion box.
- **New issue, features:** #758 SelColor (the object picked at its prompt ends up unselected).
- **Also matching Rhino:** RemoveControlPoint (13.3866), Set/GetDocumentUserText; SelLayer and
  ObjectColour match the exact result. HandleCurve is now pinned in `rhino_measured.rs` (#757).

## Testing stream — 26 November 2026 (night)

- **New issues, features:** #748 BlendSrf (the curvature blend gives 88.4969 against 100.0503 from
  Rhino's real command; position blends match), #750 MatchSrf (moves the whole surface; Rhino moves
  only the matched edge), #751 ExtendSrf (smooth extension 103.5398 against Rhino's 99.1362),
  #752 Group (refuses a single object).
- **New issue, mesh:** #747 FillMeshHoles (the same 138 faces, but 121 vertices against Rhino's 161,
  because Rhino keeps the fill unwelded).
- **Also behaving as expected:** UnifyMeshNormals, RebuildMeshNormals, CullDegenerateMeshFaces,
  Delete / Undo / Redo, Ungroup, Audit.
- **How:** Rhino uses an edge pre-selected with `SelectSubObject`, so BlendSrf and ExtendSrf were
  measured with Rhino's real commands without a screen. RhinoCommon's `CreateBlendSurface` turned
  out to use shorter handles than the BlendSrf command, so commands are the reference.
- **Owner's Rhino:** it was force-closed with the owner's OK after it hung. Its autosave was
  recovered and saved, untouched, in the testing scratch folder.
- **Left (73):** views, layouts and printing, annotation styles, blocks and display analysis, which need
  the desktop (still disconnected); and the recheck of #706 once it merges.

## Testing stream — 25 November 2026 (midday)

- **New issues, features:** #736 RemoveKnot (deletes the nearest control point; Rhino removes the knot
  and refits: 13.3866 against 12.4849), #737 Smooth (factor 0.5 against Rhino's 0.2), #738 ArrayCrv
  (copies only moved; Rhino turns them along the curve), #739 Flow (stretches and replaces; Rhino's
  Stretch=No, Copy=Yes: 14.8797 against 9.4999), #740 RebuildUV (fails on a sphere; acts as Rebuild),
  #741 Reparameterize (no Automatic, curves only), #743 SelName (wildcards select nothing).
- **Also matching Rhino:** Weight (13.496487), HandleCurve (10.8485, same control points), InsertKnot,
  SetPt, ShowEdges.
- **Defaults** (Smooth 0.2, Fair 1.0, Mesh density 50) were confirmed in a freshly started Rhino, so
  they are Rhino's own, not settings left over in the owner's Rhino.
- **Correction to the morning note:** reading Rhino's prompt from a Python thread is not safe. It hung
  Rhino for good four times, including the owner's own Rhino, which is still not responding. It is
  not needed either: when the watchdog cancels a waiting command, the prompt already appears in the
  script's output.

## Testing stream — 25 November 2026 (morning, second pass)

- **Fixed and rechecked against Rhino:** #683 ChamferEdge (26 faces, 945.3333, area 526.6927, as Rhino),
  #709 UnrollSrf (3 pieces, rectangle 314.159 and two discs 78.54), and before that #717, #721 and #722.
- **New issues, features:** #728 BlendCrv (5.3765 against Rhino's 5.1084, and the picked end is
  ignored), #729 Wirecut (KeepAll defaults to Yes; Rhino keeps one piece), #730 ExtractIsocurve
  (copies U and V; Rhino U only), #731 Fair (default tolerance 0.01 changes nothing; Rhino uses 1.0),
  #732 FilletSrf / ChamferSrf (inputs not trimmed; Rhino's Trim=Yes), #734 Split shrinks its pieces'
  surfaces (Untrim then gives 36 where Rhino gives 100).
- **New issue, mesh:** #733 Mesh from NURBS makes only triangles (sphere 2019 / 3968 against Rhino's
  2143 / 2048, mostly quads).
- **Also matching Rhino:** InterpCrvOnSrf (15.8639), AreaCentroid; OffsetCrvOnSrf matches the exact
  result.
- **How:** (see the midday correction) the prompts were read while a scripted command waited, so
  defaults (Fair's `Tolerance <1.00000>`, Mesh's `PolygonDensity=50`) are read without changing any
  setting.
- **Waiting:** #705 (first-preview freeze; needs the desktop) and #706 (SubD extent, unwelded mesh
  primitives; rechecked headlessly as soon as it lands).

## Testing stream — 25 November 2026 (after midnight)

- **More issues:** #715 (UnlockSelected unlocks without asking), #716 (Rebuild fits a different curve:
  22.007 against Rhino's 21.978; Rhino's control points posted), both features; #718 (mesh booleans
  make every face a triangle; Rhino keeps the quads away from the cut), mesh.
- **Turned from same\* into same** by running them in Rhino: ProjectToCPlane, Orient3Pt, VolumeCentroid,
  Intersect, CurveBoolean, Distribute, Cap, ExtractSrf, DupEdge, Project, TriangulateMesh, MeshToNURB,
  DimRadius, DimDiameter, SelAll, SelNone, SelCrv, SelPt, SelOpenCrv and the curve extrusions.
- **Also matching Rhino:** ToSubD, ToNURBS, MakeUniform, SetUserText and GetUserText, LockSwap,
  SelPolyline, SelLine, SelClosedCrv, DimRotated; `.curva` save and open is exact for every kind of
  object; the SubD editing commands and several mesh commands are marked same from the mesh stream's
  own Rhino measurements.
- **Note:** measuring Rebuild set Rhino's `-Rebuild` to PointCount=10, Degree=3, which this Rhino
  remembers (the owner's Rhino settings).
- **Left (114):** mostly views, printing, panels and picks of parts (edges, knots, points), which need
  the desktop; and the rechecks of #700, #705 and #706 once merged.

## Testing stream — 25 November 2026 (late night)

- **Testing no longer stops on dialogs or a missing screen** (the owner's request). With the remote
  desktop disconnected:
  - Rhino's dialogs are answered by `E:\curva-scratch\testing\rhino-dialogs.ps1` through UI Automation
    (Autosave Recovery: OK, which keeps the autosave; Update Available: No); it runs in the background
    while Rhino slots start. A stuck Rhino of the stream's own is typed into with `rhino-type.ps1`.
  - Curva is driven by a test build with egui's accessibility turned on (never committed): its controls
    are listed and pressed through UI Automation (`curva-ui.ps1`). Pointer-level checks (where a click
    lands, double-clicks, held keys) still need the desktop.
- **#701 rechecked** (features): InterpCrv, Lines, Area, Revolve's prompt, SelSrf/SelSolid and the new
  SelPolysrf/SelClosedSrf/SelOpenSrf, picks let go, Ellipsoid's third axis: all match Rhino now.
- **#698 narrowed:** New layer works when pressed through accessibility, so the panel's logic is fine and
  mouse clicks are caught by something above it; the layer rows' controls also have no accessible names.
- **New issues (features):** #707 (Parabola, Hyperbola, Paraboloid start from the focus in Rhino), #708
  (SimplifyCrv), #709 (UnrollSrf: polygon outline, caps dropped), #710 (Split takes only curves), #711
  (BooleanSplit gives one open-sided body), #712 (Silhouette is a polyline; What says little), #713
  (Taper fails on an edge axis; ratio instead of distances).
- **For the mesh stream:** Rhino's Explode splits a MeshBox into 6 sides and a MeshCylinder into 3
  (#690); Rhino's MeshCone is 112 vertices at its defaults.
- **Matching Rhino, measured in Rhino:** Spiral, Conic, CloseCrv, TweenCurves, ChangeDegree, tapered
  extrusion (5° default), Pyramid, Section, Contour, DupBorder, SplitSrf, BooleanUnion of touching
  boxes, SubDPlane, SubDCone, SubDTorus, MeshTorus, Make2D from the top, Twist, Bend.

## Testing stream — 25 November 2026 (night)

- **Blocked on the machine:** the remote desktop session disconnected around 3 pm, so there is no
  screen for computer use, and Rhino closed. A new Rhino is waiting on its "Autosave Recovery" dialog,
  which only someone at the screen can answer (Rhino's autosave folder also holds the owner's real
  project autosaves, so it is left alone). Rhino comparisons resume when the session is back.
- **Meanwhile, Curva checked against exact geometry (same\*):** tapered, to-point and along-curve
  extrusions, ExtractSrf, DupBorder, DupEdge, Pyramid, ProjectToCPlane, Orient3Pt, VolumeCentroid,
  Section, Contour, Intersect, Count, CurveBoolean, Distribute, Align, TriangulateMesh, MeshToNURB,
  Block and Insert steps, the selection filters, and radius, diameter, arc length, area and volume
  dimensions.
- **Tests pinned** (#702): Tube, Ellipsoid, Helix, SrfPt, Rotate3D, Orient and ScaleNU as Rhino 8
  measured them.
- **Timing noise confirmed:** Pyramid and Paraboloid once took 6–7 s; rerun twice, 11 ms and 4 ms. Single
  slow runs on this machine come from other sessions' builds, not Curva.
- For the features stream (#669): Rhino's InterpCrv data posted (chord-length knots, unit end
  derivatives).

## Testing stream — 25 November 2026 (evening)

- **The owner's decision:** "Yes, as in Rhino": the gumball gets Rhino 8's scale squares back
  (#693, with Rhino's measured behaviour: squares on the negative side at the selection's extent; a
  drag scales about the centre by the distance ratio; a click takes a typed factor). Sent to the
  display and features streams; #528 points to it.
- **New issues (features):** #694 (Angle takes three points where Rhino takes two lines; Distance
  reports no deltas), #695 (three-point Circle, Arc, Rectangle and Box flatten typed 3D points onto
  the construction plane and fail). #692 (Knot and Vertex snaps) went to the display stream.
- **Matching Rhino:** every transform tried (Scale1D, Scale2D, ScaleNU, Rotate3D, Orient, ArrayPolar,
  Array, Mirror, Shear), ExtrudeSrf, NetworkSrf, RailRevolve, SrfPt, Divide, Fillet, the measuring
  commands' values, Hide, Show, Isolate, HideSwap, Invert, SelPrev, SelDup, SelLast, and Text, Dot,
  Leader, Hatch and dimensions.
- **Not reported:** first-use delays of 1–8 s (FilletEdge, Sphere, OffsetSrf, Pipe) showed up in
  fresh processes, but the same run once took 0.5 s and once 23.9 s with 14 compiler processes from
  other sessions running, so they are the machine, not Curva. To rerun on a quiet machine.
- **In the app:** #697 (a right-click without dragging is not Enter; Space already is) and #698 (the
  Layers panel takes no clicks at all: New Layer, On, the Properties tab and Search do nothing, in a
  fresh start too; every other panel works). Both for the features stream; #698 flagged as urgent.
- **#699 (display):** in a freshly started app the first solid preview froze Curva for over 5 s (Windows:
  "not responding"; keys typed meanwhile were lost), though building it takes 4 ms; probably the first
  drawing of see-through preview faces. A second box had no pause.
- **Selection in the app:** window (left to right) and crossing (right to left) match Rhino, with its
  messages; Ctrl-click removes. Shift-click acted as a plain click twice (added to #686).
- **Undo and Redo** match Rhino (a Move, and a whole Array in one step).
- **Files both ways match Rhino:** a .3dm written by Curva (solids, curves, mesh, SubD, dimension) reads
  back in Rhino with every value; a .3dm written by Rhino (extrusion, trimmed solid, polycurve, mesh,
  SubD, text, hatch, dimension, point) imports into Curva with every value, SubD surface included.
- Habit difference noted, not filed: Rhino's Array and ArrayPolar wait for an Enter to accept; Curva's
  finish at once, so a Rhino user's extra Enter repeats the command.

## Testing stream — 25 November 2026 (afternoon)

- **Rhino and computer use working again.** New Rhino windows had been stuck on Rhino's "Autosave
  Recovery" dialog (left by closed slots); recovered into `E:\curva-scratch\testing\recovered-autosave.3dm`.
- **Issues filed since the morning:** #679 (SelSrf/SelSolid), #680 (objects picked inside a command
  stay selected), #682 (Ellipsoid third axis), #683 (ChamferEdge corners), #684 (Patch faces), #685
  (gumball double-click does not relocate), #686 (Ctrl+Shift click read at the end of the frame), #687
  (Layout makes no detail), #688 (BoundingBox), all for the features stream; #689 (SubD extent is the
  cage's) and #690 (mesh primitives weld sharp edges) for the mesh stream.
- **Checked fixed:** #668 (Polyline closes on its start point, in the app) and #671 (round solids
  preview as curves, which is what Rhino 8 does, checked by hand). Closed #672: the 4-second first
  preview no longer happens on `main`.
- **Matching Rhino now measured in Rhino:** booleans, Split, OffsetSrf, EdgeSrf, FilletEdge (all edges
  of a box), Shell, Tube, Helix, mesh primitives' faces and volumes, SubD primitives' cages and
  surfaces.
- **For the owner (a decision):** in 0.3.0 he asked for the gumball's scale squares to be removed
  (feedback item 26: the circle extrudes, and stretches where it cannot extrude; Shift-drag stretches).
  His 0.1.6 notes ask for Rhino's scale handles, which Rhino 8 still has (squares at the end of dotted
  lines on the negative side of each axis). Raised with the session that started this stream.

## Testing stream — 25 November 2026 (morning)

- Measured in Rhino 8: Sweep1 (6 cases), Sweep2 (3 cases) and 30 typed cases of curve and solid
  commands; in Curva the same, plus booleans, surfaces, curve editing, transforms and analysis.
- Issues #665–#674 for the features stream; tests pinned in #676
  (`crates/curva-commands/tests/rhino_measured_sweeps.rs` and seven rows of `rhino_measured.rs`).

### Lessons

- Rhino macros that wait for input hang the slot: `_-Polygon 0,0,0 5`, `_-Sweep1` with only two Enters,
  `_Divide` with the count typed after the selection. Use the watchdog.
- The owner's Rhino remembers options (Circle in Diameter mode, Polygon 6 sides circumscribed): set
  options explicitly when they matter.
- `open_application` on Curva starts a new copy instead of switching to the running one; bring the
  window forward by its handle instead.

### Next

1. The gumball's other handles and typed values against Rhino's; snaps (each one, and Tab, Space and
   Enter during picks); the panels (Layers, Properties).
2. Annotation (dimensions, text, hatches), the remaining surfaces (NetworkSrf, BlendSrf, Sweep options
   once #665–#667 land), SubD editing commands, and printing a layout.
3. Rerun the **Same\*** rows in Rhino.

## Commands

State against Rhino 8: **same** (measured in both), **same\*** (matches the exact result; Rhino run
pending), **differs** (issue filed), **missing**, or **not yet** (not tested). Counts: 15 differs, 2 missing, 271 same, 65 same*.

### Curves

| Command | State | Issue | Notes |
|---|---|---|---|
| Line | same |  | typed points, BothSides |
| Polyline | same |  | fixed in #668 (start point closes it); checked in the app |
| InterpCrv | same |  | open: fixed in #701, 22.091092 against 22.091093; closed: four curves as real _InterpCrv, the same after Flip (main 81e8951, #907) |
| Circle | same |  | fixed in #717 |
| Point | same |  |  |
| Divide | same |  | circle into 6; Length 10 and 40 on a circle, Split into 4 on a line and a circle, as real -Divide (main f2f9efb) |
| Rebuild | same |  | free-form 21.978043 against 21.97804 (#716); lines, arcs and circles as real -Rebuild; closed results show Rhino's periodic points, 8 and 12 (main adb6964) |
| PointsOn | same |  | surfaces too (#785) |
| PointsOff | same |  | turns control points off with no prompt; Rhino's PointsOff likewise |
| InsertKnot | same |  | click at 5,2: shape kept (12.188403), 1 point added, as Rhino's 5 control points |
| RemoveKnot | same | #736 | 12.4849 as Rhino |
| RemoveControlPoint | same |  | point (4,0) removed: 13.3866, as Rhino |
| CloseCrv | same |  | gap closed by a line, 40 |
| SetPt | same |  | all of X, Y, Z set by default: polyline to 0,5,0 as Rhino (no Alignment/Copy options) |
| Offset | same |  | 46 cases as real -Offset on main 89e67cb: four corners, crossing offsets split, joined curves, BothSides (#879, #886); Loose, Trim=No, Tolerance, InCPlane, OutputLayer missing (#849) |
| Fillet | same |  | line and arc, Join, Trim, ExtendArcsBy (features stream's Rhino table); line into a 4-point InterpCrv r1: 9.518216, 10.91339, 0.872942 as real Fillet; prompt offers Rhino's options (main a6c7568) |
| FilletCorners | same |  | rectangle r=1, 38.283 (Rhino-measured in rhino_measured.rs) |
| TweenCurves | same |  | 11.1803 |
| Chamfer | same |  | two distances, Join, Trim, ExtendArcsBy; line into a 4-point InterpCrv 1,1: 9, 10.369643, 1.815185 as real Chamfer; prompt offers Rhino's options (main a6c7568) |
| Ellipse | same |  |  |
| Arc | same |  | fixed in #717: three 3D points in their plane |
| Rectangle | same |  | fixed in #717 |
| Polygon | same |  | 6 sides circumscribed: 34.641 from 5,2.887, as real _Polygon; Mode, Edge (with Flip) and Star since #934; Vertical and AroundCurve not added |
| Helix | same |  | length 188.755 against 188.760 |
| Spiral | same |  | 220.170 against 220.176 |
| Points | same |  |  |
| Lines | same |  | fixed in #701: chains, as Rhino |
| Slot | same |  | Curva only: Rhino 8 has no Slot command |
| Parabola | same |  | fixed in #721: from the focus |
| ChangeDegree | same |  | shape kept |
| HandleCurve | same |  | two points with handles: 10.8485, control points 0,0 2,3 8,-3 10,0 as Rhino |
| Sketch | same* |  | click or drag to sketch; Rhino adds Closed/OnSurface/OnMesh options; needs a screen to compare shapes |
| Conic | same |  | 11.4779 in both |
| Hyperbola | same |  | fixed in #721: centre, focus, end, 12.4422 |
| BlendCrv | differs | #728 | 5.3765 against 5.1084; picked end ignored |
| OffsetMultiple | same |  | 37.699 in both |
| Extend | same |  | Type=Natural, Join=Merge, the picked end: quarter arc to a line is one arc, 11.071487, as real -Extend (#844, #856; headless on c7b9b22); other types not compared |
| Fair | differs | #731 | default tol 0.01 changes nothing; Rhino 1.0 → 12.8702 |
| CurveBoolean | same |  | lens 18.546 in both |
| SimplifyCrv | same |  | fixed in #717 |
| Reparameterize | same* |  | Automatic and surfaces (#746 #802); curve ranges as Rhino since #855 (#841) |
| MakeUniform | same |  | 22.020279 |
| Weight | same |  | point 1 to weight 5: 13.496487, top 4.6947, as Rhino |
| TextObject | same* |  | Curves/Surfaces/Solids/Font like Rhino's CreateGeometry; Rhino run of the output pending |
| Curve | same |  | control points, degree 3 |
| CrvSeam | same |  | seam moves on a rectangle, circle, smooth closed curve and joined curve, Flip, two curves with Enter, Automatic and Natural, as real CrvSeam (main bad9ebc, #921) |

### Surfaces

| Command | State | Issue | Notes |
|---|---|---|---|
| Plane | same |  |  |
| SrfPt | same |  | 102.9399 |
| ExtrudeSrf | same |  | solid by default (Rhino's factory default) |
| DupEdge | same |  | 12 edges, 72 in both |
| DupBorder | same |  | 30 |
| ExtrudeCrvTapered | same |  | 5° draft by default in both (top radius 4.1251) |
| ExtrudeCrvAlongCrv | same |  | side 314.159 in both |
| ExtrudeCrvToPoint | same |  | side 175.62 in both |
| RailRevolve | same |  | 314.129 against 314.159 |
| ExtractSrf | same |  | 50 in both |
| DupFaceBorder | same |  | top face: 30; Rhino 8 _DupFaceBorder on the top face: one curve, 30 (6 Dec) |
| EdgeSrf | same |  | area 102.9399 |
| NetworkSrf | same |  | 109.8230 against 109.8216 |
| Patch | same |  | fixed in #717 for four sides: 102.9399 against 102.9385 |
| ExtendSrf | differs | #751 | smooth by 5: 103.5398 against Rhino 99.1362 (exact circle vs NURBS continuation) |
| Untrim | same |  | fixed in #734: after Split gives 100, as Rhino |
| Project | same |  | 12.566 in both |
| RebuildUV | same | #740 | sphere rebuilt in U, area 314.06 as Rhino |
| ExtractIsocurve | same | #730 | default copies U only (31.4159) as Rhino |
| ShrinkTrimmedSrf | same |  | 1% margin: untrim after shrink 37.4544, as Rhino |
| BlendSrf | differs | #748 | default G2: 88.4969 against Rhino command 100.0503; position 70.7107 same |
| MatchSrf | same |  | default Curvature 160.5650, as real -MatchSrf (#766) |
| Sweep2 | same | #667 | sections anywhere match (91.0738, 104.9644); two end arcs 125.7622 against Rhino 125.6062 (0.1%) |
| Pull | same |  | sphere off-pole 2.861035 (exact; Rhino 2.861113), bilinear surface 6.0 at the same place; over the pole Curva fails ("no face to measure from") and Rhino wanders (26.77); Curva also takes polysurfaces |
| InterpCrvOnSrf | same |  | 15.8639 through 3 points on a plane |
| OffsetCrvOnSrf | differs | #981 | y=7 both; Rhino extends to the surface edges (length 10, Curva 8) and takes the side from the surface pick |
| UnrollSrf | same |  | fixed in #722: 3 pieces, rectangle 314.159 |
| FilletSrf | same | #732 | fillet 15.708, inputs trimmed to 90/90 as Rhino |
| SplitSrf | same |  | 20 and 30, as Rhino's Split |
| ExtrudeCrv | same |  | circle to a solid, volume 785.398 (Rhino-measured in rhino_measured.rs) |
| PlanarSrf | same |  |  (Rhino-measured in rhino_measured.rs) |
| Revolve | same |  | fixed in #701: "Revolution angle <360>" |
| Loft | same |  | area 256.3047; picks let go afterwards (#680, fixed in #701) |
| Sweep1 | differs | #665 #666 | polyline rail 108 matches; circle to square 52.632 against Rhino 67.903 (4 faces); mid section sweeps the whole rail; degree-1 NURBS rail fails |
| OffsetSrf | same |  | box offset 1: 1728 |

### Solids

| Command | State | Issue | Notes |
|---|---|---|---|
| Volume | same |  | closed meshes since #928/#929: MeshBox 8, two joined boxes 16 (Rhino 8, 16) (main 74a7bce) |
| Box | same |  | fixed in #717; all ways match |
| Sphere | same |  |  |
| Cylinder | same |  | preview now curves only, as Rhino's (#671, checked by hand in Rhino) |
| Cone | same |  | preview curves only, as Rhino's (#671) |
| TruncatedCone | same |  |  |
| Torus | same |  | preview curves only (#671) |
| Tube | same |  | area 345.5752, volume 157.0796 |
| Ellipsoid | same |  | fixed in #701: a point for the third axis |
| BooleanSplit | same |  | fixed in #721: two closed 500 solids |
| Paraboloid | same |  | fixed in #721: from the focus |
| Pyramid | same |  | 198.1368 in both |
| MergeAllFaces | same |  | two joined planes merge to 1 face, 4 edges, 200, as real MergeAllCoplanarFaces |
| Wirecut | same | #729 | keeps one piece (500) as Rhino |
| EditBoolean | same* |  | Curva-only (live booleans); no Rhino 8 command to compare |
| BreakBoolean | same* |  | Curva-only (live booleans); no Rhino 8 command to compare |
| MoveFace | same |  | top up 2: 250; Rhino 8 _MoveFace on the top face: 250, box to z=5 (6 Dec) |
| PushPull | same |  | alias of MoveFace; Rhino 8 _PushPull with the top face preselected, 2: 250, as Curva (6 Dec) |
| Cap | same |  | 785.398 in both |
| ExtrudeFace | same* |  | top 2: 250; no Rhino 8 command of this name (Rhino extrudes a face with ExtrudeSrf or the gumball) |
| ChamferSrf | same | #732 | chamfer 14.1421, inputs trimmed to 90/90 as Rhino |
| Pipe | same |  | line, radius 1, capped (volume 31.416); Rhino's end radius step not asked (Rhino-measured in rhino_measured.rs) |
| FilletEdge | same |  | all 12 box edges r=1: volume 975.587, 26 faces; picking edges in the app works |
| ChamferEdge | same | #683 | fixed in #724: 26 faces, 945.3333, area 526.6927 |
| Shell | same |  | open top t=1: 424, 11 faces |
| BooleanUnion | same |  | touching boxes merge to 6 faces, 2000 (Rhino-measured) |
| BooleanDifference | same |  | volume 874.3363, area 700.531 |
| BooleanIntersection | same |  |  |

### Transforms and editing

| Command | State | Issue | Notes |
|---|---|---|---|
| Move | same |  |  (Rhino-measured in rhino_measured.rs) |
| Copy | same |  |  (Rhino-measured in rhino_measured.rs) |
| Rotate | same |  |  (Rhino-measured in rhino_measured.rs) |
| Scale | same |  |  (Rhino-measured in rhino_measured.rs) |
| Mirror | same |  | copy by default, as Rhino |
| Array | same |  | Rhino waits for an Enter to accept; Curva does not |
| ArrayPolar | same |  | Rhino waits for an Enter to accept; Curva does not |
| ArrayCrv | same | #738 | copies turn with the curve; last copy (-1,0,0)-(0,1,1) as Rhino |
| Orient | same |  |  |
| Smooth | same | #737 | default 0.2: 12.0950 as Rhino |
| History | same* |  | toggles history for mirrors and offsets; Rhino's History is a settings prompt (Record=No Update=Yes Lock=No) |
| Flip | same |  | surfaces too (#783): plane normal +Z → −Z; a circle reverses and a closed polyline keeps its start, as real _Flip (main adb6964) |
| ProjectToCPlane | same |  |  |
| Join | same |  | curves; two planes become one polysurface (2 faces, 200) and 6 box faces a solid (1000), as Rhino (#850, #854) |
| Explode | same |  | curves; a box gives 6 surfaces, as Rhino (#850, #854) |
| Split | same |  | fixed in #717: surfaces too |
| Trim | same |  | line inside circle and circle top: 7, 7, 9.4248 as real -Trim; Rhino also offers ExtendCuttingLines, ApparentIntersections |
| Orient3Pt | same |  |  |
| Rotate3D | same |  |  |
| Scale1D | same |  |  |
| Scale2D | same |  |  |
| ScaleNU | same |  |  |
| ArrayLinear | same |  | (Rhino-measured in rhino_measured.rs) |
| Align | same |  | Left, Right, Top, Bottom, HorizCenter, VertCenter with Enter (auto): the same boxes as Rhino 8 (6 Dec, main b2eca07) |
| Distribute | same |  | middle box to x 5 in both (Rhino: XAxis, Mode=Gap) |
| Shear | same |  |  |
| Twist | same |  | 997.15 against 999.997 |
| Bend | same |  | Rhino's steps |
| Taper | same | #713 | edge axis, start/end distances; 583.33 exact frustum against Rhino's space morph 592.86 |
| Flow | same | #739 | Copy=Yes Stretch=No; bounds match; volume 9.489 against Rhino 9.4999 (0.1%) |
| CageEdit | same* |  | prompt for captive objects as Rhino; cage steps need a screen |
| Delete | same* |  | deleted object comes back with Undo |
| Undo | same* |  | undoes delete, then the sphere; Redo redoes |
| Redo | same* |  | redoes the delete |

### Analysis

| Command | State | Issue | Notes |
|---|---|---|---|
| Dir | same* |  | surfaces with Flip (#796); no UReverse/VReverse/SwapUV (engine) |
| BoundingBox | differs | #688 | "-inf" for solids, meshes and SubDs; no box made |
| Distance | same |  | fixed in #717: angles and deltas |
| Length | same |  | 31.416 |
| Area | same |  | fixed in #701: 190, 314.159, 50 |
| Angle | same |  | fixed in #717: four points, 45° |
| EvaluatePt | same |  |  |
| Radius | same |  | click on a circle: 5.000 |
| What | differs | #842 | one line for the selection; Rhino describes each object |
| AreaCentroid | same |  | point at 5,2,0 for a 10x4 plane; MeshBox 1,1,1 as Rhino (main 74a7bce) |
| VolumeCentroid | same |  | 5, 2.5, 1.5 in both; MeshBox 1,1,1 and two joined boxes 2,1,1, as Rhino (main 74a7bce) |
| ShowEdges | same |  | box 12 edges 0 naked; holed plane 5 edges 5 naked, as Rhino |
| Plan | same* |  | no prompt, as Rhino |
| Zebra | missing |  | set aside until the display moves to Bevy (Curva's message) |
| Count | same* |  | no Rhino 8 command of this name |
| Audit | same* |  | "No problems found" on a box |
| DraftAnalysis | missing |  | set aside until the display moves to Bevy (Curva's message) |
| Section | same |  | 16 in both |
| Contour | same |  | four rectangles of 30, ends included, in both |
| Intersect | same |  | 5,5 in both |
| CurvatureGraph | same* |  | Scale 10 / Density 60 options; Rhino shows its graph panel; display needs a screen |
| Silhouette | same |  | fixed in #721: exact circle 31.4159 |

### Mesh

| Command | State | Issue | Notes |
|---|---|---|---|
| Mesh | differs | #733 | sphere r5: 2143/2048/1920 quads as Rhino (#806); polysurfaces still triangles (box 24/12) |
| MeshBox | same | #690 | fixed in #706: 726 points, 600 faces |
| MeshPlane | same |  |  |
| MeshSphere | same |  |  |
| MeshCylinder | same | #690 | fixed in #706: 132 points, 120 faces |
| MeshCone | same | #690 | fixed in #706: 112 points, 110 faces, 90 quads |
| MeshTorus | same |  | 100/100/100, 690.983 |
| Check | same* |  | "good mesh" report |
| MeshRepair | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| UnifyMeshNormals | same |  | sphere mesh: 0 faces turned, as real UnifyMeshNormals |
| FillMeshHoles | same |  | three holes filled (outer border too), 172 points, 141 faces, the holes' triangles as real FillMeshHoles (main 74a7bce) |
| CullDegenerateMeshFaces | same |  | sphere mesh: 0 faces taken out, as real CullDegenerateMeshFaces |
| RebuildMeshNormals | same |  | sphere mesh: 92 points, 100 faces kept, as real RebuildMeshNormals |
| ReduceMesh | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| TriangulateMesh | same |  | 121/200/0 in both |
| QuadrangulateMesh | same |  | measured in Rhino 8 by the mesh stream (defaults 5° and 2) |
| ExtractMeshFaces | same* |  | #820 merged (c6c9814): Select mesh faces ( MakeCopy=No ); 3 faces out leave 597, MakeCopy keeps 600 (headless); on-screen pick pending |
| MeshToNURB | same |  | one face per mesh face, as Rhino |
| MeshBooleanUnion | same | #755 | 1302/1116/984, volume 1875, as Rhino |
| MeshBooleanDifference | same | #755 | 759/660/540, volume 875, as Rhino |
| MeshBooleanIntersection | same | #755 | 216/204/96, volume 125, as Rhino |
| MeshBooleanSplit | same | #755 | 875 + 125 pieces with Rhino's points |
| QuadRemesh | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| OffsetMesh | same |  | box by 1: 1387.9498, by -1: 692.0502, Solid: 48 points, 12 quads, 387.9498 (headless on d5589e8, against the mesh stream's Rhino figures in #853) |
| ApplyMesh | differs | #847 | 10 x 10 MeshPlane onto an extruded quarter arc and a plane: all 121 points as real _ApplyMesh (main 76a8850); on a sphere Rhino makes nothing, Curva a mesh (#847) |
| SplitDisjointMesh | same |  | boxes apart and touching at one corner point split in two; side by side or along an edge they stay one, with Rhino's message (main bad9ebc, #922) |
| RebuildMesh | same |  | MeshBox keeps 726 points and 600 faces and loses its texture coordinates, as real RebuildMesh (main bad9ebc) |
| MeshPolyline | same |  | L, U and irregular pentagon: the same triangles as real MeshPolyline, the U's tie included (main 74a7bce) |
| MeshEllipsoid | same |  | axes 4, 2, 1: 92 points, 100 faces, 30.5645, as real MeshEllipsoid (main 0a21794); options Corner, Diameter, FromFoci, AroundCurve missing (#938) |
| MeshTruncatedCone | same |  | r3 to r1, h5: 132 points, 120 faces, 63.6767, as real MeshTruncatedCone; options missing (#938) |
| DupMeshHoleBoundary | same |  | 10 x 10 MeshPlane: outer border 40 from the picked edge (3,0), a one-face hole 4 from (5,5), the border again from (0,7) running up: as real DupMeshHoleBoundary (main cdde3dd) |
| DupMeshEdge | same |  | bottom run 0,0 to 10,0 (breaks at the corners), the hole's single edge 1, a welded inner edge refused with Rhino's words: as real DupMeshEdge (main cdde3dd) |
| FillMeshHole | same |  | 10 x 10 plane, square and 8-point holes: the same counts and triangles as real FillMeshHole (main 74a7bce, #957) |
| SwapMeshEdge | same |  | triangulated 10 x 10 plane, diagonal (3,3)-(4,4): the same 18 triangles as real SwapMeshEdge; quad and border edges refused (Rhino's words: "Select a mesh edge shared by two triangles.") (main bec05e8) |
| CollapseMeshEdge | same |  | 10 x 10 MeshPlane, inner edge (3,3)-(4,3) and border edge (3,0)-(4,0): 120 points, the same faces as real CollapseMeshEdge (main d2f63b6) |
| SplitMeshEdge | same |  | 10 x 10 plane split at 3.5052 on an inner edge (122/104), a border edge (122/102) and a triangulated diagonal (122/202): the same faces as real SplitMeshEdge, clicked on the edge (main 49337ee) |
| Unweld | same |  | angle 10 (Rhino's default): MeshSphere 92 to 342 points, MeshBox stays 726, as real Unweld (main b364374) |

### SubD

| Command | State | Issue | Notes |
|---|---|---|---|
| SubDBox | same |  | cage 26/24 |
| SubDPlane | same |  | cage 9/4 |
| SubDSphere | same | #689 | fixed in #706: extent ±5 |
| SubDCylinder | same | #689 | extent from the smooth surface (-3,-3,0)-(3,3,10) |
| SubDCone | same |  | cage 34/40; surface within 0.1 % |
| SubDTorus | same |  | cage 60/60; surface within 0.1 % |
| ToSubD | same |  | MeshBox: 602/600 in both; open cones (#775): 17 pts, 8 tri + 8 quad, 16/14 creases, bounds as Rhino |
| SubDDisplayToggle | same |  | smooth/flat toggle with Rhino's own message (on screen) |
| ToNURBS | same |  | SubDBox: 6 faces, 786.865 against 786.855 |
| Crease | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| RemoveCrease | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| Fill | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| WeldEdge | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| Stitch | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| Bridge | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| InsertEdge | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| MergeFaces | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| InsertPoint | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| OffsetSubD | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| Bevel | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| SubDLoft | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md); open cubics (#821): 10 pts, 4 faces, 10 creases, limit (0.078,0.156,0)-(7.922,2.5,10) exactly as real -SubDLoft |
| MultiPipe | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| SubDEllipsoid | same* | #938 | starts at 3 x 4 as Rhino: same net and extents (6 Dec, after #961); options Corner, Diameter, FromFoci, AroundCurve missing (#938) |
| SubDTruncatedCone | same* | #938 | starts open at 2 x 4 as Rhino: same net and extents (6 Dec, after #961); options DirectionConstraint, 2Point, 3Point, Tangent, FitPoints missing (#938) |

### Annotation

| Command | State | Issue | Notes |
|---|---|---|---|
| Text | same |  | text, then where it goes, as Rhino |
| Dim | same |  | 10.00 |
| DimAligned | same |  | 10.44 |
| DimRotated | same |  | angle first, then points: 8.660 in both |
| DimRadius | same |  | 5 in both |
| DimDiameter | same |  | 10 in both |
| DimAngle | same* |  | first line, or Points, as Rhino |
| DimOrdinate | same* |  | Rhino's steps and options |
| DimCurveLength | same |  | 31.42; Rhino 8 _DimCurveLength on a circle r=5: leader 31.42 (6 Dec) |
| DimArea | same |  | 50 for a 10x5 plane; Rhino 8 DimArea leader 50.00 (test Rhino, 6 Dec) |
| DimVolume | same |  | 150 for a 10x5x3 box; Rhino 8 DimVolume leader 150.00 (test Rhino, 6 Dec) |
| DimArcLength | same* |  | 7.854 on a quarter arc of radius 5 (exact); no Rhino 8 command of this name, where DimCurveLength gives the same length |
| Leader | same |  |  |
| Dot | same |  |  |
| Hatch | same |  | area right; default pattern Hatch1 (Rhino's factory default is Solid) |
| SetHatchBasePoint | same* |  | no Rhino 8 command of this name (Rhino uses panels/properties) |
| HatchPatterns | same* |  | no Rhino 8 command of this name (Rhino uses panels/properties) |
| AnnotationStyle | same* |  | no Rhino 8 command of this name (Rhino uses panels/properties) |
| SetCurrentAnnotationStyle | same |  | asks the style name, as Rhino's -SetCurrentAnnotationStyle |
| DupAnnotationStyle | same* |  | asks the style to copy, as Rhino (Rhino offers the current style as default) |
| Styles | same* |  | display styles panel opens (on screen); Rhino's equivalent is the display-mode options |

### Layouts

| Command | State | Issue | Notes |
|---|---|---|---|
| PrintWidth | same* |  | Curva-only command (Rhino sets print width in properties) |
| SetLayoutUserText | same* |  | Curva-only: key and text set on the layout (on screen) |
| Layout | same* |  | fixed in #799: Page N, one Top detail by default (0–4), Enter repeats; no name asked (Rhino asks `<Page 1>`) |
| CopyLayout | same |  | copies the active layout, as Rhino's CopyLayout (on screen) |
| Layouts | same* | #826 #830 | switching fixed (#811); details 0-4, Page N as Rhino; sheet objects over details and no grid (#831) pending on-screen check |
| Detail | same |  | two clicks add a Top detail (rounded scale) |
| Print | same* |  | not run, to avoid sending to a real printer; Rhino's -Print offers Go Setup Preview |
| ExportPDF | same* |  | no Rhino 8 command (Rhino prints to PDF); not run on screen (save dialog) |
| Make2D | same |  | box from the top: 4 lines, 30 |
| TitleBlock | same* |  | Curva-only; drawn again with #831 (on-screen recheck pending) |
| ScaleBar | same* |  | Curva-only: needs a detail, then placed following its scale (on screen) |
| SheetIndex | same* |  | Curva-only: index table of layouts placed (on screen) |
| Revision | same* |  | Curva-only: revision A row added to the title block (on screen) |
| ClippingPlane | same* | #773 | Vertical/3Point added; keeps Rhino's side and cuts only its own viewport (#827, checked headless on 97b32c4); on-screen check pending |
| SectionStyle | same* |  | no Rhino 8 command of this name (Rhino uses panels/properties) |

### Selection

| Command | State | Issue | Notes |
|---|---|---|---|
| Hide | same |  |  |
| Show | same |  |  |
| SelAll | same |  |  |
| SelNone | same |  |  |
| SelCrv | same |  | curves only, as Rhino |
| SelSrf | same |  | fixed in #701 |
| SelSolid | same |  | fixed in #701 |
| SelPt | same |  |  |
| SelName | same | #743 | exact name and al* wildcard both select as Rhino |
| SelLayer | same* |  | Default selects both objects on it |
| SelDup | same |  | a reversed line and a second circle taken (one of each pair), as real SelDup (main d2f63b6) |
| SelLast | same |  |  |
| SelPrev | same |  |  |
| SelFilter | same* |  | Curva-only command name; Rhino uses the Filter bar |
| SelFilterToggle | same* |  | no Rhino 8 command of this name (Rhino uses panels/properties) |
| Isolate | same |  |  |
| Invert | same |  |  |
| SelLine | same |  |  |
| SelPolyline | same |  | rectangle and polyline, as Rhino |
| SelCircle | same |  | Curva only: not a Rhino 8 command |
| SelArc | same |  | Curva only: not a Rhino 8 command |
| SelClosedCrv | same |  | rectangle and circle, as Rhino |
| SelOpenCrv | same |  |  |
| HideSwap | same |  |  |
| SelColor | same |  | fixed in #758: picked object selects [0,2] as Rhino |
| SelBlockInstanceNamed | same |  | wildcards (#782): T* selects all 3 |
| SelPlanarCrv | same |  | circle, 3D line, figure-8 and flat polyline taken; 3D polyline and point not, as real SelPlanarCrv (main 4cee4b8) |
| SelPlanarSrf | same |  | plane taken; sphere, box and curved strip not, as real SelPlanarSrf (main 4cee4b8) |
| SelSelfIntersectingCrv | same |  | only the figure-8 taken, as real SelSelfIntersectingCrv (main 4cee4b8) |
| SelDupAll | same |  | a line and its reverse, a circle twice: all four taken, not the box or the arc, as real SelDupAll (main d2f63b6) |
| SelObjectsWithHistory | same |  | only the object made with history taken (Rhino: an extrusion; Curva: a mirror, its only history command here), as real SelObjectsWithHistory |
| SelGroup | same |  | Group01 by name, group01 nothing (case counts), Group* both groups, as real -SelGroup (main ec13b94) |
| SelChain | same |  | L2 picked: Tangency takes L0, L1, L2 and stops at a 45° turn; Position takes that line too, as real SelChain (main 385a14e) |

### Views

| Command | State | Issue | Notes |
|---|---|---|---|
| ZoomSelected | same |  | frames the selection in the active viewport (on screen) |
| EnableClippingPlane | same* |  | planes now cut only their own viewport (#827); on-screen check pending |
| DisableClippingPlane | same* |  | as EnableClippingPlane |
| ZoomExtents | same |  | zooms the active viewport, as Rhino (on screen) |
| 4View | same |  | four viewports Top/Perspective/Front/Right (on screen) |
| UndoView | same |  | restores the previous view (on screen) |
| RedoView | same |  | redoes the view change (on screen) |
| Top | same |  | sets the active viewport's view, as Rhino (checked on screen) |
| Front | same |  | sets the active viewport's view, as Rhino (checked on screen) |
| Right | same |  | sets the active viewport's view, as Rhino (checked on screen) |
| Perspective | same |  | sets the active viewport's view, as Rhino (checked on screen) |
| CPlane | differs | #776 | works; fewer options than Rhino 8 |
| Zoom | differs | #776 | works; fewer options than Rhino 8 |
| NamedView | differs | #776 | works; fewer options than Rhino 8 |
| NamedCPlane | differs | #776 | works; fewer options than Rhino 8 |
| SetDisplayMode | differs | #776 | works; fewer options than Rhino 8 |

### Organising

| Command | State | Issue | Notes |
|---|---|---|---|
| SelPolysrf | same |  | added in #701 |
| SelClosedSrf | same |  | added in #701 |
| SelOpenSrf | same |  | added in #701 |
| Rename | same* |  | names the selected objects (Rhino names objects in Properties) |
| Match | same |  | clicked ends: 6.5410 / 6.7321 / 6.8420, default Curvature, as Rhino (#778 #786) |
| Lock | same |  |  |
| Unlock | same |  |  |
| Group | same | #752 | groups a single object, as Rhino (fba9278) |
| Ungroup | same* |  | breaks up the group |
| Block | same |  | objects become one instance in place, base point then name, as real -Block (Rhino also asks a description and URL) |
| Insert | same |  | at 10,0,0 scale 1, and at 20,0,0 scale 2 rotated 90: as real -Insert |
| BlockManager | same* |  | opens the manager panel; Rhino's -BlockManager options list (Properties Export Delete Update ...) |
| BlockEdit | same* |  | picks an instance; Rhino's -BlockEdit offers Open/SaveAndClose/DiscardAndCancel |
| ExplodeBlock | same |  | the scale-2, 90° instance explodes to box 18..20 and circle 18..22 by 4..8, as real ExplodeBlock |
| ReplaceBlock | same* |  | selects instances then the new block, as Rhino |
| ChangeLayer | same* |  | to an existing layer, typed |
| MatchProperties | same* |  | objects to change, then the source, as Rhino's MatchProperties (Select objects to modify) |
| Linetype | same* |  | Curva prompt picks objects; Rhino 8 has no -Linetype command (Linetypes panel / properties) |
| ObjectColour | same* |  | 255,0,0 sets the colour; SelColor finds it |
| SetUserText | same |  | key, then value |
| GetUserText | same |  | lists every key |
| SetDocumentUserText | same |  | Client = ACME stored, as Rhino |
| GetDocumentUserText | same |  | reads ACME back, as Rhino |
| Notes | same* |  | sets and shows document notes; prompt differs from Rhino's -Notes (Clear Edit Import List Visible) |
| Purge | same* |  | 5 kinds with options (#779); Rhino's other kinds Curva keeps none of |
| LockSwap | same |  |  |
| UnlockSelected | same |  | fixed in #715: asks which locked objects (checked 3c946c5) |
| BringToFront | same* |  | takes objects as Rhino; draw order only visible on screen |
| SendToBack | same* |  | takes objects as Rhino; draw order only visible on screen |
| BringForward | same* |  | takes objects as Rhino; draw order only visible on screen |
| SendBackward | same* |  | takes objects as Rhino; draw order only visible on screen |
| UnweldEdge | same |  | measured in Rhino 8 by the mesh stream (status/mesh.md) |
| SetGroupName | same |  | a member picked renames its whole group to Doors, as real SetGroupName |
| AddToGroup | same |  | a lone object added to Group01 by name; a new name makes a new group, as real AddToGroup |
| RemoveFromGroup | same |  | one picked member leaves the group and the rest stay, as real RemoveFromGroup (Copy=No) |

### Files

| Command | State | Issue | Notes |
|---|---|---|---|
| Save | same* |  | round trip exact (solids, curves, mesh, SubD, dimension) |
| SaveAs | same* |  |  |
| Open | same* |  | .curva round trip exact; .3dm import exact |
| Import | same |  | Rhino-made .3dm (11 kinds of object incl. extrusion, trimmed solid, polycurve, mesh, SubD, text, hatch, dimension): every value matches |
| Export | same |  | .3dm with a box, sphere, circle, polyline, mesh, SubD and a dimension: every value read back in Rhino |
| ExportSelected | same* |  | no Rhino 8 command of this name (Rhino's Export exports the selection) |
| New | same* |  | asks to discard; Rhino asks to save first |

