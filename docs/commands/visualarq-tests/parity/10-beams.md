# Beams: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"as tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/10-columns-and-beams.md`. Core: `member.rs`, `profile.rs`. Tests: `members.rs`, `MemberTests.cs`,
`MemberViewTests.cs`, `MemberSharingTests.cs`.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to draw beams | **done** | `Beam`. `ABeamLiesUnderItsLineAndCanSlope` |
| Button Beam on the Objects toolbar, left click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Beam Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Toolbar Beams of its own: Beam, Beam Styles, Beam from Curves | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Menu Beam: Beam, from curves, Beam Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command for beam styles | **done** | `BeamStyles`. `AnImpossibleSizeOfABeamStyleIsRefusedWithAMessage` |
| Profile from Curve and Profile Manager, also for beams | **done** | See `09-columns.md`; Rust `a_beam_from_an_own_profile_has_the_volume_of_the_outline_times_its_length` |

## Ways of making it

### 1. Between two points

Steps in VisualARQ:

1. Start the command. The insert panel opens. Pick the style and the other settings.
2. Click the start point. The option `FromCurves` is there at this prompt.
3. Click the end point.
4. The command asks for the start of the next beam. It is a new point, not the end of the last beam. Enter, Esc or a right click ends.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Pick style and settings first, and change them between beams | **done** | `Beam` opens the panel. `ItWorksWithThePanelOpen` |
| Click the start, then the end | **done** | Prompts "Start of beam", "End of beam". `ABeamLiesUnderItsLineAndCanSlope` |
| The ends can have different heights | **done** | `ABeamLiesUnderItsLineAndCanSlope`, `a_beam_can_slope_and_roll` |
| A beam can stand upright | **done** | `a_beam_can_stand_upright`. The help does not say so for VisualARQ |
| Each beam starts at a new point | **done** | `EachBeamStartsAtANewPoint` |
| Enter, Esc or right click ends | **done** | `EachBeamStartsAtANewPoint` |
| Live preview while drawing | **done** | `ThePanelAndTheWindowLookRight` |
| Two beams with an end at the same place are cut to fit each other at once | **waits on OPO** | Ours end square and overlap. OPO has no cut ends yet: OPO issue 55 |

### 2. From curves

Steps in VisualARQ:

