# Slab shapes

From VisualARQ's public help, read on 15 December 2026, and tried in VisualARQ 3.2 that day. Points marked
**(to confirm)** are our reading. What is not written here works as in [09-slabs.md](09-slabs.md).

## Curved boundaries

- `FloorSlab`, option `FromCurves`, takes any closed, flat curve: a circle, an ellipse, a free curve, or lines and arcs
  together. `FromSurface` takes flat surfaces with such edges, with their holes.
- The edge of the slab is truly curved, not made of short straight pieces, as tried in VisualARQ 3.2.
- Curves inside each other give separate slabs, as tried there.
- Two clicks and `3Point` still make rectangles. There is no way to click a curved edge.
- A curve that crosses itself makes nothing and says why, as before.

| Boundary | Control points |
|---|---|
| Straight pieces | One at each corner |
| Arc | Those that Rhino gives an arc **(to confirm)** |
| Free curve | Those of the curve it was made from |
| Hole | The same, for its own outline |

Dragging a point keeps the rest of the boundary. A straight edge stays straight, and an arc stays an arc
**(to confirm)**.

Areas, volumes, plans, sections and drawings use the true curve.

## Sloped slabs

All of these make a sloped slab, as tried in VisualARQ 3.2:

- `FromCurves` with a flat, closed curve that slopes. The slab then slopes as it does.
- `FromSurface` with a flat surface that slopes.
- `3Point` with points at different heights.
- `3Point` on a sloped construction plane.
- Turning a level slab with `Rotate3D`. Until now Curva Lite puts it back.

Two clicks on a sloped construction plane do the same **(to confirm)**. In VisualARQ 3.2 two typed corners there gave a level slab,
as tried twice; clicks were not tried. An upright curve makes no slab. VisualARQ leaves an empty object, as tried once, which
we do not copy.

What follows from a slope:

| Thing | On a sloped slab |
|---|---|
| Layers and thickness | Measured square to the slope, as tried in VisualARQ 3.2 |
| Alignment top, centre, bottom | Which face, or middle, the boundary lies on, measured square to the slope |
| Elevation | The height of the lowest point of the boundary **(to confirm)**. Typing another moves the whole slab up or down. |
| Holes | Cut straight down, not square to the slope |
| Area | Of the sloped face, not of its outline from above **(to confirm)** |
| Control points | Moved within the plane of the slab **(to confirm)** |

## Edge cut

How the outer edges are cut. A setting of each slab, with the choices of VisualARQ 3.2, where all were tried:

| Edge cut | The side of the edge is |
|---|---|
| By style, the start | What the style says, which is plumb at first |
| Square | Square to the slope |
| Plumb | Upright |
| Flat | At the low edge the slab ends in a level face below. The high edge stays upright. |

- On a level slab, plumb and square give the same edge, and flat changes nothing **(to confirm)**.
- The same choice for all edges of a slab.
- The boundary stays where it was drawn. The cut changes what lies above or below it.
- The sides of holes stay upright with every choice **(to confirm)**.
- It is the same setting as for roofs (description 14).

## Thickness of one layer of one slab

- Below the style, the Properties panel lists the layers of the slab, each with its thickness.
- A thickness that is typed there counts for this slab only. The style does not change.
- An empty field takes the thickness of the style again.
- When the style changes a thickness later, slabs with their own value for that layer keep it **(to confirm)**.
- When another style is chosen, or a layer is removed from the style, own values of layers that are gone are dropped
  **(to confirm)**.
- The total thickness shows the sum. The boundary stays where the alignment puts it.
- Several slabs of one style change together. With different styles the list is hidden **(to confirm)**.
- The limits are those of the style.

## Adding and subtracting on several slabs at once

Commands `SlabAdd` and `SlabSubtract`:

1. Select one or more slabs. Enter.
2. Select one or more closed, flat curves. Enter. Both commands take several, as tried in VisualARQ 3.2.

- Curves can lie at any height, as tried there. They can also slope **(to confirm)**. What counts is their outline seen from
  above.
- Curves with arcs and free curves count too, so a round hole is possible.
- Each slab is changed on its own. One undo takes back all.
- A loose curve in `SlabAdd`, which does not touch a slab, changes nothing, as tried in VisualARQ 3.2. With `SlabSubtract`
  it is the same **(to confirm)**.
- A slab that is cut in two stays one slab, of two pieces. A slab that loses everything is removed. Both tried there, and no
  message was seen.
- Curva Lite refuses none of these. One line on the command line says what happened: how many slabs were removed, and how
  many curves did not touch a slab.
- The curves stay in the model, and the slabs do not follow them.
- `SlabSubtractStair` keeps taking one slab and one stair.

## What OPO needs

- Curved boundaries and holes: opo issue 65.
- Sloped slabs, with the three edge cuts and holes cut straight down: library issue 145. Issue 136 asks the same for roofs.
- One slab of two pieces needs nothing from OPO. Its slab has one boundary, so Curva Lite gives OPO each piece apart. For the
  user it stays one object, with one style, one area and one volume.
- Thickness per layer and several slabs at once need nothing from OPO.

The same for one wall is in description 03.

## Covers

- `07-slabs.md`: "3. From curves" and "4. From surfaces" (curved and sloped); "Command-line options and starting values" (edge cut);
  "Geometry" (thickness of each layer, edge cut); "Control points and arrows" (curved boundary); "Add a boundary"; "Subtract
  boundaries"; "Shared edits" (tilting).
