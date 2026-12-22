# Own fields

From VisualARQ's public help, read on 15 December 2026. Only the types were looked up in VisualARQ 3.2. Points marked
**(to confirm)** are our reading.

A field holds something that Curva Lite does not know by itself: a fire rating, a price, a floor finish, a supplier. VisualARQ
calls them parameters. Fields can be on objects of Curva Lite and on plain Rhino objects: points, curves, surfaces,
solids, meshes and blocks.

## Three places to make one

| Place | Where | Who has the field |
|---|---|---|
| Document | Rhino's Document Properties, page `Fields` | Every object in the file that it is meant for |
| Style | The window of that style, tab `Fields` | Every object with that style |
| Object | Properties panel, page `Fields` | That one object |

Each place has a list of fields with buttons `Add`, `Edit` and `Remove`. `Edit` and `Remove` work on the field that is selected.
The document also gets a button and a menu line of its own.

Plain Rhino objects have no style, so they get fields from the document or on their own.

## A field

| Property | Meaning |
|---|---|
| Name | Needed. Not twice in one place **(to confirm)** |
| Category | The heading below which it shows: General, Display, Geometry, Location, or a new one that is typed |
| Type | The kind of value. The twelve of VisualARQ 3.2, as tried: text, whole number (`Integer`), number, length, area, volume, angle, scale, ratio, percentage, yes or no (`Boolean`), currency |
| Description | A note; shows as a tooltip **(to confirm)** |
| Objects | The kinds of objects that have it. Starts with all. |
| Layers | The layers on which objects have it. Starts with all. |

Objects and layers both have to fit. When an object moves to a layer that does not fit, the field no longer shows; its value is
kept **(to confirm)**.

`Name` and `Description` are on every object from the start. They cannot be edited or removed here.

## Values

- Values are typed in the Properties panel, on the page `Fields`, for one object or several at once. Different values show
  as "varies", as in the other settings.
- **A field of a style** has a value in the style. Every object of that style shows it, and can have its own instead.
  Emptying the own value brings back that of the style **(to confirm)**.
- **A field of the document** can have a starting value **(to confirm)**. Without one it is empty.
- The style itself also has the fields of the document that are meant for its kind. A value there counts for all its objects
  **(to confirm)**.
- When the same name exists in more than one place, the nearest counts: object, then style, then document
  **(to confirm)**.
- Numbers follow the units and the decimals of the file. When the unit of the file changes, lengths, areas and volumes do what
  sizes do (description 01).
- Copying an object copies its values. Removing a field removes its values everywhere, after a question that says how many objects
  have one. One undo brings all back.

## Where they show

The text is typed with the name of the field between quotes:

| In | Field of the object | Field of its style |
|---|---|---|
| Tag | `%<element.parameters["Fire rating"]>%` | `%<element.style.parameters["Fire rating"]>%` |
| Label of a space | `%<parameters["Finish"]>%` | `%<style.parameters["Finish"]>%` |

- As with other values, both the long and the short form work in tags.
- The first form also finds a value that the object has from its style or the document **(to confirm)**.
- A field that the object does not have, or that is empty, shows nothing in a tag. In the label of a space too
  **(to confirm)**.
- Tags and labels follow at once when a value changes.

**Tables.** In a column, the value is chosen from a list: first the kind of object, then a style or all styles, then the
value.

- With all styles, the list has the settings of that kind and the fields of the document.
- With one style, also the fields of that style.
- A column can have more than one source, such as one for doors and another for windows. `Add` adds one.
- Columns of fields can be sorted, shared and, when they are numbers, added up. In a row for several objects, a field shows only
  when they all have the same value. Only length, area and volume are always added up.
- A value can be typed in the table. It becomes the object's own value.
- Plain Rhino objects in tables **(to confirm)**: the help says that their fields can show there.

## Saving and sharing

- Fields and values are in the file. They are kept when it is saved without Curva Lite **(to confirm)**.
- Objects pasted into another file bring their values. A field of the document that is missing there is made there, unless one
  with that name and type exists **(to confirm)**.
- IFC export writes them as properties, when it exists **(to confirm)**.

## Later

- Fields that a Grasshopper style gives: they show and work as the fields of a style.
- Fields on tags, guides, drawings and section lines. The help gives their styles a tab for it too.
- Fields that are worked out from others. VisualARQ's help does not name them.

## Covers

- `08-common.md`: "Parameters"; "The properties panel" (page with parameters); "The style window" (tab Parameters).
- `00-toolbar-and-menu.md`: "Tab 4: tools" and "Menu bar" (document parameters).
- `01-walls.md` to `04-openings.md`, `07-slabs.md`: the lines "Own parameters".
- `06-sections-and-drawings.md`: the lines "Own parameters", under "Later" here.
- `09-columns.md` to `14-roofs.md`: "Settings in the properties panel" and "Style settings" (own fields).
- `15-spaces.md`: "Settings in the properties panel"; "Style settings" (label with own parameters).
- `16-tags.md`: "Values that can stand in the text"; "Style settings" (parameters tab).
- `17-tables.md`: "Columns (property fields)" (value for each object type, from one style, from own parameters); "Types" (plain Rhino objects).
- `18-guides.md`, `19-not-started.md`: the lines on own fields, under "Later" here.
