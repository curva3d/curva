# Rhino 8 measurements through RhinoCommon

Numbers from Rhino 8 (8.36.26296), taken with `run_python` (RhinoCommon) on small shapes. No interactive
commands were run, and no objects were added to or removed from any document. Each row gives the shape, the
call, the settings and what came back. "Curva test" says whether Curva already tests the same number; "not
checked" means no Curva test was looked at yet.

| Command | Shape | Call and settings | Rhino result | Expected by hand | Curva test |
|---|---|---|---|---|---|
| BooleanUnion | box 2 cube at origin, box 2 cube at (1,1,1) | `Brep.CreateBooleanUnion([a,b], 0.001)` | volume 15.0, 12 faces | 15 | not checked |
| BooleanDifference | same boxes, a minus b | `Brep.CreateBooleanDifference([a],[b], 0.001)` | volume 7.0, 1 piece | 7 | not checked |
| BooleanIntersection | same boxes | `Brep.CreateBooleanIntersection([a],[b], 0.001)` | volume 1.0, 1 piece | 1 | not checked |
| FilletCurve | L corner at (10,0,0), lines to (0,0,0) and (10,10,0) | `Curve.CreateFilletCurves(c1, p1, c2, p2, 2.0, join=True, trim=True, arcExtension=False, 0.001, 0.01)` | 1 curve (joined), length 19.141593 | 16 + pi = 19.141593 | not checked |
| OffsetCurve | circle r=5 in XY | `Curve.Offset(Plane.WorldXY, 1.0, 0.001, Sharp)` | 1 curve, length 37.699112 | outward: 12 pi = 37.699112 (inward would be 25.132741) | not checked |
| Loft | circles r=1 at z=0 and z=3 | `Brep.CreateFromLoft([c0,c1], unset, unset, Normal, closed=False)` | area 18.849556, 1 face | 6 pi = 18.849556 | not checked |
| Sweep1 | rail along z from 0 to 10; one line section of length 1 along x | `Brep.CreateFromSweep(rail, shape, False, 0.001)` | area 10.0 | 10 | not checked |
| BrepSplit | box 2 cube, cut by a planar rectangle at x=1 covering the full cross-section | `brep.Split(cutter, 0.001)` | 2 pieces, each open (`IsSolid` False), 5 faces each; not capped. Volumes left out: an open piece has no volume | not defined for an open piece | not checked |
| OffsetCorner Sharp | open L polyline (0,0)-(10,0)-(10,10), offset 1 | `PolylineCurve.Offset(WorldXY, 1.0, 0.001, Sharp)` | 1 curve, length 22.0 | 22 (sharp corner) | not checked |
| OffsetCorner Round | same | `Offset(..., Round)` | 1 curve, length 21.570796 | 20 + pi/2 = 21.570796 | not checked |
| OffsetCorner Smooth | same | `Offset(..., Smooth)` | 1 curve, length 21.642858 | not hand-worked (between round and sharp) | not checked |
| OffsetCollapse | circle r=1, inward 1.5 (collapses) | `Curve.Offset(WorldXY, -1.5, 0.001, Sharp)` | no curve returned | nothing: radius would be negative | not checked |
| FilletCurve, too big | L corner, sides of length 10 and 3, r=5 | `CreateFilletCurves(..., 5.0, join, trim, False, 0.001, 0.01)` | nothing returned | the tangent length 5 is longer than the 3-long side | not checked |
| BooleanUnion, shared face | two unit cubes sharing a face | `CreateBooleanUnion` | 1 piece, volume 2.0, 10 faces | 2.0; a merged solid would have 10 faces | not checked |
| BooleanUnion, shared edge only | two unit cubes touching along a vertical edge | `CreateBooleanUnion` | 1 piece, volume 2.0 | 2.0 (the cubes are not joined by the edge alone; Rhino returns one piece) | not checked |
| BooleanDifference, touching face | unit cube minus a unit cube sharing a face | `CreateBooleanDifference` | 1 piece, volume 1.0 | 1.0 | not checked |
| Loft3 Normal | circles r=1 at z=0, r=2.5 at z=2, r=1.2 at z=5 | `CreateFromLoft(..., LoftType.Normal, open)` | area 74.761013, 1 face | not hand-worked | not checked |
| Loft3 Loose | same sections | `LoftType.Loose` | area 51.689171, 1 face | not hand-worked; differs from Normal | not checked |
| Loft3 Tight | same sections | `LoftType.Tight` | area 74.649958, 1 face | not hand-worked; close to Normal | not checked |
| Loft3 Straight | same sections | `LoftType.Straight` | area 65.493911, 1 face | not hand-worked; differs from Normal | not checked |
| SweepBentRail | rail (0,0,0)-(0,0,10)-(10,0,10), circle r=1 section | `SweepOneRail.PerformSweep`, `RailType` set to DistanceToBoundary, then RollingBall | area 125.663707 in both, 1 face | 2 pi x 20 = 125.663706 (lateral area, no caps) | not checked |
| FilletEdges | box 2 x 2 x 1, two vertical edges r=1.5 | `Brep.CreateFilletEdges` with the 8 arguments tried | error: no overload takes these arguments | not run | not checked |

## Notes from this batch

- **Split:** the open-piece result is Rhino's normal output: the cut is not capped, so each piece has no volume to report.
- **Sweep frame styles:** `DistanceToBoundary` and `RollingBall` gave the same area here. Setting `RailType` may not change the frame on a single-section sweep; not resolved.
- **Loft types:** Normal, Loose, Tight and Straight give four different areas for three uneven sections; Tight and Normal are close.
- **Failures:** Rhino returns nothing for an inward offset that collapses and for a fillet longer than the side it sits on. `CreateFilletEdges` did not accept my argument list; the right overload is still to be found.
- **Not measured yet:** trims by a curve that only just crosses, and shells with a thickness close to the radius (both still to do).
- **Curva comparison:** all these rows say "not checked". The next step is to find Curva's matching tests and code paths for each row.
