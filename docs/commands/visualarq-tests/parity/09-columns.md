# Columns: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"as tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/10-columns-and-beams.md`. Core: `member.rs`, `profile.rs`. Tests: `members.rs`, `MemberTests.cs`,
`MemberViewTests.cs`, `MemberSharingTests.cs`, `ColumnCoverTests.cs`.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to place a column | **done** | `Column`. `AColumnStandsAtAPointOnItsOwnLayer` |
| Button Column on the Objects toolbar, left click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Column Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Toolbar Columns of its own: Column, Column Styles, Extend, Unextend | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot`; Extend and Unextend share one button, as Wall does |
| Menu Column: Column, Extend, Unextend, Column Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command and button Extend | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ColumnExtend`, `ReachTests.AColumnReachesASlabAndLetsGo`) | In the description under Later |
| Command option and button Unextend | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ColumnUnextend`, `ReachTests`) | Not in description |
| Command for column styles | **done** | `ColumnStyles`. `StylesOfColumnsAreMadeAndChangedInTheirWindow` |
| Profile from Curve: button on the Tools toolbar, left click, and menu Profile > From Curve | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ProfileFromCurve`, `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Profile Manager: the same button, right click, and menu Profile > Profile Manager | **differs** | `Profiles`: a button and a menu entry of its own, not a right click |

## Ways of making it

### 1. Place it with two clicks

Steps in VisualARQ:

1. Start the command. The insert panel opens. Pick the style and the other settings.
2. Click the insertion point.
3. Turn the column with the cursor. Click again when it is right.
4. Carry on with the next column. Enter or Esc ends.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Pick style and settings first, and change them between columns | **done** | `Column` opens the panel. `ItWorksWithThePanelOpen`, `ThePanelAndTheWindowLookRight` |
| Click the insertion point | **done** | Prompt "Place of column". `AColumnStandsAtAPointOnItsOwnLayer` |
| Turn it with the cursor, click again | **done** | Prompt "Direction of column". `TheSecondClickTurnsAColumnAndTheCommandGoesOn` |
| Leave it straight without a second click | **done** | Enter at the second prompt. The help does not say whether VisualARQ has this |
| Keep placing until Enter or Esc | **done** | `TheSecondClickTurnsAColumnAndTheCommandGoesOn` |
| Live preview of the column at the cursor and while turning | **done** | `TheSecondClickTurnsAColumnAndTheCommandGoesOn` checks the result; `ThePanelAndTheWindowLookRight` the picture |
| It stands on the construction plane | **done** | `AColumnStandsAtTheHeightOfTheConstructionPlane`. The help does not say so: to try in VisualARQ |
| It can stand in a wall or outside one | **done** | The same click. `AFloorPlanLeavesOutTheLinesOfAWallInAColumn` |

### 2. With a profile of your own

Steps in VisualARQ:

1. Draw a flat closed curve.
2. Run Profile from Curve, pick the curve, type a name. The profile joins the end of the list.
3. In Column Styles, make or change a style and pick that profile.
4. Place the column as in way 1. The profile keeps the size it was drawn at.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Column with a profile of your own | **waits on OPO** | OPO's columns and beams take no outline of your own. Library issue 149. `docs/behaviour/34` |

### 3. From your own blocks

Steps in VisualARQ:

1. Draw the column in 3D, and its plan symbol in 2D. Make a Rhino block of each.
2. In Column Styles, use the last page of the New Style wizard, or the Blocks tab of an existing style.
3. Tick the model view, the plan view or both, and pick a block for each. The boxes only work when the file has a block.
4. Place the column as in way 1.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A style with a 3D block and a 2D block | **done** | In the description under Later |
| Only a 3D block: the plan shows the real cut of it | **missing** | `docs/behaviour/34` |
| Only a 2D block: the 3D view uses the normal column | **missing** | `docs/behaviour/34` |

### 4. From a Grasshopper definition

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A style made by Grasshopper, with an insertion point picked from its inputs | **differs** | Origin of the file only. `docs/parity/20-grasshopper-styles.md` |

## Command-line options and starting values

The help names no options for this command. It says that all settings are in the insert panel.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Start style | **unsure** | Ours: Concrete 300 x 300 mm. VisualARQ: to try in VisualARQ |
| Start height: from the style | **done** | Ours: 3 m by style. VisualARQ 3.2, as tried: 2700 mm by style. `a_column_and_a_beam_start_as_described` |
| Start alignment | **done** | Middle centre, as tried in VisualARQ 3.2 |
| Start offset, rotation, mirrored | **done** | 0, 0, No. VisualARQ 3.2 the same, as tried |
| Start load bearing | **done** | Yes, as tried in VisualARQ 3.2 |
| Start insert mark | **missing** | We have no mark. VisualARQ 3.2, as tried: a triangle |
| Extend, option Direction: Top or Bottom | **differs** (core `extend.rs`) | Enter gives Top (tried) |
| Extend, option Unextend | **differs** (core `extend.rs`) |  |
| Unextend, option All, for all boundary objects | **missing** |  |

## The insert dialog

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A panel opens when the command starts and closes when it ends | **done** | `Column`. `ItWorksWithThePanelOpen` |
| It shows every setting of the object | **differs** | Only the settings marked done below. Sizes of the finished object are empty in it |
| Each setting is also an option on the command line, such as `Height=3` | **done** | `SeveralOptionsWorkTogetherAndBetweenPoints`, `AnOptionWithoutAValueStillAsks` |
| The panel can be docked | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen` |
| Groups that fold open and shut: General, Display, Geometry, Location | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`, `AFoldedGroupStaysFoldedInTheNextWindow` |
| A picture of the chosen style, in plan and in 3D, which folds away | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut` |
| The settings you used last are there the next time | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One page for columns in Rhino's Properties panel, for one or several columns at once | **done** | `ThePanelChangesThemAndShowsTheirSizes` |
| Name | **done** | `Name`. `EveryWallSettingCanBeChanged` shows the shared text field |
| Description | **done** | `Description`, the same field |
| Style, from the list of the file | **done** | `Style`. `StylesOfColumnsAreMadeAndChangedInTheirWindow` |
| Tag | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `Tag`. Shown by tags: `TagTests.cs` |
| Load bearing | **done** | `Load bearing`. `ThePanelChangesThemAndShowsTheirSizes` |
| Volume, shown | **done** | `ThePanelChangesThemAndShowsTheirSizes` |
| Height: of the style, or its own | **done** | Empty means from the style. `one_object_can_have_its_own_size` |
| Profile: choose from the sizes kept in the style | **missing** | Our style holds one size. Tried: changing a size changes what uses it, and deleting one leaves `Other` with the same numbers. `docs/behaviour/29`, `34` |
| Profile > Other: type your own sizes | **differs** | `Width` and `Depth` can be typed. Web, flange and wall thickness cannot |
| Insertion point: pick a new one with the Point icon | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Button Location… in the panel, command `ColumnSetPoint`, also a button and a menu entry. `SetPointTests.AColumnStandsOnAPickedPointInOneStep` |
| Insertion point: its coordinates | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | X, Y and Z in one box; typing moves the column. Whether Z moves the whole column is to confirm: ours moves it by its point. `SetPointTests.ThePanelOfAColumnShowsItsInsertionPointAndMovesItWhenTyped` |
| Insert mark in plan: none, triangle, axes or circle | **missing** | In the description under Later |
| Alignment: nine places of the profile | **done** | `TheAlignmentSaysWhichPlaceOfTheProfileIsOnThePointOrLine`, `the_nine_alignments_put_their_place_on_the_line` |
| Alignment offset, two distances | **done** | `Horizontal offset`, `Vertical offset`. `ThePanelChangesThemAndShowsTheirSizes` |
| Rotation around the insertion point | **done** | `ThePanelChangesThemAndShowsTheirSizes` |
| Mirrored | **done** | `mirrored_turns_the_profile_in_its_place` |
| Isocurve density | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description |
| Show isocurves, on or off | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description |
| Plan visibility: hidden, projection, or projection with what is overhead | **missing** | Ours follows one fixed rule for all objects. Starts as projection, as tried. `docs/behaviour/31` |
| Link to guides, on or off | **differs** | A Guides page has it the other way round: `Let go from guides`. `a_beam_moves_or_is_stretched_and_a_column_moves`, `WhatWasLetGoStays` |
| Link to levels, on or off. The level must allow it as well | **done** | `Link to level`. `TheyGoAlongWithTheirLevel`, `levels_take_columns_and_beams_along` |
| Section attributes of one object: fill and outline where it is cut | **unsure** | Rhino's own page can be there for our blocks; no test sets it |
| Parameters: your own fields, by object, by style or for the whole file, shown in tags, spaces and tables | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`field_kinds.rs`; style tab: `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne`) | Not in description |
| IFC export, as the right IFC type by itself | **waits on OPO** | OPO's writer takes only walls and what is in them (opo-rs issue 118). `ExportToIFC` leaves it out and says so: `ifc.rs: each_kind_that_is_not_written_is_named_in_the_message` |

