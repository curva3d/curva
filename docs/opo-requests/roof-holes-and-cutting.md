# Roofs: holes, and cuts against walls and slabs

**Draft, not filed.** For OPO issue #68, which covers slabs and columns but leaves roofs open.

## What is needed

- `IfcRoof` takes `holes`: closed rings of lines (and, later, arcs), each cut through every layer, as
  `IfcSlab` already takes them.
- A roof's holes count in its plan area, its sloped area and its volume: the same subtraction as a slab's.
- Roof against wall and slab: the rule for who keeps the space, as the table in #68 gives for slabs.
  Roof against slab, finish against finish: the roof, per #68. Roof against wall: not yet settled.

## Worked example

A roof with its outline 4 m by 3 m, one 1 m by 1 m hole, slope 30° on every face:

| Quantity | Value |
|---|---|
| Plan area, outline | 12.00 m² |
| Plan area, net of hole | 11.00 m² |
| Sloped area, net | 11.00 / cos 30° = 12.70 m² |

Curva computes the sloped area as plan area over the cosine of the slope. That holds only when every
face has the same slope. A roof with one slope per edge or set by ridge height needs each face's
area from the solid, so OPO should give the faces.

## Which Curva command waits

`RoofSubtract` (a hole in a roof, and the roof subtract command in general) waits on this. The
schedule's roof area also waits on it for any roof that is not one slope.
