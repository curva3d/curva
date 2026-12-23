# Rest of walls, openings, levels and drawings

From VisualARQ's public help, read on 20 December 2026. Some facts come from the tests in VisualARQ 3.2 made on 15 December 2026, as the parity files say. Those are marked "(tried)". Points marked **(to confirm)** are not settled by the help or by the tests. Ask the owner, or try them in VisualARQ, before you rely on them.

Each heading names the parity lines it answers. The line numbers are in the files `docs/parity/01-walls.md` to `06-sections-and-drawings.md`, and `00-toolbar-and-menu.md` for the few menu lines.

## What this file leaves out

- Everything that waits on OPO: the wall joint button and its types, arcs and free curves, layer offsets, wrapping at ends and openings, sliding and hung windows, double leaves, shapes from a library, glass and muntins for doors, and sill sizes. Those lines have "waits on OPO" in the parity files, and they are not here.
- Grasshopper styles. The help has a wizard for them, but nothing here describes it.
- Roofs, curtain walls and beams as hosts. Those have their own files.
- Own parameters and the IFC tag. Those are in `32-own-fields.md` and `33-export.md`.
- Parity files 07 (slabs) and 08 (common parts). They are not covered by this file.

## Rules that apply to every command here

- A command that changes the model shows a live preview and undoes in one step (`AGENTS.md`). The help does not say what undo does for these commands, so each heading below says "one undo step" by that rule.
- Refusals show a message. The help gives no wording for any refusal. The text below is our choice **(to confirm)**.
- Several objects: each command below says whether it takes one object or many.

---

## Wall: Set path

Answers: `01-walls.md` line 18 (command row), lines 220–226 (Set path, all of it).

- **Command:** `WallSetPath`. Menu: Wall > Set Path. It has a right-click button on the Walls toolbar.
- **Steps:**
  1. Select one wall. The help speaks of "a wall path", so one wall at a time **(to confirm)**.
  2. Select the new curve. It must be open and planar. Any shape is fine, as long as it is flat and open.
  3. Enter ends the command.
- **Result:** the wall takes the shape and the position of the new curve. Doors and windows in it move with the wall. Tried: doors and windows go to the nearest point of the new path.
- **Tried:** a free curve and a circle were accepted. A polyline with a corner was refused. A straight line cannot be picked. The help says the curve must be open, so the circle is **(to confirm)**.
- **Refusal:** a curve that is closed, bent or not flat is refused with a message. Our wording **(to confirm)**.
- **Undo:** one step.

## Wall: Extend and Unextend

Answers: `01-walls.md` lines 20, 21, 208, 228–232 (Extend), 239–240 (Unextend).

This is one command, `WallExtend`, with two options. The menu lists it as Wall > Extend, and Wall > Unextend. It has a left-click button on the Walls toolbar and a right-click one.

### Extend

1. Select one or more walls. Enter.
2. The command asks for the direction on the command line: `Top` or `Bottom`. The start value is `Top` (tried).
3. Select the object or objects the walls reach. Each can be a single surface, a polysurface, a wall, a stair, a slab or a roof. Several may be picked. Enter.
4. The walls grow vertically up or down until they reach the object that covers them. They follow the shape of that object.

- **If the covering object covers only part of a wall:** only the covered part grows. The rest keeps its own height.
- **Level objects:** where the cover is level, the edge is level. Where it slopes or steps, that part waits on OPO and is not described here.
- **Changes later:** when the covering object changes, the top or bottom of the wall follows it. Tried.
- **Several objects:** if the walls reach objects at different heights, each wall takes the lower one where two objects lie one above the other (tried). The same is used to make a wall shorter (tried).
- **Deleting the covering object:** the wall goes back to its own height. The link stops. The help says deleting the object unextends the walls.
- **Undo:** one step, for the whole extension.
- **Several walls:** all selected walls are done in one step.

### Unextend

1. Choose the `Unextend` option of `WallExtend` on the command line, or use its button.
2. Select the walls to unextend. They must have been extended before. The option `All` selects every extended wall (tried). Enter.
3. The walls go back to their original height.

- **Refusal:** a wall that was not extended is left alone. Message **(to confirm)**.
- **Arrow:** an arrow pointing down appears at the top middle of an extended wall when its control points are on. Dragging it down unextends the wall. In a perspective view, hold Ctrl to move it up or down (help).
- **Undo:** one step.

## Wall: Flip direction

Answers: `01-walls.md` line 19 (command row), line 247 (Flip, all of it).

- **Command:** `FlipDirection`. Menu: Edit tools > Flip direction. Right-click: Object > Flip direction. The same command works for walls, curtain walls, beams, railings, doors and windows (help).
- **Result for a wall:** the start point becomes the end point. The inner side becomes the outer side and back again.
- **Layers:** they change sides. The alignment `Left` becomes `Right` (tried).
- **Openings in the wall:** the doors, windows and openings stay in place. The help says they "may change their opening side". Tried: doors did not change (tried). That is a conflict; **(to confirm)** which is right for us.
- **Several objects:** each object flips on its own, in one undo step.
- **Undo:** one step.

## Wall: From Solid

Answers: `01-walls.md` lines 22, 69–70 (From solid, all of it).

- **Command:** `WallFromSolid`. Menu: Wall > From Solid. It has a left-click button on the Walls toolbar and a right-click one.
- **Prompts in order:**
  1. Select a solid. It must be a closed extrusion or a closed polysurface. Any shape works.
  2. Select the base curve. It must be open and flat. The base curve must already exist before the command starts (the help says so).
- **Result:** the solid turns into a wall. The base curve sets where doors and windows sit along the wall. Doors and windows can then be inserted.
- **Deforming it:** the vertical control arrows change its height. The horizontal control points of the base curve change its shape (help).
- **Not parametric:** the wall keeps the sizes and the proportions of the solid. The help says so. Thickness and similar settings do not change it.
- **Refusal:** a solid that is not closed is refused. A base curve that is closed or not flat is refused. Messages **(to confirm)**.
- **Undo:** one step.

## Wall: Set Custom Solid

Answers: `01-walls.md` lines 23, 79 (Set custom solid, all of it).

- **Command:** `WallSetCustomSolid`. Menu: Wall > Set Custom Solid. It has a left-click button and a right-click one on the Walls toolbar.
- **Prompts in order:**
  1. Select the wall to change.
  2. Select the Rhino object that gives the new shape. It must be a solid, as for From Solid.
- **Result:** the wall takes the shape of the solid. It keeps the base curve of the original wall. The openings stay on the same line.
- **Refusal:** a wall that is not a wall, or no solid picked, is refused. Message **(to confirm)**.
- **Undo:** one step.

## Wall: Split, Fillet, solids and interferences

Answers: `01-walls.md` lines 248–251.

These are the Edit tools. They work on walls, and the help gives more kinds of object. Only the wall part is described here.

### Split (`SplitObjects`)

Menu: Edit tools > Split objects.

1. Select the objects to split. Walls, curtain walls, beams, railings and slabs can be split.
2. Choose by points or by curves on the command line.
   - **By point:** choose `Point`, then click the points. Each point sits on the base line of the wall. Walls, curtain walls, beams and railings take points.
   - **By curve:** pick the cutting curves. Walls, curtain walls, beams, railings and slabs take curves. The split is made where the curve and the base line look to cross in the active view. They do not need to cross in 3D (help).
3. Enter ends it. Each part can then be edited alone.

- **Tried:** with curves, both parts keep the name, tag, style and height. A door goes with the part that holds its middle. With points, VisualARQ failed in four tries. So for points, the code agent should test the behaviour with care **(to confirm)**.
- **Undo:** one step, for all objects.

### Fillet (`FilletObjects`)

Menu: Edit tools > Fillet objects. Walls, curtain walls, beams and railings made from a path curve can be filleted.

