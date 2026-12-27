# OPO objects built into Curva

- `IfcWall/object.ifcx`: the OPO library's wall (class template `IfcWall`), built with `opo
  generate` from `opo-format/library` at a97f75c with `opo-rs` at 8de6420. CC0-1.0 (the library's
  `REUSE.toml`). Built in so walls work with no library installed (architecture §10b).

The OPO engine loads objects only from a folder, so the crate writes these to a cache folder
the first time they are needed.
- `door-single-swing/object.ifcx`: the OPO library's single swing door, built with `opo build`
  from `opo-format/library` at a97f75c with `opo-rs` at 8de6420. CC0-1.0. Its size layers
  (`layers/sizes-*.ifcx`) are not built in yet.
- `IfcWall/layers/types-examples.ifcx`: five example wall types (the Type option of Wall, WallRectangle
  and WallFromCurves), from the same library at a97f75c. CC0-1.0. Read as values, not built as an object.
- `window-casement/object.ifcx`: the OPO library's casement and tilt-turn window, built with
  `opo build` from `opo-format/library` at a97f75c with `opo-rs` at 8de6420. CC0-1.0. Its rule
  set layers are not built in.
- `IfcSlab/object.ifcx`: the OPO library's slab (class template `IfcSlab`), built with `opo
  generate` from `opo-format/library` at a97f75c with `opo-rs` at 8de6420. CC0-1.0. Its example
  slab types are not built in.
- `stairs/library/objects/{stair-straight,stair-l-shaped,stair-walkline,railing-guard}/object.ifcx`: the
  OPO library's three stairs and the railing they nest, built with `opo build` from
  `opo-format/library` at 03b50de (the `IfcStair` and `IfcStairFlight` class templates made first with `opo generate`)
  with `opo-rs` at 8de6420. CC0-1.0. They share one library folder, since a stair names its railing by
  its place in the library. Their rule set layers (`layers/`) are not built in.
- `stairs/library/objects/stair-spiral/object.ifcx`: the OPO library's spiral stair, version 0.4.0, built with
  `opo build` from `opo-format/library` at b9395ac with `opo-rs` at 5e326b4 (opo-cli 0.6.1). CC0-1.0. Loaded
  with the pinned engine (40709fd) and tested to make a solid with its defaults. Its rule set layers are not
  built in, and the commands do not place it yet.

Newer OPO library objects, built beside the ones above and not used yet (the owners decide when to switch), with `opo build` from `opo-format/library` at origin/main 9df6e36 and `opo-rs` at 0.5.0 (88e0885). CC0-1.0:
- `roof-pitched-0.13.1/object.ifcx`: the pitched roof, version 0.13.1 (needs `edge_slopes`).
- `door-single-swing-0.11.1/object.ifcx`: the single swing door, version 0.11.1. Its size layers are not built in, as above.
- `window-casement-0.11.1/object.ifcx`: the casement window, version 0.11.1. Its rule set layers are not built in, as above.
- `wall-block-0.2.0/object.ifcx`: the block wall, version 0.2.0. The library's brick cavity and stud partition walls are also 0.2.0; this is the one named wall-block.
