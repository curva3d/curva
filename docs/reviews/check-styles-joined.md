# Review: check/styles-joined (67c7f7e4c) against main

Strict read-only review of the 52-file diff against origin/main (9,225 insertions, 160 deletions). Not built and not tested: no cargo run on this PC. The ref `origin/check/styles-joined` is not in the remote-tracking namespace here, so the local branch `check/styles-joined` (= 67c7f7e4c) was reviewed. Compile and signature checks are by reading only.

Counts: compile 0, signature 0, icon 1, reference 2, locale 2, size 9, other 5.

## compile
No compile error found by reading. Checked: callers of the changed `rebuild` (slabs.rs), `style_layers`, `layers_of`, `read_style`, `bring_object_style`, `KINDS` constants (`NOMINAL`, `*_TYPE`), `RecipeCommand` fields (`pending_typed`), `Settings.typed`, `Default` derives for `listed!`/`recipe!` structs, and placeholder arity of the new locale strings.

## signature
No signature problem found. The only changed signature is the private `slabs::rebuild` (new `styles` parameter), and its single caller in the same file passes it.

## icon
- `crates/curva-app/src/icons/architecture.rs` (match at lines 6-18): no arm for `"beamfromcurves"`, though `BeamFromCurves` is registered (`commands/architecture/mod.rs` line 37) and `"wallfromcurves"` has an icon. Fix: add `"beamfromcurves" => beam_from_curves(pen),` and draw it, e.g. the beam I-section with a curve.
- Same file: `RenumberMarks` and `StyleFromObject` (both `listed!`) have no icon. `Levels`, also `listed!`, does. Fix: add icons if they get a button; otherwise say so in the docs.

## reference
- `docs/commands/rhino-reference.md` (diff hunks around lines 29-37, 57-60, 95-103, 196-206, 265-300, 331-334, 361-363, 428-433, 540-546, 626-634): the branch deletes content that origin/main has. Examples: the Line row's `Extension` and help notes; Circle, Sphere, Polygon, Pyramid and TruncatedPyramid rows' notes; Split and Trim status; the Export row's formats; the Guide and GuideGrid rows; the SectionLine and SectionDraw rows; the MatchProperties, Loft, Sweep1, Pipe, OffsetSrf, Box, Fillet and Chamfer rows; the ExtractMeshPart and ExtractMeshFacesByArea rows; the Door and Window rows; the Detail row's Size. The branch looks based on older docs. Fix: merge or rebase onto origin/main, keep only the new Column and Beam rows, and restore the removed text.
- `docs/commands/rhino-reference.md`: no rows for `BeamFromCurves`, `RenumberMarks` or `StyleFromObject`. Column and Beam rows exist (lines ~627-628). Fix: add rows for the three in the same VisualARQ table.

## locale
- `crates/curva-commands/locales/en-about.txt`: no `about.Column`, `about.Beam`, `about.BeamFromCurves`, `about.RenumberMarks` or `about.StyleFromObject` line. The test `every_command_has_one_short_line_on_what_it_does` (`crates/curva-commands/src/text.rs`, ~lines 84-105) fails for each. Fix: add five lines, each at most 60 characters with no full stop.
- `crates/curva-commands/locales/en.txt`: duplicate keys. `prompt.column.start` (line 2275), `done.column` (2278), `prompt.beam.start` (2280), `prompt.beam.end` (2281) and `done.beam` (2282) repeat lines 33-35 and 83-84, which the branch also adds. Fix: delete lines 2275, 2278, 2280, 2281 and 2282. No key is unused and no used key is missing; `error.geometry` and `prompt.sphere.centre` already exist.

## size
- `crates/curva-commands/src/commands/architecture/member.rs`: new file, 868 lines (over 800). Fix: split the Column and Beam recipes into separate modules, or move the shared helpers out.
- `crates/curva-architecture/src/style_tests.rs`: new file, 849 lines (over 800). Fix: split by test group.
- `crates/curva-document/src/opo.rs`: 758 to 856 lines (crosses 800). Fix: move the new corner-cut or cover helpers (`opo_covers.rs` already exists) out.
- `crates/curva-commands/src/commands/architecture/wall.rs`: 733 to 839 lines (crosses 800). Fix: move the new code to its own module.
- `crates/curva-commands/src/recipe/run.rs`: 735 to 817 lines (crosses 800). Fix: move the `pending_typed` and `answer_settings` helpers into `run/command.rs` or a new module.
- `crates/curva-architecture/src/ifc.rs`: already over 800 on main (962), now 983. Fix: move the new member and storey code out (`ifc_members.rs` exists).
- `crates/curva-architecture/src/style/members.rs`, `fn refresh_of` (line 113): 91 lines. Fix: split by kind (size, opening, layers).
- `crates/curva-commands/src/commands/architecture/member.rs`, `fn make` (line 252): 82 lines. Fix: extract the section or cover step.
- `crates/curva-commands/src/commands/architecture/slab.rs`, `fn make` (line 120): 86 lines, under 80 on main. Fix: extract the style-layers step (lines ~160-180).
- Not flagged: files already over 800 on main and not grown (history.rs, commands/mod.rs, document lib.rs).

## other
- `crates/curva-commands/src/commands/architecture/mod.rs` lines 43-44: `recipe!("Column", …)` and `recipe!("Beam", …)` are registered twice (also at lines 35-36). This breaks `no_two_commands_share_a_name_or_alias` (`crates/curva-commands/src/commands/mod.rs`, line ~320). Fix: delete lines 43-44.
- `crates/curva-commands/src/commands/order.rs` lines 427-428: `"Column"` and `"Beam"` appear twice in `ORDER` (also 420-421). This breaks the test at `commands/mod.rs` line 287 (`a name twice in order.rs`). Fix: delete lines 427-428.
- `crates/curva-commands/src/commands/mod.rs` tests (~lines 1296 and 1314): the completion lists expect one `Column` at the end of "c" and "co". Those expectations only hold once the duplicates are gone. Fix: after the fix, check the order against COMMANDS (not run).
- `crates/curva-architecture/src/slabs.rs` lines 103-106: the paragraph about the style-settings keys is stacked onto `OWN_KEY` (line 107), and `OWN_KEY` has its own doc line. Fix: keep one doc per const and move the paragraph above `StyleSettings`.
- `crates/curva-app/src/icons/architecture.rs`: double blank lines before `/// A column` (~line 115-116) and `/// A beam` (~127-128), and a trailing blank line at the end (line 138). Fix: run rustfmt.
