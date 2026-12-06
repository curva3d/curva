# 0043: OPO is Curva's object format; `.curvaobj` is cancelled

**Status:** Decided by the owner on 26 November 2026, as maintainer of OPO (OPO decision 0021,
`github.com/opo-format/opo/decisions/0021-opo-is-curvas-object-format.md`). Recorded on Curva's
side on 6 December 2026 (#973), as OPO 0021 asks.

Curva's architecture (section 5b) planned its own smart-object file, `.curvaobj`, with logic
written in Rhai or as WebAssembly modules. It was never specified beyond a few lines. Meanwhile
OPO was started as an open format for parametric architectural objects, with Curva as its first
application. Two formats would drift apart and split the library.

**Decided:** Curva uses OPO (`.opo`) for smart objects: doors, windows, stairs, furniture, wall
types and the rest. `.curvaobj` is cancelled.

- An `.opo` is an IFC5 (IFCX) document with an `opo::` extension, in a zip; its formulas are a
  small FEEL subset with no loops, files or network (OPO decisions 0002 to 0005).
- Curva reads and evaluates objects with the Rust crates in `github.com/opo-format/opo-rs`, called
  only from `crates/curva-architecture` (decision 0042).
- OPO hands Curva exact geometry only, which Curva builds with its own kernel (OPO 0022, 0029).
- Wall joins: Curva finds where walls meet, OPO computes the corner (OPO 0026). A wall is one
  solid; its layers are hatched where cut (OPO 0028).

**Kept from `.curvaobj`:** one definition with many placements, each with its own values;
representations that may be generated, fixed (an imported model) or hand-drawn; downloaded objects
can't harm the user's computer.

**Consequences:** `docs/architecture.md` sections 5b, 10b and 12 now name OPO. Objects made in
Curva are saved as `.opo` and open in any OPO application, including the planned Rhino plug-in.
OPO work happens in the OPO repositories, never from a Curva session (OPO 0025, `AGENTS.md`).

**Revisit if** OPO stalls or stops meeting Curva's needs (exact geometry, IFC, speed).
