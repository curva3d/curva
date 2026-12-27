# Shaft and opening grips: what is not yet checked

The grips for a selected rectangle (a floor opening or a shaft) and the shaft's top and base arrows are on
`check/shaft-grips`. Nothing was compiled or run on the PC where this was written. These are the points to check in
the cloud build and in the app:

- **Level units.** The shaft arrows snap to `Level.elevation`, which is read as model units, the same units as the
  points' z. If levels are stored in another unit, the snap is off by that factor.
- **Slab edge.** `Document::hole_fits_slab` checks the new corners against the boundary of the slab the curve is a
  hole of. It returns nothing for a curve that is no slab's hole, so a free opening is not refused. Not tested.
- **Hole links.** A hole follows its curve through the hole-link system. Replacing the curve's shape may need a call
  that remakes the hole, or the slab may keep its old outline. Check that the hole moves with the opening.
- **Slab corner grips.** A hole's corners may also show the slab's own corner grips. Check which grip wins.
- **Side sizes.** A closed rectangle now shows four "Side" rows instead of its segment rows. Check that a slab hole
  that is a rectangle still reads well.
- **Corner past its opposite.** A corner dragged across the rectangle turns it inside out (the sides keep their
  lengths in the mirror). It is allowed, as long as each side stays above the least allowed.
- **Thin shafts.** The top and base arrows sit over the outline's middle and can overlap when the shaft is shallow.
- **Undo.** Each drop is one undo step through the undo mark. The shaft span uses `set_shaft`, which records nothing
  itself, so the step is taken by the grip.
