# Columns: everything VisualARQ does

Curva note: the Insertion point row in Properties shows only when one member is selected. Properties shows the shared rows for several selected objects, so with several members selected the insertion point is typed one member at a time.

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"as tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/10-columns-and-beams.md`. Core: `member.rs`, `profile.rs`. Tests: `members.rs`, `MemberTests.cs`,
`MemberViewTests.cs`, `MemberSharingTests.cs`, `ColumnCoverTests.cs`.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Command to place a column | **done** | main | `Column`. `AColumnStandsAtAPointOnItsOwnLayer` |
| Button Column on the Objects toolbar, left click | **done** | **missing**: no column icon (icons/architecture.rs:8-16) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Column Styles | **done** | **missing**: no context menu on members; no Column Styles command | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Toolbar Columns of its own: Column, Column Styles, Extend, Unextend | **done** | **missing**: no column keys in icons/architecture.rs:8-16 | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot`; Extend and Unextend share one button, as Wall does |
| Menu Column: Column, Extend, Unextend, Column Styles | **done** | **unsure**: Column, ColumnExtend, ColumnUnextend registered (architecture/mod.rs); menu not read; no Column Styles | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command and button Extend | **done** (`ColumnExtend`, `ReachTests.AColumnReachesASlabAndLetsGo`) | partly: flat slabs only, `ColumnExtend`, tests in `column_extend.rs`. Sloped roofs and a moved slab wait on #1480 | In the description under Later |
| Command option and button Unextend | **done** (`ColumnUnextend`, `ReachTests`) | partly: back to the own height, `ColumnUnextend` | Not in description |
| Command for column styles | **done** | styles | `ColumnStyles`. `StylesOfColumnsAreMadeAndChangedInTheirWindow` |
| Profile from Curve: button on the Tools toolbar, left click, and menu Profile > From Curve | **done** | **missing**: no ProfileFromCurve command | `ProfileFromCurve`, `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Profile Manager: the same button, right click, and menu Profile > Profile Manager | **differs** | **missing**: no profile manager code | `Profiles`: a button and a menu entry of its own, not a right click |

## Ways of making it

### 1. Place it with two clicks

Steps in VisualARQ:

1. Start the command. The insert panel opens. Pick the style and the other settings.
2. Click the insertion point.
3. Turn the column with the cursor. Click again when it is right.
4. Carry on with the next column. Enter or Esc ends.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Pick style and settings first, and change them between columns | **done** | **differs**: no insert panel; settings are command-line options (member.rs:64-82) | `Column` opens the panel. `ItWorksWithThePanelOpen`, `ThePanelAndTheWindowLookRight` |
| Click the insertion point | **done** | **done**: member.rs one point step and make(); test a_click_makes_a_column_that_stands_on_its_point | Prompt "Place of column". `AColumnStandsAtAPointOnItsOwnLayer` |
| Turn it with the cursor, click again | **done** | **missing**: one point prompt only; rotation is a typed number (ROLL, member.rs) | Prompt "Direction of column". `TheSecondClickTurnsAColumnAndTheCommandGoesOn` |
| Leave it straight without a second click | **done** | **done**: member.rs "One click places it" | Enter at the second prompt. The help does not say whether VisualARQ has this |
| Keep placing until Enter or Esc | **done** | **unsure**: recipe loop not read | `TheSecondClickTurnsAColumnAndTheCommandGoesOn` |
| Live preview of the column at the cursor and while turning | **done** | **unsure**: no Column entry in preview lists (commands/mod.rs); not run | `TheSecondClickTurnsAColumnAndTheCommandGoesOn` checks the result; `ThePanelAndTheWindowLookRight` the picture |
| It stands on the construction plane | **done** | **unsure**: construction-plane code not read | `AColumnStandsAtTheHeightOfTheConstructionPlane`. The help does not say so: to try in VisualARQ |
| It can stand in a wall or outside one | **done** | **unsure**: wall/column interaction not read | The same click. `AFloorPlanLeavesOutTheLinesOfAWallInAColumn` |

