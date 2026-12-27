# Parity: what every object shares

Checked on 15 December 2026 against VisualARQ's public help, descriptions 22, 24 and 25, and the code and tests of Curva
Lite, and gone through again on 21 December 2026 (every old "missing" was looked up in the code and the tests). Curva Lite itself
was not tried by hand. Toolbars, menus, keys and double clicks are in `00-toolbar-and-menu.md`.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO** (with the open issue of opo-format, as read on 21 December 2026), **unsure** (why). **Not built** says that nothing in `docs/behaviour` describes it, so it was left out on purpose.
"Not in description" means `docs/behaviour` leaves it out. "Tried" means tried in VisualARQ 3.2 on 15 December 2026, by script
in a new file with its first styles. "Needs the mouse" means it could not be tried by script.

# Commands and buttons

| VisualARQ | Curva Lite | Status |
|---|---|---|
| Object properties | `ObjectProperties` opens Rhino's Properties panel, `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` | **differs**: no window of its own |
| Style properties, for what is selected | `StyleProperties`, same test | **done** |
| Flip direction | `FlipDirection`, `EditToolTests` | **done** |
| Split | `SplitObjects`, `EditToolTests` | **done** |
| Fillet | `FilletObjects`, `EditToolTests`, radius 0 only | **differs**: radius above 0 waits on OPO, see below |
| Add, subtract and extract solids | `AddSolids`, `SubtractSolids`, `ExtractSolids` | **done** |
| Add and remove interferences | `AddInterferences`, `RemoveInterferences` | **done** |
| Update | `UpdateDrawings`, `UpdateSpaces`, `UpdateTables` kept; one `Update` added | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) `UpdateTests.UpdateIsOneUndoStep` |
| Profile from curve, profile manager | `ProfileFromCurve`, `Profiles`, `OwnProfileTests` | **done** for columns and beams. For doors, windows, railing parts and curtain wall parts: **waits on OPO** (library#207) |
| Document parameters | `Fields`, the page Fields of Document Properties, `FieldTests.TheFieldsOfTheFileAreMadeFilteredAndRemovedInTheirWindow`, `TheCommandListsAndMakesFieldsOnTheCommandLine` | **done** |
| Select commands | `SelCurvaLite`, `SelSameKind`, `SelSameStyle`, one `Sel<Kind>` for each kind, `SelectionTests` | **done**: see `19-not-started.md`, "Selection commands" |
| Clashes, clash tests | `Clashes`, `ClashTests`, `ClashCheckTests`, `ClashLevelAndPanelTests` | **done**: see "Clashes" in `19-not-started.md` |
| Help, about | `CurvaLiteHelp`, `CurvaLiteAbout`, `AboutHelpTests` | **differs**: see `00-toolbar-and-menu.md` |

# The insert dialog

- Opens while a command runs that makes an object, and closes with it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PanelTests.TheCommandOpensItsPanelAndClosesItAgain`)
- Dockable — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen`)
- Groups General, Display, Geometry and Location — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`)
- Groups fold with a small arrow — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.AFoldedGroupStaysFoldedInTheNextWindow`)
- Preview below: from above and in perspective — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`)
- The preview can be folded, and is then not worked out — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.AFoldedPictureIsNotWorkedOut`)
- The values come back the next time the same kind is made — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind`). After a restart of Rhino, VisualARQ starts from its own values again (tried twice), as ours does
- The same settings afterwards in the properties panel — **done** (`SettingsPage`, the same list of fields)
- Follows options typed on the command line — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`TypedOptionTests.SeveralOptionsWorkTogetherAndBetweenPoints`)

# The object properties dialog

The window of the properties command and of a double click. In Curva Lite both open Rhino's Properties panel (`PropertiesTests.ADoubleClickShowsTheProperties`).

1. Select one or more objects and start the command, or start it and select them.
2. Choose an object in the list, at the top left.
3. Change its values in the tabs, on the right.

- The window — **differs**: Rhino's Properties panel is the window, for one object or many (`PropertiesTests.ADoubleClickShowsTheProperties`). **Not built**: a window of our own
- The list of the selected objects — **differs**: Rhino's panel and its selection do it. **Not built**: not in description
- A preview of the chosen one, from above or in perspective, that turns, zooms and moves with the right mouse button, and can be hidden — **differs**: the object is in the model, where Rhino's views turn, zoom and move. **Not built**: not in description
- Tabs, by kind: Style, Location, Geometry, Profile, Intersections, Opening, Steps, Mark — **differs**: one page with the groups Geometry, Display and Location, and the pages Constraints and Fields. **Not built**: not in description

# The properties panel

- A page with the icon of the kind in Rhino's panel — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SettingsPage`; `PanelTests.EveryWallSettingCanBeChanged`)
- Several objects of one kind change together, in one step — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PanelTests.SeveralWallsChangeTogetherInOneStep`)
- Different values say so — **done** (`SettingsControl`, "Varies")
- Wrong values change nothing and say why — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PanelTests.AValueThatCannotBeUsedChangesNothing`)
- Name, description, style and tag for each kind — **differs**: doors have one style and openings none; section lines have no style
- Insertion point, with a button to pick another — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function): the button Location… (`LocationMenu`, `SetPoint`; `SetPointTests`)
- Path, with a button to pick another curve — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function): the same button, `SetPath`; `SetPointTests`
- Groups as in the insert dialog — **done** (`SettingsControl` shows both with `SettingGroups`). No test for the panel
- Page with parameters — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function): the page Fields (`FieldTests.AStyleHasAValueAndOneObjectCanHaveAnotherOfItsOwn`)
- Page with constraints: link to levels and link to guides — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function): both are on the page Constraints (`ConstraintsPageTests`) (`GuideTests.WhatWasLetGoStays`)
- Page with the IFC tag: type and values — **waits on OPO**: the writer takes no plain Rhino geometry with a type (opo-rs#118)
- Page with section attributes — **differs**: the section style is an attribute of the style and of its parts (`AttributeTests`, `CutHatchTests`), not of one object. **Not built**: not in description
- Render material and texture mapping of an object — **unsure**: Rhino's own pages are there for a block, but nobody tried whether our shapes follow them
- Button "More" with delete, duplicate, isolate, hide, lock, control points, flip, select, update, style properties and properties — **done** (`SettingsPage` and `MoreMenu`; each entry runs the Rhino command of its name, not tried one by one)

# Display settings of each object

Isocurves and plan visibility are settings of the style and of its parts; the lines say where.

- Show isocurves, or not — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object
- Density of isocurves — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object
- Plan visibility: hidden in plan — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanVisibilityTests.AHiddenWallIsInNoFloorPlanAndInNoPlanDrawing`, `AHiddenCurtainWallRailingOrStairIsNotSeenWhereTheFloorPlanCuts`)
- Plan visibility: shown when at or below the cut — **done**, as it starts (core `plan_visibility.rs`, `Projection`). Tried: the start for walls, columns, doors, windows, curtain walls and railings
- Plan visibility: also shown when above the cut but within its level, with the look set in the options — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanVisibilityTests.ASlabAboveTheCutShowsItsOutline`, `TheFileHasOneLookForWhatIsAbove`). Tried: the start for beams, slabs and stairs
- Plan cut elevation, for doors, windows and openings: by level (the start), middle, or a height — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (core `plan_cut.rs`, `PlanCutTests.AHighWindowIsInAPlanDrawingWithItsHoleAndItsSwing`, `AnOpeningMakesAHoleAtAHeight`). All three tried; the height is one in the model

