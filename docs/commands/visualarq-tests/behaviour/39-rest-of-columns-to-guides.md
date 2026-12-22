# Rest of the columns to guides

Written on 20 December 2026 from VisualARQ's public help, in our own words. It answers the lines marked **missing**
(or thin) in `docs/parity/09-columns.md` to `18-guides.md`. Each subject names the parity file and the lines it
answers. Points marked **(to confirm)** are not settled by the help; they must be checked in VisualARQ before the
code agent relies on them.

Left out here, because they wait on OPO or are later work: Grasshopper styles (all objects), spiral stairs, balanced
stairs with winders, the railing rail placement and margin settings, the railing opening under the top rail, railing
glass or mesh infill, curtain wall empty cells, a panel of another material for all cells, division type 5, gaps
between panels, a sloped or leaning curtain wall end, a column end that follows a sloped top, the steel section library,
and roofs from surfaces. Items that are already described elsewhere are only pointed to. IFC export is in `33`.

---

## Style window, shared by all objects

Answers: `09` lines 153 to 163; `10` 150 to 159; `11` 168 to 177; `12` 146 to 155; `13` 154 to 163; `14` 167 to 176;
`15` 121 to 126; `16` 118 to 120; `17` 142 to 146; `18` 127 to 131.

- **Where:** the style window opens from the style command of each object, and from its style properties.
- **Buttons:** New, Duplicate, Rename and Delete are at the top of the window. The same four are in a right-click
  menu on a style name. Delete works only on a style that no object in the file uses; otherwise one message says so.
- **Layout:** the styles are listed at the top left. The settings of the chosen style, or of one of its parts, are on
  tabs on the right.
- **Picture:** a small picture of the style, in plan and in 3D, can be turned, zoomed and clicked. The part that is chosen in the tree
  is lit up in it, and one button above the tree switches it between 3D and plan, as tried in VisualARQ 3.2. **(to confirm)** The
  help does not say whether the click picks a part. We first build only a live picture that updates as values change.
- **Parts:** a style is made of parts (for example a coating, or a rail, post and baluster). The parts are listed as a
  tree under their style. Right-click a style or part to add a part (New, then the kind), or to delete one. Delete also
  works from the Delete button. Two arrow buttons above the tree move a part up or down in the list, as seen in VisualARQ 3.2. The
  first part cannot go up and the last cannot go down.
- **Changes:** a change to a style applies to every object that uses it, at once.

### Attributes of a style and of its parts

- The help names these attributes: layer, visibility, text style, dimension style, colour, line type, line print width
  and line print colour (tables); display colour, line type and scale, print colour and print width (other objects);
  the section style, meaning the fill and the outline where the object is cut; and a render material (stairs, railings,
  curtain walls).
- Each attribute of a style or part can come from one of four places: the object itself, its parent (the style), the
  layer, or the projection. The rule is in `31`.
- Each kind of part can go on its own layer. Stair treads, risers and the slab each take their own material, layer and
  colours, if the style sets them apart **(to confirm)**.

### Parameters tab

- Each style window has a Parameters tab where you add your own fields and give them values by style. Values can be
  overwritten by object in the properties panel. The rules are in `32`.

---

## Long right-click and the shortcut list, shared

Answers: `09` lines 234, 237, 238; `10` 183, 186, 187; `11` 232, 235, 236; `12` 230, 233, 234; `13` 272, 275, 276;
`14` 196, 198, 199, 200; `15` 188, 191, 192; `16` 144, 147, 148; `17` 240, 243, 244; `18` 160, 163, 164.

- A long right-click on an object adds the object's name to Rhino's menu, as `25` says. The entries are: Properties
  (opens the properties panel for that object), and Style Properties (opens its style window with that style selected).
- The Style Properties entry does the same as Alt, Shift or Ctrl with a double-click on the object (see `25`).
- Under the same entries there is a `More...` button with these shortcuts: delete, duplicate, isolate, hide, lock, control points on, flip (where the object has a direction), select (the
  same kind), update, style, and properties. Each runs on the one object, or on the selection, at once.
