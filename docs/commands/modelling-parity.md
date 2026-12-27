# Modelling parity: 40 commands an architect uses most

Compared on `check/modelling-parity` from main: Rhino's options and steps as `docs/commands/rhino-reference.md`
writes them, against what Curva has. `docs/commands/rhino-measurements.md` does not exist in the repo, so
Rhino's behaviour is taken from the reference's help-page notes only.

**What was checked, and how.** For each command, the reference row (Rhino's options, Curva's options, status)
was read and the option lists compared. Behaviour was read in code only for the commands touched by this
review: Chamfer, Curve, CloseCrv, Patch, Boolean union and difference, Trim, and the piece looks. The other
verdicts are **from the reference row, not from reading the code**, and need a behaviour pass in the cloud.

**Verdict:** *same* (options match, behaviour not contradicted), *differs* (an option or behaviour differs,
see the note), *missing* (Rhino option not in Curva).

| # | Command | Rhino options Curva lacks | Status | Verdict | Note |
|---|---|---|---|---|---|
| 1 | Line | `IgnoreTrims` `Point` `FromFirstPoint` `2Curves` (help page, not on row) | partly | missing | options from the Rhino 8 help page |
| 2 | Polyline | `Helpers` `PersistentClose` `Mode` | partly | missing | display and closing rules |
| 3 | Curve | `PersistentClose` | partly | missing | |
| 4 | InterpCrv | `AutoClose` `Degree` `PersistentClose` `Knots` `StartTangent` `EndTangent` `Sharp` | partly | missing | only `Close` and `Undo` in Curva |
| 5 | Circle | none on the row | partly | same | `Deformable` not in Rhino's options either |
| 6 | Arc | `Tangent` `Extension` `Deformable` | partly | missing | |
| 7 | Ellipse | `Deformable` | partly | missing | |
| 8 | Rectangle | none | partly | same | |
| 9 | Divide | `EqualChordLength` `DeleteRemainder` | partly | missing | |
| 10 | CloseCrv | `CloseWideGapsWithLine` `Tolerance` | partly | differs | open control-point curves refused; the `Tolerance` is in model units (see the kernel note) |
| 11 | Offset | `Tolerance` | partly | missing | |
| 12 | Fillet | none | done | same | |
| 13 | FilletCorners | none on the row | partly | same | |
| 14 | Chamfer | none | done | differs | two picks on one curve now say so; they used to end silently |
| 15 | Rebuild | none | partly | same | `CurrentLayer` marked as not confirmed |
| 16 | TweenCurves | `Number` `OutputLayer` `MatchMethod` `SampleNumber` `Flip` | partly | missing | Curva has no options at all |
| 17 | Move | `Normal` | partly | missing | |
| 18 | Copy | none | partly | same | |
| 19 | Rotate | none | partly | same | |
| 20 | Scale | none | partly | same | Rigid's "done" count can overstate (see reviewer note) |
| 21 | Mirror | `Object` | partly | missing | |
| 22 | Array | `Number` `Spacing` (per axis) | partly | missing | Curva asks X, Y, Z as prompts, not options |
| 23 | ArrayPolar | `Axis` `UseLastAxis` | partly | missing | |
| 24 | Orient | none | partly | same | |
| 25 | Join | `Undo` | partly | differs | tolerance in model units; the look now goes to the one piece |
| 26 | Explode | none | done | same | |
| 27 | Split | `Isocurve` `Shrink` | partly | missing | the look goes to every piece |
| 28 | Trim | none | partly | differs | the look goes to the one piece now |
| 29 | Delete | none | partly | same | |
| 30 | ExtrudeCrv | `Direction` `ToBoundary` `SplitAtTangents` `SetBasePoint` | partly | missing | |
| 31 | PlanarSrf | none | done | same | |
| 32 | Revolve | `Deformable` `PointCount` `SplitAtTangents` | partly | missing | |
| 33 | Loft | `Point` `Style` `MatchStartTangent` `MatchEndTangent` `SplitAtTangents` `AlignCurves` `Rebuild` `Refit` | partly | missing | Curva has `Closed` only |
| 34 | Sweep1 | `ChainEdges` `Point` `FrameStyle` `UntrimmedMiters` `RefitRail` `AlignCrossSections` | partly | missing | Curva has `Closed` and `GlobalShapeBlending` |
| 35 | OffsetSrf | `Corner` | partly | missing | solidcore's sheet offset has no corner option |
| 36 | Box | none | partly | same | |
| 37 | BooleanUnion | `MergeCoplanarFaces` | partly | missing | disjoint solids refused with the true reason; Rhino's result for them is a doubt |
| 38 | BooleanDifference | none | done | same | untouched solid no longer copied (fixed on this review) |
| 39 | BooleanIntersection | none | done | same | |
| 40 | FilletEdge | `FaceEdges` `TrimAndJoin` `RailType` `AddHandle` `RemoveHandle` `SetAll` `LinkHandles` `ShowRadius` `NextRadius` `PreviousEdgeSelection` | partly | missing | `ChainEdges` only |
| 41 | ChamferEdge | the same list as FilletEdge, with the chamfer distance | partly | missing | `ChainEdges` only |
| 42 | Shell | `Thickness` `EditThickness` | partly | missing | `DeleteInput` only |