1. Select the first object, near the end to fillet.
2. Select the second object, near its end. Both path curves must be in the same plane.
3. Options on the command line:
   - `Radius`: the fillet radius. The start value is not given in the help **(to confirm)**.
   - `Join`: `Yes` makes one object with one path curve. `No` keeps two objects joined by a new one. The start value is not given **(to confirm)**.
   - `Trim`: cut away the parts that go past the join.
   - `ExtendArcsBy`: `Arc` or `Line`, for arched paths only.
4. The new object takes the properties of the first object picked.

- **Radius 0:** the help does not say. The parity file asks for it to join two walls at a corner **(to confirm)**.
- **Refusal:** objects of different kinds, or paths in different planes, are refused. Message **(to confirm)**.
- **Undo:** one step.

### Add, subtract and extract solids

Menus: Edit tools > Add Solids, Subtract Solids, Extract Solids. Commands `AddSolids`, `SubtractSolids`, `ExtractSolids`.

- **Add Solids.** Select the wall (or other VisualARQ object), then select one or more closed extrusions or closed polysurfaces. Each must cross the object. Its volume is added to the object. The object's own settings still work. The added solid can be moved from a central control point once the object's control points are on (help).
- **Subtract Solids.** The same, but the volume is removed from the object.
- **Extract Solids.** Select the object. Then select the added or subtracted solids, or type `All`. Enter. Those solids become separate objects again.
- **Several objects:** the first two commands take one object, then many solids. Extract takes one object at a time.
- **Undo:** one step each.

### Add and remove interferences

Menus: Edit tools > Add Interferences, Remove Interferences. Commands `AddInterferences`, `RemoveInterferences`.

- **Add Interferences.** Select the VisualARQ objects. Then select the objects to interfere with: closed extrusions, polysurfaces or other VisualARQ objects. They must cross the first object. The second objects cut the first object's volume but stay separate, so they are not linked to it (help).
- **Remove Interferences.** Select the objects that have interferences. Then select the interfering objects to remove.
- **Refusal:** an object that does not cross is refused. Message **(to confirm)**.
- **Undo:** one step.

## Wall: Select same style

Answers: `01-walls.md` line 252.

- **Command:** `SelectSameStyle`. Menu: VisualARQ > Select > Same Style. It is on the Select toolbar.
- **Steps:** select one wall. Run the command. All VisualARQ objects with the same style are selected.
- **Skipped:** hidden objects, locked objects and objects inside blocks are not selected (help).
- **Walls only, or any kind:** the help says "all VisualARQ objects with that style". Walls, doors and others can all match **(to confirm)** whether it should select only the kind picked.

## Wall: measurements shown

Answers: `01-walls.md` lines 128–131 (volume, area, length, thickness, all missing).

These appear in the Geometry group of the properties panel. They are not editable. They are calculated.

- **Length:** the length of the base path.
- **Area:** measured on the vertical face of the wall along its middle line. This is the same whatever the alignment (help). Tried: length times height, without the holes. With several walls, the sum (tried).
- **Volume:** the volume of the wall. Whether the openings are taken away from it is not in the help. **(to confirm)**.
- **Thickness:** the sum of the layer thicknesses. The help says it is calculated from the layers of the wall.
- **Several walls:** the panel shows the sum for length, area and volume (tried).
- **Shown in the panel:** only, not in the model.

## Display settings for walls, doors, windows and openings

Answers: `01-walls.md` lines 123, 124; `02-doors.md` lines 91, 92, 93, 97; `03-windows.md` lines 86, 87, 88, 92; `04-openings.md` lines 79–82. For doors and windows, see also line 68 of each file, which is the same setting in the insert panel.

These are in the Display group of the properties panel.

### Isocurves

- **Isocurve density:** the number of curves drawn on a surface. Start value **(to confirm)**; the help does not give one.
- **Show isocurves:** on or off. When off, the curves appear only while the object is selected (help).
- **Scope:** walls, doors, windows and openings **(to confirm)** which of them show isocurves. The help names them for each kind.

### Plan visibility

Shown on the Display group. Three choices:

- `Hidden`: the object is not drawn in a plan view, whatever its size or position.
- `Projection`: drawn when it is at or below the cut plane of its level.
- `Projection with Overhead`: also drawn when it is above the cut plane, while it sits inside a level. Its plan picture comes from its top view, as if it were below the cut. It uses the overhead display attributes, which are set in Document Properties > VisualARQ options (help).

- **Start value:** `Projection` (tried).
- **Which kinds:** the help lists them for walls, doors, windows and openings.
- **In the model:** the change shows at once in the plan. Undo: one step.

### Plan cut elevation

Doors, windows and openings only (help). It sets the height at which the object is cut for a plan.

- `By Level`: cut at the cut plane of the level.
- `Middle`: cut at the middle height of the object's box.
- A typed height: any value, measured from the world zero.
- **Start value:** `By Level` (tried, and also tested at the middle).
- **Example in the help:** two windows above the cut. One is `Projection with Overhead` with `By Level`. The other is `Projection` with `Middle`. A high window then shows in plan.

### Volume and area of openings

Doors, windows and openings show their volume and area in the panel, as calculated values, not editable (help). Same rule as for walls.

## Wall: path curve, layer thickness and the section style of one wall

Answers: `01-walls.md` lines 140 (path curve button), 133 (thickness of each layer of one wall), 162 (section style of one wall).

### Path curve (line 140)

- In the Location group, a button with a curve icon picks a new base curve for the wall. It does the same as `WallSetPath`.
- Result is the same as `WallSetPath`, including doors moving with the wall.

### Thickness of each layer of one wall (line 133)

- In the Geometry group, one row for each layer of the wall. The row shows its thickness.
- Changing one row changes only this wall. The style does not change (help).
- The thicknesses still add up to the wall's total thickness.
- **Several walls:** the rows are shown for one wall at a time. A change to several is not described **(to confirm)**.
- **Undo:** one step.

### Section style of one wall (line 162)

- In the Rhino properties panel, a section group named Section styles. It sets the cut look for this wall.
- Choices, from a drop-down list:
  - `By Parent`: the wall takes the section style of its style.
  - `By Layer`: the wall takes the section style of its Rhino layer.
  - `By Clipping plane`: the wall takes the style of a Rhino clipping plane.
  - `Custom`: opens the section style list where the look is chosen.
- **Clippable:** the section styles can only be chosen when the option `Clippable` is on. The help says it does not affect objects cut by Rhino clipping planes. The start value is off **(to confirm)**.
- **Start value:** `By Parent` **(to confirm)**. The tests (tried) show that the layers of a wall start "by parent".

## Wall style window: height, new style, attributes, function and parameters

Answers: `01-walls.md` lines 172 (New), 175 (preview), 180 (height in style), 184 (attributes), 185 (own parameters), 194 (function), 198 (attributes of each layer), 210 (control points commands).

### Height in the style (line 180)

- The style window has a box `Height` on the Geometry part of the style.
- The default height is the one tested for new walls: 2.7 m (tried).
- Walls can take a different height on their own properties. The style value is the starting one.
- **Undo:** one step.

### New style (line 172)

Menu: Wall > Wall Styles > New. A wizard asks in steps:

1. `Name`.
2. `Number of layers`.
3. The parameters of each layer: name, thickness, type, function.
4. `Wall height`.

- **Start values:** not given by the help **(to confirm)**. The tests (tried) show that the copy of the first style is what we make now. VisualARQ asks in steps.
- **Refusal:** an empty name, or a name in use, is refused. Message **(to confirm)**.

### Preview (line 175)

- The style window shows a picture of the style in plan and in 3D. A layer can be clicked to choose it (help, "Preview in plan and 3D").
- **Exact behaviour of the click:** not in the help **(to confirm)**.

### Attributes of each layer (lines 184, 198)

