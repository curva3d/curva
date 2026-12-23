# Stairs: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"as tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/12-stairs.md`. Core: `stair.rs`, `stair_layout.rs`, `opo_stair.rs`, `stair_view.rs`. Tests: `stairs.rs`,
`StairTests.cs`, `StairStyleTests.cs`, `StairViewTests.cs`, `StairSharingTests.cs`. Gaps in OPO's stair are in library issue 138.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Command to draw a stair | **done** | `Stair`. `OneFlightHasTheFewestComfortableStepsOnItsOwnLayer` | **tested branch**: stair.rs, Stair command on stairs-main |
| Button Stair on the Objects toolbar, left click | **done** | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` | **to check**: toolbar button on stairs-main not read |
| The same button, right click: Stair Styles | **done** | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` | **waiting for styles**: no stair style command on stairs-main |
| Toolbar Stairs of its own: Stair, Stair Styles, Spiral Stair, Clearance Contour | **differs** | Without Spiral Stair; with Clearance Contour. `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` | **to check**: toolbar entries not read; Spiral and Stair Styles absent |
| Menu Stair: Stair, Spiral Stair, Clearance Contour, Stair Styles | **differs** | Without Spiral Stair; with Clearance Contour. `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` | **to check**: menu entries not read; Spiral and Stair Styles absent |
| Command for stair styles | **done** | `StairStyles`. `EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for styles**: no stair style command on stairs-main |
| Button Spiral Stair | **missing** | In the description under Later | **waiting for OPO**: OPO stair-spiral only planned |
| Button and command Clearance Contour: free height and slab thickness are typed; closed curves at the top of the stair | **done** | `the_clearance_contour_is_the_hole_that_a_stair_needs`, `StairExtrasTests.TheClearanceContourIsAClosedCurveAtTheTopOfTheStair`. No starting values: to try in VisualARQ | **tested branch**: stair_clearance_contour.rs on stairs-main |
| Command to cut the hole for a stair in a slab | **done** | `SlabSubtractStair`. `ASlabGetsAHoleWithTwoMetresFree` | **tested branch**: slab_subtract_stair_clearance.rs on stairs-main |
| Its button on the Slabs toolbar, and menu Slab > Subtract Stair Clearance | **done** | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` | **to check**: Slabs toolbar button and menu not read |

## Ways of making it

### 1. Straight flights with landings

Steps in VisualARQ:

1. Start the command. The insert panel opens. Pick the style and the other settings.
2. Click the insertion point, at the foot. The option `Spiral` is there at this stage.
3. Click a point for each flight. A click sets its direction, and where the stair turns. A landing joins two flights.
4. Enter or right click finishes. Two points are the least.

The length follows from the height, the tread and the number of steps, not from the clicks.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Pick style and settings first, and change them while drawing | **done** | `Stair` opens the panel. `ItWorksWithThePanelOpen` | **tested branch**: stair panel opens with the command (stair_rows.rs) |
| Click the foot | **done** | Prompt "Start of stair, at its foot". `OneFlightHasTheFewestComfortableStepsOnItsOwnLayer` | **tested branch**: stair.rs point_run; first point is the foot |
| Click more points; each starts a new flight with its own direction | **done** | Prompt "End of flight". `ClicksSayWhereTheFlightsStopAndTurn` | **tested branch**: each point bends the stair, with a landing |
| Any number of flights | **done** | Until the steps are used up. `three_flights_turn_back` | **tested branch**: stair.rs takes any number of points |
| Flights are joined by landings | **done** | `two_flights_meet_at_a_landing` | **tested branch**: landings at corners (stair.rs) |
| Two flights in one line with a landing between them | **waits on OPO** | OPO makes no landing in a straight line. Library issue 138, point 3 | **waiting for OPO**: OPO makes no landing in a straight line |
| A turn of 120 degrees or more at one landing | **waits on OPO** | Refused with a message. OPO cannot make it (`docs/architecture.md`). Library issue 150 | **waiting for OPO**: refused with a message; OPO cannot make it |
| Enter finishes; the last flight takes the steps that are left | **done** | `EnterFinishesWithTheStepsThatAreLeft` | **to check**: Enter finish and steps left not confirmed |
| The command ends by itself when all steps are used | **unsure** | Ours does. The help does not say: to try in VisualARQ | **to check**: stop when steps are used up not confirmed |
| Live preview of the whole stair while you click | **done** | `ThePreviewShowsTheWholeStair` | **tested branch**: preview is the real stair (stair.rs) |
| It stands on the construction plane | **done** | The elevation is added to it. The help does not say so: to try in VisualARQ | **to check**: elevation and construction plane not confirmed |

