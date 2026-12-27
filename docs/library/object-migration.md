# Library objects: what an old file keeps when a newer object is bundled

Curva bundles the OPO library's door, window and wall. When a newer version is bundled, a file
saved with the old one must keep its meaning. This page is the mapping, from the library's
`object.yaml` files (door-single-swing and window-casement at library `main`, version 0.11.1; wall
archetype `templates/archetypes/wall.yaml`). The bundled versions are door 0.2.0, window 0.1.0 and
wall 0.1.0.

Values are stored in the object, so the mapping is applied when the object is evaluated, and the
stored values are not rewritten. Every mapping below has a test on an old value set.

## Door (`door-single-swing`, 0.2.0 → 0.11.1)

No input is renamed or removed. 23 are new (`top_shape`, `arch_rise`, `slant_rise`,
`lining_profile_kind`, `casing_profile_kind`, `stop_profile_kind`, `sheet_thickness`, `stile_width`,
`top_rail`, `bottom_rail`, `vision_width`, `vision_height`, `vision_x`, `vision_z`, `muntin_rows`,
`muntin_columns`, `muntin_width`, `glass_thickness`, `leaf_glazing`, `leaf_angle`, `reveal_offset`,
`cut_depth`, `glass_material`).

| Input | Old default | New default | What an old file gets |
|---|---|---|---|
| `fit_gap` | 0.005 | 0 | If absent, 0.005 is supplied, so the old geometry holds |
| `fit_gap_top` | 0.005 | 0 | If absent, 0.005 is supplied |

Test: an old door value set (nominal size only) evaluates to the same frame and leaf as before.

## Window (`window-casement`, 0.1.0 → 0.11.1)

| Input | Old | New | What an old file gets |
|---|---|---|---|
| `sill_projection` | one value, both sides | `inner_sill_projection` and `outer_sill_projection` | the old value is copied to both new inputs, when they are absent |
| `fitting_gap` | default 0.01 | default 0 | If absent, 0.01 is supplied |

The old sill drove both the inside edge (`host.y_min - sill_projection`) and the outside edge
(`host.y_max + sill_projection`) of the sill. Both new inputs default to 0.04, the old default, so
an object with no stored value keeps its sill.

Test: an old value set with `sill_projection` set to 0.10 gives sills of 0.10 on both sides.

## Wall (`IfcWall`, 0.1.0 → archetype)

Adds `join_start` and `join_end`, both default `automatic`. **Not applied yet.** `automatic` may
change the corners of walls built today. Mapping for old walls would be `none`, which is the
behaviour they have now. This needs a decision before it is taken.

## Slab (`IfcSlab`, 0.1.0)

Not compared yet.

## Why the mapping is applied on evaluation

Curva evaluates an object from its stored values each time. A mapping on evaluation keeps every
file as it was saved, and a new value a user sets later is used as it is. A migration that
rewrote the stored values would lose that.
