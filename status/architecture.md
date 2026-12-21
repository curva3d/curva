# Status: architecture stream

*Written only by the architecture stream, which owns the inside of `crates/curva-architecture`
(new) and its own new architecture files elsewhere (see `AGENTS.md`). Updated at the end of every
work session. Newest first.*

**Tidy-up first (owner's rule, 19 November 2026, `AGENTS.md`):** every stream starts each session
by completing one open `tidy-up` issue in code it owns, before its next feature; with none open, it
goes straight to features. *(Added to every status page at the owner's request.)*

## 22 December 2026: columns and beams pull request #1374 fixed; nothing queued

**No open architecture issue** (none labelled `architecture`, none `tidy-up`; #916 is still
`features,audit`). Per the 14 December handover, this scheduled session (cron) only finished an
open architecture pull request.

**Done today:**
- **#1374** (Columns and beams, steps 1 and 2, from the owner's interactive session, on the branch
  `columns-and-beams-on-main`): fixed in two rounds, merged `main` in (0.2.0, `2d4eb4b8`), pushed
  as `7d093a1b`; **all four checks green** (Linux, Windows, macOS; weakened tests) and the CLA
  `recheck` run green. Ready to queue.
  - Round 1: `cargo fmt --all` (two trailing blank lines in `members.rs`; the `JUSTIFICATION` arm
    of `choices` and one test call in `member.rs`) and the unused `cx` in `Column::steps` (now
    `_cx`).
  - Round 2, after CI ran the app and size checks: `icons::tests::every_command_has_an_icon` and
    `every_icon_is_centred_once_moved` failed (Column had no icon) and `curva-size-check` failed
    (`curva-architecture/src/builder.rs` `rebuild` was 82 lines). Cherry-picked the icon,
    completion-list, reference-row and `rebuild` split fixes from the superseded #1347 branch; the
    reference rows on this branch already listed every option, so those were kept as they were.
    The macOS job was cancelled once by runner capacity after 15 minutes and passed on rerun.
  - Verified locally: `cargo fmt --all -- --check` clean; `cargo clippy -p curva-app -p
    curva-architecture -p curva-commands --all-targets --locked -j 2 -- -D warnings` clean;
    `cargo test -p curva-app --bin curva-app icons::tests` 3 passed; `cargo test -p
    curva-size-check` 3 + 1 passed; `cargo test -p curva-commands --locked -j 2` 1175 + integration
    passed; `cargo test -p curva-architecture --locked -j 2` 119 + 9 passed.
- **#1347** (columns and beams step 1, stacked on the merged #1346) was commented as superseded by
  #1374; only the orchestrator closed anything from the interactive session.

**Ready to queue (a scheduled session cannot add to the merge queue):** #1335 (columns and beams
spec, approved), #1092 (L, T and X wall-joint tests), #1315 (mitred-wall tests split; the
"weakened tests" flag is the settled split, direction 36), #1348 (Slab `Thickness` and
`Alignment`), #1324 (this page), **#1374** (columns and beams, steps 1 and 2, all green).

**Not yet checked by hand:** the Levels panel in the running app, and an IFC file with several
storeys opened in another program.

## 21 December 2026: open architecture pull requests cleaned up; two OPO-bump questions for the owner

**No open architecture issue** (none labelled `architecture`, none `tidy-up`). Per the 14 December
handover, this scheduled session (cron) only finished open pull requests.

**Done today:**
- **#1348** (Slab `Thickness` and `Alignment` options): CI failed only at `cargo fmt --all --check`
  and one `clippy::iter_overeager_cloned` in its new test helper. Fixed both; **all four checks
  green** (Linux, Windows, macOS, weakened tests; CLA `recheck` green). Ready to queue.
- **#1346** (OPO engine pin to opo-rs 4025b64): fixed `rustfmt`, regenerated `Cargo.lock` (it still
  held the old opo-rs commit, so `--locked` refused) and removed a stray BOM in
  `curva-architecture/Cargo.toml`. Formatting, clippy and the build pass. Two failures remain in the
  tests, both from the new opo-rs join:
  1. **Acceptance plan volumes** (the centre-line plan and its save/reopen twin; total unchanged
     18.13059375 m³, every wall closed): top 5.17125 (was 5.175), left 3.45, bottom 4.627875 (was
     4.631625), right 2.902875 (was 2.906625), internal 1 1.1634375 (was 1.155937), internal 2
     0.81515625 (was 0.811406). The hand-cut plan still passes with the old table. The table is
     part of the approved plan (`docs/specs/opo-walls-and-doors.md` §11), so the six rows need the
     owner's yes, asked through the orchestrator. Recommendation: yes (the new join spreads the
     same total by its layer zones; every wall is closed).
  2. **`every_command_that_changes_geometry_shows_a_preview` — "Wall shows no preview".** With
     opo-rs 4025b64 two walls meeting at about 180° (a run that folds back over itself) get empty
     bodies (`Body::Union { of: [] }`); the test's chained Wall steps and shared cursor are such a
     fold-back. The old pin returned a shape. This is an OPO point to report (not edited from
     here); meanwhile Curva's Wall previews nothing while the cursor folds back.
- **#1347** (columns and beams; contains step 1 and the session's step 2 — the PR title still says
  step 1): fixed `rustfmt`, the unused `Context` in `Column::steps`, Column and Beam icons in the
  architecture icons file (the function was split under the 80-line limit), Column in the `co`
  completion test list, the reference rows (every option listed under In Curva, no backticks round
  `IfcColumn` and the spec path), and `builder::rebuild` split under 80 lines. A run of CI showed
  only the Beam row left wrong (fixed now) and the two opo-rs-bump failures below; CI was running
  again at the time of writing. It still inherits the two opo-rs-bump failures above until #1346
  is resolved.
- This page merges `main` in and replaces the 19 December page on #1324.

**Ready to queue (a scheduled session cannot add to the merge queue):** #1348, #1335 (columns and
beams spec, approved), #1092 (L, T and X wall-joint tests), #1315 (mitred-wall tests split; the
"weakened tests" flag is the settled split), this page. **Waiting on the owner's answers:** #1346
and then #1347.

**Not yet checked by hand:** the Levels panel in the running app, and an IFC file with several
storeys opened in another program.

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
