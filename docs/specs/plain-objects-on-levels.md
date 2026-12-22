# Plain objects on levels (spec, draft)

Status: **draft for the owner's decisions.** No code yet. Follows `levels.md` (walls on a level) and
`curtain-walls.md`. Questions only the owner can answer are marked **Owner**, each with a
recommendation.

## What this is

A plain object (a box, a curve, a surface, anything drawn in Curva that is not a wall, slab,
curtain wall, column or beam) can belong to a level. When its level moves, the object moves with it,
keeping its height above that level. It is the same idea as a wall's base offset, for any object.

Today a plain object has no level. Walls, slabs, curtain walls and (on another branch) columns and
beams do. So an architect who draws a box on the first floor and then changes the first floor's
height finds the box still at its old height.

## What is stored on an object

One new field on `Object` (in `curva-document`), optional, so every file from before still opens:

- `level`: the level's **id**, not its name, so renaming a level changes nothing.
- `level_offset`: the object's height above that level's elevation, in the model's unit. Stored
  when the object is put on the level, and kept until the object is moved off it.

An object with `level: None` behaves exactly as now. Nothing changes for a model with no levels, the
same promise `levels.md` makes for walls.

Why an offset, not an absolute height: the object follows its level, so the offset is what must
survive a level change. The absolute height is derived, never stored.

## What happens

- **Putting an object on a level** (Properties, "Level" row, as for walls): the object keeps its
  height. Its offset becomes its height minus the level's elevation. Undoable.
- **Changing a level's elevation:** every object on that level moves up or down by the change, in
  one undo step, together with the walls, slabs and doors already on it (`levels.md`, "Changing a
  level's height moves everything on it").
- **Moving the object** off its level, or changing its height in Properties, clears the level or
  updates the offset. A plain object's height is only edited in Properties, not by its own commands
  (commands that move an object in plan keep it on its level).
- **Deleting a level** that has plain objects on it is refused, and says how many, as for walls.
  Nothing is moved to another level without the user asking.
- **Undo** restores the object's level, offset and position together: one undo step per user
  action, as `levels.md` requires.
- **Plain objects do not reach the level above.** A wall reaches it so that its top follows; a box
  does not stretch. (It can be moved with the level.)

### Owner

1. **Should a plain object move with its level, or only remember it?**
   Recommendation: **move with it**, with the offset kept. Remembering only would leave the box on
   the old height after the floor moves, which is the problem this spec is for.
2. **Deleting a level with plain objects on it:** refuse, or unassign them and keep them where they
   are?
   Recommendation: **refuse**, as for walls. Unassigning silently leaves objects floating at a height
   they no longer relate to a floor.
3. **Should plain objects reach the level above** (stretch to its height, as walls do)?
   Recommendation: **no**. A box has its own shape; stretching it is a different command and a
   different question.

## Files

- **`.curva`:** the two fields are added to the object record with serde defaults, so old files open
  and new files open in older Curva as objects with no level.
- **`.3dm`:** a Rhino file does not know Curva's levels. Two options, both kept as key-value text on
  the object (`SetUserText`, the same mechanism as `user_text`):
  - store `curva.level` as the level's name and `curva.level_offset` as the offset in metres.
    Rhino users can read both, and a file opened without the level still has the object at the
    right height.
  - store the level's id instead. Shorter, but meaningless to Rhino.

  Recommendation: the **name and offset**, with the id only in `.curva`. On open, the name finds the
  level; if no level has that name, the object keeps its height and loses the level, with a message.

  Open: the current `.3dm` writer does not yet write levels at all (`levels.md` says they "come back
  from a `.3dm` Curva wrote", but I did not find that in `curva-3dm`). That has to be checked before
  this step is built.
- **DXF and DWG:** unchanged. They carry geometry, not levels, as `levels.md` says.

### Owner

4. **Should Rhino users see the level on each object** (the `curva.level` text), or should it stay
   hidden inside Curva's own file?
   Recommendation: **visible**. It is plain text, it helps a file moved to another program, and it
   costs nothing.

## What it changes for every object

Adding a field to every object is the part that touches most code, so it has its own rule:

- The field is written only when it is set, so an object with no level writes nothing new. Existing
  files and tests keep their exact bytes.
- Columns, beams, curtain walls and walls already store their level in their own way. They are not
  moved onto this field in this step. Plain objects get it first; the others follow later, when
  their own specs are updated.

## Not in this step

- Plan views per level, and cutting a plan at each level's height.
- Plain objects of a level in IFC (they have no IFC class).
- Changing levels from a list of many objects at once (a Levels panel "move all" action).

## Steps, each a small pull request

1. The two fields in `Object`, saved in `.curva`, with a test that an old file opens with no level.
2. Putting an object on a level (Properties), its offset, and undo.
3. A level's elevation change moves its plain objects, in one undo step, with tests.
4. Deleting a level with plain objects is refused.
5. `.3dm` write and read of `curva.level` and `curva.level_offset` (after the `.3dm` writer is
   checked for levels, see above).
