# Spaces: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/16-spaces.md`. Core: `space.rs`, `room.rs`, `space_room.rs`, `area.rs`. Tests: `spaces.rs`, `rooms.rs`,
`SpaceTests.cs`, `SpaceStyleTests.cs`, `SpaceViewTests.cs`, `SpaceSharingTests.cs`, `SpatialElementTests.cs`. OPO has no space object yet
(library issue 141); Curva Lite keeps its own record meanwhile, so nothing on this list waits for it but IFC.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to make spaces | **done** | `Space`. `ItFillsTheRoomAroundTheClick` |
| Button Space on the Documentation toolbar, left click: from a point | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Space Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Toolbar Spaces of its own: Space, Space Styles, From Curve, From Surface, Element Set, Element Unset | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Menu Space: Space (From Point), From Curve, From Planar Surface, Element set, Element unset, Space Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command for space styles | **done** | `SpaceStyles`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Command to give a space another outline | **done** | `SpaceSetOutline`. `AnotherOutlineKeepsEverythingElse` |
| Command to make any object close off rooms | **done** | `SpatialElementSet`. `ALineASurfaceAMeshAndABlockDoTheSame` |
| Command to turn that off again | **done** | `SpatialElementUnset`. `ARailingOfCurvaLiteCanCloseARoomButOneWallIsNoChoice` |

## Ways of making it

### 1. From a point in a room

Steps in VisualARQ:

1. Start the command.
2. Click inside a room.
3. The insert window opens: type the name, choose the area type (Usable or Built) and the style. Click OK.
4. Click in the next room, and so on. Right click, Enter or Esc ends.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Click inside a room; everything that is closed off around it is filled | **done** | Prompt "Point in a room". `ItFillsTheRoomAroundTheClick` |
| The window for name, area type and style comes after each click, with OK | **differs** | Our panel is open from the start and you can change it between clicks. A name stays for the next room too |
| Click more rooms in one command | **done** | `OneCommandFillsSeveralRoomsAndEscKeepsThem` |
| A hatch and a label with the name and the values | **done** | `SpacesLookRight` |
| The room is closed off by walls, curtain walls, columns and objects that were set to do so | **done** | `CurtainWallsAndColumnsCloseARoomAndAColumnInItIsLeftOut`, `ASolidClosesARoomAlsoWithADoorInIt` |
| These can start at different heights, on one floor | **done** | `only_what_is_on_the_same_floor_counts` |
| A room that is not closed still gives a space, with 0 as its values | **done** | `ARoomThatIsNotClosedGivesASpaceWithoutAHatch` |
| The outline of the room shows while you move the cursor | **unsure** | Ours does: `ItStaysFlatAndItsPreviewShowsTheRoom`. The help does not say: to try in VisualARQ |

### 2. From curves

Steps in VisualARQ:

1. Click the button From Curve, or the menu.
2. Select a closed flat curve.
3. The insert window opens: name, area type, style. Click OK.
4. Pick the next one, or right click to end.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| The button From Curve | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.AButtonMakesItsObjectFromWhatIsPicked` |
| The option to do it | **done** | Option `FromCurves` of `Space`, with its own button. `EachClosedFlatCurveGivesOneAndTheRestIsSkipped` |
| One curve at a time, each with its own name | **differs** | Ours takes several curves at once, all with the same name |
| A space with a hole, from one curve in another | **unsure** | VisualARQ 3.2 asks for one curve at a time, so each gives its own space. Ours: one space for each curve |

### 3. From flat surfaces

Steps in VisualARQ: the same as way 2, with the button From Planar Surface and a flat surface.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| The button From Planar Surface | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.AButtonMakesItsObjectFromWhatIsPicked` |
| The option to do it | **done** | Option `FromSurfaces` of `Space`, with its own button. `ASurfaceGivesOneWithItsHoles` |
| Holes in the surface are holes in the space | **done** | `ASurfaceGivesOneWithItsHoles`. Tried once |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite |
|---|---|---|
| FromCurves, FromSurfaces | **done** | With its own button. |
| Start area type | **done** | Usable. VisualARQ 3.2 the same each time, as tried |
| Start style | **differs** | Ours: Room, a solid light fill with name and area. VisualARQ 3.2, as tried: Default |
| Start height: that of its level, 3 m with one level or none | **done** | `TheHeightIsThatOfItsLevelOrThreeMetres` |
| Start name | **differs** | Ours: empty. VisualARQ 3.2, as tried: `New space`, each time |

