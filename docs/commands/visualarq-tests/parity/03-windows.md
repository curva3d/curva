# Parity: windows

Checked on 15 December 2026 against VisualARQ's public help, descriptions 01, 11, 20, 22 and 24, and the code and tests of
Curva Lite. Not tried by hand. The help says windows behave like doors, so much here is as in `02-doors.md`.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO**, **unsure** (why).
"Not in description" means `docs/behaviour` leaves it out. "Tried" means tried in VisualARQ 3.2 on 15 December 2026, by script
in a new file with its first styles. "Needs the mouse" means it could not be tried by script.

## Commands and buttons

| VisualARQ | Curva Lite | Curva | Status |
|---|---|---|---|
| Window | `Window`, `WindowTests.AWindowSnapsIntoAWallAndCutsItsHole` | **main**: Window command | **done** |
| Window styles | `WindowStyles`, `WindowStyleTests.EveryValueOfAStyleCanBeChangedInItsWindow` | **waiting for styles**: no window style objects on main | **done** |
| Opening array, for windows too | `OpeningArray`, see `04-openings.md` | **untested branch**: openings-options-main OpeningArray along the wall | **done** |
| Toolbar button and menu entries | those for both commands, `ToolbarTests.AButtonMakesItsObjectFromPoints` | **main**: Window and Door buttons and menu entries | **done** |

## Ways of making it

### 1. By clicking (how the command starts)

1. The insert dialog opens. Choose the style and the options, with the elevation of the window.
2. Click the place. Near the path of a wall or curtain wall, the window snaps into it.
3. Click a second point. Away from a wall it gives the direction of the width, as tried with doors. It is asked for in a wall too.
4. Click the side it opens to. The help says this step is left out when inserting "with the offset option"; no such option was seen (tried).
5. Go on with the next window. Enter or Esc ends.

