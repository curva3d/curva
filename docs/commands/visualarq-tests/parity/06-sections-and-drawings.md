# Parity: sections, plan drawings and section drawings

Checked on 15 December 2026 against VisualARQ's public help, descriptions 05, 07 and 08, and the code and tests of
Curva Lite. Curva Lite itself was not tried by hand. VisualARQ calls the drawings plan view and section view. Door and window elevations have
their own description (20) and are not in this file.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO**, **unsure** (why).
"Not in description" means `docs/behaviour` leaves it out. "Tried" means tried in VisualARQ 3.2 on 15 December 2026, by script
in a new file with its first styles. "Needs the mouse" means it could not be tried by script.

# Section lines

## Commands and buttons

| VisualARQ | Curva Lite | Status |
|---|---|---|
| Section | `SectionLine`, `SectionTests.DrawingOneIsOneStepAndItIsOnItsOwnLayer` | **done** |
| Section styles | `SectionStyles`, `SectionJogTests.StylesAreMadeChangedAndUsedByNewLines`, `AStyleThatIsUsedOrIsTheFirstCannotBeDeleted`, `TheStyleOfALineCanBeChangedInItsProperties` | **done**: a small window, and a command-line form with every option. Arrows are the lines of the core, not blocks |
| Add jog (right-click menu, or typed) | `SectionAddJog`, `SectionJogTests.MorePointsMakeJogsThatCanBeAddedAndRemoved` | **differs**: a command, a toolbar button and a button in the Sections panel. RhinoCommon has no way for a plug-in to add to the right-click menu of an object. It repeats until Enter |
| Remove jog (right-click menu, or typed) | `SectionRemoveJog`, `SectionJogTests.MorePointsMakeJogsThatCanBeAddedAndRemoved` | **differs**: as Add jog |
| Reverse (right-click menu, or typed) | `ReverseSection`, typed only, `SectionTests.ReverseSectionTurnsItAround` | **differs**: not in the right-click menu |
| Section manager | `Sections`, `LiveSectionTests.ThePanelAndTheModelShowTheSameSection` | **done** |
| Toolbar buttons and menu entries | `toolbar.json`, `ToolbarTests` | **done** |

## Ways of making it

1. The insert dialog opens. Choose the style.
2. Pick the first point.
3. Pick the next points. Right click or Enter ends the line.
4. Move the cursor across the line and click. This gives the viewing direction and the depth.
5. Type the reference text.

- Two points — **done** (`SectionLine`; `sections.rs the_side_and_the_depth_come_from_a_point`)
- More points, for a section with jogs, at any angle (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionJogTests.MorePointsMakeJogsThatCanBeAddedAndRemoved`). Enter ends the points
- Side and depth with a preview — **done** (`sections.rs a_preview_shows_what_it_would_see`)
- Which side is meant: it looks towards the click (tried twice; the help says the opposite) — **done** (`sections.rs the_side_and_the_depth_come_from_a_point`)
- Reference with the next free one offered — **done** (`sections.rs a_new_one_gets_the_next_free_reference`)

## Command-line options and starting values

- Reference: the prompt shows no starting value (tried). Ours offers S1, S2, ... — **differs**
- Style: one called Default (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function): the `_Style` option names one, and the first style starts a new line (`SectionJogTests.AJogCanBeDraggedAndANewLineStartsWithTheFirstStyle`)
- Elevation: ours is that of the construction plane — **unsure**, only tried at 0

## The insert dialog

- A window with the style first (tried) — **differs**: the style is an option on the command line, not in a window. Ours has name, description and elevation while drawing (`InsertWindowTests`)

## Settings in the properties panel

Test: `SectionTests.ItsSettingsAreInTheProperties`.

- Reference, name, description — **done**
- Style — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionJogTests.TheStyleOfALineCanBeChangedInItsProperties`)
- Elevation — **done** (`sections.rs the_elevation_does_not_change_the_cut`)
- Depth — extra in Curva Lite, done in the same test
- Own parameters — **missing**. Not in description

## Style settings

