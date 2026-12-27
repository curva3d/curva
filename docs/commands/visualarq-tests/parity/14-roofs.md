# Roofs: everything VisualARQ does

Curva column: main, styles, OPO, missing, partly or unsure is checked against our code. "—" means not checked yet, not that Curva lacks it.

Read from VisualARQ's public help on 15 December 2026 and compared with our code and tests. Only lines that say
"as tried" were tried by hand, in VisualARQ 3.2. Where the help gives no starting value, the line says "to try in VisualARQ".

Status: **done** (with the command and the test that shows it), **differs** (how), **missing**, **waits on OPO**,
**unsure** (why). "Not in description" means that `docs/behaviour` leaves it out too.

Our description: `docs/behaviour/14-roofs.md`. There is no code and no test for roofs yet. OPO makes only flat roofs; library issue 136 asks
for sloping ones. "Waits on OPO" below means that issue, unless the line says that it does not ask for it. "Missing" means work
of our own, which can only be tried out once OPO has the roof.

## Commands and buttons

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Command to make roofs, `vaRoof` | **waits on OPO** | main | `Roof` in the description |
| Button Roof on the Objects toolbar, left click | **missing** | missing |  |
| The same button, right click: Roof Styles | **missing** | missing |  |
| The same button, held down: opens the toolbar Roofs | **missing** | missing |  |
| Toolbar Roofs: Roof, From Curve, From Surface, Add Boundary, Subtract Boundary, Explode to slabs, Change Slope Angle | **missing** | partly: Roof, boundaries, explode, slope, edge, opening; From Curve and From Surface missing | One button for each way of making it |
| Menu Roof: From Boundary, From Curve, From Surface, Add Boundary, Subtract Boundary, Explode to Roof Slabs, Change Slope Angle, Roof Styles | **missing** | partly: as the toolbar; From Curve and From Surface missing |  |
| Command for roof styles, `vaRoofStyles` | **missing** | missing | `RoofStyles` in the description |

## Ways of making it

There are four types: shed (one slope), gable (two), hip (three or more) and composite (from a surface).

### 1. Between two corners

Steps in VisualARQ:

1. Start the command, from the button, the menu or by name. The insert panel opens.
2. Choose the type: shed, gable or hip. Choose style, slope angle and edge cut.
3. Click a corner. For a shed roof this is on the low side.
4. Click the opposite corner.
5. Click the next roof, or Enter or Esc to end.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Shed over a rectangle | **waits on OPO** | unsure |  |
| Gable over a rectangle | **waits on OPO** | main |  |
| Hip over a rectangle | **waits on OPO** | main |  |
| The first corner of a shed roof is on the low side | **waits on OPO** | unsure |  |
| Several roofs in one command | **missing** | missing |  |
| Live preview while drawing | **done** | main, and `roof.rs` `preview_too_slow`: the outline stands in when a build takes over 30 ms | The help does not name it, but our other objects have it |

### 2. From three points, for a turned rectangle

Steps in VisualARQ:

1. Start the command and set the options in the panel.
2. Choose `3Point` on the command line.
3. Click the start of one edge.
4. Click the end of that edge.
5. Click the width.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| The option `3Point` | **waits on OPO** | missing |  |
| A button for it | **unsure** | missing | The help names the option only |

### 3. From curves

Steps in VisualARQ:

1. Click the button From Curve, or the menu.
2. Set type, style, slope and edge cut in the panel.
3. Select one or more closed flat curves. Enter. Each becomes a roof.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| From closed curves with straight edges, any number of corners | **waits on OPO** | unsure |  |
| From closed curves with curved edges | **waits on OPO** | unsure | Issue 136, in its comment. In the description under Later |
| A type that does not fit the curve, such as a gable over an L shape | **unsure** | unsure | To try in VisualARQ |
| The curves stay in the model | **unsure** | unsure | To try in VisualARQ |

### 4. From surfaces

Steps in VisualARQ:

1. Click the button From Surface, or the menu.
2. Set the options in the panel.
3. Select one or more surfaces, of any shape. Enter.

