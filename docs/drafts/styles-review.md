# Styles, by reading

Branch `check/styles-daily`, from `check/walls-family` (bd43a60e5), with the two parse fixes.
Done by reading the code only. Nothing is compiled or run here.

## What exists

- **View styles** (`curva-document/src/style/`): how a view draws the model. `ViewStyle` holds
  each kind's faces and edges (`FacedKind`: NURBS, mesh, SubD), the drawings a style makes of
  plans and sections (`Drawings`), and the cut and hidden-line rules. A model keeps the styles
  its views use (`kept.rs`); a user library keeps one `.curvastyle` file per style (`library.rs`);
  text files can be read and written (`file.rs`); a part can be reset to the style it was copied
  from (`reset.rs`); built-in styles cannot be changed, only copied (`builtin.rs`). The Style
  panel keeps its own undo (`kept.rs`).
- **Wall types** (`curva-architecture/src/wall_types.rs`): five example types from an asset file,
  each a set of values (layers, `is_external`, `load_bearing`, `location_line`), plus the
  default, which sets none.
- **A `style` value** on architecture objects, kept when an object changes kind (`kinds.rs`,
  `KEPT`). Nothing writes it.

## Item by item

| # | Item | What the code does | What an architect expects | Status |
|---|---|---|---|---|
| 1 | Make a style from an object | No architectural style exists. | A named style taken from one object's attributes. | Missing |
| 2 | Duplicate, rename | View styles: copied from a built-in or a model style; a library file is named by its style, so renaming a file changes nothing. Architecture: none. | Duplicate and rename a building style. | View side only |
| 3 | Change a layer's thickness, every member follows | Each wall keeps its own `layers` value. Changing one wall does not reach another. | Change the style once; every wall of it follows. | Missing |
| 4 | An object's own typed value keeps it | Holds, because each object keeps its own values, but there is no style for the value to differ from. | An own value stays when its style changes. | Trivial until styles exist |
| 5 | Put an object back to its style | No style reference to return to. | Reset the object to its style. | Missing |
| 6 | Delete a style in use: refused, with the count, offer another to move them to | No style to delete. | Refuse with the count of objects; offer another style to move them to. | Missing |
| 7 | Remove unused styles | None for buildings. | Remove the styles no object uses. | Missing |
| 8 | Bring styles over from another file | View styles: yes, from `.curvastyle` text. Buildings: no. | Import a building style from another file. | View side only |
| 9 | Two files, same name, different layers | Not read for view styles. Not applicable to building styles, which do not exist. | Import keeps both, or asks. | Not read |
| 10 | Undo of each | View styles: outside the document's undo, as `kept.rs` says. Nothing for buildings. | Each change is one undo step. | Partly |
| 11 | Plan hatches and line weights follow | View styles set the plan's drawings. A wall's layer hatches do not follow any style. | A layer's hatch follows its wall's style. | Partly |
| 12 | Schedules by style | Schedules have no style field (`schedule.rs` has no style column). | List objects by style. | Missing |

## The Type option is a copy

The Wall command's `Type` option (`commands/architecture/wall.rs`) applies a type when a wall is
drawn: its values are copied onto the new wall (`values.extend`, then `clone_from`). The wall
keeps no reference to its type, so a later change to the type, or to the wall's layers, is not
seen by the other walls drawn with it. This is the reason item 3 is missing, and it is the one
place where a building "type" exists.

## What would fix it

There is no difference to fix with a test yet, because the behaviour is absent. Building a
style needs a decision first:

1. A spec for building styles, from the VisualARQ notes in
   `docs/commands/visualarq-tests/behaviour/31-style-attributes.md` and its neighbours.
2. A first slice: a style record in the document (name and values, including per-layer values),
   walls and slabs that name a style and take its values when built, and delete refused with the
   count and an offer to move the objects to another style.
3. Then library import, undo, plan hatches by layer and schedules by style.

The view-style side (items 2, 8, 10 and 11) is in place and can be reviewed separately.
