# RoofSubtract and RoofAdd: design note

Branch `check/roof-edit`. Written before the build, as the coordinator asked.

## What they are for

VisualARQ's roof edit commands take a roof already made and cut it away from a solid (`vaRoofSubtract`),
or join a solid to it (`vaRoofAdd`). Use case: a dormer or a chimney that is cut out of a roof, or an
extension roof that is joined to the main one. Not checked against VisualARQ's help page in this note;
the behaviour below is the one the names suggest, and should be checked against that page before a
release.

## The trouble: parametric or not

VisualARQ keeps the roof parametric: the cut or the join stays editable. OPO cannot yet hold added or
subtracted solids on an object; that is open issue
[#276](https://github.com/opo-format/library/issues/276) ("an optional ordered list of added and
subtracted solids, applied after the recipe"). Until it lands, a roof cut or joined in Curva can only be
a plain solid made with Curva's own boolean, the same way `RoofExplode` leaves a roof as plain solids.

## Recommendation

1. **Plain solids now, like `RoofExplode`.** Both commands take the roof's built solids (placed where the
   roof stands), combine them with the picked solids using Curva's kernel boolean, and replace the roof
   with the one result on the roof's layer. One undo step.
2. **Follow the Curva boolean defaults.** The picked solids are used up, as `BooleanDifference` and
   `BooleanUnion` do by default (`DeleteInput` and `DeleteCutters` on).
3. **Switch to parametric when OPO #276 lands.** Then both become an OPO list of added and subtracted
   solids on the roof, and the plain-solid result is replaced by it. Until then the result is no longer a
   roof and cannot be edited as one; the design says so in the command's reference row.

## Details

- `RoofSubtract`: pick the roof, then the solids to cut with. The roof's solids are united, then each
  cutter is taken away. A roof cut away entirely is removed with nothing left.
- `RoofAdd`: pick the roof, then the solids to add. The roof's solids and the added ones are united into
  one result.
- Errors: a pick that is not a roof, or a roof not yet built, is left alone; if no roof is picked the
  command says so. Kernel failures are shown as the boolean commands show them.

## Tests

Each command: a roof and a box, one undo brings both back, and the roof is gone with one result after
the command.

## Plan once object memory lands

The coordinator's direction: keep these two on `check/roof-edit` and do not open a pull request for them
yet. The plain-solid result is a stop-gap that loses what the roof was made from. "Build object memory
into Curva" is building one general record of an object's maker, options and inputs. Once that is in:

- A cut roof keeps its roof and its cutter as inputs, with the cut as its recipe, so it stays a roof and
  remains editable: change the roof, or the cutter, and the cut follows.
- `RoofAdd` does the same with the added solids as inputs.
- Until then, `RoofSubtract` and `RoofAdd` stay on the branch unmerged. `RoofChangeSlopeAngle`, 3Point
  mode and `RoofExplode` do not depend on this and can go ahead by themselves.
