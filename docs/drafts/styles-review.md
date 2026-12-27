# Styles, joined: the pull requests and what the branch holds

Branch `check/styles-joined`, from `origin/main` (2be9c80f), with `check/walls-family`'s parse fixes
not carried over. The coordinator's base, `check/walls-family-tested` (536e8168), is not on the remote
and not in this clone, so this branch starts from main. Nothing here is compiled or run.

## The pull requests

| PR | Head branch | What it adds | Status here |
|---|---|---|---|
| #1392 | styles-types | The style record: sizes for the size kinds, layers for walls, slabs and roofs | Merged (via styles-storage) |
| #1400 | styles-storage | The document keeps the styles; layer ids stay stable | Merged |
| #1410 | member-styles | Columns and beams take a named size from a style; `StyleRef` on the object; `refresh_members` | Merged |
| #1503 | check/member-style-paste-2 | Paste a member's style; columns and beams follow their style's sizes | Merged |
| #1407 | feat/slab-styles | Slabs keep their style, their own thicknesses and load bearing; built from the style's layers | Merged |
| #1414 | member-style-paste | Paste brings a style; editing a style updates linked members. 81 commits, 42 files | Not merged. Its paste part is superseded by #1503; the rest is unreviewed |
| #1418 | feat/slab-style-choice | The Slab command takes a style, remembered for the session | Not merged. Conflicts with main's rework of the slab command; needs a port by hand |
| #1437 | roofs-style | Roofs: a Style option, with the roof style's layers | Not merged. Based on roofs-step3, 60 commits and 33 files, not on main |
| #1446 | wall-style-row | Choose a selected wall's style in Properties | Not merged. A Properties form, which waits for Lourenço; based on wall-height-flip |
| #1448 | va-railing-style-kind | A railing style kind and an optional values map | Not merged. Based on feat/curtain-style-kind |
| #1449 | va-railing-style-command | A railing: a named style takes its values | Not merged. Based on va-railing, 938 commits ahead of main |
| #1450 | feat/curtain-style-option | Curtain walls: a Style option for frame profiles and spacing | Not merged. Based on va-railing-style-kind, 39 commits and 36 files |
| #1420 | docs/spec-styles-panel | The Styles panel spec, one panel for every kind | Not merged. The panel form waits for Lourenço |
| #1421 | feat/styles-panel-logic | The Styles panel's list, copy, rename and delete rules | Not merged. The panel form waits for Lourenço |

Nothing in the table is an ancestor of main. There is no `members-part2` branch on the remote.

Doors and windows, stairs and spaces have no pull request and no style code. The openings' sizes are
in the size kinds of #1392, but no door, window, stair or space reads them.

## What the joined branch holds, by kind

- **Walls and slabs:** the layers of a style (#1392, #1407). A wall or slab built from a style takes
  the style's layers at build time.
- **Columns and beams:** a named size from a style, pasted with their style (#1410, #1503).
- **Roofs, railings, curtain walls:** nothing merged.
- **Doors, windows, stairs, spaces:** nothing.

## Contradictions found

1. **Walls and slabs do not follow their style when it changes.** `refresh_members` says it brings
   "walls and slabs that take the style's layers" up to date, but `style_kind` returns `None` for
   them, and `refresh_of` only handles columns and beams. A changed wall or slab layer does not reach
   the members. The stale comment in `style.rs` ("Walls, roofs and slabs are not refreshed yet")
   agrees with the code, not with the function's own doc.
2. **Nothing calls `refresh_members` outside the tests.** No command or panel changes a style, so the
   "one undo step" for a style change is not reachable from the app yet.
3. **Not checked yet: the order "typed value, then style, then default".** Refresh does not touch walls
   or slabs, so for them nothing decides between a typed value and the style. Columns and beams are
   the only members whose values a refresh changes.

## Status after the core

- Contradiction 1 is fixed: walls and slabs with a style now refresh their `layers` when the style changes
  (`style/members.rs`, `KINDS` table). A slab keeps its own thicknesses through a refresh (`slabs::layers_of`).
- Contradiction 2 is fixed in part: `style::change_style(doc, name, edit)` makes a style change and its
  members' refresh one undo step. No command or panel calls it yet, so the app cannot reach it.
- Tests added in `style_tests.rs`: a wall follows its style layers with one undo; a slab keeps its own thickness.
- Not done: Slab style choice (#1418), roofs, railings, curtain walls, doors, windows, stairs, spaces.
  Their kinds have no entry in `KINDS` yet.

Not compiled here.

## Recipe: a new kind of style

1. Give the kind's record the kind name the style module uses (`door`, `window`, ...).
2. Add one line to `KINDS` in `crates/curva-architecture/src/style/members.rs`: the OPO type, the kind name, and what it takes.
   - `Takes::Size` for a kind whose named size sets width and depth (columns and beams).
   - `Takes::Layers` for a kind whose style holds layers (walls and slabs).
   - `Takes::Opening(names)` for a kind whose named size sets width and height, with the object's value names in that order (doors, windows).
3. The refresh and `change_style` follow from that line. Add one test: a member follows its named size with one undo.

Roofs, railings, curtain walls, stairs and spaces wait for their features to reach main.