- List of styles; new, duplicate, rename, delete only when unused — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionJogTests.StylesAreMadeChangedAndUsedByNewLines`, `AStyleThatIsUsedOrIsTheFirstCannotBeDeleted`)
- Attributes: layer, visible or not, text style, text height and alignment, color, linetype, print color and width — **done** (the window of `SectionStyles`; the fields are the same as in the core)
- Arrow: none, triangle (the start), arrow, two kinds of ribbon, line, circle, or a block — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionJogTests.StylesAreMadeChangedAndUsedByNewLines`; a block: `ABlockArrowStandsAtTheEndsOfTheLine`, `ATriangleStandsWhereTheBlockIsGone`, `ABlockArrowFollowsItsBlockWhenTheBlockChanges`)
- Size and offset of the arrow, both starting at 500 in the units of the file (tried); filled or not; mirrored only for a block. The offset counts for the triangle, the arrow and the ribbons — **done** (same window; the lines of the arrows are made by the core)
- Text at the start and at the end, each with the reference in it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`end_text`, `start_text`; `DrawingTextTests`). Tried: the end starts as A'
- Own parameters — **missing**. Not in description

## Control points and arrows

- Both ends — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionTests.Dragged`)
- Depth — **done** (same)
- Jogs — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionJogTests.AJogCanBeDraggedAndANewLineStartsWithTheFirstStyle`)
- Viewing direction, on the arrow — **done** (same)
- Place of the reference text — **done**: a control point at each text (`SectionStartText`, `SectionEndText`)

## Edits

### Add a jog

1. Select the section line.
2. Click near the line. The jog comes at the nearest point of it.

- All of it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionJogTests.MorePointsMakeJogsThatCanBeAddedAndRemoved`): a command and a button, no right-click menu

### Remove a jog

1. Select the section line.
2. Click near a jog. The nearest one goes.

- All of it — **done** (same test)

### Reverse

1. Select a section line. Ours takes several.

- The command — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionTests.ReverseSectionTurnsItAround`)
- The control point on the arrow — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionTests.Dragged`)

### Shared

- Move, rotate, copy, scale, explode — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionTests.RhinosCommandsWorkAndACopyGetsTheNextReference`, `ExplodingLeavesLinesAndTexts`)
- Select all section lines, same style — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionJogTests.SameStyleSelectsTheSectionLinesOfThatStyleOnly`)

## The section panel

- New — **done**
- Delete — **done**
- Deleting a section line deletes its drawings too (tried once) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionDrawingTests.ADrawingGoesWhenItsSectionLineIsDeleted`, `DrawingStyleTests.DeletingASectionLineDeletesItsDrawingsInOneStep`): one undo step, the command line says how many
- Live section on or off, also with a double click, in one view — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LiveSectionTests.OneViewHasASectionAndAnotherACut`)
- Align: the view looks at the section, live section on — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LiveSectionTests.AlignLooksStraightAtIt`)
- With jogs, align looks at the first piece — **done**: the view direction is that of the first piece (not tried by hand)
- Set: align, zoom, floor plan cut off — **differs**: VisualARQ also changes the display to hidden-line. Ours leaves it. Not in description
- List by reference — **done** (`sections.rs the_list_is_by_reference`)
- A row and its line highlight each other — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LiveSectionTests.ThePanelAndTheModelShowTheSameSection`)
- A click beside the rows lets go of the highlight — **unsure**: no test
- Live sections in the details of layouts — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) when a detail is active (`LiveSectionTests.ADetailOfALayoutCanShowALiveSection`); the panel refuses while the page itself is active
- In the menu of a viewport title — **differs**: RhinoCommon has no way for a plug-in to add to that menu. The panel and the commands do it

## Live section

- Hides what is in front, beyond the depth and past the ends — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LiveSectionTests.ItHidesWhatIsInFrontTooFarAndPastTheEnds`)
- Cuts fill solids, also closed Rhino polysurfaces — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`LiveSectionTests.WhatItCutsIsFilled`)
- Closed meshes are filled too — **unsure**: no test names them for a live section
- The fill uses the section style of the object: hatch, its scale, angle and color, outline — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`CutHatchTests.AHatchShowsInAFloorPlan`, `AnOutlineCanBeLeftOut`; the same code draws live sections and drawings)

## Section styles of objects

This is about what a cut looks like, not about section lines.

- By layer, in Rhino's panel of layers — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function): Rhino's own section styles are used (`CutHatchTests.EachLayerHasItsOwnHatchInASection`)
- By object: by parent, by layer, or its own — **done** (`CutLook.StyleOf`). By clipping plane (`FromSectioner`) gives nothing: the cuts of Curva Lite are no objects. **differs**
- By style of the object, also for each layer of a wall or slab — **done**: each layer is a part with its own look
- One switch for each object: can be cut or not — **unsure**: no test says that an object can be left out of the cut

# Drawings

## Commands and buttons

