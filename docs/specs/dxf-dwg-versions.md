# Spec: choosing the DXF and DWG version on export

**Status:** Draft for the owner's approval · 15 December 2026 (mesh stream, curva3d/curva#1150). No code until it is approved.
**Covers:** `Export` and `ExportSelected` to `.dxf` and `.dwg`. **Rule:** DXF and DWG must round-trip with Rhino
both ways (decision 0023), so a version Rhino offers and Curva lacks is a gap.

## 0. In short

Curva writes every DXF and DWG as AutoCAD 2000 (`AC1015`). Rhino 8 offers DWG 2000, 2004, 2007, 2010, 2013 and
2018, and writes DXF as R12 and 2018 (measured by the testing stream on 12 December 2026, `FileDwg.Write`; the
headers it saw were AC1015, AC1021, AC1027 and AC1032). Curva reads them all. This spec adds a **Version** choice to
the export, as Rhino has one.

## 1. What changes for the user

| | Today | After |
|---|---|---|
| Export to `.dwg` | Always 2000 | Version: 2000, 2004, 2007, 2010, 2013, 2018 |
| Export to `.dxf` | Always 2000 | The same six, and R12 (see §4) |
| Where | Nowhere | A small options window after the file name (§2), and on the command line (§3) |
| Remembered | | The last version chosen, per format, in the model's settings, as the other export options are |

## 2. The window

After the file name, a window **DWG options** or **DXF options**, like the import windows (`Panel::Format`): one
drop-down, **Version**, listing the versions with the AutoCAD release name Rhino shows ("AutoCAD 2018 Drawing"), OK
and Cancel (Cancel ends the command, as for the mesh settings). Rhino's tick "Always use these settings, do not show
this dialog again" is kept, with a way back in the export options. Scripts, agents and `-Export` never see the window.

## 3. On the command line

`-Export` and `-ExportSelected` take the option `Version=2013` (any of the six, as the year or as Rhino's code, `Acad2013`), typed
in one go as `Name=Value` (#871) or as name then value. Without it, the remembered version is used. A version the
format does not take (R12 for DWG) is said, with the list, and nothing is written.

## 4. How, and what to look out for

- The library already writes all nine file codes for both formats (acadrust 0.6.9, read and write); the work is
  passing the version to `CadDocument::with_version` in `curva-dxf` and checking what each version can hold.
- **Entities newer than the version.** Lineweights, hatches, splines, dimensions and layouts exist in each of the
  newer versions but not R12. For R12 (DXF) the library promotes the file to R13 or later; Curva will instead say
  that R12 holds no splines, hatches, blocks with attributes or lightweight polylines and write them as Rhino does
  (to be measured: Rhino's R12 file of the standard test scene, entity by entity).
- **Default: 2018**, as Rhino 8's own export defaults (approved by the owner on 22 December 2026, on the project
  decision card). This spec has no code, so no test here states the old default. The round-trip tests in this
  section are the gate for the code change: they must pass for each version before the default moves in the code.
- **Tests:** for each version, write one object of every kind Curva exports, check the header code, read the file
  back in Curva, and (testing stream, Rhino 8) read it in Rhino and compare; add the six versions to the existing
  round-trip checks.

## 5. For the owner to decide

1. **Default version:** decided 22 December 2026: **2018** (Rhino's), gated by the tests in §4.
2. **R12 for DXF:** offer it (Rhino does), or leave it out. *Recommended: offer it, as the rule is to match Rhino.*
3. **The window or the command line only:** *Recommended: the window, as Rhino, plus the option for scripts.*
