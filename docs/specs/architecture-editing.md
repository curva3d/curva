# Editing existing architecture objects (VisualARQ parity)

Small commands that change objects already in the model. Each is one undo step.

- **WallReverse**: pick walls; each path runs the other way. Doors and windows stay in place in the building: their distance becomes length minus distance, and hinge and swing sides swap with the wall's.
- **Flip**: walls as WallReverse; doors and windows open to the other side.
- **SlabFromCurves**: already `Slab` with the `Curves` option; no separate command.
- **SlabAdd / SlabSubtract**: pick slabs, then closed polylines. Plan union / difference at the slab's height (the `geo` crate, already used for wall layers). A slab split in two becomes two slabs; one with nothing left is removed.
