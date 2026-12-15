# Rhino reference for Curva's commands

The reference every command is checked against (spec `docs/specs/command-framework.md` §5): for each command,
Rhino's steps in order, Rhino's options, which of them Curva has, and its status.

**How to read and keep it:**
- One row per command. Options are written in backticks, exactly as Rhino names them.
- **Status** is `done` (on the framework, with every Rhino step and option), `partly`, or `missing` (not in
  Curva yet).
- A test (`the_rhino_reference_matches_the_commands` in `crates/curva-commands/src/commands/mod.rs`) reads this
  table:
  - every Curva command must have a row
  - for every command written on the framework, each option under **In Curva** must exist, and every option it
    has must be listed there
  - a `done` row must have every option under **Rhino's options**, and only commands on the framework can be
    `done`

  Change the table and the code together.
- Rhino's behaviour is the source, never Curva's code. These rows were written on 12 November 2026 from the
  Rhino 8 help pages (`docs.mcneel.com/rhino/8/help/en-us/commands/`). Where a page could not be read, the row
  says so, and should be completed from Rhino itself.
- Options that only matter for objects Curva does not have yet (SubD, meshes, extrusion objects, blocks) are
  left out.

## Curves

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Line | Start of line; End of line (typed distance, angle, or both) | `BothSides` `Normal` `Angled` `Vertical` `FourPoint` `Bisector` `Perpendicular` `Tangent` `Extension` | `BothSides` `Vertical` `Angled` `Bisector` `FourPoint` `Normal` `Perpendicular` `Tangent` | partly |
| Polyline | Start; next points; Enter ends | `Close` `Helpers` `Length` `Mode` `Direction` `ThroughPoint` `Center` `PersistentClose` `Undo` | `Close` `Undo` | partly |
| Curve | Start; next control points; Enter ends | `AutoClose` `Degree` `PersistentClose` `Close` `Sharp` `Undo` | `Degree` `Close` `Undo` | partly |
| InterpCrv | Start; next points; Enter ends (on Rhino's Curve page) | `AutoClose` `Degree` `PersistentClose` `Knots` `StartTangent` `EndTangent` `Close` `Sharp` `Undo` | `Close` `Undo` | partly |
| Circle | Center; radius, typed or picked | `Deformable` `2Point` `3Point` `Radius` `Diameter` `AroundCurve` `FitPoints` `Tangent` `Vertical` `Orientation` `Circumference` `Area` | `2Point` `3Point` `Diameter` | partly |
| Arc | Center; start (radius); end point or angle (`Length`). With `StartPoint`: start, end, point on arc | `Center` `Tilted` `Length` `Midpoint` `Deformable` `StartPoint` `Direction` `ThroughPoint` `Tangent` `Extension` | `StartPoint` | partly |
| Ellipse | Center; end of first axis; end of second axis | `Deformable` `Vertical` `Corner` `Diameter` `FromFoci` `MarkFoci` `AroundCurve` | `Diameter` `Corner` | partly |
| Rectangle | Two opposite corners | `3Point` `EdgeMidpoint` `Vertical` `Center` `AroundCurve` `Rounded` | `Center` `3Point` `Rounded` | partly |
| Point | Pick a location | none | none | done |
| Divide | Select curves; number of segments, or `Length` / `EqualChordLength` and a number | `Length` `EqualChordLength` `Split` `DeleteRemainder` `MarkEnds` `GroupOutput` | `Length` `Split` | partly |
| CloseCrv | Select open curves; Enter | `CloseWideGapsWithLine` `Tolerance` | none | partly |
| TweenCurves | First curve; second curve; click an end to flip | `Number` `OutputLayer` `MatchMethod` `SampleNumber` `Flip` | none | partly |
| Offset | Select a curve; click the side | `Distance` `Loose` `Corner` `Trim` `ThroughPoint` `Tolerance` `BothSides` `InCPlane` `Cap` `OutputLayer` | `Distance` `Loose` `Corner` `Trim` `ThroughPoint` `BothSides` `Cap` `OutputLayer` | partly |
| Fillet | First curve near its end; second curve near its end | `Radius` `Join` `Trim` `ExtendArcsBy` `ExtendOtherCurvesBy` `Dynamic` | `Radius` `Join` `Trim` `ExtendArcsBy` `ExtendOtherCurvesBy` `Dynamic` | done |
| FilletCorners | Select polycurves; Enter; radius typed or by two points (on Rhino's Fillet page) | none | none | partly |
| Chamfer | First curve near its end; second curve near its end | `Distances` `Join` `Trim` `ExtendArcsBy` `ExtendOtherCurvesBy` | `Distances` `Join` `Trim` `ExtendArcsBy` `ExtendOtherCurvesBy` | done |
| Rebuild | Select curves; point count and degree (a dialog in Rhino; `-Rebuild` on the command line) | `PointCount` `Degree` `DeleteInput` `CurrentLayer` `PreserveEndTangents` | `Degree` `DeleteInput` `PreserveEndTangents` | partly |

## Transforms

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Move | Select objects; point to move from (Enter: bounding box centre); point to move to (a typed distance constrains) | `Normal` `Vertical` | `Vertical` | partly |
| Copy | Select objects; point to copy from (Enter: bounding box centre); points to copy to, once per copy; Enter ends | `Vertical` `InPlace` `FromLastPoint` `UseLastDistance` `UseLastDirection` | `Vertical` `InPlace` `FromLastPoint` `UseLastDistance` `UseLastDirection` (#849: the three as Rhino 8's help says; prompts to confirm on screen) | partly |
| Rotate | Select objects; centre (`UseLastCenter` once a rotation has finished); angle typed or two reference points (Rhino offers an angle to take with Enter, `<90>`: still to come) | `UseLastCenter` `Copy` | `UseLastCenter` `Copy` | partly |
| Rotate3D | Select objects; axis start; axis end; angle typed or two reference points (`Copy` is offered once the axis is given; with it, angle after angle until Enter: measured in Rhino 8) | `SurfaceNormal` `UseLastAxis` `Copy` | `Copy` `UseLastAxis` | partly |
| Scale | Select objects; base point (Enter: bounding box centre); factor typed or two reference points (Rhino offers a factor to take with Enter, `<1>`: still to come) | `Copy` `Rigid` | `Copy` `Rigid` | partly |
| Scale1D | Select objects; base point; factor and direction, or two reference points (0 flattens; with `Copy`, a copy for each direction point until Enter: measured in Rhino 8) | `Copy` `Rigid` `XAxis` `YAxis` `ZAxis` | none | partly |
| Scale2D | Select objects; base point; factor or two reference points, in the construction plane (with `Copy`, a copy for each factor until Enter: measured in Rhino 8) | `Copy` `Rigid` | none | partly |
| ScaleNU | Select objects; origin; X, Y, Z factors in turn (Enter is 1) | `Copy` `Rigid` `WorldCoordinates` | `Copy` | partly |
| Mirror | Select objects; start of mirror plane; end of mirror plane (`3Point`: three points of the plane) | `3Point` `Copy` `XAxis` `YAxis` `ZAxis` `Object` | `3Point` `Copy` `XAxis` `YAxis` `ZAxis` | partly |
| Array | Select objects; numbers in X, Y, Z; unit cell corners; height or Enter for the width | `Mode` `Number` `XNumber` `YNumber` `ZNumber` `Preview` `Spacing` `XSpacing` `YSpacing` `ZSpacing` | `Mode` | partly |
| ArrayPolar | Select objects; centre; number of items; angle to fill (on Rhino's Array page) | `Axis` `UseLastAxis` `Preview` `StepAngle` `Rotate` `ZOffset` | `StepAngle` `Rotate` `ZOffset` | partly |
| ArrayCrv | Select objects; path curve; number of items or spacing | `Basepoint` `Items` `Distance` `Orientation` | none | partly |
| Orient | Select objects; two reference points; two target points | `Copy` `Scale` | `Copy` `Scale` (No, 1D or 3D; Copy repeats until Enter) | partly |
| Orient3Pt | Select objects; three reference points; three target points | `Copy` `Scale` | `Copy` `Scale` (on or off; Copy repeats until Enter) | partly |
| SetPt | Select objects; X, Y, Z to set (a dialog in Rhino); pick a location | `Copy` (dialog: Set X, Set Y, Set Z, World or CPlane) | `SetX` `SetY` `SetZ` `Copy` (Copy repeats until Enter) | partly |
| ProjectToCPlane | Select objects; keep or delete the input | none | none | partly |

## Editing

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Join | Select objects one by one; Enter | `Undo` | none | partly |
| Explode | Select objects | none | none | done |
| Split | Objects to split; cutting objects; Enter | `Point` `Isocurve` `Shrink` | none | partly |
| Trim | Cutting objects; parts to trim away (Shift extends) | `ExtendCuttingLines` `ApparentIntersections` `Line` | none | partly |
| Delete | Select objects | none | none | partly |
| InsertKnot | Select a curve or surface; pick knot locations (on Rhino's InsertControlPoint page) | `Automatic` `Midpoints` `Symmetrical` `Undo` `Direction` `Toggle` | none | partly |
| RemoveKnot | Select a curve or surface; click knots; Enter (on Rhino's InsertControlPoint page) | `Direction` `Toggle` `Undo` | none | partly |
| RemoveControlPoint | Select a curve or surface; click control points; Enter | none | none | partly |
| Smooth | Select objects or points; Enter (settings in a dialog) | `SmoothX` `SmoothY` `SmoothZ` `FixBoundaries` `CoordinateSystem` `SmoothFactor` `Steps` | none | partly |
| Flip | Select objects | none | none | partly |
| Dir | Select objects; click to flip | `Flip` `FlipAll` (`UReverse` `VReverse` `SwapUV` for surfaces) | `Flip` | partly |
| BoundingBox | Select objects | `CoordinateSystem` `Cumulative` `Output` | none | partly |
| PointsOn | Select objects | none | none | partly |
| PointsOff | none | none | none | partly |
| History | Record history for the next commands | `Record` `Update` `Lock` `BrokenHistoryWarning` | none | partly |
| Rename | Not a Rhino command (Rhino names objects in Properties) | none | none | partly |
| Undo | none | none | none | partly |
| Redo | none | none | none | partly |

## Surfaces and solids

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| ExtrudeCrv | Select curves; distance, typed or by two points | `Direction` `BothSides` `Solid` `DeleteInput` `ToBoundary` `SplitAtTangents` `SetBasePoint` | `Solid` `BothSides` `DeleteInput` | partly |
| PlanarSrf | Select planar curves in one plane | none | none | done |
| Revolve | Select curves; axis start; axis end (Enter: construction plane Z); angles | `DeleteInput` `FullCircle` `AskForStartAngle` `Deformable` `PointCount` `SplitAtTangents` | `DeleteInput` `FullCircle` `AskForStartAngle` | partly |
| Loft | Select curves in order; adjust seams; Enter; loft options | `Point` `Style` `Closed` `MatchStartTangent` `MatchEndTangent` `SplitAtTangents` `AlignCurves` `Rebuild` `Refit` | none | partly |
| Sweep1 | Rail; cross sections in order; sweep options | `ChainEdges` `Point` `FrameStyle` `Closed` `GlobalShapeBlending` `UntrimmedMiters` `RefitRail` `AlignCrossSections` | none | partly |
| Pipe | Select a curve; start radius; end radius; more radii; Enter | `ChainEdges` `Multiple` `Diameter` `Thick` `Cap` `FitRail` `ShapeBlending` `WallThickness` | `Cap` `Thick` `Diameter` | partly |
| OffsetSrf | Select a surface or solid; distance | `Distance` `Corner` `ThroughPoint` `FlipAll` `Solid` `Loose` `Tolerance` `BothSides` `DeleteInput` | `Solid` `DeleteInput` | partly |
| Box | First corner of base; other corner or length; height, Enter uses the width | `Diagonal` `Cube` `3Point` `EdgeMidpoint` `Vertical` `Center` `BothSides` | `Center` `Diagonal` `Cube` `3Point` `Vertical` `BothSides` | partly |
| BooleanUnion | Select objects; Enter | `DeleteInput` `MergeCoplanarFaces` | `DeleteInput` | partly |
| BooleanDifference | Objects to subtract from; Enter; objects to subtract with; Enter | `DeleteInput` `DeleteCutters` | `DeleteInput` `DeleteCutters` | done |
| BooleanIntersection | First set; Enter; second set; Enter | `DeleteInput` | `DeleteInput` | done |
| FilletEdge | Select edges; edit radius handles; Enter | `ShowRadius` `NextRadius` `ChainEdges` `FaceEdges` `PreviousEdgeSelection` `TrimAndJoin` `RailType` `AddHandle` `RemoveHandle` `SetAll` `LinkHandles` | none | partly |
| ChamferEdge | Select edges; edit distance handles; Enter | `ShowChamferDistance` `NextChamferDistance` `ChainEdges` `FaceEdges` `PreviousEdgeSelection` `TrimAndJoin` `RailType` `AddHandle` `RemoveHandle` `SetAll` `LinkHandles` | none | partly |
| Shell | Select faces to remove; Enter (on Rhino's OffsetSrf page) | `Thickness` `DeleteInput` `EditThickness` | `DeleteInput` | partly |

## Selecting

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| SelAll | none | none | none | partly |
| SelNone | none | none | none | partly |
| SelCrv | none | none | none | partly |
| SelPt | none | none | none | partly |
| SelSrf | none | none | none | partly |
| SelPolysrf | none; typing `SelSolid` runs it, as in Rhino 8 (#851) | none | none | partly |
| SelClosedPolysrf | none: adds the closed polysurfaces (two faces or more), not a sphere (#851) | none | none | done |
| SelOpenPolysrf | none: adds the open polysurfaces (#851) | none | none | done |
| SelClosedSrf | none | none | none | partly |
| SelOpenSrf | none | none | none | partly |
| SelTrimmedSrf | none: adds the single surfaces that are trimmed (#851) | none | none | done |
| SelUntrimmedSrf | none: adds the single surfaces that are not, a sphere included (#851) | none | none | done |
| SelPlanarSrf | none: adds the single surfaces that are exactly flat (openNURBS's zero tolerance, whatever the model's), trimmed or not; polysurfaces are left out, flat ones too (#851) | none | none | done |
| SelShortCrv | Maximum length of curve to select (Enter: the last one, 0.001 at first); points and clipping planes are not curves (#851) | none | none | done |
| SelSmall | Maximum length of bounding box diagonal (Enter: the last one, 0.001 at first); a dot counts (#851) | `OmitPoints` | `OmitPoints` | done |
| SelPlanarCrv | none: adds the curves within the model's tolerance of one plane, lines included; points and clipping planes are not curves (#851) | none | none | done |
| SelSelfIntersectingCrv | none: adds the curves that cross themselves; a closed curve's seam is not a crossing (#851) | none | none | done |
| SelDim | none: adds dimensions (#851; Rhino measured with a linear one, Curva takes every kind) | none | none | done |
| SelText | none (#851) | none | none | done |
| SelLeader | none (#851) | none | none | done |
| SelHatch | none (#851) | none | none | done |
| SelDot | none (#851) | none | none | done |
| SelClippingPlane | none: adds the clipping planes, which the curve selections leave out (#851) | none | none | done |
| SelBlockInstance | none (#851) | none | none | done |
| SelName | Not read: Rhino's page redirected; complete from Rhino. Adds to the selection, as Rhino 8's `-SelName` did (#851) | to confirm | none | partly |
| SelLayer | Not read: Rhino's page redirected; complete from Rhino. Adds to the selection, as Rhino 8's `-SelLayer` did (#851) | to confirm | none | partly |
| SelDup | none: adds the copies in the model, not on layouts, leaving the first of each set; layers, colours and names do not matter; a curve reversed, or the same line as a polyline, is a copy, a closed curve starting at another point is not (#851) | none | none | done |
| SelDupAll | none: adds every copy in the model, the first of each set too (#851) | none | none | done |
| SelLinetype | Select objects with target linetype (a selection made beforehand answers it); `Linetype` asks "Linetype name" instead, whatever its case, without wildcards. Adds the curves, surfaces, polysurfaces, dimensions and leaders drawn with the same linetype, their layer's for those following it (#851) | `Linetype` | `Linetype` | done |
| SelObjectsWithHistory | none: adds the objects made with history, and live booleans' results; not the objects they follow (#851) | none | none | done |
| SelMesh | none: adds every mesh, closed or open, and not SubDs (#851) | none | none | partial |
| SelOpenMesh | none: adds the meshes that are not closed (#851) | none | none | partial |
| SelClosedMesh | none: adds the meshes that are closed (#851) | none | none | partial |
| SelSubD | none: adds every SubD (#851) | none | none | partial |
| SelID | Object ID to select: one id, then it ends; a hidden or locked object is not taken (#851). Curva's ids are whole numbers, Rhino's GUIDs | none | none | done |
| SelGroup | Group name to select (the dashed form; Rhino's own lists the groups): case counts, `*` stands for any run of characters and `?` for any one. Adds the members to the selection, leaving out hidden ones and locked ones, which Rhino 8 selected; an unknown name adds nothing and says nothing (#851) | none | none | done |
| SelChain | Select curve in chain: one curve. The selection made beforehand does not answer it and is kept, the chain added to it. Where several curves carry the chain on, Select connected curve. Press Enter when done: a curve picked there carries it on, Enter takes the curve made last, and it asks again at the next branch. A closed curve joins a chain at its seam, and nothing chains from one picked (#851) | `ChainContinuity`, `Direction`, `GapTolerance`, `AngleTolerance`; where the chain branches `Undo`, `Next`, `All` | `ChainContinuity`, `Direction`, `GapTolerance`, `AngleTolerance`, `Undo` | partly |
| SelWindow | Drag a window to select objects: a box dragged takes what is wholly inside it, whichever way it is dragged; or a corner typed or clicked, then Other corner. Adds to the selection | none | none | done |
| SelCrossing | Drag a window to select objects: a box dragged takes what is inside it or crossing it, whichever way it is dragged; or a corner typed or clicked, then Other corner. Adds to the selection | none | none | done |
| SelVisible | Drag a window to select objects. Press Enter to use entire view: Enter takes everything with a part in the view, and a box is a crossing box; or a corner typed or clicked, then Other corner. Adds to the selection | none | none | done |
| SelBoundary | Select closed curve to use as a selection boundary: one closed curve, as an open one cannot be picked. With one closed curve selected beforehand, Press Enter to use the currently selected curve, and Enter uses it; with anything else selected, Enter ends with the selection as it was. Adds what lies inside the boundary as the last-used viewport shows it; the boundary ends unselected, and a selection made beforehand is kept (#851) | `SelectionMode` (Window, Crossing), `Precise` | `SelectionMode` (Window, Crossing), `Precise` | done |
| SelLast | none; adds to the selection, as Rhino 8's did (#851) | none | none | partly |
| SelPrev | none | none | none | partly |
| SelFilter | Not read: Rhino's page refused; complete from Rhino | to confirm | none | partly |
| SelFilterToggle | none | none | none | partly |
| Invert | none | none | none | partly |
| Hide | Select objects | a name for the hidden set (`-Hide`) | none | partly |
| Show | none | a name of a hidden set | none | partly |
| ShowSelected | Select objects to show | none | none | done |
| Isolate | Select objects to keep | none | none | partly |

## Measuring

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Distance | First point; second point | `Units` | none | partly |
| Length | Select curves or edges | `Units` | none | partly |
| Area | Select objects | `Units` | none | partly |
| Volume | Select objects | `Units` | none | partly |

## Views and files

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Top | none | none | none | partly |
| Front | none | none | none | partly |
| Right | none | none | none | partly |
| Perspective | none | none | none | partly |
| 4View | none | none | none | partly |
| UndoView | none (Home or Alt+Z in Curva) | none | none | partly |
| RedoView | none (End or Alt+Shift+Z in Curva) | none | none | partly |
| CPlane | New origin, or an option | `All` `Curve` `Elevation` `Gumball` `Object` `Rotate` `Surface` `Through` `View` `World` `3Point` `Undo` `Redo` | `Curve` `Elevation` `Rotate` `Surface` `Through` `View` `World` `3Point` `Undo` `Redo` | partly |
| Zoom | Drag a window (the default), or an option | `Window` `All` `Extents` `Selected` `1to1` `Dynamic` `Factor` `In` `Out` `Target` | `All` `Extents` `Factor` `Selected` `In` `Out` `Target` | partly |
| Pan | Drag in a view, or an option for one step | `Down` `Left` `Right` `Up` `In` `Out` | `Down` `Left` `Right` `Up` `In` `Out` | partly |
| ZoomExtents | none | none | none | partly |
| ZoomSelected | none | none | none | partly |
| NamedView | A panel in Rhino: save, restore, delete views | `List` `Save` `Restore` `Delete` `Rename` `Import` `TabVisibility` `WidgetVisibility` | `List` `Save` `Restore` `Delete` `Rename` | partly |
| NamedCPlane | A panel in Rhino: save, restore, delete construction planes | `List` `Save` `Restore` `Delete` `Rename` `Import` `Select` `Visible` | `List` `Save` `Restore` `Delete` `Rename` | partly |
| SetDisplayMode | Not read: Rhino's page redirected; complete from Rhino | to confirm | `Wireframe` `Shaded` `Ghosted` | partly |
| Styles | Rhino 8's Options > View > Display Modes page, where each mode's settings are edited | none | none (Curva's Style panel: the view's style chosen and edited live; spec `views-and-styles.md` §3) | partly |
| New | Choose a template | none | none | partly |
| Open | Choose a file | none | none; `.curva`, `.3dm`, and `.dxf` and `.dwg` (curves, points, text, hatches, blocks, dimensions, leaders, layers and layouts with their viewports) as a new model | partly |
| Save | File name | `Version` `SaveSmall` `GeometryOnly` `SaveTextures` `SavePlugInData` `Browse` | none | partly |
| SaveAs | Asks for a file name; saves there and keeps saving there | none | none | partly |
| Import | Choose a file (.3dm, .curva, .dxf or .dwg); its contents join the model, layers merged by name | none | none | partly |
| Export | Choose a file and its type; the model is written in that format | none | none; `.3dm`, `.dxf` and `.dwg` (curves, points, text, hatches, blocks, dimensions, leaders, layers and layouts with their details as viewports), and `.svg` for drawings: the open layout as it prints, or every layout (one file each, named after them) from the model; `.ifc` (IFC 4.3) for the whole model's walls and doors, with what is left out listed | partly |
| ExportSelected | Select objects; choose a file; they are written as .3dm, .dxf or .dwg | none | none | partly |

## Added for Rhino parity (after 0.3.0)

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Sphere | Center; radius | `2Point` `3Point` `Tangent` `AroundCurve` `4Point` `FitPoints` `Diameter` | `2Point` `3Point` `4Point` `Diameter` | partly |
| Cylinder | Base center; radius; end of cylinder | `DirectionConstraint` `Solid` `2Point` `3Point` `Tangent` `FitPoints` `Diameter` `BothSides` | `2Point` `3Point` `Diameter` `Solid` `BothSides` | partly |
| Cone | Base center; radius; end of cone | `DirectionConstraint` `Solid` `2Point` `3Point` `Tangent` `FitPoints` `Diameter` | `2Point` `3Point` `Diameter` | partly |
| TruncatedCone | Base center; radius; end; top radius | `DirectionConstraint` `Solid` `2Point` `3Point` `Tangent` `FitPoints` | none | partly |
| Torus | Center; radius; second radius | `Vertical` `2Point` `3Point` `Tangent` `AroundCurve` `Diameter` `FixInnerRadius` | `2Point` `3Point` `Diameter` (at the first radius; Rhino also has its own at the second) | partly |
| Tube | Base center; outer radius; inner radius; end of tube | `DirectionConstraint` `Diameter` `WallThickness` `BothSides` `Cap` | `Diameter` `WallThickness` `BothSides` | partly |
| Polygon | Center; corner or the middle of a side (`Mode`). `Edge`: start and end of a side, polygon to its left (`Flip`: right), corners from the end. `Star`: center, corner, second radius (Enter: the regular star's; picked: its distance only). Measured 5 December 2026 (#931) | `NumSides` `Mode` `Edge` `Star` `Flip` `Vertical` `AroundCurve` | `NumSides` `Mode` `Edge` `Star` `Flip` | partly |
| Helix | Start of axis; end of axis; radius | `Vertical` `AroundCurve` `Turns` `Pitch` `ReverseTwist` `Diameter` | `Turns` `ReverseTwist` `Diameter` | partly |
| Spiral | Start of axis; end; first radius; second radius | `Flat` `Vertical` `AroundCurve` `Turns` `Pitch` `ReverseTwist` `Diameter` | `Turns` `Flat` `ReverseTwist` `Diameter` | partly |
| Plane | First corner; other corner | `Deformable` `Vertical` `Center` `3Point` | none | partly |
| SrfPt | Three or four corner points | none | none | done |
| ExtrudeSrf | Select surfaces; distance | `Direction` `BothSides` `Solid` `DeleteInput` `ToBoundary` `SetBasePoint` | `BothSides` `DeleteInput` | partly |
| ArrayLinear | Select objects; number of elements; first and second reference points | none | none | done |
| Angle | Start of first line; end of first line; start of second line; end of second line | `TwoObjects` | none | partly |
| EvaluatePt | Point to evaluate | none | none | done |
| Radius | Select a circle, arc or curve | none | none | partly |
| What | Select objects; one block per object: name, layer, kind, sizes, edge tally for bodies, degree and control points for NURBS (#842). The text window Rhino opens is to confirm on screen | none | none | partly |
| SelLine | none | none | none | partly |
| SelPolyline | none | none | none | partly |
| SelCircle | Not a Rhino 8 command: Rhino 8 answers "Unknown command" (checked in Rhino 8 on 5 December 2026). Curva's adds its circles to the selection, as Rhino's selections add | none | none | partly |
| SelArc | Not a Rhino 8 command: Rhino 8 answers "Unknown command" (checked in Rhino 8 on 5 December 2026). Curva's adds its arcs to the selection, as Rhino's selections add | none | none | partly |
| SelClosedCrv | none | none | none | partly |
| SelOpenCrv | none | none | none | partly |
| HideSwap | none | none | none | partly |
| Points | Points until Enter | `MarkPoints` | none | partly |
| Lines | A chain of points until Enter, a separate line between each and the next | `BothSides` | none | partly |
| Slot | Center of first end; center of second end; width | `Vertical` | none | partly |
| Ellipsoid | Center; end of first axis; end of second; end of third | `Corner` `Diameter` `FromFoci` `AroundCurve` | none | partly |
| BooleanSplit | Objects to split; cutting objects | `DeleteInput` | `DeleteInput` | done |
| DupEdge | Select edges | none | none | done |
| Parabola | Focus (or vertex); direction; end | `Vertex` `Marks` `FocusMarks` `HalfParabola` | `Vertex` | partly |
| Paraboloid | Focus (or vertex); direction; end | `Vertex` `MarkFocus` `Solid` | `Vertex` | partly |
| Align | Select objects; alignment option; alignment point (Enter: auto align) | `Bottom` `Concentric` `HorizCenter` `Left` `Right` `Top` `VertCenter` (measured in Rhino 8) | `Bottom` `Concentric` `HorizCenter` `Left` `Right` `Top` `VertCenter` | done |
| ChangeDegree | Select curves; new degree | `Deformable` | `Degree` `Deformable` | partly |
| AreaCentroid | Select surfaces or closed curves | none | none | partly |
| VolumeCentroid | Select solids or closed meshes | none | none | done |

## Added in 0.4.1: the last missing commands

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| HandleCurve | Points, each with its handle; Enter | `Close` | none | partly |
| Sketch | Drag to draw | none | none | done |
| Conic | Start; end; apex; rho or a point on it | `Perpendicular` `Tangent` | none | partly |
| Hyperbola | Centre; focus; end | `FromCoefficient` `FromFoci` `FromVertex` `BothBranches` `MarkFoci` `ShowAsymptotes` | `FromVertex` | partly |
| BlendCrv | Two curves, near the ends to join | `Position` `Tangency` `Curvature` `G3` `G4` `Edges` | `Position` `Tangency` `Curvature` | partly |
| OffsetMultiple | Curves; distance; side | `Corner` `Loose` `OffsetCount` | `Corner` `Loose` `OffsetCount` | partly |
| DupBorder | Select surfaces | none | none | done |
| Extend | Boundaries (Enter: by length); each curve picked near the end to extend (`Type`: Natural, Line, Arc, Smooth; `Join`: Merge, No) | `Type` `Join` | `Type` `Join` | done |
| Fair | Curves; tolerance | none | none | done |
| CurveBoolean | Curves; clicks inside regions | `DeleteInput` `CombineRegions` `AllRegions` | `CombineRegions` `DeleteInput` | partly |
| Match | Curve to change; curve to match | `Position` `Tangency` `Curvature` `AverageCurves` `PreserveOtherEnd` | `Position` `Tangency` `Curvature` | partly |
| SimplifyCrv | Select curves | none | none | done |
| Reparameterize | Curves or surfaces; start and end (U and V for surfaces) | `Automatic` | `Automatic` | partly |
| MakeUniform | Select curves | none | none | done |
| CrvSeam | Select closed curves; drag seam points; Enter | `Flip` `Automatic` `Natural` `SnapToKnots` | `Flip` `Automatic` `Natural` `SnapToKnots` | partly |
| Weight | Control points picked; weight | none | none | done |
| ExtrudeCrvTapered | Closed curves; distance | `DraftAngle` `Solid` `Sharp` `Round` `Smooth` `Direction` `DeleteInput` `FlipAngle` | `DraftAngle` `Solid` `Sharp` `Round` `Smooth` | partly |
| ExtrudeCrvAlongCrv | Curves; path | `Solid` `DeleteInput` `SubCurve` | `Solid` | partly |
| ExtrudeCrvToPoint | Curves; point | `Solid` `DeleteInput` | `Solid` | partly |
| RailRevolve | Profile; rail; axis | `ScaleHeight` | none | partly |
| Pyramid | Centre; corner; height | `NumSides` `Circumscribed` `Star` `Edge` `Vertical` | `NumSides` `Circumscribed` `Star` | partly |
| ExtractSrf | Faces | `Copy` | `Copy` | done |
| MergeAllFaces | Polysurfaces | none | none | done |
| Wirecut | Cutting curve; objects; depth | `KeepAll` `Direction` `BothSides` `DeleteInput` | `KeepAll` | partly |
| Distribute | Objects | `X` `Y` `Z` `Gap` | `X` `Y` `Z` `Gap` | done |
| SelColor | A colour; adds to the selection, as Rhino 8's did (#851) | none | none | partly |
| Lock | Objects | none | none | partly |
| Unlock | none | none | none | partly |
| Group | Objects | none | none | partly |
| Ungroup | Objects | none | none | partly |
| SetGroupName | Select groups to name; New group name. Two groups picked become one with the name, and a name another group has puts them in that group (#851) | none | none | done |
| AddToGroup | Select objects to add; Select group: a pick, or a group's name typed, and a new name makes a new group. An object in another group leaves it, as Curva keeps one group to an object; Rhino 8 let it be in both (#851) | none | none | done |
| RemoveFromGroup | Select objects to remove from group: a pick takes one member, and the group keeps the rest; `Copy` leaves them in it and adds copies outside it, selected, and is remembered (#851) | `Copy` | `Copy` | done |
| ShowEdges | Objects | `All` `NakedEdges` `NonManifoldEdges` | `NakedEdges` | partly |
| Plan | none | none | none | partly |

## Added in 0.4.2: commands that waited on the geometry engine

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| EdgeSrf | Two to four edge curves | none | none | done |
| NetworkSrf | Curves both ways | `EdgeMatching` `Tolerances` | none | partly |
| Patch | Curves and points to fit | `PointSpacing` `UVSpans` `Stiffness` `AdjustTangency` `AutomaticTrim` | `UVSpans` `Stiffness` | partly |
| ExtendSrf | Edge; distance | `Line` `Smooth` | `Smooth` `Line` | done |
| Untrim | Trim edge | `KeepTrimObjects` `All` | none | partly |
| Section | Objects; section line | none | none | done |
| Contour | Objects; base point; direction; distance | `GroupOutput` `JoinCurves` | none | partly |
| Intersect | Objects | none | none | done |
| IntersectTwoSets | Select objects for the first set, then the second; intersections among each set's own objects are left out (#846). Measured in Rhino 8 for curves (13 December 2026): a crossing between the sets gives one point, on the Default layer, and sets that do not touch give nothing. Solids and surfaces were not measured. Prompt wording to confirm on screen | `OutputLayer` (Current, FirstSet, SecondSet) `IP` `SubCrv` | none | partly |
| Project | Curves; surfaces | `Loose` `DeleteInput` | `DeleteInput` | partly |
| MoveFace | Faces; move | `BothSides` | none | partly |
| PushPull | Faces; distance | none | none | done |
| Shear | Objects; origin; reference; angle (with `Copy`, angle after angle until Enter: measured in Rhino 8) | `Copy` `Rigid` | `Copy` | partly |
| RebuildUV | Surfaces; options | `Direction` `PointCount` `Type` `DeleteInput` `CurrentLayer` `ReTrim` | `Direction` `PointCount` `DeleteInput` | partly |
| CurvatureGraph | Curves | `Scale` `Density` | `Scale` `Density` | done |
| Cap | Surfaces | none | none | done |
| ExtractIsocurve | Surface; point | `Direction` `Toggle` | `U` `V` `Both` | partly |
| ShrinkTrimmedSrf | Surfaces | none | none | done |
| BlendSrf | Two edges | `Position` `Tangency` `Curvature` `Bulge` `Planar Sections` | `Position` `Tangency` `Curvature` `Bulge` | partly |
| MatchSrf | Edge to change; edge to match | `Position` `Tangency` `Curvature` `AverageSurfaces` | `Position` `Tangency` `Curvature` | partly |
| Sweep2 | Two rails; cross sections | `MaintainHeight` `Simplify` | none | partly |
| Twist | Objects; axis; angle | `Infinite` `PreserveStructure` | none | partly |
| Bend | Objects; spine; bend point | `Symmetric` `Copy` `Straight` | none | partly |
| Taper | Objects; axis start; axis end; start distance; end distance | `Flat` `Infinite` | none | partly |
| Flow | Objects; base curve; target curve | `Copy` `Rigid` `Stretch` | `Copy` `Stretch` | partly |
| CageEdit | Objects; cage | `BoundingBox` `Line` `Rectangle` | none | partly |
| Pull | Curves; surface | `Loose` | none | partly |
| InterpCrvOnSrf | Surface; points | none | none | done |
| OffsetCrvOnSrf | Curve; surface; distance | `ThroughPoint` | none | partly |
| Silhouette | Objects | none | none | done |
| UnrollSrf | Surfaces | `Explode` `Labels` | none | partly |
| ExtrudeFace | Face; distance | `Direction` `BothSides` | none | partly |
| FilletSrf | Two surfaces; radius | `Trim` `Extend` | `Trim` | partly |
| ChamferSrf | Two surfaces; distances | `Trim` `Extend` | `Trim` | partly |
| SplitSrf | Surface; curves | none | none | done |
| Zebra | Objects | `Stripe direction` `Stripe size` `Stripe colour` | none | partly |
| EditBoolean | A live boolean | none | none | partly |
| BreakBoolean | Live booleans | none | none | partly |
| Block | Objects; base point; name | `Description` `URL` | none | partly |
| Insert | Name or file; point; scale; rotation | `Linked` `Embedded` `Group` `Explode` | none | partly |
| BlockManager | none | none | none | partly |
| BlockEdit | An instance | none | none | partly |
| ExplodeBlock | Instances | none | none | partly |
| ReplaceBlock | Instances; name | none | none | partly |
| SelBlockInstanceNamed | Name | none | none | partly |
| Count | Objects | none | none | partly |
| ChangeLayer | Objects; layer | none | none | partly |
| MatchProperties | Objects; object to match | `MatchAll` `Linetype` `PrintWidth` `Layer` `Name` | none | partly |
| Linetype | Objects; linetype | none | none | partly |
| PrintWidth | Objects; width | none | none | partly |
| ObjectColour | Objects; a colour (red, green, blue, `#rrggbb` or `ByLayer`), as Rhino's Properties set an object's display colour | none | none | partly |
| SetUserText | Objects; key; text | none | none | partly |
| GetUserText | Object | none | none | partly |
| Purge | Options; Enter | `AnnotationStyles` `Bitmaps` `BlockDefinitions` `Environments` `Groups` `HatchPatterns` `Layers` `Linetypes` `Materials` `Textures` | `AnnotationStyles` `BlockDefinitions` `HatchPatterns` `Layers` `Linetypes` | partly |
| Audit | none | none | none | partly |
| LockSwap | none | none | none | partly |
| UnlockSelected | Locked objects | none | none | partly |
| BringToFront | Objects | none | none | partly |
| SendToBack | Objects | none | none | partly |
| BringForward | Objects | none | none | partly |
| SendBackward | Objects | none | none | partly |
| DupFaceBorder | Faces | none | none | done |
| TextObject | Text; point; height | `Curves` `Surfaces` `Solids` `Font` | none | partly |
| DraftAnalysis | Objects | `DraftAngle` `PullDirection` | none | partly |

## Milestone 3 in 0.4.3: layouts and details

Written on 14 November 2026 from the Rhino 8 help pages `commands/layout.htm`, `commands/detail.htm` and
`commands/layouts.htm` (`panels/layouts.htm` could not be read; `commands/copylayout.htm` is only a redirect,
so CopyLayout comes from the Layout page). Rhino's Layout is a dialog, not prompts; its fields are listed as
its options here.

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Layout | The New Layout dialog: name, initial detail count (1 to 4; a 4-view layout in first or third angle projection), printer, size, orientation, width and height, units (inches, millimetres, centimetres) | `Name` `InitialDetailCount` `Printer` `Size` `Portrait` `Landscape` `Width` `Height` `Units` | `Size` `Portrait` `Landscape` (asked at the prompt; renamed in the Layouts panel) | partly |
| CopyLayout | Copies the current layout to a new one (no prompts on the page) | none | none (not on the command framework yet) | partly |
| Layouts | Opens the Layouts panel: New Layout, Duplicate Layout, Delete, Move Up, Move Down (or drag), Properties, Print, Import, Search; right-click Set Current, Rename, New Detail | none | none (the panel has New, Open, Copy, Delete, Move Up/Down, drag, rename, size and orientation; Print, Import, Search and New Detail come later) | partly |
| Detail | Manages details on a layout; the prompt order is not on the page. Add draws the rectangle; Scale asks the length on the layout, then in the model | `Add` `Center` `Projection` `Enable` `FromDetail` `FirstAngle` `ThirdAngle` `Scale` `Lock` `Unlock` `EnablePage` | `Add` (two corners) `Projection` (Top, Front, Right, Perspective) `Scale` `Lock` `Unlock`; `Enable` by double-clicking | partly |

### Clipping planes

Written on 14 November 2026 from `commands/clippingplane.htm`, which also covers EnableClippingPlane and
DisableClippingPlane (`commands/enableclippingplane.htm` is only a redirect). The SectionStyle pages
(`commands/sectionstyle.htm`, `properties/section_style.htm`) refused to load (HTTP 403); their rows are to be
completed from Rhino itself; SectionStyle was checked in Rhino 8 (it has no such command).

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| ClippingPlane | Two opposite corners of a rectangle, or another way to draw it; the plane clips away what is on its back side in the viewports it is enabled in (its Views Clipped list) | `3Point` `EdgeMidpoint` `Vertical` `Center` `AroundCurve` `CustomDepth` `Depth` `Name` `Label` `SectionStyle` `FlipDirection` `ObjectsClipped` `ViewsClipped` `ResetViews` `Match` | `FlipDirection` `3Point` `Vertical`; two corners on the construction plane; cuts the four model viewports; section fill in Properties | partly |
| EnableClippingPlane | Turns on selected clipping planes in the active viewport | none | none (in the active viewport, or the detail being worked in) | partly |
| DisableClippingPlane | Turns off selected clipping planes in the active viewport | none | none (in the active viewport, or the detail being worked in) | partly |
| SectionStyle | Not a Rhino 8 command: Rhino 8 lists none (checked in Rhino 8 on 17 November 2026) and sets section styles in Properties > Section Style, as a background fill (none, viewport or a colour), a hatch pattern with scale, rotation and colour, and the boundary. Curva's command follows its spec (`layouts.md` §3) | none | Solids or clipping planes, then Enter: sets the solids' own style or the planes'. `Fill` (Curva's standard grey, or none), `Hatch`, `Pattern` (a hatch pattern's name), `Scale`, `Rotation` (degrees), `Layers` (on the objects' layers instead), `ByLayer` (clears the objects' own style, or with `Layers` the layers'); alias SectionHatch (Serpentine's name). Not yet: fill colour other than the standard grey, hatch colour, boundary | partly |

### Text and annotation styles

Written on 14 November 2026 from `commands/text.htm` and `information/text_fields.htm`, and for annotation
styles from `documentproperties/annotation.htm`, which the owner provided (the other style pages refused to
load); every style setting is listed in `rhino-annotation-styles.md`. Rhino's Text has no command-line options
besides its scriptable `-Text`; its settings are in the text editor and the Properties panel, listed here as its
options. Rhino edits styles in Document Properties; Curva's AnnotationStyle opens them in a panel.

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Text | Type the text; specify the properties; pick the location. Double-click text to edit it | `Style` `Height` `Mask` `ModelSpaceScale` `Frame` `Font` `Bold` `Italic` `Underline` `TextAlignment` `TextField` `Stacking` `Symbols` `Match` `HorizontalToView` | `Height` `Font` `TextAlignment` (as `Alignment`, left, centre, right); words, height and alignment edited in Properties | partly |
| AnnotationStyle | Rhino's Document Properties > Annotation Styles: Current, the list, New, Match, Import, Edit, Delete (also deleting annotations in the style), Enable model space scaling, Enable layout space scaling | `Current` `New` `Match` `Import` `Edit` `Delete` `EnableModelSpaceScaling` `EnableLayoutSpaceScaling` | none (a panel: Current, New as Copy, Edit of font and height, Delete of unused styles) | partly |
| SetCurrentAnnotationStyle | Sets the current annotation style | none | none (by name) | partly |
| DupAnnotationStyle | The style to copy; the new style's name; whether to make it current | `SetCurrent` | none (styles named at the prompt; `SetCurrent` as an option, not on the command framework yet) | partly |
| ImportAnnotationStyles | Annotation styles from a `.3dm` file | none | none | missing |

### Dimensions

Written on 14 November 2026 from `commands/dimension_commands.htm` (each command's own page is a redirect to
it). DimArcLength is not on it, and Rhino 8 has no such command.
In Rhino, dimensions are attached to what they measure by History (on by default, `RecordAnnotationHistory`),
take their looks from annotation styles with per-dimension overrides, and `<>` in their text stands for the
measured value.

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Dim | Two points; a third point places the dimension line; horizontal or vertical | `AnnotationStyle` `Object` `Continue` `Undo` `Baseline` `Vertical` `Horizontal` | `Vertical` `Horizontal` (otherwise by where the line goes); the current annotation style | partly |
| DimAligned | Two points; a third point places the dimension line, parallel to the points | `AnnotationStyle` `Object` `Continue` `Baseline` `Undo` | the current annotation style | partly |
| DimRotated | The rotation angle (typed, or two points); two points; a third point places the dimension line | `AnnotationStyle` `Object` `Continue` `Baseline` | typed angle; the current annotation style | partly |
| DimAngle | An arc, or two lines (polyline segments, linear edges); the dimension location | `AnnotationStyle` `Points` | the current annotation style; lines only (no polyline segments or edges yet); the smaller of the four angles that holds the arc point | partly |
| DimRadius | A curve; the dimension location; measured as projected to the construction plane | `AnnotationStyle` `PointOnCurve` | the current annotation style; the pick sets where the arrow lands (PointOnCurve behaviour); circles and arcs only, in their own plane | partly |
| DimDiameter | A curve; the dimension location | `AnnotationStyle` | the current annotation style; circles and arcs only | partly |
| DimOrdinate | A dimension point; a leader end (X or Y implied by direction); Enter ends | `AnnotationStyle` `XDatum` `YDatum` `Basepoint` `KinkOffset` | `XDatum` `YDatum` (chosen again, back to implied) `Basepoint` (the world origin until set) `KinkOffset` (both kinks; unset is twice the text height); the current annotation style | partly |
| DimArcLength | Not a Rhino 8 command: Rhino 8 lists none (checked in Rhino 8 on 16 November 2026); its closest is DimCurveLength. Curva's arc length dimension follows AutoCAD's (spec `annotation.md` §3) | none | An arc, then where the dimension arc goes, as AutoCAD's DIMARC. `Partial`: two points on the arc, then where it goes; `Leader` (offered only for a turn over a quarter, as AutoCAD): an arrow from the dimension in to the arc, remembered between runs as Rhino's toggles are | done |
| DimCurveLength | A curve; a start point for the text or leader | `Type` | `Type` (Text or Leader; Text first); the words are the `CurveLength` field, as in Rhino; not on the command framework yet | partly |
| DimArea | A closed planar curve, surface or hatch; a start point for the text or leader | `Type` | `Type` (Text or Leader); the words are the `Area` field; closed planar curves, surfaces, solids and hatches (what a hatch fills, its holes left out); no meshes, as Curva has none; not on the command framework yet | partly |
| DimVolume | A closed solid; a start point for the text or leader | `Type` | `Type` (Text or Leader); the words are the `Volume` field; not on the command framework yet | partly |
| DimCreaseAngle | First surface; second surface; the dimension location | none | none | missing |
| DimRecenterText | Picked dimensions' text goes back to its default place | none | none | missing |
| Centermark | A cross, or cross and centre lines, at a curve's centre | `Style` | none | missing |
| SetDimensionLayer | Whether dimensions go on the current layer or a given one | `UseDimensionLayer` `DimensionLayer` `List` `Reset` | none | missing |

### Leaders and dots

Written on 14 November 2026 from `commands/leader.htm` and `commands/dot.htm`. Rhino's Leader has no command-line
options; its settings are in the Properties panel, listed here as its options.

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Leader | The arrow's point; the next points; Enter ends; the text in a dialog | `Style` `Height` `Mask` `Frame` `Font` `TextAlignment` (Left, Center, Right, Auto) `VerticalAlignment` `Bold` `Italic` `Underline` `TextField` `Arrowhead` `ArrowSize` `CurveType` (None, Polyline, Spline) `TextOrientation` (Horizontal, Aligned) `Landing` | `Landing` as a command option and in Properties; the text typed at the command line (`\n` for a new line), with fields; the current annotation style; Auto alignment; polyline only | partly |
| Dot | The text; the location. Always in front, the same size on screen, its colour from the layer or object; double-click to edit | `Font` `Height` `DisplayText` `SecondaryText` | `Height` (points on screen); text typed at the command line (`\n` for a new line); text, secondary text and height in Properties. Not yet: fonts, double-click to edit, showing in detail views | partly |
| ConvertDots | Dots to convert | `DeleteInput` `Output` (Point, Text) `TextHeight` `HorizontalAlign` `VerticalAlign` | none | missing |

### Hatches

Written on 14 November 2026 from `commands/hatch.htm` and `user_interface/hatch-fill-styles.htm`. The Hatch Patterns
page (`documentproperties/hatchpatterns.htm`) refused to load (HTTP 403), so Rhino's shipped pattern list is not
read; Curva ships Solid, Hatch1 to Hatch3, Dash, Grid, Grid60, Plus and Squares, and ANSI31 to ANSI38. Rhino sets the
pattern, scale and rotation in a dialog; Curva takes them as command options.

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Hatch | Closed planar curves, or with `Boundary=Yes` curves and clicks inside the regions they make; then the dialog: pattern, base point, rotation, scale, background, display colour, show boundary, fill style (solid; linear or radial gradients, reflected or wrapped, with repeat and colour stops) | `Boundary` `CombineRegions` `AllRegions` | `Pattern` `Scale` `Rotation` `Boundary` (regions always combined); curves inside others are holes; the pattern starts at the world origin; pattern, scale and rotation in Properties; resizing keeps the pattern's size, turning turns it. Not yet: gradients, background, base point while hatching (SetHatchBasePoint moves it after), pattern dots, boundary following its curves | partly |
| SetHatchBasePoint | Select hatches; the new base point | none | none: the patterns move to start at the point; the outlines stay (not on the command framework yet) | partly |
| HatchPatterns | The hatch pattern dialog: the document's patterns, with Import (a `.pat` file), Export, rename, delete and set current | none | none: a `.pat` file's patterns join the model's (one of the same name takes its place); sizes in inches when the file says `;%UNITS=INCH`, else millimetres. Not yet: the dialog, Export, rename, delete | partly |
| HatchBase | Changes the base point of hatches | none | none | missing |
| HatchScale | Scales hatch patterns in model viewports | `Enabled` `Disabled` `Toggle` | none | missing |

### Printing and export

Written on 15 November 2026 from `commands/print.htm`, which covers the Print dialog only (not `-Print`'s options).
Curva's Print opens the Print panel; ExportPDF prints from the command line, for scripts and the assistant
(`drawing-output.md` §1).

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Print | The Print dialog: destination (printer, size, DPI, orientation, copies), output type (vector or raster), output colour (print, display, black and white), view and scale (viewport or layouts, extents, window, several layouts, separate PDF files, scale), margins and position, linetypes and line widths, visibility, with a live preview | the dialog's settings | The Print panel: layouts ticked to print, display colours (white prints black) or black, PDF file or printer, and a preview of each page (fills shown as outlines); layouts print 1:1 on their paper as vectors: sheet objects, and detail views of the model clipped to their frames, with print widths and linetypes; text and arrowheads filled. Aliases `PrintSheets`, `Plot`. Not yet: model views, raster details, hidden lines, dots, separate files, margins | partly |
| ExportPDF | Serpentine's command: Print to a PDF | as Print | Print's choices as options: `Layouts` (current or all), `Colour`, `Output` (PDF or printer); then the file | partly |

### Make2D

Written on 15 November 2026 from `commands/make2d.htm`, which describes the dialog only (no `-Make2D` options).

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Make2D | Select objects; set the projection and options in the dialog | Projection: `View` (lower left at the world origin; register with previous), `CPlane` (on the construction plane), third angle and first angle four-view drawings. Options: object properties (from input objects or by output layers), maintain source layers, tangent edges, hidden lines, scene silhouette, clipping plane intersections, viewport rectangle, group output, register with previous; the parent layer name | `Projection` (View, CPlane, ThirdAngle or FirstAngle; the four-view drawings' perspective is Rhino's standard Perspective direction drawn flat, as Curva does not keep each viewport's camera in the document), `HiddenLines`, `TangentEdges`, `GroupOutput` (one group), `MaintainSourceLayers` (each source's layer tree under the Make2D layer it goes on, as `Make2D::Visible::Curves::Walls`); annotation lying flat to a view copied flat into its drawing on `Make2D::Visible::Annotations` (annotation standing across the view is left out); clipping planes chosen with the objects cut the drawing (bodies by the engine's split, curves where they cross), and `ClippingPlaneIntersections` (on at first) draws the cuts through the solids on `Make2D::Visible::Clipping plane intersections`; where a cut face looks towards a flat view, it is filled with the solid's section style (`SectionStyle`) as hatches under the lines: a solid hatch in the fill colour, the pattern over it (a fill partly behind other objects is drawn whole; a cut another chosen plane crosses is not filled); exact edges, curves (polylines as their segments) and silhouettes of curved faces (exact for cylinders and spheres), visible and hidden, under `Make2D` > `Visible`/`Hidden` > `Curves`, `Silhouettes` and `Tangents` (hidden ones dashed). Visibility by solidcore's B-rep rays (`make2d.md` §2). Clean output: same-visibility pieces rejoined, end-on lines, hidden lines under visible ones and doubled lines removed (a square gives four lines, a box from above its outline). Not yet: annotation standing across a view, register with previous | partly |

### Document text and notes

Written on 15 November 2026 from `commands/setdocumentusertext.htm` (which also covers GetDocumentUserText),
`commands/notes.htm` and `information/text_fields.htm`. The layout properties page (`properties/layout.htm`)
refused to load (HTTP 403); Rhino sets layout user text there, Curva with SetLayoutUserText.

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| SetDocumentUserText | The key (a leading full stop hides it from lists); the value (`""` removes the key). Read by the `DocumentText` field | none | as Rhino; Enter alone also removes the key, `\n` types a new line (not on the command framework, which has no typed-text step yet) | partly |
| GetDocumentUserText | Shows text kept with SetDocumentUserText | none | the key, or Enter for every key that is not hidden (not on the command framework yet) | partly |
| SetLayoutUserText | Curva's: Rhino sets layout user text in Layout Properties. The key; the value, on the current layout. Read by the `LayoutUserText` field | none | as SetDocumentUserText, on the open layout (not on the command framework yet) | partly |
| Notes | Opens the Notes panel, where the model's notes are typed; a Locked checkbox. Read by the `Notes` field | none | Enter opens the Notes panel, edited in place (undoable); also typed at the prompt (`\n` for a new line, `""` clears) for scripts. Not yet: Locked | partly |

### Title blocks, scale bars, sheet index and revisions

Rhino has none of these commands (`layouts.md` §4); they are Serpentine3D's, and their steps follow Serpentine's.
Rhino users build title blocks from curves and text with fields, which is what TitleBlock places.

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| TitleBlock | Not in Rhino. Serpentine: the project, the drawing title, who drew it; the block goes bottom right | none | `Standard` (ISO or ANSI, from the sheet's unit); the project, title and drawn-by, Enter keeping what the document says; places a border (ISO 5457 or a half-inch one) and an ISO 7200-style block of lines and text with fields (project, title, scale of the largest detail, date, drawn and checked by, file, sheet number of count, revision) and a revision table, grouped | partly |
| ScaleBar | Not in Rhino. Serpentine: the bar's place, for the detail there or the first one | none | `Length` `Divisions`; the detail is asked only when the sheet has more than one scaled detail; the bar follows the detail's scale, a round length when not typed, in metres for millimetre models | partly |
| SheetIndex | Not in Rhino. Serpentine: where the index goes | none | a table of every sheet's number, name and `Title` layout user text, which follows the layouts | partly |
| Revision | Not in Rhino. Serpentine: the revision mark, then the description; dated today | none | the mark (Enter takes the next: B after A, P02 after P01), what changed, who (Enter takes the `DrawnBy` document text); the row shows in the sheet's revision table and the mark in its title block | partly |

## Mesh and SubD (mesh stream)

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Mesh | Surfaces, polysurfaces, extrusions or SubDs; then the mesh options dialog (`-Mesh`: a polygon density on the command line, and detailed options). The originals stay; Rhino meshes a radius-5 sphere at its default into 2,048 polygons | Density slider; detailed: maximum angle, aspect ratio, minimum and maximum edge length, maximum distance edge to surface, minimum initial grid quads, refine, jagged seams, simple planes, pack textures, SubD level | the objects, then the density from 0 to 1 typed (Enter keeps the last); `MaxAngle` `MaxDistance` `SubDLevel`; the preview shows the mesh's edges; settings shared with STL, OBJ and PLY export; meshes of surfaces and solids follow them with History (density only). The mesh panel comes with the framework's panel step | partly |
| MeshBox | Face counts, then the base as Box takes it (other corner, or a typed length then Width, Enter: the length), then the height (Enter: the base's side along Y) | `XCount` `YCount` `ZCount` (10 each, measured); `Diagonal` `Cube` `3Point` `EdgeMidpoint` `Vertical` `Center` | `Center` `BothSides` `XCount` `YCount` `ZCount`; picked as Box is, measured 21 November 2026; Rhino's 600 quads at its defaults | partly |
| MeshPlane | Two corners or a typed length then Width (Enter: the length), as Rectangle, then the face counts | `XCount` `YCount` (10 each, measured); `3Point` `EdgeMidpoint` `Vertical` `Center` `AroundCurve` | `Center` `XCount` `YCount`; Rhino's 100 quads at its defaults | partly |
| MeshSphere | Centre, then radius; styles UV (faces up and around), Triangle or Quad (subdivisions), as Rhino 8's prompt names them | `VerticalFaces` `AroundFaces` (10 each, measured) `Subdivisions` `Diameter`; `2Point` `3Point` `Tangent` `AroundCurve` `4Point` `FitPoints` | `2Point` (the ends of a diameter, matching Rhino 8, measured) `Diameter` `Style` `VerticalFaces` `AroundFaces` `Subdivisions` (remembered per style as in Rhino: 2 at first for Quad, 1 for Triangle, measured); the face options shown follow the style, as in Rhino; Rhino's 80 quads and 20 triangles at its defaults | partly |
| MeshCylinder | Base circle, then height | `VerticalFaces` `AroundFaces` (10 each, measured) `Solid` `CapFaceStyle` (Tri) `BothSides` `DirectionConstraint`; the circle's ways | `Diameter` `Solid` `BothSides` `VerticalFaces` `AroundFaces` `CapFaceStyle`; Rhino's 120 faces at its defaults | partly |
| MeshCone | Base circle, then the point's height | `VerticalFaces` `AroundFaces` (10 each, measured) `Solid` `CapFaceStyle` `DirectionConstraint`; the circle's ways | `Diameter` `Solid` `VerticalFaces` `AroundFaces` `CapFaceStyle`; Rhino's 110 faces at its defaults | partly |
| MeshTruncatedCone | Base of truncated cone; radius at base; top of truncated cone; radius at top | `VerticalFaces` `AroundFaces` (10 each, measured) `Solid` `CapFaceStyle` (Tri) `DirectionConstraint`; `Diameter` at both radii; the circle's ways | `Solid` `VerticalFaces` `AroundFaces` `CapFaceStyle`, and `Diameter` at the base; Rhino's 120 faces at its defaults, its points, normals and texture coordinates as measured in Rhino 8; with 3 faces around, each end is one triangle. A top radius of 0 is refused (not measured in Rhino) | partly |
| MeshEllipsoid | Ellipsoid center; end of first axis; end of second axis; end of third axis | `VerticalFaces` `AroundFaces` (10 each, measured) `CapFaceStyle` (Tri) `Corner` `Diameter` `FromFoci` `AroundCurve` | `VerticalFaces` `AroundFaces` `CapFaceStyle`; Rhino's 100 faces at its defaults. As measured in Rhino 8: the poles are at the first axis's ends, the third axis runs along first × second, and the points stand at even parameters of the NURBS ellipsoid, not at even angles | partly |
| MeshTorus | Centre and radius, then the tube's radius | `VerticalFaces` `AroundFaces` (10 each, measured) `FixInnerDimension`; the circle's ways | `VerticalFaces` `AroundFaces`; Rhino's 100 quads at its defaults | partly |
| SubDBox | As MeshBox | `XCount` `YCount` `ZCount` (2 each, measured: 24 cage faces); the box's ways of picking | `Center` `BothSides` `XCount` `YCount` `ZCount`; picked as MeshBox; the smooth surface reaches the box's sides with its corners rounded, as Rhino | partly |
| SubDPlane | As MeshPlane | `XCount` `YCount` (2 each, measured: 4 faces, border creased) | `Center` `XCount` `YCount`; picked as MeshPlane | partly |
| SubDSphere | As MeshSphere | `Style` (Quads at 1 subdivision at first, measured: 24 faces) `Subdivisions` `VerticalFaces` `AroundFaces` `Diameter`; the sphere's ways of picking | `2Point` `Diameter` `Style` `VerticalFaces` `AroundFaces` `Subdivisions`; the smooth surface passes through the sphere | partly |
| SubDCylinder | As MeshCylinder | `VerticalFaces` (4) `AroundFaces` (8) (measured: 48 faces with triangle caps) `Solid` `CapFaceStyle` `BothSides`; the circle's ways | `Diameter` `Solid` `BothSides` `VerticalFaces` `AroundFaces` `CapFaceStyle`; the side's smooth surface stands at the radius, as Rhino | partly |
| SubDCone | As MeshCone | `VerticalFaces` (4) `AroundFaces` (8) (measured: 40 faces) `Solid` `CapFaceStyle`; the circle's ways | `Diameter` `Solid` `VerticalFaces` `AroundFaces` `CapFaceStyle`; the plain cage, its smooth surface inside it, as Rhino | partly |
| SubDTruncatedCone | As MeshTruncatedCone | `VerticalFaces` (2) `AroundFaces` (4) `Solid` (No) (a fresh Rhino 8: 8 faces); the circle's ways; no `CapFaceStyle` | `Solid` `VerticalFaces` `AroundFaces`, and `Diameter` at the base; at least 2 faces up; closed, the plain cage; open, its rings widened so the smooth surface stands at the radii and its ends creased, as measured in Rhino 8 | partly |
| SubDEllipsoid | As MeshEllipsoid | `VerticalFaces` (3) `AroundFaces` (4) `CapFaceStyle` (Quad) (a fresh Rhino 8: 8 faces) `Corner` `Diameter` `FromFoci` `AroundCurve` | `VerticalFaces` `AroundFaces` `CapFaceStyle`; the cage is MeshEllipsoid's, stretched along each axis until the smooth surface is as long as the mesh, as measured in Rhino 8 | partly |
| SubDTorus | As MeshTorus | `VerticalFaces` (6) `AroundFaces` (10) (measured: 60 faces) `FixInnerDimension`; the circle's ways | `VerticalFaces` `AroundFaces`; the smooth surface passes through the torus | partly |
| ToSubD | Meshes, surfaces and extrusions (measured: polysurfaces are refused); Enter | `UseMesh` (ControlPoints at first, measured) `MeshCreases` (off) `MeshCorners` (off), PackFaces, DeleteInput | `UseMesh` `MeshCreases` `MeshCorners` for meshes. As measured in Rhino 8: the mesh's points are the cage, unwelded edges stay smooth, an open border is creased with no corners, and the mesh stays (a 2 × 2 × 2 box mesh gives 24 faces and 26 points). Surfaces as Rhino 8 fits them (measured): the cage is the control net of the surface rebuilt as a uniform cubic through its Greville points, borders creased, trims and holes ignored (a capped extruded circle: 8 sides, two 8-sided caps, rims creased, 50.2041 m³; a sphere: 32 quads and 16 triangles on 42 points). Curva has no extrusions, so polysurfaces are taken in their place: a prism creases its cap rims as Rhino's extrusions do (a box its top and bottom, 8 edges), other polysurfaces their sharp edges. Not yet: a box drawn on a plane other than Top creases the top and bottom as seen from Top; cones (Rhino keeps kinks at the circle's double knots) and holed extrusions (Rhino joins the inner and outer walls) differ | partly |
| SubDDisplayToggle | Nothing to pick (Tab in Rhino) | none | none; every SubD in the model switches between smooth and flat whatever is selected, with Rhino's message, as measured in Rhino 8; undoable, and with Tab when nothing is typed, no command is running and the pointer is not resting over several objects (#1005) | done |
| ToNURBS | SubDs, meshes or curves; Enter | `DeleteInput` (off at first, measured), PackFaces (on), Curves | `DeleteInput` `PackFaces`; SubDs, meshes and curves. Meshes become one surface per face as MeshToNURB makes them (Rhino 8: a 2 × 2 × 2 box mesh gives a solid of 24 faces); curves become NURBS curves as Rhino 8 makes them (a line degree 1 with 2 points, a circle degree 2 with 9, a line joined to a half circle one degree-2 curve of 7, measured). As measured in Rhino 8: the SubD stays and a closed one becomes a closed polysurface of the same volume (a 4 m cube cage of 2 × 2 a side: 50.3587 m³). `PackFaces` joins the patches as Rhino does (6 faces for a box, 1 for an open plane or tube, the side of a cylinder with triangle caps as 1 and each triangle as 3); a torus comes out as 2 faces where Rhino makes 1, which the kernel cannot make solid | partly |
| Crease | SubD or mesh edges; Enter | none | the picked SubD cage edges become creases, their ends darts; a picked face changes nothing; "Added creases to 1 object." (measured in Rhino 8). On meshes Crease is UnweldEdge with ModifyNormals on, even when UnweldEdge's own is off, with the same message (measured in Rhino 8) | done |
| RemoveCrease | SubD or mesh edges; Enter | none | the picked creases become smooth again; "Removed creases from 1 object." (measured in Rhino 8). On meshes RemoveCrease is WeldEdge, with the same message (measured in Rhino 8) | done |
| Fill | SubD and mesh boundary edges, then "Patch style <Automatic> ( Automatic  SingleFace  TriangleFan  Triangulated )" | the patch style | `PatchStyle` (Automatic at first, as in Rhino). SubDs: the holes the picked border edges run round, closed in that style (Automatic: four quads round a new middle point for an eight-edge hole, as measured in Rhino 8), the old border smooth. Meshes: a hole whose open edges are all picked closed the same way, as a joined but unwelded piece (an open box's top: 24 quads on 34 points, as measured; one edge picked fills nothing). The patch style is asked after the edges, as in Rhino | done |
| UnweldEdge | "Select edges ( ModifyNormals=Yes  SharpCorners=Yes )"; Enter | `ModifyNormals` (Yes) `SharpCorners` (Yes) | `ModifyNormals` (meshes, as Rhino). SubDs: the picked inner edges cut open into creased borders; a point is copied once for each piece its ring of faces is cut into, so a cut's ends stay whole (two edges in a row of a 2 × 2 × 2 box: 27 points, 4 creased border edges, as measured in Rhino 8); no message. Meshes: the picked edges go in topology order, whatever the pick order, and each end of each gets a new vertex for each side, as Rhino numbers them: walks round the point from the edge's two faces stop at picked edges, borders and faces already apart, earlier copies are made again, kept vertices come first and unused ones go. With ModifyNormals each new vertex takes the plain sum of its side's face normals (a 2 × 2 × 2 mesh box, and fans and half fans of tilted faces, some already apart: Rhino 8's vertices, faces and normals). An edge with one face changes nothing; when every picked edge has one face, Curva says so, where Rhino says nothing. SharpCorners is not here yet | partly |
| WeldEdge | "Select edges"; Enter | none | none. SubDs: border edges at exactly the same place joined back and made smooth (the unwelded box above comes back whole, as in Rhino 8); edges with nothing at their place are left alone. Meshes, as measured in Rhino 8: the picked inner edges go in topology order, whatever the pick order, and the later face along each takes the earlier one's points there while no other face changes, so two of the three edges at a box corner leave the third side's point apart; points that differed share the sum of their normals made one unit long, and unused points go (box corners, fans and grids of faces apart, a tilted grid: Rhino 8's points, faces and normals). An edge already welded changes nothing | done |
| Weld | Select polygon meshes to weld; angle tolerance (10 at first); Enter | none | none. As measured in Rhino 8: each mesh changes in place on its own, its points at exactly the same place joining where the faces either side of an edge there turn by no more than the angle (a prism with every face apart: 38 points up to 59°, 26 from 61°, 14 from 91°); faces touching at one point stay apart, and a mesh with nothing to join stays as it was. The angle is remembered. Joined points average their normals, texture coordinates and colours in Rhino's edge order, as Rhino does; Rhino keeps old points in their old order, and Curva keeps the copies Rhino keeps on every measured mesh but one (a closed cap with its sides; see weld_angle.rs), so the numbering can differ round closed fans. Nothing is said when done. Rhino asks again after a typed angle until Enter; Curva takes the typed angle | done |
| WeldVertices | "Select mesh or SubD vertices to weld"; Enter | none | none. As measured in Rhino 8: the faces round each picked mesh point join along their edges there, both ends of each, so the point and the edges leaving it are welded; any point at a place welds the whole place. Rhino goes round each place in its own order (openNURBS's SortEdges), the face that comes first keeping its points, and averages the normals as it goes, except at the far end of the edge that closes the ring round an inner point (a box's corners, fans, grids and rows of faces apart, tilted grids: Rhino 8's points, faces and normals). The mesh changes in place and nothing is said. Texture coordinates and colours average as the normals do, as Weld's do. SubD vertices are not here yet | partly |
| Stitch | "Select first vertex or set of edges to stitch together ( EdgeLoop )", then the second set, then where they meet | `EdgeLoop`; Average (Enter), First, Second | `Location` (Average at first, as in Rhino): a point, or a run of edges, joined onto the second, point to point, the second run turned round when its ends lie nearer that way; asked after the second set, as in Rhino. EdgeLoop picking is not here yet | partly |
| Bridge | "Select first set of edges or faces to bridge ( EdgeLoop )", the second set, then "Bridge options ( Segments=1  Join=Yes  Crease=No  Straightness=1 )" | `Segments` (1) `Join` (Yes) `Crease` (No) `Straightness` (1); `EdgeLoop` | `Segments` `Join` `Crease` (Rhino's starting values, measured): two runs of open SubD border edges joined by rows of quads; two strips bridged with Enter become one SubD of 6 quads on their 12 points, the bridge smooth and the 10 outer border edges creased, as in Rhino 8; `Join` off makes the bridge a SubD of its own; the options are offered while the second set is picked. `Straightness` (1 at first, 0 to 1) bows the rows as Rhino 8 does, measured: each pair of joined points spanned by a cubic leaving each border square to it in its face (two faces at a point averaged), its inner points (2/3 × the gap) / (2 − |cos θ|) out, θ the angle between the two borders' directions, and Straightness mixing that with the straight line (eight cases, curved, bent, fanned and leaning borders, to 4 places). Picking faces and EdgeLoop are not here yet | partly |
| InsertEdge | "Select edge from loop ( Type=Loop  Mode=Full )" until Enter, then "Edge positioning. Select point or give amount ( BothSides=No  OffsetMode=Absolute )" | `Type` (Loop, BothSides, Ring) `Mode` (Full, Range) `BothSides` (No) `OffsetMode` (Absolute, Proportional) | `Type` (Loop, Ring) `Mode` (Full, Range) `BothSides` `OffsetMode` (Rhino's starting values, measured): each picked edge runs on through points where four edges meet to the next point where they do not, and new edges go beside the run at the amount along each crossing edge, the faces beyond its ends taking its end points (a 4 m SubD box of 2 × 2 a side, a corner edge and 0.5: 26 faces on 29 points, as in Rhino 8). A clicked point picks the side and the distance. With Type=Ring the ring of faces across the picked edge is cut at the amount from its lower end (the measured box: 8 new points at z = 0.5, 32 quads on 34 points, as in Rhino 8), and only OffsetMode is offered, as Rhino does. With Mode=Range only the edges between the two picked ones are used (the measured box's two middle front edges: 26 faces on 29 points, as in Rhino 8). A typed amount goes on the side the pointer is on, as Rhino does (one fixed side when no pointer is known) | partly |
| MergeFaces | SubD faces; Enter | none | the picked SubD faces that touch along edges become one face round their outer border, keeping every point a face still uses; two neighbouring quads on a box side become one six-sided face (23 faces on 26 points), "Changed 1 objects.", as measured in Rhino 8 | done |
| InsertPoint | "Select mesh or SubD", then "Select first point on mesh edge" and "Select next point on mesh edge ( Undo )" until Enter | `Undo` | SubDs: each picked point goes on the cage edge nearest it, splitting the edge, and two points in a row that share a face are joined by a new edge across it; on a 4 m box of 2 × 2 a side, one point at a bottom edge's middle gives 24 faces on 27 points, and two on opposite edges of a face split it (25 faces on 29), as measured in Rhino 8. Meshes and Undo are not here yet | partly |
| OffsetSubD | SubDs, then "Select object to flip offset direction. Press Enter when done ( Distance=1  Solid=No  BothSides=No  DeleteInput=No  FlipAll )" | `Distance` (1) `Solid` (No) `BothSides` (No) `DeleteInput` (No) `FlipAll` | `Distance` `Solid` `BothSides` `DeleteInput` `FlipAll` (Rhino's starting values, measured): each cage point moves the distance along its limit normal (a 4 m box of 2 × 2 a side: cage x 199 to 205 exactly as Rhino 8's), Solid joins the offset to the SubD with side quads round its border (an open 2-face strip: 10 quads on 12 points, 12 creases), BothSides offsets both ways, SubDs picked at the second prompt go the other way | done |
| Bevel | "Select Mesh or SubD edges to bevel ( EdgeLoop )", then "Bevel positioning. Select point or give amount ( Segments=3  OffsetMode=Absolute  Straightness=0  KeepCreases=Yes )" | `Segments` (3) `OffsetMode` (Absolute) `Straightness` (0) `KeepCreases` (Yes); `EdgeLoop`; on meshes `WeldAngle` (30) `RetainShape` (No) | `Segments` `OffsetMode` `Straightness` `WeldAngle` `KeepCreases` (Rhino's starting values, measured): each picked SubD edge becomes a strip of quads, its ends giving way to rows of points along the side edges and a cap closing each end (the middle edge of a 4 m box's front and 0.5: 29 faces on 32 points, Rhino's rows, as in Rhino 8). Edges joined end to end bevel as one run, a row at each point and caps only at open ends (two in a row: 32 faces on 35 points; a loop round the box: 48 quads on 50 points, as in Rhino 8). Points must be inner ones where four edges meet and picked edges must not branch; Meshes: the same shape with each cap a fan of triangles, and the changed faces' edges sharper than WeldAngle unwelded with side normals (a 2 × 2 × 2 mesh box: Rhino's 27 quads and 6 triangles on 32 places; Rhino left one run end welded that this unwelds). KeepCreases (on, as Rhino) carries creases round the bevel: a crease leaving a bevelled point creases its row and the cap edges to the far point, a creased picked edge the strip's long sides (Rhino's counts on a 4 × 4 × 4 box: 13, 6, 10 and 6 creases). RetainShape and EdgeLoop are not here yet | partly |
| SubDLoft | "Select curves and boundary edge chains in loft order", then "Adjust edge loop position. Press Enter when done ( Flip  Automatic  Natural  SnapToKnots=Yes )" and "Lofting options ( ClosedLoft=No  AdjustSegmentCounts=No  DivisionsAlong=1 )" | `ClosedLoft` (No) `AdjustSegmentCounts` (No) `DivisionsAlong` (1); Flip, Automatic, Natural, SnapToKnots | `ClosedLoft` `DivisionsAlong`: each curve one ring of cage points, rings joined by quads, end rings creased, the curves kept. Closed curves give their own control points (three circles: 24 points, 40 edges, 16 faces, as in Rhino 8), polylines their corners and thirds; DivisionsAlong adds rings on straight lines between (40 points). Open smooth curves (Rhino's friendly fit not worked out), boundary edge chains, the edge loop step and AdjustSegmentCounts are not here yet | partly |
| MultiPipe | "Select curves to pipe. Press Enter when done", then "Radius <1> ( Cap=No  Struts=1 )" | Radius (1); `Cap` (No) `Struts` (1) | `Cap` `Struts`: straight lines and polylines, joined end to end, become a SubD pipe of 4-point rings 1.5 × the radius out (Rhino's perpendicular first), a ring at each free end (creased, or capped), Struts rings along each segment clear of its corners and a mitred ring at each corner, each along the plane of its bend, the rings between turning evenly from one to the next; a closed run goes all round (one line: 12 points and 8 faces; a square corner: 20; a closed square: 32, as in Rhino 8). Where three or more lines meet, or one ends partway along another, a block with one four-sided face per line joins them (a T: 29 points; an H: 46; Rhino's points in twelve junction cases); one SubD per connected group. A line with more than four hull neighbours round a junction is refused. Curved curves are piped through points on them, as Rhino 8 places them: each part halved at the middle of its parameter range, always once, then each piece again while its chord is at least 3 × the radius and either at least 6 × the radius or the curve strays more than 3/16 of the radius from it (a quarter circle of radius 10 at radius 1: 8 pieces, 68 points). A curve whose parts are all straight pipes through its corners only | partly |
| Check | Objects; reports what is wrong, or "This is a good mesh." | none | meshes reported as Rhino 8 counts (degenerate faces, very short edges at a tenth of the tolerance, non-manifold and naked edges, duplicate faces, faces pointing the wrong way, crossing faces, unused points, bad normals, pieces); other objects counted and left to the features stream | partly |
| MeshRepair | A wizard of steps over the chosen mesh | none on the command line | the main fixes in one go, each an option: `CullDegenerate` `CullDuplicates` `RemoveUnusedPoints` `Weld` `UnifyNormals` `FillHoles` `RebuildNormals` | partly |
| UnifyMeshNormals | Meshes | none | each piece one way, closed pieces out | done |
| FillMeshHoles | Meshes | none | every hole closed. As measured in Rhino 8: each filling has its own copies of the hole's points, after the mesh's own (#747), numbered from the hole's first open edge's lower-numbered point to its higher one, and its triangles are the ones MeshPolyline makes of the hole (constrained Delaunay). Where four corners lie on one circle, as a square hole's do, Rhino's diagonal changes with where the hole's loop starts, so Curva's may be the other | partly |
| FillMeshHole | Select mesh edge on hole boundary | `JoinMesh` (Yes) | `JoinMesh` (Yes). As measured in Rhino 8: the hole through the picked edge is filled as FillMeshHoles fills one, its copies numbered from the picked edge's lower-numbered point to its higher one, and nothing is said when done. With `JoinMesh` off, the filling is a mesh of its own on the mesh's layer and the mesh stays as it was; that mesh repeats its first point at the end, used by no face, as Rhino's does. Rhino also gives it the mesh's name; here it keeps the layer only. Rhino asks for one edge; Curva takes several and fills each one's hole, once however many of its edges are picked (not measured in Rhino), until a mesh-part step can be limited to one (#936). Rhino's answer to an edge not on a hole was not measured; Curva refuses it | partly |
| CullDegenerateMeshFaces | Meshes | none | faces with no area taken out | done |
| RebuildMeshNormals | Meshes | none | normals worked out again from the faces, every face counting the same whatever its size, and points no face uses taken out, as measured in Rhino 8; texture coordinates and colours stay | done |
| ReduceMesh | Meshes, then a dialog: reduce to a polygon count or by a percentage (quads count as two), or planar only; locked points. `-ReduceMesh` asks "Choose mesh reduction option ( NewFaceCount=… ReductionPercentage=0 PlanarOnly Accuracy=10 LockMeshPoints )"; PlanarOnly acts at once (measured 22 November 2026: a 10 m box of 10 × 10 faces a side, 1,200 triangles, goes to 344, joined back as 118 quads and 108 triangles on 174 points, still closed at 1,000 m³, keeping its 8 corners, 65 edge points and 101 points inside its sides). `-ReduceMesh` has `ReductionPercentage` (0 at first, measured: Enter changes nothing), `PlanarOnly` and `Accuracy` (1 fast to 10 accurate; the dialog always 10). It reduces to exactly the target in triangles, then joins pairs back into quads (measured: a 40 × 40 sphere's 3,120 triangles go to 1,560 at 50 %, 443 quads and 674 triangles) | Reduce to, Reduce by percent, Planar only, locked points, Accuracy | the meshes, then the percentage to take away (50 at first rather than Rhino's do-nothing 0; Enter keeps the last); `PolygonCount` above 0 reduces to that many triangles instead; quadric edge collapse (Garland and Heckbert) at its most accurate, borders kept, then quads joined back with QuadrangulateMesh's defaults; Rhino's counts reached exactly at 50 % and 90 %; in place. Planar only, locked points and Accuracy are not here yet | partly |
| TriangulateMesh | Meshes | none | every face of four or more corners split into triangles, quads along their shorter diagonal; in place | done |
| QuadrangulateMesh | Meshes, then a dialog | Planarity (angle), Rectangularity (diagonal ratio, 1 or more) | `Planarity` (5°) `Rectangularity` (2), Rhino 8's defaults measured: faces less than 5° apart join, quads whose longer diagonal is at most twice the shorter; unwelded diagonals are not joined; in place | done |
| ExtractMeshFaces | Mesh faces | MakeCopy (off at first) | `MakeCopy` (off at first); a click takes the face under the pointer. The picked faces become a mesh of their own on the same layer and the rest stays, as measured in Rhino 8; a mesh left with no faces goes. With `MakeCopy` the faces are copied and the mesh stays whole | done |
| ExtractMeshPart | Faces, "Select faces or change option, press Enter to accept" | BorderOnly, MakeCopy, ExtractWholeDisjointParts, JoinOutput (all No) | `MakeCopy` and `JoinOutput`. Each picked face takes the part out to naked or unwelded edges. Not here: BorderOnly and ExtractWholeDisjointParts, whose results have not been measured. Options read on screen 14 December 2026 | partly |
| ExtractConnectedMeshFaces | Select face (one click; faces picked before the command and later clicks are ignored); "Selected N faces"; Enter | `AngleBetween` (0 at first) `SelectFacesBy` (LessThan at first, or GreaterThan) `BorderOnly` (off at first; on, the prompt drops MakeCopy) `MakeCopy` (off at first; Rhino 8 ignores it and takes the faces out anyway, measured) | `AngleBetween` `SelectFacesBy` `BorderOnly` `MakeCopy`, as measured in Rhino 8 on 6 December 2026: from the picked face, faces spread across each edge where the two faces' normals are less than the angle apart (more, with GreaterThan; every connected face at 0), edges joining faces whose points meet. Those faces become a mesh of their own on the same layer, the rest stays, and both are numbered as in Rhino; nothing happens, and nothing is said, when they are the whole mesh. With `BorderOnly` their border is copied as closed polylines, each from its point furthest along x, then y, then z, and the mesh stays. Unlike Rhino 8: every picked face counts, faces picked before the command too, and there is no "Selected N faces"; `MakeCopy` copies the faces and leaves the mesh whole, as Rhino's help says; on meshes numbered backwards Rhino's border loops run the other way round | done |
| ExtractMeshFacesByArea | Meshes | `SelectFacesLargerThan`, `SelectFacesSmallerThan`, `SetRangeFromFace`, `BorderOnly`, `MakeCopy` (off at first) | `SelectFacesLargerThan` and `SelectFacesSmallerThan`, typed and remembered: Curva keeps typed limits per document, as every Curva command does (decision by the orchestrator, 14 Dec), and Rhino keeps them for the profile (measured 14 Dec: a range typed on one mesh shows on another mesh, and the same values show in a new document of a new Rhino process), starting at 0.9 and 1.1 of the mean area of the chosen meshes' faces (a quad is one face; measured in Rhino 8: a cube of 10 gives 90 and 110; a 10 × 20 × 30 box gives 330 and 403.333 by the same rule, not measured); both ends are taken (measured: with both limits at 100, the cube's six faces of area 100 were taken); `MakeCopy` (off at first) copies the faces and keeps each mesh whole; Curva reports "Copied N faces" (Rhino printed no message in the one MakeCopy run logged); measured 14 Dec: a cube whose six faces were all in range kept the original whole and added a copy of six faces; Curva does the same; the same numbers take the same faces in a metre and a millimetre document (measured: no unit conversion). Not here yet: BorderOnly (in my runs Rhino's Yes gave no faces for a mixed-area grid or a single quad, and once took all nine faces of a uniform grid, though other uniform-grid runs took none; no rule fits all of them) and SetRangeFromFace (it needs a face pick; not measured). After the meshes, whether selected beforehand or at the prompt, the options step asks 'Change option or press Enter to accept' with the limits and MakeCopy, and Enter runs it; a typed option name sets its value. Measured with meshes preselected; selecting at the prompt was not measured (Rhino took Last as unknown and refused All at its object prompt). Starting limits pool the faces of every chosen mesh (not measured) | partly |
| ExtractMeshFacesByAspectRatio | Select mesh (one), then the options | `AspectRatio`, `BorderOnly`, `MakeCopy` (No) | `AspectRatio` (starts at 4) and `MakeCopy`, remembered per document (Rhino keeps them for the profile). The ratio is Rhino's: a triangle's longest edge squared over twice its area; a quad takes the larger of the two triangles either side of its shorter diagonal; faces at the ratio or above are taken. A ratio every face reaches takes nothing out, and nothing found says nothing (measured in Rhino 8, 14 December). Not here yet: BorderOnly; the new mesh is not selected, as Rhino selects it | partly |
| ExtractMeshFacesByDraftAngle | Select mesh (one), then the options | `StartAngleFromCameraDir` (0), `EndAngleFromCameraDir` (89), `BorderOnly`, `MakeCopy` (No) | `StartAngleFromCameraDir`, `EndAngleFromCameraDir` and `MakeCopy`, remembered per document (Rhino keeps them for the profile). A face's angle is between its normal and the direction toward the camera of the last-used view (from above when there is no view), both ends included. A range every face fits takes nothing out, and nothing found says nothing; with `MakeCopy` the copy may be the whole mesh (measured in Rhino 8, 14 December). Not here yet: BorderOnly; the new mesh is not selected, as Rhino selects it | partly |
| ExtractMeshFacesByEdgeLength | Select mesh (one), then the options | `SelectFaces` (ShorterThanEdgeLength, LongerThanEdgeLength), `EdgeLength`, `SelectEdge`, `BorderOnly`, `MakeCopy` (No) | `SelectFaces`, `EdgeLength` and `MakeCopy`, remembered per document (Rhino keeps them for the profile). A face fits when any one of its edges is at most, or at least, the length. A length every face fits takes nothing out, and nothing found says nothing; with `MakeCopy` the copy may be the whole mesh (measured in Rhino 8, 14 December). `EdgeLength` starts at 1, as Rhino's own starting value is not known. Not here yet: SelectEdge and BorderOnly; the new mesh is not selected, as Rhino selects it | partly |
| ExtractDuplicateMeshFaces | Meshes | `SelectAllDuplicates` (off at first), typed at the prompt | `SelectAllDuplicates`, typed and remembered per document (Curva keeps typed options per document, as every Curva command does; Rhino keeps them for the profile). Off takes out all but the last copy of each group of faces with the same corners (measured in Rhino 8: three alike gave a new mesh of two faces and the original kept six of eight; two alike gave one face taken); Yes takes out every copy in each group (measured: three alike gave a new mesh of three faces, and the original kept five of eight). Nothing found reports "Extracted 0 faces" and changes nothing (measured). Two meshes each give their own new mesh (measured: "Extracted 2 faces from mesh 1." and "Extracted 1 face from mesh 2."); Curva reports one total, "Extracted N faces.", not one message per mesh. The prompt shows the option, and Enter runs the command: meshes selected beforehand run at once (measured). Not measured: whether the new meshes end up selected (the originals do not, in Rhino); the option names and prompt wording on screen (measured headlessly only) | partly |
| ExtractMeshEdges | Select mesh | `ExtractBy` (Unwelded, BreakAngle, Naked), `GreaterThanAngle` and `LessThanAngle` (typed in and accepted; not in the recorded prompt), `JoinResults` (No) | `ExtractBy` (Unwelded, BreakAngle, Naked), `GreaterThanAngle` and `LessThanAngle` (0 to 180, offered with BreakAngle), `JoinResults`. The edges go out as lines and polylines on the current layer and the mesh stays. The join goes only through points where two edges meet, where Rhino's also goes through points where three meet; the output is not selected afterwards, as Rhino selects it | partly |
| ExtractNonManifoldMeshEdges | Select mesh (one; picking it runs the command) | `ExtractHangingFacesOnly` (No), `MinimumFaceCount` (3, the least it takes) | Both options, remembered per document (Rhino keeps them for the profile). Takes the faces on edges shared by at least `MinimumFaceCount` faces into a mesh of their own; with `ExtractHangingFacesOnly`, only those with a naked edge. A mesh that would be taken whole is left as it is, with no message (measured in Rhino 8, 14 December). Rhino leaves the new mesh selected, which was not checked in Curva, and a number under 3 is read as 3 where Rhino refuses it | partly |
| MeshToNURB | A mesh | TrimTriangularFaces (on at first, measured), UseNgons | `TrimTriangularFaces` `UseNgons` (both on at first, measured); one surface per face, sewn into a polysurface (a solid when the mesh is closed); the mesh stays. As measured in Rhino 8: quads are untrimmed bilinear surfaces; triangles trimmed flat ones, or with TrimTriangularFaces off untrimmed bilinear surfaces with one side shrunk to the first corner (still a solid); a face of more than four corners one trimmed flat surface, or with UseNgons off its triangles | done |
| MeshBooleanUnion | Meshes; Enter | none | the meshes become one, replacing them; meshes that do not overlap are left alone, as measured in Rhino 8. Rhino leaves open results with faces missing where faces lie in one plane (two overlapping cubes: volume 1.333 where 1.5 is right); Curva's come out closed. Open meshes are refused | done |
| MeshBooleanDifference | Meshes to cut from; Enter; meshes to cut with; Enter | `DeleteInput` (at the second step, on at first; off keeps the cutters, measured) | `DeleteInput` (on); each mesh is cut on its own and replaced; meshes the cutters miss are left alone, as measured in Rhino 8. Rhino also cuts with an open mesh, leaving an open result; Curva refuses open meshes | done |
| MeshBooleanIntersection | First meshes; Enter; second meshes; Enter | none | each first mesh is replaced by its overlap with the second set, and the second set is deleted, as measured in Rhino 8; meshes that do not overlap are left alone. Open meshes are refused | done |
| MeshBooleanSplit | Meshes to split; Enter; meshes to split with; Enter | none | each mesh is replaced by its part outside the second set and its part inside is added; the second set stays, as measured in Rhino 8. Rhino's parts come out open where Curva's are closed. Open meshes are refused | done |
| QuadRemesh | Meshes, SubDs, surfaces or polysurfaces; Enter (a dialog in Rhino; `-QuadRemesh` takes no options and uses the dialog's choices) | TargetQuadCount (2000), TargetEdgeLength, AdaptiveSize (50), AdaptiveQuadCount (on), DetectHardEdges (on), Convert to SubD, Symmetry, guide curves | `TargetQuadCount` (2000) `TargetEdgeLength` (0 aims at the count, as in Rhino; quads come out about 1.12 times as long, as measured in Rhino 8) `DetectHardEdges` (on, a fold over 30° is kept, measured) `ConvertToSubD` (off) `Symmetry` (None, X, Y, Z and their pairs; measured in Rhino 8: its X mirrors y and its Y mirrors x, about the middle of the bounding box); the input stays and the quads are a new mesh on its layer, as measured in Rhino 8 (a 40 × 40 sphere: 1,750 quads in Rhino, 1,990 in Curva). Known differences, by the owner's choice (decision 0044, #329): no AdaptiveSize or AdaptiveQuadCount (the quads are all about one size, as quadrs 1.0.0 makes them) and no guide curves | partly |
| ApplyMesh | Select polygon mesh to apply; select target surface | none | none. As measured in Rhino 8: each point goes to the surface's point at its texture coordinates, read across the whole domain; the result is a new mesh and the original stays; a mesh without texture coordinates is refused. The mesh primitives give Rhino's texture coordinates (none for Quad and Triangle spheres, as Rhino). Rhino uses a trimmed surface's untrimmed surface; Curva takes untrimmed surfaces only for now. On a sphere Rhino makes nothing, with no message (measured by the testing stream, reason not known); Curva makes the mesh | partly |
| DupMeshHoleBoundary | Select mesh edge on hole boundary | none | none. As measured in Rhino 8: a picked edge on an open border, the outer one too, copies that whole border as one closed polyline, from the edge's lower-numbered point, on the mesh's layer. Rhino also gives it the mesh's name; here it keeps the layer only | partly |
| DupMeshEdge | Select mesh edge | `BreakAngle` (90) `All` | `BreakAngle` (90). As measured in Rhino 8: a picked naked or unwelded edge copies the run of such edges through it as a polyline on the current layer, broken where it turns by the break angle or more (at a right angle, not at a 45° bend); a welded edge inside is refused with Rhino's words. Rhino selects the copy. Its All is not here yet. Not measured: unwelded edges (which Rhino's message names), other break angles, Rhino's run direction and several picks | partly |
| SwapMeshEdge | Select mesh edge to swap | none | none. As measured in Rhino 8: the edge between two triangles is swapped for the one between their other corners, in the same mesh. Each of the two faces keeps its place in the list: it runs along the edge from one point to the other, and becomes that second point, its own far corner, then the other face's far corner. Normals stay as they were, and nothing is said when done. Only an edge between exactly two triangles that share it (welded) and run along it opposite ways swaps: Rhino's own edge swap refused a naked edge, a triangle beside a quad, two quads, an unwelded edge and faces that disagree, and it swapped a pair whose outline is not convex. Rhino asks for one edge (with two picked beforehand it asked again); Curva swaps each picked edge in turn, until a mesh-part step can be limited to one (#936). An edge it cannot swap is refused in Rhino's words, "Select a mesh edge shared by two triangles.", as the testing stream found in Rhino | partly |
| CollapseMeshEdge | Select mesh edge to collapse | none | none. As measured in Rhino 8: the edge shrinks to one of its points, which stays where it was, in the same mesh. An end on the border or with copies (unwelded) stays when only one end is; otherwise the lower-numbered end stays. The other point goes into the staying point's copy in the faces along the edge (on an unwelded box, each side's copy goes into that side's); a copy in no face along the edge moves to the staying point, so a box stays closed. The points after it are numbered down, and points no face uses then go. A triangle on the edge goes, a quad on it becomes a triangle with the joined corner last, and other faces keep their first corner; where the edge is welded at only one end, a face with two copies side by side drops the second. Normals stay as they were, and nothing is said when done (Rhino's stray "Output mesh is invalid." aside). The last face is refused with Rhino's "Cannot collapse last mesh face."; where two faces would go, Rhino leaves an empty, invalid mesh and Curva refuses too. A face that would come back to a point it already has is refused (Curva's own, not measured). Rhino asks for one edge; Curva collapses each picked edge in turn, until a mesh-part step can be limited to one (#936). Texture coordinates stay with their points, as measured. Not measured: an edge picked by clicking rather than beforehand | partly |
| SplitMeshEdge | Select mesh edge to split. Press Enter when done; Select a point on the edge. Press Enter when done, until Enter; then another edge, until Enter | none | none. As measured in Rhino 8: the points split the edge in the same mesh, sorted along it from its lower-numbered end and numbered after the mesh's points, each taking its place, normal and texture coordinates from the two ends in proportion. The faces along the edge become triangles and go after the other faces: a quad's far triangle joins its two other corners to the point nearest the middle of the edge, then each piece of the edge makes a triangle with the corner beside its first end up to that point, and with the corner beside its second end after it; a triangle's pieces all go to its third corner, and every triangle keeps its face's turning. A face with a corner that has copies (unwelded) gives each of its triangles points of its own, and points no face uses then go, so the numbering closes up as in Rhino. The pointer stays on the edge, a typed number is a distance from the edge's lower-numbered point (Rhino does nothing with a typed point), and nothing is said when done. Rhino snaps a pick near an end to the end, which alone gives faces with no area and with other points changes nothing; Curva asks again for a point at an end or beyond it. On Rhino's own box, whose faces on the edge both have copies, Rhino kept only one of two points; Curva keeps every point. Rhino asks for another edge after each edge's points; Curva asks for points on each edge picked at the first prompt in turn, until a mesh-part step can be limited to one (#936). Colours mix in proportion too, as measured (Rhino keeps them as bytes and drops the fraction; Curva keeps it). Not measured: which of two points exactly as near the middle Rhino takes | partly |
| MatchMeshEdge | Select meshes; with meshes preselected, `_-MatchMeshEdge _Enter` gave "Done." (the prompt's text is not recorded) | `DistanceToAdjust` (the distance, default the document tolerance; given with nothing selected, it sticks for the session) | The distance step, named DistanceToAdjust (Enter keeps the last one; first the document tolerance). As measured in Rhino 8 (metres, tolerance 0.001): two separate quads with a 0.0009 gap: the later quad's near corners moved onto the other's edge, its far corners stayed, and the two stayed separate objects with no point shared. With a 0.0011 gap nothing moved; with DistanceToAdjust 0.5 the 0.0011 gap moved. Two quads in one mesh with the same gap: the two near points moved, positions only. A triangle's long edge with another triangle's open point 0.0009 off its middle, in one mesh: 2 faces and 6 points became 3 faces and 7 points; the copy of that point is point 6, and the two new triangles (2,0,6) and (2,6,1) follow the untouched (3,4,5). Across two objects the copy went into the split triangle's object, and the other object did not change. Not measured: a split of a face that is not a triangle, a second split on a face already split, a distance of zero or less | partly |
| CollapseMeshVertex | Select mesh vertex to collapse | none | none. As measured in Rhino 8: the point goes into one of its neighbours, which stays where it was, in the same mesh, and the faces change as CollapseMeshEdge changes them with that neighbour staying. The neighbour: Rhino starts at the edge to the point's lowest-numbered neighbour (its lowest-numbered neighbour on the border, when the point is on the border); where that edge's first face runs from the neighbour to the point, that neighbour is the one, otherwise the last neighbour reached going round the point the other way, which on the border is the one on the far border edge. The point goes even into a higher-numbered neighbour and along the border, where CollapseMeshEdge would keep the lower-numbered end. The choice depends on the numbering and the order of the faces, not on distances or on where each face starts. Nothing is said when done (Rhino's stray "Output mesh is invalid." aside), and a lone face is refused with Rhino's "Cannot collapse last mesh face." Rhino asks for one point; Curva collapses each picked point in turn, and a place picked twice once, until a mesh-part step can be limited to one (#936). Unwelded meshes behave as Rhino's do, as measured on Rhino's own box and on a grid unwelded below its middle: either copy of a point picked gives the same, and a copy in no face along the edge moves to the neighbour, so the box stays closed. Texture coordinates stay with their points, as measured. Not measured: edges with more than two faces, and a point picked by clicking rather than beforehand | partly |
| CollapseMeshFace | Select mesh face to collapse | none | none. Rhino 8's help: the face's points move to a single point. Rhino's command, measured, joins all but one of them and leaves an invalid mesh ("Output mesh is invalid."); Curva follows the help, as decided from the CollapseMeshEdge precedent (6 December 2026): the face's points all go into one, which stays where it was, in the same mesh. The point that stays is Rhino's: the last of the face's corners on the border or with copies, leaving out its last corner, or else its last corner (measured on an inner quad listed from each corner, a border quad, a corner quad and an inner triangle). The others go one at a time round the face from it, each as CollapseMeshEdge collapses its edge to that point; short of the last one, the mesh is Rhino's on the inner and border quads and the inner triangle, and on every measured face, Rhino's own unwelded box included (where Rhino joined two pairs, 4 into 1 and 0 into 3), collapsing the edge Rhino leaves with that point staying gives Curva's mesh. A lone face is refused with "Cannot collapse last mesh face." (Rhino refuses a lone triangle, and asks again on a lone quad). Rhino asks for one face; Curva collapses each picked face in turn, skipping one that went, until a mesh-part step can be limited to one (#936). Not measured: a face picked by clicking rather than beforehand | partly |
| CollapseMeshFacesByArea | Meshes, then a window "Collapse mesh faces by area" (command line: "Selected N faces:") | "Select faces larger than", "Select faces smaller than", "Increment"; "Select smallest face", "Select largest face", "Set range from face" | `SelectFacesLargerThan` and `SelectFacesSmallerThan`, typed. Faces above the lower limit and at most the upper are collapsed (measured in Rhino 8 through RhinoCommon, 12 December 2026); both start at 0 in Curva, which collapses nothing (Rhino showed remembered values). Not here: the three face-picking buttons and Increment. Neighbouring quads stay as triangles, as Rhino's. Window read on screen 14 December 2026 | partly |
| CollapseMeshFacesByEdgeLength | "Select mesh" when nothing is selected, then a window "Collapse mesh faces by edge length" (command line: "Selected N edges:") | "Edge length", "Increment"; "Select edge"; "Select edges": "Shorter than edge length" (starting) or "Longer than edge length" | `SelectEdges=ShorterThanEdgeLength|LongerThanEdgeLength` and `EdgeLength`, typed. `EdgeLength` starts at 0 in Curva. The edges that pass are collapsed, as Rhino does; with longer edges Curva matches Rhino on about 7 meshes in 10. Not here: "Select edge" and Increment. Window read on screen 14 December 2026 | partly |
| CollapseMeshFacesByAspectRatio | "Select mesh" when nothing is selected, then a window "Collapse mesh faces by aspect ratio" (command line: "Selected N faces:") | "Aspect ratio" (3 "to 1"), "Increment"; "Select aspect ratio from face" | `AspectRatio`, typed, starting at 3. Triangles and quads (a square is 2). Not here: Increment and the face pick. Window read on screen 14 December 2026 | partly |
| OffsetMesh | Select meshes; offset distance (1 at first) | `SetBasePoint` `DirectionMethod` (UseVertexNormals, UserSelectedDirection) `AverageNormals` (off) `Flip` `FlipAll` `DeleteInput` (off) `Solid` (off) `BothSides` (off) `AllowDisjoint` (off) `DynamicPreview` (on) | `AverageNormals` `FlipAll` `DeleteInput` `Solid` `BothSides` `AllowDisjoint` (all off at first). As measured in Rhino 8: each point moves along the mean of its faces' normals, points at one place share one direction, so an unwelded box's corner moves along (1, 1, 1)/√3; `Solid` gives one closed mesh with a wall quad on each open edge (a 10 × 10 plane in 2 × 2 quads: 50 points, 16 quads, volume 100); a distance of 0 makes nothing. SetBasePoint, UserSelectedDirection, Flip and DynamicPreview are not here yet | partly |
| SplitDisjointMesh | Select meshes to split | none | none. As measured in Rhino 8: each mesh becomes its pieces that share no edge, in the order of their first faces; edges count as shared when their ends are at exactly the same places, so an unwelded edge holds a mesh together (unlike in Explode) and a shared corner does not. A mesh of one piece stays. Rhino also keeps the name and the selection on the pieces; here they keep the layer only, as in Explode | partly |
| RebuildMesh | Select meshes to rebuild | PreserveTextureCoordinates (off), PreserveVertexColors (off) | `PreserveTextureCoordinates` `PreserveVertexColors` (both off at first). As measured in Rhino 8: the mesh is changed in place and keeps its faces as they are, unwelded edges, duplicates and turned faces too; points no face uses, texture coordinates and colours go (unless kept), and normals are worked out again with every face counting the same. Rhino turns n-gons back into the quads and triangles under them; Curva's faces of more than four corners become triangles | done |
| MeshFromLines | Select at least three lines, connected at endpoints. Press Enter when done | `MaxSidesPerFace` (4), `DeleteInput` (No), `OutputLayer` (Current) | `MaxSidesPerFace` (3 or 4) and `DeleteInput` as measured in Rhino 8. Each closed loop of three or four lines, where every point on it is joined to exactly two lines, gives one face; open chains and loops of more sides give nothing. Points join where their coordinates are exactly equal (Rhino's join tolerance is not measured). As measured: a closed triangle gives one triangle; a closed square, and a non-planar closed four-line loop, one quad each; a closed pentagon, hexagon and octagon, and an open chain, give nothing with "Lines did not form any polygon."; a triangle loop and a square loop together give one mesh of two faces and seven vertices; MaxSidesPerFace=3 gives the triangle only; DeleteInput=Yes deletes every chosen line once a face is made, an open chain included, and nothing when no face is made. OutputLayer is not offered: the mesh goes on the current layer. Other curves in the selection are ignored (not measured). Values of MaxSidesPerFace other than 3 and 4 are not measured. | partly |
| AddNgonsToMesh | Select meshes (no prompt after a preselection) | none | none. As measured in Rhino 8: connected triangles in one plane merge into one n-gon per group. A welded 2 by 2 grid of quads (8 triangles) gave 8 faces merged into 1 n-gon, and 9 points and an 8-point boundary stayed; a pair with a corner lifted 0.0009 merged and one lifted 0.0011 did not, at the document tolerance of 0.001; triangles touching at one corner stayed apart. Curva makes a group with one boundary loop one polygon face, as it keeps every n-gon; a ring keeps its triangles, grouped with its loops, where Rhino draws its n-gon over the outer loop. Known differences: the tolerance is the document's absolute tolerance, the only one measured. Rhino's exact prompt wording was not measured; Curva's message is its own, with the same counts | partly |
| DeleteMeshNgons | Select meshes; Enter | none | none. As measured in Rhino 8: the chosen meshes keep their faces and points, and their n-gons stop being grouped. A mesh of a triangle, a quad, a pentagon and a hexagon (the last two as n-gons) kept all 9 faces and 18 points, with both n-gon records removed, and nothing was said. A mesh with no n-gons is left as it was. Curva splits each face of more than four corners into triangles, as RebuildMesh does (a pentagon gives 3, a hexagon 4), so its triangles can differ from the ones an n-gon was made of. With nothing chosen the command waits for picks, and two Enters end it. Rhino's exact prompt wording was not measured | done |
| MeshPolyline | Select closed polylines | none | none. As measured in Rhino 8: each closed polyline gives its own mesh, nested ones too, and stays; one point for each corner, sorted by x, then y, then z; two triangles fewer than corners, facing by the polyline's direction. The triangles are the constrained Delaunay ones, which match Rhino's on an L and a twisted quad; where corners lie on one circle, as a rectangle's do, Rhino's diagonal may be the other. Open polylines and curved curves are refused, as in Rhino. A polyline that crosses itself can differ: of the four corners (0,0) (4,4) (4,0) (0,3) Rhino makes one triangle and Curva two. Rhino also gives texture coordinates (the mesh's bounding rectangle over the unit square, turned in a way not worked out); Curva does not yet | partly |
| PlanarMesh | Select closed planar polylines | none | none. Probed in Rhino 8 headless on 13 December 2026, run on preselected curves (no prompt): a square of 4 and of 8 (four cells a side, 16 quads), a 3 × 2 rectangle (four cells along each side, cells 0.75 × 0.5), a 1 × 10 strip (five cells along the long side, four across), a triangle, a regular hexagon of radius 3 and a circle of radius 3 (not grids). Rhino also gives 4 × 4 on a 3 × 2 rectangle and on strips 1 × 2, 1 × 3, 1 × 4, 1 × 6 and 1 × 8; it gives 5 × 4 on 1 × 10, 7 × 3 on 1 × 20 and 8 × 2 on 1 × 40 (raw in curva-scratch). Curva's rule gives four cells a side on every rectangle, so it matches the first group and differs on the longer strips. Triangles on other outlines come from MeshPolyline's fill, so they differ from Rhino's counts. The prompt's options were not captured (the dash form blocks). Curva takes closed flat polylines only: it leaves out a circle (Rhino makes a dense, non-grid mesh of one), open curves and outlines that are not flat (Rhino not probed on those), and its message says how many it left out. | partly |
| MeshPatch | Select curves and points, then "Select holes." (Enter ends each step; the holes step takes none). Rhino's first prompt: "Select curves and points. ( AngleTolerance=15  StartingSurface  TrimBack=Yes )" | `AngleTolerance` (15 degrees), `StartingSurface` (none), `TrimBack` (Yes) | Closed flat polylines, each as an open mesh of its own on its layer: the Delaunay triangulation of its corners (ear clipping, then Lawson's flips), its faces turning as the outline does. Other curves are left out, and so are closed outlines whose corners are not all in one plane; the message says how many. As measured in Rhino 8 (13 December, document tolerance 0.001, metres): the counter-clockwise square (0,0), (4,0), (4,4), (0,4) gave an open mesh of its four points and two triangles on the diagonal from (0,4) to (4,0), with the defaults above. Not here: holes, inner points, StartingSurface, AngleTolerance, TrimBack. Not measured: outlines other than the square, more than one outline, and an outline that crosses itself | partly |
| Unweld | Select polygon meshes to unweld; angle tolerance (10 at first); Enter | `ModifyNormals` (Yes) | `ModifyNormals` (Yes at first, remembered, as Rhino). As measured in Rhino 8: each mesh comes apart in place along the edges where its faces fold by more than the angle. Round each point, faces in a row stay together when they share its vertex and turn by no more than the angle, and an edge of three or more faces parts them all. A point whose faces make one piece keeps its vertex; the others get a vertex for each piece, numbered after the kept ones, point by point, so a seam already apart is renumbered; points no face uses go. Each new vertex keeps its texture coordinate and colour and, with ModifyNormals, takes the plain sum of its faces' normals. Nothing is said when done. Rhino asks again after a typed angle until Enter; Curva takes the typed angle | done |
| UnweldVertex | Select polygon mesh or SubD vertices to unweld; no other step | `ModifyNormals` (Yes) | `ModifyNormals` (Yes at first, remembered). As measured in Rhino 8: each picked point goes, and every face round it gets a point of its own there, so the faces part at that point only, in the same mesh. The other points keep their order; the new ones follow, picked points in point-number order whatever the pick order, and round each point in the order Unweld goes round it. A point with copies (on an unwelded box) gets new points too, so it is renumbered; a corner with one face stays as it was. With `ModifyNormals` each new point takes its face's normal; texture coordinates and colours are copied. Nothing is said when done. With `ModifyNormals`=No each new point keeps the old point's normal, as measured. SubD vertices are not here yet | partly |
| MeshIntersect | "Select meshes or objects that will be converted to meshes in memory: ( Tolerance=Auto  CoplanarFaces=Polylines )", with ". Press Enter when done" once two are picked; Enter with fewer asks again | `Tolerance` (Auto at first, or Document or Zero; the help's Literal is an unknown word in Rhino 8) `CoplanarFaces` (Polylines at first, or Drop or Mesh; the help's Meshes is unknown too) | `Tolerance` `CoplanarFaces`, as measured in Rhino 8 on 6 and 7 December 2026: polylines where each pair of the chosen meshes crosses, on the current layer, the meshes kept; surfaces, solids and SubDs are meshed first, in memory only. Quads split along their shorter diagonal, as Rhino splits them, and each point is where an edge of one mesh goes through the other, so points in a straight row stay; where a third mesh crosses a polyline, it has a point there. Auto is 1e-7 (Rhino took sheets 1e-8 apart as lying in one plane, 1e-6 apart not), Document the model's tolerance, Zero none. Polylines outlines where faces of two meshes overlap in one plane, with a point wherever an edge crosses the outline; Drop leaves those faces out. "A total of N intersections were computed." Where Curva differs: Mesh makes a mesh of the overlap, as Rhino's help says, where Rhino 8 made none; Rhino's polylines start and run in no order found, while Curva's closed ones start at their point furthest along x, then y, then z, and go to its lesser neighbour, and open ones run from their end further along; where three meshes meet, Rhino 8 turns two polylines through a point on neither mesh; where two meshes lie exactly in one plane, Rhino 8 also gives the edges both have there; Rhino's warning that unwelded meshes need a cleanup is not given; surfaces are meshed with the settings meshing last used | done |
| MeshSelfIntersect | "Select meshes or objects that will be converted to meshes in memory: ( Tolerance=Auto  CoplanarFaces=Polylines ):" | `Tolerance` (Auto at first, or Document or Zero) `CoplanarFaces` (Polylines at first, or Drop or Mesh) | `Tolerance` `CoplanarFaces`, as measured in Rhino 8 on 13 and 14 December 2026 on small meshes: polylines where the faces of one mesh cut through each other, on the current layer, the mesh kept; "A total of N intersections were computed.", N being the polylines made, even when 1; faces of two separate meshes are never compared; quads split along their shorter diagonal, the tie to corners 0 and 2; a coplanar overlap gives a closed outline with Polylines, and nothing with Drop or Mesh (Rhino 8 made no overlap mesh); Document is the model's tolerance, Zero none, and Auto is 1e-7 as for MeshIntersect (a gap of 0.0003 gives a cut at Document only). Where Curva differs: an ngon is split by ear clipping, where Rhino cuts it through the triangles it is made of; polylines start and run in Curva's order, not Rhino's; surfaces are meshed with the settings meshing last used | done |
| MeshSplit | "Select objects to split ( Tolerance=Auto  CoplanarFaces=Keep  CreateNgons=Yes  DiscardUnsplitMeshes=Yes )", with ". Press Enter when done" once one is picked; Enter; "Select cutting objects ( CoplanarFaces=Keep  CreateNgons=Yes  DiscardUnsplitMeshes=Yes )", with "  PermitSplittingInputsWithEachOther" when two or more are to be split, and IP; Enter | `Tolerance` (Auto at first, or Document or Zero) `CoplanarFaces` (Keep at first, or Drop) `CreateNgons` (Yes at first) `DiscardUnsplitMeshes` (Yes at first) `PermitSplittingInputsWithEachOther` (at the second prompt, which then offers Tolerance too) | `Tolerance` `CoplanarFaces` `CreateNgons` `DiscardUnsplitMeshes` `PermitSplittingInputsWithEachOther`, as measured in Rhino 8 on 7 December 2026: each mesh is cut into pieces along where the cutters cross it and where their faces lie on it, the pieces taking its place on its layer, the cutters kept. Cutters may be meshes, surfaces, solids and SubDs (meshed in memory) and curves, which cut as walls standing on them along the construction plane's Z. Faces are split into triangles as Rhino splits them (quads along their shorter diagonal), so a cutter's diagonals cut too; a welded mesh's pieces share the points along the cut, while unwelded faces get their own. Where faces of a cutter lie on the mesh, it is cut round where they overlap and along the edges both have there, so two sheets lying on each other cut along their shared diagonal. Auto is 1e-7, Document the model's tolerance, Zero none; Keep and Drop split the same, as in Rhino 8; with CreateNgons each part of a cut face is one face where it can be, without it its triangles; DiscardUnsplitMeshes=No gives back a mesh cut only partway too; PermitSplittingInputsWithEachOther lets the meshes to split be chosen as cutters, each cut by the others. New points are numbered as Rhino 8 numbered them where a flat cutter crossed a flat mesh. "One mesh was split into a total of N meshes."; "No meshes were split. Try setting DiscardUnsplitMeshes=No to get the intermediate results." Where Curva differs: IP is not offered; the pieces come in the order of their first faces, where Rhino's follow no order found, and where boxes were cut Rhino numbered new points in other orders; a part of a face with a cut ending inside it is left as its triangles, where Rhino keeps one n-gon, and Rhino put such a cut's ends 0.0002 short of the cutter's; the pieces after the first keep the mesh's layer but not its name and colour (waiting on [#1063](https://github.com/curva3d/curva/issues/1063), in features' recipe run); Rhino's walls from curves add points beside Curva's; Rhino's warning that unwelded meshes need a cleanup is not given; the message for several meshes was not measured; surfaces are meshed with the settings meshing last used | partly |
| SplitMeshWithCurve | Select meshes; select curves; Enter | none | none. Probed in Rhino 8 headless on 13 December 2026 with the dash form, -_SplitMeshWithCurve, selecting the mesh and the curve by id and then _Enter (no prompt). Before the cut Rhino splits each quad along its shorter diagonal, or where the two are equal from the quad's first corner to its third. So a 2 × 2 quad grid cut by the line from (-1, 3) to (5, 3) gives two all-triangle pieces: 8 vertices and 6 triangles above, 11 vertices and 10 triangles below. Curva splits the quads the same way before the cut, so it gives the same counts. Rhino moves an open cut's ends that lie outside the mesh to the nearest boundary point and runs the cut between them; Curva does the same, and a cut through a vertex splits there (cases A, B, D, E, F and G of the same raw file have their points checked in the tests). Raw in curva-scratch (item26-splitmeshwithcurve-hypothesis-raw.txt). Curva's split is for flat meshes and curves in their plane; a curve that ends inside the mesh or runs along one of its edges is refused | partly |

## Picking in the viewports

These aren't commands, but they are checked against Rhino 8 the same way.

- **What a click can pick.** Measured in Rhino 8 on 6 December 2026, with Rhino's own pick, alike in
  Wireframe, Shaded, Ghosted and Technical:
  - every object whose curves or edges come within the pick box;
  - every object with a face under the pointer, however far behind.

  So a surface lying on a box's face comes with the box, a box behind another comes with it, and a curve
  lying on or floating above a surface comes with the surface. Boxes, flat surfaces and lines were
  measured; Curva treats meshes and SubDs as it does surfaces. Curva lists the ones it finds through
  their lines first, nearest the pointer first, then the ones it finds through their faces, front first.
  Rhino's pick box reached 10 pixels each way from the pointer on the machine measured
  (`MousePickboxRadius`); Curva's reach is 6.
- **The selection menu (#530).** A click where several objects could be meant lists them, as Rhino's menu
  does. Tab moves through the menu, Enter, Space or a click takes the entry, and Escape or None leaves
  the selection as it was.
- **Tab over several objects (#1005).** This goes beyond Rhino, at the owner's request. With the pointer
  resting over several objects and no menu open, each Tab selects the next of them, as a click on it alone
  would, and goes round to the first after the last. Rhino has no such key: there a click opens the menu,
  which Curva keeps too.

  Tab keeps its other meanings in these cases:
  - something is typed, so Tab completes the command name;
  - a step asks for anything but objects, such as a point, edges or faces;
  - the pointer is over one object or none. Then Tab runs SubDDisplayToggle if no command is running.
## Architecture (architecture stream)

Not in Rhino itself; the nearest are VisualARQ's `vaWall` and `vaDoor`. Spec: `docs/specs/opo-walls-and-doors.md`.

| Command | Rhino's steps | Rhino's options | In Curva | Status |
|---|---|---|---|---|
| Wall | (VisualARQ `vaWall`) Start point; next points; Enter ends | (VisualARQ) `Style` `Alignment` `Height` `Close` `Undo` | `Height` (3000 mm) `Alignment` (Centre, CoreCentre, LeftFace, RightFace, LeftCore, RightCore) `Flip` `Offset` `BaseOffset` `Type` `ToLevelAbove` (Yes; with a level above, the wall reaches it) `Chain` (Yes; No ends after one wall) `Close` `Undo`. One wall object for each straight side, joined at corners by OPO; the preview is the real wall. | partly |
| WallRectangle | (VisualARQ `vaWall`, `Rectangle` option) First corner; opposite corner | (VisualARQ) `Style` `Alignment` `Height` | `Height` `Alignment` `Flip` `Offset` `BaseOffset` `Type` `ToLevelAbove` (Yes; with a level above, the wall reaches it). Four wall objects joined all round, counter-clockwise so the build-up's left side is inside; the preview is the real walls | partly |
| WallFromCurves | (VisualARQ `vaWall`, `FromCurves` option) Select curves; Enter | (VisualARQ) `Style` `Alignment` `Height` `DeleteInput` | `Height` `Alignment` `Flip` `Offset` `BaseOffset` `Type` `ToLevelAbove` (Yes; with a level above, the wall reaches it) `DeleteInput`. A wall object along each straight side of each line or polyline, a closed one joined all round; other curves are left, as curved walls wait for OPO | partly |
| WallSetPath | (VisualARQ `vaWall`, `SetPath` option) Pick a wall; pick a line or polyline | (VisualARQ) | none | The wall follows the picked line or polyline, its path set from the curve; curved walls wait for OPO | partly |
| Door | (VisualARQ `vaDoor`) Pick a wall and a point on it | (VisualARQ) `Style` `Width` `Height` `Flip` | `Width` (900 mm) `Height` (2100 mm) `Hinge` (Left, Right) `Opens` (In: towards the pointer's side; Out). Follows the pointer along the nearest wall, cut in, swing showing; a typed number is the distance from the nearer end. The door belongs to its wall and slides along it. One door type so far | partly |
| Slab | (VisualARQ `vaSlab`) Pick closed curves | (VisualARQ) `Style` `Thickness` `Alignment` | Click the corners and press Enter, or `Curves` to pick closed polylines (one inside another is a hole). `Offset` up or down from the height drawn on, `Reference` (Top, CoreTop, Bottom), `Undo`. OPO's 290 mm build-up | partly |
| Levels | (VisualARQ `vaLevels`) Opens the levels manager | none | Opens the Levels panel: add, rename, set the height, delete, and choose the level new walls are drawn on. | partly |
