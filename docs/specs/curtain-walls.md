# Curtain walls

Status: **draft, for approval**. Source: VisualARQ test notes, `docs/commands/visualarq-tests/behaviour/15-curtain-walls.md`
(PR #1381). Object: OPO's library, `curtain-wall-stick` and its members (`curtain-wall-mullion`,
`curtain-wall-panel`), with unitised, structural-glass and panel variants in the library.

## Where Curva is now

- No curtain wall command. The library's curtain wall objects are not bundled into Curva (see
  `crates/curva-architecture/assets/README.md`).

## Step 1: bundle the stick curtain wall

- Build `curtain-wall-stick`, `curtain-wall-mullion` and `curtain-wall-panel` with `opo generate`,
  as the wall and slab objects are built, and bundle them as assets with their build sources in the
  README. Curva does not change OPO.
- Tests: each object's check passes with the pinned engine; the default case gives the library's
  expected solids and volumes.

## Step 2: the `CurtainWall` command, on a drawn baseline

- Draw a baseline with the wall's two-point or path steps. The curtain wall takes the baseline as its
  path and the level as its base, as a wall does.
- Options at first: height (from the level), the mullion module (target spacing, best division per
  straight run) and the number of storeys' transoms, all with the library's defaults.
- Glass: the library's vision and spandrel zone, as the default; the spandrel zone repeats per storey.
- Corners follow the library: outside and inside corner posts, glass to the posts.
- IFC export writes the curtain wall with its members and panels as the library describes them.

## Not in this spec

- Member and panel swaps, merged cells, a door in a cell, and per-wall overrides (later step).
- Unitised, structural glass and other curtain wall types as separate commands.
- Curved baselines: they wait on `opo-format/library#255` (curved wall paths).

## Open

- Whether the curtain wall shares the wall styles (#1392) for its glass and members. The notes do
  not say; step 2 uses the library's defaults only.
- How the wall corners by style (`wall_corner.rs`) apply to a curtain wall: a curtain wall has
  corner posts, not layers, so the precedence rule does not apply to it.
