# Clashes

Written from VisualARQ's public help on 20 December 2026. Nothing here was tried by hand in VisualARQ yet. Points marked
**(to confirm)** are our reading, or the help does not say. Points marked **(to confirm in VisualARQ)** are our choice where
the help is silent; VisualARQ's way wins once someone has tried it.

A clash test compares two sets of objects. It finds two kinds of problem:

- **Hard clash (collision):** two objects overlap. The value is the overlap volume.
- **Soft clash (clearance):** an object comes closer to another than the clearance allows. The value is the distance.

A test checks nothing in the model. It only lists the problems. No object changes, so no undo step is needed.

**Names.** `Clashes` (the panel) and `ClashTests` (the dialog). Check that Rhino has no command with either name.

**Smallest useful first version:** one test with one set of all objects on both sides, hard clash only, a Play and Pause button,
and a list with type, volume, object of A and object of B. A click highlights the two objects. Everything else comes after.

## 1. Two commands, one button

| | Panel `Clashes` | Dialog `ClashTests` |
|---|---|---|
| Opens | A dockable panel with the list of tests and the list of clashes | A dialog with the tests and their settings |
| Toolbar button, Tools | Left click | Right click |
| Menu | Clashes > Clashes | Clashes > Clash tests |
| Help command | `vaClashes` | `vaClashTests` |

Both work on the same tests. A change in the dialog shows in the panel.

## 2. The clash tests dialog

The dialog has three parts: a toolbar, a list of tests on the left, and the settings of the selected test on the right.

### Toolbar

| Button | What it does |
|---|---|
| New | Adds a test to the list. The test appears in the list at once. Its starting name is `New clash test`, as tried in VisualARQ 3.2. There, `New...` opens a menu with one line, Clash test. The window shows the tests as a tree under "Clash tests", with the tabs General, Selection A, Selection B and Parameters. |
| Delete | Deletes the selected test from the list. Asks first, as tried in VisualARQ 3.2: a small window asks whether to delete the test, naming it, with OK and Cancel. Both the Delete button below the list and the cross in the toolbar do this. |
| Rename | Changes the name of the selected test. The name can also be typed in the list of the panel. |

### Test settings, General tab

| Setting | Kind | Starting value |
|---|---|---|
| Hard clash | On or off | On, as tried in VisualARQ 3.2 |
| Clash tolerance | A volume. Only overlaps above this volume are shown. | 0, as tried |
| Soft clash | On or off | On, as tried |
| Clearance | A distance. Objects closer than this are shown. | 0, as tried |
| Description | Text. For notes only. | Empty |

- A test can have hard clash, soft clash, or both on.
- The help does not say what happens when both are off. Our choice: the test refuses to run and says "Turn on hard clash or soft clash." **(to confirm in VisualARQ)** As tried in VisualARQ 3.2: unticking a switch greys out its value (tolerance or clearance), and the window takes OK with both off, with no message. Running such a test was not tried.

### Selection A and Selection B tabs

Each set has its own tab. Both tabs work the same way.

| Choice | Result |
|---|---|
| All objects | Every object in the model is in the set. New objects join the set at once. It is the starting choice for both sets, Selection A and Selection B, as tried in VisualARQ 3.2. |
| Manual selection | The button Select objects becomes active. |
| Select objects | Click in Rhino to pick objects for the set. Enter ends the pick. Picks replace the earlier picks **(to confirm)**. |
| Clear selection | Empties the picked objects of the set. |

- Each set has its own filters, from the button Add/Edit Filters.

### Filters

The button Add/Edit Filters opens the Clash Selection Filter dialog. It has three tabs:

| Tab | Lists |
|---|---|
| Type | The kinds of object: wall, curtain wall, beam, column, door, window, and the others. |
| Layer | The layers of the model. |
| Level | The levels of the model. |

- In each tab you can tick more than one item.
- A filter keeps objects that match any ticked item in the tab. Between tabs, an object must match all of them **(to confirm)**.
- When you press OK, the filter appears in the list under the set. Press Add/Edit Filters again to change it.
- With no filter ticked, the set has no filter **(to confirm)**.

### Steps: make one test

1. Run `ClashTests`. The dialog opens.
2. Press New. A test appears in the list.
3. Type its name in the list, or press Rename.
4. On General: tick Hard clash, set the tolerance. Tick Soft clash if wanted, set the clearance.
5. On Selection A: keep All objects, or choose Manual selection and pick objects.
6. Press Add/Edit Filters to filter set A by type, layer or level. Optional.
7. Do the same for Selection B.
8. Close the dialog. The test stays in the list.

### Refusals

| Case | Message |
|---|---|
| Hard and soft clash both off | "Turn on hard clash or soft clash." (our text, see above) |
| Manual selection with nothing picked | "Pick objects for this set, or choose All objects." **(to confirm in VisualARQ)** VisualARQ 3.2 gives no message: the window took OK with Manual selection and no objects, as tried. Ours is our choice. |
| Clearance or tolerance below zero | Refused. The value stays as it was, with no message, as tried in VisualARQ 3.2 (-5 typed in the tolerance gave 0 again). |