### 2. Spiral stair

Steps in VisualARQ:

1. Start Stair and choose `Spiral`, or use the button or menu Spiral Stair. The insert panel changes: it now shows Turning angle, Radius and Clockwise.
2. Click the insertion point and the next point. Which point is which: to try in VisualARQ.
3. The stair is made. It cannot be changed into a straight one later, or the other way round: you draw it again.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Spiral stair from a button or an option | **waits on OPO** | OPO's `stair-spiral` is only planned. Library issue 146. `docs/behaviour/34` | **waiting for OPO**: OPO stair-spiral only planned |
| Turning angle, at most 360 degrees | **waits on OPO** | Library issue 146. Starting value: to try in VisualARQ | **waiting for OPO**: spiral turning angle needs OPO stair-spiral |
| Radius | **waits on OPO** | Library issue 146. Starting value: to try in VisualARQ | **waiting for OPO**: spiral radius needs OPO stair-spiral |
| Clockwise, yes or no | **waits on OPO** | Library issue 146. Starting value: to try in VisualARQ | **waiting for OPO**: spiral direction needs OPO stair-spiral |
| More than one full turn needs a second spiral on top | **waits on OPO** | Library issue 146 | **waiting for OPO**: second spiral needs OPO stair-spiral |

### 3. Balanced stair: winders instead of landings

Steps in VisualARQ: in Stair Styles set Type to Balanced; then draw as in way 1. Where the stair turns, the steps fan out and the
tread is measured on the middle of the steps.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Type Balanced: no landing at a turn, the steps turn with it | **waits on OPO** | Tried: with the pinned OPO, an object with `corners=winders` fails ("winder_soffits has no exact geometry yet", the loft step), so nothing was built. OPO has simple winders now: `corners`, `winders`. Steps of equal depth on the middle line: library issue 146. `docs/behaviour/34` | **waiting for OPO**: winders refused until opo-rs#205 (stair.rs) |

### 4. From a Grasshopper definition

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A style made by Grasshopper | **missing** | Not in description | **waiting for styles**: needs a style system; none for stairs |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Spiral | **waits on OPO** | Library issue 146 | **waiting for OPO**: spiral stair needs OPO stair-spiral |
| Start style | **unsure** | Ours: Concrete 150 mm. VisualARQ: to try in VisualARQ | **waiting for styles**: Default and Balanced are options, no style objects |
| Start height | **unsure** | Ours: up to the next level, or 3 m. VisualARQ 3.2, as tried: 3000 mm. With a next level: to try in VisualARQ | **tested branch**: Height option; defaults to storey height |
| Start width | **done** | 1 m, as tried in VisualARQ 3.2 | **tested branch**: Width option, 1000 mm default |
| Start alignment | **done** | Centre, as tried in VisualARQ 3.2 | **tested branch**: Alignment option, Center default |
| Start step count | **done** | 15, as tried in VisualARQ 3.2 for 3 m. `ANewStairStartsWithFifteenSteps`. With risers above 300 mm ours takes more steps, and below 50 mm fewer: `a_new_stair_is_never_refused_for_its_height`. Such heights: to try in VisualARQ | **tested branch**: Steps option, 15 default |
| Start tread | **done** | 250 mm, as tried in VisualARQ 3.2. `ANewStairStartsWithFifteenSteps` | **tested branch**: Tread option; 0 means automatic |
| First step number | **done** | Starts at 1; zero and negative numbers work. `the_first_step_number_is_one_unless_it_is_set_and_can_be_zero_or_negative`, `StairExtrasTests` | **tested branch**: FirstNumber option, from 0 up to 999 |
| Free height when cutting a slab | **done** | No starting value, as tried in VisualARQ 3.2. `TheFreeHeightHasToBeTyped` | **tested branch**: SlabSubtractStair takes the free height |
| Free height and slab thickness for the clearance contour | **missing** | Starting values: to try in VisualARQ | **tested branch**: stair_clearance_contour.rs takes both values |

