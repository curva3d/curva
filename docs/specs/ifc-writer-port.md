# Spec: an IFC writer for Curva's OPO walls, openings and doors (draft)

**Status:** Approved by the owner, 12 December 2026, option A in §1. His words: "Let's build our
own but let's use the others as reference, so we avoid creating something that already exists."
Step 1 (§5) has started as draft PRs. No GPL code is copied.
**Covers:** the IFC plan. Curva's own MIT OR Apache-2.0 IFC writer and reader, with ConstructCraft,
CreaBIM and BIMCraft (both the Rust and the JavaScript `getcadcraft/bimcraft`) used as references.
**Builds on:** `docs/design/ifc-writer-comparison.md` (PR #1118), `C:\curva-scratch\architecture\reuse-study.md`,
the buildingSMART samples in #1114, and the existing `curva-ifc` crate (decision 0031, #1064).
**Rules:** no architecture objects until the owner answers. Pure Rust. Draft PRs only.

## 1. Blocking decision: how to get the IFC code

Decision 0025 makes file-format crates `MIT OR Apache-2.0`, and `curva-ifc` is one. A permissive
crate must never depend on GPL code. Curva's plugin exception (GPLv3 section 7) cannot be extended
to ConstructCraft's or CreaBIM's GPL code without their authors' permission. So copying their code
would either break decision 0025 or weaken the plugin exception. (The repository root also holds a
GPL-3.0 `LICENSE` file, next to `LICENSE-MIT` and `LICENSE-APACHE`; the owner should confirm which
licence the crates carry.)

The two options:

- **Option A (recommended): borrow designs and test cases, not code.** Grow Curva's own
  `MIT OR Apache-2.0` writer. Read ConstructCraft's and CreaBIM's writers for what they write and
  how they structure it, and write our own code from the IFC standard and the buildingSMART
  samples. Their tests are re-written as our tests, from the same samples. No line of their code
  enters Curva.
- **Option B: port their GPL code.** Blocked by decision 0025 and the plugin exception, unless the
  owner changes the licence of the crate or the authors give permission. Not recommended.

Only option A is planned in §5. Nothing is started until the owner chooses.

## 2. What is read from where, and what gets written

Under option A, nothing is copied. These sources are read as references for design and test
cases, and our code is written fresh:

| Part | Source | Lines (source) | Use under option A |
|---|---|---|---|
| STEP core: writer, entity ids, parameter lists | ConstructCraft `step.rs` (and CreaBIM `step.rs`, `params.rs`) | 329 (399 + 730) | Read for structure; write our own |
| Schema of the classes written | ConstructCraft `schema.rs` | 413 | Read for the class list; write our own |
| GUIDs | ConstructCraft `guid.rs` | 85 | Read for the format; write our own |
| Windows, materials, slabs (sample classes) | ConstructCraft `export.rs` | 4,477 | Read for what is written; write our own |
| Test cases | the samples in #1114, plus the projects' tests | — | Re-written as our tests |
| Reading back | ConstructCraft `import.rs`, `parse.rs` | 5,444 + 571 | **Not in this plan** (see §6) |

Not used in any case: the project models (`cc_core`, `creabim-core`), the joins
(`joins.rs`, `roof_join.rs`), and the families and openings of the other projects. OPO already
gives Curva its walls, joins and door type (OPO 0026).

## 3. How the parts map to OPO objects

Curva's objects come from OPO. The writer reads the built objects, not the project model.

| OPO object (after build) | IFC class written | Notes |
|---|---|---|
| Storey (one per document level) | IFCBUILDINGSTOREY | As `curva-ifc` writes it today |
| Wall object | IFCWALL (straight walls too: the IFC4 buildingSMART samples use IFCWALL and never IFCWALLSTANDARDCASE, checked 12 Dec) | Layers → IFCMATERIALLAYERSET; the wall type → IFCWALLTYPE (not yet written) |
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

1. **Option (done, 12 Dec 2026):** the owner chose option A. No code is copied from ConstructCraft
   or CreaBIM; their designs and tests are read and re-written. Step 2 below is the first build
   step.
2. Write the STEP core (writer, entity ids, parameter lists) and its unit tests. No Curva objects yet.
3. Add GUID creation and check it against the samples' GUIDs format.
4. Map storey, wall, opening, door (§3) for OPO walls and doors only. Test each with the read-back.
5. Add the door type and the wall type (IFCDOORTYPE, IFCWALLTYPE, IFCRELDEFINESBYTYPE).
6. Run the samples' read-back for sample 1 (wall, opening, window). Stop and report the class
   gaps: window and materials are the expected ones.
7. (Deferred, owner's answer "A", 13 Dec 2026) Windows, materials and slabs for sample 1 and sample 2.
   Estimated 2 to 4 weeks for sample 1 and 2 to 3 weeks for sample 2 (from #1118). The owner's
   question was whether architecture should export them now (A: later, finish walls, openings and
   doors first, so a real export can be opened and judged; B: now). The owner chose A. Not started
   until the owner has judged a real export of walls, openings and doors.
8. Open a draft PR per step, stacked on the one before. No merge without the owner.

## 6. Out of scope

- Reading IFC back into Curva's document (import). It is a separate cost of 3,000 to 5,400 lines
  per project and needs its own spec.
- Georeferencing, classifications, quantities, styled items (sample 2 needs these; not in steps 1 to 6).
- IFC 2X3 and IFC 5 output. The writer targets IFC 4.3, as `curva-ifc` does now (decision 0031).

## 7. Estimate and risk

- Steps 1 to 6: a few weeks, with the STEP core the cheapest part and the object mapping the largest.
- Risk: medium. The samples and IFClite check the file, but not how a BIM tool will read it.
- Main risk: effort. Under option A the writer is written from the standard, so the STEP core and
  the schema take longer than a copy would; the estimate above assumes this.

## 8. Decisions needed from the owner

1. Option A or B for the IFC code (§1). Blocking. Recommended: A.
2. Whether windows, materials and slabs (steps 6 and 7) are wanted now, or only walls, openings and doors.
   **Answered 13 Dec 2026 by the owner: "A".** Later: finish walls, openings and doors first, so a real
   export can be opened and judged. Step 7 stays deferred until then (see §5, step 7).
3. Whether IFC import is wanted at all, and when (§6).

### Step 6 result (12 Dec 2026): class gaps for sample 1

Sample 1 (`wall-with-opening-and-window.ifc`) uses the wall, opening, door and storey classes the writer emits. Not emitted by the writer:

- Window: IFCWINDOW, IFCWINDOWTYPE (expected gap; windows are step 7, owner's decision).
- Materials: IFCMATERIAL, IFCMATERIALLAYER, IFCMATERIALLAYERSET(USAGE), IFCMATERIALCONSTITUENT(SET), IFCRELASSOCIATESMATERIAL (expected gap; step 7).
- Project records: IFCOWNERHISTORY, IFCPERSON(ANDORGANIZATION), IFCORGANIZATION, IFCAPPLICATION, IFCPOSTALADDRESS, IFCPROJECTLIBRARY, IFCRELDECLARES. Not in the step list; a reader-side check would not need them, so they are left for the owner to rule on.
- Quantities and unit conversions beyond IFCSIUNIT: IFCQUANTITY*, IFCELEMENTQUANTITY, IFCCONVERSIONBASEDUNIT, IFCMEASUREWITHUNIT.

**Sample-count test (reader step):** a test that runs each buildingSMART sample through the reader-to-writer path and compares entity counts per type is part of the reader step, not the writer steps. It needs a sample-to-model reader that does not exist yet. The reader step owns it, with attribution in the test file (CC-BY-4.0, see `tests/data/buildingsmart/NOTICE.md`).
