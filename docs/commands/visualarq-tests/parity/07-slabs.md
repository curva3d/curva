# Parity: slabs

Checked on 15 December 2026 against VisualARQ's public help and the code and tests of Curva Lite, as of commit 72ab98f. Curva
Lite itself was not tried by hand. What steps 1 to 3 of `docs/build-order.md` changed was checked again later that day, in the
code and tests of the working tree. Faults found then are named at their lines, and were shown by small tests of the core.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO**, **unsure** (why).
"Not in description" means `docs/behaviour/09-slabs.md` leaves it out. "Tried" means tried in VisualARQ 3.2 on 15 December
2026, by script in a new file with its first styles. "Needs the mouse" means it could not be tried by script.

## Commands and buttons

| VisualARQ | Curva Lite | Status |
|---|---|---|
| Slab | `FloorSlab` (Rhino has `Slab`), `SlabTests.ARectangleLiesUnderTheConstructionPlaneOnItsOwnLayer` | **done** |
| Slab styles | `SlabStyles`, `SlabTests.StylesAreMadeChangedAndDeletedInTheSameWindowAsThoseOfWalls` | **done** |
| Slab from curves, as a button | its own button, `ToolbarTests.AButtonMakesItsObjectFromWhatIsPicked` | **done** |
| Slab from surface, as a button | its own button, same test | **done** |
| Add boundary | `SlabAdd`, `SlabTests.AreasAreAddedAndSubtracted` | **done** |
| Subtract boundary | `SlabSubtract`, same test | **done** |
| Subtract stair clearance | `SlabSubtractStair`, see below | **done** |
| All toolbar and menu entries | all of them, `ToolbarTests.TheSlabButtonsChangeASlab`, see `00-toolbar-and-menu.md` | **done** |

## Ways of making it

In every way the insert dialog opens first, with the style and the starting options.

### 1. Rectangle from two corners (how the command starts)

1. Choose the style and the options.
2. Pick one corner.
3. Pick the opposite corner. The slab is made.

- The steps — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`FloorSlab`; `SlabTests.ARectangleLiesUnderTheConstructionPlaneOnItsOwnLayer`, `SlabTests.ARectangleFollowsAConstructionPlaneThatIsTurnedAndRaised`)
- The command goes on with the next slab until Enter or Esc, in each way — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`GoingOnTests.Slabs`, `SlabsFromCurvesGoOnToo`). What was made stays after Esc
- Live preview while picking the second corner — **done** (`FloorSlabCommand.DrawRectangle`; the core side is `slabs.rs a_preview_shows_the_slab_and_changes_nothing`)
- The command goes on with the next slab until Enter (tried) — **differs**: ours ends after one

### 2. Rectangle from three points

1. Choose the style and the options.
2. Choose `3Point` on the command line.
3. Pick the start of one edge.
4. Pick the end of that edge.
5. Pick the width.

- The steps — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (option `3Point`; `SlabTests.ThreePointsGiveATurnedRectangle`)

### 3. From curves

1. Choose the style and the options.
2. Choose `FromCurves`, or start from its button.
3. Pick one or more curves, flat and closed. Enter.
4. Each curve gives a slab.

- Several curves at once, curves stay — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabTests.ClosedCurvesGiveSlabsAndTheRestIsSkippedWithOneMessage`)
- Preview of the slabs while picking — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabTests.ThePreviewShowsTheSlabsOfThePickedCurves`)
- Curves with arcs, circles and free curves — **waits on OPO** (opo 65): skipped with a message (`FlatAreas`). Tried: the edges are true curves
- A curve inside another — tried: two separate slabs that overlap, and no hole — **unsure**: ours was not compared
- Flat curves that are not level, for a sloped slab — **waits on OPO** (library 145): skipped. Tried: it works; an upright curve leaves an empty object
- Curves selected before the command are used as soon as `FromCurves` is chosen (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`GoingOnTests.SelectedAreasAreUsedAtOnce`)

### 4. From surfaces

1. Choose the style and the options.
2. Choose `FromSurface`, or start from its button.
3. Pick one or more flat surfaces. Enter.