| VisualARQ | Curva Lite | Status |
|---|---|---|
| Plan view | `PlanDrawing`, `PlanDrawingTests.APlanShowsLayeredWallsDoorsOpeningsAndPlainObjects` | **done** |
| Plan view styles | `PlanViewStyles`, `DrawingStyleTests.TheStyleOfADrawingChangesWhatItLooksLike` | **done** |
| Section view | `SectionDrawing`, `SectionDrawingTests.ASectionShowsWhatIsCutAndWhatIsBehindIt` | **done** |
| Section view styles | `SectionViewStyles`, `SectionJogTests.StylesAreMadeChangedAndUsedByNewLines` (window and command) | **done**: the look of a drawing is tested with plan styles only |
| Update | `UpdateDrawings`, `DrawingChangeTests.ADrawingIsOnlyUpdatedWhenAsked` | **done** |
| Toolbar buttons and menu entries | `toolbar.json`, `ToolbarTests` | **done** |

## Ways of making a plan drawing

### 1. With a rectangle

1. First window: choose the style of the drawing.
2. Second window: floor plan or ceiling plan, and the level.
3. Pick two opposite corners of the area.
4. Pick the place of the drawing.

- The steps — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for a floor plan, with the level on the command line (`PlanDrawing`; `PlanDrawingTests.ADrawingLiesOnTheConstructionPlaneAndOnTheCurrentLayer`, `DrawingChangeTests.ADrawingIsPlacedWithTheMouse`)
- The two windows — **differs**: ours asks on the command line and in `_Options`. Not in description
- Ceiling plan — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.ACeilingPlanShowsWhatIsAboveTheCut`), as a setting of the drawing

### 2. With a curve

1. As above, up to the area.
2. Choose `FromCurve` on the command line and pick a closed flat curve.
3. Pick the place of the drawing.

- All of it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.AnAreaFromACurveHasOnlyWhatIsInsideIt`)

### Options and starting values

| Option | Starting value in VisualARQ | Curva Lite | Status |
|---|---|---|---|
| Style | Default, chosen in a window (tried) | `_Options`, or a small window with more than one style | **done** |
| Plan type | floor (tried) | floor or ceiling | **done** |
| Level | none: one has to be chosen before OK (tried) | the current one of the view | **differs** |
| `FromCurve` | off | an option | **done** |
| View depth | needs the mouse | Level | **unsure** |
| Show boundary | on (tried) | on | **done** |
| Auto update | off: a plan did not follow its wall (tried) | off | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.ADrawingThatUpdatesByItselfDoesSoAndOthersDoNot`) |
| Scale | true size (tried) | true size | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.ScaleTwoMakesTheLinesTwiceAsLong`) |
| Tolerances | those of the document | none | **missing** |

## Ways of making a section drawing

1. The insert dialog opens. Choose the style.
2. Select the section line.
3. Pick the place of the drawing.

- The steps — **done** (`SectionDrawing`)
- The section line selected first, or its reference typed — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionDrawingTests.ASectionLineCanBeSelectedFirst`). Typing is extra
- The window with the style — **done** (`StyleChoiceWindow`, small; skipped in a script and with one style). Not tried by hand
- From a section line with jogs — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingPiecesTests.EachPieceCutsAlongItselfAndTheyStandSideBySide`): each piece cuts along itself, the pieces stand side by side; a piece turned from the first is shortened by its cosine, and one that runs in the viewing direction cuts nothing. Tried: the pieces stand side by side as seen from the front, not unfolded, and no line marks the jog. Rhino crashed the first time and not the second

## Settings in the properties panel

### Both

- Title, name, description — **done** (`PlanFields` and `SectionDrawingFields`)
- Title of a plan starts as the name of its level and follows it — **done** (`drawings.rs the_title_follows_another_level_until_it_is_changed`)
- Title of a section starts as A - A' for the reference A (tried) — **done** (`drawing.rs`, new section)
- Style — **done** (`DrawingPage`, `drawing_style`)
- Update by itself — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.ADrawingThatUpdatesByItselfDoesSoAndOthersDoNot`): after a command, when Rhino is idle, in one undo step
- Absolute and angle tolerance — **missing**. Not in description
- Elevation of the drawing — **missing**: it can be moved, not typed. Not in description
- Own parameters — **missing**. Not in description
- A note when it is out of date — extra in Curva Lite (`DrawingChangeTests.ADrawingIsOnlyUpdatedWhenAsked`)

### Plans

- Level — **done**
- Cut plane: that of the level, or another — **differs**: VisualARQ takes a height from zero in the model, ours from the level (`PlanDrawingTests.TheCutCanHaveItsOwnHeightAndTheBoundaryCanBeShown`)
- View depth: level, level below, unlimited, no projection — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanDrawingTests.EachViewDepthShowsWhatItSays`)
- Plan type: floor or ceiling — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.ACeilingPlanShowsWhatIsAboveTheCut`). A ceiling plan is the z-mirror of a floor plan, looking up; not tried by hand
- Scale of the drawing — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.ScaleTwoMakesTheLinesTwiceAsLong`): the drawing is larger, the lines are the model scaled about the corner
- Show boundary — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanDrawingTests.TheCutCanHaveItsOwnHeightAndTheBoundaryCanBeShown`)

### Sections

- Another section line — **done** (`SectionDrawingFields`)
- Show projection: without it only what is cut — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.WithoutProjectionASectionShowsOnlyWhatIsCut`)