# The style window

Ours: one window for each kind (`StylesWindow`). Tests: `StyleTests.TheWindowMakesRenamesChangesAndDeletesStyles`, `TheCommandOpensItsWindowAndOkOrCancelDecides`.

- List of styles — **done**
- New style — **done**, but see the next line
- New style in steps, for walls, columns, doors, windows, stairs and tables — **differs**: the window of the kind makes a style by New and a copy of the first (`StyleTests.TheWindowMakesRenamesChangesAndDeletesStyles`). **Not built**: not in description
- New style from a Grasshopper definition: choose the file, general values, geometry, parameters — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for columns and beams (the wizard of four steps, `GrasshopperStyleTests`); for the other kinds **missing**, see `20-grasshopper-styles.md`. Tried: offered for walls, doors and windows, not for openings; the other kinds were not looked at
- Duplicate — **done**
- Rename — **done**
- Delete, refused when in use — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`StyleTests.TheWindowRefusesWhatCannotBe`)
- Parts of a style as a tree that opens, with new, delete, up and down for parts — **differs**: rows or boxes for each kind
- Right-click menu in the tree — **differs**: the list has a right-click menu (New, Duplicate, Rename, Delete), the parts have none. **Not built**: not in description
- Preview from above or in perspective, that can be turned and hidden — **differs**: ours shows the change on the objects in the model (`StyleTests.ThePreviewShowsTheLayers`)
- Click a part in the preview to choose it — **differs**: a part is chosen in the list. **Not built**: not in description
- Change is seen before OK, and Cancel puts all back — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`StyleTests.TheCommandOpensItsWindowAndOkOrCancelDecides`)
- Open on the style of the selected object — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PropertiesTests.Styled`)
- Tab Attributes, see below — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`AttributesPage`, `AttributeTests`)
- Tab Geometry — **differs**: there for what each kind has
- Tab Sizes, with named sizes for a profile: columns, beams, doors, windows, openings (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`MemberSizeTests.TheWindowAddsChangesAndDeletesASize`, `HoleStyleTests`)
- Tab Blocks: a 2D and a 3D block as the look of doors, windows, openings, columns, furniture, elements and annotations — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FurnitureTests.TheStylesWindowChoosesBlocksAndTakesTheSizeFromThem`, `AColumnCanBeDrawnFromABlockWithItsBasePointOnItsPoint`, `AWindowCanBeDrawnFromABlockAndTheWallKeepsItsHole`, `DoorBlockTests`). Beams take none, as tried (`a_column_can_be_drawn_from_blocks_and_a_beam_cannot`)
- Tab Parameters — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function): the tab Fields of the window (`FieldTests.AStyleHasAValueAndOneObjectCanHaveAnotherOfItsOwn`)
- Import and export styles to other files — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function): `StylesExport` and `StylesImport`, with the blocks that the styles name (`StyleFileTests`, `StyleBlockTests`).

