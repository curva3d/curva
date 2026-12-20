# Columns and beams

Status: **proposed, waiting for the owner's approval**.
Milestone M4 (`docs/architecture.md`). Follows `opo-walls-and-doors.md`, `levels.md`,
`windows.md` and `slabs.md`.

## What you do

- Type `Column` and click where it stands. It shows as you move. It is 300 mm square, 3 m high,
  on the level you are working on, in reinforced concrete.
- Type `Beam` and click its two ends. It runs from point to point, 300 mm square by default.
- Options for both: `Profile` (Rectangle, Circle, IBeam, RectangularHollow, CircularHollow),
  `Width`, `Depth`, `Justification` (where the section sits on the line: centre, left, right,
  top, bottom) and `Roll`. A column also has `Height`, and `ToLevelAbove` as walls have: with a
  level above, the column reaches it.
- In Properties you change the profile, its sizes and designation (such as IPE 270), the
  material, the extensions at each end, and the load-bearing and external flags.
- Grips drag a column's base, and a beam's two ends.
- With levels, a column belongs to its level, and a beam hangs from its level: raising the level
  raises them.

## Where they come from

OPO's library has class templates for `IfcColumn` and `IfcBeam` (CC0), both from the `linear`
archetype: one profile along a path of two 3D points, with justification, roll and extensions.
Curva builds them in with `opo generate`, as it does the wall, the window and the slab. Curva does
not change OPO.

## Files

- `.curva` saves them, and they come back from a `.3dm` Curva wrote.
- IFC export writes each as an `IfcColumn` or `IfcBeam` with its profile
  (`IfcRectangleProfileDef`, `IfcCircleProfileDef`, `IfcIShapeProfileDef` and the hollow ones)
  extruded along its axis, its material, and `Pset_ColumnCommon` or `Pset_BeamCommon`, on its
  level's storey.
- DXF and DWG carry the geometry, as for walls.

## Not in this step

Sloped or curved members, joins between members (a beam stopping at a column's face), members from
a grid, trusses, steel connections, reinforcement, and profiles of your own.

## Steps, each a small pull request

1. Build OPO's column and beam into Curva and test them: solids for each profile, justification,
   roll, extensions, plan outline.
2. The `Column` and `Beam` commands, with their preview.
3. Levels, Properties and grips.
4. IFC export.
