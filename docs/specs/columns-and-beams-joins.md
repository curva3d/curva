# Joins and end cuts for columns and beams (design, not committed)

Status: draft for review. Follows `docs/specs/columns-and-beams.md` (joins and end cuts are in this
milestone). Nothing here is built or committed yet.

## End cuts: from OPO

`structure-beam` and `structure-column` in opo-format/library take `start_cut` and `end_cut`,
each `square` or a plane given by its normal (`start_cut_nx`, `_ny`, `_nz`, and the same for end).
The library documents a mitre as a plane through the shared end point, whose normal is the
bisector of the two members' directions. So:

- A square end: the default. No work for Curva.
- A mitre between two members: Curva computes the bisector from the two directions and writes it
  into each member's end cut normal. Curva does not compute the cut geometry itself.
- A cut to a column face: not a plane through the end point, so it is a join (below), not an end cut.

Waits on: the loader step (the library objects are not readable on the pinned opo-rs yet).
Until then, end cuts are designed here and tested against the bundled `IfcBeam` template, which has
the same plane inputs in its older form if they exist there. (To check before building.)

## Joins: in Curva

A join stops a beam at a column's face or at another beam. OPO has no join parameter, so Curva
computes it.

### Beam to column

Already drafted in `crates/curva-architecture/src/member_joins.rs` (not wired in, not committed):

- `Footprint::contains` and `Footprint::exit_distance`: the plan ray from a beam end, and the
  distance to where it leaves the column's footprint.
- `trim_end_to_face`: moves the beam end that lies in the column out to that face, keeping a
  sloped beam's slope. Returns nothing when the end is outside, the beam is vertical, or the beam
  lies inside the column.
- Tests: along x, diagonal corner, sloped, off-centre, outside, vertical, inside, bad index.

Known limit: heights are not checked, so a beam end counts as in a column when it is in the
footprint in plan. A column whose top is below the beam's level still trims it. Fix in the join
step, not here.

### Beam to beam

Not drafted yet. Plan: two beams that meet at an end point in plan are mitred, each end cut
with the plane through the shared point whose normal is the bisector of the two directions
(OPO's rule), so the two members meet without overlap. Only when the two directions are not
parallel, and only for mitres; a beam that ends on another beam's side is a join to a face, which
is the same as the column case, with the other beam's footprint.

## Order of work

1. Wire `member_joins.rs` into the crate, build and test it (after the styles branch is approved,
   so both land in their own commits).
2. Beam to column join, with the trim applied to the beam's path before OPO's solids are made.
3. End cuts from OPO's plane inputs, once the loader is in.
4. Beam to beam mitre.

## Open for the owner

- Whether a beam to column join uses the column's top height, not only plan, before the join
  step lands.
