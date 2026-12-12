# Spec: porting an IFC writer for Curva's OPO walls, openings and doors (draft)

**Status:** Draft, not approved. Architecture stream · 12 December 2026.
**Covers:** the IFC port plan the orchestrator asked for. It does not start any work. Nothing here
changes `curva-ifc` until the owner says yes and the licence question in §1 is answered.
**Builds on:** `docs/design/ifc-writer-comparison.md` (PR #1118), `C:\curva-scratch\architecture\reuse-study.md`,
the buildingSMART samples in #1114, and the existing `curva-ifc` crate (decision 0031, #1064).
**Rules:** no architecture objects until the owner answers. Pure Rust. Draft PRs only.

## 1. Blocking decision: licence

Curva's crates are declared `MIT OR Apache-2.0` (workspace `Cargo.toml`). The repository root also
holds a `LICENSE` file with the GPL-3.0 text, next to `LICENSE-MIT` and `LICENSE-APACHE`. The two
conflict, and the owner has to say which one applies.

ConstructCraft's `cc_ifc` and CreaBIM's `creabim-ifc` are both GPL-3.0. The comparison notes
(#1118) said the licence "allows" a port because Curva is GPL-3.0 too. That was based on the
root `LICENSE` file alone and is not safe to rely on.

- If Curva stays MIT OR Apache-2.0: **no code is copied** from either project. The port is written
  from the IFC standard and the samples, with the source read only as a reference, and the design
  notes say so.
- If the owner chooses GPL-3.0 for the IFC code: the copied modules keep their notices and the
  crate's licence is stated in the spec before any copy.

Nothing below is started until this is answered.

## 2. What would be ported, and from where

| Part | Source | Lines (source) | Use |
|---|---|---|---|
| STEP core: writer, entity ids, parameter lists | ConstructCraft `step.rs` | 329 | Port or rewrite, per §1 |
| Schema of the classes written | ConstructCraft `schema.rs` | 413 | Reference |
| GUIDs | ConstructCraft `guid.rs` | 85 | Port or rewrite, per §1 |
| Alternative for the STEP core | CreaBIM `step.rs`, `params.rs` | 399 + 730 | Reference only |
| Windows, materials, slabs (sample classes) | ConstructCraft `export.rs` | 4,477 | Reference, rewritten for OPO |
| Reading back | ConstructCraft `import.rs`, `parse.rs` | 5,444 + 571 | **Not in this plan** (see §6) |

Not ported in any case: the project models (`cc_core`, `creabim-core`), the joins
(`joins.rs`, `roof_join.rs`), and the families and openings of the other projects. OPO already
gives Curva its walls, joins and door type (OPO 0026).

## 3. How the parts map to OPO objects

Curva's objects come from OPO. The writer reads the built objects, not the project model.

| OPO object (after build) | IFC class written | Notes |
|---|---|---|
| Storey (one per document level) | IFCBUILDINGSTOREY | As `curva-ifc` writes it today |
| Wall object | IFCWALL (IFCWALLSTANDARDCASE where the wall is straight) | Layers → IFCMATERIALLAYERSET; the wall type → IFCWALLTYPE (not yet written) |
| Wall join | none | Joins are already trimmed into the wall's solid (OPO 0026). Nothing extra is written |
| Door object | IFCDOOR, with IFCOPENINGELEMENT in the wall | IFCRELVOIDSELEMENT and IFCRELFILLSELEMENT tie them |
| Door type | IFCDOORTYPE | Through IFCRELDEFINESBYTYPE |
| Window (when OPO has one) | IFCWINDOW, IFCWINDOWTYPE | Needed for sample 1; OPO window not yet built |
| Slab, roof, stair, space | out of scope for this port | Sample 2 needs them; see §5 |

Geometry: the solid from `curva-kernel` is written as an extruded area or a face-based
representation (sample 2 uses triangulated face sets). The exact-geometry rule (OPO 0029) means
curved surfaces are written as their true form, not as approximations, where the standard allows.

## 4. Tests

- **Samples:** `wall-with-opening-and-window.ifc` (47 classes) and `Simple-Scene/Building-Architecture.ifc`
  (63 classes), from #1114, copied as data under `crates/curva-ifc/tests/data/buildingsmart/` with
  the attribution notice (CC-BY-4.0). Samples are read only, never edited, and never downloaded by
  the test itself.
- **Read-back check:** every file the writer makes is read back with IFClite (test-only, never
  shipped) and compared with the model: wall count, door count, opening count, storey, placement.
- **Round trip, for the classes we write:** a model written, read back and written again gives the
  same classes and the same geometry within tolerance.
- **Per-class checks:** one test per class in §3, using a small model.
- **Sample coverage (not a pass rule):** the count of sample classes the writer produces, so
  progress shows; the pass rule is the read-back and round-trip tests.

## 5. Steps (for a stream to follow in order)

Each step ends with `cargo test -p curva-ifc -j 2 -- --test-threads=2`. Stop and report at the
marked points.

1. **Licence (stop):** the owner answers §1. If the answer is unclear, stop; do not copy code.
2. Write the STEP core (writer, entity ids, parameter lists) and its unit tests. No Curva objects yet.
3. Add GUID creation and check it against the samples' GUIDs format.
4. Map storey, wall, opening, door (§3) for OPO walls and doors only. Test each with the read-back.
5. Add the door type and the wall type (IFCDOORTYPE, IFCWALLTYPE, IFCRELDEFINESBYTYPE).
6. Run the samples' read-back for sample 1 (wall, opening, window). Stop and report the class
   gaps: window and materials are the expected ones.
7. (Stop, owner's decision) Windows, materials and slabs for sample 1 and sample 2. Estimated
   2 to 4 weeks for sample 1 and 2 to 3 weeks for sample 2 (from #1118).
8. Open a draft PR per step, stacked on the one before. No merge without the owner.

## 6. Out of scope

- Reading IFC back into Curva's document (import). It is a separate cost of 3,000 to 5,400 lines
  per project and needs its own spec.
- Georeferencing, classifications, quantities, styled items (sample 2 needs these; not in steps 1 to 6).
- IFC 2X3 and IFC 5 output. The writer targets IFC 4.3, as `curva-ifc` does now (decision 0031).

## 7. Estimate and risk

- Steps 1 to 6: a few weeks, with the STEP core the cheapest part and the object mapping the largest.
- Risk: medium. The samples and IFClite check the file, but not how a BIM tool will read it.
- Main risk: the licence. If it blocks copying, the port is a rewrite and takes longer.

## 8. Decisions needed from the owner

1. Licence for the IFC code (§1). Blocking.
2. Whether windows, materials and slabs (steps 6 and 7) are wanted now, or only walls, openings and doors.
3. Whether IFC import is wanted at all, and when (§6).
