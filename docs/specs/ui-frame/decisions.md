# What was asked and decided for the Frame interface

**Date:** 22 December 2026, times in Singapore (UTC+8). **Goes with:** [`ui-frame.md`](../ui-frame.md).

Every request the owner made about the interface that day, what came of it, and where the plan holds it. Later rows win
over earlier ones. New decisions are added at the end, never by changing an old row.

| Time | The owner asked | What was decided | In the plan |
|---|---|---|---|
| 08:19 | Simpler, stoic, clean, minimal. Dark panels and the 3D view are too dark. Apple's guidelines | Mid-grey 3D view and grey panels, one accent used only for selection and the tool in use | §3, step 1 |
| 08:19 to 09:25 | SolidCraft and Archicad are simple and clean. Of three directions, B, "Frame", with commands in a more traditional order. Panels always movable, and arrangements saved as in InDesign | A traditional top row, movable panels, saved arrangements | §0, steps 3, 4 and 9 |
| 08:19 to 09:25 | The floating rounded feeling had gone | Everything floats, rounded, over a 3D view that fills the window | §3, step 2 |
| 09:25 | The command line at the bottom was lost. How will so many commands fit? How to change from freeform to architecture to urban? | The command line stays at the bottom. A few commands per group, the rest behind dots. A specialization menu at the right of the top row | Steps 3, 4 and 5 |
| 09:57 | What is the button named Modeling? What is the difference between views and viewpoints? Where are the snaps and aids? | The button became Workspaces. Viewpoints fold under their view. The aids sit beside the command line | Steps 5, 7e and 9 |
| 10:05 | Call it Workspaces. Show the file's name, its folder and the version, small | All three are in the window | Steps 3 and 6b |
| 10:08, 11:04 | The file's name, folder and version are in a poor place, and waste space | No title bar. Name over folder in the top row, version at the bottom right | Steps 3 and 6b |
| 10:11 | Rounded corners must be neat, the spacing is odd | An inner corner is the outer one minus the gap | §3, Corners |
| 10:13 | Object memory matters, and is not built yet | Made by, Made from and Used by, in Properties | Step 7b, §5 |
| 10:34 | A selected object shows its dimensions, and a click changes one, as in Revit | Agreed | §5 |
| 10:56 | "Approved and agreed with your three points" | The plan, and the three choices of §6 | §6 |
| 11:08 | The command line shows the last three lines | Agreed | Step 5 |
| 11:15 | How does the AI button work? | An icon beside Search, with a dot when an agent is connected | Step 3 |
| 11:16 | What are these view icons? | A turning cube, a frame and a house, each with a description | Steps 4b and 6b |
| 11:16 | The top left has the Curva logo, not a box | The bare mark, white in dark mode and black in light | Step 3 |
| 11:18 | Do Windows, Mac and Linux each follow their own standards? | Same panels everywhere. Menus, window buttons and key names follow the system | Step 3b |
| 11:23 | "This is good." Test the animations, polished and complete | A working test, and one table of movements | §3, Motion |
| 11:53 | The bar moves when Ortho is pressed | Nothing moves when a switch is pressed | Step 5 |
| 11:53 | Layers lacks options. Make the right side wider | Every option Curva has today. The right side is 360 wide and drags | §3, step 7c |
| 12:02 | "Dont build yet, lets refine it further" | No app code until the owner says so | Status |
| 12:29 | The bar must open to show every command. Dragging a command onto it to pin it is right: "customising Curva should be simply that easy" | The dots open the whole tab in place. Dragging pins, moves and removes | Step 4 |
| 12:29 | A short description when hovering any button, switch or icon | Agreed, on everything, with a switch in Settings | Step 4b |
| 12:29 | Should layouts sit beside Views? What is least confusing for Rhino and Revit users? | Two tabs side by side: views look at the model, layouts are the paper. A view is dragged onto a layout | Step 7e |
| 13:24 | A view where everything is hidden, for focus or a quick presentation | Focus view, Shift+F12 | Step 8 |
| 13:24 | Four views need dividers, as two views have | Two dividers, and their crossing moves both | Step 6d |
| 13:24 | Extend the command line up as far as wanted | It drags up to the command bar | Step 5 |
| 13:24 | The bar of open views should be only as wide as the command line, with arrows | Agreed | Step 6a |
| 13:24 | Layers still lacks options, and should scroll sideways | All of Rhino 8's columns, scrolling sideways with the names in place | Step 7c |
| 13:43 | An arrow on panels, facing the nearest edge of the window, that minimises them | Agreed, on every panel's title row | Step 8 |
| 13:43 | Press mm to change the file's units | Millimetres, metres, feet or inches, then scale the model or keep the numbers | Step 6b |
| 13:43 | Commands work in Focus view, and Escape is the usual Escape | Agreed. Done, F12 or Shift+F12 leaves | Step 8 |
| 14:02 | The arrow that opens a minimised side points away from the nearest edge | Agreed | Step 8 |
| 14:02 | The longer bar, with Shaded, mm and the version, at the bottom, and the four icons above it | Agreed. This settles the 13:43 request to swap the two | Step 6b |
| 14:20 | "I think this is good." Document everything, and keep the design modular, clean and easy to adjust | This list, §3a and step 0 | §3a, step 0 |
| 14:24 | "Approved, lets go with your recommendations" | Building starts with step 0, then a step at a time | Status |
| 18:59 | Away for some days: keep going as fast as possible, and the coordinator's decisions count as the owner's | Steps are built one on the other and sent in turn. Whatever differs from the accepted look is listed below | |

