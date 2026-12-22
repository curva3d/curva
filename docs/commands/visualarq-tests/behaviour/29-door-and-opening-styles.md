# Door and opening styles

From VisualARQ's public help, read on 15 December 2026. Shapes, ways of opening, parts and starting values were looked up in
VisualARQ 3.2 that day. Points marked **(to confirm)** are our reading. Placing doors and openings works as in
descriptions 01 and 02.

Windows share most of this. [30-window-styles.md](30-window-styles.md) only says what is different.

Commands `DoorStyles` and `OpeningStyles` open the same window as `WallStyles`. Both kinds of object get a `Style` setting.

## What a style has

| Part | Doors | Openings |
|---|---|---|
| Way of opening | Yes | No |
| Shape and named sizes | Yes | Yes |
| What it goes into | Yes | Yes, as tried in VisualARQ 3.2 |
| Frame | At most one | At most one; starts without |
| Stop | At most one | No |
| Leaves, with handles and glass | One or more | No |
| Blocks | Yes | Yes |

The parts are listed below the name of the style. They can be added and deleted there. A style that is in use cannot be
deleted, nor can the last door style.

**New** for a door asks in steps: name, way of opening, shape, first size, frame, stop, leaves, blocks. Everything can be
changed later. An opening starts from the standard values.

## Shape

The shape is the hole in the wall, seen from the front. Frame, stop and leaves follow it.

- Ready shapes, as tried in VisualARQ 3.2: rectangle, circle, quarter arc (90 degrees), pointed arch (its `Gothic`) and
  round arch (its `Romanic`). Each has its own sizes: width and height, with an arc height for the quarter arc and both arches, and a
  radius as well for the pointed arch. A circle has only its radius. Tried there.
- Changing the shape empties the list of sizes, as tried there.
- Own shapes from a curve, with `ProfileFromCurve` (description 24). They keep the size they were drawn at.

## Named sizes

- A style has a list of sizes, each with a name, such as `70 x 200`. Sizes can be added, renamed, changed and deleted. The last one cannot
  be deleted. In VisualARQ 3.2 a new one is called `New size` and starts at a size that depends on the shape, such as 1000 x 2000 for the
  arches and a radius of 500 for a circle, as tried. Ours starts as a copy of the size that is chosen, which is our choice.
- The same list is there for doors, windows, openings, columns and beams, as tried.
- The settings of a door show this list under `Profile`, with `Other` as well. `Other` opens boxes for a size of one's
  own, for this door only. With a named size, width and height show but cannot be typed. Tried in the window of its properties.
- A door made from a curve has `Other`, also when its size is that of a named one. Tried.
- A new door starts with the profile `Default`, as tried in VisualARQ 3.2: the name of the one size of its first style. With more
  sizes, the first one is the start **(to confirm)**. There a door starts at 900 x 2000 mm and an
  opening at 900 x 1000 mm, as tried.
- Changing a size in the style changes every door that uses it. Its place stays, so with the alignment in the middle it grows to both
  sides. Doors with `Other` stay. Tried.
- Deleting a size that doors use turns them to `Other` with the same numbers, without a question. Tried.
- Dragging a side of an opening, or scaling, turns it to `Other`.
- Tags and tables show the real width and height either way.

## Way of opening

| Kind | What it does |
|---|---|
| Swing | Each leaf turns on hinges at its side |
| Sliding | Each leaf slides sideways. The choice `Sliding leaves` puts the leaves in one line instead of behind each other. VisualARQ 3.2 has it for sliding only and it starts off, as tried; with two leaves it was not tried. |

VisualARQ 3.2 has these two, as tried. The choice holds for all leaves of the style. A single leaf can be fixed.

## Frame and stop

- Frame: width, as seen from the front, and depth, through the wall.
- `Depth follows the wall`: the frame is as deep as what it stands in. A door that stands free gets 200 mm.
- Stop: width and depth. It is the strip that the leaf closes against.
- Place of the leaves in the frame: interior, centre or exterior. Starts as interior, as tried in VisualARQ 3.2.

## Leaves

They stand side by side, in the order of the list. For each leaf:

| Setting | Meaning |
|---|---|
| Width | `Automatic`: an equal share of what the others leave. `Percentage` of the width of the door. Or a fixed width. |
| Thickness | Always a length |
| Other opening side | This leaf opens the other way than the rest |
| Fixed leaf | It does not open, whatever the aperture is |

Two leaves make a double door, in which the second has its hinges at the other end **(to confirm)**. A fixed leaf with
glass beside it makes a side light. Widths that do not fit are refused with a message.