- In a wall — **done** (`WindowTests.AWindowSnapsIntoAWallAndCutsItsHole`, `TheSecondClickSetsTheSideItOpensTo`)
- Standing free — **done** (`WindowTests.AwayFromWallsItStandsFreeAndCutsNothing`)
- Preview with the hole — **done** (`WindowTests.ThePreviewShowsTheWindowAndItsHole`)
- The second point for a window in a wall — **differs**: ours does not ask for it
- In a curtain wall — **missing**. Curtain walls exist now (#1530), so this is later work, not impossible
- In a slab — **missing**. Works from a level curve once the style goes into slabs, which is off at first (tried). Description 29
- In a roof, as a roof window — **missing**, there are no roofs. Listed under "Later"

### 2. From curves

1. Start `Window`. Choose the style and the options.
2. Choose `FromCurves` on the command line. It has no button of its own.
3. Select one or more curves: closed and upright. Enter.
4. Each curve gives a window with that shape, at the place of the curve.
5. It goes into a wall, curtain wall, slab or roof that is close enough, and turns to fit.

- Steps 1 to 4 for upright and level closed curves with straight sides — **done**: `an_upright_curve_in_a_wall_gives_a_window_with_its_shape_and_its_hole`, `a_level_curve_gives_a_free_window_that_cuts_nothing`, `a_curve_that_cannot_be_a_window_is_refused`

## Command-line options and starting values

| Setting | Starting value in VisualARQ | Curva Lite | Curva | Status |
|---|---|---|---|---|
| `FromCurves` | off | none | **done**: Window has FromCurves (`window.rs`) | **done** |
| Offset | no such option (tried) | none | **missing**: no Offset option; VisualARQ has none either | **done**: nothing to make |
| Style | its template decides | one leaf with hinges at the side | **waiting for styles**: Panels, Opens, Hinge options exist; no style objects | **differs**: own styles, which the plan wants |
| Size | the first size of the style, 900 x 1000 mm (tried) | 900 x 1000 mm. An emptied box gives the size of the style, 1200 x 1350 mm from OPO | **main**: Width and Height; default 1200 x 1350 kept | **done** (`GoingOnTests.NewObjectsStartWithTheseSizes`, `model.rs starting_values_match_the_description`) |
| Cut depth | Auto; also None or a depth (tried) | auto, None or a depth | **waiting for OPO**: depth comes from the OPO window object, no option | **done** |
| Alignment | Center (tried) | Centre | **to check**: alignment not confirmed in code | **done** |
| Alignment offset | 0 (tried) | 0 | **to check**: alignment offset not confirmed in code | **done** |
| Horizontal alignment | Center (tried) | Centre | Left, Centre and Right, the point at the left edge, centre or right edge; the command option `Horizontal`, tested | **done** |
| Vertical alignment | Bottom (tried) | Bottom | **to check**: vertical alignment not confirmed in code | **done** |
| Elevation | 1000 mm, from the base of the wall (tried) | 1000 mm | **main**: Sill option is the height; default 900 kept | **done** (`WindowTests.TheFirstOneStartsAtOneMetreAndTheNextKeepsTheTypedElevation`, `GoingOnTests.NewObjectsStartWithTheseSizes`) |
| Maximum aperture | 50% (tried) | no setting | **waiting for OPO**: opening limit needs OPO window rule sets | **missing** |
| Aperture | 0% (tried) | no setting | **waiting for OPO**: opening needs OPO window rule sets | **missing** |
| Plan cut elevation | By level; also at the middle (tried) | none | **to check**: plan cut for windows not confirmed in code | **done** (`plan_cuts.rs`) |
| Isocurves, plan visibility | not in the insert panel (tried) | none | **waiting for styles**: isocurves are a style attribute | isocurves **done** as an attribute of the style (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`); plan visibility: see its own lines |
| Last used values come back for the next command | yes | yes, until the file closes | **to check**: remembered values not confirmed in code | **done** (`InsertWindowTests.TheValuesStayForTheNextObjectOfThatKind`) |

## The insert dialog

- Opens with the command and closes with it — **done** (`WindowTests.ItWorksWithThePanelOpen`)
- Dockable, with groups that fold — **done** (`InsertWindowTests.ThePanelTakesTheSettingsWhenItIsOpen`, `TheSettingsAreInFourGroupsInTheSameOrder`)
- Preview of the style in plan and 3D — **done** (`InsertWindowTests.EveryKindHasAPictureThatLeavesTheModelAlone`)
- Profile: a list of the sizes of the style, with "Other" to type a size — **done** as a document list (`abb107d0`, `d34e00f1`)

## Settings in the properties panel

Tests: `WindowTests.ThePanelChangesWindows`.

### General

- Type, shown — **differs**: the title of the page says it
- Name, description, tag — **done**
- Style — **done**

### Display

- Isocurves — **done** as an attribute of the style, in its group Display: off as it starts, or on with a density from 0 (`AttributeTests.IsocurvesAreOffAsTheyStartAndAStyleCanTurnThemOnWithADensity`, `attributes.rs`). Not one for each object
- Plan visibility: hidden, projection, projection with what is overhead — **done** (`plan_visibility.rs`). Starts as projection (tried). Description 31
- Plan cut elevation: at the cut of the level, at the middle of the window, or a height. With it a high window shows in plan — **done** (`plan_cuts.rs`). Not in description

### Geometry

- Volume and area, shown — **done**: area always, volume when the wall has a stored total thickness; none for a free-standing opening (`9eb8c0a1`, `62571edf`). Not in description
- Profile: sizes of the style, or "Other" — **done** in the Size option and the panel: a named size list in the document, with Other for typed sizes; the list is shared, not per style (`abb107d0`, `d34e00f1`)
- Cut depth: a depth and "None" — **done**: `a_window_can_be_cut_only_part_of_the_way_into_its_wall`, `a_cut_depth_of_none_leaves_the_wall_whole_behind_the_window`, `ACutDepthOfNoneLeavesTheWallWholeBehindTheWindow`

### Location

- Position: a button to pick another point — **done**: it runs Move with the opening picked, so a point on its wall or another wall puts it there (`38cd14f2`)
- Alignment: interior, center, exterior — **done** (`windows.rs the_frame_goes_where_the_alignment_says`)
- Alignment offset — **done**
- Horizontal alignment — **done**
- Vertical alignment — **done**
- Elevation after placing: the world height — **differs**: ours stays the height above the base of the wall

### Opening

- Opening side — **done** (`DoorSideTests`, `windows.rs a_leaf_opens_to_the_side_the_user_chose_with_its_hinges_where_they_are`)
- Maximum aperture — **waits on OPO** (library 133: no value for it in window-casement; request text in target\opo-request-doors.md)
- Aperture — **waits on OPO** (library 133): no leaf that is open in 3D. In plan it could be there without it

### Other pages

- Link to levels — **done** (`WindowSharingTests.AWindowGoesAlongWithItsLevel`)
- Link to guides — **differs**: switched on the other way round (`Let go from guides`)
- Own parameters, IFC tag — **partly** (own parameters: `field_kinds.rs`; IFC tag still missing) (`docs/behaviour/32-own-fields.md`, `33-export.md`)

## Style settings

Window `WindowStyles`. Tests: `WindowStyleTests`.

### The window

- List of styles; new, duplicate, rename, delete — **done** (`WindowStyleTests.AStyleInUseCannotBeDeletedAndANewNameGoesToItsWindows`)
- New asks in steps for the parts and sizes — **missing**
- New from a Grasshopper definition — **missing**. Not in description
- Parts are added and deleted in a tree with a right-click menu or buttons — **missing**
- Preview in plan and 3D, where a part can be clicked — **missing**
- Open it from an object — **differs**: the command and a double click with Alt, Shift or Ctrl do it (`PropertiesTests.Styled`). The right-click menu does not
- Attributes: layer, visible or not, material, color, linetype, print color and width, section style; for the style and each part; by object, parent or layer — **missing**. Not in description
- Own parameters — **missing**. Not in description

### The style

- Opens at the side — **done**: each leaf, with its hinges at the start or end (`WindowViewTests.EachWayOfOpeningShowsInAPlanDrawing`)
- Sliding sideways — **done**: `leaves_can_slide_or_hang_at_the_top_or_the_bottom`, `WindowKindTests`
- Sliding leaves in one line — **waits on Curva wiring** (window-sliding-0.2.1 is bundled; library issue 158)
- Hung: sliding up and down — **waits on Curva wiring** (library 148: window-hung-0.2.1 is bundled)
- Awning: hinges level, opening from the bottom up — **done**: `an_awning_and_a_hopper_are_hinged_at_opposite_edges`
- Hopper: hinges level, opening from the top down — **done**: the leaf "Hopper" (the old "Tilts"), same test
- Shape: any outline with straight sides — **done**: `a_style_with_a_shape_gives_every_window_of_it_that_shape_at_its_own_size`. Circle, arcs and arches — **waits on OPO** (library 153)
- Shape from a curve of one's own, with straight sides — **done**: `an_upright_curve_in_a_wall_gives_a_window_with_its_shape_and_its_hole`. Curves with arcs — **waits on OPO**
- Place of the leaves in the frame: interior, center, exterior — **missing**. Tried: starts at interior. Not in description
- List of named sizes: add, delete, rename, edit — **missing**: ours has one width and height for each style. Tried as for doors. Description 29
- Which objects it goes into: walls, curtain walls, slabs, roofs — **missing**. Walls and curtain walls start on, the others off (tried). Description 29
- Made from blocks: a 2D block for plans, a 3D block for the model, or one of the two — **missing**. Listed under "Later"

### Frame

- Width and depth — **done**
- Depth follows the wall; 200 mm when standing free — **missing**. Not in description
- Material — **done**: extra, as VisualARQ has it among the attributes

### Stop

- Width and depth; add or delete — **waits on OPO** (library 151). Not in description

### Leaves

- One or more — **waits on OPO** (library 151): at most three
- Fixed leaf — **done**
- Turn the opening side of one leaf around — **missing**. Not in description
- Width of a leaf: automatic, a percentage, or fixed — **waits on OPO** (library 151): ours are always equal. Not in description
- Thickness — **done**: "Sash depth"
- Width of the edge of the leaf — **done**: "Sash width". VisualARQ has it as the frame of the glass

### Handle

- A simple handle with its height — **done**: `handles_come_when_the_style_has_one_and_sit_at_their_height`
- Lever, knob or set into the leaf; square or rectangular plate, upright or level — **done**: `a_knob_an_embedded_grip_and_a_plate_are_handles_too`, `EveryKindOfHandleIsMade`. Round plate, own side, across and offsets — **missing**

### Glass

- A glass in each leaf — **done**
- Leave out the glass or its frame — **missing**. Not in description
- Muntins: how many each way, and their width — **done** (`windows.rs glazing_bars_are_where_the_glass_is`)

### Sill

- Inside and outside, each on or off — **done** (`windows.rs sills_can_be_left_out`)
- Starting size — **differs**: ours stays as it is. VisualARQ 3.2, tried once: the lowest 50 mm of the opening, and 1100 mm wide for a window of 1000 mm
- Depth, inside and outside apart — **waits on OPO** (library 151): ours has one value for both
- Thickness — **waits on OPO** (library 151)
- Extension past the sides, inside and outside apart — **waits on OPO** (library 151): OPO's are 10 and 20 mm. Not in description
- Sill cut out of the wall — **waits on OPO** (library 137): it lies in the wall (`docs/architecture.md`)

## Control points and arrows

- Opening side — **done** (`WindowTests.ItHasTheControlPointsOfItsBaseAndItsOpeningSide`)
- Left, center and right of the base — **done** (same)
- Drag the window itself along its wall or to another — **done** (`WindowTests.EverythingInTheTableOfDoorsIsTrueForWindows`)

## Edits and other commands

- Everything doors do: move, copy, mirror, scale, delete, explode — **done** (`WindowTests.EverythingInTheTableOfDoorsIsTrueForWindows`, `AMirroredWindowIsItsMirrorImage`)
- A free window can be turned any way in 3D — **differs**: ours stays upright
- Flip — **done** (core `edit_tools.rs`)
- Opening array — **done** (`HoleStyleTests.OpeningArrayCopiesAlongTheWallInOneUndoStep`)
- Add, subtract and extract solids; interferences — **missing**
- Select all windows, same style — **done** (`SelectionTests.SelWindowsSelectsOnlyWindows`)

## With other objects

- The hole in a wall — **done**
- The hole in a curtain wall, slab or roof — **missing**
- Layers of the wall that wrap around the hole — **differs** (`wraps.rs a_layer_that_wraps_at_openings_lines_the_hole`): only for a hole with straight sides; others are cut as before.

## In plans, sections and drawings

- Frame, glass, sills and swing in a plan drawing — **done** (`WindowViewTests.APlanDrawingShowsTheFrameTheGlassTheSillsAndTheWayItOpens`)
- Cut in a floor plan with the swing — **done** (`WindowViewTests.AFloorPlanCutsItAndShowsTheSwing`)
- Swing at its maximum aperture — **waits on OPO** (library 133). Ours has one swing, as nine straight lines (library 137)
- A window above the cut, dashed or cut at its own height — **missing**: the wall shows whole there (`WindowViewTests.AWindowBelowTheCutLeavesTheWallWhole`)
- Section and section drawing — **done** (`WindowViewTests.ASectionDrawingShowsTheFrameTheLeafAndTheGlass`)
- Elevation drawing with sizes — **done** (`OpeningElevationTests.ItShowsTheSizesAndHowItOpens`)

## Missing, in order of importance for an architect

1. Sliding and awning windows, then hung ones (library 148).
2. Plan cut elevation and plan visibility, so that high windows show in plan. Done.
3. Named sizes in one style, and the list in the panel.
4. Leaves of unequal width, and more than three (library 151).
5. Windows in curtain walls and roofs.
6. Sill sizes: thickness, extension, inside and outside apart (library 151).
7. Other shapes (library 153), and windows from curves.
8. Frame that follows the wall, and the stop.
9. Handles, and open leaves in 3D (library 133).
10. Styles from blocks.

## Gap check (check/openings-gaps, top d24d4ad59)

Still missing, small first:
- **Right-click Properties:** no Properties entry in the right-click menu for a window (`selection_menu.rs`). Shared with doors, openings, stairs and railings. Small to medium.
- **Round plate:** needs curves in OPO. Waits on OPO.
- **Window above the cut, dashed:** the wall shows whole there (`WindowViewTests`). Plan work, medium.
- **Starting size:** VisualARQ starts a window at 1100 mm for 1000 mm; a choice, not a fix. Left for Lourenço.

Waits on OPO: maximum aperture and aperture (the window rule sets), the offset of the handle from the middle of the frame, and the depth that follows the wall.

Style panel (Lourenço chooses): the style list, parts and attributes, the named sizes, own parameters, and the place of the leaves in the frame.
