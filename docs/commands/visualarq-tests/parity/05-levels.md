# Parity: levels

Checked on 15 December 2026 against VisualARQ's public help, descriptions 05 and 06, and the code and tests of Curva Lite.
Curva Lite itself was not tried by hand.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO**, **unsure** (why).
"Not in description" means `docs/behaviour` leaves it out. "Tried" means tried in VisualARQ 3.2 on 15 December 2026, by script
in a new file. "Needs the mouse" means it could not be tried by script.

## Commands and buttons

- `Levels` opens a panel that can be docked â€” **done** (`Levels`; `LevelTests.LevelsLookRight`)
- Toolbar button and menu entry â€” **done** (`ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot`)
- In Rhino's menu of panels â€” **done** (registered in `CurvaLitePlugIn.cs`, no test)
- In the menu of a viewport title â€” **missing**. Not in description
- A command that sets a view to a level or back to the model, from any view (`SetView` in VisualARQ, options Level and Model) â€” **done** (`SetLevelViewTests`: floor plan and model, names with spaces in a script, the two list boxes). Not tried in a window with the mouse yet

## Ways of making one

### New building

1. Press New building.
2. It comes with one level. Give it a name and an elevation in the list.

- The steps â€” **done** (`levels.rs a_new_building_has_one_level_and_a_free_name`)
- Starting elevation 0 (tried) â€” **done**. Its level is called Level 00, ours Floor 1

### New level

1. Select a building.
2. Press New level, or use its right-click menu.
3. It stands 3 m above the highest level of that building.

- The button â€” **done** (`levels.rs a_new_level_is_three_metres_above_the_highest`)
- The right-click menu â€” **missing**

### Several levels at once

1. Right-click a building and choose to add levels.
2. Fill in the window:
   - number of levels;
   - name format, with a place for the number;
   - start number;
   - height, cut plane height, top and bottom offset for all of them;
   - direction: up or down, and the starting elevation.
3. Check the list in the preview. OK.

- All of it â€” **done** (`SeveralLevelsTests.SeveralLevelsComeInOneStepAndTheNumberOfALevelThatIsThereIsSkipped`, `TheWindowShowsWhatItWouldMakeAndRedForAnElevationThatIsTaken`; `-Levels AddLevels` has every option). Tried: it starts with number 1, name "Level" with the number, start number 00, elevation 0 also when there are levels, height 3000, cut plane 1400, top offset -350, bottom offset -50, direction up
- Numbers in use are skipped. Down: with 00 free the names are 00, -01, -02 (tried once); with 00 in use -01, -02, -03 â€” **done** (`more_levels.rs`, and the first test above)

### New sub-level

1. Select a level or another sub-level.
2. Press New sub-level, or use the right-click menu.
3. It stands 1 m above its level, with its cut plane at 1 m (tried 4 times; the help says 10 cm), no offsets, and the link switch of its level.

- Sub-levels â€” **done** (`SeveralLevelsTests.ASubLevelStartsOneMetreAboveItsLevelAndCountsNoOffsets`)
- Several sub-levels at once, with the same window â€” **missing**. Not in description

### Duplicate

- A building with its levels â€” **done** (same test)
- A level with its settings â€” **done** (`SeveralLevelsTests.ALevelAndABuildingCanBeCopied`). Tried: it keeps its elevation and is named "... - Copy 01"
- A sub-level â€” **missing**. Not in description

### Starting values

| Value | VisualARQ | Curva Lite | Status |
|---|---|---|---|
| First level in a new file | none (tried) | Floor 1 at 0 | **differs** |
| Height of a new level | 3 m | 3 m | **done** |
| Cut plane height | 1.4 m (tried) | 1.4 m | **done** |
| Objects follow the level | off, also for the level that comes with a building (tried with 4 buildings in 2 files) | on | **differs** |
| Top and bottom offset | -350 and -50 mm for a new level (tried) | -0.35 and -0.05 m | **done** (`SeveralLevelsTests.TheOffsetsAreColumnsOfTheList`) |

## The list

