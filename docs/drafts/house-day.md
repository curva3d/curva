# House day: a two-floor house by typed commands

Status: draft. The test is not written yet. This file lists the steps the test must take, the
hand-worked numbers, and the faults that reading the code on `main` already shows. Nothing here
has been built or run.

## The steps, in order

1. Two levels at 0 and 3000 mm, named Ground and First. (Fault 1 below: no typed command makes them.)
2. Outer walls: `wallrectangle 8000,6000 0,0` makes four joined walls, one per side, 8000 by 6000
   on the outside of the room lines, 300 mm thick, 3000 mm high on Ground.
3. Two inner walls of 100 mm, typed as `wall` with two points each.
4. A slab per floor: `slab`, picking the outline of the floor.
5. A front door on the south outer wall, two inner doors, four windows: `door`, `window`, each
   placed by a point on a wall.
6. Change the wall height (`wall` height option, or the wall's own height), then move an outer
   wall 500 mm with everything following (doors and windows keep their place along the wall).
7. Undo it all, then redo it. The two steps must restore the same counts and volumes.
8. Save, reopen, compare every count and volume with the saved values.
9. A section line (`section` (the Section command, PR #1682)) and its view.
10. A sheet with plan and section at 1:100, printed to PDF.
11. DXF and IFC written, then read back; the same counts.
12. Repeat in a millimetre model and in a metre model; the end numbers must match.

## Marked places (later work, not in main)

- Columns: `Column` exists, but the house test leaves a marked place for them.
- Roof: no roof command yet; marked.
- Spaces and rooms: marked.
- Schedules: marked.

## Faults found by reading main

1. **No typed command creates levels.** `crates/curva-commands/src/commands/architecture/levels.rs`
   is a stub: its `step` returns without prompts. Levels exist only through the document API and
   the panel, so the test must set them with `doc.add_level`, and step 1 is not typed.
2. **No typed way to make a 300 mm or 100 mm wall.** The default wall type is 200 mm thick
   (`crates/curva-architecture/src/wall_types.rs`). The built-in types come from a data file, and
   none is recorded here as 300 or 100 mm. The walls in the brief need a type made from the
   properties panel, or a typed thickness option. Until one exists, the test uses the default and
   says so.
3. **Hand-worked volumes depend on how corners are joined.** For four joined walls around 8000 by
   6000 at 200 mm and 3000 mm high, the expected volume is the centre-line perimeter (28000 mm)
   times thickness times height, if corner overlaps are counted once. Whether the kernel counts
   them once is not yet checked by a test.

## Expected numbers (to check when run)

- Outer walls, 300 mm and 3000 mm high: centre-line perimeter 28 m, so 28 × 0.3 × 3 = 25.2 m³.
  At the default 200 mm the same walls give 16.8 m³. The test must use whichever thickness it can
  really set, and say so.
- Moving an outer wall by 500 mm changes the perimeter; the expected change is computed by hand in
  the test, not copied from the output.