1. Start the command. Pick the style and the other settings in the insert panel.
2. Choose `FromCurves` on the command line, or start with the button Beam from Curves.
3. Pick a curve. Enter or right click ends.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| The button Beam from Curves | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.AButtonMakesItsObjectFromWhatIsPicked` |
| The option `FromCurves` | **done** | With its own button. Several curves can be picked at once. `LinesAndPolylinesGiveBeamsAndTheRestIsSkippedWithOneMessage` |
| A line gives one beam | **done** | The same test |
| A polyline gives one beam for each straight piece | **done** | The same test |
| An arc or a free curve gives one curved beam | **waits on OPO** | Ours skips it with a message. OPO issue 65. `docs/behaviour/34` |
| The curve stays in the model | **unsure** | Ours stays. Help does not say: to try in VisualARQ |
| Preview of the beams while picking | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The model shows them for the curves that are selected. No test of beams; `CurveTests.cs` has it for walls |

### 3. With a profile of your own

Steps in VisualARQ: draw a flat closed curve; run Profile from Curve, pick it, type a name; pick that profile in Beam Styles;
draw the beam as in way 1 or 2. The profile keeps the size it was drawn at.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Beam with a profile of your own | **waits on OPO** | OPO's columns and beams take no outline of your own. Library issue 149. `docs/behaviour/34` |

### 4. From a Grasshopper definition

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A style made by Grasshopper, along the line of the beam. Only these beams have parts | **missing** | Not in description |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite |
|---|---|---|
| FromCurves | **done** | With its own button. |
| Start style | **unsure** | Ours: Concrete 250 x 500 mm. Also there: IPE 270, Glulam 140 x 400 mm. VisualARQ: to try in VisualARQ |
| Start alignment | **differs** | Ours: top centre. VisualARQ 3.2, as tried: centre |
| Start offset, roll, mirrored | **unsure** | Ours: 0, 0, No. VisualARQ 3.2, as tried: roll 0, mirrored off. Offset: to try in VisualARQ |
| Start load bearing | **unsure** | Ours: Yes. VisualARQ: to try in VisualARQ |
| Start and end cut plane | **waits on OPO** | We have none. OPO issue 55. Starting value in VisualARQ 3.2, as tried: Auto |
| Maximum extension | **waits on OPO** | We have none for beams. It needs the cut ends of OPO issue 55. Starting value in VisualARQ 3.2, as tried: 1000 mm |

## The insert dialog

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A panel opens when the command starts and closes when it ends | **done** | `Beam`. `ItWorksWithThePanelOpen` |
| It shows every setting of the object | **differs** | Only the settings marked done below. Sizes of the finished object are empty in it |
| Each setting is also an option on the command line, such as `Height=3` | **done** | `SeveralOptionsWorkTogetherAndBetweenPoints`, `AnOptionWithoutAValueStillAsks` |
| The panel can be docked | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen` |
| Groups that fold open and shut: General, Display, Geometry, Location | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`, `AFoldedGroupStaysFoldedInTheNextWindow` |
| A picture of the chosen style, in plan and in 3D, which folds away | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut` |
| The settings you used last are there the next time | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One page for beams in Rhino's Properties panel, for one or several at once | **done** | `ThePanelChangesThemAndShowsTheirSizes` |
| Name | **done** | `Name`. `EveryWallSettingCanBeChanged` shows the shared text field |
| Description | **done** | `Description`, the same field |
| Style, from the list of the file | **done** | `Style`. `ThePanelChangesThemAndShowsTheirSizes` |
| Tag | **done** | `Tag` |
| Load bearing | **differs** | `Load bearing` is kept. In VisualARQ it also decides how a beam meets other objects; ours changes nothing. Not in description |
| Volume, shown | **done** | `ThePanelChangesThemAndShowsTheirSizes` |
| Length along the axis, shown | **done** | `ThePanelChangesThemAndShowsTheirSizes` |
| Cut length, the longest side after cutting, shown | **waits on OPO** | Needs cut ends: OPO issue 55. Not in description |
| Profile: choose from the sizes kept in the style | **missing** | Our style holds one size. Tried as for columns: `docs/behaviour/29`, `34` |
| Profile > Other: type your own sizes | **differs** | `Width` and `Depth` can be typed. Web, flange and wall thickness cannot |
| Start cut plane: vertical, horizontal, perpendicular or Auto | **waits on OPO** | OPO issue 55. The description only says that joints come later |
| End cut plane: the same four | **waits on OPO** | The same |
| Auto: the end is worked out from the beam it meets | **waits on OPO** | The same for the cut. Finding the beam it meets is our work |
| Path curve: pick another curve with the Curve icon | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Button Location… in the panel runs `SetPath`. `EditToolTests.AWallTakesThePathOfACurve` is the same command for walls; a closed curve is refused. `SetPointTests.TheLocationButtonOffersWhatTheKindCanDo` |
| Start and end point: pick a new one with the Point icon | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Button Location… and the command `SetPoint` of the kind, with option Start or End. `SetPointTests` |
| Alignment: nine places of the profile | **done** | `TheAlignmentSaysWhichPlaceOfTheProfileIsOnThePointOrLine` |
| Offset, two distances | **done** | `Horizontal offset`, `Vertical offset`. `ThePanelChangesThemAndShowsTheirSizes` |
| Roll around its line | **done** | Named `Rotation` in ours. `a_beam_can_slope_and_roll` |
| Mirrored | **done** | `mirrored_turns_the_profile_in_its_place` |
| Maximum extension: how far an end may grow to meet another beam | **waits on OPO** | OPO can already make an end longer. It is of use with the cut ends of OPO issue 55. Not in description |
| Elevation | **done** | Ours only: the height of the lower end. `ThePanelChangesThemAndShowsTheirSizes` |
| Isocurve density | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description |
| Show isocurves, on or off | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description |
| Plan visibility: hidden, projection, or projection with what is overhead | **missing** | Ours follows one fixed rule for all objects. Starts as projection with overhead, as tried. `docs/behaviour/31` |
| Link to guides, on or off | **differs** | A Guides page has it the other way round: `Let go from guides`. `a_beam_moves_or_is_stretched_and_a_column_moves` |
| Link to levels, on or off. The level must allow it as well | **done** | `Link to level`. `TheyGoAlongWithTheirLevel`, `levels_take_columns_and_beams_along` |
| Section attributes of one object: fill and outline where it is cut | **unsure** | Rhino's own page can be there for our blocks; no test sets it |
| Parameters: your own fields, by object, by style or for the whole file, shown in tags, spaces and tables | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`field_kinds.rs`; style tab: `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne`) | Not in description |
| IFC export, as the right IFC type by itself | **waits on OPO** | OPO's writer takes only walls and what is in them (opo-rs issue 118). `ExportToIFC` leaves it out and says so: `ifc.rs: each_kind_that_is_not_written_is_named_in_the_message` |

