# Small commands

Written from VisualARQ's public help on 20 December 2026. Nothing here was tried by hand in VisualARQ yet. Points marked
**(to confirm)** are our reading, or the help does not say. Points marked **(to confirm in VisualARQ)** are our choice where the
help is silent.

This file covers what `19-not-started.md` marks "Not in description": the selection commands, the view to a level, the level marks,
the scale symbol, Help, About, templates, styles carried between files, and the language setting. Clashes are in `40-clashes.md`.
Grasshopper styles are in `42-grasshopper-styles.md`.

**Names.** Check that Rhino has no command with each name below. Where Rhino has one, the second word is added.

| Thing | Our name |
|---|---|
| Set the view to a level | `SetLevelView` |
| Help | `CurvaLiteHelp` |
| About | `CurvaLiteAbout` |
| Select all of Curva Lite | `SelCurvaLite` |
| Select same style, select same kind | `SelSameStyle`, `SelSameKind` |
| One select per kind | `SelWalls`, `SelDoors`, and so on (list in section 1) |

**Smallest useful first version:** the selection commands `SelCurvaLite`, `SelSameKind` and `SelSameStyle`, with `CurvaLiteAbout`
showing the version. These need no drawing and no new setting. Everything else comes after.

## 1. Selection commands

Each command selects objects. It does not change them, so it has no undo step.

### Where they are

- Each has a button on the toolbar Select, left click.
- Each has a line in the menu: Select, then the name (for example Select > Walls).
- Each can be typed on the command line.

### Rules that all of them follow

- Hidden objects are not selected.
- Locked objects are not selected.
- Objects inside a block are not selected.
- Nothing of the kind in the model: nothing is selected and a message says so. VisualARQ 3.2 says that no objects were added to the selection, as tried with walls, doors and openings in an empty model.
- The new selection is added to what was selected before, as tried in VisualARQ 3.2: with one wall selected, selecting all doors left the wall selected too.

### Select all of a kind (no prompt)

| Command | Selects | Help name (`va...`) |
|---|---|---|
| `SelWalls` | All walls | `vaSelWall` |
| `SelCurtainWalls` | All curtain walls | `vaSelCurtainWall` |
| `SelDoors` | All doors | `vaSelDoor` |
| `SelWindows` | All windows | `vaSelWindow` |
| `SelOpenings` | All openings | `vaSelOpening`: not in the help, but VisualARQ 3.2 has the command, as tried |
| `SelSlabs` | All slabs | `vaSelSlab` |
| `SelRoofs` | All roofs | `vaSelRoof` |
| `SelColumns` | All columns | `vaSelColumn` |
| `SelBeams` | All beams | `vaSelBeam` |
| `SelStairs` | All stairs | `vaSelStair` |
| `SelRailings` | All railings | `vaSelRailing` |
| `SelSpaces` | All spaces | `vaSelSpace` |
| `SelTags` | All tags | `vaSelTag` |
| `SelTables` | All tables | `vaSelTable` |
| `SelGuides` | All guides | `vaSelGuide` |
| `SelSectionLines` | All section lines | `vaSelSection` |
| `SelAnnotations` | All annotations | `vaSelAnnotation` |
| `SelFurniture` | All furniture | `vaSelFurniture` |
| `SelElements` | All elements | `vaSelElement` |
| `SelOpeningElevations` | All opening elevations | `vaSelOpeningElevation` |
| `SelPlanViews` | All plan views | `vaSelPlanView` |
| `SelSectionViews` | All section views | `vaSelSectionView` |

The help names are read from each help page. Each page says only: the command, that it selects all of the kind in the model, and that
hidden, locked and blocked objects are left out. Openings have no help page of their own.

Lines in the help that are the same for each one: a button on Select, a menu line, and the rule about hidden, locked and blocked objects.

### Select all of Curva Lite

| Command | Selects | Help name |
|---|---|---|
| `SelCurvaLite` | Every Curva Lite object in the model, of every kind | `vaSelAll` |

- It does not select plain Rhino objects.
- Tags, tables and guides are included **(to confirm)**: the help says "VisualARQ objects" and does not list them. As tried in VisualARQ 3.2, `vaSelAll` took a table, a section line and a section view drawing along with the walls, and left a plain Rhino line out. Tags and guides were not tried.

### Walls: options

`SelWalls` has the options below, from the earlier note in `24-small-tools.md` (tried in VisualARQ 3.2). The help does not list them.

| Option | Selects | Starting value |
|---|---|---|
| `All` | All walls | Yes, the starting option |
| `ConnectedWalls` | The walls that join the walls picked first | **(to confirm)** |
| `ContainedDoors` | The doors in the picked walls | **(to confirm)** |
| `ContainedWindows` | The windows in the picked walls | **(to confirm)** |

- With no picked wall the options ask for walls first **(to confirm in VisualARQ)**. In one try in VisualARQ 3.2, `vaSelWall` typed with nothing selected selected all walls at once and showed no options on the command line, so the options were not reached.
- Whether the walls that join the joined walls are also picked **(to confirm)**.

