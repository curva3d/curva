# More ways of making objects

From VisualARQ's public help, read on 15 December 2026. Spiral stairs, the clearance contour, curtain walls from surfaces, the window
for spaces and the grid of guides were tried in VisualARQ 3.2 that day, the rest not yet. Points marked **(to confirm)** are our
reading. The help names almost no starting values. Those marked **(to confirm in VisualARQ)** are ours until then:
VisualARQ's value wins wherever we can find it.

The ways of making columns, beams, stairs, railings, curtain walls, spaces and guides that Curva Lite does not have yet. What
stays the same is in descriptions 10, 12, 13, 15, 16 and 19. Every way also gets its button and menu line (description 25),
and the insert window with its last settings.

## In order of importance for an architect

| | What | Can be built |
|---|---|---|
| 1 | Spiral stairs | Waits on OPO |
| 2 | Spaces: the name of each room at once, and one at a time from curves and surfaces | Now |
| 3 | Curved beams, railings and curtain walls | Waits on OPO |
| 4 | Guides along curves, labels from the first one, and a grid that is set while it is drawn | Now |
| 5 | Stairs with winders instead of landings | Simple ones now. Balanced ones follow after library issue 146. |
| 6 | Several sizes in a style of columns and beams, and the standard steel sections | Now |
| 7 | Curtain walls from surfaces | Upright rectangles now. Others wait on OPO. |
| 8 | One railing after the other in one command | Now |
| 9 | Another path or other end points, for an object that is there | Now |
| 10 | Clearance contour of a stair | Now |
| 11 | Profiles of one's own | Waits on OPO |
| 12 | Columns from blocks | Now |
| 13 | Landings in a straight flight, and round ones | Waits on OPO |
| 14 | Styles made with Grasshopper | Later |

# What can be built now

## Spaces: each room with its name

Now the settings are in the panel from the start, and a name stays for the next room.

**From a point**

1. Start `Space`.
2. Click inside a room. Its hatch and label show.
3. A small window opens at the cursor: `Name`, `Area type`, `Style`. Type the name. Enter or OK makes the space.
4. Click in the next room, and so on. Enter, Esc or a right click ends.

- Cancel in the window leaves this room out; the command goes on. In VisualARQ 3.2 Cancel after a curve ended the command, as tried
  once, so going on is our choice.
- In a script there is no window: the options on the command line count.

**From curves, from surfaces.** Options `FromCurves` and `FromSurfaces`.

1. Pick one closed, flat curve, or one flat surface.
2. The same small window opens. OK makes the space.
3. Pick the next one, or Enter to end.

Several curves at once, with the same name, stays possible: select them in a window before Enter **(to confirm in
VisualARQ)**. All get one name then.

| Setting | Starts as |
|---|---|
| Name | Empty. VisualARQ 3.2 has `New space` each time, as tried |
| Area type | Usable at first, then the last one. VisualARQ 3.2 starts with Usable each time, as tried |
| Style | The last one |

## Guides from curves, and the grid

**From curves.** Option `FromCurves` of `Guide`.

1. Select one or more flat curves of any shape. Enter.
2. Type the label of the first one. The next free label is offered. Enter.

- One guide for each curve, not for each straight piece. The labels count on in the order in which the curves were picked: 1,
  2, 3 or A, B, C or G3, G4, G5.
- **A curved guide** keeps the shape of its curve. Its labels are at its ends, and `Along the guide` follows the direction
  there **(to confirm)**.
- A closed curve gets one label, at its start. In VisualARQ 3.2 a circle gave no guide at all, in two tries, so this is our addition.
- Objects are on a curved guide when their path lies on it. A column needs only its point. When the guide moves, they go
  along.
- In an elevation a curved guide does not show: only guides that run straight away from the viewer do **(to confirm)**.
- A curve that is not flat is skipped, and one message says how many.

Curva Lite draws guides itself, so curved ones do not wait on OPO.

**A grid.** Command `GuideGrid`.

1. Click the first corner.
2. The grid shows between that corner and the cursor. Set the options; the grid follows.
3. Click the other corner.

| Option | Meaning | Starts as |
|---|---|---|
| `Rows` | Number of guides in the Y direction | 4, as tried in VisualARQ 3.2 |
| `Columns` | Number of guides in the X direction | 6, as tried |
| `FirstColumn` | Label of the first column. VisualARQ: `LabelU` | A, as tried |
| `FirstRow` | Label of the first row. VisualARQ: `LabelV` | 1, as tried |

- The options are there at both corners. Ours has them only at the first one now.
- The style and other settings of the guides are in the insert window.
- The last numbers are offered the next time. The labels of a second grid go on from the first: after A to F and 1 to 4 come G and 5, as
  tried. The letter I is not left out.
- Guides run 1 m past the grid at both ends, as tried.

## Stairs with winders

A style of stairs has a `Type`: `Landings`, the start, or `Winders`. VisualARQ calls them Default and Balanced.

Build this now, with the simple winders that OPO has. Balanced ones follow when library issue 146 is done.

