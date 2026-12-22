# Window styles

From VisualARQ's public help, read on 15 December 2026. Ways of opening, parts and starting values were looked up in
VisualARQ 3.2 that day. Points marked **(to confirm)** are our reading.

Windows have the styles of doors: shape, named sizes, frame, stop, leaves, handles, glass, blocks, `FromCurves` and what they
go into. All of that is in [29-door-and-opening-styles.md](29-door-and-opening-styles.md). This page says what is
different, and what it changes in [11-windows.md](11-windows.md).

## Ways of opening

| Kind | What it does |
|---|---|
| Swing | Hinges at the side |
| Sliding | Slides sideways. The leaves can be put in one line, as for doors. |
| Hung | Slides up and down |
| Awning | Hinges at the top. The lower edge swings to the opening side. |
| Hopper | Hinges at the bottom. The upper edge swings to the opening side. |
| Fixed | Does not open. Chosen for a single leaf, not for the style |

The first five are the ways of opening in VisualARQ 3.2, as tried. There one kind holds for the whole style, next to fixed
leaves. Curva Lite now chooses it for each leaf. That does
more, and stays; `New` gives all leaves the kind that is chosen first.

Awning and hopper both open to the opening side of the window, as tried in VisualARQ 3.2, so `Opening side` turns them round.

`Tilts` of the first versions is the hopper now: the same leaf, with a better name. Files that say `tilt` still open as hoppers. Sliding to the start or the end of the wall, and the awning, are leaves of their own.

## New style

The steps are: name, way of opening, shape, first size, frame, stop, leaves, sill, blocks.

A window starts at 900 x 1000 mm, 1000 mm above the bottom of its wall, as tried in VisualARQ 3.2. So do
ours, while the first styles keep OPO's values.

## Leaves

- As many as the user adds, not three at most. They stand side by side.
- Width of each: automatic, a percentage, or fixed.
- A new leaf of a window has glass, with its own frame. Both can be deleted.
- The frame of the glass is what description 11 calls the edge of the leaf.
- Opening side of a single leaf can be turned around.

For leaves above each other, the help only names hung windows **(to confirm)**.

## Sill

At most one, with two sides. It can be left out. It is the one part that windows have and doors do not, as tried in VisualARQ 3.2.

| Setting | Meaning |
|---|---|
| Thickness | One value |
| Depth inside, depth outside | How far it sticks out of the wall on each side |
| Extension inside, extension outside | How far it goes on past the sides of the window |

For comparison, in VisualARQ 3.2 the sill takes the lowest 50 mm of the opening, and a window of 1000 mm has a sill of 1100 mm. Tried once.

With a depth of 0 there is no sill on that side **(to confirm)**. The sill follows the lower edge of the shape. A round window
has none **(to confirm)**.

## Settings of one window

What is added to description 11:

| Setting | Meaning |
|---|---|
| Profile | The named sizes of the style, or `Other`, instead of width and height alone |
| Cut depth | As for doors. Starts as automatic. |
| Maximum aperture, aperture | As for doors, 0 to 100%. They start at 50% and 0%, as tried in VisualARQ 3.2. |

How the aperture shows:

| Kind | 100% is |
|---|---|
| Swing | Turned half around. The maximum of 50% at the start is a right angle |
| Sliding, hung | Moved by the whole width or height of the leaf. Tried with one leaf |
| Awning, hopper | Turned half around, tried for the awning. At 50% the leaf lies level, tried for both |

Plans show the swing of a side-hung leaf as a line and an arc, and a sliding leaf where it stands. Hung, awning and hopper
windows show closed in plan **(to confirm)**. Opening elevations (description 20) show the sign for each kind.

## From curves

As for doors, but the curves have to be closed and upright. The window gets its frame, leaves and glass inside that shape.
The elevation in the settings is not used: the curve gives the height, as tried in VisualARQ 3.2. An upright rectangle in a wall gives a
window in that wall, as tried in VisualARQ 3.2. For a level curve see description 29.

## What they go into

Walls, curtain walls, slabs and roofs, chosen in the style; description 29 says which start on. A window in a roof lies in its slope.
VisualARQ 3.2 keeps its sill there, as tried. Leaving it out is our choice.

## What OPO has

- `window-casement` already has an outline of one's own, and for each of one to three panels: fixed, side-hung, tilt and
  turn, bottom-hung, top-hung, and sliding to the left or right. Shapes from curves with
  straight sides, awning, hopper and sliding windows can be tried now, without waiting. A window with such an outline has one
  fixed pane there; leaves that open need a rectangle. The outline takes no arcs, so round and arched windows wait on
  library issue 153.
- It has handles with a height, and bars both ways. Curva Lite makes the knob, the grip set into the leaf and the square or rectangular plates itself, as straight blocks at the place of OPO's handle. Round plates need curves, so they wait.
- Waits there: how far a leaf is open, in 3D and in plan (library issue 133). Sills that overlap the wall, and bars that run
  through the sash (library issue 137).
- Not there: up-and-down sliding, which library issue 148 asks for. More than three leaves, widths of one's own, a stop, and
  sizes of the sill are not there either (library 151).
- A setting that OPO cannot show yet stays out of the window, as before.

## Later

Styles made with Grasshopper.

## Covers

- `03-windows.md`: "2. From curves"; "Command-line options and starting values" (`FromCurves`, size, cut depth, apertures); "The insert
  dialog" (profile); "Geometry"; "Opening"; "The window" (new in steps, parts in a list); "The style"; "Frame" (depth follows the
  wall); "Stop"; "Leaves"; "Handle"; "Glass"; "Sill"; "With other objects" (slab, roof).
- `08-common.md`: "The style window" (tabs Sizes and Blocks; new style in steps).
