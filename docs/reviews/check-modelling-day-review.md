# Review: check/modelling-day-review

Read head 3a6fec575 (origin/check/modelling-day-review), diff against origin/main: 2 files, 59 insertions, 6 deletions.

- **[other]** `crates/curva-commands/src/commands/nurbs/solids/boolean_difference.rs:285-286` (test `a_solid_no_cutter_touches_is_kept_once_when_its_input_is_kept`): the comment says the cutter is 16 mm³. The cutter `cuboid([21,-1,-1], [2,4,4])` is 2×4×4 = 32. The comment also says D' "remains beside the cutter's cut-off part", but the part of D inside the cutter is discarded, not kept. Fix: change "(16)" to "(32)" and reword to "D cut to 4 (the 4 mm³ inside the cutter is removed)". The assertion itself (exactly one 8 mm³ solid) is correct.

- **[other]** `crates/curva-document/src/state.rs:431` (`Unit::model_length`, with its test `model_length_tests` at line 508): no caller on this branch, so the diff adds an unused public API. Fix: either call it where the kernel's millimetre tolerances are applied, or drop the function and its test from this branch.

Category results:
- **compile**: nothing. Checked `cx.toggle` (`&self`, moved earlier with no borrow conflict), `left` moved only inside the new `if`, `changed` computed before the move, test imports (`Processor`, `Document`, `Body`) present at lines 258-260, and the calls `Body::cuboid`, `add_body`, `select`, `submit`, `is_running`, `volume()`, `combined`, `Unit::millimetres` all exist with matching signatures.
- **signature**: nothing. No function signature changed; `cut_in_turn`, `cut_through_grid`, `touch`, `failed` are untouched.
- **icon**: nothing. No new command was added.
- **reference**: nothing. The diff changes no command options or documented behaviour; `docs/commands/rhino-reference.md:104` (BooleanDifference, options `DeleteInput DeleteCutters`) is still accurate.
- **locale**: nothing. No new message keys; the keys used by this recipe (`prompt.booleandifference.from/with`, `done.booleandifference`, `done.booleandifference_detail`) exist in `crates/curva-commands/locales/en.txt:691-694`.
- **size**: nothing. `make` spans lines 55-124 (70 lines, under 80); `boolean_difference.rs` is 536 lines and `state.rs` is 519 lines (both under 800).
