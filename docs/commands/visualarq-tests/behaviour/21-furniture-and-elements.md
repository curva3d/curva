# Furniture and elements

From VisualARQ's public help, read on 15 December 2026. Not tried out there yet. Points marked
**(to confirm)** are our reading.

Furniture is a chair, a table, a bed, a shelf. An element is anything else that has no object of its own: a tree,
a person, a car, a fan. Both work the same way. The only difference is the kind, which tables and tags see.

## Making one

Commands `Furniture` and `Element`. The panel shows the settings and a picture of the style from above and in 3D.

1. Click the place.
2. Turn it with the mouse and click again.

More can be placed until Enter or Esc.

## Settings

| Setting | Meaning |
|---|---|
| Name, description, tag, style | As for walls |
| Position | Typed as X, Y and Z, or picked |
| Rotation | Around its own point, in degrees |
| Scale | X, Y and Z separately. 1 is the size of the style. |
| Alignment | Which point of its outline from above sits on the position: the block's own base point, or one of nine (corners, middles of the sides, centre) |
| Vertical alignment | Top, middle or bottom of the object sits at the height of the position |
| Volume | Shown, not typed |
| Elevation, Link to level | As for walls **(to confirm)** |

## Styles

Commands `FurnitureStyles` and `ElementStyles` open the same window as `WallStyles`. A style has two blocks of the
model:

- **Model**, for 3D.
- **Plan**, for a plan with its cut on.

`Import` reads a Rhino file into a block. The two blocks must have the same base point.

- With only a model block, a plan shows the cut through it at the cut height.
- With only a plan block, the object shows in plans only.

The plug-in comes with styles made from the furniture objects of OPO's library: bed, chair, desk, shelving, sofa,
storage and table. Their sizes can be set in the style. A tree and a person are offered for elements, if OPO has
them.

## Editing

- One control point, at its position.
- Moving, rotating, scaling, copying, mirroring, undo, saving and units work as for walls. Layers: Furniture and
  Elements.
- Changing a block in Rhino changes every object of that style **(to confirm)**.

## In plans, sections and drawings

As for columns: what is cut is filled, the rest is seen. With a plan block, a plan shows that block instead.

## Later

Styles made with Grasshopper.
