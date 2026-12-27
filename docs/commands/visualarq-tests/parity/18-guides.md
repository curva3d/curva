# Guides: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/19-guides.md`. Core: `guide.rs`, `guide_edit.rs`, `guide_follow.rs`, `guide_view.rs`. Tests: `guides.rs`,
`GuideTests.cs`, `GuidePictureTests.cs`, `GuideSpeedTests.cs`. Links to levels and guides ("Constraints") are at the end of this file.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to draw guides | **done** | `Guide`. `GuidesCountTheirLabelsOnAndLieOnTheirOwnLayer` |
| Button Guide on the Documentation toolbar, left click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Guide Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Toolbar Guides of its own: Guide, Guide Styles, Guide Grid, Guide from Curves | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Menu Guide: Guide, Guide Grid, From Curves, Guide Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command for a grid | **done** | `GuideGrid`. `a_grid_of_equal_spacing_and_a_gaps_list_numbers_and_letters_its_lines`, `a_turned_grid_keeps_the_angle_and_its_spacing`, `a_metre_model_reads_typed_gaps_in_metres`, `one_undo_takes_the_whole_grid_away` |
| Grid letters skip I and O | **differs on purpose** | SkipIO is on by default for new grids; saved guides keep their letters. `a_grid_skips_i_and_o_by_default_and_can_keep_them` |
| Command for guide styles | **done** | `GuideStyles`. `ThePanelTheWindowOfStylesAndThePreviewLookRight` |

## Ways of making it

### 1. Between two points

Steps in VisualARQ:

1. Start the command, in a Top or a Perspective view. The option `Label` sets the text of the next guide.
2. Click the start point.
3. Click the end point. `Label` can still be set.
4. Run it again for the next guide; the label counts on from the last one: 1, 2, 3 or A, B, C or G3, G4, G5.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Click start and end | **done** | Prompts "Start of guide", "End of guide". `GuidesCountTheirLabelsOnAndLieOnTheirOwnLayer` |
| Option `Label` at both prompts | **done** | The same option. `GuidesCountTheirLabelsOnAndLieOnTheirOwnLayer` |
| The next label by itself | **done** | `new_guides_count_on` |
| The text of the last guide is kept for the next time the command runs | **done** | Ours counts on from the guides in the model. `GuidesCountTheirLabelsOnAndLieOnTheirOwnLayer` |
| More guides in one command | **unsure** | Ours goes on until Enter. The help does not say: to try in VisualARQ |
| Only in Top and Perspective views | **unsure** | What ours does in a view from aside: no test |

### 2. From curves

Steps in VisualARQ:

1. Click the button From Curves, or start the command and choose `FromCurves`.
2. Select one or more flat curves of any shape. Enter.
3. Type the label. With several curves the labels count on from it.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| The button From Curves | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.AButtonMakesItsObjectFromWhatIsPicked` |
| The option `FromCurves` | **done** | With its own button. `ObjectsFromCurves.cs`; no test for guides |
| One guide for each curve, along a curved path too | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | A curve is one guide that keeps its shape (a path of points); objects on it follow when it moves. A curve that is not flat is skipped with a message. Dragging one end of a curved guide is refused with a message. Objects that cannot be curved are not in Curva Lite yet, so nothing waits on OPO for this. `CurvedGuideTests`, `curved_guides.rs` |
| Type the first label after picking | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The next free label is offered; Enter keeps it, and the others count on from the one that is typed. `ConstraintsPageTests.GuidesFromCurvesAskForTheFirstLabelAndCountOnFromIt` |
| The curves stay in the model | **unsure** | Ours stay. The help does not say: to try in VisualARQ |

### 3. A grid

Steps in VisualARQ:

1. Start Guide Grid, from its button, the menu or the command.
2. Click the first corner of the rectangle.
3. Set the options: `Rows`, `Columns`, `LabelU` (first label of the columns), `LabelV` (first label of the rows).
4. Click the other corner. The direction between the corners gives the order of the labels.

Afterwards every guide stands on its own.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Click the first corner, then the other | **done** | Prompts "First corner", "Other corner". `AGridHasItsRowsAndColumns` |
| Option `Rows` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Starts at 4 and can be set at both corners. `SpaceNameTests.AGridStartsWithFourRowsAndSixColumnsLettersAcrossAndNumbersDown`, `TheOptionsOfAGridCanBeSetAtEitherCorner` |
| Option `Columns` | **done** | Starts at 6, also at both corners. The same tests |
| First label of the columns, `LabelU` | **done** | Ours is `FirstColumn`, starts at A, at both corners. The same tests |
| First label of the rows, `LabelV` | **done** | Ours is `FirstRow`, starts at 1, at both corners. The same tests |
| The order of labels follows the direction of the corners | **done** | `a_grid_has_columns_and_rows_with_labels_in_the_direction_of_the_corners` |
| Each guide is on its own afterwards | **done** | `AGridHasItsRowsAndColumns` |
| Live preview of the grid | **done** | Between the two corners. `ThePanelTheWindowOfStylesAndThePreviewLookRight` |
| How far guides run past the grid | **done** | 1 m at both ends. VisualARQ 3.2 the same, as tried |
| Pick the style of the grid | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The option `Style` at the corners of `GuideGrid`. `GuideTests.AGridCanTakeAnotherStyleForAllItsGuides` |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Label, FromCurves | **done** | `FromCurves` has its own button |
| Start style | **unsure** | Ours: one style. VisualARQ: to try in VisualARQ |
| Start enabled | **unsure** | Ours: on. VisualARQ: to try in VisualARQ |
| Start top elevation: highest level and 4 m | **done** | `a_new_guide_reaches_from_below_the_lowest_level_to_above_the_highest` |
| Start bottom elevation: lowest level less 1 m | **done** | The same test |
| First label in a new file | **differs** | Ours: 1. `new_guides_count_on`. VisualARQ 3.2, as tried: G1, then G2 |

## The insert dialog

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A panel with the settings while drawing | **unsure** | Ours opens one. The help only speaks of the command line, but lists insertion options. To try in VisualARQ |
| A panel for the grid | **unsure** | Ours opens one. `InsertWindowTests.TheWindowIsThereWhileTheCommandRuns`. To try in VisualARQ |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One page for guides in Rhino's Properties panel, for one or several at once | **done** | `ThePanelChangesTheLabel` |
| Name, which is the text of the label | **done** | `ThePanelChangesTheLabel` |
| Description | **done** | `Description` |
| Enabled: objects on it move along | **done** | `a_disabled_guide_moves_alone` |
| Style, from the list of the file | **done** | `Style` |
| Text alignment: by style, horizontal, vertical or along the guide | **done** | `Text direction`. `labels_lie_beyond_the_ends_and_follow_the_settings` |
| Text location: by style, both ends, start or end | **done** | `Text place`. The same test |
| Top elevation | **done** | `ArrowsChangeHowFarUpAndDownItReaches` |
| Bottom elevation | **done** | The same test |
| Length, shown | **unsure** | The help lists none |
| Parameters: your own fields | **done** (`field_kinds.rs`) | Not in description |

## Style settings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with all styles of this kind | **done** | `GuideStyles`. `AStyleCanHideItsGuidesOrHoldOnlySomeKinds` |
| New style | **done** | Adds one at once, as VisualARQ does. `TheWindowMakesRenamesChangesAndDeletesStyles` shows the shared window |
| Duplicate, rename, and delete when nothing uses it | **done** | The same test |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function); the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too |
| A picture of the style | **missing** | The model shows the changes while the window is open. Not in description |
| Attributes: layer and visibility | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Layer, visibility, colours, line type and print width are in the style window and follow the style. `AttributeTests` (`EveryKindOfObjectFollowsItsStyle`, `EveryChoiceInTheWindowCanBeMade`) |
| Attributes: font, text height, alignment, and the Rhino annotation style | **differs** | Ours has the text height and a font for the labels (`TheLabelsOfAStyleTakeItsFont`, `the_labels_of_a_guide_take_the_font...`). A label is one line, so there is no alignment; the Rhino annotation style: not in description |
| Attributes: display colour, line type and scale, print colour, print width | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Layer, visibility, colours, line type and print width are in the style window and follow the style. `AttributeTests` (`EveryKindOfObjectFollowsItsStyle`, `EveryChoiceInTheWindowCanBeMade`) |
| Snap radius: how near an object has to be to be held | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | In the guide style, starting at 1 mm as before. `ConstraintsPageTests.TheSnapRadiusOfAStyleSaysHowNearAnObjectMustBe`, `the_snap_radius_of_a_style_says_how_near_an_object_must_be` |
| View: hidden | **done** | `Shows`, `Nowhere`. `AStyleCanHideItsGuidesOrHoldOnlySomeKinds` |
| View: on every visible level | **done** | `On every level`, the starting one. `GuidesLookRight` |
| View: only on the current construction plane | **done** | `On the current construction plane`. No test names it |
| Draw on top of objects | **done** | `Drawn over objects in front`. No test names it |
| Label: text alignment, horizontal, vertical, along | **done** | `Text direction` |
| Label: text location, both ends, start, end | **done** | `Text place` |
| Label shape: none, rounded, rectangle, hexagon | **done** | `Label shape`. `GuidesLookRight` |
| Type: which kinds of objects the style holds | **done** | `a_style_holds_only_the_kinds_it_names` |
| Types roofs, furniture, elements, annotations apart | **missing** | Those objects are not there yet |

## Control points and arrows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A point at each end, to move that end | **done** | `ACopyOrADraggedEndMovesNothing` |
| Arrow up: top elevation | **done** | `ArrowsChangeHowFarUpAndDownItReaches` |
| Arrow down: bottom elevation | **done** | The same test |
| The arrows cannot be used in the Top view | **done** | An arrow seen end on is not drawn. No test for guides |
| The upright plane of the guide shows with its points | **missing** | Not in description |
| They show as Rhino's control points do, with F10 | **differs** | Ours show when one guide alone is selected; F10 does nothing. Not in description |

## Edits and other commands

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Open the properties: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Guide > Properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Open its style: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PropertiesTests.Styled` |
| Open its style: long right-click, Guide > Style Properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelGuides`. `SelectionTests.SelGuidesSelectsOnlyGuides` |
| Move, rotate, copy, mirror, undo as any Rhino object | **done** | `ACopyOrADraggedEndMovesNothing`, `a_copy_of_a_guide_moves_nothing_and_gets_the_next_label` |

## With other objects

### When a guide moves, what lies on it goes along

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Objects drawn on a guide are held | **done** | `MovingAGuideMovesWhatLiesOnItAndStretchesWhatEndsOnIt` |
| Objects that were there before the guide are held too | **done** | `a_wall_whose_path_lies_on_a_guide_moves_with_it` (the guide is there first or later) |
| Walls: path, or a side at the bottom | **done** | `a_wall_whose_path_lies_on_a_guide_moves_with_it`, `a_wall_with_a_side_on_a_guide_moves_with_it` |
| Curtain walls: path | **done** | `a_curtain_wall_moves_or_is_stretched` |
| Beams: path | **done** | `a_beam_moves_or_is_stretched_and_a_column_moves` |
| Stairs: path | **done** | `a_stair_on_a_guide_moves_as_a_whole` |
| Railings: path | **done** | `a_railing_moves_or_has_its_points_on_the_guide_moved` |
| Slabs: an edge or a corner | **done** | `a_slab_with_an_edge_or_a_corner_on_a_guide_is_stretched` |
| Roofs: an edge or a corner | **missing** | No roofs yet, see `14-roofs.md` |
| Columns: insertion point | **done** | `a_beam_moves_or_is_stretched_and_a_column_moves` |
| Furniture, elements and annotations: insertion point | **missing** | Not there yet, see `19-not-started.md` |
| Extrusions, meshes, surfaces and polysurfaces: an edge or a corner; they move, they are not stretched | **done** | `plain_objects_with_an_edge_or_a_corner_on_a_guide_move` |
| VisualARQ objects with only an end or an edge on it are stretched | **done** | `a_wall_with_an_end_on_a_guide_is_stretched_and_its_door_stays` |
| An object between two guides that move together moves | **done** | `a_wall_between_two_guides_that_move_together_moves` |
| Moving or stretching a guide along itself moves nothing, but for what stands on the moved end | **differs** | Ours moves nothing at all. `dragging_an_end_or_transforming_a_guide_alone_moves_nothing`, `what_lies_beyond_the_ends_of_a_guide_stays` |
| The object snaps to the guide while drawing | **unsure** | Ours relies on Rhino's normal snaps. The help speaks of snapping: to try in VisualARQ |

### Constraints: the page in the Properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A page Constraints for every object, with two boxes | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | The page `Constraints` has `Link to levels` and `Link to guides`. `ConstraintsPageTests.BothLinksAreOnTheOnePageAndOnAtTheStart` |
| Link to guides, on or off; starts on | **done** | `LinkToGuidesOffLetsGoAndOnFollowsAgain`, `an_object_that_was_let_go_stays` |
| The same for plain Rhino objects | **done** | The page Guides is there for them too. `WhatWasLetGoStays` |
| Link to levels, on or off; starts on | **done** | `Link to level`. `BothSwitchesMustBeOn` |
| Link to levels for plain Rhino objects | **unsure** | Ours has it for our own objects only. The help says "objects": to try in VisualARQ |
| A level must allow it as well, with its own switch | **done** | In the `Levels` panel. `BothSwitchesMustBeOn`, `both_switches_must_be_on` |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Flat on the construction plane of a level, or of all levels, in Top and Perspective | **done** | `GuidesLookRight` |
| In a view from aside, an upright line with its label, when the guide runs straight away from you | **done** | `FromAsideOnlyAGuideThatRunsAwayShows`, `seen_from_aside_only_a_guide_that_runs_away_shows` |
| It reaches from its bottom to its top elevation | **done** | `ArrowsChangeHowFarUpAndDownItReaches` |
| Plan drawings | **done** | `APlanDrawingShowsTheGuides` |
| Section drawings | **unsure** | The description says the same as plans, to confirm. No test names it |
| A file opens without the plug-in, as blocks | **unsure** | A guide is our own block with text; no test of its own |

## Missing, in order of importance for an architect

1. Guides along curves, such as a curved axis.
2. From curves: type the first label and let the rest count on.
3. Rows, columns and first labels set after the first corner, with the style of the grid.
4. Snap radius in the style.
5. One page Constraints for links to guides and levels, with both switches the same way round.
6. Font, colour, line type and print width per style.
7. The upright plane of a guide shown with its points.
8. The right-click menu to reach the settings, and selecting all guides.
9. Roofs, furniture and elements on guides, once these exist.

Lines: 68 done, 11 differ, 15 missing, 0 wait on OPO, 14 unsure.
