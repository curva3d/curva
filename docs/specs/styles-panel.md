# Styles panel

One panel for the styles of every kind. It replaces a window per kind. Opened by the style commands: `SlabStyles` on slabs, `WallStyles` on walls, and the same for columns, beams, curtain walls and roofs. Each opens the same panel on its kind.

Status: spec, for the coordinator to read before any panel code. No panel code until it is approved.

## What it does

- **List.** The styles of one kind, by name, with how many objects use each. The list is the only place a style is chosen for editing.
- **Add, duplicate, rename, delete.**
  - Add makes a style with the kind's default layers or sizes.
  - Duplicate copies a style under a free name (`Name (2)`).
  - Rename changes the name; objects follow it, because they keep the style's stable id, not its name. Stable ids come from the styles storage (#1400).
  - Delete is refused while any object uses the style, and the message says how many. Nothing is changed by a refused delete.
- **Layers** (wall, slab, roof, curtain wall where it has layers). Each layer has a function, a thickness in millimetres, a core flag, and a material. A layer with no material shows as "No material" and builds as the neutral material (#1407). Layers are added, removed and reordered; a layer keeps its id when it moves.
- **Sizes** (column, beam, door, window, opening). Each named size has its numbers. Adding, renaming and removing a size follow the same rules as styles.
- **Linked objects update.** Editing a style's layers or sizes changes every object that uses it. The update is one undo: one edit, one undo step, however many objects change. Columns and beams already have `refresh_members` (#1414), which brings each member on a named size up to the style's numbers and turns a member whose size is gone to `Other`. The panel calls that for each kind, and the caller records one change.
- **Per-object overrides** stay on the object. A slab's own thicknesses (#1407) are not edited in the panel; they are changed on the slab. Changing a style drops an object's overrides, as the slab rules already do.

## Look

Follow the look in the Frame spec (#1403, `docs/specs/ui-frame.md`): a floating panel, colours and spacing from the theme, dark and light. No new colours in the panel code.

## Steps (each its own PR, each draft until CI is green)

1. The panel shell: opened by a kind's style command, lists the styles of that kind and the usage counts. Read-only. Test: the list shows the document's styles of one kind only.
2. Add, duplicate, rename, with the usage count kept up to date. Tests: a duplicate gets a free name; a renamed style keeps its objects.
3. Delete, refused while in use. Test: a style in use is not deleted and the message gives the count; an unused one is deleted.
4. Layers and sizes editing for wall, slab and roof (layers), and column, beam, door, window, opening (sizes). One undo per edit. Tests: one edit updates every linked object; one undo restores them all.
5. Wire the kinds that have members to `refresh_members` (columns and beams from #1414).

## Not in this spec

- Curtain wall style layers: those are curtain wall step 2 (`docs/specs/curtain-walls.md`).
- Per-object overrides: stay on the object (slab overrides are #1407).
- Paste of styles between files: #1414.
- Material picking: a simple list of the library's materials for now; a material library is later.

## Dependencies

- #1392 styles types, #1400 styles storage (stable layer ids, material per layer).
- #1407 slab storage, #1418 Slab style choice.
- #1414 `refresh_members` (columns and beams).
- #1403 the Frame interface spec for the look.