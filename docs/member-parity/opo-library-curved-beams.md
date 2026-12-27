# Request for opo-format/library: beams that follow a curved or sloped line

**From:** Curva, check/member-parity
**Needed by:** the beam command, for "follow a sloped or curved line" (VisualARQ parity, item 2)

## What Curva does today

A beam is a library object (`IfcBeam`) whose solid is an extrusion of its profile along a straight
chord from its first to its last path point. A beam whose path has more than two points, or whose
points are not on one straight line, cannot be drawn as one solid by the library, so the beam
command refuses it with the reason: "This beam's line is not straight: the library cannot sweep a
profile along a curve yet."

## What is asked

A sweep: the library takes a profile (outline and holes, in its own units) and a path of points
(polyline, or a curve with a tolerance) and returns one solid, with the profile kept upright along
the path, the roll of the profile about the path honoured, and the start and end cut planes applied
to the swept solid.

Inputs wanted, in this order:
1. `path`: points in model units, at least two; a curve may be given as its control or sampled points.
2. `profile`: outline and holes, as the own-profile values have them (see `OwnProfile`).
3. `roll`: degrees about the path, at each end (start and end values, linear between).
4. `start_cut` / `end_cut`: the cut planes, as `member_cuts` writes them.
5. `tolerance`: the maximum chord error when the path is a curve.

Output: one solid per member, with the same faces the extrusion gives for a straight member, so the
IFC writer and the quantities read it unchanged.

## Why

A sloped beam already works on its chord. A curved beam, or a beam through several points, needs the
sweep above; without it the beam stays a straight chord or is refused.

## Not in this request

Joints between beams (mitre, butt) are computed in Curva from the two beams' ends and do not need the
library.