- Buildings by name, levels by elevation â€” **done** (`levels.rs levels_are_by_elevation_and_buildings_by_name`)
- Rename a building or level â€” **done** (`LevelTests.EveryChangeIsOneStep`)
- Elevation of a level â€” **done** (same)
- Elevation of a building takes its levels along â€” **done** (`levels.rs a_building_takes_its_levels_along`)
- Height of a level moves the ones above; none for the top level â€” **done** (`levels.rs a_height_moves_the_levels_above`)
- Cut plane height â€” **done** (`LevelTests.ACutFollowsItsLevel`)
- Top offset: how far the upper limit moves when levels are hidden; negative is down (tried) â€” **done** (`HiddenLevelTests`, `TheOffsetsAreColumnsOfTheList`)
- Bottom offset â€” **missing**. Listed under "Later". Tried: the offsets do not change which level an object belongs to
- A row for the surroundings of the buildings, which can be hidden â€” **missing**. Not in description
- Delete a level or building; objects stay â€” **done** (`follow.rs adding_deleting_and_renaming_move_nothing`). Tried: VisualARQ asks first for a building, not for a level, and the sub-levels go along
- The last level and the last building cannot be deleted â€” **differs**: VisualARQ deletes both (tried). Ours deletes the last level too (`levels.rs` deletes all three levels of a house); the old note was out of date. There is no building model on main
- The current level is marked â€” **done**

## Switches and buttons

### For each level

- Set the construction plane to it, with its own button â€” **differs**: ours has only the double click
- Double click: current level, turned on, and the levels above it in that building shown â€” **done** (`level_view.rs making_a_level_current_shows_it_and_those_above_it`)
- Visible on or off, in the active view only â€” **done** (`HiddenLevelTests.ALevelIsHiddenInOneViewAndOnlyThere`)
- Several levels selected and hidden at once â€” **done** (`SeveralLevelsTests.ASwitchOfOneOfSeveralSelectedRowsIsSetForAllInOneStep`, for linked; visible uses the same path)
- Hiding the current level moves the plane to the level below â€” **done** (`level_view.rs hiding_the_current_level_makes_the_one_below_current`)
- Its plan shown as a faint reference on the construction plane of the view, in the color of locked objects â€” **missing**. Not in description
- Objects follow it or not â€” **done** (`FollowLevelTests.BothSwitchesMustBeOn`)
- A click on the switch of a level also sets its sub-levels (tried) â€” **missing**, as there are no sub-levels

### For the view

- Cut plane on or off â€” **done** (`LevelTests.ACutIsOnlyInOneViewAndIsNoObject`)
- With the cut on from above, objects show as a 2D plan â€” **done** (`LevelTests.APlanShowsTheLayersAndTheSwing`)
- Align floor plan: top view with the cut on, nothing else changes â€” **missing** as a button of its own. Not in description
- Set floor plan: top view, cut on, hidden-line display, zoom to the building, live section off â€” **differs**: ours makes a top view with the cut and zooms to the model (`LevelTests.AFloorPlanIsATopViewWithTheCut`). It does not change the display mode: this Rhino 8 has no mode named Hidden (its modes are Wireframe, Shaded, Rendered, Ghosted, X-Ray, Technical, Artistic, Pen, Monochrome, Arctic, Raytraced), and the plan name "Top - <level>" is done. Whether it turns a live section off: not tried
- Insert the plan of this level as a drawing, from the panel â€” **missing** in the panel. `PlanDrawing` does it. Not in description
- Align ceiling plan: view from below as in a mirror, cut on â€” **missing**. Listed under "Later", without the parts
- Set ceiling plan: the same with display mode and zoom â€” **missing**
- Insert a ceiling plan as a drawing â€” **missing**
- One switch that keeps the levels the same in all views â€” **missing**. Not in description
- Elevations measured from the building or from zero â€” **done** (`SeveralLevelsTests.ElevationsStartFromZeroAndTheChoiceIsKeptInTheFile`; the marks are built elsewhere): Tried: the list starts from zero, and the marks always show the height from the building. Not in description
- Level states: save, load and delete what is hidden under a name â€” **missing**. Listed under "Later"

### Right-click menu of the list
Tried. On a building: show all, show building boundaries, show building, isolate, set, extract and remove the boundary, duplicate, add level, add levels, delete. On a level: show all, show building boundaries, isolate, duplicate, add sub-level, add sub-levels, delete.

- Show all â€” **differs**: a button, also turns the cut off (`level_view.rs isolate_shows_one_level_and_show_all_everything`)
- Isolate a level â€” **differs**: a button (same test)
- Isolate a building â€” **missing**. Not in description
- Show a building â€” **missing**. Not in description
- Set, extract and remove the boundary â€” **missing**
- Add, duplicate and delete â€” **missing** in a menu; delete and add are buttons

## Boundary of a building

