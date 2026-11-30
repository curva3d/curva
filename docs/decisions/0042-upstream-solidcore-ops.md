# 0042: back to solidcore's own solidcore-ops

**Status:** Decided by the owner in chat · 30 November 2026. Replaces 0037.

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
