# Slabs and shared settings

From VisualARQ's public help, read on 20 December 2026. Some facts come from the tests in VisualARQ 3.2 made on 15 December 2026, as the parity files say. Those are marked "(tried)". Points marked **(to confirm)** are not settled by the help or by the tests. Ask the owner, or try them in VisualARQ, before you rely on them.

Each heading names the parity lines it answers. The line numbers are in `docs/parity/07-slabs.md`, `08-common.md`, and `00-toolbar-and-menu.md`.

## What this file leaves out

- Everything that waits on OPO: curved slab boundaries, sloped slabs and the three edge cuts, and the cut between core and normal layers. Those lines have "waits on OPO" in the parity files, and they are not here.
- Lines that `22` to `42` already answer. The parity lines are listed below, so nobody writes them twice.
- Lines about the Rhino Properties panel as a whole, for example its Material and Texture pages. Those stay "unsure" in `08`.

### Slab lines that `22` to `42` already answer (leave them)

| Parity line (`07-slabs.md`) | Answered in |
|---|---|
| 111, 112 Isocurves; plan visibility | `39`, "Isocurves and plan visibility, per object"; `31` |
| 129 Own parameters | `32`; `39`, "Parameters tab" |
| 130 IFC tag | `33` |
| 131 Section style of one object | `31`, "The section style" and "One object" |
| 144 Preview of the style in the window | `39`, "Style window, shared by all objects" (Picture) |
| 145 New style from a Grasshopper definition | `42` |
| 150, 151 Style attributes and parameters | `31`; `39` |
| 159 Attributes of each layer, with a hatch | `31`, "Layers of parts" and "Drawings" |
| 167 Rhino control points, one or several | `25`, "Control points of several objects" |
| 213 to 215 Solids, split, interferences | `22` |
| 216 Select all slabs of one style | `41`, "Select same style" |
| 222, 228, 238 No line between layers cut the same way | `27` (rule and table) |
| 248 A hatch for each layer | `31` |

### Shared lines that `22` to `42` already answer (leave them)

These are in `00-toolbar-and-menu.md` and `08-common.md`. Each has a row in its own parity file. Pointers:

- Flip, extend, split, fillet, solids, interferences: `22`, `23`, `38`.
- Select commands, the selection rows and "Same kind": `41`.
- Update: `24`. Clashes: `40`. Export to DWG and IFC: `33`. Document parameters: `32`.
- Profile from curve and the Profile Manager: `39`.
- Opening array and opening elevation: `38`, `20`.
- Roof, furniture, element and annotation styles: `39`, `21`, `24`.
- Long right-click, keys and clicks, control points of several objects: `25`, `39`.
- Menu of a viewport title, and section line jogs: `38`, `37`.
- Language, level marks, scale symbol, Help, About, templates, styles carried between files: `41`.

## Object Properties dialog (`ObjectProperties`)

Answers: `08-common.md` lines 48 to 51 (the window, the list, the preview, the tabs); `00-toolbar-and-menu.md` line 172 and the menu row "Properties" (line 237), which say the command opens Rhino's panel. In Curva Lite both open Rhino's Properties panel today. This dialog is a second, separate window, and it is not built yet.

- **Command:** `ObjectProperties`. VisualARQ's command is `vaProperties`. Menu: VisualARQ > Properties > Object Properties. It has a button on the Tools toolbar, left click. Shortcut: select an object, then double-click. **(to confirm)** whether a double click opens this dialog or the panel in Curva Lite. The help gives the shortcut for VisualARQ only.
- **Starting point:** select a VisualARQ object, then run the command. The dialog opens with the selection in its list. If nothing is selected, the command first asks for objects on the command line, as tried in VisualARQ 3.2, and the dialog opens after they are picked.
- **Purpose:** it edits the properties of the selected objects, whatever their style. It does not depend on the style of each object.

### Layout

The dialog has three areas:

1. **Top left: the list.** It shows the objects that were selected when the command started.
2. **Bottom left: the preview.** It shows the chosen object.
3. **Right: the tabs.** They hold the values of the chosen object. The tabs change with the kind of object.

A toolbar at the top of the dialog has two display options for the preview:

- **Show or hide the preview.** Default: shown **(to confirm)**. When hidden, the preview is not worked out.
- **Plan or Perspective.** The view of the preview. Default: **(to confirm)**.

### The preview

- It draws the chosen object only. Nothing else in the model is drawn in it.
- Right mouse button drag: turns the view.
- Ctrl and right mouse button drag: zooms in and out.
- Shift and right mouse button drag: moves the view across the screen, up, down, left or right.
- The preview does not change the model. Only the tabs change it.

### Editing

1. Select an object in the list.
2. Change its values in the tabs on the right.