- The list is the same for every object kind. Items that the object cannot do are left out of the menu, not shown
  dead. **(to confirm)** The help lists none of these shortcuts. They follow the rule that our other objects already use.

---

## Select all of this kind, shared

Answers: `09` 239; `10` 188; `11` 237; `12` 235; `13` 277; `14` 201; `15` 193; `16` 149; `17` 245; `18` 165.

- Each kind has a button and a menu line: Select columns, Select beams, and so on. The command picks every object of
  that kind in the file, and nothing else. It is the same for each kind; `24` gives the rule.
- It skips hidden and locked objects, and objects inside a block, as the parity line says.
- Undo is one step.

---

## Isocurves and plan visibility, per object

Answers: `09` 134 to 136; `10` 131 to 133; `11` 137 to 139; `12` 124 to 126; `13` 132 to 134; `14` 125 to 127.

- The rules for both are in `31` (sections Isocurves and Plan visibility). This subject lists what each object must
  offer.
- **Plan visibility** is a choice for each object, with three values: hidden, projection, or projection with what is
  overhead. It starts as projection, as tried in VisualARQ. Curva Lite now uses one fixed rule for every object. Each
  object needs its own setting in the properties panel, and the style can give a start value.
- **Isocurves**: a switch on or off, and a density. The switch starts off and the density at 0, as tried in VisualARQ 3.2 with a
  column.
  Density is a whole number of lines per object in the 3D view **(to confirm)**.

---

## Insert mark and insertion point, columns

Answers: `09` lines 96, 127, 128, 129, 259, 260.

- **Insert mark**: a mark in plan only, at the alignment point. Choices: none, triangle, axes, or circle. It starts as
  triangle, as tried in VisualARQ 3.2 (`09` line 96). There is no setting for its size there. No mark showed at all for a column of
  500 x 500 mm with the triangle or the circle: not in a floor plan view with the cut on, nor in a plan drawing. When it shows, and how
  large it is, is still **(to confirm)**.
- In the properties panel the mark is a list in the Location group. In the plan drawing it is drawn in the same way, as
  described in `31` and `34`.
- **Insertion point, picked**: in the Location group, a Point button. Pick a new point in the model. The column moves so
  that the same alignment point sits on the new point. Undo is one step.
- **Insertion point, coordinates**: X, Y and Z fields in the same group, showing the point in world coordinates. Typing
  a value moves the column to that point. Z moves the whole column: base and top go up together and the height stays, as tried in
  VisualARQ 3.2.

---

## Column profile sizes and coating

Answers: `09` lines 125, 168, 169, 170, 260. (Several sizes per style are also in `34` item 6.)

- A column style can hold more than one size of its profile. In the insert window or the properties panel, the Profile
  list shows these sizes, plus `Other`. Choosing `Other` shows the typed numbers of the object.
- A change to a size changes every object that uses it. Deleting a size leaves `Other` with the same numbers.
- Starting size: a new column starts with `Default`, the only size of the first style, as tried in VisualARQ 3.2. Ours starts with the
  first size of the style.
- **Coating**: a column can have one coating component, added or deleted from the style at any time. Its only
  setting is its thickness, typed in the Geometry tab. It starts at 20 mm, as tried in VisualARQ 3.2. It goes around the profile on all
  sides, so a column of 500 x 500 mm becomes 540 x 540 mm, over the whole height. In 3D it is a solid of its own.
- In plan, a coating is drawn as a ring outside the profile, with a line on both sides, as tried there. It has its own attributes and
  section style, which start as those of the style.

---

## Column blocks, 2D and 3D

Answers: `09` lines 75, 76, 77.

- A column style can use two blocks: a 3D block for the model view and a 2D block for plan.
- The two checkboxes that turn each block on are in a Blocks tab. They are active only when the file has a block.
- If only a 3D block is set, the plan shows the real cut of that block at the cut plane height of the level.
- If only a 2D block is set, the 3D view uses the column's own profile and size from the style.
- The rules for what is drawn when the object is cut by the level are in `34`.
- A style made by Grasshopper is left out here.

