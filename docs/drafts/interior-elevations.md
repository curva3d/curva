# Interior elevations (draft)

## What main already has

- **Section lines** (`curva-document/src/section_line.rs`, `commands/annotate/section_line.rs`): a
  plan polyline on the Sections layer, two circle marks with a reference, arrows, and a record
  with `flip`, `depth` and `reference`. The marks are drawn from the record each time, so they
  move with the line. Deleting the line does not touch any view.
- **Clipping planes** (`curva-document/src/clipping.rs`, `commands/layouts/clipping_plane.rs`):
  a rectangle that cuts away what is behind it in the listed views. This is the only cut that
  exists today.
- **Saved views** (`curva-document/src/views.rs`): a camera under a name (`target`, `yaw`,
  `pitch`, `distance`, `parallel`, `lens`, `style`). They are kept in the file, outside undo.
  A saved view holds no cut and no crop.
- **Room finding**: the Space command is not on main. It is on the `check/space-*` branches
  (`check/space-main` is not merged into main). Walls are on main as ordinary objects with
  the wall record.

## What I would reuse

- The section line record and its marks, for the interior mark: same circle, letters and arrows,
  one mark per wall side.
- `reference_name` for the letters.
- `save_view` and the saved view record, for the views themselves.
- The clipping plane record, for the cut just in front of the opposite walls.

## What is missing

1. A saved view has no cut. Each interior view needs the cut plane it looks through.
2. A saved view has no crop. Cropping to the room's width and height needs a window in the view.
3. Nothing links a view to the walls it was made from, so a view cannot follow a wall that moves.

## Questions, with my recommendation

1. **Room finding.** Space is not on main. Recommendation: wait for Space to merge, and build on
   its room finding. If it will not merge soon, I write a small wall search for this command
   only, and it is replaced later.
2. **Where the cut and crop live.** Recommendation: add optional fields to `SavedView`
   (`cut: Option<u64>` for the clipping frame, `crop: Option<[f64; 4]>`), defaulted in serde, so
   older views still open. This keeps one kind of view.
3. **Following a wall.** Recommendation: store on each interior view the mark's id and the
   wall ids it came from, and rebuild its cut frame and crop when those walls change, the same
   way section marks follow their line. Deleting the mark keeps the views, as with section lines.
4. **Rooms with more than four sides.** Recommendation: one view per straight side, letters
   continued with `reference_name` (A to Z, then AA), clockwise from north. A non-straight side
   (an arc) gets no view.
5. **Depth.** Recommendation: the option `Depth` defaults to the room's depth in plan (the
   distance to the opposite wall), remembered in the document as section lines remember theirs.

## Answer: can the section-view record carry the interior views?

Read on `check/section-view-app` (`b083cf11e`), `section_view.rs` and `viewpoints.rs`.

What it gives: a section view is a saved view of kind `Section`. Its cut is a `SectionCut` (a
start and an end in plan, the `keep` direction, and a depth), worked out from its line each time,
so it follows the line. `SectionCut::keeps` already tests a point is ahead of the cut within the
depth and between its ends, which is what an interior view needs. The view is named by its line's
reference, and `section_view_ids_of(line)` returns a list.

What it does not carry, for four views from one mark:
1. **The link is to one line only.** `Viewpoint::Section(u64)` names a line object; `add_section_view`
   refuses when the line already has a view. Four views from one mark need a viewpoint naming the mark
   and the side, for example `Viewpoint::Interior { mark, side }`, with the side's letter as the name.
2. **No crop.** `SectionCut` has no height. The crop is the side's length (the cut's start to end) by
   the wall height, so the view needs one more field, the crop height or the crop itself.
3. **The cut comes from a section line path.** An interior cut is the room side, its direction into
   the room and the default depth. That is a `SectionCut` built from the side's ends, so the same
   record works, but the cut is built from the walls, not from `cut_of_path`.

Recommendation: one new viewpoint variant and one optional crop field on the section view, both
defaulted in serde, so existing section views still open. The cut code and `keeps` are reused as they
are.
