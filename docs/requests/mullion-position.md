# Request to OPO: a position for each mullion of the stick curtain wall

Draft, not filed. For Lourenço to decide whether it goes to OPO.

## What

The stick curtain wall (`curtain-wall-stick`) should take a position for each mullion, as an input the same way its
per-cell `overrides` are taken: one entry per mullion, giving its index along the run and an offset in metres from the
position the grid would give it. The bays either side should share the difference, so that moving one mullion moves its
two neighbours' edges and no others.

## Why

Curva wants to let a person drag one mullion of a curtain wall, or delete it so its two bays join. The stick currently
places its mullions only from its grid settings (`columns_mode`, `columns_count`, `column_size`, `columns_anchor`). Its
only per-cell input, `overrides`, sets the class of a bay (glass, solid or nothing). Curva cannot move a mullion without
the stick placing it, so a grip would show a move that the geometry does not make.

## Example

A 6 m run with four bays of 1500 mm (mullions at 1500, 3000, 4500 mm). The person drags the mullion at 3000 mm to
3300 mm:

    mullion_positions: [{"index": 1, "offset_m": 0.3}]

Result: the mullion at index 1 is at 3300 mm; the bay before it is 1800 mm, the bay after it is 1200 mm, and the other
mullions stay at 1500 mm and 4500 mm.

Deleting the mullion at index 1 would give a single bay from 1500 to 4500 mm, with no mullion between them.

## Open

- Whether the index counts the run's end members.
- What happens when the mullion count changes: Curva's plan is to keep the offsets on the wall and drop them with a
  notice when the count changes, as the bay classes are kept.
- Whether OPO wants the offset in metres or as a fraction of the bay.
