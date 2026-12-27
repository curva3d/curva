# Not started, or only just: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests, and gone through again on 21 December 2026: every old "missing" was looked up in the code and the tests. Nothing here was tried by
hand, in either program. Where the help gives no starting value, the line says "to try in VisualARQ". "Waits on OPO" names the open issue of opo-format (`opo`, `opo-rs`, `library`), as read on 21 December 2026; a wait with no issue is in `target/opo-missing-2.md`.

Status: **done** (with the command and the test that shows it), **differs** (how), **missing** (ours to build), **waits on OPO**,
**unsure** (why), **not built** (not described, or decided against). "Not in description" means that `docs/behaviour` leaves it out too.

One short list for each feature that Curva Lite does not have yet. Opening elevations were started on 15 December 2026, so they are
first, with what is there. These features have their own list elsewhere and are not repeated:

- Edit tools (add, subtract and extract solids, interferences, flip, split, fillet), profiles, your own parameters, options and section styles: `08-common.md`.
- Opening array: `04-openings.md`. Roofs: `14-roofs.md`. Toolbars and menus: `00-toolbar-and-menu.md`.

## Opening elevations

Drawings of doors and windows seen from the front. Description: `docs/behaviour/20-opening-elevations.md`. Tests:
`opening_elevation*.rs` in the core, `OpeningElevationTests.cs`, `OpeningElevationPictureTests.cs`.

### Commands and ways of making it

Steps in VisualARQ:

1. Start Opening Elevation.
2. Select the doors and windows. Other objects are left out.
3. Click the start point of the row.
4. Click the end point. One drawing for each kind appears.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to make them | **done** | `OpeningElevation`. `DoorsThatAreTheSameShareADrawingAndTheirTagsShowInPlan` |
| Button on the Documentation toolbar, left click for the command, right click for the styles | **done** | `toolbar.json`; not tried by hand |
| Menu Opening Elevation: Opening Elevation, Opening Elevation Styles | **done** | `toolbar.json` |
| Only doors and windows are taken from the selection | **done** | `OtherObjectsAreLeftOut` |
| Start point, then end point of the row | **done** | Prompts "Start of the line along which the drawings go", "End of the line". The drawings show meanwhile |
| What the end point does: the direction only, or also the distances | **unsure** | Ours takes the direction only. To try in VisualARQ |
| Doors and windows that are the same share one drawing: sizes, height, opening side | **done** | `doors_that_are_the_same_share_a_drawing_and_get_a_reference` |
| Openings without a frame | **unsure** | The help says doors and windows. Ours leaves openings out. To try in VisualARQ |

### What it shows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| The reference, which is the Tag field of the door or window | **done** | `a_door_is_drawn_with_its_sizes_its_swing_and_its_reference` |
| The same reference in plan | **done** | `DoorsThatAreTheSameShareADrawingAndTheirTagsShowInPlan` |
| Sizes of width and height | **done** | `ItShowsTheSizesAndHowItOpens` |
| How each leaf opens | **done** | `a_window_shows_each_leaf_and_how_it_opens` |
| All on the layer Documentation; turn it off to hide the references | **done** | `HomeLayers.Documentation` in `OpeningElevationCommand.cs` |
| Delete a reference by emptying the Tag field of the door or window | **unsure** | To try in VisualARQ. No test in ours |

