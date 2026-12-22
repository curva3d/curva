# Spec: the Frame interface, and how it gets built

**Status:** The plan and the three choices in §6 are approved by the owner in chat · 22 December 2026
("approved and agreed with your three points. show me the visual mock up before going through with it").
Building waits for the owner's yes to the final pictures, which are the ones here.
**Covers:** the look and arrangement of Curva's window, and the steps to get there from today's.
**Builds on:** `panel-system.md`, `ui-floating-panels.md`, `ui-unified-panels.md`, `ui-look-and-layout.md`,
`command-groups.md` and `layouts-and-views-panels.md`. Section 2 says what each keeps and loses.
**Pictures:** in `docs/specs/ui-frame/`, one per step, drawn at 1280 × 800.

## 0. In short

![The main window, dark](ui-frame/main-dark.webp)

| What you will notice | Today |
|---|---|
| A mid-grey 3D view and grey panels in dark mode | A near-black view and black glass |
| One top row: File, Edit, View, Help, then the tabs of the specialization | A top bar, and a separate Commands panel under it |
| A short command bar with names under the icons, and Move, Copy, Rotate, Scale and Trim always in the same place | Rows of up to 40 icons that change with the tab |
| A command line at the bottom, one row with the last three lines above it, with Ortho, Grid, Gumball, Planar and Snap beside it | A command panel 128 points tall, and a status panel beside it |
| Tabs for the views and sheets you have open | Tabs for the model and each layout |
| Orange only for what is selected and the tool in use | Orange for every active control, and in the icons |
| Named workspaces, and a command bar you can change | One arrangement, remembered |

## 1. What does not change

Every command, its name, options and keys. The layout model (`layout.rs`): pieces, panels, docking, merging
and pulling out. The UI kit rule that no code outside `ui_kit` paints, enforced by
`panel_code_uses_the_ui_kit`. The glass or solid choice, Increase contrast, Reduce motion and interface size.
The one shared blur and its speed limit.

## 2. Earlier specs: kept, changed, replaced

| Spec | Kept | Changed | Replaced |
|---|---|---|---|
| `panel-system.md` | §1 pieces and panels, §2 titles as grips, §4 merging and pulling out, no overlaps | §4 the merge glow and §2 the active tab are neutral, not orange. §5 the grid is 14 points, not 24 | §3 edge tabs with the name written along the edge: a collapsed side is a strip of icons |
| `ui-floating-panels.md` | Panels floating over viewports that fill the window. F12 | Focus mode keeps the open-view tabs, the command line, the aids and the navigation buttons | The arrow tab at the top centre and the strips of hidden panels: one Show panels button |
| `ui-unified-panels.md` | §1 one system for every piece, §3 reordering tabs, §4 closing and restoring, §5 Settings | §2 the top bar also holds the tabs, and Commands joins it | §2 the specializations dial: a menu at the right of the top row. §6 the Display panel: a control beside the navigation buttons. §6 the name and version at the bottom right: the name in the top row, the version under the unit |
| `ui-look-and-layout.md` | §1 two themes, Inter, glass or solid, the blur; §3 resizing and pointers; §6 suggestions; §7 units; §8 the grid's spacing | §1 colours. §2 the command bar is 560 wide and gaps are 14. §4 File is a menu. §11 rows are 26 points, corners as in §3 below | §12 deep black glass, and the accent on every chosen thing. Icon strokes lose their accent |
| `command-groups.md` | §2 which command is in which tab, §3 the folders | The bar shows a handful per group, with the rest behind the dots | Nothing |
| `layouts-and-views-panels.md` | All of it | Nothing | Nothing |

Two decisions change with this spec and get a new decision record: the accent on every active control
(decision 0016), and the deep black glass (owner, 23 November 2026).

## 3. The measurements

One table for the whole interface. They live in `ui_kit/mod.rs`, `layout.rs` and `theme.rs`, and nowhere
else. Sizes are in points, at 100% interface size.

