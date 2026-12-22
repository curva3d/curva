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

## Batch 3: trims, shells, sweeps, fillets, meshes, SubD, contours and projection

| Command | Shape | Call and settings | Rhino result | Expected by hand | Curva |
|---|---|---|---|---|---|
| TrimSliver | 10 x 10 square, cut by a planar rectangle starting at x=9.99 | `Brep.Split(cutter, 0.001)` | 2 pieces, areas 0.1 and 99.9 | 0.1 and 99.9 | needs a kernel test (trim by a curve or surface crossing) |
| TrimSliver 0.1 | same, cut at x=9.9 | `Split` | areas 1.0 and 99.0 | 1.0 and 99.0 | needs a kernel test |
| TrimSliver inside tolerance | same, cut at x=9.9999 | `Split` | no pieces returned | the cut lies within 0.001 of the edge and is ignored | needs a kernel test; Rhino ignores a cut that close to an edge |
| SweepRect RollingBall | rail (0,0,0)-(0,0,10)-(10,0,10), 1 x 1 square section | `SweepOneRail`, `RailType.RollingBall` | 1 face, area 80.0 | 4 sides x 1 x rail length 20 = 80 | needs a kernel test |
| SweepRect DistanceToBoundary | same | `RailType.DistanceToBoundary` | not run: `RailType` has no member of that name | n/a | needs a kernel test; the enum member name is still to find |
| ShellBox solid | 2 cube | `Brep.CreateOffsetBrep(b, -0.2, solid=True, extend=True, 0.001)` | returns nothing | an inward 0.2 solid shell would have volume 8 - 1.6^3 | needs a kernel test; Rhino returned nothing here |
| ShellBox open | 2 cube | `CreateOffsetBrep(b, -0.2, solid=False, ...)` | 1 brep, volume 4.096 (the inner 1.6 cube) | not hand-worked; 4.096 is 1.6 cubed | needs a kernel test; the result is not a shell |
| FilletEdges | 2 x 2 x 1 box, vertical edges | `Brep.CreateFilletEdges` with the 9-argument list | error: int given where a BlendType/RailType enum is expected; the Python.NET overload is still unresolved | n/a | needs a kernel test; overload to find |
| MeshSphere | sphere r=1, max edge 0.5 | `Mesh.CreateFromBrep` with `MaximumEdgeLength` 0.5 | 1 mesh, 512 faces | not hand-worked | needs a kernel test |
| MeshSphere 0.25 | same, max edge 0.25 | `MaximumEdgeLength` 0.25 | 1 mesh, 512 faces: the same count as at 0.5 | more faces expected; the setting may not apply through this call | needs a kernel test; setting not honoured here |
| QuadRemesh | sphere mesh | `Mesh.QuadRemeshing` | error: no such method in this RhinoCommon | n/a | not measured; the method is not in this API |
| SubDFromMesh | 2 cube mesh | `SubD.CreateFromMesh` | 6 faces, 13 edges, 8 vertices | a cube has 6 faces, 12 edges, 8 vertices | needs a kernel test; the 13 edges is unexplained |
| Contour | 2 cube, z from 0 to 2, spacing 0.5 | `Brep.CreateContourCurves(brep, start, end, 0.5)` | 5 curves, each a square of length 8 | z = 0, 0.5, 1, 1.5, 2: five squares of perimeter 8 | needs a kernel test |
| OffsetSurfaceAsSolid | 4 x 4 plane, offset 1 as a solid | `Brep.CreateOffsetBrep(plane, 1.0, solid=True, ...)` | 1 solid, volume -16.0 (sign reversed; magnitude 16) | 16 | needs a kernel test; sign convention to check |
| ProjectLine | line z=5, x 2 to 8, projected down onto a 10 x 10 plane | `Curve.ProjectToBrep(line, plane, (0,0,-1), 0.001)` | 1 curve, length 6.0 | 6 | needs a kernel test |

## Batch 4: loft surfaces on a grid, SubD count, sphere mesh, QuadRemesh

Loft shapes are read from `Brep.CreateFromLoft` and the underlying surface: degree and control point count in U (along the loft) and V (across the sections), and the point at a 5 x 5 grid of parameters (`PointAt`, ends included). The grid is given as the first row, the middle point and the last point, all rounded to 4 places. "Needs a kernel test" means a cloud thread writes the test from these numbers.

| Command | Shape | Result (degree U, V; control points U, V) | Grid points | Curva |
|---|---|---|---|---|
| Loft3 Normal | circles r=1 at z=0, r=2.5 at z=2, r=1.2 at z=5, open | degU 3, degV 2; cpU 5, cpV 9 | first row (1,0,0) (0,1,0) (-1,0,0) (0,-1,0) (1,0,0); middle (-2.5255, 0, 2.232); last (1.2, 0, 5) | needs a kernel test; main's loft is Normal only |
| Loft3 Loose | same sections | degU 2, degV 2; cpU 3, cpV 9 | first row as Normal; middle (-1.8, 0, 2.25); last (1.2, 0, 5) | needs a kernel test; not in main |
| Loft3 Tight | same sections | degU 3, degV 2; cpU 5, cpV 9 | first row as Normal; middle (-2.5128, 0, 2.1163); last (1.2, 0, 5) | needs a kernel test; not in main |
| Loft3 Straight | same sections | degU 1, degV 2; cpU 3, cpV 9 | first row as Normal; middle (-2.3886, 0, 2.2571); last (1.2, 0, 5) | needs a kernel test; not in main |
| Loft3 Normal closed | same sections, closed | degU 3, degV 2; cpU 6, cpV 9 | first row as Normal; middle (-1.5809, 0, 4.9071); last (1, 0, 0) | needs a kernel test; closed is not in main |
| Loft open curves, Normal | three open polylines of 3, 6 and 8 points, at z=0, 2, 4 | degU 3, degV 1; cpU 5, cpV 9 | first row (0,0,0) (1.312, 0.656, 0) (2.3842, 0.8079, 0) (3.1921, 0.4039, 0) (4, 0, 0); middle (3.4408, 1.2796, 2); last (8, 0, 4) | needs a kernel test |
| Loft open curves, Straight | same polylines | degU 1, degV 1; cpU 3, cpV 9 | first row as Normal; middle (3.4408, 1.2796, 2); last (8, 0, 4) | needs a kernel test |
| SubDFromMesh | box mesh with one face per side, welded and compacted | 6 faces, 12 edges, 8 vertices | not applicable | needs a kernel test. The earlier count of 13 came from an unwelded mesh, so it is resolved |
| MeshSphere | sphere r=1, `SimplePlanes` off, `RefineGrid` on | 512 faces, 559 vertices at max edge 0.5 and also at 0.25 | not applicable | not reliable: the setting did not change the count. Do not write a test from it |
| QuadRemesh | sphere | no `CreateQuadRemeshBrep` or `QuadRemesh` method in this RhinoCommon; three names tried | not applicable | not measured; the method is not in this API |
