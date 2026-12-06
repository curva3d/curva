# Status: architecture stream

*Written only by the architecture stream, which owns the inside of `crates/curva-architecture`
(new) and its own new architecture files elsewhere (see `AGENTS.md`). Updated at the end of every
work session. Newest first.*

**Tidy-up first (owner's rule, 19 November 2026, `AGENTS.md`):** every stream starts each session
by completing one open `tidy-up` issue in code it owns, before its next feature; with none open, it
goes straight to features. *(Added to every status page at the owner's request.)*

## 6 December 2026 — stream started (decision 0042)

**Started** by the owner, before the big-scene speed target is met (his choice: the first weeks
are study, specs and the building model). Milestone M4 in `docs/architecture.md`.

**First work, in the owner's words:** look at OPO on GitHub, understand it, test the walls and
doors first using OPO, and suggest how OPO and Curva can improve. Tracked in #973.

**Where OPO stands (6 December 2026, read from `github.com/opo-format/opo`):**
- An `.opo` is an IFCX (IFC5) document with an `opo::` extension, packaged as a zip; values in
  metres and degrees; formulas in a FEEL subset (OPO decisions 0002 to 0005).
- OPO is Curva's object format; `.curvaobj` is dropped (OPO 0021). Curva has not recorded this on
  its side yet: `docs/architecture.md` section 5b still describes `.curvaobj`.
- Wall and door come first, end to end, against an acceptance checklist the owner approved on
  26 November 2026 (OPO 0025). Wall joins are split between the application and OPO (OPO 0026); a
  wall is one solid and its layers are drawn (OPO 0028); applications get exact geometry only
  (OPO 0029). How applications create walls: `docs/applications/creating-walls.md` in `opo`.
- The Rust crates in `opo-rs` (pinned from `opo`): `opo-feel`, `opo-model`, `opo-ifcx`,
  `opo-recipe` (2D regions, extrude, sweep, revolve, repeat, nested objects), `opo-check`,
  `opo-build`, `opo-render` (SVG plans and 3D views). The objects live in `library` as YAML.

**Not started:** no code yet; `crates/curva-architecture` doesn't exist.
