# Measuring and checking: audit (check/measure-daily, from main)

Read from the code, not run. Nothing has been compiled or tried in the running app.

Command names are matched without regard to case, so `ExtractIsoCurve` is the registered
`ExtractIsocurve`.

| Command | Status | Notes |
|---|---|---|
| Distance, Angle, Length | exists | Registered in `analyze/mod.rs`. Not read in full. |
| Radius | exists, units | `doc.length_text`, so the model's unit and decimals are used. Not tested. |
| **Diameter** | **added** | `analyze/diameter.rs`: twice the radius, same units. Test: a circle of radius 1 reports the diameter of 2. |
| Area | exists, totals | Sums curves, bodies and meshes; formatted with `format_area`. No clipboard step; Rhino's clipboard behaviour is not confirmed. Architecture walls with openings not checked. |
| Volume | exists, refuses open solids | `nurbs/solids/volume.rs`: an open body is refused with `error.volume_needs_solids`. Sums several; six significant figures. Not tested here. |
| AreaCentroid, VolumeCentroid | exists | Registered as recipes. Not read in full. |
| BoundingBox | exists | Registered. World, plane and object forms not checked. |
| EvaluatePt, What, Dir | exists | Registered. Not read in full. |
| List | **missing** | Rhino's text listing of object properties. Not added: it is a text window or output, which is a new surface. Recommend a decision. |
| Flip | exists | `edit/mod.rs`. |
| Check | exists (meshes) | `mesh/mod.rs`. Rhino's Check covers curves, surfaces and solids too; that part is missing. |
| SelBadObjects | **missing** | Not registered. Needs a validity test per body, which the kernel may not expose. |
| ShowEdges | exists | `analyze/show_edges.rs`. |
| Contour, Section, Silhouette | exist | Registered in `analyze/mod.rs`. Not read in full. |
| Make2D | exists | `layouts/make2d`. |
| DupBorder, DupEdge | exist | Registered in `commands/mod.rs`. |
| ExtractIsoCurve | exists | Registered as `ExtractIsocurve`, matched without case. |
| Project, Pull | exist | Registered in `commands/mod.rs`. |

## Not checked in this pass

- Millimetre and metre models: the units path is `doc.length_text` and `format_area`; the
  decimals were not traced.
- Several objects with a total: Area and Volume total; Length and the others were not traced.
- Architecture wall area and volume with openings, and room area: not traced.
- Undo for commands that make something (DupBorder, DupEdge, Project, Pull, Make2D): not traced.
- Clipboard: no measuring command copies its result; confirm Rhino's behaviour before adding it.

## Changed on this branch

- `analyze/diameter.rs`: the Diameter command, with a test. Registered next to Radius in
  `analyze/mod.rs`, in `order.rs` and in `commands/mod.rs`; prompt, result and about lines in the
  locales.

## Round 2 (same branch)

Done, with tests unless noted. Nothing compiled or run.

- **Built walls and doors were measured as nothing.** `bodies_of` only reads a body's own shape,
  and a wall is an instance. `measured_bodies` (in `commands/support.rs`) reads the solids behind an
  instance. Used by Area, Volume, and the area and volume centroids (a wall gives one centre per
  solid). BoundingBox already read instances.
- **Area** on a solid, or a built wall, is the surface area of every face, the reveals of an
  opening included. The result says so: "Surface area of all faces: …". Curves and meshes keep "Area:".
  Numbers are six significant figures, not three decimals (a mm model read "34500000.000 mm²").
- **Volume** test: a wall 5000 long, 2700 high, with a 900 × 2100 door: 2 670 300 000 mm³, which is
  2.6703 m³ after switching the model to metres (`a_wall_with_its_door_is_measured_by_its_solids`).
  Relies on the door cutting the wall's solids, which `builder_tests` already checks.
- **Length** of a built wall is its path (5000 in the test). A solid or other object with no curve
  and no path is refused with `error.length_none`, not reported as "Length: 0".
- **List** (new): one line per object in the history: kind, layer, id, size, closed or open. Walls and
  doors give their type and path length. Test on a line and a cube.
- **DupBorder, DupEdge, Project, Pull, Contour, Section**: results go on the current layer
  (`output_layer`), and an empty result is refused with `error.nothing_made`. No test for the layer
  yet. Undo is one step, as the recipe machinery records it. Make2D not changed: it draws to its own
  layout and was not traced.
- **SelBadObjects** (new): selects objects whose geometry does not check. A curve uses `Curve::check`.
  A solid or surface is bad when its volume or area cannot be worked out, which is a proxy: the kernel
  has no full validity test for bodies.
- **Check for curves, surfaces and solids**: not done. "Check" is already the mesh command, and
  changing its dispatch is a decision, not a fix. `Curve::check` is the test to use when it is built.
- **Diameter**, from round 1: as before.

Still open: layer test for the derived commands; Make2D layer; units decimals for Distance and the
other length commands beyond `length_text`; mm and m checks for areas of walls beyond the volume test.

## Round 3

- **Check** now covers every object it is given, as Rhino: meshes as before, curves by Curve::check, solids by whether their volume works out, surfaces by whether their area works out and how many naked edges they have. Built walls and doors go through their solids. Each line starts with the object id. Other objects are counted as cannot be checked.
- **Layer test** added for DupBorder only. DupEdge, Project, Pull, Contour, Section and Make2D have the change but no layer test yet.
