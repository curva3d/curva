# Parity: openings

Checked on 15 December 2026 against VisualARQ's public help, descriptions 02, 22 and 24, and the code and tests of Curva Lite.
Not tried by hand.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO**, **unsure** (why).
"Not in description" means `docs/behaviour` leaves it out. "Tried" means tried in VisualARQ 3.2 on 15 December 2026, by script
in a new file with its first styles. "Needs the mouse" means it could not be tried by script.

## Commands and buttons

| VisualARQ | Curva Lite | Curva | Status |
|---|---|---|---|
| Opening | `Opening`, `OpeningTests.AnOpeningCutsItsWallAndShowsItsOutlineOnBothFaces` | **untested branch**: openings-main opening.rs, Opening command | **done** |
| Opening styles | `OpeningStyles`, `OpeningStyleFromCurve`; `HoleStyleTests.AFileStartsWithOneDoorStyleAndOneOpeningStyle`; core `hole_styles.rs` | **waiting for styles**: no opening style objects on the branch | **done**: sizes, shape of straight sides, goes into. The dialog was not tried by hand. Circles and arcs wait on OPO (library 153) |
| Opening array | `OpeningArray`, `HoleStyleTests.OpeningArrayCopiesAlongTheWallInOneUndoStep` | **untested branch**: openings-options-main OpeningArray command | **done** |
| Toolbar button and menu entries | those for `Opening`, `ToolbarTests.AButtonMakesItsObjectFromPoints` | **untested branch**: Opening button and menu on openings branches; not read | **differs**: none for styles and array |

## Ways of making it

### 1. By clicking (how the command starts)

1. The insert dialog opens. Choose the style and the options.
2. Click the place. Near the path of a wall or curtain wall, the opening snaps into it.
3. Click a second point. Away from a wall it gives the direction of the width, as tried with doors. It is asked for in a wall too.
4. Click the opening side. It is asked for every time, in a wall and free (tried more than 5 times), although nothing shows it.
5. Go on with the next opening. Enter or Esc ends.

- In a wall — **done** (`OpeningTests.SeveralOpeningsCanBePlacedInOneStep`)
- Standing free — **done** (`OpeningTests.AwayFromWallsItAsksForItsDirectionAndCutsNothing`)
- Step 4, and the second point in a wall — **differs**: ours does not ask, as an opening has no leaf
- The offset option — no such option was seen (tried), so there is nothing to make
- In a curtain wall — **missing**. Not in description
- In a slab — **missing**. Tried: the style has slabs as a choice, off at first. With it on, an opening from a level curve lies in the slab and cuts it. Description 29
- In a roof — **missing**, there are no roofs. Tried: with roofs on in the style, a curve in the slope gives an opening that cuts the roof

### 2. From curves

1. Start `Opening`. Choose the style and the options.
2. Choose `FromCurves` on the command line. It has no button of its own.
3. Select one or more curves: closed and upright. Enter.
4. Each curve gives an opening with that shape, at the place of the curve.
5. It goes into a wall or curtain wall that is close enough, and turns to fit.

- All of it — **missing**. Not in description

## Command-line options and starting values

