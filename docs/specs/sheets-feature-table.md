# Sheets: feature table against main, #1714 and #1715

Scope: the unported commits on `check/sheets-parity` (527f5f8b8) and `check/sheets-day` (dc6c69e53) that are not on `check/sheets-core` (372f1d35a). Those branches hold the same work as one line of history; the four commits only on parity are `f56b00dbe`, `b3ae1f402` (docs), `fc8f0f718` and `527f5f8b8`.

Status values:
- **on main**: the feature is in `origin/main`.
- **on #1714/#1715**: in `check/layouts-3-numbering` (#1714) or `check/layouts-4-printing` (#1715).
- **on check/sheets-core**: in this branch.
- **not built**: on no target branch. Where the commit exists only on `check/sheets-day`, the note says so.

Checked by `git grep` on `origin/main`, `check/sheets-core`, `origin/check/layouts-3-numbering`, `origin/check/layouts-4-printing`, and by reading the commit stats.

## MISS FIRST

These are the five an architect would miss first when issuing a set (permit or client issue). In the order marked.

1. **Title block and revision on every sheet**: status on main (title block, revision table); the template fill-in and per-sheet revision table are sheets-day only.
2. **Sheet index on the cover**: status on main; the cover index following the sheet order is sheets-day only.
3. **Numbering that stays put**: status on check/sheets-core (folder number series, Renumber); "a move keeps its numbers" is sheets-day only.
4. **Print the whole set as one PDF or one file per sheet**: status on main (Print panel, one PDF or one file per sheet).
5. **Print only changed sheets**: built on check/sheets-core in Part B (commits b706a481d, 9f09810b1, 22cca91df); it was sheets-day only before.

## Feature table

| # | Feature | What it does for the person | Status | Commits (sheets-day / parity) |
|---|---|---|---|---|
| 1 | Title block and revision on every sheet | Each sheet carries its title block; revision marks, and a revision table listing that sheet's own revisions; text edits bump the document revision | on main; template fill-in and per-sheet revision table on sheets-day only | 9ee1be8b6, b9f46d543, b51c79c9f, dc6c69e53 |
| 2 | Sheet index on the cover | A table of every sheet by number, name and scale; follows renames and reorders; scales show decimals | on main; cover follows sheet order on sheets-day | b21e01513, 651bde9f2 |
| 3 | Numbering that stays put | Folders keep their own number series; Renumber gives new numbers in one step; a move keeps a sheet's number; numbers near u64::MAX do not overflow | on check/sheets-core (series, Renumber); move keeps number and overflow fix on sheets-day | 0b8c419c6, fc8f0f718, b980571ed, dee5f1fd3, e55be487c |
| 4 | Print as one PDF or one file per sheet | The Print panel prints the set as one PDF, or one file per sheet named from number and name | on main; per-sheet folder export on check/printing-sheets (ce05ee8af) | ef233330d, 49acad93e |
| 5 | Print only changed sheets | A "Changed only" switch prints just the sheets changed since the last print, with the count shown; stamps kept until the document changes | on check/sheets-core (Part B: b706a481d, 9f09810b1, 22cca91df; not compiled); the sheets-day build was 0f076bdd1, d1513bf99, 671ab5527, ef233330d, d54052bb4 |
| 6 | Sheet pictures in the Layouts panel | Each sheet shows a picture in the panel; pictures are shared per document revision and dropped for deleted sheets | pictures on #1714 (check/layouts-3-numbering); revision-keyed shared copies on sheets-day only | 85496e913, cf4a9733a, 9567bb9d0, c61ed573c, 6d5eedfea, bc5b82828, d54052bb4 |
| 7 | New sheet from template; Copy without views | A sheet starts from a template with its title block and margins; a copy can leave the views out | templates on #1714 (check/layouts-2-templates); Copy without views on sheets-day only | 0dec31d18, 2e79f399a, 165e9b82c, 600363e73 |
| 8 | Copy, paste and duplicate sheets | Ctrl+C and Ctrl+V on the selected sheet, within a file and between files; paste keeps the state the sheet had at Copy; text and dimensions keep their style; copied objects form their own group; Duplicate keeps details | copy/paste **not built** (sheets-day only); Duplicate keeps details on check/sheets-core | 2cb9bf945, 076071b4b, 29d6f7b8e, 04a003515, 893abe89f, e8431504a, dabcc8eda, 7620f8f00 (core: ce6f2428c) |
| 9 | Move a sheet within its folder | A sheet moves inside its folder; print follows the panel order | **not built** (sheets-day only) | 1b5c42d68, 9a57c197e |
| 10 | Detail moves to another sheet | MoveDetail takes a detail from one sheet to another | on check/sheets-core | 6f77cbe18, f56b00dbe (core: 372f1d35a) |
| 11 | Margins kept on the template | Margins live on the template and are copied to each sheet | on check/sheets-core | 527f5f8b8 (core: 7c1d08cd7) |
| 12 | Print checks and job reports | Empty sheet fields are named before printing; print jobs report when they end; the Print command leaves out templates; opening Print selects every sheet | on #1715 (check/layouts-4-printing) and #1714; selection on open on sheets-day only | 49acad93e, 2e79f399a, 9a57c197e |
| 13 | Scale bars and north arrows keep their detail on copy | A copied scale bar or north arrow keeps its own detail | scale bars on main; copy keeps detail on sheets-day only | dabcc8eda |

## Notes

- Commit hashes in the table are the ones carrying each feature on sheets-day or parity; the core equivalents are given in brackets where core has its own commit.
- Row 5 had no build on any target branch; it is the Part B target and is now on check/sheets-core. Its marks are kept for the session only, not saved to the file.
- Undo for every new command uses main's `record_before`.