### Spacing and heights

| Thing | Size | Today |
|---|---|---|
| Window edge to panel | 14 | 24 |
| Panel to panel, and the snapping grid | 14 | 24 |
| Top row | 38 tall | |
| Command bar | 64 tall, 6 inside, 8 between groups | 92 |
| Command line | 102 tall with three past lines, 17 each; 42 folded or with nothing run yet; 14 from the bottom | 128 |
| Aids, status pills | 42 tall, 14 from the bottom | 100 |
| Command line width | 560 | 720 |
| Open-view tabs | 32 tall, 3 inside, 10 above the command line | |
| Controls: buttons, fields, chips, tabs, list rows with a value | 26 tall | 20 |
| Plain list rows | 24 tall | 20 |
| Inside a panel | 8 | 8 |
| Between fields | 4 | 4 |
| Side panel width | 208, or 264 for Properties with fields, and Layers | |
| Collapsed strip | 44 wide, 32 buttons, 6 inside | |

There is no title bar: the top row starts 14 below the window's top and carries the file's name and the window's
own buttons (step 3). The pictures show the Windows buttons.

### Corners

The rule: **an inner corner's radius is the outer radius minus the gap between them.** Anything that touches
a rounded end follows it.

| Thing | Radius |
|---|---|
| Panels | 18 |
| Fields and rows inside a panel (8 in from its edge) | 10 |
| Command bar and collapsed strip | 22 |
| Selected tool, and strip buttons (6 in) | 16 |
| Menus | 16, their rows 10 (6 in) |
| Top row, command line, pills, open-view tabs, chips | half their height |

### Text

| Use | Size | Weight |
|---|---|---|
| Body, menus, fields | 13 | 400, titles 600 |
| Rows in lists | 12 | 400 |
| Section labels, the folder under the file's name, the version | 11 | 600 for labels |
| Names under command icons | 11 | 400, 600 when the tool is in use |

Body text keeps its approved size (`ui-look-and-layout.md` §12). The pictures use these sizes.

### Colours

| Role | Dark | Light |
|---|---|---|
| 3D view, top to bottom | `#5f626c` to `#454750` | `#ffffff` to `#e4e7ec` |
| Glass panel | `#3c3e46` at 94% | `#ffffff` at 90% |
| Solid panel, menus, command line | `#43454d` | `#ffffff` |
| Panel edge | white at 8% | black at 6% |
| Command line edge, split divider | white at 22% | black at 14% |
| Text | `#f2f3f5` | `#1c1d21` |
| Quiet text | `#d6d8de` | `#575a64` |
| Field, button | white at 8% | black at 5% |
| Chosen: tab, row, menu item | white at 16% | black at 10% |
| Switched on: Ortho, Grid, Done | `#f2f3f5` with `#2f3138` text | `#1c1d21` with white text |
| Accent: selection and tool in use | `#e0782f` with `#1c1d21` text | the same |
| Agent connected | `#7ad389` | `#1f8a3b` |
| Warning | `#ffb8ae` | `#c2352b` |
| Grid lines | white at 9% | black at 7% |

Rules that go with them:

- **Text has a contrast of at least 4.5** against what is behind it, at the worst place a panel can float.
  Dark quiet text over a field is the closest, at 4.97 with white paper behind the glass.
- **On a chosen row the words use the text colour,** never the quiet one, which would fall to 3.98 there.
- **Text on orange is dark** (5.53). White on orange is 3.04, so it is not used.
- **On and off never rest on colour alone:** on is filled, off is outlined.
- Increase contrast keeps its own set, checked against the same rule.

## 4. The steps

Each step is one or more small pull requests, and leaves Curva whole. The most visible come first. Paths are
under `crates/curva-app/src/` unless they say otherwise.

