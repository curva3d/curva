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

## Batch 5: Sweep2, NetworkSrf, Patch, Blend, Rebuild, ExtendCrv, multi-cutter difference

Degree, control point counts, area or length, and a grid of points (3 x 3 or 5 along the curve). Rows marked "needs a kernel test" are for a cloud thread to write from these numbers.

| Command | Shape | Result | Grid or points | Curva |
|---|---|---|---|---|
| Sweep2 | two rails, (0,0,0)-(5,0,5)-(10,0,0) and (0,4,0)-(5,4,6)-(10,4,0), two line sections at the ends | area 59.7638; degree U 3, V 1; control points 4 x 2 | rows at U = 0, 0.5, 1: (0,0,0) (0,2,0) (0,4,0); (2.5,0,2.5) (2.5,2,2.75) (2.5,4,3); (5,0,5) (5,2,5.5) (5,4,6) | needs a kernel test; with the height kept as its own rail |
| NetworkSrf | 2 by 3 curves: two along U at y=0 and y=4 (middle point at z=1 and z=0.5), three along V at x=0, 5, 10 (middle at z=0.5) | degree 3, 3; control points 6 x 12; area not reported by this binding | 3 x 3 grid: (0,0,0) (5.001,0.059,0.487) (10,0,0); (0.012,1.985,0.124) (5.048,2.03,0.492) (9.988,1.985,0.124); (0.024,3.97,0.249) (5.094,4,0.496) (9.976,3.97,0.249) | needs a kernel test; the result is not flat, so the grid is what matters |
| Patch | loop of four lines around a 10 x 10 square | area 100.0022 | not sampled | needs a kernel test; Rhino fills the loop with a slightly curved surface, area a little over 100 |
| BlendCurve Position | two lines, (0..5, 0, 0) and (10..15, 0, 0), gap of 5 | degree 1; control points 2; length 5.0 | points at t = 0, 1/4, 1/2, 3/4, 1 along it: x = 5, 6.25, 7.5, 8.75, 10 | needs a kernel test |
| BlendCurve Tangency | same | degree 3; control points 4; length 5.0 | x = 5, 6.25, 7.499, 8.75, 10 | needs a kernel test |
| BlendCurve Curvature | same | degree 5; control points 6; length 5.0 | x = 5, 6.25, 7.5, 8.75, 10 | needs a kernel test |
| Rebuild curve | circle r=5 rebuilt to 10 points, degree 3, preserve tangents | degree 3; control points 13; length 31.4085 | largest distance from the circle of r=5 over 50 samples: 0.00206 | needs a kernel test; the deviation is the thing to match, not the count |
| Rebuild surface | flat 10 x 10 plane rebuilt to 5 x 5 points, degree 3 | degree 5 by 5; control points 6 by 6 | not measured here | needs a kernel test; Rhino's degree and count came back differently from the request, so check the rule |
| ExtendCrv Line, Smooth, Arc | 10-long line extended 3 past its end | Line: degree 1, 4 control points; Smooth: degree 1, 3 control points; Arc: degree 1, 4 control points; all length 13 | end at (13,0,0) in each | needs a kernel test; on a straight line the three styles match. The arc was not measured (my arc constructor gave length 0), so the style that differs on a curved end is still to measure |
| BooleanDifference, three cutters | 10 cube minus three 2 x 2 through-cutters at (1,1), (6,1), (3,6) | 1 piece; volume 880.0 | not applicable | 1000 - 3 x 40 = 880, agrees by hand; needs a kernel test |

## Batch 6: repairs and mesh and solid tools

Repairs first: the plane rebuild is now degree 3 by 3 with 5 by 5 points, as asked; the ExtendCrv and NetworkSrf area rows are measured below. Rows marked "not reliable" should not be used for a test.