- Each layer, and the style itself, has an Attributes tab.
- The attributes are: layer, visible or not, material, colour, line type and its scale, print colour, print width, and section style.
- Each one can be `By Object`, `By Parent`, `By Layer`, or a value of its own. The choices for each one are in `docs/behaviour/31-style-attributes.md`.
- **Start:** `By Object` for each attribute of the style. The material of a layer starts `By Object` (tried). The layers of a wall start `By Parent` (tried).
- **Hatch:** each layer shows the hatch of its own Rhino layer, or that of the wall with `By Parent` (tried, in plan, live section and drawings).

### Function (line 194)

- Each layer has a `Function` for information only. It does not change the wall.
- Values: `None` (the start), `Structure`, `Insulation`, `Finish`, `Decoration` (help).

### Own parameters (line 185)

- The style has a Parameters tab. Custom parameters are made there, and values are set by style. An object can change a value in the Parameters section of its properties panel (help).
- Same rule for doors, windows, openings, sections and plan views. Detail is in `32-own-fields.md`.

### Control points commands (line 210)

- Rhino's own `PointsOn` (or F10) shows the control points of several objects at once. The rules are in `docs/behaviour/25-toolbar-and-menu.md`, section "Control points of several objects". They are not repeated here.

## Wall joins with slabs, beams and other layers

Answers: `01-walls.md` lines 262 (normal layers join normal layers), 274 (beam tangent edges), 279 (no line between wall and slab layers with the same hatch), 291 (hatch, colour and line for each layer), 292 (wall above the cut, dashed).

These are how the layers meet. They do not cut each other. The cutting rules are in `docs/behaviour/27-how-objects-cut-each-other.md`.

- **Normal layers after Core layers (line 262):** Core layers of walls join first. Normal layers then join normal layers. The help says it this way, and also says that normal layers can be wrapped round core layers. Wrapping is OPO's job and is not described here.
- **Beams (line 274):** where a wall meets a beam at a tangent, the tangent edges hide when the wall and the beam have the same section style. Otherwise the line stays (help).
- **Walls and slabs (line 279):** wall layers and slab or roof layers with the same section attributes hide the edge where they meet. This holds for Normal and for Core layers (help).
- **Line between layers (line 291):** when two layers of a wall join and their hatch patterns differ, a line is drawn at the joint. When the hatch patterns are the same, no line is drawn (help). The colour of the hatch does not count (tried, in `01-walls.md` line 282).
- **Hatch, colour and line per layer (line 291):** each layer can have its own section style, from the Attributes tab. See the section attributes heading below.
- **Undo:** not affected by joins. They are drawn from the objects.
- **Wall above the cut (line 292):** the wall above the cut plane is shown dashed, when its plan visibility is `Projection with Overhead` (see Display settings above). It is drawn with the overhead display attributes.

## Door and window: Door and window styles (style window)

Answers: `02-doors.md` lines 15, 129–137, 145–148, 152–154, 158, 163–166, 170–173; `03-windows.md` lines 124–130, 142–145, 150, 161, 169, 174.

This is one window for each kind: `DoorStyles` (menu: Door > Door Styles) and `WindowStyles` (Window > Window Styles). The door styles are not in the code yet. Window styles exist, so only the parts that are missing are described here.

### The style window

- **Open it:** from the command, from the right-click menu (Door > Style Properties), or with Alt, Shift or Ctrl and a double click on a door (help). Right now a door has no style window in our product; that is the gap.
- **List of styles:** new, duplicate, rename, delete. Delete is allowed only when no object uses the style, and never for the last style in the file (help). **Refusal:** message **(to confirm)** that names the reason.
- **Parts tree:** the left side lists the style and its parts: frame, stop, leaves, and each leaf's handles and glass. Windows also have a sill. A part is added with a right-click on the style name > New > the part name. A part is deleted with Delete (help).
- **Preview:** plan and 3D. A part may be clicked to choose it (help) **(to confirm)** for the click.
- **Attributes:** layer, visible or not, material, colour, line type, print colour and width, section style. They are set for the style and for each part. Each can be by object, by parent or by layer (help).
- **Undo:** one step per change.

### New style wizard

The help lists these steps, in order:

1. Name.
2. Opening type (swing, or for doors sliding, for windows the six kinds).
3. Opening profile.
4. Standard size.
5. Frame parameters.
6. Stop parameters.
7. Leaf parameters.
8. Custom blocks.

Each step's start value is not given **(to confirm)**. The door and window tests show the start values of the one style we have: 900 × 2000 mm for doors (tried), 900 × 1000 mm for windows (tried).

### Frame (`02-doors.md` lines 152–154; `03-windows.md` line 150)

- **Width and depth:** the size of the frame profile. They start at 50 and 100 mm in the first door and window styles, as tried in VisualARQ 3.2.
- **Depth follows the wall:** the frame depth takes the thickness of the host. The start value is on **(to confirm)**. When the object stands free, the depth is 200 mm (help).
- **Delete the frame:** a style can have only one frame. The frame can be deleted; the help does not say what happens to the door then **(to confirm)**.
- **Several objects:** a style change changes all objects of the style, in one undo step.

### Stop (`02-doors.md` line 158)

- The door style can have one stop.
- **Width and depth** of the stop profile. They start at 20 and 30 mm in the first door and window styles, as tried.
- **Add or delete:** a stop is added with New > Stop, and deleted with Delete. Only one.

### Leaves (`02-doors.md` lines 163, 165, 166; `03-windows.md` line 161)

- **Invert opening side:** a switch on the leaf. It changes the side the leaf opens to, for this leaf (help).
- **Fixed leaf:** a leaf that does not open. Ignores the aperture (help). This one is OPO's list, so not described.
- **Width:** one of four:
  - `Auto`: the leaf shares the space that the others do not use, equally.
  - `Size (%)`: a share of the total width.
  - `Width`: a fixed width.
  - `Thickness`: the depth of the leaf. It does not depend on the width choice (help).
- **Start value:** `Auto`, as tried in VisualARQ 3.2 on the leaf of the first door style and of the first window style. The other two boxes then show 100% and 800 mm, greyed. The leaf thickness starts at 50 mm.

### Handles (`02-doors.md` lines 170–173; `03-windows.md` line 169)

- **Where:** one handle on each side of a leaf. A new handle goes to the other side.
- **Type:** `Lever`, `Knob` or `Embedded`.
- **Plate (escutcheon):** `Rectangle`, `Circle` or `Square`. The plate cannot be resized. For a rectangle, its orientation is `Vertical` or `Horizontal` (help).
- **Height:** `Top` (measured from the inside edge of the frame), `Middle` or `Bottom`, with a `Vertical offset`.
- **Across:** `Edge` (from the inside edge of the frame, on the opening side) or `Middle`, with a `Horizontal offset`.
- **Start values**, as tried in VisualARQ 3.2: the first door style has one handle under its leaf. It starts as `Lever` with a `Rectangle` plate, set `Vertical`, on the `Interior` side, at `Bottom` with a vertical offset of 900 mm, and at the `Edge` with a horizontal offset of 25 mm. The first window style has one handle too, with the same values except the height: `Middle`, with an offset of 0.
- **Handles are not drawn yet** in the code for windows (`windows.rs handles_are_not_drawn_yet`). The behaviour is here so the code can follow it.

### Glass (window only; `03-windows.md` line 174)

- Each window leaf has a glass by default (help). A glass is taken out with a right-click on the glass > Delete.
- A leaf with no glass gets one with a right-click on the leaf > New > Glass.
- **Glass frame:** a frame that holds the glass. Its width is set. Its thickness is the leaf's thickness (help). The frame can be taken away from the glass. As tried in VisualARQ 3.2, the first window style has a glass under its leaf, next to the handle. Its Geometry tab starts at 50 mm (the frame) and 4 mm (the glass). A third tab, Muntins, starts with a size of 20 mm and two counts at 0, so no muntins.
- **Leave out the glass or its frame:** as above. This is the rule in the help.
- **Door glass:** a new door leaf has none. Glass for doors waits on OPO and is not described here.

### Sill (window only)

