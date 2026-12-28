# Spec: the Frame interface, and how it gets built

**Status:** The plan and the three choices in §6 are approved by the owner in chat · 22 December 2026
("approved and agreed with your three points. show me the visual mock up before going through with it").
The owner tried and refined it in a working test the same day ("i think this is good"). Every request and decision is
in [`ui-frame/decisions.md`](ui-frame/decisions.md). Building starts when the owner says so.
**Covers:** the look and arrangement of Curva's window, and the steps to get there from today's.
**Builds on:** `panel-system.md`, `ui-floating-panels.md`, `ui-unified-panels.md`, `ui-look-and-layout.md`,
`command-groups.md` and `layouts-and-views-panels.md`. Section 2 says what each keeps and loses.
**Pictures:** in `docs/specs/ui-frame/`, taken from the working test at 1280 × 800 after the owner's last change.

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

## 2. Earlier specs: kept, changed, replaced

| Spec | Kept | Changed | Replaced |
|---|---|---|---|
| `panel-system.md` | §1 pieces and panels, §2 titles as grips, §4 merging and pulling out, no overlaps | §4 the merge glow and §2 the active tab are neutral, not orange. §5 the grid is 14 points, not 24 | §3 edge tabs with the name written along the edge: a collapsed side is a strip of icons |
| `ui-floating-panels.md` | Panels floating over viewports that fill the window. F12 | Focus mode keeps the open-view tabs, the command line, the aids and the navigation buttons | The arrow tab at the top centre and the strips of hidden panels: one Show panels button |
| `ui-unified-panels.md` | §1 one system for every piece, §3 reordering tabs, §4 closing and restoring, §5 Settings | §2 the top bar also holds the tabs, and Commands joins it | §2 the specializations dial: a menu at the right of the top row. §6 the Display panel: a control beside the navigation buttons. §6 the name and version at the bottom right: the name in the top row, the version beside the unit |
| `ui-look-and-layout.md` | §1 two themes, Inter, glass or solid; §3 resizing and pointers; §6 suggestions; §7 units; §8 the grid's spacing | §1 colours. §2 the command bar is 560 wide and gaps are 14. §4 File is a menu. §11 rows are 26 points, corners as in §3 below | §1 the blur (27 December 2026), §12 deep black glass, and the accent on every chosen thing. Icon strokes lose their accent |
| `command-groups.md` | §2 which command is in which tab, §3 the folders | The bar shows a handful per group, with the rest behind the dots | Nothing |
| `layouts-and-views-panels.md` | All of it | Nothing | Nothing |

Two decisions change with this spec and get a new decision record, 0050: the accent on every active control
(decision 0016), and the deep black glass (owner, 23 November 2026).

## 3. The measurements

One table for the whole interface. In the code each number, colour and time is written once (§3a and step 0). Sizes are in points, at 100% interface size.

### Spacing and heights

| Thing | Size | Today |
|---|---|---|
| Window edge to panel | 14 | 24 |
| Panel to panel, and the snapping grid | 14 | 24 |
| Top row | 38 tall | |
| Command bar | 64 tall, 6 inside, 8 between groups | 92 |
| Command line | 102 tall with three past lines, 17 each, up to the command bar when dragged; 42 folded or with nothing run yet; 14 from the bottom | 128 |
| Aids, status pills | 42 tall, 14 from the bottom | 100 |
| Command line width | 560 in the middle on a window about 1510 wide or more; below that it gives way to the pills at its two ends, down to about 360 | 720 |
| Open-view tabs | 32 tall, 3 inside, 10 above the command line | |
| Controls: buttons, fields, chips, tabs, list rows with a value | 26 tall | 20 |
| Plain list rows | 24 tall | 20 |
| Inside a panel | 8 | 8 |
| Between fields | 4 | 4 |
| Side panel width | left 228, right 360. The inner edge drags: left 200 to 480, right 264 to 480; double-click resets | |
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
| Edge of a chip that is off, lines between rows | white at 8% | black at 6% |
| Command line edge, split divider | white at 22% | black at 14% |
| Text | `#f2f3f5` | `#1c1d21` |
| Quiet text | `#d6d8de` | `#575a64` |
| Field, button | white at 8% | black at 5% |
| Chosen: tab, row, menu item | white at 16% | black at 10% |
| Switched on: Ortho, Grid, Done | `#f2f3f5` with `#2f3138` text | `#1c1d21` with white text |
| Accent: selection and tool in use | `#e0782f` with `#1c1d21` text | the same |
| Agent connected | `#7ad389` | `#1b7733` |
| Warning | `#ffbeb4` | `#af3027` |
| Grid lines | white at 9% | black at 7% |

