# Walls in an hour: what works on main, in mm and in m

Checked on origin/main (read in the code, not run). Units: OPO stores wall values in metres, and
the wall code works in millimetres; `WallSettings::values` writes height as
`height / MM` (metres), and `from_values` reads it back with `* MM`, so the round trip is
consistent. The Wall command reads its Height option in the model's unit and converts it with
`* unit` to millimetres (`wall.rs` ~line 200). Layers keep thickness in metres (`wall_from_solid.rs`
`thickness * unit / 1000`).

| Step | On main | Evidence | Status |
|---|---|---|---|
| Draw a chain | One style for the whole command (the Type option) | `wall.rs` `with_type` | works for one style |
| Chain with mixed styles | Not possible in one command; each Wall call takes one Type | `wall.rs` option set | missing |
| Set height of several walls | Only through the new SetValue (check/edit-many); typed numbers are not unit-converted | `set_value.rs` `typed_value` on check/edit-many | **wrong in a mm model** (see below) |
| Set thickness of several walls | Thickness is in the wall type's layers; no per-wall change | `walls.rs` `WallSettings` has no thickness | missing |
| Move a wall with its doors and joins | Generic Move on an OPO object | not traced | unsure |
| Copy to another level | Generic Copy; not traced whether the copy's `level` changes | `copy.rs` | unsure |
| Trim a wall | The everyday Trim picks and cuts only curves (`support.rs` `curve_at`, `curves_of`; `shape.rs` `curve()` is None for `Opo`). **WallTrim** on check/walls-cases trims a wall's end at a wall or line (`wall_corner.rs` `trim_of`, `move_end`) | main; walls-cases | **missing in Trim**, present as WallTrim on walls-cases |
| Split a wall | Split works on curves only; no wall split on main or on the branches read | `edit/split.rs` | **missing** |
| Extend a wall | **WallExtendTo** on check/walls-cases (`wall_corner.rs` `extend_of`); the everyday Extend is still curves only | walls-cases | branch, not wired into Extend |
| Flip a wall | Not a command on main | `architecture/mod.rs` lists Wall, WallRectangle, WallSetPath, WallFromCurves | missing on main; Flip (#1485) is on a branch, not read here |
| Match properties | MatchProperties exists; whether it copies a wall's type is not traced | `organise/match_properties.rs` | unsure |

## Found and not yet fixed (the SetValue unit bug is fixed on check/edit-many, ce6fa9a4)

1. **check/edit-many, SetValue, a wrong unit (mm/m mix-up).** `typed_value` stores a typed number
   as it is typed. A height stored in metres, typed as `3` in a mm model, is stored as 3 m; typed
   as `3000` it is stored as 3000 m. Length keys need the model's unit conversion, as the
   several-objects panel does through `Measure` for keys that have a declared kind. Built-in keys
   such as `unconnected_height` have no declared kind, so they go through the text path. Fix:
   convert by the key's unit, or refuse a typed number for a key with no declared unit.

2. **Trim, split and cutting a wall (missing).** One root cause: `Shape::curve()` returns None for
   `Opo`, so every curve command skips walls. A fix needs the wall's path curve (its `PATH` input)
   to be picked and cut, and each piece to get the wall's values, its level and its doors
   re-placed along it. This is a feature, not a patch.

## Not checked in this pass

Move with doors and joins, copy to another level, and match properties are listed as unsure. They
need a trace through `ChangingTests`-style tests on main, which are not in this tree.
