# 0049: Behaviour changes the owner agreed on 14 December 2026

**Status:** Decided by the owner in chat · 14 December 2026, relayed by the orchestrator
(`status/orchestrator.md`, "The owner's answers of 14 December"). Walls are in 0048.

He answered two questions. To "Do you approve changing Curva's existing tests for these wall,
shortcut, save, DXF/DWG and `Make2D` changes?" he wrote "agreed". To three recommendations he wrote
"i dont know do what you recomend", so the recommendation stands as his decision.

**What was decided, and where it stands on `main` (21 December 2026).**

| Change | Done? |
|---|---|
| **Shortcuts can be changed** in Settings > Shortcuts, with Reset, Export and Import | Yes, in 0.1.9 (#1145, #1255) |
| **New and Open ask to save** unsaved changes first | Yes, in 0.1.9 (its notes list close, New and Open) |
| **DXF and DWG: solids go out as meshes**, and a block's description is kept | Yes, in 0.1.9 |
| **`Make2D` keeps a polyline in one piece** | Yes, in 0.1.9 |
| **Offset puts new curves on the current layer** by default, as Rhino does. The one existing test about it chooses the original's layer itself | **Not yet.** `Offset`'s `OutputLayer` option exists, but its default is still the original's layer. The work is on branch `514-output-layer` (features) |
| serde updated to 1.0.230 (#1229), after 1.0.229 was withdrawn by its authors | Yes |
| A public issue for walls of different heights meeting at a corner (#1228) | Yes, filed and since closed |

**Why.** Each change makes Curva behave as Rhino 8 does, or keeps work from being lost (asking to
save, keeping solids and block descriptions in DXF and DWG). Changing tests for them is allowed
because the tests described the old behaviour, not because they were failing.

**What was rejected.** Keeping the old behaviour and its tests.

**Note.** Closing the window asks too: `crates/curva-app/src/close_prompt.rs` is on `main`. #1097,
an older pull request for the same thing, is still open; whether to replace or close it is the
orchestrator's question, not this note's.

**Revisit if** Rhino 8 is measured doing any of these differently; then follow Rhino and write a new
note.
