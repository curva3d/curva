# Roofs

Status: **draft, rewritten for review, not yet approved by the owner**. Replaces the draft of
`docs/specs/roofs.md` (#1361). Milestone M4 (`docs/architecture.md`). Follows `slabs.md`,
`opo-walls-and-doors.md` and `levels.md`. Covers the roof behaviour in
`docs/commands/visualarq-tests/parity/14-roofs.md` (PR #1381).

## What you do

- Type `Roof`, choose its type (Shed, Gable or Hip, as VisualARQ offers them) and click the corners
  of its outline, then Enter. Or pick a closed curve.
- `Slope` sets the fall of the whole roof in degrees (default 32.66, as VisualARQ 3.2 starts it)
  or the height of the ridge above the boundary. Each side can take its own slope in Properties.
- `Edge cut` (flat, plumb or square) and `Alignment` (boundary at the top, centre or bottom of the
  roof) follow VisualARQ's starting values, which are set by the roof's style.
- Its thickness, volume, area and the area of each slope are shown in Properties.
- With levels, the roof belongs to its level, like a slab. Grips drag its corners and its ridge.

## Where the roof comes from

OPO's `roof-pitched` object (pitched roof on a rectangular boundary, shed, gable or hip) is the
base for every case it covers: axis-aligned rectangles, one slope angle or a ridge height, layers
and the area of each slope. Curva does not change OPO.

`roof-pitched` also covers a hip on an L with two arms of the same width (its valleys included), and
holes, which it cuts straight down through every layer. Its description says what it does not do yet:
a boundary of any closed straight edges, a slope for each edge, edge cuts other than plumb (level and
square), a flat cut-off for hips, and curved edges. OPO issue [#136](https://github.com/opo-format/library/issues/136)
already asks for these. Until #136 lands, those cases are not built.
The command refuses them on its command line, and the message says which case is not supported
yet (for example "a slope for each side is not supported yet"), so nobody thinks the command is
broken.

A rectangle drawn at any angle works. `roof-pitched` is axis-aligned, so Curva places it and
rotates it to the drawn angle. Step 1 tests this at an odd angle, not only at 0 and 90 degrees.

## Files

- `.curva` saves roofs, and they come back from a `.3dm` Curva wrote.
- IFC export writes each as an `IfcRoof` (a `shed`, `gable` or `hip` predefined type), on its
  level's storey.
- DXF and DWG carry the geometry, as for slabs.

## Styles

A roof has a style, as VisualARQ does. The style holds its layers, edge cut and alignment, and
its named sizes do not apply. It uses the shared styles module (`crates/curva-architecture/src/style.rs`,
the styles PR, not yet pushed). A change to a style changes every roof that uses it.

## Not in this step

Gutters, fascias, parapets, skylight openings, and roof types of your own.

Later steps, each with its own line in the spec, since the goal is every VisualARQ roof command:

- Roofs from surfaces (VisualARQ's From Surface, and a composite type). Waits on OPO #136.
- Roof additions and subtractions (Add Boundary, Subtract Boundary). Comes with the per-side slope work.
- Explode to roof slabs.
- Change Slope Angle on an existing roof.

## Steps, each a small pull request

1. Cut `roof-pitched` for a rectangle, shed, gable or hip, and test it: volume, area of each slope,
   the ridge and hip lines, the low edge.
2. The `Roof` command with its preview, for a rectangle drawn by its corners.
3. Roofs from closed curves with straight edges, when OPO #136 has the boundary.
4. Levels, Properties, grips and the style.
5. IFC export as `IfcRoof`.

## Decisions (easy to revisit)

- One `Roof` object per roof, with a slope for each side once #136 lands. Its ridges are where
  neighbouring sides fall away from each other.
- The default slope is 32.66 degrees, as VisualARQ 3.2 starts it, not the 30 degrees of the
  earlier draft.
- A roof type that does not fit its curve, such as a gable over an L, is refused with a message
  until #136 lands. It is not drawn as something else.