## The insert dialog

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with name, area type and style | **done** | `Space` shows these and all other settings. `ThePanelTheWindowOfStylesAndThePreviewLookRight` |
| OK makes the space; Cancel leaves it out | **differs** | Ours has no OK: the click makes it |
| The settings you used last are there the next time | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One page for spaces in Rhino's Properties panel, for one or several at once | **done** | `ThePanelChangesThemAndShowsTheirSizes` |
| Name, shown in the label | **done** | `Name`. `TheLabelHasTheValuesOfTheSpaceAndKeepsWhatItDoesNotKnow` |
| Description | **done** | `Description` |
| Style, from the list of the file | **done** | `Style`. `styles_change_how_spaces_look` |
| Tag | **done** | `Tag`. The help does not list it for spaces |
| Area type, shown only: to change it you make a new space | **done** | `Area type`. `ThePanelChangesThemAndShowsTheirSizes` |
| Area, volume and perimeter, shown | **done** | `ThePanelChangesThemAndShowsTheirSizes` |
| Height: by level, or its own | **done** | Empty means by level. `a_space_can_go_up_to_the_next_level_again` |
| Plan visibility and isocurves | **unsure** | The help lists no Display group for spaces: to try in VisualARQ |
| Link to levels, on or off | **done** | `Link to level`. `ASpaceGoesAlongWithItsLevel` |
| Link to guides, on or off | **unsure** | The help does not say if it applies to spaces. Ours has none: guides do not hold spaces |
| Parameters: your own fields, such as a floor finish or a cost, by object, by style or for the file, also in the label | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.ASpaceLabelShowsAFieldOfTheFileAndTheOwnValueOfTheSpace`, `field_kinds.rs`) | In the description under Later |
| IFC export, as IfcSpace | **waits on OPO** | Library issue 141. `docs/behaviour/33` |

## Style settings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with all styles of this kind | **done** | `SpaceStyles`. `AFileStartsWithTwoStyles`, `EveryValueOfAStyleCanBeChangedInItsWindow` |
| New style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Adds one at once, as VisualARQ does. `StylesAreMadeRenamedAndDeleted` in `SpaceStyleTests.cs` |
| Duplicate, rename, and delete when nothing uses it | **done** | The same test |
| A change to a style changes every space that has it | **done** | `styles_change_how_spaces_look` |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function); the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too |
| A picture of the style in plan or 3D | **missing** | The model shows the changes while the window is open. Not in description |
| Attributes: layer and visibility | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Layer, visibility, colours, line type and print width are in the style window and follow the style. `AttributeTests` (`EveryKindOfObjectFollowsItsStyle`, `EveryChoiceInTheWindowCanBeMade`) |
| Attributes: text font, text height, alignment, and the Rhino annotation style | **differs** | Ours has `Text height` only. Not in description |
| Attributes: model scale of the text | **missing** | Not in description |
| Attributes: display colour, line type and scale, print colour, print width | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Layer, visibility, colours, line type and print width are in the style window and follow the style. `AttributeTests` (`EveryKindOfObjectFollowsItsStyle`, `EveryChoiceInTheWindowCanBeMade`) |
| Attributes: hatch pattern, its turn, scale and colour | **done** | `Hatch`, `Hatch scale`, `Hatch turn`, `Hatch colour`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| General: show the outline in plan view | **done** | `Outline in plan`. `AFloorPlanShowsOnlyTheSpacesOfItsLevelAndTheOutlineWhereTheStyleSays` |
| General: show the outline in 3D views | **done** | `Outline in other views`. The same test |
| Label: show a border | **done** | `Border around label`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Label: show the hatch below the label | **done** | `Hatch below label`. The same test |
| Label contents: text with values in it, such as `%<area>%`, name, perimeter, height, volume | **done** | `Label`. `TheLabelHasTheValuesOfTheSpaceAndKeepsWhatItDoesNotKnow` |
| Label contents: your own parameters of the object or the style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.ASpaceLabelShowsAFieldOfTheFileAndTheOwnValueOfTheSpace`) | Needs parameters. Not in description |
| Decimals in the label follow the display precision of the document | **done** | `NumbersHaveAsManyDecimalsAsTheModelShows` |
| Type the label on several lines in a large box | **unsure** | Ours is one text field with a sign for a new line. No test of typing lines |
| Start values: hatch, outline and label of a new style | **unsure** | Ours: solid fill, outline in plan only, name and area, text 200 mm, no border. VisualARQ: to try in VisualARQ |

