# Layers and selection as a Rhino user uses them daily: audit on main

Read from the code on `check/layers-daily` (from main). Nothing compiled or run. "Verified" means
read in the code; "not checked" means I did not read it and it needs a Rhino look or a test.

Overlap checked first: open pull requests #1512 (levels: hide, isolate, show all) and #1433 (hide,
group, ungroup, rename by id set) touch the same commands; branches `check/everyday-tools-2`,
`check/panel-and-selection-hits` and `check/view-layers` were not read for this audit.

## Layers

| Item | Exists | Right / says what it did |
|---|---|---|
| Sublayers | Document: `add_sublayer`, `set_layer_parent`, `layer_tree`. Panel only | Verified: a hidden or locked parent hides or locks its children by chain, and each child keeps its own flag, so showing the parent restores them. No command makes a sublayer. |
| Hide / lock a layer | Document: `set_layer_visible`, `set_layer_locked`. Panel only | Verified: refused without a message when the layer is current (lock) or under a parent that is off or locked. The panel shows nothing either. **Gap: silent refusal.** |
| Delete a layer | Document: `delete_layer`. Panel and new `DeleteLayer` | Verified: refuses the current layer and any layer or sublayer with objects. The panel said nothing; `DeleteLayer` now says which (added here). Rhino deletes the objects too when asked; not done. |
| Rename a layer | Document: `rename_layer`. Panel and new `RenameLayer` | Verified: `RenameLayer` refuses a name another layer has (added here). The panel's rename does not check duplicates (not checked). |
| Move objects to a layer | `ChangeLayer`, `move_to_layer` | Verified: moves objects; `ChangeLayer` exists. Not checked: whether it reports a count. |
| Match a layer | Not a command | **Missing.** `MatchProperties` exists; whether it copies the layer was not checked. |
| Change several at once | `ChangeLayer` for a selection | Verified: takes the whole selection. |
| OneLayerOn | New `OneLayerOn` | Was missing. Turns one layer on, the rest off, one undo step. The current layer cannot be turned off, so it stays on, and the message says so. |
| Layer states (save and restore) | Not present | **Missing.** No state record in the document; the panel has no save either. Needs a document type and two commands. Not started. |
| Layer colour, linetype and print width followed by objects | `ByLayer` (linetype), `print_width.resolved(layer)`, `set_layer_colour`, `set_layer_linetype`, `set_layer_print_width` | Verified: objects read their layer's colour, linetype and print width when they are set to by-layer. Not checked in a file. |

## Selection

| Item | Exists | Notes |
|---|---|---|
| SelLayer | `SelLayer` | Verified: selects the objects on the named layer only, not its sublayers. Refuses an unknown name with a message. Adds to the selection. |
| SelColor | `SelColor` (in `select/`) | Exists; not read. |
| SelDup | `SelDup` (291 lines) | Exists; not read. |
| SelLast | `SelLast` | Exists; not read. |
| SelPrev | `SelPrev` | Exists; not read. |
| Invert | `Invert` | Verified: selects every selectable object not selected; says how many (`done.select`). |
| Isolate | `Isolate` | Verified: hides every selectable object that is not chosen and says how many. **Gap: locked objects are not selectable, so a locked object outside the chosen set stays visible.** Rhino hides it. |
| Hide / Show selected | `Hide`, `Show`, `ShowSelected` | Exists; `ShowSelected` read by the earlier audit only. |
| Lock / Unlock selected | `Lock`, `Unlock`, `LockSwap`, `UnlockSelected` | Exists; not read. |
| Groups | `Group`, `Ungroup`, `SelGroup`, `AddToGroup`, `RemoveFromGroup`, `SetGroupName` | Exists; not read. |
| Named selections | Not present | **Missing.** `SelName` selects objects by their object name, not a saved selection set. |
| Shift and Ctrl clicks | Mouse code in `curva-app/src/mouse.rs` and `box_selections.rs` | Exists; not checked in the app. |
| Crossing and window boxes | `SelCrossing`, `SelWindow`, `box_selections.rs` | Exists; not checked in the app. |

## What this branch adds

- `OneLayerOn`, `DeleteLayer` (says why it refuses), `RenameLayer` (refuses a taken name). Tests in
  `organise/layer_admin.rs`: one-layer-on and its undo, delete refusals, rename and duplicate.

## Still missing or wrong (for the next lane)

1. Layer lock and hide refuse without a message (`set_layer_locked`, `set_layer_visible`): a
   command should say why.
2. Layer states: save, restore and name them. Missing entirely.
3. Match layer as a command. Not checked whether `MatchProperties` covers it.
4. Named selection sets (save a selection under a name, select it again).
5. Isolate leaves locked objects visible. Rhino hides them.
6. DeleteLayer does not delete the objects on the layer, as Rhino does; it refuses. A choice for the owner.
7. Sublayer delete and move-up/down exist in the panel only.
8. Not checked: `SelColor`, `SelDup`, `SelLast`, `SelPrev`, `Lock`/`Unlock`, groups, Shift and Ctrl
   clicks, crossing and window boxes in the app. Each needs a look in Rhino 8 on this PC.