## Attributes of a style and of each part

The description is `docs/behaviour/31-style-attributes.md`. What a hatch needs goes through OPO's material. Every style and every part has them (`AttributesPage`, `AttributeTests`).
Tried in the styles of walls and slabs. A style starts with everything by object. A layer of it starts with everything by parent, but its material by object.
| Attribute | Choices |
|---|---|
| Layer | by object, or a layer |
| Visibility | by layer, by object, hidden |
| Material | by layer, by object, or a material |
| Display color | by layer, by object, by material, or a color |
| Print color | the same, and by display |
| Linetype | by object, by layer, or a linetype |
| Linetype scale | by object, or a typed number |
| Print width | by layer, by object, default, hairline, a width, no print |
| Section style | by layer, by object, by clipping plane, custom |

- Layer, and visible or not — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`AttributeTests.EveryKindOfObjectFollowsItsStyle`, `LayerTests`)
- Render material — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`AttributeTests`, `StyleFileTests`: materials are carried). A material of OPO is a different thing, and stays
- Seen: color, linetype and its scale, print color, print width — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`AttributeTests.TheChoicesOfThePrintWidthAndTheLineType`)
- Cut: section style — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`AttributeTests`, `CutHatchTests`)
- For spaces (hatch) and documentation (text style, scale, font, height, alignment): see `15-spaces.md` and `16-tags.md`
- Each by object, by parent, by layer, or by what is seen — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`AttributeTests.TheChoicesOfThePrintWidthAndTheLineType`). The isocurves too (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`)

# Parameters

Values of one's own, on any object, also plain Rhino objects. Description: `docs/behaviour/32-own-fields.md`. Tests: `FieldTests`, `GrasshopperStyleTests`.

- For the document: add, edit, remove, in Rhino's document properties — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DocumentFieldsPage`; `FieldTests.TheFieldsOfTheFileAreMadeFilteredAndRemovedInTheirWindow`)
- For a style, with a value that an object can change — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.AStyleHasAValueAndOneObjectCanHaveAnotherOfItsOwn`)
- For one object, in the properties panel — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.SeveralObjectsShowVariesAndTypingChangesAllOfThem`)
- Each has a name, a category, a kind of value and a description — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldKind` has the twelve; `FieldTests`). Kinds seen:
- Which value wins when the document, the style and the object have the same name: needs the mouse
- Limited to kinds of objects — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.TheFieldsOfTheFileAreMadeFilteredAndRemovedInTheirWindow`)
- Limited to layers — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.ATagFollowsTheLayerOfItsObjectForAFieldLimitedToLayers`)
- Shown in tags, labels of spaces and tables — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.TagsShowTheValueOfTheObjectOrOfItsStyleAndFollowChanges`, `ASpaceLabelShowsAFieldOfTheFileAndTheOwnValueOfTheSpace`, `ATypedValueInATableRowBecomesTheObjectsOwnValue`)

