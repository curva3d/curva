//! A slab (IfcSlab): its outline and holes extruded up by the thickness of its layers, with the
//! layer set of its type and `Pset_SlabCommon`.

use std::collections::BTreeMap;

use crate::contexts::{Contexts, representation};
use crate::layers::{associate_material, layer_set};
use crate::psets::property_set;
use crate::step::{Arg, Writer};
use crate::{
    Ids, Layer, axis3, direction, local_placement, point, product_definition, relate_by_type,
    type_object,
};

/// A floor or roof slab, flat.
#[derive(Clone, Debug, PartialEq)]
pub struct Slab {
    /// The slab's name.
    pub name: String,
    /// The slab type it is of; slabs with the same type name share one IFCSLABTYPE.
    pub type_name: String,
    /// The corners of its outline in plan, in millimetres, the last not repeating the first.
    pub outline: Vec<[f64; 2]>,
    /// The corners of each hole through it.
    pub holes: Vec<Vec<[f64; 2]>>,
    /// The height of its underside above the storey.
    pub bottom: f64,
    /// Its layers, from the top down; it is as thick as they are together.
    pub layers: Vec<Layer>,
    /// What it is in IFC's list, such as `FLOOR` or `ROOF`.
    pub predefined: String,
    /// Whether it is external; `None` writes nothing.
    pub is_external: Option<bool>,
    /// Whether it bears load; `None` writes nothing.
    pub load_bearing: Option<bool>,
}

/// Each slab type written so far: its IFCSLABTYPE and, when it has layers, their set.
pub(crate) type SlabTypes<'a> = BTreeMap<&'a str, (u32, Option<u32>)>;

/// Writes the slabs of one storey and returns them, for the storey to contain.
pub(crate) fn write_slabs<'a>(
    w: &mut Writer,
    ids: &mut Ids,
    types: &mut SlabTypes<'a>,
    slabs: &'a [Slab],
    contexts: Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    let mut written = Vec::new();
    for slab in slabs {
        let (slab_type, set) = *types.entry(slab.type_name.as_str()).or_insert_with(|| {
            let kind = [Arg::Enum(predefined(&slab.predefined))];
            let typ = type_object(w, ids, "IFCSLABTYPE", &slab.type_name, &kind);
            let set = (!slab.layers.is_empty())
                .then(|| layer_set(w, ids, &slab.type_name, typ, &slab.layers));
            (typ, set)
        });
        let id = write_slab(w, ids, slab, contexts, storey_placement);
        relate_by_type(w, ids, &[id], slab_type);
        if let Some(set) = set {
            usage(w, ids, set, thickness(slab), id);
        }
        let flags: Vec<(&str, bool)> = [
            ("IsExternal", slab.is_external),
            ("LoadBearing", slab.load_bearing),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
        .collect();
        if !flags.is_empty() {
            property_set(w, ids, "Pset_SlabCommon", &flags, &[id]);
        }
        written.push(id);
    }
    written
}

fn thickness(slab: &Slab) -> f64 {
    slab.layers.iter().map(|l| l.thickness).sum()
}

/// The slab itself: its outline at the height of its underside, extruded up.
fn write_slab(
    w: &mut Writer,
    ids: &mut Ids,
    slab: &Slab,
    contexts: Contexts,
    storey_placement: u32,
) -> u32 {
    let frame = axis3(w, [0.0, 0.0, slab.bottom], [1.0, 0.0, 0.0]);
    let placement = local_placement(w, Some(storey_placement), frame);
    let outer = closed(w, &slab.outline);
    let profile = if slab.holes.is_empty() {
        w.add(
            "IFCARBITRARYCLOSEDPROFILEDEF",
            &[Arg::Enum("AREA"), Arg::Nil, Arg::Ref(outer)],
        )
    } else {
        let inner: Vec<Arg> = slab
            .holes
            .iter()
            .map(|hole| Arg::Ref(closed(w, hole)))
            .collect();
        w.add(
            "IFCARBITRARYPROFILEDEFWITHVOIDS",
            &[
                Arg::Enum("AREA"),
                Arg::Nil,
                Arg::Ref(outer),
                Arg::List(inner),
            ],
        )
    };
    let origin = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
    let up = direction(w, &[0.0, 0.0, 1.0]);
    let solid = w.add(
        "IFCEXTRUDEDAREASOLID",
        &[
            Arg::Ref(profile),
            Arg::Ref(origin),
            Arg::Ref(up),
            Arg::Real(thickness(slab)),
        ],
    );
    let body = representation(w, contexts.body, "Body", "SweptSolid", solid);
    let shape = product_definition(w, &[body]);
    let g = ids.next();
    w.add(
        "IFCSLAB",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(slab.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Enum(predefined(&slab.predefined)),
        ],
    )
}

