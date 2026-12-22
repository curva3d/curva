# Plain objects on levels (spec)

Status: **decided** (the four calls below, recorded 22 December 2026). The document part is built:
storing the level and offset, moving with the level in one undo step, and the refusal. The `.3dm`
part waits until levels are written to `.3dm` at all (see Files). Follows `levels.md` (walls on a
level) and `curtain-walls.md`.

## What this is

A plain object (a box, a curve, a surface, anything drawn in Curva that is not a wall, slab,
curtain wall, column or beam) can belong to a level. When its level moves, the object moves with it,
keeping its height above that level. It is the same idea as a wall's base offset, for any object.

Today a plain object has no level. Walls, slabs, curtain walls and (on another branch) columns and
beams do. So an architect who draws a box on the first floor and then changes the first floor's
height finds the box still at its old height.

## What is stored on an object

One optional field on `Object` (in `curva-document`), `level: Option<ObjectLevel>`, where
`ObjectLevel` holds:

- `id`: the level's **id**, not its name, so renaming a level changes nothing.
- `offset`: the object's lowest point above that level's elevation, in the model's unit. Stored when
  the object is put on the level. It is the thing that must survive a level change, so the absolute
  height is derived, never stored.

The field is saved in `.curva` only when it is set, so a file with no levels writes nothing new, and
files from before it open with `level: None`. An object with `level: None` behaves exactly as now.

## What happens

- **Putting an object on a level:** the object keeps its height. Its offset is its lowest point
  minus the level's elevation. Its geometry does not move. Undoable (one step, recorded by the
  caller).
- **Changing a level's elevation:** every plain object on that level moves by the change, with its
  walls and slabs, in one undo step. Its offset stays the same.
- **Taking an object off its level** clears the level. Nothing else changes.
- **Deleting a level** that has plain objects on it is refused, as it is for walls.
- **Undo** restores the object's level, offset and position together, as one step.
- **Plain objects do not reach the level above.** A wall reaches it so that its top follows; a box
  does not stretch. It can be moved with its level.

### Decided (coordinator's calls, 22 December 2026)

1. **A plain object moves with its level**, with its offset kept. Remembering only would leave the
   box at its old height after the floor moves.
2. **Deleting a level with plain objects on it is refused**, as for walls. The refusal should say
   how many objects there are and offer a way to select them. The document function returns `false`
   only; the message and the selection are the caller's, and are not built yet.
3. **Plain objects do not reach the level above.** A box has its own shape; stretching it is a
   different command.
4. **Rhino users see the level on each object.** The name is plain text in the `.3dm`, so it helps a
   file moved to another program.

## Files

- **`.curva`:** the field is saved with the object, only when set, as described above.
- **`.3dm`:** a Rhino file does not know Curva's levels. The plan is to store `curva.level` (the
  level's name) and `curva.level_offset` (the offset in metres) as key-value text on the object
  (`SetUserText`, the same mechanism as `user_text`). On open, the name finds the level; if no level
  has that name, the object keeps its height and loses the level, with a message. The id is only in
  `.curva`.

  **Finding (checked 22 December 2026):** nothing in `curva-3dm` reads or writes levels. A `.3dm`
  Curva writes does not carry them, and opening one gives a model with no levels. So the `.3dm` step
  needs levels written and read first, as a separate piece of work. `levels.md` said otherwise, and
  has been corrected.
- **DXF and DWG:** unchanged. They carry geometry, not levels, as `levels.md` says.

## What it changes for every object

- The field is written only when it is set, so an object with no level writes nothing new.
- Columns, beams, curtain walls and walls already store their level in their own way. They are not
  moved onto this field in this step. Plain objects get it first; the others follow later, when
  their own specs are updated.

## Not in this step

- Plan views per level, and cutting a plan at each level's height.
- Plain objects of a level in IFC (they have no IFC class).
- Changing levels from a list of many objects at once (a Levels panel "move all" action).
- The refusal's message and selection in the app (the document only refuses).
- The `.3dm` write and read of the level (see Files).

## Steps, each a small pull request

1. The field in `Object`, saved in `.curva` when set, and the levels functions with tests. **Built
   on this branch.**
2. The Properties row to put an object on a level, and its undo, in the app.
3. The refusal's message and selection, in the app.
4. Levels written to and read from `.3dm` (a prerequisite, found above).
5. `curva.level` and `curva.level_offset` in `.3dm`, after step 4.
