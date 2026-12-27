# check/walls-family: merge record

Branch check/walls-family, built from check/space-holes (e30dd77d), then:

1. origin/check/follow-copies (15607e40): clean merge.
2. origin/check/wall-daily-4 (dabed87f): 19 conflicted files, resolved in commit c1f7c856.
3. origin/main (4c223625): clean merge. Corner drag then set to main's behaviour (see below).

Nothing has been compiled or run on this PC. Checks were done by reading and by line matching.

## Decisions on the wall-daily conflicts

- Both sides kept where they add different content: `.3dm` import (`import/objects.rs`), recipe run
  (`recipe/run.rs`, `recipe/run/command.rs`), `commands/annotate/mod.rs` (space and section_line
  modules), `curva-app/src/main.rs` (print-file clearing and the follower hook), `panels/mod.rs`
  (table_rows and setting_units), `curva-architecture/src/lib.rs` (steel sections and wall cut and
  openings), `curva-document/src/copying.rs` (covers and section lines), the two locale files and
  the acceptance tests.
- `quantities.rs`: HEAD's declarations kept (members and walls both declared there).
- `recipe/steps.rs`: `walls()` and `curves_or_walls()` both kept as separate functions.
- `opo_properties.rs`: one import block, with `quantities::walls::wall_figures` added.
- Wall corner drag (`wall_edit.rs`): after the merge, main's `move_corner_in_doc` and its wall
  preview are used, as the coordinator asked. The corner lands on the cursor and the joined
  walls keep joined. wall-daily's `corner_drag` stays in `curva-architecture/src/joins.rs`
  with its tests. Its only remaining use is the test module.
- IFC (`curva-ifc/src/lib.rs`, `curva-architecture/src/ifc.rs`, `ifc_storeys.rs`): columns and
  beams (HEAD, `members`) and plain solids (wall-daily, `proxies`) are written together by one
  function, `storeys_view_with_solids`. `storeys_view_with_members` and
  `storeys_view_with_proxies` remain as wrappers that pass an empty slice for the other kind.
  The file function takes both.
- Acceptance tests: both sides kept; no duplicate function or test names.

## Checks

- No conflict markers left in the tree.
- Lines added by wall-daily since the base (22,746): 11 missing. All 11 are the corner-drag
  and IFC lines replaced by the decisions above. Re-indentation accounts for the corner lines.
- Lines added by HEAD since the base (21,815): 15 missing, the same kind of replacement.
- Locale files: no duplicate keys in `en.txt` or `en-about.txt`.

## Still to check

- Compile and run the test suites on a cloud lane. The IFC combined view and the wall corner
  drag are the places most likely to need a fix.
