# Parity: walls

Checked on 15 December 2026 against VisualARQ's public help, descriptions 01, 03, 04, 06, 22 and 23, and the code and tests
of Curva Lite. Curva Lite itself was not tried by hand. `Undo`, `Close` and the use of selected curves were checked again later that
day, in the code and tests of the working tree.
"Tried" below means tried in VisualARQ 3.2 on 15 December 2026, by script in a new file with its first styles.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO**, **unsure** (why).
"Not in description" means `docs/behaviour` leaves it out. "Needs the mouse" means it could not be tried by script.

## Commands and buttons

| VisualARQ | Curva Lite | Status |
|---|---|---|
| Wall | `Wall`, `DrawingTests.ARunOfWallsIsJoinedAndOneUndoTakesAllBack` | **done** |
| Wall styles | `WallStyles`, `StyleTests.TheCommandOpensItsWindowAndOkOrCancelDecides` | **done** |
| From curves, as a button | its own button, `ToolbarTests.AButtonMakesItsObjectFromWhatIsPicked` | **done** |
| Set path | `WallSetPath`, `EditToolTests.AWallTakesThePathOfACurve` (straight curves only) | **differs** |
| Turn around | `FlipDirection`, `EditToolTests.FlippingAWallSwapsItsEndsInOneStep` | **done** |
| Extend | `WallExtend`, to Curva Lite slabs only, core tests `extend.rs` | **differs** |
| Unextend | `WallUnextend` and the arrow at the top; core tests `extend.rs` | **differs** |
| From solid | `WallFromSolid` | **done** |
| Set custom solid | `WallSetCustomSolid` | **done** |
| All toolbar and menu entries | those of the commands that exist, see `00-toolbar-and-menu.md` | **differs** |

## Ways of making it

### 1. Point to point (how the command starts)

1. The insert dialog opens. Choose the style and the options.
2. Click the start point.
3. A live dimension shows the length. Click the end point, or type coordinates, a length or an angle.
4. The next wall starts at the end of the last one. Go on clicking.
5. Enter or a right click: the command asks for a new start point, which does not join the last wall.
6. Enter again ends the command.