### Settings, styles and edits

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Name and description | **done** | The page Opening elevation. No test names them |
| Style, from the list of the file | **done** | `a_style_that_is_gone_leaves_the_drawing_with_the_first_one`, `AStyleGivesItsLettersAndLines` |
| Styles window: new, duplicate, delete | **done** | `the_styles_of_opening_elevations_are_changed_and_deleted_like_others`. A drawing is never "in use": a deleted style gives the first |
| Style attributes: layer, colour, print width of the lines, text height | **done** | `the_style_of_a_drawing_gives_its_letters_and_its_lines`; the window of every kind has the tab Attributes (`AttributesPage`), but no test names this kind |
| Style parameters: your own fields | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The tab Fields is in the window of every kind (`FieldEditor`); `FieldTests` try it for other kinds |
| One control point, in the middle at the bottom | **done** | `ItIsUpdatedWithItsDoorAndMovedByItsControlPoint` |
| Update after the door changed | **done** | `UpdateDrawings`. The same test |
| A copy is a drawing too | **done** | `ACopyIsADrawingToo` |
| Double-click for properties, and Shift or Ctrl with a double-click for the style | **done**; a long right-click is **differs**, because RhinoCommon has no such gesture | `Ours.cs`; `ADrawingHasItsStyleToo` (the command). Not tried with the mouse |
| Select all opening elevations, `vaSelOpeningElevation` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelOpeningElevations`; `SelectionTests.SelOpeningElevationsSelectsOnlyOpeningElevations` |

## Furniture

Description: `docs/behaviour/21-furniture-and-elements.md`.

Built: core (`crates/curvalite-core/src/furniture.rs`), the Rhino commands, insert window, Properties page, styles window, plan block in floor plans and plan drawings, tags and tables. Tests: `crates/curvalite-core/tests/furniture.rs` and `rhino/CurvaLite.Tests/FurnitureTests.cs`. A line is **done** only where a test or the code sets it.

### Commands and ways of making it

Steps in VisualARQ, the only way of making it:

1. Start Furniture. The insert panel opens, with a picture of the style in plan and in 3D.
2. Pick the style and set the options.
3. Click the place.
4. Turn it with the mouse and click again.
5. Click the next one, or Enter or Esc to end.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command `vaFurniture` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `Furniture`; `FurnitureTests.ANewFileHasNoStylesAndTheCommandMakesTheFirstFromABlock` |
| Button on the Objects toolbar, left click for the command, right click for the styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `toolbar.json`; `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot`. Not tried by hand |
| Menu Element: Furniture, Furniture Styles | **done** | `toolbar.json`; the same test |
| Place, then direction, then the next one | **done** | Starting style: to try in VisualARQ |

### Settings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Name, description, style, tag | **done** |  |
| Isocurves and plan visibility | isocurves **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`); plan visibility: see its own lines | Not in description |
| Volume, shown | **done** | The field `volume` of the properties (`SettingField`); no test names it |
| Position, typed or picked with a button | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Typed: `furniture.rs a_position_in_the_settings_moves_the_object`. Picked: the button Location…, command `FurnitureSetPoint`, `FurnitureTests.ThePositionOfFurnitureAnElementAndAnAnnotationCanBePickedAgain` |
| Rotation around its point | **done** | Starting value: to try in VisualARQ |
| Scale in X, Y and Z apart | **done** | Starting value: to try in VisualARQ |
| Alignment: the block's base point, or one of nine points of its outline | **done** | Starting value: to try in VisualARQ |
| Vertical alignment: top, middle, bottom | **done** | Starting value: to try in VisualARQ |
| Link to levels | **done** | `furniture_goes_along_with_its_level_unless_it_is_not_linked`. Guides: not in description |
| Parameters: your own fields | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The page Fields is on every object (`FieldTests`) |
| One control point, at its place | **done** | `ItHasOneControlPointAtItsPlaceThatMovesIt` |

