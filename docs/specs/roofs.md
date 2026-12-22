# Roofs

Status: **draft, awaiting the owner's approval**.
Milestone M4 (`docs/architecture.md`). Follows `slabs.md`, `opo-walls-and-doors.md` and
`levels.md`. Sloped slabs were left out of `slabs.md` and are the subject of this one.

## What you do

- Type `Roof` and click the corners of its outline, then Enter, as for a slab. Or pick a closed
  flat curve.
- The roof is a slab whose top is sloped. `Slope` sets the fall in degrees, or as a ratio
  (`1:12`). `Direction` sets which way it falls: an edge of the outline is the low edge, or a
  ridge line between two edges.
- Its thickness, layers, and `Reference` follow the slab's. `Offset` moves it up or down from
  the level it is drawn on.
- In Properties you change its slope, direction and layers. Grips drag its corners.
- With levels, the roof belongs to its level, like a slab.

## Where the roof comes from

A roof is a slab with a plane cut across it, so the first build uses OPO's slab template and
cuts it with a sloped plane. Curva does not change OPO. If OPO later gains a roof class template,
Curva switches to it.

## Files

- `.curva` saves roofs, and they come back from a `.3dm` Curva wrote.
- IFC export writes each as an `IfcRoof` (or an `IfcSlab` until the roof template exists), on
  its level's storey.
- DXF and DWG carry the geometry, as for slabs.

## Not in this step

Hips and valleys, gutters, fascias, parapets, roof openings for skylights, roofs whose outline
is not flat, and roof types of your own.

## Steps, each a small pull request

1. Cut OPO's slab with a sloped plane and test it: volume, slope, layers, the low edge.
2. The `Roof` command, drawn or from curves, with its preview.
3. Levels, Properties and corner grips.
4. IFC export.

## Decisions (easy to revisit)

- A roof with a ridge is one `Roof` object, as in VisualARQ, with a slope for each edge of its
  outline. Its ridge is where neighbouring edges fall away from each other.
- The default slope is 30 degrees. `Slope` takes degrees or a ratio such as `1:12`.