---

## Profile Manager and profiles from curves

Answers: `09` lines 26, 27, 211 to 226; `10` line 24. (The basic rule is in `24`.)

- Profile from Curve: button on the Tools toolbar, left click. The right click opens the Profile Manager. The menu has
  both entries under Profile.
- It needs one closed, flat curve. It makes a profile with that outline.
- A name that is already taken asks the user: change the new name, or replace the old profile.
- It works for columns, beams, doors, windows, openings, railing parts, and curtain wall frame, mullion and support parts.
- The Profile Manager is a window with a list of profiles and a picture of the chosen one.
- New profile: adds a profile that starts as a rectangle, with its sizes typed.
- Duplicate: copies the chosen profile under a new name.
- Rename: changes the name, if it is not taken.
- Change geometry: pick another closed curve, and the profile takes its outline.
- Extract curve: puts the outline back into the model as a curve, at a point the user picks, so it can be edited. The
  profile itself is not changed.
- Types: tick for which kinds of part the profile is offered: beam; column; railing rail, post or baluster; door; window;
  curtain wall frame, mullion or support.
- Delete: only when no object uses the profile. Otherwise one message says so.

---

## Column Extend and Unextend, and the same for curtain walls

Answers: `09` lines 23, 24, 97, 98, 99, 197 to 202. For curtain walls see below, under Curtain walls.

- **Command**: `ColumnExtend`. Toolbar: Columns, one button Extend, one button Unextend. Menu: Column, then Extend and
  Unextend.
- **Steps**: 1) pick the columns; 2) the command line asks the direction, with the option `Top` or `Bottom`. Top is the
  start value, as tried (`09` line 97); 3) pick the boundary objects: a surface, polysurface, wall, stair, slab or roof;
  4) Enter or right click ends and applies it.
- **Result**: a column stops at the boundary surface and takes its shape. If the boundary covers only part of the column,
  only that part extends, and the rest keeps its height.
- **Several objects**: all selected columns extend to the same boundary objects. Undo is one step.
- **Unextend**: option `U` in the Extend command, or the Unextend button. Pick the columns, then the boundary objects or
  the option `All` (all boundary objects of the column). Enter applies it. Undo is one step.
- **Link**: when the boundary changes, the column top or bottom follows at once. When the boundary is deleted, the link
  ends, and the column keeps its last height. This is as in `23`.
- **Refusal**: if no boundary covers any column, nothing changes, and one message says so **(to confirm)**.
- A sloped top of the covering object waits on OPO (`09` line 197).

---

## Beam: path and points in the panel

Answers: `10` lines 118, 123, 124.

- **Profile**: choose one of the sizes of the style, as for columns above.
- **Path curve**: a Curve icon in the Location group. Pick a new open curve in the model; the beam takes its path. The
  curve must be open **(to confirm)**. A closed curve is refused with one message.
- **Start and end**: a Point icon picks a new start or a new end point. The beam takes the new point and keeps its
  direction. Undo is one step.

---

## Beam: line hidden at walls, slabs and roofs

Answers: `10` line 202.

- A beam hides its own line where it touches a wall, a slab or a roof, when both have the same section style.
- Where the styles differ, the line is drawn as before.
- This rule is the same as for walls and slabs. Ours applies it only between beams now; it must also apply to the
  other objects.

---

## Stair: first step number

Answers: `11` lines 98, 133.

- The number of the lowest step in the plan. It is an object setting, typed in the Steps group.
- It starts at 1. The step numbers go up from there, from the start of the stair, as tried in VisualARQ 3.2 with a straight
  stair of 15 risers: a plan drawing showed 1 to 7, the steps below the cut plane.
- The number of each step is drawn in the plan, with the text style of the Rhino annotation style.
- Only a whole number is allowed. Other input is refused with a message **(to confirm)** the range.

