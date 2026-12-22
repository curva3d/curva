# Columns and beams

Status: **approved by the owner, 20 December 2026**.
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

## Brought into this milestone (coordinator and owner, 21 December 2026)

These were first left out. VisualARQ does them, and the owner's goal is all of VisualARQ's 3D BIM
commands with full options. They are now in this milestone:

- **Joins.** A beam stops at a column's face, and beams meet each other at their ends (automatic
  joints, as VisualARQ's beam joints).
- **End cuts.** A beam's ends can be cut square, mitred or to the join, as the join asks.
- **Styles.** A style is a named set of values for an object kind. Changing a style changes every
  object that uses it. Walls, openings and slabs use the same mechanism (see the design posted on
  the thread before it is built). Wall types already in Curva are the first style of that kind.

## Postponed, not dropped

Custom profiles, coating, insert marks, extend to geometry, and custom 2D/3D blocks come right
after this milestone's steps.

## Not in this step

Sloped or curved members, members from a grid, trusses, steel connections, reinforcement.

## Steps, each a small pull request

1. Build OPO's column and beam into Curva and test them: solids for each profile, justification,
   roll, extensions, plan outline.
2. The `Column` and `Beam` commands, with their preview.
3. Joins and end cuts: a beam stops at a column's face and at another beam, with end cuts.
4. Styles for columns and beams, then the shared mechanism for walls, openings and slabs.
5. Levels, Properties and grips.
6. IFC export.