1. Press the boundary button of a building.
2. Pick two opposite corners of a rectangle; or choose `FromCurves` and pick a closed curve with straight edges, no inner corners and at most 8 edges; or choose `None` to remove it.

- A rectangle â€” **done** (`SeveralLevelsTests.ABuildingCanBeShownAloneWithItsBoundary`, `AnOutlineThatIsNotConvexIsRefusedAndNothingChanges`)
- From a curve â€” **missing**
- Remove it â€” **missing**
- Extract it as a curve in the model â€” **missing**. Not in description
- It shows dotted on the ground while the building is selected â€” **missing**. Not in description
- With it, hiding a level or building works only inside it â€” **missing**. Listed under "Later"

## Links of objects

- Objects on a level move when its elevation or that of its building changes â€” **done** (`FollowLevelTests.ABuildingMovesWithEverythingOnIt`). Only the switch of the level that changes counts (tried)
- An object belongs to a level when its underside is at or above it (tried). Two levels at one elevation: the object goes with whichever is moved â€” **unsure**: ours was not compared
- Objects as high as their level get its new height â€” **done** for walls (`follow.rs a_height_moves_what_stands_above_and_stretches_walls_as_high_as_their_level`)
- The same for columns, curtain walls and stairs â€” **unsure**: VisualARQ does it when their top was exactly at the next level (tried). Description 06 names only walls
- The same for spaces â€” **unsure**, not tried
- Switch for each object: link to levels â€” **done** (same tests). How it starts in VisualARQ needs the mouse
- Switch for each object: link to guides â€” **differs**: ours is the other way round (`GuideTests.WhatWasLetGoStays`)
- Both switches on one page, for Rhino objects too â€” **done**: link to level is on the page Constraints with the guide switch (`ConstraintsPageTests`); it stays among the settings of new objects
- Plain Rhino objects follow a level â€” **differs**: ours do not. In VisualARQ solids and curves do (tried in 2 files)

## With other objects

- New objects start on the current level â€” **done** (`LevelTests.NewWallsStandOnTheCurrentLevelOfTheView`)
- A hidden level hides parts of objects, also plain Rhino objects â€” **done** (`HiddenLevelTests.WhatIsLeftOfAnObjectCanBeClicked`)
- Saved, imported and in other units â€” **done** (`LevelTests.AFileKeepsItsLevelsAndTheCutsOfItsViews`, `AnImportKeepsTheLevelsOfThisFile`, `ANewUnitWithTheModelScaledKeepsTheRealSizes`)

## In plans, sections and drawings

- Marks with name and elevation in front and side views, the current one highlighted â€” **missing**. Tried in Front and Right: a triangle with the elevation above it and the name below, at the right edge, with a dashed line across the view, always the same size on the screen. None in Top and Perspective. Printing was not tried
- Those marks on or off in the options â€” **missing**. They start on; the switch was not found (tried). Not in description
- The name of the level as the name of the view â€” **differs**: ours is called Top (`LevelViews.MakePlan`). Not in description
- Levels as a choice for plan drawings â€” **done** (`TypedOptionTests.APlanDrawingReadsItsLevel`)

## Missing, in order of importance for an architect

1. Elevation marks in front and side views.
2. Add several levels at once, and duplicate a level.
3. The plan of another level as a faint reference under the one being drawn.
4. Top and bottom offset, to hide a floor together with its slab.
5. Ceiling plans.
6. Level states, and the same levels in all views.
7. Align floor plan, hidden-line display in set floor plan, and the plan drawing from the panel.
8. Sub-levels.
9. Building boundaries.
10. Right-click menu, several rows at once, and a button for the construction plane.
11. Elevations from zero as well as from the building.

## Steps 35 on `agents/levels`: the core is built, the Rhino side is not

Built in the Rust core and tested there (`tests/more_levels.rs`, `levels.rs`, `level_view.rs`, `follow.rs`), and **not marked done above**
because nothing has been tried in Rhino or by hand yet: adding several levels at once (`level_add.rs`, with a list that shows
clashes through the `add_levels_plan` request), duplicating a level or a building, sub-levels, offsets at the top and bottom of
hidden levels, building boundaries (3 to 8 corners, convex) with show building, isolate building and hide environment, the link
switch, and equal elevations. Still to do in `rhino/CurvaLite`: the panel (window for several levels, offset
columns, boundary buttons, right-click menu, elevations from zero), and `SeenSpace` using `pieces` from the view answer.
