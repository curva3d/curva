# Styles panel

One panel for the styles of every kind. It replaces a window per kind. It opens from the style commands (`SlabStyles` on slabs, `WallStyles` on walls, and the same for columns, beams, curtain walls and roofs), and from "Edit style" in Properties on an object's own style. Each opens the same panel on that kind, with the object's style selected in the latter case.

Status: spec, approved with changes (22 Dec 2026). Code for steps 1 to 3 may start; the drawing waits until the owner says yes to the interface pictures.

## What it does

- **List.** The styles of one kind, by name, with how many objects use each.
- **Add, duplicate, rename, delete.**
  - Add makes a style with the kind's default layers or sizes.
  - Duplicate copies a style under a free name (`Name (2)`).
  - Rename changes the name. Objects follow it, because they keep the style's stable id, not its name (styles storage, #1400).
  - Delete is refused while any object uses the style, and the message says how many. A refused delete changes nothing.
  - The built-in `Default` style can be edited, but it cannot be deleted or renamed, and the panel says so.
- **Layers** (wall, slab, roof, curtain wall where it has layers). Each layer has a function, a thickness in millimetres, a core flag, and a material. A layer with no material shows as "No material" and builds as the neutral material (#1407). Layers are added, removed and reordered; a layer keeps its id when it moves.
- **Sizes** (column, beam, door, window, opening). Each named size has its numbers. Adding, renaming and removing a size follow the same rules as styles.
- **Linked objects update.** Editing a style's layers or sizes changes every object that uses it. The update is one undo: one edit, one undo step, however many objects change. Columns and beams use `refresh_members` (#1414): a member on a named size is brought up to the style's numbers, and a member whose size is gone turns to `Other`. Members on `Other` are not touched.
- **Overrides.**
  - Giving an object a different style drops that object's own values (a slab's own thicknesses, #1407).
  - Editing the style keeps every object's own values. The panel says how many linked objects have their own values.

## Look

Follow the look in the Frame spec (#1403, `docs/specs/ui-frame.md`): a floating panel, colours and spacing from the theme, dark and light. No new colours in the panel code.

## Steps (each its own PR, each draft until CI is green)

1. **The list.** The panel shell, opened by a kind's style command or by "Edit style" in Properties. Lists the styles of that kind with their usage counts. Test: the list shows the document's styles of one kind only.
2. **Add, duplicate, rename.** Tests: a duplicate gets a free name; a renamed style keeps its objects; `Default` cannot be renamed.
3. **Delete, refused while in use.** Tests: a style in use is not deleted and the message gives the count; an unused one is deleted; `Default` cannot be deleted.
4. **Layers and sizes, with linked members.** Editing layers (wall, slab, roof) and sizes (column, beam, door, window, opening) with one undo per edit. For columns and beams this step calls `refresh_members`, so editing a column's size updates the columns on it. Tests: one edit updates every linked object; one undo restores them all; the override count is right.
5. **Section preview of the layers, drawn to scale.** Waits for the owner's yes to the interface pictures.

## Not in this spec

- Curtain wall style layers: those are curtain wall step 2 (`docs/specs/curtain-walls.md`).
- Per-object overrides beyond the rule above: they stay on the object.
- Paste of styles between files: #1414.
- Material picking: a simple list of the library's materials for now; a material library is later.

## Dependencies

- #1392 styles types, #1400 styles storage (stable layer ids, material per layer).
- #1407 slab storage, #1418 Slab style choice.
- #1414 `refresh_members` (columns and beams).
- #1403 the Frame interface spec for the look.