# Parity: toolbars and menu

Checked on 15 December 2026 against VisualARQ's public help and the code of Curva Lite, as of commit 72ab98f. Not tried by hand.
Read it next to `docs/behaviour/25-toolbar-and-menu.md`.

Statuses: **done** (with command and test), **differs** (how), **missing**, **waits on OPO**, **unsure**.
"Tried" means tried in VisualARQ 3.2 on 15 December 2026. "Needs the mouse" means it could not be tried by script.

Curva Lite has a toolbar and a menu, but no entries in the right-click menu: RhinoCommon has no way for a plug-in to add to the right-click menu of an object or to the menu of a viewport title. In the tables a row is done when
everything it names has a button or an entry. It differs when only a part has. The tests for all rows are
`ToolbarTests.EveryButtonAndMenuEntryRunsACommandOfCurvaLite` and
`ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot`.
The column "What it can run today" says what is behind it:

- a command: the button starts it;
- `Wall`, option `FromCurves`: the button starts the command in that way at once;
- nothing yet: there is no button until the command exists (roofs and the spiral stair).

## How the toolbars work

- Rhino toolbars that can be moved, docked and changed: **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests.RhinoLoadsTheFileByItself`)
- They appear by themselves after installing, and can be opened again from Rhino's own list of toolbars: **done** (same test). Not tried after a real install
- One group with four tabs (objects, edit, documentation, tools), plus the small toolbars as loose ones: **differs**: three tabs, as there are no edit tools yet
- A left click and often a second command on the right click: **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests.TheRightClickIsForStylesAndTheTooltipNamesBothClicks`)
- A tooltip that names both: **done** (same test)
- A triangle on a button with a row, opened by holding the left button down: **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests.EveryRowStartsWithTheButtonThatOpensIt`)
- Own icons for each button: **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests.TheIconsCanBeToldApartInLightAndDark`)

## Tab 1: objects

| Button: left / right | What it can run today | Status |
|---|---|---|
| Wall / wall styles | `Wall` / `WallStyles` | **done** |
| Curtain wall / styles | `CurtainWall` / `CurtainWallStyles` | **done** |
| Beam / styles | `Beam` / `BeamStyles` | **done** |
| Column / styles | `Column` / `ColumnStyles` | **done** |
| Door / styles | `Door` / `DoorStyles` | **done** |
| Window / styles | `Window` / `WindowStyles` | **done** |
| Opening / styles | `Opening` / `OpeningStyles` | **done** |
| Stair / styles | `Stair` / `StairStyles` | **done** |
| Railing / styles | `Railing` / `RailingStyles` | **done** |
| Slab / styles | `FloorSlab` / `SlabStyles` | **done** |
| Roof / styles | nothing yet | **missing** |
| Furniture / styles | `Furniture` / `FurnitureStyles` | **done** |
| Element / styles | `Element` / `ElementStyles` | **done** |

### Row of the wall button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Wall / wall styles | `Wall` / `WallStyles` | **done** |
| From curves / set path | `Wall`, option `FromCurves` / `WallSetPath` | **done** |
| Turn around | `FlipDirection` | **done** |
| Extend / unextend | `WallExtend`, `WallUnextend` | **done** |
| From solid / set custom solid | `WallFromSolid` / `WallSetCustomSolid` | **done** |

### Row of the curtain wall button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Curtain wall / styles | `CurtainWall` / `CurtainWallStyles` | **done** |
| From curves | `CurtainWall`, option `FromCurves` | **done** |
| From surfaces | `CurtainWall`, option `FromSurfaces` | **done** |
| Extend / unextend | `CurtainWallExtend`, `CurtainWallUnextend` (and for columns and curtain walls) | **done** |

### Row of the beam button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Beam / styles | `Beam` / `BeamStyles` | **done** |
| From curves | `Beam`, option `FromCurves` | **done** |

### Row of the column button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Column / styles | `Column` / `ColumnStyles` | **done** |
| Extend / unextend | `ColumnExtend`, `ColumnUnextend` | **done** |

### Row of the stair button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Stair / styles | `Stair` / `StairStyles` | **done** |
| Spiral stair | nothing yet: `Stair` has no such option, and the engine has no spiral stair. A request for OPO | **missing** |
| Outline of the free height | `StairClearanceContour` | **done** |

### Row of the railing button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Railing / styles | `Railing` / `RailingStyles` | **done** |
| From curves | `Railing`, option `FromCurves` | **done** |

### Row of the slab button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Slab / styles | `FloorSlab` / `SlabStyles` | **done** |
| From curves | `FloorSlab`, option `FromCurves` | **done** |
| From surface | `FloorSlab`, option `FromSurface` | **done** |
| Add boundary | `SlabAdd` | **done** |
| Subtract boundary | `SlabSubtract` | **done** |
| Subtract stair clearance | `SlabSubtractStair` | **done** |