| Command | Shape | Result | Curva |
|---|---|---|---|
| Rebuild plane (repaired) | 10 x 10 plane to 5 x 5 points, degrees 3 and 3 | degree 3 by 3; control points 5 by 5 | needs a kernel test |
| ExtendCrv 90-degree arc | arc r=5, 90 degrees, extended 3 past its end | length 10.854 in all three styles; end at (-3, 5, 0) for Line, (-2.823, 4.127, 0) for Smooth and for Arc | needs a kernel test; Line differs from Smooth and Arc at the end point |
| ExtendCrv open spline | interpolated spline through 5 points (0,0), (2,1), (4,1.5), (6,1), (8,0), extended 3 past its end | length 11.6279 in all three styles; end at (10.518, -1.631) for Line with 10 points, (9.944, -2.218) for Smooth with 7, (10.139, -2.076) for Arc with 10 | needs a kernel test; the end points and point counts differ by style |
| NetworkSrf area | the 2 by 3 network from batch 5 | area 39.5935 (AreaMassProperties on the Brep) | needs a kernel test |
| MeshFromBox | 2 cube, default settings | 8 vertices, 6 faces; `IsClosed` false | needs a kernel test. The default mesh has one face per side, and `IsClosed` is reported false |
| MeshBoolean | two 2 cubes overlapping | `CreateBooleanUnion` on the two meshes returned two 6-face meshes, not one merged mesh | not reliable: the call did not merge |
| ReduceMesh | sphere r=1, max edge 0.1, 4608 faces, reduce to half | 5002 faces afterwards (more, not fewer); max vertex deviation from r=1 0.00151 | not reliable: the target count was not reached through this call |
| WeldUnweld | box mesh, 8 vertices, weld and unweld at 30 degrees | 8 vertices after weld and after unweld | not reliable: no change was seen |
| CapCylinder | open cylinder r=1, h=3, `CapPlanarHoles` | solid; volume 9.4248 = pi x 1^2 x 3 | needs a kernel test |
| MergeCoplanarFaces | union of two 1 cubes side by side | faces 10 before, 6 after; volume 2.0; returns true | needs a kernel test |
| ShellBox | 2 cube, top face removed, thickness 0.2 | `Brep.CreateShell` takes a different argument list here; not measured | not measured; find the overload |
| Pipe flat | line of length 10, radius 1, flat caps | 1 solid; volume 31.4159 = pi x 10 | needs a kernel test |
| Pipe round | same, round caps | 1 solid; volume 35.6047 = pi x 10 + 4/3 pi | needs a kernel test |
| IntersectSpheres | two spheres r=2, centres 2 apart | 1 curve, a circle of radius sqrt 3, length 10.8828 = 2 pi sqrt 3 | needs a kernel test |

## Batch 7: re-run of the "not reliable" rows, and flipped faces

The batch 6 rows above used only the first piece of `Mesh.CreateFromBrep`, which returns one mesh per face. Those rows were open meshes, so the results below replace them: every piece is appended into one mesh, then `CombineIdentical(True, True)` and `Compact()`. Curva's file and line are from the code as read, not built.

