# Open wall, slab and curtain branches: how they fit together

Written 27 Dec 2026 against main at 08dc3ab7. Positions are commits behind (`behind`) and ahead (`ahead`) of main, counted on the local origin/main. "From subjects" means read from commit subjects, not diffs: a cloud thread must read each branch's diff before it moves it.

## Branch by branch

| Branch | Position | What it has that main lacks (from subjects) | State |
|---|---|---|---|
| docs/spec-walls-layers-corners | behind 142, ahead 3 | Spec: corners, wrapping and defaults, settled from the VisualARQ tests; offsets per layer; curved paths filed with OPO | Docs only. Land first, then drop the rest. |
| feat/wall-corners-by-style | behind 142, ahead 3 | Corner precedence rule for walls of different styles | Take only the precedence commit. The two template and engine-bump commits are outdated. |
| check/walls-2-corners | behind 35, ahead 2 | Walls joined and split; WallFromCurves; LoadBearing; wall figures and selection; WallTrim and WallExtendTo; the fillet that makes a sharp corner. Crossing walls are built plain, not joined | Current (27 Dec). The base for the corner work. Rebase on main. |
| check/joined-walls | behind 125, ahead 94 | Joints by look on the page and sheet (JointRule); overhead by kind; cut fills from the style | Stale and large. Split into commits, rebase, then land after walls-2-corners. |
| check/wall-from-solid | behind 105, ahead 1 | Only the draft OPO request for a wall from a given solid, not yet filed | Outdated: WallFromSolid is in #1688. Close after the request is filed or dropped. |
| check/wall-extend | behind 136, ahead 6 | Wall extend, with a flat-height line for followed heights | Overlaps PR #1480 and #1460 and the Extend in walls-2-corners. Decide which one survives. |
| PR #1668 (check/walls-pick-fix) | not in local refs | Split, join, trim and extend picked on screen | Overlaps WallTrim and WallExtendTo on walls-2-corners. Likely superseded; check on GitHub. |
| PR #1485 (check/wall-flip-layers) | not in local refs | Flip wall layers | Check the PR state on GitHub before moving it. |
| PR #1445 (check/wall-height-flip) | not in local refs | Drag height and flip in the view | Check the PR state on GitHub before moving it. |
| check/slab-shape | behind 8, ahead 18 (27 Dec) | Slab add and subtract; the largest piece keeps the original object id | Current. Independent of the wall branches; can go once check/slabs-polish is on main. |
| feat/slab-styles | behind 142, ahead 28 | Slab styles; a reference table | Stale against main. Rebase before any review. |
| check/slab-handles | behind 99, ahead 99 | Dragged slab edges and corners (PR #1461) | Stale and diverged. Rebase from scratch, or drop the merge commits. |
| check/reach-kept | behind 31, ahead 28 (27 Dec) | Walls and columns keep their reach when a level goes; a column test | Current. Needed before curtain-polish and levels-polish. |
| check/levels-polish | behind 80, ahead 18 (27 Dec) | Levels: a reach in a metre model takes the wall's base in millimetres | Frozen by the coordinator. Rebase after reach-kept. |
| check/curtain-polish | behind 9, ahead 29 (27 Dec) | Curtain wall chain: undo during the chain, Escape halfway | Current. Rebase after reach-kept. |
| check/curtain-extend | behind 136, ahead 69 | Curtain wall extend to the level above | Stale. Rebase after curtain-polish. |
| check/object-parameters | behind 2, ahead 10 (27 Dec) | Custom parameters: definitions, rename, delete, default unit | Current and frozen. Base for the three below. |
| check/parameters-tags | behind 2, ahead 16 | A tag field can show a custom parameter | Current. After object-parameters. |
| check/parameters-ifc | behind 2, ahead 65 | Curva_Custom property sets for walls, doors, windows and slabs | Current and frozen. After object-parameters. |
| check/parameters-tables | behind 2, ahead 56 | Table column for a custom parameter: not built | Open. Needs the schedule row change. |

## Order

1. **Docs and corners:** docs/spec-walls-layers-corners, then the precedence commit from feat/wall-corners-by-style.
2. **Walls:** check/walls-2-corners, then check/joined-walls in pieces. Decide between check/wall-extend, PR #1480 and PR #1668 before any of them lands. Close check/wall-from-solid after #1688.
3. **Slabs:** check/slab-shape, then feat/slab-styles and check/slab-handles, each rebased.
4. **Levels and curtain walls:** check/reach-kept, then check/levels-polish and check/curtain-polish, then check/curtain-extend.
5. **Custom parameters:** check/object-parameters, then check/parameters-tags, check/parameters-ifc, and check/parameters-tables last.

## Open questions for the coordinator

- Which of check/wall-extend, PR #1480 and PR #1668 should survive? They all take on the extend and trim commands.
- Does check/walls-2-corners join three or more walls in a T, a cross or a Y? Crossings are left plain; a T is not confirmed.

## Answers, read from the code (27 Dec 2026)

### 1. T, cross and Y today

- **Grouping (in this repo, on main):** `crates/curva-architecture/src/joins.rs` `groups` puts walls that meet (an end of one on the other, within the touching tolerance) into one group. `builder.rs` builds each group as one joined build.
- **Joint geometry (not in this repo):** the corners, T junctions and crosses are made by the OPO engine (`opo-engine`, git rev 40709fd, `crates/curva-architecture/Cargo.toml`). Its own decision 0026 covers T junctions. So per-layer behaviour, and whether a T's core runs into the through wall's core, is decided in opo-rs, and it cannot be read or run on this PC.
- **T:** handled by OPO. Test: `ifc.rs` `walls_meet_at_the_corner_and_the_t_without_overlapping` (main). It checks that the house's three walls do not overlap in plan (under 1 mm²). It does not check layers or 3D.
- **Cross (X and #):** main builds them as one joined build (`builder_join_tests.rs` `crossing_walls_in_an_x_and_a_hash_are_joined_as_one_build`). On check/walls-2-corners, if that joined build fails, the crossing walls are built plain, each on its own, and the rest are joined (`builder.rs` `build_pieces`). The test above is unchanged on that branch.
- **Y at odd angles:** no test on main or walls-2-corners. Its joint is OPO's generic corner join; not confirmed.
- **Plan and 3D, per layer:** the repo tests only plan outline overlap for the T. Nothing checks per-layer joins or gaps. That gap is the first thing a test should cover.

### 2. Overlaps between #1668, #1480 and check/wall-extend

- **#1480 (feat/wall-extend-up, 6d0dc363) and check/wall-extend (e9ea2ced):** both add `crates/curva-commands/src/commands/architecture/wall_reach.rs`, with the same `walls_on_a_level` and `volume` functions and the same recipe steps and make. check/wall-extend adds `walls_in`, `follow_edits` and `flat_note`. The two files will conflict. The extend-up behaviour is the same in both. **Keep check/wall-extend's version**: it is the superset, and it already has the followed-height note. Drop #1480's copy of the file when it lands.
- **#1668 (check/walls-pick-fix, 8b8a55ee) and check/walls-2-corners (5e4aec57):** both add `crates/curva-commands/src/commands/architecture/wall_corner.rs` with different functions. walls-2-corners has `trim`, `trim_of`, `extend` and `extend_of`. walls-pick-fix has `wall_at`, `meet`, `move_end`, `two_walls`, `corner` and `corner_of`. The file conflicts. **Keep both sets of functions**: they do different jobs (trim and extend in walls-2-corners, the on-screen pick in walls-pick-fix). Merge them into one module, and check that neither redefines the other's helpers.
- **check/wall-extend and check/walls-2-corners:** both reach the extend command, but in different files (`wall_reach.rs` for the level reach, `wall_corner.rs` for extend to a wall). Not a duplicate.

### What this means for check/wall-meets

- T and cross are already joined by OPO, so the coordinator's condition ("if not handled anywhere") is not met for them. Y has no test; it may be handled, and that is unconfirmed.
- The per-layer rules (core into core, outer layers kept, priority wall through) are OPO joint rules. Changing them in this repo would mean overriding OPO's joint output, and this PC cannot build or run it to check. No check/wall-meets branch has been started.
- Recommended: write the per-layer test cases first (plan overlap and gaps per layer for T, cross and Y, equal and different thicknesses), in a cloud lane. Then decide whether the change belongs in opo-rs, as a draft OPO request, or in a post-process here.