/// IFC's own names for what a slab is; anything else is written as a floor.
fn predefined(name: &str) -> &'static str {
    ["ROOF", "LANDING", "BASESLAB", "PAVING", "NOTDEFINED"]
        .into_iter()
        .find(|known| known.eq_ignore_ascii_case(name))
        .unwrap_or("FLOOR")
}

/// A closed polyline through the corners.
fn closed(w: &mut Writer, corners: &[[f64; 2]]) -> u32 {
    let mut points: Vec<Arg> = corners.iter().map(|p| Arg::Ref(point(w, p))).collect();
    if let Some(first) = points.first().cloned() {
        points.push(first);
    }
    w.add("IFCPOLYLINE", &[Arg::List(points)])
}

/// The slab's use of its type's layers: up and down, from the top face `offset` above its
/// placement downward.
fn usage(w: &mut Writer, ids: &mut Ids, set: u32, offset: f64, slab: u32) {
    let usage = w.add(
        "IFCMATERIALLAYERSETUSAGE",
        &[
            Arg::Ref(set),
            Arg::Enum("AXIS3"),
            Arg::Enum("NEGATIVE"),
            Arg::Real(offset),
            Arg::Nil,
        ],
    );
    associate_material(w, ids, &[slab], usage);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Storey, storeys_view_with_slabs};

    #[test]
    fn a_slab_is_written_with_its_hole_layers_and_properties() {
        let square = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
        let slab = Slab {
            name: "Slab 1".into(),
            type_name: "Slab".into(),
            outline: square(0.0, 4000.0),
            holes: vec![square(1000.0, 2000.0)],
            bottom: -200.0,
            layers: vec![Layer {
                material: "concrete".into(),
                thickness: 200.0,
            }],
            predefined: "floor".into(),
            is_external: Some(false),
            load_bearing: None,
        };
        let storey = Storey {
            name: "Ground floor",
            elevation: 0.0,
            walls: &[],
        };
        let text =
            storeys_view_with_slabs("House", "2026-12-15T00:00:00", &[storey], &[vec![slab]]);
        for entity in [
            "=IFCSLABTYPE(",
            "=IFCSLAB(",
            "=IFCARBITRARYPROFILEDEFWITHVOIDS(",
            "=IFCEXTRUDEDAREASOLID(",
            "=IFCMATERIALLAYERSETUSAGE(",
            "=IFCRELCONTAINEDINSPATIALSTRUCTURE(",
        ] {
            assert_eq!(text.matches(entity).count(), 1, "{entity}\n{text}");
        }
        assert!(text.contains("'Pset_SlabCommon'"), "{text}");
        assert!(text.contains(".FLOOR."), "{text}");
    }

    #[test]
    fn a_roof_and_a_landing_keep_their_predefined_type_on_the_slab_and_its_type() {
        let square = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
        for (given, shown) in [
            ("roof", "ROOF"),
            ("landing", "LANDING"),
            ("baseslab", "BASESLAB"),
        ] {
            let slab = Slab {
                name: "Slab 1".into(),
                type_name: "Slab".into(),
                outline: square(0.0, 4000.0),
                holes: Vec::new(),
                bottom: -200.0,
                layers: Vec::new(),
                predefined: given.into(),
                is_external: None,
                load_bearing: None,
            };
            let storey = Storey {
                name: "Ground floor",
                elevation: 0.0,
                walls: &[],
            };
            let text =
                storeys_view_with_slabs("House", "2026-12-27T00:00:00", &[storey], &[vec![slab]]);
            let want = format!(".{shown}.");
            assert_eq!(
                text.matches(&want).count(),
                2,
                "{given}: type and slab\n{text}"
            );
        }
    }
}
