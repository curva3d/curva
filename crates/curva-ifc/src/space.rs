//! Spaces as IFC: an IFCSPACE, its floor outline extruded to its height, aggregated under its
//! storey, with its name, net floor area and height as quantities.

use crate::contexts::Contexts;
use crate::member::{extrude, outline_profile};
use crate::psets::{ObjectFields, own_fields_of};
use crate::step::{Arg, Writer};
use crate::{Ids, axis3, local_placement, product_shape, relate};

/// A space to write.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    /// Its number on its level, written as its IFC name; its name when it has none.
    pub number: String,
    /// Its name, written as its IFC long name.
    pub name: String,
    /// Its floor outline in plan, in millimetres, measured from its storey, in order.
    pub outline: Vec<[f64; 2]>,
    /// Its height, in millimetres.
    pub height: f64,
    /// Its net floor area, in square metres.
    pub net_floor_area_m2: f64,
    /// The document object this space came from, for its IFC id and its own fields.
    pub object: Option<u64>,
}

/// Writes each space on a storey, and aggregates those written under the storey `storey`.
pub(crate) fn write_spaces(
    w: &mut Writer,
    ids: &mut Ids,
    spaces: &[Space],
    contexts: Contexts,
    storey_placement: u32,
    storey: u32,
    fields: &ObjectFields,
) {
    let written: Vec<u32> = spaces
        .iter()
        .filter(|s| s.outline.len() >= 3 && s.height > 0.0)
        .map(|s| {
            let id = write_space(w, ids, s, contexts, storey_placement);
            own_fields_of(w, ids, fields, s.object, id);
            id
        })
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
    let guid = ids.of_object(space.object);
    let id = w.add(
        "IFCSPACE",
        &[
            Arg::Text(guid),
            Arg::Nil,
            Arg::Text(space.number.clone()),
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

#[cfg(test)]
mod tests {
    use crate::{Space, Storey, storeys_view_with_members};

    fn room() -> Space {
        Space {
            object: None,
            number: "3".into(),
            name: "Kitchen".into(),
            outline: vec![[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]],
            height: 2700.0,
            net_floor_area_m2: 12.0,
        }
    }

    fn written(spaces: Vec<Space>) -> String {
        let storey = Storey {
            name: "Ground floor",
            elevation: 0.0,
            walls: &[],
        };
        storeys_view_with_members(
            "Test",
            "2026-12-23T00:00:00",
            &[storey],
            &[],
            &[],
            &[spaces],
        )
    }

    fn lines_of<'a>(text: &'a str, entity: &str) -> Vec<&'a str> {
        let marker = format!("={entity}(");
        text.lines().filter(|l| l.contains(&marker)).collect()
    }

    #[test]
    fn a_space_is_an_ifc_space_extruded_to_its_height_and_aggregated_under_its_storey() {
        let text = written(vec![room()]);
        let spaces = lines_of(&text, "IFCSPACE");
        assert_eq!(spaces.len(), 1, "{text}");
        assert!(spaces[0].contains("'3'"), "{text}");
        assert!(spaces[0].contains("'Kitchen'"), "{text}");
        assert!(spaces[0].contains(",.ELEMENT.);"), "{text}");
        assert_eq!(lines_of(&text, "IFCARBITRARYCLOSEDPROFILEDEF").len(), 1);
        assert_eq!(lines_of(&text, "IFCEXTRUDEDAREASOLID").len(), 1);
        assert_eq!(lines_of(&text, "IFCRELAGGREGATES").len(), 1, "{text}");
    }

    #[test]
    fn a_space_writes_its_net_floor_area_in_square_metres_and_its_height_in_millimetres() {
        let text = written(vec![room()]);
        // The file declares lengths in millimetres; the height is already in them.
        assert!(
            text.contains("IFCQUANTITYAREA('NetFloorArea',$,$,12.,$)"),
            "{text}"
        );
        assert!(
            text.contains("IFCQUANTITYLENGTH('Height',$,$,2700.,$)"),
            "{text}"
        );
        assert!(text.contains(".MILLI.,.METRE."), "{text}");
    }

    #[test]
    fn a_space_with_no_outline_is_not_written() {
        let mut flat = room();
        flat.outline.truncate(2);
        let text = written(vec![flat]);
        assert!(lines_of(&text, "IFCSPACE").is_empty());
    }
}
