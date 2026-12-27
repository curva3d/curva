# Parity: doors

Checked on 15 December 2026 against VisualARQ's public help, descriptions 01, 20, 22 and 24, and the code and tests of
Curva Lite. Not tried by hand.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO**, **unsure** (why).
"Not in description" means `docs/behaviour` leaves it out. "Tried" means tried in VisualARQ 3.2 on 15 December 2026, by script
in a new file with its first styles. "Needs the mouse" means it could not be tried by script.

## Commands and buttons

| VisualARQ | Curva Lite | Curva | Status |
|---|---|---|---|
| Door | `Door`, `DrawingTests.ADoorNearAWallGoesIntoItAndCutsIt` | **main**: Door command | **done** |
| Door styles | `DoorStyles`, `HoleStyleTests.AFileStartsWithOneDoorStyleAndOneOpeningStyle`; core: `hole_styles.rs` | **waiting for styles**: no door style objects on main | **done** for sizes, frame, stop, leaf, handle. The dialog was not tried by hand |
| Opening array, for doors too | `OpeningArray`, `HoleStyleTests.OpeningArrayCopiesAlongTheWallInOneUndoStep`; core: `hole_styles.rs a_window_array_makes_copies` | **untested branch**: openings-options-main OpeningArray along the wall | **done** |
| Toolbar button and menu entries | those for `Door`, `ToolbarTests.AButtonMakesItsObjectFromPoints` | **main**: Door button and menu; no style entries | **differs**: none for styles |

## Ways of making it

### 1. By clicking (how the command starts)

1. The insert dialog opens. Choose the style and the options.
2. Click the place. Near the path of a wall or curtain wall, the door snaps into it.
3. Click a second point. Away from a wall it gives the direction of the width (tried with 2 doors). The prompt has the same words as the first one, and comes for a door in a wall too.
4. Click the side it opens to.
5. Go on with the next door. Enter or Esc ends.