## Style settings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with all styles of this kind | **done** | `BeamStyles`. `AnImpossibleSizeOfABeamStyleIsRefusedWithAMessage` |
| New style | **differs** | New copies the first style. VisualARQ also adds a ready style without a wizard; its values: to try in VisualARQ |
| Duplicate a style | **done** | Button Duplicate. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| Delete a style, only when nothing uses it | **done** | Button Delete, which says why not. `AnImpossibleSizeOfABeamStyleIsRefusedWithAMessage` |
| Rename a style | **done** | Type in Name. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| A change to a style changes every object that has it | **done** | OK makes one undo step. `ChangingAStyleChangesItsWallsInOneStep` |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function); the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too |
| A picture of the style in plan or 3D, which you can turn, zoom and click parts in | **missing** | The model shows the changes while the window is open. Not in description |
| Parts of a style in a tree, with arrows to move them up and down | **missing** | One page of values. Not in description |
| Style made from a Grasshopper definition, with a wizard of 4 steps, and editing it again | **missing** | Not in description |
| Parameters tab: your own fields, with values by style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne` |
| Attributes by style and by part: layer and visibility | **missing** | Each kind goes on one layer. Not in description |
| Attributes: render material | **differs** | A style has a material by name, kept as data. It does not change how the beam renders |
| Attributes: display colour, line type and scale, print colour, print width | **missing** | Those of the layer. Not in description |
| Attributes: section style, the fill and outline where it is cut | **missing** | Not in description |
| Each attribute can come from the object, its parent, the layer or the projection | **missing** | Not in description |
| Profile: rectangle, circle, I section, rectangular and round tube, channel, angle | **done** | `every_kind_of_profile_has_its_size`, `EveryKindOfProfileGivesOneGoodSolid` |
| Profile: library of the main European and North American steel sections | **differs** | By name, from FreeCAD's table (LGPL): IPE, HEA, HEB, angles, round and rectangular tubes, in the profile window as "Steel section". Without channels, and without North American shapes (the file has none of them). `steel_sections.rs`: `the_sizes_agree_with_a_published_table`, `SteelSectionTests` |
| Profile: one of your own, at the end of the list | **waits on OPO** | See way 3 |
| Several sizes in one style, to choose from when drawing | **missing** | One style has one size. `docs/behaviour/34` |
| Line type of the beam line in plan; starts as dash-dot | **differs** | Ours is always dash-dot and cannot be changed. `TheLineOfABeamAboveLooksRightAtEveryScale`. Not in description |
| An impossible size is refused with a message | **done** | `AnImpossibleSizeOfABeamStyleIsRefusedWithAMessage` |

## Control points and arrows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A point at each end moves that end to any place | **done** | `ABeamHasAPointAndAnArrowAtEachEnd`, `AnEndOfABeamGetsAnotherHeightInAViewFromAside` |
| An arrow at each end makes it longer or shorter along its own direction | **done** | `control_points_move_ends_and_arrows_only_stretch` |
| A beam from a curve has all control points of that curve | **waits on OPO** | Needs curved beams: OPO issue 65. `docs/behaviour/34` |
| They show as Rhino's control points do, with F10 | **differs** | Ours show for one selected object, and for several with `PointsOn`; F10 does nothing. Not in description |
| Points of several beams at once | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PointsOn`, as for columns. `SetPointTests.PointsOnShowsThePointsOfSeveralObjectsOfEveryKind` |

