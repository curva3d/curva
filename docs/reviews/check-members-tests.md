# Review: origin/check/members-tests (9981dd0f7)

Read-only review of the diff against origin/main (merge-base 211871676); not compiled or run. Two compile errors (a private fn imported across modules, and undocumented pub fields under `missing_docs = "deny"`), one failing reference test (five commands have no rows in rhino-reference.md), nine size findings, and one stale-base finding.

## Findings

- **compile** — `crates/curva-app/src/window_icon.rs:10`: `fn window_icon()` is private, but `crates/curva-app/src/main.rs:33` imports it (`use window_icon::{read_icon, window_icon};`) and calls it at `main.rs:750` and `main.rs:785`. That is error E0603. Fix: make it `pub(crate) fn window_icon() -> Option<egui::IconData>`.

- **compile** — `crates/curva-document/src/quantities/walls.rs:11-13`: `pub struct NetVolume` has public fields `m3` and `failed` with no `///` doc comments. The workspace sets `missing_docs = "deny"` (`Cargo.toml:15`) and `quantities::walls` is `pub`, so this is an error. Fix: add a one-line doc comment above `pub m3: f64,` and above `pub failed: bool,`.

- **signature** — none. The only removed fns are `window_icon` and `read_icon`, moved to `window_icon.rs`; `read_icon` keeps its signature (now `pub(crate)`), and its caller `crates/curva-app/src/top_bar.rs:162` still matches.

- **icon** — none. `packaging/icons/curva-256.png` exists, and the `include_bytes!` path in `window_icon.rs:7` resolves to it from the new file's location.

- **reference** — `docs/commands/rhino-reference.md` (the table around the `WallFromCurves` row, line 627) has no rows for `Column`, `Beam`, `BeamFromCurves`, `RenumberMarks` or `ProfileFromCurve`, all registered in `crates/curva-commands/src/commands/architecture/mod.rs:31-39`. The test `the_rhino_reference_matches_the_commands` (`crates/curva-commands/src/commands/mod.rs` ~line 722-776) asserts every command name appears as `| Name |` in that file, so it fails. Fix: add one row per command in the table's format (Command | Rhino's steps | Rhino's options | In Curva | Status), with status `partly` or `missing` as built. `docs/commands/visualarq-reference.md` already lists Column and Beam (lines 51-52), so it needs no change for this.

- **locale** — none. All 24 keys added to `crates/curva-commands/locales/en.txt` are referenced at least once in the branch code, and no new `error.`, `prompt.`, `done.`, `ui.` or `menu.` key used in the new code is missing from the file (`error.geometry` and `ui.properties.volume` already exist).

- **size** — `crates/curva-architecture/src/members.rs` is 816 lines (a new file). Fix: move `beam_plan` (line ~287) and its helpers into a sibling module, or move the tests out, so the file is 800 lines or fewer.

- **size** — `crates/curva-commands/src/recipe/run.rs` is 826 lines (main: 735; this branch adds 91). Fix: move the `Edit` application match (lines ~587-600, including the new `Edit::OwnProfile` arm at line 595) into `recipe/edits.rs`, which this branch already creates.

- **size** — `crates/curva-architecture/src/builder_tests.rs` is 1526 lines (main: 1345; this branch adds 181 from line 1346). Fix: put the new tests in a second test file, attached with `#[cfg(test)] #[path = "..."] mod ...;` as the file already does for `builder_join_tests.rs`.

- **size** — `crates/curva-architecture/src/ifc.rs` is 983 lines (main: 962; this branch adds more). Fix: move the new member code into `ifc_members.rs`, which this branch adds.

- **size** — `crates/curva-document/src/lib.rs` is 1145 lines (main: 1125; this branch adds 55 lines). Fix: move the new items into their own module (for example beside `own_profiles.rs`) and re-export them.

- **size** — `crates/curva-viewport/src/print/detail.rs` is 1171 lines (main: 1148; this branch adds 23). Fix: move the new code into `crates/curva-viewport/src/print/join.rs`, which this branch creates with 375 lines.

- **size** — `crates/curva-viewport/src/print/detail.rs:329`: `fn fill_marks` is 97 lines (main: 45 lines; this branch adds about 50 lines to it). Fix: extract each new mark case into its own helper so `fill_marks` is 80 lines or fewer.

- **size** — pre-existing, touched only lightly: `crates/curva-document/src/history.rs` is 1504 lines (main: 1503; the branch changes one line), and `crates/curva-viewport/src/print.rs` is 894 lines (main: 954; the branch shrinks it but it stays over 800). Fix: split in a later change; not required for this branch.

- **other** — the branch is out of date with origin/main. Its merge-base is 211871676, and origin/main is 24 commits ahead of it, including a split of `crates/curva-app/src/panels/properties.rs` into a `properties/` folder (744 lines deleted in main, against this branch's +18 lines to that file). Fix: rebase onto origin/main, then re-check the properties panel hunks and the findings above.