- In a wall: steps 2 and 4 — **done** (`Door`; `DrawingTests.ADoorNearAWallGoesIntoItAndCutsIt`)
- Standing free: steps 2, 3 and 4 — **done** (`DrawingTests.ADoorAwayFromWallsStandsFree`)
- The second point for a door in a wall — **differs**: ours does not ask for it
- The click on the side also chooses the end with the hinges — **unsure**: ours does (`DoorSideTests.PlacingADoorReachesEveryWay`), the help says only the side. Needs the mouse
- The door follows the cursor and shows its hole — **done** (the preview of `PlaceInWallCommand`; tested for openings in `OpeningTests.ThePreviewShowsTheOpeningAndTheHole`)
- In a curtain wall — **missing**. Curtain walls exist now (#1530), so this is later work, not impossible in description 15
- In a slab — **missing**. From a level curve it works once the style goes into slabs, which is off at first (tried). By clicking: needs the mouse. Description 29
- In a roof — **missing**, there are no roofs. Tried with a window and an opening, from a curve in the slope. Description 29
- Which of two walls near the cursor is taken — **unsure**. Needs the mouse

### 2. From curves

1. Start `Door`. Choose the style and the options.
2. Choose `FromCurves` on the command line. It has no button of its own.
3. Select one or more curves: closed and flat, at any angle in the model. Enter.
4. Each curve gives a door with that shape, at the place of the curve.
5. It goes into a wall, curtain wall, slab or roof that is close enough, and turns to fit. If not, it stands free and snaps in when it is moved near one later.
6. The insert point is asked for again; Enter ends.
Tried: an upright rectangle in a wall gives a door in that wall, when it is at most one wall thickness from its line. A level curve on a slab gives a free, upright one that does not cut the slab, as slabs are off in the first style. With slabs on, the door lies in the slab and cuts it, half its height beside the curve.

- Done for a closed flat curve in a wall (`door.rs`, FromCurves). On a slab or roof: **missing**. Not in description

## Command-line options and starting values

Tried: the command line has only `FromCurves`. The help also speaks of inserting "with offset" for windows and openings; no such option was seen.

| Setting | Starting value in VisualARQ | Curva Lite | Curva | Status |
|---|---|---|---|---|
| `FromCurves` | off | `Door _FromCurves`: rectangles only; core `hole_styles.rs`; other shapes wait on OPO (library 151) | **done**: Door has FromCurves (`door.rs`) | **done** for rectangles; other shapes wait on OPO |
| Style | its template decides | "Hinged" | **waiting for styles**: no door style objects on main | **done** (`HoleStyleTests`, `hole_styles.rs`): many styles |
| Profile or size | "Default", the name of the only size of the first style: 900 x 2000 mm (tried) | 900 x 2000 mm | **main**: Width and Height options; default 900 x 2100 kept | **done** (`GoingOnTests.NewObjectsStartWithTheseSizes`, `model.rs starting_values_match_the_description`). The list of sizes is missing, see "The insert dialog" |
| Cut depth | Auto; also None or a depth (tried) | Automatic | **waiting for OPO**: door depth comes from the OPO object, no option | **differs**: the same start, but the setting does nothing, see "Geometry" |
| Alignment | Center (measured) | Centre | **waiting for OPO**: placement across the wall is OPO's | **done** |
| Alignment offset | 0 (measured) | 0 | **waiting for OPO**: offset is an OPO parameter, not used | **done** |
| Horizontal alignment | Center (measured) | Centre | Left, Centre and Right, the point at the left edge, centre or right edge; the command option `Horizontal`, tested | **done** |
| Vertical alignment | Bottom (measured) | Bottom | **waiting for OPO**: vertical alignment is OPO's, no option | **done** |
| Elevation | 0, from the base of the wall | same | **waiting for OPO**: elevation is an OPO parameter, not used | **done** (`DrawingTests.ADoorInAWallIsMeasuredFromTheWall`) |
| Maximum aperture | 50% (tried) | 50% | **waiting for OPO**: aperture is an OPO door parameter | **done** |
| Aperture | 0% (tried) | 0% | **waiting for OPO**: aperture is an OPO door parameter | **done** (`model.rs starting_values_match_the_description`) |
| Plan cut elevation | By level; also at the middle (tried) | none | **to check**: plan cut for doors not confirmed in code | **done** (`plan_cuts.rs`) |
| Isocurves, plan visibility | not in the insert panel (tried) | none | **waiting for styles**: isocurves are a style attribute | isocurves **done** as an attribute of the style (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`); plan visibility: see its own lines |
| Last used values come back | yes | yes, until the file closes | **to check**: remembered values not confirmed in code | **done** (`InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind`) |

## The insert dialog

- Opens with the command and closes with it — **done** (`PanelTests.TheCommandOpensItsPanelAndClosesItAgain`)
- Dockable, with groups that fold — **done** (`InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen`, `TheSettingsAreInFourGroupsInTheSameOrder`)
- Preview of the style in plan and 3D — **done** (`InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`)
- Profile: a list of the sizes of the style, with "Other" to type a size of one's own — **missing**: ours has boxes for width and height. Not in description

## Settings in the properties panel

Tests: `PanelTests.EveryDoorSettingCanBeChanged`.

### General

- Type, shown — **differs**: the title of the page says it
- Name, description, tag — **done**
- Style — **differs**: a list with one entry

### Display

- Isocurves — **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object
- Plan visibility: hidden, projection, projection with what is overhead — **done** (`plan_visibility.rs`). Starts as projection (tried). Description 31
- Plan cut elevation: at the cut of the level, at the middle of the door, or a height — **done** (`plan_cuts.rs`). Not in description

### Geometry

- Volume and area, shown — **done**: area always, volume when the wall has a stored total thickness; none for a free-standing opening (`9eb8c0a1`, `62571edf`). Not in description
- Profile: sizes of the style, or "Other" — **done** in the Size option and the panel: a named size list in the document, with Other for typed sizes; the list is shared, not per style (`abb107d0`, `d34e00f1`)
- Cut depth: automatic, none or a depth — **missing**: ours is saved and does nothing (`docs/architecture.md`, "A door has no cut depth"). OPO can do it. Tried: none makes no hole; 100 cuts 100 mm deep, in the middle of the door; automatic cuts all

### Location

- Position: a button to pick another point — **done**: it runs Move with the opening picked, so a point on its wall or another wall puts it there (`38cd14f2`)
- Alignment: interior, center, exterior — **done**
- Alignment offset — **done**
- Horizontal alignment: left, center, right — **done**
- Vertical alignment: bottom, top — **done**
- Elevation after placing: the world height — **differs**: ours stays the height above the base of the wall

### Opening

- Opening side — **done**
- Hinge at the start or end — extra in Curva Lite, as the help has only the side
- Maximum aperture, 0 to 100% — **done**
- Aperture, 0 to 100% — **done** in plan; see "In plans" for 3D

### Other pages

- Link to levels — **done** (`FollowLevelTests.ADoorThatIsTooHighIsHandledAsByHand`)
- Link to guides — **differs**: switched on the other way round (`Let go from guides`)
- Own parameters, IFC tag — **partly** (own parameters: `field_kinds.rs`; IFC tag still missing) (`docs/behaviour/32-own-fields.md`, `33-export.md`)

## Style settings

There is no window for door styles at all. Description 01 puts them off; no description lists the parts below, so all are not in description.

### The window

- List of styles; new, duplicate, rename, delete — **done** in code (`hole_styles.rs`, `DoorStyles`); not tried by hand
- New asks in steps for the parts and sizes — **missing**
- New from a Grasshopper definition — **missing**. Not in description
- Parts are added and deleted in a tree with a right-click menu or buttons — **missing**
- Preview in plan and 3D, where a part can be clicked — **missing**
- Open it from an object: command, right-click menu, or a double click with Alt, Shift or Ctrl — **missing**: there is nothing to open (`PropertiesTests.AKindWithoutStylesSaysSo`)
- Attributes: layer, visible or not, material, color, linetype, print color and width, section style; for the style and each part; by object, parent or layer — **missing**. Not in description
- Own parameters — **missing**. Not in description
- Delete only when unused, and never the last one — **done** (`hole_styles.rs a_style_in_use_and_the_first_style_cannot_be_deleted`)

### The style

- Kind of opening: swing or sliding — **waits on Curva wiring** (library 147 is bundled: door-double-swing-0.5.1, door-sliding-0.3.0, glass and muntins in door-single-swing-0.11.1)
- Sliding leaves in one line — **waits on Curva wiring** (library 147 is bundled: door-double-swing-0.5.1, door-sliding-0.3.0, glass and muntins in door-single-swing-0.11.1)
- Shape of the hole: rectangle, circle, quarter arc, pointed arch, round arch (the five that were seen) — **waits on OPO** (library 151)
- Shape from a curve of one's own — **waits on OPO** (library 151) for doors; openings: see `04-openings.md`
- Place of the leaves in the frame: interior, center, exterior — **missing**. Tried: starts at interior
- List of named sizes: add, delete, rename, edit — **done** (`hole_styles.rs a_door_style_changes_the_sizes_of_the_doors_that_use_it`). Tried: changing a size changes the doors that use it, and deleting one leaves them with `Other` and the same numbers. Description 29
- Which objects it goes into: walls, curtain walls, slabs, roofs — **missing**. Walls and curtain walls start on, the others off (tried). Description 29
- Made from blocks: a 2D block for plans, a 3D block for the model, or one of the two — **done** (`DoorBlockTests`, Rust `door_blocks.rs`); the block does not stretch, as the description says; the plan block in a drawing: **not tested** for doors

### Frame

- Width and depth — **done**: the style has width and depth, starting 50 x 100 mm (`starting_styles.rs`)
- Depth follows the wall; 200 mm when standing free — **missing**
- Delete the frame — **missing**

### Stop

- Width and depth; add or delete — **missing**

### Leaves

- One or more leaves — **waits on Curva wiring** (library 147 is bundled: door-double-swing-0.5.1, door-sliding-0.3.0, glass and muntins in door-single-swing-0.11.1): always one
- Turn the opening side of one leaf around — **missing**
- Fixed leaf, which does not open — **waits on OPO** (library 151)
- Width: automatic, a percentage, or a fixed width — **missing**
- Thickness — **missing**

### Handle

- One on each side of a leaf, or on one side; lever, knob or embedded — **done** (`starting_styles.rs a_door_starts_with_one_lever_and_a_plate_on_the_interior_side`). The interior side is the one the closed leaf is on
- Plate behind it: rectangle or square, upright or level — **done** (same test). Circle — **missing**: it needs curves
- Height: from the floor — **done**. From the top, middle or bottom, with an offset — **waits on OPO**: the newest door (0.11.1) has `handle_height` only, with no reference to top, middle or bottom; handles do show in the door solids
- Across: from the frame edge — **done** (`starting_styles.rs the_edge_offset_moves_the_handle_and_one_that_opo_cannot_make_is_still_kept`); OPO takes 40 mm at least, so a smaller distance moves the handle by hand. From the middle — **missing**
- Stop depth, from 10 to 60 mm — **done** (`starting_styles.rs a_stop_depth_is_kept_in_the_style_and_one_that_is_too_deep_is_refused`)

### Glass

- A glass in a leaf (a new leaf has none) — **waits on Curva wiring** (library 147 is bundled: door-double-swing-0.5.1, door-sliding-0.3.0, glass and muntins in door-single-swing-0.11.1)
- Frame around the glass, with a width; can be left out — **waits on Curva wiring** (library 147 is bundled: door-double-swing-0.5.1, door-sliding-0.3.0, glass and muntins in door-single-swing-0.11.1)
- Muntins: how many, and their width — **waits on Curva wiring** (library 147 is bundled: door-double-swing-0.5.1, door-sliding-0.3.0, glass and muntins in door-single-swing-0.11.1)

## Control points and arrows

- Opening side: drag it across the wall — **done** (`ChangingTests.DraggingTheOpeningSideAcrossTheWallTurnsTheDoorRound`, `DoorSideTests.DraggingTheOpeningSideMovesTheLeafAcross`)
- Left, center and right of the base — **done** (`DoorSideTests.ADoorIsDraggedByEachPointOfItsBase`)
- Drag the door itself along its wall or to another — **done** (`ChangingTests.DraggingADoorSlidesItOrPutsItInAnotherWall`)

## Edits and other commands

- Moved away from its wall it comes loose; moved near one it goes in — **done** (`ChangingTests.MovingADoor`, `BringingAFreeDoorToAWallPutsItIn`)
- A free door can be turned any way in 3D — **differs**: ours stays upright. From the help, not tried
- Copy, mirror, scale, delete, explode — **done** (`ChangingTests.CopyingADoorAlongItsWallCutsAnotherOpening`, `DoorSideTests.AMirroredDoorIsItsMirrorImage`, `ChangingTests.ScalingADoorChangesItsWidthAndHeight`)
- Flip — **done** (core `edit_tools.rs`). Tried: the door turns half around in its place and its settings stay the same
- Opening array — **done** (`HoleStyleTests.OpeningArrayCopiesAlongTheWallInOneUndoStep`)
- Add, subtract and extract solids; interferences — **missing**
- Select all doors, same style — **done** (`SelectionTests.SelDoorsSelectsOnlyDoors`)

## With other objects

- The hole in a wall, also through layers — **done** (`SolidTests`, `styles.rs a_door_interrupts_no_lines_and_an_opening_to_the_top_does`)
- The hole in a curtain wall — **missing**
- The hole in a slab or roof — **missing**
- Layers of the wall that wrap around the hole — **differs** (`wraps.rs a_layer_that_wraps_at_openings_lines_the_hole`): only for a hole with straight sides; others are cut as before.
- In a curved wall: see `01-walls.md`

## In plans, sections and drawings

- Swing in plan with a line and an arc for the maximum aperture — **done** (`DoorSideTests.ANewDoorShowsHowFarItCanOpen`, `AFloorPlanShowsTheSwingOnTheChosenSide`, `APlanDrawingShowsWhichWayEachDoorOpens`)
- Leaf in plan at its aperture — **differs**: the plan shows the closed leaf, and the swing up to the maximum aperture (`docs/architecture.md`)
- Leaf open in 3D at its aperture — **missing**: the leaf is always closed. OPO can do it
- Leaf in a section on the right side — **done** (`DoorSideTests.ASectionShowsTheLeafOnTheSideItOpensTo`)
- Elevation drawing with sizes — **done** (`OpeningElevation`; `OpeningElevationTests.ItShowsTheSizesAndHowItOpens`)

## Missing, in order of importance for an architect

1. Door styles: more than one, with a window to edit them.
2. Double doors (library 147), side lights and fixed leaves (library 151).
3. Sliding doors (library 147).
4. Named sizes in the style, and the list in the panel.
5. Frame that follows the wall, stop, leaf thickness.
6. Glass with muntins, and handles.
7. An open leaf in 3D.
8. Doors in curtain walls.
9. Plan cut elevation and plan visibility. Done.
10. Doors from curves and in other shapes. Doors from blocks are done.
11. Cut depth that works.

## Gap check (check/openings-gaps, top d24d4ad59)

Still missing, small first:
- **Right-click Properties:** the right-click menu has no Properties entry for a door (`selection_menu.rs`). The same gap is on stairs and railings, so it is one change. Small to medium.
- **Position button:** no button found in the code on this top. The row above says done (`38cd14f2`), which is on another branch. To check.
- **Volume and area:** `properties.rs` reads a body's volume or area. Whether a door shows it is not checked. To check.
- **Curves on a slab or roof:** FromCurves works in a wall only. Medium.

Waits on OPO: the cut depth choice (None and a depth), the shapes other than rectangles, the aperture of the open leaf in 3D, and the round plate.

Style panel (Lourenço chooses): the list of door styles and its window, the parts of a style, attributes, the list of named sizes per style, and the place of the leaves in the frame.