## Edits and other commands

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Open the properties: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Beam > Properties | **missing** | Our code adds nothing to the right-click menu. Description 25 has it |
| Open its style: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PropertiesTests.Styled` |
| Open its style: long right-click, Beam > Style Properties | **missing** | Not in description |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **missing** | Not in description |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `docs/behaviour/24` describes `SelBeams`. `SelectionTests`; skipping hidden and locked ones is not tested |
| Split at points, or with curves that cross it | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SplitObjects` at a point. `EditToolKindsTests.ABeamIsSplitAtAPointAndTwoBeamsMeetInAFillet`; a curve that crosses it is not tested for beams |
| Fillet two beams; with radius, join, trim | **differs** | `FilletObjects` with radius 0 is tested: the ends meet. Other radii are not tested for beams. `EditToolKindsTests.ABeamIsSplitAtAPointAndTwoBeamsMeetInAFillet` |
| Flip the direction | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `FlipDirection`. `EditToolKindsTests` |
| Add, subtract and extract solids | **missing** | `docs/behaviour/22` |
| Add and remove interferences | **missing** | `docs/behaviour/22` |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | `MovingColumnsAndBeams`, `RotatingColumnsAndBeams`, `MirroringColumnsAndBeams`, `moving_turning_and_mirroring_keep_the_shape` |

## With other objects

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Two beams with ends at one place are mitred or cut to each other | **waits on OPO** | OPO issue 55. The description says that beams end square for now |
| The line between beams of one style that join is left out | **done** | `BeamsOfTheSameStyleThatJoinHaveNoLineBetweenThem`, `beams_of_one_style_join_where_they_meet` |
| The line where a beam touches a wall, slab or roof is left out when both have the same section style | **missing** | Ours does it between beams only. Not in description |
| A beam belongs to a level and goes along with it | **done** | `TheyGoAlongWithTheirLevel` |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| In plan a beam above the cut is one dash-dot line on its line, at the alignment place | **done** | `ABeamAboveTheCutIsADashDotLine`, `a_plan_shows_the_beams_above_its_cut` |
| That line can be clicked to select the beam | **done** | `ABeamAboveTheCutCanBeClicked` |
| A beam that the cut goes through | **unsure** | Ours shows filled. The help does not say: to try in VisualARQ |
| In plan drawings | **done** | `APlanDrawingShowsAColumnInAWallAndABeamAbove` |
| In sections and section drawings | **done** | `ASectionShowsColumnsAndBeams` |
| A file opens without the plug-in, as blocks | **done** | `WithoutCurvaLiteTheyAreOrdinaryBlocks` |

## Missing, in order of importance for an architect

1. Beams that are cut to fit where they meet, with the cut plane at each end and the maximum extension (waits on OPO, issue 55).
2. Curved beams, from arcs and free curves (waits on OPO, issue 65).
3. The library of standard steel sections.
4. Several sizes in one style, picked when drawing.
5. Profiles of your own for door and window frames and railing parts (OPO takes no free outline).
6. Split, fillet and flip.
7. A new path or new end points from the panel.
8. No line where a beam touches a wall or slab of the same fill.
9. Line type of the beam line in plan, and layer, colour and fill per style.
10. Cut length in the panel and in tables (waits on OPO, issue 55).
11. The right-click menu to reach the settings, and selecting all beams.
12. Grasshopper styles, parameters and IFC export.

Lines: 68 done, 11 differ, 19 missing, 14 wait on OPO, 6 unsure.
