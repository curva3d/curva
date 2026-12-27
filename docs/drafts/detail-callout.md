# Detail callouts

**Status:** draft, first step only. Not built.

## What the user does

In a plan or section view, the command `Callout` asks for a rectangle on the view. It makes a new saved view
cropped to that rectangle, at a larger scale (five times by default: a 1:100 view gives 1:20), and draws the
mark on the original view: a dashed rectangle with rounded corners, and a circle with the detail's number.
Once the detail view is placed on a sheet, the circle also shows that sheet's number. The mark follows the
number and the sheet number when they change, as section marks do. Dragging the detail view onto a sheet
places it at its own scale.

## Decisions (my recommendations, easy to change)

- **The crop is a rectangle in the view's plane**, stored on the saved view as `crop` (two corners, in model
  units). A view with no crop is the whole view, as now. Interior elevations use the same field; it is not on
  the interior branch yet, so the first step adds it to `SavedView` with `#[serde(default)]`.
- **Scale factor** is stored with the callout (`factor`, default 5). The detail view's scale is the parent's
  scale divided by the factor, rounded to a standard scale when there is one.
- **The number** is the next free detail number in the document, counted from 1; it can be typed over.
- **Following the sheet number**: the circle's text is a field (`%<LayoutUserText("Number")>%`), so it updates
  without a redraw, like section marks.

## Steps

1. Store the crop, scale factor and number on the saved view, with a test that they round-trip through the file.
2. The `Callout` command: rectangle, factor, then a saved view with the crop.
3. The mark on the parent view, drawn dashed with rounded corners, and the circle with the number.
4. Placing the detail view on a sheet at its scale, and the sheet number in the circle.

## Not in this draft

Nested callouts, callouts on sections that are not plans, and the mark's own styles.

## Status and waits (27 December 2026)

Done (not compiled): the view's own plane (`set_view_frame`, `to_plane`, `from_plane`); the `Callout` command
(two corners, a saved view `Detail N` cropped to the box, the mark as one group named `Detail N`); the crop set
after the save.

Still to do, in the coordinator's order:
1. **A stable link from the mark to its view.** A name is not a link. It needs an id on the saved view, and a
   record of that id on the mark's group, as section lines keep theirs. This adds a field to `SavedView`, which
   every literal site must fill in (named views, the camera, tests), so it is a change to make with the lane.
2. **One undo for the mark, the view and the crop**, proven by a test: one undo, then redo, all three back with
   the same crop.
3. **Moving or resizing the box changes the crop in the same undo step**, through the document's change path, not
   an app hook. Deleting the mark keeps the view.

Waits:
- **Sheet number in the mark:** the sheet is the first one with a detail that shows this view. In main a detail
  does not know its view, so this waits for the layouts branches.
- **The scale (five times by default):** waits for the scale field on the layouts branches, so it is not added
  here.