---

## Stair: slab thickness at the top and at the bottom

Answers: `11` lines 134, 135.

- Two thicknesses in the Slab group of the object properties: at the top, where the stair lands on a floor; and at the
  bottom, where the stair starts from a floor.
- They change the thickness of the stair slab at those ends, so that it fits the thickness of the floor slabs there.
- The values are typed. Both start at 0, as tried in VisualARQ 3.2.
- The slab thickness of the style is set in its Geometry tab, when the Slab component is chosen.

---

## Stair: clearance contour inputs

Answers: `11` line 100. The command and its rule are in `34` item 10.

- Command: `StairClearanceContour`. Menu: Stair, then Clearance Contour. Toolbar: Stairs.
- Steps: 1) pick the stair; 2) type the clearance height; 3) type the slab thickness to keep the height from.
- The curve is drawn on top of the stair height.
- The clearance height and the slab thickness have no starting values: both have to be typed, as tried in VisualARQ 3.2. See `34`.

---

## Stair: materials and layers of the parts

Answers: `11` lines 174, 176, 188.

- A stair slab, its treads and its risers can each have their own material, layer and colours, as the style part sets.
- Each part has its own section style and fill where it is cut. In VisualARQ 3.2 the parts of railings and the coating of columns have
  this and start with that of the style, as tried. Those of stairs were not looked at.
- Render material is an attribute of each part.

---

## Railing: parts of the style

Answers: `12` lines 157, 169, 170, 173.

- A railing style has three kinds of part: rail, post and baluster. Each has a Location, a Geometry and a Profile.
- **Add and delete parts**: parts can be added or deleted at any time from the style. A railing can have any number of
  rails. A post or baluster can be left out. With one of each in the style, the menu of VisualARQ 3.2 still offers another rail, post
  and baluster, as seen there.
- **Orientation on a slope**: the profile of a rail is either square to the rail (Aligned), or upright (Vertical). It starts as
  Aligned, as tried in VisualARQ 3.2.
- **End cut** of a rail: Square or Plumb. It starts as Plumb, as tried in VisualARQ 3.2, with a margin of 0.
- **Corner where the slope changes**: a rail has joints. On a plane path the choices are None, Break or Miter. On a path
  that leaves the plane the choices are None, Break, Miter or Flat. The first starts as Miter and the second as Flat, as tried in
  VisualARQ 3.2.
- The corner shape in plan (none, break or mitre) is already marked as a difference in `12` (corner in plan). It is not
  part of this subject.

---

## Curtain walls: from surfaces

Answers: `13` lines 81, 82, 96.

- **Button**: From Surfaces, on the Curtain walls toolbar, and in the menu Curtain Wall, then From Surfaces.
- **Option**: `FromSurfaces` in the command line. It is used like `FromCurves`.
- **Steps**: 1) pick one or more surfaces; 2) the insert options can be set before or after the pick. Each surface gives
  one curtain wall.
- **Refuse**: a surface that lies flat on a world horizontal plane is refused, with one message. VisualARQ 3.2 makes nothing and says
  nothing, as tried once, so the message is our choice.
- Curved surfaces may give imprecise results, the help warns. VisualARQ 3.2 says nothing when one is picked, as tried: a whole cylinder
  gave only a broken piece of 20 mm. We say in the message that a curved surface was picked, which is our choice.
- Only upright rectangular surfaces are built now. Other shapes wait on OPO (`34` item 7).

---

## Curtain walls: cell division types

Answers: `13` lines 173, 180, 181, 182, 183.

- **Type 1, fixed number of cells**: keeps the number of cells when the wall is extended to a surface. When it is off,
  the cells repeat, or are reduced, over the new height of the wall. Needs Extend (described above).
- **Type 3, horizontal division** and **Type 4, vertical division**: each makes two cells by default. A cell can be
  divided again, horizontally or vertically. Add another part with Right-click on a cell, New, then the kind of cell.
