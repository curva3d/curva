# Stairs: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"as tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/12-stairs.md`. Core: `stair.rs`, `stair_layout.rs`, `opo_stair.rs`, `stair_view.rs`. Tests: `stairs.rs`,
`StairTests.cs`, `StairStyleTests.cs`, `StairViewTests.cs`, `StairSharingTests.cs`. Gaps in OPO's stair are in library issue 138.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to draw a stair | **done** | `Stair`. `OneFlightHasTheFewestComfortableStepsOnItsOwnLayer` |
| Button Stair on the Objects toolbar, left click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Stair Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Toolbar Stairs of its own: Stair, Stair Styles, Spiral Stair, Clearance Contour | **differs** | Without Spiral Stair; with Clearance Contour. `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Menu Stair: Stair, Spiral Stair, Clearance Contour, Stair Styles | **differs** | Without Spiral Stair; with Clearance Contour. `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command for stair styles | **done** | `StairStyles`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Button Spiral Stair | **missing** | In the description under Later |
| Button and command Clearance Contour: free height and slab thickness are typed; closed curves at the top of the stair | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `the_clearance_contour_is_the_hole_that_a_stair_needs`, `StairExtrasTests.TheClearanceContourIsAClosedCurveAtTheTopOfTheStair`. No starting values: to try in VisualARQ |
| Command to cut the hole for a stair in a slab | **done** | `SlabSubtractStair`. `ASlabGetsAHoleWithTwoMetresFree` |
| Its button on the Slabs toolbar, and menu Slab > Subtract Stair Clearance | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |

## Ways of making it

### 1. Straight flights with landings

Steps in VisualARQ:

1. Start the command. The insert panel opens. Pick the style and the other settings.
2. Click the insertion point, at the foot. The option `Spiral` is there at this stage.
3. Click a point for each flight. A click sets its direction, and where the stair turns. A landing joins two flights.
4. Enter or right click finishes. Two points are the least.

The length follows from the height, the tread and the number of steps, not from the clicks.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Pick style and settings first, and change them while drawing | **done** | `Stair` opens the panel. `ItWorksWithThePanelOpen` |
| Click the foot | **done** | Prompt "Start of stair, at its foot". `OneFlightHasTheFewestComfortableStepsOnItsOwnLayer` |
| Click more points; each starts a new flight with its own direction | **done** | Prompt "End of flight". `ClicksSayWhereTheFlightsStopAndTurn` |
| Any number of flights | **done** | Until the steps are used up. `three_flights_turn_back` |
| Flights are joined by landings | **done** | `two_flights_meet_at_a_landing` |
| Two flights in one line with a landing between them | **waits on OPO** | OPO makes no landing in a straight line. Library issue 138, point 3 |
| A turn of 120 degrees or more at one landing | **waits on OPO** | Refused with a message. OPO cannot make it (`docs/architecture.md`). Library issue 150 |
| Enter finishes; the last flight takes the steps that are left | **done** | `EnterFinishesWithTheStepsThatAreLeft` |
| The command ends by itself when all steps are used | **unsure** | Ours does. The help does not say: to try in VisualARQ |
| Live preview of the whole stair while you click | **done** | `ThePreviewShowsTheWholeStair` |
| It stands on the construction plane | **done** | The elevation is added to it. The help does not say so: to try in VisualARQ |

### 2. Spiral stair

Steps in VisualARQ:

1. Start Stair and choose `Spiral`, or use the button or menu Spiral Stair. The insert panel changes: it now shows Turning angle, Radius and Clockwise.
2. Click the insertion point and the next point. Which point is which: to try in VisualARQ.
3. The stair is made. It cannot be changed into a straight one later, or the other way round: you draw it again.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Spiral stair from a button or an option | **waits on OPO** | OPO's `stair-spiral` is only planned. Library issue 146. `docs/behaviour/34` |
| Turning angle, at most 360 degrees | **waits on OPO** | Library issue 146. Starting value: to try in VisualARQ |
| Radius | **waits on OPO** | Library issue 146. Starting value: to try in VisualARQ |
| Clockwise, yes or no | **waits on OPO** | Library issue 146. Starting value: to try in VisualARQ |
| More than one full turn needs a second spiral on top | **waits on OPO** | Library issue 146 |