The roof follows the surfaces. Its type is Composite, and it cannot become a shed, gable or hip roof afterwards.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A roof from surfaces of any shape | **waits on OPO** | missing | Issue 136, in its comment, for flat surfaces that slope. In the description under Later |
| Type Composite, which stays | **waits on OPO** | missing | The same |

## Command-line options and starting values

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Type | **waits on OPO** | partly: gable and hip; shed unsure | Choices: shed, gable, hip. Starting value in VisualARQ 3.2, as tried: hip |
| Style | **unsure** | unsure | Starting value: to try in VisualARQ |
| Slope angle, in degrees | **waits on OPO** | main | Starting value in VisualARQ 3.2, as tried: 32.66 |
| Edge cut | **waits on OPO** | partly: by edge | Choices: flat, plumb, square. Starting value in VisualARQ 3.2, as tried: that of the style, plumb |
| Alignment | **waits on OPO** | missing | Choices: top, centre, bottom. Starting value in VisualARQ 3.2, as tried: top |
| 3Point | **waits on OPO** | missing | Off until chosen |
| Level of the roof | **unsure** | unsure | Starting value: to try in VisualARQ |

## The insert dialog

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A panel with all settings opens when the command starts | **missing** | missing | Our other objects have one, with groups and picture |
| Type, style, slope angle and edge cut at hand | **waits on OPO** | missing |  |
| A picture of the chosen style, in plan and in 3D, which folds away | **missing** | missing | Not in description |
| The settings you used last are there the next time | **missing** | missing | Described in `docs/behaviour/25` |
| The panel can be docked, in groups that fold | **missing** | missing | Described in `docs/behaviour/25` |

## Settings in the properties panel

### General and display

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Name | **missing** | main |  |
| Description | **missing** | missing |  |
| Style, from the list of the file | **missing** | missing |  |
| Tag, the text that a tag shows | **missing** | missing |  |
| Isocurve density | **waits**: there are no roofs yet; the attribute exists for every style | missing | Not in description |
| Show isocurves, on or off | **waits**: there are no roofs yet; the attribute exists for every style | missing | Not in description |
| Plan visibility: hidden, projection, or projection with what is overhead | **missing** | missing | Ours follows one fixed rule for all objects. Starts as projection with overhead, as tried. `docs/behaviour/31` |

### Geometry

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Type, changed afterwards: shed, gable or hip | **waits on OPO** | unsure |  |
| Thickness, shown | **waits on OPO** | missing |  |
| Volume, shown | **waits on OPO** | partly: IFC export only |  |
| Area, shown | **waits on OPO** | partly: IFC export only |  |
| Area of each slope, shown | **waits on OPO** | partly: IFC export only |  |
| Slope: one for all | **waits on OPO** | main |  |
| Slope: one for each side | **waits on OPO** | main |  |
| Edge cut: flat, plumb or square, by object or by style | **waits on OPO** | partly: slope by edge; plumb and square missing |  |
| Height from the base to the ridge, shed and gable. The slopes follow | **waits on OPO** | main |  |
| Axis angle of the ridge in plan, gable | **waits on OPO** | partly: longer side, x or y; no angle |  |
| Top cut height, where a hip roof ends flat | **waits on OPO** | missing |  |
| Place of the ridge, gable | **waits on OPO** | partly: ridge choices; no control point | In VisualARQ by control point only |

### Location and constraints

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Alignment: the boundary at the top, centre or bottom of the roof | **waits on OPO** | main |  |
| Elevation or place above the level | **unsure** | main | The help does not list it for roofs. The description has it: to try in VisualARQ |
| Link to levels, on or off | **missing** | missing | As for slabs |
| Link to guides, on or off | **missing** | missing | As for slabs |

### Others

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Section attributes of one object: fill and outline where it is cut | **missing** | **missing**: fill only for clipping planes (properties.rs:92); section_of is file round-trip only | Not in description |
| Parameters: your own fields | **missing** | missing | Not in description |
| IFC export, as IfcRoof | **missing** | main | Curva Lite has no IFC export. `docs/behaviour/33` |