- Each new part takes the division `None` (one panel) until a division is set.
- A part can be sized as a percentage of its parent, or as a real length. The choice is per part.
- A cell can only have a fixed width or height if its parent cell also has a fixed size. Otherwise this is refused,
  with the message the help gives in its note.

---

## Curtain walls: infill, another style inside a cell

Answers: `13` line 192.

- The infill of a cell has three kinds: Single Panel (a glass panel), Empty (waits on OPO, `13` line 193), and Curtain
  Wall.
- Curtain Wall: the cell holds another curtain wall style. The style is picked from the list of the file.
- The panel thickness of the infill applies to the panel.
- A panel thickness of 0 is drawn as one surface. It is the start in VisualARQ 3.2, as tried, so ours must accept it.

---

## Curtain walls: supports

Answers: `13` lines 220 to 223.

- A curtain wall style can have any number of Support components. Each is either vertical or horizontal. To get both,
  add two Support components.
- **Apply to**: where supports stand: at the start, at the end, and in between (middle supports). Each can be ticked
  separately.
- **Placement**: an offset from the panels, along the wall (longitudinal) and across it (transversal).
- **Profile**: as for other parts, with a profile, a rotation and its sizes.
- Start values are not known: the first curtain wall style of VisualARQ 3.2 has a cell, a frame and mullions and no support,
  as tried, and adding one was not tried yet **(to confirm)**.

---

## Curtain walls: lean the top

Answers: `13` line 241.

- The start top control point is used to move the top horizontal edge, so the wall leans to one side.
- It works only on walls with a straight path. On a curved path, the control point is not shown **(to confirm)**.

---

## Curtain walls: extend and unextend details

Answers: `13` lines 26, 27, 97, 98, 260 to 264.

- Commands and options are the same as for columns (described above), with the object curtain wall.
- Extend to a level top is ours to do (a level, not a sloped top). Extend down to what is below is the same rule.
- The edge follows by itself when the other object changes, as for columns.
- Unextend, with chosen objects or with All.
- Only the covered part extends. This needs a step in OPO (`13` line 262), so that part waits.

---

## Roofs: buttons, toolbar and menu

Answers: `14` lines 13 to 23.

- **Roof button**, left click: makes a roof from a boundary, as the default way. It is on the Objects toolbar.
- **Right click** on the same button: Roof styles **(to confirm)**. The help says right click, with a long click for the
  styles.
- The Roofs toolbar holds one button for each way of making a roof, and each edit: Roof, From Curve, From Surface, Add
  Boundary, Subtract Boundary, Explode to Roof Slabs, Change Slope Angle.
- Menu Roof: the same items. The command for roof styles is `RoofStyles`.

---

## Roofs: several in one command, and the ways of making them

Answers: `14` lines 45, 46.

- **Several roofs**: the command stays open until Enter or the right click. Each roof is drawn as the last one ends.
- **Live preview**: the roof is drawn on the screen while the corners are moved. The help does not name it; our other
  objects have it, so it is required here **(to confirm)**.
- **Four types**: gable (two slopes), hip (three or more), shed (one slope), and composite (made from a surface).
- **From boundary**: pick two opposite corners. For a shed roof the first corner is the lowest.
- **3Point**: option in the command line. Pick a start edge point, an end edge point, and a point for the width.
- **From Curve**: pick one or more flat, closed curves. Each becomes the start boundary of a roof.
- **From Surface**: pick one or more surfaces of any shape. The roof is of type composite, and cannot be changed to a
  shed, gable or hip roof later.

---

## Roofs: Add Boundary and Subtract Boundary

Answers: `14` lines 211, 222, 233, 243 (the buttons) and 25 (for the rules, see below).

- **Add Boundary**: the command `RoofAdd`. Pick a roof, then a closed, planar curve. The roof takes the silhouette of the
  curve added to its shape. The curve need not lie in the roof plane.
