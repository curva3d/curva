# Status: architecture stream

*Written only by the architecture stream, which owns the inside of `crates/curva-architecture`
(new) and its own new architecture files elsewhere (see `AGENTS.md`). Updated at the end of every
work session. Newest first.*

**Tidy-up first (owner's rule, 19 November 2026, `AGENTS.md`):** every stream starts each session
by completing one open `tidy-up` issue in code it owns, before its next feature; with none open, it
goes straight to features. *(Added to every status page at the owner's request.)*

## 31 December 2026: the styles stack brought up to date with main (#1529)

**Done — PR #1529 (push `a5447aac3`, green checks running; closes nothing):** merged `main` into `check/styles-main-2` (the styles stack as one PR into `main`). Conflicts kept both sides: `links` beside `members` in `curva-architecture`; `named_sizes` beside `object_styles`; `room_finding` added and `OPENING_SHOWN` kept in `storey_height.rs`; Column and Beam beside Opening, Element and Furniture in the command list, order, Architecture tab, about lines and reference rows; the style fields beside the custom parameters and named sizes. `builder.rs` keeps main's rebuild (`where_walls_stood`, `rebuild_members`) with the stack's `failures` module and adds `members::rebuild_each` for stale columns and beams. Also fixed while merging: `WallError::new` in `members.rs` (main changed the constructor) and Column/Beam `Width`, `Depth`, `Height` declared with `OptionDef::size` (main's plain-distance test requires it; also right in metre models).

**Verified locally:** `cargo test -p curva-architecture --locked` (276 + 1 + 13 passed), `cargo test -p curva-commands --lib --locked` (1623 passed, 1 ignored), `cargo test -p curva-size-check`, `cargo fmt --all -- --check`, `cargo clippy -p curva-architecture -p curva-commands -p curva-document --all-targets --locked -- -D warnings` all clean. Build folder cleaned afterwards.

**Left, for the orchestrator (cron cannot queue):** #1816, #1817 and now #1529 wait green. Note: #1529 carries the work of #1390, #1392, #1400, #1410 and #1503; #1392, #1400, #1410 and #1503 are still open against `main` (or the stack) and will duplicate it if they merge separately — worth closing them in favour of #1529. Still DIRTY with `main` and not touched today: #1407 (slab styles, built on #1400), #1530 (curtain panels), #1374 (columns and beams on main), #1348 (slab thickness), #1485 (wall flip), #1480 (wall extend up), #1549 (stairs), #1401 (curtain wall objects), #1419 (IFC skips sheets), #1484 (wall quantities).

## 30 December 2026: a door that does not fit its wall is refused in plain words (#1784)

**Done — PR #1816 (draft, checks running; closes #1784):** a door or window wider than the straight run of wall it stands on is refused in plain words, instead of being placed hanging over the wall's ends. `curva-architecture`: `doors::nominal_width_mm` (the opening's own width, or its type's default from the object's parameters), `builder::opening_fits` (the opening lies whole in the straight run it stands on — the rule `fitted_distance` slides an opening by), `builder::door_preview` returns `Fault::DoorDoesNotFit` for an opening wider than its run, and `walls::build_runs_on` maps OPO's opening refusals (`opo-recipe/chord.rs`: does not fit on its wall, off its wall, two openings overlap, past the end of an arc) to `Fault::DoorDoesNotFit`. `curva-commands`: `Door` and `Window` check `opening_fits` in the preview and at the click — the preview draws nothing for one that does not fit, and the click ends with `error.opening.too_wide` ("This opening is wider than its wall, so it does not fit.", the sentence the release tests saw on the honesty branch); `error.window.no_fit` added; `error.door.no_fit` and `error.window.no_fit` now show for OPO's opening refusals instead of the vague `error.geometry_plain`.

**Verified locally:** `cargo test -p curva-architecture --locked` (241 passed, 5 new); `cargo test -p curva-commands --lib --locked` (1620 passed, 1 ignored; 5 new, each also run alone with `--exact`); `cargo test -p curva-size-check`, `cargo fmt --all -- --check` and `cargo clippy -p curva-architecture -p curva-commands --all-targets --locked -- -D warnings` clean. No existing test changed. Build folder `C:/curva-target/architecture` cleaned afterwards.

**Left, for the orchestrator (cron cannot queue):** #1816 waits green for the queue. Still green and clean from the 29 December list and untouched here: #1391, #1400, #1503, #1415, #1564, #1567, and #1568 (this page, with today's entry). The older conflicting architecture pull requests (#1392, #1407, #1410, #1529, #1530, #1374, #1348, #1485, #1480, #1549, #1401, …) remain DIRTY with `main`. Note for the framework (features stream): the recipe preview swallows a failed `make` (`recipe/run/preview.rs` `.ok()?`), so a preview can never show a message while the pointer moves; the plain sentence appears on the click.

## 27 December 2026: five older architecture pull requests brought up to date with main

**Done — merged `main` into the conflicting architecture pull requests in the queue order (cron cannot queue the green ones):**
- **#1400 (styles-storage):** merged `main` and the updated `styles-types` base. Conflicts kept both sides: the Column and Beam icons on main's `pen.stroke()` pen, `library_inputs`/`library_versions` beside `members`, `Column`/`Beam` and `SectionLine` in `PREVIEW_STEPS`, main's `Window` row (with `Shape`) plus the `Column`/`Beam` rows. The merged code failed two tests (files on main newer than the branch): added the Column/Beam buttons (`architecture::WALLS`) and `about.Column`/`about.Beam` lines. Now MERGEABLE, all checks green.
- **#1529 (styles-main-2):** the same four conflicts resolved the same way, plus the Column/Beam buttons and about lines. Now MERGEABLE, all checks green.
- **#1530 (curtain-panels):** kept the curtain objects' README lines and the curtain prompt/wording beside main's; in `wall_types.rs` kept the branch's `default_build_up` beside main's new `WallLayer` / `wall_type_layers` / `total_thickness`; kept both preview-list entries and the curtain reference rows with main's `Window` row; added the `CurtainWall`, `CurtainWallFromCurves` and `CurtainPanel` buttons on the Architecture tab and their `about.` lines. MERGEABLE, checks running.
- **#1485 (wall flip):** kept `WallFlip` beside `LayerNew`/`UserTextNew` in the recipe edits, both prompt lines, the `WallFlip` row with main's `Door` row; added the WallFlip button and about line. MERGEABLE, checks running.
- **#1480 (wall extend):** the same pattern; kept `WallReach` beside `LayerNew`/`UserTextNew`; added the `ExtendUp`/`Unextend` buttons and about lines. MERGEABLE, checks running.

**Verified locally on each branch** (own worktree, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`): `cargo test -p curva-architecture --locked` (177 + 13 on #1400, 184 + 13 on #1529, 176 + 13 on #1530, 145 + 13 on #1485 and #1480), `cargo test -p curva-commands --lib --locked` (1253 passed on #1400 and #1529, 1250 on #1530, 1246 on #1485 and #1480), `cargo test -p curva-size-check`, `cargo fmt --all --check`; `cargo clippy -p curva-architecture -p curva-document -p curva-commands --all-targets --locked -- -D warnings` clean on #1400. `C:\curva-targetrchitecture` cleaned afterwards.

**Left:** cron still cannot queue. Next issue work (#1441 slab layer positions, then #1401 curtain walls step 1) waits for #1407 and its base. #1374 (columns and beams) is still DIRTY; #1392's tree already carries Column and Beam, so check what #1374 still adds before merging. #1401's base is `deps/opo-templates-head`. No architecture issue is `agent-ready`.

## 26 December 2026: styles stack's base up to date with main; window void confirmed

**Done — PR #1392 (styles-types), green and waiting for the queue:** merged `main` into the styles
stack's base, the first of the 24 December order. Conflicts resolved: kept the Column and Beam icons
on main's new `pen.stroke()` pen; kept main's `library_inputs` and `library_versions` modules beside
`members`; kept `Column`/`Beam` and `SectionLine` in `PREVIEW_STEPS`; kept main's `Window` row (with
`Shape`) and added the `Column` and `Beam` rows. The merged code then failed two tests, fixed in a
second commit: `Column` and `Beam` had no buttons on the Architecture tab (`architecture::WALLS`) and
no `about.Column` / `about.Beam` lines in `locales/en-about.txt` (both new on main after the branch
was cut). Comment `recheck` posted for the CLA run. Cron cannot queue it.

**Verified locally:** `cargo test -p curva-architecture` (169 + 13), `cargo test -p curva-commands
--lib` (1247 passed, then the two fixed tests green alone), `cargo test -p curva-size-check`,
`cargo clippy -p curva-architecture -p curva-commands -p curva-app --all-targets --locked -- -D
warnings`, `cargo fmt --all --check`. Built with `CARGO_PROFILE_DEV_DEBUG=0` and
`CARGO_PROFILE_TEST_DEBUG=0`; `C:\curva-target\architecture` cleaned afterwards.

**Direction 45 — window void confirmed:** commented on #1551 that the larger cut is intended.
Library 0.11.1's casement window adds two void bodies for the sill boards (`Model_void_2` inner,
1240 × 70 × 20 mm; `Model_void_3` outer, 1260 × 70 × 30 mm) that cut the wall behind the sills,
about 4.4 M mm³ more than the 1200 × 1350 × 230 opening (4.695 M measured, within 0.1 %). New
windows are built with `window-casement-0.11.1`; older windows keep the old object through
`library_versions`. Testing's `windows` check (#1570) can be queued.

**Left:** no open architecture issue is `agent-ready`. The rest of the architecture queue waits
for a session that can queue it: #1392 (now up to date) → #1391 → #1400 → #1407 → #1410 → #1503 →
#1529 → #1530 → #1374 → #1348 → #1567 → #1560 → #1485 → #1480. #1529, #1530, #1374, #1348, #1485
and #1480 are still DIRTY with `main` and come after the stack lands; #1401 waits on its base branch.

## 24 December 2026: revolution solids built; #1495 superseded

**Done — PR #1567, checks running:** `main` is on opo-rs `40709fd` (#1548, which already carries
the port to `b3210f0` that #1495 did for #1371), so **#1495 was closed as superseded**. One gap
was still open on `main`: `convert.rs` returned "nothing" for an OPO `Revolution` solid (turned
profile), so such an object would silently get no solid. #1567 restores the revolution support
from #1495 on top of `main` — `convert.rs` builds it through `Body::revolved` (a screw motion is
refused with a plain message), `doors.rs` maps its points, uncut outline and frame — with two
tests (a full turn's volume; the refused rise).

**Verified locally:** `cargo test -p curva-architecture --locked` (147 unit + 13 integration,
the two new tests also run alone with `--exact`), `cargo test -p curva-size-check --locked`,
`cargo clippy -p curva-architecture --all-targets -- -D warnings`, `cargo fmt -p
curva-architecture -- --check`. Built with `CARGO_PROFILE_DEV_DEBUG=0`; `C:\curva-target\architecture`
cleaned afterwards (C: 116 GB free).

**No queued architecture issue to claim:** every open architecture-labelled issue is in Backlog
or M4 and not `agent-ready` (#1441 slab layers, #1405 curtain-wall tracking, #1388 VisualARQ
tracking, #989 kernel speed, #987 plans for display, #916 history model). The columns-and-beams
and styles work is in the interactive project threads (`C:\curva` was checked out on
`columns-and-beams-joins-styles` with uncommitted work in `curva-architecture`, left alone).
Cron cannot add #1567 to the merge queue; it waits green for the interactive orchestrator session.

## 23 December 2026: ported to OPO b3210f0 (#1371)

**Done — PR #1495, ready and checks running:** `curva-architecture` moved from opo-rs `3687c7c` to
`b3210f0` (#162 on main; the same doubled-back wall fix, compared patch to patch). `Placement`
gained `width` (`None` at both construction sites), `Body::Revolution` builds through the kernel's
`revolved` in `convert.rs` (a screw motion with `rise` is refused with a plain message) and maps
in `doors.rs`. Two new tests: a full turn's volume and the refused rise. **The acceptance plan's
six volumes did not move at `b3210f0`** — all three `acceptance_tests` pass with the table as it
is, so no approved test change was needed.

**Verified locally:** `cargo test -p curva-architecture` (117 unit + 13 integration), the three
`curva-commands` acceptance tests, `cargo clippy -p curva-architecture --all-targets -D warnings`
and `cargo fmt --all --check`. Built with `CARGO_PROFILE_DEV_DEBUG=0` to save disk.

**Machine:** C: was at 9 GB free when this session began and 0.4 GB after the command tests
built; this stream's build folder `C:\curva-target\architecture` was cleaned afterwards (7.5 GB
freed, now empty). Other sessions' target folders hold most of the disk: `curva-target-layouts`
33 GB, `-paper` 31 GB, `-ifc` 25 GB, `-testing` 22 GB, `-styles` 20 GB, `-sectionline` 15 GB,
`debug` 23 GB, `features` 16 GB.

**Next:** columns and beams steps 3 and 4 (levels and Properties; IFC export) under the approved
spec, then #916 if the owner moves it here. A later opo-rs main (`59b0d28`, past `b3210f0`) is a
separate bump. Cron cannot add to the merge queue: #1495 waits green for the interactive
orchestrator session.

## 20 December 2026: windows and slabs

**Merged (all approved by the owner):** windows, all four steps (`docs/specs/windows.md`: the
window built from OPO, the `Window` command, its Properties, `IfcWindow` in the IFC file, #1276,
#1284, #1303, #1311), and slabs, all four steps (`docs/specs/slabs.md`: OPO's 290 mm slab built in,
the `Slab` command drawn or from closed polylines with holes, slabs on levels with Properties and
corner grips, `IfcSlab` with material layers on the level's storey, #1291, #1313, #1317, #1318).
`--ui-checks` has a `windows` and a `slabs` check.

**Not yet checked by hand:** the IFC file with slabs and windows opened in another program (testing
has the two-storey file with windows, `C:\curva-scratch\architecture\two-storeys.ifc`).

**Next:** the OPO acceptance plan as a test, then the missing wall options.

## 15 December 2026: walls and levels

**Merged:** corners (#1228), one wall per straight side, 3 m walls, the wall `Chain` option, the
IFC wall Axis line, IFC export of the model (`Export` to `.ifc`, checked in VisualARQ with one
storey), and levels (#1258, spec `docs/specs/levels.md`, all four steps).

**Not yet checked by hand:** the Levels panel in the running app, and an IFC file with several
storeys opened in another program.

**Waiting on the owner:** approval of a windows spec (`docs/specs/windows.md`, on the local
branch `windows-spec`, not pushed). Recommendation: approve. No code before that.

**Next:** windows, once approved. #973 (the OPO study) and #1064 (IFC writer) look finished and
need a check before closing.

## 14 December 2026: wind-down before the move to a new project

**Done today:**
- **#1218** (base offset: the wall lifts with its doors, openings and IFC) merged to main at 10:19Z.
- **Corners** (issue #1228, opened by the orchestrator with the owner's approval): corner pieces on
  the branch `corner-cut` (local, not pushed yet). Done: the shared and standing-alone heights,
  the corner points, the mitre and the outer-face cutters, the lengthened solid built from its own
  scene, and which wall is lengthened. Also the door placement and void body extracted as plain
  functions (pure move, no behaviour change). All 101 architecture tests pass on that branch.
- **Hook** (`corner-cut-hook`, local): the call from `build_runs_on`. One existing builder test
  fails on it until its expected volumes are corrected; that correction is on the orchestrator's
  branch `corner-cut-test`, not pushed by this stream.

**Figures (checked by probes, for the next session):**
- 90° L, raised wall path 4000 (4115 mm lengthened, 230 thick, 2700 high, base 500): 8 faces,
  17 edges, 11 vertices, volume 2,497,225,000 mm³ (4115 × 230 × 2700 − 58,190,000).
- Ground wall path 2000 (2115 mm, base 0): 8 / 17 / 11, volume 1,255,225,000 mm³.
- Removed by the mitre over the shared height (500 to 2700 mm): 58,190,000 mm³ (half of a
  230 mm square, 26,450 mm², times 2200 mm).

**Next, in order (when work resumes):**
1. Doors in the corner solid: cut each door's opening (the void body, placed with
   `doors::placement`) from the corner solid in world coordinates, with the depth from the main
   scene's wall body. Tests: a door on the lengthened start, on the lengthened end, on a flipped
   wall; volume = corner solid minus opening; a door near the corner that reaches into the wedge.
2. P5: undo, height changed after joining, unequal thickness, a face line against a centre line,
   60° and 120° corners (with the second cut on the neighbour's outer face).
3. Merge the hook and the test correction into `corner` and open the corner PR (quote #1228).
4. Owner's approved changes (not started, waiting on the owner's yes in chat): default height
   3 m (one line in `walls.rs` plus tests); one wall per side (see the approach below).

**Limits found today:**
- Merging coplanar faces does nothing on the wedge union (`Body::faces_merged`, the MergeAllFaces
  path). Repro for testing: `merge-repro.md` (not in the repo). The corner work therefore uses a
  cut, not a union.
- OPO joins walls in plan only (`join(walls)`, no per-end switch). A square end at a joint needs
  the lengthened scene built by Curva.
- The plan hatches at a height where one wall stands alone follow the main outline, not the
  corner solid. Known limit in #1228.
- Only walls centred on their path are handled by the corner solids. Three or more walls at a
  point and curved walls are left as they are.

**One wall per side (approach, not built):** each straight side of WallFromCurves, WallRectangle
and a polyline becomes its own wall object, joined by OPO at the shared corners; the command makes
all of them in one undo step; a corner is moved with the existing `move_corner`, so dragging one
moves both; WallSetPath applies to one wall object (a multi-side wall is refused with a message,
not split silently); a door is hosted on one side and measured along it; walls in 0.1.8 files load
as they are; each side keeps its own values for Properties. Polyline paths in #1208 are kept.

**Waiting on the owner:** the approval to change existing tests for the 3 m default and one wall
per side (relayed by the orchestrator; the stream has not treated the relay as approval).

**Notes on this PC only** (`C:\curva-scratch\architecture\`): `corner-cut-expectations.md` (the
figures and the probes), `corner-heights.md` (the study and the cut design), `merge-repro.md` (the
merge repro), `issue.md`.

## 7 December 2026: IFC library decided (decision 0031, #1064)

**Done:**
- The head-to-head decision 0031 set for the start of M4 is done. Results, pictures and both test programs are in `docs/specs/ifc-library-head-to-head.md`.
- **Owner's decision (relayed by the orchestrator, "Agree with everything"):** no OpenBIM.rs, neither AGPL nor commercial. Curva writes its own IFC export. IFClite reads IFC and cross-checks Curva's files in tests only. buildingSMART samples are used in automated tests (the 5.5 MB Certification-datasets set, CC-BY-4.0); the 210 MB community set is not committed.
- **Pushed as PRs with auto-merge:** `interop-round-trips` (#1048, #1052, #1055 and the damaged-curve crash fix) and `ifc-head-to-head` (the write-up and the decision).
- **Held for the next queue move:** `door-swing-centre` (door frame centred on the wall's uncut faces, the leaf in plan, spec §6 point 15 for opo-format/library#126).

**Next:** IFC work under #1064, then M4 from #998 onward.

## 6 December 2026 — M4 started: crate and Wall command (#992, #998)

**Done:**
- **`crates/curva-architecture`** (#995, merged): OPO's exact geometry turned into Curva solids,
  curves and hatch loops, plus `walls::build_walls` (corners and settings in; joined wall solids
  and layer hatches out). The library wall template (CC0) is built in. `deny.toml` allows
  `github.com/opo-format/opo-rs` at a pinned commit.
- **`Wall` command** (#998): drawn like a polyline, live preview is the real wall, options Height,
  Alignment, Flip, Close, Undo. Adds plain solids until #988 lands.
- **#988:** posted on it what walls and doors need from the shape kind (stored type, values,
  inputs, host; rebuilt cache; dependants marked stale; one undo step; `.3dm` user data).
- **OPO points** filed in the OPO repositories by the orchestrator for the owner, linked from spec
  §6 (blockers: opo-format/opo-rs#65, opo-format/opo#48, opo-format/opo-rs#66).

**Next:** the `Door` command (spec §8 step 3), sliding along a wall, with Curva mirroring hinge and
swing (decision 4) until opo-format/opo#48 is done.

**Handoff notes (moved to drive C:, owner's decision 6 December 2026):**
- Repository `C:\curva`, worktrees `C:\curva-wt\<name>`, one build folder
  `C:\curva-target\architecture` (about 20 GB), scratch `C:\curva-scratch\architecture`.
- Still on E: and read only: `E:\opo-study` (OPO copies and built objects) and `E:\bim-study`
  (CreaBIM and ConstructCraft, GPL).
- The engine loads objects only from folders, so `curva-architecture` writes its built-in OPO
  objects to `%TEMP%\curva-opo-<version>\` on first use.

## 6 December 2026 — first session: OPO wall and door tested (#973)

**Done:**
- **Studied OPO** (`opo` decisions 0021 to 0029, `creating-walls.md`, the `opo-rs` crates, the
  library's wall and door). Applications use one crate, `opo-engine`: load, evaluate, `build_scene`
  (joins, openings), exact geometry only.
- **Tested wall and door in Curva** with a throwaway program, `experiments/opo-wall-door` (its own
  workspace, not in Curva's build). It works: the door is placed and cut, corners join, Curva's
  kernel builds every solid exactly at all three levels, pictures from `curva --picture`. The slow
  part is Curva's kernel (0.1 to 1 s per wall with a door, 1.8 s for a 9-wall house); OPO itself
  takes under 10 ms.
- **Spec for approval:** `docs/specs/opo-walls-and-doors.md`, PR #975, with pictures, eleven "OPO
  could improve" points and five Curva issues (filed once the spec is approved).
- **Section 5b:** PR #977 (OPO replaces `.curvaobj`, decision 0043).
- **While waiting:** the five Curva issues are drafted in `E:\curva-scratch\architecture\`, to file
  on approval. Spec §8b compares how CreaBIM and ConstructCraft keep wall types and instances
  (study copies in `E:\bim-study`, GPL, read only). #977 is in the merge queue.

**Owner's answers (via the orchestrator):** spec approved; option A for double-click; Curva mirrors doors; OPO points go to OPO; checklist not found, so the spec guesses it (§10). Curva issues filed: #987 to #991.

**Known problems found:** door hinge and swing flips don't change OPO's geometry; Curva's plan cuts
the closed door leaf where OPO draws it open; no IFC writer on either side.

**Handoff notes:** see the newer entry above (paths moved to drive C:).

## 6 December 2026 — stream started (decision 0042)

**Started** by the owner, before the big-scene speed target is met (his choice: the first weeks
are study, specs and the building model). Milestone M4 in `docs/architecture.md`.

**First work, in the owner's words:** look at OPO on GitHub, understand it, test the walls and
doors first using OPO, and suggest how OPO and Curva can improve. Tracked in #973.

**Where OPO stands (6 December 2026, read from `github.com/opo-format/opo`):**
- An `.opo` is an IFCX (IFC5) document with an `opo::` extension, packaged as a zip; values in
  metres and degrees; formulas in a FEEL subset (OPO decisions 0002 to 0005).
- OPO is Curva's object format; `.curvaobj` is dropped (OPO 0021). Curva has not recorded this on
  its side yet: `docs/architecture.md` section 5b still describes `.curvaobj`.
- Wall and door come first, end to end, against an acceptance checklist the owner approved on
  26 November 2026 (OPO 0025). Wall joins are split between the application and OPO (OPO 0026); a
  wall is one solid and its layers are drawn (OPO 0028); applications get exact geometry only
  (OPO 0029). How applications create walls: `docs/applications/creating-walls.md` in `opo`.
- The Rust crates in `opo-rs` (pinned from `opo`): `opo-feel`, `opo-model`, `opo-ifcx`,
  `opo-recipe` (2D regions, extrude, sweep, revolve, repeat, nested objects), `opo-check`,
  `opo-build`, `opo-render` (SVG plans and 3D views). The objects live in `library` as YAML.

**Not started:** no code yet; `crates/curva-architecture` doesn't exist.
