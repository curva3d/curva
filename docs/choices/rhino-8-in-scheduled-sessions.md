# Choice: Rhino 8 for the sessions that run on a schedule

**For:** the owner, through the orchestrator · **Source:** `status/orchestrator.md`, 21 December
2026, item 4; the 14 December question on using the mouse in Rhino 8 · 21 December 2026

## The question

Curva's rule is to behave like Rhino, so the mesh and testing streams measure commands in real
Rhino 8 before they write or check them. Their scheduled (overnight) sessions have no Rhino tools,
so some work stops: #733, re-measuring #1297, and the options of `OffsetMesh` (#847), whose prompts
have to be read on screen. Some checks, such as VisualARQ's IFC import, also open a window that
needs someone at the PC.

## What it changes for you

How closely these commands match Rhino, and how soon. Without Rhino measurements, a stream either
waits or works from Rhino's help pages, which is less exact.

## Options

| Option | What happens | Cost or risk |
|---|---|---|
| **A. Interactive sessions while you are at the PC** | Rhino work runs when you can see it, and anything that needs a mouse or a dialog can be done. | The Rhino issues wait for days when you are away. |
| **B. Give the scheduled sessions the Rhino tools** | Measurements run overnight. | A Rhino left alone can stop at a dialog (recovery, licence, a file prompt) and hold up the night; direction 21 already forbids answering recovery dialogs. It could also open while your own Rhino is open. Mouse-only steps still need you. |
| **C. Measure only from Rhino's help pages until you are at the PC** | Work continues. | Results are marked as unmeasured and may be wrong. |

## Recommendation

**A**, with C for work that can carry on meanwhile, clearly marked as unmeasured. Try B later on
one stream only, if A leaves too much waiting.

## Not checked yet

- Whether Rhino 8 can run without anyone signed in at the PC, and whether its licence allows
  that; not checked for this page.