## Style settings

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A window with all roof styles: new, duplicate, rename, delete when nothing uses it | **missing** | **missing**: no RoofStyles command (architecture/mod.rs) | Our shared window can be used |
| A change to a style changes every roof that has it | **missing** | **missing**: no roof style (roofs.rs:76 takes type and slope only) |  |
| Slab style: the roof takes its layers and thicknesses from a slab style | **waits on OPO** | **missing**: no link from roofs to slab styles | Needs layers square to the slope |
| A button that opens the slab style to change it | **missing** | **missing**: no roof style, so no button (opo_properties.rs:155-157) | Not in description |
| Number of layers and their thickness, shown | **missing** | **missing**: no layer row among roof rows (opo_properties.rs:155-157) | Not in description |
| Edge cut: flat, plumb or square | **waits on OPO** | partly: slope by edge; plumb and square missing |  |
| Attributes by style and by layer: layer, visibility, material, colour, lines, section style | **missing** | **missing**: no roof style or per-layer roof attributes | Not in description |
| Style made from a Grasshopper definition, with its wizard | **missing** | **missing**: no roof style or Grasshopper path for roofs | Not in description |
| Parameters tab: your own fields, with values by style | **missing** | **missing**: no roof style and no roof parameters row | Not in description |
| A picture of the style | **missing** | **missing**: no roof style type in roofs.rs | Not in description |
| Ready styles in a new file | **unsure** | **unsure**: no roof style set found; DEFAULT_TYPE "Default" (roofs.rs:36) only | To try in VisualARQ. The description names none |

## Control points and arrows

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A point at each corner of the boundary. The slopes and the thickness stay | **waits on OPO** | **missing**: no roof control points; gumball.rs:440-442 skips OPO handles |  |
| Points for the place of the ridge, gable. The help also names shed roofs | **waits on OPO** | **missing**: ridge_of takes text choices only (roof.rs:316) |  |
| Points for the direction of the ridge, gable. The help also names shed roofs | **waits on OPO** | **missing**: ridge_of text only; no direction control point | What they do for a shed roof: to try in VisualARQ |
| Points on the outline of a hole | **waits on OPO** | main | Not in description |
| Arrow for the height, in views from aside | **waits on OPO** | missing |  |
| A roof from a surface has no boundary points | **missing** | **missing**: roof from surfaces not in Curva; steps pick closed polylines (roof.rs:134) | Waits for roofs from surfaces |

## Edits and other commands

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Open the properties: button or menu, then pick the object | **missing** | **missing**: no ObjectProperties command | There are no roofs yet. `ObjectProperties` does it for what Curva Lite has |
| Open the properties: double-click the object | **missing** | **done**: opo_select.rs opo_double_click selects any OPO; roof rows in opo_properties.rs | There are no roofs yet. For other objects it works |
| Open the properties: long right-click, Roof > Properties | **missing** | **interface**: right-click is Enter in a viewport (main.rs:166); design question | Our code adds nothing to the right-click menu. Description 25 has it |
| Open its style: button or menu, then pick the object | **missing** | **missing**: no StyleProperties command, no roof style | There are no roofs yet. `StyleProperties` does it for other objects |
| Open its style: Alt, Shift or Ctrl with a double-click | **missing** | **missing**: double-click only selects; no modifier handling | Not in description |
| Open its style: long right-click, Roof > Style Properties | **missing** | **interface**: same right-click question (main.rs:166) | Not in description |
| Short cuts in the right-click menu and the `More...` button: delete, duplicate, isolate, hide, lock, control points on, flip, select, update, style, properties | **missing** | **interface**: right-click is Enter (main.rs:166); design question | Not in description |
| Select all of this kind, button and menu. Skips hidden and locked ones and those in blocks | **partly** | partly: `SelRoofs` command and test in sel_kinds.rs; no button or menu entry yet | `docs/behaviour/24` describes `SelRoofs` |

### Add a boundary

Steps in VisualARQ: run Add Boundary (`vaRoofAdd`, button, menu); select the roof; select a closed flat curve. The curve does not have
to lie at the height of the roof. The outline of the roof grows by it.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Add a boundary | **waits on OPO** | main | `RoofAdd` in the description |
| Button and menu for it | **missing** | **unsure**: commands registered (architecture/mod.rs:45-51), ribbon and menu wiring not traced |  |

