# 0042: back to solidcore's own solidcore-ops

**Status:** Decided by the owner in chat · 30 November 2026, on three conditions. On hold since 1 December 2026: the timings do not hold (see the end). Will replace 0037 once they do.

**What was decided.** Curva uses solidcore's released `solidcore-ops` again and no longer keeps
its patched copy in `crates/curva-kernel/vendor/`. Every solidcore crate moves from `9342f32` to
`c6d5d7a`.

**Why.** Decision 0037 kept the copy only until solidcore stopped running every call behind one
lock for the whole program. solidcore now runs each call on a kernel of its own, taken from a pool,
and holds only the body a call works on. So work on different bodies runs side by side without
Curva's change: opening drawings, cutting plans and hidden lines on every core. Each call also
starts from a clean kernel, so an operation gives the same answer whatever ran before it. With the
copy gone, Curva carries less code of its own, and the 1145 upstream changes since `9342f32` come
with the move: fixes to fillets, chamfers, booleans and STEP import, and faster checks.

The owner weighed it first (30 November 2026) and agreed on three conditions: every test passes on
all three systems, the timings 0037 measured hold, and bodies saved before the move open after it
and the other way round. The pull request that makes the move shows all three.

**Rejected.**
- Moving the copy to `c6d5d7a` with Curva's patch: the patch no longer applies, and solidcore
  now does what it did.
- Staying on `9342f32`: every later move grows bigger and riskier, and the release check
  (decision 0019) would find the same gap each time.

**Revisit if** a solidcore change makes work on many bodies slower again, or a later revision
cannot read bodies Curva has saved.

**Why it is on hold (1 December 2026).** Every test passes and saved bodies open both ways, but
reading a body from solidcore's native text is 6 to 14 times slower at `c6d5d7a`. Bisecting
solidcore puts it at `bcb16a347` ("hold every kept UV trim to its edge by a proved bound on read",
upstream #19295): 824 bodies read in 1.6 s before it and 22.8 s after it. Measured against
`9342f32`, in three rounds each:

| Case | `9342f32` | `c6d5d7a` with this branch's changes |
|---|---|---|
| Opening the interior model (`.3dm`) | 0.96 s | 0.71 s |
| House plan (Make2D) | 70 ms | 83 ms |
| Large plan (Make2D) | 16.8–19.6 s | 17.8–21.6 s |
| Opening the interior model saved as a `.curva` file | 1.9 s | 14.2 s |

Curva works around it where bodies are only drawn or are replaced later: a file's solids on their
quick first reading, and Make2D's cut parts, are held as the engine built them (`Body::from_built_record`,
`Body::split_by_for_drawing`) rather than written out and read back. A saved `.curva` file holds
only native text, so it cannot avoid the reader, and opens 7.5 times slower. The move waits until
solidcore reads its own text as fast as before; the report to solidcore is drafted and waits for
the owner's agreement.