### Pick one, select others of the same

| Command | Prompt | Selects | Picked object |
|---|---|---|---|
| `SelSameStyle` | "Select objects" | All others of the same kind with the same style | Stays selected, as tried |
| `SelSameKind` | "Select objects" | All others of the same kind | Stays selected, as tried |

Help names: `vaSelSameStyle` and `vaSelSameType`. As tried in VisualARQ 3.2: with an object already selected, the command works at once on it. With nothing selected it asks for objects, and after the first pick it asks for more until Enter. With one of three walls of the same style picked, all three were selected.

Steps:

1. Run the command. The prompt asks for one object.
2. Click one Curva Lite object. Its style or kind is read.
3. Every other object of that style, or that kind, is selected too.
4. The command ends. Enter or Esc with nothing picked ends it without a selection.

Refusals:

- A Rhino object, or a hidden object: "Pick a Curva Lite object." **(to confirm in VisualARQ)**
- Only the picked object has its style or kind: it stays selected, and the message says nothing else is of that kind. **(to confirm)**

## 2. The view to a level

Command `SetLevelView` (help name `vaSetView`). The help says it changes the current view to a top view and turns on the cut plane of a
building and a level.

### Options

| Option | What it does | Starting value |
|---|---|---|
| `Level` | Pick a building and a level. The view becomes a top view with the cut plane of that level on. | Starting option |
| `Model` | The view goes back to the model: the cut plane of the level is off and the view is no longer a plan. **(to confirm)** | |

- Both options work in any view, the help says.
- With `Level`: the prompt asks for the level. Pick it in a list or click on a level in a view **(to confirm)**.

### What the view shows

The current viewport becomes a Top view. The cut plane of the level is on. Objects above the cut plane are hidden. Doors, windows, stairs and the
others show their plan drawing. The display mode, the zoom and dynamic sections: the help does not say. Our choice: no change **(to confirm in VisualARQ)**.

### Undo and refusals

- Changing the view is not a change of the model. It has no undo step **(to confirm)**.
- No building or level in the file: "This file has no level." As tried in VisualARQ 3.2: `Level` asks for a building with nothing to choose; Enter there says that the building does not exist and asks again, until Esc. `Model` in a file with no level ends at once with no message. Our message, given at once, is our choice.
- Picking a level that is not in the list: the command asks again.

### Note on the Levels panel

The Levels panel has the same actions as buttons: Align Floor Plan, Set Floor Plan, Toggle Cut Plane. They are in `05-levels.md`.

## 3. Level marks in the front and side views

Level marks are short marks beside the front and side views. They show the levels of the building, one for each level.

### What is drawn

| Part | Shows |
|---|---|
| Number of marks | One for each level of the building |
| Name | The name of the level |
| Height | The elevation of the level |
| Current level | Highlighted. It is the level you are working on. |

- Elevations are read from the building elevation, or from the world zero. Level Manager has a button to change this. The help does not say the starting choice **(to confirm)**.
- The marks are drawn in front and side views only, not in top or plan views, and not in the model views.

### Setting

Rhino Options, VisualARQ section, General, Display: option to show the level marks in elevation views. Turn it off to hide them.

- Starting value: **(to confirm in VisualARQ)**.
- The marks cannot be printed or edited in this version, the help says.
- No undo step: nothing in the model changes.

## 4. Scale symbol

A small symbol at the lower right corner of a view. It shows the scale of the view in the drawing units.

### Where it shows

- In every view with parallel projection: top, front, right, and the others.
- Not in the perspective view.
- Only when the file uses one of the template files **(to confirm)**. The help says it shows when VisualARQ is loaded and a template is used. Our choice: any Curva Lite file **(to confirm in VisualARQ)**.

### Setting

Rhino Options, VisualARQ section, Scale Icon:

| Setting | Meaning | Starting value |
|---|---|---|
| On or off | Shows the symbol or hides it | On **(to confirm in VisualARQ)** |
| Edit options | Changes the look of the symbol. The help does not name the choices. | **(to confirm in VisualARQ)** |

- The symbol cannot be printed in this version, the help says.
- The symbol cannot be moved or edited on the view.

## 5. Help

Command `CurvaLiteHelp`. A menu line too, at the end of the Curva Lite menu.

| Action | Result |
|---|---|
| Run the command, or click the menu line | Opens the help file of Curva Lite in the reader of the computer. |

