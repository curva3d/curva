# Pane scenes, and what waits behind them

For Lourenço. Written on `check/pane-scenes-refresh`, which is the scenes work (PR #1533, head `check/group-1-scenes-cuts`) merged with today's main. Nothing here is merged to main. Nothing waits on a decision except #1533 itself, which waits for your yes.

## What a person gets

- **Each pane has its own scene.** A pane keeps its own outlines, so a change in one pane does not redraw another, and the view of a detail follows its own pane.
- **A saved view carries its cut.** A section cut saved with a view comes back with that view.

## What the merge with main changed

The merge kept main's side wherever both sides changed the same lines. Two places had to be put back by hand, because the merge had dropped them and code on the branch still uses them:

- The document's `active_view` and `entered_view` fields (`crates/curva-document/src/lib.rs`).
- The `command_line` glob import (`crates/curva-app/src/main.rs`).

Both are back in the branch's last commit.

What no longer fits, and is not yet ported:

- **Detail printing's view filter is back.** The branch's rule (an annotation of one view prints only in its detail, model annotation in all) is ported onto main's plan path in `print/detail.rs`, with a test (`a_view_annotation_prints_only_in_a_detail_of_its_view`). Not compiled yet.
- Main's DPI for the sheet PNG (300, not the branch's 150) is kept. That is a main change, not a loss.
- Two unused locale keys (`ui.more`, `ui.path_copy_hint`) were dropped. Nothing uses them.

The merged tree has not been compiled here. The lane needs to build it before #1533 goes up.

## Order

1. **Pane scenes (#1533, `check/group-1-scenes-cuts`).** Ready on `check/pane-scenes-refresh`. Goes up when you say yes.
2. **Annotation in a view (`check/annotation-in-views`).** 40 commits ahead of main, but only 11 files also changed on main, so it is the smallest of the view branches. Rebuild it on today's main first: one rule for where annotation shows, and new annotation joins the active view. It also needs the port of detail printing's filter, from item 1's gap.
3. **Views panel (`check/group-2-views-panel`).** 29 commits ahead and 30 behind, with 28 files that main has also changed. Rebuild it smaller on main: the panel's list, place and rename first, then multi-sheet views. Do not carry the branch over whole.
4. **Views with work on them (`check/group-4-work-with-views`) and the clone-folder work.** 80 commits ahead, 30 behind. Too large to carry over. Split it after item 3. No branch named "clone folders" exists in the repository; if the clone-folder work is somewhere else, tell me which branch.
5. **`check/stack-11-new-views`.** Overlaps item 3 almost completely (41 shared files). Probably superseded by item 3. Check before using it.
6. **Drawing set steps (`check/drawing-set-steps`, bccc7563) and PDF author rows (`check/pdf-author-rows`, 026da02c).** Both 155–164 commits ahead, 27 behind, and about 43 files shared with main. Out of date as whole branches. Rebuild in small pieces on main. Drawing set steps waits with #1533, as agreed.

## What is left to do

- Lane: build `check/pane-scenes-refresh` and run the scenes tests.
- Print a detail's view filter is ported; still to do: the sheet's own page (`plan_page`) takes no view, so a model viewport there shows every annotation.
- Decide on item 5 and on the clone-folder branch.

## Small Views panel

The list, rename in place and place on the open sheet are on `check/views-panel-small`, on top of this branch. Folders, clone folders and the rest of the views work are not in it; they come by hand from `check/views-tidy` once this is in.
