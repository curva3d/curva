# Spec: VisualARQ's documentation commands in Curva

**Status:** Draft by the display stream · 20 December 2026, for the owner's direction of that day: every
VisualARQ 3D BIM command and workflow in Curva, with its options, fast. The "all VisualARQ commands"
stream owns the full inventory; this covers the documentation and display side only.
**Source:** the VisualARQ help pages for Documentation Tools (help.visualarq.com/documentation-tools/),
read on 20 December 2026.

## 1. Rule: nothing new in the document model

A VisualARQ documentation object is an ordinary Curva object that carries its settings as **user text**
under `.curva.va.<kind>.<field>`, and is drawn by what Curva already has: curves, annotations, hatches,
layout details with clipping planes (`Detail`, `DetailLook`), the plan's vector page and Make2D.

- It round-trips through `.3dm` and `.curva` as user text, with no new file format (decision 0023).
- A plan, section or elevation on a sheet is drawn by the same code as on screen and in the PDF
  (`live-plans.md`), so it cannot disagree with the model.
- Names are plain, as for Wall and Door (no `va` prefix, no aliases).

## 2. Commands, in the order they are built

| VisualARQ | Curva command | What it makes | Options (from the help) |
|---|---|---|---|
| `vaSection` | `SectionLine` | A polyline on layer *Sections* with a viewer side, a depth and a reference text | Style, Reference, jogs (more than two points), Reverse, Depth |
| `vaSectionView` | `SectionView` | A sheet detail looking along a section line, cut at it, to its depth | Style, picks the line, then the sheet position |
| `vaPlanView` | `PlanView` | A sheet detail looking down at a level's cut plane | Plan type (Floor, Ceiling), Level, boundary (rectangle or `FromCurve`) |
| `vaSections` | `Sections` panel | Lists the section lines: new, delete, toggle the dynamic section, align the view, set the section to a viewport or detail | |
| `vaTag` | `Tag` | A label whose text is a field of the object it tags (name, description, tag, a parameter) | Style, `Point` (one by one), several objects at once |
| `vaSpace` | `Space` | A hatch and a label (name, area, perimeter) in a room | From a point, `FromCurve`, `FromSurface`; Area type (Usable, Built); Style |
| `vaGuide` | `Guide` | A labelled reference line | `Label`, `FromCurves`; labels count 1, 2, 3, A, B, C |
| `vaOpeningElevation` | `OpeningElevation` | The 2D elevation of each selected door or window, tagged | Picks openings (filters), start and end point |
| `vaTables` / `vaTable` | `Table` | A table of objects of one type, linked to the model | Style, Dynamic, Include or Exclude objects, Export (CSV) |
| `vaAnnotation` | `Annotation` | A 2D symbol or text on a drawing | Style |

Levels (`vaLevels`) exist already (`levels.md`).

## 3. How a section is kept

A section line stores its points, `.curva.va.section.reference`, `.depth` (mm) and `.viewer` (side, as
+1 or -1). `SectionView` reads them and makes a detail on a sheet: its `DetailLook.direction` is
square to the line towards the viewer's opposite side, a clipping plane stands on the line (and one
at the depth, flipped), and the section's reference names the detail. Moving the section line and
running `Update` re-points the detail; making that automatic is a later step.

## 4. Display styles

VisualARQ's section styles and view styles are Curva's own view styles (`views-and-styles.md`):
line weights, cut fills and hatches per material. Nothing separate is built.

## 5. Order of pull requests

1. `SectionLine`. 2. `SectionView`. 3. `PlanView`. 4. `Tag`. 5. `Space`. 6. `Table`. 7. `Guide`.
8. `OpeningElevation`. 9. `Annotation`. 10. The `Sections` panel. One pull request per command, each
with tests that fail without it and a `--ui-checks` run where it draws.
