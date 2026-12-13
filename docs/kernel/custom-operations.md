# Custom kernel operations

Geometry Curva does itself because solidcore cannot do it yet (spec `docs/specs/engine-gaps.md`,
decision 0019). Each row has a `// CUSTOM KERNEL OPERATION: <name>` mark on the code that does it; a
test (`custom_operations_match_their_list`) fails if a mark has no row or a row no mark.

**Before every release** (`docs/releasing.md`): move solidcore to its latest revision on a branch,
and for each row check whether solidcore now covers the operation fully (the operation's tests pass
on solidcore's). Where it does, switch to solidcore's, delete Curva's code and the row, and say so in
the release notes. Then update "Checked at".

**Status for 0.1.8 (13 Dec 2026):** the "Checked at" column below was read against solidcore
`e6d6c60` (its `HEAD` on GitHub on 13 Dec 2026, merge of #31628), **read, not run**: function
signatures and doc comments were read in solidcore's source, and nothing was built or tested
against it. The revision the tests last ran on is different: #1129 (the pin move to `57878b9`) and
main (`9342f32`). No row is fully covered, so no operation is switched for 0.1.8. The pin stays at
`9342f32` in 0.1.8: `57878b9` fails `an_open_cone_comes_out_as_rhinos` (14 vs 16 creases) and its
open step was slower (#1146). Rows marked "not re-read" below carry their earlier verdict.

| Operation | Code | Used by | solidcore today | Checked at |
|---|---|---|---|---|
| spline-toolkit | `curva-kernel/src/spline.rs` | Match, Weight, Reparameterize, MakeUniform, SimplifyCrv, HandleCurve, Conic, Hyperbola, the arc extension | `curve_knots::insert_knot`, `remove_knot`, `set_degree` and `curve::extend_curve` cover parts on record curves; reparameterizing, uniform knots, weights, reversing and end derivatives are not there (`9342f32` adds an arc about a centre, proportional extension and proportional CV stretching, still not these) | `e6d6c60` (read 13 Dec 2026, not run) |
| surface-toolkit | `curva-kernel/src/surface.rs` (`NurbsSurface`) | BlendSrf, MatchSrf, ShrinkTrimmedSrf, ExtractIsocurve, the deformations | solidcore makes sheets from surfaces only inside itself (`surface::sheet` is private); `face_surface::FaceSurface` evaluates faces, which Curva uses where it can | `e6d6c60` (read 13 Dec 2026, not run) |
| isocurves | `curva-kernel/src/surface_ops.rs` (`Body::isocurve_through`) | ExtractIsocurve | `face_surface::FaceSurface` finds the point (engine); no isocurve extraction | `e6d6c60` (read 13 Dec 2026, not run) |
| shrink-trimmed | `curva-kernel/src/surface_ops.rs` (`Body::shrunk`) | ShrinkTrimmedSrf | none | `e6d6c60` (read 13 Dec 2026, not run) |
| surface-blending | `curva-kernel/src/surface_ops.rs` (`Body::blend_to`) | BlendSrf | `blend_surface::blend_edges` (G0 to G3, crown) since `9342f32`, but its G0 blend between straight edges is a plane whose record does not read back (status 1007), so a model holding it would not reopen | `e6d6c60` (read 13 Dec 2026, not run) |
| surface-matching | `curva-kernel/src/surface_ops.rs` (`Body::matched_to`) | MatchSrf | `surface_cvs::match_edge` (G0 to G2) since `9342f32`, but it refuses rational surfaces (cylinders, revolved surfaces) and flat faces, which MatchSrf takes | `e6d6c60` (read 13 Dec 2026, not run) |
| space-deformation | `curva-kernel/src/surface_ops.rs` (`Body::deformed`, `Curve::deformed`) | Twist, Bend, Taper, Flow, CageEdit | `surface_cvs::move_net` moves one untrimmed surface's points; deforming whole trimmed bodies is Curva's | `e6d6c60` (read 13 Dec 2026, not run) |
| curves-on-surfaces | `curva-kernel/src/surface_ops.rs` (`Body::pulled`, `curve_on_face`, `offset_on_surface`) | Pull, InterpCrvOnSrf, OffsetCrvOnSrf | `face_surface::FaceSurface` evaluates and finds nearest points (engine); the curves are fitted by Curva; `sweep::drop_curves` (since `9342f32`) drops curves onto one face's surface with its trims ignored, so Pull across a polysurface is Curva's | `e6d6c60` (read 13 Dec 2026, not run) |
| silhouettes | `curva-kernel/src/surface_ops2.rs` (`Body::silhouette`) | Silhouette | none; Curva reads its display mesh | `e6d6c60` (read 13 Dec 2026, not run) |
| unrolling | `curva-kernel/src/surface_ops2.rs` (`Body::unrolled`) | UnrollSrf | none | `e6d6c60` (read 13 Dec 2026, not run) |
| face-extrusion | `curva-kernel/src/surface_ops2.rs` (`Body::face_extruded`) | ExtrudeFace | `offset_faces` moves faces; extruding one face's outline and joining it is Curva's (with the engine's extrusion and boolean) | `e6d6c60` (read 13 Dec 2026, not run) |
| surface-fillets | `curva-kernel/src/surface_ops2.rs` (`Body::filleted_with`) | FilletSrf, ChamferSrf | `offset_sheet` and `split_faces` (engine) find the spine; the sections and skin are Curva's; `blend_surface::fillet_sheets` (since `9342f32`) rounds only sheets that meet along an edge, not ones that cross or stand apart as FilletSrf takes them | `e6d6c60` (read 13 Dec 2026, not run) |
| face-assembly | `curva-kernel/src/assemble.rs` (`Body::assembled`) | ExtrudeSrf, the gumball's extrusion, RailRevolve's seam | `stitch::stitch` sews one body; merging several bodies' records into one is Curva's | `e6d6c60` (read 13 Dec 2026, not run) |
| straight-extrusion | `curva-kernel/src/assemble.rs` (`Body::extruded_straight`) | ExtrudeSrf, the gumball | `thicken` and `offset_sheet` push along the normal, not along a direction | `e6d6c60` (read 13 Dec 2026, not run) |
| cone-to-point | `curva-kernel/src/making2.rs` (`Body::extruded_to_point`) | ExtrudeCrvToPoint for smooth curves | `loft_to_point` takes polygons of lines only; `surface::ruled` takes two curves | `e6d6c60` (read 13 Dec 2026, not run) |
| rail-revolve | `curva-kernel/src/making2.rs` (`Body::rail_revolved`) | RailRevolve | none | `e6d6c60` (read 13 Dec 2026, not run) |
| arc-extension | `curva-commands/src/commands/curves/extend.rs` (`extended`) | Extend with `Arc` | `curve::extend_curve` does natural and straight extensions only | `e6d6c60` (read 13 Dec 2026, not run) |
| curve-fairing | `curva-commands/src/commands/curves/fair.rs` (`Fair`) | Fair | none | `e6d6c60` (read 13 Dec 2026, not run) |
| curve-boolean-regions | `curva-commands/src/commands/curves/curve_boolean.rs` (`regions`) | CurveBoolean, Hatch with `Boundary` | `boolean::boolean2d` combines planar sheets; picking regions by clicks is Curva's | `e6d6c60` (read 13 Dec 2026, not run) |
| curve-matching | `curva-commands/src/commands/curves/match_curve.rs` (`matched_end`) | Match | none | `e6d6c60` (read 13 Dec 2026, not run) |
| curve-simplifying | `curva-commands/src/commands/curves/simplify_crv.rs` (`simpler`) | SimplifyCrv | none | `e6d6c60` (read 13 Dec 2026, not run) |
| planar-capping | `curva-kernel/src/assemble.rs` (`Body::capped`) | Cap | `stitch` closes the shell but leaves no solid region inside it (tangency-labs/solidcore#3266); Curva fills and sews with `face-assembly` | `e6d6c60` (read 13 Dec 2026, not run) |
| mesh-area-centroid | `curva-commands/src/commands/support.rs` (`area_centroid`) | AreaCentroid of solids | `mass_properties` gives a solid's volume centroid, not its area centroid | `e6d6c60` (read 13 Dec 2026, not run) |
| hatch-patterns | `curva-document/src/hatch.rs` (`pattern_pieces`) | Hatch | none: `cell_grid` fills a field with closed cells, not lines; `prism::profile::Loop2::holds` tests one point. No Rust crate reads `.pat` files | `e6d6c60` (read 13 Dec 2026, not run) |
| hidden-lines | `curva-kernel/src/hidden.rs` (`hidden_lines`) | Make2D, printed technical views | Visibility is solidcore's (`topology::brep::p2::ray_fire`, `curva-kernel/src/rays.rs`); edges are the engine's exact curves. Curva's own: splitting where projected lines cross, joining and cleaning the pieces, exact silhouettes of cylinders and spheres (trimmed by the engine's point classification), and tessellation silhouettes for other curved faces (`intersect::surface_silhouette` needs the B-rep cache plumbing first). No hidden-line removal in solidcore | `e6d6c60` (read 13 Dec 2026, not run) |

## Partly covered at `e6d6c60` (read, not run): candidates after 0.1.8

These are not switched for 0.1.8. Each needs its operation's tests run on solidcore's function before
a switch. Functions are in `solidcore-ops` unless marked otherwise.

- **spline-toolkit:** `curve_knots::insert_knot`, `remove_knot`, `set_degree`, `curve::extend_curve`
  and `curve_fit::rebuild` cover parts on record curves. Missing: reparameterizing, uniform knots,
  weights and end derivatives; `rebuild` refuses rational and closed periodic splines.
- **surface-blending:** `blend_surface::blend_edges` and `fillet_sheets`. Missing: a G0 blend between
  straight edges reads back as status 1007 (the table's reason), and the rest of BlendSrf's options.
- **surface-matching:** `surface_cvs::match_edge` (G0 to G3 seam matching, refused when the seam would
  be worse). Missing: the table's refusal of rational surfaces and flat faces, not re-tested at
  `e6d6c60`.
- **curves-on-surfaces:** `curve::offset_on_surface` (new: geodesic offset of a curve on a sheet's
  surface, with a measured tolerance), `sweep::drop_curves`, `FaceSurface`. Missing: Pull across a
  polysurface, and InterpCrvOnSrf's fitting.
- **silhouettes:** `solidcore-hlr` crate, `hlr/silhouette.rs` (new: exact silhouettes of planes,
  cylinders, cones, spheres and tori). Missing: freeform spline and revolution faces, which solidcore
  reports as unsupported; Curva keeps its tessellation silhouettes for them.
- **surface-fillets:** `blend_surface::fillet_sheets` rounds only sheets that meet along an edge.
  Missing: sheets that cross or stand apart, as FilletSrf takes them.
- **face-assembly:** `stitch::stitch` sews one body. Missing: merging several bodies' records into
  one. Not re-read at `e6d6c60`; stitch itself confirmed present.
- **cone-to-point:** `sweep::loft_to_point` (new: takes one closed loop of lines, arcs and splines),
  `loft_to_point_tangent`. Missing: open curves, which ExtrudeCrvToPoint also takes.
- **curve-simplifying:** `curve_fit::rebuild` (new: refit at a given degree and span count, keeping end
  directions per the 0.1.7 note). Missing: whether it matches SimplifyCrv (lines and arcs back from
  splines); needs its tests.
- **planar-capping:** `stitch` closes a cavity (per the 0.1.7 note, tangency-labs/solidcore#3266).
  Missing: whether it leaves the solid region inside. Not re-read at `e6d6c60`.
- **hidden-lines:** `solidcore-hlr` crate (new: exact hidden lines for analytic faces, freeform faces
  listed as unsupported and their hidden status reported as uncertain). Missing: freeform faces, and
  Curva's own cut-up and tessellation silhouettes for them.

Checked at `e6d6c60` by reading solidcore's doc comments or signatures: spline-toolkit, surface-blending,
surface-matching, curves-on-surfaces, silhouettes, surface-fillets, cone-to-point, curve-simplifying,
hidden-lines, space-deformation, mesh-area-centroid, and hatch-patterns (by grep only). Rows not
checked again carry their earlier verdict: face-assembly and planar-capping in this list are "partly"
from the 0.1.7 note.

## Moved to solidcore at the 0.4.2 check (`377457d`)

- BlendCrv: solidcore `curve::blend_curve` replaced Curva's quintic blend.
- Extend `Line` and `Smooth`: solidcore `curve::extend_curve` replaced Curva's.
- ChangeDegree (raising, and lowering within 0.01): solidcore `curve_knots::set_degree`.
- Taking faces out (ExtractSrf): solidcore `trim::remove_faces` replaced Curva's record subset.

## Moved to solidcore at the second 0.4.2 check (`9342f32`)

- Sweep2: solidcore `sweep::birail::sweep_two_rails` (scaled to span the rails, certified within
  0.001) replaced Curva's stations and skin. Curva only turns the rails to run from the profile.
- Looked at and kept: BlendSrf, MatchSrf, FilletSrf and Pull have solidcore counterparts since
  `9342f32` that do not yet cover what Rhino's commands take; the rows above say why.

## Checked for 0.1.7 (`c6d5d7a`, 27 November 2026)

Curva stays on `9342f32` for 0.1.7. Curva's patched copy of `solidcore-ops` no longer builds against
`c6d5d7a`. It doesn't need to: upstream's `session` now runs each call on a kernel of its own, from a
pool, which is the fix decision 0037 waits for. So the copy can be deleted once Curva moves. The move
crosses 1145 upstream changes and needs every test and timing rerun, so it is planned as the first
work after 0.1.7, not squeezed in before it. At that move, these upstream parts could replace
Curva's:

- **cone-to-point:** `sweep::loft_to_point` now takes a closed loop of lines, arcs and splines
  (curved sections lofted to a point). Open curves, which ExtrudeCrvToPoint also takes, stay Curva's.
- **hidden-lines** and **silhouettes:** `hlr` removes hidden lines and gives the exact silhouettes of
  curved faces for a view (`hlr::silhouettes`).
- **hatch-patterns:** the kernel clips line families to a region (`prism::profile::line_family`),
  which could cut Curva's pattern lines. Reading `.pat` files stays Curva's.
- **planar-capping:** `stitch` now makes a cavity sewn from loose faces a void, so the part closes
  into a solid (#21540); whether that covers tangency-labs/solidcore#3266 needs Cap's tests on it.
- **curve-simplifying:** curves can be rebuilt to a tolerance keeping their end directions; whether
  that matches SimplifyCrv (lines and arcs back from splines) needs its tests.

No other row is covered yet: reparameterizing, uniform knots and weights on record curves, isocurves,
shrinking trims, unrolling, rail revolve, fairing, matching curves and the rest are still Curva's.