- **Subtract Boundary**: the command `RoofSubtract`. Pick a roof, then a closed, planar curve. The roof loses the
  silhouette of the curve. The same rule for the plane.
- Both are one undo step each.
- Each needs its own button and menu line on the Roofs toolbar and the Roof menu.

---

## Roofs: Explode to Roof Slabs

Answers: `14` lines 233, 243.

- Command `RoofExplode`. Pick the roof. The roof is divided into one roof slab for each slope, and each can be edited on
  its own.
- The help says a copy of the original roof is made in the same place. Whether the original stays or is removed is
  **(to confirm)**.
- Undo is one step.

---

## Roofs: Change Slope Angle

Answers: `14` lines 211 to 243 (button and menu).

- Command `RoofChangeSlopeAngle`. Pick the roof. Enter the new angle in degrees. All slopes take it.
- Each slope can also be set on its own in the properties panel.
- Undo is one step.

---

## Roofs: settings of the insert and of the properties

Answers: `14` lines 109, 111 to 113, 121 to 127, 152, 153, 159, 160, 161.

- Insert options: Style, Slope angle, Edge cut (Flat, Plumb or Square).
- Properties: Name, Description, Style from the file list, and Tag (the text a tag shows).
- Type (hip, gable or shed, shown only), Height (gable and shed; changing it may change the slopes), Axis angle (gable,
  in the XY plane), and Top cut height (hip, the height where the hip is flattened).
- Slopes: one global value, or one value for each slope.
- Alignment: Top, Center or Bottom, relative to the boundary curve.
- **Link to level** and **Link to guides**: work as for slabs.
- **Section attributes of one object**: the fill and outline where cut, for this roof. **(to confirm)** the help gives no
  detail, so no test sets it yet.
- Parameters: own fields, as in `32`.
- IFC export: left out, see `33`.

---

## Roofs: the roof style window

Answers: `14` lines 163 to 176.

- The window is the style window, shared, above. It lists all roof styles of the file.
- A change to a style applies to every roof that has it.
- A button opens the slab style of the roof, to change its layers.
- The number of layers and their thickness are shown in the style, with the total.
- Attributes by style and by layer: layer, visibility, material, colour, lines and section style.
- A picture of the style, in plan and in 3D.
- Grasshopper roof styles are left out.

---

## Roofs: properties, style and tags

Answers: `14` lines 194 to 201, 259, 261, 268.

- Opening the properties of a roof works like the other objects: double-click, or the menu or button, then pick. There
  are no roofs in Curva Lite yet, so this is a rule to build with them.
- Opening the style: Alt, Shift or Ctrl with a double-click (`14` line 198). The long right-click entries are shared.
- Skylights: a window cut in a roof slope. This is in `29`. With roofs switched on in the style, a window drawn in the
  slope lies in the roof and cuts it.
- Tags and tables list roofs. The tag fields for a roof are name, tag, style, area, thickness and volume **(to confirm)**.
- Roofs above the cut show as overhead lines in plan, by their plan visibility (`31`).

---

## Spaces: style window and label

Answers: `15` lines 110, 121 to 126, 133.

- The space style window is the shared style window above. Its label settings are: Design (border, pattern below the
  label), and Contents.
- **Contents** is a text with fields. A field is written as the name of the value in a percent sign form, for example the
  area, perimeter, height or volume. Our own fields from the object or the style are written in the same form
  (see `32`).
- A value of 0 in the label means the room was not fully enclosed. The area cannot be worked out.
- The decimals in a label follow the document's display precision.
- Boundary: shown or hidden in plan view, and separately in 3D views.
- Attributes: the Spaces layer, its visibility, and the model scale of the text **(to confirm)**.
- Area type: Usable (area of the room inside its walls) or Built (area inside the outer limits). The type is set when the
  space is made, and changed only by making the space again.
- Height: the height of the level where it is made (3 m with no level or only one level). It can be set per space.
- Right-click, shortcuts and Select all are shared (above).

---

## Tags: style window and label

