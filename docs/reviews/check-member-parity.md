# Review: origin/check/member-parity

Read at head a085ab232 (72 files, +11101 / -152 against origin/main). Read-only; nothing built or run.

- **compile**: none found by reading. Checked the new `Context` fields and `context_of`/`Carried` callers, `Edit::OwnProfile` and `edits` module, `refusal` on the trait, the `joint_normals`, `set_end_cut`, `corner_cuts` and `storeys_view_with_solids` call sites, `window_icon`/`read_icon` (include path resolves to `packaging/`), and the shortcut clipboard fields. Not checked line by line: the bulk of the new `curva-architecture` and `curva-viewport` code.
- **signature**: none found. The only removed signatures are `window_icon`/`read_icon`, moved to `window_icon.rs` with their callers updated. `ifc_storeys::file` and `storeys_view_with_solids` callers all match.

## Findings

### icon

- `crates/curva-app/src/icons/architecture.rs:15-21`: `RenumberMarks` has no icon. It is a `listed!` command like `Levels`, which has `"levels"` at line 15. Fix: add a `"renumbermarks"` arm and draw it.
- `crates/curva-app/src/icons/architecture.rs:15-21`: `BeamFromCurves` has no icon. `WallFromCurves` has one. Fix: add a `"beamfromcurves"` arm and draw it, with the button in finding "other" 1.
- `crates/curva-app/src/icons/architecture.rs:15-21`: `ProfileFromCurve` has no icon. Fix: add a `"profilefromcurve"` arm once it has a button (see "other" 2).

### reference

- `docs/commands/rhino-reference.md` (after line 638): no row for `BeamFromCurves`. `WallFromCurves` has one at line 627. Fix: add a row with its VisualARQ equivalent, its options, and its status.
- `docs/commands/rhino-reference.md` (after line 638): no row for `ProfileFromCurve`. Fix: add a row.
- `docs/commands/rhino-reference.md` (after line 638): no row for `RenumberMarks`. Fix: add a row.

### locale

- `crates/curva-commands/locales/en-about.txt` (around line 414, with the other member lines): no `about.Column` or `about.Beam`. Both are buttons in `tabs::MEMBERS`. Fix: add one line each. No test currently fails on this, because `descriptions.rs` checks controls, not commands.
- `crates/curva-commands/locales/en-about.txt` (around line 414): no `about.BeamFromCurves`, `about.ProfileFromCurve` or `about.RenumberMarks`. Fix: add one line each.

All keys used in added Rust code exist in `en.txt`, and every added `en.txt` key is used. No duplicate keys.

### size

- `crates/curva-architecture/src/members.rs`: new file, 846 lines (over 800). Fix: split it, for example by moving the path and profile helpers into their own module.
- `crates/curva-document/src/opo.rs`: 758 to 952 lines, now over 800. Fix: split it.
- `crates/curva-commands/src/recipe/run.rs`: 735 to 826 lines, now over 800. Fix: move the new carried-name and edit handling into `run/` or `edits.rs`.
- `crates/curva-architecture/src/builder_tests.rs`: 1345 to 1526 lines, already over 800 and grown by this branch. Fix: split the tests by topic.
- `crates/curva-viewport/src/print/detail.rs`: 1148 to 1171 lines, already over 800 and grown. Fix: move `fill_marks`'s new column helpers out of the file.
- `crates/curva-document/src/lib.rs`: 1125 to 1145 lines, already over 800 and grown. Fix: move the new own-profile and layer methods into their own module.
- `crates/curva-architecture/src/ifc.rs`: 962 to 983 lines, already over 800 and grown. Fix: move the new member export code out, as `ifc_members.rs` already does.
- `crates/curva-document/src/history.rs`: 1503 to 1504 lines, already over 800. Fix: split it in a later change.
- `crates/curva-viewport/src/print.rs`: 954 to 894 lines, still over 800 but shrunk. No action needed on this branch.
- `crates/curva-app/src/panels/opo_properties.rs:377`: `member_ends` is 87 lines (over 80). Fix: split the plan-checkbox and cut-end parts into helpers.
- `crates/curva-commands/src/commands/architecture/join_beams.rs:51`: `make` is 93 lines (over 80). Fix: move the joint-building part into a helper.
- `crates/curva-viewport/src/print/detail.rs:329`: `fill_marks` is 97 lines (over 80). Fix: move the column trimming into a helper.

### other

1. `crates/curva-commands/src/commands/architecture/mod.rs:74` (`MEMBERS`): `BeamFromCurves` is a recipe but has no button in any tab. `WallFromCurves` has one in `WALLS`. Fix: add `"BeamFromCurves"` to `MEMBERS`, or say why it is reached another way.
2. `crates/curva-commands/src/commands/architecture/mod.rs:51`: `ProfileFromCurve` has no button in any tab list. Fix: add a button, or record that it is reached from Properties or the own-profile list.
3. `docs/commands/frame-day.md`: a working note with status tables, branch names and commit hashes, sitting in the command docs folder. Fix: move it out of `docs/commands/` or trim it to the reference content.
