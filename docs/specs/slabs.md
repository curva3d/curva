# Slabs

Status: **approved by the owner, 15 December 2026**.
Milestone M4 (`docs/architecture.md`). Follows `opo-walls-and-doors.md`, `levels.md` and
`windows.md`.

## What you do

- Type `Slab` and click the corners of its outline, then Enter. The slab shows as you draw.
  Or pick closed flat curves: the outer one is the outline, curves inside it are holes.
- It starts 290 mm thick: 60 mm screed, 30 mm insulation and 200 mm reinforced concrete, as
  OPO's slab does.
- Its top sits at the level you are working on. `Offset` moves it up or down from there, and
  `Reference` says which face sits at that height (Top, CoreTop, Bottom).
- In Properties you change its layers, reference, offset and the load-bearing and external flags.
- Grips drag its corners, as they do walls.
- With levels, the slab belongs to its level: raising the level raises it.

## Where the slab comes from

OPO's library has a slab class template (`IfcSlab`, CC0): a layered build-up from a boundary with
holes, a reference face and an offset from the storey. Curva builds it in with `opo generate`, as
it does the wall. Curva does not change OPO.

## Files

- `.curva` saves slabs, and they come back from a `.3dm` Curva wrote.
- IFC export writes each as an `IfcSlab` with its material layers, on its level's storey.
- DXF and DWG carry the geometry, as for walls.

## Not in this step

Sloped slabs and roofs, edge profiles, walls stopping at the slab's underside on their own,
openings from stairs or shafts across several floors, and slab types of your own.

## Steps, each a small pull request

1. Build OPO's slab into Curva and test it: solids, layers, holes, plan outline.
2. The `Slab` command, drawn or from curves, with its preview.
3. Levels, Properties and corner grips.
4. IFC export.