1. Choose a style with winders.
2. Draw the stair as in description 12: the foot, then the end of each flight, then Enter.

- Where the stair turns, steps fan out around the inner corner. There is no landing.
- The turn uses up some of the steps. The number of steps and the height stay as they were typed.
- VisualARQ measures the tread on the middle of every step, also of those in the turn. OPO now divides a turn evenly along
  its outer edge, so the steps there are not all equally deep in the middle. The help text of the setting has to say so until
  OPO can balance them.

| Setting | Where | Starts as |
|---|---|---|
| Type | Style | Landings **(to confirm in VisualARQ)** |
| Steps in a turn | Style. Ours only: OPO takes 2 to 6. | 3, as in OPO |

**One turn different from the others.** In the properties of a stair that is there, each landing has its own `Type`: landing
or steps. It starts as the style says. The help has this only in the window of the object, not in the panel. OPO can do it
for the first four turns.

The comfort rule also looks at the narrow ends only when a rule for them is agreed. Until then the panel shows no note about
winders.

## Several sizes in a style, and steel sections

**Sizes**

- A style of columns or beams has a list of sizes of its profile: add, change, delete. At least one.
- While placing, and in the properties, `Profile` offers these sizes, with `Other` at the end. `Other` opens boxes for this
  one object, with all sizes of the profile: width, depth, web, flange, wall.
- A new object starts with the first size of its style **(to confirm)**.
- The rules for changing and deleting a size are those of doors (description 29).

**Steel sections**

- The list of profiles in the style has ready European and North American sections by name, such as IPE 270. Choosing one
  fills in its sizes.
- The full list is to be looked up in VisualARQ. Ours starts with IPE, HEA, HEB, UPN, equal and unequal angles, and round and
  square tubes, from sources with a free licence. W, C, L and HSS follow.
- OPO has the shapes: I section, channel, angle, and hollow sections. It has no rounded inner corners, so area and volume are
  a little less than in the tables. The name goes along as `profile_name`.
- OPO's column has no channel and no angle, only its beam has. Library issue 149 asks for them.

## Curtain walls from surfaces

1. Start `CurtainWall` and choose `FromSurfaces`.
2. Select one or more surfaces. The curtain walls show at once, and follow the settings in the insert window.
3. Enter makes them.

- The curtain wall stands where the surface is, with its length and height. Its height is then its own, not that of the style.
  Tried in VisualARQ 3.2 once: a surface 2000 mm high gave 2000, not 2700. The frame reached 20 mm past the edge of the surface.
- The surface stays in the model, as tried there.
- A surface that is selected before the command is used, as tried there.
- The outer side is the front of the surface **(to confirm)**: the first style there is the same on both sides.
- A level surface is refused, as in VisualARQ.

| Surface | Now | Later |
|---|---|---|
| Upright rectangle | One curtain wall | |
| Upright, another outline, such as a gable | Skipped, with a message | The outline of the surface. Waits on opo issue 67 |
| Leaning | Skipped, with a message | Leans like the surface. Waits on opo issue 67 |
| Curved | Skipped, with a message | Waits on OPO issue 65. VisualARQ says that its own result may not be exact. |

## Railings one after the other

After Enter, the command asks for the start of the next railing, until Enter or Esc. Ours ends after the first one now. All
railings of one command are made one by one, so undo takes back one at a time. As tried in VisualARQ 3.2 by clicks in the
view, this is not what VisualARQ does: after the second point it asks for more points of the same railing, with Undo as an
option, and Enter ends the railing and the command together. One undo then takes the railing away. So ours, which ends after
the first railing, already matches VisualARQ, and the paragraph above is our own wish, not VisualARQ's behaviour.

## Another path or other end points

In the properties of one object, with a small button beside each line:

| Object | Lines |
|---|---|
| Beam, railing, curtain wall | Path: pick another curve. Start point and end point: click a new place. |
| Column | Insertion point: click a new place, or type X and Y |

- **Path:** the object takes the shape and place of the curve. Style, settings and tags stay. The curve stays too, and the
  object does not follow it.
- A beam or curtain wall takes one straight line; a railing takes any open curve of straight pieces. Curved ones come with
  curved paths.
- **Start or end point:** the other end stays. For a railing, only that end moves.
- It is what dragging a control point does, but with Rhino's snaps and typed numbers.

## Clearance contour of a stair

Command `StairClearanceContour`. It gives the outline of the hole that a stair needs, to use on any slab.

1. Select a stair.
2. Type the free height above the steps. Enter.
3. Type the thickness of the slab above. Enter.

A closed curve appears at the height of the top of the stair, on the current layer **(to confirm)**. It does not follow the
stair. `SlabSubtract` can cut a slab with it.

| Option | Starts as |
|---|---|
| Free height | Nothing: it has to be typed, as tried in VisualARQ 3.2 |
| Slab thickness | Nothing: it has to be typed, as tried there |

The hole is the same as that of `SlabSubtractStair` with those numbers. A stair that is so low that it needs no hole makes no
curve and says so.