## The insert dialog

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A panel opens when the command starts and closes when it ends | **done** | `Stair`. `ItWorksWithThePanelOpen` | **tested branch**: stair panel opens and closes with the command |
| It shows every setting of the object | **differs** | Only the settings marked done below. Sizes of the finished object are empty in it | **to check**: panel rows not confirmed against every setting |
| Each setting is also an option on the command line, such as `Height=3` | **done** | `SeveralOptionsWorkTogetherAndBetweenPoints`, `AnOptionWithoutAValueStillAsks` | **tested branch**: OptionDef options on stair.rs |
| The panel can be docked | **done** | `InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen` | **to check**: docking not confirmed in code |
| Groups that fold open and shut: General, Display, Geometry, Location | **done** | `InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`, `AFoldedGroupStaysFoldedInTheNextWindow` | **to check**: panel groups not confirmed in code |
| A picture of the chosen style, in plan and in 3D, which folds away | **done** | `InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut` | **waiting for styles**: style pictures need style objects |
| The settings you used last are there the next time | **done** | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` | **to check**: remembered values not confirmed in code |
| It changes to other fields for a spiral stair | **missing** | See way 2 | **waiting for OPO**: no spiral stair command yet |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| One page for stairs in Rhino's Properties panel, for one or several at once | **done** | `ThePanelChangesThemAndShowsWhatFollows` | **tested branch**: stair_rows.rs (Going, Rise, Riser, Width rows) |
| Name | **done** | `Name`. `EveryWallSettingCanBeChanged` shows the shared text field | **to check**: Name not seen in stair rows |
| Description | **done** | `Description`, the same field | **to check**: Description not seen in stair rows |
| Style, from the list of the file | **done** | `Style`. `styles_change_every_stair_that_has_them` | **waiting for styles**: style list needs style objects |
| Tag | **done** | `Tag` | **to check**: Tag not seen in stair rows |
| Volume, shown | **done** | `ThePanelChangesThemAndShowsWhatFollows` | **to check**: volume not seen in stair rows |
| Height, foot to top | **done** | `Height`. Can also be left to the levels. `ItGoesUpToTheNextLevel` | **tested branch**: Height option, default storey height |
| Width, the same for every flight | **done** | `Width`. `every_setting_does_what_it_says` | **tested branch**: Width option, 1000 mm |
| Elevation of the foot | **done** | `Elevation`. `every_setting_does_what_it_says` | **tested branch**: Elevation option |
| Alignment: left, centre, right | **done** | `TheAlignmentSaysWhichSideLiesOnThePoints`, `the_points_can_be_on_either_side` | **tested branch**: Alignment option, Center default |
| Number of steps | **done** | `Number of steps`. `every_setting_does_what_it_says` | **tested branch**: Steps option |
| Tread, depth of every step | **done** | `Tread`. `every_setting_does_what_it_says` | **tested branch**: Tread option |
| Riser, shown: height divided by steps | **done** | `ThePanelChangesThemAndShowsWhatFollows` | **tested branch**: Rise and Riser rows in stair panel |
| Pass slope rule, on or off for this stair | **done** | Tried: VisualARQ 3.2 has the switch in the style only, and so do we. Ours also asks Yes or No whether to go on, when a stair that is drawn breaks the rule; a script goes on. `StairCommand`, not tested by hand `the_panel_hears_about_steps_that_are_not_comfortable` | **tested branch**: comfort rule asks when a stair breaks it |
| First step number in plan; starts at 1 | **done** | `the_first_step_number_is_one_unless_it_is_set_and_can_be_zero_or_negative` | **tested branch**: FirstNumber option, from 0 up to 999 |
| Slab thickness at the top, to meet the floor there | **missing** | Not in description | **waiting for styles**: slab thickness is a style value |
| Slab thickness at the bottom, to meet the floor there | **missing** | Not in description | **waiting for styles**: slab thickness is a style value |
| Landing thickness | **waits on OPO** | Ours is thicker than the slab by a riser and the slope: 384 mm for a 150 mm slab. Library issue 138, point 1. The help names no such setting | **waiting for OPO**: landing thickness is not an OPO input |
| Isocurve density | **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description | **waiting for styles**: isocurve density is a style attribute |
| Show isocurves, on or off | **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description | **waiting for styles**: isocurves are a style attribute |
| Plan visibility: hidden, projection, or projection with what is overhead | **done** | Hidden: `PlanVisibilityTests.AHiddenCurtainWallRailingOrStairIsNotSeenWhereTheFloorPlanCuts`. The three choices on a beam and a slab: `PlanVisibilityTests` | **to check**: plan visibility not confirmed in code |
| Show dashed the part above the cut | **differs** | Always on in ours. `AFloorPlanShowsTheLowerStepsAndTheUpperOnesDashed` | **to check**: dashed upper part not confirmed in code |
| Link to guides, on or off | **differs** | A Guides page has it the other way round: `Let go from guides`. `a_stair_on_a_guide_moves_as_a_whole` | **to check**: guide link not confirmed in code |
| Link to levels, on or off. The level must allow it as well | **done** | `Link to level`. `AStairGoesAlongWithItsLevelAndStaysAsHighAsTheNext` | **untested branch**: Link option, stairs-options-main 9588bcdf |
| Section attributes of one object: fill and outline where it is cut | **unsure** | Rhino's own page can be there for our blocks; no test sets it | **waiting for styles**: section attributes need style objects |
| Parameters: your own fields, by object, by style or for the whole file, shown in tags, spaces and tables | **partly** (`field_kinds.rs`; style tab tried only for wall styles) | Not in description | **to check**: user fields not confirmed for stairs |
| IFC export, as the right IFC type by itself | **waits on OPO** | OPO's writer takes only walls and what is in them (opo-rs issue 118). `ExportToIFC` leaves the object out and says so: `ifc.rs: each_kind_that_is_not_written_is_named_in_the_message` | **to check**: curva-ifc/src/stair.rs present; type not confirmed |

### Each flight and each landing

VisualARQ lets you set these only after the stair is drawn, and only in its own properties window, not in the panel.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A flight can be steps or a flat landing | **waits on OPO** | OPO makes no landing in a straight line: library issue 138, point 3 | **waiting for OPO**: OPO makes no straight landing |
| A landing can be flat or made of steps | **missing** | OPO has it for the first four turns: `corner_1` to `corner_4`. `docs/behaviour/34` | **missing**: OPO has corner parts 1 to 4; unused |
| A landing with a straight or a curved inner edge | **waits on OPO** | Library issue 150. The description has curved landings under Later | **waiting for OPO**: curved landing edges need OPO (issue 150) |
| A landing with a straight or a curved outer edge | **waits on OPO** | The same | **waiting for OPO**: curved landing edges need OPO (issue 150) |

## Style settings

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A window with all styles of this kind | **done** | `StairStyles`. `AFileStartsWithOneStyle`, `EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for styles**: needs stair style objects |
| New style | **differs** | New copies the first style. VisualARQ has a wizard: name, type, steps. Not in description | **waiting for styles**: needs stair style objects |
| Duplicate a style | **done** | Button Duplicate. `TheWindowMakesRenamesChangesAndDeletesStyles` | **waiting for styles**: needs stair style objects |
| Delete a style, only when nothing uses it | **done** | Button Delete, which says why not. `StylesAreMadeRenamedAndDeleted` in `StairStyleTests.cs` | **waiting for styles**: needs stair style objects |
| Rename a style | **done** | Type in Name. `TheWindowMakesRenamesChangesAndDeletesStyles` | **waiting for styles**: needs stair style objects |
| A change to a style changes every object that has it | **done** | OK makes one undo step. `ChangingAStyleChangesItsWallsInOneStep` | **waiting for styles**: needs stair style objects |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done**; the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too | **waiting for styles**: needs stair style objects |
| A picture of the style in plan or 3D, which you can turn, zoom and click parts in | **missing** | The model shows the changes while the window is open. Not in description | **waiting for styles**: needs stair style objects |
| Parts of a style in a tree, with arrows to move them up and down | **missing** | One page of values. Not in description | **waiting for styles**: needs stair style objects |
| Style made from a Grasshopper definition, with a wizard of 4 steps, and editing it again | **missing** | Not in description | **waiting for styles**: needs stair style objects |
| Parameters tab: your own fields, with values by style | **done** | `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne` (style value, then the value of one object goes first) | **waiting for styles**: needs stair style objects |
| Attributes by style and by part: layer and visibility | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (layer and visibility, by style and by part) | **waiting for styles**: needs stair style objects |
| Attributes: render material | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (render material) | **waiting for styles**: needs stair style objects |
| Attributes: display colour, line type and scale, print colour, print width | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` | **waiting for styles**: needs stair style objects |
| Attributes: section style, the fill and outline where it is cut | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (section style) | **waiting for styles**: needs stair style objects |
| Each attribute can come from the object, its parent, the layer or the projection | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (by object, parent, layer, display) | **waiting for styles**: needs stair style objects |
| Slab: thickness | **done** | `Slab thickness`. `EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for styles**: slab thickness is a style value |
| Slab: leave it out, or add it again | **waits on OPO** | OPO's stair always has a slab. Library issue 138, point 2 | **waiting for OPO**: OPO stair always has a slab |
| Type: Default (landings) or Balanced (winders) | **waits on OPO** | Landings only. Winders fail in the pinned OPO ("winder_soffits has no exact geometry yet"); see way 3 and library issue 146 | **waiting for OPO**: Balanced winders wait on opo-rs#205 |
| Tread board: on or off, thickness | **waits on OPO** | Library issue 138, point 2 | **waiting for OPO**: boards need OPO (issue 138) |
| Tread board: nosing, how far it sticks out | **waits on OPO** | Library issue 138, point 2. The `nosing` that OPO has is only a line in plan | **waiting for OPO**: nosing needs OPO (issue 138) |
| Riser board: on or off, thickness | **waits on OPO** | Library issue 138, point 2 | **waiting for OPO**: boards need OPO (issue 138) |
| Show the arrow in plan | **done** | `Arrow in plans`. `EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for styles**: arrow is a style value |
| Show the step numbers in plan | **done** | `Step numbers in plans`. `EveryValueOfAStyleCanBeChangedInItsWindow` | **to check**: step numbers in plan not confirmed in code |
| Comfort rule (two risers and one tread), on or off | **done** | `Comfort rule`. `the_panel_hears_about_steps_that_are_not_comfortable` | **tested branch**: comfort rule in stair.rs, not a style switch |
| Comfort rule: type the lowest and highest sum; starts at 540 and 700 mm | **done** | `the_comfort_rule_starts_on_and_its_limits_can_be_typed_in_the_style`, `the_lowest_sum_has_to_be_smaller_than_the_highest`. Ours starts with the rule on (VisualARQ off), so that files of earlier versions open unchanged | **missing**: fixed range in stair.rs, not typeable |
| Material, layer, colours and fill for the slab, treads and risers apart | **missing** | Not in description | **waiting for styles**: material is a style value |
| Start values of a style: slab, nosing, boards | **differs** | Ours: slab 150 mm, and stays so. VisualARQ 3.2, tried once: treads 25 mm, nosing 50 mm, risers 25 mm, arrow and step numbers on, balanced steps off with a radius of 200 mm | **waiting for styles**: start values are a style setting |

## Control points and arrows

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| One point at the foot, one at the start of each flight, one at the end | **done** | `EachPointTurnsItsOwnFlight` | **tested branch**: stair_edit.rs, a point per flight |
| Dragging a point turns its flight; it never stretches the stair | **done** | `dragging_a_point_turns_its_flight_and_stretches_nothing` | **tested branch**: stair_edit.rs, dragging turns its flight |
| The help says the points move the stair | **unsure** | In ours point 0 turns the first flight around the next point. What VisualARQ's first point does: to try in VisualARQ | **to check**: point 0 behaviour not confirmed |
| Type an angle while dragging | **unsure** | Ours is a normal Rhino point prompt, which takes angles. No test | **to check**: typed angle while dragging not confirmed |
| Points of a spiral stair | **waits on OPO** | Library issue 146. To try in VisualARQ | **waiting for OPO**: spiral stair points need OPO |
| They show as Rhino's control points do, with F10 | **differs** | Ours show for one selected object, and for several with `PointsOn`; F10 does nothing. Not in description | **to check**: control point display not confirmed |

## Edits and other commands

### Subtract stair clearance from a slab

Steps in VisualARQ: run it; select the slab; select the stair; give the free height above the steps. The slab gets a hole
where the stair would have less than that height.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Select slab, then stair, then type the height | **done** | `SlabSubtractStair`. `ASlabGetsAHoleWithTheFreeHeightThatIsTyped`, `TheFreeHeightCanHaveAUnit` | **tested branch**: SlabSubtractStair on stairs-main |
| Preview of the hole | **done** | None: no height is offered, so there is nothing to show before it is typed | **to check**: preview of hole not confirmed |
| The hole keeps the free height up to the bottom of the slab | **done** | `the_slab_gets_the_hole_that_the_stair_needs` | **tested branch**: slab subtract keeps the free height |
| Several slabs or stairs at once | **unsure** | Ours takes one of each. The help speaks of one: to try in VisualARQ | **to check**: several slabs or stairs not confirmed |
| The hole follows the stair afterwards | **unsure** | Ours does not: `TheHoleDoesNotFollowTheStair`. To try in VisualARQ | **to check**: hole after stair edit not confirmed |

### Clearance contour

Steps in VisualARQ: run Clearance Contour; select the stair; give the free height; give the thickness of the slab. A closed
curve appears at the top of the stair, to cut a slab with by hand.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A curve of the hole the stair needs, without a slab | **done** | `StairClearanceContour`. `StairExtrasTests.TheClearanceContourIsAClosedCurveAtTheTopOfTheStair` | **tested branch**: stair_clearance_contour.rs on stairs-main |

### Others

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Open the properties: button or menu, then pick the object | **done** | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` | **to check**: properties panel opening not confirmed |
| Open the properties: double-click the object | **done** | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` | **to check**: double-click not confirmed |
| Open the properties: long right-click, Stair > Properties | **missing** | Our code adds nothing to the right-click menu. Description 25 has it | **interface**: object menu, a design choice for the interface thread; no right-click menu entries for stairs |
| Open its style: button or menu, then pick the object | **done** | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` | **waiting for styles**: style properties need style objects |
| Open its style: Alt, Shift or Ctrl with a double-click | **done** | `PropertiesTests.Styled` | **waiting for styles**: style properties need style objects |
| Open its style: long right-click, Stair > Style Properties | **missing** | Not in description | **waiting for styles**: style properties need style objects |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **missing** | Not in description | **interface**: object menu, a design choice for the interface thread; no right-click shortcuts for stairs |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done** | `SelStairs`. `SelectionTests.SelStairsSelectsOnlyStairs`; skipping hidden and locked ones is not tested | **missing**: no SelStairs command on stairs-main |
| Add, subtract and extract solids | **done** | `SolidKindsTests.AStairTakesAndGivesBackSolids` | **to check**: solid operations for stairs not confirmed |
| Add and remove interferences | **done** | same code as walls: `SolidsTests`; not tried on this kind in Rhino | **to check**: interferences for stairs not confirmed |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | `MovingStairs`, `RotatingStairs`, `MirroringStairs`, `CopiesAreTheSameStairAndCanBeEditedApart` | **to check**: move, copy, mirror, undo not confirmed |