- Several surfaces at once, with their holes — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabTests.LevelSurfacesGiveSlabsWithTheirHoles`)
- Surfaces selected before the command — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`GoingOnTests.SelectedAreasAreUsedAtOnce`)
- Surfaces with curved edges — **waits on OPO** (opo 65): skipped with a message
- Flat surfaces that slope (tried) — **waits on OPO** (library 145): skipped

## Command-line options and starting values

| Option | Starting value in VisualARQ | Curva Lite | Status |
|---|---|---|---|
| `3Point` | off | `3Point` | **done** (`ThreePointsGiveATurnedRectangle`) |
| `FromCurves` | off | `FromCurves` | **done** (`ClosedCurvesGiveSlabs...`) |
| `FromSurface` | off | `FromSurface` | **done** (`LevelSurfacesGiveSlabs...`) |
| Style | 300 mm thick, one normal layer (tried) | first is "Floor 290 mm": screed 60, insulation 30, concrete 200 mm, as OPO starts | **differs**: own styles, which the plan wants |
| Alignment | Top; also Center and Bottom (tried) | Top | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`TypedOptionTests.ASlabReadsItsAlignment`) |
| Elevation | no such field in the insert panel (tried) | 0 above the construction plane | **differs**: ours is extra |
| Edge cut | By style, which is Plumb (tried) | no setting | **waits on OPO** (library 145) |
| Load bearing | on (tried) | Yes | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabPieceTests.ASlabStartsAsLoadBearingAndThatCanBeChanged`) |
| Other options of the command | none (tried) | name, description, tag, link to level can be typed too | **differs**: ours are extra |

## The insert dialog

- Opens with the command, shows all settings, closes with it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabTests.ItWorksWithThePanelOpen`)
- Dockable — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen`)
- Groups General, Display, Geometry, Location that fold — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.TheSettingsAreInFourGroupsInTheSameOrder`)
- Preview of the slab in plan and in 3D, not worked out while folded — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`, `AFoldedPictureIsNotWorkedOut`)
- Values are kept for the next slab — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind`)

## Settings in the properties panel

Tests: `SlabTests.ThePanelChangesSlabsAndShowsTheirSizes`.

### General

- Type, shown — **differs**: the title of the page says it
- Name — **done**
- Description — **done**
- Style — **done**
- Tag — **done**
- Load bearing — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabPieceTests.ASlabStartsAsLoadBearingAndThatCanBeChanged`, `slab_layers.rs a_slab_carries_the_building_unless_the_user_says_no`)

### Display

- Isocurves: density, and show or hide — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object
- Plan visibility: hidden, projection, projection with what is overhead — **missing**. Starts as projection with overhead (tried). Description 31

### Geometry

- Volume, area and thickness, shown — **done**
- Thickness of each layer of this one slab, apart from its style — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabPieceTests.OneSlabCanHaveItsOwnThicknessOfALayer`, `TheLayersHideForSlabsOfDifferentStyles`, `slab_layers.rs one_slab_can_have_another_thickness_of_a_layer`, `an_own_thickness_stays_while_its_layer_is_there`). Where the selected slabs differ, the box is empty already, so emptying it does not give the thickness of the style: type a number first
- Edge cut: by style, plumb, square or flat — **waits on OPO** (library 145). Matters only for a slope. Tried: the thickness is measured square to the slope; plumb is upright, square is square to the slope, flat makes the underside level at the low edge

### Location

- Elevation, in world height — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`slabs.rs`, and `SlabSharingTests` for its level)
- Alignment: top, center, bottom — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabTests.TheAlignmentSaysWhichPartLiesOnTheBoundary`)

### Other pages

