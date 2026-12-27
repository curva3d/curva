# Review: check/dimension-marks-2 (commit 3ebee2d10)

Read-only review of commit 3ebee2d10 against origin/main (ac24af7d), by reading only; four existing tests would fail on the new commands (icon, reference, locale, preview list).

## Findings

1. **icon**: `crates/curva-app/src/icons.rs:430` (`every_command_has_an_icon`), with the draw dispatch at `crates/curva-app/src/icons/curves.rs`.
   Problem: `LevelMark` and `SlopeMark` have no icon arms (`"levelmark"`, `"slopemark"`), so this test fails with both names listed.
   Fix: add an icon arm for each in the curves group, beside `"dimarclength"`, or in `icons/documentation.rs`.

2. **reference**: `docs/commands/rhino-reference.md` (annotation rows near lines 441-447). Checked by `crates/curva-commands/src/commands/mod.rs:781-787` (`the_rhino_reference_matches_the_commands`).
   Problem: no `| LevelMark |` or `| SlopeMark |` row. Both are listed commands, so the test fails.
   Fix: add one row per command in the annotation section. Use "Not a Rhino 8 command" wording if Rhino has none, and status `partly`. The new five commands already follow this form.

3. **locale**: `crates/curva-commands/locales/en-about.txt` (new `about.` lines at 399-403). Checked by `crates/curva-commands/src/text.rs:86-96` (`every_command_has_one_short_line_on_what_it_does`).
   Problem: no `about.LevelMark` or `about.SlopeMark`. The test fails for both.
   Fix: add two lines of 60 characters or fewer, with no trailing full stop, for example `about.LevelMark = A level mark: a point's height above the project zero` (shorten it to fit).
   Other locale checks pass. Every new key is used in code, none is duplicated, and every `{0}` placeholder is present.

4. **size**: `crates/curva-app/src/opening_dimensions.rs:405` (`paint_opening_dimensions`).
   Problem: 89 lines, up from 73 on main. Over the 80-line limit.
   Fix: move the new Height label block, or the width/gap label block, into a helper.

5. **size**: `crates/curva-app/src/size_dimensions.rs:595` (`paint_size_lines`).
   Problem: 82 lines, up from 76 on main. Over the limit.
   Fix: move the `whole_text` label formatting into a small helper.

6. **size**: `crates/curva-dxf/src/export.rs` (non-test lines now 806, main 793).
   Problem: over the 800-line limit. The new `plain` function (line 440) and its arm (line 351) added to it.
   Fix: move `plain` and its helper into `crates/curva-dxf/src/annotation.rs` or `dims.rs`.

7. **other**: `crates/curva-commands/src/commands/mod.rs:717-726` (`every_command_that_changes_geometry_is_listed_for_a_preview`).
   Problem: `LevelMark` and `SlopeMark` set `records_undo` to true. They are in neither `NOTHING_TO_PREVIEW` (line 417), `PREVIEW_TESTED_ELSEWHERE` (line 607) nor `PREVIEW_STEPS` (line 327). The test fails for both.
   Fix: add a `PREVIEW_STEPS` entry for each, beside the other annotation commands, using steps like `"0,0"` and `"3000,0,3000"`.

8. **other**: `crates/curva-commands/src/commands/annotate/dim_join.rs` and `dim_split.rs` (no test module in either).
   Problem: AGENTS.md asks for one test per option and typed form. The document-level chain tests cover the logic, but no command-level test exercises the prompts or the refusal re-asks.
   Fix: add `run(&mut doc, &[...])` tests in the same style as `text_home.rs`, covering a join, a split, and one refusal each.

9. **other**: `crates/curva-document/src/annotation/mod.rs:398` (`replace_in_texts`).
   Problem: no caller outside the tests in `find_tests.rs`. Dead production code.
   Fix: delete it and move its test to `find_replace`, or use it from the `FindText` command.

10. **other**: `origin/check/dimension-marks-2` is not in the local refs, and the remote now points at c155cc80, not 3ebee2d10.
    Problem: this review covers 3ebee2d10, as requested. The remote tip has not been read.
    Fix: fetch that branch and re-run the review if c155cc80 is the wanted head.

## Categories with no findings

- **compile**: none found on reading. Checked: every new `Dimension` literal sets `text_offset`; the new `Annotation` and `Place` variants are covered by every exhaustive match; the new test modules are declared behind `#[cfg(test)]`; and the helper signatures used by the new code match their definitions.
- **signature**: none. No existing function signature changed. The `Dimension` field addition is covered by the literal check above.
