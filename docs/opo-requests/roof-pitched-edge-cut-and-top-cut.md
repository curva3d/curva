# Request: edge cut and hip top cut for the library's RoofPitched object

Asked for by the Curva roof work (VisualARQ gap items 3 and 4). For the object `RoofPitched`
(library asset `assets/RoofPitched/object.ifcx`), not `IfcRoof`.

## What Curva needs

1. **Edge cut, per edge of the boundary.** Each edge of the outline takes one of three cuts,
   as VisualARQ offers them:
   - `flat`: the edge is cut level, so the roof's edge is horizontal.
   - `plumb`: the edge is cut vertically.
   - `square`: the edge is cut square to the slope.
   Default: `flat` on every edge. It is a list with one entry for each boundary edge, in the
   order the boundary gives them, like the per-edge slopes the roof already has.

2. **Top cut height, for hip roofs.** A hip roof's top is cut flat at a set height, in metres,
   measured like the roof's other heights. Default: none (the hip comes to a point).

## Why

Without these inputs the RoofEdge command and the Properties row cannot show or set an edge cut,
or a hip's top cut, and Curva would have to store them outside the object, which breaks the rule
that an object keeps how it was made.

## What the object should do with them

- Both are read when the roof is built, so a change moves the roof and one undo puts it back.
- An edge cut that the roof's shape cannot take (for example a plumb cut on a gable end) is
  refused with a reason, in the same way as a per-edge slope is refused today.
- Both are shown in the object's properties, with the same names as above.
