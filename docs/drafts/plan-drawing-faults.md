# Plan drawing: the two faults seen in a sample print

Status: located by reading `origin/main`. Not reproduced: no sample sheet was run here, so neither
fault is confirmed in code, and nothing is changed yet.

Reported:
1. Wall lines run straight through doors and windows instead of stopping at the opening.
2. A diagonal line at each corner between two equal walls.

Where the plan gets its outline:
- `crates/curva-viewport/src/print/plan.rs`: `medium_plan` (which categories show, hide or symbol),
  `solid_plan` (the cut of a solid, per plan level), and the tests named for joins: a short wall
  meeting a long one in a T, and a curved wall meeting a straight one.
- `crates/curva-viewport/src/print/plan/outlines.rs`: `cut_outlines_of` builds each region's outline,
  and `inside_another` / `split_edge` remove the parts of an outline that lie inside another region of
  the same material, so joined walls read as one area.
- `crates/curva-viewport/src/print/plan/parts.rs`: the parts (regions) that outlines are made from.
- `crates/curva-document/src/cutting.rs`: the cut outlines the document keeps.

What each fault would come from, to check in a run:
- Openings: the wall's cut should have the opening's region removed. If the door or window is a
  symbol (`leaf`, `sash`) it is drawn by its overlay, and its wall region may not be cut where the
  symbol sits. Check whether the wall's region keeps its edge across the opening.
- Corner diagonal: a diagonal joins two corner points. It could come from an outline edge that
  `split_edge` or `open_runs` closes across a corner, or from a hatch region's triangulation edge
  drawn as an outline. Check the outline runs for a two-point segment between the corner ends of
  the two walls.

Next step: run the sample sheet from main, print the plan at 1:100, and list the curves that cross
an opening or join a corner diagonally. Then write a test per fault on the drawn curves.

## What a plan draws, kind by kind (by reading; not drawn)

Rules as they stand on main: the cut from `DRAWINGS.cut` in `curva-document/src/style/builtin.rs`
(width 0.5 mm, black, hatched diagonal at scale 1.0 in fill colour 26,26,26, plan height 1.2), the
beyond lines (width 0.18 mm, fading with depth 10), the outlines (0.25 mm, edge colour), and the hidden
lines (dotted, 1.0 mm, shown only in the Technical style). The category table is `medium_plan`.

| Kind | Cut by the plane | Below the plane, seen from above | Above the plane (beyond) | Dash | Fill |
|---|---|---|---|---|---|
| Walls | cut outline 0.5 mm, hatched | outline 0.25 mm | not drawn | solid | diagonal hatch in the cut |
| Doors | leaf and sash are symbols; the leaf is drawn by its overlay | the frame's jamb in outline | the swing, if the overlay draws it | solid | none |
| Windows | sash is a symbol; the glass line from the overlay | sill in outline | the top of the opening lines, beyond 0.18 mm | solid | none |
| Stairs | cut at the plane if the plane crosses a tread | treads as outlines | the flight above, beyond 0.18 mm | solid | none |
| Slab edges | the edge where the plane crosses the slab | outline | not drawn | solid | the slab's cut hatch |
| Columns | cut outline | outline | not drawn | solid | the cut hatch |
| Beams above | not cut | not drawn in plan | beyond 0.18 mm, fading | solid | none |
| Roofs | not cut | not drawn in plan | beyond 0.18 mm, fading | solid | none |
| Railings | cut if the plane crosses a bar | bar outlines | beyond 0.18 mm | solid | none |
| Furniture | `Show` unless its category is hidden | outline | beyond 0.18 mm | solid | none |
| Voids and shafts | cut at the plane; hatch as the solid says | outline | beyond 0.18 mm | solid | none |

Hidden in plan at medium detail (`medium_plan`): membrane, trim, lintel, hardware. Symbols: leaf and
sash. Everything else shows.

## Compared with practice

ISO 128 wants the cut outline heavier than the visible outlines, and beyond lines lighter still, so
the 0.5 / 0.25 / 0.18 mm steps match that. The dash for a line seen below the plane is solid, and
ISO 128 uses a dashed line for something above that is hidden from view in plan. Curva draws beyond
lines solid and fading; that is a choice to review with a picture, not a fault to fix by reading.

## Changes made

None. The faults above are not reproduced, and the weights and dashes follow a consistent scheme.
What needs a picture: the dash of hidden overhead elements (beams, roofs), and whether beyond lines
should be dashed at 1:50.