## Style settings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with all styles of this kind | **done** | `ColumnStyles`. `StylesOfColumnsAreMadeAndChangedInTheirWindow` |
| New style | **differs** | New copies the first style at once. VisualARQ has a wizard: name, profile, standard size, coating, blocks. Not in description |
| Duplicate a style | **done** | Button Duplicate. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| Delete a style, only when nothing uses it | **done** | Button Delete, which says why not. `AnImpossibleSizeOfABeamStyleIsRefusedWithAMessage` |
| Rename a style | **done** | Type in Name. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| A change to a style changes every object that has it | **done** | OK makes one undo step. `ChangingAStyleChangesItsWallsInOneStep` |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function); the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too |
| A picture of the style in plan or 3D, which you can turn, zoom and click parts in | **missing** | The model shows the changes while the window is open. Not in description |
| Parts of a style in a tree, with arrows to move them up and down | **missing** | One page of values. Not in description |
| Style made from a Grasshopper definition, with a wizard of 4 steps, and editing it again | **done** | `GrasshopperStyle`. `docs/parity/20-grasshopper-styles.md` |
| Parameters tab: your own fields, with values by style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne` |
| Attributes by style and by part: layer and visibility | **missing** | Each kind goes on one layer. Not in description |
| Attributes: render material | **differs** | A style has a material by name, kept as data. It does not change how the column renders |
| Attributes: display colour, line type and scale, print colour, print width | **missing** | Those of the layer. Not in description |
| Attributes: section style, the fill and outline where it is cut | **missing** | Not in description |
| Each attribute can come from the object, its parent, the layer or the projection | **missing** | Not in description |
| Profile: rectangle, circle, I section, rectangular and round tube | **done** | `every_kind_of_profile_has_its_size`, `EveryKindOfProfileGivesOneGoodSolid` |
| Profile: library of the main European and North American steel sections | **missing** | Only an I section you size yourself. `docs/behaviour/34` |
| Profile: other shapes of VisualARQ's list | **unsure** | The help does not list them: to try in VisualARQ. Ours has no channel or angle for columns |
| Profile: one of your own, at the end of the list | **waits on OPO** | See way 2 |
| Height by style | **done** | `StylesOfColumnsAreMadeAndChangedInTheirWindow` |
| Several sizes in one style, to choose from when placing | **missing** | One style has one size. `docs/behaviour/34` |
| Coating: add it or delete it at any time | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `CoatingTests.ACoatingIsOffAtFirstAndSwitchedOnItGrowsTheColumnBy20MillimetresAllRound`. Off in all styles at first |
| Coating: thickness | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `CoatingTests.AThicknessOfItsOwnChangesTheRing`. Starts at 20 mm, on all sides and over the whole height. Rectangles and circles exact; other profiles of straight sides are pushed out at the corners; a profile that cannot take it is refused with a message |
| Blocks tab: pick the 3D and the 2D block | **done** | In the description under Later |
| An impossible size is refused with a message | **done** | `impossible_sizes_are_refused_with_the_reason` |

## Control points and arrows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One point at the base, at the alignment place, moves the column | **done** | `AColumnHasAPointAndAnArrowForItsHeight` |
| One arrow at the top changes the height | **done** | `AColumnHasAPointAndAnArrowForItsHeight` |
| They show as Rhino's control points do, with F10 | **differs** | Ours show for one selected object, and for several with `PointsOn`; F10 does nothing. Not in description |
| Points of several columns at once | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PointsOn` shows them and Shift picks points to move together. `ReachTests.TheControlPointsOfSeveralObjectsShowWithPointsOnAndMoveTogether`, `SetPointTests.PointsOnShowsThePointsOfSeveralObjectsOfEveryKind` |