### Styles and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Styles window: new, duplicate, delete when nothing uses it, `vaFurnitureStyles` | **done** |  |
| Style from blocks: one for the model, one for the plan | **done** |  |
| Import a file from disk as a block | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `FurnitureTests.AFileCanBeBroughtInAsABlock` |
| Only a model block: the plan shows the real cut through it | **unsure** | Described in `docs/behaviour/21`; no test shows the plan of a style with a model block only |
| Only a plan block: nothing shows in 3D | **unsure** | Described in `docs/behaviour/21`; `AFloorPlanShowsTheBlockForPlans…` has both blocks, no test has a plan block only for furniture |
| Style made from a Grasshopper definition, which can have parts | **missing** | Ours: Grasshopper styles exist for columns and beams only (`20-grasshopper-styles.md`). In the description under Later |
| Attributes by style and by part | **done** | `AttributesPage` in the styles window of the kind; the attributes of a block's own parts are those of the block |
| Styles ready in a new file | **waits on OPO** | The description takes them from OPO's library, which has no furniture, tree or person (`opo/library/objects` has six objects). No issue: asked for in `target/opo-missing-2.md`. VisualARQ's list: to try in VisualARQ |
| Furniture in tags and tables | **done** | `furniture.rs a_tag_and_a_table_know_furniture` |
| Select all furniture, `vaSelFurniture` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelFurniture`; `FurnitureTests.TheSelectCommandsOfFurnitureElementsAndAnnotationsTakeOnlyTheirOwnKind` |

## Elements

For trees, people, cars and all that has no kind of its own. Everything works as for furniture, with the same steps, settings, styles
and blocks.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command `vaElement`, with place, then direction | **done** |  |
| Button on the Objects toolbar, left click for the command, right click for the styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `toolbar.json`; `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot`. Not tried by hand |
| Menu Element: Element, Element Styles | **done** | `toolbar.json` |
| All settings of furniture | **done** | The list above holds for both |
| Styles window, `vaElementStyles`, from blocks or from Grasshopper | **done** |  |
| Select all elements, `vaSelElement` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelElements`; `FurnitureTests.TheSelectCommandsOfFurnitureElementsAndAnnotationsTakeOnlyTheirOwnKind` |

## Annotations

A 2D symbol or text in the drawing, such as a north arrow. Description: the last part of `docs/behaviour/24-small-tools.md`. Core `furniture.rs` (an annotation is furniture with a plan block only), tests in `FurnitureTests.cs`.

Steps in VisualARQ, the only way of making it:

