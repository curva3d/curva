# Tags: everything VisualARQ does

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/17-tags.md`. Core: `tag.rs`, `tag_values.rs`, `tag_follow.rs`, `tag_clear.rs`, `tag_view.rs`. Tests:
`tags.rs`, `TagTests.cs`, `TagStyleTests.cs`, `TagViewTests.cs`, `TagSharingTests.cs`.

## Commands and buttons

Curva Lite has toolbars and a menu since commit f07e087. Buttons and entries exist for what Curva Lite has.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Command to make tags | **done** | `Tag`. `SelectedObjectsEachGetATagBesideThem` |
| Button Tag on the Documentation toolbar, left click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| The same button, right click: Tag Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks` |
| Menu Tag: Tag, Tag Styles | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Command for tag styles | **done** | `TagStyles`. `EveryValueOfAStyleCanBeChangedInItsWindow` |

## Ways of making it

### 1. For many objects at once

Steps in VisualARQ:

1. Start the command. The insert panel opens. Pick the tag style.
2. Select the objects, Enter. If objects were selected before the command, this step is left out.
3. Each object gets a tag beside it, at a distance that the command picks.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Pick the style first, in the panel | **done** | `Tag` opens the panel. `ThePanelTheWindowOfStylesAndThePreviewLookRight` |
| Select several objects; each gets a tag | **done** | Prompt "Select objects to tag. Press Enter when done". `SelectedObjectsEachGetATagBesideThem` |
| Objects selected before the command are taken at once | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `_-Tag` tags them and ends without Enter. `TagFrameTests.SelectedObjectsAreTaggedAtOnceWithoutEnter` |
| Tags do not lie on each other | **done** | `ANewTagKeepsClearOfTheTagsOfOtherObjects`. The help does not say it |
| The automatic distance | **unsure** | Ours lies clear of the object. VisualARQ: to try in VisualARQ |
| Preview of the tags while selecting | **done** | `ThePanelTheWindowOfStylesAndThePreviewLookRight` |

### 2. One by one, where you click

Steps in VisualARQ:

1. Start the command and pick the style in the insert panel.
2. Choose `Point` on the command line.
3. Select the object.
4. Click where its tag goes.
5. Repeat the last two steps for more objects. Enter ends.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| The option `Point` | **done** | The same option; VisualARQ has no button for it either. `ATagGoesWhereTheUserClicks` |
| Select the object, then click the place | **done** | `ATagGoesWhereTheUserClicks` |
| Repeat for more objects | **done** | The same test |

## Command-line options and starting values

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Point | **done** | `ATagGoesWhereTheUserClicks` |
| Start style | **differs** | Ours: Door or window tag: shows the Tag field in a rounded frame, text 150 mm. VisualARQ 3.2 has one style, Default, as tried. What it shows was not looked at |
| Start fixed position: off | **unsure** | Ours: off. VisualARQ: to try in VisualARQ |
| Start orientation | **unsure** | Ours: horizontal. VisualARQ: to try in VisualARQ |
| Start contents: those of the style | **done** | `a_tag_has_the_text_of_its_style_or_its_own` |

## The insert dialog

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A panel with the tag styles opens when the command starts | **done** | `Tag`. `TheSettingsCanBeTypedInTheCommand` checks the same settings on the command line |
| A picture of the chosen style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut` |
| The panel can be docked | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen` |
| The style you used last is there the next time | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Until the file closes. `InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind` |

## Settings in the properties panel

