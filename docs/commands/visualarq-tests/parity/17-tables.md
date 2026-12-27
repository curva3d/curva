# Tables: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/18-tables.md`. Core: `table.rs`, `table_rows.rs`, `table_export.rs`. Tests: `tables.rs`,
`TableTests.cs`, `TablePlacingTests.cs`.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. The Tables panel has buttons of its own.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to open the Table Report panel | **done** | `Tables`. `TheCommandsAndStartingStylesAreThere` |
| Button Table Report on the Documentation toolbar, left click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Table Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Menu Table: Table, Table Report, Export, Table Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command to put a table in the model | **done** | `Table`. `ATableInTheModelIsMadeInOneStepAndKeepsWhatItShowedUntilUpdated` |
| Command to export a table | **done** | `TableExport`. `ExportWritesCsvForAPointOrACommaAndExcel` |
| Command for table styles | **done** | `TableStyles`. `TheTableStylesWindowChangesColumnsSortAndRows` |
| Update a placed table | **done** | `UpdateTables`. VisualARQ uses the one Update command for all: `docs/behaviour/24` |

## Ways of making it

### 1. Put a table in the model or on a layout

Steps in VisualARQ:

1. Start the command. The insert window opens.
2. Pick the table style.
3. Pick how objects are chosen: `Dynamic table` lists every object of the types in the style, also later ones. `Select objects individually` asks you to select them; it only lets you take the types of the style.
4. Click the place of the table.

The table also joins the list in the panel.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with the styles and the two choices | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The insert window. `InsertWindowTests.TheWindowIsThereWhileTheCommandRuns` |
| Pick the style | **done** | Option `Style`. `ATableInTheModelIsMadeInOneStepAndKeepsWhatItShowedUntilUpdated` |
| Dynamic table | **done** | Option `Objects=Dynamic`. `a_dynamic_table_takes_new_objects_and_a_picked_one_does_not` |
| Select objects by hand | **done** | Option `Objects=Picked`. `ATableThatIsNotDynamicListsOnlyItsObjects` |
| Only the types of the style can be selected | **differs** | Ours lets you select any object of Curva Lite and lists only the right ones. Not in description |
| Click the place; the table hangs at the cursor | **done** | Prompt "Top left corner of the table". Same test as above |
| It joins the panel | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `TableTests.cs`, `ANewTableListsTheDoorsByMarkInOneStep` |
| It works on a layout too | **done** | `ATableOnALayoutHasLettersOfItsSizeOnPaper` |

### 2. New table in the panel

Steps in VisualARQ: press New table in the panel; the same window opens as in way 1; the table appears in the list with the name of
its style, which you can change.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Button New | **done** | The panel. `ANewTableListsTheDoorsByMarkInOneStep` |
| It asks for the style and the objects first | **differs** | Ours makes a table with the first style at once; you change the style in the list |
| It takes the name of its style until you type another | **done** | `ANewTableListsTheDoorsByMarkInOneStep` |

### 3. Put a table of the panel in the model

Steps in VisualARQ: choose a table in the list; press Insert table; click the place in the model or on a layout.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Button Insert table | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Button `Put in model`. `ThePanelFollowsTheModel` covers the panel; placing in `TablePlacingTests.cs` |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Start style | **unsure** | Ours: Doors, the first in the list. VisualARQ: to try in VisualARQ |
| Start choice of objects | **done** | Dynamic. VisualARQ 3.2 the same, as tried |
| Scale in the model | **unsure** | Ours only: 100, so 100 times the size on paper. VisualARQ: to try in VisualARQ |
| Export: units shown | **unsure** | Ours: yes. VisualARQ: to try in VisualARQ |
| Export: decimal separator | **unsure** | Ours: point. VisualARQ: to try in VisualARQ |