- The help file is ours, and not yet written. **(to confirm: the help file's languages.)** The help has it in seven languages. We have English only.
- The help has links to technical support and to the website. Ours: a link to the project's place of issues **(to confirm with the owner)**.
- If the help file is missing: "The help file is not on this computer." **(to confirm in VisualARQ)**

## 6. About

Command `CurvaLiteAbout`. A menu line too.

Opens a small window. It shows:

| Line | Shows |
|---|---|
| Version | `0.1.2` now. The version is only raised by the owner. |
| Rhino version | The version of Rhino in use. Our choice: VisualARQ 3.2's About does not show it, as tried. |

- VisualARQ's About shows licence, user name, organisation and serial number. As tried in VisualARQ 3.2: a window with no title text that shows the version with its build date, the kind of licence, the serial number, the maker's copyright and a link to third-party licences. Curva Lite has none of these yet. Leave them out **(to confirm with the owner)**. A link to the licences of the parts we use is worth having too.
- The window closes with OK or Esc.
- No undo step.

## 7. Templates

A template is a file that has ready styles for each kind of object. It opens in new files.

- **Built:** the command `StylesTemplate` makes a template file with the ready styles of every kind, in millimetres with a tolerance of 1 mm, and
  shows the name of the file: Rhino's template folder with `Curva Lite.3dm`, or another that the user picks. `-StylesTemplate` asks for the
  name on the command line and refuses a file that is there. Curva Lite never writes into Rhino's folders by itself, not when it is installed
  and not when it is loaded: only when the user runs this command **(decided: VisualARQ copies its templates when it is installed; our rule is
  that the plug-in does not)**.
- The template holds the ready list of styles for each kind of object. Those styles can be changed, imported and exported (section 9).
- A new file made from the template has the styles of the template. Changing one style does not change the template.
- Metric is the starting unit system. Imperial is later **(decided: metric first)**.

### When the drawing unit changes

The help says: when the drawing units change, VisualARQ asks whether to scale the style and profile definitions. Ours, the same question.
The core keeps every size in metres, so the styles keep their real sizes by themselves.

| Choice | Result |
|---|---|
| Yes | The styles keep their real sizes. Nothing changes in the styles. |
| No | The styles keep their numbers: every length in every style becomes so many times larger (`ScaleStyles`), as the objects of a file that was not scaled do. |

- **Built:** the question comes once, after the unit changed and the model was made again. It is a window with Yes and No. A script cannot answer it: it
  hears that the styles keep their real sizes, and `-StylesScale` (a number) does the other choice. A style that would get a size it cannot have is
  refused with a message, and then the styles keep their real sizes.
- A length is a number in a style whose name ends with thickness, height, width, depth, spacing, size, gap, diameter, projection or rail. The attributes
  (sizes on paper and multipliers) are not scaled. Objects keep the style in their own record, so they stay as they are.
- Undo: Rhino cannot undo a change of unit, so the scale of the styles is a step of its own, after it **(decided)**.

## 8. Language

The help says the interface is in 11 languages, and a list picks one in Rhino Options, VisualARQ section. The choice is "Same as Rhino" or
one language of the list.

- Curva Lite: English only for now. A list with one choice is shown for later **(to confirm with the owner)**.
- The help file has seven languages, see section 5.

## 9. Carrying styles between files

The help says styles of a template can be imported and exported to be used in other files. It does not give the steps. What was built:

| Step | What happens |
|---|---|
| Export | `StylesExport`, or the button Export in a styles window. Pick all styles, the styles of one kind, or chosen styles, then a file name. The file is JSON text of our own, with a version. |
| Import | `StylesImport`, or the button Import in a styles window. Pick a file of ours or a Rhino file (`.3dm`), then the styles. |
| Name taken | A style that is in the model already, equal in every value, is not added again. A different style with a taken name gets a number after its name (`Name 2`). It does not ask **(decided)**. |
| What they point to | The layers and materials that the attributes of the styles name are written to the file, and made in the file that takes them when it does not have them. Layers and materials that it has are left as they are. Profiles are in the styles. Blocks that a style names are left out, with a message, for now. |
| Scale | The styles are in metres, so they have their real sizes in any unit. Nothing is scaled. |

- `-StylesExport` and `-StylesImport` ask on the command line: the file, the kind (a name, or Enter for all), and for one kind the names of the styles
  separated by `;` (Enter for all). The windows have a list with a box for each kind and style. The Export button of a styles window writes the
  styles of its kind as they are in the file, not those that are only changed in the window.
- A style that a model uses is not replaced by an import: the style with its values stays, and the new one gets a number. The objects keep what they have.
- Undo: an import, with the layers and materials it makes, is one step. In a styles window it is part of the step of OK.
- The file is not a Rhino file: `{"format": "curvalite-styles", "version": 1, "kinds": {...}, "layers": [...], "materials": [...]}`. Each kind has its
  saved list, with the version of that list. A file that is damaged, not ours, or of a newer version, is refused with a message and changes nothing.
  A kind that this version does not know is left out with a message. The Rust core owns the format and checks it.
- A new kind of style is carried as soon as it is in the one list of kinds in the core (`style_kinds.rs`).

## 10. Not yet known

- Starting values of the level marks, scale symbol and the selection options. **(to confirm in VisualARQ)**
- Exactly what `SelCurvaLite` takes in tags, tables and guides. **(to confirm)**
- How styles are carried between files: the steps, the file form, and what happens on a taken name. **(to confirm in VisualARQ)**
- Whether the view change of `SetLevelView` is an undo step. **(to confirm)**