Already done in the code, except the sizes and the rest. See the window parity file, lines 176–183.

## Door: Opening side of one leaf, and the leaf in 3D

Answers: `02-doors.md` lines 163, 209.

- **Leaf open in 3D:** the help says a leaf opens to its aperture. Our leaf is always closed in 3D (parity line 209). The behaviour is: the leaf turns about its hinge to the aperture, from 0% to 100%. The 3D shape may need OPO to supply the leaf **(to confirm)**.
- **Aperture is set by the Aperture box.** Maximum aperture is the limit. The default aperture is 50% (help; tried).

## Door and window: Profile sizes (named sizes)

Answers: `02-doors.md` lines 77, 98, 146; `03-windows.md` lines 72, 93, 143; `04-openings.md` lines 70, 83, 102.

- **In the style:** a list of sizes, each with a name. Add with New, delete with Delete, rename and edit the numbers in the list (help).
- **In the insert panel:** the Profile group has a list of the style's sizes, and an `Other` choice to type a size of one's own (help: "Sizes > Other").
- **In the properties panel:** the Profile line has the same list. Choosing `Other` opens two boxes: width and height (for a rectangle profile).
- **Starting size:** the first size of the style: 900 × 2000 mm for doors, 900 × 1000 mm for windows and openings (tried).
- **Changing a size:** every door, window or opening that uses it changes (tried).
- **Deleting a size:** the objects that used it keep their numbers and change to `Other` (tried).
- **Refusal:** a size with zero or negative numbers is refused. Message **(to confirm)**.

## Door and window: From curves

Answers: `02-doors.md` line 49 (From curves, all of it); `03-windows.md` line 45 (all of it).

- **Command:** `Door` or `Window`, with the option `FromCurves` on the command line. It has no button of its own.
- **Prompts in order:**
  1. The insert panel opens (for the style and options).
  2. Choose `FromCurves`.
  3. Select one or more curves. Doors take closed, flat curves at any angle. Windows take closed, upright curves (help).
  4. Enter.
  5. For each curve: the door or window takes the shape of the curve, at its place.
  6. Each new piece asks for an insert point again (tried). Enter ends it.
- **Going into a host:** when a curve is close to a wall (or a curtain wall, slab or roof), the object goes in and turns to match. The object is at most one wall thickness from the wall's line (tried). If it is not close, it stands free. It snaps in when moved near later.
- **Several curves:** one object for each curve. One undo step.
- **Selected before the command:** the curves are used at once, as for walls (see `00-toolbar-and-menu.md`).
- **Refusal:** a curve that is not closed is refused. Message **(to confirm)**.
- **Undo:** one step.

## Door and window: Position

Answers: `02-doors.md` line 103; `03-windows.md` line 98; `04-openings.md` line 85.

- In the Location group, a button with a point icon picks a new insert point. The help says "change the insert points" from this button.
- Click the button, then pick the point. The object moves so that the point sits there.
- **Start:** the insert point is the one the alignment choices give: horizontal `Centre`, vertical `Bottom`, and `Centre` for the wall alignment (tried).
- **Snap to a wall:** when the new point is near a wall, the object goes into it (as for dragging). Exact rule **(to confirm)**.
- **Undo:** one step.

## Door and window: hosts (slab and curtain wall)

Answers: `02-doors.md` lines 34, 35, 200, 201; `03-windows.md` lines 33, 34, 204; `04-openings.md` lines 33–35, 136.

The help says doors, windows and openings can go into walls, curtain walls, slabs and roofs (help). Each style decides which hosts it accepts (help: "Host" in the style window). Walls and curtain walls start on; slabs and roofs start off (tried).

- **Wall:** done (see `01-walls.md`).
- **Slab (a host):** a door made from a level curve sits in a slab once the style accepts slabs. Its hole is cut in the slab. The door stands on the slab's contour (tried, `02-doors.md` line 35).
- **Curtain wall:** a door or window in a curtain wall cuts that wall. The curtain wall's own description is not in this file.
- **Roof:** not in this file; the code has no roof yet.
- **Which hosts a style takes:** one tick box per host kind, in the style window. Hosts not ticked are not detected when the object is inserted (help).

## Door and window: select same style, flip, solids

Answers: `02-doors.md` lines 192, 194, 195; `03-windows.md` lines 196–199.

- **Flip:** the same `FlipDirection` as for walls. A door turns half round in its place and keeps its settings (tried). The opening side changes with the turn.
- **Select same style:** the same as for walls.
- **Solids and interferences:** the same as for walls. A door's solid volume is added or subtracted in the same way.

## Door and window: free leaves turned in 3D

Answers: `02-doors.md` lines 190 (free door turned in 3D) and 209 (leaf open in 3D); `03-windows.md` line 195 (free window turned in 3D).

- **A free door can be turned any way in 3D.** The help says so. Ours stays upright. The rule in the code should be: the object can be rotated about its insert point in 3D **(to confirm)** whether this needs the Ctrl key, as the unextend arrow does.

## Window: Max aperture and cut depth

Answers: `03-windows.md` lines 55 (cut depth), 61 (maximum aperture), 108 (maximum aperture, opening section).

- **Maximum aperture:** the largest opening of the leaves. A number from 0 to 100%. The start value is 50% (tried). It shows in the plan as a line and an arc, only in plan view with the plan mode on (help).
- **Cut depth:** the depth of the hole in the wall. Its values: `Auto` (the start value, which cuts all the way through), `None` (makes no hole, tried with a door), or a number. Tried: `100` cuts 100 mm deep in the middle of the door. `Auto` cuts all (tried). For windows and doors the setting is saved, but the code does nothing with it yet. OPO may be needed for the shape of the hole **(to confirm)**.
- **Undo:** one step.

## Window: Awning and Hopper kinds

Answers: `03-windows.md` lines 137–140 (awning, hopper). Sliding and hung are left out (they wait on OPO).

- **Awning:** the hinges are level, at the top. The leaf opens from the bottom up. Tried: it opened to the opening side. Ours uses `Tilts`, which is not the same. The help lists awning as a kind of its own.
- **Hopper:** the hinges are level, at the bottom. The leaf opens from the top down. Tried: it opens to the opening side. Ours uses `Tilts` as the nearest match.
- **Start value:** the help does not give one **(to confirm)**. The kind in use for each new window is the one of its style.
- **Shape of the leaves for these two:** may need OPO **(to confirm)**.

## Window: Frame that follows the wall

See "Frame" above under Door and window style window. Same rule for windows.

## Opening: Opening styles (style window)

Answers: `04-openings.md` lines 15, 97–105.

- **Command:** `OpeningStyles`. Menu: VisualARQ > Opening > Opening Styles. Also a right-click on the Opening toolbar button, and Alt+Shift+Ctrl with a double click on an opening.
- **List:** new, duplicate, rename, delete. Delete only when no opening uses the style (help).
- **Parts:** an opening style has one frame at most. The help names only the frame as a part (the one component); add with New > Frame, delete with Delete.
- **Attributes:** General (layer, visibility, material), Projection (colour, line type, line print width, line print colour), Section (colour, line type, line print width, line print colour, pattern, pattern scale, pattern angle, pattern colour). Set for the style and for the frame (help).
- **Shape:** a profile. The help has a library of parametric profiles: rectangular, circular, quarter arc (90°), gothic, and more. A custom profile can be made from a closed flat curve with the command `ProfileFromCurve`. That is not parametric (help).
- **Sizes:** a list of sizes, as above.
- **Frame:** width and depth. Depth can follow the wall, as for doors. The start value is on **(to confirm)**.
- **Blocks:** a 2D block for plan, a 3D block for the model, or both (help). Custom blocks are not parametric.
- **Undo:** one step per change.
- **Refusal:** a style in use cannot be deleted. Message **(to confirm)**.

## Opening: Opening array

Answers: `04-openings.md` lines 125 (all of it), 130 (flip, solids, interferences), 131 (select all).