# Options

Description: `docs/behaviour/31-style-attributes.md` and `41-small-commands.md`.

- For the document: look of what is above the cut — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanVisibilityTests.TheFileHasOneLookForWhatIsAbove`, `OverheadRows`). Tried: a thin, black, continuous line in a new model
- For the document: a layer for each kind of object — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (Document Properties, page Curva Lite; `DocumentLayersTests`). Without a choice the layers are today's (`LayerTests.EveryWallOfARunIsOnTheLayerWhateverIsCurrent`). Overhead display attributes: **done**, see the line above
- For Rhino: language, 11 of them — **not built**: English only, no list, as decided (`docs/behaviour/41-small-commands.md`, section 8)
- For Rhino: level marks in front, back, left and right views on or off — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LevelMarksTests.TheSwitchesAreRememberedAndCanBeTurnedOff`, `OnlyViewsThatLookAlongTheHorizonGetMarks`). A captured print without marks: **not tested**
- For Rhino: messages in another color — **not possible**: Rhino gives plug-ins no colour for messages, so no switch or colour is on the options page
- For Rhino: welcome window — **not built**, decided: Curva Lite has no such window
- For Rhino: scale symbol in parallel views — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LevelMarksTests.TheScaleBarIsTheLongestRoundLengthThatFits`, `MarksFollowTheZoomAndPerspectiveHasNoScale`). A captured print without it: **not tested**
- For Rhino: look for a newer version — **not built**, decided: Rhino's Package Manager does that

# Profiles

1. Start profile from curve.
2. Select a flat closed curve.
3. Type a name. A name that is taken asks for another, or to replace it.

- From a curve — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`OwnProfileTests`), for columns and beams only
- Profile manager: list, new, duplicate, rename, delete when unused — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`Profiles`, `OwnProfilesDialog`; `OwnProfileTests.AProfileThatAStyleUsesCannotBeDeleted`)
- Give a profile another curve from the model — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (the button "Take the selected curve"; `OwnProfileTests`)
- Put its curve back in the model — **not built**: not in description
- Choose what it can be used for: beam, column, railing parts, door, window, curtain wall parts — columns and beams **done**; the others **wait on OPO**: no object takes an own outline for those parts (library#207)
- Preview — **not built**: not in description; the picture of the profile is the style in the model

# Control points and arrows

- They come on when one object is selected — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.SelectingAWallOrDoorShowsItsControlPoints`)
- Rhino's control points on and off, also for several objects — **not built**: only for one selected object, and without Rhino's command. Not in description
- Object snaps, grid and ortho while dragging or drawing — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingTests.TypedPointsWorkAsInRhinosOwnLine` for typed points; `PreviewGetPoint` is Rhino's own). No test for object snaps

# Edit tools

None exist. Description 22 has all of them.

## Flip

1. Select walls, curtain walls, beams, railings, doors or windows. Also in the right-click menu.

- Start and end change places, and inside and outside (tried) — **done** (core `edit_tools.rs`)
- Doors and windows in a wall stay where they are. Tried: they also keep their side and the way they open — **done** (core `edit_tools.rs`)

## Split

By points:

1. Select walls, curtain walls, beams or railings.
2. Choose `Point`.
3. Click points. They lie on the path.

By curves:

1. Select walls, curtain walls, beams, railings or slabs.
2. Select the curves. They cut where they seem to cross in the view.

- By points — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for walls (`EditToolTests.SplittingAtAPointMakesTwoWalls`); beams, curtain walls, railings in core `edit_tools.rs`
- By curves (tried for all five kinds) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ReachTests.AWallIsSplitWhereACurveCrossesItInTheView`); a slab is cut along the whole polyline, and a true curve is refused with the reason (`ReachTests.ASlabIsSplitAlongAWholePolylineAndACurveIsRefused`)

