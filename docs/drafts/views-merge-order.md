# Views and layouts branches: what to merge, in what order

Facts only, from git on 27 December 2026. Tips are the newest commit of each branch on origin.
"Own" is the number of commits on the branch that origin/main does not have. "Stands on" is the
nearest other listed branch it contains. "Contains" lists the other listed branches whose tips are
ancestors of it (`git merge-base --is-ancestor`).

## 1. The branches

| Branch | Tip | Own | Stands on | Contains |
|---|---|---|---|---|
| check/layouts-2-templates | 5922ab2de | 18 | (none) | (none) |
| check/layouts-3-numbering | b17a8237f | 27 | layouts-2-templates | layouts-2-templates |
| check/layouts-4-printing | 458cfb828 | 37 | layouts-3-numbering | layouts-2-templates, layouts-3-numbering |
| check/views-1-model | 6caeaebe0 | 41 | (none) | (none) |
| check/first-sheets | 8f09992b0 | 74 | (none) | (none) |
| check/title-block-review | 11ad227bf | 78 | (none) | (none) |
| check/title-block-swap | 3084db7da | 81 | title-block-review | title-block-review |
| check/sheet-set-2 | f4c21d9b1 | 50 | layouts-3-numbering | layouts-2-templates, layouts-3-numbering |
| check/layouts-polish | b64489dcf | 83 | (none) | (none) |
| check/views-polish | 155f9aa79 | 89 | layouts-polish | layouts-polish |
| check/layouts-gaps | 347528525 | 95 | views-polish | layouts-polish, views-polish |
| check/drawing-set | c035affe0 | 97 | layouts-gaps | layouts-polish, layouts-gaps, views-polish |
| check/views-panel-gaps | 35d7fb725 | 98 | drawing-set | layouts-polish, layouts-gaps, drawing-set, views-polish |
| check/views-kept | 5582c33c5 | 109 | views-panel-gaps | layouts-polish, layouts-gaps, drawing-set, views-panel-gaps, views-polish |
| check/view-settings | 94d71da5a | 43 | views-1-model | views-1-model |
| check/match-settings-menu | cd7225318 | 99 | views-panel-gaps | layouts-polish, layouts-gaps, drawing-set, views-panel-gaps, views-polish |
| check/marks-sheet-number | 5b6de5c53 | 46 | views-1-model | views-1-model |
| check/section-view-app | b083cf11e | 105 | views-panel-gaps | layouts-polish, layouts-gaps, drawing-set, views-panel-gaps, views-polish |
| check/section-jogs | 5fa2ee367 | 109 | section-view-app | layouts-polish, layouts-gaps, drawing-set, views-panel-gaps, views-polish, section-view-app |
| check/view-crop | 2a035b4c2 | 7 | (none) | (none) |
| check/detail-callout | ac3498a2f | 37 | (none) | (none) |
| check/callout-review | ac68e614d | 46 | detail-callout | view-crop, detail-callout |
| check/interior-elevations-2 | 57c10e661 | 120 | section-view-app | layouts-polish, layouts-gaps, drawing-set, views-panel-gaps, views-polish, section-view-app |
| check/sheet-dimension-review-2 | dd9cf0cc1 | 106 | layouts-gaps | layouts-polish, layouts-gaps, views-polish |

## 2. Which can be dropped

A branch whose tip is an ancestor of another listed tip is already in that tip. Merge only the tips.

Dropped, already in another listed tip:
- layouts-2-templates (in layouts-4-printing, sheet-set-2)
- layouts-3-numbering (in layouts-4-printing, sheet-set-2)
- title-block-review (in title-block-swap)
- views-1-model (in view-settings, marks-sheet-number)
- layouts-polish (in views-kept, section-jogs, interior-elevations-2, ...)
- views-polish (in layouts-gaps, views-kept, ...)
- layouts-gaps (in drawing-set, views-panel-gaps, views-kept, ...)
- drawing-set (in views-panel-gaps, views-kept, ...)
- views-panel-gaps (in views-kept, match-settings-menu, section-view-app, ...)
- section-view-app (in section-jogs, interior-elevations-2)
- view-crop (in callout-review)
- detail-callout (in callout-review)

Tips to merge (12): layouts-4-printing, sheet-set-2, title-block-swap, first-sheets, views-kept,
section-jogs, interior-elevations-2, sheet-dimension-review-2, view-settings, marks-sheet-number,
match-settings-menu, callout-review.

Note: views-kept and match-settings-menu both contain views-panel-gaps, but neither contains the other.

## 3. Conflicts against main, for each tip

Conflicts counted with `git merge-tree --write-tree` against origin/main:

| Tip | Conflicting files vs main |
|---|---|
| layouts-4-printing | 2 |
| sheet-set-2 | 2 |
| callout-review | 0 |
| section-jogs | 9 |
| interior-elevations-2 | 9 |
| view-settings | 9 |
| marks-sheet-number | 9 |
| title-block-swap | 13 |
| first-sheets | 12 |
| views-kept | 14 |
| sheet-dimension-review-2 | 14 |
| match-settings-menu | 14 |

## 4. Order, first to last

Each step is measured against the step before it only (two tips, `git merge-tree --write-tree`).
That is not the same as against the merge so far, so the real merge may conflict in more files.

| # | Merge | Conflicting files against the step before | Count |
|---|---|---|---|
| 1 | layouts-4-printing (brings layouts-2, layouts-3) | start | 0 |
| 2 | sheet-set-2 | none | 0 |
| 3 | callout-review (brings detail-callout, view-crop) | curva-app/src/printing.rs, curva-commands/locales/en.txt, curva-document/src/layouts.rs, curva-document/src/lib.rs, curva-document/src/sheet.rs | 5 |
| 4 | first-sheets | curva-app/src/main.rs, curva-app/src/panels/layouts.rs, curva-app/src/panels/mod.rs, curva-app/src/panels/print.rs, curva-app/src/panels/properties.rs, curva-app/src/printing.rs, curva-app/src/ui_kit/sizes.rs, curva-commands/locales/en.txt, curva-commands/src/commands/layouts/detail.rs, curva-commands/src/commands/layouts/layout.rs, curva-document/src/layouts.rs, curva-document/src/lib.rs, curva-document/src/sheet.rs, curva-document/src/views.rs | 14 |
| 5 | title-block-swap (brings title-block-review) | none | 0 |
| 6 | views-kept | curva-commands/src/commands/layouts/title_block.rs, curva-document/src/views.rs | 2 |
| 7 | match-settings-menu | none | 0 |
| 8 | section-jogs (brings section-view-app) | curva-commands/locales/en.txt | 1 |
| 9 | interior-elevations-2 | curva-commands/locales/en.txt | 1 |
| 10 | sheet-dimension-review-2 | none | 0 |
| 11 | view-settings (brings views-1-model) | curva-commands/locales/en.txt | 1 |
| 12 | marks-sheet-number | none | 0 |

The order was chosen by the fewest conflicts at each step. Step 4 (first-sheets) is the hard one:
14 files against callout-review. Putting first-sheets before callout-review gives 5 there and 14 at
callout-review instead, so the total is about the same; neither order removes it.

## 5. Not done

Merging the pairs with many conflicts in one branch, and resolving them, is not done. Those
conflicts touch main.rs, panels, printing.rs and the document's lib.rs, and can only be checked by
the cloud build. The first candidate is step 4 (first-sheets), 14 files.