- **One at a time:** the help says to select an object in the list and then edit it. Editing several objects in one step from this dialog is **(to confirm)**. The Properties panel does it, for objects of one kind (`08`, "The properties panel").
- **Undo:** the help does not say. By our rule (`AGENTS.md`), a change that touches the model undoes in one step **(to confirm)**.
- **Refusal:** the help gives no wording. A value that cannot be used changes nothing, and one message says why. This matches the panel (`08`, "Wrong values change nothing and say why") **(to confirm the wording)**.
- **Several objects:** each object in the list is its own. A change applies to the object chosen in the list. If the list holds more than one kind, the tabs follow the chosen kind.

### Tabs, by kind of object

The help lists these tabs. "All" means every kind has the tab.

| Tab | Who has it | What it holds |
|---|---|---|
| Style | All | The style of the object. Choosing another style changes the object. |
| Location | All | Position values (see below). |
| Geometry | Walls, curtain walls, columns, stairs | Width and height (walls, curtain walls, columns); the sizes of the object (stairs). |
| Profile | Beams, columns, doors, windows, openings | The sizes of the profile of the object. |
| Intersections | Walls | Cleanup Radius and Maximum Extension. |
| Opening | Doors and windows | Opening percentage (how far a leaf is open, in the plan and 3D views). |
| Steps | Stairs | Tread and Riser values, and the number of steps. |
| Mark | Sections | The reference text of the section mark. |

**Location values, by kind:**

- Walls, curtain walls, railings and stairs: Alignment, left, center or right.
- Columns and beams: Alignment, which sets the insertion point in the section of the profile. Insert mark (columns only). Offset in X and Y from the insertion point.
- Doors, windows and openings: Alignment, interior, center or exterior, measured from the wall. Elevation, measured from the wall.

**Starting values:** the help gives none for any tab. Use the starting value of the same setting in the panel and in the insert dialog. Mark any value you cannot confirm as **(to confirm)**.

### Parity with the panel

The same values appear in Rhino's Properties panel, under the page of each kind (`08`, "The properties panel"). The panel also has a More button with delete, duplicate, isolate, hide, lock, control points, flip, select, update and style properties. The dialog does not need its own copy of those; it uses the panel's list of values.

---

## Rhino Options: the VisualARQ page

Answers: `08-common.md` lines 147 to 152 (language, level marks, messages, welcome window, scale symbol, newer version). The help has one section for it, named VisualARQ, in the Rhino Options tree.

- **Where:** Rhino's Options dialog, from the Tools menu. The VisualARQ section is in the left tree. It has two groups: Document Properties (see below) and Rhino Options (this page).
- **Keeps:** these settings are kept every time Rhino opens. They are not saved in the file.
- **Undo:** none. Nothing in the model changes.

### General settings on this page

| Setting | What it does | Starting value | Status |
|---|---|---|---|
| Language | Sets the language of the VisualARQ interface. A list: "Same as Rhino", or one of the languages. The help says 11 languages. | Same as Rhino **(to confirm)** | `08` line 147. See `41`, "Language". Curva Lite: English only |
| Display: level marks in elevation views | Shows or hides the level marks beside front and side views. | **(to confirm in VisualARQ)** | `08` line 148. See `41`, section 3 |
| Messages: show VisualARQ messages in a different colour | Off: messages use the normal colour. On: they use the colour set for messages. | Off **(to confirm)** | `08` line 149 **missing**. The help does not name the colour, or the start. Not possible for Curva Lite: Rhino gives plug-ins no colour for messages |
| Hidden windows: show or hide the Welcome window | Shows or hides the Welcome window when VisualARQ loads. | Shown **(to confirm)** | `08` line 150 **missing**. Curva Lite has no Welcome window. Recommend: do not show this setting until there is a window to show. Owner to choose |
| Scale Icon | Options for the scale symbol at the lower right corner of parallel views. | **(to confirm in VisualARQ)** | `08` line 151 **missing**. See `41`, section 4 |
| Updates: check for the newest version | Checks if the user has the latest version. | **(to confirm)** | `08` line 152, **differs**: Rhino's Package Manager does this. No setting in Curva Lite |

**Several objects:** these settings are not about objects. They apply to the whole program, and so to every file that opens while the setting is on.

### As built (Curva Lite)

- Curva Lite has its own page, **Curva Lite**, in Rhino's options, not a VisualARQ section. It has these settings:
  - show level marks in front, back, left and right views (on at the start; `41`, section 3);
  - show the scale symbol in parallel views (on at the start; `41`, section 4).
  Rhino keeps them with the settings of the plug-in, so they are remembered for the next start.
- Language stays English only, with no list. Welcome window and updates are not built: Curva Lite has no welcome window,
  and Rhino's Package Manager checks for updates.
- Document Properties, page **Curva Lite**: the layer that new objects of each kind go to, one row for each kind, with the layer
  that the kind has today as its starting value. The choice is saved with the file. Without a choice, the layers are the ones of today.
  The overhead display attributes of the General group are not built yet.
- **Messages in another colour: not possible.** Rhino gives plug-ins no colour for messages, so no switch or colour for them is on the page. The table row above (`08` line 149) stays not possible for this reason.


---

## Document Properties: the VisualARQ page

