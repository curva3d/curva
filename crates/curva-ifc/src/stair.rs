//! A stair (IfcStair): where it stands, the side profile of a straight flight extruded across its
//! width, and `Pset_StairCommon` with its risers and treads.

use crate::contexts::{Contexts, representation};
use crate::solid::{product_placement, solid_shape};
use crate::step::{Arg, Writer};
use crate::{Ids, axis3, direction, local_placement, point, product_definition};
use curva_kernel::Body;

/// A stair.
#[derive(Clone)]
pub struct Stair {
    /// The stair's name.
    pub name: String,
    /// IFC's name for what it is, such as `STRAIGHT_RUN_STAIR`.
    pub predefined: String,
    /// Where its first riser stands: in plan, in millimetres, and its bottom above the storey.
    pub origin: [f64; 3],
    /// The angle of its first flight in plan, in radians.
    pub angle: f64,
    /// Its width, in millimetres.
    pub width: f64,
    /// The side of a straight flight: points along its run and up, in millimetres, in order round
    /// the profile. `None` writes the stair with no shape.
    pub profile: Option<Vec<[f64; 2]>>,
    /// How many risers it has.
    pub risers: u32,
    /// How many treads it has.
    pub treads: u32,
    /// The height of each riser, in millimetres.
    pub riser_height: f64,
    /// The length of each tread, in millimetres.
    pub tread_length: f64,
    /// The built solids, in millimetres, of a stair with no straight side (a turn): they are its
    /// body. Empty for a straight stair, whose side is its shape.
    pub parts: Vec<Body>,
}

/// Writes the stairs of one storey and returns them, for the storey to contain.
pub(crate) fn write_stairs(
    w: &mut Writer,
    ids: &mut Ids,
    stairs: &[Stair],
    contexts: Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    stairs
        .iter()
        .map(|stair| {
            let id = write_stair(w, ids, stair, contexts, storey_placement);
            common(w, ids, stair, id);
            id
        })
        .collect()
}

/// The stair itself: placed at its first riser, turned along its flight.
fn write_stair(
    w: &mut Writer,
    ids: &mut Ids,
    stair: &Stair,
    contexts: Contexts,
    storey_placement: u32,
) -> u32 {
    let by_parts = stair.profile.is_none() && !stair.parts.is_empty();
    let placement = if by_parts {
        product_placement(w, storey_placement, [0.0; 3])
    } else {
        let frame = axis3(w, stair.origin, [stair.angle.cos(), stair.angle.sin(), 0.0]);
        local_placement(w, Some(storey_placement), frame)
    };
    let shape = if by_parts {
        let reps: Vec<u32> = stair
            .parts
            .iter()
            .filter_map(|body| solid_shape(w, contexts, body, 1.0).ok())
            .collect();
        Some(product_definition(w, &reps))
    } else {
        stair.profile.as_ref().map(|profile| {
            let mut ring: Vec<Arg> = profile.iter().map(|p| Arg::Ref(point(w, p))).collect();
            if let Some(first) = ring.first().cloned() {
                ring.push(first);
            }
            let curve = w.add("IFCPOLYLINE", &[Arg::List(ring)]);
            let area = w.add(
                "IFCARBITRARYCLOSEDPROFILEDEF",
                &[Arg::Enum("AREA"), Arg::Nil, Arg::Ref(curve)],
            );
            // The profile's x is along the flight and its y up; it is extruded across the width, from
            // one side, so the position faces -y with x along the flight.
            let at = point(w, &[0.0, stair.width / 2.0, 0.0]);
            let across = direction(w, &[0.0, -1.0, 0.0]);
            let along = direction(w, &[1.0, 0.0, 0.0]);
            let position = w.add(
                "IFCAXIS2PLACEMENT3D",
                &[Arg::Ref(at), Arg::Ref(across), Arg::Ref(along)],
            );
            let extrusion = direction(w, &[0.0, 0.0, 1.0]);
            let solid = w.add(
                "IFCEXTRUDEDAREASOLID",
                &[
                    Arg::Ref(area),
                    Arg::Ref(position),
                    Arg::Ref(extrusion),
                    Arg::Real(stair.width),
                ],
            );
            let body = representation(w, contexts.body, "Body", "SweptSolid", solid);
            product_definition(w, &[body])
        })
    };
    let g = ids.next();
    w.add(
        "IFCSTAIR",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(stair.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            shape.map_or(Arg::Nil, Arg::Ref),
            Arg::Nil,
            Arg::Enum(predefined(&stair.predefined)),
        ],
    )
}