### 2. With a profile of your own

Steps in VisualARQ:

1. Draw a flat closed curve.
2. Run Profile from Curve, pick the curve, type a name. The profile joins the end of the list.
3. In Column Styles, make or change a style and pick that profile.
4. Place the column as in way 1. The profile keeps the size it was drawn at.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Column with a profile of your own | **waits on OPO** | **waits on OPO**: PROFILES fixed to five kinds (member.rs:30-36) | OPO's columns and beams take no outline of your own. Library issue 149. `docs/behaviour/34` |

### 3. From your own blocks

Steps in VisualARQ:

1. Draw the column in 3D, and its plan symbol in 2D. Make a Rhino block of each.
2. In Column Styles, use the last page of the New Style wizard, or the Blocks tab of an existing style.
3. Tick the model view, the plan view or both, and pick a block for each. The boxes only work when the file has a block.
4. Place the column as in way 1.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A style with a 3D block and a 2D block | **done** | **missing**: no block input in COLUMN_OPTIONS or Section (members.rs:52-69) | In the description under Later |
| Only a 3D block: the plan shows the real cut of it | **missing** | **missing**: column_cut (members.rs) uses the profile only | `docs/behaviour/34` |
| Only a 2D block: the 3D view uses the normal column | **missing** | **missing**: no block input | `docs/behaviour/34` |

### 4. From a Grasshopper definition

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A style made by Grasshopper, with an insertion point picked from its inputs | **differs** | **missing**: no "grasshopper" in crates/ | Origin of the file only. `docs/parity/20-grasshopper-styles.md` |

## Command-line options and starting values

The help names no options for this command. It says that all settings are in the insert panel.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Start style | **unsure** | styles | Ours: Concrete 300 x 300 mm. VisualARQ: to try in VisualARQ |
| Start height: from the style | **done** | main (typed); styles | Ours: 3 m by style. VisualARQ 3.2, as tried: 2700 mm by style. `a_column_and_a_beam_start_as_described` |
| Start alignment | **done** | **done**: member.rs JUSTIFICATIONS (9 places), default Centre | Middle centre, as tried in VisualARQ 3.2 |
| Start offset, rotation, mirrored | **done** | main | 0, 0, No. VisualARQ 3.2 the same, as tried |
| Start load bearing | **done** | main | Yes, as tried in VisualARQ 3.2 |
| Start insert mark | **missing** | missing | We have no mark. VisualARQ 3.2, as tried: a triangle |
| Extend, option Direction: Top or Bottom | **differs** (core `extend.rs`) | missing | Enter gives Top (tried) |
| Extend, option Unextend | **differs** (core `extend.rs`) | missing |  |
| Unextend, option All, for all boundary objects | **missing** | missing |  |

