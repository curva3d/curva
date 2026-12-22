# Roofs

Waits on OPO, which has only flat roofs. From VisualARQ's public help, read on 14 December 2026. Not tried out
there yet, unless the text says so. Points marked **(to confirm)** are our reading.

A roof is a set of sloping slabs over a closed boundary. They meet at the ridge, the hips and the valleys.

## Making one

Command `Roof`.

1. Pick the type: shed, gable or hip.
2. Click two opposite corners. For a shed roof the first corner is on the low side.

`3Point` draws a turned rectangle: the start and the end of one edge, then the width. `FromCurves` makes one
roof for each flat, closed curve you select.

| Type | Slopes |
|---|---|
| Shed | One |
| Gable | Two, with a ridge between them |
| Hip | One for each side of the boundary |

## Settings

| Setting | Meaning |
|---|---|
| Name, description, tag, style | As for walls |
| Type | Shed, gable or hip. Starts as hip. Can be changed later. |
| Slopes | In degrees. One value for the whole roof, or one for each slope. Starts at 32.66. |
| Height | Shed and gable: from the base to the ridge. Changing it changes the slopes. |
| Axis angle | Gable: the direction of the ridge in plan |
| Top cut height | Hip: cuts the roof off flat at this height. Starts at 0, which cuts nothing **(to confirm)** |
| Edge cut | How the edge is cut: flat (level), plumb (upright) or square to the slope. Starts as in the style, which says plumb. |
| Alignment | Whether the boundary lies on the top, the middle or the bottom of the roof. Starts at the top. |
| Elevation, Link to level | As for slabs |
| Thickness, area, area of each slope, volume | Shown, not typed |

The starting values were tried in VisualARQ 3.2 on 15 December.

## Styles

Command `RoofStyles` opens the same window as `WallStyles`. A roof style picks a slab style, which gives the
layers, and sets the edge cut.

## Editing

- A control point at each corner of the boundary. Dragging one keeps the slopes and the thickness.
- Shed and gable roofs also have control points for the place of the ridge and its direction.
- An arrow changes the height.
- `RoofAdd` and `RoofSubtract` add a closed curve to the boundary or cut it out, as for slabs. The curve does
  not have to be at the height of the roof.
- `RoofChangeSlopeAngle` sets one angle for all slopes.
- `RoofExplode` makes a separate roof slab of each slope. The original stays in place.
- Moving, rotating, copying, undo, saving and units work as for walls. Layer: Roofs.

## With other objects

- Roofs that touch or cross are cut where they meet **(to confirm)**.
- Roofs and walls leave each other whole, with every mix of core and normal layers, as tried in VisualARQ 3.2 about six times.
- A normal layer of a roof cuts a normal layer of a slab, as tried there on 15 December.
- In VisualARQ 3.2 a roof lost two of its four slopes when its slab style was changed to core, as tried once. That is a fault, which
  we do not copy.

## In plans, sections and drawings

- A plan cuts the roof at the cut height. The part above the cut does not show. A roof that is wholly below the
  cut shows its edges, ridge, hips and valleys **(to confirm)**.
- Sections and section drawings show the layers, filled where they are cut.

## Later

Roofs made from surfaces, and curved boundaries.
