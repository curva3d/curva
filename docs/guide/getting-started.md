# Getting started

## The window

Curva opens on a 3D view of the model. The **command line** is at the bottom: type a command name and press Return. The panels, such as **Layouts** and **Properties**, open from the tabs at the top.

> [Picture: the Curva window with the command line at the bottom, the 3D view in the middle, and the Layouts and Properties panels labelled.]

## Moving around

- **Zoom**: use the mouse wheel, or type **Zoom**.
- **Pan**: type **Pan** and move the view.
- **Views**: type **Top**, **Front**, **Right** or **Perspective** to look from that side.
- **Undo and redo**: type **Undo** or **Redo**, or use the keys your settings choose.

## Units

The model has one unit. Set it in the **Settings** panel, under **Units**: **Millimetres** or **Metres** (the panel also offers feet and inches). Lengths you type are read in the model's unit.

## The command line

Type a command and press Return. The command then asks for what it needs, one line at a time: a point, a number or an option. Each prompt says what it wants. Press Return with nothing typed to accept a default or finish a command that has a list of picks. Press Escape to stop a command.

Points can be clicked or typed as coordinates, such as `3000,0` for 3 m along X in a millimeter model, or as a distance from the last point.

## Snaps

Snaps make a point land on an end, a middle, an intersection or a corner you already have. The drawing aids sit at the bottom right of the window, as Rhino's status bar does. Click the **Snap** button there to choose which snap kinds are on: End, Mid, Cen, Int, Perp, Tan and the others in the list. Project and Near are there too. Ortho, Grid and Gumball are next to it.

Type **Save** to save to the file you opened, or **SaveAs** to choose a new name. Curva saves a model as a `.curva` file. An unsaved change is marked in the title bar, and Curva asks before it closes without saving.

Curva keeps an autosaved copy of the model while you work. If Curva did not close normally, the next start asks whether to **Restore** the autosaved model or **Discard** it. A restored model is not saved until you save it.
