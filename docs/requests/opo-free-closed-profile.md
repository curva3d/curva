# Request to OPO: a free closed profile for columns and beams

Status: a request to OPO, not filed. For the OPO maintainers to decide.

## What Curva needs

A column or a beam takes its cross-section from a profile family: a rectangle, a circle, a
steel shape, and the like. A designer also wants to draw any closed curve, and have the member
sweep that shape along its path (its two points, as OPO's `linear` archetype already does).

Curva does not want to sweep the curve itself. Members should keep OPO's profile model, so the
profile has to come in through OPO.

## The object needs

- An input named `profile_curve` (or similar), holding a closed planar curve in the member's
  section plane, in OPO's units (millimetres).
- A way to say the section is "free": the profile value is the curve, not a family name.
- The sweep along the path to use that curve as the cross-section, with the same roll,
  justification and extensions as the family profiles.
- The same report from the engine that a family profile gives, so Curva can show the solids.

## One example

A column with a free profile: a closed polyline with four points, `(0, 0)`, `(300, 0)`,
`(300, 200)`, `(0, 200)`, and the path from `(0, 0, 0)` up to `(0, 0, 3000)`. The column should
come back as a box 300 mm by 200 mm, 3000 mm tall, with its roll and justification as the
values say.

## Why now

Curva's columns and beams can already be placed from a family profile. The picked-curve
profile is the remaining gap in the "Change geometry: pick another closed curve" row of the
parity notes for columns (`docs/commands/visualarq-tests/parity/09-columns.md`). Until OPO has
it, that row waits on OPO.
