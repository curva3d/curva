# Review: origin/check/guide-parity (head b335761e7)

Read-only strict review of the one-commit diff against origin/main (crates/curva-commands/src/commands/annotate/guide.rs, +39 lines). Nothing was built or run.

### Finding 1: compile
- File: crates/curva-commands/src/commands/annotate/guide.rs, line 463 (`mod tests`, `use super::{LABEL_KEY, next_label};`), used at lines 499-500.
- Problem: the new test `a_new_guide_starts_from_1_m_below_to_4_m_above_the_levels` uses `TOP_KEY` and `BOTTOM_KEY`, which are not imported into `mod tests`. This is error E0425 (cannot find value) and the test module will not compile.
- Fix: change line 463 to `use super::{BOTTOM_KEY, LABEL_KEY, TOP_KEY, next_label};`.

### Finding 2: other
- File: crates/curva-commands/src/commands/annotate/guide.rs, lines 124-125 (doc of `elevations`) against lines 126-135 (code).
- Problem: the doc says "Without levels, from 0 m to 4 m". With no levels, `lowest` and `highest` fall back to 0.0, so the code gives bottom = 0 - 1000/per_unit (-1 m) and top = 4 m. The code and the comment disagree, and no test covers the no-levels case.
- Fix: decide the intended behaviour. If the bottom should be 0 m with no levels, return `(0.0, 4000.0 / per_unit)` when `levels.list()` is empty. If -1 m is intended, correct the comment to "from -1 m to 4 m". Add a test for the no-levels case.

### Finding 3: other
- File: crates/curva-commands/src/commands/annotate/guide.rs, lines 29 (doc of `BOTTOM_KEY`/`TOP_KEY`).
- Problem: the comment says the elevations are changed "as the arrows change them". This branch adds no arrow code. `BOTTOM_KEY` and `TOP_KEY` are written in `put_as` and read only by the test. The comment describes behaviour that does not exist here.
- Fix: remove the parenthetical, or move it into a commit that adds the arrows.

### Finding 4: other
- File: crates/curva-commands/src/commands/annotate/guide.rs, line 125 (doc of `elevations`).
- Problem: "as the help gives" points to a help text that does not exist in the repo. No locale, doc, or spec in the branch states the 1 m below / 4 m above rule (`git grep` for it finds only this file).
- Fix: name the source that states the rule (for example, a spec section), or delete the phrase.

### Finding 5: reference
- File: docs/commands/rhino-reference.md, line 444 (row `Guide`).
- Problem: the row describes the Guide command but not the new behaviour that every guide now stores `.curva.va.guide.bottom` and `.curva.va.guide.top` user text (1 m below the lowest level, 4 m above the highest). The branch changes no docs.
- Fix: add a short note to the row's "Curva" column, for example "each guide keeps its bottom and top elevation as user text, 1 m below the lowest level and 4 m above the highest". Check whether docs/commands/visualarq-tests/parity/18-guides.md needs the same note.

### No findings in these categories
- signature: `put_as`, `place_grid`, and `elevations` keep their callers' argument types. `Document::set_user_text(&[u64], &str, &str)` is called correctly with `&String`. `Unit::millimetres` and `Levels::list` match their definitions.
- icon: the branch adds no command, so no icon is needed.
- locale: the branch adds no `prompt.`/`done.` keys, and nothing it uses is missing from crates/curva-commands/locales/en.txt.
- size: guide.rs is 635 lines (under 800). The new functions are under 15 lines.
- about text: the branch adds no command, so en-about.txt does not need a line.