## Control points and arrows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A point in the room. Dragging it into another room fills that one | **done** | `TheTwoControlPointsChangeTheRoomAndTheLabel` |
| A point on the label, which moves only the label | **done** | `TheTwoControlPointsChangeTheRoomAndTheLabel` |
| A space from a curve or surface has the points of its outline instead | **done** | `a_space_from_an_outline_has_its_corners` |
| Outline points on curved edges work as the curve's own points | **differs** | Ours has a curve as short straight pieces, with points only at real corners. Not in description |
| They show as Rhino's control points do, with F10 | **differs** | Ours show when one space alone is selected; F10 does nothing. Not in description |

## Edits and other commands

### Set another outline

Steps in VisualARQ: run Space Set Contour; select the space; click a point in another room, or choose From Curve or From Planar
Surface and pick one. The settings stay.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A point in another room | **done** | `SpaceSetOutline`. `AnotherOutlineKeepsEverythingElse` |
| From a curve | **done** | Option `FromCurve`. The same test |
| From a flat surface | **done** | Option `FromSurface`. The same test |

### Moving and updating

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Drag the hatch or the label into another room: the space takes that room | **done** | `MovingOrCopyingItToAnotherRoomFillsThatRoom` |
| After changes to walls, update the spaces by a command | **done** | `UpdateSpaces`. `ItFollowsWallsOnlyWhenItIsUpdated` |
| Update also from a button, and with the same command as all other objects | **differs** | `UpdateSpaces` has a button. One `Update` for all is in `docs/behaviour/24` |

### Spatial elements

Steps in VisualARQ: run Element set (or Element unset); select the objects; Enter. Spaces next to them change at once.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Any geometry can close off rooms | **done** | Curves, surfaces, solids, meshes and blocks. `ALineASurfaceAMeshAndABlockDoTheSame` |
| Spaces next to them change at once | **done** | `ASolidClosesARoomAlsoWithADoorInIt` |
| Unset | **done** | `SpatialElementUnset` |
| Spaces from curves and surfaces are not changed by them | **done** | The command leaves out spaces with their own outline. No test of its own |
| It stays set when the object is copied or saved | **done** | `ItStaysSetWhenItIsCopiedSavedAndInAnotherUnit` |
| Buttons Element Set and Element Unset | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |

### Others

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Open the properties: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Space > Properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Open its style: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PropertiesTests.Styled` |
| Open its style: long right-click, Space > Style Properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelSpaces`. `SelectionTests.SelSpacesSelectsOnlySpaces` |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | `MovingARoomWithItsSpace`, `RotatingARoomWithItsSpace`, `MirroringARoomWithItsSpace` |

## With other objects

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Doors, windows and openings do not open a room | **done** | `doors_and_openings_do_not_open_a_room`. Tried with a door |
| A column or a ring of walls inside the room is left out of its area | **done** | `what_stands_in_a_room_is_left_out_of_its_area`. Tried: left out of the usable area, and a column stays in the built area |
| Usable area: without the walls around it | **done** | `four_walls_make_a_room` |
| Built area: up to the outer side of the plan | **done** | `TheBuiltAreaGoesUpToTheOuterSideOfTheWalls` |
| Spaces in tables, as a room list | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `TableTests.cs`, see `17-tables.md` |
| Tags on spaces | **unsure** | See `16-tags.md` |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A plan of its level shows hatch and label | **done** | `AFloorPlanShowsOnlyTheSpacesOfItsLevelAndTheOutlineWhereTheStyleSays` |
| Plan drawings | **done** | `APlanDrawingShowsTheHatchAndTheLabelOfItsLevel`, `APlanOfAPartTrimsTheHatchAndLeavesOutALabelOutsideIt` |
| Sections and section drawings | **unsure** | Ours leaves spaces out: `ASectionDoesNotShowSpaces`. The help does not say: to try in VisualARQ |
| A file opens without the plug-in, as blocks | **done** | `WithoutCurvaLiteASpaceIsAnOrdinaryBlock` |

## Missing, in order of importance for an architect

1. Your own fields for rooms, such as the floor finish, shown in the label and in tables.
2. A window after each click, so that each room gets its name at once.
3. Font, alignment and scale of the label text.
4. One space at a time from curves and surfaces, each with its own name.
5. The right-click menu to reach the settings, and selecting all spaces.
6. One Update command for all objects.
7. Layer, colours and line types per style.
8. A picture of the style in its window.
9. Rooms in IFC (waits on OPO, library issue 141).

Lines: 70 done, 7 differ, 11 missing, 1 wait on OPO, 12 unsure.
