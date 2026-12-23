# Roofs: what Curva has against the VisualARQ notes

Row by row against `14-roofs.md`, on `check/roofs` (on top of `check/schedules`). Status words:
**have** (the option or command exists here), **built** (changed in this branch), **missing** (buildable
with the current engine), **waiting** (needs OPO or a newer engine, or another feature first), **not
checked** (not looked at yet, so no claim either way).

| Row in the notes | Status | Where, or what it needs |
|---|---|---|
| Command `Roof` | have | `commands/architecture/roof.rs` |
| Type shed, gable, hip | have | `FORMS` in `roof.rs` |
| Two opposite corners; shed low side first | have (Corners mode), shed side not checked | `Corners` in `roof.rs`: two opposite corners on the plan, made into the rectangle; which side is low for a shed is not checked |
| `3Point` | have | `THREE_POINT` option |
| `FromCurves`, one roof per closed curve | have (`Curves` mode) | `CURVES`; per-curve result not checked |
| Shed one slope, gable two, hip one per side | have | `roofs.rs` solids |
| Name, description, tag, style | have | shared with walls and slabs |
| Type can be changed later | have | Properties has a Type row (shed, gable, hip) in `opo_properties.rs`; slopes and settings stay, the overhang row reports a form that refuses it |
| Type starts as hip | **built** | was gable; `TYPE` default in `roof.rs` |
| Slopes: one value or one per slope; starts at 32.66 | have | `DEFAULT_SLOPE`, `set_edge_slope`, `RoofChangeSlopeAngle` |
| Height: changing it changes the slopes | have (option) | `HEIGHT`; the behaviour is not checked |
| Axis angle for gable ridge | waiting | `RIDGE` has Auto, Along and Across only; an angle needs the engine's ridge axis |
| Top cut height (hip) | waiting | needs the engine to cut the solids flat |
| Edge cut: flat, plumb, square | waiting | needs the engine's edge geometry; the style's plumb default follows from it |
| Alignment: top, middle, bottom; starts at top | have | `ALIGNMENTS` |
| Elevation | have | `ELEVATION` |
| Link to level | have | `put_on_level`, the function walls and slabs use. Roofs, columns and beams are drawn on the current level and move with it: a test each (`a_roof_is_drawn_on_the_current_level…`, `a_column_…`, `a_beam_…`) |
| Thickness, area, slope areas, volume shown | partly | thickness and volume in schedules; per-slope area needs the engine |
| `RoofStyles` window | waiting | goes in the shared Styles panel, which the interface thread builds on `check/styles-main-2` |
| Control point at each corner | on another branch | grips exist on `check/roof-grips-main` (2faeab9f), not on this branch |
| Ridge control points and direction (shed, gable) | on another branch | grips on `check/roof-grips-main` (2faeab9f) |
| Arrow changes the height | on another branch | grips on `check/roof-grips-main` (2faeab9f) |
| `RoofAdd`, `RoofSubtract` | have | `roof_boolean.rs` |
| `RoofChangeSlopeAngle` | have | `roof_slope.rs` |
| `RoofExplode`, original stays | have | `roof_explode.rs` |
| Move, rotate, copy, undo, save, units; layer Roofs | partly | the layer comes from the style's layers; no fixed "Roofs" layer name in `roof.rs`; moving and copying are shared with walls, not run |
| Roofs cut where they meet | waiting | engine boolean between solids |
| Roofs and walls leave each other whole | waiting | depends on the engine boolean |
| Normal layer of a roof cuts a slab's | waiting | same |
| Lost slopes on a style change | not copied | a fault in VisualARQ, which we do not copy |
| Plan cuts at the cut height | waiting | depends on the top cut |
| Sections and section drawings show the layers | not checked | needs a run in the app |
| Roofs from surfaces; curved boundaries | waiting | later, as the notes say |

## Decisions taken
- **Starting type: hip.** The notes say VisualARQ starts a roof as a hip, tried in 3.2. Curva started it as a
  gable. The default is changed on `check/roofs`. About 38 places in the tests make a roof without naming its
  type, so the cloud lane will show any expectation that assumed a gable.

Read on 23 Dec 2026, from the code (not run): `RoofAdd` and `RoofSubtract` already exist in `roof_boolean.rs`. The `outline_join` module on `check/slab-notes` works on flat closed curves, so it unblocks no row here yet; the waiting rows are about solids (roofs cut where they meet, normal layer cuts a slab).
