# Scale and Orient with Copy lose object memory (note only)

**Status:** the fault is still present on `origin/main` and on the branch of open PR #1736 (`check/transform-daily-3`).
PR #1736 rewrites these commands, so it is noted here and not fixed on this branch.

## Where

- `crates/curva-commands/src/commands/edit/stretch.rs:89-101`: `put(copy = true)` calls
  `doc.add_shape_on(shape, layer)`, which keeps the layer and nothing else. On #1736's branch it is still at
  `stretch.rs:94`.
- Callers that copy this way: `scale2d.rs:129`, `scale1d.rs:216`, `scale_nu.rs:93`, `orient.rs:246`.

## What goes wrong

A loft built with History on (`curva_document::history`), then scaled or oriented with Copy: the copy is a plain
body with no recipe, so it does not keep its loft memory. The Copy command does keep it, through
`copy_memory_of` and `add_shape_with_memory` (`history.rs:508`, `:528`).

Failing example: loft "Pier" from curves A and B; Scale with Copy; delete A. The copy does not get its curves
back, unlike a copy made by the Copy command.

Not verified: whether `add_shape_on` also drops the name and user text. It is in `curva-document/src/lib.rs`,
which was not read. The signature suggests it does.

## Fix to make once #1736 is in main

Use the same path the Copy command uses (`copy_memory_of` followed by `add_shape_with_memory`) in `put` when
`copy` is set, so the copy keeps the loft memory and is independent of the original. Check the name and user
text while there.
