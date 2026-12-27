# IFC by kind: what main writes today

Read on `main` (b26927e1e): `crates/curva-architecture/src/ifc.rs` (`exported`, `export`),
`ifc_slabs.rs`, `ifc_storeys.rs`, and `crates/curva-ifc/src`. The writer emits IFC4X3 (`IFC4X3_ADD2`).
Anything that is not a wall, slab, door or window is left out, with a line in the export's
`left_out` list. There are no proxies (`IFCBUILDINGELEMENTPROXY`) on main.

| Kind | Object type on main | Written as | Real or proxy | In its storey | Name | Type | Material layers | Base quantities |
|---|---|---|---|---|---|---|---|---|
| Wall | `IfcWall` (path in `PATH`) | `IFCWALL` | real | yes, by level | from the object | one `IFCWALLTYPE` per wall type name | `IFCMATERIALLAYERSET` (+ usage) | none |
| Slab | `IfcSlab` | `IFCSLAB` | real | yes, by level | from the object | `IFCSLABTYPE` | `IFCMATERIALLAYERSET` (+ usage) | none |
| Slab with holes | `IfcSlab`, holes as `hole n` inputs | `IFCSLAB` with the holes in its profile (`IFCARBITRARYPROFILEDEFWITHVOIDS`) | real | yes | from the object | `IFCSLABTYPE` | as the slab | none |
| Door | `door-single-swing` | `IFCDOOR` | real | yes, in its wall | from the object | `IFCDOORTYPE` | none | none |
| Window | `window-casement` | `IFCWINDOW` | real | yes, in its wall | from the object | `IFCWINDOWTYPE` | none | none |
| Opening for a door or window | in its wall | `IFCOPENINGELEMENT`, `IFCRELVOIDSELEMENT`, `IFCRELFILLSELEMENT` | real | in the wall's storey | none | none | none | none |
| Column | not an object type on main (on `check/members-library`, type `IfcColumn`) | left out | none | n/a | n/a | n/a | n/a | n/a |
| Beam | not on main (`IfcBeam` on the members branches) | left out | none | n/a | n/a | n/a | n/a | n/a |
| Roof | not on main (`IfcRoof` on `check/roof-name` and the roof branches) | left out | none | n/a | n/a | n/a | n/a | n/a |
| Stair | `stair-flight` (only a test uses it) | left out | none | n/a | n/a | n/a | n/a | n/a |
| Railing | not on main | left out | none | n/a | n/a | n/a | n/a | n/a |
| Curtain wall | not on main | left out | none | n/a | n/a | n/a | n/a | n/a |
| Room (space) | not on main | left out | none | n/a | n/a | n/a | n/a | n/a |
| Furniture | not on main | left out | none | n/a | n/a | n/a | n/a | n/a |

Base quantities (`IFCELEMENTQUANTITY`) are not written for any kind. Property sets exist in
`crates/curva-ifc/src/psets.rs`; which kinds use them was not checked.

## What is missing

1. Writers for `IfcColumn`, `IfcBeam`, `IfcRoof`, `IfcStair`, `IfcRailing`, `IfcCurtainWall`,
   `IfcSpace` and `IfcFurniture`, matched by the class each object carries (its object type).
   Columns and beams belong to the members work (`Fix mesh and SubD`), so they are left to that branch.
2. Base quantities for walls and slabs, from their geometry.
3. A check with IfcOpenShell once the writers reach main.

The class table is in `crates/curva-architecture/src/ifc_kinds.rs`.

## On check/members-stack-main (bf552a683)

The members stack adds two things the audit above did not have. Columns and beams are written
for real (`IFCCOLUMN`, `IFCBEAM`, from `ifc_members.rs` and `member.rs`), with their quantities.
A drawn body that is not a kind of its own is written as an `IFCBUILDINGELEMENTPROXY` through
`write_proxies`. So on that base the proxy path exists; on main it does not.

This branch adds `Proxy::entity`: a proxy with an entity writes that entity instead of the
proxy. `crates/curva-ifc/src/kinds.rs` holds the entity for each kind that has the proxy's nine
attributes (roof, stair, railing, curtain wall, furniture). No kind yet hands the writer a body:
a roof's geometry lives in its own module, and the other kinds have no object type on any base.
So their objects are still left out, with the line in `left_out`, until each kind provides its
body. `IfcSpace` is not in the table: it has attributes of its own.
