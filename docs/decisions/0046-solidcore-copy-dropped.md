# 0046: Curva uses solidcore as released again; the patched copy is gone

**Status:** Decided by the owner in chat · 15 December 2026, confirmed 20 December 2026
(relayed by the orchestrator, recorded on #1129). Merged in #1129 on 20 December 2026. Replaces
0037.

**What was decided.**
- Curva moves to solidcore commit `57878b9` and uses its `solidcore-ops` crate as released.
- The patched copy in `crates/curva-kernel/vendor/solidcore-ops` (decision 0037) is deleted, with
  the tests that came with it (about 229 test functions; the first question to the owner said 30,
  so he was asked again and agreed to the real number).
- One of Curva's own tests changed, with his yes: a capped cylinder's end caps now have 226
  triangles instead of 224 (`a_capped_extrusions_side_is_the_kernels_grid_in_quads`). Its 448 quads
  and its volume check are unchanged.

**Why.** 0037 said to drop the copy once solidcore could run calls side by side on its own.
solidcore now keeps a pool of kernels, which gives Curva's parallel work (opening a `.3dm`, cutting
plans, hidden lines) the same behaviour the patch gave. Keeping the copy would mean carrying custom
engine code for nothing.

**What changed for the user.**
- A wall edit took about 31 ms instead of 125 ms in one measurement (12 December, on an earlier
  form of the branch).
- Opening the large test file `solids.3dm` was 46% slower in one step (118.7 s to 172.9 s, #1146),
  with the total until the model shows about the same. #1146 tracks it in 0.1.9.
- The newer engine lays a spun line's or arc's surface along the axis whichever way it was drawn,
  which cost a cone turned into SubD one seam edge (14 creases instead of Rhino's 16). Curva now
  turns such a sweep round itself, so the cone matches Rhino again (#1129).

**Rejected.** Staying on `9342f32` with the copy: slower wall edits, and the custom code 0037
wanted gone.

**Revisit if** #1146 shows that opening large files got slower for real users, or solidcore's
kernel pool stops covering what the patch did. Moving the pin back is possible but would bring the
copy back too.