### 3. Balanced stair: winders instead of landings

Steps in VisualARQ: in Stair Styles set Type to Balanced; then draw as in way 1. Where the stair turns, the steps fan out and the
tread is measured on the middle of the steps.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Type Balanced: no landing at a turn, the steps turn with it | **waits on OPO** | Tried: with the pinned OPO, an object with `corners=winders` fails ("winder_soffits has no exact geometry yet", the loft step), so nothing was built. OPO has simple winders now: `corners`, `winders`. Steps of equal depth on the middle line: library issue 146. `docs/behaviour/34` |

### 4. From a Grasshopper definition

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A style made by Grasshopper | **missing** | Not in description |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Spiral | **waits on OPO** | Library issue 146 |
| Start style | **unsure** | Ours: Concrete 150 mm. VisualARQ: to try in VisualARQ |
| Start height | **unsure** | Ours: up to the next level, or 3 m. VisualARQ 3.2, as tried: 3000 mm. With a next level: to try in VisualARQ |
| Start width | **done** | 1 m, as tried in VisualARQ 3.2 |
| Start alignment | **done** | Centre, as tried in VisualARQ 3.2 |
| Start step count | **done** | 15, as tried in VisualARQ 3.2 for 3 m. `ANewStairStartsWithFifteenSteps`. With risers above 300 mm ours takes more steps, and below 50 mm fewer: `a_new_stair_is_never_refused_for_its_height`. Such heights: to try in VisualARQ |
| Start tread | **done** | 250 mm, as tried in VisualARQ 3.2. `ANewStairStartsWithFifteenSteps` |
| First step number | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Starts at 1; zero and negative numbers work. `the_first_step_number_is_one_unless_it_is_set_and_can_be_zero_or_negative`, `StairExtrasTests` |
| Free height when cutting a slab | **done** | No starting value, as tried in VisualARQ 3.2. `TheFreeHeightHasToBeTyped` |
| Free height and slab thickness for the clearance contour | **missing** | Starting values: to try in VisualARQ |

