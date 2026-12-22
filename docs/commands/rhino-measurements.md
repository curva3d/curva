# Rhino 8 measurements through RhinoCommon

Numbers from Rhino 8 (8.36.26296), taken with `run_python` (RhinoCommon) on small shapes. No interactive
commands were run, and no objects were added to or removed from any document. Each row gives the shape, the
call, the settings and what came back.

The last column says what Curva gives for the same shape. "MCP 0.1.10" means the built Curva release 0.1.10
run headless through `curva-app --mcp` (run_commands and list_objects). "Test" means a Curva unit test in the
file named; "agree" or "differs" is against Rhino's number in the same row.

| Command | Shape | Call and settings | Rhino result | Expected by hand | Curva |
|---|---|---|---|---|---|
| BooleanUnion | box 2 cube at origin, box 2 cube at (1,1,1) | `Brep.CreateBooleanUnion([a,b], 0.001)` | volume 15.0, 12 faces | 15 | MCP 0.1.10: volume 15.0, agree |
| BooleanDifference | same boxes, a minus b | `Brep.CreateBooleanDifference([a],[b], 0.001)` | volume 7.0, 1 piece | 7 | MCP 0.1.10: volume 7.0, agree |
| BooleanIntersection | same boxes | `Brep.CreateBooleanIntersection([a],[b], 0.001)` | volume 1.0, 1 piece | 1 | Test `boolean.rs` `overlapping_cubes_unite_cut_and_intersect` (expects 1 for the intersection); agree by test |
| BrepSplit | box 2 cube, cut by a planar rectangle at x=1 covering the full cross-section | `brep.Split(cutter, 0.001)` | 2 pieces, each open (`IsSolid` False), 5 faces each; not capped. Volumes left out: an open piece has no volume | not defined for an open piece | not run in Curva yet; the Split command is the next check |
| FilletCurve | L corner at (10,0,0), lines to (0,0,0) and (10,10,0) | `Curve.CreateFilletCurves(c1, p1, c2, p2, 2.0, join=True, trim=True, arcExtension=False, 0.001, 0.01)` | 1 curve (joined), length 19.141593 | 16 + pi = 19.141593 | Point picks need viewport clicks, so not run on MCP; code `fillet.rs` `fillet_curves`; no length test found; not checked |
| FilletCurve, too big | L corner, sides of length 10 and 3, r=5 | `CreateFilletCurves(..., 5.0, join, trim, False, 0.001, 0.01)` | nothing returned | the tangent length 5 is longer than the 3-long side | not run; code `fillet.rs`; no test found |
| OffsetCurve | circle r=5 in XY | `Curve.Offset(Plane.WorldXY, 1.0, 0.001, Sharp)` | 1 curve, length 37.699112 | outward: 12 pi = 37.699112 (inward would be 25.132741) | Test `offset.rs` covers a square (inward 32, outward 48), not a circle; no circle test; no agree/differs |
| OffsetCorner Sharp | open L polyline (0,0)-(10,0)-(10,10), offset 1 | `PolylineCurve.Offset(WorldXY, 1.0, 0.001, Sharp)` | 1 curve, length 22.0 | 22 (sharp corner) | Test `offset.rs` `a_polyline_offsets_with_sharp_corners` offsets to the inside (points (0,1), (9,1), (9,10)); the other side is not tested, so no direct agree |
| OffsetCorner Round | same | `Offset(..., Round)` | 1 curve, length 21.570796 | 20 + pi/2 = 21.570796 | no round-corner test found; no agree/differs |
| OffsetCorner Smooth | same | `Offset(..., Smooth)` | 1 curve, length 21.642858 | not hand-worked (between round and sharp) | no smooth-corner test found |
| OffsetCollapse | circle r=1, inward 1.5 (collapses) | `Curve.Offset(WorldXY, -1.5, 0.001, Sharp)` | no curve returned | nothing: radius would be negative | not run; no test found |
| Loft | circles r=1 at z=0 and z=3 | `Brep.CreateFromLoft([c0,c1], unset, unset, Normal, closed=False)` | area 18.849556, 1 face | 6 pi = 18.849556 | Test `sweep.rs` `two_equal_circles_loft_into_a_cylinder` (open area TAU x 2 x 3 = 6 pi); agree by test |
| Loft3 Normal | circles r=1 at z=0, r=2.5 at z=2, r=1.2 at z=5 | `CreateFromLoft(..., LoftType.Normal, open)` | area 74.761013, 1 face | not hand-worked | MCP 0.1.10: lofted surface created (id 3), but list_objects gives no area; Test `sweep.rs` `three_sections_loft_smoothly_through_all_of_them` checks bounds and volume > 0, no area number; differs in what is checked, no agree/differs on value |
| Loft3 Loose | same sections | `LoftType.Loose` | area 51.689171, 1 face | not hand-worked; differs from Normal | Curva has no loft style option yet (`extrude_crv.rs`/loft command notes say Style is to come); not available |
| Loft3 Tight | same sections | `LoftType.Tight` | area 74.649958, 1 face | not hand-worked; close to Normal | not available (no Style option) |
| Loft3 Straight | same sections | `LoftType.Straight` | area 65.493911, 1 face | not hand-worked; differs from Normal | not available (no Style option) |
| Sweep1 | rail along z from 0 to 10; one line section of length 1 along x | `Brep.CreateFromSweep(rail, shape, False, 0.001)` | area 10.0 | 10 | Test `sweep.rs` `a_circle_swept_along_a_line_is_a_cylinder` covers a straight rail, circle section; no area for the line section; no agree/differs |
| SweepBentRail | rail (0,0,0)-(0,0,10)-(10,0,10), circle r=1 section | `SweepOneRail.PerformSweep`, `RailType` set to DistanceToBoundary, then RollingBall | area 125.663707 in both, 1 face | 2 pi x 20 = 125.663706 (lateral area, no caps) | no bent-rail test found (`sweep_rail.rs` tests only a single-section global shape blending case); not checked |
| FilletEdges | box 2 x 2 x 1, two vertical edges r=1.5 | `Brep.CreateFilletEdges` with the 8 arguments tried | error: no overload takes these arguments | not run | not run; overload still to find |

## Notes from this batch

- **Split:** the open-piece result is Rhino's normal output: the cut is not capped, so each piece has no volume to report.
- **Sweep frame styles:** `DistanceToBoundary` and `RollingBall` gave the same area here. Setting `RailType` may not change the frame on a single-section sweep; not resolved. A non-round section (rectangle) is still to measure.
- **Loft types:** Normal, Loose, Tight and Straight give four different areas for three uneven sections; Tight and Normal are close. Curva has only Normal.
- **Failures:** Rhino returns nothing for an inward offset that collapses and for a fillet longer than the side it sits on. `CreateFilletEdges` did not accept my argument list; the right overload is still to be found.
- **Curva's MCP route:** curve picks (fillet, offset, polyline) need a viewport click, so typed points do not select curves on the headless server. Those rows need kernel tests, not MCP runs.
- **Not measured yet:** trims by a curve that only just crosses, shells with a thickness near the radius, box fillets (overload pending), and a rectangular-section sweep.