| VisualARQ | Status | Curva Lite |
|---|---|---|
| One page for tags in Rhino's Properties panel, for one or several at once | **done** | `ThePanelShowsAndMovesItsPosition` |
| Name | **done** | `Name` |
| Description | **done** | `Description` |
| Style, from the list of the file | **done** | `Style` |
| Position: X, Y and Z, shown and typed | **done** | `ThePanelShowsAndMovesItsPosition` |
| Fixed position: the tag stays when its object moves | **done** | `ATagFollowsItsObjectAndAFixedOneStays` |
| Orientation: horizontal, vertical or along the path of the object | **done** | `a_tag_can_run_along_its_object` |
| Contents: own text, with values of the object in it | **done** | Named `Text` in ours. `a_tag_has_the_text_of_its_style_or_its_own` |
| Contents with several lines, by `\n` | **done** | No test names it |
| Contents in a box where you can type long text | **unsure** | Ours is one text field. To try side by side |
| Link to levels or guides | **unsure** | The help does not say it for tags. Ours follows its object |
| Parameters: your own fields | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.TagsShowTheValueOfTheObjectOrOfItsStyleAndFollowChanges`) | Not in description, under Later there |

### Values that can stand in the text

Written as `%<element.name>%` in a tag and as `%<name>%` in a style. Ours takes both forms in both places.

| VisualARQ | Status | Curva Lite |
|---|---|---|
| name, description, tag, style.name, elevation | **done** | `ATagShowsTheValuesOfItsObjectAndNothingForWhatItDoesNotHave` |
| height, width, length, area, volume | **done** | `a_tag_shows_what_its_object_has` |
| profile.width, profile.height of beams and columns | **done** | `a_tag_shows_what_its_object_has` |
| layerThicknesses, layerTopOffsets, layerBottomOffsets of walls, by layer number from 0 | **done** | `a_tag_shows_what_its_object_has` |
| Own parameters of the object: `element.parameters["..."]` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FieldTests.TagsShowTheValueOfTheObjectOrOfItsStyleAndFollowChanges`) | In the description under Later |
| Own parameters of the style: `element.style.parameters["..."]` | **done** (`field_styles.rs` tags, same Rhino test) | The same |
| Parameters of Grasshopper styles | **missing** | Not in description |
| A value that the object does not have shows nothing | **done** | `a_value_that_an_object_does_not_have_shows_nothing`. Ours also says so on the command line |

## Style settings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A window with all styles of this kind | **done** | `TagStyles`. `AFileStartsWithAStyleForDoorsAndWindows` |
| New style | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Adds one at once, as VisualARQ does. `StylesAreMadeRenamedAndDeleted` in `TagStyleTests.cs` |
| Duplicate, rename, and delete when nothing uses it | **done** | The same test |
| A change to a style changes every tag that has it | **done** | `EveryValueOfAStyleCanBeChangedInItsWindow` |
| New, duplicate, rename and delete also from a right-click menu and from tool buttons at the top | **partly**: the right-click menu is **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function); the tool buttons at the top are **missing** | `StyleTests.TheListOfEveryStylesWindowHasARightClickMenuWithNewDuplicateRenameAndDelete`. Three buttons under the list too |
| A picture of the style | **missing** | The model shows the changes while the window is open. Not in description |
| Attributes: layer and visibility | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Layer, visibility, colours, line type and print width are in the style window and follow the style. `AttributeTests` (`EveryKindOfObjectFollowsItsStyle`, `EveryChoiceInTheWindowCanBeMade`) |
| Attributes: font, text height, alignment | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Font from a list of the fonts of the computer, text height, and the alignment of the lines (left, centre, right). `TagTextStyleTests.AFontChangesTheLetters`, `TheLinesLieAtTheirLeftEndsTheirMiddlesOrTheirRightEnds`, `TheStyleWindowHasTheFontAndTheAlignment` |
| Attributes: the Rhino annotation style | **missing** | Not in description |
| Attributes: model scale of the text | **differs** | Ours keeps its size in the model; on a layout it keeps that size too: `ATagKeepsItsSizeOnALayout`. A scale to type: not in description |
| Attributes: display colour, line type and scale, print colour, print width | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Layer, visibility, colours, line type and print width are in the style window and follow the style. `AttributeTests` (`EveryKindOfObjectFollowsItsStyle`, `EveryChoiceInTheWindowCanBeMade`) |
| Frame: rounded, rectangle or hexagon | **done** | `TheFrameGoesAroundTheText` |
| Frame: none | **done** | Ours only. The help does not name it |
| Frame: from your own block | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `From block` and a list of the blocks of the file, only when the file has one. The block keeps its size and has its base point at the middle of the text; lines, hatches and text count, solids are left out; a block that is gone leaves no frame. `TagFrameTests.ABlockFramesTheTextWithItsBasePointAtTheMiddleOfTheText`, `TheBlockTurnsWithTheTagAndSolidsAreLeftOut`, `TextAndHatchesOfTheBlockAreDrawnToo`, `ABlockThatIsGoneLeavesNoFrameAndTheStyleNeedsABlock`, `TheStyleWindowOffersBlocksOnlyWhenTheFileHasOne`, `ATagInABlockLooksRight`. Changing the block in Rhino does not change the tags until they are made again: missing |
| Contents: text with values in it | **done** | `Text`. `EveryValueOfAStyleCanBeChangedInItsWindow` |
| Parameters tab: your own fields, with values by style | **partly** (tag style tab not tried) | Not in description |
| Ready styles: one for doors and windows | **unsure** | Ours has one that shows the Tag field. What VisualARQ has for other objects: to try in VisualARQ |