### Row of the roof button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Roof / styles | nothing yet | **missing** |
| From curve | nothing yet | **missing** |
| From surface | nothing yet | **missing** |
| Add boundary | nothing yet | **missing** |
| Subtract boundary | nothing yet | **missing** |
| Explode into slabs | nothing yet | **missing** |
| Change slope angle | nothing yet | **missing** |

## Tab 2: edit tools

| Button | What it can run today | Status |
|---|---|---|
| Add solids | `AddSolids` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests`) |
| Subtract solids | `SubtractSolids` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests`) |
| Extract solids | `ExtractSolids` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests`) |
| Add interferences | `AddInterferences` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests`) |
| Remove interferences | `RemoveInterferences` | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`ToolbarTests`) |
| Flip direction | `FlipDirection` | **done** |
| Split objects | `SplitObjects` | **done** |
| Fillet objects | `FilletObjects` | **differs** |

## Tab 3: documentation

| Button: left / right | What it can run today | Status |
|---|---|---|
| Annotation / styles | `Annotation` / `AnnotationStyles` | **done** |
| Space / styles | `Space` / `SpaceStyles` | **done** |
| Tag / styles | `Tag` / `TagStyles` | **done** |
| Section / styles | `SectionLine` / `SectionStyles` | **done** |
| Guide / styles | `Guide` / `GuideStyles` | **done** |
| Opening elevation / styles | `OpeningElevation` / `OpeningElevationStyles` | **done** |
| Plan view / styles | `PlanDrawing` / `PlanViewStyles` | **done** |
| Section view / styles | `SectionDrawing` / `SectionViewStyles` | **done** |
| Level manager | `Levels` | **done** |
| Section manager | `Sections` | **done** |
| Table report / table styles | `Tables` / `TableStyles` | **done** |

### Row of the space button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Space / styles | `Space` / `SpaceStyles` | **done** |
| From curves | `Space`, option `FromCurves` | **done** |
| From surface | `Space`, option `FromSurfaces` | **done** |
| Element that closes off rooms: set | `SpatialElementSet` | **done** |
| Element that closes off rooms: unset | `SpatialElementUnset` | **done** |

### Row of the guide button

| Button: left / right | What it can run today | Status |
|---|---|---|
| Guide / styles | `Guide` / `GuideStyles` | **done** |
| Guide grid | `GuideGrid` | **done** |
| From curves | `Guide`, option `FromCurves` | **done** |

## Tab 4: tools

| Button: left / right | What it can run today | Status |
|---|---|---|
| Update selected objects | `Update`, and a row with `UpdateDrawings`, `UpdateSpaces` and `UpdateTables` | **done** |
| Opening array | `OpeningArray`, `HoleStyleTests` | **done** |
| Profile from curve / profile manager | `ProfileFromCurve`, `Profiles` | **done** |
| Object properties / style properties | `ObjectProperties` / `StyleProperties` | **done** |
| Document parameters | `Fields` (the fields of the file, described in 32) | **done** |
| Clashes panel / clash tests | `Clashes` / `ClashTests` | **done** |
| Export to DWG | `ExportToDwg` | **done** |
| Select all objects (opens the row of select buttons) | `SelCurvaLite`, row `select` | **done** |

### Row of the select button

Each has a command of its name, `Sel...`, and a button in the row `select` (`ToolbarTests`). Described in `docs/behaviour/24-small-tools.md`.

- Everything of the plug-in: **done**
- Walls: **done**
- Curtain walls: **done**
- Beams: **done**
- Columns: **done**
- Doors: **done**
- Windows: **done**
- Stairs: **done**
- Railings: **done**
- Slabs: **done**
- Roofs: **missing**: there are no roofs, so no command and no button
- Furniture: **done**
- Elements: **done**
- Spaces: **done**
- Tables: **done**
- Tags: **done**
- Opening elevations: **done**
- Sections: **done**
- Plan drawings: **done**
- Section drawings: **done**
- Annotations: **done**
- Guides: **done**
- Same kind: **done**
- Same style: **done**

VisualARQ's list has no button for openings, but it has the command (tried). Ours can have one.

## Menu bar

One menu with a group for each kind. What the help names in each group, in its order:

