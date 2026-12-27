//! The representation contexts a file's shapes belong to, and a wall's two shapes: its Body (the
//! solid) and its Axis (the drawn line it stands on, the reference its layers are placed from).

use crate::step::{Arg, Writer};
use crate::{point, product_definition};

/// The sub-contexts of the file's model context.
#[derive(Clone, Copy)]
pub(crate) struct Contexts {
    /// For solids.
    pub(crate) body: u32,
    /// For walls' axis lines.
    pub(crate) axis: u32,
}

/// The Body and Axis sub-contexts of `model`.
pub(crate) fn sub_contexts(w: &mut Writer, model: u32) -> Contexts {
    let mut sub = |identifier: &str, view: &'static str| {
        w.add(
            "IFCGEOMETRICREPRESENTATIONSUBCONTEXT",
            &[
                Arg::Text(identifier.into()),
                Arg::Text("Model".into()),
                Arg::Derived,
                Arg::Derived,
                Arg::Derived,
                Arg::Derived,
                Arg::Ref(model),
                Arg::Nil,
                Arg::Enum(view),
                Arg::Nil,
            ],
        )
    };
    Contexts {
        body: sub("Body", "MODEL_VIEW"),
        axis: sub("Axis", "GRAPH_VIEW"),
    }
}

/// One representation of a shape in `context`, holding one item.
pub(crate) fn representation(
    w: &mut Writer,
    context: u32,
    identifier: &str,
    kind: &str,
    item: u32,
) -> u32 {
    w.add(
        "IFCSHAPEREPRESENTATION",
        &[
            Arg::Ref(context),
            Arg::Text(identifier.into()),
            Arg::Text(kind.into()),
            Arg::List(vec![Arg::Ref(item)]),
        ],
    )
}

/// A wall whose body is a tessellation (see `Faces`): as [`wall_shape`], with its faces as the body.
pub(crate) fn faceted_wall_shape(
    w: &mut Writer,
    contexts: Contexts,
    faces: u32,
    length: f64,
) -> u32 {
    let ends = [[0.0, 0.0], [length, 0.0]].map(|p| Arg::Ref(point(w, &p)));
    let line = w.add("IFCPOLYLINE", &[Arg::List(ends.to_vec())]);
    let axis = representation(w, contexts.axis, "Axis", "Curve2D", line);
    let body = representation(w, contexts.body, "Body", "Tessellation", faces);
    product_definition(w, &[axis, body])
}

/// A wall's shape: its axis, a line `length` long along the wall's own x, and its body.
pub(crate) fn wall_shape(w: &mut Writer, contexts: Contexts, body: u32, length: f64) -> u32 {
    let ends = [[0.0, 0.0], [length, 0.0]].map(|p| Arg::Ref(point(w, &p)));
    let line = w.add("IFCPOLYLINE", &[Arg::List(ends.to_vec())]);
    let axis = representation(w, contexts.axis, "Axis", "Curve2D", line);
    let body = representation(w, contexts.body, "Body", "SweptSolid", body);
    product_definition(w, &[axis, body])
}