- Link to levels — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabSharingTests.ASlabGoesAlongWithItsLevelWhenBothAreLinked`)
- Link to guides — **differs**: our switch is the other way round, `Let go from guides` on a page of its own (`GuideTests.WhatWasLetGoStays`, `guides.rs a_slab_with_an_edge_or_a_corner_on_a_guide_is_stretched`)
- Own parameters — **done** (`field_kinds.rs`)
- IFC tag — **waits on OPO**: OPO's writer takes only walls and what is in them (opo-rs issue 118). `ExportToIFC` leaves the slab out and says so (`ifc.rs: each_kind_that_is_not_written_is_named_in_the_message`)
- Section style for this one object — **missing**. Rhino's own setting is on the block: **unsure** whether our cut follows it
- Several slabs together in one step — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (the shared page; tested for walls in `PanelTests.SeveralWallsChangeTogetherInOneStep`)

## Style settings

Window `SlabStyles`. Tests: `SlabTests.StylesAreMadeChangedAndDeletedInTheSameWindowAsThoseOfWalls`, `slabs.rs slab_styles_change_like_wall_styles`.

### The window

- New, duplicate, rename — **done**
- Delete, only when no slab uses it — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`StyleTests.TheWindowRefusesWhatCannotBe`)
- Changes go to every slab with the style — **done**
- Open it from a slab — **differs**: the command and a double click with Alt, Shift or Ctrl do it (`PropertiesTests.Styled`). The right-click menu does not
- Preview of the style in plan and 3D — **missing** in the window. Ours shows the change on the slabs in the model
- New from a Grasshopper definition — **missing**. Not in description

### The style

- Total thickness, shown — **done**
- Attributes: layer, visible or not, render material, color, linetype and its scale, print color and width, section style; each by object, parent or layer — **missing**. Not in description
- Own parameters with values for the style — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`AttributeTests.AStyleOfEveryKindHasOwnFieldsAndItsObjectsShowTheValueAndCanHaveAnotherOne`)

### Each layer

- Add, delete, move up and down, at least one — **done**
- Name — **done**
- Thickness — **done** (`slabs.rs the_first_style_is_the_one_of_opo` for the limits)
- Type: core or normal — **differs**: ours are called Core and Finish, and the type has no effect on what a slab meets
- Attributes of each layer, with its own hatch in a section — **missing**. Not in description

## Control points and arrows

- One for each corner of the boundary — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabTests.EachCornerCanBeDragged`, `SlabTests.ACornerCanBeDraggedWithTheMouse`)
- One for each corner that a hole or an added area brought — **done** (same test; `slabs.rs corners_of_the_boundary_and_of_holes_can_be_dragged`)
- The points of a curved boundary — **waits on OPO** (opo 65), as there are no curved boundaries
- They come on when one slab is selected — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabViewTests.AClickOnItsEdgeSelectsASlabAndShowsItsCorners`)
- Rhino's own commands and keys for control points, for one or several slabs — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for `PointsOn` and `PointsOff` (`ReachTests.TheControlPointsOfSeveralObjectsShowWithPointsOnAndMoveTogether`, walls)

## Edits and other commands

### Add a boundary

1. Select one or more slabs. Enter.
2. Select the boundary: flat and closed, at any height. Enter.

- The area is added in plan — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabAdd`; `SlabTests.AreasAreAddedAndSubtracted`)
- Several slabs and several curves at once, at any height (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabPieceTests.SeveralSlabsTakeSeveralCurvesAtAnyHeight`, `slabs.rs several_slabs_change_each_on_its_own`). Fault: a small part is left out without a word when many large curves are added with it, such as 300 x 300 mm with 60 curves of 5 x 5 m
- Slabs and curves selected before the command — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabPieceTests.SlabsAndCurvesThatAreSelectedAlreadyAreUsedAtOnce`)
- Curves with arcs — **waits on OPO** (opo 65): skipped
- Flat curves that slope: their outline from above counts — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabPieceTests.SeveralSlabsTakeSeveralCurvesAtAnyHeight`)
- A loose curve changes nothing (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function), and the command line says so (`SlabPieceTests.ACurveThatTouchesNoSlabChangesNothingAndIsNamed`)
- One curve that cannot be used, such as one that crosses itself — **unsure**: ours then changes nothing at all and does not say which curve it was. Not tried in VisualARQ

### Subtract boundaries

1. Select one or more slabs. Enter.
2. Select one or more boundaries: flat and closed, at any height. Enter.

- The areas are cut away straight down, as a hole or at the edge — **done** (`SlabSubtract`; same tests)
- Several slabs at once — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabPieceTests.SeveralSlabsTakeSeveralCurvesAtAnyHeight`)
- A slab cut in two stays one slab with two pieces (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabPieceTests.ASlabInTwoPiecesStaysOneObject`, `ItStaysInTwoPiecesAfterSavingAndOpening`, `slabs.rs a_slab_that_is_cut_in_two_stays_one_slab`)
- A slab of which nothing is left is gone (tried) — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function), and the command line says so (`SlabPieceTests.ASlabWithNothingLeftIsRemovedWithItsTagAndAMessage`, `slabs.rs a_slab_that_loses_everything_is_removed`)
- A hole that touches the edge or another hole in one point — **unsure**: ours refuses it, such as two square holes that meet at a corner. Not tried in VisualARQ
- Curves with arcs: round holes — **waits on OPO** (opo 65)
- Flat curves that slope — **done** (same test as for several slabs)
- In a sloped slab the hole is cut upright — **waits on OPO** (library 145), as there are no sloped slabs. From the help, not tried

### Subtract the free height of a stair

1. Select the slab.
2. Select the stair.
3. Give the free height. It has no starting value, and Enter ends the command (tried).

- The steps — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabSubtractStair`; `StairStyleTests.ASlabGetsAHoleWithTwoMetresFree`, `ASlabGetsAHoleWithTheFreeHeightThatIsTyped`)
- The hole does not follow the stair (tried) — **done**, as in ours
- No starting height, and Enter ends the command — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`StairStyleTests.TheFreeHeightHasToBeTyped`). So there is no preview: nothing is known to show before the height is typed
- A slab that the stair takes away wholly — **unsure**: ours is removed without a message, unlike in Subtract. Not tried in VisualARQ

