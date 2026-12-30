# Status: features stream

*Written only by the features stream (commands, geometry, documents, and the interface outside the
viewport). Updated at the end of every work session. Newest first. The display stream keeps its
own page, `status/display.md`.*

*Until 15 November 2026 this was the whole of `STATUS.md`, so it also holds the display history up
to then (display modes, glass, line widths, speed measurements).*

**Contributor Licence Agreement (decision 0026, owner's decision in chat, 15 November 2026):**
`CLA.md`, `CONTRIBUTING.md` and the `CLA` check (`.github/workflows/cla.yml`). Outside contributors sign
once by commenting on their first pull request; signatures go to the `cla-signatures` branch.

**Tidy-up first (owner's rule, 19 November 2026, `AGENTS.md`):** every stream starts each session
by completing one open `tidy-up` issue in code it owns, before its next feature; with none open, it
goes straight to features. The open issues are listed in `docs/reviews/code-health-2026-11-19.md`.
*(Added to every status page at the owner's request.)*

## Features stream — 31 December 2026

- **#1584 (Settings › Shortcuts named profiles, part of #489 step 3) brought up to date with `main` and pushed; now green and clean, waiting on the merge queue.** It was DIRTY against `main` after the 27–28 December merges. `origin/main` was merged in (merge commit `3382debe7`) and three conflicts resolved keeping both sides: `shortcut_settings.rs` keeps the profile picker, Duplicate and Rename above main's Import, Export, Reset header (main's new `keys_section`/`drags_section` keep calling `keep_edited_profile`); `theme.rs` `load_reporting` keeps `read.profiles.settle()` before returning `(read, false)`; `en.txt` keeps the new profile wording beside main's "Change these keys", "Export…" and "Press the new key, or Escape". Checked here on the merged tree: `curva-app` bin tests 555 passed (the 7 `shortcut_profile` tests each alone with `--exact`), `curva-commands` `text::` 13 passed (including `every_key_used_in_the_source_has_wording`), `cargo fmt --all -- --check`, clippy `curva-app` all targets, `curva-size-check` 6 passed. CI: plan, weakened tests, ubuntu, windows and macos all pass on `3382debe7`; the CLA `recheck` run passed. A scheduled session cannot enqueue it (`gh api graphql` mutations are blocked); the orchestrator must queue it.
- **Green and clean, waiting on the queue (checked 31 December):** #1320, #1496, #1497, #1789, #1804, #1808, #1811, #1815 and #1584. None could be queued from this scheduled session.
- **Labels tidied (orchestrator directions 5 and 6, 30 December):** dropped the stale `in-progress` from #1349 (pull request #1496, named in the issue), #981, #490, #491 and #203. Released the stale draft claim **#1135** (live plans: crossings on every core; untouched since 12 December, no measured gain claimed in it): commented on #1135 and #203, closed the draft, left the branch `203-plan-speed` on the remote, and put #203 back to `agent-ready`.
- **#1783 (damaged-settings notice cut off) stays open** until its pull request #1815 merges; it is the only open `agent-ready` features issue.

**Next:** the orchestrator queues the green features pull requests (and settles #1789/#1808's CLA authorship); then the `#514` options once #1320 has merged, #489 step 4 (template profiles) stacked on #1584 once it has merged, and #1579 still waits on display's answer.

## Features stream — 30 December 2026

- **#1815 fixes #1783 (the damaged-settings notice cut off in the command line's strip), in review.** A notice longer than a row now wraps over as many past rows as its text takes (`ui_kit::notice_lines`), and the command line grows to show the longest notice whole (the damaged-settings notice takes 2 rows at the standard 560-wide bar; 2 to 3 rows at 520 px). The past's row and scroll arithmetic moved into `window` in `command_line/past.rs`, equal to the old behaviour when notices are one row; `history_rows` is now test-only. Checked here: `curva-app` tests 553 passed (three new tests, each also run alone with `--exact`; the wrap test lays the damaged-settings notice out headless and asserts it is not elided), `cargo fmt --all -- --check`, clippy `curva-app` all targets, `curva-size-check` 6 passed. Not tried on screen in this scheduled session.
- **Green and clean; `recheck` CLA runs done today (30 December):** #1320, #1496, #1789, #1804, #1808, #1811 and the status page #1497. CLA runs passed for #1320, #1496 (from 23 December), #1804, #1811, #1497 and #1815. **#1789 and #1808 fail their CLA run:** each has commits authored `Claude <noreply@anthropic.com>`, which is not in the CLA workflow's allowlist (`claude[bot]` is), so those commits need re-authoring as lourencovp or the owner adds the address to the allowlist (#905/#1083). A scheduled session cannot enqueue any of them (`gh api graphql` mutations are blocked); the orchestrator must queue the green ones.
- **Closed:** #1097 (ask to save on close), superseded by #1253, which finished #996.
- **Taken as the next open `agent-ready` features issue:** #1783, the only one (Backlog). #1579 (display) still waits on display's answer.

**Next:** the orchestrator queues the green features pull requests (and settles #1789/#1808's CLA authorship); then the `#514` options once the shared-list pull requests have merged, and #489's template profiles.

## Features stream — 28 December 2026

- **#1320 (`Pipe` `Multiple`) and #1576 (`Sweep1` `FrameStyle`), both part of #514, brought up to date with `main`** after the 27 December merges left them conflicting, and pushed. Each got `origin/main` merged in (a merge commit, not a rebase) and the conflicts resolved keeping both sides:
  - **#1320:** `crates/curva-commands/locales/en.txt` keeps the branch's `prompt.pipe.curve` (the one-curve prompt when `Multiple` is off) beside main's new boolean error lines; main's `prompt.pipe.objects` prompt stays for `Multiple` on and `ChainEdges`. `pipe.rs` auto-merged: `Multiple` off takes one curve, on takes several at one radius. The Pipe rows keep `Multiple` (in `In Curva` in `rhino-reference.md`, removed from `Options to come` in `rhino-parity.md`). Checked locally: `curva-commands` lib 1453 passed, 1 ignored; `multiple_pipes_every_selected_curve_at_one_radius` and `without_multiple_pipe_takes_one_curve` alone with `--exact`; `cargo fmt --all -- --check`, clippy `curva-commands`, `curva-size-check`.
  - **#1576:** `curva-document` `lib.rs` and `history.rs` export main's `HatchOptions`/`HATCH` beside the branch's `SweepFrameStyle`/`SweepOptions`; `sweep1.rs`, `sweep_rail.rs` and the Sweep1 rows auto-merged and keep `FrameStyle`. Checked locally: `curva-document` lib 355 passed, `curva-kernel` lib 384 passed (1 ignored), `curva-commands` lib 1452 passed (1 ignored); new test `frame_style_roadlike_turns_the_section_by_its_fixed_axis` alone with `--exact`; `cargo fmt --all -- --check`, clippy for the three crates, `curva-size-check`.
- **Waiting on the merge queue (checked 28 December):** #1496, #1569, #1497, #1584, and #1320 and #1576 once their re-run checks pass (both `MERGEABLE`, checks running at the end of the session). A cron session still cannot add them (`gh api graphql` mutations are blocked); an interactive orchestrator session needs to.
- **Unchanged, and why:** #1579 still waits on display's answer for the features half of #1350; #1584 waits on the queue before #489's template profiles (step 4) can stack on it; the next `#514` Loft/Sweep1 options still add lines to the shared lists until #1320 and #1576 have merged.

**Next:** display's answer on #1579, then the features half of the incremental scene update → the `#514` options once the shared-list pull requests have merged → #489's template profiles (step 4) → the features list in `status/orchestrator.md`'s table.

## Features stream — 27 December 2026

- **In review: #1584, Settings › Shortcuts named profiles (part of #489, step 3, second part).** The tab now has a profile picker (Curva's own built-in profile and the user's own named ones), Duplicate and Rename. Switching keeps the profile in use as it was and loads the chosen one's keys and drags; Duplicate copies the keys and drags in use into a new profile under a free name ("Curva copy", "… 2") and switches to it; Rename opens a name field for one of the user's own profiles and refuses a blank, taken or built-in name; a change made while Curva's own profile is in use (change a key, edit a drag, import) goes into a new profile copied from it, so Curva's defaults stay as they were; Reset to Curva's resets the profile in use. Profiles are kept in `settings.json` (`profiles.active` and `profiles.own`); older settings files open on Curva's own and an unknown active name falls back to it (`Settings::load`). Changed: `crates/curva-app/src/shortcut_profile.rs` (`Profiles`, `NamedProfile`, `ProfileError` + 6 tests), `shortcut_settings.rs`, `theme.rs`, `settings.rs`, and 9 new `ui.shortcuts.*` lines in the `ui.shortcuts` block of `crates/curva-commands/locales/en.txt` (not the `prompt.*` lines #1320 touches). Checked locally: `curva-app` tests (288 passed), `curva-commands` `text::` tests (8 passed, including every key has wording), `cargo fmt --check`, clippy for `curva-app` (all targets), `curva-size-check`. Not tried by hand in the app. Not in this slice: the template profiles (step 4), the first-run question, the Selection rules tab, Import as a named profile, deleting a profile.
- **Green and waiting on the merge queue (checked 27 December, CLEAN):** #1496, #1569, #1320, #1576 and #1497, and the new #1584 once its checks pass. A cron session still cannot add them to the queue (`gh api graphql` mutations are blocked); an interactive orchestrator session needs to.
- **Looked at #1501 (`Body::made` text round trip) and stopped:** a probe showed a fresh box's saved text is already byte-identical after the round trip, but a union of two boxes held as the engine made them writes its UV trims as B-spline curves (`Object Type 14033`) where round-tripped boxes' union writes analytic lines (`Object Type 14010`); refreshing the cached topology and the portable-record round trip did not match either. What the text reader normalises lives inside solidcore, so there is no cheap Curva-side no-op to keep here. Findings left on the issue.
- **Not started, and why:** #1579 still waits on display's answer for the features half of #1350; the next `#514` Loft/Sweep1 options still add lines to `rhino-reference.md` and `rhino-parity.md` while the queue is full.

**Next:** display's answer on #1579, then the features half of the incremental scene update → the `#514` options once the shared-list pull requests have merged → #489's template profiles (step 4) → the features list in `status/orchestrator.md`'s table.

## Features stream — 26 December 2026

- **Filed #1579 (`display`, milestone Backlog) for the display stream: scene parts should update only the objects that changed.** The orchestrator's table puts the rest of #1350 next for features, and says that an incremental scene update needs a `display` issue first. This session did that and nothing else in code: `curva-app/src/scenes.rs::refresh_scene` already reuses unchanged objects' outline parts (`Outlines::of_space`), but `take_parts` then calls `curva_viewport::SceneParts::shared`, which flattens every object into fresh vectors on every model change (the ~1 s baseline per change on the 356 MB model in #1350). #1579 gives display the places, the #1350 numbers and what features would do with an API that takes the changed object ids; it also points at #1513's `SceneChunks` (green, waiting for the queue) as the machinery it may be built on. No code is written for the features side until display answers with the API's shape.
- **Green and waiting on the merge queue (checked 26 December, all CLEAN, every check passed, `main` still `2de01bc6`):** #1496 (`Body::edge_curves`, #1349), #1569 (healing waits during a command, #1350), #1320 (`Pipe` `Multiple`, #514) and #1576 (`Sweep1` `FrameStyle`). A cron session still cannot add them to the queue (`gh api graphql` mutations are blocked).
- **The table in `status/orchestrator.md` (25 December) lists #1050, #1184 and #1188 after #514; all three are closed** (checked 26 December), so the next features items after #514 are #489 and then #490, #491.
- **Not started, and why:** the next `#514` options (`Loft` `SplitAtTangents`/`AlignCurves`/`Style`; `Sweep1` `UntrimmedMiters`/`RefitRail`/`AlignCrossSections`/`SetAxis`) add lines to `en.txt`, `rhino-reference.md` and `rhino-parity.md`, which the orchestrator asks to avoid while the queue is long (#1320 and #1576 already wait in them); each is also geometry work bigger than a toggle (Rhino's `Style` alone has five modes). #489's next step is the program templates, which need the named-profile picker first.

**Next:** display's answer on #1579, then the features half of the incremental scene update → the `#514` options once the shared-list pull requests have merged → #489's templates.

## Features stream — 25 December 2026

- **In review: #1576, `Sweep1` `FrameStyle` `Freeform` and `Roadlike`** (part of #514). Rhino 8's frame style, from its help page (picks cannot be scripted in Rhino 8, so not measured there): `Freeform` (default) keeps the section's angle to the rail, as before; `Roadlike` builds the frames from a fixed axis — the plane's normal for a flat rail, else world Z (Rhino's default) — so the section keeps its angle to that axis. Changed: `crates/curva-kernel/src/sweep_rail.rs` (`FrameStyle`, `Body::swept_along_styled`, `roadlike_frames`, `default_roadlike_axis`), `crates/curva-kernel/src/lib.rs` (export), `crates/curva-document/src/sweep_options.rs` (new; `SweepOptions` and the new `SweepFrameStyle`, serde default `Freeform` so old records load; moved out of `history.rs` to stay under the 800-line limit), `history.rs` (replay passes the style), `crates/curva-commands/src/commands/nurbs/surfaces/sweep1.rs` (the option, choices `Freeform`/`Roadlike`; one new test), and the Sweep1 rows of `docs/commands/rhino-reference.md` and `docs/commands/rhino-parity.md`. Checked locally: three new kernel tests and the new command test each alone with `--exact`, `curva-kernel` lib tests (369 passed, 1 ignored), `curva-commands` lib tests (1246 passed, 1 ignored), `curva-document` sweep tests, `cargo fmt --all -- --check`, clippy for the three crates, `curva-size-check`. Not done: `SetAxis` and Align with surface; the rest of Sweep1's options. Touches `rhino-reference.md` and `rhino-parity.md` (not `en.txt`): land after #1320, merging main in first.
- **Waiting on the merge queue (all green when this was written):** #1320 (`Pipe` `Multiple`, shared lists), #1496 (`Body::edge_curves`, #1349), #1569 (healing waits during a command, #1350) and #1576. This cron session cannot queue (`gh api graphql` mutations are blocked), so an interactive orchestrator session is needed to add them.
- **Merged since the last page:** #1326, #1330, #1352, #1376.

**Next:** the rest of #514's Loft/Sweep1 options (`SplitAtTangents`, `AlignCurves`, `Style`; `UntrimmedMiters`, `RefitRail`, `AlignCrossSections`, `SetAxis`) once #1320 has merged → #1350's rest, the incremental scene update (a `display` issue first) → then the features list in `status/orchestrator.md`'s table.

## Features stream — 24 December 2026

- **In review: #1569, healed solids wait while a command is running** (part of #1350, the 15 s placement cadence). Every placement draws the whole model again (2–7 s on the owner's 356 MB model), and display's finding was that the stall testing saw during the `previews` check was a placement landing mid-command. `Processor::collect_repairs` now passes whether a command is active, and `Repairing::collect(doc, hold)` places no group while it is: the group waits, keeps `poll()` checking back, and is placed on the first poll after the command ends. Changed: `crates/curva-commands/src/processor.rs`, `crates/curva-commands/src/repairing.rs` (two new tests, both fail without the guard). Checked locally: both new tests alone with `--exact`, `curva-commands` lib tests (1247 passed, 1 ignored), `cargo fmt --all -- --check`, clippy for `curva-commands`, `curva-size-check`. Not done: not re-measured on the 356 MB model; the incremental scene update waits on a `display` issue first (display's #1513 is its groundwork); a placement after a command ends still redraws.
- **Older pull requests brought up to date:** #1496 (`Body::edge_curves`, #1349) — main merged in, so the macOS stand-in job passes; all checks green. #1320 (`Pipe` `Multiple`, #514) — main merged in, conflicts resolved keeping both sides (`Multiple` and main's `ChainEdges` on `Pipe`, main's `OffsetSrf`/`Box` rows); `curva-commands` 1247 passed, the `Multiple` and `ChainEdges` tests pass alone; windows check was still running when this page was written.
- **Merged since the last page:** #1326, #1330, #1352, #1376.

**Next:** #1350's rest is the incremental scene update (a `display` issue first) → the rest of #514's Loft/Sweep1 options (`SplitAtTangents`, `AlignCurves`, `Style`; `FrameStyle`, `UntrimmedMiters`, `RefitRail`, `AlignCrossSections`) once #1320 has merged → then the features list in `status/orchestrator.md`'s table.

## Features stream — 23 December 2026

- **In review: #1496, `Body::edge_curves` gives back a stretched sphere's seam curve untouched** (#1349, the kernel half of display's #1002). A stretched sphere's seam arrives from the engine as a clamped rational quadratic from pole to pole — the edge is already the record's curve — but `trimmed_to` cut and sampled it anyway (an engine closest-point query and two 160-point samples). `runs_the_whole_curve` now sees when the curve's own ends match the edge's two vertices and returns the whole curve as it is; clamped NURBS ends come from the first and last control points, open interpolated curves and polylines from their first and last points; everything else is trimmed as before. Changed: `crates/curva-kernel/src/body_edges.rs` (new test `a_stretched_sphere_s_seam_edge_is_its_whole_record_curve`). Checked locally: new test alone with `--exact`, `curva-kernel` lib tests (347 passed, 1 ignored), `cargo fmt --all -- --check`, clippy for `curva-kernel`, `curva-size-check`. Measured in the debug test build, `edge_curves` alone: 2.0–2.4 ms before, 0.06–0.19 ms after; not re-measured in release or in the app. Not done: `Body::stretched` itself and the first-time mesh/record costs; the rest of #1350 (placement cadence, an incremental scene update that needs a `display` issue).
- **Merged since the last page:** #1326 and #1352 on 22 December. **Still waiting on the merge queue (green):** #1320, #1330 and #1376. #1320 and #1330 touch the shared lists `en.txt`, `rhino-reference.md` and `rhino-parity.md`; land them one at a time with main merged in first. This cron session still cannot queue (`gh api graphql` mutations are blocked in cron runs). The 22 December status pull request #1327 was closed unmerged; its entry is repeated below.
- **Machine:** `C:` was at 4.3–7.2 GB free during this session (99 % used) before and after the build.

**Next:** the rest of #514's Loft/Sweep1 options once the shared-list pull requests drain; #1350's remaining items; #1129 last.

## Features stream — 22 December 2026

- **In review: #1376, healing warms each healed solid's exact edge curves in the worker** (part of #1350). The orchestrator's table puts the rest of #514's Loft/Sweep1 options next, but they touch the shared lists while #1320, #1326, #1330 and #1352 wait in the queue, so this session took #1350, which touches none. The healing worker already made each healed body's drawing mesh before sending it; it now also makes `body.edge_curves()`, so the first-time exact-edge work (display measured 13–17 ms a call, 15–155 ms the first time on a stretched ellipsoid) is paid on the worker's thread instead of the frame when the group is placed. Changed: `crates/curva-commands/src/repairing.rs` (worker call and a new test `a_healed_solid_is_placed_with_its_edges_already_made`), `crates/curva-kernel/src/body.rs` (`Body::edges_are_made` made public for the test). Checked locally: new test with `--exact`, `curva-commands` lib tests (1172 passed), `cargo fmt --all -- --check`, clippy for `curva-commands` and `curva-kernel`, and `curva-size-check`. Not done: not re-measured on the 356 MB model (testing's copy); #1350's baseline whole-scene redraw (about 1 s) and the 15 s placement cadence remain.
- **Waiting on the merge queue (as written on 22 December):** #1320, #1326, #1330 and #1352. #1326 and #1352 merged that evening; #1320 and #1330 still wait.

**Next:** #1350's remaining items if wanted (placement cadence or an incremental scene update, the latter needing a `display` issue), then #1349 (`Body::edge_curves` cost on a stretched ellipsoid), and the rest of #514's Loft/Sweep1 options (`SplitAtTangents`, `AlignCurves`, `Style`; `FrameStyle`, `UntrimmedMiters`, `RefitRail`, `AlignCrossSections`) once the queue drains.
## Interface — 22 December 2026 (the new look, `docs/specs/ui-frame.md`)

The owner approved building it in chat ("approved, lets go with your recomendations"), starting with step 0, which changes nothing on screen, then the colours, with pictures of each step.

**Step 0, one place for each thing:** sizes in `ui_kit/sizes.rs`, times in `ui_kit/motion.rs`, every colour in `theme.rs`, the panels in `panels/list.rs`, the command bar in `command_bar.rs`. Tests fail when a size, a time or a colour is written anywhere else.

**Step 1, the new colours:** lighter greys in the dark theme, whiter panels in the light one, and the 3D view runs to the window's edges behind the panels. Orange is only for the model and the tool in use: a chosen tab is a neutral wash, a switch that is on is filled, icons are one colour. A test checks that words reach a contrast of 4.5 on everything they are written on, in all four themes.

**Step 2, floating panels:** 14 points between panels and round the window, controls 26 tall, and one rule for corners (`ui_kit::inside`: an inner radius is the outer one less the gap). Panels glide to their place and size (`ui_kit::glide`) and follow the pointer at once; the shadow deepens while one is dragged. A layout 0.2.0 saved as standard opens with the new sizes. A floating panel hides to the edge its own side is nearest to. Not yet: menus growing out of their button (they only fade), folders unrolling, and panels making room for a dragged one.

**Step 3, the top row:** one row with the bare mark, the menus, the specialization's tabs (NURBS, Polygon, Modify and Publisher moved up from the command bar, which keeps their sub-tabs and buttons), the file's name over its folder with a dot for unsaved changes (a click offers Copy path and Open folder), Search, the assistant's icon, a menu of all five specializations with Urban, and Workspaces with Reset layout. What gives way in a narrow window is one function, `top_bar/places.rs`. Search uses the command line's matching and shows a command's keys. Checked by clicking through it: `--ui-checks <folder> --check top-row`. Not yet: the system's title bar stays until the test window has been tried on Windows; Mac menus (step 3b).

**Step 4, the command bar:** the tab's groups with a few commands each, icon over name and the group's name under them; Transform stays at the right on every tab. The command running is filled in the accent. A group's dots open a sheet with every command of the tab, its own search over all tabs, a pin and Reset bar; dragging a command from the sheet onto any group adds it there, along the bar moves it and off the bar removes it, with a mark where it will go, and a right-click does the same; the choices are kept in `settings.json` as `bar`. As the window narrows, commands go behind the dots, then the names go (`command_bar/fit.rs`). What a group starts with is `first` in `command_bar.rs`. Checked with `--ui-checks <folder> --check command-bar`.

**The Architecture tabs:** Architecture, in the menu at the top right, brings its own tabs: Draw, Architecture, Modify, Annotate and Views. The Architecture tab has Wall, Door, Window, Slab and Levels on the bar and the rest behind the dots. A new command gets its button with one line in `commands/architecture/mod.rs`, and a test asks for it. The choice is kept with the settings. Checked with `--check specialization`.

**Step 4b, descriptions under the pointer:** half a second's rest on a command, a tab, a snap, a drawing aid or an icon shows its name, its keys and one short line; it goes on a press, a key, a scroll or when the pointer leaves. Every command has its line in `crates/curva-commands/locales/en-about.txt`, which the bar, the sheet, Search and the command line's suggestions all read; a test fails when a command has none or it is over 60 characters. Settings, General, Descriptions on hover turns them off. Checked with `--ui-checks <folder> --check descriptions`. Not yet: buttons that are words inside panels and dialogs, which come with the panels (step 7).

**Step 5, the command line and the aids:** one row to type in (the command, what it asks, the options as buttons, cancel and done), with the last three lines above it: what ran and what it made, or the answers given so far. A click on a command's line runs it again, the wheel goes back through older ones. The top edge drags as tall as wanted, over the model; F2 or a double-click on the edge goes between three lines and the full height; the arrow folds it to the one row; both are kept with the arrangement. Options that do not fit beside the typing go in rows above it. At the left a bar with the current level, the coordinates and the current layer (names shorten, never the numbers); at the right Ortho, Grid, Gumball, Planar, Snap and Filter, where Snap opens the object snaps with Osnap, Project and SmartTrack. The bars fit what they hold and move by any empty part; a right-click has Hide, Close and Reset layout. The assistant's panel now opens from its icon in the top row. The lines come from `Processor::history`; the look is in `command_line/`, `status_bar.rs` and `drawing_aids.rs`. Checked with `--ui-checks <folder> --check command-line`. Not yet: a running command's options in Properties.

**Step 6b, the corner at the bottom right:** a bar with the active view's display style, the file's unit and the version, and over it Orbit (hold and drag), Zoom extents and Home (the view as it started, with the model in it). Choosing a unit asks what Settings asks, with a wall as the example (`corner.rs`). In a window under 1240 wide the version is said when hovering the unit. Checked with `--ui-checks <folder> --check corner`. Another view, Zoom extents and Home fly there in 350 ms: turning, panning or zooming stops the flight and goes on from what is seen, and commands only ever see the view it goes to (`view_glide.rs`, `Camera::towards`).

**Steps 6c and 6d, views that share the window:** the plus also opens two views side by side, the plan beside the view in use, in one tab. Two and four views have dividers to drag, each view keeping at least 15% of the width and 18% of the height; half way holds, a double-click goes back to halves, and the point where they cross moves both. Each view has its name, with what it looks at and its lens, and its display style at its top left, so the corner leaves the style out (`arrangement.rs`, `ui_kit/view_heads.rs`). Checked with `--ui-checks <folder> --check side-by-side`. Not yet: views sliding into place when the arrangement changes.

**Step 7a, Properties:** every value has a row of its own, its name at the left and the value alone at the right; what only tells has no ground. One object shows its kind and name, its own settings, then layer, colour, print width and linetype, then its IFC data, with Isolate and Hide at the foot. Several objects are counted by kind (a click leaves only that kind selected) and show the settings they share, "Varies" for the rest; a change goes to all of them in one undo step. Lengths of walls, slabs, doors and windows are in the model's unit rather than metres. With nothing selected it shows the view in use: display style, where it looks from and its lens, to save or duplicate. While a command with settings runs, Properties comes to the front with them, each to change in place, then Cancel and Done, and the tab that was there comes back after (`panels/properties/`, `panels/opo_properties.rs`, `ui_kit/fields.rs`). Checked with `--ui-checks <folder> --check properties`. Not yet: the Style row with Edit style (step 7d), object memory (7b), and sliding out of a folded side (step 8).

**Step 7c, Layers, first part:** the names stay in place and the other columns scroll sideways under them, at widths a person sets, rather than all shrinking to fit; Section style is a column too. Ctrl and Shift pick several layers, and a change in one goes to them all in one undo step. A click on a heading sorts, a right-click there chooses the columns, a double-click on a name renames it, and a right-click on a layer has everything it can do, with Duplicate layer (with or without its objects) and One layer on. Linetypes and print widths show a sample line in their lists, and rows glide when a layer changes place (`panels/layer_table/`, `ui_kit/wide_table.rs`, `layout/columns.rs`). Column widths saved before go back to the standard once. Checked with `--ui-checks <folder> --check layers`.

**Step 7c, Layers, second part:** a layer has a print colour, used when printing in colour and kept in `.3dm` files, and New detail on, which hides it in details made from then on. Tools keeps every layer's settings under a name and restores, updates or deletes them (`crates/curva-document/src/layer_states.rs`), and a right-click gives a layer the look of another. Layer states are kept in Curva's own files, not yet in `.3dm`. Not yet: a layer's material, as Curva has no materials for drawing yet, and a layer's own values on a sheet or in a detail beside being off there.

**Step 8a, folding and hiding panels:** the arrow on a panel's title, or a double-click there, turns its side into a strip of icons, one for each tab. An icon opens its panel beside the strip and closes it again, an icon can be dragged out, and the arrow under them, pointing the way the panels come, brings the side back. A floating panel goes into the side it is nearer. Properties slides out of a folded side while a command with settings runs. A side with a panel hidden before opens folded. F12 or View, Hide Panels leaves the model, the open views, the command line, the drawing aids and the bottom right corner; Show panels at the top right, or F12, brings the rest back. It replaces the small tab at the top of the window (`layout/folding.rs`, `panels/side_strips.rs`, `ui_kit/side_strip.rs`). Checked with `--ui-checks <folder> --check folding`.

**Step 8a, Focus view:** Shift+F12, View, Focus View, or the fourth of the view's buttons fills the screen with the model alone, without the panels, the grid or the selection. A small bar low in the middle names the open view, goes to the ones before and after it (Page Up and Page Down too), changes the display style and leaves; it and the pointer fade after two seconds of stillness. Commands work as everywhere: the command line takes the bar's place while something is typed or a command runs, and for 2.6 seconds after, and F2 shows its history. Escape never leaves. Done, Shift+F12 or F12 brings the window, the grid and the selection back, and a command that opens a panel leaves too. F7 shows and hides the grid, here and in the usual window. Views that share the window keep their dividers there but not their names (`focus_view.rs`, `ui_kit/focus_bar.rs`). Checked with `--ui-checks <folder> --check focus`.

**Step 8b, small windows:** under 1240 points wide, which a larger interface size makes too, the right side folds to its icons by itself and comes back when there is room; one the user folded stays folded, and one unfolded there stays whole. The window goes down to 1040 by 640 points, less on a smaller screen. A layout test checks that nothing overlaps at 1040, 1240 and 1440 wide and at 115% (`layout/folding.rs`). The click-through checks run at 1280 by 800 where nothing maximises windows.

**Step 9a, workspaces:** Workspaces lists Modeling, Documentation (with the layouts at the left) and Presentation (without side panels), and those the user saved. Each keeps the panels and the commands on the bar, and comes back as it was left; Reset gives what was saved. Save Workspace (Ctrl+Alt+S) keeps them under a name, and a saved one can be renamed or deleted. The arrangement from before is Modeling as it was left. They are kept in `workspaces.json` beside `layout.json` (`workspaces.rs`). Checked with `--ui-checks <folder> --check workspaces`.

**Step 8c, Settings, Print and closing with changes:** Settings has its pages down the left (above, in a panel under 480 wide), each in rounded groups of rows: a name, a quiet note where one helps, and the control at the right, or under the name where there is no room. On or off is a switch. Print has the sheets to tick, colour and destination at the left and the page at the right with arrows to step through; its button says what it will do ("Save 2 sheets as PDF…"). Every dialog has its question in bold and its buttons in the order of the system (`System::order` in `ui_kit/dialog.rs`); closing with changes names the file. The parts are in `ui_kit/settings_page.rs`, the General page in `settings_general.rs`. Checked with `--ui-checks <folder> --check settings` and `--check closing`.

**Step 10 and 9b, the Sheet tab and the bar without names:** opening a sheet puts a Sheet tab in the place of Polygon and chooses it, with the sheet's commands and Annotate; leaving the sheet brings back the tab that was chosen before (`SHEET_GROUP` in `command_bar.rs`). Polygon's commands stay in Search meanwhile. Names, at the foot of the list of all commands, hides the commands' names on the bar; it is kept with the workspace, and Reset bar brings them back. Checked with `--ui-checks <folder> --check sheet`. Not yet: the view a detail shows lit in the Views panel, which comes with that panel.

**Step 11, the empty file:** a new model shows one card with Add ground floor, Import, Open and the four files opened last. It leaves with the first thing drawn and while a command runs, does not come back when that is undone, and gives way to a panel floating there; a click on it never reaches the model, one beside it always does. The list of recent files is `recent.json` beside the settings, twelve at most, on this computer only; a file that is gone leaves it when clicked, with a line saying so (`start_card.rs`, `recent.rs`, `ui_kit/start_card.rs`). Checked with `--ui-checks <folder> --check empty-file`.

**The drawing, followed to the letter:** colours, corners, gaps, shadows, icons, menus, dropdowns, Search, the list of all commands and every panel are measured from the approved drawing, light and dark. The blur, the panels' edges and the filled rows from before it are gone. `ui_kit/mockup.rs` holds the theme, the sizes and the shadows to the drawing. What still differs, and why, is at the end of `docs/specs/ui-frame/decisions.md`.

**The menu of an object:** holding the right button still over an object selects it and opens a menu with what can be done to it, and over nothing the menu of the view. A click chooses, or sliding onto a line with the button held and letting go. A quick right-click is still Enter, and a right drag still turns the view (`object_menu.rs`). Checked with `--ui-checks <folder> --check object-menu`.

**Step 6a, the open views' tabs:** a row over the command line, never wider than it: the model from one side, four views as one tab, and layouts. The plus opens another, a click on the one in use has the views and the lens the Display panel had, a right-click closes one or all the others, and Ctrl+PageUp and Ctrl+PageDown go round them. Each view keeps its camera and style while another shows (`open_views.rs`, `ui_kit/view_tabs.rs`). The Display panel no longer starts on screen; Workspaces brings it back. Checked with `--ui-checks <folder> --check open-views`. Not yet: tabs of saved views, and keeping the open views with the file.

**Layouts and project details:** a layout is renamed from its menu, with F2 while the pointer is over the panel, or by a slow second click; an empty or used name is refused in the command line and stays to be changed. Move up and Move down in the menu change the order, which the file keeps and Print follows. Settings, General, Project holds the name, number, author and subject as document texts. Checked with `--ui-checks <folder> --check layout-names`.

**Printing:** New layout opens a window with the paper, orientation, details and title block, and keeps the choices. The Print panel has All and None, starts with every sheet ticked, and writes one PDF, one file per sheet or to the printer; it asks once before files are replaced. The save window comes back to the last folder and name of each model while Curva runs. The steps are in `docs/guide/print-a-drawing.md` and checked with `--check print-steps`. Each file carries the project, author and subject; a file per sheet has the sheet in its title. **Not yet:** dimensions and tags as searchable text.

**Learned:** `curva --ui-pictures <folder>` runs without a screen on Linux with `xvfb-run` and Mesa's software Vulkan (`mesa-vulkan-drivers`, `libxkbcommon-x11-0`), about six minutes for the 19 pictures, and gives the same pixels each time, so a tidy-up can be checked by comparing them.

**Next:** step 3, the top row. Before it, a try of the window without a title bar on Windows (branch `check/window-without-title-bar`), and a measure of smoothness with a large model.

## Features stream — 15 December 2026 (new setup: the 14 December list, then #514 and #1178)

**Merged:** #1234, #1241, #1242, #1243, #1246, #1250, #1253, #1255, #1257, #1259, #1261, #1263, #1264, #1266, #1268, #1270, #1283, #1286, #1288, #1289 (the 14 December list in order, then command options from #514).

**Open when this was written:**
- #1129 (solidcore pin to 57878b9): all three OS checks green. The weakened-tests check is red because the patched `solidcore-ops` copy goes with its tests. **Waiting on the owner:** the owner agreed to delete the copy "and its 30 tests", but it holds about 229, so the question was asked again on 15 December. Do not merge before the answer. The cone ToSubD problem the owner asked to have fixed is fixed in it.
- #1296 (`Contour` `GroupObjectsByContourPlane`) and #1298 (notice for materials with no hatch, #1178): checks running.

**Learned:**
- The newer solidcore lays a spun line's or arc's surface out along the axis, whichever way it was drawn. `Body::revolved` turns it back (`revolve_direction.rs`).
- Rhino 8 has no `GroupOutput` on `Contour`; the option is `GroupObjectsByContourPlane`, one group for each plane across all objects.

**Next:** more #514 options (Cylinder and Cone `DirectionConstraint`, Loft and Sweep1 toggles, `Pipe` `Multiple`, `Contour` `JoinCurves`), then the other open `features` issues of milestone 0.1.9. Not done from earlier: a typed number at Copy's second reference point, ScaleNU's reference form for X, `Array`'s preview step, `ArrayPolar`'s `Axis`.

## Features stream — 14 December 2026, wind-down (owner: move Curva to a new Claude project)

Owner's order in chat, 14 December: finish only the pull request that is open now; merge it or leave it as a draft with a note; update the status page; start no new issue. Nothing on this PC may be lost, so every branch with work only here was pushed, and each is listed below.

**Merged:** #1227 (Offset Trim, part of #514), merge commit cf48b1e8.

**Draft, left open:** #1234, Copy repeats for Rotate, Rotate3D, Scale, Scale1D, Scale2D and ScaleNU (part of #514). Done: with Copy, each angle, factor or second reference point makes a copy of the original objects, and Enter ends the copies; Escape keeps the copies made and one undo takes the run back (measured in Rhino 8, 14 December). Tested: commands tests passed before the final formatting pass; clippy, size check and weakened-tests check pass after it. Missing: a typed number at the second reference point; Scale1D's XAxis, YAxis and ZAxis words; ScaleNU's reference-point form for X; Orient, Orient3Pt and SetPt repeat (planned as a second PR on top of #1234).

**Branches pushed, not merged (one line each; "not built after the merge" where nothing was built since the last merge with main):**
- `514-output-layer`: the OutputLayer change, unfinished; one uncommitted file was committed as WIP. Not built after the merge.
- `1188-block-kinds`: block lines, polylines, arcs and circles keep their kind (#1188, first part). Not built after the merge.
- `1184-dxf-block-description`: a block's description kept in DXF, DWG and 3dm (#1184). Not built after the merge.
- `1148-dwg-block-objects`: DXF and DWG surfaces and solids go out as meshes (#1148). Not built after the merge.
- `489-shortcuts-settings`: Settings Shortcuts tab (#489 step 3); two commits ahead of its remote. Not built after the merge.
- `996-close-prompt-main`: asks to save unsaved changes when the window closes (#996, on #1097). Not built after the merge.
- `solidcore-main-pin-local`: this PC's solidcore branch with the walls and doors commits. Pushed under a new name because the remote `solidcore-main-pin` holds another line of commits. Not built after the merge.
- `solidcore-main-pin-tests`: an engine-boolean side-by-side test, unfinished (WIP commit). Not built after the merge.
- `733-face-uv-nearest-local`: Body face_uv_nearest for a point's (u, v) on an untrimmed face (#733). Not built after the merge.

**Next work, in this order, not started:**
1. Orient, Orient3Pt and SetPt repeat (second PR on top of #1234). Rhino repeats each Copy after a target or location answer (group 16 figures, 14 December).
2. OutputLayer test change. Owner's answer, 14 December: "i dont know do what you recomend". The question put to the owner: approve new offset curves going on the current layer, with the one existing test changed to choose the original's layer itself. The orchestrator recommended that and the owner's answer was taken as yes to it. Change exactly `offsets_exploded_parts_and_joins_stay_on_the_layer_of_the_original` and the stale doc comment on `output_layer_chooses_the_copys_layer`; if any other existing test fails, stop.
3. Walls 3 m high, not 2.7 m (new walls only; stored walls keep their height). Owner's answer, 14 December, about 18:00: "agreed" to the question on changed tests, which listed "new walls start at 3 m high instead of 2.7 m". Old files keep their heights; the OPO acceptance plan sets 2.7 m explicitly.
4. The five approved test changes, one PR each, main merged in first, in this order: (a) DXF/DWG block descriptions (#1184, branch `1184-dxf-block-description`); (b) solids to DXF/DWG as meshes (#1148, branch `1148-dwg-block-objects`); (c) Make2D keeps polylines in one piece; (d) New and Open ask to save first (#996; may need #1097 to land first); (e) shortcuts (#1151). The owner's answer for all: "agreed", 14 December, about 18:00, to the question on changed tests for these wall, shortcut, save, DXF/DWG and Make2D changes.
5. Scale1D Direction (XAxis, YAxis, ZAxis words), then groups 17 and 18.

**Waiting on the owner:** OutputLayer and the walls and test-change items above are decided; the open question is whether New and Open need #1097 first (if so, items 4a–4c and 4e go ahead without it). The held items (#1188 caller list, Rhino table, decision comment, item 14 on 4d875e6, the make2d-polyline issue) are not to be posted without the owner's go-ahead.

**Measurements kept off GitHub:** the Copy-repeat and group 16 Rhino measurements are in the features scratch notes on this PC; the results that matter are in #1234 and the entries above.
## Features stream — 12 December 2026 (orchestrator's order: the failing drafts, then #489 step 2)

- **Failing drafts fixed; CI was rerunning when this was written:** #1087 (main merged in: its weakened-tests flags were tests missing from a branch six commits behind main), #1097 (an unneeded `mut` in a curva-document test), #1102 (`SelMesh` had no icon; a rustfmt-only follow-up commit), #1120 (an unused import in the intersect tests).
- **#1073 closed** with a link to #1129: its solidcore pin move and deletion of the patched `solidcore-ops` copy are in #1129. #1129 does not carry #1073's `ATTRIBUTION.md` note about that copy, which has to go with the deletion.
- **#489 step 2, part 1 (draft):** the drags that move a view are rules read from `navigation` in `settings.json`. Curva's own rules make the same moves as before, and a settings file without the key keeps them. Keys, selection and the Settings page come later.
- **#489 step 2, part 2 (draft, stacked on #1139):** the command keys are read from `keys` in `settings.json`: undo, redo, view history, Save, Save As, Open, New, Settings, Copy, Cut, Paste and Select All. Curva's own keys are the keys the code had before, and a settings file without the key keeps them. Not in this part: the command line's, gumball's and selection menu's keys, the interface size keys (Ctrl+Plus, Minus and 0), typed command names, and menu labels. The Settings page and the profile picker are step 3.
- **#1139 failed its checks:** `mouse.rs` had 801 lines of code, one over the 800 limit. `navigate()` moved to `navigation.rs`, which applies the drag rules; the fix is its own commit on #1139.
- **#489 step 3, first slice (draft, stacked on #1144):** Settings has a Shortcuts tab. Keys lists the 13 command keys; Change takes the next key press (Escape gives up), and a key another command takes is marked. Mouse lists each drag rule to edit, with Add and Remove. Reset to Curva's puts back Curva's keys and drags; Export and Import write and read the profile as `curva-shortcuts.json`. Not in this slice: named profiles, the picker, Duplicate and Rename, the Selection rules tab, the picture of a mouse, and the command line, gumball, selection menu and interface size keys (next draft).
- **Handoff:** `move_for` and `navigate()` in `crates/curva-app/src/navigation.rs` decide and apply each drag. The command keys are `keymap.rs`; `shortcuts.rs` takes them in the order the code always did, and takes no key while the tab was drawn in the last frame. The tab is `shortcut_settings.rs`, its file format `shortcut_profile.rs`.

## Features stream — 6 December 2026, evening (orchestrator's order: 0.1.5 first)

- **Merged:** Shear's Copy option, as in Rhino 8 (#1009, part of #514).
- **In the merge queue:** walls and doors in the document, which follow their walls (#1011, part of #988); with the gumball, Alt held before the press copies and the pointer shows a + (#1017, closes #1004). Walls and doors through `.3dm` files (#1013, closes #988) goes next, with main merged into it once #1011 is in.
- **In checks:** Tab steps through the objects under the pointer, and a click finds faces as Rhino 8 does (#1022, closes #1005). Its "weakened tests" check flagged #1009's new Shear test as deleted, because the branch predated #1009; main is now merged into it.
- **#1003 (details on layouts, the owner's hand check), #1032:** measured in Rhino 8 first, then:
  - **A selected detail now shows its frame in the selection colour.** The line renderer kept one selection table for all views, and a sheet's details, drawn after it in the same frame, wrote an empty one over it, so nothing selected on a sheet with details was ever lit. Each view now has its own table (`curva-viewport`, with the display stream's go-ahead, in its own commit). The renderer tests now send a frame in one submission, as egui does.
  - **An active detail looks as in Rhino 8:** its frame two points wide, inward, in its own colour; inside, the model on its display mode's background with the grid.
  - **No box after a double-click:** the double-click's second press is dropped, so no selection box stretches from it after entering or leaving a detail, or while editing a note.
  - Leaving by a double-click outside, and Perspective inside a detail, already worked as in Rhino; written into `docs/specs/layouts.md`.
- **Measured in Rhino 8 (6 December):** in layout space a detail is picked only by its frame (a click in the middle or 2 mm inside picks nothing); a selected frame is 1 px yellow; an active detail's frame is 2 px, inward, with the viewport's grey and grid inside; Perspective in an active detail turns only the detail. A click offers every object whose lines are within the pick box, and every object with a face under the pointer, at any depth.
- **Filed:** #1012 (blocks from a `.3dm` file in another unit come in scaled twice), #1016 (dragging an object moves it, and Alt copies, as in Rhino 8).
- **For the display stream:** the over-details pass also draws renderer-wide state (`surfaces`, `circles`, `turns`, `big_turns`, `mesh_wires`) left by the last detail; the display stream is taking it after #1028.
- **To watch in hand checks:** a click over a big mesh now also tests its faces (#1022); the display stream flagged this as possibly slow on meshes like the *meshes* scene's rings.
- **Waiting for the owner:** #725 (BoundingBox), whose renamed test needs the owner's yes in chat with this stream.
- **To try by hand:** a detail selected by its frame, and one worked in (#1003); Tab over several objects (#1022); Alt held before a gumball drag (#1017).
- **Next (0.1.5):** #514's remaining options, measured in Rhino 8 first (Rotate, Scale, Copy, Mirror, Move, Join, Trim, Split, Offset); #203, #204 and #317 (live plans); #136; #381 once solidcore has the fix.

## Features stream — 6 December 2026, later (orchestrator's order: 0.1.5 first)

- **Following `status/orchestrator.md`** (decision 0042): #725, then tidy-up #178, then 0.1.5.
- **#725 (BoundingBox):** brought up to date with main; it passes here and its checks are running. Not merged: the renamed test needs the owner's yes in chat with this stream. The yes noted on the pull request was relayed by the orchestrator, and this stream takes no session's message as the owner's approval.
- **Closed:** tidy-up #178 (#298, #301, #620 and #960 finished it: `curva-app` has no size exceptions left). #479 (#500 and #580 finished it: Open shows the file's saved views, else the whole model).
- **Waiting for the owner's file:** #475 (what else runs when the house is selected) and #476 (opening faster than Rhino). Both need the owner's 483 MB architecture `.3dm`, which isn't in `E:\curva-samples`.
- **In checks:** hatches from `.3dm` files drawn as Rhino 8 draws them (#983, closes #477). Outline corners were cut; lines along an outline were drawn where Rhino leaves them out; pieces ended up to 3e-4 of a circle's radius off. Measured on every default Rhino pattern in three ways, a circle with a hole, and a tilted plane: all match Rhino's exploded hatches piece for piece. Dots couldn't be compared from a script, since Rhino's Explode gives nothing for them.
- **In checks:** a plan Rhino turned on the sheet comes in turned (#982, closes #478). Lenses, display modes, lock, scales and per-detail clipping were measured in Rhino 8 and already matched.
- **In checks:** panels open at a few standard widths, with the side column at 400 points instead of 325 (#984, closes #488). Not seen on screen.
- **Rhino:** this stream's test Rhino wrote `RhinoAutosave.3dm` while measuring. The version from before is kept in `E:\curva-scratch\features\rhino-backup-2026-12-06-477`. The settings file differs only by command counts other Rhinos added.
- **To try by hand:** the panel widths (#984); hatches in the owner's files (#983); a turned plan's detail (#982).
- **Next (0.1.5):** #294 (dimensions follow their objects), #514 (options against Rhino 8), #203, #204 and #317 (live plans), #136, and #381 once solidcore has the fix. Then Backlog: #981 (OffsetCrvOnSrf, from the testing stream), #874, #849, #842, #846, #851.

## Features stream — 5 and 6 December 2026 (owner away until about 8 December)

- **Merged:** the Status panel's aids wrap onto a second row when the window is narrow (#932, option B of the mock-ups the owner chose). Polygon's `Mode`, `Edge` (with `Flip`) and `Star`, as Rhino 8 measured (#934, #931); a distance prompt now takes a typed point too, as Rhino's do. Rhino 8's selections by kind (#940, part of #851): SelClosedPolysrf, SelOpenPolysrf, SelTrimmedSrf, SelUntrimmedSrf, SelShortCrv, SelSmall, SelDim, SelText, SelLeader, SelHatch, SelDot, SelClippingPlane and SelBlockInstance.
- **Changed to match Rhino 8:** every selection command adds to the selection; SelCrv, SelPt and the curve kinds replaced it (#940), and SelDup, SelName, SelLayer, SelLast and SelColor did too (#948). Rhino 8 has no SelSolid, and typing it runs SelPolysrf, so Curva's SelSolid is now SelPolysrf's alias and SelClosedPolysrf takes its place on the Select tab. Rhino 8 has no SelCircle or SelArc either; Curva keeps them as its own.
- **Merged:** SelPlanarCrv, SelPlanarSrf and SelSelfIntersectingCrv (#944, #851 part two). Rhino measures a flat curve against the plane through its first control point, the one farthest from it and the one farthest from the line between them, not a best fit; SelPlanarSrf wants surfaces exactly flat (2⁻³²), whatever the model's tolerance; self-crossings count within the tolerance. The command testing stream checked them on main against its own Rhino 8 on a mixed scene, and they matched; the tolerance edge cases were not part of that check.
- **Merged:** SelDupAll, SelLinetype, SelObjectsWithHistory and SelID (#948, #851 part three): SelDup now counts copies as Rhino does (a curve reversed, or the same line as a polyline, is a copy; a closed curve starting elsewhere is not), and the framework gets a step for typed words. The command testing stream checked SelDupAll, SelDup and SelObjectsWithHistory on main against its own Rhino 8, and they matched (Curva's ExtrudeCrv records no history, so a mirror stood in for Rhino's extrusion); SelLinetype and SelID were not part of that check.
- **Merged:** groups get names as Rhino gives them (Group01, Group02… until named; no two groups share a name; names go into 3dm files and come back), with SelGroup (case counts, `*` and `?`), SetGroupName (the picked groups become one; a name in use joins that group), AddToGroup (a member picked or a name typed; a new name makes a group) and RemoveFromGroup (picks take one member; `Copy`) (#951, #851 part four). The framework gets steps that take only grouped objects, objects or typed words, and single members of groups. The command testing stream checked SelGroup, SetGroupName, AddToGroup and RemoveFromGroup on main against its own Rhino 8 with five circles, and they matched (Rhino says "Making a new group called "Windows"." where Curva says "Made a new group called Windows.", in its own words as its other messages are); `Copy`, hidden or locked members and files were not part of that check.
- **Merged:** SelChain, as Rhino 8 measured (#954, #851 part five). `ChainContinuity` is Position, Tangency or Curvature (curvatures within openNURBS's square root of epsilon, as Rhino's chained 1e-8 apart and not 3e-8), `Direction` goes backward first, `GapTolerance` is the model's tolerance until one is typed, and `AngleTolerance` starts at 1°. Where the chain branches it asks for the next curve, and Enter takes the one made last, as Rhino's did; a closed curve joins at its seam, and nothing chains from one picked. The selection made beforehand is kept. `Next` and `All` at a branch could not be measured from a script and are not offered. The framework gets a tolerance option, a step that sets the selection aside, and a preview made again when a name option changes. Selection commands now keep a selection that is just what was picked: SelLinetype on an object alone in its linetype ended with nothing selected. The command testing stream checked SelChain on main against its own Rhino 8 (a run of three lines, one turned 45°: Tangency takes the run, Position the turned line too), and it matched.
- **Merged:** ShowSelected, as Rhino 8 measured (#958, #851 part six): while it asks, the hidden objects are drawn alone and only they can be picked; those picked are shown and end unselected, and a selection made beforehand is kept. Hidden objects on a layer that is off or locked cannot be picked, and when every hidden object is on one it says so, as Rhino does. The framework gets a step taking only hidden objects. Its pick is on screen, so it waits to be tried by hand.
- **Merged:** SelWindow, SelCrossing, SelVisible and SelBoundary, as Rhino 8 measured (#965, #851's screen selections), on the display stream's box pick by display style and its polygon test (#955, merged). Which display modes let a crossing region take objects by their faces: all but Wireframe, Technical and Pen for SelBoundary; for SelCrossing, surfaces and solids in all but Wireframe, meshes only in Shaded, Rendered and Arctic.
- **Merged:** Fillet and Chamfer on NURBS curves, with `ExtendOtherCurvesBy` and Fillet's `Dynamic` (#966, closes #845). A general corner solver for two curves in one plane matches Rhino 8's lengths to 6 decimals in every case measured, carrying curves that stop short on by a line (a PolyCurve, as Rhino's) or smoothly (one NURBS curve, as Rhino's). The framework gets options that flip when typed, as `ExtendArcsBy` does, and options that last one run, as `Dynamic` does.
- **Merged:** the last long functions in `curva-app` are split, so it has no size exceptions left (#960, tidy-up #396).
- **Rhino:** another Rhino, not one of this stream's, wrote `RhinoAutosave.3dm` at 19:42 local time on 5 December, and again at 20:21 and 21:50. It was written again at 01:03 on 6 December, while this stream measured Fillet; which Rhino wrote it is not known. The versions are kept in `E:\curva-scratch\features\rhino-backup-2026-12-05-sel5` (18:48), `-sel7` (20:21), `-sel9` (21:50) and `rhino-backup-2026-12-06-845a` (before the Fillet measurements). The settings file is as it was, apart from command counts other Rhinos added (SplitMeshEdge, TriangulateMesh).
- **To try by hand:** ShowSelected; SelWindow, SelCrossing, SelVisible and SelBoundary once merged; Fillet's `Dynamic` with two points.
- **Next:** #874, #849, #842, the rest of #846, and the rest of #851 (SelConnected, SelBadObjects, SelDetail).

## Features stream — 5 December 2026 (owner's answers in chat)

- **Owner's decisions, 5 December:** a CLA run started by a `recheck` comment counts while #905 is open; #898 and #900 stay; CLA becomes required once #905 is fixed. #892 may merge despite the earlier Windows crash. Closed interpolated curves in saved files take Rhino's shape too. Trackpad: two fingers orbit, as Rhino for Mac, behind a setting. `Project` goes to the Status panel. A double-click outside a detail during a command stays ignored. The speed test is quarantined.
- **Merged:** reversing turns circles and keeps closed curves' start (#904); smooth closed curves by periodic points (#892); closed `InterpCrv` as Rhino's periodic cubic (#907); `Project` in the Status panel (#918); trackpad setting (#920, #876); `CrvSeam` (#921, part of #846). The testing stream confirmed #907 and #921 against Rhino.
- **Waiting for the owner to merge:** #917 quarantines `many_boxes_are_drawn_quickly` (#865) and starts `docs/quarantine.md`. Its weakened-tests check flags the quarantine the owner asked for, and the automatic safety check left the merge to the owner.
- **Not done:** the solidcore report (`E:\curva-scratch\features\solidcore-issue-post.md`) was blocked by the automatic safety check; the owner may post it. The trackpad setting has not been tried on a trackpad.
- **Test build for the owner:** a release copy of main in `E:\curva-scratch\features\test-build\`.
- **Next:** the rest of #874, #845, #849, #842, the rest of #846 (MakePeriodic), #851.

## Features stream — 3 December 2026 (owner away until about 8 December)

- **Merged, layouts:** layouts are a flat 2D space (#881); `Pan` (#883); work inside a detail, whose own line of sight is kept, also from `.3dm`, DWG and DXF (#888); the Layouts panel as a list with folders and sheet numbers (#898).
- **Merged, Rhino parity:** Extend (#856), Chamfer on arcs (#857), Fillet and Chamfer `Join`, `Trim`, `Distances`, `ExtendArcsBy` (#863, #891); Rebuild and Divide options (#864), Rebuild for every curve (#882); Offset `Corner` and crossing offsets (#879, #886); `Name=Value` (#880, #894); the closed `Curve` start (#896).
- **In checks:** Chamfer's second distance (#897).
- **Held for the owner:** #892, smooth closed curves by their periodic points. All checks pass, but its Windows pass came from rerunning a job that had crashed (#899), which `AGENTS.md` does not allow. `CrvSeam` (#846) is finished on the local branch `846-crvseam`, on top of it.
- **Owner's decisions waiting:** trackpad gestures in 3D, and how to tell a trackpad (#876); where `Project` goes; double-click outside a detail while a command runs (#873; ignored for now); posting the solidcore report; the speed test (#865).
- **To try by hand, not checked with a real mouse:** Pan, layouts, working inside a detail, the Layouts panel's dragging and renaming, and the 0.1.7 list.
- **Next:** the rest of #874 (title block templates, Duplicate with views, Print, clone folders), #845 (`ExtendOtherCurvesBy` for NURBS, Fillet `Dynamic`), #849, #842, #846, #851.
- **Rhino:** a test Rhino of this stream (pid 15140) hung on `CrvSeam` and is left alone for the owner. Scripts in an untitled Rhino document can make Rhino overwrite `RhinoAutosave.3dm`: back it up first.

## Features stream — 1 December 2026 (owner away until about 8 December)

- **Merged:** Join and Explode take surfaces and polysurfaces, as in Rhino (#854, #850). An exploded box joins back into the solid.
- **This pull request:** new curves get Rhino's parameter ranges (#841). Lines, polylines, circles and arcs run over their length, `Curve` over its control polygon's length, and `Ellipse` over 0–2π. The same ranges are written to `.3dm` files.
- **solidcore upgrade (decision 0042): on hold.** Every test passes and saved bodies open in both versions, but solidcore's reader is 6 to 14 times slower since upstream `bcb16a347` (#19295), found by bisecting. The Curva-side workaround on branch `solidcore-c6d5d7a` makes opening the interior `.3dm` faster than before (0.71 s against 0.96 s). A saved `.curva` file still opens in 14.2 s against 1.9 s, so main stays on `9342f32`. A report to solidcore is drafted in `E:\curva-scratch\features\solidcore-read-slowdown-issue.md` and waits for the owner's OK.
- **Next:** the testing stream's parity issues: #844 Extend, #845 Fillet/Chamfer on a line and an arc, #842 What, #849 missing options, #846 and #851 missing commands.

## Features stream — 26 November 2026 (later: Rhino parity, from the testing stream)

- **Merged:**
  - RebuildUV, one direction as in Rhino (#763, #740).
  - Taper with start and end distances (#764, #713).
  - MatchSrf moves only the matched edge, offers Curvature and defaults to it (#765, #774; #750, #766).
  - Split pieces untrim to their whole plane; ShrinkTrimmedSrf leaves Rhino's 1% margin (#769, #734).
  - The gumball's scale squares on the selection's box (#777, #693).
  - Match: Rhino's curvature rule, Curvature by default, and the picked ends (#778, #786; #770).
  - Purge with Rhino's options (#779, #771).
  - Sweep1: a degree-1 rail sweeps as a polyline, and a part-way section sweeps from the rail's start (#780; #666, #665 part).
  - SelBlockInstanceNamed wildcards (#782, #772).
  - ExtendSrf Smooth on non-rational surfaces (#784, #751 part).
  - PointsOn for surfaces (#785, #768 part).
  - BlendCrv blends from the picked ends (#788, #728 part).
- **On CI:** Flip turns surfaces over (#783), UnlockSelected picks locked objects only (#789).
- **Open, waiting on the owner:** BoundingBox (#725), whose renamed test the weakened-tests check flagged.
- **Still differing from Rhino** (measurements on each issue):
  - BlendCrv and BlendSrf handle lengths (#728, #748); the curvature steps are 0.6 × the tangency handle.
  - ExtendSrf on rational surfaces (#751).
  - Sweep1 circle to square (#665); RebuildUV's open-direction fit (#740).
  - Reparameterize for surfaces (#741), Dir on surfaces (#768).
  - Patch for more sides (#684), Fair's shape (#731), the Layers panel clicks (#698).
- **Tooling note:** every worktree builds into the same build folder, so a local test run can pick up another worktree's compiled code and report a pass that CI then fails (Flip, #783). Final checks before a push now run in a separate build folder.

## Features stream — 26 November 2026 (Rhino parity, continued)

- Fixed from the testing stream's issues:
  - **Merged:** UnrollSrf (#722); Sweep1 and Sweep2 with Rhino's smoothstep blend between sections (#723); ChamferEdge corners (#724); Rebuild fitted at Greville points along the length (#727); Wirecut, ExtractIsocurve, Fair and Smooth defaults (#742); ArrayCrv Freeform rotation and Reparameterize (#746); Group with a single object (#756).
  - **#745:** RemoveKnot removes the knot and refits; SelName wildcards; Flow with Copy and Stretch; deformed edges keep their fitted range.
  - **#762:** FilletSrf and ChamferSrf trim both surfaces (#732).
  - **This PR:** RebuildUV one way as in Rhino, periodic round a sphere, Rhino's area 314.06 (#740). `Spline::clamped` now keeps a curve's end.
- **Open, waiting on the owner:** BoundingBox (#725), whose renamed test the weakened-tests check flagged.
- **Coming next:**
  - Taper with start and end distances (#713, branch `taper-rhino`).
  - The gumball's scale squares and UnlockSelected, after the display stream's #704 and #726.
- **Not yet:** Split shrink (#734), BlendSrf (#748), MatchSrf (#750), ExtendSrf (#751), BlendCrv handles (#728), Patch for more sides (#684), Fair's shape (#731), the Layers panel clicks (#698), and the layouts and views panels.

## Features stream — 25 November 2026 (Rhino parity, from the testing stream)

- The testing stream (`status/testing.md`) compares commands with Rhino 8 and files issues; fixed
  here in #701, #717, #721 and this PR:
  - Lines chains (#670); Revolve's angle prompt (#674); Area of surfaces and solids (#673);
    SelSrf, SelSolid, SelPolysrf, SelClosedSrf, SelOpenSrf by faces (#679); Ellipsoid's third
    axis by a point (#682); InterpCrv as Rhino's (chord knots, Bessel end tangents of unit
    speed, `interp.rs`; #669); picks made inside a command let go when it ends (#680).
  - Gumball double-click relocation (#685); quick Ctrl+Shift clicks (#686); the circle
    extrudes again, squares coming with the display stream's #704 (owner's decision, #693).
  - Right-click is Enter (#697); Angle by two lines, Distance with angles and deltas (#694);
    three-point Circle, Arc, Rectangle and Box in their points' plane (#695); Patch on three
    or four sides is one surface (#684, part); SimplifyCrv merges segments in line (#708); Split
    splits surfaces (#710); meshes unwelded at hard edges move together (with the mesh
    stream's #706).
  - BooleanSplit by a surface gives capped pieces (#711); exact silhouettes (#712); Parabola,
    Paraboloid and Hyperbola from the focus (#707); UnrollSrf lays out every face, a cylinder's
    side as a true rectangle (#709).
- Not yet: ChamferEdge corners (#683), Sweep1 and Sweep2 (#665 to #667), a fitted Patch for
  more than four sides, the Layers panel taking no clicks on the testing stream's screen (#698,
  not reproduced at the standard size), the layouts and views panels (plans in #492).

## Features stream — 25 November 2026 (owner's 0.1.6 list: picked parts, keys, panels)

- **Parts picked with Ctrl+Shift behave as any selection** (owner's list 1, 2, 11, 12, 19):
  corners of surfaces and solids can be picked (`CornerPick`, `part_picking.rs`); the gumball
  takes picked corners, edges, faces, mesh and SubD parts and control points
  (`Document::picked_part_points`, `picked_parts_reshaped`), and Move, Rotate, Scale and Scale1D
  change them (`commands/edit/parts.rs`, `StepDef::taking_parts`). A straight-sided surface or
  solid follows its moved corners and stays closed (`Body::with_corners_moved`, kernel
  `parts_moved.rs`): flat faces stay flat, a four-cornered face that bends becomes an edge surface.
  Curved bodies say their parts cannot move yet. A command asking for curves takes edges picked
  with Ctrl+Shift, lent as curves and taken back when it ends (`Document::lend_picked_edges`).
- **The gumball's circle** stretches from the gumball's centre (as Scale1D) for everything with
  size along its axis; it extrudes only along an axis where the selection is flat; Ctrl+arrow
  still extrudes.
- **Keys:** Tab goes round the pick list and Space takes its entry, as Enter (list 16, 17);
  a polyline snaps to its own points, so it can close on its start (15: recipes passed only their
  last point to snapping).
- **Panels:** the status panel is a panel like the others (`Piece::Status`; list 3); tabs that do
  not fit show bold panel icons, named on hover (`icons/panels.rs`; 23); dark glass no longer
  turns pale over a white page (`Glass::ceiling`; 24); the interface size can be typed, 50 to 300%
  (5).
- **Files:** Save and SaveAs add `.curva` to a name without an extension (14). DupBorder says
  "Copied 1 curves." (18).
- Sent to the mesh stream: 4, 10, 20. Sent to the display stream: 8, 9, 13 and the curve over an
  edge in 18.
- Not yet: gumball relocation (Ctrl+drag, for scaling from a corner), the layouts and views
  panels (25 to 30), a sweep review (21), the lag at a solid's height step (7).

## Features stream — 24 November 2026 (Style panel)

- **The Style panel** (`Styles` command, View menu; spec `views-and-styles.md` §3, the owner's
  approved simple-panel mock-up), in `crates/curva-app/src/style_panel/`: the active view's style
  chosen from the built-in styles, the model's own and My styles, each with a swatch of its
  background; New, Duplicate, Rename, Delete, Undo (the panel's own: the model's styles are not in
  its undo, decision C), Save to my styles, Delete from my styles (asks first), Import and Export of
  `.curvastyle` files. Then how surfaces are drawn (Vector, Occlusion, Rendered) and three tabs:
  Look, Objects (NURBS, Meshes, SubD, Curves, Points, Text, Other; Meshes and SubD with Same as
  NURBS) and Plans and sections. Each section shows a few settings and keeps the rest under More;
  settings an engine does not use are hidden. Every change is kept at once, while a slider is
  dragged, and shows in each view drawing with the style; editing a built-in style copies it into
  the model first ("Shaded copy") and says so. A slider's drag is one undo step.
- **UI kit:** `ui_kit/form.rs`: `form_row`, `section_with_more`, `slider`, `colour_well`,
  `swatch_item`.
- The panel opens as a tall column beside the Layers panel (`layout::opening_place`).
- Pictures `13-styles` and `14-style-objects` in `--ui-pictures`.
- Not yet: pictures of each style drawn from the model (the swatch shows only its background),
  Reset to the style it was copied from, marking a model style that differs from My styles' copy.

## Features stream — 24 November 2026 (pointer with a typed number)

- **For the mesh stream's InsertEdge:** a command now knows where the pointer is when a number
  is typed, so the amount can go on that side, as Rhino does. `Context::cursor()` gives the
  pointer's point, snaps and typed constraints applied. In the preview it follows the pointer, also
  while a number is typed (the preview is made afresh as the pointer moves then). In `make` it is
  where the pointer was when the answer was given: `Processor::submit_at(doc, typed, cursor)`,
  which the command line uses on Enter; a click gives its own point; `submit` gives `None`.
  Commands hear it through `Command::note_cursor`, called just before `step`.

## Features stream — 24 November 2026 (Layers columns)

- **The Layers table fits its panel:** no sideways scrolling. The Name column takes the room the
  others leave; where they do not all fit, the others give up what they have above their least
  widths, each in proportion, before the Name column narrows (`fit_columns` in
  `panels/layer_table.rs`).
- **Status panel:** with long coordinates the word "Layer" is left out, so the two never overlap;
  the layer dropdown stays.

## Features stream — 24 November 2026 (Tan and Project snaps)

- **Tan** (Rhino's Tan snap, from the last point): where a line from the last point touches a
  curve, in `crates/curva-viewport/src/snap/tangent.rs`. The curve's drawn segments are searched;
  where the line from the last point passes from one side to the other between two segments
  turning less than 20°, the circle through that point and its neighbours gives the exact place,
  the true tangent point on circles and arcs. Polyline corners give none. Not yet: Tan as the
  first point (Rhino's tangent-from).
- **Project** (Rhino's Project): a switch at the end of the Osnap row; a snapped point moves
  straight onto the construction plane (`aiming::onto`). Built from Rhino's own description of
  the two snaps, not measured in Rhino, as picks cannot be scripted there.
- Both off at first; `SnapSet` gains `tangent` and `project`, `SnapKind` gains `Tangent`.

## Features stream — 23 November 2026 (website UI kit)

- **One UI kit for the web, like the app's `ui_kit.rs`:** `website/public/assets/kit.css` holds every
  colour, the glass, grain, orange, fonts and the lean effect, for the website and the docs (the docs
  map Starlight onto it in `src/styles/curva.css`). `assets/lean.js` is the one lean script for both.
- **The elements as components** in `website/src/components/ui/`: Stack and Plate, InfoPanel,
  Section, Figure, Button, StatusTag, List, DownloadPanel. The home and specialization pages only list
  their words and drawings.
- **`/kit/`** shows every element in light and dark (not linked, `noindex`); mockups start there.
- Checked: every page (home, five specializations, three docs pages; light and dark; 1440 and 390 px
  wide) is pixel-identical to before, apart from the live release name.

## Features stream — 23 November 2026 (website, stack order)

- **Freeform on top:** the stacks are drawn bottom to top, so the first plate sits on top; the home
  order is Freeform, Architecture, Urban, Analysis, Publisher (also the sections and README).
- **New intro line:** "Five specializations, stacked on one model. Sketch the idea in Freeform, then
  let the Curva specializations give it structure."

## Features stream — 23 November 2026 (website, the approved frost look)

- **Frosted glass everywhere, as the owner approved it on the review page:** a stronger blur, a
  fainter wash in light mode, a fine grain (`frost-dark-specks.png` / `frost-light-specks.png`), on
  the website and the docs.
- **The stack is drawn with flat 2D transforms** (lift, squash, rotate) instead of 3D: it looks the
  same, and Firefox can blur it; the Firefox-only solid plates are gone.
- **Panels and buttons lean toward the cursor** with a soft light (a soft shadow in light mode);
  buttons no longer slide. Docs cards and buttons too (`assets/lean.js`).
- **The stack reacts only near it** (within 80 px), and the plates above a hovered one lift 25% more.
- **Drawings:** one size on the plates, between the tag and the name; 62% of the frame's height in
  every section frame; wide, flat drawings enlarged so all read at about the same size.
- **Publisher is a full specialization** beside Urban (decision 0041): fifth plate and page, README,
  `docs/architecture.md`. **Open:** add Urban to the app's specialization switch.

## Features stream — 23 November 2026 (website, second pass)

- **Orange back to the brand shade** for text too (owner's preference over the deeper, more
  readable shade); status tags have white text, as in the approved mockup.
- **Every section frame the same size:** when text and frame swap sides, the frame keeps the wider
  column.
- **Docs in the website's look** (owner-approved mockup, with the website's orange): Inter and
  JetBrains Mono, black and white, frosted callouts, cards and previous/next links, the
  square-marker sidebar, system chips for tabs, orange labels, dashes and section rules, headline
  full stops. `website/src/styles/curva.css`.

## Features stream — 23 November 2026 (website)

- **Orange as small signals** (owner's pick, option C): status tags, plate numbers, list dashes, a
  short rule above each section title, panel labels and the top-bar hint. In light mode, orange
  text uses a deeper shade (#A84F12) so small text stays readable; fills and rules keep #E0782F.
  Dark mode uses #F08A45.
- **Plate drawings normalised:** each drawing's viewBox is cropped to what it reaches over its whole
  animation, so all 24 fill their frame the same way, centred; `--lw` keeps line weights even.

## Features stream — 22 November 2026 (docs and GitHub)

- **Docs brought up to 0.1.5:** the Operations panel and its tabs, the specializations shown side by
  side, other file formats (DWG, DXF, SketchUp, STEP, meshes, PDF, SVG), meshes and SubD, the system
  save window; the stale roadmap link now points to the specialization pages and
  `docs/architecture.md`.
- **README** matches the website: motto, the four specializations with their status, 0.1.5 status,
  and a logo that switches to the white mark on GitHub's dark theme.
- **Open for the owner:** the app's specialization switch says **Publisher** (decision 0017) where
  the website and roadmap say **Urban**; the docs follow the app until the owner chooses. The repo's
  About description and website link can only be set by the owner.

## Features stream — 22 November 2026 (website, third pass)

- **Plate drawings on the specialization pages** (`POINT_MOTIFS` in `website/src/data/motifs.ts`), one per
  strong point, approved by the owner on the canvas. New plates: Urban "Street sections", Analysis
  "Views" and "Carbon"; Urban's "Visual scripting" plate removed. New headlines and paragraphs for
  most plates; every headline and sentence ends with a full stop.
- **Panel** on the right lines up with the top of the page title and keeps one height.
- **Section frames** (the empty "Screenshot to come" boxes) now show the plate's drawing, large and at
  full strength, until real screenshots exist (owner-approved).
- **Visual scripting shelved** (owner): `docs/architecture.md` (shared core, Urban row, M5) and the
  Rhino migration page updated. Urban is now parametric massing and streets; Analysis adds views and
  carbon.

## Features stream — 22 November 2026 (website, second pass)

- **Website now scrolls.** Each page opens with its stack, then has a section per plate below it
  (home: one per specialization, with a link to its page; specialization pages: one per strong
  point). Clicking a plate jumps to its section. The top bar stays in view.
- **Any window shape:** one column on phones, words beside the stack on squarish and upright
  windows, three columns on wide ones; the stack scales to its column and the window height.
- **Light and dark:** follows the system, with a button in the top bar; the choice is shared with
  the docs (same `starlight-theme` storage key). `public/assets/theme.js`.
- **Portuguese removed for now** (pages, docs locale); `public/_redirects` sends `/pt/...` to English.
- **Cache fix:** the pages' style and script addresses carry a content hash, after returning
  visitors got new pages with yesterday's cached stylesheet.
- **Line drawings on the home plates** (owner picked treatment C from the canvas mockups: large,
  faint, slow): `src/data/motifs.ts`. The specialization pages' plates have none yet.
- **Favicon** is now the black mark, or the white one when the browser is dark (`favicon.svg`).

## Features stream — 22 November 2026 (later)

- **Rhino parity:** part picking with Ctrl+Shift (#552), Alt-drag copies (#555), dragging picked mesh
  points and SubD cage points (#567), Box Diagonal/3Point/Vertical (#558), Sphere 3Point/4Point and
  Cylinder/Cone 2Point/3Point (#570), Torus 2Point/3Point/Diameter (#572; Rhino's second Diameter at
  the tube radius still to come, as options are one per name), and `StepDef::choice` for a choice of
  words at a prompt of its own, asked for by the mesh stream for Fill and Stitch (#574).
- **Checked against Rhino 8:** the comparison test grew to 61 cases (#554, #573, #578). Batch 3 found
  Shear sliding points along its reference where Rhino slides them square to it; fixed (#573).
- **The owner's files** (measured in Rhino 8 on them):
  - Hatches drew Curva's own pattern wherever the file's had its name (Plus, Single, Grid...), and
    Rhino's are other shapes; the file's pattern is now used (#576, #477). Dots are still left out.
  - Layout details came in at the inverse of their scale (a 1:100 detail at 100:1): Rhino keeps page
    units per model unit. A test file thought to be 1:50 is 50:1 in Rhino, which hid it. Back, Left and
    Bottom views and ones a hair off square came in as perspectives (9 of 53 in one file). Both fixed
    (#577, #478). Rotated plans, perspective lenses and per-detail clipping are still to compare.
  - An opened `.3dm` shows the views it was saved with (#580 in review, #479 step 2).
- Not tried by hand in the running app this session.

## Features stream — 22 November 2026

- **0.1.5 published** (21 November, late) at the owner's request without waiting for 08:00:
  https://github.com/curva3d/curva/releases/tag/v0.1.5 (notes `docs/releases/v0.1.5.md`, #549). Everything on
  `main` from all three streams went in; nothing was tried by hand in the running app.
- **From the owner's first impressions of 0.1.4:** typed sizes hold the preview (#518); Box and
  Rectangle take a typed length, width and height as measured in Rhino 8 (#533); Align rebuilt to Rhino 8
  (#535); Offset BothSides and Cap (#532); previews for every kind of object, with Scale1D and Scale2D
  scaling solids and blocks (#534); the selection report (#540) and selection menu (#545); guideline
  snapping (#546); Shift for squares (#544); options on their own row (#542); the gumball angle box
  (#519) and Shift snapping turns to 5° (#531); fast opening of large .3dm files (#525); Curva never
  looks frozen (#503).
- **Checked against Rhino 8 itself** (#538): 35 cases run in Rhino through the MCP and in Curva with the
  same inputs; all match. Rhino remembers options between sessions, so cases set them explicitly.
- **In progress:** Ctrl+Shift part picking and mesh/SubD parts for commands (#552, #485, #333); Alt-drag
  copies (#486). Waiting on the owner's description: the gumball stretch on a closed rectangle (#528)
  and Fillet on a polyline (#516). Plans in PR #492 await the owner's decisions.
- **Website redesign** approved by the owner and shipped: black and white, frosted glass, the
  motto "Every project starts with a curve." The home page is an exploded axonometric stack of
  the four specializations (mouse up pulls the plates apart, click one to enter); each
  specialization has its own page whose plates are its strong points (hovering one turns it black,
  lifts the plates above just enough to read it, and shows its text beside the stack).
  Download panel picks the visitor's system and the newest release's file. English and
  European Portuguese. New logo marks, favicons and social image; the docs header uses the new
  mark too (the docs keep their old colours for now). Mockups:
  https://claude.ai/artifact/Y3ZzbZDcP7QdiVn1LEH9Xd. The owner will list fixes next.
- **Website fixes:** the home stack now lifts the plates above the hovered one too, like the
  specialization pages. Firefox draws no blur on 3D-tilted elements, so its plates were clear glass
  showing the plates behind; it now gets a near-opaque frosted white instead.

## Features stream — 21 November 2026

- **New logo** (decision 0040, replaces 0022): the C/U curve, amber, tile-free with a floating shadow, in every
  icon size in `packaging/icons/` so the next release ships with it. Sources in `docs/design/brand/logo-3d/`.
  The website now has the new look too (see 22 November).
- **Curva 0.1.4 published** at the owner's request ("today at 8am … whatever is ready"): tagged on
  `main` at 08:00, installers for Windows, macOS and Linux out at 08:29
  (https://github.com/curva3d/curva/releases/tag/v0.1.4). Decision 0039 replaces 0038: 0.1.4 ships
  what was ready, and the rest moves to 0.1.5. Notes in `docs/releases/v0.1.4.md` (#466). Smooth
  SubD face colours (#467, another stream) merged after the notes and ships too, unmentioned.
- **Not checked by hand in the running app before release** (snapping, options panels, the new
  tabs): only the automated checks on the three systems.
- **SubD tab shown** (#464) now that SubD has commands; **owner's .3dm files**: capped elliptical
  tubes now come in as solids (#454); left are one hatch with a real gap in its boundary and two
  objects with a sliver face (#457).
- **Tidy-ups:** fields (#459), object descriptions and title block (#460), hidden lines' flat
  geometry (#463), the top bar's file label (#465). No file is over 800 lines now.

## Features stream — 20 November 2026

- **File format registry built (#391, code health fix 6)**, to the spec the owner approved today
  (`docs/specs/file-formats.md`, #405, both recommendations). Each format now describes itself once
  in its own crate and joins one list, gathered by the new crate `curva-formats`. The model carries
  the list; the file commands ask it and name no format. STEP export moved into its own crate,
  `curva-step`, and the shared meshing helper into `curva-document` (agreed with the mesh stream).
  The steps were #417 (pinned dialog lists), #418, #420, #423 and the last one, which takes the
  dialogs' lists from the registry and adds a check that `curva-commands` and `curva-app` depend on
  no format crate. Every dialog lists the same types in the same order. **New file formats can now
  be added** (FBX, USD, SketchUp export): each is one crate that joins the list.
- **Commands grouped by kind of geometry** (`docs/specs/command-groups.md`, approved by the owner
  today, #429). The code is filed as `nurbs/{curves,surfaces,solids,points}`, `mesh`, `subd`,
  `edit`, `organise`, `annotate`, `layouts`, `analyze`, `select`, `view`, `files`, each listing its
  own commands and its tab's buttons (#430, closes #422; completions keep their order through
  `commands/order.rs`). The top bar now shows **NURBS** (Curves, Surfaces, Solids), **Mesh**, then
  **Edit**, **Organise**, **Annotate**, **Layouts**, Analyze and Select; Modify is gone. SubD has a
  folder and a tab that stays hidden until it has commands (there are none yet).
- **SketchUp files in Import's dialog** (#427, the owner's choice), and **SketchUp Live Components**
  added to the smart-object references in `docs/architecture.md` (#428, the owner's note).
- **Size check at work:** it stopped `Export` and the app's start-up function from growing. `Export`
  was split, and `Open` shrank, so both left the exceptions list.
- **Tidy-up #392 done** (#434): `curva-dxf`'s 1,354-line `lib.rs` split into `export`, `import`,
  `ocs` and `units`, its six long functions in named steps; seven entries left the size list.
- **A command step can open an interface panel** (#436, closes #387 for the mesh stream): `Mesh`
  and STL/OBJ/PLY export ask for the mesh settings in the mesh panel (the mesh stream hooks it up in
  #440); scripts, agents and the dashed commands never see the panel. `StepDef::meshable()` takes
  only surfaces, solids and SubDs.
- **SketchUp import options like Rhino 8's** (#432, the owner's request through the mesh stream):
  faces can come in as **trimmed planes**, built straight from each face's loops and joined into
  solids where groups close (#437); the **SketchUp Import Options** dialog shows before a `.skp` is
  opened or imported, its choices kept in the settings (#443). Weld angle, Import curves, textures
  and Rhino's measured numbers follow in #444.

## Features stream — 19 November 2026

- **Code health review** (`docs/reviews/code-health-2026-11-19.md`, #402) and the owner's
  **tidy-up first** rule (#404). Tidy-up issues #391 to #401 opened. **Size check in CI** (#406):
  files over 800 lines and functions over 80 now fail; today's 5 files and 65 functions are in
  `crates/curva-size-check/known.txt`, which may only shrink. #401 (helpers out of
  `commands/mod.rs`) in #410.
- **More of the owner's `.3dm` files come in:** surfaces of revolution whose angle ended a rounding
  short (#386, 72 solids); plane faces only a rounding wide (#389, 35 of 37 "status 1007" solids);
  solids where three faces meet at an edge (#403, 4 solids); zero-length lines named as such
  (#385). Left: 2 solids with status 1007, 1 "parts do not meet end to end", 1 "tolerance not
  finite", and the two big files' single huge solids that one core builds alone.
- **View picker complete** (#390): Back, Left, Bottom and Two-point, and the lens in mm or degrees.
  Saved views keep a lens field (#384); the display stream fills it.
- **Waiting on the features stream:** #387 (the mesh stream asks for a command step that opens the
  mesh panel).
- **Big drawings open 2 to 8 times faster** (#379, #317 part 4; the owner's choice, decision 0037).
  Curva carries a patched copy of solidcore's `solidcore-ops` that gives each thread its own engine,
  so opened solids, plan cuts and hidden lines are worked on every core. The owner's largest test
  file opens in 377 s instead of 902 s, the 626 MB one in 22 s instead of 189 s, with exactly the same
  objects. Offered upstream as tangency-labs/solidcore#3358; the copy is deleted once solidcore has
  the fix and the tests and timings pass on it (#381). Timings in `docs/performance.md`.
- **Meshes and SubDs stretch, deform and sit in stretched blocks** (#376): ScaleNU, cage edits,
  the gumball's stretch, the deforming commands and block placements now move their points.
- **SketchUp files open** (the owner's choice: OpenSKP's pure-Rust reader, MIT, taken from its
  repository at a fixed commit; SketchUp's own toolkit may not ship with Curva). New crate
  `curva-skp`; `Open` and `Import` read `.skp`. Faces come in as meshes (one per tag and material in
  each component or group), components as blocks, top-level groups as grouped objects, tags as layers,
  materials as colours, loose edges as polylines; SketchUp's inches in the file's unit. The owner's
  22 MB SketchUp 2014 test file opens in 1.6 s (54 blocks placed 5,364 times, 161 groups, 168 meshes,
  7 layers; 7 hidden faces left out). Faces' own tags in files from before SketchUp 2021 are not named
  by OpenSKP; they take their group's tag, and the report says so. The mesh stream adds SketchUp
  export to the same crate later.

## Features stream — 18 November 2026

- **Meshes and SubDs are shapes in the document** (#266, for the mesh stream). `Shape` has two new
  kinds, `Mesh` and `SubD`, holding `curva-mesh`'s types; `.curva` files save and open them, and older
  files open unchanged. Every place that handles each kind of shape now says what a mesh or SubD does:
  they move, turn, count, show in `What` and have their box; a SubD's cage gives its edges.
  - **`.3dm`:** meshes and SubDs now come in and go out instead of being left out. A mesh with hard
    edges is written with its points split along them, as Rhino stores its own box (Rhino keeps one
    normal per point); welded back, it is the same mesh. New tests on both sides.
  - **Not yet:** stretching (ScaleNU, cage edits, placements that stretch) refuses or skips them until
    the mesh crate can deform; Properties shows nothing for them yet (#270 part 2). Drawing and
    printing them are the display stream's (#267, #324). Until then a mesh read from `.3dm` is kept in
    the document, and saved again, but not drawn.

## Features stream — 17 November 2026

**Later on 17 November:**

- **Dimensions that follow their geometry: the owner chose option A** (decision 0035, #294). A dimension
  remembers the object, and the place on it, that each of its points snapped to.
  - Merged #295 (the tie) and #300 (dimensions keep their ties and follow). If the object moves or changes,
    the dimension follows, and moves whole when both points moved the same way. If the dimension is moved
    by itself, it lets go, as in Rhino. If the object is deleted, the dimension stays. Ties are saved in
    `.curva`.
  - **Waiting on the display stream (#296):** snaps must report which object and place they landed on.
    Until then, no dimension drawn in the app gets a tie. When #296 lands, I add the small hand-over in the
    app.
  - Later (in #294): radius, diameter, arc length and angle dimensions; copies keeping ties; dimensions
    through details.
- **Rhino files never crash Curva:** #179 is closed. Merged #291 (long functions in named steps, checked
  identical) and #292 (a test that opens damaged copies of every example file). A longer run, every file at
  40 places, found no crash.
- **Interface tidy-up (#178):**
  - Merged #298 (part 1). The toolbar icons are drawn in 31 short functions in ten files by subject, and
    every icon was checked to draw the same shapes as before. The Layers table and Properties panel are in
    named parts, and `layout.rs` is split.
  - Part 2 in review: panel frames, title row, resize handles, Annotation Styles, Layouts, General
    settings, assistant panel, Print panel, viewport mouse handling, gumball.
  - Left until the display stream's open pull requests land: `viewports.rs`, `main.rs`, `sheets.rs`,
    `top_bar.rs`, `benchmark.rs`.
  - No before-and-after screenshots: the owner declined screen control. The icon comparison and the tests
    stand in.
- **Tidy-ups finished:**
  - #175 closed (#302): one shared "objects given, or the selection" step for 31 commands.
  - #176 closed (#304): the kernel's main file split by subject; `making2` and `surface_ops2` regrouped by
    subject; `hidden_lines` in named steps, its output checked identical.
  - #178: part 2 merged (#301). The rest, in files the display stream changes often (`viewports.rs`,
    `sheets.rs`, `main.rs`, `benchmark.rs`), is handed to the display stream as #303.
- **Live plans (spec `live-plans.md`):**
  - Step 2 merged (#307, closes #202): every mark on a page names the object it came from.
  - Fixed on the way (#309, closes #308): plans drew solids lying wholly above the clipping plane.
  - Step 3 (#315, #203): the test house's plan is down from 0.32 s to about 0.2 s, its drawing
    identical. *Large* does not finish (edges 60–78 s, crossings over 12 minutes).
  - The owner's decision: *Large* first, then step 4 (#317). Part 1 merged (#341): crossings 700 s → 2 s,
    edges 78 s → 7 s. Part 2 merged (#347): *Large* finishes, 122 s. The owner (18 November): keep on
    *Large*, drawings open all the time in architecture work. Part 3 (in review): 122 s → 26 s, the house
    and hidden-line scenes identical. Explored: a solidcore patch letting each thread run on an engine
    of its own (written and tested locally, not published), for cutting on every core.
- **Next (features):** *Large* part 4 (the engine patch, once the owner agrees to publish the fork and
  the upstream issue); then Live plans step 4 (#204); the tie hand-over once #296 lands; Make2D fills
  behind other objects.


**The repository moved** from `V:` to `E:` (an external SSD, a ReFS Dev Drive) on 16 November: it is at
`E:\curva`, worktrees at `E:\curva-<issue>`.

**Milestone 3, point 7 (dimensions):** merged (#264): DimArcLength's `Partial` (two points on the arc) and
`Leader` (a radial arrow from the dimension to the arc, offered for a turn over a quarter, as AutoCAD), both
ways in DXF and DWG; the command is on the framework. Annotation made by any framework command now previews as
drawn.

**Section styles (`layouts.md` §3):**
- Merged (#280): section styles on objects, layers and clipping planes (a fill, none or a colour, and an
  optional hatch pattern with scale and rotation), worked out in Rhino 8's order (object, layer, plane) and
  saved in `.curva`. `SectionStyle` (alias SectionHatch) sets them: `Fill`, `Hatch`, `Pattern`, `Scale`,
  `Rotation`, `Layers`, `ByLayer`. Rhino 8 has no such command (it sets them in Properties); checked in Rhino 8.
  The framework gained *name* options (typed, checked against the command's list, remembered).
- In review (#283): Make2D fills cut faces seen face-on with the section style, as hatches under the lines.
  Not yet: a fill partly behind other objects is drawn whole; a cut another chosen plane crosses is not filled.
- In review (#286): the views' solid fills follow each solid's style (its own, its layer's, the plane's).
- Asked of the display stream (#284): hatch patterns on cut faces in the views.

**Tidy-ups:** merged #277 (#177: the document's main file split into object, linetype, layer and state files)
and, inside #264 and #280, the annotation file split by kind and the command framework's file split. Make2D is
now a folder with `make()` in named steps (in #283).

**Owner's decision (17 November):** dimensions follow their geometry by option A, attach to the object
snapped to (see above).

**Next (features):** `.3dm` section styles both ways (Rhino 8 keeps them on objects and layers); Make2D fills
behind other objects; DimArcLength done, so the remaining dimension work is the decision above. Tidy-up #178
(icons and long panels): the icon file is 2,100 lines.

**Machine note:** builds share one folder, `E:\curva-target-features`, outside the worktrees, so removing a
worktree never deletes it; link steps run `-j 4` (more ran out of memory with other streams building).

## Features stream — 16 November 2026

**Owner's instruction (15 November 2026):** work that relies on the display is paused while a new display
architecture is weighed: drawing objects' own colours and the document's linetypes (#170), Technical and Hidden
views, shaded details, and PNG output from the viewport. Work on files, commands, documents and the kernel goes on.

**Interoperability gaps (`drawing-output.md` §7, decision 0023):**
- Merged (#209): DXF and DWG ellipses both ways, exact (ELLIPSE entities, whole or in part). The kernel gains
  `Curve::elliptical_arc` and `Curve::as_ellipse`, which also recognises Rhino's ellipses, written as rational
  splines. Rhino 8 reads Curva's ellipses with the same centre, radii and ends.
- Merged (#211): DXF and DWG MLEADERs come in as leaders with their note. Rhino 8 skips MLEADERs, so it cannot
  check this.
- Merged (#210): a detail's hidden layers as the DXF and DWG viewport's frozen layers, both ways; a Rhino 8
  file reads with the same layer hidden. Rhino reading Curva's layouts could not be checked: Rhino only brings in
  layouts when it opens a DXF, which closes a scripted Rhino slot.
- Merged (#212): `.3dm` Rhino 5 annotation (notes, linear, aligned, radius, diameter and angle dimensions,
  leaders), matched to what Rhino 8 reads back from a Rhino 5 file. Its style table came in #229.
- Merged (#214): DXF and DWG objects' user text both ways (Rhino's XDATA), and block attributes read as Rhino
  reads them (user text on the instance, notes where shown). Rhino 8 reads Curva's user text.
- Merged (#216): ordinate dimensions (`DimOrdinate`, X or Y from a base point, with Rhino's kinks) in `.3dm`,
  DXF and DWG; Rhino 8's own files read with the same values. AutoCAD draws its own jog, so DXF does not carry
  the kinks.
- Merged (#229): `.3dm` Rhino 5 annotation styles (the style and font tables): dimensions and leaders on their
  styles, notes on the first style, as Rhino 8 reads them.
- Merged (#231): `.3dm` a note's own height and alignment go out as Rhino's override of its style (no more
  "Plans 7 Centre" styles); Rhino 8 reads Curva's note on its style with the override.
- Merged (#232): DXF and DWG MLEADER block content comes in as an instance of the block where the MLEADER puts it.
- Merged (#233): DXF and DWG angles by three points come in as angle dimensions (as Rhino 8 reads them), jogged
  radii as plain radius dimensions (Rhino 8 skips them). Arc length dimensions came in #247.
- Merged (#238): DXF and DWG splines given only by fit points come in as Rhino 8 reads AutoCAD's: a cubic
  spline with knots at the points' spacing (chord, square root, uniform), the end tangents as derivatives and
  natural ends otherwise. New kernel `Curve::fitted` on solidcore's `cubic_spline_interp`; only the natural end
  derivatives are Curva's own (solidcore has none). Seven Rhino 8 imports agree to about 1e-12. A closed one
  stays on Curva's own interpolation: Rhino 8 reads it open and AutoCAD's shape is unchecked.
- Merged (#247): arc length dimensions both ways in DXF and DWG (ARC_DIMENSION; a partial one's leader is not
  carried). Rhino 8 skips them and has none, so `.3dm` takes them as their plain drawing, grouped.

**Milestone 3, point 7 (dimensions):**
- Merged (#241): DimCurveLength, DimArea and DimVolume as Rhino makes them: text or a leader holding the
  `CurveLength`, `Area` or `Volume` field, so the value follows the object. In `.3dm` those fields now name the
  object by its Rhino id (Rhino 8 works them out) and come back naming Curva's number; before, they went out as
  fixed numbers.
- Merged (#247): DimArcLength and Curva's arc length dimension, drawn as AutoCAD's DIMARC (Rhino 8 has no such
  command): parallel extension lines under a quarter turn, from the centre otherwise, the arc symbol over the
  value. AutoCAD's `Partial` and `Leader` options are not there yet.

**Milestone 3, point 9:** merged (#213): `HatchPatterns` loads a `.pat` file's patterns into the model
(`;%UNITS=INCH` files turned into millimetres). Merged (#219): `SetHatchBasePoint` moves where hatches' patterns
start.

**Milestone 3, point 11 (Make2D):**
- Merged (#254): four-view drawings, `Projection=ThirdAngle` and `FirstAngle`: top, front, right and perspective
  lined up by drafting convention, gaps a tenth of the largest view, lower left at the origin. The perspective is
  Rhino 8's standard Perspective direction drawn flat (the document keeps no camera per viewport). Rhino's own
  spacing is unchecked: its four-view comes only from its dialog.
- Merged (#257): `GroupOutput` and `MaintainSourceLayers` (`Make2D::Visible::Curves::Walls`).
- Merged (#258): annotation lying flat to a view is copied into that view's drawing on
  `Make2D::Visible::Annotations`; annotation standing across a view is left out for now.
- Merged (#261): clipping planes chosen with the objects cut the drawing (solids by the engine's split, curves
  where they cross); `ClippingPlaneIntersections` draws the cuts on their own layer. No section fill yet.
- Merged (#260): DimArea and the `Area` field measure hatches (what they fill).

**Next (features):** dimensions that follow their geometry (needs a decision: Rhino links a dimension to what it
snapped to, but the viewport's snaps carry no object, and changing them is display work; the alternative is to
link points that coincide with an object's snap points); DimArcLength's `Partial` and `Leader`; Make2D's section
fills. Meshes in DXF and DWG need the owner's decision first: Curva has
no mesh objects.

## Features stream — 15 November 2026

**Licence (decision 0025, owner's decision in chat):** the application crates (`curva-app`,
`curva-commands`, `curva-viewport`, `curva-mcp`) are now GPL-3.0-or-later with a plugin exception
(`LICENSE`, `PLUGIN-EXCEPTION.md`); the libraries stay MIT OR Apache-2.0. A permissive crate must never
depend on a GPL one. Release packages now ship `LICENSE` and `PLUGIN-EXCEPTION.md`.

**Milestone 3, point 5 (title blocks, scale bars, sheet index, revisions):**
- Merged: document and layout user text and notes (#128): `SetDocumentUserText`, `GetDocumentUserText`,
  `SetLayoutUserText`, `Notes`, and the `DocumentText`, `LayoutUserText` and `Notes` text fields.
- Merged (#133): `TitleBlock`, `ScaleBar`, `SheetIndex`, `Revision`. The title block is grouped lines and text
  with fields (ISO 7200-style in an ISO 5457 border, or ANSI); scale bars, the sheet index and revision
  tables are annotation worked out from the document, so they follow detail scales, layouts and new
  revisions. Checked on a printed PDF.

**Known gaps:** scale bars and tables have nothing to edit in
Properties yet; built-in title blocks are one design per standard, not one per sheet size.

**Milestone 3, points 14 to 16 (export):**
- Merged (#134): SVG export of layouts through Export (`.svg`), one file per layout.
- Merged (#142): DXF and DWG (new crate `curva-dxf` on `acadrust`, MPL-2.0 exception added to `deny.toml` and
  `about.toml` as decision 0021 approved). Export, ExportSelected, Open and Import take `.dxf` and `.dwg`:
  curves, points and layers (colour, print width, on, locked, sublayers as `Parent$Child`), the unit.
  Text, dimensions, hatches, blocks, solids and layouts were left out and reported.
- Merged (#145): DXF and DWG text (TEXT out, TEXT and MTEXT in, fields worked out), hatches (outlines and
  pattern lines; unknown patterns come in with the drawing) and blocks (definitions, nested, and INSERTs).
- Merged (#159): DXF and DWG dimensions (DIMENSION entities with their `*D` drawing blocks) and leaders, both
  ways; Rhino 8 reads them with the same values.
- In review: DXF and DWG layouts with their viewports, both ways (Rhino's layout DXF reads in place).

**Milestone 3, `.3dm` round trip of drawing objects** (`drawing-output.md` §5):
- Merged: dots (#146), hatches with the hatch pattern table (#147), Rhino's notes read (#149), Curva's notes
  written with annotation styles (#150). Each checked by opening Curva's file in Rhino 8.
- Merged (#152): linear, radius, diameter and angle dimensions and leaders, both ways.
- Merged (#156): layouts and details, both ways.
- Merged (#169): document user text, layout user text and notes, both ways; the `DocumentText`,
  `LayoutUserText` and `Notes` fields stay fields for Rhino (a layout named by number goes out as its
  page id and comes back as a number). Checked in Rhino 8 both ways. Rhino writes layout user text
  only when plug-in data is saved (`SaveSmall` with `SavePlugInData=No` drops it).
- Merged (#171): linetypes and objects' own colours both ways in `.3dm`, DXF and DWG. The document gains
  object colours (`ObjectColour`, a Colour row in Properties) and linetypes of its own that files bring
  (with their patterns, offered in the Linetype command and drop-downs). Linetype lengths are paper
  millimetres, as in Rhino and printing; DXF lengths convert to drawing units. DXF and DWG import also
  takes layers' on, locked and line weight. Checked in Rhino 8 both ways. Drawing the colours and the
  document's linetypes, and dashes at paper size, is the display stream's (#170).
- Merged (#181): `.3dm` annotation styles by name with their font, text height, arrow size, text gap,
  extension lines and decimals (`ON_DimStyle` 1.2 with an `ON_Font` record); notes and dimensions read
  keep their style. Checked in Rhino 8 both ways.
- Merged (#188): `.3dm` details keep their display mode (Rhino's standard modes) and lock.
- In review (#191): layers turned off in a detail stay off in it (`ON__LayerExtensions`; Rhino names a
  detail's viewport by the detail object's id). Checked in Rhino 8 both ways.
- In review (#184): DXF and DWG annotation styles as text styles (TrueType family) and dimension styles
  (sizes, decimals, text style by handle). Checked in Rhino 8; an AutoCAD check is still to come.
- Notes for the next session: Rhino slots sometimes fail to start or close on the first script; a
  retry works. A slot keeps styles between imports, so check each import in a fresh slot.
- Merged (#158): scale bars and tables to `.3dm` as their plain drawing; fields only Curva can work out written as
  they read.

**Owner's decision (0023, 15 November 2026):** finish all of Milestone 3 before 0.1.3, and close every
interoperability gap for `.3dm`, DXF and DWG (`drawing-output.md` §7). Technical and Hidden views are asked of the
display stream (#164).

**Next (features):** the interoperability gaps; arc length and curve length dimensions and dimensions
that follow their geometry; `.pat` hatch patterns, gradients, base point; printing the model or a view and to PNG;
Make2D four-view drawings, clipping cuts, annotations and source layers. Earlier list: Properties for scale bars and
tables. Known: Rhino's own DXF export writes a detail's view height as paper height ÷ scale, against AutoCAD's
reference; Curva follows the reference, so a Rhino DXF's detail scale reads inverted.

**Note:** the website's Cloudflare build (`Workers Builds`, from #155) fails on pull request branches. It is not a
required check, and pull requests that touch no website files merge without it.

## Current state — 8 November 2026

**Milestone:** M0, groundwork and kernel evaluation.

**Done**
- Architecture draft v0.9 written by the owner (`docs/architecture.md`).
- Agents work through the owner's GitHub account and merge their own work once checks pass (decisions 0005 and 0007).
- Starter repository prepared: rules, decision notes, M0 kernel evaluation spec, issue list.
- One-time GitHub setup finished: https://github.com/curva3d/curva, with `main` protected and the
  17 M0 tasks in https://github.com/curva3d/curva/milestone/1.
- The kernel test list grew from 25 to 31 operations, chosen by the owner after comparing it with
  Serpentine3D's commands (#19).
- The owner confirmed the 31-operation list is final and approved; #8 is released.
- Dev Drive and Rust toolchain set up (#2). The repository was at `V:\curva` (at `E:\curva` since 16 November 2026).
- Rust workspace skeleton (#3).
- Automated checks on Linux, Windows and macOS, required on `main` (#4).
- Claude Code hooks: format and lint after edits, tests before finishing, risky commands blocked (#5).
- The 31 kernel test cases as neutral files, and a harness to run them (#8), in `evaluation/`.
- A check that flags weakened tests on every pull request (#6). It is deliberately not a required
  check, so a change the owner has agreed to can still be merged.

**In progress**
- Milestone 1, first slice (`docs/specs/m1-first-slice.md`, approved by the owner): 12 commands, viewport and window built. The owner is trying it by hand.

- First hand-testing round (9 November 2026): command autofill, quick clicks no longer lost, window and crossing box selection, Shift adds and Ctrl removes. Orbit no longer waits for the display (31 ms to 2 ms between frames); it may still feel laggy over Remote Desktop, whose display runs at 32 Hz. Whether that is the connection is not settled: the owner can compare with Rhino over the same link or use Parsec.

- Object snaps (End, Mid, Cen, Int, Perp, Near), ortho and grid snap (`docs/specs/m1-snaps-and-ortho.md`). `New` now asks before discarding a model. With 5,000 circles a frame takes about 2.4 ms and snapping about 1 ms (`--orbit-benchmark --curves 5000`). The owner is trying it by hand.
- Four viewports with Top, Front, Right and Perspective views, each on its own plane (`docs/specs/m1-four-viewports.md`). The owner is trying it by hand.
- Rotate, Scale, Mirror, Arc and Rectangle (`docs/specs/m1-transforms-arc-rectangle.md`). A curve can snap to itself while being drawn, circles sit on any plane, and Curva opens on Perspective.
- Live previews for every command that changes geometry, drawn one way (rule in `AGENTS.md`).
- NURBS curve storage (decision 0012).
- Array and Join (`docs/specs/m1-array-join.md`).
- Mixed curves (decision 0013), Explode, and 0 allowed as an Array count.
- Split and Trim: cutters, then click the part to remove, as Serpentine3D and Rhino do.
- Offset and Fillet (`docs/specs/m1-split-trim-offset-fillet.md`).
- `CPlane` for custom construction planes; typed coordinates now follow the plane, and `w` means world.
- Fillet now works on arcs and polyline segments as well as lines.
- Gumball with move and turn handles (`docs/specs/m1-gumball.md`).
- Layers and properties panels (`docs/specs/m1-layers-properties.md`).
- Selection, hide and show, measuring, Flip, CloseCrv and ArrayPolar.
- Display modes: Wireframe and Shaded for each viewport, from `SetDisplayMode` or by clicking the viewport's title. Perspective starts shaded, as in Rhino.
- Ellipse, Chamfer, Rotate3D, Scale1D and Scale2D.
- Point objects, Divide, ArrayCrv and Orient.
- Rebuild.
- History on Mirror and Offset (`docs/specs/m1-history.md`).
- MCP server, first part (`docs/specs/m1-mcp-server.md`): `curva --mcp`.
- Rhai scripting is finished but held on the local branch `m1-rhai-scripting` (decision 0014), because Rhai 1.27.0 still requires `smartstring`.
- MCP connected to the open window, behind the Agent access checkbox, with approval of destructive actions.
- SelCrv, SelPt and BoundingBox.
- Names, SelName, SelLayer, SelDup, Isolate and ZoomSelected. Agent access starts on.
- SelLast, SelPrev, Area, SetPt, ProjectToCPlane, Zoom (window, in, out, target, extents, selected) and
  NamedView (saved in the file, outside undo). Agent pictures now show the window's last-used viewport.
- Agent approval errs on the safe side: an answer that reads like a guarded command (`save` in NamedView)
  also asks the user.
- FilletCorners, TweenCurves (closed curves are lined up first so tweens do not twist) and Orient3Pt.
  Option words can be shortened to any start no other option shares, as in Rhino (`c` for Close).
- Control points (`docs/specs/m1-control-points.md`): PointsOn (F10) and PointsOff (F11), clicking and boxing points, Move, the gumball and SetPt on picked points, InsertKnot (also InsertControlPoint), RemoveKnot, RemoveControlPoint (and Delete with points picked) and Smooth. The owner is trying it by hand. Known gap: pictures made with `--picture` do not show the point squares yet.
- Dir: arrows show which way the chosen curves run; click a curve to flip it, or type Flip for all.
- The built-in assistant panel is postponed by the owner (10 November 2026); its draft is in `docs/specs/m1-assistant-panel.md`.

**Milestone 2 started early, at the owner's choice (10 November 2026):** first surfaces, `docs/specs/m2-first-surfaces.md`, approved with Sweep1 and the booleans added.
- Surfaces and solids in the model and in files (older files still open), drawn by their edges, and moved, turned, scaled, mirrored, copied, hidden and put on layers like curves. `Box` makes the first solids. The properties panel shows a solid's volume or a surface's area.
- Shaded display: faces lit from the camera with a little light from above, dark edges on solids, depth in every view (flat views included). Pictures made with `--picture` and for agents are shaded too. Solids are meshed once and kept until they change.
- `ExtrudeCrv` (options Solid and BothSides, distance remembered) and `PlanarSrf`. As in Rhino, an outline and the closed curves inside it become one solid or surface with holes, and separate outlines make separate objects.
- `Revolve` (axis by two points, any angle up to a full turn; a closed curve turned part way is closed at its ends), `Loft` (through the curves in the order they were made, ends left open) and `Sweep1` (rail first, then cross sections; one curve selected beforehand is taken as the rail).
- `BooleanUnion`, `BooleanDifference` (solids to cut from, then solids to cut with) and `BooleanIntersection` (two sets). As in Rhino, the solids used are replaced by the result. Combining turned and moved solids works, and the result can be moved and combined again.
- The commands of `docs/specs/m2-first-surfaces.md` are all in. The owner is trying them by hand.
- Speed with solids (`--orbit-benchmark --solids 500`, RTX 3060): orbiting 500 cylinders takes 3.5 ms a frame (4.2 ms at worst); with 5,000 circles as well, 5.3 ms (7.3 ms). Meshing happens on all cores; opening a model of 500 cylinders spends about 3.5 seconds meshing them once.
- Surface tools (`docs/specs/m2-surface-tools.md`, approved 11 November 2026): `Pipe` (Cap and Thick options) and `OffsetSrf` (Solid option). **Cap is blocked** (#67): the engine sews caps on but leaves the space inside empty; three approaches tried, written up in the issue.
- Bodies are now stored in the engine's native format, which reads back every body tried, where the portable record failed for some (a thickened sheet; a box turned then moved).
- Measuring a solid's volume aims for six significant figures, and the properties panel measures once per change, as a curved solid takes about half a second.
- Picking edges: while a command asks for edges, clicking near an edge picks it (Shift adds, Ctrl removes, a window or crossing box picks many), and picked edges show thick and yellow. `FilletEdge` and `ChamferEdge` round or bevel them, with a live preview and the size remembered; the solid keeps its id, layer and name.
- Picking faces works the same way (a picked face is tinted yellow). `Shell` hollows a solid to a wall thickness, opening the picked faces, with a live preview.
- The surface tools spec is done apart from Cap (#67). The owner is trying them by hand.

**Closing Milestone 1** (`docs/specs/m1-closing.md`, approved 12 November 2026):
- `Curve` (control points, `Degree` remembered, `Close` makes a smooth closed curve), `ScaleNU` (three factors along the construction plane, `Copy`; solids too, round faces become NURBS), `SelSrf` and `SelSolid` (they add to the selection, as in Rhino; `SelCrv` and `SelPt` still replace it), and `Volume` (six significant figures). Telling a solid from a surface now reads whether every edge is shared by two faces instead of measuring the volume.
- Selection filter: `SelFilter` shows a row in the status bar, Points · Curves · Surfaces · Solids · Disable; clicking and boxing pick only the kinds ticked. `SelFilterToggle` (or Disable) turns it off and on and keeps the ticks. The `Sel…` commands ignore it, as in Rhino. Whether a body is a closed solid is worked out once, when it is meshed.
- Ghosted display: a third mode beside Wireframe and Shaded, from `SetDisplayMode` or the viewport title. Faces are drawn at half strength over the lines, so edges behind them show dimmed and edges in front stay sharp. Pictures made with `--picture` are ghosted when the script runs `SetDisplayMode Ghosted`; agent pictures follow the viewport.
- Autosave: every 5 minutes, if the model changed, a copy goes to `Curva/recovery` in the user's app-data folder (`%LOCALAPPDATA%` on Windows, `~/Library/Application Support` on macOS, `~/.local/share` on Linux), named by process so two Curvas do not clash, with the model's own file noted beside it. A normal close deletes it. At the next start a copy left behind is offered back; restored, it saves to its original file. Saving a file now writes beside it and renames, so a failed save never leaves a half-written file.
- File format measured (`docs/decisions/0015-curva-file-container.md`): on the test scene, a zip package is as fast as today's JSON (about 25 ms to save or read) and 13 times smaller; redb was slower and larger. The owner chose the zip package, still named `.curva`: files are now a zip holding `model.json`, and the older JSON files still open.
- Both solidcore bugs reported, with the owner's approval and without mentioning Curva: tangency-labs/solidcore#3265 (a turned box's record is refused) and #3266 (stitch with caps leaves no solid, which blocks Cap). Both checked at solidcore's latest code; texts in `docs/upstream/`.
- The closing spec is done. The owner is trying it by hand.

**Floating panels** (`docs/specs/ui-floating-panels.md`, approved 12 November 2026): the viewports fill the window under floating panels with rounded corners: command tabs at the top (Curves, Surfaces, Solids, Operations), Layers and Properties on the right, and a frosted command bar at the bottom with the drawing aids and, on the right, the agent connection. A focus mode slides them away, and users can move and dock panels. The blur is Curva's own, following SolidCraft's method.
- Steps 1 and 2: the panels float over the viewports with rounded corners and shadows, laid out by a layout model (`crates/curva-app/src/layout.rs`) that already allows any panel to dock to any edge or float; the arrangement is kept in `Curva/layout.json` in the user's app data. The command tabs run their commands (a running one is ended first). Focus mode: the arrow tab at the top centre or F12 slides the panels to their edges, leaving a strip; hovering a strip peeks, clicking it brings that panel back; typing brings the command bar out. The viewports sit in the area the panels leave free; drawing them under the panels comes with the glass (step 4).
- Step 3: each panel has a grip at its top-left. Dragging it moves the panel, the place it would land lights up, and dropping it near an edge docks it there (innermost on that edge), elsewhere it floats. Floating panels resize from their bottom-right corner. Right-clicking a grip offers Reset layout. Every change is saved at once.
- Step 4: the command bar is frosted glass. The viewports now draw into a window-sized texture during egui's prepare step and are copied to the screen; the glass blurs its part of that texture (dual Kawase, two levels, Curva's own code in `crates/curva-viewport/src/glass.rs`) and draws it under its tint, rounded to its corners. Viewports reach under the glass bar so the model shows through it. On a software graphics adapter the blur is off and the tint alone shows. Orbit benchmark (5,000 circles, 500 solids, RTX 3060): median frame gap unchanged at about 6.7 ms; work per frame up about 0.5 ms.
- The floating panels spec is done. The owner is trying it by hand.

**Released 0.0.3** (12 November 2026, the owner asked for it): Milestone 1 complete and the floating panels.

**Second round of interface work** (the owner's feedback on 0.0.3, `docs/specs/feedback-2026-11-12.md`; choices in decision 0016). Order: the command framework (`docs/specs/command-framework.md`), picking, snaps and undo (`picking-snaps-undo.md`), the look and layout (`panel-system.md`, then `ui-look-and-layout.md`), a Rhino-style gumball (`gumball-rhino.md`), then logo variations (`logo-variations.md`). **Specs approved by the owner on 12 November 2026**, with every panel frosted glass by default (Glass or Solid in Settings, kept light on the machine). Building the command framework first.
- Command framework, parts 1 and 2: typed `25`, `<30` and `25<30` for every point measured from a base; heights and extrusions follow the mouse along their direction (`Request::along`); a crosshair and a cursor tag for point steps; previews in the accent orange. Commands can now be written as recipes (`crates/curva-commands/src/recipe.rs`): options in Rhino's style, remembered between runs, steps that can change with a mode, one `make` for preview and result. Line (`BothSides`), Arc (centre, typed end angle, `StartPoint` three-point) and Box (`Center`, `BothSides`, Enter uses the width, height following the mouse) are on it. `docs/commands/rhino-reference.md` starts with them, and a test keeps it and the code in step. `AGENTS.md` says how to write a command.
- Command framework, part 3: ghosted solid previews. Commands can hand the surfaces and solids they would make to `Command::preview_bodies`; the viewport draws them see-through in the accent orange in every display mode (`curva_viewport::ghost_faces`), meshed once while they stay the same. Recipes do it from their `make`, and FilletEdge, ChamferEdge and Shell show the rounded, bevelled or hollowed solid.
- Rhino audit (framework step 3): `docs/commands/rhino-reference.md` now has a row for all 100 commands, written from the Rhino 8 help pages: Rhino's steps, its options, which Curva has, and the status. SelName, SelLayer, SelDup, SelFilter and SetDisplayMode could not be read there and are marked to complete from Rhino. A test checks that every command has a row.
- Curves tab on the framework (step 4): Line, Polyline (`Close`, `Undo`), Curve (`Degree`, `Close`, `Undo`), InterpCrv (`Close`, `Undo`), Circle (`2Point`, `3Point`, `Diameter`), Arc, Ellipse (`Diameter`, `Corner`), Rectangle (`Center`, `3Point`), Point, Offset (`Distance`, `ThroughPoint`, `BothSides`), Fillet (`Radius`) and Chamfer (`Distances`). A number typed at Offset's side prompt or at Fillet's and Chamfer's picks sets the distance or radius, as in Rhino. The framework gained finishing options (`Close`), `Undo`, whole-number and length options that refuse bad values, picks on curves, and results that keep their source's layer and history.
- Operations tab on the framework: Move (`Vertical`; picked control points still move instead of objects), Copy (`Vertical`, `InPlace`; each copy is placed at once, as in Rhino), Rotate, Scale and Mirror (`Copy`; Mirror also `XAxis` and `YAxis`), Array, Join, Explode, Split, and the three Booleans (`DeleteInput`). Their previews now show solids ghosted (outlines only past eight solids, to stay smooth). Trim stays as it was for now: it changes the model pick by pick, which the framework cannot state yet.
- Surfaces and Solids tabs on the framework: PlanarSrf, ExtrudeCrv (`Solid`, `BothSides`, `DeleteInput`; Enter uses the last distance), Revolve (`FullCircle`, `DeleteInput`), Loft, Sweep1, OffsetSrf (`Solid`, `DeleteInput`), Pipe (`Cap`, `Thick`, `Diameter`), FilletEdge, ChamferEdge and Shell (`DeleteInput`). The framework gained remembered defaults that Enter gives back, edge and face picks, a single-object step, and answers a recipe can send back to be asked again. Volume, a measurement, stays as it was. The remaining commands (off the tabs) move later.

**Picking, snaps, undo and navigation** (`docs/specs/picking-snaps-undo.md`): a click anywhere on a face selects its surface or solid, the nearest winning, with curves and points still winning within their few pixels; a crossing box also takes surfaces and solids whose faces it touches. In shaded and ghosted views a snap point hidden behind a face is not offered. Resting on a snap point for half a second holds it (up to eight): it sends out dashed guidelines along the plane's X and Y and at 45° (not with ortho), and the pointer snaps where guidelines cross, where they cross objects, and midway between held points, marked in ArchiCAD's symbols. Resting again lets go; the end of the command lets all go. Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z undo and redo even while the command line has focus (unless it holds typed text), and an undo brings back the selection as it was. `UndoView` and `RedoView` (Alt+Z, Alt+Shift+Z) step through each viewport's recent views. Ctrl + right-drag zooms about where the drag began.

**Panel system** (`docs/specs/panel-system.md`): the interface is now made of pieces (the command tabs, Layers, Properties, Command, Agent), each in a panel alone or with others as tabs. Every panel shows its name centred along its top, or a tab per piece with the showing one in the accent; the name or tab is the grip. A V at the end of the title hides the panel, leaving a tab on its edge with its name along it (running upwards on a side); hovering peeks, clicking brings it back. Dragging a panel over another lights it orange and merges them on drop; dragging one tab out makes that piece a panel of its own. Floating panels settle on a 24-point grid, line up with nearby edges within 12 points and never overlap. Panels sit 24 points apart; the command bar is compact and centred at the bottom, and the agent connection has its own panel in the bottom-right corner. Older layout files are read and brought up to date.

**Look and layout** (`docs/specs/ui-look-and-layout.md`): two themes in warm greys, chosen by the system or forced in Settings, covering the panels, text, controls, the 3D background and the grid; the accent orange for selected objects, picked control points, previews, held snaps, the active tab, focused fields and selected text; Inter for the interface (`licenses/fonts/Inter-OFL.txt`). Every panel is frosted glass, or solid if chosen in Settings. The grid follows Serpentine3D's: a faint line every unit and a stronger one every 10, out to 100, with softened axes. A File tab comes first: New, Open, Save, Save As (a new command), Import and Export (waiting for Rhino files in Milestone 2), Settings and About, with Ctrl+N, Ctrl+O, Ctrl+S and Ctrl+Shift+S. Settings holds the theme, glass or solid panels, the unit and the grid. A model is in millimetres or metres, kept in its file; changing the unit asks whether to scale the model or keep the numbers, and the cursor tag shows the unit. Panels resize from their edges and corners (a floating one from all, a docked one from its inner edge and, if shorter than its edge, its ends), the edge pulsing in the accent under a resize arrow; picking objects shows a small box beside the pointer. The command buttons show Serpentine3D's toolbar icons, redrawn in Rust, with names on hover. The list of matching commands is as wide as its longest name, ten rows before it scrolls. The 3D view shades from top to bottom, #262624 to #1f1f1d in dark and #f5f4ef to #ecebe5 in light.

**Gumball like Rhino's** (`docs/specs/gumball-rhino.md`): on the selection's centre, in red, green and blue: arrows to move along an axis, circles midway to extrude (curves become surfaces, closed ones solids, flat surfaces solids; Ctrl-drag on an arrow does the same), quarter arcs to turn, small squares to scale along an axis (Shift scales evenly), plane squares tinted by their plane to move in it, and the centre dot to move on the plane. Handles light in the accent under a grab hand; while dragging, the distance, angle or factor shows beside the pointer. Clicking a handle without dragging opens a box for an exact value. Each drag is one undo step. Handles along an axis pointing at the viewer, and plane squares seen edge on, are hidden. Object snaps apply to the point dragged: along an axis the centre lines up with the snapped point, in a plane it moves to it (Alt turns snaps off).

**Logo variations** (`docs/specs/logo-variations.md`): eight variations in two directions (in the spirit of Serpentine3D, and construction lines behind a thicker C), each with the C centred and the points and polygon in the accent orange, shown large and at 128, 32 and 16 pixels on dark and light, in `docs/design/logo-variations.html`. Waiting for the owner to choose; the current icon stays until then.

**After 0.0.4** (`docs/specs/feedback-0.3.0.md`, decision 0017): fixes (typing reaches the command line again, clickable options, Ghosted snaps, Escape keeps placed copies and clears the selection, steady previews while orbiting, two-pixel lines, clipboard keys, width × depth and typed values in the pointer tag, Fillet and Chamfer previews visible); one panel system (the fixed Curva top bar with File, Settings and the specializations dial; Settings, Display and Commands as panels; closing with a question and bringing back from Settings; reorderable tabs; Vs pointing to their edges; the version at the bottom right; glass a quarter clearer); the gumball circle extruding or stretching, every action snapping; an icon for every command; updates checked on opening and installed with a click, reopening Curva; the welcome line; the AI Assistant chatting in its panel with a ChatGPT account, LM Studio or an API key, plus MCP instructions; and Rhino parity: 36 more commands (primitives, Polygon, Slot, Helix, Spiral, Parabola, Points, Lines, Plane, SrfPt, ExtrudeSrf, ArrayLinear, Align, BooleanSplit, DupEdge, ChangeDegree, measuring and selection commands, HideSwap), with `docs/commands/rhino-parity.md` listing every in-scope Rhino command: 132 in Curva, 31 still to write, 34 waiting on the geometry engine.

**After 0.1.0** (`docs/specs/feedback-0.4.0.md`, decision 0018): released as 0.1.1, as each release now adds 0.0.1. No console window on Windows; lines drawn once as strips with their own width (`docs/performance.md`), and print widths in millimetres on layers and objects, shown in every view; exact DupEdge, ChangeDegree, centroids, ExtrudeSrf (with a NURBS toolkit and face joining in the kernel); the last 31 missing Rhino commands, so `docs/commands/rhino-parity.md` lists 163 in Curva and 34 waiting on the geometry engine; the refined Drafting logo with its variations (`docs/design/logo-drafting-variations.html`), waiting for the owner's pick.

**First release, 0.0.1 (12 November 2026, the owner asked for it):** a preview to show where Curva is. Pushing a tag `v*` runs `.github/workflows/release.yml`, which builds Windows, Linux and macOS (Apple silicon), adds `THIRD-PARTY-LICENSES.html` (made by `cargo-about` from `about.toml` and `about.hbs`) and the notices in `licenses/`, and publishes a GitHub pre-release with the notes in `docs/releases/<tag>.md`. Builds are not signed; on Windows a console window opens beside Curva.

**0.0.2 (12 November 2026):** at the owner's request, releases come as a Windows installer (`.exe`, Inno Setup, per-user, no administrator rights), a Linux AppImage (built on Ubuntu 22.04 for older systems) and a macOS `.dmg` holding `Curva.app` (ad-hoc signed only). Packaging files are in `packaging/`. Pull requests that change the packaging build and check all three without publishing. The icon is a C drawn as an arc, with a thin yellow line joining its three yellow control points, chosen by the owner on 12 November 2026. Its source and the files made from it are in `packaging/icons/` (`curva.svg`, PNGs at 256 and 1024 px, `curva.ico`); it is in the Windows program and installer, the AppImage, the macOS app (an `.icns` made by the release workflow), the window's title bar and task bar, and the README.

**Icon (13 November 2026):** the owner chose the Drafting mark with its architectural construction (`docs/design/curva-logo-drafting.svg`, centred on its circle). `packaging/icons/` holds it as `curva.svg`, PNGs at 256 and 1024 px, and `curva.ico` (16 to 256 px; the sizes up to 48 from `curva-logo-drafting-small.svg`, which leaves the construction out). The PNGs are rendered from the SVGs with headless Edge, and the `.ico` packs them as PNG entries.

**Icon (15 November 2026):** the owner chose a new logo, replacing the Drafting mark (decision 0022, `docs/specs/logo-final.md`): a C drawn as an arc in plan and extruded into a solid, in greyscale, lit from the top left, with no orange. `packaging/icons/` holds it under the same names (`curva.svg`, PNGs at 256 and 1024 px, `curva.ico` at 16 to 256 px, `hicolor/` at 16 to 512 px); 48, 32 and 16–24 px come from versions drawn for those sizes. All logo sources are in `docs/design/brand/`; the Drafting files moved to `docs/design/archive/` and `docs/specs/archive/`. The brand guidelines live in the Curva design system on claude.ai.

**Waiting for the owner**
- Nothing yet. The engine is solidcore, with Serpentine3D's commands as the base (decision 0010). SolidCraft
  reuse is parked (0009).

**Testing**
- Agents do not run tests through Rhino (decision 0011). Curva is verified by its own checks.
- solidcore ran 28 of the 31 cases; results and known gaps are in 0011 and `evaluation/reports/solidcore.tsv`.

**Handoff notes**
- `V:` is a file-based Dev Drive (`C:\DevDrives\curva.vhdx`), reconnected at startup by the
  scheduled task "Attach Curva Dev Drive". Reconnecting after a restart has not been tested yet.
- The old copy in `C:\Projects\curva` is out of date and no longer used.
- Agents merge their own pull requests once checks pass; the owner does not click merge.

**Known problems / risks**
- A pipe along a rail with a sharp corner (a polyline) is refused by the engine; Rhino mitres the corner. Smooth rails work.
- solidcore runs one operation at a time behind a single lock. Until solidcore fixes it, Curva carries a patched copy of `solidcore-ops` with a kernel per thread (decision 0037, `crates/curva-kernel/vendor/solidcore-ops`, offered upstream as tangency-labs/solidcore#3358); delete it once solidcore has the fix and Curva's tests and timings pass on it.
- solidcore cannot read back its own record of some turned bodies (status 1007): a box away from the origin, turned about z by certain angles (17°, 29°, 37° and others), is refused; at the origin every angle works. Moving is not the cause, as first thought. Curva avoids it by keeping each body as made plus one placement (`crates/curva-kernel/src/body.rs`). Reported as tangency-labs/solidcore#3265.

- Serpentine3D's geometry is done by OpenCascade (C++), so its geometric logic cannot be ported
  directly; only commands, prompts, options and interaction flow port. See decision 0003.
- The kernel choice is untested. M0 exists to test it before M1 starts. See decision 0004.

**Logo (6 December 2026, decision 0044)**
- The owner chose the Round 18 "Strong" ribbon, black and white only. All logo assets were regenerated from it: `docs/design/brand/` (icons, marks, lockups), `packaging/icons/` (`curva.svg`, PNGs, `curva.ico`, hicolor sizes), `website/public/assets/` (favicons, header marks, `og.png`) and the README renders.
- Not yet checked: a Windows build and installer showing the new icon, and the website build. Small sizes (16 and 24 px) are soft; a separate small mark is possible if needed.
- The owner has not approved merging. The pull request stays a draft until he does.

- **What, as Rhino 8 describes each object** (curva3d/curva#842): the What text gives no volume, area or length, since Rhino 8 does not show them there, and a circle or an arc gives its start and end. The change is committed locally; its tests run once builds resume.

## 22 December 2026: stop crashes and data loss (first batch)

- Saves are flushed to disk before they replace the old file; a failed save removes its half-written copy.
- Restoring a recovery file saves the restored model to a new recovery file before the old one is deleted.
- A curve read from a `.curva` file gets the same checks as a new one (audit F-04, #914); a damaged file is refused with a message.
- Still open: #1190 (4 to 7 second stalls on a large model), and panics in the DXF, STEP, IFC and 3dm readers.

**Object memory on main's #912 design (check/object-loft-on-main):** a recipe is one record (maker, version, options as data, inputs in order); mirror, offset, mesh and loft are its makers, and a record of an unknown maker or a later version is kept as read and never made. A loft remembers its curves: a deleted curve becomes the loft's own copy; copying a loft with its curves links the copies, copying or pasting it alone gives it its own curves. Opening a file remakes nothing. Properties shows "Made from". Not done: the remaker hook for Revolve, Sweep and Extrude, and Mirror, Offset and Mesh moved onto it.

**Background recipe runner (PR #1537, check/doc-snapshot):** a recipe can give its work as `Recipe::background`; it runs on its own thread against a snapshot of the model and its result is put in only if the model is unchanged, otherwise the command ends with `Step::Dropped` and says so. Escape leaves the model unchanged; the command bar shows a job after 0.5 s. OffsetSrf is the first user; the other slow recipes (MeshToNURB, SubD conversions) are next. Timing on 5,000 objects: 96 µs to take the copy, 160 µs to check it.

**OffsetSrf on flat solids (check/offset-planar):** a closed solid whose faces are all planes and edges all straight is offset plane by plane: the corners are where three planes meet and the trims are worked out again, with no surface intersections. Anything else (curved faces, a corner where not exactly three faces meet, a face that would vanish or turn inside out) still goes to the engine. A 150-side prism takes 0.08 s (engine 4.7 s), 1,000 sides 0.56 s. Tests compare the face counts and volumes with the engine on a prism and an L-shape.
