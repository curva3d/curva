# PDF and DXF of the same sheet: what each draws

Status: a reading of the code on `origin/main`, not a run. Nothing here is compiled or drawn. Each
row says what was read and what is still unchecked.

## How the two are made

- A sheet's page is built once (`curva_document::Page`, `Mark::{Line, Fill, Text}` plus `PageArc`).
- The PDF is written from that page by `curva_pdf::write_pdf_with` (`crates/curva-pdf/src/lib.rs`).
- The DXF and DWG take the same page, converted by `sheet_of_page` in
  `crates/curva-app/src/sheet_export.rs`, into `curva_dxf::sheet::Sheet` marks, and
  `crates/curva-dxf/src/sheet.rs` writes them as entities.
- So a line, fill, arc or circle that the page has reaches the DXF with the same points, colour,
  weight and dashes. The differences come from the conversion and from the writer.

## Kind by kind

| Kind | PDF | DXF/DWG | Difference found by reading |
|---|---|---|---|
| Lines (walls, doors, windows, columns, stairs) | `Mark::Line`, points, colour, width, dashes | `SheetMark::Line`, polyline, same values | None found. Dashes become a linetype (`dash_linetype`). Not run. |
| Layers | kept as `source` object | `layer_of` gives the object's layer path | Depends on the path name; not checked for clashes. |
| Arcs and circles | `PageArc::Arc` / `Circle` | ARC / CIRCLE entities | Same values. Not run. |
| Filled areas (solid) | `Mark::Fill` solid | `SheetFill`, `FillPattern::Solid` | None found. |
| Patterned hatches | drawn as fills on the page | `FillPattern::Solid` only in `sheet_of_page` | **Open:** the DXF gets a solid fill, not the pattern. `origin/check/sheet-dxf-3` ("a patterned hatch goes out as one HATCH with its pattern lines") is the lane for this. Not repeated here. |
| Text | `Mark::Text` is invisible search text; `write_text` draws it searchable | `sheet_mark` returns `None` for `Mark::Text`; text comes from its annotation as editable text | **Open:** the DXF text is written from the annotation, the PDF text from the page's mark. The two could differ in content or position. Not checked. |
| Text colour | per page mark | `SheetText` colour | `origin/check/sheet-dxf-3` ("text keeps its colour") covers this. Not repeated here. |
| Dimensions | drawn as lines and text on the page | the same lines and text, no DIMENSION entity | Drawn output the same; the DXF dimension is not editable. Not a loss of drawn content. |
| Blocks | exploded on the page | exploded in the DXF too | Same, since both come from the page. |
| Images | no page mark kind found | none | Not checked whether an image on a sheet reaches either output. |
| Clipped details | clipped on the page | the page's lines, already clipped | Same, since both come from the page. |
| Line weights | `width` in mm | `width_mm` | Same values. A hatch's weight is covered by `sheet-dxf-3`. |
| Dashes by scale | `dashes` in mm, scaled on the page | `dashes_mm` | Same values. Not run. |
| Tags | drawn as text/lines | as text/lines | Not checked. |

## Still open, and what checking needs

1. Text: compare the PDF text mark with the annotation text used for the DXF, for one sheet with a
   text, a dimension and a tag. Needs a run of both outputs.
2. Images: find out whether a sheet image reaches the page at all.
3. Hatches: `sheet-dxf-3` first.
4. Every row marked "not run" needs a drawn comparison, not a reading.

## Fixes

None made in this draft. The open items above either sit with `origin/check/sheet-dxf-3` or need a
drawn comparison before any fix is written.
