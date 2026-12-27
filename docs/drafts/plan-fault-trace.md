# Plan drawing faults: trace notes (27 Dec 2026)

Sample: `/mnt/project-files/sample-sheet/` (A3, 1:100). Bottom wall of the sample, its door at 1500 mm.
Before pictures: `/mnt/project-files/sample-sheet/plan-fault/`.

Faults on the sheet:
1. The outer core face of the bottom wall (paper y 117.35, and 119.65 on the inside) runs straight
   across the door opening (x 168.85 to 251.15 in one 82 mm segment).
2. A 45 degree line joins the outer and inner corner of the bottom-left mitred corner.

What was ruled out, with the check used:
- Layer areas of the wall are already cut at the door. The wall builder (curva-architecture walls.rs
  add_walls) makes layer hatches before the doors are cut from the solids, but the layers come out
  with jamb vertices at the opening anyway. A cut added in layer_openings.rs changed nothing: its
  tests pass with the cut switched off.
- The wall's own body section at the cut height (1200 mm) is right: two loops, split at the jambs,
  no point inside the door gap.
- Hatch clipping (curva-document hatch.rs pattern_pieces_exact) is right for a straight wall with
  horizontal lines every millimetre, and for an L-shaped mitred corner with a door 1.5 m along one
  leg. No piece crosses the gap.
- Plan lines, cut outlines (outlines.rs cut_outlines_of, open_runs), section hatch (fill_marks) and
  the print line closure (print.rs) do not produce the 82 mm segment for the wall object.

Last probe (the one that found the line):
- Instrumenting the shaded detail path, `draws_visible_lines`-style loop in print/detail.rs around the
  `push_lines(placing.line(&model), ...)` call (about line 265, the function that takes `drawn`
  DrawnLine values from hidden_lines with `line.visible`), shows the 82 mm segment at y 117.35, the
  78 mm one at y 119.65, and the 155 and 165 mm ones at y 90.8 and 86.2 for source object 11, all with
  visible = true. The same run gives the other walls' lines (objects 12 and 13).
- So the segments come from the hidden-line output (curva_kernel::hidden::hidden_lines) as visible
  edges of the solid, not from the plan's hatches or outlines.

Next step (not done):
- Check whether the wall's solid is open down to its base at the door. The hidden-line edges that
  run across the gap are bottom edges of the solid at its foot (a sliver of the wall's base across the
  opening, or the base edge of the mitre). Test: the same wall with the base lines below the cut
  switched off, and with the cut at 10 mm. If the lines are gone at 10 mm, they are the base edges.
- Tests to keep when fixed: a 5 m wall with a 900 door has no drawn line between the jambs (mm); an
  L corner with a door near it has no diagonal at its mitre; a high window leaves the wall whole.