## Edits and other commands

### Extend

Steps in VisualARQ:

1. Run Column: Extend. Select the columns, Enter.
2. Choose Top (upwards) or Bottom (downwards) on the command line.
3. Select the objects to reach: a surface, polysurface, wall, stair, slab or roof. Enter.

To undo it: run it again, choose Unextend, select the columns, then select the objects to let go or choose All, Enter.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Extend up to what is above, and take its shape | **missing** | In the description under Later. A sloped end needs cut ends in OPO: OPO issue 55 |
| Extend down to what is below | **missing** | Not in description |
| Only the covered part of a column extends, the rest keeps its height (tried) | **missing** | Needs a step in OPO |
| The end follows by itself when the other object changes, at once (tried) | **missing** | `docs/behaviour/23` |
| The link ends when the other object is deleted | **missing** | `docs/behaviour/23` |
| Unextend, with chosen objects or All (tried) | **missing** | `docs/behaviour/23` |

### Profile from Curve

Steps in VisualARQ: pick one flat closed curve; type the profile name. A name that is taken: type another one, or replace
the old profile.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Make a profile from a curve | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `OwnProfileTests.TheCommandMakesAProfileFromAFlatClosedCurveInOneUndoStep`; the volume: Rust `a_column_from_an_own_profile_has_the_volume_of_the_outline_times_its_height` |
| A taken name asks: change it or replace | **partly** | It asks whether to replace; a script answer: **not tested** |
| Works for columns, beams, doors, windows, openings, railing parts and curtain wall parts | **differs**: columns and beams only | OPO's objects for doors, windows, railing parts and mullions take only their fixed kinds of profile, so they cannot take an outline. The command says so |