**The picture check, for every step.** `curva --ui-pictures` already saves the window in named states.
Each step adds its state to `ui_pictures.rs`, in both themes, and the pull request shows it beside the
picture named here. They will not match dot for dot, since the pictures were drawn by hand. The owner judges
the look. The numbers in §3 are what the tests hold.

**Tests that change.** Steps 2 to 6 change numbers that existing layout tests hold (gaps, heights, the
standard arrangement). Each pull request lists them and says why. None is loosened: the new number is held as
tightly as the old one.

### Step 1: colours

![Light](ui-frame/main-light.webp)

- **1a, the greys.** The new values in both themes, glass and solid. Files: `theme.rs`,
  `ui_kit/colours.rs`. The grid and the background behind the model are in
  `crates/curva-viewport/src/palette.rs`, which the display stream owns, so that half goes to it as an issue.
- **1b, orange only for selection and the tool in use.** `chosen_shape` becomes neutral, switched-on chips
  are filled with the text colour, and text on orange is dark. Files: `ui_kit/shapes.rs`, `controls.rs`,
  `colours.rs`, `glow.rs`.
- **1c, icons in the text colour.** The painters in `icons/` lose their accent strokes.
- **Tested:** a new test calculates the contrast of every text and background pair of §3 in all four
  themes, over the lightest and darkest things a panel can float on. Another lists the few places allowed to
  use the accent. The icon tests stay.
- **Picture:** `main-dark.webp`, `main-light.webp`.

### Step 2: floating panels, spacing and corners

- The 14-point gap, 26-point controls, the corner rule and the neutral tabs, on every panel at once.
- **Files:** `ui_kit/mod.rs`, `ui_kit/panel_parts.rs`, `ui_kit/controls.rs`, `layout.rs` (`GAP`),
  `layout/arrange.rs`, `panels/title_row.rs`.
- **Tested:** panels keep 14 points from each other and from the window's edges, at several window sizes.
  A test holds each inner radius to its outer radius minus the gap. A saved layout from 0.2.0 still opens,
  with every piece in a panel.
- **Picture:** `main-dark.webp`, the side panels.

### Step 3: the top row

- The mark is the bare Curva logo, 25 tall: `docs/design/brand/curva-mark-dark.svg` (white) in dark mode,
  `curva-mark-light.svg` (black) in light mode. No tile or background behind it.
- One row: the mark, File, Edit, View, Help, the specialization's tabs, Search, the specialization menu
  and Workspaces (which offers only Reset until step 9).
- The specialization menu lists all five of decision 0041. Urban is still missing from the app.
- **The system's title bar goes** (the owner, 22 December 2026: the strip "seems to waste quite a bit of space").
  The file's name, with a dot before it when there are unsaved changes, sits between the tabs and Search, with
  the short folder path under it. Hovering shows the full path; clicking offers Copy path and Open folder.
- The window's own buttons sit in the row, as each system has them (step 3b). Dragging an empty part of the row or
  the file's name moves the window, and a double-click does what the system does with a title bar. With the panels
  hidden, the buttons stay: in the Show panels pill on Windows and Linux, at the top left on a Mac.
- Curva's version is at the bottom right, under the unit.
- When the row is too narrow, things give way in this order: Search becomes an icon, the folder path goes,
  Workspaces becomes an icon, the last tabs fold behind dots. The name shortens last. On a wide window
  Search is a field; the pictures, 1280 wide, show the icon.
- **To check first on Windows:** without the system's bar, resizing from every edge, dragging to a screen edge to
  snap, and the snap choices over the maximise button. If one cannot be kept, tell the owner before going on.
- The AI Assistant's icon sits beside Search, with a dot when an agent is connected. It opens the assistant as
  a panel like any other (`assistant_panel.rs`), and a request that needs approval still appears by itself.
- Search runs the command it finds and shows its key. It uses the command line's matching.
- **Files:** `top_bar.rs`, `menus.rs`, `main.rs` (`native_options`), `command_line.rs` (sharing the
  matching), `layout.rs`.
