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
