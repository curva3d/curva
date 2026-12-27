# Railings: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/13-railings.md`. Core: `railing.rs`, `railing_path.rs`, `opo_railing.rs`, `railing_view.rs`. Tests:
`railings.rs`, `RailingTests.cs`, `RailingStyleTests.cs`, `RailingViewTests.cs`, `RailingSharingTests.cs`. Gaps in OPO's railing are
in library issue 139. Where a line says "No setting in OPO", no issue asks for it yet.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to draw a railing | **done** | `Railing`. `BalustersAndPostsAreSpreadOverEachStretch` |
| Button Railing on the Objects toolbar, left click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Railing Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Toolbar Railings of its own: Railing, Railing Styles, Railing from Curves | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Menu Railing: Railing, from curves, Railing Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command for railing styles | **done** | `RailingStyles`. `EveryValueOfAStyleCanBeChangedInItsWindow` |

## Ways of making it

### 1. Along points

Steps in VisualARQ:

1. Start the command. The insert panel opens. Pick the style and the other settings. The option `FromCurves` is on the command line.
2. Click points along the path, as many as you like.
3. Enter or right click finishes this railing.
4. Carry on with the next railing. Enter or Esc ends the command.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Pick style and settings first, and change them while drawing | **done** | `Railing` opens the panel. `ItWorksWithThePanelOpen` |
| Click any number of points | **done** | Prompts "Start of railing", "Next point". `BalustersAndPostsAreSpreadOverEachStretch` |
| Points can have different heights, so a railing can slope | **done** | `APathCanSlope`, `a_sloping_path_carries_everything_along` |
| Enter or right click finishes the railing | **done** | `BalustersAndPostsAreSpreadOverEachStretch` |
| The command then goes on with the next railing | **differs** | Ours ends after one railing. `docs/behaviour/34` |
| Esc | **unsure** | Ours makes nothing: `EscMakesNothingAndAnImpossiblePointIsAskedAgain`. What VisualARQ keeps: to try in VisualARQ |
| Curved stretches while drawing | **unsure** | The help names no arc option: to try in VisualARQ |
| A closed railing, back to its start | **unsure** | Ours has two ends. The help asks for open curves: to try in VisualARQ |
| Live preview while drawing | **done** | `ThePreviewShowsTheWholeRailing` |

### 2. From curves

Steps in VisualARQ:

1. Start the command. Pick the style and the other settings in the insert panel.
2. Choose `FromCurves` on the command line, or start with the button Railing from Curves.
3. Pick one or more curves of any shape. They must be open.
4. Enter or right click finishes.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| The button Railing from Curves | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRailingButtonForCurvesMakesOneAlongTheCurve` |
| The option `FromCurves` | **done** | With its own button. `EachOpenCurveGivesOneRailingAndTheRestIsSkipped` |
| Several curves at once | **done** | The same test |
| Lines and polylines give one railing for each curve | **done** | The same test |
| Arcs and free curves | **waits on OPO** | Ours skips them with a message. OPO issue 65. `docs/behaviour/34` |
| Closed curves are not taken | **done** | Skipped with a message. The same test |
| The curves stay in the model | **unsure** | Ours stay. The help does not say: to try in VisualARQ |

### 3. With parts of your own profile

Steps in VisualARQ: draw a flat closed curve; run Profile from Curve and name it; in Railing Styles pick it for the rail, the post or
the baluster; draw the railing as in way 1 or 2.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Rail, post or baluster with a profile of your own | **waits on OPO** | OPO has a round rail, square posts and round balusters. Library issue 139 asks for other profiles |

### 4. From a Grasshopper definition

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A style made by Grasshopper, along the path | **missing** | Not in description |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite |
|---|---|---|
| FromCurves | **done** | With its own button. |
| Start style | **differs** | Ours: one with balusters and one with horizontal bars, and stays so. VisualARQ 3.2, tried once: posts 50 x 50 mm at the ends, balusters 20 x 20 mm spread evenly at 200 mm at most, 20 mm free at the top |
| Start height: from the style | **done** | 1 m by style. VisualARQ 3.2 the same, as tried |
| Start alignment | **done** | Centre. VisualARQ 3.2 the same, as tried |
| Start alignment offset | **unsure** | Ours: 0. VisualARQ: to try in VisualARQ |
| Start load bearing | **unsure** | Ours: No. VisualARQ: to try in VisualARQ |

## The insert dialog

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A panel opens when the command starts and closes when it ends | **done** | `Railing`. `ItWorksWithThePanelOpen`, `TheSettingsOnTheCommandLineAreThoseOfTheRailing` |
| It shows every setting of the object | **differs** | Only the settings marked done below. Sizes of the finished object are empty in it |
| Each setting is also an option on the command line, such as `Height=3` | **done** | `SeveralOptionsWorkTogetherAndBetweenPoints`, `AnOptionWithoutAValueStillAsks` |
| The panel can be docked | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen` |
| Groups that fold open and shut: General, Display, Geometry, Location | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`, `AFoldedGroupStaysFoldedInTheNextWindow` |
| A picture of the chosen style, in plan and in 3D, which folds away | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut` |
| The settings you used last are there the next time | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One page for railings in Rhino's Properties panel, for one or several at once | **done** | `ThePanelChangesThemAndShowsTheLengthAndTheVolume` |
| Name | **done** | `Name`. `EveryWallSettingCanBeChanged` shows the shared text field |
| Description | **done** | `Description`, the same field |
| Style, from the list of the file | **done** | `Style`. `styles_change_every_railing_that_has_them` |
| Tag | **done** | `Tag` |
| Load bearing | **done** | `Load bearing`, information only |
| Volume, shown | **done** | `ThePanelChangesThemAndShowsTheLengthAndTheVolume` |
| Length, shown | **done** | `ThePanelChangesThemAndShowsTheLengthAndTheVolume` |
| Height: of the style, or its own | **done** | `it_keeps_its_own_height_until_that_is_taken_away` |
| Elevation, at the lowest point of the path | **done** | `Elevation`. `ThePanelChangesThemAndShowsTheLengthAndTheVolume` |
| Path curve: pick another curve with the Curve icon | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Button Location… in the panel runs `SetPath`. `EditToolTests.AWallTakesThePathOfACurve` is the same command for walls; a closed curve is refused. `SetPointTests.TheLocationButtonOffersWhatTheKindCanDo` |
| Start and end point: pick a new one with the Point icon | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Button Location… and the command `SetPoint` of the kind, with option Start or End. `SetPointTests` |
| Alignment: left, centre, right of the path | **done** | `TheAlignmentSaysWhichSideLiesOnThePath` |
| Alignment offset | **done** | `alignment_and_offset_move_it_beside_its_path` |
| Isocurve density | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description |
| Show isocurves, on or off | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description |
| Plan visibility: hidden, projection, or projection with what is overhead | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Hidden: `PlanVisibilityTests.AHiddenCurtainWallRailingOrStairIsNotSeenWhereTheFloorPlanCuts`. The three choices on a beam and a slab: `PlanVisibilityTests` |
| Link to guides, on or off | **differs** | A Guides page has it the other way round: `Let go from guides`. `a_railing_moves_or_has_its_points_on_the_guide_moved` |
| Link to levels, on or off. The level must allow it as well | **done** | `Link to level`. `ARailingGoesAlongWithItsLevel` |
| Section attributes of one object: fill and outline where it is cut | **unsure** | Rhino's own page can be there for our blocks; no test sets it |
| Parameters: your own fields, by object, by style or for the whole file, shown in tags, spaces and tables | **partly** (`field_kinds.rs`; style tab tried only for wall styles) | Not in description |
| IFC export, as the right IFC type by itself | **waits on OPO** | OPO's writer takes only walls and what is in them (opo-rs issue 118). `ExportToIFC` leaves the object out and says so: `ifc.rs: each_kind_that_is_not_written_is_named_in_the_message` |

## Style settings