Rules that go with them:

- **Text has a contrast of at least 4.5** against what is behind it, at the worst place a panel can float.
  Dark quiet text over a field is the closest, at 4.97 with white paper behind the glass.
- **On a chosen row the words use the text colour,** never the quiet one, which would fall to 3.98 there.
- **Text on orange is dark** (5.53). White on orange is 3.04, so it is not used.
- **On and off never rest on colour alone:** on is filled, off is outlined.
- Increase contrast keeps its own set, checked against the same rule.

### Motion

The owner asked on 22 December 2026 to try the movements before building. They were tuned in a working page with
these same numbers, and are used as they are here.

| Name | Time | For |
|---|---|---|
| `quick` | 100 ms | Fills under the pointer, switches, anything closing |
| `fade` | 150 ms | Anything appearing. Today's `FADE_TIME` |
| `slide` | 200 ms | Anything changing place or size. Today's `SLIDE_TIME` |
| `change` | 250 ms | The model following a new value |
| `view` | 350 ms | The camera |

- **Curves:** `emath::easing::cubic_out` for all but the camera, which uses `cubic_in_out`. `quick` is linear.
- **What follows the pointer is never eased:** drawing, turning, panning, zooming, and dragging a panel, a divider,
  a detail or the command line's edge.
- **Nothing waits.** Clicks and keys act at once, on the final state, while things still move.
- **Anything can be sent elsewhere half way.** It goes on from where it is. It never jumps and never queues.
- **Only opacity, place and size change,** and a menu's scale. No bounce, no blur, no movement for its own sake.
- **Reduce motion** makes every row below immediate, as `ui_kit::fade` and `ui_kit::motion` already do.
- When nothing moves, nothing is drawn again.

| What moves | Time | Curve | How | Step |
|---|---|---|---|---|
| Buttons and rows under the pointer | quick | linear | The fill fades in and out. Nothing changes size. | 1 |
| A switch, a tick, a tool in use | quick | linear | The fill crossfades to its other colour. The tick fades. | 1 |
| A menu or a list opens | fade | ease out | Fades in and grows from 96% out of the corner nearest its button. | 2 |
| A menu, a list or a small window closes | quick | linear | Fades out where it is. | 2 |
| The next menu along the row | at once | - | Swaps at once, since people sweep across them. | 3 |
| The suggestions change while typing | at once | - | The list opens as a menu does. Its rows then change at once. | 5 |
| A tab is chosen | slide | ease out | The filled shape slides from the old tab to the new one and takes its width. | 3 |
| The command bar changes | slide | ease out | The bar takes its new width. Old buttons fade out in 100 ms, new ones fade in over 150. | 4 |
| The command bar opens to show every command | slide | ease out | A sheet unrolls from under the bar, or rolls back. | 4 |
| A description under the pointer | fade | ease out | Waits half a second, then fades in. The next one comes almost at once. | 4b |
| The specialization changes | fade | ease out | The tabs and the buttons crossfade. The model and the panels stay still. | 3 |
| Another view, Zoom extents or Home | view | ease in and out | The view turns, zooms and moves in one go, the shorter way round. The plan is cut on the way. | 6 |
| Side by side or four views | view | ease in and out | The view on screen shrinks into its half and the others slide in from the edge. | 6 |
| A sheet opens | view | ease in and out | The paper fades in and the view settles into its place on it. | 10 |
| A view opens or closes | slide | ease out | Its tab grows or shrinks, and the others move along. | 6 |
| A panel changes what it shows | fade | ease out | The new content fades in. The panel takes its new height over 200 ms. | 7 |
| Panels and bars find their places | slide | ease out | Every panel and bar moves straight to its new place and size. | 2 |
| A panel is picked up | at once | - | It follows the pointer at once. Its shadow deepens in 100 ms. | 2 |
| A place to drop | slide | ease out | The outline moves to the nearest place, and the panels there make room. | 2 |
| A side turns into icons | slide | ease out | The panels slide off their edge while the icons slide in. The bars use the room. | 8 |
| F12 hides and brings back the panels | slide | ease out | Each one leaves by its nearest edge, together. | 8 |
| Focus view | view | ease in and out | Panels and bars leave by their nearest edge in 200 ms while the view takes the window. | 8 |
| A folder opens | slide | ease out | The rows unroll and the arrow turns. | 2 |
| A line joins the command line | slide | ease out | The lines roll up by one. | 5 |
| The command line folds | slide | ease out | It takes its new height. The view tabs ride on top of it. | 5 |
| An object is selected | fade | ease out | The orange fades in. | 1 |
| Its dimensions appear | slide | ease out | Each line draws from its middle. The numbers fade in last. | §5 |
| A value changes the model | change | ease out | Everything that depends on it moves together, once. | §5 |
| Drawing, turning, panning, dragging | at once | - | Follows the pointer at once. Never eased. | all |
| Light or dark, or another display style | fade | ease out | Colours crossfade. | 1 |
| The assistant answers | fade | ease out | A message fades in and rises 6 points. | 3 |