- **Command:** `OpeningArray`. Menu: VisualARQ > Opening > Opening Array. Toolbar: Tools.
- **Prompts in order:**
  1. Select the openings to copy. They can be doors, windows or openings, or a mix. All must be in the same wall. Enter.
  2. Type the number of copies along the wall path. The start value is not given (tried: none; Enter ends the command).
  3. Type the number of copies in the elevation direction. This is asked every time (tried).
  4. Give the base point for the copies along the path. Click or type.
  5. Give the distance along the path between each copy. Click or type.
  6. Give the base point for the copies in elevation.
  7. Give the distance in elevation between each copy. Click or type.
- **Result:** the openings are laid out in rows and columns in the wall.
- **Open points:** whether the number counts the first object, and whether steps 6 and 7 always come, are not settled. The tests (tried) gave no clear answer after about eight ways of typing a distance. Needs the mouse **(to confirm)**.
- **Refusal:** objects in different walls are refused. Message **(to confirm)**.
- **Undo:** one step, for the whole array.
- **Several objects:** all selected openings are copied together.

## Opening: Select all openings

Answers: `04-openings.md` line 131.

- The help does not name this command for openings. The VisualARQ command `SelectAll` selects all VisualARQ objects (help). A select-by-kind command is in the Select toolbar (help: Select doors, windows, and so on).
- Treat as: select all openings in the model, and skip hidden, locked and block objects (help). **(to confirm)** that openings are one of the kinds it picks.

---

## Level: Set View (command and right-click)

Answers: `05-levels.md` line 16; `00-toolbar-and-menu.md` line 277 (the viewport title menu).

- **Command:** `SetView`. Typed on the command line: `SetView`, then `Level` or `Model`. The help says it works in any view (help: `vaSetView > Level` and `vaSetView > Model`).
- **Level:** changes the view to Top, turns on the cut plane of the chosen building and level. This is the same as the Set floor plan button (see below). In VisualARQ 3.2 the command first offers Level, Section and Model on the command line. Level then asks for a building, with the buildings as options on the command line, as tried once. The level is asked next the same way **(to confirm)**: the try was stopped there.
- **Model:** sets the view back to the model: the cut plane goes off and the view shows the model as usual **(to confirm)** whether the view also changes to Perspective or stays as it is.
- **Undo:** one step. The view change itself is not in the model; undo may not apply **(to confirm)**.
- **Refusal:** no building or level in the model: message **(to confirm)**.

## Level: viewport title menu

Answers: `05-levels.md` line 15; `00-toolbar-and-menu.md` lines 249 and 277; `06-sections-and-drawings.md` line 117.

- Click the title of a viewport (its name, such as Top). A menu opens. Choose `VisualARQ`. In it: `Levels...` and `Sections...` (help: "Expand the Viewport Title > VisualARQ > Levels...").
- `Levels...` opens the Level manager. `Sections...` opens the Section manager.
- In a Top view with the cut plane on, the viewport takes the name of its level (help). That is where the view's name comes from. See the Levels heading on names below.
- **Undo:** not relevant; this only opens a panel.

## Level: several levels at once

Answers: `05-levels.md` lines 48, 49 (several levels, all of it and numbering).

- **Command:** right-click on the building in the Level manager > Add Levels... (help).
- **Window: Add Multiple Levels.** Fields, in order:
  1. `Number of levels`. Starts at 1, as tried in VisualARQ 3.2.
  2. `Name format`: text with a place for the number. It starts as `Level %<number>%`, as tried in VisualARQ 3.2 (the help writes the place as `%<startNumber>%`).
  3. `Start number`. Tried: `00`.
  4. `Height`. Tried: 3000 mm.
  5. `Cut Plane` (elevation). Tried: 1400 mm.
  6. `Top offset`. Tried: -350 mm.
  7. `Bottom offset`. Tried: -50 mm.
  8. `Direction`: `Up` or `Down`. Tried: `Up`.
  9. `Start elevation`. Tried: 0, also when the building has levels already.
- **Preview:** a list of the levels to be made, shown in the window before OK.
- **Up:** the new levels stack above the lowest, starting at the start elevation. The numbers go up.
- **Down:** the new levels stack below the start elevation. The start elevation is the highest of them. Tried: with `00` free the names are `00`, `-01`, `-02`.
- **Numbers in use:** they are skipped. Tried once with `00` in use: `-01`, `-02`, `-03`.
- **Refusal:** a number of levels below one is refused. Message **(to confirm)**.
- **Undo:** one step, for all levels added.

## Level: sub-levels

Answers: `05-levels.md` lines 57, 58, 64 (sub-level, several sub-levels), and the sub-level part of lines 62–64 (duplicate).

- **What it is:** a level inside a level, with its own elevation, its own construction plane and its own cut plane. Its height runs to the elevation of the level above (help).
- **New sub-level:** right-click a level (or a sub-level) > Add Sub-level. Or use the button in the Level manager toolbar, `New sub-level`.
- **Start:** 1 m above its host level (tried 4 times; the help says "one meter above the host level"). Its cut plane starts at 1 m (tried). The help says 10 cm. This is a conflict; **(to confirm)** which to use. Default offsets: none.
- **Several sub-levels at once:** right-click a level > Add Sub-levels... It uses the same window as Add Levels (help).
- **Delete:** deletes the sub-level and all sub-levels inside it. Objects stay where they are (help).
- **List:** sub-levels show under their level, ordered by elevation.
- **A click on a level's switch also sets its sub-levels** (parity line 102, tried). This goes with the visible switch; see "Visible switch" below.
- **Undo:** one step.

## Level: duplicate (building and level)

Answers: `05-levels.md` lines 62, 63, 64.

- **Building:** right-click the building > Duplicate. The new building has the same levels and sub-levels, with the same names and settings, at the same elevation. It is named after the first with `- Copy 01` added, as tried in VisualARQ 3.2: `Building 01 - Copy 01`.
- **Level:** right-click the level > Duplicate. The new level has the same settings (help). Tried: it keeps its elevation and is named "... - Copy 01".
- **Sub-level:** right-click the sub-level > Duplicate. The same settings, a copy.
- **Undo:** one step.

## Level: right-click menu