## The insert dialog

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A panel opens when the command starts and closes when it ends | **done** | `Stair`. `ItWorksWithThePanelOpen` |
| It shows every setting of the object | **differs** | Only the settings marked done below. Sizes of the finished object are empty in it |
| Each setting is also an option on the command line, such as `Height=3` | **done** | `SeveralOptionsWorkTogetherAndBetweenPoints`, `AnOptionWithoutAValueStillAsks` |
| The panel can be docked | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen` |
| Groups that fold open and shut: General, Display, Geometry, Location | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`, `AFoldedGroupStaysFoldedInTheNextWindow` |
| A picture of the chosen style, in plan and in 3D, which folds away | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut` |
| The settings you used last are there the next time | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` |
| It changes to other fields for a spiral stair | **missing** | See way 2 |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One page for stairs in Rhino's Properties panel, for one or several at once | **done** | `ThePanelChangesThemAndShowsWhatFollows` |
| Name | **done** | `Name`. `EveryWallSettingCanBeChanged` shows the shared text field |
| Description | **done** | `Description`, the same field |
| Style, from the list of the file | **done** | `Style`. `styles_change_every_stair_that_has_them` |
| Tag | **done** | `Tag` |
| Volume, shown | **done** | `ThePanelChangesThemAndShowsWhatFollows` |
| Height, foot to top | **done** | `Height`. Can also be left to the levels. `ItGoesUpToTheNextLevel` |
| Width, the same for every flight | **done** | `Width`. `every_setting_does_what_it_says` |
| Elevation of the foot | **done** | `Elevation`. `every_setting_does_what_it_says` |
| Alignment: left, centre, right | **done** | `TheAlignmentSaysWhichSideLiesOnThePoints`, `the_points_can_be_on_either_side` |
| Number of steps | **done** | `Number of steps`. `every_setting_does_what_it_says` |
| Tread, depth of every step | **done** | `Tread`. `every_setting_does_what_it_says` |
| Riser, shown: height divided by steps | **done** | `ThePanelChangesThemAndShowsWhatFollows` |
| Pass slope rule, on or off for this stair | **done** | Tried: VisualARQ 3.2 has the switch in the style only, and so do we. Ours also asks Yes or No whether to go on, when a stair that is drawn breaks the rule; a script goes on. `StairCommand`, not tested by hand `the_panel_hears_about_steps_that_are_not_comfortable` |
| First step number in plan; starts at 1 | **done** | `the_first_step_number_is_one_unless_it_is_set_and_can_be_zero_or_negative` |
| Slab thickness at the top, to meet the floor there | **missing** | Not in description |
| Slab thickness at the bottom, to meet the floor there | **missing** | Not in description |
| Landing thickness | **waits on OPO** | Ours is thicker than the slab by a riser and the slope: 384 mm for a 150 mm slab. Library issue 138, point 1. The help names no such setting |
| Isocurve density | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description |
| Show isocurves, on or off | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description |
| Plan visibility: hidden, projection, or projection with what is overhead | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Hidden: `PlanVisibilityTests.AHiddenCurtainWallRailingOrStairIsNotSeenWhereTheFloorPlanCuts`. The three choices on a beam and a slab: `PlanVisibilityTests` |
| Show dashed the part above the cut | **differs** | Always on in ours. `AFloorPlanShowsTheLowerStepsAndTheUpperOnesDashed` |
| Link to guides, on or off | **differs** | A Guides page has it the other way round: `Let go from guides`. `a_stair_on_a_guide_moves_as_a_whole` |
| Link to levels, on or off. The level must allow it as well | **done** | `Link to level`. `AStairGoesAlongWithItsLevelAndStaysAsHighAsTheNext` |
| Section attributes of one object: fill and outline where it is cut | **unsure** | Rhino's own page can be there for our blocks; no test sets it |
| Parameters: your own fields, by object, by style or for the whole file, shown in tags, spaces and tables | **partly** (`field_kinds.rs`; style tab tried only for wall styles) | Not in description |
| IFC export, as the right IFC type by itself | **waits on OPO** | OPO's writer takes only walls and what is in them (opo-rs issue 118). `ExportToIFC` leaves the object out and says so: `ifc.rs: each_kind_that_is_not_written_is_named_in_the_message` |

### Each flight and each landing

VisualARQ lets you set these only after the stair is drawn, and only in its own properties window, not in the panel.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A flight can be steps or a flat landing | **waits on OPO** | OPO makes no landing in a straight line: library issue 138, point 3 |
| A landing can be flat or made of steps | **missing** | OPO has it for the first four turns: `corner_1` to `corner_4`. `docs/behaviour/34` |
| A landing with a straight or a curved inner edge | **waits on OPO** | Library issue 150. The description has curved landings under Later |
| A landing with a straight or a curved outer edge | **waits on OPO** | The same |