- **Tested:** the tabs hold every command once, as now. The name and folder for a new, a saved, a changed and a
  deeply nested file. The order in which things give way. Search and the command line give the same list. At 1000 points wide nothing overlaps.
- **Picture:** `main-dark.webp`, the top row, and `assistant.webp`.

### Step 3b: Windows, Mac and Linux

![Curva on a Mac](ui-frame/mac.webp)

The panels, commands, icons and colours are the same on all three. What belongs to the system follows it.

| | Windows | Mac | Linux |
|---|---|---|---|
| Window buttons | Minimise, maximise, close at the right | The system's own three, at the left. The mark follows them | The ones the desktop's setting asks for, on the side it asks for (GTK's `gtk-decoration-layout`); all three at the right if it says nothing |
| File, Edit, View, Help | In the row | In the menu bar at the top of the screen: Curva, File, Edit, View, Window, Help | In the row |
| Settings, About, Quit | Edit, Help and File | The Curva menu | Edit, Help and File |
| Shortcuts shown | Ctrl+S, Ctrl+Shift+S | ⌘S, ⇧⌘S | Ctrl+S, Ctrl+Shift+S |
| Search, 1280 wide | An icon | A field, in the menus' place | An icon |
| Snapping and tiling | Edges, and the choices over maximise | Full screen from the green button | The desktop's own |

- **Today:** Curva draws File, Edit, View and Help in its window on all three. The menus write "Ctrl" on a Mac
  too (`menus.rs`), although the keys themselves already answer to Command.
- **Mac menus:** egui has no system menu bar, so this needs a library: `muda` (from the Tauri project, MIT or
  Apache). One list of commands makes both the row's menus and the Mac's, so they cannot differ. Items that
  cannot run are greyed, not hidden, as Apple asks.
- **Mac window:** the system's title bar is made transparent over the row (`ViewportBuilder`:
  `with_fullsize_content_view`, `with_titlebar_shown(false)`), so its buttons are the real ones.
- **Windows:** the maximise button must answer `HTMAXBUTTON` for the snap choices to show over it.
- **Files:** `main.rs` (`native_options`), `menus.rs`, `top_bar.rs`, `shortcut_settings.rs`, `Cargo.toml`.
- **Tested:** both menus come from one list and hold the same commands. Shortcut text for each system. The
  row's order of giving way, with the buttons at either side. By hand on a real Windows PC, Mac, and a GNOME
  and a KDE desktop: move, resize, snap, full screen, close with unsaved changes.
- **Picture:** `mac.webp`, `linux.webp`.

### Step 4: the command bar

![A command in progress](ui-frame/command-running.webp)

- Groups with their names, a handful of commands each, and the dots for the rest of the group. Transform
  (Move, Copy, Rotate, Scale, Trim) sits at the right and does not change with the tab.
