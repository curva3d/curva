# Pictures: what Curva has, what is missing, and the plan

Status: a reading of `origin/main`, not a build. Nothing here is compiled or drawn.

## What exists today

- **No picture object.** `Shape` (`crates/curva-document/src/shape.rs`) has Curve, Body, Instance,
  Annotation and Mesh, and no image variant. Nothing in the document holds a bitmap.
- **No image import.** The 3dm reader does not read bitmaps; `curva-3dm/src/write/mod.rs` only writes
  the empty bitmap table. DXF and DWG import and export carry no raster images either.
- **Renderer: no textures on objects.** The viewport's textures are for the scene, glass blur and the
  final copy (`gpu/picture.rs`, `finish.rs`, `glass.rs`). Nothing samples an image onto an object.
  The style has a `textures` switch (`style/mod.rs`), and it is not a picture.
- **PDF: vector only.** `curva-pdf` uses krilla with `default-features = false` and the
  `simple-text` feature. Its own comment says "no raster image ... loading yet".
- **Decoders:** `png` 0.18 is already a workspace dependency (`curva-app`, `curva-viewport`). No JPEG
  decoder is in the workspace.
- **Size of the change:** `Shape::Mesh` alone appears in 281 places across 109 files. A new `Shape`
  variant would touch every match on it.

## Recommended design (for the first commits)

1. A **document-level picture store**, beside `views`, `styles` and `cplanes`: each picture has an id,
   a layer, its pixels (PNG bytes, held as they were given), its pixel size, and a placement: a
   corner, two axis vectors in the plane, transparency 0 to 100, and a lock. Scale and rotation change
   the axes, so no `Shape` variant is needed.
2. **Scale to reality** is two points on the picture and a typed distance. It sets the axis length.
3. **Saved in the Curva file** with the store. A warning above 20 MB of pixels.
4. **Page and PDF:** a picture is drawn below all lines, in the sheet detail and in the PDF. The PDF
   needs krilla's raster feature (see decisions below).
5. **DXF:** named as left out in the export report, since the DXF writer has no raster image path.

Trade-off to decide: a store means move, scale and rotate need their own commands, instead of reusing
the object transforms. That is the cost of avoiding the 281-site change.

## Decisions needed before code

- **JPEG:** a JPEG decoder is a new dependency. Coordinator's rule: no new outside library without
  telling. Proposed: PNG only in the first commits, then JPEG once approved.
- **PDF images:** krilla's raster-image feature changes `curva-pdf`'s feature set. Needs approval.
- **Renderer:** drawing a picture on screen needs a textured quad in the viewport. Proposed: a cloud
  thread, once the document side and the PDF are in.

## Steps

1. Document: picture record, store, add/move/scale/rotate/transparency/lock/layer, undo, file save and
   load, with tests. (Not started.)
2. Scale by two points and a typed distance. (Not started.)
3. File size warning above 20 MB. (Not started.)
4. 3dm: the format library's bitmap support needs a read first. (Not started.)
5. PDF: raster images under the lines. (Blocked on the feature decision.)
6. DXF: named as left out. (Not started.)

## Status after part 4 (document side)

Done, written and not run: the picture types, format from the bytes, transparency clamped to 0 to 100,
the image store in the state (shared by Arc, so undo copies no bytes), save and open, the 20 MB warning,
PNG and JPEG pixel size from the header (no decoder), a surface's picture set and read on objects, and
the two-point true-distance scale as a pure function.

Not done: the Picture command (needs a file choice from the app, which the recipe steps do not yet
give), transparency in Properties, the page and PDF parts, and the JPEG decoder (not needed until a
decoded image is drawn). Exploding or cutting a picture surface should drop the picture with one line;
not done.

## Renderer notes for a cloud thread

A textured quad per picture surface, drawn under the lines of the view:
- Corners from the surface's four points, in the surface's plane; the texture is the picture's pixels,
  decoded once and cached by picture id.
- Transparency from the picture's value: alpha = 1 - transparency / 100, blended before the lines.
- Drawn first in the scene, depth-tested like a face so it is hidden by solids in front of it.
- Needs a PNG and a JPEG decode path, and a texture upload per picture, released when the picture is
  no longer in the state.
