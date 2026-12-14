//! The layers of a wall type and their use by a wall, written as IFC (IfcMaterialLayerSet,
//! IfcMaterialLayerSetUsage, IfcRelAssociatesMaterial).

use crate::step::{Arg, Writer};
use crate::{Ids, Layer};

/// A layer set of a wall type: one material and one layer per layer, in the given order, and the
/// relation that gives the set to the type (IFCRELASSOCIATESMATERIAL). Returns the set.
pub(crate) fn layer_set(
    w: &mut Writer,
    ids: &mut Ids,
    name: &str,
    wall_type: u32,
    layers: &[Layer],
) -> u32 {
    let mut layer_refs = Vec::new();
    for layer in layers {
        let material = w.add(
            "IFCMATERIAL",
            &[Arg::Text(layer.material.clone()), Arg::Nil, Arg::Nil],
        );
        let id = w.add(
            "IFCMATERIALLAYER",
            &[
                Arg::Ref(material),
                Arg::Real(layer.thickness),
                Arg::Nil,
                Arg::Nil,
                Arg::Nil,
                Arg::Nil,
                Arg::Nil,
            ],
        );
        layer_refs.push(Arg::Ref(id));
    }
    let set = w.add(
        "IFCMATERIALLAYERSET",
        &[Arg::List(layer_refs), Arg::Text(name.to_owned()), Arg::Nil],
    );
    associate_material(w, ids, &[wall_type], set);
    set
}

/// A wall's use of its type's layer set: the layers run along the axis 2 of the wall's placement
/// (its layers' direction, the wall's local Y, which is its left as drawn). The layers run from `offset`
/// toward the right, so the first layer (the front, the left face) lies on the left of the path when
/// `offset` is its front face's distance from the path, to the left. The
/// usage is given to the wall (IFCRELASSOCIATESMATERIAL).
pub(crate) fn layer_set_usage(w: &mut Writer, ids: &mut Ids, set: u32, offset: f64, wall: u32) {
    let usage = w.add(
        "IFCMATERIALLAYERSETUSAGE",
        &[
            Arg::Ref(set),
            Arg::Enum("AXIS2"),
            Arg::Enum("NEGATIVE"),
            Arg::Real(offset),
            Arg::Nil,
        ],
    );
    associate_material(w, ids, &[wall], usage);
}

/// Relates objects to a material or material usage (IFCRELASSOCIATESMATERIAL).
pub(crate) fn associate_material(w: &mut Writer, ids: &mut Ids, objects: &[u32], material: u32) {
    let g = ids.next();
    w.add(
        "IFCRELASSOCIATESMATERIAL",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(objects.iter().map(|&o| Arg::Ref(o)).collect()),
            Arg::Ref(material),
        ],
    );
}
