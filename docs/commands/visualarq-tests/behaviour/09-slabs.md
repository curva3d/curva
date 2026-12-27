# Slabs

Cleared to build. From VisualARQ's public help, read on 14 December 2026, and tried in VisualARQ 3.2 on
15 December. Points marked **(to confirm)** are our reading.

A slab is a flat plate with a boundary, a style with layers, and holes.

## Making one

Command `FloorSlab`, because Rhino already has `Slab`. The options are on the command line and in the panel,
as for walls.

| Way | Steps |
|---|---|
| Rectangle | Two opposite corners. This is how the command starts. |
| 3Point | Start and end of one edge, then the width. |
| FromCurves | Pick closed, flat, level curves. Each makes one slab. The curves stay. |
| FromSurface | Pick flat, level surfaces. Their holes become holes in the slab. The surfaces stay. |

- The command goes on with a next slab until Enter, as tried in VisualARQ 3.2.
- Curves that were selected before the command are used as soon as `FromCurves` is chosen, as tried there. The same in every
  command that takes curves ([25-toolbar-and-menu.md](25-toolbar-and-menu.md)).
- Curves inside each other give separate slabs, not a slab with a hole. Made in one go, they all stay whole.
- The boundary lies at the height of its points, or of the curve or surface. Clicked points are on the construction plane. Points of
  `3Point` at different heights give a sloped slab, as tried in VisualARQ 3.2 ([28-slab-shapes.md](28-slab-shapes.md)). That two corners
  typed at another height give a slab there is our reading **(to confirm in VisualARQ)**. Curva Lite does not do it yet: the slab stays on
  the construction plane, and a message says so.
- Boundaries of straight lines only in the first version. Curves and surfaces with arcs are skipped with one
  message, as for walls. In VisualARQ 3.2 curved edges stay true curves: [28-slab-shapes.md](28-slab-shapes.md).
- A boundary that crosses itself makes nothing and says why.

## Settings

| Setting | Meaning |
|---|---|
| Style | The layers from top to bottom. The first style and its thickness come from OPO. VisualARQ's has one normal layer of 300 mm. |
| Load bearing | Starts on, as tried in VisualARQ 3.2 |
| Thickness | The sum of its layers. Shown, not typed. |
| Thickness of a layer | From the style. One slab can have its own, see below. |
| Alignment | Top, Center or Bottom: which part of the slab lies on the boundary. Starts at Top, as tried in VisualARQ 3.2. |
| Edge cut | Starts as plumb, as tried there. See [28-slab-shapes.md](28-slab-shapes.md). |
| Elevation | Height of the boundary. The window of the command does not have it, as tried there: the height comes from the points, the curve or the surface. It is in the properties afterwards **(to confirm in VisualARQ)**. |
| Link to level | As for walls. |
| Area, Volume | Shown, not typed. Holes are taken off. |

Command `SlabStyles` opens the same window as `WallStyles`, for slabs.

## Editing

- One control point at each corner of the boundary and of each hole.
- `SlabAdd` joins closed curves to slabs: a slab grows by that area. `SlabSubtract` takes the area of closed
  curves away, inside the slab as a hole or at its edge. Both take several slabs and several curves, at any height.
- Tried in VisualARQ 3.2: a slab that is cut in two stays one slab, of two pieces. When nothing is left, the slab is
  removed. A loose curve in `SlabAdd`, which does not touch the slab, changes nothing. No message was seen.
- Curva Lite does the same and refuses none of these. It also says on the command line what happened, such as that a slab
  was removed or that a curve did not touch a slab.
- Pieces of one slab are one object: selected, changed, moved and counted together.
- Moving, rotating, copying, undo, saving and units work as for walls. Layer: Slabs.

## Own thickness of a layer

The Properties panel lists the layers of the selected slabs, from top to bottom, each with a box for its thickness.

- An empty box shows the thickness of the style in grey. A number gives this slab its own, and the style does not change.
- Emptying the box gives the thickness of the style again.
- The total thickness is the sum. The boundary stays where the alignment puts it.
- Several slabs with the same layers change together. With other layers the list is hidden **(to confirm)**.
- What happens when the style changes is in [28-slab-shapes.md](28-slab-shapes.md), with the limits.

## With other objects

- Slabs show in floor plans, sections and drawings like walls, with their layers as lines in a section.
- Where a wall and a slab overlap, VisualARQ cuts one with the other by the kind of their layers:
  [27-how-objects-cut-each-other.md](27-how-objects-cut-each-other.md). **The first version leaves both whole.**

## Joints in drawings

Where walls of the same style join, the line between them is left out in plan and section drawings, and in the
fills of floor plans and live sections. Their layer lines run on. VisualARQ's help says this for walls, slabs
and beams that are cut the same way. Walls of different styles keep the line.

## Later

Curved boundaries, sloped edges, and cuts between slabs, walls and roofs.
Stairs, columns and beams leave a slab whole, as tried in VisualARQ 3.2 (description 27).
