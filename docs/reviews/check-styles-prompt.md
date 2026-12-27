# Review: check/styles-prompt (f4678a279, on 67c7f7e4c)

No compile errors found by reading; two size findings and three other findings, none blocking. Reviewed commit f4678a279 (the local `check/styles-prompt` head; `origin/check/styles-prompt` is not present as a ref in this clone). Nothing was built or tested.

- **compile**: None. Checked: both `Context` constructors (`recipe/mod.rs:575` and `recipe/default_tests.rs:28`) set `style_number`, and `default_tests.rs:71` uses `..context(...)`. Every `Recipe` implementor gets the default `style_number`. Imports in door, window and member are present. `Unit` is `Copy`, so the `for unit in [...]` loop is fine.
- **signature**: None. No existing signature changed. The four `size_number` callers (door.rs:70, window.rs:68, member.rs:230 and 354) match its five-argument signature.
- **icon**: None. No icon files in the diff.
- **reference**: None. No reference or spec docs in the diff.
- **locale**: None. No locale files changed and no new prompt keys.
- **size**: 2 findings (below). No function over 80 lines: `Context::number` is about 62 lines.

## Findings

- **size** `crates/curva-commands/src/commands/architecture/member.rs` (878 lines, base 868): already over 800 before this branch; the branch adds 10 more lines. Fix: move the member tests to a sibling test file, or split the file in a separate change.
- **size** `crates/curva-commands/src/commands/architecture/wall.rs` lines 840-860 (file 860 lines, base 839): already over 800; the new test block adds 21 lines. Fix: move the test module to a sibling file, or put the new test in an existing smaller test file.
- **other** `crates/curva-commands/src/commands/architecture/door.rs:138-` (`fn size`) and `window.rs:115-` (`fn size`): `own()` reads `cx.number(option)`, which now returns the style's width or height. The result goes into `DoorSize` and `door.values` as if it were the object's own value. `typed_keys` for the door does not mark it as typed, and the window fix only changed `typed_values`. The style apply probably overwrites it with the same value, but I could not confirm that by reading. Fix: in both `size()` functions, skip any option where `cx.from_style(option)` is true, as `member.rs` `typed_keys` already does. Then run the door tests to confirm.
- **other** `crates/curva-commands/src/commands/architecture/wall.rs:840-860`: the new helper and test are indented 4 spaces, but the test items around them (for example `fn brick_style` at line 774) are at column 0. Fix: match the surrounding indentation.
- **other** `crates/curva-commands/src/commands/architecture/wall.rs:851-858` (`a_walls_style_gives_no_height_so_the_remembered_one_shows`): Wall has no `style_number`, so this test exercises none of the new code and passes without it. Fix: keep it only as an explicit regression note, or pair it with a test that gives a wall style a size and expects no change.
