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

## Still missing or wrong

1. **One undo step for a whole block edit.** `BlockEdit` runs twice (start, save) and each run
   records its own undo step, so one edit is two steps. The undo mark has to be kept in the
   document between the two runs and squashed at save (`Document::undo_mark`, `squash_undo`).
   Not done: the command is a new struct each run, so the mark must live in the document state.
2. **The rest of the model is not dimmed while editing.** `start_block_edit` hides the instances
   but nothing dims the other objects. Needs the viewport to draw objects outside the edit in a
   dimmed colour: a curva-viewport change (outlines and style), not done here.
3. **Rotation rubber line.** The rotation prompt previews the insertion point, but no line runs
   from the point to the pointer. Needs a rubber-line preview in curva-viewport; not verified.
4. **Block has no preview.** The base point is picked with no picture of the result. Not done.
5. **Linked blocks** (out of scope here; they need files, so they are listed only):
   - a linked definition should reload when its `.curva` file changes:
     `Document::set_definition_objects` exists, but no watcher or reload command calls it;
   - `Document::embed_definition` exists, but no command runs it (the panel only).
   Needs: a file watcher or a reload step, and an `Embed` command.
6. **The Blocks panel is not changed.** It already has rename and a count; the new
   RenameBlock and CountBlock are command-line commands only. No new panel design was made (per
   the owner's instruction).
7. **Rhino check not done.** Behaviour in Rhino 8 for the rotation pick, the scale pick, the
   preview and RenameBlock/CountBlock still needs a look in Rhino 8 on this PC.