`Aperture` and `Maximum aperture` (description 01) count for all leaves that are not fixed. As tried in VisualARQ 3.2, a swing leaf at
100% has turned half around, so the maximum of 50% at the start is a right angle. A single sliding leaf at 100% has moved by its whole
width.

## Handles

None at first. One for each side of a leaf; a second one goes to the other side by itself.

| Setting | Choices |
|---|---|
| Type | Lever, knob, or set into the leaf |
| Plate | Rectangle, circle or square, of fixed sizes |
| Plate direction | Upright or level; matters for the rectangle only |
| Side | Which side of the leaf |
| Height | From the top, the middle or the bottom of the leaf, and an offset |
| Across | From the edge away from the hinges, or the middle, and an offset |

The top and the edge are measured from the inner edge of the frame, to the middle of the handle.

## Glass

A new leaf of a door has none. When it is added:

- Its own frame, with a width, as thick as the leaf. It can be deleted, so that the glass fills the leaf.
- Glazing bars: how many each way, and their width.

## From curves

Option `FromCurves` of `Door` and `Opening`.

1. Choose the style and the settings. The shape of the style is not used.
2. Choose `FromCurves`.
3. Select one or more closed, flat curves. For openings they have to be upright. Enter.

- Each curve gives one door with that shape and size, at its own place.
- An upright curve in a wall gives one in that wall, as tried in VisualARQ 3.2.
- A level curve gives one that stands free and upright, when the style does not go into slabs. That is how VisualARQ's styles start.
- With slabs switched on in the style, a level curve on a slab gives one that lies in the slab and cuts it. Tried there once each for a
  door, a window and an opening. VisualARQ puts it half its height beside the curve. Ours goes where the curve is, which is our choice.
- With roofs switched on, a curve that lies in the slope of a roof gives a window or an opening in that slope, which cuts the roof. A
  level curve below the roof gives a free one. Tried there.
- When a wall or curtain wall is close enough, it goes in there and turns to fit. The curve need not be
  parallel to it. Otherwise it stands free, and snaps in when it is moved near one.
- After the curves the command asks for an insert point again, and Enter ends it, as tried there.
- A curve goes in when it is at most one wall thickness from the line of the wall. Tried there with a wall of 250 mm: at 240 mm it went
  in, at 260 mm it stayed free.
- The door keeps its shape as `Other` in its settings, as tried there. The curves stay.
- Curves that cannot be used are skipped with one message.

## What they go into

Each style of doors, windows and openings says which of these it goes into: walls, curtain walls, slabs, roofs. The others are not
noticed while placing. In VisualARQ 3.2 walls and curtain walls start on, and slabs and roofs off, as tried. Switching one off later
leaves what is already in place, with its hole; tried once, with doors in walls. In a slab or roof, a door that is clicked lies in its
face and cuts it, says the help **(to confirm)**: only curves could be tried (see "From curves").

## From blocks

Instead of the parts, a style can use blocks of the model: one for 3D, one for plans, or only one of the two. The other
view then comes from the parts.

- The shape still makes the hole in the wall.
- The base point of a block is the middle of the lower edge. The block is drawn along the X, Y and Z axes of the world.
- With blocks for both views, sizes, frame, stop and leaves do nothing.
- A block does not stretch: each size needs its own.

## In plans, sections and drawings

- A plan shows frame, stop, leaves and glass where they are cut, and the swing or the slide of each leaf up to its maximum
  aperture. A fixed leaf has no swing.
- Two doors of one style and size share one opening elevation (description 20).
- An opening without a frame keeps its outline on both faces of the wall, as in description 02.

## What OPO has

- Its `door-single-swing` has frame, stop, one leaf and a handle. Version 0.3.0 also has a leaf that stands open in 3D, a plan
  angle from 0, and a cut depth. Curva Lite does not use them yet.
- Double, sliding, pocket and folding doors are only planned there, and no leaf has glass. Library issue 147 asks for all of
  them. Side lights, fixed leaves and shapes other than a rectangle: library 151.
- Settings that OPO cannot show yet stay out of the window.

## Later

Styles made with Grasshopper, and pictures of the style in the window.

## Covers

- `02-doors.md`: "Commands and buttons" (door styles); "2. From curves"; "Command-line options and starting values" (`FromCurves`,
  style, profile); "The insert dialog" (profile); "Geometry" (profile, cut depth); "The window"; "The style"; "Frame"; "Stop";
  "Leaves"; "Handle"; "Glass"; "With other objects" (slab, roof).
- `04-openings.md`: "Commands and buttons" (opening styles); "2. From curves"; "Command-line options and starting values" (`FromCurves`,
  style, size); "The insert dialog" (profile); "Settings in the properties panel" (style, profile); "Style settings".
- `08-common.md`: "The style window" (tabs Sizes and Blocks; new style in steps).
