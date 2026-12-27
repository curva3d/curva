# Toolbar, menu and insert window

From VisualARQ's public help, read on 15 December 2026. Only the kept values of the insert window were tried in
VisualARQ 3.2. Points marked **(to confirm)** are our reading.

Everything Curva Lite does can be found without typing: in toolbars, in a menu and in the menu of a long right
click on an object.

## Toolbars

- They are ordinary Rhino toolbars, so they can be docked, moved and changed. They appear by themselves after the
  plug-in is installed.
- A button has a left click and often a right click. Its tooltip names both.
- A button with a small triangle opens a row of related buttons when held down.
- The main group has four tabs: Objects, Edit, Documentation, Tools.

Left click / right click, with the row each opens:

| Tab | Button | Row |
|---|---|---|
| Objects | Wall / Wall styles | Wall; From curves / Set path; Flip; Extend / Unextend; From solid / Set custom solid |
| | Curtain wall / styles | Curtain wall; From curves; From surfaces; Extend / Unextend |
| | Beam / styles | Beam; From curves |
| | Column / styles | Column; Extend / Unextend |
| | Door / styles | |
| | Window / styles | |
| | Opening / styles | |
| | Stair / styles | Stair; Spiral; Clearance outline |
| | Railing / styles | Railing; From curves |
| | Slab / styles | Slab; From curves; From surfaces; Add boundary; Subtract boundary; Subtract stair clearance |
| | Roof / styles | Roof; From curve; From surface; Add boundary; Subtract boundary; Explode to slabs; Change slope |
| | Furniture / styles, Element / styles | |
| Edit | Add solids, Subtract solids, Extract solids, Add interferences, Remove interferences, Flip, Split, Fillet | |
| Documentation | Annotation / styles | |
| | Space / styles | Space; From curves; From surface; Set spatial element; Unset spatial element |
| | Tag / styles, Section / styles | |
| | Guide / styles | Guide; Guide grid; From curves |
| | Opening elevation / styles, Plan drawing / styles, Section drawing / styles, Levels, Sections, Tables / Table styles | |
| Tools | Update, Opening array, Profile from curve / Profiles, Properties / Style properties, Select all | Select: one button for each kind, same kind, same style |

A button for something Curva Lite does not have yet is left out, not shown dead. It is added with the feature.

- A button that makes an object in one way starts the command directly in that way: `Slab from curves` asks for the
  curves at once.
- The icons are our own, in one style, and can be told apart at 16, 24 and 32 pixels, in light and dark.

## What is selected already

Curves and surfaces that are selected before a command starts are used as soon as their option is chosen, such as
`FromCurves`, and at once when a button starts the command that way. This holds for every command that takes curves or
surfaces. VisualARQ 3.2 does it for slabs, as tried. For the others it is an addition of ours.

## Menu

A menu `Curva Lite` in Rhino's menu bar, with one entry per kind of object. Each opens its ways of making it, its
other commands and its styles, as in the toolbar rows. Then Edit tools, Documentation, Tools.

## Long right click

A long right click on an object of Curva Lite adds its name to Rhino's menu, with: Properties, Style properties, and
the commands that can be used on that kind.

## Keys and clicks on an object

- Double-click: its properties.
- Alt, Shift or Ctrl with a double-click: the properties of its style.

## Control points of several objects

One selected object shows its control points and arrows by itself. For several, use Rhino's own commands:

- `PointsOn`, or F10, shows those of all selected objects. Walls, doors, columns and plain Rhino curves can be mixed.
- They stay on when the selection changes, as in Rhino **(to confirm)**.
- Esc or `PointsOff` turns them off. For one selected object, they come back when it is selected again **(to confirm)**.
- Points of several objects can be selected together and moved in one go. Each object then changes as if its own point was
  dragged **(to confirm)**. All of it is one undo step.
- Arrows are dragged one at a time **(to confirm)**.
- If one object cannot take the change, that one stays as it was and the others change. One message says how many stayed. This
  is our choice.
- An object without points, such as a tag, is left out without a message.

## Insert window

While a command that makes an object runs, a window shows its settings. It can be docked.

- Four groups: General, Display, Geometry, Location. Each can be folded. For doors, windows and openings it leaves out
  isocurves and plan visibility, as tried in VisualARQ 3.2.
- Below, a picture of the object from above and in 3D, with the chosen style. Folded, it is not worked out.
- The values stay for the next object of that kind, also in the next command. Tried in VisualARQ 3.2 for walls.
- After a restart of Rhino the window has its starting values again, as tried there twice. In a new model too, which is our choice.
- For a slab it has no elevation, as tried there (description 09).
- The same settings are in the properties panel after an object is selected.
