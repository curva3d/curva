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
- `curtain-wall/library/objects/`: OPO's stick curtain wall (`curtain-wall-stick`) with the mullion and panel it refers to (`curtain-wall-mullion`, `curtain-wall-panel`), built with `opo build` (folder layout kept so the references resolve) from `opo-format/library` at HEAD (the same pin as IfcWall and IfcSlab in #1394's templates) with the 17ca219 tool. CC0-1.0.

Newer OPO library objects, built beside the ones above and not used yet (the owners decide when to switch), with `opo build` from `opo-format/library` at origin/main 9df6e36 and `opo-rs` at 0.5.0 (88e0885). CC0-1.0:
- `roof-pitched-0.13.1/object.ifcx`: the pitched roof, version 0.13.1 (needs `edge_slopes`).
- `door-single-swing-0.11.1/object.ifcx`: the single swing door, version 0.11.1. Its size layers are not built in, as above.
- `window-casement-0.11.1/object.ifcx`: the casement window, version 0.11.1. Its rule set layers are not built in, as above.
- `wall-block-0.2.0/object.ifcx`: the block wall, version 0.2.0. The library's brick cavity and stud partition walls are also 0.2.0; this is the one named wall-block.
- `IfcSlab-newer/object.ifcx`: the slab with plumb, square or level edge cuts. Built from opo-format/library at commit fd6b251 (22 December 2026), licence CC0-1.0 (OPO format contributors). The present IfcSlab stays in use for existing models.
- `furniture/furniture-*/object.ifcx` (bed, chair, desk, shelving, sofa, storage, table): the OPO library's furniture objects,
  from `opo-format/library` at 4e640e6 (built with the engine of #1394). CC0-1.0. Their default sizes are illustrative and
  not yet checked. Read by `furniture.rs` for the Furniture command's Library option; their plan symbols are not built in yet.
