# Reflected ceiling plan: a design, not code

Date: 23 December 2026. Status: proposal for review. No code is written for it.

## What VisualARQ shows

A reflected ceiling plan is the level seen from below: the ceilings, beams and soffits of the storey, with the openings and the lines of the walls that reach the ceiling. It lines up with the floor plan of the same level, so a light sits above a table at the same place in both. Openings in ceilings and slabs are dashed. Beams that hang below the ceiling are drawn with their own lines.

## How it follows from our view cut

A reflected ceiling plan is the ceiling as seen in a mirror lying on the floor. It reads the same way round as the floor plan: x and y are unchanged, nothing is mirrored in the geometry or in the camera. What differs is what is drawn:

- the same cut as the floor plan, at the same height, keeping the walls cut at that height as they are in the plan;
- then what lies above the cut instead of below it: slab undersides, beams, roof undersides, and openings in the slab;
- nearer things hide the farther ones, as seen from below, so a beam under a slab hides what is above it behind it.

The selection is: same cut, keep what is above, order from below, up to the next slab.

## What is drawn

- Ceilings: each slab's underside on the storey, as a filled outline (the layer line of its lower face).
- Beams: the beams that hang below the ceiling, with their outlines.
- Openings: holes in the ceilings and slabs, dashed.
- Walls: only the lines where walls reach the ceiling, so that the plan reads as the room outlines.

Nothing above the cut is drawn, and nothing below the storey.

## Pieces of the plan code it can use

- `curva_plan::PlanRole` already has `Cut`, `Swing`, `OpenLeaf` and `Projected`. A ceiling plan needs `Projected` for the slab underside and a dashed role for openings, which is the one new role.
- `curva_architecture::slabs::slab_plan(outline, holes)` already gives a slab's outline and holes as `Projected` plan lines, so the ceiling outlines can reuse it: the same outline at the ceiling height.
- The floor plan's cut, `PlanData` and `PlanCurve` (with category and level), can be reused as they are; only the cut height and the mirror differ.
- The walls' plan lines (`plan_lines` for curtain walls, and the wall plan code) give the wall lines that reach the ceiling.

## What is not known yet

- How VisualARQ draws a beam's soffit when it is shallower than the slab: this is to be tried by hand in VisualARQ 3.2.
- Whether a ceiling plan shows the openings of walls, or only the slabs'.
- Where the mirror axis sits for a storey that is not square to the sheet.

## Next step

When this is agreed, a first version would be one view of one storey: the slab underside outlines, dashed openings, and the mirror. Beams and walls after that.
