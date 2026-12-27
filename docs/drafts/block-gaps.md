# Blocks: what main has, what this branch adds, what is still missing

Written from main by reading the code, not by running it. Nothing here is compiled or tested in
Rhino yet; the commits on `check/block-gaps` are marked uncompiled.

## Already on main (checked in the code)

- **Block**: makes a definition from the selection, with a base point picked with snaps, then a name.
- **Insert**: by name, or a `.curva` file (`Linked` keeps the file). Insertion point picked with
  snaps; scale typed; rotation typed.
- **BlockEdit**: starts editing in place through an instance (the instances hide, the objects
  come into the model); a second run saves and every instance follows.
- **ExplodeBlock**, **ReplaceBlock**, **SelBlockInstanceNamed** (selects every copy by name),
  **BlockManager** (panel), **Purge** (unused definitions, `PurgeWhat::blocks`).
- **Nested blocks**: `Document::block_contains(outer, inner)` checks any depth.

## Added on `check/block-gaps`

- **Insert: rotation picked on screen.** The rotation step takes a point; the angle is measured
  from the insertion point to that point. Test: `a_rotation_picked_from_the_insertion_point_turns_the_instance`.
- **Insert: scale picked on screen.** The scale step gives the insertion point as its `from`, so a
  click gives the distance. (Test not written: a click is not reachable from `run`.)
- **Insert: preview while placing.** Before the insertion point is given, the block's curves and
  solids follow the pointer; after it, they sit at the point and turn with the pointer once the
  scale is set. Test: `the_preview_sits_at_the_pointer_until_the_point_is_given`.
- **A block cannot contain itself.** Insert refuses a definition that contains, or is, the block
  being edited. Saving an edit refuses when an object in the edit is an instance that would
  contain the edited block (`Document::block_edit_would_contain_itself`). Tests:
  `a_block_cannot_be_inserted_into_itself_while_it_is_edited`, and the existing
  `a_block_cannot_contain_itself` in the document tests.
- **RenameBlock**: renames a definition; a taken name is refused. Test: `rename_changes_the_name_and_refuses_a_taken_one`.
- **CountBlock**: says how many copies a block has and selects them all. Test: `count_selects_every_copy_of_the_block`.

## Done on `check/block-gaps-2` (uncompiled)

- **One undo step for a block edit.** The start records the undo mark and the state before the
  edit in the document (not saved); saving squashes everything since the mark into one step;
  `BlockEdit` no longer records undo itself. Undo during an edit stops at its start.
- **Cancel.** `CancelBlockEdit` puts the model back to the state before the edit and drops the
  edit's steps from the undo list.
- **Saving the document during an edit** finishes the edit first, so the file never holds copies
  standing in for a block. Autosave and the recovery copy (`write_copy`, which cannot change the
  document) still write the edit as it stands: not fixed.
- **Dimming.** Objects outside the block being edited draw as locked (grey) and cannot be
  picked; they stay snappable. The outline cache redraws all objects when an edit starts or ends.
- **Block preview.** While the base point is asked, the curves the block would hold show.
- **Rotation rubber line.** The rotation prompt uses the same base-point preview as Scale, so it
  gets the same rubber line. Not seen on screen yet.

## Still missing or wrong

1. **Closing the window during an edit** is not checked here: a save from the close prompt
   finishes the edit; discarding leaves the file as it was on disk.
2. **Linked blocks** (out of scope here; they need files, so they are listed only):
   - a linked definition should reload when its `.curva` file changes:
     `Document::set_definition_objects` exists, but no watcher or reload command calls it;
   - `Document::embed_definition` exists, but no command runs it (the panel only).
   Needs: a file watcher or a reload step, and an `Embed` command.
3. **The Blocks panel is not changed.** It already has rename and a count; the new
   RenameBlock and CountBlock are command-line commands only. No new panel design was made (per
   the owner's instruction).
4. **Rhino check not done.** Behaviour in Rhino 8 for the rotation pick, the scale pick, the
   preview, the dimming, the one-step undo, and RenameBlock/CountBlock still needs a look in Rhino 8
   on this PC.