## 3. The clashes panel

Run `Clashes`. The panel has two parts:

1. **Tests list** at the top.
2. **Incident report** below, the list of clashes found.

### Tests list

| Button | What it does |
|---|---|
| New clash test | Adds a test. It is the same as New in the dialog. |
| Remove | Removes the selected test from the panel. It does not delete the test from the dialog **(to confirm)**. |
| Edit clash test | Opens the dialog for the selected test. |
| Export test | Saves the list of the panel as .csv or .xml. See section 6. |
| Play / Pause | Runs or pauses the selected test. |

- The name of a test can be typed in the list.
- Play / Pause: a paused test shows a play sign. Click it to run. A running test shows a pause sign. Click it to pause.
- A paused test does not follow the model. Its list stays as it was.
- A running test checks the model again as it changes. New clashes appear, and solved ones leave the list.
- Starting state of a new test, paused or running: **(to confirm in VisualARQ)**.

### Incident list

Each row is one clash. The columns are:

| Column | Shows |
|---|---|
| Type | Soft clash, or hard clash |
| Volume / distance | The overlap volume of a hard clash, or the distance of a soft clash |
| Set A | The name of the object of set A |
| Set B | The name of the object of set B |

- Each object of set A is checked against each object of set B **(to confirm)**. Two objects in the same set are not checked with each other, unless the help means so **(to confirm)**.
- An object is never checked against itself. **(to confirm in VisualARQ)**
- Click a column header to sort the list by that column. The first click sorts up, the next down. Text sorts A to Z; numbers sort by size **(to confirm: the help says "alphabetically or numerically")**.
- The list has no fixed size. It scrolls.

### What the drawing shows

| Clash | Picture |
|---|---|
| Hard clash | The two objects are blue. The overlap is drawn in red. |
| Soft clash | The two objects are blue. The gap between them is drawn in red. |

### Clicks

| Action | Result |
|---|---|
| Click a row | Both objects are blue. The clash is red. Nothing moves in the view. |
| Double-click a row | The same colours, and the view zooms to both objects. |
| Click an empty place in the list | The colours are cleared. |
| Esc | The colours are cleared. |

### Right-click menu on a row

Right-click a row to open the menu. Each line:

| Line | Result |
|---|---|
| Select objects | Selects the two objects in Rhino. |
| Zoom to clashing objects | Zooms to the two objects. |
| Show issue | Shows the clash in red, without zooming. |
| Show issue and zoom | Shows the clash in red and zooms to it. The help lists "Show issue" twice; the second line is our reading **(to confirm)**. |
| Zoom to objects from set A | Zooms to the object of set A. |
| Zoom to objects from set B | Zooms to the object of set B. |

- The menu works on the row that was clicked.
- Selecting rows and zooming do not count as model changes. No undo step **(to confirm)**.

## 4. What the clash checks use

- All objects of a set are checked, as the help says. Plain Rhino objects are included **(to confirm)**.
- Filters are applied before the check. Objects that a filter leaves out are not checked.
- Hidden, locked and blocked objects: the help does not say. Our choice: they are checked like the others **(to confirm in VisualARQ)**.

## 5. Several objects

- A test with many objects in each set lists every pair that clashes. Each pair is one row.
- One object can be in many rows.
- Selection of rows: one row at a time. Several rows at once **(to confirm)**.

## 6. Export: CSV and XML

Button Export test, in the panel.

1. Press Export test.
2. Choose a file name. Choose the type: `.csv` or `.xml`.
3. Save. The file has the rows of the incident list, with the four columns: type, volume or distance, set A, set B.

- The file name ends with the type chosen. Starting folder: **(to confirm in VisualARQ)**.
- Which tests are exported: the selected test only **(to confirm)**.
- Empty list: the export still writes the file, with the headings only **(to confirm in VisualARQ)**.
- Cancel writes nothing.

## 7. Undo, and what is saved

- Creating, changing or removing a test is a change of the file. It is saved with the file **(to confirm)**.
- Running a test, pausing it and selecting rows do not change the model. They do not need undo.
- The tests stay in the file when it is closed and opened **(to confirm)**.

## 8. Not yet known

- Starting values of tolerance, clearance, hard and soft switches: settled by trying VisualARQ 3.2 (see the table above). The running state is still **(to confirm in VisualARQ)**.
- The exact list of the right-click menu when a row is not selected **(to confirm)**.
- Whether one test can hold both hard and soft clash in the same list **(to confirm)**: the help says the list shows both kinds, so we read yes.
- Whether the help means Esc clears only the colours, or also the selection in Rhino **(to confirm)**.
- Plain Rhino objects in a set **(to confirm)**.
