//! A wall's shape and material layers in IFC: its Axis, the drawn line its layers are measured
//! from, and its material layer sets. Each material and each layer set is written once per file.

use crate::Ids;
use crate::step::{Arg, Writer};
use std::collections::BTreeMap;

/// One layer of a wall's build-up: its material's name and its thickness, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct WallLayer {
    /// The material's name, such as "plaster".
    pub material: String,
    /// The layer's thickness in millimetres.
    pub thickness: f64,
}

/// The sub-contexts a wall's body and its axis are in, under the model context.
pub(crate) struct Contexts {
    body: u32,
    axis: u32,
}

/// Writes the body and axis sub-contexts once, under `model`: the body as a model view, the axis
/// as a graph view.
pub(crate) fn sub_contexts(w: &mut Writer, model: u32) -> Contexts {
    let sub = |w: &mut Writer, identifier: &str, view: &'static str| {
        w.add(
            "IFCGEOMETRICREPRESENTATIONSUBCONTEXT",
            &[
                Arg::Text(identifier.into()),
                Arg::Text("Model".into()),
                Arg::Nil,
                Arg::Nil,
                Arg::Nil,
                Arg::Nil,
                Arg::Ref(model),
                Arg::Nil,
                Arg::Enum(view),
                Arg::Nil,
            ],
        )
    };
    Contexts {
        body: sub(w, "Body", "MODEL_VIEW"),
        axis: sub(w, "Axis", "GRAPH_VIEW"),
    }
}

/// A wall's shape: its axis, the drawn line from its start to its end (listed first), and its body.
pub(crate) fn wall_shape(w: &mut Writer, contexts: &Contexts, body: u32, length: f64) -> u32 {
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
            Arg::Ref(contexts.axis),
            Arg::Text("Axis".into()),
            Arg::Text("Curve2D".into()),
            Arg::List(vec![Arg::Ref(line)]),
        ],
    );
    let body_rep = w.add(
        "IFCSHAPEREPRESENTATION",
        &[
            Arg::Ref(contexts.body),
            Arg::Text("Body".into()),
            Arg::Text("SweptSolid".into()),
            Arg::List(vec![Arg::Ref(body)]),
        ],
    );
    w.add(
        "IFCPRODUCTDEFINITIONSHAPE",
        &[
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(axis), Arg::Ref(body_rep)]),
        ],
    )
}

/// The materials and layer sets of a file, each written once.
#[derive(Default)]
pub(crate) struct Materials {
    named: BTreeMap<String, u32>,
    sets: BTreeMap<String, (u32, u32)>,
}

impl Materials {
    /// The layer set and its usage for `layers` (front first, on the left of the drawn line). The
    /// set lists them from the right face to the left, along the positive direction of the layer
    /// set usage, centred on the drawn line. Returns the set and the usage.
    pub(crate) fn set_and_usage(&mut self, w: &mut Writer, layers: &[WallLayer]) -> (u32, u32) {
        let key = layers
            .iter()
            .map(|layer| format!("{}|{}", layer.material, layer.thickness))
            .collect::<Vec<_>>()
            .join(";");
        if let Some(found) = self.sets.get(&key) {
            return *found;
        }
        let mut list = Vec::new();
        for layer in layers.iter().rev() {
            let material = self.material(w, &layer.material);
            let item = w.add(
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
            list.push(Arg::Ref(item));
        }
        let set = w.add(
            "IFCMATERIALLAYERSET",
            &[Arg::List(list), Arg::Nil, Arg::Nil],
        );
        let total: f64 = layers.iter().map(|l| l.thickness).sum();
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
        self.sets.insert(key, (set, usage));
        (set, usage)
    }

    fn material(&mut self, w: &mut Writer, name: &str) -> u32 {
        if let Some(&id) = self.named.get(name) {
            return id;
        }
        let id = w.add(
            "IFCMATERIAL",
            &[Arg::Text(name.to_owned()), Arg::Nil, Arg::Nil],
        );
        self.named.insert(name.to_owned(), id);
        id
    }
}

/// Associates `material` (a layer set, or its usage) with `objects` (IFCRELASSOCIATESMATERIAL).
pub(crate) fn relate_material(w: &mut Writer, ids: &mut Ids, objects: &[u32], material: u32) {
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
