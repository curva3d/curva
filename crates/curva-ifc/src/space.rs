//! Spaces as IFC: an IFCSPACE, its floor outline extruded to its height, aggregated under its
//! storey, with its name, net floor area and height as quantities.

use crate::contexts::Contexts;
use crate::member::{extrude, outline_profile};
use crate::step::{Arg, Writer};
use crate::{Ids, axis3, local_placement, product_shape, relate};

/// A space to write.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    /// Its name.
    pub name: String,
    /// Its floor outline in plan, in millimetres, measured from its storey, in order.
    pub outline: Vec<[f64; 2]>,
    /// Its height, in millimetres.
    pub height: f64,
    /// Its net floor area, in square metres.
    pub net_floor_area_m2: f64,
}

/// Writes each space on a storey, and aggregates those written under the storey `storey`.
pub(crate) fn write_spaces(
    w: &mut Writer,
    ids: &mut Ids,
    spaces: &[Space],
    contexts: Contexts,
    storey_placement: u32,
    storey: u32,
) {
    let written: Vec<u32> = spaces
        .iter()
        .filter(|s| s.outline.len() >= 3 && s.height > 0.0)
        .map(|s| write_space(w, ids, s, contexts, storey_placement))
        .collect();
    if !written.is_empty() {
        relate(w, ids, "IFCRELAGGREGATES", storey, &written);
    }
}

fn write_space(
    w: &mut Writer,
    ids: &mut Ids,
    space: &Space,
    contexts: Contexts,
    storey_placement: u32,
) -> u32 {
    let frame = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
    let placement = local_placement(w, Some(storey_placement), frame);
    let profile = outline_profile(w, &space.outline, &[]);
    let body = extrude(w, profile, space.height);
    let shape = product_shape(w, contexts.body, body);
    let guid = ids.next();
    let id = w.add(
        "IFCSPACE",
        &[
            Arg::Text(guid),
            Arg::Nil,
            Arg::Text(space.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Text(space.name.clone()),
            Arg::Enum("ELEMENT"),
        ],
    );
    space_quantities(w, ids, space, id);
    id
}

/// The space's net floor area, in square metres, and its height, in millimetres, as one element
/// quantity set given to it.
fn space_quantities(w: &mut Writer, ids: &mut Ids, space: &Space, object: u32) {
    let items = vec![
        Arg::Ref(w.add(
            "IFCQUANTITYAREA",
            &[
                Arg::Text("NetFloorArea".into()),
                Arg::Nil,
                Arg::Nil,
                Arg::Real(space.net_floor_area_m2),
                Arg::Nil,
            ],
        )),
        // Lengths are written in the millimetres the file declares.
        Arg::Ref(w.add(
            "IFCQUANTITYLENGTH",
            &[
                Arg::Text("Height".into()),
                Arg::Nil,
                Arg::Nil,
                Arg::Real(space.height),
                Arg::Nil,
            ],
        )),
    ];
    let set_id = ids.next();
    let set = w.add(
        "IFCELEMENTQUANTITY",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text("Qto_SpaceBaseQuantities".into()),
            Arg::Nil,
            Arg::Nil,
            Arg::List(items),
        ],
    );
    let rel = ids.next();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(rel),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(object)]),
            Arg::Ref(set),
        ],
    );
}
