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
| BrepSplit (open result) | box 2 cube, cut by a planar rectangle at x=1 covering the full cross-section | `brep.Split(cutter, 0.001)` | 2 pieces, each reported `IsSolid = False`, 5 faces, `GetVolume` 3.4 each | each piece should be a closed solid of volume 4 | not checked |

## Open points

- **BrepSplit:** the two pieces came back open (`IsSolid` False, 5 faces each), so the volumes of 3.4 are not
  a usable number. The cut face seems to be missing from each piece. Not resolved: the cutter may need the
  same tolerance or orientation as the box. Do not write a test from this row until that is settled.
- **OffsetCurve:** the sign of the offset follows the plane and the curve's direction; the row records the
  outward result only.
- Not measured in this batch: fillets between faces, trims, shells, SubD and mesh functions, and the
  measured rows listed as "not checked in Rhino" in `docs/commands/rhino-reference.md`.