| Group | Entries | What it can run today | Status |
|---|---|---|---|
| Wall | Wall; From curves; Set path; Extend; Unextend; From solid; Set custom solid; Wall styles | all of them | **done** |
| Curtain wall | Curtain wall; From curves; From surfaces; Extend; Unextend; Styles | `CurtainWall`, its `FromCurves`, `CurtainWallStyles` | **differs** |
| Beam | Beam; From curves; Styles | all three | **done** |
| Column | Column; Extend; Unextend; Styles | all four | **done** |
| Door | Door; Styles | both | **done** |
| Window | Window; Styles | both | **done** |
| Opening | Opening; Opening array; Styles | all three | **done** |
| Stair | Stair; Spiral stair; Clearance outline; Styles | all but the spiral stair, which `Stair` has no option for | **differs** |
| Railing | Railing; From curves; Styles | all three | **done** |
| Slab | Slab; From curve; From surface; Add boundary; Subtract boundary; Subtract stair clearance; Styles | all seven | **done** |
| Roof | From boundary; From curve; From surface; Add boundary; Subtract boundary; Explode to roof slabs; Change slope angle; Styles | nothing | **missing**: no roofs in the engine yet |
| Element | Element; Element styles; Furniture; Furniture styles. Furniture has no group of its own | all four, and ours has a group for furniture too | **done** |
| Edit tools | Add, subtract and extract solids; Add and remove interferences; Flip direction; Split; Fillet | the menus Edit tools and Solids | **done** |
| Annotation | Annotation; Styles | both | **done** |
| Space | Space; From curve; From planar surface; Element set; Element unset; Styles | all six | **done** |
| Tag | Tag; Styles | both | **done** |
| Section | Section; Styles | `SectionLine`, `SectionStyles`, and the jogs | **done** |
| Guide | Guide; From curves; Guide grid; Styles | all four | **done** |
| Opening elevation | Opening elevation; Styles | both | **done** |
| 2D views | Plan view; Plan view styles; Section view; Section view styles | all four | **done** |
| Table | Table; Table report; Export; Styles | `Table`, `Tables`, `TableExport`, `TableStyles` | **done** |
| Profile | From curve; Profile manager | `ProfileFromCurve`, `Profiles` | **done** |
| Properties | Object properties; Style properties; Document parameters | `ObjectProperties`, `StyleProperties`, `Fields` | **done** |
| Select | One entry for each kind; Same type; Same style | all, except roofs | **done** |
| Clashes | Clashes; Clash tests | both | **done** |
| Loose entries | Update; Export to DWG; IFC export options | all three | **done** |
| Help | Help pages; support; website; a window with version, licence and user | `CurvaLiteHelp` and `CurvaLiteAbout`; the website and support are named in the help page | **differs** |

Where `Levels` and `Sections` stand in this menu is not in the help. It names only Rhino's menu of panels and the menu of
a viewport title. Needs the mouse.

## Rhino's own menus

- Menu of panels: Levels, Sections and Tables are there because Curva Lite registers them as panels — **done** (`CurvaLitePlugIn.cs`; `Levels`, `Sections` and `Tables` open them). No test looks at the menu itself.
- Menu of a viewport title: Levels, Sections and the choice of a level as the view: **differs**: RhinoCommon has no way for a plug-in to add to it. The panels and `SetLevelView` do the same.

## Long right click on an object

VisualARQ adds one group with the name of the object to Rhino's menu.

RhinoCommon has no way for a plug-in to add to the right-click menu of an object, so each line below is **differs**: the same things are on the properties page (button More), in the menu bar and in the toolbar.

- The group itself, with the name of the kind: **differs**: the menu bar has one group for each kind
- Properties: **differs**: `ObjectProperties`, and a double click
- Style properties: **differs**: `StyleProperties`, and Alt, Shift or Ctrl with a double click
- Flip direction: **differs**: `FlipDirection`
- What belongs to the kind (the help shows a picture for walls only): **differs**: the rows of the toolbar
- Section line: add jog, remove jog, turn the viewing direction around: **differs**: `SectionAddJog`, `SectionRemoveJog` and `ReverseSection` are commands, buttons, menu entries and buttons in the Sections panel.
- Table: export: **differs**: `TableExport` is a command, a button and a menu entry.

## Keys and clicks

- Double click on an object opens its properties: **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PropertiesTests.ADoubleClickShowsTheProperties`)
- Alt, Shift or Ctrl with a double click opens the properties of its style: **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`PropertiesTests.Styled`)
- Typing: all commands share a prefix in VisualARQ, so typing it lists them all — **differs**: ours have plain names by the owner's decision 4 in `docs/plan.md`, and nothing lists them. The menu does that job.
- Enter ends a command, and options can be clicked or typed — **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) (`TypedOptionTests.SeveralOptionsWorkTogetherAndBetweenPoints`)

## What description 25 left out

All of it is built, except: roofs and the spiral stair (no engine for them), the menu of a viewport title and the right-click menu of objects (not possible in RhinoCommon).

## Missing, in order of importance for an architect

1. Roofs, with their row, group and selection button: they need the engine first.
2. The spiral stair.
3. A check by hand of the toolbar after a real install.
