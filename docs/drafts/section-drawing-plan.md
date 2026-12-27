# Section drawing: reading for the wiring

Written on `check/section-draw`. Line numbers are on that branch. Nothing here is compiled or run.

## (a) A sheet detail: what it draws, and where the cut goes in

- `crates/curva-app/src/sheets.rs:336` `detail_drawing` builds the detail's picture: the camera from the detail (`Camera::of_detail`), the display style, the model scene, and then `clipped_view(ClipView::Detail(detail.frame), ...)` at about `sheets.rs:356`.
- `crates/curva-app/src/clipping.rs:181` `clipped_view` takes the planes and their fills from `clipping_for` (`clipping.rs:127`), which reads `doc.planes_cutting(view)` (`clipping.rs:129`; defined at `crates/curva-document/src/clipping.rs:150`).
- The print side of a detail draws through `crates/curva-viewport/src/print.rs:505` into `print/detail.rs:65` `detail_marks`, which calls `cut_model` (`print/detail.rs:77`, defined at `:109`).
- **Where the cut outlines and fills go in:** a section view's cut planes are the `PlaneCut`s from `section_drawing::section_ends` (`crates/curva-document/src/section_drawing.rs`). They should be returned by `planes_cutting` for a detail or viewport whose saved view is a section view (kind `Section`, `section_cut_of` is `Some`). That gives the on-screen planes, and the print path gets the same cuts if it reads `planes_cutting` too (to confirm at `print.rs:505`). The outlines themselves are `section_drawing::section_outlines`, which uses `cutting::cut_outlines`.

## (b) The on-screen page

- The same route: `Curva::clipped_view` (`crates/curva-app/src/clipping.rs:181`) and `clipping_for` (`:127`) are the on-screen entry. The view is a `ClipView`, so a section view placed on a sheet and shown in its detail takes the same planes as (a).
- Viewport use: `clipping.rs:248`, `:304`, `:351` read `planes_cutting(ClipView::Viewport(0))`. A section view shown full size in a viewport needs the same planes there.

## (c) The hidden-line step, and the model clipped at the line and the depth

- One step only: `curva_kernel::hidden::hidden_lines` (`crates/curva-kernel/src/hidden.rs:207`), taking solids, curves, a `View` (eye, forward, right, up, parallel) and `Options`.
- Make2D uses it at `crates/curva-commands/src/commands/layouts/make2d/mod.rs:287`. Details use it at `crates/curva-viewport/src/print/detail.rs:213`, via `hidden` (`:222`), with the view from `print/detail.rs:42`.
- The section command already does the "behind the cut" case: `crates/curva-commands/src/commands/documentation/section_draw.rs`:
  - `cut_solids` (`:143`) gives the cut outlines and the solids kept behind the cut, with `clip_all` (`:118`) and `clipped_body` (`cutting.rs:48`);
  - `beyond_lines` (`:170`) runs `hidden_lines` on those behind bodies, seen flat, along the section, with `place` mapping plan points into the section plane.
- **Model clipped at the line and the depth:** use the same `section_ends(cut)` planes for `behind` (they keep only what is ahead of the line and within its depth). Pass the clipped bodies to `hidden_lines`, with the `View` built the way `beyond_lines` builds it (`section_draw.rs:173-181`). Do not write a second hidden-line step.

## (d) Where jog stretches would be laid side by side

- The stretches are `section_view::SectionCut::stretches` (`crates/curva-document/src/section_view.rs`): each has `from`, `to` (along the cut's direction) and `offset` (across).
- `section_drawing::section_ends` only uses `stretches.first()` today. For jogs, one `section_ends` per stretch, each with its own `from`/`to`/`offset`.
- Side by side: lay stretch *i* at the paper position after stretch *i-1*, by shifting its `from`/`to` so that they follow on along the view's width. The `place` closure in `section_draw.rs:183` is the pattern for mapping plan points onto the section plane.
- The 3D clipping of a jogged section shows the first stretch only, with a note in the view (coordinator's decision), until the drawing layer is wired.

## What is written and what is not

- Written: `section_outlines`, `section_ends` for the first stretch, tests on a wall (length and height), a wall the plane misses (nothing), and four walls cut by one line (each its own thickness and height).
- Not written: the wiring in (a) and (b), the behind lines in (c), the per-stretch placement in (d), and the house tests on mirroring and windows.