- A run of walls, each its own object, and a new start after Enter — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`Wall`; `DrawingTests.ARunOfWallsIsJoinedAndOneUndoTakesAllBack`)
- `Undo` takes back the last wall, or the start when there is no wall yet, and the command goes on — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`GoingOnTests.UndoTakesTheLastWallBackWhileDrawing`)
- `Close`, from the third point on, draws the last wall to the start — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`GoingOnTests.CloseDrawsTheLastWallBackToTheStart`)
- Esc keeps what was drawn — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingTests.EscKeepsTheWalls`)
- Typed coordinates, lengths and angles — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingTests.TypedPointsWorkAsInRhinosOwnLine`)
- Live preview of the whole wall with the length beside it — **done** (`PreviewConduit.Measure`). No test looks at the dimension
- Starts on the construction plane — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingTests.AWallStartsAtTheHeightOfARaisedPlane`)
- Curved walls by clicking — the help has no such way: curved walls come from curves only

### 2. From curves

1. The insert dialog opens.
2. Choose `FromCurves`, or start from its button.
3. Select one or more flat curves of any shape. The options can be set before or after that.
4. Enter. A polyline gives one wall for each piece.

- Lines, polylines and closed polylines — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`CurveTests.APolylineGivesOneWallForEachPieceInItsDirection`, `AClosedPolylineGivesAClosedRoom`, `ALineGivesAWallWithTheSettingsAtItsHeight`)
- Options changed while the curves are selected count, with a preview — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`CurveTests.ThePreviewShowsTheWallsOfThePickedCurves`, `ItWorksWithThePanelOpen`)
- Arcs — **waits on OPO** (opo 70): skipped with a message (`CurveTests.OnlyTheArcsOfAPolycurveAreSkipped`). Tried: a polyline with arcs gives one wall for each piece
- Circles and free curves, as one curved wall — **waits on OPO** (opo 70): skipped with a message. Tried: a circle gives one closed wall, a free curve one wall. Description 04 names arcs only
- A single straight line — **differs**: ours makes a wall (`CurveTests.ALineGivesAWallWithTheSettingsAtItsHeight`). Tried: VisualARQ refuses it
- Curves selected before the command — **differs**, on purpose: ours are used as soon as `FromCurves` is chosen (`CurveTests.CurvesSelectedBeforeTheCommandAreUsedAtOnce`, `GoingOnTests.SelectedCurvesAreUsedAtOnce`). VisualARQ lets them go for walls, and uses them for slabs (tried)
- The command asks for more curves until Enter — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`GoingOnTests.ObjectsFromCurvesGoOnAsSlabsDo`). In VisualARQ this was seen for slabs only

### 3. From a solid

1. Draw a flat open base curve first, and have a closed solid.
2. Start the command from its button (right click of it is way 4).
3. Select the closed extrusion or polysurface.
4. Select the base curve. Doors and windows will sit along it.
5. The solid is now a wall.

- All of it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for a straight base curve (`SolidsTests.ASolidBecomesAWallThatADoorCuts`). A curve that is not straight is refused: walls here are straight
- The wall keeps its shape and is stretched by its arrows and by the points of the base curve, but thickness and the like do not change it — **done** in the core (`solids.rs a_wall_with_its_own_solid_is_stretched_with_its_line_and_has_no_layer_lines`); not tried in Rhino with the mouse

### 4. A custom solid for a wall that is there

1. Start the command.
2. Select the wall.
3. Select the solid that gives its new shape.
4. The wall takes that shape. It keeps its own base curve, and with it the place of its doors.

- All of it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidsTests.AWallTakesTheShapeOfASolidAndKeepsItsLineForItsDoors`)

## Command-line options and starting values

Tried: the command line has `FromCurves` at the start point, and `Undo` and, from the third point on, `Close` at the next ones. The settings below stand only in the window. Ours can all be typed (`TypedOptionTests`).