Answers: `05-levels.md` lines 35 (the level's right-click menu), 123–126 (building items, isolate, show, boundary, add, delete).

Tried, in VisualARQ 3.2, and in the help:

- **Building menu**, as tried in VisualARQ 3.2: Show all; Show building boundaries; Show building; Isolate; Set boundary; Extract boundary; Remove boundary; Duplicate; Add level; Add levels...; Delete. Items that cannot be used now are greyed, not left out: with no boundary, Isolate, Extract and Remove are grey.
- **Level menu**, as tried: Show all; Show building boundaries; Isolate; Duplicate; Add sub-level; Add sub-levels...; Delete.
- **Sub-level menu:** Duplicate; Add Sub-level; Delete.
- **Environment menu:** Show all (help: "general" items apply to Environment, Building, Level, Sub-level).

Each item:

- **Show all:** unhides all buildings and levels in the list, and turns the cut plane off (help).
- **Isolate (building):** turns the building visible, hides the Environment and the other buildings. Only when the building has a boundary (help).
- **Show building:** turns the building visible. Nothing else changes.
- **Isolate (level):** turns the level visible, hides the other levels and buildings. The construction plane moves to the isolated level (help).
- **Add Level:** a new level, 3 m above the last level (tried). On a building with no level left, it makes `Level 00` at the building's elevation, with a cut plane of 1400 mm and a top offset of -350 mm, as tried in VisualARQ 3.2.
- **Delete:** deletes the building (and its levels) or the level (and its sub-levels). Objects stay in place (help).
- **Several at once:** for a menu item that works on a building, one building at a time. The show and hide switch work on several (see "Visible switch").
- **Undo:** one step for each.
- **Refusal:** a delete of the last level or building is refused in our code. VisualARQ deletes both (tried). This is a difference, listed in the parity file, not decided here.

## Level: Environment row

Answers: `05-levels.md` line 86.

- The list has a row named `Environment`. It is the area around the building boundaries (help).
- It can be hidden as soon as a building has a boundary (help).
- **Hide:** by its visible switch, or by a right-click item **(to confirm)**. The help does not say.
- **Start:** shown **(to confirm)**.

## Level: building boundary

Answers: `05-levels.md` lines 133–138.

- **Command:** the boundary icon next to the building in the Level manager. Also in the building's right-click menu: Set boundary, Extract boundary, Remove boundary.
- **Icon:** it changes when a boundary is set (help: "no boundary" and "has boundary" icons).
- **Steps for a rectangle:**
  1. Click the boundary icon.
  2. Pick the first corner.
  3. Pick the opposite corner.
- **Steps for a curve:**
  1. Click the boundary icon.
  2. Type `FromCurves` on the command line.
  3. Pick a closed curve. It must be a convex polyline, with no angle over 180°, and at most 8 sides (help). Parity: no inner corners, at most 8 sides.
- **Steps to remove:** click the icon, type `None` on the command line.
- **Extract:** right-click the building > Extract boundary. It makes a polyline in the model.
- **Shown:** the boundary is drawn as a dotted line on the ground of the building, while the building is selected (help: "Dots linetype", "projected on the ground plane of the building elevation").
- **Refusal:** a curve that is not convex, or has more than 8 sides, is refused. Message **(to confirm)**.
- **Effect:** with a boundary, hiding a level or building works only inside it (help: the boundary "will allow hiding or showing all objects... in this area").
- **Undo:** one step.

## Level: top and bottom offset

Answers: `05-levels.md` lines 84, 85.

- **Top offset:** how far the upper limit of a level moves when whole levels are hidden. A negative value moves it down (tried). It has no effect on the top level of a building (help).
- **Bottom offset:** how far the lower limit moves in the same case. It has no effect on the bottom level of a building (help).
- **Only with the cut plane off:** the offsets only change what is shown in views that have the cut plane off (help).
- **Start values for a new level:** top -350 mm, bottom -50 mm (tried).
- **Tried:** the offsets do not change which level an object belongs to.
- **Columns:** the Level manager shows them as `T.O.` and `B.O.` (help).
- **Undo:** one step.

## Level: several levels hidden at once

Answers: `05-levels.md` line 98.

- Select several levels in the list, even if they are not next to each other or are in different buildings (help). Then turn their visible switch off or on. All change in one step.
- **Current level:** if the current level is hidden, the construction plane moves to the level below. Ours does this already.
- **Undo:** one step.

## Level: visible switch and reference plan

Answers: `05-levels.md` lines 100, 102.

### Reference plan (line 100)

- The On/Off plan switch, the `Plan View` switch (help), shows a level's plan as a faint 2D picture on the construction plane of the active view.
- It is not editable (help).
- It is drawn in the colour of locked objects (help). That colour is set in Rhino's options.
- It shows only the parts cut by that level's cut plane (help).
- **Undo:** one step.

### Visible switch and sub-levels (line 102)

- Turning a level's visible switch off or on also changes its sub-levels (tried, parity line 102).
- A level's switch only shows or hides the parts between its elevation and the next level's elevation, with the top and bottom offsets (help).

## Level: Align and Set floor plan, floor plan drawing

Answers: `05-levels.md` lines 108 (align floor plan), 109 (set floor plan), 110 (insert the plan from the panel).

- **Align floor plan:** changes the view to Top, turns the cut plane on for the selected level. Nothing else changes (help).
- **Set floor plan:** the same as Align, and also:
  - changes the display to `Hidden`,
  - zooms the view to fit the building boundary, or all objects if there is no boundary,
  - turns off any dynamic section that the section manager had on (help).
  - Tried: ours makes a top view with the cut and zooms to the model. It does not change the display. VisualARQ 3.2 does: Set Floor Plan turned a wireframe Top view into Hidden, as tried. Whether a live section goes off was not tried **(to confirm)**.
- **Insert floor plan:** a button runs `PlanDrawing` for the selected level (help: "Insert Floor Plan View"). The plan is put in model space.
- **Undo:** one step (for the change to the view, undo may not apply; **(to confirm)**).

## Level: ceiling plans

Answers: `05-levels.md` lines 111, 112, 113.

- **Align ceiling plan:** the view changes to Top Reflected Parallel. The cut plane goes on (help). It is seen from below, like a mirror.
- **Set ceiling plan:** the same, and the display goes to `Hidden`, the view zooms to fit the building boundary (or all objects), and dynamic sections go off (help).
- **Insert ceiling plan:** runs `PlanDrawing` with the `Reflected` plan type (help: "Insert Ceiling Plan View").
- **Rhino version:** the help says the ceiling plan commands in the Level manager are not in VisualARQ 3 for Rhino 7. **(to confirm)** which Rhino version we target. The code should work on the version we ship.

## Level: sync all views

Answers: `05-levels.md` line 114.

- A button in the Level manager toolbar, `Sync levels in all views`, toggles whether level states are the same in all model viewports (help).
- It does not affect views with a reflected ceiling plan (help).
- It is off in page layouts (help: disabled there).
- **Start value:** not in the help **(to confirm)**.

## Level: elevation shown from the building or from zero

Answers: `05-levels.md` line 115.

- A button, `Toggle level's elevation`, changes how levels show their elevation. It is either from the building's elevation, or from the world's zero Z (help).
- It changes the list and the marks in Front and Side views (help).
- **Start value:** from the building (tried: the marks always show the height from the building). The list starts from zero in VisualARQ (tried). These are two different things. **(to confirm)** which one the list uses in the start.

## Level: states

Answers: `05-levels.md` line 116.

- A button, `Level states`, opens a dialog.
- `New state`: saves the current level state under a name. The help does not say what a state holds. The parity file says the hidden levels are kept **(to confirm)**.
- `Load`: applies a saved state to the active view.
- `Delete`: removes a saved state from the list.
- **Undo:** one step for a load.

## Level: elevation marks in Front and Side views

Answers: `05-levels.md` lines 160, 161, 162.

- Front and Side views show a mark for each level. The mark is at the right edge of the view. Its number, name and elevation come from the levels (help). The level you work on is highlighted (help).
- Tried, in Front and Right: a triangle, with the elevation above it and the name below it. A dashed line goes across the view. The mark keeps the same size on screen. None in Top and Perspective. Printing not tried.
- **Switch:** the marks can be turned on or off in VisualARQ options, under Display (help: "show the level marks in elevation views"). The parity file says the switch was not found (tried). **(to confirm)** where the switch sits in our options.
- **Editing:** the help says the marks cannot be printed or edited.
- **Start value:** on (tried).

## Level: name of the view

Answers: `05-levels.md` line 162; `00-toolbar-and-menu.md`, viewport title.

- When a level's cut plane is on in a Top view, the viewport takes the name of that level (help).
- Ours is called Top (parity). This is a difference to fix. The code should name the view after the level. As tried in VisualARQ 3.2, Set Floor Plan gave the view the name `Top - Level 00`: the name of the view, a dash, and the name of the level.
- **(to confirm)** whether a view named after a level changes when the level is renamed.

## Sections: section line menu items (add jog, remove jog, reverse)

Answers: `06-sections-and-drawings.md` lines 19, 20, 34 (more points, jogs), 72 (jogs as control points), 83 (add a jog), 90 (remove a jog), 111 (align with jogs); `00-toolbar-and-menu.md` line 260 (section line menu items).

### Add a jog

- **Command:** `SectionAddJog`. Menu entry: right-click the section line > Section > Add jog to section (help). Typed name in the help: `vaSectionAddJog`.
- **Steps:**
  1. Select a section line.
  2. Click near the line, where the jog should be. The jog goes to the nearest point of the line.
- **Result:** new jog points on the line. To see them, select the line and turn its control points on.
- **The point does not have to be exactly on the line.** The jog is made at the nearest point (help).
- **Several sections:** one section at a time (help: "Select a section"). As tried in VisualARQ 3.2, a section line selected before the command is taken at once; otherwise the prompt asks for one and accepts `_SelID`. One click adds one jog and ends the command.
- **Undo:** one step.

### Remove a jog

- **Command:** `SectionRemoveJog`. Menu entry: right-click the section line > Section > Remove jog from section.
- **Steps:**
  1. Select a section line.
  2. Click near the jog to remove. The nearest jog goes (help).
- **Several sections:** one section at a time.
- **Undo:** one step.

### Reverse viewer direction (line 21 of the table)

- **Command:** `ReverseSection` (already in the code, typed only).
- **New:** a right-click menu entry, Section cutting line > Section > Reverse viewer direction (help).
- **Also:** the control point at the arrow edge does the same (help).
- **Several sections:** the help says one. Ours takes several. Keep ours **(to confirm)**.
- **Undo:** one step.

### Control points of a section line

Five groups (help):

1. Start and end insert points (the edges).
2. Section length points.
3. Jog points.
4. Viewer position points (the arrow and depth).
5. Reference text points.

- Move, turn or change the viewer position by dragging. The changes update live (help).
- **Update:** after a change to an object, select the line or its drawing, and click the Update icon (help).
- **Only objects inside the area** set by the start, end and length points are shown in the section (help).

## Sections: section styles and arrows

Answers: `06-sections-and-drawings.md` lines 18 (section styles), 42 (style Default), 54 (style), 61, 62, 63, 64, 65, 66, 74 (place of the reference text), 57 (own parameters).

- **Command:** `SectionStyles`. Menu: VisualARQ > Section > Section Styles. Alt+Shift+Ctrl with a double click on a section.
- **List:** new, duplicate, rename, delete. Delete only when no section uses it (help).
- **Start style:** one called `Default` (tried).
- **Attributes:** layer, visible or not, text style, text height and alignment, colour, line type, print colour and width (for the line and the text) (help).

### Arrow (mark) shape

One of seven (help):

- `None`
- `Triangular` (the start value in the tests)
- `Arrow`
- `Ribbon` (vertical)
- `Ribbon` (horizontal)
- `Line`
- `Circle`
- `Block` (a block as the mark)

- **Size:** starts at 500 in the file's units (tried).
- **Offset:** starts at 500 in the file's units (tried). The offset counts for the triangle, the arrow and the ribbons (parity).
- **Filled:** on or off. Starts off, as tried in VisualARQ 3.2 with the style `Default`, whose mark starts as Triangular. Mirrored is greyed out unless the mark is a block.
- **Mirrored:** only for a block-made mark (help).

### Start and end text

- **Mark tab:** the text at the start and the text at the end of the line. Each is a separate box. Default text: `%<referenceText>%`, which means the reference typed for the section (help).
- **Start text:** starts as the reference (tried, "A").
- **End text:** starts as the reference with a `'` (tried, "A'").
- **Our code:** shows the reference at both ends. It must become two boxes.

### Reference text, place

- The reference text has its own control point (help: "Section reference text control points"). Drag it to move the text.
- **(to confirm)** whether the text moves on its own or with the line end.

### Own parameters

- The Parameters tab, as for walls (see that heading). Values are set by style and can be changed per object in the properties panel (help).

### Section styles, insert window

- The insert window for a section line shows a style list first (tried). Our window does not yet.

## Sections: section manager, Set and jogs

Answers: `06-sections-and-drawings.md` lines 111 (with jogs, align), 112 (Set).

- **Set (button in the Section manager):** the view aligns with the section, the dynamic section goes on, the display changes to `Hidden`, the view zooms: horizontally to the section width, and vertically to the objects (help). The cut plane of any level goes off (help: "Turns any Level Cut plane off").
- **Tried difference:** VisualARQ changes the display to hidden. Ours does not. The code should do this.
- **Align with jogs (line 111):** for a jogged section, the view aligns with its first piece (help: "the viewport aligns with their first segment").

## Sections: fills by section style (live section)

Answers: `06-sections-and-drawings.md` lines 124 (fill uses the section style), 130–133 (section style of an object, by layer, by object, by style, switch).

This is the look of a cut: its hatch, its outline, and its colour. The help section attributes are summed up here.

### Where the look comes from

- **By layer:** in Rhino's panel of layers. A column named Section styles has a button next to each layer. It shows `None`, or `Custom` once changed (help).
- **By object:** in the Rhino properties panel, and in its Section styles section. A drop-down offers `By Parent`, `By Layer`, `By Clipping plane`, `Custom...` (help).
- **By style:** in a VisualARQ style's Attributes tab, for walls and slabs, and for each of their layers (help).
- **Priority:** the object's choice, then its layer or its style (help: "by parent", "by layer", "by clipping plane").
- **Clippable:** the section styles can be set by the Section styles section only when `Clippable` is on (help). It does not affect objects cut by Rhino clipping planes.

### What the section style sets (help)

- Hatch: pattern, scale, angle, colour.
- Boundary (outline): shown or not, its colour, line type, print width and print colour.
- The colour behind the hatch **(to confirm)**: the parity file says the help names it for the Rhino section style.

### One switch for each object: can be cut or not (line 133)

- The closest thing in the help is `Clippable`. It turns on the section style choice for an object. **(to confirm)** that this is the switch the parity file means.

### Live section fill (line 124)

- Solids cut by a live section are filled. The fill uses the section style of the object: hatch, its scale, angle, colour, and outline (help).
- Starting look: by object, with the style's values.
- Closed meshes are filled too **(to confirm)**; no test names them.

## Sections: section view (drawing)

Answers: `06-sections-and-drawings.md` lines 158 (insert window), 203–205 (tolerances, elevation, own parameters), 220 (show projection), 226–230 (style and overrides), 236 (place of a section drawing), 237 (title place), 244 (update by selecting the section line), 254 (dashed objects).

### Command and steps

- **Command:** `SectionDrawing`. Menu: VisualARQ > 2D Views > Section View. The help name is `vaSectionView`.
- **Steps:**
  1. The insert window opens. Choose a section view style. The window is not in our code yet (parity line 158).
  2. Select the section line.
  3. Click the place for the drawing.
- **Result:** the drawing shows what the section cuts, and what is behind it, as seen from the section line. It is in the layer that is on when the command runs (help).
- **Linked:** the drawing stays attached to its section line. If the line is deleted, the drawing is deleted too (help). Ours keeps the drawing (`06-sections-and-drawings.md` line 108).
- **Print width of no print:** objects in those layers are not drawn (help).
- **Undo:** one step.

### Options and their start values

- **Title:** starts as the reference of the section line, a dash, and the reference with a `'` added. As tried again in VisualARQ 3.2, for the reference `A` the title shown is `A - A'`, with a space on each side of the dash. Ours is `A`. This is a difference to fix.
- **Section:** change the section line the drawing uses. A list of section lines (help).
- **Auto update:** when on, the drawing updates when its line moves or changes (help). Start value: **(to confirm)**. The parity file says the help calls it an option in one place and says it happens by itself in another.
- **Show projection:** when off, only what is cut is drawn: the contour and the hatch. When on, what is behind the cut is drawn too (help). Start value: on **(to confirm)**.
- **Absolute tolerance and angle tolerance:** these are the precision values. They start at the values of the document's units (help: File > Properties > Document Properties > Units). The drawing can use its own (help). Ours has none.
- **Elevation:** the drawing's position along the world Z (help). It is set by a typed number. Ours can only be moved.

### Style and overrides

- **Style window:** the section view style has attributes, view overrides and parameters (help).
- **Attributes:** the annotation and projection attributes apply to the title text (help).
- **View overrides:** replace the look of the objects in the drawing, for projection and for the cut. Each one can be `No override`, which is the start value. Then the object's own look wins (help).
- **Overrides:** colour, line type, print width for objects beyond the cut; hatch and outline for what is cut (parity lines 228, 229).
- **Undo:** one step per change.

### Place of the drawing and title (lines 236, 237)

- **Place:** the drawing has a control point at its insertion point. Drag it to move the drawing (help).
- **Title place:** the drawing has a second control point for the position of the reference text (help). Drag it to move the title.

### Update by selecting the section line (line 244)

- Select the section line, or the drawing, and click the Update icon (help). The drawing is then updated.
- **Our command:** `UpdateDrawings` already exists. Selecting the line is an extra way to pick what to update.

### Show objects above the cut dashed (line 254)

- An object with Plan visibility `Projection with Overhead` shows as dashed in a section view when it is above the cut plane (see the Display settings heading). **(to confirm)** the dashed line type and its colour.

## Sections: section view styles

Answers: `06-sections-and-drawings.md` lines 142, 144, 226–230.

- **Command:** `SectionViewStyles`. Menu: VisualARQ > 2D Views > Section View Styles.
- **List:** new, duplicate, rename, delete. Delete only when no section view uses it (help).
- **Attributes, view overrides and parameters:** as described above.
- **Start style:** a new model of VisualARQ 3.2 has one section view style, `Default`, as tried. All its view overrides start as `No override`.

## Plan view: drawing

Answers: `06-sections-and-drawings.md` lines 142, 146, 158–159 (two windows, ceiling plan), 167 (from curve, all of it), 173–181 (options and starting values), 201–205 (settings), 213–214 (plan type, scale), 235 (points of an area from a curve), 245 (select all drawings).

### Command and steps (the help way)

- **Command:** `PlanDrawing`. Menu: VisualARQ > 2D Views > Plan View. Help name: `vaPlanView`.
- **Prompts in order:**
  1. The first window: choose the Plan View style.
  2. The second window: choose the plan type (floor plan or reflected ceiling plan), and the level.
  3. Define the area:
     - `Rectangle`: click two opposite corners.
     - `FromCurve`: type it on the command line, then select a closed, flat curve.
  4. Click the place for the drawing.
- **Result:** the 2D drawing goes in the current layer. The command ends after the drawing is placed (help).
- **No print:** objects in layers set to No Print are not drawn (help).
- **Undo:** one step.

### The two windows

- Ours asks the level and the plan type on the command line. The help has two windows, one after the other. Parity line 158.
- **Start values:** Plan type `Floor` (tried). Level: none chosen before OK (tried), so the first step must choose one.

### Options and start values (parity lines 173–181)

| Setting | Start value | Note |
|---|---|---|
| Style | `Default` (tried) | a list |
| Plan type | `Floor` (tried) | `Reflected ceiling` for the ceiling plan |
| Level | the level chosen first (tried) | |
| View depth | `Level` **(to confirm)** | the four choices are in the help: `Level`, `Level below`, `Unlimited`, `No projection` |
| Cut plane elevation | the level's cut plane | or any typed elevation, measured from the world zero |
| Scale | true size (tried) | a scale factor in the help |
| Show boundary | on (tried) | |
| Auto update | off (tried) | updates the drawing when the level's name, elevation or cut plane change |
| Absolute tolerance | the document's | override possible |
| Angle tolerance | the document's | override possible |

- **Cut plane elevation as typed:** the help says the value is measured from the world's zero Z. Our code measures it from the level (`06-sections-and-drawings.md` line 211). Change to world zero.
- **Scale:** the factor the drawing is shown at. True size is the start value (tried). A typed scale is the difference.

### Ceiling plan

- Plan type `Reflected ceiling`: looking upward from the cut plane of the level, as a mirror image (help).
- Command: the same `PlanDrawing`, with the plan type changed on the second window.
- Insert from the Level manager button (see "Level: ceiling plans").

### From a curve (line 167)

1. Start `PlanDrawing`. Go through the windows as above.
2. Type `FromCurve`. Select a closed, flat curve.
3. Click the place for the drawing.
- **Refusal:** a curve that is open or not flat is refused. Message **(to confirm)**.
- **The curve's points:** a control point on each point of the curve (line 235). Points are moved with Rhino's own commands **(to confirm)**.

### Control points (parity lines 235, 236, 237)

- **Rectangle:** the control points are the corners of the area (help: "same control points as the boundary area").
- **Curve:** the same as the curve's own points **(to confirm)**.
- **Place of the drawing:** the insertion point.

### Update

- `UpdateDrawings` already exists. Auto update is an option per drawing (see above). Start: off (tried).

## Plan view: styles

Answers: `06-sections-and-drawings.md` lines 142, 226–230.

- **Command:** `PlanViewStyles`. Menu: VisualARQ > 2D Views > Plan View Styles.
- **List:** new, duplicate, rename, delete. Delete only when no plan view uses it.
- **Attributes:** annotation and projection attributes apply to the title text and to the boundary (help).
- **View overrides:** as for section views (help). Each override can be `No override`.
- **Parameters:** as for walls.

## Plan view: title and boundary

Answers: `06-sections-and-drawings.md` lines 199 (title follows the level), 227 (title attributes), 230 (own parameters), 237 (title place).

- **Title:** starts as the level's name, through `%<level.name>%` (help). Can be typed over. When it is the level's name, it follows the level's name (our code does this, parity line 199).
- **Show boundary:** on or off. Start on (tried).
- **Title attributes:** layer, text style, height, alignment, colour, line type, print colour and width (parity line 227; help: annotation attributes).
- **Undo:** one step.

## Drawings: objects above the cut, dashed

Answers: `06-sections-and-drawings.md` line 254; `01-walls.md` line 292; `03-windows.md` line 212; `04-openings.md` line 143.

- An object with Plan visibility `Projection with Overhead` and above the cut plane is shown dashed in a drawing (see the Display settings heading).
- Its look comes from the overhead display attributes in Document Properties > VisualARQ options (help). **(to confirm)** the dash style and its colour.
- A window or opening that is above the cut, and has `Projection` only, does not show in plan. Its wall shows whole there (tried, `03-windows.md` line 212).

## Drawings: select all plan drawings and section drawings

Answers: `06-sections-and-drawings.md` line 245.

- **Command:** the Select toolbar has `Select plan views` and `Select section views` (help: "select-plan-views" and "select-section-views"). Use them for this.
- **Skipped:** hidden, locked and block objects (help).
- **Undo:** not applicable; this only selects.

## Drawings: hatches by section style

Answers: `06-sections-and-drawings.md` line 253.

- Each cut part of a drawing takes its hatch, outline and colour from its section style: by layer, by object, or by style (see "Sections: fills by section style").
- Our drawing puts everything on the current layer with two line weights (parity). It must follow the section styles.

## Drawings: place, title, and the layer of the drawing

Answers: `06-sections-and-drawings.md` lines 236, 237 (see above).

- The drawing is on the current layer (help: for both plan and section).
- Objects keep their own layer, colour and line type in the drawing (help). Ours does not; this is the difference noted in the parity file (line 252).

---

## Where the help and the tries differ

What was tried in VisualARQ 3.2 counts more than its help. Where this file says otherwise, follow this list, and files 01 to 37.

1. A door or window in a wall takes one click, as tried. No second point.
2. Cut depth is in step 14 of `docs/build-order.md`.
3. A sub-level starts 1000 mm above its level, with its cut plane at 1000 mm (`36-more-on-levels.md`).
4. Flip leaves a door or window on its side of the wall, as tried.
5. Curva Lite is for Rhino 8, so ceiling plans are built.

## Summary of coverage

- **Parity files covered:** `01-walls.md`, `02-doors.md`, `03-windows.md`, `04-openings.md`, `05-levels.md`, `06-sections-and-drawings.md`, and the menu lines of `00-toolbar-and-menu.md` that touch levels, sections and drawings.
- **Not covered:** `07-slabs.md` and `08-common.md`. They need a file of their own.
