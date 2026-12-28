# Request from opo-format/library for curved and leaning curtain walls

Status: open request, written by the architecture stream of Curva. Not an OPO change; the owner decides
whether to open it in the OPO repositories (`AGENTS.md`, OPO decision 0025).

## What Curva does now

- Curva builds the library object `curtain-wall-stick` (`library/objects/curtain-wall-stick/object.ifcx`)
  with one input, `surface`, and the values `base`, `top` and `lean`.
- A straight wall gives `surface.baseline` with two points, `base` and `top` in metres, and `lean` in
  degrees. This works, with the Lean option of `CurtainWall`.
- A curved path is divided by Curva into points one Across apart, and sent as a baseline of many
  points (`CurtainWall`, FromCurves mode). This works, but it is a faceted approximation, and the
  object puts a corner post at every point (see the first request below).
- A leaning curved wall is refused by Curva with a message, because the object cannot take it.

## What the object does now, as its file says

- `surface.baseline` takes a list of points in plan. Each straight run between two points is divided
  into bays by the module, and each point between two runs is a corner (outside or inside, by the
  turn). The object's description of the input says so.
- `surface.lean` is only for a baseline of one straight run. Its rule says: "A lean needs a baseline of
  one straight segment and an angle under 80 degrees." So a lean on any curve or polyline is refused.
- `surface.face` takes a flat convex polygon of three or more corners (a gable or a sloping front). A
  curved or non-planar leaning surface cannot be given as a flat face.
- A baseline has no arc or spline input. A curve must be divided by the caller.

## What is needed

1. **Smooth points on a baseline (no corner post where the baseline only bends gently).** Divided
   curves become many points, and each becomes a corner post today. Wanted: a way to mark a point as
   smooth (the baseline continues through it), so no corner post and no run end are made there. Name
   suggestion: a per-point flag, or `surface.baseline_smooth`, with the same turn values as now.
2. **A curve as input, or a divided baseline with the module given by the object.** Wanted: either
   `surface.curve` (an arc or spline in plan, which the object divides itself by `module`), or the
   current point list plus a guarantee that each run is divided at the module. Curva would then send
   the curve, not its own points.
3. **A lean on a baseline with more than one run.** Wanted: `surface.lean` accepted for a baseline of
   any number of runs, leaning about each run's own base line, positive towards the front (the same
   sign as now), or one lean for the whole curve that the object applies along its length. Say which.
4. **A leaning curved surface.** Wanted: either a non-planar face or a curved face (a ruled surface
   between the base curve and the top curve, offset by the lean), or a way to give a top curve and a
   base curve. A flat convex face cannot do this.

## Behaviour wanted

- A wall along a curve of radius 4 m, divided at a module of 1.5 m, shows smooth mullions, no corner
  post at each mullion, and corner posts only where the curve has a real corner.
- A leaning wall along a curve leans the same way along its whole length, with its top and base
  curves in the same plan as the glass; the plan drawing and the solids agree at the cut height, as
  they do for a straight leaning wall now.
- A lean given with a curved baseline is applied, or refused with the reason in its rule, as now.

## What Curva will do when this lands

Curva will send the curve (item 2) or the smooth points (item 1) instead of its own divided points,
and will accept a lean on curves (item 3), and remove the message that refuses it. The FromSurfaces
mode of `CurtainWall` (pull request 1702) refuses leaning and curved surfaces today. A leaning flat
rectangle could be accepted now, since the object takes a lean on one straight run; a leaning curved
surface needs items 3 and 4.

## Questions for OPO

- Is item 1 or item 2 the preferred route? Curva would use either.
- Is a lean on a multi-run baseline (item 3) in scope for the next OPO release?
