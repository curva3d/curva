//! A stair (IfcStair): where it stands, its flights and landings as parts of it (IfcStairFlight
//! and IfcSlab, each with its own shape), and `Pset_StairCommon` with its risers and treads. A
//! stair with no parts is written with the side profile of a straight flight, if it has one.

use crate::contexts::{Contexts, representation};
use crate::solid::{product_placement, solid_shape};
use crate::step::{Arg, Writer};
use crate::{Ids, axis3, direction, local_placement, point, product_definition, relate};
use curva_kernel::Body;

/// One solid of a stair, in millimetres in the stair's own frame: its first riser at the origin,
/// its flight along x.
#[derive(Clone)]
pub enum StairPart {
    /// A flight of steps, with IFC's name for its form, such as `STRAIGHT` or `WINDER`.
    Flight {
        /// IfcStairFlightTypeEnum's name for the flight.
        form: String,
        /// The flight's solid.
        body: Body,
    },
    /// A landing, written as a slab.
    Landing(Body),
}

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
    /// The stair's flights and landings, each a part of it. Empty when it has none.
    pub parts: Vec<StairPart>,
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
            let (id, placement) = write_stair(w, ids, stair, contexts, storey_placement);
            common(w, ids, stair, id);
            write_parts(w, ids, stair, contexts, placement, id);
            id
        })
        .collect()
}

/// Writes each part of `stair` as a part of the stair (IfcRelAggregates), placed in the stair's
/// own frame. A part whose body cannot be meshed is left out.
fn write_parts(
    w: &mut Writer,
    ids: &mut Ids,
    stair: &Stair,
    contexts: Contexts,
    placement: u32,
    stair_id: u32,
) {
    let mut written = Vec::new();
    for part in &stair.parts {
        let (body, flight, form) = match part {
            StairPart::Flight { form, body } => (body, true, form.as_str()),
            StairPart::Landing(body) => (body, false, "NOTDEFINED"),
        };
        let Ok(rep) = solid_shape(w, contexts, body, 1.0) else {
            continue;
        };
        let at = product_placement(w, placement, [0.0; 3]);
        let shape = product_definition(w, &[rep]);
        let g = ids.next();
        let name = Arg::Text(format!("{} part", stair.name));
        let id = if flight {
            w.add(
                "IFCSTAIRFLIGHT",
                &[
                    Arg::Text(g),
                    Arg::Nil,
                    name,
                    Arg::Nil,
                    Arg::Nil,
                    Arg::Ref(at),
                    Arg::Ref(shape),
                    Arg::Nil,
                    Arg::Nil,
                    Arg::Nil,
                    Arg::Typed(
                        "IFCPOSITIVELENGTHMEASURE",
                        Box::new(Arg::Real(stair.riser_height)),
                    ),
                    Arg::Typed(
                        "IFCPOSITIVELENGTHMEASURE",
                        Box::new(Arg::Real(stair.tread_length)),
                    ),
                    Arg::Enum(flight_form(form)),
                ],
            )
        } else {
            w.add(
                "IFCSLAB",
                &[
                    Arg::Text(g),
                    Arg::Nil,
                    name,
                    Arg::Nil,
                    Arg::Nil,
                    Arg::Ref(at),
                    Arg::Ref(shape),
                    Arg::Nil,
                    Arg::Enum("LANDING"),
                ],
            )
        };
        written.push(id);
    }
    if !written.is_empty() {
        relate(w, ids, "IFCRELAGGREGATES", stair_id, &written);
    }
}

/// IFC's names for a flight's form; anything else is written as not defined.
fn flight_form(name: &str) -> &'static str {
    [
        "STRAIGHT",
        "WINDER",
        "SPIRAL",
        "CURVED",
        "FREEFORM",
        "NOTDEFINED",
    ]
    .into_iter()
    .find(|known| known.eq_ignore_ascii_case(name))
    .unwrap_or("NOTDEFINED")
}

/// The stair itself: placed at its first riser, turned along its flight. Returns its id and its
/// placement.
fn write_stair(
    w: &mut Writer,
    ids: &mut Ids,
    stair: &Stair,
    contexts: Contexts,
    storey_placement: u32,
) -> (u32, u32) {
    let frame = axis3(w, stair.origin, [stair.angle.cos(), stair.angle.sin(), 0.0]);
    let placement = local_placement(w, Some(storey_placement), frame);
    let shape = stair
        .profile
        .as_ref()
        .filter(|_| stair.parts.is_empty())
        .map(|profile| {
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
        });
    let g = ids.next();
    let id = w.add(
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
    );
    (id, placement)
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

    #[test]
    fn a_stairs_flights_and_landings_are_its_parts_with_their_own_shapes() {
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
            risers: 2,
            treads: 1,
            riser_height: 150.0,
            tread_length: 280.0,
            parts: vec![
                StairPart::Flight {
                    form: "STRAIGHT".into(),
                    body: Body::cuboid([0.0, 0.0, 0.0], [1000.0, 300.0, 150.0]).unwrap(),
                },
                StairPart::Landing(
                    Body::cuboid([1000.0, 0.0, 0.0], [1000.0, 1000.0, 150.0]).unwrap(),
                ),
            ],
        };
        let text = storeys_view_with_stairs(
            "House",
            "2026-12-20T00:00:00",
            &[storey],
            &[],
            &[vec![stair]],
        );
        assert!(text.contains("=IFCSTAIRFLIGHT("), "{text}");
        assert!(text.contains(".STRAIGHT."), "{text}");
        assert!(text.contains(",.LANDING.)"), "{text}");
        assert!(text.contains("=IFCRELAGGREGATES("), "{text}");
        assert!(!text.contains("IFCEXTRUDEDAREASOLID("), "{text}");
    }
}