| Setting | Starting value in VisualARQ | Curva Lite | Status |
|---|---|---|---|
| Style | Its template decides | "Generic 300 mm", our own | **differs**: own styles, which the plan wants |
| Load bearing | Yes, as measured in description 01 | Yes | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`TypedOptionTests.AWallReadsYesAndNo`) |
| Height | By style, 2.7 m, as measured | 2.7 m | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingTests.AWallHasItsStartingSize`) |
| Elevation | 0 | 0 above the construction plane | **done** (same) |
| Alignment | Center | Centre | **done** (same) |
| Alignment offset | 0 | 0 | **done** |
| Cleanup radius | Automatic, half the thickness | same | **done** |
| Maximum extension | 1 m | 1 m | **done** |
| `Undo` and `Close` while drawing | off | `Undo` from the first point, `Close` from the third | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`GoingOnTests.UndoTakesTheLastWallBackWhileDrawing`, `CloseDrawsTheLastWallBackToTheStart`) |
| Isocurves, plan visibility | not in the insert panel (tried) | none | isocurves **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`); plan visibility: see its own lines |
| Last used values come back for the next wall | Yes (tried). After a restart of Rhino its own starting values are back (tried twice) | Yes, until the file closes | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind`) |

## The insert dialog

- Opens with the command, changes what is drawn, closes with it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PanelTests.TheSettingsPanelBeforeDrawingChangesWhatIsDrawn`, `TheCommandOpensItsPanelAndClosesItAgain`)
- Follows options typed on the command line — **done** (`ObjectPrompt.Ask`)
- Dockable — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen`)
- Foldable groups General, Display, Geometry, Location — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`, `AFoldedGroupStaysFoldedInTheNextWindow`)
- Preview of the style in plan and in 3D, not worked out while folded — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut`)
- Last used values — **done**, see above

## Settings in the properties panel

Tests for what is there: `PanelTests.EveryWallSettingCanBeChanged`, `PanelTests.SeveralWallsChangeTogetherInOneStep`.

### General

- Type, shown — **differs**: the title of the page says it
- Name — **done**
- Description — **done**
- Style — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`StyleTests.ChoosingAStyleInThePanelChangesTheSelectedWallsInOneStep`)
- Tag — **done**
- Load bearing — **done**

### Display

- Isocurves: density, show or hide — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object
- Plan visibility: hidden, projection, projection with what is overhead — **missing**. Starts as projection (tried). Description 31

### Geometry

- Volume, shown — **missing**. Not in description
- Area, shown: upright, along the middle of the wall — **missing**. Tried: length times height without the holes; with several walls the sum, and so for length and volume. Description 03
- Length, shown — **missing**. Not in description
- Thickness, shown — **missing**. Not in description
- Height of this wall — **done**
- Thickness of each layer of this one wall — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ReachTests.TheThicknessOfOneLayerOfOneWallCanBeTyped`, core `wall_layers.rs`)
- Top and bottom offset of each layer of this one wall — **waits on OPO** (library 154). Tried: a positive number goes up and a negative one down, at the top and at the bottom. Not in description
- Sort order, for joints of two or more walls — **differs** (`meetings.rs a_butt_lets_the_first_wall_run_through_and_the_order_swaps_them`, `the_sort_order_of_three_walls_at_square_angles_picks_who_runs_through`). Three walls with one at a sharp angle share a little space with a butt, whatever the order (`gap_a_butt_of_three_walls_at_a_sharp_angle_shares_a_little_space`, for OPO): one number for the corner, 1 for the rule of `docs/behaviour/03`, each next one the next order of the walls of the corner; set with `WallJoint`. Tried: one number for the joint, 1 to 2 for two walls and 1 to 6 for three. Description 26

### Location

- Elevation — **done**
- Path curve: a button to pick another curve — **missing**
- Start and end point, picked or typed — **unsure**: the help names them for railings, and for walls only the curve. Ours can be dragged, not typed. Needs the mouse
- Alignment: left, center, right — **done**
- Alignment offset — **done**
- Cleanup radius — **done**
- Maximum extension — **done**

### Wall joint button

1. Select all walls that meet.
2. Press the button in the panel.
3. Choose None, Miter or Butt.

- The button and the three types — **differs**: the command `WallJoint` (select the walls, then Kind and SortOrder) sets it (`WallJointTests`, `meetings.rs`: none, mitre, butt, automatic, kept apart and back). There is no page in the Properties panel yet and no button in the panel. Tried: with all walls of a corner selected, the panel has a page for the joint, with automatic as a fourth type and the start. Description 26
- Automatic: miter for the same style, butt for different styles — **differs**: both are built (`meetings.rs`, OPO `build_scene_with_joins`). Tested: the thicker wall runs through whichever was drawn first, and a corner of one style stays a mitre (`meetings.rs`). A wall with a core runs through one without, though thicker and drawn first (`meetings.rs a_wall_with_a_core_runs_through_one_without`). Not tested: finish layers without a partner (this line stays open until it is). Tried: at a butt a wall with a core goes before one without, then the thicker one, then the one drawn first; each layer of the other one stops at the layer that matches it

### Other pages

- Link to levels — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FollowLevelTests.BothSwitchesMustBeOn`)
- Link to guides — **differs**: our switch is the other way round, `Let go from guides` on a page of its own (`GuideTests.WhatWasLetGoStays`)
- Own parameters — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.AStyleHasAValueAndOneObjectCanHaveAnotherOfItsOwn`, `SeveralObjectsShowVariesAndTypingChangesAllOfThem`)
- IFC tag — **missing** (`docs/behaviour/33-export.md`)
- Section style of this one wall — **missing**

