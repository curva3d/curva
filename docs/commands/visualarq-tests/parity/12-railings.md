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

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Command to draw a railing | **done** | `Railing`. `BalustersAndPostsAreSpreadOverEachStretch` | **untested branch**: railing.rs on railings-main, Railing command |
| Button Railing on the Objects toolbar, left click | **done** | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` | **untested branch**: toolbar button not read; railings-main |
| The same button, right click: Railing Styles | **done** | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` | **waiting for styles**: no railing style command |
| Toolbar Railings of its own: Railing, Railing Styles, Railing from Curves | **done** | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` | **untested branch**: railings-main; no Railing Styles entry |
| Menu Railing: Railing, from curves, Railing Styles | **done** | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` | **untested branch**: railings-main; no Railing Styles entry |
| Command for railing styles | **done** | `RailingStyles`. `EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for styles**: no railing style command |

## Ways of making it

### 1. Along points

Steps in VisualARQ:

1. Start the command. The insert panel opens. Pick the style and the other settings. The option `FromCurves` is on the command line.
2. Click points along the path, as many as you like.
3. Enter or right click finishes this railing.
4. Carry on with the next railing. Enter or Esc ends the command.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Pick style and settings first, and change them while drawing | **done** | `Railing` opens the panel. `ItWorksWithThePanelOpen` | **untested branch**: railing_rows.rs panel on railings-main |
| Click any number of points | **done** | Prompts "Start of railing", "Next point". `BalustersAndPostsAreSpreadOverEachStretch` | **untested branch**: railing.rs prompts for points |
| Points can have different heights, so a railing can slope | **done** | `APathCanSlope`, `a_sloping_path_carries_everything_along` | **to check**: sloping heights not confirmed |
| Enter or right click finishes the railing | **done** | `BalustersAndPostsAreSpreadOverEachStretch` | **to check**: Enter and right click finish not confirmed |
| The command then goes on with the next railing | **differs** | Ours ends after one railing. `docs/behaviour/34` | **missing**: ends after one railing |
| Esc | **unsure** | Ours makes nothing: `EscMakesNothingAndAnImpossiblePointIsAskedAgain`. What VisualARQ keeps: to try in VisualARQ | **to check**: Esc behaviour not confirmed |
| Curved stretches while drawing | **unsure** | The help names no arc option: to try in VisualARQ | **waiting for OPO**: curved stretches need OPO (issue 65) |
| A closed railing, back to its start | **unsure** | Ours has two ends. The help asks for open curves: to try in VisualARQ | **missing**: open curves only; closed railing not supported |
| Live preview while drawing | **done** | `ThePreviewShowsTheWholeRailing` | **untested branch**: preview is the real railing (railing.rs) |

### 2. From curves

Steps in VisualARQ:

1. Start the command. Pick the style and the other settings in the insert panel.
2. Choose `FromCurves` on the command line, or start with the button Railing from Curves.
3. Pick one or more curves of any shape. They must be open.
4. Enter or right click finishes.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| The button Railing from Curves | **done** | `ToolbarTests.TheRailingButtonForCurvesMakesOneAlongTheCurve` | **untested branch**: FromCurves mode on railings-main; button not read |
| The option `FromCurves` | **done** | With its own button. `EachOpenCurveGivesOneRailingAndTheRestIsSkipped` | **untested branch**: FromCurves option in railing.rs |
| Several curves at once | **done** | The same test | **to check**: several curves not confirmed |
| Lines and polylines give one railing for each curve | **done** | The same test | **untested branch**: open lines and polylines (railing.rs) |
| Arcs and free curves | **waits on OPO** | Ours skips them with a message. OPO issue 65. `docs/behaviour/34` | **waiting for OPO**: arcs and free curves need OPO (issue 65) |
| Closed curves are not taken | **done** | Skipped with a message. The same test | **to check**: closed curves skip not confirmed |
| The curves stay in the model | **unsure** | Ours stay. The help does not say: to try in VisualARQ | **to check**: curves kept not confirmed |

### 3. With parts of your own profile

Steps in VisualARQ: draw a flat closed curve; run Profile from Curve and name it; in Railing Styles pick it for the rail, the post or
the baluster; draw the railing as in way 1 or 2.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Rail, post or baluster with a profile of your own | **waits on OPO** | OPO has a round rail, square posts and round balusters. Library issue 139 asks for other profiles | **waiting for styles**: profiles are style parts |

### 4. From a Grasshopper definition

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A style made by Grasshopper, along the path | **missing** | Not in description | **waiting for styles**: needs a style system |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| FromCurves | **done** | With its own button. | **untested branch**: FromCurves option |
| Start style | **differs** | Ours: one with balusters and one with horizontal bars, and stays so. VisualARQ 3.2, tried once: posts 50 x 50 mm at the ends, balusters 20 x 20 mm spread evenly at 200 mm at most, 20 mm free at the top | **waiting for styles**: style option removed; profiles need style objects |
| Start height: from the style | **done** | 1 m by style. VisualARQ 3.2 the same, as tried | **untested branch**: Height option, default 1000 |
| Start alignment | **done** | Centre. VisualARQ 3.2 the same, as tried | **untested branch**: Alignment option, Centre default |
| Start alignment offset | **unsure** | Ours: 0. VisualARQ: to try in VisualARQ | **untested branch**: Offset option, default 0 |
| Start load bearing | **unsure** | Ours: No. VisualARQ: to try in VisualARQ | **untested branch**: LoadBearing option, default off |

## The insert dialog

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A panel opens when the command starts and closes when it ends | **done** | `Railing`. `ItWorksWithThePanelOpen`, `TheSettingsOnTheCommandLineAreThoseOfTheRailing` | **untested branch**: railing_rows.rs panel |
| It shows every setting of the object | **differs** | Only the settings marked done below. Sizes of the finished object are empty in it | **to check**: every setting in panel not confirmed |
| Each setting is also an option on the command line, such as `Height=3` | **done** | `SeveralOptionsWorkTogetherAndBetweenPoints`, `AnOptionWithoutAValueStillAsks` | **untested branch**: OptionDef options in railing.rs |
| The panel can be docked | **done** | `InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen` | **to check**: docking not confirmed |
| Groups that fold open and shut: General, Display, Geometry, Location | **done** | `InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`, `AFoldedGroupStaysFoldedInTheNextWindow` | **to check**: panel groups not confirmed |
| A picture of the chosen style, in plan and in 3D, which folds away | **done** | `InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut` | **waiting for styles**: style pictures need style objects |
| The settings you used last are there the next time | **done** | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` | **to check**: remembered values not confirmed |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| One page for railings in Rhino's Properties panel, for one or several at once | **done** | `ThePanelChangesThemAndShowsTheLengthAndTheVolume` | **to check**: railing_rows.rs shows some rows; Name not seen |
| Name | **done** | `Name`. `EveryWallSettingCanBeChanged` shows the shared text field | **to check**: Name not seen in railing rows |
| Description | **done** | `Description`, the same field | **to check**: Description not seen in railing rows |
| Style, from the list of the file | **done** | `Style`. `styles_change_every_railing_that_has_them` | **waiting for styles**: style list needs style objects |
| Tag | **done** | `Tag` | **to check**: Tag not seen in railing rows |
| Load bearing | **done** | `Load bearing`, information only | **untested branch**: LoadBearing option |
| Volume, shown | **done** | `ThePanelChangesThemAndShowsTheLengthAndTheVolume` | **to check**: volume not seen in railing rows |
| Length, shown | **done** | `ThePanelChangesThemAndShowsTheLengthAndTheVolume` | **untested branch**: Length row in railing_rows.rs |
| Height: of the style, or its own | **done** | `it_keeps_its_own_height_until_that_is_taken_away` | **untested branch**: Height option |
| Elevation, at the lowest point of the path | **done** | `Elevation`. `ThePanelChangesThemAndShowsTheLengthAndTheVolume` | **untested branch**: Elevation option |
| Path curve: pick another curve with the Curve icon | **done** | Button Location… in the panel runs `SetPath`. `EditToolTests.AWallTakesThePathOfACurve` is the same command for walls; a closed curve is refused. `SetPointTests.TheLocationButtonOffersWhatTheKindCanDo` | **to check**: path change command not found on branch |
| Start and end point: pick a new one with the Point icon | **done** | Button Location… and the command `SetPoint` of the kind, with option Start or End. `SetPointTests` | **to check**: start and end point change not confirmed |
| Alignment: left, centre, right of the path | **done** | `TheAlignmentSaysWhichSideLiesOnThePath` | **untested branch**: Alignment option |
| Alignment offset | **done** | `alignment_and_offset_move_it_beside_its_path` | **untested branch**: Offset option |
| Isocurve density | **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description | **waiting for styles**: isocurve density is a style attribute |
| Show isocurves, on or off | **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object | Not in description | **waiting for styles**: isocurves are a style attribute |
| Plan visibility: hidden, projection, or projection with what is overhead | **done** | Hidden: `PlanVisibilityTests.AHiddenCurtainWallRailingOrStairIsNotSeenWhereTheFloorPlanCuts`. The three choices on a beam and a slab: `PlanVisibilityTests` | **to check**: plan visibility not confirmed in code |
| Link to guides, on or off | **differs** | A Guides page has it the other way round: `Let go from guides`. `a_railing_moves_or_has_its_points_on_the_guide_moved` | **to check**: guide link not confirmed in code |
| Link to levels, on or off. The level must allow it as well | **done** | `Link to level`. `ARailingGoesAlongWithItsLevel` | **missing**: Link option only on stairs branch |
| Section attributes of one object: fill and outline where it is cut | **unsure** | Rhino's own page can be there for our blocks; no test sets it | **waiting for styles**: section attributes need style objects |
| Parameters: your own fields, by object, by style or for the whole file, shown in tags, spaces and tables | **partly** (`field_kinds.rs`; style tab tried only for wall styles) | Not in description | **to check**: user fields not confirmed for railings |
| IFC export, as the right IFC type by itself | **waits on OPO** | OPO's writer takes only walls and what is in them (opo-rs issue 118). `ExportToIFC` leaves the object out and says so: `ifc.rs: each_kind_that_is_not_written_is_named_in_the_message` | **waiting for OPO**: no railing IFC writer on the branch |