## Fillet

1. Select the first object near its end: wall, curtain wall, beam or railing.
2. Select the second one, of the same kind and in the same plane, near its end.

| Option | Choices | Starting value |
|---|---|---|
| Radius | a length | 1 |
| Join | Yes: one object; No: a new object between them | No |
| Trim | Yes or No | Yes |
| ExtendArcsBy | Arc or Line | Arc |
The starting values were tried.

- The command — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`EditToolTests.TwoWallsMeetInACornerWithAFilletOfNoRadius`)
- Each option: radius, join, trim, extend arcs — **differs**: all asked; radius above 0 and arcs **wait on OPO** (opo#65 for beams, railings and curtain walls; for walls opo#70 gives walls along arcs, but a rounded corner between two walls has **no issue**: `target/opo-missing-2.md`); Join makes two walls, curtain walls or railings on one line one object, but a corner stays two objects, because a wall is one straight run (**no issue**: asked for in `target/opo-missing-2.md`); trim off with radius 0 is refused
- With an arc between the two: for walls it **waits on OPO** (no issue for a corner with an arc; opo#70 is the nearest, `target/opo-missing-2.md`), for beams, railings and curtain walls on opo#65
- Radius 0, for a straight corner, needs none of that — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`EditToolTests.TwoWallsMeetInACornerWithAFilletOfNoRadius`)

## Add, subtract and extract solids

Add or subtract:

1. Select one or more objects of the plug-in (the help says one for subtract).
2. Select closed extrusions or polysurfaces that touch them.

Extract:

1. Select the object.
2. Select the solids in it, or choose `All`. Enter.

- Add — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidsTests.AddedSolidsAreJoinedToTheWallInPlanAndInVolume`, `solids.rs`). Other kinds of object use the same code; only walls are tried in Rhino
- Subtract — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function), the solid goes away (`SolidsTests.SubtractedSolidsAreTakenOutOfTheWall`)
- Extract, with `All`, or a click near the solid, which lights up while the cursor is over it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidKindsTests`, `SolidsTests.ASolidIsChosenOnTheDrawingByClickingNearIt`). `Number` is for scripts
- A control point in the middle of each solid, to move it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidsTests.ControlPointInTheMiddleOfASolidMovesIt`)
- The object can still be changed by its settings — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function), the solid moves with it (`SolidsTests.ASolidThatIsAddedMovesWithTheWall`). It stays where it is in the frame of the object when the object is stretched

## Interferences

Add:

1. Select one or more objects of the plug-in.
2. Select what cuts them: closed extrusions, polysurfaces or objects of the plug-in.

Remove:

1. Select the objects.
2. Select what cuts them.

- Add — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidsTests.ACutterThatMovesCutsElsewhereAndWhenItIsDeletedTheHoleStays`, `AnObjectOfCurvaLiteCanCutAnother`)
- Remove — **done**, also `All` for cutters that were deleted (same test)
- The cutting objects stay as they are — **done**: the cut follows when they move, and the hole stays when they are deleted (same test)

