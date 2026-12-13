# 0045: The plan checks pass, so plans and sheets stay on Bevy

**Status:** Decided by the owner in chat · 7 December 2026 ("Agree with everything", relayed by the orchestrator, with the test results from #235). Confirms 0029 and closes the checks 0029 left open. Vello is still not adopted.

**What was decided.**
- Bevy draws every view on screen, plans, sections, elevations and sheets included, as 0029 says. Nothing changes in what is drawn or how. This note records that the four checks 0029 listed as still to do have passed.
- Printing and PDF stay Curva's own vector writer (`curva-pdf`).

**Why.** 0029 was decided on one plan and four things were still open: dashes, text on sheets, a very large sheet, and machines without a graphics card. The tests of #235 answered each:

| Check | Result (RTX 3060, A3 at 150 dpi; 8 samples per pixel) |
|---|---|
| Dashes and text | No pixel off by more than a quarter of the colour range, at 1× or 4×; 0.10% at 1× and 0.15% at 4× off by more than a sixteenth. Dashes are cut the way a PDF cuts them. |
| A very large sheet | 8.2 million triangles (the test page, 50 times over): redraw 5.5 ms median, 7.0 ms at the 99th percentile; graphics memory 866 MB. |
| No graphics card | Windows' software graphics draw the same picture, with the same accuracy. Redraw takes 340 to 370 ms, too slow to pan; first picture 4 to 5 s. |

The test compares against the PDF rasterised by hayro. hayro draws with a software renderer, so the comparison is not fully independent; it is the same check as #235's first test.

**What was rejected.** Vello beside Bevy for plans: two engines, with lines and hatches written twice, and no accuracy gain found in the test. Dropping plans from the screen: not needed, the test passed.

**Known limits, to watch.** Turning a sheet's marks into triangles takes about 0.2 s per million triangles, so a large sheet is turned once and kept rather than rebuilt on each change. Machines without a graphics card can show plans but cannot pan them comfortably; that is true of every 3D view too.

**Revisit if** a real sheet, in a real project, differs from the PDF by more than the tests showed, or if plans on weak machines are too slow to use. Then 0029's "Vello can come back" applies.