## Proposed by us, and seen by the owner in the working test

Not asked for in words, so they are the first to change if they feel wrong in use.

- A running command's settings show in Properties, not in a window of their own (step 7).
- Viewpoints fold under the view they belong to (step 7e, `layouts-and-views-panels.md`).
- The right side folds to icons by itself on a window under 1240 wide (step 8b).
- The arrow on a floating panel sends it to its nearest side, and that side turns into icons (step 8).
- On a window under about 1510 wide the command line gets shorter, so the bars at its two ends keep their size (§3).
- In feet, the layers of a style are shown in inches (step 6b).

## Changed since the working test

What was built differently from the pictures, and why. Added to as each step is sent.

| Step | In the working test or the plan | In Curva | Why |
|---|---|---|---|
| 1 | The light mode's live green and red, and the dark mode's red | A little stronger: `#1b7733`, `#af3027` and `#ffbeb4` | Words in them reach a contrast of 4.5 |
| 7c | A material column in Layers | No column yet | Layers have no material of their own in Curva yet |
| 7c | A print colour beside each layer's colour | Drawn faintly while it follows the layer's colour | It shows at a glance which layers print in another colour |
| 7c | Column widths kept from before | They go back to the standard widths once | The columns are new, so the old widths no longer fit them |
| 7e | One view on one layout, asking to duplicate or move | A view can sit on several layouts | The owner's own answer of 26 November 2026, which the plan had wrong |
| 8 | A small tab hanging from the edge opens a side that is folded away | No tab: the arrow in its icons, or the icon of a panel | One way to do it, and nothing over the 3D view |
| 8 | Opening a panel while everything is hidden with F12 | The other panels come back with it | Otherwise the panel asked for would stand alone, with no sign of the rest |
| 8 | Focus view hides all but the model | The dividers between views stay, without the views' names, and the pointer keeps its signs while a command runs | Views can still be resized, and a command still shows what it waits for |
| 8b | No least size named | The window is at least 1040 wide and 640 high | Below that the bars and panels overlap |
| 9 | Documentation: Layers, Properties and Layouts | Layers and Properties share one panel as tabs, and the panel at the left turns to Layouts | The right side keeps room for long lists |
| 9 | Presentation | Without side panels | The picture is what matters there |
| 8c | Closing asks how many changes to save | It asks without the number | Curva counts undo steps, which is not what a person would count |
| 8c | Settings in the new look | Also keeps the slider for any other text size, and the grid's colours | Settings the app already has are not taken away |
| 10 | A Sheet tab on a sheet | In Freeform it takes the place of Polygon | The row has no room for one more |
| 11 | Recent files by name | Each also shows its folder's name | Two files are often called the same |
| 4 | Architecture groups: Walls and openings, Floors and roofs, Structure, Going up, Styles | Walls and openings, Floors and roofs, Levels and stairs so far; Structure and Styles come with their first command. Views also has Sections and the sheets | A group with nothing in it says nothing, and Levels alone is not going up |
| 4 | The specialization is chosen again at each start | It is kept with the settings | An architect picks it once |
| 12 | Light mode: solids as in dark mode | Pale grey with dark edges; they were almost black | A house in light mode has to look like a drawing, not a shadow |
| 13 | An arrow and a cross on every panel | The command bar has none: a right-click on an empty part hides or closes it | Its two islands are as narrow as what they hold, as in the pictures |
| 13 | The bar moves commands behind the dots, then drops the names | The names stay while each group has two commands to show | Three groups with names fit between the panels of a 1280 wide window |
| 14 | `New` with a list of file templates (coordinator, 27 December) | `File`, `New` and Ctrl+N start at once with the default file template of Settings; `File`, `New from Template…` and the typed `New` show the list | One key press for the usual start, and the list for the rest |
| 14 | A template without objects | Its layouts keep all that is drawn on them, title block too | An office's sheet is a large part of its template |

