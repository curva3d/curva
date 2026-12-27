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

## Done on check/layers-daily (not compiled on this PC; check in Rhino and with cargo test)

1. Silent refusals now say why: `HideLayer`, `ShowLayer`, `LockLayer`, `UnlockLayer` (new commands)
   use `visibility_refusal` and `lock_refusal` in `curva-document/src/layers.rs`, which the setters
   also use, so the reason and the refusal cannot drift apart.
2. Layer states: `LayerStateManager` (save, restore, rename, delete; prompt form). Stored in
   `State.layer_states` (`curva-document/src/layer_states.rs`), an addition old files do not need
   (`serde(default)`). A restore leaves a layer added later alone. Keeps visibility, lock, colour,
   linetype and print width.
3. Match layer: `MatchProperties` copies the layer (`curva-document/src/organise.rs`
   `match_properties`, `object.layer = source.layer`). No separate command added. To confirm in
   Rhino whether it also needs a `MatchLayer` name.
4. Named selections: `NamedSelections` (prompt form: Save, Select, Delete), stored in
   `State.named_selections` as an addition. Objects deleted since drop out of a set.
5. Isolate hides locked objects too, as Rhino does. `Unisolate` (no longer an alias of `Show`)
   shows exactly what the last Isolate hid, from `State.isolated`.
6. Read in this pass, nothing wrong found: `SelLast`, `SelPrev`, `SelColor` (uses the layer colour),
   `Lock`. `SelDup` is driven by `selectable()`, so locked and hidden objects are left out; its body
   (291 lines) was only scanned. Groups and the Shift and Ctrl clicks, and crossing and window boxes
   in the app, are still not checked: they need a look in the running app.

## Still open

- DeleteLayer: `No` is the default. Yes deletes the objects on the layer and its sublayers, and the
  layer, in one undo step. The current layer still refuses. Confirm in Rhino that its prompt is the
  same wording.
- OneLayerOn makes the picked layer current, then turns the others off. Confirm in Rhino.
- Sublayer delete and move-up/down exist in the panel only.
