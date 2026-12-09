# Status: architecture stream

*Written only by the architecture stream, which owns the inside of `crates/curva-architecture`
(new) and its own new architecture files elsewhere (see `AGENTS.md`). Updated at the end of every
work session. Newest first.*

**Tidy-up first (owner's rule, 19 November 2026, `AGENTS.md`):** every stream starts each session
by completing one open `tidy-up` issue in code it owns, before its next feature; with none open, it
goes straight to features. *(Added to every status page at the owner's request.)*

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
