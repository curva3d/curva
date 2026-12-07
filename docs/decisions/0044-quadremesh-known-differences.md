# 0044: QuadRemesh leaves adaptive size and guide curves as known differences

**Status:** Decided by the owner, through the orchestrator · 6 December 2026. Changes one part of
decision 0033 (QuadRemesh on quadrs): of what Rhino's QuadRemesh has and quadrs lacks, Curva adds
hard edges, symmetry and SubD output, but not adaptive size or guide curves. The rest of 0033, and
0036 (a patched copy of quadrs), stand.

**What was decided.** Curva's QuadRemesh has every option Rhino 8's has but three, and those three
stay missing: `AdaptiveSize` and `AdaptiveQuadCount`, which let Rhino make quads smaller where the
surface curves more, and guide curves, which steer the quads along curves the user draws. Curva's
quads are all about one size, as quadrs 1.0.0 makes them. The reference table
(`docs/commands/rhino-reference.md`) lists the three as known differences, and QuadRemesh stays
`partly` there. Issue #329 closes; #349 (back to the released quadrs) goes on.

**Why.** quadrs 1.0.0 uses one quad size for the whole mesh, and takes its constraints only from
borders and hard edges. Both features would mean changing its inner workings in Curva's copy, which
decision 0036 keeps to the repeatability fix so that Curva can go back to the released crate.

**Rejected.**
- Patching the copy further and offering the changes to quadrs' author: more custom code to carry,
  and a longer way back to the released crate.
- Waiting for quadrs to add them: nothing says it will, and #329 would stay open with no end.

**Revisit if** quadrs adds a size per point or constraints along curves, or users need quads that
follow the surface's curvature or their own curves.
