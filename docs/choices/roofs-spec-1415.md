# Choice: the roofs spec

**For:** the owner, through the orchestrator · **Spec:** #1415 (`docs/specs/roofs.md`), which
replaces the first draft #1361 · 23 December 2026

## The question

The spec makes `Roof` work like VisualARQ's: shed, gable or hip, drawn by its corners or from a
closed curve, with a slope, an edge cut, an alignment and a style. It builds every roof from OPO's
`roof-pitched` object. That object covers rectangles (at any angle) and a hip over an L with equal
arms, with holes; other shapes wait on OPO (library issue #136). Four points need your answer, and
the spec needs your approval.

The spec's own first line says "approved by the coordinator". That was a project thread's
coordinator, not you: the spec is **not** approved until you say so. Roof steps 1 to 3 and a roof
style (#1417, #1423, #1427, #1437) and IFC roofs (#1439) are already drafted on it, unbuilt.

## 1. Shapes OPO cannot make yet

Any outline with straight edges other than a rectangle or an even L, a different slope on each
side, level or square edge cuts, a flat top on a hip, and curved edges.

| Option | What happens |
|---|---|
| **A. Refuse them with a clear message until OPO has them (the spec)** | `Roof` says, for example, "a slope for each side is not supported yet". Every roof made is a real OPO roof, so it exports to IFC and opens in other OPO tools. You cannot model an odd-shaped roof as a roof yet. |
| **B. Build them in Curva meanwhile** | You get every shape now. Those roofs are Curva's own geometry, not OPO objects, so they would not export as smart roofs and would need redoing when OPO catches up. Against the rule that smart objects come from OPO. |
| **C. Wait with roofs altogether until OPO #136 lands** | Nothing half-done. No roofs at all for an unknown time. |

**Recommendation: A.** Rectangles and L-hips cover most houses, and the message stops anyone
thinking the command is broken.

## 2. Starting values

VisualARQ 3.2 starts a roof as a **hip** with a slope of **32.66°**, edges cut plumb, the outline
at the top of the roof. The first draft (#1361) said 30°.

| Option | What happens |
|---|---|
| **A. VisualARQ's values, 32.66° (the spec)** | A roof drawn in Curva and in VisualARQ comes out the same. An odd-looking number. |
| **B. Same, but 30°** | A round number you can remember. Differs from VisualARQ. |
| **C. Same, but 35°** | Closer to many pitched roofs in Europe. Differs from VisualARQ. |

**Recommendation: A**, to match VisualARQ, as every other roof setting does. For walls you chose
3 m over VisualARQ's 2.7 m; if you would rather have a round slope here too, B.

## 3. Roofs in floor plans

The spec says a plan shows a roof's eaves outline, ridge, hips and valleys. VisualARQ instead cuts
the roof at the plan's cut height: what is above the cut does not show, and a roof wholly below it
shows its edges.

| Option | What happens |
|---|---|
| **A. As VisualARQ: cut at the plan height** | A ground-floor plan does not show the roof above it; a roof plan (a level above the roof) shows all its lines. Consistent with walls and slabs. |
| **B. Always draw the roof's lines (the spec)** | Every plan under the roof shows its outline and ridge, which clutters floor plans. |
| **C. As A, plus the eaves above drawn dashed** | The usual architect's convention for overhangs. More to build: a dashed "above the cut" line that walls and slabs do not have yet. |

**Recommendation: A now, C later** as a plan setting, and the spec corrected to say A.

## 4. Where a roof style's layers come from

| Option | What happens |
|---|---|
| **A. The roof style picks a slab style, which gives the layers (as VisualARQ)** | One build-up shared by slabs and roofs; changing the slab style changes the roofs that use it. Familiar to VisualARQ users. |
| **B. The roof style holds its own layers (the spec, and draft #1437)** | Roofs and slabs are set up separately; a slab change never touches a roof. Simpler, and already drafted. |

**Recommendation: B.** It is what is drafted, the shared Styles panel treats every kind the same
way, and a slab change unexpectedly reshaping roofs is the kind of surprise VisualARQ showed in
the tests (a roof lost two slopes when its slab style changed).

## 5. Approving the spec

**Recommendation: approve #1415 with your answers to 1 to 4, and close #1361**, which it replaces.

## Not checked yet

- **Whether OPO #136 has moved.** Not read for this page (this worker can read only the Curva
  repository).
- **The starting values** are from `docs/commands/visualarq-tests/behaviour/14-roofs.md` (tried in
  VisualARQ 3.2 on 15 December). How VisualARQ draws a roof in plan is marked "to confirm" there.
- Nothing on this page was built or run; the roof drafts are marked "not built locally".