| Command | Shape | Rhino 8 result | Curva (code read) | Difference |
|---|---|---|---|---|
| MeshFromBox (closed) | 2 cube, pieces appended | closed; 36 triangles; volume 8.0 | `curva-mesh`, box meshes are closed triangles | none recorded |
| MeshRepair, flipped face | the closed cube, one face's vertices reversed | closed; volume 7.6667; `UnifyNormals` restores 8.0 | `commands/mesh/check.rs:204, 231` (`UNIFY` on by default, `Mesh::unified` at `curva-mesh/src/repair.rs:25`), tested at `repair.rs:449` (cube with 4 and 6 faces turned, volume 1.0 back) | none recorded; Curva's default options differ from Rhino's MeshRepair dialog, not checked |
| MeshBoolean union, faces in the same planes | two 2 cubes, offset by 1 in x (four planes shared) | result `IsClosed` false, volume 11.3333; exact answer 12 | `curva-mesh/src/boolean.rs:62` (manifold-rust, refuses open meshes) | Rhino's result is open and short here. Only where faces lie in the same plane |
| MeshBoolean difference, faces in the same planes | same two, first minus second (shared planes) | `IsClosed` false, volume 3.3333; exact answer 4 | `boolean.rs:79` | as above: open result only where faces lie in the same plane |
| MeshBoolean union, no shared planes | 2 cube at the origin and 2 cube offset by (1, 1, 1) | closed, 72 triangles, volume 15.0; exact 15 | `boolean.rs:62` | none |
| MeshBoolean difference, no shared planes | same two, first minus second | closed, 42 triangles, volume 7.0; exact 7 | `boolean.rs:79` | none |
| ReduceMesh | sphere r=1 from `CreateFromBrep` pieces (512 faces, closed) | `Reduce(256, ...)` gives 256 faces, closed | `curva-mesh/src/reduce.rs:32`, `reduced(target)`: "no more than target triangles"; may stop above target | matches in count; Curva may stop above the target, Rhino reached it |
| Weld (angle, 30 degrees) | closed cube (20 vertices, 36 faces) | 20 vertices, 36 faces | `Weld` by angle is done in Curva (`curva-mesh/src/weld_angle.rs`, reference row "Weld", status done, measured against Rhino 8). `repair.rs:101` is the separate distance weld used by MeshRepair | none found; not re-run in Curva |
| Unweld (angle, 30 degrees) | same cube | 48 vertices, 36 faces | `Unweld` by angle is done in Curva (`curva-mesh/src/mesh_unweld_angle.rs`, reference row "Unweld", status done) | none found; not re-run in Curva |

Summary: the three "not reliable" rows are now measured on closed meshes. The MeshBoolean open result shows only where faces of the two inputs lie in the same plane; with no shared planes, Rhino's union and difference are closed and exact. The Curva mesh boolean is not built here, so its answer is not measured. The weld and unweld by angle are done in Curva, so there is no gap there.

## Batch 8: "partly" rows (Join, Split, Trim, OffsetSrf, FilletEdge)

Measured through RhinoCommon where the option can be reached from the API. Options that only exist as a command prompt or a viewport click are marked not measured.

| Command and option | Rhino 8 result | Curva (read) | Difference |
|---|---|---|---|
| Join, six faces of a 2 box | one closed solid, volume 8.0 | `Join` in the reference is "partly", missing `Undo` only | `Undo` not measured (command-prompt option) |
| OffsetSrf, `Solid` (10 x 10 plane, distance 1) | one solid, `IsSolid` true; `GetVolume` gives -100, i.e. a 10 x 10 x 1 slab with the sign reversed | the reference's fourth column for OffsetSrf is `Solid` `DeleteInput`, so Curva has `Solid` | none for `Solid`; Curva lacks Corner, ThroughPoint, FlipAll, Loose, Tolerance and BothSides (reference, fourth column) |
| OffsetSrf, without `Solid` | one open surface, area 100, `IsSolid` false | reference: the other options are present | none recorded |
| OffsetSrf, `DeleteInput` | not measured yet: a command-prompt option | reference, fourth column: Curva has it | not measured |
| Split (`Point`, `Isocurve`, `Shrink`) | not measured: these are prompt options, not reachable from `Brep.Split` | reference: missing | not measured |
| Trim (`ExtendCuttingLines`, `ApparentIntersections`, `Line`) | not measured: these are prompt options | reference: missing | not measured |
| FilletEdge (`ChainEdges`, `FaceEdges`, radius handles, `RailType`, etc.) | not measured: `Brep.CreateFilletEdges` takes an edge list only | reference: missing | not measured |

## Batch 9: options from RhinoCommon, prompts not seen

The Rhino window holds 322 objects that are not all from these scripts, so the prompt options were not run as commands. Each row below is from RhinoCommon in a headless document; the Rhino prompts were not seen.

