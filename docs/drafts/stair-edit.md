# Stair handles: what exists and what is missing

Branch `check/stair-edit`, from `check/stairs-daily-review` (f1086eec0). Draft, written before any build.

## What a selected stair has today

- **Point grips.** Each point the stair was drawn through (its `PATH`) has a grip. Dragging one moves that point and rebuilds the stair (`stair_edit::move_point`).
- **Kind change by corner.** A corner dragged off its right angle changes the stair's kind (straight, L-shaped, walkline), and drags back to restore it.
- **Spiral radius.** A spiral's outer diameter follows the drag of its second point.
- **Size and style in the model.** `Size { rise, width, going }`, `Style::{Default (landing), Balanced (winders)}`, `turn_left`. Built through `stairs::values`.
- **Railings and slab cut.** Railing switches on each side (`RAILING_SWITCHES`) and the slab's `stair_cut` / `stair_clearance` values exist.

## What is missing against an architect's pull

1. **Width on one side, the other side staying.** Today width is set on both sides together (`left_width` and `right_width` both `width / 2`). Needed: a grip on each side that changes that side alone.
2. **Start and end of each flight.** Needed: a grip at the start and at the end of each flight that moves it along the flight, and keeps the number of steps by the comfort rule.
3. **Moving a landing along the flight.** Needed: a grip on a landing that slides the landing along its flight, the flights either side changing length.
4. **Turning an L into a U by its last flight.** Needed: a grip on the last flight that turns it to make a second landing and a U shape. This is a new kind of stair (U-shaped), not in `stairs.rs`.
5. **Walking line direction.** Needed: a control that swaps which way the stair goes up and down (`turn` or the path's direction), keeping the drawn line.
6. **Rise follows the levels.** Needed: when a level's height changes, the stair's rise follows it. Today the rise is a fixed value.

## Not in the code (must be made)

- **Comfort rule (2R + G).** No check exists in `stairs.rs` or `stair_clearance.rs`. A step count rule needs the going, the rise, and a range. I will write it as a pure function with hand-worked tests, and say so in the report.
- **Going and rise beside the pointer.** Needs a readout while dragging, as the room area does.
- **Refusal with the reason.** An impossible stair (rise per step over the riser limit, going below the minimum, or no room for the flight) is refused with a message, and the stair keeps its last shape.

## Existing links to keep working

- Railings follow the stair (`RAILING_SWITCHES`, the OPO railing library).
- The slab's opening follows the stair: `stair_cut` on the slab names the stair, `stair_clearance` the head room. The hole must be remade when the stair changes (the same fix as shafts: `replace_shape_and_refresh`).

## Build order

1. Width on one side (smallest, one value).
2. Start and end of a flight, with the comfort rule and its tests.
3. Landing along the flight.
4. L into U by the last flight (new kind).
5. Walking line direction swap.
6. Rise follows levels.
7. Readout while dragging, refusal reasons, railing and slab opening check.

Tests: each step hand-worked in millimetres and in metres, by position, as for the table and room work.
