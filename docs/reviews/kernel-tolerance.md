# Kernel tolerances in model units

The kernel and the commands compare distances in **model units**, but several constants are written
"in millimetres", and a fixed value is a different length in each unit: `1e-3` is 1 µm in a millimetre
model, 1 mm in a metre model and 0.3 mm in a feet model.

The one conversion is `Unit::model_length(mm)` (curva-document `state.rs`, commit 3a6fec575): `mm / unit.millimetres()`.
A millimetre model keeps every value below as it is. The kernel takes the value as a parameter from the
document, so the kernel never reads the unit itself.

Plan for each place: pass the tolerance in model units (`doc.state().unit.model_length(MM)`), and in the
kernel take it as a parameter rather than a `const`.

## Kernel (take a parameter)

| File:line | Constant (mm) | Use |
|---|---|---|
| `crates/curva-kernel/src/join.rs:7` | `JOIN_TOLERANCE = 1e-3` | definition; the join family uses it |
| `crates/curva-kernel/src/join.rs:24` | JOIN_TOLERANCE | `JoinPiece::of`, curve ends that already meet |
| `crates/curva-kernel/src/join.rs:73` | JOIN_TOLERANCE | `chain_from`, meeting ends |
| `crates/curva-kernel/src/join.rs:103` | JOIN_TOLERANCE | `joined_straight`, closed test |
| `crates/curva-kernel/src/join.rs:154`, `:186` | (`join`, `join_all` signatures) | add the tolerance parameter; callers below |
| `crates/curva-kernel/src/area.rs:31` | JOIN_TOLERANCE | planarity of a loop |
| `crates/curva-kernel/src/curve.rs:379` | JOIN_TOLERANCE | a gap between pieces |
| `crates/curva-kernel/src/curve.rs:510` | JOIN_TOLERANCE | a closed path |
| `crates/curva-kernel/src/cut.rs:447`, `:451` | JOIN_TOLERANCE | closed curve test |
| `crates/curva-kernel/src/cut.rs:515` | `join(&[last, first])` | takes the tolerance once `join` does |
| `crates/curva-kernel/src/cut.rs:12-20` | SAMPLED_CROSSING_TOLERANCE (1e-2), SAME_POINT (1e-5) | documented in mm; check the lines, not verified here |
| `crates/curva-kernel/src/grips.rs:18` | JOIN_TOLERANCE | a closed grip path |
| `crates/curva-kernel/src/knots.rs:142`, `:150` | JOIN_TOLERANCE | a point on a knot |
| `crates/curva-kernel/src/assemble.rs:10` | `SEW_TOLERANCE = 1e-3` | definition, used by the sew stitch at `:113` |
| `crates/curva-kernel/src/engine_ops.rs:257`, `:297`, `:340`, `:362` | SEW_TOLERANCE | split, clear and sew calls into solidcore |
| `crates/curva-kernel/src/lib.rs` (`pub use assemble::SEW_TOLERANCE`) | | keep the re-export; the commands get it from the document |
| `join_all` callers: `assemble.rs:206`, `body_edges.rs:241`, `body_edges.rs:347`, `engine_ops.rs:279`, `:304`, `:369`, `:377`, `:379`, `hidden.rs:702` | | pass the tolerance through |

## Commands (take it from the document)

| File:line | Constant | Use |
|---|---|---|
| `crates/curva-commands/src/recipe/mod.rs:36` | `ON_CURVE = 1e-3` | the pick reach used by about 15 commands (`curve_at`) |
| `crates/curva-commands/src/commands/analyze/dir.rs:12`, `:180` | local ON_CURVE | a point on a curve |
| `crates/curva-commands/src/commands/edit/array_crv.rs:18`, `:75`, `:233` | local ON_CURVE | the path gap and the pick reach. Reviewer example: a click 0.05 mm off the line is refused in a millimetre model |
| `crates/curva-commands/src/commands/nurbs/points/insert_knot.rs:10`, `:27` | local ON_CURVE | `editable_curve_at` |
| `crates/curva-commands/src/commands/nurbs/points/remove_knot.rs:10`, `:27` | local ON_CURVE | same |
| `crates/curva-commands/src/commands/nurbs/curves/simplify_crv.rs:107` | `tolerance = 1e-3` | a fixed model-unit value, used at `:47`, `:56`, `:76`, `:82`. In a mm model it is 1e-3 mm, in metres 1 mm |
| `crates/curva-commands/src/commands/edit/join_bodies.rs:82` | `SEW_TOLERANCE` | the near test for joining bodies |
| `crates/curva-commands/src/commands/nurbs/curves/chamfer.rs`, `fillet.rs`, `trim.rs`, `extend.rs`, `blend_crv.rs`, `match_curve.rs`, `line.rs`, `primitives.rs`, `pyramid.rs`, `cplane.rs`, `run.rs:631` | `ON_CURVE` | they all use the shared constant; change it once in `recipe/mod.rs` |

## Where the fixed millimetre value is right

- None of the above is right as a model-unit value. The reviewers found none that should stay fixed.
- The tolerances that compare **ratios or angles** (`1e-9`, `1e-12`, `1e-18`) are unit-free and stay as they are.
- Defaults that are lengths (`OptionDef::distance(…, 1.0, …)`, fillet and chamfer radius defaults at
  `fillet.rs:67`, `chamfer.rs:22`, `fillet_corners.rs:13`) are a different question: they are starting values
  in model units, not tolerances. Decide with the coordinator whether they should be millimetres.

## Notes

- Changing `ON_CURVE` to `model_length(1e-3)` changes nothing in a millimetre model, and in a metre model
  it changes the pick reach from 1 mm to 1 µm, which is the intended fix.
- The new kernel parameter must be passed in every place it is used, so the cloud build is the check:
  a missed call site will not compile.
