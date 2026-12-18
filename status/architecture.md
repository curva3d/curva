# Status: architecture stream

*Written only by the architecture stream, which owns the inside of `crates/curva-architecture`
(new) and its own new architecture files elsewhere (see `AGENTS.md`). Updated at the end of every
work session. Newest first.*

**Tidy-up first (owner's rule, 19 November 2026, `AGENTS.md`):** every stream starts each session
by completing one open `tidy-up` issue in code it owns, before its next feature; with none open, it
goes straight to features. *(Added to every status page at the owner's request.)*

## 19 December 2026: no issue queued; #990 checked and closed

**Nothing is queued for architecture** (no open `architecture`-labelled issue; no open `tidy-up`
issue). The orchestrator's table asks for #990's "done when" to be checked against #1064.

**Done today:**
- **#990** (IFC 4.3 export of walls, openings and doors, filed by this stream under `features`):
  checked its "done when" against main `b26927e` and closed it. `Export` offers `.ifc` (#1252),
  the writer is Curva's own (#1064, decision 0031), the house test writes 3 walls and 1 door in
  one opening with mitred outlines, windows (#1311), slabs (#1318) and storeys (#1272) are
  written, and IFClite reads Curva's file back and measures it. All 115 unit and 9 integration
  tests of `curva-architecture` pass on `b26927e`. **Not verified by hand in a free IFC viewer**:
  the manual look was in VisualARQ (one storey); said so in the issue.
- **#1315** (the mitred-wall test split into 12 tests): commented that it is a split with every
  case kept, not a weakening, quoting the orchestrator's settlement of 18 December. It is ready
  to queue.

**Waiting on the merge queue (checks green, this cron session cannot queue):** #1092 (wall-joint
tests), #1315 (after the comment above), #1319 and this 19 December page.

**Waiting on the owner (manual checks, unchanged):** the Levels panel in the running app; an IFC
with several storeys opened in another program; and #916 (the history / parametric model spec),
which is labelled `features`.

## 18 December 2026: wall-joint tests, and windows and slabs recorded

**Merged since the 15 December entry below (recorded here now):** windows steps 1 to 4 (#1276,
#1284, #1303, #1311) and slabs steps 1 to 4 (#1291, #1313, #1317, #1318); the windows spec was
approved on 15 December. IFC export writes walls, doors, windows and slabs on their storeys.

**Done today:**
- #1092, the wall-joint tests (a draft since 9 December): main merged in, the volumes compared at
  the 3 m default wall height, marked ready. Tests of `curva-architecture` (115 unit and 13
  integration) pass, and clippy and fmt pass. All four checks and the CLA run are green. **Not
  queued:** this session cannot run the queue command; it waits for a session that can.
- #973 and #1064 checked against their "done when" items and closed.
- #1319, this status page, as its own status-only pull request.

**Waiting on the owner, through the orchestrator:** #1315, the mitred-wall test split into 12
tests (asked for on 15 December). Its checks pass except "weakened tests", which flags the old
test name removed; it needs the owner's yes before it can be queued.

**Nothing else is queued:** the orchestrator's handover of 14 December says finish only the open
pull requests and start no new issue.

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