## Style settings

Windows of `PlanViewStyles` and `SectionViewStyles`; tests `DrawingStyleTests.TheStyleOfADrawingChangesWhatItLooksLike`, `TheStyleOfASectionDrawingChangesWhatItLooksLike`.

- List of styles; new, duplicate, rename, delete only when unused — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SectionJogTests.StylesAreMadeChangedAndUsedByNewLines` for the window)
- Attributes of the title and the boundary: layer, text style, height, alignment, color, linetype, print color and width — **done** (the window)
- Overrides of what objects look like beyond the cut: color, linetype, print width — **done** (`TheStyleOfASectionDrawingChangesWhatItLooksLike`)
- The same for what is cut: outline colour, line type, width and whether it shows — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function). The hatch itself comes from the section style of the object (`CutHatchTests`)
- Own parameters — **missing**. Not in description

## Control points

- Corners of the area of a plan — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingChangeTests.ACornerOfTheAreaCanBeDragged`)
- Points of an area from a curve — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.APointOfTheCurveOfAnAreaCanBeMoved`)
- Place of a section drawing — **missing**. Ours has one only on opening elevations. Not in description
- Place of the title text — **missing**. Not in description

## Edits

- Move, rotate, copy, save, other units — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingChangeTests.MovingRotatingAndCopyingWorkAsForAnyObject`, `SavedAndOpenedItIsStillUpToDate`)
- Update the selected ones, or all — **done** (`UpdateDrawings`)
- A section drawing updates by itself when its line moves — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an option of the drawing, off to start with (`DrawingStyleTests.ADrawingThatUpdatesByItselfDoesSoAndOthersDoNot`)
- Update by selecting the section line — **missing**. Not in description
- Select all plan drawings, all section drawings — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`DrawingStyleTests.AllPlanDrawingsOrAllSectionDrawingsCanBeSelected`)

## What the drawings show

- Cut outlines, fills and layer lines — **done** (`drawings.rs the_layers_of_a_wall_show_in_a_plan_and_in_a_section`)
- Edges beyond the cut, without hidden ones — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanDrawingTests.HiddenEdgesAndWhatIsOutsideTheAreaAreLeftOut`)
- Nothing from layers that do not print — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanDrawingTests.WhatIsHiddenOrDoesNotPrintIsLeftOut`)
- Objects keep their layer, color, linetype and print width in the drawing — **differs**: the whole drawing is on the current layer, with two line weights (`DrawingChangeTests.LinesPrintWithTheirOwnWeight`, `AnotherLayerTakesThePartsAlong`)
- Hatches by section style — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`CutHatchTests.EachLayerHasItsOwnHatchInASection`, `AHatchLiesTheSameInTheViewAndInThePlanDrawing`)
- Objects above the cut, dashed, where an object asks for it — **done** (the parts `Above`, `StepsAbove`, `OutlineAbove`)
- Plain Rhino objects, blocks, meshes and curves — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PlanDrawingTests.BlocksSurfacesMeshesAndCurvesAreDrawn`). Curves show in VisualARQ too (tried)

## Missing, in order of importance for an architect

1. Typed tolerances and elevation of a drawing, the place of a section drawing and of its title, and "own parameters": not in description.
2. Update of a drawing by selecting its section line: not in description.
3. A check by hand of everything marked done here: jogs, block arrows, drawing styles, ceiling plans.

## Steps 36 and 37: built in the core and in Rhino

Built in the Rust core and tested there (`tests/section_jogs.rs`, `tests/drawing_styles.rs`, `sections.rs`, `drawings.rs`), and in
Rhino, with the tests named above: jogs in section lines, section styles with the seven arrow kinds and blocks, texts at both ends,
lists of styles for sections, plans and section drawings, ceiling plans, auto update, scale and projection, drawing styles with
overrides, areas from a curve and their points, a plan border that starts on, and the section title `A - A'`. None of it has been
tried by hand yet.