## Style settings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with all styles of this kind | **done** | `StairStyles`. `AFileStartsWithOneStyle`, `EveryValueOfAStyleCanBeChangedInItsWindow` |
| New style | **differs** | New copies the first style. VisualARQ has a wizard: name, type, steps. Not in description |
| Duplicate a style | **done** | Button Duplicate. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| Delete a style, only when nothing uses it | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Button Delete, which says why not. `StylesAreMadeRenamedAndDeleted` in `StairStyleTests.cs` |
| Rename a style | **done** | Type in Name. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| A change to a style changes every object that has it | **done** | OK makes one undo step. `ChangingAStyleChangesItsWallsInOneStep` |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function); the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too |
| A picture of the style in plan or 3D, which you can turn, zoom and click parts in | **missing** | The model shows the changes while the window is open. Not in description |
| Parts of a style in a tree, with arrows to move them up and down | **missing** | One page of values. Not in description |
| Style made from a Grasshopper definition, with a wizard of 4 steps, and editing it again | **missing** | Not in description |
| Parameters tab: your own fields, with values by style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne` (style value, then the value of one object goes first) |
| Attributes by style and by part: layer and visibility | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (layer and visibility, by style and by part) |
| Attributes: render material | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (render material) |
| Attributes: display colour, line type and scale, print colour, print width | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` |
| Attributes: section style, the fill and outline where it is cut | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (section style) |
| Each attribute can come from the object, its parent, the layer or the projection | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (by object, parent, layer, display) |
| Slab: thickness | **done** | `Slab thickness`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Slab: leave it out, or add it again | **waits on OPO** | OPO's stair always has a slab. Library issue 138, point 2 |
| Type: Default (landings) or Balanced (winders) | **waits on OPO** | Landings only. Winders fail in the pinned OPO ("winder_soffits has no exact geometry yet"); see way 3 and library issue 146 |
| Tread board: on or off, thickness | **waits on OPO** | Library issue 138, point 2 |
| Tread board: nosing, how far it sticks out | **waits on OPO** | Library issue 138, point 2. The `nosing` that OPO has is only a line in plan |
| Riser board: on or off, thickness | **waits on OPO** | Library issue 138, point 2 |
| Show the arrow in plan | **done** | `Arrow in plans`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Show the step numbers in plan | **done** | `Step numbers in plans`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Comfort rule (two risers and one tread), on or off | **done** | `Comfort rule`. `the_panel_hears_about_steps_that_are_not_comfortable` |
| Comfort rule: type the lowest and highest sum; starts at 540 and 700 mm | **done** | `the_comfort_rule_starts_on_and_its_limits_can_be_typed_in_the_style`, `the_lowest_sum_has_to_be_smaller_than_the_highest`. Ours starts with the rule on (VisualARQ off), so that files of earlier versions open unchanged |
| Material, layer, colours and fill for the slab, treads and risers apart | **missing** | Not in description |
| Start values of a style: slab, nosing, boards | **differs** | Ours: slab 150 mm, and stays so. VisualARQ 3.2, tried once: treads 25 mm, nosing 50 mm, risers 25 mm, arrow and step numbers on, balanced steps off with a radius of 200 mm |

## Control points and arrows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One point at the foot, one at the start of each flight, one at the end | **done** | `EachPointTurnsItsOwnFlight` |
| Dragging a point turns its flight; it never stretches the stair | **done** | `dragging_a_point_turns_its_flight_and_stretches_nothing` |
| The help says the points move the stair | **unsure** | In ours point 0 turns the first flight around the next point. What VisualARQ's first point does: to try in VisualARQ |
| Type an angle while dragging | **unsure** | Ours is a normal Rhino point prompt, which takes angles. No test |
| Points of a spiral stair | **waits on OPO** | Library issue 146. To try in VisualARQ |
| They show as Rhino's control points do, with F10 | **differs** | Ours show for one selected object, and for several with `PointsOn`; F10 does nothing. Not in description |

## Edits and other commands

### Subtract stair clearance from a slab