Answers: `08-common.md` lines 145 and 146 (what is above the cut; a layer for each kind). The help has one section, named VisualARQ, in Rhino's Document Properties tree.

- **Where:** Rhino's Document Properties dialog. The VisualARQ section has two groups: General and Layers.
- **Scope:** these settings only apply to the current file. Other files are not changed.
- **Undo:** a change of a setting is one undo step **(to confirm)**. The help does not say.
- **Other pages in the same dialog:** the Fields page holds the own fields of the file. It is in `32`, and it is not repeated here.

### General: overhead display attributes

- **What it sets:** the look of the objects that show above the cut plane, when they are inside a level and their plan visibility is Projection with Overhead. The help calls these the overhead display attributes.
- **What it changes:** only the lines of those objects in plan, sections and drawings, as seen from above. The object in the model does not change.
- **Which objects use it:** every object in the file whose plan visibility is Projection with Overhead. The setting is one for the whole file, so it serves all of them at once.
- **Which attributes:** colour, line type, print colour and print width, as seen in VisualARQ 3.2 on its page of Document Properties. Each starts as `By Object`. The full list of attribute kinds is in `31`, "The attributes".
- **Starting value:** in a new model of VisualARQ 3.2, the lines are thin, black and continuous, in the view and in the drawing (tried). Curva Lite starts dashed, as `31` says. That is our choice and the owner may change it.
- **Refusal:** none known **(to confirm)**.

### Layers: the default layer for each kind

- **What it sets:** the layer that a new object of each kind goes to when it is inserted. The help says the user chooses it "for each object type", with a figure.
- **What it changes:** only new objects. Existing objects are not moved to another layer **(to confirm)**.
- **Which kinds:** the help does not list them in words. The figure shows the kinds with a row each. Make the list from the object kinds of Curva Lite, and mark it **(to confirm)** until VisualARQ shows it.
- **Starting value of each row:** not in the help **(to confirm)**.
- **Curva Lite today:** fixed layers such as Walls, whatever layer is current (`08`, line 146, **differs**; `LayerTests.EveryWallOfARunIsOnTheLayerWhateverIsCurrent`). The page with one row for each kind changes that rule: with a choice on the page, new objects go to the chosen layer. Without a choice, the layers are the ones of today, as the test holds.

---

## Several objects, and the one thing they share

- The Object Properties dialog serves every kind of object, one object at a time from the list.
- The Document Properties General setting (overhead attributes) serves every object in the file that is shown with Projection with Overhead. That is the one setting that serves many objects at once.
- The Rhino Options page serves the program, not any object.

## Summary of coverage in this file

- **Parity lines this file answers:** `08-common.md` lines 48 to 51 and 145 to 152 (the dialog, the Document and Rhino settings); `00-toolbar-and-menu.md` line 172 and the "Properties" menu row (line 237).
- **Slab lines:** none needed a new description. Every line of `07-slabs.md` that is not OPO is answered in `22` to `42`, as the table above shows.
- **Not described here:** items that wait on OPO, or the Material and Texture pages of the Rhino Properties panel (`08`, "unsure").

## Settled

- No setting for a welcome window: Curva Lite has no such window.
- The page with the default layer for each kind is built, as VisualARQ has it. It starts with the layers that Curva Lite uses today, so nothing
  changes for who leaves it alone. It is saved with the file and holds for new objects only.

## Curva status (23 December 2026)

Compared with `check/slab-notes` (3e2bfa3), the base of this branch. Each row is one of: **already there**, **missing**
(not built, with the reason), or **decision** (a choice for the owner before it is built).

| Row | Status | Where, or why |
|---|---|---|
| Slab lines answered in 22 to 42 | Already there | Listed above; SlabAdd and SlabSubtract are on this branch |
| Properties: the values of each kind, one object | Already there | `curva-app/src/panels/opo_properties.rs` |
| Properties: a level row for several objects | Already there on `check/small-tools` | Not on this branch yet: merge that branch to get it |
| Object Properties dialog (list, preview, tabs) | Missing | Second window; the panel's values are the parts it would reuse. Large |
| Rhino Options, VisualARQ page: language | Missing | Curva is English only; a list needs the locale files to choose from |
| Rhino Options: level marks in elevation views | Missing | Note 41, section 3 |
| Rhino Options: messages in another colour | Not possible | Rhino gives plug-ins no colour for messages (the note says so) |
| Rhino Options: welcome window | Decision | The note recommends not to build it until there is a window to show |
| Rhino Options: scale icon | Missing | Note 41, section 4 |
| Rhino Options: check for newer version | Not built | Rhino's Package Manager does it; no Curva setting |
| Document Properties: overhead display attributes | Missing | Needs a file setting and the drawing of objects above the cut |
| Document Properties: default layer for each kind | Missing | New objects use fixed layers today; the test `EveryWallOfARunIsOnTheLayerWhateverIsCurrent` holds that. The note says the page is settled, so it can be built once the creation path is read |
| Several objects: layer row (existing) | Already there | `layer_property` in `properties.rs` |