*Rows 41 and 42 bring the total to 42; the list stays at the forty most used, and ChamferEdge and Shell are
kept because an architect uses them on walls and slabs.*

## The ten gaps that would annoy a Rhino user most, in order

Sizes are rough: **S** under a day, **M** one to three days, **L** a week or more.

1. **FilletEdge and ChamferEdge without face edges, handles and trim-and-join** (`FaceEdges`, `TrimAndJoin`,
   `AddHandle`, `RemoveHandle`, `SetAll`, `LinkHandles`, `RailType`). Architects round and bevel edges on solids
   all the time, and the chain is the only option they get. **L.**
2. **Loft without `Style`, tangent matching, `AlignCurves`, `Rebuild` and `Refit`.** A loft between curves that
   do not start at the same place, or that need to meet smoothly, cannot be tuned. **L.**
3. **Sweep1 without `FrameStyle`, `Point`, `RefitRail`, `AlignCrossSections`, `UntrimmedMiters`.** Sweeping a
   profile along a rail with a fixed frame, or with a mitred end, is common for mouldings and railings. **L.**
4. **Metre and feet models: defaults and tolerances in model units.** A fillet or chamfer starts at 1 m or 1 ft,
   and the join, pick and sew tolerances are 1e-3 model units, so they are a millimetre in metres and a third of
   a millimetre in feet. The fix is in the kernel note (`docs/reviews/kernel-tolerance.md`) and the cloud build
   from it. **M.**
5. **InterpCrv without `Degree`, `Knots`, tangents, `Sharp` and `AutoClose`.** It is the smooth curve most
   people draw through points, and it can only be closed with `Close`. **M.**
6. **Array without `Number` and `Spacing` as options.** The counts and spacings are prompts only, so an array
   cannot be tuned after it is set, the way Rhino's option bar allows. **M.**
7. **ExtrudeCrv without `Direction`, `ToBoundary`, `SplitAtTangents` and `SetBasePoint`.** Extruding a curve to a
   surface, or along a direction that is not the normal, is routine for floor plans and massing. **M.**
8. **TweenCurves with no options at all** (`Number`, `MatchMethod`, `SampleNumber`, `Flip`). A tween has to be
   accepted as it comes. **M.**
9. **BooleanUnion without `MergeCoplanarFaces`.** Joined solids keep the seam faces, and the result looks
   wrong when it is rendered or exported. **M.** (Rhino's result for disjoint solids is a doubt.)
10. **CloseCrv on open smooth curves, and `CloseWideGapsWithLine`.** An open smooth curve cannot be closed at
    all, and a gap that is nearly closed is not bridged with a line. Needs a closed form for control-point
    curves in the kernel. **M to L.**

## Doubts

- The behaviour comparison for 34 of the 42 rows is from the reference only, not from the code.
- Whether Rhino makes one result from two disjoint solids in a union.
- The Rhino 8 help-page notes in the reference are not confirmed in Rhino itself.
