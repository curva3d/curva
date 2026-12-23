# 0047: Curva writes its own IFC; IFClite only checks it

**Status:** Decided by the owner in chat · 7 December 2026 ("Agree with everything", relayed by
the orchestrator). Settles the library question decision 0031 left for the start of M4. Details
and the test itself: [IFC library head to head](../specs/ifc-library-head-to-head.md) (#1064).

**What was decided.**
1. **No OpenBIM.rs**, under either of its licences (AGPL-3.0 or a commercial one). Curva writes its
   own IFC 4.3 export (`crates/curva-ifc`).
2. **IFClite (MPL-2.0) is used only in tests:** it reads back the IFC files Curva writes, as a
   cross-check. It is a test-only dependency and is not shipped in Curva. `deny.toml` allows its
   two crates and nothing else under that licence.
3. **buildingSMART's sample files are test data:** the 5.5 MB Certification-datasets set
   (CC-BY-4.0) and a few files from the community set, with a notice crediting buildingSMART. The
   210 MB community collection is not committed.

**Why.** OpenBIM.rs read and wrote the test building best, but its commercial licence has no
published price, and the AGPL would add a duty to offer the source to anyone who uses a changed
Curva over a network, which a lawyer would have to check against Curva's plugin exception. Writing
our own is the most work, but keeps Curva's licences simple. IFClite reads all the test files
quickly and checks Curva's output independently, without being part of what users install.

**What was rejected.** OpenBIM.rs for reading and writing (above). IFClite as the writer: it has no
IFC 4.3 writer in Rust.

**Consequences.** Each IFC class Curva exports is Curva's own code to write and maintain (walls,
openings, doors, windows and slabs so far). `docs/architecture.md` (section on libraries and the
open questions list) still names both libraries as candidates; to be brought in line.

**To verify.** The owner's words also cover IFClite "to read IFC". Today it reads only in tests.
If IFC import ever ships using IFClite, that would ship MPL-2.0 code and needs the owner's yes
again.

**Revisit if** OpenBIM.rs changes its licence, or Curva's own writer cannot keep up with what
consultants need (a file another program refuses, or classes it would take months to add).