1. Start Annotation. The insert panel opens.
2. Pick the style and set the options.
3. Click the place.
4. Turn it with the mouse and click again.
5. Click the next one, or Enter or Esc to end.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command `vaAnnotation` | **done** |  |
| Button on the Documentation toolbar, left click for the command, right click for the styles | **done** | `toolbar.json`; not tried by hand |
| Menu Annotation: Annotation, Annotation Styles | **done** | `toolbar.json` |
| Name, description, style | **done** |  |
| Alignment: the block's base point, or one of nine points of its outline | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The same field as for furniture, `FurnitureTests.TheAlignmentPutsAPlaceOfTheOutlineOnThePoint`. Starting value: to try in VisualARQ |
| Rotation around its point | **done** | Starting value: to try in VisualARQ |
| One control point, at its place | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The same as for furniture, `FurnitureTests.ItHasOneControlPointAtItsPlaceThatMovesIt` |
| Styles window, `vaAnnotationStyles`: new, duplicate, delete when nothing uses it | **done** |  |
| Style from a 2D block, also imported from a file | **done** |  |
| Style made from a Grasshopper definition, with text that follows the model | **missing** | Ours: Grasshopper styles exist for columns and beams only. Not in description |
| Attributes by style and by part | **done** | `AttributesPage` in the styles window of the kind; the attributes of a block's own parts are those of the block |
| It looks the same in the model and in plan | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `FurnitureTests.AnAnnotationShowsItsBlockForPlansInEveryView` |
| A guide holds its insertion point | **unsure** | Not in description; not tried whether the page Constraints offers the link to guides for an annotation |
| Select all annotations, `vaSelAnnotation` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelAnnotations`; `FurnitureTests.TheSelectCommandsOfFurnitureElementsAndAnnotationsTakeOnlyTheirOwnKind` |

## Styles made with Grasshopper

Styles for walls, curtain walls, beams, columns, doors, windows, openings, stairs, railings, slabs, roofs, furniture, elements and
annotations can come from a Grasshopper file. No description has it, but for a word under Later.

Steps in VisualARQ, in the styles window of the kind:

1. Press New and choose the Grasshopper style. A wizard opens, with a picture at its left.
2. Step 1: browse for the `.gh` file, or pick a recent one.
3. Step 2: name the style and give the unit of the file. Link what the kind needs: insertion point or plane, path curve, height, boundary or profile.
4. Step 3: for each piece of geometry, tick where it shows: model, plan, preview.
5. Step 4: for each input, choose who can change it: nobody, each object, or the style. For each output, choose whether the object shows it. Give the starting values.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| New style from a Grasshopper file, with the wizard of 4 steps | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for columns and beams | `GrasshopperStyleTests.TheWizardGoesThroughItsFourStepsAndRefusesWhatIsMissing`. The other kinds: **missing** (ours) |
| Open the wizard again with Edit, from a right click on the style | **differs** | A button Edit, `GrasshopperStyleTests.TheStyleListShowsTheTwoWaysToMakeAStyleAndEditsOne` |
| Inputs: number slider, yes or no, value list, digital scroller, number, text, point, curve, plane, surfaces and solids | **partly** | Numbers, yes or no, texts and value lists (`GrasshopperStyleTests.AValueListIsADropDownOfItsItemsAndTheObjectChoosesOne`); geometry inputs are later. See `20-grasshopper-styles.md` |
| Outputs: solids, curves, meshes, text, hatch; and numbers or texts that are only shown | **partly** | Solids and the numbers that are only shown (`GrasshopperStyleTests.ThePropertiesShowTheValuesOfTheObjectAndTheNumbersOfTheDefinition`). See `20-grasshopper-styles.md` |
| Inputs that read the host, such as the thickness and the height of the wall | **partly** | A beam gets its length (`GrasshopperStyleTests.ABeamStyleGetsTheLengthOfEachBeamAndEqualBeamsShareARun`); the others are later |
| Inputs that read the text height, alignment and font of the style | **missing** | Annotations have no Grasshopper style yet |
| Profile on Auto: the box around a door or window cuts the wall | **missing** | Doors and windows have no Grasshopper style yet |
| Named groups in the file sort the parameters in the wizard | **missing** | `20-grasshopper-styles.md`: no groups in this version |
| Its parameters in the Properties panel, as any other setting | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `GrasshopperStyleTests.ThePropertiesShowTheValuesOfTheObjectAndTheNumbersOfTheDefinition` |
| Its parameters in tables and tags | **unsure** | Not tried: the values of a Grasshopper style are not fields, and no test reads them in a tag |

## IFC

Description: `docs/behaviour/33-export.md`. OPO's newer engine writes IFC for walls with their doors and windows. It
is used by `ExportToIFC` for one level; see below.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Export to IFC, from Save As with the type IFC | **differs** | Command `ExportToIFC` and `ExportSelectedToIFC`, with a file dialog, on the toolbar tab Tools and in the menu. Save As with the type IFC is not hooked. `ifc.rs walls_doors_and_windows_are_in_the_file`, `IfcExportTests.AFileHasTheWallsAndDoorsOfTheModelAndTheModelIsNotChanged` |
| Options window, from the menu, the command `IfcExportOptionsDialog`, or Options in Save As | **differs** | Command `IfcExportOptions` opens a window with the version (IFC 4.3 only), the level, the name of the project and the tick `Always use these settings`; on the command line the same as options. Kept with the file. Not in Save As (see `docs/architecture.md`). `IfcExportTests.TheOptionsAreKeptWithTheFileAndStopTheAskingWhenTicked`, `TheWindowOffersTheLevelsAndOnlyTheVersionOfOpo` |
| Version of the IFC format | **differs** | Only IFC 4.3, the one OPO writes. The choice is not shown |
| Curves written as polylines | **waits on OPO** (opo-rs 118) | Starting value: to try in VisualARQ |
| Surfaces written as meshes | **waits on OPO** (opo-rs 118) | Starting value: to try in VisualARQ |
| Objects with their data, or geometry only | **waits on OPO** (opo-rs 118) | Starting value: to try in VisualARQ |
| An IFC type for each layer, and layers left out by a tick | **waits on OPO** | The writer takes no plain Rhino geometry with a type (opo-rs#118) |
| Each kind of object gets its IFC type by itself: wall, curtain wall, beam, column, door, window, stair, railing, slab, roof, space | **differs** | Wall, door and window only. The rest is left out and the message says how many (`ifc.rs what_the_file_cannot_hold_is_said`). The rest waits on OPO (opo-rs 118) |
| The page IFC Tag for plain Rhino objects: type by layer, not exported, proxy, or one of about 40 types | **waits on OPO** | The same: opo-rs#118 |
| Its fields name, description and tag | **waits on OPO** (opo-rs 118) | |
| Reading IFC files | **not built** | The help pages we have do not describe it; `docs/behaviour/33-export.md` says later. To try in VisualARQ |
| Building storeys from levels | **differs** | One level for each file: the lowest with walls, or the one chosen (`ifc.rs`). Several storeys wait on OPO (opo-rs 118). |

## Export to DWG

Description: `docs/behaviour/33-export.md`.

Steps in VisualARQ:

1. Start Export to DWG.
2. Tick the layouts to export in a list.
3. Pick a folder to save in.
4. Pick an AutoCAD export scheme, OK.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command `vaExportToDWG`, button on the Tools toolbar, menu | **done** | `ExportToDWG`, button and menu line from `toolbar.json`. Test `TheScriptWritesEachLayoutAndKeepsTheFilesThatAreThere`; the button and the menu line are tried by hand only (hand-test E1) |
| Pick the layouts | **done** | Window with ticks (by hand, E2); in a script the names or All: `TheScriptWritesEachLayoutAndKeepsTheFilesThatAreThere`. `AModelWithoutLayoutsSaysSo` |
| Files that are there: one question for all | **done** | Window: one question after OK (by hand, E3); script: `Replace`; `TheScriptWritesEachLayoutAndKeepsTheFilesThatAreThere` |
| What the details show becomes 2D geometry in the model space | **done** | Hidden lines left out, lines stop at the edge of the detail, true size, flat, layers: `ALayoutBecomesOneFileOfFlatLinesAtTrueSize`, `HiddenLinesAreLeftOut`, `LinesStopAtTheEdgeOfTheDetail`, `LayersKeepTheirNames` |
| Hatches of cut objects, cut plane of a view, drawings with their fills | **done** | `ACutPlaneOfTheDetailGivesTheCutAnOutlineAndAHatch`, `ADrawingInTheModelGoesWithItsHatches` |
| A perspective detail | **done** | Lines only, no scale: `APerspectiveDetailGivesLinesToo` |
| The sheet goes along, with a frame for each detail | **done, differs** | In the model space at the size of the page: Rhino writes no paper space and no viewports from RhinoCommon (tried in a headless and in the open document, Rhino 8). `TheSheetIsDrawnAtThePageSizeWithItsOwnLine` |
| Esc stops, and no half file stays | **done** | Rhino's own escape handling; `EscStopsTheExportAndLeavesNoHalfFile` |
| Pick one of Rhino's export schemes | **differs** | RhinoCommon has no list of the saved schemes. The window and the command line give the settings that a scheme holds for flat drawings: version, light polylines, layer path, colours; they stay for the next export. `TheOptionsOfTheScriptChangeTheFile`. The starting scheme: to try in VisualARQ |

## Selection commands

Described in `docs/behaviour/24-small-tools.md`. Each has a button on the toolbar Select and a line in the menu Select. All skip what is
hidden, locked or in a block.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| All objects of the plug-in, `vaSelAll` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) `SelectionTests.SelCurvaLiteSelectsEveryObjectOfCurvaLite` | `SelCurvaLite` |
| Same style as the picked object, `vaSelSameStyle` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) `SelectionTests.SameStyleLeavesOutAnotherStyle` | `SelSameStyle` |
| Same kind as the picked object, `vaSelSameType` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) `SelectionTests.SameKindUsesTheSelectedObject` | `SelSameKind` |
| Walls, curtain walls, beams, columns, doors, windows | **done**, one test for each kind: walls (`AKindCommandSelectsEveryObjectOfItsKindAndSaysHowMany`), curtain walls, beams, columns, windows, doors (`SelDoorsSelectsOnlyDoors`), openings (`SelOpeningsSelectsOnlyOpenings`) | One command each |
| Stairs, railings, slabs, spaces, tags, tables, guides, section lines | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function), one test for each kind (`SelectionTests`, `SelTablesSelectsOnlyTables` too) | One command each |
| Furniture, elements, annotations | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `FurnitureTests.TheSelectCommandsOfFurnitureElementsAndAnnotationsTakeOnlyTheirOwnKind`. Roofs: **waits on OPO**, no roof object yet (library#136) | `SelFurniture`, `SelElements`, `SelAnnotations` |
| Opening elevations, plan drawings, section drawings, `vaSelOpeningElevation`, `vaSelPlanView`, `vaSelSectionView` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SelectionTests.SelOpeningElevationsSelectsOnlyOpeningElevations`, `SelPlanDrawingsSelectsOnlyPlanDrawings`, `SelSectionDrawingsSelectsOnlySectionDrawings`) | Not in description |
| Openings without a frame | **unsure** | The help has no such page. The description has `SelOpenings` |

