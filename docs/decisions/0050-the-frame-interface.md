# 0050: The Frame interface

**Status:** Decided by the owner in chat · 22 December 2026. Replaces the accent row of 0016 and the deep black glass of
23 November 2026. Everything else in 0016 stands.

**What was decided.** Curva's window takes the "Frame" design: rounded panels floating over a 3D view that fills the
window, a traditional top row, a short command bar that opens to show every command, and the command line at the bottom.

- Dark mode is mid-grey, not black.
- Orange is only for what is selected and the tool in use. Other switched-on controls are filled in the text colour.
- Panels always move, and arrangements are saved as Workspaces.
- Each size, colour, time and list is written in one place, so a change of mind is one edit.

The full design is `docs/specs/ui-frame.md`. Each request and what came of it is in `docs/specs/ui-frame/decisions.md`.

**Why.** The owner wanted a simpler, calmer and cleaner interface, found the dark panels and the 3D view too dark, and wanted
commands where people coming from Rhino, Revit and Archicad expect them.

**What was rejected.** The two other directions of the first mock-ups. Full-width docked strips, which lost the floating, rounded
feeling. A title bar of its own for the file's name and version, which wasted space.

**Revisit if** the built interface feels different from the working test, or people cannot find commands behind the dots.