### Shared edits

- Move, rotate, copy, scale — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabTests.Moved`, `SlabTests.ACopyHasItsOwnHole`, `SlabTests.ScalingChangesTheBoundaryAndNotTheThickness`)
- Tilt a slab — **waits on OPO** (library 145): it is put back (`SlabTests.TiltingIsPutBackAndExplodingLeavesASolid`). Tried: `Rotate3D` works in VisualARQ, and so does `3Point` with points at different heights
- Add, subtract and extract solids — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SolidKindsTests.ASlabTakesAndGivesBackSolids`)
- Split — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) for a polyline (core `edit_tools.rs`, `ReachTests`). A true curve is refused with a message. Tried: a curve across its outline divides it. Description 22
- Interferences — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) in the core and the same code as walls (`SolidsTests`); not tried on a slab in Rhino
- Select all slabs, same style — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SelSameStyle`, `SelectionTests.SameStyleSelectsTheSlabsOfThatStyleOnly`)

## With other objects

### Other slabs

- Layers that are cut the same way have no line between them — **missing**: described for walls, slabs and beams, but there are no joints between slabs
- Between layers of the same type the older slab cuts the newer one (tried) — **waits on OPO** (opo 68)
- Core layers win from normal layers, also when made later (tried) — **waits on OPO** (opo 68)

### Walls

- No line between layers that are cut the same way — **missing**
- Core layers of the slab win from normal layers of the wall (tried) — **waits on OPO** (opo 68; `slabs.rs slabs_and_walls_leave_each_other_whole` shows both stay whole)
- Normal layers of both stay whole (tried in both orders) — **done** (same test)
- Core layers of the wall win from every layer of the slab, also from its core (tried in both orders; the help says the slab's core wins) — **waits on OPO** (opo 68)

### Roofs, stairs and beams

- Roof: a normal roof wins from a normal slab (tried); core wins from normal; no line where cut the same — **waits on OPO** (library 136), there are no roofs
- Stair: both stay whole, as ours do — **done**, without a test. Tried once each for a normal and a core slab, with a stair that has a slab; the help says that they cut each other
- Column: both stay whole, as ours do (tried) — **done**, without a test
- Beam that touches the slab: no line where cut the same — **missing**. Tried: both stay whole in 3D

The rules are in `docs/behaviour/27-how-objects-cut-each-other.md`.

## In plans, sections and drawings

- Cut in a floor plan, with its holes open — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabViewTests.AFloorPlanFillsASlabAndLeavesItsHoleOpen`)
- Layers as lines in a live section — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabViewTests.ALiveSectionShowsTheLayersOfASlab`)
- Layers as lines in a section drawing — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabViewTests.ASectionDrawingShowsTheLayersAsLines`)
- In a plan drawing — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabViewTests.APlanDrawingShowsSlabs`)
- A hatch and color for each layer — **missing**: the cut has one fill
- Hidden with its level — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`SlabViewTests.AHiddenLevelTakesItsSlabsAway`)

## Missing, in order of importance for an architect

1. Walls and slabs that cut each other by core and normal layers, so that a section is right without drawing over it (opo 68).
2. Curved boundaries: arcs, circles and free curves, also for round holes (opo 65).
3. A hatch, material and line for each layer.
4. Sloped slabs, with the three edge cuts (library 145).
5. Plan visibility, for a slab above the cut.