/// IFC's own names for what a stair is; anything else is written as not defined.
fn predefined(name: &str) -> &'static str {
    [
        "STRAIGHT_RUN_STAIR",
        "TWO_STRAIGHT_RUN_STAIR",
        "QUARTER_WINDING_STAIR",
        "QUARTER_TURN_STAIR",
        "HALF_WINDING_STAIR",
        "HALF_TURN_STAIR",
        "TWO_QUARTER_WINDING_STAIR",
        "TWO_QUARTER_TURN_STAIR",
        "CURVED_RUN_STAIR",
        "SPIRAL_STAIR",
    ]
    .into_iter()
    .find(|known| known.eq_ignore_ascii_case(name))
    .unwrap_or("NOTDEFINED")
}

/// `Pset_StairCommon`: the numbers of risers and treads, and their sizes.
fn common(w: &mut Writer, ids: &mut Ids, stair: &Stair, id: u32) {
    let mut single = |name: &str, value: Arg| {
        Arg::Ref(w.add(
            "IFCPROPERTYSINGLEVALUE",
            &[Arg::Text(name.to_owned()), Arg::Nil, value, Arg::Nil],
        ))
    };
    let properties = vec![
        single(
            "NumberOfRiser",
            Arg::Typed("IFCINTEGER", Box::new(Arg::Int(i64::from(stair.risers)))),
        ),
        single(
            "NumberOfTreads",
            Arg::Typed("IFCINTEGER", Box::new(Arg::Int(i64::from(stair.treads)))),
        ),
        single(
            "RiserHeight",
            Arg::Typed(
                "IFCPOSITIVELENGTHMEASURE",
                Box::new(Arg::Real(stair.riser_height)),
            ),
        ),
        single(
            "TreadLength",
            Arg::Typed(
                "IFCPOSITIVELENGTHMEASURE",
                Box::new(Arg::Real(stair.tread_length)),
            ),
        ),
    ];
    let set_id = ids.next();
    let set = w.add(
        "IFCPROPERTYSET",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text("Pset_StairCommon".to_owned()),
            Arg::Nil,
            Arg::List(properties),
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
    use crate::{Storey, storeys_view_with_stairs};

    #[test]
    fn a_stair_is_written_with_its_profile_and_properties() {
        let storey = Storey {
            name: "Ground floor",
            elevation: 0.0,
            walls: &[],
        };
        let stair = Stair {
            name: "Stair 1".into(),
            predefined: "STRAIGHT_RUN_STAIR".into(),
            origin: [0.0, 0.0, 0.0],
            angle: 0.0,
            width: 1000.0,
            profile: Some(vec![[0.0, 0.0], [2000.0, 1000.0], [2000.0, 0.0]]),
            risers: 17,
            treads: 16,
            riser_height: 176.5,
            tread_length: 281.0,
            parts: Vec::new(),
        };
        let text = storeys_view_with_stairs(
            "House",
            "2026-12-20T00:00:00",
            &[storey],
            &[],
            &[vec![stair]],
        );
        assert!(text.contains("=IFCSTAIR("), "{text}");
        assert!(text.contains(".STRAIGHT_RUN_STAIR."), "{text}");
        assert!(text.contains("IFCEXTRUDEDAREASOLID("), "{text}");
        assert!(text.contains("'Pset_StairCommon'"), "{text}");
        assert!(text.contains("IFCINTEGER(17)"), "{text}");
    }
}