In VisualARQ a style is a list of parts. You can add any number of rails, posts and balusters, and delete each of them. In
Curva Lite a style has one top rail, posts and one kind of infill.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with all styles of this kind | **done** | `RailingStyles`. `AFileStartsWithTwoStyles`, `EveryValueOfAStyleCanBeChangedInItsWindow` |
| New style | **differs** | New copies the first style. VisualARQ also adds a ready style without a wizard; its values: to try in VisualARQ |
| Duplicate a style | **done** | Button Duplicate. `TheWindowMakesRenamesChangesAndDeletesStyles` |
| Delete a style, only when nothing uses it | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Button Delete, which says why not. `StylesAreMadeRenamedAndDeleted` in `RailingStyleTests.cs` |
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
| Height by style | **done** | `Height`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Add and delete rails, posts and balusters freely | **missing** | The parts are fixed. Not in description as a list; it says each kind can be left out |

### Rail

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Top rail | **done** | `Top rail diameter`. `OnlyARailingWithBarsCanGoWithoutATopRail` |
| More rails, in the middle or at the bottom | **differs** | Ours has horizontal bars at equal gaps. `BarsRunAlongThePath`. Single rails: library issue 139 |
| Place across the path: exterior, centre, interior | **waits on OPO** | Library issue 156 |
| Distance from the path, sideways | **waits on OPO** | Library issue 156 |
| Place in height: top, centre, bottom | **waits on OPO** | Library issue 139 asks for a middle and a bottom rail |
| Distance up or down from that place | **waits on OPO** | Library issue 156 |
| Orientation on a slope: profile square to the rail (Aligned) or upright (Vertical) | **waits on OPO** | The railing-guard object has no orientation parameter. Tried in VisualARQ 3.2: Aligned |
| End cut: square or plumb | **waits on OPO** | The object has no end cut. Tried in VisualARQ 3.2: Plumb |
| Margin: how far the rail stops before the ends of the path | **waits on OPO** | Library issue 156 |
| Corner in plan: none, break or mitre | **differs** | Ours is always a square end, with an open notch outside the corner. Library issue 139, point 5 |
| Corner where the slope changes: none, break, mitre or flat | **waits on OPO** | The object has no corner parameter. Tried in VisualARQ 3.2: Miter or Flat |
| Profile from the list, or your own, with its sizes | **waits on OPO** | Round only. Library issue 139 |
| Turn of the profile | **waits on OPO** | Library issue 157 |

### Post

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Posts at both ends and at every corner | **done** | `posts_and_balusters_are_spread_over_each_stretch` |
| Posts in between, at a distance you set | **done** | `Distance of posts`. Ours only: the help names none in VisualARQ |
| Leave the posts out | **waits on OPO** | OPO leaves them out only for glass in a base channel and for a handrail on a wall. Library issue 156 |
| Place across the path: exterior, centre, interior | **waits on OPO** | Library issue 156 |
| Distance from the path, sideways | **waits on OPO** | Library issue 156 |
| Distance of the end posts from the ends of the path | **waits on OPO** | Library issue 139 |
| Profile from the list, or your own, with its sizes | **waits on OPO** | Square only, `Size of posts`. Library issue 139 |
| Turn of the profile | **waits on OPO** | Library issue 157 |
| Posts stand square to their own stretch | **waits on OPO** | Ours are square to the first stretch. Library issue 139, point 3 |

### Baluster

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Balusters between the posts | **done** | `BalustersAndPostsAreSpreadOverEachStretch` |
| Leave them out | **differs** | You can only change them for horizontal bars. `OnlyARailingWithBarsCanGoWithoutATopRail` |
| Place across the path: interior, centre, exterior | **waits on OPO** | Library issue 156 |
| Distance from the path, sideways | **waits on OPO** | Library issue 156 |
| Largest distance along the path, axis to axis | **differs** | Ours sets the clear gap between them, `Gap of balusters`. Not in description |
| Spread: from the start, middle or end, or evenly (Justify) | **waits on OPO** | Ours is always evenly. Library issue 156 |
| Margin between the posts and the nearest baluster | **waits on OPO** | Ours can even stand in a post. Library issue 139, point 4 |
| Gap at the top | **waits on OPO** | Library issue 156 |
| Gap at the bottom | **done** | `Gap at the bottom`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Profile from the list, or your own, with its sizes | **waits on OPO** | Round only, `Baluster diameter` |
| Turn of the profile | **waits on OPO** | Library issue 157 |

