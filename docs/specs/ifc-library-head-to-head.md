# IFC library head to head (decision 0031)

**Status:** test done and decided 7 December 2026, by the architecture stream. The owner decided
(see [The owner's decision](#the-owners-decision)). Tracked in #1064.

Decision 0031 said the IFC library is chosen at the start of M4, after a head-to-head test: read
the sample files, write a test building, run IDS checks. This is that test, between the two
candidates: **OpenBIM.rs** (`openbim-ifc` 0.42) and **IFClite** (`ifc-lite-*` 32.0).

![A 5 m wall with a door opening and a door, written by OpenBIM.rs, read back and drawn by IFClite](ifc-library-head-to-head/building.svg)

*The test building: OpenBIM.rs wrote it, IFClite read it back, cut the opening and drew it.*

## What was tested

1. **Reading:** 34 IFC files (IFC2x3, IFC4 and IFC4.3, walls, slabs, doors, windows, curved and
   boolean geometry), taken from IFClite's own test files. Each library read every file. OpenBIM.rs
   also wrote each one back out and read it again; IFClite turned the walls, slabs, doors, windows,
   beams, columns and roofs into meshes.
2. **Writing:** a test building in IFC 4.3 (IFC4X3_ADD2, Reference View): project, millimetre
   units, site, building and storey, a 5000 × 230 × 2700 wall as an extrusion, a 900 × 2100 opening
   that voids it, a door that fills the opening, the wall and door placed on the storey, and
   `Pset_WallCommon.IsExternal`. Then it was read back and checked against the schema.
3. **Cross-check:** IFClite read the file OpenBIM.rs wrote, cut the opening out of the wall and
   measured both solids.

The two test programs are kept next to this page: [openbim-test.rs](ifc-library-head-to-head/openbim-test.rs)
and [ifclite-test.rs](ifc-library-head-to-head/ifclite-test.rs).

## Results

| | OpenBIM.rs 0.42 | IFClite 32.0 |
|---|---|---|
| **Licence** | AGPL-3.0-or-later **or** commercial (11 of its 42 crates carry the licence; the rest come with them) | MPL-2.0 (77 crates) |
| **Reads the 34 files** | 34 of 34, 11,630 entities, 80 ms | 34 of 34, 18 ms |
| **Round trip** | Every file written and read again with nothing lost | Not offered from Rust |
| **Meshes** | Has a geometry crate (not tested: Curva makes its own geometry) | 147 of 151 products meshed. The 4 others were not looked into |
| **Writes IFC 4.3** | Yes. Its builder checks each entity's attributes against the IFC 4.3 schema as it is added. The test building passed the schema check | No Rust writer for IFC 4.3 files. Its export crate writes glTF, CSV and IFC5 |
| **Schema check** | Built in. Two rules it doesn't check yet: one shared world coordinate system per file, and the property set catalogue | IDS checks exist, not tested here |
| **Toolchain** | Rust 1.99, the version Curva uses | Builds on stable Rust. Decision 0031 said it needed nightly; that is no longer true |
| **Cross-check** | — | Wall with its opening: 2.6703 m³, door 0.0756 m³, both exactly as drawn |

## What this test didn't cover

- **IDS checks.** No IDS file was written yet. That belongs with the first wall in CI.
- **The buildingSMART sample files.** Downloading them needs the owner's permission. The 34 files
  used here are IFClite's own test files.
- **Exact curved geometry.** Writing an IfcAdvancedBrep from solidcore will be tested once Curva
  exports its own walls.

## Recommendation (as written before the owner's decision)

If the owner had accepted the AGPL, OpenBIM.rs would have read and written IFC. The owner did not,
so the path below is the one taken.

- **Curva writes its own IFC export**, which is the most work of the three paths: the STEP file
  format, the IFC entities and the schema checks that OpenBIM.rs already has.
- **IFClite reads IFC** and checks the files Curva writes, as a test-only cross-check.

## The owner's decision

Decided 7 December 2026, relayed by the orchestrator in the owner's words: "Agree with everything."

1. **OpenBIM.rs: no**, neither under the AGPL nor a commercial licence. Curva writes its own IFC
   export.
2. **IFClite: yes**, to read IFC, and as a test-only cross-check of the IFC files Curva writes.
   It is MPL-2.0 and is not shipped.
3. **buildingSMART samples: yes.** The automated tests use the 5.5 MB Certification-datasets set
   (CC-BY-4.0) and a few files picked from the community set. The test-data folder carries a
   notice that credits buildingSMART. The 210 MB community collection is not committed.

Background for the decision: OpenBIM.rs's commercial licence has no published price; it is granted
only by separate written agreement. Curva is GPL-3.0 (decision 0025), which can be combined with
AGPL-3.0 code, but the AGPL would add a duty to offer source to people who use a modified Curva
over a network. A lawyer would need to confirm what that means for Curva's plugin exception and its
MIT or Apache-2.0 libraries.

Follow-up: #1064 (M4, label architecture), "IFC: own writer, IFClite reader and cross-check,
buildingSMART samples".
