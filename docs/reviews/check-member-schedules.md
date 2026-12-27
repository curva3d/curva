# Review of origin/check/member-schedules

Read at head 78eb86b86 against origin/main, by reading only: nothing was built, run or tested. Six compile errors were found, so the branch does not compile as it stands.

## compile

- **crates/curva-app/src/wall_edit.rs:777** (`may_rise`): calls `railing_edit::is_railing(...)`. No module `railing_edit` and no fn `is_railing` exist anywhere in the branch (`git grep railing_edit` finds only this line). Fix: add the railing module and `is_railing` (or use the existing railing check if main has one under another name), then import it; if railings are not in this branch, make `may_rise` return `false`.
- **crates/curva-app/src/wall_edit.rs:279-286** (`selected_corners`): `.chain(table..., space...)` passes two iterators to `Iterator::chain`, which takes one. Fix: `.chain(table_edit::...)` then a second `.chain(space_edit::...)`.
- **crates/curva-commands/src/recipe/run.rs:585**: `Edit::Show(ids) => doc.show(&ids),` returns `usize` (`Document::show` in curva-document/src/lib.rs:396), but the other arms of that match are `()`, so the arms do not agree. Fix: `Edit::Show(ids) => { doc.show(&ids); }`, as it was on main.
- **crates/curva-viewport/src/print/plan/fingerprint.rs:243-252** (`hash_text`): `let Text { content, origin, x, y, height, font, align, style } = text;` lists every field without `..`, so the three new fields `columns`, `heading_rows`, `total_rows` break it. Fix: bind them too and hash them (table texts print differently with them), or use `..`.
- **crates/curva-commands/src/commands/annotate/space.rs:222-239** (`label`): the `Text { ... }` literal does not set `columns`, `heading_rows`, `total_rows`. Fix: add `columns: Vec::new(), heading_rows: 0, total_rows: 0,`.
- **Test-only literals missing the same three fields** (these break `cargo test` for their crates): crates/curva-commands/src/commands/annotate/space.rs:711-719 (test at 708); crates/curva-document/src/spaces.rs:353-361 (test module starts at 327); crates/curva-viewport/src/print/plan/tests.rs:1413-1421. Fix: add the three fields to each literal.

## signature

- Checked and consistent, no finding: `copy_with` (private; its callers `copy` and `copy_transformed` are updated), `point_under` (now takes `&CornerDrag`; both callers at wall_edit.rs:459 and table_grips.rs:314 are updated), `CornerDrag.slab` renamed to `owner` (no remaining users of `slab`), new `Edit` variants (only `apply` in recipe/run.rs matches `Edit`), `Document.schedules_held` (set in `settings_copy` and by `Default`). The `Text` literal sites are covered under compile.

## icon

- **crates/curva-app/src/icons/** (dispatch by lowercase command name): `Table` (annotate/table.rs:181, key `table`), `TableContinue` (annotate/table.rs:491, key `tablecontinue`) and `TableExport` (files/mod.rs:20, key `tableexport`) have no icon. Only `space` was added (icons/architecture.rs:16 and :116). Fix: add `"table" | "tablecontinue"` in icons/curves.rs beside `sheetindex` (a table with numbered rows), and `"tableexport"` in icons/views.rs beside `"export"` (line 95).

## reference

- **docs/commands/rhino-reference.md:617-635** (Architecture table): the new `Space` row (line 629) is there, but no rows for `Table`, `TableContinue` or `TableExport`. Fix: add one row per command in the same five-column format as the Space row, in the Architecture table. (docs/commands/visualarq-reference.md already lists `vaTable` and `vaSpace`, so no change is needed there.)

## locale

- **crates/curva-commands/locales/en-about.txt:372** (near `about.Table`): there is no `about.Space` and no `about.TableContinue`. `descriptions.rs` falls back to an empty line for them. Fix: add `about.Space = ...` and `about.TableContinue = ...`.
- No other locale finding: each of the 46 new keys in locales/en.txt is quoted in code at least once, and every `prompt.`/`error.`/`done.`/`warn.`/`ui.`/`files.` key quoted in new code is defined.

## size

- **crates/curva-commands/src/commands/annotate/space.rs** (862 lines, new file): over 800. Fix: split the tests or the label/outline helpers into a sibling file.
- **crates/curva-document/src/schedule/tests.rs** (1042 lines, new file): over 800. Fix: split by topic (e.g. layout, numbering, CSV).
- **crates/curva-app/src/wall_edit.rs** (874 lines; 820 on main): already over 800, grew. Fix: move the new owner preview and `may_rise`/`landing` helpers and their tests to a new file.
- **crates/curva-document/src/outline_join.rs:43** `regions`: about 88 lines (new file). Fix: split the ring-building steps into helpers.
- **crates/curva-document/src/spaces.rs:229** `refresh_spaces`: about 83 lines (new). Fix: split the per-label loop body into a helper.
- **crates/curva-commands/src/recipe/run.rs:513** `apply`: about 86 lines; under 80 on main. Fix: move the new `Edit` arms into `apply_table`/`apply_links` helpers.
- **crates/curva-app/src/mouse.rs:438** `handle_mouse`: about 87 lines; under 80 on main. Fix: move the new table/grip early-returns into a helper.
- **crates/curva-document/src/annotation/arc_length.rs:109** `parts` (about 91, 88 on main) and **annotation/linear.rs:79** `parts` (about 85, 82 on main): already over 80, grew. Fix: pull the text placement out into a helper.
- Line counts are from a brace-matching script, so they are approximate; confirm with the project's lint before acting.

## other

- **crates/curva-app/src/panels/properties.rs:302-304**: the doc comment "A selected text's words, height and alignment..." now sits above the new `text_object_properties` (line 305), and `text_properties` (line 355) has lost its doc. Fix: move those two lines to `text_properties` and give `text_object_properties` its own doc, such as "A text's Properties: a space's area and room notes, then its text."
- **crates/curva-commands/src/commands/mod.rs:~560-600** (`PREVIEW_TESTED_ELSEWHERE` / the preview test lists): `Table` and `TableContinue` are in neither list. Not verified whether the generic preview test handles their first option step; if it does not, add them with a reason comment as `Space` has. Not run.
- Tests: I read `snap_tests` in wall_edit.rs (lines 543-575) and they hold by hand. I did not read every new test in schedule/tests.rs, space.rs or table.rs.