Steps in VisualARQ: run it; select the slab; select the stair; give the free height above the steps. The slab gets a hole
where the stair would have less than that height.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Select slab, then stair, then type the height | **done** | `SlabSubtractStair`. `ASlabGetsAHoleWithTheFreeHeightThatIsTyped`, `TheFreeHeightCanHaveAUnit` |
| Preview of the hole | **done** | None: no height is offered, so there is nothing to show before it is typed |
| The hole keeps the free height up to the bottom of the slab | **done** | `the_slab_gets_the_hole_that_the_stair_needs` |
| Several slabs or stairs at once | **unsure** | Ours takes one of each. The help speaks of one: to try in VisualARQ |
| The hole follows the stair afterwards | **unsure** | Ours does not: `TheHoleDoesNotFollowTheStair`. To try in VisualARQ |

### Clearance contour

Steps in VisualARQ: run Clearance Contour; select the stair; give the free height; give the thickness of the slab. A closed
curve appears at the top of the stair, to cut a slab with by hand.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A curve of the hole the stair needs, without a slab | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StairClearanceContour`. `StairExtrasTests.TheClearanceContourIsAClosedCurveAtTheTopOfTheStair` |

### Others

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Open the properties: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Stair > Properties | **missing** | Our code adds nothing to the right-click menu. Description 25 has it |
| Open its style: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PropertiesTests.Styled` |
| Open its style: long right-click, Stair > Style Properties | **missing** | Not in description |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **missing** | Not in description |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelStairs`. `SelectionTests.SelStairsSelectsOnlyStairs`; skipping hidden and locked ones is not tested |
| Add, subtract and extract solids | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SolidKindsTests.AStairTakesAndGivesBackSolids` |
| Add and remove interferences | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | same code as walls: `SolidsTests`; not tried on this kind in Rhino |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | `MovingStairs`, `RotatingStairs`, `MirroringStairs`, `CopiesAreTheSameStairAndCanBeEditedApart` |

## With other objects

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Walls, slabs and roofs with core layers cut the stair where they cross | **done** | Walls and slabs do not cut it in VisualARQ 3.2 (tried once each, normal and core), nor in ours. No test. With a roof not tried |
| The stair slab cuts the other layers of walls, slabs and roofs | **done** | The same: both stay whole |
| A railing that follows a stair | **unsure** | The help names none for either object. Draw a sloping railing by hand: `12-railings.md`. OPO's stair can make its own: `railing_left`, `railing_right` |
| A column can be extended to a stair | **missing** | See `09-columns.md` |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| In plan, steps below the cut, a cut line and the part above | **done** | `AFloorPlanShowsTheLowerStepsAndTheUpperOnesDashed` |
| Arrow and step numbers in plan | **done** | `APlanDrawingShowsBothPartsTheArrowAndTheNumbers` |
| Step numbers take the font and height of Rhino's current annotation style | **unsure** | No test of the font. Not in description |
| Treads and risers show in 3D, elevation and section, not in plan | **waits on OPO** | Library issue 138, point 2 |
| Sections and section drawings show steps and slab, filled | **done** | `ASectionShowsTheStepsAndTheSlabFilled` |
| A stair above the cut can be clicked in plan | **done** | `AStairAboveTheCutCanBeClicked` |
| A file opens without the plug-in, as blocks | **done** | `WithoutCurvaLiteAStairIsAnOrdinaryBlock` |

## Missing, in order of importance for an architect

1. Spiral stairs (waits on OPO, library issue 146).
2. Buttons and menu for Spiral Stair and Clearance Contour, with the commands.
3. Balanced stairs. Simple winders are our work now; steps of equal depth wait on OPO, library issue 146.
4. Stairs without a slab, with tread and riser boards and a nosing (waits on OPO, library issue 138).
5. Slab thickness at the top and the bottom, so that the stair meets the floors.
6. A landing in a straight flight (waits on OPO, library issue 138).
7. A landing changed into steps. A flight changed into a landing, and curved landings, wait on OPO.
11. Materials, layers, colours and fills per part.
12. The right-click menu to reach the settings, and selecting all stairs.
13. Grasshopper styles, parameters and IFC export.

Lines: 83 done, 8 differ, 15 missing, 21 wait on OPO, 10 unsure.