### Ours only

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Infill of horizontal bars | **done** | `BarsRunAlongThePath`. VisualARQ does it with more rails |
| The opening under the top rail stays within the gap you set | **missing** | Ours is 188 mm for a 100 mm gap at 1 m height. OPO's newer railing does it (library 144): take that one |
| Infill of glass or mesh | **missing** | The help names none. Our description offers what OPO has. OPO's newer engine makes them (opo-rs 103): take that one |

## Control points and arrows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One point at each end, and one at each point of the path | **done** | `EachPointMovesInPlanAndUpAndDown` |
| They move to any side and up or down | **done** | `a_point_moves_to_every_side_and_up_and_down` |
| A railing from a curve has all control points of that curve | **waits on OPO** | Needs curved paths: OPO issue 65. `docs/behaviour/34` |
| They show as Rhino's control points do, with F10 | **differs** | Ours show for one selected object, and for several with `PointsOn`; F10 does nothing. Not in description |

## Edits and other commands

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Open the properties: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Railing > Properties | **missing** | Our code adds nothing to the right-click menu. Description 25 has it |
| Open its style: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PropertiesTests.Styled` |
| Open its style: long right-click, Railing > Style Properties | **missing** | Not in description |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **missing** | Not in description |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `docs/behaviour/24` describes `SelRailings`. `SelectionTests`; skipping hidden and locked ones is not tested |
| Split at points, or with curves that cross it | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `EditToolKindsTests.ARailingAndACurtainWallAreSplitAtAPoint`. Curves that cross it: the same code as for walls, not tried on a railing |
| Fillet two railings; with radius, join, trim | **differs** | Radius 0 works: `EditToolKindsTests.TwoRailingsAndTwoCurtainWallsMeetInAFilletOfNoRadius`. A radius is refused, as it needs curved paths (opo issues 65 and 70) |
| Flip the direction | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `FlipDirection`. `EditToolKindsTests` |
| Add, subtract and extract solids | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SolidKindsTests.ARailingTakesAndGivesBackSolids` |
| Add and remove interferences | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | same code as walls: `SolidsTests`; not tried on this kind in Rhino |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | `MovingRailings`, `RotatingRailings`, `MirroringRailings` |

## With other objects

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A railing that follows a stair by itself | **unsure** | The help names none. Ours: draw it sloping. In the description under Later |
| A railing goes along with its level | **done** | `ARailingGoesAlongWithItsLevel` |
| A railing can close off a room | **done** | After `SpatialElementSet`. `ARailingOfCurvaLiteCanCloseARoomButOneWallIsNoChoice` |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Plan: rails, posts and balusters seen from above, filled where they are cut | **done** | `APlanDrawingShowsARailingUnderTheCutFromAbove`, `APlanDrawingFillsThePostsAndBalustersThatItCuts` |
| Sections and section drawings | **done** | `ASectionFillsWhatItCutsAndShowsTheRestBehind` |
| A file opens without the plug-in, as blocks | **done** | `WithoutCurvaLiteARailingIsAnOrdinaryBlock` |

## Missing, in order of importance for an architect

1. Curved railings, from arcs and free curves (waits on OPO, issue 65).
2. Parts you add and delete freely: several rails, at the top, middle or bottom (waits on OPO, library issue 139).
3. Other profiles for rails, posts and balusters, also your own (waits on OPO, library issue 139).
4. Closed corners of the top rail, with mitre or break (waits on OPO, library issue 139).
5. Rail beside the path, as for a handrail: side and offset for each part (waits on OPO).
6. Going on with the next railing in the same command.
7. Distance of the posts and rails from the ends of the path (waits on OPO).
8. Spread of the balusters from the start, middle or end, and the margin at the posts (waits on OPO).
9. A new path or new end points from the panel.
10. Split, fillet and flip.
11. Materials, layers, colours and fills per part.
12. The right-click menu to reach the settings, and selecting all railings.
13. Grasshopper styles, parameters and IFC export.

Lines: 78 done, 11 differ, 10 missing, 28 wait on OPO, 8 unsure.