| Command and option | Rhino 8 result (RhinoCommon) | Curva (read) | Difference |
|---|---|---|---|
| ArrayCrv, Distance (spacing 2.5 on a 10 line, ends included) | `Curve.DivideByLength(2.5, True)` gives 5 points | not built; the reference lists ArrayCrv as absent from Curva | none checked, since Curva has no ArrayCrv |
| ArrayCrv, Orientation (frames on a quarter arc, r 5, 4 divisions) | `Curve.FrameAt` at 5 points; first x-axis (0, 1, 0), the arc's tangent at its start | not built | none checked, since Curva has no ArrayCrv |
| OffsetSrf, one side, not `Solid` (10 x 10 plane, distance 1) | `Brep.CreateOffsetBrep(srf, 1, False, False, tol)`: one open surface, area 100 | Curva has the one-sided offset | none recorded |
| OffsetSrf, `Solid`, one side (same plane) | `Brep.CreateOffsetBrep(srf, 1, True, False, tol)`: one solid, area 240, volume magnitude 100 (10 x 10 x 1), reported negative | Curva has `Solid` | none recorded |
| OffsetSrf, BothSides | not measured: the RhinoCommon call's `bothSides` argument was not varied in this batch | Curva lacks BothSides (fourth-column list) | **Curva lacks BothSides** |
| OffsetSrf, FlipAll | not measured | Curva lacks FlipAll | **Curva lacks FlipAll** |

## Batch 10: BothSides, FilletEdge, Split, Project (RhinoCommon, prompts not seen)

Curva's code was not read for Split, Trim or Project in this batch. Where a row says "Curva's code", it is from the reference only.

| Command and case | Rhino 8 result (RhinoCommon) | Curva (reference / read) | Difference |
|---|---|---|---|
| OffsetSrf, plane 10 x 10, distance 1, solid | one solid, area 240, volume magnitude 100, reported negative, 6 faces | reference: `Solid` present | none recorded |
| OffsetSrf, plane flipped (normal down), distance 1, solid | same as unflipped: area 240, volume magnitude 100 | reference: FlipAll missing | the flip did not change the result here; not a FlipAll test |
| OffsetSrf, box 10, distance 1, solid | `CreateOffsetBrep` returns nothing (None) | not built | Rhino returns no solid for an offset of a closed box with `solid` true and `extend` false; Curva's result not checked |
| Split, box 10 by a plane through its middle (z = 5) | 2 open pieces, 5 faces each, area 300 each, not solid | reference: `Split` "partly", options missing (`Point`, `Isocurve`, `Shrink`) | the open pieces are Rhino's normal result; the cut face is not capped |
| Split, box 10 by a plane that ends inside (x and y to 4 only) | 0 pieces: no split | not built | Rhino makes no cut when the cutter does not go all the way through |
| Project, line across a sphere r 5 projected along -z | one PolyCurve, length 31.4159 (two arcs of 15.708, entry and exit), degree 2 | reference: `Loose` missing; `DeleteInput` present | Loose not measured; ProjectToBrep gives the strict result only |
| FilletEdge, one edge, `RollingBall`, `Fillet` | not measured: `Brep.CreateFilletEdges` overload takes 8 arguments, and Python.NET rejects the enum arguments | reference: `ChainEdges` `FaceEdges` `RailType` `TrimAndJoin` missing | not measured |
| FilletEdge, `DistanceToBoundary` rail | not measured: `RailType` has no member `DistanceToBoundary` in this RhinoCommon | reference: `RailType` missing | not measured |

Reference correction: the ArrayCrv row on main shows Curva's options as "none", and that is out of date. Curva has ArrayCrv with `Items` and `NoRotation` (`curva-commands/src/commands/edit/array_crv.rs`, registered in `edit/mod.rs:55`). The row needs `Basepoint`, `Distance` and `Orientation` checked against it.