## The insert dialog

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with style and object choice, and the settings kept for next time | **differs** | The window is there, as in way 1. No test checks that the settings are kept |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A page for a placed table in Rhino's Properties panel | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Name, style and dynamic; the drawing follows at once, in one undo step. `TablePageTests.ThePageChangesTheTableInOneStepAndTheDrawingFollowsAtOnce`. The description is on it too, `TablePageTests` |
| Name | **differs** | Only in the panel. `TableItem` in `TablesPanel.cs` |
| Description | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | A table with a description has record version 2; one without keeps version 1. `TablePageTests`, `tables.rs` |
| Style | **differs** | Only in the panel |
| Dynamic, on or off | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Also on the page. Off keeps the objects it lists now. `TablePageTests.ATableThatIsNotDynamicKeepsTheObjectsItHas` |
| Tag, plan visibility, isocurves | **unsure** | The help lists none for tables |
| Link to levels or guides | **unsure** | The help lists none |

## The Table Report panel

### List of tables

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Name, style and dynamic or not, for each table | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `TableTests.cs`, `ANewTableListsTheDoorsByMarkInOneStep` |
| Name can be typed | **done** | In the list. No test of typing it |
| New, remove, put in model, export and styles as buttons with pictures | **differs** | Ours are text buttons |
| Remove a table from the panel | **done** | Button `Remove`. No test of the button |
| Open the styles of the chosen table | **differs** | Button `Styles` opens the window at the first style |

### Rows of the chosen table

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Rows are up to date at once | **done** | `ThePanelFollowsTheModel` |
| Include objects, for tables that are not dynamic | **done** | Button `Add selected`. `ATableThatIsNotDynamicListsOnlyItsObjects` |
| Exclude objects, for tables that are not dynamic | **done** | Button `Take out selected`. The same test |
| Include and exclude by picking in the model after the button | **differs** | Ours uses what is selected before. Not in description |
| Those two buttons are off for a dynamic table | **differs** | Ours are on, and say that Dynamic must be off first |
| Button Dynamic table | **done** | A box in the list of tables |
| Filters: leave out by level, style and layer | **done** | Button `Filters`. `FiltersLeaveOutObjectsByLayerAndStyle`, `filters_leave_out_objects_by_layer_style_and_level` |
| Filters: a box to tick for each one, on means shown | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `TableFilterTests.ATickMeansShownApplyShowsAtOnceAndCancelGoesBack` |
| Filters: Apply shows the result while the window stays open | **done** | OK, Apply and Cancel; Cancel after Apply puts the old filters back. The same test |
| The button shows that a filter is on | **done** | `Filters (on)`. `FiltersLeaveOutObjectsByLayerAndStyle` |
| Click a row: its objects light up | **done** | `ARowSelectsItsObjectsAndSelectedObjectsSelectTheirRows` |
| Double-click a row: zoom to them | **done** | `TablesPanel.cs`, `Zoom`. No test |
| Double-click an empty place: nothing is selected | **done** | `ClearSelection`, which the double-click calls; the double-click itself is not tested by mouse |
| Objects selected in the model light up their rows | **done** | `ARowSelectsItsObjectsAndSelectedObjectsSelectTheirRows` |
| Click a header to sort; again to turn it round | **done** | `AHeaderClickSortsByItAndTheNextTurnsItRound` |
| Type name, tag, height and other values of an object in the row | **done** | `TypingInARowChangesAllItsObjectsButNotWhatIsWorkedOut` |
| Style in the row from a list that drops down | **differs** | Ours takes typed text, for style too |
| Worked-out values, such as area, cannot be typed | **done** | The same test; it says why |
| Right-click a row: insert table, export, add, remove, zoom, select, unselect, clear selection, edit style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Menu items, select, unselect, clear, and add and remove off for a dynamic table. `TableTests.TheMenuOfARow...`; the style button opening at the chosen style is not tested |

