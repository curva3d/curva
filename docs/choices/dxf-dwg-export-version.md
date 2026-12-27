# Choice: which DXF and DWG versions Curva exports

**For:** the owner, through the orchestrator · **Issue:** #1150 · **Spec:** #1312 (draft,
`docs/specs/dxf-dwg-versions.md`) · 21 December 2026

## The question

Every DXF or DWG file Curva saves today is an **AutoCAD 2000** file. Rhino 8 lets you pick the
version when you export. The spec in #1312 adds the same choice to Curva. Before anyone writes the
code, three things need your answer: the default version, whether to offer the very old R12 for
DXF, and whether the choice comes in a small window or only as a typed option.

## What it changes for you

- You can send a consultant a file their AutoCAD (or other CAD program) opens. A DWG version is
  tied to an AutoCAD release: an older AutoCAD cannot open a file saved in a newer version, so a
  newer default can lock out consultants on older software, and an older default can drop things
  newer versions keep.
- Exporting asks one more question (unless you tick "don't show again", as in Rhino).

## 1. The default version

| Option | What happens |
|---|---|
| **A. 2018 (as Rhino 8, to be confirmed)** | Same as Rhino, so files from Curva and Rhino look alike to consultants. Anyone on AutoCAD older than 2018 cannot open the file until they or you pick an older version. |
| **B. 2000 (today's)** | Opens almost everywhere. Nothing changes for files you already send. Differs from Rhino. |
| **C. 2013** | A middle point: opens in AutoCAD 2013 and later. Matches neither Rhino nor today. |

**Recommendation: A, but only once each version has passed Curva's round-trip tests** (the spec's
§4). Until then the default stays 2000. The version you pick is remembered per model, so one
change covers a project whose consultants use older software.

## 2. R12 for DXF

| Option | What happens |
|---|---|
| **A. Offer it** | Old CAM and laser-cutting software often wants R12. R12 cannot hold splines, hatches or several other kinds, so Curva converts them, and it must say which. More to build and test. |
| **B. Leave it out** | Less work. Anyone who needs R12 converts the file elsewhere. A gap against Rhino. |

**Recommendation: A**, because the rule is to match Rhino (decision 0023), and convert what R12
cannot hold the way Rhino does, measured first.

## 3. Window or typed option only

| Option | What happens |
|---|---|
| **A. A small window after the file name, plus a typed option for scripts** | As Rhino. One click more per export, unless you tick "don't show again". |
| **B. Typed option only** | No extra window; the choice is easy to miss. |

**Recommendation: A.**

## Not checked yet

- **Which versions Rhino 8 offers for DXF.** The spec says Rhino writes DXF as R12 and 2018 in one
  place and offers DXF in the same six versions as DWG plus R12 in another. The testing stream
  should read Rhino 8's DXF export options on screen before the spec is approved.
- **Rhino 8's default export version** is marked "to be confirmed on screen" in the spec.
- **The file library.** `main` uses acadrust 0.6.8 (the spec says 0.6.9). Its list of versions
  includes every one above (R12 and 2000 to 2018), but nobody has written a file in each version
  and opened it in Rhino or AutoCAD yet.
- **What R12 loses**, and how Rhino converts it, has not been measured.
