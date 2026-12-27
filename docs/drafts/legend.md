# Legend: what exists and what VisualARQ does

Draft for the Legend command (branch `check/legend-daily`, from `main`). It places a drawing legend on
a sheet: the wall, door and window types used in the model, or only those in the sheet's views, each
with a small plan or elevation sketch, its mark, its name and its main sizes. The legend updates like a
table when the model changes.

**What main has to build on.** Wall types are built in `crates/curva-architecture/src/wall_types.rs`
and door types in `doors.rs`; a placed wall or door carries its type. Sheets are layouts
(`crates/curva-document/src/layouts.rs`), and a drawing is a `Page` of marks in
`crates/curva-document/src/drawing.rs`, which the PDF and SVG writers already draw. Block definitions
(`blocks.rs`) can hold a sketch once and place it many times. Main has no schedule or table code: the
table work is on `check/table-daily` and `check/schedules-top`, not yet merged. So a legend that updates
like a table needs either that code in main, or its own refresh on the same hook.

**What VisualARQ does.** Its reference lists a Table (schedules with sorting, grouping, totals and
filters, exported to CSV or XML), Tags (labels that follow an object), and an Opening elevation command
that draws each door and window type for a schedule. A legend of types with sketches is the nearest
match to that last one. The VisualARQ page in `docs/commands/visualarq-reference.md` is the only source
used here; nothing was checked in VisualARQ itself.

**What is not known yet.** Whether a sketch is a block (one definition, placed per legend line) or a
drawn page each time; which types count as "in the sheet's views" (the view's objects, read from the
view layer, is the likely answer); and whether the legend lives on the sheet as one object or as a
block instance. These are decided in the first step of the build and noted in its commit.

**Build steps, one push each.** 1) The pure list: the types used in the model or in the sheet's views,
with mark, name and main sizes, tested. 2) The sketch of each type, a block per type. 3) The command
that places the legend on a sheet and refreshes it with the model. 4) Test positions on the sheet.

**Update, step 3.** The door and window sketches are new geometry behind one function, `legend::sketch`,
so the opening elevations can take its place later. The OpeningElevation command is not on this branch:
it is on `check/opening-elevation-2` and `check/elevation-fixes`, `check/elevation-prompts` and
`check/elevation-review` (its drawing is in `crates/curva-commands/src/commands/annotate/opening_elevation.rs`
on those branches). A wall is one piece per layer, from outside to inside; each piece's hatch is for the
caller to give, from the built-in material hatches in `curva-architecture` (`hatch_defs.rs`, not yet public).
Line weights per layer are not yet taken from the plan.
