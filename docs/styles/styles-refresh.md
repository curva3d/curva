# Styles: where pull request #1529 stands on today's main

For Lourenço. Written on `check/styles-refresh`, which is not the pull request. Nothing here is compiled or run.

## What styles do for a person

A style is a named set of attributes that objects take: layer, visibility, material, colour, line type and its scale, print colour and print width, section style (fill and hatch behind a cut), and for spaces a hatch, and for text an annotation style, font and height. A part of a building has its own style too (a wall's layer, a door's frame, a railing's rail). Changing a style changes every object that takes it, and a typed width or depth stays as typed when the style changes. The attributes follow VisualARQ's public help, as `docs/commands/visualarq-tests/behaviour/31-style-attributes.md` records.

## What the pull request carries

Against main, #1529 (`check/styles-main-2`) has 8 commits of its own and 23 files changed. Two things are in it that are not on main yet:

- The style module itself: `curva-document/src/object_styles.rs` and `document_styles.rs`, and the style code in `curva-architecture/src/style*`.
- The members code: `curva-architecture/src/members.rs`, and the Column and Beam commands. Main has no members module. Members are on other branches (the `pr-columns-beams` chain) that have not landed.

So the pull request is not styles alone. It depends on members, or members must land with it.

## What the refresh did

`origin/main` was merged into the pull request's head with conflicts resolved toward main (`git merge -X theirs`). Main has moved 30 commits since the shared base `9b585b45`, and 171 files differ in the merge.

Two files conflict and were resolved toward main:

- `crates/curva-document/src/lib.rs`
- `crates/curva-commands/src/commands/mod.rs`

## What no longer fits (not compiled)

- `curva-document/src/lib.rs`: the lines that declare `object_styles` and `document_styles`, and export `ObjectStyle`, `ObjectSize` and `ObjectLayer`, were dropped. Their files are still there but no longer compile into the crate.
- `curva-commands/src/commands/mod.rs`: the Column and Beam registrations were dropped.
- Files that use the dropped names (8): `curva-architecture/src/members.rs`, `style/members.rs`, `style/records.rs`, `style/values_tests.rs`, `style_tests.rs`, `curva-commands/src/commands/architecture/member.rs`, `curva-document/src/object_styles.rs`, and `curva-document/src/state.rs`.

The fix for both conflicted files is a union, not main's side alone: keep main's declarations and add the style ones back. That is the next step, and it needs the lane to compile.

## Order to land

1. Decide whether members land first, or with #1529. #1529 needs them to compile.
2. #1529 on its own, after the two files are merged by hand, compiled and tested.
3. The chain `check/own-fields` then `check/style-fields`. style-fields is built on own-fields. Each has about 230 commits that main does not have, and about 41 files that main has also changed since the shared base.
4. The chain `check/slab-notes` then `check/shared-settings`. shared-settings is built on slab-notes. They have 37 and 70 commits not on main, and 23 and 29 files that main has also changed.

Chains 3 and 4 do not contain #1529's later commits. They start from `9b585b45`, the early styles commit, and do not include the 7 commits after it. So they cannot be merged on top of #1529 as they stand. They need rebasing onto the landed styles.

## Out of date

- All four follow-on branches start from a base 30 commits behind main, and carry members code that main does not have yet. Any part of them that touches members or roofs has to be rebased after those land, since members and roofs have been rebuilt on the members branches.
- Nothing in the four follow-on branches is in #1529. Only its early commit `9b585b45` is.

## What is left

- Merge the union by hand in `curva-document/src/lib.rs` and `curva-commands/src/commands/mod.rs`, then compile and run the tests in the lane.
- Decide whether members travel with #1529 or land first.
- Rebase the own-fields, style-fields, slab-notes and shared-settings chains after #1529 lands, in the order above.
