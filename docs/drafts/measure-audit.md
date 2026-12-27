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
