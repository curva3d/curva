# Architecture solids: add and cut solids, kept editable

Status: draft for the coordinator's decisions. Not built.

## What the user gets

`AddSolids`, `SubtractSolids` and `ExtractSolids` for walls, slabs, roofs and columns: a solid picked
(any closed solid) is added to an object, or cut from it, and the object stays editable. `ExtractSolids`
takes an added or cut solid back out, where it was. Volume and plan take the solids into account.

## What exists

- `SlabAdd` and `SlabSubtract` are on the draft PR #1370 (`va-editing`). They edit a slab's outline and
  its holes, not a list of solids. They do not cover walls, roofs or columns.
- `RoofAdd` and `RoofSubtract` are on the unmerged branch `check/beam-cuts`. Not checked in depth.
- The solid difference used by `BooleanDifference` lives in `crates/curva-commands/src/commands/nurbs/solids/boolean_difference.rs`
  (`cut_in_turn`, `cut_through_grid`). It is in the command crate, so architecture cannot call it
  without moving it.
- The wall build returns the solids of a set of wall runs: `curva-architecture/src/walls.rs`, `build()`
  returns `Built { solids, hatches, doors, … }`. Each run becomes one closed solid, joined at the corners.

## Design

**Where the solids are applied.** After the object's body is built, in the same build that makes the
object's solids (`walls::build` for walls; the slab and roof builds for those). Cuts and adds are applied
in order to the built bodies. The built copy then holds the result, so the volume and plan quantities
read it with no change of their own.

**Storage.** A list on the object, in its own values: `solids`, each entry `{ "op": "add" | "cut", "body": id }`,
where `id` is a `Shape::Body` object in the document. Its geometry is kept in the object's frame, so the
solid moves with the object. ExtractSolids removes the entry and gives the body back as a document object at
the solid's place.

**Undo.** The history snapshot covers the list, the solid objects and the rebuild, so undo needs no work of its own.

**Tests (hand-worked, in both units).** A wall 4000 by 300 by 3000 mm: volume 3.60 m³. Cut a box of
1000 by 300 by 1000 mm: 3.30 m³. Add a box of 500 by 300 by 500 mm: 3.375 m³. Undo returns each. Extract
returns the cut box where it was.

## Open choices (for the coordinator)

1. Storage by reference to a solid object (above, moves with the object), or the solid inline in the object.
   Recommendation: by reference, so the solid stays selectable and editable.
2. Move the cut helpers out of the command crate into `curva-kernel` or `curva-architecture`, so the
   build can call them. Recommendation: `curva-architecture`, as a function `solid_difference` and
   `solid_union`, and let `BooleanDifference` call it too.
3. Order: walls first, then slabs, roofs and columns, one push each.