# Other commands

## Select

They leave out what is hidden, locked or in a block (`SelectionTests.HiddenAndLockedObjectsAreLeftOut`, `ObjectsInsideABlockAreNotSelected`).

- All objects of the plug-in — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SelCurvaLite`; `SelectionTests.SelCurvaLiteSelectsEveryObjectOfCurvaLite`)
- One command for each kind, also for openings (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SelectionTests`, one test for each kind; `SelOpenings` too)
- For walls also: connected walls, and the doors or windows in them (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SelectionTests.ConnectedWallsSelectsTheWallsThatJoinThePickedOne`, `ContainedDoorsSelectsTheDoorsInThePickedWall`, `ScriptContainedWindowsSelectsTheWindowsInThePickedWall`)
- Same kind as the selected one — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SelSameKind`; `SelectionTests.SameKindUsesTheSelectedObject`, `SameKindWithNothingSelectedAsksForObjectsUntilEnter`). The Sel… commands add to what is selected (`ASelectCommandAddsToWhatIsSelectedAndKeepsThePickedObject`)
- Same style as the selected one — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SelSameStyle`; `SelectionTests.SameStyleLeavesOutAnotherStyle`, `SameStyleSelectsTheSlabsOfThatStyleOnly`)

## Update

1. Select objects.
2. Press Update.

- One command for every kind — **differs**: drawings, spaces and tables each have their own (`DrawingChangeTests.ADrawingIsOnlyUpdatedWhenAsked`, `TablePlacingTests.ATableInTheModelIsMadeInOneStepAndKeepsWhatItShowedUntilUpdated`)
- Most changes show by themselves — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests`)

# With Rhino

