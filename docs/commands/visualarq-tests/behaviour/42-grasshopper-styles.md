# Grasshopper styles

Written from VisualARQ's public help on 20 December 2026. Nothing here was tried by hand in VisualARQ yet. Points marked
**(to confirm)** are our reading, or the help does not say. Points marked **(to confirm in VisualARQ)** are our choice where the help is
silent.

A Grasshopper style is a style made from a Grasshopper file (`.gh`). The file makes the parts of the object. A wizard reads the file's
inputs and outputs and makes the style. Then the style is used like any other style of its kind.

**Smallest useful first version: a Column style.**

- One kind only: columns. Its only link is an insertion point, with the origin as the starting choice.
- Inputs: number slider, boolean toggle, and the number and integer primitives. No value lists, scrollers, geometry inputs or host reads.
- Outputs: brep and mesh geometry for the model, and number outputs shown as read-only values.
- Geometry shown in the model and in the preview only. Plan (the real cut at the level) comes later.
- Wizard steps 1 to 4 are all needed, but each shows only the choices above.

Why columns: the help's insertion point rule is the simplest of the kinds. Whether column objects are ready in Curva Lite when this is built: **(to confirm)**.

**Names.** `GrasshopperStyle` for the wizard, opened from the style list of each kind. Check that Rhino has no command with that name.

## 1. Where it starts

- The style list of each kind opens with its styles command. For columns, the help name is `vaColumnStyles`; our name: `ColumnStyles`.
- The style list has a New button. Its menu has two lines: **Object style** and **Grasshopper style**. Pick Grasshopper style.
- A right click on the list folder gives New > Grasshopper Style too.
- The wizard opens. Its left side shows a preview of the style. The preview appears as soon as the needed information is complete.

Kinds with a Grasshopper style (help): wall, curtain wall, beam, column, door, window, opening, stair, railing, slab, roof, furniture,
element, annotation. Each has its own styles command. **Not in the first version:** any kind except column.

## 2. The file must be ready

The Grasshopper file is made in Grasshopper before the wizard runs. VisualARQ reads only these parts:

| Part | Rule |
|---|---|
| Input | A starting component with its input unconnected. |
| Output | An ending component with its output unconnected. |
| Geometry for the model | Output geometry: geometry, curve, brep, extrusion (Rhino 8 only), mesh. Output text and hatch. |
| Numbers shown only | Output primitives: integer, number, boolean, text. |

Input kinds the help lists:

| Input | Kind |
|---|---|
| Input | Number slider, boolean toggle, digital scroller, value list |
| Primitive | Integer, number, boolean, text |
| Geometry | Point, curve, plane, brep, extrusion (Rhino 8 only), mesh, subD, surface, geometry |

Inputs that read the host or the text style (for example the wall thickness of a door, or the text height of an annotation) are not in the first version.

- If an input is not found in the model, its value comes from the input component in the file. The help says so.

Refused before the wizard goes on:

| Case | Message |
|---|---|
| File does not open | "This file can't be read as a Grasshopper definition." **(to confirm in VisualARQ)** |
| File has no input or no output | "The definition needs at least one input and one output." **(to confirm in VisualARQ)** |
| Grasshopper is not installed | "Grasshopper is needed for this style." **(to confirm)** |

## 3. The wizard, step by step

The wizard has four steps. Next and Back move between them. Cancel closes it and makes no style.

### Step 1: open the definition

| Control | Does |
|---|---|
| Browse | Picks a `.gh` file from the disk. |
| Recent list | Picks one of the recent files. |

- Pick a file, and the wizard reads it. Reading it can take a moment.
- Next is off until a file is read. As tried in VisualARQ 3.2: the wizard opens from the small arrow beside New in the style list of a kind (for columns the menu reads "Column style" and "Grasshopper Column style"). It is its own window, named the Grasshopper style wizard. Its first page has a welcome text, a "Definition file" box that is also a list of recent files, and Browse. With no file, Next stays off and pressing it does nothing.

### Step 2: name and link

| Setting | Kind | Starting value |
|---|---|---|
| Style name | Text | As tried in VisualARQ 3.2: the name of the file without `.gh` (`box.gh` gave `box`). A name is needed: with the box empty, Next shows a message that the name is not valid and asks for another, and the wizard stays on this step. **Differs from what we had (empty).** |
| Definition units | A unit list, as in the rest of Curva Lite | As tried in VisualARQ 3.2: a list of all Rhino units (26 lines) plus "Custom units" with a name and units per meter, off unless chosen. In a millimetre model it started at Millimeters, so it may be the document unit; a model in other units was not tried. Our first version: the document unit only. |
| Insert point | A point parameter from the file, or None | None |

- None: the origin of the Grasshopper file is the base point of the column. As tried in VisualARQ 3.2: a box centred on the file's origin was drawn centred on the column's insert point, half of it below the level.
- A point parameter from the file: the column is placed at that point. Its values are read from the file as they are.
- The list of points has only the points of the file that are inputs **(to confirm)**. As tried in VisualARQ 3.2, the step is called Configuration, and its "Linked properties" part has the Insert Point list. With a file that has no point input, the list has only `<none>`.

### Step 3: geometry

The list has one row for each output geometry in the file. Its name is the name of the output component.

