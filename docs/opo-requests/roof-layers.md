# Roofs: layers with thickness

**Draft, not filed.** A roof's layers do not yet exist in OPO. This is for OPO issue #68, which
says roofs against walls are not settled, and for the roof style work.

## What is needed

- `IfcRoof` takes `layers`: a list of `{material, thickness, function, core}` as walls and slabs
  already hold them, with thickness in metres.
- The layers run along the slope, so each layer's area is the sloped area and its volume is that
  area times its thickness. The thickness is taken normal to the slope, as the layer is built.
- A schedule's take-off by material can then sum roofs with walls and slabs, as Curva does now for
  walls and slabs.

## Worked example

A roof with its outline 4 m by 3 m, slope 30°, two layers: insulation 0.10 m and tile 0.02 m.

| Quantity | Value |
|---|---|
| Plan area | 12.00 m² |
| Sloped area, 12.00 / cos 30° | 13.86 m² |
| Insulation volume, 13.86 × 0.10 | 1.39 m³ (1.386) |
| Tile volume, 13.86 × 0.02 | 0.28 m³ (0.277) |

The thickness is normal to the slope. If OPO measures it vertically instead, the volumes change by
the cosine: insulation 12.00 × 0.10 = 1.20 m³. OPO should say which.

## Which Curva command waits

The roof layer columns of the schedule and the roof take-off by material wait on this. Roof style
from a slab style, with layers square to the slope, also waits on this (the parity doc marks it
"waits on OPO").
