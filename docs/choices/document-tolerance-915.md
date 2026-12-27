# Choice: should geometry follow the document's tolerance, as in Rhino? (#915)

**For:** the owner, through the orchestrator · **Issue:** #915 (audit F-05, Backlog, features)
· **Source:** the audit report (pull request #910), the issue's text and the mesh stream's comment
of 13 December · 21 December 2026

## The question

A tolerance is how close two points must be to count as one. Rhino keeps one per document, and
Curva has one too, set by the unit (`Unit::tolerance` in `curva-document`: 0.01 for millimetres,
0.001 for metres and inches, 0.0001 for feet). But almost all of Curva's geometry code ignores it
and uses fixed numbers written for millimetres (the audit counted about 1,500). A model in metres
stores metres, so joining, closing and matching are 10 to 1,000 times looser or tighter depending
on the unit. The issue asks one thing of you: **should Curva follow Rhino's per-unit tolerances
exactly?**

## What it changes for you

The same drawing behaves differently in millimetres and in metres. The mesh stream measured an
example on 13 December: two triangles 10 m across, one corner 0.9 mm off their plane, merge into
one face in a metres document (tolerance 1 mm) and stay two faces in a millimetres document
(tolerance 0.01 mm). Joins, closed curves and IFC export all depend on this, as do Rhino round trips:
a `.3dm` file says one tolerance while its geometry was made to another.

## Options

| Option | What happens |
|---|---|
| **A. Follow Rhino: every operation uses the document's tolerance, set per unit as Rhino's templates do** | Curva behaves like Rhino in every unit, and `.3dm` files tell the truth. Large work for features (a short spec first, then the kernel's operations take the tolerance), and some existing tests will change because numbers move. Those test changes would come to you. |
| **B. Same as A, but Curva keeps one fixed real-world tolerance in every unit (for example 0.01 mm)** | The same drawing behaves the same in any unit, but differently from Rhino, and a metres model would be held to a hundredth of a millimetre, which Rhino does not do. |
| **C. Leave the fixed numbers** | No work. Units keep behaving differently, and `.3dm` files keep claiming a tolerance the geometry did not use. |

## Recommendation

**A.** You work in Rhino and expect its behaviour; it is the only option that makes files agree
with themselves. It is large, so it would go in as a spec for your approval first, then step by
step.

## Not checked yet

- Whether Curva's table matches Rhino's own templates: the code says it does, but the mesh stream
  notes that Rhino's millimetre case has not been measured.
- How many existing tests would change under A: not counted.
- Whether this joins a release is the same question as on
  [audit-findings-912-to-914.md](audit-findings-912-to-914.md) and
  [backlog-into-next-release.md](backlog-into-next-release.md).