### Subtract a boundary

Steps in VisualARQ: run Subtract Boundary (`vaRoofSubtract`, button, menu); select the roof; select a closed flat curve. The same
rule for its height. It can cut the edge, or make a hole such as for a chimney.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Subtract a boundary | **waits on OPO** | main | `RoofSubtract` in the description |
| Holes in a roof | **waits on OPO** | main | Issue 136 asks for holes in plan |
| Button and menu for it | **missing** | **unsure**: commands registered (architecture/mod.rs:45-51), ribbon and menu wiring not traced |  |
| Several curves at once, for both commands | **unsure** | **differs**: RoofAdd and RoofSubtract pick several solids, not curves (roof_boolean.rs:61) | The help speaks of one: to try in VisualARQ |

### Change the slope angle

Steps in VisualARQ: run Change Slope Angle (`vaRoofChangeSlopeAngle`, button, menu); select the roof; type the angle. All slopes get
it.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| One angle for all slopes | **waits on OPO** | main | `RoofChangeSlopeAngle` in the description |
| Button and menu for it | **missing** | **unsure**: commands registered (architecture/mod.rs:45-51), ribbon and menu wiring not traced |  |

### Explode to roof slabs

Steps in VisualARQ: run Explode to Roof Slabs (`vaRoofExplode`, button, menu); select the roof. Each slope becomes a slab on its own.
The original stays in the same place.

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| A slab for each slope, each with its own settings | **waits on OPO** | main | `RoofExplode`. It also needs a single sloping slab: library issue 145 |
| Button and menu for it | **missing** | **unsure**: commands registered (architecture/mod.rs:45-51), ribbon and menu wiring not traced |  |

### Others

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Move, rotate, copy, mirror, undo, as any Rhino object | **missing** | main |  |
| Add, subtract and extract solids; interferences | **missing** | partly: generic solid booleans; interferences missing | `docs/behaviour/22` describes them |

## With other objects

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| Roofs that come close to each other are cut where they meet | **waits on OPO** | unsure | Issue 136, in its comment. The description has it, to confirm |
| Layers of roofs and walls meet as slabs and walls do | **waits on OPO** | unsure | Roofs against slabs: opo issue 68. Against walls there is no issue: trying it in VisualARQ did not settle it (`docs/behaviour/27`) |
| Walls that reach up to the roof | **unsure** | unsure | VisualARQ has Wall Extend for it: see `01-walls.md` |
| Skylights: windows in a roof | **missing** | main | Tried: with roofs switched on in its style, a window from a curve in the slope lies in the roof and cuts it. `docs/behaviour/29` |
| Guides hold an edge or a corner of a roof | **missing** | **unsure**: guides not checked for roofs | See `18-guides.md` |
| Tags and tables list roofs | **missing** | **unsure**: tags and tables not checked for roofs | Not in description |

## In plans, sections and drawings

| VisualARQ | Status | Curva | Curva Lite |
|---|---| --- |---|
| The plan shows the roof cut at the level's cut height | **waits on OPO** | unsure |  |
| Roofs above the cut, as overhead lines, by plan visibility | **missing** | missing | Not in description |
| Ridges, hips and valleys seen from above | **waits on OPO** | missing |  |
| Sections show the layers, filled where they are cut | **waits on OPO** | unsure |  |

## Missing, in order of importance for an architect

1. The roof in OPO: shed, gable and hip over any closed outline with straight edges (library issue 136).
2. All ways of making it, each with its button: two corners, three points, from curves, from surfaces.
3. Slopes for each side, edge cut, alignment, height, and points to drag the outline and the ridge.
4. Add and subtract a boundary, with holes for chimneys and skylights.
5. Roofs that cut each other, and walls that end under the roof.
6. Roof styles that use a slab style, with a button to change it.
7. Roofs from surfaces and over curved outlines (waits on OPO, the comment on issue 136).
8. Plan visibility for the roof above the cut.
9. Change slope angle, and explode to slabs.
10. Tags, tables and guides that know roofs.

Lines: 0 done, 0 differ, 50 missing, 46 wait on OPO, 10 unsure.