Answers: `16` lines 93 to 107, 118 to 120, 123, 128.

- The tag style window is the shared style window above.
- **Shapes**: Rounded, Rectangular or Hexagonal. A shape from one's own block is left out until later.
- **Label contents** of a tag style: common properties, own fields of the object, and own fields of the style. The syntax
  is the same as for spaces.
- **Tag contents** on a tag: the same rule. A line break is written as `\n`. Any other text can be added.
- **Own fields of the object**: written with the name of the field. A value of an object with no data shows an empty
  label.
- **Own fields of the style**: written in the same way, through the style.
- Grasshopper parameters are left out.
- Attributes: the Tags layer, its visibility, and the display colour, line type and scale, and print colour and width of
  the layer (shared).

---

## Tables: attributes and style values

Answers: `17` lines 143 to 146, 155, 165, 166, 195.

- **Attributes of a table style**: layer and visibility (the placed table goes on one layer), text style and dimension
  style (we have only `Text height (mm)` now), and line type, line print width and line print colour.
- **A value from one style only**: when a field is linked to a parameter that only one style has, first pick the object
  type, then the style, then the parameter. Grasshopper style values are left out.
- **A value from your own fields**: a field may read a field of the object, of its style, or of the document properties.
- **Total border**: a border can be drawn round each cell with a total, in 2D tables.
- Roofs, furniture and elements are not in tables yet (see `19`).

---

## Tables: properties of a placed table

Answers: `17` lines 90, 92.

- A placed table has a Name, a Description, a Style from the file, and a Dynamic switch (see `17` and the table
  command).
- The Description is a text for notes. It is kept with the table and shows in the table report.
- A page for a placed table in Rhino's Properties panel shows these items. We have none yet; the panel is the place
  to change it.

---

## Tables: the Table Report panel

Answers: `17` lines 122, 126, 132, 228.

- **Filters**: the Filters dialog can leave out objects by level, style and layer. The Apply button shows the result
  while the dialog stays open. OK closes it and applies it.
- **Double-click an empty place**: nothing is selected or changed (no object lights up).
- **Right-click a row**: a menu with Insert table, Export table, Add, Remove, Zoom, Select, Unselect, Clear selection,
  and Edit style. Each runs on the table or the row, as its name says.
- **Export from a placed table**: the right-click menu of a placed table has Export table. It opens the export options
  (units shown or not, decimal separator: comma or dot), then the file type (XLS or CSV). Export is a copy. It does not
  update when the table changes; export it again.

---

## Guides: grid style and the rule of snapping

Answers: `18` lines 84, 132, 151.

- **Grid style**: the grid is made with a chosen guide style. The help does not say how the style is chosen **(to
  confirm)**. Proposal: a list in the grid settings, with the last style used as the start value.
- **Snap radius**: how near an object has to be to a guide to snap to it and be linked to it. The help gives no start
  value. Ours is fixed at 1 mm today. It becomes a setting of the guide style. In VisualARQ 3.2 it starts at 0.001 in the
  units of the file, as tried in a file in millimetres. The view starts as On CPlane's elevation, with Draw on top of objects
  ticked. The label starts horizontal, at both ends, in a rounded shape.
- **Guide style window**: the view, the label and the shape, as below.
- **View**: one of four: Invisible (hidden); On every level's elevation (shown on the CPlane of each visible level);
  On CPlane's elevation (shown only on the current CPlane); Draw on top of objects (shown in front of objects, even when
  behind them).
- **Label**: alignment (Horizontal, Vertical or Aligned), text location (At both ends, At curve start, or At curve end),
  and a shape of the label boundary: None, Rounded (capsule), Rectangular, or Hexagonal.
- **Guide plane with its points**: when the control points of a guide are on, its upright plane shows as well.
- Layer Guides, display colour, line type and scale, and print colour and width: shared (see above).
- Roofs, furniture, elements and annotations are not in guides yet: see `14` and `19`.
- Guide grid: see `34` item 4, and `18`.