## Style settings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with all table styles | **done** | `TableStyles`. `TheTableStylesWindowChangesColumnsSortAndRows` |
| New style: a wizard with name, object types, fields and quantity field | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Four steps with Back and Next: name, kinds in boxes, columns, quantity and the columns that share a row, with a preview line. `New` in the table styles window. `TableWizardTests.EachStepSaysWhatIsMissingAndBackKeepsWhatWasChosen`, `TheQuantityStepSharesRowsOnlyWithAQuantityColumnAndThePreviewSaysSo` |
| Run the wizard again with Edit | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The button `Steps…` goes through the steps again with what the style has. `TableWizardTests.NewAsksTheStepsAndAddsTheStyleAndStepsChangeTheChosenOne` |
| Duplicate, rename, and delete when nothing uses it | **done** | `a_style_change_reaches_its_tables_and_a_style_in_use_stays` |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function); the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too |
| Attributes: layer and visibility | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | In the table style window with the attributes of every style. `AttributeTests` (tables included) |
| Attributes: text style and dimension style | **differs** | Ours has the text height and a font (`a_table_style_can_have_a_font...`, `TableListTests.ATableStyleHasAFontForItsLetters`). The Rhino annotation style and a model scale: not in description |
| Attributes: colour of the lines | **done** | `Line colour` |
| Attributes: line type, line print width, line print colour | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Layer, visibility, colours, line type and print width are in the style window and follow the style. `AttributeTests` (`EveryKindOfObjectFollowsItsStyle`, `EveryChoiceInTheWindowCanBeMade`) |
| Decimals follow the display precision of the document | **unsure** | Our table tests do not name it; labels of spaces do |

### Types

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Choose the object types from a list of boxes, one or more | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | In the steps of a new style. The style window still takes typed names for a style that is changed there. `TableWizardTests` |
| Walls, doors, openings, windows, slabs, columns, beams, stairs, railings, curtain walls, spaces | **done** | `KINDS` in `table.rs`; no single test of all |
| Roofs, furniture, elements | **differs** | Tables list furniture, elements and annotations (`a_tag_and_a_table_know_furniture`). Roofs are not there yet |
| Plain Rhino objects, by their parameters | **unsure** | The help on parameters says that they show in tables: to try in VisualARQ. Ours does not list them |