## Columns from blocks

A column can look like anything that was drawn as a Rhino block.

1. Draw the column in 3D, and its plan in 2D. Make a block of each.
2. In `ColumnStyles`, make a style and choose the blocks: one for the model, one for the plan, or only one of them.
3. Place it as any other column.

| Blocks | Model | Plan |
|---|---|---|
| Both | The 3D block | The 2D block |
| Only 3D | The 3D block | The real cut through it, at the cut height of its level |
| Only 2D | The column with the profile of the style | The 2D block |

- Both ticks are off at the start. They can only be set when the file has a block.
- The base point of the block stands on the insertion point **(to confirm)**. Alignment and offset count from there.
- Turning and mirroring work. Height and profile do not change the block **(to confirm)**.
- Changing the block changes all its columns.

The same work serves furniture and elements (description 21), and doors and windows from blocks (descriptions 29 and 30).

# What waits on OPO

Curva Lite does not offer these before OPO can make them. The steps are here so that the wishes to OPO can be checked against
them.

## Spiral stairs

Library issue 146.

As tried in VisualARQ 3.2:

1. Start `Stair` and choose `Spiral`. The insert window now also shows `Turning angle` and `Radius`.
2. Click the centre.
3. Click a second point. It gives the direction of the first step. How far away it is does not matter. The stair is made, and the
   command ends.

| Setting | Meaning | Starts as |
|---|---|---|
| Turning angle | From the first step to the last. At most 360°. More needs a second stair on top. A negative angle is refused, as tried there. | Follows from the steps: 214.86° for 15 steps of 250 mm and a radius of 1 m, as tried there |
| Radius | From the centre to the line of the alignment. With a width of 1 m, centred, the stair lies between 500 and 1500 mm. Tried there. | 1 m, as tried there |
| Clockwise | Ours only. VisualARQ 3.2 always turns counter-clockwise, as tried in three directions. | No |

- Width, height, number of steps and style are those of other stairs. The angle is the number of steps times the tread, divided by
  the radius. Changing the angle or the radius changes the tread. Tried there.
- A spiral stair cannot become a straight one later, or the other way round.
- OPO plans one with a column in the middle. VisualARQ's has a radius and a width, and the help names no column. The request
  should name both.

## Curved beams, railings and curtain walls

OPO issue 65. With `FromCurves`, for each object:

| Object | Curves | Result |
|---|---|---|
| Beam | Arcs and free curves, also in space **(to confirm)** | One curved beam for each curved piece |
| Railing | Any open curve | One railing for each curve. Posts and balusters stand at equal distances along it. |
| Curtain wall | Any flat curve | One for each piece. The style says whether its panels are flat or curved; flat at the start, as tried in VisualARQ 3.2. |

Rules for the curve, the points and the arrows are those of curved walls (description 26). Until then curved pieces are
skipped with one message, as now.

## Balanced stairs

These follow on the simple winders, when library issue 146 is done. As "Stairs with winders" above, with two differences:
every step is equally deep on the middle line, and the steps before and after the turn are turned a little too. Styles with
winders then change to this by themselves, or keep a choice: to decide then.

## Profiles of one's own

Library issue 149. `ProfileFromCurve` and `Profiles` are in description 24. The profile is then at the end of the list in the
styles of columns, beams, railings and curtain walls.

OPO's columns and beams have seven kinds of profile and cannot take an outline. Railings and curtain walls are in library
issues 139 and 140.

## Landings

- A landing in a straight flight, and a flight that becomes a flat landing: library issue 138.
- Round inner or outer edges of a landing, each straight at the start: library issue 150. So are one landing for a half turn,
  and turns of 120° or more.
- Both are set after the stair is drawn, for each flight and landing apart.

## Curtain walls that lean, or with another outline

Opo issue 67. Besides `FromSurfaces`, VisualARQ has a control point at the top of the start. Dragging it makes a straight
curtain wall lean.

## Beams that fit each other

OPO issue 55. Two beams with an end at the same place are cut to each other as soon as they are drawn. See `10-beams.md` in
the checklists for the cut at each end.

# Later

Styles made with Grasshopper, for every kind. They need a description of their own.

# Covers

- `09-columns.md`: "With a profile of your own"; "From your own blocks"; "Style settings" (steel sections, several sizes,
  blocks); "Settings in the properties panel" (profile, insertion point).
- `10-beams.md`: "From curves" (arcs and free curves); "With a profile of your own"; "Settings in the properties panel"
  (profile, path, start and end).
- `11-stairs.md`: "Spiral stair"; "Balanced stair"; "Each flight and each landing"; "Clearance contour".
- `12-railings.md`: "Along points" (next railing); "From curves" (arcs and free curves); "With parts of your own profile";
  path, start and end.
- `13-curtain-walls.md`: "From curves" (arcs and free curves); "From surfaces"; path, start and end.
- `15-spaces.md`: "From a point in a room"; "From curves"; "From flat surfaces".
- `18-guides.md`: "From curves"; "A grid".
