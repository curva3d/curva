# Styles: what fits on today's main

For Lourenço. On `check/styles-refresh`, which is not the pull request. Nothing here is compiled or run.

## What styles do for a person

A style is a named set of attributes that objects take. For a wall, slab or roof it is the build-up of layers. For a door or window it is a list of named sizes. A part of a building can have a style too. Changing a style changes every object that uses it, and a typed width or depth stays as typed when the style changes. The attributes follow VisualARQ's public help, as `docs/commands/visualarq-tests/behaviour/31-style-attributes.md` records.

## The end state on this branch

The branch adds to today's main, and removes nothing. Against `origin/main` it is 11 code files and this page, all additions (about 1,590 added lines of code):

- `curva-document`: the object style store (`object_styles.rs`) and its document methods (`document_styles.rs`), the style reference on an object (`opo.rs`), and the style list in the saved state (`state.rs`). Their declarations are in `lib.rs`, beside main's.
- `curva-architecture`: the style module (`style.rs`, `style/records.rs`, `style/values_tests.rs`), and the wall-layer types it uses (`wall_types.rs`).

It covers the kinds main has: walls and slabs (layers), doors and windows (sizes).

## What is left out of pull request #1529

- **Members:** `members.rs`, `style/members.rs`, and the Column and Beam commands (`commands/architecture/member.rs`, and its registrations in `commands/mod.rs`, `architecture/mod.rs` and `order.rs`). Those go in with `check/pr-columns-beams`.
- **Column and Beam icons** (`curva-app/src/icons/architecture.rs`) and their IFC assets, and their locale keys.
- **The builder's member changes** (`curva-architecture/src/builder.rs`). They rebuild members, so they come with members.
- **The style tests** (`style_tests.rs`, about 640 lines). Most of them use the column and beam kinds. They need rewriting for doors and walls before they can come back. Until then the style module has only the value tests and the records round trip, and nothing tests the style commands end to end.
- **Roof and opening kinds.** Main has no roofs and no openings, so those kinds are dropped from the style module.
- **Style commands.** #1529 adds no command of its own that is not about members, so there is none here.

## What is still not checked

- Nothing has been compiled. The lane must build the branch and run the tests.
- `object_styles.rs` has its own tests, which still use the names "column" and "beam" as plain data. They compile, but they are not about kinds main has. They can be renamed when the tests come back.

## Order

1. Land this branch after the lane passes. It stands alone against main.
2. Members on `check/pr-columns-beams`, after their own review.
3. The style tests rewritten for doors and walls, on top of this.
4. The follow-on chains (`own-fields` then `style-fields`, and `slab-notes` then `shared-settings`), rebased by hand after the above. Their state is in the earlier summary, and they are not touched by this branch.

## Known limit: typed values that equal the style's

An object stores its numbers and layers as plain values, with no mark of whether a person typed them or the style gave them. So a change to a style decides whether an object's value "still holds what the style gave" by comparing numbers. A width someone typed that happens to equal the style's old width will follow the style when the style changes, and a person would see that as the style overriding their value. Fixing it needs the object to record which values are typed (a field such as `typed` or a per-value flag). That is not in this branch.

## Order of the three branches

1. `check/styles-refresh`: the style store, the style module, propagation from a style change to its objects.
2. `check/styles-assign`, on top: giving objects their styles (Properties Style row, the wall command's Style option, and one shared undo step).
3. `check/styles-own-fields`, on top of the second: a value counts as typed only when someone typed it, so the known limit above goes away.

The wall command's Style option chooses one of the model's wall styles and gives the walls its layers. Slabs, doors and windows take a style only through the Properties row for now.

## Own values (check/styles-own-fields)

A value is the object's own only when someone typed it: the Properties panel marks what it stores, and a style change leaves an own value alone whatever it equals. A value a style gave stays with the style, so a style change moves it. Giving a value back (`give_back`) makes it follow the style again. Objects from a file saved before this was kept count every value as their own, so opening them changes nothing; a style change then reaches only the values they take from a style again. The known limit above is resolved by this.

## Typed numbers equal to the type's default

A door or window width typed equal to the type's default (900 mm for a door) is not stored, because the command keeps only numbers that differ from the type's. So under a style the style's width applies, though the person typed a number. The framework keeps no record of which number options were typed in a run (only name options are remembered), so the fix needs a framework change in the command context. Not done.
