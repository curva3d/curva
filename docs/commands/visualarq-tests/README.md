# VisualARQ tests and parity checklists (from Curva Lite)

These notes come from Curva Lite's own research into VisualARQ 3.x. They were written in our own words from
VisualARQ's public help, from public forum answers, and from commands tried by hand in VisualARQ 3.2 in an empty model.
They are the detailed companion to [visualarq-reference.md](../visualarq-reference.md), which is the capability list.
Nothing here is a copy of VisualARQ's own text, files, templates or icons.

## What each folder covers

- `behaviour/` (43 files): how each command behaves, with its prompts, options, starting values and defaults, and what
  was tried in VisualARQ. Start with `01-first-wall-and-door.md`. Files cover walls, openings, levels, sections, drawings,
  slabs, columns and beams, windows, stairs, railings, roofs, curtain walls, spaces, tags, tables, guides, furniture,
  edit and wall tools, toolbar and menu, styles, export, clashes, small commands and Grasshopper styles.
- `parity/` (21 files): one checklist per object or area, listing everything VisualARQ does, marked **done**,
  **differs**, **missing**, **waits on OPO**, **unsure** or **not built**. `00-toolbar-and-menu.md` covers the
  toolbars and menus; `19-not-started.md` lists what has no build yet.
- `hand-tests/` (2 files): two rounds of testing Curva Lite by hand, with what was found.
- `on-screen-interaction.md`: an index of every section about how objects are handled on screen (insert dialogs,
  properties panels, control points and arrows, right-click menus, previews, toolbars), with the status counts of each.

## Left out on purpose

- `docs/visualarq-capabilities.md` (already in [visualarq-reference.md](../visualarq-reference.md)).
- Curva Lite's plan, architecture, build order, Mac notes, test plan (`docs/hand-test.md`) and logo. They are about
  building Curva Lite, not VisualARQ's commands.
- The rules file, personal details, machine names, licence and serial details. None are in these notes.

## Known gaps

- Some checklists point at Curva Lite's code, test and OPO issue names. Those names refer to the Curva Lite repository,
  not this one.
- Some links point at Curva Lite's own plan and architecture files, which are not included here.
- Commands VisualARQ has that the tests do not cover are listed as **missing** or **not tested** in each checklist.