## The drawing is followed to the letter

On 27 December 2026 the owner saw that parts of the older look had stayed: "Make sure you follow the mock up. The
colours the shapes the effects etc. I don't want leftover design decisions from before the mock up. For example the glass
white edge effects." Everything was then measured against the last working test (version 33), light and dark, and
corrected. Its numbers are held by `ui_kit/mockup.rs`: a colour, height, corner or shadow that moves away from the drawing
fails that test.

- **Panels** have no edge and no blur. Their ground is nearly solid and lets a little of the model through.
  The command line alone has a fine line round it.
- **Shadows** fade as in the drawing, with nothing drawn under the panel itself (`ui_kit/soft_shadow.rs`).
- **Panels end under what they hold.** A list longer than the window scrolls.
- **Icons** of the bars and panels are the drawing's own, moved so that each sits in the middle of its button.
- **Menus and lists** are all one kind of row, 28 high, with a tick before what is chosen, never a filled row.
- **Settings and Print** stand in the middle as dialogs. Settings has a cross; other dialogs have their buttons.
- **Search** is a button that opens a list with its own field, and starts with a few commands.
- **Properties** comes before Layers at the right.
- **Solids** have the drawing's greys: three sides, three shades, in light and dark.

Where the drawing and Curva still differ:

| In the drawing | In Curva | Why |
|---|---|---|
| Three warning and "live" colours a little lighter | As in the row for step 1 above | Words in them reach a contrast of 4.5 |
| Numbers in Properties without their unit | With the unit | The rows also hold degrees, percentages and metres |
| Print sends to PDF or Printer | Also one PDF for each sheet, all or none of the sheets, and a DXF or DWG file | Options Curva already has are not taken away |
| No groups in the sheet of all commands | The lines between groups stay | The owner's own request of 23 November 2026 |
| A bar with the window's own buttons | The system's title bar | It waits for the checks on the PC (step 3b) |

## The menu of an object

Drawn in version 33 of the working test and approved by the owner on 27 December 2026 ("Build it as drawn").

- Holding the right button still for 0.35 seconds opens it. So do the middle button's click and Shift+F10.
  A quick right click is still Enter, and a right drag still moves the view.
- With the button still held, sliding onto an item and letting go chooses it. The arrow keys and Enter work too.
- Over an object it is that object's menu, or the selection's when the object is part of it. Over nothing it is the
  view's: the last command, Select all, what is hidden or locked, Zoom extents and Focus view.
- It does not open while a command runs, or on a layout.
- The keys beside its items are new and can be changed in Settings: Ctrl+H hides, Ctrl+Alt+H shows, Ctrl+L locks,
  Ctrl+Alt+L unlocks, Ctrl+E zooms to extents and F3 brings Properties to the front.

| In the drawing | In Curva | Why |
|---|---|---|
| Edit wall style, Edit door style, Edit window style, Edit slab style, Cut an opening | Each shows once Curva has its command | An item that does nothing is worse than none |
