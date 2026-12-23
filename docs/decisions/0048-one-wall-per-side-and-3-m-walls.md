# 0048: Each straight side is its own wall, and new walls start 3 m high

**Status:** Decided by the owner in chat · 13 December 2026 (one wall per side) and 14 December
2026 (3 m walls, and the test changes for both: "agreed"), relayed by the orchestrator. Details
settled by the orchestrator on 13 and 14 December (`status/orchestrator.md`). Shipped in 0.1.9.

**What was decided.**
- **One wall per straight side.** However a wall is drawn (a run of clicks, a rectangle, from a
  polyline), each straight side becomes a wall object of its own, with its own values. OPO joins
  them at the corners (decision 0043). Drawing them is one undo. Dragging a corner moves both
  walls. A door stays on the side it was placed in.
- **Walls saved by 0.1.8 are opened as they are**: a wall stored with several sides is never split
  without saying so.
- **New walls start 3 m high** instead of 2.7 m. Walls already stored keep their height. Tests that
  need 2.7 m say so explicitly.

**Why.** The owner's reasons were not written down with his answers. The likely ones, to
verify with him: architects expect to select, change and delete one side of a building without
touching the others, as in VisualARQ, Archicad and Revit, and a side with its own type, height and
layers needs to be its own object. 3 m is a common floor-to-floor height and fits the levels that
came in 0.1.9.

**What was rejected.** Not recorded. The model it replaced, one wall object for a whole run, is
what 0.1.8 did.

**Consequences.** The walls spec ([OPO walls and doors](../specs/opo-walls-and-doors.md), section 2)
says the same. Corners became the first work after this (#1228): walls of different heights now
fill their corner.

**Revisit if** users find themselves selecting every side again and again for one change; then a
way to pick a whole run (like a chain selection) comes before any change to the model.
