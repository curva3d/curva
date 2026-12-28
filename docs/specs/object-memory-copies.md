# Object memory: a copy of a surface or solid keeps its memory

Status: design, for review before it is built (coordinator to read; not to be queued before then).
Principle (Lourenço, 22 Dec): a copy takes its memory along and is independent. Editing one never changes the other; only blocks stay linked.

## Problem
A recipe's inputs are curves. A copy made alone of something built on a surface or solid (an extrusion, a mesh result, a patch, a sweep onto a body) keeps only its own curves, so its memory is lost. Its inputs are bodies, which the record cannot hold.

## Decision
1. The recipe holds its own private copy of a body input when the input is not a curve. A copy alone keeps that copy; a copy made with its inputs links to the copied inputs, as today for curves.
2. The body is stored once per file, keyed by a hash of its content. Copies that share a body store it once.
3. Older Curva: it opens the file, keeps every object as a plain shape with its current geometry, and shows a message. It never refuses the whole file. The plain shape is always written, so an old reader never needs the new record to show the object.

## Format
- `Recipe` gets a new field `bodies: Vec<BodyInput>` with `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. Each entry names the input position it stands for and a content key.
- `BodyInput { position: usize, key: u64 }`. In `LoftInput`, the position's slot stays `Copied`/`Linked` as an empty placeholder (`Copied` with a zero-length curve is NOT used; instead the slot is recorded as absent in the list above, so the existing curve inputs keep their order).
- Bodies live in the file's body table under their key (the same table that stores the object shapes), so `Body` is written once.
- Version: a recipe that uses `bodies` writes the record version `2`. Version 1 readers ignore the unknown field and see fewer inputs than the maker needs, so they keep the plain shape (point 3 above). A version-2 reader reads version 1 files unchanged (the field defaults to empty).

## Old-reader rule
An old Curva reads the new record: `bodies` is an unknown field and is ignored. The recipe then lists fewer usable inputs than its maker needs, so the old reader keeps the object's stored shape and marks it out of date with the existing message. It never remakes it, and the file is not refused.

## Making and following
- `input_shapes` takes a `BodyInput` entry for its position before a curve input; the body is used as the input shape.
- A copy alone takes the body copy, its own placement and nothing else. A move of an input does not move the copy.
- Undo: the body copy is part of the recipe, so an undo step restores it with the recipe. No separate undo state.

## Tests (to be written with the build)
- Save and reopen: a copied extrusion keeps its memory and its body round-trips.
- Shared body: two copies of one body store one body in the file (file size and body count).
- Copy between two files: copying the object into another document carries the body copy.
- Undo: copy, edit the original, undo; the copy is unchanged and remembers.
- Old reader: the same file read with the old rules (version-1 input list, no `bodies`) opens with the plain shape and the out-of-date message, and nothing is refused.

## Open
- The .3dm side (Rhino record for the body copy) is a second pull request, after this one, as the coordinator set. Until then, saving to .3dm says a copy loses its memory and does not drop it silently.
- Flip needs a flipped mark so a flipped object keeps its memory (coordinator, 27 Dec). Out of scope here.
