//! A roof (IfcRoof): its solids as its shape, placed in its storey, with its form in IFC's list,
//! its gross area in `Qto_RoofBaseQuantities`, and its slope, overhang and volume in `Curva_RoofCommon`,
//! since the IFC sets name none of them.
//! Lengths are in millimetres and quantities in square and cubic metres.

use curva_kernel::Body;

use crate::contexts::Contexts;
use crate::solid::{product_placement, solid_shape};
use crate::step::{Arg, Writer};
use crate::{Ids, product_definition};

/// A roof to write.
#[derive(Clone)]
pub struct Roof {
    /// Its name.
    pub name: String,
    /// Its form in IFC's list, such as `GABLE_ROOF`.
    pub predefined: &'static str,
    /// Its slope in degrees.
    pub slope_deg: f64,
    /// Its overhang in metres; zero when it has none.
    pub overhang_m: f64,
    /// Its solids, in the model's unit.
    pub bodies: Vec<Body>,
    /// Millimetres per model unit.
    pub to_mm: f64,
    /// The height of the storey it is on, in millimetres: its solids are written relative to it.
    pub elevation_mm: f64,
}

/// Writes the roofs of one storey and returns them, for the storey to contain.
pub(crate) fn write_roofs(
    w: &mut Writer,
    ids: &mut Ids,
    roofs: &[Roof],
    contexts: Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    roofs
        .iter()
        .filter_map(|roof| write_roof(w, ids, roof, contexts, storey_placement))
        .collect()
}

fn write_roof(
    w: &mut Writer,
    ids: &mut Ids,
    roof: &Roof,
    contexts: Contexts,
    storey_placement: u32,
) -> Option<u32> {
    let reps: Vec<u32> = roof
        .bodies
        .iter()
        .filter_map(|body| solid_shape(w, contexts, body, roof.to_mm).ok())
        .collect();
    if reps.is_empty() {
        return None;
    }
    // The solids are in the model's frame: the placement takes the storey's height away.
    let at = product_placement(w, storey_placement, [0.0, 0.0, -roof.elevation_mm]);
    let shape = product_definition(w, &reps);
    let guid = ids.next();
    let id = w.add(
        "IFCROOF",
        &[
            Arg::Text(guid),
            Arg::Nil,
            Arg::Text(roof.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(at),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Enum(roof.predefined),
        ],
    );
    // Only what the IFC4 sets name is standard: slope in degrees, overhang and volume are Curva's.
    let to_m = roof.to_mm / 1000.0;
    let area: f64 = roof.bodies.iter().filter_map(|b| b.area().ok()).sum();
    let volume: f64 = roof.bodies.iter().filter_map(|b| b.volume().ok()).sum();
    property_set(
        w,
        ids,
        "Curva_RoofCommon",
        &[
            ("SlopeDegrees", "IFCREAL", roof.slope_deg),
            ("Overhang", "IFCLENGTHMEASURE", roof.overhang_m * 1000.0),
            (
                "GrossVolume",
                "IFCVOLUMEMEASURE",
                volume * to_m * to_m * to_m,
            ),
        ],
        id,
    );
    quantity_set(
        w,
        ids,
        "Qto_RoofBaseQuantities",
        &[("GrossArea", area * to_m * to_m)],
        id,
    );
    Some(id)
}

/// Gives `object` a property set of typed single values: each is (name, IFC type, value).
fn property_set(
    w: &mut Writer,
    ids: &mut Ids,
    name: &str,
    values: &[(&str, &'static str, f64)],
    object: u32,
) {
    let items: Vec<Arg> = values
        .iter()
        .map(|(label, ifc_type, value)| {
            Arg::Ref(w.add(
                "IFCPROPERTYSINGLEVALUE",
                &[
                    Arg::Text((*label).to_owned()),
                    Arg::Nil,
                    Arg::Typed(ifc_type, Box::new(Arg::Real(*value))),
                    Arg::Nil,
                ],
            ))
        })
        .collect();
    let set_id = ids.next();
    let set = w.add(
        "IFCPROPERTYSET",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::List(items),
        ],
    );
    relate(w, ids, set, object);
}

/// Gives `object` an element quantity set of area and volume values in metres: each is (name, value).
fn quantity_set(w: &mut Writer, ids: &mut Ids, name: &str, values: &[(&str, f64)], object: u32) {
    let items: Vec<Arg> = values
        .iter()
        .map(|(label, value)| {
            let entity = if label.contains("Volume") {
                "IFCQUANTITYVOLUME"
            } else {
                "IFCQUANTITYAREA"
            };
            Arg::Ref(w.add(
                entity,
                &[
                    Arg::Text((*label).to_owned()),
                    Arg::Nil,
                    Arg::Nil,
                    Arg::Real(*value),
                    Arg::Nil,
                ],
            ))
        })
        .collect();
    let set_id = ids.next();
    let set = w.add(
        "IFCELEMENTQUANTITY",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::Nil,
            Arg::List(items),
        ],
    );
    relate(w, ids, set, object);
}

/// Relates a property or quantity set to the object it describes.
fn relate(w: &mut Writer, ids: &mut Ids, set: u32, object: u32) {
    let g = ids.next();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(object)]),
            Arg::Ref(set),
        ],
    );
}