- Move, rotate, copy, mirror, array, cut, copy and paste — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests`, `SharingTests.Pasted`). No test for array
- Commands that do not work on blocks do nothing — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.BendChangesNothing`)
- Explode gives ordinary solids — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ChangingTests.ExplodingMakesOrdinarySolids`)
- Opens as blocks without the plug-in — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SharingTests.WithoutCurvaLiteTheFileHasOrdinaryBlocks`)
- Enter or the space bar repeats the last command — **unsure**: Rhino does it by itself, no test
- Files of older versions open — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FollowLevelTests.AFileOfAnOlderVersionFollowsToo`)
- It offers a copy of a file from an older version — **not built**: not in description; the older file opens as it is and the next save is the new version
- With another unit, it asks whether styles and profiles are scaled — **differs**: real sizes stay when the model is scaled, and the numbers stay when not, without a question (`UnitTests.WhenTheModelIsScaledTheRealSizesStay`)
- Templates with a set of styles — **done**: `StylesTemplate` writes the template; see "Styles between files, templates and units"
- Scale symbol in parallel views — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function), see "For Rhino: scale symbol" above (`LevelMarksTests`)

# Styles between files, templates and units

Checked in the code and tests of Curva Lite on 20 December 2026. VisualARQ was not tried: its steps are not in its help, so the reading of section 9 of description 41 is ours ('decided' there).

| VisualARQ | Curva Lite | Status |
|---|---|---|
| Export the styles of every kind, or of one kind | `StylesExport`, `-StylesExport`, button in each styles window; `StyleFileTests.ExportWritesAFileWithAVersionAndEveryKind`, `ExportOfOneKindOrOfChosenStylesWritesOnlyThose` | **done** |
| Import styles into a file, also from another file | `StylesImport`, `-StylesImport`, button in each window, a `.3dm` file too; `StyleFileTests.StylesAreReadStraightFromAnotherRhinoFile`, `TheWindowOfAKindTakesStylesIntoItsDraftAndOkMakesOneStepWithTheirLayer` | **done** |
| Name taken | the same style is not doubled, another one gets a number; `ADifferentStyleWithATakenNameGetsANumberAndItsLayerAndMaterialComeAlong`, `ImportingAFileOfTheSameStylesAddsNothing`, Rust `equal_styles_are_not_doubled_and_others_get_a_number` | **done** |
| Import is one undo step | `OneAction` in the tests above | **done** |
| What the styles point to (layers, materials, profiles) | layers and materials are carried; profiles are in the style; Rust `a_new_style_comes_with_its_layer_and_material` | **done** |
| Blocks that a style names | written with the styles as small Rhino files and made again where the document lacks them; a block that is there stays; `StyleBlockTests` | **done** |
| A damaged or newer file | refused with a message, nothing changes; `ADamagedOrNewerFileIsRefusedWithAMessageAndNothingChanges`, Rust `a_damaged_or_newer_file_is_refused_and_changes_nothing` | **done** |
| Template file with the ready styles, 1 mm tolerance | `StylesTemplate`, `-StylesTemplate`; `TheTemplateIsInMillimetresWithAToleranceOfOneMillimetreAndHasEveryKind` | **done** (VisualARQ copies its templates at install; ours is written only by the command) |
| Imperial template | none | **not built**: decided, metric first (`docs/behaviour/41-small-commands.md`, section 7) |
| Change of unit: scale the styles, yes or no | asked once; `-StylesScale` for scripts; `ScalingTheStylesIsOneStepAndMakesTheirSizesLarger`, `AChangeOfUnitAsksOnceAndYesLeavesTheStylesWithTheirRealSizes`, `NoKeepsTheNumbersOfTheStylesInTheNewUnit`, Rust `scaling_makes_every_length_of_every_kind_larger_and_leaves_looks_alone` | **done** |

# Panels

- Levels: see `05-levels.md`
- Sections: see `06-sections-and-drawings.md`
- Tables: list, new, remove, put in the model, export, styles, dynamic, filters, add and take out objects: see `17-tables.md`
- Clashes: tests between two sets, collisions and gaps that are too small, list of results, zoom, pause, export — **done**, description `docs/behaviour/40-clashes.md`; see "Clashes" in `19-not-started.md`

# In plans, sections and drawings

- Objects show as 2D in a floor plan, and cut in sections — **done**, see the list of each kind
- One look for what is above the cut — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanVisibilityTests.TheFileHasOneLookForWhatIsAbove`)

## Still open, in order of importance for an architect

1. Fillet with a radius: opo#65 (beams, railings, curtain walls); for walls no issue, `target/opo-missing-2.md`.
2. Own profiles for doors, windows, railing parts and curtain wall parts: library#207.
3. The IFC tag and the layers of the IFC export for plain Rhino objects: opo-rs#118.
4. Grasshopper styles for kinds other than columns and beams: ours, see `20-grasshopper-styles.md`.
5. Imperial template, other languages, a window of our own for the properties, control points for several objects: not built, not described (or decided against).

Solids on objects of every kind, also with layers, mirroring and copying:

- A hole goes through every layer of a wall, and an added solid has the look of the object — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidsTests.AHoleGoesThroughEveryLayerOfAWallAndWhatIsAddedLooksLikeTheWall`)
- Mirror, rotate and copy take the solids along — see `SolidsTests.AMirroredWallHasItsSolidsMirroredToo` and `ARotatedAndACopiedWallKeepTheirSolids` for what is tried
- Beams, doors and windows: add, subtract and extract work (`SolidKindsTests.ABeamTakesAndGivesBackSolids`, `ADoorTakesAndGivesBackSolids`, `AWindowTakesAndGivesBackSolids`, run in Rhino on 21 December 2026). Openings — **differs**: an opening is a hole and has no solid of its own, so an added solid does not touch it and is left as it is, with a message (`AnOpeningIsAHoleWithNoSolidSoAnAddedSolidIsLeftAsItIs`). Roofs wait for the roofs (`14-roofs.md`, library#136)
