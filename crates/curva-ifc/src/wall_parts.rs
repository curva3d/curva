//! A wall's shape and material layers in IFC: its Axis, the drawn line its layers are measured from,
//! and its material layer set usage.

use crate::step::{Arg, Writer};
use crate::{Ids, Wall};

/// One layer of a wall's build-up: its material's name and its thickness, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct WallLayer {
    /// The material's name, such as "plaster".
    pub material: String,
    /// The layer's thickness in millimetres.
    pub thickness: f64,
}

/// A wall's shape: its body, and its axis, the drawn line from its start to its end, which is the
/// reference line its layers are measured from.
pub(crate) fn wall_shape(w: &mut Writer, context: u32, body: u32, length: f64) -> u32 {
    let body_rep = w.add(
        "IFCSHAPEREPRESENTATION",
        &[
            Arg::Ref(context),
            Arg::Text("Body".into()),
            Arg::Text("SweptSolid".into()),
            Arg::List(vec![Arg::Ref(body)]),
        ],
    );
    let start = w.add(
        "IFCCARTESIANPOINT",
        &[Arg::List(vec![Arg::Real(0.0), Arg::Real(0.0)])],
    );
    let end = w.add(
        "IFCCARTESIANPOINT",
        &[Arg::List(vec![Arg::Real(length), Arg::Real(0.0)])],
    );
    let line = w.add(
        "IFCPOLYLINE",
        &[Arg::List(vec![Arg::Ref(start), Arg::Ref(end)])],
    );
    let axis = w.add(
        "IFCSHAPEREPRESENTATION",
        &[
            Arg::Ref(context),
            Arg::Text("Axis".into()),
            Arg::Text("Curve2D".into()),
            Arg::List(vec![Arg::Ref(line)]),
        ],
    );
    w.add(
        "IFCPRODUCTDEFINITIONSHAPE",
        &[
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(body_rep), Arg::Ref(axis)]),
        ],
    )
}

/// A wall's material layer set usage, associated with the wall: its layers in the order of the
/// positive direction across the wall (from its right face to its left, since the drawn layers run
/// left to right), centred on the drawn line.
pub(crate) fn material_layers(w: &mut Writer, ids: &mut Ids, wall: &Wall, wall_id: u32) {
    let total: f64 = wall.layers.iter().map(|l| l.thickness).sum();
    let layers: Vec<Arg> = wall
        .layers
        .iter()
        .rev()
        .map(|layer| {
            let material = w.add(
                "IFCMATERIAL",
                &[Arg::Text(layer.material.clone()), Arg::Nil, Arg::Nil],
            );
            Arg::Ref(w.add(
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
            ))
        })
        .collect();
    let set = w.add(
        "IFCMATERIALLAYERSET",
        &[Arg::List(layers), Arg::Nil, Arg::Nil],
    );
    let usage = w.add(
        "IFCMATERIALLAYERSETUSAGE",
        &[
            Arg::Ref(set),
            Arg::Enum("AXIS2"),
            Arg::Enum("POSITIVE"),
            Arg::Real(-total / 2.0),
            Arg::Nil,
        ],
    );
    let g = ids.next();
    w.add(
        "IFCRELASSOCIATESMATERIAL",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(wall_id)]),
            Arg::Ref(usage),
        ],
    );
}