## Style settings

Window `WallStyles`. Tests: `StyleTests.TheWindowMakesRenamesChangesAndDeletesStyles`, `TheWindowRefusesWhatCannotBe`.

### The window

- Duplicate, rename — **done**
- Delete, only when no wall uses it — **done** (`TheWindowRefusesWhatCannotBe`)
- New — **differs**: a copy of the first style. VisualARQ asks in steps for the name, number of layers, the layers and the height. Not in description
- New from a Grasshopper definition — **missing**. Not in description
- Open it from a wall — **differs**: the command and a double click with Alt, Shift or Ctrl do it (`PropertiesTests.Styled`). The right-click menu does not
- Preview in plan and 3D in the window, where a layer can be clicked — **missing**. Ours previews on the walls in the model (`StyleTests.ThePreviewShowsTheLayers`)
- Changes go to all walls of the style, in one step — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`StyleTests.ChangingAStyleChangesItsWallsInOneStep`)

### The style

- Height — **missing** in the window: the style has a height, but no box to change it (`StylesDialog` against `styles.rs`)
- Total thickness, shown — **done**
- Wrapping at the ends: none, exterior, interior — **differs** (`wraps.rs a_layer_that_wraps_at_ends_covers_the_ends_of_the_layers_inside_it`): each layer says it itself (none, ends, openings, both), as in the description of the style, and not for the whole wall. OPO draws it, and the wall holds as much as before. Tried in Rhino (`StyleTests.WrappingAtTheEndsAndRoundADoorKeepsTheWallTheSameSize`: the wall keeps its volume, one solid for each layer).
- Wrapping at openings: none, exterior, interior — **differs** (`wraps.rs a_layer_that_wraps_at_openings_lines_the_hole`): the same per layer. A strip as wide as the layer lines the sides and the head of a hole with straight sides; the layers inside stop short of it. Holes with curved or slanted sides, and the strip below a raised window, are cut as before. Tried in Rhino (`StyleTests.WrappingAtTheEndsAndRoundADoorKeepsTheWallTheSameSize`: the wall keeps its volume, one solid for each layer).
- Attributes: layer, visible or not, render material, color, linetype and its scale, print color and width, section style; each by object, parent or layer — **missing**. Description 03 puts them off
- Own parameters — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.AStyleHasAValueAndOneObjectCanHaveAnotherOfItsOwn`; style windows tab Fields)

### Each layer

- Add, delete, move up and down — **done**
- Name — **done**
- Thickness — **done**
- The order — **differs**: in VisualARQ the first layer is on the right of the wall, in all of 11 walls tried, so it lists from the inside to the outside. Ours has the first layer on the left
- Type: core or normal — **differs**: ours are Core and Finish, with no effect on joints yet
- Function, for information: none, structure, insulation, finish, decoration — **missing**. Tried: starts at none. Not in description
- Wrapping of this layer: none, ends, openings, both; not for core — **differs** (`wraps.rs`): the Styles window has a column Wraps for each layer; the core is not stopped from choosing it (it does nothing for a core). Tried in Rhino (`StyleTests.WrappingAtTheEndsAndRoundADoorKeepsTheWallTheSameSize`: the wall keeps its volume, one solid for each layer).
- Top offset, so that a layer stops lower or higher — **waits on OPO** (library 154). Tried: positive is longer, negative shorter
- Bottom offset — **waits on OPO** (library 154). Tried: positive is shorter, negative longer
- Attributes of each layer, with its own hatch — **missing**. Tried: each layer showed the hatch of its own Rhino layer, or that of the wall with "by parent", in plan, live section and drawings

## Control points and arrows

- Start and end point: stretch and turn — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.DraggingAnEndPointStretchesAndTurnsAndUpdatesCornersAndDoors`, `MouseTests.AnEndPointCanBeDraggedWithTheMouse`)
- Side arrows: longer or shorter without turning — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.DraggingASideArrowStretchesWithoutTurning`)
- Arrow up: height — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.DraggingTheTopArrowChangesTheHeight`)
- Arrow down: the height of the path — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.DraggingTheBottomArrowMovesTheWallUp`)
- No up and down arrow in a view from above — **unsure**: no test looks at it
- Points of a curved path — **waits on OPO** (opo 70), as there are no curved walls
- Arrow to unextend, at the middle of the top of an extended wall — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ReachTests.TheArrowOfAnExtendedWallLetsGoOfIt`)
- They come on when one wall is selected — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.SelectingAWallOrDoorShowsItsControlPoints`)
- Rhino's own commands and keys for control points, for one or several walls — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for `PointsOn`, F10 and `PointsOff` (`ReachTests.TheControlPointsOfSeveralObjectsShowWithPointsOnAndMoveTogether`); points picked with Shift move together, arrows one at a time. Rhino's grips on a block do not exist, so only ours show

## Edits and other commands

### Set path

1. Select the wall.
2. Select the new curve: flat and without a kink. Tried: a free curve and a circle go, a polyline with a corner is refused, a line cannot be selected.
3. The wall takes its shape and place. Doors and windows go to the nearest point of it (tried).

- All of it — **missing**

### Extend

1. Select one or more walls. Enter.
2. Choose `Top`, `Bottom` or `Unextend`. Enter gives `Top` (tried).
3. Select what they reach: surface, polysurface, wall, stair, slab or roof; several are possible. Enter.

- The steps — **missing**
- The edge follows the shape of what is above or below; what is not covered keeps its height (tried, with a step) — **missing** where it is level, **waits on OPO** (library 152) where it slopes or steps
- It changes when the other object changes (tried) — **missing**
- Several at different heights; the lower one where two lie above each other; also to make it shorter (tried) — **missing**
- Deleting the other object gives back the own height — **missing**

### Unextend

1. Choose the `Unextend` option of the extend command, or the button.
2. Select extended walls, or choose `All` (tried). Enter.

- The command — **missing**
- The arrow, dragged down — **missing**

### Shared edits

- Move, rotate, mirror, copy with and without doors — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.ChangingWallsAndDoorsTogetherKeepsEverything`, `ChangingOnlyAWallTakesItsDoorsAlong`, `CopyingOnlyAWallCopiesNoDoors`)
- Scale — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.ScalingAWallKeepsItsThicknessAndItsDoorSize`)
- Explode — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.ExplodingMakesOrdinarySolids`)
- Flip — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`EditToolTests.FlippingAWallSwapsItsEndsInOneStep`, core `edit_tools.rs`). Tried: the wall stays in place, its layers change sides, alignment left becomes right, and doors do not change
- Split, with points or curves — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for points (`EditToolTests.SplittingAtAPointMakesTwoWalls`), curves by the crossing in the view **unsure**: no Rhino test.  Tried with curves: both parts keep name, tag, style and height, and a door goes with the part that has its middle. With points it failed in VisualARQ, in four tries
- Fillet with radius 0 to join two walls at a corner — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`EditToolTests.TwoWallsMeetInACornerWithAFilletOfNoRadius`); with a radius **waits on OPO**
- Add, subtract and extract solids — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidsTests`)
- Interferences — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidsTests`)
- Fillet, also with radius 0 to join two walls at a corner — **missing**
- Select all walls, same style — **missing**