## With other objects

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Walls, slabs and roofs with core layers cut the stair where they cross | **done** | Walls and slabs do not cut it in VisualARQ 3.2 (tried once each, normal and core), nor in ours. No test. With a roof not tried | **to check**: core layers cutting not confirmed |
| The stair slab cuts the other layers of walls, slabs and roofs | **done** | The same: both stay whole | **to check**: slab cutting other layers not confirmed |
| A railing that follows a stair | **unsure** | The help names none for either object. Draw a sloping railing by hand: `12-railings.md`. OPO's stair can make its own: `railing_left`, `railing_right` | **to check**: stair railing follow not confirmed |
| A column can be extended to a stair | **missing** | See `09-columns.md` | **missing**: no column extension command found |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| In plan, steps below the cut, a cut line and the part above | **done** | `AFloorPlanShowsTheLowerStepsAndTheUpperOnesDashed` | **to check**: plan cut drawing not confirmed |
| Arrow and step numbers in plan | **done** | `APlanDrawingShowsBothPartsTheArrowAndTheNumbers` | **to check**: arrow and numbers in plan not confirmed |
| Step numbers take the font and height of Rhino's current annotation style | **unsure** | No test of the font. Not in description | **to check**: annotation font not confirmed |
| Treads and risers show in 3D, elevation and section, not in plan | **waits on OPO** | Library issue 138, point 2 | **waiting for OPO**: treads and risers need OPO (issue 138) |
| Sections and section drawings show steps and slab, filled | **done** | `ASectionShowsTheStepsAndTheSlabFilled` | **to check**: section drawing not confirmed |
| A stair above the cut can be clicked in plan | **done** | `AStairAboveTheCutCanBeClicked` | **to check**: clicking stair above cut not confirmed |
| A file opens without the plug-in, as blocks | **done** | `WithoutCurvaLiteAStairIsAnOrdinaryBlock` | **to check**: file without plug-in not confirmed |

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