| Setting | Starting value in VisualARQ | Curva Lite | Curva | Status |
|---|---|---|---|---|
| `FromCurves` | off | none | **untested branch**: openings-options-main FromCurves, rectangles only | **missing** |
| Offset | no such option (tried) | none | **missing**: no Offset option; VisualARQ has none either | **done**: nothing to make |
| Style | its template decides | no setting | **waiting for styles**: no opening style objects on the branch | **missing** |
| Size | first size of the style, 900 x 1000 mm (tried) | 900 x 1000 mm | **untested branch**: openings-main Width 900 and Height 1000 | **done** (`GoingOnTests.NewObjectsStartWithTheseSizes`, `model.rs starting_values_match_the_description`) |
| Cut depth | Auto; also None, which makes no hole (tried with a door) | Automatic | **missing**: no None choice for cut depth | **differs**: no choice None |
| Alignment | Center (seen, description 02) | Centre | **untested branch**: openings-options-main Horizontal option, Centre default | **done** |
| Alignment offset | 0 | 0 | **missing**: no alignment offset option on the branch | **done** |
| Horizontal alignment | Center | Centre | **untested branch**: openings-options-main Horizontal: Left, Centre, Right | **done** |
| Vertical alignment | Bottom | Bottom | **untested branch**: Sill option, default 0 means bottom | **done** |
| Elevation | 0, from the base of the wall | same | **untested branch**: Sill option, default 0 | **done** |
| Plan cut elevation | By level; also at the middle (tried) | none | **to check**: plan cut for openings not confirmed in code | **done** (`plan_cuts.rs`) |
| Isocurves, plan visibility | not in the insert panel (tried) | none | **waiting for styles**: isocurves are a style attribute | isocurves **done** as an attribute of the style (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`); plan visibility: see its own lines |
| Last used values come back | yes | yes, until the file closes | **to check**: remembered values not confirmed in code | **done** (`InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind`) |

## The insert dialog

- Opens with the command and closes with it — **done** (`PanelTests.TheCommandOpensItsPanelAndClosesItAgain`)
- Dockable, with groups that fold — **done** (`InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen`, `TheSettingsAreInFourGroupsInTheSameOrder`)
- Preview of the style in plan and 3D — **done** (`InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`)
- Profile: a list of the sizes of the style, with "Other" to type a size — **missing**. Not in description

## Settings in the properties panel

Tests: `PanelTests.EveryOpeningSettingCanBeChanged`, `PanelTests.AnOpeningHasNoSettingsOfADoorsLeaf`.

- Type, shown — **differs**: the title of the page says it
- Name, description, tag — **done**
- Style — **missing**
- Isocurves — **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object
- Plan visibility — **done** (`plan_visibility.rs`). Starts as projection (tried). Description 31
- Plan cut elevation: at the cut of the level, at the middle, or a height — **done** (`plan_cuts.rs`). Not in description
- Volume and area, shown — **missing**. Not in description
- Profile: sizes of the style, or "Other" — **missing**. Ours has width and height
- Cut depth — **done** (`OpeningTests.ACutDepthLeavesTheRestOfTheWall`)
- Position: a button to pick another point — **missing**
- Alignment, alignment offset, horizontal and vertical alignment — **done**
- Elevation after placing: the world height — **differs**: ours stays the height above the base of the wall
- Opening side — **missing** on purpose: nothing shows it, also in VisualARQ. The owner has not seen this reason yet
- Link to levels — **done** (`follow.rs doors_and_openings_in_a_wall_move_once_and_free_ones_by_themselves`)
- Link to guides — **differs**: switched on the other way round (`Let go from guides`)
- Own parameters, IFC tag — **partly** (own parameters: `field_kinds.rs`; IFC tag still missing) (`docs/behaviour/32-own-fields.md`, `33-export.md`)

## Style settings

Nothing here exists. Description 02 names only a frame that comes later, so the rest is not in description.

- List of styles; new, duplicate, rename, delete — **missing**
- New from a Grasshopper definition — VisualARQ has none for openings (tried), so there is nothing to make
- Attributes of the style and its frame — **missing**
- Shape: rectangle, circle, quarter arc, pointed arch, round arch — **missing**
- Shape from a curve of one's own — **missing**
- Several sizes — **missing**
- Frame: add or delete, width and depth — **missing**
- Frame depth that follows the wall — **missing**
- Made from blocks: a 2D block for plans, a 3D block for the model, or one of the two — **done** (Rust `an_opening_style_with_a_block_gives_it_to_its_openings`, `DoorBlockTests.TheDialogsOfDoorsAndOpeningsOfferTheBlocksOfTheFile`); the shape in Rhino: **not tested**

## Control points and arrows

- Left, center and right of the base — **differs**: ours has the middles of all four sides, which change the size (`OpeningTests.EachSideCanBeDragged`), and no points of the base. The help says that VisualARQ's points move it. Needs the mouse
- Opening side: does nothing in VisualARQ — left out
- Drag the opening along its wall or to another — **done** (`OpeningTests.TheHoleMovesWithTheOpening`)

## Edits and other commands

### Opening array

1. Select doors, windows or openings, all in one wall. Enter.
2. Type the number along the wall. It has no starting value; Enter ends the command (tried).
3. Type the number upwards. It is asked for every time (tried).
4. Click a base point for the distance along the wall.
5. Click or type that distance.
6. Click a base point for the distance upwards.
7. Click or type that distance.

- All of it — **missing**. Whether the number counts the first one, and whether steps 6 and 7 come: needs the mouse. About 8 ways to give the distance by script failed

### Shared edits

- Move, mirror, scale, delete, explode — **done** (`OpeningTests`)
- Flip, solids, interferences — **missing**
- Select all openings — **done** (`SelOpenings`, `sel_openings.rs`, test `select_openings_adds_the_doors_in_walls_and_no_walls`). **Not confirmed in VisualARQ**: it takes doors and windows, as Curva has no opening objects of its own yet. VisualARQ has the command, though its help does not name it (tried)

## With other objects

- The hole in a wall; overlapping holes count once — **done** (`OpeningTests.WhereHolesOverlapOrTouchTheWallLosesTheirAreaOnce`)
- The hole in a curtain wall — **missing**
- An opening without a frame away from a wall cannot be seen or selected in VisualARQ — **differs**: ours shows its outline (better, and wanted by description 02)
- Layers of the wall that wrap around the hole — **differs** (`wraps.rs a_layer_that_wraps_at_openings_lines_the_hole`): only for a hole with straight sides; others are cut as before.

## In plans, sections and drawings

- The wall is open where the plan cuts the opening — **done** (`cut.rs layers_stop_at_the_openings_that_are_cut_too`)
- An opening above the cut, dashed — **missing**

## Missing, in order of importance for an architect

1. Opening array, also for doors and windows.
2. Opening styles with a frame that follows the wall.
3. Other shapes, and openings from curves.
4. Plan visibility and plan cut elevation, for niches and high openings. Done.
5. Openings in curtain walls.
6. Named sizes.