**In egui 0.37.** `animate_value_with_time` goes on from the current value when its target changes, which is
the rule above, but it is always linear. `animate_bool_with_time_and_easing` has curves, only between 0 and 1.
So the kit needs one small helper, `ui_kit::glide(ctx, id, target, time, curve)`, that keeps the start value, the
target and the start time, and asks for another frame only until it arrives. A rectangle is four of them.
Opacity is `Ui::multiply_opacity`. A menu's scale is a transform of its layer, for the 150 ms only. The filled
shape behind a tab is painted before the words, at a glided rectangle.

**The camera** glides its angle the shorter way round, its height, the point it looks at, and its scale by ratio
(so zooming feels even). The plan's cut comes down from above the walls to 1.2 m during the same 350 ms. Turning,
panning or zooming during a flight stops the camera there and takes over, while the cut and the frames still
arrive. Zoom extents keeps the angle. Home does not.

**Tested:** the helper with a fixed clock: it arrives exactly, turns back from the middle without a jump, and is
immediate with Reduce motion. After any action, no frame is requested once the longest time has passed. With a
panel, a menu and the camera moving together, the interface stays within its 1 ms a frame (§7).

## 3a. One place for each thing

The owner asked on 22 December 2026 for a design that is "modular and easy to edit and adjust". The rule is that a change
of mind is one edit in one file.

| To change | Edit only |
|---|---|
| A colour, in any theme | `theme.rs` |
| A size, gap, corner, text size or least width | `ui_kit/sizes.rs` (new) |
| A time or a curve | `ui_kit/motion.rs` (new) |
| How a button, field, chip, row, menu or tab looks | its one drawing in `ui_kit/` |
| Which panels exist, their icon, name, side and width | the list of panels |
| What is on a bar, in what order, and what gives way first | the list for that bar |
| Which commands a group shows, and their descriptions | the command's own entry in `crates/curva-commands` |
| How the panels start | the Modeling workspace |
| An icon | its drawing in `icons/` |

**How it is today,** checked in the code at bfc696a. Most of this is already true:

- Every panel is built from `ui_kit`, and a test (`panel_code_uses_the_ui_kit`) fails the build if one paints by itself.
- Colours are one table in `theme.rs`, used by their role. Sizes of controls and text are named once, in `ui_kit/mod.rs`.
- A panel does not know where it is. The layout moves it, so no panel changes when another moves.

What is not, and step 0 puts right:

- **Sizes are in six files:** `ui_kit/mod.rs`, `layout.rs`, `layout/widths.rs`, `layout/drop.rs`, `top_bar.rs` and
  `main.rs`. The two times are in two of them.
- **A new panel** is written into eight places in three files (`layout.rs`, `panels/frames.rs`, `icons/panels.rs`).
- **The command bar's groups** are a second list that must stay in the same order as the list of tabs
  (`GROUP_STARTS` beside `COMMAND_TABS` in `top_bar.rs`).