| Column | Kind | Starting value |
|---|---|---|
| Name | Text, from the file | As in the file |
| Model | Tick: shows in 3D views | Ticked, as tried in VisualARQ 3.2 |
| Plan | Tick: shows in plan views | Not ticked in the first version. VisualARQ 3.2 starts it ticked, as tried. |
| Preview | Tick: shows while the object is put in place or moved | Ticked, as tried. In VisualARQ 3.2 the step is called Geometry, and its list has the columns Identifier (the nickname of the output), Type, Model, Plan and Preview. A Brep output shows here as type Geometry, not in step 4. |

- Plan for 3D geometry is the real cut at the level's cut plane. This comes later.
- A piece that shows in Preview only makes insertion faster when few pieces are ticked. The help says so.
- At least one piece must be ticked for Preview. Next is refused and this message shows: "Tick at least one piece for Preview." Our text **(to confirm in VisualARQ)**.

### Step 4: parameters

The list has the inputs and the outputs of the file. Groups in the file sort them. As tried in VisualARQ 3.2: the step is called Parameters, and has two lists, Input (Name, Editable by, Default, Type) and Output (Name, Visibility, Type), each with its own "Filter by" list starting at `<all>`. Three number sliders named Width, Depth and Height showed in name order, each with type Length and its slider value as Default. Filter by `<All>`, `<Ungrouped>` or a group name.

| Column | For | Choices | Starting value |
|---|---|---|---|
| Name | Both | From the file | As in the file |
| Editable by | Inputs | Definition, Object, Style | Style, as tried in VisualARQ 3.2. **Differs from what we had (Definition).** |
| Visibility | Outputs | None, Object | None **(to confirm in VisualARQ)** |
| Default | Inputs | The value from the file, or a picked object | The value from the file |
| Type | Both | The kind of value | As in the file |

What each Editable by choice means:

| Choice | Result |
|---|---|
| Definition | Hidden in the style and in the properties. Always the value of the file. |
| Object | Each column of the style can have its own value, in its properties. If the object has no value, it takes the style's value. |
| Style | Changing it in the style changes all columns of that style. |

What the Visibility choices mean:

| Choice | Result |
|---|---|
| None | Not shown in the properties. |
| Object | Shown as a read-only value in the properties of each object. |

Geometry in the file that is not in the model (an object referenced by an input):

- Its row shows in red. The row says "pick in Rhino".
- Press the button of the row, then pick the object in Rhino.
- Next is refused until every red row has a picked object. Message: "Pick the object for the red parameters." **(to confirm in VisualARQ)**

Group of several rows:

- Select several rows, then change Editable by or Type. The change applies to all selected rows.

Our first version: inputs of number slider, boolean toggle, number and integer; outputs of number. Geometry rows are not needed, since the Insert point is None.

Finish: Finish button. The style appears at the end of the column style list. VisualARQ 3.2 sorts the list by name instead: "Box GH" came before "Default", as tried.

## 4. Edit a Grasshopper style

- Right-click the name of the style in the list. Choose Edit.
- The wizard opens with the saved values.
- Changing the file path in step 1: the parameters are read again. Rows that are gone are removed. Rows that are new get their starting values **(to confirm in VisualARQ)**.
- Cancel changes nothing.

## 5. Delete a Grasshopper style

- Only a style that no object uses can be deleted.
- Deleting a style that is in use: "This style is used by objects. It can't be deleted." Help: the style list allows deleting only styles that no objects use.

## 6. Where its parameters show

| Place | What shows |
|---|---|
| The object properties dialog (Object Properties) | Each input with Editable by Object, and the read-only outputs |
| The Properties panel of Rhino, page VisualARQ | The same as the dialog, as any other Curva Lite object |
| The style dialog | Each input with Editable by Style |

- Changing a value in the properties of an object changes that object only, and redraws it.
- Changing a value in the style changes all objects of the style, and redraws them.
- One change is one undo step, as tried in VisualARQ 3.2: changing the style of a column to the Grasshopper style in its properties was one undo step, and so was the style window closed with OK.
- Read-only outputs cannot be changed. Trying to type in one: it stays as it is, with no message **(to confirm)**.

Parameters in tables and tags come later.

## 7. Making an object from the style

1. Run the column command. Choose the style in its options (or in the panel) **(to confirm)**.
2. Column is placed at the insertion point. With None, at the origin of the file.
3. Preview shows the pieces ticked for Preview.
4. The column appears when placed. Undo removes it in one step.

## 8. Several objects

- Several columns of the same style share the file. Each has its own values where Editable by is Object.
- Changing the style changes all of them.
- Copy and move of a column keep its values **(to confirm)**. As tried in VisualARQ 3.2, a copy of a column of the Grasshopper style kept the style and the same shape. Values set per object were not tried, since the inputs started as editable by the style.

## 9. Not in the first version

- Plan geometry (the real cut at the cut plane).
- Value lists, digital scrollers, point, curve, plane, brep, mesh, surface and other geometry inputs.
- Host reads (thickness, height) and text reads (height, alignment, font).
- Text and hatch outputs.
- Named groups in the file, other than `<All>` and `<Ungrouped>`.
- The Profile setting Auto for doors and windows.
- The other kinds of object.

## 10. Not yet known

- Starting values of Editable by, Visibility and the ticks for Model and Preview **(to confirm in VisualARQ)**.
- Whether Definition units is a list or the document unit only **(to confirm in VisualARQ)**.
- The exact messages of the wizard **(to confirm in VisualARQ)**.
- Whether one wizard change is one undo step: settled, one step (see section 6).
- Whether a copy of an object keeps its own values **(to confirm)**.
- Whether Rhino needs Grasshopper installed for the wizard **(to confirm)**.