### Columns (property fields)

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Add and delete columns, and change their order | **done** | Buttons `Add`, `Remove`, `Up`, `Down`. `TheTableStylesWindowChangesColumnsSortAndRows` |
| Title of a column | **done** | `Title` |
| Value from a list, for each object type | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `Shows` is a list of plain names, and `Other kinds` is typed. `TableListTests.ColumnsShowAValueChosenByItsPlainName` |
| Value from one style only, or from a Grasshopper style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (a style from Grasshopper waits on OPO) | The value tab of the selected column: lines of a type, a style or All styles, and a value, with Add and Remove; the line for a style wins over All styles; the lines of a type that is not ticked come back with the tick. `TableListTests.TheValueTabHasLinesForATypeAndAStyle...`, `a_column_can_show_another_value_for_one_style...` |
| Value from your own parameters, of object, style or document | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.ATypedValueInATableRowBecomesTheObjectsOwnValue`; typing too) | In the description under Later |
| Quantity column, how many objects share a row | **done** | Value `quantity`. `a_door_table_has_a_row_for_each_mark_with_how_many_there_are` |
| Show the unit or not, for each column | **done** | `Unit` |
| Point or comma, for each column | **done** | `Comma` |

### Sort

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Sort by several columns, the first one first | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | A list with Add, Remove, Up and Down; the typed field stays. `TableListTests.ARowOfTheSortListHasAColumnAndADirectionAndTheListCanBeChanged` |
| Up or down for each | **done** | The same field. `TheTableStylesWindowChangesColumnsSortAndRows` |
| A click on a header changes it only in the panel, not in the placed table | **done** | `AHeaderClickSortsByItAndTheNextTurnsItRound` |

### Grouping

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Objects with equal values share a row | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | A list of the columns to tick, besides the typed field. `TableListTests.SharingIsTickedPerColumnAndWithoutAQuantityColumnTheUserIsAsked`. Before: `a_door_table_has_a_row_for_each_mark_with_how_many_there_are` |
| It needs a quantity column, and offers to make one | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The window asks and adds it; the typed field still refuses with a message. `TableListTests.SharingIsTickedPerColumnAndWithoutAQuantityColumnTheUserIsAsked`, `a_style_that_cannot_be_used_is_refused` |
| Lengths, areas and volumes add up; other values only show when they are equal | **done** | `rooms_that_share_a_row_add_up_their_areas_and_keep_only_what_they_have_alike` |

### Totals

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A last row with totals, on or off | **differs** | Ours shows it when a column has a total; there is no switch for the whole table |
| Sum, average or count of different values, for each column | **done** | `Total`. `rooms_that_share_a_row_add_up_their_areas_and_keep_only_what_they_have_alike` |
| Sum and average are off for text | **unsure** | Ours does not stop you. No test |
| Text around the total, such as `Total: %<sum>%` | **done** | `Total text` |
| Border around the cell with the total | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Column setting `Border`: a heavier border around that cell. `a_column_can_ask_for_a_border_around_its_total...`, `TableWizardTests.ABorderAroundATotalIsDrawnHeavier` |

## Control points and arrows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One point, at the top left corner | **done** | `ItsCornerIsItsControlPoint` |

## Edits and other commands

### Update

Steps in VisualARQ: select the table; run Update. A placed table does not change by itself.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Update one table, or all | **done** | `UpdateTables`. `ATableInTheModelIsMadeInOneStepAndKeepsWhatItShowedUntilUpdated` |
| Button for it, and the same command for all objects | **differs** | `UpdateTables` has a button. One `Update` for all is in `docs/behaviour/24` |

### Export

Steps in VisualARQ:

1. Run Export, or press the button in the panel, or right-click the table. From the panel and the right-click menu the table is known; else select it.
2. A window asks: show units or not; comma or point.
3. Choose folder, name and type of file: XLS or CSV.

The file does not follow the model. Export again and write over it.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Export a table from the panel | **done** | Button `Export`. `ExportWritesCsvForAPointOrACommaAndExcel` tests the command |
| Export a placed table that you select | **done** | The same test |
| Export from the right-click menu of a placed table | **differs** | Closed to plug-ins in Rhino. Reached from the Export button of the tables panel, the panel row menu, and the `Export` command with the table selected |
| Window with units and separator | **differs** | Ours asks on the command line: `Units`, `Decimal` |
| Units for each type, such as lengths and areas apart | **unsure** | The help says different unit types: to try in VisualARQ. Ours has one choice for all |
| CSV | **done** | `a_csv_file_opens_in_excel_with_a_decimal_point_or_comma` |
| Excel | **differs** | Ours writes the newer `.xlsx`; VisualARQ writes `.xls` |

### Others

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Open the properties: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Table > Properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Open its style: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PropertiesTests.Styled` |
| Open its style: long right-click, Table > Style Properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelTables`. `SelectionTests.SelTablesSelectsOnlyTables` |
| Move, rotate, copy, delete, undo as any Rhino object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `TablePlacingTests.cs`, `ItsCornerIsItsControlPoint` |
| Tables come back with their file | **done** | `TablesComeBackWithTheirFile` |

## With other objects

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A table lists only its own file's objects | **unsure** | Objects in linked blocks: to try in VisualARQ |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A table can stand in the model or on a layout | **done** | `ATableOnALayoutHasLettersOfItsSizeOnPaper` |
| A file opens without the plug-in, as blocks | **unsure** | Placed tables are Rhino blocks; no test of its own |

## Missing, in order of importance for an architect

1. Your own fields in tables, such as price, fire rating or finish.
2. Choosing types, values, sort and grouping from lists instead of typing them.
3. Roofs, furniture and elements in tables, once these exist.
4. A right-click menu on rows: zoom, select, add, remove, insert, export.
5. A page for a placed table in the Properties panel, with description.
6. Filters with Apply, and ticks that mean shown.
7. Style and other choices from a list in a row.
8. Font, line types and print widths of a table, and a border around totals.
9. The wizard for a new table style.

Lines: 59 done, 22 differ, 19 missing, 0 wait on OPO, 13 unsure.
