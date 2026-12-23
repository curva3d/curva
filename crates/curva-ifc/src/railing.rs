//! A railing (IfcRailing): its posts, rails and infill as its shape, its kind as IFC's predefined
//! type, and `Pset_RailingCommon` with its height.

use crate::contexts::Contexts;
use crate::solid::{product_placement, solid_shape};
use crate::step::{Arg, Writer};
use crate::{Ids, product_definition};
use curva_kernel::Body;

/// A railing, in millimetres in the storey it stands on.
#[derive(Clone)]
pub struct Railing {
    /// The railing's name.
    pub name: String,
    /// IFC's name for its kind: `HANDRAIL`, `GUARDRAIL` or `BALUSTRADE`.
    pub predefined: String,
    /// The height of its top rail, in millimetres.
    pub height: f64,
    /// Its solids (posts, rails and infill), in millimetres, in the storey's frame.
    pub parts: Vec<Body>,
}

/// Writes the railings of one storey and returns them, for the storey to contain.
pub(crate) fn write_railings(
    w: &mut Writer,
    ids: &mut Ids,
    railings: &[Railing],
    contexts: Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    railings
        .iter()
        .map(|railing| {
            let placement = product_placement(w, storey_placement, [0.0; 3]);
            let reps: Vec<u32> = railing
                .parts
                .iter()
                .filter_map(|body| solid_shape(w, contexts, body, 1.0).ok())
                .collect();
            let shape = if reps.is_empty() {
                Arg::Nil
            } else {
                Arg::Ref(product_definition(w, &reps))
            };
            let g = ids.next();
            let id = w.add(
                "IFCRAILING",
                &[
                    Arg::Text(g),
                    Arg::Nil,
                    Arg::Text(railing.name.clone()),
                    Arg::Nil,
                    Arg::Nil,
                    Arg::Ref(placement),
                    shape,
                    Arg::Nil,
                    Arg::Enum(predefined(&railing.predefined)),
                ],
            );
            common(w, ids, railing.height, id);
            id
        })
        .collect()
}

/// IFC's names for a railing's kind; anything else is written as not defined.
fn predefined(name: &str) -> &'static str {
    ["HANDRAIL", "GUARDRAIL", "BALUSTRADE"]
        .into_iter()
        .find(|known| known.eq_ignore_ascii_case(name))
        .unwrap_or("NOTDEFINED")
}

/// `Pset_RailingCommon`: the height of the top rail.
fn common(w: &mut Writer, ids: &mut Ids, height: f64, id: u32) {
    let value = Arg::Typed("IFCPOSITIVELENGTHMEASURE", Box::new(Arg::Real(height)));
    let prop = Arg::Ref(w.add(
        "IFCPROPERTYSINGLEVALUE",
        &[Arg::Text("Height".to_owned()), Arg::Nil, value, Arg::Nil],
    ));
    let set_id = ids.next();
    let set = w.add(
        "IFCPROPERTYSET",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text("Pset_RailingCommon".to_owned()),
            Arg::Nil,
            Arg::List(vec![prop]),
        ],
    );
    let g = ids.next();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(id)]),
            Arg::Ref(set),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Storey, storeys_view_with_railings};

    #[test]
    fn a_railing_is_written_with_its_kind_height_and_parts() {
        let storey = Storey {
            name: "Ground floor",
            elevation: 0.0,
            walls: &[],
        };
        let railing = Railing {
            name: "Railing 1".into(),
            predefined: "GUARDRAIL".into(),
            height: 1000.0,
            parts: vec![
                Body::cuboid([0.0, 0.0, 0.0], [50.0, 50.0, 1000.0]).unwrap(),
                Body::cuboid([0.0, 0.0, 950.0], [3000.0, 50.0, 50.0]).unwrap(),
            ],
        };
        let text = storeys_view_with_railings(
            "House",
            "2026-12-23T00:00:00",
            &[storey],
            &[],
            &[vec![railing]],
        );
        assert!(text.contains("=IFCRAILING("), "{text}");
        assert!(text.contains(",.GUARDRAIL.)"), "{text}");
        assert!(text.contains("'Pset_RailingCommon'"), "{text}");
        assert!(text.contains("IFCPOSITIVELENGTHMEASURE(1000"), "{text}");
        // Two parts, each its own shape, all in the railing's representation.
        assert_eq!(
            text.matches("=IFCTRIANGULATEDFACESET(").count(),
            2,
            "{text}"
        );
    }
}