- **The test has a gap.** It stops reading a file at the first test marker, so most of `command_line.rs` and the end of
  `main.rs` are not checked. Eight uses there would fail it.
- **Drawing in the 3D view** (handles, gumball, snaps) has its own colours. The same yellow is written three times in
  `grips.rs`.

## 4. The steps

Each step is one or more small pull requests, and leaves Curva whole. The most visible come first. Paths are
under `crates/curva-app/src/` unless they say otherwise.

**The picture check, for every step.** `curva --ui-pictures` already saves the window in named states.
Each step adds its state to `ui_pictures.rs`, in both themes, and the pull request shows it beside the
picture named here. They will not match dot for dot, since the working test is a web page. The owner judges
the look. The numbers in §3 are what the tests hold.

**Tests that change.** Steps 2 to 6 change numbers that existing layout tests hold (gaps, heights, the
standard arrangement). Each pull request lists them and says why. None is loosened: the new number is held as
tightly as the old one.

### Step 0: one place for each thing

Nothing changes on screen, so it can go first and be checked exactly.

- **0a, the test's gap.** It skips the test code only, and the eight uses it then finds move into the kit.
- **0b, sizes and times.** `ui_kit/sizes.rs` and `ui_kit/motion.rs` take every number of §3 that is now in the six files.
  An inner corner is worked out from the outer one and the gap, never written.
- **0c, a list of panels.** One entry for each: name, icon, standard side and width, how it scrolls, whether it closes
  without asking, and what draws it. A new panel is its own file and one entry.
- **0d, bars as lists.** The command bar, the top row and the bottom row each become a list of items with the order in
  which they give way. The two lists of commands become one.
- **0e, colours in the 3D view** move to `theme.rs`, by role.
- **Files:** `ui_kit/mod.rs`, `ui_kit/sizes.rs`, `ui_kit/motion.rs`, `layout.rs`, `layout/widths.rs`, `layout/drop.rs`,
  `panels/frames.rs`, `icons/panels.rs`, `top_bar.rs`, `command_line.rs`, `main.rs`, `theme.rs`, `grips.rs`.
- **Tested:** `curva --ui-pictures` gives the same pictures before and after. The check fails when a size or a time is
  written outside its file. Every panel is in the list once.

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
- This step adds `ui_kit::glide` (§3, Motion) and moves the panels with it. Each later step brings the movements
  its number names in the Motion table.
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
- Curva's version is at the bottom right, beside the unit (step 6b).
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
- The bar is two islands, the groups and Transform, each as wide as what it holds, between the side panels and level
  with them. In a window too narrow for that it lies across, with the panels under it.