### Profile Manager

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with your own profiles, with a picture | **differs** | A list, as `docs/behaviour/24` says, with the number of corners and the size; no picture. `OwnProfileTests` |
| New profile in the window; it starts as a rectangle | **missing** | Not in description |
| Duplicate a profile | **missing** | Not in description |
| Rename a profile | **done** | Rust `changing_a_profile_changes_the_styles_and_columns_that_use_it` |
| Change geometry: pick another closed curve | **missing** | `docs/behaviour/24` |
| Extract curve: put the curve back in the model at a point you pick, to edit it | **missing** | Not in description |
| Types: tick for which kinds and parts the profile is offered (beam; column; railing rail, post, baluster; door; window; curtain wall frame, mullion, support) | **missing** | Not in description |
| Delete, only when nothing uses it | **missing** | `docs/behaviour/24` |

### Others

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Open the properties: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Column > Properties | **missing** | Our code adds nothing to the right-click menu. Description 25 has it |
| Open its style: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PropertiesTests.Styled` |
| Open its style: long right-click, Column > Style Properties | **missing** | Not in description |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **missing** | Not in description |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelColumns`. `SelectionTests.SelColumnsSelectsOnlyColumns`; skipping hidden and locked ones is not tested |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | `MovingColumnsAndBeams`, `RotatingColumnsAndBeams`, `MirroringColumnsAndBeams`, `moving_turning_and_mirroring_keep_the_shape` |
| Add, subtract and extract solids | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SolidKindsTests.AColumnTakesAndGivesBackSolids` |
| Add and remove interferences | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | same code as walls: `SolidsTests`; not tried on this kind in Rhino |

## With other objects

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A column in a wall cuts the wall's lines in plan | **done** | `AFloorPlanLeavesOutTheLinesOfAWallInAColumn`, `ARoundColumnInAWallIsDrawnWhole` |
| The same in the 3D view: the lines between both show | **differs** | In 3D both solids share the space and no line is drawn where they meet. The cut waits on opo issue 68 |
| Columns close off a room for spaces | **done** | `a_curtain_wall_and_columns_close_off_too` |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A cut column shows filled in a floor plan | **done** | `AFloorPlanLeavesOutTheLinesOfAWallInAColumn` |
| In plan drawings | **done** | `APlanDrawingShowsAColumnInAWallAndABeamAbove`, `APlanDrawingShowsTheInsideOfARoomBetweenColumns` |
| In sections and section drawings | **done** | `ASectionShowsColumnsAndBeams` |
| Insert mark, only in plan | **missing** | See the panel |
| Coating drawn as its own ring | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `CoatingTests.InAPlanTheCoatingIsARingWithItsOwnSectionStyle`, `TheCoatingHasLooksOfItsOwnAndCanBeHidden`; an I profile: `AColumnOfIProfileTakesACoatingToo` |
| Coating of an own profile | **done** | `own_profile.rs: a_column_from_an_own_profile_takes_a_coating_around_its_outline`: the ring is 20 mm wider on each side and the column keeps its volume |
| Coating in a section drawing, with its own hatch | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `CoatingTests.InASectionDrawingTheCoatingHasItsOwnHatchAndTheColumnHasNone` |
| A file opens without the plug-in, as blocks | **done** | `WithoutCurvaLiteTheyAreOrdinaryBlocks` |

## Missing, in order of importance for an architect

1. Extend to a slab, stair or roof, up and down, and Unextend.
2. Buttons and menu for Extend and Unextend, with the commands.
3. Profiles of your own for doors, windows and railing parts (OPO takes no free outline).
4. The library of standard steel sections.
5. Coating.
6. Several sizes in one style, picked when placing.
7. Columns from 2D and 3D blocks.
8. Plan visibility per column, and layer, colour and fill per style.
9. Insert marks in plan.
10. The right-click menu to reach the settings.
11. Select all columns.
12. Grasshopper styles, parameters and IFC export.

Lines: 79 done, 13 differ, 33 missing, 3 wait on OPO, 3 unsure.