## Style settings

In VisualARQ a style is a list of parts. You can add any number of rails, posts and balusters, and delete each of them. In
Curva Lite a style has one top rail, posts and one kind of infill.

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A window with all styles of this kind | **done** | `RailingStyles`. `AFileStartsWithTwoStyles`, `EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for styles**: style parts need style objects |
| New style | **differs** | New copies the first style. VisualARQ also adds a ready style without a wizard; its values: to try in VisualARQ | **waiting for styles**: style parts need style objects |
| Duplicate a style | **done** | Button Duplicate. `TheWindowMakesRenamesChangesAndDeletesStyles` | **waiting for styles**: style parts need style objects |
| Delete a style, only when nothing uses it | **done** | Button Delete, which says why not. `StylesAreMadeRenamedAndDeleted` in `RailingStyleTests.cs` | **waiting for styles**: style parts need style objects |
| Rename a style | **done** | Type in Name. `TheWindowMakesRenamesChangesAndDeletesStyles` | **waiting for styles**: style parts need style objects |
| A change to a style changes every object that has it | **done** | OK makes one undo step. `ChangingAStyleChangesItsWallsInOneStep` | **waiting for styles**: style parts need style objects |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done**; the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too | **waiting for styles**: style parts need style objects |
| A picture of the style in plan or 3D, which you can turn, zoom and click parts in | **missing** | The model shows the changes while the window is open. Not in description | **waiting for styles**: style parts need style objects |
| Parts of a style in a tree, with arrows to move them up and down | **missing** | One page of values. Not in description | **waiting for styles**: style parts need style objects |
| Style made from a Grasshopper definition, with a wizard of 4 steps, and editing it again | **missing** | Not in description | **waiting for styles**: style parts need style objects |
| Parameters tab: your own fields, with values by style | **done** | `AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne` (style value, then the value of one object goes first) | **waiting for styles**: style parts need style objects |
| Attributes by style and by part: layer and visibility | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (layer and visibility, by style and by part) | **waiting for styles**: style parts need style objects |
| Attributes: render material | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (render material) | **waiting for styles**: style parts need style objects |
| Attributes: display colour, line type and scale, print colour, print width | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` | **waiting for styles**: style parts need style objects |
| Attributes: section style, the fill and outline where it is cut | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (section style) | **waiting for styles**: style parts need style objects |
| Each attribute can come from the object, its parent, the layer or the projection | **done** | `AttributeTests.EachPartOfAStyleHasItsOwnLook`, `EveryChoiceInTheWindowCanBeMade`, `EveryKindOfObjectFollowsItsStyle` (by object, parent, layer, display) | **waiting for styles**: style parts need style objects |
| Height by style | **done** | `Height`. `EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for styles**: style parts need style objects |
| Add and delete rails, posts and balusters freely | **missing** | The parts are fixed. Not in description as a list; it says each kind can be left out | **waiting for styles**: style parts need style objects |

### Rail

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Top rail | **done** | `Top rail diameter`. `OnlyARailingWithBarsCanGoWithoutATopRail` | **untested branch**: RailDiameter, top rail |
| More rails, in the middle or at the bottom | **differs** | Ours has horizontal bars at equal gaps. `BarsRunAlongThePath`. Single rails: library issue 139 | **untested branch**: Infill rails; equal gaps only |
| Place across the path: exterior, centre, interior | **waits on OPO** | Library issue 156 | **waiting for OPO**: across-path placement needs OPO (issue 156) |
| Distance from the path, sideways | **waits on OPO** | Library issue 156 | **waiting for OPO**: sideways distance needs OPO (issue 156) |
| Place in height: top, centre, bottom | **waits on OPO** | Library issue 139 asks for a middle and a bottom rail | **waiting for OPO**: rail height placement needs OPO (issue 139) |
| Distance up or down from that place | **waits on OPO** | Library issue 156 | **waiting for OPO**: up or down distance needs OPO (issue 156) |
| Orientation on a slope: profile square to the rail (Aligned) or upright (Vertical) | **waits on OPO** | The railing-guard object has no orientation parameter. Tried in VisualARQ 3.2: Aligned | **waiting for OPO**: railing-guard has no orientation input |
| End cut: square or plumb | **waits on OPO** | The object has no end cut. Tried in VisualARQ 3.2: Plumb | **waiting for OPO**: railing-guard has no end cut input |
| Margin: how far the rail stops before the ends of the path | **waits on OPO** | Library issue 156 | **untested branch**: RailStopStart and RailStopEnd options |
| Corner in plan: none, break or mitre | **differs** | Ours is always a square end, with an open notch outside the corner. Library issue 139, point 5 | **waiting for OPO**: always a square end (issue 139, point 5) |
| Corner where the slope changes: none, break, mitre or flat | **waits on OPO** | The object has no corner parameter. Tried in VisualARQ 3.2: Miter or Flat | **waiting for OPO**: railing-guard has no corner input |
| Profile from the list, or your own, with its sizes | **waits on OPO** | Round only. Library issue 139 | **waiting for styles**: profiles are style parts |
| Turn of the profile | **waits on OPO** | Library issue 157 | **waiting for styles**: profiles are style parts |

### Post

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Posts at both ends and at every corner | **done** | `posts_and_balusters_are_spread_over_each_stretch` | **untested branch**: PostSpacing; end posts at each stretch end |
| Posts in between, at a distance you set | **done** | `Distance of posts`. Ours only: the help names none in VisualARQ | **untested branch**: PostSpacing option |
| Leave the posts out | **waits on OPO** | OPO leaves them out only for glass in a base channel and for a handrail on a wall. Library issue 156 | **waiting for OPO**: leaving posts out needs OPO (issue 156) |
| Place across the path: exterior, centre, interior | **waits on OPO** | Library issue 156 | **waiting for OPO**: across-path placement needs OPO (issue 156) |
| Distance from the path, sideways | **waits on OPO** | Library issue 156 | **waiting for OPO**: sideways distance needs OPO (issue 156) |
| Distance of the end posts from the ends of the path | **waits on OPO** | Library issue 139 | **waiting for OPO**: end post distance needs OPO (issue 139) |
| Profile from the list, or your own, with its sizes | **waits on OPO** | Square only, `Size of posts`. Library issue 139 | **waiting for styles**: profiles are style parts |
| Turn of the profile | **waits on OPO** | Library issue 157 | **waiting for styles**: profiles are style parts |
| Posts stand square to their own stretch | **waits on OPO** | Ours are square to the first stretch. Library issue 139, point 3 | **waiting for OPO**: posts square to own stretch (issue 139) |

### Baluster

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Balusters between the posts | **done** | `BalustersAndPostsAreSpreadOverEachStretch` | **untested branch**: BalusterDiameter and BalusterSpacing |
| Leave them out | **differs** | You can only change them for horizontal bars. `OnlyARailingWithBarsCanGoWithoutATopRail` | **untested branch**: Infill option picks rails, not balusters |
| Place across the path: interior, centre, exterior | **waits on OPO** | Library issue 156 | **waiting for OPO**: across-path placement needs OPO (issue 156) |
| Distance from the path, sideways | **waits on OPO** | Library issue 156 | **waiting for OPO**: sideways distance needs OPO (issue 156) |
| Largest distance along the path, axis to axis | **differs** | Ours sets the clear gap between them, `Gap of balusters`. Not in description | **untested branch**: BalusterSpacing clear gap option |
| Spread: from the start, middle or end, or evenly (Justify) | **waits on OPO** | Ours is always evenly. Library issue 156 | **waiting for OPO**: spread modes are not an OPO input (issue 156) |
| Margin between the posts and the nearest baluster | **waits on OPO** | Ours can even stand in a post. Library issue 139, point 4 | **waiting for OPO**: margin is an OPO input (issue 139, point 4) |
| Gap at the top | **waits on OPO** | Library issue 156 | **waiting for OPO**: gap at top needs OPO (issue 156) |
| Gap at the bottom | **done** | `Gap at the bottom`. `EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for OPO**: gap at bottom needs OPO (issue 156) |
| Profile from the list, or your own, with its sizes | **waits on OPO** | Round only, `Baluster diameter` | **waiting for styles**: profiles are style parts |
| Turn of the profile | **waits on OPO** | Library issue 157 | **waiting for styles**: profiles are style parts |