## With other objects

### Other walls

- Joined by themselves within the cleanup radius and the maximum extension — **done** (`behaviour.rs a_gap_of_both_radii_together_closes_and_the_lines_stay`)
- Walls that cross share no space — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`CrossingTests.TheWallDrawnFirstRunsThrough`)
- Only where both walls are, in height — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`WallHeightTests`, `heights.rs`)
- Core layers join core layers at a T and at a crossing — **done** (the engine since `4025b64`): `layers.rs at_a_t_joint_the_core_stops_at_the_other_core`, `at_a_crossing_the_first_core_runs_through`, `gap_the_cores_of_walls_with_opposite_layers_meet_in_a_mitre`. Where three or more walls end in one point OPO fills the gap (its #117); `layers_share_no_space_where_walls_meet`
- Normal layers join normal layers after that — **missing**: the joints of OPO look only at the core
- Walls of different thickness make a clean corner — **done**: `layers.rs walls_of_two_thicknesses_make_a_clean_corner`, `styles.rs the_finishes_run_round_a_corner_of_walls_with_opposite_layers`. Tried: between styles the thicker wall runs through
- No line between layers with the same hatch — **differs**: ours goes by the same style, not by layer (`JointTests.WallsOfDifferentStylesKeepTheLine`). Tried: only between two cores, and the colour of the hatch does not count

### Openings

- Doors, windows and openings near the path cut the wall — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingTests.ADoorNearAWallGoesIntoItAndCutsIt`)
- In a curved wall — **waits on OPO** (opo 70). Tried once: the door stays straight with parallel sides and sits on the chord, so its middle is a little inside the path

### Columns, beams, slabs, roofs, stairs

- A column takes its volume out of the wall — **waits on OPO** (opo 68): both stay whole in 3D. In plans the wall's lines inside the column are left out (`ColumnCoverTests`). Tried: from normal and from core layers
- A beam that touches: no line where cut the same — **missing**. Tried: both stay whole in 3D
- Core layers of a slab win from the normal layers of the wall — **waits on OPO** (opo 68). Tried. A roof does not cut a wall nor a wall a roof, with any mix of core and normal (tried about 6 times), though the help says so
- Core layers of the wall win from core layers of a slab — **waits on OPO** (opo 68). Tried in both orders; the help says the opposite
- Normal layers of a wall and of a slab both stay whole — **done** (`slabs.rs slabs_and_walls_leave_each_other_whole`). Tried in both orders
- Core layers of the wall win from normal layers of a slab — **waits on OPO** (opo 68). Tried
- No line between wall and slab layers that are cut the same — **missing**
- Walls and stairs both stay whole, as ours do — **done**, without a test. Tried once for a stair with a slab, once each for a normal and a core layer; the help says that they cut each other
- A curtain wall and a beam leave the wall whole, as ours do — **done**, without a test. Tried

The rules are in `docs/behaviour/27-how-objects-cut-each-other.md`.
In VisualARQ a style that changes between core and normal does not redo all cuts of objects that exist (tried).

## In plans, sections and drawings

- Cut in floor plans and live sections, with the lines of the layers — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`JointTests.LayerLinesRunOn`, `LiveSectionTests`)
- Joined walls have one outline in plan and section drawings — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`JointTests.JoinedWallsHaveOneOutline`, `ASectionHasNoLineBetweenJoinedWalls`)
- Layers in the drawing — **done** (`drawings.rs the_layers_of_a_wall_show_in_a_plan_and_in_a_section`)
- A hatch, color and line for each layer — **missing**
- Wall above the cut shown dashed (plan visibility) — **missing**

## Missing, in order of importance for an architect

1. Curved walls, from arcs and free curves (opo 70).
2. Walls and slabs that cut each other by core and normal layers (opo 68), and columns that cut walls.
3. Wall joint: none, miter or butt, and butt by itself between different styles. Then the sort order (opo 69).
4. A hatch, material and line for each layer, and no line where hatches are the same.
5. Extend to a slab or to a level plain surface or solid, and unextend. A sloping face, a stair, a roof and another wall wait on OPO.
6. The height in the wall style, and length, area, volume and thickness in the panel.
7. Fillet, split, flip and set path.
8. Wrapping at ends and openings is built, per layer; core to core at a T is done.
9. Thickness of each layer of one wall, and its top and bottom offset (library 154).
10. Walls from solids.
11. `Undo` and `Close` while drawing.
