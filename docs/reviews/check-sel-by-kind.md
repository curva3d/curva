# Review of origin/check/sel-by-kind (head f00b092f0)

Read at head f00b092f0 (origin/check/sel-by-kind), diff against origin/main; read only, not compiled or tested.

1. **icon**: `crates/curva-app/src/icons/selection.rs` lines 8-12 (key list in `selection_1`) and 24-30 (mark list in `selection_1_mark`). `SelGuides` has no icon. Other kind commands have one (`seldim`, `seltext`, `selhatch`, and the architecture `selwall`, `selbeam`, `selcolumn`). Fix: add `"selguides"` to both lists and give it a draw arm, modelled on the `seldim` arm around line 202.

2. **icon**: same file, same lists. `SelConnectedWalls` has no icon, while `SelWall` and `SelSlab` do. Fix: add `"selconnectedwalls"` to both lists and draw a wall-style mark through `architecture_mark`, as `selwall` does.

3. **icon**: same file, same lists. `SelContainedDoors` has no icon, while `SelDoor` (`seldoor`) does. Fix: add `"selcontaineddoors"` to both lists and reuse the door mark.

4. **icon**: same file, same lists. `SelContainedWindows` has no icon, while `selwindowobject` does. Fix: add `"selcontainedwindows"` to both lists and reuse the window mark.

5. **reference**: `docs/commands/rhino-reference.md` after line 152. No rows exist for `SelGuides`, `SelConnectedWalls`, `SelContainedDoors` or `SelContainedWindows`. Fix: add one row per command in the form of lines 149-152, for example `| SelGuides | Curva's own: select the curves on the Guides layer (Rhino has no such command; not confirmed in Rhino) | none | none | done |`. Use the same form for the three wall commands, citing VisualARQ's `SelWalls` options.

6. **reference**: `docs/commands/visualarq-tests/parity/08-common.md` line 261. It cites `SelectionTests.ConnectedWallsSelectsTheWallsThatJoinThePickedOne`, `ContainedDoorsSelectsTheDoorsInThePickedWall` and `ScriptContainedWindowsSelectsTheWindowsInThePickedWall`. None of these names exists on the branch. The real tests are `connected_walls_takes_the_walls_that_join_the_picked_one` (sel_related.rs:133) and `contained_takes_the_doors_and_windows_hosted_by_the_picked_walls` (sel_related.rs:156). No test checks windows alone. Fix: cite the real names, or add a test with the window name.

7. **reference**: `docs/commands/visualarq-tests/parity/18-guides.md` line 166. It cites `SelectionTests.SelGuidesSelectsOnlyGuides`, which does not exist on the branch. The real test is `sel_guides_takes_curves_on_the_guides_layer_only` (sel_kinds.rs:653). Fix: cite the real name.

8. **other**: `crates/curva-commands/src/commands/select/sel_kinds.rs` lines 12-13. The new paragraph ("The table `KINDS` drives every one of them…") sits between the bullets, so the `SelPlanarCrv` bullet at line 14 no longer reads as part of the list. Fix: move lines 11-13 to after the last bullet of the module doc, before the blank `//!` line that precedes `use`.

9. **other**: `sel_kinds.rs` lines 106-107, the doc on `Kind::takes`. It does not describe the new `guides` parameter. Fix: add a sentence: "`guides` is the id of the Guides layer, used by `Guide`."

10. **size**: `crates/curva-commands/src/commands/mod.rs`, 1482 lines on the branch (1480 on main). It was already over 800 and this branch adds 4 lines to the test list near line 564. Fix: not needed for this branch. Separately, move the test module, or the `NOTHING_TO_PREVIEW` list, to a sibling file.

Categories with no findings:
- **compile**: none found by reading. Checked the new imports, helpers (`selectable_where`, `adding`, `objects`, `StepDef::objects`, `at_least`, `hosted_by`, `opo_object`, `add_opo`, `Host::new`, `Document::select`, `run`) and the `Point`/`opo_type` types.
- **signature**: none. `Kind::takes` has one caller, updated at sel_kinds.rs:182.
- **locale**: none. All four `prompt.*` keys and four `about.*` keys are present in en.txt and en-about.txt, and none is unused.
- **size** (functions): none over 80 lines. `sel_related.rs` (168), `sel_kinds.rs` (663) and `select/mod.rs` (180) are under 800.