## The insert dialog

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A panel opens when the command starts and closes when it ends | **done** | **missing**: no insert panel for members | `Column`. `ItWorksWithThePanelOpen` |
| It shows every setting of the object | **differs** | **missing**: no insert dialog; Properties draws OPO parameters (opo_properties.rs:146-170) | Only the settings marked done below. Sizes of the finished object are empty in it |
| Each setting is also an option on the command line, such as `Height=3` | **done** | main | `SeveralOptionsWorkTogetherAndBetweenPoints`, `AnOptionWithoutAValueStillAsks` |
| The panel can be docked | **done** | **missing**: no insert panel | `InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen` |
| Groups that fold open and shut: General, Display, Geometry, Location | **done** | **differs**: opo_properties.rs:98-107 groups are Shape, Frame, Glass, Drawing, More | `InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`, `AFoldedGroupStaysFoldedInTheNextWindow` |
| A picture of the chosen style, in plan and in 3D, which folds away | **done** | **missing**: no style picture code for members | `InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut` |
| The settings you used last are there the next time | **done** | **unsure**: number defaults remembered per document (default_tests.rs); column options not checked | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` |

## Settings in the properties panel

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| One page for columns in Rhino's Properties panel, for one or several columns at once | **done** | **unsure**: Curva has its own panel (layout.rs:36); several-object case not read | `ThePanelChangesThemAndShowsTheirSizes` |
| Name | **done** | **unsure**: no Name field found in opo_properties.rs | `Name`. `EveryWallSettingCanBeChanged` shows the shared text field |
| Description | **done** | **unsure**: no Description field found in opo_properties.rs | `Description`, the same field |
| Style, from the list of the file | **done** | styles | `Style`. `StylesOfColumnsAreMadeAndChangedInTheirWindow` |
| Tag | **done** | **missing**: no tag field in curva-architecture or panels | `Tag`. Shown by tags: `TagTests.cs` |
| Load bearing | **done** | main (command) | `Load bearing`. `ThePanelChangesThemAndShowsTheirSizes` |
| Volume, shown | **done** | **done**: opo_properties.rs member_quantities (Volume m3, marked uncut) | `ThePanelChangesThemAndShowsTheirSizes` |
| Height: of the style, or its own | **done** | main (own); styles | Empty means from the style. `one_object_can_have_its_own_size` |
| Profile: choose from the sizes kept in the style | **missing** | styles | Our style holds one size. Tried: changing a size changes what uses it, and deleting one leaves `Other` with the same numbers. `docs/behaviour/29`, `34` |
| Profile > Other: type your own sizes | **differs** | main (Width, Depth only) | `Width` and `Depth` can be typed. Web, flange and wall thickness cannot |
| Insertion point: pick a new one with the Point icon | **done** | missing | Button Location… in the panel, command `ColumnSetPoint`, also a button and a menu entry. `SetPointTests.AColumnStandsOnAPickedPointInOneStep` |
| Insertion point: its coordinates | **done** | missing | X, Y and Z in one box; typing moves the column. Whether Z moves the whole column is to confirm: ours moves it by its point. `SetPointTests.ThePanelOfAColumnShowsItsInsertionPointAndMovesItWhenTyped` |
| Insert mark in plan: none, triangle, axes or circle | **missing** | missing | In the description under Later |
| Alignment: nine places of the profile | **done** | main (Justification) | `TheAlignmentSaysWhichPlaceOfTheProfileIsOnThePointOrLine`, `the_nine_alignments_put_their_place_on_the_line` |
| Alignment offset, two distances | **done** | **missing**: no offset options in COLUMN_OPTIONS | `Horizontal offset`, `Vertical offset`. `ThePanelChangesThemAndShowsTheirSizes` |
| Rotation around the insertion point | **done** | main (Rotation) | `ThePanelChangesThemAndShowsTheirSizes` |
| Mirrored | **done** | main (Mirror) | `mirrored_turns_the_profile_in_its_place` |
| Isocurve density | **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | **unsure**: style-level isocurves in style_panel/objects.rs:126-135; not checked for columns | Not in description |
| Show isocurves, on or off | **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | **unsure**: same as isocurve density (style_panel/objects.rs:126-135) | Not in description |
| Plan visibility: hidden, projection, or projection with what is overhead | **missing** | missing | Ours follows one fixed rule for all objects. Starts as projection, as tried. `docs/behaviour/31` |
| Link to guides, on or off | **differs** | **missing**: no guides concept in curva-architecture or opo.rs | A Guides page has it the other way round: `Let go from guides`. `a_beam_moves_or_is_stretched_and_a_column_moves`, `WhatWasLetGoStays` |
| Link to levels, on or off. The level must allow it as well | **done** | **differs**: ToLevelAbove option (member.rs); level row only for walls and slabs (opo_properties.rs:146-148) | `Link to level`. `TheyGoAlongWithTheirLevel`, `levels_take_columns_and_beams_along` |
| Section attributes of one object: fill and outline where it is cut | **unsure** | missing | Rhino's own page can be there for our blocks; no test sets it |
| Parameters: your own fields, by object, by style or for the whole file, shown in tags, spaces and tables | **done** (`field_kinds.rs`; style tab: `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne`) | **missing**: only OPO declared parameters (opo_properties.rs:87-95) | Not in description |
| IFC export, as the right IFC type by itself | **waits on OPO** | **done**: curva-ifc/src/member.rs writes IFCCOLUMN; ifc_members.rs member_of | OPO's writer takes only walls and what is in them (opo-rs issue 118). `ExportToIFC` leaves it out and says so: `ifc.rs: each_kind_that_is_not_written_is_named_in_the_message` |

## Style settings

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A window with all styles of this kind | **done** | **missing**: member.rs "no style supplies it" | `ColumnStyles`. `StylesOfColumnsAreMadeAndChangedInTheirWindow` |
| New style | **differs** | styles | New copies the first style at once. VisualARQ has a wizard: name, profile, standard size, coating, blocks. Not in description |
| Duplicate a style | **done** | styles | Button Duplicate. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| Delete a style, only when nothing uses it | **done** | styles | Button Delete, which says why not. `AnImpossibleSizeOfABeamStyleIsRefusedWithAMessage` |
| Rename a style | **done** | styles | Type in Name. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| A change to a style changes every object that has it | **done** | **missing**: no member style store | OK makes one undo step. `ChangingAStyleChangesItsWallsInOneStep` |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done**; the tool buttons at the top are **missing** | **missing**: no member style store; no member context menu | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too |
| A picture of the style in plan or 3D, which you can turn, zoom and click parts in | **missing** | **missing**: no style picture code for members | The model shows the changes while the window is open. Not in description |
| Parts of a style in a tree, with arrows to move them up and down | **missing** | **missing**: no member style parts | One page of values. Not in description |
| Style made from a Grasshopper definition, with a wizard of 4 steps, and editing it again | **done** | **missing**: no "grasshopper" in crates/ | `GrasshopperStyle`. `docs/parity/20-grasshopper-styles.md` |
| Parameters tab: your own fields, with values by style | **done** | **missing**: no user-defined fields found | `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne` |
| Attributes by style and by part: layer and visibility | **missing** | **missing**: no layer or visibility option in Section (members.rs:52-69) | Each kind goes on one layer. Not in description |
| Attributes: render material | **differs** | **unsure**: Section fields not fully read | A style has a material by name, kept as data. It does not change how the column renders |
| Attributes: display colour, line type and scale, print colour, print width | **missing** | **unsure**: layer attributes not read for members | Those of the layer. Not in description |
| Attributes: section style, the fill and outline where it is cut | **missing** | **unsure**: section cut style not read | Not in description |
| Each attribute can come from the object, its parent, the layer or the projection | **missing** | **missing**: no per-attribute inheritance for members | Not in description |
| Profile: rectangle, circle, I section, rectangular and round tube | **done** | main | `every_kind_of_profile_has_its_size`, `EveryKindOfProfileGivesOneGoodSolid` |
| Profile: library of the main European and North American steel sections | **missing** | missing | Only an I section you size yourself. `docs/behaviour/34` |
| Profile: other shapes of VisualARQ's list | **unsure** | missing | The help does not list them: to try in VisualARQ. Ours has no channel or angle for columns |
| Profile: one of your own, at the end of the list | **waits on OPO** | OPO | See way 2 |
| Height by style | **done** | styles | `StylesOfColumnsAreMadeAndChangedInTheirWindow` |
| Several sizes in one style, to choose from when placing | **missing** | styles | One style has one size. `docs/behaviour/34` |
| Coating: add it or delete it at any time | **done** | missing | `CoatingTests.ACoatingIsOffAtFirstAndSwitchedOnItGrowsTheColumnBy20MillimetresAllRound`. Off in all styles at first |
| Coating: thickness | **done** | missing | `CoatingTests.AThicknessOfItsOwnChangesTheRing`. Starts at 20 mm, on all sides and over the whole height. Rectangles and circles exact; other profiles of straight sides are pushed out at the corners; a profile that cannot take it is refused with a message |
| Blocks tab: pick the 3D and the 2D block | **done** | **missing**: no block picker for members | In the description under Later |
| An impossible size is refused with a message | **done** | **done**: members.rs a_path_of_one_point_is_refused (one-point path only; other sizes unsure) | `impossible_sizes_are_refused_with_the_reason` |

## Control points and arrows

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| One point at the base, at the alignment place, moves the column | **done** | **missing**: no member grips (curva-document/src/grips.rs); PointsOn covers curves, meshes, SubDs, surfaces only | `AColumnHasAPointAndAnArrowForItsHeight` |
| One arrow at the top changes the height | **done** | **missing**: no member grips | `AColumnHasAPointAndAnArrowForItsHeight` |
| They show as Rhino's control points do, with F10 | **differs** | **differs**: PointsOn covers curves, meshes, SubDs, surfaces; members not covered; F10 not checked | Ours show for one selected object, and for several with `PointsOn`; F10 does nothing. Not in description |
| Points of several columns at once | **done** | **missing**: PointsOn does not cover members (points_on.rs) | `PointsOn` shows them and Shift picks points to move together. `ReachTests.TheControlPointsOfSeveralObjectsShowWithPointsOnAndMoveTogether`, `SetPointTests.PointsOnShowsThePointsOfSeveralObjectsOfEveryKind` |

## Edits and other commands

### Extend

Steps in VisualARQ:

1. Run Column: Extend. Select the columns, Enter.
2. Choose Top (upwards) or Bottom (downwards) on the command line.
3. Select the objects to reach: a surface, polysurface, wall, stair, slab or roof. Enter.

To undo it: run it again, choose Unextend, select the columns, then select the objects to let go or choose All, Enter.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Extend up to what is above, and take its shape | **missing** | missing | In the description under Later. A sloped end needs cut ends in OPO: OPO issue 55 |
| Extend down to what is below | **missing** | missing | Not in description |
| Only the covered part of a column extends, the rest keeps its height (tried) | **missing** | covered tops, in a later pull request | Needs a step in OPO |
| The end follows by itself when the other object changes, at once (tried) | **missing** | **missing**: waits on #1480 (column_extend.rs:1-5) | `docs/behaviour/23` |
| The link ends when the other object is deleted | **missing** | **missing**: column_extend.rs stores EXTEND_TO only; no delete handling | `docs/behaviour/23` |
| Unextend, with chosen objects or All (tried) | **missing** | missing | `docs/behaviour/23` |

### Profile from Curve

Steps in VisualARQ: pick one flat closed curve; type the profile name. A name that is taken: type another one, or replace
the old profile.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Make a profile from a curve | **done** | missing | `OwnProfileTests.TheCommandMakesAProfileFromAFlatClosedCurveInOneUndoStep`; the volume: Rust `a_column_from_an_own_profile_has_the_volume_of_the_outline_times_its_height` |
| A taken name asks: change it or replace | **partly** | **missing**: no profile code | It asks whether to replace; a script answer: **not tested** |
| Works for columns, beams, doors, windows, openings, railing parts and curtain wall parts | **differs**: columns and beams only | **missing**: no own profiles for any kind | OPO's objects for doors, windows, railing parts and mullions take only their fixed kinds of profile, so they cannot take an outline. The command says so |

### Profile Manager

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A window with your own profiles, with a picture | **differs** | **missing**: no profile manager | A list, as `docs/behaviour/24` says, with the number of corners and the size; no picture. `OwnProfileTests` |
| New profile in the window; it starts as a rectangle | **missing** | **missing**: no profile manager | Not in description |
| Duplicate a profile | **missing** | **missing**: no profile manager | Not in description |
| Rename a profile | **done** | **missing**: no profile manager | Rust `changing_a_profile_changes_the_styles_and_columns_that_use_it` |
| Change geometry: pick another closed curve | **missing** | **missing**: no profile manager | `docs/behaviour/24` |
| Extract curve: put the curve back in the model at a point you pick, to edit it | **missing** | **missing**: no profile manager | Not in description |
| Types: tick for which kinds and parts the profile is offered (beam; column; railing rail, post, baluster; door; window; curtain wall frame, mullion, support) | **missing** | **missing**: no profile manager | Not in description |
| Delete, only when nothing uses it | **missing** | **missing**: no profile manager | `docs/behaviour/24` |

### Others

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Open the properties: button or menu, then pick the object | **done** | **differs**: no command; Properties panel always in view (layout.rs:234) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done** | **missing**: gumball double-click is for handles only | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Column > Properties | **missing** | missing | Our code adds nothing to the right-click menu. Description 25 has it |
| Open its style: button or menu, then pick the object | **done** | **missing**: no member style command | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done** | **missing**: no member style command | `PropertiesTests.Styled` |
| Open its style: long right-click, Column > Style Properties | **missing** | **interface**: no member context menu; right-click design question | Not in description |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **missing** | **interface**: right-click menu and More button are a design question | Not in description |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done** | **missing**: no SelColumns (select/sel_kinds.rs has geometry kinds only) | `SelColumns`. `SelectionTests.SelColumnsSelectsOnlyColumns`; skipping hidden and locked ones is not tested |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | **unsure**: move_path (opo_properties.rs); generic OPO transforms not read | `MovingColumnsAndBeams`, `RotatingColumnsAndBeams`, `MirroringColumnsAndBeams`, `moving_turning_and_mirroring_keep_the_shape` |
| Add, subtract and extract solids | **done** | **unsure**: not read | `SolidKindsTests.AColumnTakesAndGivesBackSolids` |
| Add and remove interferences | **done** | **unsure**: not read | same code as walls: `SolidsTests`; not tried on this kind in Rhino |

## With other objects

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A column in a wall cuts the wall's lines in plan | **done** | **unsure**: members built after walls (builder.rs:79-110); wall-side cut not found | `AFloorPlanLeavesOutTheLinesOfAWallInAColumn`, `ARoundColumnInAWallIsDrawnWhole` |
| The same in the 3D view: the lines between both show | **differs** | **unsure**: not read | In 3D both solids share the space and no line is drawn where they meet. The cut waits on opo issue 68 |
| Columns close off a room for spaces | **done** | **unsure**: not read | `a_curtain_wall_and_columns_close_off_too` |

## In plans, sections and drawings

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A cut column shows filled in a floor plan | **done** | **done**: members.rs column_cut; tests a_rectangular_column_crossing_the_cut and I profile | `AFloorPlanLeavesOutTheLinesOfAWallInAColumn` |
| In plan drawings | **done** | **unsure**: plan cut exists (members.rs); drawing output not read | `APlanDrawingShowsAColumnInAWallAndABeamAbove`, `APlanDrawingShowsTheInsideOfARoomBetweenColumns` |
| In sections and section drawings | **done** | **unsure**: not read | `ASectionShowsColumnsAndBeams` |
| Insert mark, only in plan | **missing** | missing | See the panel |
| Coating drawn as its own ring | **done** | missing | `CoatingTests.InAPlanTheCoatingIsARingWithItsOwnSectionStyle`, `TheCoatingHasLooksOfItsOwnAndCanBeHidden`; an I profile: `AColumnOfIProfileTakesACoatingToo` |
| Coating of an own profile | **done** | **missing**: no coating code in crates/ | `own_profile.rs: a_column_from_an_own_profile_takes_a_coating_around_its_outline`: the ring is 20 mm wider on each side and the column keeps its volume |
| Coating in a section drawing, with its own hatch | **done** | **missing**: no coating code in crates/ | `CoatingTests.InASectionDrawingTheCoatingHasItsOwnHatchAndTheColumnHasNone` |
| A file opens without the plug-in, as blocks | **done** | **unsure**: not read | `WithoutCurvaLiteTheyAreOrdinaryBlocks` |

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