- The tool in use is filled orange until its command ends.
- In a narrow window, groups move commands behind the dots first, then the names under the icons go.
- Until the other specializations have commands of their own, their tabs show what they have today.
- **Files:** `top_bar.rs` (`command_buttons_row`, `buttons_that_fit`, `GROUP_STARTS`),
  `crates/curva-commands/src/commands/` (each folder's list says which commands show first), `layout.rs`.
- **Tested:** every command of a tab is on the bar or behind the dots, once. Transform's place is the same
  on every tab. The bar never overlaps a panel, from 1000 points wide up.
- **Picture:** `command-running.webp`.

### Step 5: the command line and the aids

- One row to type in: the command, what it asks, the options as buttons, then cancel and done.
- **The last three lines** show above it, in the same panel (the owner, 22 December 2026). A line is what ran
  and what it made: "Wall, 10000 long, Exterior 300". While a command runs, the answers given so far are lines
  too. The newest line is in the main text colour, the older ones in the quiet one, and errors stay red.
- Clicking a command's line runs it again. Dragging the panel's top edge shows more lines, as a taller bar does
  now. The arrow at its right folds it to the one row, and Curva remembers that. A new file starts as one row.
- The open-view tabs and the list of suggestions sit above the panel and move with its height. Zoom extents
  leaves the panel's height clear, so the model does not end up behind it.
- Notices and updates take a line there, as they do now.
- Beside it, Ortho, Grid, Gumball, Planar and Snap. Snap opens the object snaps with their keys.
- The status panel becomes two pills: the level, the pointer's coordinates and the current layer at the
  left, the unit with Curva's version under it at the right. The layer can be changed there, as now. When the left pill runs out of room,
  the level's and the layer's names shorten, never the numbers.
- **Files:** `command_line.rs`, `status_bar.rs`, `notices.rs`, `selection_filter.rs`, `layout.rs`.
- **Tested:** the existing typing and snapping checks pass unchanged. Three lines, one, none and many, and
  running a line again. The options of every command fit or
  scroll inside 560 points. Escape and Enter do what cancel and done do.
- **Picture:** `command-running.webp` and `main-dark.webp`, the bottom.

### Step 6: open views, display style and navigation

![A plan beside the 3D view](ui-frame/side-by-side.webp)

- **6a, the tabs.** The views and sheets that are open, each closable, with plus to open another. Today's
  tabs show the model and every layout (`sheets.rs`). The last one cannot be closed.
- **6b, display style and navigation** at the bottom right, in place of the Display panel. Three buttons, named on
  hover: Orbit (drag to turn the view, for a trackpad or pen), Zoom extents (fit the whole model) and Home
  (back to the starting view).
- **6c, side by side.** Two views with a divider to drag, each with its name, scale and style. Curva opens with one
  view, Perspective. The plus offers four views (Top, Perspective, Front, Right) as one tab, and two side by
  side.
- 6a uses saved views once they exist (`layouts-and-views-panels.md` step 1, being built in #1402). Until
  then it lists the standard views and the layouts.
- **Files:** `sheets.rs`, `viewports.rs` (`pane_rects`), `pane_drawing.rs`, `panels/view_picker.rs`,
  `settings.rs` (`display_piece`).
- **Tested:** opening, closing and reopening keeps each view's camera and style. A selection shows in both
  halves. Dragging the divider keeps a usable minimum on both sides. The existing viewport tests pass.
- **Picture:** `side-by-side.webp`, `four-views.webp`.

### Step 7: Properties

![Object memory in Properties](ui-frame/properties-memory.webp)

- **7a, the frame of the panel:** a title, fields, sections and two buttons at the foot. With nothing
  selected it shows the view's own settings. With several objects it counts them by kind and shows shared
  values, with "Varies" for the rest.
- **7b, memory:** "Made by", "Made from" and "Used by", once object memory exists (§5).
- **Files:** `panels/properties.rs`, `panels/opo_properties.rs`, `ui_kit/form.rs`, `ui_kit/panel_parts.rs`.
- **Tested:** every kind of object shows the fields it shows today. Changing a shared value changes every
  selected object in one undo step. Clicking a kind leaves only that kind selected.
- **Picture:** `several-objects.webp`, then `properties-memory.webp`.

### Step 8: collapsing and hiding panels

![Collapsed panels](ui-frame/collapsed.webp)

- Double-clicking a title collapses that side to icons. An icon opens its panel, and closes it again. The
  bars move over to use the room.
- F12 hides everything except the model, the open views, the command line and its aids, and the navigation
  buttons. Show panels, at the top right, or F12, brings the rest back as it was.
- **Files:** `layout.rs`, `layout/arrange.rs`, `panels/frames.rs`, `panels/title_row.rs`.
- **Tested:** collapsing and opening returns the same arrangement. F12 brings back only what was showing. The
  saved layout keeps a collapsed side.
- **Picture:** `collapsed.webp`.

### Step 9: workspaces and changing the bar

![Workspaces](ui-frame/workspaces.webp)
![Changing the bar](ui-frame/customise-bar.webp)

- **9a, workspaces.** Save the arrangement under a name, switch, rename, delete, and reset to the one it
  came with. A workspace holds the panels and the bar, not the specialization or anything in the model.
- **9b, changing the bar.** Drag commands on and off, for the tab's groups and for Transform. Names can be
  hidden. The result belongs to the workspace.
- **Files:** `layout.rs` and a new `workspaces.rs` (saved beside today's layout file), `top_bar.rs`,
  `menus.rs`.
- **Tested:** a workspace saves and reads back the same. Today's single layout file becomes the first
  workspace. A saved bar naming a command that no longer exists opens without it. Reset gives the standard
  bar.
- **Picture:** `workspaces.webp`, `customise-bar.webp`.

### Step 10: the sheet tab

![A sheet](ui-frame/sheet.webp)

- With a sheet open, a Sheet tab replaces the specialization's own tab, with Detail, Title block, Text,
  Dimension and Leader. The Views panel highlights the view that the selected detail shows.
- **Files:** `top_bar.rs`, `sheets.rs`. The highlight waits for the Views panel.
- **Tested:** opening a sheet shows the tab and leaving it returns the tab that was open. Every button names
  a real command.
- **Picture:** `sheet.webp`.

### Step 11: the empty file

![An empty file](ui-frame/empty-file.webp)

- One card on a new model: Add ground floor, Import, Open, and the recent files. It leaves with the first
  object and never takes a click meant for the model beside it.
- Curva keeps no list of recent files today, so this adds one, beside the settings. It stays on the
  computer.
- **Files:** a new `start_card.rs`, `file_dialogs.rs`, `theme.rs` (`Settings`), `notices.rs`.
- **Tested:** the card shows only on an empty, unsaved model. A file that has moved leaves the list when
  clicked, with a message. Drawing anything closes the card, and undoing back to empty does not bring it
  back.
- **Picture:** `empty-file.webp`.

## 5. Built elsewhere

These are not planned again here. This spec gives them their place and look.

| Piece | Where | What this spec needs from it |
|---|---|---|
| Command settings panel, and dimensions you click and type into | The on-screen editing work (#1382, #1391, #1396) | It uses the fields of step 7 and the colours of step 1 |
| Grabbing details on a sheet | The layouts work, under `layouts-and-views-panels.md` | Handles in the accent, as in `sheet.webp` |
| Saved views and the Views panel | `layouts-and-views-panels.md` steps 1 and 5 (#1402, #1156) | Step 6a and the highlight in step 10 |
| Object memory | `object-memory.md`, draft in #1395 | The maker, inputs and users of an object, for step 7b |

Two things to settle with #1395, since the mockups and that draft differ. The mockups say "Make plain" where
the draft says **Bake**, and this spec takes Bake. When an input is deleted, the mockups offer "Restore it"
or "Pick another", while the draft drops the link.

## 6. The owner's choices (22 December 2026)

1. **The AI Assistant and the agent connection** are one icon beside Search, with a dot when an agent is
   connected (step 3).
2. **Curva opens with one view** instead of four, with four on the plus beside the tabs (step 6).
3. **The pointer's coordinates and the current layer** are at the bottom left, next to the level (step 5).

## 7. How the whole is checked

- The interface checks in `ui_checks/` pass after every step.
- Orbiting with every panel shown stays within 1 ms a frame of solid panels, measured by the display stream
  after steps 1 and 6.
- At 100% and 200% interface size, and from 1000 points wide, no text is cut and no bar overlaps another.
- **The owner's check:** each step by hand, against its picture.

## 8. Not in this spec

New commands. Touch screens. The website. The icons' shapes, which keep today's drawings. Merging the Views
and Viewpoints tabs into one list, which was suggested and not decided, so the approved two tabs stay.