### Ours only

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Infill of horizontal bars | **done** | `BarsRunAlongThePath`. VisualARQ does it with more rails | **untested branch**: Infill rails option |
| The opening under the top rail stays within the gap you set | **missing** | Ours is 188 mm for a 100 mm gap at 1 m height. OPO's newer railing does it (library 144): take that one | **waiting for OPO**: top rail gap needs the newer OPO railing |
| Infill of glass or mesh | **missing** | The help names none. Our description offers what OPO has. OPO's newer engine makes them (opo-rs 103): take that one | **to check**: Infill glass and mesh options exist; drawing not checked |

## Control points and arrows

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| One point at each end, and one at each point of the path | **done** | `EachPointMovesInPlanAndUpAndDown` | **to check**: control points per end and point not confirmed |
| They move to any side and up or down | **done** | `a_point_moves_to_every_side_and_up_and_down` | **to check**: moving points not confirmed |
| A railing from a curve has all control points of that curve | **waits on OPO** | Needs curved paths: OPO issue 65. `docs/behaviour/34` | **waiting for OPO**: curved paths need OPO (issue 65) |
| They show as Rhino's control points do, with F10 | **differs** | Ours show for one selected object, and for several with `PointsOn`; F10 does nothing. Not in description | **to check**: control point display not confirmed |

