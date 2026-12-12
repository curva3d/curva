# IFC writers: ConstructCraft and CreaBIM against Curva's, on the buildingSMART samples

Design notes only; no port. Written by the architecture stream, from source read in shallow
clones (not run). Covers the two samples in #1114: `wall-with-opening-and-window.ifc` (47
classes) and `Simple-Scene/Building-Architecture.ifc` (63 classes), 79 distinct classes together.

## How the three writers compare

"Mentions" is a count of distinct IFC class names in each writer's source (quoted STEP names). It
includes reading code, so it is an upper bound on what each writes, not a runtime result.

| Writer | Lines | Sample classes it mentions | Sample 1 | Sample 2 |
|---|---|---|---|---|
| Curva (`curva-ifc`) | 829 | 23 of 79 | 23 of 47 | 20 of 63 |
| ConstructCraft (`cc_ifc`) | 13,722 (export 4,477; import 5,444) | 60 of 79 | 37 of 47 | 49 of 63 |
| CreaBIM (`creabim-ifc`) | 13,564 (export 3,225; import 3,280) | 63 of 79 | 37 of 47 | 52 of 63 |

Curva's writer covers the classes the walls, openings and doors need, plus the spatial tree. The
two others cover the classes the samples need, including windows, slabs, roofs, materials,
quantities, classifications and styles.

## What Curva lacks for the samples

- Sample 1 (wall, opening, window): IFCWINDOW and IFCWINDOWTYPE, the material layer set family
  (IFCMATERIAL, IFCMATERIALLAYER, IFCMATERIALLAYERSET, IFCMATERIALLAYERSETUSAGE), IFCRELASSOCIATESMATERIAL,
  IFCRELDEFINESBYTYPE, and the wall type.
- Sample 2 (scene): slabs and roofs with types, IFCSPACE and zones, furniture and a chimney, classification,
  quantities (IFCELEMENTQUANTITY, IFCQUANTITY*), styled items and surface styles, the triangulated
  face set, and the map conversion and projected CRS for georeferencing.

## What the work would take

- **The STEP core** is small in both: ConstructCraft `step.rs` (329), `schema.rs` (413), `guid.rs`
  (85); CreaBIM `step.rs` (399), `params.rs` (730). Rewriting that core from the standard, with
  our own tests: a few days.
  **Licence:** ConstructCraft and CreaBIM are GPL-3.0. Decision 0025 makes file-format crates
  MIT OR Apache-2.0, and a permissive crate must never depend on GPL code; the plugin exception
  (GPLv3 section 7) cannot be extended to their code without their authors' permission. So their
  code cannot be copied into Curva. An earlier version of this note said the licence allowed a port
  because Curva is GPL-3.0; that was wrong.
- **The mapping** from a project model to IFC is the large part and depends on each project's model:
  ConstructCraft `export.rs` (4,477) and `geometry.rs` (2,359) read `cc_core`; CreaBIM `export.rs`
  (3,225), `shape.rs` (1,743) and `tess.rs` (642) read `creabim-core`. Neither can be copied as it
  stands; each mapping would be rewritten for OPO objects and Curva's document, as ours is.
- **Reading IFC back** (import, 3,000 to 5,400 lines each) is a separate cost; the samples test
  reading through IFClite, not through these readers.

## Recommendation

1. Keep Curva's writer as the owner of the mapping for OPO walls, openings and doors.
2. When the owner approves an IFC expansion, write Curva's own STEP core from the standard, using
   ConstructCraft's `step.rs` and `schema.rs` as design reference only (no code copied), and check
   it against #1114's samples.
3. Write the window, material and slab mappings from those writers' export code as design
   reference, with our own tests from the samples. Estimated effort: 2 to 4 weeks for sample 1 and
   2 to 3 weeks for sample 2. Risk: medium. Checked by the samples, and by IFClite read-back.

Nothing here is ported, and no code from ConstructCraft or CreaBIM may enter Curva (decision 0025).
The owner decides whether to go ahead; the spec is `docs/specs/ifc-writer-port.md` (#1133).