## Other commands and behaviour

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Update what is selected, `vaUpdate`, button and menu | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) `UpdateTests.UpdateIsOneUndoStep`, `SelectionTests.UpdateWithOnlyAWallSelectedSaysThereIsNothingToUpdate` | Ours has `UpdateDrawings`, `UpdateSpaces` and `UpdateTables`, each with a button. The description has one `Update` |
| Object properties as a window, `vaProperties`, button and menu | **differs** | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Style of a picked object, `vaStyleProperties`, button and menu | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Set the view to a level or to the model, `vaSetView` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SetLevelViewTests`), except the picking by click, which is not tested | `SetLevelView`. See `05-levels.md` |
| Level marks in views from the front and the side, with number, name and height | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LevelMarksTests`); the captured print: **not tested** | Not in description |
| Scale symbol in views without perspective | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LevelMarksTests`); the captured print: **not tested** | Not in description |
| Help from the menu, and `vaHelp` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`AboutHelpTests.HelpPrintsTheAddressOfTheReadme`); the browser opening: **not tested** | Not in description |
| About window with the version, `vaAbout` | **partly** (`AboutHelpTests.AboutPrintsTheVersionAndTheLicence`); the window itself: **not tested** | Not in description |
| Ready templates with styles for each kind, in Rhino's template folder | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function), **differs** | `StylesTemplate` writes the file where the user says; Curva Lite never writes into Rhino's folders by itself (`StyleFileTests.TheTemplateIsInMillimetresWithAToleranceOfOneMillimetreAndHasEveryKind`). See `08-common.md` |
| Styles carried between files by import and export | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StylesExport`, `StylesImport`, with the blocks that the styles name (`StyleFileTests`, `StyleBlockTests`). VisualARQ's steps: to try in VisualARQ |
| Interface in 11 languages | **not built** | English only, decided (`docs/behaviour/41-small-commands.md`, section 8) |

