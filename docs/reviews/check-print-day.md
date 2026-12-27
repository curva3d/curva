# Review of origin/check/print-day

Read at head 6f7dcc9500752f37e4f0652255bdbb2e413b4d71 (diff against origin/main, 75 files); read-only, no cargo build or test run.

## Findings

1. **icon** — `crates/curva-app/src/icons/documentation.rs` (match in `documentation`, from line 6): no arm for `levelmark` or `slopemark`, so `every_command_has_an_icon` (`crates/curva-app/src/icons.rs`, line 430) fails for `LevelMark` and `SlopeMark` (registered at `crates/curva-commands/src/commands/annotate/mod.rs` lines 39-40). Fix: add a `"levelmark"` arm (a triangle on a point with a shelf) and a `"slopemark"` arm (an arrow down a sloped line). The centring test shifts each icon itself, so the ink need not be exact.

2. **reference** — `docs/commands/rhino-reference.md` (rows after `Dot`, line 443): no row for `LevelMark` or `SlopeMark`. The test `the_rhino_reference_matches_the_commands` (`crates/curva-commands/src/commands/mod.rs`, around lines 782-788) requires `| <Name> |` for every command. Fix: add one row each, status `partly`, Rhino steps "Not a Rhino 8 command: ...", options `none`, In Curva prose.

3. **reference** — `docs/commands/rhino-reference.md` line 447 (`DimJoin`): the row says the joined dimension "keeps the first one's style". `join_dimensions` (`crates/curva-document/src/annotation/chain.rs`, around lines 86-100) keeps the style of the dimension that starts the chain, which is `b` when the pair is picked in reverse. Fix: either say "keeps the style of the dimension that comes first along the line" in the row, or make the code keep the first-picked dimension's style.

4. **locale** — `crates/curva-commands/locales/en-about.txt` (about lines at lines 397-402): no `about.LevelMark` or `about.SlopeMark`. The test `every_command_has_one_short_line_on_what_it_does` (`crates/curva-commands/src/text.rs`) fails for both. Fix: add `about.LevelMark = A height above the project zero, written with its sign` and `about.SlopeMark = An arrow down a sloped face or line, with its slope` (both under 60 characters, no full stop). Every other new en.txt key is used in source, and every key used in `crates/curva-commands/src` is present.

5. **size** — `crates/curva-dxf/src/export.rs`: 806 lines outside tests (main: 793); the limit is 800 and `known.txt` has no entry for the file. Fix: move `fn plain` (line 440, about 22 lines) into `crates/curva-dxf/src/annotation.rs` or `dims.rs`.

6. **size** — `crates/curva-app/src/opening_dimensions.rs` line 405, `paint_opening_dimensions`: 89 lines (main had no long function here). Fix: move the five-arm `let hint = match number.part { ... }` block into a helper such as `fn hint(number: &Number) -> String`, which removes about 15 lines.

7. **size** — `crates/curva-app/src/size_dimensions.rs` line 595, `paint_size_lines`: 82 lines. Fix: move the `format!("{} {} mm", ...)` label into a helper so the function is under 80.

8. **other** — `crates/curva-app/src/size_dimensions.rs` and `crates/curva-size-check/known.txt`: `dimension_in` in `dims.rs` is listed at 111 and now measures 109. The test allows this, but lowering the entry to 109 keeps it tight.

9. **other** — `crates/curva-commands/src/commands/annotate/slope.rs` line 88: `Step::Failed` for a point with no slope discards every slope mark placed in this run (`crates/curva-commands/src/lib.rs` line 342: "its changes are discarded"). Fix: re-ask the point with the `error.slopemark.none` reason, as `dim_join.rs` does with `pick(Some(reason))`, and keep the marks already placed.

10. **other** — `crates/curva-app/src/panels/properties/annotations.rs` lines 158 and 167-168: the first match returns early for `Level` and `Slope`, so the `Level(_)` and `Slope(_)` arms in the second match are dead. Fix: remove them from the second match.

11. **other** — `crates/curva-commands/src/commands/annotate/find_text.rs` lines 1-2 (module doc, about 104 columns) and the comment at the top of `place` in `slope.rs` (around line 185, a line broken mid-phrase): exceed the 100-column width in `rustfmt.toml`. Fix: rewrap both comments.

## Categories with nothing found

- **compile**: nothing found by reading. Checked: every `Dimension {` literal has `text_offset`, every `Tie {` literal has `face`, every match over `Part` and `Annotation` covers `Height`, `Level` and `Slope`, and the new helpers match their callers (`join_dimensions`, `split_dimension`, `find_replace`, `set_text_offset`, `align_texts`, `reread_slope`, `reposed_tie`, `push_height`, `text_width_estimate`, `marks_in`). Not compiled.
- **signature**: nothing found. No existing public signature changed; the diff only adds items and fields.
- The VisualARQ reference (`docs/commands/visualarq-reference.md`) needs no row: none of the new commands is a VisualARQ command.