- The tool in use is filled orange until its command ends.
- **The dots open the bar** (the owner, 22 December 2026: the bar "needs to expand better when a user wants to see
  all the commands"). A sheet unrolls under the bar, between the side panels, with every command of the tab under
  headings, each with its icon and full name. A small dot marks the ones already on the bar. Its search also finds
  commands of other tabs. It closes on Escape, on a click outside, or when a command starts; a pin keeps it open.
  Choosing another tab changes what it shows.
- **Pinning is dragging.** From the open sheet onto any group, Transform included, to add a command; along the bar
  to move it; off the bar to remove it. Right-click does the same without dragging. Reset bar brings the standard
  one back. There is no separate window for changing the bar.
- In a narrow window, groups move commands behind the dots first, then the names under the icons go.
- Until the other specializations have commands of their own, their tabs show what they have today.
- **Files:** `top_bar.rs` (`command_buttons_row`, `buttons_that_fit`, `GROUP_STARTS`),
  `crates/curva-commands/src/commands/` (each folder's list says which commands show first), `layout.rs`.
- **Tested:** every command of a tab is in the open sheet once, and dragging one on and off gives the same bar back. Transform's place is the same
  on every tab. The bar never overlaps a panel, from 1000 points wide up.
- **Picture:** `command-running.webp`, `customise-bar.webp`.

### Step 4b: descriptions under the pointer

- **Every button, switch, tab and icon has one:** its name, its shortcut if it has one, and one short plain line,
  such as "Slab: A floor from its outline".
- It appears after half a second, or almost at once when one was just showing. It sits under the button, or above
  it near the bottom, always inside the window. It goes on a press, a key, a scroll or when the pointer leaves, and
  never takes a click. It does not show on touch or while something is dragged.
- **Descriptions on hover** in Settings, General, turns them off.
- **One place for the words:** each command's line sits beside its name in `crates/curva-commands`, so the bar, the
  open sheet, search and the suggestions all show the same one.
- **Tested:** no command and no button is without a description, and none is longer than 60 characters.

### Step 5: the command line and the aids

- One row to type in: the command, what it asks, the options as buttons, then cancel and done.
- **The last three lines** show above it, in the same panel (the owner, 22 December 2026). A line is what ran
  and what it made: "Wall, 10000 long, Exterior 300". While a command runs, the answers given so far are lines
  too. The newest line is in the main text colour, the older ones in the quiet one, and errors stay red.
- Clicking a command's line runs it again.
- **As tall as you like** (the owner, 22 December 2026: "extend the command up as far as I want"). Its top edge drags
  until the open-view tabs meet the command bar. F2, Rhino's key for the command history, or a double-click on the
  edge goes between three lines and the full height. The wheel goes back through older lines. A tall one lies over the
  model, which keeps its place, and it narrows to stay between the side panels. Curva remembers the height.
- The arrow at its right folds it to the one row, and Curva remembers that. A new file starts as one row.
- The open-view tabs and the list of suggestions sit above the panel and move with its height. Zoom extents
  leaves the panel's height clear, so the model does not end up behind it.
- Notices and updates take a line there, as they do now.
- When the command line is under 430 wide, a running command's options show only in Properties, which is open then.
- Beside it, Ortho, Grid, Gumball, Planar and Snap. Snap opens the object snaps with their keys.
- **Nothing moves when a switch is pressed.** On and off use the same text weight and the same width; only the
  colours change. The same holds for every button and tab in the window.
- The status panel becomes a pill at the left: the level, the pointer's coordinates and the current layer. The unit
  and Curva's version are at the right (step 6b). The layer can be changed there, as now. When the left pill runs out of room,
  the level's and the layer's names shorten, never the numbers. The numbers keep a fixed width, so the pill
  does not grow and shrink as the pointer moves.
- **Files:** `command_line.rs`, `status_bar.rs`, `notices.rs`, `selection_filter.rs`, `layout.rs`.
- **Tested:** the existing typing and snapping checks pass unchanged. Three lines, one, none and many, and
  running a line again. The options of every command fit or
  scroll inside 560 points. Escape and Enter do what cancel and done do.
- **Picture:** `command-running.webp` and `main-dark.webp`, the bottom.

### Step 6: open views, display style and navigation

![A plan beside the 3D view](ui-frame/side-by-side.webp)

- **6a, the tabs.** The row is never wider than the command line under it (the owner, 22 December
  2026). When more are open, an arrow at each end goes to the previous or next view, round to the start again, and the
  row slides to keep the one in use in sight. The wheel slides it without changing the view, Ctrl+PageUp and
  Ctrl+PageDown do what the arrows do, and right-click closes one or all the others. The views and sheets that are open, each closable, with plus to open another. Today's
  tabs show the model and every layout (`sheets.rs`). The last one cannot be closed.
- **6b, display style, units and navigation** at the bottom right, in place of the Display panel. Two bars, the longer one at the
  bottom (the owner, 22 December 2026). In the corner, on the command line's row and 42 tall, the display style, the unit
  and the version. Above it, 38 tall and 64 from the bottom, four buttons named on hover: Orbit (drag to turn the view, for a trackpad or pen), Zoom extents (fit the whole model) and Home
  (back to the starting view), and Focus view (step 8). The display style goes from the
  long bar when each view shows its own. It is as wide as its longest name, so nothing moves when it changes.
- **The unit is a button** (the owner, 22 December 2026). It lists the units Curva has, millimetres, metres, feet and
  inches, with the file's one ticked. Choosing another asks what Settings asks today (`unit_question`): scale the model,
  keep the numbers, or cancel. The question also says what each choice does to a wall in the model. It is one undo step,
  and Settings shows the same unit. Every length then follows: dimensions, Properties, Styles, the coordinates and what is
  typed. A bare number is in the file's unit, and "1.8 m", "150cm" or "5'-3 1/2"" work in any file. Print widths and sizes
  on paper stay in millimetres. In feet, the layers of a style are in inches and a size is called Size 1, Size 2.
- **6c, side by side.** Two views with a divider to drag, each with its name, scale and style. Curva opens with one
  view, Perspective. The plus offers four views (Top, Perspective, Front, Right) as one tab, and two side by
  side.
- **6d, dividers in four views.** One each way, and the point where they cross moves both. Each view keeps at least
  15% of the width and 18% of the height, half way holds a little, and a double-click goes back to halves. The model
  follows the pointer at once and settles in its new frame in 350 ms.
- **Picture:** `side-by-side.webp`, `four-views.webp`, `units.webp`.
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
- **Style** is the first field, with **Edit style** beside it, which opens the Styles panel (step 7d) on that style.
- **While a command runs, Properties shows its settings.** They are the fields the finished object will have:
  for a wall, Style with its thickness, Top, Height, Alignment, Flip, Offset, Base offset and Layer, then
  Cancel and Done. A field shows its value alone ("3000", never "Height=3000"). Changing one changes the wall
  being drawn at once. If another tab was in front, such as Layers, it comes back when the command ends,
  unless the user changed tabs meanwhile. If the side is folded, Properties slides out beside the icons and
  goes back after. No separate window opens. The command line keeps the same options.
- **7b, memory:** "Made by", "Made from" and "Used by", once object memory exists (§5).
- **Files:** `panels/properties.rs`, `panels/opo_properties.rs`, `ui_kit/form.rs`, `ui_kit/panel_parts.rs`.
- **Tested:** every kind of object shows the fields it shows today. Changing a shared value changes every
  selected object in one undo step. Clicking a kind leaves only that kind selected.
- **Picture:** `several-objects.webp`, then `properties-memory.webp`.

### Step 7c: Layers

The panel keeps every option it has today; only its look changes. The first pictures drew a shorter list, and
that was a gap in the drawing, not a decision. The working test shows the whole panel.

- **Buttons, in today's order:** New layer, New sublayer, Delete; Change object layer, Copy objects to layer;
  Move up, Move down, Move up one parent; Filters, Tools. The two for objects are faint with nothing selected.
- **Search** under them, with `*` and `?` as now.
- **Columns** (the owner, 22 December 2026: options were still missing): Name, On, Lock, Colour, Material, Linetype,
  Print colour, Print width, Section style, New detail on. On a sheet, "Layout on" and "Detail on" come right after
  the name, and the sheet's and the detail's own colour, print colour and print width come last. These are Rhino 8's
  columns. Material, print colour, New detail on and the sheet's own values are new in Curva's layers, so the
  document gets them first; section style is already there and only lacks its column.
- **The table scrolls sideways** and the names stay in place, with a shade where more is hidden. This replaces today's
  rule that columns shrink to fit (`fit_columns`). Dividers size a column and a double-click fits it. Right-click on
  the header shows or hides columns. A click on a heading sorts up, then down, then back to the list's own order.
- **Several layers at once:** Shift and Ctrl pick more, and a change in one of them changes them all.
- **Layer states** in Tools: keep every layer's settings under a name, and restore, update or delete it.
- **A row:** the arrow for sublayers, the circle that makes it current, the name. A click picks the row, a
  double-click renames it. The layer of the selected object is softly lit. A layer that is off, or whose
  parent is off, is faint. The arrows on Linetype and Print width show under the pointer only.
- **Lists:** linetypes and print widths show a line drawn that way beside the name.
- **Right-click, filters and tools** keep their entries. Right-click adds New layer, Duplicate layer (with or without
  its objects), Rename, Change object layer, Copy objects to layer, One layer on, Match another layer, Section style,
  Expand and Collapse sublayers. Tools adds Layer states, Select all, Invert, One layer on and Columns. Filters adds
  Selected layers.
- **Dragging** a layer onto another makes it a sublayer, and onto the header takes it to the top level.
- Properties has a Layer field that opens the same list, and so does the layer at the bottom left.
- **Movement:** sublayers fold in 200 ms, and a layer that changes place glides there in 200 ms.
- **Files:** `panels/layers.rs`, `panels/layer_table.rs`, `panels/layer_tools.rs`.
- **Tested:** the existing layer checks pass unchanged. Every button, column and menu entry of today is still
  there. The names stay in sight at every scroll position.
- **Picture:** `layers.webp`.

### Step 7d: Styles

The look of the panel in `styles-panel.md` (#1420), whose rules and steps stand.

- A floating panel, 330 wide, opened beside Properties by "Edit style", by a kind's style command or from the
  View menu. It docks as a tab like any other and has a close button.
- From the top: the kind, with Add, Duplicate and Delete; the list with each style's thickness or number of
  sizes and how many objects use it; the chosen style.
- **With layers** (wall, slab, roof): the section to scale with each material's hatch, "Outside" and "Inside" at its
  ends ("Top" and "Bottom" lying flat), then a row for each layer: material, function, core, thickness.
  Clicking a layer in the section picks its row. Under them: add, remove, move out, move in, and how many
  objects follow the style.
- **With sizes** (door, window, column, beam): a row for each size with how many objects are on it. The foot
  says how many have their own size.
- A thickness is typed in place. The model takes the new thickness over 250 ms, in one undo step.
- Delete is faint while a style is in use, and says how many objects use it.
- **Files:** those of `styles-panel.md`, and `ui_kit` for the section drawing.
- **Picture:** `styles.webp`.

### Step 7e: Views and Layouts

**Views are how you look at the model. Layouts are the paper.** They start as two tabs side by side in one panel at
the left, and either can be pulled out into a panel of its own, as in the Documentation workspace. Everything else
follows `layouts-and-views-panels.md`; starting as tabs is the only difference, and is the coordinator's proposal.
"Layouts" is Rhino's word. Numbered sheets with their views listed under them are Revit's.

**Views** is one list. Viewpoints are not a tab of their own: they fold under the view they belong to, with their number
beside its name. This is the coordinator's proposal, drawn for the owner to judge.

- The search field, then a plus: save this view, save a viewpoint, new folder, new clone folder.
- A row: the kind's icon, the name, the scale, and the sheet it is on, or a ring when it is on none.
- **Clone folders** have their own icon and the number of levels. The window that makes one asks for a name, the
  set-up view and the levels, and says what it will make. Right-click changes the levels, opens the set-up
  view, or places each view on its own layout.
- **Layouts:** folders of sheets, each with its number, name and paper size, and the views on it folded under it with
  their scales. Clicking a sheet opens it; clicking a view under it opens the sheet with that detail chosen. The
  plus makes a layout or a folder. Right-click: Open, Rename, Duplicate, Duplicate with views, Print, Delete.
  Deleting a sheet never deletes its views.
- **Placing a view is dragging it** onto a layout's row, or onto the open sheet. Holding it over the Layouts tab
  turns to that list. On a row it takes the first free space, at the view's own scale, or the next smaller one that
  fits, and the command line says which.
- **A view can sit on several layouts,** as the owner answered on 26 November 2026 (`layouts-and-views-panels.md`):
  dropping one that is already on a sheet places it again and asks nothing, and its row lists every sheet it is on.
- **A chosen layout with no detail picked** shows its name, paper and folder in Properties.
- **Tested:** a view dropped on a row, on the tab and on the sheet lands where expected. The sheets beside a view's
  name are always the ones it is on.
- The data is #1402, #1424, #1426 and #1429.
- **Picture:** `layouts.webp`.

### Step 8: collapsing and hiding panels

![Collapsed panels](ui-frame/collapsed.webp)

- Double-clicking a title collapses that side to icons. An icon opens its panel, and closes it again. The
  bars move over to use the room. The arrow under the icons brings the side back, and points away from the window's
  edge, the way the panels will come (the owner, 22 December 2026).
- **An arrow at the right end of every title row** does the same (the owner, 22 December 2026). It points to the nearest
  edge of the window: left on the left side, right on the right side. On a floating panel it points to the side the
  panel is closer to, and the panel goes into that side as an icon with the others. On a panel opened from its icon it puts
  that panel back. On the assistant it closes it and brings the other panels back.
- F12 hides everything except the model, the open views, the command line and its aids, and the navigation
  buttons. Show panels, at the top right, or F12, brings the rest back as it was.
- **Focus view** (the owner, 22 December 2026: a view "where everything is hidden to look at the model in focus or quick
  presentation"). Shift+F12, the last navigation button, or View, Focus View. Curva fills the screen and only the model
  is left: no panels, bars, command line, grid or selection. A small bar at the bottom names the view, goes to the
  previous and next open view, changes the display style and leaves. It and the pointer fade after 2 seconds of
  stillness and return when the pointer moves. Page Up and Page Down go through the views, so a presenter's remote works.
  - **Commands work as when modelling** (the owner, 22 December 2026). Typing brings the command line up in place of the
    small bar, with the suggestions above it. It stays while a command runs, shows what was done for 2.6 seconds, and
    goes again. Enter and Space repeat the last command, F2 shows the history, F7 the grid, and clicking selects.
    A command already running carries on, going in and coming out. One that needs a panel, such as Styles, leaves the view.
  - **Escape is the usual Escape:** it closes a menu, clears what was typed, ends the command, clears the selection. It
    never leaves. With nothing to cancel, it shows the small bar.
  - Done in the small bar, Shift+F12 or F12 leaves. The grid comes back, and so does the selection if nothing was
    selected or changed meanwhile.
- **Files:** `layout.rs`, `layout/arrange.rs`, `panels/frames.rs`, `panels/title_row.rs`.
- **Tested:** Focus view and Done return the same window, selection and grid. A wall can be drawn, and undone, without
  leaving it, and Escape never leaves. The arrow collapses each side, and a floating panel to its nearest one. Collapsing and opening returns the same arrangement. F12 brings back only what was showing. The
  saved layout keeps a collapsed side.
- **Picture:** `collapsed.webp`, `focus.webp`, `focus-typing.webp`.

### Step 8b: small windows and larger text

- Under 1240 points wide, which is also what a larger interface size makes, the right side folds to icons by
  itself and comes back when there is room. A side the user folded stays folded.
- There, the command line is up to 400 wide, the pill at the left keeps the coordinates and the layer's colour (the names
  show on hover), the version shows when hovering the unit, Workspaces shows its icon only, and the
  file's name shortens. Everything else keeps its size. The least width is 1040.
- A side panel that would reach the command line stops above it.
- **Files:** `layout.rs`, `layout/arrange.rs`, `top_bar.rs`.
- **Tested:** at 1040, 1240 and 1440 wide and at 115% nothing overlaps, and the window's buttons are inside.

### Step 8c: Settings, Print and closing with changes

These keep what they do today (`settings.rs`, `shortcut_settings.rs`, `panels/print.rs`, `close_prompt.rs`) and take the
new look. Export and Import use the system's own file window, so there is nothing to draw.

- **Settings:** the five tabs down the left, General, Interface, Shortcuts, AI Assistant and About; rows in rounded
  groups, with segmented choices and switches. Interface size changes the window at once.
- **Print:** the sheets to tick at the left with colour and destination under them, the page at the right with its
  steps. The button says what it will do: "Save 2 sheets as PDF".
- **Closing with changes:** one question and three buttons, in the order of the system: Save, Don't save, Cancel on
  Windows; Don't Save apart at the left on a Mac; Cancel, Discard, Save on Linux.
- Escape closes each of them, and Enter presses the filled button.

### Step 9: workspaces and changing the bar

![Workspaces](ui-frame/workspaces.webp)
![Changing the bar](ui-frame/customise-bar.webp)

- **9a, workspaces.** Save the arrangement under a name, switch, rename, delete, and reset to the one it
  came with. A workspace holds the panels and the bar, not the specialization or anything in the model.
- **9b, changing the bar** is step 4's dragging. The result belongs to the workspace. Names can be hidden.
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
| Styles | `styles-panel.md`, draft in #1420 | The styles, their use and their edits, for step 7d |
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

New commands. Touch screens. The website. The icons' shapes, which keep today's drawings.
