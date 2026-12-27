# DimWalls: chains of dimensions around a plan (draft)

Status: first half-page, written before any code. Base: `check/dimension-chains-review` at 2a5fac8c.

## What it does

Pick walls, or press Enter for every wall on the current level. Then pick the side (outside, from the plan's point of view) and give a distance. It draws the chains an architect puts around a plan, outside in:

1. Overall length of the run of walls on that side.
2. Wall axes or faces (Rows: Walls).
3. Every opening's edges (Rows: Openings): door and window jambs, in order along each wall.

Options: **Rows** (Overall, Walls, Openings, each on or off); **To** (Faces or Axes); **Distance** 1000 mm from the outline, kept as paper size 10 mm at 1:100; **Spacing** 700 mm between rows, paper size 7 mm at 1:100.

## Test

8000 by 6000 outline, walls 300 thick, a door from 1000 to 1900 and a window from 5000 to 6200 on the south side. The openings row reads 1000, 900, 3100, 1200, 1800, which adds up to 8000. Checked in both units (mm and m).

## What must exist in main (to check)

- Chains tied to the walls, so they follow them when they move. Dimensions can tie to a line, but main has no tie from a dimension to a wall's faces or openings yet (the ties are on `check/dimension-links`, which this does not depend on). Without them the chains will not follow; the draft says so and does not fake it.
- Paper-size scaling at 1:100 for the distances and spacing: needs the scale the sheet uses. Not read yet.
- Reading each wall's faces and openings from its path, height and thickness: the wall builder has these, through curva-architecture.

## Open

- Whether the chain is one dimension per segment or one dimension with several points.
- How the side is picked (an outside test against the outline's centre, or a pick).