## Control points and arrows

| VisualARQ | Status | Curva Lite |
|---|---|---|
| A tag has no control points | **done** | The same in ours |
| Move it freely, apart from its object | **done** | `a_tag_keeps_the_place_that_the_user_gives_it` |

## Edits and other commands

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Open the properties: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ObjectProperties` opens Rhino's Properties panel. `PropertiesTests.WithoutASelectionTheCommandsAskForAnObject` |
| Open the properties: double-click the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | Opens Rhino's Properties panel. `PropertiesTests.ADoubleClickShowsTheProperties` |
| Open the properties: long right-click, Tag > Properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Open its style: button or menu, then pick the object | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `StyleProperties`. `PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle` |
| Open its style: Alt, Shift or Ctrl with a double-click | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `PropertiesTests.Styled` |
| Open its style: long right-click, Tag > Style Properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **differs** | Rhino closes its right-click menu for objects to plug-ins, so there is none to add to. The same is reached with the double-click (Properties panel), Alt, Shift or Ctrl with a double-click (style), the toolbar buttons Object properties and Style properties, the `Sel...` commands, and the Properties panel pages. |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `SelTags`. `SelectionTests.SelTagsSelectsOnlyTags` |
| Move the object: its tag moves along and keeps its distance | **done** | `ATagFollowsItsObjectAndAFixedOneStays` |
| Delete a tag alone | **done** | As any Rhino object. `ATagGoesWithItsObjectAndComesBack` covers the object |
| Deleting the object deletes its tags | **done** | `ATagGoesWithItsObjectAndComesBack`. Tried with a door |
| Copying an object with its tag gives the copy its own tag | **done** | `ACopyBelongsToTheCopyOfItsObject`. Tried with a door. A copy of the door alone has no tag |
| Text changes at once when the object changes | **done** | `a_tag_changes_when_its_object_does` |

## With other objects

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Tags on every kind of VisualARQ object | **done** | `EveryKindOfObjectCanHaveATag`. Not for guides, which have labels |
| Tags on plain Rhino objects, with their own parameters | **unsure** | The help names only VisualARQ objects. Ours does not take them. To try in VisualARQ |
| Tags on furniture, elements, roofs, annotations | **differs** | Furniture, elements and annotations can have a tag: `TagTests.EveryKindOfObjectCanHaveATag`, `a_tag_and_a_table_know_furniture`. Roofs are not there yet, see `14-roofs.md` |
| Several tags on one object | **done** | `more_tags_of_one_object_do_not_lie_on_each_other` |

## In plans, sections and drawings

| VisualARQ | Status | Curva Lite |
|---|---|---|
| Tags lie flat, for a view from above | **done** | `ItStaysFlatAndItsPreviewFollowsItsObject` |
| They do not show in elevations | **done** | `SectionsAndElevationsDoNotShowTags` |
| With the cut of a level on, only the tags of that level show | **done** | `AFloorPlanShowsOnlyTheTagsOfObjectsOnItsLevel` |
| Plan drawings | **done** | `APlanDrawingShowsTheTagsOfItsLevel` |
| A file opens without the plug-in, as blocks | **done** | `WithoutCurvaLiteATagIsAnOrdinaryBlock` |

## Missing, in order of importance for an architect

1. Your own fields for objects, shown in tags.
2. Frame from your own block.
3. Font, alignment, colour and line type of a tag style.
4. Tagging what is already selected without waiting for Enter.
5. A picture of the style.
6. The right-click menu to reach the settings, and selecting all tags.
7. Tags for roofs, furniture and elements, once these exist.

Lines: 55 done, 3 differ, 15 missing, 0 wait on OPO, 10 unsure.