## Edits and other commands

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Open the properties: button or menu, then pick the object | **done** | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` | **to check**: properties opening not confirmed |
| Open the properties: double-click the object | **done** | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` | **to check**: double-click not confirmed |
| Open the properties: long right-click, Railing > Properties | **missing** | Our code adds nothing to the right-click menu. Description 25 has it | **interface**: object menu, a design choice for the interface thread; no right-click entries for railings |
| Open its style: button or menu, then pick the object | **done** | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` | **waiting for styles**: style properties need style objects |
| Open its style: Alt, Shift or Ctrl with a double-click | **done** | `PropertiesTests.Styled` | **waiting for styles**: style properties need style objects |
| Open its style: long right-click, Railing > Style Properties | **missing** | Not in description | **waiting for styles**: style properties need style objects |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **missing** | Not in description | **interface**: object menu, a design choice for the interface thread; no right-click shortcuts for railings |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done** | `docs/behaviour/24` describes `SelRailings`. `SelectionTests`; skipping hidden and locked ones is not tested | **missing**: no SelRailings command on railings-main |
| Split at points, or with curves that cross it | **done** | `EditToolKindsTests.ARailingAndACurtainWallAreSplitAtAPoint`. Curves that cross it: the same code as for walls, not tried on a railing | **to check**: split at points not confirmed |
| Fillet two railings; with radius, join, trim | **differs** | Radius 0 works: `EditToolKindsTests.TwoRailingsAndTwoCurtainWallsMeetInAFilletOfNoRadius`. A radius is refused, as it needs curved paths (opo issues 65 and 70) | **to check**: fillet radius not confirmed |
| Flip the direction | **done** | `FlipDirection`. `EditToolKindsTests` | **to check**: flip for railings not confirmed |
| Add, subtract and extract solids | **done** | `SolidKindsTests.ARailingTakesAndGivesBackSolids` | **to check**: solid operations not confirmed |
| Add and remove interferences | **done** | same code as walls: `SolidsTests`; not tried on this kind in Rhino | **to check**: interferences not confirmed |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | `MovingRailings`, `RotatingRailings`, `MirroringRailings` | **to check**: move, copy, mirror, undo not confirmed |

## With other objects

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| A railing that follows a stair by itself | **unsure** | The help names none. Ours: draw it sloping. In the description under Later | **to check**: following a stair not confirmed |
| A railing goes along with its level | **done** | `ARailingGoesAlongWithItsLevel` | **missing**: no link to level option on railings-main |
| A railing can close off a room | **done** | After `SpatialElementSet`. `ARailingOfCurvaLiteCanCloseARoomButOneWallIsNoChoice` | **to check**: closing a room not confirmed |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite | Curva |
|---|---|---|---|
| Plan: rails, posts and balusters seen from above, filled where they are cut | **done** | `APlanDrawingShowsARailingUnderTheCutFromAbove`, `APlanDrawingFillsThePostsAndBalustersThatItCuts` | **to check**: plan drawing not confirmed |
| Sections and section drawings | **done** | `ASectionFillsWhatItCutsAndShowsTheRestBehind` | **to check**: section drawing not confirmed |
| A file opens without the plug-in, as blocks | **done** | `WithoutCurvaLiteARailingIsAnOrdinaryBlock` | **to check**: plugin-free file not confirmed |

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
