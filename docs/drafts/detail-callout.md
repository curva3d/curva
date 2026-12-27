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