## Still open, in order of importance for an architect

1. IFC export of slabs, columns, stairs and the rest, with names and storeys, and the IFC tag of plain Rhino objects: opo-rs#118 and opo-rs#155.
2. Furniture, tree and person styles ready in a new file: OPO has none, no issue (`target/opo-missing-2.md`).
3. Styles made with Grasshopper for the kinds other than columns and beams: ours, see `20-grasshopper-styles.md`.
4. Roofs: library#136.
5. Reading IFC files, other languages: not built, not described or decided.
6. To try in VisualARQ: the end point of an opening elevation, a model block alone, a plan block alone, an annotation in a guide.

## Clashes

Description: `docs/behaviour/40-clashes.md`. Tests: `ClashCheckTests.cs` (run in Rhino on the branch `agents/clash`), `ClashSpeedTests.cs`
(not run yet: the brief forbids speed tests while the computer is busy). Statuses below say what a test or a hand try shows.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Panel `Clashes` and dialog `ClashTests`, with the commands under those names | done | `ClashesCommand.cs` and `ClashTestsCommand.cs`; `ClashLevelAndPanelTests`. Not tried by hand |
| Toolbar Tools: left click the panel, right click the dialog | done | `rhino/toolbar/toolbar.json`, `ToolbarTests`. Not tried by hand |
| Menu Clashes > Clashes, Clash tests | done | `toolbar.json`, `ToolbarTests`. Not tried by hand |
| Dialog: New, Delete (asks first), Rename | done | `ClashTestsDialog.cs`; `UndoAndRedoGoThroughNewChangedAndDeletedTests`. The asking is not tried by hand |
| New test starts paused, with hard clash on at tolerance 0 and soft clash off | done | `ANewTestIsPausedAndPausingKeepsItsSettings`; defaults in `ClashTest.cs` |
| Hard clash: overlap volume, shown above the tolerance | done | `AnOverlapIsAHardClashWithItsVolume`, `AnOverlapBelowTheToleranceIsNoClash` |
| Soft clash: distance below the clearance, for a column, crossing pipes and a slab over a column | done | `ACylinderBesideAWallIsAtItsRadiusGap`, `TwoCrossingPipesAreAtTheGapOfTheirAxesLessTheRadii`, `ASlabAboveAColumnIsAtItsHeightGap` |
| Touching faces are not a hard clash | done | `TouchingFacesAreNotAHardClash` |
| Hard and soft both off: refused, with the message | done | `ATestWithoutHardOrSoftClashRefuses` |
| Filter by type and layer | done | `FiltersKeepOnlyTheKindsAndLayersTicked` |
| Filter by level: the level's name, not its id, in the object and the filter | done | `TheClashObjectsAndTheLevelFilterUseTheNameOfTheLevel` (the filter window list itself is not tried) |
| Manual selection: picks decide the set | done | Logic only, `AMovedObject...` and filter test. The picking button is not tried |
| A moved object is checked where it now is | done | `AMovedObjectIsCheckedAtItsNewPlace` |
| Pause stops the test and keeps its settings | done | `ANewTestIsPausedAndPausingKeepsItsSettings` |
| Undo and redo of a new, a changed and a deleted test | done | `UndoAndRedoGoThroughNewChangedAndDeletedTests` |
| Tests are saved with the file and read back when it opens | done | `TestsAreSavedWithTheDocumentAndUndone`, `TheTestsAreReadBackWhenTheFileIsOpened` |
| Export CSV and XML | done | `TheCsvWritesTheHeadingsAndOneLinePerClash`, `TheXmlWritesOneElementPerClash` (the file writers. The panel button is not tried) |
| 200 walls do not hold Rhino while the check runs | unsure | `ClashSpeedTests.cs`, written, not run: it needs a quiet machine |
| Plain Rhino solids and hidden or locked objects take part | done | `APlainRhinoSolidBesideACurvaLiteWallIsChecked`, `HiddenAndLockedObjectsAreCheckedToo` |
| An object inside another: hard clash by its volume, soft clash at distance 0 | done | `OneSolidInsideAnotherIsAHardClashWithTheVolumeOfTheInnerOne`, `OneSolidInsideAnotherIsAtDistanceZeroForASoftClash` |
| Two solids sharing a face plane that overlap are a hard clash; touching only is not | done | `TwoSolidsThatShareFacePlanesAndOverlapAreAHardClash`, `TwoSolidsThatOnlyTouchAreNotAHardClash`. The retry after a failed boolean and "could not be checked" are not tested |
| A check that throws shows the test as failed, and is not left running | done | `ATestThatThrowsIsShownAsFailedAndIsNotChecking` |
| A change copies only the object that changed | done | `AChangeCopiesOnlyTheObjectThatChanged` (the 0.5 s wait is not tested) |
| A shown clash is cleared when its object moves, is deleted or the file closes | done | `AMovedObjectClearsTheShownClash`, `ClosingTheDocumentClearsTheShownClash` |
| Closing the panel clears the colours | done | `ClosingThePanelClearsTheShownClash` |
| Script `-ClashTests`: New with every option, List with the clashes, Play, Pause, Delete | done | `ScriptAddsATestWithItsSettings` (List, Play, Pause, Delete not tested) |
| Incident list: sorting, colours, right-click menu, Esc, click on empty place | unsure | In `ClashesPanel.cs`. Not tried by hand. Esc is not tested in code; closing the panel is (see above) |
