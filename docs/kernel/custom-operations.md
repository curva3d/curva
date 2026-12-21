# Custom kernel operations

Geometry Curva does itself because solidcore cannot do it yet (spec `docs/specs/engine-gaps.md`,
decision 0019). Each row has a `// CUSTOM KERNEL OPERATION: <name>` mark on the code that does it; a
test (`custom_operations_match_their_list`) fails if a mark has no row or a row no mark.

**Before every release** (`docs/releasing.md`): move solidcore to its latest revision on a branch,
and for each row check whether solidcore now covers the operation fully (the operation's tests pass
on solidcore's). Where it does, switch to solidcore's, delete Curva's code and the row, and say so in
the release notes. Then update "Checked at".

**Status for 0.1.8 (13 Dec 2026):** every row's "Checked at" column was read against solidcore
`e6d6c60` (its `HEAD` on GitHub on 13 Dec 2026, merge of #31628). **Read, not run:** each row was
checked by reading the function's signature or doc comment in solidcore's source, or, for six rows
marked "searched", by a search for the operation's name. Nothing was built or tested against
`e6d6c60`. The revisions the tests last ran on are different: #1129 (the pin move to `57878b9`) and
main (`9342f32`). No row is fully covered, so no operation is switched for 0.1.8: 15 rows are partly
covered and 10 are not. The pin stays at `9342f32` in 0.1.8: `57878b9` fails
`an_open_cone_comes_out_as_rhinos` (14 vs 16 creases) and its open step was slower (#1146).

**Status for 0.1.9 (20 Dec 2026):** the test stream read 19 rows again against solidcore `bc5d368` (20 Dec 2026). **Read, not run.** The six "searched" rows keep their 13 Dec search at `e6d6c60`. No row is fully covered, so no operation is switched for 0.1.9. Partial candidates for later: SimplifyCrv, uniform knots, space deformation.

**Status for 0.1.10 (21 Dec 2026):** the release read all 25 rows again against solidcore `4f54d68` (21 Dec 2026), by reading source and doc comments only. **Read, not run.** No row is fully covered, so no operation is switched for 0.1.10. Partial candidates for later: space deformation (solidcore's `deform_brep` takes a space map, but only a surface-to-surface map ships), curve matching (`blend_curve`, untested), SimplifyCrv (`rebuild_within`, rational and periodic refused).

| Operation | Code | Used by | solidcore today | Checked at |
|---|---|---|---|---|
| spline-toolkit | `curva-kernel/src/spline.rs` | Match, Weight, Reparameterize, MakeUniform, SimplifyCrv, HandleCurve, Conic, Hyperbola, the arc extension | `curve_knots::insert_knot`, `remove_knot`, `set_degree` and `curve::extend_curve` cover parts on record curves; `curve_fit::rebuild` refits a clamped spline (not rational or periodic); reparameterizing, uniform knots, weights, reversing and end derivatives are not there (`9342f32` adds an arc about a centre, proportional extension and proportional CV stretching, still not these) | `4f54d68` (read 21 Dec 2026, not run) |
| surface-toolkit | `curva-kernel/src/surface.rs` (`NurbsSurface`) | BlendSrf, MatchSrf, ShrinkTrimmedSrf, ExtractIsocurve, the deformations | `surface::sheet` is `pub(crate)` in `solidcore-ops` (`surface.rs:190`), so still private; `face_surface::FaceSurface` evaluates faces, which Curva uses where it can | `4f54d68` (read 21 Dec 2026, not run) |
| isocurves | `curva-kernel/src/surface_ops.rs` (`Body::isocurve_through`) | ExtractIsocurve | `extract_iso_curve` (`solidcore-kernel`, `surface/surface/p11.rs`) gives the 3D curve of a UV iso line; finding the iso line from a picked point (`FaceSurface`) is Curva's | `4f54d68` (read 21 Dec 2026, not run) |
| shrink-trimmed | `curva-kernel/src/surface_ops.rs` (`Body::shrunk`) | ShrinkTrimmedSrf | `shrink_geometry` (`solidcore-kernel`, `topology/brep/p4.rs`) shrinks each face's domain to its trim curves and trims surfaces to faces; it can refuse with `Unported` | `4f54d68` (read 21 Dec 2026, not run) |
| surface-blending | `curva-kernel/src/surface_ops.rs` (`Body::blend_to`) | BlendSrf | `blend_surface::blend_edges` (G0 to G3, crown) since `9342f32`, but its G0 blend between straight edges is a plane whose record does not read back (status 1007), so a model holding it would not reopen | `4f54d68` (read 21 Dec 2026, not run) |
| surface-matching | `curva-kernel/src/surface_ops.rs` (`Body::matched_to`) | MatchSrf | `surface_cvs::match_edge` (G0 to G3 seam matching) since `9342f32`, but the table's note says it refuses rational surfaces (cylinders, revolved surfaces) and flat faces, which MatchSrf takes; that refusal was not re-tested at `e6d6c60` | `4f54d68` (read 21 Dec 2026, not run) |
| space-deformation | `curva-kernel/src/surface_ops.rs` (`Body::deformed`, `Curve::deformed`) | Twist, Bend, Taper, Flow, CageEdit | `surface_cvs::move_net` moves one untrimmed surface's points; deforming whole trimmed bodies is Curva's | `4f54d68` (read 21 Dec 2026, not run) |
| curves-on-surfaces | `curva-kernel/src/surface_ops.rs` (`Body::pulled`, `curve_on_face`, `offset_on_surface`) | Pull, InterpCrvOnSrf, OffsetCrvOnSrf | `curve::offset_on_surface` offsets a curve on a sheet's surface along geodesics, with a measured tolerance; `sweep::drop_curves` drops curves onto one face's surface with its trims ignored; `FaceSurface` evaluates and finds nearest points; Pull across a polysurface and InterpCrvOnSrf's fitting are Curva's | `4f54d68` (read 21 Dec 2026, not run) |
| silhouettes | `curva-kernel/src/surface_ops2.rs` (`Body::silhouette`) | Silhouette | `solidcore-hlr` (`hlr/silhouette.rs`) gives exact silhouettes of planes, cylinders, cones, spheres and tori for placed bodies; freeform spline and revolution faces are reported unsupported, so Curva reads its display mesh for those | `4f54d68` (read 21 Dec 2026, not run) |
| unrolling | `curva-kernel/src/surface_ops2.rs` (`Body::unrolled`) | UnrollSrf | `solidcore-develop` lays a developable surface flat with length- and angle-keeping maps (`develop`, `develop/edge.rs`); non-developable surfaces, and UnrollSrf's output, are Curva's | `4f54d68` (read 21 Dec 2026, not run) |
| face-extrusion | `curva-kernel/src/surface_ops2.rs` (`Body::face_extruded`) | ExtrudeFace | none found by name search (its only hit is a test name); `offset_faces` moves faces; extruding one face's outline and joining it is Curva's (with the engine's extrusion and boolean) | `4f54d68` (searched 21 Dec 2026, not run) |
| surface-fillets | `curva-kernel/src/surface_ops2.rs` (`Body::filleted_with`) | FilletSrf, ChamferSrf | `offset_sheet` and `split_faces` (engine) find the spine; the sections and skin are Curva's; `blend_surface::fillet_sheets` (since `9342f32`) rounds only sheets that meet along an edge, not ones that cross or stand apart as FilletSrf takes them | `4f54d68` (read 21 Dec 2026, not run) |
| face-assembly | `curva-kernel/src/assemble.rs` (`Body::assembled`) | ExtrudeSrf, the gumball's extrusion, RailRevolve's seam | `stitch::sew` gathers copies of several bodies into one and sews them, leaving the edges still open; what Curva's `assembled` does beyond that is Curva's | `4f54d68` (read 21 Dec 2026, not run) |
| straight-extrusion | `curva-kernel/src/assemble.rs` (`Body::extruded_straight`) | ExtrudeSrf, the gumball | none found by name search; `thicken` and `offset_sheet` push along the normal, not along a direction; `sweep::create_taper_extrude_along` is a taper | `4f54d68` (searched 21 Dec 2026, not run) |
| cone-to-point | `curva-kernel/src/making2.rs` (`Body::extruded_to_point`) | ExtrudeCrvToPoint for smooth curves | `sweep::loft_to_point` takes one closed loop of lines, arcs and splines (`sweep.rs:3032`); `loft_to_point_tangent` too; open curves, which ExtrudeCrvToPoint also takes, are not | `4f54d68` (read 21 Dec 2026, not run) |
| rail-revolve | `curva-kernel/src/making2.rs` (`Body::rail_revolved`) | RailRevolve | none found by name search | `4f54d68` (searched 21 Dec 2026, not run) |
| arc-extension | `curva-commands/src/commands/curves/extend.rs` (`extended`) | Extend with `Arc` | `curve::extend_curve` does linear, natural and proportional extensions only (its doc comment, `solidcore-ops/src/curve.rs:600`) | `4f54d68` (read 21 Dec 2026, not run) |
| curve-fairing | `curva-commands/src/commands/curves/fair.rs` (`Fair`) | Fair | none found by name search; `fair_blend_curve_derivatives` is for blend curves | `4f54d68` (searched 21 Dec 2026, not run) |
| curve-boolean-regions | `curva-commands/src/commands/curves/curve_boolean.rs` (`regions`) | CurveBoolean, Hatch with `Boundary` | `boolean::boolean2d` combines planar sheets; picking regions by clicks is Curva's | `4f54d68` (read 21 Dec 2026, not run) |
| curve-matching | `curva-commands/src/commands/curves/match_curve.rs` (`matched_end`) | Match | none found by name search | `4f54d68` (searched 21 Dec 2026, not run) |
| curve-simplifying | `curva-commands/src/commands/curves/simplify_crv.rs` (`simpler`) | SimplifyCrv | `curve_fit::rebuild` refits a curve at a given degree and span count, keeping end directions (per the 0.1.7 note); whether that matches SimplifyCrv (lines and arcs back from splines) needs its tests | `4f54d68` (read 21 Dec 2026, not run) |
| planar-capping | `curva-kernel/src/assemble.rs` (`Body::capped`) | Cap | `stitch::stitch` returns whether the result closed into a solid; its doc comment does not describe filling a planar cap, and tangency-labs/solidcore#3266 (cited in the 0.1.7 note) is about the missing solid region; Curva fills and sews with `face-assembly` | `4f54d68` (read 21 Dec 2026, not run) |
| mesh-area-centroid | `curva-commands/src/commands/support.rs` (`area_centroid`) | AreaCentroid of solids | `mass_properties` gives a solid's volume centroid; `face_centroid` (`solidcore-kernel`, `mass/integrator/properties.rs`) gives one face's area and centroid; a body's area centroid from several faces is Curva's | `4f54d68` (read 21 Dec 2026, not run) |
| hatch-patterns | `curva-document/src/hatch.rs` (`pattern_pieces`) | Hatch | none found by name search: `line_family` (cited in the 0.1.7 note) is not found at `e6d6c60`, its only hit being a test name; `cell_grid` fills a field with closed cells, not lines; `prism::profile::Loop2::holds` tests one point. No Rust crate reads `.pat` files | `4f54d68` (searched 21 Dec 2026, not run) |
| hidden-lines | `curva-kernel/src/hidden.rs` (`hidden_lines`) | Make2D, printed technical views | `solidcore-hlr` gives exact hidden lines for planes, cylinders, cones, spheres and tori, with freeform faces reported as unsupported; visibility is solidcore's (`topology::brep::p2::ray_fire`, `curva-kernel/src/rays.rs`). Curva's own: splitting where projected lines cross, joining and cleaning the pieces, and silhouettes and tessellation for freeform faces | `4f54d68` (read 21 Dec 2026, not run) |

## Partly covered at `e6d6c60` (read, not run): candidates after 0.1.8

These are not switched for 0.1.8. Each needs its operation's tests run on solidcore's function before
a switch. Functions are in `solidcore-ops` unless marked otherwise. "Missing" says what Curva keeps.

- **spline-toolkit:** `curve_knots::insert_knot`, `remove_knot`, `set_degree`, `curve::extend_curve`,
  `curve_fit::rebuild`. Missing: reparameterizing, uniform knots, weights and end derivatives;
  `rebuild` refuses rational and closed periodic splines.
- **isocurves:** `extract_iso_curve` (`solidcore-kernel`). Missing: choosing the iso line from a picked
  point (`FaceSurface`'s job, engine side). It returns `None` for a UV curve that is not an iso line.
- **shrink-trimmed:** `shrink_geometry` (`solidcore-kernel`). Missing: the cases it refuses with
  `Unported`, and whatever ShrinkTrimmedSrf takes beyond a B-rep's own trims.
- **surface-blending:** `blend_surface::blend_edges` and `fillet_sheets`. Missing: a G0 blend between
  straight edges reads back as status 1007 (the table's reason), and the rest of BlendSrf's options.
- **surface-matching:** `surface_cvs::match_edge`. Missing: rational surfaces and flat faces, per the
  table's note; not re-tested at `e6d6c60`.
- **curves-on-surfaces:** `curve::offset_on_surface` (new), `sweep::drop_curves`, `FaceSurface`.
  Missing: Pull across a polysurface, and InterpCrvOnSrf's fitting.
- **silhouettes:** `solidcore-hlr` (`hlr/silhouette.rs`). Missing: freeform spline and revolution faces,
  which solidcore reports as unsupported; Curva keeps its tessellation silhouettes for them.
- **unrolling:** `solidcore-develop` (`develop`, `develop/edge.rs`). Missing: non-developable surfaces,
  and UnrollSrf's output form.
- **surface-fillets:** `blend_surface::fillet_sheets`. Missing: sheets that cross or stand apart, as
  FilletSrf takes them.
- **face-assembly:** `stitch::sew`. Missing: what Curva's `assembled` does beyond gathering and sewing.
- **cone-to-point:** `sweep::loft_to_point` and `loft_to_point_tangent`. Missing: open curves, which
  ExtrudeCrvToPoint also takes.
- **curve-simplifying:** `curve_fit::rebuild`. Missing: whether it matches SimplifyCrv (lines and arcs
  back from splines); needs its tests.
- **planar-capping:** `stitch::stitch` (closed-solid flag). Missing: filling a planar cap; the doc
  comment does not describe it.
- **mesh-area-centroid:** `face_centroid` (per face). Missing: a body's area centroid from several faces.
- **hidden-lines:** `solidcore-hlr`. Missing: freeform faces, and Curva's own cut-up and silhouettes.

Verdict counts at `e6d6c60`: 15 partly, 10 no (surface-toolkit, space-deformation, straight-extrusion,
face-extrusion, rail-revolve, arc-extension, curve-fairing, curve-boolean-regions, curve-matching,
hatch-patterns). Of the 25 rows, 19 were read by signature or doc comment and six (face-extrusion,
straight-extrusion, rail-revolve, curve-fairing, curve-matching, hatch-patterns) were searched by name
only, so their "no" means no function of that name was found.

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
